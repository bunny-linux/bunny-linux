//! Which user names `bunny install` accepts, and why it refuses the rest.
//!
//! Beyond the shape (lowercase letters, digits, `-` and `_`), a name that's
//! already a command or one of the system's own accounts or groups is
//! refused: an account called `sudo` makes `sudo reboot` look like it's
//! about you, and one called `wheel` or `audio` clashes with the group of
//! the same name (December 12, the installer accepted `sudo` on the G16).
//! Both installers use this: the graphical one shows bunny's answer.

/// Commands a user name could be mistaken for. Only the ones that act on
/// accounts, permissions or the whole system: a full list of commands would
/// refuse real names like `ed`.
const COMMANDS: &[&str] = &[
    "bunny", "doas", "emerge", "halt", "login", "passwd", "poweroff", "reboot", "shutdown", "su",
    "sudo", "sudoedit", "useradd", "userdel", "usermod",
];

/// The accounts and groups a Bunny Linux system has or commonly gets
/// (Gentoo's baselayout, then `acct-user`/`acct-group` packages the base
/// system and desktops pull in).
const SYSTEM_NAMES: &[&str] = &[
    "adm",
    "audio",
    "bin",
    "cdrom",
    "cdrw",
    "console",
    "cron",
    "daemon",
    "dialout",
    "disk",
    "floppy",
    "ftp",
    "games",
    "input",
    "kmem",
    "kvm",
    "lock",
    "lp",
    "mail",
    "man",
    "mem",
    "messagebus",
    "netdev",
    "news",
    "nobody",
    "nogroup",
    "nullmail",
    "operator",
    "pcap",
    "pipewire",
    "plugdev",
    "polkitd",
    "portage",
    "render",
    "root",
    "sddm",
    "seat",
    "sgx",
    "sshd",
    "sync",
    "sys",
    "tape",
    "tty",
    "usb",
    "users",
    "utmp",
    "uucp",
    "video",
    "wheel",
];

/// Why `name` can't be your user name, in plain words, or `None` if it can.
pub fn username_problem(name: &str) -> Option<String> {
    let mut chars = name.chars();
    let shape_ok = matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && name.len() <= 32;
    if !shape_ok {
        return Some(
            "Use lowercase letters, digits, - and _, starting with a letter (up to 32).".into(),
        );
    }
    if name == "root" {
        return Some(
            "`root` is the system's own administrator account, which every system already \
             has. Pick another name."
                .into(),
        );
    }
    if name == "wheel" {
        return Some(
            "`wheel` is the system group that's allowed to use doas and sudo, so it can't \
             also be your name. Pick another name."
                .into(),
        );
    }
    if COMMANDS.contains(&name) {
        let example = match name {
            "sudo" | "doas" | "su" => {
                format!(", so `{name} reboot` would look like it's about your account")
            }
            _ => ", so it would be easy to mix up with your account".into(),
        };
        return Some(format!(
            "`{name}` is the name of a command{example}. Pick another name."
        ));
    }
    if SYSTEM_NAMES.contains(&name) {
        return Some(format!(
            "`{name}` is already one of the system's own accounts or groups. Pick another name."
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_names_are_fine() {
        for name in ["you", "_build-1", "ed", "alex2", "git"] {
            assert_eq!(username_problem(name), None, "{name}");
        }
    }

    #[test]
    fn the_shape_is_checked_first() {
        for name in ["You", "1you", "a b", "", &"a".repeat(33)] {
            let problem = username_problem(name).unwrap();
            assert!(problem.starts_with("Use lowercase"), "{name}: {problem}");
        }
    }

    #[test]
    fn sudo_is_refused_and_says_why() {
        // Found December 12, reinstalling the G16: the installer took `sudo`.
        assert_eq!(
            username_problem("sudo").unwrap(),
            "`sudo` is the name of a command, so `sudo reboot` would look like it's \
             about your account. Pick another name."
        );
        assert!(username_problem("doas").unwrap().contains("`doas reboot`"));
        assert!(username_problem("bunny")
            .unwrap()
            .starts_with("`bunny` is the name of a command, so it would be easy"));
    }

    #[test]
    fn system_accounts_and_groups_are_refused() {
        assert!(username_problem("root").unwrap().contains("administrator"));
        assert!(username_problem("wheel").unwrap().contains("doas and sudo"));
        for name in ["audio", "video", "users", "portage", "nobody"] {
            let problem = username_problem(name).unwrap();
            assert!(
                problem.contains("system's own accounts or groups"),
                "{problem}"
            );
        }
    }
}
