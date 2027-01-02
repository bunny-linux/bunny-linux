//! `bunny backup --keep-going`: what the bunny-backup service runs
//! ([`crate::backup::by_itself`]). It looks once a minute whether a backup is
//! due and the drive is there, until it's stopped.

use std::path::Path;
use std::process::ExitCode;

use anyhow::{bail, Result};

use super::backup::{settings, to_named_drive, First};
use crate::apply::Runner;
use crate::backup::by_itself::{Every, SERVICE};
use crate::backup::{last, leave_out, named};
use crate::earlier::take::{due, now, LOOK_EVERY};

pub(super) fn keep_going(root: &Path) -> Result<ExitCode> {
    let real_system = root == Path::new("/");
    if real_system && !super::is_root() {
        bail!("`--keep-going` is for the {SERVICE} service, which runs as root.");
    }
    crate::interrupt::finish_when_stopped();
    let mut runner = super::runner_for(real_system);
    let mut last_try = None;
    let mut warned = String::new();
    loop {
        let now = now();
        let stamp = super::timestamp_at(now);
        let done = turn(root, &mut last_try, now, runner.as_mut());
        if crate::interrupt::happened() {
            if matches!(done, Some(Err(_))) {
                eprintln!(
                    "{stamp}: stopped halfway, because the computer shut down or the service \
                     was stopped. The next backup goes on from there."
                );
            }
            return Ok(ExitCode::SUCCESS);
        }
        match done {
            None => {}
            Some(Ok(said)) => {
                // The same warning every hour would only fill the log.
                let warnings = said.find('⚠').map_or("", |at| &said[at..]);
                if !warnings.is_empty() && warnings != warned {
                    eprintln!("{stamp}: {warnings}");
                }
                warned = warnings.to_string();
            }
            Some(Err(err)) => {
                eprintln!("{stamp}: ✗ {err:#}");
                if let Err(err) = last::record_failure(root) {
                    eprintln!("{stamp}: ⚠ `bunny status` won't know about this: {err}");
                }
            }
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

/// One look: a backup when it's time for one and the drive is there, and how
/// that went. The config is read each time, so a change in it counts at once.
fn turn(
    root: &Path,
    last_try: &mut Option<i64>,
    now: i64,
    runner: &mut dyn Runner,
) -> Option<Result<String>> {
    // No switch has finished yet: the one that set up this service still runs.
    let config = crate::applied::config_path(root)?;
    let settings = settings(&config);
    // A mistake in the config is worth a line in the log once an hour.
    let every = match &settings {
        Ok(settings) => settings.every?,
        Err(_) => Every::Hour,
    };
    let device = match settings.as_ref().map(|s| s.drive.as_deref()) {
        Ok(Some(drive)) => match named::find(root, drive) {
            Ok(device) => device,
            Err(_) => {
                // Unplugged is fine. Plugged in again, it needn't wait.
                *last_try = None;
                return None;
            }
        },
        _ => Default::default(),
    };
    let made = last::shown(root, false).and_then(|last| last.made);
    if !due(made, *last_try, now, every.seconds()) {
        return None;
    }
    *last_try = Some(now);
    Some(settings.and_then(|settings| {
        let left_out = leave_out::look_up(&settings.leave_out, root);
        to_named_drive(device, &left_out, First::ByHand, root, runner)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_000_000;
    const UUID: &str = "0f3a1c52-8d1e-4f0b-9a55-1c2d3e4f5a6b";

    /// A system whose last switch used a config with `backup` in `[backup]`.
    fn system(backup: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("bunny.toml");
        std::fs::write(&config, format!("packages = []\n[backup]\n{backup}\n")).unwrap();
        crate::applied::save(root.path(), &config).unwrap();
        root
    }

    /// Looks once; the commands are only printed.
    fn look(root: &tempfile::TempDir, last_try: &mut Option<i64>, now: i64) -> Option<String> {
        turn(root.path(), last_try, now, &mut crate::apply::PrintRunner)
            .map(|done| done.unwrap_or_else(|err| format!("{err:#}")))
    }

    #[test]
    fn backs_up_when_the_last_one_is_old_enough() {
        for (every, seconds) in [("hour", 3_600), ("day", 86_400)] {
            let root = system(&format!("drive = \"{UUID}\"\nevery = \"{every}\""));
            let made = NOW - seconds;
            last::record(root.path(), &super::super::timestamp_at(made)).unwrap();
            let mut last_try = None;
            assert_eq!(look(&root, &mut last_try, NOW - 60), None);
            assert!(look(&root, &mut last_try, NOW).is_some());
            assert_eq!(last_try, Some(NOW));
            // However it went, the next try isn't a minute later.
            assert_eq!(look(&root, &mut last_try, NOW + 60), None);
            assert!(look(&root, &mut last_try, NOW + seconds).is_some());
        }
    }

    #[test]
    fn turned_off_in_the_config_it_does_nothing() {
        let root = system(&format!("drive = \"{UUID}\""));
        assert_eq!(look(&root, &mut None, NOW), None);
        // Nor before the first switch has finished.
        let new = tempfile::tempdir().unwrap();
        assert_eq!(look(&new, &mut None, NOW), None);
    }

    #[test]
    fn a_mistake_in_the_config_is_said_once_an_hour() {
        let root = system("every = \"hour\"\ndrive = \"sdb1\"");
        let mut last_try = None;
        let said = look(&root, &mut last_try, NOW).unwrap();
        assert!(said.starts_with("Not backed up: "), "{said}");
        assert_eq!(look(&root, &mut last_try, NOW + 60), None);
    }
}
