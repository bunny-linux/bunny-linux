//! Making one backup.
//!
//! rsync copies your bunny config and `/home` into a folder whose name ends
//! in `.unfinished`.
//! Only when everything is on the drive does it get its real name, so a
//! drive pulled out halfway leaves the backups before it whole. What an
//! unfinished one already has is compared the next time, and copied again
//! only when it's damaged.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::leave_out::LeftOut;
use super::{list, Have, UNFINISHED};
use crate::apply::Runner;
use crate::earlier::HOME;

/// How many unfinished backups are linked from. rsync takes 20 folders in
/// all, and stops when there are more.
const MOST_LINKS: usize = 10;

/// Your bunny config, with its host files, its lock and its history. With it
/// a new computer gets the same programs and settings, so it goes along.
pub const CONFIG: &str = "etc/bunny";

/// How rsync's work ended.
#[derive(Debug, PartialEq)]
enum End {
    /// Everything is there, except these files, which couldn't be read.
    Done { unread: Vec<String> },
    /// Cut short: the drive went away, it's full, or rsync was stopped.
    CutShort { full: bool },
}

/// What a backup needs to know before it starts.
#[derive(Debug)]
pub struct Room {
    /// The size of your files, if it could be measured.
    pub needed: Option<u64>,
    /// Free on the drive.
    pub free: Option<u64>,
}

/// Measures your files (without what's left out) and the drive: for the first backup, which copies
/// everything. Files with several names (hard links) count once, and a virtual
/// machine's disk counts what it takes, as in the copy.
pub fn room(
    root: &Path,
    left_out: &LeftOut,
    drive: &Path,
    runner: &mut dyn Runner,
) -> Result<Room> {
    let measure = [
        "du",
        "--summarize",
        "--one-file-system",
        "--block-size=1",
        "--exclude=.earlier-versions",
    ];
    let mut cmd: Vec<String> = measure.iter().map(|s| s.to_string()).collect();
    let home = root.join(HOME);
    for path in &left_out.paths {
        cmd.push(format!("--exclude={}", home.join(path).display()));
    }
    cmd.push(home.display().to_string());
    let needed = runner
        .output(&cmd)?
        .and_then(|said| said.split_whitespace().next()?.parse().ok());
    Ok(Room {
        needed,
        free: crate::space::usage(drive).map(|(_, free)| free),
    })
}

/// Why the first backup won't fit, or nothing when it does (or that isn't
/// known: then rsync finds out).
pub fn wont_fit(room: &Room) -> Option<String> {
    let (needed, free) = (room.needed?, room.free?);
    (needed >= free).then(|| {
        format!(
            "Not backed up: your files need {} and the drive has {} free.\n  \
             Nothing was changed. Use a bigger drive, make room on this one, or leave folders out\n  \
             (`leave_out` under [backup] in bunny.toml).",
            crate::space::size(needed),
            crate::space::size(free)
        )
    })
}

/// Makes the computer's folder on the drive. One that's a link (to
/// anywhere) is refused: bunny writes there as root.
pub fn make_folder(folder: &Path) -> Result<()> {
    let couldnt = || {
        format!(
            "Not backed up: couldn't make {} (is the drive read-only?). Nothing was copied",
            folder.display()
        )
    };
    let all = folder.parent().with_context(couldnt)?;
    for dir in [all, folder] {
        match std::fs::symlink_metadata(dir) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => bail!(
                "Not backed up: {} is there already, and isn't a folder.\n  \
                 Rename it, then run the same command again. Nothing was changed.",
                dir.display()
            ),
            Err(_) => std::fs::create_dir(dir).with_context(couldnt)?,
        }
    }
    Ok(())
}

/// Keeps a second `bunny backup` out of the same folder until the returned
/// file is dropped.
pub fn lock(folder: &Path) -> Result<std::fs::File> {
    use std::os::unix::io::AsRawFd;
    let file = std::fs::File::open(folder)
        .with_context(|| format!("Not backed up: couldn't open {}", folder.display()))?;
    // SAFETY: flock on a file descriptor we own.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        bail!("Another backup to this drive is running. Wait for it to finish, then try again.");
    }
    Ok(file)
}

/// Copies `what` ([`CONFIG`] or [`HOME`]) into the backup at `working`,
/// except the paths inside it that are `left_out`.
fn rsync(
    root: &Path,
    what: &str,
    left_out: &[String],
    working: &Path,
    folder: &Path,
    have: &Have,
) -> Vec<String> {
    let mut cmd: Vec<String> = [
        // In English, whatever the system's language: how_it_ended reads it.
        "env",
        "LC_ALL=C.UTF-8",
        "rsync",
        // Owners, permissions, times and links, as they are.
        "--archive",
        "--hard-links",
        "--numeric-ids",
        // A virtual machine's disk can say 100 GB and take 10: only what it
        // takes is written. `room` counts it that way too.
        "--sparse",
        // Not into other drives mounted in /home; it names the ones it skips.
        "-xx",
        "--info=mount1",
        "--exclude=/.earlier-versions",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    // The slash in front: only this one, not one with the same name deeper in.
    for path in left_out {
        cmd.push(format!("--exclude=/{path}"));
    }
    // A pulled drive or a power cut can leave a file with the right size and
    // date in an unfinished one, but not its contents. So then everything is
    // read and compared: slower, and only the next time.
    if !have.unfinished.is_empty() {
        cmd.push("--checksum".to_string());
    }
    // Files that are the same in one of these are linked, not copied.
    let newest_unfinished = have.unfinished.iter().rev().take(MOST_LINKS);
    for name in have.finished.last().into_iter().chain(newest_unfinished) {
        let before = folder.join(name).join(what);
        cmd.push(format!("--link-dest={}", before.display()));
    }
    // The slash: what's in the folder, not the folder itself.
    cmd.push(format!("{}/", root.join(what).display()));
    cmd.push(format!("{}/", working.join(what).display()));
    cmd
}

/// Reads how it ended from what rsync said. Its last line has the reason:
/// `rsync error: some files/attrs were not transferred (…) (code 23) at …`.
fn how_it_ended(ok: bool, said: &str) -> End {
    let has_code = |n: u8| said.contains(&format!("(code {n})"));
    // 23: some files weren't copied; 24: some were deleted meanwhile. That's
    // only a finished backup when the files couldn't be read here: a line
    // from the writing side means the drive has a problem.
    let writing_failed = said.contains("[receiver]") || said.contains("[generator]");
    if ok || has_code(24) || (has_code(23) && !writing_failed) {
        let unread = said
            .lines()
            .filter(|l| l.starts_with("rsync: [sender]") || l.starts_with("ERROR: "))
            .filter_map(|l| l.split('"').nth(1).or(l.split_whitespace().nth(1)))
            .map(str::to_string)
            .collect();
        return End::Done { unread };
    }
    End::CutShort {
        full: said.contains("No space left on device"),
    }
}

/// Folders inside /home that rsync left out because another drive or
/// subvolume is mounted there: `[sender] skipping mount-point dir games`.
fn other_drives(said: &str) -> Vec<&str> {
    said.lines()
        .filter_map(|l| l.strip_prefix("[sender] skipping mount-point dir "))
        .collect()
}

/// Waits until everything written to the drive is really on it. `on_drive`
/// has to be opened before the copying starts: Linux tells it about every
/// write that failed since then, and one opened later can miss some.
pub(super) fn write_out(on_drive: &std::fs::File) -> std::io::Result<()> {
    use std::os::unix::io::AsRawFd;
    // SAFETY: syncfs on a file descriptor we own.
    if unsafe { libc::syncfs(on_drive.as_raw_fd()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// Makes one backup, called `stamp`, in `folder` (this computer's, on the
/// drive), without what's `left_out`. Returns what to say; an error says it's
/// not backed up and why.
pub fn make(
    root: &Path,
    left_out: &LeftOut,
    folder: &Path,
    stamp: &str,
    runner: &mut dyn Runner,
) -> Result<String> {
    let have = list(folder);
    let working = folder.join(format!("{stamp}{UNFINISHED}"));
    let finished = folder.join(stamp);
    // The config first: it's there in a second. Someone who keeps theirs in
    // /home has no folder of it in /etc.
    let has_config = root.join(CONFIG).is_dir();
    let parts: &[&str] = if has_config { &[CONFIG, HOME] } else { &[HOME] };
    // `leave_out` is only about /home: the config always goes along whole.
    let copy = |what: &str| {
        let without: &[String] = if what == HOME { &left_out.paths } else { &[] };
        rsync(root, what, without, &working, folder, &have)
    };
    if runner.dry() {
        for &what in parts {
            runner.run(&copy(what))?;
        }
        return Ok("Only a test: nothing was copied.".to_string());
    }
    if finished.exists() || working.exists() {
        bail!(
            "Not backed up: another backup was started this very second.\n  \
             Nothing was changed. Run the same command again."
        );
    }
    let mut progress = crate::progress::Ticker::new();
    let doing = if have.unfinished.is_empty() {
        "Backing up your files"
    } else {
        "Backing up your files, after checking what the unfinished backup has"
    };
    progress.step(doing, None, None);
    // Ctrl+C stops du or rsync; bunny stays to say where that leaves things.
    let careful = crate::interrupt::Careful::start();
    // The first one copies everything, so it can say how far along it is. How
    // much a later one will copy isn't known before it has looked at every file.
    if have.is_empty() {
        let needed = room(root, left_out, folder, runner)
            .ok()
            .and_then(|r| r.needed);
        if crate::interrupt::happened() {
            bail!("Not backed up: you stopped it (Ctrl+C). Nothing was copied.");
        }
        if let Some(needed) = needed {
            progress.will_copy(folder, needed);
        }
    }
    std::fs::create_dir(&working).with_context(|| {
        format!(
            "Not backed up: couldn't write to {} (is the drive read-only?). Nothing was copied",
            folder.display()
        )
    })?;
    let on_drive = std::fs::File::open(folder)
        .with_context(|| format!("Not backed up: couldn't open {}", folder.display()))?;

    let mut unread = Vec::new();
    let mut skipped = Vec::new();
    for &what in parts {
        if what == CONFIG {
            // rsync makes only the last folder of a path. When this fails, so
            // does rsync, which says why.
            let _ = std::fs::create_dir(working.join("etc"));
        }
        let (ok, said) = runner.run_quiet(&copy(what), &mut |_| {})?;
        match how_it_ended(ok, &said) {
            End::Done { unread: more } => unread.extend(more),
            End::CutShort { full } => {
                progress.finish();
                bail!("{}", cut_short(full, &have, folder, &working));
            }
        }
        skipped.extend(
            other_drives(&said)
                .iter()
                .map(|dir| format!("/{what}/{dir}")),
        );
    }
    drop(careful);
    progress.step("Writing the last of it to the drive", None, None);
    write_out(&on_drive)
        .and_then(|()| std::fs::rename(&working, &finished))
        .and_then(|()| write_out(&on_drive))
        .context(
            "Not backed up: the drive stopped answering at the very end.\n  \
             Check that it's plugged in and mounted, then run the same command again",
        )?;
    // The new one has everything these had, except what's left out since.
    let old: Vec<PathBuf> = have.unfinished.iter().map(|n| folder.join(n)).collect();
    let not_removed: Vec<&PathBuf> = old
        .iter()
        .filter(|path| std::fs::remove_dir_all(path).is_err())
        .collect();
    let now = crate::earlier::stamp_time(stamp).unwrap_or_default();
    let thinned = super::thin::thin_out(folder, now, &mut progress, runner);
    progress.finish();

    let mut out = format!("✓ Backed up your files to:\n  {}", finished.display());
    if let Some((_, free)) = crate::space::usage(folder) {
        out.push_str(&format!(
            "\n  {} free on the drive, {} on it.",
            crate::space::size(free),
            crate::words::count(list(folder).finished.len(), "backup", "backups")
        ));
    }
    thinned.say(&mut out);
    // Said every time: a folder left out long ago is easy to forget.
    out.push_str(&left_out.lines());
    warn(
        &mut out,
        "Not in the backup, because another drive (or btrfs subvolume) is there",
        &skipped
            .into_iter()
            // The backup drive itself may be mounted inside /home.
            .filter(|dir| !folder.starts_with(dir))
            .collect::<Vec<_>>(),
    );
    warn(
        &mut out,
        "Not in the backup, because they couldn't be read",
        &unread,
    );
    for path in not_removed {
        warn(
            &mut out,
            "Couldn't remove an old unfinished backup",
            &[path.display().to_string()],
        );
    }
    Ok(out)
}

/// A ⚠ line and the first few of `what`; nothing when there are none.
pub(super) fn warn(out: &mut String, about: &str, what: &[String]) {
    const SHOW: usize = 5;
    if what.is_empty() {
        return;
    }
    out.push_str(&format!("\n⚠ {about}:"));
    for one in what.iter().take(SHOW) {
        out.push_str(&format!("\n    {one}"));
    }
    if what.len() > SHOW {
        out.push_str(&format!("\n    and {} more", what.len() - SHOW));
    }
}

/// What to say when it didn't finish. On a full drive the unfinished one is
/// removed, so whatever else the drive is for gets its room back.
fn cut_short(full: bool, have: &Have, folder: &Path, working: &Path) -> String {
    let before = match have.finished.len() {
        0 => String::new(),
        n => format!(
            "\n  The {} before it {} still whole.",
            crate::words::count(n, "backup", "backups"),
            if n == 1 { "is" } else { "are" }
        ),
    };
    if full {
        let removed = std::fs::remove_dir_all(working).is_ok();
        let room = if removed {
            "What was copied this time was removed again."
        } else {
            "What was copied this time couldn't be removed."
        };
        // First what's no backup at all: with only that on the drive, there
        // would be nothing else to delete.
        let to_delete = if !have.unfinished.is_empty() {
            format!(
                "\n  To make room, delete what's left of a backup that was cut short \
                 before:{}",
                paths(folder, &have.unfinished)
            )
        } else if let Some(oldest) = have.finished.first() {
            format!(
                "\n  To make room, delete a backup you don't need any more. The oldest:{}",
                paths(folder, std::slice::from_ref(oldest))
            )
        } else {
            String::new()
        };
        return format!("Not backed up: the drive is full. {room}{before}{to_delete}");
    }
    let why = if crate::interrupt::happened() {
        "you stopped it (Ctrl+C)"
    } else {
        "it stopped halfway. Was the drive unplugged?"
    };
    format!(
        "Not backed up: {why}{before}\n  \
         Check that the drive is plugged in (and mounted, if you gave its folder), then \
         run the same command again.\n  That one takes longer: it checks what's already on the drive, \
         and copies the rest."
    )
}

/// The full path of each of `names`, each on its own line.
fn paths(folder: &Path, names: &[String]) -> String {
    names
        .iter()
        .map(|name| format!("\n    {}", folder.join(name).display()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAMP: &str = "20261230-140500";

    /// Stands in for rsync: "copies" one file, then says `said`.
    struct FakeRsync {
        said: &'static str,
        /// Every command, in order.
        ran: Vec<Vec<String>>,
    }

    impl Runner for FakeRsync {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            panic!("ran {cmd:?}");
        }

        fn run_quiet(&mut self, cmd: &[String], _: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
            self.ran.push(cmd.to_vec());
            let to = Path::new(cmd.last().unwrap());
            std::fs::create_dir_all(to).unwrap();
            std::fs::write(to.join("notes.txt"), "hello").unwrap();
            Ok((!self.said.contains("(code "), self.said.to_string()))
        }
    }

    /// Runs one backup of the computer at `root`, without what's `left_out`,
    /// into a folder that already has `before`. Returns the folder, rsync's
    /// commands and what was said.
    fn backup_of(
        root: &Path,
        left_out: &LeftOut,
        before: &[&str],
        said: &'static str,
    ) -> (tempfile::TempDir, Vec<Vec<String>>, String) {
        let folder = tempfile::tempdir().unwrap();
        for name in before {
            std::fs::create_dir(folder.path().join(name)).unwrap();
        }
        let mut runner = FakeRsync {
            said,
            ran: Vec::new(),
        };
        let said = match make(root, left_out, folder.path(), STAMP, &mut runner) {
            Ok(text) => text,
            Err(err) => format!("{err:#}"),
        };
        (folder, runner.ran, said)
    }

    /// The same for a computer without a config in /etc: only `/home`.
    fn backup(before: &[&str], said: &'static str) -> (tempfile::TempDir, Vec<String>, String) {
        let root = tempfile::tempdir().unwrap();
        let (folder, ran, said) = backup_of(root.path(), &LeftOut::default(), before, said);
        (folder, ran.concat(), said)
    }

    #[test]
    fn a_finished_one_gets_its_name_and_replaces_the_unfinished() {
        let (folder, ran, said) = backup(
            &[
                "20261228-120000",
                "20261229-120000",
                "20261230-120000.unfinished",
            ],
            "",
        );
        let have = list(folder.path());
        assert_eq!(have.finished, ["20261228-120000", "20261229-120000", STAMP]);
        assert!(have.unfinished.is_empty());
        let links: Vec<&String> = ran.iter().filter(|a| a.contains("link-dest")).collect();
        assert_eq!(
            links.len(),
            2,
            "the newest one and the unfinished: {links:?}"
        );
        assert!(links[0].ends_with("20261229-120000/home"));
        assert!(links[1].ends_with("20261230-120000.unfinished/home"));
        assert!(said.starts_with("✓ Backed up your files to:"), "{said}");
        assert!(said.contains("3 backups on it"), "{said}");
    }

    #[test]
    fn your_bunny_config_goes_along() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(CONFIG)).unwrap();
        let (folder, ran, said) =
            backup_of(root.path(), &LeftOut::default(), &["20261229-120000"], "");
        let [config, home] = &ran[..] else {
            panic!("two folders to copy: {ran:?}");
        };
        // Each one is compared with its own folder in the backup before.
        for (cmd, what) in [(config, CONFIG), (home, HOME)] {
            let links = cmd.iter().find(|a| a.contains("link-dest")).unwrap();
            assert!(links.ends_with(&format!("20261229-120000/{what}")));
            assert!(cmd.last().unwrap().ends_with(&format!("/{what}/")));
            assert!(folder.path().join(STAMP).join(what).is_dir());
        }
        assert!(said.starts_with("✓ Backed up your files to:"), "{said}");
    }

    #[test]
    fn a_drive_that_stops_at_the_config_isnt_a_backup() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(CONFIG)).unwrap();
        let (folder, ran, said) = backup_of(
            root.path(),
            &LeftOut::default(),
            &[],
            "rsync: [receiver] write failed on \"/mnt/b\": No space left on device (28)\n\
             rsync error: error in file IO (code 11) at receiver.c(381)",
        );
        assert_eq!(ran.len(), 1, "it doesn't go on with /home");
        assert!(list(folder.path()).is_empty());
        assert!(said.starts_with("Not backed up: the drive is full."));
    }

    #[test]
    fn a_config_file_that_cant_be_read_is_named() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(CONFIG)).unwrap();
        let (_folder, _, said) = backup_of(
            root.path(),
            &LeftOut::default(),
            &[],
            "rsync: [sender] send_files failed to open \"/etc/bunny/bunny.toml\": Input/output error (5)\n\
             rsync error: some files/attrs were not transferred (code 23) at main.c(1338)",
        );
        assert!(said.contains("couldn't be read:\n    /etc/bunny/bunny.toml"));
    }

    #[test]
    fn many_unfinished_ones_arent_too_many_for_rsync() {
        let have = Have {
            finished: vec!["20261229-120000".into()],
            unfinished: (10..40)
                .map(|n| format!("20261230-1200{n}{UNFINISHED}"))
                .collect(),
        };
        let cmd = rsync(
            Path::new("/"),
            HOME,
            &[],
            Path::new("/to"),
            Path::new("/b"),
            &have,
        );
        let links = cmd.iter().filter(|a| a.contains("link-dest")).count();
        assert_eq!(links, 1 + MOST_LINKS);
        assert!(
            cmd.iter().any(|a| a.contains("20261230-120039")),
            "the newest"
        );
    }

    #[test]
    fn what_an_unfinished_one_has_is_read_not_trusted() {
        let compares = |before: &[&str]| backup(before, "").1.contains(&"--checksum".to_string());
        assert!(compares(&["20261229-120000", "20261230-120000.unfinished"]));
        assert!(!compares(&["20261229-120000"]), "slow, and not needed");
    }

    #[test]
    fn whats_left_out_isnt_copied_and_is_said_every_time() {
        let left_out = LeftOut {
            paths: vec!["ada/Downloads".into(), "you/Downloads".into()],
            there: vec!["~/Downloads".into()],
            not_there: vec!["~/Gmaes".into()],
        };
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(CONFIG)).unwrap();
        let (_folder, ran, said) = backup_of(root.path(), &left_out, &["20261229-120000"], "");
        let [config, home] = &ran[..] else {
            panic!("two folders to copy: {ran:?}");
        };
        for path in &left_out.paths {
            let exclude = format!("--exclude=/{path}");
            assert!(home.contains(&exclude), "{home:?}");
            assert!(!config.contains(&exclude), "only about /home: {config:?}");
        }
        assert!(
            said.contains("\n  Left out, as your config says: ~/Downloads\n"),
            "{said}"
        );
        assert!(
            said.contains("(check the spelling):\n    ~/Gmaes"),
            "{said}"
        );
    }

    #[test]
    fn empty_parts_of_a_file_take_no_room_on_the_drive() {
        let (_folder, ran, _) = backup(&[], "");
        assert!(ran.iter().any(|a| a == "--sparse"), "{ran:?}");
    }

    #[test]
    fn a_second_one_in_the_same_second_changes_nothing() {
        let (folder, ran, said) = backup(&[STAMP], "");
        assert!(
            ran.is_empty() && said.contains("this very second"),
            "{said}"
        );
        assert!(list(folder.path()).unfinished.is_empty());
    }

    #[test]
    fn a_drive_pulled_out_halfway_never_looks_like_a_backup() {
        let (folder, _, said) = backup(
            &["20261229-120000"],
            "rsync: [receiver] mkstemp \"/mnt/b\" failed: Input/output error (5)\n\
             rsync error: some files/attrs were not transferred (code 23) at main.c(1338)",
        );
        let have = list(folder.path());
        assert_eq!(have.finished, ["20261229-120000"]);
        assert_eq!(have.unfinished.len(), 1, "kept, to go on from");
        assert!(said.starts_with("Not backed up: it stopped halfway"));
        assert!(said.contains("The 1 backup before it is still whole."));
    }

    #[test]
    fn a_full_drive_gets_its_room_back() {
        let (folder, _, said) = backup(
            &["20261229-120000"],
            "rsync: [receiver] write failed on \"/mnt/b\": No space left on device (28)\n\
             rsync error: error in file IO (code 11) at receiver.c(381)",
        );
        assert!(list(folder.path()).unfinished.is_empty());
        assert!(said.starts_with("Not backed up: the drive is full."));
        assert!(said.contains("20261229-120000"), "names the oldest: {said}");
    }

    #[test]
    fn a_drive_kept_full_by_an_unfinished_one_says_so() {
        for before in [
            &["20261230-120000.unfinished"][..],
            &["20261229-120000", "20261230-120000.unfinished"],
        ] {
            let (folder, _, said) = backup(
                before,
                "rsync: [receiver] write failed on \"/mnt/b\": No space left on device (28)\n\
                 rsync error: error in file IO (code 11) at receiver.c(381)",
            );
            let left = folder.path().join("20261230-120000.unfinished");
            assert!(left.is_dir(), "never removed without a finished backup");
            assert!(
                said.ends_with(&format!("cut short before:\n    {}", left.display())),
                "{said}"
            );
        }
    }

    #[test]
    fn files_that_cant_be_read_are_named_and_the_rest_is_kept() {
        let (folder, _, said) = backup(
            &[],
            "[sender] skipping mount-point dir you/games\n\
             rsync: [sender] send_files failed to open \"/home/you/bad\": Input/output error (5)\n\
             rsync error: some files/attrs were not transferred (code 23) at main.c(1338)",
        );
        assert_eq!(list(folder.path()).finished, [STAMP]);
        assert!(said.contains("couldn't be read:\n    /home/you/bad"));
        assert!(said.contains("another drive (or btrfs subvolume) is there:\n    /home/you/games"));
    }

    #[test]
    fn files_deleted_meanwhile_are_no_problem() {
        let said = "file has vanished: \"/home/you/.cache/x\"\n\
                    rsync warning: some files vanished before they could be transferred (code 24)";
        assert_eq!(how_it_ended(false, said), End::Done { unread: vec![] });
    }

    #[test]
    fn ctrl_c_while_measuring_copies_nothing() {
        crate::interrupt::press_ctrl_c_in_this_test();
        let (folder, ran, said) = backup(&[], "");
        assert!(ran.is_empty(), "rsync never started: {ran:?}");
        assert!(list(folder.path()).is_empty());
        assert!(said.ends_with("Nothing was copied."), "{said}");
    }

    #[test]
    fn a_link_on_the_drive_isnt_followed() {
        let drive = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let all = drive.path().join(super::super::FOLDER);
        std::os::unix::fs::symlink(elsewhere.path(), &all).unwrap();
        let err = make_folder(&all.join("desktop")).unwrap_err().to_string();
        assert!(err.contains("isn't a folder"), "{err}");
        assert!(!elsewhere.path().join("desktop").exists());
    }

    #[test]
    fn the_first_one_is_measured_before_it_starts() {
        const GIB: u64 = 1024 * 1024 * 1024;
        let room = |needed, free| Room {
            needed: Some(needed),
            free: Some(free),
        };
        assert_eq!(wont_fit(&room(GIB, 2 * GIB)), None);
        let why = wont_fit(&room(3 * GIB, 2 * GIB)).unwrap();
        assert!(why.contains("need 3.0 GB and the drive has 2.0 GB free"));
    }
}
