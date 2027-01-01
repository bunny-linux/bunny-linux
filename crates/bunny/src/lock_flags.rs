//! The USE flags in `bunny.lock`: what each installed package was really
//! built with.
//!
//! `bunny.toml` has the flags *you* set. Most of the others come from
//! Gentoo's profile, or from the package itself, and those are written down
//! nowhere. Without them, two computers with the same versions look the same
//! even when their programs were built differently.
//!
//! The lock only *notes* these flags. Unlike the versions, it doesn't hold
//! them: the config, the host file and the profile decide them.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use crate::lock::Lock;
use crate::progress::{wrap, MESSAGE_WIDTH};

/// A package at the locked version, built with other flags than the lock has.
#[derive(Debug, Clone, PartialEq)]
pub struct OtherFlags {
    /// The package, as the lock names it (`cat/name` or `cat/name:slot`).
    pub package: String,
    /// On in this system's package, not in the lock's.
    pub only_here: Vec<String>,
    /// On in the lock's package, not in this system's.
    pub only_locked: Vec<String>,
}

impl OtherFlags {
    /// The change as Gentoo writes flags: `app-misc/tmux: +utempter -systemd`.
    pub fn as_change(&self) -> String {
        let on = self.only_here.iter().map(|f| format!("+{f}"));
        let off = self.only_locked.iter().map(|f| format!("-{f}"));
        let flags: Vec<String> = on.chain(off).collect();
        format!("{}: {}", self.package, flags.join(" "))
    }
}

/// The flags an installed package was built with, from its folder in
/// `/var/db/pkg`: the ones that are on, sorted, with spaces between. Empty
/// when it has flags and all are off; `None` when it has no flags at all.
///
/// Portage's `USE` file also lists what every package gets (`amd64`,
/// `kernel_linux`), so only the package's own flags (`IUSE`) count.
pub fn built_with(package: &Path) -> Option<String> {
    let iuse = std::fs::read_to_string(package.join("IUSE")).ok()?;
    let own: BTreeSet<&str> = iuse
        .split_whitespace()
        .map(|flag| flag.trim_start_matches(['+', '-']))
        .collect();
    if own.is_empty() {
        return None;
    }
    let used = std::fs::read_to_string(package.join("USE")).unwrap_or_default();
    let on: BTreeSet<&str> = used
        .split_whitespace()
        .filter(|flag| own.contains(flag))
        .collect();
    Some(on.into_iter().collect::<Vec<_>>().join(" "))
}

/// Packages with the same version in both, built with other flags. A package
/// whose version moved is left out: that difference is already shown, and a
/// new version often comes with other flags. So is one that either side has
/// no flags for, as in a lock written by an older bunny.
pub fn differences(locked: &Lock, now: &Lock) -> Vec<OtherFlags> {
    let mut found = Vec::new();
    for (package, locked_flags) in &locked.use_flags {
        let Some(flags) = now.use_flags.get(package) else {
            continue;
        };
        if locked.packages.get(package) != now.packages.get(package) {
            continue;
        }
        let in_lock: BTreeSet<&str> = locked_flags.split_whitespace().collect();
        let here: BTreeSet<&str> = flags.split_whitespace().collect();
        if in_lock != here {
            let names = |flags: &BTreeSet<&str>, others: &BTreeSet<&str>| {
                flags.difference(others).map(|f| f.to_string()).collect()
            };
            found.push(OtherFlags {
                package: package.clone(),
                only_here: names(&here, &in_lock),
                only_locked: names(&in_lock, &here),
            });
        }
    }
    found
}

/// Writes this system's flags into the lock, for every package at the locked
/// version. Versions and package trees stay as the lock has them.
pub fn note(locked: &mut Lock, now: &Lock) {
    for (package, flags) in &now.use_flags {
        if locked.packages.contains_key(package)
            && locked.packages.get(package) == now.packages.get(package)
        {
            locked.use_flags.insert(package.clone(), flags.clone());
        }
    }
}

/// The part of `bunny diff` and `bunny plan` about flags: the first `show`
/// packages, then what it means. Another computer's lock can differ in
/// hundreds, so `plan` shows a few and points to `diff`.
pub fn render(flags: &[OtherFlags], show: usize) -> String {
    let mut out = String::from("Same versions, built with other USE flags (bunny.lock)\n");
    for package in flags.iter().take(show) {
        let _ = writeln!(out, "  {}", package.package);
        for (side, names) in [
            ("system only", &package.only_here),
            ("lock only", &package.only_locked),
        ] {
            if !names.is_empty() {
                let first = format!("    {side:<11}   ");
                let under = " ".repeat(first.len());
                let _ = writeln!(
                    out,
                    "{}",
                    wrap(&names.join(" "), &first, &under, MESSAGE_WIDTH)
                );
            }
        }
    }
    if flags.len() > show {
        let _ = writeln!(
            out,
            "  … and {} more: `bunny diff` lists them all.",
            flags.len() - show
        );
    }
    let what_it_means = "bunny.lock notes these flags, it doesn't hold them: your config, this \
                         computer's host file and Gentoo's profile decide them. The next `bunny \
                         switch` (or `bunny lock`) notes the ones this system has.";
    let _ = writeln!(out, "{}", wrap(what_it_means, "  ", "  ", MESSAGE_WIDTH));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn package(iuse: &str, used: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("IUSE"), iuse).unwrap();
        std::fs::write(dir.path().join("USE"), used).unwrap();
        dir
    }

    fn lock(packages: &[(&str, &str, Option<&str>)]) -> Lock {
        let mut lock = Lock {
            version: 1,
            ..Lock::default()
        };
        for (name, version, flags) in packages {
            lock.packages.insert(name.to_string(), version.to_string());
            if let Some(flags) = flags {
                lock.use_flags.insert(name.to_string(), flags.to_string());
            }
        }
        lock
    }

    #[test]
    fn keeps_the_packages_own_flags_that_are_on() {
        let tmux = package(
            "+utempter -selinux systemd vim-syntax\n",
            "amd64 elibc_glibc kernel_linux vim-syntax utempter\n",
        );
        assert_eq!(
            built_with(tmux.path()).as_deref(),
            Some("utempter vim-syntax")
        );
    }

    #[test]
    fn all_flags_off_is_not_the_same_as_no_flags() {
        let all_off = package("debug\n", "amd64 kernel_linux\n");
        assert_eq!(built_with(all_off.path()).as_deref(), Some(""));
        // Portage writes no IUSE file for a package without flags.
        let none = tempfile::tempdir().unwrap();
        std::fs::write(none.path().join("USE"), "amd64\n").unwrap();
        assert_eq!(built_with(none.path()), None);
    }

    #[test]
    fn finds_a_package_built_differently() {
        let locked = lock(&[
            ("app-misc/tmux", "3.6a", Some("systemd vim-syntax")),
            ("app-editors/nano", "8.7", Some("ncurses")),
        ]);
        let now = lock(&[
            ("app-misc/tmux", "3.6a", Some("utempter vim-syntax")),
            ("app-editors/nano", "8.7", Some("ncurses")),
        ]);
        let found = differences(&locked, &now);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].as_change(), "app-misc/tmux: +utempter -systemd");
    }

    #[test]
    fn leaves_out_moved_versions_and_flags_nobody_noted() {
        let locked = lock(&[
            ("app-misc/tmux", "3.6a", Some("systemd")),
            ("app-editors/nano", "8.7", None),
        ]);
        let now = lock(&[
            ("app-misc/tmux", "3.7", Some("utempter")),
            ("app-editors/nano", "8.7", Some("ncurses")),
        ]);
        assert_eq!(differences(&locked, &now), []);
    }

    #[test]
    fn says_which_side_each_flag_is_on() {
        let one = OtherFlags {
            package: "app-misc/tmux".into(),
            only_here: vec!["utempter".into()],
            only_locked: vec!["systemd".into()],
        };
        assert_eq!(
            render(std::slice::from_ref(&one), usize::MAX),
            "Same versions, built with other USE flags (bunny.lock)\n  \
             app-misc/tmux\n    \
             system only   utempter\n    \
             lock only     systemd\n  \
             bunny.lock notes these flags, it doesn't hold them: your config, this\n  \
             computer's host file and Gentoo's profile decide them. The next `bunny switch`\n  \
             (or `bunny lock`) notes the ones this system has.\n"
        );
    }

    #[test]
    fn a_long_list_is_cut_for_the_plan_and_fits_the_console() {
        let flags: BTreeMap<usize, String> =
            (0..40).map(|n| (n, format!("cpu_flag_{n}"))).collect();
        let many: Vec<OtherFlags> = (0..12)
            .map(|n| OtherFlags {
                package: format!("media-libs/lib{n}"),
                only_here: flags.values().cloned().collect(),
                only_locked: vec![],
            })
            .collect();
        let text = render(&many, 5);
        assert!(text.contains("media-libs/lib4\n"), "{text}");
        assert!(!text.contains("media-libs/lib5\n"), "{text}");
        assert!(
            text.contains("  … and 7 more: `bunny diff` lists them all.\n"),
            "{text}"
        );
        assert!(!text.contains("lock only"), "{text}");
        assert!(text.lines().all(|l| l.chars().count() <= 80), "{text}");
    }
}
