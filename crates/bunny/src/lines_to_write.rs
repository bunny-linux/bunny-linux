//! "Write these lines in your config": when bunny says a setting has to
//! change, it shows the lines themselves and the file they go in, ready to
//! copy, so nobody has to work out how they're written.

use std::path::Path;

use anyhow::Result;

use crate::config::Config;
use crate::place::Source;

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

/// The config's files, for saying which one a line goes in and where. A
/// second list or section with the same name is a mistake in TOML, so that
/// depends on what's there already.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lists {
    /// The main file, then the one for this computer if there is one. Empty
    /// when the config wasn't read from a file.
    files: Vec<Source>,
}

impl Lists {
    pub fn of(config: &Config) -> Self {
        Self {
            files: config.sources.clone(),
        }
    }

    /// Where the lines for `names` go in `key`, a list at the top of the
    /// config (`packages`, `services`, `repositories`), as the end of a
    /// sentence ("To keep them, …"), and the lines themselves, to be shown
    /// with [`shown`]. They work pasted as they are, however the list is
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
        let main = self.files.first();
        let file = name(main);
        if main.is_some_and(|f| {
            crate::edit::top_level_lists(&f.text)
                .iter()
                .any(|k| k == key)
        }) {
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

    /// Like [`Lists::add_to`], for one `item` in the list `key` of a
    /// `[section]`. This computer's file goes before the main one when both
    /// have the list, because its list is the one that counts.
    pub fn add_to_section(&self, section: &str, key: &str, item: &str) -> (String, String) {
        let has_list = |f: &&Source| crate::edit::has_list(&f.text, section, key);
        if let Some(file) = self.files.iter().rev().find(has_list) {
            let file = name(Some(file));
            return (
                format!(
                    "add this line to {file}, right after the `[` of `{key}` under [{section}]:"
                ),
                format!("\"{item}\",\n"),
            );
        }
        let main = self.files.first();
        let file = name(main);
        let list = format!("{key} = [\"{item}\"]\n");
        if main.is_some_and(|f| crate::edit::has_section(&f.text, section)) {
            (
                format!("add this line to {file}, right under the line `[{section}]`:"),
                list,
            )
        } else {
            (
                format!("add these lines at the end of {file}:"),
                format!("[{section}]\n{list}"),
            )
        }
    }
}

/// A config file's name in a message.
fn name(file: Option<&Source>) -> String {
    match file {
        Some(file) => file.path.display().to_string(),
        None => "bunny.toml".into(),
    }
}

/// What [`Lists`] says to write, as a paragraph of a plan or an error: `why`
/// ("To keep it") starts the sentence, and the lines are ready to copy.
pub fn shown(why: &str, (place, lines): &(String, String)) -> String {
    format!("  {why}, {place}\n\n{}", indented(lines, 4))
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

    /// Files as [`Lists`] keeps them: the main one, then this computer's.
    fn files(texts: &[&str]) -> Lists {
        let paths = ["bunny.toml", "hosts/laptop.toml"];
        let files = paths.iter().zip(texts).map(|(path, text)| Source {
            path: path.into(),
            text: text.to_string(),
        });
        Lists {
            files: files.collect(),
        }
    }

    #[test]
    fn a_line_in_a_section_works_pasted_where_it_says() {
        let admins = |text: &str| Config::parse(text).unwrap().security.unwrap().admins;
        // No section yet, and a top-level list that isn't the one.
        let config = "services = [\"sshd\"]\n[boot]\n";
        let (place, lines) = files(&[config]).add_to_section("security", "admins", "you");
        assert_eq!(place, "add these lines at the end of bunny.toml:");
        assert_eq!(admins(&format!("{config}{lines}")), ["you"]);
        // The section, without the list.
        let config = "[security]\nprivilege = \"doas\"\n[boot]\n";
        let (place, lines) = files(&[config]).add_to_section("security", "admins", "you");
        assert_eq!(
            place,
            "add this line to bunny.toml, right under the line `[security]`:"
        );
        let pasted = config.replace("[security]\n", &format!("[security]\n{lines}"));
        assert_eq!(admins(&pasted), ["you"]);
        // The list, empty or not.
        for config in [
            "[security]\nadmins = []\n",
            "[security]\nadmins = [ # us\n  \"alex\" ]\n",
        ] {
            let (place, lines) = files(&[config]).add_to_section("security", "admins", "you");
            assert_eq!(
                place,
                "add this line to bunny.toml, right after the `[` of `admins` under [security]:"
            );
            let pasted = config.replace("admins = [", &format!("admins = [\n{lines}"));
            assert_eq!(admins(&pasted)[0], "you", "{pasted}");
        }
    }

    #[test]
    fn the_list_that_counts_is_this_computers() {
        let main = "[build]\nfeatures = [\"news\"]\n";
        let place = |host: &str| {
            let lists = files(&[main, host]);
            lists.add_to_section("build", "features", "getbinpkg").0
        };
        assert!(place(main).contains("to hosts/laptop.toml, right after"));
        assert!(place("[build]\nmakeopts = \"-j8\"\n").contains("to bunny.toml, right after"));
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
