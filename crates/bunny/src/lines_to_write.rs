//! "Write these lines in your config": when bunny says a setting has to
//! change, it shows the lines themselves and the file they go in, ready to
//! copy, so nobody has to work out how they're written.

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::config::Config;

/// How many packages' lines are shown above a question. A no shows them all.
const SHOWN: usize = 5;

/// The `[pkg]` sections that have to be written.
#[derive(Debug, Default, PartialEq)]
pub struct Lines {
    /// Sections the config doesn't have yet: they can go at its end.
    pub new: Vec<String>,
    /// Sections it already has, as they should be. A second section for the
    /// same package is a mistake in TOML, so these can't just be added.
    pub changed: Vec<String>,
}

impl Lines {
    /// What to write to get from the config `before` to the config `after`.
    pub fn between(before: &str, after: &str) -> Result<Self> {
        let had = crate::edit::pkg_sections(before)?;
        let mut lines = Self::default();
        for (atom, section) in crate::edit::pkg_sections(after)? {
            match had.get(&atom) {
                None => lines.new.push(section),
                Some(old) if *old != section => lines.changed.push(section),
                Some(_) => {}
            }
        }
        Ok(lines)
    }

    /// The lines above the question whether bunny should write them: the
    /// first few packages when there are many.
    pub fn preview(&self, file: &Path) -> String {
        let all: Vec<&String> = self.new.iter().chain(&self.changed).collect();
        if all.is_empty() {
            return String::new();
        }
        let mut out = format!("As lines in {}:\n\n", file.display());
        out.push_str(&block(all.iter().take(SHOWN).copied()));
        if all.len() > SHOWN {
            out.push_str(&format!(
                "\n    … and {} more. Answering n shows every line.\n",
                all.len() - SHOWN
            ));
        }
        out
    }

    /// Every line, and where it goes, for writing them yourself.
    pub fn by_hand(&self, file: &Path) -> String {
        let mut out = String::new();
        if !self.new.is_empty() {
            out.push_str(&format!(
                "Add these lines at the end of {}:\n\n{}",
                file.display(),
                block(&self.new)
            ));
        }
        if !self.changed.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!(
                "{} already has a section for {}. Change {} to this:\n\n{}",
                file.display(),
                if self.changed.len() == 1 {
                    "this package"
                } else {
                    "these packages"
                },
                if self.changed.len() == 1 {
                    "it"
                } else {
                    "them"
                },
                block(&self.changed)
            ));
        }
        out.push_str(&format!("\nThen run {} again.\n", crate::words::again()));
        out
    }
}

/// The lists at the top of the config (`packages`, `services`,
/// `repositories`): which file they're in, and which it has already. A
/// second list with the same name is a mistake in TOML.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lists {
    file: PathBuf,
    has: Vec<String>,
}

impl Lists {
    pub fn of(config: &Config) -> Self {
        // The main file comes first, before the one for this computer.
        let Some(main) = config.sources.first() else {
            return Self::default();
        };
        Self {
            file: main.path.clone(),
            has: crate::edit::top_level_lists(&main.text),
        }
    }

    /// Where the lines for `names` go in the list `key`, as the end of a
    /// sentence ("To keep them, …"), and the lines themselves, to be shown
    /// with [`indented`]. They work pasted as they are, however the list is
    /// written: right after its `[`, or as a new list at the top.
    pub fn add_to(&self, key: &str, names: &[String]) -> (String, String) {
        let items: String = names
            .iter()
            .take(SHOWN)
            .map(|name| format!("\"{name}\",\n"))
            .collect();
        let these = if names.len() == 1 {
            "this line"
        } else {
            "these lines"
        };
        let file = match self.file.as_os_str().is_empty() {
            true => "bunny.toml".into(), // not read from a file
            false => self.file.display().to_string(),
        };
        if self.has.iter().any(|k| k == key) {
            (
                format!("add {these} to {file}, right after the `[` of `{key}`:"),
                items,
            )
        } else {
            (
                format!("add these lines at the top of {file}:"),
                format!("{key} = [\n{}]\n", indented(&items, 4)),
            )
        }
    }
}

/// How many of `count` names [`Lists::add_to`] left out, as a line that says
/// where they are. Empty when it shows them all.
pub fn left_out(count: usize) -> String {
    match count.saturating_sub(SHOWN) {
        0 => String::new(),
        more => format!("… and {more} more: `bunny diff` lists them all."),
    }
}

/// `lines`, each `indent` columns in.
pub fn indented(lines: &str, indent: usize) -> String {
    lines
        .lines()
        .map(|l| format!("{:indent$}{l}\n", ""))
        .collect()
}

/// Sections as a block to copy: four spaces in (`progress::say` never wraps
/// those), with an empty line between them.
fn block<'a>(sections: impl IntoIterator<Item = &'a String>) -> String {
    let sections: Vec<&str> = sections.into_iter().map(String::as_str).collect();
    sections
        .join("\n")
        .lines()
        .map(|l| {
            if l.is_empty() {
                "\n".to_string()
            } else {
                format!("    {l}\n")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helper::Resolution;

    const CONFIG: &str = "packages = [\"www-client/firefox:rapid\"]\n\n\
         [pkg.\"media-libs/libvpx\"]\nuse = [\"postproc\"] # mine\n";

    fn needs(packages: usize) -> Resolution {
        let mut r = Resolution::default();
        for i in 0..packages {
            r.keywords
                .insert(format!("dev-libs/lib{i}"), "~amd64".into());
        }
        r
    }

    fn lines(r: &Resolution) -> Lines {
        let after = crate::edit::apply_resolution(CONFIG, r).unwrap();
        Lines::between(CONFIG, &after).unwrap()
    }

    #[test]
    fn shows_the_lines_as_theyre_written() {
        let mut r = Resolution::default();
        r.keywords
            .insert("www-client/firefox".into(), "~amd64".into());
        let text = lines(&r).by_hand(Path::new("/etc/bunny/bunny.toml"));
        assert_eq!(
            text,
            "Add these lines at the end of /etc/bunny/bunny.toml:\n\n    \
             [pkg.\"www-client/firefox\"]\n    keywords = [\"~amd64\"]\n\n\
             Then run `bunny switch` again.\n"
        );
    }

    #[test]
    fn new_lines_pasted_at_the_end_give_the_config_bunny_would_write() {
        let mut r = needs(3);
        r.use_flags
            .entry("dev-libs/lib0".into())
            .or_default()
            .insert("wayland".into(), true);
        r.licenses
            .insert("media-sound/spotify".into(), vec!["Spotify".into()]);
        r.compile.push("dev-libs/lib1".into());
        let pasted = format!("{CONFIG}\n{}", block(&lines(&r).new));
        let written = crate::edit::apply_resolution(CONFIG, &r).unwrap();
        assert_eq!(
            crate::config::Config::parse(&pasted).unwrap().pkg,
            crate::config::Config::parse(&written).unwrap().pkg
        );
    }

    #[test]
    fn a_section_you_have_is_shown_whole_and_not_as_new() {
        let mut r = Resolution::default();
        r.use_flags
            .entry("media-libs/libvpx".into())
            .or_default()
            .insert("svc".into(), true);
        let lines = lines(&r);
        assert!(lines.new.is_empty(), "{lines:?}");
        let text = lines.by_hand(Path::new("bunny.toml"));
        assert!(
            text.contains("already has a section for this package"),
            "{text}"
        );
        assert!(text.contains("use = [\"postproc\", \"svc\"]"), "{text}");
        assert!(!text.contains("at the end of"), "{text}");
    }

    #[test]
    fn a_long_list_is_short_above_the_question_and_whole_after_a_no() {
        let lines = lines(&needs(9));
        let file = Path::new("bunny.toml");
        let short = lines.preview(file);
        assert_eq!(short.matches("[pkg.").count(), 5, "{short}");
        assert!(short.contains("… and 4 more"), "{short}");
        assert_eq!(lines.by_hand(file).matches("[pkg.").count(), 9);
        // Nothing left out: no "more" line.
        assert!(!super::tests::lines(&needs(5))
            .preview(file)
            .contains("more"));
    }

    /// Services to add, and the config they go in.
    fn service_lines(config: &str, names: &[&str]) -> (String, String) {
        let mut parsed = Config::parse(config).unwrap();
        parsed.sources.push(crate::place::Source {
            path: "bunny.toml".into(),
            text: config.to_string(),
        });
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        Lists::of(&parsed).add_to("services", &names)
    }

    #[test]
    fn list_lines_pasted_where_it_says_work_however_the_list_is_written() {
        for config in [
            "services = [\"sshd\"]\n[boot]\n",
            "services = []\n",
            "services = [ # mine\n  \"sshd\" # no comma\n]\n",
            "services = [\n    \"sshd\",\n]\n",
        ] {
            let (place, lines) = service_lines(config, &["cups", "tlp"]);
            assert_eq!(
                place,
                "add these lines to bunny.toml, right after the `[` of `services`:"
            );
            let pasted = config.replacen('[', &format!("[\n{lines}"), 1);
            let services = Config::parse(&pasted).unwrap().services;
            assert_eq!(services[..2], ["cups", "tlp"], "{pasted}");
        }
    }

    #[test]
    fn a_config_without_the_list_gets_a_whole_one_at_its_top() {
        let config = "packages = [\"app-misc/tmux\"]\n\n[boot]\n";
        let (place, lines) = service_lines(config, &["tlp"]);
        assert_eq!(place, "add these lines at the top of bunny.toml:");
        assert_eq!(lines, "services = [\n    \"tlp\",\n]\n");
        let pasted = Config::parse(&format!("{lines}{config}")).unwrap();
        assert_eq!(pasted.services, ["tlp"]);
        assert_eq!(pasted.packages, ["app-misc/tmux"]);
    }

    #[test]
    fn a_long_list_says_how_many_are_left_out_and_where_they_are() {
        let names = ["a", "b", "c", "d", "e", "f", "g"];
        let (_, lines) = service_lines("services = []\n", &names);
        assert_eq!(lines.lines().count(), 5);
        assert_eq!(left_out(7), "… and 2 more: `bunny diff` lists them all.");
        assert_eq!(left_out(5), "");
    }
}
