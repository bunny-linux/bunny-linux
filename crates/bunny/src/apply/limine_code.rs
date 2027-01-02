//! Limine's program on the EFI partition, replaced when a switch or update
//! installs `sys-boot/limine`.
//!
//! emerge only puts Limine under `/usr/share/limine`. What the computer
//! starts is a copy of it on the EFI partition, made by `bunny install`
//! (`install/inside.sh`) in two places: `EFI/limine/BOOTX64.EFI`, and the
//! fallback `EFI/BOOT/BOOTX64.EFI` for computers that forget their boot
//! entries. Without this, an update of Limine never reached the start.
//!
//! Only those two files, only when they're there, and only when they are
//! Limine. Other programs next to them (Windows, the Guide's Fortnite start)
//! are never touched, and never signed.
//!
//! A copy signed with your own Secure Boot key gets a signed one in its
//! place, and one with its menu locked into it (`boot/limine_lock.rs`) gets
//! one locked to the same menu. The new file is written beside the old one,
//! locked and signed there, and only then renamed over it, so there's never
//! half a Limine, or an unsigned or unlocked one, where the firmware looks.
//! When anything fails, the old one stays, and the computer starts as before.

use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::boot_code::{efi_in_fstab, efi_mounts};
use super::{cmd, Outcome, Runner};
use crate::boot::limine_lock::locked_hash;
use crate::secureboot;

/// The package whose update this is about.
pub const LIMINE: &str = "sys-boot/limine";
/// Where the package puts Limine's program.
pub(crate) const SOURCE: &str = "usr/share/limine/BOOTX64.EFI";
/// The copies `bunny install` makes, on the EFI partition.
pub(crate) const COPIES: [&str; 2] = ["EFI/limine/BOOTX64.EFI", "EFI/BOOT/BOOTX64.EFI"];
/// The EFI partition of a Bunny Linux that starts with Limine: Limine reads
/// only FAT, so the kernels are on it too.
const EFI: &str = "/boot";
/// Inside the backup folder.
const BACKUP: &str = "limine-boot-code";
/// Part of an error message in every Limine (checked in 9 to 12).
const MARK: &[u8] = b"Limine configuration file";

/// Whether an update of Limine will be put on the EFI partition, for the
/// list shown before installing.
pub(super) fn has_copies(root: &Path) -> bool {
    crate::boot::limine::in_use(root) && is_mounted(root) && !copies(root).is_empty()
}

/// After emerge installed Limine: puts the new one in each place the old one
/// is. Notes say what happened; a problem never stops the switch, because
/// the old Limine still starts the computer. Does nothing when Limine wasn't
/// installed, or isn't what this computer starts with.
pub(super) fn refresh(root: &Path, runner: &mut dyn Runner, outcome: &mut Outcome) -> Result<()> {
    if !outcome.installed.iter().any(|name| name == LIMINE) {
        return Ok(());
    }
    if !is_mounted(root) {
        outcome.notes.extend(not_mounted_note(root));
        return Ok(());
    }
    if !crate::boot::limine::in_use(root) {
        return Ok(());
    }
    let copies = copies(root);
    if runner.dry() {
        for copy in copies {
            let from = root.join(SOURCE).display().to_string();
            let to = on_efi(root, copy).display().to_string();
            runner.run(&cmd(&["cp", &from, &to]))?;
        }
        return Ok(());
    }
    let new = match std::fs::read(root.join(SOURCE)) {
        Ok(bytes) if is_limine(&bytes) => bytes,
        _ => {
            outcome.notes.push(format!(
                "Limine itself was updated, but /{SOURCE} isn't there or doesn't look like \
                 Limine, so bunny left the one on the EFI partition alone. The computer \
                 still starts with the Limine it had before."
            ));
            return Ok(());
        }
    };
    let mut done = Vec::new();
    for copy in copies {
        match replace(root, copy, &new, runner, &outcome.backup_dir) {
            Ok(Done::Same) => {}
            Ok(Done::Replaced { signed, locked }) => done.push((copy, signed, locked)),
            Err(why) => outcome.notes.push(failed_note(root, copy, &why)),
        }
    }
    if !done.is_empty() {
        outcome.notes.push(done_note(&done, &outcome.backup_dir));
    }
    Ok(())
}

/// What happened to one copy.
enum Done {
    /// It's this very Limine already.
    Same,
    Replaced {
        signed: bool,
        locked: bool,
    },
}

/// Puts `new` in one place: signed if the Limine there is, and locked to the
/// same menu if that one is.
fn replace(
    root: &Path,
    copy: &str,
    new: &[u8],
    runner: &mut dyn Runner,
    backup: &Path,
) -> std::io::Result<Done> {
    let target = on_efi(root, copy);
    let old = std::fs::read(&target)?;
    if old == new {
        return Ok(Done::Same);
    }
    let lock = locked_hash(&old);
    let signed = secureboot::is_signed(&target);
    if signed && !can_sign_like(root, &target) {
        return Err(Error::other(
            "the Limine there is signed, but not with a key bunny can use (your own, from \
             sbctl), and an unsigned one might not start with Secure Boot on",
        ));
    }
    super::package_use::copy_tree(&target, &backup.join(BACKUP).join(copy))
        .map_err(|e| Error::other(format!("the old one couldn't be backed up first ({e:#})")))?;
    crate::atomic::write_then(&target, new, |staged| {
        if let Some(hash) = lock {
            lock_to(staged, hash, runner)?;
        }
        // The package may have signed it itself. The lock breaks that
        // signature, so then it's signed anyway.
        if signed && (lock.is_some() || !secureboot::signed_by_you(root, staged)) {
            return sign(root, staged, runner);
        }
        Ok(())
    })?;
    Ok(Done::Replaced {
        signed,
        locked: lock.is_some(),
    })
}

/// Locks the new file to the menu with this hash, before it's signed. It's
/// the old Limine's hash, not one worked out from the menu on the EFI
/// partition: a menu that somebody changed there must not get a Limine that
/// accepts it.
fn lock_to(staged: &Path, hash: &str, runner: &mut dyn Runner) -> std::io::Result<()> {
    let path = staged.display().to_string();
    let (ok, said) = runner
        .run_quiet(&cmd(&["limine", "enroll-config", &path, hash]), &mut |_| {})
        .map_err(|e| Error::other(format!("{e:#}")))?;
    if ok && locked_hash(&std::fs::read(staged)?) == Some(hash) {
        return Ok(());
    }
    Err(tool_failed(
        "locking its menu into it didn't work",
        "limine",
        &said,
    ))
}

/// An error with the end of what the tool said, if it said anything.
fn tool_failed(what: &str, tool: &str, said: &str) -> Error {
    let said = crate::emerge::tail(said, 3);
    Error::other(match said.trim() {
        "" => what.to_string(),
        said => format!("{what} ({tool} said: {said})"),
    })
}

/// Whether bunny can sign the way `target` is: with your own key, which is
/// still here.
fn can_sign_like(root: &Path, target: &Path) -> bool {
    secureboot::has_sbctl(root)
        && secureboot::has_keys(root)
        && secureboot::signed_by_you(root, target)
}

/// Signs the new file before it goes in place. Without `-s`: that would put
/// the temporary name in sbctl's own list. The real name stays in it if it
/// was there. The signature is read back, not only taken on sbctl's word.
fn sign(root: &Path, staged: &Path, runner: &mut dyn Runner) -> std::io::Result<()> {
    let path = staged.display().to_string();
    let (ok, said) = runner
        .run_quiet(&cmd(&["sbctl", "sign", &path]), &mut |_| {})
        .map_err(|e| Error::other(format!("{e:#}")))?;
    if ok && secureboot::signed_by_you(root, staged) {
        return Ok(());
    }
    Err(tool_failed(
        "signing it with your Secure Boot keys didn't work",
        "sbctl",
        &said,
    ))
}

/// The copies this computer has: the files `bunny install` made, as long as
/// they're still Limine.
fn copies(root: &Path) -> Vec<&'static str> {
    COPIES
        .into_iter()
        .filter(|copy| std::fs::read(on_efi(root, copy)).is_ok_and(|bytes| is_limine(&bytes)))
        .collect()
}

/// The copies that aren't signed with your key, for `bunny status`. With
/// Secure Boot on, Limine is the one file the firmware checks, so the
/// computer may not start with such a copy. Names are inside /boot.
///
/// `None` when it can't be told: no certificate to compare with, or a copy
/// can't be read, as on a Bunny install when you're not root.
pub fn not_yours(root: &Path) -> Option<Vec<String>> {
    let cert = secureboot::your_certificate(root)?;
    let mut not_yours = Vec::new();
    for copy in COPIES {
        let bytes = match std::fs::read(on_efi(root, copy)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(_) => return None,
        };
        if is_limine(&bytes) && !secureboot::pe_signed_by(&bytes, &cert) {
            not_yours.push(copy.to_string());
        }
    }
    Some(not_yours)
}

fn on_efi(root: &Path, copy: &str) -> PathBuf {
    root.join(EFI.trim_start_matches('/')).join(copy)
}

fn is_mounted(root: &Path) -> bool {
    efi_mounts(&crate::kernels::mountinfo(root))
        .iter()
        .any(|place| place == EFI)
}

/// Whether these bytes are Limine, as an EFI program.
pub(crate) fn is_limine(bytes: &[u8]) -> bool {
    bytes.starts_with(b"MZ") && bytes.windows(MARK.len()).any(|w| w == MARK)
}

fn done_note(done: &[(&str, bool, bool)], backup: &Path) -> String {
    let places: Vec<&str> = done.iter().map(|(copy, ..)| *copy).collect();
    let signed = if done.iter().any(|(_, signed, _)| *signed) {
        " It's signed with your Secure Boot keys (sbctl), like the one before."
    } else {
        ""
    };
    let locked = if done.iter().any(|(.., locked)| *locked) {
        " Its menu is locked into it, as before."
    } else {
        ""
    };
    format!(
        "Limine itself was updated, so bunny put the new one on the EFI partition ({EFI}): \
         {}.{signed}{locked} The old one is in {}.",
        places.join(" and "),
        backup.join(BACKUP).display()
    )
}

fn failed_note(root: &Path, copy: &str, why: &Error) -> String {
    let why = match why.kind() {
        ErrorKind::StorageFull => format!("the EFI partition is full (see `df -h {EFI}`)"),
        _ => why.to_string(),
    };
    let mut text = format!(
        "Limine itself was updated, but the new one isn't in place at {EFI}/{copy}: {why}. \
         The old one is still there, and the computer still starts with it."
    );
    text.push_str("\nTo update it once that's fixed:\n");
    let old = on_efi(root, copy);
    let locked = std::fs::read(&old).is_ok_and(|bytes| locked_hash(&bytes).is_some());
    text.push_str(&by_hand(copy, secureboot::is_signed(&old), locked));
    text
}

/// The commands for a note. Beside the old one first, as bunny does it: a
/// copy straight over it that stops halfway would leave a computer that
/// doesn't start.
fn by_hand(copy: &str, signed: bool, locked: bool) -> String {
    let admin = crate::security::admin();
    let target = format!("{EFI}/{copy}");
    let beside = format!("{EFI}/{}", copy.replace("BOOTX64.EFI", "new.efi"));
    let sign = if signed {
        format!("{admin} sbctl sign {beside} && ")
    } else {
        String::new()
    };
    let lock = if locked {
        let menu = target.replace("BOOTX64.EFI", "limine.conf");
        format!("    {admin} limine enroll-config {beside} $({admin} b2sum {menu} | cut -c1-128)\n")
    } else {
        String::new()
    };
    format!("    {admin} cp /{SOURCE} {beside}\n{lock}    {sign}{admin} mv {beside} {target}")
}

/// `/boot` isn't mounted, so bunny can't even see whether Limine starts this
/// computer. Say something when it looks that way: `/etc/fstab` puts a FAT
/// partition there, and there's no sign of GRUB.
fn not_mounted_note(root: &Path) -> Option<String> {
    if efi_in_fstab(root).as_deref() != Some(EFI) || root.join("boot/grub").is_dir() {
        return None;
    }
    Some(format!(
        "Limine itself was updated, but the EFI partition isn't mounted (/etc/fstab puts it \
         at {EFI}), so the new one isn't in place. The computer still starts with the Limine \
         it had before. To update it:\n    {} mount {EFI}\n{}",
        crate::security::admin(),
        // With your own keys here, sign it: a signed one starts either way.
        by_hand(COPIES[0], secureboot::has_keys(root), false)
    ))
}
