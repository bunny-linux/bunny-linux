//! `[build]`: how packages are compiled on this computer, kept in
//! `/etc/portage/make.conf`.
//!
//! ```toml
//! [build]
//! makeopts = "-j8"                         # MAKEOPTS
//! cflags = "-march=native -O2 -pipe"       # CFLAGS, CXXFLAGS, FCFLAGS, FFLAGS
//! use = ["wayland", "pipewire", "-X"]      # USE: flags for every package
//! ```
//!
//! make.conf belongs to the user, so bunny only writes its own block at the
//! end of it, where it wins over earlier lines, and keeps everything else
//! word for word. A setting make.conf already has the wanted value for isn't
//! a change: bunny writes nothing until something differs.
//!
//! When make.conf is a folder (Portage reads every file in it, in order),
//! the block is in a file of its own there, `zz-bunny`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::config::Problem;
use crate::lines_to_write::{indented, Lists};
use crate::place::Key;

pub const MAKE_CONF: &str = "etc/portage/make.conf";
/// bunny's file when make.conf is a folder (read last, so it wins).
const OWN_FILE: &str = "zz-bunny";

const BEGIN: &str = "# BEGIN bunny: how packages are compiled ([build] in bunny.toml)";
const END: &str = "# END bunny: how packages are compiled";

/// make.conf (or bunny's file in it) as it was, inside the backup folder.
const BEFORE: &str = "make.conf.before";
/// In the backup folder when there was no such file to copy.
const WAS_MISSING: &str = "make.conf.was-missing";

/// What Gentoo's stage3 sets: `bunny import` doesn't write it down.
const GENTOO_CFLAGS: &str = "-O2 -pipe";
/// What `bunny install` sets (prebuilt packages, signed): `bunny import`
/// doesn't write it down either.
pub const INSTALL_FEATURES: &str = "getbinpkg binpkg-request-signature";

/// The `[build]` section. A setting that's left out isn't managed.
#[derive(Debug, Default, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Build {
    /// Gentoo's `MAKEOPTS`, e.g. `"-j8"`.
    #[serde(default)]
    pub makeopts: Option<String>,
    /// The compiler's options for C, C++ and Fortran, e.g.
    /// `"-march=native -O2 -pipe"`.
    #[serde(default)]
    pub cflags: Option<String>,
    /// Global USE flags: on (`"wayland"`) or off (`"-X"`) for every
    /// package that has them, on top of the profile's. The whole list, like
    /// make.conf's `USE=`; a package's own `[pkg] use` still wins.
    #[serde(default, rename = "use")]
    pub use_flags: Option<Vec<String>>,
    /// The languages packages install translations, spell-checkers and
    /// help for: make.conf's `L10N`, e.g. `["en-CA", "fr"]`. Changing it
    /// rebuilds the packages that have those languages.
    #[serde(default)]
    pub languages: Option<Vec<String>>,
    /// The Rust compiler's options (`RUSTFLAGS`), e.g. `"-C target-cpu=native"`.
    #[serde(default)]
    pub rustflags: Option<String>,
    /// Portage's features (`FEATURES`), on (`"parallel-fetch"`) or off
    /// (`"-news"`), on top of Portage's defaults. The whole list, like
    /// make.conf's line, so leaving out `"getbinpkg"` stops prebuilt
    /// packages; the plan says so.
    #[serde(default)]
    pub features: Option<Vec<String>>,
    /// Global USE flags another section turns on (`[desktop] wayland = true`
    /// adds `wayland`), never written in `[build]` itself. A flag your own
    /// `use` names, on or off, is yours and wins. Without a `use` list they
    /// go on top of make.conf's own line (`USE="${USE} wayland"`).
    #[serde(skip)]
    pub added_use: Vec<String>,
}

/// One of the settings `[build]` manages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Makeopts,
    Cflags,
    Use,
    Languages,
    Rustflags,
    Features,
}

impl Setting {
    pub const ALL: [Setting; 6] = [
        Setting::Makeopts,
        Setting::Cflags,
        Setting::Use,
        Setting::Languages,
        Setting::Rustflags,
        Setting::Features,
    ];

    /// The key in `[build]`.
    pub fn key(self) -> &'static str {
        match self {
            Setting::Makeopts => "makeopts",
            Setting::Cflags => "cflags",
            Setting::Use => "use",
            Setting::Languages => "languages",
            Setting::Rustflags => "rustflags",
            Setting::Features => "features",
        }
    }

    /// Whether `[build]` writes it as a list (`["a", "b"]`).
    pub fn is_list(self) -> bool {
        matches!(self, Setting::Use | Setting::Languages | Setting::Features)
    }

    /// Portage's name.
    pub fn portage(self) -> &'static str {
        match self {
            Setting::Makeopts => "MAKEOPTS",
            Setting::Cflags => "CFLAGS",
            Setting::Use => "USE",
            Setting::Languages => "L10N",
            Setting::Rustflags => "RUSTFLAGS",
            Setting::Features => "FEATURES",
        }
    }

    /// A wanted value as make.conf would say it, for comparing.
    fn normal(self, value: &str) -> String {
        match self {
            Setting::Use | Setting::Features => use_key(value),
            Setting::Languages => language_key(value),
            _ => tidy(value),
        }
    }

    /// Whether changing it rebuilds packages (Portage's `--newuse`).
    pub fn rebuilds(self) -> bool {
        matches!(self, Setting::Use | Setting::Languages)
    }

    /// In plain words.
    pub fn plain(self) -> &'static str {
        match self {
            Setting::Makeopts => "compile jobs",
            Setting::Cflags => "compiler options",
            Setting::Use => "global USE flags",
            Setting::Languages => "languages",
            Setting::Rustflags => "Rust compiler options",
            Setting::Features => "Portage features",
        }
    }

    /// What make.conf says. `None` when it doesn't set it.
    fn read(self, vars: &Vars) -> Option<Value> {
        let get = |name: &str| vars.get(name).map(|v| tidy(v));
        match self {
            Setting::Makeopts => get("MAKEOPTS").map(Value::Is),
            Setting::Use => get("USE").map(|v| Value::Is(use_key(&v))),
            Setting::Languages => get("L10N").map(|v| Value::Is(language_key(&v))),
            Setting::Rustflags => get("RUSTFLAGS").map(Value::Is),
            Setting::Features => get("FEATURES").map(|v| Value::Is(use_key(&v))),
            Setting::Cflags => {
                let c = get("CFLAGS");
                let cxx = get("CXXFLAGS");
                if c.is_none() && cxx.is_none() {
                    return None;
                }
                // Older make.conf files don't set Fortran's: that's fine.
                let fortran_differs = ["FCFLAGS", "FFLAGS"]
                    .iter()
                    .any(|name| get(name).is_some_and(|v| Some(v) != c));
                match c {
                    Some(value) if Some(&value) == cxx.as_ref() && !fortran_differs => {
                        Some(Value::Is(value))
                    }
                    _ => Some(Value::Mixed),
                }
            }
        }
    }
}

/// A setting's value in make.conf.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Is(String),
    /// C, C++ and Fortran have different options.
    Mixed,
}

/// A value in words, for the plan and `bunny diff`.
pub fn show(value: &Option<Value>) -> String {
    match value {
        None => "not set".into(),
        Some(Value::Is(v)) if v.is_empty() => "empty".into(),
        Some(Value::Is(v)) => v.clone(),
        Some(Value::Mixed) => "different for C, C++ and Fortran".into(),
    }
}

impl Build {
    /// A setting's value; global USE flags with a space between them.
    pub fn get(&self, setting: Setting) -> Option<String> {
        match setting {
            Setting::Makeopts => self.makeopts.clone(),
            Setting::Cflags => self.cflags.clone(),
            Setting::Use => self.use_flags.as_ref().map(|flags| {
                let mut all = flags.clone();
                all.extend(self.added().iter().map(|f| f.to_string()));
                all.join(" ")
            }),
            Setting::Languages => self.languages.as_ref().map(|l| l.join(" ")),
            Setting::Rustflags => self.rustflags.clone(),
            Setting::Features => self.features.as_ref().map(|f| f.join(" ")),
        }
    }

    fn set(&mut self, setting: Setting, value: String) {
        match setting {
            Setting::Makeopts => self.makeopts = Some(value),
            Setting::Cflags => self.cflags = Some(value),
            Setting::Use => {
                self.use_flags = Some(value.split_whitespace().map(String::from).collect())
            }
            Setting::Languages => {
                self.languages = Some(value.split_whitespace().map(String::from).collect())
            }
            Setting::Rustflags => self.rustflags = Some(value),
            Setting::Features => {
                self.features = Some(value.split_whitespace().map(String::from).collect())
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        Setting::ALL.iter().all(|s| self.get(*s).is_none()) && self.added().is_empty()
    }

    /// The flags in `added_use` your own `use` doesn't name (on or off).
    pub fn added(&self) -> Vec<&str> {
        let yours = |name: &str| {
            self.use_flags.iter().flatten().any(|f| {
                let f = f.strip_prefix('-').unwrap_or(f);
                f == name
            })
        };
        self.added_use
            .iter()
            .map(String::as_str)
            .filter(|f| !yours(f))
            .collect()
    }

    /// A host file's `[build]` on top: each setting it has wins.
    pub fn add_host(&mut self, host: Build) {
        for setting in Setting::ALL {
            if let Some(value) = host.get(setting) {
                self.set(setting, value);
            }
        }
    }

    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = self.use_problems();
        problems.extend(self.language_problems());
        problems.extend(self.feature_problems());
        for setting in [Setting::Makeopts, Setting::Cflags, Setting::Rustflags] {
            let Some(value) = self.get(setting) else {
                continue;
            };
            let key = setting.key();
            let example = match setting {
                Setting::Makeopts => "makeopts = \"-j8\"",
                Setting::Rustflags => "rustflags = \"-C target-cpu=native\"",
                _ => "cflags = \"-march=native -O2 -pipe\"",
            };
            if value.trim().is_empty() {
                problems.push(Problem {
                    what: format!("`{key}` in [build] is empty."),
                    fix: format!(
                        "Remove the line to leave it to make.conf, or write it like {example}."
                    ),
                    at: Key::entry(&["build", key]),
                });
            } else if !value.trim_start().starts_with('-') {
                problems.push(Problem {
                    what: format!("`{key}` in [build] is \"{value}\", which isn't an option."),
                    fix: format!("Options start with a dash, like {example}."),
                    at: Key::entry(&["build", key]),
                });
            } else if value
                .chars()
                .any(|c| c.is_control() || matches!(c, '"' | '\'' | '`' | '$' | '\\'))
            {
                // It ends up inside double quotes in make.conf.
                problems.push(Problem {
                    what: format!("`{key}` in [build] has a character bunny can't write safely."),
                    fix: format!(
                        "Write it on one line, without quotes, $, ` or \\ inside, like {example}."
                    ),
                    at: Key::entry(&["build", key]),
                });
            }
        }
        problems
    }

    /// Mistakes in `languages`: empty names, or ones that aren't language
    /// codes like `en-CA` or `fr`.
    fn language_problems(&self) -> Vec<Problem> {
        let Some(languages) = &self.languages else {
            return Vec::new();
        };
        let example = "languages = [\"en-CA\", \"fr\"]";
        let mut problems = Vec::new();
        if languages.is_empty() {
            problems.push(Problem {
                what: "`languages` in [build] is empty.".into(),
                fix: format!(
                    "Remove the line to leave it to make.conf, or list them like {example}."
                ),
                at: Key::entry(&["build", "languages"]),
            });
        }
        for language in languages {
            if !is_language(language) {
                problems.push(Problem {
                    what: format!(
                        "`languages` in [build] has \"{language}\", which isn't a language code."
                    ),
                    fix: format!(
                        "Use codes like \"en\", \"en-CA\" or \"pt-BR\", one per item: {example}."
                    ),
                    at: Key::item(&["build", "languages"], language),
                });
            }
        }
        problems
    }

    /// Mistakes in `features`: names that aren't feature names, `-*`, and a
    /// feature both on and off.
    fn feature_problems(&self) -> Vec<Problem> {
        let Some(features) = &self.features else {
            return Vec::new();
        };
        let example = "features = [\"getbinpkg\", \"parallel-fetch\"]";
        let mut problems = Vec::new();
        let mut seen: BTreeMap<&str, bool> = BTreeMap::new();
        for feature in features {
            let (name, on) = match feature.strip_prefix('-') {
                Some(name) => (name, false),
                None => (feature.as_str(), true),
            };
            if feature == "-*" {
                problems.push(Problem {
                    what: "`features` in [build] has \"-*\", which turns off every feature \
                           Portage turns on, the build sandbox included."
                        .into(),
                    fix: "bunny doesn't write that. Turn off the features you don't want one by \
                          one, like \"-news\"."
                        .into(),
                    at: Key::item(&["build", "features"], "-*"),
                });
            } else if !is_feature_name(name) {
                problems.push(Problem {
                    what: format!(
                        "`features` in [build] has \"{feature}\", which isn't a Portage feature."
                    ),
                    fix: format!(
                        "Write one feature per item in lower case, a dash in front to turn it \
                         off, like {example}."
                    ),
                    at: Key::item(&["build", "features"], feature),
                });
            } else if seen.insert(name, on) == Some(!on) {
                problems.push(Problem {
                    what: format!("`features` in [build] turns \"{name}\" both on and off."),
                    fix: format!("Keep only \"{name}\" or \"-{name}\"."),
                    at: Key::item(&["build", "features"], feature),
                });
            }
        }
        problems
    }

    /// Mistakes in `use`: flags that aren't flag names, `-*`, a flag both on
    /// and off, and graphics or CPU flags that belong in `[hardware]`.
    fn use_problems(&self) -> Vec<Problem> {
        let Some(flags) = &self.use_flags else {
            return Vec::new();
        };
        let mut problems = Vec::new();
        let example = "use = [\"wayland\", \"-X\"]";
        for flag in flags {
            let name = flag.strip_prefix('-').unwrap_or(flag);
            if flag == "-*" {
                problems.push(Problem {
                    what: "`use` in [build] has \"-*\", which turns off every flag the profile \
                           turns on."
                        .into(),
                    fix: "bunny doesn't write that. Turn off the flags you don't want one by one, \
                          like \"-X\"."
                        .into(),
                    at: Key::item(&["build", "use"], "-*"),
                });
            } else if !is_flag_name(name) {
                problems.push(Problem {
                    what: format!("`use` in [build] has \"{flag}\", which isn't a USE flag."),
                    fix: format!(
                        "Write one flag per item, a dash in front to turn it off, like {example}."
                    ),
                    at: Key::item(&["build", "use"], flag),
                });
            } else if let Some(key) = hardware_key(name) {
                problems.push(Problem {
                    what: format!(
                        "`use` in [build] has \"{flag}\", which is a {} setting.",
                        if key == "video_cards" {
                            "graphics card"
                        } else {
                            "CPU feature"
                        }
                    ),
                    fix: format!("Set it with `{key}` under [hardware] instead."),
                    at: Key::item(&["build", "use"], flag),
                });
            }
        }
        let mut seen: BTreeMap<&str, bool> = BTreeMap::new();
        for flag in flags {
            let (name, on) = match flag.strip_prefix('-') {
                Some(name) => (name, false),
                None => (flag.as_str(), true),
            };
            if seen.insert(name, on) == Some(!on) {
                problems.push(Problem {
                    what: format!("`use` in [build] turns \"{name}\" both on and off."),
                    fix: format!("Keep only \"{name}\" or \"-{name}\"."),
                    at: Key::item(&["build", "use"], flag),
                });
            }
        }
        problems
    }

    /// bunny's block in make.conf; empty when there's nothing to set.
    fn block(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        let mut out = format!("{BEGIN}\n");
        if let Some(flags) = &self.cflags {
            out.push_str(&format!("COMMON_FLAGS=\"{}\"\n", tidy(flags)));
            for name in ["CFLAGS", "CXXFLAGS", "FCFLAGS", "FFLAGS"] {
                out.push_str(&format!("{name}=\"${{COMMON_FLAGS}}\"\n"));
            }
        }
        if let Some(opts) = &self.makeopts {
            out.push_str(&format!("MAKEOPTS=\"{}\"\n", tidy(opts)));
        }
        if let Some(flags) = self.get(Setting::Use) {
            out.push_str(&format!("USE=\"{}\"\n", tidy(&flags)));
        } else if !self.added().is_empty() {
            // On top of make.conf's own line: Portage reads `${USE}` as
            // what make.conf said before this line.
            out.push_str(&format!("USE=\"${{USE}} {}\"\n", self.added().join(" ")));
        }
        if let Some(languages) = &self.languages {
            out.push_str(&format!("L10N=\"{}\"\n", tidy(&languages.join(" "))));
        }
        if let Some(flags) = &self.rustflags {
            out.push_str(&format!("RUSTFLAGS=\"{}\"\n", tidy(flags)));
        }
        if let Some(features) = &self.features {
            out.push_str(&format!("FEATURES=\"{}\"\n", tidy(&features.join(" "))));
        }
        out.push_str(END);
        out.push('\n');
        out
    }
}

/// One space between options.
fn tidy(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A USE flag's name: letters, digits and `+_@.-`, starting with a letter
/// or digit (Gentoo's rule).
fn is_flag_name(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '_' | '@' | '.' | '-'))
}

/// The `[hardware]` key a flag belongs to, if it's a graphics or CPU flag.
fn hardware_key(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    if name.starts_with("video_cards_") {
        Some("video_cards")
    } else if name.starts_with("cpu_flags_") {
        Some("cpu_flags")
    } else {
        None
    }
}

/// A Portage feature's name: lower-case letters, digits and dashes
/// (`getbinpkg`, `binpkg-request-signature`, `parallel-fetch`).
fn is_feature_name(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A language code as Gentoo's `L10N` takes them: letters first, then
/// letters, digits and dashes (`en`, `en-CA`, `sr-Latn`, `es-419`).
fn is_language(code: &str) -> bool {
    code.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Languages said one way (sorted, once each), so order doesn't count.
fn language_key(value: &str) -> String {
    let set: std::collections::BTreeSet<&str> = value.split_whitespace().collect();
    set.into_iter().collect::<Vec<_>>().join(" ")
}

/// Each flag's state in a USE list: the last word for a flag wins, like in
/// Portage. `true` is on. A `-*` resets everything before it.
fn use_states(value: &str) -> BTreeMap<String, bool> {
    let mut states = BTreeMap::new();
    for word in value.split_whitespace() {
        match word.strip_prefix('-') {
            Some("*") => {
                states.clear();
                states.insert("*".to_string(), false);
            }
            Some(name) => {
                states.insert(name.to_string(), false);
            }
            None => {
                states.insert(word.to_string(), true);
            }
        }
    }
    states
}

/// A USE list in its own order without repeats: a flag said twice is kept
/// where it was last said, as it was last said.
fn use_list(value: &str) -> Vec<String> {
    let words: Vec<&str> = value.split_whitespace().collect();
    let name = |w: &str| w.trim_start_matches('-').to_string();
    words
        .iter()
        .enumerate()
        .filter(|(i, w)| !words[i + 1..].iter().any(|later| name(later) == name(w)))
        .map(|(_, w)| w.to_string())
        .collect()
}

/// A USE list said one way, so order and repeats don't count as a change.
fn use_key(value: &str) -> String {
    use_states(value)
        .into_iter()
        .map(|(name, on)| if on { name } else { format!("-{name}") })
        .collect::<Vec<_>>()
        .join(" ")
}

type Vars = BTreeMap<String, String>;

/// Reads `NAME="value"` lines the way Portage does: later ones win,
/// `${NAME}` stands for the value so far, values can span lines. `source`
/// lines aren't followed.
fn parse(text: &str, vars: &mut Vars) {
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return;
        }
        if rest.starts_with('#') {
            rest = rest.split_once('\n').map_or("", |(_, after)| after);
            continue;
        }
        let name_len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let (name, after) = rest.split_at(name_len);
        if name == "export" {
            rest = after;
            continue;
        }
        match after.trim_start_matches([' ', '\t']).strip_prefix('=') {
            Some(value) if !name.is_empty() => {
                let (value, after) = read_value(value.trim_start_matches([' ', '\t']), vars);
                vars.insert(name.to_string(), value);
                rest = after;
            }
            // Not a setting (`source …`): skip the line.
            _ => rest = rest.split_once('\n').map_or("", |(_, after)| after),
        }
    }
}

/// One value (quoted, bare, or pieces of both) and the text after it.
fn read_value<'a>(text: &'a str, vars: &Vars) -> (String, &'a str) {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, _) if c.is_whitespace() || c == '#' => return (out, &text[at..]),
            (Some('\''), _) => out.push(c),
            (_, '\\') => match chars.next() {
                Some((_, '\n')) | None => {}
                Some((_, next)) => out.push(next),
            },
            (_, '$') => {
                let braces = chars.next_if(|(_, c)| *c == '{').is_some();
                let mut name = String::new();
                while let Some((_, c)) =
                    chars.next_if(|(_, c)| c.is_ascii_alphanumeric() || *c == '_')
                {
                    name.push(c);
                }
                if braces {
                    chars.next_if(|(_, c)| *c == '}');
                }
                out.push_str(vars.get(&name).map_or("", String::as_str));
            }
            _ => out.push(c),
        }
    }
    (out, "")
}

/// The files Portage reads as make.conf, in its order.
fn files(path: &Path) -> Vec<PathBuf> {
    if !path.is_dir() {
        return vec![path.to_path_buf()];
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            !name.starts_with('.') && !name.ends_with('~')
        })
        .collect();
    entries.sort();
    entries.iter().flat_map(|p| files(p)).collect()
}

/// The file bunny's block goes in.
fn own_file(root: &Path) -> PathBuf {
    let path = root.join(MAKE_CONF);
    if path.is_dir() {
        path.join(OWN_FILE)
    } else {
        path
    }
}

/// Where bunny's last block is in `text`, markers included. A BEGIN whose
/// END was deleted by hand is never matched with a later block's END, so
/// the lines in between are safe.
fn block_range(text: &str) -> Option<std::ops::Range<usize>> {
    let end = text.rfind(END)?;
    let begin = text[..end].rfind(BEGIN)?;
    Some(begin..end + END.len())
}

/// `text` without bunny's block. Everything else stays as it is.
fn without_block(text: &str) -> String {
    let mut text = text.to_string();
    while let Some(range) = block_range(&text) {
        let after = &text[range.end..];
        let after = after.strip_prefix('\n').unwrap_or(after);
        // The empty line bunny put before its block goes with it.
        let before = &text[..range.start];
        let before = match before.strip_suffix("\n\n") {
            Some(b) => format!("{b}\n"),
            None => before.to_string(),
        };
        text = format!("{before}{after}");
    }
    text
}

/// `text` with bunny's block for `build` at the end.
fn with_block(text: &str, build: &Build) -> String {
    let mut out = without_block(text);
    let block = build.block();
    if block.is_empty() {
        return out;
    }
    if !out.is_empty() {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str(&block);
    out
}

/// What make.conf says now, what it says without bunny's block, and what's
/// in the block.
#[derive(Default)]
struct State {
    all: Vars,
    without_bunny: Vars,
    block: Vars,
}

fn read(root: &Path) -> State {
    let mut state = State::default();
    for file in files(&root.join(MAKE_CONF)) {
        // Like Portage, which replaces bytes that aren't UTF-8.
        let bytes = std::fs::read(&file).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        parse(&text, &mut state.all);
        parse(&without_block(&text), &mut state.without_bunny);
        if let Some(range) = block_range(&text) {
            parse(&text[range], &mut state.block);
        }
    }
    state
}

/// A `[build]` setting a switch would change.
#[derive(Debug, PartialEq, Clone)]
pub struct Change {
    pub setting: Setting,
    /// What make.conf says now.
    pub from: Option<Value>,
    /// What it will say.
    pub to: Option<Value>,
    /// The setting was taken out of `[build]`: bunny's line goes, and the
    /// rest of make.conf counts again (that's `to`).
    pub dropped: bool,
    /// Flags in `to` that another section turns on (`[desktop]`), not
    /// `[build]` itself.
    pub added: Vec<String>,
}

impl Change {
    pub fn render_to(&self) -> String {
        if self.dropped {
            format!(
                "{} (no longer in [build]; the rest of make.conf counts)",
                show(&self.to)
            )
        } else {
            show(&self.to)
        }
    }
}

/// Compares `[build]` with make.conf on the system at `root`.
pub fn changes(wanted: &Build, root: &Path) -> Vec<Change> {
    let state = read(root);
    Setting::ALL
        .into_iter()
        .filter_map(|setting| {
            let from = setting.read(&state.all);
            let added: Vec<String> = match setting {
                Setting::Use => wanted.added().iter().map(|f| f.to_string()).collect(),
                _ => Vec::new(),
            };
            match wanted.get(setting) {
                Some(value) => {
                    let to = Some(Value::Is(setting.normal(&value)));
                    (from != to).then_some(Change {
                        setting,
                        from,
                        to,
                        dropped: false,
                        added,
                    })
                }
                None if !added.is_empty() => {
                    // On top of make.conf's own line.
                    let own = state.without_bunny.get("USE").cloned().unwrap_or_default();
                    let to = Some(Value::Is(use_key(&format!("{own} {}", added.join(" ")))));
                    (from != to).then_some(Change {
                        setting,
                        from,
                        to,
                        dropped: false,
                        added,
                    })
                }
                None => state.block.contains_key(setting.portage()).then(|| Change {
                    setting,
                    from,
                    to: setting.read(&state.without_bunny),
                    dropped: true,
                    added,
                }),
            }
        })
        .collect()
}

/// Writes bunny's block, keeping a copy of the file in `backup` first.
pub fn apply(root: &Path, wanted: &Build, backup: &Path) -> Result<()> {
    let path = own_file(root);
    let text = if path.exists() {
        std::fs::copy(&path, backup.join(BEFORE))
            .with_context(|| format!("Couldn't back up {}", path.display()))?;
        // Never replaced by a guess: a file that can't be read is left alone.
        std::fs::read_to_string(&path).with_context(|| {
            format!(
                "Couldn't read {} as text, so bunny left it as it is",
                path.display()
            )
        })?
    } else {
        std::fs::write(backup.join(WAS_MISSING), "")
            .context("Couldn't write to the backup folder")?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        String::new()
    };
    let new = with_block(&text, wanted);
    if new.is_empty() && path.file_name().is_some_and(|n| n == OWN_FILE) {
        return std::fs::remove_file(&path)
            .with_context(|| format!("Couldn't remove {}", path.display()));
    }
    crate::atomic::write(&path, new).with_context(|| format!("Couldn't write {}", path.display()))
}

/// Puts make.conf back from a switch's backup, if that switch changed it.
pub fn restore(root: &Path, backup: &Path) -> Result<()> {
    let path = own_file(root);
    let before = backup.join(BEFORE);
    if before.exists() {
        crate::atomic::copy(&before, &path).context("Couldn't put make.conf back")?;
    } else if backup.join(WAS_MISSING).exists() && path.exists() {
        std::fs::remove_file(&path).context("Couldn't put make.conf back")?;
    }
    Ok(())
}

/// Whether a FEATURES value turns `name` on.
fn feature_on(value: &Option<Value>, name: &str) -> bool {
    match value {
        Some(Value::Is(v)) => use_states(v).get(name) == Some(&true),
        _ => false,
    }
}

/// Whether a change turns prebuilt packages off (`getbinpkg` goes).
pub fn stops_prebuilt(change: &Change) -> bool {
    change.setting == Setting::Features
        && feature_on(&change.from, "getbinpkg")
        && !feature_on(&change.to, "getbinpkg")
}

/// What a change of Portage features means, for the plan: nothing is
/// rebuilt, and, loudly, whether prebuilt packages stop or start (bunny's
/// line comes last in make.conf, so a list without `getbinpkg` turns them
/// off) or stop being checked for Gentoo's signature.
pub fn features_note(change: &Change, lists: &Lists) -> String {
    if change.setting != Setting::Features {
        return String::new();
    }
    let mut out = String::from(
        "    Portage features count from this switch on; nothing is rebuilt for them.\n",
    );
    let (was, will) = (&change.from, &change.to);
    // Wrapped here: the plan leaves lines this far in as they are.
    let add = |why: &str, feature: &str| {
        let (place, line) = lists.add_to_section("build", "features", feature);
        let sentence = crate::progress::wrap(&format!("{why}, {place}"), "    ", "    ", 78);
        format!("{sentence}\n\n{}\n", indented(&line, 8))
    };
    let said_off =
        matches!(will, Some(Value::Is(v)) if use_states(v).get("getbinpkg") == Some(&false));
    if stops_prebuilt(change) {
        if said_off {
            out.push_str(
                "    Prebuilt packages: off (\"-getbinpkg\"). From this switch on, every\n    \
                 package compiles on this computer instead of downloading.\n",
            );
        } else {
            out.push_str(
                "    Prebuilt packages: OFF. The new list doesn't have \"getbinpkg\", and it\n    \
                 replaces make.conf's, so from this switch on every package compiles on\n    \
                 this computer instead of downloading (hours for big ones).\n",
            );
            out.push_str(&add("To keep downloading them", "getbinpkg"));
        }
    } else if !feature_on(was, "getbinpkg") && feature_on(will, "getbinpkg") {
        out.push_str(
            "    Prebuilt packages: on. Packages Gentoo has built with matching settings\n    \
             are downloaded instead of compiled on this computer.\n",
        );
    }
    if feature_on(will, "getbinpkg")
        && feature_on(was, "binpkg-request-signature")
        && !feature_on(will, "binpkg-request-signature")
    {
        out.push_str("    Prebuilt packages will no longer be checked for Gentoo's signature.\n");
        out.push_str(&add("To keep checking them", "binpkg-request-signature"));
    }
    out
}

/// Installed packages a change of global USE flags rebuilds, as
/// `category/name`: the ones that have a flag whose state changes (in
/// their IUSE) and were built the other way. A flag taken out of the list
/// goes back to the package's own default. An estimate: the profile and a
/// package's own `[pkg] use` can still decide otherwise.
pub fn rebuilds(change: &Change, root: &Path) -> Vec<String> {
    if !change.setting.rebuilds() {
        return Vec::new();
    }
    let (from, to) = if change.setting == Setting::Languages {
        // L10N="en fr" turns l10n_en and l10n_fr on and every other
        // language off.
        let langs = |value: &Option<Value>| match value {
            Some(Value::Is(v)) => v
                .split_whitespace()
                .map(|l| format!("l10n_{l}"))
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        let (was, will) = (langs(&change.from), langs(&change.to));
        let from: BTreeMap<String, bool> = was.iter().map(|f| (f.clone(), true)).collect();
        let mut to: BTreeMap<String, bool> = was.iter().map(|f| (f.clone(), false)).collect();
        to.extend(will.into_iter().map(|f| (f, true)));
        (from, to)
    } else {
        let states = |value: &Option<Value>| match value {
            Some(Value::Is(v)) => use_states(v),
            _ => BTreeMap::new(),
        };
        (states(&change.from), states(&change.to))
    };
    let changed: Vec<&String> = from
        .keys()
        .chain(to.keys())
        .filter(|name| *name != "*" && from.get(*name) != to.get(*name))
        .collect();
    if changed.is_empty() {
        return Vec::new();
    }
    let mut found = std::collections::BTreeSet::new();
    let db = root.join("var/db/pkg");
    for category in std::fs::read_dir(&db).into_iter().flatten().flatten() {
        let cat = category.file_name().to_string_lossy().into_owned();
        for entry in std::fs::read_dir(category.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            let pf = entry.file_name().to_string_lossy().into_owned();
            if pf.starts_with('-') {
                continue;
            }
            let read = |file: &str| std::fs::read_to_string(entry.path().join(file));
            let Ok(iuse) = read("IUSE") else {
                continue;
            };
            let used = read("USE").unwrap_or_default();
            let on_now = |name: &str| used.split_whitespace().any(|w| w == name);
            let rebuilt = changed.iter().any(|name| {
                let default = iuse.split_whitespace().find_map(|w| {
                    let bare = w.trim_start_matches(['+', '-']);
                    (bare == name.as_str()).then(|| w.starts_with('+'))
                });
                let Some(default) = default else {
                    return false;
                };
                let wanted = to.get(*name).copied().unwrap_or(default);
                wanted != on_now(name)
            });
            if rebuilt {
                let full = format!("{cat}/{pf}");
                if let Some(name) = crate::import::strip_version(&full) {
                    found.insert(name.to_string());
                }
            }
        }
    }
    found.into_iter().collect()
}

/// What `bunny import` finds in make.conf.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    /// Written as `[build]`. Gentoo's own `-O2 -pipe` is left out.
    pub build: Build,
    /// Settings `[build]` can't say (different per language, or with
    /// characters bunny doesn't write). They stay in make.conf.
    pub left: Vec<Setting>,
}

pub fn import(root: &Path) -> Found {
    let state = read(root);
    let mut found = Found::default();
    for setting in Setting::ALL {
        match setting.read(&state.all) {
            None => {}
            Some(Value::Is(v)) if v.is_empty() => {}
            Some(Value::Is(v))
                if setting == Setting::Cflags
                    && v == GENTOO_CFLAGS
                    && !state.block.contains_key(setting.portage()) => {}
            Some(Value::Is(v))
                if setting == Setting::Features
                    && v == use_key(INSTALL_FEATURES)
                    && !state.block.contains_key(setting.portage()) => {}
            Some(Value::Is(v)) => {
                let v = match setting {
                    Setting::Use => use_list(&state.all["USE"]).join(" "),
                    Setting::Features => use_list(&state.all["FEATURES"]).join(" "),
                    // In your order, once each.
                    Setting::Languages => {
                        let mut seen = Vec::new();
                        for l in state.all["L10N"].split_whitespace() {
                            if !seen.contains(&l) {
                                seen.push(l);
                            }
                        }
                        seen.join(" ")
                    }
                    _ => v,
                };
                let mut one = Build::default();
                one.set(setting, v.clone());
                if one.problems().is_empty() {
                    found.build.set(setting, v);
                } else {
                    found.left.push(setting);
                }
            }
            Some(Value::Mixed) => found.left.push(setting),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gentoo's stage3 make.conf, shortened, with what `bunny install` adds.
    const STAGE3: &str = "# These settings were set by the catalyst build script.\n\
        COMMON_FLAGS=\"-O2 -pipe\"\n\
        CFLAGS=\"${COMMON_FLAGS}\"\n\
        CXXFLAGS=\"${COMMON_FLAGS}\"\n\
        FCFLAGS=\"${COMMON_FLAGS}\"\n\
        FFLAGS=\"${COMMON_FLAGS}\"\n\
        \n\
        LC_MESSAGES=C.utf8\n\
        FEATURES=\"getbinpkg binpkg-request-signature\"\n";

    fn build(makeopts: Option<&str>, cflags: Option<&str>) -> Build {
        Build {
            makeopts: makeopts.map(String::from),
            cflags: cflags.map(String::from),
            ..Build::default()
        }
    }

    fn use_build(flags: &[&str]) -> Build {
        Build {
            use_flags: Some(flags.iter().map(|f| f.to_string()).collect()),
            ..Build::default()
        }
    }

    /// An installed package with its IUSE and the flags it was built with.
    fn installed(root: &Path, pf: &str, iuse: &str, used: &str) {
        let dir = root.join("var/db/pkg").join(pf);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("IUSE"), format!("{iuse}\n")).unwrap();
        std::fs::write(dir.join("USE"), format!("{used}\n")).unwrap();
    }

    #[test]
    fn global_use_flags_go_in_the_block_and_compare_as_a_set() {
        let dir = system(&format!("{STAGE3}USE=\"X -wayland\"\n"));
        let r = dir.path();
        let backup = r.join("backup");
        // Same flags in another order (and said twice) is no change.
        assert!(changes(&use_build(&["-wayland", "X"]), r).is_empty());
        assert!(changes(&use_build(&["X", "wayland", "-wayland"]), r).is_empty());

        let wanted = use_build(&["wayland", "pipewire", "-X"]);
        let c = changes(&wanted, r);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].setting, Setting::Use);
        assert_eq!(show(&c[0].from), "X -wayland");
        assert_eq!(c[0].render_to(), "-X pipewire wayland");
        apply(r, &wanted, &backup).unwrap();
        assert!(text(r).starts_with(STAGE3));
        assert!(
            text(r).contains("\nUSE=\"wayland pipewire -X\"\n"),
            "{}",
            text(r)
        );
        assert!(changes(&wanted, r).is_empty());

        // Taken out: make.conf's own line counts again.
        let c = changes(&Build::default(), r);
        assert!(c[0].dropped);
        assert!(c[0].render_to().starts_with("X -wayland (no longer"));
    }

    fn desktop_build(flags: Option<&[&str]>) -> Build {
        Build {
            use_flags: flags.map(|f| f.iter().map(|f| f.to_string()).collect()),
            added_use: vec!["wayland".into()],
            ..Build::default()
        }
    }

    #[test]
    fn desktop_flags_go_on_top_of_make_confs_own_use() {
        let own = format!("{STAGE3}USE=\"X pipewire\"\n");
        let dir = system(&own);
        let r = dir.path();
        let wanted = desktop_build(None);
        let c = changes(&wanted, r);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].setting, Setting::Use);
        assert_eq!(show(&c[0].from), "X pipewire");
        assert_eq!(c[0].render_to(), "X pipewire wayland");
        assert_eq!(c[0].added, ["wayland"]);
        assert!(!c[0].dropped);

        apply(r, &wanted, &r.join("backup")).unwrap();
        // Your line stays; bunny's adds to it instead of replacing it.
        assert!(text(r).starts_with(&own), "{}", text(r));
        assert!(
            text(r).contains("\nUSE=\"${USE} wayland\"\n"),
            "{}",
            text(r)
        );
        assert_eq!(vars(&text(r))["USE"], "X pipewire wayland");
        assert!(changes(&wanted, r).is_empty());

        // Editing your own line later still counts, with no switch needed.
        let edited = text(r).replace("USE=\"X pipewire\"", "USE=\"X pipewire dbus\"");
        std::fs::write(r.join(MAKE_CONF), &edited).unwrap();
        assert_eq!(vars(&edited)["USE"], "X pipewire dbus wayland");
        assert!(changes(&wanted, r).is_empty());

        // [desktop] wayland taken out: bunny's line goes, yours counts again.
        let c = changes(&Build::default(), r);
        assert!(c[0].dropped);
        assert_eq!(show(&c[0].to), "X dbus pipewire");
    }

    #[test]
    fn desktop_flags_on_a_make_conf_without_use() {
        let dir = system(STAGE3);
        let r = dir.path();
        let c = changes(&desktop_build(None), r);
        assert_eq!(show(&c[0].from), "not set");
        assert_eq!(c[0].render_to(), "wayland");
        installed(r, "media-libs/mesa-25.1", "wayland X", "X");
        installed(r, "app-misc/tmux-3.6a", "debug", "");
        assert_eq!(rebuilds(&c[0], r), ["media-libs/mesa"]);
        apply(r, &desktop_build(None), &r.join("backup")).unwrap();
        assert_eq!(vars(&text(r))["USE"], " wayland");
        assert!(changes(&desktop_build(None), r).is_empty());
    }

    #[test]
    fn desktop_flags_already_on_or_said_by_you_change_nothing() {
        // make.conf has it on already: nothing to write.
        let dir = system(&format!("{STAGE3}USE=\"wayland\"\n"));
        assert!(changes(&desktop_build(None), dir.path()).is_empty());

        // With your own list: added to it, unless the list says it.
        let dir = system(&format!("{STAGE3}USE=\"X\"\n"));
        let r = dir.path();
        let c = changes(&desktop_build(Some(&["X"])), r);
        assert_eq!(c[0].render_to(), "X wayland");
        assert_eq!(c[0].added, ["wayland"]);
        apply(r, &desktop_build(Some(&["X"])), &r.join("backup")).unwrap();
        assert!(text(r).contains("\nUSE=\"X wayland\"\n"), "{}", text(r));

        let off = desktop_build(Some(&["X", "-wayland"]));
        assert!(off.added().is_empty());
        let c = changes(&off, r);
        assert_eq!(c[0].render_to(), "X -wayland");
        assert!(c[0].added.is_empty());
        assert!(!Build {
            added_use: vec!["wayland".into()],
            ..Build::default()
        }
        .is_empty());
    }

    #[test]
    fn says_which_installed_packages_a_use_change_rebuilds() {
        let dir = system(STAGE3);
        let r = dir.path();
        installed(
            r,
            "media-video/mpv-0.39.0",
            "+wayland X -pipewire",
            "wayland amd64",
        );
        installed(r, "x11-libs/gtk+-3.24.43", "X wayland", "X wayland");
        installed(r, "app-misc/tmux-3.6a", "debug", "");
        installed(r, "dev-libs/no-iuse-1", "", "");
        std::fs::create_dir_all(r.join("var/db/pkg/app-misc/-MERGING-foo-1")).unwrap();

        // wayland is already on in both, X goes off only in gtk+, pipewire
        // goes on in mpv; tmux has none of them.
        let c = changes(&use_build(&["wayland", "-X", "pipewire"]), r);
        assert_eq!(rebuilds(&c[0], r), ["media-video/mpv", "x11-libs/gtk+"]);
        // Nothing installed has the flag: nothing is rebuilt.
        let c = changes(&use_build(&["vulkan"]), r);
        assert!(rebuilds(&c[0], r).is_empty());

        // Taken out of the list: back to each package's own default, so
        // gtk+'s X (off by default) goes off.
        std::fs::write(r.join(MAKE_CONF), format!("{STAGE3}USE=\"X\"\n")).unwrap();
        let c = changes(&use_build(&[]), r);
        assert_eq!(show(&c[0].to), "empty");
        assert_eq!(rebuilds(&c[0], r), ["x11-libs/gtk+"]);

        // Settings that don't rebuild never list anything.
        let c = changes(&build(Some("-j8"), None), r);
        assert!(rebuilds(&c[0], r).is_empty());
    }

    #[test]
    fn finds_mistakes_in_global_use_flags() {
        assert!(
            use_build(&["wayland", "-X", "gtk+", "python_targets_python3_13"])
                .problems()
                .is_empty()
        );
        for bad in [
            &["-*", "X"][..],
            &["X wayland"],
            &["\"X\""],
            &[""],
            &["-"],
            &["video_cards_intel"],
            &["-CPU_FLAGS_X86_AVX"],
            &["X", "-X"],
        ] {
            assert_eq!(use_build(bad).problems().len(), 1, "{bad:?}");
        }
    }

    #[test]
    fn import_keeps_your_order_of_global_use_flags() {
        let dir = system(&format!(
            "{STAGE3}USE=\"X wayland -kde X\"\nMAKEOPTS=\"-j4\"\n"
        ));
        let found = import(dir.path());
        assert_eq!(
            found.build.use_flags.as_deref(),
            Some(&["wayland".to_string(), "-kde".into(), "X".into()][..])
        );
        assert!(found.left.is_empty());
        let dir = system("USE=\"-* X\"\n");
        let found = import(dir.path());
        assert_eq!(found.build.use_flags, None);
        assert_eq!(found.left, [Setting::Use]);
    }

    fn system(make_conf: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("etc/portage")).unwrap();
        std::fs::create_dir_all(dir.path().join("backup")).unwrap();
        std::fs::write(dir.path().join(MAKE_CONF), make_conf).unwrap();
        dir
    }

    fn text(root: &Path) -> String {
        std::fs::read_to_string(root.join(MAKE_CONF)).unwrap()
    }

    fn vars(text: &str) -> Vars {
        let mut vars = Vars::new();
        parse(text, &mut vars);
        vars
    }

    #[test]
    fn reads_make_conf_like_portage() {
        let v = vars(
            "# MAKEOPTS=\"-j1\"\nCOMMON_FLAGS='-O2 -pipe'\nexport CFLAGS=\"-march=native \
             ${COMMON_FLAGS}\" # fast\nCXXFLAGS=\"$CFLAGS -fno-x\"\nMAKEOPTS=-j4\nMAKEOPTS = \"-j8\n   -l8\"\n\
             USE=\"a \\\nb\"\nsource /etc/other\nEMPTY=\"\"\nLAST=x",
        );
        assert_eq!(v["CFLAGS"], "-march=native -O2 -pipe");
        assert_eq!(v["CXXFLAGS"], "-march=native -O2 -pipe -fno-x");
        assert_eq!(tidy(&v["MAKEOPTS"]), "-j8 -l8");
        assert_eq!(v["USE"], "a b");
        assert_eq!(v["EMPTY"], "");
        assert_eq!(v["LAST"], "x");
        assert!(!v.contains_key("source"));
    }

    #[test]
    fn the_block_goes_last_and_everything_else_stays() {
        let dir = system(STAGE3);
        let r = dir.path();
        let backup = r.join("backup");
        let wanted = build(Some("-j8"), Some("-march=native  -O2 -pipe"));
        let c = changes(&wanted, r);
        assert_eq!(c.len(), 2);
        assert_eq!(show(&c[0].from), "not set");
        assert_eq!(c[0].render_to(), "-j8");
        assert_eq!(show(&c[1].from), "-O2 -pipe");
        assert_eq!(c[1].render_to(), "-march=native -O2 -pipe");

        apply(r, &wanted, &backup).unwrap();
        assert!(text(r).starts_with(STAGE3), "{}", text(r));
        let v = vars(&text(r));
        for name in ["CFLAGS", "CXXFLAGS", "FCFLAGS", "FFLAGS"] {
            assert_eq!(v[name], "-march=native -O2 -pipe");
        }
        assert_eq!(v["MAKEOPTS"], "-j8");
        assert_eq!(v["FEATURES"], "getbinpkg binpkg-request-signature");
        assert!(changes(&wanted, r).is_empty());

        // Another value replaces the block; taking a setting out gives
        // make.conf's own value back.
        let wanted = build(Some("-j4"), None);
        let c = changes(&wanted, r);
        assert_eq!(c.len(), 2);
        assert!(c[1].dropped && c[1].render_to().starts_with("-O2 -pipe (no longer"));
        apply(r, &wanted, &backup).unwrap();
        assert_eq!(text(r).matches(BEGIN).count(), 1);
        assert!(changes(&wanted, r).is_empty());

        // Nothing left: the file is exactly as it was.
        apply(r, &Build::default(), &backup).unwrap();
        assert_eq!(text(r), STAGE3);
        assert!(changes(&Build::default(), r).is_empty());
    }

    #[test]
    fn a_value_make_conf_already_has_is_no_change() {
        let dir = system("CFLAGS=\"-O3 -pipe\"\nCXXFLAGS=\"${CFLAGS}\"\nMAKEOPTS='-j6'\n");
        assert!(changes(&build(Some("-j6"), Some("-O3 -pipe")), dir.path()).is_empty());
        // Not in [build], and not bunny's: left alone.
        assert!(changes(&Build::default(), dir.path()).is_empty());
    }

    #[test]
    fn a_line_after_the_block_is_noticed_and_kept() {
        let dir = system(STAGE3);
        let r = dir.path();
        let wanted = build(Some("-j8"), None);
        apply(r, &wanted, &r.join("backup")).unwrap();
        std::fs::write(r.join(MAKE_CONF), text(r) + "MAKEOPTS=\"-j2\"\n").unwrap();
        assert_eq!(changes(&wanted, r).len(), 1);
        apply(r, &wanted, &r.join("backup")).unwrap();
        assert!(text(r).contains("MAKEOPTS=\"-j2\"\n"));
        assert!(changes(&wanted, r).is_empty());
    }

    #[test]
    fn a_block_with_its_end_deleted_never_eats_your_lines() {
        let broken = format!("{BEGIN}\nMAKEOPTS=\"-j1\"\nUSE=\"mine\"\n");
        let dir = system(&broken);
        let r = dir.path();
        for jobs in ["-j2", "-j3"] {
            apply(r, &build(Some(jobs), None), &r.join("backup")).unwrap();
            assert_eq!(vars(&text(r))["USE"], "mine");
            assert_eq!(vars(&text(r))["MAKEOPTS"], jobs);
        }
        apply(r, &Build::default(), &r.join("backup")).unwrap();
        assert_eq!(text(r), broken);
    }

    #[test]
    fn a_make_conf_folder_gets_a_file_of_bunnys_own() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        let folder = r.join(MAKE_CONF);
        let backup = r.join("backup");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&backup).unwrap();
        std::fs::write(folder.join("10-mine"), "MAKEOPTS=\"-j2\"\n").unwrap();
        std::fs::write(folder.join("20-old~"), "MAKEOPTS=\"-j99\"\n").unwrap();
        let wanted = build(Some("-j8"), None);
        assert_eq!(show(&changes(&wanted, r)[0].from), "-j2");
        apply(r, &wanted, &backup).unwrap();
        assert!(folder.join(OWN_FILE).is_file());
        assert!(changes(&wanted, r).is_empty());
        // There was no such file, so putting it back removes it.
        restore(r, &backup).unwrap();
        assert!(!folder.join(OWN_FILE).exists());
        // And so does taking [build] out.
        apply(r, &wanted, &backup).unwrap();
        apply(r, &Build::default(), &backup).unwrap();
        assert!(!folder.join(OWN_FILE).exists());
        assert!(folder.join("10-mine").is_file());
    }

    #[test]
    fn a_file_that_isnt_text_is_left_alone() {
        let dir = system("");
        let r = dir.path();
        std::fs::write(r.join(MAKE_CONF), b"USE=\"x\"\n# caf\xe9\n").unwrap();
        let wanted = build(Some("-j8"), None);
        assert!(apply(r, &wanted, &r.join("backup")).is_err());
        assert_eq!(
            std::fs::read(r.join(MAKE_CONF)).unwrap(),
            b"USE=\"x\"\n# caf\xe9\n"
        );
    }

    #[test]
    fn finds_mistakes() {
        assert!(
            build(Some("-j8 -l 8"), Some("-O2 --param l1-cache-size=32"))
                .problems()
                .is_empty()
        );
        for bad in ["", "8", "-j$(nproc)", "-j8\"", "-j8\nUSE=x", "-j8\\"] {
            assert_eq!(build(Some(bad), None).problems().len(), 1, "{bad:?}");
            assert_eq!(build(None, Some(bad)).problems().len(), 1, "{bad:?}");
        }
    }

    #[test]
    fn the_host_file_wins_per_setting() {
        let mut main = build(Some("-j4"), Some("-O2"));
        main.add_host(build(Some("-j16"), None));
        assert_eq!(main, build(Some("-j16"), Some("-O2")));
    }

    #[test]
    fn import_takes_what_was_changed_by_hand() {
        // Gentoo's own: nothing to write down.
        assert_eq!(import(system(STAGE3).path()), Found::default());
        let dir = system(&format!("{STAGE3}MAKEOPTS=\"-j12\"\n"));
        let found = import(dir.path());
        assert_eq!(found.build, build(Some("-j12"), None));
        assert!(changes(&found.build, dir.path()).is_empty());
        // Can't be said in [build]: named instead.
        let dir = system("CFLAGS=\"-O2\"\nCXXFLAGS=\"-O3\"\nMAKEOPTS=\"-j`nproc`\"\n");
        let found = import(dir.path());
        assert!(found.build.is_empty());
        assert_eq!(found.left, [Setting::Makeopts, Setting::Cflags]);
        // In bunny's block, even Gentoo's value is kept.
        let dir = system(STAGE3);
        let wanted = build(None, Some("-O2 -pipe"));
        std::fs::write(dir.path().join(MAKE_CONF), with_block(STAGE3, &wanted)).unwrap();
        assert_eq!(import(dir.path()).build, wanted);
    }
}

#[cfg(test)]
mod languages_and_rust {
    use super::*;

    fn installed(root: &Path, pf: &str, iuse: &str, used: &str) {
        let dir = root.join("var/db/pkg").join(pf);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("IUSE"), iuse).unwrap();
        std::fs::write(dir.join("USE"), used).unwrap();
    }

    #[test]
    fn languages_and_rust_options_go_in_the_block() {
        let build = Build {
            languages: Some(vec!["en-CA".into(), "fr".into()]),
            rustflags: Some("-C  target-cpu=native".into()),
            ..Build::default()
        };
        let block = build.block();
        assert!(block.contains("L10N=\"en-CA fr\"\n"), "{block}");
        assert!(
            block.contains("RUSTFLAGS=\"-C target-cpu=native\"\n"),
            "{block}"
        );
        assert!(build.problems().is_empty());
    }

    #[test]
    fn languages_compare_as_a_set() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/portage")).unwrap();
        std::fs::write(r.join(MAKE_CONF), "L10N=\"fr en-CA fr\"\n").unwrap();
        let same = Build {
            languages: Some(vec!["en-CA".into(), "fr".into()]),
            ..Build::default()
        };
        assert!(changes(&same, r).is_empty());
        let found = import(r);
        assert_eq!(
            found.build.languages,
            Some(vec!["fr".into(), "en-CA".into()])
        );
    }

    #[test]
    fn says_which_packages_a_language_change_rebuilds() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        installed(
            r,
            "app-office/libreoffice-25.8",
            "l10n_en-CA l10n_fr l10n_de",
            "l10n_en-CA",
        );
        installed(r, "app-text/hunspell-1.7", "l10n_de", "");
        installed(r, "app-misc/tmux-3.5", "debug", "");
        let change = Change {
            setting: Setting::Languages,
            from: Some(Value::Is("en-CA".into())),
            to: Some(Value::Is("en-CA fr".into())),
            dropped: false,
            added: Vec::new(),
        };
        assert_eq!(rebuilds(&change, r), ["app-office/libreoffice"]);
    }

    #[test]
    fn finds_mistakes_in_languages_and_rust_options() {
        let build = Build {
            languages: Some(vec!["en_CA".into(), "".into()]),
            rustflags: Some("target-cpu=native".into()),
            ..Build::default()
        };
        let problems = build.problems();
        assert_eq!(problems.len(), 3, "{problems:#?}");
        assert!(problems[0]
            .what
            .contains("\"en_CA\", which isn't a language code"));
        assert!(problems[2]
            .what
            .contains("`rustflags` in [build] is \"target-cpu=native\""));
    }
}

#[cfg(test)]
mod features {
    use super::*;

    fn change(from: &str, to: &str) -> Change {
        Change {
            setting: Setting::Features,
            from: Some(Value::Is(use_key(from))),
            to: Some(Value::Is(use_key(to))),
            dropped: false,
            added: Vec::new(),
        }
    }

    #[test]
    fn features_go_in_the_block_and_compare_as_a_set() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/portage")).unwrap();
        std::fs::write(
            r.join(MAKE_CONF),
            "FEATURES=\"getbinpkg -news getbinpkg\"\n",
        )
        .unwrap();
        let same = Build {
            features: Some(vec!["-news".into(), "getbinpkg".into()]),
            ..Build::default()
        };
        assert!(changes(&same, r).is_empty());
        assert_eq!(
            import(r).build.features,
            Some(vec!["-news".into(), "getbinpkg".into()])
        );
        let more = Build {
            features: Some(vec!["getbinpkg".into(), "parallel-fetch".into()]),
            ..Build::default()
        };
        assert!(more
            .block()
            .contains("FEATURES=\"getbinpkg parallel-fetch\"\n"));
        let found = changes(&more, r);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].setting, Setting::Features);
        assert!(!found[0].setting.rebuilds());
    }

    #[test]
    fn what_bunny_install_sets_isnt_written_down() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/portage")).unwrap();
        let text = format!("FEATURES=\"{INSTALL_FEATURES}\"\n");
        std::fs::write(r.join(MAKE_CONF), text).unwrap();
        assert_eq!(import(r).build.features, None);
    }

    #[test]
    fn a_list_without_getbinpkg_says_prebuilt_packages_stop() {
        let c = change("getbinpkg binpkg-request-signature", "parallel-fetch");
        assert!(stops_prebuilt(&c));
        let note = features_note(&c, &Lists::default());
        assert!(note.contains("Prebuilt packages: OFF."), "{note}");
        assert!(note.contains("To keep downloading them, add"), "{note}");
        assert!(note.contains("\"getbinpkg\""), "{note}");
        assert!(note.lines().all(|l| l.chars().count() <= 78), "{note}");
        // Not "no longer checked": nothing is downloaded at all.
        assert!(!note.contains("signature"), "{note}");
    }

    #[test]
    fn turning_getbinpkg_off_on_purpose_says_so_quietly() {
        let c = change("getbinpkg", "-getbinpkg");
        assert!(stops_prebuilt(&c));
        let note = features_note(&c, &Lists::default());
        assert!(
            note.contains("Prebuilt packages: off (\"-getbinpkg\")"),
            "{note}"
        );
        assert!(!note.contains("OFF"), "{note}");
    }

    #[test]
    fn says_when_prebuilt_packages_start_or_lose_the_signature_check() {
        let on = features_note(
            &change("", "getbinpkg binpkg-request-signature"),
            &Lists::default(),
        );
        assert!(on.contains("Prebuilt packages: on."), "{on}");
        let unsigned = features_note(
            &change("getbinpkg binpkg-request-signature", "getbinpkg"),
            &Lists::default(),
        );
        assert!(unsigned.contains("no longer be checked"), "{unsigned}");
        let quiet = features_note(
            &change("getbinpkg", "getbinpkg parallel-fetch"),
            &Lists::default(),
        );
        assert_eq!(
            quiet,
            "    Portage features count from this switch on; nothing is rebuilt for them.\n"
        );
        let other = Change {
            setting: Setting::Makeopts,
            ..change("", "")
        };
        assert!(features_note(&other, &Lists::default()).is_empty());
        assert!(!stops_prebuilt(&other));
    }

    #[test]
    fn finds_mistakes_in_features() {
        let build = Build {
            features: Some(vec![
                "-*".into(),
                "Getbinpkg".into(),
                "news".into(),
                "-news".into(),
            ]),
            ..Build::default()
        };
        let problems = build.problems();
        assert_eq!(problems.len(), 3, "{problems:#?}");
        assert!(problems[0].what.contains("\"-*\""));
        assert!(problems[1]
            .what
            .contains("\"Getbinpkg\", which isn't a Portage feature"));
        assert!(problems[2].what.contains("turns \"news\" both on and off"));
    }
}
