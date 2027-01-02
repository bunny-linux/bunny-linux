//! `bunny switch`: make a system match its config.
//!
//! Every change is backed up first, and commands go through a [`Runner`] so
//! tests (and `--root` on a fake system) can see exactly what would run
//! without running it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::config::Config;
use crate::explain;
use crate::init;
use crate::notes::{self, Kind, Note, State};
use crate::plan::Plan;
use crate::portage;

mod admin;
mod boot_code;
mod boot_menu;
mod cycle;
mod held;
pub use cycle::compiled_in_cycle as cycle_names;
mod install;
mod keep_glibc;
pub(crate) mod limine_code;
mod package_use;
mod portage_first;
mod repositories;
mod runner;
mod secure_boot;
pub mod services;
#[cfg(test)]
mod tests;

pub use boot_menu::{limine_after_undo, refresh_earlier, save_kernels};
pub use package_use::{foreign_package_use_files, WORLD_BACKUP};
pub use runner::{PrintRunner, Runner, StepsRunner, SystemRunner};

use admin::apply_security;
use boot_menu::{install_boot_module, rebuild_menu, tidy_menu, write_menu};
use install::{drop_snapshot, emerge_failed, install_quietly, is_tip, remove_quietly};
use package_use::{adopt_package_use, back_up_package_files, write_keywords, write_licenses};
use repositories::set_up_repositories;

/// The user said no at a question, so the switch stopped and its file
/// changes were put back. Not an error to report, just "nothing changed".
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Nothing was changed.")
    }
}

impl std::error::Error for Cancelled {}

/// Something failed before anything on the system was changed (the
/// snapshot, the startup image, reading the system). `bunny add`/`remove`
/// put the config back when they see it.
#[derive(Debug)]
pub struct NothingChanged(pub String);

impl std::fmt::Display for NothingChanged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NothingChanged {}

/// emerge refused, but bunny's resolver found the settings that make it
/// work. Nothing was changed: the caller shows them, and (if the user
/// agrees) writes them into bunny.toml and runs the switch again.
#[derive(Debug)]
pub struct NeedsChanges(pub crate::helper::Resolution);

impl std::fmt::Display for NeedsChanges {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("emerge needs some settings changed first. Nothing was changed.")
    }
}

impl std::error::Error for NeedsChanges {}

/// emerge refused because bunny.lock holds back something it needs (a newer
/// slot of a package you have, usually). Nothing was changed; the switch
/// asks what to do ([`crate::lock_hold`]).
#[derive(Debug)]
pub struct HeldByLock {
    pub holds: Vec<crate::lock_hold::Hold>,
    /// The settings that are needed too, once all of `holds` are let in.
    pub settings: Option<crate::helper::Resolution>,
}

impl HeldByLock {
    fn new(holds: Vec<crate::lock_hold::Hold>) -> Self {
        Self {
            holds,
            settings: None,
        }
    }
}

impl std::fmt::Display for HeldByLock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.holds.iter().map(|h| h.package.as_str()).collect();
        write!(
            f,
            "bunny.lock holds back {}, which this switch needs. Nothing was changed.",
            names.join(", ")
        )
    }
}

impl std::error::Error for HeldByLock {}

/// Marks an error as coming from before anything was changed.
pub fn nothing_changed(e: anyhow::Error) -> anyhow::Error {
    if e.is::<NothingChanged>()
        || e.is::<Cancelled>()
        || e.is::<Refused>()
        || e.is::<NeedsChanges>()
        || e.is::<HeldByLock>()
    {
        return e;
    }
    anyhow::Error::new(NothingChanged(format!("{e:#}")))
}

/// Whether nothing on the system was changed when `e` happened.
pub fn changed_nothing(e: &anyhow::Error) -> bool {
    e.is::<NothingChanged>()
        || e.is::<Cancelled>()
        || e.is::<Refused>()
        || e.is::<NeedsChanges>()
        || e.is::<HeldByLock>()
}

/// emerge refused before installing anything (its dry run failed), and the
/// files were put back, so nothing changed. Holds the explanation to show.
#[derive(Debug)]
pub struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

#[derive(Clone)]
pub struct Options {
    /// Don't let emerge ask before installing. Removing packages still
    /// asks (see `remove_quietly`).
    pub yes: bool,
    /// Used to name the snapshot and the backup folder, e.g. `20261116-203000`.
    pub stamp: String,
    /// Run the world update even if the plan has no package changes
    /// (for `bunny update`).
    pub update_all: bool,
    /// Ask emerge for colors (its output is captured, so it can't tell it's
    /// talking to a terminal). Only when bunny's own output is a terminal.
    pub color: bool,
    /// Show emerge's full output live, and let emerge ask its own questions,
    /// instead of bunny's summary and progress line.
    pub verbose: bool,
    /// Asks the user a yes/no question; the bool is the answer Enter gives.
    pub confirm: fn(&str, bool) -> Result<bool>,
}

/// What happened, for the summary at the end.
#[derive(Debug, Default)]
pub struct Outcome {
    pub snapshot: Option<PathBuf>,
    pub backup_dir: PathBuf,
    pub notes: Vec<String>,
    /// `[boot] secure_boot`: GRUB's boot code is set up to start with your
    /// own keys and signed ([`boot_code`]).
    pub secure_boot: bool,
    /// emerge's notices (news, reminders), explained. Shown after the summary.
    pub tips: Vec<String>,
    /// Messages packages left after installing, by package.
    pub messages: Vec<(String, Vec<String>)>,
    /// Where emerge's full output was saved (quiet mode).
    pub log: Option<PathBuf>,
    /// Packages emerge finished installing in this run, by `category/name`.
    pub installed: Vec<String>,
    /// `bunny update` kept going past these: they failed (or needed one
    /// that did) and stay at the versions there were.
    pub held_back: Vec<crate::keep_going::HeldBack>,
}

pub(super) fn cmd(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

/// Applies `plan` (made from `config`) to the system at `root`.
///
/// The steps run in order, each only once the one before worked. The
/// snapshot comes before anything that changes the system, so there's always
/// a way back.
///
/// From the snapshot to the end, a note says a switch is under way
/// ([`crate::unfinished`]): it goes when the switch finishes, and stays (with
/// how it stopped) when it stops part-way, so `bunny status` can say so.
pub fn switch(
    config: &Config,
    root: &Path,
    plan: &Plan,
    runner: &mut dyn Runner,
    opts: &Options,
) -> Result<Outcome> {
    use crate::unfinished;
    let earlier = unfinished::read(root);
    let mut result = switch_steps(config, root, plan, runner, opts);
    let noted = match &result {
        Ok(_) => unfinished::finished(root),
        Err(e) if changed_nothing(e) => unfinished::put_back(root, earlier.as_ref()),
        Err(_) => unfinished::stopped(
            root,
            if crate::interrupt::happened() {
                unfinished::Why::CtrlC
            } else {
                unfinished::Why::Error
            },
        ),
    };
    if let (Err(e), Ok(outcome)) = (noted, &mut result) {
        // The switch worked; only its note couldn't go.
        outcome.notes.push(format!(
            "{e:#}. `bunny status` will say this switch didn't finish until it's removed."
        ));
    }
    result
}

fn switch_steps(
    config: &Config,
    root: &Path,
    plan: &Plan,
    runner: &mut dyn Runner,
    opts: &Options,
) -> Result<Outcome> {
    let mut outcome = Outcome {
        backup_dir: root.join("var/lib/bunny/backups").join(&opts.stamp),
        secure_boot: config.boot.secure_boot,
        ..Default::default()
    };

    // 0. The boot menu's undo step goes into the startup image *before* the
    //    snapshot, so this very generation can already be undone from the
    //    boot menu. It only adds a module and rebuilds the image (the old
    //    image is backed up); if that fails, nothing else has changed.
    if let Some(versions) = &plan.boot.install_module {
        install_boot_module(root, versions, runner, &outcome.backup_dir)
            .map_err(nothing_changed)?;
    }
    // 1. Snapshot first, so there's always a way back.
    take_snapshot(root, plan, runner, opts, &mut outcome).map_err(nothing_changed)?;
    //    From here on the system changes: the note saying a switch is under
    //    way. After the snapshot, so rolling back to it takes the note away.
    let note = crate::unfinished::Unfinished {
        what: if opts.update_all {
            crate::unfinished::What::Update
        } else {
            crate::unfinished::What::Switch
        },
        at: opts.stamp.clone(),
        summary: plan.summary(),
        generation: outcome
            .snapshot
            .as_ref()
            .and_then(|s| s.file_name())
            .map(|n| n.to_string_lossy().into_owned()),
        stopped: None,
    };
    if let Err(err) = crate::unfinished::start(root, &note) {
        let _ = drop_snapshot(runner, &mut outcome);
        return Err(nothing_changed(err));
    }
    std::fs::create_dir_all(&outcome.backup_dir)
        .with_context(|| format!("Couldn't create {}", outcome.backup_dir.display()))?;
    // 1b. Repositories, so packages from new ones can be checked and installed.
    //     If this stops the switch, nothing else changed yet: the snapshot
    //     goes too, so it isn't left as a generation that changed nothing.
    if let Err(err) = set_up_repositories(config, root, plan, runner, opts, &mut outcome) {
        let _ = drop_snapshot(runner, &mut outcome);
        return Err(err);
    }
    // 1c. How packages are compiled (`[build]`, in make.conf), so what this
    //     switch compiles uses it. A cancelled switch puts it back.
    if !plan.build_changes.is_empty() {
        if let Err(err) = crate::make_conf::apply(root, &config.wanted_build(), &outcome.backup_dir)
        {
            let _ = crate::make_conf::restore(root, &outcome.backup_dir);
            let _ = drop_snapshot(runner, &mut outcome);
            return Err(nothing_changed(err));
        }
        if !runner.dry() {
            println!(
                "  ✓ make.conf now compiles packages the way [build] says (from the next \
                 package compiled)."
            );
        }
    }
    // 2. Copies of package.use, package.accept_keywords, package.license and
    //    the world file, all taken before any of them is written, so a
    //    switch that stops part-way can put every one back.
    if let Err(err) = back_up_package_files(root, &outcome.backup_dir) {
        let _ = crate::make_conf::restore(root, &outcome.backup_dir);
        let _ = drop_snapshot(runner, &mut outcome);
        return Err(nothing_changed(err));
    }
    // 2b. The Gentoo profile (`[system] profile`), before the package files,
    //     so emerge plans with the new defaults. The old link is kept in the
    //     backup, so a cancelled switch puts it back.
    // 3. Then the package files themselves. If anything here fails (a full
    //    or read-only disk), everything this switch changed so far is put
    //    back, like a cancelled switch: make.conf, the profile, the package
    //    files, and the snapshot goes.
    let written = (|| {
        if let crate::profile::Wanted::Change(change) = &plan.profile {
            crate::profile::apply(root, change, &outcome.backup_dir)?;
        }
        write_package_files(config, root, &outcome)?;
        keep_glibc::keep(root)
    })();
    if let Err(err) = written {
        return Err(put_back_after(err, root, runner, &mut outcome));
    }
    // 3b. Secure Boot: your own keys before anything is installed, so the
    //     kernel this switch builds is signed with them.
    if plan.secure_boot_keys && !runner.dry() {
        if let Err(err) = secure_boot::make_keys(root, runner) {
            return Err(put_back_after(err, root, runner, &mut outcome));
        }
    }
    // 4. Install and update.
    install_and_update(root, plan, runner, opts, &mut outcome)?;
    // 4b. GRUB was installed: its boot code on the EFI partition too (the
    //     boot menu is rebuilt with the new GRUB in step 8).
    let grub_refreshed = boot_code::refresh(root, runner, &mut outcome)?;
    //     The same for Limine: its program there is a plain copy.
    limine_code::refresh(root, runner, &mut outcome)?;
    //     Secure Boot: kernels the firmware wouldn't start (unsigned, or
    //     signed by whoever built a ready-made package) get your signature,
    //     before the boot menu's undo copies are made from them.
    if outcome.secure_boot {
        secure_boot::sign_kernels(root, runner, &mut outcome.notes)?;
        secure_boot::save_public_cert(root, runner)?;
        //  …and the undo entries' kernel copies, so undo starts too.
        secure_boot::sign_copies(root, runner, &mut outcome.notes)?;
    }
    // 4c. bunny is a package now: the installer's copy in /usr/local/bin
    //     would keep running instead of it (it comes first on the PATH).
    //     (On a VM test's install, remove() keeps the copy and puts the
    //     tested bunny at /usr/bin too: crate::bunny_copy::TEST_BUILD.)
    if (plan.bunny_copy || crate::bunny_copy::test_build(root)) && !runner.dry() {
        match crate::bunny_copy::remove(root, &outcome.backup_dir) {
            Ok(Some(note)) => outcome.notes.push(note),
            Ok(None) => {}
            Err(e) => outcome.notes.push(format!(
                "{e:#}. The installer's copy of bunny (/{}) still runs instead of the package's.",
                crate::bunny_copy::COPY
            )),
        }
    }
    // 4d. [flatpak]: remotes, apps to install, and apps bunny installed
    //     that left the list. After the install (Flatpak itself is a
    //     package) and before the cleanup in step 6, which takes Flatpak
    //     away when no app is left. Failures are notes, never a stop.
    if !plan.flatpak.is_empty() {
        println!("\nFlatpak apps…");
        let notes = crate::flatpak::apply(&plan.flatpak, root, runner)?;
        outcome.notes.extend(notes);
    }
    // 5. Admin rights. After the install (so the tool and its checker exist)
    //    and before depclean (so the old tool is only removed once the new
    //    one works).
    apply_security(plan, runner, &outcome)?;
    // 6. Remove what nothing needs any more. Always asks. Services whose
    //    package goes with it stop starting at boot (checked before and
    //    after, so a cleanup you said no to changes nothing).
    let mut services = services::ServiceCommands::for_system(opts.verbose, root);
    let owned_before = service_owners(config, root);
    remove_unused(plan, runner, opts, &mut outcome)?;
    stop_removed_services(
        config,
        root,
        &owned_before,
        runner,
        &mut services,
        &mut outcome,
    )?;
    // 7. Services. OpenRC's own lines go to the services log; bunny says
    //    what happened.
    enable_services(config, root, plan, runner, &mut services, &mut outcome)?;
    stop_network_services(config, root, plan, runner, &mut services, &mut outcome)?;
    if plan.enable_services.iter().any(|s| s == "elogind") {
        // Seats (the screen and keyboard a desktop takes over) are set up
        // when the computer starts: a desktop started before that says
        // "Could not take device". Logging out isn't enough.
        outcome.notes.push(
            "Desktop logins are set up (elogind). Restart the computer once before \
             starting a desktop: until then it can't take over the screen and keyboard."
                .into(),
        );
    } else if plan
        .use_changes
        .iter()
        .any(|c| c.atom == "sys-auth/pambase")
    {
        outcome.notes.push(
            "Logins changed (sys-auth/pambase). Log out and back in so yours \
             picks it up: a desktop won't start in a login from before."
                .into(),
        );
    }
    // 7a. [files]: copied into place, the old ones backed up.
    if !plan.files.is_empty() && !runner.dry() {
        crate::files::apply(&plan.files, root, &outcome.backup_dir)?;
        println!(
            "  ✓ Copied {} into place.",
            crate::words::count(plan.files.len(), "file", "files")
        );
    }
    // 7a'. [desktop] dark: the system-wide defaults (after the packages,
    //      so dconf is there for `dconf update`).
    let dark_notes = crate::dark::apply(&plan.dark, root, runner)?;
    outcome.notes.extend(dark_notes);
    // 7a-check. [boot] check: the service that checks each start (files
    //           only; it runs from the next start).
    if let Some(said) = crate::boot_check::apply(plan.boot_check, root, runner.dry())? {
        println!("  {said}");
    }
    // 7a-earlier. [backup] earlier_versions: the service that keeps
    //             earlier versions of your files (started now).
    if let Some(said) =
        crate::earlier::apply(plan.earlier_versions.as_ref(), root, runner, &mut services)?
    {
        println!("  {said}");
    }
    // 7a-backup. [backup] every: the service that backs up by itself. It
    //            waits until this switch has kept its copy of the config.
    if let Some(said) =
        crate::backup::by_itself::apply(plan.backup_service, root, runner, &mut services)?
    {
        println!("  {said}");
    }
    // 7a''. [network] dns_cache: NetworkManager's setting.
    if !runner.dry() {
        crate::network::apply(plan.dns_cache, root)?;
        if plan.dns_cache == Some(true) {
            outcome.notes.push(
                "The DNS cache counts once NetworkManager restarts: `doas rc-service \
                 NetworkManager restart`, or restart the computer."
                    .into(),
            );
        }
    }
    // 7b. The console font that draws ✓ ✗ ⚠ (bunny install sets it up;
    //     existing systems get it here). Problems are notes, never a stop.
    let font_notes = crate::console_font::apply(
        root,
        &plan.console_font,
        &outcome.backup_dir,
        runner,
        &mut services,
    )?;
    outcome.notes.extend(font_notes);
    // dracut's settings for the console changed: rebuild the startup images
    // now, so the disk password prompt has the keyboard layout and font
    // without waiting for the next kernel update.
    if plan
        .console_font
        .contains(&crate::console_font::Step::Dracut)
    {
        let versions = crate::boot::kernels(root);
        if !versions.is_empty() {
            println!("\nRebuilding the startup image with the console's keyboard layout and font…");
            if let Err(why) =
                boot_menu::rebuild_images(root, &versions, runner, &outcome.backup_dir)?
            {
                outcome.notes.push(format!(
                    "{why}\nThe old startup image is still there and starts the computer as \
                     before; it gets the console settings at the next kernel update."
                ));
            }
        }
    }
    // Each start waits until udev is ready, so it hears about every device.
    if plan.udev_ready && !runner.dry() {
        crate::udev_ready::apply(root, &outcome.backup_dir)?;
    }
    // 7b'. The processor's microcode: a startup image built before the
    //      microcode was installed (or updated) doesn't have it, and the
    //      processor keeps the firmware's older one. Checked again now that
    //      the packages are in (Gentoo may have rebuilt the image itself).
    let stale = if runner.dry() {
        plan.microcode_images.clone()
    } else {
        crate::microcode::stale_images(root)
    };
    if !stale.is_empty() {
        println!("\nRebuilding the startup image with the processor's newest microcode…");
        if let Err(why) = boot_menu::rebuild_images(root, &stale, runner, &outcome.backup_dir)? {
            outcome.notes.push(format!(
                "{why}\nThe old startup image is still there and starts the computer as \
                 before, with the older microcode from the computer's firmware."
            ));
        } else if !runner.dry() {
            outcome.notes.push(
                "The processor's newest microcode loads from the next start. To check after \
                 restarting: `doas dmesg | grep microcode` says \"Updated early from\"."
                    .into(),
            );
        }
    }
    // Packages' messages that say to enable a service this switch just
    // enabled ("elogind is currently not started from any runlevel") are
    // left out; emerge's log still has them.
    outcome.messages = crate::emerge::without_done(&outcome.messages, services.enabled());
    if let (Some(log), true) = (services.save(root, &opts.stamp), services.failed()) {
        outcome.notes.push(format!(
            "What OpenRC printed is in {}.",
            Path::new("/")
                .join(log.strip_prefix(root).unwrap_or(&log))
                .display()
        ));
    }
    // 7c. Config files with new versions waiting: bunny's and untouched ones
    //     are settled now; yours are asked about after the summary.
    if !runner.dry() {
        let waiting = crate::config_updates::find(root);
        let notes = crate::config_updates::settle(&waiting, root, &outcome.backup_dir)?;
        outcome.notes.extend(notes);
        // bunny goes through them, so emerge's "run dispatch-conf" tip is
        // replaced by that.
        outcome
            .tips
            .retain(|tip| !tip.contains("waiting to be merged"));
    }
    // 8. The boot menu's undo entry, pointing at this switch's snapshot.
    update_boot_menu(
        config,
        root,
        plan,
        opts,
        runner,
        grub_refreshed,
        &mut outcome,
    )?;

    // 9. A newer kernel or NVIDIA driver only counts after a restart: say
    //    so last, once everything else is done.
    if !runner.dry() && root == Path::new("/") {
        outcome
            .notes
            .extend(crate::restart::words(&crate::restart::on_this_computer()));
    }

    notes::write_state(
        root,
        &State {
            last: Kind::Switch,
            at: opts.stamp.clone(),
            to: None,
            update: opts.update_all,
        },
    )?;
    Ok(outcome)
}

/// Step 1: a read-only snapshot of `/` in `/.snapshots/bunny-<stamp>`, with
/// its note (and, when `/boot` is its own partition, a copy of the kernel).
/// Without `/.snapshots` the switch goes ahead, with a note that it can't be
/// undone.
fn take_snapshot(
    root: &Path,
    plan: &Plan,
    runner: &mut dyn Runner,
    opts: &Options,
    outcome: &mut Outcome,
) -> Result<()> {
    let snapshots = root.join(".snapshots");
    if snapshots.is_dir() {
        let target = snapshots.join(format!("bunny-{}", opts.stamp));
        // btrfs's own "Create readonly snapshot…" line isn't shown; bunny
        // reports the snapshot itself at the end (and btrfs's words on failure).
        let (ok, said) = runner.run_quiet(
            &cmd(&[
                "btrfs",
                "subvolume",
                "snapshot",
                "-r",
                &root.to_string_lossy(),
                &target.to_string_lossy(),
            ]),
            &mut |_| {},
        )?;
        if !ok {
            bail!(
                "Couldn't take a snapshot before changing anything, so nothing was changed.\n  \
                 bunny needs / on btrfs with a /.snapshots folder to be able to undo changes.\n  \
                 btrfs said: {}",
                said.trim()
            );
        }
        outcome.snapshot = Some(target);
        // /boot on its own filesystem (an encrypted system) isn't in the
        // snapshot: keep this generation's kernel next to it on /boot.
        if !runner.dry() && crate::kernels::separate_boot(&crate::kernels::mountinfo(root)) {
            if let Some(note) = save_kernels(root, &format!("bunny-{}", opts.stamp)) {
                outcome.notes.push(note);
            }
        }
        notes::write_note(
            root,
            &format!("bunny-{}", opts.stamp),
            &Note {
                kind: Kind::Switch,
                summary: plan.summary(),
                to: None,
                update: opts.update_all,
            },
        )?;
    } else {
        outcome.notes.push(
            "No /.snapshots folder, so no snapshot was taken. Undo would need the backups.".into(),
        );
    }
    Ok(())
}

/// Step 3. USE flags: bunny takes over package.use (the full copy taken in
/// step 2 lets a cancelled switch put everything back exactly). Then
/// keywords, licences and the world set, written from `packages`.
fn write_package_files(config: &Config, root: &Path, outcome: &Outcome) -> Result<()> {
    adopt_package_use(config, root, &outcome.backup_dir)?;
    write_keywords(config, root)?;
    write_licenses(config, root)?;

    let world = portage::world_path(root);
    if let Some(parent) = world.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::atomic::write(&world, portage::render_world(config, root))
        .context("Couldn't write the world file")?;
    Ok(())
}

/// A step that writes files failed after others had already changed
/// something: put it all back like a cancelled switch, and say "nothing
/// changed" (so `bunny add` puts its edit to bunny.toml back too). If even
/// putting back fails, say so and where the copies are.
fn put_back_after(
    err: anyhow::Error,
    root: &Path,
    runner: &mut dyn Runner,
    outcome: &mut Outcome,
) -> anyhow::Error {
    let backup = Path::new("/").join(
        outcome
            .backup_dir
            .strip_prefix(root)
            .unwrap_or(&outcome.backup_dir),
    );
    let had_snapshot = outcome.snapshot.is_some();
    match install::discard(root, runner, outcome) {
        Ok(()) => nothing_changed(err),
        Err(why) => {
            let way_back = if had_snapshot {
                "Free some space, then run `bunny rollback` to go back to how things \
                 were before this switch."
            } else {
                "Free some space, then copy them back by hand, or run the same command again."
            };
            anyhow::anyhow!(
                "{err:#}\n  bunny then tried to put back what this switch had already \
                 changed, and couldn't: {why:#}\n  The copies from before the switch are in \
                 {}. {way_back}",
                backup.display()
            )
        }
    }
}

/// Whether the switch has to run emerge: something to install, other
/// features or versions, or a new profile (its defaults change features,
/// so packages are downloaded again or rebuilt to match). Finishing a
/// stopped switch always asks emerge: the files it wrote first (the world
/// file, the USE flags) already match the config, even when packages were
/// still waiting to be installed.
fn needs_emerge(plan: &Plan, opts: &Options) -> bool {
    opts.update_all
        || plan.unfinished.is_some()
        || !plan.add_packages.is_empty()
        || !plan.use_changes.is_empty()
        || !plan.hardware_changes.is_empty()
        || plan.build_changes.iter().any(|c| c.setting.rebuilds())
        || !plan.keyword_changes.is_empty()
        || !plan.license_changes.is_empty()
        || matches!(plan.profile, crate::profile::Wanted::Change(_))
}

/// Step 4: emerge installs and updates, quietly (bunny's summary and
/// progress line) or, with `--verbose` or a test root, with its own output.
fn install_and_update(
    root: &Path,
    plan: &Plan,
    runner: &mut dyn Runner,
    opts: &Options,
    outcome: &mut Outcome,
) -> Result<()> {
    let needs_emerge = needs_emerge(plan, opts);
    // `bunny update`, after the sync: a newer Portage goes first, on its
    // own, as Gentoo asks (the rest is then planned by the new version).
    if opts.update_all {
        if let Some(new) = portage_first::available(runner)? {
            portage_first::update(root, &new, runner, opts, outcome)?;
        }
    }
    if needs_emerge && !opts.verbose && !runner.dry() {
        install_quietly(root, plan, runner, opts, outcome)?;
    } else if needs_emerge {
        let mut emerge = cmd(&["emerge", "--update", "--deep", "--newuse", "--verbose"]);
        if opts.update_all {
            emerge.push("--keep-going=y".into());
        }
        if !opts.yes {
            emerge.push("--ask".into());
        }
        if opts.color {
            emerge.push("--color=y".into());
        }
        emerge.push("@world".into());
        let (ok, output) = runner.run_captured(&emerge)?;
        let output = explain::strip_ansi(&output);
        outcome.installed = crate::emerge::completed(&output);
        if !ok && opts.update_all && install::kept_going(&output, outcome) {
            return Ok(());
        }
        let explained = if ok {
            explain::explain(&output)
        } else {
            explain::explain_with_logs(root, &output)
        };
        if !ok {
            let text = emerge_failed(&explained, outcome);
            bail!("{}", refresh_after_failure(root, runner, outcome, text)?);
        }
        outcome
            .tips
            .extend(explained.iter().filter(|e| is_tip(e)).map(|e| e.render()));
    }
    Ok(())
}

/// emerge stopped, but may have installed GRUB (or Limine) before it did:
/// then its boot code is refreshed (and GRUB's menu rebuilt) anyway, since
/// running the same command again wouldn't install it again. Returns `text` (the
/// explanation of why emerge stopped) with what happened added.
pub(super) fn refresh_after_failure(
    root: &Path,
    runner: &mut dyn Runner,
    outcome: &mut Outcome,
    text: String,
) -> Result<String> {
    // A kernel installed before emerge stopped still needs your signature.
    let mut text = text;
    if outcome.secure_boot {
        let mut notes = Vec::new();
        secure_boot::sign_kernels(root, runner, &mut notes)?;
        for note in notes {
            text.push_str("\n\n");
            text.push_str(&note);
        }
    }
    let before = outcome.notes.len();
    if boot_code::grub_installed(outcome) && boot_code::refresh(root, runner, outcome)? {
        outcome.notes.extend(rebuild_menu(root, runner)?);
    }
    limine_code::refresh(root, runner, outcome)?;
    for note in outcome.notes.drain(before..) {
        text.push_str("\n\n");
        text.push_str(&note);
    }
    Ok(text)
}

/// Step 6: remove packages nothing needs anymore: ones taken out of the
/// config, and dependencies left over after USE changes or updates (sudo
/// built without `sendmail` no longer needs a mail server). Asks, unless
/// the user said yes to a plan that showed exactly these.
fn remove_unused(
    plan: &Plan,
    runner: &mut dyn Runner,
    opts: &Options,
    outcome: &mut Outcome,
) -> Result<()> {
    // A switch that stopped part-way may have stopped in this very step:
    // finishing it runs the cleanup again, even when its backup couldn't
    // say what was left (then emerge's cleanup asks first).
    let cleanup = !plan.remove_packages.is_empty()
        || plan.unfinished.is_some()
        || !plan.use_changes.is_empty()
        || !plan.hardware_changes.is_empty()
        || plan.build_changes.iter().any(|c| c.setting.rebuilds())
        || opts.update_all;
    if cleanup {
        let removed = if opts.verbose || runner.dry() {
            runner.run(&cmd(&["emerge", "--depclean", "--ask"]))?
        } else {
            remove_quietly(runner, opts, outcome, &plan.remove_packages)?
        };
        if !removed {
            outcome.notes.push(format!(
                "Unused packages weren't removed. Run `{} emerge --depclean --ask` when you're ready.",
                crate::security::admin()
            ));
        }
    }
    Ok(())
}

/// Services that start at boot but aren't in the config, with the package
/// their start script comes from (hand-written ones aren't listed).
fn service_owners(config: &Config, root: &Path) -> BTreeMap<String, String> {
    let init = init::for_config(config.system.init, root);
    let wanted: BTreeSet<String> = config.wanted_services().into_iter().collect();
    let Ok(enabled) = init.user_services() else {
        return BTreeMap::new();
    };
    let names: Vec<String> = enabled.difference(&wanted).cloned().collect();
    let files: Vec<String> = names.iter().map(|s| init.service_file(s)).collect();
    let owners = crate::portage::file_owners(root, &files);
    names
        .into_iter()
        .filter_map(|s| {
            let owner = owners.get(&init.service_file(&s))?.clone();
            Some((s, owner))
        })
        .collect()
}

/// Step 6, after the removal: a service whose package was removed (its
/// owner then is gone) stops starting at boot. The removed package took
/// its start script, so OpenRC would only complain about it at every boot.
fn stop_removed_services(
    config: &Config,
    root: &Path,
    owned_before: &BTreeMap<String, String>,
    runner: &mut dyn Runner,
    services: &mut services::ServiceCommands,
    outcome: &mut Outcome,
) -> Result<()> {
    if owned_before.is_empty() {
        return Ok(());
    }
    let still_owned = service_owners(config, root);
    let init = init::for_config(config.system.init, root);
    for (service, package) in owned_before {
        if still_owned.contains_key(service) {
            continue;
        }
        let mut ok = true;
        for command in init.stop_at_boot(service) {
            ok &= services.run(runner, &command)?;
        }
        if !ok {
            outcome.notes.push(format!(
                "{package} was removed, but \"{service}\" is still set to start at boot. \
                 Remove it with: {} rc-update del {service}",
                crate::security::admin()
            ));
        } else if !services.verbose && !runner.dry() {
            println!("  ✓ {service} no longer starts at boot ({package} was removed).");
        }
    }
    Ok(())
}

/// Step 7: enable and start services. Checked again here: packages
/// installed above may have added them.
fn enable_services(
    config: &Config,
    root: &Path,
    plan: &Plan,
    runner: &mut dyn Runner,
    services: &mut services::ServiceCommands,
    outcome: &mut Outcome,
) -> Result<()> {
    let init = init::for_config(config.system.init, root);
    // Rules first, so turning ufw on doesn't cut off SSH (this session,
    // maybe) or KDE Connect. ufw takes rules while it's off.
    for rule in &plan.firewall_rules {
        let mut command = cmd(&["ufw"]);
        command.extend(rule.args.iter().map(|a| a.to_string()));
        // ufw can save the rule and still fail to apply it before its
        // service has started: what counts is whether it's saved.
        let ran = services.run(runner, &command)?;
        if !ran && (runner.dry() || !crate::firewall::saved(root, rule)) {
            outcome.notes.push(format!(
                "Couldn't add the firewall rule for {}; what ufw said is in the \
                 services log below. Add it with: {} ufw {}",
                rule.what,
                crate::security::admin(),
                rule.args.join(" ")
            ));
        } else if !services.verbose && !runner.dry() {
            println!("  ✓ The firewall allows {}.", rule.what);
        }
    }
    for service in &plan.enable_services {
        if !init.service_exists(service) {
            outcome.notes.push(format!(
                "\"{service}\" isn't installed, so it wasn't enabled. \
                 Check which package provides it."
            ));
            continue;
        }
        let runlevel = init::openrc_runlevel(service);
        if !services.run(runner, &cmd(&["rc-update", "add", service, runlevel]))? {
            outcome
                .notes
                .push(format!("Couldn't enable \"{service}\" at boot."));
            continue;
        }
        // Taking over the network now would cut the connection in use (an
        // SSH session running this switch): it starts at the next restart.
        if service == crate::plan::NETWORK_MANAGER && !plan.network_takes_over_from.is_empty() {
            outcome.notes.push(format!(
                "NetworkManager starts at the next restart, taking over from {}. \
                 Restart when you're ready, then connect to Wi-Fi once with:\n\
                 bunny wifi",
                plan.network_takes_over_from.join(", ")
            ));
            continue;
        }
        if !services.running {
            if !services.verbose && !runner.dry() {
                println!("  ✓ {service} starts at every boot.");
            }
            continue;
        }
        // Start it now too, so it doesn't wait for the next reboot.
        if !services.run(runner, &cmd(&["rc-service", service, "start"]))? {
            outcome.notes.push(format!(
                "\"{service}\" will start at boot, but didn't start now. \
                 Check it with: {} rc-service {service} status",
                crate::security::admin()
            ));
        } else if !services.verbose && !runner.dry() {
            println!("  ✓ Started {service}; it starts at every boot too.");
        }
    }
    Ok(())
}

/// Step 7b: with NetworkManager in the config, the other network services
/// that aren't (dhcpcd, iwd, …: [`Plan::network_stops`]) stop starting at
/// boot, or both would manage the network after the next restart. Only
/// once NetworkManager itself starts at boot: without either, the computer
/// would come back with no network. Nothing is stopped now, so the
/// connection running this switch (SSH, Wi-Fi) keeps working.
fn stop_network_services(
    config: &Config,
    root: &Path,
    plan: &Plan,
    runner: &mut dyn Runner,
    services: &mut services::ServiceCommands,
    outcome: &mut Outcome,
) -> Result<()> {
    if plan.network_stops.is_empty() {
        return Ok(());
    }
    let init = init::for_config(config.system.init, root);
    let manager = crate::plan::NETWORK_MANAGER;
    let manager_at_boot = services.enabled().iter().any(|s| s == manager)
        || init
            .enabled_services()
            .is_ok_and(|enabled| enabled.contains(manager));
    if !manager_at_boot {
        outcome.notes.push(format!(
            "{} still {} at boot: NetworkManager isn't set to start at boot, and \
             without either this computer would have no network after a restart. \
             Once NetworkManager is installed, run the switch again.",
            plan.network_stops.join(", "),
            if plan.network_stops.len() == 1 {
                "starts"
            } else {
                "start"
            }
        ));
        return Ok(());
    }
    for service in &plan.network_stops {
        // Already out of every runlevel (its package was removed above).
        let commands = init.stop_at_boot(service);
        if commands.is_empty() {
            continue;
        }
        let mut ok = true;
        for command in commands {
            ok &= services.run(runner, &command)?;
        }
        if !ok {
            outcome.notes.push(format!(
                "Couldn't stop \"{service}\" starting at boot, so it and NetworkManager \
                 will both manage the network after a restart. Take it out with: {} \
                 rc-update del {service}",
                crate::security::admin()
            ));
        } else if !services.verbose && !runner.dry() {
            println!(
                "  ✓ {service} no longer starts at boot (NetworkManager takes over at the next restart)."
            );
        }
    }
    Ok(())
}

/// Step 8: tidy the boot menu and point its undo entry at this switch's
/// snapshot, or remove the entry if `undo_entry` was turned off. When
/// `grub_refreshed` (GRUB's boot code was just refreshed), the menu is
/// rebuilt with the new GRUB whatever else changed.
fn update_boot_menu(
    config: &Config,
    root: &Path,
    plan: &Plan,
    opts: &Options,
    runner: &mut dyn Runner,
    grub_refreshed: bool,
    outcome: &mut Outcome,
) -> Result<()> {
    // Limine: bunny writes the whole menu (with the kernel options) itself.
    if config.boot.loader == crate::boot::Loader::Limine {
        if crate::boot::limine::in_use(root) && !runner.dry() {
            // The undo entry and Earlier versions: written after a switch
            // that took a snapshot, taken out when undo_entry is off.
            let back = if !config.boot.undo_entry {
                Some(String::new())
            } else if plan.boot.problems.is_empty() && outcome.snapshot.is_some() {
                let (back, notes) = boot_menu::limine_going_back(root, true);
                outcome.notes.extend(notes);
                Some(back)
            } else {
                None
            };
            let had_undo = back
                .as_deref()
                .is_some_and(|b| b.contains("Undo the last change"));
            outcome.notes.extend(crate::boot::limine::refresh(
                root,
                &config.boot,
                back.as_deref(),
            ));
            if had_undo {
                outcome.notes.push(
                    "If this change stops the system from starting, pick \"Undo the last \
                     change\" in the boot menu (it shows for 3 seconds as the computer starts)."
                        .to_string(),
                );
            }
            if !plan.boot.kernel_options.is_empty() {
                outcome
                    .notes
                    .push("The kernel options take effect at the next start.".to_string());
            }
        }
        return Ok(());
    }
    // Kernel options first, so the grub-mkconfig below picks them up.
    let options_changed = !plan.boot.kernel_options.is_empty();
    let rebuild = options_changed || grub_refreshed;
    if options_changed {
        crate::boot::options::apply(root, &config.boot.kernel_options, &outcome.backup_dir)
            .context("Couldn't write the kernel options")?;
        outcome
            .notes
            .push("The kernel options take effect at the next start.".to_string());
    }
    if config.boot.undo_entry {
        // Gentoo's leftovers in the menu first, so the one grub-mkconfig
        // below picks them up.
        let tidied = tidy_menu(root, plan, outcome)? || rebuild;
        if plan.boot.problems.is_empty() {
            let notes = write_menu(root, opts, outcome, runner, tidied)?;
            outcome.notes.extend(notes);
        } else if tidied {
            outcome.notes.extend(rebuild_menu(root, runner)?);
        }
    } else if rebuild && root.join("boot/grub/grub.cfg").is_file() {
        outcome.notes.extend(rebuild_menu(root, runner)?);
    }
    if !config.boot.undo_entry && plan.boot.remove_entry {
        for file in [crate::boot::BUNNY_CFG, crate::boot::CUSTOM_CFG] {
            let path = root.join(file);
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let text = crate::boot::merge_custom_cfg(&text, "");
            let text = crate::boot::merge_earlier(&text, "");
            crate::atomic::write(&path, text)
                .context("Couldn't remove bunny's entries from the boot menu")?;
        }
    }
    Ok(())
}
