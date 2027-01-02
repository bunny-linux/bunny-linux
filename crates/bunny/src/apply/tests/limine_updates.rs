//! Limine's program on the EFI partition after emerge installs Limine
//! (`apply/limine_code.rs`), and everything that can go wrong with it.

use super::*;
use crate::secureboot::tests::{pe_signed_with, OTHER, OWN};
use crate::secureboot::{is_signed, signed_by_you, DB_CERT, DB_KEY};

const LIMINE_UPDATED: &str = ">>> Emerging (1 of 1) sys-boot/limine-12.12.0::gentoo\n\
                              >>> Completed (1 of 1) sys-boot/limine-12.12.0::gentoo\n";
const MAIN: &str = "boot/EFI/limine/BOOTX64.EFI";
const FALLBACK: &str = "boot/EFI/BOOT/BOOTX64.EFI";
const FORTNITE: &str = "boot/EFI/cachyos-eac/BOOTX64.EFI";
const PACKAGE: &str = "usr/share/limine/BOOTX64.EFI";

/// A file that looks like Limine, unsigned.
fn limine(version: &str) -> Vec<u8> {
    format!("MZ.. Limine {version}. No volume contained a Limine configuration file").into_bytes()
}

/// The same, signed with this certificate's key.
fn signed_limine(version: &str, cert: &str) -> Vec<u8> {
    let mut bytes = pe_signed_with(cert);
    bytes.extend(limine(version));
    bytes
}

/// A menu's hash, as it is in a Limine locked to that menu.
fn menu_hash() -> String {
    "0123456789abcdef".repeat(8)
}

/// Limine with this menu hash in it, signed with your key.
fn locked_limine(version: &str, hash: &str) -> Vec<u8> {
    let mut bytes = signed_limine(version, OWN);
    bytes.extend(format!("++{hash}\0").into_bytes());
    bytes
}

fn put(r: &Path, path: &str, bytes: &[u8]) {
    let path = r.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn read(r: &Path, path: &str) -> Vec<u8> {
    std::fs::read(r.join(path)).unwrap()
}

/// A system that starts with Limine, with `old` in both places, and the
/// Fortnite start next to it. The package just installed Limine 2.
fn installed_with_limine(old: &[u8]) -> tempfile::TempDir {
    let dir = fake_system();
    let r = dir.path();
    write(
        r,
        "proc/self/mountinfo",
        "30 1 0:30 /@ / rw - btrfs /dev/mapper/bunny-root rw\n\
         40 30 254:1 / /boot rw,relatime - vfat /dev/vda1 rw,fmask=0077\n",
    );
    write(r, "boot/limine/limine.conf", "# the menu\n");
    put(r, MAIN, old);
    put(r, FALLBACK, old);
    put(r, FORTNITE, &signed_limine("theirs", OTHER));
    put(r, PACKAGE, &limine("2"));
    dir
}

/// sbctl and your own keys.
fn your_keys(r: &Path) {
    write(r, "usr/bin/sbctl", "");
    write(r, DB_KEY, "key");
    write(r, DB_CERT, OWN);
}

/// Records commands; `sbctl sign` signs the file, unless `sbctl_fails`, and
/// `limine enroll-config` writes the hash into it, unless `lock_does_nothing`.
#[derive(Default)]
struct SbctlRunner {
    commands: Vec<String>,
    sbctl_fails: bool,
    lock_does_nothing: bool,
    dry: bool,
}

impl Runner for SbctlRunner {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        self.commands.push(cmd.join(" "));
        Ok(true)
    }

    fn run_quiet(&mut self, cmd: &[String], _: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
        self.commands.push(cmd.join(" "));
        if cmd[0] == "limine" {
            let mut bytes = std::fs::read(&cmd[2]).unwrap();
            assert_eq!(bytes, limine("2"), "the new one, not signed yet");
            if !self.lock_does_nothing {
                bytes.extend(format!("++{}\0", cmd[3]).into_bytes());
                std::fs::write(&cmd[2], bytes).unwrap();
            }
            return Ok((true, String::new()));
        }
        if self.sbctl_fails {
            return Ok((false, "✗ failed signing: no space left\n".into()));
        }
        let file = Path::new(cmd.last().unwrap());
        let new = std::fs::read(file).unwrap();
        assert!(new.starts_with(&limine("2")), "the new one");
        std::fs::write(file, [pe_signed_with(OWN), new].concat()).unwrap();
        Ok((true, String::new()))
    }

    fn dry(&self) -> bool {
        self.dry
    }
}

/// Runs the step after an install of `package`; returns the notes.
fn refresh(r: &Path, runner: &mut SbctlRunner, package: &str) -> String {
    let mut outcome = Outcome {
        installed: vec![package.to_string()],
        backup_dir: r.join("backup"),
        ..Outcome::default()
    };
    limine_code::refresh(r, runner, &mut outcome).unwrap();
    outcome.notes.join("\n\n")
}

/// Nothing left next to Limine under a temporary name.
fn no_leftovers(r: &Path) {
    for copy in [MAIN, FALLBACK] {
        let dir = r.join(copy).parent().unwrap().to_path_buf();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "{dir:?}");
    }
}

#[test]
fn an_update_reaches_both_copies() {
    let root = installed_with_limine(&limine("1"));
    let r = root.path();
    let theirs = read(r, FORTNITE);
    let mut runner = SbctlRunner::default();
    let notes = refresh(r, &mut runner, "sys-boot/limine");
    for copy in [MAIN, FALLBACK] {
        assert_eq!(read(r, copy), limine("2"));
        let saved = copy.replacen("boot/", "backup/limine-boot-code/", 1);
        assert_eq!(read(r, &saved), limine("1"));
    }
    assert!(
        notes.contains("EFI/limine/BOOTX64.EFI and EFI/BOOT/BOOTX64.EFI."),
        "{notes}"
    );
    assert!(!notes.contains("signed"), "{notes}");
    assert!(runner.commands.is_empty(), "{:?}", runner.commands);
    assert_eq!(read(r, FORTNITE), theirs, "never touched");
    no_leftovers(r);

    // Installed once more, the same version: nothing to do or say.
    assert_eq!(refresh(r, &mut runner, "sys-boot/limine"), "");
}

#[test]
fn a_signed_limine_gets_a_signed_one() {
    let root = installed_with_limine(&signed_limine("1", OWN));
    let r = root.path();
    your_keys(r);
    let theirs = read(r, FORTNITE);
    let mut runner = SbctlRunner::default();
    let notes = refresh(r, &mut runner, "sys-boot/limine");
    for copy in [MAIN, FALLBACK] {
        assert_eq!(read(r, copy), signed_limine("2", OWN));
        assert!(signed_by_you(r, &r.join(copy)));
    }
    // Signed beside the old one, and not kept in sbctl's list by that name.
    assert_eq!(runner.commands.len(), 2, "{:?}", runner.commands);
    for command in &runner.commands {
        assert!(command.starts_with("sbctl sign /"), "{command}");
        assert!(command.ends_with("/.BOOTX64.EFI.bunny-new"), "{command}");
        assert!(!command.contains("cachyos"), "{command}");
    }
    assert!(
        notes.contains("signed with your Secure Boot keys"),
        "{notes}"
    );
    assert_eq!(read(r, FORTNITE), theirs, "never touched or signed");
    no_leftovers(r);
}

#[test]
fn a_limine_the_package_signed_isnt_signed_again() {
    let root = installed_with_limine(&signed_limine("1", OWN));
    let r = root.path();
    your_keys(r);
    put(r, PACKAGE, &signed_limine("2", OWN));
    let mut runner = SbctlRunner::default();
    refresh(r, &mut runner, "sys-boot/limine");
    assert_eq!(read(r, MAIN), signed_limine("2", OWN));
    assert!(runner.commands.is_empty(), "{:?}", runner.commands);
}

/// Without the lock, a signed Limine would start any menu.
#[test]
fn a_locked_limine_stays_locked_to_the_same_menu() {
    let hash = menu_hash();
    let root = installed_with_limine(&locked_limine("1", &hash));
    let r = root.path();
    your_keys(r);
    // Somebody changed the menu: the new Limine must not accept this one.
    write(r, "boot/EFI/limine/limine.conf", "/Evil\n");
    write(r, "boot/EFI/BOOT/limine.conf", "/Evil\n");
    let mut runner = SbctlRunner::default();
    let notes = refresh(r, &mut runner, "sys-boot/limine");
    for copy in [MAIN, FALLBACK] {
        assert_eq!(read(r, copy), locked_limine("2", &hash));
    }
    // Locked first: the other way round, the lock would break the signature.
    let tools: Vec<&str> = runner.commands.iter().map(|c| &c[..6]).collect();
    assert_eq!(tools, ["limine", "sbctl ", "limine", "sbctl "]);
    assert!(
        notes.contains("Its menu is locked into it, as before."),
        "{notes}"
    );
}

#[test]
fn when_the_new_limine_cant_be_locked_the_old_one_stays() {
    let hash = menu_hash();
    let old = locked_limine("1", &hash);
    let root = installed_with_limine(&old);
    let r = root.path();
    your_keys(r);
    // The tool says it worked, but the hash isn't in there.
    let mut runner = SbctlRunner {
        lock_does_nothing: true,
        ..Default::default()
    };
    let notes = refresh(r, &mut runner, "sys-boot/limine");
    for copy in [MAIN, FALLBACK] {
        assert_eq!(read(r, copy), old);
    }
    assert!(!runner.commands.iter().any(|c| c.starts_with("sbctl")));
    assert!(
        notes.contains("locking its menu into it didn't work"),
        "{notes}"
    );
    // By hand, the lock comes before the signature too, and it's the old
    // Limine's: the menu that's there now could be one somebody changed.
    let lock = notes.find(&format!(
        "limine enroll-config /boot/EFI/limine/new.efi {hash}\n"
    ));
    let sign = notes.find("sbctl sign /boot/EFI/limine/new.efi");
    assert!(lock.is_some() && lock < sign, "{notes}");
    no_leftovers(r);
}

#[test]
fn when_signing_fails_the_old_limine_stays() {
    let old = signed_limine("1", OWN);
    let root = installed_with_limine(&old);
    let r = root.path();
    your_keys(r);
    let mut runner = SbctlRunner {
        sbctl_fails: true,
        ..Default::default()
    };
    let notes = refresh(r, &mut runner, "sys-boot/limine");
    for copy in [MAIN, FALLBACK] {
        assert_eq!(read(r, copy), old);
    }
    assert!(
        notes.contains("sbctl said: ✗ failed signing: no space left"),
        "{notes}"
    );
    assert!(
        notes.contains("the computer still starts with it"),
        "{notes}"
    );
    // By hand, it's signed before it goes in place too.
    assert!(
        notes.contains(
            "sbctl sign /boot/EFI/limine/new.efi && doas mv /boot/EFI/limine/new.efi \
             /boot/EFI/limine/BOOTX64.EFI"
        ) || notes.contains(
            "sbctl sign /boot/EFI/limine/new.efi && sudo mv /boot/EFI/limine/new.efi \
             /boot/EFI/limine/BOOTX64.EFI"
        ),
        "{notes}"
    );
    no_leftovers(r);
}

#[test]
fn a_full_efi_partition_leaves_the_old_limine() {
    let root = installed_with_limine(&limine("1"));
    let r = root.path();
    crate::atomic::test_failures::fail_writes_to("BOOTX64.EFI", libc::ENOSPC);
    let notes = refresh(r, &mut SbctlRunner::default(), "sys-boot/limine");
    for copy in [MAIN, FALLBACK] {
        assert_eq!(read(r, copy), limine("1"));
    }
    assert!(notes.contains("the EFI partition is full"), "{notes}");
    assert!(!notes.contains("sbctl"), "it wasn't signed: {notes}");
    no_leftovers(r);
}

/// Signed by someone else, or your keys are gone: an unsigned one there
/// could stop the computer from starting.
#[test]
fn a_signature_bunny_cant_make_is_left_alone() {
    for (cert, keys) in [(OTHER, true), (OWN, false)] {
        let old = signed_limine("1", cert);
        let root = installed_with_limine(&old);
        let r = root.path();
        if keys {
            your_keys(r);
        }
        let mut runner = SbctlRunner::default();
        let notes = refresh(r, &mut runner, "sys-boot/limine");
        assert_eq!(read(r, MAIN), old);
        assert_eq!(read(r, FALLBACK), old);
        assert!(is_signed(&r.join(MAIN)));
        assert!(notes.contains("not with a key bunny can use"), "{notes}");
        assert!(runner.commands.is_empty(), "{:?}", runner.commands);
    }
}

#[test]
fn a_fallback_that_isnt_limine_is_left_alone() {
    let root = installed_with_limine(&limine("1"));
    let r = root.path();
    put(r, FALLBACK, b"MZ systemd-boot");
    let notes = refresh(r, &mut SbctlRunner::default(), "sys-boot/limine");
    assert_eq!(read(r, MAIN), limine("2"));
    assert_eq!(read(r, FALLBACK), b"MZ systemd-boot");
    assert!(!notes.contains("EFI/BOOT/"), "{notes}");
}

#[test]
fn a_package_file_that_isnt_limine_never_goes_in_place() {
    let root = installed_with_limine(&limine("1"));
    let r = root.path();
    put(r, PACKAGE, b"");
    let notes = refresh(r, &mut SbctlRunner::default(), "sys-boot/limine");
    assert_eq!(read(r, MAIN), limine("1"));
    assert!(notes.contains("doesn't look like Limine"), "{notes}");
}

#[test]
fn nothing_happens_without_a_limine_update_or_on_a_grub_computer() {
    let root = installed_with_limine(&limine("1"));
    let r = root.path();
    let mut runner = SbctlRunner::default();
    assert_eq!(refresh(r, &mut runner, "app-editors/neovim"), "");
    assert!(limine_code::has_copies(r));

    // Limine installed as a package, but bunny's menu for it isn't there.
    std::fs::remove_file(r.join("boot/limine/limine.conf")).unwrap();
    assert_eq!(refresh(r, &mut runner, "sys-boot/limine"), "");
    assert!(!limine_code::has_copies(r));
    assert_eq!(read(r, MAIN), limine("1"));
}

#[test]
fn an_unmounted_efi_partition_is_said_not_guessed() {
    let root = installed_with_limine(&limine("1"));
    let r = root.path();
    write(r, "proc/self/mountinfo", "");
    write(r, "etc/fstab", "UUID=ABCD /boot vfat umask=0077 0 2\n");
    let notes = refresh(r, &mut SbctlRunner::default(), "sys-boot/limine");
    assert!(notes.contains("isn't mounted"), "{notes}");
    assert!(notes.contains(" mount /boot\n"), "{notes}");
    assert_eq!(read(r, MAIN), limine("1"));
}

#[test]
fn a_dry_run_only_prints() {
    let root = installed_with_limine(&limine("1"));
    let r = root.path();
    let mut runner = SbctlRunner {
        dry: true,
        ..Default::default()
    };
    assert_eq!(refresh(r, &mut runner, "sys-boot/limine"), "");
    assert_eq!(runner.commands.len(), 2, "{:?}", runner.commands);
    assert_eq!(read(r, MAIN), limine("1"));
    assert!(!r.join("backup").exists());
}

/// The whole switch: the step runs after emerge, and also when emerge
/// stopped after Limine was in.
#[test]
fn a_switch_that_updates_limine_puts_it_in_place() {
    let root = installed_with_limine(&limine("1"));
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner::new(r, LIMINE_UPDATED);
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert_eq!(read(r, MAIN), limine("2"));
    assert!(
        outcome
            .notes
            .iter()
            .any(|n| n.starts_with("Limine itself was updated, so bunny put the new one")),
        "{:?}",
        outcome.notes
    );
}

#[test]
fn limine_installed_before_emerge_stopped_is_put_in_place_too() {
    let root = installed_with_limine(&limine("1"));
    let r = root.path();
    let mut outcome = Outcome {
        installed: vec!["sys-boot/limine".into()],
        backup_dir: r.join("backup"),
        ..Outcome::default()
    };
    let mut runner = SbctlRunner::default();
    let text =
        refresh_after_failure(r, &mut runner, &mut outcome, "emerge stopped.".into()).unwrap();
    assert_eq!(read(r, MAIN), limine("2"));
    assert!(
        text.starts_with("emerge stopped.\n\nLimine itself was updated"),
        "{text}"
    );
}
