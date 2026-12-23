//! `bunny secure-boot enroll`: puts your own Secure Boot keys (made by a
//! switch with `[boot] secure_boot = true`) into the firmware, keeping
//! Microsoft's (graphics cards' firmware and Windows need them).
//!
//! Only the firmware can be put into Setup Mode, so bunny checks it is,
//! checks the files the computer starts with are signed, shows what it will
//! do and asks. Recovery is always the same: turn Secure Boot off in the
//! firmware.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::bail;

use super::{confirm, elevate, Default};
use crate::secureboot::{self, State};

/// The boot files that matter, and which of them aren't signed.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Check {
    /// GRUB's copies and the newest kernel: without a signature the
    /// computer won't start with Secure Boot on.
    pub needed: Vec<PathBuf>,
    /// Older kernels and the boot menu's undo copies: only those entries
    /// won't start.
    pub others: Vec<PathBuf>,
    /// How many files were looked at.
    pub looked_at: usize,
}

/// Looks at the boot files on `root`'s /boot (the EFI partition).
pub(crate) fn check(root: &Path) -> Check {
    let boot = root.join("boot");
    let mut out = Check::default();
    let mut grub = Vec::new();
    if let Ok(dirs) = std::fs::read_dir(boot.join("EFI")) {
        for dir in dirs.flatten() {
            for name in ["grubx64.efi", "BOOTX64.EFI"] {
                let file = dir.path().join(name);
                if file.is_file() {
                    grub.push(file);
                }
            }
        }
    }
    let mut kernels: Vec<PathBuf> = std::fs::read_dir(&boot)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("vmlinuz-"))
        })
        .collect();
    kernels.sort_by_key(|p| numbers(&p.to_string_lossy()));
    let newest = kernels.pop();
    let copies: Vec<PathBuf> = walk(&boot.join("bunny/files"))
        .into_iter()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("vmlinuz"))
        })
        .collect();
    for file in grub.iter().chain(newest.iter()) {
        out.looked_at += 1;
        if !secureboot::signed_by_you(root, file) {
            out.needed.push(file.clone());
        }
    }
    for file in kernels.iter().chain(copies.iter()) {
        out.looked_at += 1;
        if !secureboot::signed_by_you(root, file) {
            out.others.push(file.clone());
        }
    }
    out
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

fn numbers(text: &str) -> Vec<u64> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|s| s.parse().ok())
        .collect()
}

/// A path as the system itself sees it (without the test root).
fn shown(root: &Path, path: &Path) -> String {
    Path::new("/")
        .join(path.strip_prefix(root).unwrap_or(path))
        .display()
        .to_string()
}

pub(crate) fn enroll_cmd(yes: bool, root: &Path) -> anyhow::Result<ExitCode> {
    if let Some(code) = elevate(root == Path::new("/"))? {
        return Ok(code);
    }
    let admin = crate::security::admin();
    if !secureboot::has_keys(root) {
        bail!(
            "There are no Secure Boot keys on this system yet, so there's nothing to enroll.\n  \
             Fix: add `secure_boot = true` under [boot] in this computer's host file, run \
             `bunny apply` (it makes the keys and signs the boot files), then run this again."
        );
    }
    // The firmware is the running computer's, whatever the root.
    let state = secureboot::read(Path::new("/"));
    let setup_mode = match state {
        State::Legacy => bail!(
            "This computer started in legacy BIOS mode, which has no Secure Boot. Nothing \
             was changed."
        ),
        State::Uefi { on: Some(true), .. } => {
            println!("Secure Boot is already on. Nothing to do.");
            return Ok(ExitCode::SUCCESS);
        }
        State::Uefi { setup_mode, .. } => setup_mode,
    };
    if setup_mode != Some(true) {
        bail!(
            "The firmware isn't in Setup Mode, so it won't take new keys. Nothing was \
             changed.\n  Only the firmware can be put into Setup Mode:\n    1. Restart into \
             the firmware's settings ({admin} reboot, then the key your computer shows at \
             start, often F2, F10 or Del).\n    2. In the Secure Boot settings, choose the \
             option that clears the keys: \"Reset to Setup Mode\", \"Clear Secure Boot \
             keys\" or \"Delete all keys\" (the name differs). Leave Secure Boot off.\n    \
             3. Save, start Bunny Linux, and run `{admin} bunny secure-boot enroll` again."
        );
    }

    // GRUB without shim needs a TPM to start Linux with Secure Boot on: its
    // TPM module is what accepts the kernel (GRUB 2.12 refuses every kernel
    // without one). The TPM is the running computer's, whatever the root.
    if !secureboot::has_tpm(Path::new("/")) {
        bail!("{}", no_tpm_text());
    }

    let found = check(root);
    if !found.needed.is_empty() {
        let list: Vec<String> = found
            .needed
            .iter()
            .map(|p| {
                if secureboot::is_signed(p) {
                    format!("    {} (signed, but not with your key)", shown(root, p))
                } else {
                    format!("    {}", shown(root, p))
                }
            })
            .collect();
        bail!(
            "These files the computer starts with aren't signed, so with Secure Boot on it \
             wouldn't start. Nothing was changed.\n{}\n  Fix: run `bunny apply` (it signs \
             GRUB and the kernels with your keys), then run this again. \
             `{admin} sbctl verify` lists every file.",
            list.join("\n")
        );
    }

    println!("This puts your own Secure Boot keys into the firmware:");
    println!("  + your keys (made by sbctl, in /var/lib/sbctl/keys)");
    println!("  + Microsoft's keys, kept: graphics cards' firmware and Windows need them");
    println!(
        "  ✓ {} checked and signed: GRUB and the newest kernel",
        crate::words::count(
            found.looked_at - found.others.len(),
            "boot file",
            "boot files"
        )
    );
    if !found.others.is_empty() {
        println!(
            "  ⚠ Not signed, so these won't start with Secure Boot on (older kernels and the \
             boot menu's undo entries):"
        );
        for file in &found.others {
            println!("      {}", shown(root, file));
        }
    }
    println!(
        "\nAfter this, the computer only starts programs signed with these keys (or \
         Microsoft's). If it ever won't start, turn Secure Boot off in the firmware's \
         settings: that always works, and nothing on the disk changes."
    );
    if !yes && !confirm("\nEnroll the keys?", Default::No)? {
        println!("Nothing was changed.");
        return Ok(super::your_input());
    }

    let mut command = std::process::Command::new(if root == Path::new("/") {
        "sbctl"
    } else {
        "chroot"
    });
    if root != Path::new("/") {
        command.arg(root).arg("sbctl");
    }
    let output = command
        .args(["enroll-keys", "--microsoft"])
        .output()
        .map_err(|e| anyhow::anyhow!("Couldn't start sbctl: {e}. Nothing was changed."))?;
    if !output.status.success() {
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        bail!("{}", enroll_failed_text(&said, admin));
    }
    println!(
        "✓ Your keys are in the firmware (Microsoft's kept).\n\n\
         Next: restart ({admin} reboot). Many computers turn Secure Boot on by themselves \
         once keys are in; if `bunny status` doesn't say \"Secure Boot: on\" after the \
         restart, turn it on in the firmware's settings."
    );
    Ok(ExitCode::SUCCESS)
}

/// What enroll says when sbctl couldn't write the keys: sbctl's last lines,
/// that nothing changed, and what to do when the reason is one bunny knows.
fn enroll_failed_text(said: &str, admin: &str) -> String {
    let lines = crate::emerge::tail(said, 10)
        .lines()
        .map(|l| format!("    {l}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut text = format!(
        "sbctl couldn't put the keys into the firmware.\n  sbctl said:\n{lines}\n  The \
         firmware still has what it had, and Secure Boot is still off."
    );
    // The firmware keeps its settings in a small store (often 64 to 256 KB),
    // and Linux won't fill its last few KB. Crash records the kernel saved
    // there (pstore) are the usual reason it's full, and many firmwares only
    // tidy away the space of deleted settings while the computer starts.
    if said.contains("no space left on device") {
        text.push_str(&format!(
            "\n  The firmware's storage for its settings is full, so the keys didn't fit.\n  \
             Fix:\n    1. Run `{admin} bunny status`. If it shows a \"Crash\" line, the \
             firmware is keeping crash messages: run the commands under it to move them \
             to /var/log/pstore, which frees their space.\n    2. Restart ({admin} \
             reboot): many firmwares only free the space of removed settings while the \
             computer starts.\n    3. Run `{admin} bunny secure-boot enroll` again."
        ));
    }
    text
}

/// Why enroll stops on a computer without a TPM, and what to do.
fn no_tpm_text() -> String {
    "This computer has no TPM that Linux can see (it's missing, or turned off in the \
     firmware's settings). Nothing was changed.\n  GRUB, set up for your own keys, needs one \
     to start Linux with Secure Boot on: without it, GRUB refuses every kernel \
     (\"verification requested but nobody cares\"), so the computer wouldn't start.\n  Fix: \
     turn the TPM on in the firmware's settings (it may be called TPM, fTPM, PTT or Security \
     Chip), start Bunny Linux, check `ls /sys/class/tpm` shows tpm0, and run this again. \
     Computers without a TPM can't use Secure Boot with Bunny Linux yet."
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signed with your key (the test certificate OWN), which the tests
    /// put where sbctl keeps it.
    fn signed_pe() -> Vec<u8> {
        crate::secureboot::tests::pe_signed_with(crate::secureboot::tests::OWN)
    }

    fn put(root: &Path, path: &str, bytes: &[u8]) {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }

    #[test]
    fn grub_and_the_newest_kernel_must_be_signed() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        put(
            r,
            crate::secureboot::DB_CERT,
            crate::secureboot::tests::OWN.as_bytes(),
        );
        put(r, "boot/EFI/Bunny Linux/grubx64.efi", &signed_pe());
        put(r, "boot/EFI/BOOT/BOOTX64.EFI", b"unsigned");
        put(r, "boot/vmlinuz-6.18.9-gentoo-dist", b"old, unsigned");
        put(r, "boot/vmlinuz-6.18.10-gentoo-dist", &signed_pe());
        put(
            r,
            "boot/bunny/files/bunny-1/vmlinuz-6.18.9-gentoo-dist",
            b"copy",
        );
        let c = check(r);
        assert_eq!(c.needed, vec![r.join("boot/EFI/BOOT/BOOTX64.EFI")]);
        assert_eq!(c.others.len(), 2, "{c:?}");
        assert_eq!(c.looked_at, 5);
    }

    /// A kernel signed by someone else (from a ready-made package) is as
    /// good as unsigned once your keys are the firmware's: it's needed.
    #[test]
    fn a_kernel_signed_by_someone_else_is_not_enough() {
        use crate::secureboot::tests::{pe_signed_with, OTHER, OWN};
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        put(r, crate::secureboot::DB_CERT, OWN.as_bytes());
        put(r, "boot/EFI/BOOT/BOOTX64.EFI", &pe_signed_with(OWN));
        put(
            r,
            "boot/vmlinuz-6.18.10-gentoo-dist",
            &pe_signed_with(OTHER),
        );
        let c = check(r);
        assert_eq!(c.needed, vec![r.join("boot/vmlinuz-6.18.10-gentoo-dist")]);
        put(r, "boot/vmlinuz-6.18.10-gentoo-dist", &pe_signed_with(OWN));
        assert!(check(r).needed.is_empty());
    }

    /// December 22: in the test VM, sbctl couldn't write the KEK variable
    /// because the firmware's store was full. The same can happen on a real
    /// computer whose firmware is keeping crash records.
    #[test]
    fn a_full_firmware_store_says_what_to_do() {
        let said = "Enrolling keys to EFI variables...\nWith vendor keys from microsoft...✗ \n\
                    couldn't sync keys: couldn't write efi variable: write \
                    /sys/firmware/efi/efivars/KEK-8be4df61-93ca-11d2-aa0d-00e098032b8c: \
                    no space left on device\n";
        let text = enroll_failed_text(said, "doas");
        assert!(text.contains("no space left on device"), "{text}");
        assert!(text.contains("Secure Boot is still off."), "{text}");
        assert!(
            text.contains("The firmware's storage for its settings is full"),
            "{text}"
        );
        assert!(text.contains("`doas bunny status`"), "{text}");
        assert!(text.contains("Restart (doas reboot)"), "{text}");
        assert!(
            text.contains("`doas bunny secure-boot enroll` again"),
            "{text}"
        );
    }

    /// Any other failure shows sbctl's words and no advice that may not fit.
    #[test]
    fn other_enroll_failures_show_what_sbctl_said() {
        let text = enroll_failed_text("couldn't sync keys: permission denied\n", "doas");
        assert!(
            text.contains("    couldn't sync keys: permission denied"),
            "{text}"
        );
        assert!(!text.contains("storage for its settings is full"), "{text}");
    }

    #[test]
    fn no_tpm_says_why_and_what_to_do() {
        let text = no_tpm_text();
        assert!(text.contains("Nothing was changed."), "{text}");
        assert!(text.contains("verification requested but nobody cares"));
        assert!(text.contains("ls /sys/class/tpm"));
    }

    #[test]
    fn all_signed_needs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        put(
            r,
            crate::secureboot::DB_CERT,
            crate::secureboot::tests::OWN.as_bytes(),
        );
        put(r, "boot/EFI/BOOT/BOOTX64.EFI", &signed_pe());
        put(r, "boot/vmlinuz-6.18.10-gentoo-dist", &signed_pe());
        let c = check(r);
        assert!(c.needed.is_empty() && c.others.is_empty(), "{c:?}");
        assert_eq!(shown(r, &r.join("boot/vmlinuz-x")), "/boot/vmlinuz-x");
    }
}
