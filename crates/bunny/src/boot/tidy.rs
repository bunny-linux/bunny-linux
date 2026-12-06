//! The boot menu's leftover clutter from Gentoo's setup, tidied:
//!
//! - Gentoo's GRUB theme (`GRUB_THEME=…` in `/etc/default/grub`): the line
//!   is commented out, for a plain dark menu until Bunny Linux has its own.
//! - "Bunny Linux GNU/Linux": GRUB's `10_linux` always adds " GNU/Linux" to
//!   `GRUB_DISTRIBUTOR`. bunny's `/etc/grub.d/10_bunny` runs `10_linux` and
//!   changes only the titles ("Bunny Linux", "Advanced options"), and
//!   `10_linux` is made non-executable so grub-mkconfig skips it.
//! - The "(EFI BootNext)" entries from `/etc/grub.d/31_efi_bootnext`, made
//!   non-executable. "UEFI Firmware Settings" (`30_uefi-firmware`) and other
//!   systems (`30_os-prober`) stay.
//!
//! Every file is backed up before it's changed, and it all lives in `/etc`,
//! so undoing the change (a snapshot of `/`) puts it back.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use anyhow::{Context, Result};

pub const DEFAULT_GRUB: &str = "etc/default/grub";
pub const OWN_SCRIPT: &str = "etc/grub.d/10_bunny";
pub const OWN_TEXT: &str = include_str!("10_bunny");
pub const LINUX_SCRIPT: &str = "etc/grub.d/10_linux";
pub const BOOTNEXT_SCRIPT: &str = "etc/grub.d/31_efi_bootnext";
/// Portage's per-package settings: a folder of files, or one file.
pub const PACKAGE_ENV: &str = "etc/portage/package.env";
/// bunny's file in that folder.
pub const PACKAGE_ENV_FILE: &str = "etc/portage/package.env/bunny-grub";
/// The line in it: GRUB gets the settings in `ENV_CONF`.
pub const PACKAGE_ENV_LINE: &str = "sys-boot/grub bunny-grub.conf";
/// Settings for GRUB only, in make.conf's format (portage(5), "package.env").
pub const ENV_CONF: &str = "etc/portage/env/bunny-grub.conf";
pub const ENV_CONF_TEXT: &str = "\
# Written by bunny, for sys-boot/grub only (see /etc/portage/package.env/bunny-grub).
# Keeps the boot menu tidy when GRUB is reinstalled: leaves out the
# \"(EFI BootNext)\" entries' script. Undoing the switch that wrote this
# removes it.
INSTALL_MASK=\"/etc/grub.d/31_efi_bootnext\"
";
/// GRUB's package bashrc (portage(5), "/etc/portage/env/": sourced for
/// `${CATEGORY}/${PN}:${SLOT}`).
pub const BASHRC: &str = "etc/portage/env/sys-boot/grub:2";
pub const BASHRC_TEXT: &str = include_str!("grub-bashrc");
/// Written above a theme line bunny turned off.
const THEME_NOTE: &str =
    "# Turned off by bunny: a plain menu until Bunny Linux has its own look. Remove the # to bring it back.";

/// One thing to tidy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tidy {
    /// Comment out `GRUB_THEME=` in `/etc/default/grub`.
    Theme,
    /// Install `10_bunny` and make `10_linux` non-executable.
    Titles,
    /// Make `31_efi_bootnext` non-executable.
    BootNext,
    /// Tell Portage to keep the tidy-up when GRUB is reinstalled.
    KeepOnReinstall,
    /// On a system that says it's Bunny Linux (`/etc/os-release`, from
    /// sys-apps/bunny-release), set `GRUB_DISTRIBUTOR="Bunny Linux"` where
    /// it still says Gentoo (a Gentoo install moved to Bunny Linux).
    Name,
    /// Put back the disk-unlock setting (`rd.luks.uuid=…`) that this system
    /// started with when `/etc/default/grub` no longer has it: a GRUB update
    /// can replace that file with Gentoo's own, dropping the line
    /// `bunny install` added, and the next `grub-mkconfig` then writes a
    /// main entry that never asks for the disk password.
    Unlock,
}

impl Tidy {
    /// One line for the plan.
    pub fn describe(&self) -> &'static str {
        match self {
            Tidy::Theme => "turn off Gentoo's menu theme (GRUB_THEME in /etc/default/grub)",
            Tidy::Titles => {
                "call the main entry by the system's name alone, without \" GNU/Linux\", and \
                 its submenu \"Advanced options\" (/etc/grub.d/10_bunny instead of 10_linux)"
            }
            Tidy::BootNext => {
                "remove the \"(EFI BootNext)\" entries (/etc/grub.d/31_efi_bootnext; \
                 \"UEFI Firmware Settings\" stays)"
            }
            Tidy::KeepOnReinstall => {
                "keep it tidy when GRUB is reinstalled (settings for sys-boot/grub in \
                 /etc/portage/package.env/bunny-grub and /etc/portage/env)"
            }
            Tidy::Name => {
                "call the system \"Bunny Linux\" in the boot menu, as /etc/os-release does \
                 (GRUB_DISTRIBUTOR in /etc/default/grub)"
            }
            Tidy::Unlock => {
                "put back the disk-unlock setting this system started with (rd.luks.uuid in \
                 GRUB_CMDLINE_LINUX, /etc/default/grub): without it, the main entry \
                 wouldn't ask for the disk password"
            }
        }
    }
}

fn executable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Whether a line of `/etc/default/grub` sets a theme.
fn sets_theme(line: &str) -> bool {
    let line = line.trim_start();
    let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
    line.starts_with("GRUB_THEME=")
}

/// `/etc/default/grub` with every theme line commented out.
pub fn without_theme(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if sets_theme(line) {
            out.push_str(THEME_NOTE);
            out.push('\n');
            out.push('#');
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The name the boot menu gives the system: the last `GRUB_DISTRIBUTOR=`
/// in `/etc/default/grub`, as the shell would read it.
pub fn distributor(text: &str) -> Option<String> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim_start();
            let l = l.strip_prefix("export ").unwrap_or(l).trim_start();
            l.strip_prefix("GRUB_DISTRIBUTOR=")
        })
        .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string())
        .next_back()
}

/// Whether `/etc/os-release` says this is Bunny Linux (`ID=bunny`).
fn says_bunny(root: &Path) -> bool {
    std::fs::read_to_string(root.join("etc/os-release")).is_ok_and(|t| {
        t.lines()
            .any(|l| l.trim().trim_matches('"') == "ID=bunny" || l.trim() == "ID=\"bunny\"")
    })
}

/// The name bunny gives a Bunny Linux system in the boot menu.
pub const NAME: &str = "Bunny Linux";

/// `/etc/default/grub` with Bunny Linux's name set last (so it wins).
pub fn with_name(text: &str) -> String {
    let mut out = text.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!(
        "\n# Added by bunny: the boot menu says what /etc/os-release says.\nGRUB_DISTRIBUTOR=\"{NAME}\"\n"
    ));
    out
}

/// The `rd.luks.uuid=…` settings the running system started with, from
/// `/proc/cmdline` (under `root`).
pub fn started_unlocking(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join("proc/cmdline"))
        .unwrap_or_default()
        .split_whitespace()
        .filter(|w| w.starts_with("rd.luks.uuid="))
        .map(String::from)
        .collect()
}

/// Whether a line of `/etc/default/grub` (not commented out) sets an
/// `rd.luks.uuid=`.
fn grub_unlocks(text: &str) -> bool {
    text.lines()
        .map(str::trim_start)
        .any(|l| !l.starts_with('#') && l.contains("rd.luks.uuid="))
}

/// `/etc/default/grub` with the disk-unlock settings added to whatever
/// `GRUB_CMDLINE_LINUX` already holds.
pub fn with_unlock(text: &str, settings: &[String]) -> String {
    let mut out = text.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!(
        "\n# Added by bunny: the disk-unlock setting this system starts with.\n\
         GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX {}\"\n",
        settings.join(" ")
    ));
    out
}

/// What's left to tidy on the system at `root`.
pub fn needed(root: &Path) -> Vec<Tidy> {
    let mut out = Vec::new();
    if std::fs::read_to_string(root.join(DEFAULT_GRUB))
        .is_ok_and(|text| text.lines().any(sets_theme))
    {
        out.push(Tidy::Theme);
    }
    let linux = root.join(LINUX_SCRIPT);
    if linux.is_file()
        && (executable(&linux)
            || std::fs::read_to_string(root.join(OWN_SCRIPT))
                .ok()
                .as_deref()
                != Some(OWN_TEXT)
            || !executable(&root.join(OWN_SCRIPT)))
    {
        out.push(Tidy::Titles);
    }
    if executable(&root.join(BOOTNEXT_SCRIPT)) {
        out.push(Tidy::BootNext);
    }
    if (linux.is_file() || root.join(BOOTNEXT_SCRIPT).is_file()) && !kept_on_reinstall(root) {
        out.push(Tidy::KeepOnReinstall);
    }
    // The laptop VM's menu still said "Gentoo" after the titles were tidied:
    // GRUB_DISTRIBUTOR was Gentoo's. Only on a system that is Bunny Linux.
    if says_bunny(root)
        && std::fs::read_to_string(root.join(DEFAULT_GRUB))
            .is_ok_and(|t| distributor(&t).as_deref() != Some(NAME))
    {
        out.push(Tidy::Name);
    }
    // The G16 (December 5): a GRUB update had replaced /etc/default/grub,
    // and the next switch's grub-mkconfig wrote a main entry without
    // rd.luks.uuid, so the laptop never asked for its password.
    if !started_unlocking(root).is_empty()
        && std::fs::read_to_string(root.join(DEFAULT_GRUB)).is_ok_and(|t| !grub_unlocks(&t))
    {
        out.push(Tidy::Unlock);
    }
    out
}

fn has_text(path: &Path, text: &str) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t == text)
}

/// Whether package.env (a folder or one file) gives GRUB bunny's settings.
fn package_env_has_line(root: &Path) -> bool {
    let path = root.join(PACKAGE_ENV);
    let has = |p: &Path| {
        std::fs::read_to_string(p).is_ok_and(|t| t.lines().any(|l| l.trim() == PACKAGE_ENV_LINE))
    };
    if path.is_dir() {
        has(&root.join(PACKAGE_ENV_FILE))
    } else {
        has(&path)
    }
}

/// Whether Portage is set up to keep the tidy-up when GRUB is reinstalled.
/// A GRUB bashrc that isn't bunny's is left alone (and counts as done, so
/// it isn't offered at every switch).
fn kept_on_reinstall(root: &Path) -> bool {
    let bashrc = root.join(BASHRC);
    has_text(&root.join(ENV_CONF), ENV_CONF_TEXT)
        && package_env_has_line(root)
        && (has_text(&bashrc, BASHRC_TEXT) || bashrc.exists() && !ours(&bashrc))
}

/// Whether bunny wrote the file at `path` (an older version of it, maybe).
fn ours(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t.starts_with("# Written by bunny"))
}

fn write_file(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("Couldn't create {}", dir.display()))?;
    }
    std::fs::write(path, text).with_context(|| format!("Couldn't write {}", path.display()))
}

/// Writes the Portage settings for GRUB (see the module's notes).
fn keep_on_reinstall(root: &Path, backup: &Path) -> Result<()> {
    write_file(&root.join(ENV_CONF), ENV_CONF_TEXT)?;
    let bashrc = root.join(BASHRC);
    if !bashrc.exists() || ours(&bashrc) {
        write_file(&bashrc, BASHRC_TEXT)?;
    }
    if package_env_has_line(root) {
        return Ok(());
    }
    let package_env = root.join(PACKAGE_ENV);
    if package_env.is_file() {
        // One file for every package: add bunny's line at the end.
        back_up(root, PACKAGE_ENV, backup)?;
        let mut text = std::fs::read_to_string(&package_env)
            .with_context(|| format!("Couldn't read {}", package_env.display()))?;
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("# Added by bunny: keeps the boot menu tidy when GRUB is reinstalled.\n");
        text.push_str(PACKAGE_ENV_LINE);
        text.push('\n');
        std::fs::write(&package_env, text)
            .with_context(|| format!("Couldn't write {}", package_env.display()))
    } else {
        write_file(
            &root.join(PACKAGE_ENV_FILE),
            &format!(
                "# Written by bunny: keeps the boot menu tidy when GRUB is reinstalled.\n{PACKAGE_ENV_LINE}\n"
            ),
        )
    }
}

/// Copies `rel` (under `root`) into `backup`, at the same relative path,
/// keeping its permissions.
fn back_up(root: &Path, rel: &str, backup: &Path) -> Result<()> {
    let from = root.join(rel);
    if !from.exists() {
        return Ok(());
    }
    let to = backup.join(rel);
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("Couldn't create {}", dir.display()))?;
    }
    std::fs::copy(&from, &to).with_context(|| format!("Couldn't back up {}", from.display()))?;
    Ok(())
}

fn set_mode(path: &Path, mode: u32) -> Result<()> {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
        .with_context(|| format!("Couldn't change {}", path.display()))
}

/// Makes the changes in `todo`, backing up each file into `backup` first
/// (`<backup>/etc/default/grub`, `<backup>/etc/grub.d/…`). Doesn't run
/// grub-mkconfig: the caller does, once.
pub fn apply(root: &Path, todo: &[Tidy], backup: &Path) -> Result<()> {
    for item in todo {
        match item {
            Tidy::Theme => {
                back_up(root, DEFAULT_GRUB, backup)?;
                let path = root.join(DEFAULT_GRUB);
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("Couldn't read {}", path.display()))?;
                std::fs::write(&path, without_theme(&text))
                    .with_context(|| format!("Couldn't write {}", path.display()))?;
            }
            Tidy::Titles => {
                back_up(root, LINUX_SCRIPT, backup)?;
                back_up(root, OWN_SCRIPT, backup)?;
                // bunny's script first, so there's never a moment with
                // neither: it prints nothing while 10_linux still runs.
                let own = root.join(OWN_SCRIPT);
                std::fs::write(&own, OWN_TEXT)
                    .with_context(|| format!("Couldn't write {}", own.display()))?;
                set_mode(&own, 0o755)?;
                set_mode(&root.join(LINUX_SCRIPT), 0o644)?;
            }
            Tidy::BootNext => {
                back_up(root, BOOTNEXT_SCRIPT, backup)?;
                set_mode(&root.join(BOOTNEXT_SCRIPT), 0o644)?;
            }
            Tidy::KeepOnReinstall => keep_on_reinstall(root, backup)?,
            Tidy::Name => {
                back_up(root, DEFAULT_GRUB, backup)?;
                let path = root.join(DEFAULT_GRUB);
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("Couldn't read {}", path.display()))?;
                std::fs::write(&path, with_name(&text))
                    .with_context(|| format!("Couldn't write {}", path.display()))?;
            }
            Tidy::Unlock => {
                let settings = started_unlocking(root);
                if settings.is_empty() {
                    continue;
                }
                back_up(root, DEFAULT_GRUB, backup)?;
                let path = root.join(DEFAULT_GRUB);
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("Couldn't read {}", path.display()))?;
                std::fs::write(&path, with_unlock(&text, &settings))
                    .with_context(|| format!("Couldn't write {}", path.display()))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn a_lost_disk_unlock_setting_is_put_back() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("proc")).unwrap();
        std::fs::create_dir_all(r.join("etc/default")).unwrap();
        std::fs::write(
            r.join("proc/cmdline"),
            "BOOT_IMAGE=/vmlinuz root=UUID=1 ro rootflags=subvol=@ rd.luks.uuid=abc quiet\n",
        )
        .unwrap();
        // Gentoo's own file, as a GRUB update leaves it.
        std::fs::write(
            r.join(DEFAULT_GRUB),
            "GRUB_DISTRIBUTOR=\"Gentoo\"\n#GRUB_CMDLINE_LINUX=\"\"\n# rd.luks.uuid=in-a-comment\n",
        )
        .unwrap();
        assert!(needed(r).contains(&Tidy::Unlock));
        apply(r, &[Tidy::Unlock], &r.join("b")).unwrap();
        let text = std::fs::read_to_string(r.join(DEFAULT_GRUB)).unwrap();
        assert!(text.ends_with("GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX rd.luks.uuid=abc\"\n"));
        assert!(r.join("b").join(DEFAULT_GRUB).is_file());
        assert!(!needed(r).contains(&Tidy::Unlock));
    }

    #[test]
    fn an_unencrypted_system_or_one_that_still_unlocks_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("proc")).unwrap();
        std::fs::create_dir_all(r.join("etc/default")).unwrap();
        std::fs::write(r.join(DEFAULT_GRUB), "GRUB_THEME=x\n").unwrap();
        std::fs::write(r.join("proc/cmdline"), "root=UUID=1 ro\n").unwrap();
        assert!(!needed(r).contains(&Tidy::Unlock));
        std::fs::write(r.join("proc/cmdline"), "root=UUID=1 rd.luks.uuid=abc\n").unwrap();
        std::fs::write(
            r.join(DEFAULT_GRUB),
            "GRUB_CMDLINE_LINUX=\"rd.luks.uuid=abc\"\n",
        )
        .unwrap();
        assert!(!needed(r).contains(&Tidy::Unlock));
    }

    const GENTOO_DEFAULT: &str = "GRUB_DISTRIBUTOR=\"Gentoo\"\n\
        #GRUB_THEME=\"/boot/grub/themes/starfield/theme.txt\"\n\
        GRUB_THEME=\"/usr/share/grub/themes/gentoo_glass/theme.txt\"\n\
        \n# Added by bunny install\nGRUB_DISTRIBUTOR=\"Bunny Linux\"\n";

    /// A system as Gentoo's GRUB leaves it.
    pub(crate) fn gentoo_root() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("etc/grub.d")).unwrap();
        std::fs::create_dir_all(r.join("etc/default")).unwrap();
        std::fs::write(r.join(DEFAULT_GRUB), GENTOO_DEFAULT).unwrap();
        for (name, text) in [
            ("10_linux", "#! /bin/sh\necho linux\n"),
            ("30_os-prober", "#! /bin/sh\n"),
            ("30_uefi-firmware", "#! /bin/sh\n"),
            ("31_efi_bootnext", "#! /bin/sh\n"),
        ] {
            let p = r.join("etc/grub.d").join(name);
            std::fs::write(&p, text).unwrap();
            set_mode(&p, 0o755).unwrap();
        }
        dir
    }

    #[test]
    fn finds_all_of_it_on_a_gentoo_system() {
        let root = gentoo_root();
        assert_eq!(
            needed(root.path()),
            vec![
                Tidy::Theme,
                Tidy::Titles,
                Tidy::BootNext,
                Tidy::KeepOnReinstall
            ]
        );
    }

    #[test]
    fn a_bunny_system_still_called_gentoo_gets_its_name() {
        let root = gentoo_root();
        let r = root.path();
        std::fs::write(r.join(DEFAULT_GRUB), "GRUB_DISTRIBUTOR=\"Gentoo\"\n").unwrap();
        // Plain Gentoo: its name is right.
        assert!(!needed(r).contains(&Tidy::Name));
        std::fs::create_dir_all(r.join("usr/lib/bunny-release")).unwrap();
        std::fs::write(
            r.join("usr/lib/bunny-release/os-release"),
            "NAME=\"Bunny Linux\"\nID=bunny\nID_LIKE=gentoo\n",
        )
        .unwrap();
        std::os::unix::fs::symlink(
            "../usr/lib/bunny-release/os-release",
            r.join("etc/os-release"),
        )
        .unwrap();
        assert!(needed(r).contains(&Tidy::Name));
        apply(r, &[Tidy::Name], &r.join("b")).unwrap();
        let text = std::fs::read_to_string(r.join(DEFAULT_GRUB)).unwrap();
        assert_eq!(distributor(&text).as_deref(), Some("Bunny Linux"));
        assert!(text.starts_with("GRUB_DISTRIBUTOR=\"Gentoo\"\n"), "{text}");
        assert!(!needed(r).contains(&Tidy::Name));
        // The old file is in the backup.
        assert!(r.join("b").join(DEFAULT_GRUB).is_file());
    }

    #[test]
    fn portage_is_told_to_keep_it_when_grub_is_reinstalled() {
        let root = gentoo_root();
        let r = root.path();
        apply(r, &needed(r), &r.join("b")).unwrap();
        assert_eq!(
            std::fs::read_to_string(r.join(ENV_CONF)).unwrap(),
            ENV_CONF_TEXT
        );
        assert!(ENV_CONF_TEXT.contains("INSTALL_MASK=\"/etc/grub.d/31_efi_bootnext\""));
        // 10_linux isn't masked: 10_bunny runs it.
        assert!(!ENV_CONF_TEXT.contains("10_linux"));
        assert_eq!(
            std::fs::read_to_string(r.join(PACKAGE_ENV_FILE)).unwrap(),
            "# Written by bunny: keeps the boot menu tidy when GRUB is reinstalled.\n\
             sys-boot/grub bunny-grub.conf\n"
        );
        assert_eq!(
            std::fs::read_to_string(r.join(BASHRC)).unwrap(),
            BASHRC_TEXT
        );
        assert!(needed(r).is_empty());
    }

    #[test]
    fn a_package_env_file_gets_one_line_added() {
        let root = gentoo_root();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/portage")).unwrap();
        std::fs::write(r.join(PACKAGE_ENV), "media-gfx/gimp debug.conf").unwrap();
        let backup = r.join("b");
        apply(r, &[Tidy::KeepOnReinstall], &backup).unwrap();
        let text = std::fs::read_to_string(r.join(PACKAGE_ENV)).unwrap();
        assert!(text.starts_with("media-gfx/gimp debug.conf\n"), "{text}");
        assert!(
            text.ends_with("\nsys-boot/grub bunny-grub.conf\n"),
            "{text}"
        );
        assert_eq!(
            std::fs::read_to_string(backup.join(PACKAGE_ENV)).unwrap(),
            "media-gfx/gimp debug.conf"
        );
        assert!(!needed(r).contains(&Tidy::KeepOnReinstall));
        // Once only.
        apply(r, &[Tidy::KeepOnReinstall], &backup).unwrap();
        assert_eq!(std::fs::read_to_string(r.join(PACKAGE_ENV)).unwrap(), text);
    }

    #[test]
    fn someone_else_s_grub_bashrc_is_left_alone() {
        let root = gentoo_root();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/portage/env/sys-boot")).unwrap();
        std::fs::write(r.join(BASHRC), "echo mine\n").unwrap();
        apply(r, &[Tidy::KeepOnReinstall], &r.join("b")).unwrap();
        assert_eq!(
            std::fs::read_to_string(r.join(BASHRC)).unwrap(),
            "echo mine\n"
        );
        assert!(r.join(ENV_CONF).is_file());
        assert!(!needed(r).contains(&Tidy::KeepOnReinstall));
    }

    #[test]
    fn an_older_bunny_bashrc_is_updated() {
        let root = gentoo_root();
        let r = root.path();
        apply(r, &needed(r), &r.join("b")).unwrap();
        std::fs::write(r.join(BASHRC), "# Written by bunny, long ago\n").unwrap();
        assert_eq!(needed(r), vec![Tidy::KeepOnReinstall]);
        apply(r, &needed(r), &r.join("b")).unwrap();
        assert_eq!(
            std::fs::read_to_string(r.join(BASHRC)).unwrap(),
            BASHRC_TEXT
        );
    }

    /// Sources the bashrc as Portage would in `phase`, with GRUB's files in
    /// a fake image folder; returns 10_linux's mode afterwards.
    fn bashrc_in_phase(phase: &str) -> u32 {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("image");
        std::fs::create_dir_all(image.join("etc/grub.d")).unwrap();
        let linux = image.join("etc/grub.d/10_linux");
        std::fs::write(&linux, "#! /bin/sh\n").unwrap();
        set_mode(&linux, 0o755).unwrap();
        let bashrc = dir.path().join("bashrc");
        std::fs::write(&bashrc, BASHRC_TEXT).unwrap();
        let ok = std::process::Command::new("bash")
            .arg("-c")
            .arg("source \"$1\"")
            .arg("bash")
            .arg(&bashrc)
            .env("EBUILD_PHASE", phase)
            // EAPI 7 and later: no slash at the end.
            .env("ED", &image)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        std::fs::metadata(&linux).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_bashrc_installs_10_linux_not_executable() {
        assert_eq!(bashrc_in_phase("preinst"), 0o644);
        // Only just before the files go in place; other phases are left alone.
        assert_eq!(bashrc_in_phase("install"), 0o755);
        assert_eq!(bashrc_in_phase("postinst"), 0o755);
    }

    #[test]
    fn tidies_backs_up_and_is_done_once() {
        let root = gentoo_root();
        let r = root.path();
        let backup = r.join("var/lib/bunny/backups/1");
        apply(r, &needed(r), &backup).unwrap();

        let grub = std::fs::read_to_string(r.join(DEFAULT_GRUB)).unwrap();
        assert!(grub.contains("#GRUB_THEME=\"/usr/share/grub/themes/gentoo_glass/theme.txt\""));
        assert!(!grub.lines().any(sets_theme), "{grub}");
        assert!(grub.contains("GRUB_DISTRIBUTOR=\"Bunny Linux\""));
        assert!(grub.contains("Turned off by bunny"));
        assert_eq!(
            std::fs::read_to_string(r.join(OWN_SCRIPT)).unwrap(),
            OWN_TEXT
        );
        assert!(executable(&r.join(OWN_SCRIPT)));
        assert!(!executable(&r.join(LINUX_SCRIPT)));
        assert!(!executable(&r.join(BOOTNEXT_SCRIPT)));
        // Firmware settings and other systems stay.
        assert!(executable(&r.join("etc/grub.d/30_uefi-firmware")));
        assert!(executable(&r.join("etc/grub.d/30_os-prober")));

        // The originals are in the backup, as they were.
        assert_eq!(
            std::fs::read_to_string(backup.join(DEFAULT_GRUB)).unwrap(),
            GENTOO_DEFAULT
        );
        assert!(executable(&backup.join(LINUX_SCRIPT)));
        assert!(executable(&backup.join(BOOTNEXT_SCRIPT)));

        assert!(needed(r).is_empty());
        // Commenting out again changes nothing.
        assert_eq!(without_theme(&grub), grub);
    }

    #[test]
    fn a_grub_update_that_turns_10_linux_back_on_is_noticed() {
        let root = gentoo_root();
        let r = root.path();
        apply(r, &needed(r), &r.join("b")).unwrap();
        set_mode(&r.join(LINUX_SCRIPT), 0o755).unwrap();
        assert_eq!(needed(r), vec![Tidy::Titles]);
    }

    #[test]
    fn nothing_to_do_without_gentoo_s_files() {
        let dir = tempfile::tempdir().unwrap();
        assert!(needed(dir.path()).is_empty());
    }

    /// Runs bunny's script next to a fake 10_linux, as grub-mkconfig would.
    fn run_own_script(linux_mode: u32) -> String {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let linux = d.join("10_linux");
        std::fs::write(
            &linux,
            "#! /bin/sh\ncat <<'X'\n\
             menuentry 'Bunny Linux GNU/Linux' --class bunny $menuentry_id_option 'gnulinux-simple-u' {\n\
             \tlinux /vmlinuz-6.12 root=UUID=u\n}\n\
             submenu 'Advanced options for Bunny Linux GNU/Linux' $menuentry_id_option 'gnulinux-advanced-u' {\n\
             \tmenuentry 'Bunny Linux GNU/Linux, with Linux 6.12' --class bunny {\n\
             \t\techo 'Loading Linux 6.12 ...'\n\t}\n}\nX\n",
        )
        .unwrap();
        set_mode(&linux, linux_mode).unwrap();
        let own = d.join("10_bunny");
        std::fs::write(&own, OWN_TEXT).unwrap();
        set_mode(&own, 0o755).unwrap();
        // Through sh, not by running the file: running a file another test
        // thread has just written can fail with "Text file busy" (that thread
        // can still hold it open while it forks), which failed CI once.
        let out = std::process::Command::new("sh")
            .arg(&own)
            .env("GRUB_DISTRIBUTOR", "Bunny Linux")
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    }

    #[test]
    fn the_script_tidies_only_the_titles() {
        let out = run_own_script(0o644);
        assert!(
            out.contains("menuentry 'Bunny Linux' --class bunny"),
            "{out}"
        );
        assert!(
            out.contains("submenu 'Advanced options' $menuentry_id_option"),
            "{out}"
        );
        assert!(
            out.contains("menuentry 'Bunny Linux, with Linux 6.12'"),
            "{out}"
        );
        assert!(!out.contains("GNU/Linux"), "{out}");
        assert!(out.contains("linux /vmlinuz-6.12 root=UUID=u"));
    }

    #[test]
    fn the_script_stays_quiet_while_10_linux_runs_itself() {
        assert_eq!(run_own_script(0o755).trim(), "");
    }
}
