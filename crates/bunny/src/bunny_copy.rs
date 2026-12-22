//! The copy of bunny that `bunny install` puts in `/usr/local/bin`, so the
//! new system has bunny before its first switch. That switch installs bunny
//! as a package (`app-admin/bunny-bin`, or `app-admin/bunny` when compiling
//! everything), in `/usr/bin`. `/usr/local/bin` comes first on the `PATH`, so
//! the old copy would keep running, and `bunny update` would never update
//! it: once the package's bunny is there, the copy goes (backed up first).

use anyhow::{Context, Result};
use std::path::Path;

/// The installer's copy, relative to the root.
pub const COPY: &str = "usr/local/bin/bunny";
/// Where bunny's packages put it.
pub const PACKAGED: &str = "usr/bin/bunny";
/// Only on the VM tests' machines (`tools/test-prs.sh` makes it): the bunny
/// being tested is the installer's copy, so it stays, even next to the
/// package. Without this, the first switch on a test install swaps in the
/// last released bunny, and every later check tests the release instead.
/// `bunny install` carries it onto the new system. Nothing else makes it.
pub const TEST_BUILD: &str = "etc/bunny-test-build";

/// Whether this system keeps the installer's copy for the VM tests.
pub fn test_build(root: &Path) -> bool {
    root.join(TEST_BUILD).is_file()
}

/// Whether the copy is there.
pub fn present(root: &Path) -> bool {
    root.join(COPY).is_file()
}

/// Whether the copy should go in this switch: it's there, and bunny's
/// package is installed or about to be (`adding`: the packages the switch
/// installs).
pub fn goes(root: &Path, adding: &[String]) -> bool {
    !test_build(root)
        && present(root)
        && (crate::portage::bunny_itself(root).is_some()
            || adding
                .iter()
                .any(|a| crate::portage::BUNNY_PACKAGES.contains(&a.as_str())))
}

/// On a VM test's install (`TEST_BUILD`), the package's file gets the tested
/// bunny too: `doas` and kernel hooks look in /usr/bin before /usr/local/bin,
/// so a released bunny there would answer instead of the one being tested.
fn keep_tested(root: &Path) -> Result<()> {
    let (copy, packaged) = (root.join(COPY), root.join(PACKAGED));
    if !copy.is_file() || !packaged.is_file() {
        return Ok(());
    }
    if std::fs::read(&copy)? == std::fs::read(&packaged)? {
        return Ok(());
    }
    std::fs::copy(&copy, &packaged)
        .with_context(|| format!("Couldn't put the tested bunny at /{PACKAGED}"))?;
    Ok(())
}

/// Takes the copy away once the package's bunny is in place, keeping it in
/// `backup`. `Ok(None)` when the package's bunny isn't there (the copy then
/// stays: it's still the only bunny).
pub fn remove(root: &Path, backup: &Path) -> Result<Option<String>> {
    if test_build(root) {
        keep_tested(root)?;
        return Ok(None);
    }
    if !present(root) || !root.join(PACKAGED).is_file() {
        return Ok(None);
    }
    let saved = backup.join(COPY);
    if let Some(dir) = saved.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::copy(root.join(COPY), &saved).with_context(|| format!("Couldn't back up /{COPY}"))?;
    std::fs::remove_file(root.join(COPY)).with_context(|| format!("Couldn't remove /{COPY}"))?;
    Ok(Some(format!(
        "Removed the installer's copy of bunny (/{COPY}): bunny now runs from its package \
         (/{PACKAGED}), and `bunny update` keeps it up to date."
    )))
}

/// The fix `bunny status` shows under its note, on a line of its own.
pub const FIX_COMMAND: &str = "bunny add app-admin/bunny-bin";

/// For `bunny status`: the copy is the only bunny, so updates never reach it.
/// The command to fix it ([`FIX_COMMAND`]) goes on the line after.
pub fn status_note(root: &Path) -> Option<String> {
    (present(root) && crate::portage::bunny_itself(root).is_none()).then(|| {
        format!(
            "bunny isn't a package on this system (it's the installer's copy in /{COPY}), so \
             `bunny update` doesn't update it. The switch this starts installs the package \
             and removes the old copy (or add app-admin/bunny instead, to compile it):"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_with(copy: bool, package: Option<&str>) -> tempfile::TempDir {
        let r = tempfile::tempdir().unwrap();
        if copy {
            std::fs::create_dir_all(r.path().join("usr/local/bin")).unwrap();
            std::fs::write(r.path().join(COPY), "old").unwrap();
        }
        if let Some(p) = package {
            std::fs::create_dir_all(r.path().join("usr/bin")).unwrap();
            std::fs::write(r.path().join(PACKAGED), "new").unwrap();
            std::fs::create_dir_all(r.path().join(format!("var/db/pkg/app-admin/{p}-0.2.0")))
                .unwrap();
        }
        r
    }

    #[test]
    fn the_copy_goes_when_the_package_is_there_or_coming() {
        let fresh = root_with(true, None);
        assert!(!goes(fresh.path(), &[]));
        assert!(goes(fresh.path(), &["app-admin/bunny-bin".into()]));
        assert!(goes(fresh.path(), &["app-admin/bunny".into()]));
        assert!(status_note(fresh.path())
            .unwrap()
            .ends_with("(or add app-admin/bunny instead, to compile it):"));
        assert_eq!(FIX_COMMAND, "bunny add app-admin/bunny-bin");
        let packaged = root_with(true, Some("bunny-bin"));
        assert!(goes(packaged.path(), &[]));
        assert!(status_note(packaged.path()).is_none());
        assert!(!goes(root_with(false, Some("bunny")).path(), &[]));
    }

    #[test]
    fn a_test_build_keeps_the_copy_next_to_the_package() {
        let packaged = root_with(true, Some("bunny-bin"));
        std::fs::create_dir_all(packaged.path().join("etc")).unwrap();
        std::fs::write(packaged.path().join(TEST_BUILD), "").unwrap();
        assert!(!goes(packaged.path(), &["app-admin/bunny-bin".into()]));
        let backup = tempfile::tempdir().unwrap();
        assert_eq!(remove(packaged.path(), backup.path()).unwrap(), None);
        assert!(present(packaged.path()), "the tested bunny stays");
        assert_eq!(
            std::fs::read(packaged.path().join(PACKAGED)).unwrap(),
            std::fs::read(packaged.path().join(COPY)).unwrap(),
            "the package's file is the tested bunny too"
        );
        assert!(status_note(packaged.path()).is_none());
    }

    #[test]
    fn removes_it_only_once_the_package_s_bunny_is_there_and_keeps_a_copy() {
        let fresh = root_with(true, None);
        let backup = tempfile::tempdir().unwrap();
        assert_eq!(remove(fresh.path(), backup.path()).unwrap(), None);
        assert!(present(fresh.path()), "still the only bunny");
        let packaged = root_with(true, Some("bunny-bin"));
        let note = remove(packaged.path(), backup.path()).unwrap().unwrap();
        assert!(note.contains("/usr/bin/bunny"), "{note}");
        assert!(!present(packaged.path()));
        assert_eq!(
            std::fs::read_to_string(backup.path().join(COPY)).unwrap(),
            "old"
        );
    }
}
