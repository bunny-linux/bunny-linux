//! `[flatpak]`: desktop apps from Flathub, listed in `bunny.toml`.
//!
//! System-wide and convergent (DESIGN.md, "Flatpak in bunny.toml"): bunny
//! installs the apps it lists into `/var/lib/flatpak` and removes the ones
//! *it* installed once they leave the list. Apps you install yourself, and
//! every `--user` app in your home folder, are left alone. `/var/lib/flatpak`
//! is inside `@`, so a generation holds the apps as they were and undo puts
//! them back with everything else.
//!
//! The plan reads the system's files directly (which apps have a `current`
//! deployment, which remotes `repo/config` names), so it works on a fake
//! root and without root rights. bunny keeps its own list of the apps it
//! installed in [`RECORD`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::apply::Runner;
use crate::config::Problem;
use crate::lines_to_write::{shown, Lists};
use crate::place::Key;

/// The package a non-empty `apps` adds.
pub const PACKAGE: &str = "sys-apps/flatpak";
/// The remote apps come from when `remotes` isn't set.
pub const FLATHUB: &str = "flathub";
pub const FLATHUB_URL: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";
/// System-wide Flatpaks, relative to the root.
pub const SYSTEM_DIR: &str = "var/lib/flatpak";
/// The apps bunny installed, one ID per line.
pub const RECORD: &str = "var/lib/bunny/flatpak-apps";

#[derive(Debug, Default, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Flatpak {
    /// Apps to install system-wide, by their ID (`org.videolan.VLC`).
    #[serde(default)]
    pub apps: Vec<String>,
    /// Where apps come from: name → address (a `.flatpakrepo` file or a
    /// repository). Flathub when not set.
    #[serde(default)]
    pub remotes: Option<BTreeMap<String, String>>,
}

impl Flatpak {
    /// The remotes in effect: the config's, or Flathub.
    pub fn remotes(&self) -> BTreeMap<String, String> {
        self.remotes
            .clone()
            .unwrap_or_else(|| BTreeMap::from([(FLATHUB.to_string(), FLATHUB_URL.to_string())]))
    }

    /// The remote apps are installed from: Flathub when it's among the
    /// remotes, otherwise the first by name.
    pub fn source(&self) -> String {
        let remotes = self.remotes();
        if remotes.contains_key(FLATHUB) {
            return FLATHUB.to_string();
        }
        remotes
            .into_keys()
            .next()
            .unwrap_or_else(|| FLATHUB.to_string())
    }

    /// Flatpak itself, when there's an app to install.
    pub fn packages(&self) -> Vec<&'static str> {
        if self.apps.is_empty() {
            Vec::new()
        } else {
            vec![PACKAGE]
        }
    }

    /// What `bunny check` finds wrong.
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        for app in &self.apps {
            if !is_app_id(app) {
                problems.push(Problem {
                    what: format!("\"{app}\" in [flatpak] apps isn't a Flatpak app ID."),
                    fix: "Use the app's ID: the last word of the install command on the app's \
                          page at https://flathub.org, like \"org.videolan.VLC\" (three or more \
                          parts separated by dots, no spaces)."
                        .into(),
                    at: Key::item(&["flatpak", "apps"], app),
                });
            }
        }
        let mut seen = BTreeSet::new();
        for app in &self.apps {
            if !seen.insert(app) {
                problems.push(Problem {
                    what: format!("\"{app}\" is listed twice in [flatpak] apps."),
                    fix: "Remove one of them.".into(),
                    at: Key::item(&["flatpak", "apps"], app),
                });
            }
        }
        if let Some(remotes) = &self.remotes {
            if remotes.is_empty() {
                problems.push(Problem {
                    what: "`remotes` in [flatpak] is empty, so there's nowhere to get apps from."
                        .into(),
                    fix: format!(
                        "Remove the line to use Flathub, or name one: \
                         remotes = {{ flathub = \"{FLATHUB_URL}\" }}"
                    ),
                    at: Key::entry(&["flatpak", "remotes"]),
                });
            }
            for (name, address) in remotes {
                if !is_remote_name(name) {
                    problems.push(Problem {
                        what: format!("\"{name}\" in [flatpak] remotes isn't a remote name."),
                        fix: "Use letters, digits, '-', '_' and '.', like \"flathub\".".into(),
                        at: Key::entry(&["flatpak", "remotes", name]),
                    });
                }
                if !is_address(address) {
                    problems.push(Problem {
                        what: format!(
                            "The address of \"{name}\" in [flatpak] remotes, \"{address}\", \
                             isn't a web address."
                        ),
                        fix: format!(
                            "Use the address the app's maker gives, starting with https://, \
                             like \"{FLATHUB_URL}\"."
                        ),
                        at: Key::entry(&["flatpak", "remotes", name]),
                    });
                }
            }
        }
        problems
    }
}

/// Flatpak's rules for an app ID: three or more parts separated by dots,
/// each starting with a letter or `_` and made of letters, digits and `_`
/// (`-` is allowed too, but not in the first part), 255 characters at most.
pub fn is_app_id(s: &str) -> bool {
    if s.is_empty() || s.len() > 255 {
        return false;
    }
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() >= 3
        && parts.iter().enumerate().all(|(i, part)| {
            let mut chars = part.chars();
            matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || (c == '-' && i > 0))
        })
}

fn is_remote_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn is_address(s: &str) -> bool {
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"));
    matches!(rest, Some(r) if !r.is_empty() && !r.contains(char::is_whitespace))
}

/// System-wide apps installed now: folders in `/var/lib/flatpak/app` with a
/// `current` deployment.
pub fn installed_apps(root: &Path) -> BTreeSet<String> {
    let Ok(entries) = std::fs::read_dir(root.join(SYSTEM_DIR).join("app")) else {
        return BTreeSet::new();
    };
    entries
        .flatten()
        .filter(|e| std::fs::symlink_metadata(e.path().join("current")).is_ok())
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .collect()
}

/// The system-wide remotes, from `/var/lib/flatpak/repo/config`
/// (`[remote "flathub"]` sections).
pub fn configured_remotes(root: &Path) -> BTreeSet<String> {
    remote_addresses(root).into_keys().collect()
}

/// The system-wide remotes and their addresses (`url=` in each `[remote
/// "…"]` section of `/var/lib/flatpak/repo/config`). A bundle file's remote
/// has an empty address, or none.
pub fn remote_addresses(root: &Path) -> BTreeMap<String, String> {
    let Ok(text) = std::fs::read_to_string(root.join(SYSTEM_DIR).join("repo/config")) else {
        return BTreeMap::new();
    };
    let mut remotes = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            current = line
                .strip_prefix("[remote \"")
                .and_then(|l| l.strip_suffix("\"]"))
                .map(String::from);
            if let Some(name) = &current {
                remotes.insert(name.clone(), String::new());
            }
        } else if let (Some(name), Some(url)) = (&current, line.strip_prefix("url=")) {
            remotes.insert(name.clone(), url.trim().to_string());
        }
    }
    remotes
}

/// The remote a system-wide app was installed from. Flatpak writes it first
/// in the deployment's `deploy` file (a GVariant whose first field is the
/// origin, ending in a zero byte); when that can't be read, the remote whose
/// downloaded refs (`repo/refs/remotes/<remote>/app/<ID>`) have the app.
pub fn origin_of(root: &Path, app: &str) -> Option<String> {
    let dir = root.join(SYSTEM_DIR);
    if let Ok(bytes) = std::fs::read(dir.join("app").join(app).join("current/active/deploy")) {
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(0);
        if let Ok(name) = std::str::from_utf8(&bytes[..end]) {
            if !name.is_empty() && is_remote_name(name) {
                return Some(name.to_string());
            }
        }
    }
    let mut found: Vec<String> = std::fs::read_dir(dir.join("repo/refs/remotes"))
        .ok()?
        .flatten()
        .filter(|e| e.path().join("app").join(app).is_dir())
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .collect();
    found.sort();
    // Two remotes with the same app: can't tell which one it came from.
    (found.len() == 1).then(|| found.remove(0))
}

/// Where a system-wide app that isn't in the config came from, which
/// decides whether the config can keep it (DESIGN.md, "Apps installed
/// outside the config").
#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    /// The remote bunny installs the config's apps from (Flathub unless
    /// `remotes` says otherwise): one line in `apps` keeps it.
    Source,
    /// Another remote with a web address: a developer's own repository, or
    /// a `.flatpakref` file that added one. `listed`: the config's
    /// `remotes` already name it.
    Repository {
        remote: String,
        url: String,
        listed: bool,
    },
    /// A bundle file (`flatpak install something.flatpak`) with no
    /// repository to update from.
    Bundle { remote: String },
    /// A repository in a folder on this computer (`file://`).
    Local { remote: String, url: String },
    /// bunny couldn't tell.
    Unknown,
}

/// A system-wide app that isn't in `[flatpak] apps` and that bunny didn't
/// install.
#[derive(Debug, Clone, PartialEq)]
pub struct Outside {
    pub app: String,
    pub origin: Origin,
}

/// Where `app`, installed system-wide, came from, as seen from `flatpak`'s
/// config.
fn classify(
    flatpak: &Flatpak,
    app: &str,
    root: &Path,
    addresses: &BTreeMap<String, String>,
) -> Origin {
    let Some(remote) = origin_of(root, app) else {
        return Origin::Unknown;
    };
    if remote == flatpak.source() {
        return Origin::Source;
    }
    let url = addresses.get(&remote).cloned().unwrap_or_default();
    if is_address(&url) {
        Origin::Repository {
            listed: flatpak.remotes().contains_key(&remote),
            remote,
            url,
        }
    } else if url.starts_with("file://") {
        Origin::Local { remote, url }
    } else if addresses.contains_key(&remote) {
        Origin::Bundle { remote }
    } else {
        Origin::Unknown
    }
}

/// System-wide apps installed outside the config: not in `apps`, and not
/// installed by bunny (those are the plan's to remove). Never changes
/// anything.
pub fn outside(flatpak: &Flatpak, root: &Path) -> Vec<Outside> {
    let ours = recorded(root);
    let addresses = remote_addresses(root);
    installed_apps(root)
        .into_iter()
        .filter(|a| !ours.contains(a) && !flatpak.apps.contains(a))
        .map(|app| Outside {
            origin: classify(flatpak, &app, root, &addresses),
            app,
        })
        .collect()
}

/// Why this app can't simply be added to `apps`, in plain words; `None`
/// when it can (it comes from the config's own remote).
pub fn why_not_kept(outside: &Outside, source: &str) -> Option<String> {
    let app = &outside.app;
    match &outside.origin {
        Origin::Source => None,
        Origin::Repository {
            remote,
            url,
            listed: true,
        } => Some(format!(
            "{app} comes from {remote} ({url}). Your config lists that remote, but bunny \
             installs every app from {source} for now, so it can't keep this one in [flatpak] \
             apps yet (a remote per app is planned). It keeps working, and it isn't removed."
        )),
        Origin::Repository {
            remote,
            url,
            listed: false,
        } => Some(format!(
            "{app} comes from {remote} ({url}), its maker's own repository, which your config \
             doesn't list. bunny installs every app from {source} for now, so it can't keep \
             this one in [flatpak] apps yet (planned), and it won't come to your next computer. \
             It keeps working, and it isn't removed."
        )),
        Origin::Bundle { .. } => Some(format!(
            "{app} was installed from a file. It won't update unless its maker set up a \
             repository, and installing from your config won't bring it back. Keep the file, \
             or ask the maker whether they have a repository."
        )),
        Origin::Local { url, .. } => Some(format!(
            "{app} comes from a folder on this computer ({url}), so it won't come to your next \
             computer, and it only updates when that folder does. It keeps working, and it \
             isn't removed."
        )),
        Origin::Unknown => Some(format!(
            "bunny couldn't tell where {app} came from. `flatpak info --system {app}` shows it \
             (the \"Origin\" line). It keeps working, and it isn't removed."
        )),
    }
}

/// The apps bunny installed (its record), whether or not they're still there.
pub fn recorded(root: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(root.join(RECORD))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

/// What a switch would do with Flatpak apps.
#[derive(Debug, Default, PartialEq, Clone)]
pub struct Changes {
    /// Remotes to add first: (name, address).
    pub add_remotes: Vec<(String, String)>,
    /// Apps to install, from [`Changes::source`].
    pub install: Vec<String>,
    /// Apps bunny installed that the config no longer lists.
    pub remove: Vec<String>,
    /// The remote new apps come from.
    pub source: String,
    /// System-wide apps bunny didn't install and the config doesn't list:
    /// left alone.
    pub left_alone: Vec<String>,
    /// Flatpak itself is being removed while these apps (not bunny's) still
    /// need it.
    pub stranded: Vec<String>,
}

impl Changes {
    /// Nothing for a switch to do (the notes don't count).
    pub fn is_empty(&self) -> bool {
        self.add_remotes.is_empty() && self.install.is_empty() && self.remove.is_empty()
    }
}

/// Compares `[flatpak]` with the system at `root`. `removing_flatpak`: the
/// plan removes Flatpak itself (no apps left in the config).
pub fn changes(flatpak: &Flatpak, root: &Path, removing_flatpak: bool) -> Changes {
    let installed = installed_apps(root);
    let ours = recorded(root);
    let wanted: BTreeSet<&String> = flatpak.apps.iter().collect();
    let have_remotes = configured_remotes(root);

    let install: Vec<String> = flatpak
        .apps
        .iter()
        .filter(|a| !installed.contains(*a))
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let add_remotes = if flatpak.apps.is_empty() {
        Vec::new()
    } else {
        flatpak
            .remotes()
            .into_iter()
            .filter(|(name, _)| !have_remotes.contains(name))
            .collect()
    };
    let remove: Vec<String> = installed
        .iter()
        .filter(|a| ours.contains(*a) && !wanted.contains(a))
        .cloned()
        .collect();
    let left_alone: Vec<String> = installed
        .iter()
        .filter(|a| !ours.contains(*a) && !wanted.contains(a))
        .cloned()
        .collect();
    let stranded = if removing_flatpak {
        left_alone.clone()
    } else {
        Vec::new()
    };
    Changes {
        add_remotes,
        install,
        remove,
        source: flatpak.source(),
        left_alone,
        stranded,
    }
}

/// The command, pointed at `root`'s system-wide Flatpaks when that isn't
/// `/` (a test root).
fn command(root: &Path, args: &[&str]) -> Vec<String> {
    let mut cmd = Vec::new();
    if root != Path::new("/") {
        cmd.push("env".to_string());
        cmd.push(format!(
            "FLATPAK_SYSTEM_DIR={}",
            root.join(SYSTEM_DIR).display()
        ));
    }
    cmd.push("flatpak".to_string());
    cmd.extend(args.iter().map(|s| s.to_string()));
    cmd
}

/// The last thing Flatpak said, for an explanation.
fn last_words(said: &str) -> String {
    said.lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("(nothing)")
        .to_string()
}

/// Runs the changes: remotes, then installs, then removals (before
/// emerge's cleanup, which may take Flatpak itself away). A failure is a
/// note, never a stop: the rest of the switch is already done, and the next
/// switch tries again. Returns the notes.
pub fn apply(changes: &Changes, root: &Path, runner: &mut dyn Runner) -> Result<Vec<String>> {
    let mut notes = Vec::new();
    if changes.is_empty() {
        return Ok(notes);
    }
    if !runner.dry() && !root.join("usr/bin/flatpak").exists() {
        notes.push(format!(
            "Flatpak ({PACKAGE}) isn't installed, so the Flatpak apps weren't changed. \
             It should have been installed with the packages: check that `{PACKAGE}` is in \
             `bunny plan`'s list, then run `bunny switch` again."
        ));
        return Ok(notes);
    }
    let mut remotes_ok = true;
    for (name, address) in &changes.add_remotes {
        let (ok, said) = runner.run_quiet(
            &command(
                root,
                &["remote-add", "--system", "--if-not-exists", name, address],
            ),
            &mut |_| {},
        )?;
        if ok {
            if !runner.dry() {
                println!("  ✓ Flatpak can now install apps from {name}.");
            }
        } else {
            remotes_ok = false;
            notes.push(format!(
                "Couldn't add the Flatpak remote {name} ({address}), so no Flatpak apps were \
                 installed. Flatpak said: {}\n  Check the address and the network, then run \
                 `bunny switch` again.",
                last_words(&said)
            ));
        }
    }

    let mut installed = Vec::new();
    if remotes_ok {
        for app in &changes.install {
            let mut ticker = crate::progress::Ticker::new();
            ticker.step(
                &format!("Installing {app} (Flatpak, from {})", changes.source),
                None,
                None,
            );
            let (ok, said) = runner.run_quiet(
                &command(
                    root,
                    &[
                        "install",
                        "--system",
                        "--noninteractive",
                        &changes.source,
                        app,
                    ],
                ),
                &mut |_| {},
            )?;
            ticker.finish();
            if ok {
                if !runner.dry() {
                    println!("  ✓ Installed {app} (Flatpak).");
                }
                installed.push(app.clone());
            } else {
                notes.push(format!(
                    "Couldn't install the Flatpak app {app} from {}. Flatpak said: {}\n  \
                     Check the ID on the app's page at https://flathub.org (it's in the \
                     install command), and the network. The rest of the switch is done; \
                     `bunny switch` tries again.",
                    changes.source,
                    last_words(&said)
                ));
            }
        }
    }

    let mut removed = Vec::new();
    for app in &changes.remove {
        let (ok, said) = runner.run_quiet(
            &command(root, &["uninstall", "--system", "--noninteractive", app]),
            &mut |_| {},
        )?;
        if ok {
            if !runner.dry() {
                println!("  ✓ Removed {app} (Flatpak).");
            }
            removed.push(app.clone());
        } else {
            notes.push(format!(
                "Couldn't remove the Flatpak app {app}. Flatpak said: {}\n  It stays \
                 installed; `bunny switch` tries again.",
                last_words(&said)
            ));
        }
    }
    if !removed.is_empty() {
        // Runtimes only the removed apps used. Flatpak keeps any that
        // another app, or you, still need.
        let (ok, _) = runner.run_quiet(
            &command(
                root,
                &["uninstall", "--system", "--noninteractive", "--unused"],
            ),
            &mut |_| {},
        )?;
        if !ok {
            notes.push(format!(
                "Runtimes the removed Flatpak apps used are still there. To remove them: \
                 {} flatpak uninstall --system --unused",
                crate::security::admin()
            ));
        }
    }

    if !runner.dry() && (!installed.is_empty() || !removed.is_empty()) {
        let mut record = recorded(root);
        record.extend(installed);
        for app in &removed {
            record.remove(app);
        }
        write_record(root, &record)?;
    }
    Ok(notes)
}

fn write_record(root: &Path, apps: &BTreeSet<String>) -> Result<()> {
    let path = root.join(RECORD);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Couldn't create {}", parent.display()))?;
    }
    let mut text = String::from(
        "# Flatpak apps bunny installed from [flatpak] apps in bunny.toml.\n\
         # bunny removes these (and only these) when they leave the list.\n",
    );
    for app in apps {
        text.push_str(app);
        text.push('\n');
    }
    crate::atomic::write(&path, text).with_context(|| format!("Couldn't write {}", path.display()))
}

/// The plan's lines for these changes (empty when there's nothing to say).
pub fn render(changes: &Changes, lists: &Lists) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    if !changes.add_remotes.is_empty() {
        out.push_str("Flatpak remotes to add ([flatpak]):\n");
        for (name, address) in &changes.add_remotes {
            let _ = writeln!(out, "  + {name} ({address})");
        }
        out.push('\n');
    }
    if !changes.install.is_empty() {
        let _ = writeln!(
            out,
            "Flatpak apps to install ([flatpak] apps, from {}, for every user):",
            changes.source
        );
        for app in &changes.install {
            let _ = writeln!(out, "  + {app}");
        }
        out.push_str(
            "  The first app also downloads the runtime it's built on (often a few\n  \
             hundred MB).\n\n",
        );
    }
    if !changes.remove.is_empty() {
        // Short lines: the plan is wrapped to the terminal's width, and a
        // heading cut in two reads badly (and can't be searched for).
        out.push_str("Flatpak apps to remove (no longer in [flatpak] apps):\n");
        for app in &changes.remove {
            let _ = writeln!(out, "  - {app}");
        }
        out.push_str(
            "  bunny installed them, so it removes them. Their settings in your home\n  \
             folder (~/.var/app) are kept.\n\n",
        );
    }
    if !changes.stranded.is_empty() {
        let _ = writeln!(
            out,
            "⚠ Flatpak itself ({PACKAGE}) leaves with the last app in [flatpak]\n  \
             apps, but these Flatpak apps you installed yourself still need it:\n  {}\n{}",
            changes.stranded.join(", "),
            shown(
                "To keep them working",
                &lists.add_to("packages", &[PACKAGE.to_string()])
            )
        );
    }
    if !changes.left_alone.is_empty() && changes.stranded.is_empty() {
        out.push_str("Also installed, but not in your config's [flatpak] apps (left alone):\n");
        for app in &changes.left_alone {
            let _ = writeln!(out, "  · {app}");
        }
        out.push_str(
            "  `bunny status` says where each came from, and how to keep it in your\n  \
             config.\n\n",
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A system-wide app with its `current` link, as Flatpak leaves it.
    fn install(root: &Path, app: &str) {
        let dir = root.join(SYSTEM_DIR).join("app").join(app);
        std::fs::create_dir_all(dir.join("x86_64/stable")).unwrap();
        std::os::unix::fs::symlink("x86_64/stable", dir.join("current")).unwrap();
    }

    fn parse(text: &str) -> Flatpak {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn app_ids() {
        assert!(is_app_id("org.videolan.VLC"));
        assert!(is_app_id("com.valvesoftware.Steam"));
        assert!(is_app_id("io.github.some_one.My-App"));
        assert!(!is_app_id("vlc"));
        assert!(!is_app_id("org.videolan"));
        assert!(!is_app_id("org.videolan.VLC "));
        assert!(!is_app_id("org..VLC"));
        assert!(!is_app_id("org.1videolan.VLC"));
        assert!(!is_app_id("my-org.videolan.VLC"));
        assert!(!is_app_id("media-video/vlc"));
    }

    #[test]
    fn flathub_unless_told_otherwise() {
        let f = parse(r#"apps = ["org.videolan.VLC"]"#);
        assert_eq!(f.remotes()[FLATHUB], FLATHUB_URL);
        assert_eq!(f.source(), "flathub");
        assert_eq!(f.packages(), vec![PACKAGE]);
        assert!(f.problems().is_empty());

        let own = parse(
            r#"apps = ["org.example.App"]
               remotes = { example = "https://example.org/repo/example.flatpakrepo" }"#,
        );
        assert_eq!(own.source(), "example");
        assert!(!own.remotes().contains_key(FLATHUB));
        assert!(Flatpak::default().packages().is_empty());
    }

    #[test]
    fn checks_ids_remotes_and_duplicates() {
        let f = parse(
            r#"apps = ["vlc", "org.videolan.VLC", "org.videolan.VLC"]
               remotes = { "bad name" = "ftp://x", ok = "https://example.org/repo" }"#,
        );
        let text: Vec<String> = f.problems().iter().map(|p| p.what.clone()).collect();
        assert_eq!(text.len(), 4, "{text:#?}");
        assert!(text[0].contains("\"vlc\" in [flatpak] apps isn't a Flatpak app ID"));
        assert!(text[1].contains("listed twice"));
        assert!(text[2].contains("\"bad name\""));
        assert!(text[3].contains("isn't a web address"));

        let empty = parse(r#"remotes = {}"#);
        assert!(empty.problems()[0]
            .what
            .contains("nowhere to get apps from"));
    }

    #[test]
    fn reads_the_system() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(installed_apps(root).is_empty());
        install(root, "org.videolan.VLC");
        // A folder without a deployment (left half-removed) isn't installed.
        std::fs::create_dir_all(root.join(SYSTEM_DIR).join("app/org.gone.App")).unwrap();
        assert_eq!(
            installed_apps(root),
            BTreeSet::from(["org.videolan.VLC".to_string()])
        );
        write(
            root,
            "var/lib/flatpak/repo/config",
            "[core]\nrepo_version=1\n\n[remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\n",
        );
        assert_eq!(
            configured_remotes(root),
            BTreeSet::from(["flathub".to_string()])
        );
    }

    #[test]
    fn installs_what_is_missing_and_adds_flathub() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        install(root, "org.videolan.VLC");
        let f = parse(r#"apps = ["org.videolan.VLC", "com.valvesoftware.Steam"]"#);
        let c = changes(&f, root, false);
        assert_eq!(c.install, vec!["com.valvesoftware.Steam"]);
        assert_eq!(
            c.add_remotes,
            vec![(FLATHUB.to_string(), FLATHUB_URL.to_string())]
        );
        assert!(c.remove.is_empty());
        let text = render(&c, &Lists::default());
        assert!(
            text.contains("Flatpak apps to install ([flatpak] apps, from flathub, for every user):\n  + com.valvesoftware.Steam"),
            "{text}"
        );
        assert!(text.contains("+ flathub (https://dl.flathub.org"), "{text}");
        assert!(text.lines().all(|l| l.chars().count() <= 76), "{text}");

        // Once Flathub is set up, it isn't added again.
        write(
            root,
            "var/lib/flatpak/repo/config",
            "[remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\n",
        );
        assert!(changes(&f, root, false).add_remotes.is_empty());
    }

    #[test]
    fn removes_only_what_bunny_installed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        install(root, "org.videolan.VLC");
        install(root, "com.yours.Handmade");
        write(root, RECORD, "# comment\norg.videolan.VLC\n");
        let c = changes(&Flatpak::default(), root, false);
        assert_eq!(c.remove, vec!["org.videolan.VLC"]);
        assert_eq!(c.left_alone, vec!["com.yours.Handmade"]);
        assert!(c.add_remotes.is_empty(), "no apps, no remote needed");
        let text = render(&c, &Lists::default());
        assert!(
            text.contains(
                "Flatpak apps to remove (no longer in [flatpak] apps):\n  - org.videolan.VLC\n  \
                 bunny installed them, so it removes them."
            ),
            "{text}"
        );
        // The plan is wrapped to the terminal: no line may need it.
        assert!(text.lines().all(|l| l.chars().count() <= 76), "{text}");
        assert!(text.contains("  · com.yours.Handmade"), "{text}");
        assert!(text.contains("left alone"), "{text}");

        // Flatpak itself is leaving: say the hand-installed app needs it.
        let c = changes(&Flatpak::default(), root, true);
        assert_eq!(c.stranded, vec!["com.yours.Handmade"]);
        let text = render(&c, &Lists::default());
        assert!(
            text.contains("⚠ Flatpak itself (sys-apps/flatpak)"),
            "{text}"
        );
        assert!(text.lines().all(|l| l.chars().count() <= 76), "{text}");
        assert!(
            text.contains("\n    packages = [\n        \"sys-apps/flatpak\",\n    ]\n"),
            "{text}"
        );
    }

    #[test]
    fn nothing_to_do_when_everything_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        install(root, "org.videolan.VLC");
        write(
            root,
            "var/lib/flatpak/repo/config",
            "[remote \"flathub\"]\n",
        );
        let c = changes(&parse(r#"apps = ["org.videolan.VLC"]"#), root, false);
        assert!(c.is_empty(), "{c:#?}");
        assert_eq!(render(&c, &Lists::default()), "");
    }

    /// Records commands; fails the ones containing `fail`.
    #[derive(Default)]
    struct Recorder {
        commands: Vec<String>,
        fail: Option<&'static str>,
    }

    impl Runner for Recorder {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            let line = cmd.join(" ");
            let ok = self.fail.is_none_or(|f| !line.contains(f));
            self.commands.push(line);
            Ok(ok)
        }
        fn run_quiet(
            &mut self,
            cmd: &[String],
            _on_line: &mut dyn FnMut(&str),
        ) -> Result<(bool, String)> {
            let ok = self.run(cmd)?;
            Ok((
                ok,
                if ok {
                    String::new()
                } else {
                    "error: No remote refs found for ‘org.nope.App’\n".into()
                },
            ))
        }
    }

    #[test]
    fn a_switch_installs_removes_and_records() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        install(root, "org.old.App");
        write(root, RECORD, "org.old.App\n");
        write(root, "usr/bin/flatpak", "");
        let c = changes(&parse(r#"apps = ["org.videolan.VLC"]"#), root, false);
        let mut runner = Recorder::default();
        let notes = apply(&c, root, &mut runner).unwrap();
        assert!(notes.is_empty(), "{notes:#?}");
        let sys = format!("env FLATPAK_SYSTEM_DIR={}", root.join(SYSTEM_DIR).display());
        assert_eq!(
            runner.commands,
            vec![
                format!("{sys} flatpak remote-add --system --if-not-exists flathub {FLATHUB_URL}"),
                format!("{sys} flatpak install --system --noninteractive flathub org.videolan.VLC"),
                format!("{sys} flatpak uninstall --system --noninteractive org.old.App"),
                format!("{sys} flatpak uninstall --system --noninteractive --unused"),
            ]
        );
        assert_eq!(
            recorded(root),
            BTreeSet::from(["org.videolan.VLC".to_string()])
        );
    }

    #[test]
    fn on_the_real_system_flatpak_is_run_plainly() {
        assert_eq!(
            command(Path::new("/"), &["list"]),
            vec!["flatpak".to_string(), "list".to_string()]
        );
    }

    #[test]
    fn a_failed_install_is_a_note_and_isnt_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "var/lib/flatpak/repo/config",
            "[remote \"flathub\"]\n",
        );
        write(root, "usr/bin/flatpak", "");
        let c = changes(
            &parse(r#"apps = ["org.nope.App", "org.videolan.VLC"]"#),
            root,
            false,
        );
        let mut runner = Recorder {
            fail: Some("org.nope.App"),
            ..Default::default()
        };
        let notes = apply(&c, root, &mut runner).unwrap();
        assert_eq!(notes.len(), 1, "{notes:#?}");
        assert!(
            notes[0].starts_with("Couldn't install the Flatpak app org.nope.App from flathub."),
            "{}",
            notes[0]
        );
        assert!(notes[0].contains("No remote refs found"), "{}", notes[0]);
        assert!(
            notes[0].contains("`bunny switch` tries again"),
            "{}",
            notes[0]
        );
        assert_eq!(
            recorded(root),
            BTreeSet::from(["org.videolan.VLC".to_string()])
        );
    }

    #[test]
    fn a_remote_that_cant_be_added_stops_the_installs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(root, "usr/bin/flatpak", "");
        let c = changes(&parse(r#"apps = ["org.videolan.VLC"]"#), root, false);
        let mut runner = Recorder {
            fail: Some("remote-add"),
            ..Default::default()
        };
        let notes = apply(&c, root, &mut runner).unwrap();
        assert_eq!(runner.commands.len(), 1, "{:#?}", runner.commands);
        assert!(
            notes[0].contains("Couldn't add the Flatpak remote flathub"),
            "{}",
            notes[0]
        );
        assert!(recorded(root).is_empty());
    }

    /// An app as `flatpak install` leaves it: the `current` link, the
    /// deployment's `active` link, and its `deploy` file starting with the
    /// origin (the bytes Flatpak 1.14 wrote in a real install, cut short).
    fn install_from(root: &Path, app: &str, remote: &str) {
        let dir = root.join(SYSTEM_DIR).join("app").join(app);
        let deployment = dir.join("x86_64/stable/5470598aed9a");
        std::fs::create_dir_all(&deployment).unwrap();
        std::os::unix::fs::symlink("5470598aed9a", dir.join("x86_64/stable/active")).unwrap();
        std::os::unix::fs::symlink("x86_64/stable", dir.join("current")).unwrap();
        let mut deploy = remote.as_bytes().to_vec();
        deploy.extend(b"\x005470598aed9a4c30c6ada38322f1ed\x00\x00\x00");
        std::fs::write(deployment.join("deploy"), deploy).unwrap();
    }

    /// `repo/config` as Flatpak 1.14 wrote it after `remote-add`, a
    /// `.flatpakref` from a developer, a local folder and a bundle file.
    const REPO_CONFIG: &str = "[core]\nrepo_version=1\nmode=bare-user-only\n\n\
        [remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\nxa.title=Flathub\n\n\
        [remote \"example-origin\"]\nurl=https://flatpak.example.org/repo/\n\n\
        [remote \"devrepo\"]\ngpg-verify=false\nurl=file:///home/you/repo\n\n\
        [remote \"bundled-origin\"]\nurl=\nxa.title=bundled.flatpak\nxa.noenumerate=true\n\
        xa.prio=0\nxa.main-ref=app/org.test.Bundled/x86_64/stable\n";

    #[test]
    fn reads_remote_addresses_and_origins() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(remote_addresses(root).is_empty());
        write(root, "var/lib/flatpak/repo/config", REPO_CONFIG);
        let addresses = remote_addresses(root);
        assert_eq!(addresses["flathub"], "https://dl.flathub.org/repo/");
        assert_eq!(addresses["bundled-origin"], "");
        assert_eq!(addresses.len(), 4, "{addresses:#?}");
        assert_eq!(configured_remotes(root).len(), 4);

        install_from(root, "org.videolan.VLC", "flathub");
        assert_eq!(
            origin_of(root, "org.videolan.VLC").as_deref(),
            Some("flathub")
        );

        // No deploy file: the downloaded refs say it.
        install(root, "org.example.Tool");
        assert_eq!(origin_of(root, "org.example.Tool"), None);
        std::fs::create_dir_all(
            root.join(SYSTEM_DIR)
                .join("repo/refs/remotes/example-origin/app/org.example.Tool/x86_64"),
        )
        .unwrap();
        assert_eq!(
            origin_of(root, "org.example.Tool").as_deref(),
            Some("example-origin")
        );
        // In two remotes' refs: no guess.
        std::fs::create_dir_all(
            root.join(SYSTEM_DIR)
                .join("repo/refs/remotes/flathub/app/org.example.Tool/x86_64"),
        )
        .unwrap();
        assert_eq!(origin_of(root, "org.example.Tool"), None);
    }

    #[test]
    fn tells_apart_where_outside_apps_came_from() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(root, "var/lib/flatpak/repo/config", REPO_CONFIG);
        install_from(root, "org.gnome.Calculator", "flathub");
        install_from(root, "org.example.Tool", "example-origin");
        install_from(root, "org.test.Bundled", "bundled-origin");
        install_from(root, "org.test.Hello", "devrepo");
        install_from(root, "org.gone.Remote", "deleted-remote");
        install(root, "org.no.Deploy");
        // Listed in the config, or installed by bunny: not "outside".
        install_from(root, "org.videolan.VLC", "flathub");
        install_from(root, "org.old.App", "flathub");
        write(root, RECORD, "org.old.App\n");

        let f = parse(r#"apps = ["org.videolan.VLC"]"#);
        let found = outside(&f, root);
        let by_app: BTreeMap<&str, &Origin> =
            found.iter().map(|o| (o.app.as_str(), &o.origin)).collect();
        assert_eq!(by_app.len(), 6, "{found:#?}");
        assert_eq!(by_app["org.gnome.Calculator"], &Origin::Source);
        assert_eq!(
            by_app["org.example.Tool"],
            &Origin::Repository {
                remote: "example-origin".into(),
                url: "https://flatpak.example.org/repo/".into(),
                listed: false
            }
        );
        assert_eq!(
            by_app["org.test.Bundled"],
            &Origin::Bundle {
                remote: "bundled-origin".into()
            }
        );
        assert!(matches!(by_app["org.test.Hello"], Origin::Local { .. }));
        assert_eq!(by_app["org.gone.Remote"], &Origin::Unknown);
        assert_eq!(by_app["org.no.Deploy"], &Origin::Unknown);

        // The config names the developer's remote too: it's listed, but
        // apps still come from Flathub.
        let both = parse(
            r#"apps = ["org.videolan.VLC"]
               remotes = { flathub = "https://dl.flathub.org/repo/flathub.flatpakrepo", example-origin = "https://flatpak.example.org/example.flatpakrepo" }"#,
        );
        let found = outside(&both, root);
        let tool = found.iter().find(|o| o.app == "org.example.Tool").unwrap();
        assert!(
            matches!(&tool.origin, Origin::Repository { listed: true, .. }),
            "{tool:#?}"
        );
        // Only the developer's remote: then it's where apps come from.
        let theirs = parse(
            r#"remotes = { example-origin = "https://flatpak.example.org/example.flatpakrepo" }"#,
        );
        let found = outside(&theirs, root);
        let tool = found.iter().find(|o| o.app == "org.example.Tool").unwrap();
        assert_eq!(tool.origin, Origin::Source);
        let calc = found
            .iter()
            .find(|o| o.app == "org.gnome.Calculator")
            .unwrap();
        assert!(
            matches!(&calc.origin, Origin::Repository { .. }),
            "{calc:#?}"
        );
    }

    #[test]
    fn says_why_an_app_cant_be_kept() {
        let says = |origin: Origin| {
            why_not_kept(
                &Outside {
                    app: "org.x.App".into(),
                    origin,
                },
                "flathub",
            )
        };
        assert_eq!(says(Origin::Source), None);
        let bundle = says(Origin::Bundle {
            remote: "x-origin".into(),
        })
        .unwrap();
        assert!(
            bundle.starts_with("org.x.App was installed from a file. It won't update unless"),
            "{bundle}"
        );
        assert!(bundle.contains("installing from your config won't bring it back"));
        let theirs = says(Origin::Repository {
            remote: "x-origin".into(),
            url: "https://x.org/repo/".into(),
            listed: false,
        })
        .unwrap();
        assert!(
            theirs.contains("x-origin (https://x.org/repo/)"),
            "{theirs}"
        );
        assert!(
            theirs.contains("won't come to your next computer"),
            "{theirs}"
        );
        assert!(theirs.contains("isn't removed"), "{theirs}");
        let listed = says(Origin::Repository {
            remote: "x-origin".into(),
            url: "https://x.org/repo/".into(),
            listed: true,
        })
        .unwrap();
        assert!(listed.contains("Your config lists that remote"), "{listed}");
        assert!(says(Origin::Unknown)
            .unwrap()
            .contains("flatpak info --system org.x.App"));
        assert!(says(Origin::Local {
            remote: "d".into(),
            url: "file:///srv/repo".into()
        })
        .unwrap()
        .contains("a folder on this computer (file:///srv/repo)"));
    }

    #[test]
    fn without_flatpak_installed_nothing_runs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let c = changes(&parse(r#"apps = ["org.videolan.VLC"]"#), root, false);
        let mut runner = Recorder::default();
        let notes = apply(&c, root, &mut runner).unwrap();
        assert!(runner.commands.is_empty(), "{:#?}", runner.commands);
        assert!(notes[0].contains("isn't installed"), "{}", notes[0]);
    }
}
