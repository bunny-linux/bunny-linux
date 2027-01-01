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
//! With `[boot] undo_entry`, the menu also has "Undo the last change" and
//! "Earlier versions", in their own marked block. They start the kernel
//! copies bunny keeps for each generation in `/boot/bunny/files`
//! ([`crate::kernels`]: identical files stored once) with
//! `bunny.rollback=<generation>`. A switch, an undo and `bunny clean`
//! rewrite that block; a kernel install keeps it as it is.
//!
//! `[boot] other_starts` ([`super::other_starts`]) has a marked block too,
//! right under this system's own entry.
//!
//! With `[boot] secure_boot`, each file in the menu has its hash behind it
//! ([`super::limine_hashes`]), and the menu is locked into Limine itself
//! ([`super::limine_lock`]). A switch still refuses that setting with Limine
//! (`plan.rs`); `bunny boot-menu` follows it already.

use super::{limine_hashes, limine_lock, other_starts};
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

/// How every menu bunny writes starts.
pub(super) const FIRST_LINE: &str =
    "# Limine's boot menu, written by bunny. Changes here are replaced:";
const HEADER: &str = "# change [boot] in bunny.toml instead (bunny rewrites this after each switch
# and each kernel install).";
const ROOT_LINE: &str = "# root options: ";
const BACK_BEGIN: &str = "# BEGIN bunny: going back (written by bunny)";
const BACK_END: &str = "# END bunny: going back";
const OPTIONS_LINE: &str = "# kernel options: ";

/// Whether this system starts with Limine (bunny's menu is there).
pub fn in_use(root: &Path) -> bool {
    root.join(CONF).is_file()
}

/// Whether bunny wrote this menu.
pub(super) fn is_bunnys(menu: &str) -> bool {
    menu.starts_with(FIRST_LINE)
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

/// Text for Limine's menu in plain ASCII: its boot font may not have "…" or
/// "·", and its one-shot entry choice (the Boot Loader Interface) ignores
/// anything that isn't ASCII.
pub fn ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '…' => out.push_str("..."),
            '·' | '—' | '–' => out.push('-'),
            '’' | '‘' => out.push('\''),
            '“' | '”' => out.push('"'),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// One entry that starts a saved generation's kernel copies.
fn back_entry(out: &mut String, slashes: &str, title: &str, comment: &str, b: &super::Bootable) {
    let (title, comment) = (ascii(title), ascii(comment));
    out.push_str(&format!(
        "\n{slashes}{title}\n    comment: {comment}\n    protocol: linux\n"
    ));
    out.push_str(&format!("    path: boot():{}\n", b.kernel));
    for module in &b.initrds {
        out.push_str(&format!("    module_path: boot():{module}\n"));
    }
    out.push_str(&format!("    cmdline: {}\n", b.cmdline));
}

/// "Undo the last change" (for the newest generation, unless the last thing
/// that happened was an undo) and "Earlier versions", as Limine entries.
/// Only kernels on `/boot` can be listed (Limine can't read the snapshots
/// on btrfs); a generation without its copies there is left out.
pub fn render_going_back(
    undo: Option<&super::MenuVersion>,
    earlier: &[super::MenuVersion],
    saved: usize,
) -> String {
    let on_boot = |v: &&super::MenuVersion| v.bootable.fs_module == "fat";
    let earlier: Vec<&super::MenuVersion> = earlier.iter().filter(on_boot).collect();
    let undo = undo.filter(on_boot);
    if undo.is_none() && earlier.is_empty() {
        return String::new();
    }
    let mut out = format!("{BACK_BEGIN}\n");
    if let Some(v) = undo {
        let what = if v.summary.is_empty() {
            v.when.clone()
        } else {
            format!("{}, {}", super::shorten(&v.summary, 40), v.when)
        };
        back_entry(
            &mut out,
            "/",
            &format!("Undo the last change ({what})"),
            "Starts the system as it was before the last change, and keeps it that way",
            &v.bootable,
        );
    }
    if !earlier.is_empty() {
        out.push_str(&format!(
            "\n/Earlier versions ({saved} saved)\n    comment: Go back to one of these versions\n"
        ));
        for v in earlier {
            let comment = if v.summary.is_empty() {
                format!("Go back to the system as it was on {}", v.when)
            } else {
                format!(
                    "Go back to {}, before {}",
                    v.when,
                    super::shorten(&crate::notes::before_words(&v.summary), 56)
                )
            };
            back_entry(&mut out, "//", &v.when, &comment, &v.bootable);
        }
    }
    out.push_str(&format!("{BACK_END}\n"));
    out
}

/// The block between these two lines of a menu bunny wrote, both lines
/// included; empty if it has none.
pub(super) fn block(text: &str, begin: &str, end_line: &str) -> String {
    let (Some(start), Some(end)) = (text.find(begin), text.find(end_line)) else {
        return String::new();
    };
    if end < start {
        return String::new();
    }
    format!("{}\n", &text[start..end + end_line.len()])
}

/// The command line bunny's menu starts the system with (its root options
/// and kernel options), for the going-back entries: right even where
/// `/proc/cmdline` isn't this system's (the install's first switch runs on
/// the live USB).
pub fn menu_cmdline(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join(CONF)).ok()?;
    let root_opts = header_value(&text, ROOT_LINE).filter(|r| r.contains("root="))?;
    let mut words = vec![root_opts];
    words.extend(current_options(&text));
    Some(words.join(" "))
}

/// Whether bunny's menu has going-back entries (`[boot] undo_entry` was on
/// when it was written).
pub fn has_going_back(root: &Path) -> bool {
    std::fs::read_to_string(root.join(CONF)).is_ok_and(|t| t.contains(BACK_BEGIN))
}

/// The whole menu. `others` and `back` are ready-made blocks (or empty).
pub fn render(
    root_opts: &str,
    options: &[String],
    kernels: &[String],
    others: &str,
    back: &str,
) -> String {
    let cmdline = std::iter::once(root_opts.to_string())
        .chain(options.iter().cloned())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = format!(
        "{FIRST_LINE}\n{HEADER}\n{ROOT_LINE}{root_opts}\n{OPTIONS_LINE}{}\n\ntimeout: 3\ninterface_branding: Bunny Linux\n",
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
        if !others.is_empty() {
            out.push('\n');
            out.push_str(others);
        }
        if !older.is_empty() {
            out.push_str(
                "\n/Other kernels\n    comment: Kernels installed before the newest one\n",
            );
            for ver in older {
                entry(&mut out, "//", &format!("Bunny Linux, kernel {ver}"), ver);
            }
        }
    }
    if !back.is_empty() {
        out.push('\n');
        out.push_str(back);
    }
    out
}

/// What [`write`] needs that only the running system or the installer knows.
pub struct Inputs<'a> {
    /// The root options; `None` takes them from the menu's header, or else
    /// from `/proc/cmdline`.
    pub root_options: Option<&'a str>,
    pub kernel_options: &'a [String],
    /// The going-back entries ([`render_going_back`]); `None` keeps the
    /// menu's own (a kernel install), `Some("")` takes them out.
    pub going_back: Option<&'a str>,
    /// `[boot] other_starts`; `None` keeps the menu's own.
    pub other_starts: Option<&'a other_starts::Starts>,
    /// A hash behind every file (`[boot] secure_boot`); `None` does as the
    /// menu did before (an undo doesn't read the config).
    pub hashes: Option<bool>,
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
    let back = match inputs.going_back {
        Some(b) => b.to_string(),
        None => block(&old, BACK_BEGIN, BACK_END),
    };
    let others = match inputs.other_starts {
        Some(starts) => other_starts::render(&other_starts::possible(starts, root).0),
        None => block(&old, other_starts::BEGIN, other_starts::END),
    };
    let new = render(&root_opts, inputs.kernel_options, &kernels, &others, &back);
    let new = if inputs.hashes.unwrap_or(limine_hashes::has_hashes(&old)) {
        limine_hashes::add(root, &new, BACK_BEGIN)?
    } else {
        limine_hashes::remove(&new)
    };
    if new == old {
        // Limine may still have the one before, when locking it stopped.
        limine_lock::follow(root, &new)?;
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Couldn't create {}", parent.display()))?;
    }
    // Written next to it, flushed to the disk and renamed (crate::atomic),
    // so a power cut leaves the old menu or the new one, never half of one
    // or an empty file. (FAT's rename isn't atomic the way btrfs's is, but
    // it's one directory entry.) Before December 24 the new file wasn't
    // flushed before the rename: on FAT, Linux can keep it in memory for
    // half a minute, so a power cut then could leave Limine with no menu.
    crate::atomic::write(&path, &new)
        .with_context(|| format!("Couldn't write {}", path.display()))?;
    limine_lock::follow(root, &new)?;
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
pub fn refresh(root: &Path, boot: &super::Boot, going_back: Option<&str>) -> Vec<String> {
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
            kernel_options: &boot.kernel_options,
            going_back,
            other_starts: Some(&boot.other_starts),
            hashes: Some(boot.secure_boot),
        },
    ) {
        Ok(_) => {}
        Err(e) => notes.push(format!("{e:#}")),
    }
    notes
}

/// Rewrites the menu with the kernel options and other starts it already has: after a
/// rollback put kernels back into `/boot` (the switch that follows sets the
/// options from bunny.toml again), with `going_back` as for [`Inputs`].
/// `Some(why)` when it couldn't.
pub fn rewrite(root: &Path, going_back: Option<&str>) -> Option<String> {
    let options = std::fs::read_to_string(root.join(CONF))
        .map(|t| current_options(&t))
        .unwrap_or_default();
    write(
        root,
        &Inputs {
            root_options: None,
            kernel_options: &options,
            going_back,
            other_starts: None,
            hashes: None,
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
        let menu = render(
            "root=UUID=ab ro rootflags=subvol=@",
            &["quiet".into()],
            &k,
            "",
            "",
        );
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
        let menu = render("root=UUID=ab", &[], &["6.18.10".into()], "", "");
        assert!(!menu.contains("Other kernels"));
        assert!(menu.contains("cmdline: root=UUID=ab\n"));
    }

    #[test]
    fn writes_reads_back_and_keeps_the_root_options() {
        let r = boot_with(&["6.18.10"]);
        let first = Inputs {
            root_options: Some("root=UUID=ab ro rootflags=subvol=@"),
            kernel_options: &["quiet".into()],
            going_back: None,
            other_starts: None,
            hashes: None,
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
            going_back: None,
            other_starts: None,
            hashes: None,
        };
        assert!(write(r.path(), &later).unwrap());
        let text = std::fs::read_to_string(r.path().join(CONF)).unwrap();
        assert!(text.contains("cmdline: root=UUID=ab ro rootflags=subvol=@\n"));
        assert!(current_options(&text).is_empty());
        assert_eq!(
            menu_cmdline(r.path()).as_deref(),
            Some("root=UUID=ab ro rootflags=subvol=@")
        );
        assert!(in_use(r.path()));
    }

    #[test]
    fn never_writes_a_menu_that_cant_start_anything() {
        let r = boot_with(&[]);
        let inputs = Inputs {
            root_options: Some("root=UUID=ab"),
            kernel_options: &[],
            going_back: None,
            other_starts: None,
            hashes: None,
        };
        let err = write(r.path(), &inputs).unwrap_err().to_string();
        assert!(err.contains("no kernel"), "{err}");
        let r = boot_with(&["6.18.10"]);
        let inputs = Inputs {
            root_options: Some("quiet"),
            kernel_options: &[],
            going_back: None,
            other_starts: None,
            hashes: None,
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
                going_back: None,
                other_starts: None,
                hashes: None,
            },
        )
        .unwrap();
        std::fs::write(r.path().join("boot/vmlinuz-6.18.10"), "k").unwrap();
        std::fs::write(r.path().join("boot/initramfs-6.18.10.img"), "i").unwrap();
        assert!(refresh(r.path(), &Default::default(), None).is_empty());
        let text = std::fs::read_to_string(r.path().join(CONF)).unwrap();
        assert!(text.contains("path: boot():/vmlinuz-6.18.10\n"));
        assert!(r.path().join(HOOK).is_file());
    }

    fn version(
        when: &str,
        summary: &str,
        generation: &str,
        fs: &'static str,
    ) -> super::super::MenuVersion {
        super::super::MenuVersion {
            when: when.into(),
            summary: summary.into(),
            bootable: super::super::Bootable {
                fs_module: fs,
                uuid: "BOOT-1".into(),
                kernel: "/bunny/files/vmlinuz-6.18.9".into(),
                initrds: vec![
                    "/bunny/files/intel-uc.img".into(),
                    format!("/bunny/files/initramfs-6.18.9.img~{generation}"),
                ],
                cmdline: format!("root=UUID=ab ro rootflags=subvol=@ bunny.rollback={generation}"),
            },
        }
    }

    #[test]
    fn menu_text_is_plain_ascii() {
        assert_eq!(ascii("+ tmux, + cronie, te…"), "+ tmux, + cronie, te...");
        assert_eq!(
            ascii("Dec 15 · before adding mpv’s"),
            "Dec 15 - before adding mpv's"
        );
        assert_eq!(ascii("café"), "caf?");
        let long = version(
            "Dec 15, 3:20 PM",
            &"+ a-really-long-package-name, ".repeat(4),
            "bunny-2",
            "fat",
        );
        let back = render_going_back(Some(&long), std::slice::from_ref(&long), 1);
        assert!(back.is_ascii() && back.contains("...,"), "{back}");
    }

    #[test]
    fn going_back_entries_start_the_saved_copies() {
        let newest = version("Dec 15, 3:20 PM", "+ mpv", "bunny-2", "fat");
        let older = version("Dec 14, 9:00 AM", "", "bunny-1", "fat");
        let back = render_going_back(Some(&newest), &[newest.clone(), older], 2);
        assert!(back.starts_with(BACK_BEGIN), "{back}");
        assert!(
            back.contains("\n/Undo the last change (+ mpv, Dec 15, 3:20 PM)\n"),
            "{back}"
        );
        // Microcode first, then the startup image, as the kernel expects.
        let uc = back
            .find("module_path: boot():/bunny/files/intel-uc.img")
            .unwrap();
        let img = back
            .find("module_path: boot():/bunny/files/initramfs-6.18.9.img~bunny-2")
            .unwrap();
        assert!(uc < img);
        assert!(back.contains("    path: boot():/bunny/files/vmlinuz-6.18.9\n"));
        assert!(
            back.contains("cmdline: root=UUID=ab ro rootflags=subvol=@ bunny.rollback=bunny-2\n")
        );
        assert!(back.contains("\n/Earlier versions (2 saved)\n"));
        assert!(
            back.contains("\n//Dec 15, 3:20 PM\n    comment: Go back to Dec 15, 3:20 PM, before ")
        );
        assert!(back.contains("\n//Dec 14, 9:00 AM\n    comment: Go back to the system as it was on Dec 14, 9:00 AM\n"));
        assert!(back.trim_end().ends_with(BACK_END));
        // Right after an undo: no "Undo the last change".
        let after = render_going_back(None, std::slice::from_ref(&newest), 1);
        assert!(!after.contains("Undo the last change") && after.contains("Earlier versions"));
        // A kernel inside a snapshot (btrfs) can't be started by Limine.
        let btrfs = version("Dec 13", "", "bunny-0", "btrfs");
        assert_eq!(
            render_going_back(Some(&btrfs), std::slice::from_ref(&btrfs), 1),
            ""
        );
    }

    #[test]
    fn a_kernel_install_keeps_the_going_back_entries_and_undo_off_removes_them() {
        let r = boot_with(&["6.18.10"]);
        let back = render_going_back(None, &[version("Dec 14", "", "bunny-1", "fat")], 1);
        let inputs = |going_back| Inputs {
            root_options: Some("root=UUID=ab ro"),
            kernel_options: &[],
            going_back,
            other_starts: None,
            hashes: None,
        };
        write(r.path(), &inputs(Some(&back))).unwrap();
        assert!(has_going_back(r.path()));
        // A new kernel (the hook: None keeps them).
        std::fs::write(r.path().join("boot/vmlinuz-6.18.11"), "k").unwrap();
        std::fs::write(r.path().join("boot/initramfs-6.18.11.img"), "i").unwrap();
        assert!(refresh(r.path(), &Default::default(), None).is_empty());
        let text = std::fs::read_to_string(r.path().join(CONF)).unwrap();
        assert!(text.contains("path: boot():/vmlinuz-6.18.11\n"));
        assert!(text.contains(&back), "{text}");
        // The going-back block comes after the main entries.
        assert!(text.find("/Bunny Linux\n").unwrap() < text.find(BACK_BEGIN).unwrap());
        // undo_entry turned off.
        write(r.path(), &inputs(Some(""))).unwrap();
        assert!(!has_going_back(r.path()));
    }

    #[test]
    fn secure_boot_puts_hashes_in_and_an_undo_keeps_them_right() {
        let r = boot_with(&["6.18.10"]);
        std::fs::create_dir_all(r.path().join("boot/limine")).unwrap();
        std::fs::write(r.path().join(CONF), format!("{ROOT_LINE}root=UUID=ab ro\n")).unwrap();
        let menu = || std::fs::read_to_string(r.path().join(CONF)).unwrap();
        let mut boot = crate::boot::Boot {
            secure_boot: true,
            ..Default::default()
        };
        assert!(refresh(r.path(), &boot, None).is_empty());
        let before = menu();
        assert!(
            before.contains("path: boot():/vmlinuz-6.18.10#"),
            "{before}"
        );
        // An undo puts another kernel back under the same name, and rewrites
        // the menu without reading the config.
        std::fs::write(r.path().join("boot/vmlinuz-6.18.10"), "older").unwrap();
        assert_eq!(rewrite(r.path(), None), None);
        assert!(menu().contains("path: boot():/vmlinuz-6.18.10#"));
        assert_ne!(menu(), before, "the new file's hash");
        // Turned off: a menu like any other.
        boot.secure_boot = false;
        assert!(refresh(r.path(), &boot, None).is_empty());
        assert!(menu().contains("path: boot():/vmlinuz-6.18.10\n"));
        assert!(!limine_hashes::has_hashes(&menu()));
    }

    #[test]
    fn other_starts_come_right_after_this_system_and_stay() {
        let r = boot_with(&["6.18.9", "6.18.10"]);
        super::other_starts::tests::firmware(r.path(), &["Bunny Linux", "Gentoo EAC"]);
        let boot = crate::boot::Boot {
            other_starts: [
                ("Fortnite".to_string(), "Gentoo EAC".to_string()),
                ("Windows".to_string(), "Windows Boot Manager".to_string()),
            ]
            .into(),
            ..Default::default()
        };
        std::fs::create_dir_all(r.path().join("boot/limine")).unwrap();
        std::fs::write(r.path().join(CONF), format!("{ROOT_LINE}root=UUID=ab ro\n")).unwrap();
        assert!(refresh(r.path(), &boot, Some("")).is_empty());
        let menu = || std::fs::read_to_string(r.path().join(CONF)).unwrap();
        let titles = |text: &str| -> Vec<String> {
            text.lines()
                .filter(|l| l.starts_with('/'))
                .map(String::from)
                .collect()
        };
        assert_eq!(
            titles(&menu())[..3],
            ["/Bunny Linux", "/Fortnite", "/Other kernels"]
        );
        assert!(!menu().contains("Windows"), "the firmware doesn't have it");
        // An undo or a kernel install rewrites the menu without the config.
        let before = menu();
        std::fs::write(r.path().join("boot/vmlinuz-6.19.1"), "k").unwrap();
        std::fs::write(r.path().join("boot/initramfs-6.19.1.img"), "i").unwrap();
        assert_eq!(rewrite(r.path(), None), None);
        assert_ne!(menu(), before);
        assert!(menu().contains("entry: Gentoo EAC"), "{}", menu());
        // Taken out of the config: gone, and nothing else is.
        assert!(refresh(r.path(), &crate::boot::Boot::default(), None).is_empty());
        assert_eq!(titles(&menu())[..2], ["/Bunny Linux", "/Other kernels"]);
    }
}
