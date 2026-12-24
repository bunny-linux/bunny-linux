//! After `bunny wifi` joins a network: wait until this computer is really
//! online, and say plainly which part is missing if it isn't.
//!
//! Why: joining a Wi-Fi network is only the first step. The router then
//! hands out an address (and with it a way out to the internet), and a DNS
//! server for looking up names. That takes a few seconds more. bunny used
//! to say "Connected" at the join, so a lookup right after could fail with
//! "Temporary failure in name resolution" (seen on a laptop, December 20).
//!
//! "Online" here means two things, checked in this order:
//! 1. the Wi-Fi device has a default route: the router gave it an address
//!    and said where to send traffic (read from `/proc/net/route` and
//!    `/proc/net/ipv6_route`, so it needs no program);
//! 2. a name looks up (`getent hosts`, the same lookup programs use).

use std::path::Path;

use crate::apply::Runner;

/// The name looked up to check that DNS works: Gentoo's mirror, which bunny
/// needs anyway to install or update anything.
pub const NAME_TO_LOOK_UP: &str = "distfiles.gentoo.org";

/// How long to wait for both, at most.
pub const WAIT_SECONDS: u64 = 20;

/// How far this computer got after joining.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Online {
    /// An address and a way out, and names look up.
    Yes,
    /// Joined, but the router hasn't given an address yet.
    NoAddress,
    /// An address on the network, but no way out of it (the router gave
    /// no gateway: a network that only reaches its own computers).
    NoWayOut,
    /// An address and a way out, but names don't look up (DNS).
    NoNames,
}

/// What the routing tables say about one device.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Routes {
    /// A route to the network the device is on: it has an address there.
    /// Link-local addresses (169.254…, fe80::) don't count: a computer
    /// gives itself one of those when nobody hands out addresses.
    pub network: bool,
    /// A default route ("send everything else this way"): a way out.
    pub default: bool,
}

/// The device's routes, IPv4 and IPv6 together. `root` is `/` except in
/// tests.
pub fn routes(root: &Path, device: &str) -> Routes {
    let v4 = std::fs::read_to_string(root.join("proc/net/route")).unwrap_or_default();
    let v6 = std::fs::read_to_string(root.join("proc/net/ipv6_route")).unwrap_or_default();
    let (a, b) = (routes_v4(&v4, device), routes_v6(&v6, device));
    Routes {
        network: a.network || b.network,
        default: a.default || b.default,
    }
}

/// `/proc/net/route`: a header line, then one route per line, with the
/// addresses in hex, lowest byte first. The default route has destination
/// and mask 00000000; 169.254.0.0 is `0000FEA9`:
///
/// ```text
/// Iface  Destination  Gateway   Flags  RefCnt  Use  Metric  Mask      ...
/// wlan0  00000000     0102A8C0  0003   0       0    600     00000000  ...
/// wlan0  0002A8C0     00000000  0001   0       0    600     00FFFFFF  ...
/// ```
fn routes_v4(table: &str, device: &str) -> Routes {
    let mut found = Routes::default();
    for line in table.lines().skip(1) {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() < 8 || columns[0] != device {
            continue;
        }
        let (destination, mask) = (columns[1], columns[7]);
        if destination == "00000000" && mask == "00000000" {
            found.default = true;
        } else if !destination.ends_with("FEA9") {
            found.network = true;
        }
    }
    found
}

/// `/proc/net/ipv6_route`: no header; the destination (32 hex digits) and
/// its prefix length come first, the device last. The default route is
/// `::/0`; `fe80…` is link-local and `ff…` is multicast, which every
/// device has.
fn routes_v6(table: &str, device: &str) -> Routes {
    let mut found = Routes::default();
    for line in table.lines() {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() < 10 || columns.last() != Some(&device) {
            continue;
        }
        let (destination, length) = (columns[0], columns[1]);
        if length == "00" && destination.chars().all(|c| c == '0') {
            found.default = true;
        } else if !destination.starts_with("fe80") && !destination.starts_with("ff") {
            found.network = true;
        }
    }
    found
}

/// Checks once. The lookup is given 5 seconds: with no DNS server
/// answering, `getent` would otherwise wait much longer.
pub fn check(runner: &mut dyn Runner, root: &Path, device: &str) -> Online {
    let routes = routes(root, device);
    if !routes.default {
        return if routes.network {
            Online::NoWayOut
        } else {
            Online::NoAddress
        };
    }
    let lookup = ["timeout", "5", "getent", "hosts", NAME_TO_LOOK_UP].map(String::from);
    match runner.output(&lookup) {
        Ok(Some(_)) => Online::Yes,
        _ => Online::NoNames,
    }
}

/// Checks until online, or until `keep_waiting` says to stop (it also does
/// the pause between checks). Says once that it's waiting, only if the
/// first check wasn't enough. Returns the last check's answer.
pub fn wait(
    runner: &mut dyn Runner,
    root: &Path,
    device: &str,
    keep_waiting: &mut dyn FnMut() -> bool,
) -> Online {
    let mut state = check(runner, root, device);
    if state == Online::Yes {
        return state;
    }
    println!("Waiting until this computer is online (up to {WAIT_SECONDS} seconds)…");
    while keep_waiting() {
        state = check(runner, root, device);
        if state == Online::Yes {
            break;
        }
    }
    state
}

/// The real pause for [`wait`]: one second at a time, for up to
/// [`WAIT_SECONDS`] from when this is made.
pub fn for_up_to_the_wait() -> impl FnMut() -> bool {
    let start = std::time::Instant::now();
    move || {
        if start.elapsed().as_secs() >= WAIT_SECONDS {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        true
    }
}

/// What to say for each answer: what works, what doesn't, what to do.
pub fn message(network: &str, state: Online) -> String {
    match state {
        Online::Yes => format!("✓ Connected to {network}, and online."),
        Online::NoAddress => format!(
            "⚠ Joined {network}, but the router hasn't given this computer an address \
             yet, so nothing online works. Run `bunny wifi` again in a minute; if this \
             keeps happening, restart the router."
        ),
        Online::NoWayOut => format!(
            "⚠ Joined {network} and got an address, but the router gave no way out to \
             the internet, so only computers on this network can be reached. Run \
             `bunny wifi` again in a minute; if this keeps happening, the network may \
             not be meant for the internet: try another one."
        ),
        Online::NoNames => format!(
            "⚠ Joined {network} and got an address, but names don't look up yet (DNS: \
             {NAME_TO_LOOK_UP} didn't answer), so most things online won't work. Wait a \
             minute and try again; if it lasts, run `bunny wifi` again or check the \
             router's DNS setting."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;

    const ROUTE_HEADER: &str =
        "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n";

    /// A fake root with these routing tables.
    fn root_with(v4: &str, v6: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("proc/net")).unwrap();
        std::fs::write(dir.path().join("proc/net/route"), v4).unwrap();
        std::fs::write(dir.path().join("proc/net/ipv6_route"), v6).unwrap();
        dir
    }

    /// Answers the name lookup as told, and counts the lookups.
    struct Lookup {
        works: bool,
        asked: usize,
    }

    impl Runner for Lookup {
        fn run(&mut self, _cmd: &[String]) -> Result<bool> {
            Ok(true)
        }
        fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
            assert_eq!(cmd.join(" "), "timeout 5 getent hosts distfiles.gentoo.org");
            self.asked += 1;
            Ok(self
                .works
                .then(|| "151.101.1.1  distfiles.gentoo.org\n".to_string()))
        }
    }

    #[test]
    fn an_ipv4_default_route_on_the_wifi_device_counts() {
        let table = format!(
            "{ROUTE_HEADER}wlan0\t00000000\t0102A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
             wlan0\t0002A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n"
        );
        let both = Routes {
            network: true,
            default: true,
        };
        assert_eq!(routes_v4(&table, "wlan0"), both);
        // Another device's routes aren't this one's (a cable plugged in too).
        assert_eq!(routes_v4(&table, "wlp2s0"), Routes::default());
    }

    #[test]
    fn a_link_local_address_isnt_an_address_from_the_router() {
        // What a computer gives itself when nobody hands out addresses.
        let table = format!(
            "{ROUTE_HEADER}wlan0\t0000FEA9\t00000000\t0001\t0\t0\t1000\t0000FFFF\t0\t0\t0\n"
        );
        assert_eq!(routes_v4(&table, "wlan0"), Routes::default());
        assert_eq!(routes_v4(ROUTE_HEADER, "wlan0"), Routes::default());
    }

    #[test]
    fn ipv6_routes_count_but_not_link_local_multicast_or_lo() {
        let zeros = "00000000000000000000000000000000";
        let gateway = "fe800000000000000000000000000001";
        let default =
            format!("{zeros} 00 {zeros} 00 {gateway} 00000400 00000001 00000000 00450003 wlan0\n");
        assert!(routes_v6(&default, "wlan0").default);
        // The kernel's "unreachable" default lives on lo.
        let on_lo =
            format!("{zeros} 00 {zeros} 00 {zeros} ffffffff 00000001 00000000 00200200 lo\n");
        assert_eq!(routes_v6(&on_lo, "wlan0"), Routes::default());
        // Every device has these two, address or not.
        let everyone = format!(
            "fe800000000000000000000000000000 40 {zeros} 00 {zeros} 00000100 00000001 00000000 00000001 wlan0\n\
             ff000000000000000000000000000000 08 {zeros} 00 {zeros} 00000100 00000001 00000000 00000001 wlan0\n"
        );
        assert_eq!(routes_v6(&everyone, "wlan0"), Routes::default());
        // A network's own prefix: an address, but not a way out.
        let prefix = format!(
            "fd000000000000000000000000000000 40 {zeros} 00 {zeros} 00000100 00000001 00000000 00000001 wlan0\n"
        );
        assert_eq!(
            routes_v6(&prefix, "wlan0"),
            Routes {
                network: true,
                default: false
            }
        );
    }

    #[test]
    fn an_address_with_no_gateway_is_said_as_such() {
        // Seen in the VM test's access point (December 23): the station got
        // 192.168.77.3/28 but the access point gave no gateway. Saying
        // "no address" there was wrong.
        let v4 = format!(
            "{ROUTE_HEADER}wlan0\t004DA8C0\t00000000\t0001\t0\t0\t3007\tF0FFFFFF\t0\t0\t0\n"
        );
        let root = root_with(&v4, "");
        let mut runner = Lookup {
            works: true,
            asked: 0,
        };
        assert_eq!(check(&mut runner, root.path(), "wlan0"), Online::NoWayOut);
        assert_eq!(runner.asked, 0);
    }

    #[test]
    fn no_address_is_said_without_looking_up_a_name() {
        let root = root_with(ROUTE_HEADER, "");
        let mut runner = Lookup {
            works: true,
            asked: 0,
        };
        assert_eq!(check(&mut runner, root.path(), "wlan0"), Online::NoAddress);
        assert_eq!(runner.asked, 0);
    }

    #[test]
    fn an_address_and_a_name_that_looks_up_is_online() {
        let v4 = format!(
            "{ROUTE_HEADER}wlan0\t00000000\t0102A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n"
        );
        let root = root_with(&v4, "");
        let mut works = Lookup {
            works: true,
            asked: 0,
        };
        assert_eq!(check(&mut works, root.path(), "wlan0"), Online::Yes);
        let mut broken = Lookup {
            works: false,
            asked: 0,
        };
        assert_eq!(check(&mut broken, root.path(), "wlan0"), Online::NoNames);
    }

    #[test]
    fn waiting_stops_as_soon_as_its_online() {
        // The address arrives after the second pause (the router was slow).
        let root = root_with(ROUTE_HEADER, "");
        let path = root.path().to_path_buf();
        let mut pauses = 0;
        let mut keep_waiting = || {
            pauses += 1;
            if pauses == 2 {
                let v4 = format!(
                    "{ROUTE_HEADER}wlan0\t00000000\t0102A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n"
                );
                std::fs::write(path.join("proc/net/route"), v4).unwrap();
            }
            pauses < 20
        };
        let mut runner = Lookup {
            works: true,
            asked: 0,
        };
        let state = wait(&mut runner, root.path(), "wlan0", &mut keep_waiting);
        assert_eq!(state, Online::Yes);
        assert_eq!(pauses, 2);
    }

    #[test]
    fn waiting_gives_up_and_says_what_was_missing() {
        let root = root_with(ROUTE_HEADER, "");
        let mut pauses = 0;
        let mut keep_waiting = || {
            pauses += 1;
            pauses < 5
        };
        let mut runner = Lookup {
            works: true,
            asked: 0,
        };
        let state = wait(&mut runner, root.path(), "wlan0", &mut keep_waiting);
        assert_eq!(state, Online::NoAddress);
        assert_eq!(pauses, 5);
    }

    #[test]
    fn no_wait_when_the_first_check_is_enough() {
        let v4 = format!(
            "{ROUTE_HEADER}wlan0\t00000000\t0102A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n"
        );
        let root = root_with(&v4, "");
        let mut keep_waiting = || panic!("it shouldn't wait");
        let mut runner = Lookup {
            works: true,
            asked: 0,
        };
        let state = wait(&mut runner, root.path(), "wlan0", &mut keep_waiting);
        assert_eq!(state, Online::Yes);
    }

    #[test]
    fn each_message_says_what_works_and_what_to_do() {
        assert_eq!(
            message("Home-5G", Online::Yes),
            "✓ Connected to Home-5G, and online."
        );
        let no_address = message("Home-5G", Online::NoAddress);
        assert!(no_address.starts_with("⚠ Joined Home-5G"), "{no_address}");
        assert!(no_address.contains("hasn't given this computer an address"));
        assert!(no_address.contains("`bunny wifi` again"));
        let no_names = message("Home-5G", Online::NoNames);
        assert!(no_names.contains("got an address"), "{no_names}");
        assert!(no_names.contains("names don't look up"));
        assert!(no_names.contains("DNS"));
        let no_way_out = message("Home-5G", Online::NoWayOut);
        assert!(no_way_out.contains("got an address"), "{no_way_out}");
        assert!(no_way_out.contains("no way out to the internet"));
        assert!(no_way_out.contains("`bunny wifi` again"));
        // Never "Connected" when it isn't online.
        for text in [no_address, no_names, no_way_out] {
            assert!(!text.contains("Connected"), "{text}");
        }
    }
}
