//! Config files with new versions waiting (Portage's `._cfg0000_name`).
//!
//! When a package brings a new version of a config file you've changed,
//! Portage leaves it beside yours as `._cfg0000_<name>` and says "N config
//! files … need updating"; on Gentoo you'd merge them with dispatch-conf.
//! After a switch, bunny goes through them:
//!
//! - **Files bunny manages** (doas.conf, `/etc/default/grub`, make.conf,
//!   bunny's package.use files…): bunny's version stays, since its lines are
//!   in it (a new GRUB file without them once stopped a laptop from
//!   unlocking its disk). The new copy is dropped, with a note.
//! - **Files you never changed** (the same as the package installed them,
//!   by the checksum Portage keeps): the new version is taken.
//! - **Files you changed**: you're asked, in plain words: keep yours, use
//!   the new one, or see both first. Never overwritten without asking; with
//!   `--yes` or without a terminal they're left for later.
//!
//! A replaced file goes to the switch's backup folder first, and undoing the
//! switch puts everything back.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// One file with a new version waiting.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    /// The file, like `etc/default/grub` (relative to the root).
    pub target: String,
    /// The new version, `._cfg0000_grub` beside it (full path).
    pub new: PathBuf,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// bunny writes lines into it: keep bunny's.
    Bunny,
    /// You never changed it: take the new one.
    Untouched,
    /// You changed it: ask.
    Yours,
}

/// Files and folders bunny writes into, relative to the root.
const BUNNY_MANAGES: [&str; 8] = [
    "etc/doas.conf",
    "etc/default/grub",
    "etc/portage/make.conf",
    "etc/sudoers.d/bunny",
    "etc/portage/package.use/",
    "etc/portage/package.accept_keywords/",
    "etc/portage/package.license/",
    "etc/bunny/",
];

/// `._cfg0000_name` → `name`.
fn waiting_name(file: &str) -> Option<&str> {
    let rest = file.strip_prefix("._cfg")?;
    let (digits, name) = rest.split_at_checked(4)?;
    let name = name.strip_prefix('_')?;
    (digits.chars().all(|c| c.is_ascii_digit()) && !name.is_empty()).then_some(name)
}

/// Every waiting file under `/etc`, the newest copy for each file (Portage
/// numbers them; older ones are left for dispatch-conf).
pub fn find(root: &Path) -> Vec<Waiting> {
    let mut found: std::collections::BTreeMap<String, PathBuf> = Default::default();
    let mut dirs = vec![root.join("etc")];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                dirs.push(path);
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(target_name) = waiting_name(&name) else {
                continue;
            };
            let Ok(rel_dir) = dir.strip_prefix(root) else {
                continue;
            };
            let target = rel_dir.join(target_name).to_string_lossy().to_string();
            // Same width, so the newest sorts last.
            let newer = found.get(&target).is_none_or(|old| path > *old);
            if newer {
                found.insert(target, path);
            }
        }
    }
    let recorded = recorded_checksums(root);
    found
        .into_iter()
        .map(|(target, new)| {
            let kind = if BUNNY_MANAGES
                .iter()
                .any(|m| target == m.trim_end_matches('/') || target.starts_with(m))
            {
                Kind::Bunny
            } else if recorded
                .get(&format!("/{target}"))
                .is_some_and(|sum| md5(&root.join(&target)).as_deref() == Some(sum.as_str()))
            {
                Kind::Untouched
            } else {
                Kind::Yours
            };
            Waiting { target, new, kind }
        })
        .collect()
}

/// The checksum Portage recorded for each `/etc` file a package installed
/// (`obj /etc/x <md5> <mtime>` in `/var/db/pkg/*/*/CONTENTS`).
fn recorded_checksums(root: &Path) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let Ok(categories) = std::fs::read_dir(root.join("var/db/pkg")) else {
        return out;
    };
    for category in categories.flatten() {
        let Ok(packages) = std::fs::read_dir(category.path()) else {
            continue;
        };
        for package in packages.flatten() {
            let Ok(text) = std::fs::read_to_string(package.path().join("CONTENTS")) else {
                continue;
            };
            for line in text.lines() {
                let Some(rest) = line.strip_prefix("obj /etc/") else {
                    continue;
                };
                // Paths can have spaces; the checksum and time are the last
                // two words.
                let mut words: Vec<&str> = rest.rsplitn(3, ' ').collect();
                if words.len() == 3 {
                    words.reverse();
                    out.insert(format!("/etc/{}", words[0]), words[1].to_string());
                }
            }
        }
    }
    out
}

/// A file's MD5 checksum, as Portage records them.
fn md5(path: &Path) -> Option<String> {
    let out = std::process::Command::new("md5sum")
        .arg(path)
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_string()
    })
}

/// Takes the new version: the current file goes to `backup` first.
pub fn use_new(w: &Waiting, root: &Path, backup: &Path) -> Result<()> {
    let target = root.join(&w.target);
    if target.exists() {
        let saved = backup.join("config-updates").join(&w.target);
        if let Some(dir) = saved.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::copy(&target, &saved)
            .with_context(|| format!("Couldn't back up {}", target.display()))?;
    }
    std::fs::rename(&w.new, &target)
        .with_context(|| format!("Couldn't put the new {} in place", target.display()))
}

/// Keeps the current file: drops the new copy.
pub fn keep(w: &Waiting) -> Result<()> {
    std::fs::remove_file(&w.new).with_context(|| format!("Couldn't remove {}", w.new.display()))
}

/// Handles the ones that need no question (bunny's files, files you never
/// changed); returns what it did, for the summary, and leaves yours.
pub fn settle(waiting: &[Waiting], root: &Path, backup: &Path) -> Result<Vec<String>> {
    let mut notes = Vec::new();
    for w in waiting {
        match w.kind {
            Kind::Bunny => {
                keep(w)?;
                notes.push(format!(
                    "A package brought a new /{}; bunny kept its own, since bunny's lines \
                     are in it.",
                    w.target
                ));
            }
            Kind::Untouched => {
                use_new(w, root, backup)?;
                notes.push(format!(
                    "Took the new /{} from its package (you hadn't changed the old one).",
                    w.target
                ));
            }
            Kind::Yours => {}
        }
    }
    Ok(notes)
}

/// The two versions side by side (`diff -u`), for "show me both".
pub fn both(w: &Waiting, root: &Path) -> String {
    let out = std::process::Command::new("diff")
        .arg("-u")
        .arg(root.join(&w.target))
        .arg(&w.new)
        .output();
    match out {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => "(diff isn't available to show them)".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, text: &str) {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn knows_portage_s_names() {
        assert_eq!(waiting_name("._cfg0000_grub"), Some("grub"));
        assert_eq!(waiting_name("._cfg0012_my file.conf"), Some("my file.conf"));
        assert_eq!(waiting_name("._cfg00_grub"), None);
        assert_eq!(waiting_name("grub"), None);
        assert_eq!(waiting_name("._cfg0000_"), None);
    }

    #[test]
    fn sorts_bunny_s_untouched_and_yours_and_settles_the_first_two() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        // bunny's: GRUB's defaults.
        write(
            r,
            "etc/default/grub",
            "GRUB_CMDLINE_LINUX=\"rd.luks.uuid=x\"\n",
        );
        write(r, "etc/default/._cfg0000_grub", "GRUB_CMDLINE_LINUX=\"\"\n");
        // Untouched: the same as the package installed it.
        write(r, "etc/conf.d/foo", "a=1\n");
        write(r, "etc/conf.d/._cfg0000_foo", "a=1\nb=2\n");
        // Yours: changed since.
        write(r, "etc/ssh/sshd_config", "PermitRootLogin no\n");
        write(
            r,
            "etc/ssh/._cfg0000_sshd_config",
            "PermitRootLogin prohibit-password\n",
        );
        write(
            r,
            "etc/ssh/._cfg0001_sshd_config",
            "PermitRootLogin prohibit-password\n#\n",
        );
        let foo_sum = md5(&r.join("etc/conf.d/foo")).unwrap();
        write(
            r,
            "var/db/pkg/app-misc/foo-1/CONTENTS",
            &format!(
                "dir /etc/conf.d\nobj /etc/conf.d/foo {foo_sum} 1700000000\n\
                 obj /etc/ssh/sshd_config 00000000000000000000000000000000 1700000000\n"
            ),
        );
        let found = find(r);
        let kinds: Vec<(&str, Kind)> = found.iter().map(|w| (w.target.as_str(), w.kind)).collect();
        assert_eq!(
            kinds,
            [
                ("etc/conf.d/foo", Kind::Untouched),
                ("etc/default/grub", Kind::Bunny),
                ("etc/ssh/sshd_config", Kind::Yours),
            ]
        );
        // The newest copy of sshd_config.
        assert!(found[2].new.ends_with("._cfg0001_sshd_config"));

        let backup = r.join("backup");
        let notes = settle(&found, r, &backup).unwrap();
        assert_eq!(notes.len(), 2);
        assert_eq!(
            std::fs::read_to_string(r.join("etc/default/grub")).unwrap(),
            "GRUB_CMDLINE_LINUX=\"rd.luks.uuid=x\"\n"
        );
        assert!(!r.join("etc/default/._cfg0000_grub").exists());
        assert_eq!(
            std::fs::read_to_string(r.join("etc/conf.d/foo")).unwrap(),
            "a=1\nb=2\n"
        );
        assert_eq!(
            std::fs::read_to_string(backup.join("config-updates/etc/conf.d/foo")).unwrap(),
            "a=1\n"
        );
        // Yours are left for the question.
        assert!(r.join("etc/ssh/._cfg0001_sshd_config").exists());
        let left = find(r);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].kind, Kind::Yours);
        assert!(both(&left[0], r).contains("+PermitRootLogin prohibit-password"));
        keep(&left[0]).unwrap();
        assert!(!r.join("etc/ssh/._cfg0001_sshd_config").exists());
    }
}
