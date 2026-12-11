//! `[files]`: system files you keep next to bunny.toml, copied into place on
//! every machine.
//!
//! ```toml
//! [files]
//! "/etc/NetworkManager/conf.d/wifi-powersave.conf" = "files/wifi-powersave.conf"
//! "/etc/greetd/config.toml" = { source = "files/greetd.toml", mode = "0644" }
//! ```
//!
//! The source is a path next to the config (in `/etc/bunny/files/`, so it's
//! in the same git repository); the target is where it goes. Plain copies
//! only: no folders, no templates, nothing in home folders. Only under
//! `/etc` and `/usr/local`, and never the files bunny manages itself. The
//! plan shows each one as new or changed, the switch backs the old file up
//! and copies the new one in (owned by root, mode 0644 unless given), and a
//! rollback takes it back with the rest of `/`. Taking a line out of
//! `[files]` leaves the file where it is.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::config::Problem;

/// One line of `[files]`: the source, or the source and a mode.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum FileSpec {
    Source(String),
    Full {
        source: String,
        #[serde(default)]
        mode: Option<String>,
    },
}

impl FileSpec {
    pub fn source(&self) -> &str {
        match self {
            FileSpec::Source(s) => s,
            FileSpec::Full { source, .. } => source,
        }
    }

    /// The mode it gets, 0644 unless given. `None` when it isn't one.
    pub fn mode(&self) -> Option<u32> {
        match self {
            FileSpec::Full {
                mode: Some(mode), ..
            } => parse_mode(mode),
            _ => Some(0o644),
        }
    }
}

/// `"0644"` or `"644"` → 0o644; anything else, or more than 0o7777, → None.
fn parse_mode(text: &str) -> Option<u32> {
    let digits = text.trim();
    if !(3..=4).contains(&digits.len()) || !digits.chars().all(|c| ('0'..='7').contains(&c)) {
        return None;
    }
    u32::from_str_radix(digits, 8).ok()
}

/// Where `[files]` may write.
const ALLOWED: [&str; 2] = ["/etc/", "/usr/local/"];

/// Files and folders bunny manages itself: `[files]` would fight with it.
const BUNNY_MANAGES: [&str; 9] = [
    "/etc/bunny/",
    "/etc/portage/make.conf",
    "/etc/portage/package.use",
    "/etc/portage/package.accept_keywords",
    "/etc/portage/package.license",
    "/etc/portage/repos.conf",
    "/etc/default/grub",
    "/etc/doas.conf",
    "/etc/sudoers.d/bunny",
];

/// The source's full path: relative to the config's folder.
pub fn source_path(dir: &Path, spec: &FileSpec) -> PathBuf {
    dir.join(spec.source())
}

/// Mistakes in `[files]`: targets outside `/etc` and `/usr/local`, ones
/// bunny manages, sources that aren't there, modes that aren't modes.
pub fn problems(files: &BTreeMap<String, FileSpec>, dir: &Path) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (target, spec) in files {
        let example = "\"/etc/greetd/config.toml\" = \"files/greetd.toml\"";
        if !target.starts_with('/') || target.split('/').any(|part| part == "..") {
            problems.push(Problem {
                what: format!("\"{target}\" in [files] isn't a full path."),
                fix: format!("Write where the file goes, from /, like {example}."),
            });
            continue;
        }
        if !ALLOWED.iter().any(|a| target.starts_with(a)) {
            problems.push(Problem {
                what: format!("\"{target}\" in [files] is outside /etc and /usr/local."),
                fix: "[files] only writes system settings (in /etc) and your own \
                      programs (in /usr/local), where packages don't put files."
                    .into(),
            });
            continue;
        }
        if let Some(managed) = BUNNY_MANAGES
            .iter()
            .find(|m| target == m.trim_end_matches('/') || target.starts_with(*m))
        {
            problems.push(Problem {
                what: format!(
                    "\"{target}\" in [files] is one bunny manages itself ({}).",
                    managed.trim_end_matches('/')
                ),
                fix: "Set it with bunny.toml's own settings instead (the Guide's \
                      config reference lists them)."
                    .into(),
            });
            continue;
        }
        if spec.mode().is_none() {
            problems.push(Problem {
                what: format!("The mode for \"{target}\" in [files] isn't a file mode."),
                fix: "Use an octal mode like \"0644\" (everyone reads it) or \"0600\" \
                      (only root)."
                    .into(),
            });
        }
        let source = source_path(dir, spec);
        if spec.source().is_empty() || !source.is_file() {
            problems.push(Problem {
                what: format!(
                    "The source for \"{target}\" in [files], {}, isn't there.",
                    source.display()
                ),
                fix: format!(
                    "Put the file there (sources are next to bunny.toml, in {}), or fix the path.",
                    dir.display()
                ),
            });
        }
    }
    problems
}

/// What a switch would do to one file.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// Where it goes, like `/etc/greetd/config.toml`.
    pub target: String,
    pub source: PathBuf,
    pub mode: u32,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Not on the system yet.
    New,
    /// There, with other contents: about this many lines differ.
    Changed { lines: usize },
    /// The same contents, another mode.
    Mode { from: u32 },
}

/// Targets only root can read, so a plan run as yourself can't compare them
/// (a switch runs as root and does).
pub fn unreadable(files: &BTreeMap<String, FileSpec>, root: &Path) -> Vec<String> {
    files
        .keys()
        .filter(|target| {
            std::fs::read(root.join(target.trim_start_matches('/')))
                .is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)
        })
        .cloned()
        .collect()
}

/// The files whose copy on the system isn't what `[files]` says. Sources
/// that can't be read are left to [`problems`].
pub fn changes(files: &BTreeMap<String, FileSpec>, dir: &Path, root: &Path) -> Vec<Change> {
    let mut out = Vec::new();
    for (target, spec) in files {
        let source = source_path(dir, spec);
        let (Ok(wanted), Some(mode)) = (std::fs::read(&source), spec.mode()) else {
            continue;
        };
        let on_system = root.join(target.trim_start_matches('/'));
        let kind = match std::fs::read(&on_system) {
            Ok(have) if have == wanted => {
                let now = std::fs::metadata(&on_system)
                    .map(|m| m.permissions().mode() & 0o7777)
                    .unwrap_or(mode);
                if now == mode {
                    continue;
                }
                Kind::Mode { from: now }
            }
            Ok(have) => Kind::Changed {
                lines: lines_differing(&have, &wanted),
            },
            // Only root can read it: not a change, the plan notes it.
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => continue,
            Err(_) => Kind::New,
        };
        out.push(Change {
            target: target.clone(),
            source,
            mode,
            kind,
        });
    }
    out
}

/// About how many lines differ: lines in one that aren't in the other.
fn lines_differing(have: &[u8], wanted: &[u8]) -> usize {
    let have = String::from_utf8_lossy(have);
    let wanted = String::from_utf8_lossy(wanted);
    let a: Vec<&str> = have.lines().collect();
    let b: Vec<&str> = wanted.lines().collect();
    let gone = a.iter().filter(|l| !b.contains(l)).count();
    let added = b.iter().filter(|l| !a.contains(l)).count();
    gone.max(added).max(1)
}

impl Change {
    /// One line for the plan.
    pub fn line(&self, dir: &Path) -> String {
        let from = self
            .source
            .strip_prefix(dir)
            .unwrap_or(&self.source)
            .display()
            .to_string();
        match &self.kind {
            Kind::New => format!("  + {} (new, from {from})", self.target),
            Kind::Changed { lines } => format!(
                "  ~ {} ({}, from {from})",
                self.target,
                crate::words::count(*lines, "line differs", "lines differ")
            ),
            Kind::Mode { from: mode } => format!(
                "  ~ {} (mode {:04o} → {:04o})",
                self.target, mode, self.mode
            ),
        }
    }
}

/// Copies each file into place: the old one goes to `backup` (under
/// `files/` with its full path), then the new one is written with its mode.
pub fn apply(changes: &[Change], root: &Path, backup: &Path) -> Result<()> {
    for change in changes {
        let target = root.join(change.target.trim_start_matches('/'));
        if target.exists() {
            let saved = backup
                .join("files")
                .join(change.target.trim_start_matches('/'));
            if let Some(dir) = saved.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::copy(&target, &saved)
                .with_context(|| format!("Couldn't back up {}", target.display()))?;
        }
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Couldn't create {}", dir.display()))?;
        }
        let bytes = std::fs::read(&change.source)
            .with_context(|| format!("Couldn't read {}", change.source.display()))?;
        // Written beside it, then moved in: never half a file.
        let mut staged = target.clone().into_os_string();
        staged.push(".bunny-new");
        let staged = PathBuf::from(staged);
        std::fs::write(&staged, bytes)
            .with_context(|| format!("Couldn't write {}", staged.display()))?;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(change.mode))?;
        std::fs::rename(&staged, &target)
            .with_context(|| format!("Couldn't put {} in place", target.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(lines: &[(&str, FileSpec)]) -> BTreeMap<String, FileSpec> {
        lines
            .iter()
            .map(|(t, s)| (t.to_string(), s.clone()))
            .collect()
    }

    fn src(s: &str) -> FileSpec {
        FileSpec::Source(s.into())
    }

    #[test]
    fn reads_both_ways_of_writing_a_line() {
        let config = crate::config::Config::parse(
            r#"
            [files]
            "/etc/a.conf" = "files/a.conf"
            "/etc/b.conf" = { source = "files/b.conf", mode = "0600" }
            "#,
        )
        .unwrap();
        assert_eq!(config.files["/etc/a.conf"].mode(), Some(0o644));
        assert_eq!(config.files["/etc/b.conf"].mode(), Some(0o600));
        assert_eq!(config.files["/etc/b.conf"].source(), "files/b.conf");
    }

    #[test]
    fn finds_mistakes() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("files")).unwrap();
        std::fs::write(d.join("files/ok.conf"), "x\n").unwrap();
        let bad_mode = FileSpec::Full {
            source: "files/ok.conf".into(),
            mode: Some("rw-r--r--".into()),
        };
        let list = files(&[
            ("etc/relative.conf", src("files/ok.conf")),
            ("/usr/lib/firefox/x.json", src("files/ok.conf")),
            ("/etc/../root/x", src("files/ok.conf")),
            ("/etc/portage/make.conf", src("files/ok.conf")),
            ("/etc/bunny/hosts/x.toml", src("files/ok.conf")),
            ("/etc/missing.conf", src("files/nope.conf")),
            ("/etc/mode.conf", bad_mode),
            ("/etc/fine.conf", src("files/ok.conf")),
            ("/usr/local/bin/fine", src("files/ok.conf")),
        ]);
        let found: Vec<String> = problems(&list, d).into_iter().map(|p| p.what).collect();
        assert_eq!(found.len(), 7, "{found:#?}");
        let all = found.join("\n");
        for expected in [
            "\"etc/relative.conf\" in [files] isn't a full path.",
            "\"/etc/../root/x\" in [files] isn't a full path.",
            "\"/usr/lib/firefox/x.json\" in [files] is outside /etc and /usr/local.",
            "\"/etc/portage/make.conf\" in [files] is one bunny manages itself (/etc/portage/make.conf).",
            "\"/etc/bunny/hosts/x.toml\" in [files] is one bunny manages itself (/etc/bunny).",
            "files/nope.conf, isn't there.",
            "The mode for \"/etc/mode.conf\" in [files] isn't a file mode.",
        ] {
            assert!(all.contains(expected), "{expected}\n---\n{all}");
        }
    }

    #[test]
    fn plans_and_copies_new_changed_and_mode_only_files() {
        let config_dir = tempfile::tempdir().unwrap();
        let d = config_dir.path();
        let system = tempfile::tempdir().unwrap();
        let r = system.path();
        std::fs::create_dir_all(d.join("files")).unwrap();
        std::fs::write(d.join("files/new.conf"), "new\n").unwrap();
        std::fs::write(d.join("files/changed.conf"), "a\nB\nc\n").unwrap();
        std::fs::write(d.join("files/same.conf"), "same\n").unwrap();
        std::fs::write(d.join("files/secret.conf"), "same\n").unwrap();
        std::fs::create_dir_all(r.join("etc")).unwrap();
        std::fs::write(r.join("etc/changed.conf"), "a\nb\nc\n").unwrap();
        std::fs::write(r.join("etc/same.conf"), "same\n").unwrap();
        std::fs::set_permissions(r.join("etc/same.conf"), PermissionsExt::from_mode(0o644))
            .unwrap();
        std::fs::write(r.join("etc/secret.conf"), "same\n").unwrap();
        std::fs::set_permissions(r.join("etc/secret.conf"), PermissionsExt::from_mode(0o644))
            .unwrap();
        let list = files(&[
            ("/etc/new/dir/new.conf", src("files/new.conf")),
            ("/etc/changed.conf", src("files/changed.conf")),
            ("/etc/same.conf", src("files/same.conf")),
            (
                "/etc/secret.conf",
                FileSpec::Full {
                    source: "files/secret.conf".into(),
                    mode: Some("0600".into()),
                },
            ),
        ]);
        let found = changes(&list, d, r);
        let lines: Vec<String> = found.iter().map(|c| c.line(d)).collect();
        assert_eq!(
            lines,
            [
                "  ~ /etc/changed.conf (1 line differs, from files/changed.conf)",
                "  + /etc/new/dir/new.conf (new, from files/new.conf)",
                "  ~ /etc/secret.conf (mode 0644 → 0600)",
            ]
        );
        let backup = r.join("backup");
        apply(&found, r, &backup).unwrap();
        assert_eq!(
            std::fs::read_to_string(r.join("etc/new/dir/new.conf")).unwrap(),
            "new\n"
        );
        assert_eq!(
            std::fs::read_to_string(r.join("etc/changed.conf")).unwrap(),
            "a\nB\nc\n"
        );
        assert_eq!(
            std::fs::read_to_string(backup.join("files/etc/changed.conf")).unwrap(),
            "a\nb\nc\n"
        );
        let mode = std::fs::metadata(r.join("etc/secret.conf"))
            .unwrap()
            .permissions()
            .mode()
            & 0o7777;
        assert_eq!(mode, 0o600);
        assert!(changes(&list, d, r).is_empty());
    }
}
