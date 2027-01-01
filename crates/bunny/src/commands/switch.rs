//! `bunny switch` and `bunny update`, and what they print afterwards.

use std::path::Path;

use anyhow::Context;
use std::process::ExitCode;

use super::{ask, confirm, elevate, report_problems, runner_for, timestamp, Default};
use crate::config::Config;
use crate::lock_hold::LetIn;
use crate::{applied, apply, lock, plan, VERBOSE};

/// How a switch ended, so `add` and `remove` know whether to keep their edit.
#[derive(Debug, PartialEq)]
pub(crate) enum Switched {
    /// Changes were applied (or at least started).
    Applied,
    /// The system already matched.
    NothingToDo,
    /// Stopped before changing anything (problems found, or cancelled).
    NotApplied(ExitCode),
}

pub(crate) fn switch(config: &Path, yes: bool, root: &Path) -> anyhow::Result<ExitCode> {
    let real_system = root == Path::new("/");
    if let Some(code) = elevate(real_system)? {
        return Ok(code);
    }
    Ok(match switch_inner(config, yes, root, false)? {
        Switched::Applied | Switched::NothingToDo => ExitCode::SUCCESS,
        Switched::NotApplied(code) => code,
    })
}

/// The switch itself, for a caller that's already root.
pub(crate) fn switch_inner(
    config: &Path,
    yes: bool,
    root: &Path,
    removal_requested: bool,
) -> anyhow::Result<Switched> {
    switch_with(config, yes, root, removal_requested, Tries::default(), &[])
}

/// How many times a switch may add the resolver's settings and try again.
/// One normally does it; a second covers what only shows up once the
/// first set is in (the resolver works from the config as it was).
const RESOLVE_TRIES: u8 = 4;

/// Where a switch that adds settings and tries again is.
#[derive(Debug, Clone, Copy, Default)]
struct Tries<'a> {
    /// How many times it has added some.
    done: u8,
    /// The config as it was before the first ones: if you stop later, all
    /// of them are taken out again, so all of them are shown.
    before: Option<&'a str>,
}

/// `let_in`: packages you chose to let past bunny.lock for this switch
/// ([`held_by_lock`]).
fn switch_with(
    config: &Path,
    yes: bool,
    root: &Path,
    removal_requested: bool,
    tries: Tries,
    let_in: &[LetIn],
) -> anyhow::Result<Switched> {
    let real_system = root == Path::new("/");
    let changing = super::changing(real_system, false)?;

    let cfg = Config::load(config).map_err(apply::nothing_changed)?;
    if report_problems(&cfg, config) != ExitCode::SUCCESS {
        eprintln!("Fix these first, then run {} again.", crate::words::again());
        return Ok(Switched::NotApplied(super::your_input()));
    }
    let mut plan = plan::make(&cfg, root).map_err(apply::nothing_changed)?;
    plan.removal_requested = removal_requested;
    plan.decided_flags = crate::use_check::decided_flags(&cfg, runner_for(real_system).as_mut());
    print!("{}", crate::progress::say(&plan.render()));
    if !plan.unknown_packages.is_empty() {
        eprintln!(
            "{}",
            crate::progress::say(&format!(
                "Nothing was changed. Fix the package names in {}, then run {} again.",
                config.display(),
                crate::words::again()
            ))
        );
        return Ok(Switched::NotApplied(super::your_input()));
    }
    if let Some(crate::earlier::Change::CantHere(_)) = plan.earlier_versions {
        eprintln!(
            "{}",
            crate::progress::say(&crate::earlier::stop_message(config))
        );
        return Ok(Switched::NotApplied(ExitCode::FAILURE));
    }
    if !plan.security.problems.is_empty() {
        eprintln!(
            "{}",
            crate::progress::say(&format!(
                "Nothing was changed. Fix [security] in {}, then run {} again.",
                config.display(),
                crate::words::again()
            ))
        );
        return Ok(Switched::NotApplied(ExitCode::FAILURE));
    }
    let lock_path = lock::path_for(config);
    if plan.is_empty() {
        for message in lock::ensure(root, &lock_path)? {
            println!("{message}");
        }
        // Config files still waiting from an earlier update get their turn
        // even when nothing else changes. No snapshot here, so replaced files
        // only go to a backup folder.
        let waiting = crate::config_updates::find(root);
        if !waiting.is_empty() {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or_default();
            let backup = root
                .join("var/lib/bunny/backups")
                .join(format!("config-updates-{secs}"));
            for note in crate::config_updates::settle(&waiting, root, &backup)? {
                println!("{}", crate::progress::note(&note));
            }
            review_config_updates(root, &backup, yes);
        }
        keep_applied(root, config);
        return Ok(Switched::NothingToDo);
    }

    if real_system && plan.needs_room() {
        if let Some(message) = crate::space::stop_check(
            root,
            "switch",
            crate::words::again().trim_matches('`'),
            crate::security::admin(),
        ) {
            eprintln!("\n{}", crate::progress::say(&message));
            return Ok(Switched::NotApplied(ExitCode::FAILURE));
        }
    }

    let foreign = apply::foreign_package_use_files(root);
    if !foreign.is_empty() {
        println!(
            "\nbunny will take over your USE flag settings. These package.use files will be\n\
             moved to a backup and replaced by one generated from your config:\n  {}\n\
             Lines bunny can't manage yet are kept as they are.",
            foreign.join(", ")
        );
    }
    if lock_path.exists() {
        println!(
            "{}",
            crate::progress::say(&format!(
            "\nPackages stay at the versions in {}. To move to newer versions, use `bunny update`.",
            lock_path.display()
        ))
        );
    }
    if !real_system {
        println!("\nThis is a test root, so commands are only printed, not run.");
    }

    if !yes
        && !confirm(
            "\nApply these changes?",
            // Enter only means yes when a snapshot makes this undoable.
            if root.join(".snapshots").is_dir() {
                Default::Yes
            } else {
                println!(
                    "\nNote: there's no /.snapshots folder, so this switch can't be rolled back."
                );
                Default::No
            },
        )?
    {
        println!("Nothing was changed.");
        return Ok(Switched::NotApplied(ExitCode::SUCCESS));
    }

    let opts = apply::Options {
        yes,
        stamp: timestamp(),
        update_all: false,
        color: std::io::IsTerminal::is_terminal(&std::io::stdout()),
        verbose: VERBOSE.load(std::sync::atomic::Ordering::Relaxed),
        confirm: ask,
    };
    let mut runner = runner_for(real_system);
    let (outcome, change) = match lock::switch(
        &cfg,
        root,
        &plan,
        &lock_path,
        let_in,
        runner.as_mut(),
        &opts,
    ) {
        Err(e) if e.is::<apply::Cancelled>() => {
            println!("Nothing was changed.");
            return Ok(Switched::NotApplied(ExitCode::SUCCESS));
        }
        Err(e) if e.is::<apply::Refused>() => {
            eprintln!("✗ {e}");
            return Ok(Switched::NotApplied(ExitCode::FAILURE));
        }
        Err(e) if e.is::<apply::NeedsChanges>() => {
            let Ok(apply::NeedsChanges(resolution)) = e.downcast::<apply::NeedsChanges>() else {
                unreachable!("checked just above");
            };
            drop(changing);
            return add_resolution(
                config,
                yes,
                root,
                removal_requested,
                tries,
                let_in,
                &resolution,
            );
        }
        Err(e) if e.is::<apply::HeldByLock>() => {
            let Ok(apply::HeldByLock(holds)) = e.downcast::<apply::HeldByLock>() else {
                unreachable!("checked just above");
            };
            drop(changing);
            return held_by_lock(config, yes, root, removal_requested, tries, let_in, &holds);
        }
        result => result?,
    };

    println!("\n✓ This system now matches {}.", config.display());
    if let (true, Some(snapshot)) = (real_system, &outcome.snapshot) {
        println!(
            "  The system before this switch is saved in {}.",
            snapshot.display()
        );
    }
    println!(
        "  Old files are backed up in {}.",
        outcome.backup_dir.display()
    );
    for note in &outcome.notes {
        println!("{}", crate::progress::note(note));
    }
    report_lock_change(&change, false);
    print_messages(&outcome);
    print_tips(root, &outcome.tips);
    review_config_updates(root, &outcome.backup_dir, yes);
    keep_applied(root, config);
    tidy_after(real_system, root, &cfg);
    Ok(Switched::Applied)
}

/// After a switch: old generations beyond `[generations] keep` go, and a
/// warning if the disk is nearly full. Neither stops anything: the switch
/// already worked.
fn tidy_after(real_system: bool, root: &Path, cfg: &Config) {
    if !real_system {
        return;
    }
    if cfg.generations.keep > 0 {
        if let Err(e) =
            super::undo::clean_generations(cfg.generations.keep, root, super::undo::CleanMode::Auto)
        {
            println!(
                "{}",
                crate::progress::say(&format!(
                    "  Note: couldn't remove old generations ({e:#}). `bunny clean` does it by hand."
                ))
            );
        }
    }
    if let Some(warning) = crate::space::check(root) {
        println!("{}", crate::progress::say(&format!("\n{warning}")));
    }
}

/// Shows what the resolver found, and (if you agree) writes it into the
/// config and runs the switch again. Nothing was changed before this.
fn add_resolution(
    config: &Path,
    yes: bool,
    root: &Path,
    removal_requested: bool,
    tries: Tries,
    let_in: &[LetIn],
    resolution: &crate::helper::Resolution,
) -> anyhow::Result<Switched> {
    use crate::config::NeededSettings;
    let message = resolver_message(root, resolution);
    // Settings don't help when something needs systemd, so they aren't shown.
    let systemd = !resolution.resolved && crate::explain::needs_systemd(&message);
    if !systemd {
        print!("\n{}", render_resolution(resolution));
    }
    let text = std::fs::read_to_string(config)
        .with_context(|| format!("Couldn't read {}", config.display()))?;
    let new = crate::edit::apply_resolution(&text, resolution)?;
    let lines = crate::lines_to_write::Lines::between(tries.before.unwrap_or(&text), &new)?;
    if !resolution.resolved {
        // What's still in the way may be bunny.lock holding something back:
        // that's a choice to offer, not a dead end. The resolver's settings
        // are found again on the next try.
        let holds = crate::lock_hold::find(&message);
        if !holds.is_empty() {
            return held_by_lock(config, yes, root, removal_requested, tries, let_in, &holds);
        }
        eprint!(
            "\n{}",
            crate::progress::say(&still_in_the_way(
                &lines.by_hand(config),
                resolution,
                &message
            ))
        );
        return Ok(Switched::NotApplied(ExitCode::FAILURE));
    }
    if tries.done >= RESOLVE_TRIES {
        eprintln!(
            "{}",
            crate::progress::say(&format!(
                "\n✗ bunny added settings {} times and emerge still wants more, so it \
             stopped here (nothing was changed).\n\n{}",
                tries.done,
                lines.by_hand(config).trim_end()
            ))
        );
        return Ok(Switched::NotApplied(ExitCode::FAILURE));
    }
    if !yes {
        // `needed_settings = "show"`: never asked, only shown.
        if Config::load(config)?.system.needed_settings == NeededSettings::Show {
            print!(
                "\n{}",
                crate::progress::say(&format!(
                    "Nothing was changed: bunny only shows needed settings here \
                     (`needed_settings = \"show\"`).\n\n{}",
                    lines.by_hand(config)
                ))
            );
            return Ok(Switched::NotApplied(super::your_input()));
        }
        print!("\n{}", crate::progress::say(&lines.preview(config)));
        if !confirm(
            "\nShould bunny write them for you and continue? (n: write them yourself)",
            Default::Yes,
        )? {
            print!(
                "{}",
                crate::progress::say(&format!("Nothing was changed. {}", lines.by_hand(config)))
            );
            return Ok(Switched::NotApplied(ExitCode::SUCCESS));
        }
    }
    std::fs::write(config, &new).with_context(|| format!("Couldn't write {}", config.display()))?;
    println!("Added them to {}. Trying again…\n", config.display());
    let next = Tries {
        done: tries.done + 1,
        before: tries.before.or(Some(&text)),
    };
    match switch_with(config, yes, root, removal_requested, next, let_in)? {
        Switched::NotApplied(code) => {
            // Keep the config as it was if nothing came of it.
            std::fs::write(config, &text)
                .with_context(|| format!("Couldn't put {} back", config.display()))?;
            Ok(Switched::NotApplied(code))
        }
        done => Ok(done),
    }
}

/// Why emerge still has no plan with the resolver's settings: in bunny's
/// words, or emerge's own when bunny doesn't know the message. `by_hand` is
/// how to write those settings yourself.
fn still_in_the_way(
    by_hand: &str,
    resolution: &crate::helper::Resolution,
    message: &str,
) -> String {
    let causes: Vec<String> = crate::explain::explain(message)
        .into_iter()
        .filter(|e| e.severity != crate::explain::Severity::Info)
        .map(|e| e.render())
        .collect();
    let log = match &resolution.log {
        Some(log) => format!("emerge's whole message is in {log}.\n"),
        None => String::new(),
    };
    if crate::explain::needs_systemd(message) {
        return format!("{}\nNothing was changed.\n{log}", causes.join("\n"));
    }
    if causes.is_empty() {
        let explain = match &resolution.log {
            Some(log) => format!("bunny explain {log}"),
            None => "paste it into `bunny explain`".to_string(),
        };
        return format!(
            "✗ Even with these, emerge still can't work out a plan, so nothing was changed.\n  \
             What it says is wrong:\n\n{}\n\n{log}\
             Have bunny explain emerge's message: {explain}\n\n\
             The settings above may still be needed once that's fixed. {by_hand}",
            indent(resolution.stuck.as_deref().unwrap_or("(no message)")),
        );
    }
    format!(
        "✗ Those settings aren't enough, so nothing was changed. Also in the way:\n\n{}\n{log}\n\
         Fix that first. The settings above are needed too. {by_hand}",
        causes.join("\n")
    )
}

/// emerge's last message from the resolver: the whole one from its log when
/// that can be read, otherwise the part it kept.
fn resolver_message(root: &Path, resolution: &crate::helper::Resolution) -> String {
    resolution
        .log
        .as_deref()
        .and_then(|log| std::fs::read_to_string(root.join(log.trim_start_matches('/'))).ok())
        .or_else(|| resolution.stuck.clone())
        .unwrap_or_default()
}

/// bunny.lock holds back something this switch needs: says what, and asks
/// whether to keep what you have (a USE flag on the package that wants the
/// newer slot, written to the config), to let it in for this switch, or to
/// stop. Then runs the switch again. Nothing was changed before this.
fn held_by_lock(
    config: &Path,
    yes: bool,
    root: &Path,
    removal_requested: bool,
    tries: Tries,
    let_in: &[LetIn],
    holds: &[crate::lock_hold::Hold],
) -> anyhow::Result<Switched> {
    use crate::lock_hold::Pick;
    let mut let_in = let_in.to_vec();
    let mut keep = crate::helper::Resolution::default();
    for hold in holds {
        let choices = crate::lock_hold::choices(root, hold);
        print!("\n{}", crate::progress::say(&choices.render()));
        if let_in.iter().any(|l| l.package == hold.package) {
            eprintln!(
                "{}",
                crate::progress::say(
                    "  It was already let in for this switch, and emerge still can't use it, so \
                     nothing was changed.\n  Run with --verbose to see emerge's whole message, \
                     or update everything on purpose: `bunny update`."
                )
            );
            return Ok(Switched::NotApplied(ExitCode::FAILURE));
        }
        if yes {
            eprint!("{}", crate::progress::say(&choices.without_asking()));
            return Ok(Switched::NotApplied(ExitCode::FAILURE));
        }
        if tries.done >= RESOLVE_TRIES {
            eprintln!(
                "{}",
                crate::progress::say(&format!(
                    "  bunny already tried {} times, so it stopped here (nothing was changed).\n  \
                     {}",
                    tries.done,
                    choices.without_asking().trim_start()
                ))
            );
            return Ok(Switched::NotApplied(ExitCode::FAILURE));
        }
        let options = choices.options();
        print!("{}", crate::lock_hold::render_options(&options));
        let Some(pick) = ask_pick(&options)? else {
            println!("Nothing was changed.");
            return Ok(Switched::NotApplied(ExitCode::SUCCESS));
        };
        match pick {
            Pick::Keep => {
                if let Some(k) = &choices.keep {
                    let flags = keep.use_flags.entry(k.package.clone()).or_default();
                    flags.insert(k.on.clone(), true);
                    flags.insert(k.off.clone(), false);
                }
            }
            Pick::LetIn => let_in.push(choices.let_in.clone()),
            Pick::Stop => {
                println!("Nothing was changed.");
                return Ok(Switched::NotApplied(ExitCode::SUCCESS));
            }
        }
    }
    let text = if keep.use_flags.is_empty() {
        None
    } else {
        let text = std::fs::read_to_string(config)
            .with_context(|| format!("Couldn't read {}", config.display()))?;
        let new = crate::edit::apply_resolution(&text, &keep)?;
        std::fs::write(config, &new)
            .with_context(|| format!("Couldn't write {}", config.display()))?;
        println!("Added it to {}.", config.display());
        Some(text)
    };
    println!("Trying again…\n");
    let next = Tries {
        done: tries.done + 1,
        before: tries.before.or(text.as_deref()),
    };
    match switch_with(config, yes, root, removal_requested, next, &let_in)? {
        Switched::NotApplied(code) => {
            // Keep the config as it was if nothing came of it.
            if let Some(text) = text {
                std::fs::write(config, &text)
                    .with_context(|| format!("Couldn't put {} back", config.display()))?;
            }
            Ok(Switched::NotApplied(code))
        }
        done => Ok(done),
    }
}

/// Asks for one of the numbered options. None: no answer (Ctrl+C, or no
/// more input), which never picks anything.
fn ask_pick(
    options: &[(crate::lock_hold::Pick, String)],
) -> anyhow::Result<Option<crate::lock_hold::Pick>> {
    use std::io::Write;
    let default = crate::lock_hold::default_pick(options);
    let numbers: Vec<String> = (1..=options.len()).map(|n| n.to_string()).collect();
    print!(
        "  Choose {} [{}]: ",
        match numbers.split_last() {
            Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
            None => String::new(),
        },
        default + 1
    );
    loop {
        std::io::stdout().flush()?;
        let Some(answer) = crate::interrupt::read_line()? else {
            if crate::interrupt::happened() {
                println!("\n(Ctrl+C: nothing chosen.)");
            }
            return Ok(None);
        };
        match crate::lock_hold::parse_pick(&answer, options.len(), default) {
            Some(i) => return Ok(Some(options[i].0)),
            None => print!(
                "  Didn't catch that (got \"{}\"). Type a number from 1 to {}: ",
                answer.trim(),
                options.len()
            ),
        }
    }
}

/// The resolver's settings, grouped, each with why in a few words.
pub(crate) fn render_resolution(r: &crate::helper::Resolution) -> String {
    use crate::helper::SettingKind;
    let why = |kind, atom: &str| r.why_for(kind, atom);
    let mut out = String::from("To install this, these settings need to change:\n");
    let section = |title: &str, items: Vec<(String, String, String)>, out: &mut String| {
        if items.is_empty() {
            return;
        }
        out.push_str(&format!("\n  {title}\n"));
        let w0 = items.iter().map(|i| i.0.len()).max().unwrap_or(0);
        let w1 = items.iter().map(|i| i.1.len()).max().unwrap_or(0);
        for (a, b, c) in items {
            let line = format!("    {a:w0$}  {b:w1$}  {c}");
            out.push_str(line.trim_end());
            out.push('\n');
        }
    };
    let flags: Vec<_> = r
        .use_flags
        .iter()
        .map(|(atom, flags)| {
            let written: Vec<String> = flags
                .iter()
                .map(|(f, on)| if *on { f.clone() } else { format!("-{f}") })
                .collect();
            let mut reason = why(SettingKind::Use, atom);
            for (flag, on) in flags {
                if let Some(extra) = surprising_flag(atom, flag, *on) {
                    reason = format!("{reason} ({extra})");
                }
            }
            (atom.clone(), written.join(" "), reason)
        })
        .collect();
    section("USE flags", flags, &mut out);
    let testing: Vec<_> = r
        .keywords
        .iter()
        .map(|(atom, k)| (atom.clone(), k.clone(), why(SettingKind::Keywords, atom)))
        .collect();
    section("Testing versions", testing, &mut out);
    let licences: Vec<_> = r
        .licenses
        .iter()
        .map(|(atom, names)| {
            // The why is per package, and may be about its USE flags.
            let reason = why(SettingKind::Licenses, atom);
            let reason = if reason.starts_with("licence") {
                reason
            } else {
                "licence not accepted by default".to_string()
            };
            (atom.clone(), names.join(" "), reason)
        })
        .collect();
    let any_licence = !licences.is_empty();
    section("Licences", licences, &mut out);
    if any_licence {
        out.push_str(
            "    Accepting a licence means you agree to its terms. Gentoo keeps the text in\n    \
             /var/db/repos/gentoo/licenses/ (for example: less /var/db/repos/gentoo/licenses/",
        );
        out.push_str(
            r.licenses
                .values()
                .flatten()
                .next()
                .map_or("", String::as_str),
        );
        out.push_str(").\n");
    }
    let compile: Vec<_> = r
        .compile
        .iter()
        .map(|atom| {
            (
                atom.clone(),
                "prebuilt = false".to_string(),
                why(SettingKind::Compile, atom),
            )
        })
        .collect();
    section("Compiled instead of downloaded", compile, &mut out);
    out
}

/// Why a flag is needed, for the few that would surprise anyone: a short
/// reason added after "needed by …".
fn surprising_flag(atom: &str, flag: &str, on: bool) -> Option<&'static str> {
    match (atom, flag, on) {
        // Firefox's optimised (PGO) build runs itself on an invisible X
        // screen to learn which code is used most.
        ("x11-base/xorg-server", "xvfb", true) => {
            Some("Firefox's optimised build trains itself on an invisible screen")
        }
        _ => None,
    }
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|l| format!("    {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Keeps a copy of the config that now matches the system, so undoing a
/// later change can put the config back too.
pub(crate) fn keep_applied(root: &Path, config: &Path) {
    if let Err(e) = applied::save(root, config) {
        eprintln!(
            "{}",
            crate::progress::say(&format!(
                "  Note: couldn't keep a copy of the config ({e:#}). Undoing a later change\n  \
             will restore the system, but not bunny.toml."
            ))
        );
    }
}

/// Messages packages left after installing, a few lines each, with the rest
/// in the log.
pub(crate) fn print_messages(outcome: &apply::Outcome) {
    if outcome.messages.is_empty() {
        if let Some(log) = &outcome.log {
            println!("  emerge's full output is in {}.", log.display());
        }
        return;
    }
    const SHOWN: usize = 4;
    println!("\nMessages from installed packages:");
    for (name, lines) in &outcome.messages {
        println!("  {name}");
        // Paragraph breaks aren't shown here: only a few lines are.
        let lines: Vec<&String> = lines.iter().filter(|l| !l.is_empty()).collect();
        for line in lines.iter().take(SHOWN) {
            println!("    {line}");
        }
        if lines.len() > SHOWN {
            println!(
                "    … {} more",
                crate::words::count(lines.len() - SHOWN, "line", "lines")
            );
        }
    }
    if let Some(log) = &outcome.log {
        println!(
            "  The full messages and emerge's output are in {}.",
            log.display()
        );
    }
}

/// Config files you changed whose package brought a new version: asks
/// about each (keep yours, use the new one, or see both first). With
/// `--yes` or without a terminal, says which are waiting instead.
pub(crate) fn review_config_updates(root: &Path, backup: &Path, yes: bool) {
    use crate::config_updates::{both, find, keep, use_new, Kind};
    use std::io::{BufRead, IsTerminal, Write};
    let yours: Vec<_> = find(root)
        .into_iter()
        .filter(|w| w.kind == Kind::Yours)
        .collect();
    if yours.is_empty() {
        return;
    }
    println!(
        "\n{} you changed {} a new version from {} package:",
        crate::words::count(yours.len(), "config file", "config files"),
        if yours.len() == 1 { "has" } else { "have" },
        if yours.len() == 1 { "its" } else { "their" },
    );
    if yes || !std::io::stdin().is_terminal() {
        for w in &yours {
            println!("  /{}", w.target);
        }
        println!(
            "  Run `{} bunny switch` in a terminal to go through them (nothing else \
             changes if the config is the same).",
            crate::security::admin()
        );
        return;
    }
    let stdin = std::io::stdin();
    for w in &yours {
        loop {
            print!(
                "\n  /{}\n  [k] keep yours (the new one is dropped), [u] use the new one \
                 (yours goes to the backup folder), [s] show both: ",
                w.target
            );
            let _ = std::io::stdout().flush();
            let mut answer = String::new();
            if stdin.lock().read_line(&mut answer).unwrap_or(0) == 0 {
                println!();
                return;
            }
            let done = match answer.trim().to_lowercase().as_str() {
                "k" | "keep" => keep(w).map(|()| "  ✓ Kept yours."),
                "u" | "use" => use_new(w, root, backup)
                    .map(|()| "  ✓ Using the new one; yours is in the backup folder."),
                "s" | "show" => {
                    println!(
                        "  Yours is marked -, the new one +:\n{}",
                        indent(&both(w, root))
                    );
                    continue;
                }
                _ => continue,
            };
            match done {
                Ok(said) => println!("{said}"),
                Err(e) => println!("  ✗ {e:#}"),
            }
            break;
        }
    }
}

pub(crate) fn print_tips(root: &Path, tips: &[String]) {
    let tips = fresh_tips(root, tips);
    if tips.is_empty() {
        return;
    }
    println!("\nFrom emerge:");
    for tip in tips {
        // Long "• …, wanted by …" lines wrap under their text, two columns
        // narrower for the indent added here.
        let said = crate::progress::say_within(&tip, crate::progress::MESSAGE_WIDTH - 2);
        for line in said.lines() {
            println!("  {line}");
        }
    }
}

/// The unread-news tip repeats on every switch until the news is read. Show
/// it when the number of unread items changes, not every time, and once per
/// switch: emerge says it at the start and the end of each run (and a switch
/// can run emerge more than once), so only the last count is kept. Other
/// tips said twice are shown once too.
pub(crate) fn fresh_tips(root: &Path, tips: &[String]) -> Vec<String> {
    let is_news = |tip: &String| {
        let first = tip.lines().next().unwrap_or("");
        first.contains("announcements you haven't read")
            || first.contains("announcement you haven't read")
    };
    let last_news = tips.iter().rposition(is_news);
    let seen_file = root.join("var/lib/bunny/news-seen");
    let seen = std::fs::read_to_string(&seen_file).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for (i, tip) in tips.iter().enumerate() {
        if is_news(tip) {
            if Some(i) != last_news {
                continue;
            }
            let first = tip.lines().next().unwrap_or("");
            if seen.trim() == first.trim() {
                continue;
            }
            let _ = std::fs::create_dir_all(root.join("var/lib/bunny"));
            let _ = std::fs::write(&seen_file, format!("{}\n", first.trim()));
        }
        if !out.contains(tip) {
            out.push(tip.clone());
        }
    }
    out
}

/// Prints what changed in bunny.lock: every package when `list` (after an
/// update) or with `--verbose`, otherwise a count.
pub(crate) fn report_lock_change(change: &lock::LockChange, list: bool) {
    let verbose = VERBOSE.load(std::sync::atomic::Ordering::Relaxed);
    print!("{}", lock_change_text(change, list || verbose));
}

/// What changed in bunny.lock: a one-line count, or (`list`) every
/// package. A desktop install adds well over a hundred, and they're all in
/// the lock file anyway.
pub(crate) fn lock_change_text(change: &lock::LockChange, list: bool) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let path = change.path.display();
    if change.created {
        let _ = writeln!(out, "  Created {path}: the exact versions installed now.");
        return out;
    }
    let d = &change.drift;
    // Once, after an older bunny's lock.
    let first_flags = "the USE flags each package was built with";
    if d.is_empty() {
        let _ = if d.flags_not_noted {
            writeln!(
                out,
                "  Updated {path}: it now also notes\n    {first_flags}."
            )
        } else {
            writeln!(out, "  {path} is unchanged.")
        };
        return out;
    }
    if !list {
        let mut parts = Vec::new();
        if !d.extra.is_empty() {
            let n = d.extra.len();
            parts.push(format!("+ {n} package{}", if n == 1 { "" } else { "s" }));
        }
        if !d.missing.is_empty() {
            parts.push(format!("- {}", d.missing.len()));
        }
        if !d.changed.is_empty() {
            parts.push(format!("~ {} updated", d.changed.len()));
        }
        if !d.repos.is_empty() {
            let names: Vec<&str> = d.repos.iter().map(|(r, _, _)| r.as_str()).collect();
            parts.push(format!("newer package tree ({})", names.join(", ")));
        }
        if !d.flags.is_empty() {
            parts.push(format!("~ {} with other USE flags", d.flags.len()));
        }
        let _ = writeln!(out, "  Updated {path}: {}", parts.join(", "));
        out.push_str("    The list is in the lock file; add --verbose to see it here.\n");
        return out;
    }
    let _ = writeln!(out, "  Updated {path}:");
    for (name, old, new) in &d.changed {
        let _ = writeln!(out, "    ~ {name}: {old} → {new}");
    }
    for (name, v) in &d.extra {
        let _ = writeln!(out, "    + {name} {v}");
    }
    for (name, v) in &d.missing {
        let _ = writeln!(out, "    - {name} {v}");
    }
    for (repo, old, new) in &d.repos {
        let _ = writeln!(out, "    ~ {repo} package tree: {old} → {new}");
    }
    for package in &d.flags {
        let _ = writeln!(out, "    ~ {}", package.as_change());
    }
    if d.flags_not_noted {
        let _ = writeln!(out, "    + {first_flags}");
    }
    out
}

pub(crate) fn update_cmd(
    config: &Path,
    yes: bool,
    force_sync: bool,
    root: &Path,
) -> anyhow::Result<ExitCode> {
    let real_system = root == Path::new("/");
    if let Some(code) = elevate(real_system)? {
        return Ok(code);
    }
    let _changing = super::changing(real_system, false)?;
    let cfg = Config::load(config)?;
    if report_problems(&cfg, config) != ExitCode::SUCCESS {
        eprintln!("Fix these first, then run `bunny update` again.");
        return Ok(super::your_input());
    }
    if real_system {
        if let Some(message) =
            crate::space::stop_check(root, "update", "bunny update", crate::security::admin())
        {
            eprintln!("\n{}", crate::progress::say(&message));
            return Ok(ExitCode::FAILURE);
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let skip_sync = crate::sync::skip(root, now, force_sync);
    match skip_sync {
        None => println!(
            "\nThis will sync the Gentoo package tree, update everything to the newest\n\
             versions, and record them in {}.",
            lock::path_for(config).display()
        ),
        Some(synced) => println!(
            "\nThis will update everything to the newest versions in the package tree,\n\
             and record them in {}.\n{}",
            lock::path_for(config).display(),
            crate::sync::skip_message(synced, now)
        ),
    }
    let mut runner = runner_for(real_system);
    // A preview bunny has no version number, so the update above never
    // brings a newer one: ask the repository, and rebuild it when the code
    // has moved on (`live_bunny.rs`).
    let preview = crate::live_bunny::is_preview(root).then(|| {
        crate::live_bunny::state(
            crate::live_bunny::built_from(root, runner.as_mut()),
            crate::live_bunny::newest(),
        )
    });
    if let Some(state) = &preview {
        println!("\n{}", crate::progress::say(&state.before()));
    }
    let undoable = root.join(".snapshots").is_dir();
    if undoable {
        println!("A snapshot is taken first, so you can roll back if you don't like the result.");
    } else {
        println!("Note: there's no /.snapshots folder, so this update can't be rolled back.");
    }
    if !real_system {
        println!("\nThis is a test root, so commands are only printed, not run.");
    }
    let default = if undoable { Default::Yes } else { Default::No };
    if !yes && !confirm("\nUpdate now?", default)? {
        println!("Nothing was changed.");
        return Ok(ExitCode::SUCCESS);
    }
    let opts = apply::Options {
        yes,
        stamp: timestamp(),
        update_all: true,
        color: std::io::IsTerminal::is_terminal(&std::io::stdout()),
        verbose: VERBOSE.load(std::sync::atomic::Ordering::Relaxed),
        confirm: ask,
    };
    let (outcome, change) = match lock::update(
        &cfg,
        root,
        &lock::path_for(config),
        skip_sync.is_none(),
        runner.as_mut(),
        &opts,
    ) {
        Err(e) if e.is::<apply::Cancelled>() => {
            println!("Nothing was changed.");
            return Ok(ExitCode::SUCCESS);
        }
        Err(e) if e.is::<apply::Refused>() => {
            eprintln!("✗ {e}");
            return Ok(ExitCode::FAILURE);
        }
        result => result?,
    };
    // After everything else, and inside the same snapshot.
    let mut own_note = String::new();
    if let Some(state) = preview.filter(|state| state.rebuilds()) {
        println!("\nRebuilding bunny itself from its newest code…");
        own_note = crate::live_bunny::rebuild(root, &state, runner.as_mut())?;
    }

    if outcome.held_back.is_empty() {
        println!("\n✓ Updated.");
    } else {
        println!(
            "\n⚠ Updated, except {} (below).",
            crate::words::count(outcome.held_back.len(), "package", "packages")
        );
    }
    if let (true, Some(snapshot)) = (real_system, &outcome.snapshot) {
        println!(
            "  The system before this update is saved in {}.",
            snapshot.display()
        );
    }
    for note in &outcome.notes {
        println!("{}", crate::progress::note(note));
    }
    if !own_note.is_empty() {
        println!("{}", crate::progress::say(&format!("  {own_note}")));
    }
    // An update's point is the new versions, so it lists them.
    report_lock_change(&change, true);
    if !outcome.held_back.is_empty() {
        print!("\n{}", crate::keep_going::render(&outcome.held_back));
    }
    print_messages(&outcome);
    print_tips(root, &outcome.tips);
    review_config_updates(root, &outcome.backup_dir, yes);
    keep_applied(root, config);
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::{fresh_tips, lock_change_text, render_resolution, still_in_the_way};
    use crate::lock;

    /// What the switch says when the resolver's settings don't help.
    fn stuck_on(message: &str) -> String {
        let resolution = crate::helper::Resolution {
            stuck: Some(message.to_string()),
            log: Some("/var/log/bunny/x-resolve.txt".into()),
            ..Default::default()
        };
        still_in_the_way(
            "Add these lines at the end of bunny.toml:\n",
            &resolution,
            message,
        )
    }

    #[test]
    fn a_stuck_resolver_is_explained_in_bunnys_words() {
        let said = stuck_on(include_str!("../../tests/fixtures/blocker.txt"));
        assert!(
            said.contains("fish and fishfetch can't be installed"),
            "{said}"
        );
        assert!(said.contains("Fix: pick one."), "{said}");
        assert!(!said.contains("[blocks"), "{said}");
        assert!(said.contains("Add these lines at the end of"), "{said}");
    }

    #[test]
    fn a_stuck_resolver_that_needs_systemd_suggests_no_settings() {
        let said = stuck_on(include_str!("../../tests/fixtures/systemd-needed.txt"));
        assert!(said.starts_with("✗ needs-systemd needs systemd"), "{said}");
        assert!(!said.contains("settings above"), "{said}");
        assert!(!said.contains("Add these lines"), "{said}");
    }

    #[test]
    fn a_message_bunny_does_not_know_is_still_quoted() {
        let said = stuck_on("!!! Something new");
        assert!(said.contains("    !!! Something new\n"), "{said}");
        assert!(said.contains("bunny explain /var/log/bunny/x-resolve.txt"));
    }

    #[test]
    fn the_resolver_lists_licences_in_their_own_block() {
        let mut r = crate::helper::Resolution {
            resolved: true,
            ..Default::default()
        };
        r.licenses
            .insert("media-sound/spotify".into(), vec!["Spotify".into()]);
        r.why.insert(
            "media-sound/spotify".into(),
            "licence not accepted by default, needed by what you asked for".into(),
        );
        r.keywords
            .insert("dev-cpp/cpptrace".into(), "~amd64".into());
        let text = render_resolution(&r);
        assert!(text.contains("\n  Licences\n"), "{text}");
        assert!(
            text.contains(
                "    media-sound/spotify  Spotify  licence not accepted by default, \
                 needed by what you asked for\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("less /var/db/repos/gentoo/licenses/Spotify"),
            "{text}"
        );
        // A package whose why is about something else still says why here.
        r.why
            .insert("media-sound/spotify".into(), "needed by x/y".into());
        assert!(render_resolution(&r).contains("Spotify  licence not accepted by default\n"));
        // No licences: no block, no note.
        r.licenses.clear();
        assert!(!render_resolution(&r).contains("Licence"));
    }

    #[test]
    fn each_setting_gets_its_own_reason() {
        // nwg-displays: a Python flag on one line, and "only a testing
        // version" on another, never both on the USE line.
        let r: crate::helper::Resolution = serde_json::from_str(
            r#"{"resolved": true,
                "use": {"dev-python/foo": {"python_targets_python3_13": true},
                        "x11-base/xorg-server": {"xvfb": true}},
                "keywords": {"dev-python/foo": "~amd64"},
                "why": {"dev-python/foo": "only a testing version, needed by @selected"},
                "why_by": {"use": {"dev-python/foo": "needed by gui-apps/nwg-displays",
                                   "x11-base/xorg-server": "needed by www-client/firefox"},
                           "keywords": {"dev-python/foo": "only a testing version, needed by @selected"}}}"#,
        )
        .unwrap();
        let text = render_resolution(&r);
        assert!(
            text.starts_with("To install this, these settings need to change:\n"),
            "{text}"
        );
        assert!(
            text.contains("python_targets_python3_13  needed by gui-apps/nwg-displays\n"),
            "{text}"
        );
        assert!(
            text.contains("~amd64  only a testing version, needed by what you asked for\n"),
            "{text}"
        );
        assert!(!text.contains("@selected"), "{text}");
        assert!(text.contains("invisible screen"), "{text}");
    }

    #[test]
    fn the_lock_summary_counts_unless_verbose() {
        let pkg = |n: usize| (format!("app-misc/p{n}"), "1.0".to_string());
        let change = lock::LockChange {
            path: "/etc/bunny/bunny.lock".into(),
            created: false,
            drift: lock::Drift {
                extra: (0..140).map(pkg).collect(),
                missing: vec![pkg(900), pkg(901)],
                changed: vec![("app-misc/tmux".into(), "3.4".into(), "3.5".into())],
                ..Default::default()
            },
        };
        let short = lock_change_text(&change, false);
        assert_eq!(
            short,
            "  Updated /etc/bunny/bunny.lock: + 140 packages, - 2, ~ 1 updated\n    \
             The list is in the lock file; add --verbose to see it here.\n"
        );
        let long = lock_change_text(&change, true);
        assert_eq!(long.lines().count(), 1 + 140 + 2 + 1, "{long}");
        assert!(long.contains("    ~ app-misc/tmux: 3.4 → 3.5\n"));

        let one = lock::LockChange {
            drift: lock::Drift {
                extra: vec![pkg(1)],
                ..Default::default()
            },
            ..change
        };
        assert!(lock_change_text(&one, false).contains(": + 1 package\n"));
    }

    #[test]
    fn the_lock_summary_says_when_only_use_flags_changed() {
        let change = |drift| lock::LockChange {
            path: "/etc/bunny/bunny.lock".into(),
            created: false,
            drift,
        };
        let rebuilt = change(lock::Drift {
            flags: vec![crate::lock_flags::OtherFlags {
                package: "app-misc/tmux".into(),
                only_here: vec!["utempter".into()],
                only_locked: vec!["systemd".into()],
            }],
            ..Default::default()
        });
        let short = lock_change_text(&rebuilt, false);
        assert!(short.contains(": ~ 1 with other USE flags\n"), "{short}");
        let long = lock_change_text(&rebuilt, true);
        assert!(
            long.contains("    ~ app-misc/tmux: +utempter -systemd\n"),
            "{long}"
        );

        // A lock from an older bunny, and nothing else to say.
        let first = change(lock::Drift {
            flags_not_noted: true,
            ..Default::default()
        });
        assert_eq!(
            lock_change_text(&first, false),
            "  Updated /etc/bunny/bunny.lock: it now also notes\n    \
             the USE flags each package was built with.\n"
        );
    }

    #[test]
    fn unread_news_tip_shows_when_the_count_changes() {
        let root = tempfile::tempdir().unwrap();
        let news = |n: u32| format!("ℹ Gentoo has {n} announcements you haven't read.\n  Tip: …");
        let other = "ℹ Something else".to_string();
        let tips = vec![news(26), other.clone()];
        assert_eq!(fresh_tips(root.path(), &tips).len(), 2);
        // Same count again: only the other tip.
        assert_eq!(fresh_tips(root.path(), &tips), vec![other.clone()]);
        // A new item arrived: shown again.
        assert_eq!(fresh_tips(root.path(), &[news(27)]).len(), 1);
    }

    #[test]
    fn unread_news_tip_shows_once_per_switch() {
        // From the Saturday test: "1 announcements", then "2 announcements"
        // (emerge says it before and after, and the sync brought one more).
        let root = tempfile::tempdir().unwrap();
        let one = "ℹ Gentoo has 1 announcement you haven't read.\n  Tip: …".to_string();
        let two = "ℹ Gentoo has 2 announcements you haven't read.\n  Tip: …".to_string();
        let other = "ℹ Something else".to_string();
        let tips = vec![one.clone(), other.clone(), two.clone(), other.clone()];
        assert_eq!(fresh_tips(root.path(), &tips), vec![other.clone(), two]);
        // The same count said twice in one run: once.
        let root = tempfile::tempdir().unwrap();
        assert_eq!(
            fresh_tips(root.path(), &[one.clone(), one.clone()]),
            vec![one]
        );
    }
}
