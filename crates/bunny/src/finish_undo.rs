//! Finishing an undo from the boot menu, on the first start afterwards.
//!
//! The boot menu's undo runs in the startup image, before the system is
//! mounted. When `/boot` is its own partition (the EFI partition on an
//! encrypted disk), the startup image can't reach it, so `/boot` keeps the
//! newer kernel while the system went back. The undo entry itself boots the
//! older kernel from its copy in `/boot/bunny/files/`, so that first start
//! works, but the next normal start would use the newer kernel, whose
//! drivers the restored system doesn't have.
//!
//! So the startup image leaves a note in the restored system
//! ([`MARKER`], holding the generation's name), and an early OpenRC service
//! ([`SERVICE`]) runs `bunny finish-undo`. That keeps a copy of the newer
//! kernel files for the version that was undone (so you can go forward to it
//! again), puts `/boot`'s kernel files back as they were for that generation
//! (from the copies bunny keeps for each one), rebuilds the boot menu,
//! removes the note, and writes [`RECORD`] so `bunny status` can say what
//! happened.

use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::apply::Runner;

/// Left by the boot menu's undo, relative to the root.
pub const MARKER: &str = "var/lib/bunny/boot-undo";
/// What finishing it did, for `bunny status`.
pub const RECORD: &str = "var/lib/bunny/boot-undo-done.toml";
/// The OpenRC service that runs `bunny finish-undo` at start-up.
pub const SERVICE: &str = "bunny-finish-undo";
pub const SERVICE_SCRIPT: &str = include_str!("boot/bunny-finish-undo.initd");

/// What finishing an undo did, kept for `bunny status`.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// The generation the boot menu went back to.
    pub to: String,
    /// When it was finished, like `20261119-080000`.
    pub at: String,
    /// Kernel versions in `/boot` before and after.
    #[serde(default)]
    pub kernels_before: Vec<String>,
    #[serde(default)]
    pub kernels_after: Vec<String>,
    /// The kernel files were already right, so only the boot menu needed
    /// rebuilding.
    #[serde(default)]
    pub menu_only: bool,
    /// Why the kernel files of the version that was undone couldn't be kept,
    /// if they couldn't. Going forward to it again then has none to put back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_kept: Option<String>,
    /// What went wrong, if anything. The note stays, so the next start tries
    /// again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// What [`finish`] did.
#[derive(Debug, PartialEq)]
pub enum Finished {
    /// No undo from the boot menu is waiting.
    NothingWaiting,
    /// `/boot` is part of the system, so it already went back with it.
    NotNeeded,
    /// No kernel copies were saved for that generation (made by an older
    /// bunny), so `/boot` is left as it is.
    NoCopies(String),
    /// `/boot` already had that generation's kernel; the boot menu was
    /// rebuilt.
    AlreadyRight(String),
    /// `/boot`'s kernel was put back (the record may still note a problem
    /// with rebuilding the boot menu).
    Restored(Record),
    /// Putting it back failed; the note stays so the next start tries again.
    Failed(Record),
}

/// The generation an undo from the boot menu went back to, if one is
/// waiting to be finished.
pub fn waiting(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join(MARKER)).ok()?;
    let name = text.trim();
    valid_name(name).then(|| name.to_string())
}

fn valid_name(name: &str) -> bool {
    name.starts_with("bunny-") && !name.contains('/') && !name.contains("..")
}

/// Reads what the last finished undo did.
pub fn read_record(root: &Path) -> Option<Record> {
    toml::from_str(&std::fs::read_to_string(root.join(RECORD)).ok()?).ok()
}

fn write_record(root: &Path, record: &Record) -> Result<()> {
    let path = root.join(RECORD);
    std::fs::write(&path, toml::to_string(record)?)
        .with_context(|| format!("Couldn't write {}", path.display()))
}

fn clear_marker(root: &Path) -> Result<()> {
    let path = root.join(MARKER);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("Couldn't remove {}", path.display())),
    }
}

/// Keeps `/boot`'s kernel files for the version the boot menu went back from,
/// like `bunny rollback` does before it changes anything. The startup image
/// saved that version as `bunny-<at>-before-rollback`, but couldn't reach
/// `/boot`. Returns why it couldn't be done, if it couldn't.
fn keep_undone_kernel(root: &Path, at: &str) -> Option<String> {
    use crate::kernels::Saved;
    let before = format!("bunny-{at}-before-rollback");
    if !valid_name(&before) || !root.join(".snapshots").join(&before).is_dir() {
        // That version is gone (`bunny clean`), so nothing needs its kernel.
        return None;
    }
    let mb = |b: u64| b.div_ceil(1024 * 1024);
    match crate::kernels::save(root, &before) {
        Ok(Saved::Done { .. } | Saved::NothingToSave) => None,
        Ok(Saved::NoRoom { needed, free }) => Some(format!(
            "there wasn't room on /boot: {} MB needed, {} MB free",
            mb(needed),
            mb(free)
        )),
        Err(e) => {
            // Copies made before it failed would only take up the room the
            // older kernel needs.
            let _ = crate::kernels::tidy(root);
            Some(format!("{e:#}"))
        }
    }
}

/// What to say when the undone version's kernel files weren't kept.
pub fn not_kept_words(why: &str) -> String {
    format!(
        "The kernel files of the version you went back from weren't kept ({why}), so going \
         forward to it again can't put them back."
    )
}

/// Finishes a waiting undo from the boot menu: keeps the undone version's
/// kernel files, puts `/boot`'s kernel files
/// back for that generation and rebuilds the boot menu. Commands go through
/// `runner`, so a test root only prints them.
pub fn finish(root: &Path, runner: &mut dyn Runner, stamp: &str) -> Result<Finished> {
    let Some(generation) = waiting(root) else {
        // A note with a name that isn't a generation is never acted on.
        if root.join(MARKER).exists() {
            clear_marker(root)?;
        }
        return Ok(Finished::NothingWaiting);
    };
    // Only while that undo is still the last thing that happened. A note
    // carried into a later snapshot (a switch made before it was finished)
    // is stale: acting on it would put the wrong kernel back.
    let Some(undo) = crate::notes::read_state(root).filter(|s| {
        s.last == crate::notes::Kind::Rollback && s.to.as_deref() == Some(generation.as_str())
    }) else {
        clear_marker(root)?;
        return Ok(Finished::NothingWaiting);
    };
    if !crate::kernels::separate_boot(&crate::kernels::mountinfo(root)) {
        clear_marker(root)?;
        return Ok(Finished::NotNeeded);
    }
    // The undo entry the startup image couldn't remove (it's on /boot).
    if let Err(e) = crate::boot::drop_entry_in(root) {
        eprintln!(
            "{}",
            crate::progress::say(&format!("  Note: couldn't tidy the boot menu ({e:#})."))
        );
    }
    // An earlier try at this same undo that didn't get to the end. Its
    // kernel files may already be back while the boot menu isn't rebuilt, so
    // "/boot already has the right files" doesn't mean it's finished.
    let earlier = read_record(root).filter(|r| r.to == generation && r.problem.is_some());
    // Only before the first try: after that, /boot may already have (some of)
    // the older files, which aren't the undone version's.
    let not_kept = match &earlier {
        Some(r) => r.not_kept.clone(),
        None => keep_undone_kernel(root, &undo.at),
    };
    let Some(plan) = crate::kernels::restore_plan(root, &generation) else {
        clear_marker(root)?;
        return Ok(Finished::NoCopies(generation));
    };
    let menu_only = plan.is_empty() && earlier.as_ref().is_none_or(|r| r.menu_only);
    let mut record = Record {
        to: generation.clone(),
        at: stamp.to_string(),
        // What /boot had before the first try, not what that try left.
        kernels_before: earlier
            .map(|r| r.kernels_before)
            .unwrap_or_else(|| plan.versions_now.clone()),
        kernels_after: plan.versions_then.clone(),
        menu_only,
        // The older kernel goes back even so: the running system needs it.
        not_kept,
        problem: Some("it was interrupted".to_string()),
    };
    // Written before anything changes, so if the computer is turned off
    // part-way, the next start knows there's still work to do.
    write_record(root, &record)?;
    if let Err(e) = crate::kernels::restore(root, &generation) {
        record.problem = Some(format!("couldn't copy the kernel files back ({e:#})"));
        write_record(root, &record)?;
        return Ok(Finished::Failed(record));
    }
    record.problem = None;
    // Always, even when the kernel files already matched: the menu is on
    // /boot too, so it's still the one the undone change wrote, while the
    // settings it's made from (/etc/default/grub) went back.
    let cfg = root.join("boot/grub/grub.cfg");
    if cfg.is_file() {
        if let Some(why) = crate::boot::rebuild_grub_cfg(root, runner)? {
            record.problem = Some(if menu_only {
                format!("the boot menu couldn't be rebuilt ({why})")
            } else {
                format!("the kernel files are back, but the boot menu couldn't be rebuilt ({why})")
            });
        }
    } else if crate::boot::limine::in_use(root) {
        if let Some(why) =
            crate::boot::limine::rewrite(root, crate::apply::limine_after_undo(root).as_deref())
        {
            record.problem = Some(format!("Limine's boot menu couldn't be rewritten ({why})"));
        }
    }
    if menu_only && record.problem.is_none() {
        // No kernel was put back, so there's nothing for `bunny status` to say.
        std::fs::remove_file(root.join(RECORD))
            .with_context(|| format!("Couldn't remove {}", root.join(RECORD).display()))?;
        clear_marker(root)?;
        return Ok(Finished::AlreadyRight(generation));
    }
    write_record(root, &record)?;
    if record.problem.is_some() {
        return Ok(Finished::Failed(record));
    }
    clear_marker(root)?;
    Ok(Finished::Restored(record))
}

/// What [`finish`] did, in plain words (for the start-up log and
/// `bunny finish-undo`).
pub fn describe(finished: &Finished) -> String {
    match finished {
        Finished::NothingWaiting => "There's no undo from the boot menu to finish.".to_string(),
        Finished::NotNeeded => "The undo from the boot menu is complete: /boot is part of the \
                                system, so its kernel went back with it."
            .to_string(),
        Finished::NoCopies(generation) => format!(
            "No copy of the kernel was kept for {generation} (it was saved by an older bunny), \
             so /boot keeps the kernel it has. `bunny status` says if that's a problem."
        ),
        Finished::AlreadyRight(generation) => {
            format!(
                "/boot already has the kernel that {generation} used, and the boot menu is up to date."
            )
        }
        Finished::Restored(record) => {
            let then = record.kernels_after.join(", ");
            let mut text = if record.kernels_before == record.kernels_after {
                format!("/boot's kernel {then} is back as it was, and the boot menu is up to date.")
            } else {
                format!(
                    "/boot has kernel {then} again (it had {}), and the boot menu is up to date.",
                    record.kernels_before.join(", ")
                )
            };
            if let Some(why) = &record.not_kept {
                text.push(' ');
                text.push_str(&not_kept_words(why));
            }
            text
        }
        Finished::Failed(record) => format!(
            "Couldn't finish the undo from the boot menu: {}. bunny tries again at the next \
             start, or run: {} bunny finish-undo",
            record.problem.as_deref().unwrap_or("something went wrong"),
            crate::security::admin()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTINFO: &str = "\
22 1 0:21 /@ / rw,noatime shared:1 - btrfs /dev/mapper/root rw,subvol=/@
24 22 259:1 / /boot rw,relatime shared:3 - vfat /dev/vda1 rw
";

    /// What the startup image calls the version it went back from.
    const UNDONE: &str = "bunny-20261119-075900-before-rollback";

    struct Recorder {
        commands: Vec<String>,
        succeed: bool,
    }

    impl Runner for Recorder {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            self.commands.push(cmd.join(" "));
            Ok(self.succeed)
        }
    }

    fn recorder() -> Recorder {
        Recorder {
            commands: vec![],
            succeed: true,
        }
    }

    fn write(root: &Path, path: &str, text: &str) {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn rolled_back_to(generation: &str) -> crate::notes::State {
        crate::notes::State {
            last: crate::notes::Kind::Rollback,
            at: "20261119-075900".into(),
            to: Some(generation.into()),
            update: false,
        }
    }

    #[test]
    fn a_stale_note_is_dropped() {
        let dir = undone_system();
        let r = dir.path();
        // A switch happened since (the note came back with a later snapshot).
        crate::notes::write_state(
            r,
            &crate::notes::State {
                last: crate::notes::Kind::Switch,
                at: "20261119-090000".into(),
                to: None,
                update: false,
            },
        )
        .unwrap();
        let mut runner = recorder();
        assert_eq!(
            finish(r, &mut runner, "x").unwrap(),
            Finished::NothingWaiting
        );
        assert!(r.join("boot/vmlinuz-6.12.60").exists());
        assert!(!r.join(MARKER).exists());
        // Another rollback, to a different generation, makes it stale too.
        write(r, MARKER, "bunny-old\n");
        crate::notes::write_state(r, &rolled_back_to("bunny-other")).unwrap();
        assert_eq!(
            finish(r, &mut runner, "x").unwrap(),
            Finished::NothingWaiting
        );
        assert!(r.join("boot/vmlinuz-6.12.60").exists());
    }

    /// A system that was undone from the boot menu to `bunny-old`, whose
    /// kernel was 6.12.58; /boot still has 6.12.60 from the newer version.
    fn undone_system() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "proc/self/mountinfo", MOUNTINFO);
        write(r, MARKER, "bunny-old\n");
        std::fs::create_dir_all(r.join(".snapshots/bunny-old")).unwrap();
        // The startup image saved the system it replaced.
        std::fs::create_dir_all(r.join(".snapshots").join(UNDONE)).unwrap();
        crate::notes::write_state(r, &rolled_back_to("bunny-old")).unwrap();
        write(r, "boot/grub/grub.cfg", "menu");
        write(
            r,
            "boot/grub/custom.cfg",
            "### BEGIN bunny: undo entry (written by bunny; edit bunny.toml instead)\n\
             menuentry 'undo' {}\n### END bunny\n",
        );
        write(r, "boot/bunny/files/vmlinuz-6.12.58", "old kernel");
        write(r, "boot/bunny/files/initramfs-6.12.58.img", "old image");
        write(
            r,
            "boot/bunny/generations/bunny-old",
            "vmlinuz-6.12.58 vmlinuz-6.12.58\ninitramfs-6.12.58.img initramfs-6.12.58.img\n",
        );
        write(r, "boot/vmlinuz-6.12.60", "new kernel");
        write(r, "boot/initramfs-6.12.60.img", "new image");
        std::fs::create_dir_all(r.join("lib/modules/6.12.58")).unwrap();
        dir
    }

    #[test]
    fn puts_the_kernel_back_and_rebuilds_the_menu() {
        let dir = undone_system();
        let r = dir.path();
        let mut runner = recorder();
        let done = finish(r, &mut runner, "20261119-080000").unwrap();

        let Finished::Restored(record) = &done else {
            panic!("{done:?}");
        };
        assert_eq!(record.kernels_before, ["6.12.60"]);
        assert_eq!(record.kernels_after, ["6.12.58"]);
        assert_eq!(
            std::fs::read_to_string(r.join("boot/vmlinuz-6.12.58")).unwrap(),
            "old kernel"
        );
        assert!(!r.join("boot/vmlinuz-6.12.60").exists());
        assert!(!r.join("boot/initramfs-6.12.60.img").exists());
        assert_eq!(
            runner.commands,
            [format!(
                "grub-mkconfig -o {}",
                r.join("boot/grub/grub.cfg").display()
            )]
        );
        // The stale undo entry is gone, the note is cleared, and the record
        // is there for `bunny status`.
        assert!(!std::fs::read_to_string(r.join("boot/grub/custom.cfg"))
            .unwrap()
            .contains("undo"));
        assert!(!r.join(MARKER).exists());
        assert_eq!(read_record(r).as_ref(), Some(record));
        // The kernel warning in `bunny status` is gone too.
        assert!(crate::kernels::missing_modules(r, r).is_empty());

        let text = describe(&done);
        assert!(
            text.contains("/boot has kernel 6.12.58 again (it had 6.12.60)"),
            "{text}"
        );
    }

    #[test]
    fn does_nothing_without_a_note() {
        let dir = undone_system();
        let r = dir.path();
        std::fs::remove_file(r.join(MARKER)).unwrap();
        let mut runner = recorder();
        assert_eq!(
            finish(r, &mut runner, "x").unwrap(),
            Finished::NothingWaiting
        );
        assert!(runner.commands.is_empty());
        assert!(r.join("boot/vmlinuz-6.12.60").exists());
    }

    #[test]
    fn a_bad_name_in_the_note_is_ignored() {
        for name in ["../etc", "bunny-x/../../y", "@home"] {
            let dir = undone_system();
            let r = dir.path();
            write(r, MARKER, name);
            let mut runner = recorder();
            assert_eq!(
                finish(r, &mut runner, "x").unwrap(),
                Finished::NothingWaiting,
                "{name}"
            );
            assert!(r.join("boot/vmlinuz-6.12.60").exists(), "{name}");
            assert!(!r.join(MARKER).exists(), "{name}");
        }
    }

    #[test]
    fn boot_inside_the_system_needs_nothing() {
        let dir = undone_system();
        let r = dir.path();
        write(r, "proc/self/mountinfo", MOUNTINFO.lines().next().unwrap());
        let mut runner = recorder();
        assert_eq!(finish(r, &mut runner, "x").unwrap(), Finished::NotNeeded);
        assert!(!r.join(MARKER).exists());
        assert!(r.join("boot/vmlinuz-6.12.60").exists());
    }

    #[test]
    fn no_copies_leaves_boot_alone() {
        let dir = undone_system();
        let r = dir.path();
        std::fs::remove_file(r.join("boot/bunny/generations/bunny-old")).unwrap();
        let mut runner = recorder();
        assert_eq!(
            finish(r, &mut runner, "x").unwrap(),
            Finished::NoCopies("bunny-old".into())
        );
        assert!(r.join("boot/vmlinuz-6.12.60").exists());
        assert!(!r.join(MARKER).exists());
    }

    /// Like [`undone_system`], but the undone change left the kernel files
    /// alone: only the boot menu on /boot is still the newer one.
    fn undone_with_the_same_kernel() -> tempfile::TempDir {
        let dir = undone_system();
        let r = dir.path();
        std::fs::remove_file(r.join("boot/vmlinuz-6.12.60")).unwrap();
        std::fs::remove_file(r.join("boot/initramfs-6.12.60.img")).unwrap();
        write(r, "boot/vmlinuz-6.12.58", "old kernel");
        write(r, "boot/initramfs-6.12.58.img", "old image");
        dir
    }

    /// Writes a fixed menu, like grub-mkconfig would.
    struct Mkconfig(&'static str);
    impl Runner for Mkconfig {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            std::fs::write(&cmd[2], self.0)?;
            Ok(true)
        }
    }

    #[test]
    fn a_menu_the_undone_change_broke_is_rebuilt() {
        let dir = undone_with_the_same_kernel();
        let r = dir.path();
        write(r, "proc/cmdline", "root=UUID=1 ro rd.luks.uuid=abc\n");
        write(r, "boot/grub/grub.cfg", "linux /vmlinuz ro\n");
        let done = finish(
            r,
            &mut Mkconfig("linux /vmlinuz ro rd.luks.uuid=abc\n"),
            "x",
        )
        .unwrap();
        assert_eq!(done, Finished::AlreadyRight("bunny-old".into()));
        assert!(std::fs::read_to_string(r.join("boot/grub/grub.cfg"))
            .unwrap()
            .contains("rd.luks.uuid=abc"));
        assert!(describe(&done).contains("boot menu is up to date"));
        assert!(!r.join(MARKER).exists());
        // No kernel was put back, so `bunny status` doesn't say one was.
        assert_eq!(read_record(r), None);
    }

    #[test]
    fn a_failed_rebuild_with_the_same_kernel_is_tried_again() {
        let dir = undone_with_the_same_kernel();
        let r = dir.path();
        write(r, "proc/cmdline", "root=UUID=1 ro rd.luks.uuid=abc\n");
        let good = "linux /old rd.luks.uuid=abc\n";
        write(r, "boot/grub/grub.cfg", good);
        // The new menu couldn't unlock the disk: the old one is kept.
        for stamp in ["first", "second"] {
            let done = finish(r, &mut Mkconfig("linux /vmlinuz ro\n"), stamp).unwrap();
            assert!(matches!(done, Finished::Failed(_)), "{done:?}");
            let text = describe(&done);
            assert!(!text.contains("kernel files are back"), "{text}");
            assert_eq!(
                std::fs::read_to_string(r.join("boot/grub/grub.cfg")).unwrap(),
                good
            );
            assert!(r.join(MARKER).exists());
        }
        let done = finish(r, &mut Mkconfig("linux /new rd.luks.uuid=abc\n"), "third").unwrap();
        assert_eq!(done, Finished::AlreadyRight("bunny-old".into()));
        assert!(!r.join(MARKER).exists());
        assert_eq!(read_record(r), None);
    }

    #[test]
    fn a_failed_menu_rebuild_is_recorded_and_tried_again() {
        let dir = undone_system();
        let r = dir.path();
        let mut runner = Recorder {
            commands: vec![],
            succeed: false,
        };
        let done = finish(r, &mut runner, "x").unwrap();
        let Finished::Failed(record) = &done else {
            panic!("{done:?}");
        };
        assert!(record.problem.as_deref().unwrap().contains("boot menu"));
        // The kernel files are back; the note stays for the next start.
        assert!(r.join("boot/vmlinuz-6.12.58").exists());
        assert!(r.join(MARKER).exists());
        assert!(describe(&done).contains("bunny finish-undo"));
    }

    #[test]
    fn a_missing_kernel_copy_is_recorded_and_boot_is_left_alone() {
        let dir = undone_system();
        let r = dir.path();
        // The old startup image's copy is gone; the kernel's is there.
        std::fs::remove_file(r.join("boot/bunny/files/initramfs-6.12.58.img")).unwrap();
        let mut runner = recorder();
        let done = finish(r, &mut runner, "x").unwrap();
        let Finished::Failed(record) = &done else {
            panic!("{done:?}");
        };
        let problem = record.problem.as_deref().unwrap();
        assert!(problem.contains("initramfs-6.12.58.img"), "{problem}");
        assert!(problem.contains("/boot was left as it is"), "{problem}");
        // Not the old kernel without its startup image: /boot is as it was,
        // and the menu wasn't rebuilt for a half-restored /boot.
        assert_eq!(
            crate::kernels::current_files(r),
            ["initramfs-6.12.60.img", "vmlinuz-6.12.60"]
        );
        assert!(runner.commands.is_empty(), "{:?}", runner.commands);
        assert!(r.join(MARKER).exists());
    }

    #[test]
    fn a_rebuilt_startup_image_for_the_same_kernel_is_put_back() {
        let dir = undone_system();
        let r = dir.path();
        // The kernel stayed 6.12.58; only its startup image was rebuilt (to
        // the same size, so only the contents tell them apart).
        std::fs::remove_file(r.join("boot/vmlinuz-6.12.60")).unwrap();
        std::fs::remove_file(r.join("boot/initramfs-6.12.60.img")).unwrap();
        write(r, "boot/vmlinuz-6.12.58", "old kernel");
        write(r, "boot/initramfs-6.12.58.img", "new image");
        let mut runner = recorder();
        let done = finish(r, &mut runner, "x").unwrap();
        assert!(matches!(done, Finished::Restored(_)), "{done:?}");
        assert_eq!(
            std::fs::read_to_string(r.join("boot/initramfs-6.12.58.img")).unwrap(),
            "old image"
        );
        assert_eq!(runner.commands.len(), 1, "{:?}", runner.commands);
        assert!(!r.join(MARKER).exists());
    }

    #[test]
    fn the_next_start_rebuilds_a_menu_that_failed() {
        let dir = undone_system();
        let r = dir.path();
        let mut failing = Recorder {
            commands: vec![],
            succeed: false,
        };
        assert!(matches!(
            finish(r, &mut failing, "first").unwrap(),
            Finished::Failed(_)
        ));
        // Still failing: the note stays, however often it's tried.
        assert!(matches!(
            finish(r, &mut failing, "second").unwrap(),
            Finished::Failed(_)
        ));
        assert!(r.join(MARKER).exists());

        let mut runner = recorder();
        let done = finish(r, &mut runner, "third").unwrap();
        let Finished::Restored(record) = &done else {
            panic!("{done:?}");
        };
        assert_eq!(runner.commands.len(), 1, "{:?}", runner.commands);
        // The kernel files went back the first time, so what /boot had
        // before comes from that try.
        assert_eq!(record.kernels_before, ["6.12.60"]);
        assert_eq!(record.kernels_after, ["6.12.58"]);
        // `bunny status` stops warning.
        assert_eq!(read_record(r).unwrap().problem, None);
        assert!(!r.join(MARKER).exists());
    }

    #[test]
    fn a_try_cut_short_is_finished_at_the_next_start() {
        /// The computer is turned off while grub-mkconfig runs.
        struct TurnedOff;
        impl Runner for TurnedOff {
            fn run(&mut self, _: &[String]) -> Result<bool> {
                anyhow::bail!("turned off")
            }
        }
        let dir = undone_system();
        let r = dir.path();
        assert!(finish(r, &mut TurnedOff, "first").is_err());
        // The files are back, but the menu isn't rebuilt.
        assert!(r.join("boot/vmlinuz-6.12.58").exists());
        assert!(read_record(r).unwrap().problem.is_some());

        let mut runner = recorder();
        let done = finish(r, &mut runner, "second").unwrap();
        assert!(matches!(done, Finished::Restored(_)), "{done:?}");
        assert_eq!(runner.commands.len(), 1, "{:?}", runner.commands);
        assert_eq!(read_record(r).unwrap().problem, None);
    }

    /// The kernel files kept for the undone version, with their contents.
    fn kept(root: &Path) -> Vec<(String, String)> {
        crate::kernels::load(root, UNDONE)
            .unwrap_or_default()
            .into_iter()
            .map(|(name, stored)| {
                let copy = root.join("boot/bunny/files").join(stored);
                (name, std::fs::read_to_string(copy).unwrap())
            })
            .collect()
    }

    fn new_files() -> Vec<(String, String)> {
        vec![
            ("initramfs-6.12.60.img".into(), "new image".into()),
            ("vmlinuz-6.12.60".into(), "new kernel".into()),
        ]
    }

    #[test]
    fn the_undone_versions_kernel_is_kept_to_go_forward_again() {
        let dir = undone_system();
        let r = dir.path();
        let done = finish(r, &mut recorder(), "x").unwrap();
        assert!(matches!(done, Finished::Restored(_)), "{done:?}");
        assert_eq!(kept(r), new_files());

        // Going forward again puts the newer kernel back.
        crate::kernels::restore(r, UNDONE).unwrap();
        assert_eq!(
            crate::kernels::current_files(r),
            ["initramfs-6.12.60.img", "vmlinuz-6.12.60"]
        );
        assert_eq!(
            std::fs::read_to_string(r.join("boot/vmlinuz-6.12.60")).unwrap(),
            "new kernel"
        );
    }

    #[test]
    fn trying_again_doesnt_replace_the_kept_kernel_with_the_older_one() {
        let dir = undone_system();
        let r = dir.path();
        let mut failing = Recorder {
            commands: vec![],
            succeed: false,
        };
        assert!(matches!(
            finish(r, &mut failing, "first").unwrap(),
            Finished::Failed(_)
        ));
        assert!(matches!(
            finish(r, &mut recorder(), "second").unwrap(),
            Finished::Restored(_)
        ));
        assert_eq!(kept(r), new_files());
    }

    #[test]
    fn a_kernel_that_cant_be_kept_doesnt_stop_the_undo() {
        let dir = undone_system();
        let r = dir.path();
        // Writing the undone version's list fails: a folder is in its place.
        std::fs::create_dir_all(r.join("boot/bunny/generations").join(UNDONE)).unwrap();
        let mut failing = Recorder {
            commands: vec![],
            succeed: false,
        };
        assert!(matches!(
            finish(r, &mut failing, "first").unwrap(),
            Finished::Failed(_)
        ));
        // Still said after a second try that works.
        let done = finish(r, &mut recorder(), "second").unwrap();
        let Finished::Restored(record) = &done else {
            panic!("{done:?}");
        };
        assert!(record.not_kept.is_some());
        assert_eq!(read_record(r).as_ref(), Some(record));
        assert!(describe(&done).contains("weren't kept"));
        assert!(r.join("boot/vmlinuz-6.12.58").exists());
        // The copies it made before failing don't take up room on /boot.
        assert!(!r.join("boot/bunny/files/vmlinuz-6.12.60").exists());
        assert!(r.join("boot/bunny/files/vmlinuz-6.12.58").exists());
    }

    #[test]
    fn nothing_is_kept_for_a_version_that_was_cleaned() {
        let dir = undone_system();
        let r = dir.path();
        std::fs::remove_dir(r.join(".snapshots").join(UNDONE)).unwrap();
        let done = finish(r, &mut recorder(), "x").unwrap();
        let Finished::Restored(record) = &done else {
            panic!("{done:?}");
        };
        assert_eq!(record.not_kept, None);
        assert!(kept(r).is_empty());
    }
}
