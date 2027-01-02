//! Backups by themselves (`[backup] every`): the service that makes them.
//! What it does when it runs is in `commands/backup_service.rs`.

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::apply::services::ServiceCommands;
use crate::apply::Runner;
use crate::earlier::Backup;

pub const SERVICE: &str = "bunny-backup";
pub const SCRIPT: &str = include_str!("backup.initd");
/// Where the service writes what went wrong.
pub const LOG: &str = "var/log/bunny/backup.log";

/// `every` in `[backup]`.
#[derive(Debug, Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Every {
    Hour,
    Day,
}

impl Every {
    pub fn seconds(self) -> i64 {
        match self {
            Every::Hour => 3_600,
            Every::Day => 86_400,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Every::Hour => "hour",
            Every::Day => "day",
        }
    }
}

/// What a switch does about the service.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// Put it in place (or its current version) and start it.
    Add(Every),
    /// Stop it and take it away. The backups stay.
    Remove,
}

/// Nothing on a system that isn't a real OpenRC one, like a fake root in
/// tests.
pub fn change(backup: &Backup, root: &Path) -> Option<Change> {
    if !root.join("sbin/openrc-run").exists() {
        return None;
    }
    let init = crate::init::for_config(crate::config::Init::default(), root);
    match backup.every {
        Some(every) if !init.has_late_service(SERVICE, SCRIPT) => Some(Change::Add(every)),
        None if init.service_exists(SERVICE) => Some(Change::Remove),
        _ => None,
    }
}

/// The plan's lines for it.
pub fn render(change: Change) -> String {
    match change {
        Change::Add(every) => format!(
            "Backups by themselves ([backup] every):\n  + the {SERVICE} service: every {}, \
             when the drive in your config is\n    plugged in, what `bunny backup` does.\n    \
             The first backup to a drive is still yours to start: bunny backup\n\n",
            every.word()
        ),
        Change::Remove => format!(
            "Backups by themselves: turned off (no `every` under [backup]):\n  - the \
             {SERVICE} service. The backups on your drive stay, and\n    `bunny backup` \
             still works.\n\n"
        ),
    }
}

/// Puts the service in place and starts it, or stops it and takes it away.
/// Returns what to say.
pub fn apply(
    change: Option<Change>,
    root: &Path,
    runner: &mut dyn Runner,
    services: &mut ServiceCommands,
) -> Result<Option<String>> {
    let init = crate::init::for_config(crate::config::Init::default(), root);
    let service = |what: &str| ["rc-service", SERVICE, what].map(str::to_string);
    let said = match change {
        None => return Ok(None),
        Some(Change::Add(every)) => {
            if !runner.dry() {
                init.add_late_service(SERVICE, SCRIPT)
                    .with_context(|| format!("Couldn't add the {SERVICE} service"))?;
            }
            // A newer service file only counts once the service restarts. In a
            // system that's being installed, it starts with the computer.
            if !services.running || services.run(runner, &service("restart"))? {
                format!(
                    "✓ Your files are backed up every {}, when your drive is plugged in.\n    \
                     The first backup to a drive is yours to start: bunny backup",
                    every.word()
                )
            } else {
                format!(
                    "⚠ The {SERVICE} service is set up but didn't start, so your files aren't \
                     backed up\n    by themselves yet. To try again: doas rc-service {SERVICE} \
                     start"
                )
            }
        }
        Some(Change::Remove) => {
            // OpenRC complains when it isn't running; it's going anyway.
            runner.run_quiet(&service("stop"), &mut |_| {})?;
            if !runner.dry() {
                init.remove_own_service(SERVICE)
                    .with_context(|| format!("Couldn't remove the {SERVICE} service"))?;
            }
            "✓ No more backups by themselves. The ones on your drive stay, and \
             `bunny backup` still works."
                .to_string()
        }
    };
    Ok(Some(said))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn openrc_root() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("sbin")).unwrap();
        std::fs::write(root.path().join("sbin/openrc-run"), "").unwrap();
        root
    }

    fn with(every: Option<Every>) -> Backup {
        Backup {
            every,
            ..Backup::default()
        }
    }

    #[test]
    fn the_service_comes_and_goes_with_the_setting() {
        let root = openrc_root();
        let r = root.path();
        let hourly = with(Some(Every::Hour));
        assert_eq!(change(&with(None), r), None);
        assert_eq!(change(&hourly, r), Some(Change::Add(Every::Hour)));
        let init = crate::init::for_config(crate::config::Init::default(), r);
        init.add_late_service(SERVICE, SCRIPT).unwrap();
        assert_eq!(change(&hourly, r), None);
        // The service reads the config itself, so this needs no new one.
        assert_eq!(change(&with(Some(Every::Day)), r), None);
        assert_eq!(change(&with(None), r), Some(Change::Remove));
        // A fake root without OpenRC.
        assert_eq!(change(&hourly, tempfile::tempdir().unwrap().path()), None);
    }

    #[test]
    fn a_dry_run_writes_nothing() {
        let root = openrc_root();
        let mut services = ServiceCommands::new(false);
        let add = Some(Change::Add(Every::Day));
        let said = apply(
            add,
            root.path(),
            &mut crate::apply::PrintRunner,
            &mut services,
        );
        assert!(said.unwrap().unwrap().contains("every day, when"));
        assert!(!root.path().join("etc/init.d").exists());
    }

    #[test]
    fn it_needs_a_drive_and_a_time_bunny_knows() {
        let config = |lines: &str| {
            crate::config::Config::parse(&format!("packages = []\n[backup]\n{lines}\n"))
        };
        let problems = config("every = \"hour\"").unwrap().backup.problems();
        assert!(problems[0].what.contains("there's no `drive`"));
        let named = config("every = \"day\"\ndrive = \"0f3a1c52-8d1e\"").unwrap();
        assert!(named.backup.problems().is_empty());
        let err = format!("{:#}", config("every = \"week\"").unwrap_err());
        assert!(err.contains("week") && err.contains("hour"), "{err}");
    }

    #[test]
    fn the_first_backup_stays_yours() {
        assert!(render(Change::Add(Every::Hour)).contains("yours to start: bunny backup"));
    }
}
