//! What went wrong at the last start, for `bunny status` (roadmap 19a).
//!
//! Tests pass in a fresh VM and still miss what real hardware does at boot:
//! the G16's console font failed at every start for days before anyone
//! noticed, and its processor ran the firmware's old microcode until it
//! crashed. bunny now reads both, without root:
//!
//! - **Services that failed to start.** OpenRC marks a service that fails
//!   while the computer starts (a runlevel change, not `rc-service` by hand)
//!   in `/run/openrc/failed/`. One that has started since (it's in
//!   `/run/openrc/started/`) isn't counted, so this is "failed at the last
//!   start, and still not running". Your per-user services (`user.<name>`)
//!   failing without elogind are harmless, so they're kept apart.
//! - **Microcode that didn't load.** On an Intel computer, the revision the
//!   processor runs (`/proc/cpuinfo`) is compared with the newest one in
//!   `/lib/firmware/intel-ucode/` for this processor. Older means the
//!   startup image doesn't have it (see `microcode.rs`).
//!
//! Part 2, in `boot_log.rs`: a crash the kernel kept from an earlier start,
//! a machine check, and firmware that didn't load (as root).

use std::path::Path;

/// Where OpenRC marks services that failed to start.
const FAILED: &str = "run/openrc/failed";
/// Where Gentoo's intel-microcode puts one file per processor.
const INTEL_UCODE: &str = "lib/firmware/intel-ucode";

#[derive(Debug, Default, PartialEq)]
pub struct LastStart {
    /// Services OpenRC couldn't start, still not running, sorted.
    pub failed: Vec<String>,
    /// Per-user services (`user.<name>`) that failed: harmless, shown as
    /// information only.
    pub user_services: Vec<String>,
    /// The processor runs older microcode than the one installed.
    pub microcode: Option<Microcode>,
    /// What the kernel said: a crash it kept, a machine check, firmware
    /// that didn't load (see `boot_log.rs`).
    pub boot_log: crate::boot_log::BootLog,
}

#[derive(Debug, PartialEq)]
pub struct Microcode {
    pub running: u32,
    pub installed: u32,
}

impl LastStart {
    /// Nothing that needs a look (per-user services don't count).
    pub fn is_empty(&self) -> bool {
        self.failed.is_empty() && self.microcode.is_none() && !self.boot_log.has_problems()
    }
}

/// Reads what went wrong. `None` when this isn't an OpenRC system that's
/// running (no `/run/openrc`), so there's nothing to say.
pub fn check(root: &Path) -> Option<LastStart> {
    if !root.join("run/openrc").is_dir() {
        return None;
    }
    let started = root.join("run/openrc/started");
    let mut names: Vec<String> = std::fs::read_dir(root.join(FAILED))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| std::fs::symlink_metadata(started.join(name)).is_err())
        .collect();
    names.sort();
    let (user_services, failed) = names.into_iter().partition(|n| n.starts_with("user."));
    Some(LastStart {
        failed,
        user_services,
        microcode: microcode(root),
        boot_log: crate::boot_log::check(root),
    })
}

/// A field of the first processor in `/proc/cpuinfo`.
fn field<'a>(info: &'a str, name: &str) -> Option<&'a str> {
    info.lines()
        .take_while(|l| !l.trim().is_empty())
        .find(|l| l.split(':').next().is_some_and(|k| k.trim() == name))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim())
}

fn number(text: &str) -> Option<u32> {
    match text.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// The running revision, when it's older than the newest installed one
/// for this processor.
fn microcode(root: &Path) -> Option<Microcode> {
    if !crate::microcode::intel_cpu(root) {
        return None;
    }
    let info = std::fs::read_to_string(root.join("proc/cpuinfo")).ok()?;
    let family = number(field(&info, "cpu family")?)?;
    let model = number(field(&info, "model")?)?;
    let stepping = number(field(&info, "stepping")?)?;
    let running = number(field(&info, "microcode")?)?;
    let file = root
        .join(INTEL_UCODE)
        .join(format!("{family:02x}-{model:02x}-{stepping:02x}"));
    let installed = newest_revision(&std::fs::read(file).ok()?)?;
    (running < installed).then_some(Microcode { running, installed })
}

/// The highest update revision in an Intel microcode file: one or more
/// updates, each a 48-byte header (revision at byte 4, total size at byte
/// 32; 0 means 2048) followed by its data.
fn newest_revision(data: &[u8]) -> Option<u32> {
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
    };
    let mut at = 0;
    let mut newest = None;
    while at + 48 <= data.len() {
        if word(at)? != 1 {
            break; // not a header (version 1): stop rather than guess
        }
        let revision = word(at + 4)?;
        newest = newest.max(Some(revision));
        let size = match word(at + 32)? {
            0 => 2048,
            n => n as usize,
        };
        if size < 48 {
            break;
        }
        at += size;
    }
    newest
}

/// What to do about a service that failed: a sentence, and the command to
/// run (shown on a line of its own, so it can be copied whole).
pub fn advice(service: &str) -> (String, String) {
    match service {
        "consolefont" => (
            "The console font loads before the graphics driver is ready on some laptops. \
             This makes it wait for the driver (then restart):"
                .into(),
            "doas bunny switch".into(),
        ),
        user if user.starts_with("user.") => (
            "OpenRC starts your per-user services at login, and they need elogind. Nothing \
             is broken; to turn them off, put this in /etc/rc.conf:"
                .into(),
            "rc_autostart_user=\"NO\"".into(),
        ),
        _ => (
            "To see why (its own log in /var/log may say more):".into(),
            format!("doas rc-service {service} start"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G16: &str = "processor\t: 0\nvendor_id\t: GenuineIntel\ncpu family\t: 6\n\
        model\t\t: 197\nmodel name\t: Intel(R) Core(TM) Ultra 9 285H\nstepping\t: 2\n\
        microcode\t: 0x11b\nflags\t\t: fpu sse2\n\nprocessor\t: 1\nmicrocode\t: 0x11b\n";

    /// One update: a 48-byte header and `size` bytes in all.
    fn update(revision: u32, size: u32) -> Vec<u8> {
        let mut out = vec![0u8; size.max(48) as usize];
        out[0..4].copy_from_slice(&1u32.to_le_bytes());
        out[4..8].copy_from_slice(&revision.to_le_bytes());
        out[32..36].copy_from_slice(&size.to_le_bytes());
        out
    }

    fn system(cpuinfo: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("proc")).unwrap();
        std::fs::write(r.join("proc/cpuinfo"), cpuinfo).unwrap();
        std::fs::create_dir_all(r.join(FAILED)).unwrap();
        dir
    }

    #[test]
    fn reads_the_newest_revision_in_a_file() {
        let mut file = update(0x118, 1024);
        file.extend(update(0x122, 0)); // 0: 2048 bytes
        file.extend(update(0x11a, 96));
        assert_eq!(newest_revision(&file), Some(0x122));
        assert_eq!(
            newest_revision(b"not microcode, but long enough to look at it......"),
            None
        );
        assert_eq!(newest_revision(&[]), None);
    }

    /// The G16 on December 16: 0x11b running, 0x122 installed.
    #[test]
    fn microcode_that_didnt_load() {
        let root = system(G16);
        let r = root.path();
        assert_eq!(check(r).unwrap().microcode, None, "no file: nothing to say");
        std::fs::create_dir_all(r.join(INTEL_UCODE)).unwrap();
        std::fs::write(r.join(INTEL_UCODE).join("06-c5-02"), update(0x122, 2048)).unwrap();
        assert_eq!(
            check(r).unwrap().microcode,
            Some(Microcode {
                running: 0x11b,
                installed: 0x122
            })
        );
        // Loaded since: nothing.
        std::fs::write(r.join("proc/cpuinfo"), G16.replace("0x11b", "0x122")).unwrap();
        assert!(check(r).unwrap().is_empty());
        // A virtual machine's microcode is the host's.
        std::fs::write(
            r.join("proc/cpuinfo"),
            G16.replace("fpu sse2", "fpu hypervisor"),
        )
        .unwrap();
        assert_eq!(check(r).unwrap().microcode, None);
    }

    #[test]
    fn services_that_failed() {
        let root = system(G16);
        let r = root.path();
        assert!(check(r).unwrap().is_empty());
        for s in ["udev-settle", "consolefont"] {
            std::os::unix::fs::symlink(format!("/etc/init.d/{s}"), r.join(FAILED).join(s)).unwrap();
        }
        assert_eq!(check(r).unwrap().failed, ["consolefont", "udev-settle"]);
        // Started since: not counted.
        std::fs::create_dir_all(r.join("run/openrc/started")).unwrap();
        std::os::unix::fs::symlink(
            "/etc/init.d/udev-settle",
            r.join("run/openrc/started/udev-settle"),
        )
        .unwrap();
        assert_eq!(check(r).unwrap().failed, ["consolefont"]);
        // Per-user services: apart, and not a problem.
        std::os::unix::fs::symlink("/etc/init.d/user", r.join(FAILED).join("user.you")).unwrap();
        let found = check(r).unwrap();
        assert_eq!(found.failed, ["consolefont"]);
        assert_eq!(found.user_services, ["user.you"]);
        assert_eq!(advice("consolefont").1, "doas bunny switch");
        assert_eq!(advice("tailscale").1, "doas rc-service tailscale start");
        assert!(advice("user.you").1.contains("rc_autostart_user"));
        // Not a running OpenRC system: nothing to say.
        std::fs::remove_dir_all(r.join("run")).unwrap();
        assert_eq!(check(r), None);
    }
}
