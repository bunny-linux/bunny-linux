//! `[boot] splash = true`: the boot animation (Plymouth).
//!
//! Instead of the kernel's and OpenRC's text, the computer shows black, the
//! logo and a thin progress line while it starts, asks for the disk password
//! inside the same screen (a row of dots under the logo), and shows the logo
//! with a small spinner and "Restarting…" / "Shutting down…" when it stops.
//! Esc shows the text underneath at any point. The look is DESIGN.md's "Boot
//! experience" (December 5).
//!
//! What it takes, all added by bunny as if written in the config:
//!
//! - **Packages:** `sys-boot/plymouth`, and `sys-boot/plymouth-openrc-plugin`,
//!   which lets OpenRC tell Plymouth how far start-up is and show the
//!   shut-down screen. Plymouth gets `-gtk` (its X11 preview window would
//!   pull in GTK) and `pango` (the text under the logo). The plugin only
//!   has testing versions in Gentoo, so it's accepted as `~amd64`.
//! - **Kernel options:** `quiet splash loglevel=3 vt.global_cursor_default=0`
//!   ([`KERNEL_OPTIONS`]): no kernel text, Plymouth on, no blinking cursor
//!   in the hand-offs. They go through `[boot] kernel_options`
//!   ([`crate::config::Config::parse`] adds them), so GRUB and Limine both
//!   get them, and they go away when splash is turned off.
//! - **The theme:** `/usr/share/plymouth/themes/bunny`, a two-step theme (no
//!   scripts: images plus a progress value). Its images are drawn by
//!   `tools/plymouth-theme.py`.
//! - **Plymouth's setting:** `Theme=bunny` under `[Daemon]` in
//!   `/etc/plymouth/plymouthd.conf` (what `plymouth-set-default-theme`
//!   does, done here so it works against `--root`).
//! - **The startup image:** `add_dracutmodules+=" plymouth "` in
//!   `/etc/dracut.conf.d/bunny-splash.conf`, then the startup images are
//!   rebuilt, so the animation shows from the first second and asks for the
//!   disk password.
//!
//! Turning it off takes bunny's files and the theme line away again and
//! rebuilds the startup images; the packages go like any other.

use std::path::Path;

use anyhow::{Context, Result};

/// Packages the boot animation needs.
pub const PACKAGES: &[&str] = &["sys-boot/plymouth", "sys-boot/plymouth-openrc-plugin"];

/// Plymouth's flags: no GTK (only its X11 preview uses it), Pango for text.
pub const USE_FLAGS: &[(&str, &[&str])] = &[("sys-boot/plymouth", &["-gtk", "pango"])];

/// Gentoo only has testing versions of Plymouth's OpenRC plugin (found by
/// the VM test: without this, the switch stops to ask).
pub const KEYWORDS: &[(&str, &[&str])] = &[("sys-boot/plymouth-openrc-plugin", &["~amd64"])];

/// Start-up options for the kernel: quiet text, Plymouth on, no cursor.
pub const KERNEL_OPTIONS: &[&str] = &[
    "quiet",
    "splash",
    "loglevel=3",
    "vt.global_cursor_default=0",
];

/// The theme's folder, relative to the root.
pub const THEME_DIR: &str = "usr/share/plymouth/themes/bunny";
/// Its name in Plymouth's setting.
pub const THEME: &str = "bunny";
/// Plymouth's own setting file.
pub const PLYMOUTHD_CONF: &str = "etc/plymouth/plymouthd.conf";
/// dracut's setting from bunny: Plymouth in the startup image.
pub const DRACUT_CONF: &str = "etc/dracut.conf.d/bunny-splash.conf";
pub const DRACUT_TEXT: &str = "# From bunny: [boot] splash = true in bunny.toml.\n\
# Plymouth in the startup image, so the boot animation shows from the\n\
# first second and asks for the disk password.\n\
add_dracutmodules+=\" plymouth \"\n";

/// The theme's files: its description and its images.
pub const THEME_FILES: &[(&str, &[u8])] = &[
    ("bunny.plymouth", include_bytes!("splash/bunny.plymouth")),
    (
        "header-image.png",
        include_bytes!("splash/theme/header-image.png"),
    ),
    ("box.png", include_bytes!("splash/theme/box.png")),
    ("entry.png", include_bytes!("splash/theme/entry.png")),
    ("lock.png", include_bytes!("splash/theme/lock.png")),
    ("bullet.png", include_bytes!("splash/theme/bullet.png")),
    (
        "watermark.png",
        include_bytes!("splash/theme/watermark.png"),
    ),
    (
        "throbber-0001.png",
        include_bytes!("splash/theme/throbber-0001.png"),
    ),
    (
        "throbber-0002.png",
        include_bytes!("splash/theme/throbber-0002.png"),
    ),
    (
        "throbber-0003.png",
        include_bytes!("splash/theme/throbber-0003.png"),
    ),
    (
        "throbber-0004.png",
        include_bytes!("splash/theme/throbber-0004.png"),
    ),
    (
        "throbber-0005.png",
        include_bytes!("splash/theme/throbber-0005.png"),
    ),
    (
        "throbber-0006.png",
        include_bytes!("splash/theme/throbber-0006.png"),
    ),
    (
        "throbber-0007.png",
        include_bytes!("splash/theme/throbber-0007.png"),
    ),
    (
        "throbber-0008.png",
        include_bytes!("splash/theme/throbber-0008.png"),
    ),
    (
        "throbber-0009.png",
        include_bytes!("splash/theme/throbber-0009.png"),
    ),
    (
        "throbber-0010.png",
        include_bytes!("splash/theme/throbber-0010.png"),
    ),
    (
        "throbber-0011.png",
        include_bytes!("splash/theme/throbber-0011.png"),
    ),
    (
        "throbber-0012.png",
        include_bytes!("splash/theme/throbber-0012.png"),
    ),
];

/// What a switch does for the boot animation.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Changes {
    /// Write the theme (missing or out of date).
    pub theme: bool,
    /// Write the dracut setting.
    pub dracut: bool,
    /// Set `Theme=bunny` in plymouthd.conf.
    pub set_theme: bool,
    /// Turned off: remove bunny's theme, dracut setting and theme line.
    pub remove: bool,
    /// The theme Plymouth is set to now, when it's another one (yours):
    /// it's replaced, and the plan says so.
    pub replaces: Option<String>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        !self.theme && !self.dracut && !self.set_theme && !self.remove
    }

    /// The startup image has to be rebuilt to pick this up.
    pub fn rebuilds_image(&self) -> bool {
        !self.is_empty()
    }
}

/// `Theme=` under `[Daemon]` in plymouthd.conf, if set.
pub fn current_theme(text: &str) -> Option<String> {
    let mut in_daemon = false;
    let mut found = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_daemon = line.eq_ignore_ascii_case("[daemon]");
            continue;
        }
        if !in_daemon {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim() == "Theme" {
                found = Some(value.trim().to_string());
            }
        }
    }
    found
}

/// plymouthd.conf with `Theme=` under `[Daemon]` set to `theme`, or taken
/// out with `None`. Everything else (comments, other settings) is kept.
pub fn with_theme(text: &str, theme: Option<&str>) -> String {
    let mut out = String::new();
    let mut in_daemon = false;
    let mut had_daemon = false;
    let mut done = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if in_daemon && !done {
                if let Some(t) = theme {
                    out.push_str(&format!("Theme={t}\n"));
                }
                done = true;
            }
            in_daemon = trimmed.eq_ignore_ascii_case("[daemon]");
            had_daemon |= in_daemon;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let is_theme = in_daemon
            && trimmed
                .split_once('=')
                .is_some_and(|(k, _)| k.trim() == "Theme");
        if is_theme {
            if !done {
                if let Some(t) = theme {
                    out.push_str(&format!("Theme={t}\n"));
                }
                done = true;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if !done {
        if let Some(t) = theme {
            if !had_daemon {
                if !out.is_empty() && !out.ends_with("\n\n") {
                    out.push('\n');
                }
                out.push_str("[Daemon]\n");
            }
            out.push_str(&format!("Theme={t}\n"));
        }
    }
    out
}

fn theme_written(root: &Path) -> bool {
    THEME_FILES.iter().all(|(name, bytes)| {
        std::fs::read(root.join(THEME_DIR).join(name))
            .ok()
            .as_deref()
            == Some(*bytes)
    })
}

fn theme_there(root: &Path) -> bool {
    root.join(THEME_DIR).join("bunny.plymouth").exists()
}

fn read(root: &Path, path: &str) -> Option<String> {
    std::fs::read_to_string(root.join(path)).ok()
}

/// What's left to do: with `splash`, whatever isn't set up yet; without it,
/// bunny's pieces still there.
pub fn changes(splash: bool, root: &Path) -> Changes {
    let conf = read(root, PLYMOUTHD_CONF).unwrap_or_default();
    let theme = current_theme(&conf);
    if splash {
        Changes {
            theme: !theme_written(root),
            dracut: read(root, DRACUT_CONF).as_deref() != Some(DRACUT_TEXT),
            set_theme: theme.as_deref() != Some(THEME),
            remove: false,
            replaces: theme.filter(|t| t != THEME && !t.is_empty()),
        }
    } else {
        Changes {
            remove: theme_there(root)
                || read(root, DRACUT_CONF).is_some()
                || theme.as_deref() == Some(THEME),
            ..Default::default()
        }
    }
}

fn write(root: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    let target = root.join(path);
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("Couldn't create {}", dir.display()))?;
    }
    std::fs::write(&target, bytes).with_context(|| format!("Couldn't write {}", target.display()))
}

/// Writes or removes bunny's pieces. Nothing is backed up: bunny only
/// touches its own files and the one `Theme=` line (a snapshot has the
/// rest). The caller rebuilds the startup images afterwards when
/// [`Changes::rebuilds_image`] says so.
pub fn apply(changes: &Changes, root: &Path, dry: bool) -> Result<()> {
    if changes.is_empty() || dry {
        return Ok(());
    }
    if changes.theme {
        for (name, bytes) in THEME_FILES {
            write(root, &Path::new(THEME_DIR).join(name), bytes)?;
        }
    }
    if changes.dracut {
        write(root, Path::new(DRACUT_CONF), DRACUT_TEXT.as_bytes())?;
    }
    if changes.set_theme {
        let text = read(root, PLYMOUTHD_CONF).unwrap_or_default();
        write(
            root,
            Path::new(PLYMOUTHD_CONF),
            with_theme(&text, Some(THEME)).as_bytes(),
        )?;
    }
    if changes.remove {
        let dir = root.join(THEME_DIR);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)
                .with_context(|| format!("Couldn't remove {}", dir.display()))?;
        }
        let dracut = root.join(DRACUT_CONF);
        if dracut.exists() {
            std::fs::remove_file(&dracut)
                .with_context(|| format!("Couldn't remove {}", dracut.display()))?;
        }
        if let Some(text) = read(root, PLYMOUTHD_CONF) {
            if current_theme(&text).as_deref() == Some(THEME) {
                write(
                    root,
                    Path::new(PLYMOUTHD_CONF),
                    with_theme(&text, None).as_bytes(),
                )?;
            }
        }
    }
    Ok(())
}

/// The plan's lines for the boot animation (empty when nothing changes).
pub fn describe(changes: &Changes) -> String {
    let mut out = String::new();
    if changes.is_empty() {
        return out;
    }
    out.push_str("Boot animation ([boot] splash):\n");
    if changes.theme {
        out.push_str(&format!(
            "  + Bunny Linux's look for Plymouth (/{THEME_DIR})\n"
        ));
    }
    if changes.set_theme {
        match &changes.replaces {
            Some(old) => out.push_str(&format!(
                "  ~ Plymouth's theme: {old} → {THEME} (/{PLYMOUTHD_CONF})\n"
            )),
            None => out.push_str(&format!(
                "  ~ Plymouth's theme: {THEME} (/{PLYMOUTHD_CONF})\n"
            )),
        }
    }
    if changes.dracut {
        out.push_str(&format!(
            "  + Plymouth in the startup image (/{DRACUT_CONF})\n"
        ));
    }
    if changes.remove {
        out.push_str(&format!(
            "  - Bunny Linux's look for Plymouth, and Plymouth in the startup image\n    \
             (/{THEME_DIR}, /{DRACUT_CONF})\n"
        ));
    }
    out.push_str("  The startup image is rebuilt, so the change shows from the next start.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_the_theme_line_and_keeps_the_rest() {
        let stock = "# Administrator customizations go in this file\n#[Daemon]\n#Theme=fade-in\n";
        let set = with_theme(stock, Some("bunny"));
        assert!(set.starts_with(stock), "comments kept: {set}");
        assert!(set.ends_with("\n[Daemon]\nTheme=bunny\n"));
        assert_eq!(current_theme(&set).as_deref(), Some("bunny"));
        // Commented-out lines don't count as a theme.
        assert_eq!(current_theme(stock), None);

        let yours = "[Daemon]\nTheme=spinner\nShowDelay=0\n";
        let set = with_theme(yours, Some("bunny"));
        assert_eq!(set, "[Daemon]\nTheme=bunny\nShowDelay=0\n");
        let back = with_theme(&set, None);
        assert_eq!(back, "[Daemon]\nShowDelay=0\n");

        // A [Daemon] without a theme, followed by another section.
        let other = "[Daemon]\nShowDelay=5\n[Other]\nTheme=no\n";
        let set = with_theme(other, Some("bunny"));
        assert_eq!(
            set,
            "[Daemon]\nShowDelay=5\nTheme=bunny\n[Other]\nTheme=no\n"
        );
        assert_eq!(with_theme("", Some("bunny")), "[Daemon]\nTheme=bunny\n");
    }

    #[test]
    fn turning_it_on_then_off_leaves_nothing_of_bunny_behind() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/plymouth")).unwrap();
        std::fs::write(
            r.join(PLYMOUTHD_CONF),
            "[Daemon]\nTheme=spinner\nShowDelay=0\n",
        )
        .unwrap();

        let on = changes(true, r);
        assert!(on.theme && on.dracut && on.set_theme && !on.remove);
        assert_eq!(on.replaces.as_deref(), Some("spinner"));
        assert!(on.rebuilds_image());
        let text = describe(&on);
        assert!(text.contains("Plymouth's theme: spinner → bunny"), "{text}");
        assert!(text.contains("startup image is rebuilt"), "{text}");

        // A dry run writes nothing.
        apply(&on, r, true).unwrap();
        assert!(!r.join(THEME_DIR).exists());

        apply(&on, r, false).unwrap();
        assert!(r.join(THEME_DIR).join("bunny.plymouth").is_file());
        assert!(r.join(THEME_DIR).join("throbber-0012.png").is_file());
        let dracut = std::fs::read_to_string(r.join(DRACUT_CONF)).unwrap();
        assert!(dracut.contains("add_dracutmodules+=\" plymouth \""));
        let conf = std::fs::read_to_string(r.join(PLYMOUTHD_CONF)).unwrap();
        assert_eq!(conf, "[Daemon]\nTheme=bunny\nShowDelay=0\n");
        assert!(changes(true, r).is_empty(), "nothing left to do");
        assert!(describe(&changes(true, r)).is_empty());

        let off = changes(false, r);
        assert!(off.remove);
        assert!(describe(&off).contains("- Bunny Linux's look"));
        apply(&off, r, false).unwrap();
        assert!(!r.join(THEME_DIR).exists());
        assert!(!r.join(DRACUT_CONF).exists());
        let conf = std::fs::read_to_string(r.join(PLYMOUTHD_CONF)).unwrap();
        assert_eq!(conf, "[Daemon]\nShowDelay=0\n", "your other settings stay");
        assert!(changes(false, r).is_empty());
    }

    #[test]
    fn off_on_a_system_that_never_had_it_does_nothing() {
        let root = tempfile::tempdir().unwrap();
        assert!(changes(false, root.path()).is_empty());
        // Your own Plymouth theme isn't bunny's to take away.
        std::fs::create_dir_all(root.path().join("etc/plymouth")).unwrap();
        std::fs::write(
            root.path().join(PLYMOUTHD_CONF),
            "[Daemon]\nTheme=spinner\n",
        )
        .unwrap();
        assert!(changes(false, root.path()).is_empty());
    }

    #[test]
    fn an_old_copy_of_the_theme_is_brought_up_to_date() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        apply(&changes(true, r), r, false).unwrap();
        std::fs::write(r.join(THEME_DIR).join("bullet.png"), b"old").unwrap();
        let again = changes(true, r);
        assert!(again.theme && !again.dracut && !again.set_theme);
    }

    #[test]
    fn the_theme_is_two_step_and_points_at_its_own_folder() {
        let theme = std::str::from_utf8(THEME_FILES[0].1).unwrap();
        assert!(theme.contains("ModuleName=two-step"));
        assert!(theme.contains(&format!("ImageDir=/{THEME_DIR}\n")));
        // DESIGN.md's December 5 choices.
        assert!(theme.contains("ProgressBarWidth=140\n"));
        assert!(theme.contains("ProgressBarHeight=2\n"));
        assert!(theme.contains("Title=Restarting…"));
        assert!(theme.contains("Title=Shutting down…"));
        // Every image two-step needs to start is there.
        for needed in ["box.png", "entry.png", "lock.png", "bullet.png"] {
            assert!(THEME_FILES.iter().any(|(n, _)| *n == needed), "{needed}");
        }
        for (name, bytes) in THEME_FILES.iter().skip(1) {
            assert!(bytes.starts_with(b"\x89PNG"), "{name} is a PNG");
        }
    }
}
