//! `bunny import`: write a `bunny.toml` that describes an existing system.
//! Read-only: it only reads the system and produces text.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::config::{is_package_name, Init};
use crate::init;
use crate::portage;

/// What was found on the system.
#[derive(Debug, Default)]
pub struct Imported {
    pub packages: Vec<String>,
    pub services: Vec<String>,
    /// Package repositories besides Gentoo's own, bunny's and others.
    pub repositories: Vec<String>,
    pub multilib: bool,
    /// Gentoo's plain or desktop profile, when it's one of those.
    pub profile: Option<crate::profile::Profile>,
    /// USE flags per package, in the order they were found.
    pub use_flags: BTreeMap<String, Vec<String>>,
    /// package.use lines bunny can't represent yet, with the file they came from.
    pub skipped: Vec<(PathBuf, String)>,
    /// How many package.use lines had a version number that was dropped.
    pub versioned: usize,
    /// Other global settings in make.conf bunny doesn't manage yet
    /// (`L10N`, `LINGUAS`, …), by name.
    pub global_settings: Vec<&'static str>,
    /// Packages whose flags all came from `emerge --autounmask-write`.
    pub autounmask: std::collections::BTreeSet<String>,
    /// Graphics cards and CPU features from package.use's `*/*` lines.
    pub hardware: crate::hardware::Hardware,
    /// The same settings from make.conf, only suggested (commented out):
    /// bunny writes these to package.use, not make.conf.
    pub make_conf_hardware: crate::hardware::Hardware,
    /// How packages are compiled, from make.conf (`[build]`).
    pub build: crate::make_conf::Found,
    /// Services set to start at boot whose start script is gone. Left out of
    /// the config so another machine doesn't try to enable them.
    pub leftover_services: Vec<String>,
    /// bunny's service that keeps earlier versions of your files is there
    /// (`[backup]`). Without it in the config, the next switch turns it off.
    pub earlier_versions: bool,
    /// The admin tool installed ("sudo" or "doas"), for the suggested [security].
    pub admin_tool: Option<&'static str>,
    /// Users in the wheel group (except root), for the suggested [security].
    pub wheel: Vec<String>,
    /// Kernel options the running system started with (not the ones bunny
    /// or the boot menu set themselves), outside bunny's block.
    pub kernel_options: Vec<String>,
    /// Kernel options already in bunny's block of /etc/default/grub.
    pub kept_kernel_options: Vec<String>,
    /// Licences accepted per package, from package.license.
    pub licenses: BTreeMap<String, Vec<String>>,
    /// Licences every package may have, when they're not the ones `bunny
    /// install` sets (make.conf's ACCEPT_LICENSE, and `*/*` lines).
    pub system_licenses: Option<Vec<String>>,
    /// package.license lines bunny can't represent yet, with their file.
    pub license_skipped: Vec<(PathBuf, String)>,
}

pub fn from_system(root: &Path) -> Result<Imported> {
    let packages = portage::read_world(root)
        .context("Couldn't read the world set")?
        .into_iter()
        .collect();
    let init = init::for_config(Init::Openrc, root);
    let (services, leftover_services): (Vec<String>, Vec<String>) = init
        .user_services()
        .context("Couldn't read which services start at boot")?
        .into_iter()
        .partition(|s| init.service_exists(s));

    let package_use = read_package_use(root)?;
    let licences = read_licenses(root)?;
    let mut hardware = crate::hardware::Hardware::default();
    let found = package_use.hardware_settings();
    let mut make_conf_hardware = crate::hardware::from_make_conf(root);
    for group in crate::hardware::Group::ALL {
        if let Some(words) = found.get(&group) {
            // `-* nvidia` → ["nvidia"]: bunny writes the `-*` itself.
            let values: Vec<String> = words.iter().filter(|w| *w != "-*").cloned().collect();
            hardware.set(group, Some(values));
            make_conf_hardware.set(group, None);
        }
    }
    // Video decoding would add packages and USE flags this system doesn't
    // have yet, and an import changes nothing: written as off, to turn on.
    if hardware.video_cards.is_some() {
        hardware.video_decoding = Some(false);
    }
    Ok(Imported {
        hardware,
        make_conf_hardware,
        build: crate::make_conf::import(root),
        packages,
        services,
        repositories: portage::configured_repositories(root).into_keys().collect(),
        multilib: !profile_is_no_multilib(root),
        profile: crate::profile::current(root),
        global_settings: make_conf_settings(root),
        autounmask: package_use.autounmask,
        use_flags: package_use.flags,
        skipped: package_use.skipped,
        versioned: package_use.versioned,
        admin_tool: if packages_has(root, "app-admin/doas") {
            Some("doas")
        } else if packages_has(root, "app-admin/sudo") {
            Some("sudo")
        } else {
            None
        },
        wheel: crate::security::group_members(root, "wheel")
            .into_iter()
            .filter(|u| u != "root")
            .collect(),
        kept_kernel_options: crate::boot::options::current(
            &std::fs::read_to_string(root.join(crate::boot::tidy::DEFAULT_GRUB))
                .unwrap_or_default(),
        ),
        kernel_options: {
            let kept = crate::boot::options::current(
                &std::fs::read_to_string(root.join(crate::boot::tidy::DEFAULT_GRUB))
                    .unwrap_or_default(),
            );
            crate::boot::options::imported(
                &std::fs::read_to_string(root.join("proc/cmdline")).unwrap_or_default(),
            )
            .into_iter()
            .filter(|o| !kept.contains(o))
            .collect()
        },
        leftover_services,
        earlier_versions: init.service_exists(crate::earlier::SERVICE),
        licenses: licences.per_package,
        system_licenses: licences.system,
        license_skipped: licences.skipped,
    })
}

/// What `bunny install` sets ACCEPT_LICENSE to (after `-*`), so an import
/// leaves `[system] licenses` out when it's that.
pub const DEFAULT_LICENSES: [&str; 2] = ["@FREE", "@BINARY-REDISTRIBUTABLE"];

/// Accepted licences, from make.conf and package.license.
#[derive(Debug, Default)]
pub struct Licences {
    pub per_package: BTreeMap<String, Vec<String>>,
    /// `None` when it's the default.
    pub system: Option<Vec<String>>,
    pub skipped: Vec<(PathBuf, String)>,
}

/// Reads every package.license file and make.conf's ACCEPT_LICENSE.
pub fn read_licenses(root: &Path) -> Result<Licences> {
    let mut found = Licences::default();
    let dir = root.join(portage::LICENSE_DIR);
    let bunnys = dir.join(portage::BUNNY_LICENSE_FILE);
    // Without ACCEPT_LICENSE in make.conf, Gentoo's profile says `-* @FREE`.
    let make_conf = accept_license_in_make_conf(root);
    let mut system: Vec<String> = vec!["@FREE".into()];
    let mut set = false;
    if let Some(words) = &make_conf {
        set = true;
        apply_licence_words(&mut system, words);
    }
    let mut from_bunny: Option<Vec<String>> = None;
    for file in package_use_files(&dir)? {
        let text = std::fs::read_to_string(&file)
            .with_context(|| format!("Couldn't read {}", file.display()))?;
        let shown = Path::new("/").join(file.strip_prefix(root).unwrap_or(&file));
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let mut words = line.split_whitespace();
            let Some(atom) = words.next() else {
                continue;
            };
            let names: Vec<String> = words.map(String::from).collect();
            if atom == crate::config::ALL_PACKAGES {
                let plain = names
                    .iter()
                    .all(|n| crate::config::is_licence_name(n.strip_prefix('-').unwrap_or(n)));
                if !plain {
                    found.skipped.push((shown.clone(), line.to_string()));
                    continue;
                }
                if file == bunnys {
                    from_bunny = Some(names.iter().filter(|n| *n != "-*").cloned().collect());
                } else {
                    set = true;
                    apply_licence_words(&mut system, &names);
                }
                continue;
            }
            let atom = normalize_atom(atom).map(|(a, _)| a);
            match atom {
                Some(atom)
                    if !names.is_empty()
                        && names.iter().all(|n| crate::config::is_licence_name(n)) =>
                {
                    let entry = found.per_package.entry(atom).or_default();
                    for name in names {
                        if !entry.contains(&name) {
                            entry.push(name);
                        }
                    }
                }
                _ => found.skipped.push((shown.clone(), line.to_string())),
            }
        }
    }
    let default: Vec<String> = DEFAULT_LICENSES.iter().map(|s| s.to_string()).collect();
    found.system = from_bunny.or_else(|| {
        let same = system.len() == default.len() && default.iter().all(|d| system.contains(d));
        (set && !same).then_some(system)
    });
    Ok(found)
}

/// Applies ACCEPT_LICENSE words in order: `-*` clears, `*` is every
/// licence, `-name` takes one out, anything else is added.
fn apply_licence_words(list: &mut Vec<String>, words: &[String]) {
    for word in words {
        if word == "-*" {
            list.clear();
        } else if word == "*" {
            // Every licence: nothing else needs listing.
            *list = vec!["*".to_string()];
        } else if let Some(name) = word.strip_prefix('-') {
            list.retain(|n| n != name);
        } else if !list.contains(word) {
            list.push(word.clone());
        }
    }
}

/// make.conf's ACCEPT_LICENSE, as words (`${ACCEPT_LICENSE}` in it stands
/// for the value so far). `None` when make.conf doesn't set it.
fn accept_license_in_make_conf(root: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(root.join("etc/portage/make.conf")).ok()?;
    let mut value: Option<Vec<String>> = None;
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("ACCEPT_LICENSE=") else {
            continue;
        };
        let rest = rest.split(" #").next().unwrap_or(rest).trim();
        let rest = rest.trim_matches('"').trim_matches('\'');
        let mut words = Vec::new();
        for word in rest.split_whitespace() {
            if word == "${ACCEPT_LICENSE}" || word == "$ACCEPT_LICENSE" {
                words.extend(value.clone().unwrap_or_default());
            } else {
                words.push(word.to_string());
            }
        }
        value = Some(words);
    }
    value
}

/// Whether a package is installed (any version).
fn packages_has(root: &Path, atom: &str) -> bool {
    let Some((category, name)) = atom.split_once('/') else {
        return false;
    };
    std::fs::read_dir(root.join("var/db/pkg").join(category))
        .map(|entries| {
            entries.flatten().any(|e| {
                let dir = e.file_name().to_string_lossy().into_owned();
                dir.strip_prefix(name)
                    .and_then(|rest| rest.strip_prefix('-'))
                    .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
            })
        })
        .unwrap_or(false)
}

/// Per-package USE flags from every file in `/etc/portage/package.use`.
#[derive(Debug, Default)]
pub struct PackageUse {
    pub flags: BTreeMap<String, Vec<String>>,
    /// Lines bunny can't represent yet, with the file they came from.
    pub skipped: Vec<(PathBuf, String)>,
    /// How many lines had a version number that was dropped.
    pub versioned: usize,
    /// Packages whose every line looks written by `emerge
    /// --autounmask-write` (a version like `>=cat/pkg-1.2`, or a `# required
    /// by` comment above it), to be shown apart in an import.
    pub autounmask: std::collections::BTreeSet<String>,
    /// `*/* VIDEO_CARDS: …` and `*/* CPU_FLAGS_X86: …` lines (`[hardware]`),
    /// in Portage's order.
    pub hardware: Vec<HardwareLine>,
}

/// A package.use line that sets only `[hardware]` settings.
#[derive(Debug, Clone)]
pub struct HardwareLine {
    /// The file it's in, as shown to the user (`/etc/portage/package.use/…`).
    pub file: PathBuf,
    pub line: String,
    pub groups: Vec<(crate::hardware::Group, Vec<String>)>,
}

impl HardwareLine {
    /// Whether it's in bunny's own package.use file.
    pub fn in_bunnys_file(&self) -> bool {
        self.file
            .file_name()
            .is_some_and(|n| n == portage::BUNNY_USE_FILE)
    }
}

impl PackageUse {
    /// What the `[hardware]` lines add up to, per setting.
    pub fn hardware_settings(&self) -> BTreeMap<crate::hardware::Group, Vec<String>> {
        crate::hardware::evaluate(self.hardware.iter().flat_map(|h| &h.groups))
    }

    /// Every `[hardware]` setting on the system, and the ones in bunny's
    /// own file, for [`crate::hardware::changes`].
    pub fn hardware_groups(&self) -> HardwareGroups {
        let all = self
            .hardware
            .iter()
            .flat_map(|h| h.groups.iter().cloned())
            .collect();
        let bunnys = self
            .hardware
            .iter()
            .filter(|h| h.in_bunnys_file())
            .flat_map(|h| h.groups.iter().cloned())
            .collect();
        (all, bunnys)
    }
}

/// All `[hardware]` settings on the system, and the ones in bunny's file.
pub type HardwareGroups = (
    Vec<(crate::hardware::Group, Vec<String>)>,
    Vec<(crate::hardware::Group, Vec<String>)>,
);

pub fn read_package_use(root: &Path) -> Result<PackageUse> {
    let mut result = PackageUse::default();
    // Packages with at least one line written by hand: never shown apart.
    let mut hand_written = std::collections::BTreeSet::new();
    for file in package_use_files(&root.join("etc/portage/package.use"))? {
        let text = std::fs::read_to_string(&file)
            .with_context(|| format!("Couldn't read {}", file.display()))?;
        let shown = Path::new("/").join(file.strip_prefix(root).unwrap_or(&file));
        let mut required_by = false;
        for raw in text.lines() {
            if raw.trim_start().starts_with("# required by") {
                required_by = true;
                continue;
            }
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                if raw.trim().is_empty() {
                    required_by = false;
                }
                continue;
            }
            let from_autounmask = std::mem::take(&mut required_by);
            match parse_use_line(line, root) {
                Some((atom, flags, versioned)) => {
                    if versioned {
                        result.versioned += 1;
                    }
                    if versioned || from_autounmask {
                        if !hand_written.contains(&atom) {
                            result.autounmask.insert(atom.clone());
                        }
                    } else {
                        hand_written.insert(atom.clone());
                        result.autounmask.remove(&atom);
                    }
                    let entry = result.flags.entry(atom).or_default();
                    for flag in flags {
                        merge_flag(entry, flag);
                    }
                }
                None => match crate::hardware::parse_line(line) {
                    Some(groups) => result.hardware.push(HardwareLine {
                        file: shown.clone(),
                        line: line.to_string(),
                        groups,
                    }),
                    None => result.skipped.push((shown.clone(), line.to_string())),
                },
            }
        }
    }
    Ok(result)
}

/// package.use can be a single file or a directory of files.
fn package_use_files(path: &Path) -> Result<Vec<PathBuf>> {
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    let mut files = Vec::new();
    if path.is_dir() {
        for entry in
            std::fs::read_dir(path).with_context(|| format!("Couldn't read {}", path.display()))?
        {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            // Portage ignores hidden files and editor backups.
            if name.starts_with('.') || name.ends_with('~') {
                continue;
            }
            files.extend(package_use_files(&entry.path())?);
        }
    }
    files.sort();
    Ok(files)
}

/// Parses `category/name flag -flag GROUP: value`.
///
/// Returns the atom, its flags, and whether a version number was dropped from
/// the atom. Returns `None` for lines bunny can't represent yet (version
/// ranges like `<`, package wildcards, flag wildcards like `-*`).
fn parse_use_line(line: &str, root: &Path) -> Option<(String, Vec<String>, bool)> {
    let mut words = line.split_whitespace();
    let (atom, versioned) = normalize_atom(words.next()?)?;
    let mut flags = Vec::new();
    let mut group: Option<String> = None;
    for word in words {
        // `LUA_SINGLE_TARGET: -* lua5-4`: every value of the group off,
        // then the ones after it on. bunny can't write `-*` per package, so
        // it's spelled out from Gentoo's list of the group's values.
        if word == "-*" {
            let values = group.as_deref().and_then(|g| group_values(root, g))?;
            let g = group.as_deref().expect("checked");
            flags.extend(values.iter().map(|v| format!("-{g}_{v}")));
            continue;
        }
        if word.contains('*') {
            return None;
        }
        if let Some(name) = word.strip_suffix(':') {
            // USE_EXPAND, e.g. `PYTHON_TARGETS: python3_12` → `python_targets_python3_12`
            group = Some(name.to_lowercase());
            continue;
        }
        let (minus, flag) = match word.strip_prefix('-') {
            Some(flag) => ("-", flag),
            None => ("", word),
        };
        match &group {
            Some(group) => flags.push(format!("{minus}{group}_{flag}")),
            None => flags.push(format!("{minus}{flag}")),
        }
    }
    Some((atom, flags, versioned))
}

/// The values of a USE_EXPAND group (`lua_single_target` → `luajit`,
/// `lua5-1`, …), from Gentoo's `profiles/desc/<group>.desc`.
fn group_values(root: &Path, group: &str) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(
        root.join("var/db/repos/gentoo/profiles/desc")
            .join(format!("{group}.desc")),
    )
    .ok()?;
    let values: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_whitespace().next().map(String::from))
        .collect();
    (!values.is_empty()).then_some(values)
}

/// Turns a package.use atom into plain `category/name[:slot]`.
///
/// - `>=cat/pkg-1.2.3`, `=cat/pkg-1.2*` and `~cat/pkg-1.2` lose their version
///   (these are what `emerge --autounmask-write` produces), so the flags apply
///   to every version.
/// - A `::repo` suffix is dropped.
/// - `<`, `<=` and `>` ranges, and wildcards like `*/*`, return `None`.
fn normalize_atom(raw: &str) -> Option<(String, bool)> {
    let raw = raw.split_once("::").map_or(raw, |(atom, _repo)| atom);
    let (body, versioned) = if let Some(rest) = raw.strip_prefix(">=") {
        (rest, true)
    } else if raw.starts_with(['<', '>']) {
        return None;
    } else if let Some(rest) = raw.strip_prefix(['=', '~']) {
        (rest, true)
    } else {
        (raw, false)
    };
    if body.contains('*') && !versioned {
        return None;
    }

    let atom = if versioned {
        let (with_version, slot) = match body.split_once(':') {
            Some((a, s)) => (a, Some(s)),
            None => (body, None),
        };
        let name = strip_version(with_version)?;
        match slot {
            Some(slot) => format!("{name}:{slot}"),
            None => name.to_string(),
        }
    } else {
        body.to_string()
    };

    is_package_name(&atom).then_some((atom, versioned))
}

/// `cat/name-1.2.3-r1` → `cat/name`. The version starts at the first `-`
/// followed by a digit where the rest is a valid version, so names like
/// `font-adobe-100dpi` aren't cut in the wrong place.
pub fn strip_version(s: &str) -> Option<&str> {
    s.match_indices('-')
        .map(|(i, _)| i)
        .find(|&i| is_version(&s[i + 1..]))
        .map(|i| &s[..i])
}

/// Gentoo version syntax: `1.2.3`, `1.2b`, `1.2_rc3`, `1.2_p1-r2`, `1.2*`.
fn is_version(s: &str) -> bool {
    let s = s.strip_suffix('*').unwrap_or(s);
    let s = match s.rsplit_once("-r") {
        Some((v, rev)) if !rev.is_empty() && rev.bytes().all(|b| b.is_ascii_digit()) => v,
        _ => s,
    };
    let (main, suffixes) = match s.split_once('_') {
        Some((m, rest)) => (m, Some(rest)),
        None => (s, None),
    };
    let main = main
        .strip_suffix(|c: char| c.is_ascii_lowercase())
        .unwrap_or(main);
    let numbers_ok = !main.is_empty()
        && main
            .split('.')
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let suffixes_ok = suffixes.is_none_or(|rest| {
        rest.split('_').all(|part| {
            ["alpha", "beta", "pre", "rc", "p"].iter().any(|kind| {
                part.strip_prefix(kind)
                    .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
            })
        })
    });
    numbers_ok && suffixes_ok
}

/// Adds a flag, replacing any earlier setting of the same flag
/// (later lines win, like in Portage).
fn merge_flag(flags: &mut Vec<String>, flag: String) {
    let name = flag.trim_start_matches('-');
    flags.retain(|f| f.trim_start_matches('-') != name);
    flags.push(flag);
}

fn profile_is_no_multilib(root: &Path) -> bool {
    std::fs::read_link(root.join("etc/portage/make.profile"))
        .map(|target| target.to_string_lossy().contains("no-multilib"))
        .unwrap_or(false)
}

/// make.conf settings that apply to every package, which bunny doesn't
/// manage yet (besides `[build]`'s and `[hardware]`'s): the older way of
/// choosing languages, Python and Lua versions.
const GLOBAL_SETTINGS: [&str; 4] = [
    "LINGUAS",
    "PYTHON_TARGETS",
    "PYTHON_SINGLE_TARGET",
    "LUA_SINGLE_TARGET",
];

/// What the global settings found choose, in words: "languages",
/// "languages and Python versions"…, naming only what was found.
fn what_they_set<S: AsRef<str>>(settings: &[S]) -> String {
    let mut kinds: Vec<&str> = Vec::new();
    for setting in settings {
        let kind = match setting.as_ref() {
            "L10N" | "LINGUAS" => "languages",
            "PYTHON_TARGETS" | "PYTHON_SINGLE_TARGET" => "Python versions",
            "LUA_SINGLE_TARGET" | "LUA_TARGETS" => "Lua versions",
            _ => continue,
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    match kinds.as_slice() {
        [] => "settings bunny doesn't read yet".into(),
        [one] => (*one).into(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn make_conf_settings(root: &Path) -> Vec<&'static str> {
    let text = std::fs::read_to_string(root.join("etc/portage/make.conf")).unwrap_or_default();
    GLOBAL_SETTINGS
        .into_iter()
        .filter(|name| {
            text.lines().any(|l| {
                let l = l.trim_start();
                l.strip_prefix(name)
                    .is_some_and(|rest| rest.trim_start().starts_with('='))
            })
        })
        .collect()
}

/// Whether a package's flags only choose Python or Lua versions
/// (`python_targets_python3_12`), pins that go stale as Gentoo moves on.
fn only_version_pins(flags: &[String]) -> bool {
    !flags.is_empty()
        && flags.iter().all(|f| {
            let f = f.trim_start_matches('-');
            f.starts_with("python_targets_")
                || f.starts_with("python_single_target_")
                || f.starts_with("lua_targets_")
                || f.starts_with("lua_single_target_")
        })
}

fn quote(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

impl Imported {
    pub fn render(&self) -> String {
        let mut out = String::from(
            "# bunny.toml, imported from this system by `bunny import`.\n\
             # Review it, then run `bunny plan` to check it matches.\n\n",
        );

        list(&mut out, "packages", &self.packages);
        list(&mut out, "services", &self.services);
        if !self.repositories.is_empty() {
            list(&mut out, "repositories", &self.repositories);
        }

        out.push_str("[system]\ninit = \"openrc\"\n");
        let _ = writeln!(out, "multilib = {}", self.multilib);
        if let Some(profile) = self.profile {
            let _ = writeln!(out, "profile = \"{}\"", profile.name());
        }
        if let Some(names) = &self.system_licenses {
            let names: Vec<_> = names.iter().map(|n| quote(n)).collect();
            let _ = writeln!(out, "licenses = [{}]", names.join(", "));
        }

        if self.earlier_versions {
            out.push_str("\n[backup]\nearlier_versions = true\n");
        }

        self.render_hardware(&mut out);
        self.render_build(&mut out);

        let mut atoms: std::collections::BTreeSet<&String> = self
            .use_flags
            .iter()
            .filter(|(_, f)| !f.is_empty())
            .map(|(a, _)| a)
            .collect();
        atoms.extend(self.licenses.keys());
        let quoted = |list: &[String]| list.iter().map(|f| quote(f)).collect::<Vec<_>>().join(", ");
        // Packages whose flags all came from emerge's --autounmask-write
        // (86 on one desktop) go last, under a heading, so the ones written
        // by hand are easy to find.
        let from_emerge =
            |atom: &String| self.autounmask.contains(atom) && !self.licenses.contains_key(atom);
        let (later, first): (Vec<&String>, Vec<&String>) =
            atoms.into_iter().partition(|a| from_emerge(a));
        let pkg = |out: &mut String, atom: &String| {
            let _ = write!(out, "\n[pkg.{}]\n", quote(atom));
            if let Some(flags) = self.use_flags.get(atom).filter(|f| !f.is_empty()) {
                if only_version_pins(flags) {
                    out.push_str("# Only chooses Python/Lua versions: usually safe to delete once Gentoo's\n# default moves on.\n");
                }
                let _ = writeln!(out, "use = [{}]", quoted(flags));
            }
            if let Some(names) = self.licenses.get(atom) {
                let _ = writeln!(out, "license = [{}]", quoted(names));
            }
        };
        for atom in first {
            pkg(&mut out, atom);
        }
        if !later.is_empty() {
            let _ = write!(
                out,
                "\n# ---- From emerge (--autounmask-write), {} package{} ----\n\
                 # emerge wrote these because something needed them. They're kept so the\n\
                 # system stays as it is, but you don't have to keep them: bunny works\n\
                 # out what's needed by itself when you install something, so you can\n\
                 # delete any that no longer matter.\n",
                later.len(),
                if later.len() == 1 { "" } else { "s" }
            );
            for atom in later {
                pkg(&mut out, atom);
            }
        }

        if !self.leftover_services.is_empty() {
            let _ = write!(
                out,
                "\n# Left out of `services`: set to start at boot, but no longer installed\n\
                 # (probably left behind by a removed package): {}\n",
                self.leftover_services.join(", ")
            );
        }

        if !self.global_settings.is_empty() {
            let _ = write!(
                out,
                "\n# Your make.conf also sets {} for every package ({}).\n\
                 # bunny doesn't manage those yet, so they stay there; copy make.conf\n\
                 # too when you set up another computer.\n",
                self.global_settings.join(", "),
                what_they_set(&self.global_settings)
            );
        }

        if self.versioned > 0 {
            let _ = write!(
                out,
                "\n# {} {} tied to a version (like `>=cat/pkg-1.2`,\n\
                 # often written by `emerge --autounmask-write`). Their flags now apply to\n\
                 # every version of the package.\n",
                crate::words::count(self.versioned, "package.use line", "package.use lines"),
                crate::words::was(self.versioned)
            );
        }

        if !self.skipped.is_empty() {
            out.push_str(
                "\n# These package.use lines couldn't be imported yet (`<`/`>` version ranges\n\
                 # or wildcards). They stay in their files and keep working:\n",
            );
            for (file, line) in &self.skipped {
                let _ = writeln!(out, "#   {}: {line}", file.display());
            }
        }
        if !self.license_skipped.is_empty() {
            out.push_str(
                "\n# These package.license lines couldn't be imported yet (`<`/`>` version\n\
                 # ranges, wildcards, or `-` in front of a licence). They stay in their\n\
                 # files and keep working:\n",
            );
            for (file, line) in &self.license_skipped {
                let _ = writeln!(out, "#   {}: {line}", file.display());
            }
        }
        let admins: Vec<String> = if self.wheel.is_empty() {
            vec!["\"you\"".to_string()]
        } else {
            self.wheel.iter().map(|u| quote(u)).collect()
        };
        let _ = write!(
            out,
            "\n# Admin rights. Uncomment these lines to let bunny manage them: it writes\n\
             # /etc/sudoers.d/bunny (sudo) or /etc/doas.conf (doas) and keeps these users\n\
             # in the wheel group.\n\
             # [security]\n\
             # privilege = \"{}\"   # \"sudo\" or \"doas\"; \"sudo-rs\" once Gentoo marks it stable\n\
             # persist = true       # remember your password for a few minutes\n\
             # admins = [{}]\n",
            self.admin_tool.unwrap_or("sudo"),
            admins.join(", ")
        );
        if !self.kept_kernel_options.is_empty() {
            let list: Vec<String> = self.kept_kernel_options.iter().map(|o| quote(o)).collect();
            let _ = write!(
                out,
                "\n# Kernel options bunny keeps in /etc/default/grub.\n\
                 [boot]\n\
                 kernel_options = [{}]\n",
                list.join(", ")
            );
            if !self.kernel_options.is_empty() {
                let list: Vec<String> = self.kernel_options.iter().map(|o| quote(o)).collect();
                let _ = write!(
                    out,
                    "# Also started with (set elsewhere in /etc/default/grub). To let bunny\n\
                     # keep them, add them to the list above:\n\
                     #   {}\n",
                    list.join(", ")
                );
            }
        } else if !self.kernel_options.is_empty() {
            let list: Vec<String> = self.kernel_options.iter().map(|o| quote(o)).collect();
            let _ = write!(
                out,
                "\n# Kernel options this system started with. Uncomment to let bunny keep\n\
                 # them, in its own block of /etc/default/grub (a GRUB update can't drop\n\
                 # them there). Then remove them from the other GRUB_CMDLINE lines.\n\
                 # [boot]\n\
                 # kernel_options = [{}]\n",
                list.join(", ")
            );
        }
        out
    }

    /// `[build]`: what make.conf says about compiling, and (as a comment)
    /// what `[build]` can't say.
    fn render_build(&self, out: &mut String) {
        use crate::make_conf::Setting;
        if !self.build.build.is_empty() {
            out.push_str(
                "\n# How packages are compiled, from make.conf. Compile jobs and compiler options\n\
                 # depend on the computer, so they usually belong in this computer's host\n\
                 # file (/etc/bunny/hosts/<name>.toml). Its [build] wins.\n\
                 [build]\n",
            );
            for setting in [Setting::Makeopts, Setting::Cflags, Setting::Rustflags] {
                if let Some(value) = self.build.build.get(setting) {
                    let _ = writeln!(out, "{} = {}", setting.key(), quote(&value));
                }
            }
            if let Some(flags) = &self.build.build.use_flags {
                let flags: Vec<String> = flags.iter().map(|f| quote(f)).collect();
                let _ = writeln!(
                    out,
                    "# Global USE flags (make.conf's USE): for every package that has them.\n\
                     use = [{}]",
                    flags.join(", ")
                );
            }
            if let Some(languages) = &self.build.build.languages {
                let languages: Vec<String> = languages.iter().map(|l| quote(l)).collect();
                let _ = writeln!(
                    out,
                    "# Languages for translations, spell-checkers and help (make.conf's L10N).\n\
                     languages = [{}]",
                    languages.join(", ")
                );
            }
            if let Some(features) = &self.build.build.features {
                let features: Vec<String> = features.iter().map(|f| quote(f)).collect();
                let _ = writeln!(
                    out,
                    "# Portage features (make.conf's FEATURES). The whole list: keep \"getbinpkg\"\n\
                     # to download prebuilt packages instead of compiling them.\n\
                     features = [{}]",
                    features.join(", ")
                );
            }
        }
        if !self.build.left.is_empty() {
            let names: Vec<&str> = self.build.left.iter().map(|s| s.portage()).collect();
            let _ = write!(
                out,
                "\n# Your make.conf sets {} in a way [build] can't say (different for C, C++\n\
                 # and Fortran, special characters, or USE flags with -*), so bunny leaves\n\
                 # it there.\n",
                names.join(" and ")
            );
        }
    }

    /// `[hardware]`: what package.use sets, and (commented out) what
    /// make.conf sets.
    fn render_hardware(&self, out: &mut String) {
        use crate::hardware::Group;
        let line = |group: Group, values: &[String]| {
            let values: Vec<_> = values.iter().map(|v| quote(v)).collect();
            format!("{} = [{}]\n", group.key(), values.join(", "))
        };
        if !self.hardware.is_empty() {
            out.push_str(
                "\n# Graphics cards and CPU features (Gentoo's VIDEO_CARDS and CPU_FLAGS_X86).\n\
                 # They differ per computer, so they usually belong in this computer's\n\
                 # host file (/etc/bunny/hosts/<name>.toml). Its [hardware] wins.\n\
                 [hardware]\n",
            );
            for group in Group::ALL {
                if let Some(values) = self.hardware.get(group) {
                    out.push_str(&line(group, values));
                }
            }
            if self.hardware.video_decoding == Some(false) {
                out.push_str(
                    "# Video decoding with these cards (VA-API drivers, `vaapi` on FFmpeg, Mesa\n\
                     # and Qt): remove this line (or set true) to add it.\n\
                     video_decoding = false\n",
                );
            }
        }
        if !self.make_conf_hardware.is_empty() {
            out.push_str(
                "\n# make.conf sets these (bunny leaves them alone). To keep them in\n\
                 # bunny.toml instead, uncomment them",
            );
            if self.hardware.is_empty() {
                out.push_str(":\n# [hardware]\n");
            } else {
                out.push_str(" and move them under [hardware] above:\n");
            }
            for group in Group::ALL {
                if let Some(values) = self.make_conf_hardware.get(group) {
                    out.push_str(&format!("# {}", line(group, values)));
                }
            }
        }
    }

    pub fn summary(&self) -> String {
        use crate::words::count;
        let mut text = format!(
            "Imported {}, {}, and USE flags for {}.",
            count(self.packages.len(), "package", "packages"),
            count(self.services.len(), "service", "services"),
            count(
                self.use_flags.values().filter(|f| !f.is_empty()).count(),
                "package",
                "packages"
            ),
        );
        if !self.hardware.is_empty() {
            text.push_str("\nGraphics cards and CPU features went into [hardware].");
        }
        if !self.build.build.is_empty() {
            text.push_str("\nmake.conf's settings for compiling went into [build].");
        }
        if !self.licenses.is_empty() {
            let _ = write!(
                text,
                "\nAccepted licences for {} went into [pkg] license.",
                count(self.licenses.len(), "package", "packages")
            );
        }
        if self.system_licenses.is_some() {
            text.push_str("\nThe licences every package may have went into [system] licenses.");
        }
        if !self.make_conf_hardware.is_empty() {
            text.push_str(
                "\nmake.conf sets graphics cards or CPU features; they're suggested (commented out) under [hardware].",
            );
        }
        if !self.leftover_services.is_empty() {
            let _ = write!(
                text,
                "\nLeft out {} that start at boot but aren't installed anymore: {}.\n\
                 Clean up with: {} rc-update del <name>",
                count(self.leftover_services.len(), "service", "services"),
                self.leftover_services.join(", "),
                crate::security::admin()
            );
        }
        if self.versioned > 0 {
            let _ = write!(
                text,
                "\n{} {} tied to a version; their flags now apply to every version.",
                count(self.versioned, "line", "lines"),
                crate::words::was(self.versioned)
            );
        }
        if !self.skipped.is_empty() {
            let _ = write!(
                text,
                "\n{} couldn't be imported; they're listed at the end as comments.",
                count(self.skipped.len(), "package.use line", "package.use lines")
            );
        }
        text
    }
}

/// Writes the imported config to `path`, creating its folder (usually
/// /etc/bunny, which a Gentoo system doesn't have yet) if needed. Returns
/// the folder when it was created. Refuses to overwrite unless `force`.
pub fn save(path: &Path, text: &str, force: bool) -> Result<Option<PathBuf>> {
    if path.exists() && !force {
        anyhow::bail!(
            "{} already exists, so it wasn't overwritten.\n  \
             Pick another name, or add --force to replace it.",
            path.display()
        );
    }
    let folder = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty() && !p.exists())
        .map(Path::to_path_buf);
    if let Some(folder) = &folder {
        std::fs::create_dir_all(folder)
            .with_context(|| format!("Couldn't create the folder {}", folder.display()))?;
    }
    std::fs::write(path, text).with_context(|| format!("Couldn't write {}", path.display()))?;
    Ok(folder)
}

fn list(out: &mut String, key: &str, items: &[String]) {
    let _ = writeln!(out, "{key} = [");
    for item in items {
        let _ = writeln!(out, "    {},", quote(item));
    }
    out.push_str("]\n\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::plan;

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn fake_system() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            portage::WORLD_FILE,
            "app-editors/neovim\nnet-misc/freerdp:3\nwww-client/firefox\n",
        );
        for (level, service) in [
            ("default", "sshd"),
            ("default", "tailscale"),
            ("boot", "elogind"),
        ] {
            write(root, &format!("etc/runlevels/{level}/{service}"), "");
            write(root, &format!("etc/init.d/{service}"), "");
        }
        // Left behind by a removed package: enabled, but no start script.
        write(root, "etc/runlevels/default/tlp", "");
        write(
            root,
            "etc/portage/package.use/browser",
            "# comment\nwww-client/firefox pgo -telemetry\nwww-client/firefox telemetry\n",
        );
        write(
            root,
            "etc/portage/package.use/python",
            "dev-lang/python:3.12 sqlite PYTHON_TARGETS: python3_12 -python3_11\n\
             >=dev-libs/foo-1.2 bar\n\
             <dev-libs/old-2 baz\n\
             media-gfx/swayimg LUA_SINGLE_TARGET: -* lua5-4\n\
             */* PYTHON_TARGETS: python3_13\n",
        );
        write(
            root,
            "etc/portage/package.use/00video_cards",
            "*/* VIDEO_CARDS: -* nvidia\n",
        );
        write(root, "etc/portage/package.use/.hidden", "x/y z\n");
        // One repository bunny set up, one set up by hand.
        write(
            root,
            "etc/portage/repos.conf/bunny-bunny.conf",
            "[bunny]\nlocation = /var/db/repos/bunny\n",
        );
        write(
            root,
            "etc/portage/repos.conf/guru.conf",
            "[guru]\nlocation = /var/db/repos/guru\n",
        );
        write(
            root,
            "etc/portage/make.conf",
            "USE=\"wayland -X\"\nVIDEO_CARDS=\"amdgpu radeonsi\"\nCPU_FLAGS_X86=\"aes avx\"\n\
             ACCEPT_LICENSE=\"-* @FREE\"\nACCEPT_LICENSE=\"${ACCEPT_LICENSE} @BINARY-REDISTRIBUTABLE\"\n",
        );
        // The workaround from the Saturday evening test, and one written
        // by `emerge --autounmask-write`.
        write(
            root,
            "etc/portage/package.license/spotify",
            "media-sound/spotify Spotify\n",
        );
        write(
            root,
            "etc/portage/package.license/zz-autounmask",
            "# required by www-client/firefox\n>=media-libs/widevine-4.10 widevine\n<x/old-2 Foo\n",
        );
        dir
    }

    #[test]
    fn spells_out_a_groups_minus_star_from_gentoos_list() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "var/db/repos/gentoo/profiles/desc/lua_single_target.desc",
            "# Copyright\n\nluajit - LuaJIT\nlua5-1 - Lua 5.1\nlua5-4 - Lua 5.4\n",
        );
        write(
            root,
            "etc/portage/package.use/lua",
            "media-gfx/swayimg LUA_SINGLE_TARGET: -* lua5-4\n",
        );
        let found = read_package_use(root).unwrap();
        assert!(found.skipped.is_empty(), "{:?}", found.skipped);
        assert_eq!(
            found.flags["media-gfx/swayimg"],
            [
                "-lua_single_target_luajit",
                "-lua_single_target_lua5-1",
                "lua_single_target_lua5-4"
            ]
        );
    }

    #[test]
    fn puts_emerges_own_lines_apart_and_names_make_confs_settings() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "etc/portage/package.use/zz-autounmask",
            "# required by www-client/firefox-140.0::gentoo\n\
             # required by @selected\n\
             >=media-libs/libvpx-1.15 postproc\n\
             \n\
             # required by gui-apps/nwg-displays\n\
             dev-python/pygobject python_targets_python3_13\n\
             >=app-misc/mine-1.0 foo\n",
        );
        write(
            root,
            "etc/portage/package.use/mine",
            "app-misc/mine bar\nwww-client/firefox pgo\n",
        );
        write(
            root,
            "etc/portage/make.conf",
            "L10N=\"en-CA fr\"\nLINGUAS=\"en fr\"\nCOMMON_FLAGS=\"-O2\"\n",
        );
        write(root, "var/lib/portage/world", "www-client/firefox\n");
        let imported = from_system(root).unwrap();
        assert_eq!(
            imported.autounmask.iter().collect::<Vec<_>>(),
            ["dev-python/pygobject", "media-libs/libvpx"]
        );
        assert_eq!(imported.global_settings, ["LINGUAS"]);
        assert!(imported
            .render()
            .contains("languages = [\"en-CA\", \"fr\"]"));
        assert_eq!(
            imported.build.build.languages,
            Some(vec!["en-CA".into(), "fr".into()])
        );
        let text = imported.render();
        let heading = text
            .find("---- From emerge (--autounmask-write), 2 packages")
            .expect(&text);
        assert!(
            text.find("[pkg.\"www-client/firefox\"]").unwrap() < heading,
            "{text}"
        );
        // Written by hand too, so it stays with yours.
        assert!(
            text.find("[pkg.\"app-misc/mine\"]").unwrap() < heading,
            "{text}"
        );
        assert!(
            text.find("[pkg.\"media-libs/libvpx\"]").unwrap() > heading,
            "{text}"
        );
        assert!(
            text.contains("# Only chooses Python/Lua versions"),
            "{text}"
        );
        assert!(
            text.contains("make.conf also sets LINGUAS for every package (languages)."),
            "{text}"
        );
    }

    #[test]
    fn the_settings_note_names_only_what_was_found() {
        assert_eq!(what_they_set(&["LINGUAS"]), "languages");
        assert_eq!(what_they_set(&["L10N", "LINGUAS"]), "languages");
        assert_eq!(
            what_they_set(&["L10N", "PYTHON_TARGETS"]),
            "languages and Python versions"
        );
        assert_eq!(
            what_they_set(&["LINGUAS", "PYTHON_SINGLE_TARGET", "LUA_SINGLE_TARGET"]),
            "languages, Python versions and Lua versions"
        );
    }

    #[test]
    fn imports_a_system() {
        let root = fake_system();
        let imported = from_system(root.path()).unwrap();
        assert_eq!(imported.packages.len(), 3);
        assert_eq!(imported.services, ["sshd", "tailscale"]);
        assert_eq!(imported.leftover_services, ["tlp"]);
        assert_eq!(imported.repositories, ["bunny", "guru"]);
        assert!(imported.multilib);
        assert_eq!(
            imported.build.build.use_flags.as_deref(),
            Some(&["wayland".to_string(), "-X".into()][..])
        );
        assert_eq!(
            imported.use_flags["www-client/firefox"],
            ["pgo", "telemetry"]
        );
        assert_eq!(
            imported.use_flags["dev-lang/python:3.12"],
            [
                "sqlite",
                "python_targets_python3_12",
                "-python_targets_python3_11"
            ]
        );
        assert_eq!(imported.use_flags["dev-libs/foo"], ["bar"]);
        assert_eq!(imported.versioned, 1);
        // `<` range, `-*` wildcard, `*/*` wildcard
        assert_eq!(imported.skipped.len(), 3, "{:#?}", imported.skipped);
        assert!(!imported.use_flags.contains_key("x/y"));
        // `*/* VIDEO_CARDS:` goes into [hardware], not the skipped lines;
        // make.conf's are only suggested, and package.use's win.
        assert_eq!(
            imported.hardware.video_cards.as_deref(),
            Some(&["nvidia".to_string()][..])
        );
        assert_eq!(imported.make_conf_hardware.video_cards, None);
        assert_eq!(
            imported.make_conf_hardware.cpu_flags.as_deref(),
            Some(&["aes".to_string(), "avx".to_string()][..])
        );
        let text = imported.render();
        assert!(
            text.contains("[hardware]\nvideo_cards = [\"nvidia\"]\n# Video decoding"),
            "{text}"
        );
        assert!(
            text.contains("# cpu_flags = [\"aes\", \"avx\"]\n"),
            "{text}"
        );
        assert!(
            !text.contains("#   /etc/portage/package.use/00video_cards"),
            "{text}"
        );

        // Licences: per package, and make.conf's default (what `bunny
        // install` writes, built up in two lines here) isn't repeated.
        assert_eq!(imported.licenses["media-sound/spotify"], ["Spotify"]);
        assert_eq!(imported.licenses["media-libs/widevine"], ["widevine"]);
        assert_eq!(imported.system_licenses, None);
        assert_eq!(imported.license_skipped.len(), 1);
        assert!(
            text.contains("[pkg.\"media-sound/spotify\"]\nlicense = [\"Spotify\"]\n"),
            "{text}"
        );
        assert!(!text.contains("licenses ="), "{text}");
        assert!(
            text.contains("#   /etc/portage/package.license/zz-autounmask: <x/old-2 Foo"),
            "{text}"
        );
    }

    #[test]
    fn imports_licences_every_package_may_have() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(r, "etc/portage/make.conf", "ACCEPT_LICENSE=\"*\"\n");
        // A package with USE flags and a licence gets one section.
        write(
            r,
            "etc/portage/package.use/x",
            "media-sound/spotify pulseaudio\n",
        );
        write(
            r,
            "etc/portage/package.license",
            "media-sound/spotify Spotify\n",
        );
        let imported = from_system(r).unwrap();
        assert_eq!(
            imported.system_licenses.as_deref(),
            Some(&["*".to_string()][..])
        );
        let text = imported.render();
        assert!(
            text.contains("[system]\ninit = \"openrc\"\nmultilib = true\nlicenses = [\"*\"]\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "[pkg.\"media-sound/spotify\"]\nuse = [\"pulseaudio\"]\nlicense = [\"Spotify\"]\n"
            ),
            "{text}"
        );
        let config = Config::parse(&text).unwrap();
        assert!(config.problems().is_empty(), "{:?}", config.problems());

        // `*/*` lines count too, after make.conf.
        write(
            r,
            "etc/portage/make.conf",
            "ACCEPT_LICENSE=\"-* @FREE @BINARY-REDISTRIBUTABLE\"\n",
        );
        write(
            r,
            "etc/portage/package.license",
            "*/* -@BINARY-REDISTRIBUTABLE\n",
        );
        assert_eq!(
            from_system(r).unwrap().system_licenses.as_deref(),
            Some(&["@FREE".to_string()][..])
        );
        // No ACCEPT_LICENSE at all: Gentoo's default, nothing to import.
        std::fs::remove_file(r.join("etc/portage/package.license")).unwrap();
        write(r, "etc/portage/make.conf", "USE=\"x\"\n");
        assert_eq!(from_system(r).unwrap().system_licenses, None);
        // bunny's own file says it exactly, whatever make.conf says.
        write(
            r,
            "etc/portage/package.license/zz-bunny",
            "# Managed by bunny.\n*/* -* @FREE @BINARY-REDISTRIBUTABLE\n",
        );
        assert_eq!(
            from_system(r).unwrap().system_licenses.as_deref(),
            Some(&["@FREE".to_string(), "@BINARY-REDISTRIBUTABLE".to_string()][..])
        );
    }

    #[test]
    fn saving_creates_the_folder_and_never_overwrites_by_accident() {
        let root = tempfile::tempdir().unwrap();
        // A Gentoo system has no /etc/bunny yet.
        let path = root.path().join("etc/bunny/bunny.toml");
        let created = save(&path, "packages = []\n", false).unwrap();
        assert_eq!(created, Some(root.path().join("etc/bunny")));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "packages = []\n");

        let err = save(&path, "x", false).unwrap_err().to_string();
        assert!(err.contains("already exists"), "{err}");
        assert_eq!(save(&path, "services = []\n", true).unwrap(), None);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "services = []\n");
    }

    #[test]
    fn normalizes_atoms() {
        let n = |s| normalize_atom(s);
        assert_eq!(
            n("www-client/firefox"),
            Some(("www-client/firefox".into(), false))
        );
        assert_eq!(
            n(">=media-libs/libsndfile-1.2.2"),
            Some(("media-libs/libsndfile".into(), true))
        );
        assert_eq!(
            n("=dev-lang/rust-1.85.0-r1"),
            Some(("dev-lang/rust".into(), true))
        );
        assert_eq!(n("=sys-libs/foo-1.2*"), Some(("sys-libs/foo".into(), true)));
        assert_eq!(
            n("~app-misc/bar-3.0_rc2"),
            Some(("app-misc/bar".into(), true))
        );
        assert_eq!(
            n(">=media-fonts/font-adobe-100dpi-1.0.4"),
            Some(("media-fonts/font-adobe-100dpi".into(), true))
        );
        assert_eq!(
            n(">=dev-lang/python-3.12.4:3.12"),
            Some(("dev-lang/python:3.12".into(), true))
        );
        assert_eq!(
            n("gui-apps/quickshell::guru"),
            Some(("gui-apps/quickshell".into(), false))
        );
        assert_eq!(n("<dev-libs/old-2"), None);
        assert_eq!(n("*/*"), None);
        assert_eq!(n("dev-python/*"), None);
    }

    #[test]
    fn versions() {
        for ok in [
            "1",
            "1.2.3",
            "1.2b",
            "1.2_rc3",
            "1.2_p1-r2",
            "1.2*",
            "2026.11.16",
        ] {
            assert!(is_version(ok), "{ok}");
        }
        for bad in ["", "dpi-1.0", "abc", "1..2", "1.2_foo", "-r1"] {
            assert!(!is_version(bad), "{bad}");
        }
    }

    #[test]
    fn imported_config_is_valid_and_matches_the_system() {
        let root = fake_system();
        let text = from_system(root.path()).unwrap().render();
        let config = Config::parse(&text).unwrap_or_else(|e| panic!("{e}\n---\n{text}"));
        assert!(config.problems().is_empty(), "{:?}", config.problems());

        let plan = plan::make(&config, root.path()).unwrap();
        assert!(plan.add_packages.is_empty());
        assert!(plan.remove_packages.is_empty());
        assert!(plan.enable_services.is_empty());
        assert!(plan.extra_services.is_empty());
        assert!(plan.remove_repositories.is_empty(), "{text}");
        assert!(plan.extra_repositories.is_empty(), "{text}");
        assert!(
            plan.hardware_changes.is_empty(),
            "{:#?}",
            plan.hardware_changes
        );
        assert_eq!(
            config.hardware.video_cards.as_deref(),
            Some(&["nvidia".to_string()][..])
        );
    }

    #[test]
    fn earlier_versions_stay_on() {
        let dir = fake_system();
        let root = dir.path();
        let import = || {
            let text = from_system(root).unwrap().render();
            (Config::parse(&text).unwrap(), text)
        };
        let (config, text) = import();
        assert!(!text.contains("[backup]"), "{text}");
        assert!(!config.backup.earlier_versions);

        // The service as a switch leaves it, on a real OpenRC system.
        write(root, "sbin/openrc-run", "");
        init::for_config(Init::Openrc, root)
            .add_late_service(crate::earlier::SERVICE, crate::earlier::SCRIPT)
            .unwrap();
        let (config, text) = import();
        assert!(config.backup.earlier_versions, "{text}");
        assert!(!config.services.iter().any(|s| s.starts_with("bunny-")));
        // The next switch leaves it alone; without the line it would go.
        assert_eq!(crate::earlier::change(&config.backup, root), None);
        assert_eq!(
            crate::earlier::change(&Default::default(), root),
            Some(crate::earlier::Change::Remove)
        );
    }

    #[test]
    fn detects_no_multilib_profile() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("etc/portage")).unwrap();
        std::os::unix::fs::symlink(
            "../../var/db/repos/gentoo/profiles/default/linux/amd64/23.0/no-multilib",
            dir.path().join("etc/portage/make.profile"),
        )
        .unwrap();
        assert!(!from_system(dir.path()).unwrap().multilib);
    }

    #[test]
    fn kernel_options_bunny_keeps_are_a_real_setting_and_others_a_suggestion() {
        let dir = fake_system();
        let r = dir.path();
        std::fs::create_dir_all(r.join("proc")).unwrap();
        std::fs::create_dir_all(r.join("etc/default")).unwrap();
        std::fs::write(
            r.join("proc/cmdline"),
            "BOOT_IMAGE=/vmlinuz root=UUID=1 ro loglevel=4 i915.enable_dpcd_backlight=1\n",
        )
        .unwrap();
        std::fs::write(
            r.join("etc/default/grub"),
            crate::boot::options::with_options("", &["loglevel=4".to_string()]),
        )
        .unwrap();
        let text = from_system(r).unwrap().render();
        assert!(
            text.contains("[boot]\nkernel_options = [\"loglevel=4\"]\n"),
            "{text}"
        );
        assert!(
            text.contains("#   \"i915.enable_dpcd_backlight=1\""),
            "{text}"
        );
        assert!(crate::config::Config::parse(&text).is_ok(), "{text}");
    }
}
