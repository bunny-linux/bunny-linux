//! Syncing the package tree at most once a day.
//!
//! Gentoo's mirrors ask for at most one sync a day, and a mirror can ban a
//! computer for a while if it syncs much more often. So `bunny update` skips
//! the sync when the tree was synced less than [`ONCE_A_DAY`] ago, says so,
//! and uses the tree it has. `bunny update --sync` syncs anyway.
//!
//! "Last synced" is the newest of:
//! - the files a sync touches in the Gentoo tree (`metadata/timestamp.chk`,
//!   `.git/FETCH_HEAD`, `.git/HEAD`; the same ones `bunny status` reads),
//!   so a sync done by hand (`emerge --sync`) or by the installer counts;
//! - [`RECORD`], which bunny touches after each sync it runs. The tree's own
//!   files can be older than the download: rsync and emerge-webrsync keep the
//!   mirror's time on `timestamp.chk` (up to a day old for webrsync), and a
//!   sync that finds nothing new changes no file at all. The record is when
//!   this computer last really asked the mirror.

use std::path::Path;

use anyhow::{Context, Result};

/// Touched after each sync bunny runs.
pub const RECORD: &str = "var/lib/bunny/last-sync";

/// How long a sync counts as fresh: one day, the mirrors' own rule. Gentoo
/// also makes its tree snapshots once a day, so syncing sooner rarely
/// brings anything new.
pub const ONCE_A_DAY: i64 = 24 * 3_600;

/// A time this far in the future (a wrong clock, a file from another
/// computer) isn't trusted: bunny syncs rather than skip forever.
const CLOCK_SLACK: i64 = 10 * 60;

/// When this computer last synced the package tree, as seconds since 1970.
pub fn last_sync(root: &Path) -> Option<i64> {
    let record = std::fs::metadata(root.join(RECORD))
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64);
    crate::status::tree_synced(root).max(record)
}

/// The time of the last sync when `bunny update` should skip syncing now:
/// it was less than a day before `now`, and `force` (`--sync`) isn't set.
pub fn skip(root: &Path, now: i64, force: bool) -> Option<i64> {
    if force {
        return None;
    }
    let synced = last_sync(root)?;
    (synced <= now + CLOCK_SLACK && now - synced < ONCE_A_DAY).then_some(synced)
}

/// Notes that bunny just synced, so the next update can skip it.
pub fn record(root: &Path) -> Result<()> {
    let path = root.join(RECORD);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("Couldn't create {}", dir.display()))?;
    }
    std::fs::write(
        &path,
        "bunny update synced the package tree at this file's time.\n",
    )
    .with_context(|| format!("Couldn't write {}", path.display()))
}

/// What `bunny update` says when it skips the sync.
pub fn skip_message(synced: i64, now: i64) -> String {
    let when = match crate::rollback::epoch_local_time_today(synced, now) {
        Some(t) if t.contains(", ") => format!("on {t}"),
        Some(t) => format!("at {t}"),
        None => crate::status::ago(now - synced),
    };
    format!(
        "The package tree was synced {when}, so bunny uses that.\n  \
         Gentoo's mirrors ask for at most one sync a day. To sync anyway: bunny update --sync"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn now() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    }

    /// A fake root whose Gentoo tree was synced `secs_ago` seconds ago.
    fn tree_synced(secs_ago: i64) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let path = dir
            .path()
            .join("var/db/repos/gentoo/metadata/timestamp.chk");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "Sun, 16 Nov 2026 00:45:01 +0000\n").unwrap();
        set_age(&path, secs_ago);
        dir
    }

    fn set_age(path: &Path, secs_ago: i64) {
        let when = UNIX_EPOCH + Duration::from_secs((now() - secs_ago) as u64);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(when)
            .unwrap();
    }

    #[test]
    fn a_recent_sync_is_used() {
        let root = tree_synced(3 * 3_600);
        let now = now();
        let synced = skip(root.path(), now, false).expect("skipped");
        assert!((now - synced - 3 * 3_600).abs() < 5);
    }

    #[test]
    fn an_old_tree_is_synced() {
        let root = tree_synced(2 * 86_400);
        assert_eq!(skip(root.path(), now(), false), None);
        let root = tree_synced(ONCE_A_DAY + 60);
        assert_eq!(skip(root.path(), now(), false), None);
    }

    #[test]
    fn a_missing_tree_is_synced() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(skip(root.path(), now(), false), None);
    }

    #[test]
    fn sync_flag_syncs_anyway() {
        let root = tree_synced(60);
        assert_eq!(skip(root.path(), now(), true), None);
    }

    #[test]
    fn a_time_in_the_future_isnt_trusted() {
        let root = tree_synced(-86_400);
        assert_eq!(skip(root.path(), now(), false), None);
    }

    #[test]
    fn bunnys_own_record_counts() {
        // The tree's files keep the mirror's (older) time; the record says
        // when bunny really synced.
        let root = tree_synced(30 * 3_600);
        assert_eq!(skip(root.path(), now(), false), None);
        record(root.path()).unwrap();
        assert!(skip(root.path(), now(), false).is_some());
        set_age(&root.path().join(RECORD), 2 * 86_400);
        assert_eq!(skip(root.path(), now(), false), None);
    }

    #[test]
    fn the_message_says_when_in_local_time_and_how_to_sync_anyway() {
        let now = 1_794_906_900; // Nov 17 2026, 09:15 UTC
        let synced = now - 3_600;
        let text = skip_message(synced, now);
        let when = crate::rollback::epoch_local_time_today(synced, now).unwrap();
        assert!(text.contains(&when), "{text}");
        assert!(
            text.starts_with("The package tree was synced at ")
                || text.starts_with("The package tree was synced on "),
            "{text}"
        );
        assert!(text.contains(", so bunny uses that."), "{text}");
        assert!(
            text.ends_with("To sync anyway: bunny update --sync"),
            "{text}"
        );
        // Another day names the day.
        let text = skip_message(now - 20 * 3_600, now + 5 * 86_400);
        assert!(text.contains("synced on Nov "), "{text}");
    }
}
