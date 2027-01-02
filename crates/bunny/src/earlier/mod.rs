//! Earlier versions of your files (`[backup] earlier_versions`).
//!
//! Every hour a read-only btrfs snapshot of `/home` goes into
//! `/home/.earlier-versions/<YYYYMMDD-HHMMSS>` (UTC, like bunny's other
//! names). `/home` is its own subvolume (`@home`) on a Bunny install, so
//! these never mix with the system's generations: undoing an update leaves
//! your files alone, and bringing back a file leaves the system alone.
//! `.earlier-versions` is a subvolume of its own too, so a snapshot of
//! `/home` doesn't hold the snapshots before it.
//!
//! They're called "earlier versions", not backups: they bring back a file
//! you deleted or saved over, but a dead drive takes them too. Copies on
//! another drive come later (the roadmap's "Your files, back in time").
//!
//! - [`keep`]: which ones to keep as they age.
//! - [`take`]: taking one, and the service's hourly loop.
//! - [`find`]: listing a file's earlier versions and bringing one back.
//! - [`same_name`]: the same name in your other folders, when a file has none.

pub mod find;
pub mod keep;
pub mod same_name;
pub mod take;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::apply::Runner;
use crate::config::Problem;
use crate::place::Key;

/// `[backup]` in bunny.toml.
#[derive(Debug, Default, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    /// Keep earlier versions of the files in /home, every hour, on the same
    /// drive.
    #[serde(default)]
    pub earlier_versions: bool,
    /// The drive `bunny backup` copies them to, by the UUID of what it's
    /// formatted with: unlike `sdb1`, that stays the same.
    pub drive: Option<String>,
    /// Back up to it by itself, this often: [`crate::backup::by_itself`].
    pub every: Option<crate::backup::by_itself::Every>,
    /// What `bunny backup` doesn't copy: [`crate::backup::leave_out`].
    #[serde(default)]
    pub leave_out: Vec<String>,
}

impl Backup {
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = crate::backup::leave_out::problems(&self.leave_out);
        if let Some(drive) = self.drive.as_ref().filter(|drive| !is_uuid(drive)) {
            problems.push(Problem {
                what: format!("`drive` in [backup] is \"{drive}\", and that isn't a drive's UUID."),
                fix: "Plug the drive in and copy its UUID (letters, digits and dashes) from: \
                      lsblk -o NAME,SIZE,FSTYPE,LABEL,UUID"
                    .into(),
                at: Key::entry(&["backup", "drive"]),
            });
        }
        if self.every.is_some() && self.drive.is_none() {
            problems.push(Problem {
                what: "`every` in [backup] backs up by itself, but there's no `drive` to back \
                       up to."
                    .into(),
                fix: "Plug the drive in and add its UUID as `drive`, from: \
                      lsblk -o NAME,SIZE,FSTYPE,LABEL,UUID"
                    .into(),
                at: Key::entry(&["backup", "every"]),
            });
        }
        problems
    }
}

/// Whether this can be a drive's UUID: 36 characters on Linux's formats,
/// shorter on Windows'. It becomes part of a path, so nothing else is let in.
pub fn is_uuid(text: &str) -> bool {
    text.len() >= 8 && text.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// The folder that's snapshotted.
pub const HOME: &str = "home";
/// Where the earlier versions go, inside it.
pub const FOLDER: &str = "home/.earlier-versions";
/// The service that takes one every hour.
pub const SERVICE: &str = "bunny-earlier-versions";
/// Its service file.
pub const SCRIPT: &str = include_str!("earlier.initd");
/// What the service writes when something goes wrong.
pub const LOG: &str = "var/log/bunny/earlier-versions.log";

/// The kernel's number for btrfs (`statfs`'s `f_type`).
const BTRFS_MAGIC: i64 = 0x9123_683E;
/// The inode number of a btrfs subvolume's top folder.
const SUBVOLUME_TOP: u64 = 256;

/// One earlier version: a snapshot of /home.
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    /// Its folder's name, `YYYYMMDD-HHMMSS` (UTC).
    pub name: String,
    /// When it was taken, seconds since 1970.
    pub taken: i64,
}

impl Version {
    pub fn path(&self, root: &Path) -> PathBuf {
        root.join(FOLDER).join(&self.name)
    }
}

/// The earlier versions there are, oldest first. Folders whose names
/// aren't bunny's are left out (and alone).
pub fn list(root: &Path) -> Vec<Version> {
    let Ok(entries) = std::fs::read_dir(root.join(FOLDER)) else {
        return Vec::new();
    };
    let mut found: Vec<Version> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let taken = stamp_time(&name)?;
            Some(Version { name, taken })
        })
        .collect();
    found.sort_by_key(|v| v.taken);
    found
}

/// Seconds since 1970 from `YYYYMMDD-HHMMSS`, nothing for any other name.
pub(crate) fn stamp_time(name: &str) -> Option<i64> {
    let ok = name.len() == 15
        && name
            .char_indices()
            .all(|(i, c)| if i == 8 { c == '-' } else { c.is_ascii_digit() });
    if !ok {
        return None;
    }
    crate::status::parse_stamp(name)
}

/// Why earlier versions can't be kept on this system, or nothing when they
/// can: `/home` has to be the top of its own btrfs subvolume, as a Bunny
/// install makes it.
pub fn cant_keep_here(root: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let home = root.join(HOME);
    let shown = format!("/{HOME}");
    let Ok(meta) = std::fs::metadata(&home) else {
        return Some(format!("there's no {shown} folder"));
    };
    if !is_btrfs(&home) {
        return Some(format!(
            "{shown} isn't on btrfs, and earlier versions are btrfs snapshots"
        ));
    }
    if meta.ino() != SUBVOLUME_TOP {
        return Some(format!(
            "{shown} isn't its own btrfs subvolume (a Bunny install makes it one, @home), \
             so a snapshot of it would hold the whole system"
        ));
    }
    None
}

fn is_btrfs(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut stat: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c` is a valid C string and `stat` a valid out-pointer.
    if unsafe { libc::statfs(c.as_ptr(), &mut stat) } != 0 {
        return false;
    }
    #[allow(clippy::unnecessary_cast)] // f_type's type differs between targets
    let kind = stat.f_type as i64;
    kind == BTRFS_MAGIC
}

/// What a switch does about the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Put the service in place (or its current version) and start it.
    Add,
    /// `earlier_versions` is off: stop the service and take it away. The
    /// versions already taken stay.
    Remove,
    /// Wanted, but this system can't keep them (why).
    CantHere(String),
}

/// What's left to do for `[backup] earlier_versions`. Nothing on a system
/// that isn't a real OpenRC one (no `/sbin/openrc-run`), like a fake root
/// in tests.
pub fn change(backup: &Backup, root: &Path) -> Option<Change> {
    if !root.join("sbin/openrc-run").exists() {
        return None;
    }
    change_with(backup.earlier_versions, root, || cant_keep_here(root))
}

/// [`change`], with the check of /home passed in (tests have no btrfs).
fn change_with(
    wanted: bool,
    root: &Path,
    cant_keep: impl FnOnce() -> Option<String>,
) -> Option<Change> {
    let init = crate::init::for_config(crate::config::Init::default(), root);
    match wanted {
        true if !init.has_late_service(SERVICE, SCRIPT) => {
            Some(cant_keep().map_or(Change::Add, Change::CantHere))
        }
        false if init.service_exists(SERVICE) => Some(Change::Remove),
        _ => None,
    }
}

/// The plan's lines for it.
pub fn render(change: &Change) -> String {
    match change {
        Change::Add => format!(
            "Earlier versions of your files ([backup] earlier_versions):\n  + the {SERVICE} \
             service: every hour, a snapshot of /home in\n    /{FOLDER}. Kept: one an hour \
             for a day, one a day for a month,\n    then one a week. They're on the same \
             drive, so a dead drive takes them too.\n    To get a file back: bunny rewind \
             <file>\n\n"
        ),
        Change::Remove => format!(
            "Earlier versions of your files: turned off (earlier_versions = false under \
             [backup]):\n  - the {SERVICE} service. The earlier versions already kept stay \
             in\n    /{FOLDER}, and `bunny rewind <file>` still finds them.\n\n"
        ),
        Change::CantHere(why) => format!(
            "✗ Earlier versions of your files ([backup] earlier_versions): can't be kept \
             here:\n  {why}.\n  Take `earlier_versions` out of [backup] to go on without \
             them.\n\n"
        ),
    }
}

/// What `bunny switch` says when it stops because of [`Change::CantHere`].
pub fn stop_message(config: &Path) -> String {
    format!(
        "Nothing was changed. Take `earlier_versions` out of [backup] in {}, then run {} \
         again.",
        config.display(),
        crate::words::again()
    )
}

/// Puts the service in place and starts it, or stops it and takes it away.
/// Returns what to say.
pub fn apply(
    change: Option<&Change>,
    root: &Path,
    runner: &mut dyn Runner,
    services: &mut crate::apply::services::ServiceCommands,
) -> Result<Option<String>> {
    let init = crate::init::for_config(crate::config::Init::default(), root);
    let service = |what: &str| vec!["rc-service".to_string(), SERVICE.into(), what.into()];
    match change {
        None | Some(Change::CantHere(_)) => Ok(None),
        Some(Change::Add) => {
            if !runner.dry() {
                init.add_late_service(SERVICE, SCRIPT)
                    .with_context(|| format!("Couldn't add the {SERVICE} service"))?;
            }
            if !services.running {
                return Ok(Some(
                    "✓ Earlier versions of your files: one every hour, from the first start on.\n    \
                     To get a file back: bunny rewind <file>"
                        .to_string(),
                ));
            }
            // A newer service file only counts once the service restarts.
            let started = services.run(runner, &service("restart"))?;
            Ok(Some(if started {
                "✓ Earlier versions of your files: the first one is taken now, then one \
                 every hour.\n    To get a file back: bunny rewind <file>"
                    .to_string()
            } else {
                format!(
                    "⚠ The {SERVICE} service is set up but didn't start, so no earlier \
                     versions are kept yet.\n    What it said is in /{LOG}. To try again: \
                     doas rc-service {SERVICE} start"
                )
            }))
        }
        Some(Change::Remove) => {
            // Whatever stopping says (OpenRC complains about one that isn't
            // running), it's going anyway, so it isn't kept as a failure.
            runner.run_quiet(&service("stop"), &mut |_| {})?;
            if !runner.dry() {
                init.remove_own_service(SERVICE)
                    .with_context(|| format!("Couldn't remove the {SERVICE} service"))?;
            }
            Ok(Some(format!(
                "✓ No more earlier versions are taken. The ones already kept stay in \
                 /{FOLDER}."
            )))
        }
    }
}

/// What `bunny status` shows: whether the service is set up, and the
/// versions there are.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// When the newest was taken (seconds since 1970), if there's one.
    pub newest: Option<i64>,
    pub count: usize,
}

/// Only where the service is set up.
pub fn shown(root: &Path) -> Option<Shown> {
    let init = crate::init::for_config(crate::config::Init::default(), root);
    if !init.service_exists(SERVICE) {
        return None;
    }
    let versions = list(root);
    Some(Shown {
        newest: versions.last().map(|v| v.taken),
        count: versions.len(),
    })
}

/// The newest is this old (seconds) before `bunny status` warns: two
/// missed hours, plus a little for a computer that just woke up.
pub const LATE_AFTER: i64 = 2 * 3_600 + 600;

#[cfg(test)]
mod tests {
    use super::*;

    fn openrc_root() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("sbin")).unwrap();
        std::fs::write(root.path().join("sbin/openrc-run"), "").unwrap();
        root
    }

    #[test]
    fn lists_only_bunny_s_versions_oldest_first() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(FOLDER);
        for name in [
            "20261229-050000",
            "20261228-230000",
            "mine",
            "20261229-0600",
        ] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
        }
        std::fs::write(dir.join("20261229-070000"), "a file, not a version").unwrap();
        let names: Vec<String> = list(root.path()).into_iter().map(|v| v.name).collect();
        assert_eq!(names, ["20261228-230000", "20261229-050000"]);
    }

    #[test]
    fn a_folder_that_isnt_btrfs_is_refused_in_plain_words() {
        // The test's temporary folder isn't btrfs (or isn't a subvolume's
        // top); either way the answer says why.
        let root = tempfile::tempdir().unwrap();
        assert_eq!(
            cant_keep_here(root.path()).as_deref(),
            Some("there's no /home folder")
        );
        std::fs::create_dir(root.path().join("home")).unwrap();
        let why = cant_keep_here(root.path()).unwrap();
        assert!(why.starts_with("/home isn't"), "{why}");
    }

    #[test]
    fn turning_it_on_adds_the_service_once() {
        let root = openrc_root();
        let r = root.path();
        assert_eq!(change_with(true, r, || None), Some(Change::Add));
        let init = crate::init::for_config(crate::config::Init::default(), r);
        init.add_late_service(SERVICE, SCRIPT).unwrap();
        assert_eq!(change_with(true, r, || None), None);
        // Turned off: it goes.
        assert_eq!(change_with(false, r, || None), Some(Change::Remove));
    }

    #[test]
    fn off_and_never_set_up_is_nothing_to_do() {
        let root = openrc_root();
        assert_eq!(change_with(false, root.path(), || None), None);
        // A fake root without OpenRC: nothing, even when wanted.
        let bare = tempfile::tempdir().unwrap();
        let on = Backup {
            earlier_versions: true,
            ..Backup::default()
        };
        assert_eq!(change(&on, bare.path()), None);
    }

    #[test]
    fn a_system_that_cant_keep_them_says_why_and_how_to_go_on() {
        let root = openrc_root();
        let c = change_with(true, root.path(), || Some("/home isn't on btrfs".into())).unwrap();
        let text = render(&c);
        assert!(text.starts_with("✗ Earlier versions"), "{text}");
        assert!(text.contains("  /home isn't on btrfs.\n"), "{text}");
        assert!(text.contains("Take `earlier_versions` out of [backup]"));
    }

    #[test]
    fn the_plan_says_what_is_kept_and_where() {
        let text = render(&Change::Add);
        for part in [
            "+ the bunny-earlier-versions service",
            "/home/.earlier-versions",
            "one an hour for a day, one a day for a month,",
            "a dead drive takes them too",
            "bunny rewind <file>",
        ] {
            assert!(text.contains(part), "{part} in:\n{text}");
        }
        assert!(render(&Change::Remove).contains("already kept stay"));
    }

    #[test]
    fn apply_on_a_fake_root_only_prints_the_service_commands() {
        let root = openrc_root();
        let mut runner = crate::apply::PrintRunner;
        let mut services = crate::apply::services::ServiceCommands::new(false);
        let said = apply(Some(&Change::Add), root.path(), &mut runner, &mut services).unwrap();
        assert!(said.unwrap().contains("then one every hour"));
        // A dry run writes nothing.
        assert!(!root.path().join("etc/init.d").join(SERVICE).exists());
    }

    #[test]
    fn a_system_being_installed_gets_its_first_version_at_its_first_start() {
        let root = openrc_root();
        let mut runner = crate::apply::PrintRunner;
        let mut services = crate::apply::services::ServiceCommands::new(false);
        services.running = false;
        let said = apply(Some(&Change::Add), root.path(), &mut runner, &mut services).unwrap();
        assert!(said.unwrap().contains("from the first start on"));
        assert!(!services.ran(), "nothing is started");
    }

    #[test]
    fn status_shows_it_only_where_the_service_is() {
        let root = openrc_root();
        let r = root.path();
        assert_eq!(shown(r), None);
        let init = crate::init::for_config(crate::config::Init::default(), r);
        init.add_late_service(SERVICE, SCRIPT).unwrap();
        assert_eq!(
            shown(r),
            Some(Shown {
                newest: None,
                count: 0
            })
        );
        std::fs::create_dir_all(r.join(FOLDER).join("20261229-050000")).unwrap();
        let s = shown(r).unwrap();
        assert_eq!(s.count, 1);
        assert_eq!(s.newest, crate::status::parse_stamp("20261229-050000"));
    }
}
