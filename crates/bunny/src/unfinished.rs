//! A switch or update that didn't finish.
//!
//! Once a switch has taken its snapshot and starts changing the system, it
//! leaves a small note, `/var/lib/bunny/unfinished.toml`, and takes it away
//! again at the end. So if the switch stops part-way (Ctrl+C while emerge
//! installs, emerge failing, the power going off, bunny being killed), the
//! note stays and `bunny status` can say so in plain words, with the two
//! ways on: run the same command again to finish it, or roll back.
//!
//! The note lives in the system itself (not in `/.snapshots`), on purpose:
//! it's written *after* the snapshot, so rolling back to that snapshot takes
//! the note away with everything else the switch did. And a snapshot taken
//! later, while a stopped switch was still unfinished, keeps its note, which
//! is right: that system really is half-changed.
//!
//! A switch that stops before changing anything (or puts everything back)
//! leaves whatever note was there before it, untouched.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Where the note is, under the system's root.
pub const FILE: &str = "var/lib/bunny/unfinished.toml";

/// Which command it was.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Switch,
    Update,
}

impl What {
    fn words(self) -> &'static str {
        match self {
            What::Switch => "a switch",
            What::Update => "an update",
        }
    }

    /// The command that picks up where it stopped.
    pub fn command(self) -> &'static str {
        match self {
            What::Switch => "bunny switch",
            What::Update => "bunny update",
        }
    }
}

/// How it stopped, when bunny was still there to see it. A note without
/// one means bunny itself was stopped (killed, a crash, the power).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Ctrl+C while emerge was installing.
    CtrlC,
    /// Something failed (emerge, a service, the boot menu); bunny said
    /// what at the time.
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unfinished {
    pub what: What,
    /// When it started, like `20261218-101500` (UTC, as snapshot names).
    pub at: String,
    /// What it was going to change, as in the plan's summary.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// The snapshot taken just before it (`bunny-<stamp>`), if there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Why>,
}

fn path(root: &Path) -> PathBuf {
    root.join(FILE)
}

/// The note, if a switch or update didn't finish. A note that can't be read
/// counts as none (status never fails over it).
pub fn read(root: &Path) -> Option<Unfinished> {
    let text = std::fs::read_to_string(path(root)).ok()?;
    toml::from_str(&text).ok()
}

/// Writes the note: a switch is about to change the system.
pub fn start(root: &Path, note: &Unfinished) -> Result<()> {
    write(root, note)
}

fn write(root: &Path, note: &Unfinished) -> Result<()> {
    let file = path(root);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("Couldn't create {}", dir.display()))?;
    }
    crate::atomic::write(&file, toml::to_string(note)?)
        .with_context(|| format!("Couldn't write {}", file.display()))
}

/// The switch stopped and bunny saw how: added to the note (if there is
/// one; a switch that stopped before writing it changed nothing).
pub fn stopped(root: &Path, why: Why) -> Result<()> {
    match read(root) {
        Some(mut note) => {
            note.stopped = Some(why);
            write(root, &note)
        }
        None => Ok(()),
    }
}

/// The switch finished: the note goes.
pub fn finished(root: &Path) -> Result<()> {
    match std::fs::remove_file(path(root)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("Couldn't remove {}", path(root).display()))
        }
        _ => Ok(()),
    }
}

/// The switch changed nothing after all (it stopped early, or put
/// everything back): the note from before it, if any, is put back as it was.
pub fn put_back(root: &Path, earlier: Option<&Unfinished>) -> Result<()> {
    match earlier {
        Some(note) => write(root, note),
        None => finished(root),
    }
}

/// Packages the stopped switch was taking out and hadn't removed yet.
///
/// A switch writes the new world file (the list of what you asked for) in
/// its step 3 and only removes packages in step 6. Stopped in between (the
/// power going off during the removal, say), the world file no longer lists
/// them, so comparing it with the config finds nothing to remove, and the
/// same command again would say there's nothing to do. The world file as it
/// was before the switch is in the switch's backup folder: what it listed
/// that neither the config (`wanted`) nor the world file now (`current`)
/// does, and that is still installed, is what's left to remove.
///
/// A backup that can't be read gives none: the switch that finishes still
/// runs emerge's cleanup, which then asks before it removes anything.
pub fn removals_left(
    root: &Path,
    note: &Unfinished,
    wanted: &BTreeSet<String>,
    current: &BTreeSet<String>,
) -> Vec<String> {
    let before = root
        .join(BACKUPS)
        .join(&note.at)
        .join(crate::apply::WORLD_BACKUP);
    let Ok(text) = std::fs::read_to_string(before) else {
        return Vec::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|atom| !atom.is_empty() && !atom.starts_with('#'))
        .filter(|atom| !wanted.contains(*atom) && !current.contains(*atom))
        .filter(|atom| crate::portage::is_installed(root, atom) == Some(true))
        .map(String::from)
        .collect()
}

/// Where switches keep their backups, one folder per switch named by its
/// stamp (the note's `at`).
const BACKUPS: &str = "var/lib/bunny/backups";

/// Whether another bunny command holds `/run/bunny.lock` right now (only
/// asked on the real system). Then a note is a switch still running, not
/// one that stopped.
pub fn running_now() -> bool {
    use std::os::unix::io::AsRawFd;
    let Ok(file) = std::fs::File::open("/run/bunny.lock") else {
        return false;
    };
    // SAFETY: flock on a file descriptor we own; a shared lock taken here
    // is let go when `file` closes.
    let taken = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } == 0;
    !taken
}

impl Unfinished {
    /// What `bunny status` says, after the label: "a switch stopped with
    /// Ctrl+C". `running` when bunny is still at it.
    pub fn headline(&self, running: bool) -> String {
        let what = self.what.words();
        if running {
            return format!("{what} is running right now");
        }
        match self.stopped {
            Some(Why::CtrlC) => format!("{what} was stopped with Ctrl+C"),
            Some(Why::Error) => format!("{what} stopped part-way"),
            None => format!("{what} didn't finish"),
        }
    }

    /// The lines under the headline: what it was doing, what that leaves,
    /// and the two ways on. Commands get lines of their own, to copy.
    /// `admin` is the admin command ("sudo" or "doas") put before the
    /// commands, which need root.
    pub fn explain(&self, running: bool, admin: &str) -> Vec<String> {
        let mut lines = Vec::new();
        if !self.summary.is_empty() {
            lines.push(format!("It was doing: {}", self.summary));
        }
        if running {
            lines.push("Wait for it to finish before changing anything else.".into());
            return lines;
        }
        if self.stopped.is_none() {
            lines.push("bunny itself was stopped (closed, killed, or power lost).".into());
        }
        lines.push("Some of its changes are in, some aren't. To finish it:".into());
        lines.push(format!("  {admin} {}", self.what.command()));
        if self.generation.is_some() {
            lines.push("Or undo it (back to just before it), then restart:".into());
            lines.push(format!("  {admin} bunny rollback"));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note() -> Unfinished {
        Unfinished {
            what: What::Switch,
            at: "20261218-101500".into(),
            summary: "+ tmux".into(),
            generation: Some("bunny-20261218-101500".into()),
            stopped: None,
        }
    }

    #[test]
    fn a_note_is_written_read_and_taken_away() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(read(root.path()), None);
        start(root.path(), &note()).unwrap();
        assert_eq!(read(root.path()), Some(note()));
        stopped(root.path(), Why::CtrlC).unwrap();
        assert_eq!(read(root.path()).unwrap().stopped, Some(Why::CtrlC));
        // No half-written copy beside it.
        let names: Vec<_> = std::fs::read_dir(root.path().join("var/lib/bunny"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, ["unfinished.toml"]);
        finished(root.path()).unwrap();
        assert_eq!(read(root.path()), None);
        // Twice is fine.
        finished(root.path()).unwrap();
    }

    #[test]
    fn stopped_without_a_note_writes_none() {
        let root = tempfile::tempdir().unwrap();
        stopped(root.path(), Why::Error).unwrap();
        assert_eq!(read(root.path()), None);
    }

    #[test]
    fn putting_back_keeps_the_earlier_note() {
        let root = tempfile::tempdir().unwrap();
        let mut earlier = note();
        earlier.stopped = Some(Why::CtrlC);
        start(root.path(), &earlier).unwrap();
        // A new switch starts, then puts everything back.
        let mut newer = note();
        newer.at = "20261218-110000".into();
        start(root.path(), &newer).unwrap();
        put_back(root.path(), Some(&earlier)).unwrap();
        assert_eq!(read(root.path()), Some(earlier));
        put_back(root.path(), None).unwrap();
        assert_eq!(read(root.path()), None);
    }

    #[test]
    fn a_broken_note_counts_as_none() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("var/lib/bunny")).unwrap();
        std::fs::write(root.path().join(FILE), "what = 3").unwrap();
        assert_eq!(read(root.path()), None);
    }

    #[test]
    fn says_how_it_stopped_and_both_ways_on() {
        let mut n = note();
        n.stopped = Some(Why::CtrlC);
        assert_eq!(n.headline(false), "a switch was stopped with Ctrl+C");
        let lines = n.explain(false, "doas");
        assert_eq!(
            lines,
            [
                "It was doing: + tmux",
                "Some of its changes are in, some aren't. To finish it:",
                "  doas bunny switch",
                "Or undo it (back to just before it), then restart:",
                "  doas bunny rollback",
            ]
        );

        n.stopped = Some(Why::Error);
        n.what = What::Update;
        assert_eq!(n.headline(false), "an update stopped part-way");
        assert!(n
            .explain(false, "doas")
            .contains(&"  doas bunny update".to_string()));

        // Killed: bunny couldn't say why, so status says what it can.
        n.stopped = None;
        assert_eq!(n.headline(false), "an update didn't finish");
        assert!(n.explain(false, "doas")[1].starts_with("bunny itself was stopped"));

        // No snapshot: no rollback to offer.
        n.generation = None;
        assert!(!n
            .explain(false, "doas")
            .iter()
            .any(|l| l.contains("rollback")));
    }

    #[test]
    fn a_switch_still_running_says_to_wait() {
        let n = note();
        assert_eq!(n.headline(true), "a switch is running right now");
        let lines = n.explain(true, "doas");
        assert!(lines.iter().any(|l| l.contains("Wait for it to finish")));
        assert!(!lines.iter().any(|l| l.contains("bunny switch")));
    }

    #[test]
    fn every_line_fits_80_columns() {
        let mut n = note();
        for why in [None, Some(Why::CtrlC), Some(Why::Error)] {
            n.stopped = why;
            for running in [false, true] {
                // The status label column takes 16.
                assert!(16 + n.headline(running).chars().count() <= 80);
                for line in n.explain(running, "doas") {
                    assert!(16 + line.chars().count() <= 80, "too wide: {line}");
                }
            }
        }
    }

    #[test]
    fn removals_left_are_what_the_old_world_file_had_and_is_still_installed() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        let n = note();
        let put = |path: &str, text: &str| {
            let path = r.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        put(
            &format!("var/lib/bunny/backups/{}/world", n.at),
            "# a comment\napp-editors/neovim\napp-misc/tmux\ndev-lang/go\napp-misc/gone\n\n",
        );
        for pkg in [
            "app-editors/neovim-0.10.2",
            "app-misc/tmux-3.5",
            "dev-lang/go-1.23.4",
        ] {
            put(&format!("var/db/pkg/{pkg}/CONTENTS"), "");
        }
        let set = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        let wanted = set(&["app-editors/neovim"]);
        // tmux is still in the world file: the plan's usual comparison finds it.
        let current = set(&["app-editors/neovim", "app-misc/tmux"]);
        // gone isn't installed any more: nothing left to do for it.
        assert_eq!(removals_left(r, &n, &wanted, &current), ["dev-lang/go"]);

        // Your config lists go again: it stays.
        let wanted = set(&["app-editors/neovim", "dev-lang/go"]);
        assert!(removals_left(r, &n, &wanted, &current).is_empty());

        // No backup to read: none (emerge's cleanup asks instead).
        let other = Unfinished {
            at: "20261218-999999".into(),
            ..note()
        };
        assert!(removals_left(r, &other, &BTreeSet::new(), &current).is_empty());
    }
}
