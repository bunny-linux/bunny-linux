//! A package that would bring in systemd, which this system doesn't use.
//!
//! Bunny Linux starts with OpenRC. `sys-apps/systemd` can't be installed next
//! to what an OpenRC system starts with (sysvinit, and udev from
//! systemd-utils), so emerge answers with a list of blocked packages, and
//! often with a suggestion to turn `systemd` on for dbus as well. Following
//! that only leads to the next wall. The real cause is one flag, or one
//! package, and it's in emerge's "pulled in by" list.

use super::{base_name, short, Explanation, Severity};

const SYSTEMD: &str = "sys-apps/systemd";
/// systemd brings these along, so they're never the reason it comes in.
const COME_WITH_SYSTEMD: [&str; 2] = [
    "sys-apps/gentoo-systemd-integration",
    "sys-apps/systemd-initctl",
];

/// One explanation for each package that brings systemd in. Empty when
/// systemd isn't what blocks.
pub(super) fn explain(lines: &[&str]) -> Vec<Explanation> {
    if !lines.iter().any(|l| systemd_is_blocked(l)) {
        return Vec::new();
    }
    let suggested = suggested_for_systemd(lines);
    let needed_by: Vec<(String, bool)> = lines
        .iter()
        // "(sys-apps/systemd-257.9:0/0::gentoo, ebuild scheduled for merge)
        // pulled in by", then one indented line per package that needs it.
        .skip_while(|l| !(l.ends_with("pulled in by") && names_systemd(l.trim_start())))
        .skip(1)
        .take_while(|l| !l.is_empty())
        .filter_map(|l| needed_by(l))
        // emerge wanted dbus's flag only because systemd was coming in.
        .filter(|(package, _)| !suggested.contains(package))
        .filter(|(package, _)| !COME_WITH_SYSTEMD.contains(&package.as_str()))
        .collect();
    // A flag is something to turn off, so that comes first. emerge doesn't
    // say which of the others only came along with systemd.
    let any_flag = needed_by.iter().any(|(_, by_flag)| *by_flag);
    needed_by
        .into_iter()
        .filter(|(_, by_flag)| *by_flag == any_flag)
        .map(|(package, by_flag)| explanation(&package, by_flag))
        .collect()
}

/// `[blocks B      ] sys-apps/sysvinit ("sys-apps/sysvinit" is soft blocking
/// sys-apps/systemd-257.9)`, or the other way round. A small `b` is a block
/// emerge can solve by itself.
fn systemd_is_blocked(line: &str) -> bool {
    line.starts_with("[blocks B") && line.split([' ', ',']).any(names_systemd)
}

/// Whether this starts with an atom of systemd itself (not systemd-utils).
fn names_systemd(text: &str) -> bool {
    let atom = text.trim_start_matches(['(', '"']).trim_end_matches(')');
    base_name(atom.split(',').next().unwrap_or(atom)) == SYSTEMD
}

/// The package in one "pulled in by" line that's about to be installed, and
/// whether its `systemd` flag is on:
/// `sys-apps/systemd:0= required by (app-misc/tmux-3.5a:0/0::gentoo, ebuild
/// scheduled for merge) USE="systemd -selinux"`.
fn needed_by(line: &str) -> Option<(String, bool)> {
    let (_, needs_it) = line.split_once("required by (")?;
    let (package, rest) = needs_it.split_once(',')?;
    // One that's already installed (virtual/udev) works without systemd.
    let (state, rest) = rest.split_once(')')?;
    if !state.contains("scheduled for merge") {
        return None;
    }
    let flags = rest.split('"').nth(1).unwrap_or("");
    let by_flag = flags.split_whitespace().any(|f| f == "systemd");
    Some((base_name(package), by_flag))
}

/// The packages emerge wants to change because of systemd: the line under
/// `# required by sys-apps/systemd-257.9::gentoo` and its other comments.
fn suggested_for_systemd(lines: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line
            .strip_prefix("# required by ")
            .is_some_and(names_systemd)
        {
            let change = lines[i..].iter().find(|l| !l.starts_with('#'));
            found.extend(
                change
                    .and_then(|l| l.split_whitespace().next())
                    .map(base_name),
            );
        }
    }
    found
}

fn explanation(package: &str, by_flag: bool) -> Explanation {
    let name = short(package);
    if by_flag {
        return Explanation::new(
            Severity::Problem,
            format!("{name}'s USE flag `systemd` needs systemd, which this system doesn't use."),
        )
        .detail("Bunny Linux starts with OpenRC, and the two can't be installed together.")
        .detail(format!("The flag is optional: {name} installs without it."))
        .fix(format!(
            "take \"systemd\" out of `use` in your bunny.toml: under {package}\n\
             or under [build]. If it's in neither, turn it off:\n\
             [pkg.\"{package}\"]\n\
             use = [\"-systemd\"]"
        ));
    }
    Explanation::new(
        Severity::Problem,
        format!("{name} needs systemd, which this system doesn't use."),
    )
    .detail("Bunny Linux starts with OpenRC, and the two can't be installed together.")
    .fix(format!(
        "leave {package} (or the package that brings it in)\n\
         out of your bunny.toml. Another program may do the same job:\n\
         bunny search <what it does>"
    ))
}

#[cfg(test)]
mod tests {
    use crate::explain::{explain, explain_with_problems};
    use crate::helper::Problem;

    /// emerge's own words (Portage 3.0.72), from a small stand-in repository
    /// with the real packages' dependencies on systemd.
    fn fixture(name: &str) -> String {
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn a_systemd_flag_is_the_only_thing_said() {
        // emerge suggests `systemd` for dbus too: that's the wrong way.
        let found = explain(&fixture("systemd-flag.txt"));
        assert_eq!(found.len(), 1, "{found:#?}");
        let said = found[0].render();
        assert!(said.starts_with("✗ tmux's USE flag `systemd` needs systemd,"));
        assert!(said.contains("[pkg.\"app-misc/tmux\"]"), "{said}");
        assert!(!said.contains("dbus"), "{said}");
        assert!(said.lines().all(|l| l.chars().count() <= 80), "{said}");
    }

    /// The message with one more package that needs systemd, first in line.
    fn also_needed_by(name: &str, package: &str) -> String {
        let more = format!(
            "    sys-apps/systemd required by ({package}:0/0::gentoo, binary \
             scheduled for merge) USE=\"\"\n    sys-apps/systemd"
        );
        let text = fixture(name);
        let list = text.find("pulled in by\n    sys-apps/systemd").unwrap();
        let (before, after) = text.split_at(list);
        format!(
            "{before}{}",
            after.replacen("    sys-apps/systemd", &more, 1)
        )
    }

    #[test]
    fn what_comes_with_systemd_is_not_the_reason() {
        // Both seen in the VM (December 30), one run each: emerge doesn't
        // always list them. The first is a prebuilt package's name, with its
        // build number after the version.
        for package in [
            "sys-apps/gentoo-systemd-integration-9-r2-2",
            "sys-apps/systemd-initctl-257-1",
        ] {
            for (name, reason) in [
                ("systemd-flag.txt", "tmux's USE flag"),
                ("systemd-needed.txt", "needs-systemd needs"),
            ] {
                let found = explain(&also_needed_by(name, package));
                assert_eq!(found.len(), 1, "{package}: {found:#?}");
                assert!(found[0].title.starts_with(reason), "{found:#?}");
            }
        }
    }

    #[test]
    fn a_flag_to_turn_off_comes_before_any_other_reason() {
        let found = explain(&also_needed_by("systemd-flag.txt", "app-misc/new-1"));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].title.starts_with("tmux's USE flag"));
    }

    #[test]
    fn a_flag_on_dbus_too_names_both() {
        // Someone who followed emerge's suggestion has it on both.
        let found = explain(&fixture("systemd-flag-dbus.txt"));
        let titles: Vec<&str> = found.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles.len(), 2, "{titles:?}");
        assert!(titles.iter().any(|t| t.starts_with("tmux's USE flag")));
        assert!(titles.iter().any(|t| t.starts_with("dbus's USE flag")));
    }

    #[test]
    fn a_package_that_only_works_with_systemd() {
        let found = explain(&fixture("systemd-needed.txt"));
        assert_eq!(found.len(), 1, "{found:#?}");
        let said = found[0].render();
        assert!(said.starts_with("✗ needs-systemd needs systemd, which"));
        assert!(!said.contains("USE flag"), "{said}");
        assert!(said.lines().all(|l| l.chars().count() <= 80), "{said}");
    }

    #[test]
    fn the_helpers_suggestion_for_dbus_is_left_out() {
        let dbus = Problem::Use {
            name: "sys-apps/dbus".into(),
            version: "1.16.2".into(),
            changes: [("systemd".to_string(), true)].into(),
            required_by: vec!["sys-apps/systemd".into()],
        };
        let found = explain_with_problems(&fixture("systemd-flag.txt"), &[dbus]);
        assert_eq!(found.len(), 1, "{found:#?}");
    }

    #[test]
    fn other_blocks_are_explained_as_before() {
        for name in ["blocker.txt", "slot-conflict.txt"] {
            let found = explain(&fixture(name));
            assert!(found.iter().all(|e| !e.title.contains("systemd")));
        }
        // systemd-utils is part of every Bunny system: not systemd itself.
        let text = "[blocks B      ] sys-fs/eudev (\"sys-fs/eudev\" is soft blocking \
                    sys-apps/systemd-utils-257.9)\n";
        assert_eq!(
            explain(text)[0].title,
            "systemd-utils and eudev can't be installed at the same time."
        );
    }
}
