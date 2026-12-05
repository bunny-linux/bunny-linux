//! Firewall rules a switch adds before turning ufw on, so turning it on
//! doesn't cut off something the config also asks for: SSH (the connection
//! you may be running the switch over) and KDE Connect.
//!
//! bunny doesn't manage ufw's rules otherwise. It only adds these when they
//! aren't there yet, and never removes a rule.

use std::collections::BTreeSet;
use std::path::Path;

/// ufw's service name (OpenRC).
pub const UFW: &str = "ufw";

/// KDE Connect's package; it talks to phones on ports 1714–1764.
pub const KDECONNECT: &str = "kde-misc/kdeconnect";

/// One `ufw` command to run, with what it's for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    /// The arguments after `ufw`.
    pub args: &'static [&'static str],
    /// The port as ufw saves it in `user.rules` (`22`, `1714:1764`).
    pub port: &'static str,
    /// What it allows, in a few words.
    pub what: &'static str,
    /// Why, for the plan.
    pub why: &'static str,
}

const SSH: Rule = Rule {
    args: &["allow", "ssh"],
    port: "22",
    what: "SSH",
    why: "sshd starts at boot here, and without this ufw would block it (and the \
          connection you may be using right now)",
};

const KDE_CONNECT: &[Rule] = &[
    Rule {
        args: &["allow", "1714:1764/udp"],
        port: "1714:1764",
        what: "KDE Connect (UDP 1714–1764)",
        why: "so your phone can find this computer",
    },
    Rule {
        args: &["allow", "1714:1764/tcp"],
        port: "1714:1764",
        what: "KDE Connect (TCP 1714–1764)",
        why: "so your phone can connect to it",
    },
];

/// What the system has and what the config asks for, as far as the
/// firewall cares.
pub struct Wanted<'a> {
    /// Services that start at boot now.
    pub enabled: &'a BTreeSet<String>,
    /// Services the config asks for.
    pub services: &'a BTreeSet<String>,
    /// Packages the config asks for.
    pub packages: &'a BTreeSet<String>,
    /// Packages this switch installs.
    pub adding: &'a [String],
}

/// The rules to add before ufw starts. Only when this switch turns ufw on
/// (for SSH) or turns on ufw or adds KDE Connect (for KDE Connect), and
/// only rules ufw doesn't have yet.
pub fn needed(root: &Path, w: &Wanted) -> Vec<Rule> {
    if !w.services.contains(UFW) {
        return Vec::new();
    }
    let turning_on = !w.enabled.contains(UFW);
    let mut rules = Vec::new();
    let sshd = w.enabled.contains("sshd") || w.services.contains("sshd");
    if turning_on && sshd && !has_port(root, "22") {
        rules.push(SSH);
    }
    let adding_kde = w.adding.iter().any(|p| p == KDECONNECT);
    if w.packages.contains(KDECONNECT) && (turning_on || adding_kde) && !has_port(root, "1714:1764")
    {
        rules.extend_from_slice(KDE_CONNECT);
    }
    rules
}

/// Whether ufw has saved this rule. `ufw allow` saves the rule first, then
/// applies it; before the ufw service has started (its kernel parts aren't
/// loaded yet), applying fails with "ERROR: problem running" although the
/// rule is saved and applies when ufw starts. So the switch checks the
/// saved rules rather than ufw's exit status.
pub fn saved(root: &Path, rule: &Rule) -> bool {
    has_port(root, rule.port)
}

/// Whether ufw already allows (or rate-limits) this port. ufw keeps the
/// rules you add in `/etc/ufw/user.rules` as `### tuple ### allow tcp 22
/// 0.0.0.0/0 any 0.0.0.0/0 in` lines. A file only root can read counts as
/// having it, so a plan run as yourself doesn't offer a rule that may be
/// there (the switch runs as root and sees the real file).
fn has_port(root: &Path, port: &str) -> bool {
    let text = match std::fs::read_to_string(root.join("etc/ufw/user.rules")) {
        Ok(text) => text,
        Err(e) => return e.kind() == std::io::ErrorKind::PermissionDenied,
    };
    text.lines().any(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        words.len() > 5
            && words[..3] == ["###", "tuple", "###"]
            && matches!(words[3], "allow" | "limit")
            && words[5] == port
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn allows_ssh_before_turning_ufw_on() {
        let root = tempfile::tempdir().unwrap();
        let enabled = set(&["sshd"]);
        let services = set(&["sshd", "ufw"]);
        let packages = set(&["net-firewall/ufw"]);
        let w = Wanted {
            enabled: &enabled,
            services: &services,
            packages: &packages,
            adding: &["net-firewall/ufw".into()],
        };
        assert_eq!(needed(root.path(), &w), [SSH]);

        // ufw already allows it: nothing to add.
        std::fs::create_dir_all(root.path().join("etc/ufw")).unwrap();
        std::fs::write(
            root.path().join("etc/ufw/user.rules"),
            "### RULES ###\n\n### tuple ### allow tcp 22 0.0.0.0/0 any 0.0.0.0/0 in\n",
        )
        .unwrap();
        assert!(needed(root.path(), &w).is_empty());
    }

    #[test]
    fn a_rule_ufw_saved_counts_even_if_applying_it_failed() {
        let root = tempfile::tempdir().unwrap();
        assert!(!saved(root.path(), &SSH));
        std::fs::create_dir_all(root.path().join("etc/ufw")).unwrap();
        std::fs::write(
            root.path().join("etc/ufw/user.rules"),
            "### tuple ### allow tcp 22 0.0.0.0/0 any 0.0.0.0/0 in\n",
        )
        .unwrap();
        assert!(saved(root.path(), &SSH));
        assert!(!saved(root.path(), &KDE_CONNECT[0]));
    }

    #[test]
    fn leaves_ufw_alone_when_its_already_on_or_not_wanted() {
        let root = tempfile::tempdir().unwrap();
        // Already on: you set it up yourself.
        let on = set(&["sshd", "ufw"]);
        let w = Wanted {
            enabled: &on,
            services: &on,
            packages: &set(&[]),
            adding: &[],
        };
        assert!(needed(root.path(), &w).is_empty());
        // No ufw in the config.
        let enabled = set(&["sshd"]);
        let w = Wanted {
            enabled: &enabled,
            services: &enabled,
            packages: &set(&[]),
            adding: &[],
        };
        assert!(needed(root.path(), &w).is_empty());
    }

    #[test]
    fn opens_kde_connects_ports_when_it_comes_in() {
        let root = tempfile::tempdir().unwrap();
        let on = set(&["ufw"]);
        let packages = set(&[KDECONNECT]);
        let w = Wanted {
            enabled: &on,
            services: &on,
            packages: &packages,
            adding: &[KDECONNECT.into()],
        };
        let rules = needed(root.path(), &w);
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].args, ["allow", "1714:1764/udp"]);
        // Already installed and ufw already on: not every switch.
        let w = Wanted { adding: &[], ..w };
        assert!(needed(root.path(), &w).is_empty());
    }

    #[test]
    fn no_rules_file_means_no_rules() {
        let root = tempfile::tempdir().unwrap();
        assert!(!has_port(root.path(), "22"));
        std::fs::create_dir_all(root.path().join("etc/ufw")).unwrap();
        assert!(!has_port(root.path(), "22"));
    }
}
