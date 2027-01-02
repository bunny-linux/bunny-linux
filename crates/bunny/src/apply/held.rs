//! Finding everything `bunny.lock` holds back, not only the first package.
//!
//! emerge stops at the first package it can't have, and says nothing about
//! the next ones. A newer Firefox can need newer nspr, nss and libaom: bunny
//! used to ask about each in a round of its own (the G16, December 29). Now
//! it lifts the pins of what it found so far, asks emerge again what it would
//! do, and goes on until nothing more is held back. The pins are put back
//! before anyone is asked, so looking changes nothing.

use std::path::Path;

use anyhow::{Context, Result};

use super::{Cancelled, HeldByLock, NeedsChanges};
use crate::helper::Resolution;
use crate::lock::{lift, PIN_FILE};
use crate::lock_hold::{choices, find, Hold, LetIn};

/// Asks with `work_out`, which changes nothing. When the lock is in the way,
/// the error is [`HeldByLock`] with everything it holds back. `work_out` is
/// told whether it was asked before.
pub(super) fn ask<T>(
    root: &Path,
    dry: bool,
    work_out: &mut dyn FnMut(bool) -> Result<T>,
) -> Result<T> {
    let first = match work_out(false) {
        Err(e) if !dry => e,
        answer => return answer,
    };
    let mut holds = held_back(root, &first);
    let file = root.join(PIN_FILE);
    let Ok(pins) = std::fs::read_to_string(&file) else {
        return Err(first);
    };
    if holds.is_empty() {
        return Err(first);
    }

    // Ctrl+C stops the looking; the pins still have to go back.
    let _careful = crate::interrupt::Careful::start();
    let settings = look_further(root, &pins, &mut holds, &mut || work_out(true));
    std::fs::write(&file, &pins).context("Couldn't put the version pins back")?;
    if crate::interrupt::happened() {
        return Err(Cancelled.into());
    }
    Err(HeldByLock {
        holds,
        settings: settings?,
    }
    .into())
}

/// Adds to `holds` until emerge finds nothing more that the lock holds back.
/// Returns the settings it then still needs, if that's all it needs.
fn look_further<T>(
    root: &Path,
    pins: &str,
    holds: &mut Vec<Hold>,
    work_out: &mut dyn FnMut() -> Result<T>,
) -> Result<Option<Resolution>> {
    println!("  bunny.lock is in the way. Looking for everything it holds back…");
    loop {
        let let_in: Vec<LetIn> = holds.iter().map(|h| choices(root, h).let_in).collect();
        std::fs::write(root.join(PIN_FILE), lift(pins, &let_in))
            .context("Couldn't lift the version pins")?;
        let Err(refused) = work_out() else {
            return Ok(None);
        };
        if crate::interrupt::happened() {
            return Ok(None);
        }
        let before = holds.len();
        for hold in held_back(root, &refused) {
            if !holds.iter().any(|h| h.package == hold.package) {
                holds.push(hold);
            }
        }
        if holds.len() == before {
            return Ok(match refused.downcast::<NeedsChanges>() {
                Ok(NeedsChanges(settings)) if settings.resolved => Some(settings),
                _ => None,
            });
        }
    }
}

/// What the lock holds back, going by why there's no plan: emerge's own
/// refusal, or the one the resolver was left with after changing settings.
fn held_back(root: &Path, refused: &anyhow::Error) -> Vec<Hold> {
    if let Some(held) = refused.downcast_ref::<HeldByLock>() {
        return held.holds.clone();
    }
    match refused.downcast_ref::<NeedsChanges>() {
        Some(NeedsChanges(settings)) if !settings.resolved => find(&settings.message(root)),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apply::Refused;

    const PINS: &str = "# Managed by bunny\n>dev-libs/nspr-4.38\n>dev-libs/nss-3.120\n\
                        >media-libs/libaom-3.13\n>app-misc/tmux-3.6a\n";

    fn pinned_system() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join(PIN_FILE);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, PINS).unwrap();
        root
    }

    fn pins(root: &Path) -> String {
        std::fs::read_to_string(root.join(PIN_FILE)).unwrap()
    }

    fn hold(package: &str) -> Hold {
        Hold {
            package: package.into(),
            wanted_slot: None,
            needed_by: Some("www-client/firefox".into()),
        }
    }

    /// Like emerge for a newer Firefox: names the first of its needs that's
    /// still pinned, and has a plan (or `then`) when none is.
    fn emerge(root: &Path, then: impl Fn() -> Result<()>) -> Result<()> {
        for package in ["dev-libs/nspr", "dev-libs/nss", "media-libs/libaom"] {
            if pins(root).contains(&format!(">{package}-")) {
                return Err(HeldByLock::new(vec![hold(package)]).into());
            }
        }
        then()
    }

    #[test]
    fn finds_all_of_them_and_puts_the_pins_back() {
        let root = pinned_system();
        let err = ask(root.path(), false, &mut |_| {
            assert!(pins(root.path()).contains(">app-misc/tmux-3.6a"));
            emerge(root.path(), || Ok(()))
        })
        .unwrap_err();
        let held = err.downcast::<HeldByLock>().unwrap();
        let names: Vec<&str> = held.holds.iter().map(|h| h.package.as_str()).collect();
        assert_eq!(
            names,
            ["dev-libs/nspr", "dev-libs/nss", "media-libs/libaom"]
        );
        assert!(held.settings.is_none());
        assert_eq!(pins(root.path()), PINS);
    }

    #[test]
    fn keeps_the_settings_that_are_needed_as_well() {
        let root = pinned_system();
        let needed = Resolution {
            resolved: true,
            ..Default::default()
        };
        let err = ask(root.path(), false, &mut |_| {
            emerge(root.path(), || Err(NeedsChanges(needed.clone()).into()))
        })
        .unwrap_err();
        let held = err.downcast::<HeldByLock>().unwrap();
        assert_eq!(held.holds.len(), 3);
        assert_eq!(held.settings, Some(needed));
        assert_eq!(pins(root.path()), PINS);
    }

    #[test]
    fn stops_when_letting_it_in_doesnt_help() {
        let root = pinned_system();
        let mut asked = 0;
        let err = ask::<()>(root.path(), false, &mut |_| {
            asked += 1;
            Err(HeldByLock::new(vec![hold("dev-libs/nss")]).into())
        })
        .unwrap_err();
        assert_eq!(asked, 2);
        assert_eq!(err.downcast::<HeldByLock>().unwrap().holds.len(), 1);
        assert_eq!(pins(root.path()), PINS);
    }

    #[test]
    fn ctrl_c_while_looking_puts_the_pins_back_and_asks_nothing() {
        let root = pinned_system();
        let mut asked = 0;
        let err = ask(root.path(), false, &mut |again| {
            asked += 1;
            if again {
                crate::interrupt::press_ctrl_c_in_this_test();
            }
            emerge(root.path(), || Ok(()))
        })
        .unwrap_err();
        assert!(err.is::<Cancelled>());
        assert_eq!(asked, 2);
        assert_eq!(pins(root.path()), PINS);
    }

    #[test]
    fn another_refusal_is_passed_on_as_it_is() {
        let root = pinned_system();
        let mut asked = 0;
        let err = ask::<()>(root.path(), false, &mut |_| {
            asked += 1;
            Err(Refused("no such package".into()).into())
        })
        .unwrap_err();
        assert!(err.is::<Refused>());
        assert_eq!(asked, 1);
    }
}
