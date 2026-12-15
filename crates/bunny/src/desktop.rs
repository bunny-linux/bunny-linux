//! `[desktop]`: what a graphical desktop needs from the base system.
//!
//! Bunny Linux installs a minimal system, where logins don't go through
//! elogind. A Wayland desktop (Mango, Sway, Hyprland, …) needs them to: elogind
//! makes `/run/user/<id>` (`XDG_RUNTIME_DIR`) and hands the screen and
//! keyboard to the desktop through libseat. `wayland = true` adds exactly the
//! pieces that takes, as if they were written in the config by hand, so
//! `bunny plan` and `bunny diff` show them like any other setting, marked
//! "from [desktop]". A `[pkg]` entry of your own for one of these packages
//! always wins.
//!
//! Per-package flags rather than a global `USE=elogind` or Gentoo's desktop
//! profile: those rebuild every installed package that has the flag (or, for
//! the profile, turn on dozens of other flags too).
//!
//! One flag is global: `wayland`. Every program that can draw on Wayland
//! (Mesa, GTK, Qt, terminals, browsers) needs it, and the minimal profile
//! leaves it off, so without it apps fail with "The DISPLAY environment
//! variable is missing" or "EGL: Failed to initialize". It goes into
//! make.conf through `[build]` ([`crate::make_conf::Build::added_use`]), on
//! top of your own flags; `"-wayland"` in `[build] use` keeps it off. See
//! "Desktop" in docs/DESIGN.md.

use serde::Deserialize;

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Desktop {
    /// Set up what any Wayland desktop needs: elogind logins and seats.
    #[serde(default)]
    pub wayland: bool,
    /// Apps start dark: the system-wide color scheme and GTK themes
    /// ([`crate::dark`]).
    #[serde(default)]
    pub dark: bool,
}

/// Packages a Wayland desktop needs installed (kept in the world set).
const PACKAGES: &[&str] = &["sys-apps/dbus", "sys-auth/elogind"];

/// USE flags a Wayland desktop needs: logins go through elogind (so it makes
/// `XDG_RUNTIME_DIR`), and libseat can ask elogind for the screen.
const USE_FLAGS: &[(&str, &[&str])] = &[
    ("sys-auth/pambase", &["elogind"]),
    ("sys-auth/seatd", &["elogind"]),
];

/// What `dark` needs: dconf (where the setting lives) and the portal that
/// tells apps about it.
const DARK_PACKAGES: &[&str] = &[
    "gnome-base/dconf",
    "sys-apps/xdg-desktop-portal",
    "sys-apps/xdg-desktop-portal-gtk",
];

/// Global USE flags a Wayland desktop needs, for every package that has
/// them.
const GLOBAL_USE: &[&str] = &["wayland"];

/// Services a Wayland desktop needs at boot.
const SERVICES: &[&str] = &["dbus", "elogind"];

impl Desktop {
    pub fn packages(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.wayland {
            out.extend_from_slice(PACKAGES);
        }
        if self.dark {
            out.extend_from_slice(DARK_PACKAGES);
        }
        out
    }

    pub fn use_flags(&self) -> &'static [(&'static str, &'static [&'static str])] {
        if self.wayland {
            USE_FLAGS
        } else {
            &[]
        }
    }

    /// Global USE flags (make.conf), on top of `[build] use`.
    pub fn global_use(&self) -> &'static [&'static str] {
        if self.wayland {
            GLOBAL_USE
        } else {
            &[]
        }
    }

    pub fn services(&self) -> &'static [&'static str] {
        if self.wayland {
            SERVICES
        } else {
            &[]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_adds_nothing() {
        let d = Desktop::default();
        assert!(d.packages().is_empty());
        assert!(d.use_flags().is_empty());
        assert!(d.global_use().is_empty());
        assert!(d.services().is_empty());
    }

    #[test]
    fn wayland_adds_elogind_logins_and_seats() {
        let d = Desktop {
            wayland: true,
            dark: false,
        };
        assert_eq!(d.services(), ["dbus", "elogind"]);
        assert_eq!(d.packages(), ["sys-apps/dbus", "sys-auth/elogind"]);
        let atoms: Vec<&str> = d.use_flags().iter().map(|(a, _)| *a).collect();
        assert_eq!(atoms, ["sys-auth/pambase", "sys-auth/seatd"]);
        assert_eq!(d.global_use(), ["wayland"]);
    }

    #[test]
    fn dark_adds_dconf_and_the_portals_only() {
        let d = Desktop {
            wayland: false,
            dark: true,
        };
        assert_eq!(d.packages(), DARK_PACKAGES);
        assert!(d.use_flags().is_empty());
        assert!(d.services().is_empty());
    }
}
