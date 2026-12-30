//! How full the disk is, for a warning before it runs out (old generations
//! and Portage's caches are what usually fill it).

use std::path::Path;

/// Warn at this share of the disk used…
const WARN_PERCENT: u64 = 90;
/// …or when less than this is free, whichever comes first.
const WARN_FREE_BYTES: u64 = 5 * 1024 * 1024 * 1024;

/// Total and free bytes of the filesystem holding `path`.
pub fn usage(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c` is a valid C string and `stat` a valid out-pointer.
    if unsafe { libc::statvfs(c.as_ptr(), &mut stat) } != 0 {
        return None;
    }
    let block = stat.f_frsize as u64;
    Some((stat.f_blocks as u64 * block, stat.f_bavail as u64 * block))
}

/// The warning for a disk this full, or nothing when there's room.
pub fn warning(total: u64, free: u64) -> Option<String> {
    if total == 0 {
        return None;
    }
    let used_percent = (total.saturating_sub(free)) * 100 / total;
    if used_percent < WARN_PERCENT && free >= WARN_FREE_BYTES {
        return None;
    }
    Some(format!(
        "⚠ The disk is {used_percent}% full ({} free). Old generations usually take the \
         most room: `bunny clean --keep 3` removes all but the newest 3. More ways in the \
         Guide: Free up space.",
        size(free)
    ))
}

/// Below this much free room a switch or an update doesn't start: running out
/// halfway can leave programs half-installed.
pub const STOP_FREE_BYTES: u64 = 1024 * 1024 * 1024;

/// Why a switch or an update shouldn't start (`what`: "switch" or "update"),
/// or nothing when there's room. `free` is the free room on `place`;
/// `again` is the command to run once there's room (without backticks), and
/// `admin` the admin command ("sudo" or "doas") both commands start with.
pub fn stop(free: u64, place: &str, what: &str, again: &str, admin: &str) -> Option<String> {
    if free >= STOP_FREE_BYTES {
        return None;
    }
    let an = if what.starts_with('u') { "An" } else { "A" };
    Some(format!(
        "✗ The disk is full: only {} free on {place}. Nothing was changed.\n  \
         {an} {what} that runs out of room halfway can leave programs half-installed,\n  \
         so bunny stops before it starts.\n  \
         Free some space, then run `{admin} {again}` again:\n  \
         `{admin} bunny clean --keep 3` removes all but the newest 3 generations,\n  \
         which usually frees the most. More ways in the Guide: Free up space.",
        size(free)
    ))
}

/// [`stop`] for the system at `root`: the disk with the least room of the
/// system itself and the folder Portage builds in (`/var/tmp`).
pub fn stop_check(root: &Path, what: &str, again: &str, admin: &str) -> Option<String> {
    let (free, place) = [("", "/"), ("var/tmp", "/var/tmp")]
        .into_iter()
        .filter_map(|(sub, shown)| {
            let path = root.join(sub);
            usage(&path).map(|(_, free)| (free, shown))
        })
        .min_by_key(|(free, _)| *free)?;
    stop(free, place, what, again, admin)
}

/// The warning for the disk holding `path`, if it's nearly full.
pub fn check(path: &Path) -> Option<String> {
    let (total, free) = usage(path)?;
    warning(total, free)
}

/// A size as people read it: `3.2 GB`, or `512 MB` below a gigabyte.
pub fn size(bytes: u64) -> String {
    let gib = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gib >= 1.0 {
        format!("{gib:.1} GB")
    } else {
        format!("{} MB", bytes / (1024 * 1024))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn plenty_of_room_says_nothing() {
        assert_eq!(warning(500 * GB, 200 * GB), None);
        assert_eq!(warning(0, 0), None);
    }

    #[test]
    fn ninety_percent_or_under_5_gb_warns() {
        let w = warning(500 * GB, 40 * GB).unwrap();
        assert!(
            w.starts_with("⚠ The disk is 92% full (40.0 GB free)"),
            "{w}"
        );
        assert!(w.contains("bunny clean --keep 3"));
        // A small disk that's only 75% full, but with under 5 GB left.
        let w = warning(16 * GB, 4 * GB).unwrap();
        assert!(w.contains("75% full (4.0 GB free)"), "{w}");
        assert!(warning(16 * GB, GB / 2).unwrap().contains("512 MB free"));
    }

    #[test]
    fn under_1_gb_free_stops_a_switch() {
        let m = stop(40 * 1024 * 1024, "/", "switch", "bunny apply", "doas").unwrap();
        assert!(
            m.starts_with("✗ The disk is full: only 40 MB free on /. Nothing was changed."),
            "{m}"
        );
        assert!(m.contains("A switch that runs out of room halfway"), "{m}");
        assert!(m.contains("then run `doas bunny apply` again"), "{m}");
        assert!(m.contains("`doas bunny clean --keep 3`"), "{m}");
        assert!(m.contains("bunny clean --keep 3"), "{m}");
        let m = stop(GB / 2, "/var/tmp", "update", "bunny update", "doas").unwrap();
        assert!(m.contains("512 MB free on /var/tmp"), "{m}");
        assert!(m.contains("An update that runs out"), "{m}");
        assert_eq!(stop(GB, "/", "switch", "x", "doas"), None);
        assert_eq!(stop(200 * GB, "/", "switch", "x", "doas"), None);
    }

    #[test]
    fn every_stop_line_fits_80_columns() {
        let m = stop(0, "/var/tmp", "update", "bunny update", "doas").unwrap();
        for line in m.lines() {
            assert!(line.chars().count() <= 80, "{line}");
        }
    }

    #[test]
    fn a_real_disk_with_room_doesnt_stop() {
        // The test machine has more than 1 GB free; a missing root has no disk.
        if usage(Path::new("/")).is_some_and(|(_, free)| free >= STOP_FREE_BYTES) {
            assert_eq!(stop_check(Path::new("/"), "switch", "x", "doas"), None);
        }
        assert_eq!(
            stop_check(Path::new("/no/such/root"), "switch", "x", "doas"),
            None
        );
    }

    #[test]
    fn reads_a_real_disk() {
        let (total, free) = usage(Path::new("/")).unwrap();
        assert!(total > 0 && free <= total);
    }
}
