//! The same name in your other folders.
//!
//! `bunny rewind note.txt` means the `note.txt` in the folder the terminal
//! is in. When that one has no earlier versions, the person may have meant
//! one in another folder. This looks for the name in the newest earlier
//! version of their own home folder and lists a few as commands to paste.
//! It never picks one: that's for the person to say.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{find, list, HOME};

/// The most it lists.
const MOST: usize = 5;
/// How long it looks before it stops: long enough for most home folders,
/// short enough that nobody wonders whether bunny hangs.
pub const LOOK_FOR: Duration = Duration::from_secs(1);

/// What [`look`] found.
#[derive(Debug, PartialEq)]
pub struct SameName {
    /// Where the name is, as paths inside /home (`you/Documents/note.txt`).
    paths: Vec<PathBuf>,
    /// It stopped before it had seen every folder, so there may be more.
    stopped: bool,
}

/// Looks for `name` in the newest earlier version of `home` (a path inside
/// /home, like `you`). The folders nearest the top come first, and hidden
/// ones (`.cache`, `.local`) last: they hold the most files and are rarely
/// what someone means.
pub fn look(root: &Path, home: &Path, name: &OsStr, look_for: Duration) -> SameName {
    let mut found = SameName {
        paths: Vec::new(),
        stopped: false,
    };
    let Some(newest) = list(root).pop() else {
        return found;
    };
    let version = newest.path(root);
    let started = Instant::now();
    let mut folders = VecDeque::from([home.to_path_buf()]);
    let mut hidden_folders = VecDeque::new();
    while let Some(folder) = folders.pop_front().or_else(|| hidden_folders.pop_front()) {
        if started.elapsed() >= look_for {
            found.stopped = true;
            return found;
        }
        // A folder this person can't read is skipped, like a missing one.
        let Ok(entries) = std::fs::read_dir(version.join(&folder)) else {
            continue;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = folder.join(entry.file_name());
            if entry.file_name() == name {
                if found.paths.len() == MOST {
                    found.stopped = true;
                    return found;
                }
                found.paths.push(path.clone());
            }
            // Links to folders aren't followed: they could lead anywhere.
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                if is_hidden(&path) {
                    hidden_folders.push_back(path);
                } else {
                    folders.push_back(path);
                }
            }
        }
    }
    found
}

/// Whether `path` is a hidden folder or inside one.
fn is_hidden(path: &Path) -> bool {
    path.iter()
        .any(|part| part.as_encoded_bytes().starts_with(b"."))
}

/// What to print under "No earlier versions of … were kept". Nothing when
/// every folder was looked through and none has the name.
pub fn render(found: &SameName) -> String {
    let mut out = String::new();
    if found.paths.is_empty() {
        if found.stopped {
            out.push_str(
                "\nbunny also looked for that name in your other folders, but there are too \
                 many\nto look through quickly. If it was in another folder, name the folder \
                 too:\n  bunny rewind <folder>/<file>\n",
            );
        }
        return out;
    }
    out.push_str(
        "\nThe same name is elsewhere in your home folder. To see its earlier versions:\n",
    );
    for path in &found.paths {
        let shown = Path::new("/").join(HOME).join(path);
        let _ = writeln!(out, "  bunny rewind {}", find::quoted(&shown));
    }
    if found.stopped {
        out.push_str("There may be more: bunny only looks for a moment and lists a few.\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::earlier::FOLDER;

    const LONG: Duration = Duration::from_secs(60);
    const NEWEST: &str = "20261228-120000";

    /// A fake /home whose newest earlier version holds these files, and an
    /// older one that holds `you/old/note.txt`.
    fn versions_with(files: &[&str]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let versions = root.path().join(FOLDER);
        let mut all = vec![versions.join("20261228-100000/you/old/note.txt")];
        all.extend(files.iter().map(|f| versions.join(NEWEST).join(f)));
        for file in all {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "text").unwrap();
        }
        root
    }

    fn look_for_note(root: &tempfile::TempDir, look_for: Duration) -> SameName {
        look(
            root.path(),
            Path::new("you"),
            OsStr::new("note.txt"),
            look_for,
        )
    }

    #[test]
    fn finds_the_name_in_your_own_folders_only_nearest_first_hidden_last() {
        let root = versions_with(&[
            "you/.cache/note.txt",
            "you/Work/2026/note.txt",
            "you/Work/2026/other.txt",
            "you/Documents/note.txt",
            "you/Documents/note.txt.bak",
            "someone-else/note.txt",
        ]);
        let found = look_for_note(&root, LONG);
        let paths: Vec<&str> = found.paths.iter().map(|p| p.to_str().unwrap()).collect();
        assert_eq!(
            paths,
            [
                "you/Documents/note.txt",
                "you/Work/2026/note.txt",
                "you/.cache/note.txt"
            ]
        );
        assert!(!found.stopped);
    }

    #[test]
    fn a_link_to_a_folder_isnt_followed() {
        let root = versions_with(&["you/a.txt", "elsewhere/note.txt"]);
        let version = root.path().join(FOLDER).join(NEWEST);
        std::os::unix::fs::symlink(version.join("elsewhere"), version.join("you/link")).unwrap();
        assert!(look_for_note(&root, LONG).paths.is_empty());
    }

    #[test]
    fn lists_a_few_and_says_there_may_be_more() {
        let files: Vec<String> = (0..MOST + 1).map(|n| format!("you/{n}/note.txt")).collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let found = look_for_note(&versions_with(&files), LONG);
        assert_eq!(found.paths.len(), MOST);
        assert!(render(&found).contains("There may be more"));

        // Exactly that many: it saw them all, so it doesn't say so.
        let found = look_for_note(&versions_with(&files[..MOST]), LONG);
        assert_eq!(found.paths.len(), MOST);
        assert!(!render(&found).contains("There may be more"));
    }

    #[test]
    fn stops_when_the_time_is_up_and_says_what_to_do() {
        let root = versions_with(&["you/Documents/note.txt"]);
        let found = look_for_note(&root, Duration::ZERO);
        assert!(found.paths.is_empty());
        let text = render(&found);
        assert!(text.contains("bunny rewind <folder>/<file>"), "{text}");
    }

    #[test]
    fn each_is_a_command_to_paste() {
        let root = versions_with(&["you/Documents/note.txt", "you/My files/note.txt"]);
        assert_eq!(
            render(&look_for_note(&root, LONG)),
            "\nThe same name is elsewhere in your home folder. To see its earlier versions:\n  \
             bunny rewind /home/you/Documents/note.txt\n  \
             bunny rewind '/home/you/My files/note.txt'\n"
        );
    }

    #[test]
    fn says_nothing_when_no_folder_has_it() {
        let found = look_for_note(&versions_with(&["you/Documents/other.txt"]), LONG);
        assert_eq!(render(&found), "");
        // No earlier versions at all.
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(render(&look_for_note(&empty, LONG)), "");
    }
}
