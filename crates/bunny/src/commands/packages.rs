//! `bunny search`, `add` and `remove`: finding packages and editing the
//! config for you.

use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;

use super::switch::{switch_inner, Switched};
use super::{elevate, read_config_text};
use crate::{apply, edit, lock, repo, security};

/// What `bunny search` says when nothing matches.
fn nothing_found(packages: &[repo::Package], query: &str) -> String {
    let similar = repo::suggest(packages, query);
    if similar.is_empty() {
        format!("Nothing matches \"{query}\". Try a shorter or different word.\n")
    } else {
        format!(
            "Nothing matches \"{query}\".\n  Did you mean: {}?\n",
            similar.join(", ")
        )
    }
}

pub(crate) fn search_cmd(query: &str, root: &Path) -> anyhow::Result<ExitCode> {
    let packages = repo::all(root);
    if packages.is_empty() {
        anyhow::bail!(
            "Couldn't find any package repositories in {}.\n  \
             Sync them first: {} emerge --sync",
            root.join("var/db/repos").display(),
            security::admin()
        );
    }
    let results = repo::search(&packages, query);
    if results.is_empty() {
        print!("{}", nothing_found(&packages, query));
        return Ok(ExitCode::SUCCESS);
    }
    let installed: std::collections::BTreeSet<String> = lock::installed_packages(root)?
        .into_keys()
        .map(|k| k.split(':').next().unwrap_or(&k).to_string())
        .collect();
    const SHOWN: usize = 20;
    let width = results
        .iter()
        .take(SHOWN)
        .map(|p| p.name.len())
        .max()
        .unwrap_or(0);
    for p in results.iter().take(SHOWN) {
        let mark = if installed.contains(&p.name) {
            "  (installed)"
        } else {
            ""
        };
        println!(
            "  {:width$}  {}{mark}",
            p.name,
            p.description.as_deref().unwrap_or("")
        );
    }
    if results.len() > SHOWN {
        println!(
            "\n  …and {} more. Add another word to narrow it down.",
            results.len() - SHOWN
        );
    }
    println!("\nTo install one: bunny add <name>");
    Ok(ExitCode::SUCCESS)
}

/// The answer to "add this repository?": yes, no, or None to ask again
/// (Enter, or anything unclear). Never assumed either way.
fn repository_answer(answer: &str) -> Option<bool> {
    match answer.trim().to_lowercase().as_str() {
        "y" | "yes" => Some(true),
        "n" | "no" => Some(false),
        _ => None,
    }
}

/// What `bunny add` resolved: full names, plus repositories (and testing
/// versions) to add for packages that live outside Gentoo's own tree.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Resolved {
    pub names: Vec<String>,
    pub homes: Vec<crate::overlays::Home>,
}

/// Turns what the user typed into full package names, or explains why not.
/// For a well-known package that lives in another repository, says which and
/// asks whether to add it (`ask` gives the answer; Enter means no).
pub(crate) fn resolve_all(
    root: &Path,
    names: &[String],
    repositories: &[String],
    ask: &mut dyn FnMut(&str) -> anyhow::Result<bool>,
) -> anyhow::Result<Option<Resolved>> {
    let packages = repo::all(root);
    if packages.is_empty() {
        anyhow::bail!(
            "Couldn't find any package repositories in {}.\n  \
             Sync them first: {} emerge --sync",
            root.join("var/db/repos").display(),
            security::admin()
        );
    }
    // Repositories in the config that haven't been downloaded yet (added by
    // hand, or by a switch that stopped): their packages can't be looked up
    // until the switch downloads them.
    let pending: Vec<&str> = repositories
        .iter()
        .filter(|r| !root.join("var/db/repos").join(r).is_dir())
        .map(String::as_str)
        .collect();
    let mut resolved = Resolved::default();
    let mut ok = true;
    for name in names {
        let mut found = repo::resolve(&packages, name);
        // A known package from another repository can be on disk without
        // that repository being in the config (left by an earlier `bunny
        // add` that stopped): treat it as not found, so the config gets the
        // repository (and its testing versions) instead of a plan that
        // removes the repository the package comes from.
        if let repo::Resolved::Found(full) = &found {
            if crate::overlays::known_home(name).is_some_and(|h| {
                h.package == full.split(':').next().unwrap_or(full)
                    && !repositories.iter().any(|r| r == h.repository)
            }) {
                found = repo::Resolved::NotFound(Vec::new());
            }
        }
        match found {
            repo::Resolved::Found(full) => resolved.names.push(full),
            repo::Resolved::Ambiguous(options) => {
                ok = false;
                eprintln!("✗ Several packages are called \"{name}\". Pick one:");
                for option in options {
                    eprintln!("    bunny add {option}");
                }
            }
            repo::Resolved::NotFound(_) if crate::overlays::known_home(name).is_some() => {
                let home = crate::overlays::known_home(name).expect("checked");
                if repositories.iter().any(|r| r == home.repository) {
                    // Listed but not downloaded yet: the switch gets it.
                    resolved.names.push(home.package.to_string());
                    resolved.homes.push(home);
                    continue;
                }
                eprintln!(
                    "{}",
                    crate::progress::say(&format!(
                        "· {} isn't in Gentoo's own package tree. It's in the {} repository.",
                        home.package, home.repository
                    ))
                );
                for line in crate::overlays::trust_note(home.official).lines() {
                    eprintln!("  {line}");
                }
                if !home.testing.is_empty() {
                    eprintln!(
                        "  It only has testing versions there, so bunny also accepts those for:\n    {}",
                        home.testing.join(", ")
                    );
                }
                let question = format!(
                    "Add the {} repository to your config, and install {} from it? [y/n]",
                    home.repository, home.package
                );
                if ask(&question)? {
                    resolved.names.push(home.package.to_string());
                    resolved.homes.push(home);
                } else {
                    ok = false;
                }
            }
            repo::Resolved::NotFound(_)
                if !pending.is_empty() && crate::config::is_package_name(name) =>
            {
                // Maybe it's in one of those: the switch downloads them
                // first, then checks the name before installing anything.
                println!(
                    "{}",
                    crate::progress::say(&format!(
                        "· {name} isn't in the repositories downloaded so far. {} {} in your \
                         config but not downloaded yet; the switch downloads {} first and checks \
                         the name before installing anything.",
                        pending.join(", "),
                        if pending.len() == 1 { "is" } else { "are" },
                        if pending.len() == 1 { "it" } else { "them" },
                    ))
                );
                resolved.names.push(name.clone());
            }
            repo::Resolved::NotFound(similar) => {
                ok = false;
                eprintln!("✗ There's no package called \"{name}\".");
                if !similar.is_empty() {
                    eprintln!("  Did you mean: {}?", similar.join(", "));
                }
                let short = name.rsplit('/').next().unwrap_or(name);
                eprintln!("  Search for it with: bunny search {short}");
                eprintln!(
                    "{}",
                    crate::progress::say(
                        "  If it's in another repository (GURU, hyproverlay, …), add that \
                         repository to your config first: see \"Add a repository\" in the Guide, \
                         https://bunny-linux.github.io/bunny-linux/guide/tasks/repositories.html"
                    )
                );
                if !pending.is_empty() {
                    eprintln!(
                        "{}",
                        crate::progress::say(&format!(
                            "  {} isn't downloaded yet, so its packages can't be looked up by \
                             short name. Use the full name (category/name), or run `{} bunny \
                             switch` first to download it.",
                            pending.join(", "),
                            security::admin()
                        ))
                    );
                }
            }
        }
    }
    Ok(ok.then_some(resolved))
}

/// `eselect repository` works on Bunny too, but you don't need it: bunny adds
/// repositories itself. Said once, before adding it anyway.
fn eselect_repository_note(names: &[String]) -> Option<&'static str> {
    names
        .iter()
        .any(|n| n == "eselect-repository" || n == "app-eselect/eselect-repository")
        .then_some(
            "Note: you don't need eselect-repository on Bunny Linux. bunny adds repositories\n\
             itself: `bunny repo add <name>`, or `repositories` in bunny.toml, which also\n\
             brings them to your next computer. Repositories you add with eselect work too,\n\
             but they aren't in your config. Adding it anyway.\n",
        )
}

pub(crate) fn add_cmd(
    names: &[String],
    config: &Path,
    yes: bool,
    root: &Path,
) -> anyhow::Result<ExitCode> {
    let real_system = root == Path::new("/");
    if let Some(code) = elevate(real_system)? {
        return Ok(code);
    }
    if let Some(note) = eselect_repository_note(names) {
        println!("{note}");
    }
    let old = read_config_text(config)?;
    let listed = crate::config::Config::parse(&old)
        .map(|c| c.repositories)
        .unwrap_or_default();
    let mut ask = |q: &str| -> anyhow::Result<bool> {
        use std::io::Write;
        print!("{q} ");
        loop {
            std::io::stdout().flush()?;
            let Some(answer) = crate::interrupt::read_line()? else {
                println!("\n(No answer, so the repository wasn't added.)");
                return Ok(false);
            };
            match repository_answer(&answer) {
                Some(yes) => return Ok(yes),
                None => print!(
                    "Adding a repository is your call, so Enter doesn't pick for you.\n\
                     Type y to add it, or n to skip: "
                ),
            }
        }
    };
    let Some(found) = resolve_all(root, names, &listed, &mut ask)? else {
        eprintln!("Nothing was changed.");
        return Ok(super::your_input());
    };
    let mut text = old.clone();
    for home in &found.homes {
        text = edit::add_repository(&text, home.repository)?;
        for atom in home.testing {
            text = edit::set_keywords(&text, atom, &["~amd64"])?;
        }
    }
    let edited = edit::add_packages(&text, &found.names)?;
    for name in &edited.unchanged {
        println!("{name} is already in {}.", config.display());
    }
    if edited.changed.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    let repos: Vec<&str> = found.homes.iter().map(|h| h.repository).collect();
    if repos.is_empty() {
        println!(
            "Adding {} to {}.\n",
            edited.changed.join(", "),
            config.display()
        );
    } else {
        println!(
            "Adding {} (and the {} repository) to {}.\n",
            edited.changed.join(", "),
            repos.join(", "),
            config.display()
        );
    }
    edit_then_switch(config, &old, &edited.text, yes, root, false)
}

/// Why each of these Flatpak app IDs can't go into `[flatpak] apps`, in
/// plain words (empty when they all can): not an app ID, or installed from
/// somewhere the config can't install it from.
pub(crate) fn flatpak_refusals(
    ids: &[String],
    flatpak: &crate::flatpak::Flatpak,
    root: &Path,
) -> Vec<String> {
    let outside = crate::flatpak::outside(flatpak, root);
    let source = flatpak.source();
    let mut refusals = Vec::new();
    for id in ids {
        if !crate::flatpak::is_app_id(id) {
            refusals.push(format!(
                "\"{id}\" isn't a Flatpak app ID.\n  Use the app's ID: the last word of the \
                 install command on its page at https://flathub.org, like \"org.videolan.VLC\". \
                 For a Gentoo package, leave out --flatpak: bunny add {id}"
            ));
        } else if let Some(why) = outside
            .iter()
            .find(|o| &o.app == id)
            .and_then(|o| crate::flatpak::why_not_kept(o, &source))
        {
            refusals.push(why);
        }
    }
    refusals
}

/// `bunny add --flatpak`: apps into `[flatpak] apps`, then a switch. An app
/// that's already installed (from the COSMIC Store, `flatpak install`…)
/// isn't downloaded again, and stays yours: bunny never removes an app it
/// didn't install.
pub(crate) fn add_flatpak_cmd(
    ids: &[String],
    config: &Path,
    yes: bool,
    root: &Path,
) -> anyhow::Result<ExitCode> {
    // Mistyped IDs first, before asking for a password.
    let bad: Vec<String> = flatpak_refusals(ids, &Default::default(), Path::new("/nonexistent"));
    if !bad.is_empty() {
        for why in &bad {
            eprintln!("{}", crate::progress::say(&format!("✗ {why}")));
        }
        eprintln!("Nothing was changed.");
        return Ok(super::your_input());
    }
    let real_system = root == Path::new("/");
    if let Some(code) = elevate(real_system)? {
        return Ok(code);
    }
    let old = read_config_text(config)?;
    let flatpak = crate::config::Config::load(config)
        .map(|c| c.flatpak)
        .unwrap_or_default();
    let refusals = flatpak_refusals(ids, &flatpak, root);
    if !refusals.is_empty() {
        for why in &refusals {
            eprintln!("{}", crate::progress::say(&format!("✗ {why}")));
        }
        eprintln!("Nothing was changed.");
        return Ok(super::your_input());
    }
    let edited = edit::add_flatpak_apps(&old, ids)?;
    for id in &edited.unchanged {
        println!("{id} is already in [flatpak] apps in {}.", config.display());
    }
    if edited.changed.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    let installed = crate::flatpak::installed_apps(root);
    let (already, new): (Vec<&String>, Vec<&String>) = edited
        .changed
        .iter()
        .partition(|id| installed.contains(*id));
    if !already.is_empty() {
        let (is, it, comes) = if already.len() == 1 {
            ("is", "it", "it comes")
        } else {
            ("are", "them", "they come")
        };
        println!(
            "{}",
            crate::progress::say(&format!(
                "{} {is} already installed, so nothing is downloaded. From now on your config \
                 keeps {it}, so {comes} back on your next computer. bunny still never \
                 removes {it}: you installed {it}, not bunny.",
                join_names(&already),
            ))
        );
    }
    if !new.is_empty() {
        println!(
            "Adding {} to [flatpak] apps in {} (installed from {}).",
            join_names(&new),
            config.display(),
            flatpak.source()
        );
    }
    println!();
    edit_then_switch(config, &old, &edited.text, yes, root, false)
}

fn join_names(names: &[&String]) -> String {
    names
        .iter()
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn remove_cmd(
    names: &[String],
    config: &Path,
    yes: bool,
    root: &Path,
) -> anyhow::Result<ExitCode> {
    let real_system = root == Path::new("/");
    if let Some(code) = elevate(real_system)? {
        return Ok(code);
    }
    let old = read_config_text(config)?;
    let edited = edit::remove_packages(&old, names)?;
    for name in &edited.unchanged {
        println!(
            "\"{name}\" isn't in {}, so there's nothing to remove.",
            config.display()
        );
    }
    if edited.changed.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "Removing {} from {}.\n",
        edited.changed.join(", "),
        config.display()
    );
    edit_then_switch(config, &old, &edited.text, yes, root, true)
}

/// Saves the edited config and switches. If nothing gets applied (problems,
/// or the user says no), the old config is put back.
pub(crate) fn edit_then_switch(
    config: &Path,
    old: &str,
    new: &str,
    yes: bool,
    root: &Path,
    removing: bool,
) -> anyhow::Result<ExitCode> {
    // Before the very first switch, keep the config as it was, so undoing
    // that switch can put it back (later switches keep their own copy).
    if let Err(e) = crate::applied::save_before_first(root, config, old) {
        eprintln!(
            "{}",
            crate::progress::note(&format!(
                "couldn't keep a copy of the config from before this change ({e:#}). \
                 Undoing it will restore the system, but not bunny.toml."
            ))
        );
    }
    std::fs::write(config, new).with_context(|| format!("Couldn't write {}", config.display()))?;
    let result = switch_inner(config, yes, root, removing);
    let put_back = || {
        std::fs::write(config, old)
            .with_context(|| format!("Couldn't put {} back", config.display()))
    };
    match result {
        Ok(Switched::Applied) | Ok(Switched::NothingToDo) => Ok(ExitCode::SUCCESS),
        Ok(Switched::NotApplied(code)) => {
            put_back()?;
            println!(
                "{} is back as it was: anything bunny added to it during this command was taken out again.",
                config.display()
            );
            Ok(code)
        }
        Err(err) if apply::changed_nothing(&err) => {
            put_back()?;
            eprintln!("{}", crate::progress::say(&format!("✗ {err:#}")));
            println!(
                "{} is back as it was: anything bunny added to it during this command was taken out again.",
                config.display()
            );
            Ok(ExitCode::FAILURE)
        }
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_repo() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let cache = root
            .path()
            .join("var/db/repos/gentoo/metadata/md5-cache/app-misc");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("tmux-3.5"), "DESCRIPTION=Terminal multiplexer\n").unwrap();
        root
    }

    #[test]
    fn search_suggests_close_names_when_nothing_matches() {
        let repos = crate::repo::tests::fake_repos();
        let packages = repo::all(repos.path());
        let text = nothing_found(&packages, "firefx");
        assert!(text.contains("Did you mean: www-client/firefox"), "{text}");
        let text = nothing_found(&packages, "www-client/firefx");
        assert!(text.contains("Did you mean: www-client/firefox"), "{text}");
        // Nothing close: the old advice.
        let text = nothing_found(&packages, "qqqqqq");
        assert_eq!(
            text,
            "Nothing matches \"qqqqqq\". Try a shorter or different word.\n"
        );
        // Several words aren't a misspelled name.
        assert!(!nothing_found(&packages, "firefx browser").contains("Did you mean"));
    }

    #[test]
    fn enter_doesnt_answer_the_repository_question() {
        assert_eq!(repository_answer("y\n"), Some(true));
        assert_eq!(repository_answer(" Yes "), Some(true));
        assert_eq!(repository_answer("n"), Some(false));
        assert_eq!(repository_answer(""), None);
        assert_eq!(repository_answer("\n"), None);
        assert_eq!(repository_answer("bunny status"), None);
    }

    #[test]
    fn a_full_name_waits_for_a_repository_not_downloaded_yet() {
        // nwg-displays on the G16: GURU was in the config but not on disk
        // yet, so the first `bunny add` said the package doesn't exist.
        let root = fake_repo();
        let mut never = |_: &str| -> anyhow::Result<bool> { panic!("asked") };
        let found = resolve_all(
            root.path(),
            &["gui-apps/nwg-displays".into()],
            &["guru".into()],
            &mut never,
        )
        .unwrap()
        .unwrap();
        assert_eq!(found.names, ["gui-apps/nwg-displays"]);
        // A short name can't be looked up until it's there.
        assert!(resolve_all(
            root.path(),
            &["nwg-displays".into()],
            &["guru".into()],
            &mut never
        )
        .unwrap()
        .is_none());
        // Without a pending repository, a full name that isn't there is
        // still refused.
        assert!(resolve_all(
            root.path(),
            &["gui-apps/nwg-displays".into()],
            &[],
            &mut never
        )
        .unwrap()
        .is_none());
    }

    #[test]
    fn flatpak_ids_are_checked_before_anything_changes() {
        let root = tempfile::tempdir().unwrap();
        let flatpak = root.path().join("var/lib/flatpak");
        std::fs::create_dir_all(flatpak.join("repo")).unwrap();
        std::fs::write(
            flatpak.join("repo/config"),
            "[remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\n\n\
             [remote \"tool-origin\"]\nurl=\nxa.noenumerate=true\n",
        )
        .unwrap();
        for (app, remote) in [
            ("org.gnome.Calculator", "flathub"),
            ("org.example.Tool", "tool-origin"),
        ] {
            let stable = flatpak.join("app").join(app).join("x86_64/stable");
            std::fs::create_dir_all(stable.join("c0ffee")).unwrap();
            std::fs::write(stable.join("c0ffee/deploy"), format!("{remote}\0c0ffee\0")).unwrap();
            std::os::unix::fs::symlink("c0ffee", stable.join("active")).unwrap();
            std::os::unix::fs::symlink(
                "x86_64/stable",
                flatpak.join("app").join(app).join("current"),
            )
            .unwrap();
        }
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let none = crate::flatpak::Flatpak::default();
        // From Flathub, or not installed yet: fine.
        assert!(flatpak_refusals(
            &ids(&["org.gnome.Calculator", "org.videolan.VLC"]),
            &none,
            root.path()
        )
        .is_empty());
        // A package name, and an app installed from a file.
        let refused = flatpak_refusals(&ids(&["firefox", "org.example.Tool"]), &none, root.path());
        assert_eq!(refused.len(), 2, "{refused:#?}");
        assert!(
            refused[0].starts_with("\"firefox\" isn't a Flatpak app ID."),
            "{}",
            refused[0]
        );
        assert!(refused[0].contains("bunny add firefox"), "{}", refused[0]);
        assert!(
            refused[1].starts_with("org.example.Tool was installed from a file."),
            "{}",
            refused[1]
        );
    }

    #[test]
    fn a_package_missing_from_the_cache_is_still_found() {
        let root = fake_repo();
        std::fs::create_dir_all(root.path().join("var/db/repos/gentoo/app-misc/jq")).unwrap();
        let packages = repo::all(root.path());
        assert!(packages.iter().any(|p| p.name == "app-misc/jq"));
        let tmux = packages.iter().find(|p| p.name == "app-misc/tmux").unwrap();
        assert_eq!(tmux.description.as_deref(), Some("Terminal multiplexer"));
    }
}
