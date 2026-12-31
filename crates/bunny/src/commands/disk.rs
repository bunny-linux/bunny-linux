//! `bunny disk`: shows the drives in this computer. It only looks.

use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;

use crate::{apply, disk_view, disks, wifi};

pub(crate) fn disk_cmd(devices: bool, lsblk: Option<&Path>) -> anyhow::Result<ExitCode> {
    let disks = disks::ask_lsblk(disks::LSBLK_WITH_SPACE, lsblk, &mut apply::SystemRunner)
        .and_then(|json| disks::parse(&json))
        .context(
            "Couldn't see this computer's drives. Nothing was changed.\n  \
             bunny asks the program lsblk for them. To see what's wrong with it, run: lsblk",
        )?;
    let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let view = disk_view::View {
        system: disk_view::system_name(&os_release),
        devices,
        console: wifi::on_console(),
    };
    print!("{}", view.render(&disks));
    Ok(ExitCode::SUCCESS)
}
