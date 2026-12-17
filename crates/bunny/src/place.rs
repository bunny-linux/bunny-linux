//! Where in the config files a problem is: the file and the line.
//!
//! A config is `bunny.toml` plus, often, this computer's host file, and the
//! two are merged before bunny checks them. So a problem found in the merged
//! config ("\"\" in `services` isn't a valid service name") is looked up
//! again in each file's own text, with the spans TOML keeps, to say
//! `hosts/laptop.toml, line 20` instead of leaving you to guess.

use std::path::{Path, PathBuf};

use toml_edit::{ImDocument, Item, TableLike};

/// What a problem is about, as a path of TOML keys: `["services"]` with the
/// value `""`, or `["pkg", "www-client/firefox", "use"]` with `"-*"`, or
/// `["build", "cflags"]` for a whole setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub path: Vec<String>,
    /// An item in the list at `path`; `None` means the key itself.
    pub value: Option<String>,
}

impl Key {
    /// The key at `path` (a setting, a table).
    pub fn entry(path: &[&str]) -> Option<Self> {
        Some(Self {
            path: path.iter().map(|p| p.to_string()).collect(),
            value: None,
        })
    }

    /// The item `value` in the list at `path`.
    pub fn item(path: &[&str], value: &str) -> Option<Self> {
        Some(Self {
            path: path.iter().map(|p| p.to_string()).collect(),
            value: Some(value.to_string()),
        })
    }
}

/// One file of the config, as it was read.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub path: PathBuf,
    pub text: String,
}

/// The lines (counted from 1) where `key` is in `text`, in order. Empty when
/// it isn't there (a value bunny adds by itself, or a file that isn't valid
/// TOML).
pub fn lines(text: &str, key: &Key) -> Vec<usize> {
    let Ok(doc) = ImDocument::parse(text) else {
        return Vec::new();
    };
    let Some((last, parents)) = key.path.split_last() else {
        return Vec::new();
    };
    let mut table: &dyn TableLike = doc.as_table();
    for part in parents {
        match table.get(part).and_then(Item::as_table_like) {
            Some(inner) => table = inner,
            None => return Vec::new(),
        }
    }
    let Some((found, item)) = table.get_key_value(last) else {
        return Vec::new();
    };
    let spans: Vec<std::ops::Range<usize>> = match &key.value {
        None => found.span().or_else(|| item.span()).into_iter().collect(),
        Some(value) => item
            .as_array()
            .map(|list| {
                list.iter()
                    .filter(|v| v.as_str() == Some(value.as_str()))
                    .filter_map(|v| v.span())
                    .collect()
            })
            .unwrap_or_default(),
    };
    spans
        .into_iter()
        .map(|span| line_at(text, span.start))
        .collect()
}

/// The line (from 1) that byte `at` is on.
fn line_at(text: &str, at: usize) -> usize {
    text.get(..at)
        .map(|before| before.matches('\n').count() + 1)
        .unwrap_or(1)
}

/// Where `key` is across `sources`, for people: `bunny.toml, line 4` or
/// `hosts/laptop.toml, lines 3 and 7`, the files joined by "and". `None`
/// when it isn't in any of them.
pub fn describe(sources: &[Source], key: &Key) -> Option<String> {
    let found: Vec<String> = sources
        .iter()
        .filter_map(|source| {
            let mut lines = lines(&source.text, key);
            // Two copies on one line are one place.
            lines.dedup();
            if lines.is_empty() {
                return None;
            }
            let file = shown(&source.path);
            Some(match lines.as_slice() {
                [one] => format!("{file}, line {one}"),
                more => {
                    let numbers: Vec<String> = more.iter().map(|n| n.to_string()).collect();
                    let (last, rest) = numbers.split_last().expect("two or more");
                    format!("{file}, lines {} and {last}", rest.join(", "))
                }
            })
        })
        .collect();
    (!found.is_empty()).then(|| found.join(" and "))
}

/// A path as people typed it: without a leading `./`.
fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    text.strip_prefix("./").map(str::to_string).unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(path: &str, text: &str) -> Source {
        Source {
            path: path.into(),
            text: text.into(),
        }
    }

    #[test]
    fn finds_an_item_in_a_list() {
        let text = "packages = [\n  \"app-misc/tree\",\n]\nservices = [\"sshd\", \"\"]\n";
        assert_eq!(lines(text, &Key::item(&["services"], "").unwrap()), [4]);
        assert_eq!(
            lines(text, &Key::item(&["packages"], "app-misc/tree").unwrap()),
            [2]
        );
        assert!(lines(text, &Key::item(&["services"], "iwd").unwrap()).is_empty());
    }

    #[test]
    fn finds_every_copy_of_a_repeated_item() {
        let text = "services = [\n  \"sshd\",\n  \"iwd\",\n  \"sshd\",\n]\n";
        assert_eq!(
            lines(text, &Key::item(&["services"], "sshd").unwrap()),
            [2, 4]
        );
    }

    #[test]
    fn finds_keys_in_sections_and_quoted_package_names() {
        let text = "[system]\ninit = \"openrc\"\n\n[pkg.\"www-client/firefox\"]\nuse = [\n  \"pgo\",\n  \"-*\",\n]\n\n[build]\ncflags = \"\"\n";
        assert_eq!(
            lines(
                text,
                &Key::item(&["pkg", "www-client/firefox", "use"], "-*").unwrap()
            ),
            [7]
        );
        assert_eq!(
            lines(text, &Key::entry(&["build", "cflags"]).unwrap()),
            [11]
        );
        assert_eq!(
            lines(text, &Key::entry(&["pkg", "www-client/firefox"]).unwrap()),
            [4]
        );
    }

    #[test]
    fn finds_keys_in_inline_tables() {
        let text = "[flatpak]\nremotes = { \"bad name\" = \"https://x.org\" }\n";
        assert_eq!(
            lines(
                text,
                &Key::entry(&["flatpak", "remotes", "bad name"]).unwrap()
            ),
            [2]
        );
    }

    #[test]
    fn nothing_when_it_isnt_there_or_the_file_is_broken() {
        assert!(lines(
            "services = [\"\"]\n",
            &Key::entry(&["build", "cflags"]).unwrap()
        )
        .is_empty());
        assert!(lines("services = [\n", &Key::item(&["services"], "").unwrap()).is_empty());
        assert!(lines(
            "services = \"sshd\"\n",
            &Key::item(&["services"], "sshd").unwrap()
        )
        .is_empty());
    }

    #[test]
    fn says_which_file_of_several() {
        let sources = [
            source("./bunny.toml", "services = [\"sshd\"]\n"),
            source(
                "./hosts/laptop.toml",
                "packages = []\n\nservices = [\n  \"\",\n]\n",
            ),
        ];
        let key = Key::item(&["services"], "").unwrap();
        assert_eq!(
            describe(&sources, &key).as_deref(),
            Some("hosts/laptop.toml, line 4")
        );
        let both = Key::item(&["services"], "sshd").unwrap();
        let sources = [
            source("bunny.toml", "services = [\"sshd\"]\n"),
            source(
                "/etc/bunny/hosts/laptop.toml",
                "services = [\n\"sshd\",\n\"sshd\"]\n",
            ),
        ];
        assert_eq!(
            describe(&sources, &both).as_deref(),
            Some("bunny.toml, line 1 and /etc/bunny/hosts/laptop.toml, lines 2 and 3")
        );
        assert_eq!(describe(&sources, &Key::entry(&["boot"]).unwrap()), None);
    }
}
