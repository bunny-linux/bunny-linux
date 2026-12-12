//! Portage itself first. When a new version of Portage is available,
//! Gentoo asks to update it on its own before anything else
//! (`emerge --oneshot sys-apps/portage`): a new Portage can fix problems
//! that would break the rest of the update, like a package tree the old
//! version can't read. `bunny update` does that step for you.

use std::cmp::Ordering;
use std::path::Path;

use anyhow::{bail, Result};

use super::install::{emerge_failed, save_log};
use super::{cmd, Options, Outcome, Runner};
use crate::explain;

const PORTAGE: &str = "sys-apps/portage";

/// The installed Portage and the newer one available.
#[derive(Debug, PartialEq)]
pub(super) struct NewPortage {
    pub from: String,
    pub to: String,
}

/// Whether a newer Portage is available, from Portage's own `portageq`.
/// `None` when it's current, or when that can't be told (a test root, no
/// `portageq`): then the update goes on as before.
pub(super) fn available(runner: &mut dyn Runner) -> Result<Option<NewPortage>> {
    if runner.dry() {
        return Ok(None);
    }
    let version = |answer: Option<String>| -> Option<String> {
        let answer = answer?;
        let version = answer.trim().strip_prefix(PORTAGE)?.strip_prefix('-')?;
        (!version.is_empty()).then(|| version.to_string())
    };
    let Some(from) = version(runner.output(&cmd(&["portageq", "best_version", "/", PORTAGE]))?)
    else {
        return Ok(None);
    };
    let Some(to) = version(runner.output(&cmd(&["portageq", "best_visible", "/", PORTAGE]))?)
    else {
        return Ok(None);
    };
    Ok((compare(&to, &from) == Ordering::Greater).then_some(NewPortage { from, to }))
}

/// Compares two Gentoo versions like `3.0.72` and `3.0.70-r1`: the
/// numbers, then the revision. Suffixes like `_rc1` count as older than
/// the plain version, which is all this needs.
fn compare(a: &str, b: &str) -> Ordering {
    let parts = |v: &str| {
        let (main, revision) = match v.rsplit_once("-r") {
            Some((main, r)) if r.chars().all(|c| c.is_ascii_digit()) && !r.is_empty() => {
                (main, r.parse::<u64>().unwrap_or(0))
            }
            _ => (v, 0),
        };
        let (numbers, suffix) = match main.split_once('_') {
            Some((numbers, suffix)) => (numbers, Some(suffix)),
            None => (main, None),
        };
        let numbers: Vec<u64> = numbers
            .split('.')
            .map(|n| {
                n.trim_end_matches(|c: char| c.is_ascii_alphabetic())
                    .parse()
                    .unwrap_or(0)
            })
            .collect();
        // A plain release comes after its _rc, _beta, _alpha or _pre.
        let release = u8::from(suffix.is_none_or(|s| s.starts_with('p')));
        (numbers, release, revision)
    };
    parts(a).cmp(&parts(b))
}

/// What bunny says before updating Portage on its own.
pub(super) fn note(new: &NewPortage) -> String {
    format!(
        "Portage itself has an update ({} → {}). Gentoo recommends updating it\n\
         on its own first, so bunny does that now, then works out the rest of\n\
         the update with the new version.",
        new.from, new.to
    )
}

/// Updates Portage on its own (quietly, with a progress line, or with
/// emerge's own output when `verbose`). A failure stops the update with
/// emerge's message explained; nothing else has been installed yet.
pub(super) fn update(
    root: &Path,
    new: &NewPortage,
    runner: &mut dyn Runner,
    opts: &Options,
    outcome: &mut Outcome,
) -> Result<()> {
    println!("\n{}", note(new));
    let mut emerge = cmd(&["emerge", "--oneshot", "--update", "--ask=n"]);
    let (ok, output) = if opts.verbose {
        emerge.push("--verbose".into());
        if opts.color {
            emerge.push("--color=y".into());
        }
        emerge.push(PORTAGE.into());
        runner.run_captured(&emerge)?
    } else {
        emerge.extend(["--color=n".into(), "--quiet-build=y".into(), PORTAGE.into()]);
        let mut progress = crate::progress::Ticker::new();
        progress.step(&format!("Updating Portage to {}", new.to), None, None);
        let (ok, output) = {
            let _careful = crate::interrupt::Careful::start();
            runner.run_quiet(&emerge, &mut |_| {})?
        };
        progress.finish();
        (ok, output)
    };
    let output = explain::strip_ansi(&output);
    if !ok {
        let log = save_log(
            root,
            &opts.stamp,
            "emerge-portage",
            &format!("$ {}\n{output}", emerge.join(" ")),
        );
        let explained = explain::explain_with_logs(root, &output);
        let mut text = format!(
            "Updating Portage on its own didn't work, so bunny stopped before \
             updating anything else.\n{}",
            emerge_failed(&explained, outcome)
        );
        if let Some(log) = log {
            text.push_str(&format!("\nemerge's full output is in {}.", log.display()));
        }
        bail!("{text}");
    }
    println!("  ✓ Portage is now {}.", new.to);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_gentoo_versions() {
        assert_eq!(compare("3.0.72", "3.0.70"), Ordering::Greater);
        assert_eq!(compare("3.0.70-r1", "3.0.70"), Ordering::Greater);
        assert_eq!(compare("3.0.70", "3.0.70"), Ordering::Equal);
        assert_eq!(compare("3.0.9", "3.0.10"), Ordering::Less);
        assert_eq!(compare("3.1.0", "3.0.99-r3"), Ordering::Greater);
        assert_eq!(compare("3.0.72_rc1", "3.0.72"), Ordering::Less);
        assert_eq!(compare("3.0.72_p1", "3.0.72_rc1"), Ordering::Greater);
    }

    struct Answers(Option<&'static str>, Option<&'static str>);

    impl Runner for Answers {
        fn run(&mut self, _cmd: &[String]) -> Result<bool> {
            Ok(true)
        }
        fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
            Ok(match cmd[1].as_str() {
                "best_version" => self.0.map(String::from),
                "best_visible" => self.1.map(String::from),
                _ => None,
            })
        }
    }

    #[test]
    fn finds_a_newer_portage() {
        let mut runner = Answers(
            Some("sys-apps/portage-3.0.70\n"),
            Some("sys-apps/portage-3.0.72\n"),
        );
        assert_eq!(
            available(&mut runner).unwrap(),
            Some(NewPortage {
                from: "3.0.70".into(),
                to: "3.0.72".into()
            })
        );
    }

    #[test]
    fn says_nothing_when_portage_is_current_or_unknown() {
        let same = "sys-apps/portage-3.0.72\n";
        assert_eq!(
            available(&mut Answers(Some(same), Some(same))).unwrap(),
            None
        );
        // Only an older one is visible (the installed one was masked
        // since): that's not "an update".
        assert_eq!(
            available(&mut Answers(Some(same), Some("sys-apps/portage-3.0.70"))).unwrap(),
            None
        );
        // portageq missing or answering nothing.
        assert_eq!(available(&mut Answers(None, Some(same))).unwrap(), None);
        assert_eq!(available(&mut Answers(Some(same), Some(""))).unwrap(), None);
    }

    #[test]
    fn the_note_names_both_versions() {
        let shown = note(&NewPortage {
            from: "3.0.70".into(),
            to: "3.0.72".into(),
        });
        assert!(shown.contains("3.0.70 → 3.0.72"), "{shown}");
        assert!(shown.contains("on its own first"), "{shown}");
    }
}
