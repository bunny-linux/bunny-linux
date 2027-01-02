//! Whether a folder is on a drive that can hold backups.
//!
//! It has to be on a drive of its own: not the one your files are on (a
//! dead drive would take both), nor the one the system runs from. A folder
//! where a drive *should* be, but isn't mounted, is on the system's drive
//! too, so that common mistake is caught here instead of filling it up.

use std::path::Path;

use anyhow::{bail, Result};

use crate::apply::Runner;
use crate::joined_drives;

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
    let to = what_is_under(folder, system, runner)?;
    let in_use = disks_in_use(home, system, runner)?;
    match problem(folder, &to, &in_use) {
        Some(why) => bail!("Not backed up: {why}\n  Nothing was changed."),
        None => Ok(()),
    }
}

/// The same for a drive that isn't mounted yet (`/dev/sdb1`). Returns its
/// format.
pub fn check_device(
    device: &Path,
    home: &Path,
    system: &Path,
    runner: &mut dyn Runner,
) -> Result<String> {
    let shown = device.display().to_string();
    let format = ask(runner, &["lsblk", "-ndro", "FSTYPE", &shown])?
        .trim()
        .to_string();
    let disks = disks_under(&shown, system, runner)?;
    let in_use = disks_in_use(home, system, runner)?;
    // Without the system's own disks there's nothing to compare with.
    if disks.is_empty() || in_use.is_empty() {
        bail!("Not backed up: couldn't tell which drive {shown} is on. Nothing was changed.");
    }
    if disks.iter().any(|d| in_use.contains(d)) {
        bail!(
            "Not backed up: the drive named in your config ({shown}) is the one your system \
             or your files are on, so a dead drive would take the backup too.\n  \
             Nothing was changed. Name another drive under [backup]."
        );
    }
    if !FORMATS.contains(&format.as_str()) {
        bail!(
            "Not backed up: {}\n  Nothing was changed.",
            wrong_format(
                &format!("the drive named in your config ({shown})"),
                &format
            )
        );
    }
    Ok(format)
}

/// The disks that hold your files and the system.
fn disks_in_use(home: &Path, system: &Path, runner: &mut dyn Runner) -> Result<Vec<String>> {
    let mut disks = what_is_under(home, system, runner)?.disks;
    disks.extend(what_is_under(system, system, runner)?.disks);
    Ok(disks)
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
             If you meant another drive, it may not be mounted there. To see your drives:\n    \
             lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS\n  \
             Then:\n    {} mount /dev/<your drive's partition> {shown}",
            crate::security::admin()
        ));
    }
    if !FORMATS.contains(&to.format.as_str()) {
        return Some(wrong_format(&format!("the drive at {shown}"), &to.format));
    }
    None
}

fn wrong_format(drive: &str, format: &str) -> String {
    let format = match format {
        "" => "in a way bunny doesn't know",
        name => &format!("as {name}"),
    };
    format!(
        "{drive} is formatted {format}, and bunny can only back up to ext4 and btrfs \
         drives for now.\n  \
         Others (like a Windows drive) can't keep your files' owners and permissions \
         the same way. They're planned."
    )
}

fn what_is_under(path: &Path, system: &Path, runner: &mut dyn Runner) -> Result<On> {
    let path = path.display().to_string();
    // -v leaves the subvolume off: "/dev/sda1", not "/dev/sda1[/@home]".
    let found = ask(
        runner,
        &["findmnt", "-nvro", "SOURCE,FSTYPE", "--target", &path],
    )?;
    // With two drives mounted there, the last one is the one you see.
    let mut words = found.lines().last().unwrap_or_default().split_whitespace();
    let (Some(source), Some(format)) = (words.next(), words.next()) else {
        bail!("Not backed up: couldn't tell which drive {path} is on. Nothing was changed.");
    };
    let disks = if source.starts_with("/dev/") {
        disks_under(source, system, runner)?
    } else {
        Vec::new()
    };
    Ok(On {
        format: format.to_string(),
        disks,
    })
}

/// The whole disks a partition is on. When it's part of a mounted btrfs over
/// several drives, the disks of the other parts count too: its files can be
/// on any of them.
fn disks_under(device: &str, system: &Path, runner: &mut dyn Runner) -> Result<Vec<String>> {
    let mut parts = vec![device.to_string()];
    let joined = joined_drives::mounted(system);
    if !joined.is_empty() {
        // /dev/mapper/root is dm-0 to the kernel.
        let name = ask(runner, &["lsblk", "-ndo", "KNAME", device])?;
        let same_btrfs = joined
            .iter()
            .find(|all| all.iter().any(|d| d == name.trim()));
        parts.extend(
            same_btrfs
                .into_iter()
                .flatten()
                .map(|d| format!("/dev/{d}")),
        );
    }
    let mut disks = Vec::new();
    for part in &parts {
        // -s goes from the partition down to the disk it's on.
        let under = ask(runner, &["lsblk", "-nslo", "NAME,TYPE", part])?;
        disks.extend(whole_disks(&under));
    }
    Ok(disks)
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
    /// on nvme0n1, with other drives mounted in /mnt. Its `/` is a folder of
    /// the test, so what this computer has joined plays no part.
    struct Computer(tempfile::TempDir);

    impl Computer {
        fn new() -> Computer {
            Computer(tempfile::tempdir().unwrap())
        }
    }

    impl Runner for Computer {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            panic!("ran {cmd:?}");
        }

        fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
            let about = cmd.last().unwrap();
            let about = match about.strip_prefix(&self.0.path().display().to_string()) {
                Some("") => "/",
                Some(inside) => inside,
                None => about,
            };
            if cmd.contains(&"KNAME".to_string()) {
                let name = match about {
                    "/dev/mapper/root" => "dm-0",
                    other => other.trim_start_matches("/dev/"),
                };
                return Ok(Some(format!("{name}\n")));
            }
            if cmd.contains(&"FSTYPE".to_string()) {
                let format = match about {
                    "/dev/sda1" => "ext4\n",
                    "/dev/sdb1" => "exfat\n",
                    "/dev/nvme0n1p3" => "btrfs\n",
                    _ => "\n",
                };
                return Ok(Some(format.to_string()));
            }
            let said = match about {
                "/" | "/home" | "/mnt/not-mounted" => "/dev/mapper/root btrfs\n",
                "/mnt/usb" => "/dev/sda1 ext4\n",
                "/mnt/two-at-once" => "/dev/sda1 ext4\n/dev/mapper/root btrfs\n",
                "/mnt/windows" => "/dev/sdb1 exfat\n",
                "/mnt/nas" => "nas:/files nfs4\n",
                "/dev/mapper/root" | "/dev/dm-0" => "root crypt\nnvme0n1p2 part\nnvme0n1 disk\n",
                "/dev/sda1" => "sda1 part\nsda  disk\n",
                "/dev/sda2" => "sda2 part\nsda  disk\n",
                "/dev/sdb1" => "sdb1 part\nsdb  disk\n",
                "/dev/nvme0n1p3" => "nvme0n1p3 part\nnvme0n1 disk\n",
                "/dev/sdc1" => "sdc1 part\nsdc disk\n",
                "/dev/gone" => "",
                other => panic!("asked about {other}"),
            };
            Ok(Some(said.to_string()))
        }
    }

    fn answer(folder: &str) -> Result<(), String> {
        answer_on(&mut Computer::new(), folder)
    }

    fn answer_on(computer: &mut Computer, folder: &str) -> Result<(), String> {
        let system = computer.0.path().to_path_buf();
        check(Path::new(folder), &system.join("home"), &system, computer)
            .map_err(|err| err.to_string())
    }

    fn answer_device(computer: &mut Computer, device: &str) -> Result<String, String> {
        let system = computer.0.path().to_path_buf();
        check_device(Path::new(device), &system.join("home"), &system, computer)
            .map_err(|err| err.to_string())
    }

    #[test]
    fn another_drive_is_fine() {
        assert_eq!(answer("/mnt/usb"), Ok(()));
    }

    #[test]
    fn a_drive_that_also_holds_part_of_the_system_is_refused() {
        // The system's btrfs is on nvme0n1 (encrypted) and on sda2; the
        // backups would go to sda1.
        let mut computer = Computer::new();
        joined_drives::pretend(computer.0.path(), &["dm-0", "sda2"]);
        let why = answer_on(&mut computer, "/mnt/usb").unwrap_err();
        assert!(why.contains("is on the same drive as your system"), "{why}");
        let why = answer_device(&mut computer, "/dev/sda1").unwrap_err();
        assert!(why.contains("is the one your system or your files are on"));
        // Another btrfs over two other drives is no reason to refuse.
        let mut computer = Computer::new();
        joined_drives::pretend(computer.0.path(), &["sda1", "sdc1"]);
        assert_eq!(answer_on(&mut computer, "/mnt/usb"), Ok(()));
    }

    #[test]
    fn a_drive_that_isnt_mounted_never_fills_the_system_s() {
        let why = answer("/mnt/not-mounted").unwrap_err();
        assert!(why.contains("/mnt/not-mounted is on the same drive as your system"));
        assert!(why.contains("mount /dev/<your drive's partition> /mnt/not-mounted"));
        assert!(why.ends_with("Nothing was changed."), "{why}");
    }

    #[test]
    fn with_two_mounted_in_one_folder_the_one_you_see_counts() {
        let why = answer("/mnt/two-at-once").unwrap_err();
        assert!(why.contains("is on the same drive as your system"), "{why}");
    }

    #[test]
    fn other_formats_and_network_folders_are_refused_in_plain_words() {
        let why = answer("/mnt/windows").unwrap_err();
        assert!(why.contains("is formatted as exfat"), "{why}");
        let why = answer("/mnt/nas").unwrap_err();
        assert!(why.contains("network folder"), "{why}");
    }

    #[test]
    fn a_named_drive_is_checked_before_its_mounted() {
        let answer = |device: &str| answer_device(&mut Computer::new(), device);
        assert_eq!(answer("/dev/sda1"), Ok("ext4".to_string()));
        // Another partition on the disk the system runs from.
        let why = answer("/dev/nvme0n1p3").unwrap_err();
        assert!(why.contains("is the one your system or your files are on"));
        let why = answer("/dev/sdb1").unwrap_err();
        assert!(why.contains("is formatted as exfat"), "{why}");
        let why = answer("/dev/sdc1").unwrap_err();
        assert!(
            why.contains("formatted in a way bunny doesn't know"),
            "{why}"
        );
        let why = answer("/dev/gone").unwrap_err();
        assert!(why.contains("couldn't tell which drive"), "{why}");
    }
}
