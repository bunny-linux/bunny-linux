//! Which drives one btrfs is spread over.
//!
//! btrfs can join several drives into one. `lsblk` and `findmnt` then name
//! only one of them, and the others look as if nobody uses them. The kernel
//! knows better: `/sys/fs/btrfs/<uuid>/devices/` lists every device of each
//! btrfs that's mounted, and anyone may read it.

use std::path::Path;

/// The devices of each mounted btrfs that's on more than one, by the
/// kernel's names (`sda1`, `dm-0`).
pub fn mounted(root: &Path) -> Vec<Vec<String>> {
    names_in(&root.join("sys/fs/btrfs"))
        .iter()
        .map(|uuid| names_in(&root.join("sys/fs/btrfs").join(uuid).join("devices")))
        .filter(|devices| devices.len() > 1)
        .collect()
}

/// The names in a folder, in order. None when it isn't there: no btrfs is
/// mounted, or it's one of the other things the kernel keeps there.
fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// For tests: a computer where one btrfs is on all of `devices`.
#[cfg(test)]
pub fn pretend(root: &Path, devices: &[&str]) {
    let folder = root.join("sys/fs/btrfs").join(devices[0]).join("devices");
    std::fs::create_dir_all(&folder).unwrap();
    for device in devices {
        std::fs::write(folder.join(device), "").unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_the_ones_on_several_drives() {
        let root = tempfile::tempdir().unwrap();
        assert!(mounted(root.path()).is_empty());
        std::fs::create_dir_all(root.path().join("sys/fs/btrfs/features")).unwrap();
        pretend(root.path(), &["nvme0n1p2"]);
        assert!(mounted(root.path()).is_empty());
        pretend(root.path(), &["sdb", "dm-0"]);
        assert_eq!(mounted(root.path()), [["dm-0", "sdb"]]);
    }
}
