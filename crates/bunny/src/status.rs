//! `bunny status`: one screen that says whether everything is in order.
//!
//! Gathering (reading the system) and rendering are kept apart, so the
//! wording can be tested without a real system.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::{lock, notes, plan, rollback};

/// The package tree counts as out of date after this many days.
pub const STALE_DAYS: i64 = 7;

#[derive(Debug, PartialEq)]
pub enum ConfigState {
    /// No config file at that path.
    Missing,
    /// The file couldn't be read as a config (bad TOML, unknown setting).
    Unreadable,
    /// The config has this many mistakes (`bunny check` lists them).
    Problems(usize),
    /// The system matches the config.
    Matches,
    /// A switch would change this many things; `summary` is like "+ mpv, start sshd".
    Differs { count: usize, summary: String },
}

#[derive(Debug, PartialEq)]
pub enum LockState {
    Missing,
    Unreadable,
    /// Installed versions match the lock, which has this many packages.
    Matches(usize),
    /// Installed versions match the lock, but some packages are built with
    /// other USE flags than it notes. Nothing to fix, so still a ✓.
    OtherFlags {
        packages: usize,
        other: usize,
    },
    /// This many packages (or package trees) differ from the lock.
    Differs(usize),
    /// Installed packages the lock doesn't list yet, and nothing else.
    NewPackages(usize),
}

#[derive(Debug, PartialEq)]
pub struct Status {
    pub config: PathBuf,
    pub config_state: ConfigState,
    /// Services that start at boot but aren't in the config (enabled by hand).
    pub extra_services: Vec<String>,
    /// Where the config's lists are, to show the lines that go in them.
    pub lists: crate::lines_to_write::Lists,
    pub lock: PathBuf,
    pub lock_state: LockState,
    /// The last thing bunny did, if anything.
    pub last: Option<notes::State>,
    /// For a rollback: the generation number it went back to.
    pub last_to_number: Option<usize>,
    /// A rollback is done but the computer hasn't restarted yet.
    pub reboot_pending: bool,
    /// Saved generations, or `None` if there's no `/.snapshots` (no undo).
    pub generations: Option<Vec<rollback::Generation>>,
    /// When the Gentoo package tree was last synced (seconds since 1970).
    pub tree_synced: Option<i64>,
    /// Gentoo security advisories; `None` when not checked (a test root).
    pub security: Option<crate::glsa::Check>,
    /// Kernels in a separate /boot that this system has no modules (drivers)
    /// for, e.g. after undoing a kernel update from the boot menu.
    pub kernels_without_drivers: Vec<String>,
    /// The kernel check above was skipped: /boot is separate and can only be
    /// read as root (an encrypted install), and this isn't root.
    pub kernels_unchecked: bool,
    /// What bunny did at start-up after the last undo from the boot menu
    /// (only while that undo is the last thing that happened).
    pub boot_undo: Option<crate::finish_undo::Record>,
    /// An undo from the boot menu that hasn't been finished yet (its
    /// generation), on a system with a separate /boot.
    pub boot_undo_waiting: Option<String>,
    /// Repositories Portage has that the config doesn't list.
    pub outside_repositories: Vec<String>,
    /// System-wide Flatpak apps installed outside the config, with where
    /// each came from; and the remote the config installs apps from.
    pub outside_flatpaks: Vec<crate::flatpak::Outside>,
    pub flatpak_source: String,
    /// bunny is only the installer's copy, not a package, so updates never
    /// reach it ([`crate::bunny_copy`]).
    pub bunny_unpackaged: Option<String>,
    /// What the firmware says about Secure Boot (information only).
    pub secure_boot: Option<crate::secureboot::State>,
    /// This computer starts with Limine, where Secure Boot works
    /// differently: the firmware checks Limine, never the kernels.
    pub limine: bool,
    /// With Secure Boot on and your keys in the firmware: the files in /boot
    /// the firmware has to accept, but that aren't signed with your key. The
    /// kernels with GRUB, Limine's own program with Limine.
    pub not_signed: Vec<String>,
    /// That check was wanted (Secure Boot on, your keys) but couldn't be
    /// done: /boot can only be read as root, as a Bunny install's EFI
    /// partition is mounted.
    pub signing_unchecked: bool,
    /// A newer kernel or NVIDIA driver waits for a restart.
    pub restart: Vec<crate::restart::Reason>,
    /// What went wrong at the last start (failed services, microcode that
    /// didn't load); `None` off a running OpenRC system.
    pub last_start: Option<crate::last_start::LastStart>,
    /// A switch or update that started changing the system and didn't
    /// finish ([`crate::unfinished`]), and whether it's still running.
    pub unfinished: Option<crate::unfinished::Unfinished>,
    pub unfinished_running: bool,
    /// Whether the start check ran at this start and since the computer
    /// last woke from sleep; `None` where it isn't set up.
    pub start_check: Option<crate::boot_check::Coverage>,
    /// Earlier versions of your files, where their service is set up.
    pub file_versions: Option<crate::earlier::Shown>,
    /// The last backup to another drive, where there was one or the config
    /// names a drive for them.
    pub backup: Option<crate::backup::last::Shown>,
    /// Now (seconds since 1970), passed in so tests are repeatable.
    pub now: i64,
}

/// Reads everything `bunny status` shows. Never changes anything.
/// Repositories Portage knows (repos.conf) that the config doesn't list:
/// added with `eselect repository` or by hand. Gentoo's own isn't counted.
pub fn repositories_outside(root: &Path, listed: &[String]) -> Vec<String> {
    let conf = root.join("etc/portage/repos.conf");
    let files: Vec<std::path::PathBuf> = if conf.is_dir() {
        let mut f: Vec<_> = std::fs::read_dir(&conf)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        f.sort();
        f
    } else {
        vec![conf]
    };
    let mut found = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for line in text.lines() {
            let Some(name) = line
                .trim()
                .strip_prefix('[')
                .and_then(|l| l.strip_suffix(']'))
            else {
                continue;
            };
            let name = name.trim().to_string();
            if name != "DEFAULT"
                && name != "gentoo"
                && !listed.contains(&name)
                && !found.contains(&name)
            {
                found.push(name);
            }
        }
    }
    found
}

pub fn gather(config: &Path, root: &Path, now: i64) -> Status {
    let mut extra_services = Vec::new();
    let mut lists = Default::default();
    let mut outside_repositories = Vec::new();
    let mut outside_flatpaks = Vec::new();
    let mut flatpak_source = crate::flatpak::FLATHUB.to_string();
    // The config says which boot menu it is: Limine's own file is in /boot,
    // which only root can read. Without a config, that file is all there is.
    let mut limine = crate::boot::limine::in_use(root);
    let mut backup_drive = false;
    let config_state = if !config.exists() {
        ConfigState::Missing
    } else {
        match Config::load(config) {
            Err(_) => ConfigState::Unreadable,
            Ok(cfg) => {
                outside_repositories = repositories_outside(root, &cfg.repositories);
                outside_flatpaks = crate::flatpak::outside(&cfg.flatpak, root);
                flatpak_source = cfg.flatpak.source();
                limine = cfg.boot.loader == crate::boot::Loader::Limine;
                backup_drive = cfg.backup.drive.is_some();
                let problems = cfg.problems().len();
                if problems > 0 {
                    ConfigState::Problems(problems)
                } else {
                    let made = plan::make(&cfg, root);
                    if let Ok(p) = &made {
                        extra_services = p.extra_services.clone();
                        lists = p.lists.clone();
                    }
                    match made {
                        Err(_) => ConfigState::Unreadable,
                        // A stopped switch with nothing else left has its
                        // own line (Unfinished), not "0 changes".
                        Ok(p) if p.nothing_else() => ConfigState::Matches,
                        // Count what the summary lists, so "2 changes"
                        // never sits next to three of them.
                        Ok(p) => ConfigState::Differs {
                            count: p.change_count().max(1),
                            summary: p.summary(),
                        },
                    }
                }
            }
        }
    };

    let lock_path = lock::path_for(config);
    let lock_state = if !lock_path.exists() {
        LockState::Missing
    } else {
        match (lock::load(&lock_path), lock::from_system(root)) {
            (Ok(locked), Ok(now_lock)) => {
                let drift = lock::compare(&locked, &now_lock);
                if drift.is_empty() {
                    LockState::Matches(locked.packages.len())
                } else if drift.versions_match() {
                    LockState::OtherFlags {
                        packages: locked.packages.len(),
                        other: drift.flags.len(),
                    }
                } else if drift.only_new_packages() {
                    LockState::NewPackages(drift.extra.len())
                } else {
                    LockState::Differs(
                        drift.changed.len()
                            + drift.missing.len()
                            + drift.extra.len()
                            + drift.repos.len(),
                    )
                }
            }
            _ => LockState::Unreadable,
        }
    };

    let generations = if root.join(".snapshots").is_dir() {
        Some(rollback::list(root).unwrap_or_default())
    } else {
        None
    };
    let last = notes::read_state(root);
    let last_to_number = match (&last, &generations) {
        (Some(s), Some(gens)) => {
            s.to.as_ref()
                .and_then(|to| gens.iter().position(|g| &g.name == to))
                .map(|i| i + 1)
        }
        _ => None,
    };

    let separate_boot = crate::kernels::separate_boot(&crate::kernels::mountinfo(root));
    let boot_undo = crate::finish_undo::read_record(root).filter(|record| {
        last.as_ref().is_some_and(|s| {
            s.last == notes::Kind::Rollback && s.to.as_deref() == Some(record.to.as_str())
        })
    });
    let boot_undo_waiting = crate::finish_undo::waiting(root).filter(|generation| {
        separate_boot
            && last.as_ref().is_some_and(|s| {
                s.last == notes::Kind::Rollback && s.to.as_deref() == Some(generation.as_str())
            })
    });

    let (kernels_without_drivers, kernels_unchecked) =
        kernel_check(root, separate_boot, crate::boot::boot_needs_root(root));

    let secure_boot = crate::secureboot::read(root);
    let (not_signed, signing_unchecked) = unsigned_boot_files(&secure_boot, root, limine);

    let reboot_pending = root == Path::new("/")
        && std::fs::read_to_string("/proc/self/mountinfo")
            .ok()
            .and_then(|info| rollback::root_mount(&info).ok())
            .is_some_and(|(_, subvol)| subvol.starts_with("@replaced-"));

    Status {
        config: config.to_path_buf(),
        config_state,
        extra_services,
        lists,
        lock: lock_path,
        lock_state,
        last,
        last_to_number,
        reboot_pending,
        generations,
        tree_synced: tree_synced(root),
        // glsa-check reads the real system only.
        security: (root == Path::new("/")).then(crate::glsa::check),
        kernels_without_drivers,
        kernels_unchecked,
        boot_undo,
        boot_undo_waiting,
        secure_boot: Some(secure_boot),
        limine,
        not_signed,
        signing_unchecked,
        outside_repositories,
        outside_flatpaks,
        flatpak_source,
        bunny_unpackaged: crate::bunny_copy::status_note(root),
        restart: if root == Path::new("/") {
            crate::restart::on_this_computer()
        } else {
            Vec::new()
        },
        last_start: crate::last_start::check(root),
        // A rollback waiting for a restart replaces the half-changed system
        // (and its note) at the next start.
        unfinished: crate::unfinished::read(root).filter(|_| !reboot_pending),
        // Only the real system's lock says whether bunny is running.
        unfinished_running: root == Path::new("/") && crate::unfinished::running_now(),
        start_check: crate::boot_check::coverage(root),
        file_versions: crate::earlier::shown(root),
        backup: crate::backup::last::shown(root, backup_drive),
        now,
    }
}

/// The kernels in a separate /boot that have no drivers, and whether that
/// check had to be skipped because /boot can only be read as root
/// (`needs_root`, passed in so tests, which run as root, can check it).
fn kernel_check(root: &Path, separate_boot: bool, needs_root: bool) -> (Vec<String>, bool) {
    if !separate_boot {
        (Vec::new(), false)
    } else if needs_root {
        (Vec::new(), true)
    } else {
        (crate::kernels::missing_modules(root, root), false)
    }
}

/// The files the firmware won't start: the kernels (fix 14), or with Limine
/// only Limine itself, which loads the kernels without asking the firmware.
/// Only asked when Secure Boot is on with your own keys in the firmware.
/// Off, or with only someone else's keys, a file without your signature
/// isn't a problem bunny can see. The second value is true when it should
/// have looked but couldn't: /boot can only be read as root (a Bunny
/// install's EFI partition is mounted that way), so status says to run it
/// with doas.
fn unsigned_boot_files(
    secure_boot: &crate::secureboot::State,
    root: &Path,
    limine: bool,
) -> (Vec<String>, bool) {
    let on_with_your_keys = matches!(
        secure_boot,
        crate::secureboot::State::Uefi {
            on: Some(true),
            own_keys: Some(true),
            ..
        }
    );
    if !on_with_your_keys {
        return (Vec::new(), false);
    }
    let not_yours = if limine {
        crate::apply::limine_code::not_yours(root)
    } else {
        crate::secureboot::kernels_not_yours(root)
    };
    match not_yours {
        Some(files) => (files, false),
        None => (Vec::new(), true),
    }
}

/// How old the Gentoo package tree is: the newest of the files a sync
/// touches (rsync/webrsync write `timestamp.chk`, git updates `FETCH_HEAD`).
/// emerge-webrsync (what `bunny install` uses) keeps the snapshot's own date
/// on `timestamp.chk`, so on a new install this is when Gentoo made the
/// list, often the day before, not when it was downloaded. That's the age
/// that matters for security fixes, so `status` shows it as the package
/// list's age ("package list from 18 hours ago"), not as a last check.
pub(crate) fn tree_synced(root: &Path) -> Option<i64> {
    let repo = root.join("var/db/repos/gentoo");
    ["metadata/timestamp.chk", ".git/FETCH_HEAD", ".git/HEAD"]
        .iter()
        .filter_map(|f| std::fs::metadata(repo.join(f)).ok()?.modified().ok())
        .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .max()
}

/// How wide the label column of `bunny status` is: the longest label
/// ("Your services", 13 letters) and at least one space after it, so every
/// row's text starts in the same column (fixes-only week 21: a label as
/// wide as the column ran into its text). A new, longer label needs a
/// wider column; the test `every_row_lines_up` says so.
const LABEL_WIDTH: usize = 14;

/// The column where every row's text starts: the mark (✓ ⚠ ✗ ·), a space,
/// then the label column. Lines that carry on a row start here too.
const TEXT_COLUMN: usize = 2 + LABEL_WIDTH;

/// Commands to copy start two columns further in than the text above them.
const COMMAND_COLUMN: usize = TEXT_COLUMN + 2;

/// The start of a row: its mark, then its label padded to the label
/// column, so the text that follows lines up with every other row's.
fn row_start(mark: &str, label: &str) -> String {
    format!("{mark} {label:<LABEL_WIDTH$}")
}

impl Status {
    /// True when nothing needs attention.
    pub fn all_good(&self) -> bool {
        matches!(self.config_state, ConfigState::Matches)
            && self.extra_services.is_empty()
            && matches!(
                self.lock_state,
                LockState::Matches(_) | LockState::OtherFlags { .. }
            )
            && self.generations.is_some()
            && !self.reboot_pending
            && (self.unfinished.is_none() || self.unfinished_running)
            && self.restart.is_empty()
            && self.last_start.as_ref().is_none_or(|l| l.is_empty())
            && !matches!(
                self.start_check,
                Some(
                    crate::boot_check::Coverage::Checked { problems, .. }
                        | crate::boot_check::Coverage::OlderBunny { problems, .. }
                ) if problems > 0
            )
            && !self.tree_stale()
            && !self.file_versions_late()
            && !self
                .backup
                .as_ref()
                .is_some_and(|b| b.failed || b.late(self.now))
            && self.kernels_without_drivers.is_empty()
            && self.not_signed.is_empty()
            && self.boot_undo_waiting.is_none()
            && self.bunny_unpackaged.is_none()
            && !self.boot_undo.as_ref().is_some_and(|r| r.problem.is_some())
            && !matches!(&self.security, Some(crate::glsa::Check::Done(found)) if !found.is_empty())
    }

    /// The service that keeps earlier versions of your files is set up,
    /// and the newest is older than it should be (or there's none yet,
    /// well after it should have taken one).
    fn file_versions_late(&self) -> bool {
        self.file_versions.as_ref().is_some_and(|f| {
            f.newest
                .is_none_or(|t| self.now - t > crate::earlier::LATE_AFTER)
        })
    }

    /// "File versions": how old the newest earlier version of your files
    /// is, where the service that keeps them is set up.
    fn render_file_versions(&self, out: &mut String) {
        let Some(shown) = &self.file_versions else {
            return;
        };
        let under = " ".repeat(TEXT_COLUMN);
        let say = |out: &mut String, mark: &str, text: &str| {
            let first = row_start(mark, "File versions");
            let wrapped =
                crate::progress::wrap(text, &first, &under, crate::progress::MESSAGE_WIDTH);
            let _ = writeln!(out, "{wrapped}");
        };
        let more = |out: &mut String, text: &str| {
            let wrapped =
                crate::progress::wrap(text, &under, &under, crate::progress::MESSAGE_WIDTH);
            let _ = writeln!(out, "{wrapped}");
        };
        match shown.newest {
            Some(newest) if !self.file_versions_late() => {
                say(
                    out,
                    "✓",
                    &format!("newest {}, {} kept", ago(self.now - newest), shown.count),
                );
                more(out, "`bunny rewind <file>` lists a file's.");
            }
            newest => {
                let what = match newest {
                    Some(t) => format!("the newest earlier version is from {}", ago(self.now - t)),
                    None => "no earlier versions of your files yet".to_string(),
                };
                say(out, "⚠", &what);
                more(
                    out,
                    "One should come every hour. Whether its service runs, and what went wrong:",
                );
                let admin = crate::security::admin();
                out.push_str(&command_lines(&format!(
                    "{admin} rc-service {} status",
                    crate::earlier::SERVICE
                )));
                out.push_str(&command_lines(&format!(
                    "{admin} tail /{}",
                    crate::earlier::LOG
                )));
            }
        }
    }

    /// "Backup": how old the last backup to another drive is, and what to
    /// run when it's time for a new one.
    fn render_backup(&self, out: &mut String) {
        let Some(backup) = &self.backup else {
            return;
        };
        let late = backup.late(self.now);
        let mark = match (late || backup.failed, backup.drive_named) {
            (true, _) => "⚠",
            (false, true) => "✓",
            // By hand: whether that's often enough is yours to say.
            (false, false) => "·",
        };
        let when = match backup.made {
            Some(made) if late => format!("last backed up {}", ago(self.now - made)),
            Some(made) => format!("backed up {}", ago(self.now - made)),
            None => "not backed up yet".to_string(),
        };
        let but = if backup.failed {
            ", but the last try didn't work"
        } else {
            ""
        };
        let _ = writeln!(out, "{}{when}{but}", row_start(mark, "Backup"));
        if backup.failed {
            let _ = writeln!(out, "{:<TEXT_COLUMN$}What went wrong:", "");
            let admin = crate::security::admin();
            let log = crate::backup::by_itself::LOG;
            out.push_str(&command_lines(&format!("{admin} tail /{log}")));
        } else if late {
            let _ = writeln!(out, "{:<TEXT_COLUMN$}Plug the drive in, then run:", "");
            out.push_str(&command_lines("bunny backup"));
        }
    }

    fn tree_stale(&self) -> bool {
        self.tree_synced
            .is_some_and(|t| self.now - t > STALE_DAYS * 86_400)
    }

    /// What the kernel said about the last start (roadmap 19a, part 2): a
    /// crash it kept, a machine check, firmware that didn't load. Lined up
    /// like the rest of `render`; commands on a line of their own.
    fn render_boot_log(&self, log: &crate::boot_log::BootLog, out: &mut String) {
        fn say(out: &mut String, mark: &str, label: &str, text: &str) {
            let first = row_start(mark, label);
            let under = " ".repeat(TEXT_COLUMN);
            let _ = writeln!(
                out,
                "{}",
                crate::progress::wrap(text, &first, &under, crate::progress::MESSAGE_WIDTH)
            );
        }
        fn command(out: &mut String, command: &str) {
            let _ = writeln!(out, "{:<COMMAND_COLUMN$}{command}", "");
        }
        if let Some(newest) = log.crashes.first() {
            let what = match newest.kind {
                "oops" => "Linux hit an error it couldn't recover from (an oops)",
                _ => "Linux stopped (a kernel panic)",
            };
            let when = newest
                .when
                .map(|t| format!(" {}", ago(self.now - t)))
                .unwrap_or_default();
            let others = match log.crashes.len() {
                1 => String::new(),
                n => format!(" ({} more kept from before)", n - 1),
            };
            say(out, "⚠", "Crash", &format!("{what}{when}{others}"));
            if let Some(reason) = &newest.reason {
                say(out, " ", "", &format!("It said: \"{reason}\""));
            }
            say(out, " ", "", crate::boot_log::crash_advice(newest));
            say(
                out,
                " ",
                "",
                "The firmware keeps these messages until they're removed. To keep a copy in \
                 /var/log/pstore and free the firmware's space (this line goes):",
            );
            for line in crate::boot_log::KEEP_AND_CLEAR {
                command(out, line);
            }
        }
        if log.machine_check {
            say(
                out,
                "⚠",
                "Hardware",
                "the processor reported an error (a machine check) at this start, often left \
                 from a crash just before it",
            );
            say(
                out,
                " ",
                "",
                "The newest microcode and a firmware (BIOS) update fix many. To read it:",
            );
            command(out, "doas dmesg | grep -i 'hardware error'");
        }
        let missing: Vec<_> = log.firmware.iter().filter(|f| !f.installed).collect();
        if !missing.is_empty() {
            let files: Vec<String> = missing
                .iter()
                .map(|f| format!("{} (for {})", f.file, f.driver))
                .collect();
            say(
                out,
                "⚠",
                "Firmware",
                &format!(
                    "{} didn't load, and {} not installed: {}",
                    if missing.len() == 1 {
                        "a file"
                    } else {
                        "files"
                    },
                    if missing.len() == 1 {
                        "it's"
                    } else {
                        "they're"
                    },
                    files.join(", ")
                ),
            );
            say(
                out,
                " ",
                "",
                "The device it's for may not work, or work with fewer features.",
            );
            let mut packages: Vec<_> = missing
                .iter()
                .map(|f| (f.package, f.have_package))
                .collect();
            packages.sort();
            packages.dedup();
            for (package, have) in packages {
                if have {
                    say(
                        out,
                        " ",
                        "",
                        &format!(
                            "{package} is installed but doesn't have it. Update it, then \
                             restart; if the line stays, this computer needs firmware Gentoo \
                             doesn't have yet (`bunny report` tells us):"
                        ),
                    );
                    command(out, "doas bunny update");
                } else {
                    say(out, " ", "", &format!("It comes with {package}:"));
                    command(out, &format!("doas bunny add {package}"));
                }
            }
        }
        let early: Vec<&str> = log
            .firmware
            .iter()
            .filter(|f| f.installed)
            .map(|f| f.file.as_str())
            .collect();
        if !early.is_empty() {
            say(
                out,
                "·",
                "Firmware",
                &format!(
                    "{} asked for before the disk was ready, from the startup image (it's \
                     installed; usually harmless): {}",
                    if early.len() == 1 {
                        "a file was"
                    } else {
                        "files were"
                    },
                    early.join(", ")
                ),
            );
        }
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        let line = |out: &mut String, mark: &str, label: &str, text: &str| {
            let _ = writeln!(out, "{}{text}", row_start(mark, label));
        };
        let more = |out: &mut String, text: &str| {
            let _ = writeln!(out, "{:<TEXT_COLUMN$}{text}", "");
        };
        // For text that can be wider than an 80-column console (kernel
        // names): wrapped at word breaks, lined up under the text. Not for
        // commands, which should stay on one line to copy.
        let under: &str = &" ".repeat(TEXT_COLUMN);
        let line_wrapped = |out: &mut String, mark: &str, label: &str, text: &str| {
            let first = row_start(mark, label);
            let _ = writeln!(
                out,
                "{}",
                crate::progress::wrap(text, &first, under, crate::progress::MESSAGE_WIDTH)
            );
        };
        let more_wrapped = |out: &mut String, text: &str| {
            let _ = writeln!(
                out,
                "{}",
                crate::progress::wrap(text, under, under, crate::progress::MESSAGE_WIDTH)
            );
        };
        // A command to copy, on a line of its own (see `command_lines`).
        let command = |out: &mut String, text: &str| out.push_str(&command_lines(text));
        let admin = crate::security::admin();

        // Your config
        let config = self.config.display();
        match &self.config_state {
            ConfigState::Missing => {
                line_wrapped(&mut out, "✗", "Config", &format!("there's no {config}"));
                more(&mut out, "Create one from this system:");
                command(&mut out, &format!("{admin} bunny import -o {config}"));
            }
            ConfigState::Unreadable => {
                line_wrapped(&mut out, "✗", "Config", &format!("{config} can't be read"));
                more(&mut out, "Run `bunny check` to see why.");
            }
            ConfigState::Problems(n) => {
                line_wrapped(
                    &mut out,
                    "✗",
                    "Config",
                    &format!("{config} has {n} mistake{}", plural(*n)),
                );
                more(
                    &mut out,
                    "Run `bunny check` to see them and how to fix them.",
                );
            }
            ConfigState::Matches if self.extra_services.is_empty() => {
                line(&mut out, "✓", "Config", "the system matches your config");
            }
            ConfigState::Matches => {
                line(
                    &mut out,
                    "⚠",
                    "Config",
                    "your packages match, but services were changed outside bunny",
                );
            }
            ConfigState::Differs { count, summary } => {
                line_wrapped(
                    &mut out,
                    "⚠",
                    "Config",
                    &format!(
                        "{count} change{} not applied yet: {summary}",
                        plural(*count)
                    ),
                );
                more_wrapped(
                    &mut out,
                    "`bunny diff` shows them side by side, and how to keep or undo each.",
                );
            }
        }

        if !self.extra_services.is_empty() {
            more_wrapped(
                &mut out,
                &format!(
                    "Also starting at boot, not in your config: {}",
                    self.extra_services.join(", ")
                ),
            );
            let them = if self.extra_services.len() == 1 {
                "it"
            } else {
                "them"
            };
            let (place, lines) = self.lists.add_to("services", &self.extra_services);
            more_wrapped(&mut out, &format!("To keep {them}, {place}"));
            out.push_str(&crate::lines_to_write::indented(&lines, COMMAND_COLUMN));
            let left_out = crate::lines_to_write::left_out(self.extra_services.len());
            if !left_out.is_empty() {
                more_wrapped(&mut out, &left_out);
            }
            more_wrapped(&mut out, &format!("Or turn {them} off with rc-update."));
        }

        // The lock
        match &self.lock_state {
            LockState::Missing => {
                line(&mut out, "⚠", "Versions", "no bunny.lock yet");
                more(
                    &mut out,
                    "It's written on the next `bunny switch` (or run `bunny lock`).",
                );
            }
            LockState::Unreadable => {
                line_wrapped(
                    &mut out,
                    "✗",
                    "Versions",
                    &format!("{} can't be read", self.lock.display()),
                );
                more(&mut out, "Run `bunny lock` to write a fresh one.");
            }
            LockState::Matches(n) => line(
                &mut out,
                "✓",
                "Versions",
                &format!("all {n} packages match bunny.lock"),
            ),
            LockState::OtherFlags { packages, other } => {
                line(
                    &mut out,
                    "✓",
                    "Versions",
                    &format!("all {packages} packages match bunny.lock"),
                );
                more_wrapped(
                    &mut out,
                    &format!(
                        "{} built with other USE flags than bunny.lock notes: see `bunny \
                         diff`. The next `bunny switch` notes the new ones.",
                        if *other == 1 {
                            "One was".to_string()
                        } else {
                            format!("{other} were")
                        }
                    ),
                );
            }
            LockState::NewPackages(n) => {
                line(
                    &mut out,
                    "⚠",
                    "Versions",
                    &format!("{n} installed package{} not in bunny.lock yet", plural(*n)),
                );
                more_wrapped(
                    &mut out,
                    "`bunny plan` lists them. `bunny switch` records them in the lock.",
                );
            }
            LockState::Differs(n) => {
                line(
                    &mut out,
                    "⚠",
                    "Versions",
                    &format!("{n} difference{} from bunny.lock", plural(*n)),
                );
                more_wrapped(
                    &mut out,
                    "`bunny plan` lists them. `bunny switch` puts them back; `bunny lock` accepts them.",
                );
            }
        }

        // The last change
        match &self.last {
            None => line(
                &mut out,
                "·",
                "Last change",
                "none yet (bunny hasn't changed anything on this system)",
            ),
            Some(s) => {
                let when = self.when(&s.at);
                let what = s.kind_label(self.last_to_number);
                line(&mut out, "·", "Last change", &format!("{what}, {when}"));
            }
        }
        // A switch or update that stopped part-way (roadmap: Ctrl+C in the
        // middle of `bunny apply`): what it was doing and both ways on.
        if let Some(unfinished) = &self.unfinished {
            let running = self.unfinished_running;
            line(
                &mut out,
                if running { "·" } else { "⚠" },
                "Unfinished",
                &unfinished.headline(running),
            );
            more(&mut out, &format!("Started {}.", self.when(&unfinished.at)));
            for words in unfinished.explain(running, admin) {
                if words.starts_with("  ") {
                    more(&mut out, &words);
                } else {
                    more_wrapped(&mut out, &words);
                }
            }
        }
        // Reminders that wrap under their ⚠, the command on a line of its
        // own: "Restart to use the new kernel (…; this one is …)" is wider
        // than the window with any kernel's name. Reminders in a row with
        // the same command (a rollback and a new kernel both need a
        // restart) show it once, after the last of them.
        let mut reminders: Vec<String> = Vec::new();
        if self.reboot_pending {
            reminders.push(format!("Restart to finish the rollback: {admin} reboot"));
        }
        reminders.extend(crate::restart::words(&self.restart));
        let split: Vec<(&str, Option<&str>)> = reminders
            .iter()
            .map(|words| match words.rsplit_once(": ") {
                Some((text, to_run)) => (text, Some(to_run)),
                None => (words.as_str(), None),
            })
            .collect();
        for (i, (text, to_run)) in split.iter().enumerate() {
            let same_next = split.get(i + 1).is_some_and(|(_, next)| next == to_run);
            let text = match to_run {
                Some(_) if !same_next => format!("{text}:"),
                Some(_) => format!("{text}."),
                None => text.to_string(),
            };
            let _ = writeln!(
                out,
                "{}",
                crate::progress::wrap(
                    &text,
                    &format!("{under}⚠ "),
                    &format!("{under}  "),
                    crate::progress::MESSAGE_WIDTH
                )
            );
            if let (Some(to_run), false) = (to_run, same_next) {
                // Two in from the sentence, as everywhere else.
                out.push_str(&command_lines_at(to_run, TEXT_COLUMN + 4));
            }
        }

        // Undo
        match &self.generations {
            None => {
                line(
                    &mut out,
                    "⚠",
                    "Undo",
                    "not available: there's no /.snapshots on btrfs",
                );
                more(
                    &mut out,
                    "Changes still work, but they can't be rolled back.",
                );
            }
            Some(gens) if gens.is_empty() => line(
                &mut out,
                "✓",
                "Undo",
                "ready; a generation is saved on the next change",
            ),
            Some(gens) => {
                let newest = gens.last().map(|g| g.when()).unwrap_or_default();
                line(
                    &mut out,
                    "✓",
                    "Undo",
                    &format!(
                        "{} generation{} saved, newest {newest}",
                        gens.len(),
                        plural(gens.len())
                    ),
                );
                more(&mut out, "`bunny rollback list` shows them.");
            }
        }
        self.render_file_versions(&mut out);
        self.render_backup(&mut out);

        // Kernel (only shown after an undo from the boot menu, or when
        // something's wrong)
        let unfinished = self
            .boot_undo
            .as_ref()
            .and_then(|r| r.problem.clone())
            .or_else(|| {
                self.boot_undo_waiting
                    .as_ref()
                    .map(|_| "/boot may still have the newer kernel".to_string())
            });
        let kernel_line = unfinished.is_some() || self.boot_undo.is_some();
        if let Some(problem) = unfinished {
            line_wrapped(
                &mut out,
                "⚠",
                "Kernel",
                &format!("the undo from the boot menu isn't finished: {problem}"),
            );
            // The command on a line of its own, whole.
            more(&mut out, "bunny tries again at the next start, or run:");
            more(&mut out, &format!("{admin} bunny finish-undo"));
        } else if let Some(record) = &self.boot_undo {
            let after = record.kernels_after.join(", ");
            if record.kernels_before == record.kernels_after {
                line_wrapped(
                    &mut out,
                    "✓",
                    "Kernel",
                    &format!(
                        "/boot's kernel {after} was put back after the undo from the boot menu"
                    ),
                );
            } else {
                line_wrapped(
                    &mut out,
                    "✓",
                    "Kernel",
                    &format!(
                        "/boot has kernel {after} again, put back after the undo from the boot menu"
                    ),
                );
                // Only the kernels that were taken out: one that stayed
                // isn't something it "had".
                let removed: Vec<&str> = record
                    .kernels_before
                    .iter()
                    .filter(|k| !record.kernels_after.contains(k))
                    .map(String::as_str)
                    .collect();
                if !removed.is_empty() {
                    more_wrapped(
                        &mut out,
                        &format!(
                            "(it had {} from the version you went back from)",
                            removed.join(", ")
                        ),
                    );
                }
            }
            if let Some(why) = &record.not_kept {
                more_wrapped(&mut out, &crate::finish_undo::not_kept_words(why));
            }
        }
        if self.kernels_unchecked && self.boot_undo_waiting.is_none() {
            if kernel_line {
                // Under the Kernel line that's already there.
                more(
                    &mut out,
                    "Its drivers weren't checked: /boot can only be read as root.",
                );
                more(
                    &mut out,
                    &format!("To check them too, run with {admin}: {admin} bunny status"),
                );
            } else {
                line(
                    &mut out,
                    "·",
                    "Kernel",
                    "not checked, because /boot can only be read as root",
                );
                more(
                    &mut out,
                    &format!("To check it too, run with {admin}: {admin} bunny status"),
                );
            }
        }
        if !self.kernels_without_drivers.is_empty() && self.boot_undo_waiting.is_none() {
            line_wrapped(
                &mut out,
                "⚠",
                "Kernel",
                &format!(
                    "/boot has kernel {}, but this system has no drivers for it",
                    self.kernels_without_drivers.join(", ")
                ),
            );
            more_wrapped(
                &mut out,
                "If the computer starts without network or graphics, hold Esc while starting \
                 and pick another kernel under \"Advanced options\".",
            );
        }

        // Updates
        match self.tree_synced {
            None => {
                line(
                    &mut out,
                    "⚠",
                    "Updates",
                    "the Gentoo package tree was never synced",
                );
                more(&mut out, "To get it:");
                command(&mut out, &format!("{admin} bunny update"));
            }
            Some(t) => {
                let ago = ago(self.now - t);
                if self.tree_stale() {
                    // The age on the line, the sentence under it, and the
                    // command on a line of its own (all of it once passed
                    // 80 columns).
                    line(
                        &mut out,
                        "⚠",
                        "Updates",
                        &format!("package list from {ago}"),
                    );
                    more_wrapped(
                        &mut out,
                        "There may be security fixes waiting. To get them:",
                    );
                    command(&mut out, &format!("{admin} bunny update"));
                } else {
                    line(
                        &mut out,
                        "✓",
                        "Updates",
                        &format!("package list from {ago}"),
                    );
                }
            }
        }

        // Security
        match &self.security {
            None => {}
            Some(crate::glsa::Check::Done(found)) if found.is_empty() => line(
                &mut out,
                "✓",
                "Security",
                "no Gentoo security advisories affect this system",
            ),
            Some(crate::glsa::Check::Done(found)) => {
                line(
                    &mut out,
                    "⚠",
                    "Security",
                    &format!(
                        "{} Gentoo security {} affect{} this system",
                        found.len(),
                        if found.len() == 1 {
                            "advisory"
                        } else {
                            "advisories"
                        },
                        if found.len() == 1 { "s" } else { "" }
                    ),
                );
                const SHOWN: usize = 5;
                for a in found.iter().take(SHOWN) {
                    // A long title wraps under itself, after the number.
                    let first = format!("{under}  {}  ", a.id);
                    let rest = " ".repeat(first.chars().count());
                    let _ = writeln!(
                        out,
                        "{}",
                        crate::progress::wrap(
                            &a.title,
                            &first,
                            &rest,
                            crate::progress::MESSAGE_WIDTH
                        )
                    );
                }
                if found.len() > SHOWN {
                    more(&mut out, &format!("  … and {} more", found.len() - SHOWN));
                }
                more(&mut out, "To get the fixes:");
                command(&mut out, &format!("{admin} bunny update"));
                if let Some(first) = found.first() {
                    more(
                        &mut out,
                        if found.len() == 1 {
                            "To read the advisory in full:"
                        } else {
                            "To read one in full (here, the first):"
                        },
                    );
                    command(&mut out, &format!("glsa-check --dump {}", first.id));
                }
            }
            Some(crate::glsa::Check::NotInstalled) => {
                line(
                    &mut out,
                    "·",
                    "Security",
                    "not checked: glsa-check isn't installed",
                );
                more(&mut out, "To turn this on:");
                command(&mut out, "bunny add app-portage/gentoolkit");
            }
            Some(crate::glsa::Check::Failed(why)) => {
                line_wrapped(
                    &mut out,
                    "·",
                    "Security",
                    &format!("couldn't check ({why})"),
                );
            }
        }

        // What went wrong at the last start (roadmap 19a): services that
        // failed and are still not running, microcode that didn't load.
        if let Some(start) = &self.last_start {
            if start.failed.is_empty() {
                line(&mut out, "✓", "Last start", "every system service started");
            } else {
                let names = start.failed.join(", ");
                line_wrapped(
                    &mut out,
                    "⚠",
                    "Last start",
                    &format!(
                        "{names} didn't start, and {} not running",
                        if start.failed.len() == 1 { "is" } else { "are" }
                    ),
                );
                for service in start.failed.iter().take(3) {
                    let (why, to_run) = crate::last_start::advice(service);
                    more_wrapped(&mut out, &format!("{service}: {why}"));
                    command(&mut out, &to_run);
                }
                if start.failed.len() > 3 {
                    more(&mut out, "rc-status --all lists them all.");
                }
            }
            if start.boot_log.needs_root {
                more_wrapped(
                    &mut out,
                    "`doas bunny status` also checks for crashes and firmware.",
                );
            }
            if !start.user_services.is_empty() {
                line_wrapped(
                    &mut out,
                    "·",
                    "Your services",
                    &format!(
                        "{} didn't start (harmless without elogind)",
                        start.user_services.join(", ")
                    ),
                );
                let (why, to_run) = crate::last_start::advice(&start.user_services[0]);
                more_wrapped(&mut out, &why);
                command(&mut out, &to_run);
            }
            if let Some(m) = &start.microcode {
                line_wrapped(
                    &mut out,
                    "⚠",
                    "Microcode",
                    &format!(
                        "the processor runs {:#x}; {:#x} is installed but didn't load",
                        m.running, m.installed
                    ),
                );
                more_wrapped(
                    &mut out,
                    "The startup image doesn't have it yet. `doas bunny switch` rebuilds it, \
                     then restart.",
                );
            }
            self.render_boot_log(&start.boot_log, &mut out);
        }

        // Whether the start check ran at this start, and since waking from
        // sleep: "checked, fine" isn't the same as "not checked".
        if let Some(coverage) = &self.start_check {
            use crate::boot_check::Coverage;
            let when = |at: &Option<i64>| match at {
                Some(t) => ago(self.now - t),
                None => "at this start".to_string(),
            };
            match coverage {
                Coverage::Checked {
                    when: at,
                    problems,
                    after_sleep,
                } => {
                    let woke = if *after_sleep {
                        ", after waking from sleep"
                    } else {
                        ""
                    };
                    if *problems == 0 {
                        line_wrapped(
                            &mut out,
                            "✓",
                            "Start check",
                            &format!("checked {}{woke}: nothing wrong", when(at)),
                        );
                    } else {
                        line_wrapped(
                            &mut out,
                            "⚠",
                            "Start check",
                            &format!(
                                "checked {}{woke}: found {problems} problem{}",
                                when(at),
                                plural(*problems)
                            ),
                        );
                        more(&mut out, "To read what it found and what to do:");
                        more(&mut out, "  tail -n 20 /var/log/bunny/boot-check.log");
                    }
                }
                Coverage::NotSinceWaking { when: at, hook } => {
                    line_wrapped(
                        &mut out,
                        "·",
                        "Start check",
                        &format!("not checked since waking from sleep (checked {})", when(at)),
                    );
                    more_wrapped(
                        &mut out,
                        if *hook {
                            "elogind runs it about 15 seconds after waking. To check now:"
                        } else {
                            "It runs after waking only with elogind, which isn't set up. To \
                             check now:"
                        },
                    );
                    more(&mut out, "  doas bunny boot-check");
                }
                Coverage::NotThisStart { ever } => {
                    line_wrapped(
                        &mut out,
                        "·",
                        "Start check",
                        if *ever {
                            "this start wasn't checked: the bunny-boot-check service didn't \
                             run at its end"
                        } else {
                            "not run yet: it runs at the end of each start, from the next one on"
                        },
                    );
                    more(&mut out, "To check now:");
                    more(&mut out, "  doas bunny boot-check");
                }
                Coverage::OlderBunny {
                    when: at,
                    this_start,
                    problems,
                } => {
                    let found = match problems {
                        0 => "nothing wrong".to_string(),
                        n => format!("found {n} problem{}", plural(*n)),
                    };
                    let mark = if *problems == 0 { "·" } else { "⚠" };
                    if *this_start {
                        line_wrapped(
                            &mut out,
                            mark,
                            "Start check",
                            &format!("checked {} by an older bunny: {found}", when(at)),
                        );
                        if *problems > 0 {
                            more(&mut out, "To read what it found and what to do:");
                            more(&mut out, "  tail -n 20 /var/log/bunny/boot-check.log");
                        }
                        more(
                            &mut out,
                            "Its notes are in an older format. To refresh them:",
                        );
                    } else {
                        line_wrapped(
                            &mut out,
                            mark,
                            "Start check",
                            &format!(
                                "an older bunny's notes ({found}), which don't say \
                                 which start they're from"
                            ),
                        );
                        more(&mut out, "To check this start now:");
                    }
                    more(&mut out, "  doas bunny boot-check");
                }
                Coverage::CantRead => {
                    line_wrapped(
                        &mut out,
                        "·",
                        "Start check",
                        "its notes can't be read as your user. To see them:",
                    );
                    more(&mut out, "  doas bunny status");
                }
                Coverage::NotNotes => {
                    // The morning review of #506: the service may well
                    // have run; what's sure is that its notes can't be read.
                    line_wrapped(
                        &mut out,
                        "·",
                        "Start check",
                        "can't tell if this start was checked: its notes are broken",
                    );
                    more(
                        &mut out,
                        "(/var/lib/bunny/boot-check.toml is cut short, or was edited.)",
                    );
                    more(&mut out, "To check this start now (it writes them again):");
                    more(&mut out, "  doas bunny boot-check");
                }
            }
        }

        // bunny itself isn't a package: `bunny update` never updates it.
        if let Some(note) = &self.bunny_unpackaged {
            line(
                &mut out,
                "⚠",
                "bunny",
                "not a package, so it doesn't get updates",
            );
            more_wrapped(&mut out, note);
            command(
                &mut out,
                &format!("{admin} {}", crate::bunny_copy::FIX_COMMAND),
            );
        }

        // Repositories added outside bunny (information: they work, but
        // don't come along to another computer)
        if !self.outside_repositories.is_empty() {
            line_wrapped(
                &mut out,
                "·",
                "Repositories",
                &format!(
                    "not in your config: {} (added outside bunny)",
                    self.outside_repositories.join(", ")
                ),
            );
            // The sentence wraps; the command keeps a line of its own, to
            // copy.
            more_wrapped(
                &mut out,
                &format!(
                    "They work, but won't come to your next computer. To keep {}{}:",
                    if self.outside_repositories.len() == 1 {
                        "it"
                    } else {
                        "them"
                    },
                    if self.outside_repositories.len() > 1 {
                        " (one at a time)"
                    } else {
                        ""
                    }
                ),
            );
            command(
                &mut out,
                &format!("bunny repo add {}", self.outside_repositories[0]),
            );
        }

        // Flatpak apps installed outside the config (information: they
        // work and are never removed, but some can't come along)
        if !self.outside_flatpaks.is_empty() {
            let n = self.outside_flatpaks.len();
            line(
                &mut out,
                "·",
                "Flatpak",
                &format!(
                    "{n} app{} not in your config (installed outside bunny)",
                    plural(n)
                ),
            );
            let keepable: Vec<&str> = self
                .outside_flatpaks
                .iter()
                .filter(|o| o.origin == crate::flatpak::Origin::Source)
                .map(|o| o.app.as_str())
                .collect();
            if !keepable.is_empty() {
                more_wrapped(
                    &mut out,
                    &format!("From {}: {}", self.flatpak_source, keepable.join(", ")),
                );
                // The command on a line of its own; with many apps it
                // goes on over more lines, each ending in ` \`, so it
                // still pastes as one.
                more(
                    &mut out,
                    &format!(
                        "To keep {} in your config:",
                        if keepable.len() == 1 { "it" } else { "them" },
                    ),
                );
                command(
                    &mut out,
                    &format!("bunny add --flatpak {}", keepable.join(" ")),
                );
            }
            for outside in &self.outside_flatpaks {
                if let Some(why) = crate::flatpak::why_not_kept(outside, &self.flatpak_source) {
                    more_wrapped(&mut out, &why);
                }
            }
        }

        // Secure Boot (information only: off isn't a problem; a kernel or
        // a Limine the firmware won't start is)
        if !self.not_signed.is_empty() {
            let files = &self.not_signed;
            let n = files.len();
            let it = if n == 1 { "it" } else { "them" };
            let (what, why) = if self.limine {
                (
                    crate::words::count(n, "copy of Limine", "copies of Limine"),
                    "The firmware may use either of Limine's two places, and with Secure Boot \
                     on it won't start a Limine without a signature it knows. It happens \
                     when only one of the two was signed, or a new one was copied in by hand."
                        .to_string(),
                )
            } else {
                (
                    crate::words::count(n, "kernel", "kernels"),
                    format!(
                        "With Secure Boot on, the firmware won't start {it}: a kernel installed \
                         by plain emerge, or one whose signing failed."
                    ),
                )
            };
            line_wrapped(
                &mut out,
                "⚠",
                "Secure Boot",
                &format!(
                    "on, but {what} in /boot {} signed with your key: {}",
                    if n == 1 { "isn't" } else { "aren't" },
                    files.join(", ")
                ),
            );
            more_wrapped(&mut out, &why);
            more(&mut out, &format!("To sign {it}:"));
            for name in files {
                command(&mut out, &format!("{admin} sbctl sign -s /boot/{name}"));
            }
            more_wrapped(
                &mut out,
                &format!("Then `{admin} sbctl verify` lists {it} as signed."),
            );
        } else if let Some(sb) = &self.secure_boot {
            let (mark, text, note) = sb.status_line(self.limine);
            line_wrapped(&mut out, mark, "Secure Boot", &text);
            if let Some(note) = note {
                // Wrapped: on the G16 (December 17) this line ran past the
                // window's edge, and its last full stop sat alone on the
                // next line.
                more_wrapped(&mut out, note);
            }
            // As your user on a Bunny install, /boot is root's only: say
            // the files weren't looked at, rather than let the ✓ imply they
            // were.
            if self.signing_unchecked {
                let what = if self.limine {
                    "Limine itself"
                } else {
                    "every kernel in /boot"
                };
                more_wrapped(
                    &mut out,
                    &format!(
                        "Whether {what} is signed with your key wasn't checked: /boot can only \
                         be read as root. To check it too:"
                    ),
                );
                command(&mut out, &format!("{admin} bunny status"));
            }
        }

        out.push('\n');
        out.push_str(if self.all_good() {
            "Everything is in order.\n"
        } else {
            "Things marked ⚠ or ✗ need a look; the line under each says what to do.\n"
        });
        out
    }

    /// "Nov 17, 9:15 AM (3 hours ago)" in local time, from a
    /// `YYYYMMDD-HHMMSS` stamp (UTC), the same wording as the boot menu.
    fn when(&self, stamp: &str) -> String {
        let pretty = rollback::Generation {
            name: format!("bunny-{stamp}"),
        }
        .when();
        match parse_stamp(stamp) {
            Some(t) => format!("{pretty} ({})", ago(self.now - t)),
            None => pretty,
        }
    }
}

impl notes::State {
    fn kind_label(&self, to_number: Option<usize>) -> String {
        match self.last {
            // `bunny update` is a switch that also brings everything up to
            // date; older notes don't say, and read as a switch.
            notes::Kind::Switch if self.update => "an update".to_string(),
            notes::Kind::Switch => "a switch".to_string(),
            notes::Kind::Rollback => match to_number {
                Some(n) => format!("rolled back to generation {n}"),
                None => "a rollback".to_string(),
            },
        }
    }
}

/// A command to copy, on lines of its own, two columns in from the text
/// above it. When it's wider than the window, it goes on over more lines
/// (never inside quotes), each but the last ending in ` \`: the shell
/// reads them as one command, so it still pastes whole. A single word
/// wider than a line is left whole.
pub(crate) fn command_lines(command: &str) -> String {
    command_lines_at(command, COMMAND_COLUMN)
}

/// [`command_lines`], starting `indent` columns in (lines that go on, two
/// more).
fn command_lines_at(command: &str, indent: usize) -> String {
    let first = " ".repeat(indent);
    let rest = " ".repeat(indent + 2);
    // Words, keeping a quoted part ('hardware error') in one piece.
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    for c in command.chars() {
        match (quote, c) {
            (None, ' ') => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            (None, '\'' | '"') => {
                quote = Some(c);
                word.push(c);
            }
            (Some(q), c) if c == q => {
                quote = None;
                word.push(c);
            }
            _ => word.push(c),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    // Room for " \" at the end of a line that goes on.
    let width = crate::progress::MESSAGE_WIDTH - 2;
    let mut lines: Vec<String> = Vec::new();
    let mut line = first;
    let mut empty = true;
    for (i, w) in words.iter().enumerate() {
        let last = i + 1 == words.len();
        let room = if last {
            crate::progress::MESSAGE_WIDTH
        } else {
            width
        };
        if !empty && line.chars().count() + 1 + w.chars().count() > room {
            lines.push(std::mem::replace(&mut line, rest.clone()));
            empty = true;
        }
        if !empty {
            line.push(' ');
        }
        line.push_str(w);
        empty = false;
    }
    lines.push(line);
    let mut out = lines.join(" \\\n");
    out.push('\n');
    out
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

/// "just now", "5 minutes ago", "3 hours ago", "2 days ago".
pub fn ago(secs: i64) -> String {
    let unit = |n: i64, word: &str| format!("{n} {word}{} ago", if n == 1 { "" } else { "s" });
    match secs {
        s if s < 60 => "just now".to_string(),
        s if s < 3_600 => unit(s / 60, "minute"),
        s if s < 86_400 => unit(s / 3_600, "hour"),
        s => unit(s / 86_400, "day"),
    }
}

/// Seconds since 1970 from a `YYYYMMDD-HHMMSS` UTC stamp.
pub fn parse_stamp(stamp: &str) -> Option<i64> {
    let (date, time) = stamp.split_once('-')?;
    if date.len() != 8 || time.len() < 6 {
        return None;
    }
    let num = |s: &str| s.parse::<i64>().ok();
    let (y, m, d) = (num(&date[..4])?, num(&date[4..6])?, num(&date[6..8])?);
    let (h, mi, s) = (num(&time[..2])?, num(&time[2..4])?, num(&time[4..6])?);
    // Calendar date to days since 1970-01-01 (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3_600 + mi * 60 + s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_795_000_000; // 2026-11-18

    fn good() -> Status {
        Status {
            config: "/etc/bunny/bunny.toml".into(),
            config_state: ConfigState::Matches,
            extra_services: vec![],
            lists: Default::default(),
            lock: "/etc/bunny/bunny.lock".into(),
            lock_state: LockState::Matches(812),
            last: Some(notes::State {
                last: notes::Kind::Switch,
                at: "20261117-091500".into(),
                to: None,
                update: false,
            }),
            last_to_number: None,
            reboot_pending: false,
            generations: Some(vec![rollback::Generation {
                name: "bunny-20261117-091500".into(),
            }]),
            tree_synced: Some(NOW - 2 * 86_400),
            security: Some(crate::glsa::Check::Done(vec![])),
            kernels_without_drivers: vec![],
            kernels_unchecked: false,
            boot_undo: None,
            boot_undo_waiting: None,
            not_signed: vec![],
            signing_unchecked: false,
            secure_boot: None,
            limine: false,
            outside_repositories: vec![],
            outside_flatpaks: vec![],
            flatpak_source: "flathub".into(),
            bunny_unpackaged: None,
            restart: vec![],
            last_start: None,
            unfinished: None,
            unfinished_running: false,
            start_check: None,
            file_versions: None,
            backup: None,
            now: NOW,
        }
    }

    /// Earlier versions of your files: how old the newest is, and a
    /// warning with what to run when one hasn't come for over two hours.
    #[test]
    fn file_versions_say_how_old_the_newest_is() {
        let mut s = good();
        assert!(!s.render().contains("File versions"));
        s.file_versions = Some(crate::earlier::Shown {
            newest: Some(NOW - 20 * 60),
            count: 31,
        });
        let text = s.render();
        lines_up(&text);
        assert!(
            text.contains("✓ File versions newest 20 minutes ago, 31 kept\n"),
            "{text}"
        );
        assert!(text.contains("`bunny rewind <file>` lists a file's."));
        assert!(s.all_good());

        s.file_versions = Some(crate::earlier::Shown {
            newest: Some(NOW - 5 * 3_600),
            count: 31,
        });
        let text = s.render();
        lines_up(&text);
        assert!(
            text.contains("⚠ File versions the newest earlier version is from 5 hours ago"),
            "{text}"
        );
        assert!(
            text.contains("rc-service bunny-earlier-versions status\n"),
            "{text}"
        );
        assert!(
            text.contains("tail /var/log/bunny/earlier-versions.log\n"),
            "{text}"
        );
        assert!(!s.all_good());

        s.file_versions = Some(crate::earlier::Shown {
            newest: None,
            count: 0,
        });
        assert!(s.render().contains("no earlier versions of your files yet"));
        assert!(!s.all_good());
    }

    #[test]
    fn a_backup_that_failed_by_itself_warns_at_once() {
        let mut s = good();
        s.backup = Some(crate::backup::last::Shown {
            made: Some(NOW - 5 * 3_600),
            drive_named: true,
            failed: true,
        });
        let text = s.render();
        lines_up(&text);
        assert!(
            text.contains(
                "⚠ Backup        backed up 5 hours ago, but the last try didn't work\n                \
                 What went wrong:\n"
            ),
            "{text}"
        );
        assert!(text.contains("tail /var/log/bunny/backup.log\n"), "{text}");
        assert!(!s.all_good());
    }

    /// The last backup: how old it is, and a warning with what to run when
    /// the config names a drive and it's been over a week.
    #[test]
    fn backup_says_how_old_the_last_one_is() {
        let mut s = good();
        assert!(!s.render().contains("Backup"));
        for (age, drive_named, row) in [
            (
                Some(20 * 60),
                true,
                "✓ Backup        backed up 20 minutes ago\n",
            ),
            (
                Some(9 * 86_400),
                false,
                "· Backup        backed up 9 days ago\n",
            ),
            (
                Some(9 * 86_400),
                true,
                "⚠ Backup        last backed up 9 days ago\n                \
                 Plug the drive in, then run:\n                  bunny backup\n",
            ),
            (
                None,
                true,
                "⚠ Backup        not backed up yet\n                Plug the drive in",
            ),
        ] {
            s.backup = Some(crate::backup::last::Shown {
                made: age.map(|age| NOW - age),
                drive_named,
                failed: false,
            });
            let text = s.render();
            lines_up(&text);
            assert!(text.contains(row), "{text}");
            assert_eq!(s.all_good(), !row.starts_with('⚠'), "{text}");
        }
    }

    /// The Guide's "Check that everything is in order" shows a healthy
    /// screen first (roadmap fix 26). It must be exactly what bunny prints
    /// for a healthy system, checked as your user, so the page can't drift
    /// from the code: change one, and this test says to change the other.
    #[test]
    fn guide_healthy_example_is_what_bunny_prints() {
        const PAGE: &str = include_str!("../../../docs/guide/src/tasks/status.md");
        let mut s = good();
        s.last_start = Some(crate::last_start::LastStart {
            boot_log: crate::boot_log::BootLog {
                needs_root: true,
                ..Default::default()
            },
            ..Default::default()
        });
        s.start_check = Some(crate::boot_check::Coverage::Checked {
            when: Some(NOW - 3 * 3_600),
            problems: 0,
            after_sleep: false,
        });
        s.secure_boot = Some(crate::secureboot::State::Uefi {
            on: Some(false),
            setup_mode: Some(false),
            own_keys: None,
        });
        assert!(s.all_good());

        // The first ```text block after the page's marker comment.
        let after = PAGE
            .split_once("guide_healthy_example_is_what_bunny_prints")
            .expect("the page names this test above its example")
            .1;
        let block = after
            .split_once("```text\n")
            .and_then(|(_, rest)| rest.split_once("```"))
            .expect("a ```text block after the marker")
            .0;
        // Dates print in the computer's time zone; the page shows them in
        // UTC. Compare everything but the date and time ("Nov 17, 9:15 AM").
        fn without_times(text: &str) -> String {
            let mut out = String::new();
            let mut rest = text;
            while let Some(start) = rest.find("Nov ") {
                let end = ["AM", "PM"]
                    .iter()
                    .filter_map(|m| rest[start..].find(m))
                    .min()
                    .expect("a time after the date");
                out.push_str(&rest[..start]);
                out.push_str("<date>");
                rest = &rest[start + end + 2..];
            }
            out.push_str(rest);
            out
        }
        assert_eq!(
            without_times(block),
            without_times(&s.render()),
            "the Guide's healthy example (docs/guide/src/tasks/status.md) \
             differs from what bunny prints: update the page"
        );
    }

    /// The fixes-only week: "checked, fine" and "not checked" read
    /// differently, and a check that found problems says where to read them.
    #[test]
    fn says_whether_the_start_check_ran() {
        use crate::boot_check::Coverage;
        let mut s = good();
        assert!(!s.render().contains("Start check"), "not set up: no line");
        s.start_check = Some(Coverage::Checked {
            when: Some(NOW - 300),
            problems: 0,
            after_sleep: true,
        });
        assert!(s.all_good());
        let text = s.render();
        assert!(
            text.contains(
                "✓ Start check   checked 5 minutes ago, after waking from sleep: nothing wrong\n"
            ),
            "{text}"
        );

        s.start_check = Some(Coverage::Checked {
            when: None,
            problems: 2,
            after_sleep: false,
        });
        assert!(!s.all_good());
        let text = s.render();
        assert!(
            text.contains("⚠ Start check   checked at this start: found 2 problems\n"),
            "{text}"
        );
        assert!(text.contains("\n                  tail -n 20 /var/log/bunny/boot-check.log\n"));

        s.start_check = Some(Coverage::NotSinceWaking {
            when: Some(NOW - 7_200),
            hook: true,
        });
        assert!(s.all_good(), "not checked isn't a problem in itself");
        let text = s.render();
        assert!(
            text.contains(
                "· Start check   not checked since waking from sleep (checked 2 hours ago)\n"
            ),
            "{text}"
        );
        assert!(text.contains("elogind runs it about 15 seconds after waking"));
        assert!(text.contains("\n                  doas bunny boot-check\n"));
        s.start_check = Some(Coverage::NotSinceWaking {
            when: None,
            hook: false,
        });
        assert!(s.render().contains("only with elogind, which isn't set up"));

        s.start_check = Some(Coverage::NotThisStart { ever: true });
        let text = s.render();
        assert!(
            text.contains("· Start check   this start wasn't checked"),
            "{text}"
        );
        s.start_check = Some(Coverage::NotThisStart { ever: false });
        assert!(s
            .render()
            .contains("not run yet: it runs at the end of each start"));
        // Notes from an older bunny (the G16, December 18): not "didn't run".
        s.start_check = Some(Coverage::OlderBunny {
            when: Some(NOW - 600),
            this_start: true,
            problems: 0,
        });
        assert!(s.all_good());
        let text = s.render();
        assert!(
            text.contains(
                "· Start check   checked 10 minutes ago by an older bunny: nothing wrong\n"
            ),
            "{text}"
        );
        assert!(!text.contains("didn't run"), "{text}");
        assert!(
            text.contains("in an older format. To refresh them:"),
            "{text}"
        );
        assert!(text.contains("\n                  doas bunny boot-check\n"));
        s.start_check = Some(Coverage::OlderBunny {
            when: None,
            this_start: false,
            problems: 2,
        });
        assert!(!s.all_good(), "what it found still counts");
        let text = s.render();
        assert!(
            text.contains("⚠ Start check   an older bunny's notes (found 2 problems)"),
            "{text}"
        );
        assert!(text.contains("To check this start now:"), "{text}");
        assert!(!text.contains("didn't run"), "{text}");
        s.start_check = Some(Coverage::CantRead);
        let text = s.render();
        assert!(text.contains("can't be read as your user"), "{text}");
        assert!(text.contains("\n                  doas bunny status\n"));
        // Notes that don't parse (the morning review of #506): not "the
        // service didn't run", and never "nothing wrong".
        s.start_check = Some(Coverage::NotNotes);
        let text = s.render();
        assert!(
            text.contains(
                "· Start check   can't tell if this start was checked: its notes are broken\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("(/var/lib/bunny/boot-check.toml is cut short, or was edited.)\n"),
            "{text}"
        );
        assert!(!text.contains("didn't run"), "{text}");
        assert!(!text.contains("nothing wrong"), "{text}");
        assert!(text.contains("\n                  doas bunny boot-check\n"));

        // Every line fits an 80-column console.
        for coverage in [
            Coverage::NotSinceWaking {
                when: Some(NOW - 90_000),
                hook: false,
            },
            Coverage::NotThisStart { ever: true },
            Coverage::NotNotes,
            Coverage::OlderBunny {
                when: Some(NOW - 90_000),
                this_start: true,
                problems: 12,
            },
            Coverage::OlderBunny {
                when: None,
                this_start: false,
                problems: 12,
            },
            Coverage::Checked {
                when: Some(NOW - 7_200),
                problems: 12,
                after_sleep: true,
            },
        ] {
            s.start_check = Some(coverage);
            for line in s.render().lines() {
                assert!(line.chars().count() <= 80, "{line}");
            }
        }
    }

    /// The G16 on December 16: consolefont failed at every start, and the
    /// processor ran the firmware's microcode. Both now show, with what to
    /// do; a clean start says so in one line.
    /// Ctrl+C in the middle of a switch (the fixes-only week, item 6):
    /// status says it didn't finish, how it stopped, and both ways on.
    #[test]
    fn a_switch_stopped_with_ctrl_c_says_so_and_both_ways_on() {
        let mut s = good();
        assert!(!s.render().contains("Unfinished"));
        s.unfinished = Some(crate::unfinished::Unfinished {
            what: crate::unfinished::What::Switch,
            at: "20261117-101500".into(),
            summary: "+ tmux".into(),
            generation: Some("bunny-20261117-101500".into()),
            stopped: Some(crate::unfinished::Why::CtrlC),
        });
        assert!(!s.all_good());
        let text = s.render();
        assert!(
            text.contains("⚠ Unfinished    a switch was stopped with Ctrl+C\n"),
            "{text}"
        );
        assert!(
            text.contains("                It was doing: + tmux\n"),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "\n                  {} bunny switch\n",
                crate::security::admin()
            )),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "\n                  {} bunny rollback\n",
                crate::security::admin()
            )),
            "{text}"
        );
        // The last change that finished is still named as such.
        assert!(text.contains("Last change   a switch"), "{text}");
        assert!(text.contains("need a look"), "{text}");
        for l in text.lines() {
            assert!(l.chars().count() <= 80, "too wide: {l}");
        }
    }

    #[test]
    fn a_switch_still_running_is_not_a_problem() {
        let mut s = good();
        s.unfinished = Some(crate::unfinished::Unfinished {
            what: crate::unfinished::What::Update,
            at: "20261117-101500".into(),
            summary: String::new(),
            generation: None,
            stopped: None,
        });
        s.unfinished_running = true;
        assert!(s.all_good());
        let text = s.render();
        assert!(
            text.contains("· Unfinished    an update is running right now\n"),
            "{text}"
        );
        assert!(text.contains("Wait for it to finish"), "{text}");
    }

    #[test]
    fn gather_reads_the_unfinished_note() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("bunny.toml");
        let s = gather(&config, root.path(), NOW);
        assert_eq!(s.unfinished, None);
        crate::unfinished::start(
            root.path(),
            &crate::unfinished::Unfinished {
                what: crate::unfinished::What::Switch,
                at: "20261117-101500".into(),
                summary: "+ tmux".into(),
                generation: None,
                stopped: None,
            },
        )
        .unwrap();
        let s = gather(&config, root.path(), NOW);
        assert_eq!(s.unfinished.unwrap().summary, "+ tmux");
        // A test root never asks the real system's lock.
        assert!(!s.unfinished_running);
    }

    #[test]
    fn says_what_went_wrong_at_the_last_start() {
        let mut s = good();
        s.last_start = Some(crate::last_start::LastStart::default());
        assert!(s.all_good());
        assert!(s
            .render()
            .contains("✓ Last start    every system service started\n"));
        s.last_start = Some(crate::last_start::LastStart {
            failed: vec!["consolefont".into()],
            user_services: vec![],
            microcode: Some(crate::last_start::Microcode {
                running: 0x11b,
                installed: 0x122,
            }),
            boot_log: Default::default(),
        });
        assert!(!s.all_good());
        let text = s.render();
        assert!(
            text.contains("⚠ Last start    consolefont didn't start, and is not running\n"),
            "{text}"
        );
        assert!(
            text.contains("consolefont: The console font loads before"),
            "{text}"
        );
        assert!(
            text.contains("\n                  doas bunny switch\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "⚠ Microcode     the processor runs 0x11b; 0x122 is installed but didn't load"
            ),
            "{text}"
        );
        assert!(text.contains("Things marked ⚠ or ✗ need a look"));
        // Per-user services alone: information, still in order.
        s.last_start = Some(crate::last_start::LastStart {
            user_services: vec!["user.you".into()],
            ..Default::default()
        });
        assert!(s.all_good());
        let text = s.render();
        assert!(
            text.contains("✓ Last start    every system service started\n"),
            "{text}"
        );
        assert!(
            text.contains("· Your services user.you didn't start (harmless"),
            "{text}"
        );
    }

    /// Part 2: the G16's crash on December 16, kept by the firmware, a
    /// machine check at the next start, and Bluetooth firmware that isn't
    /// installed. Each says what to do, with the command on its own line.
    #[test]
    fn says_what_the_kernel_said_at_the_last_start() {
        use crate::boot_log::{BootLog, Crash, Firmware};
        let mut s = good();
        s.last_start = Some(crate::last_start::LastStart {
            boot_log: BootLog {
                crashes: vec![
                    Crash {
                        kind: "panic",
                        when: Some(NOW - 2 * 3_600),
                        reason: Some(
                            "Kernel panic - not syncing: Timeout: Not all CPUs entered \
                             broadcast exception handler"
                                .into(),
                        ),
                    },
                    Crash {
                        kind: "oops",
                        when: Some(NOW - 9 * 86_400),
                        reason: None,
                    },
                ],
                machine_check: true,
                firmware: vec![
                    Firmware {
                        driver: "bluetooth".into(),
                        file: "intel/ibt-0040-0041.sfi".into(),
                        installed: false,
                        package: "sys-kernel/linux-firmware",
                        have_package: true,
                    },
                    Firmware {
                        driver: "i915".into(),
                        file: "i915/adlp_dmc.bin".into(),
                        installed: true,
                        package: "sys-kernel/linux-firmware",
                        have_package: true,
                    },
                ],
                needs_root: false,
            },
            ..Default::default()
        });
        assert!(!s.all_good());
        let text = s.render();
        assert!(
            text.contains(
                "⚠ Crash         Linux stopped (a kernel panic) 2 hours ago (1 more kept from\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("It said: \"Kernel panic - not syncing"),
            "{text}"
        );
        assert!(text.contains("(a machine check)"), "{text}");
        assert!(
            text.contains(
                "\n                  doas mkdir -p /var/log/pstore\n                  doas sh -c \
                 'mv /sys/fs/pstore/dmesg-* /var/log/pstore/'\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("⚠ Hardware      the processor reported an error"),
            "{text}"
        );
        assert!(
            text.contains("\n                  doas dmesg | grep -i 'hardware error'\n"),
            "{text}"
        );
        assert!(
            text.contains("⚠ Firmware      a file didn't load, and it's not installed:"),
            "{text}"
        );
        assert!(
            text.contains("intel/ibt-0040-0041.sfi (for bluetooth)"),
            "{text}"
        );
        assert!(
            text.contains("\n                  doas bunny update\n"),
            "{text}"
        );
        assert!(
            text.contains("· Firmware      a file was asked for before"),
            "{text}"
        );
        for line in text.lines() {
            assert!(line.chars().count() <= 90, "too wide: {line}");
        }
        // Only the early firmware: information, still in order.
        s.last_start = Some(crate::last_start::LastStart {
            boot_log: BootLog {
                firmware: vec![Firmware {
                    driver: "i915".into(),
                    file: "i915/adlp_dmc.bin".into(),
                    installed: true,
                    package: "sys-kernel/linux-firmware",
                    have_package: true,
                }],
                needs_root: true,
                ..Default::default()
            },
            ..Default::default()
        });
        assert!(s.all_good());
        let text = s.render();
        assert!(
            text.contains("`doas bunny status` also checks for crashes and firmware.\n"),
            "{text}"
        );
        // A missing package says how to add it.
        s.last_start = Some(crate::last_start::LastStart {
            boot_log: BootLog {
                firmware: vec![Firmware {
                    driver: "snd_sof".into(),
                    file: "intel/sof-ipc4/mtl/sof-mtl.ri".into(),
                    installed: false,
                    package: "sys-firmware/sof-firmware",
                    have_package: false,
                }],
                ..Default::default()
            },
            ..Default::default()
        });
        let text = s.render();
        assert!(
            text.contains("It comes with sys-firmware/sof-firmware:"),
            "{text}"
        );
        assert!(
            text.contains("\n                  doas bunny add sys-firmware/sof-firmware\n"),
            "{text}"
        );
    }

    /// The G16, December 17: Secure Boot's "To turn it on" line ran past
    /// the window's edge. Every line of the status fits 80 columns.
    #[test]
    fn the_secure_boot_note_is_wrapped() {
        let mut s = good();
        s.secure_boot = Some(crate::secureboot::State::Uefi {
            on: Some(false),
            setup_mode: Some(true),
            own_keys: None,
        });
        let text = s.render();
        assert!(
            text.contains("· Secure Boot   off; the firmware is in Setup Mode"),
            "{text}"
        );
        assert!(text.contains("To turn it on:"), "{text}");
        assert!(text.contains("`bunny secure-boot enroll`"), "{text}");
        for line in text.lines() {
            assert!(line.chars().count() <= 80, "too wide: {line:?}\n{text}");
        }
    }

    /// Fix 14: with Secure Boot on, a kernel in /boot that isn't signed
    /// with your key won't start. Status says which, and the command that
    /// signs each one.
    #[test]
    fn a_kernel_the_firmware_wont_start_is_a_warning() {
        let admin = crate::security::admin();
        let mut s = good();
        s.secure_boot = Some(crate::secureboot::State::Uefi {
            on: Some(true),
            setup_mode: Some(false),
            own_keys: Some(true),
        });
        assert!(s.all_good());
        assert!(s
            .render()
            .contains("✓ Secure Boot   on, with your own keys"));
        s.not_signed = vec!["vmlinuz-6.18.63-gentoo-dist-bin".into()];
        assert!(!s.all_good());
        let text = s.render();
        assert!(
            text.contains("⚠ Secure Boot   on, but 1 kernel in /boot isn't signed with your key:"),
            "{text}"
        );
        assert!(text.contains("the firmware won't start it"), "{text}");
        assert!(
            text.contains(&format!(
                "\n                  {admin} sbctl sign -s /boot/vmlinuz-6.18.63-gentoo-dist-bin\n"
            )),
            "the command on a line of its own:\n{text}"
        );
        assert!(
            text.contains(&format!("Then `{admin} sbctl verify` lists it as signed.")),
            "{text}"
        );
        assert!(
            !text.contains("✓ Secure Boot"),
            "one Secure Boot line: {text}"
        );
        assert!(text.contains("Things marked ⚠ or ✗ need a look"), "{text}");
        for line in text.lines() {
            assert!(line.chars().count() <= 80, "too wide: {line:?}\n{text}");
        }

        // As your user, with /boot root's only: the ✓ stays, and a line
        // under it says the kernels weren't looked at.
        let unsigned = std::mem::take(&mut s.not_signed);
        s.signing_unchecked = true;
        assert!(s.all_good(), "not a problem, only unchecked");
        let text = s.render();
        assert!(
            text.contains("✓ Secure Boot   on, with your own keys"),
            "{text}"
        );
        assert!(
            text.contains("checked: /boot can only be read as root"),
            "{text}"
        );
        assert!(
            text.contains(&format!("\n                  {admin} bunny status\n")),
            "{text}"
        );
        for line in text.lines() {
            assert!(line.chars().count() <= 80, "too wide: {line:?}\n{text}");
        }
        s.signing_unchecked = false;
        s.not_signed = unsigned;

        s.not_signed.push("vmlinuz-6.18.64-gentoo-dist".into());
        let text = s.render();
        assert!(text.contains("2 kernels in /boot aren't signed"), "{text}");
        assert!(text.contains("To sign them:"), "{text}");
        assert!(text.contains("sbctl sign -s /boot/vmlinuz-6.18.64-gentoo-dist"));
    }

    /// Gathering: only with Secure Boot on and your keys in the firmware,
    /// and only the kernels that aren't signed with your key.
    #[test]
    fn gather_finds_kernels_the_firmware_wont_start() {
        use crate::secureboot::tests::{pe, pe_signed_with, OWN};
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("boot")).unwrap();
        std::fs::write(
            root.join("boot/vmlinuz-6.18.10-gentoo-dist"),
            pe_signed_with(OWN),
        )
        .unwrap();
        std::fs::write(root.join("boot/vmlinuz-6.18.11-gentoo-dist"), pe(0)).unwrap();
        let config = root.join("etc/bunny/bunny.toml");
        // No firmware variables (Secure Boot isn't on): nothing to say.
        assert!(gather(&config, root, NOW).not_signed.is_empty());
        crate::secureboot::tests::firmware_with_your_keys(root);
        let s = gather(&config, root, NOW);
        assert_eq!(s.not_signed, vec!["vmlinuz-6.18.11-gentoo-dist"]);
        std::fs::write(
            root.join("boot/vmlinuz-6.18.11-gentoo-dist"),
            pe_signed_with(OWN),
        )
        .unwrap();
        let s = gather(&config, root, NOW);
        assert!(s.not_signed.is_empty());
        assert!(!s.signing_unchecked);
        // /boot that can't be read: unchecked, not "all signed".
        std::fs::remove_dir_all(root.join("boot")).unwrap();
        let s = gather(&config, root, NOW);
        assert!(s.not_signed.is_empty());
        assert!(s.signing_unchecked);
    }

    /// Limine loads the kernels without asking the firmware, so an unsigned
    /// one starts, and signing it isn't something to ask for. The config
    /// says it's Limine: as your user, /boot can't be read.
    #[test]
    fn with_limine_no_kernel_needs_signing() {
        use crate::secureboot::tests::{firmware_with_your_keys, pe};
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        firmware_with_your_keys(root);
        std::fs::create_dir_all(root.join("boot")).unwrap();
        std::fs::write(root.join("boot/vmlinuz-6.18.11-gentoo-dist"), pe(0)).unwrap();
        let config = root.join("bunny.toml");
        std::fs::write(&config, "[boot]\nloader = \"limine\"\n").unwrap();

        let s = gather(&config, root, NOW);
        assert!(s.limine);
        assert!(s.not_signed.is_empty());
        let text = s.render();
        assert!(!text.contains("sbctl sign"), "{text}");
        assert!(
            text.contains("✓ Secure Boot   on, with your own keys"),
            "{text}"
        );
        assert!(text.contains("checks only Limine itself"), "{text}");
        fits(&text);

        // As your user, /boot can't be read. There's nothing to look at in
        // it, so status doesn't ask for root because of the kernels.
        std::fs::remove_dir_all(root.join("boot")).unwrap();
        let s = gather(&config, root, NOW);
        assert!(!s.signing_unchecked);

        // The same computer with GRUB: the kernel is still a problem, even
        // with a menu of Limine's left in /boot.
        std::fs::create_dir_all(root.join("boot/limine")).unwrap();
        std::fs::write(root.join("boot/limine/limine.conf"), "").unwrap();
        std::fs::write(root.join("boot/vmlinuz-6.18.11-gentoo-dist"), pe(0)).unwrap();
        std::fs::write(&config, "[boot]\nloader = \"grub\"\n").unwrap();
        let s = gather(&config, root, NOW);
        assert_eq!(s.not_signed, vec!["vmlinuz-6.18.11-gentoo-dist"]);
        // No config at all: Limine's own menu says which it is.
        std::fs::remove_file(&config).unwrap();
        assert!(gather(&config, root, NOW).limine);
    }

    /// With Limine and Secure Boot on, Limine is the one file the firmware
    /// checks: a copy that isn't signed with your key is a warning.
    #[test]
    fn an_unsigned_limine_is_a_warning() {
        use crate::secureboot::tests::{firmware_with_your_keys, pe, pe_signed_with, OTHER, OWN};
        let limine = |mut program: Vec<u8>| {
            program.extend_from_slice(b"No volume contained a Limine configuration file");
            program
        };
        let admin = crate::security::admin();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let main = root.join("boot/EFI/limine/BOOTX64.EFI");
        let fallback = root.join("boot/EFI/BOOT/BOOTX64.EFI");
        std::fs::create_dir_all(main.parent().unwrap()).unwrap();
        std::fs::create_dir_all(fallback.parent().unwrap()).unwrap();
        std::fs::write(&main, limine(pe_signed_with(OWN))).unwrap();
        std::fs::write(&fallback, limine(pe(0))).unwrap();
        let config = root.join("bunny.toml");
        std::fs::write(&config, "[boot]\nloader = \"limine\"\n").unwrap();

        // Secure Boot isn't on: nothing to say.
        assert!(gather(&config, root, NOW).not_signed.is_empty());

        firmware_with_your_keys(root);
        let s = gather(&config, root, NOW);
        assert_eq!(s.not_signed, ["EFI/BOOT/BOOTX64.EFI"]);
        assert!(!s.all_good());
        let text = s.render();
        assert!(
            flat(&text).contains(
                "⚠ Secure Boot on, but 1 copy of Limine in /boot isn't signed with your key: \
                 EFI/BOOT/BOOTX64.EFI"
            ),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "\n                  {admin} sbctl sign -s /boot/EFI/BOOT/BOOTX64.EFI\n"
            )),
            "{text}"
        );
        assert!(!text.contains("✓ Secure Boot"), "{text}");
        assert!(!text.contains("kernel installed by plain emerge"), "{text}");
        fits(&text);

        // Signed by someone else counts as not signed; both are named.
        std::fs::write(&main, limine(pe_signed_with(OTHER))).unwrap();
        let s = gather(&config, root, NOW);
        assert_eq!(
            s.not_signed,
            ["EFI/limine/BOOTX64.EFI", "EFI/BOOT/BOOTX64.EFI"]
        );
        assert!(flat(&s.render()).contains("2 copies of Limine in /boot aren't signed"));
        fits(&s.render());

        // Another program in the fallback place isn't Bunny's to judge.
        std::fs::write(&main, limine(pe_signed_with(OWN))).unwrap();
        std::fs::write(&fallback, pe(0)).unwrap();
        let s = gather(&config, root, NOW);
        assert!(s.not_signed.is_empty() && !s.signing_unchecked);

        // A copy that can't be read (here a folder): unchecked, not signed.
        std::fs::remove_file(&main).unwrap();
        std::fs::create_dir(&main).unwrap();
        let s = gather(&config, root, NOW);
        assert!(s.not_signed.is_empty() && s.signing_unchecked);
        let text = s.render();
        assert!(
            flat(&text).contains("Whether Limine itself is signed with your key wasn't checked"),
            "{text}"
        );
        fits(&text);
    }

    #[test]
    fn a_new_kernel_says_to_restart() {
        let mut s = good();
        assert!(s.all_good());
        s.restart = vec![crate::restart::Reason::Kernel {
            running: "6.18.67-gentoo-dist".into(),
            newest: "6.18.68-gentoo-dist".into(),
        }];
        let text = s.render();
        // Wider than the window on one line: the sentence wraps under its
        // ⚠, and the command has a line of its own.
        assert!(
            text.contains(
                "                ⚠ Restart to use the new kernel (6.18.68-gentoo-dist; this one\n"
            ),
            "{text}"
        );
        assert!(
            flat(&text).contains(
                "⚠ Restart to use the new kernel (6.18.68-gentoo-dist; this one is \
                 6.18.67-gentoo-dist):"
            ),
            "{text}"
        );
        let command = format!("{} reboot", crate::security::admin());
        assert!(text.lines().any(|l| l.trim() == command), "{text}");
        fits(&text);
        assert!(!s.all_good());
    }

    #[test]
    fn finds_repositories_added_outside_bunny() {
        let root = tempfile::tempdir().unwrap();
        let conf = root.path().join("etc/portage/repos.conf");
        std::fs::create_dir_all(&conf).unwrap();
        std::fs::write(
            conf.join("gentoo.conf"),
            "[DEFAULT]\nmain-repo = gentoo\n\n[gentoo]\nlocation = /var/db/repos/gentoo\n",
        )
        .unwrap();
        std::fs::write(
            conf.join("bunny-guru.conf"),
            "[guru]\nlocation = /var/db/repos/guru\n",
        )
        .unwrap();
        std::fs::write(
            conf.join("eselect-repo.conf"),
            "[guru]\nlocation = x\n\n[hyproverlay]\nlocation = y\n",
        )
        .unwrap();
        assert_eq!(
            repositories_outside(root.path(), &["guru".to_string()]),
            ["hyproverlay"]
        );
        assert_eq!(
            repositories_outside(root.path(), &[]),
            ["guru", "hyproverlay"]
        );
        let mut s = good();
        s.outside_repositories = vec!["hyproverlay".into()];
        let text = s.render();
        assert!(
            text.contains("not in your config: hyproverlay (added outside bunny)"),
            "{text}"
        );
        assert!(
            text.contains("To keep it:\n                  bunny repo add hyproverlay\n"),
            "{text}"
        );
        assert!(s.all_good());
    }

    #[test]
    fn lists_flatpak_apps_installed_outside_the_config() {
        use crate::flatpak::{Origin, Outside};
        let mut s = good();
        s.outside_flatpaks = vec![
            Outside {
                app: "org.gnome.Calculator".into(),
                origin: Origin::Source,
            },
            Outside {
                app: "org.test.Bundled".into(),
                origin: Origin::Bundle {
                    remote: "bundled-origin".into(),
                },
            },
            Outside {
                app: "com.github.tchx84.Flatseal".into(),
                origin: Origin::Source,
            },
        ];
        let text = s.render();
        assert!(
            text.contains("· Flatpak       3 apps not in your config (installed outside bunny)"),
            "{text}"
        );
        assert!(
            text.contains("From flathub: org.gnome.Calculator, com.github.tchx84.Flatseal"),
            "{text}"
        );
        // One command keeps them all, on lines of its own: too wide for
        // one line, it goes on after a ` \`, so it still pastes whole.
        assert!(
            text.contains(
                "To keep them in your config:\n                  bunny add --flatpak \
                 org.gnome.Calculator \\\n                    com.github.tchx84.Flatseal\n"
            ),
            "{text}"
        );
        let flat = flat(&text);
        assert!(
            flat.contains("org.test.Bundled was installed from a file. It won't update unless"),
            "{text}"
        );
        fits(&text);
        // Information, not a problem.
        assert!(s.all_good());
        assert!(text.contains("Everything is in order."));

        // Only a bundle: no command to keep it.
        s.outside_flatpaks.retain(|o| o.app == "org.test.Bundled");
        let text = s.render();
        assert!(text.contains("1 app not in your config"), "{text}");
        assert!(!text.contains("bunny add --flatpak"), "{text}");
    }

    #[test]
    fn gather_finds_flatpak_apps_outside_the_config() {
        let root = tempfile::tempdir().unwrap();
        let flatpak = root.path().join("var/lib/flatpak");
        let deployment = flatpak.join("app/org.gnome.Calculator/x86_64/stable/abc");
        std::fs::create_dir_all(&deployment).unwrap();
        std::fs::write(deployment.join("deploy"), b"flathub\0abc\0").unwrap();
        std::os::unix::fs::symlink("abc", deployment.parent().unwrap().join("active")).unwrap();
        std::os::unix::fs::symlink(
            "x86_64/stable",
            flatpak.join("app/org.gnome.Calculator/current"),
        )
        .unwrap();
        std::fs::create_dir_all(flatpak.join("repo")).unwrap();
        std::fs::write(
            flatpak.join("repo/config"),
            "[remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\n",
        )
        .unwrap();
        let config = root.path().join("bunny.toml");
        std::fs::write(&config, "packages = []\n").unwrap();
        let s = gather(&config, root.path(), NOW);
        assert_eq!(s.outside_flatpaks.len(), 1, "{:#?}", s.outside_flatpaks);
        assert_eq!(s.outside_flatpaks[0].app, "org.gnome.Calculator");
        assert_eq!(s.outside_flatpaks[0].origin, crate::flatpak::Origin::Source);

        // Listed: not outside any more.
        std::fs::write(
            &config,
            "packages = []\n\n[flatpak]\napps = [\"org.gnome.Calculator\"]\n",
        )
        .unwrap();
        assert!(gather(&config, root.path(), NOW)
            .outside_flatpaks
            .is_empty());
    }

    #[test]
    fn stamps_parse_to_the_right_time() {
        assert_eq!(parse_stamp("19700101-000000"), Some(0));
        assert_eq!(parse_stamp("20000301-000000"), Some(951_868_800));
        assert_eq!(parse_stamp("20261117-091500"), Some(1_794_906_900));
        assert_eq!(parse_stamp("garbage"), None);
    }

    #[test]
    fn ages_read_naturally() {
        assert_eq!(ago(10), "just now");
        assert_eq!(ago(60), "1 minute ago");
        assert_eq!(ago(3 * 3_600 + 5), "3 hours ago");
        assert_eq!(ago(86_400), "1 day ago");
        assert_eq!(ago(9 * 86_400), "9 days ago");
    }

    #[test]
    fn an_update_is_named_as_an_update() {
        // Seen on a laptop, December 17: after `bunny update`, the last
        // change read "a switch".
        let mut s = good();
        s.last.as_mut().unwrap().update = true;
        let local = rollback::local_time("bunny-20261117-091500").unwrap();
        let text = s.render();
        assert!(
            text.contains(&format!("Last change   an update, {local} (1 day ago)")),
            "{text}"
        );
        assert!(!text.contains("a switch"), "{text}");
    }

    #[test]
    fn packages_built_with_other_flags_are_named_but_not_a_problem() {
        let mut s = good();
        s.lock_state = LockState::OtherFlags {
            packages: 812,
            other: 3,
        };
        assert!(s.all_good());
        let text = s.render();
        assert!(
            text.contains("✓ Versions      all 812 packages match bunny.lock\n"),
            "{text}"
        );
        assert!(text.contains("3 were built with other USE flags"), "{text}");
        assert!(text.lines().all(|l| l.chars().count() <= 80), "{text}");
        s.lock_state = LockState::OtherFlags {
            packages: 812,
            other: 1,
        };
        assert!(s.render().contains("One was built with other USE flags"));
    }

    #[test]
    fn a_healthy_system_says_so() {
        let s = good();
        assert!(s.all_good());
        let text = s.render();
        assert!(text.contains("✓ Config        the system matches your config"));
        assert!(text.contains("all 812 packages match bunny.lock"));
        // Local time, like the boot menu, never UTC.
        let local = rollback::local_time("bunny-20261117-091500").unwrap();
        assert!(
            text.contains(&format!("a switch, {local} (1 day ago)")),
            "{text}"
        );
        assert!(!text.contains("UTC"), "{text}");
        assert!(text.contains("1 generation saved"));
        assert!(text.contains("package list from 2 days ago"));
        assert!(text.ends_with("Everything is in order.\n"));
    }

    #[test]
    fn unapplied_changes_point_to_switch() {
        let mut s = good();
        s.config_state = ConfigState::Differs {
            count: 2,
            summary: "+ mpv, start sshd".into(),
        };
        assert!(!s.all_good());
        let text = s.render();
        assert!(text.contains("⚠ Config        2 changes not applied yet: + mpv, start sshd"));
        assert!(text.contains("`bunny diff` shows them side by side"));
    }

    #[test]
    fn services_enabled_by_hand_are_mentioned() {
        let mut s = good();
        s.extra_services = vec!["tlp".into()];
        assert!(!s.all_good());
        let text = s.render();
        assert!(text.contains("⚠ Config        your packages match, but services"));
        assert!(!text.contains("Everything is in order"));
        assert!(text.contains("Also starting at boot, not in your config: tlp"));
        // The lines to write, not only the name of the list.
        assert!(
            text.contains(
                "To keep it, add these lines at the top of bunny.toml:\n                  \
                 services = [\n                      \"tlp\",\n                  ]\n                \
                 Or turn it off with rc-update.\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_stale_tree_suggests_updating() {
        let mut s = good();
        s.tree_synced = Some(NOW - 12 * 86_400);
        let text = s.render();
        assert!(
            text.contains("⚠ Updates       package list from 12 days ago\n"),
            "{text}"
        );
        assert!(
            text.contains("There may be security fixes waiting. To get them:\n"),
            "{text}"
        );
        let command = format!("{} bunny update", crate::security::admin());
        assert!(text.lines().any(|l| l.trim() == command), "{text}");
        fits(&text);
        assert!(!s.all_good());
    }

    #[test]
    fn rollbacks_name_the_generation_and_the_reboot() {
        let mut s = good();
        s.last = Some(notes::State {
            last: notes::Kind::Rollback,
            at: "20261117-100000".into(),
            to: Some("bunny-20261117-091500".into()),
            update: false,
        });
        s.last_to_number = Some(1);
        s.reboot_pending = true;
        let text = s.render();
        assert!(text.contains("rolled back to generation 1"));
        assert!(
            text.contains("                ⚠ Restart to finish the rollback:\n"),
            "{text}"
        );
        let command = format!("{} reboot", crate::security::admin());
        assert!(text.lines().any(|l| l.trim() == command), "{text}");
    }

    #[test]
    fn missing_pieces_say_what_to_do() {
        let mut s = good();
        s.config_state = ConfigState::Missing;
        s.lock_state = LockState::Missing;
        s.generations = None;
        s.last = None;
        s.tree_synced = None;
        let text = s.render();
        assert!(text.contains(&format!(
            "{} bunny import -o /etc/bunny/bunny.toml",
            crate::security::admin()
        )));
        assert!(text.contains("no bunny.lock yet"));
        assert!(text.contains("Undo          not available"));
        assert!(text.contains("Last change   none yet (bunny hasn't changed anything"));
        assert!(text.contains("never synced"));
    }

    #[test]
    fn gather_reads_a_fake_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".snapshots/bunny-20261117-091500")).unwrap();
        std::fs::create_dir_all(root.join("var/db/repos/gentoo/metadata")).unwrap();
        std::fs::write(
            root.join("var/db/repos/gentoo/metadata/timestamp.chk"),
            "Tue, 17 Nov 2026 06:45:00 +0000\n",
        )
        .unwrap();
        let s = gather(&root.join("etc/bunny/bunny.toml"), root, NOW);
        assert_eq!(s.config_state, ConfigState::Missing);
        assert_eq!(s.lock_state, LockState::Missing);
        assert_eq!(s.generations.as_ref().map(Vec::len), Some(1));
        assert!(s.tree_synced.is_some());
        assert!(!s.reboot_pending);
    }

    #[test]
    fn security_advisories_need_an_update() {
        let s = good();
        assert!(s
            .render()
            .contains("✓ Security      no Gentoo security advisories affect this system"));
        let mut s = good();
        s.security = Some(crate::glsa::Check::Done(vec![crate::glsa::Advisory {
            id: "202501-03".into(),
            title: "OpenSSL: Multiple vulnerabilities".into(),
            packages: vec!["dev-libs/openssl".into()],
        }]));
        assert!(!s.all_good());
        let text = s.render();
        assert!(
            text.contains("⚠ Security      1 Gentoo security advisory affects this system"),
            "{text}"
        );
        assert!(text.contains("202501-03  OpenSSL: Multiple vulnerabilities"));
        assert!(text.contains("To get the fixes:\n"), "{text}");
        assert!(text.contains("To read the advisory in full:\n"), "{text}");
        assert!(
            text.lines()
                .any(|l| l.trim() == "glsa-check --dump 202501-03"),
            "{text}"
        );
        fits(&text);
    }

    #[test]
    fn missing_glsa_check_is_a_suggestion_not_a_problem() {
        let mut s = good();
        s.security = Some(crate::glsa::Check::NotInstalled);
        assert!(s.all_good());
        assert!(s.render().contains("bunny add app-portage/gentoolkit"));
        s.security = None;
        assert!(!s.render().contains("Security"));
    }

    #[test]
    fn says_when_the_kernel_wasnt_checked() {
        let mut s = good();
        s.kernels_unchecked = true;
        let text = s.render();
        let admin = crate::security::admin();
        assert!(
            text.contains("· Kernel        not checked, because /boot can only be read as root"),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "To check it too, run with {admin}: {admin} bunny status"
            )),
            "{text}"
        );
        // Not a problem in itself, like a security check that couldn't run.
        assert!(s.all_good());

        // Under a Kernel line that's already there, not a second one.
        s.boot_undo = Some(crate::finish_undo::Record {
            to: "bunny-20261117-091500".into(),
            at: "20261118-080000".into(),
            kernels_before: vec!["6.12.60-gentoo-dist".into()],
            kernels_after: vec!["6.12.58-gentoo-dist".into()],
            menu_only: false,
            not_kept: None,
            problem: None,
        });
        let text = s.render();
        assert_eq!(text.matches("Kernel").count(), 1, "{text}");
        assert!(text.contains("Its drivers weren't checked"), "{text}");
        assert!(text.contains(&format!("{admin} bunny status")), "{text}");

        // An unfinished undo already says what to do; nothing more.
        s.boot_undo = None;
        s.boot_undo_waiting = Some("bunny-20261117-091500".into());
        let text = s.render();
        assert!(
            !text.contains("not checked") && !text.contains("weren't checked"),
            "{text}"
        );
    }

    #[test]
    fn the_kernel_check_is_skipped_only_when_boot_is_root_only() {
        let root = tempfile::tempdir().unwrap();
        for f in [
            "boot/vmlinuz-6.18.63-gentoo-dist-bin",
            "boot/initramfs-6.18.63-gentoo-dist-bin.img",
        ] {
            std::fs::create_dir_all(root.path().join(f).parent().unwrap()).unwrap();
            std::fs::write(root.path().join(f), "").unwrap();
        }
        // No /lib/modules for it: a kernel without drivers.
        assert_eq!(
            kernel_check(root.path(), true, false),
            (vec!["6.18.63-gentoo-dist-bin".to_string()], false)
        );
        assert_eq!(kernel_check(root.path(), true, true), (vec![], true));
        // /boot on the root filesystem: nothing to check, nothing skipped.
        assert_eq!(kernel_check(root.path(), false, true), (vec![], false));
    }

    #[test]
    fn a_kernel_without_drivers_is_pointed_out() {
        let mut s = good();
        s.kernels_without_drivers = vec!["6.12.60-gentoo-dist".into()];
        let text = s.render();
        assert!(!s.all_good());
        assert!(text.contains("⚠ Kernel"), "{text}");
        assert!(text.contains("6.12.60-gentoo-dist"), "{text}");
        assert!(text.contains("Advanced options"), "{text}");
    }

    #[test]
    fn says_what_was_done_after_an_undo_from_the_boot_menu() {
        let mut s = good();
        s.boot_undo = Some(crate::finish_undo::Record {
            to: "bunny-20261117-091500".into(),
            at: "20261118-080000".into(),
            kernels_before: vec!["6.12.60-gentoo-dist".into()],
            kernels_after: vec!["6.12.58-gentoo-dist".into()],
            menu_only: false,
            not_kept: None,
            problem: None,
        });
        let text = s.render();
        assert!(s.all_good(), "{text}");
        assert!(
            text.contains(
                "✓ Kernel        /boot has kernel 6.12.58-gentoo-dist again, put back after the\n\
                 \x20               undo from the boot menu\n"
            ),
            "{text}"
        );
        assert!(text.contains("(it had 6.12.60-gentoo-dist"), "{text}");
    }

    /// Every line of `text` fits an 80-column console, and every row's
    /// text starts in the same column (see [`lines_up`]).
    fn fits(text: &str) {
        for l in text.lines() {
            assert!(
                l.chars().count() <= 80,
                "{} columns: {l}\n{text}",
                l.chars().count()
            );
        }
        lines_up(text);
    }

    /// Every label `bunny status` can show. A new label goes here too, so
    /// the tests check that it fits the label column (fixes-only week 21).
    const LABELS: &[&str] = &[
        "Config",
        "Versions",
        "Last change",
        "Unfinished",
        "Undo",
        "Updates",
        "Security",
        "Kernel",
        "Last start",
        "Your services",
        "Crash",
        "Hardware",
        "Firmware",
        "Microcode",
        "Start check",
        "Repositories",
        "Flatpak",
        "bunny",
        "Secure Boot",
        "File versions",
        "Backup",
    ];

    /// Every row of `text` (a line starting with a mark: ✓ ⚠ ✗ ·) has a
    /// label from [`LABELS`], and its text starts in column
    /// [`TEXT_COLUMN`], after at least one space.
    fn lines_up(text: &str) {
        for l in text.lines() {
            let chars: Vec<char> = l.chars().collect();
            let is_row = chars.len() > 2 && "✓⚠✗·".contains(chars[0]) && chars[1] == ' ';
            if !is_row {
                continue;
            }
            assert!(
                chars.len() > TEXT_COLUMN,
                "a row with no text after its label: {l}\n{text}"
            );
            let label: String = chars[2..TEXT_COLUMN].iter().collect();
            let label = label.trim_end();
            assert!(
                LABELS.contains(&label),
                "a label that isn't in LABELS, or that runs into its text: {l}\n{text}"
            );
            assert!(
                chars[TEXT_COLUMN - 1] == ' ' && chars[TEXT_COLUMN] != ' ',
                "this row's text doesn't start in column {TEXT_COLUMN}: {l}\n{text}"
            );
        }
    }

    /// Fixes-only week 21: a label as wide as the label column pushed its
    /// row's text a column further than every other row's. Every label
    /// leaves at least one space, and the rows of a healthy system and of
    /// one with a problem on every line all start their text in one column.
    #[test]
    fn every_row_lines_up() {
        for label in LABELS {
            assert!(
                label.chars().count() < LABEL_WIDTH,
                "\"{label}\" needs a wider label column than {LABEL_WIDTH}"
            );
        }
        let healthy = good().render();
        lines_up(&healthy);
        assert!(
            healthy.contains("✓ Config        the system matches"),
            "{healthy}"
        );

        let mut s = good();
        s.last_start = Some(crate::last_start::LastStart {
            failed: vec!["NetworkManager".into()],
            user_services: vec!["user.you".into()],
            microcode: None,
            boot_log: Default::default(),
        });
        let text = s.render();
        lines_up(&text);
        // The longest label and a short one: their text starts in one column.
        let text_column = |start: &str| {
            let row = text.lines().find(|l| l.starts_with(start)).unwrap();
            let after_label = &row[start.len()..];
            let spaces = after_label.len() - after_label.trim_start().len();
            start.chars().count() + spaces
        };
        assert_eq!(text_column("· Your services"), TEXT_COLUMN, "{text}");
        assert_eq!(text_column("✓ Config"), TEXT_COLUMN, "{text}");
    }

    /// `text` with every run of spaces and line breaks made one space, to
    /// look for a sentence wherever it was wrapped.
    fn flat(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The Kernel lines, in every form, fit an 80-column console, and the
    /// command to finish an undo stays whole on its own line.
    #[test]
    fn the_kernel_lines_fit_80_columns() {
        let record = |before: &[&str], after: &[&str]| crate::finish_undo::Record {
            to: "bunny-20261117-091500".into(),
            at: "20261118-080000".into(),
            kernels_before: before.iter().map(|k| k.to_string()).collect(),
            kernels_after: after.iter().map(|k| k.to_string()).collect(),
            menu_only: false,
            not_kept: None,
            problem: None,
        };
        let long = ["6.18.62-gentoo-dist-bin", "6.18.63-gentoo-dist-bin"];
        let mut s = good();
        for (before, after) in [
            (&["6.12.60-gentoo-dist"][..], &["6.12.58-gentoo-dist"][..]),
            (&["6.12.58-gentoo-dist"][..], &["6.12.58-gentoo-dist"][..]),
            (&["6.18.64-gentoo-dist-bin", "9.9.9-test"][..], &long[..]),
            (&long[..], &long[..]),
        ] {
            s.boot_undo = Some(record(before, after));
            let text = s.render();
            fits(&text);
            assert!(
                flat(&text).contains("after the undo from the boot menu"),
                "{text}"
            );
        }
        let mut not_kept = record(&["6.12.60-gentoo-dist"], &["6.12.58-gentoo-dist"]);
        not_kept.not_kept =
            Some("there wasn't room on /boot: 120 MB needed, 90 MB free".to_string());
        s.boot_undo = Some(not_kept);
        let text = s.render();
        fits(&text);
        assert!(flat(&text).contains("120 MB needed"), "{text}");
        let mut problem = record(&["6.12.60-gentoo-dist"], &["6.12.60-gentoo-dist"]);
        problem.problem = Some("couldn't copy the kernel back to /boot (no space left)".into());
        s.boot_undo = Some(problem);
        let text = s.render();
        fits(&text);
        let command = format!("{} bunny finish-undo", crate::security::admin());
        assert!(text.lines().any(|l| l.trim() == command), "{text}");
        s.boot_undo = None;
        s.boot_undo_waiting = Some("bunny-20261117-091500".into());
        fits(&s.render());
    }

    /// Roadmap, fixes-only week 3: every line of `bunny status` fits an
    /// 80-column console, with everything it can say showing at once and
    /// long, real-looking names (December 17, a VM test found the Updates,
    /// Security and Flatpak lines past the edge). Commands stay whole on
    /// lines of their own, so they can be copied.
    #[test]
    fn every_status_line_fits_80_columns() {
        use crate::boot_log::{BootLog, Crash, Firmware};
        use crate::flatpak::{Origin, Outside};
        let copy = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(copy.path().join("usr/local/bin")).unwrap();
        std::fs::write(copy.path().join(crate::bunny_copy::COPY), "old").unwrap();
        let advisory = |id: &str, title: &str| crate::glsa::Advisory {
            id: id.into(),
            title: title.into(),
            packages: vec![],
        };
        let mut s = good();
        s.config_state = ConfigState::Differs {
            count: 7,
            summary: "+ app-misc/tree, + media-video/obs-studio, tidier boot menu, console \
                      font, and 3 more"
                .into(),
        };
        s.extra_services = vec![
            "bluetooth".into(),
            "cups".into(),
            "power-profiles-daemon".into(),
            "tailscale".into(),
        ];
        s.lock_state = LockState::Differs(12);
        s.last = Some(notes::State {
            last: notes::Kind::Rollback,
            at: "20261117-100000".into(),
            to: Some("bunny-20261117-091500".into()),
            update: false,
        });
        s.last_to_number = Some(14);
        s.reboot_pending = true;
        s.restart = vec![
            crate::restart::Reason::Kernel {
                running: "6.18.67-gentoo-dist-bin".into(),
                newest: "6.18.68-gentoo-dist-bin".into(),
            },
            crate::restart::Reason::Nvidia {
                loaded: "580.105.08".into(),
                installed: "580.119.02".into(),
            },
        ];
        s.kernels_without_drivers = vec!["6.18.68-gentoo-dist-bin".into()];
        s.tree_synced = Some(NOW - 31 * 86_400);
        s.security = Some(crate::glsa::Check::Done(vec![
            advisory(
                "202512-14",
                "Mozilla Firefox, Mozilla Thunderbird: Multiple Vulnerabilities",
            ),
            advisory("202512-02", "OpenSSL: Multiple vulnerabilities"),
            advisory(
                "202511-30",
                "GStreamer, GStreamer Plugins: Multiple Vulnerabilities",
            ),
            advisory("202511-11", "glibc: Multiple Vulnerabilities"),
            advisory("202510-07", "WebKitGTK+: Multiple Vulnerabilities"),
            advisory("202510-01", "curl: Multiple Vulnerabilities"),
        ]));
        s.last_start = Some(crate::last_start::LastStart {
            failed: vec![
                "consolefont".into(),
                "NetworkManager".into(),
                "bluetooth".into(),
                "tailscale".into(),
            ],
            user_services: vec!["user.you".into()],
            microcode: Some(crate::last_start::Microcode {
                running: 0x4119,
                installed: 0x4128,
            }),
            boot_log: BootLog {
                crashes: vec![Crash {
                    kind: "panic",
                    when: Some(NOW - 2 * 3_600),
                    reason: Some(
                        "Kernel panic - not syncing: Timeout: Not all CPUs entered \
                         broadcast exception handler"
                            .into(),
                    ),
                }],
                machine_check: true,
                firmware: vec![Firmware {
                    driver: "bluetooth".into(),
                    file: "intel/ibt-0040-0041.sfi".into(),
                    installed: false,
                    package: "sys-kernel/linux-firmware",
                    have_package: true,
                }],
                needs_root: true,
            },
        });
        s.bunny_unpackaged = crate::bunny_copy::status_note(copy.path());
        s.outside_repositories = vec!["hyproverlay".into(), "steam-overlay".into()];
        s.outside_flatpaks = [
            "org.gnome.Calculator",
            "com.github.tchx84.Flatseal",
            "io.github.flattool.Warehouse",
            "com.valvesoftware.Steam",
        ]
        .iter()
        .map(|app| Outside {
            app: app.to_string(),
            origin: Origin::Source,
        })
        .collect();
        s.secure_boot = Some(crate::secureboot::State::Uefi {
            on: Some(false),
            setup_mode: Some(true),
            own_keys: None,
        });
        let text = s.render();
        fits(&text);
        let admin = crate::security::admin();
        // Each command whole, on a line of its own.
        for command in [
            format!("{admin} bunny update"),
            "glsa-check --dump 202512-14".to_string(),
            format!("{admin} bunny add app-admin/bunny-bin"),
            "bunny repo add hyproverlay".to_string(),
            format!("{admin} reboot"),
        ] {
            assert!(
                text.lines().any(|l| l.trim() == command),
                "{command}\n{text}"
            );
        }
        // The Flatpak command goes on over lines ending in ` \`.
        let flatpak: Vec<&str> = text
            .lines()
            .skip_while(|l| !l.contains("bunny add --flatpak"))
            .take_while(|l| l.ends_with(" \\") || l.contains("com.valvesoftware.Steam"))
            .collect();
        assert!(flatpak.len() >= 2, "{text}");
        // One restart command for the three reminders.
        let reboot = format!("{admin} reboot");
        assert_eq!(
            text.lines().filter(|l| l.trim() == reboot).count(),
            1,
            "{text}"
        );
        assert!(
            flatpak
                .last()
                .unwrap()
                .trim_end()
                .ends_with("com.valvesoftware.Steam"),
            "{text}"
        );
        // Nothing lost in the wrapping.
        let flat = flat(&text);
        for words in [
            "Also starting at boot, not in your config: bluetooth, cups, \
             power-profiles-daemon, tailscale",
            "Mozilla Firefox, Mozilla Thunderbird: Multiple Vulnerabilities",
            "There may be security fixes waiting.",
            "⚠ Restart to finish the rollback. ⚠ Restart to use the new kernel",
            "Restart to use the new NVIDIA driver (580.119.02; 580.105.08 is still loaded):",
            "hold Esc while starting and pick another kernel under \"Advanced options\".",
            "The switch this starts installs the package and removes the old copy",
        ] {
            assert!(flat.contains(words), "{words}\n{text}");
        }

        // And the other forms of the first lines.
        for (config, lock) in [
            (ConfigState::Missing, LockState::Missing),
            (ConfigState::Problems(3), LockState::Unreadable),
            (ConfigState::Unreadable, LockState::NewPackages(40)),
        ] {
            s.config_state = config;
            s.lock_state = lock;
            s.tree_synced = None;
            s.security = Some(crate::glsa::Check::NotInstalled);
            s.generations = None;
            fits(&s.render());
        }
        s.config = "/etc/bunny/bunny.toml".into();
        s.config_state = ConfigState::Missing;
        let text = s.render();
        assert!(
            text.lines()
                .any(|l| l.trim() == format!("{admin} bunny import -o /etc/bunny/bunny.toml")),
            "{text}"
        );
    }

    /// A command too wide for the window goes on over more lines, each
    /// ending in ` \`, never inside quotes; a short one stays as it is.
    #[test]
    fn commands_go_on_over_lines_that_paste_as_one() {
        assert_eq!(
            command_lines("doas bunny update"),
            "                  doas bunny update\n"
        );
        let long = "bunny add --flatpak org.gnome.Calculator com.github.tchx84.Flatseal \
                    io.github.flattool.Warehouse";
        let lines = command_lines(long);
        assert_eq!(
            lines,
            "                  bunny add --flatpak org.gnome.Calculator \\\n\
             \x20                   com.github.tchx84.Flatseal io.github.flattool.Warehouse\n"
        );
        fits(&lines);
        // What the shell reads: the same command.
        let joined = lines.replace(" \\\n", " ");
        assert_eq!(
            joined.split_whitespace().collect::<Vec<_>>().join(" "),
            long
        );
        // A quoted part stays together.
        let quoted = command_lines(
            "doas sh -c 'mv /sys/fs/pstore/dmesg-* /var/log/pstore/ && echo the crash records \
             were moved'",
        );
        assert!(
            quoted.contains("'mv /sys/fs/pstore/dmesg-* /var/log/pstore/ && echo the crash"),
            "{quoted}"
        );
    }

    #[test]
    fn names_only_the_kernels_that_were_removed() {
        // The laptop VM test: the version undone had the same kernel plus a
        // test one; only the test one was taken out.
        let mut s = good();
        s.boot_undo = Some(crate::finish_undo::Record {
            to: "bunny-20261117-091500".into(),
            at: "20261118-080000".into(),
            kernels_before: vec!["6.18.63-gentoo-dist-bin".into(), "9.9.9-test".into()],
            kernels_after: vec!["6.18.63-gentoo-dist-bin".into()],
            menu_only: false,
            not_kept: None,
            problem: None,
        });
        let text = s.render();
        assert!(
            text.contains("(it had 9.9.9-test from the version you went back from)"),
            "{text}"
        );
        assert_eq!(text.matches("6.18.63-gentoo-dist-bin").count(), 1, "{text}");

        // Two taken out, one kept.
        s.boot_undo.as_mut().unwrap().kernels_before = vec![
            "6.18.63-gentoo-dist-bin".into(),
            "6.18.64-gentoo-dist-bin".into(),
            "9.9.9-test".into(),
        ];
        let text = s.render();
        assert!(
            flat(&text).contains("(it had 6.18.64-gentoo-dist-bin, 9.9.9-test from the version"),
            "{text}"
        );

        // Nothing taken out, only one added: no "(it had …)" line.
        let record = s.boot_undo.as_mut().unwrap();
        record.kernels_before = vec!["6.18.63-gentoo-dist-bin".into()];
        record.kernels_after = vec![
            "6.18.62-gentoo-dist-bin".into(),
            "6.18.63-gentoo-dist-bin".into(),
        ];
        let text = s.render();
        assert!(
            flat(&text).contains(
                "/boot has kernel 6.18.62-gentoo-dist-bin, 6.18.63-gentoo-dist-bin again"
            ),
            "{text}"
        );
        assert!(!text.contains("(it had"), "{text}");
    }

    #[test]
    fn an_unfinished_undo_from_the_boot_menu_is_a_warning() {
        let mut s = good();
        s.boot_undo_waiting = Some("bunny-20261117-091500".into());
        s.kernels_without_drivers = vec!["6.12.60-gentoo-dist".into()];
        let text = s.render();
        assert!(!s.all_good());
        assert!(
            text.contains("⚠ Kernel        the undo from the boot menu isn't finished"),
            "{text}"
        );
        assert!(text.contains("bunny finish-undo"), "{text}");
        // One Kernel line, not two.
        assert_eq!(text.matches("Kernel").count(), 1, "{text}");

        let mut s = good();
        s.boot_undo = Some(crate::finish_undo::Record {
            to: "bunny-20261117-091500".into(),
            problem: Some(
                "the kernel files are back, but the boot menu couldn't be rebuilt".into(),
            ),
            ..Default::default()
        });
        assert!(!s.all_good());
        assert!(s.render().contains("boot menu couldn't be rebuilt"));
    }

    #[test]
    fn gather_reads_the_record_only_while_the_undo_is_the_last_change() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("var/lib/bunny")).unwrap();
        std::fs::write(
            r.join(crate::finish_undo::RECORD),
            "to = \"bunny-20261117-091500\"\nat = \"20261118-080000\"\nkernels_before = [\"a\"]\nkernels_after = [\"b\"]\n",
        )
        .unwrap();
        std::fs::create_dir_all(r.join(".snapshots")).unwrap();
        let state = |last: notes::Kind| notes::State {
            last,
            at: "20261118-080000".into(),
            to: Some("bunny-20261117-091500".into()),
            update: false,
        };
        notes::write_state(r, &state(notes::Kind::Rollback)).unwrap();
        let config = r.join("bunny.toml");
        assert!(gather(&config, r, NOW).boot_undo.is_some());
        notes::write_state(r, &state(notes::Kind::Switch)).unwrap();
        assert!(gather(&config, r, NOW).boot_undo.is_none());
    }
}
