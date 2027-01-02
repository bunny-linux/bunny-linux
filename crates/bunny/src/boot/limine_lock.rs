//! Limine's menu locked into Limine itself, for Secure Boot.
//!
//! The firmware checks only Limine. So Limine has to check its menu, and the
//! menu's hash is written into Limine's program (`limine enroll-config`),
//! which is then signed with your key. From then on that program starts only
//! with exactly that menu, and the menu has a hash for each file it starts
//! ([`super::limine_hashes`]).
//!
//! A computer has two copies of Limine, so each gets a menu of its own in
//! its own folder (Limine reads the one next to its program first), and they
//! are replaced one after the other.
//!
//! A program and its menu are two files, and the power can go between them.
//! So the old program is moved out of the way first: a firmware that doesn't
//! find a copy goes on to the next one, while a Limine with the wrong menu
//! would stop right there. The next time the menu is written, the missing
//! copy is put back.
//!
//! The new program always comes from the installed package. Each step is
//! checked on the finished file, before anything is moved.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{anyhow, bail, Context, Result};

use super::{limine, limine_hashes};
use crate::apply::limine_code::{is_limine, COPIES, SOURCE};
use crate::{atomic, secureboot};

/// Makes both copies of Limine fit `menu`. With hashes in it and your keys
/// on this system, it's locked into each of them. Otherwise a lock from
/// before is taken out again, so Limine reads the shared menu.
pub fn follow(root: &Path, menu: &str) -> Result<()> {
    follow_with(root, menu, &make_ready)
}

/// Whether every copy of Limine has a menu locked into it.
pub fn is_locked(root: &Path) -> bool {
    let copies = copies(root);
    !copies.is_empty() && copies.iter().all(|copy| copy.own_menu().is_some())
}

/// The hash of the menu locked into this Limine, if there is one.
///
/// Limine keeps room for it as text: 128 digits, all zeros until a menu is
/// locked in. Nothing else in the program is that long and made of hex digits.
pub(crate) fn locked_hash(program: &[u8]) -> Option<&str> {
    program
        .split(|byte| !byte.is_ascii_hexdigit())
        .find(|digits| digits.len() == 128 && digits.iter().any(|digit| *digit != digits[0]))
        .and_then(|digits| std::str::from_utf8(digits).ok())
}

/// Turns a fresh Limine (the file) into the one to start with: with the
/// menu's hash in it, if there is one, and signed.
type MakeReady = dyn Fn(&Path, Option<&str>) -> Result<()>;

fn follow_with(root: &Path, menu: &str, make_ready: &MakeReady) -> Result<()> {
    let copies = copies(root);
    let was_locked = copies.iter().any(|copy| copy.own_menu().is_some());
    let lock = limine_hashes::has_hashes(menu) && (was_locked || secureboot::has_keys(root));
    if !lock && !was_locked {
        return Ok(());
    }
    if copies.is_empty() {
        bail!("Limine's program isn't on the EFI partition (/boot), so its menu can't be locked");
    }
    for copy in copies {
        copy.follow(root, lock.then_some(menu), make_ready)
            .map_err(|why| {
                anyhow!(
                    "Your boot menu couldn't be locked into /boot/{}: {why:#}. Limine still has \
                     the menu from before, so what just changed may not start. Once that's \
                     fixed, run this before you restart: {} bunny boot-menu",
                    copy.name,
                    crate::security::admin()
                )
            })?;
    }
    Ok(())
}

/// One copy of Limine on the EFI partition.
struct Copy {
    /// Inside /boot.
    name: &'static str,
    program: PathBuf,
}

/// The copies this computer has, the fallback first: the other one, which
/// normally starts the computer, is only touched once the fallback is whole.
fn copies(root: &Path) -> Vec<Copy> {
    let mut copies: Vec<Copy> = COPIES
        .into_iter()
        .map(|name| Copy {
            name,
            program: root.join("boot").join(name),
        })
        // Without its program but with the old one beside it: the power went
        // while this one was replaced.
        .filter(|copy| is_limine_file(&copy.program) || is_limine_file(&copy.old_program()))
        .collect();
    copies.reverse();
    copies
}

fn is_limine_file(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| is_limine(&bytes))
}

impl Copy {
    /// The menu next to the program.
    fn menu(&self) -> PathBuf {
        self.program.with_file_name("limine.conf")
    }

    fn old_program(&self) -> PathBuf {
        self.program.with_file_name(".BOOTX64.EFI.bunny-old")
    }

    fn old_menu(&self) -> PathBuf {
        self.program.with_file_name(".limine.conf.bunny-old")
    }

    /// The menu bunny put next to the program, if there is one.
    fn own_menu(&self) -> Option<String> {
        std::fs::read_to_string(self.menu())
            .ok()
            .filter(|menu| limine::is_bunnys(menu))
    }

    /// Locks `menu` into this copy, or takes the lock out (`None`).
    fn follow(&self, root: &Path, menu: Option<&str>, make_ready: &MakeReady) -> Result<()> {
        let own = self.own_menu();
        if own.is_none() && self.menu().exists() {
            bail!(
                "there's a menu next to it that bunny didn't write (/boot/{}), so it was left alone",
                self.name.replace("BOOTX64.EFI", "limine.conf")
            );
        }
        if own.as_deref() == menu && self.is_ready(root, menu)? {
            return Ok(());
        }
        let program = std::fs::read(root.join(SOURCE))
            .ok()
            .filter(|bytes| is_limine(bytes))
            .with_context(|| format!("/{SOURCE} isn't there, or isn't Limine"))?;
        let new_program = atomic::staged_name(&self.program);
        let new_menu = atomic::staged_name(&self.menu());
        let result = (|| {
            let hash = match menu {
                Some(menu) => {
                    std::fs::write(&new_menu, menu).map_err(atomic::plain)?;
                    atomic::flush(&new_menu)?;
                    Some(limine_hashes::blake2b(&new_menu)?)
                }
                None => None,
            };
            std::fs::write(&new_program, program).map_err(atomic::plain)?;
            // Signed without the lock too: a locked Limine was.
            make_ready(&new_program, hash.as_deref())?;
            atomic::flush(&new_program)?;
            if !fits(root, &new_program, hash.as_deref())? {
                bail!("the new Limine doesn't have the menu's hash and your signature in it");
            }
            self.swap(&new_program, hash.is_some().then_some(new_menu.as_path()))
        })();
        // After a swap that worked, neither is there any more.
        let _ = std::fs::remove_file(&new_program);
        let _ = std::fs::remove_file(&new_menu);
        result
    }

    /// Whether the program that's there fits `menu` already.
    fn is_ready(&self, root: &Path, menu: Option<&str>) -> Result<bool> {
        if !self.program.exists() {
            return Ok(false);
        }
        match menu {
            Some(_) => fits(
                root,
                &self.program,
                Some(&limine_hashes::blake2b(&self.menu())?),
            ),
            None => Ok(true),
        }
    }

    /// Puts the new program and menu in place (no menu: takes it away). At
    /// every moment this copy is whole, or its program isn't there.
    fn swap(&self, new_program: &Path, new_menu: Option<&Path>) -> Result<()> {
        let was_whole = self.program.exists();
        let had_menu = self.menu().exists();
        if was_whole {
            self.remove_old();
        }
        let result = (|| {
            if was_whole {
                rename(&self.program, &self.old_program())?;
            }
            if had_menu {
                rename(&self.menu(), &self.old_menu())?;
            }
            if let Some(new_menu) = new_menu {
                rename(new_menu, &self.menu())?;
            }
            rename(new_program, &self.program)
        })();
        if let Err(why) = result {
            // The old ones go back. Not when the power went here before: then
            // it isn't sure which menu the old program had, and no program is
            // better than one that refuses its menu.
            if was_whole {
                self.put_back(had_menu)?;
            }
            return Err(why.into());
        }
        self.remove_old();
        Ok(())
    }

    /// The program last, so it never meets a menu that isn't its own.
    fn put_back(&self, had_menu: bool) -> std::io::Result<()> {
        if self.old_menu().exists() {
            rename(&self.old_menu(), &self.menu())?;
        } else if !had_menu && self.menu().exists() {
            std::fs::remove_file(self.menu())?;
        }
        if self.old_program().exists() {
            rename(&self.old_program(), &self.program)?;
        }
        Ok(())
    }

    fn remove_old(&self) {
        let _ = std::fs::remove_file(self.old_program());
        let _ = std::fs::remove_file(self.old_menu());
    }
}

/// Renames a file, and waits until that's on the disk.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)
        .and_then(|()| atomic::flush(to))
        .map_err(atomic::plain)
}

/// Whether this Limine is signed with your key and has the hash in it. The
/// hash is in the program as text, so it can be looked for.
fn fits(root: &Path, program: &Path, hash: Option<&str>) -> Result<bool> {
    let bytes = std::fs::read(program)?;
    let has_hash = hash.is_none_or(|hash| {
        bytes
            .windows(hash.len())
            .any(|part| part == hash.as_bytes())
    });
    Ok(has_hash && secureboot::signed_by_you(root, program))
}

/// Limine's own tool writes the hash, then sbctl signs (the other way round,
/// the hash would break the signature). Both only change this one new file.
/// Without `-s`, which would put its temporary name in sbctl's list.
fn make_ready(program: &Path, hash: Option<&str>) -> Result<()> {
    if let Some(hash) = hash {
        run(Command::new("limine")
            .arg("enroll-config")
            .arg(program)
            .arg(hash))?;
    }
    run(Command::new("sbctl").arg("sign").arg(program))
}

fn run(command: &mut Command) -> Result<()> {
    let name = command.get_program().to_string_lossy().into_owned();
    let out = command
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("{name} didn't start"))?;
    if !out.status.success() {
        let said = [out.stdout, out.stderr].concat();
        let said = crate::emerge::tail(&String::from_utf8_lossy(&said), 3);
        bail!("{name} didn't work (it said: {})", said.trim());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secureboot::tests::{pe_signed_with, OWN};

    const MAIN: &str = "boot/EFI/limine";
    const FALLBACK: &str = "boot/EFI/BOOT";

    fn limine(text: &str) -> Vec<u8> {
        format!("MZ Limine {text}. No volume contained a Limine configuration file").into_bytes()
    }

    /// A computer with Limine in both places, and your keys.
    fn computer() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, bytes) in [
            (format!("{MAIN}/BOOTX64.EFI"), limine("first")),
            (format!("{FALLBACK}/BOOTX64.EFI"), limine("first")),
            (SOURCE.to_string(), limine("package")),
            (secureboot::DB_KEY.to_string(), b"key".to_vec()),
            (secureboot::DB_CERT.to_string(), OWN.into()),
        ] {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        dir
    }

    /// A menu bunny wrote, with hashes.
    fn menu(kernel: &str) -> String {
        format!(
            "{}\nhash_mismatch_panic: no\ntimeout: 3\n/{kernel}\n",
            limine::FIRST_LINE
        )
    }

    /// Stands in for Limine's tool and sbctl.
    fn stand_in(program: &Path, hash: Option<&str>) -> Result<()> {
        let mut bytes = pe_signed_with(OWN);
        bytes.extend(std::fs::read(program)?);
        bytes.extend(hash.unwrap_or_default().as_bytes());
        Ok(std::fs::write(program, bytes)?)
    }

    fn read(r: &Path, folder: &str, name: &str) -> Vec<u8> {
        std::fs::read(r.join(folder).join(name)).unwrap()
    }

    /// Each copy: which menu it has, whether its program fits it, and that
    /// nothing else was left in its folder.
    fn whole_with(r: &Path, folder: &str, menu: &str) {
        assert_eq!(read(r, folder, "limine.conf"), menu.as_bytes(), "{folder}");
        let hash = limine_hashes::blake2b(&r.join(folder).join("limine.conf")).unwrap();
        let program = r.join(folder).join("BOOTX64.EFI");
        assert!(fits(r, &program, Some(&hash)).unwrap(), "{folder}");
        assert_eq!(std::fs::read_dir(r.join(folder)).unwrap().count(), 2);
    }

    #[test]
    fn the_lock_is_found_in_the_program() {
        let hash = "0123456789abcdef".repeat(8);
        let program = |room: &str| format!("MZ Limine ++{room}\0more").into_bytes();
        assert_eq!(locked_hash(&program(&hash)), Some(hash.as_str()));
        // Nothing locked in, and something that's only part of a hash.
        assert_eq!(locked_hash(&program(&"0".repeat(128))), None);
        assert_eq!(locked_hash(&program(&hash[1..])), None);
        assert_eq!(locked_hash(&limine("first")), None);
    }

    #[test]
    fn each_copy_is_locked_to_its_own_menu_and_follows_a_new_one() {
        let dir = computer();
        let r = dir.path();
        assert!(!is_locked(r));
        for kernel in ["one", "two"] {
            follow_with(r, &menu(kernel), &stand_in).unwrap();
            whole_with(r, MAIN, &menu(kernel));
            whole_with(r, FALLBACK, &menu(kernel));
        }
        assert!(is_locked(r));
        // The same menu again: nothing to do, so neither tool runs.
        let unused = |_: &Path, _: Option<&str>| -> Result<()> { panic!("not needed") };
        follow_with(r, &menu("two"), &unused).unwrap();
        // A Limine without the hash (one signed by hand) is made right.
        let program = r.join(MAIN).join("BOOTX64.EFI");
        std::fs::write(&program, limine("by hand")).unwrap();
        follow_with(r, &menu("two"), &stand_in).unwrap();
        whole_with(r, MAIN, &menu("two"));
    }

    #[test]
    fn without_hashes_or_keys_limine_is_left_alone() {
        let dir = computer();
        let r = dir.path();
        let unused = |_: &Path, _: Option<&str>| -> Result<()> { panic!("not needed") };
        follow_with(r, limine::FIRST_LINE, &unused).unwrap();
        std::fs::remove_file(r.join(secureboot::DB_KEY)).unwrap();
        follow_with(r, &menu("one"), &unused).unwrap();
        assert_eq!(read(r, MAIN, "BOOTX64.EFI"), limine("first"));
        assert_eq!(std::fs::read_dir(r.join(MAIN)).unwrap().count(), 1);
    }

    #[test]
    fn turned_off_the_menu_next_to_it_goes_and_it_stays_signed() {
        let dir = computer();
        let r = dir.path();
        follow_with(r, &menu("one"), &stand_in).unwrap();
        follow_with(r, limine::FIRST_LINE, &stand_in).unwrap();
        for folder in [MAIN, FALLBACK] {
            let program = r.join(folder).join("BOOTX64.EFI");
            assert!(secureboot::signed_by_you(r, &program));
            assert_eq!(std::fs::read_dir(r.join(folder)).unwrap().count(), 1);
        }
    }

    #[test]
    fn a_tool_that_fails_or_does_nothing_keeps_the_old_ones() {
        let dir = computer();
        let r = dir.path();
        follow_with(r, &menu("one"), &stand_in).unwrap();
        let fails = |_: &Path, _: Option<&str>| -> Result<()> { bail!("sbctl didn't work") };
        let said = follow_with(r, &menu("two"), &fails)
            .unwrap_err()
            .to_string();
        assert!(said.contains("/boot/EFI/BOOT/BOOTX64.EFI"), "{said}");
        assert!(said.contains("sbctl didn't work"), "{said}");
        assert!(said.contains("bunny boot-menu"), "{said}");
        // It says it worked, but the hash isn't in there.
        let no_hash = |program: &Path, _: Option<&str>| stand_in(program, None);
        follow_with(r, &menu("two"), &no_hash).unwrap_err();
        whole_with(r, MAIN, &menu("one"));
        whole_with(r, FALLBACK, &menu("one"));
    }

    #[test]
    fn a_menu_somebody_else_put_there_is_left_alone() {
        let dir = computer();
        let r = dir.path();
        std::fs::write(r.join(FALLBACK).join("limine.conf"), "/Mine\n").unwrap();
        let said = follow_with(r, &menu("one"), &stand_in).unwrap_err();
        assert!(said.to_string().contains("didn't write"), "{said}");
        assert_eq!(read(r, FALLBACK, "limine.conf"), b"/Mine\n");
        assert_eq!(read(r, FALLBACK, "BOOTX64.EFI"), limine("first"));
    }

    #[test]
    fn a_step_that_fails_puts_the_old_pair_back() {
        let dir = computer();
        let r = dir.path();
        follow_with(r, &menu("one"), &stand_in).unwrap();
        let copy = copies(r).remove(0);
        // The new program isn't there, so the last step fails.
        let new_menu = atomic::staged_name(&copy.menu());
        std::fs::write(&new_menu, menu("two")).unwrap();
        let missing = atomic::staged_name(&copy.program);
        copy.swap(&missing, Some(&new_menu)).unwrap_err();
        whole_with(r, FALLBACK, &menu("one"));
    }

    #[test]
    fn a_power_cut_halfway_is_put_right_by_the_next_one() {
        // After the first step, and after the new menu is there.
        for new_menu_there in [false, true] {
            let dir = computer();
            let r = dir.path();
            follow_with(r, &menu("one"), &stand_in).unwrap();
            let copy = copies(r).pop().unwrap();
            assert_eq!(copy.name, "EFI/limine/BOOTX64.EFI");
            std::fs::rename(&copy.program, copy.old_program()).unwrap();
            if new_menu_there {
                std::fs::rename(copy.menu(), copy.old_menu()).unwrap();
                std::fs::write(copy.menu(), menu("two")).unwrap();
            }
            // Meanwhile the fallback is whole: that's what starts.
            whole_with(r, FALLBACK, &menu("one"));
            follow_with(r, &menu("two"), &stand_in).unwrap();
            whole_with(r, MAIN, &menu("two"));
            whole_with(r, FALLBACK, &menu("two"));
        }
    }
}
