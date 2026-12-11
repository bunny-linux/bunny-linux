//! `[desktop] dark = true`: apps start dark, system-wide.
//!
//! Firefox, Signal, Flatpak and libadwaita apps follow the desktop portal's
//! `color-scheme`, which nothing sets on a new system; GTK apps without the
//! portal read GTK's own settings. bunny sets the defaults both read, for
//! every user (your own settings in `~/.config` and `gsettings` still win):
//!
//! - dconf's system database, which `gsettings` falls back to: a profile
//!   (`/etc/dconf/profile/user`) that reads it, and
//!   `org/gnome/desktop/interface` `color-scheme='prefer-dark'` and
//!   `gtk-theme='Adwaita-dark'` in `/etc/dconf/db/local.d/00-bunny-dark`,
//!   then `dconf update`. The portal's Settings (xdg-desktop-portal-gtk)
//!   reads it and tells apps "dark".
//! - GTK 3 and 4: `gtk-application-prefer-dark-theme=1` in
//!   `/etc/gtk-3.0/settings.ini` and `/etc/gtk-4.0/settings.ini`.
//!
//! The packages (dconf and the portals) come through [`crate::desktop`].
//! A file of yours already there is left alone (the plan says so). Turning
//! it off removes bunny's files again.

use std::path::Path;

use anyhow::{Context, Result};

use crate::apply::Runner;

/// One file bunny writes for `dark`.
pub struct DarkFile {
    pub path: &'static str,
    pub text: &'static str,
}

pub const FILES: [DarkFile; 4] = [
    DarkFile {
        path: "etc/dconf/profile/user",
        text: "user-db:user\nsystem-db:local\n",
    },
    DarkFile {
        path: "etc/dconf/db/local.d/00-bunny-dark",
        text: "# From bunny: [desktop] dark = true in bunny.toml.\n\
               [org/gnome/desktop/interface]\n\
               color-scheme='prefer-dark'\n\
               gtk-theme='Adwaita-dark'\n",
    },
    DarkFile {
        path: "etc/gtk-3.0/settings.ini",
        text: "# From bunny: [desktop] dark = true in bunny.toml.\n\
               [Settings]\n\
               gtk-application-prefer-dark-theme=1\n",
    },
    DarkFile {
        path: "etc/gtk-4.0/settings.ini",
        text: "# From bunny: [desktop] dark = true in bunny.toml.\n\
               [Settings]\n\
               gtk-application-prefer-dark-theme=1\n",
    },
];

/// What a switch does for `dark`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Changes {
    /// bunny's files to write.
    pub write: Vec<&'static str>,
    /// bunny's files to remove (dark was turned off).
    pub remove: Vec<&'static str>,
    /// Files of yours in the way, left alone.
    pub yours: Vec<&'static str>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.write.is_empty() && self.remove.is_empty()
    }
}

/// What's left to do: with `dark`, the files that aren't bunny's yet; without
/// it, bunny's files still there.
pub fn changes(dark: bool, root: &Path) -> Changes {
    let mut out = Changes::default();
    for file in &FILES {
        let have = std::fs::read_to_string(root.join(file.path)).ok();
        let ours = have.as_deref() == Some(file.text);
        match (dark, have) {
            (true, None) => out.write.push(file.path),
            (true, Some(_)) if !ours => out.yours.push(file.path),
            (false, Some(_)) if ours => out.remove.push(file.path),
            _ => {}
        }
    }
    out
}

/// Writes or removes the files, then rebuilds dconf's database. The old
/// files aren't backed up: bunny only touches its own (a snapshot has them).
pub fn apply(changes: &Changes, root: &Path, runner: &mut dyn Runner) -> Result<Vec<String>> {
    let mut notes = Vec::new();
    if changes.is_empty() || runner.dry() {
        return Ok(notes);
    }
    for path in &changes.write {
        let text = FILES.iter().find(|f| f.path == *path).map(|f| f.text);
        let target = root.join(path);
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Couldn't create {}", dir.display()))?;
        }
        std::fs::write(&target, text.unwrap_or_default())
            .with_context(|| format!("Couldn't write {}", target.display()))?;
    }
    for path in &changes.remove {
        let target = root.join(path);
        std::fs::remove_file(&target)
            .with_context(|| format!("Couldn't remove {}", target.display()))?;
    }
    if root.join("usr/bin/dconf").exists() {
        let ok = runner.run(&["dconf".to_string(), "update".to_string()])?;
        if !ok {
            notes.push(
                "`dconf update` didn't work, so apps follow the dark setting from the next \
                 switch. Run `doas dconf update` to try now."
                    .into(),
            );
        }
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Ran(Vec<String>);
    impl Runner for Ran {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            self.0.push(cmd.join(" "));
            Ok(true)
        }
    }

    #[test]
    fn writes_the_defaults_and_takes_them_back() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("usr/bin")).unwrap();
        std::fs::write(r.join("usr/bin/dconf"), "").unwrap();
        // A settings.ini of your own is left alone.
        std::fs::create_dir_all(r.join("etc/gtk-4.0")).unwrap();
        std::fs::write(r.join("etc/gtk-4.0/settings.ini"), "[Settings]\nmine=1\n").unwrap();

        let plan = changes(true, r);
        assert_eq!(plan.write.len(), 3);
        assert_eq!(plan.yours, ["etc/gtk-4.0/settings.ini"]);
        let mut ran = Ran::default();
        apply(&plan, r, &mut ran).unwrap();
        assert_eq!(ran.0, ["dconf update"]);
        let db = std::fs::read_to_string(r.join("etc/dconf/db/local.d/00-bunny-dark")).unwrap();
        assert!(db.contains("color-scheme='prefer-dark'"));
        assert!(changes(true, r).is_empty());

        let off = changes(false, r);
        assert_eq!(off.remove.len(), 3);
        apply(&off, r, &mut Ran::default()).unwrap();
        assert!(!r.join("etc/dconf/profile/user").exists());
        assert!(r.join("etc/gtk-4.0/settings.ini").exists());
        assert!(changes(false, r).is_empty());
    }
}
