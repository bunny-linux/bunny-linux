//! Secure Boot: what the firmware says, and the pieces bunny uses to turn
//! it on (docs/DESIGN.md, "Secure Boot and gaming").
//!
//! With `[boot] secure_boot = true` a switch installs sbctl, makes your own
//! keys (`sbctl create-keys`, kept in /var/lib/sbctl, root only), turns on
//! Gentoo's `secureboot` USE flag (distribution kernels sign themselves with
//! sbctl's key) and sets GRUB up to start with them (grub-install
//! `--disable-shim-lock` with its modules built in, then `sbctl sign -s`).
//! `bunny secure-boot enroll` puts the keys into the firmware. GRUB only for
//! now: Limine needs a hash of every file in its menu.

use std::path::Path;

/// The EFI global variables' GUID (SecureBoot, SetupMode).
const GLOBAL: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Started in legacy BIOS mode: there's no Secure Boot.
    Legacy,
    Uefi {
        /// `None` when the firmware doesn't have the variable (no Secure
        /// Boot support) or it can't be read.
        on: Option<bool>,
        /// Setup Mode: the firmware has no platform key, so your own keys
        /// can be enrolled.
        setup_mode: Option<bool>,
        /// sbctl has made keys (/var/lib/sbctl/keys/db).
        own_keys: bool,
    },
}

/// A one-byte EFI variable (after the 4 attribute bytes): 1 is on.
fn flag(root: &Path, name: &str) -> Option<bool> {
    let bytes = std::fs::read(
        root.join("sys/firmware/efi/efivars")
            .join(format!("{name}-{GLOBAL}")),
    )
    .ok()?;
    bytes.get(4).map(|b| *b == 1)
}

pub fn read(root: &Path) -> State {
    if !root.join("sys/firmware/efi").is_dir() {
        return State::Legacy;
    }
    State::Uefi {
        on: flag(root, "SecureBoot"),
        setup_mode: flag(root, "SetupMode"),
        own_keys: root.join("var/lib/sbctl/keys/db/db.key").exists(),
    }
}

impl State {
    /// `bunny status`'s line: mark, text, and what to know (if anything).
    pub fn status_line(&self) -> (&'static str, String, Option<&'static str>) {
        const PLANNED: &str =
            "To turn it on: `secure_boot = true` under [boot] in the host file, `bunny apply`, \
             then `bunny secure-boot enroll` (the Guide's \"Secure Boot\" page).";
        match self {
            State::Legacy => (
                "·",
                "not available: this computer started in legacy BIOS mode".into(),
                None,
            ),
            State::Uefi { on: None, .. } => (
                "·",
                "the firmware doesn't say (no Secure Boot support, or it can't be read)".into(),
                None,
            ),
            State::Uefi {
                on: Some(true),
                own_keys,
                ..
            } => (
                "✓",
                if *own_keys {
                    "on, with your own keys (sbctl)".into()
                } else {
                    "on".into()
                },
                None,
            ),
            State::Uefi {
                on: Some(false),
                setup_mode: Some(true),
                ..
            } => (
                "·",
                "off; the firmware is in Setup Mode, ready for your own keys".into(),
                Some(PLANNED),
            ),
            State::Uefi {
                on: Some(false), ..
            } => ("·", "off".into(), Some(PLANNED)),
        }
    }
}

/// The package that makes and enrolls the keys and signs boot files.
pub const SBCTL: &str = "app-crypt/sbctl";

/// Where sbctl keeps the key that signs boot files.
pub const DB_KEY: &str = "var/lib/sbctl/keys/db/db.key";

/// Whether sbctl has made keys on the system at `root`.
pub fn has_keys(root: &Path) -> bool {
    root.join(DB_KEY).exists()
}

/// Whether sbctl is installed.
pub fn has_sbctl(root: &Path) -> bool {
    ["usr/bin/sbctl", "usr/sbin/sbctl", "usr/local/bin/sbctl"]
        .iter()
        .any(|p| root.join(p).is_file())
}

/// GRUB's modules, built into its boot file: with Secure Boot on, GRUB
/// won't load modules from the disk. What a Bunny Linux system needs to
/// start (btrfs on LUKS, the FAT EFI partition), plus the menu's own.
pub const GRUB_MODULES: &[&str] = &[
    "all_video",
    "boot",
    "btrfs",
    "cat",
    "chain",
    "configfile",
    "cryptodisk",
    "echo",
    "efifwsetup",
    "efinet",
    "ext2",
    "fat",
    "font",
    "gcry_rijndael",
    "gcry_sha256",
    "gcry_sha512",
    "gettext",
    "gfxmenu",
    "gfxterm",
    "gfxterm_background",
    "gzio",
    "halt",
    "help",
    "keystatus",
    "loadenv",
    "linux",
    "ls",
    "luks2",
    "minicmd",
    "normal",
    "part_gpt",
    "part_msdos",
    "png",
    "probe",
    "reboot",
    "regexp",
    "search",
    "search_fs_file",
    "search_fs_uuid",
    "search_label",
    "sleep",
    "test",
    "tpm",
    "true",
    "video",
    "zstd",
];

/// Whether an EFI program (a PE file) carries a signature: its certificate
/// table isn't empty. Says nothing about whose signature it is.
pub fn is_signed(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| pe_has_signature(&bytes))
}

fn pe_has_signature(bytes: &[u8]) -> bool {
    let u16_at = |at: usize| -> Option<usize> {
        Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize)
    };
    let u32_at = |at: usize| -> Option<usize> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
    };
    (|| {
        if bytes.get(0..2)? != b"MZ" {
            return None;
        }
        let pe = u32_at(0x3c)?;
        if bytes.get(pe..pe + 4)? != b"PE\0\0" {
            return None;
        }
        let optional = pe + 24;
        // The data directories start after the optional header's fixed
        // part: 96 bytes for PE32, 112 for PE32+. The certificate table is
        // the fifth (index 4), 8 bytes each.
        let directories = match u16_at(optional)? {
            0x10b => optional + 96,
            0x20b => optional + 112,
            _ => return None,
        };
        let size = u32_at(directories + 4 * 8 + 4)?;
        Some(size > 0)
    })()
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal PE32+ header with a certificate table of `cert_size` bytes.
    fn pe(cert_size: u32) -> Vec<u8> {
        let mut b = vec![0u8; 0x200];
        b[0..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        let optional = 0x80 + 24;
        b[optional..optional + 2].copy_from_slice(&0x20bu16.to_le_bytes());
        let cert = optional + 112 + 4 * 8;
        b[cert..cert + 4].copy_from_slice(&0x180u32.to_le_bytes());
        b[cert + 4..cert + 8].copy_from_slice(&cert_size.to_le_bytes());
        b
    }

    #[test]
    fn tells_signed_efi_programs_from_unsigned_ones() {
        assert!(pe_has_signature(&pe(0x40)));
        assert!(!pe_has_signature(&pe(0)));
        assert!(!pe_has_signature(b"half-written"));
        assert!(!pe_has_signature(b""));
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("grubx64.efi"), pe(0x40)).unwrap();
        assert!(is_signed(&dir.path().join("grubx64.efi")));
        assert!(!is_signed(&dir.path().join("missing.efi")));
    }

    fn efivar(root: &Path, name: &str, value: u8) {
        let dir = root.join("sys/firmware/efi/efivars");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{name}-{GLOBAL}")), [6, 0, 0, 0, value]).unwrap();
    }

    #[test]
    fn legacy_bios_has_no_secure_boot() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(read(root.path()), State::Legacy);
        assert!(read(root.path()).status_line().1.contains("legacy BIOS"));
    }

    #[test]
    fn reads_the_firmware_variables() {
        let root = tempfile::tempdir().unwrap();
        efivar(root.path(), "SecureBoot", 0);
        efivar(root.path(), "SetupMode", 1);
        let s = read(root.path());
        assert_eq!(
            s,
            State::Uefi {
                on: Some(false),
                setup_mode: Some(true),
                own_keys: false
            }
        );
        let (mark, text, more) = s.status_line();
        assert_eq!(mark, "·");
        assert!(text.contains("Setup Mode"), "{text}");
        assert!(more.unwrap().contains("bunny secure-boot enroll"));

        efivar(root.path(), "SecureBoot", 1);
        efivar(root.path(), "SetupMode", 0);
        std::fs::create_dir_all(root.path().join("var/lib/sbctl/keys/db")).unwrap();
        std::fs::write(root.path().join("var/lib/sbctl/keys/db/db.key"), "").unwrap();
        let (mark, text, more) = read(root.path()).status_line();
        assert_eq!(
            (mark, text.as_str(), more),
            ("✓", "on, with your own keys (sbctl)", None)
        );
    }

    #[test]
    fn uefi_without_the_variable() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("sys/firmware/efi")).unwrap();
        assert!(read(root.path()).status_line().1.contains("doesn't say"));
    }
}
