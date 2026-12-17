//! `bunny install`: the questions, the preview and the confirmation. The
//! work itself is in `install/`.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{bail, Context};

use super::is_root;
use crate::apply::{self, Runner};
use crate::install::disks::{self, Disk};
use crate::install::first_config;
use crate::install::layout::{self, Choices};
use crate::install::questions;
use crate::install::system::Account;
use crate::interrupt;

/// What was given on the command line.
#[derive(Default)]
pub(crate) struct Args {
    pub disk: Option<String>,
    pub no_encrypt: bool,
    pub efi_size: Option<String>,
    pub swap: Option<String>,
    pub no_zram: bool,
    pub hibernate: bool,
    pub home_disk: Option<String>,
    pub ssh: bool,
    /// Stop so the config can be edited before it's applied.
    pub edit: bool,
    /// Your own config: a bunny.toml, or a git repository.
    pub config: Option<String>,
    pub dry_run: bool,
    /// Take the recommended setup without asking.
    pub recommended: bool,
    /// The account's answers, given instead of asked (the graphical
    /// installer gives them all).
    pub user: Option<String>,
    pub hostname: Option<String>,
    pub timezone: Option<String>,
    pub keymap: Option<String>,
    /// The software answers, given instead of asked.
    pub licenses: Option<crate::install::software::Licences>,
    pub compile_all: bool,
    pub loader: Option<crate::boot::Loader>,
    /// Write a config to change first, and stop (no disk is touched).
    pub new_config: Option<PathBuf>,
    /// The editor for --new-config and --edit.
    pub editor: Option<first_config::Editor>,
    /// Read the password from standard input instead of asking.
    pub password_stdin: bool,
    /// Ask nothing: no typing the disk's name, recommended answers for
    /// anything not given, and the account's answers must be given.
    pub yes: bool,
    /// Print the disks as JSON and stop.
    pub list_disks: bool,
    /// Read the list of disks from this file instead of lsblk (for testing).
    pub lsblk: Option<PathBuf>,
    /// Install onto what's mounted here instead of erasing a disk.
    pub mounted: Option<PathBuf>,
    /// Read what's mounted from this file instead of findmnt (for testing).
    pub findmnt: Option<PathBuf>,
}

/// Runs the install for real, or for a dry run: in plain words (each
/// step and what it does) by default, every command and file with
/// `--verbose`. A real install shows one line per step and keeps what the
/// tools print in its log (all of it on the screen too with `--verbose`).
fn runner_for(args: &Args) -> Box<dyn Runner> {
    let verbose = crate::VERBOSE.load(std::sync::atomic::Ordering::Relaxed);
    if !args.dry_run {
        Box::new(crate::install::quiet::QuietRunner::new(
            Box::new(apply::SystemRunner),
            verbose,
            Some(crate::install::quiet::log_path()),
        ))
    } else if verbose {
        Box::new(apply::PrintRunner)
    } else {
        Box::new(apply::StepsRunner)
    }
}

/// What a dry run will show, after the preview.
fn dry_run_note(erases: bool) -> String {
    let nothing = if erases {
        "nothing will be erased"
    } else {
        "nothing will be changed"
    };
    if crate::VERBOSE.load(std::sync::atomic::Ordering::Relaxed) {
        format!("\nThis is a dry run: {nothing}, and every command and file is only printed.")
    } else {
        format!(
            "\nThis is a dry run: {nothing}. Each step says what it would do\n\
             (add --verbose to see the exact commands and files)."
        )
    }
}

fn ask_line(question: &str) -> anyhow::Result<String> {
    print!("{question}");
    std::io::stdout().flush()?;
    match interrupt::read_line()? {
        Some(line) => Ok(line.trim().to_string()),
        None => bail!("Cancelled. Nothing was changed."),
    }
}

/// Reads a line without showing what's typed.
pub(super) fn ask_secret(question: &str) -> anyhow::Result<String> {
    print!("{question}");
    std::io::stdout().flush()?;
    let fd = libc::STDIN_FILENO;
    // SAFETY: termios is plain data; tcgetattr fills it in.
    let mut old: libc::termios = unsafe { std::mem::zeroed() };
    let is_tty = unsafe { libc::tcgetattr(fd, &mut old) } == 0;
    if is_tty {
        let mut quiet = old;
        quiet.c_lflag &= !libc::ECHO;
        quiet.c_lflag |= libc::ECHONL;
        // SAFETY: setting attributes read from the same terminal.
        unsafe { libc::tcsetattr(fd, libc::TCSANOW, &quiet) };
    }
    let line = interrupt::read_line();
    if is_tty {
        // SAFETY: as above, restoring what was there.
        unsafe { libc::tcsetattr(fd, libc::TCSANOW, &old) };
    }
    match line? {
        Some(l) => Ok(l.trim_end_matches(['\n', '\r']).to_string()),
        None => {
            println!();
            bail!("Cancelled. Nothing was changed.")
        }
    }
}

/// What bunny install says when the computer can't reach Gentoo's mirror.
const OFFLINE: &str = "This computer isn't online, and bunny install downloads the system, \
so nothing was changed.
  Ethernet: plug in the cable; it connects by itself in a few seconds.
  Wi-Fi:    run `bunny wifi`, pick the network and type its password.
Then start the install again.";

/// Whether Gentoo's mirror answers: a quick check (two tries, ten seconds
/// each), since the install downloads everything from it.
fn online() -> bool {
    std::process::Command::new("wget")
        .args([
            "-q",
            "--spider",
            "--timeout=10",
            "--tries=2",
            "https://distfiles.gentoo.org/",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Letters, digits and `-`, not starting or ending with `-`.
pub(crate) fn valid_hostname(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 63
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A time zone name like `America/Toronto`: a file under /usr/share/zoneinfo
/// when that's there to check (it is on the USB).
pub(crate) fn valid_timezone(name: &str, zoneinfo: &std::path::Path) -> bool {
    let shaped = !name.is_empty()
        && !name.starts_with('/')
        && !name
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/_-+".contains(c));
    shaped && (!zoneinfo.is_dir() || zoneinfo.join(name).is_file())
}

/// A console keyboard layout like `us`, `uk` or `de-latin1`.
pub(crate) fn valid_keymap(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// RAM size in MiB, from /proc/meminfo.
fn ram_mib() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb: u64 = info
        .lines()
        .find(|l| l.starts_with("MemTotal:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    // Rounded up to a whole GiB.
    Some(kb.div_ceil(1024 * 1024) * 1024)
}

fn find<'a>(disks: &'a [Disk], given: &str) -> Option<&'a Disk> {
    disks
        .iter()
        .find(|d| d.path == given || d.name == given || format!("/dev/{}", d.name) == given)
}

fn pick_disk(disks: &[Disk]) -> anyhow::Result<Disk> {
    let usable: Vec<&Disk> = disks.iter().filter(|d| d.unusable().is_none()).collect();
    println!("Disks on this computer:\n");
    for (i, d) in usable.iter().enumerate() {
        println!("  {}. {}", i + 1, d.describe());
    }
    for d in disks.iter().filter(|d| d.unusable().is_some()) {
        println!(
            "     {}   (can't use: {})",
            d.describe(),
            d.unusable().unwrap_or_default()
        );
    }
    match usable.len() {
        0 => bail!("{}", disks::none_usable(disks)),
        1 => {
            println!();
            Ok(usable[0].clone())
        }
        n => loop {
            let answer = ask_line(&format!("\nWhich disk? (1–{n}): "))?;
            match answer.parse::<usize>() {
                Ok(i) if (1..=n).contains(&i) => break Ok(usable[i - 1].clone()),
                _ => println!("Type a number from the list."),
            }
        },
    }
}

/// The preview's line about the config.
/// "What you'll get": the base system, and what comes after it. With your
/// own config, everything it lists (a desktop too, if it has one) comes in
/// the first switch, before you restart; the admin tool is the config's.
fn base_line(source: &first_config::Source) -> &'static str {
    match source {
        first_config::Source::Starter => {
            "  A minimal system: OpenRC, a kernel, networking, your account and bunny. \
             No desktop yet: adding one with bunny is the first thing the Guide shows."
        }
        _ => {
            "  A base system (OpenRC, a kernel, networking, your account and bunny), then \
             everything your config lists, a desktop included if it has one."
        }
    }
}

fn show_config_line(source: &first_config::Source, edit: bool) {
    let first = if edit { " (you edit it first)" } else { "" };
    match source {
        first_config::Source::Starter => println!(
            "{}",
            crate::progress::say(&format!(
                "  A starter config in /etc/bunny/bunny.toml, applied before you restart{first}."
            ))
        ),
        first_config::Source::File(path) => println!(
            "  Your config from {}, applied before you restart{first}.",
            path.display()
        ),
        first_config::Source::Repo { url, .. } => {
            println!("  Your config from {url}, applied before you restart{first}.")
        }
    }
}

/// `--mounted`: install onto what you mounted yourself. Nothing is erased.
fn mounted_flow(
    args: &Args,
    folder: &std::path::Path,
    source: &first_config::Source,
) -> anyhow::Result<Option<(Choices, String)>> {
    use crate::install::mounted::{self, Mounted};
    let json = match &args.findmnt {
        Some(file) => std::fs::read_to_string(file)
            .with_context(|| format!("Couldn't read {}", file.display()))?,
        None => apply::SystemRunner
            .output(&mounted::findmnt_cmd(folder))?
            .with_context(|| {
                format!(
                    "Nothing is mounted at {0}. Mount the system's partition there, and the\n  \
                     EFI partition at {0}/boot, then run this again.",
                    folder.display()
                )
            })?,
    };
    let mounts = mounted::parse_findmnt(&json, folder)?;
    let mut luks = Vec::new();
    for m in &mounts {
        if !m.device.starts_with("/dev/mapper/") || args.findmnt.is_some() {
            continue;
        }
        if let Some(out) = apply::SystemRunner.output(&mounted::lsblk_inverse_cmd(&m.device))? {
            if let Some(uuid) = mounted::parse_luks(&out) {
                if !luks.contains(&uuid) {
                    // The system's own first, so it's unlocked first.
                    if m.target == "/" {
                        luks.insert(0, uuid);
                    } else {
                        luks.push(uuid);
                    }
                }
            }
        }
    }
    let mut found = Mounted { mounts, luks };
    let leftovers = mounted::leftovers(folder, &found);
    let review = mounted::review(&found, folder, &leftovers)?;

    println!("Installing onto what's mounted at {}:", folder.display());
    for m in &found.mounts {
        println!("  {}", m.describe());
    }
    for note in &review.notes {
        println!("\n  ⚠ {note}");
    }
    if review.offer_subvolumes {
        let answer = ask_line("\nMake the standard subvolumes first, for undo? [Y/n] ")?;
        if !answer.eq_ignore_ascii_case("n") && !answer.eq_ignore_ascii_case("no") {
            let mut runner: Box<dyn Runner> = runner_for(args);
            found = mounted::add_subvolumes(&found, folder, runner.as_mut())?;
            println!("✓ Made the subvolumes. Now mounted:");
            for m in &found.mounts {
                println!("  {}", m.describe());
            }
        }
    }
    let root = found.get("/").map(|m| m.device.clone()).unwrap_or_default();
    let choices = Choices {
        disk: root.clone(),
        encrypt: !found.luks.is_empty(),
        mnt: folder.to_path_buf(),
        mounted: Some(found),
        intel_cpu: crate::microcode::intel_cpu(std::path::Path::new("/")),
        ..Default::default()
    };
    println!("\nWhat you'll get:");
    println!(
        "{}",
        crate::progress::say(&format!(
            "  A minimal system: OpenRC, a kernel, networking, your account and \
         bunny. Nothing is erased or formatted: bunny only writes into {}.",
            folder.display()
        ))
    );
    show_config_line(source, args.edit);
    if args.dry_run {
        println!("{}", dry_run_note(false));
    } else {
        let answer = ask_line("\nInstall Bunny Linux there? [y/N] ")?;
        if !answer.eq_ignore_ascii_case("y") && !answer.eq_ignore_ascii_case("yes") {
            println!("Nothing was changed.");
            return Ok(None);
        }
    }
    Ok(Some((choices, folder.display().to_string())))
}
/// The usual install: pick a disk, see what's erased, confirm. Returns the
/// choices, or None if you didn't confirm.
fn erase_disk_flow(
    args: &Args,
    source: &first_config::Source,
) -> anyhow::Result<Option<(Choices, String)>> {
    let json = disks_json(args)?;
    let all = disks::parse(&json)?;

    let disk = match &args.disk {
        Some(given) => match find(&all, given) {
            Some(d) => d.clone(),
            None => bail!(
                "There's no disk called {given}. Run bunny install without --disk to see them."
            ),
        },
        None => pick_disk(&all)?,
    };
    if let Some(why) = disk.unusable() {
        bail!("{} can't be used: {why}.", disk.path);
    }
    let home_disk = match &args.home_disk {
        None => None,
        Some(given) => {
            let Some(d) = find(&all, given) else {
                bail!("There's no disk called {given} for /home.");
            };
            if d.path == disk.path {
                bail!("/home needs a different disk from the system's.");
            }
            if let Some(why) = d.unusable() {
                bail!("{} can't be used for /home: {why}.", d.path);
            }
            Some(d.clone())
        }
    };

    let mut choices = Choices {
        disk: disk.path.clone(),
        encrypt: !args.no_encrypt,
        zram: !args.no_zram,
        home_disk: home_disk.as_ref().map(|d| d.path.clone()),
        loader: args.loader.unwrap_or_default(),
        intel_cpu: crate::microcode::intel_cpu(std::path::Path::new("/")),
        ..Default::default()
    };
    let ram = ram_mib();
    if let Some(size) = &args.efi_size {
        choices.efi_mib = layout::parse_size(size)
            .filter(|m| *m >= 512)
            .with_context(|| {
                format!("--efi-size: \"{size}\" isn't a size of at least 512M (try 2G)")
            })?;
    }
    if let Some(size) = &args.swap {
        choices.swap_mib = layout::parse_size(size)
            .with_context(|| format!("--swap: \"{size}\" isn't a size (try 8G)"))?;
    }
    if args.hibernate {
        choices.hibernate = true;
        if choices.swap_mib == 0 {
            // Hibernating writes memory to the swapfile, so it needs to fit.
            choices.swap_mib = ram.unwrap_or(8192);
        }
    }

    // The questions the options above didn't answer: use the recommended
    // setup, or encrypt and swap one at a time.
    let given = questions::Given {
        recommended: args.recommended || args.yes,
        no_encrypt: args.no_encrypt,
        swap: args.swap.is_some() || args.hibernate || args.no_zram,
    };
    questions::ask(&mut choices, &given, ram, &mut |q: &str| ask_line(q))?;
    let others: Vec<&Disk> = all
        .iter()
        .filter(|d| d.path != disk.path && d.unusable().is_none())
        .collect();
    let home_disk = choices
        .home_disk
        .as_ref()
        .and_then(|p| all.iter().find(|d| &d.path == p))
        .cloned();

    // The preview: exactly what goes, and what you get.
    println!("\nThis ERASES everything on {}:", disk.describe());
    for line in disk.contents() {
        println!("  - {line}");
    }
    if let Some(home) = &home_disk {
        println!("\nAnd everything on {} (for /home):", home.describe());
        for line in home.contents() {
            println!("  - {line}");
        }
    }
    println!("\nWhat you'll get:");
    for line in choices.summary() {
        println!("  {line}");
    }
    println!("{}", crate::progress::say(base_line(source)));
    let untouched: Vec<&str> = others
        .iter()
        .filter(|d| Some(&d.path) != choices.home_disk.as_ref())
        .map(|d| d.name.as_str())
        .collect();
    if !untouched.is_empty() {
        println!("  Not touched: {}.", untouched.join(", "));
    }
    show_config_line(source, args.edit);
    if let Some(command) =
        questions::repeat_command(&choices, home_disk.as_ref().map(|d| d.name.as_str()))
    {
        println!("\nTo repeat this on another computer:\n  {command}");
    }

    if args.dry_run {
        println!("{}", dry_run_note(true));
    } else if args.yes {
        println!("\n--yes: not asking to type the disk's name.");
    } else {
        println!("\nThis can't be undone.");
        let answer = ask_line(&format!(
            "To erase {} and install, type its name ({}): ",
            disk.path, disk.name
        ))?;
        if answer != disk.name && answer != disk.path {
            println!("That's not the disk's name, so nothing was changed.");
            return Ok(None);
        }
    }

    Ok(Some((choices, disk.path.clone())))
}

/// One of the account's answers: the option's value if given (checked),
/// otherwise asked until it's valid. With `--yes` nothing is asked: a
/// missing answer takes `default`, or is an error if there's none.
fn answer(
    given: Option<&str>,
    yes: bool,
    option: &str,
    question: &str,
    default: Option<&str>,
    problem: impl Fn(&str) -> Option<String>,
) -> anyhow::Result<String> {
    if let Some(value) = given {
        match problem(value) {
            None => return Ok(value.to_string()),
            Some(why) => bail!("{option} \"{value}\": {why}"),
        }
    }
    if yes {
        return match default {
            Some(d) => Ok(d.to_string()),
            None => bail!("--yes needs {option} too."),
        };
    }
    loop {
        let name = ask_line(question)?;
        let name = match (name.is_empty(), default) {
            (true, Some(d)) => d.to_string(),
            _ => name,
        };
        match problem(&name) {
            None => return Ok(name),
            Some(why) => println!(
                "{}",
                crate::progress::wrap(&why, "", "", crate::progress::MESSAGE_WIDTH)
            ),
        }
    }
}

/// The time zone database the answers are checked against.
const ZONEINFO: &str = "/usr/share/zoneinfo";

fn hostname_problem(name: &str) -> Option<String> {
    (!valid_hostname(name))
        .then(|| "Use letters, digits and -, like laptop or my-desktop.".to_string())
}

fn timezone_problem(name: &str, zoneinfo: &std::path::Path) -> Option<String> {
    (!valid_timezone(name, zoneinfo))
        .then(|| "That isn't a time zone name. Use Region/City, like America/Toronto.".to_string())
}

fn keymap_problem(name: &str) -> Option<String> {
    (!valid_keymap(name)).then(|| "Use a layout name like us, uk, de or fr.".to_string())
}

/// Checks the account's answers given as options (and what `--yes` needs)
/// before anything else, so a refused `--user sudo` stops the install
/// before the disk is chosen and its erase summary confirmed, not after
/// (December 13). The same checks run again when the answers are used.
fn check_given(args: &Args, zoneinfo: &std::path::Path) -> anyhow::Result<()> {
    let timezone = |name: &str| timezone_problem(name, zoneinfo);
    type Problem<'a> = &'a dyn Fn(&str) -> Option<String>;
    // (the option's value, its name, whether it has a default, its check)
    let checks: [(Option<&str>, &str, bool, Problem); 4] = [
        (
            args.user.as_deref(),
            "--user",
            false,
            &crate::install::names::username_problem,
        ),
        (
            args.hostname.as_deref(),
            "--hostname",
            false,
            &hostname_problem,
        ),
        (args.timezone.as_deref(), "--timezone", true, &timezone),
        (args.keymap.as_deref(), "--keymap", true, &keymap_problem),
    ];
    for (given, option, has_default, problem) in checks {
        match given {
            Some(value) => {
                if let Some(why) = problem(value) {
                    bail!("{option} \"{value}\": {why}");
                }
            }
            None if args.yes && !has_default => bail!("--yes needs {option} too."),
            None => {}
        }
    }
    if args.yes && !args.dry_run && !args.password_stdin {
        bail!("{}", YES_NEEDS_PASSWORD);
    }
    Ok(())
}

const YES_NEEDS_PASSWORD: &str =
    "--yes needs the password too: give it on standard input with --password-stdin.";

/// A yes-or-no check as `answer`'s problem: `hint` when it says no.
#[cfg(test)]
fn rule<'a>(
    valid: impl Fn(&str) -> bool + 'a,
    hint: &'a str,
) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| (!valid(name)).then(|| hint.to_string())
}

/// The password, as one line on standard input (`--password-stdin`, used by
/// the graphical installer). The same rules as typed: not empty; short is
/// allowed.
fn password_from_stdin() -> anyhow::Result<String> {
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .context("Couldn't read the password from standard input")?;
    let password = line.trim_end_matches(['\n', '\r']).to_string();
    if password.is_empty() {
        bail!("The password can't be empty.");
    }
    Ok(password)
}

/// The disks as JSON, for the graphical installer: each one's name, path,
/// a description, and why it can't be used (or null).
fn list_disks_json(args: &Args) -> anyhow::Result<String> {
    let all = disks::parse(&disks_json(args)?)?;
    let list: Vec<serde_json::Value> = all
        .iter()
        .map(|d| {
            serde_json::json!({
                "name": d.name,
                "path": d.path,
                "describe": d.describe(),
                "size": d.size,
                "contents": d.contents(),
                "unusable": d.unusable(),
            })
        })
        .collect();
    Ok(serde_json::to_string_pretty(&list)?)
}

/// lsblk's answer, or `--lsblk`'s file.
fn disks_json(args: &Args) -> anyhow::Result<String> {
    match &args.lsblk {
        Some(file) => std::fs::read_to_string(file)
            .with_context(|| format!("Couldn't read {}", file.display())),
        None => apply::SystemRunner
            .output(
                &disks::LSBLK
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>(),
            )?
            .context("Couldn't list the disks (lsblk failed)"),
    }
}

/// Whether a config (or its host file for `host`) says `loader` under
/// `[boot]` itself, rather than leaving it to the default.
fn says_loader(file: &std::path::Path, host: &str) -> bool {
    let has = |path: &std::path::Path| {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| t.parse::<toml::Table>().ok())
            .and_then(|t| t.get("boot")?.as_table()?.get("loader").cloned())
            .is_some()
    };
    has(file) || has(&crate::config::host_path(file, host))
}

/// The boot menu when installing from your own config. A config that says
/// `loader` itself decides, and `--loader` must agree (the installed
/// system's config is what later switches read, so a different menu there
/// would be refused at the first switch). A config that doesn't say follows
/// `--loader`; the install then writes it to the computer's host file.
fn loader_from_config(
    flag: Option<crate::boot::Loader>,
    config: crate::boot::Loader,
    config_says: bool,
) -> anyhow::Result<crate::boot::Loader> {
    match flag {
        Some(given) if !config_says => Ok(given),
        Some(given) if given != config => bail!(
            "--loader {} doesn't match your config, which says {}. Change one of them: \
             `loader = \"{}\"` under [boot] in the config, or leave --loader out to \
             follow the config.",
            given.name().to_lowercase(),
            config.name(),
            given.name().to_lowercase()
        ),
        _ => Ok(config),
    }
}

pub(crate) fn install_cmd(args: Args) -> anyhow::Result<ExitCode> {
    if args.list_disks {
        println!("{}", list_disks_json(&args)?);
        return Ok(ExitCode::SUCCESS);
    }
    let zoneinfo = std::path::Path::new(ZONEINFO);
    // The answers given as options, before any question or disk.
    check_given(&args, zoneinfo)?;
    if let Some(file) = &args.new_config {
        return new_config(&args, file);
    }
    if !args.dry_run {
        if !is_root() {
            bail!(
                "bunny install needs to run as root.\n  \
                 On the Bunny Linux USB you already are; elsewhere, use sudo."
            );
        }
        if !std::path::Path::new("/sys/firmware/efi").is_dir() {
            bail!(
                "This computer started the USB in the old BIOS mode, but Bunny Linux needs UEFI.\n  \
                 Restart, open the boot menu (often F12, F11 or Esc) and pick the USB entry\n  \
                 that starts with \"UEFI\"."
            );
        }
        // Before any question, so an offline install never erases a disk
        // and then waits forever (December 12, the graphical installer on
        // the G16, with no Wi-Fi joined).
        if !online() {
            bail!("{}", OFFLINE);
        }
        // The stage3's signature is checked after the disk is prepared, so
        // what that check needs is looked for now, before anything changes.
        if let Some(problem) = crate::install::signature::missing(
            &crate::install::signature::key_path(),
            std::env::var_os("PATH").as_deref(),
        ) {
            bail!("{problem}");
        }
    }

    // Your own config is fetched and checked before anything is erased.
    let mut check_runner: Box<dyn Runner> = runner_for(&args);
    let mut source = first_config::prepare(args.config.as_deref(), check_runner.as_mut())?;

    let found = match &args.mounted {
        Some(folder) => mounted_flow(&args, folder, &source)?,
        None => erase_disk_flow(&args, &source)?,
    };
    let Some((mut choices, target)) = found else {
        return Ok(ExitCode::SUCCESS);
    };

    // The account: asked, or given as options.
    println!();
    let username = answer(
        args.user.as_deref(),
        args.yes,
        "--user",
        "Your user name (lowercase, e.g. you): ",
        None,
        crate::install::names::username_problem,
    )?;
    let hostname = answer(
        args.hostname.as_deref(),
        args.yes,
        "--hostname",
        "A name for this computer (e.g. laptop): ",
        None,
        hostname_problem,
    )?;
    let timezone = answer(
        args.timezone.as_deref(),
        args.yes,
        "--timezone",
        "Time zone (e.g. America/Toronto, Europe/London; Enter for UTC): ",
        Some("UTC"),
        |name| timezone_problem(name, zoneinfo),
    )?;
    let keymap = answer(
        args.keymap.as_deref(),
        args.yes,
        "--keymap",
        "Keyboard layout (e.g. us, uk, de, fr; Enter for us): ",
        Some("us"),
        keymap_problem,
    )?;
    // Licences, and ready-made or compiled. Your own config already says
    // both, so they're only asked for the starter one.
    if matches!(source, first_config::Source::Starter) {
        let given = crate::install::software::Given {
            licences: args.licenses,
            compile_all: args.compile_all,
            // --recommended is about the disk; only --yes (ask nothing)
            // also takes these answers' defaults.
            recommended: args.yes,
        };
        choices.software = crate::install::software::ask(given, &mut |q: &str| ask_line(q))?;
        println!("\nSoftware: {}.", choices.software.summary());
    }
    // --edit: change the starter config now, before anything is installed,
    // so the install follows your edits from the first package. The same
    // as --new-config and --config in one command.
    let mut edit_after = args.edit;
    if args.edit && matches!(source, first_config::Source::Starter) && !args.dry_run {
        let account = Account {
            username: username.clone(),
            hostname: hostname.clone(),
            ssh: args.ssh,
            timezone: timezone.clone(),
            keymap: keymap.clone(),
        };
        let dir = std::env::temp_dir().join("bunny-install-config");
        std::fs::create_dir_all(&dir)?;
        let file = dir.join("bunny.toml");
        std::fs::write(
            &file,
            starter_text(&account, choices.software, choices.loader),
        )
        .with_context(|| format!("Couldn't write {}", file.display()))?;
        first_config::edit_with(
            &file,
            &hostname,
            &first_config::editor(args.editor),
            &mut apply::SystemRunner,
        )?;
        let cfg = crate::config::Config::load_for_host(&file, Some(&hostname))?;
        choices.own = Some(crate::install::software::from_config(&cfg));
        choices.loader =
            loader_from_config(args.loader, cfg.boot.loader, says_loader(&file, &hostname))?;
        source = first_config::Source::File(file);
        edit_after = false;
    } else if let Some(file) = first_config::config_file(&source) {
        // Your own config: followed from the very first package, not only
        // after its first switch (its licences, compiling, its kernel).
        let cfg = crate::config::Config::load_for_host(&file, Some(&hostname))?;
        let own = crate::install::software::from_config(&cfg);
        println!(
            "\nFrom your config: {}; licences {}{}.",
            if own.compile {
                "everything compiled on this computer"
            } else {
                "ready-made programs"
            },
            own.accept_license,
            own.cflags
                .as_deref()
                .map(|f| format!("; compiler options {f}"))
                .unwrap_or_default()
        );
        if args.licenses.is_some() || args.compile_all {
            println!(
                "Note: --licenses and --compile-all are for the starter config; yours decides."
            );
        }
        choices.own = Some(own);
        let says = says_loader(&file, &hostname);
        choices.loader = loader_from_config(args.loader, cfg.boot.loader, says)?;
        if choices.loader == crate::boot::Loader::Limine {
            println!(
                "Boot menu: Limine{}.",
                if says {
                    " (from your config)"
                } else {
                    " (--loader)"
                }
            );
        }
    }
    let password = if args.password_stdin && !args.dry_run {
        password_from_stdin()?
    } else if args.yes && !args.dry_run {
        bail!("{}", YES_NEEDS_PASSWORD);
    } else {
        ask_password(args.dry_run, choices.encrypt, &mut ask_secret)?
    };

    let account = Account {
        username,
        hostname,
        ssh: args.ssh,
        timezone,
        keymap,
    };
    let mut runner: Box<dyn Runner> = runner_for(&args);
    let finished = crate::install::run(
        &choices,
        &account,
        &password,
        &source,
        edit_after,
        runner.as_mut(),
    )?;

    if args.dry_run {
        println!("\n✓ Dry run finished. Nothing was changed.");
    } else {
        println!("\n✓ Bunny Linux is installed on {target}.");
        if finished.switched {
            println!(
                "Your config is in /etc/bunny/bunny.toml (and this computer's settings in\n\
                 /etc/bunny/hosts/{}.toml). It's already applied: bunny status shows ✓.",
                account.hostname
            );
        }
        println!("Next:");
        println!("  1. Restart: reboot");
        println!("  2. Take out the USB drive when the screen goes dark.");
        if choices.encrypt {
            println!(
                "  3. Type your password to unlock the disk, then log in as {}.",
                account.username
            );
        } else {
            println!("  3. Log in as {}.", account.username);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The questions a starter config needs: user name, computer name, and the
/// two software questions.
fn starter_answers(args: &Args) -> anyhow::Result<(Account, crate::install::software::Software)> {
    let username = answer(
        args.user.as_deref(),
        args.yes,
        "--user",
        "Your user name (lowercase, e.g. you): ",
        None,
        crate::install::names::username_problem,
    )?;
    let hostname = answer(
        args.hostname.as_deref(),
        args.yes,
        "--hostname",
        "A name for this computer (e.g. laptop): ",
        None,
        hostname_problem,
    )?;
    let software = crate::install::software::ask(
        crate::install::software::Given {
            licences: args.licenses,
            compile_all: args.compile_all,
            recommended: args.yes,
        },
        &mut |q: &str| ask_line(q),
    )?;
    let account = Account {
        username,
        hostname,
        ssh: args.ssh,
        timezone: args.timezone.clone().unwrap_or_else(|| "UTC".into()),
        keymap: args.keymap.clone().unwrap_or_else(|| "us".into()),
    };
    Ok((account, software))
}

/// The config, written from the starter questions, for `--new-config`
/// and an early `--edit`. Compiling everything puts its `[build]` here too,
/// since there's no host file yet.
fn starter_text(
    account: &Account,
    software: crate::install::software::Software,
    loader: crate::boot::Loader,
) -> String {
    let mut text = crate::install::starter::config(account, software);
    if loader == crate::boot::Loader::Limine {
        // --loader limine: said in the config, so `--config` follows it.
        text = text.replacen(
            "[boot]\nundo_entry = true\n",
            "[boot]\nundo_entry = true\n# The boot menu, chosen at install: \"grub\" or \"limine\".\nloader = \"limine\"\n",
            1,
        );
    }
    if let Some(build) = software.host_build() {
        text.push_str(&build);
    }
    text
}

/// `bunny install --new-config FILE`: write a config to change by hand
/// first, open it, check it, and say how to install from it. No disk is
/// touched, and it doesn't need root.
fn new_config(args: &Args, file: &std::path::Path) -> anyhow::Result<ExitCode> {
    if file.exists() {
        bail!(
            "{} already exists, so bunny didn't write over it.\n  \
             Install from it with: bunny install --config {}\n  \
             Or pick another name for a new one.",
            file.display(),
            file.display()
        );
    }
    println!("A config to change by hand before installing. Nothing is erased now.\n");
    let (account, software) = starter_answers(args)?;
    let text = starter_text(&account, software, args.loader.unwrap_or_default());
    if let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("Couldn't create {}", dir.display()))?;
    }
    std::fs::write(file, text).with_context(|| format!("Couldn't write {}", file.display()))?;
    println!("\n✓ Wrote {}.", file.display());
    if !args.yes {
        let editor = first_config::editor(args.editor);
        first_config::edit_with(file, &account.hostname, &editor, &mut apply::SystemRunner)?;
    }
    println!(
        "\nNext, see what the install will do:\n  bunny install --dry-run --config {f}\n\
         and install from it:\n  bunny install --config {f}\n\
         It follows the file from the very first package (licences, compiling, the kernel).",
        f = file.display()
    );
    Ok(ExitCode::SUCCESS)
}

/// Shorter than this, a password gets a warning (not a refusal).
const SHORT_PASSWORD: usize = 8;

#[derive(Debug, PartialEq)]
enum PasswordCheck {
    Empty,
    /// Allowed, with this advice first.
    Short(String),
    Fine,
}

/// Whether a password is long enough. A short one is your choice: bunny
/// says why a longer one is safer and carries on.
fn password_check(password: &str) -> PasswordCheck {
    let length = password.chars().count();
    if length == 0 {
        PasswordCheck::Empty
    } else if length < SHORT_PASSWORD {
        PasswordCheck::Short(format!(
            "⚠ That's short ({length} character{}), so it's easy to guess. A longer one is\n  \
             safer: {SHORT_PASSWORD} characters or more, or a few words together. Type it again to keep\n  \
             it, or press Enter to choose another.",
            if length == 1 { "" } else { "s" }
        ))
    } else {
        PasswordCheck::Fine
    }
}

/// Stands in for the password on a dry run, which encrypts nothing and sets
/// no password (and never shows or writes it).
const DRY_RUN_PASSWORD: &str = "dry-run";

/// The account's (and the disk's) password, asked twice. A short one gets a
/// warning, not a refusal. A dry run doesn't ask: nothing is encrypted and no
/// account is made.
fn ask_password(
    dry_run: bool,
    encrypt: bool,
    ask: &mut dyn FnMut(&str) -> anyhow::Result<String>,
) -> anyhow::Result<String> {
    if dry_run {
        println!(
            "{}",
            crate::progress::say(
                "\nPassword: not asked on a dry run (nothing is encrypted and no account is made)."
            )
        );
        return Ok(DRY_RUN_PASSWORD.to_string());
    }
    if encrypt {
        println!(
            "{}",
            crate::progress::say("\nOne password, for your account and for unlocking the disk when the computer starts.")
        );
    }
    loop {
        let first = ask("Password: ")?;
        let short = match password_check(&first) {
            PasswordCheck::Empty => {
                println!("The password can't be empty.");
                continue;
            }
            PasswordCheck::Short(advice) => {
                println!("{advice}");
                true
            }
            PasswordCheck::Fine => false,
        };
        let again = ask("Again: ")?;
        if again == first {
            return Ok(first);
        }
        if !(short && again.is_empty()) {
            println!("Those didn't match. Try again.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_usb_drive_says_where_to_look() {
        // lsblk on a computer whose own disk isn't seen: only the live USB.
        let usb = include_str!("../../tests/fixtures/lsblk-only-usb.json");
        let disks = disks::parse(usb).unwrap();
        let err = pick_disk(&disks).unwrap_err().to_string();
        assert!(err.contains("left out on purpose"), "{err}");
        assert!(err.contains("lsblk"), "{err}");
    }

    #[test]
    fn a_given_answer_is_checked_and_never_asked() {
        let ok = |n: &str| n == "you";
        assert_eq!(
            answer(Some("you"), false, "--user", "?", None, rule(ok, "hint")).unwrap(),
            "you"
        );
        let err = answer(
            Some("Root"),
            true,
            "--user",
            "?",
            None,
            rule(ok, "Use lowercase."),
        )
        .unwrap_err()
        .to_string();
        assert_eq!(err, "--user \"Root\": Use lowercase.");
    }

    #[test]
    fn a_given_user_name_gets_the_reason_it_is_refused() {
        // What the graphical installer shows: bunny's own words.
        let err = answer(
            Some("sudo"),
            true,
            "--user",
            "?",
            None,
            crate::install::names::username_problem,
        )
        .unwrap_err()
        .to_string();
        assert_eq!(
            err,
            "--user \"sudo\": `sudo` is the name of a command, so `sudo reboot` would look \
             like it's about your account. Pick another name."
        );
    }

    #[test]
    fn given_answers_are_refused_before_any_disk_is_shown() {
        // December 13: `--user sudo` was refused only after the erase
        // summary and typing the disk's name. Now install_cmd checks the
        // options first, before lsblk or any question.
        let zoneinfo = tempfile::tempdir().unwrap();
        std::fs::write(zoneinfo.path().join("UTC"), "").unwrap();
        let z = zoneinfo.path();
        let args = |f: &dyn Fn(&mut Args)| {
            let mut a = Args {
                user: Some("you".into()),
                hostname: Some("laptop".into()),
                ..Args::default()
            };
            f(&mut a);
            check_given(&a, z).map_err(|e| e.to_string())
        };
        assert_eq!(args(&|_| {}), Ok(()));
        assert_eq!(
            args(&|a| a.user = Some("sudo".into())).unwrap_err(),
            "--user \"sudo\": `sudo` is the name of a command, so `sudo reboot` would look \
             like it's about your account. Pick another name."
        );
        assert!(args(&|a| a.hostname = Some("my laptop".into()))
            .unwrap_err()
            .starts_with("--hostname \"my laptop\": Use letters"));
        assert!(args(&|a| a.timezone = Some("Mars/Base".into()))
            .unwrap_err()
            .starts_with("--timezone \"Mars/Base\": That isn't a time zone"));
        assert!(args(&|a| a.keymap = Some("u s".into()))
            .unwrap_err()
            .starts_with("--keymap \"u s\""));
        // Not given and not --yes: asked later, nothing to check now.
        assert_eq!(args(&|a| a.user = None), Ok(()));
        // --yes needs the user, the computer's name and the password.
        assert_eq!(
            args(&|a| {
                a.yes = true;
                a.user = None;
            })
            .unwrap_err(),
            "--yes needs --user too."
        );
        assert_eq!(args(&|a| a.yes = true).unwrap_err(), YES_NEEDS_PASSWORD);
        assert_eq!(
            args(&|a| {
                a.yes = true;
                a.password_stdin = true;
            }),
            Ok(())
        );
        // A dry run has no password.
        assert_eq!(
            args(&|a| {
                a.yes = true;
                a.dry_run = true;
            }),
            Ok(())
        );
    }

    #[test]
    fn yes_takes_defaults_and_needs_the_rest() {
        let any = |_: &str| None;
        assert_eq!(
            answer(None, true, "--timezone", "?", Some("UTC"), any).unwrap(),
            "UTC"
        );
        let err = answer(None, true, "--user", "?", None, any)
            .unwrap_err()
            .to_string();
        assert_eq!(err, "--yes needs --user too.");
    }

    #[test]
    fn a_short_password_is_a_warning_not_a_refusal() {
        let PasswordCheck::Short(advice) = password_check("bunny") else {
            panic!("a short password should be allowed, with a warning");
        };
        assert!(advice.contains("(5 characters)"), "{advice}");
        assert!(advice.contains("easy to guess"), "{advice}");
        assert!(advice.contains("a few words together"), "{advice}");
        assert!(advice.contains("press Enter to choose another"), "{advice}");
        assert!(
            matches!(password_check("x"), PasswordCheck::Short(a) if a.contains("(1 character)"))
        );
        // Characters, not bytes: "éééé" is 4 characters (8 bytes).
        assert!(matches!(password_check("éééé"), PasswordCheck::Short(_)));
        assert_eq!(password_check("correct horse"), PasswordCheck::Fine);
        assert_eq!(password_check("12345678"), PasswordCheck::Fine);
        assert_eq!(password_check(""), PasswordCheck::Empty);
    }

    #[test]
    fn a_dry_run_doesnt_ask_for_a_password() {
        let mut never = |q: &str| -> anyhow::Result<String> {
            panic!("a dry run asked \"{q}\"");
        };
        assert_eq!(
            ask_password(true, true, &mut never).unwrap(),
            DRY_RUN_PASSWORD
        );
        assert_eq!(
            ask_password(true, false, &mut never).unwrap(),
            DRY_RUN_PASSWORD
        );
    }

    #[test]
    fn a_real_install_asks_twice() {
        let mut answers = vec![
            "different",
            "a good password",
            "a good password",
            "a good password",
        ]
        .into_iter();
        let mut asked = Vec::new();
        let mut ask = |q: &str| -> anyhow::Result<String> {
            asked.push(q.to_string());
            Ok(answers.next().unwrap().to_string())
        };
        assert_eq!(
            ask_password(false, true, &mut ask).unwrap(),
            "a good password"
        );
        assert_eq!(asked, ["Password: ", "Again: ", "Password: ", "Again: "]);
    }

    #[test]
    fn a_new_config_says_both_answers_and_parses() {
        use crate::install::software::{Build, Licences, Software};
        let account = Account {
            username: "you".into(),
            hostname: "laptop".into(),
            ssh: false,
            timezone: "UTC".into(),
            keymap: "us".into(),
        };
        let compile = Software {
            licences: Licences::All,
            build: Build::CompileAll,
        };
        let text = starter_text(&account, compile, crate::boot::Loader::Grub);
        let cfg = crate::config::Config::parse(&text).unwrap_or_else(|e| panic!("{e:#}\n{text}"));
        let own = crate::install::software::from_config(&cfg);
        assert!(own.compile && own.accept_license == "*", "{own:?}");
        assert_eq!(own.kernel, "sys-kernel/gentoo-kernel");
        // The recommended answers add no [build] at all.
        let plain = starter_text(
            &account,
            crate::install::software::Software::default(),
            crate::boot::Loader::Grub,
        );
        assert!(!plain.contains("[build]"));
        assert_eq!(
            crate::install::software::from_config(&crate::config::Config::parse(&plain).unwrap()),
            Software::default().applied()
        );
    }

    #[test]
    fn a_new_config_never_writes_over_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("bunny.toml");
        std::fs::write(&file, "mine").unwrap();
        let args = Args {
            new_config: Some(file.clone()),
            ..Args::default()
        };
        let err = new_config(&args, &file).unwrap_err().to_string();
        assert!(err.contains("already exists"), "{err}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine");
    }

    #[test]
    fn checks_names() {
        assert!(valid_hostname("laptop"));
        assert!(valid_hostname("my-desktop2"));
        assert!(!valid_hostname("-laptop"));
        assert!(!valid_hostname("lap top"));
        assert!(!valid_hostname(""));
    }

    #[test]
    fn checks_time_zones_and_keyboards() {
        let zoneinfo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(zoneinfo.path().join("America")).unwrap();
        std::fs::write(zoneinfo.path().join("America/Toronto"), "").unwrap();
        std::fs::write(zoneinfo.path().join("UTC"), "").unwrap();
        assert!(valid_timezone("America/Toronto", zoneinfo.path()));
        assert!(valid_timezone("UTC", zoneinfo.path()));
        assert!(!valid_timezone("America/Atlantis", zoneinfo.path()));
        assert!(!valid_timezone("../etc/passwd", zoneinfo.path()));
        assert!(!valid_timezone("/UTC", zoneinfo.path()));
        // Without zoneinfo to check against, the shape is enough.
        let none = std::path::Path::new("/nonexistent");
        assert!(valid_timezone("Europe/London", none));
        assert!(!valid_timezone("Europe London", none));
        assert!(valid_keymap("us") && valid_keymap("de-latin1"));
        assert!(!valid_keymap("") && !valid_keymap("us uk") && !valid_keymap("a/b"));
    }

    #[test]
    fn a_config_that_doesn_t_say_its_boot_menu_follows_loader() {
        use crate::boot::Loader::{Grub, Limine};
        // The config says nothing: --loader decides.
        assert_eq!(
            loader_from_config(Some(Limine), Grub, false).unwrap(),
            Limine
        );
        assert_eq!(loader_from_config(None, Grub, false).unwrap(), Grub);
        // It says: it decides, and --loader must agree.
        assert_eq!(loader_from_config(None, Limine, true).unwrap(), Limine);
        assert_eq!(
            loader_from_config(Some(Limine), Limine, true).unwrap(),
            Limine
        );
        let err = loader_from_config(Some(Limine), Grub, true)
            .unwrap_err()
            .to_string();
        assert!(err.contains("doesn't match your config"), "{err}");
    }

    #[test]
    fn a_new_config_with_limine_says_so_and_reads_back() {
        let account = Account {
            username: "you".into(),
            hostname: "laptop".into(),
            ssh: false,
            timezone: "UTC".into(),
            keymap: "us".into(),
        };
        let text = starter_text(
            &account,
            crate::install::software::Software::default(),
            crate::boot::Loader::Limine,
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("bunny.toml");
        std::fs::write(&file, &text).unwrap();
        let cfg = crate::config::Config::load(&file).unwrap_or_else(|e| panic!("{e:#}\n{text}"));
        assert_eq!(cfg.boot.loader, crate::boot::Loader::Limine);
        assert!(cfg.boot.undo_entry);
        assert!(says_loader(&file, "laptop"));
        let plain = starter_text(
            &account,
            crate::install::software::Software::default(),
            crate::boot::Loader::Grub,
        );
        std::fs::write(&file, &plain).unwrap();
        assert!(!says_loader(&file, "laptop"));
    }

    #[test]
    fn what_you_get_follows_the_config() {
        let starter = base_line(&first_config::Source::Starter);
        assert!(starter.contains("No desktop yet"), "{starter}");
        let own = base_line(&first_config::Source::File("g16.toml".into()));
        assert!(!own.contains("No desktop yet") && own.contains("everything your config lists"));
        assert!(!starter.contains("sudo") && !own.contains("sudo"));
    }
}
