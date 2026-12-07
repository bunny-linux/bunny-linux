//! `[build]`: how packages are compiled on this computer, kept in
//! `/etc/portage/make.conf`.
//!
//! ```toml
//! [build]
//! makeopts = "-j8"                         # MAKEOPTS
//! cflags = "-march=native -O2 -pipe"       # CFLAGS, CXXFLAGS, FCFLAGS, FFLAGS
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
}

/// One of the settings `[build]` manages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Makeopts,
    Cflags,
}

impl Setting {
    pub const ALL: [Setting; 2] = [Setting::Makeopts, Setting::Cflags];

    /// The key in `[build]`.
    pub fn key(self) -> &'static str {
        match self {
            Setting::Makeopts => "makeopts",
            Setting::Cflags => "cflags",
        }
    }

    /// Portage's name.
    pub fn portage(self) -> &'static str {
        match self {
            Setting::Makeopts => "MAKEOPTS",
            Setting::Cflags => "CFLAGS",
        }
    }

    /// In plain words.
    pub fn plain(self) -> &'static str {
        match self {
            Setting::Makeopts => "compile jobs",
            Setting::Cflags => "compiler options",
        }
    }

    /// What make.conf says. `None` when it doesn't set it.
    fn read(self, vars: &Vars) -> Option<Value> {
        let get = |name: &str| vars.get(name).map(|v| tidy(v));
        match self {
            Setting::Makeopts => get("MAKEOPTS").map(Value::Is),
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
    pub fn get(&self, setting: Setting) -> Option<&String> {
        match setting {
            Setting::Makeopts => self.makeopts.as_ref(),
            Setting::Cflags => self.cflags.as_ref(),
        }
    }

    fn set(&mut self, setting: Setting, value: String) {
        match setting {
            Setting::Makeopts => self.makeopts = Some(value),
            Setting::Cflags => self.cflags = Some(value),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.makeopts.is_none() && self.cflags.is_none()
    }

    /// A host file's `[build]` on top: each setting it has wins.
    pub fn add_host(&mut self, host: Build) {
        for setting in Setting::ALL {
            if let Some(value) = host.get(setting) {
                self.set(setting, value.clone());
            }
        }
    }

    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        for setting in Setting::ALL {
            let Some(value) = self.get(setting) else {
                continue;
            };
            let key = setting.key();
            let example = match setting {
                Setting::Makeopts => "makeopts = \"-j8\"",
                Setting::Cflags => "cflags = \"-march=native -O2 -pipe\"",
            };
            if value.trim().is_empty() {
                problems.push(Problem {
                    what: format!("`{key}` in [build] is empty."),
                    fix: format!(
                        "Remove the line to leave it to make.conf, or write it like {example}."
                    ),
                });
            } else if !value.trim_start().starts_with('-') {
                problems.push(Problem {
                    what: format!("`{key}` in [build] is \"{value}\", which isn't an option."),
                    fix: format!("Options start with a dash, like {example}."),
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
        out.push_str(END);
        out.push('\n');
        out
    }
}

/// One space between options.
fn tidy(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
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
            match wanted.get(setting) {
                Some(value) => {
                    let to = Some(Value::Is(tidy(value)));
                    (from != to).then_some(Change {
                        setting,
                        from,
                        to,
                        dropped: false,
                    })
                }
                None => state.block.contains_key(setting.portage()).then(|| Change {
                    setting,
                    from,
                    to: setting.read(&state.without_bunny),
                    dropped: true,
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
    std::fs::write(&path, new).with_context(|| format!("Couldn't write {}", path.display()))
}

/// Puts make.conf back from a switch's backup, if that switch changed it.
pub fn restore(root: &Path, backup: &Path) -> Result<()> {
    let path = own_file(root);
    let before = backup.join(BEFORE);
    if before.exists() {
        std::fs::copy(&before, &path).context("Couldn't put make.conf back")?;
    } else if backup.join(WAS_MISSING).exists() && path.exists() {
        std::fs::remove_file(&path).context("Couldn't put make.conf back")?;
    }
    Ok(())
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
            Some(Value::Is(v)) => {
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
        }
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
