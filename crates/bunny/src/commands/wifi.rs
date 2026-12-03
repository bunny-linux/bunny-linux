//! `bunny wifi`: scan, pick a network by number, type the password (not
//! shown), connected. On an installed system that uses iwd, it also offers
//! to add iwd to the config's services, so the computer reconnects after a
//! restart.

use std::path::Path;
use std::process::ExitCode;

use anyhow::bail;

use super::{confirm, elevate, read_config_text, Default};
use crate::apply::Runner;
use crate::wifi::{self, Manager};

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
        bail!(
            "Neither iwd nor NetworkManager is installed, so bunny can't join Wi-Fi.\n  \
             Add net-wireless/iwd to `packages` and \"iwd\" to `services` in your config, \
             then run `bunny switch` (with a network cable)."
        );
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
    print!("{}", wifi::render(&networks));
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
    println!("✓ Connected to {}.", network.name);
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

/// "Which one? [1]": Enter takes the first (the strongest).
fn pick(networks: &[wifi::Network]) -> anyhow::Result<Option<wifi::Network>> {
    use std::io::Write;
    print!("Which one? [1] ");
    loop {
        std::io::stdout().flush()?;
        let Some(answer) = crate::interrupt::read_line()? else {
            println!();
            return Ok(None);
        };
        let answer = answer.trim();
        if answer.is_empty() {
            return Ok(networks.first().cloned());
        }
        if let Ok(n) = answer.parse::<usize>() {
            if (1..=networks.len()).contains(&n) {
                return Ok(Some(networks[n - 1].clone()));
            }
        }
        // A name typed out works too.
        if let Some(n) = networks.iter().find(|n| n.name == answer) {
            return Ok(Some(n.clone()));
        }
        print!(
            "Type a number from 1 to {} (or press Enter for 1): ",
            networks.len()
        );
    }
}

fn connect_iwd(
    runner: &mut dyn Runner,
    root: &Path,
    device: &str,
    network: &wifi::Network,
) -> anyhow::Result<bool> {
    let known = wifi::iwd_file(root, &network.name).exists();
    let mut saved = None;
    if network.secured && !(known && network.connected) {
        let question = if known {
            format!(
                "Password for {} (Enter to use the saved one): ",
                network.name
            )
        } else {
            format!("Password for {}: ", network.name)
        };
        let password = super::install::ask_secret(&question)?;
        if !password.is_empty() {
            if password.len() < 8 {
                println!("✗ Wi-Fi passwords are at least 8 characters, so that can't be it.");
                return Ok(false);
            }
            saved = Some(wifi::save_iwd_password(root, &network.name, &password)?);
        } else if !known {
            println!("✗ This network needs a password. Nothing was changed.");
            return Ok(false);
        }
    }
    println!("Connecting to {}…", network.name);
    let (ok, said) = runner.run_quiet(
        &s(&["iwctl", "station", device, "connect", &network.name]),
        &mut |_| {},
    )?;
    let mut connected = false;
    if ok {
        // iwd can take a moment to finish the handshake.
        for _ in 0..10 {
            let show = runner
                .output(&s(&["iwctl", "station", device, "show"]))?
                .unwrap_or_default();
            if wifi::iwd_connected(&show) {
                connected = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    if !connected {
        // A wrong password shouldn't be remembered.
        if let Some(path) = saved {
            let _ = std::fs::remove_file(path);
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
                "✗ Couldn't connect to {}: {why}. Run `bunny wifi` to try again.{}",
                network.name,
                if said.trim().is_empty() {
                    String::new()
                } else {
                    format!(" (iwd said: {})", said.trim())
                }
            ))
        );
    }
    Ok(connected)
}

fn connect_nm(
    runner: &mut dyn Runner,
    device: &str,
    network: &wifi::Network,
) -> anyhow::Result<bool> {
    // nmcli asks for the password itself (--ask, without showing it), so
    // it never appears on a command line.
    println!("Connecting to {} (NetworkManager)…", network.name);
    let ok = runner.run(&s(&[
        "nmcli",
        "--ask",
        "device",
        "wifi",
        "connect",
        &network.name,
        "ifname",
        device,
    ]))?;
    if !ok {
        println!(
            "{}",
            crate::progress::say(&format!(
                "✗ Couldn't connect to {}: the password may be wrong, or the network is too \
                 far away. Run `bunny wifi` to try again.",
                network.name
            ))
        );
    }
    Ok(ok)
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
    if !parsed.packages.iter().any(|p| p == "net-wireless/iwd") {
        new = crate::edit::add_packages(&new, &["net-wireless/iwd".to_string()])?.text;
    }
    super::packages::edit_then_switch(config, &text, &new, false, root, false)
}
