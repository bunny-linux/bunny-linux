//! `bunny wifi`: join a Wi-Fi network without remembering iwctl or nmcli.
//!
//! Works with whichever manages Wi-Fi on this computer: NetworkManager when
//! it's running (through `nmcli`'s terse output), otherwise iwd (the live
//! USB and Bunny Linux's minimal install), through `iwctl`. With iwd, the
//! password is written to iwd's own file for the network
//! (`/var/lib/iwd/<name>.psk`, readable by root only) before connecting, so
//! it never appears on a command line; iwd remembers it from there.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::apply::Runner;

/// One network seen in a scan.
#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    pub name: String,
    pub secured: bool,
    /// Signal strength, 0 to 4 bars.
    pub bars: u8,
    /// This computer is connected to it now.
    pub connected: bool,
}

/// What looks after Wi-Fi here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Manager {
    NetworkManager,
    Iwd,
}

/// The computer's Wi-Fi devices (`wlan0`, `wlp2s0`…): network interfaces
/// with a `wireless` folder in sysfs.
pub fn devices(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(root.join("sys/class/net"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("wireless").exists() || e.path().join("phy80211").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

/// NetworkManager when it's running (it would fight iwd over the device),
/// otherwise iwd if iwctl is there.
pub fn manager(root: &Path) -> Option<Manager> {
    let has = |p: &str| root.join(p).exists();
    if has("run/NetworkManager/NetworkManager.pid") || has("run/NetworkManager.pid") {
        return Some(Manager::NetworkManager);
    }
    if has("usr/bin/iwctl") || has("bin/iwctl") {
        return Some(Manager::Iwd);
    }
    if has("usr/bin/nmcli") {
        return Some(Manager::NetworkManager);
    }
    None
}

/// Removes terminal colour codes (iwctl colours its tables).
fn plain(text: &str) -> String {
    crate::explain::strip_ansi(text)
}

/// Reads `iwctl station <dev> get-networks rssi-dbms`: a table under a
/// dashed line, `>` in front of the network it's connected to, the
/// security (`open`, `psk`, `8021x`) and the signal in hundredths of a dBm
/// (`-5400`). Names can have spaces, so each row is read from the right.
pub fn parse_iwctl(text: &str) -> Vec<Network> {
    let text = plain(text);
    let mut found: Vec<Network> = Vec::new();
    let mut in_table = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Network name") {
            in_table = true;
            continue;
        }
        if !in_table || trimmed.is_empty() || trimmed.starts_with('-') {
            continue;
        }
        let connected = trimmed.starts_with('>');
        let row = trimmed.trim_start_matches('>').trim();
        let mut words: Vec<&str> = row.split_whitespace().collect();
        if words.len() < 3 {
            continue;
        }
        let Ok(dbm100) = words.pop().unwrap_or_default().parse::<i32>() else {
            continue;
        };
        let security = words.pop().unwrap_or_default();
        // The name as written (inner spaces kept): everything before the
        // security column.
        let Some(end) = row.rfind(security) else {
            continue;
        };
        let name = row[..end].trim().to_string();
        if name.is_empty() {
            continue;
        }
        found.push(Network {
            name,
            secured: security != "open",
            bars: bars_from_dbm(dbm100 / 100),
            connected,
        });
    }
    tidy(found)
}

/// Reads `nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list`:
/// `:`-separated, with `\:` for a colon inside a name. Hidden networks
/// (no name) are left out.
pub fn parse_nmcli(text: &str) -> Vec<Network> {
    let mut found = Vec::new();
    for line in text.lines() {
        let fields = split_terse(line);
        if fields.len() < 4 || fields[1].is_empty() {
            continue;
        }
        let signal: u8 = fields[2].parse().unwrap_or(0);
        found.push(Network {
            name: fields[1].clone(),
            secured: !fields[3].is_empty() && fields[3] != "--",
            bars: match signal {
                0..=19 => 1,
                20..=44 => 2,
                45..=69 => 3,
                _ => 4,
            },
            connected: fields[0] == "*",
        });
    }
    tidy(found)
}

fn split_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    fields.last_mut().expect("one field").push(next);
                }
            }
            ':' => fields.push(String::new()),
            c => fields.last_mut().expect("one field").push(c),
        }
    }
    fields
}

/// One entry per name (the strongest), strongest first.
fn tidy(mut found: Vec<Network>) -> Vec<Network> {
    found.sort_by(|a, b| b.bars.cmp(&a.bars).then(b.connected.cmp(&a.connected)));
    let mut seen = std::collections::HashSet::new();
    found.retain(|n| seen.insert(n.name.clone()));
    found
}

fn bars_from_dbm(dbm: i32) -> u8 {
    match dbm {
        d if d >= -55 => 4,
        d if d >= -67 => 3,
        d if d >= -78 => 2,
        _ => 1,
    }
}

/// `▂▄▆█` with as many bars as the signal has (the rest as spaces, so the
/// column lines up).
pub fn bars(n: u8) -> String {
    ['▂', '▄', '▆', '█']
        .iter()
        .enumerate()
        .map(|(i, c)| if i < n as usize { *c } else { ' ' })
        .collect()
}

/// The bars on the plain Linux console: `███░`. Its fonts (bunny's, from
/// kbd's eurlatgr, and the kernel's own big one on a sharp screen) have
/// full and shaded blocks but not ▂ or ▆, which came out as `#▆#`.
pub fn console_bars(n: u8) -> String {
    (0..4).map(|i| if i < n { '█' } else { '░' }).collect()
}

/// Whether this is the plain Linux console (a live USB, a computer without
/// a desktop), not a graphical terminal or SSH from one.
pub(crate) fn on_console() -> bool {
    // Tests don't depend on the terminal running them (render_for takes it).
    !cfg!(test) && std::env::var("TERM").is_ok_and(|t| t == "linux")
}

/// The list as shown: `  1. Home-5G   ▂▄▆█  secured` (`███░` on the
/// plain console).
pub fn render(networks: &[Network]) -> String {
    render_for(networks, on_console())
}

fn render_for(networks: &[Network], console: bool) -> String {
    let width = networks
        .iter()
        .map(|n| n.name.chars().count())
        .max()
        .unwrap_or(0);
    let mut out = String::new();
    for (i, n) in networks.iter().enumerate() {
        let pad = width - n.name.chars().count();
        let line = format!(
            "  {:>2}. {}{}  {}  {}{}",
            i + 1,
            n.name,
            " ".repeat(pad),
            if console {
                console_bars(n.bars)
            } else {
                bars(n.bars)
            },
            if n.secured { "secured" } else { "open" },
            if n.connected { " (connected)" } else { "" }
        );
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// How many networks the list shows at first: the strongest ones. An
/// apartment building can have 30 or more; `m` shows the rest.
pub const SHOWN_FIRST: usize = 10;

/// The list as first shown (the strongest [`SHOWN_FIRST`], then "Type m for
/// more (32 networks)."), or all of it when `all` is true or there are no
/// more than that. Numbers are by strength over the whole list, so they
/// stay the same either way.
pub fn listing(networks: &[Network], all: bool) -> String {
    if all || networks.len() <= SHOWN_FIRST {
        return render(networks);
    }
    format!(
        "{}\n  Type m for more ({} networks).\n",
        render(&networks[..SHOWN_FIRST]),
        networks.len()
    )
}

/// What an answer to "Which one? [1]" means.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Choice {
    /// The network at this place in the list (0 is the strongest).
    Network(usize),
    /// Show the whole list.
    More,
    /// Neither: ask again.
    Unclear,
}

/// Reads an answer to "Which one? [1]": Enter is the first (the strongest);
/// a number picks that network, even one not shown yet; `m` shows the rest
/// while some are hidden; a name typed out works too.
pub fn choose(answer: &str, networks: &[Network], all_shown: bool) -> Choice {
    let answer = answer.trim();
    if answer.is_empty() {
        return if networks.is_empty() {
            Choice::Unclear
        } else {
            Choice::Network(0)
        };
    }
    if let Ok(n) = answer.parse::<usize>() {
        if (1..=networks.len()).contains(&n) {
            return Choice::Network(n - 1);
        }
    }
    if let Some(i) = networks.iter().position(|n| n.name == answer) {
        return Choice::Network(i);
    }
    if !all_shown && networks.len() > SHOWN_FIRST && answer.eq_ignore_ascii_case("m") {
        return Choice::More;
    }
    Choice::Unclear
}

/// Asked again after an answer that isn't a network.
pub fn ask_again(total: usize, all_shown: bool) -> String {
    if !all_shown && total > SHOWN_FIRST {
        format!("Type a number from 1 to {total}, m for more, or press Enter for 1: ")
    } else {
        format!("Type a number from 1 to {total} (or press Enter for 1): ")
    }
}

/// iwd's file for a network's password: the name itself when it's only
/// letters, digits, spaces, `-` and `_`, otherwise `=` and the name in hex
/// (iwd.network(5)).
pub fn iwd_file(root: &Path, name: &str) -> PathBuf {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'));
    let stem = if plain {
        name.to_string()
    } else {
        format!(
            "={}",
            name.bytes().map(|b| format!("{b:02x}")).collect::<String>()
        )
    };
    root.join("var/lib/iwd").join(format!("{stem}.psk"))
}

/// Writes the password where iwd looks for it, readable by root only.
/// Returns the file, so a failed connection can take it away again.
pub fn save_iwd_password(root: &Path, name: &str, password: &str) -> Result<PathBuf> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let path = iwd_file(root, name);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("Couldn't create {}", dir.display()))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&path)
        .with_context(|| format!("Couldn't write {}", path.display()))?;
    writeln!(file, "[Security]\nPassphrase={password}")?;
    Ok(path)
}

/// Scans and lists the networks `device` can see.
pub fn scan(runner: &mut dyn Runner, manager: Manager, device: &str) -> Result<Vec<Network>> {
    let s = |parts: &[&str]| parts.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    match manager {
        Manager::Iwd => {
            // The scan itself takes a few seconds and isn't waited for.
            let _ = runner.output(&s(&["iwctl", "station", device, "scan"]))?;
            std::thread::sleep(std::time::Duration::from_secs(if runner.dry() {
                0
            } else {
                4
            }));
            let out = runner
                .output(&s(&[
                    "iwctl",
                    "station",
                    device,
                    "get-networks",
                    "rssi-dbms",
                ]))?
                .unwrap_or_default();
            Ok(parse_iwctl(&out))
        }
        Manager::NetworkManager => {
            let out = runner
                .output(&s(&[
                    "nmcli",
                    "-t",
                    "-f",
                    "IN-USE,SSID,SIGNAL,SECURITY",
                    "device",
                    "wifi",
                    "list",
                    "ifname",
                    device,
                    "--rescan",
                    "yes",
                ]))?
                .unwrap_or_default();
            Ok(parse_nmcli(&out))
        }
    }
}

/// Whether iwd says `device` is connected (`State  connected` in
/// `iwctl station <dev> show`).
pub fn iwd_connected(show: &str) -> bool {
    plain(show).lines().any(|l| {
        let words: Vec<&str> = l.split_whitespace().collect();
        words.len() >= 2 && words[0] == "State" && words[1] == "connected"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const IWCTL: &str = "\
                               Available networks                             \n\
--------------------------------------------------------------------------------\n\
      Network name                      Security            Signal\n\
--------------------------------------------------------------------------------\n\
\x1b[0m  \x1b[1;90m> \x1b[0m  Home-5G                           psk                 -4800    \n\
      Café Wi-Fi                        open                -7100    \n\
      Neighbours                        psk                 -8600    \n\
      Home-5G                           psk                 -8000    \n";

    #[test]
    fn reads_iwctls_table() {
        let found = parse_iwctl(IWCTL);
        assert_eq!(
            found,
            [
                Network {
                    name: "Home-5G".into(),
                    secured: true,
                    bars: 4,
                    connected: true
                },
                Network {
                    name: "Café Wi-Fi".into(),
                    secured: false,
                    bars: 2,
                    connected: false
                },
                Network {
                    name: "Neighbours".into(),
                    secured: true,
                    bars: 1,
                    connected: false
                },
            ]
        );
    }

    #[test]
    fn reads_nmclis_terse_list() {
        let found =
            parse_nmcli("*:Home-5G:92:WPA2\n:Cafe\\:Free:40:\n::70:WPA2\n:Office:55:WPA2 802.1X\n");
        assert_eq!(found.len(), 3, "the hidden one is left out: {found:?}");
        assert_eq!(found[0].name, "Home-5G");
        assert!(found[0].connected && found[0].secured && found[0].bars == 4);
        assert_eq!(found[1].name, "Office");
        assert_eq!(found[2].name, "Cafe:Free");
        assert!(!found[2].secured);
    }

    #[test]
    fn the_plain_console_gets_bars_its_fonts_can_draw() {
        assert_eq!(console_bars(4), "████");
        assert_eq!(console_bars(3), "███░");
        assert_eq!(console_bars(1), "█░░░");
        let nets = [Network {
            name: "Home-5G".into(),
            bars: 3,
            secured: true,
            connected: false,
        }];
        let console = render_for(&nets, true);
        assert_eq!(console, "   1. Home-5G  ███░  secured\n");
        // Only ░ and █: both in every console font (kbd's eurlatgr and the
        // kernel's own).
        assert!(console
            .chars()
            .all(|c| c.is_ascii() || c == '█' || c == '░'));
        assert!(render_for(&nets, false).contains("▂▄▆ "));
    }

    #[test]
    fn shows_a_numbered_list_with_bars() {
        let text = render(&parse_iwctl(IWCTL));
        assert_eq!(
            text,
            "   1. Home-5G     ▂▄▆█  secured (connected)\n   \
             2. Café Wi-Fi  ▂▄    open\n   \
             3. Neighbours  ▂     secured\n"
        );
    }

    fn many(count: usize) -> Vec<Network> {
        (1..=count)
            .map(|i| Network {
                name: format!("Net-{i:02}"),
                secured: true,
                bars: 4,
                connected: false,
            })
            .collect()
    }

    #[test]
    fn a_long_list_shows_the_strongest_ten_then_more() {
        let networks = many(32);
        let text = listing(&networks, false);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 12, "{text}");
        assert_eq!(lines[0], "   1. Net-01  ▂▄▆█  secured");
        assert_eq!(lines[9], "  10. Net-10  ▂▄▆█  secured");
        assert_eq!(lines[10], "");
        assert_eq!(lines[11], "  Type m for more (32 networks).");
        assert!(!text.contains("Net-11"));
        // m shows all of them, numbered the same.
        let all = listing(&networks, true);
        assert_eq!(all.lines().count(), 32);
        assert!(all.contains("  32. Net-32"));
        assert!(!all.contains("Type m"));
    }

    #[test]
    fn ten_or_fewer_are_all_shown() {
        for count in [1, 3, 10] {
            let networks = many(count);
            let text = listing(&networks, false);
            assert_eq!(text, render(&networks));
            assert!(!text.contains("Type m"));
        }
        assert!(listing(&many(11), false).contains("Type m for more (11 networks)."));
    }

    #[test]
    fn any_number_picks_even_one_not_shown_yet() {
        let networks = many(32);
        assert_eq!(choose("", &networks, false), Choice::Network(0));
        assert_eq!(choose("3", &networks, false), Choice::Network(2));
        assert_eq!(choose(" 25 ", &networks, false), Choice::Network(24));
        assert_eq!(choose("32", &networks, false), Choice::Network(31));
        assert_eq!(choose("Net-17", &networks, false), Choice::Network(16));
        assert_eq!(choose("m", &networks, false), Choice::More);
        assert_eq!(choose("M", &networks, false), Choice::More);
    }

    #[test]
    fn other_answers_ask_again() {
        let networks = many(32);
        for answer in ["0", "33", "-1", "x", "more", "Home"] {
            assert_eq!(
                choose(answer, &networks, false),
                Choice::Unclear,
                "{answer}"
            );
        }
        // Once everything is shown, or when nothing was hidden, m isn't an answer.
        assert_eq!(choose("m", &networks, true), Choice::Unclear);
        assert_eq!(choose("m", &many(5), false), Choice::Unclear);
        assert_eq!(choose("", &[], false), Choice::Unclear);
        assert_eq!(
            ask_again(32, false),
            "Type a number from 1 to 32, m for more, or press Enter for 1: "
        );
        assert_eq!(
            ask_again(32, true),
            "Type a number from 1 to 32 (or press Enter for 1): "
        );
        assert_eq!(
            ask_again(5, false),
            "Type a number from 1 to 5 (or press Enter for 1): "
        );
    }

    #[test]
    fn names_iwds_files_like_iwd_does() {
        let r = Path::new("/");
        assert_eq!(
            iwd_file(r, "Home-5G"),
            Path::new("/var/lib/iwd/Home-5G.psk")
        );
        assert_eq!(
            iwd_file(r, "My Net_2"),
            Path::new("/var/lib/iwd/My Net_2.psk")
        );
        assert_eq!(
            iwd_file(r, "Café"),
            Path::new("/var/lib/iwd/=436166c3a9.psk")
        );
    }

    #[test]
    fn saves_the_password_for_root_only() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let path = save_iwd_password(root.path(), "Home-5G", "s3cret pass").unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[Security]\nPassphrase=s3cret pass\n"
        );
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn finds_wifi_devices_and_who_manages_them() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        for d in [
            "sys/class/net/wlan0/wireless",
            "sys/class/net/eth0",
            "usr/bin",
        ] {
            std::fs::create_dir_all(r.join(d)).unwrap();
        }
        assert_eq!(devices(r), ["wlan0"]);
        assert_eq!(manager(r), None);
        std::fs::write(r.join("usr/bin/iwctl"), "").unwrap();
        assert_eq!(manager(r), Some(Manager::Iwd));
        std::fs::create_dir_all(r.join("run/NetworkManager")).unwrap();
        std::fs::write(r.join("run/NetworkManager/NetworkManager.pid"), "1").unwrap();
        assert_eq!(manager(r), Some(Manager::NetworkManager));
    }

    #[test]
    fn knows_when_iwd_is_connected() {
        assert!(iwd_connected(
            "            Station: wlan0\n  State                 connected\n  Connected network     Home-5G\n"
        ));
        assert!(!iwd_connected("  State                 disconnected\n"));
    }
}
