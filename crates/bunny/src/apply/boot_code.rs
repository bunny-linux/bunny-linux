//! GRUB's boot code on the EFI partition, refreshed when a switch or update
//! installs `sys-boot/grub`.
//!
//! emerge only puts GRUB's files under `/usr`. What the computer actually
//! starts (`grubx64.efi` on the EFI partition, and the modules it loads from
//! `/boot/grub/x86_64-efi`) is only written by `grub-install`, so after an
//! update GRUB says "Re-run grub-install to update installed boot code!".
//! Old boot code next to a new GRUB can leave the computer unable to start.
//!
//! bunny runs grub-install with the options `bunny install` uses
//! (`install/inside.sh`), once for each copy:
//!
//! ```text
//! grub-install --target=x86_64-efi --efi-directory=/boot --bootloader-id="Bunny Linux"
//! grub-install --target=x86_64-efi --efi-directory=/boot --removable
//! ```
//!
//! The second is the fallback copy at `EFI/BOOT/BOOTX64.EFI`, for computers
//! that forget their boot entries. Only copies that are there are
//! refreshed, so a system set up another way (only the fallback copy, or
//! GRUB named after `GRUB_DISTRIBUTOR`) stays set up the way it was. The
//! EFI partition is found from what's mounted, never guessed; a fallback
//! copy that isn't GRUB (shim, systemd-boot) is left alone.
//!
//! Before grub-install runs, the boot code is copied to the switch's backup
//! folder. If grub-install fails (it can stop halfway, leaving a half-written
//! file on the EFI partition), the copies go back, so the computer starts
//! with the GRUB it had before.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::package_use::copy_tree;
use super::{cmd, Outcome, Runner};

/// The package whose update this is about.
pub const GRUB: &str = "sys-boot/grub";
/// The name `bunny install` gives GRUB on the EFI partition.
const BUNNY_ID: &str = "Bunny Linux";
/// The fallback copy, relative to the EFI partition.
const FALLBACK: &str = "EFI/BOOT/BOOTX64.EFI";
/// GRUB's modules, written by grub-install next to grub.cfg.
const MODULES: &str = "boot/grub/x86_64-efi";
/// Where an EFI partition is mounted, most specific first.
const EFI_PLACES: [&str; 3] = ["/boot/efi", "/efi", "/boot"];
/// Inside the backup folder.
const BACKUP: &str = "grub-boot-code";

/// One copy of GRUB's boot code on the EFI partition.
#[derive(Debug, Clone, PartialEq)]
enum Copy {
    /// `EFI/<id>/grubx64.efi`, with its own boot entry.
    Named(String),
    /// `EFI/BOOT/BOOTX64.EFI`.
    Fallback,
}

impl Copy {
    /// The file, relative to the EFI partition.
    fn file(&self) -> String {
        match self {
            Copy::Named(id) => format!("EFI/{id}/grubx64.efi"),
            Copy::Fallback => FALLBACK.to_string(),
        }
    }

    /// grub-install's option for this copy, as one argument.
    fn option(&self) -> String {
        match self {
            Copy::Named(id) => format!("--bootloader-id={id}"),
            Copy::Fallback => "--removable".to_string(),
        }
    }

    /// The same option, ready to paste into a shell.
    fn shell_option(&self) -> String {
        match self {
            Copy::Named(id) if id.contains(' ') => format!("--bootloader-id=\"{id}\""),
            _ => self.option(),
        }
    }
}

/// What bunny found out about GRUB's boot code.
#[derive(Debug, PartialEq)]
enum Found {
    /// No sign of GRUB booting this computer: leave everything alone.
    NotGrub,
    /// The EFI partition isn't mounted; where `/etc/fstab` puts it, if it
    /// says.
    NotMounted(Option<String>),
    /// The EFI partition is mounted here, but no GRUB boot code is on it.
    NoCopies(String),
    /// GRUB's boot code: the EFI partition's mount point, and its copies.
    Code { efi: String, copies: Vec<Copy> },
}

/// Whether this run's emerge installed GRUB (a new version, or the same one
/// again), from the packages it finished installing.
pub(super) fn grub_installed(outcome: &Outcome) -> bool {
    outcome.installed.iter().any(|name| name == GRUB)
}

/// Whether GRUB's boot code was found on a mounted EFI partition (so an
/// update of GRUB refreshes it), for the list shown before installing.
pub(super) fn has_boot_code(root: &Path) -> bool {
    matches!(
        find(root, &crate::kernels::mountinfo(root)),
        Found::Code { .. }
    )
}

/// After emerge installed GRUB: runs grub-install for each copy of its boot
/// code, the way `bunny install` did. Notes say what happened. Returns
/// whether the boot code was refreshed (so the boot menu is rebuilt next,
/// with the new GRUB). Does nothing when GRUB wasn't installed, or when
/// this computer doesn't start with GRUB.
pub(super) fn refresh(root: &Path, runner: &mut dyn Runner, outcome: &mut Outcome) -> Result<bool> {
    if !grub_installed(outcome) {
        return Ok(false);
    }
    let admin = crate::security::admin();
    match find(root, &crate::kernels::mountinfo(root)) {
        Found::NotGrub => Ok(false),
        Found::NotMounted(place) => {
            let efi = place.clone().unwrap_or_else(|| "/boot".to_string());
            let mut text = String::from(
                "GRUB itself was updated, but its boot code on the EFI partition wasn't \
                 refreshed: ",
            );
            match &place {
                Some(p) => text.push_str(&format!(
                    "the EFI partition isn't mounted (/etc/fstab puts it at {p}), so bunny \
                     couldn't reach it."
                )),
                None => text.push_str(
                    "bunny couldn't find a mounted EFI partition (it looks at /boot/efi, /efi \
                     and /boot), and doesn't guess.",
                ),
            }
            text.push_str(
                "\nThe computer still starts with the GRUB it had before, but GRUB asks for \
                 this after an update, so don't leave it. Mount the EFI partition, then run \
                 the commands `bunny install` uses (leave out the first grub-install if \
                 there's no EFI/Bunny Linux folder on it):\n",
            );
            if let Some(p) = &place {
                text.push_str(&format!("    {admin} mount {p}\n"));
            }
            text.push_str(&commands_to_paste(
                &efi,
                &[Copy::Named(BUNNY_ID.to_string()), Copy::Fallback],
                admin,
            ));
            outcome.notes.push(text);
            Ok(false)
        }
        Found::NoCopies(efi) => {
            outcome.notes.push(format!(
                "GRUB itself was updated, but bunny found no GRUB boot code on the EFI \
                 partition ({efi}; it looked for EFI/{BUNNY_ID}/grubx64.efi and {FALLBACK}), \
                 so it left the partition alone. If this computer starts with GRUB, refresh \
                 its boot code with grub-install, using the options it was set up with."
            ));
            Ok(false)
        }
        Found::Code { efi, copies } => run(root, &efi, &copies, runner, outcome, admin),
    }
}

/// grub-install for each copy, backing up first and putting the old boot
/// code back if it fails.
fn run(
    root: &Path,
    efi: &str,
    copies: &[Copy],
    runner: &mut dyn Runner,
    outcome: &mut Outcome,
    admin: &str,
) -> Result<bool> {
    let commands: Vec<Vec<String>> = copies.iter().map(|c| command(root, efi, c)).collect();
    if runner.dry() {
        for command in &commands {
            runner.run(command)?;
        }
        return Ok(true);
    }
    let efi_dir = root.join(efi.trim_start_matches('/'));
    let backup = outcome.backup_dir.join(BACKUP);
    let files: Vec<String> = copies.iter().map(|c| c.file()).collect();
    if let Err(e) = back_up(root, &efi_dir, &files, &backup) {
        outcome.notes.push(format!(
            "GRUB itself was updated, but bunny couldn't back up its boot code on the EFI \
             partition ({e:#}), so it didn't touch it. The computer still starts with the \
             GRUB it had before. Refresh the boot code with:\n{}",
            commands_to_paste(efi, copies, admin)
        ));
        return Ok(false);
    }

    println!("\nGRUB itself was updated: refreshing its boot code on the EFI partition…");
    for command in &commands {
        let (ok, said) = runner.run_quiet(command, &mut |_| {})?;
        if ok {
            continue;
        }
        let said = crate::emerge::tail(&said, 10);
        let said = if said.is_empty() {
            "    (nothing)".to_string()
        } else {
            said.lines()
                .map(|l| format!("    {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let to_run = commands_to_paste(efi, copies, admin);
        let text = match restore(root, &efi_dir, &files, &backup) {
            Ok(()) => format!(
                "GRUB itself was updated, but refreshing its boot code on the EFI partition \
                 ({efi}) failed. grub-install said:\n{said}\n\
                 bunny put the old boot code back, so the computer starts with the GRUB it \
                 had before this update. Fix what grub-install said (a full EFI partition is \
                 a common cause: `df -h {efi}`), then refresh it with:\n{to_run}"
            ),
            Err(e) => format!(
                "GRUB itself was updated, but refreshing its boot code on the EFI partition \
                 ({efi}) failed. grub-install said:\n{said}\n\
                 Putting the old boot code back failed too ({e:#}), so the computer may not \
                 start. Don't restart yet: fix what grub-install said, then run:\n{to_run}\n\
                 The old boot code is in {}.",
                backup.display()
            ),
        };
        outcome.notes.push(text);
        return Ok(false);
    }

    let listed: Vec<String> = copies
        .iter()
        .map(|c| match c {
            Copy::Named(_) => c.file(),
            Copy::Fallback => format!("the fallback copy {FALLBACK}"),
        })
        .collect();
    outcome.notes.push(format!(
        "GRUB itself was updated, so bunny refreshed its boot code on the EFI partition \
         ({efi}): {}. The old boot code is in {}.",
        listed.join(" and "),
        backup.display()
    ));
    if let Some(note) = secure_boot_note(root, efi, copies, admin) {
        outcome.notes.push(note);
    }
    // GRUB's own message says to do what bunny just did (and the boot menu
    // is rebuilt next): it would only confuse.
    for (name, lines) in outcome.messages.iter_mut() {
        if name == GRUB {
            lines.retain(|l| {
                !l.starts_with("Re-run grub-install") && !l.starts_with("Re-run grub-mkconfig")
            });
            while lines.first().is_some_and(|l| l.is_empty()) {
                lines.remove(0);
            }
            while lines.last().is_some_and(|l| l.is_empty()) {
                lines.pop();
            }
        }
    }
    outcome.messages.retain(|(_, lines)| !lines.is_empty());
    Ok(true)
}

/// grub-install for one copy. On a test root the paths are inside it.
fn command(root: &Path, efi: &str, copy: &Copy) -> Vec<String> {
    let real = root == Path::new("/");
    let efi_dir = if real {
        efi.to_string()
    } else {
        root.join(efi.trim_start_matches('/'))
            .to_string_lossy()
            .into_owned()
    };
    let mut command = cmd(&[
        "grub-install",
        "--target=x86_64-efi",
        &format!("--efi-directory={efi_dir}"),
    ]);
    if !real {
        command.push(format!("--boot-directory={}", root.join("boot").display()));
    }
    command.push(copy.option());
    command
}

/// The commands for a note, one per line, ready to paste.
fn commands_to_paste(efi: &str, copies: &[Copy], admin: &str) -> String {
    let mut text = String::new();
    for copy in copies {
        text.push_str(&format!(
            "    {admin} grub-install --target=x86_64-efi --efi-directory={efi} {}\n",
            copy.shell_option()
        ));
    }
    text.push_str(&format!("    {admin} grub-mkconfig -o /boot/grub/grub.cfg"));
    text
}

/// When the computer has sbctl (Secure Boot signing): bunny doesn't sign
/// boot files yet, so say what to run.
fn secure_boot_note(root: &Path, efi: &str, copies: &[Copy], admin: &str) -> Option<String> {
    let has_sbctl = ["usr/bin/sbctl", "usr/sbin/sbctl", "usr/local/bin/sbctl"]
        .iter()
        .any(|p| root.join(p).is_file());
    if !has_sbctl {
        return None;
    }
    let mut text = String::from(
        "This computer has sbctl, which signs boot files for Secure Boot. bunny doesn't \
         sign them yet, so GRUB's new boot code isn't signed: with Secure Boot on, the \
         computer won't start GRUB until it is. Sign it before restarting:\n",
    );
    for copy in copies {
        let path = format!("{}/{}", efi.trim_end_matches('/'), copy.file());
        text.push_str(&format!("    {admin} sbctl sign -s '{path}'\n"));
    }
    text.push_str(&format!(
        "Then `{admin} sbctl verify` should list them as signed."
    ));
    Some(text)
}

/// Finds the EFI partition and GRUB's boot code on it.
fn find(root: &Path, mountinfo: &str) -> Found {
    let has_grub_dir = root.join("boot/grub").is_dir();
    let mounted = efi_mounts(mountinfo);
    let efi = mounted
        .iter()
        .find(|m| root.join(m.trim_start_matches('/')).join("EFI").is_dir())
        .or_else(|| mounted.first());
    let Some(efi) = efi else {
        return match efi_in_fstab(root) {
            Some(place) => Found::NotMounted(Some(place)),
            None if has_grub_dir => Found::NotMounted(None),
            None => Found::NotGrub,
        };
    };
    let dir = root.join(efi.trim_start_matches('/'));
    let mut copies = Vec::new();
    let mut ids = vec![BUNNY_ID.to_string()];
    if let Some(name) = grub_distributor(root) {
        if !ids.contains(&name) {
            ids.push(name);
        }
    }
    for id in ids {
        let copy = Copy::Named(id);
        if dir.join(copy.file()).is_file() {
            copies.push(copy);
        }
    }
    let fallback = dir.join(FALLBACK);
    // shim's fallback set (fbx64.efi, mmx64.efi) starts GRUB itself:
    // overwriting it with GRUB would break that.
    let shim = ["EFI/BOOT/fbx64.efi", "EFI/BOOT/mmx64.efi"]
        .iter()
        .any(|f| dir.join(f).is_file());
    if fallback.is_file() && !shim && is_grub(&fallback) {
        copies.push(Copy::Fallback);
    }
    if !copies.is_empty() {
        Found::Code {
            efi: efi.clone(),
            copies,
        }
    } else if has_grub_dir {
        Found::NoCopies(efi.clone())
    } else {
        Found::NotGrub
    }
}

/// FAT filesystems mounted where an EFI partition goes, most specific
/// first, from `/proc/self/mountinfo`.
fn efi_mounts(mountinfo: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in mountinfo.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let Some(dash) = fields.iter().position(|f| *f == "-") else {
            continue;
        };
        let (Some(place), Some(kind)) = (fields.get(4), fields.get(dash + 1)) else {
            continue;
        };
        let place = place.replace("\\040", " ");
        if *kind == "vfat" && EFI_PLACES.contains(&place.as_str()) && !found.contains(&place) {
            found.push(place);
        }
    }
    found.sort_by_key(|p| EFI_PLACES.iter().position(|e| e == p));
    found
}

/// Where `/etc/fstab` mounts a FAT filesystem in an EFI partition's place.
fn efi_in_fstab(root: &Path) -> Option<String> {
    let fstab = std::fs::read_to_string(root.join("etc/fstab")).ok()?;
    let mut found: Vec<String> = fstab
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let fields: Vec<&str> = l.split_whitespace().collect();
            (fields.get(2) == Some(&"vfat") && EFI_PLACES.contains(fields.get(1)?))
                .then(|| fields[1].to_string())
        })
        .collect();
    found.sort_by_key(|p| EFI_PLACES.iter().position(|e| e == p));
    found.into_iter().next()
}

/// `GRUB_DISTRIBUTOR` from `/etc/default/grub` (the last one wins), when
/// it's a plain name.
fn grub_distributor(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join("etc/default/grub")).ok()?;
    let value = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("GRUB_DISTRIBUTOR="))
        .next_back()?;
    let value = value.trim().trim_matches('"').trim_matches('\'');
    let plain = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || " -_.".contains(c));
    plain.then(|| value.to_string())
}

/// Whether an EFI program is GRUB: GRUB's own messages name it.
fn is_grub(path: &Path) -> bool {
    std::fs::read(path)
        .map(|bytes| bytes.windows(4).any(|w| w == b"GRUB"))
        .unwrap_or(false)
}

/// Copies the boot code and GRUB's modules into `backup`.
fn back_up(root: &Path, efi_dir: &Path, files: &[String], backup: &Path) -> Result<()> {
    for file in files {
        copy_tree(&efi_dir.join(file), &backup.join("efi").join(file))
            .with_context(|| format!("Couldn't back up {file}"))?;
    }
    let modules = root.join(MODULES);
    if modules.is_dir() {
        copy_tree(&modules, &backup.join(MODULES)).context("Couldn't back up GRUB's modules")?;
    }
    Ok(())
}

/// Puts the backed-up boot code and modules back. Each file goes in under a
/// temporary name first and is then renamed over the one grub-install may
/// have half written, so it's never left half copied either. A full EFI
/// partition (the usual reason grub-install fails) has no room for that
/// second copy: then the old file is written straight over the half-written
/// one, whose space it gets back.
fn restore(root: &Path, efi_dir: &Path, files: &[String], backup: &Path) -> Result<()> {
    for file in files {
        let target = efi_dir.join(file);
        let saved = backup.join("efi").join(file);
        let staged = with_suffix(&target, ".bunny-old");
        let in_place = match std::fs::copy(&saved, &staged) {
            Ok(_) => std::fs::rename(&staged, &target).is_err(),
            Err(_) => true,
        };
        if in_place {
            let _ = std::fs::remove_file(&staged);
            std::fs::copy(&saved, &target)
                .with_context(|| format!("Couldn't put the old {file} back"))?;
        }
    }
    let saved = backup.join(MODULES);
    if saved.is_dir() {
        let modules = root.join(MODULES);
        let aside = with_suffix(&modules, ".bunny-failed");
        let _ = std::fs::remove_dir_all(&aside);
        if modules.exists() {
            std::fs::rename(&modules, &aside).context("Couldn't move the new modules aside")?;
        }
        copy_tree(&saved, &modules).context("Couldn't put GRUB's old modules back")?;
        let _ = std::fs::remove_dir_all(&aside);
    }
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, bytes: &[u8]) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    const BOOT_ON_EFI: &str =
        "40 30 254:1 / /boot rw,relatime shared:5 - vfat /dev/vda1 rw,fmask=0077\n";

    #[test]
    fn finds_both_copies_bunny_install_made() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "boot/EFI/Bunny Linux/grubx64.efi", b"..GRUB..");
        write(r, "boot/EFI/BOOT/BOOTX64.EFI", b"..Exiting GRUB..");
        write(r, "boot/grub/grub.cfg", b"");
        assert_eq!(
            find(r, BOOT_ON_EFI),
            Found::Code {
                efi: "/boot".into(),
                copies: vec![Copy::Named("Bunny Linux".into()), Copy::Fallback],
            }
        );
    }

    #[test]
    fn finds_only_the_fallback_copy_on_efi() {
        // The test VM's plain Gentoo: EFI partition at /efi, fallback only.
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "efi/EFI/BOOT/BOOTX64.EFI", b"GRUB");
        write(r, "boot/grub/grub.cfg", b"");
        let mounts = "40 30 254:1 / /efi rw - vfat /dev/vda1 rw\n\
                      41 30 254:2 / / rw - btrfs /dev/vda2 rw\n";
        assert_eq!(
            find(r, mounts),
            Found::Code {
                efi: "/efi".into(),
                copies: vec![Copy::Fallback],
            }
        );
    }

    #[test]
    fn a_fallback_copy_that_isnt_grub_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "boot/EFI/BOOT/BOOTX64.EFI", b"systemd-boot");
        assert_eq!(find(r, BOOT_ON_EFI), Found::NotGrub);
        // shim in front of GRUB: not GRUB's to overwrite either.
        write(r, "boot/EFI/BOOT/BOOTX64.EFI", b"shim, which starts GRUB");
        write(r, "boot/EFI/BOOT/fbx64.efi", b"");
        write(r, "boot/grub/grub.cfg", b"");
        assert_eq!(find(r, BOOT_ON_EFI), Found::NoCopies("/boot".into()));
    }

    #[test]
    fn a_grub_named_after_grub_distributor_counts() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "etc/default/grub", b"GRUB_DISTRIBUTOR=\"Gentoo\"\n");
        write(r, "boot/EFI/Gentoo/grubx64.efi", b"GRUB");
        assert_eq!(
            find(r, BOOT_ON_EFI),
            Found::Code {
                efi: "/boot".into(),
                copies: vec![Copy::Named("Gentoo".into())],
            }
        );
    }

    #[test]
    fn an_unmounted_efi_partition_is_named_not_guessed() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(
            r,
            "etc/fstab",
            b"UUID=1234 / btrfs subvol=@ 0 0\nUUID=ABCD /efi vfat umask=0077 0 2\n",
        );
        assert_eq!(find(r, ""), Found::NotMounted(Some("/efi".into())));
        // Not in fstab either, but GRUB's files are there.
        std::fs::remove_file(r.join("etc/fstab")).unwrap();
        write(r, "boot/grub/grub.cfg", b"");
        assert_eq!(find(r, ""), Found::NotMounted(None));
    }

    #[test]
    fn no_grub_and_no_efi_partition_is_not_grub() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find(dir.path(), ""), Found::NotGrub);
    }

    #[test]
    fn commands_match_bunny_install() {
        let root = Path::new("/");
        assert_eq!(
            command(root, "/boot", &Copy::Named("Bunny Linux".into())),
            cmd(&[
                "grub-install",
                "--target=x86_64-efi",
                "--efi-directory=/boot",
                "--bootloader-id=Bunny Linux",
            ])
        );
        assert_eq!(
            command(root, "/boot", &Copy::Fallback),
            cmd(&[
                "grub-install",
                "--target=x86_64-efi",
                "--efi-directory=/boot",
                "--removable",
            ])
        );
        let text = commands_to_paste(
            "/boot",
            &[Copy::Named("Bunny Linux".into()), Copy::Fallback],
            "doas",
        );
        assert!(
            text.contains(
                "doas grub-install --target=x86_64-efi --efi-directory=/boot \
                 --bootloader-id=\"Bunny Linux\"\n"
            ),
            "{text}"
        );
        assert!(text.ends_with("doas grub-mkconfig -o /boot/grub/grub.cfg"));
    }

    #[test]
    fn reads_grub_distributor_only_when_plain() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(
            r,
            "etc/default/grub",
            b"GRUB_DISTRIBUTOR=\"Gentoo\"\nGRUB_DISTRIBUTOR=\"Bunny Linux\"\n",
        );
        assert_eq!(grub_distributor(r).as_deref(), Some("Bunny Linux"));
        write(
            r,
            "etc/default/grub",
            b"GRUB_DISTRIBUTOR=\"$(lsb_release -i)\"\n",
        );
        assert_eq!(grub_distributor(r), None);
    }
}
