//! Generations and rollback.
//!
//! Each `bunny switch` leaves a read-only snapshot in `/.snapshots/bunny-<time>`.
//! Rolling back replaces the root subvolume `@` with a writable copy of one of
//! them. The current system is snapshotted first, so a rollback can itself be
//! undone. The swap happens on the btrfs top level and takes effect on reboot.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::apply::Runner;
use crate::notes::{self, Kind, Note, State};

/// The root subvolume name from the Bunny Linux disk layout.
const ROOT_SUBVOL: &str = "@";
/// The subvolume mounted at `/.snapshots`.
const SNAPSHOTS_SUBVOL: &str = "@snapshots";

#[derive(Debug, PartialEq)]
pub struct Generation {
    pub name: String,
}

impl Generation {
    /// When it was saved, in this computer's time zone, the way a person
    /// says it: `Nov 18, 7:03 PM` (with the year when it isn't this one).
    /// The same wording as the boot menu. Falls back to the name.
    pub fn when(&self) -> String {
        local_time(&self.name).unwrap_or_else(|| self.name.clone())
    }

    pub fn is_pre_rollback(&self) -> bool {
        self.name.ends_with("-before-rollback")
    }
}

/// Seconds since 1970 from `bunny-YYYYMMDD-HHMMSS…` (or the bare stamp),
/// which is UTC.
fn stamp_epoch(name: &str) -> Option<i64> {
    let stamp = name.trim_start_matches("bunny-");
    let (d, rest) = stamp.split_once('-')?;
    let t = rest.get(..6)?;
    if d.len() != 8
        || !d.chars().all(|c| c.is_ascii_digit())
        || !t.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    crate::status::parse_stamp(&format!("{d}-{t}"))
}

/// `bunny-YYYYMMDD-HHMMSS…` (UTC) in local time, like `Nov 18, 7:03 PM`.
pub fn local_time(name: &str) -> Option<String> {
    let epoch = stamp_epoch(name)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(epoch, |d| d.as_secs() as i64);
    epoch_local_time(epoch, now)
}

/// `epoch` (seconds since 1970) in local time, the same way as
/// [`local_time`]: `Nov 18, 7:03 PM`, with the year when it isn't `now`'s.
pub fn epoch_local_time(epoch: i64, now: i64) -> Option<String> {
    let local = local_tm(epoch)?;
    let this_year = local_tm(now).map_or(local.tm_year, |t| t.tm_year);
    format_tm(&local, this_year)
}

/// Like [`epoch_local_time`], but only the clock (`7:03 PM`) when `epoch`
/// is on the same local day as `now`.
pub fn epoch_local_time_today(epoch: i64, now: i64) -> Option<String> {
    let local = local_tm(epoch)?;
    match local_tm(now) {
        Some(n) if n.tm_year == local.tm_year && n.tm_yday == local.tm_yday => Some(clock(&local)),
        _ => epoch_local_time(epoch, now),
    }
}

/// `7:03 PM`.
fn clock(t: &libc::tm) -> String {
    let hour = match t.tm_hour % 12 {
        0 => 12,
        h => h,
    };
    format!(
        "{hour}:{:02} {}",
        t.tm_min,
        if t.tm_hour < 12 { "AM" } else { "PM" }
    )
}

/// `epoch` broken down in this computer's time zone.
fn local_tm(epoch: i64) -> Option<libc::tm> {
    let epoch = libc::time_t::try_from(epoch).ok()?;
    // SAFETY: tm is plain data; localtime_r only reads and writes the
    // structs passed in.
    unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&epoch, &mut local).is_null() {
            return None;
        }
        Some(local)
    }
}

/// `Nov 18, 7:03 PM`, or `Nov 18 2025, 7:03 PM` when `t` isn't in
/// `this_year` (both as `tm_year`, years since 1900).
fn format_tm(t: &libc::tm, this_year: i32) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let year = if t.tm_year == this_year {
        String::new()
    } else {
        format!(" {}", t.tm_year + 1900)
    };
    Some(format!(
        "{} {}{year}, {}",
        MONTHS.get(usize::try_from(t.tm_mon).ok()?)?,
        t.tm_mday,
        clock(t)
    ))
}

/// Snapshots bunny made, oldest first.
pub fn list(root: &Path) -> Result<Vec<Generation>> {
    let dir = root.join(".snapshots");
    let mut generations: Vec<Generation> = match std::fs::read_dir(&dir) {
        Ok(entries) => entries
            .flatten()
            // Snapshots are folders; notes next to them are files.
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("bunny-"))
            .map(|name| Generation { name })
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e).context("Couldn't read /.snapshots"),
    };
    generations.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(generations)
}

/// Turns a number from `bunny generations` (1 = oldest) into a name.
/// Anything that isn't a valid number is returned as `None`.
pub fn resolve(generations: &[Generation], input: &str) -> Option<String> {
    let n: usize = input.parse().ok()?;
    generations.get(n.checked_sub(1)?).map(|g| g.name.clone())
}

/// Finds the device and subvolume `/` is mounted from, using /proc/self/mountinfo.
pub fn root_mount(mountinfo: &str) -> Result<(String, String)> {
    for line in mountinfo.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        // 4: root within the filesystem, 5: mount point. After "-": fstype, source.
        if fields.get(4) != Some(&"/") {
            continue;
        }
        let Some(dash) = fields.iter().position(|f| *f == "-") else {
            continue;
        };
        let fstype = fields.get(dash + 1).copied().unwrap_or("");
        let source = fields.get(dash + 2).copied().unwrap_or("");
        if fstype != "btrfs" {
            bail!(
                "Rollback needs / on btrfs, but it's on {fstype}.\n  \
                 bunny's generations only work with the btrfs disk layout."
            );
        }
        let subvol = fields[3].trim_start_matches('/').to_string();
        return Ok((source.to_string(), subvol));
    }
    bail!("Couldn't work out which disk / is mounted from.")
}

#[derive(Debug)]
pub struct Outcome {
    /// Snapshot of the system as it was before rolling back.
    pub before: String,
    /// Where the replaced root subvolume was moved.
    pub replaced: String,
    /// Nested subvolumes (like /srv) carried over to the restored system.
    pub carried: Vec<String>,
    /// Nested subvolumes that couldn't be carried over (left in `replaced`).
    pub left_behind: Vec<String>,
    /// The config put back as it was at that generation, if any.
    pub config_restored: Option<crate::applied::Restored>,
    /// The restored system's old "undo the last change" entry was removed.
    pub undo_entry_dropped: bool,
    /// `/boot` is its own filesystem and its kernel files were put back as
    /// they were for that generation.
    pub kernel_restored: Option<crate::kernels::Restore>,
    /// Something to tell about the kernel (couldn't restore it, or the
    /// restored system lacks modules for what /boot will start).
    pub kernel_note: Option<String>,
    /// The temporary mount of the btrfs top level couldn't be unmounted
    /// afterwards: what to say about it (see [`unmount_note`]). The caller
    /// prints it after the summary, so it isn't lost in the middle. (When
    /// the rollback fails, `rollback` prints it itself.)
    pub unmount_note: Option<String>,
}

/// What to say when the temporary mount of the btrfs top level (`top`)
/// couldn't be unmounted afterwards: harmless, but said, not hidden.
pub fn unmount_note(top: &str) -> String {
    format!(
        "  Note: bunny couldn't close a temporary folder it used ({top}). \
         Nothing is wrong with your system. It goes away when you restart, or now with:\n    \
         {} umount {top}",
        crate::security::admin()
    )
}

/// Parses `btrfs subvolume list` output into paths relative to the top level.
pub fn parse_subvolume_list(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| line.split_once(" path ").map(|(_, p)| p.trim()))
        .map(|p| p.strip_prefix("<FS_TREE>/").unwrap_or(p).to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Subvolumes nested anywhere inside `subvol` (a path relative to the top
/// level, mounted at `top`), as top-level-relative paths, deepest first.
///
/// A listing that fails is an error, never "none": a rollback that went
/// ahead without them would leave empty folders where they were (like
/// `/var/lib/docker` or `/srv`), and their data would look gone. Commands
/// that are only printed (a test root) list nothing.
pub fn nested_subvolumes(runner: &mut dyn Runner, top: &Path, subvol: &str) -> Result<Vec<String>> {
    let mut found = Vec::new();
    let mut queue = vec![subvol.to_string()];
    while let Some(parent) = queue.pop() {
        let cmd: Vec<String> = ["btrfs", "subvolume", "list", "-o"]
            .iter()
            .map(|s| s.to_string())
            .chain([top.join(&parent).to_string_lossy().into_owned()])
            .collect();
        let children = match runner.output(&cmd)? {
            Some(out) => parse_subvolume_list(&out),
            None if runner.dry() => Vec::new(),
            None => bail!("btrfs couldn't list the subvolumes inside {parent}."),
        };
        for child in children {
            if child.starts_with(&format!("{parent}/")) {
                queue.push(child.clone());
                found.push(child);
            }
        }
    }
    found.sort_by_key(|p| std::cmp::Reverse(p.matches('/').count()));
    Ok(found)
}

/// Puts the copy `restoring` in place of `@` and the current system under
/// `replaced`, with no moment where the disk has no `@`: one exchange
/// (`mv --exchange`, coreutils 9.5 and newer), then a rename of the old
/// system. Older `mv` falls back to two renames, the way it was done before;
/// a power cut between those is mended by the startup image's undo step
/// (`boot/bunny-rollback.sh`) on the next start. Returns the name the
/// current system ended up under.
fn swap_in(
    runner: &mut dyn Runner,
    t: &dyn Fn(&str) -> String,
    restoring: &str,
    replaced: &str,
    device: &str,
    generation: &str,
) -> Result<String> {
    let cmd = |parts: &[&str]| -> Vec<String> { parts.iter().map(|s| s.to_string()).collect() };
    let say = |parts: &[&str], said: &str| {
        if !said.trim().is_empty() {
            eprintln!("  {} said:\n{}", parts[0], crate::emerge::tail(said, 6));
        }
    };
    let run = |runner: &mut dyn Runner, parts: &[&str]| -> Result<bool> {
        let (ok, said) = runner.run_quiet(&cmd(parts), &mut |_| {})?;
        if !ok {
            say(parts, &said);
        }
        Ok(ok)
    };

    // An `mv` too old for --exchange (or a kernel without the exchange)
    // says so and changes nothing: then the two renames below are the
    // fallback. Any other failure stops here, with nothing changed, rather
    // than trying the riskier two renames for a problem they won't fix.
    let exchange = ["mv", "--exchange", "-T", &t(restoring), &t(ROOT_SUBVOL)];
    let (exchanged, said) = runner.run_quiet(&cmd(&exchange), &mut |_| {})?;
    if !exchanged && !exchange_unsupported(&said) {
        say(&exchange, &said);
        let _ = run(runner, &["btrfs", "subvolume", "delete", &t(restoring)]);
        bail!("Couldn't swap in \"{generation}\", so nothing was changed.");
    }
    if exchanged {
        // @ is the restored copy now; the current system is under the
        // temporary name. Give it its real one.
        if run(runner, &["mv", "-T", &t(restoring), &t(replaced)])? {
            return Ok(replaced.to_string());
        }
        eprintln!(
            "{}",
            crate::progress::say(&format!(
                "  Note: the restored system is in place, but the replaced one kept the \
                 name {restoring} (renaming it failed). It's safe there; bunny clean removes it."
            ))
        );
        return Ok(restoring.to_string());
    }

    if !run(runner, &["mv", "-T", &t(ROOT_SUBVOL), &t(replaced)])? {
        let _ = run(runner, &["btrfs", "subvolume", "delete", &t(restoring)]);
        bail!("Couldn't move the current system aside, so nothing was changed.");
    }
    if !run(runner, &["mv", "-T", &t(restoring), &t(ROOT_SUBVOL)])? {
        // Put the current system back where it was, and check it worked.
        if run(runner, &["mv", "-T", &t(replaced), &t(ROOT_SUBVOL)])? {
            let _ = run(runner, &["btrfs", "subvolume", "delete", &t(restoring)]);
            bail!("Couldn't restore \"{generation}\". Your current system was put back unchanged.");
        }
        bail!(
            "Couldn't restore \"{generation}\", and couldn't put the current system back either.\n  \
             Don't restart yet: the disk has no @ right now. Your system is safe in the\n  \
             subvolume {replaced}. To put it back:\n    \
             mount -o subvolid=5 {device} /mnt\n    \
             mv -T /mnt/{replaced} /mnt/{ROOT_SUBVOL}\n    \
             umount /mnt\n  \
             (With the boot menu's undo entry on, a restart also puts it back by itself.)"
        );
    }
    Ok(replaced.to_string())
}

/// Whether `mv --exchange` failed only because this `mv` or kernel can't do
/// an exchange (so nothing changed, and two renames are the way left).
fn exchange_unsupported(said: &str) -> bool {
    let s = said.to_lowercase();
    s.trim().is_empty()
        || [
            "unrecognized option",
            "invalid option",
            "unknown option",
            "not supported",
            "invalid argument",
        ]
        .iter()
        .any(|w| s.contains(w))
}

/// Replaces `@` with a writable copy of `generation`. Takes effect on reboot.
pub fn rollback(
    root: &Path,
    generation: &str,
    mountinfo: &str,
    runner: &mut dyn Runner,
    stamp: &str,
) -> Result<Outcome> {
    if !list(root)?.iter().any(|g| g.name == generation) {
        bail!(
            "There's no generation called \"{generation}\".\n  \
             Run `bunny generations` to see the ones you have."
        );
    }
    let (device, subvol) = root_mount(mountinfo)?;
    if subvol != ROOT_SUBVOL {
        bail!(
            "/ is mounted from the subvolume \"{subvol}\", not \"{ROOT_SUBVOL}\".\n  \
             If you already rolled back, reboot first, then try again."
        );
    }

    // /boot on its own filesystem isn't in the snapshots. Keep the current
    // kernel files first (so this rollback can be undone completely), then
    // put the generation's back after the swap.
    let before = format!("bunny-{stamp}-before-rollback");
    let separate_boot = crate::kernels::separate_boot(mountinfo);
    if separate_boot && !runner.dry() {
        if let Some(why) = crate::apply::save_kernels(root, &before) {
            bail!("{why}\n  So nothing was changed. Free some space on /boot (bunny clean), then try again.");
        }
    }

    let top: PathBuf = root.join("run/bunny/top");
    std::fs::create_dir_all(&top).context("Couldn't create a temporary mount point")?;
    let t = |p: &str| top.join(p).to_string_lossy().into_owned();
    // btrfs's own "Create snapshot of …" lines aren't shown; on failure its
    // words are, so the error still makes sense.
    let run = |runner: &mut dyn Runner, parts: &[&str]| -> Result<bool> {
        let cmd: Vec<String> = parts.iter().map(|s| s.to_string()).collect();
        let (ok, said) = runner.run_quiet(&cmd, &mut |_| {})?;
        if !ok && !said.trim().is_empty() {
            eprintln!("  {} said:\n{}", parts[0], crate::emerge::tail(&said, 6));
        }
        Ok(ok)
    };

    let top_str = top.to_string_lossy().into_owned();
    if !run(runner, &["mount", "-o", "subvolid=5", &device, &top_str])? {
        bail!("Couldn't open the btrfs volume, so nothing was changed.");
    }

    let replaced = format!("{ROOT_SUBVOL}replaced-{stamp}");
    let mut carried = Vec::new();
    let mut left_behind = Vec::new();
    let mut config_restored = None;
    let mut undo_entry_dropped = false;
    let mut no_modules_for: Vec<String> = Vec::new();
    // Where the current system ends up: `replaced`, unless naming it failed.
    let mut old_root = replaced.clone();
    let result = (|| -> Result<()> {
        // Subvolumes inside @ (like /srv) aren't part of snapshots. Carry
        // them over to the restored system afterwards, like /home, so
        // nothing is lost. If they can't be listed, stop before anything
        // changes: going ahead would leave empty folders in their place.
        let nested = match nested_subvolumes(runner, &top, ROOT_SUBVOL) {
            Ok(nested) => nested,
            Err(e) => bail!(
                "Bunny stopped, and didn't go back. Nothing was changed.\n\n  \
                 What happened:\n    \
                 Before going back to an older version, Bunny checks for programs\n    \
                 that keep their data in a separate area of the disk, like Docker.\n    \
                 This time that check didn't work.\n\n  \
                 Why it stopped:\n    \
                 Going back without that data would make those programs' folders\n    \
                 look empty. The data would still be safe, but it would look lost,\n    \
                 so Bunny stopped instead.\n\n  \
                 What to do:\n    \
                 1. See if the disk is full:  df -h /   (look at \"Use%\")\n    \
                 2. See if the disk reports errors:  {0} btrfs device stats /\n       \
                 (all zeros is good)\n    \
                 3. Then try going back again, the same way as before.\n\n  \
                 The technical details, if you need them:\n    \
                 {e:#}\n    \
                 To see btrfs's own words:  {0} btrfs subvolume list -o /",
                crate::security::admin()
            ),
        };
        let before_path = t(&format!("{SNAPSHOTS_SUBVOL}/{before}"));
        if !run(
            runner,
            &[
                "btrfs",
                "subvolume",
                "snapshot",
                "-r",
                &t(ROOT_SUBVOL),
                &before_path,
            ],
        )? {
            bail!("Couldn't save the current system first, so nothing was changed.");
        }
        // The restored copy is made first, under a temporary name, so the
        // only steps that touch @ are renames.
        let restoring = format!("{ROOT_SUBVOL}restoring-{stamp}");
        let source = t(&format!("{SNAPSHOTS_SUBVOL}/{generation}"));
        if !run(
            runner,
            &["btrfs", "subvolume", "snapshot", &source, &t(&restoring)],
        )? {
            bail!("Couldn't copy \"{generation}\", so nothing was changed.");
        }
        // Ctrl+C now would stop between the renames.
        let _careful = crate::interrupt::Careful::start();
        old_root = swap_in(runner, &t, &restoring, &replaced, &device, generation)?;
        // Shallowest first, so parents are in place before their children.
        for path in nested.iter().rev() {
            let inside = path
                .strip_prefix(&format!("{ROOT_SUBVOL}/"))
                .unwrap_or(path);
            let from = t(&format!("{old_root}/{inside}"));
            let to = t(path);
            // The snapshot has an empty folder where the subvolume was.
            let _ = run(runner, &["rmdir", &to])?;
            if run(runner, &["mv", "-T", &from, &to])? {
                carried.push(format!("/{inside}"));
            } else {
                left_behind.push(format!("/{inside}"));
            }
        }
        // The config that matched this generation, back in its place. A
        // failure here doesn't undo the rollback; the system is what matters.
        match crate::applied::restore_into(&top.join(ROOT_SUBVOL)) {
            Ok(path) => config_restored = path,
            Err(e) => eprintln!(
                "{}",
                crate::progress::say(&format!(
                    "  Note: couldn't put the config back as it was ({e:#})."
                ))
            ),
        }
        match crate::boot::drop_entry_in(&top.join(ROOT_SUBVOL)) {
            Ok(dropped) => undo_entry_dropped = dropped,
            Err(e) => eprintln!(
                "{}",
                crate::progress::say(&format!("  Note: couldn't tidy the boot menu ({e:#})."))
            ),
        }
        if separate_boot {
            no_modules_for = crate::kernels::missing_modules(root, &top.join(ROOT_SUBVOL));
        }
        Ok(())
    })();

    if result.is_ok() && !run(runner, &["btrfs", "filesystem", "sync", &top_str])? {
        // The renames are only safe once they're on the disk.
        eprintln!(
            "{}",
            crate::progress::say(
                "  Note: couldn't make sure the change is written to the disk. \
                 Run `sync` before you restart."
            )
        );
    }
    let mut unmount_said = None;
    if !run(runner, &["umount", &top_str])? {
        let note = unmount_note(&top_str);
        if result.is_err() {
            // No Outcome goes back to say it, so it's said here.
            eprintln!("{}", crate::progress::say(&note));
        } else {
            unmount_said = Some(note);
        }
    }
    if result.is_err() && separate_boot {
        // Nothing was swapped: forget the kernel list saved above.
        let _ = crate::kernels::tidy(root);
    }
    result?;

    let mut kernel_restored = None;
    let mut kernel_note = None;
    if separate_boot && !runner.dry() {
        // The boot menu's files are on /boot, not in the restored system, so
        // the undo entry is removed here instead.
        match crate::boot::drop_entry_in(root) {
            Ok(dropped) => undo_entry_dropped |= dropped,
            Err(e) => eprintln!(
                "{}",
                crate::progress::say(&format!("  Note: couldn't tidy the boot menu ({e:#})."))
            ),
        }
        // Limine: its menu without "Undo the last change" (there's no last
        // change to undo until the next switch).
        if crate::boot::limine::has_going_back(root) {
            match crate::boot::limine::rewrite(
                root,
                crate::apply::limine_after_undo(root).as_deref(),
            ) {
                None => undo_entry_dropped = true,
                Some(why) => eprintln!(
                    "{}",
                    crate::progress::say(&format!("  Note: couldn't tidy the boot menu ({why})."))
                ),
            }
        }
        match crate::kernels::restore_plan(root, generation) {
            Some(plan) if plan.is_empty() => {}
            Some(_) => match crate::kernels::restore(root, generation) {
                Ok(done) => {
                    // The boot menu lists the kernels in /boot; rebuild it.
                    if root.join("boot/grub/grub.cfg").is_file() {
                        if let Some(why) = crate::boot::rebuild_grub_cfg(root, runner)? {
                            kernel_note = Some(if why.contains("disk-unlock") {
                                why
                            } else {
                                "The kernel files are back, but the boot menu couldn't be rebuilt. \
                                 Run `grub-mkconfig -o /boot/grub/grub.cfg` before rebooting."
                                    .to_string()
                            });
                        }
                    } else if crate::boot::limine::in_use(root) {
                        if let Some(why) = crate::boot::limine::rewrite(
                            root,
                            crate::apply::limine_after_undo(root).as_deref(),
                        ) {
                            kernel_note = Some(format!(
                                "The kernel files are back, but Limine's boot menu couldn't be \
                                 rewritten ({why}). Run `doas bunny boot-menu` before rebooting."
                            ));
                        }
                    }
                    kernel_restored = Some(done);
                }
                Err(e) => {
                    kernel_note = Some(format!(
                        "Couldn't put the kernel back as it was ({e:#}). The restored system may \
                         start without some drivers; `bunny rollback` to the newest version undoes this."
                    ))
                }
            },
            None if !no_modules_for.is_empty() => {
                kernel_note = Some(format!(
                    "This version was saved before bunny kept a copy of each kernel, so /boot \
                     keeps the kernel it has now, and the restored system has no drivers for \
                     kernel {}. If it starts without network or graphics, hold Esc while \
                     starting and pick an older kernel under \"Advanced options\".",
                    no_modules_for.join(", ")
                ));
            }
            None => {}
        }
    }

    notes::write_note(
        root,
        &before,
        &Note {
            kind: Kind::Rollback,
            summary: String::new(),
            to: Some(generation.to_string()),
            update: false,
        },
    )?;
    notes::write_state(
        root,
        &State {
            last: Kind::Rollback,
            at: stamp.to_string(),
            to: Some(generation.to_string()),
            update: false,
        },
    )?;
    Ok(Outcome {
        before,
        replaced: old_root,
        carried,
        left_behind,
        config_restored,
        undo_entry_dropped,
        kernel_restored,
        kernel_note,
        unmount_note: unmount_said,
    })
}

/// What `bunny clean` would remove.
#[derive(Debug, Default, PartialEq)]
pub struct CleanPlan {
    /// Old generations (folders in /.snapshots).
    pub generations: Vec<String>,
    /// Old root subvolumes left behind by rollbacks (`@replaced-…`, and an
    /// `@restoring-…` a rollback cut off half-way left).
    pub replaced: Vec<String>,
    /// Subvolumes nested inside each old root, deleted first (deepest first).
    pub nested: BTreeMap<String, Vec<String>>,
}

impl CleanPlan {
    pub fn is_empty(&self) -> bool {
        self.generations.is_empty() && self.replaced.is_empty()
    }
}

/// Keeps the newest `keep` generations. Old root subvolumes are removable,
/// except the one `/` is still running from (before the reboot).
/// `running_copy_of` is the generation the current system was restored from;
/// it's always kept, so it's clear what you're running.
pub fn clean_plan(
    generations: &[Generation],
    keep: usize,
    top_level_names: &[String],
    running_subvol: &str,
    running_copy_of: Option<&str>,
) -> CleanPlan {
    let cut = generations.len().saturating_sub(keep);
    let mut replaced: Vec<String> = top_level_names
        .iter()
        // An `@restoring-` is a copy a cut-off rollback left behind, or (after
        // the exchange, before the rename) the system it replaced, which is
        // also saved as the `-before-rollback` generation.
        .filter(|n| {
            (n.starts_with("@replaced-") || n.starts_with("@restoring-"))
                && n.as_str() != running_subvol
        })
        .cloned()
        .collect();
    replaced.sort();
    CleanPlan {
        generations: generations[..cut]
            .iter()
            .filter(|g| Some(g.name.as_str()) != running_copy_of)
            .map(|g| g.name.clone())
            .collect(),
        replaced,
        nested: BTreeMap::new(),
    }
}

/// Deletes what `plan` lists. `top` is where the btrfs top level is mounted.
/// Returns the names that couldn't be deleted.
pub fn clean(
    root: &Path,
    top: &Path,
    plan: &CleanPlan,
    runner: &mut dyn Runner,
) -> Result<Vec<String>> {
    let mut failed = Vec::new();
    let delete = |runner: &mut dyn Runner, path: PathBuf| -> Result<bool> {
        let (ok, said) = runner.run_quiet(
            &[
                "btrfs".to_string(),
                "subvolume".to_string(),
                "delete".to_string(),
                path.to_string_lossy().into_owned(),
            ],
            &mut |_| {},
        )?;
        if !ok && !said.trim().is_empty() {
            eprintln!("  btrfs said:\n{}", crate::emerge::tail(&said, 6));
        }
        Ok(ok)
    };
    for name in &plan.generations {
        if delete(runner, top.join(SNAPSHOTS_SUBVOL).join(name))? {
            let _ = std::fs::remove_file(notes::note_path(root, name));
        } else {
            failed.push(name.clone());
        }
    }
    for name in &plan.replaced {
        let mut nested_ok = true;
        for inner in plan.nested.get(name).into_iter().flatten() {
            if !delete(runner, top.join(inner))? {
                nested_ok = false;
                failed.push(inner.clone());
            }
        }
        if !nested_ok || !delete(runner, top.join(name))? {
            failed.push(name.clone());
        }
    }
    Ok(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_when_in_local_time() {
        // The test runs in whatever zone the machine has; check the shape
        // and that an invalid name falls back.
        let g = Generation {
            name: "bunny-20261119-000331".into(),
        };
        let local = g.when();
        let re_ok = local.contains(", ") && (local.ends_with(" AM") || local.ends_with(" PM"));
        assert!(re_ok, "{local}");
        assert!(!local.contains("UTC"), "{local}");
        assert!(
            local.starts_with("Nov ") || local.starts_with("Dec "),
            "{local}"
        );
        assert_eq!(local_time("bunny-garbage"), None);
        let odd = Generation {
            name: "bunny-x".into(),
        };
        assert_eq!(odd.when(), "bunny-x");
        assert_eq!(stamp_epoch("bunny-20261117-091500"), Some(1_794_906_900));
        assert_eq!(
            stamp_epoch("bunny-20261117-091500-before-rollback"),
            Some(1_794_906_900)
        );
    }

    #[test]
    fn local_times_read_like_a_person_says_them() {
        // SAFETY: tm is plain data.
        let mut t: libc::tm = unsafe { std::mem::zeroed() };
        t.tm_year = 126;
        t.tm_mon = 10;
        t.tm_mday = 18;
        t.tm_hour = 19;
        t.tm_min = 3;
        assert_eq!(format_tm(&t, 126).unwrap(), "Nov 18, 7:03 PM");
        assert_eq!(format_tm(&t, 127).unwrap(), "Nov 18 2026, 7:03 PM");
        t.tm_hour = 0;
        assert_eq!(format_tm(&t, 126).unwrap(), "Nov 18, 12:03 AM");
        t.tm_hour = 12;
        assert_eq!(format_tm(&t, 126).unwrap(), "Nov 18, 12:03 PM");
    }

    #[test]
    fn the_same_day_is_just_the_clock() {
        let now = 1_794_906_900; // Nov 17 2026, 09:15 UTC
        let earlier = now - 60;
        let today = epoch_local_time_today(earlier, now).unwrap();
        // Whatever the zone, a minute earlier is the same local day unless
        // it's just past midnight there.
        let full = epoch_local_time(earlier, now).unwrap();
        assert!(
            today == full || full.ends_with(&format!(", {today}")),
            "{today} / {full}"
        );
        let week_ago = epoch_local_time_today(now - 7 * 86_400, now).unwrap();
        assert!(
            week_ago.starts_with("Nov ") && week_ago.contains(", "),
            "{week_ago}"
        );
    }

    #[derive(Default)]
    struct Recorder {
        commands: Vec<String>,
        fail: Option<&'static str>,
        /// A whole command that fails.
        fail_exact: Option<String>,
        /// What a failing command says (`run_quiet`), by part of its line.
        said: Option<(&'static str, &'static str)>,
        /// Canned output for `btrfs subvolume list -o <path ending>`.
        lists: Vec<(&'static str, &'static str)>,
        /// `btrfs subvolume list` fails.
        list_fails: bool,
    }

    impl Runner for Recorder {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            let line = cmd.join(" ");
            let ok = self.fail.is_none_or(|f| !line.contains(f))
                && self.fail_exact.as_deref() != Some(line.as_str());
            self.commands.push(line);
            Ok(ok)
        }

        fn run_quiet(
            &mut self,
            cmd: &[String],
            _on_line: &mut dyn FnMut(&str),
        ) -> Result<(bool, String)> {
            let ok = self.run(cmd)?;
            let line = cmd.join(" ");
            let said = match self.said {
                Some((part, words)) if !ok && line.contains(part) => words.to_string(),
                _ => String::new(),
            };
            Ok((ok, said))
        }

        fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
            self.commands.push(cmd.join(" "));
            if self.list_fails {
                return Ok(None);
            }
            let path = cmd.last().unwrap();
            Ok(Some(
                self.lists
                    .iter()
                    .find(|(end, _)| path.ends_with(end))
                    .map(|(_, out)| out.to_string())
                    .unwrap_or_default(),
            ))
        }
    }

    const MOUNTINFO: &str = "\
22 1 0:21 /@ / rw,noatime shared:1 - btrfs /dev/vda2 rw,compress=zstd:1,subvolid=256,subvol=/@
23 22 0:21 /@home /home rw,noatime shared:2 - btrfs /dev/vda2 rw,subvol=/@home
24 22 259:1 / /efi rw,relatime shared:3 - vfat /dev/vda1 rw
";

    fn system_with(gens: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for g in gens {
            std::fs::create_dir_all(dir.path().join(".snapshots").join(g)).unwrap();
        }
        dir
    }

    #[test]
    fn lists_generations_oldest_first() {
        let root = system_with(&["bunny-20261116-204336", "bunny-20261101-090000", "other"]);
        let gens = list(root.path()).unwrap();
        let names: Vec<_> = gens.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["bunny-20261101-090000", "bunny-20261116-204336"]);
        assert_eq!(gens[1].when(), local_time("bunny-20261116-204336").unwrap());
    }

    #[test]
    fn notes_and_files_are_not_generations() {
        let root = system_with(&["bunny-a"]);
        std::fs::write(root.path().join(".snapshots/bunny-a.toml"), "").unwrap();
        std::fs::write(root.path().join(".snapshots/bunny-state.toml"), "").unwrap();
        assert_eq!(list(root.path()).unwrap().len(), 1);
    }

    #[test]
    fn rollback_leaves_notes() {
        let root = system_with(&["bunny-a"]);
        rollback(
            root.path(),
            "bunny-a",
            MOUNTINFO,
            &mut Recorder::default(),
            "X",
        )
        .unwrap();
        let note = notes::read_note(root.path(), "bunny-X-before-rollback").unwrap();
        assert_eq!(note.to.as_deref(), Some("bunny-a"));
        let state = notes::read_state(root.path()).unwrap();
        assert_eq!(state.last, Kind::Rollback);
        assert_eq!(state.to.as_deref(), Some("bunny-a"));
    }

    #[test]
    fn plans_cleanup() {
        let gens: Vec<_> = ["bunny-1", "bunny-2", "bunny-3"]
            .iter()
            .map(|n| Generation {
                name: n.to_string(),
            })
            .collect();
        let top = ["@", "@home", "@replaced-b", "@replaced-a", "@snapshots"].map(String::from);
        let plan = clean_plan(&gens, 2, &top, "@", None);
        assert_eq!(plan.generations, ["bunny-1"]);
        assert_eq!(plan.replaced, ["@replaced-a", "@replaced-b"]);

        // Not rebooted after a rollback yet: / still runs from @replaced-b.
        let plan = clean_plan(&gens, 5, &top, "@replaced-b", None);
        assert!(plan.generations.is_empty());
        assert_eq!(plan.replaced, ["@replaced-a"]);

        // A rollback cut off half-way leaves an @restoring- copy behind.
        let top = ["@", "@restoring-c", "@replaced-a", "@snapshots"].map(String::from);
        let plan = clean_plan(&gens, 5, &top, "@", None);
        assert_eq!(plan.replaced, ["@replaced-a", "@restoring-c"]);
        let plan = clean_plan(&gens, 5, &top, "@restoring-c", None);
        assert_eq!(plan.replaced, ["@replaced-a"]);
    }

    #[test]
    fn cleans() {
        let root = system_with(&["bunny-1"]);
        std::fs::write(
            notes::note_path(root.path(), "bunny-1"),
            "kind = \"switch\"",
        )
        .unwrap();
        let plan = CleanPlan {
            generations: vec!["bunny-1".into()],
            replaced: vec!["@replaced-a".into()],
            nested: BTreeMap::from([("@replaced-a".into(), vec!["@replaced-a/srv".into()])]),
        };
        let mut runner = Recorder::default();
        let failed = clean(root.path(), Path::new("/top"), &plan, &mut runner).unwrap();
        assert!(failed.is_empty());
        assert_eq!(
            runner.commands,
            [
                "btrfs subvolume delete /top/@snapshots/bunny-1",
                "btrfs subvolume delete /top/@replaced-a/srv",
                "btrfs subvolume delete /top/@replaced-a"
            ]
        );
        assert!(!notes::note_path(root.path(), "bunny-1").exists());
    }

    #[test]
    fn keeps_the_generation_you_are_running_a_copy_of() {
        let gens: Vec<_> = ["bunny-1", "bunny-2", "bunny-3"]
            .iter()
            .map(|n| Generation {
                name: n.to_string(),
            })
            .collect();
        let plan = clean_plan(&gens, 1, &[], "@", Some("bunny-1"));
        assert_eq!(plan.generations, ["bunny-2"]);
    }

    #[test]
    fn parses_subvolume_lists() {
        let out = "ID 262 gen 85 top level 256 path <FS_TREE>/@replaced-X/srv\n\
                   ID 270 gen 9 top level 256 path @/var/lib/machines\n";
        assert_eq!(
            parse_subvolume_list(out),
            ["@replaced-X/srv", "@/var/lib/machines"]
        );
    }

    #[test]
    fn finds_nested_subvolumes_deepest_first() {
        let mut runner = Recorder {
            lists: vec![
                (
                    "top/@",
                    "ID 1 gen 1 top level 5 path @/srv\nID 2 gen 1 top level 5 path @/opt\n",
                ),
                ("top/@/srv", "ID 3 gen 1 top level 1 path @/srv/data\n"),
            ],
            ..Default::default()
        };
        let nested = nested_subvolumes(&mut runner, Path::new("/top"), "@").unwrap();
        assert_eq!(nested[0], "@/srv/data");
        assert_eq!(nested.len(), 3);
    }

    #[test]
    fn rollback_carries_nested_subvolumes_over() {
        let root = system_with(&["bunny-a"]);
        let mut runner = Recorder {
            lists: vec![("top/@", "ID 262 gen 85 top level 265 path @/srv\n")],
            ..Default::default()
        };
        let out = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap();
        let top = root
            .path()
            .join("run/bunny/top")
            .to_string_lossy()
            .into_owned();
        let restore = runner
            .commands
            .iter()
            .position(|c| c == &format!("mv -T {top}/@restoring-X {top}/@replaced-X"))
            .unwrap();
        assert_eq!(runner.commands[restore + 1], format!("rmdir {top}/@/srv"));
        assert_eq!(
            runner.commands[restore + 2],
            format!("mv -T {top}/@replaced-X/srv {top}/@/srv")
        );
        assert_eq!(out.carried, ["/srv"]);
        assert!(out.left_behind.is_empty());
    }

    #[test]
    fn a_failed_listing_is_never_none() {
        let mut runner = Recorder {
            list_fails: true,
            ..Default::default()
        };
        let err = nested_subvolumes(&mut runner, Path::new("/top"), "@").unwrap_err();
        assert!(
            err.to_string()
                .starts_with("btrfs couldn't list the subvolumes inside @"),
            "{err}"
        );
        // A test root only prints commands, so there's nothing to list.
        let nested =
            nested_subvolumes(&mut crate::apply::PrintRunner, Path::new("/top"), "@").unwrap();
        assert!(nested.is_empty());
    }

    #[test]
    fn a_failed_listing_stops_the_rollback_before_anything_changes() {
        let root = system_with(&["bunny-a"]);
        let mut runner = Recorder {
            list_fails: true,
            ..Default::default()
        };
        let err = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap_err();
        let text = err.to_string();
        assert!(
            text.starts_with("Bunny stopped, and didn't go back. Nothing was changed."),
            "{text}"
        );
        assert!(
            text.contains("    btrfs couldn't list the subvolumes inside @."),
            "{text}"
        );
        assert!(text.contains("btrfs subvolume list -o /"), "{text}");
        // Every line fits an 80-column console, so nothing wraps mid-sentence.
        for line in text.lines() {
            assert!(line.chars().count() <= 80, "too wide: {line}");
        }
        let top = root
            .path()
            .join("run/bunny/top")
            .to_string_lossy()
            .into_owned();
        // Opened, looked, closed: no snapshot, no rename.
        assert_eq!(
            runner.commands,
            [
                format!("mount -o subvolid=5 /dev/vda2 {top}"),
                format!("btrfs subvolume list -o {top}/@"),
                format!("umount {top}"),
            ]
        );
        // And no notes saying a rollback happened.
        assert!(notes::read_state(root.path()).is_none());
        assert!(notes::read_note(root.path(), "bunny-X-before-rollback").is_none());
    }

    #[test]
    fn a_failed_unmount_is_said_and_the_rollback_stands() {
        let root = system_with(&["bunny-a"]);
        let mut runner = Recorder {
            fail: Some("umount"),
            ..Default::default()
        };
        let out = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap();
        assert_eq!(out.before, "bunny-X-before-rollback");
        // rollback() itself said it, for the mount it really opened.
        let top = root
            .path()
            .join("run/bunny/top")
            .to_string_lossy()
            .into_owned();
        let note = out.unmount_note.expect("the failed unmount is said");
        assert_eq!(note, unmount_note(&top));
        assert!(
            note.starts_with(&format!(
                "  Note: bunny couldn't close a temporary folder it used ({top})"
            )),
            "{note}"
        );
        assert!(note.contains("Nothing is wrong with your system"), "{note}");
        assert!(note.ends_with(&format!(" umount {top}")), "{note}");
    }

    #[test]
    fn resolves_numbers() {
        let gens: Vec<_> = ["bunny-a", "bunny-b"]
            .iter()
            .map(|n| Generation {
                name: n.to_string(),
            })
            .collect();
        assert_eq!(resolve(&gens, "1").as_deref(), Some("bunny-a"));
        assert_eq!(resolve(&gens, "2").as_deref(), Some("bunny-b"));
        assert_eq!(resolve(&gens, "0"), None);
        assert_eq!(resolve(&gens, "3"), None);
        assert_eq!(resolve(&gens, "bunny-a"), None);
    }

    #[test]
    fn finds_the_root_mount() {
        assert_eq!(
            root_mount(MOUNTINFO).unwrap(),
            ("/dev/vda2".to_string(), "@".to_string())
        );
        let ext4 = "22 1 8:2 / / rw - ext4 /dev/sda2 rw\n";
        assert!(root_mount(ext4).unwrap_err().to_string().contains("btrfs"));
    }

    #[test]
    fn rolls_back() {
        let root = system_with(&["bunny-20261116-204336"]);
        let mut runner = Recorder::default();
        let out = rollback(
            root.path(),
            "bunny-20261116-204336",
            MOUNTINFO,
            &mut runner,
            "X",
        )
        .unwrap();
        let top = root
            .path()
            .join("run/bunny/top")
            .to_string_lossy()
            .into_owned();
        assert_eq!(
            runner.commands,
            [
                format!("mount -o subvolid=5 /dev/vda2 {top}"),
                // Separate subvolumes inside @ are found before anything changes.
                format!("btrfs subvolume list -o {top}/@"),
                format!(
                    "btrfs subvolume snapshot -r {top}/@ {top}/@snapshots/bunny-X-before-rollback"
                ),
                format!("btrfs subvolume snapshot {top}/@snapshots/bunny-20261116-204336 {top}/@restoring-X"),
                // One step: the disk always has an @.
                format!("mv --exchange -T {top}/@restoring-X {top}/@"),
                format!("mv -T {top}/@restoring-X {top}/@replaced-X"),
                format!("btrfs filesystem sync {top}"),
                format!("umount {top}"),
            ]
        );
        assert_eq!(out.before, "bunny-X-before-rollback");
        // It unmounted, so there's nothing to say about it.
        assert!(out.unmount_note.is_none());
        assert_eq!(out.replaced, "@replaced-X");
    }

    #[test]
    fn an_older_mv_falls_back_to_two_renames() {
        let root = system_with(&["bunny-a"]);
        let mut runner = Recorder {
            fail: Some("--exchange"),
            ..Default::default()
        };
        let out = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap();
        let top = root
            .path()
            .join("run/bunny/top")
            .to_string_lossy()
            .into_owned();
        let at = |c: &str| runner.commands.iter().position(|x| x == c).unwrap();
        let exchange = at(&format!("mv --exchange -T {top}/@restoring-X {top}/@"));
        let aside = at(&format!("mv -T {top}/@ {top}/@replaced-X"));
        let in_place = at(&format!("mv -T {top}/@restoring-X {top}/@"));
        let sync = at(&format!("btrfs filesystem sync {top}"));
        assert!(exchange < aside && aside < in_place && in_place < sync);
        assert_eq!(out.replaced, "@replaced-X");
    }

    #[test]
    fn an_exchange_that_fails_for_another_reason_changes_nothing() {
        let root = system_with(&["bunny-a"]);
        let mut runner = Recorder {
            fail: Some("--exchange"),
            said: Some(("--exchange", "mv: cannot exchange: Input/output error")),
            ..Default::default()
        };
        let err = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap_err();
        assert!(err.to_string().contains("nothing was changed"));
        // @ was never moved, and the copy was cleaned up.
        assert!(!runner
            .commands
            .iter()
            .any(|c| c.starts_with("mv -T") && c.contains("/@ ")));
        assert!(runner
            .commands
            .iter()
            .any(|c| c.contains("subvolume delete") && c.ends_with("@restoring-X")));
    }

    #[test]
    fn an_mv_that_says_it_has_no_exchange_falls_back() {
        let root = system_with(&["bunny-a"]);
        let mut runner = Recorder {
            fail: Some("--exchange"),
            said: Some(("--exchange", "mv: unrecognized option '--exchange'")),
            ..Default::default()
        };
        let out = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap();
        assert_eq!(out.replaced, "@replaced-X");
    }

    #[test]
    fn a_failed_rename_after_the_exchange_keeps_the_rollback() {
        // The exchange worked; giving the old system its name didn't.
        let root = system_with(&["bunny-a"]);
        let top = root
            .path()
            .join("run/bunny/top")
            .to_string_lossy()
            .into_owned();
        let mut runner = Recorder {
            fail_exact: Some(format!("mv -T {top}/@restoring-X {top}/@replaced-X")),
            ..Default::default()
        };
        let out = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap();
        // The current system is still found, under the temporary name.
        assert_eq!(out.replaced, "@restoring-X");
        assert!(runner
            .commands
            .contains(&format!("btrfs filesystem sync {top}")));
        assert!(!runner
            .commands
            .iter()
            .any(|c| c.contains("subvolume delete")));
    }

    #[test]
    fn nested_subvolumes_follow_the_name_the_old_system_has() {
        let root = system_with(&["bunny-a"]);
        let top = root
            .path()
            .join("run/bunny/top")
            .to_string_lossy()
            .into_owned();
        let mut runner = Recorder {
            lists: vec![("top/@", "ID 262 gen 85 top level 265 path @/srv\n")],
            fail_exact: Some(format!("mv -T {top}/@restoring-X {top}/@replaced-X")),
            ..Default::default()
        };
        let out = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap();
        assert!(runner
            .commands
            .contains(&format!("mv -T {top}/@restoring-X/srv {top}/@/srv")));
        assert_eq!(out.carried, ["/srv"]);
    }

    #[test]
    fn a_failed_sync_still_finishes_and_unmounts() {
        let root = system_with(&["bunny-a"]);
        let mut runner = Recorder {
            fail: Some("filesystem sync"),
            ..Default::default()
        };
        let out = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap();
        assert_eq!(out.replaced, "@replaced-X");
        assert!(runner.commands.last().unwrap().starts_with("umount "));
    }

    #[test]
    fn failed_restore_puts_the_system_back() {
        let root = system_with(&["bunny-a"]);
        // The restored copy is made, but renaming it to @ fails.
        let mut runner = Recorder {
            fail: Some("@restoring-X "),
            ..Default::default()
        };
        let err = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap_err();
        assert!(err.to_string().contains("put back unchanged"), "{err}");
        let top = root
            .path()
            .join("run/bunny/top")
            .to_string_lossy()
            .into_owned();
        assert!(runner
            .commands
            .contains(&format!("mv -T {top}/@replaced-X {top}/@")));
        assert!(runner
            .commands
            .contains(&format!("btrfs subvolume delete {top}/@restoring-X")));
        assert_eq!(runner.commands.last().unwrap(), &format!("umount {top}"));
    }

    #[test]
    fn failed_copy_changes_nothing() {
        let root = system_with(&["bunny-a"]);
        let mut runner = Recorder {
            fail: Some("bunny-a"),
            ..Default::default()
        };
        let err = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap_err();
        assert!(err.to_string().contains("nothing was changed"), "{err}");
        assert!(
            !runner.commands.iter().any(|c| c.starts_with("mv")),
            "{:?}",
            runner.commands
        );
    }

    #[test]
    fn says_how_to_recover_if_putting_back_fails_too() {
        let root = system_with(&["bunny-a"]);
        // Moving @ aside works; both renames to @ fail ("…-X /…/@").
        let mut runner = Recorder {
            fail: Some("X /"),
            ..Default::default()
        };
        let err = rollback(root.path(), "bunny-a", MOUNTINFO, &mut runner, "X").unwrap_err();
        let text = err.to_string();
        assert!(text.contains("Don't restart yet"), "{text}");
        assert!(text.contains("mv -T /mnt/@replaced-X /mnt/@"), "{text}");
    }

    #[test]
    fn refuses_unknown_generation_and_rollback_twice() {
        let root = system_with(&["bunny-a"]);
        let mut runner = Recorder::default();
        let err = rollback(root.path(), "bunny-nope", MOUNTINFO, &mut runner, "X").unwrap_err();
        assert!(err.to_string().contains("no generation"));

        let rolled = MOUNTINFO.replace("/@ / ", "/@replaced-X / ");
        let err = rollback(root.path(), "bunny-a", &rolled, &mut runner, "X").unwrap_err();
        assert!(err.to_string().contains("reboot first"));
        assert!(runner.commands.is_empty());
    }

    #[test]
    fn puts_the_kernel_back_when_boot_is_separate() {
        let root = system_with(&["bunny-old"]);
        let r = root.path();
        let write = |path: &str, text: &str| {
            let p = r.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write("boot/vmlinuz-6.1", "kernel 6.1");
        write("boot/initramfs-6.1.img", "image 6.1");
        write("boot/grub/grub.cfg", "menu");
        write(
            crate::boot::CUSTOM_CFG,
            "### BEGIN bunny: undo entry (written by bunny; edit bunny.toml instead)\nmenuentry x {\n}\n### END bunny\n",
        );
        crate::kernels::save(r, "bunny-old").unwrap();
        // Then a kernel update replaced 6.1 with 6.2.
        std::fs::remove_file(r.join("boot/vmlinuz-6.1")).unwrap();
        std::fs::remove_file(r.join("boot/initramfs-6.1.img")).unwrap();
        write("boot/vmlinuz-6.2", "kernel 6.2");
        write("boot/initramfs-6.2.img", "image 6.2");

        let mountinfo = "\
22 1 0:21 /@ / rw shared:1 - btrfs /dev/mapper/root rw,subvol=/@
24 22 259:1 / /boot rw shared:3 - vfat /dev/vda1 rw
";
        let mut runner = Recorder::default();
        let out = rollback(r, "bunny-old", mountinfo, &mut runner, "X").unwrap();

        assert_eq!(
            crate::kernels::current_files(r),
            ["initramfs-6.1.img", "vmlinuz-6.1"]
        );
        let done = out.kernel_restored.unwrap();
        assert_eq!(done.versions_now, ["6.2"]);
        assert_eq!(done.versions_then, ["6.1"]);
        assert!(out.kernel_note.is_none(), "{:?}", out.kernel_note);
        assert!(out.undo_entry_dropped);
        assert_eq!(
            std::fs::read_to_string(r.join(crate::boot::CUSTOM_CFG)).unwrap(),
            ""
        );
        assert!(runner
            .commands
            .last()
            .unwrap()
            .starts_with("grub-mkconfig -o "));
        // The kernel it had before the rollback is kept, so it can be undone.
        let before = crate::kernels::load(r, "bunny-X-before-rollback").unwrap();
        assert!(before.contains_key("vmlinuz-6.2"), "{before:?}");
    }

    #[test]
    fn a_missing_kernel_copy_keeps_the_kernel_and_says_so() {
        let root = system_with(&["bunny-old"]);
        let r = root.path();
        let write = |path: &str, text: &str| {
            let p = r.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write("boot/vmlinuz-6.1", "kernel 6.1");
        write("boot/initramfs-6.1.img", "image 6.1");
        write("boot/grub/grub.cfg", "menu");
        crate::kernels::save(r, "bunny-old").unwrap();
        // A kernel update replaced 6.1 with 6.2, and 6.1's kept kernel was
        // deleted by hand.
        std::fs::remove_file(r.join("boot/vmlinuz-6.1")).unwrap();
        std::fs::remove_file(r.join("boot/initramfs-6.1.img")).unwrap();
        write("boot/vmlinuz-6.2", "kernel 6.2");
        write("boot/initramfs-6.2.img", "image 6.2");
        std::fs::remove_file(r.join("boot/bunny/files/vmlinuz-6.1")).unwrap();

        let mountinfo = "\
22 1 0:21 /@ / rw shared:1 - btrfs /dev/mapper/root rw,subvol=/@
24 22 259:1 / /boot rw shared:3 - vfat /dev/vda1 rw
";
        let mut runner = Recorder::default();
        let out = rollback(r, "bunny-old", mountinfo, &mut runner, "X").unwrap();
        // /boot keeps the kernel it had, whole: never 6.1's startup image
        // with no 6.1 kernel.
        assert_eq!(
            crate::kernels::current_files(r),
            ["initramfs-6.2.img", "vmlinuz-6.2"]
        );
        assert!(out.kernel_restored.is_none());
        let note = out.kernel_note.expect("you're told");
        assert!(
            note.starts_with("Couldn't put the kernel back as it was"),
            "{note}"
        );
        assert!(note.contains("vmlinuz-6.1"), "{note}");
        assert!(note.contains("/boot was left as it is"), "{note}");
        assert!(
            note.contains("`bunny rollback` to the newest version"),
            "{note}"
        );
        // The menu isn't rebuilt for kernels that didn't change.
        assert!(
            !runner
                .commands
                .iter()
                .any(|c| c.starts_with("grub-mkconfig")),
            "{:?}",
            runner.commands
        );
    }
}
