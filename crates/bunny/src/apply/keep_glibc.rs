//! Keeps the glibc you have when Gentoo's package list is behind it.
//!
//! glibc is the library nearly every program needs, and it refuses to go
//! back to an older version (programs built for the newer one would stop
//! working). Gentoo makes its package list once a day, but its prebuilt
//! packages many times a day, and Portage goes by what each of the two says.
//! On December 30, 2026 the prebuilt packages brought glibc 2.44-r7 in while
//! the list still called it a testing version. The next switch then planned
//! to go back to 2.43-r8, and stopped there: a fresh install came up without
//! the programs in its config (roadmap, fix 58).
//!
//! So while the list calls the installed glibc a testing version, bunny
//! accepts exactly that version, in a file of its own. Once the list has
//! caught up, the next switch takes the file away.

use std::path::Path;

use anyhow::Result;

use super::package_use::write_keywords_file;

const GLIBC: &str = "sys-libs/glibc";
/// bunny's file for this, in /etc/portage/package.accept_keywords.
const FILE: &str = "zz-bunny-glibc";
/// What Gentoo's package list says about each version.
const LIST: &str = "var/db/repos/gentoo/metadata/md5-cache";
const TESTING: &str = "~amd64";

/// Writes the file, or removes it when it isn't needed. Returns what to
/// tell the user, only when the file wasn't there before.
pub(super) fn keep(root: &Path) -> Result<Option<String>> {
    let version = testing_version(root);
    let text = version.as_ref().map(|v| {
        format!(
            "# Managed by bunny. glibc can't go back to an older version, so the one you\n\
             # have stays while Gentoo's package list still calls it a testing version.\n\
             ={GLIBC}-{v} {TESTING}\n"
        )
    });
    let changed = write_keywords_file(root, FILE, text)?;
    Ok(version.filter(|_| changed).map(|v| {
        format!(
            "Gentoo's package list still calls your glibc ({v}) a testing version. \
             bunny keeps it, because glibc can't go back to an older one."
        )
    }))
}

/// The installed glibc's version, if the package list calls it testing.
fn testing_version(root: &Path) -> Option<String> {
    let (_slot, version) = crate::lock_hold::installed(root, GLIBC).pop()?;
    let entry = root.join(LIST).join(format!("{GLIBC}-{version}"));
    let entry = std::fs::read_to_string(entry).ok()?;
    let keywords = entry.lines().find_map(|l| l.strip_prefix("KEYWORDS="))?;
    keywords
        .split_whitespace()
        .any(|k| k == TESTING)
        .then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// glibc 2.44-r7 installed, and what the package list says about it.
    fn system(keywords: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        put(root.path(), "var/db/pkg/sys-libs/glibc-2.44-r7/SLOT", "2.2");
        says(root.path(), keywords);
        root
    }

    fn says(root: &Path, keywords: &str) {
        put(
            root,
            "var/db/repos/gentoo/metadata/md5-cache/sys-libs/glibc-2.44-r7",
            &format!("EAPI=8\nKEYWORDS={keywords}\nSLOT=2.2\n"),
        );
    }

    fn file(root: &Path) -> Option<String> {
        let path = root.join("etc/portage/package.accept_keywords/zz-bunny-glibc");
        std::fs::read_to_string(path).ok()
    }

    #[test]
    fn a_glibc_the_list_calls_testing_is_kept_and_said_once() {
        let root = system("~alpha ~amd64 arm64");
        let note = keep(root.path()).unwrap().unwrap();
        assert!(note.contains("2.44-r7"), "{note}");
        let text = file(root.path()).unwrap();
        assert!(
            text.ends_with("\n=sys-libs/glibc-2.44-r7 ~amd64\n"),
            "{text}"
        );
        // The next switch says nothing new, and the file stays.
        assert_eq!(keep(root.path()).unwrap(), None);
        assert!(file(root.path()).is_some());
    }

    #[test]
    fn once_the_list_has_caught_up_the_file_goes() {
        let root = system("~amd64");
        keep(root.path()).unwrap();
        says(root.path(), "~alpha amd64 ~arm");
        assert_eq!(keep(root.path()).unwrap(), None);
        assert_eq!(file(root.path()), None);
    }

    #[test]
    fn a_glibc_the_list_doesnt_know_is_left_to_portage() {
        let root = tempfile::tempdir().unwrap();
        put(root.path(), "var/db/pkg/sys-libs/glibc-2.44-r7/SLOT", "2.2");
        assert_eq!(keep(root.path()).unwrap(), None);
        assert_eq!(file(root.path()), None);
    }

    #[test]
    fn your_own_single_file_is_kept() {
        let root = system("~amd64");
        put(
            root.path(),
            "etc/portage/package.accept_keywords",
            "app-misc/tmux ~amd64\n",
        );
        keep(root.path()).unwrap();
        let yours = root
            .path()
            .join("etc/portage/package.accept_keywords/00-yours");
        assert_eq!(
            std::fs::read_to_string(yours).unwrap(),
            "app-misc/tmux ~amd64\n"
        );
        assert!(file(root.path()).is_some());
    }
}
