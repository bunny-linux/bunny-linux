//! A preview bunny keeps itself up to date.
//!
//! A release of bunny is a normal package: `bunny update` brings the next
//! one with everything else. A **preview** install has bunny built from
//! the newest code (`app-admin/bunny-9999`), which has no version number,
//! so to Portage nothing ever looks newer and an update leaves it alone.
//! On the G16 that meant typing `emerge --oneshot =app-admin/bunny-9999` by
//! hand after every fix (December 16 and 17).
//!
//! `bunny update` now asks the repository which commit is newest, compares
//! it with the one this bunny was built from, and rebuilds bunny when
//! they differ, after everything else, inside the same snapshot.

use std::path::Path;

use crate::apply::Runner;

/// Where bunny's code is, as in the ebuild's `EGIT_REPO_URI`.
pub const REPOSITORY: &str = "https://github.com/bunny-linux/bunny-linux.git";
/// The preview's package, as emerge is asked for it.
pub const PACKAGE: &str = "=app-admin/bunny-9999";
/// Its entry in Portage's list of installed packages.
const INSTALLED: &str = "var/db/pkg/app-admin/bunny-9999";
/// Where the ebuild notes the commit it built (newer preview builds).
const COMMIT_FILE: &str = "usr/share/bunny/commit";
/// bunny's own note of the commit it last rebuilt itself from, for a build
/// that recorded nothing else (so it isn't rebuilt at every update).
const OWN_NOTE: &str = "var/lib/bunny/preview-commit";

/// Whether this system's bunny is a preview build (from the newest code).
pub fn is_preview(root: &Path) -> bool {
    root.join(INSTALLED).is_dir()
}

/// A full commit id: 40 letters and digits, as git writes them.
fn commit_id(text: &str) -> Option<String> {
    let id = text.trim();
    (id.len() == 40 && id.chars().all(|c| c.is_ascii_hexdigit())).then(|| id.to_lowercase())
}

/// The commit this bunny was built from: the ebuild's note; or (builds from
/// before the note) what Portage kept of the build, where git-r3 recorded
/// it as `EGIT_VERSION`; or bunny's own note from the last time it rebuilt
/// itself.
pub fn built_from(root: &Path, runner: &mut dyn Runner) -> Option<String> {
    let noted = |file: &str| {
        std::fs::read_to_string(root.join(file))
            .ok()
            .and_then(|text| commit_id(&text))
    };
    if let Some(id) = noted(COMMIT_FILE) {
        return Some(id);
    }
    let kept = root.join(INSTALLED).join("environment.bz2");
    runner
        .output(&["bzcat".to_string(), kept.to_string_lossy().into_owned()])
        .ok()
        .flatten()
        .and_then(|text| from_build_environment(&text))
        .or_else(|| noted(OWN_NOTE))
}

/// After a rebuild that still left nothing saying which commit was built:
/// bunny notes the one it asked for itself. Best effort.
fn note_if_unrecorded(root: &Path, newest: &str, runner: &mut dyn Runner) {
    // Read again without bunny's own note counting: the new build may say.
    let _ = std::fs::remove_file(root.join(OWN_NOTE));
    if built_from(root, runner).is_none() {
        let path = root.join(OWN_NOTE);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, format!("{newest}\n"));
    }
}

/// `EGIT_VERSION` in the environment Portage saved from the build.
fn from_build_environment(text: &str) -> Option<String> {
    text.lines()
        .filter_map(|line| line.split_once("EGIT_VERSION=").map(|(_, value)| value))
        .find_map(|value| commit_id(value.trim_matches(['"', '\'', ';', ' '])))
}

/// The newest commit of bunny's code, asked from the repository. Only
/// reads; gives up after 20 seconds (no network, a slow one).
pub fn newest() -> Option<String> {
    let out = std::process::Command::new("timeout")
        .args(["20", "git", "ls-remote", REPOSITORY, "refs/heads/main"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| from_ls_remote(&String::from_utf8_lossy(&out.stdout)))?
}

/// The commit in `git ls-remote`'s answer ("<commit>\trefs/heads/main").
fn from_ls_remote(text: &str) -> Option<String> {
    text.lines()
        .find(|line| line.ends_with("refs/heads/main"))
        .and_then(|line| commit_id(line.split_whitespace().next()?))
}

/// Where a preview bunny stands against the newest code.
#[derive(Debug, PartialEq)]
pub enum State {
    /// Built from the newest commit.
    Newest(String),
    /// Newer code is out.
    Behind { yours: String, newest: String },
    /// Newer code can be had, but which commit this bunny was built from
    /// isn't recorded: rebuilt once to be sure (and to record it).
    Unrecorded { newest: String },
    /// The repository couldn't be asked (no network, no git).
    CouldntCheck,
}

pub fn state(yours: Option<String>, newest: Option<String>) -> State {
    match (yours, newest) {
        (_, None) => State::CouldntCheck,
        (Some(yours), Some(newest)) if yours == newest => State::Newest(newest),
        (Some(yours), Some(newest)) => State::Behind { yours, newest },
        (None, Some(newest)) => State::Unrecorded { newest },
    }
}

/// The first seven characters, as git shows a commit.
fn short(commit: &str) -> &str {
    &commit[..commit.len().min(7)]
}

impl State {
    /// Whether bunny is rebuilt with this update.
    pub fn rebuilds(&self) -> bool {
        matches!(self, State::Behind { .. } | State::Unrecorded { .. })
    }

    /// What `bunny update` says before it asks, so the rebuild isn't a
    /// surprise. One paragraph; the caller wraps it.
    pub fn before(&self) -> String {
        let what = "bunny itself is a preview build (made from its newest code, not a release).";
        match self {
            State::Newest(commit) => format!(
                "{what} It's already the newest ({}), so it stays as it is.",
                short(commit)
            ),
            State::Behind { yours, newest } => format!(
                "{what} Newer code is out (yours: {}, newest: {}), so bunny is rebuilt too, \
                 after everything else: a few minutes of compiling.",
                short(yours),
                short(newest)
            ),
            State::Unrecorded { newest } => format!(
                "{what} Which code yours was built from isn't recorded, so bunny is rebuilt \
                 from the newest ({}) to be sure, after everything else: a few minutes of \
                 compiling.",
                short(newest)
            ),
            State::CouldntCheck => format!(
                "{what} bunny couldn't ask for the newest code (no network, or git is \
                 missing), so it stays as it is. `bunny update` checks again next time."
            ),
        }
    }
}

/// Rebuilds bunny from the newest code. The note says how it went, in
/// plain words; a failed build leaves the bunny that's running in place.
pub fn rebuild(root: &Path, state: &State, runner: &mut dyn Runner) -> anyhow::Result<String> {
    let cmd: Vec<String> = ["emerge", "--oneshot", "--quiet-build", PACKAGE]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let (ok, said) = runner.run_quiet(&cmd, &mut |_| {})?;
    if runner.dry() {
        return Ok(String::new());
    }
    if let (true, State::Behind { newest, .. } | State::Unrecorded { newest }) = (ok, state) {
        note_if_unrecorded(root, newest, runner);
    }
    Ok(if ok {
        match state {
            State::Behind { yours, newest } => format!(
                "✓ bunny itself: rebuilt from the newest code ({} → {}).",
                short(yours),
                short(newest)
            ),
            State::Unrecorded { newest } => format!(
                "✓ bunny itself: rebuilt from the newest code ({}).",
                short(newest)
            ),
            _ => "✓ bunny itself: rebuilt from the newest code.".to_string(),
        }
    } else {
        let said = crate::explain::strip_ansi(&said);
        let tail: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
        let tail = tail[tail.len().saturating_sub(6)..].join("\n    ");
        format!(
            "⚠ bunny itself couldn't be rebuilt from the newest code, so the one you have \
             stays (it still works). The rest of the update is done. What emerge said:\n    \
             {tail}\n  To try again: bunny update"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const NEW: &str = "2222222bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    /// Answers `bzcat` with what Portage kept of a build, and records
    /// everything else it's asked to run.
    struct Fake {
        kept: Option<String>,
        emerge_ok: bool,
        ran: Vec<String>,
    }
    impl Runner for Fake {
        fn run(&mut self, cmd: &[String]) -> anyhow::Result<bool> {
            self.ran.push(cmd.join(" "));
            Ok(self.emerge_ok)
        }
        fn output(&mut self, cmd: &[String]) -> anyhow::Result<Option<String>> {
            self.ran.push(cmd.join(" "));
            Ok(self.kept.clone())
        }
        fn run_quiet(
            &mut self,
            cmd: &[String],
            _: &mut dyn FnMut(&str),
        ) -> anyhow::Result<(bool, String)> {
            self.ran.push(cmd.join(" "));
            Ok((self.emerge_ok, "error: could not compile `bunny`\n".into()))
        }
    }
    fn fake(kept: Option<&str>, emerge_ok: bool) -> Fake {
        Fake {
            kept: kept.map(str::to_string),
            emerge_ok,
            ran: Vec::new(),
        }
    }

    #[test]
    fn a_preview_is_the_package_without_a_version() {
        let root = tempfile::tempdir().unwrap();
        assert!(!is_preview(root.path()));
        std::fs::create_dir_all(root.path().join("var/db/pkg/app-admin/bunny-0.2.0")).unwrap();
        assert!(!is_preview(root.path()), "a release");
        std::fs::create_dir_all(root.path().join(INSTALLED)).unwrap();
        assert!(is_preview(root.path()));
    }

    #[test]
    fn knows_which_code_it_was_built_from() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join(INSTALLED)).unwrap();
        // An older build: only what Portage kept (git-r3's EGIT_VERSION).
        let kept = format!("declare -x EAPI=\"8\"\ndeclare -x EGIT_VERSION=\"{OLD}\"\ndeclare -x P=\"bunny-9999\"\n");
        let mut runner = fake(Some(&kept), true);
        assert_eq!(built_from(r, &mut runner).as_deref(), Some(OLD));
        assert!(runner.ran[0].starts_with("bzcat "), "{:?}", runner.ran);
        assert!(runner.ran[0].ends_with("bunny-9999/environment.bz2"));
        // Nothing kept, or nothing usable in it: not known.
        assert_eq!(built_from(r, &mut fake(None, true)), None);
        assert_eq!(
            built_from(r, &mut fake(Some("EGIT_VERSION=\"main\"\n"), true)),
            None
        );
        // A newer build: the ebuild's own note wins, and nothing is run.
        std::fs::create_dir_all(r.join("usr/share/bunny")).unwrap();
        std::fs::write(r.join(COMMIT_FILE), format!("{NEW}\n")).unwrap();
        let mut runner = fake(Some(&kept), true);
        assert_eq!(built_from(r, &mut runner).as_deref(), Some(NEW));
        assert!(runner.ran.is_empty());
    }

    #[test]
    fn reads_the_repositorys_answer() {
        assert_eq!(
            from_ls_remote(&format!("{NEW}\trefs/heads/main\n")).as_deref(),
            Some(NEW)
        );
        assert_eq!(
            from_ls_remote(&format!("{NEW}\trefs/heads/maintenance\n")),
            None
        );
        assert_eq!(from_ls_remote("fatal: unable to access\n"), None);
        assert_eq!(from_ls_remote(""), None);
    }

    #[test]
    fn says_what_will_happen_before_asking() {
        let behind = state(Some(OLD.into()), Some(NEW.into()));
        assert!(behind.rebuilds());
        let said = behind.before();
        assert!(said.contains("yours: 1111111, newest: 2222222"), "{said}");
        assert!(said.contains("so bunny is rebuilt too"), "{said}");

        let newest = state(Some(NEW.into()), Some(NEW.into()));
        assert!(!newest.rebuilds());
        assert!(newest.before().contains("already the newest (2222222)"));

        let unrecorded = state(None, Some(NEW.into()));
        assert!(unrecorded.rebuilds());
        assert!(unrecorded.before().contains("isn't recorded"));

        // No network: nothing is rebuilt on a guess.
        for yours in [None, Some(OLD.to_string())] {
            let unknown = state(yours, None);
            assert_eq!(unknown, State::CouldntCheck);
            assert!(!unknown.rebuilds());
            assert!(unknown
                .before()
                .contains("couldn't ask for the newest code"));
        }
        // Wrapped for the terminal by the caller.
        for s in [behind, newest, unrecorded, State::CouldntCheck] {
            let shown = crate::progress::say(&s.before());
            assert!(shown.lines().all(|l| l.chars().count() <= 80), "{shown}");
        }
    }

    #[test]
    fn rebuilds_with_emerge_and_says_how_it_went() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let behind = state(Some(OLD.into()), Some(NEW.into()));
        let mut runner = fake(None, true);
        let note = rebuild(r, &behind, &mut runner).unwrap();
        assert_eq!(
            runner.ran[0],
            "emerge --oneshot --quiet-build =app-admin/bunny-9999"
        );
        // The new build recorded nothing, so bunny notes the commit itself:
        // the next update doesn't rebuild again.
        assert_eq!(built_from(r, &mut fake(None, true)).as_deref(), Some(NEW));
        assert_eq!(
            note,
            "✓ bunny itself: rebuilt from the newest code (1111111 → 2222222)."
        );
        // A build that fails: the old bunny stays, and the note says so.
        let note = rebuild(r, &behind, &mut fake(None, false)).unwrap();
        assert!(
            note.starts_with("⚠ bunny itself couldn't be rebuilt"),
            "{note}"
        );
        assert!(
            note.contains("the one you have stays (it still works)"),
            "{note}"
        );
        assert!(note.contains("could not compile `bunny`"), "{note}");
        assert!(note.ends_with("To try again: bunny update"), "{note}");
        // A build that says which commit it is: bunny's own note isn't kept.
        std::fs::create_dir_all(r.join("usr/share/bunny")).unwrap();
        std::fs::write(r.join(COMMIT_FILE), format!("{NEW}\n")).unwrap();
        rebuild(r, &behind, &mut fake(None, true)).unwrap();
        assert!(!r.join(OWN_NOTE).exists());
    }
}
