//! Changing `bunny.toml` for the user (`bunny add`, `bunny remove`), keeping
//! their comments, order and layout.

use anyhow::{bail, Context, Result};
use toml_edit::{Array, DocumentMut, Item, Value};

#[derive(Debug)]
pub struct Edited {
    pub text: String,
    /// Names that changed.
    pub changed: Vec<String>,
    /// Names that were already there (add) or weren't there (remove).
    pub unchanged: Vec<String>,
}

fn parse(text: &str) -> Result<DocumentMut> {
    text.parse::<DocumentMut>().context(
        "bunny.toml has a mistake in it, so bunny couldn't edit it. Run `bunny check` to see it.",
    )
}

/// Whether the array is written one item per line.
fn is_multiline(array: &Array) -> bool {
    array.is_empty()
        || array.iter().any(|v| {
            v.decor()
                .prefix()
                .and_then(|p| p.as_str())
                .is_some_and(|p| p.contains('\n'))
        })
}

fn packages_array(doc: &mut DocumentMut) -> Result<&mut Array> {
    list_array(doc, "packages", "app-misc/tmux")
}

/// A top-level list (`packages`, `services`), made if it isn't there.
fn list_array<'a>(doc: &'a mut DocumentMut, key: &str, example: &str) -> Result<&'a mut Array> {
    if !doc.contains_key(key) {
        doc.insert(key, Item::Value(Value::Array(Array::new())));
    }
    match doc[key].as_array_mut() {
        Some(array) => Ok(array),
        None => {
            bail!("`{key}` in bunny.toml should be a list, like {key} = [\"{example}\"].")
        }
    }
}

/// The text before an item: the previous line's comment (if any), a line
/// break and the indentation.
fn prefix_of(value: &Value) -> String {
    value
        .decor()
        .prefix()
        .and_then(|p| p.as_str())
        .unwrap_or("\n    ")
        .to_string()
}

const ITEM_PREFIX: &str = "\n    ";

/// Adds a repository to `repositories` (made if it isn't there, above the
/// first section). Returns the text unchanged if it's already listed.
pub fn add_repository(text: &str, name: &str) -> Result<String> {
    let mut doc = parse(text)?;
    if !doc.contains_key("repositories") {
        let mut array = Array::new();
        array.push(name);
        let mut item = Item::Value(Value::Array(array));
        if let Some(value) = item.as_value_mut() {
            value.decor_mut().set_prefix(" ");
        }
        doc.insert("repositories", item);
        if let Some(mut key) = doc.key_mut("repositories") {
            key.leaf_decor_mut().set_prefix(
                "\n# Package repositories besides Gentoo's own (see the Guide: bunny.toml).\n",
            );
        }
        return Ok(doc.to_string());
    }
    let Some(array) = doc["repositories"].as_array_mut() else {
        bail!("`repositories` in bunny.toml should be a list, like repositories = [\"guru\"].");
    };
    if array.iter().any(|v| v.as_str() == Some(name)) {
        return Ok(text.to_string());
    }
    array.push(name);
    Ok(doc.to_string())
}

/// Takes a repository out of `repositories` (the line stays, even if the
/// list is now empty). Returns the text unchanged if it isn't listed.
pub fn remove_repository(text: &str, name: &str) -> Result<String> {
    let mut doc = parse(text)?;
    let Some(array) = doc.get_mut("repositories").and_then(|r| r.as_array_mut()) else {
        return Ok(text.to_string());
    };
    let before = array.len();
    array.retain(|v| v.as_str() != Some(name));
    if array.len() == before {
        return Ok(text.to_string());
    }
    Ok(doc.to_string())
}

/// Sets `keywords` for a package (`[pkg."category/name"]`), keeping its
/// other settings.
pub fn set_keywords(text: &str, atom: &str, keywords: &[&str]) -> Result<String> {
    let mut doc = parse(text)?;
    if !doc.contains_key("pkg") {
        let mut table = toml_edit::Table::new();
        table.set_implicit(true);
        doc.insert("pkg", Item::Table(table));
    }
    let Some(pkg) = doc["pkg"].as_table_mut() else {
        bail!("`pkg` in bunny.toml should be a section, like [pkg.\"app-misc/tmux\"].");
    };
    if !pkg.contains_key(atom) {
        pkg.insert(atom, Item::Table(toml_edit::Table::new()));
    }
    let Some(entry) = pkg[atom].as_table_like_mut() else {
        bail!("[pkg.\"{atom}\"] in bunny.toml should be a section.");
    };
    let mut array = Array::new();
    for k in keywords {
        array.push(*k);
    }
    entry.insert("keywords", Item::Value(Value::Array(array)));
    Ok(doc.to_string())
}

/// The `[pkg."category/name"]` section, made if it isn't there.
fn pkg_entry<'a>(doc: &'a mut DocumentMut, atom: &str) -> Result<&'a mut dyn toml_edit::TableLike> {
    if !doc.contains_key("pkg") {
        let mut table = toml_edit::Table::new();
        table.set_implicit(true);
        doc.insert("pkg", Item::Table(table));
    }
    let Some(pkg) = doc["pkg"].as_table_mut() else {
        bail!("`pkg` in bunny.toml should be a section, like [pkg.\"app-misc/tmux\"].");
    };
    if !pkg.contains_key(atom) {
        pkg.insert(atom, Item::Table(toml_edit::Table::new()));
    }
    match pkg[atom].as_table_like_mut() {
        Some(entry) => Ok(entry),
        None => bail!("[pkg.\"{atom}\"] in bunny.toml should be a section."),
    }
}

/// The names of the lists at the top of the config (`packages`, `services`…).
pub fn top_level_lists(text: &str) -> Vec<String> {
    let Ok(doc) = parse(text) else {
        return Vec::new();
    };
    doc.iter()
        .filter(|(_, item)| item.is_array())
        .map(|(key, _)| key.to_string())
        .collect()
}

/// Whether the config has this `[section]` already. A second one is a
/// mistake in TOML.
pub fn has_section(text: &str, name: &str) -> bool {
    parse(text).is_ok_and(|doc| doc.contains_key(name))
}

/// Whether the config's `[section]` has a list called `key`.
pub fn has_list(text: &str, section: &str, key: &str) -> bool {
    parse(text).is_ok_and(|doc| {
        let list = doc.get(section).and_then(|section| section.get(key));
        list.is_some_and(Item::is_array)
    })
}

/// Each `[pkg]` section of the config as text, comments left out, by
/// package: for showing how a section is written.
pub fn pkg_sections(text: &str) -> Result<std::collections::BTreeMap<String, String>> {
    let doc = parse(text)?;
    let mut sections = std::collections::BTreeMap::new();
    let Some(pkg) = doc.get("pkg").and_then(Item::as_table_like) else {
        return Ok(sections);
    };
    for (atom, settings) in pkg.iter() {
        let Some(settings) = settings.as_table_like() else {
            continue;
        };
        let mut one = DocumentMut::new();
        let section = pkg_entry(&mut one, atom)?;
        for (key, value) in settings.iter() {
            let mut value = value.clone();
            if let Some(v) = value.as_value_mut() {
                v.decor_mut().clear();
            }
            section.insert(key, value);
        }
        sections.insert(atom.to_string(), one.to_string());
    }
    Ok(sections)
}

/// Writes what bunny's resolver found into the config: USE flags merged
/// into each package's existing `use` list (a flag already there is turned
/// the new way, not listed twice), testing keywords and licences added, and `prebuilt =
/// false` for packages to compile. Each package keeps its one `[pkg]`
/// section, comments and other settings.
pub fn apply_resolution(text: &str, r: &crate::helper::Resolution) -> Result<String> {
    let mut doc = parse(text)?;
    let mut atoms: std::collections::BTreeSet<&String> = r.use_flags.keys().collect();
    atoms.extend(r.keywords.keys());
    atoms.extend(r.licenses.keys());
    atoms.extend(r.compile.iter());
    for atom in atoms {
        let entry = pkg_entry(&mut doc, atom)?;
        if let Some(flags) = r.use_flags.get(atom) {
            if !entry.contains_key("use") {
                entry.insert("use", Item::Value(Value::Array(Array::new())));
            }
            let Some(list) = entry.get_mut("use").and_then(Item::as_array_mut) else {
                bail!("`use` for {atom} in bunny.toml should be a list, like use = [\"wayland\"].");
            };
            for (flag, on) in flags {
                let written = if *on {
                    flag.clone()
                } else {
                    format!("-{flag}")
                };
                let same = |v: &Value| {
                    v.as_str()
                        .is_some_and(|s| s.trim_start_matches(['-', '+']) == flag)
                };
                let found = list.iter().position(same);
                match found {
                    Some(i) => {
                        list.replace(i, written.as_str());
                    }
                    None => {
                        list.push(written.as_str());
                    }
                }
            }
        }
        if let Some(keyword) = r.keywords.get(atom) {
            if !entry.contains_key("keywords") {
                entry.insert("keywords", Item::Value(Value::Array(Array::new())));
            }
            let Some(list) = entry.get_mut("keywords").and_then(Item::as_array_mut) else {
                bail!("`keywords` for {atom} in bunny.toml should be a list, like keywords = [\"~amd64\"].");
            };
            if !list.iter().any(|v| v.as_str() == Some(keyword.as_str())) {
                list.push(keyword.as_str());
            }
        }
        if let Some(names) = r.licenses.get(atom) {
            if !entry.contains_key("license") {
                entry.insert("license", Item::Value(Value::Array(Array::new())));
            }
            let Some(list) = entry.get_mut("license").and_then(Item::as_array_mut) else {
                bail!("`license` for {atom} in bunny.toml should be a list, like license = [\"Spotify\"].");
            };
            for name in names {
                if !list.iter().any(|v| v.as_str() == Some(name.as_str())) {
                    list.push(name.as_str());
                }
            }
        }
        if r.compile.contains(atom) {
            entry.insert("prebuilt", toml_edit::value(false));
        }
    }
    Ok(doc.to_string())
}

/// Adds packages to `packages`, in alphabetical position.
///
/// In TOML, a comment after an item is stored at the start of the *next*
/// item (or after the last one), so inserting moves it along: a new item
/// takes over the text before the item it's inserted in front of.
pub fn add_packages(text: &str, names: &[String]) -> Result<Edited> {
    add_to_list(text, "packages", "app-misc/tmux", names)
}

/// Adds services to `services`, the same way as [`add_packages`].
pub fn add_services(text: &str, names: &[String]) -> Result<Edited> {
    add_to_list(text, "services", "sshd", names)
}

fn add_to_list(text: &str, key: &str, example: &str, names: &[String]) -> Result<Edited> {
    let mut doc = parse(text)?;
    let array = list_array(&mut doc, key, example)?;
    let (changed, unchanged) = insert_sorted(array, names);
    Ok(Edited {
        text: doc.to_string(),
        changed,
        unchanged,
    })
}

/// Adds Flatpak app IDs to `[flatpak] apps` (the section and the list are
/// made if they aren't there), the same way as [`add_packages`].
pub fn add_flatpak_apps(text: &str, ids: &[String]) -> Result<Edited> {
    let mut doc = parse(text)?;
    if !doc.contains_key("flatpak") {
        let mut table = toml_edit::Table::new();
        table.decor_mut().set_prefix("\n");
        doc.insert("flatpak", Item::Table(table));
    }
    let Some(table) = doc["flatpak"].as_table_like_mut() else {
        bail!("`flatpak` in bunny.toml should be a section: [flatpak] on a line of its own.");
    };
    if !table.contains_key("apps") {
        table.insert("apps", Item::Value(Value::Array(Array::new())));
    }
    let Some(array) = table.get_mut("apps").and_then(Item::as_array_mut) else {
        bail!("`apps` in [flatpak] should be a list, like apps = [\"org.videolan.VLC\"].");
    };
    let (changed, unchanged) = insert_sorted(array, ids);
    Ok(Edited {
        text: doc.to_string(),
        changed,
        unchanged,
    })
}

/// Puts each name into the list in sorted order, keeping its layout (one
/// per line, or all on one). Returns the names added and the ones already
/// there.
fn insert_sorted(array: &mut Array, names: &[String]) -> (Vec<String>, Vec<String>) {
    let multiline = is_multiline(array);
    let mut changed = Vec::new();
    let mut unchanged = Vec::new();

    for name in names {
        if array.iter().any(|v| v.as_str() == Some(name)) {
            unchanged.push(name.clone());
            continue;
        }
        let position = array
            .iter()
            .position(|v| v.as_str().is_some_and(|s| s > name.as_str()))
            .unwrap_or(array.len());
        let mut value = Value::from(name.as_str());
        if multiline {
            let prefix = if position < array.len() {
                let before_next = prefix_of(array.get(position).expect("in range"));
                if let Some(next) = array.get_mut(position) {
                    next.decor_mut().set_prefix(ITEM_PREFIX);
                }
                before_next
            } else {
                // Appending: a comment after the old last item stays on its line.
                let trailing = array.trailing().as_str().unwrap_or("").to_string();
                array.set_trailing("\n");
                format!("{}{ITEM_PREFIX}", trailing.trim_end_matches('\n'))
            };
            value.decor_mut().set_prefix(prefix);
            value.decor_mut().set_suffix("");
        }
        array.insert_formatted(position, value);
        changed.push(name.clone());
    }

    if multiline {
        array.set_trailing_comma(true);
        if array
            .trailing()
            .as_str()
            .is_some_and(|t| !t.ends_with('\n'))
        {
            array.set_trailing("\n");
        }
    } else {
        array.fmt();
    }
    (changed, unchanged)
}

/// Removes packages from `packages`. Each name can be the full name or the
/// short one (`tmux` for `app-misc/tmux`). The removed item's own comment goes
/// with it; the comment of the item before it stays.
pub fn remove_packages(text: &str, names: &[String]) -> Result<Edited> {
    let mut doc = parse(text)?;
    let array = packages_array(&mut doc)?;
    let multiline = is_multiline(array);
    let mut changed = Vec::new();
    let mut unchanged = Vec::new();

    for name in names {
        let found = array.iter().position(|v| {
            v.as_str().is_some_and(|s| {
                let plain = s.split(':').next().unwrap_or(s);
                s == name || plain == name || plain.rsplit('/').next() == Some(name.as_str())
            })
        });
        let Some(index) = found else {
            unchanged.push(name.clone());
            continue;
        };
        let full = array
            .get(index)
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .to_string();
        if multiline {
            let before = prefix_of(array.get(index).expect("in range"));
            if index + 1 < array.len() {
                if let Some(next) = array.get_mut(index + 1) {
                    next.decor_mut().set_prefix(before);
                }
            } else {
                // Removing the last item: the comment before it ends the list.
                array.set_trailing(format!(
                    "{}\n",
                    before.trim_end_matches(' ').trim_end_matches('\n')
                ));
            }
        }
        array.remove(index);
        changed.push(full);
    }

    if !multiline {
        array.fmt();
    }
    Ok(Edited {
        text: doc.to_string(),
        changed,
        unchanged,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn removes_a_repository_and_keeps_the_rest() {
        let text = "repositories = [\"guru\", \"hyproverlay\"]\npackages = [\"app-misc/tmux\"]\n";
        let out = super::remove_repository(text, "guru").unwrap();
        let c = crate::config::Config::parse(&out).unwrap();
        assert_eq!(c.repositories, ["hyproverlay"]);
        assert!(out.contains("tmux"));
        assert_eq!(super::remove_repository(&out, "guru").unwrap(), out);
    }

    use super::*;

    #[test]
    fn writes_the_resolvers_fixes_into_existing_sections() {
        let text = "packages = [\"gui-apps/quickshell\"]\n\n\
                    # Qt for the island\n\
                    [pkg.\"dev-qt/qtbase\"]\n\
                    use = [\"-opengl\", \"widgets\"]\n";
        let mut r = crate::helper::Resolution::default();
        r.use_flags.insert(
            "dev-qt/qtbase".into(),
            [("opengl".to_string(), true), ("wayland".to_string(), true)].into(),
        );
        r.use_flags.insert(
            "xfce-base/libxfce4ui".into(),
            [("wayland".to_string(), true)].into(),
        );
        r.keywords
            .insert("dev-cpp/cpptrace".into(), "~amd64".into());
        r.compile.push("dev-util/shader-slang".into());
        r.licenses
            .insert("media-sound/spotify".into(), vec!["Spotify".into()]);
        r.licenses
            .insert("dev-qt/qtbase".into(), vec!["MIT".into()]);
        let out = apply_resolution(text, &r).unwrap();
        let config = crate::config::Config::parse(&out).unwrap();
        // One section per package: no duplicate tables (that's a TOML error).
        assert_eq!(out.matches("[pkg.\"dev-qt/qtbase\"]").count(), 1, "{out}");
        assert_eq!(
            config.pkg["dev-qt/qtbase"].use_flags,
            ["opengl", "widgets", "wayland"],
            "{out}"
        );
        assert!(out.contains("# Qt for the island"), "{out}");
        assert_eq!(config.pkg["xfce-base/libxfce4ui"].use_flags, ["wayland"]);
        assert_eq!(config.pkg["dev-cpp/cpptrace"].keywords, ["~amd64"]);
        assert_eq!(config.pkg["dev-util/shader-slang"].prebuilt, Some(false));
        assert_eq!(config.pkg["media-sound/spotify"].license, ["Spotify"]);
        assert_eq!(config.pkg["dev-qt/qtbase"].license, ["MIT"]);
        assert_eq!(out.matches("[pkg.\"dev-qt/qtbase\"]").count(), 1, "{out}");
        assert_eq!(config.compile_from_source(), ["dev-util/shader-slang"]);
        // Applying it again changes nothing.
        assert_eq!(apply_resolution(&out, &r).unwrap(), out);
    }

    #[test]
    fn adds_a_repository_and_keywords() {
        use crate::config::Config;
        let text =
            "# My system\npackages = [\n    \"app-misc/tmux\",\n]\n\n[boot]\nundo_entry = true\n";
        let with_repo = add_repository(text, "guru").unwrap();
        let c = Config::parse(&with_repo).unwrap_or_else(|e| panic!("{e}\n{with_repo}"));
        assert_eq!(c.repositories, ["guru"]);
        assert!(c.boot.undo_entry, "{with_repo}");
        assert!(with_repo.starts_with("# My system\n"));
        // Already there: unchanged.
        assert_eq!(add_repository(&with_repo, "guru").unwrap(), with_repo);
        let two = add_repository(&with_repo, "hyproverlay").unwrap();
        assert_eq!(
            Config::parse(&two).unwrap().repositories,
            ["guru", "hyproverlay"]
        );

        let kw = set_keywords(&two, "gui-wm/mangowm", &["~amd64"]).unwrap();
        let kw = set_keywords(&kw, "gui-libs/scenefx", &["~amd64"]).unwrap();
        let c = Config::parse(&kw).unwrap_or_else(|e| panic!("{e}\n{kw}"));
        assert_eq!(c.keywords()["gui-wm/mangowm"], ["~amd64"]);
        assert_eq!(c.keywords()["gui-libs/scenefx"], ["~amd64"]);
        assert!(kw.contains("[pkg.\"gui-wm/mangowm\"]"), "{kw}");
        assert!(c.problems().is_empty());

        // Keeps a package's USE flags.
        let use_too = "[pkg.\"gui-wm/dwl\"]\nuse = [\"X\"]\n";
        let c = Config::parse(&set_keywords(use_too, "gui-wm/dwl", &["~amd64"]).unwrap()).unwrap();
        assert_eq!(c.pkg["gui-wm/dwl"].use_flags, ["X"]);
        assert_eq!(c.pkg["gui-wm/dwl"].keywords, ["~amd64"]);
    }
    use crate::config::Config;

    const CONFIG: &str = r#"# My desktop
packages = [
    "app-editors/neovim",
    "www-client/firefox",  # my browser
]

services = ["sshd"]

[pkg."www-client/firefox"]
use = ["pgo"]
"#;

    #[test]
    fn adds_in_order_keeping_comments_and_layout() {
        let out = add_packages(CONFIG, &["app-misc/tmux".into(), "zzz-cat/last".into()]).unwrap();
        assert_eq!(out.changed, ["app-misc/tmux", "zzz-cat/last"]);
        let expected = r#"# My desktop
packages = [
    "app-editors/neovim",
    "app-misc/tmux",
    "www-client/firefox",  # my browser
    "zzz-cat/last",
]

services = ["sshd"]

[pkg."www-client/firefox"]
use = ["pgo"]
"#;
        assert_eq!(out.text, expected);
        assert!(Config::parse(&out.text).unwrap().problems().is_empty());
    }

    #[test]
    fn adding_twice_changes_nothing() {
        let out = add_packages(CONFIG, &["app-editors/neovim".into()]).unwrap();
        assert!(out.changed.is_empty());
        assert_eq!(out.unchanged, ["app-editors/neovim"]);
        assert_eq!(out.text, CONFIG);
    }

    #[test]
    fn adds_to_a_config_without_packages() {
        let out = add_packages("[system]\ninit = \"openrc\"\n", &["app-misc/tmux".into()]).unwrap();
        let config = Config::parse(&out.text).unwrap_or_else(|e| panic!("{e}\n{}", out.text));
        assert_eq!(config.packages, ["app-misc/tmux"]);
        assert!(out.text.starts_with("packages = ["), "{}", out.text);
    }

    #[test]
    fn single_line_lists_stay_single_line() {
        let out = add_packages("packages = [\"b/b\"]\n", &["a/a".into()]).unwrap();
        assert_eq!(out.text, "packages = [\"a/a\", \"b/b\"]\n");
    }

    #[test]
    fn removes_by_full_or_short_name() {
        let out = remove_packages(CONFIG, &["firefox".into(), "app-misc/nope".into()]).unwrap();
        assert_eq!(out.changed, ["www-client/firefox"]);
        assert_eq!(out.unchanged, ["app-misc/nope"]);
        assert!(
            out.text.starts_with(
                "# My desktop\npackages = [\n    \"app-editors/neovim\",\n]\n\nservices"
            ),
            "{}",
            out.text
        );
        assert!(Config::parse(&out.text).is_ok());
    }

    #[test]
    fn removes_the_first_item_keeping_layout() {
        let out = remove_packages(CONFIG, &["app-editors/neovim".into()]).unwrap();
        assert!(
            out.text
                .contains("packages = [\n    \"www-client/firefox\",  # my browser\n]"),
            "{}",
            out.text
        );
    }

    #[test]
    fn broken_config_is_explained() {
        let err = add_packages("packages = [", &["a/a".into()])
            .unwrap_err()
            .to_string();
        assert!(err.contains("bunny check"));
    }

    #[test]
    fn adds_a_service() {
        let text = "packages = [\"app-misc/tmux\"]\nservices = [\"sshd\"]\n";
        let e = add_services(text, &["iwd".into()]).unwrap();
        assert_eq!(e.changed, ["iwd"]);
        assert!(
            e.text.contains("services = [\"iwd\", \"sshd\"]"),
            "{}",
            e.text
        );
        let none = add_services("packages = []\n", &["iwd".into()]).unwrap();
        assert!(
            none.text.contains("services = [\n    \"iwd\",\n]"),
            "{}",
            none.text
        );
    }

    #[test]
    fn adds_flatpak_apps_making_the_section_if_needed() {
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // No [flatpak] yet: made at the end, after a blank line.
        let text = "# My computer\npackages = [\"app-misc/tmux\"]\n\n[desktop]\nwayland = true\n";
        let out = super::add_flatpak_apps(text, &ids(&["org.gnome.Calculator"])).unwrap();
        assert_eq!(
            out.text,
            "# My computer\npackages = [\"app-misc/tmux\"]\n\n[desktop]\nwayland = true\n\n\
             [flatpak]\napps = [\n    \"org.gnome.Calculator\",\n]\n"
        );
        assert_eq!(out.changed, ["org.gnome.Calculator"]);
        let c = crate::config::Config::parse(&out.text).unwrap();
        assert_eq!(c.flatpak.apps, ["org.gnome.Calculator"]);
        assert!(c.desktop.wayland);

        // A section with other settings and a one-line list: kept that way,
        // sorted in, and an app already there isn't added twice.
        let text = "[flatpak]\nremotes = { flathub = \"https://dl.flathub.org/repo/flathub.flatpakrepo\" }\napps = [\"org.videolan.VLC\"] # media\n";
        let out = super::add_flatpak_apps(
            text,
            &ids(&["org.videolan.VLC", "com.github.tchx84.Flatseal"]),
        )
        .unwrap();
        assert_eq!(out.changed, ["com.github.tchx84.Flatseal"]);
        assert_eq!(out.unchanged, ["org.videolan.VLC"]);
        assert!(
            out.text.contains(
                "apps = [\"com.github.tchx84.Flatseal\", \"org.videolan.VLC\"] # media\n"
            ),
            "{}",
            out.text
        );
        assert!(out.text.contains("remotes = { flathub"), "{}", out.text);

        // A section without `apps`.
        let out = super::add_flatpak_apps("[flatpak]\n", &ids(&["org.x.App"])).unwrap();
        let c = crate::config::Config::parse(&out.text).unwrap();
        assert_eq!(c.flatpak.apps, ["org.x.App"]);

        // Something that isn't a section is explained, not overwritten.
        let err = super::add_flatpak_apps("flatpak = 1\n", &ids(&["org.x.App"])).unwrap_err();
        assert!(format!("{err}").contains("should be a section"), "{err}");
        let err =
            super::add_flatpak_apps("[flatpak]\napps = \"org.x.App\"\n", &ids(&["org.y.App"]))
                .unwrap_err();
        assert!(format!("{err}").contains("should be a list"), "{err}");
    }
}
