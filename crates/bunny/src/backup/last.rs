//! When your files were last backed up, for `bunny status`.
//!
//! The drive is usually unplugged, so bunny writes it down on this computer
//! after each backup that finished. In `/var/log`, which a Bunny install
//! keeps out of the system's generations: undoing an update doesn't undo
//! the backup made after it.

use std::path::Path;

/// One line: the name of the newest finished backup (`YYYYMMDD-HHMMSS`, UTC).
const RECORD: &str = "var/log/bunny/last-backup";

/// There when the last backup that bunny started by itself failed.
const FAILED: &str = "var/log/bunny/last-backup-failed";

/// The last backup is this old (seconds) before `bunny status` warns.
pub const LATE_AFTER: i64 = 7 * 86_400;

/// What `bunny status` shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// When the last backup was started (seconds since 1970), if there was one.
    pub made: Option<i64>,
    /// The config names a drive. Without one, backups are something you do
    /// now and then by hand, and an old one is no reason to warn.
    pub drive_named: bool,
    /// The last one bunny started by itself didn't work.
    pub failed: bool,
}

impl Shown {
    pub fn late(&self, now: i64) -> bool {
        self.drive_named && self.made.is_none_or(|made| now - made > LATE_AFTER)
    }
}

/// Nothing for someone who never made a backup and names no drive.
pub fn shown(root: &Path, drive_named: bool) -> Option<Shown> {
    let made = std::fs::read_to_string(root.join(RECORD))
        .ok()
        .and_then(|name| crate::earlier::stamp_time(name.trim()));
    (drive_named || made.is_some()).then_some(Shown {
        made,
        drive_named,
        failed: drive_named && root.join(FAILED).exists(),
    })
}

/// Writes down that the backup called `name` is finished.
pub fn record(root: &Path, name: &str) -> std::io::Result<()> {
    let path = root.join(RECORD);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Readable for everyone: `bunny status` runs as your user.
    crate::atomic::write_with_mode(&path, format!("{name}\n"), 0o644)?;
    match std::fs::remove_file(root.join(FAILED)) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

/// Writes down that a backup bunny started by itself failed, until the next
/// one that works.
pub fn record_failure(root: &Path) -> std::io::Result<()> {
    let path = root.join(FAILED);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;

    #[test]
    fn the_newest_backup_is_remembered() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        assert_eq!(shown(r, false), None, "nothing to say");
        assert_eq!(shown(r, true).unwrap().made, None);
        record(r, "20261230-120000").unwrap();
        record(r, "20270101-190500").unwrap();
        let made = crate::earlier::stamp_time("20270101-190500");
        assert!(made.is_some());
        for drive_named in [true, false] {
            assert_eq!(
                shown(r, drive_named),
                Some(Shown {
                    made,
                    drive_named,
                    failed: false
                })
            );
        }
    }

    #[test]
    fn a_failure_counts_until_a_backup_works() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        record(r, "20261230-120000").unwrap();
        record_failure(r).unwrap();
        let after = shown(r, true).unwrap();
        assert!(after.failed && after.made.is_some());
        record(r, "20261230-130000").unwrap();
        assert!(!shown(r, true).unwrap().failed);
    }

    #[test]
    fn a_damaged_note_is_no_backup() {
        let root = tempfile::tempdir().unwrap();
        record(root.path(), "").unwrap();
        assert_eq!(shown(root.path(), false), None);
        assert!(shown(root.path(), true).unwrap().late(0));
    }

    #[test]
    fn it_warns_after_a_week_and_only_when_a_drive_is_named() {
        let now = 1_798_000_000;
        let late = |age: i64, drive_named| {
            Shown {
                made: Some(now - age),
                drive_named,
                failed: false,
            }
            .late(now)
        };
        assert!(!late(7 * DAY, true));
        assert!(late(7 * DAY + 1, true));
        assert!(!late(400 * DAY, false));
    }
}
