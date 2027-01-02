//! Thinning out old backups, so the drive doesn't fill up with them.
//!
//! The same rule as for earlier versions ([`crate::earlier::keep`]): every
//! one from the last day, then one a day for a month, then one a week. It
//! only happens right after a new backup is whole and on the drive.
//!
//! Deleting a big backup takes minutes, and the drive can be pulled out in
//! the middle. So its name ends in [`GOING`] first: what's left of it never
//! looks like a whole backup, and the next time bunny goes on with it.
//! Folders with any other name, like one you renamed to keep it, stay.

use std::path::{Path, PathBuf};

use super::list;
use crate::apply::Runner;
use crate::earlier::{keep, stamp_time};
use crate::progress::Ticker;

/// What the name of one that's being deleted ends with.
const GOING: &str = ".removing";

/// What came of it.
#[derive(Debug, Default, PartialEq)]
pub struct Thinned {
    /// How many backups are gone.
    removed: usize,
    /// Still there, whole or in part.
    not_removed: Vec<PathBuf>,
    /// Ctrl+C: some are left for the next time.
    stopped: bool,
}

/// Deletes the backups in `folder` that are too many at the time `now`. A
/// problem here is no reason for the new backup to fail.
pub fn thin_out(
    folder: &Path,
    now: i64,
    progress: &mut Ticker,
    runner: &mut dyn Runner,
) -> Thinned {
    let mut done = Thinned::default();
    let too_many = too_many(&list(folder).finished, now);
    let mut going = half_gone(folder);
    if too_many.is_empty() && going.is_empty() {
        return done;
    }
    progress.step("Removing old backups", None, None);
    // Ctrl+C stops rm; bunny stays to say that the new backup is fine.
    let _careful = crate::interrupt::Careful::start();
    for name in too_many {
        let whole = folder.join(&name);
        let renamed = folder.join(format!("{name}{GOING}"));
        match std::fs::rename(&whole, &renamed) {
            Ok(()) => going.push(renamed),
            Err(_) => done.not_removed.push(whole),
        }
    }
    for path in going {
        if crate::interrupt::happened() {
            done.stopped = true;
            break;
        }
        if delete(&path, runner) {
            done.removed += 1;
        } else if crate::interrupt::happened() {
            done.stopped = true;
            break;
        } else {
            done.not_removed.push(path);
        }
    }
    done
}

fn too_many(finished: &[String], now: i64) -> Vec<String> {
    let made: Vec<i64> = finished
        .iter()
        .filter_map(|name| stamp_time(name))
        .collect();
    let remove = keep::to_remove(&made, now);
    finished
        .iter()
        .filter(|name| stamp_time(name).is_some_and(|made| remove.contains(&made)))
        .cloned()
        .collect()
}

/// What's left of backups whose deleting was cut short.
fn half_gone(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|entry| {
            let name = entry.file_name();
            let stamp = name.to_str().and_then(|name| name.strip_suffix(GOING));
            stamp.and_then(stamp_time).is_some()
        })
        .map(|entry| entry.path())
        .collect()
}

/// With `rm`, because Ctrl+C can stop that halfway. It doesn't follow links,
/// and stays out of any other drive mounted in there.
fn delete(path: &Path, runner: &mut dyn Runner) -> bool {
    let path = path.display().to_string();
    let cmd = ["rm", "-rf", "--one-file-system", "--", &path].map(str::to_string);
    runner.run_quiet(&cmd, &mut |_| {}).is_ok_and(|(ok, _)| ok)
}

impl Thinned {
    /// What to say about it, after the lines about the new backup.
    pub fn say(&self, out: &mut String) {
        if self.removed > 0 {
            out.push_str(&format!(
                "\n  Removed {}: after a day bunny keeps one a day, after a month one a week.",
                crate::words::count(self.removed, "old backup", "old backups")
            ));
        }
        if self.stopped {
            out.push_str(
                "\n⚠ You stopped it while it was removing old backups (Ctrl+C). The new backup is\n  \
                 whole, and the next one goes on removing.",
            );
        }
        let paths: Vec<String> = self
            .not_removed
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        super::copy::warn(
            out,
            "Couldn't remove every old backup (bunny tries again next time)",
            &paths,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{copy, leave_out::LeftOut};
    use anyhow::Result;

    /// The new backup: December 30, 2026, 14:05 UTC.
    const NEW: &str = "20261230-140500";

    /// Runs `rm` for real, and "copies" one file for rsync.
    #[derive(Default)]
    struct FakeRunner {
        /// rm stops halfway, as when the drive is pulled out.
        rm_fails: bool,
        removed: Vec<String>,
    }

    impl Runner for FakeRunner {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            panic!("ran {cmd:?}");
        }

        fn run_quiet(&mut self, cmd: &[String], _: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
            let path = Path::new(cmd.last().unwrap());
            if cmd[0] != "rm" {
                std::fs::create_dir_all(path)?;
                return Ok((true, String::new()));
            }
            self.removed.push(path.display().to_string());
            if !self.rm_fails {
                std::fs::remove_dir_all(path)?;
            }
            Ok((!self.rm_fails, String::new()))
        }
    }

    fn folder_with(names: &[&str]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for name in names {
            std::fs::create_dir_all(folder.path().join(name).join("home")).unwrap();
        }
        folder
    }

    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Makes the backup [`NEW`] in `folder` and returns what was said.
    fn back_up(folder: &Path, runner: &mut FakeRunner) -> Result<String> {
        copy::make(Path::new("/"), &LeftOut::default(), folder, NEW, runner)
    }

    #[test]
    fn a_new_backup_thins_out_the_old_ones() {
        let folder = folder_with(&[
            "20261101-090000", // three in one week (bunny's start on a
            "20261103-090000", // Thursday), over a month ago
            "20261104-090000",
            "20261220-090000", // two on one day
            "20261220-180000",
            "20261230-090000", // two today
            "20261230-120000",
        ]);
        let said = back_up(folder.path(), &mut FakeRunner::default()).unwrap();
        assert_eq!(
            names_in(folder.path()),
            [
                "20261104-090000",
                "20261220-180000",
                "20261230-090000",
                "20261230-120000",
                NEW
            ]
        );
        assert!(
            said.contains("5 backups on it.\n  Removed 3 old backups: "),
            "{said}"
        );
    }

    #[test]
    fn only_bunnys_own_names_are_ever_removed() {
        let others = [
            "20261220-090000 before the move", // renamed, to keep it
            "20261220-090000.unfinished.removing",
            "holiday photos.removing",
            "which-home.txt",
        ];
        let folder = folder_with(&others);
        let mut runner = FakeRunner::default();
        let said = back_up(folder.path(), &mut runner).unwrap();
        assert!(runner.removed.is_empty(), "{:?}", runner.removed);
        assert_eq!(names_in(folder.path()).len(), others.len() + 1);
        assert!(!said.contains("Removed"), "{said}");
    }

    #[test]
    fn one_cut_short_halfway_isnt_a_backup_and_goes_the_next_time() {
        let folder = folder_with(&["20261220-090000", "20261220-180000"]);
        let mut runner = FakeRunner {
            rm_fails: true,
            ..Default::default()
        };
        let said = back_up(folder.path(), &mut runner).unwrap();
        assert!(said.starts_with("✓ Backed up your files to:"), "{said}");
        assert!(said.contains("2 backups on it"), "{said}");
        let left = folder.path().join("20261220-090000.removing");
        assert!(left.is_dir());
        assert!(
            said.contains(&format!("next time):\n    {}", left.display())),
            "{said}"
        );
        assert_eq!(list(folder.path()).finished, ["20261220-180000", NEW]);

        let now = stamp_time(NEW).unwrap();
        let again = thin_out(
            folder.path(),
            now,
            &mut Ticker::new(),
            &mut FakeRunner::default(),
        );
        assert_eq!(again.removed, 1);
        assert!(!left.exists());
    }

    #[test]
    fn nothing_goes_when_the_new_backup_fails() {
        struct Fails;
        impl Runner for Fails {
            fn run(&mut self, cmd: &[String]) -> Result<bool> {
                panic!("ran {cmd:?}");
            }
            fn run_quiet(
                &mut self,
                cmd: &[String],
                _: &mut dyn FnMut(&str),
            ) -> Result<(bool, String)> {
                assert!(cmd.iter().any(|a| a == "rsync"), "{cmd:?}");
                Ok((false, "rsync error: error in file IO (code 11)".into()))
            }
        }
        let folder = folder_with(&["20261220-090000", "20261220-180000"]);
        let left_out = LeftOut::default();
        let made = copy::make(Path::new("/"), &left_out, folder.path(), NEW, &mut Fails);
        assert!(made.is_err());
        assert_eq!(list(folder.path()).finished.len(), 2);
    }

    #[test]
    fn a_clock_that_was_wrong_removes_nothing_more() {
        // Made while the clock said 2030: newer than now, so it stays.
        let folder = folder_with(&["20300101-090000", "20261229-090000"]);
        let mut runner = FakeRunner::default();
        back_up(folder.path(), &mut runner).unwrap();
        assert!(runner.removed.is_empty(), "{:?}", runner.removed);
    }

    #[test]
    fn ctrl_c_leaves_the_rest_for_the_next_time() {
        let folder = folder_with(&["20261220-090000", "20261220-180000", NEW]);
        crate::interrupt::press_ctrl_c_in_this_test();
        let mut runner = FakeRunner::default();
        let now = stamp_time(NEW).unwrap();
        let done = thin_out(folder.path(), now, &mut Ticker::new(), &mut runner);
        assert!(done.stopped && runner.removed.is_empty());
        let mut said = String::new();
        done.say(&mut said);
        assert!(said.contains("The new backup is\n  whole"), "{said}");
    }
}
