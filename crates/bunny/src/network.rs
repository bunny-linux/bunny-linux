//! `[network]`: a DNS cache.
//!
//! Without a cache, every name lookup goes out to the network: a big
//! download (Steam) made so many on the laptop that the Pi-hole's limit cut
//! it off. With `dns_cache = true`, NetworkManager runs its own small
//! dnsmasq on 127.0.0.1 and points the system at it (`[main] dns=dnsmasq`
//! in `/etc/NetworkManager/conf.d/bunny-dns.conf`), so repeat lookups are
//! answered on the computer. Nothing else is started: dnsmasq's own service
//! stays off. It needs NetworkManager; the minimal install's dhcpcd and iwd
//! aren't covered yet.

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::config::Problem;

#[derive(Debug, Default, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Network {
    /// Answer repeat name lookups on this computer (dnsmasq, through
    /// NetworkManager).
    #[serde(default)]
    pub dns_cache: bool,
}

pub const CONF: &str = "etc/NetworkManager/conf.d/bunny-dns.conf";
const TEXT: &str = "# From bunny: [network] dns_cache = true in bunny.toml.\n\
                    # NetworkManager runs its own dnsmasq and asks it first.\n\
                    [main]\n\
                    dns=dnsmasq\n";
pub const PACKAGE: &str = "net-dns/dnsmasq";

impl Network {
    pub fn packages(&self) -> Vec<&'static str> {
        if self.dns_cache {
            vec![PACKAGE]
        } else {
            Vec::new()
        }
    }

    /// `dns_cache` needs NetworkManager among the services.
    pub fn problems(&self, services: &[String]) -> Vec<Problem> {
        if self.dns_cache && !services.iter().any(|s| s == "NetworkManager") {
            return vec![Problem {
                what: "`dns_cache` under [network] needs NetworkManager, which isn't in \
                       `services`."
                    .into(),
                fix: "Move the network to NetworkManager first (the Guide's \"Move the \
                      network to NetworkManager\"), or take `dns_cache` out. The minimal \
                      install's dhcpcd and iwd aren't covered yet."
                    .into(),
            }];
        }
        Vec::new()
    }
}

/// What a switch does: write bunny's file (`Some(true)`), remove it
/// (`Some(false)`), or nothing.
pub fn change(network: &Network, root: &Path) -> Option<bool> {
    let have = std::fs::read_to_string(root.join(CONF)).ok();
    match (
        network.dns_cache,
        have.as_deref() == Some(TEXT),
        have.is_some(),
    ) {
        (true, false, _) => Some(true),
        (false, true, _) => Some(false),
        _ => None,
    }
}

pub fn apply(change: Option<bool>, root: &Path) -> Result<()> {
    let path = root.join(CONF);
    match change {
        Some(true) => {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&path, TEXT)
                .with_context(|| format!("Couldn't write {}", path.display()))?;
        }
        Some(false) => {
            std::fs::remove_file(&path)
                .with_context(|| format!("Couldn't remove {}", path.display()))?;
        }
        None => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_removes_nm_s_setting() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let on = Network { dns_cache: true };
        assert_eq!(change(&on, r), Some(true));
        apply(Some(true), r).unwrap();
        assert!(std::fs::read_to_string(r.join(CONF))
            .unwrap()
            .contains("dns=dnsmasq"));
        assert_eq!(change(&on, r), None);
        let off = Network::default();
        assert_eq!(change(&off, r), Some(false));
        apply(Some(false), r).unwrap();
        assert!(!r.join(CONF).exists());
        assert_eq!(change(&off, r), None);
    }

    #[test]
    fn needs_networkmanager() {
        let on = Network { dns_cache: true };
        assert_eq!(on.problems(&["dhcpcd".into()]).len(), 1);
        assert!(on.problems(&["NetworkManager".into()]).is_empty());
        assert!(Network::default().problems(&[]).is_empty());
        assert_eq!(on.packages(), [PACKAGE]);
    }
}
