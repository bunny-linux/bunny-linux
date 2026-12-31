//! Putting a system on the prepared disk: Gentoo's stage3 (the base
//! system), Portage settings, fstab, then the rest inside the new system
//! (`inside.sh`, run with chroot): packages, the kernel, the boot menu and
//! the user's account.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::layout::{Choices, Uuids, HOME_KEY};
use super::say;
use crate::apply::Runner;

pub const MIRROR: &str = "https://distfiles.gentoo.org/releases/amd64/autobuilds";
const INSIDE: &str = include_str!("inside.sh");
/// Turns swap on after `/swap` is mounted (OpenRC's swap service runs too early).
const SWAPFILES: &str = include_str!("swapfiles.initd");
const ZRAM: &str = include_str!("zram.initd");

/// What goes into the new system besides the disk layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub username: String,
    pub hostname: String,
    /// Start the SSH server at boot (off unless asked for).
    pub ssh: bool,
    /// e.g. `America/Toronto` (a name under /usr/share/zoneinfo).
    pub timezone: String,
    /// The console keyboard layout, e.g. `us`.
    pub keymap: String,
}

/// The stage3 path from `latest-stage3-amd64-openrc.txt` (a signed text
/// file whose first non-comment line names the newest tarball).
pub fn latest_stage3(listing: &str) -> Option<String> {
    listing
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_whitespace().next())
        .find(|p| p.contains("stage3-amd64-openrc-") && p.ends_with(".tar.xz"))
        .map(String::from)
}

/// The SHA512 checksum for `file` in a Gentoo `.DIGESTS` file.
pub fn sha512_for(digests: &str, file: &str) -> Option<String> {
    let mut lines = digests.lines();
    while let Some(line) = lines.next() {
        if line.trim() == "# SHA512 HASH" {
            let next = lines.next()?;
            let mut words = next.split_whitespace();
            let (hash, name) = (words.next()?, words.next()?);
            if name == file && hash.len() == 128 {
                return Some(hash.to_lowercase());
            }
        }
    }
    None
}

/// The packages for a minimal Bunny Linux system: what the computer needs
/// to start, then the rest (the same lists `bunny install` writes into the
/// new system's config).
pub fn packages(choices: &Choices) -> Vec<&'static str> {
    let mut out = super::starter::boot_packages(choices);
    out.extend(super::starter::BASE_PACKAGES);
    out
}

fn s(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| p.to_string()).collect()
}

/// Writes a file in the new system, or says it would on a dry run.
fn put(runner: &dyn Runner, path: &Path, text: &str, mode: Option<u32>) -> Result<()> {
    if runner.dry() {
        super::would(runner, "write", &path.display().to_string());
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Couldn't create {}", parent.display()))?;
    }
    std::fs::write(path, text).with_context(|| format!("Couldn't write {}", path.display()))?;
    if let Some(mode) = mode {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

fn append(runner: &dyn Runner, path: &Path, text: &str) -> Result<()> {
    if runner.dry() {
        super::would(runner, "add to", &path.display().to_string());
        return Ok(());
    }
    let mut old = std::fs::read_to_string(path).unwrap_or_default();
    old.push_str(text);
    std::fs::write(path, old).with_context(|| format!("Couldn't write {}", path.display()))
}

/// Copies iwd's known networks (`*.psk`, `*.open`, `*.8021x`) from `from`
/// to `to`, readable by root only, as iwd keeps them. They hold Wi-Fi
/// passwords: they go into the new system and nowhere else. Returns how
/// many were copied (`None` when there were none).
pub fn copy_wifi_networks(from: &Path, to: &Path, runner: &dyn Runner) -> Result<Option<usize>> {
    use std::os::unix::fs::PermissionsExt;
    let Ok(entries) = std::fs::read_dir(from) else {
        return Ok(None);
    };
    let networks: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            matches!(
                p.extension().and_then(|e| e.to_str()),
                Some("psk" | "open" | "8021x")
            )
        })
        .collect();
    if networks.is_empty() {
        return Ok(None);
    }
    if runner.dry() {
        super::would(
            runner,
            "copy",
            &format!("{} Wi-Fi network(s) to {}", networks.len(), to.display()),
        );
        return Ok(Some(networks.len()));
    }
    std::fs::create_dir_all(to).with_context(|| format!("Couldn't create {}", to.display()))?;
    std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o700))?;
    for network in &networks {
        let target = to.join(network.file_name().unwrap_or_default());
        std::fs::copy(network, &target)
            .with_context(|| format!("Couldn't copy a Wi-Fi network to {}", to.display()))?;
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(Some(networks.len()))
}

/// Downloads the newest OpenRC stage3, checks Gentoo's signature and its
/// checksum, and unpacks it into the new system.
pub fn unpack_stage3(choices: &Choices, runner: &mut dyn Runner) -> Result<()> {
    unpack_stage3_with_key(choices, &super::signature::key_path(), runner)
}

/// [`unpack_stage3`], checking the signature with the keys in `key` (an
/// armored file, normally Gentoo's on the live system).
pub fn unpack_stage3_with_key(
    choices: &Choices,
    key: &Path,
    runner: &mut dyn Runner,
) -> Result<()> {
    use super::signature::{dearmor, refused_message, spaced, verdict, Verdict};
    let mnt = &choices.mnt;
    say(
        runner,
        "Setting the clock (downloads check it)",
        "Sets this computer's clock from the internet: secure downloads and\n\
         the prebuilt packages' signatures can only be checked with the right time.",
    );
    // -t 60: give up after a minute instead of waiting forever (a network
    // that blocks time servers). The downloads then say what's wrong.
    let _ = runner.run(&s(&[
        "chronyd",
        "-q",
        "-t",
        "60",
        "server pool.ntp.org iburst",
    ]));

    say(
        runner,
        "Downloading Gentoo's newest base system (stage3)",
        "Downloads the newest OpenRC stage3 (Gentoo's starting point: a small,\n\
         working system), its signature and its checksums from distfiles.gentoo.org.",
    );
    let listing = runner.output(&s(&[
        "wget",
        "-qO-",
        &format!("{MIRROR}/latest-stage3-amd64-openrc.txt"),
    ]))?;
    let path = match listing.as_deref().and_then(latest_stage3) {
        Some(p) => p,
        None if runner.dry() => "<date>/stage3-amd64-openrc-<date>.tar.xz".to_string(),
        None => bail!(
            "Couldn't find the newest stage3 on Gentoo's mirror ({MIRROR}).\n  \
             Check that this computer is online (ping distfiles.gentoo.org), then run bunny install again."
        ),
    };
    let file = path.rsplit('/').next().unwrap_or(&path).to_string();
    let tarball = mnt.join(&file);
    let signature = mnt.join(format!("{file}.asc"));
    let digests = mnt.join(format!("{file}.DIGESTS"));
    let keyring = mnt.join(".bunny-gentoo-release.gpg");
    let tidy = || {
        for f in [&tarball, &signature, &digests, &keyring] {
            let _ = std::fs::remove_file(f);
        }
    };
    for (url, to) in [
        (format!("{MIRROR}/{path}"), &tarball),
        (format!("{MIRROR}/{path}.asc"), &signature),
        (format!("{MIRROR}/{path}.DIGESTS"), &digests),
    ] {
        if !runner.run(&s(&[
            "wget",
            "-q",
            "--show-progress",
            "-O",
            &to.to_string_lossy(),
            &url,
        ]))? {
            if !runner.dry() {
                tidy();
            }
            bail!("Couldn't download {url}. Check the connection, then run bunny install again.");
        }
    }

    say(
        runner,
        "Checking the download",
        "Checks Gentoo's signature on the download with Gentoo's release key from\n\
         this USB (never a key from the mirror), then its SHA512 checksum, so a\n\
         changed or damaged file is never used.",
    );
    let gpgv = s(&[
        "gpgv",
        "--status-fd",
        "1",
        "--keyring",
        &keyring.to_string_lossy(),
        &signature.to_string_lossy(),
        &tarball.to_string_lossy(),
    ]);
    if runner.dry() {
        runner.run(&gpgv)?;
    } else {
        let armored = std::fs::read_to_string(key).unwrap_or_default();
        let Some(binary) = dearmor(&armored) else {
            tidy();
            bail!(
                "Gentoo's release key ({}) is missing or can't be read, so the download\n  \
                 can't be checked. Nothing was unpacked. Reinstall it\n  \
                 (emerge --oneshot sec-keys/openpgp-keys-gentoo-release), then run bunny install again.",
                key.display()
            );
        };
        std::fs::write(&keyring, binary).context("Couldn't write Gentoo's key for gpgv")?;
        let checked = runner.run_quiet(&gpgv, &mut |_| {});
        let _ = std::fs::remove_file(&keyring);
        let (_, status) = match checked {
            Ok(done) => done,
            Err(e) => {
                tidy();
                return Err(e.context("Couldn't check Gentoo's signature"));
            }
        };
        match verdict(&status) {
            Verdict::Good { fingerprint } => {
                println!("  Signed by Gentoo's release key {}.", spaced(&fingerprint))
            }
            Verdict::Refused(why) => {
                tidy();
                bail!("{}", refused_message(&file, &why));
            }
        }

        let text = std::fs::read_to_string(&digests).context("Couldn't read the checksum file")?;
        let Some(expected) = sha512_for(&text, &file) else {
            tidy();
            bail!("The checksum file doesn't list {file}, so the download can't be checked.");
        };
        let got = runner
            .output(&s(&["sha512sum", &tarball.to_string_lossy()]))?
            .and_then(|o| o.split_whitespace().next().map(String::from))
            .unwrap_or_default();
        if got != expected {
            tidy();
            bail!("The download is damaged (its checksum doesn't match). Run bunny install again.");
        }
    }

    say(
        runner,
        "Unpacking",
        &format!("Unpacks the base system into {}.", mnt.display()),
    );
    if !runner.run(&s(&[
        "tar",
        "xpf",
        &tarball.to_string_lossy(),
        "--xattrs-include=*.*",
        "--numeric-owner",
        "-C",
        &mnt.to_string_lossy(),
    ]))? {
        bail!("Couldn't unpack the base system. Run bunny install again.");
    }
    if !runner.dry() {
        tidy();
    }
    Ok(())
}

/// The settings and files the new system needs before its first start.
pub fn configure(
    choices: &Choices,
    account: &Account,
    uuids: &Uuids,
    cmdline: &str,
    home_key: &Path,
    runner: &mut dyn Runner,
) -> Result<()> {
    let mnt = &choices.mnt;
    say(
        runner,
        "Writing the new system's settings",
        &settings_words(choices.applied().compile),
    );
    // Both install answers (licences, ready-made or compiled) apply from
    // the very first package.
    append(
        runner,
        &mnt.join("etc/portage/make.conf"),
        &format!(
            "{}GRUB_PLATFORMS=\"efi-64\"\n",
            choices.applied().make_conf()
        ),
    )?;
    let limine = choices.loader == crate::boot::Loader::Limine;
    put(
        runner,
        &mnt.join("etc/portage/package.use/bunny-install"),
        &format!(
            "# Written by bunny install.\n\
             sys-kernel/installkernel dracut{}\n\
             app-admin/sudo -sendmail\n",
            if limine { "" } else { " grub" }
        ),
        None,
    )?;
    if limine {
        // Limine is only in Gentoo's testing branch; the host file says the
        // same for later switches.
        put(
            runner,
            &mnt.join("etc/portage/package.accept_keywords/bunny-install"),
            "# Written by bunny install.\nsys-boot/limine ~amd64\n",
            None,
        )?;
        // Only the x86-64 UEFI program is needed: the rest (BIOS, CDs, other
        // processors) would only make the build longer.
        put(
            runner,
            &mnt.join("etc/portage/package.use/bunny-limine"),
            &format!(
                "# Written by bunny install.\nsys-boot/limine {}\n",
                crate::install::starter::LIMINE_USE.join(" ")
            ),
            None,
        )?;
    }
    let mut dracut = String::from("# Written by bunny install.\nadd_dracutmodules+=\" btrfs ");
    if choices.encrypt {
        dracut.push_str("crypt ");
    }
    if choices.hibernate {
        dracut.push_str("resume ");
    }
    dracut.push_str("\"\n");
    put(
        runner,
        &mnt.join("etc/dracut.conf.d/bunny.conf"),
        &dracut,
        None,
    )?;
    // Where Gentoo keeps the console's keyboard layout and font, so the
    // startup image (and the disk password prompt) uses them.
    put(
        runner,
        &mnt.join(crate::console_font::DRACUT_CONF),
        crate::console_font::DRACUT_TEXT,
        None,
    )?;
    // Each start waits until udev is ready, so it hears about every device.
    if crate::udev_ready::needed(mnt) {
        append(
            runner,
            &mnt.join(crate::udev_ready::SETTINGS),
            crate::udev_ready::WAIT,
        )?;
    }
    put(runner, &mnt.join("etc/fstab"), &choices.fstab(uuids), None)?;
    if let Some(conf) = choices.dmcrypt_conf(uuids) {
        // Added to /etc/conf.d/dmcrypt inside, once cryptsetup has
        // installed it (writing it now would leave Portage's copy aside).
        put(
            runner,
            &mnt.join("root/bunny-dmcrypt.conf"),
            &conf,
            Some(0o600),
        )?;
        if runner.dry() {
            super::would(
                runner,
                "copy",
                &format!("the /home disk's key to /{HOME_KEY}"),
            );
        } else {
            let to = mnt.join(HOME_KEY);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent)?;
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))?;
            }
            std::fs::copy(home_key, &to).context("Couldn't copy the /home disk's key")?;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o400))?;
        }
    }
    // A plain folder, so it isn't made a nested subvolume on first boot
    // (those aren't part of undo).
    if !runner.dry() {
        std::fs::create_dir_all(mnt.join("srv"))?;
    }
    // Admin rights for the wheel group: the same file bunny's [security] writes.
    let security = crate::security::Security {
        privilege: crate::security::Privilege::Sudo,
        persist: true,
        admins: vec![account.username.clone()],
    };
    put(
        runner,
        &mnt.join("etc/sudoers.d/bunny"),
        &crate::security::render(&security),
        Some(0o440),
    )?;

    // The Wi-Fi networks joined on the USB (with iwctl or `bunny wifi`),
    // so the new system is online at its first start.
    if let Some(n) =
        copy_wifi_networks(Path::new("/var/lib/iwd"), &mnt.join("var/lib/iwd"), runner)?
    {
        say(
            runner,
            "Keeping your Wi-Fi",
            &format!(
                "Copied {n} Wi-Fi network{} you joined on the USB, so the new system\n\
                 connects at its first start.",
                if n == 1 { "" } else { "s" }
            ),
        );
    }
    let mut services = super::starter::services(account);
    services.extend(super::starter::host_services(super::starter::has_wifi(
        Path::new("/"),
    )));
    let mut boot_services = Vec::new();
    if uuids.home_luks.is_some() {
        boot_services.push("dmcrypt");
    }
    if choices.zram {
        put(runner, &mnt.join("etc/init.d/zram"), ZRAM, Some(0o755))?;
        boot_services.push("zram");
    }
    if choices.swap_mib > 0 {
        put(
            runner,
            &mnt.join("etc/init.d/swapfiles"),
            SWAPFILES,
            Some(0o755),
        )?;
        boot_services.push("swapfiles");
    }
    let boot_services = boot_services.join(" ");
    put(
        runner,
        &mnt.join("root/bunny-install.env"),
        &format!(
            "HOST={}\nUSERNAME={}\nTIMEZONE={}\nKEYMAP={}\nKERNEL={}\nCMDLINE=\"{cmdline}\"\nPACKAGES=\"{}\"\nBOOT_TOOLS=\"{}\"\nSERVICES=\"{}\"\nBOOT_SERVICES=\"{boot_services}\"\nLOADER={}\n",
            account.hostname,
            account.username,
            account.timezone,
            account.keymap,
            choices.applied().kernel,
            packages(choices).join(" "),
            super::starter::boot_tools(choices).join(" "),
            services.join(" "),
            match choices.loader {
                crate::boot::Loader::Grub => "grub",
                crate::boot::Loader::Limine => "limine",
            },
        ),
        Some(0o600),
    )?;
    put(
        runner,
        &mnt.join("root/bunny-inside.sh"),
        INSIDE,
        Some(0o700),
    )?;

    // bunny itself, so it's there on the first start.
    if runner.dry() {
        super::would(runner, "copy", "bunny to /usr/local/bin/bunny");
    } else {
        let exe = std::env::current_exe().context("Couldn't find bunny's own file to copy")?;
        let to = mnt.join("usr/local/bin/bunny");
        std::fs::create_dir_all(to.parent().unwrap_or(mnt))?;
        std::fs::copy(&exe, &to).context("Couldn't copy bunny into the new system")?;
        // The VM tests' marker goes along, so the new system keeps this
        // bunny (crate::bunny_copy::TEST_BUILD).
        if crate::bunny_copy::test_build(Path::new("/")) {
            std::fs::write(mnt.join(crate::bunny_copy::TEST_BUILD), "")
                .context("Couldn't mark the new system as a test build")?;
        }
    }
    Ok(())
}

/// The new system's own, empty `/run`.
///
/// It must not be this system's: a package installed in the new system
/// would take the services running here for its own. On December 30, 2026,
/// a new OpenSSH restarted "the" SSH server that way: the one this install
/// was watched over stopped, and nobody could log in any more. Only udev's
/// folder is shared: what looks up disks inside (cryptsetup, dracut,
/// grub-install) asks udev, which runs here.
fn own_run(mnt: &Path, udev: bool) -> Vec<Vec<String>> {
    let at = |p: &str| mnt.join(p).to_string_lossy().into_owned();
    let mut cmds = vec![
        s(&[
            "mount",
            "--types",
            "tmpfs",
            "--options",
            "mode=0755,nosuid,nodev",
            "tmpfs",
            &at("run"),
        ]),
        // /var/lock points at /run/lock.
        s(&["mkdir", "--parents", &at("run/lock")]),
    ];
    if udev {
        cmds.push(s(&["mkdir", &at("run/udev")]));
        cmds.push(s(&["mount", "--bind", "/run/udev", &at("run/udev")]));
        cmds.push(s(&["mount", "--make-slave", &at("run/udev")]));
    }
    cmds
}

/// Runs the rest inside the new system, then sets the password.
pub fn install_inside(
    choices: &Choices,
    account: &Account,
    password: &str,
    runner: &mut dyn Runner,
) -> Result<()> {
    let mnt = choices.mnt.to_string_lossy().into_owned();
    let at = |p: &str| choices.mnt.join(p).to_string_lossy().into_owned();
    let _ = runner.run(&s(&[
        "cp",
        "--dereference",
        "/etc/resolv.conf",
        &at("etc/"),
    ]))?;
    let mut mounts = vec![
        s(&["mount", "--types", "proc", "/proc", &at("proc")]),
        s(&["mount", "--rbind", "/sys", &at("sys")]),
        s(&["mount", "--make-rslave", &at("sys")]),
        s(&["mount", "--rbind", "/dev", &at("dev")]),
        s(&["mount", "--make-rslave", &at("dev")]),
    ];
    mounts.extend(own_run(
        &choices.mnt,
        runner.dry() || Path::new("/run/udev").is_dir(),
    ));
    for cmd in mounts {
        if !runner.run(&cmd)? {
            bail!(
                "Couldn't prepare the new system ({} failed).",
                cmd.join(" ")
            );
        }
    }
    let (title, body) = inside_words(choices.applied().compile, choices.loader);
    say(runner, &title, &body);
    if !runner.run(&s(&["chroot", &mnt, "/bin/bash", "/root/bunny-inside.sh"]))? {
        bail!(
            "Installing inside the new system failed (the message is above).\n  \
             The new system isn't finished, so it won't start yet. Fix the problem\n  \
             (often the network), then run bunny install again."
        );
    }
    if !runner.run_with_input(
        &s(&["chroot", &mnt, "chpasswd"]),
        &format!("{}:{password}\n", account.username),
        true,
    )? {
        bail!("Couldn't set the password for {}.", account.username);
    }
    if !runner.dry() {
        let _ = std::fs::remove_file(choices.mnt.join("root/bunny-install.env"));
        let _ = std::fs::remove_file(choices.mnt.join("root/bunny-inside.sh"));
        let _ = std::fs::remove_file(choices.mnt.join("root/bunny-dmcrypt.conf"));
    }
    Ok(())
}

/// "Writing the new system's settings", in the words that fit the install.
fn settings_words(compile: bool) -> String {
    let packages = if compile {
        "everything compiled on this computer"
    } else {
        "prebuilt packages from Gentoo, checked signatures"
    };
    format!(
        "Writes Portage's settings ({packages}), fstab (what to mount at\n\
         startup), the startup image's settings, admin rights for your account,\n\
         and copies bunny in."
    )
}

/// "Installing inside the new system": its title and what it does, for this
/// install's boot menu and whether it compiles.
fn inside_words(compile: bool, loader: crate::boot::Loader) -> (String, String) {
    let menu = match loader {
        crate::boot::Loader::Grub => "GRUB (named Bunny Linux)",
        crate::boot::Loader::Limine => "Limine (named Bunny Linux)",
    };
    if compile {
        (
            "Installing inside the new system (compiling: this takes hours)".to_string(),
            format!(
                "Inside the new system: compiles and installs the kernel, {menu},\n\
                 networking and the other base packages, tuned to this computer; sets\n\
                 the time zone and keyboard; adds your account and sets its password."
            ),
        )
    } else {
        (
            "Installing inside the new system (prebuilt packages; this takes a while)".to_string(),
            format!(
                "Inside the new system: installs the kernel, {menu},\n\
                 networking and the other base packages, prebuilt from Gentoo; sets\n\
                 the time zone and keyboard; adds your account and sets its password."
            ),
        )
    }
}

/// Writes Limine's menu and the kernel-install hook into the new system
/// (`--loader limine`): the root options are the install's own, as GRUB's
/// `GRUB_CMDLINE_LINUX` would have them.
pub fn limine_menu(
    choices: &Choices,
    root_fs: &str,
    cmdline: &str,
    runner: &mut dyn Runner,
) -> Result<()> {
    use crate::boot::limine;
    say(
        runner,
        "Writing Limine's boot menu",
        "Lists the kernel in /boot as \"Bunny Linux\", and adds a hook so every\n\
         kernel install rewrites the menu.",
    );
    let root_options = format!("root=UUID={root_fs} ro {cmdline}");
    if runner.dry() {
        super::would(
            runner,
            "write",
            &choices.mnt.join(limine::CONF).display().to_string(),
        );
        super::would(
            runner,
            "write",
            &choices.mnt.join(limine::HOOK).display().to_string(),
        );
        return Ok(());
    }
    limine::write_hook(&choices.mnt)?;
    limine::write(
        &choices.mnt,
        &limine::Inputs {
            root_options: Some(root_options.trim()),
            kernel_options: &[],
            other_starts: None,
            hashes: None,
            going_back: None,
        },
    )
    .map(|_| ())
    .context("Couldn't write Limine's boot menu, so the new system wouldn't start")
}

/// Tidies the new system's boot menu (Gentoo's theme, "Bunny Linux
/// GNU/Linux", the "(EFI BootNext)" entries) and rebuilds it. Done here, not
/// only in the first switch, so it happens whatever your config says. The
/// old files are kept in `/var/lib/bunny/backups/as-installed/`. Problems are
/// explained and never stop the install.
pub fn tidy_boot_menu(choices: &Choices, runner: &mut dyn Runner) -> Result<()> {
    use crate::boot::tidy;
    say(
        runner,
        "Tidying the boot menu",
        "Turns off Gentoo's menu theme, names the main entry \"Bunny Linux\" (not\n\
         \"Bunny Linux GNU/Linux\") with \"Advanced options\" under it, and removes\n\
         the \"(EFI BootNext)\" entries. \"UEFI Firmware Settings\" stays. Portage is\n\
         told to keep it that way when GRUB is reinstalled.",
    );
    let mnt = &choices.mnt;
    if runner.dry() {
        for file in [
            tidy::DEFAULT_GRUB,
            tidy::OWN_SCRIPT,
            tidy::LINUX_SCRIPT,
            tidy::BOOTNEXT_SCRIPT,
            tidy::PACKAGE_ENV_FILE,
            tidy::ENV_CONF,
            tidy::BASHRC,
        ] {
            super::would(runner, "change", &mnt.join(file).display().to_string());
        }
    } else {
        let todo = tidy::needed(mnt);
        if todo.is_empty() {
            return Ok(());
        }
        let backup = mnt.join("var/lib/bunny/backups/as-installed");
        if let Err(e) = tidy::apply(mnt, &todo, &backup) {
            println!(
                "{}",
                crate::progress::say(&format!(
                    "  ⚠ Couldn't tidy the boot menu ({e:#}). It still works as it is."
                ))
            );
            return Ok(());
        }
    }
    if !runner.run(&s(&[
        "chroot",
        &mnt.to_string_lossy(),
        "grub-mkconfig",
        "-o",
        "/boot/grub/grub.cfg",
    ]))? {
        println!(
            "{}",
            crate::progress::say(
                "  ⚠ Couldn't rebuild the boot menu (the message is above). After restarting, \
             run:\n    sudo grub-mkconfig -o /boot/grub/grub.cfg"
            )
        );
    }
    Ok(())
}

/// The swapfile's offset, for resuming from hibernation.
pub fn resume_offset(choices: &Choices, runner: &mut dyn Runner) -> Result<Option<String>> {
    if !choices.hibernate || choices.swap_mib == 0 {
        return Ok(None);
    }
    let swapfile = choices.mnt.join("swap/swapfile");
    let out = runner.output(&s(&[
        "btrfs",
        "inspect-internal",
        "map-swapfile",
        "-r",
        &swapfile.to_string_lossy(),
    ]))?;
    match out
        .map(|o| o.trim().to_string())
        .filter(|o| o.parse::<u64>().is_ok())
    {
        Some(offset) => Ok(Some(offset)),
        None if runner.dry() => Ok(Some("<offset>".into())),
        None => bail!("Couldn't find where the swapfile starts, which hibernation needs."),
    }
}

/// The processes whose root folder is `mnt` or inside it: what's still
/// running in the new system (a compiler emerge started, gpg's helper from
/// checking a download). `proc` is `/proc`.
pub fn running_inside(proc: &Path, mnt: &Path) -> Vec<u32> {
    // Never the whole computer: every process's root is inside "/".
    if !mnt.is_absolute() || mnt.parent().is_none() {
        return Vec::new();
    }
    let mut pids: Vec<u32> = std::fs::read_dir(proc)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let root = std::fs::read_link(entry.path().join("root")).ok()?;
            root.starts_with(mnt).then_some(pid)
        })
        .collect();
    pids.sort_unstable();
    pids
}

/// Stops what's still running inside the new system, so it can be unmounted
/// and the disk locked: asks nicely (TERM), waits up to five seconds, then
/// stops what's left (KILL). Only programs started inside `/mnt/bunny`,
/// which only the install uses.
fn stop_what_runs_inside(choices: &Choices, runner: &mut dyn Runner) {
    if runner.dry() {
        return;
    }
    let proc = Path::new("/proc");
    for (signal, tries) in [("-TERM", 25), ("-KILL", 10)] {
        let pids = running_inside(proc, &choices.mnt);
        if pids.is_empty() {
            return;
        }
        let mut cmd = s(&["kill", signal]);
        cmd.extend(pids.iter().map(u32::to_string));
        let _ = runner.run_quiet(&cmd, &mut |_| {});
        for _ in 0..tries {
            if running_inside(proc, &choices.mnt).is_empty() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
}

/// Unmounts everything and locks the disks again, after the install
/// finished, failed or was stopped with Ctrl+C, so `bunny install` can
/// simply be run again. Best effort: [`left_behind`] says what couldn't be
/// undone, and a restart clears that too.
pub fn finish(choices: &Choices, runner: &mut dyn Runner) -> Result<()> {
    let mnt = choices.mnt.to_string_lossy().into_owned();
    if choices.mounted.is_some() {
        // Your own partitions stay mounted; only what bunny mounted goes.
        say(
            runner,
            "Unmounting what bunny mounted (your partitions stay mounted)",
            "Unmounts /proc, /sys, /dev and /run from the new system.",
        );
        for dir in ["run", "dev", "sys", "proc"] {
            let _ = runner.run_quiet(
                &s(&[
                    "umount",
                    "--recursive",
                    "--lazy",
                    &choices.mnt.join(dir).to_string_lossy(),
                ]),
                &mut |_| {},
            );
        }
        return Ok(());
    }
    say(
        runner,
        "Unmounting",
        if choices.encrypt {
            "Stops anything still running in the new system, unmounts it and locks the \
             encrypted disk again."
        } else {
            "Stops anything still running in the new system and unmounts it."
        },
    );
    stop_what_runs_inside(choices, runner);
    // A plain unmount first: it only succeeds once nothing uses the new
    // system, which is what locking the disk needs. Lazy as the fallback.
    let unmounted = runner
        .run_quiet(&s(&["umount", "--recursive", &mnt]), &mut |_| {})
        .is_ok_and(|(ok, _)| ok);
    if !unmounted {
        let _ = runner.run_quiet(&s(&["umount", "--recursive", "--lazy", &mnt]), &mut |_| {});
    }
    if choices.encrypt {
        let mut mappers = vec![super::layout::ROOT_MAPPER];
        if choices.home_disk.is_some() {
            mappers.insert(0, super::layout::HOME_MAPPER);
        }
        for mapper in mappers {
            // A disk that was just unmounted can stay busy for a moment.
            for attempt in 0..5 {
                let closed = runner
                    .run_quiet(&s(&["cryptsetup", "close", mapper]), &mut |_| {})
                    .is_ok_and(|(ok, _)| ok);
                if closed || runner.dry() || !Path::new("/dev/mapper").join(mapper).exists() {
                    break;
                }
                if attempt < 4 {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
            }
        }
    }
    Ok(())
}

/// What [`finish`] couldn't undo, as the commands that would: `None` when
/// the new system is unmounted and the disk locked. `mounts` is
/// `/proc/mounts`, `mapper` is `/dev/mapper`.
pub fn left_behind(choices: &Choices, mounts: &str, mapper: &Path) -> Option<String> {
    if choices.mounted.is_some() {
        return None;
    }
    let mnt = choices.mnt.to_string_lossy();
    let mut commands = Vec::new();
    let still_mounted = mounts.lines().any(|line| {
        line.split_whitespace()
            .nth(1)
            .is_some_and(|at| Path::new(at).starts_with(&*choices.mnt))
    });
    if still_mounted {
        commands.push(format!("umount --recursive {mnt}"));
    }
    if choices.encrypt {
        for name in [super::layout::HOME_MAPPER, super::layout::ROOT_MAPPER] {
            if mapper.join(name).exists() {
                commands.push(format!("cryptsetup close {name}"));
            }
        }
    }
    if commands.is_empty() {
        return None;
    }
    Some(format!(
        "Something is still using the new system, so bunny couldn't put all of it away. \
         Restarting the computer clears it. Or, in a minute, run:\n    {}",
        commands.join("\n    ")
    ))
}

/// Where the /home disk's key is made, outside the new system until it's
/// copied in (only readable by root).
pub fn home_key_path() -> PathBuf {
    PathBuf::from("/run/bunny-install-home.key")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in /proc: each process has a `root` link, as the real one.
    #[test]
    fn finds_what_still_runs_inside_the_new_system() {
        let proc = tempfile::tempdir().unwrap();
        let process = |pid: &str, root: &str| {
            std::fs::create_dir_all(proc.path().join(pid)).unwrap();
            std::os::unix::fs::symlink(root, proc.path().join(pid).join("root")).unwrap();
        };
        process("1", "/");
        process("812", "/mnt/bunny");
        process("77", "/mnt/bunny");
        process("900", "/mnt/bunny-other"); // a different folder
        process("901", "/mnt/bunny/var/tmp/portage/x/image"); // a chroot inside it
        std::fs::create_dir_all(proc.path().join("self")).unwrap();
        std::fs::create_dir_all(proc.path().join("950")).unwrap(); // gone: no root link
        assert_eq!(
            running_inside(proc.path(), Path::new("/mnt/bunny")),
            [77, 812, 901]
        );
        assert!(running_inside(Path::new("/nonexistent"), Path::new("/mnt/bunny")).is_empty());
        // Never everything on the computer, whatever the folder is set to.
        assert!(running_inside(proc.path(), Path::new("/")).is_empty());
        assert!(running_inside(proc.path(), Path::new("")).is_empty());
        assert!(running_inside(proc.path(), Path::new("mnt/bunny")).is_empty());
    }

    #[test]
    fn says_what_couldnt_be_put_away() {
        let mapper = tempfile::tempdir().unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            encrypt: true,
            mnt: "/mnt/bunny".into(),
            ..Default::default()
        };
        let clean = "/dev/vda2 / btrfs rw 0 0\n/dev/sdb1 /mnt/bunny-usb vfat rw 0 0\n";
        assert_eq!(left_behind(&choices, clean, mapper.path()), None);
        // Still mounted, and the disk still unlocked.
        let busy = format!("{clean}/dev/mapper/bunny-root /mnt/bunny btrfs rw 0 0\n/dev/vda1 /mnt/bunny/boot vfat rw 0 0\n");
        std::fs::write(mapper.path().join("bunny-root"), "").unwrap();
        let left = left_behind(&choices, &busy, mapper.path()).unwrap();
        assert!(
            left.contains("Restarting the computer clears it."),
            "{left}"
        );
        assert!(
            left.ends_with("    umount --recursive /mnt/bunny\n    cryptsetup close bunny-root"),
            "{left}"
        );
        // Unmounted, only the lock is left.
        let left = left_behind(&choices, clean, mapper.path()).unwrap();
        assert!(!left.contains("umount"), "{left}");
        // Your own partitions: bunny leaves them as they were.
        let own = Choices {
            mounted: Some(Default::default()),
            ..choices
        };
        assert_eq!(left_behind(&own, &busy, mapper.path()), None);
    }

    #[test]
    fn wifi_networks_go_into_the_new_system_root_only() {
        use std::os::unix::fs::PermissionsExt;
        struct Real;
        impl Runner for Real {
            fn run(&mut self, _: &[String]) -> Result<bool> {
                Ok(true)
            }
        }
        let live = tempfile::tempdir().unwrap();
        let new = tempfile::tempdir().unwrap();
        std::fs::write(live.path().join("Home.psk"), "[Security]\nPassphrase=x\n").unwrap();
        std::fs::write(live.path().join("Cafe.open"), "").unwrap();
        std::fs::write(live.path().join("notes.txt"), "not a network").unwrap();
        let to = new.path().join("var/lib/iwd");
        assert_eq!(
            copy_wifi_networks(live.path(), &to, &Real).unwrap(),
            Some(2)
        );
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&to), 0o700);
        assert_eq!(mode(&to.join("Home.psk")), 0o600);
        assert!(to.join("Cafe.open").exists());
        assert!(!to.join("notes.txt").exists());
        // No networks (or no iwd folder): nothing to say.
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(
            copy_wifi_networks(&empty.path().join("none"), &to, &Real).unwrap(),
            None
        );
    }

    #[test]
    fn finds_the_newest_stage3() {
        let listing = "# Latest as of Sun, 15 Nov 2026 16:40:03 +0000\n\
                       # ts=1795279203\n\
                       -----BEGIN PGP SIGNED MESSAGE-----\n\
                       20261115T164003Z/stage3-amd64-openrc-20261115T164003Z.tar.xz 285913212\n";
        assert_eq!(
            latest_stage3(listing).as_deref(),
            Some("20261115T164003Z/stage3-amd64-openrc-20261115T164003Z.tar.xz")
        );
        assert_eq!(latest_stage3("# nothing\n"), None);
    }

    #[test]
    fn reads_the_sha512_line() {
        let hash = "a".repeat(128);
        let digests = format!(
            "# BLAKE2B HASH\n{b} stage3.tar.xz\n# SHA512 HASH\n{hash}  stage3.tar.xz\n# SHA512 HASH\n{hash}  stage3.tar.xz.CONTENTS.gz\n",
            b = "b".repeat(128)
        );
        assert_eq!(sha512_for(&digests, "stage3.tar.xz"), Some(hash.clone()));
        assert_eq!(
            sha512_for(&digests, "stage3.tar.xz.CONTENTS.gz"),
            Some(hash)
        );
        assert_eq!(sha512_for(&digests, "other.tar.xz"), None);
    }

    /// Pretends to be the mirror, sha512sum and gpgv: downloads write a
    /// small file, gpgv answers `status`, and every command is recorded.
    struct Mirror {
        status: &'static str,
        ran: Vec<String>,
        hash: String,
    }
    const STAGE: &str = "20261213T170000Z/stage3-amd64-openrc-20261213T170000Z.tar.xz";
    impl Mirror {
        fn new(status: &'static str) -> Self {
            Mirror {
                status,
                ran: Vec::new(),
                hash: "c".repeat(128),
            }
        }
    }
    impl Runner for Mirror {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            self.ran.push(cmd.join(" "));
            if cmd[0] == "wget" {
                let to = &cmd[cmd.iter().position(|c| c == "-O").unwrap() + 1];
                let text = if to.ends_with(".DIGESTS") {
                    format!(
                        "-----BEGIN PGP SIGNED MESSAGE-----\nHash: SHA512\n\n# SHA512 HASH\n{}  {}\n",
                        self.hash,
                        STAGE.rsplit('/').next().unwrap()
                    )
                } else {
                    "data".to_string()
                };
                std::fs::write(to, text).unwrap();
            }
            Ok(true)
        }
        fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
            self.ran.push(cmd.join(" "));
            Ok(match cmd[0].as_str() {
                "wget" => Some(format!("# latest\n{STAGE} 285913212\n")),
                "sha512sum" => Some(format!("{}  {}\n", "c".repeat(128), cmd[1])),
                _ => None,
            })
        }
        fn run_quiet(&mut self, cmd: &[String], _: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
            self.ran.push(cmd.join(" "));
            if cmd[0] == "gpgv" {
                // gpgv gets the key in its binary form, beside the download.
                let keyring = &cmd[cmd.iter().position(|c| c == "--keyring").unwrap() + 1];
                assert_eq!(std::fs::read(keyring).unwrap(), b"key");
            }
            Ok((self.status.contains("GOODSIG"), self.status.to_string()))
        }
    }

    const GOOD: &str = "[GNUPG:] GOODSIG 2C44695DB9F6043D Gentoo\n\
        [GNUPG:] VALIDSIG 534E 2026-12-13 1797120000 0 4 0 1 10 00 13EBBDBEDE7A12775DFDB1BABB572E0E2D182910\n";

    /// A new system's folder and a file with Gentoo's (pretend) key.
    fn mirror_setup() -> (tempfile::TempDir, Choices, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let mnt = dir.path().join("mnt");
        std::fs::create_dir(&mnt).unwrap();
        let key = dir.path().join("gentoo-release.asc");
        // "key", armored.
        std::fs::write(
            &key,
            "-----BEGIN PGP PUBLIC KEY BLOCK-----\n\na2V5\n=abcd\n-----END PGP PUBLIC KEY BLOCK-----\n",
        )
        .unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt,
            ..Default::default()
        };
        (dir, choices, key)
    }

    #[test]
    fn a_stage3_signed_by_gentoo_is_unpacked() {
        let (_dir, choices, key) = mirror_setup();
        let mut mirror = Mirror::new(GOOD);
        unpack_stage3_with_key(&choices, &key, &mut mirror).unwrap();
        let ran = mirror.ran.join("\n");
        let base = choices.mnt.join(STAGE.rsplit('/').next().unwrap());
        let base = base.display();
        // The signature is downloaded with it, from the same place.
        assert!(ran.contains(&format!("{MIRROR}/{STAGE}.asc")), "{ran}");
        assert!(ran.contains("gpgv --status-fd 1 --keyring "), "{ran}");
        assert!(ran.contains(&format!("{base}.asc {base}\n")), "{ran}");
        // Checked before it's unpacked.
        let gpgv = ran.find("gpgv").unwrap();
        assert!(gpgv < ran.find("sha512sum").unwrap());
        assert!(gpgv < ran.find("tar xpf").unwrap());
        // Nothing is left beside the new system.
        let left: Vec<_> = std::fs::read_dir(&choices.mnt).unwrap().collect();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn a_stage3_without_gentoos_signature_is_never_unpacked() {
        for status in [
            "[GNUPG:] BADSIG 2C44695DB9F6043D Gentoo\n",
            "[GNUPG:] ERRSIG 1111222233334444 1 10 00 1797120000 9 -\n",
            "[GNUPG:] NODATA 1\n",
            "",
        ] {
            let (_dir, choices, key) = mirror_setup();
            let mut mirror = Mirror::new(status);
            let err = unpack_stage3_with_key(&choices, &key, &mut mirror)
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("didn't pass\n  Gentoo's signature check"),
                "{err}"
            );
            assert!(err.contains("Run bunny install again"), "{err}");
            assert!(
                !mirror.ran.iter().any(|c| c.starts_with("tar ")),
                "{status}"
            );
            // The bad download is removed, not left on the new disk.
            let left: Vec<_> = std::fs::read_dir(&choices.mnt).unwrap().collect();
            assert!(left.is_empty(), "{left:?}");
        }
    }

    #[test]
    fn no_key_means_no_install() {
        let (_dir, choices, key) = mirror_setup();
        std::fs::write(&key, "not a key\n").unwrap();
        let mut mirror = Mirror::new(GOOD);
        let err = unpack_stage3_with_key(&choices, &key, &mut mirror)
            .unwrap_err()
            .to_string();
        assert!(err.contains("Gentoo's release key"), "{err}");
        assert!(
            err.contains("sec-keys/openpgp-keys-gentoo-release"),
            "{err}"
        );
        assert!(!mirror
            .ran
            .iter()
            .any(|c| c.starts_with("gpgv") || c.starts_with("tar ")));
    }

    #[test]
    fn a_good_signature_still_needs_the_right_checksum() {
        let (_dir, choices, key) = mirror_setup();
        let mut mirror = Mirror::new(GOOD);
        mirror.hash = "d".repeat(128);
        let err = unpack_stage3_with_key(&choices, &key, &mut mirror)
            .unwrap_err()
            .to_string();
        assert!(err.contains("checksum doesn't match"), "{err}");
        assert!(!mirror.ran.iter().any(|c| c.starts_with("tar ")));
    }

    #[test]
    fn writes_the_settings_into_the_new_system() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("etc/portage")).unwrap();
        std::fs::write(
            dir.path().join("etc/portage/make.conf"),
            "COMMON_FLAGS=\"-O2\"\n",
        )
        .unwrap();
        for d in ["etc/init.d", "etc/conf.d"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        std::fs::write(
            dir.path().join("etc/init.d/udev"),
            "command_background=yes\n",
        )
        .unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt: dir.path().to_path_buf(),
            swap_mib: 2048,
            ..Default::default()
        };
        let account = Account {
            username: "you".into(),
            hostname: "laptop".into(),
            ssh: true,
            timezone: "America/Toronto".into(),
            keymap: "us".into(),
        };
        let uuids = Uuids {
            efi: "ABCD-1234".into(),
            root_fs: "fs".into(),
            root_luks: Some("luks".into()),
            ..Default::default()
        };
        struct Quiet;
        impl Runner for Quiet {
            fn run(&mut self, _: &[String]) -> Result<bool> {
                Ok(true)
            }
        }
        configure(
            &choices,
            &account,
            &uuids,
            "rd.luks.uuid=luks",
            Path::new("/nope"),
            &mut Quiet,
        )
        .unwrap();
        let read = |p: &str| std::fs::read_to_string(dir.path().join(p)).unwrap();
        let make = read("etc/portage/make.conf");
        assert!(make.starts_with("COMMON_FLAGS"), "{make}");
        assert!(make.contains("FEATURES=\"getbinpkg binpkg-request-signature\""));
        assert!(read("etc/dracut.conf.d/bunny.conf").contains("btrfs crypt"));
        assert!(read(crate::console_font::DRACUT_CONF).contains("i18n_vars="));
        assert!(read(crate::udev_ready::SETTINGS).contains("udevadm control --ping"));
        assert!(read("etc/fstab").contains("UUID=ABCD-1234  /boot  vfat"));
        assert!(read("etc/sudoers.d/bunny").contains("%wheel ALL=(ALL:ALL) ALL"));
        let env = read("root/bunny-install.env");
        assert!(env.contains("HOST=laptop\nUSERNAME=you\n"), "{env}");
        assert!(
            env.contains("TIMEZONE=America/Toronto\nKEYMAP=us\n"),
            "{env}"
        );
        assert!(env.contains("CMDLINE=\"rd.luks.uuid=luks\""), "{env}");
        assert!(env.contains("sys-fs/cryptsetup"), "{env}");
        // dracut's tools are installed before the kernel (the G16 compile
        // put the kernel first and dracut stopped).
        assert!(
            env.contains("BOOT_TOOLS=\"sys-fs/btrfs-progs sys-fs/cryptsetup\"\n"),
            "{env}"
        );
        // Bunny Linux's own packages come with the first switch, once its
        // repository is set up: the install script's emerge can't see them.
        assert!(!env.contains("bunny-release"), "{env}");
        // iwd joins when the computer running the test has Wi-Fi (the real
        // install looks at the live USB's own hardware).
        let services = if super::super::starter::has_wifi(Path::new("/")) {
            "SERVICES=\"dhcpcd sysklogd sshd iwd\""
        } else {
            "SERVICES=\"dhcpcd sysklogd sshd\""
        };
        assert!(env.contains(services), "{env}");
        assert!(env.contains("BOOT_SERVICES=\"zram swapfiles\""), "{env}");
        assert!(read("etc/init.d/zram").contains("swapon --priority 100"));
        assert!(read("etc/init.d/swapfiles").contains("need localmount"));
        let inside = read("root/bunny-inside.sh");
        assert!(inside.contains("grub-install"));
        // The time zone is set with the link current Gentoo reads.
        assert!(inside.contains("ln -sf \"../usr/share/zoneinfo/$TIMEZONE\" /etc/localtime"));
        assert!(inside.contains("eselect news read --quiet all"));
        assert!(dir.path().join("srv").is_dir());
        assert!(dir.path().join("usr/local/bin/bunny").is_file());
        // No passwords are ever written to the new system's files.
        assert!(!env.to_lowercase().contains("password"));
    }

    /// The console font that can draw ✓ ✗ ⚠ is set up and started at boot.
    #[test]
    fn the_new_system_never_sees_this_systems_services() {
        let lines = |udev| -> Vec<String> {
            own_run(Path::new("/mnt/bunny"), udev)
                .iter()
                .map(|c| c.join(" "))
                .collect()
        };
        let all = lines(true);
        assert!(
            all[0].starts_with("mount --types tmpfs") && all[0].ends_with(" /mnt/bunny/run"),
            "{all:?}"
        );
        // /run itself is never shared, only udev's folder in it.
        assert!(!all.iter().any(|l| l.contains(" /run ")), "{all:?}");
        assert!(all.contains(&"mount --bind /run/udev /mnt/bunny/run/udev".to_string()));
        // Without udev here, there's nothing to share.
        assert!(!lines(false).iter().any(|l| l.contains("udev")));
    }

    #[test]
    fn inside_script_turns_off_per_user_services_at_login() {
        // Every console login said "user.<name> failed to start": OpenRC's
        // per-user services need elogind's XDG_RUNTIME_DIR.
        assert!(INSIDE.contains("rc_autostart_user=\"NO\""));
    }

    #[test]
    fn inside_script_sets_a_console_font_with_bunnys_marks() {
        assert!(INSIDE.contains("/usr/share/consolefonts/eurlatgr.psfu.gz"));
        // bunny makes it, with a real ⚠ (psf.rs).
        assert!(INSIDE.contains("/usr/local/bin/bunny make-console-font \"$font_src\" \"$font\""));
        assert!(INSIDE.contains("/etc/conf.d/consolefont"));
        assert!(INSIDE.contains("rc-update add consolefont boot"));
        // It only needs kbd, which the stage3 already has.
        let font = INSIDE.find("consolefont boot").unwrap();
        let packages = INSIDE.find("emerge -q --noreplace $PACKAGES").unwrap();
        assert!(font < packages);
    }

    /// dracut's tools come before everything else, so the kernel (which
    /// builds its startup image when it's installed) finds them.
    #[test]
    fn inside_script_installs_the_startup_image_tools_first() {
        let tools = INSIDE.find("emerge -q --noreplace $BOOT_TOOLS").unwrap();
        let packages = INSIDE.find("emerge -q --noreplace $PACKAGES").unwrap();
        assert!(tools < packages);
    }

    /// The stage3's own packages are brought in line with the profile
    /// during the install, so the first `bunny switch` rebuilds nothing.
    #[test]
    fn inside_script_rebuilds_the_stage3_packages_whose_flags_differ() {
        let packages = INSIDE.find("emerge -q --noreplace $PACKAGES").unwrap();
        let world = INSIDE
            .find("emerge -q --update --deep --newuse @world")
            .expect("a world update with bunny switch's options");
        let kernel = INSIDE.find("--config \"$KERNEL\"").unwrap();
        assert!(packages < world && world < kernel);
    }

    #[test]
    fn the_boot_menu_is_tidied_and_rebuilt() {
        let mnt = crate::boot::tidy::tests::gentoo_root();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt: mnt.path().to_path_buf(),
            ..Default::default()
        };
        #[derive(Default)]
        struct Recorded(Vec<String>);
        impl Runner for Recorded {
            fn run(&mut self, cmd: &[String]) -> Result<bool> {
                self.0.push(cmd.join(" "));
                Ok(true)
            }
        }
        let mut runner = Recorded::default();
        tidy_boot_menu(&choices, &mut runner).unwrap();
        assert!(crate::boot::tidy::needed(mnt.path()).is_empty());
        assert_eq!(
            runner.0,
            vec![format!(
                "chroot {} grub-mkconfig -o /boot/grub/grub.cfg",
                mnt.path().display()
            )]
        );
        assert!(mnt
            .path()
            .join("var/lib/bunny/backups/as-installed/etc/default/grub")
            .is_file());
        // Already tidy: nothing runs.
        let mut again = Recorded::default();
        tidy_boot_menu(&choices, &mut again).unwrap();
        assert!(again.0.is_empty());
    }

    #[test]
    fn limine_gets_its_package_keyword_and_flags_and_the_script_branch() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("etc/portage")).unwrap();
        std::fs::write(
            dir.path().join("etc/portage/make.conf"),
            "COMMON_FLAGS=\"-O2\"\n",
        )
        .unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt: dir.path().to_path_buf(),
            encrypt: false,
            loader: crate::boot::Loader::Limine,
            ..Default::default()
        };
        let account = Account {
            username: "you".into(),
            hostname: "laptop".into(),
            ssh: false,
            timezone: "UTC".into(),
            keymap: "us".into(),
        };
        let uuids = Uuids {
            efi: "ABCD-1234".into(),
            root_fs: "fs".into(),
            ..Default::default()
        };
        struct Quiet;
        impl Runner for Quiet {
            fn run(&mut self, _: &[String]) -> Result<bool> {
                Ok(true)
            }
        }
        configure(
            &choices,
            &account,
            &uuids,
            "rootflags=subvol=@",
            Path::new("/nope"),
            &mut Quiet,
        )
        .unwrap();
        let read = |p: &str| std::fs::read_to_string(dir.path().join(p)).unwrap();
        let env = read("root/bunny-install.env");
        assert!(env.contains("LOADER=limine\n"), "{env}");
        assert!(
            env.contains("sys-boot/limine") && !env.contains("sys-boot/grub"),
            "{env}"
        );
        let flags = read("etc/portage/package.use/bunny-install");
        assert!(
            flags.contains("sys-kernel/installkernel dracut\n"),
            "{flags}"
        );
        assert!(read("etc/portage/package.accept_keywords/bunny-install")
            .contains("sys-boot/limine ~amd64"));
        // The script installs Limine's EFI program both ways and names it.
        assert!(INSIDE.contains("cp /usr/share/limine/BOOTX64.EFI /boot/EFI/BOOT/BOOTX64.EFI"));
        assert!(INSIDE.contains("--label \"Bunny Linux\" --loader '\\EFI\\limine\\BOOTX64.EFI'"));

        // After the script: the menu, with the install's root options.
        std::fs::create_dir_all(dir.path().join("boot")).unwrap();
        std::fs::write(dir.path().join("boot/vmlinuz-6.18.10"), "k").unwrap();
        std::fs::write(dir.path().join("boot/initramfs-6.18.10.img"), "i").unwrap();
        limine_menu(&choices, "fs", "rootflags=subvol=@", &mut Quiet).unwrap();
        let menu = read(crate::boot::limine::CONF);
        assert!(
            menu.contains("cmdline: root=UUID=fs ro rootflags=subvol=@\n"),
            "{menu}"
        );
        assert!(dir.path().join(crate::boot::limine::HOOK).is_file());
    }

    #[test]
    fn the_step_words_follow_the_install() {
        let (title, body) = inside_words(true, crate::boot::Loader::Limine);
        assert!(
            title.contains("compiling") && !title.contains("prebuilt"),
            "{title}"
        );
        assert!(body.contains("Limine") && !body.contains("GRUB"), "{body}");
        assert!(body.contains("compiles"), "{body}");
        let (title, body) = inside_words(false, crate::boot::Loader::Grub);
        assert!(title.contains("prebuilt"), "{title}");
        assert!(body.contains("GRUB (named Bunny Linux)") && body.contains("prebuilt from Gentoo"));
        assert!(settings_words(true).contains("everything compiled on this computer"));
        assert!(settings_words(false).contains("prebuilt packages from Gentoo"));
        assert!(
            !settings_words(true).contains("sudo"),
            "the admin tool is the config's"
        );
    }
}
