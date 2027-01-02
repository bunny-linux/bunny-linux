//! The start check: what went wrong, written down after every start
//! (roadmap 19b).
//!
//! `bunny status` already reads what went wrong at the last start
//! ([`crate::last_start`]), but only when someone runs it and reads it. On
//! the G16 the console font failed at every start for days before anyone
//! noticed. So a small service, `bunny-boot-check`, runs last at each start
//! (after every other service in OpenRC's `default` runlevel) and runs
//! `bunny boot-check`, which:
//!
//! - writes what it found to `/var/log/bunny/boot-check.log`, one block per
//!   start, the newest last (the last [`KEEP_STARTS`] starts are kept);
//! - remembers what it found in `/var/lib/bunny/boot-check.toml`, so each
//!   problem is marked "new" or "also at the start before";
//! - in developer mode (`[dev] report`), when something is new, leaves a
//!   recording in the admin's own recordings folder, so `bunny report`
//!   sends it; with `report = "auto"` it also sends it by itself, as that
//!   person, once the network is up (it tries for about five minutes).
//!
//! It never stops the computer from starting, and it's on unless
//! `check = false` under `[boot]`: a switch adds or removes the service.
//! Nothing here touches the boot menu or the startup image.
//!
//! Waking from sleep is a start too, as far as hardware goes (the G16's
//! December 16 crash came seconds after a power change), but OpenRC's
//! services don't run again. So where elogind is set up (`/etc/elogind`),
//! a switch also puts a sleep hook in `/etc/elogind/system-sleep/`, which
//! runs `bunny boot-check --after-sleep` about 15 seconds after waking.
//! The notes remember which start (the kernel's `boot_id`) and how many
//! sleeps (`/sys/power/suspend_stats/success`) the last check saw, so
//! `bunny status` can tell "checked, fine" from "not checked" ([`coverage`]):
//! both files can be read as your user.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::config_repo::Person;
use crate::dev::{self, ReportMode};
use crate::last_start::LastStart;

/// The service's name.
pub const SERVICE: &str = "bunny-boot-check";
/// The service file bunny installs.
pub const SCRIPT: &str = include_str!("boot_check.initd");
/// What each start's check found.
pub const LOG: &str = "var/log/bunny/boot-check.log";
/// What the last check found, to tell new problems from old ones.
const STATE: &str = "var/lib/bunny/boot-check.toml";
/// The sleep hook bunny installs where elogind is set up.
pub const SLEEP_HOOK: &str = include_str!("boot_check.sleep");
/// Where it goes: elogind runs what's in this folder before and after sleep.
pub const SLEEP_HOOK_PATH: &str = "etc/elogind/system-sleep/bunny-boot-check";
/// elogind's settings folder: only there is the hook put in.
const ELOGIND: &str = "etc/elogind";
/// A new random ID at each start of the kernel (readable by everyone).
const BOOT_ID: &str = "proc/sys/kernel/random/boot_id";
/// The kernel's numbers since it started; its `btime` line is when this
/// start began (seconds since 1970).
const PROC_STAT: &str = "proc/stat";
/// How many times the computer went to sleep and woke since this start.
const SLEEPS: &str = "sys/power/suspend_stats/success";
/// How many starts the log keeps.
const KEEP_STARTS: usize = 60;
/// Each start's block in the log begins with this.
const BLOCK_START: &str = "== ";
/// Sending at start-up: how often to try, and how long to wait in between
/// (the network usually comes up within a minute of the check).
const SEND_TRIES: u32 = 10;
const SEND_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// What a switch does about the service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Install it (or put the current version in place).
    Add,
    /// `check = false`: take it away.
    Remove,
}

/// What's left to do for `[boot] check`. Nothing on a system that isn't a
/// real OpenRC one (no `/sbin/openrc-run`), like a fake root in tests.
pub fn change(wanted: bool, root: &Path) -> Option<Change> {
    if !root.join("sbin/openrc-run").exists() {
        return None;
    }
    let init = crate::init::for_config(crate::config::Init::default(), root);
    match wanted {
        true if !init.has_late_service(SERVICE, SCRIPT) || hook_wanted(root) => Some(Change::Add),
        false if init.service_exists(SERVICE) || root.join(SLEEP_HOOK_PATH).exists() => {
            Some(Change::Remove)
        }
        _ => None,
    }
}

/// True when elogind is set up and the sleep hook isn't there yet (or is
/// an older version).
fn hook_wanted(root: &Path) -> bool {
    root.join(ELOGIND).is_dir()
        && std::fs::read_to_string(root.join(SLEEP_HOOK_PATH))
            .ok()
            .as_deref()
            != Some(SLEEP_HOOK)
}

/// The plan's lines for it.
pub fn render(change: Change) -> String {
    match change {
        Change::Add => format!(
            "Checking each start ([boot] check):\n  + the {SERVICE} service: runs last at \
             each start and writes what went wrong\n    to /{LOG}. It never stops the \
             computer from starting.\n    With elogind, it checks again after waking from \
             sleep.\n    To leave it out: check = false under [boot].\n\n"
        ),
        Change::Remove => format!(
            "Checking each start: turned off (check = false under [boot]):\n  - the \
             {SERVICE} service (its log stays in /var/log/bunny)\n\n"
        ),
    }
}

/// Puts the service in place or takes it away (files only; it runs from
/// the next start). Returns what to say.
pub fn apply(change: Option<Change>, root: &Path, dry: bool) -> Result<Option<String>> {
    let Some(change) = change else {
        return Ok(None);
    };
    if dry {
        return Ok(None);
    }
    let init = crate::init::for_config(crate::config::Init::default(), root);
    Ok(Some(match change {
        Change::Add => {
            init.add_late_service(SERVICE, SCRIPT)
                .with_context(|| format!("Couldn't add the {SERVICE} service"))?;
            let mut said = format!("✓ Each start is checked from the next one on (/{LOG}).");
            if root.join(ELOGIND).is_dir() {
                let hook = root.join(SLEEP_HOOK_PATH);
                if let Some(dir) = hook.parent() {
                    std::fs::create_dir_all(dir)
                        .with_context(|| format!("Couldn't create {}", dir.display()))?;
                }
                crate::atomic::write_with_mode(&hook, SLEEP_HOOK, 0o755)
                    .with_context(|| format!("Couldn't write /{SLEEP_HOOK_PATH}"))?;
                said.push_str("\n✓ And again after waking from sleep (elogind runs the check).");
            }
            said
        }
        Change::Remove => {
            init.remove_own_service(SERVICE)
                .with_context(|| format!("Couldn't remove the {SERVICE} service"))?;
            match std::fs::remove_file(root.join(SLEEP_HOOK_PATH)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(e).with_context(|| format!("Couldn't remove /{SLEEP_HOOK_PATH}"));
                }
                _ => {}
            }
            "✓ Starts aren't checked any more ([boot] check = false).".to_string()
        }
    }))
}

/// One thing that went wrong.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// Stays the same from one start to the next while it's the same
    /// problem: `service:consolefont`, `microcode:0x122`.
    pub key: String,
    /// What happened, in a line.
    pub what: String,
    /// What to do.
    pub why: String,
    /// The command to run, on a line of its own.
    pub command: String,
}

/// The problems in what [`crate::last_start::check`] found. Per-user
/// services that didn't start are harmless, so they aren't problems.
pub fn findings(start: &LastStart) -> Vec<Finding> {
    let mut out: Vec<Finding> = start
        .failed
        .iter()
        .map(|service| {
            let (why, command) = crate::last_start::advice(service);
            Finding {
                key: format!("service:{service}"),
                what: format!("{service} didn't start, and is not running."),
                why,
                command,
            }
        })
        .collect();
    if let Some(m) = &start.microcode {
        out.push(Finding {
            key: format!("microcode:{:#x}", m.installed),
            what: format!(
                "Microcode: the processor runs {:#x}; {:#x} is installed but didn't load.",
                m.running, m.installed
            ),
            why: "The startup image doesn't have it yet. This rebuilds it (then restart):".into(),
            command: "doas bunny switch".into(),
        });
    }
    // What the kernel kept (`boot_log.rs`): a crash from an earlier start,
    // a hardware error at this one, firmware a driver asked for and didn't
    // get. The check runs as root, so it can read all of it.
    let log = &start.boot_log;
    if let Some(crash) = log.crashes.first() {
        let reason = crash.reason.as_deref().unwrap_or("no reason kept");
        out.push(Finding {
            // One finding per crash kept: a new crash is new, the same one
            // seen again at the next start isn't.
            key: format!("crash:{}:{}", crash.when.unwrap_or(0), log.crashes.len()),
            what: format!(
                "Linux stopped in an earlier start (a kernel {}): \"{reason}\".",
                crash.kind
            ),
            why: format!(
                "{} To keep its messages in /var/log/pstore and free the firmware's space:",
                crate::boot_log::crash_advice(crash)
            ),
            command: crate::boot_log::KEEP_AND_CLEAR.join(" && "),
        });
    }
    if log.machine_check {
        out.push(Finding {
            key: "machine-check".into(),
            what: "The processor reported an error (a machine check) at this start.".into(),
            why: "Often left from a crash just before it. To read it:".into(),
            command: "doas dmesg | grep -i 'hardware error'".into(),
        });
    }
    for firmware in log.firmware.iter().filter(|f| !f.installed) {
        out.push(Finding {
            key: format!("firmware:{}", firmware.file),
            what: format!(
                "{} asked for firmware that isn't installed: {}.",
                firmware.driver, firmware.file
            ),
            why: if firmware.have_package {
                format!(
                    "{} is installed but doesn't have this file (it may be newer than the \
                     package). This updates it:",
                    firmware.package
                )
            } else {
                format!("It comes with {}. To install it:", firmware.package)
            },
            command: if firmware.have_package {
                "doas bunny update".into()
            } else {
                format!("doas bunny add {}", firmware.package)
            },
        });
    }
    out
}

/// What the check before this one found, and when it ran.
#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
struct State {
    #[serde(default)]
    seen: Vec<String>,
    /// When (`YYYYMMDD-HHMMSS`, UTC). Empty in notes from before 0.3.
    #[serde(default)]
    when: String,
    /// The start it checked (the kernel's `boot_id`).
    #[serde(default)]
    boot_id: String,
    /// How many sleeps this start had had by then.
    #[serde(default)]
    sleeps: u64,
    /// Whether it ran after waking from sleep.
    #[serde(default)]
    after_sleep: bool,
}

/// What the kernel says about this start: its ID, and how many times it
/// slept and woke. Empty and 0 where the files aren't there.
fn this_start(root: &Path) -> (String, u64) {
    let read = |path: &str| {
        std::fs::read_to_string(root.join(path))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    (read(BOOT_ID), read(SLEEPS).parse().unwrap_or(0))
}

fn read_state(root: &Path) -> State {
    std::fs::read_to_string(root.join(STATE))
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_state(root: &Path, findings: &[Finding], stamp: &str, after_sleep: bool) -> Result<()> {
    let (boot_id, sleeps) = this_start(root);
    let state = State {
        seen: findings.iter().map(|f| f.key.clone()).collect(),
        when: stamp.to_string(),
        boot_id,
        sleeps,
        after_sleep,
    };
    write_file(root, STATE, &toml::to_string(&state)?)
}

/// Whether this start has been checked, for `bunny status`.
#[derive(Debug, Clone, PartialEq)]
pub enum Coverage {
    /// Checked since this start and since the last time it woke from
    /// sleep: when (seconds since 1970), how many problems it found, and
    /// whether that check was the one after waking.
    Checked {
        when: Option<i64>,
        problems: usize,
        after_sleep: bool,
    },
    /// The check hasn't run since the computer woke from sleep (it did at
    /// this start). `hook` says whether the sleep hook is there.
    NotSinceWaking { when: Option<i64>, hook: bool },
    /// It hasn't run at this start. `ever` says whether it ran before.
    NotThisStart { ever: bool },
    /// The notes were written by an older bunny, which didn't note which
    /// start it checked (right after a new bunny replaces it). `this_start`
    /// is true when its time shows it ran after this start began.
    OlderBunny {
        when: Option<i64>,
        this_start: bool,
        problems: usize,
    },
    /// Its notes can't be read (as your user, when they're root's only).
    CantRead,
    /// Its notes were read but aren't notes (cut short, or changed by
    /// hand): they say nothing about this start, and never "fine".
    NotNotes,
}

/// What `bunny status` says about the start check; `None` where it isn't
/// set up (turned off, or not an OpenRC system).
pub fn coverage(root: &Path) -> Option<Coverage> {
    if !root.join("etc/init.d").join(SERVICE).exists() {
        return None;
    }
    let text = match std::fs::read_to_string(root.join(STATE)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Some(Coverage::NotThisStart { ever: false })
        }
        Err(_) => return Some(Coverage::CantRead),
    };
    // Notes that don't parse (cut short, or edited by hand) say nothing
    // about this start: never "nothing wrong".
    let Ok(state) = toml::from_str::<State>(&text) else {
        return Some(Coverage::NotNotes);
    };
    let (boot_id, sleeps) = this_start(root);
    let when = crate::status::parse_stamp(&state.when);
    if state.boot_id.is_empty() {
        // The bunny before #479 wrote only `seen`: the file's own time is
        // when it was written.
        let when = when.or_else(|| written(&root.join(STATE)));
        return Some(older_notes(root, &state, when, sleeps));
    }
    Some(if state.boot_id != boot_id {
        Coverage::NotThisStart { ever: true }
    } else if sleeps > state.sleeps {
        Coverage::NotSinceWaking {
            when,
            hook: root.join(SLEEP_HOOK_PATH).exists(),
        }
    } else {
        Coverage::Checked {
            when,
            problems: state.seen.len(),
            after_sleep: state.after_sleep,
        }
    })
}

/// Notes in the format from before #479 (only `seen`, no start ID): an
/// older bunny wrote them. Seen on the G16 on December 18: right after a new bunny
/// replaced the old one, status said the service "didn't run", although it
/// had. Its time tells whether it ran at this start: after this start
/// began, it did; before, it was an earlier start. Their time is the
/// file's own (older notes didn't keep one). Older notes had no sleep
/// count, and an older bunny never checked after waking.
fn older_notes(root: &Path, state: &State, when: Option<i64>, sleeps: u64) -> Coverage {
    match (when, started(root)) {
        (Some(at), Some(began)) if at < began => Coverage::NotThisStart { ever: true },
        (Some(_), Some(_)) if sleeps > 0 => Coverage::NotSinceWaking {
            when,
            hook: root.join(SLEEP_HOOK_PATH).exists(),
        },
        (Some(_), Some(_)) => Coverage::OlderBunny {
            when,
            this_start: true,
            problems: state.seen.len(),
        },
        _ => Coverage::OlderBunny {
            when,
            this_start: false,
            problems: state.seen.len(),
        },
    }
}

/// When a file was last written (seconds since 1970).
fn written(path: &Path) -> Option<i64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let secs = modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    i64::try_from(secs).ok()
}

/// When this start began (seconds since 1970), from the kernel's `btime`.
fn started(root: &Path) -> Option<i64> {
    std::fs::read_to_string(root.join(PROC_STAT))
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("btime "))?
        .trim()
        .parse()
        .ok()
}

/// What developer mode did with this start's findings, for the log.
#[derive(Debug, Clone, PartialEq)]
pub enum Kept {
    /// Developer mode is off, or nothing went wrong.
    Nothing,
    /// Nothing new since the start before: not kept again.
    NothingNew,
    /// Kept for `bunny report`.
    ForReport,
    /// Kept, and being sent to this repository.
    Sending(String),
    /// No one to keep it for.
    NoOne,
    /// Couldn't keep it: why.
    Failed(String),
}

/// One start's block in the log.
pub fn block(
    when: &str,
    kernel: &str,
    after_sleep: bool,
    findings: &[Finding],
    new: &BTreeSet<String>,
    kept: &Kept,
) -> String {
    let woke = if after_sleep {
        " · after waking from sleep"
    } else {
        ""
    };
    let mut out = format!("{BLOCK_START}{when} · kernel {kernel}{woke}\n");
    if findings.is_empty() {
        out.push_str("✓ Nothing went wrong: every system service started.\n");
    }
    for f in findings {
        let _ = writeln!(
            out,
            "⚠ {} ({})",
            f.what,
            if new.contains(&f.key) {
                "new"
            } else {
                "also at the start before"
            }
        );
        let _ = writeln!(out, "    {}\n      {}", f.why, f.command);
    }
    let dev = match kept {
        Kept::Nothing => None,
        Kept::NothingNew => {
            Some("nothing new since the start before, so no report this time.".to_string())
        }
        Kept::ForReport => Some("kept for a report: `bunny report` sends it.".to_string()),
        Kept::Sending(repo) => Some(format!(
            "sending a report to {repo} once the network is up (if that doesn't work, \
             `bunny report` sends it later)."
        )),
        Kept::NoOne => Some(
            "not kept for a report: this system has no user account besides root's, so \
             there's nobody to keep it for."
                .to_string(),
        ),
        Kept::Failed(why) => Some(format!("couldn't keep it for a report ({why}).")),
    };
    if let Some(dev) = dev {
        let _ = writeln!(out, "Developer mode: {dev}");
    }
    out
}

/// The log with `block` added, keeping the last [`KEEP_STARTS`] starts.
fn add_to_log(log: &str, block: &str) -> String {
    let mut blocks: Vec<String> = Vec::new();
    for line in log.lines() {
        if line.starts_with(BLOCK_START) || blocks.is_empty() {
            blocks.push(String::new());
        }
        if let Some(last) = blocks.last_mut() {
            last.push_str(line);
            last.push('\n');
        }
    }
    blocks.retain(|b| b.starts_with(BLOCK_START));
    blocks.push(block.to_string());
    let skip = blocks.len().saturating_sub(KEEP_STARTS);
    blocks[skip..].join("\n")
}

/// Writes `text` to `<root>/<path>`, through a temporary file so a power
/// cut never leaves half of it.
fn write_file(root: &Path, path: &str, text: &str) -> Result<()> {
    let target = root.join(path);
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("Couldn't create {}", dir.display()))?;
    }
    crate::atomic::write(&target, text.as_bytes())
        .with_context(|| format!("Couldn't write /{path}"))
}

/// Who the report is kept for: the first of the config's admins who has an
/// account here, otherwise the first person's account (user IDs from 1000).
pub fn who(admins: &[String], root: &Path) -> Option<(Person, u32, u32)> {
    let passwd = std::fs::read_to_string(root.join("etc/passwd")).unwrap_or_default();
    let people: Vec<(String, u32, u32)> = passwd
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split(':').collect();
            let uid: u32 = f.get(2)?.parse().ok()?;
            let gid: u32 = f.get(3)?.parse().ok()?;
            (f.len() >= 7 && (1000..60000).contains(&uid)).then(|| (f[0].to_string(), uid, gid))
        })
        .collect();
    let (name, uid, gid) = admins
        .iter()
        .find_map(|a| people.iter().find(|(n, _, _)| n == a))
        .or_else(|| people.first())?
        .clone();
    Some((Person::named(&name, root), uid, gid))
}

/// `path` (as on the system) inside `root`.
fn inside(root: &Path, path: &Path) -> PathBuf {
    root.join(path.strip_prefix("/").unwrap_or(path))
}

/// Leaves this start's block as a recording in `person`'s recordings
/// folder, owned by them. Returns it (without extension, as `bunny report`
/// names recordings). Refuses a folder that's a link somewhere else: this
/// runs as root in someone else's home.
fn keep_for_report(
    root: &Path,
    person: &Person,
    owner: (u32, u32),
    stamp: &str,
    text: &str,
) -> Result<PathBuf> {
    let home = inside(root, &person.home);
    if !home.is_dir() {
        bail!("{} has no home folder", person.name);
    }
    let mut dir = home.clone();
    for part in [".local", "state", "bunny", "sessions"] {
        dir.push(part);
        match std::fs::symlink_metadata(&dir) {
            Ok(meta) if meta.file_type().is_symlink() => {
                bail!("{} is a link, so nothing is written there", dir.display())
            }
            Ok(_) => {}
            Err(_) => {
                std::fs::create_dir(&dir)
                    .with_context(|| format!("Couldn't create {}", dir.display()))?;
                // Theirs, not root's (only root can do this; a test can't).
                let _ = std::os::unix::fs::chown(&dir, Some(owner.0), Some(owner.1));
            }
        }
    }
    let base = dir.join(format!("{stamp}-boot-check"));
    let meta = dev::Meta {
        args: vec!["boot-check".into()],
        version: env!("CARGO_PKG_VERSION").into(),
        started: stamp.to_string(),
        seconds: 0,
        exit_code: Some(1),
        reported: None,
    };
    let write = |path: PathBuf, text: &str| -> Result<()> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .with_context(|| format!("Couldn't create {}", path.display()))?;
        file.write_all(text.as_bytes())?;
        let _ = std::os::unix::fs::chown(&path, Some(owner.0), Some(owner.1));
        Ok(())
    };
    write(base.with_extension("log"), text)?;
    write(base.with_extension("toml"), &toml::to_string(&meta)?)?;
    Ok(base)
}

/// What one check did.
#[derive(Debug)]
pub struct Checked {
    /// This start's block, as written to the log.
    pub block: String,
    /// The recording to send now (`report = "auto"`).
    pub send: Option<PathBuf>,
}

/// Checks this start: writes the log and the state, and keeps a recording
/// in developer mode. `None` when this isn't a running OpenRC system.
pub fn check(
    config: &Path,
    root: &Path,
    stamp: &str,
    after_sleep: bool,
) -> Result<Option<Checked>> {
    let Some(start) = crate::last_start::check(root) else {
        return Ok(None);
    };
    let found = findings(&start);
    let before = read_state(root);
    // Run by hand after the computer slept and woke (no elogind, or before
    // the hook's turn): that's a check after waking too.
    let (boot_id, sleeps) = this_start(root);
    let after_sleep =
        after_sleep || (!boot_id.is_empty() && before.boot_id == boot_id && sleeps > before.sleeps);
    let seen: BTreeSet<String> = before.seen.into_iter().collect();
    let new: BTreeSet<String> = found
        .iter()
        .map(|f| f.key.clone())
        .filter(|k| !seen.contains(k))
        .collect();
    let kernel = std::fs::read_to_string(root.join("proc/sys/kernel/osrelease"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".into());
    let when = dev::readable_time(stamp);

    let dev = dev::settings(config);
    let mut send = None;
    let kept = if dev.report == ReportMode::Off || found.is_empty() {
        Kept::Nothing
    } else if new.is_empty() {
        Kept::NothingNew
    } else {
        let admins = crate::config::Config::load(config)
            .ok()
            .and_then(|c| c.security)
            .map(|s| s.admins)
            .unwrap_or_default();
        match who(&admins, root) {
            None => Kept::NoOne,
            Some((person, uid, gid)) => {
                // The recording says what the log says, without the
                // developer-mode line (it would talk about itself).
                let text = format!(
                    "What went wrong at this start, found by the start check \
                     ({SERVICE}, after every other service):\n\n{}",
                    block(&when, &kernel, after_sleep, &found, &new, &Kept::Nothing)
                );
                match keep_for_report(root, &person, (uid, gid), stamp, &text) {
                    Ok(base) if dev.report == ReportMode::Auto => {
                        send = Some(base);
                        Kept::Sending(dev.repo().to_string())
                    }
                    Ok(_) => Kept::ForReport,
                    Err(err) => Kept::Failed(format!("{err:#}")),
                }
            }
        }
    };

    let block = block(&when, &kernel, after_sleep, &found, &new, &kept);
    let log = std::fs::read_to_string(root.join(LOG)).unwrap_or_default();
    write_file(root, LOG, &add_to_log(&log, &block))?;
    write_state(root, &found, stamp, after_sleep)?;
    Ok(Some(Checked { block, send }))
}

/// Adds a line to the end of the log (after sending).
fn note_in_log(root: &Path, line: &str) {
    let path = root.join(LOG);
    let mut log = std::fs::read_to_string(&path).unwrap_or_default();
    if !log.is_empty() && !log.ends_with('\n') {
        log.push('\n');
    }
    log.push_str(line);
    log.push('\n');
    let _ = crate::atomic::write(&path, log.as_bytes());
}

/// `bunny boot-check`.
pub fn command(
    config: &Path,
    root: &Path,
    quiet: bool,
    after_sleep: bool,
    send: Option<&Path>,
) -> Result<ExitCode> {
    if let Some(base) = send {
        send_later(config, root, base);
        return Ok(ExitCode::SUCCESS);
    }
    let stamp = crate::commands::timestamp();
    let checked = check(config, root, &stamp, after_sleep).map_err(|err| {
        anyhow::anyhow!(
            "{err:#}\n  The start check needs admin rights to write its log: doas bunny boot-check"
        )
    })?;
    let Some(checked) = checked else {
        if !quiet {
            println!("This isn't a running OpenRC system, so there's no start to check.");
        }
        return Ok(ExitCode::SUCCESS);
    };
    if !quiet {
        print!("{}", checked.block);
        println!("\nWritten to /{LOG}.");
    }
    if let Some(base) = checked.send {
        if root == Path::new("/") {
            // Sent in the background, so the start doesn't wait for the
            // network.
            use std::os::unix::process::CommandExt;
            let started = std::process::Command::new(std::env::current_exe()?)
                .arg("boot-check")
                .arg("--config")
                .arg(config)
                .arg("--send")
                .arg(&base)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .process_group(0)
                .spawn();
            if started.is_err() {
                note_in_log(
                    root,
                    "Developer mode: couldn't start sending it; `bunny report` sends it later.",
                );
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Sends a kept recording as its owner, trying for a few minutes while the
/// network comes up, and says in the log how it went.
fn send_later(config: &Path, root: &Path, base: &Path) {
    let dev = dev::settings(config);
    let admins = crate::config::Config::load(config)
        .ok()
        .and_then(|c| c.security)
        .map(|s| s.admins)
        .unwrap_or_default();
    let Some((person, _, _)) = who(&admins, root) else {
        return;
    };
    let mut last = String::new();
    for attempt in 1..=SEND_TRIES {
        match dev::send_as(&dev, &[base.to_path_buf()], &person) {
            Ok(url) => {
                note_in_log(root, &format!("Developer mode: sent the report: {url}"));
                return;
            }
            Err(err) => last = format!("{err:#}"),
        }
        if attempt < SEND_TRIES {
            std::thread::sleep(SEND_WAIT);
        }
    }
    note_in_log(
        root,
        &format!(
            "Developer mode: couldn't send the report ({last}). `bunny report` sends it later."
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::last_start::Microcode;

    const STAMP: &str = "20261217-092000";

    fn problems() -> LastStart {
        LastStart {
            failed: vec!["consolefont".into()],
            user_services: vec!["user.you".into()],
            microcode: Some(Microcode {
                running: 0x11b,
                installed: 0x122,
            }),
            boot_log: Default::default(),
        }
    }

    /// The G16's December 16 crash, and a missing firmware file: both are
    /// findings, each with its command; firmware that's installed (asked
    /// for too early) isn't.
    #[test]
    fn what_the_kernel_kept_is_a_finding_too() {
        use crate::boot_log::{BootLog, Crash, Firmware};
        let firmware = |file: &str, installed: bool, have_package: bool| Firmware {
            driver: "iwlwifi".into(),
            file: file.into(),
            installed,
            package: "sys-kernel/linux-firmware",
            have_package,
        };
        let start = LastStart {
            boot_log: BootLog {
                crashes: vec![Crash {
                    kind: "panic",
                    when: Some(1_797_469_000),
                    reason: Some(
                        "Kernel panic - not syncing: Timeout: Not all CPUs entered broadcast \
                         exception handler"
                            .into(),
                    ),
                }],
                machine_check: true,
                firmware: vec![
                    firmware("iwlwifi-a.ucode", false, false),
                    firmware("iwlwifi-b.ucode", false, true),
                    firmware("iwlwifi-c.ucode", true, true),
                ],
                needs_root: false,
            },
            ..Default::default()
        };
        let found = findings(&start);
        let keys: Vec<&str> = found.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "crash:1797469000:1",
                "machine-check",
                "firmware:iwlwifi-a.ucode",
                "firmware:iwlwifi-b.ucode"
            ]
        );
        assert!(found[0].what.contains("broadcast exception handler"));
        assert!(found[0].why.contains("machine check"), "{}", found[0].why);
        assert!(found[0].command.contains("/var/log/pstore"));
        assert_eq!(found[2].command, "doas bunny add sys-kernel/linux-firmware");
        assert_eq!(found[3].command, "doas bunny update");
    }

    #[test]
    fn findings_are_the_problems_only() {
        let found = findings(&problems());
        let keys: Vec<&str> = found.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["service:consolefont", "microcode:0x122"]);
        assert_eq!(found[0].command, "doas bunny switch");
        assert!(found[1].what.contains("0x11b"), "{}", found[1].what);
        assert!(findings(&LastStart::default()).is_empty());
    }

    #[test]
    fn a_block_says_what_is_new_and_what_to_do() {
        let found = findings(&problems());
        let new: BTreeSet<String> = ["service:consolefont".to_string()].into();
        let text = block(
            "2026-12-17 09:20 UTC",
            "6.12.58",
            false,
            &found,
            &new,
            &Kept::ForReport,
        );
        assert!(
            text.starts_with("== 2026-12-17 09:20 UTC · kernel 6.12.58\n"),
            "{text}"
        );
        assert!(
            text.contains("⚠ consolefont didn't start, and is not running. (new)\n"),
            "{text}"
        );
        assert!(text.contains("installed but didn't load. (also at the start before)"));
        // The command on a line of its own.
        assert!(text.contains("\n      doas bunny switch\n"), "{text}");
        assert!(text.ends_with("Developer mode: kept for a report: `bunny report` sends it.\n"));
        let fine = block("x", "6.12.58", false, &[], &BTreeSet::new(), &Kept::Nothing);
        assert!(fine.contains("✓ Nothing went wrong"), "{fine}");
        assert!(!fine.contains("Developer mode"));
    }

    #[test]
    fn the_log_keeps_the_last_starts() {
        let mut log = String::new();
        for n in 0..KEEP_STARTS + 5 {
            log = add_to_log(&log, &format!("{BLOCK_START}start {n}\n✓ fine\n"));
        }
        assert_eq!(log.matches(BLOCK_START).count(), KEEP_STARTS);
        assert!(!log.contains("start 4\n"));
        assert!(log.contains("start 5\n"));
        assert!(log.ends_with(&format!("start {}\n✓ fine\n", KEEP_STARTS + 4)));
        // A line added after a block (how sending went) stays with it.
        let with_note = format!("{log}Developer mode: sent the report: https://x\n");
        let next = add_to_log(&with_note, "== next\n");
        assert!(
            next.contains("sent the report: https://x\n\n== next\n"),
            "{next}"
        );
    }

    /// A running OpenRC system with a person, as far as the check reads it.
    fn system() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("run/openrc/failed")).unwrap();
        std::fs::create_dir_all(r.join("proc/sys/kernel")).unwrap();
        std::fs::write(r.join("proc/sys/kernel/osrelease"), "6.12.58-gentoo-dist\n").unwrap();
        std::fs::create_dir_all(r.join("etc")).unwrap();
        std::fs::write(
            r.join("etc/passwd"),
            "root:x:0:0::/root:/bin/sh\nyou:x:1000:1000::/home/you:/bin/sh\n",
        )
        .unwrap();
        std::fs::create_dir_all(r.join("home/you")).unwrap();
        dir
    }

    fn fail(r: &Path, service: &str) {
        std::os::unix::fs::symlink(
            format!("/etc/init.d/{service}"),
            r.join("run/openrc/failed").join(service),
        )
        .unwrap();
    }

    fn config(r: &Path, text: &str) -> PathBuf {
        let path = r.join("bunny.toml");
        std::fs::write(&path, text).unwrap();
        path
    }

    fn sessions(r: &Path) -> PathBuf {
        r.join("home/you/.local/state/bunny/sessions")
    }

    #[test]
    fn writes_the_log_and_tells_new_from_old() {
        let root = system();
        let r = root.path();
        let cfg = config(r, "packages = []\n");
        let first = check(&cfg, r, "20261217-090000", false).unwrap().unwrap();
        assert!(
            first.block.contains("✓ Nothing went wrong"),
            "{}",
            first.block
        );
        assert_eq!(first.send, None);

        fail(r, "consolefont");
        let second = check(&cfg, r, STAMP, false).unwrap().unwrap();
        assert!(second
            .block
            .contains("consolefont didn't start, and is not running. (new)"));
        assert!(
            !second.block.contains("Developer mode"),
            "off: not mentioned"
        );
        let third = check(&cfg, r, "20261217-100000", false).unwrap().unwrap();
        assert!(
            third.block.contains("(also at the start before)"),
            "{}",
            third.block
        );

        let log = std::fs::read_to_string(r.join(LOG)).unwrap();
        assert_eq!(log.matches(BLOCK_START).count(), 3, "{log}");
        assert!(log.contains("== 2026-12-17 09:20 UTC · kernel 6.12.58-gentoo-dist\n"));
        // Developer mode is off: nothing in anyone's home.
        assert!(!sessions(r).exists());
    }

    #[test]
    fn developer_mode_keeps_what_is_new_for_a_report() {
        let root = system();
        let r = root.path();
        let cfg = config(r, "[dev]\nreport = true\nname = \"laptop\"\n");
        fail(r, "consolefont");
        let checked = check(&cfg, r, STAMP, false).unwrap().unwrap();
        assert!(
            checked.block.contains("Developer mode: kept for a report"),
            "{}",
            checked.block
        );
        assert_eq!(checked.send, None, "report = true: bunny report sends it");
        let base = sessions(r).join(format!("{STAMP}-boot-check"));
        let text = std::fs::read_to_string(base.with_extension("log")).unwrap();
        assert!(text.contains("⚠ consolefont didn't start"), "{text}");
        assert!(!text.contains("Developer mode"), "{text}");
        let meta = std::fs::read_to_string(base.with_extension("toml")).unwrap();
        assert!(meta.contains("boot-check"), "{meta}");
        // `bunny report` finds it, and sees a problem in it.
        assert_eq!(dev::unsent(&sessions(r)), std::slice::from_ref(&base));
        let meta: dev::Meta = toml::from_str(&meta).unwrap();
        assert!(dev::had_problem(&meta, &text));

        // The same problem at the next start: not kept again.
        let again = check(&cfg, r, "20261217-100000", false).unwrap().unwrap();
        assert!(again.block.contains("nothing new since the start before"));
        assert_eq!(dev::unsent(&sessions(r)).len(), 1);

        // Something new, with report = "auto": kept and sent.
        let cfg = config(r, "[dev]\nreport = \"auto\"\n");
        fail(r, "tailscale");
        let auto = check(&cfg, r, "20261217-110000", false).unwrap().unwrap();
        assert!(
            auto.block
                .contains("sending a report to bunny-linux/bunny-reports"),
            "{}",
            auto.block
        );
        assert_eq!(
            auto.send,
            Some(sessions(r).join("20261217-110000-boot-check"))
        );
    }

    #[test]
    fn never_writes_through_a_link_in_someones_home() {
        let root = system();
        let r = root.path();
        let elsewhere = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), r.join("home/you/.local")).unwrap();
        let cfg = config(r, "[dev]\nreport = true\n");
        fail(r, "consolefont");
        let checked = check(&cfg, r, STAMP, false).unwrap().unwrap();
        assert!(
            checked.block.contains("couldn't keep it for a report")
                && checked.block.contains("is a link"),
            "{}",
            checked.block
        );
        assert_eq!(std::fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    }

    #[test]
    fn keeps_it_for_the_admin() {
        let root = system();
        let r = root.path();
        std::fs::write(
            r.join("etc/passwd"),
            "root:x:0:0::/root:/bin/sh\nguest:x:1000:1000::/home/guest:/bin/sh\n\
             you:x:1001:1001::/home/you:/bin/sh\n",
        )
        .unwrap();
        let (p, uid, _) = who(&["you".into()], r).unwrap();
        assert_eq!((p.name.as_str(), uid), ("you", 1001));
        // No admins: the first person.
        assert_eq!(who(&[], r).unwrap().0.name, "guest");
        // Nobody: no one to keep it for.
        std::fs::write(r.join("etc/passwd"), "root:x:0:0::/root:/bin/sh\n").unwrap();
        assert!(who(&[], r).is_none());
        let cfg = config(r, "[dev]\nreport = true\n");
        fail(r, "consolefont");
        let checked = check(&cfg, r, STAMP, false).unwrap().unwrap();
        assert!(
            checked.block.contains("no user account besides root's"),
            "{}",
            checked.block
        );
    }

    #[test]
    fn not_a_running_system() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let cfg = config(r, "");
        assert!(check(&cfg, r, STAMP, false).unwrap().is_none());
        assert!(!r.join(LOG).exists());
    }

    #[test]
    fn a_switch_adds_and_removes_the_service() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        // Not an OpenRC system (a fake root): nothing.
        assert_eq!(change(true, r), None);
        std::fs::create_dir_all(r.join("sbin")).unwrap();
        std::fs::write(r.join("sbin/openrc-run"), "").unwrap();
        assert_eq!(change(true, r), Some(Change::Add));
        assert_eq!(change(false, r), None, "not there, nothing to remove");
        assert!(render(Change::Add).contains("check = false under [boot]"));

        // A dry run changes nothing.
        assert_eq!(apply(Some(Change::Add), r, true).unwrap(), None);
        assert_eq!(change(true, r), Some(Change::Add));

        let said = apply(Some(Change::Add), r, false).unwrap().unwrap();
        assert!(said.contains("/var/log/bunny/boot-check.log"), "{said}");
        assert_eq!(change(true, r), None);
        assert!(r.join("etc/runlevels/default").join(SERVICE).is_symlink());
        // An older version of the script is replaced.
        std::fs::write(r.join("etc/init.d").join(SERVICE), "#!/sbin/openrc-run\n").unwrap();
        assert_eq!(change(true, r), Some(Change::Add));
        apply(Some(Change::Add), r, false).unwrap();

        assert_eq!(change(false, r), Some(Change::Remove));
        apply(Some(Change::Remove), r, false).unwrap();
        assert!(!r.join("etc/init.d").join(SERVICE).exists());
        assert_eq!(change(false, r), None);
    }

    /// The kernel's ID for this start, and how many sleeps it has had.
    fn this_boot(r: &Path, id: &str, sleeps: u64) {
        std::fs::create_dir_all(r.join("proc/sys/kernel/random")).unwrap();
        std::fs::write(r.join(BOOT_ID), format!("{id}\n")).unwrap();
        std::fs::create_dir_all(r.join("sys/power/suspend_stats")).unwrap();
        std::fs::write(r.join(SLEEPS), format!("{sleeps}\n")).unwrap();
    }

    /// The fixes-only week (December 17): the check ran once per start, so
    /// a problem after waking from sleep went unseen, and `bunny status`
    /// couldn't tell "checked, fine" from "not checked".
    #[test]
    fn status_tells_checked_from_not_checked() {
        let root = system();
        let r = root.path();
        let cfg = config(r, "packages = []\n");
        // Not set up (turned off): nothing to say.
        assert_eq!(coverage(r), None);
        std::fs::create_dir_all(r.join("etc/init.d")).unwrap();
        std::fs::write(r.join("etc/init.d").join(SERVICE), SCRIPT).unwrap();
        assert_eq!(coverage(r), Some(Coverage::NotThisStart { ever: false }));

        this_boot(r, "aaaa", 0);
        check(&cfg, r, "20261217-090000", false).unwrap();
        let at = crate::status::parse_stamp("20261217-090000");
        assert_eq!(
            coverage(r),
            Some(Coverage::Checked {
                when: at,
                problems: 0,
                after_sleep: false
            })
        );

        // It slept and woke: not checked since.
        this_boot(r, "aaaa", 1);
        assert_eq!(
            coverage(r),
            Some(Coverage::NotSinceWaking {
                when: at,
                hook: false
            })
        );
        // Checked by hand (no elogind): that's a check after waking too,
        // and it finds what failed since.
        fail(r, "iwd");
        let woke = check(&cfg, r, "20261217-100000", false).unwrap().unwrap();
        assert!(
            woke.block.starts_with(
                "== 2026-12-17 10:00 UTC · kernel 6.12.58-gentoo-dist · after waking from sleep\n"
            ),
            "{}",
            woke.block
        );
        assert!(woke
            .block
            .contains("iwd didn't start, and is not running. (new)"));
        assert_eq!(
            coverage(r),
            Some(Coverage::Checked {
                when: crate::status::parse_stamp("20261217-100000"),
                problems: 1,
                after_sleep: true
            })
        );

        // A new start that wasn't checked (the service didn't run).
        this_boot(r, "bbbb", 0);
        assert_eq!(coverage(r), Some(Coverage::NotThisStart { ever: true }));
        // The start check at the end of it isn't "after waking".
        let next = check(&cfg, r, "20261217-110000", false).unwrap().unwrap();
        assert!(!next.block.contains("after waking"), "{}", next.block);
        assert!(next.block.contains("(also at the start before)"));
        // The hook says so even when the count didn't change (hibernation
        // isn't counted).
        let hook = check(&cfg, r, "20261217-120000", true).unwrap().unwrap();
        assert!(hook.block.contains("· after waking from sleep\n"));

        // Notes from before this change, and no /proc/stat to compare
        // their time with: an older bunny's, start unknown.
        std::fs::write(r.join(STATE), "seen = []\n").unwrap();
        assert!(
            matches!(
                coverage(r),
                Some(Coverage::OlderBunny {
                    when: Some(_),
                    this_start: false,
                    problems: 0
                })
            ),
            "{:?}",
            coverage(r)
        );
        // Notes that don't parse are never "nothing wrong".
        for broken in ["", "seen = [\"service:iwd\"", "seen = 3\n"] {
            std::fs::write(r.join(STATE), broken).unwrap();
            let got = coverage(r);
            if broken.is_empty() {
                // An empty file is valid TOML: old notes with nothing seen.
                assert!(matches!(got, Some(Coverage::OlderBunny { .. })), "{got:?}");
            } else {
                assert_eq!(got, Some(Coverage::NotNotes), "{broken}");
            }
        }
        // Notes that can't be read.
        std::fs::remove_file(r.join(STATE)).unwrap();
        std::fs::create_dir(r.join(STATE)).unwrap();
        assert_eq!(coverage(r), Some(Coverage::CantRead));
    }

    /// When this start began, as the kernel's `/proc/stat` says it.
    fn began(r: &Path, stamp: &str) {
        std::fs::create_dir_all(r.join("proc")).unwrap();
        let at = crate::status::parse_stamp(stamp).unwrap();
        std::fs::write(
            r.join(PROC_STAT),
            format!("cpu  1 2 3 4\nintr 5\nctxt 6\nbtime {at}\nprocesses 7\n"),
        )
        .unwrap();
    }

    /// Seen on the G16 testing #479 (December 18): right after a new bunny
    /// replaced an older one, the notes were still in the old format (no
    /// start ID), and status said the service "didn't run", although it
    /// had. Notes written after this start began were this start's.
    #[test]
    fn notes_from_an_older_bunny_say_so() {
        let root = system();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/init.d")).unwrap();
        std::fs::write(r.join("etc/init.d").join(SERVICE), SCRIPT).unwrap();
        this_boot(r, "cccc", 0);
        began(r, "20261218-080000");
        // What the bunny before #479 wrote: only what it saw. When, is
        // the file's own time.
        std::fs::create_dir_all(r.join("var/lib/bunny")).unwrap();
        std::fs::write(r.join(STATE), "seen = [\"service:iwd\"]\n").unwrap();
        let at = crate::status::parse_stamp("20261218-080130");
        let modified = std::time::UNIX_EPOCH
            + std::time::Duration::from_secs(u64::try_from(at.unwrap()).unwrap());
        std::fs::File::options()
            .write(true)
            .open(r.join(STATE))
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert_eq!(
            coverage(r),
            Some(Coverage::OlderBunny {
                when: at,
                this_start: true,
                problems: 1
            })
        );

        // The same notes from a start before this one: not checked.
        began(r, "20261218-120000");
        assert_eq!(coverage(r), Some(Coverage::NotThisStart { ever: true }));

        // This start's, but it has slept since: the older bunny never
        // checked after waking.
        began(r, "20261218-080000");
        this_boot(r, "cccc", 2);
        assert_eq!(
            coverage(r),
            Some(Coverage::NotSinceWaking {
                when: at,
                hook: false
            })
        );

        // No /proc/stat to compare with: an older bunny's, start unknown.
        std::fs::remove_file(r.join(PROC_STAT)).unwrap();
        assert_eq!(
            coverage(r),
            Some(Coverage::OlderBunny {
                when: at,
                this_start: false,
                problems: 1
            })
        );

        // The new bunny's own check replaces them: plain "checked" again.
        this_boot(r, "cccc", 0);
        began(r, "20261218-080000");
        let cfg = config(r, "packages = []\n");
        check(&cfg, r, "20261218-090000", false).unwrap();
        assert!(matches!(coverage(r), Some(Coverage::Checked { .. })));
    }

    #[test]
    fn started_reads_btime_only() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        assert_eq!(started(r), None);
        std::fs::create_dir_all(r.join("proc")).unwrap();
        std::fs::write(r.join(PROC_STAT), "cpu 1\nbtime 1797580800\n").unwrap();
        assert_eq!(started(r), Some(1_797_580_800));
        std::fs::write(r.join(PROC_STAT), "cpu 1\nbtime garbage\n").unwrap();
        assert_eq!(started(r), None);
    }

    #[test]
    fn with_elogind_a_switch_adds_the_sleep_hook() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("sbin")).unwrap();
        std::fs::write(r.join("sbin/openrc-run"), "").unwrap();
        apply(Some(Change::Add), r, false).unwrap();
        // No elogind: no hook, and nothing left to do.
        assert!(!r.join(SLEEP_HOOK_PATH).exists());
        assert!(!r.join("etc/elogind").exists(), "no folder made for it");
        assert_eq!(change(true, r), None);

        // elogind set up later (a desktop): the next switch adds the hook.
        std::fs::create_dir_all(r.join("etc/elogind")).unwrap();
        assert_eq!(change(true, r), Some(Change::Add));
        assert!(render(Change::Add).contains("after waking from sleep"));
        let said = apply(Some(Change::Add), r, false).unwrap().unwrap();
        assert!(said.contains("after waking from sleep"), "{said}");
        let hook = r.join(SLEEP_HOOK_PATH);
        assert_eq!(std::fs::read_to_string(&hook).unwrap(), SLEEP_HOOK);
        let mode = std::fs::metadata(&hook).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755, "elogind runs only what can be run");
        assert_eq!(change(true, r), None);
        // An older hook is replaced.
        std::fs::write(&hook, "#!/bin/sh\n").unwrap();
        assert_eq!(change(true, r), Some(Change::Add));
        apply(Some(Change::Add), r, false).unwrap();
        assert_eq!(change(true, r), None);

        // check = false takes both away.
        assert_eq!(change(false, r), Some(Change::Remove));
        apply(Some(Change::Remove), r, false).unwrap();
        assert!(!hook.exists());
        assert!(!r.join("etc/init.d").join(SERVICE).exists());
        assert_eq!(change(false, r), None);
        // Only the hook left (a service removed by hand): still removed.
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(&hook, SLEEP_HOOK).unwrap();
        assert_eq!(change(false, r), Some(Change::Remove));
    }

    #[test]
    fn the_sleep_hook_never_holds_up_waking() {
        // Only after waking, in the background, and always 0.
        assert!(SLEEP_HOOK.contains(r#"[ "$1" = post ] || exit 0"#));
        assert!(SLEEP_HOOK.contains("boot-check --quiet --after-sleep"));
        let run = SLEEP_HOOK
            .lines()
            .find(|l| !l.starts_with('#') && l.contains("boot-check"))
            .unwrap();
        assert!(run.trim_end().ends_with('&'), "{run}");
        let exits: Vec<&str> = SLEEP_HOOK
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("exit") || l.contains("|| exit"))
            .collect();
        assert!(exits.iter().all(|l| l.ends_with("exit 0")), "{exits:?}");
    }

    #[test]
    fn the_service_never_stops_a_start() {
        // Every way out of start() returns 0, and it runs last.
        assert!(SCRIPT.contains("after *"));
        assert!(SCRIPT.contains("boot-check --quiet"));
        let returns: Vec<&str> = SCRIPT
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("return"))
            .collect();
        assert_eq!(returns, ["return 0", "return 0"]);
    }
}
