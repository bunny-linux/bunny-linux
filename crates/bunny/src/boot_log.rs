//! What the kernel said about the last start, for `bunny status` (roadmap
//! 19a, part 2): a crash in an earlier start, a hardware error the
//! processor reported, and firmware a driver asked for but didn't get.
//!
//! - **A crash.** When Linux panics or oopses, it can leave its last
//!   messages with the firmware (EFI variables) or in memory that survives
//!   a restart (ramoops). The next start shows them as files in
//!   `/sys/fs/pstore` (`dmesg-efi-…`, `dmesg-ramoops-…`), and they stay
//!   until someone removes them, which also frees the firmware's small
//!   storage. On the G16 (December 16) that was "Kernel panic - not
//!   syncing: Timeout: Not all CPUs entered broadcast exception handler".
//! - **A machine check.** The processor's own error report. At start, the
//!   kernel logs one the processor kept from before the restart:
//!   "mce: [Hardware Error]: Machine check events logged".
//! - **Firmware that didn't load.** "Direct firmware load for <file> failed
//!   with error -2" (or, on newer kernels, "firmware: failed to load <file>
//!   (-2)"). A file that isn't installed at all is a problem; one that is
//!   installed was asked for before the disk was ready (from the startup
//!   image), which is often harmless.
//!
//! Both sources need root: `/sys/fs/pstore` is root's only, and the kernel
//! log (`/dev/kmsg`, and the copy OpenRC's `bootmisc` saves in
//! `/var/log/dmesg`) usually is too. Run as your user, `bunny status` says
//! that `doas bunny status` checks these as well.

use std::collections::BTreeSet;
use std::io::{ErrorKind, Read};
use std::path::Path;

const PSTORE: &str = "sys/fs/pstore";
const KMSG: &str = "dev/kmsg";
const SAVED_DMESG: &str = "var/log/dmesg";

/// A crash the kernel kept from an earlier start.
#[derive(Debug, Clone, PartialEq)]
pub struct Crash {
    /// "panic" or "oops".
    pub kind: &'static str,
    /// When it was recorded (seconds since 1970), if known.
    pub when: Option<i64>,
    /// The kernel's own one-line reason, if found ("Kernel panic - not
    /// syncing: …", "BUG: …").
    pub reason: Option<String>,
}

/// A firmware file a driver asked for and didn't get.
#[derive(Debug, Clone, PartialEq)]
pub struct Firmware {
    /// The driver that asked (the first word of its message: "iwlwifi").
    pub driver: String,
    /// The file, as the kernel names it ("i915/adlp_dmc.bin").
    pub file: String,
    /// It's in /lib/firmware now: it was asked for before the disk was
    /// ready. Information only.
    pub installed: bool,
    /// The Gentoo package that normally has it.
    pub package: &'static str,
    /// That package is installed (so the file is newer than it, or left
    /// out of it).
    pub have_package: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct BootLog {
    /// Crashes kept in pstore, newest first.
    pub crashes: Vec<Crash>,
    /// The kernel logged a machine check (a hardware error) this start.
    pub machine_check: bool,
    /// Firmware that didn't load, sorted by file, each once.
    pub firmware: Vec<Firmware>,
    /// Some of it couldn't be read without root (pstore or the kernel log).
    pub needs_root: bool,
}

impl BootLog {
    /// Something here needs a look (installed firmware asked for early, and
    /// "needs root", don't).
    pub fn has_problems(&self) -> bool {
        !self.crashes.is_empty() || self.machine_check || self.firmware.iter().any(|f| !f.installed)
    }
}

pub fn check(root: &Path) -> BootLog {
    let mut log = BootLog::default();
    match crashes(root) {
        Ok(found) => log.crashes = found,
        Err(e) if e.kind() == ErrorKind::PermissionDenied => log.needs_root = true,
        Err(_) => {}
    }
    let (text, denied) = kernel_log(root);
    if text.is_empty() && denied {
        log.needs_root = true;
    }
    log.machine_check = text.contains("Machine check events logged");
    log.firmware = firmware(root, &text);
    log
}

/// The crashes in pstore. Each crash is split into parts (`Part1` is its
/// last messages); only `Part1` counts, so one crash is one entry.
fn crashes(root: &Path) -> std::io::Result<Vec<Crash>> {
    let dir = match std::fs::read_dir(root.join(PSTORE)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut found = Vec::new();
    for entry in dir.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("dmesg-") {
            continue;
        }
        let path = entry.path();
        let text = match std::fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return Err(e),
            Err(_) => continue,
        };
        let Some(kind) = header(&text) else {
            continue;
        };
        let when = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        found.push(Crash {
            kind,
            when,
            reason: reason(&text),
        });
    }
    found.sort_by_key(|c| std::cmp::Reverse(c.when));
    Ok(found)
}

/// "Panic#1 Part1" or "Oops#2 Part1" near the top of a pstore record
/// (ramoops puts a "====…" line first). Other reasons (a clean shutdown,
/// an emergency restart) and later parts aren't crashes to report.
fn header(text: &str) -> Option<&'static str> {
    let line = text.lines().take(3).find(|l| l.contains('#'))?.trim();
    let (reason, part) = line.split_once('#')?;
    let (_, part) = part.split_once(' ')?;
    if part.trim() != "Part1" {
        return None;
    }
    match reason {
        "Panic" => Some("panic"),
        "Oops" => Some("oops"),
        _ => None,
    }
}

/// The kernel's one-line reason, from the record's text.
fn reason(text: &str) -> Option<String> {
    const MARKERS: [&str; 5] = [
        "Kernel panic - not syncing: ",
        "BUG: ",
        "Oops: ",
        "general protection fault",
        "Unable to handle",
    ];
    for marker in MARKERS {
        if let Some(line) = text.lines().find(|l| l.contains(marker)) {
            let at = line.find(marker)?;
            let mut said = line[at..]
                .trim()
                .trim_end_matches("]---")
                .trim()
                .to_string();
            if said.chars().count() > 110 {
                said = said.chars().take(107).collect::<String>() + "...";
            }
            return Some(said);
        }
    }
    None
}

/// The kernel's messages from this start: `/dev/kmsg` (read without
/// waiting for more) and OpenRC's saved copy, together. The second value
/// says a source was there but couldn't be read without root.
fn kernel_log(root: &Path) -> (String, bool) {
    let mut text = String::new();
    let mut denied = false;
    match read_kmsg(&root.join(KMSG)) {
        Ok(t) => text.push_str(&t),
        Err(e) => denied |= e.kind() == ErrorKind::PermissionDenied,
    }
    match std::fs::read(root.join(SAVED_DMESG)) {
        Ok(bytes) => {
            text.push('\n');
            text.push_str(&String::from_utf8_lossy(&bytes));
        }
        Err(e) => denied |= e.kind() == ErrorKind::PermissionDenied,
    }
    (text, denied)
}

/// Reads every record `/dev/kmsg` still has, without waiting for new ones.
/// Records look like `6,1234,5678,-;message`; lines that start with a space
/// are details of the record before (skipped). A test's fake root has a
/// plain file there, which reads the same way.
fn read_kmsg(path: &Path) -> std::io::Result<String> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)?;
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            // A record was overwritten while reading: go on with the next.
            Err(e) if e.raw_os_error() == Some(libc::EPIPE) => continue,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if raw.is_empty() => return Err(e),
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&raw);
    let mut out = String::new();
    for line in text.lines() {
        if line.starts_with(' ') {
            continue;
        }
        let message = match line.split_once(';') {
            Some((head, rest)) if head.split(',').all(|p| !p.is_empty()) && head.contains(',') => {
                rest
            }
            _ => line,
        };
        out.push_str(message);
        out.push('\n');
    }
    Ok(out)
}

/// The firmware files that failed to load, each once.
fn firmware(root: &Path, log: &str) -> Vec<Firmware> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let lines: Vec<&str> = log.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        let Some((driver, file, error)) = firmware_line(line) else {
            continue;
        };
        if error != -2 || !seen.insert(file.clone()) {
            continue;
        }
        if loaded_another(line, &lines[at + 1..]) {
            // The same device says, further down, that it loaded firmware:
            // it asked for the newest version first and took the one that's
            // installed (the G16's Wi-Fi, December 17: "…-c99.ucode failed",
            // then "loaded firmware version 101…").
            continue;
        }
        if !on_disk(root, &file) && newer_than_installed(root, &file) {
            // The driver tried a newer version first and took an older one
            // that's installed (iwlwifi, GPU drivers): not a problem.
            continue;
        }
        let driver = if is_regulatory(&file) {
            // The kernel's Wi-Fi code (cfg80211) asks for the list of what
            // each country allows at every start, through a stand-in driver
            // ("faux_driver" since Linux 6.14). Without Wi-Fi it doesn't
            // matter; with it, Wi-Fi keeps to the strictest rules.
            if !has_wifi(root) {
                continue;
            }
            "Wi-Fi's country rules".to_string()
        } else {
            driver
        };
        out.push(Firmware {
            installed: on_disk(root, &file),
            package: package_for(&file),
            have_package: installed(root, package_for(&file)),
            driver,
            file,
        });
    }
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

/// One kernel message without the time a saved log has in front
/// ("[    3.141592] ") or the record header of /dev/kmsg ("4,701,4000001,-;").
fn message_of(line: &str) -> &str {
    let line = line.trim_start();
    let line = match line.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or(line, |(_, m)| m),
        None => line,
    };
    match line.split_once(';') {
        Some((header, m))
            if header
                .chars()
                .all(|c| c.is_ascii_digit() || ",-".contains(c)) =>
        {
            m
        }
        _ => line,
    }
    .trim()
}

/// Whether the device that failed to load a file in `failed` says in a
/// `later` message that it loaded firmware after all (another version).
/// The device is what the message starts with: "iwlwifi 0000:00:14.3:".
fn loaded_another(failed: &str, later: &[&str]) -> bool {
    let message = message_of(failed);
    let Some(at) = message
        .find("Direct firmware load for ")
        .or_else(|| message.find("firmware: failed to load "))
    else {
        return false;
    };
    let device = message[..at].trim();
    // A driver name and its device, not a bare word that many lines share.
    if device.split_whitespace().count() < 2 {
        return false;
    }
    later.iter().any(|line| {
        message_of(line)
            .strip_prefix(device)
            .is_some_and(|rest| rest.to_lowercase().contains("loaded firmware"))
    })
}

/// (driver, file, error) from one kernel message, if it's a firmware load
/// that failed.
fn firmware_line(line: &str) -> Option<(String, String, i32)> {
    // Without the "[    3.141592] " time a saved log has.
    let message = match line.trim_start().strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or(line, |(_, m)| m),
        None => line,
    }
    .trim();
    let (before, file, error) = if let Some(at) = message.find("Direct firmware load for ") {
        let rest = &message[at + "Direct firmware load for ".len()..];
        let (file, rest) = rest.split_once(" failed with error ")?;
        (&message[..at], file, rest.trim().parse().ok()?)
    } else {
        let at = message.find("firmware: failed to load ")?;
        let rest = &message[at + "firmware: failed to load ".len()..];
        let (file, rest) = rest.split_once(" (")?;
        let error = rest.trim_end_matches(')').trim().parse().ok()?;
        (&message[..at], file, error)
    };
    let driver = before
        .split_whitespace()
        .next()
        .unwrap_or("a driver")
        .trim_end_matches(':')
        .to_string();
    Some((driver, file.trim().to_string(), error))
}

/// Whether the file is installed, as it is or compressed.
fn on_disk(root: &Path, file: &str) -> bool {
    let base = root.join("lib/firmware").join(file);
    ["", ".xz", ".zst"].iter().any(|ext| {
        let mut p = base.clone().into_os_string();
        p.push(ext);
        Path::new(&p).exists()
    })
}

/// "iwlwifi-so-a0-gf-a0-89.ucode" when "iwlwifi-so-a0-gf-a0-86.ucode" is
/// installed: a file named like it, but with another number at the end.
fn newer_than_installed(root: &Path, file: &str) -> bool {
    let Some(stem) = numbered_stem(file) else {
        return false;
    };
    let path = root.join("lib/firmware").join(file);
    let (Some(dir), Some(_)) = (path.parent(), path.file_name()) else {
        return false;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    let wanted = Path::new(stem)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned());
    let Some(wanted) = wanted else {
        return false;
    };
    entries.flatten().any(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        numbered_stem(&name).is_some_and(|s| s == wanted)
    })
}

/// The name without its version number at the end: "iwlwifi-x-89.ucode"
/// → "iwlwifi-x-", "i915/tgl_guc_70.bin" → "i915/tgl_guc_". `None` when
/// it has no number there.
fn numbered_stem(file: &str) -> Option<&str> {
    let mut name = file;
    for ext in [".xz", ".zst"] {
        name = name.strip_suffix(ext).unwrap_or(name);
    }
    let without_ext = match name.rsplit_once('.') {
        Some((stem, ext)) if !ext.chars().all(|c| c.is_ascii_digit()) => stem,
        _ => name,
    };
    let digits = without_ext.len()
        - without_ext
            .trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')
            .len();
    let stem = &without_ext[..without_ext.len() - digits];
    let number = &without_ext[stem.len()..];
    // Intel's newer Wi-Fi names put a "c" before the number ("-c99", next
    // to the older "-101"): the same family of files.
    let stem = match stem.strip_suffix('c') {
        Some(family) if family.ends_with(['-', '_']) => family,
        _ => stem,
    };
    let first = number.split('.').next().unwrap_or("");
    // A version: 1 to 3 digits, no leading zero ("89", "70.1.1"). "0041"
    // is a part of a hardware ID (Bluetooth's ibt-0040-0041), not a version.
    if first.is_empty() || first.len() > 3 || (first.len() > 1 && first.starts_with('0')) {
        return None;
    }
    stem.ends_with(['-', '_']).then_some(stem)
}

/// Which Gentoo package normally has a firmware file.
fn package_for(file: &str) -> &'static str {
    if is_regulatory(file) {
        "net-wireless/wireless-regdb"
    } else if file.starts_with("intel/sof") || file.starts_with("intel/avs") {
        "sys-firmware/sof-firmware"
    } else {
        "sys-kernel/linux-firmware"
    }
}

/// The Wi-Fi country rules (`regulatory.db` and its signature).
fn is_regulatory(file: &str) -> bool {
    file == "regulatory.db" || file == "regulatory.db.p7s"
}

/// Whether the computer has a Wi-Fi device (`/sys/class/ieee80211/phy0`…).
fn has_wifi(root: &Path) -> bool {
    std::fs::read_dir(root.join("sys/class/ieee80211"))
        .map(|mut d| d.next().is_some())
        .unwrap_or(false)
}

/// Whether a package is installed (its folder in Portage's list).
pub fn installed(root: &Path, package: &str) -> bool {
    let Some((category, name)) = package.split_once('/') else {
        return false;
    };
    std::fs::read_dir(root.join("var/db/pkg").join(category))
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            e.file_name()
                .to_string_lossy()
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
        })
}

/// What to say about a crash: its kind of trouble in plain words.
pub fn crash_advice(crash: &Crash) -> &'static str {
    let reason = crash.reason.as_deref().unwrap_or("");
    if reason.contains("broadcast exception handler") || reason.contains("Machine check") {
        "The processor itself reported an error (a machine check). The newest microcode \
         (bunny installs it) and a firmware (BIOS) update from the computer's maker fix many."
    } else {
        "Linux stopped to keep your files safe. If it happens again, send it with \
         `bunny report` (developer mode) or open an issue with the saved file."
    }
}

/// The commands that keep the crash's messages in /var/log/pstore and
/// remove them from the firmware's storage (so the line goes). `sh -c`
/// because your own shell can't see into /sys/fs/pstore to expand the `*`.
pub const KEEP_AND_CLEAR: [&str; 2] = [
    "doas mkdir -p /var/log/pstore",
    "doas sh -c 'mv /sys/fs/pstore/dmesg-* /var/log/pstore/'",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The G16's crash on December 16, as efi_pstore keeps it.
    const G16_PANIC: &str = "Panic#1 Part1\n\
        <4>[ 8123.456789] mce: CPUs not responding to MCE broadcast (may include false positives): 3\n\
        <0>[ 8123.456790] Kernel panic - not syncing: Timeout: Not all CPUs entered broadcast exception handler\n\
        <0>[ 8123.456800] ---[ end Kernel panic - not syncing: Timeout: Not all CPUs entered broadcast exception handler ]---\n";

    fn fake() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn write(root: &Path, path: &str, text: &str) {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn nothing_there_says_nothing() {
        let root = fake();
        let log = check(root.path());
        assert_eq!(log, BootLog::default());
        assert!(!log.has_problems());
    }

    #[test]
    fn a_crash_in_pstore() {
        let root = fake();
        let r = root.path();
        write(r, "sys/fs/pstore/dmesg-efi-176612345601001", G16_PANIC);
        // Its later part, and a clean shutdown record: not crashes.
        write(
            r,
            "sys/fs/pstore/dmesg-efi-176612345602001",
            "Panic#1 Part2\n<6>[ 8120.1] earlier messages\n",
        );
        write(
            r,
            "sys/fs/pstore/dmesg-ramoops-1",
            "====1766123456.000-C\nShutdown#1 Part1\n",
        );
        write(r, "sys/fs/pstore/console-ramoops-0", "Panic#1 Part1\n");
        let log = check(r);
        assert_eq!(log.crashes.len(), 1, "{log:?}");
        assert_eq!(log.crashes[0].kind, "panic");
        assert_eq!(
            log.crashes[0].reason.as_deref(),
            Some(
                "Kernel panic - not syncing: Timeout: Not all CPUs entered broadcast exception \
                 handler"
            )
        );
        assert!(log.crashes[0].when.is_some());
        assert!(log.has_problems());
        assert!(crash_advice(&log.crashes[0]).contains("machine check"));
    }

    #[test]
    fn an_oops_from_ramoops() {
        let root = fake();
        let r = root.path();
        write(
            r,
            "sys/fs/pstore/dmesg-ramoops-0",
            "====1766123456.000-C\nOops#1 Part1\n<1>[  12.3] BUG: kernel NULL pointer \
             dereference, address: 0000000000000008\n<4>[  12.3] Oops: 0000 [#1] PREEMPT SMP\n",
        );
        let log = check(r);
        assert_eq!(log.crashes.len(), 1);
        assert_eq!(log.crashes[0].kind, "oops");
        assert_eq!(
            log.crashes[0].reason.as_deref(),
            Some("BUG: kernel NULL pointer dereference, address: 0000000000000008")
        );
        assert!(crash_advice(&log.crashes[0]).contains("bunny report"));
    }

    #[test]
    fn a_machine_check_at_start() {
        let root = fake();
        let r = root.path();
        write(
            r,
            KMSG,
            "6,1,0,-;Linux version 6.12.0\n\
             4,520,1234567,-;mce: [Hardware Error]: Machine check events logged\n",
        );
        let log = check(r);
        assert!(log.machine_check);
        assert!(log.has_problems());
    }

    #[test]
    fn firmware_that_isnt_installed() {
        let root = fake();
        let r = root.path();
        std::fs::create_dir_all(r.join("var/db/pkg/sys-kernel/linux-firmware-20251111")).unwrap();
        write(
            r,
            KMSG,
            "3,700,4000000,-;bluetooth hci0: firmware: failed to load intel/ibt-0040-0041.sfi (-2)\n \
             SUBSYSTEM=bluetooth\n\
             4,701,4000001,-;bluetooth hci0: Direct firmware load for intel/ibt-0040-0041.sfi failed with error -2\n\
             4,702,4000002,-;snd_sof_pci_intel_mtl 0000:00:1f.3: Direct firmware load for intel/sof-ipc4/mtl/sof-mtl.ri failed with error -2\n",
        );
        // The saved copy has the same line with its time in front.
        write(
            r,
            SAVED_DMESG,
            "[    4.000001] bluetooth hci0: Direct firmware load for intel/ibt-0040-0041.sfi failed with error -2\n",
        );
        let log = check(r);
        assert_eq!(
            log.firmware,
            vec![
                Firmware {
                    driver: "bluetooth".into(),
                    file: "intel/ibt-0040-0041.sfi".into(),
                    installed: false,
                    package: "sys-kernel/linux-firmware",
                    have_package: true,
                },
                Firmware {
                    driver: "snd_sof_pci_intel_mtl".into(),
                    file: "intel/sof-ipc4/mtl/sof-mtl.ri".into(),
                    installed: false,
                    package: "sys-firmware/sof-firmware",
                    have_package: false,
                },
            ]
        );
        assert!(log.has_problems());
    }

    /// The G16's Wi-Fi (December 17): the driver asked for "…-c99.ucode",
    /// didn't find it, and loaded "…-101.ucode". `bunny status` warned
    /// about the first and told the maintainer to update. Both ways of
    /// knowing better: the device says it loaded firmware, and a file of
    /// the same family is installed.
    #[test]
    fn a_driver_that_fell_back_to_another_version_isnt_a_problem() {
        let said = "[    7.654893] iwlwifi 0000:00:14.3: Detected Intel(R) Wi-Fi 7 BE201 320MHz\n\
            [    7.655005] Loading firmware: iwlwifi-bz-b0-fm-c0-c99.ucode\n\
            [    7.655022] iwlwifi 0000:00:14.3: Direct firmware load for iwlwifi-bz-b0-fm-c0-c99.ucode failed with error -2\n\
            [    7.655075] Loading firmware: iwlwifi-bz-b0-fm-c0-101.ucode\n\
            [    7.657688] iwlwifi 0000:00:14.3: loaded firmware version 101.6ef20b19.0 bz-b0-fm-c0-101.ucode op_mode iwlmld\n";
        // 1. From the log alone (nothing in /lib/firmware to compare with).
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        assert_eq!(firmware(r, said), vec![], "it loaded another version");
        // The same failure with no later success is still a problem, and so
        // is another device's success.
        let failed_only: String = said.lines().take(3).collect::<Vec<_>>().join("\n");
        assert_eq!(firmware(r, &failed_only).len(), 1);
        let other_device = format!(
            "{failed_only}\n[    8.1] iwlwifi 0000:03:00.0: loaded firmware version 89.1 so-a0-gf-a0-89.ucode\n"
        );
        assert_eq!(firmware(r, &other_device).len(), 1);
        // /dev/kmsg's form of the same lines.
        let kmsg = "4,1,7655022,-;iwlwifi 0000:00:14.3: Direct firmware load for iwlwifi-bz-b0-fm-c0-c99.ucode failed with error -2\n\
            6,2,7657688,-;iwlwifi 0000:00:14.3: loaded firmware version 101.6ef20b19.0 bz-b0-fm-c0-101.ucode op_mode iwlmld\n";
        assert_eq!(firmware(r, kmsg), vec![]);
        // 2. From the files: "-c99" and "-101" are one family.
        write(r, "lib/firmware/iwlwifi-bz-b0-fm-c0-101.ucode.zst", "");
        assert_eq!(
            firmware(r, &failed_only),
            vec![],
            "a sibling version is installed"
        );
        assert_eq!(
            numbered_stem("iwlwifi-bz-b0-fm-c0-c99.ucode"),
            numbered_stem("iwlwifi-bz-b0-fm-c0-101.ucode")
        );
        // A "c" that's part of a word isn't a version mark.
        assert_eq!(numbered_stem("foo/misc7.bin"), None);
    }

    #[test]
    fn firmware_asked_for_early_or_a_newer_version_isnt_a_problem() {
        let root = fake();
        let r = root.path();
        write(r, "lib/firmware/i915/adlp_dmc.bin.zst", "");
        write(r, "lib/firmware/iwlwifi-so-a0-gf-a0-86.ucode.xz", "");
        write(
            r,
            KMSG,
            "4,1,1,-;i915 0000:00:02.0: Direct firmware load for i915/adlp_dmc.bin failed with error -2\n\
             4,2,2,-;iwlwifi 0000:00:14.3: Direct firmware load for iwlwifi-so-a0-gf-a0-89.ucode failed with error -2\n\
             4,3,3,-;foo 0000:00:01.0: Direct firmware load for foo/bar.bin failed with error -110\n",
        );
        let log = check(r);
        assert_eq!(log.firmware.len(), 1, "{log:?}");
        assert!(log.firmware[0].installed);
        assert_eq!(log.firmware[0].file, "i915/adlp_dmc.bin");
        assert!(!log.has_problems());
    }

    /// The test VM on December 17: cfg80211 asks for regulatory.db at every
    /// start, through "faux_driver". No Wi-Fi: nothing to say. With Wi-Fi:
    /// the right package, and a name a person understands.
    #[test]
    fn wifi_country_rules() {
        let root = fake();
        let r = root.path();
        write(
            r,
            KMSG,
            "4,1,1,-;faux_driver regulatory: Direct firmware load for regulatory.db failed with error -2\n",
        );
        assert_eq!(check(r).firmware, vec![]);
        std::fs::create_dir_all(r.join("sys/class/ieee80211/phy0")).unwrap();
        let log = check(r);
        assert_eq!(log.firmware.len(), 1);
        assert_eq!(log.firmware[0].driver, "Wi-Fi's country rules");
        assert_eq!(log.firmware[0].package, "net-wireless/wireless-regdb");
        assert!(log.has_problems());
    }

    #[test]
    fn version_numbers_at_the_end() {
        assert_eq!(
            numbered_stem("iwlwifi-so-a0-gf-a0-89.ucode"),
            Some("iwlwifi-so-a0-gf-a0-")
        );
        assert_eq!(numbered_stem("i915/tgl_guc_70.bin"), Some("i915/tgl_guc_"));
        assert_eq!(
            numbered_stem("i915/tgl_guc_70.1.1.bin"),
            Some("i915/tgl_guc_")
        );
        assert_eq!(numbered_stem("intel/ibt-0040-0041.sfi"), None);
        assert_eq!(numbered_stem("regulatory.db"), None);
        assert_eq!(numbered_stem("amdgpu/psp_13_0_4_toc.bin"), None);
    }

    #[test]
    fn installed_packages() {
        let root = fake();
        let r = root.path();
        std::fs::create_dir_all(r.join("var/db/pkg/sys-kernel/linux-firmware-20251111")).unwrap();
        std::fs::create_dir_all(r.join("var/db/pkg/sys-kernel/linux-firmware-extra-1")).unwrap();
        assert!(installed(r, "sys-kernel/linux-firmware"));
        assert!(!installed(r, "sys-firmware/sof-firmware"));
    }

    #[test]
    fn a_log_that_needs_root() {
        // Only meaningful when the tests don't run as root.
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        use std::os::unix::fs::PermissionsExt;
        let root = fake();
        let r = root.path();
        write(r, KMSG, "");
        std::fs::set_permissions(r.join(KMSG), std::fs::Permissions::from_mode(0o000)).unwrap();
        assert!(check(r).needs_root);
    }
}
