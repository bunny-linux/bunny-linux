//! Every start waits until udev answers, so no driver is missed.
//!
//! udev loads the driver for each device. Gentoo's `udev` service starts it
//! in the background and doesn't wait until it listens. The next service,
//! `udev-trigger`, then asks it to go through the devices that are already
//! there. On a busy start that request came first and was lost: the system
//! came up without its network card's and graphics card's drivers (five of
//! about thirteen installed systems on December 24, with three VMs at once
//! on the test machine).
//!
//! OpenRC reads a service's `/etc/conf.d` file as part of the service, and
//! runs a `start_post` it finds there before any service that needs this
//! one. So bunny puts the wait there, and Gentoo's own files stay as they
//! are. If a later `udev` service brings its own `start_post`, that one wins.

use std::path::Path;

use anyhow::{Context, Result};

/// Gentoo's service (sys-fs/udev-init-scripts).
const SERVICE: &str = "etc/init.d/udev";
/// Its settings, where the wait goes.
pub const SETTINGS: &str = "etc/conf.d/udev";
/// The wait. When udev never comes up, a start gives up after about ten
/// seconds and goes on without it after that. The live USB gets the same file
/// (`tools/build-iso.sh`).
pub const WAIT: &str = include_str!("udev_ready.conf");

/// Whether `root` still needs the wait: its udev service starts udev in the
/// background, and neither the service nor its settings do something of
/// their own afterwards.
pub fn needed(root: &Path) -> bool {
    let read = |path| std::fs::read_to_string(root.join(path)).unwrap_or_default();
    let service = read(SERVICE);
    service.contains("command_background=")
        && !service.contains("start_post()")
        && !read(SETTINGS).contains("start_post()")
}

/// The plan's lines for it.
pub fn render() -> String {
    format!(
        "Drivers at every start:\n  + wait until udev, which loads them, is ready \
         (/{SETTINGS})\n    Without it, a busy start can miss some: no network card, for \
         example.\n    The file is backed up first, and undoing this change puts it back.\n\n"
    )
}

/// Adds the wait to udev's settings, with a copy of the file in `backup`
/// first. It counts from the next start.
pub fn apply(root: &Path, backup: &Path) -> Result<()> {
    let path = root.join(SETTINGS);
    let mut text = String::new();
    if path.exists() {
        text = std::fs::read_to_string(&path)
            .with_context(|| format!("Couldn't read {}", path.display()))?;
        let copy = backup.join(SETTINGS);
        if let Some(dir) = copy.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Couldn't create {}", dir.display()))?;
        }
        std::fs::copy(&path, &copy)
            .with_context(|| format!("Couldn't back up {}", path.display()))?;
    }
    text.push_str(WAIT);
    std::fs::write(&path, text).with_context(|| format!("Couldn't write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gentoo(service: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for d in ["etc/init.d", "etc/conf.d"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        std::fs::write(dir.path().join(SERVICE), service).unwrap();
        std::fs::write(dir.path().join(SETTINGS), "# udev_opts=\"\"\n").unwrap();
        dir
    }

    #[test]
    fn gentoos_service_gets_the_wait_once_and_keeps_its_settings() {
        let root = gentoo("command_background=yes\nstart_pre() {\n}\n");
        let backup = tempfile::tempdir().unwrap();
        assert!(needed(root.path()));
        apply(root.path(), backup.path()).unwrap();
        let text = std::fs::read_to_string(root.path().join(SETTINGS)).unwrap();
        assert!(text.starts_with("# udev_opts=\"\"\n"), "{text}");
        assert!(text.contains("udevadm control --ping"), "{text}");
        assert!(!needed(root.path()));
        assert_eq!(
            std::fs::read_to_string(backup.path().join(SETTINGS)).unwrap(),
            "# udev_opts=\"\"\n"
        );
    }

    #[test]
    fn a_service_that_waits_by_itself_or_isnt_there_is_left_alone() {
        assert!(!needed(
            gentoo("command_background=yes\nstart_post() {\n}\n").path()
        ));
        assert!(!needed(gentoo("command_args=--daemon\n").path()));
        assert!(!needed(tempfile::tempdir().unwrap().path()));
    }

    #[test]
    fn your_own_start_post_is_kept() {
        let root = gentoo("command_background=yes\n");
        std::fs::write(root.path().join(SETTINGS), "start_post() { true; }\n").unwrap();
        assert!(!needed(root.path()));
    }
}
