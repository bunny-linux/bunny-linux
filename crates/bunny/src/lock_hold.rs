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
//! The same works for any `*_slot_*` or `*_single_target_*` choice (a
//! Python or Lua version), since those flags name the slot they pick.

use std::collections::BTreeSet;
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

/// Every package in emerge's text whose versions are all masked, where the
/// mask comes from bunny's pin file. Each package once.
pub fn find(output: &str) -> Vec<Hold> {
    let output = crate::explain::strip_ansi(output);
    let lines: Vec<&str> = output.lines().map(str::trim_end).collect();
    let mut found: Vec<Hold> = Vec::new();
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
        let hold = Hold {
            package: base_name(atom),
            wanted_slot: slot_of(atom),
            needed_by,
        };
        if !found.iter().any(|h| h.package == hold.package) {
            found.push(hold);
        }
    }
    found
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

    /// What happened, in plain words (before the question).
    pub fn render(&self) -> String {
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

    /// The bunny.toml lines for staying on the slot you have.
    pub fn keep_snippet(&self) -> Option<String> {
        self.keep.as_ref().map(|k| {
            format!(
                "[pkg.\"{}\"]\nuse = [\"{}\", \"-{}\"]",
                k.package, k.on, k.off
            )
        })
    }

    /// The options to choose from, in order. The first is what Enter does.
    pub fn options(&self) -> Vec<(Pick, String)> {
        let name = short(&self.hold.package);
        let mut options = Vec::new();
        if let (Some(keep), Some((slot, _)), Some(snippet)) =
            (&self.keep, &self.have, self.keep_snippet())
        {
            let snippet: String = snippet.lines().map(|l| format!("\n       {l}")).collect();
            options.push((
                Pick::Keep,
                format!(
                    "Keep {name} {slot}: {} uses the one you have. Adds to bunny.toml:{snippet}",
                    short(&keep.package)
                ),
            ));
        }
        let let_in = match (&self.let_in.keep_slot, &self.hold.wanted_slot) {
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
        };
        options.push((Pick::LetIn, let_in));
        options.push((Pick::Stop, "Stop here. Nothing is changed.".to_string()));
        options
    }

    /// What to do when bunny can't ask (`--yes`).
    pub fn without_asking(&self) -> String {
        let mut out =
            String::from("  bunny didn't ask, because of --yes. Nothing was changed. Either:\n");
        if let Some(snippet) = self.keep_snippet() {
            let _ = writeln!(
                out,
                "  - keep the version you have: add this to bunny.toml and run it again:"
            );
            for line in snippet.lines() {
                let _ = writeln!(out, "      {line}");
            }
        }
        let _ = writeln!(
            out,
            "  - run the same command without --yes, and choose to let {} in, or\n  \
             - update everything on purpose: `bunny update`.",
            self.wanted()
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
        let options = c.options();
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
        let yes = c.without_asking();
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
        let options = c.options();
        assert_eq!(
            options.iter().map(|o| o.0).collect::<Vec<_>>(),
            vec![Pick::LetIn, Pick::Stop]
        );
        // Enter doesn't let anything new in by itself.
        assert_eq!(default_pick(&options), 1);
        assert!(c
            .render()
            .starts_with("✗ bunny.lock is holding back a newer lld, which firefox needs."));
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
