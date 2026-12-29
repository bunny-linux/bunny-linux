//! A hash for every file in Limine's menu, for Secure Boot.
//!
//! With Secure Boot on, the firmware checks only Limine itself. Limine then
//! checks what it starts: each kernel and startup image has its BLAKE2B hash
//! behind its name in the menu (`path: boot():/vmlinuz-6.18.10#<hash>`), and
//! the menu's own hash is locked into Limine's program (`limine
//! enroll-config`; bunny doesn't do that part yet).
//!
//! The hashes go in every time the menu is written, on the finished text, so
//! the entries themselves are made without knowing about them. They're only
//! there with `[boot] secure_boot`: until the menu's own hash is locked in,
//! they protect nothing, since whoever changes a kernel can change the menu
//! too.

use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

/// A file that doesn't match its hash (a startup image rebuilt by hand, say):
/// Limine asks whether to go on, instead of refusing. Limine ignores this
/// line, and refuses, once the menu's own hash is locked in with Secure Boot
/// on. It's also how bunny knows a menu has hashes.
const ASK_FIRST: &str = "hash_mismatch_panic: no\n";

/// Whether this menu was written with hashes.
pub fn has_hashes(menu: &str) -> bool {
    menu.contains(ASK_FIRST)
}

/// `menu` with the hash of each file it starts, as the files are now.
///
/// The entries before `may_miss` have to start: a file there that can't be
/// read is an error, so the old menu stays. After it come the going-back
/// entries, where a saved copy may be gone. That one goes without a hash:
/// it can't start anyway, and it mustn't keep the others from being right.
pub fn add(root: &Path, menu: &str, may_miss: &str) -> Result<String> {
    // Entries share files (generations with the same kernel): read each once.
    let mut known: BTreeMap<String, String> = BTreeMap::new();
    let mut must_start = true;
    let mut out = String::with_capacity(menu.len() * 2);
    for line in remove(menu).lines() {
        if line == may_miss {
            must_start = false;
        }
        out.push_str(line);
        if let Some(file) = boot_file(line) {
            if !known.contains_key(file) {
                match blake2b(&root.join("boot").join(file.trim_start_matches('/'))) {
                    Ok(hash) => {
                        known.insert(file.to_string(), hash);
                    }
                    Err(why) if must_start => {
                        anyhow::bail!(
                            "Couldn't work out the hash of /boot{file}, which Limine needs with \
                             Secure Boot ({why:#}), so Limine's menu was left as it was. Once \
                             that's fixed, run: {} bunny boot-menu",
                            crate::security::admin()
                        );
                    }
                    Err(_) => {}
                }
            }
            if let Some(hash) = known.get(file) {
                out.push('#');
                out.push_str(hash);
            }
        }
        out.push('\n');
    }
    // Limine's own settings come before the first entry.
    Ok(out.replacen("\ntimeout:", &format!("\n{ASK_FIRST}timeout:"), 1))
}

/// `menu` without hashes (blocks kept from an older menu may have some).
pub fn remove(menu: &str) -> String {
    let mut out = String::with_capacity(menu.len());
    for line in menu.replace(ASK_FIRST, "").lines() {
        out.push_str(match boot_file(line) {
            Some(_) => line.split('#').next().unwrap_or(line),
            None => line,
        });
        out.push('\n');
    }
    out
}

/// The file on `/boot` a menu line starts or loads, without its hash.
fn boot_file(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let file = line
        .strip_prefix("path: boot():")
        .or_else(|| line.strip_prefix("module_path: boot():"))?;
    file.split('#').next()
}

/// A file's BLAKE2B hash, from coreutils' `b2sum`. It reads the file as its
/// input, so nothing in the file's name can change what it prints.
fn blake2b(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path)?;
    let out = Command::new("b2sum")
        .stdin(file)
        .stderr(Stdio::null())
        .output()
        .context("b2sum (from sys-apps/coreutils) didn't start")?;
    let said = String::from_utf8_lossy(&out.stdout);
    let hash = said.split_whitespace().next().unwrap_or_default();
    let is_hash = hash.len() == 128 && hash.bytes().all(|b| b.is_ascii_hexdigit());
    if !out.status.success() || !is_hash {
        anyhow::bail!("b2sum couldn't read the file");
    }
    Ok(hash.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The published BLAKE2b-512 hash of "abc" (RFC 7693, appendix A).
    const ABC: &str = "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d1\
                       7d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923";
    const BACK: &str = "# BEGIN back";
    const MENU: &str = "# header\n\ntimeout: 3\n\n/Bunny Linux\n    path: boot():/vmlinuz-1\n    \
                        module_path: boot():/initramfs-1.img\n    cmdline: root=UUID=ab#cd\n\n\
                        # BEGIN back\n/Undo\n    path: boot():/bunny/files/vmlinuz-0\n";

    fn boot(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("boot/bunny/files")).unwrap();
        for f in files {
            std::fs::write(dir.path().join("boot").join(f), "abc").unwrap();
        }
        dir
    }

    #[test]
    fn every_file_gets_its_hash_and_nothing_else_changes() {
        let r = boot(&["vmlinuz-1", "initramfs-1.img", "bunny/files/vmlinuz-0"]);
        let menu = add(r.path(), MENU, BACK).unwrap();
        for file in ["/vmlinuz-1", "/initramfs-1.img", "/bunny/files/vmlinuz-0"] {
            assert!(menu.contains(&format!("boot():{file}#{ABC}\n")), "{menu}");
        }
        assert!(menu.contains("cmdline: root=UUID=ab#cd\n"), "{menu}");
        // The setting comes before the first entry.
        assert!(menu.find(ASK_FIRST).unwrap() < menu.find("/Bunny Linux").unwrap());
        assert!(has_hashes(&menu) && !has_hashes(MENU));
        assert_eq!(remove(&menu), MENU);
        // Again, over a menu that has them: the same, not two of each.
        assert_eq!(add(r.path(), &menu, BACK).unwrap(), menu);
    }

    #[test]
    fn a_changed_file_gets_a_new_hash() {
        let r = boot(&["vmlinuz-1", "initramfs-1.img", "bunny/files/vmlinuz-0"]);
        let before = add(r.path(), MENU, BACK).unwrap();
        std::fs::write(r.path().join("boot/initramfs-1.img"), "rebuilt").unwrap();
        let after = add(r.path(), &before, BACK).unwrap();
        assert!(after.contains(&format!("/vmlinuz-1#{ABC}\n")), "{after}");
        assert!(!after.contains(&format!("/initramfs-1.img#{ABC}")));
        assert!(after.contains("/initramfs-1.img#"), "{after}");
    }

    #[test]
    fn a_file_that_must_start_stops_it_and_a_lost_undo_copy_doesnt() {
        let r = boot(&["vmlinuz-1", "initramfs-1.img"]);
        let menu = add(r.path(), MENU, BACK).unwrap();
        assert!(menu.contains(&format!("/vmlinuz-1#{ABC}\n")));
        assert!(menu.ends_with("path: boot():/bunny/files/vmlinuz-0\n"));

        std::fs::remove_file(r.path().join("boot/initramfs-1.img")).unwrap();
        let err = add(r.path(), MENU, BACK).unwrap_err().to_string();
        assert!(err.contains("/boot/initramfs-1.img"), "{err}");
        assert!(err.contains("left as it was"), "{err}");
    }
}
