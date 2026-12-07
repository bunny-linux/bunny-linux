//! `[boot] kernel_options`: extra start-up options for the kernel
//! (`i915.enable_dpcd_backlight=1`, `quiet`, …), kept in bunny's own block at
//! the end of `/etc/default/grub` so a GRUB update or a hand edit elsewhere
//! in the file doesn't lose them, and so they come along to another
//! computer with `bunny.toml`.

use anyhow::{Context, Result};
use std::path::Path;

use super::tidy::DEFAULT_GRUB;

const BEGIN: &str = "# BEGIN bunny: kernel options ([boot] kernel_options in bunny.toml)";
const END: &str = "# END bunny: kernel options";

/// What a switch changes in the kernel options.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Change {
    pub add: Vec<String>,
    pub remove: Vec<String>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.add.is_empty() && self.remove.is_empty()
    }
}

/// Why an option can't be used, if it can't. They end up inside double
/// quotes in a shell file, so anything that could break out of those is
/// refused, and so are the options bunny already manages itself.
pub fn invalid(option: &str) -> Option<String> {
    if option.is_empty() {
        return Some("an empty kernel option".into());
    }
    if option
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '$' | '\\' | ';'))
    {
        return Some(format!(
            "kernel option {option:?}: one option per entry, without spaces, quotes, $ or \\"
        ));
    }
    let name = option.split('=').next().unwrap_or(option);
    if matches!(
        name,
        "root" | "rootflags" | "rd.luks.uuid" | "ro" | "rw" | "init" | "bunny.rollback"
    ) {
        return Some(format!(
            "kernel option {option:?}: bunny sets {name} itself, so it can't go in kernel_options"
        ));
    }
    None
}

/// The options in bunny's block of `text` (`/etc/default/grub`).
pub fn current(text: &str) -> Vec<String> {
    let Some(start) = text.find(BEGIN) else {
        return vec![];
    };
    let block = &text[start..];
    let block = &block[..block.find(END).unwrap_or(block.len())];
    block
        .lines()
        .find_map(|l| {
            l.trim()
                .strip_prefix("GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX")
        })
        .map(|rest| {
            rest.trim_end_matches('"')
                .split_whitespace()
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// `text` with bunny's block holding `wanted` (and no block when there are
/// none). Everything else in the file is kept as it is.
pub fn with_options(text: &str, wanted: &[String]) -> String {
    let mut out = match (text.find(BEGIN), text.find(END)) {
        (Some(b), Some(e)) if e > b => {
            let after = &text[e + END.len()..];
            let after = after.strip_prefix('\n').unwrap_or(after);
            let before = text[..b].trim_end_matches('\n');
            if after.is_empty() {
                format!("{before}\n")
            } else {
                format!("{before}\n{after}")
            }
        }
        _ => text.to_string(),
    };
    if wanted.is_empty() {
        return out;
    }
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!(
        "\n{BEGIN}\nGRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX {}\"\n{END}\n",
        wanted.join(" ")
    ));
    out
}

/// What a switch would change, for the system at `root`.
pub fn change(wanted: &[String], root: &Path) -> Change {
    let have = std::fs::read_to_string(root.join(DEFAULT_GRUB))
        .map(|t| current(&t))
        .unwrap_or_default();
    Change {
        add: wanted
            .iter()
            .filter(|o| !have.contains(o))
            .cloned()
            .collect(),
        remove: have
            .iter()
            .filter(|o| !wanted.contains(o))
            .cloned()
            .collect(),
    }
}

/// Writes bunny's block, backing the file up into `backup` first.
pub fn apply(root: &Path, wanted: &[String], backup: &Path) -> Result<()> {
    let path = root.join(DEFAULT_GRUB);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if path.exists() {
        let saved = backup.join(DEFAULT_GRUB);
        if let Some(parent) = saved.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if !saved.exists() {
            std::fs::copy(&path, &saved)
                .with_context(|| format!("Couldn't back up {}", path.display()))?;
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, with_options(&text, wanted))
        .with_context(|| format!("Couldn't write {}", path.display()))
}

/// The kernel options of the running system that aren't bunny's own, the
/// boot menu's or already in bunny's block: what `bunny import` offers as
/// `kernel_options`.
pub fn imported(proc_cmdline: &str) -> Vec<String> {
    proc_cmdline
        .split_whitespace()
        .filter(|w| !w.starts_with("BOOT_IMAGE=") && *w != "...")
        .filter(|w| invalid(w).is_none())
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GENTOO: &str = "GRUB_DISTRIBUTOR=\"Gentoo\"\n#GRUB_CMDLINE_LINUX=\"\"\n";

    fn opts(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn options_go_in_their_own_block_and_come_back_out() {
        let text = with_options(GENTOO, &opts(&["i915.enable_dpcd_backlight=1", "quiet"]));
        assert!(text.starts_with(GENTOO));
        assert!(text.contains(
            "GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX i915.enable_dpcd_backlight=1 quiet\""
        ));
        assert_eq!(
            current(&text),
            opts(&["i915.enable_dpcd_backlight=1", "quiet"])
        );
        // Changing them replaces the block, not adds another.
        let changed = with_options(&text, &opts(&["quiet"]));
        assert_eq!(changed.matches(BEGIN).count(), 1);
        assert_eq!(current(&changed), opts(&["quiet"]));
        // None left: the block goes, and the file is as it was.
        assert_eq!(with_options(&changed, &[]), GENTOO);
    }

    #[test]
    fn lines_after_the_block_are_kept() {
        let text = with_options(GENTOO, &opts(&["quiet"])) + "GRUB_TIMEOUT=2\n";
        let changed = with_options(&text, &opts(&["splash"]));
        assert!(changed.contains("GRUB_TIMEOUT=2\n"));
        assert_eq!(current(&changed), opts(&["splash"]));
    }

    #[test]
    fn unsafe_or_managed_options_are_refused() {
        assert!(invalid("i915.enable_dpcd_backlight=1").is_none());
        assert!(invalid("quiet").is_none());
        assert!(invalid("a b").is_some());
        assert!(invalid("x=\"$(reboot)\"").is_some());
        assert!(invalid("rd.luks.uuid=abc").unwrap().contains("bunny sets"));
        assert!(invalid("root=UUID=1").is_some());
        assert!(invalid("").is_some());
    }

    #[test]
    fn the_plan_lists_what_changes() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("etc/default")).unwrap();
        std::fs::write(
            r.join(DEFAULT_GRUB),
            with_options(GENTOO, &opts(&["quiet", "old"])),
        )
        .unwrap();
        let c = change(
            &opts(&["quiet", "nvidia.NVreg_EnableBacklightHandler=0"]),
            r,
        );
        assert_eq!(c.add, opts(&["nvidia.NVreg_EnableBacklightHandler=0"]));
        assert_eq!(c.remove, opts(&["old"]));
        apply(r, &opts(&["quiet"]), &r.join("b")).unwrap();
        assert!(r.join("b").join(DEFAULT_GRUB).is_file());
        assert!(change(&opts(&["quiet"]), r).is_empty());
    }

    #[test]
    fn a_host_files_options_are_added() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("hosts")).unwrap();
        std::fs::write(
            dir.path().join("hosts/laptop.toml"),
            "[boot]\nkernel_options = [\"i915.enable_dpcd_backlight=1\", \"quiet\"]\n",
        )
        .unwrap();
        let path = dir.path().join("bunny.toml");
        std::fs::write(
            &path,
            "packages = []\n[boot]\nkernel_options = [\"quiet\"]\n",
        )
        .unwrap();
        let config = crate::config::Config::load_with(&path, Some("laptop"), None).unwrap();
        assert_eq!(
            config.boot.kernel_options,
            opts(&["quiet", "i915.enable_dpcd_backlight=1"])
        );
    }

    #[test]
    fn import_takes_the_running_systems_own_options() {
        let cmdline = "BOOT_IMAGE=/vmlinuz root=UUID=1 ro rootflags=subvol=@ rd.luks.uuid=abc ... \
                       i915.enable_dpcd_backlight=1 nvidia.NVreg_EnableBacklightHandler=0 bunny.rollback=bunny-1\n";
        assert_eq!(
            imported(cmdline),
            opts(&[
                "i915.enable_dpcd_backlight=1",
                "nvidia.NVreg_EnableBacklightHandler=0"
            ])
        );
    }
}
