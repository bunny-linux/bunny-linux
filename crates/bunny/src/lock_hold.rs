//! When `bunny.lock` holds back something a switch needs.
//!
//! The lock pins every package to the version installed: one Portage mask
//! line each, "nothing newer than this" ([`crate::lock::render_pins`]). A
//! package you add can need something newer than that, most often a newer
//! *slot* of a package you already have: Firefox picks LLVM 23 by itself
//! (its `llvm_slot_23` flag) while the system has lld 22, and every lld 23
//! is "newer than 22.1.3", so it's masked. emerge then says all of them are
//! masked and names bunny's pin file (December 16, the G16).
//!
//! bunny recognises that ([`find`]) and offers the choice ([`choices`]):
//!
//! - keep what you have: the package that wants the newer slot is told to
//!   use the one installed (`llvm_slot_22`, `-llvm_slot_23`), written to
//!   bunny.toml like the resolver's settings;
//! - or let the newer one in for this switch only ([`LetIn`]): the pin for
//!   that package covers only the slot you have, so the new slot installs
//!   beside it, and the lock records both afterwards. Everything else stays
//!   pinned.
//!
//! When the lock holds back several packages, they're one list with one
//! question ([`Question`]).
//!
//! The same works for any `*_slot_*` or `*_single_target_*` choice (a
//! Python or Lua version), since those flags name the slot they pick.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use crate::explain::base_name;
use crate::import::strip_version;

/// The file name of bunny's pin file, as emerge prints it before the
/// comment of a mask that came from there.
pub const PIN_FILE_NAME: &str = "zz-bunny-lock";

/// One package the lock holds back.
#[derive(Debug, Clone, PartialEq)]
pub struct Hold {
    /// `llvm-core/lld`
    pub package: String,
    /// The slot that's wanted, when emerge's atom names one (`23`).
    pub wanted_slot: Option<String>,
    /// The package that needs it, nearest first (`www-client/firefox`).
    pub needed_by: Option<String>,
}

/// Every package in emerge's text that bunny's pin file holds back. Each
/// package once.
pub fn find(output: &str) -> Vec<Hold> {
    let output = crate::explain::strip_ansi(output);
    let lines: Vec<&str> = output.lines().map(str::trim_end).collect();
    let mut found = all_masked(&lines);
    found.extend(to_unmask(&lines));
    let mut seen = BTreeSet::new();
    found.retain(|h| seen.insert(h.package.clone()));
    found
}

/// What emerge says normally: "All ebuilds that could satisfy … have been
/// masked". It stops at the first package, so this is usually one.
fn all_masked(lines: &[&str]) -> Vec<Hold> {
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("!!! All ebuilds that could satisfy \"") else {
            continue;
        };
        let atom = rest.split('"').next().unwrap_or(rest);
        let block: Vec<&str> = lines[i + 1..]
            .iter()
            .copied()
            .take_while(|l| {
                !l.starts_with("For more information") && !l.starts_with("!!! All ebuilds")
            })
            .collect();
        if !block.iter().any(|l| is_pin_file_line(l)) {
            continue;
        }
        let needed_by = block.iter().find_map(|l| {
            let quoted = l.trim().strip_prefix("(dependency required by \"")?;
            let atom = quoted.split('"').next()?;
            (!atom.starts_with('@')).then(|| base_name(atom))
        });
        found.push(Hold {
            package: base_name(atom),
            wanted_slot: slot_of(atom),
            needed_by,
        });
    }
    found
}

/// What emerge says to bunny's resolver, which asks it for suggestions: a
/// list of packages to unmask, each below comments with what needs it and
/// the file that masks it.
fn to_unmask(lines: &[&str]) -> Vec<Hold> {
    let section = lines
        .iter()
        .skip_while(|l| !l.starts_with("The following mask changes are necessary"))
        .skip(2); // the heading and "(see "package.unmask" …)"
    let mut found = Vec::new();
    let mut by_bunny = false;
    let mut needed_by = None;
    for line in section {
        if let Some(comment) = line.strip_prefix("# ") {
            by_bunny |= is_pin_file_line(comment);
            if let (None, Some(needer)) = (&needed_by, comment.strip_prefix("required by ")) {
                // "(argument)": what you asked for, not a package that needs it.
                let asked = needer.starts_with('@') || needer.ends_with("(argument)");
                needed_by = (!asked).then(|| base_name(needer));
            }
        } else if let Some(versioned) = line.strip_prefix('=') {
            if by_bunny {
                found.push(Hold {
                    package: base_name(versioned),
                    wanted_slot: listed_slot(lines, versioned),
                    needed_by: needed_by.take(),
                });
            }
            by_bunny = false;
            needed_by = None;
        } else {
            break; // an empty line ends the list
        }
    }
    found
}

/// The slot of `versioned` in emerge's install list, which names it unless
/// it's 0: `[ebuild  NS  #] llvm-core/lld-23.1.2:23/23.1::gentoo`.
fn listed_slot(lines: &[&str], versioned: &str) -> Option<String> {
    lines
        .iter()
        .filter(|l| l.starts_with('['))
        .flat_map(|l| l.split_whitespace())
        .find(|word| {
            word.strip_prefix(versioned)
                .is_some_and(|rest| rest.starts_with(':'))
        })
        .and_then(slot_of)
}

/// emerge's "/etc/portage/package.mask/zz-bunny-lock:" line, which comes
/// right before the comment of the mask that applies.
pub fn is_pin_file_line(line: &str) -> bool {
    line.trim()
        .strip_suffix(':')
        .is_some_and(|path| path.ends_with(&format!("/{PIN_FILE_NAME}")))
}

/// `llvm-core/lld:23` → `23`; `>=dev-lang/python-3.14:3.14/3.14[ssl]` →
/// `3.14`; no slot (or `:*`, `:=`) → None.
pub fn slot_of(atom: &str) -> Option<String> {
    let atom = atom.trim().trim_matches('"');
    let atom = atom.split('[').next().unwrap_or(atom);
    let atom = atom.split("::").next().unwrap_or(atom);
    let (_, slot) = atom.split_once(':')?;
    let slot = slot.split('/').next().unwrap_or(slot);
    let slot = slot.trim_end_matches(['=', '*']);
    (!slot.is_empty()).then(|| slot.to_string())
}

/// Each installed slot of `package` under `root`: (slot, version).
pub fn installed(root: &Path, package: &str) -> Vec<(String, String)> {
    let Some((category, _)) = package.split_once('/') else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let dir = root.join("var/db/pkg").join(category);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let pf = entry.file_name().to_string_lossy().into_owned();
        if pf.starts_with('-') {
            continue;
        }
        let full = format!("{category}/{pf}");
        if strip_version(&full) != Some(package) {
            continue;
        }
        let version = full[package.len() + 1..].to_string();
        let slot = std::fs::read_to_string(entry.path().join("SLOT"))
            .map(|s| s.trim().split('/').next().unwrap_or("0").to_string())
            .unwrap_or_else(|_| "0".to_string());
        found.push((slot, version));
    }
    found.sort();
    found
}

/// A package let past the lock for one switch.
#[derive(Debug, Clone, PartialEq)]
pub struct LetIn {
    /// `llvm-core/lld`
    pub package: String,
    /// The slot that stays pinned: the one installed. The new slot comes in
    /// beside it. None: the package's pin is left out for this switch (the
    /// newer version is in the slot you have, or bunny can't tell).
    pub keep_slot: Option<String>,
}

/// Staying on the slot you have: the flags to set on the package that
/// wants the newer one.
#[derive(Debug, Clone, PartialEq)]
pub struct Keep {
    /// `www-client/firefox`
    pub package: String,
    /// `llvm_slot_22`: the slot you have.
    pub on: String,
    /// `llvm_slot_23`: the slot it picked.
    pub off: String,
}

/// What bunny can offer for one hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Choices {
    pub hold: Hold,
    /// The one slot installed now and its version, when there's exactly one.
    pub have: Option<(String, String)>,
    /// Staying on the slot you have, when the package that wants the newer
    /// one has a flag for each.
    pub keep: Option<Keep>,
    /// Letting it in for this switch.
    pub let_in: LetIn,
}

/// Works out the choices for `hold` from the system at `root`: what's
/// installed, and the flags of the package that wants the newer slot (from
/// the repositories' metadata cache).
pub fn choices(root: &Path, hold: &Hold) -> Choices {
    let installed = installed(root, &hold.package);
    let have = match installed.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    };
    let other_slot = match (&have, &hold.wanted_slot) {
        (Some((have, _)), Some(wanted)) if have != wanted => Some(have.clone()),
        _ => None,
    };
    let keep = match (&other_slot, &hold.wanted_slot, &hold.needed_by) {
        (Some(have), Some(wanted), Some(needer)) => crate::use_check::package_flags(root, needer)
            .and_then(|flags| {
                slot_flags(&flags, wanted, have).map(|(on, off)| Keep {
                    package: needer.clone(),
                    on,
                    off,
                })
            }),
        _ => None,
    };
    Choices {
        hold: hold.clone(),
        have,
        keep,
        let_in: LetIn {
            package: hold.package.clone(),
            keep_slot: other_slot,
        },
    }
}

/// The flag that picks slot `have` and the one that picks `wanted`, among
/// a package's `*_slot_*` and `*_single_target_*` flags: `llvm_slot_22` and
/// `llvm_slot_23`, or `python_single_target_python3_13` and `…3_14`.
pub fn slot_flags(flags: &BTreeSet<String>, wanted: &str, have: &str) -> Option<(String, String)> {
    for sep in ['_', '-'] {
        let wanted_part = wanted.replace('.', &sep.to_string());
        let have_part = have.replace('.', &sep.to_string());
        for flag in flags {
            if !(flag.contains("_slot_") || flag.contains("_single_target_")) {
                continue;
            }
            let Some(stem) = flag.strip_suffix(&wanted_part) else {
                continue;
            };
            // `llvm_slot_23` ends in "23", but so would `foo_slot_123`.
            if stem.is_empty() || stem.ends_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let other = format!("{stem}{have_part}");
            if flags.contains(&other) {
                return Some((other, flag.clone()));
            }
        }
    }
    None
}

/// `www-client/firefox` → `firefox`
fn short(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

impl Choices {
    /// "lld 23" when the slot is known, otherwise "a newer lld".
    fn wanted(&self) -> String {
        match &self.hold.wanted_slot {
            Some(slot) => format!("{} {slot}", short(&self.hold.package)),
            None => format!("a newer {}", short(&self.hold.package)),
        }
    }

    fn let_in_option(&self) -> String {
        let name = short(&self.hold.package);
        match (&self.let_in.keep_slot, &self.hold.wanted_slot) {
            (Some(have), Some(_)) => format!(
                "Let {} in for this switch, beside {name} {have}. Only {name} is let \
                 through;\n       everything else stays as bunny.lock says, and the lock \
                 then records both.",
                self.wanted()
            ),
            _ => format!(
                "Let {name} move to a newer version for this switch. Only {name} is let \
                 through;\n       everything else stays as bunny.lock says, and the lock \
                 then records the new version."
            ),
        }
    }

    /// What happened, in plain words (before the question).
    fn render(&self) -> String {
        let name = short(&self.hold.package);
        let mut out = match &self.hold.needed_by {
            Some(needer) => format!(
                "✗ bunny.lock is holding back {}, which {} needs.\n",
                self.wanted(),
                short(needer)
            ),
            None => format!("✗ bunny.lock is holding back {}.\n", self.wanted()),
        };
        let _ = match &self.have {
            Some((slot, version)) => writeln!(
                out,
                "  bunny.lock keeps every package at the version you have: {name} {version} \
                 (slot {slot}).\n  \
                 Anything newer counts as an update, and updates wait for `bunny update`."
            ),
            None => writeln!(
                out,
                "  bunny.lock keeps every package at the version you have. Anything newer\n  \
                 counts as an update, and updates wait for `bunny update`."
            ),
        };
        if let Some(keep) = &self.keep {
            let _ = writeln!(
                out,
                "  {} picked the newer one by itself, with its USE flag {}.",
                short(&keep.package),
                keep.off
            );
        }
        out
    }
}

/// USE flags to write, per package: flag → on.
pub type Flags = BTreeMap<String, BTreeMap<String, bool>>;

/// Everything the lock holds back for one switch, asked about once.
pub struct Question(pub Vec<Choices>);

impl Question {
    pub fn new(root: &Path, holds: &[Hold]) -> Self {
        Self(holds.iter().map(|h| choices(root, h)).collect())
    }

    /// What happened, in plain words (before the question).
    pub fn render(&self) -> String {
        if let [one] = self.0.as_slice() {
            return one.render();
        }
        let mut out = format!("✗ bunny.lock is holding back {} packages:\n", self.0.len());
        for c in &self.0 {
            let _ = write!(out, "    {}", c.wanted());
            if let Some(needer) = &c.hold.needed_by {
                let _ = write!(out, ", which {} needs", short(needer));
            }
            if let Some((_, version)) = &c.have {
                let _ = write!(out, " (you have {version})");
            }
            out.push('\n');
        }
        out.push_str(
            "  bunny.lock keeps every package at the version you have. Anything newer\n  \
             counts as an update, and updates wait for `bunny update`.\n",
        );
        out
    }

    /// The flags that keep the slots you have, where there are any.
    pub fn keep(&self) -> Flags {
        let mut flags = Flags::new();
        for k in self.0.iter().filter_map(|c| c.keep.as_ref()) {
            let package = flags.entry(k.package.clone()).or_default();
            package.insert(k.on.clone(), true);
            package.insert(k.off.clone(), false);
        }
        flags
    }

    /// [`Question::keep`] as lines for bunny.toml.
    fn keep_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for (package, flags) in self.keep() {
            let on = flags
                .iter()
                .filter(|f| *f.1)
                .map(|f| format!("\"{}\"", f.0));
            let off = flags
                .iter()
                .filter(|f| !*f.1)
                .map(|f| format!("\"-{}\"", f.0));
            let all: Vec<String> = on.chain(off).collect();
            lines.push(format!("[pkg.\"{package}\"]"));
            lines.push(format!("use = [{}]", all.join(", ")));
        }
        lines
    }

    /// The options to choose from, in order.
    pub fn options(&self) -> Vec<(Pick, String)> {
        let mut options = Vec::new();
        if let Some(keep) = self.keep_option() {
            let lines: String = self
                .keep_lines()
                .iter()
                .map(|l| format!("\n       {l}"))
                .collect();
            options.push((Pick::Keep, format!("{keep} Adds to bunny.toml:{lines}")));
        }
        let let_in = match self.0.as_slice() {
            [one] => one.let_in_option(),
            all => format!(
                "Let all {} in for this switch. Only these are let through; everything\n       \
                 else stays as bunny.lock says, and the lock then records the new versions.",
                all.len()
            ),
        };
        options.push((Pick::LetIn, let_in));
        options.push((Pick::Stop, "Stop here. Nothing is changed.".to_string()));
        options
    }

    fn keep_option(&self) -> Option<String> {
        // "lld 22": what stays.
        let kept: Vec<String> = self
            .0
            .iter()
            .filter(|c| c.keep.is_some())
            .filter_map(|c| Some(format!("{} {}", short(&c.hold.package), c.have.as_ref()?.0)))
            .collect();
        match (self.0.as_slice(), kept.len()) {
            (_, 0) => None,
            ([one], _) => one.keep.as_ref().map(|k| {
                format!(
                    "Keep {}: {} uses the one you have.",
                    kept[0],
                    short(&k.package)
                )
            }),
            (all, n) if n == all.len() => Some(format!("Keep {}.", kept.join(", "))),
            _ => Some(format!(
                "Keep {}. If something is still held back then, bunny asks again.",
                kept.join(", ")
            )),
        }
    }

    /// What to do when bunny can't ask (`--yes`).
    pub fn without_asking(&self) -> String {
        let mut out =
            String::from("  bunny didn't ask, because of --yes. Nothing was changed. Either:\n");
        let lines = self.keep_lines();
        if !lines.is_empty() {
            let _ = writeln!(
                out,
                "  - keep the version you have: add this to bunny.toml and run it again:"
            );
            for line in lines {
                let _ = writeln!(out, "      {line}");
            }
        }
        let wanted = match self.0.as_slice() {
            [one] => one.wanted(),
            _ => "them".to_string(),
        };
        let _ = writeln!(
            out,
            "  - run the same command without --yes, and choose to let {wanted} in, or\n  \
             - update everything on purpose: `bunny update`."
        );
        out
    }
}

/// One of the answers to "what would you like to do?".
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick {
    Keep,
    LetIn,
    Stop,
}

/// The menu as shown, numbered from 1.
pub fn render_options(options: &[(Pick, String)]) -> String {
    let mut out = String::from("\n  What would you like to do?\n");
    for (i, (_, text)) in options.iter().enumerate() {
        let _ = writeln!(out, "    {}) {text}", i + 1);
    }
    out
}

/// Which option Enter picks: keeping what you have when that's offered
/// (nothing new comes in), otherwise stopping.
pub fn default_pick(options: &[(Pick, String)]) -> usize {
    match options.first() {
        Some((Pick::Keep, _)) => 0,
        _ => options.len().saturating_sub(1),
    }
}

/// The answer to a numbered question: Enter means `default`. None for
/// anything that isn't one of the numbers (asked again).
pub fn parse_pick(answer: &str, count: usize, default: usize) -> Option<usize> {
    let answer = answer.trim();
    if answer.is_empty() {
        return Some(default);
    }
    match answer.parse::<usize>() {
        Ok(n) if (1..=count).contains(&n) => Some(n - 1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What emerge printed on the G16 (December 16), shortened.
    const FIREFOX_LLD: &str = "\
Calculating dependencies... done!

!!! All ebuilds that could satisfy \"llvm-core/lld:23\" have been masked.
!!! One of the following masked packages is required to complete your request:
- llvm-core/lld-23.1.2::gentoo (masked by: package.mask)
/etc/portage/package.mask/zz-bunny-lock:
# Managed by bunny: keeps packages at the versions in bunny.lock.
# Run `bunny update` to move to newer versions on purpose.

- llvm-core/lld-23.1.1::gentoo (masked by: package.mask)

(dependency required by \"www-client/firefox-146.0.1::gentoo\" [ebuild])
(dependency required by \"@selected\" [set])
(dependency required by \"@world\" [argument])

For more information, see the MASKED PACKAGES section in the emerge manpage
or refer to the Gentoo Handbook.
";

    /// Gentoo's own mask, not bunny's.
    const GENTOO_MASK: &str = "\
!!! All ebuilds that could satisfy \"dev-lang/foo\" have been masked.
!!! One of the following masked packages is required to complete your request:
- dev-lang/foo-1.0::gentoo (masked by: package.mask)
/var/db/repos/gentoo/profiles/package.mask:
# Someone <someone@example.org> (2026-11-01)
# Broken, removal in 30 days.

(dependency required by \"@selected\" [set])
For more information, see the MASKED PACKAGES section in the emerge manpage
";

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// lld 22 installed; Firefox in the tree with a flag per LLVM slot.
    fn g16() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "var/db/pkg/llvm-core/lld-22.1.3/SLOT",
            "22/22.1\n",
        );
        write(
            root.path(),
            "var/db/pkg/llvm-core/clang-22.1.3/SLOT",
            "22/22.1\n",
        );
        write(
            root.path(),
            "var/db/pkg/llvm-core/clang-23.1.2/SLOT",
            "23/23.1\n",
        );
        write(
            root.path(),
            "var/db/repos/gentoo/metadata/md5-cache/www-client/firefox-146.0.1",
            "EAPI=8\nIUSE=+X pgo wayland llvm_slot_21 llvm_slot_22 +llvm_slot_23\n",
        );
        root
    }

    #[test]
    fn finds_a_slot_the_lock_holds_back() {
        assert_eq!(
            find(FIREFOX_LLD),
            vec![Hold {
                package: "llvm-core/lld".into(),
                wanted_slot: Some("23".into()),
                needed_by: Some("www-client/firefox".into()),
            }]
        );
    }

    #[test]
    fn gentoos_own_mask_isnt_the_lock() {
        assert!(find(GENTOO_MASK).is_empty());
        // Both in one message: only bunny's counts.
        assert_eq!(find(&format!("{GENTOO_MASK}\n{FIREFOX_LLD}")).len(), 1);
    }

    /// What emerge 3.0.78 told the resolver (January 1), with stand-in
    /// packages: one from a newer slot, one newer in its slot, one that
    /// Gentoo masks itself, and one you asked for.
    const TO_UNMASK: &str = "\
[ebuild  NS   #] bunny-test/slotty-2:2::gentoo [1:1::gentoo] 0 KiB
[ebuild     U #] bunny-test/two-3::gentoo [1::gentoo] 0 KiB
[ebuild  N    ~] bunny-test/newest-1::gentoo  0 KiB

The following mask changes are necessary to proceed:
 (see \"package.unmask\" in the portage(5) man page for more details)
# required by bunny-test/newest-1::gentoo
# required by @selected
# required by @world (argument)
# /tmp/bunny-resolve-x/etc/portage/package.mask/zz-bunny-lock:
# Managed by bunny: keeps packages at the versions in bunny.lock.
# Run `bunny update` to move to newer versions on purpose.
=bunny-test/slotty-2
# required by @selected
# /var/db/repos/gentoo/profiles/package.mask:
# Broken, removal in 30 days.
=bunny-test/broken-1
# required by bunny-test/newest-1::gentoo
# /tmp/bunny-resolve-x/etc/portage/package.mask/zz-bunny-lock:
# Managed by bunny: keeps packages at the versions in bunny.lock.
=bunny-test/two-3
# required by bunny-test/twoslots:new (argument)
# /tmp/bunny-resolve-x/etc/portage/package.mask/zz-bunny-lock:
# Managed by bunny: keeps packages at the versions in bunny.lock.
=bunny-test/twoslots-2

NOTE: The --autounmask-keep-masks option will prevent emerge
";

    #[test]
    fn finds_what_the_lock_holds_back_in_the_resolvers_message() {
        let hold = |package: &str, slot: Option<&str>| Hold {
            package: package.into(),
            wanted_slot: slot.map(String::from),
            needed_by: Some("bunny-test/newest".into()),
        };
        assert_eq!(
            find(TO_UNMASK),
            [
                hold("bunny-test/slotty", Some("2")),
                hold("bunny-test/two", None),
                Hold {
                    needed_by: None,
                    ..hold("bunny-test/twoslots", None)
                }
            ]
        );
    }

    #[test]
    fn reads_slots_from_atoms() {
        assert_eq!(slot_of("llvm-core/lld:23").as_deref(), Some("23"));
        assert_eq!(
            slot_of(">=dev-lang/python-3.14.2:3.14/3.14[ssl,sqlite]").as_deref(),
            Some("3.14")
        );
        assert_eq!(slot_of("llvm-core/clang:23=").as_deref(), Some("23"));
        assert_eq!(slot_of("llvm-core/lld:23::gentoo").as_deref(), Some("23"));
        assert_eq!(slot_of(">=dev-libs/foo-2.1"), None);
        assert_eq!(slot_of("dev-libs/foo:="), None);
        assert_eq!(slot_of("dev-libs/foo:*"), None);
    }

    #[test]
    fn a_dependency_with_no_slot_and_no_package_needing_it() {
        let text = FIREFOX_LLD
            .replace("llvm-core/lld:23", ">=llvm-core/lld-23")
            .replace(
                "(dependency required by \"www-client/firefox-146.0.1::gentoo\" [ebuild])\n",
                "",
            );
        assert_eq!(
            find(&text),
            vec![Hold {
                package: "llvm-core/lld".into(),
                wanted_slot: None,
                needed_by: None,
            }]
        );
    }

    #[test]
    fn finds_the_flags_for_each_slot() {
        let flags: BTreeSet<String> = ["llvm_slot_21", "llvm_slot_22", "llvm_slot_23", "pgo"]
            .map(String::from)
            .into();
        assert_eq!(
            slot_flags(&flags, "23", "22"),
            Some(("llvm_slot_22".into(), "llvm_slot_23".into()))
        );
        // Not offered when the package can't use the slot you have.
        assert_eq!(slot_flags(&flags, "23", "20"), None);

        let flags: BTreeSet<String> = [
            "python_single_target_python3_13",
            "python_single_target_python3_14",
        ]
        .map(String::from)
        .into();
        assert_eq!(
            slot_flags(&flags, "3.14", "3.13"),
            Some((
                "python_single_target_python3_13".into(),
                "python_single_target_python3_14".into()
            ))
        );

        let flags: BTreeSet<String> = ["lua_single_target_lua5-1", "lua_single_target_lua5-4"]
            .map(String::from)
            .into();
        assert_eq!(
            slot_flags(&flags, "5.4", "5.1"),
            Some((
                "lua_single_target_lua5-1".into(),
                "lua_single_target_lua5-4".into()
            ))
        );

        // Only slot-choosing flags, and whole numbers only.
        let flags: BTreeSet<String> = ["foo_123", "foo_22", "bar_slot_123", "bar_slot_22"]
            .map(String::from)
            .into();
        assert_eq!(slot_flags(&flags, "23", "22"), None);
    }

    #[test]
    fn offers_to_keep_the_slot_you_have_or_let_the_new_one_in() {
        let root = g16();
        let hold = &find(FIREFOX_LLD)[0];
        let c = choices(root.path(), hold);
        assert_eq!(c.have, Some(("22".into(), "22.1.3".into())));
        assert_eq!(
            c.keep,
            Some(Keep {
                package: "www-client/firefox".into(),
                on: "llvm_slot_22".into(),
                off: "llvm_slot_23".into(),
            })
        );
        assert_eq!(
            c.let_in,
            LetIn {
                package: "llvm-core/lld".into(),
                keep_slot: Some("22".into()),
            }
        );
        let text = c.render();
        assert!(
            text.starts_with("✗ bunny.lock is holding back lld 23, which firefox needs.\n"),
            "{text}"
        );
        assert!(text.contains("lld 22.1.3 (slot 22)"), "{text}");
        assert!(text.contains("with its USE flag llvm_slot_23"), "{text}");
        let question = Question(vec![c]);
        let options = question.options();
        assert_eq!(
            options.iter().map(|o| o.0).collect::<Vec<_>>(),
            vec![Pick::Keep, Pick::LetIn, Pick::Stop]
        );
        let menu = render_options(&options);
        assert!(
            menu.contains("1) Keep lld 22: firefox uses the one you have"),
            "{menu}"
        );
        assert!(
            menu.contains(
                "[pkg.\"www-client/firefox\"]\n       use = [\"llvm_slot_22\", \"-llvm_slot_23\"]"
            ),
            "{menu}"
        );
        assert!(
            menu.contains("2) Let lld 23 in for this switch, beside lld 22."),
            "{menu}"
        );
        assert!(menu.contains("3) Stop here."), "{menu}");
        assert_eq!(default_pick(&options), 0);
        let yes = question.without_asking();
        assert!(
            yes.contains("use = [\"llvm_slot_22\", \"-llvm_slot_23\"]"),
            "{yes}"
        );
        assert!(yes.contains("`bunny update`"), "{yes}");
    }

    #[test]
    fn without_a_flag_to_choose_only_letting_it_in_is_offered() {
        let root = g16();
        let hold = Hold {
            package: "llvm-core/lld".into(),
            wanted_slot: None,
            needed_by: Some("www-client/firefox".into()),
        };
        let c = choices(root.path(), &hold);
        assert_eq!(c.keep, None);
        // The newer version may be in the slot you have: no pin is kept.
        assert_eq!(c.let_in.keep_slot, None);
        let question = Question(vec![c]);
        let options = question.options();
        assert_eq!(
            options.iter().map(|o| o.0).collect::<Vec<_>>(),
            vec![Pick::LetIn, Pick::Stop]
        );
        // Enter doesn't let anything new in by itself.
        assert_eq!(default_pick(&options), 1);
        assert!(question
            .render()
            .starts_with("✗ bunny.lock is holding back a newer lld, which firefox needs."));
    }

    /// A hold on `package`, needed by Firefox.
    fn hold(package: &str, slot: Option<&str>) -> Hold {
        Hold {
            package: package.into(),
            wanted_slot: slot.map(String::from),
            needed_by: Some("www-client/firefox".into()),
        }
    }

    #[test]
    fn several_packages_are_one_list_and_one_question() {
        let root = g16();
        write(root.path(), "var/db/pkg/dev-libs/nss-3.120/SLOT", "0\n");
        write(root.path(), "var/db/pkg/dev-libs/nspr-4.38.2/SLOT", "0\n");
        let holds = [hold("dev-libs/nspr", None), hold("dev-libs/nss", None)];
        let question = Question::new(root.path(), &holds);
        assert_eq!(
            question.render(),
            "✗ bunny.lock is holding back 2 packages:\n    \
             a newer nspr, which firefox needs (you have 4.38.2)\n    \
             a newer nss, which firefox needs (you have 3.120)\n  \
             bunny.lock keeps every package at the version you have. Anything newer\n  \
             counts as an update, and updates wait for `bunny update`.\n"
        );
        let options = question.options();
        let menu = render_options(&options);
        assert!(menu.contains("1) Let all 2 in for this switch."), "{menu}");
        assert!(menu.contains("2) Stop here."), "{menu}");
        // Enter doesn't let anything new in by itself.
        assert_eq!(default_pick(&options), 1);
        let yes = question.without_asking();
        assert!(yes.contains("choose to let them in"), "{yes}");
    }

    #[test]
    fn what_can_stay_is_offered_even_when_the_rest_cant() {
        let root = g16();
        let holds = [
            hold("llvm-core/lld", Some("23")),
            hold("dev-libs/nss", None),
        ];
        let question = Question::new(root.path(), &holds);
        let options = question.options();
        assert_eq!(options[0].0, Pick::Keep);
        assert!(
            options[0].1.starts_with(
                "Keep lld 22. If something is still held back then, bunny asks again. \
                 Adds to bunny.toml:\n       [pkg.\"www-client/firefox\"]"
            ),
            "{}",
            options[0].1
        );
        assert_eq!(default_pick(&options), 0);
    }

    #[test]
    fn two_slots_installed_means_no_single_slot_to_keep() {
        let root = g16();
        let hold = Hold {
            package: "llvm-core/clang".into(),
            wanted_slot: Some("24".into()),
            needed_by: Some("www-client/firefox".into()),
        };
        let c = choices(root.path(), &hold);
        assert_eq!(c.have, None);
        assert_eq!(c.keep, None);
        assert_eq!(c.let_in.keep_slot, None);
    }

    #[test]
    fn reads_the_answer() {
        assert_eq!(parse_pick("", 3, 0), Some(0));
        assert_eq!(parse_pick("", 2, 1), Some(1));
        assert_eq!(parse_pick(" 2\n", 3, 0), Some(1));
        assert_eq!(parse_pick("3", 3, 0), Some(2));
        assert_eq!(parse_pick("4", 3, 0), None);
        assert_eq!(parse_pick("0", 3, 0), None);
        assert_eq!(parse_pick("yes", 3, 0), None);
    }
}
