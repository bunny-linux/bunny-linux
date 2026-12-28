//! Whether the computer needs a restart to use what's installed: a kernel
//! newer than the running one, or an NVIDIA driver whose loaded version
//! isn't the one installed (the old driver keeps running, and programs
//! built against the new one can fail with "API mismatch").
//!
//! `bunny status` shows it, and `bunny apply`/`update` say it at the end.
//! Information only: bunny never restarts the computer itself.

use std::path::Path;

#[derive(Debug, PartialEq)]
pub enum Reason {
    /// A newer kernel is installed than the one running.
    Kernel { running: String, newest: String },
    /// The NVIDIA driver loaded isn't the version installed.
    Nvidia { loaded: String, installed: String },
}

/// What needs a restart on the system at `root`, with `running` the running
/// kernel's version (`uname -r`).
pub fn check(root: &Path, running: &str) -> Vec<Reason> {
    let mut out = Vec::new();
    if let Some(newest) = newest_kernel(root) {
        if !running.is_empty() && newest != running && newer(&newest, running) {
            out.push(Reason::Kernel {
                running: running.to_string(),
                newest,
            });
        }
    }
    if let (Some(loaded), Some(installed)) = (loaded_nvidia(root), installed_nvidia(root)) {
        if loaded != installed {
            out.push(Reason::Nvidia { loaded, installed });
        }
    }
    out
}

/// The same for the computer bunny runs on. Empty inside a chroot (during
/// `bunny install` the running kernel is the live USB's, not this system's).
pub fn on_this_computer() -> Vec<Reason> {
    if in_chroot() {
        return Vec::new();
    }
    let running = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    check(Path::new("/"), running.trim())
}

/// One line per reason, for `bunny status` and the end of a switch.
pub fn words(reasons: &[Reason]) -> Vec<String> {
    let admin = crate::security::admin();
    reasons
        .iter()
        .map(|r| match r {
            Reason::Kernel { running, newest } => format!(
                "Restart to use the new kernel ({newest}; this one is {running}): {admin} reboot"
            ),
            Reason::Nvidia { loaded, installed } => format!(
                "Restart to use the new NVIDIA driver ({installed}; {loaded} is still loaded): \
                 {admin} reboot"
            ),
        })
        .collect()
}

/// How the version of the Fortnite start's kernel ends (the Guide's "Play
/// Fortnite" page). It has its own start entry next to Bunny's, so it's
/// never "the new kernel" to restart into, however high its number is.
const FORTNITE_KERNEL: &str = "-cachyos-eac";

/// The newest kernel with drivers in `/lib/modules` that is still
/// installed, leaving out the Fortnite start's own. A folder alone isn't enough: `depmod` writes `modules.dep`
/// and no package owns it, so it stays behind when a kernel is removed
/// (going back to an older one), and the reminder would never go away. So
/// a version counts when its kernel is there too: Gentoo's distribution
/// kernels keep a copy at `/lib/modules/<version>/vmlinuz`, and every
/// kernel has `/boot/vmlinuz-<version>` (or `kernel-<version>`). When no
/// version has a kernel bunny can find (a layout it doesn't know, or
/// `/boot` not mounted), the folders count, as before.
fn newest_kernel(root: &Path) -> Option<String> {
    let with_drivers: Vec<String> = std::fs::read_dir(root.join("lib/modules"))
        .ok()?
        .flatten()
        .filter(|e| e.path().join("modules.dep").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|version| !version.ends_with(FORTNITE_KERNEL))
        .collect();
    let boot: Vec<String> = std::fs::read_dir(root.join("boot"))
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let installed: Vec<&String> = with_drivers
        .iter()
        .filter(|v| has_kernel(root, v, &boot))
        .collect();
    let pick = if installed.is_empty() {
        with_drivers.iter().collect()
    } else {
        installed
    };
    pick.into_iter()
        .max_by(|a, b| numbers(a).cmp(&numbers(b)).then_with(|| a.cmp(b)))
        .cloned()
}

/// Whether kernel `version` itself is installed, not only its drivers.
fn has_kernel(root: &Path, version: &str, boot: &[String]) -> bool {
    if root
        .join("lib/modules")
        .join(version)
        .join("vmlinuz")
        .is_file()
    {
        return true;
    }
    boot.iter().any(|name| {
        ["vmlinuz-", "kernel-"].iter().any(|kind| {
            name.strip_prefix(kind)
                .and_then(|rest| rest.strip_prefix(version))
                // 6.18.6 mustn't match vmlinuz-6.18.67, nor 6.12 match
                // 6.12.1: only an end, a `-suffix`, or installkernel's
                // `.old` may follow.
                .is_some_and(|tail| tail.is_empty() || tail.starts_with('-') || tail == ".old")
        })
    })
}

/// Whether version `a` is newer than `b`, by their numbers (6.18.10 > 6.18.9).
fn newer(a: &str, b: &str) -> bool {
    numbers(a) > numbers(b)
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect()
}

/// The loaded NVIDIA driver's version, if one is loaded.
fn loaded_nvidia(root: &Path) -> Option<String> {
    let v = std::fs::read_to_string(root.join("sys/module/nvidia/version")).ok()?;
    let v = v.trim();
    (!v.is_empty()).then(|| v.to_string())
}

/// The installed nvidia-drivers package's version, without Gentoo's
/// revision (`580.95.05-r1` → `580.95.05`).
fn installed_nvidia(root: &Path) -> Option<String> {
    std::fs::read_dir(root.join("var/db/pkg/x11-drivers"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let version = name.strip_prefix("nvidia-drivers-")?;
            Some(match version.rsplit_once("-r") {
                Some((v, rev)) if rev.chars().all(|c| c.is_ascii_digit()) => v.to_string(),
                _ => version.to_string(),
            })
        })
        .max_by_key(|v| numbers(v))
}

/// Whether bunny runs in a chroot: `/` isn't the first process's root.
/// Needs root to tell; otherwise it says no.
fn in_chroot() -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata("/"), std::fs::metadata("/proc/1/root/.")) {
        (Ok(here), Ok(init)) => here.dev() != init.dev() || here.ino() != init.ino(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kernel(root: &Path, version: &str) {
        let dir = root.join("lib/modules").join(version);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("modules.dep"), "").unwrap();
    }

    #[test]
    fn a_newer_kernel_needs_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        kernel(dir.path(), "6.18.67-gentoo-dist");
        kernel(dir.path(), "6.18.68-gentoo-dist");
        assert_eq!(
            check(dir.path(), "6.18.67-gentoo-dist"),
            vec![Reason::Kernel {
                running: "6.18.67-gentoo-dist".into(),
                newest: "6.18.68-gentoo-dist".into()
            }]
        );
        assert!(check(dir.path(), "6.18.68-gentoo-dist").is_empty());
    }

    #[test]
    fn versions_compare_by_number_not_by_letter() {
        let dir = tempfile::tempdir().unwrap();
        kernel(dir.path(), "6.18.9-gentoo-dist");
        kernel(dir.path(), "6.18.10-gentoo-dist");
        assert!(check(dir.path(), "6.18.10-gentoo-dist").is_empty());
        assert_eq!(check(dir.path(), "6.18.9-gentoo-dist").len(), 1);
    }

    #[test]
    fn an_older_kernel_picked_on_purpose_is_also_reported() {
        // Started from "Other kernels" in the menu: the newest is still
        // newer than the running one, so status says so.
        let dir = tempfile::tempdir().unwrap();
        kernel(dir.path(), "6.12.58-gentoo-dist");
        kernel(dir.path(), "6.18.67-gentoo-dist");
        assert_eq!(check(dir.path(), "6.12.58-gentoo-dist").len(), 1);
    }

    #[test]
    fn a_running_kernel_newer_than_the_installed_ones_is_fine() {
        // A live USB or a hand-built kernel outside /lib/modules.
        let dir = tempfile::tempdir().unwrap();
        kernel(dir.path(), "6.12.58-gentoo-dist");
        assert!(check(dir.path(), "6.18.67-gentoo-dist").is_empty());
    }

    /// Seen on a laptop on December 28: status asked for a restart into the
    /// Fortnite kernel at every look, and restarting never made it go away.
    #[test]
    fn the_fortnite_starts_kernel_is_not_a_newer_kernel() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        kernel(r, "6.18.67-gentoo-dist");
        kernel(r, "7.4.0-5-cachyos-eac");
        assert!(check(r, "6.18.67-gentoo-dist").is_empty());
        // In the Fortnite start itself, there's nothing to say either.
        assert!(check(r, "7.4.0-5-cachyos-eac").is_empty());
        // A new kernel of Bunny's own still gets its reminder.
        kernel(r, "6.18.68-gentoo-dist");
        assert_eq!(check(r, "6.18.67-gentoo-dist").len(), 1);
    }

    #[test]
    fn folders_without_drivers_dont_count() {
        let dir = tempfile::tempdir().unwrap();
        kernel(dir.path(), "6.18.67-gentoo-dist");
        std::fs::create_dir_all(dir.path().join("lib/modules/6.18.99-leftover")).unwrap();
        assert!(check(dir.path(), "6.18.67-gentoo-dist").is_empty());
    }

    /// Going back to an older kernel leaves the newer one's folder (with
    /// `modules.dep`, which no package owns): it isn't a reason to restart.
    #[test]
    fn a_removed_kernels_leftover_folder_doesnt_count() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        kernel(r, "6.18.67-gentoo-dist");
        kernel(r, "6.18.68-gentoo-dist");
        std::fs::write(r.join("lib/modules/6.18.67-gentoo-dist/vmlinuz"), "k").unwrap();
        // 6.18.68 was removed: its folder stays, its kernel is gone.
        assert!(check(r, "6.18.67-gentoo-dist").is_empty());
        // Installed again (Gentoo's copy, or /boot's): the reminder is back.
        std::fs::create_dir_all(r.join("boot")).unwrap();
        std::fs::write(r.join("boot/vmlinuz-6.18.68-gentoo-dist"), "k").unwrap();
        assert_eq!(check(r, "6.18.67-gentoo-dist").len(), 1);
    }

    /// `/boot`'s names, with what may follow the version.
    #[test]
    fn a_kernel_in_boot_is_matched_by_its_whole_version() {
        let boot: Vec<String> = [
            "vmlinuz-6.18.67-gentoo-dist.old",
            "kernel-6.12.1",
            "vmlinuz-6.18.67",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        assert!(has_kernel(r, "6.18.67-gentoo-dist", &boot));
        assert!(has_kernel(r, "6.12.1", &boot));
        assert!(has_kernel(r, "6.18.67", &boot));
        assert!(!has_kernel(r, "6.18.6", &boot), "6.18.6 isn't 6.18.67");
        assert!(!has_kernel(r, "6.12", &boot), "6.12 isn't 6.12.1");
    }

    /// When bunny finds no kernel files for any version (a layout it
    /// doesn't know, /boot not mounted), the folders count, as before.
    #[test]
    fn without_any_kernel_files_the_folders_count() {
        let dir = tempfile::tempdir().unwrap();
        kernel(dir.path(), "6.18.67-gentoo-dist");
        kernel(dir.path(), "6.18.68-gentoo-dist");
        assert_eq!(check(dir.path(), "6.18.67-gentoo-dist").len(), 1);
    }

    #[test]
    fn a_new_nvidia_driver_needs_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("sys/module/nvidia")).unwrap();
        std::fs::write(dir.path().join("sys/module/nvidia/version"), "580.95.05\n").unwrap();
        std::fs::create_dir_all(
            dir.path()
                .join("var/db/pkg/x11-drivers/nvidia-drivers-580.105.08-r1"),
        )
        .unwrap();
        assert_eq!(
            check(dir.path(), ""),
            vec![Reason::Nvidia {
                loaded: "580.95.05".into(),
                installed: "580.105.08".into()
            }]
        );
        // The same version loaded: nothing to say.
        std::fs::write(dir.path().join("sys/module/nvidia/version"), "580.105.08\n").unwrap();
        assert!(check(dir.path(), "").is_empty());
    }

    #[test]
    fn no_nvidia_driver_loaded_says_nothing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(
            dir.path()
                .join("var/db/pkg/x11-drivers/nvidia-drivers-580.105.08"),
        )
        .unwrap();
        assert!(check(dir.path(), "").is_empty());
    }

    #[test]
    fn the_words_say_what_to_run() {
        let lines = words(&[Reason::Kernel {
            running: "6.18.67-gentoo-dist".into(),
            newest: "6.18.68-gentoo-dist".into(),
        }]);
        assert!(lines[0].starts_with("Restart to use the new kernel (6.18.68-gentoo-dist; this one is 6.18.67-gentoo-dist): "));
        assert!(lines[0].ends_with(" reboot"));
    }
}
