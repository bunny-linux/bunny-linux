//! Copies of your files on another drive (`bunny backup`).
//!
//! Each backup is a plain folder that holds all of `/home` as it was, so
//! any computer can open it without bunny:
//! `<drive>/Bunny backups/<computer>/<YYYYMMDD-HHMMSS>/home` (UTC, like
//! bunny's other names). rsync makes them: a file that didn't change is a
//! hard link to the one in the backup before, so it takes no room twice.
//!
//! Nothing already on the drive is touched, and nothing is formatted. A
//! backup is called [`UNFINISHED`] until all of it is on the drive, so one
//! that was cut short (the drive pulled out) never looks like a whole one.
//!
//! - [`drive`]: whether a folder is on a drive that can hold them.
//! - [`named`]: finding and mounting the drive that's named in the config.
//! - [`copy`]: making one.
//! - [`restore`]: bringing everything in one back, in a new folder.

pub mod copy;
pub mod drive;
pub mod named;
pub mod restore;

use std::path::{Path, PathBuf};

/// The folder bunny makes on the drive.
pub const FOLDER: &str = "Bunny backups";
/// What the name of one that isn't finished ends with.
pub const UNFINISHED: &str = ".unfinished";

/// Where this computer's backups go on the drive seen at `drive`.
pub fn folder_for(drive: &Path, root: &Path) -> PathBuf {
    let computer = crate::config::this_host(root)
        .filter(|name| crate::commands::valid_hostname(name))
        .unwrap_or_else(|| "this-computer".to_string());
    drive.join(FOLDER).join(computer)
}

/// The backups in a computer's folder, by name, oldest first.
#[derive(Debug, Default, PartialEq)]
pub struct Have {
    pub finished: Vec<String>,
    /// Cut short; their names still end in [`UNFINISHED`].
    pub unfinished: Vec<String>,
}

impl Have {
    /// Nothing was ever copied here.
    pub fn is_empty(&self) -> bool {
        self.finished.is_empty() && self.unfinished.is_empty()
    }
}

/// Reads what's there. Folders whose names aren't bunny's are left out
/// (and alone).
pub fn list(folder: &Path) -> Have {
    let mut have = Have::default();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return have;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let stamp = name.strip_suffix(UNFINISHED).unwrap_or(&name);
        if crate::earlier::stamp_time(stamp).is_none() {
            continue;
        }
        if name.ends_with(UNFINISHED) {
            have.unfinished.push(name);
        } else {
            have.finished.push(name);
        }
    }
    have.finished.sort();
    have.unfinished.sort();
    have
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_computer_has_its_own_folder() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("etc/conf.d")).unwrap();
        let conf = root.path().join("etc/conf.d/hostname");
        std::fs::write(&conf, "hostname=\"laptop\"\n").unwrap();
        let folder = folder_for(Path::new("/mnt/backup"), root.path());
        assert_eq!(folder, Path::new("/mnt/backup/Bunny backups/laptop"));
        // A name that would lead somewhere else isn't used as a folder.
        std::fs::write(&conf, "hostname=\"../../etc\"\n").unwrap();
        let folder = folder_for(Path::new("/mnt/backup"), root.path());
        assert_eq!(folder, Path::new("/mnt/backup/Bunny backups/this-computer"));
    }

    #[test]
    fn unfinished_ones_never_count_as_backups() {
        let folder = tempfile::tempdir().unwrap();
        for name in [
            "20261230-120000",
            "20261229-120000",
            "20261230-130000.unfinished",
            "holiday photos",
        ] {
            std::fs::create_dir(folder.path().join(name)).unwrap();
        }
        let have = list(folder.path());
        assert_eq!(have.finished, ["20261229-120000", "20261230-120000"]);
        assert_eq!(have.unfinished, ["20261230-130000.unfinished"]);
        assert!(list(Path::new("/nowhere/at/all")).is_empty());
    }
}
