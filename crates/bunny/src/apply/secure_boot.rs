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

/// The kernels in /boot that the firmware wouldn't start: signed by nobody,
/// or by someone else. Gentoo's `secureboot` USE flag signs a kernel it
/// builds here, but not one from a ready-made package (that keeps the
/// signature it was built with), so bunny signs those itself.
pub(super) fn unsigned_kernels(root: &Path) -> Vec<String> {
    crate::kernels::current_files(root)
        .into_iter()
        .filter(|name| name.starts_with("vmlinuz-"))
        .filter(|name| !crate::secureboot::signed_by_you(root, &root.join("boot").join(name)))
        .collect()
}

/// Signs every kernel in /boot that isn't signed with your key yet
/// (`sbctl sign -s`, so `sbctl verify` and `sbctl sign-all` know them).
/// Does nothing without keys: they're made earlier in the same switch.
pub(super) fn sign_kernels(
    root: &Path,
    runner: &mut dyn Runner,
    notes: &mut Vec<String>,
) -> Result<()> {
    if !crate::secureboot::has_keys(root) {
        return Ok(());
    }
    let kernels = unsigned_kernels(root);
    if kernels.is_empty() {
        return Ok(());
    }
    let mut failed = Vec::new();
    for name in &kernels {
        let path = root.join("boot").join(name).to_string_lossy().into_owned();
        let (ok, said) = runner.run_quiet(&cmd(&["sbctl", "sign", "-s", &path]), &mut |_| {})?;
        if !ok {
            failed.push((name, crate::emerge::tail(&said, 3)));
        }
    }
    if failed.is_empty() {
        notes.push(format!(
            "Signed {} with your Secure Boot keys (sbctl): {}. A kernel from a ready-made \
             package comes signed by whoever built it, and the firmware only starts ones \
             signed with your keys.",
            crate::words::count(kernels.len(), "kernel", "kernels"),
            kernels.join(", ")
        ));
        return Ok(());
    }
    let admin = crate::security::admin();
    let mut text = String::from(
        "Some kernels couldn't be signed with your Secure Boot keys. With Secure Boot on, \
         the computer won't start them, so sign them before restarting:\n",
    );
    for (name, said) in &failed {
        text.push_str(&format!("    {admin} sbctl sign -s '/boot/{name}'\n"));
        if !said.trim().is_empty() {
            text.push_str(&format!("      (sbctl said: {})\n", said.trim()));
        }
    }
    text.push_str(&format!(
        "Then `{admin} sbctl verify` should list them as signed."
    ));
    notes.push(text);
    Ok(())
}

/// Keeps a copy of your db *certificate* (public: no key in it) where
/// anyone can read it, so `bunny status` as your user can check the
/// firmware has it (`secureboot::PUBLIC_CERT`). Done once; the
/// certificate only changes when new keys are made.
pub(super) fn save_public_cert(root: &Path, runner: &dyn Runner) -> Result<()> {
    let to = root.join(crate::secureboot::PUBLIC_CERT);
    if runner.dry() || to.exists() || !crate::secureboot::has_keys(root) {
        return Ok(());
    }
    let Ok(pem) = std::fs::read_to_string(root.join(crate::secureboot::DB_CERT)) else {
        return Ok(());
    };
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&to, pem)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o644))?;
    Ok(())
}

/// The kernel copies kept for the boot menu's undo entries
/// (`/boot/bunny/files/vmlinuz-*`, see `kernels.rs`) that the firmware
/// wouldn't start: a copy made before Secure Boot was set up, or of a
/// kernel signed by someone else.
pub(super) fn unsigned_copies(root: &Path) -> Vec<String> {
    let dir = root.join("boot/bunny/files");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("vmlinuz-"))
        .filter(|name| !crate::secureboot::signed_by_you(root, &dir.join(name)))
        .collect();
    names.sort();
    names
}

/// Signs the undo entries' kernel copies that aren't signed with your key,
/// so "Undo the last change" in the boot menu starts with Secure Boot on.
/// Plain `sbctl sign`, without `-s`: `bunny clean` deletes old copies, and
/// sbctl's own list would then name files that are gone.
pub(super) fn sign_copies(
    root: &Path,
    runner: &mut dyn Runner,
    notes: &mut Vec<String>,
) -> Result<()> {
    if !crate::secureboot::has_keys(root) {
        return Ok(());
    }
    let copies = unsigned_copies(root);
    if copies.is_empty() {
        return Ok(());
    }
    let mut failed = Vec::new();
    for name in &copies {
        let path = root
            .join("boot/bunny/files")
            .join(name)
            .to_string_lossy()
            .into_owned();
        let (ok, said) = runner.run_quiet(&cmd(&["sbctl", "sign", &path]), &mut |_| {})?;
        if !ok {
            failed.push((name, crate::emerge::tail(&said, 3)));
        }
    }
    if failed.is_empty() {
        notes.push(format!(
            "Signed the boot menu's undo copies of the kernel with your Secure Boot keys ({}), \
             so \"Undo the last change\" starts with Secure Boot on too.",
            crate::words::count(copies.len(), "file", "files")
        ));
        return Ok(());
    }
    let admin = crate::security::admin();
    let mut text = String::from(
        "Some of the boot menu's undo copies of the kernel couldn't be signed with your \
         Secure Boot keys, so \"Undo the last change\" won't start with Secure Boot on until \
         they are:\n",
    );
    for (name, said) in &failed {
        text.push_str(&format!(
            "    {admin} sbctl sign '/boot/bunny/files/{name}'\n"
        ));
        if !said.trim().is_empty() {
            text.push_str(&format!("      (sbctl said: {})\n", said.trim()));
        }
    }
    notes.push(text.trim_end().to_string());
    Ok(())
}
