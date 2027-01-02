//! Finding a file's earlier versions, and bringing one back.
//!
//! `bunny rewind <file>` lists the versions of a file (or folder) in
//! /home that the earlier versions hold, newest first; `--restore <n>`
//! copies one back next to it. Nothing is ever copied over the file you
//! have: the copy gets the date in its name (`notes (from 2026-12-28
//! 17.02).txt`). Only a file that isn't there any more comes back under its
//! own name. No root needed: the earlier versions keep your files' owners
//! and permissions, so you can read your own and nobody else's.

use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Result};

use super::{list, Version, FOLDER, HOME};
use crate::apply::Runner;

/// One version of a file, as listed.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// Which earlier version holds it.
    pub version: Version,
    /// When this version was saved: the file's own time, or for a folder
    /// when the earlier version was taken (seconds since 1970).
    pub when: i64,
    /// Its size, for a file.
    pub size: Option<u64>,
    /// The same as the file there now.
    pub same_as_now: bool,
}

/// `path` as an absolute path without `.` and `..` (worked out from the
/// words, not the disk: the file may have been deleted).
pub fn absolute(path: &Path, cwd: &Path) -> PathBuf {
    let mut out = PathBuf::from("/");
    for part in cwd.join(path).components() {
        match part {
            Component::Normal(p) => out.push(p),
            Component::ParentDir => {
                out.pop();
            }
            Component::RootDir | Component::CurDir | Component::Prefix(_) => {}
        }
    }
    out
}

/// The part of `absolute` inside /home (`you/notes.txt`), or why it can't
/// have earlier versions.
pub fn inside_home(absolute: &Path) -> Result<PathBuf> {
    let home = Path::new("/").join(HOME);
    let Ok(rel) = absolute.strip_prefix(&home) else {
        bail!(
            "{} isn't in /{HOME}. Earlier versions are kept of the files in /{HOME} only \
             (the system has its own undo: bunny rollback list).",
            absolute.display()
        );
    };
    if rel.as_os_str().is_empty() {
        bail!("Name a file or folder inside /{HOME}, like: bunny rewind ~/Documents/notes.txt");
    }
    if absolute.starts_with(Path::new("/").join(FOLDER)) {
        bail!("That's inside the earlier versions themselves. Name the file where it was.");
    }
    Ok(rel.to_path_buf())
}

/// The distinct versions of `rel` (a path inside /home), newest first.
/// A file that stayed the same over many hours is listed once.
pub fn versions_of(root: &Path, rel: &Path) -> Vec<Found> {
    use std::os::unix::fs::MetadataExt;
    let now = std::fs::symlink_metadata(root.join(HOME).join(rel)).ok();
    let same = |a: &std::fs::Metadata, b: &std::fs::Metadata| {
        a.is_file()
            && b.is_file()
            && a.len() == b.len()
            && a.mtime() == b.mtime()
            && a.mtime_nsec() == b.mtime_nsec()
    };
    let mut found: Vec<Found> = Vec::new();
    let mut last: Option<std::fs::Metadata> = None;
    for version in list(root).into_iter().rev() {
        let Ok(meta) = std::fs::symlink_metadata(version.path(root).join(rel)) else {
            continue;
        };
        if last.as_ref().is_some_and(|l| same(l, &meta)) {
            // An older copy of the same version: list the oldest that has
            // it (it's been there the longest).
            if let Some(f) = found.last_mut() {
                f.version = version;
            }
            continue;
        }
        let is_file = meta.is_file();
        found.push(Found {
            when: if is_file { meta.mtime() } else { version.taken },
            size: is_file.then_some(meta.len()),
            same_as_now: now.as_ref().is_some_and(|n| same(n, &meta)),
            version,
        });
        last = Some(meta);
    }
    found
}

/// A file's size as people read it: `812 bytes`, `2.1 KB`, `3.4 MB`.
fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return crate::words::count(bytes as usize, "byte", "bytes");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// What `bunny rewind <file>` prints. `shown` is the path as the person
/// should see it; `now` the time, for "today".
pub fn render_list(shown: &Path, found: &[Found], any_versions: bool, now: i64) -> String {
    let mut out = String::new();
    if found.is_empty() {
        if any_versions {
            let _ = writeln!(
                out,
                "No earlier versions of {} were kept.\n  They're taken every hour, so a \
                 file made and deleted between two of them isn't in any.",
                shown.display()
            );
        } else {
            out.push_str(&no_versions_yet());
        }
        return out;
    }
    let _ = writeln!(
        out,
        "Earlier versions of {} ({}):\n",
        shown.display(),
        found.len()
    );
    let whens: Vec<String> = found.iter().map(|f| local(f.when, now)).collect();
    let width = whens.iter().map(|w| w.chars().count()).max().unwrap_or(0);
    for (n, (f, when)) in found.iter().zip(&whens).enumerate() {
        let mut line = format!("  {:>2}  {when:<width$}", n + 1);
        if let Some(bytes) = f.size {
            let _ = write!(line, "  {:>10}", size(bytes));
        }
        if f.same_as_now {
            line.push_str("  the same as now");
        }
        let _ = writeln!(out, "{}", line.trim_end());
    }
    let pick = found
        .iter()
        .position(|f| !f.same_as_now)
        .map_or(1, |i| i + 1);
    let _ = writeln!(
        out,
        "\nThe times are when each version was saved{}.\nTo get one back as a copy next to \
         it (yours stays as it is):\n  bunny rewind {} --restore {pick}",
        if found.iter().any(|f| f.size.is_none()) {
            " (for a folder: when the earlier version was taken)"
        } else {
            ""
        },
        quoted(shown)
    );
    out
}

/// What to say when there are none at all.
pub fn no_versions_yet() -> String {
    "There are no earlier versions of your files yet.\n  To keep one every hour: \
     earlier_versions = true under [backup] in bunny.toml,\n  then: doas bunny switch\n"
        .to_string()
}

/// A path for a command line: in single quotes when it has spaces or
/// other characters the shell would read.
pub(super) fn quoted(path: &Path) -> String {
    let text = path.display().to_string();
    if text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-+~".contains(c))
    {
        text
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// `epoch` in this computer's time zone, the way a person says it.
fn local(epoch: i64, now: i64) -> String {
    crate::rollback::epoch_local_time(epoch, now).unwrap_or_else(|| epoch.to_string())
}

/// `2026-12-28 17.02` in this computer's time zone (year first, so copies
/// sort by date; a dot, since some systems don't allow `:` in names).
pub(crate) fn local_date(epoch: i64) -> Option<String> {
    let epoch = libc::time_t::try_from(epoch).ok()?;
    // SAFETY: tm is plain data; localtime_r only reads and writes the
    // structs passed in.
    let t = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&epoch, &mut t).is_null() {
            return None;
        }
        t
    };
    Some(format!(
        "{:04}-{:02}-{:02} {:02}.{:02}",
        t.tm_year + 1900,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min
    ))
}

/// The name the copy gets: `notes (from 2026-12-28 17.02).txt`, in this
/// computer's time zone. `taken` says which names are already there.
pub fn copy_name(name: &str, when: i64, taken: impl Fn(&str) -> bool) -> String {
    let date = local_date(when).unwrap_or_else(|| crate::commands::timestamp_at(when));
    // A leading dot is part of the name (.bashrc), not an extension.
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut candidate = format!("{stem} (from {date}){ext}");
    let mut n = 2;
    while taken(&candidate) {
        candidate = format!("{stem} (from {date}) {n}{ext}");
        n += 1;
    }
    candidate
}

/// Brings back `found` (a version of `rel`) next to where it was. Returns
/// what to say.
pub fn restore(
    root: &Path,
    rel: &Path,
    shown: &Path,
    found: &Found,
    runner: &mut dyn Runner,
    now: i64,
) -> Result<String> {
    let target = root.join(HOME).join(rel);
    let Some(folder) = target.parent() else {
        bail!("Name a file or folder inside /{HOME}.");
    };
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !folder.is_dir() {
        let parent = shown.parent().unwrap_or(Path::new("/"));
        bail!(
            "The folder it was in isn't there any more ({}).\n  Bring that folder back \
             first: bunny rewind {}",
            parent.display(),
            quoted(parent)
        );
    }
    let here_now = std::fs::symlink_metadata(&target).is_ok();
    let new_name = if here_now {
        copy_name(&name, found.when, |n| {
            std::fs::symlink_metadata(folder.join(n)).is_ok()
        })
    } else {
        name.clone()
    };
    let to = folder.join(&new_name);
    let from = found.version.path(root).join(rel);
    // --reflink=auto: on btrfs the copy shares the version's data, so even
    // a big file comes back at once and takes no room until it changes.
    let cmd: Vec<String> = ["cp", "-a", "--reflink=auto", "--"]
        .into_iter()
        .map(String::from)
        .chain([from.display().to_string(), to.display().to_string()])
        .collect();
    if !runner.run(&cmd)? {
        bail!(
            "Couldn't copy it back (cp failed; what it said is above). Nothing was \
             changed: the earlier version is still in {}.",
            from.display()
        );
    }
    let shown_to = shown.with_file_name(&new_name);
    Ok(if here_now {
        format!(
            "✓ Brought back the version from {} as:\n  {}\n  Your {name} is as it was.",
            local(found.when, now),
            shown_to.display()
        )
    } else {
        format!(
            "✓ Brought back the version from {} where it was:\n  {}",
            local(found.when, now),
            shown_to.display()
        )
    })
}

/// What `bunny rewind` with no file prints: how many there are.
pub fn render_summary(versions: &[Version], now: i64) -> String {
    let (Some(oldest), Some(newest)) = (versions.first(), versions.last()) else {
        return no_versions_yet();
    };
    format!(
        "{} of the files in /{HOME}: the newest from {}, the oldest from {}.\n  \
         To see a file's: bunny rewind <file>\n",
        crate::words::count(versions.len(), "earlier version", "earlier versions"),
        local(newest.taken, now),
        local(oldest.taken, now)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A fake /home with earlier versions: each `(stamp, file)` is one
    /// version holding `you/notes.txt` with this content and saved time
    /// (or not, for `None`); `now` is the file there now.
    fn home_with(
        versions: &[(&str, Option<(&str, i64)>)],
        now: Option<(&str, i64)>,
    ) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let write = |dir: PathBuf, file: Option<(&str, i64)>| {
            std::fs::create_dir_all(&dir).unwrap();
            if let Some((text, saved)) = file {
                std::fs::write(dir.join("notes.txt"), text).unwrap();
                set_mtime(&dir.join("notes.txt"), saved);
            }
        };
        for (stamp, file) in versions {
            write(r.join(FOLDER).join(stamp).join("you"), *file);
        }
        write(r.join("home/you"), now);
        root
    }

    fn set_mtime(file: &Path, secs: i64) {
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs as u64);
        std::fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }

    const T1: i64 = 1_700_000_000;
    const T2: i64 = 1_700_007_200;

    #[test]
    fn paths_are_worked_out_from_the_words() {
        let cwd = Path::new("/home/you/Documents");
        assert_eq!(
            absolute(Path::new("../notes.txt"), cwd),
            Path::new("/home/you/notes.txt")
        );
        assert_eq!(
            absolute(Path::new("/home/you/./a/../b"), cwd),
            Path::new("/home/you/b")
        );
        assert_eq!(
            inside_home(Path::new("/home/you/notes.txt")).unwrap(),
            Path::new("you/notes.txt")
        );
        let outside = inside_home(Path::new("/etc/fstab"))
            .unwrap_err()
            .to_string();
        assert!(outside.contains("bunny rollback list"), "{outside}");
        assert!(inside_home(Path::new("/home")).is_err());
        assert!(inside_home(Path::new("/home/.earlier-versions/x/you")).is_err());
    }

    #[test]
    fn the_same_version_kept_many_hours_is_listed_once() {
        let root = home_with(
            &[
                ("20261228-100000", Some(("first", T1))),
                ("20261228-110000", Some(("first", T1))),
                ("20261228-120000", Some(("second", T2))),
                ("20261228-130000", Some(("second", T2))),
            ],
            Some(("second", T2)),
        );
        let found = versions_of(root.path(), Path::new("you/notes.txt"));
        assert_eq!(found.len(), 2, "{found:#?}");
        // Newest first; the oldest earlier version holding each.
        assert_eq!(found[0].version.name, "20261228-120000");
        assert!(found[0].same_as_now);
        assert_eq!(found[0].size, Some(6));
        assert_eq!(found[1].version.name, "20261228-100000");
        assert!(!found[1].same_as_now);
    }

    #[test]
    fn a_deleted_file_is_found_in_the_versions_that_had_it() {
        let root = home_with(
            &[
                ("20261228-100000", Some(("kept", T1))),
                ("20261228-110000", None),
            ],
            None,
        );
        let found = versions_of(root.path(), Path::new("you/notes.txt"));
        assert_eq!(found.len(), 1);
        assert!(!found[0].same_as_now);
    }

    #[test]
    fn the_list_numbers_them_and_says_how_to_get_one_back() {
        let root = home_with(
            &[
                ("20261228-100000", Some(("first", T1))),
                ("20261228-120000", Some(("second", T2))),
            ],
            Some(("second", T2)),
        );
        let found = versions_of(root.path(), Path::new("you/notes.txt"));
        let text = render_list(
            Path::new("/home/you/notes.txt"),
            &found,
            true,
            1_700_000_000,
        );
        assert!(
            text.starts_with("Earlier versions of /home/you/notes.txt (2):\n\n"),
            "{text}"
        );
        assert!(text.contains("   1  "), "{text}");
        assert!(text.contains("6 bytes  the same as now\n"), "{text}");
        // The suggested one is the first that differs from now.
        assert!(
            text.ends_with("  bunny rewind /home/you/notes.txt --restore 2\n"),
            "{text}"
        );
    }

    #[test]
    fn nothing_found_says_why() {
        let text = render_list(Path::new("/home/you/x"), &[], true, 0);
        assert!(
            text.contains("made and deleted between two of them"),
            "{text}"
        );
        let text = render_list(Path::new("/home/you/x"), &[], false, 0);
        assert!(
            text.contains("earlier_versions = true under [backup]"),
            "{text}"
        );
    }

    #[test]
    fn copies_get_the_date_in_their_name_and_never_a_taken_one() {
        let when = 1_700_000_000;
        let first = copy_name("notes.txt", when, |_| false);
        assert!(first.starts_with("notes (from 20"), "{first}");
        assert!(first.ends_with(").txt"), "{first}");
        let second = copy_name("notes.txt", when, |n| n == first);
        assert_eq!(second, first.replace(").txt", ") 2.txt"));
        // A leading dot isn't an extension; no dot at all is fine too.
        assert!(copy_name(".bashrc", when, |_| false).starts_with(".bashrc (from "));
        assert!(copy_name("Photos", when, |_| false).ends_with(')'));
    }

    #[test]
    fn restoring_copies_next_to_the_file_and_never_over_it() {
        struct Record(Vec<Vec<String>>);
        impl Runner for Record {
            fn run(&mut self, cmd: &[String]) -> Result<bool> {
                self.0.push(cmd.to_vec());
                Ok(true)
            }
        }
        let root = home_with(
            &[
                ("20261228-100000", Some(("first", T1))),
                ("20261228-120000", Some(("second", T2))),
            ],
            Some(("second", T2)),
        );
        let r = root.path();
        let rel = Path::new("you/notes.txt");
        let found = versions_of(r, rel);
        let mut runner = Record(Vec::new());
        let shown = Path::new("/home/you/notes.txt");
        let said = restore(r, rel, shown, &found[1], &mut runner, 0).unwrap();
        let cmd = &runner.0[0];
        assert_eq!(&cmd[..4], ["cp", "-a", "--reflink=auto", "--"]);
        assert!(cmd[4].ends_with("20261228-100000/you/notes.txt"), "{cmd:?}");
        assert!(cmd[5].contains("/home/you/notes (from "), "{cmd:?}");
        assert!(said.contains("Your notes.txt is as it was."), "{said}");

        // Deleted since: it comes back under its own name.
        std::fs::remove_file(r.join("home/you/notes.txt")).unwrap();
        let mut runner = Record(Vec::new());
        let said = restore(r, rel, shown, &found[1], &mut runner, 0).unwrap();
        assert!(
            runner.0[0][5].ends_with("/home/you/notes.txt"),
            "{:?}",
            runner.0
        );
        assert!(
            said.contains("where it was:\n  /home/you/notes.txt"),
            "{said}"
        );
    }

    #[test]
    fn a_missing_folder_is_brought_back_first() {
        struct Never;
        impl Runner for Never {
            fn run(&mut self, cmd: &[String]) -> Result<bool> {
                panic!("ran {cmd:?}");
            }
        }
        let root = home_with(&[("20261228-100000", Some(("first", T1)))], None);
        let r = root.path();
        let found = versions_of(r, Path::new("you/notes.txt"));
        std::fs::remove_dir_all(r.join("home/you")).unwrap();
        let err = restore(
            r,
            Path::new("you/notes.txt"),
            Path::new("/home/you/notes.txt"),
            &found[0],
            &mut Never,
            0,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("bunny rewind /home/you"), "{err}");
    }

    #[test]
    fn sizes_and_quotes_read_plainly() {
        assert_eq!(size(812), "812 bytes");
        assert_eq!(size(2_150), "2.1 KB");
        assert_eq!(size(3_565_158), "3.4 MB");
        assert_eq!(
            quoted(Path::new("/home/you/a b.txt")),
            "'/home/you/a b.txt'"
        );
        assert_eq!(quoted(Path::new("/home/you/a.txt")), "/home/you/a.txt");
    }

    #[test]
    fn the_summary_counts_them() {
        assert!(render_summary(&[], 0).contains("no earlier versions"));
        let v = |name: &str| Version {
            name: name.into(),
            taken: crate::status::parse_stamp(name).unwrap(),
        };
        let text = render_summary(&[v("20261228-100000"), v("20261229-100000")], 0);
        assert!(
            text.starts_with("2 earlier versions of the files in /home"),
            "{text}"
        );
    }
}
