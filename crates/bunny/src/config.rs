//! `bunny.toml`: what the user wants their system to be.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use anyhow::{Context, Result};

use crate::place::{Key, Source};
use serde::Deserialize;

/// The whole config file.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub system: System,
    /// Packages to install, as `category/name` (the world set).
    #[serde(default)]
    pub packages: Vec<String>,
    /// Services to enable at boot, by plain name.
    #[serde(default)]
    pub services: Vec<String>,
    /// Package repositories (overlays) besides Gentoo's own, by the names in
    /// Gentoo's list of repositories, e.g. `["guru"]`.
    #[serde(default)]
    pub repositories: Vec<String>,
    /// Per-package settings, keyed by `category/name`.
    #[serde(default)]
    pub pkg: BTreeMap<String, PkgSettings>,
    /// Admin rights: sudo or doas, and who gets them. Not managed if absent.
    #[serde(default)]
    pub security: Option<crate::security::Security>,
    /// Boot menu settings.
    #[serde(default)]
    pub boot: crate::boot::Boot,
    /// How many saved generations to keep.
    #[serde(default)]
    pub generations: Generations,
    /// Developer mode: recording commands and sending reports.
    #[serde(default)]
    pub dev: crate::dev::Dev,
    /// What a graphical desktop needs from the base system.
    #[serde(default)]
    pub desktop: crate::desktop::Desktop,
    /// This computer's graphics cards and CPU features. Usually set in the
    /// host file, whose settings win.
    #[serde(default)]
    pub hardware: crate::hardware::Hardware,
    /// How packages are compiled here (make.conf's MAKEOPTS and CFLAGS).
    /// Usually set in the host file, whose settings win.
    #[serde(default)]
    pub build: crate::make_conf::Build,
    /// System files kept next to the config, copied into place: target →
    /// source.
    #[serde(default)]
    pub files: BTreeMap<String, crate::files::FileSpec>,
    /// The folder the config was read from, where `[files]` sources are.
    #[serde(skip)]
    pub dir: Option<std::path::PathBuf>,
    /// A DNS cache (and later more of the network).
    #[serde(default)]
    pub network: crate::network::Network,
    /// Flatpak apps, installed system-wide.
    #[serde(default)]
    pub flatpak: crate::flatpak::Flatpak,
    /// Earlier versions of your files (and later, copies on another drive).
    #[serde(default)]
    pub backup: crate::earlier::Backup,
    /// The host file read on top of this config, if there was one.
    #[serde(skip)]
    pub host: Option<HostLayer>,
    /// This computer's host file in /etc/bunny/hosts, when it exists but
    /// wasn't read because the config has its own `hosts/` folder without
    /// a file for this computer.
    #[serde(skip)]
    pub host_left_out: Option<std::path::PathBuf>,
    /// The files this config was read from, with their text: the main one,
    /// then the host file. Problems are looked up in them to say which file
    /// and line they're on.
    #[serde(skip)]
    pub sources: Vec<Source>,
}

/// `hosts/<host name>.toml` next to the config: what belongs to one
/// computer only, so the main config works on any machine. Its packages,
/// services and `[pkg]` settings are added to the main config's (its `[pkg]`
/// wins for the same package, and so do its `[hardware]` and `[build]`
/// settings).
/// `[machine]` records how `bunny install` set up this computer's disk;
/// bunny reads it but never changes disks from it.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Host {
    #[serde(default)]
    pub packages: Vec<String>,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub pkg: BTreeMap<String, PkgSettings>,
    #[serde(default)]
    pub machine: Option<Machine>,
    #[serde(default)]
    pub hardware: crate::hardware::Hardware,
    #[serde(default)]
    pub build: crate::make_conf::Build,
    /// Kernel options for this computer only, added to the main config's.
    #[serde(default)]
    pub boot: HostBoot,
    /// Files for this computer only (sources next to the main config); a
    /// target also in the main config's `[files]` takes this one.
    #[serde(default)]
    pub files: BTreeMap<String, crate::files::FileSpec>,
}

/// A host file's `[boot]`: `kernel_options` and the boot menu this computer
/// starts with (the rest is the same on every computer).
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HostBoot {
    #[serde(default)]
    pub kernel_options: Vec<String>,
    /// Added to the main config's (this computer's wins for the same name).
    #[serde(default)]
    pub other_starts: crate::boot::other_starts::Starts,
    /// Set by `bunny install --loader limine`; replaces the main config's.
    #[serde(default)]
    pub loader: Option<crate::boot::Loader>,
    /// Secure Boot on this computer; replaces the main config's.
    #[serde(default)]
    pub secure_boot: Option<bool>,
}

/// How this computer was set up (written by `bunny install`).
#[derive(Debug, Default, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Machine {
    pub disk: Option<String>,
    #[serde(default)]
    pub encrypted: bool,
    pub efi_uuid: Option<String>,
    pub root_uuid: Option<String>,
    pub luks_uuid: Option<String>,
    pub home_disk: Option<String>,
    pub swap: Option<String>,
    #[serde(default)]
    pub hibernate: bool,
    pub timezone: Option<String>,
    pub keymap: Option<String>,
}

/// The host file that was read, and what it held.
#[derive(Debug, PartialEq)]
pub struct HostLayer {
    pub name: String,
    pub path: std::path::PathBuf,
    pub machine: Option<Machine>,
    /// Read from /etc/bunny/hosts because the config (a copy somewhere
    /// else) has no `hosts/` folder of its own.
    pub borrowed: bool,
}

/// This computer's name: OpenRC's setting first (so it's right inside a
/// new system during install, too), then the running kernel's.
pub fn this_host(root: &Path) -> Option<String> {
    let from_conf = std::fs::read_to_string(root.join("etc/conf.d/hostname"))
        .ok()
        .and_then(|text| {
            text.lines()
                .filter_map(|l| l.trim().strip_prefix("hostname="))
                .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string())
                .next_back()
        });
    let from_etc = || {
        std::fs::read_to_string(root.join("etc/hostname"))
            .ok()
            .map(|t| t.trim().to_string())
    };
    let from_kernel = || {
        std::fs::read_to_string("/proc/sys/kernel/hostname")
            .ok()
            .map(|t| t.trim().to_string())
    };
    from_conf
        .filter(|h| !h.is_empty())
        .or_else(|| from_etc().filter(|h| !h.is_empty()))
        .or_else(|| from_kernel().filter(|h| !h.is_empty()))
}

/// Where the host file for `host` lives, for a config at `config`.
pub fn host_path(config: &Path, host: &str) -> std::path::PathBuf {
    config
        .parent()
        .unwrap_or(Path::new("."))
        .join("hosts")
        .join(format!("{host}.toml"))
}

/// Where this computer's host files live on the system.
pub const SYSTEM_HOSTS: &str = "/etc/bunny/hosts";

/// Which host file goes with the config at `config` for `host`.
///
/// `hosts/<host>.toml` next to the config, as always. A config with no
/// `hosts/` folder next to it (a copy in your home folder, say) borrows
/// this computer's file from `system_hosts` (normally /etc/bunny/hosts):
/// without it, the packages only this computer has (GRUB, the kernel…)
/// would look like they should be removed. Returns the file and whether
/// it was borrowed, or `Err` with this computer's file when the config
/// has a `hosts/` folder without a file for this computer (so it's left
/// out on purpose, and bunny says so).
pub fn host_file_for(
    config: &Path,
    host: &str,
    system_hosts: Option<&Path>,
) -> std::result::Result<Option<(std::path::PathBuf, bool)>, std::path::PathBuf> {
    let next_to = host_path(config, host);
    if next_to.is_file() {
        return Ok(Some((next_to, false)));
    }
    let Some(system_hosts) = system_hosts else {
        return Ok(None);
    };
    let system = system_hosts.join(format!("{host}.toml"));
    if !system.is_file() || same_file(&system, &next_to) {
        return Ok(None);
    }
    if next_to.parent().is_some_and(Path::is_dir) {
        return Err(system);
    }
    Ok(Some((system, true)))
}

/// Whether two paths name the same file (or the same missing one).
fn same_file(a: &Path, b: &Path) -> bool {
    match (
        a.canonicalize(),
        b.parent().and_then(|p| p.canonicalize().ok()),
    ) {
        (Ok(a), Some(b_dir)) => b.file_name().is_some_and(|n| a == b_dir.join(n)),
        _ => a == b,
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct System {
    #[serde(default)]
    pub init: Init,
    #[serde(default = "default_true")]
    pub multilib: bool,
    /// Gentoo's plain profile ("minimal") or its desktop one ("desktop").
    /// Not set: bunny leaves the profile as it is.
    #[serde(default)]
    pub profile: Option<crate::profile::Profile>,
    /// Licences every package may have, like `["@FREE",
    /// "@BINARY-REDISTRIBUTABLE"]` (Portage's ACCEPT_LICENSE); `["*"]`
    /// accepts every licence. Not set: what make.conf says (`bunny install`
    /// writes `-* @FREE @BINARY-REDISTRIBUTABLE`).
    #[serde(default)]
    pub licenses: Option<Vec<String>>,
    /// What bunny does when an install needs more settings in the config.
    #[serde(default)]
    pub needed_settings: NeededSettings,
}

/// `[system] needed_settings` (the maintainer, December 29, 2026). There's
/// no value that writes them without asking.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NeededSettings {
    /// Shows the lines and asks whether bunny should write them.
    #[default]
    Ask,
    /// Shows the lines and stops.
    Show,
}

/// `[generations]`: old ones are removed after each switch, keeping the
/// newest `keep` (decided December 13, 2026: on by default, keep 10). `keep
/// = 0` never removes any automatically (`bunny clean` still works).
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Generations {
    #[serde(default = "default_keep")]
    pub keep: usize,
}

impl Default for Generations {
    fn default() -> Self {
        Self {
            keep: default_keep(),
        }
    }
}

fn default_keep() -> usize {
    10
}

impl Default for System {
    fn default() -> Self {
        Self {
            init: Init::default(),
            multilib: true,
            profile: None,
            licenses: None,
            needed_settings: NeededSettings::default(),
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Default, Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Init {
    #[default]
    Openrc,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PkgSettings {
    /// USE flags, e.g. `["pgo", "-telemetry"]`.
    #[serde(default, rename = "use")]
    pub use_flags: Vec<String>,
    /// Versions to accept beyond stable ones, e.g. `["~amd64"]` for testing
    /// versions (Portage's package.accept_keywords).
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Licences to accept for this package beyond the system-wide ones, e.g.
    /// `["Spotify"]` (Portage's package.license).
    #[serde(default)]
    pub license: Vec<String>,
    /// `false`: always compile this package instead of downloading Gentoo's
    /// prebuilt copy (emerge's `--usepkg-exclude`). For a package whose
    /// prebuilt copies were all built with flags that don't fit (bunny's
    /// fixer sets this when that's the only way). Unset: prebuilt when a
    /// matching one exists, like everything else.
    #[serde(default)]
    pub prebuilt: Option<bool>,
}

/// Something wrong with the config, explained for humans.
#[derive(Debug, PartialEq)]
pub struct Problem {
    pub what: String,
    pub fix: String,
    /// What it's about in the config, so bunny can say which file and line
    /// (see [`Config::place`]). `None` for problems that aren't about one
    /// setting.
    pub at: Option<crate::place::Key>,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\n    Fix: {}", self.what, self.fix)
    }
}

impl Config {
    /// USE flags per package as they should be applied: the config's own,
    /// plus Bunny Linux defaults for packages bunny installs itself and the
    /// ones `[desktop]` needs. A package's own `[pkg]` entry always wins over
    /// a default.
    pub fn use_flags(&self) -> BTreeMap<String, Vec<String>> {
        let mut flags: BTreeMap<String, Vec<String>> = self
            .pkg
            .iter()
            .filter(|(_, s)| !s.use_flags.is_empty())
            .map(|(atom, s)| (atom.clone(), s.use_flags.clone()))
            .collect();
        for (atom, defaults) in self
            .desktop
            .use_flags()
            .iter()
            .copied()
            .chain(self.hardware.decoding_use())
        {
            if !self.pkg.contains_key(atom) {
                let entry = flags.entry(atom.to_string()).or_default();
                for flag in defaults {
                    if !entry.iter().any(|f| f == flag) {
                        entry.push(flag.to_string());
                    }
                }
            }
        }
        // Added even next to the package's own flags (kernel-open, say):
        // leaving it out isn't a choice anyone means to make. `-dist-kernel`
        // in `[pkg]` still turns it off.
        for (atom, extra) in self.dist_kernel_use() {
            let entry = flags.entry(atom.to_string()).or_default();
            for flag in extra {
                let off = format!("-{flag}");
                if !entry.iter().any(|f| f == flag || *f == off) {
                    entry.push(flag.to_string());
                }
            }
        }
        if let Some(sec) = &self.security {
            let mut defaults_for: Vec<_> = sec.privilege.default_use(sec.persist).to_vec();
            // sudo kept in `packages` next to doas still gets its default
            // (without it, dropping `-sendmail` pulls in a mail server).
            let sudo = crate::security::Privilege::Sudo;
            if sec.privilege != sudo && self.packages.iter().any(|p| p == sudo.package()) {
                defaults_for.extend_from_slice(sudo.default_use(false));
            }
            for (atom, defaults) in defaults_for {
                if !self.pkg.contains_key(atom) {
                    flags.insert(
                        atom.to_string(),
                        defaults.iter().map(|f| f.to_string()).collect(),
                    );
                }
            }
        }
        flags
    }

    /// `[build]` as it should be applied: the config's own, plus the global
    /// USE flags `[desktop]` needs. Gentoo's desktop profile has them on
    /// already, so they're only added on top of the minimal one (or when
    /// the config doesn't choose).
    pub fn wanted_build(&self) -> crate::make_conf::Build {
        let mut build = self.build.clone();
        if self.system.profile != Some(crate::profile::Profile::Desktop) {
            build.added_use = self
                .desktop
                .global_use()
                .iter()
                .map(|f| f.to_string())
                .collect();
        }
        // Secure Boot: Gentoo's packages that make boot files (the
        // distribution kernels) sign them with sbctl's key.
        if self.boot.secure_boot && !build.added_use.iter().any(|f| f == "secureboot") {
            build.added_use.push("secureboot".to_string());
        }
        build
    }

    /// Services to start at boot: `services`, plus the ones `[desktop]` needs.
    pub fn wanted_services(&self) -> Vec<String> {
        let mut all = self.services.clone();
        for service in self.desktop.services() {
            if !all.iter().any(|s| s == service) {
                all.push(service.to_string());
            }
        }
        all
    }

    /// Whether a package, service or package's USE flags are in effect only
    /// because of `[desktop]` (not also written in the config itself), so
    /// `plan` and `diff` can say where they come from.
    pub fn added_by_desktop(&self, name: &str) -> bool {
        let package =
            self.desktop.packages().contains(&name) && !self.packages.iter().any(|p| p == name);
        let service =
            self.desktop.services().contains(&name) && !self.services.iter().any(|s| s == name);
        let flags = self.desktop.use_flags().iter().any(|(a, _)| *a == name)
            && !self.pkg.contains_key(name);
        package || service || flags
    }

    /// Whether a package or package's USE flags are in effect only because
    /// of `[hardware]`'s video decoding, for "(from [hardware])".
    /// Kernel modules that live outside the kernel (NVIDIA's driver, ZFS…)
    /// have to be rebuilt for each new kernel. With Gentoo's distribution
    /// kernels, the `dist-kernel` USE flag does that on every kernel update;
    /// without it, a kernel update can leave NVIDIA with no driver. Added
    /// for the ones the config installs, when it uses a distribution kernel.
    pub fn dist_kernel_use(&self) -> Vec<(&'static str, &'static [&'static str])> {
        const DIST_KERNELS: &[&str] = &["sys-kernel/gentoo-kernel-bin", "sys-kernel/gentoo-kernel"];
        const MODULES: &[&str] = &[
            "x11-drivers/nvidia-drivers",
            "sys-fs/zfs-kmod",
            "app-emulation/virtualbox-modules",
            "net-wireless/broadcom-sta",
        ];
        if !self
            .packages
            .iter()
            .any(|p| DIST_KERNELS.contains(&p.as_str()))
        {
            return Vec::new();
        }
        MODULES
            .iter()
            .filter(|m| self.packages.iter().any(|p| p == *m))
            .map(|m| (*m, &["dist-kernel"][..]))
            .collect()
    }

    pub fn added_by_hardware(&self, name: &str) -> bool {
        let package = self.hardware.decoding_packages().contains(&name)
            && !self.packages.iter().any(|p| p == name);
        let flags = self.hardware.decoding_use().iter().any(|(a, _)| *a == name)
            && !self.pkg.contains_key(name);
        package || flags
    }

    /// Whether a package is in the world set only because of `[flatpak]`.
    pub fn added_by_flatpak(&self, name: &str) -> bool {
        self.flatpak.packages().contains(&name) && !self.packages.iter().any(|p| p == name)
    }

    /// Whether a package is in the world set only because of `[network]`.
    pub fn added_by_network(&self, name: &str) -> bool {
        self.network.packages().contains(&name) && !self.packages.iter().any(|p| p == name)
    }

    /// Packages the config says to always compile (`prebuilt = false`).
    pub fn compile_from_source(&self) -> Vec<String> {
        self.pkg
            .iter()
            .filter(|(_, s)| s.prebuilt == Some(false))
            .map(|(atom, _)| atom.clone())
            .collect()
    }

    /// Accepted keywords per package, from `[pkg] keywords`.
    pub fn keywords(&self) -> BTreeMap<String, Vec<String>> {
        self.pkg
            .iter()
            .filter(|(_, s)| !s.keywords.is_empty())
            .map(|(atom, s)| (atom.clone(), s.keywords.clone()))
            .collect()
    }

    /// Accepted licences per package, from `[pkg] license`, plus `*/*` for
    /// `[system] licenses` when it's set (it sorts first; Portage applies
    /// it before the per-package lines anyway).
    pub fn licenses(&self) -> BTreeMap<String, Vec<String>> {
        let mut all: BTreeMap<String, Vec<String>> = self
            .pkg
            .iter()
            .filter(|(_, s)| !s.license.is_empty())
            .map(|(atom, s)| (atom.clone(), s.license.clone()))
            .collect();
        if let Some(system) = &self.system.licenses {
            all.insert(ALL_PACKAGES.to_string(), system.clone());
        }
        all
    }

    /// Reads the config and, if there is one, this computer's host file
    /// (borrowed from /etc/bunny/hosts for a copy with no `hosts/` folder;
    /// see [`host_file_for`]).
    pub fn load(path: &Path) -> Result<Self> {
        let host = this_host(Path::new("/"));
        Self::load_with(path, host.as_deref(), Some(Path::new(SYSTEM_HOSTS)))
    }

    /// Reads the config and the host file for `host` next to it (if it
    /// exists).
    pub fn load_for_host(path: &Path, host: Option<&str>) -> Result<Self> {
        Self::load_with(path, host, None)
    }

    /// Reads the config and the host file for `host`, borrowing it from
    /// `system_hosts` as [`host_file_for`] says.
    pub fn load_with(path: &Path, host: Option<&str>, system_hosts: Option<&Path>) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("Couldn't read {}", path.display()))?;
        let mut config = Self::parse(&text)
            .with_context(|| format!("{} has a mistake in it", path.display()))?;
        config.sources.push(Source {
            path: path.to_path_buf(),
            text,
        });
        config.dir = Some(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf(),
        );
        if let Some(name) = host {
            match host_file_for(path, name, system_hosts) {
                Ok(Some((host_file, borrowed))) => {
                    let text = std::fs::read_to_string(&host_file)
                        .with_context(|| format!("Couldn't read {}", host_file.display()))?;
                    let layer: Host = crate::toml_help::parse(&text).with_context(|| {
                        format!(
                            "{} (the settings for this computer) has a mistake in it",
                            host_file.display()
                        )
                    })?;
                    config.sources.push(Source {
                        path: host_file.clone(),
                        text,
                    });
                    config.add_host(name, host_file, layer);
                    if let Some(h) = config.host.as_mut() {
                        h.borrowed = borrowed;
                    }
                }
                Ok(None) => {}
                Err(left_out) => config.host_left_out = Some(left_out),
            }
        }
        Ok(config)
    }

    /// Adds a host file's settings on top of this config.
    pub fn add_host(&mut self, name: &str, path: std::path::PathBuf, host: Host) {
        for atom in host.packages {
            if !self.packages.contains(&atom) {
                self.packages.push(atom);
            }
        }
        for service in host.services {
            if !self.services.contains(&service) {
                self.services.push(service);
            }
        }
        for (atom, settings) in host.pkg {
            self.pkg.insert(atom, settings);
        }
        self.hardware.add_host(host.hardware);
        self.build.add_host(host.build);
        self.files.extend(host.files);
        if let Some(loader) = host.boot.loader {
            self.boot.loader = loader;
        }
        if let Some(on) = host.boot.secure_boot {
            self.boot.secure_boot = on;
        }
        self.boot.other_starts.extend(host.boot.other_starts);
        for option in host.boot.kernel_options {
            if !self.boot.kernel_options.contains(&option) {
                self.boot.kernel_options.push(option);
            }
        }
        self.host = Some(HostLayer {
            name: name.to_string(),
            path,
            machine: host.machine,
            borrowed: false,
        });
    }

    /// Which file and line `problem` is on, like `hosts/laptop.toml, line
    /// 20`. `None` when it isn't about one setting, or the setting isn't in
    /// the files (bunny added it, or the config wasn't read from a file).
    pub fn place(&self, problem: &Problem) -> Option<String> {
        crate::place::describe(&self.sources, problem.at.as_ref()?)
    }

    /// `problem` for people: what's wrong, which file and line (when bunny
    /// can tell), and how to fix it.
    pub fn show(&self, problem: &Problem) -> String {
        match self.place(problem) {
            Some(at) => format!(
                "{}\n    Where: {at}\n    Fix: {}",
                problem.what, problem.fix
            ),
            None => problem.to_string(),
        }
    }

    /// Where `[files]` sources are: the config's folder.
    pub fn files_dir(&self) -> std::path::PathBuf {
        self.dir.clone().unwrap_or_else(|| ".".into())
    }

    pub fn parse(text: &str) -> Result<Self> {
        toml::from_str(text).map_err(|err| {
            let message = err.to_string();
            match misplaced_top_level_key(&message) {
                Some(key) => anyhow::anyhow!(
                    "{message}\n\
                     `{key}` ended up inside a [section] because it comes after one.\n\
                     In TOML, everything below a [section] header belongs to that section.\n\
                     Fix: move `{key}` above the first [section] in the file."
                ),
                // Everything else: the reader's message, then what it
                // means and the fix (`toml_help.rs`).
                None => match crate::toml_help::parse::<Self>(text) {
                    Err(explained) => explained,
                    Ok(_) => anyhow::Error::new(err),
                },
            }
        })
    }

    /// A warning, not a problem: repositories are listed but git, which
    /// downloads them, isn't in `packages` (a switch would remove it, and the
    /// repositories would stop updating).
    pub fn repositories_without_git(&self) -> Option<String> {
        if self.repositories.is_empty() || self.packages.iter().any(|p| p == "dev-vcs/git") {
            return None;
        }
        Some(format!(
            "⚠ `repositories` lists {}, but git isn't in `packages`. bunny downloads\n    \
             repositories with git, so without it they stop updating.\n    \
             Fix: bunny add dev-vcs/git (or take the repositories out if you don't want them).",
            self.repositories.join(", ")
        ))
    }

    /// Checks that go beyond "is this valid TOML".
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        problems.extend(crate::files::problems(&self.files, &self.files_dir()));
        problems.extend(self.network.problems(&self.wanted_services()));
        problems.extend(self.flatpak.problems());
        problems.extend(self.backup.problems());

        for atom in &self.packages {
            if !is_package_name(atom) {
                problems.push(Problem {
                    what: format!("\"{atom}\" in `packages` isn't a full package name."),
                    fix: "Use category/name, for example \"www-client/firefox\".".into(),
                    at: Key::item(&["packages"], atom),
                });
            }
        }
        check_duplicates(&self.packages, &["packages"], &mut problems);

        for name in &self.services {
            if name.is_empty() || name.contains('/') || name.contains(char::is_whitespace) {
                problems.push(Problem {
                    what: format!("\"{name}\" in `services` isn't a valid service name."),
                    fix: "Use the plain service name, for example \"sshd\".".into(),
                    at: Key::item(&["services"], name),
                });
            }
        }
        check_duplicates(&self.services, &["services"], &mut problems);

        for (atom, settings) in &self.pkg {
            if !is_package_name(atom) {
                problems.push(Problem {
                    what: format!("[pkg.\"{atom}\"] isn't a full package name."),
                    fix: "Use category/name, for example [pkg.\"www-client/firefox\"].".into(),
                    at: Key::entry(&["pkg", atom]),
                });
            }
            for flag in &settings.use_flags {
                if !is_use_flag(flag) {
                    problems.push(Problem {
                        what: format!("\"{flag}\" in the USE flags for {atom} isn't a valid flag."),
                        fix: "Flags are words like \"pgo\", or \"-telemetry\" to turn one off."
                            .into(),
                        at: Key::item(&["pkg", atom, "use"], flag),
                    });
                }
            }
            check_use_conflicts(atom, &settings.use_flags, &mut problems);
            for keyword in &settings.keywords {
                if !is_keyword(keyword) {
                    problems.push(Problem {
                        what: format!("\"{keyword}\" in the keywords for {atom} isn't a keyword."),
                        fix: "Use \"~amd64\" for testing versions (or \"**\" for any version, \
                              including unreleased ones from git)."
                            .into(),
                        at: Key::item(&["pkg", atom, "keywords"], keyword),
                    });
                }
            }
            for name in &settings.license {
                if !is_licence_name(name) {
                    problems.push(Problem {
                        what: format!(
                            "\"{name}\" in the licences for {atom} isn't a licence name."
                        ),
                        fix:
                            "Use the licence's name as Gentoo writes it, like \"Spotify\" \
                              (emerge says which one), or a group like \"@BINARY-REDISTRIBUTABLE\"."
                                .into(),
                        at: Key::item(&["pkg", atom, "license"], name),
                    });
                }
            }
        }

        if let Some(names) = &self.system.licenses {
            if names.is_empty() {
                problems.push(Problem {
                    what:
                        "`licenses` in [system] is an empty list, which accepts no licence at all \
                           (not even free ones)."
                            .into(),
                    fix: "Remove the line to keep the default, or list what to accept, like \
                          [\"@FREE\", \"@BINARY-REDISTRIBUTABLE\"]."
                        .into(),
                    at: Key::entry(&["system", "licenses"]),
                });
            }
            for name in names {
                if !is_licence_name(name) {
                    problems.push(Problem {
                        what: format!("\"{name}\" in `licenses` in [system] isn't a licence name."),
                        fix: "Use licence names and groups, like [\"@FREE\", \
                              \"@BINARY-REDISTRIBUTABLE\"], or [\"*\"] to accept every licence."
                            .into(),
                        at: Key::item(&["system", "licenses"], name),
                    });
                }
            }
        }

        for name in &self.repositories {
            if !is_repository_name(name) {
                problems.push(Problem {
                    what: format!("\"{name}\" in `repositories` isn't a repository name."),
                    fix: "Use the name from Gentoo's list, like \"guru\" \
                          (see https://repos.gentoo.org)."
                        .into(),
                    at: Key::item(&["repositories"], name),
                });
            } else if name == "gentoo" {
                problems.push(Problem {
                    what: "\"gentoo\" is in `repositories`, but Gentoo's own is always there."
                        .into(),
                    fix: "Remove it from the list.".into(),
                    at: Key::item(&["repositories"], "gentoo"),
                });
            }
        }
        check_duplicates(&self.repositories, &["repositories"], &mut problems);
        for option in &self.boot.kernel_options {
            if let Some(why) = crate::boot::options::invalid(option) {
                problems.push(Problem {
                    what: format!("In [boot]: {why}."),
                    fix: "Write each option as its own string, like \
                          [\"i915.enable_dpcd_backlight=1\", \"quiet\"]."
                        .into(),
                    at: Key::item(&["boot", "kernel_options"], option),
                });
            }
        }
        check_duplicates(
            &self.boot.kernel_options,
            &["boot", "kernel_options"],
            &mut problems,
        );
        for (title, name) in &self.boot.other_starts {
            if let Some(why) = crate::boot::other_starts::invalid(title, name) {
                problems.push(Problem {
                    what: format!("In [boot] other_starts: {why}."),
                    fix: "Write the name you want in the menu, then the firmware's name for \
                          that start, like { Windows = \"Windows Boot Manager\" }."
                        .into(),
                    at: Key::item(&["boot", "other_starts"], title),
                });
            }
        }
        if !self.boot.other_starts.is_empty() && self.boot.loader != crate::boot::Loader::Limine {
            problems.push(Problem {
                what: "[boot] other_starts only works with Limine for now, and this computer \
                       starts with GRUB."
                    .into(),
                fix: "Take the line out. The firmware's own boot menu (often Esc, F8, F11 or \
                      F12 while the computer starts) can start the others."
                    .into(),
                at: Key::item(&["boot"], "other_starts"),
            });
        }
        problems.extend(self.hardware.problems());
        problems.extend(self.build.problems());

        problems
    }
}

/// Top-level keys that are easy to accidentally put below a `[section]`.
const TOP_LEVEL_KEYS: [&str; 3] = ["packages", "services", "repositories"];

/// If a TOML error is a top-level key that landed inside a section, returns it.
fn misplaced_top_level_key(message: &str) -> Option<&'static str> {
    // At the top level the error lists `system` as an expected field;
    // inside a section it doesn't.
    if message.contains("`system`") {
        return None;
    }
    TOP_LEVEL_KEYS
        .into_iter()
        .find(|key| message.contains(&format!("unknown field `{key}`")))
}

/// `category/name`, optionally with a slot (`category/name:slot`),
/// using the characters Gentoo allows.
pub fn is_package_name(s: &str) -> bool {
    let (atom, slot) = match s.split_once(':') {
        Some((atom, slot)) => (atom, Some(slot)),
        None => (s, None),
    };
    let Some((cat, name)) = atom.split_once('/') else {
        return false;
    };
    let ok = |part: &str| {
        !part.is_empty()
            && !part.starts_with(['-', '.', '+'])
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+_.-".contains(c))
    };
    ok(cat) && ok(name) && !name.contains('/') && slot.is_none_or(ok)
}

/// A keyword for package.accept_keywords: `amd64`, `~amd64`, `**`, `~*`, `*`.
fn is_keyword(s: &str) -> bool {
    if matches!(s, "**" | "~*" | "*") {
        return true;
    }
    let arch = s.strip_prefix('~').unwrap_or(s);
    let mut chars = arch.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The `[pkg]` key bunny uses for `[system] licenses` in [`Config::licenses`]
/// (and in its package.license file).
pub const ALL_PACKAGES: &str = "*/*";

/// A licence name as Gentoo writes them (`Spotify`, `GPL-2+`,
/// `MPL-2.0`), a group of them (`@FREE`), or `*` for every licence.
pub fn is_licence_name(s: &str) -> bool {
    if s == "*" {
        return true;
    }
    let name = s.strip_prefix('@').unwrap_or(s);
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || "+_.-".contains(c))
}

/// A repository name as Portage allows: letters, digits, `_` and `-`, not
/// starting with `-`.
pub fn is_repository_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// A USE flag, optionally prefixed with `-` to disable it.
fn is_use_flag(s: &str) -> bool {
    let flag = s.strip_prefix('-').unwrap_or(s);
    let mut chars = flag.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || "+_@-".contains(c))
}

fn check_duplicates(items: &[String], path: &[&str], problems: &mut Vec<Problem>) {
    let field = path.last().copied().unwrap_or_default();
    let mut seen = std::collections::BTreeSet::new();
    for item in items {
        if !seen.insert(item) {
            problems.push(Problem {
                what: format!("\"{item}\" is listed twice in `{field}`."),
                fix: "Remove one of them.".into(),
                at: Key::item(path, item),
            });
        }
    }
}

fn check_use_conflicts(atom: &str, flags: &[String], problems: &mut Vec<Problem>) {
    for flag in flags.iter().filter(|f| !f.starts_with('-')) {
        if flags.iter().any(|f| f.strip_prefix('-') == Some(flag)) {
            problems.push(Problem {
                what: format!("{atom} has the USE flag \"{flag}\" both on and off."),
                fix: format!("Keep either \"{flag}\" or \"-{flag}\"."),
                at: Key::item(&["pkg", atom, "use"], flag),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repositories_without_git_warn() {
        let c = Config::parse("packages = []\nrepositories = [\"guru\"]\n").unwrap();
        let w = c.repositories_without_git().unwrap();
        assert!(w.contains("lists guru, but git isn't in `packages`"), "{w}");
        assert!(w.contains("bunny add dev-vcs/git"), "{w}");
        let ok =
            Config::parse("packages = [\"dev-vcs/git\"]\nrepositories = [\"guru\"]\n").unwrap();
        assert_eq!(ok.repositories_without_git(), None);
        // No repositories: no git needed.
        assert_eq!(
            Config::parse("packages = []\n")
                .unwrap()
                .repositories_without_git(),
            None
        );
    }

    #[test]
    fn generations_keep_ten_unless_told_otherwise() {
        assert_eq!(Config::parse("").unwrap().generations.keep, 10);
        let c = Config::parse("[generations]\nkeep = 3\n").unwrap();
        assert_eq!(c.generations.keep, 3);
        assert_eq!(
            Config::parse("[generations]\nkeep = 0\n")
                .unwrap()
                .generations
                .keep,
            0
        );
        assert!(Config::parse("[generations]\nkep = 3\n").is_err());
    }

    #[test]
    fn checks_keywords_and_repositories() {
        let c = Config::parse(
            "repositories = [\"guru\", \"hyproverlay\"]\n\
             [pkg.\"gui-wm/dwl\"]\nkeywords = [\"~amd64\"]\n\
             [pkg.\"gui-libs/scenefx\"]\nkeywords = [\"**\"]\n",
        )
        .unwrap();
        assert!(c.problems().is_empty(), "{:?}", c.problems());
        assert_eq!(c.keywords()["gui-wm/dwl"], ["~amd64"]);
        assert!(!c.use_flags().contains_key("gui-wm/dwl"));

        let bad = Config::parse(
            "repositories = [\"guru\", \"guru\", \"my repo\", \"gentoo\"]\n\
             [pkg.\"gui-wm/dwl\"]\nkeywords = [\"amd64~\"]\n",
        )
        .unwrap();
        let text: Vec<String> = bad.problems().iter().map(|p| p.what.clone()).collect();
        assert!(
            text.iter()
                .any(|t| t.contains("\"amd64~\" in the keywords")),
            "{text:?}"
        );
        assert!(text
            .iter()
            .any(|t| t.contains("\"my repo\" in `repositories`")));
        assert!(text.iter().any(|t| t.contains("\"guru\" is listed twice")));
        assert!(text
            .iter()
            .any(|t| t.contains("Gentoo's own is always there")));

        // The section trap catches `repositories` too.
        let err = Config::parse("[system]\nrepositories = []")
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("`repositories` ended up inside a [section]"),
            "{err}"
        );
    }

    #[test]
    fn checks_licences() {
        let c = Config::parse(
            "[system]\nlicenses = [\"@FREE\", \"@BINARY-REDISTRIBUTABLE\"]\n\
             [pkg.\"media-sound/spotify\"]\nlicense = [\"Spotify\"]\n\
             [pkg.\"app-misc/x\"]\nlicense = [\"GPL-2+\", \"MPL-2.0\", \"*\"]\n",
        )
        .unwrap();
        assert!(c.problems().is_empty(), "{:?}", c.problems());
        let all = c.licenses();
        assert_eq!(all["media-sound/spotify"], ["Spotify"]);
        assert_eq!(all[ALL_PACKAGES], ["@FREE", "@BINARY-REDISTRIBUTABLE"]);
        // `*/*` sorts first.
        assert_eq!(all.keys().next().map(String::as_str), Some(ALL_PACKAGES));

        // Not set: nothing system-wide.
        let c = Config::parse("[pkg.\"media-sound/spotify\"]\nlicense = [\"Spotify\"]\n").unwrap();
        assert!(!c.licenses().contains_key(ALL_PACKAGES));
        assert_eq!(c.system.licenses, None);

        let bad = Config::parse(
            "[system]\nlicenses = [\"-*\", \"@FREE\"]\n\
             [pkg.\"media-sound/spotify\"]\nlicense = [\"Spotify; rm\", \"-Spotify\"]\n",
        )
        .unwrap();
        let text: Vec<String> = bad.problems().iter().map(|p| p.what.clone()).collect();
        assert_eq!(text.len(), 3, "{text:?}");
        assert!(text
            .iter()
            .any(|t| t.contains("\"-*\" in `licenses` in [system]")));
        assert!(text
            .iter()
            .any(|t| t.contains("\"Spotify; rm\" in the licences")));

        let empty = Config::parse("[system]\nlicenses = []\n").unwrap();
        assert!(empty.problems()[0]
            .what
            .contains("accepts no licence at all"));

        assert!(is_licence_name("@BINARY-REDISTRIBUTABLE"));
        assert!(is_licence_name("all-rights-reserved"));
        assert!(!is_licence_name("@"));
        assert!(!is_licence_name(""));
        assert!(!is_licence_name("a b"));
    }

    #[test]
    fn adds_the_host_file_on_top() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("bunny.toml");
        std::fs::write(
            &config,
            "packages = [\"app-misc/tmux\", \"sys-fs/btrfs-progs\"]\nservices = [\"sshd\"]\n\
             [pkg.\"app-misc/tmux\"]\nuse = [\"vim-syntax\"]\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.path().join("hosts")).unwrap();
        std::fs::write(
            dir.path().join("hosts/laptop.toml"),
            "packages = [\"sys-fs/btrfs-progs\", \"sys-fs/cryptsetup\"]\nservices = [\"tlp\"]\n\
             [pkg.\"app-misc/tmux\"]\nuse = [\"-vim-syntax\"]\n\
             [hardware]\nvideo_cards = [\"intel\", \"nvidia\"]\n\
             [machine]\ndisk = \"/dev/vda\"\nencrypted = true\ntimezone = \"UTC\"\n",
        )
        .unwrap();

        let c = Config::load_for_host(&config, Some("laptop")).unwrap();
        assert_eq!(
            c.packages,
            ["app-misc/tmux", "sys-fs/btrfs-progs", "sys-fs/cryptsetup"]
        );
        assert_eq!(c.services, ["sshd", "tlp"]);
        assert_eq!(c.pkg["app-misc/tmux"].use_flags, ["-vim-syntax"]);
        assert_eq!(
            c.hardware.video_cards.as_deref(),
            Some(&["intel".to_string(), "nvidia".to_string()][..])
        );
        let host = c.host.as_ref().unwrap();
        assert_eq!(host.name, "laptop");
        assert!(host.machine.as_ref().unwrap().encrypted);
        // Listed in both files: not a duplicate.
        assert!(c.problems().is_empty(), "{:?}", c.problems());

        // Another computer: just the main config.
        let c = Config::load_for_host(&config, Some("desktop")).unwrap();
        assert_eq!(c.packages.len(), 2);
        assert!(c.host.is_none());
    }

    #[test]
    fn problems_say_which_file_and_line() {
        // The G16, December 16: taking iwd out of the host file left
        // `services = [""]`, and bunny didn't say which of the two files.
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("bunny.toml");
        std::fs::write(
            &config,
            "packages = [\"app-misc/tmux\"]\nservices = [\"sshd\"]\n\n\
             [pkg.\"app-misc/tmux\"]\nuse = [\n  \"vim-syntax\",\n  \"bad!flag\",\n]\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.path().join("hosts")).unwrap();
        let host = dir.path().join("hosts/laptop.toml");
        std::fs::write(
            &host,
            "packages = [\"sys-kernel/gentoo-kernel-bin\"]\n\nservices = [\n  \"\",\n]\n\n\
             [build]\ncflags = \"\"\n",
        )
        .unwrap();

        let c = Config::load_for_host(&config, Some("laptop")).unwrap();
        let shown: Vec<String> = c.problems().iter().map(|p| c.show(p)).collect();
        assert_eq!(shown.len(), 3, "{shown:#?}");
        let find = |what: &str| {
            shown
                .iter()
                .find(|s| s.contains(what))
                .unwrap_or_else(|| panic!("{what} in {shown:#?}"))
                .clone()
        };
        let host_name = host.display().to_string();
        let main_name = config.display().to_string();
        let empty = find("isn't a valid service name");
        assert!(
            empty.contains(&format!("Where: {host_name}, line 4\n")),
            "{empty}"
        );
        assert!(
            empty.contains("    Fix: Use the plain service name"),
            "{empty}"
        );
        let flag = find("bad!flag");
        assert!(
            flag.contains(&format!("Where: {main_name}, line 7\n")),
            "{flag}"
        );
        let cflags = find("`cflags` in [build] is empty");
        assert!(
            cflags.contains(&format!("Where: {host_name}, line 8\n")),
            "{cflags}"
        );

        // Read from text, not a file: no "Where", the rest as before.
        let c = Config::parse("services = [\"\"]\n").unwrap();
        let problem = &c.problems()[0];
        assert_eq!(c.show(problem), problem.to_string());
        assert!(!c.show(problem).contains("Where"));
    }

    #[test]
    fn a_problem_bunny_added_itself_has_no_line() {
        // `[network] dns_cache` without NetworkManager is about a setting
        // that's there; a desktop's own services aren't in any file.
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("bunny.toml");
        std::fs::write(
            &config,
            "services = [\"sshd\"]\n\n[network]\ndns_cache = true\n",
        )
        .unwrap();
        let c = Config::load_for_host(&config, None).unwrap();
        let problems = c.problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(
            c.place(&problems[0]),
            Some(format!("{}, line 4", config.display()))
        );
        let made_up = Problem {
            what: "x".into(),
            fix: "y".into(),
            at: Key::item(&["services"], "NetworkManager"),
        };
        assert_eq!(c.place(&made_up), None);
    }

    #[test]
    fn a_copy_elsewhere_borrows_this_computers_host_file() {
        // /etc/bunny with this computer's host file, and a copy of
        // bunny.toml in a home folder with no hosts/ next to it.
        let sys = tempfile::tempdir().unwrap();
        let hosts = sys.path().join("etc/bunny/hosts");
        std::fs::create_dir_all(&hosts).unwrap();
        std::fs::write(
            hosts.join("desktop.toml"),
            "packages = [\"sys-boot/grub\", \"sys-kernel/gentoo-kernel-bin\"]\n",
        )
        .unwrap();
        let home = tempfile::tempdir().unwrap();
        let copy = home.path().join("bunny.toml");
        std::fs::write(&copy, "packages = [\"app-misc/tmux\"]\n").unwrap();

        let c = Config::load_with(&copy, Some("desktop"), Some(&hosts)).unwrap();
        // Without the host file, GRUB and the kernel would be "removed".
        assert!(
            c.packages.contains(&"sys-boot/grub".to_string()),
            "{:?}",
            c.packages
        );
        let host = c.host.as_ref().unwrap();
        assert!(host.borrowed);
        assert_eq!(host.path, hosts.join("desktop.toml"));

        // A copy with its own hosts/ folder, but no file for this computer:
        // left out on purpose, and remembered so bunny can say so.
        std::fs::create_dir_all(home.path().join("hosts")).unwrap();
        let c = Config::load_with(&copy, Some("desktop"), Some(&hosts)).unwrap();
        assert!(c.host.is_none());
        assert_eq!(c.host_left_out, Some(hosts.join("desktop.toml")));

        // Its own file wins, and isn't borrowed.
        std::fs::write(home.path().join("hosts/desktop.toml"), "packages = []\n").unwrap();
        let c = Config::load_with(&copy, Some("desktop"), Some(&hosts)).unwrap();
        let host = c.host.as_ref().unwrap();
        assert!(!host.borrowed);
        assert_eq!(c.host_left_out, None);

        // The real config's own folder is never "borrowed" from itself.
        let real = sys.path().join("etc/bunny/bunny.toml");
        std::fs::write(&real, "").unwrap();
        let c = Config::load_with(&real, Some("desktop"), Some(&hosts)).unwrap();
        assert!(!c.host.as_ref().unwrap().borrowed);
        // Nothing for this computer anywhere: nothing to say.
        let c = Config::load_with(&copy, Some("laptop"), Some(&hosts)).unwrap();
        assert!(c.host.is_none() && c.host_left_out.is_none());
    }

    #[test]
    fn explains_a_mistake_in_the_host_file() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("bunny.toml");
        std::fs::write(&config, "").unwrap();
        std::fs::create_dir_all(dir.path().join("hosts")).unwrap();
        std::fs::write(dir.path().join("hosts/laptop.toml"), "pakages = []\n").unwrap();
        let err = format!(
            "{:#}",
            Config::load_for_host(&config, Some("laptop")).unwrap_err()
        );
        assert!(
            err.contains("hosts/laptop.toml (the settings for this computer)"),
            "{err}"
        );
    }

    #[test]
    fn finds_the_host_name() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("etc/conf.d")).unwrap();
        std::fs::write(root.path().join("etc/hostname"), "other\n").unwrap();
        std::fs::write(
            root.path().join("etc/conf.d/hostname"),
            "# Set to the hostname of this machine\nhostname=\"laptop\"\n",
        )
        .unwrap();
        assert_eq!(this_host(root.path()).as_deref(), Some("laptop"));
        std::fs::remove_file(root.path().join("etc/conf.d/hostname")).unwrap();
        assert_eq!(this_host(root.path()).as_deref(), Some("other"));
    }

    #[test]
    fn empty_config_uses_defaults() {
        let config = Config::parse("").unwrap();
        assert_eq!(config.system.init, Init::Openrc);
        assert!(config.system.multilib);
        assert!(config.problems().is_empty());
    }

    #[test]
    fn parses_a_full_config() {
        let config = Config::parse(
            r#"
            packages = ["www-client/firefox", "app-editors/neovim"]
            services = ["sshd"]

            [system]
            init = "openrc"
            multilib = false

            [pkg."www-client/firefox"]
            use = ["pgo", "-telemetry"]
            "#,
        )
        .unwrap();
        assert_eq!(config.packages.len(), 2);
        assert!(!config.system.multilib);
        assert_eq!(
            config.pkg["www-client/firefox"].use_flags,
            vec!["pgo", "-telemetry"]
        );
        assert!(config.problems().is_empty());
    }

    #[test]
    fn rejects_unknown_fields() {
        let err = Config::parse("pakages = []").unwrap_err().to_string();
        assert!(err.contains("pakages"), "{err}");
    }

    #[test]
    fn explains_keys_placed_after_a_section() {
        let err = Config::parse("[system]\nmultilib = true\npackages = []")
            .unwrap_err()
            .to_string();
        assert!(err.contains("move `packages` above"), "{err}");
    }

    #[test]
    fn plain_typos_get_no_section_hint() {
        let err = Config::parse("pakages = []").unwrap_err().to_string();
        assert!(!err.contains("above the first"), "{err}");
    }

    #[test]
    fn rejects_systemd_for_now() {
        assert!(Config::parse("[system]\ninit = \"systemd\"").is_err());
    }

    #[test]
    fn finds_problems() {
        let config = Config::parse(
            r#"
            packages = ["firefox", "app-editors/neovim", "app-editors/neovim"]
            services = ["bad name"]
            [pkg."www-client/firefox"]
            use = ["pgo", "-pgo", "bad!flag"]
            "#,
        )
        .unwrap();
        let problems = config.problems();
        let text: Vec<_> = problems.iter().map(|p| p.what.as_str()).collect();
        assert_eq!(problems.len(), 5, "{text:#?}");
    }

    #[test]
    fn package_names() {
        assert!(is_package_name("www-client/firefox"));
        assert!(is_package_name("dev-libs/libsigc++"));
        assert!(is_package_name("net-misc/freerdp:3"));
        assert!(is_package_name("sys-fs/fuse:0"));
        assert!(!is_package_name("sys-fs/fuse:"));
        assert!(!is_package_name("sys-fs/fuse::gentoo"));
        assert!(!is_package_name("firefox"));
        assert!(!is_package_name("a/b/c"));
        assert!(!is_package_name("/firefox"));
    }

    #[test]
    fn nvidia_rebuilds_with_each_distribution_kernel() {
        let c = Config::parse(
            "packages = [\"sys-kernel/gentoo-kernel-bin\", \"x11-drivers/nvidia-drivers\"]\n\
             [pkg.\"x11-drivers/nvidia-drivers\"]\nuse = [\"kernel-open\"]\n",
        )
        .unwrap();
        // Added next to the package's own flags.
        assert_eq!(
            c.use_flags()["x11-drivers/nvidia-drivers"],
            ["kernel-open", "dist-kernel"]
        );
        let c = Config::parse(
            "packages = [\"sys-kernel/gentoo-kernel-bin\", \"x11-drivers/nvidia-drivers\"]\n\
             [pkg.\"x11-drivers/nvidia-drivers\"]\nuse = [\"-dist-kernel\"]\n",
        )
        .unwrap();
        assert_eq!(
            c.use_flags()["x11-drivers/nvidia-drivers"],
            ["-dist-kernel"]
        );
        let c = Config::parse(
            "packages = [\"sys-kernel/gentoo-kernel-bin\", \"x11-drivers/nvidia-drivers\"]\n",
        )
        .unwrap();
        assert_eq!(c.use_flags()["x11-drivers/nvidia-drivers"], ["dist-kernel"]);
        // A kernel compiled by hand: nothing added.
        let c = Config::parse("packages = [\"x11-drivers/nvidia-drivers\"]\n").unwrap();
        assert!(!c.use_flags().contains_key("x11-drivers/nvidia-drivers"));
    }

    #[test]
    fn use_flags() {
        assert!(is_use_flag("pgo"));
        assert!(is_use_flag("-telemetry"));
        assert!(is_use_flag("python_targets_python3_12"));
        assert!(!is_use_flag("-"));
        assert!(!is_use_flag("bad flag"));
    }

    #[test]
    fn desktop_adds_flags_services_and_packages_unless_set() {
        let c = Config::parse(
            "services = [\"sshd\", \"dbus\"]\n[desktop]\nwayland = true\n\
             [pkg.\"sys-auth/seatd\"]\nuse = [\"-elogind\", \"server\"]\n",
        )
        .unwrap();
        assert!(c.problems().is_empty(), "{:?}", c.problems());
        let flags = c.use_flags();
        assert_eq!(flags["sys-auth/pambase"], ["elogind"]);
        // Your own [pkg] entry wins.
        assert_eq!(flags["sys-auth/seatd"], ["-elogind", "server"]);
        assert_eq!(c.wanted_services(), ["sshd", "dbus", "elogind"]);
        assert!(c.added_by_desktop("sys-auth/pambase"));
        assert!(!c.added_by_desktop("sys-auth/seatd"));
        assert!(c.added_by_desktop("elogind"));
        assert!(!c.added_by_desktop("dbus"), "also in `services`");
        assert!(c.added_by_desktop("sys-auth/elogind"));
        assert!(!c.added_by_desktop("sshd"));

        // Without the section (or with it off): nothing extra.
        for text in ["", "[desktop]\nwayland = false\n"] {
            let c = Config::parse(text).unwrap();
            assert!(c.use_flags().is_empty());
            assert!(c.wanted_services().is_empty());
            assert!(!c.added_by_desktop("elogind"));
        }
        assert!(Config::parse("[desktop]\nwm = \"mango\"\n").is_err());
        // The section trap still explains a top-level key below [desktop].
        let err = Config::parse("[desktop]\nwayland = true\nservices = []")
            .unwrap_err()
            .to_string();
        assert!(err.contains("move `services` above"), "{err}");
    }

    #[test]
    fn desktop_wayland_turns_on_the_global_wayland_flag() {
        let c = Config::parse("[desktop]\nwayland = true\n").unwrap();
        assert_eq!(c.wanted_build().added_use, ["wayland"]);
        assert_eq!(c.wanted_build().added(), ["wayland"]);
        // Never written into the config's own [build].
        assert!(c.build.added_use.is_empty());

        // Your own "-wayland" wins.
        let c =
            Config::parse("[desktop]\nwayland = true\n[build]\nuse = [\"-wayland\"]\n").unwrap();
        assert!(c.wanted_build().added().is_empty());

        // Gentoo's desktop profile has it on already.
        let c =
            Config::parse("[system]\nprofile = \"desktop\"\n[desktop]\nwayland = true\n").unwrap();
        assert!(c.wanted_build().added_use.is_empty());

        for text in ["", "[desktop]\nwayland = false\ndark = true\n"] {
            assert!(Config::parse(text)
                .unwrap()
                .wanted_build()
                .added_use
                .is_empty());
        }
    }

    #[test]
    fn sudo_gets_bunny_default_flags_unless_set() {
        let c = Config::parse("[security]\nprivilege = \"sudo\"\nadmins = [\"you\"]\n").unwrap();
        assert_eq!(c.use_flags()["app-admin/sudo"], ["-sendmail"]);
        let c = Config::parse(
            "[security]\nprivilege = \"sudo\"\n[pkg.\"app-admin/sudo\"]\nuse = [\"sendmail\"]\n",
        )
        .unwrap();
        assert_eq!(c.use_flags()["app-admin/sudo"], ["sendmail"]);
        let c = Config::parse("[security]\nprivilege = \"doas\"\npersist = false\n").unwrap();
        assert!(c.use_flags().is_empty());
    }

    #[test]
    fn doas_that_remembers_the_password_is_built_to() {
        // The G16: `permit persist` with Gentoo's prebuilt doas (-persist)
        // asked for the password every time.
        let c = Config::parse("[security]\nprivilege = \"doas\"\n").unwrap();
        assert_eq!(c.use_flags()["app-admin/doas"], ["persist"]);
        assert!(!c.use_flags().contains_key("app-admin/sudo"));
        // sudo kept in `packages` next to doas keeps its default.
        let c =
            Config::parse("packages = [\"app-admin/sudo\"]\n[security]\nprivilege = \"doas\"\n")
                .unwrap();
        assert_eq!(c.use_flags()["app-admin/sudo"], ["-sendmail"]);
        // Your own [pkg] entry wins.
        let c = Config::parse(
            "[security]\nprivilege = \"doas\"\n[pkg.\"app-admin/doas\"]\nuse = [\"-pam\"]\n",
        )
        .unwrap();
        assert_eq!(c.use_flags()["app-admin/doas"], ["-pam"]);
    }

    #[test]
    fn secure_boot_adds_sbctl_and_the_secureboot_flag() {
        let c = Config::parse("packages = []\n[boot]\nsecure_boot = true\n").unwrap();
        assert!(c.boot.secure_boot);
        assert!(c.wanted_build().added_use.iter().any(|f| f == "secureboot"));
        let world = crate::portage::wanted_world(&c, std::path::Path::new("/nonexistent"));
        assert!(world.contains("app-crypt/sbctl"), "{world:?}");
        let off = Config::parse("packages = []\n").unwrap();
        assert!(!off
            .wanted_build()
            .added_use
            .iter()
            .any(|f| f == "secureboot"));
    }

    /// What `bunny check` says about a config that can't be used: the
    /// error with its causes, or every problem as it's shown.
    fn said_about(config: &Path) -> String {
        match Config::load_for_host(config, Some("laptop")) {
            Err(err) => err
                .chain()
                .map(|cause| cause.to_string())
                .collect::<Vec<_>>()
                .join("\n"),
            Ok(cfg) => cfg
                .problems()
                .iter()
                .map(|problem| cfg.show(problem))
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    /// Whether `text` names line `n`: "line 5", "lines 2 and 4", "lines 2,
    /// 4 and 7". Only the numbers right after the word count ("line 10,
    /// column 5" names line 10, not 5).
    fn names_line(text: &str, n: usize) -> bool {
        text.match_indices("line").any(|(start, _)| {
            let rest = &text[start + "line".len()..];
            let rest = rest.strip_prefix('s').unwrap_or(rest);
            let Some(mut rest) = rest.strip_prefix(' ') else {
                return false;
            };
            loop {
                let digits = rest.chars().take_while(char::is_ascii_digit).count();
                if digits == 0 {
                    return false;
                }
                if rest[..digits].parse() == Ok(n) {
                    return true;
                }
                rest = &rest[digits..];
                rest = match rest
                    .strip_prefix(", ")
                    .or_else(|| rest.strip_prefix(" and "))
                {
                    Some(more) => more,
                    None => return false,
                };
            }
        })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Expect {
        file: String,
        line: usize,
        says: Vec<String>,
    }

    /// Roadmap 19d. Every broken config in `tests/fixtures/broken-configs`
    /// gets a message that names the file and the line, says what to change
    /// (`Fix:`), and contains the case's own phrases. See that folder's
    /// README.md.
    #[test]
    fn every_broken_config_says_where_and_what_to_do() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/broken-configs");
        let mut cases: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        cases.sort();
        assert!(
            cases.len() >= 20,
            "only {} cases in {}",
            cases.len(),
            folder.display()
        );
        let mut wrong = Vec::new();
        for case in &cases {
            let name = case.file_name().unwrap().to_string_lossy().into_owned();
            let expect: Expect = toml::from_str(
                &std::fs::read_to_string(case.join("expect.toml"))
                    .unwrap_or_else(|_| panic!("{name} has no expect.toml")),
            )
            .unwrap_or_else(|err| panic!("{name}/expect.toml: {err}"));
            assert!(
                case.join(&expect.file).is_file(),
                "{name}/expect.toml names {}, which isn't in the case",
                expect.file
            );
            let said = said_about(&case.join("bunny.toml"));
            let mut missing = Vec::new();
            if said.is_empty() {
                missing.push("anything at all (bunny thinks this config is fine)".to_string());
            }
            if !said.contains(&expect.file) {
                missing.push(format!("the file ({})", expect.file));
            }
            if !names_line(&said, expect.line) {
                missing.push(format!("the line ({})", expect.line));
            }
            if !said.contains("Fix: ") {
                missing.push("a Fix: line".to_string());
            }
            for phrase in &expect.says {
                if !said.contains(phrase.as_str()) {
                    missing.push(format!("\"{phrase}\""));
                }
            }
            if !missing.is_empty() {
                wrong.push(format!(
                    "{name}: the message doesn't have {}\n--- bunny said ---\n{said}\n",
                    missing.join(", ")
                ));
            }
        }
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }

    /// Fixes list, item 13. The configs the nightly VM test installs, one a
    /// night (`tests/vm/configs/`), must keep loading with no problems as
    /// bunny changes, or a night's install would fail for the config's sake.
    /// And each must be on a `# needs: file` line of the test, or the runner
    /// never puts it in the VM and it's never installed.
    #[test]
    fn every_nightly_vm_config_loads_and_is_installed_by_the_test() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let test = std::fs::read_to_string(repo.join("tests/vm/configs-each-night.sh")).unwrap();
        let mut configs: Vec<_> = std::fs::read_dir(repo.join("tests/vm/configs"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        configs.sort();
        assert!(configs.len() >= 5, "only {} configs", configs.len());
        let mut wrong = Vec::new();
        for config in &configs {
            let name = config.file_name().unwrap().to_string_lossy().into_owned();
            let said = said_about(config);
            if !said.is_empty() {
                wrong.push(format!("{name}:\n{said}"));
            }
            let needs = format!("# needs: file tests/vm/configs/{name}\n");
            if !test.contains(&needs) {
                wrong.push(format!("{name}: no `{}` line in the test", needs.trim()));
            }
        }
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }

    #[test]
    fn names_line_wants_the_whole_number() {
        assert!(names_line("Where: bunny.toml, line 5", 5));
        assert!(names_line("Where: bunny.toml, lines 2 and 4", 4));
        assert!(names_line("Where: bunny.toml, lines 2, 4 and 7", 7));
        assert!(names_line("usually at the end of line 3.", 3));
        assert!(names_line("TOML parse error at line 10, column 5", 10));
        assert!(
            !names_line("TOML parse error at line 10, column 5", 5),
            "a column isn't a line"
        );
        assert!(!names_line("Where: bunny.toml, line 50", 5));
        assert!(!names_line("5 packages", 5));
    }
}
