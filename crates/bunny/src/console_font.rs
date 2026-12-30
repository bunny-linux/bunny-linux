//! A console font that can draw ✓ ✗ ⚠, for systems that didn't get it
//! from `bunny install`.
//!
//! The Linux console's usual font has no ✓ or ✗ (they show as `v` and `x`).
//! kbd's `eurlatgr` (on every Gentoo system) has ✓ ✗ · but no ⚠, so bunny
//! copies it to `/usr/share/consolefonts/bunny.psfu` with a ⚠ drawn in
//! the smiley's place (see `psf.rs`; the first copy pointed ⚠ at `!`, which
//! a switch now replaces), sets it in `/etc/conf.d/consolefont` by name
//! (`consolefont="bunny"`) and adds the `consolefont` service to the boot
//! runlevel. It also tells dracut where Gentoo keeps the console's keyboard
//! layout and font (`i18n_vars`), so the startup image, and with it the disk
//! password prompt, can use them. The font sits with kbd's because dracut
//! only looks there (an earlier copy in `/usr/local/share/consolefonts`
//! stopped dracut from building startup images). The same font file and settings as
//! `bunny install` and the live USB (`install/inside.sh`,
//! `tools/iso/inside.sh`).
//!
//! A font you chose yourself in `/etc/conf.d/consolefont` is left alone.
//! The settings file is backed up first; the font file and the runlevel
//! link are in `/`, so undoing the switch takes them away again.

use std::path::Path;

use anyhow::{Context, Result};

use crate::apply::services::ServiceCommands;
use crate::apply::Runner;

/// kbd's font, compressed (Gentoo) or not.
const SOURCES: [&str; 2] = [
    "usr/share/consolefonts/eurlatgr.psfu.gz",
    "usr/share/consolefonts/eurlatgr.psfu",
];
/// bunny's copy, with ⚠ added, next to kbd's fonts (where dracut looks).
pub const FONT: &str = "usr/share/consolefonts/bunny.psfu";
/// The same at double size (16×32), for big screens.
pub const FONT_2X: &str = "usr/share/consolefonts/bunny-2x.psfu";
/// The names they're set by in `/etc/conf.d/consolefont`.
const NAME: &str = "bunny";
const NAME_2X: &str = "bunny-2x";
/// udev's "every device is set up" service: the font waits for it.
const UDEV_SETTLE: &str = "etc/init.d/udev-settle";
/// The line in `/etc/conf.d/consolefont` that makes the font wait for it.
const WAIT_LINE: &str = "rc_need=\"udev-settle\"";
/// Screens this tall or taller get the double-size font (what the kernel
/// does by itself: 16×32 from 2560×1440 up; a 1920×1080 screen keeps 8×16).
const BIG_SCREEN_HEIGHT: u32 = 1440;
/// Where bunny kept the font before (set by its full path, which dracut
/// can't follow): moved to [`FONT`].
const OLD_FONT: &str = "usr/local/share/consolefonts/bunny.psfu";
/// dracut's settings from bunny for the console (only with dracut).
pub const DRACUT_CONF: &str = "etc/dracut.conf.d/bunny-console.conf";
const DRACUT: &str = "usr/bin/dracut";
/// Where Gentoo (OpenRC) keeps the console's keyboard layout and font, for
/// dracut, which otherwise refuses to build ("i18n_vars not set").
pub const DRACUT_TEXT: &str =
    "# From bunny: where Gentoo keeps the console's keyboard layout and font,\n\
# so the startup image (and the disk password prompt) uses them.\n\
i18n_vars=\"/etc/conf.d/keymaps:keymap-KEYMAP,extended_keymaps-EXT_KEYMAPS \
/etc/conf.d/consolefont:consolefont-FONT,consoletranslation-FONT_MAP \
/etc/rc.conf:unicode-UNICODE\"\n";
pub const SETTINGS: &str = "etc/conf.d/consolefont";
const SERVICE: &str = "etc/init.d/consolefont";
const IN_BOOT: &str = "etc/runlevels/boot/consolefont";
/// The fonts Gentoo sets out of the box: changing these isn't overriding a
/// choice you made.
const STOCK: [&str; 2] = ["", "default8x16"];

/// One part of setting the font up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Make bunny's copy of the font.
    Font,
    /// Point `/etc/conf.d/consolefont` at it.
    Setting,
    /// Add `consolefont` to the boot runlevel.
    AtBoot,
    /// Tell dracut where the console settings are.
    Dracut,
    /// Load the font only once the graphics driver has the screen.
    Wait,
}

impl Step {
    pub fn describe(&self) -> String {
        match self {
            Step::Font => format!(
                "make a copy of kbd's eurlatgr font that also draws ⚠, and one at double \
                 size for big screens (/{FONT}, /{FONT_2X})"
            ),
            Step::Setting => format!("use it on the console (/{SETTINGS})"),
            Step::Wait => format!(
                "load it once the graphics driver has the screen, not before \
                 (`{WAIT_LINE}` in /{SETTINGS})"
            ),
            Step::AtBoot => "load it at every start (consolefont in the boot runlevel)".into(),
            Step::Dracut => format!(
                "tell dracut where the console's keyboard layout and font are, for the \
                 startup image (/{DRACUT_CONF})"
            ),
        }
    }
}

/// The `consolefont=` setting in `/etc/conf.d/consolefont`, if one is set
/// (the last uncommented line wins, as in the shell).
fn current_setting(text: &str) -> Option<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("consolefont="))
        .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string())
        .next_back()
}

/// What's left to set up at `root`. Nothing when kbd's font or OpenRC's
/// `consolefont` service is missing, or when you chose another font.
pub fn needed(root: &Path) -> Vec<Step> {
    let ours = wanted(root).to_string();
    let old = format!("/{OLD_FONT}");
    if !root.join(SERVICE).is_file() {
        return Vec::new();
    }
    // bunny's first copy drew ⚠ as `!`: that one is made again.
    let have_font = root.join(FONT).is_file()
        && root.join(FONT_2X).is_file()
        && std::fs::read(root.join(FONT))
            .ok()
            .and_then(|f| crate::psf::draws_warning(&f))
            != Some(false);
    if !have_font && source(root).is_none() {
        return Vec::new();
    }
    let text = std::fs::read_to_string(root.join(SETTINGS)).unwrap_or_default();
    let setting = current_setting(&text).unwrap_or_default();
    let bunnys = [NAME, NAME_2X].contains(&setting.as_str()) || setting == old;
    if !bunnys && !STOCK.contains(&setting.as_str()) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if !have_font {
        out.push(Step::Font);
    }
    if setting != ours {
        out.push(Step::Setting);
    }
    if std::fs::symlink_metadata(root.join(IN_BOOT)).is_err() {
        out.push(Step::AtBoot);
    }
    if root.join(UDEV_SETTLE).is_file() && !waits(&text) {
        out.push(Step::Wait);
    }
    if root.join(DRACUT).is_file() && !dracut_knows(root) {
        out.push(Step::Dracut);
    }
    out
}

/// The font for this computer's screen: double size on a big one.
fn wanted(root: &Path) -> &'static str {
    if screen_height(root).is_some_and(|h| h >= BIG_SCREEN_HEIGHT) {
        NAME_2X
    } else {
        NAME
    }
}

/// The tallest screen connected now, from the graphics drivers' list of
/// modes (`/sys/class/drm/card*-*/modes`, the best mode first), or the
/// console's own framebuffer when no driver has one yet.
fn screen_height(root: &Path) -> Option<u32> {
    let height = |mode: &str, sep: char| -> Option<u32> {
        mode.trim()
            .split(sep)
            .nth(1)?
            .trim()
            .split(['i', ' '])
            .next()?
            .parse()
            .ok()
    };
    let drm = root.join("sys/class/drm");
    let from_drm = std::fs::read_dir(&drm).ok().and_then(|d| {
        d.flatten()
            .filter(|e| {
                std::fs::read_to_string(e.path().join("status"))
                    .is_ok_and(|s| s.trim() == "connected")
            })
            .filter_map(|e| std::fs::read_to_string(e.path().join("modes")).ok())
            .filter_map(|modes| height(modes.lines().next()?, 'x'))
            .max()
    });
    from_drm.or_else(|| {
        let size =
            std::fs::read_to_string(root.join("sys/class/graphics/fb0/virtual_size")).ok()?;
        height(&size, ',')
    })
}

/// Whether the settings already make the font wait for udev.
fn waits(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .any(|l| l.starts_with("rc_need=") && l.contains("udev-settle"))
}

/// Whether some file in `/etc/dracut.conf.d` (bunny's or yours) already
/// sets `i18n_vars`, or leaves dracut's console step out.
fn dracut_knows(root: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(root.join("etc/dracut.conf.d")) else {
        return false;
    };
    entries.flatten().any(|e| {
        std::fs::read_to_string(e.path()).is_ok_and(|text| {
            text.lines().map(str::trim).any(|l| {
                l.starts_with("i18n_vars=")
                    || (l.starts_with("omit_dracutmodules") && l.contains("i18n"))
            })
        })
    })
}

fn source(root: &Path) -> Option<std::path::PathBuf> {
    SOURCES.iter().map(|s| root.join(s)).find(|p| p.is_file())
}

/// `/etc/conf.d/consolefont` pointing at `font`: the `consolefont=` line
/// (commented out or not) replaced, or one added.
pub fn with_setting(text: &str, font: &str) -> String {
    let line = format!("consolefont=\"{font}\"");
    let mut out = String::new();
    let mut done = false;
    for l in text.lines() {
        let bare = l.trim_start().trim_start_matches('#');
        if bare.starts_with("consolefont=") {
            if !done {
                out.push_str(&line);
                out.push('\n');
                done = true;
            }
            continue;
        }
        out.push_str(l);
        out.push('\n');
    }
    if !done {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// The command that makes bunny's copy of the font from kbd's: bunny
/// itself (`bunny make-console-font`), so a dry run shows it.
fn make_font_command(src: &Path, font: &Path) -> Vec<String> {
    let me = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "bunny".into());
    vec![
        me,
        "make-console-font".into(),
        src.to_string_lossy().into_owned(),
        font.to_string_lossy().into_owned(),
    ]
}

/// `bunny make-console-font`: reads kbd's font (gzip'd or not, through
/// `zcat -f`), draws ⚠ into it and writes bunny's copy.
pub fn make(from: &Path, to: &Path) -> Result<()> {
    let out = std::process::Command::new("zcat")
        .arg("-f")
        .arg(from)
        .output()
        .with_context(|| format!("Couldn't read {} (zcat)", from.display()))?;
    if !out.status.success() {
        anyhow::bail!("Couldn't read {}", from.display());
    }
    let font = crate::psf::with_warning(&out.stdout)
        .with_context(|| format!("Couldn't add ⚠ to {}", from.display()))?;
    let big = crate::psf::doubled(&font)
        .with_context(|| format!("Couldn't make a double-size copy of {}", from.display()))?;
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("Couldn't create {}", dir.display()))?;
    }
    std::fs::write(to, font).with_context(|| format!("Couldn't write {}", to.display()))?;
    // The double-size copy next to it: `bunny.psfu` → `bunny-2x.psfu`.
    let big_to = double_size_path(to);
    std::fs::write(&big_to, big).with_context(|| format!("Couldn't write {}", big_to.display()))
}

/// Where `make` puts the double-size copy of `font`.
fn double_size_path(font: &Path) -> std::path::PathBuf {
    let name = font
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = match name.strip_suffix(".psfu") {
        Some(stem) => format!("{stem}-2x.psfu"),
        None => format!("{name}-2x"),
    };
    font.with_file_name(name)
}

/// Sets the font up as `steps` says, backing up the settings file into
/// `backup` first. Returns notes for anything that didn't work: the font
/// is a nicety, never a reason to stop a switch.
pub fn apply(
    root: &Path,
    steps: &[Step],
    backup: &Path,
    runner: &mut dyn Runner,
    services: &mut ServiceCommands,
) -> Result<Vec<String>> {
    let mut notes = Vec::new();
    if steps.is_empty() {
        return Ok(notes);
    }
    if steps.contains(&Step::Font) {
        let made = match source(root) {
            Some(src) => runner.run(&make_font_command(&src, &root.join(FONT)))?,
            None => false,
        };
        if !made {
            notes.push(
                "Couldn't make the console font, so the console keeps its usual one \
                 (✓ and ✗ show as v and x there)."
                    .into(),
            );
            return Ok(notes);
        }
    }
    if steps.contains(&Step::Setting) || steps.contains(&Step::Wait) {
        let path = root.join(SETTINGS);
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        if path.exists() {
            let to = backup.join(SETTINGS);
            if let Some(dir) = to.parent() {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("Couldn't create {}", dir.display()))?;
            }
            std::fs::copy(&path, &to)
                .with_context(|| format!("Couldn't back up {}", path.display()))?;
        } else if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Couldn't create {}", dir.display()))?;
        }
        if steps.contains(&Step::Setting) {
            text = with_setting(&text, wanted(root));
        }
        if steps.contains(&Step::Wait) && !waits(&text) {
            text.push_str(&format!(
                "\n# From bunny: load the font once the graphics driver has the screen.\n\
                 # Before that the console can't take a font (\"Unable to load such font\n\
                 # with such kernel version\").\n{WAIT_LINE}\n"
            ));
        }
        std::fs::write(&path, text)
            .with_context(|| format!("Couldn't write {}", path.display()))?;
        // The old copy isn't used any more (undoing the switch brings it back).
        let _ = std::fs::remove_file(root.join(OLD_FONT));
    }
    if steps.contains(&Step::Dracut) {
        let path = root.join(DRACUT_CONF);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Couldn't create {}", dir.display()))?;
        }
        std::fs::write(&path, DRACUT_TEXT)
            .with_context(|| format!("Couldn't write {}", path.display()))?;
    }
    if !steps
        .iter()
        .any(|s| matches!(s, Step::Font | Step::Setting | Step::AtBoot | Step::Wait))
    {
        return Ok(notes);
    }
    if steps.contains(&Step::AtBoot)
        && !services.run(
            runner,
            &["rc-update", "add", "consolefont", "boot"].map(String::from),
        )?
    {
        notes.push(
            "Couldn't add consolefont to the boot runlevel, so the console font isn't \
             loaded at start."
                .into(),
        );
    }
    if !services.running {
        return Ok(notes);
    }
    // Load it now, so the console has it before the next restart.
    if !services.run(
        runner,
        &["rc-service", "consolefont", "restart"].map(String::from),
    )? {
        notes.push("The console font is set up, and is used from the next restart.".into());
    } else if notes.is_empty() && !services.verbose && !runner.dry() {
        println!("  ✓ The console now has a font that draws ✓ ✗ ⚠, at every start too.");
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Gentoo system as it comes: kbd's fonts, OpenRC's consolefont
    /// service and its stock setting.
    pub(crate) fn gentoo_root() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        for d in [
            "usr/share/consolefonts",
            "etc/init.d",
            "etc/conf.d",
            "etc/runlevels/boot",
        ] {
            std::fs::create_dir_all(r.join(d)).unwrap();
        }
        std::fs::write(r.join(SOURCES[0]), "font").unwrap();
        std::fs::write(r.join(SERVICE), "#!/sbin/openrc-run\n").unwrap();
        std::fs::write(
            r.join(SETTINGS),
            "# The consolefont to load.\nconsolefont=\"default8x16\"\n\n# The unicode map.\nunicodemap=\"\"\n",
        )
        .unwrap();
        dir
    }

    #[derive(Default)]
    struct Recorder(Vec<String>);
    impl Runner for Recorder {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            self.0.push(cmd.join(" "));
            Ok(true)
        }
    }

    #[test]
    fn an_existing_system_needs_all_of_it() {
        let root = gentoo_root();
        assert_eq!(
            needed(root.path()),
            [Step::Font, Step::Setting, Step::AtBoot]
        );
    }

    #[test]
    fn sets_it_up_backs_up_and_is_done_once() {
        let root = gentoo_root();
        let r = root.path();
        let backup = r.join("var/lib/bunny/backups/1");
        let mut runner = Recorder::default();
        let notes = apply(
            r,
            &needed(r),
            &backup,
            &mut runner,
            &mut ServiceCommands::new(false),
        )
        .unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        // The font, made by bunny itself from eurlatgr, ⚠ added.
        let make = &runner.0[0];
        assert!(make.contains(" make-console-font "), "{make}");
        assert!(make.ends_with(&format!(
            "{} {}",
            r.join(SOURCES[0]).display(),
            r.join(FONT).display()
        )));
        assert_eq!(runner.0[1], "rc-update add consolefont boot");
        assert_eq!(runner.0[2], "rc-service consolefont restart");
        // The setting points at it; the rest of the file stays.
        let settings = std::fs::read_to_string(r.join(SETTINGS)).unwrap();
        assert!(settings.contains("consolefont=\"bunny\"\n"), "{settings}");
        assert!(!settings.contains("default8x16"), "{settings}");
        assert!(settings.contains("unicodemap=\"\""));
        // The original is in the backup.
        assert!(std::fs::read_to_string(backup.join(SETTINGS))
            .unwrap()
            .contains("consolefont=\"default8x16\""));

        // Once the font exists and the service is in boot, nothing's left.
        std::fs::create_dir_all(r.join(FONT).parent().unwrap()).unwrap();
        std::fs::write(r.join(FONT), "font").unwrap();
        std::fs::write(r.join(FONT_2X), "font").unwrap();
        std::os::unix::fs::symlink("/etc/init.d/consolefont", r.join(IN_BOOT)).unwrap();
        assert!(needed(r).is_empty());
    }

    #[test]
    fn the_copy_in_usr_local_moves_next_to_kbd_s_fonts() {
        let root = gentoo_root();
        let r = root.path();
        std::fs::create_dir_all(r.join(OLD_FONT).parent().unwrap()).unwrap();
        std::fs::write(r.join(OLD_FONT), "font").unwrap();
        std::fs::write(r.join(SETTINGS), format!("consolefont=\"/{OLD_FONT}\"\n")).unwrap();
        std::os::unix::fs::symlink("/etc/init.d/consolefont", r.join(IN_BOOT)).unwrap();
        let steps = needed(r);
        assert_eq!(steps, [Step::Font, Step::Setting]);
        let backup = r.join("backup");
        apply(
            r,
            &steps,
            &backup,
            &mut Recorder::default(),
            &mut ServiceCommands::new(false),
        )
        .unwrap();
        let settings = std::fs::read_to_string(r.join(SETTINGS)).unwrap();
        assert_eq!(settings, "consolefont=\"bunny\"\n");
        assert!(!r.join(OLD_FONT).exists());
    }

    #[test]
    fn tells_dracut_where_the_console_settings_are() {
        let root = gentoo_root();
        let r = root.path();
        std::fs::create_dir_all(r.join("usr/bin")).unwrap();
        std::fs::write(r.join(DRACUT), "").unwrap();
        assert!(needed(r).contains(&Step::Dracut));
        apply(
            r,
            &[Step::Dracut],
            &r.join("backup"),
            &mut Recorder::default(),
            &mut ServiceCommands::new(false),
        )
        .unwrap();
        let text = std::fs::read_to_string(r.join(DRACUT_CONF)).unwrap();
        assert!(
            text.contains("i18n_vars=\"/etc/conf.d/keymaps:keymap-KEYMAP"),
            "{text}"
        );
        assert!(!needed(r).contains(&Step::Dracut));

        // Your own setting (or leaving the step out) is left alone.
        std::fs::remove_file(r.join(DRACUT_CONF)).unwrap();
        std::fs::write(
            r.join("etc/dracut.conf.d/i18n.conf"),
            "omit_dracutmodules+=\" i18n \"\n",
        )
        .unwrap();
        assert!(!needed(r).contains(&Step::Dracut));
        // Without dracut, nothing to tell it.
        std::fs::remove_file(r.join("etc/dracut.conf.d/i18n.conf")).unwrap();
        std::fs::remove_file(r.join(DRACUT)).unwrap();
        assert!(!needed(r).contains(&Step::Dracut));
    }

    #[test]
    fn the_first_copy_with_a_bang_for_warning_is_made_again() {
        let root = gentoo_root();
        let r = root.path();
        std::fs::create_dir_all(r.join(FONT).parent().unwrap()).unwrap();
        std::fs::write(r.join(FONT), crate::psf::tests::sample(true)).unwrap();
        std::fs::write(r.join(SETTINGS), "consolefont=\"bunny\"\n").unwrap();
        std::os::unix::fs::symlink("/etc/init.d/consolefont", r.join(IN_BOOT)).unwrap();
        assert_eq!(needed(r), [Step::Font]);
        let fixed = crate::psf::with_warning(&crate::psf::tests::sample(true)).unwrap();
        std::fs::write(r.join(FONT), fixed).unwrap();
        // Made before the double-size copy existed: made again for it.
        assert_eq!(needed(r), [Step::Font]);
        std::fs::write(r.join(FONT_2X), "font").unwrap();
        assert!(needed(r).is_empty());
    }

    /// A big screen (the G16's 2560×1600) gets the double-size font; a
    /// 1920×1080 one keeps the usual size.
    #[test]
    fn a_big_screen_gets_the_double_size_font() {
        let root = gentoo_root();
        let r = root.path();
        let screen = |name: &str, status: &str, modes: &str| {
            let d = r.join("sys/class/drm").join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("status"), status).unwrap();
            std::fs::write(d.join("modes"), modes).unwrap();
        };
        screen("card1-HDMI-A-1", "disconnected\n", "");
        screen("card1-eDP-1", "connected\n", "1920x1080\n1280x720\n");
        assert_eq!(wanted(r), NAME);
        screen("card1-eDP-1", "connected\n", "2560x1600\n1920x1200\n");
        assert_eq!(wanted(r), NAME_2X);
        let backup = r.join("backup");
        apply(
            r,
            &needed(r),
            &backup,
            &mut Recorder::default(),
            &mut ServiceCommands::new(false),
        )
        .unwrap();
        let settings = std::fs::read_to_string(r.join(SETTINGS)).unwrap();
        assert!(
            settings.contains("consolefont=\"bunny-2x\"\n"),
            "{settings}"
        );
        // Already bunny's (the small one), on a big screen: switched.
        std::fs::write(r.join(SETTINGS), "consolefont=\"bunny\"\n").unwrap();
        assert!(needed(r).contains(&Step::Setting));
        // No graphics driver yet: the console's framebuffer says the size.
        std::fs::remove_dir_all(r.join("sys/class/drm")).unwrap();
        std::fs::create_dir_all(r.join("sys/class/graphics/fb0")).unwrap();
        std::fs::write(r.join("sys/class/graphics/fb0/virtual_size"), "2560,1600\n").unwrap();
        assert_eq!(wanted(r), NAME_2X);
    }

    /// With udev's settle service, the font waits for it (so the graphics
    /// driver has the screen first); the line is added once.
    #[test]
    fn the_font_waits_for_the_graphics_driver() {
        let root = gentoo_root();
        let r = root.path();
        assert!(
            !needed(r).contains(&Step::Wait),
            "no udev-settle, nothing to wait for"
        );
        std::fs::write(r.join(UDEV_SETTLE), "#!/sbin/openrc-run\n").unwrap();
        assert!(needed(r).contains(&Step::Wait));
        let backup = r.join("backup");
        apply(
            r,
            &[Step::Wait],
            &backup,
            &mut Recorder::default(),
            &mut ServiceCommands::new(false),
        )
        .unwrap();
        let settings = std::fs::read_to_string(r.join(SETTINGS)).unwrap();
        assert!(
            settings.contains("\nrc_need=\"udev-settle\"\n"),
            "{settings}"
        );
        assert!(
            settings.contains("consolefont=\"default8x16\""),
            "only the line is added"
        );
        assert!(backup.join(SETTINGS).exists(), "backed up first");
        assert!(!needed(r).contains(&Step::Wait));
        // A commented-out line doesn't count.
        assert!(!waits("# rc_need=\"udev-settle\"\n"));
    }

    #[test]
    fn makes_the_font_from_a_compressed_one() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("eurlatgr.psfu");
        std::fs::write(&src, crate::psf::tests::sample(false)).unwrap();
        let ok = std::process::Command::new("gzip").arg(&src).status();
        let src = if ok.is_ok_and(|s| s.success()) {
            dir.path().join("eurlatgr.psfu.gz")
        } else {
            src
        };
        let to = dir.path().join("out/bunny.psfu");
        make(&src, &to).unwrap();
        assert_eq!(
            crate::psf::draws_warning(&std::fs::read(&to).unwrap()),
            Some(true)
        );
        // The double-size copy sits next to it, as PSF2.
        let big = std::fs::read(dir.path().join("out/bunny-2x.psfu")).unwrap();
        assert_eq!(big[..4], [0x72, 0xb5, 0x4a, 0x86]);
    }

    #[test]
    fn a_font_you_chose_is_left_alone() {
        let root = gentoo_root();
        std::fs::write(root.path().join(SETTINGS), "consolefont=\"ter-v16n\"\n").unwrap();
        assert!(needed(root.path()).is_empty());
    }

    #[test]
    fn nothing_without_kbds_font_or_the_service() {
        let root = gentoo_root();
        std::fs::remove_file(root.path().join(SOURCES[0])).unwrap();
        assert!(needed(root.path()).is_empty());
        let root = gentoo_root();
        std::fs::remove_file(root.path().join(SERVICE)).unwrap();
        assert!(needed(root.path()).is_empty());
    }

    #[test]
    fn writes_the_setting_once() {
        assert_eq!(
            with_setting("a=1\n#consolefont=\"x\"\nconsolefont=\"y\"\n", "/f"),
            "a=1\nconsolefont=\"/f\"\n"
        );
        assert_eq!(with_setting("a=1\n", "/f"), "a=1\nconsolefont=\"/f\"\n");
        assert_eq!(
            current_setting("consolefont=\"/f\"\n").as_deref(),
            Some("/f")
        );
        assert_eq!(current_setting("#consolefont=\"/f\"\n"), None);
    }

    #[test]
    fn a_font_that_cant_be_made_is_a_note_not_a_failure() {
        struct Fails;
        impl Runner for Fails {
            fn run(&mut self, _: &[String]) -> Result<bool> {
                Ok(false)
            }
        }
        let root = gentoo_root();
        let r = root.path();
        let notes = apply(
            r,
            &needed(r),
            &r.join("b"),
            &mut Fails,
            &mut ServiceCommands::new(false),
        )
        .unwrap();
        assert!(
            notes[0].contains("Couldn't make the console font"),
            "{notes:?}"
        );
        // The setting isn't pointed at a font that doesn't exist.
        assert!(std::fs::read_to_string(r.join(SETTINGS))
            .unwrap()
            .contains("default8x16"));
    }
}
