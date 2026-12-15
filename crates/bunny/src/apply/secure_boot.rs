//! `[boot] secure_boot`: your own keys, made before anything is installed
//! so the kernel the install step builds is signed with them (Gentoo's
//! `secureboot` USE flag uses sbctl's key when no other is set).

use std::path::Path;

use anyhow::{bail, Result};

use super::{cmd, Runner};

/// Installs sbctl (if it isn't yet) and makes the keys.
pub(super) fn make_keys(root: &Path, runner: &mut dyn Runner) -> Result<()> {
    println!("\nSecure Boot: making your own keys before anything is installed…");
    if !crate::secureboot::has_sbctl(root) {
        let (ok, said) = runner.run_quiet(
            &cmd(&[
                "emerge",
                "--oneshot",
                "--noreplace",
                "--quiet",
                "--color=n",
                "--ask=n",
                crate::secureboot::SBCTL,
            ]),
            &mut |_| {},
        )?;
        if !ok {
            bail!(
                "Couldn't install sbctl, which makes the Secure Boot keys, so nothing was \
                 changed.\n  emerge said:\n{}",
                indent(&crate::emerge::tail(&said, 10))
            );
        }
    }
    let (ok, said) = runner.run_quiet(&cmd(&["sbctl", "create-keys"]), &mut |_| {})?;
    if !ok {
        bail!(
            "sbctl couldn't make the Secure Boot keys, so nothing was changed.\n  sbctl \
             said:\n{}",
            indent(&crate::emerge::tail(&said, 10))
        );
    }
    println!("  ✓ Made your Secure Boot keys (in /var/lib/sbctl/keys, root only).");
    Ok(())
}

fn indent(text: &str) -> String {
    if text.trim().is_empty() {
        return "    (nothing)".into();
    }
    text.lines()
        .map(|l| format!("    {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}
