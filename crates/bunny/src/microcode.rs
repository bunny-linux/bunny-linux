//! The processor's microcode: Intel's updates for its own processors, which
//! the kernel loads from the startup image before anything else runs.
//!
//! A computer starts with the microcode its firmware (BIOS) has, often
//! months old. Gentoo's `sys-firmware/intel-microcode` has the newest, and
//! dracut puts it in the startup image, but only when the image is built
//! after the package is installed. On the G16 (December 16) it was missing
//! altogether, and the laptop crashed with a machine check ("Not all CPUs
//! entered broadcast exception handler") when the charger was pulled; the
//! newest microcode loaded once the image was rebuilt.
//!
//! bunny does two things:
//! - On an Intel computer (not a virtual machine), it installs the package
//!   (from `bunny install`, and in the plan as "from [hardware]"), unless
//!   the config allows free software only or says `microcode = false`.
//! - Whenever the package is newer than a kernel's startup image, it
//!   rebuilds that image, so the newest microcode loads from the next start.
//!
//! AMD's microcode comes with linux-firmware, which bunny already installs.

use std::path::Path;
use std::time::SystemTime;

/// Gentoo's package with Intel's microcode.
pub const INTEL: &str = "sys-firmware/intel-microcode";

/// Whether the computer at `root` has an Intel processor and isn't a
/// virtual machine (where the host loads the microcode, not the guest).
pub fn intel_cpu(root: &Path) -> bool {
    let Ok(info) = std::fs::read_to_string(root.join("proc/cpuinfo")) else {
        return false;
    };
    let field = |name: &str| {
        info.lines()
            .find(|l| l.split(':').next().is_some_and(|k| k.trim() == name))
            .and_then(|l| l.split_once(':'))
            .map(|(_, v)| v.trim().to_string())
            .unwrap_or_default()
    };
    field("vendor_id") == "GenuineIntel"
        && !field("flags").split_whitespace().any(|f| f == "hypervisor")
}

/// The microcode package this computer should have, if any: Intel's on an
/// Intel computer, unless `[hardware] microcode = false` or the config
/// allows free software only (Intel's licence isn't free).
pub fn wanted(config: &crate::config::Config, root: &Path) -> Option<&'static str> {
    let free_only = config
        .system
        .licenses
        .as_ref()
        .is_some_and(|l| l.iter().all(|x| x == "@FREE"));
    (config.hardware.microcode != Some(false) && !free_only && intel_cpu(root)).then_some(INTEL)
}

/// When `package` was installed (its entry in Portage's list of installed
/// packages is written then), if it is.
fn installed_at(root: &Path, package: &str) -> Option<SystemTime> {
    let (category, name) = package.split_once('/')?;
    std::fs::read_dir(root.join("var/db/pkg").join(category))
        .ok()?
        .flatten()
        .filter(|e| {
            let entry = e.file_name().to_string_lossy().into_owned();
            entry
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
        })
        .filter_map(|e| e.metadata().and_then(|m| m.modified()).ok())
        .max()
}

/// Whether bunny can rebuild startup images here (with dracut).
pub fn can_rebuild(root: &Path) -> bool {
    root.join("usr/bin/dracut").is_file()
}

/// The kernels whose startup image is older than the installed microcode,
/// so it isn't in them yet. Empty without the package, or without dracut
/// (another startup image tool is left to you).
pub fn stale_images(root: &Path) -> Vec<String> {
    if !can_rebuild(root) {
        return Vec::new();
    }
    let Some(installed) = installed_at(root, INTEL) else {
        return Vec::new();
    };
    crate::boot::kernels(root)
        .into_iter()
        .filter(|version| {
            std::fs::metadata(crate::boot::initramfs(root, version))
                .and_then(|m| m.modified())
                .is_ok_and(|built| built < installed)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const INTEL_LAPTOP: &str = "processor\t: 0\nvendor_id\t: GenuineIntel\n\
        cpu family\t: 6\nmodel\t\t: 197\nflags\t\t: fpu vme sse sse2 avx2\n";

    fn cpu(root: &Path, info: &str) {
        std::fs::create_dir_all(root.join("proc")).unwrap();
        std::fs::write(root.join("proc/cpuinfo"), info).unwrap();
    }

    #[test]
    fn knows_an_intel_computer_from_a_virtual_machine() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        assert!(!intel_cpu(r), "no cpuinfo: not known");
        cpu(r, INTEL_LAPTOP);
        assert!(intel_cpu(r));
        cpu(r, &INTEL_LAPTOP.replace("avx2", "avx2 hypervisor"));
        assert!(!intel_cpu(r), "a VM's microcode is the host's job");
        cpu(r, &INTEL_LAPTOP.replace("GenuineIntel", "AuthenticAMD"));
        assert!(!intel_cpu(r), "AMD's comes with linux-firmware");
    }

    #[test]
    fn wanted_on_intel_unless_turned_off_or_free_only() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        cpu(r, INTEL_LAPTOP);
        let mut config = crate::config::Config::default();
        assert_eq!(wanted(&config, r), Some(INTEL));
        config.system.licenses = Some(vec!["@FREE".into(), "@BINARY-REDISTRIBUTABLE".into()]);
        assert_eq!(wanted(&config, r), Some(INTEL));
        config.system.licenses = Some(vec!["@FREE".into()]);
        assert_eq!(wanted(&config, r), None, "Intel's licence isn't free");
        config.system.licenses = None;
        config.hardware.microcode = Some(false);
        assert_eq!(wanted(&config, r), None);
    }

    fn touch(path: &Path, at: SystemTime) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        if !path.exists() {
            std::fs::create_dir_all(path).unwrap();
        }
        std::fs::File::open(path).unwrap().set_modified(at).unwrap();
    }

    /// The G16's case: the startup image was built before the microcode
    /// was installed, so it's rebuilt; once rebuilt, nothing's left.
    #[test]
    fn an_image_older_than_the_microcode_is_rebuilt() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        let now = SystemTime::now();
        let hour = Duration::from_secs(3600);
        std::fs::create_dir_all(r.join("usr/bin")).unwrap();
        std::fs::write(r.join("usr/bin/dracut"), "").unwrap();
        std::fs::create_dir_all(r.join("lib/modules/6.18.9-gentoo-dist")).unwrap();
        std::fs::create_dir_all(r.join("boot")).unwrap();
        let image = r.join("boot/initramfs-6.18.9-gentoo-dist.img");
        std::fs::write(&image, "image").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&image)
            .unwrap()
            .set_modified(now - 2 * hour)
            .unwrap();
        assert!(stale_images(r).is_empty(), "no microcode installed");
        // A similar name doesn't count.
        touch(
            &r.join("var/db/pkg/sys-firmware/intel-microcode-tools-1.0"),
            now,
        );
        assert!(stale_images(r).is_empty());
        touch(
            &r.join("var/db/pkg/sys-firmware/intel-microcode-20261110_p20261111"),
            now - hour,
        );
        assert_eq!(stale_images(r), ["6.18.9-gentoo-dist"]);
        std::fs::File::options()
            .write(true)
            .open(&image)
            .unwrap()
            .set_modified(now)
            .unwrap();
        assert!(stale_images(r).is_empty(), "rebuilt since");
        // Without dracut, bunny can't rebuild it.
        std::fs::File::options()
            .write(true)
            .open(&image)
            .unwrap()
            .set_modified(now - 2 * hour)
            .unwrap();
        std::fs::remove_file(r.join("usr/bin/dracut")).unwrap();
        assert!(stale_images(r).is_empty());
    }
}
