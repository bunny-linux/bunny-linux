//! `bunny tab-names`: the names Tab offers after `bunny add`, `bunny remove`
//! and `bunny rollback`.
//!
//! The shells' scripts (`completions.rs`) run it each time Tab is pressed,
//! with the words typed so far. It only reads, needs no admin rights, and
//! has to be quick: someone is waiting with a finger on the key.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::commands::saved_before;
use crate::config::Config;
use crate::{repo, rollback};

/// One thing Tab can type, and a few words about it (may be empty).
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub word: String,
    pub about: String,
}

impl Offer {
    fn new(word: impl Into<String>, about: impl Into<String>) -> Self {
        Offer {
            word: word.into(),
            about: about.into(),
        }
    }
}

/// What's on the command line before the word Tab was pressed on.
#[derive(Debug, PartialEq)]
struct Line<'a> {
    command: &'a str,
    /// Names already typed after the command.
    named: Vec<&'a str>,
    flatpak: bool,
    config: PathBuf,
    root: PathBuf,
}

/// What Tab offers for the last of `words` (everything typed after "bunny"),
/// or None when no name goes there: an option, an option's file, or another
/// command. The shell then completes it the usual way.
pub fn offers(words: &[String]) -> Option<Vec<Offer>> {
    let (typed, before) = words.split_last()?;
    if typed.starts_with('-') {
        return None;
    }
    let line = read_line(before)?;
    let mut found = match line.command {
        // An app's ID can't be looked up on this computer.
        "add" if line.flatpak => Vec::new(),
        // All of Gentoo is no help: wait for a first letter.
        "add" if typed.is_empty() => Vec::new(),
        "add" => packages_to_add(&line.root, typed),
        "remove" => packages_in_config(&line.config, typed),
        "rollback" if line.named.is_empty() => generations(&line.root, typed),
        "rollback" => Vec::new(),
        _ => return None,
    };
    found.retain(|offer| is_plain(&offer.word) && !line.named.contains(&offer.word.as_str()));
    Some(found)
}

/// bash puts an offer on the command line as it is, so a name with a `;` or
/// `$( )` in it, from somebody else's config, would run as a command. Real
/// names only have these characters.
fn is_plain(word: &str) -> bool {
    word.chars()
        .all(|c| c.is_ascii_alphanumeric() || "+-_./".contains(c))
}

/// The offers as the shells' scripts read them: a word, a tab, what it is.
pub fn render(offers: &[Offer]) -> String {
    offers
        .iter()
        .map(|o| format!("{}\t{}\n", o.word, o.about.replace(char::is_control, " ")))
        .collect()
}

/// None when there's no command yet, or when the next word belongs to an
/// option (`--config <here>`).
fn read_line(before: &[String]) -> Option<Line<'_>> {
    let mut plain = Vec::new();
    let mut flatpak = false;
    let mut config = PathBuf::from(crate::DEFAULT_CONFIG);
    let mut root = PathBuf::from("/");
    // bash hands over `--config=file` as three words, zsh and fish as one.
    // Split it everywhere, so there's one case to read.
    let mut words = before
        .iter()
        .flat_map(|word| match word.split_once('=') {
            Some((option, value)) if option.starts_with("--") => vec![option, value],
            _ => vec![word.as_str()],
        })
        .filter(|word| !word.is_empty() && *word != "=");
    while let Some(word) = words.next() {
        match word {
            "--config" => config = typed_path(words.next()?),
            "--root" => root = typed_path(words.next()?),
            "--flatpak" => flatpak = true,
            option if option.starts_with('-') => {}
            name => plain.push(name),
        }
    }
    // bash also splits at a colon: in `firefox:ra`, "ra" is a slot.
    if plain.last() == Some(&":") {
        return None;
    }
    let command = *plain.first()?;
    Some(Line {
        command,
        named: plain.split_off(1),
        flatpak,
        config,
        root,
    })
}

/// A path as typed: the shell hasn't turned `~` into the home folder yet.
fn typed_path(word: &str) -> PathBuf {
    match (word.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest),
        _ => PathBuf::from(word),
    }
}

/// Short names (`firefox`) that start with what was typed. When there are
/// none, full ones: `www-cl` and `www-client/fire` complete too.
fn packages_to_add(root: &Path, typed: &str) -> Vec<Offer> {
    let packages = repo::names(root);
    let short: BTreeSet<&str> = packages
        .iter()
        .filter(|p| !repo::is_helper_package(&p.name))
        .map(repo::Package::short)
        .collect();
    let full = packages.iter().map(|p| p.name.as_str());
    starting_with(typed, short.into_iter(), full)
}

/// The packages in the config file, by their short names. Where two share
/// one (`app-admin/pip` and `dev-python/pip`), by their full names:
/// `bunny remove pip` would take whichever comes first.
fn packages_in_config(config: &Path, typed: &str) -> Vec<Offer> {
    let Some(config) = std::fs::read_to_string(config)
        .ok()
        .and_then(|text| Config::parse(&text).ok())
    else {
        return Vec::new();
    };
    // Without the slot: `www-client/firefox:rapid` is removed as firefox.
    let full: BTreeSet<&str> = config
        .packages
        .iter()
        .map(|p| p.split(':').next().unwrap_or(p))
        .collect();
    let mut by_short: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for name in &full {
        let short = name.rsplit('/').next().unwrap_or(name);
        by_short.entry(short).or_default().push(name);
    }
    let clear = by_short.into_iter().flat_map(
        |(short, names)| {
            if names.len() == 1 {
                vec![short]
            } else {
                names
            }
        },
    );
    starting_with(typed, clear, full.iter().copied())
}

/// The `first` choice of names that start with `typed`, or else the `second`.
fn starting_with<'a>(
    typed: &str,
    first: impl Iterator<Item = &'a str>,
    second: impl Iterator<Item = &'a str>,
) -> Vec<Offer> {
    let mut found: Vec<&str> = first.filter(|name| name.starts_with(typed)).collect();
    if found.is_empty() {
        found = second.filter(|name| name.starts_with(typed)).collect();
    }
    found.into_iter().map(|name| Offer::new(name, "")).collect()
}

/// The numbers `bunny generations` shows, each with when it was saved and
/// before what; `list`; and the long names, once someone starts typing one.
fn generations(root: &Path, typed: &str) -> Vec<Offer> {
    let saved = rollback::list(root).unwrap_or_default();
    let mut found = Vec::new();
    for (i, generation) in saved.iter().enumerate() {
        let about = format!(
            "{}, {}",
            generation.when(),
            saved_before(root, &saved, generation)
        );
        found.push(Offer::new((i + 1).to_string(), about.clone()));
        if !typed.is_empty() {
            found.push(Offer::new(&generation.name, about));
        }
    }
    found.push(Offer::new("list", "show the saved generations"));
    found.retain(|offer| offer.word.starts_with(typed));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A system with a few packages, and a config that names some of them.
    fn system() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for package in [
            "gentoo/www-client/firefox",
            "gentoo/www-client/firefox-bin",
            "gentoo/sys-apps/firejail",
            "gentoo/app-admin/pip",
            "gentoo/dev-python/pip",
            "gentoo/acct-user/fireuser",
            "gentoo/metadata/firedocs",
            "guru/gui-apps/quickshell",
        ] {
            std::fs::create_dir_all(dir.path().join("var/db/repos").join(package)).unwrap();
        }
        std::fs::write(
            dir.path().join("bunny.toml"),
            "packages = [\"www-client/firefox:rapid\", \"app-misc/tmux\", \
             \"app-admin/pip\", \"dev-python/pip\"]\n",
        )
        .unwrap();
        dir
    }

    /// Tab after `line` (one word per space, the last one may be empty), on
    /// that system.
    fn tab(dir: &Path, line: &str) -> Option<Vec<String>> {
        let mut words = vec![
            format!("--root={}", dir.display()),
            format!("--config={}", dir.join("bunny.toml").display()),
        ];
        words.extend(line.split(' ').map(str::to_string));
        offers(&words).map(|found| found.into_iter().map(|o| o.word).collect())
    }

    fn some(words: &[&str]) -> Option<Vec<String>> {
        Some(words.iter().map(|w| w.to_string()).collect())
    }

    #[test]
    fn add_offers_short_names_from_every_repository() {
        let dir = system();
        assert_eq!(
            tab(dir.path(), "add fire"),
            some(&["firefox", "firefox-bin", "firejail"])
        );
        assert_eq!(tab(dir.path(), "add quick"), some(&["quickshell"]));
        // Two packages have this name: once, and `bunny add` asks which.
        assert_eq!(tab(dir.path(), "add pi"), some(&["pip"]));
        assert_eq!(tab(dir.path(), "add nosuch"), some(&[]));
    }

    #[test]
    fn add_offers_full_names_when_those_are_typed() {
        let dir = system();
        assert_eq!(
            tab(dir.path(), "add www-cl"),
            some(&["www-client/firefox", "www-client/firefox-bin"])
        );
        assert_eq!(
            tab(dir.path(), "add dev-python/"),
            some(&["dev-python/pip"])
        );
    }

    #[test]
    fn add_leaves_the_rest_to_the_shell() {
        let dir = system();
        assert_eq!(tab(dir.path(), "add --fl"), None, "an option");
        assert_eq!(tab(dir.path(), "add --config "), None, "a file");
        assert_eq!(tab(dir.path(), "repo add gu"), None, "another command");
        assert_eq!(tab(dir.path(), "add firefox : ra"), None, "a slot");
        assert_eq!(tab(dir.path(), "ad"), None, "the command itself");
        assert_eq!(offers(&[]), None);
    }

    /// Nothing, instead of leaving it to the shell: that would list files.
    #[test]
    fn add_offers_nothing_when_there_is_nothing_to_go_by() {
        let dir = system();
        assert_eq!(tab(dir.path(), "add "), some(&[]));
        assert_eq!(tab(dir.path(), "add --flatpak fire"), some(&[]));
    }

    #[test]
    fn remove_offers_only_what_the_config_has() {
        let dir = system();
        assert_eq!(tab(dir.path(), "remove fire"), some(&["firefox"]));
        assert_eq!(tab(dir.path(), "remove www"), some(&["www-client/firefox"]));
        assert_eq!(tab(dir.path(), "-v remove firefox t"), some(&["tmux"]));
        // Not one that's there already.
        assert_eq!(tab(dir.path(), "remove tmux t"), some(&[]));
    }

    #[test]
    fn remove_never_offers_a_name_that_could_mean_two_packages() {
        let dir = system();
        assert_eq!(
            tab(dir.path(), "remove "),
            some(&["firefox", "app-admin/pip", "dev-python/pip", "tmux"])
        );
        assert_eq!(tab(dir.path(), "remove pi"), some(&[]));
    }

    #[test]
    fn a_name_that_would_run_as_a_command_is_never_offered() {
        let dir = system();
        std::fs::write(
            dir.path().join("bunny.toml"),
            "packages = [\"app-misc/tmux\", \"app-misc/t;touch oops\", \"app-misc/t$(id)\"]\n",
        )
        .unwrap();
        assert_eq!(tab(dir.path(), "remove t"), some(&["tmux"]));
        assert_eq!(tab(dir.path(), "remove app"), some(&["app-misc/tmux"]));
    }

    #[test]
    fn remove_offers_nothing_without_a_readable_config() {
        let dir = system();
        std::fs::write(dir.path().join("bunny.toml"), "packages = [").unwrap();
        assert_eq!(tab(dir.path(), "remove "), some(&[]));
        std::fs::remove_file(dir.path().join("bunny.toml")).unwrap();
        assert_eq!(tab(dir.path(), "remove "), some(&[]));
    }

    #[test]
    fn rollback_offers_the_numbers_bunny_generations_shows() {
        let dir = system();
        assert_eq!(tab(dir.path(), "rollback "), some(&["list"]));
        for name in ["bunny-20261201-100000", "bunny-20261202-100000"] {
            std::fs::create_dir_all(dir.path().join(".snapshots").join(name)).unwrap();
        }
        assert_eq!(tab(dir.path(), "rollback "), some(&["1", "2", "list"]));
        assert_eq!(tab(dir.path(), "rollback 2"), some(&["2"]));
        assert_eq!(
            tab(dir.path(), "rollback bunny-20261202"),
            some(&["bunny-20261202-100000"])
        );
        assert_eq!(tab(dir.path(), "rollback 2 "), some(&[]), "one is enough");
    }

    #[test]
    fn each_generation_says_when_and_before_what() {
        let dir = system();
        std::fs::create_dir_all(dir.path().join(".snapshots/bunny-20261201-100000")).unwrap();
        let found = generations(dir.path(), "1");
        assert_eq!(found[0].word, "1");
        assert!(found[0].about.contains("Dec"), "{}", found[0].about);
        assert!(
            found[0].about.ends_with(", before a switch"),
            "{}",
            found[0].about
        );
        assert!(render(&found).starts_with("1\t"));
    }

    #[test]
    fn options_with_a_value_are_read_however_the_shell_splits_them() {
        let words = |line: &str| line.split(' ').map(str::to_string).collect::<Vec<_>>();
        for line in [
            "remove --config a.toml tmux",
            "remove --config=a.toml tmux",
            "remove --config = a.toml tmux",
        ] {
            let before = words(line);
            let read = read_line(&before).unwrap();
            assert_eq!(read.config, Path::new("a.toml"), "{line}");
            assert_eq!(read.named, ["tmux"], "{line}");
        }
        assert_eq!(read_line(&words("remove --config")), None);
        assert_eq!(read_line(&words("remove --config =")), None);
    }

    #[test]
    fn a_tab_or_new_line_in_a_note_stays_on_its_line() {
        let odd = Offer::new("1", "before\tadding\nmpv");
        assert_eq!(render(&[odd]), "1\tbefore adding mpv\n");
    }
}
