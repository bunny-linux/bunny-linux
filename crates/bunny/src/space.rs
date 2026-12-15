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

/// The warning for the disk holding `path`, if it's nearly full.
pub fn check(path: &Path) -> Option<String> {
    let (total, free) = usage(path)?;
    warning(total, free)
}

fn size(bytes: u64) -> String {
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
    fn reads_a_real_disk() {
        let (total, free) = usage(Path::new("/")).unwrap();
        assert!(total > 0 && free <= total);
    }
}
