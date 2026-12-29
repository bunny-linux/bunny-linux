//! How big to draw the installer, worked out from the screen itself before
//! the window opens, so it starts at the right size instead of tiny on a
//! sharp laptop screen (a 16" 2560×1600 panel is about twice as dense as
//! the 96 dots per inch Slint draws for).
//!
//! The screen's physical size comes from its EDID (bytes 21 and 22, in
//! centimetres) and its pixels from the DRM `modes` list, both in
//! `/sys/class/drm`. Nothing is resized while you watch: Slint reads
//! `SLINT_SCALE_FACTOR` once, when it starts.

use std::path::Path;

/// The scale for a screen `pixels` wide and `cm` centimetres wide: its
/// density compared with 96 dots per inch, rounded to a quarter, from 1 to
/// 3 (1 for screens less than 1.2 times as dense). `None` when the size isn't known (projectors and some TVs say 0).
pub fn factor(pixels: u32, cm: u8) -> Option<f32> {
    if pixels == 0 || cm == 0 {
        return None;
    }
    let dpi = pixels as f32 / (cm as f32 / 2.54);
    let raw = dpi / 96.0;
    // A little denser than normal (a 27" 2560×1440 monitor) reads fine as
    // it is; scaling it by 1.25 would only make things blurrier.
    if raw < 1.2 {
        return Some(1.0);
    }
    Some(((raw * 4.0).round() / 4.0).clamp(1.0, 3.0))
}

/// The scale for the first connected screen under `drm` (normally
/// `/sys/class/drm`), or `None` if none says its size.
pub fn from_screens(drm: &Path) -> Option<f32> {
    let mut outputs: Vec<_> = std::fs::read_dir(drm)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("card") && n.contains('-'))
        })
        .collect();
    // A laptop's own screen (eDP) first, then the rest in a fixed order.
    outputs.sort_by_key(|p| {
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        (!name.contains("-eDP-"), name)
    });
    outputs.iter().find_map(|output| {
        let status = std::fs::read_to_string(output.join("status")).ok()?;
        if status.trim() != "connected" {
            return None;
        }
        let edid = std::fs::read(output.join("edid")).ok()?;
        // Bytes 21 and 22 are the width and height in centimetres. When one
        // of them is 0, the other is an aspect ratio, not a size (how
        // projectors and some TVs say "no fixed size"), so both must be set.
        let cm = *edid.get(21)?;
        let height_cm = *edid.get(22)?;
        if height_cm == 0 {
            return None;
        }
        let modes = std::fs::read_to_string(output.join("modes")).ok()?;
        let pixels: u32 = modes
            .lines()
            .next()?
            .split('x')
            .next()?
            .trim()
            .parse()
            .ok()?;
        factor(pixels, cm)
    })
}

/// Sets `SLINT_SCALE_FACTOR` from the screen, unless it's already set
/// (by hand, to try a size). Must run before the first window is made.
pub fn set_from_screen() {
    if std::env::var_os("SLINT_SCALE_FACTOR").is_some() {
        return;
    }
    if let Some(scale) = from_screens(Path::new("/sys/class/drm")) {
        std::env::set_var("SLINT_SCALE_FACTOR", scale.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sharp_laptop_screen_is_drawn_twice_as_big() {
        // The G16: 16", 2560×1600, about 34 cm wide.
        assert_eq!(factor(2560, 34), Some(2.0));
        // A 14" 2880×1800 screen, about 30 cm wide.
        assert_eq!(factor(2880, 30), Some(2.5));
    }

    #[test]
    fn ordinary_screens_stay_as_they_are() {
        // A 24" 1920×1080 monitor, about 53 cm wide.
        assert_eq!(factor(1920, 53), Some(1.0));
        // A 27" 2560×1440 monitor, about 60 cm wide: 108 dpi.
        assert_eq!(factor(2560, 60), Some(1.0));
        // A 15.6" 1920×1080 laptop, about 34 cm: 143 dpi.
        assert_eq!(factor(1920, 34), Some(1.5));
    }

    #[test]
    fn an_unknown_size_changes_nothing() {
        assert_eq!(factor(1920, 0), None);
        assert_eq!(factor(0, 34), None);
        // Never smaller than normal, never absurdly big.
        assert_eq!(factor(800, 200), Some(1.0));
        assert_eq!(factor(7680, 10), Some(3.0));
    }

    fn screen(drm: &Path, name: &str, status: &str, cm: u8, mode: &str) {
        let dir = drm.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("status"), format!("{status}\n")).unwrap();
        let mut edid = vec![0u8; 128];
        edid[21] = cm;
        // A height to go with it, as real screens send (0 when cm is 0).
        edid[22] = if cm == 0 {
            0
        } else {
            (u16::from(cm) * 5 / 8) as u8
        };
        std::fs::write(dir.join("edid"), edid).unwrap();
        std::fs::write(dir.join("modes"), format!("{mode}\n")).unwrap();
    }

    #[test]
    fn reads_the_laptop_screen_from_sysfs() {
        let drm = tempfile::tempdir().unwrap();
        screen(
            drm.path(),
            "card1-HDMI-A-1",
            "disconnected",
            60,
            "2560x1440",
        );
        screen(drm.path(), "card1-eDP-1", "connected", 34, "2560x1600");
        std::fs::create_dir_all(drm.path().join("card1")).unwrap();
        assert_eq!(from_screens(drm.path()), Some(2.0));
    }

    #[test]
    fn no_screen_with_a_size_means_no_change() {
        let drm = tempfile::tempdir().unwrap();
        screen(drm.path(), "card0-Virtual-1", "connected", 0, "1280x800");
        assert_eq!(from_screens(drm.path()), None);
    }

    /// EDID 1.3 and 1.4: with byte 22 at 0, byte 21 is an aspect ratio
    /// (79 means 16:9), not centimetres, so the size isn't known.
    #[test]
    fn an_aspect_ratio_isnt_taken_for_a_size() {
        let drm = tempfile::tempdir().unwrap();
        screen(drm.path(), "card0-HDMI-A-1", "connected", 79, "1920x1080");
        let edid = drm.path().join("card0-HDMI-A-1/edid");
        let mut bytes = std::fs::read(&edid).unwrap();
        bytes[22] = 0;
        std::fs::write(&edid, bytes).unwrap();
        assert_eq!(from_screens(drm.path()), None);
    }
}
