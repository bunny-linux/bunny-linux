//! `bunny backup`: a copy of your files on another drive ([`crate::backup`]).

use std::path::Path;
use std::process::ExitCode;

use anyhow::{bail, Context, Result};

use super::{confirm, Default};
use crate::apply::Runner;
use crate::backup::leave_out::{self, LeftOut};
use crate::backup::{self, copy, drive, last, named};
use crate::config::Config;
use crate::earlier::{is_uuid, Backup, HOME};

/// What to do before the first backup to a drive.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum First {
    /// Say what will happen, and ask.
    Ask,
    /// Say it and go on (`--yes`).
    GoOn,
    /// Stop: no one is there to answer, and it could be the wrong drive.
    ByHand,
}

pub(crate) fn backup_cmd(
    folder: Option<&Path>,
    config: &Path,
    yes: bool,
    keep_going: bool,
    root: &Path,
) -> Result<ExitCode> {
    if keep_going {
        return super::backup_service::keep_going(root);
    }
    let real_system = root == Path::new("/");
    let first = if yes { First::GoOn } else { First::Ask };
    // Mistakes are found before the password is asked for.
    let said = match folder {
        Some(folder) => {
            let on_drive = folder.canonicalize().with_context(|| {
                format!(
                    "Not backed up: there's no folder {}.\n  Name the folder where the drive is \
                     mounted, like: bunny backup /mnt/backup",
                    folder.display()
                )
            })?;
            // The config isn't needed here, but one that's there counts.
            let settings = if config.exists() {
                settings(config)?
            } else {
                Backup::default()
            };
            if let Some(code) = super::elevate(real_system)? {
                return Ok(code);
            }
            let mut runner = super::runner_for(real_system);
            let left_out = leave_out::look_up(&settings.leave_out, root);
            to_folder(&on_drive, config, &left_out, first, root, runner.as_mut())?
        }
        None => {
            let settings = settings(config)?;
            let device = named::find(root, &named_drive(&settings, config)?)?;
            if let Some(code) = super::elevate(real_system)? {
                return Ok(code);
            }
            let mut runner = super::runner_for(real_system);
            let left_out = leave_out::look_up(&settings.leave_out, root);
            to_named_drive(device, &left_out, first, root, runner.as_mut())?
        }
    };
    println!("{said}");
    Ok(ExitCode::SUCCESS)
}

/// A backup to a drive that's mounted already.
fn to_folder(
    on_drive: &Path,
    config: &Path,
    left_out: &LeftOut,
    first: First,
    root: &Path,
    runner: &mut dyn Runner,
) -> Result<String> {
    need_rsync(runner)?;
    let place = backup::whose::place(on_drive, root, runner)?;
    let to = &place.folder;
    let none_yet = backup::list(to).finished.is_empty();
    let shown = to.display().to_string();
    let mut said = back_up(on_drive, &place, &shown, left_out, first, root, runner)?;
    // Once, and only after it worked.
    if none_yet && !backup::list(to).finished.is_empty() {
        said.push_str(&how_to_name_it(on_drive, config, runner)?);
    }
    Ok(said)
}

/// A backup to the drive named in the config, which is only mounted while
/// it runs.
pub(super) fn to_named_drive(
    device: std::path::PathBuf,
    left_out: &LeftOut,
    first: First,
    root: &Path,
    runner: &mut dyn Runner,
) -> Result<String> {
    need_rsync(runner)?;
    // Ctrl+C stops the backup, not bunny: it still has to unmount the drive.
    let _careful = crate::interrupt::Careful::start();
    let drive = named::mount(root, device, runner)?;
    let done = backup::whose::place(drive.at(), root, runner).and_then(|place| {
        // Shown from the drive's top: where bunny mounts it is no help to you.
        let folder = &place.folder;
        let from_top = folder.strip_prefix(drive.at()).unwrap_or(folder);
        let shown = format!("{}, on {}", from_top.display(), drive.device().display());
        back_up(drive.at(), &place, &shown, left_out, first, root, runner)
    });
    drive.end(done, runner)
}

/// `[backup]` in the config. A mistake in it stops the backup: bunny would
/// have to guess what to leave out.
pub(super) fn settings(config: &Path) -> Result<Backup> {
    let cfg = Config::load(config).context("Not backed up")?;
    if let Some(problem) = cfg.backup.problems().first() {
        bail!("Not backed up: {}", cfg.show(problem));
    }
    Ok(cfg.backup)
}

/// The UUID of the drive in the config.
fn named_drive(settings: &Backup, config: &Path) -> Result<String> {
    settings.drive.clone().with_context(|| {
        format!(
            "Not backed up: which drive? {} doesn't name one yet.\n  \
             The first time, mount the drive and say where it is:\n    \
             bunny backup /mnt/backup\n  \
             bunny then shows the lines that name it, so `bunny backup` is enough.",
            config.display()
        )
    })
}

fn need_rsync(runner: &mut dyn Runner) -> Result<()> {
    let asked = runner.output(&["rsync".to_string(), "--version".to_string()]);
    if asked.is_err() {
        bail!(
            "Not backed up: bunny copies your files with rsync, which isn't installed.\n  \
             To install it: bunny add net-misc/rsync"
        );
    }
    Ok(())
}

/// Makes one backup on the drive mounted at `on_drive`, in this computer's
/// `place` there. `shown` is that folder, for the question before the first
/// one.
fn back_up(
    on_drive: &Path,
    place: &backup::whose::Place,
    shown: &str,
    left_out: &LeftOut,
    first: First,
    root: &Path,
    runner: &mut dyn Runner,
) -> Result<String> {
    let to = place.folder.clone();
    if runner.dry() {
        return copy::make(root, left_out, &to, &super::timestamp(), runner);
    }
    drive::check(on_drive, &root.join(HOME), root, runner)?;
    if backup::list(&to).is_empty()
        && !first_one(root, on_drive, place, shown, left_out, first, runner)?
    {
        return Ok("Nothing was changed.".to_string());
    }
    copy::make_folder(&to)?;
    place.write_note()?;
    let _only_one = copy::lock(&to)?;
    let name = super::timestamp();
    let mut said = copy::make(root, left_out, &to, &name, runner)?;
    // The files are safe on the drive, so this is no reason to fail.
    if let Err(err) = last::record(root, &name) {
        said.push_str(&format!(
            "\n⚠ Couldn't write down when this was ({err}), so `bunny status` won't know \
             about this backup."
        ));
    }
    Ok(said)
}

/// The first backup to a drive: says what will happen and asks. Returns
/// whether to go on.
fn first_one(
    root: &Path,
    on_drive: &Path,
    place: &backup::whose::Place,
    shown: &str,
    left_out: &LeftOut,
    first: First,
    runner: &mut dyn Runner,
) -> Result<bool> {
    if first == First::ByHand {
        bail!(
            "Not backed up: this computer has no backup on that drive yet, and the first one \
             is yours to start.\n  Run: bunny backup"
        );
    }
    println!("Measuring your files…");
    let room = copy::room(root, left_out, on_drive, runner)?;
    if crate::interrupt::happened() {
        return Ok(false);
    }
    if let Some(why) = copy::wont_fit(&room) {
        bail!(why);
    }
    let size = |bytes: Option<u64>| bytes.map_or("unknown".to_string(), crate::space::size);
    let config = if root.join(copy::CONFIG).is_dir() {
        format!("\n        and /{}, your bunny config", copy::CONFIG)
    } else {
        String::new()
    };
    println!(
        "\nThe first backup to this drive:\n  \
         from  /{HOME} ({}){config}\n  \
         to    {shown} ({} free)\n  \
         What's already on the drive stays as it is.\n  \
         Old backups are removed: bunny keeps one a day for a month, then one a week.\n  \
         Anyone who has the drive can read the backup, unless the drive is encrypted.{}",
        size(room.needed),
        size(room.free),
        left_out.lines()
    );
    if let Some(name) = &place.name_taken {
        let own = place.folder.file_name().unwrap_or_default();
        println!("{}", name_taken(name, &own.to_string_lossy()));
    }
    Ok(first == First::GoOn || confirm("Back up now?", Default::Yes)?)
}

/// Why this computer's folder, `own`, isn't simply called `name`.
fn name_taken(name: &str, own: &str) -> String {
    format!(
        "\n  This drive already has backups for a computer called \"{name}\": another\n  \
         one, or this one before you reinstalled it. They stay as they are.\n  \
         The new ones go in \"{own}\"."
    )
}

/// After the first backup to a folder: the lines that name its drive in the
/// config. Empty when it names one already, when the config can't be read, or
/// when the folder isn't the drive's top (bunny would start again there).
fn how_to_name_it(on_drive: &Path, config: &Path, runner: &mut dyn Runner) -> Result<String> {
    let folder = on_drive.display().to_string();
    let ask = ["findmnt", "-nvro", "FSROOT,UUID", "--mountpoint", &folder];
    let said = runner.output(&ask.map(str::to_string))?.unwrap_or_default();
    let uuid = match said.trim().split_once(' ') {
        Some(("/", uuid)) if is_uuid(uuid) => uuid,
        _ => return Ok(String::new()),
    };
    Ok(match Config::load(config) {
        Ok(cfg) if cfg.backup.drive.is_none() => {
            let text = cfg.sources.first().map_or("", |main| main.text.as_str());
            lines_to_name_it(uuid, config, text)
        }
        _ => String::new(),
    })
}

fn lines_to_name_it(uuid: &str, config: &Path, text: &str) -> String {
    let (place, section) = if crate::edit::has_section(text, "backup") {
        ("right under the line `[backup]` in", "")
    } else {
        ("at the end of", "    [backup]\n")
    };
    format!(
        "\n\nNext time, bunny can mount this drive by itself. Add this {place} {}:\n\n\
         {section}    drive = \"{uuid}\"\n\n\
         Then plug the drive in and run `bunny backup`, without a folder.",
        config.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "0f3a1c52-8d1e-4f0b-9a55-1c2d3e4f5a6b";

    #[test]
    fn a_taken_name_says_where_the_new_backups_go() {
        assert_eq!(
            name_taken("desktop", "desktop 2"),
            "\n  This drive already has backups for a computer called \"desktop\": another\n  \
             one, or this one before you reinstalled it. They stay as they are.\n  \
             The new ones go in \"desktop 2\"."
        );
    }

    /// Pastes the lines where the message says, as you would.
    fn pasted(text: &str) -> String {
        let said = lines_to_name_it(UUID, Path::new("bunny.toml"), text);
        let lines: String = said
            .lines()
            .filter_map(|l| l.strip_prefix("    "))
            .map(|l| format!("{l}\n"))
            .collect();
        if said.contains("right under the line `[backup]`") {
            text.replace("[backup]\n", &format!("[backup]\n{lines}"))
        } else {
            format!("{text}{lines}")
        }
    }

    #[test]
    fn the_lines_name_the_drive_when_pasted_where_it_says() {
        for text in [
            "packages = []\n",
            "packages = []\n[boot]\n",
            "[backup]\nearlier_versions = true\n[boot]\n",
        ] {
            let cfg = Config::parse(&pasted(text)).unwrap();
            assert_eq!(cfg.backup.drive.as_deref(), Some(UUID), "{text}");
            assert!(cfg.backup.problems().is_empty());
        }
    }

    #[test]
    fn without_a_folder_the_config_has_to_name_a_drive() {
        let drive_in = |config: &Path| named_drive(&settings(config)?, config);
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("bunny.toml");
        std::fs::write(&config, "packages = []\n").unwrap();
        let why = drive_in(&config).unwrap_err().to_string();
        assert!(why.contains("doesn't name one yet"), "{why}");
        // A device name can be another drive tomorrow, and a path could lead
        // anywhere.
        for wrong in ["sdb1", "/dev/sdb1", "../../sda1-aaaa", "My Passport", ""] {
            std::fs::write(&config, format!("[backup]\ndrive = \"{wrong}\"\n")).unwrap();
            let why = drive_in(&config).unwrap_err().to_string();
            assert!(why.contains("isn't a drive's UUID"), "{wrong}: {why}");
            assert!(why.contains("bunny.toml, line 2"), "{wrong}: {why}");
        }
        std::fs::write(&config, format!("[backup]\ndrive = \"{UUID}\"\n")).unwrap();
        assert_eq!(drive_in(&config).unwrap(), UUID);
    }

    #[test]
    fn a_mistake_in_leave_out_stops_the_backup_and_says_where() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("bunny.toml");
        std::fs::write(&config, "[backup]\nleave_out = [\n  \"~/*.iso\",\n]\n").unwrap();
        let why = settings(&config).unwrap_err().to_string();
        assert!(why.starts_with("Not backed up: "), "{why}");
        assert!(why.contains("has \"~/*.iso\", and patterns"), "{why}");
        assert!(why.contains("bunny.toml, line 2"), "{why}");
    }
}
