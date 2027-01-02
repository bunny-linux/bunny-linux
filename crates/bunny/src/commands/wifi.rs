//! `bunny wifi`: scan, pick a network by number, type the password (hidden,
//! or shown if you say so; a failed try offers to type it again, shown),
//! connected, then a wait until the computer is online (an address and a
//! name that looks up; see `wifi_online`). On an installed system that uses iwd, it also offers
//! to add iwd to the config's services, so the computer reconnects after a
//! restart.

use std::path::Path;
use std::process::ExitCode;

use anyhow::bail;

use super::{confirm, elevate, read_config_text, Default};
use crate::apply::Runner;
use crate::config::Config;
use crate::lines_to_write::{shown, Lists};
use crate::wifi::{self, Manager};
use crate::wifi_online;

/// The package of iwd, which joins Wi-Fi networks.
const IWD: &str = "net-wireless/iwd";

pub(crate) fn wifi_cmd(config: &Path, root: &Path) -> anyhow::Result<ExitCode> {
    let real_system = root == Path::new("/");
    if let Some(code) = elevate(real_system)? {
        return Ok(code);
    }
    let devices = wifi::devices(root);
    let Some(device) = devices.first() else {
        println!(
            "{}",
            crate::progress::say(
                "✗ This computer has no Wi-Fi device that Linux can use. If it has Wi-Fi, \
                 its driver or firmware may be missing: `lspci -k` shows the network \
                 controller and which driver it uses (none means it isn't supported yet). \
                 A network cable works in the meantime."
            )
        );
        return Ok(ExitCode::FAILURE);
    };
    let Some(manager) = wifi::manager(root) else {
        bail!(no_manager(config));
    };
    let mut runner = crate::apply::SystemRunner;
    if manager == Manager::Iwd && !iwd_running(&mut runner) {
        println!("Starting iwd (it looks after Wi-Fi)…");
        if !runner.run(&s(&["rc-service", "iwd", "start"]))? {
            bail!("Couldn't start iwd. Check it with: rc-service iwd status");
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }

    println!("Looking for Wi-Fi networks on {device}…");
    let mut networks = wifi::scan(&mut runner, manager, device)?;
    if networks.is_empty() {
        // The first scan after starting can come back empty.
        networks = wifi::scan(&mut runner, manager, device)?;
    }
    if networks.is_empty() {
        println!(
            "{}",
            crate::progress::say(
                "✗ No Wi-Fi networks found. Check that Wi-Fi isn't switched off (a key or \
                 switch on some laptops; `rfkill` shows it), then run `bunny wifi` again."
            )
        );
        return Ok(ExitCode::FAILURE);
    }
    println!();
    print!("{}", wifi::listing(&networks, false));
    println!();
    let Some(network) = pick(&networks)? else {
        println!("Nothing was changed.");
        return Ok(super::your_input());
    };

    let connected = match manager {
        Manager::Iwd => connect_iwd(&mut runner, root, device, &network)?,
        Manager::NetworkManager => connect_nm(&mut runner, device, &network)?,
    };
    if !connected {
        return Ok(ExitCode::FAILURE);
    }
    // Joined, but an address and a DNS server come a few seconds later:
    // only say "Connected" once a name really looks up.
    let online = wifi_online::wait(
        &mut runner,
        root,
        device,
        &mut wifi_online::for_up_to_the_wait(),
    );
    println!(
        "{}",
        crate::progress::say(&wifi_online::message(&network.name, online))
    );
    // Still joined either way, so iwd at boot is still worth offering.
    if manager == Manager::Iwd && real_system {
        return offer_iwd_at_boot(config, root);
    }
    Ok(ExitCode::SUCCESS)
}

fn s(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| p.to_string()).collect()
}

fn iwd_running(runner: &mut dyn Runner) -> bool {
    runner
        .run_quiet(&s(&["rc-service", "iwd", "status"]), &mut |_| {})
        .map(|(ok, _)| ok)
        .unwrap_or(false)
}

/// "Which one? [1]": Enter takes the first (the strongest). A long list
/// shows the strongest few first; `m` shows the rest, and any number works
/// either way.
fn pick(networks: &[wifi::Network]) -> anyhow::Result<Option<wifi::Network>> {
    use std::io::Write;
    let mut all_shown = networks.len() <= wifi::SHOWN_FIRST;
    print!("Which one? [1] ");
    loop {
        std::io::stdout().flush()?;
        let Some(answer) = crate::interrupt::read_line()? else {
            println!();
            return Ok(None);
        };
        match wifi::choose(&answer, networks, all_shown) {
            wifi::Choice::Network(i) => return Ok(Some(networks[i].clone())),
            wifi::Choice::More => {
                all_shown = true;
                println!();
                print!("{}", wifi::listing(networks, true));
                println!();
                print!("Which one? [1] ");
            }
            wifi::Choice::Unclear => print!("{}", wifi::ask_again(networks.len(), all_shown)),
        }
    }
}

/// How a password is typed: hidden (the default) or shown, for long or
/// fiddly passwords. Asked before the first try; a failed try offers to
/// type it again, shown.
fn ask_password(question: &str, shown: bool) -> anyhow::Result<String> {
    if !shown {
        return super::install::ask_secret(question);
    }
    use std::io::Write;
    print!("{question}");
    std::io::stdout().flush()?;
    match crate::interrupt::read_line()? {
        // Only the line ending goes: spaces can be part of a password.
        Some(line) => Ok(line.trim_end_matches(['\n', '\r']).to_string()),
        None => {
            println!();
            bail!("Cancelled. Nothing was changed.")
        }
    }
}

/// "Show the password as you type?" Enter means no.
fn ask_show() -> anyhow::Result<bool> {
    confirm("Show the password as you type?", Default::No)
}

/// After a failed try with a password: type it again, shown this time.
fn ask_retry_shown() -> anyhow::Result<bool> {
    confirm(
        "Type the password again, showing it this time?",
        Default::Yes,
    )
}

fn connect_iwd(
    runner: &mut dyn Runner,
    root: &Path,
    device: &str,
    network: &wifi::Network,
) -> anyhow::Result<bool> {
    let known = wifi::iwd_file(root, &network.name).exists();
    let needs_password = network.secured && !(known && network.connected);
    let mut shown = needs_password && ask_show()?;
    loop {
        let mut saved = None;
        if needs_password {
            let question = if known {
                format!(
                    "Password for {} (Enter to use the saved one): ",
                    network.name
                )
            } else {
                format!("Password for {}: ", network.name)
            };
            let password = ask_password(&question, shown)?;
            if !password.is_empty() {
                if password.len() < 8 {
                    println!("✗ Wi-Fi passwords are at least 8 characters, so that can't be it.");
                    if !shown && ask_retry_shown()? {
                        shown = true;
                        continue;
                    }
                    return Ok(false);
                }
                saved = Some(wifi::save_iwd_password(root, &network.name, &password)?);
            } else if !known {
                println!("✗ This network needs a password. Nothing was changed.");
                return Ok(false);
            }
        }
        if try_iwd(runner, device, network)? {
            return Ok(true);
        }
        // A wrong password shouldn't be remembered.
        let typed = saved.is_some();
        if let Some(path) = saved {
            let _ = std::fs::remove_file(path);
        }
        if typed && !shown && ask_retry_shown()? {
            shown = true;
            continue;
        }
        println!("Run `bunny wifi` to try again.");
        return Ok(false);
    }
}

/// One try at joining with iwd, waiting for the handshake; explains a
/// failure.
fn try_iwd(runner: &mut dyn Runner, device: &str, network: &wifi::Network) -> anyhow::Result<bool> {
    println!("Connecting to {}…", network.name);
    let (ok, said) = runner.run_quiet(
        &s(&["iwctl", "station", device, "connect", &network.name]),
        &mut |_| {},
    )?;
    if ok {
        // iwd can take a moment to finish the handshake.
        for _ in 0..10 {
            let show = runner
                .output(&s(&["iwctl", "station", device, "show"]))?
                .unwrap_or_default();
            if wifi::iwd_connected(&show) {
                return Ok(true);
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    let said = crate::explain::strip_ansi(&said);
    let why = if network.secured {
        "the password may be wrong, or the network is too far away"
    } else {
        "the network may be too far away, or it wants a sign-in page iwd can't show"
    };
    println!(
        "{}",
        crate::progress::say(&format!(
            "✗ Couldn't connect to {}: {why}.{}",
            network.name,
            if said.trim().is_empty() {
                String::new()
            } else {
                format!(" (iwd said: {})", said.trim())
            }
        ))
    );
    Ok(false)
}

fn connect_nm(
    runner: &mut dyn Runner,
    device: &str,
    network: &wifi::Network,
) -> anyhow::Result<bool> {
    let mut shown = network.secured && !network.connected && ask_show()?;
    loop {
        // nmcli asks for the password itself (--ask), so it never appears
        // on a command line; --show-secrets makes it show what's typed.
        println!("Connecting to {} (NetworkManager)…", network.name);
        let ok = runner.run(&nm_connect(device, &network.name, shown))?;
        if ok {
            return Ok(true);
        }
        println!(
            "{}",
            crate::progress::say(&format!(
                "✗ Couldn't connect to {}: the password may be wrong, or the network is too \
                 far away.",
                network.name
            ))
        );
        if network.secured && !shown && ask_retry_shown()? {
            shown = true;
            continue;
        }
        println!("Run `bunny wifi` to try again.");
        return Ok(false);
    }
}

/// nmcli's command to join a network, asking for the password itself.
fn nm_connect(device: &str, name: &str, shown: bool) -> Vec<String> {
    let mut cmd = s(&["nmcli", "--ask"]);
    if shown {
        cmd.push("--show-secrets".into());
    }
    cmd.extend(s(&["device", "wifi", "connect", name, "ifname", device]));
    cmd
}

/// What to do when nothing on this system can join Wi-Fi: the lines that add
/// iwd, unless they're in the config already and it only needs a switch.
fn no_manager(config: &Path) -> String {
    let config = Config::load(config).unwrap_or_default();
    let lists = Lists::of(&config);
    let mut said =
        "Neither iwd nor NetworkManager is installed, so bunny can't join Wi-Fi.\n".to_string();
    if !config.packages.iter().any(|p| p == IWD) {
        let add = lists.add_to("packages", &[IWD.to_string()]);
        said.push_str(&shown("To install iwd", &add));
        said.push('\n');
    }
    if !config.services.iter().any(|s| s == "iwd") {
        let add = lists.add_to("services", &["iwd".to_string()]);
        said.push_str(&shown("To start it at boot", &add));
        said.push('\n');
    }
    said.push_str("  Then plug in a network cable and run `bunny switch`.");
    said
}

/// On an installed system whose config doesn't start iwd at boot, offers
/// to add it, so Wi-Fi comes back after a restart. Not on the live USB.
/// Returns the switch's exit code (success when nothing was offered or the
/// answer was no: the Wi-Fi is connected either way).
fn offer_iwd_at_boot(config: &Path, root: &Path) -> anyhow::Result<ExitCode> {
    if root.join("run/initramfs/live").exists() || !config.exists() {
        return Ok(ExitCode::SUCCESS);
    }
    let text = read_config_text(config)?;
    let Ok(parsed) = crate::config::Config::parse(&text) else {
        return Ok(ExitCode::SUCCESS);
    };
    if parsed.wanted_services().iter().any(|s| s == "iwd") {
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "{}",
        crate::progress::say(&format!(
            "\n· iwd isn't in `services` in {}, so after a restart this computer won't \
             reconnect by itself.",
            config.display()
        ))
    );
    if !confirm("Add iwd to your config and start it at boot?", Default::Yes)? {
        println!("Left as it is. iwd remembers the network for next time it runs.");
        return Ok(ExitCode::SUCCESS);
    }
    let mut new = crate::edit::add_services(&text, &["iwd".to_string()])?.text;
    if !parsed.packages.iter().any(|p| p == IWD) {
        new = crate::edit::add_packages(&new, &[IWD.to_string()])?.text;
    }
    super::packages::edit_then_switch(config, &text, &new, false, root, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_iwd_it_shows_the_lines_that_are_missing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("bunny.toml");
        std::fs::write(&file, "packages = [\n]\n").unwrap();
        let said = no_manager(&file);
        assert!(said.contains("right after the `[` of `packages`:\n\n    \"net-wireless/iwd\",\n"));
        assert!(said.contains("bunny.toml:\n\n    services = [\n        \"iwd\",\n    ]\n"));
        // In the config, but not installed yet: nothing to write.
        std::fs::write(
            &file,
            "packages = [\"net-wireless/iwd\"]\nservices = [\"iwd\"]\n",
        )
        .unwrap();
        let said = no_manager(&file);
        assert!(!said.contains("add "), "{said}");
        assert!(said.ends_with("run `bunny switch`."), "{said}");
    }

    #[test]
    fn networkmanager_shows_the_password_only_when_asked() {
        let hidden = nm_connect("wlan0", "Home-5G", false).join(" ");
        assert_eq!(
            hidden,
            "nmcli --ask device wifi connect Home-5G ifname wlan0"
        );
        let shown = nm_connect("wlan0", "Home-5G", true).join(" ");
        assert_eq!(
            shown,
            "nmcli --ask --show-secrets device wifi connect Home-5G ifname wlan0"
        );
        // The password itself is never on the command line.
        assert!(!shown.contains("password"));
    }
}
