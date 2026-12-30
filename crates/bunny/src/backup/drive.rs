//! Whether a folder is on a drive that can hold backups.
//!
//! It has to be on a drive of its own: not the one your files are on (a
//! dead drive would take both), nor the one the system runs from. A folder
//! where a drive *should* be, but isn't mounted, is on the system's drive
//! too, so that common mistake is caught here instead of filling it up.

use std::path::Path;

use anyhow::{bail, Result};

use crate::apply::Runner;

/// The formats that keep owners, permissions and links, and that the VM
/// test `backup-to-a-drive` copies to.
const FORMATS: [&str; 2] = ["ext4", "btrfs"];

/// What a folder is on.
#[derive(Debug, PartialEq)]
struct On {
    /// The file system's name (`ext4`, `exfat`…).
    format: String,
    /// The whole disks under it (`sda`), below any partition or encryption.
    /// Empty for a network folder or a file used as a disk.
    disks: Vec<String>,
}

/// Stops with why, in plain words, when `folder` can't hold backups of the
/// files in `home`. Changes nothing.
pub fn check(folder: &Path, home: &Path, system: &Path, runner: &mut dyn Runner) -> Result<()> {
    let to = what_is_under(folder, runner)?;
    let mut in_use = what_is_under(home, runner)?.disks;
    in_use.extend(what_is_under(system, runner)?.disks);
    match problem(folder, &to, &in_use) {
        Some(why) => bail!("Not backed up: {why}\n  Nothing was changed."),
        None => Ok(()),
    }
}

fn problem(folder: &Path, to: &On, in_use: &[String]) -> Option<String> {
    let shown = folder.display();
    if to.disks.is_empty() {
        return Some(format!(
            "{shown} isn't on a drive of this computer.\n  \
             Backups to a network folder or another computer aren't possible yet."
        ));
    }
    if to.disks.iter().any(|d| in_use.contains(d)) {
        return Some(format!(
            "{shown} is on the same drive as your system or your files, so a dead drive \
             would take the backup too.\n  \
             If you meant another drive, it isn't mounted there yet. To see your drives:\n    \
             lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS\n  \
             Then:\n    {} mount /dev/<your drive's partition> {shown}",
            crate::security::admin()
        ));
    }
    if !FORMATS.contains(&to.format.as_str()) {
        return Some(format!(
            "the drive at {shown} is formatted as {}, and bunny can only back up to \
             ext4 and btrfs drives for now.\n  \
             Others (like a Windows drive) can't keep your files' owners and permissions \
             the same way. They're planned.",
            to.format
        ));
    }
    None
}

fn what_is_under(path: &Path, runner: &mut dyn Runner) -> Result<On> {
    let path = path.display().to_string();
    // -v leaves the subvolume off: "/dev/sda1", not "/dev/sda1[/@home]".
    let found = ask(
        runner,
        &["findmnt", "-nvro", "SOURCE,FSTYPE", "--target", &path],
    )?;
    let mut words = found.split_whitespace();
    let (Some(source), Some(format)) = (words.next(), words.next()) else {
        bail!("Not backed up: couldn't tell which drive {path} is on. Nothing was changed.");
    };
    let disks = if source.starts_with("/dev/") {
        // -s goes from the partition down to the disk it's on.
        whole_disks(&ask(runner, &["lsblk", "-nslo", "NAME,TYPE", source])?)
    } else {
        Vec::new()
    };
    Ok(On {
        format: format.to_string(),
        disks,
    })
}

/// What a command that only reads printed (nothing when it failed).
fn ask(runner: &mut dyn Runner, cmd: &[&str]) -> Result<String> {
    let cmd: Vec<String> = cmd.iter().map(|s| s.to_string()).collect();
    Ok(runner.output(&cmd)?.unwrap_or_default())
}

/// The lines of `lsblk -nslo NAME,TYPE` that are whole disks.
fn whole_disks(lsblk: &str) -> Vec<String> {
    lsblk
        .lines()
        .filter_map(|line| line.trim().rsplit_once(char::is_whitespace))
        .filter(|(_, kind)| *kind == "disk")
        .map(|(name, _)| name.trim().to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers findmnt and lsblk for a computer whose encrypted system is
    /// on nvme0n1, with other drives mounted in /mnt.
    struct Computer;

    impl Runner for Computer {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            panic!("ran {cmd:?}");
        }

        fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
            let said = match cmd.last().unwrap().as_str() {
                "/" | "/home" | "/mnt/not-mounted" => "/dev/mapper/root btrfs\n",
                "/mnt/usb" => "/dev/sda1 ext4\n",
                "/mnt/windows" => "/dev/sdb1 exfat\n",
                "/mnt/nas" => "nas:/files nfs4\n",
                "/dev/mapper/root" => "root crypt\nnvme0n1p2 part\nnvme0n1 disk\n",
                "/dev/sda1" => "sda1 part\nsda  disk\n",
                "/dev/sdb1" => "sdb1 part\nsdb  disk\n",
                other => panic!("asked about {other}"),
            };
            Ok(Some(said.to_string()))
        }
    }

    fn answer(folder: &str) -> Result<(), String> {
        check(
            Path::new(folder),
            Path::new("/home"),
            Path::new("/"),
            &mut Computer,
        )
        .map_err(|err| err.to_string())
    }

    #[test]
    fn another_drive_is_fine() {
        assert_eq!(answer("/mnt/usb"), Ok(()));
    }

    #[test]
    fn a_drive_that_isnt_mounted_never_fills_the_system_s() {
        let why = answer("/mnt/not-mounted").unwrap_err();
        assert!(why.contains("/mnt/not-mounted is on the same drive as your system"));
        assert!(why.contains("mount /dev/<your drive's partition> /mnt/not-mounted"));
        assert!(why.ends_with("Nothing was changed."), "{why}");
    }

    #[test]
    fn other_formats_and_network_folders_are_refused_in_plain_words() {
        let why = answer("/mnt/windows").unwrap_err();
        assert!(why.contains("is formatted as exfat"), "{why}");
        let why = answer("/mnt/nas").unwrap_err();
        assert!(why.contains("network folder"), "{why}");
    }
}
