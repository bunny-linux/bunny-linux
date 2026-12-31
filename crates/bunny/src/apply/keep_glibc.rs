//! Never takes glibc back to an older version.
//!
//! glibc is the library nearly every program needs, and it refuses to go
//! back (programs built for the newer one would stop working). Portage can
//! still plan it: Gentoo's prebuilt packages are often newer than the package
//! list on your computer, and one of them can bring a newer glibc along. The
//! next switch then goes by the list, wants the older glibc, and stops. That
//! happened on December 30, 2026 (roadmap, fix 58), twice: with a list that
//! still called the new glibc a testing version, and with one that didn't
//! have it at all.
//!
//! So bunny masks every glibc older than the installed one. Newer ones are
//! left to the lock and to `bunny update`.

use std::path::Path;

use anyhow::{Context, Result};

const GLIBC: &str = "sys-libs/glibc";
/// bunny's file for this. Every switch writes it again.
const FILE: &str = "etc/portage/package.mask/zz-bunny-glibc";

/// Masks what's older than the installed glibc.
pub(super) fn keep(root: &Path) -> Result<()> {
    let Some((_slot, version)) = crate::lock_hold::installed(root, GLIBC).pop() else {
        return Ok(());
    };
    let path = root.join(FILE);
    let dir = path.parent().expect("the file is in a folder");
    // A single file in the folder's place is yours; the version pins ask
    // about it (`lock::write_pins`).
    if dir.is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    let text = format!(
        "# Managed by bunny. glibc can't go back to an older version, so nothing\n\
         # older than the one you have is ever installed.\n\
         <{GLIBC}-{version}\n"
    );
    crate::atomic::write(&path, text).context("Couldn't write package.mask")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(root: &Path, version: &str) {
        let dir = root.join(format!("var/db/pkg/sys-libs/glibc-{version}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SLOT"), "2.2").unwrap();
    }

    fn mask(root: &Path) -> Option<String> {
        std::fs::read_to_string(root.join(FILE)).ok()
    }

    #[test]
    fn nothing_older_than_the_installed_glibc_comes_in() {
        let root = tempfile::tempdir().unwrap();
        installed(root.path(), "2.43-r8");
        keep(root.path()).unwrap();
        let text = mask(root.path()).unwrap();
        assert!(text.ends_with("\n<sys-libs/glibc-2.43-r8\n"), "{text}");
        // After an update, the next switch goes by the new one.
        std::fs::remove_dir_all(root.path().join("var/db/pkg/sys-libs/glibc-2.43-r8")).unwrap();
        installed(root.path(), "2.44-r7");
        keep(root.path()).unwrap();
        let text = mask(root.path()).unwrap();
        assert!(text.ends_with("\n<sys-libs/glibc-2.44-r7\n"), "{text}");
        assert!(!text.contains("2.43"), "{text}");
    }

    #[test]
    fn no_glibc_no_file() {
        let root = tempfile::tempdir().unwrap();
        keep(root.path()).unwrap();
        assert_eq!(mask(root.path()), None);
    }

    #[test]
    fn your_own_single_file_is_left_alone() {
        let root = tempfile::tempdir().unwrap();
        installed(root.path(), "2.44-r7");
        std::fs::create_dir_all(root.path().join("etc/portage")).unwrap();
        let yours = root.path().join("etc/portage/package.mask");
        std::fs::write(&yours, "app-misc/tmux\n").unwrap();
        keep(root.path()).unwrap();
        assert_eq!(std::fs::read_to_string(yours).unwrap(), "app-misc/tmux\n");
    }
}
