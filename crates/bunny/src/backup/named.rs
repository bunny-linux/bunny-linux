//! The drive named in the config (`[backup] drive`): found by its UUID,
//! mounted for one backup, and unmounted again.
//!
//! bunny always mounts it in a folder of its own, also when a file manager
//! has the drive open already (Linux allows both). So the backups are always
//! at the top of the drive, and bunny never unmounts what it didn't mount.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use super::{copy, drive};
use crate::apply::Runner;
use crate::earlier::HOME;
use crate::security::admin;

/// Only root can look in here. Held with a lock while a backup runs.
const PLACE: &str = "run/bunny-backup";

/// The drive with this UUID, as `/dev/sdb1`. Needs no root.
pub fn find(root: &Path, uuid: &str) -> Result<PathBuf> {
    let link = root.join("dev/disk/by-uuid").join(uuid);
    if root != Path::new("/") {
        return Ok(link);
    }
    link.canonicalize().map_err(|_| {
        anyhow!(
            "Not backed up: the drive named in your config isn't there.\n  \
             Plug it in, then run the same command again. If it's encrypted, unlock it \
             first.\n  \
             Another drive now? Its UUID goes in `drive` under [backup] (now {uuid})."
        )
    })
}

/// The drive, mounted by bunny.
pub struct Mounted {
    device: PathBuf,
    at: PathBuf,
    _only_one: Option<std::fs::File>,
}

/// Checks the drive and mounts it. It stays mounted until [`Mounted::end`].
pub fn mount(root: &Path, device: PathBuf, runner: &mut dyn Runner) -> Result<Mounted> {
    let place = root.join(PLACE);
    let at = place.join("drive");
    if runner.dry() {
        runner.run(&mount_cmd("auto", &device, &at))?;
        return Ok(Mounted {
            device,
            at,
            _only_one: None,
        });
    }
    let format = drive::check_device(&device, &root.join(HOME), root, runner)?;
    let only_one = make_place(&place, &at)?;
    // A bunny that was killed can't unmount: its drive is still there.
    if is_mounted(&at, runner)? && !quietly(&umount_cmd(&at), runner)?.0 {
        bail!(
            "Not backed up: the drive of an earlier backup is still mounted, and something \
             is using it.\n  \
             Nothing was changed. Restart the computer, then run the same command again."
        );
    }
    let (ok, said) = quietly(&mount_cmd(&format, &device, &at), runner)?;
    if !ok {
        bail!(
            "Not backed up: Linux couldn't mount {}. Nothing was changed.\n  \
             If it's open somewhere else without the right to write (read-only), close it \
             there. Otherwise unplug it, plug it back in, and run the same command again.\n  \
             If that doesn't help, the drive may be damaged. What mount said:\n    {}",
            device.display(),
            said.trim().replace('\n', "\n    ")
        );
    }
    Ok(Mounted {
        device,
        at,
        _only_one: Some(only_one),
    })
}

impl Mounted {
    /// The folder the drive is mounted in.
    pub fn at(&self) -> &Path {
        &self.at
    }

    pub fn device(&self) -> &Path {
        &self.device
    }

    /// Unmounts the drive, and adds to what the backup has to say where that
    /// leaves the drive.
    pub fn end(self, backup: Result<String>, runner: &mut dyn Runner) -> Result<String> {
        let unmounted = quietly(&umount_cmd(&self.at), runner)?.0;
        if runner.dry() {
            return backup;
        }
        let drive = if !unmounted {
            format!(
                "⚠ Couldn't unmount the drive: something is still using it.\n  \
                 Before you unplug it: {} umount {}",
                admin(),
                self.at.display()
            )
        } else if let Some(elsewhere) = self.mounted_elsewhere(runner)? {
            format!("The drive is still open at {elsewhere}: close it there before you unplug it.")
        } else {
            "You can unplug the drive now.".to_string()
        };
        match backup {
            Ok(said) => Ok(format!("{}\n{drive}", self.path_on_drive(&said))),
            Err(err) => Err(self.explain(err, unmounted, &drive)),
        }
    }

    /// bunny's own folder is gone once the drive is unmounted, so a path on
    /// the drive is shown from the drive's top: `Bunny backups/desktop/…`.
    fn path_on_drive(&self, said: &str) -> String {
        said.replace(&format!("{}/", self.at.display()), "")
    }

    /// A backup that failed: the same reasons, and how to open the drive to
    /// look (or to make room) when it's still there.
    fn explain(&self, err: anyhow::Error, unmounted: bool, drive: &str) -> anyhow::Error {
        let mut reasons: Vec<String> = err
            .chain()
            .map(|reason| self.path_on_drive(&reason.to_string()))
            .collect();
        if !unmounted {
            reasons[0].push_str(&format!("\n{drive}"));
        } else if self.device.exists() {
            reasons[0].push_str(&format!(
                "\n  bunny unmounted the drive. To look at it yourself:\n    \
                 {} mount --mkdir {} /mnt/backup",
                admin(),
                self.device.display()
            ));
        }
        let deepest = reasons.pop().unwrap_or_default();
        reasons
            .into_iter()
            .rev()
            .fold(anyhow!(deepest), |err, reason| err.context(reason))
    }

    /// Where else the drive is mounted, by a file manager or by hand.
    fn mounted_elsewhere(&self, runner: &mut dyn Runner) -> Result<Option<String>> {
        let device = self.device.display().to_string();
        let said = runner.output(&words(&["findmnt", "-no", "TARGET", "--source", &device]))?;
        Ok(said.and_then(|s| s.lines().next().map(|l| l.trim().to_string())))
    }
}

/// Makes the folder to mount in, and keeps a second backup out of it until
/// the returned file is dropped.
fn make_place(place: &Path, at: &Path) -> Result<std::fs::File> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(at)
        .with_context(|| format!("Not backed up: couldn't make {}", at.display()))?;
    copy::lock(place)
}

fn is_mounted(at: &Path, runner: &mut dyn Runner) -> Result<bool> {
    let at = at.display().to_string();
    let said = runner.output(&words(&["findmnt", "-no", "TARGET", "--mountpoint", &at]))?;
    Ok(said.is_some_and(|s| !s.trim().is_empty()))
}

/// `--rw`: rather not at all than read-only. `nosuid,nodev`: a program or
/// device file on the drive gets no rights here.
fn mount_cmd(format: &str, device: &Path, at: &Path) -> Vec<String> {
    let (device, at) = (device.display().to_string(), at.display().to_string());
    words(&[
        "mount",
        "--rw",
        "-t",
        format,
        "-o",
        "nosuid,nodev",
        &device,
        &at,
    ])
}

fn umount_cmd(at: &Path) -> Vec<String> {
    words(&["umount", &at.display().to_string()])
}

fn words(cmd: &[&str]) -> Vec<String> {
    cmd.iter().map(|word| word.to_string()).collect()
}

fn quietly(cmd: &[String], runner: &mut dyn Runner) -> Result<(bool, String)> {
    runner.run_quiet(cmd, &mut |_| {})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer whose umount works or not, and with the drive open
    /// somewhere else or not.
    struct Computer {
        umount_works: bool,
        also_at: Option<&'static str>,
    }

    impl Runner for Computer {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            assert_eq!(cmd.join(" "), "umount /run/bunny-backup/drive");
            Ok(self.umount_works)
        }

        fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
            assert_eq!(cmd[0], "findmnt");
            Ok(self.also_at.map(str::to_string))
        }
    }

    const FINE: Computer = Computer {
        umount_works: true,
        also_at: None,
    };

    fn mounted(device: &str) -> Mounted {
        Mounted {
            device: device.into(),
            at: "/run/bunny-backup/drive".into(),
            _only_one: None,
        }
    }

    fn made() -> Result<String> {
        Ok("✓ Backed up your files to:\n  \
            /run/bunny-backup/drive/Bunny backups/desktop/20270101-120000"
            .into())
    }

    #[test]
    fn a_backup_says_where_it_is_on_the_drive() {
        let said = mounted("/dev/sdb1").end(made(), &mut { FINE }).unwrap();
        assert_eq!(
            said,
            "✓ Backed up your files to:\n  Bunny backups/desktop/20270101-120000\n\
             You can unplug the drive now."
        );
    }

    #[test]
    fn it_never_says_to_unplug_a_drive_thats_still_mounted() {
        for (umount_works, also_at, says) in [
            (true, Some("/run/media/you/USB\n"), "at /run/media/you/USB:"),
            (false, None, "umount /run/bunny-backup/drive"),
        ] {
            let mut computer = Computer {
                umount_works,
                also_at,
            };
            let said = mounted("/dev/sdb1").end(made(), &mut computer).unwrap();
            assert!(said.contains(says), "{said}");
            assert!(!said.contains("You can unplug"), "{said}");
        }
    }

    #[test]
    fn a_failed_one_keeps_its_reasons_and_says_how_to_open_the_drive() {
        let full = || {
            Err(anyhow!("No space left").context(
                "Not backed up: the drive is full. The oldest:\n    \
                 /run/bunny-backup/drive/Bunny backups/desktop/20261230-120000",
            ))
        };
        // /dev/null stands for a drive that's there.
        let err = mounted("/dev/null").end(full(), &mut { FINE }).unwrap_err();
        let said = err.to_string();
        assert!(said.contains("\n    Bunny backups/desktop/2026"), "{said}");
        assert!(
            said.contains("mount --mkdir /dev/null /mnt/backup"),
            "{said}"
        );
        assert_eq!(err.root_cause().to_string(), "No space left");
        // Pulled out: nothing to open.
        let err = mounted("/dev/pulled-out")
            .end(full(), &mut { FINE })
            .unwrap_err();
        assert!(!err.to_string().contains("--mkdir"), "{err}");
    }
}
