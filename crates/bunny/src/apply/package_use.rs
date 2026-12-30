//! Taking over `/etc/portage/package.use`, and putting it back.

use std::path::Path;

use anyhow::{Context, Result};

use crate::config::Config;
use crate::import;
use crate::portage;

/// The world file's copy in a switch's backup folder, as it was before
/// the switch (read again by [`crate::unfinished::removals_left`]).
pub const WORLD_BACKUP: &str = "world";
/// The copy of package.use taken before the takeover, inside the backup folder.
pub(super) const USE_BEFORE: &str = "package.use.before";
/// The same for package.accept_keywords.
pub(super) const KEYWORDS_BEFORE: &str = "package.accept_keywords.before";
/// The same for package.license.
pub(super) const LICENSE_BEFORE: &str = "package.license.before";

/// package.use files that aren't bunny's (they'll be moved to the backup).
pub fn foreign_package_use_files(root: &Path) -> Vec<String> {
    let dir = portage::package_use_dir(root);
    if dir.is_file() {
        return vec![portage::PACKAGE_USE_DIR.to_string()];
    }
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != portage::BUNNY_USE_FILE && n != portage::KEPT_USE_FILE)
        .collect();
    names.sort();
    names
}

/// Moves the user's package.use files into the backup folder and replaces
/// them with bunny's file. Nothing is lost: the flags are in the config, and
/// lines bunny can't manage yet are kept word for word in their own file.
pub(super) fn adopt_package_use(config: &Config, root: &Path, backup: &Path) -> Result<()> {
    let package_use = import::read_package_use(root)?;
    let mut kept = package_use.skipped;
    // Graphics-card and CPU-feature lines (`*/* VIDEO_CARDS: …`) of your own
    // stay, unless `[hardware]` now sets everything they set (then bunny's
    // file has it). bunny's own lines are rewritten below.
    kept.extend(
        package_use
            .hardware
            .into_iter()
            .filter(|h| !h.in_bunnys_file())
            .filter(|h| {
                h.groups
                    .iter()
                    .any(|(group, _)| config.hardware.get(*group).is_none())
            })
            .map(|h| (h.file, h.line)),
    );
    let dir = portage::package_use_dir(root);
    // Lines already in bunny's kept file remember where they first came from.
    let origins = kept_origins(&dir.join(portage::KEPT_USE_FILE));
    let backup_dir = backup.join("package.use");

    if dir.is_file() {
        std::fs::create_dir_all(backup)?;
        std::fs::rename(&dir, &backup_dir).context("Couldn't back up package.use")?;
    } else if dir.is_dir() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name();
            if name == portage::BUNNY_USE_FILE || name == portage::KEPT_USE_FILE {
                continue;
            }
            std::fs::create_dir_all(&backup_dir)?;
            std::fs::rename(entry.path(), backup_dir.join(&name)).with_context(|| {
                format!("Couldn't move {} to the backup", entry.path().display())
            })?;
        }
    }
    std::fs::create_dir_all(&dir)?;

    let kept_path = dir.join(portage::KEPT_USE_FILE);
    if kept.is_empty() {
        let _ = std::fs::remove_file(&kept_path);
    } else {
        let mut text = String::from(
            "# Kept by bunny: lines bunny can't manage yet (version ranges, wildcards),\n\
             # and graphics-card or CPU-feature lines that [hardware] doesn't set.\n\
             # They work as before. Edit them here.\n",
        );
        for (file, line) in &kept {
            let from = if file
                .file_name()
                .is_some_and(|n| n == portage::KEPT_USE_FILE)
            {
                origins
                    .get(line.as_str())
                    .cloned()
                    .unwrap_or_else(|| file.display().to_string())
            } else {
                file.display().to_string()
            };
            text.push_str(&format!("# from {from}\n{line}\n"));
        }
        crate::atomic::write(&kept_path, text)
            .with_context(|| format!("Couldn't write {}", kept_path.display()))?;
    }

    crate::atomic::write(
        &dir.join(portage::BUNNY_USE_FILE),
        portage::render_package_use(config),
    )
    .context("Couldn't write bunny's package.use file")?;
    Ok(())
}

/// In bunny's kept file, each line follows a "# from <file>" comment: which
/// file it first came from.
pub(super) fn kept_origins(path: &Path) -> std::collections::HashMap<String, String> {
    let mut origins = std::collections::HashMap::new();
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut from: Option<&str> = None;
    for line in text.lines() {
        if let Some(f) = line.strip_prefix("# from ") {
            from = Some(f);
        } else if !line.starts_with('#') && !line.trim().is_empty() {
            if let Some(f) = from.take() {
                origins.insert(line.to_string(), f.to_string());
            }
        }
    }
    origins
}

/// Copies a file or a folder (recursively).
pub(super) fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, to).with_context(|| format!("Couldn't copy {}", from.display()))?;
    }
    Ok(())
}

/// Puts the world file, package.use and the rest of /etc/portage back as they were before this switch.
/// Used when emerge refuses or the user cancels before anything is installed.
pub(super) fn restore_files(root: &Path, backup: &Path) -> Result<()> {
    crate::profile::restore(root, backup)?;
    crate::make_conf::restore(root, backup)?;
    let world = portage::world_path(root);
    let saved = backup.join(WORLD_BACKUP);
    if saved.exists() {
        // Left alone when it's already the same (a write that failed left
        // it as it was): nothing to put back, and nothing to fill a full
        // disk with.
        if std::fs::read(&saved).ok() != std::fs::read(&world).ok() {
            crate::atomic::copy(&saved, &world).context("Couldn't put the world file back")?;
        }
    } else {
        let _ = std::fs::remove_file(&world);
    }
    let use_dir = portage::package_use_dir(root);
    if use_dir.is_dir() {
        std::fs::remove_dir_all(&use_dir)?;
    } else if use_dir.exists() {
        std::fs::remove_file(&use_dir)?;
    }
    let before = backup.join(USE_BEFORE);
    if before.exists() {
        copy_tree(&before, &use_dir).context("Couldn't put package.use back")?;
    }
    put_back(root, backup, portage::KEYWORDS_DIR, KEYWORDS_BEFORE)?;
    put_back(root, backup, portage::LICENSE_DIR, LICENSE_BEFORE)?;
    Ok(())
}

/// Takes the "before" copies of package.use, package.accept_keywords,
/// package.license and the world file, all of them before any is written.
/// `restore_files` reads a missing copy as "there was none" (and removes
/// what's there), so a copy that's missing only because the switch stopped
/// before reaching it would lose your files.
pub(super) fn back_up_package_files(root: &Path, backup: &Path) -> Result<()> {
    std::fs::create_dir_all(backup)
        .with_context(|| format!("Couldn't create {}", backup.display()))?;
    let copies = [
        (portage::PACKAGE_USE_DIR, USE_BEFORE),
        (portage::KEYWORDS_DIR, KEYWORDS_BEFORE),
        (portage::LICENSE_DIR, LICENSE_BEFORE),
        (portage::WORLD_FILE, WORLD_BACKUP),
    ];
    for (from, to) in copies {
        let (from, to) = (root.join(from), backup.join(to));
        // A copy left from an earlier try with the same name never counts.
        if to.is_dir() {
            std::fs::remove_dir_all(&to)?;
        } else if to.exists() {
            std::fs::remove_file(&to)?;
        }
        if from.exists() {
            copy_tree(&from, &to).with_context(|| {
                format!(
                    "Couldn't back up {} before changing it, so nothing was changed",
                    from.display()
                )
            })?;
        }
    }
    Ok(())
}

/// Puts `etc/portage/<name>` back as the backup's `before` copy has it
/// (or removes it, when there was none).
fn put_back(root: &Path, backup: &Path, dir: &str, before: &str) -> Result<()> {
    let path = root.join(dir);
    if path.is_dir() {
        std::fs::remove_dir_all(&path)?;
    } else if path.exists() {
        std::fs::remove_file(&path)?;
    }
    let saved = backup.join(before);
    if saved.exists() {
        let name = dir.rsplit('/').next().unwrap_or(dir);
        copy_tree(&saved, &path).with_context(|| format!("Couldn't put {name} back"))?;
    }
    Ok(())
}

/// Writes bunny's package.accept_keywords file from `[pkg] keywords`. Other
/// files there are left alone; a package.accept_keywords that's a single
/// file moves into the folder unchanged (`00-yours`), so bunny's file can sit
/// next to it.
pub(super) fn write_keywords(config: &Config, root: &Path) -> Result<()> {
    let text = (!config.keywords().is_empty()).then(|| portage::render_keywords(config));
    write_keywords_file(root, portage::BUNNY_KEYWORDS_FILE, text)?;
    Ok(())
}

/// Writes one of bunny's files in package.accept_keywords (or removes it,
/// for `None`). Says whether that changed anything.
pub(super) fn write_keywords_file(
    root: &Path,
    name: &'static str,
    text: Option<String>,
) -> Result<bool> {
    let path = root.join(portage::KEYWORDS_DIR).join(name);
    let changed = std::fs::read_to_string(path).ok() != text;
    write_owned(
        root,
        Owned {
            dir: portage::KEYWORDS_DIR,
            ours: name,
            kept: portage::KEPT_KEYWORDS_FILE,
        },
        text,
    )?;
    Ok(changed)
}

/// Writes bunny's package.license file from `[pkg] license` and `[system]
/// licenses`, the same way: other files there are left alone.
pub(super) fn write_licenses(config: &Config, root: &Path) -> Result<()> {
    let text = (!config.licenses().is_empty()).then(|| portage::render_licenses(config));
    write_owned(
        root,
        Owned {
            dir: portage::LICENSE_DIR,
            ours: portage::BUNNY_LICENSE_FILE,
            kept: portage::KEPT_LICENSE_FILE,
        },
        text,
    )
}

/// A folder in /etc/portage where bunny owns a file.
struct Owned {
    /// The folder, relative to the root.
    dir: &'static str,
    /// bunny's file in it.
    ours: &'static str,
    /// What a single file there is renamed to when it becomes a folder.
    kept: &'static str,
}

/// Writes bunny's file (or removes it, for `None`). The folder was backed
/// up first, by `back_up_package_files`.
fn write_owned(root: &Path, owned: Owned, text: Option<String>) -> Result<()> {
    let dir = root.join(owned.dir);
    let ours = dir.join(owned.ours);
    let Some(text) = text else {
        if ours.is_file() {
            std::fs::remove_file(&ours)?;
        }
        return Ok(());
    };
    let name = owned.dir.rsplit('/').next().unwrap_or(owned.dir);
    if dir.is_file() {
        let tmp = root.join(format!("etc/portage/.{name}.bunny-move"));
        std::fs::rename(&dir, &tmp)?;
        std::fs::create_dir_all(&dir)?;
        std::fs::rename(&tmp, dir.join(owned.kept))?;
    }
    std::fs::create_dir_all(&dir)?;
    crate::atomic::write(&ours, text).with_context(|| format!("Couldn't write {name}"))?;
    Ok(())
}
