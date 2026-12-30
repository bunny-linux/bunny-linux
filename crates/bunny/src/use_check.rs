//! USE flags in the config that the package doesn't have. emerge ignores
//! them without a word (Firefox's `lto`, after the ebuild dropped it), so
//! bunny says so in `bunny check` and the plan.
//!
//! A package's flags come from each repository's metadata cache
//! (`metadata/md5-cache`, its `IUSE=` line, eclass flags included). When a
//! repository with the package has no cache, bunny can't know, and says
//! nothing.
//!
//! Flags the package has, but that Gentoo's profile keeps on or off, are
//! ignored the same way. Portage itself says which ones those are
//! ([`decided_flags`]), because the profile's rules depend on the version.

use std::collections::BTreeSet;
use std::path::Path;

use crate::apply::Runner;
use crate::config::Config;

/// A flag the package doesn't have.
#[derive(Debug, Clone, PartialEq)]
pub struct UnknownFlag {
    /// The atom as written in the config.
    pub atom: String,
    /// The flag as written, without a leading `-`.
    pub flag: String,
    /// The package's closest flag, if one is close.
    pub nearest: Option<String>,
    /// The file and line it's on ("hosts/laptop.toml, line 12"), when
    /// the config was read from files.
    pub place: Option<String>,
}

/// A flag the config sets one way and the profile keeps the other way.
#[derive(Debug, Clone, PartialEq)]
pub struct DecidedFlag {
    /// The atom as written in the config.
    pub atom: String,
    /// The flag, without a leading `-`.
    pub flag: String,
    /// What the profile keeps it at.
    pub on: bool,
    /// The file and line it's on, as in [`UnknownFlag`].
    pub place: Option<String>,
}

/// Flags every package accepts without listing them (Portage's implicit
/// ones: the architecture, libc, kernel, prefix).
const IMPLICIT_PREFIXES: &[&str] = &["elibc_", "kernel_", "userland_", "arch_"];
const IMPLICIT: &[&str] = &[
    "prefix",
    "prefix-guest",
    "prefix-stack",
    "amd64",
    "arm",
    "arm64",
    "x86",
    "riscv",
    "ppc64",
    "loong",
];

/// The flags of every version of `name` (`category/name`) in every
/// repository. None when a repository has the package but no cache, or no
/// repository has it.
pub fn package_flags(root: &Path, name: &str) -> Option<BTreeSet<String>> {
    let (category, short) = name.split_once('/')?;
    let repos = std::fs::read_dir(root.join("var/db/repos")).ok()?;
    let mut flags = BTreeSet::new();
    let mut found = false;
    for repo in repos.flatten() {
        let repo = repo.path();
        let cache = repo.join("metadata/md5-cache").join(category);
        if !cache.is_dir() {
            if repo.join(category).join(short).is_dir() {
                return None;
            }
            continue;
        }
        for entry in std::fs::read_dir(&cache).into_iter().flatten().flatten() {
            let pf = entry.file_name().to_string_lossy().into_owned();
            let full = format!("{category}/{pf}");
            if crate::import::strip_version(&full) != Some(name) {
                continue;
            }
            found = true;
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                return None;
            };
            if let Some(iuse) = text.lines().find_map(|l| l.strip_prefix("IUSE=")) {
                flags.extend(
                    iuse.split_whitespace()
                        .map(|f| f.trim_start_matches(['+', '-']).to_string()),
                );
            }
        }
    }
    found.then_some(flags)
}

/// The `[pkg]` entries with USE flags bunny can check: (atom as written,
/// `category/name`, flags). Atoms with a version (`>=cat/pkg-1.0`) are
/// skipped.
fn entries_with_flags(config: &Config) -> impl Iterator<Item = (&str, &str, &[String])> {
    config.pkg.iter().filter_map(|(atom, settings)| {
        let name = atom.split(':').next().unwrap_or(atom);
        let plain = !name.starts_with(['<', '>', '=', '~', '!']) && name.contains('/');
        (plain && !settings.use_flags.is_empty()).then_some((
            atom.as_str(),
            name,
            settings.use_flags.as_slice(),
        ))
    })
}

/// Where the config sets this flag ("hosts/laptop.toml, line 12").
fn place_of(config: &Config, atom: &str, written: &str) -> Option<String> {
    crate::place::Key::item(&["pkg", atom, "use"], written)
        .and_then(|key| crate::place::describe(&config.sources, &key))
}

/// The config's own `[pkg] use` flags that their package doesn't have.
/// Flags with a `*` are skipped.
pub fn unknown_flags(config: &Config, root: &Path) -> Vec<UnknownFlag> {
    let mut found = Vec::new();
    for (atom, name, use_flags) in entries_with_flags(config) {
        let Some(flags) = package_flags(root, name) else {
            continue;
        };
        for written in use_flags {
            let flag = written.trim_start_matches('-');
            // `*`, and grouped forms like `PYTHON_TARGETS: python3_13`, are
            // left to emerge.
            let unusual = flag.contains(['*', ':', ' ']) || flag.chars().any(char::is_uppercase);
            if flag.is_empty() || unusual || is_implicit(flag) || flags.contains(flag) {
                continue;
            }
            found.push(UnknownFlag {
                atom: atom.to_string(),
                flag: flag.to_string(),
                nearest: nearest(flag, &flags),
                place: place_of(config, atom, written),
            });
        }
    }
    found
}

/// The config's own `[pkg] use` flags that the profile keeps the other way.
/// Asks Portage, which takes about a second, so only when there are flags.
pub fn decided_flags(config: &Config, runner: &mut dyn Runner) -> Vec<DecidedFlag> {
    let atoms: Vec<&str> = entries_with_flags(config).map(|(atom, ..)| atom).collect();
    if atoms.is_empty() {
        return Vec::new();
    }
    let decided = crate::helper::decided(runner, &atoms);
    let mut found = Vec::new();
    for (atom, _, use_flags) in entries_with_flags(config) {
        let Some(profile) = decided.get(atom) else {
            continue;
        };
        for written in use_flags {
            let (flag, kept_other_way, on) = match written.strip_prefix('-') {
                Some(flag) => (flag, &profile.on, true),
                None => (written.as_str(), &profile.off, false),
            };
            if kept_other_way.iter().any(|f| f == flag) {
                found.push(DecidedFlag {
                    atom: atom.to_string(),
                    flag: flag.to_string(),
                    on,
                    place: place_of(config, atom, written),
                });
            }
        }
    }
    found
}

fn is_implicit(flag: &str) -> bool {
    IMPLICIT.contains(&flag) || IMPLICIT_PREFIXES.iter().any(|p| flag.starts_with(p))
}

/// The package's flag closest to `flag`: one or two letters off, or one
/// that contains it (or is contained in it). None if nothing is close.
fn nearest(flag: &str, flags: &BTreeSet<String>) -> Option<String> {
    let mut best: Option<(usize, &String)> = None;
    for f in flags {
        let d = distance(flag, f);
        let close = d <= if flag.len() <= 4 { 1 } else { 2 };
        let within = flag.len() >= 3 && (f.contains(flag) || flag.contains(f.as_str()));
        if !(close || within) {
            continue;
        }
        if best.is_none_or(|(b, _)| d < b) {
            best = Some((d, f));
        }
    }
    best.map(|(_, f)| f.clone())
}

/// How many letters to change, add or remove to turn `a` into `b`.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let here = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb))
                .min(row[j] + 1)
                .min(here + 1);
            prev = here;
        }
    }
    row[b.len()]
}

/// The lines `bunny check` and the plan show, or None if there are none.
pub fn note(unknown: &[UnknownFlag]) -> Option<String> {
    if unknown.is_empty() {
        return None;
    }
    let mut out = String::from("USE flags that do nothing (the package doesn't have them):\n");
    for u in unknown {
        let hint = match &u.nearest {
            Some(n) => format!(" (did you mean {n}?)"),
            None => String::new(),
        };
        out.push_str(&format!("  ⚠ {}: {}{hint}\n", u.atom, u.flag));
        if let Some(place) = &u.place {
            out.push_str(&format!("    Where: {place}\n"));
        }
    }
    out.push_str(
        "  emerge ignores them. Fix or remove them in your config. To see a\n  \
         package's flags: emerge --pretend --verbose <package>\n",
    );
    Some(out)
}

/// The same for the flags the profile decides.
pub fn decided_note(decided: &[DecidedFlag]) -> Option<String> {
    let first = decided.first()?;
    let files = if first.on { "*.force" } else { "*.mask" };
    let mut out = String::from("USE flags Gentoo doesn't let you change here:\n");
    for d in decided {
        let kept = if d.on { "on" } else { "off" };
        out.push_str(&format!("  ⚠ {}: {} stays {kept}\n", d.atom, d.flag));
        if let Some(place) = &d.place {
            out.push_str(&format!("    Where: {place}\n"));
        }
    }
    out.push_str(&format!(
        "  Gentoo's profile (its defaults for your kind of computer) decides these,\n  \
         and emerge ignores your setting. Remove them from your config. Gentoo's\n  \
         files often say why, in a comment above the flag:\n    \
         grep -rw -B5 {} --include='{files}' /var/db/repos/gentoo/profiles\n",
        first.flag
    ));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Portage's answer, without Portage.
    struct Says(Option<&'static str>);

    impl Runner for Says {
        fn run(&mut self, _: &[String]) -> anyhow::Result<bool> {
            unreachable!("only asks")
        }
        fn output(&mut self, cmd: &[String]) -> anyhow::Result<Option<String>> {
            assert_eq!(cmd[3], "decided");
            Ok(self.0.map(str::to_string))
        }
    }

    const SENSORS: &str = r#"[pkg."sys-apps/lm-sensors"]
        use = ["abi_s390_64", "-abi_x86_64", "-abi_mips_n32", "static-libs"]
        "#;

    #[test]
    fn a_flag_the_profile_keeps_the_other_way_is_found() {
        let answer = concat!(
            r#"{"ok": true, "decided": {"sys-apps/lm-sensors": "#,
            r#"{"off": ["abi_mips_n32", "abi_s390_64"], "on": ["abi_x86_64"]}}}"#
        );
        let found = decided_flags(&config(SENSORS), &mut Says(Some(answer)));
        // "-abi_mips_n32" is off already, as asked: nothing to say.
        let kept: Vec<(&str, bool)> = found.iter().map(|d| (d.flag.as_str(), d.on)).collect();
        assert_eq!(kept, [("abi_s390_64", false), ("abi_x86_64", true)]);
        let shown = decided_note(&found).unwrap();
        assert!(shown.contains("⚠ sys-apps/lm-sensors: abi_s390_64 stays off\n"));
        assert!(shown.contains("⚠ sys-apps/lm-sensors: abi_x86_64 stays on\n"));
        assert!(shown.lines().all(|l| l.chars().count() <= 80), "{shown}");
    }

    #[test]
    fn nothing_is_said_when_portage_cannot_say() {
        for answer in [None, Some(""), Some(r#"{"ok": false, "reason": "x"}"#)] {
            assert!(decided_flags(&config(SENSORS), &mut Says(answer)).is_empty());
        }
        assert_eq!(decided_note(&[]), None);
    }

    fn repos(entries: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("var/db/repos/gentoo/metadata/md5-cache");
        for (pf, iuse) in entries {
            let path = cache.join(pf);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, format!("DESCRIPTION=x\nIUSE={iuse}\n")).unwrap();
        }
        dir
    }

    fn config(text: &str) -> Config {
        Config::parse(text).unwrap()
    }

    #[test]
    fn a_flag_the_package_does_not_have_is_found() {
        // The G16: Firefox's ebuild no longer has `lto`.
        let dir = repos(&[(
            "www-client/firefox-140.0",
            "+clang debug -telemetry pgo +openh264 python_targets_python3_13",
        )]);
        let cfg = config(
            r#"[pkg."www-client/firefox"]
            use = ["-debug", "pgo", "lto", "-telemetry", "openh264", "-gmp-autoupdate"]
            "#,
        );
        let found = unknown_flags(&cfg, dir.path());
        let names: Vec<&str> = found.iter().map(|u| u.flag.as_str()).collect();
        assert_eq!(names, ["lto", "gmp-autoupdate"]);
        let shown = note(&found).unwrap();
        assert!(shown.contains("⚠ www-client/firefox: lto\n"), "{shown}");
        assert!(shown.lines().all(|l| l.chars().count() <= 80), "{shown}");
    }

    /// Read from files, the note says which file and line each flag is on
    /// (roadmap 19d): here the host file, with the flag written as "-lto".
    #[test]
    fn a_flag_that_does_nothing_says_where_it_is() {
        let dir = repos(&[("www-client/firefox-140.0", "+clang debug pgo")]);
        let etc = tempfile::tempdir().unwrap();
        let path = etc.path().join("bunny.toml");
        std::fs::write(&path, "packages = [\"www-client/firefox\"]\n").unwrap();
        std::fs::create_dir_all(etc.path().join("hosts")).unwrap();
        std::fs::write(
            etc.path().join("hosts/laptop.toml"),
            "[pkg.\"www-client/firefox\"]\nuse = [\n    \"pgo\",\n    \"-lto\",\n]\n",
        )
        .unwrap();
        let cfg = Config::load_for_host(&path, Some("laptop")).unwrap();
        let found = unknown_flags(&cfg, dir.path());
        let shown = note(&found)
            .unwrap()
            .replace(&format!("{}/", etc.path().display()), "");
        assert!(
            shown.contains("⚠ www-client/firefox: lto\n    Where: hosts/laptop.toml, line 4\n"),
            "{shown}"
        );
    }

    #[test]
    fn flags_from_any_version_and_implicit_ones_count() {
        let dir = repos(&[
            ("app-misc/foo-1.0", "old"),
            ("app-misc/foo-2.0", "new"),
            ("app-misc/foo-bar-1.0", "other"),
        ]);
        let cfg = config(
            r#"[pkg."app-misc/foo"]
            use = ["old", "new", "elibc_glibc", "amd64", "other"]
            "#,
        );
        let found = unknown_flags(&cfg, dir.path());
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].flag, "other");
    }

    #[test]
    fn a_typo_gets_the_nearest_flag() {
        let dir = repos(&[("media-video/mpv-0.40", "vulkan wayland pipewire")]);
        let cfg = config(
            r#"[pkg."media-video/mpv"]
            use = ["vulkann", "-pipwire"]
            "#,
        );
        let found = unknown_flags(&cfg, dir.path());
        assert_eq!(found[0].nearest.as_deref(), Some("vulkan"));
        assert_eq!(found[1].nearest.as_deref(), Some("pipewire"));
        assert!(note(&found)
            .unwrap()
            .contains("vulkann (did you mean vulkan?)"));
    }

    #[test]
    fn nothing_is_said_without_a_cache_or_the_package() {
        let dir = tempfile::tempdir().unwrap();
        // An overlay without a metadata cache: bunny can't know its flags.
        std::fs::create_dir_all(dir.path().join("var/db/repos/guru/gui-apps/foo")).unwrap();
        let cfg = config(
            r#"[pkg."gui-apps/foo"]
            use = ["anything"]
            [pkg."app-misc/missing"]
            use = ["x"]
            [pkg.">=app-misc/versioned-1.0"]
            use = ["x"]
            "#,
        );
        assert!(unknown_flags(&cfg, dir.path()).is_empty());
        assert_eq!(note(&[]), None);
    }
}
