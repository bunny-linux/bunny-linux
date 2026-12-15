//! `[boot] loader = "limine"`: Limine as the boot menu instead of GRUB.
//!
//! Limine reads only FAT, so everything it starts must be on the EFI
//! partition. On a Bunny Linux install that partition *is* `/boot`, where
//! Gentoo's kernel installer already puts the kernels, so the menu simply
//! lists `/boot/vmlinuz-<version>` with its `/boot/initramfs-<version>.img`.
//!
//! bunny writes the whole menu, `/boot/limine/limine.conf` (`/limine/limine.conf`
//! on the partition, which Limine finds whichever way the computer starts
//! it: from its own boot entry or from the fallback path), from:
//! - the root options (`root=`, `rootflags=`, `ro`, `rd.luks.uuid=`), kept
//!   in the file's own header so the menu can be rewritten at any time;
//! - `[boot] kernel_options`;
//! - the kernels in `/boot`, newest first.
//!
//! It's rewritten after every switch, and after every kernel install by a
//! hook in `/etc/kernel/postinst.d` (Gentoo's installkernel runs those), so
//! a new kernel is in the menu even when it came from a plain `emerge`.
//!
//! Not yet (see the roadmap, "Limine first, in 0.2"): the undo entry and
//! "Earlier versions" (their kernels live in the snapshots, on btrfs, so
//! they need copies on the EFI partition), and file hashes (they come with
//! Secure Boot: without it they protect nothing, and a stale hash would stop
//! the computer from starting).

use anyhow::{Context, Result};
use std::path::Path;

/// The menu, relative to the root.
pub const CONF: &str = "boot/limine/limine.conf";
/// The kernel-install hook that rewrites the menu.
pub const HOOK: &str = "etc/kernel/postinst.d/91-bunny-limine.install";
pub const HOOK_TEXT: &str = "#!/bin/sh
# Written by bunny ([boot] loader = \"limine\" in bunny.toml).
# Limine's menu lists the kernels in /boot, so it's rewritten after each
# kernel install. A problem here never stops the kernel install: the menu
# from before still starts the kernels it lists.
command -v bunny >/dev/null 2>&1 || exit 0
bunny boot-menu || echo \"bunny couldn't update Limine's boot menu. Run: doas bunny boot-menu\" >&2
exit 0
";

const HEADER: &str = "# Limine's boot menu, written by bunny. Changes here are replaced:
# change [boot] in bunny.toml instead (bunny rewrites this after each switch
# and each kernel install).";
const ROOT_LINE: &str = "# root options: ";
const OPTIONS_LINE: &str = "# kernel options: ";

/// Whether this system starts with Limine (bunny's menu is there).
pub fn in_use(root: &Path) -> bool {
    root.join(CONF).is_file()
}

/// The options bunny sets itself, taken from a kernel command line: the root
/// filesystem and how to unlock it. Everything else is `kernel_options`.
pub fn root_options(cmdline: &str) -> String {
    cmdline
        .split_whitespace()
        .filter(|w| {
            *w == "ro"
                || *w == "rw"
                || [
                    "root=",
                    "rootflags=",
                    "rootfstype=",
                    "rd.luks.",
                    "resume=",
                    "resume_offset=",
                ]
                .iter()
                .any(|p| w.starts_with(p))
        })
        // A start from "Undo the last change" or an earlier version: the
        // menu always starts the current system.
        .filter(|w| !w.starts_with("bunny.rollback="))
        .map(|w| {
            if w.starts_with("rootflags=") && w.contains("@replaced-") {
                "rootflags=subvol=@".to_string()
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A line of the header, if the menu has it.
fn header_value(text: &str, prefix: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix(prefix))
        .map(|v| v.trim().to_string())
}

/// The kernel options in bunny's menu (for `bunny plan`).
pub fn current_options(text: &str) -> Vec<String> {
    header_value(text, OPTIONS_LINE)
        .map(|v| v.split_whitespace().map(String::from).collect())
        .unwrap_or_default()
}

/// Kernel versions with both a kernel and a startup image in `/boot`,
/// newest first.
pub fn kernels(root: &Path) -> Vec<String> {
    let boot = root.join("boot");
    let mut found: Vec<String> = std::fs::read_dir(&boot)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let ver = name.strip_prefix("vmlinuz-")?.to_string();
            (!ver.ends_with(".old") && boot.join(format!("initramfs-{ver}.img")).is_file())
                .then_some(ver)
        })
        .collect();
    found.sort_by(|a, b| newer(b, a));
    found
}

/// Compares kernel versions the way people read them: 6.18.10 is newer than
/// 6.18.9.
fn newer(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |v: &str| -> Vec<(u64, String)> {
        v.split(['.', '-'])
            .map(|p| {
                let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
                (digits.parse().unwrap_or(0), p[digits.len()..].to_string())
            })
            .collect()
    };
    parts(a).cmp(&parts(b))
}

/// The whole menu.
pub fn render(root_opts: &str, options: &[String], kernels: &[String]) -> String {
    let cmdline = std::iter::once(root_opts.to_string())
        .chain(options.iter().cloned())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = format!(
        "{HEADER}\n{ROOT_LINE}{root_opts}\n{OPTIONS_LINE}{}\n\ntimeout: 3\ninterface_branding: Bunny Linux\n",
        options.join(" ")
    );
    let entry = |out: &mut String, slashes: &str, title: &str, ver: &str| {
        out.push_str(&format!(
            "\n{slashes}{title}\n    protocol: linux\n    path: boot():/vmlinuz-{ver}\n    \
             module_path: boot():/initramfs-{ver}.img\n    cmdline: {cmdline}\n"
        ));
    };
    if let Some((newest, older)) = kernels.split_first() {
        entry(&mut out, "/", "Bunny Linux", newest);
        if !older.is_empty() {
            out.push_str(
                "\n/Other kernels\n    comment: Kernels installed before the newest one\n",
            );
            for ver in older {
                entry(&mut out, "//", &format!("Bunny Linux, kernel {ver}"), ver);
            }
        }
    }
    out
}

/// What [`write`] needs that only the running system or the installer knows.
pub struct Inputs<'a> {
    /// The root options; `None` takes them from the menu's header, or else
    /// from `/proc/cmdline`.
    pub root_options: Option<&'a str>,
    pub kernel_options: &'a [String],
}

/// Writes the menu. Returns whether it changed. Refuses to write a menu with
/// no kernel or no root (the computer wouldn't start), leaving the old one.
pub fn write(root: &Path, inputs: &Inputs) -> Result<bool> {
    let path = root.join(CONF);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let root_opts = match inputs.root_options {
        Some(r) => r.to_string(),
        None => header_value(&old, ROOT_LINE)
            .filter(|r| !r.is_empty())
            .or_else(|| {
                (root == Path::new("/"))
                    .then(|| std::fs::read_to_string("/proc/cmdline").ok())
                    .flatten()
                    .map(|c| root_options(&c))
            })
            .unwrap_or_default(),
    };
    if !root_opts.contains("root=") {
        anyhow::bail!(
            "Couldn't work out which disk the system starts from (no root= option), so \
             Limine's menu was left as it was."
        );
    }
    let kernels = kernels(root);
    if kernels.is_empty() {
        anyhow::bail!(
            "There's no kernel with a startup image in /boot (vmlinuz-<version> and \
             initramfs-<version>.img), so Limine's menu was left as it was."
        );
    }
    let new = render(&root_opts, inputs.kernel_options, &kernels);
    if new == old {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Couldn't create {}", parent.display()))?;
    }
    // Written next to it and renamed, so a power cut leaves the old menu or
    // the new one, never half of one. (FAT's rename isn't atomic the way
    // btrfs's is, but it's one directory entry.)
    let tmp = path.with_extension("conf.new");
    std::fs::write(&tmp, &new).with_context(|| format!("Couldn't write {}", tmp.display()))?;
    std::fs::rename(&tmp, &path).with_context(|| format!("Couldn't write {}", path.display()))?;
    Ok(true)
}

/// Writes the kernel-install hook. Returns whether it changed.
pub fn write_hook(root: &Path) -> Result<bool> {
    use std::os::unix::fs::PermissionsExt;
    let path = root.join(HOOK);
    if std::fs::read_to_string(&path).ok().as_deref() == Some(HOOK_TEXT) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, HOOK_TEXT)
        .with_context(|| format!("Couldn't write {}", path.display()))?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    Ok(true)
}

/// The menu and hook after a switch or a kernel install, as notes for the
/// summary (a problem is a note, never a stop: the old menu still works).
pub fn refresh(root: &Path, kernel_options: &[String]) -> Vec<String> {
    let mut notes = Vec::new();
    if let Err(e) = write_hook(root) {
        notes.push(format!(
            "Couldn't set up the kernel-install hook for Limine ({e:#}). A kernel installed \
             outside bunny won't be in the boot menu until the next switch."
        ));
    }
    match write(
        root,
        &Inputs {
            root_options: None,
            kernel_options,
        },
    ) {
        Ok(_) => {}
        Err(e) => notes.push(format!("{e:#}")),
    }
    notes
}

/// Rewrites the menu with the kernel options it already has: after a
/// rollback put kernels back into `/boot` (the switch that follows sets the
/// options from bunny.toml again). `Some(why)` when it couldn't.
pub fn rewrite(root: &Path) -> Option<String> {
    let options = std::fs::read_to_string(root.join(CONF))
        .map(|t| current_options(&t))
        .unwrap_or_default();
    write(
        root,
        &Inputs {
            root_options: None,
            kernel_options: &options,
        },
    )
    .err()
    .map(|e| format!("{e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boot_with(kernels: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("boot")).unwrap();
        for v in kernels {
            std::fs::write(dir.path().join(format!("boot/vmlinuz-{v}")), "k").unwrap();
            std::fs::write(dir.path().join(format!("boot/initramfs-{v}.img")), "i").unwrap();
        }
        dir
    }

    #[test]
    fn keeps_only_the_root_options() {
        let line = "BOOT_IMAGE=/vmlinuz root=UUID=ab ro rootflags=subvol=@ rd.luks.uuid=cd quiet splash bunny.rollback=bunny-1";
        assert_eq!(
            root_options(line),
            "root=UUID=ab ro rootflags=subvol=@ rd.luks.uuid=cd"
        );
        // Started from a rolled-back system: the menu starts @ again.
        assert_eq!(
            root_options("root=UUID=ab rootflags=subvol=@replaced-2026 ro"),
            "root=UUID=ab rootflags=subvol=@ ro"
        );
    }

    #[test]
    fn newest_kernel_first_and_the_rest_in_a_folder() {
        let r = boot_with(&["6.18.9-gentoo-dist", "6.18.10-gentoo-dist"]);
        // A kernel without its startup image can't start the system.
        std::fs::write(r.path().join("boot/vmlinuz-6.17.1-gentoo-dist"), "k").unwrap();
        let k = kernels(r.path());
        assert_eq!(k, ["6.18.10-gentoo-dist", "6.18.9-gentoo-dist"]);
        let menu = render("root=UUID=ab ro rootflags=subvol=@", &["quiet".into()], &k);
        let first = menu.find("/Bunny Linux\n").unwrap();
        assert!(menu[first..].starts_with(
            "/Bunny Linux\n    protocol: linux\n    path: boot():/vmlinuz-6.18.10-gentoo-dist\n"
        ));
        assert!(menu.contains("    module_path: boot():/initramfs-6.18.10-gentoo-dist.img\n"));
        assert!(menu.contains("    cmdline: root=UUID=ab ro rootflags=subvol=@ quiet\n"));
        assert!(menu.contains("\n/Other kernels\n"));
        assert!(menu.contains("\n//Bunny Linux, kernel 6.18.9-gentoo-dist\n"));
        assert!(!menu.contains("6.17.1"));
        // Global options come before the first entry.
        assert!(menu.find("timeout: 3").unwrap() < first);
    }

    #[test]
    fn one_kernel_has_no_folder() {
        let menu = render("root=UUID=ab", &[], &["6.18.10".into()]);
        assert!(!menu.contains("Other kernels"));
        assert!(menu.contains("cmdline: root=UUID=ab\n"));
    }

    #[test]
    fn writes_reads_back_and_keeps_the_root_options() {
        let r = boot_with(&["6.18.10"]);
        let first = Inputs {
            root_options: Some("root=UUID=ab ro rootflags=subvol=@"),
            kernel_options: &["quiet".into()],
        };
        assert!(write(r.path(), &first).unwrap());
        assert!(
            !write(r.path(), &first).unwrap(),
            "same menu: nothing to write"
        );
        let text = std::fs::read_to_string(r.path().join(CONF)).unwrap();
        assert_eq!(current_options(&text), ["quiet"]);
        // A later switch doesn't know the root options: they come from the header.
        let later = Inputs {
            root_options: None,
            kernel_options: &[],
        };
        assert!(write(r.path(), &later).unwrap());
        let text = std::fs::read_to_string(r.path().join(CONF)).unwrap();
        assert!(text.contains("cmdline: root=UUID=ab ro rootflags=subvol=@\n"));
        assert!(current_options(&text).is_empty());
        assert!(in_use(r.path()));
    }

    #[test]
    fn never_writes_a_menu_that_cant_start_anything() {
        let r = boot_with(&[]);
        let inputs = Inputs {
            root_options: Some("root=UUID=ab"),
            kernel_options: &[],
        };
        let err = write(r.path(), &inputs).unwrap_err().to_string();
        assert!(err.contains("no kernel"), "{err}");
        let r = boot_with(&["6.18.10"]);
        let inputs = Inputs {
            root_options: Some("quiet"),
            kernel_options: &[],
        };
        let err = write(r.path(), &inputs).unwrap_err().to_string();
        assert!(err.contains("root="), "{err}");
        assert!(!r.path().join(CONF).exists());
    }

    #[test]
    fn a_new_kernel_appears_after_a_refresh() {
        let r = boot_with(&["6.18.9"]);
        write(
            r.path(),
            &Inputs {
                root_options: Some("root=UUID=ab"),
                kernel_options: &[],
            },
        )
        .unwrap();
        std::fs::write(r.path().join("boot/vmlinuz-6.18.10"), "k").unwrap();
        std::fs::write(r.path().join("boot/initramfs-6.18.10.img"), "i").unwrap();
        assert!(refresh(r.path(), &[]).is_empty());
        let text = std::fs::read_to_string(r.path().join(CONF)).unwrap();
        assert!(text.contains("path: boot():/vmlinuz-6.18.10\n"));
        assert!(r.path().join(HOOK).is_file());
    }
}
