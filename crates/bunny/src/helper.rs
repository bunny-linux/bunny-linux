//! Runs bunny's Portage helper (`helper/bunny-portage.py`) and reads its JSON.
//!
//! The helper asks Portage's own library what emerge would do, so bunny
//! doesn't have to read emerge's screen text. If it can't run (no python3,
//! an older or newer Portage it doesn't understand), bunny falls back to
//! reading emerge's output, as before.

use serde::Deserialize;

use crate::apply::Runner;
use crate::emerge::{Action, Merge, Why};

pub const SCRIPT: &str = include_str!("helper/bunny-portage.py");

/// The command that runs the helper with these arguments.
pub fn command(args: &[&str]) -> Vec<String> {
    let mut cmd = vec!["python3".to_string(), "-c".to_string(), SCRIPT.to_string()];
    cmd.extend(args.iter().map(|a| a.to_string()));
    cmd
}

#[derive(Debug, Deserialize)]
struct PlanReply {
    ok: bool,
    #[serde(default)]
    merges: Vec<HelperMerge>,
    /// Why there's no plan (helper 3 and later). Read one by one, so one
    /// odd entry doesn't spoil the rest.
    #[serde(default)]
    problems: Vec<serde_json::Value>,
}

/// Why Portage couldn't work out a plan, as data from the helper. bunny
/// explains these kinds from here instead of from emerge's text.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Problem {
    /// Only a testing (`~amd64`) or live (`**`) version would do.
    Keywords {
        name: String,
        version: String,
        keyword: String,
        #[serde(default)]
        required_by: Vec<String>,
    },
    /// Every version that would do is masked.
    Masked {
        name: String,
        /// Like `package.mask`, `~amd64 keyword`, `missing keyword`.
        reasons: Vec<String>,
        /// Gentoo's package.mask comment.
        #[serde(default)]
        comment: Option<String>,
        /// The package.mask file the mask came from (helper version 7 and
        /// later): bunny's own pins are `…/zz-bunny-lock`.
        #[serde(default)]
        file: Option<String>,
        /// What was asked for, like `llvm-core/lld:23`.
        #[serde(default)]
        atom: Option<String>,
        #[serde(default)]
        required_by: Vec<String>,
    },
    /// It has to be built with other USE flags: flag → on (true) or off.
    Use {
        name: String,
        version: String,
        changes: std::collections::BTreeMap<String, bool>,
        #[serde(default)]
        required_by: Vec<String>,
    },
}

impl Problem {
    fn sane(&self) -> bool {
        let flag_ok = |f: &String| {
            !f.is_empty()
                && f.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+_-@.".contains(c))
        };
        match self {
            Problem::Keywords { name, keyword, .. } => {
                crate::config::is_package_name(name)
                    && (keyword == "**"
                        || (keyword.starts_with('~') && flag_ok(&keyword[1..].to_string())))
            }
            Problem::Masked { name, reasons, .. } => {
                crate::config::is_package_name(name) && !reasons.is_empty()
            }
            Problem::Use { name, changes, .. } => {
                crate::config::is_package_name(name)
                    && !changes.is_empty()
                    && changes.keys().all(flag_ok)
            }
        }
    }
}

/// The helper's answer to `plan`.
#[derive(Debug, PartialEq)]
pub enum PlanAnswer {
    /// What emerge would install.
    List(Vec<Merge>),
    /// Portage couldn't work out a plan; these are the problems it found
    /// that bunny can explain from data (maybe none).
    Refused(Vec<Problem>),
    /// No answer (no python3, an old helper, something unexpected): ask
    /// emerge.
    Unavailable,
}

#[derive(Debug, Deserialize)]
struct HelperMerge {
    name: String,
    version: String,
    from: Option<String>,
    action: String,
    binary: bool,
    /// Why a rebuild happens (helper version 2 and later).
    #[serde(default)]
    why: HelperWhy,
}

#[derive(Debug, Default, Deserialize)]
struct HelperWhy {
    #[serde(default, rename = "use")]
    use_flags: Vec<String>,
    #[serde(default)]
    libraries: Vec<String>,
}

/// Parses the helper's answer to `plan`. `None` if it didn't work out a plan.
#[cfg(test)]
pub fn parse_plan(json: &str) -> Option<Vec<Merge>> {
    match parse_plan_answer(json) {
        PlanAnswer::List(list) => Some(list),
        _ => None,
    }
}

/// Parses the helper's answer to `plan`, including why it failed.
pub fn parse_plan_answer(json: &str) -> PlanAnswer {
    let Some(reply) = json
        .lines()
        .last()
        .and_then(|l| serde_json::from_str::<PlanReply>(l).ok())
    else {
        return PlanAnswer::Unavailable;
    };
    if !reply.ok {
        let problems = reply
            .problems
            .into_iter()
            .filter_map(|v| serde_json::from_value::<Problem>(v).ok())
            .filter(Problem::sane)
            .collect();
        return PlanAnswer::Refused(problems);
    }
    let list: Option<Vec<Merge>> = reply
        .merges
        .into_iter()
        .map(|m| {
            Some(Merge {
                name: m.name,
                version: m.version,
                from: m.from,
                action: match m.action.as_str() {
                    "new" => Action::New,
                    "update" => Action::Update,
                    "downgrade" => Action::Downgrade,
                    "rebuild" => Action::Rebuild,
                    _ => return None,
                },
                binary: m.binary,
                why: Why {
                    use_flags: m.why.use_flags,
                    library_changed: !m.why.libraries.is_empty(),
                    libraries: m.why.libraries,
                },
            })
        })
        .collect();
    list.map_or(PlanAnswer::Unavailable, PlanAnswer::List)
}

/// `--usepkg-exclude=a,b` for the packages to compile, as the helper takes
/// it (`None` when there are none).
fn exclude_arg(compile: &[String]) -> Option<String> {
    (!compile.is_empty()).then(|| format!("--usepkg-exclude={}", compile.join(",")))
}

/// What `emerge --update --deep --newuse @world` would install, from Portage
/// itself, or why it can't. `compile`: packages never to take prebuilt.
pub fn plan(runner: &mut dyn Runner, compile: &[String]) -> PlanAnswer {
    let mut args = vec!["plan".to_string()];
    args.extend(exclude_arg(compile));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match runner.output(&command(&args)) {
        Ok(Some(out)) => parse_plan_answer(&out),
        _ => PlanAnswer::Unavailable,
    }
}

/// What has to change for Portage to work out a plan, found by the
/// helper's `resolve` (the way a Gentoo user would, round after round, but
/// in one go). Only what goes beyond the config is listed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Resolution {
    /// Whether Portage has a plan once these are applied.
    pub resolved: bool,
    /// USE flags per package: flag → on.
    #[serde(default, rename = "use")]
    pub use_flags: std::collections::BTreeMap<String, std::collections::BTreeMap<String, bool>>,
    /// Testing keyword per package (`~amd64`).
    #[serde(default)]
    pub keywords: std::collections::BTreeMap<String, String>,
    /// Licences to accept per package (emerge's "license changes"), like
    /// `Spotify`. Never accepted without asking.
    #[serde(default)]
    pub licenses: std::collections::BTreeMap<String, Vec<String>>,
    /// Packages to compile instead of taking a prebuilt copy.
    #[serde(default)]
    pub compile: Vec<String>,
    /// Why each package is in the list, in a few words.
    #[serde(default)]
    pub why: std::collections::BTreeMap<String, String>,
    /// The same, per kind of setting (a package can need a USE flag for one
    /// reason and a testing version for another). Older helpers leave it out.
    #[serde(default)]
    pub why_by: Option<WhyBy>,
    /// The part of emerge's last message that says what's wrong, when it
    /// still has no plan.
    #[serde(default)]
    pub stuck: Option<String>,
    /// Where emerge's whole last message was saved, when it has no plan.
    #[serde(default)]
    pub log: Option<String>,
}

/// Why each setting is needed, per kind.
#[derive(Debug, Default, Clone, PartialEq, serde::Deserialize)]
pub struct WhyBy {
    #[serde(default, rename = "use")]
    pub use_flags: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub keywords: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub licenses: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub compile: std::collections::BTreeMap<String, String>,
}

/// The kinds of setting the resolver finds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingKind {
    Use,
    Keywords,
    Licenses,
    Compile,
}

impl Resolution {
    /// Why `atom` needs this kind of setting, in plain words. Portage's
    /// names for "what you asked for" (`@selected`, `@world`) are said
    /// that way.
    pub fn why_for(&self, kind: SettingKind, atom: &str) -> String {
        let reason = match &self.why_by {
            Some(by) => match kind {
                SettingKind::Use => by.use_flags.get(atom),
                SettingKind::Keywords => by.keywords.get(atom),
                SettingKind::Licenses => by.licenses.get(atom),
                SettingKind::Compile => by.compile.get(atom),
            },
            None => self.why.get(atom),
        };
        let reason = reason.cloned().unwrap_or_default();
        let mut words: Vec<&str> = reason.split(' ').collect();
        for w in words.iter_mut() {
            if w.starts_with('@') {
                *w = "what you asked for";
            }
        }
        words.join(" ")
    }

    /// emerge's last message: the whole one from its log when that can be
    /// read, otherwise the part that was kept.
    pub fn message(&self, root: &std::path::Path) -> String {
        self.log
            .as_deref()
            .and_then(|log| std::fs::read_to_string(root.join(log.trim_start_matches('/'))).ok())
            .or_else(|| self.stuck.clone())
            .unwrap_or_default()
    }

    /// Whether there's anything to change.
    pub fn is_empty(&self) -> bool {
        self.use_flags.is_empty()
            && self.keywords.is_empty()
            && self.licenses.is_empty()
            && self.compile.is_empty()
    }

    /// Whether every name is a plain package name and every flag a plain
    /// flag, so nothing odd ends up in bunny.toml.
    fn sane(&self) -> bool {
        let flag = |f: &str| {
            !f.is_empty()
                && f.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '@'))
        };
        self.use_flags
            .iter()
            .all(|(p, flags)| crate::config::is_package_name(p) && flags.keys().all(|f| flag(f)))
            && self.keywords.iter().all(|(p, k)| {
                crate::config::is_package_name(p)
                    && (k == "**" || (k.starts_with('~') && flag(&k[1..])))
            })
            && self.licenses.iter().all(|(p, names)| {
                crate::config::is_package_name(p)
                    && !names.is_empty()
                    && names.iter().all(|n| crate::config::is_licence_name(n))
            })
            && self
                .compile
                .iter()
                .all(|p| crate::config::is_package_name(p))
    }
}

#[derive(Debug, Deserialize)]
struct ResolveReply {
    ok: bool,
    #[serde(flatten)]
    resolution: Resolution,
}

/// Parses the helper's answer to `resolve` (its last line; progress lines
/// come before it). `None` if it didn't answer, or answered oddly.
pub fn parse_resolve(out: &str) -> Option<Resolution> {
    let reply: ResolveReply = out
        .lines()
        .rev()
        .find(|l| l.starts_with('{'))
        .and_then(|l| serde_json::from_str(l).ok())?;
    (reply.ok && reply.resolution.sane()).then_some(reply.resolution)
}

/// Asks the helper what has to change for `emerge --update --deep --newuse
/// @world` (plus `names`, which emerge would otherwise skip quietly) to
/// work. `None` when it can't say (no python3, an old helper).
pub fn resolve(
    runner: &mut dyn Runner,
    compile: &[String],
    names: &[String],
) -> Option<Resolution> {
    let mut args = vec!["resolve".to_string()];
    args.extend(exclude_arg(compile));
    if !names.is_empty() {
        args.extend(names.iter().cloned());
        args.push("@world".into());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = runner.output(&command(&args)).ok()??;
    parse_resolve(&out)
}

/// A package `emerge --depclean` would remove.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Removal {
    /// `category/name`.
    pub name: String,
    pub version: String,
    /// Other packages in the same removal whose dependencies name this one:
    /// it goes because they go. Empty when Portage didn't say (or from
    /// emerge's text, which doesn't say).
    #[serde(default)]
    pub needed_by: Vec<String>,
}

impl Removal {
    /// `cat/pkg-1.0`, as emerge writes it (and accepts it after `=`).
    pub fn cpv(&self) -> String {
        format!("{}-{}", self.name, self.version)
    }
}

#[derive(Debug, Deserialize)]
struct DepcleanReply {
    ok: bool,
    removals: Option<Vec<Removal>>,
}

/// Parses the helper's answer to `depclean`. `None` if it didn't say.
pub fn parse_depclean(json: &str) -> Option<Vec<Removal>> {
    let reply: DepcleanReply = serde_json::from_str(json.lines().last()?).ok()?;
    if !reply.ok {
        return None;
    }
    let removals = reply.removals?;
    // Anything that doesn't look like a package: don't trust the rest either.
    let sane = removals.iter().all(|r| {
        crate::config::is_package_name(&r.name)
            && r.version.starts_with(|c: char| c.is_ascii_digit())
            && !r.version.contains(char::is_whitespace)
    });
    sane.then_some(removals)
}

/// What `emerge --depclean` would remove, from Portage itself. `None` means
/// "ask emerge instead".
pub fn depclean(runner: &mut dyn Runner) -> Option<Vec<Removal>> {
    let out = runner.output(&command(&["depclean"])).ok()??;
    parse_depclean(&out)
}

/// The USE flags the profile decides for one package, whatever
/// `package.use` says.
#[derive(Debug, Default, Deserialize)]
pub struct Decided {
    /// Always off (masked).
    pub off: Vec<String>,
    /// Always on (forced).
    pub on: Vec<String>,
}

#[derive(Deserialize)]
struct DecidedReply {
    decided: std::collections::BTreeMap<String, Decided>,
}

/// The flags the profile decides for each of `atoms`, from Portage itself.
/// Empty when it can't say: nothing is claimed about the flags then.
pub fn decided(
    runner: &mut dyn Runner,
    atoms: &[&str],
) -> std::collections::BTreeMap<String, Decided> {
    let mut args = vec!["decided"];
    args.extend(atoms);
    let Ok(Some(out)) = runner.output(&command(&args)) else {
        return Default::default();
    };
    out.lines()
        .last()
        .and_then(|l| serde_json::from_str::<DecidedReply>(l).ok())
        .map(|reply| reply.decided)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_resolution() {
        let out = r#"{"ok": true, "resolved": true, "use": {"dev-qt/qtbase": {"opengl": true, "wayland": true}, "xfce-base/libxfce4ui": {"wayland": true}}, "keywords": {"dev-cpp/cpptrace": "~amd64"}, "compile": ["dev-util/shader-slang"], "why": {"xfce-base/libxfce4ui": "needs one of wayland X"}, "rounds": 4, "helper": 4}"#;
        let r = parse_resolve(&format!("bunny-resolve: round 1\n{out}\n")).unwrap();
        assert!(r.resolved);
        assert!(r.use_flags["dev-qt/qtbase"]["opengl"]);
        assert_eq!(r.keywords["dev-cpp/cpptrace"], "~amd64");
        assert_eq!(r.compile, ["dev-util/shader-slang"]);
        assert_eq!(r.why["xfce-base/libxfce4ui"], "needs one of wayland X");
        assert!(!r.is_empty());
        assert!(r.licenses.is_empty(), "an older helper doesn't say");

        let out = r#"{"ok": true, "resolved": true, "use": {}, "keywords": {}, "licenses": {"media-sound/spotify": ["Spotify"]}, "compile": [], "why": {}, "rounds": 2, "helper": 5}"#;
        let r = parse_resolve(out).unwrap();
        assert_eq!(r.licenses["media-sound/spotify"], ["Spotify"]);
        assert!(!r.is_empty(), "a licence alone is something to ask about");
    }

    #[test]
    fn odd_resolutions_are_not_trusted() {
        // A flag with a space or a made-up package name must never reach
        // bunny.toml.
        for bad in [
            r#"{"ok": true, "resolved": true, "use": {"dev-qt/qtbase": {"open gl": true}}}"#,
            r#"{"ok": true, "resolved": true, "use": {"not a package": {"x": true}}}"#,
            r#"{"ok": true, "resolved": true, "keywords": {"dev-cpp/cpptrace": "amd64; rm"}}"#,
            r#"{"ok": true, "resolved": true, "licenses": {"media-sound/spotify": ["Spotify\nfoo"]}}"#,
            r#"{"ok": true, "resolved": true, "licenses": {"spotify": ["Spotify"]}}"#,
            r#"{"ok": true, "resolved": true, "licenses": {"media-sound/spotify": []}}"#,
            r#"{"ok": false, "reason": "no"}"#,
            "not json",
        ] {
            assert_eq!(parse_resolve(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_a_plan() {
        let json = r#"{"ok": true, "merges": [
            {"name": "app-editors/vim-core", "version": "9.2.1202", "from": null, "action": "new", "binary": true, "slot": "0"},
            {"name": "app-admin/sudo", "version": "1.9.17_p2", "from": "1.9.17_p2", "action": "rebuild", "binary": false, "slot": "0"},
            {"name": "sys-libs/glibc", "version": "2.43", "from": "2.42-r1", "action": "update", "binary": true, "slot": "2.2"}
        ], "helper": 1}"#
            .replace('\n', " ");
        let list = parse_plan(&json).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].name, "app-editors/vim-core");
        assert_eq!(list[0].action, Action::New);
        assert!(list[0].binary);
        assert_eq!(list[1].action, Action::Rebuild);
        assert!(!list[1].binary);
        assert_eq!(list[2].from.as_deref(), Some("2.42-r1"));
        // Helper version 1 doesn't say why; that's fine.
        assert_eq!(list[1].why, Why::default());
    }

    #[test]
    fn reads_why_a_package_is_rebuilt() {
        let json = r#"{"ok": true, "merges": [
            {"name": "net-misc/curl", "version": "8.16.0", "from": "8.16.0", "action": "rebuild", "binary": true, "slot": "0",
             "why": {"use": ["+adns"], "libraries": []}},
            {"name": "sys-devel/gettext", "version": "0.23.1", "from": "0.23.1", "action": "rebuild", "binary": false, "slot": "0",
             "why": {"use": [], "libraries": ["dev-libs/libunistring"]}}
        ], "helper": 2}"#
            .replace('\n', " ");
        let list = parse_plan(&json).unwrap();
        assert_eq!(list[0].why.short(), "USE +adns");
        assert_eq!(list[1].why.short(), "libunistring changed");
    }

    #[test]
    fn falls_back_when_the_helper_cant_help() {
        assert!(parse_plan(
            r#"{"ok": false, "reason": "portage couldn't work out a plan", "helper": 1}"#
        )
        .is_none());
        assert!(parse_plan("Traceback (most recent call last):").is_none());
        assert!(parse_plan("").is_none());
        // An action this bunny doesn't know: don't guess.
        assert!(parse_plan(r#"{"ok": true, "merges": [{"name": "a/b", "version": "1", "from": null, "action": "teleport", "binary": true}]}"#).is_none());
    }

    #[test]
    fn reads_what_depclean_would_remove() {
        let json = r#"{"ok": true, "removals": [
            {"name": "app-text/tree", "version": "2.2.1", "slot": "0", "needed_by": []},
            {"name": "acct-user/nullmail", "version": "0-r2", "slot": "0", "needed_by": ["mail-mta/nullmailer"]},
            {"name": "mail-mta/nullmailer", "version": "2.2-r2", "slot": "0", "needed_by": []},
            {"name": "dev-lang/python", "version": "3.12.12_p1", "slot": "3.12", "needed_by": []}
        ], "helper": 2}"#
            .replace('\n', " ");
        let list = parse_depclean(&json).unwrap();
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].cpv(), "app-text/tree-2.2.1");
        assert_eq!(list[1].needed_by, ["mail-mta/nullmailer"]);
        assert_eq!(list[3].cpv(), "dev-lang/python-3.12.12_p1");

        // Nothing to remove is an answer too.
        let none = parse_depclean(r#"{"ok": true, "removals": [], "helper": 2}"#).unwrap();
        assert!(none.is_empty());
        // `needed_by` is optional.
        let plain = parse_depclean(
            r#"{"ok": true, "removals": [{"name": "a/b", "version": "1"}], "helper": 2}"#,
        )
        .unwrap();
        assert!(plain[0].needed_by.is_empty());
    }

    #[test]
    fn depclean_falls_back_when_the_helper_cant_help() {
        for bad in [
            r#"{"ok": false, "reason": "portage couldn't work out what to remove", "helper": 2}"#,
            // An older helper that doesn't know the command.
            r#"{"ok": false, "reason": "unknown command: depclean", "helper": 1}"#,
            // ok, but no list: don't take that as "nothing to remove".
            r#"{"ok": true, "helper": 2}"#,
            // Something that isn't a package.
            r#"{"ok": true, "removals": [{"name": "tree", "version": "2.2.1"}]}"#,
            r#"{"ok": true, "removals": [{"name": "a/b", "version": "1 --ask"}]}"#,
            "Traceback (most recent call last):",
            "",
        ] {
            assert!(parse_depclean(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn reads_why_there_is_no_plan() {
        let json = r#"{"ok": false, "reason": "portage couldn't work out a plan", "problems": [
            {"kind": "keywords", "name": "dev-qt/qtbase", "version": "6.10.1", "keyword": "~amd64", "required_by": ["gui-apps/quickshell"]},
            {"kind": "masked", "name": "www-client/oldbrowser", "atom": "www-client/oldbrowser", "reasons": ["package.mask"], "comment": "Unmaintained.", "required_by": []},
            {"kind": "use", "name": "net-libs/gnutls", "version": "3.8.13", "changes": {"pkcs11": true, "tools": true}, "required_by": ["app-crypt/swtpm"]},
            {"kind": "slot-conflict", "name": "a/b"}
        ], "helper": 3}"#
            .replace('\n', " ");
        let PlanAnswer::Refused(problems) = parse_plan_answer(&json) else {
            panic!("not a refusal");
        };
        // The kind this bunny doesn't know yet is left to emerge's text.
        assert_eq!(problems.len(), 3);
        assert_eq!(
            problems[0],
            Problem::Keywords {
                name: "dev-qt/qtbase".into(),
                version: "6.10.1".into(),
                keyword: "~amd64".into(),
                required_by: vec!["gui-apps/quickshell".into()],
            }
        );
        assert!(
            matches!(&problems[1], Problem::Masked { comment: Some(c), .. } if c == "Unmaintained.")
        );
        let Problem::Use { changes, .. } = &problems[2] else {
            panic!()
        };
        assert_eq!(changes.get("pkcs11"), Some(&true));
    }

    #[test]
    fn odd_problems_are_left_out_not_trusted() {
        for bad in [
            r#"{"kind": "keywords", "name": "qtbase", "version": "1", "keyword": "~amd64"}"#,
            r#"{"kind": "keywords", "name": "a/b", "version": "1", "keyword": "amd64; rm -rf /"}"#,
            r#"{"kind": "masked", "name": "a/b", "reasons": []}"#,
            r#"{"kind": "use", "name": "a/b", "version": "1", "changes": {}}"#,
            r#"{"kind": "use", "name": "a/b", "version": "1", "changes": {"x\"]\nfoo": true}}"#,
            r#"{"kind": "use", "name": "a/b"}"#,
        ] {
            let json = format!(r#"{{"ok": false, "problems": [{bad}], "helper": 3}}"#);
            assert_eq!(
                parse_plan_answer(&json),
                PlanAnswer::Refused(vec![]),
                "{bad}"
            );
        }
    }

    #[test]
    fn an_older_helper_or_no_helper() {
        // Helper 2: no problems listed. Still a refusal; emerge explains.
        assert_eq!(
            parse_plan_answer(
                r#"{"ok": false, "reason": "portage couldn't work out a plan", "helper": 2}"#
            ),
            PlanAnswer::Refused(vec![])
        );
        assert_eq!(parse_plan_answer(""), PlanAnswer::Unavailable);
        assert_eq!(
            parse_plan_answer("Traceback (most recent call last):"),
            PlanAnswer::Unavailable
        );
    }

    /// `problems()` against a stand-in for Portage's depgraph, shaped like
    /// Portage 3.0's (the real one is only checked on Gentoo). Checks the
    /// script's own logic: the keyword it picks, the chain, the USE map, and
    /// that a dependency with an unmasked version isn't called masked.
    #[test]
    fn problems_from_a_stand_in_depgraph() {
        const STAND_IN: &str = r##"
import sys, types, json
portage = types.ModuleType("portage")
MASKS = {"www-client/oldbrowser-52.0": ["package.mask"], "a/half-1": ["package.mask"], "a/half-2": []}
portage.getmaskingstatus = lambda cpv, settings=None, portdb=None: MASKS[cpv]
def getmaskingreason(cpv, settings=None, portdb=None, return_location=False):
    text = "# Jane Dev (2026-10-01)\n# Unmaintained.\n# Removal soon.\n"
    return (text, "/var/db/repos/gentoo/profiles/package.mask") if return_location else text
portage.getmaskingreason = getmaskingreason
sys.modules["portage"] = portage
class Pkg:
    def __init__(self, cp, version, repo="gentoo"):
        self.cp, self.version, self.repo = cp, version, repo
        self.cpv = cp + "-" + version
class Arg:  # a command-line argument or set: not a package
    pass
class Atom(str):
    cp = property(lambda self: self.split("[")[0])
    without_use = property(lambda self: Atom(self.split("[")[0]))
qt = Pkg("dev-qt/qtbase", "6.10.1")
live = Pkg("dev-libs/openssl", "9999")
gnutls = Pkg("net-libs/gnutls", "3.8.13")
shell = Pkg("gui-apps/quickshell", "0.2.1", "guru")
wm = Pkg("gui-wm/hyprland", "0.52")
PARENTS = {id(qt): [Arg(), shell], id(shell): [wm], id(wm): [Arg()], id(gnutls): [Pkg("app-crypt/swtpm", "0.10.2")]}
class Digraph:
    def parent_nodes(self, node):
        return PARENTS.get(id(node), [])
class Dyn:
    digraph = Digraph()
    _needed_unstable_keywords = {qt, live}
    _needed_p_mask_changes = set()
    _needed_use_config_changes = {gnutls: (frozenset(["pkcs11", "tools"]), {"tools": True, "pkcs11": True, "static": False})}
    _unsatisfied_deps_for_display = [
        (("/", Atom("www-client/oldbrowser")), {}),
        (("/", Atom("a/half[x]")), {}),
        (("/", Atom("a/missing")), {}),
    ]
class Graph:
    _dynamic_config = Dyn()
class PortDb:
    def aux_get(self, cpv, keys, myrepo=None):
        return [{"dev-qt/qtbase-6.10.1": "~amd64 ~arm64", "dev-libs/openssl-9999": ""}[cpv]]
    def xmatch(self, how, atom):
        return {"www-client/oldbrowser": ["www-client/oldbrowser-52.0"], "a/half": ["a/half-1", "a/half-2"]}.get(str(atom), [])
settings = {"EROOT": "/", "ARCH": "amd64"}
trees = {"/": {"porttree": types.SimpleNamespace(dbapi=PortDb())}}
print(json.dumps(problems(Graph(), settings, trees)))
"##;
        // The script's own definitions, without running its command line.
        let script = SCRIPT.replace("if __name__ == \"__main__\":", "if False:");
        let code = format!("{script}\n{STAND_IN}");
        let Ok(out) = std::process::Command::new("python3")
            .args(["-c", &code])
            .output()
        else {
            eprintln!("python3 not available; skipped");
            return;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "{text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let json = format!(r#"{{"ok": false, "problems": {}}}"#, text.trim());
        let PlanAnswer::Refused(found) = parse_plan_answer(&json) else {
            panic!("{text}");
        };
        assert_eq!(
            found[0],
            Problem::Keywords {
                name: "dev-libs/openssl".into(),
                version: "9999".into(),
                keyword: "**".into(),
                required_by: vec![],
            }
        );
        assert_eq!(
            found[1],
            Problem::Keywords {
                name: "dev-qt/qtbase".into(),
                version: "6.10.1".into(),
                keyword: "~amd64".into(),
                required_by: vec!["gui-apps/quickshell".into(), "gui-wm/hyprland".into()],
            }
        );
        let Problem::Use {
            changes,
            required_by,
            ..
        } = &found[2]
        else {
            panic!("{found:#?}")
        };
        assert_eq!(changes.get("static"), Some(&false));
        assert_eq!(required_by, &["app-crypt/swtpm"]);
        assert_eq!(
            found[3],
            Problem::Masked {
                name: "www-client/oldbrowser".into(),
                reasons: vec!["package.mask".into()],
                comment: Some("Unmaintained. Removal soon.".into()),
                file: Some("/var/db/repos/gentoo/profiles/package.mask".into()),
                atom: Some("www-client/oldbrowser".into()),
                required_by: vec![],
            }
        );
        // a/half has an unmasked version; a/missing has none at all: both
        // are left to emerge's text.
        assert_eq!(found.len(), 4, "{found:#?}");
    }

    /// emerge's message when a licence isn't accepted, shaped like the one
    /// from the Saturday evening test (`bunny add media-sound/spotify`; see
    /// the fixtures' README).
    const LICENSE_MESSAGE: &str = include_str!("../tests/fixtures/license-spotify.txt");

    #[test]
    fn reads_the_licences_emerge_wants() {
        let script = SCRIPT.replace("if __name__ == \"__main__\":", "if False:");
        let code = format!(
            "{script}\nimport sys\nprint(json.dumps(_license_changes(sys.stdin.read())))\n"
        );
        let Ok(mut child) = std::process::Command::new("python3")
            .args(["-c", &code])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
        else {
            eprintln!("python3 not available; skipped");
            return;
        };
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(LICENSE_MESSAGE.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let found: serde_json::Value = serde_json::from_str(text.trim()).expect(&text);
        assert_eq!(
            found,
            serde_json::json!([
                ["media-sound/spotify", ["Spotify"], null],
                ["media-libs/widevine", ["widevine"], "media-sound/spotify"]
            ])
        );
    }

    /// The whole `resolve` round trip, against a stand-in for emerge that
    /// refuses until the licence is in the scratch copy's package.license.
    #[test]
    fn the_resolver_accepts_licences_and_tries_again() {
        if std::process::Command::new("python3")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("python3 not available; skipped");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let message = dir.path().join("message.txt");
        std::fs::write(&message, LICENSE_MESSAGE).unwrap();
        let emerge = bin.join("emerge");
        std::fs::write(
            &emerge,
            format!(
                "#!/bin/sh\n\
                 f=\"$PORTAGE_CONFIGROOT/etc/portage/package.license/zzz-bunny-resolve\"\n\
                 if grep -qx 'media-sound/spotify Spotify' \"$f\" && grep -qx 'media-libs/widevine widevine' \"$f\"; then\n\
                 \x20 echo 'Total: 2 packages'; exit 0\n\
                 fi\n\
                 cat '{}'; exit 1\n",
                message.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&emerge, std::fs::Permissions::from_mode(0o755)).unwrap();
        // The system's own settings: a package.license that's a single file.
        let root = dir.path().join("root");
        std::fs::create_dir_all(root.join("etc/portage")).unwrap();
        std::fs::write(
            root.join("etc/portage/package.license"),
            "x11-misc/mine MIT\n",
        )
        .unwrap();

        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = std::process::Command::new("python3")
            .args(["-c", SCRIPT, "resolve", "media-sound/spotify", "@world"])
            .env("PATH", path)
            .env("PORTAGE_CONFIGROOT", &root)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let r = parse_resolve(&text)
            .unwrap_or_else(|| panic!("{text}{}", String::from_utf8_lossy(&out.stderr)));
        assert!(r.resolved, "{r:?}");
        assert_eq!(r.licenses["media-sound/spotify"], ["Spotify"]);
        assert_eq!(r.licenses["media-libs/widevine"], ["widevine"]);
        assert_eq!(
            r.why["media-sound/spotify"],
            "licence not accepted by default, needed by what you asked for"
        );
        assert_eq!(
            r.why["media-libs/widevine"],
            "licence not accepted by default, needed by media-sound/spotify"
        );
        assert!(r.use_flags.is_empty() && r.keywords.is_empty());
        // Nothing on the system changed.
        assert_eq!(
            std::fs::read_to_string(root.join("etc/portage/package.license")).unwrap(),
            "x11-misc/mine MIT\n"
        );
    }

    #[test]
    fn resolver_reads_a_single_required_flag() {
        // From the lab on the test machine (November 28): nwg-displays
        // supports only Python 3.13, which isn't the default.
        const OUT: &str = r#"!!! The ebuild selected to satisfy "gui-apps/nwg-displays" has unmet requirements.
- gui-apps/nwg-displays-0.3.28::guru USE="" ABI_X86="(64)" PYTHON_TARGETS="-python3_13"

  The following REQUIRED_USE flag constraints are unsatisfied:
    python_targets_python3_13

  The above constraints are a subset of the following complete expression:
    any-of ( python_targets_python3_13 )

!!! The ebuild selected to satisfy "x/both" has unmet requirements.
- x/both-1::gentoo USE=""

  The following REQUIRED_USE flag constraints are unsatisfied:
    any-of ( wayland X )

!!! The ebuild selected to satisfy "media-gfx/swayimg" has unmet requirements.
- media-gfx/swayimg-5.7::guru USE="X wayland" ABI_X86="(64)" LUA_SINGLE_TARGET="-lua5-3 -lua5-4 -luajit"

  The following REQUIRED_USE flag constraints are unsatisfied:
    exactly-one-of ( lua_single_target_luajit lua_single_target_lua5-3 lua_single_target_lua5-4 )

"#;
        let script = SCRIPT.replace("if __name__ == \"__main__\":", "if False:");
        let code = format!(
            "{script}\nimport json, sys\nprint(json.dumps(_required_use(sys.stdin.read())))\n\
             print(json.dumps(_plain_flags(['X', 'PYTHON_TARGETS:', 'python3_13', '-python3_14'])))\n"
        );
        let Ok(mut child) = std::process::Command::new("python3")
            .args(["-c", &code])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
        else {
            eprintln!("python3 not available; skipped");
            return;
        };
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(OUT.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let mut lines = text.lines();
        assert_eq!(
            lines.next().unwrap_or(""),
            r#"[["gui-apps/nwg-displays", ["python_targets_python3_13"]], ["x/both", ["wayland", "X"]], ["media-gfx/swayimg", ["lua_single_target_luajit", "lua_single_target_lua5-3", "lua_single_target_lua5-4"]]]"#
        );
        // How emerge writes group flags in its USE changes.
        assert_eq!(
            lines.next().unwrap_or(""),
            r#"["X", "python_targets_python3_13", "-python_targets_python3_14"]"#
        );
    }

    #[test]
    fn stuck_message_is_the_problem_not_the_ignored_list() {
        // The G16 (November 28): the end of emerge's message was only the
        // list of ignored prebuilt packages and the news note.
        const OUT: &str = r#"These are the packages that would be merged, in order:

Calculating dependencies ... done!

!!! Multiple package instances within a single package slot have been pulled
!!! into the dependency graph, resulting in a slot conflict:

media-video/ffmpeg:0

  (media-video/ffmpeg-8.1.3-r1:0/60::gentoo, ebuild scheduled for merge) USE="opus" pulled in by
    media-video/ffmpeg required by (media-video/mpv-0.40:0/2::gentoo, binary scheduled for merge)

!!! The following binary packages have been ignored due to non matching USE:

    =media-video/pipewire-1.6.9 -elogind systemd
    =net-misc/freerdp-3.32.1 gstreamer server

NOTE: The --binpkg-respect-use=n option will prevent emerge
      from ignoring these binary packages if possible.
      Using --binpkg-respect-use=y will silence this warning.

The following license changes are necessary to proceed:
 (see "package.license" in the portage(5) man page for more details)
>=media-sound/spotify-1.3.4 Spotify

 * IMPORTANT: 1 news items need reading for repository 'gentoo'.
 * Use eselect news read to view new items.
"#;
        let script = SCRIPT.replace("if __name__ == \"__main__\":", "if False:");
        let code = format!("{script}\nimport sys\nprint(_problem_part(sys.stdin.read()))\n");
        let Ok(mut child) = std::process::Command::new("python3")
            .args(["-c", &code])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
        else {
            eprintln!("python3 not available; skipped");
            return;
        };
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(OUT.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.starts_with("!!! Multiple package instances"), "{text}");
        assert!(text.contains("pulled in by"), "{text}");
        assert!(
            text.contains(">=media-sound/spotify-1.3.4 Spotify"),
            "{text}"
        );
        assert!(!text.contains("=media-video/pipewire"), "{text}");
        assert!(!text.contains("--binpkg-respect-use"), "{text}");
        assert!(!text.contains("news items"), "{text}");
    }

    /// Runs the helper's `_problem_part` on `out`; None without python3.
    fn problem_part(out: &str) -> Option<String> {
        let script = SCRIPT.replace("if __name__ == \"__main__\":", "if False:");
        let code = format!("{script}\nimport sys\nprint(_problem_part(sys.stdin.read()))\n");
        let mut child = std::process::Command::new("python3")
            .args(["-c", &code])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .ok()?;
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(out.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    #[test]
    fn a_skipped_update_is_not_the_stuck_message() {
        // The G16 install: a skipped libclc update came before the real
        // problem, and was shown as why emerge stopped.
        const OUT: &str = r#"WARNING: One or more updates/rebuilds have been skipped due to a dependency conflict:

llvm-runtimes/libclc:0

  (llvm-runtimes/libclc-23.1.6:0/0::gentoo, ebuild scheduled for merge) USE="spirv" conflicts with
    =llvm-runtimes/libclc-22* required by (dev-util/mesa_clc-26.2.7-1:0/0::gentoo, binary scheduled for merge)
    ^                     ^^^

The following license changes are necessary to proceed:
 (see "package.license" in the portage(5) man page for more details)
>=media-sound/spotify-1.3.4 Spotify
"#;
        let Some(text) = problem_part(OUT) else {
            eprintln!("python3 not available; skipped");
            return;
        };
        assert!(text.starts_with("The following license changes"), "{text}");
        assert!(!text.contains("libclc"), "{text}");
    }

    #[test]
    fn the_script_is_valid_python() {
        let ok = std::process::Command::new("python3")
            .args(["-c", "import ast, sys; ast.parse(sys.stdin.read())"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write;
                child.stdin.take().unwrap().write_all(SCRIPT.as_bytes())?;
                child.wait()
            });
        match ok {
            Ok(status) => assert!(status.success(), "bunny-portage.py has a syntax error"),
            Err(_) => eprintln!("python3 not available; skipped"),
        }
    }

    #[test]
    fn says_so_without_portage() {
        // Outside Gentoo the helper must still answer in JSON, not crash.
        let Ok(out) = std::process::Command::new("python3")
            .args(["-c", SCRIPT, "plan"])
            .output()
        else {
            return;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        if std::path::Path::new("/usr/lib/portage").exists() {
            return; // a real Gentoo: the canary covers it
        }
        assert!(text.contains("\"ok\": false"), "{text}");
        assert!(parse_plan(&text).is_none());

        let Ok(out) = std::process::Command::new("python3")
            .args(["-c", SCRIPT, "depclean"])
            .output()
        else {
            return;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("\"ok\": false"), "{text}");
        assert!(parse_depclean(&text).is_none());
    }
}

/// `category/name` from an atom as emerge prints it
/// (`>=media-libs/freetype-2.13.3-r1::gentoo` → `media-libs/freetype`).
fn atom_cp(atom: &str) -> Option<String> {
    let atom = atom.trim_start_matches(['>', '<', '=', '~', '!']);
    let atom = atom.split("::").next().unwrap_or(atom);
    let atom = atom.split(':').next().unwrap_or(atom);
    let (cat, rest) = atom.split_once('/')?;
    // The version starts at the first "-" followed by a digit.
    let name = rest
        .char_indices()
        .find(|&(i, c)| c == '-' && rest[i + 1..].starts_with(|d: char| d.is_ascii_digit()))
        .map_or(rest, |(i, _)| &rest[..i]);
    (!cat.is_empty() && !name.is_empty()).then(|| format!("{cat}/{name}"))
}

/// The USE changes emerge itself asks for in `output` (both of its forms:
/// the "The following USE changes are necessary" list and "(Change USE:
/// …)" lines), as a [`Resolution`] bunny can offer. For when the helper
/// found nothing more but emerge, running the whole switch, still wants
/// flags (December 5: `bunny add www-client/firefox-bin` in a fresh system
/// needed freetype, libglvnd, libpulse and cairo after the first round).
/// Suggestions that break a package's own flag rules are left out.
pub fn use_resolution_from(output: &str) -> Option<Resolution> {
    let mut r = Resolution {
        resolved: true,
        ..Default::default()
    };
    let mut add = |atom: &str, flags: &[&str], needed_by: Option<String>| {
        let Some(cp) = atom_cp(atom) else { return };
        for f in flags {
            let f = f.trim_end_matches(',');
            let (name, on) = match f.strip_prefix('-') {
                Some(n) => (n, false),
                None => (f.trim_start_matches('+'), true),
            };
            if name.is_empty() || name.contains(['(', ')', '"']) {
                continue;
            }
            r.use_flags
                .entry(cp.clone())
                .or_default()
                .insert(name.to_string(), on);
        }
        r.why.entry(cp).or_insert_with(|| {
            format!(
                "needed by {}",
                needed_by.unwrap_or_else(|| "what you asked for".into())
            )
        });
    };
    let lines: Vec<&str> = output.lines().collect();
    let mut in_list = false;
    let mut needed_by = None;
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t.contains("this change violates") {
            continue;
        }
        if t.starts_with("The following USE changes are necessary") {
            in_list = true;
            needed_by = None;
            continue;
        }
        if in_list {
            if t.is_empty() && needed_by.is_some() {
                in_list = false;
                continue;
            }
            if let Some(rest) = t.strip_prefix("# required by ") {
                needed_by.get_or_insert_with(|| {
                    rest.split_whitespace()
                        .next()
                        .and_then(atom_cp)
                        .unwrap_or_else(|| rest.to_string())
                });
                continue;
            }
            let mut words = t.split_whitespace();
            if let Some(atom) = words.next().filter(|a| a.contains('/')) {
                let flags: Vec<&str> = words.collect();
                add(atom, &flags, needed_by.take());
                continue;
            }
        }
        if let Some(start) = t.find("(Change USE:") {
            let atom = t.trim_start_matches(['-', ' ']).split_whitespace().next();
            let inside = t[start + "(Change USE:".len()..]
                .trim_end()
                .trim_end_matches(')');
            let flags: Vec<&str> = inside.split_whitespace().collect();
            let by = lines[i..]
                .iter()
                .find_map(|l| l.split("(dependency required by \"").nth(1))
                .and_then(|rest| atom_cp(rest.split('"').next().unwrap_or(rest)));
            if let Some(atom) = atom {
                add(atom, &flags, by);
            }
        }
    }
    (!r.use_flags.is_empty()).then_some(r)
}

#[cfg(test)]
mod use_resolution_tests {
    use super::*;

    #[test]
    fn atoms_become_category_and_name() {
        assert_eq!(
            atom_cp(">=media-libs/freetype-2.13.3-r1::gentoo").as_deref(),
            Some("media-libs/freetype")
        );
        assert_eq!(
            atom_cp("x11-libs/cairo-1.18.4").as_deref(),
            Some("x11-libs/cairo")
        );
        assert_eq!(
            atom_cp("www-client/firefox-bin").as_deref(),
            Some("www-client/firefox-bin")
        );
        assert_eq!(
            atom_cp("dev-lang/python-3.13.5:3.13").as_deref(),
            Some("dev-lang/python")
        );
        assert_eq!(atom_cp("nothing"), None);
    }

    #[test]
    fn the_second_round_of_firefox_bin_is_offered() {
        // Shaped like emerge's message in the VM on December 5.
        let out = "\
!!! The ebuild selected to satisfy \"www-client/firefox-bin\" has unmet requirements.

The following USE changes are necessary to proceed:
 (see \"package.use\" in the portage(5) man page for more details)
# required by media-libs/harfbuzz-11.2.1::gentoo[truetype]
# required by www-client/firefox-bin-145.0::gentoo
>=media-libs/freetype-2.13.3 harfbuzz
# required by x11-libs/gtk+-3.24.49::gentoo[X]
>=media-libs/libglvnd-1.7.0 X
>=x11-libs/cairo-1.18.4 X

  - media-libs/libpulse-17.0::gentoo (Change USE: +X)
    (dependency required by \"www-client/firefox-bin-145.0::gentoo\" [ebuild])
";
        let r = use_resolution_from(out).unwrap();
        let flags = |cp: &str| r.use_flags[cp].clone().into_iter().collect::<Vec<_>>();
        assert_eq!(
            flags("media-libs/freetype"),
            [("harfbuzz".to_string(), true)]
        );
        assert_eq!(flags("media-libs/libglvnd"), [("X".to_string(), true)]);
        assert_eq!(flags("x11-libs/cairo"), [("X".to_string(), true)]);
        assert_eq!(flags("media-libs/libpulse"), [("X".to_string(), true)]);
        assert_eq!(
            r.why["media-libs/freetype"],
            "needed by media-libs/harfbuzz"
        );
        assert_eq!(
            r.why["media-libs/libpulse"],
            "needed by www-client/firefox-bin"
        );
        assert!(r.resolved);
    }

    #[test]
    fn nothing_to_offer_without_use_changes() {
        assert_eq!(
            use_resolution_from("emerge: there are no ebuilds to satisfy \"foo\".\n"),
            None
        );
        let broken = "  - a/b-1 (Change USE: -X, this change violates use flag constraints defined by a/b-1: 'X? ( wayland )')\n";
        assert_eq!(use_resolution_from(broken), None);
    }
}
