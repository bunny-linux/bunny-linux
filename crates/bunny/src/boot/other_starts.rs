//! `[boot] other_starts`: other ways to start this computer (Windows, the
//! Guide's Fortnite start) as entries in Limine's menu.
//!
//! ```toml
//! other_starts = { Fortnite = "Gentoo EAC" }
//! ```
//!
//! The name in the menu comes first, then the name of the firmware's own
//! start entry (the list `efibootmgr` shows). Picking one makes Limine tell
//! the firmware "that one next time" and restart (its `efi_boot_entry`
//! protocol). The other system then starts exactly as if it had been picked
//! in the firmware's menu, with nothing of ours in between. That matters for
//! Secure Boot and for anti-cheats, which look at everything that started
//! the computer; starting its files from Limine would put Limine in there.

use std::collections::BTreeMap;
use std::path::Path;

/// The name in the menu, and the firmware's name for that start.
pub type Starts = BTreeMap<String, String>;

pub const BEGIN: &str = "# BEGIN bunny: other starts ([boot] other_starts in bunny.toml)";
pub const END: &str = "# END bunny: other starts";
const ENTRY: &str = "    entry: ";

const EFIVARS: &str = "sys/firmware/efi/efivars";
/// The owner of the firmware's own variables (EFI_GLOBAL_VARIABLE).
const GLOBAL: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";

/// What a switch changes about the other starts.
#[derive(Debug, Default, PartialEq)]
pub struct Change {
    pub add: Starts,
    pub remove: Starts,
    /// In the config, but the firmware has no such start: left out of the
    /// menu, because picking it would only show an error.
    pub missing: Starts,
    /// The starts the firmware does have (to help fix `missing`).
    pub firmware: Vec<String>,
}

impl Change {
    /// Nothing to do. `missing` alone isn't something a switch can fix.
    pub fn is_empty(&self) -> bool {
        self.add.is_empty() && self.remove.is_empty()
    }
}

/// Compares the config with the menu bunny wrote.
pub fn change(config: &Starts, menu: &str, root: &Path) -> Change {
    let have = current(menu);
    let (wanted, missing) = possible(config, root);
    let not_in = |other: &Starts| {
        let other = other.clone();
        move |(title, name): &(&String, &String)| other.get(*title) != Some(*name)
    };
    let copy = |(title, name): (&String, &String)| (title.clone(), name.clone());
    Change {
        add: wanted.iter().filter(not_in(&have)).map(copy).collect(),
        remove: have.iter().filter(not_in(&wanted)).map(copy).collect(),
        missing,
        firmware: firmware_starts(root).unwrap_or_default(),
    }
}

/// Splits the config's starts into the ones the firmware has and the ones
/// it doesn't. Where the firmware can't be read, they all count as there.
pub fn possible(config: &Starts, root: &Path) -> (Starts, Starts) {
    let Some(firmware) = firmware_starts(root) else {
        return (config.clone(), Starts::new());
    };
    config
        .clone()
        .into_iter()
        // Limine compares the names the same way.
        .partition(|(_, name)| firmware.iter().any(|f| f.eq_ignore_ascii_case(name)))
}

/// The names of the firmware's start entries, in its own order. `None` when
/// they can't be read. Only entries in the order count: Limine looks for
/// them there.
fn firmware_starts(root: &Path) -> Option<Vec<String>> {
    // The first four bytes of each file are the variable's attributes.
    let read = |name: &str| -> Option<Vec<u8>> {
        let bytes = std::fs::read(root.join(EFIVARS).join(format!("{name}-{GLOBAL}"))).ok()?;
        Some(bytes.get(4..)?.to_vec())
    };
    let order = read("BootOrder")?;
    Some(
        order
            .as_chunks()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .filter_map(|number| start_name(&read(&format!("Boot{number:04X}"))?))
            .collect(),
    )
}

/// The name inside a firmware start entry: UTF-16 text that ends with a
/// zero, after its flags (4 bytes) and the length of its path (2 bytes).
fn start_name(entry: &[u8]) -> Option<String> {
    let text: Vec<u16> = entry
        .get(6..)?
        .as_chunks()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf16(&text).ok()
}

/// The block for Limine's menu; empty when there are none.
pub fn render(starts: &Starts) -> String {
    if starts.is_empty() {
        return String::new();
    }
    let mut out = format!("{BEGIN}\n");
    for (title, name) in starts {
        out.push_str(&format!(
            "\n/{title}\n    comment: Restarts the computer into \"{}\"\n    \
             protocol: efi_boot_entry\n{ENTRY}{name}\n",
            super::limine::ascii(name)
        ));
    }
    out.push_str(&format!("{END}\n"));
    out
}

/// The other starts in a menu bunny wrote.
pub fn current(menu: &str) -> Starts {
    let mut found = Starts::new();
    let mut title = None;
    for line in super::limine::block(menu, BEGIN, END).lines() {
        if let Some(t) = line.strip_prefix('/') {
            title = Some(t.to_string());
        } else if let Some(name) = line.strip_prefix(ENTRY) {
            if let Some(t) = title.take() {
                found.insert(t, name.to_string());
            }
        }
    }
    found
}

/// Why a start can't go in the menu as it's written, if it can't.
pub fn invalid(title: &str, name: &str) -> Option<String> {
    let odd = |text: &str| text.trim().is_empty() || text.trim() != text || text.contains('$');
    if odd(title)
        || title.starts_with(['/', '+'])
        || title.chars().any(|c| !c.is_ascii() || c.is_ascii_control())
    {
        return Some(format!(
            "\"{title}\" can't be a name in Limine's menu: use plain letters, digits and \
             spaces, and start with a letter or a digit"
        ));
    }
    if title.eq_ignore_ascii_case("Bunny Linux") {
        return Some("\"Bunny Linux\" is this system's own entry in the menu".into());
    }
    if odd(name) || name.chars().any(char::is_control) {
        return Some(format!(
            "\"{name}\" can't be the name of one of the firmware's starts"
        ));
    }
    None
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A computer whose firmware has these starts, in this order.
    pub(crate) fn firmware(root: &Path, names: &[&str]) {
        let dir = root.join(EFIVARS);
        std::fs::create_dir_all(&dir).unwrap();
        let mut order = vec![7, 0, 0, 0];
        for (i, name) in names.iter().enumerate() {
            order.extend_from_slice(&(i as u16).to_le_bytes());
            let mut entry = vec![7, 0, 0, 0, 1, 0, 0, 0, 4, 0];
            for unit in name.encode_utf16().chain([0]) {
                entry.extend_from_slice(&unit.to_le_bytes());
            }
            // The path after the name isn't text, and isn't read.
            entry.extend_from_slice(&[0x7f, 0xff, 4, 0]);
            std::fs::write(dir.join(format!("Boot{i:04X}-{GLOBAL}")), entry).unwrap();
        }
        std::fs::write(dir.join(format!("BootOrder-{GLOBAL}")), order).unwrap();
    }

    fn starts(list: &[(&str, &str)]) -> Starts {
        list.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn reads_the_firmwares_starts_in_order() {
        let r = tempfile::tempdir().unwrap();
        assert_eq!(firmware_starts(r.path()), None, "no firmware to read");
        firmware(r.path(), &["Bunny Linux", "Gentoo EAC"]);
        assert_eq!(
            firmware_starts(r.path()).unwrap(),
            ["Bunny Linux", "Gentoo EAC"]
        );
    }

    #[test]
    fn a_damaged_entry_is_left_out() {
        let r = tempfile::tempdir().unwrap();
        firmware(r.path(), &["Bunny Linux", "Broken", "Gentoo EAC"]);
        let broken = r.path().join(EFIVARS).join(format!("Boot0001-{GLOBAL}"));
        std::fs::write(broken, [7, 0]).unwrap();
        assert_eq!(
            firmware_starts(r.path()).unwrap(),
            ["Bunny Linux", "Gentoo EAC"]
        );
    }

    #[test]
    fn what_it_writes_it_reads_back() {
        let s = starts(&[
            ("Fortnite", "Gentoo EAC"),
            ("Windows", "Windows Boot Manager"),
        ]);
        let text = render(&s);
        assert!(
            text.contains(
                "\n/Fortnite\n    comment: Restarts the computer into \"Gentoo EAC\"\n    \
                 protocol: efi_boot_entry\n    entry: Gentoo EAC\n"
            ),
            "{text}"
        );
        assert_eq!(current(&format!("/Bunny Linux\n\n{text}")), s);
        assert_eq!(render(&Starts::new()), "");
        assert_eq!(current("/Bunny Linux\n"), Starts::new());
    }

    #[test]
    fn a_start_the_firmware_doesnt_have_stays_out_of_the_menu() {
        let r = tempfile::tempdir().unwrap();
        firmware(r.path(), &["Bunny Linux", "Gentoo EAC"]);
        let config = starts(&[
            ("Fortnite", "gentoo eac"),
            ("Windows", "Windows Boot Manager"),
        ]);
        let c = change(&config, "", r.path());
        assert_eq!(c.add, starts(&[("Fortnite", "gentoo eac")]));
        assert_eq!(c.missing, starts(&[("Windows", "Windows Boot Manager")]));
        assert_eq!(c.firmware, ["Bunny Linux", "Gentoo EAC"]);
        // Once it's written, a missing one alone isn't a change.
        let menu = render(&c.add);
        let again = change(&config, &menu, r.path());
        assert!(again.is_empty(), "{again:?}");
        assert_eq!(again.missing.len(), 1);
        // The firmware forgets it (a BIOS update): it leaves the menu.
        firmware(r.path(), &["Bunny Linux"]);
        std::fs::remove_file(r.path().join(EFIVARS).join(format!("Boot0001-{GLOBAL}"))).unwrap();
        assert_eq!(
            change(&config, &menu, r.path()).remove,
            starts(&[("Fortnite", "gentoo eac")])
        );
    }

    #[test]
    fn a_new_name_for_the_same_start_is_a_change() {
        let r = tempfile::tempdir().unwrap();
        let menu = render(&starts(&[("Games", "Gentoo EAC")]));
        let c = change(&starts(&[("Fortnite", "Gentoo EAC")]), &menu, r.path());
        assert_eq!(c.add, starts(&[("Fortnite", "Gentoo EAC")]));
        assert_eq!(c.remove, starts(&[("Games", "Gentoo EAC")]));
    }

    #[test]
    fn names_that_would_break_the_menu_are_refused() {
        for title in [
            "",
            " Games",
            "/Games",
            "+Games",
            "a\nb",
            "${X}",
            "Spiel…",
            "bunny linux",
        ] {
            assert!(invalid(title, "Gentoo EAC").is_some(), "{title:?}");
        }
        for name in ["", "a\nprotocol: linux", "${X}", "EAC "] {
            assert!(invalid("Games", name).is_some(), "{name:?}");
        }
        assert_eq!(invalid("Fortnite", "Gentoo EAC"), None);
        assert_eq!(invalid("Windows 11", "Windows Boot Manager"), None);
    }
}
