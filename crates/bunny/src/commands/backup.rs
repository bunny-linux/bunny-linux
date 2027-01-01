//! `bunny backup`: a copy of your files on another drive ([`crate::backup`]).

use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;

use super::{confirm, Default};
use crate::backup::{self, copy, drive};
use crate::earlier::HOME;

pub(crate) fn backup_cmd(folder: &Path, yes: bool, root: &Path) -> anyhow::Result<ExitCode> {
    let real_system = root == Path::new("/");
    // The full path, so a mistyped folder is found before the password.
    let on_drive = folder.canonicalize().with_context(|| {
        format!(
            "Not backed up: there's no folder {}.\n  Name the folder where the drive is \
             mounted, like: bunny backup /mnt/backup",
            folder.display()
        )
    })?;
    if let Some(code) = super::elevate(real_system)? {
        return Ok(code);
    }
    let mut runner = super::runner_for(real_system);
    let to = backup::folder_for(&on_drive, root);
    if !real_system {
        println!(
            "{}",
            copy::make(root, &to, &super::timestamp(), runner.as_mut())?
        );
        return Ok(ExitCode::SUCCESS);
    }

    if runner
        .output(&["rsync".to_string(), "--version".to_string()])
        .is_err()
    {
        anyhow::bail!(
            "Not backed up: bunny copies your files with rsync, which isn't installed.\n  \
             To install it: bunny add net-misc/rsync"
        );
    }
    drive::check(&on_drive, &root.join(HOME), root, runner.as_mut())?;
    if backup::list(&to).is_empty() && !first_one(root, &on_drive, &to, yes, runner.as_mut())? {
        println!("Nothing was changed.");
        return Ok(ExitCode::SUCCESS);
    }
    copy::make_folder(&to)?;
    let _only_one = copy::lock(&to)?;
    println!(
        "{}",
        copy::make(root, &to, &super::timestamp(), runner.as_mut())?
    );
    Ok(ExitCode::SUCCESS)
}

/// The first backup to a drive: says what will happen and asks. Returns
/// whether to go on.
fn first_one(
    root: &Path,
    on_drive: &Path,
    to: &Path,
    yes: bool,
    runner: &mut dyn crate::apply::Runner,
) -> anyhow::Result<bool> {
    println!("Measuring your files…");
    let room = copy::room(root, on_drive, runner)?;
    if let Some(why) = copy::wont_fit(&room) {
        anyhow::bail!(why);
    }
    let size = |bytes: Option<u64>| bytes.map_or("unknown".to_string(), crate::space::size);
    println!(
        "\nThe first backup to this drive:\n  \
         from  /{HOME} ({})\n  \
         to    {} ({} free)\n  \
         What's already on the drive stays as it is.\n  \
         Anyone who has the drive can read the backup, unless the drive is encrypted.",
        size(room.needed),
        to.display(),
        size(room.free)
    );
    Ok(yes || confirm("Back up now?", Default::Yes)?)
}
