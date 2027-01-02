//! Bringing a whole backup back (`bunny backup --restore`).
//!
//! Everything goes into one new folder in your home folder, named after the
//! computer and the day of the backup (`laptop 2026-12-28`). Never over the
//! files you have: this is for a computer that's in use. The folder's name
//! ends in [`NOT_COMPLETE`] until every file has arrived.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use super::{copy, list, FOLDER};
use crate::apply::Runner;
use crate::config_repo::Person;
use crate::earlier::HOME;

/// What the new folder's name ends with while files are still missing.
const NOT_COMPLETE: &str = " (not complete)";

/// One computer's finished backups on the drive.
#[derive(Debug, PartialEq)]
pub struct Computer {
    pub name: String,
    /// By name (`YYYYMMDD-HHMMSS`), newest first. Never empty.
    pub backups: Vec<String>,
}

/// The computers with a finished backup on the drive seen at `drive`, by
/// name. Stops with what is there when there are none.
pub fn computers(drive: &Path) -> Result<Vec<Computer>> {
    let all = drive.join(FOLDER);
    let mut found = Vec::new();
    let mut cut_short = Vec::new();
    for entry in std::fs::read_dir(&all).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // bunny only makes names like `laptop` and `laptop 2`. Any other could
        // hide something in what's printed: the drive may be someone else's.
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == ' ';
        if !entry.file_type().is_ok_and(|t| t.is_dir()) || !name.chars().all(plain) {
            continue;
        }
        let have = list(&entry.path());
        let in_folder = |backup| entry.path().join(backup);
        cut_short.extend(have.unfinished.iter().map(in_folder));
        if !have.finished.is_empty() {
            let backups = have.finished.into_iter().rev().collect();
            found.push(Computer { name, backups });
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    if !found.is_empty() {
        return Ok(found);
    }
    match cut_short.iter().max_by_key(|path| path.file_name()) {
        Some(newest) => bail!(
            "Not restored: there's no finished backup on this drive, only what's left of one \
             that was cut short:\n    {}\n  \
             It can still have many of your files. Copy what you need out of it by hand.",
            newest.display()
        ),
        None => bail!(
            "Not restored: there's no backup in {}.\n  \
             Give the folder where the drive is mounted, the one with \"{FOLDER}\" in it. \
             To see your drives:\n    \
             lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS",
            drive.display()
        ),
    }
}

/// The files of one backup.
pub fn files_of(drive: &Path, computer: &str, backup: &str) -> Result<PathBuf> {
    let files = drive.join(FOLDER).join(computer).join(backup).join(HOME);
    // Not through a link: it could lead to this computer's own files.
    if !std::fs::symlink_metadata(&files).is_ok_and(|meta| meta.is_dir()) {
        bail!(
            "Not restored: there are no files in that backup ({} isn't a folder).\n  \
             Nothing was changed. Try another backup.",
            files.display()
        );
    }
    Ok(files)
}

/// The new folder's name, unless you type another: `laptop 2026-12-28`, with
/// the day it was in this computer's time zone.
pub fn usual_name(computer: &str, taken_at: i64) -> String {
    let day = crate::earlier::find::local_date(taken_at)
        .unwrap_or_else(|| crate::commands::timestamp_at(taken_at));
    let day = day.split(' ').next().unwrap_or_default();
    format!("{computer} {day}")
}

/// Why a folder can't have this name, or nothing when it can.
pub fn bad_name(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        return Some("it's empty");
    }
    if name.contains('/') {
        return Some("a name can't have a / in it");
    }
    if name.starts_with('.') {
        return Some("a name that starts with a dot is hidden");
    }
    if name.chars().any(char::is_control) || name.len() > 200 {
        return Some("it's too long, or has something in it that isn't a letter");
    }
    None
}

/// `name`, or with a number when that's taken in `folder`: two backups are
/// never mixed in one folder.
pub fn free_name(folder: &Path, name: &str) -> String {
    let taken = |name: &str| {
        let exists = |n: &str| std::fs::symlink_metadata(folder.join(n)).is_ok();
        exists(name) || exists(&format!("{name}{NOT_COMPLETE}"))
    };
    let mut free = name.to_string();
    let mut n = 2;
    while taken(&free) {
        free = format!("{name} {n}");
        n += 1;
    }
    free
}

/// How much room the backup's files need, if it could be measured.
pub fn measure(files: &Path, runner: &mut dyn Runner) -> Result<Option<u64>> {
    let cmd = ["du", "--summarize", "--block-size=1"];
    let mut cmd: Vec<String> = cmd.iter().map(|s| s.to_string()).collect();
    cmd.push(files.display().to_string());
    let said = runner.output(&cmd)?.unwrap_or_default();
    Ok(said.split_whitespace().next().and_then(|n| n.parse().ok()))
}

/// Why it won't fit, or nothing when it does (or that isn't known). Your files
/// share the disk with the system, so some room has to be left for that.
pub fn wont_fit(needed: Option<u64>, free: Option<u64>) -> Option<String> {
    let (needed, free) = (needed?, free?);
    let keep = crate::space::STOP_FREE_BYTES;
    (needed.saturating_add(keep) > free).then(|| {
        format!(
            "Not restored: the backup needs {}, and your disk has {} free (bunny leaves {} of \
             that for the system).\n  \
             Nothing was changed. Make room first, or copy only what you need by hand.",
            crate::space::size(needed),
            crate::space::size(free),
            crate::space::size(keep)
        )
    })
}

fn rsync(files: &Path, to: &Path) -> Vec<String> {
    let mut cmd: Vec<String> = [
        // In English, whatever the system's language: how_it_ended reads it.
        "env",
        "LC_ALL=C.UTF-8",
        "rsync",
        // The same as when the backup was made…
        "--archive",
        "--hard-links",
        "--numeric-ids",
        "--sparse",
        // …but a drive can come from anywhere. Nothing on it may become a
        // device, or a program that runs as somebody else (as root).
        "--no-D",
        "--chmod=Fug-s",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    cmd.push(format!("{}/", files.display()));
    cmd.push(format!("{}/", to.display()));
    cmd
}

/// Copies `files` into a new folder `name` in this person's home folder.
/// `needed` is their size, for the percentage. Returns what to say.
pub fn bring_back(
    files: &Path,
    person: &Person,
    name: &str,
    needed: Option<u64>,
    runner: &mut dyn Runner,
) -> Result<String> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let finished = person.home.join(name);
    let working = person.home.join(format!("{name}{NOT_COMPLETE}"));
    let cmd = rsync(files, &working);
    if runner.dry() {
        runner.run(&cmd)?;
        return Ok("Only a test: nothing was copied.".to_string());
    }
    let couldnt = || format!("Not restored: couldn't make {}", working.display());
    let you = std::fs::metadata(&person.home).with_context(couldnt)?;
    std::fs::create_dir(&working).with_context(couldnt)?;
    let on_disk = std::fs::File::open(&working).with_context(couldnt)?;

    let mut progress = crate::progress::Ticker::new();
    progress.step("Restoring your files", None, None);
    if let Some(needed) = needed {
        progress.will_copy(&working, needed);
    }
    // Ctrl+C stops rsync; bunny stays to say where that leaves things.
    let careful = crate::interrupt::Careful::start();
    let copied = runner.run_quiet(&cmd, &mut |_| {});
    drop(careful);
    // rsync gave the folder the owner of the backup's /home, which is root.
    let yours = std::os::unix::fs::chown(&working, Some(you.uid()), Some(you.gid()))
        .and_then(|()| std::fs::set_permissions(&working, PermissionsExt::from_mode(0o700)));
    let (ok, said) = copied?;
    if !ok {
        progress.finish();
        return Err(anyhow!(not_complete(&said, &working)));
    }
    progress.step("Writing the last of it to your disk", None, None);
    yours
        .and_then(|()| copy::write_out(&on_disk))
        .and_then(|()| std::fs::rename(&working, &finished))
        .with_context(|| {
            format!(
                "Not restored: your disk stopped answering at the very end. The backup is as \
                 it was.\n  What was copied is in:\n    {}",
                working.display()
            )
        })?;
    progress.finish();

    let mut out = format!(
        "✓ Restored your files to a new folder:\n  {}\n  \
         Move what you need to where you want it. The backup is still on the drive.",
        finished.display()
    );
    if let Some(theirs) = someone_elses(&finished, you.uid()) {
        out.push_str(&format!(
            "\n⚠ You may not be able to open them: they belong to user number {theirs},\n  \
             and here you're number {}. If they're your files, this fixes it:\n    \
             {} chown -R {}: '{}'",
            you.uid(),
            crate::security::admin(),
            person.name,
            finished.display().to_string().replace('\'', r"'\''")
        ));
    }
    Ok(out)
}

/// The number of the user the restored home folders belong to, when none of
/// them is yours.
fn someone_elses(restored: &Path, you: u32) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    let owners: Vec<u32> = std::fs::read_dir(restored)
        .ok()?
        .flatten()
        .filter_map(|entry| entry.metadata().ok())
        .filter(|meta| meta.is_dir())
        .map(|meta| meta.uid())
        .collect();
    if owners.contains(&you) {
        return None;
    }
    // root's are things like lost+found, never somebody's home folder.
    owners.into_iter().find(|owner| *owner != 0)
}

/// What to say when not every file arrived. On a full disk the new folder is
/// removed, or the whole system would be short of room. Otherwise it stays:
/// a drive that's dying may not be read a second time.
fn not_complete(said: &str, working: &Path) -> String {
    if said.contains("No space left on device") {
        let removed = match std::fs::remove_dir_all(working) {
            Ok(()) => "What was copied was removed again.".to_string(),
            Err(_) => format!(
                "What was copied couldn't be removed: delete {}",
                working.display()
            ),
        };
        return format!(
            "Not restored: your disk is full. {removed}\n  \
             The backup is as it was. Make room first, or copy only what you need by hand."
        );
    }
    let unread = couldnt_read(said);
    let why = if crate::interrupt::happened() {
        "you stopped it (Ctrl+C).".to_string()
    } else if unread.is_empty() {
        "it stopped halfway. Was the drive unplugged?".to_string()
    } else {
        const SHOW: usize = 5;
        let mut why = format!(
            "{} couldn't be read from the drive:",
            crate::words::count(unread.len(), "file or folder", "files or folders")
        );
        for path in unread.iter().take(SHOW) {
            why.push_str(&format!("\n    {path}"));
        }
        if unread.len() > SHOW {
            why.push_str(&format!("\n    and {} more", unread.len() - SHOW));
        }
        why.push_str(
            "\n  If the drive was unplugged, plug it in and run the same command again. If it \
             wasn't, the drive may be failing: an older backup on it may still have them.",
        );
        why
    };
    format!(
        "Not everything was restored: {why}\n  \
         What did arrive is in:\n    {}\n  \
         Running the command again starts over in another folder. Delete this one once you \
         don't need it.",
        working.display()
    )
}

/// The files rsync couldn't read: `rsync: [sender] send_files failed to open
/// "/mnt/…/film": Input/output error (5)`.
fn couldnt_read(said: &str) -> Vec<&str> {
    said.lines()
        .filter(|line| line.starts_with("rsync: [sender]"))
        .filter_map(|line| line.split('"').nth(1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drive with these backups, each as `<computer>/<time>`.
    fn drive_with(backups: &[&str]) -> tempfile::TempDir {
        let drive = tempfile::tempdir().unwrap();
        for backup in backups {
            let home = drive.path().join(FOLDER).join(backup).join("home/you");
            std::fs::create_dir_all(home).unwrap();
        }
        drive
    }

    #[test]
    fn each_computer_with_its_newest_backup_first() {
        let drive = drive_with(&[
            "laptop/20261227-120000",
            "laptop/20261228-120000",
            "laptop/20261229-120000.unfinished",
            "desktop 2/20261201-080000",
            "never-finished/20261229-120000.unfinished",
            "\u{1b}[2Jhidden/20261229-120000",
        ]);
        std::os::unix::fs::symlink("/", drive.path().join(FOLDER).join("link")).unwrap();
        let found = computers(drive.path()).unwrap();
        let shown: Vec<(&str, usize)> = found
            .iter()
            .map(|c| (c.name.as_str(), c.backups.len()))
            .collect();
        assert_eq!(shown, [("desktop 2", 1), ("laptop", 2)]);
        assert_eq!(found[1].backups[0], "20261228-120000");
    }

    #[test]
    fn without_a_finished_backup_it_says_what_is_there() {
        let why = |drive: &tempfile::TempDir| computers(drive.path()).unwrap_err().to_string();
        let none = why(&tempfile::tempdir().unwrap());
        assert!(none.contains("there's no backup in"), "{none}");
        let cut_short = why(&drive_with(&[
            "laptop/20261229-120000.unfinished",
            "pc/20261228-120000.unfinished",
        ]));
        assert!(
            cut_short.contains("laptop/20261229-120000.unfinished\n"),
            "{cut_short}"
        );
    }

    #[test]
    fn a_link_instead_of_files_isnt_followed() {
        let drive = drive_with(&["laptop/20261228-120000"]);
        assert!(files_of(drive.path(), "laptop", "20261228-120000").is_ok());
        let backup = drive.path().join(FOLDER).join("laptop/20261229-120000");
        std::fs::create_dir(&backup).unwrap();
        std::os::unix::fs::symlink("/etc", backup.join("home")).unwrap();
        assert!(files_of(drive.path(), "laptop", "20261229-120000").is_err());
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let home = tempfile::tempdir().unwrap();
        let free = || free_name(home.path(), "laptop 2026-12-28");
        assert_eq!(free(), "laptop 2026-12-28");
        std::fs::create_dir(home.path().join(free())).unwrap();
        assert_eq!(free(), "laptop 2026-12-28 2");
        // One that was stopped halfway isn't gone on with either.
        std::fs::create_dir(home.path().join("laptop 2026-12-28 2 (not complete)")).unwrap();
        assert_eq!(free(), "laptop 2026-12-28 3");
    }

    #[test]
    fn the_usual_name_has_the_computer_and_the_day() {
        // Noon UTC on December 28: that day in every time zone up to +11.
        let name = usual_name("laptop", 1_798_459_200);
        assert!(name.starts_with("laptop 2026-12-2"), "{name}");
        assert_eq!(name.len(), "laptop 2026-12-28".len());
        assert_eq!(bad_name(&name), None);
    }

    #[test]
    fn a_name_cant_lead_somewhere_else() {
        for bad in ["", "../you", "/etc", "..", ".hidden", "a\u{1b}[2J"] {
            assert!(bad_name(bad).is_some(), "{bad:?}");
        }
        assert_eq!(bad_name("Old laptop (été)"), None);
    }

    #[test]
    fn room_for_the_system_is_left() {
        const GIB: u64 = 1024 * 1024 * 1024;
        assert_eq!(wont_fit(Some(3 * GIB), Some(5 * GIB)), None);
        let why = wont_fit(Some(3 * GIB), Some(3 * GIB + 1)).unwrap();
        assert!(why.contains("needs 3.0 GB, and your disk has 3.0 GB free"));
        assert_eq!(wont_fit(None, Some(GIB)), None);
    }

    /// Stands in for rsync: "copies" one file, then says `said`.
    struct FakeRsync(&'static str);

    impl Runner for FakeRsync {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            panic!("ran {cmd:?}");
        }

        fn run_quiet(&mut self, cmd: &[String], _: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
            let to = Path::new(cmd.last().unwrap());
            std::fs::create_dir_all(to.join("you")).unwrap();
            std::fs::write(to.join("you/notes.txt"), "from the backup").unwrap();
            Ok((self.0.is_empty(), self.0.to_string()))
        }
    }

    /// Restores into a home folder; returns it and what bunny said.
    fn restore(said: &'static str) -> (tempfile::TempDir, String) {
        let home = tempfile::tempdir().unwrap();
        let person = Person {
            name: "you".to_string(),
            home: home.path().to_path_buf(),
        };
        let files = Path::new("/mnt/backup");
        let said = match bring_back(files, &person, "laptop", None, &mut FakeRsync(said)) {
            Ok(text) => text,
            Err(err) => format!("{err:#}"),
        };
        (home, said)
    }

    #[test]
    fn a_whole_one_gets_its_name() {
        let (home, said) = restore("");
        assert!(said.starts_with("✓ Restored your files"), "{said}");
        assert!(home.path().join("laptop/you/notes.txt").is_file());
        assert!(!home.path().join("laptop (not complete)").exists());
        assert!(!said.contains("chown"), "they're yours: {said}");
    }

    #[test]
    fn one_with_files_missing_never_looks_whole() {
        for (rsync_said, why) in [
            (
                "rsync: [sender] send_files failed to open \"/mnt/b/film\": Input/output error \
                 (5)\nrsync error: some files/attrs were not transferred (code 23) at main.c",
                "1 file or folder couldn't be read from the drive:\n    /mnt/b/film",
            ),
            (
                "rsync error: unexplained error (code 255)",
                "stopped halfway",
            ),
        ] {
            let (home, said) = restore(rsync_said);
            assert!(said.starts_with("Not everything was restored: "), "{said}");
            assert!(said.contains(why), "{said}");
            assert!(!home.path().join("laptop").exists());
            let kept = home.path().join("laptop (not complete)/you/notes.txt");
            assert!(kept.is_file(), "what arrived is kept");
        }
    }

    #[test]
    fn a_full_disk_gets_its_room_back() {
        let (home, said) = restore(
            "rsync: [receiver] write failed on \"/home/you/film\": No space left on device (28)",
        );
        assert!(said.contains("your disk is full"), "{said}");
        assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
    }

    #[test]
    fn nothing_from_the_drive_runs_as_someone_else() {
        let cmd = rsync(Path::new("/b/home"), Path::new("/home/you/laptop"));
        assert!(cmd.contains(&"--chmod=Fug-s".to_string()));
        assert!(cmd.contains(&"--no-D".to_string()));
        assert!(cmd.ends_with(&["/b/home/".to_string(), "/home/you/laptop/".to_string()]));
    }

    #[test]
    fn files_of_another_user_are_pointed_out() {
        use std::os::unix::fs::MetadataExt;
        let restored = tempfile::tempdir().unwrap();
        std::fs::create_dir(restored.path().join("you")).unwrap();
        let owner = restored.path().metadata().unwrap().uid();
        assert_eq!(someone_elses(restored.path(), owner), None);
        // Tests may run as root, whose folders aren't anybody's home.
        let expected = (owner != 0).then_some(owner);
        assert_eq!(someone_elses(restored.path(), owner + 1), expected);
    }
}
