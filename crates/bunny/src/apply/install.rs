//! Installing and removing packages quietly: emerge's dry run, the
//! summary table, the progress line, and explaining what went wrong.

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use super::package_use::restore_files;
use super::{cmd, Cancelled, HeldByLock, NeedsChanges, Options, Outcome, Refused, Runner};
use crate::emerge::Merge;
use crate::explain;
use crate::plan::Plan;

/// Asks emerge what it would install (changing nothing), shows that as a
/// short list, asks if it's more than the plan showed, then installs with a
/// progress line. The full output goes to /var/log/bunny.
pub(super) fn install_quietly(
    root: &Path,
    plan: &Plan,
    runner: &mut dyn Runner,
    opts: &Options,
    outcome: &mut Outcome,
) -> Result<()> {
    // --ask=n: EMERGE_DEFAULT_OPTS may say --ask, but bunny asks itself and
    // emerge has no terminal here, so it would refuse.
    let mut update = cmd(&[
        "emerge",
        "--update",
        "--deep",
        "--newuse",
        "--color=n",
        "--ask=n",
    ]);
    // Packages the config says to compile (`prebuilt = false`).
    if !plan.compile_from_source.is_empty() {
        update.push(format!(
            "--usepkg-exclude={}",
            plan.compile_from_source.join(" ")
        ));
    }
    let update: Vec<&str> = update.iter().map(String::as_str).collect();
    println!("\nAsking Portage what it needs to do…");
    let answer = super::held::ask(root, runner.dry(), &mut |again| {
        work_out(root, plan, runner, opts, &update, again)
    });
    let (list, dry_run_log) = match answer {
        // Nothing was installed yet, so a refusal puts the files back.
        Err(e) if super::changed_nothing(&e) => {
            discard(root, runner, outcome)?;
            return Err(e);
        }
        answer => answer?,
    };
    if list.is_empty() {
        println!("emerge has nothing to install.");
        return Ok(());
    }
    show_and_confirm(root, plan, &list, runner, opts, outcome)?;
    run_install(
        root,
        plan,
        &list,
        runner,
        opts,
        outcome,
        &update,
        &dry_run_log,
    )
}

/// What emerge would install, with every package you added in it, and the
/// text kept for the log. An error says why there's no such list. Nothing is
/// installed, except when a circle of packages has to be broken first
/// (`again`: this was asked before, so that isn't offered any more).
fn work_out(
    root: &Path,
    plan: &Plan,
    runner: &mut dyn Runner,
    opts: &Options,
    update: &[&str],
    again: bool,
) -> Result<(Vec<Merge>, String)> {
    let (list, log) = ask_portage(root, plan, runner, opts, update, again)?;
    let left_out = left_out(root, plan, &list);
    if left_out.is_empty() {
        return Ok((list, log));
    }
    // Usually only a testing version, or a USE flag it needs: the resolver
    // can say exactly what, by asking for them by name.
    if let Some(resolution) = resolve_settings(root, runner, plan, &left_out) {
        return Err(NeedsChanges(resolution).into());
    }
    Err(explain_left_out(root, plan, &left_out, runner, opts)?)
}

/// What emerge would install, from bunny's Portage helper or, when that
/// isn't available, from `emerge --pretend`. If emerge refuses, the error
/// explains it. Also returns the text kept for the log.
fn ask_portage(
    root: &Path,
    plan: &Plan,
    runner: &mut dyn Runner,
    opts: &Options,
    update: &[&str],
    retried: bool,
) -> Result<(Vec<Merge>, String)> {
    let mut pretend = cmd(update);
    pretend.insert(1, "--pretend".into());
    // --verbose shows each package's USE flags, with the changed ones
    // marked, so a rebuild can say why it happens.
    pretend.push("--verbose".into());
    pretend.push("@world".into());
    // Portage's own answer, as data. emerge's screen text only when that
    // isn't available (and to explain a refusal).
    let problems = match crate::helper::plan(runner, &plan.compile_from_source) {
        crate::helper::PlanAnswer::List(list) => {
            return Ok((
                list,
                "(the install list came from bunny's Portage helper)\n".to_string(),
            ))
        }
        crate::helper::PlanAnswer::Refused(problems) => problems,
        crate::helper::PlanAnswer::Unavailable => Vec::new(),
    };
    // emerge's text: the install list when the helper couldn't answer, and
    // the full message for the log (and for problems the helper doesn't
    // report as data yet) when Portage refused.
    let (ok, output) = runner.run_quiet(&pretend, &mut |_| {})?;
    // --color=n should mean no color codes, but strip any that slip through:
    // an invisible code breaks reading the message.
    let raw = output;
    let output = explain::strip_ansi(&raw);
    if !ok {
        // Only while looking past the lock: otherwise Ctrl+C stops bunny.
        if crate::interrupt::happened() {
            return Err(Cancelled.into());
        }
        let log = save_log(
            root,
            &opts.stamp,
            "emerge",
            &format!("$ {}\n{raw}", pretend.join(" ")),
        );
        // bunny.lock holds back something this needs (a newer slot of a
        // package you have): the switch asks what to do, before the
        // resolver spends minutes on something it can't change.
        let holds = crate::lock_hold::find(&output);
        if !holds.is_empty() && !runner.dry() {
            return Err(HeldByLock::new(holds).into());
        }
        // The resolver would only turn `systemd` on for more packages.
        if explain::needs_systemd(&output) {
            return Err(Refused(refusal_message(&output, &problems, log)).into());
        }
        // A circle of packages that need each other to be built: the
        // prebuilt copies of them break it (asked first), then emerge is
        // asked again, once.
        let circle = super::cycle::compiled_in_cycle(&output);
        if !circle.is_empty()
            && !retried
            && !runner.dry()
            && super::cycle::break_cycle(&circle, runner, opts)?
        {
            println!("\nAsking Portage what it needs to do…");
            return ask_portage(root, plan, runner, opts, update, true);
        }
        // Before giving up: work out what a Gentoo user would change by
        // hand (USE flags, testing versions, which prebuilt copies fit),
        // all at once, on a copy of the settings. The files bunny just
        // wrote are what it starts from, so this happens before they're
        // put back.
        if let Some(resolution) = resolve_settings(root, runner, plan, &[]) {
            return Err(NeedsChanges(resolution).into());
        }
        // The helper found nothing more, but emerge itself still lists USE
        // changes: offer those, so a second round asks instead of stopping
        // (December 5: `bunny add www-client/firefox-bin`).
        if !runner.dry() {
            if let Some(resolution) = crate::helper::use_resolution_from(&output) {
                return Err(NeedsChanges(resolution).into());
            }
        }
        let text = refusal_message(&output, &problems, log);
        return Err(Refused(text).into());
    }
    let list = crate::emerge::parse_merge_list(&output);
    Ok((list, format!("$ {}\n{output}", pretend.join(" "))))
}

/// Asks bunny's resolver what would let emerge work out a plan. Only an
/// answer with changes in it counts, or one that names what bunny.lock holds
/// back (all of it at once): no python3, an old helper, or "nothing I can
/// change" all mean "explain emerge's message as before".
fn resolve_settings(
    root: &Path,
    runner: &mut dyn Runner,
    plan: &Plan,
    names: &[String],
) -> Option<crate::helper::Resolution> {
    if runner.dry() {
        return None;
    }
    println!("A few settings have to change first. Finding them (a minute or two)…");
    crate::helper::resolve(runner, &plan.compile_from_source, names)
        .filter(|r| !r.is_empty() || !crate::lock_hold::find(&r.message(root)).is_empty())
}

/// Packages you added that emerge's plan doesn't install. Updating
/// `@world`, emerge skips a package it can't install (only a testing
/// version, masked) with a warning instead of failing, so the plan alone
/// would say there's nothing to do.
///
/// A package that's already installed isn't left out: it's new to the
/// world file only (pulled in before as a dependency, like `sys-apps/dbus`
/// for `[desktop]`), so emerge rightly has nothing to do for it.
///
/// A package with a slot (`net-misc/freerdp:3`) is matched by its name:
/// emerge's list never shows the slot that way.
fn left_out(root: &Path, plan: &Plan, list: &[Merge]) -> Vec<String> {
    use crate::plan::plain_name;
    plan.add_packages
        .iter()
        .filter(|p| !list.iter().any(|m| m.name == plain_name(p)))
        .filter(|p| crate::portage::is_installed(root, p) != Some(true))
        .cloned()
        .collect()
}

/// Asks emerge about the left-out packages by name, which fails with the
/// reason instead of skipping them. Returns that reason, as an error.
fn explain_left_out(
    root: &Path,
    plan: &Plan,
    left_out: &[String],
    runner: &mut dyn Runner,
    opts: &Options,
) -> Result<anyhow::Error> {
    let mut pretend = cmd(&["emerge", "--pretend", "--verbose", "--color=n", "--ask=n"]);
    if !plan.compile_from_source.is_empty() {
        pretend.push(format!(
            "--usepkg-exclude={}",
            plan.compile_from_source.join(" ")
        ));
    }
    pretend.extend(left_out.iter().cloned());
    let (_ok, raw) = runner.run_quiet(&pretend, &mut |_| {})?;
    let output = explain::strip_ansi(&raw);
    let holds = crate::lock_hold::find(&output);
    if !holds.is_empty() && !runner.dry() {
        return Ok(HeldByLock::new(holds).into());
    }
    let log = save_log(
        root,
        &opts.stamp,
        "emerge",
        &format!("$ {}\n{raw}", pretend.join(" ")),
    );
    let mut text = refusal_message(&output, &[], log);
    // Notes (a skipped update, news) aren't why something was left out.
    if !has_cause(&explain::explain_with_problems(&output, &[])) {
        text = format!(
            "emerge's plan leaves out {}, although your config asks for {}.\n{text}",
            left_out.join(", "),
            if left_out.len() == 1 { "it" } else { "them" },
        );
    }
    Ok(Refused(text).into())
}

/// Explains why emerge refused before installing anything: from the Portage
/// helper's data where it has some, otherwise from emerge's text.
fn refusal_message(
    output: &str,
    problems: &[crate::helper::Problem],
    log: Option<PathBuf>,
) -> String {
    let explained = explain::fold_skipped(
        explain::explain_with_problems(output, problems),
        log.as_deref(),
    );
    let mut text = String::from(
        "emerge found a problem before installing anything, so nothing was changed.\n",
    );
    if !has_cause(&explained) {
        text.push_str("\nbunny doesn't recognise emerge's message yet. The end of it:\n\n");
        text.push_str(&crate::emerge::tail(output, 20));
        text.push_str(
            "\n\nPaste the full message into `bunny explain`, or run with --verbose to see it all.\n\
             If you share it, bunny can learn to explain it.\n",
        );
        text.push_str(&render_notes(&explained));
    } else {
        text.push_str(&render_causes(&explained));
        text.push_str("Fix the problem, then run the same bunny command again.");
    }
    if let Some(log) = log {
        text.push_str(&format!("\nemerge's full output is in {}.", log.display()));
    }
    text
}

/// Shows the install list (and prebuilt tips), and asks again only if
/// emerge wants more than the plan showed. Saying no puts everything back.
fn show_and_confirm(
    root: &Path,
    plan: &Plan,
    list: &[Merge],
    runner: &mut dyn Runner,
    opts: &Options,
    outcome: &mut Outcome,
) -> Result<()> {
    print!(
        "\n{}",
        crate::emerge::render_merge_list(list, &plan.add_packages)
    );
    if list.iter().any(|m| m.name == super::boot_code::GRUB)
        && super::boot_code::has_boot_code(root)
    {
        println!(
            "  GRUB itself is updated, so bunny then refreshes its boot code on the EFI\n  \
             partition with grub-install (the old boot code goes to the backup folder)."
        );
    }
    if list.iter().any(|m| m.name == super::limine_code::LIMINE)
        && super::limine_code::has_copies(root)
    {
        println!(
            "  Limine itself is updated, so bunny then puts the new one on the EFI\n  \
             partition (the old one goes to the backup folder)."
        );
    }
    // A big compile when a prebuilt version exists: say so before it starts.
    let available: std::collections::BTreeSet<String> =
        crate::repo::all(root).into_iter().map(|p| p.name).collect();
    let alternatives = crate::emerge::prebuilt_alternatives(list, &plan.add_packages, &available);
    for (package, bin) in &alternatives {
        println!(
            "  Tip: {bin} is a prebuilt version of {package}.\n  \
             It installs in a minute instead of compiling. To use it,\n  \
             answer n here, then: bunny add {bin}"
        );
    }
    // Only ask again if emerge wants more than the plan showed (dependencies,
    // rebuilds, updates). Same packages as the plan: the user already said yes.
    let planned = |name: &str| {
        crate::emerge::asked_for(&plan.add_packages, name)
            || plan
                .use_changes
                .iter()
                .any(|c| crate::plan::plain_name(&c.atom) == name)
    };
    let more_than_planned = list.iter().any(|m| !planned(&m.name));
    if !opts.yes
        && (more_than_planned || !alternatives.is_empty())
        && !(opts.confirm)("\nInstall these?", true)?
    {
        discard(root, runner, outcome)?;
        return Err(Cancelled.into());
    }
    Ok(())
}

/// The real install, with one progress line. Saves emerge's full output to
/// the log, and explains a failure or a Ctrl+C.
#[allow(clippy::too_many_arguments)]
fn run_install(
    root: &Path,
    plan: &Plan,
    list: &[Merge],
    runner: &mut dyn Runner,
    opts: &Options,
    outcome: &mut Outcome,
    update: &[&str],
    dry_run_log: &str,
) -> Result<()> {
    let mut install = cmd(update);
    install.push("--quiet-build=y".into());
    // `bunny update`: one package that fails doesn't stop the rest.
    if opts.update_all {
        install.push("--keep-going=y".into());
    }
    install.push("@world".into());
    // How long each package took last time, for the progress line.
    let usually = std::fs::read_to_string(root.join("var/log/emerge.log"))
        .map(|log| crate::emerge::build_times(&log))
        .unwrap_or_default();
    let mut progress = crate::progress::Ticker::new();
    // Which package emerge was on, for explaining a Ctrl+C.
    let mut reached: Option<(usize, usize, String)> = None;
    let mut on_line = |line: &str| {
        if let Some((n, total, name, version, binary)) = crate::emerge::parse_progress(line) {
            reached = Some((n, total, name.clone()));
            // A `-bin` package is unpacked, not compiled.
            let built = !binary && !crate::emerge::is_bin_name(&name);
            let verb = if built { "Compiling" } else { "Installing" };
            let build_log = built.then(|| crate::progress::build_log(root, &name, &version));
            progress.step(
                &format!("[{n}/{total}] {verb} {name} {version}"),
                build_log,
                built.then(|| usually.get(&name).copied()).flatten(),
            );
        }
    };
    println!();
    let (ok, install_output) = {
        // Ctrl+C stops emerge; bunny stays to explain where that leaves things.
        let _careful = crate::interrupt::Careful::start();
        runner.run_quiet(&install, &mut on_line)?
    };
    let install_output = explain::strip_ansi(&install_output);
    progress.finish();
    // What finished installing, even if emerge stopped later (GRUB's boot
    // code is refreshed either way).
    outcome.installed = crate::emerge::completed(&install_output);
    if !ok && crate::interrupt::happened() {
        outcome.log = save_log(
            root,
            &opts.stamp,
            "emerge",
            &format!("{dry_run_log}\n$ {}\n{install_output}", install.join(" ")),
        );
        let text = interrupted_message(
            reached.as_ref(),
            &plan.add_packages,
            outcome,
            if opts.update_all {
                "bunny update"
            } else {
                "bunny switch"
            },
        );
        bail!(
            "{}",
            super::refresh_after_failure(root, runner, outcome, text)?
        );
    }
    let log_text = format!("{dry_run_log}\n$ {}\n{install_output}", install.join(" "));
    outcome.log = save_log(root, &opts.stamp, "emerge", &log_text);

    if !ok && opts.update_all && kept_going(&install_output, outcome) {
        println!(
            "  ✓ Installed {} of {}. ⚠ {} held back (below).",
            outcome.installed.len(),
            crate::words::count(list.len(), "package", "packages"),
            outcome.held_back.len()
        );
        outcome.tips.extend(
            explain::explain(&install_output)
                .iter()
                .filter(|e| is_tip(e))
                .map(|e| e.render()),
        );
        return Ok(());
    }
    let explained = if ok {
        explain::explain(&install_output)
    } else {
        explain::explain_with_logs(root, &install_output)
    };
    // Quiet output: one line for all the skipped updates (`--verbose` and
    // `bunny explain` show each).
    let explained = explain::fold_skipped(explained, outcome.log.as_deref());
    if !ok {
        let mut text = emerge_failed(&explained, outcome);
        if !has_cause(&explained) {
            text = text.replace(
                "bunny doesn't recognise emerge's message yet (it's shown above).",
                &format!(
                    "bunny doesn't recognise emerge's message yet. The end of it:\n\n{}\n",
                    crate::emerge::tail(&install_output, 20)
                ),
            );
        }
        if let Some(log) = &outcome.log {
            text.push_str(&format!("\nemerge's full output is in {}.", log.display()));
        }
        bail!(
            "{}",
            super::refresh_after_failure(root, runner, outcome, text)?
        );
    }
    println!(
        "  ✓ Installed {} package{}.",
        list.len(),
        if list.len() == 1 { "" } else { "s" }
    );
    outcome.messages = crate::emerge::parse_messages(&install_output);
    outcome
        .tips
        .extend(explained.iter().filter(|e| is_tip(e)).map(|e| e.render()));
    Ok(())
}

/// emerge stopped with `--keep-going`'s list of packages it couldn't
/// install, after installing others: the update goes on without them
/// (`outcome.held_back`). False when nothing was installed or emerge
/// stopped for another reason; then it's a failed update, as before.
pub(super) fn kept_going(output: &str, outcome: &mut Outcome) -> bool {
    let held = crate::keep_going::held_back(output);
    if held.is_empty() || outcome.installed.is_empty() {
        return false;
    }
    outcome.messages = crate::emerge::parse_messages(output);
    outcome.held_back = held;
    true
}

/// Shows which packages aren't needed anymore and asks before removing them
/// (even with --yes). Returns false if they weren't removed.
///
/// One exception, so a plain `bunny remove` asks once: when the user
/// already said yes to the plan (not `--yes`) and the list is exactly the
/// packages the plan showed as removed (`planned`), nothing more, bunny
/// doesn't ask again.
///
/// The list comes from bunny's Portage helper when it can answer; then
/// exactly the packages shown are removed (`emerge --depclean =cat/pkg-1.0
/// …`, which still keeps any that something needs). Otherwise from
/// `emerge --depclean --pretend`'s text, as before.
pub(super) fn remove_quietly(
    runner: &mut dyn Runner,
    opts: &Options,
    outcome: &Outcome,
    planned: &[String],
) -> Result<bool> {
    let (list, from_helper) = match crate::helper::depclean(runner) {
        Some(list) => (list, true),
        None => match depclean_from_emerge(runner)? {
            Removals::List(list) => (list, false),
            Removals::Failed => return Ok(false),
            // emerge's output changed shape: let emerge show its own list and ask.
            Removals::Unreadable => return runner.run(&cmd(&["emerge", "--depclean", "--ask"])),
        },
    };
    if list.is_empty() {
        return Ok(true);
    }
    print!("{}", describe_removals(&list));
    let undoable = outcome.snapshot.is_some();
    if !opts.yes && same_as_planned(&list, planned) {
        println!("  These are the packages the plan showed, so removing them now.");
    } else if !(opts.confirm)("Remove them?", undoable)? {
        return Ok(false);
    }
    let mut progress = crate::progress::Ticker::new();
    let mut on_line = |line: &str| {
        if let Some((n, total, name)) = crate::emerge::parse_unmerge_progress(line) {
            progress.step(&format!("[{n}/{total}] Removing {name}"), None, None);
        }
    };
    let mut remove = cmd(&["emerge", "--depclean", "--color=n", "--ask=n"]);
    if from_helper {
        // Only what was shown and agreed to. emerge checks again that
        // nothing needs them, so a difference between the helper and emerge
        // can only mean removing less, never more.
        remove.extend(list.iter().map(|r| format!("={}", r.cpv())));
    }
    let (ok, _) = runner.run_quiet(&remove, &mut on_line)?;
    progress.finish();
    if ok {
        println!(
            "  ✓ Removed {} package{}.",
            list.len(),
            if list.len() == 1 { "" } else { "s" }
        );
    }
    Ok(ok)
}

/// Whether emerge wants to remove exactly the packages the plan showed as
/// leaving the config (world entries, maybe with a `:slot`), and nothing
/// more.
pub(super) fn same_as_planned(list: &[crate::helper::Removal], planned: &[String]) -> bool {
    let mut removing: Vec<&str> = list.iter().map(|r| r.name.as_str()).collect();
    let mut shown: Vec<&str> = planned
        .iter()
        .map(|atom| atom.split(':').next().unwrap_or(atom))
        .collect();
    removing.sort_unstable();
    removing.dedup();
    shown.sort_unstable();
    shown.dedup();
    !removing.is_empty() && removing == shown
}

/// What `emerge --depclean --pretend` said it would remove.
enum Removals {
    List(Vec<crate::helper::Removal>),
    /// emerge failed (it explains on its own when run for real).
    Failed,
    /// The list and the count didn't match: emerge's wording changed.
    Unreadable,
}

/// The fallback when the helper can't answer: emerge's own text.
fn depclean_from_emerge(runner: &mut dyn Runner) -> Result<Removals> {
    let (ok, output) = runner.run_quiet(
        &cmd(&["emerge", "--depclean", "--pretend", "--color=n", "--ask=n"]),
        &mut |_| {},
    )?;
    if !ok {
        return Ok(Removals::Failed);
    }
    let list = crate::emerge::parse_depclean(&output).unwrap_or_default();
    let count = crate::emerge::depclean_count(&output).unwrap_or(0);
    if list.len() != count {
        return Ok(Removals::Unreadable);
    }
    Ok(Removals::List(
        list.iter()
            .map(|cpv| {
                let (name, version) = match crate::import::strip_version(cpv) {
                    Some(name) => (name, &cpv[name.len() + 1..]),
                    None => (cpv.as_str(), ""),
                };
                crate::helper::Removal {
                    name: name.to_string(),
                    version: version.to_string(),
                    needed_by: Vec::new(),
                }
            })
            .collect(),
    ))
}

/// The list shown before asking, one package a line, with why it goes when
/// Portage said (another package in the list was what needed it).
pub(super) fn describe_removals(list: &[crate::helper::Removal]) -> String {
    let mut out =
        String::from("\nThese packages aren't needed anymore (nothing you asked for uses them):\n");
    let name_width = list.iter().map(|r| r.name.len()).max().unwrap_or(0);
    let version_width = list.iter().map(|r| r.version.len()).max().unwrap_or(0);
    for r in list {
        let line = if r.needed_by.is_empty() {
            format!("  - {:<name_width$}  {}", r.name, r.version)
        } else {
            format!(
                "  - {:<name_width$}  {:<version_width$}  (only {} used it)",
                r.name,
                r.version,
                r.needed_by.join(", ")
            )
        };
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// What to tell someone who pressed Ctrl+C while emerge was installing.
/// `reached` is (the package emerge was on, of how many, its name).
pub(super) fn interrupted_message(
    reached: Option<&(usize, usize, String)>,
    asked: &[String],
    outcome: &Outcome,
    command: &str,
) -> String {
    let mut text = String::from("Stopped with Ctrl+C while installing.\n");
    match reached {
        Some((n, total, name)) => {
            let done = n.saturating_sub(1);
            text.push_str(&format!(
                "  {done} of {total} package{} finished installing.\n  \
                 {name} was in progress and didn't.\n",
                if *total == 1 { "" } else { "s" }
            ));
        }
        None => text.push_str("  emerge hadn't started installing anything yet.\n"),
    }
    if !asked.is_empty() {
        text.push_str(&format!(
            "  Your config still lists {}, so `bunny status`\n  will show it as not applied yet.\n",
            asked.join(", ")
        ));
    }
    text.push_str("\nTwo ways on from here:\n");
    if let Some(snapshot) = &outcome.snapshot {
        text.push_str(&format!(
            "  • Undo the whole attempt: `bunny rollback`, then restart. It goes back to\n    \
             {} (the system just before this).\n",
            snapshot.display()
        ));
    }
    text.push_str(&format!(
        "  • Finish it later: `{command}` picks up where this stopped."
    ));
    if let Some(log) = &outcome.log {
        text.push_str(&format!(
            "\nemerge's output so far is in {}.",
            log.display()
        ));
    }
    text
}

/// What to tell the user when emerge stops: bunny's explanation if it
/// recognised the message, and where their old system is.
pub(super) fn emerge_failed(explained: &[explain::Explanation], outcome: &Outcome) -> String {
    let mut text = String::from("emerge stopped, so the changes weren't installed.\n");
    if !has_cause(explained) {
        text.push_str(
            "\nbunny doesn't recognise emerge's message yet (it's shown above).\n\
             If you share it, bunny can learn to explain it.\n",
        );
        text.push_str(&render_notes(explained));
    } else {
        text.push_str(&render_causes(explained));
    }
    text.push_str(&format!(
        "Nothing is lost: your old files are backed up in {}.",
        outcome.backup_dir.display()
    ));
    if let Some(snapshot) = &outcome.snapshot {
        text.push_str(&format!(
            "\nThe system before this change is saved in {} (see `bunny rollback list`).",
            snapshot.display()
        ));
    }
    text.push_str("\nFix the problem, then run the same bunny command again.");
    text
}

/// Whether any explanation can be why emerge stopped: a problem or a
/// warning. Notes (a skipped update, news, the cleanup reminder) never are.
pub(super) fn has_cause(explained: &[explain::Explanation]) -> bool {
    explained.iter().any(is_cause)
}

fn is_cause(e: &explain::Explanation) -> bool {
    e.severity != explain::Severity::Info
}

/// "Here's what happened": the problems, then anything else emerge
/// mentioned, kept apart so a note isn't read as the reason.
fn render_causes(explained: &[explain::Explanation]) -> String {
    let mut text = String::from("\nHere's what happened:\n\n");
    for e in explained.iter().filter(|e| is_cause(e)) {
        text.push_str(&e.render());
        text.push('\n');
    }
    text.push_str(&render_notes(explained));
    text
}

/// emerge's other notices, labelled as not being why it stopped.
fn render_notes(explained: &[explain::Explanation]) -> String {
    let notes: Vec<_> = explained.iter().filter(|e| !is_cause(e)).collect();
    if notes.is_empty() {
        return String::new();
    }
    let mut text = String::from("\nemerge also mentioned (not why it stopped):\n\n");
    for e in notes {
        text.push_str(&e.render());
        text.push('\n');
    }
    text
}

/// emerge's notices worth passing on after a switch. Its reminder to remove
/// unused packages isn't: bunny just did that.
pub(super) fn is_tip(e: &explain::Explanation) -> bool {
    e.severity != explain::Severity::Problem && !e.title.starts_with(explain::DEPCLEAN_REMINDER)
}

/// Nothing was installed after all (emerge refused, or the user said no):
/// put the files back and delete the snapshot taken for this switch, so it
/// doesn't show up as a generation that changed nothing.
pub(super) fn discard(root: &Path, runner: &mut dyn Runner, outcome: &mut Outcome) -> Result<()> {
    restore_files(root, &outcome.backup_dir)?;
    drop_snapshot(runner, outcome)
}

/// Deletes the snapshot taken for this switch (and its note), for a switch
/// that stopped before changing anything.
pub(super) fn drop_snapshot(runner: &mut dyn Runner, outcome: &mut Outcome) -> Result<()> {
    if let Some(snapshot) = outcome.snapshot.take() {
        let (ok, _) = runner.run_quiet(
            &cmd(&["btrfs", "subvolume", "delete", &snapshot.to_string_lossy()]),
            &mut |_| {},
        )?;
        if ok {
            let mut note = snapshot.into_os_string();
            note.push(".toml");
            let _ = std::fs::remove_file(note);
        }
    }
    Ok(())
}

/// Saves emerge's full output, so nothing is lost by not showing it.
pub(super) fn save_log(root: &Path, stamp: &str, what: &str, text: &str) -> Option<PathBuf> {
    let dir = root.join("var/log/bunny");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{stamp}-{what}.log"));
    std::fs::write(&path, text).ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(add: &[&str]) -> Plan {
        Plan {
            add_packages: add.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    fn skipped_libclc() -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/slot-conflict-prebuilt.txt"),
        )
        .unwrap()
    }

    #[test]
    fn a_skipped_update_is_not_shown_as_why_emerge_refused() {
        // The G16 install: emerge's only other words were a skipped libclc
        // update, and bunny showed that as the problem.
        let text = refusal_message(&skipped_libclc(), &[], None);
        assert!(
            text.contains("doesn't recognise emerge's message"),
            "{text}"
        );
        assert!(!text.contains("Here's what happened"), "{text}");
        assert!(
            text.contains("emerge also mentioned (not why it stopped):"),
            "{text}"
        );
        assert!(!text.contains("prebuilt = false"), "{text}");
        assert!(!has_cause(&explain::explain(&skipped_libclc())));
    }

    #[test]
    fn several_skipped_updates_are_one_line_pointing_at_the_log() {
        let text = refusal_message(
            &skipped_libclc(),
            &[],
            Some(PathBuf::from("/var/log/bunny/1-emerge.log")),
        );
        assert!(
            text.contains("emerge left out 2 updates for now (libclc and spirv-tools)."),
            "{text}"
        );
        assert!(
            text.contains("bunny explain /var/log/bunny/1-emerge.log"),
            "{text}"
        );
        assert!(!text.contains("Don't compile anything"), "{text}");
    }

    #[test]
    fn a_skipped_update_comes_after_the_real_problem() {
        let output = format!(
            "{}\nThe following license changes are necessary to proceed:\n \
             (see \"package.license\" in the portage(5) man page for more details)\n\
             >=media-sound/spotify-1.3.4 Spotify\n",
            skipped_libclc()
        );
        let text = refusal_message(&output, &[], None);
        let happened = text.find("Here's what happened").expect(&text);
        let licence = text.find("Spotify").expect(&text);
        let note = text.find("not why it stopped").expect(&text);
        let libclc = text.find("libclc").expect(&text);
        assert!(
            happened < licence && licence < note && note < libclc,
            "{text}"
        );
    }

    #[test]
    fn a_failed_switch_reads_the_package_log() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let screen = std::fs::read_to_string(fixtures.join("failed-quiet.txt")).unwrap();
        let root = tempfile::tempdir().unwrap();
        let log = root.path().join("var/tmp/portage/app-misc/foo-6.1.2/temp");
        std::fs::create_dir_all(&log).unwrap();
        std::fs::copy(fixtures.join("build-log-404.txt"), log.join("build.log")).unwrap();
        let found = explain::explain_with_logs(root.path(), &screen);
        assert_eq!(
            found[0].title, "Couldn't download the source code for foo.",
            "{found:#?}"
        );
        // Without the log, it still says which package and where to look.
        let found = explain::explain_with_logs(Path::new("/nonexistent"), &screen);
        assert!(found[0].title.starts_with("foo couldn't be installed"));
    }

    #[test]
    fn an_installed_dependency_new_to_world_is_not_left_out() {
        // [desktop] adds sys-apps/dbus to the world file, but the base
        // system already has it, so emerge's @world plan doesn't list it.
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("var/db/pkg/sys-apps/dbus-1.16.2-r2")).unwrap();
        std::fs::create_dir_all(dir.path().join("var/db/pkg/sys-auth")).unwrap();
        let p = plan(&["sys-apps/dbus", "sys-auth/elogind", "gui-wm/mangowm"]);
        let list = vec![Merge {
            name: "gui-wm/mangowm".into(),
            version: "0.18.6".into(),
            from: None,
            action: crate::emerge::Action::New,
            binary: false,
            why: crate::emerge::Why::default(),
        }];
        assert_eq!(left_out(dir.path(), &p, &list), ["sys-auth/elogind"]);
    }

    #[test]
    fn another_slot_of_an_installed_package_is_left_out() {
        // PR #605's VM test, December 30: firefox-bin's esr was installed
        // and the config asked for rapid, which bunny.lock held back. bunny
        // took esr for it, installed nothing, removed esr as no longer
        // needed, and said the system matched.
        let dir = tempfile::tempdir().unwrap();
        let esr = dir.path().join("var/db/pkg/www-client/firefox-bin-153.7.0");
        std::fs::create_dir_all(&esr).unwrap();
        std::fs::write(esr.join("SLOT"), "esr\n").unwrap();
        let p = plan(&["www-client/firefox-bin:rapid"]);
        assert_eq!(
            left_out(dir.path(), &p, &[]),
            ["www-client/firefox-bin:rapid"]
        );
        let p = plan(&["www-client/firefox-bin:esr", "www-client/firefox-bin"]);
        assert!(left_out(dir.path(), &p, &[]).is_empty());
    }

    #[test]
    fn a_package_with_a_slot_is_matched_by_its_name() {
        // The G16 (November 28): net-misc/freerdp:3 and sys-fs/fuse:0 were
        // in emerge's plan as net-misc/freerdp and sys-fs/fuse, but called
        // left out, so the switch stopped with an unrelated warning.
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("var/db/pkg/sys-fs/fuse-2.9.9-r2")).unwrap();
        let p = plan(&["net-misc/freerdp:3", "sys-fs/fuse:0", "app-misc/tmux:0"]);
        let merge = |name: &str| Merge {
            name: name.into(),
            version: "1".into(),
            from: None,
            action: crate::emerge::Action::New,
            binary: true,
            why: crate::emerge::Why::default(),
        };
        // freerdp is in the plan; fuse is installed already; tmux is missing.
        let list = vec![merge("net-misc/freerdp")];
        assert_eq!(left_out(dir.path(), &p, &list), ["app-misc/tmux:0"]);
    }
}
