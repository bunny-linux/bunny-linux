//! `[backup] leave_out`: folders and files `bunny backup` doesn't copy.
//!
//! Each is written as `~/Downloads`, which means the one in everybody's home
//! folder (a backup runs as root and copies all of `/home`, so there's no one
//! person `~` could be), or as a full path like `/home/you/Downloads`.
//!
//! bunny looks up what's there itself and gives du and rsync full paths. The
//! two read patterns differently, and du's would also leave out a `Downloads`
//! deeper inside somebody's folders.

use std::path::Path;

use crate::config::Problem;
use crate::earlier::HOME;
use crate::place::Key;

/// What the config leaves out, looked up on this computer.
#[derive(Debug, Default, PartialEq)]
pub struct LeftOut {
    /// Their paths inside /home: `you/Downloads`.
    pub paths: Vec<String>,
    /// The ones that are there, as the config writes them.
    pub there: Vec<String>,
    /// The ones that aren't: a typing mistake, or only on another computer.
    pub not_there: Vec<String>,
}

impl LeftOut {
    /// What to say about it, each on a new line; empty when there's no list.
    pub fn lines(&self) -> String {
        let mut out = String::new();
        if !self.there.is_empty() {
            let names = self.there.join(", ");
            out.push_str(&format!("\n  Left out, as your config says: {names}"));
        }
        super::copy::warn(
            &mut out,
            "In your config's leave_out, but not on this computer (check the spelling)",
            &self.not_there,
        );
        out
    }
}

/// Looks up each of `written`, which has no [`problems`].
pub fn look_up(written: &[String], root: &Path) -> LeftOut {
    let home = root.join(HOME);
    let mut left_out = LeftOut::default();
    for one in written {
        let inside = one.trim_end_matches('/');
        let could_be: Vec<String> = match inside.strip_prefix("~/") {
            Some(rest) => home_folders(&home)
                .iter()
                .map(|person| format!("{person}/{rest}"))
                .collect(),
            None => vec![inside.trim_start_matches("/home/").to_string()],
        };
        let found: Vec<String> = could_be
            .into_iter()
            .filter(|path| home.join(path).symlink_metadata().is_ok())
            .collect();
        if found.is_empty() {
            left_out.not_there.push(one.clone());
        } else {
            left_out.there.push(one.clone());
            left_out.paths.extend(found);
        }
    }
    left_out
}

/// The names of the folders in /home.
fn home_folders(home: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(home) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| !is_pattern(name))
        .collect();
    names.sort();
    names
}

/// Whether du or rsync would read this as a pattern, not as a name.
fn is_pattern(text: &str) -> bool {
    text.contains(['*', '?', '[', '\\'])
}

/// The mistakes in the list. Whatever is left out is missing when it's needed,
/// so a line that could mean something else is never guessed at.
pub fn problems(written: &[String]) -> Vec<Problem> {
    written
        .iter()
        .filter_map(|one| {
            let (why, fix) = problem(one)?;
            Some(Problem {
                what: format!("`leave_out` in [backup] has \"{one}\", and {why}."),
                fix: fix.into(),
                at: Key::entry(&["backup", "leave_out"]),
            })
        })
        .collect()
}

fn problem(one: &str) -> Option<(&'static str, &'static str)> {
    if is_pattern(one) {
        return Some((
            "patterns (*, ?, [ or \\) don't work there",
            "Write the name of one folder or file, like \"~/Downloads\".",
        ));
    }
    let Some(inside) = one
        .strip_prefix("~/")
        .or_else(|| one.strip_prefix("/home/"))
    else {
        return Some((
            "that isn't a path in a home folder",
            "Write it like \"~/Downloads\" (the one in everybody's home folder) or \
             \"/home/<user>/Downloads\" (only that one).",
        ));
    };
    let names = inside.strip_suffix('/').unwrap_or(inside);
    if names.split('/').any(|name| matches!(name, "" | "." | "..")) {
        return Some((
            "that doesn't name one folder or file",
            "Write the whole path, without `..`, like \"~/Downloads\".",
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(written: &[&str]) -> Vec<String> {
        written.iter().map(|one| one.to_string()).collect()
    }

    #[test]
    fn a_tilde_is_everybodys_home_folder_and_a_full_path_only_that_one() {
        let root = tempfile::tempdir().unwrap();
        for dir in [
            "ada/Downloads",
            "ada/work/Downloads",
            "you/Downloads",
            "you/My Games",
            "zoe",
        ] {
            std::fs::create_dir_all(root.path().join(HOME).join(dir)).unwrap();
        }
        let left_out = look_up(
            &list(&["~/Downloads/", "/home/you/My Games", "~/Downlods"]),
            root.path(),
        );
        assert_eq!(
            left_out.paths,
            ["ada/Downloads", "you/Downloads", "you/My Games"]
        );
        assert_eq!(left_out.there, ["~/Downloads/", "/home/you/My Games"]);
        assert_eq!(left_out.not_there, ["~/Downlods"]);
    }

    #[test]
    fn a_line_that_could_leave_out_something_else_is_a_mistake() {
        for wrong in [
            "",
            "~",
            "~/",
            "/home",
            "/home/",
            "/",
            "Downloads",
            "/etc",
            "~you/Downloads",
            "~/../you",
            "~/./x",
            "~//x",
            "/home//",
            "~/*.iso",
            "/home/*",
            "~/[old]",
        ] {
            assert_eq!(problems(&list(&[wrong])).len(), 1, "{wrong:?}");
        }
        for right in ["~/Downloads", "~/.cache/", "/home/you", "/home/you/a b/c"] {
            assert_eq!(problems(&list(&[right])).len(), 0, "{right:?}");
        }
    }
}
