//! Secure Boot: what the firmware says today. Read-only. Turning Secure Boot
//! on with bunny is planned (docs/DESIGN.md, "Secure Boot").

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
            "Turning it on with bunny is planned; the Guide's \"Secure Boot\" page says where it stands.";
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(more.unwrap().contains("planned"));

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
