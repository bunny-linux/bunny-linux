//! `bunny repo`: add, list and remove package repositories (GURU,
//! hyproverlay, …) in `repositories`. It writes the same line you could
//! write by hand; the switch afterwards downloads or drops the repository.

use std::path::Path;
use std::process::ExitCode;

use super::packages::edit_then_switch;
use super::{elevate, read_config_text};
use crate::apply::SystemRunner;
use crate::config::Config;
use crate::{edit, overlays};

/// Gentoo's own tree is always there and isn't listed in `repositories`.
const GENTOO: &str = "gentoo";

pub(crate) fn repo_add(
    name: &str,
    config: &Path,
    yes: bool,
    root: &Path,
) -> anyhow::Result<ExitCode> {
    let real_system = root == Path::new("/");
    if let Some(code) = elevate(real_system)? {
        return Ok(code);
    }
    let old = read_config_text(config)?;
    if name == GENTOO {
        println!("Gentoo's own repository is always there; there's nothing to add.");
        return Ok(ExitCode::SUCCESS);
    }
    if listed(&old).iter().any(|r| r == name) {
        println!("The {name} repository is already in {}.", config.display());
        return Ok(ExitCode::SUCCESS);
    }
    // Check the name before touching the config. On a fake root (testing),
    // nothing is downloaded, so the check happens at the switch instead.
    if overlays::built_in(name).is_none() && real_system {
        let list = overlays::fetch_list(&mut SystemRunner)?;
        match list.iter().find(|l| l.name == name) {
            Some(found) => {
                // The description usually starts with the repository's own
                // name ("GURU: …"); don't say it twice. The plan shows the
                // trust note, so it isn't repeated here.
                let desc = found.description.trim();
                if desc.to_lowercase().starts_with(&name.to_lowercase()) {
                    println!("{desc}\n");
                } else {
                    println!("{name}: {desc}\n");
                }
            }
            None => {
                eprintln!(
                    "There's no repository called \"{name}\" in Gentoo's list of repositories.\n  \
                     Check the name at https://repos.gentoo.org (or gpo.zugaina.org, which \
                     shows which repository has a package).\n  Nothing was changed."
                );
                return Ok(super::your_input());
            }
        }
    }
    let new = edit::add_repository(&old, name)?;
    println!("Adding the {name} repository to {}.\n", config.display());
    edit_then_switch(config, &old, &new, yes, root, false)
}

pub(crate) fn repo_remove(
    name: &str,
    config: &Path,
    yes: bool,
    root: &Path,
) -> anyhow::Result<ExitCode> {
    let real_system = root == Path::new("/");
    if let Some(code) = elevate(real_system)? {
        return Ok(code);
    }
    let old = read_config_text(config)?;
    if !listed(&old).iter().any(|r| r == name) {
        println!(
            "The {name} repository isn't in {}, so there's nothing to remove.",
            config.display()
        );
        return Ok(ExitCode::SUCCESS);
    }
    let from_it = installed_from(root, name);
    if !from_it.is_empty() {
        println!(
            "These installed packages came from {name}:\n{}\n\
             Without the repository they can't be updated or reinstalled. Remove them \
             first with `bunny remove`, or keep the repository.\n",
            from_it
                .iter()
                .map(|p| format!("  {p}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    let new = edit::remove_repository(&old, name)?;
    println!(
        "Removing the {name} repository from {}.\n",
        config.display()
    );
    edit_then_switch(config, &old, &new, yes, root, true)
}

pub(crate) fn repo_list(config: &Path, root: &Path) -> anyhow::Result<ExitCode> {
    let text = read_config_text(config)?;
    let names = listed(&text);
    println!("Package repositories in {}:", config.display());
    println!("  gentoo (Gentoo's own, always there)");
    for name in &names {
        let state = if root.join("var/db/repos").join(name).is_dir() {
            "downloaded"
        } else {
            "not downloaded yet: the next switch gets it"
        };
        println!("  {name} ({state})");
    }
    if names.is_empty() {
        println!("\nNo others. Add one with `bunny repo add <name>`.");
    }
    Ok(ExitCode::SUCCESS)
}

fn listed(text: &str) -> Vec<String> {
    Config::parse(text)
        .map(|c| c.repositories)
        .unwrap_or_default()
}

/// Installed packages (`category/name`) that came from a repository,
/// from `/var/db/pkg/*/*/repository`.
pub(crate) fn installed_from(root: &Path, repo: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(cats) = std::fs::read_dir(root.join("var/db/pkg")) else {
        return out;
    };
    for cat in cats.flatten() {
        let Ok(pkgs) = std::fs::read_dir(cat.path()) else {
            continue;
        };
        for pkg in pkgs.flatten() {
            let Ok(from) = std::fs::read_to_string(pkg.path().join("repository")) else {
                continue;
            };
            if from.trim() == repo {
                let full = format!(
                    "{}/{}",
                    cat.file_name().to_string_lossy(),
                    pkg.file_name().to_string_lossy()
                );
                out.push(
                    crate::import::strip_version(&full)
                        .unwrap_or(&full)
                        .to_string(),
                );
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_came_from_a_repository() {
        let dir = tempfile::tempdir().unwrap();
        let put = |p: &str, repo: &str| {
            let d = dir.path().join("var/db/pkg").join(p);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("repository"), format!("{repo}\n")).unwrap();
        };
        put("gui-wm/mangowm-0.10.2", "guru");
        put("gui-libs/scenefx-0.4.1", "guru");
        put("app-misc/tmux-3.5", "gentoo");
        assert_eq!(
            installed_from(dir.path(), "guru"),
            ["gui-libs/scenefx", "gui-wm/mangowm"]
        );
        assert!(installed_from(dir.path(), "hyproverlay").is_empty());
    }

    #[test]
    fn lists_what_the_config_names() {
        assert_eq!(
            listed("repositories = [\"guru\", \"hyproverlay\"]\n"),
            ["guru", "hyproverlay"]
        );
        assert!(listed("").is_empty());
    }
}
