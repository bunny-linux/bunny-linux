//! `bunny plan`: compare the config to a system and describe the difference.
//! Read-only: nothing here changes the system.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};

use crate::config::Config;
use crate::import;
use crate::init;
use crate::portage;

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub init_name: &'static str,
    /// Where the config's lists are, to show the lines that go in them.
    pub lists: crate::lines_to_write::Lists,
    /// Packages in the config but not in the world set.
    pub add_packages: Vec<String>,
    /// Packages in the world set but not in the config, and
    /// `removals_left`.
    pub remove_packages: Vec<String>,
    /// Packages a switch that stopped part-way was taking out and hadn't
    /// removed yet ([`crate::unfinished::removals_left`]). Also in
    /// `remove_packages`.
    pub removals_left: Vec<String>,
    /// A switch that stopped part-way ([`crate::unfinished`]). Running a
    /// switch finishes it, even when nothing else differs, and its note goes
    /// at the end. (An update's note is `bunny update`'s to finish.)
    pub unfinished: Option<crate::unfinished::Unfinished>,
    /// Packages whose USE flags would change.
    pub use_changes: Vec<UseChange>,
    /// Packages in `use_changes` that aren't installed and aren't being
    /// added: their flags are written now and apply when they're installed.
    pub use_not_installed: BTreeSet<String>,
    /// Packages whose accepted keywords (testing versions) would change.
    pub keyword_changes: Vec<UseChange>,
    /// Packages whose accepted licences would change (`[pkg] license`), and
    /// `*/*` for `[system] licenses`.
    pub license_changes: Vec<UseChange>,
    /// Graphics cards and CPU features (`[hardware]`) that would change.
    pub hardware_changes: Vec<crate::hardware::Change>,
    /// How packages are compiled (`[build]`, in make.conf) that would change.
    pub build_changes: Vec<crate::make_conf::Change>,
    /// Installed packages a change of global USE flags rebuilds
    /// (`category/name`), an estimate from their recorded flags.
    pub build_rebuilds: Vec<String>,
    /// Repositories to add (in the config, not set up yet).
    pub add_repositories: Vec<String>,
    /// repos.conf files that still get Bunny Linux's own repository from its
    /// old GitHub address (before the project moved); a switch updates them.
    pub move_own_repository: Vec<std::path::PathBuf>,
    /// Repositories bunny set up that the config no longer lists.
    pub remove_repositories: Vec<String>,
    /// Repositories set up outside bunny that the config doesn't list.
    pub extra_repositories: Vec<String>,
    /// Some repositories in the config haven't been downloaded yet, so
    /// packages can only be checked after the switch gets them.
    pub check_after_sync: bool,
    /// Services to enable at boot.
    pub enable_services: Vec<String>,
    /// NetworkManager takes over from these network services (iwd,
    /// dhcpcd, …). It's then only enabled at boot, not started during the
    /// switch: starting it would cut the connection in use (SSH, Wi-Fi).
    pub network_takes_over_from: Vec<String>,
    /// Services in the config that aren't installed (yet).
    pub missing_services: Vec<String>,
    /// Packages to install that don't exist in any package repository
    /// (usually a typo). switch refuses to start while there are any.
    pub unknown_packages: Vec<String>,
    /// `[pkg] use` flags the package doesn't have (emerge ignores them).
    pub unknown_flags: Vec<crate::use_check::UnknownFlag>,
    /// `[pkg] use` flags the profile keeps the other way. [`make`] leaves
    /// this empty, because only Portage knows and asking takes a second: the
    /// commands that show the plan fill it in.
    pub decided_flags: Vec<crate::use_check::DecidedFlag>,
    /// Services enabled at boot that the config doesn't mention.
    pub extra_services: Vec<String>,
    /// Services that stop starting at boot because the package they come
    /// from is removed: (service, package).
    pub stop_services: Vec<(String, String)>,
    /// Network services (dhcpcd, iwd, …) that are set to start at boot but
    /// not in the config, while the config has NetworkManager: they'd fight
    /// it for the network, so they stop starting at boot (not stopped now:
    /// the connection in use keeps working until the next restart). Wins
    /// over `stop_services` and `extra_services` for the same name.
    pub network_stops: Vec<String>,
    /// Services set to start at boot whose start script no longer exists,
    /// usually left behind when a package was removed.
    pub leftover_services: Vec<String>,
    /// The removals were asked for (`bunny remove`), so don't suggest keeping them.
    pub removal_requested: bool,
    /// Admin rights (`[security]`).
    pub security: crate::security::Changes,
    /// The boot menu's undo entry (`[boot]`).
    pub boot: crate::boot::Changes,
    /// What's left to set up for the console font that draws ✓ ✗ ⚠.
    pub console_font: Vec<crate::console_font::Step>,
    /// Whether each start still has to learn to wait for udev.
    pub udev_ready: bool,
    /// `[boot] check`: the service that checks each start, to add or remove.
    pub boot_check: Option<crate::boot_check::Change>,
    /// `[backup] earlier_versions`: the service that keeps earlier versions
    /// of your files, to add or remove (or why it can't be here).
    pub earlier_versions: Option<crate::earlier::Change>,
    /// `[backup] every`: the service that backs up by itself.
    pub backup_service: Option<crate::backup::by_itself::Change>,
    /// `[files]` that are new or different on the system.
    pub files: Vec<crate::files::Change>,
    /// `[files]` targets only root can read (a plan run as yourself).
    pub files_unreadable: Vec<String>,
    /// What answers name lookups instead of the DNS cache, if something does.
    pub dns_cache_bypassed: Option<&'static str>,
    /// Where `[files]` sources are (the config's folder), to show them short.
    pub files_dir: std::path::PathBuf,
    /// `[desktop] dark`: bunny's files to write or remove.
    pub dark: crate::dark::Changes,
    /// Packages, services and packages' USE flags that are only in effect
    /// because of `[desktop]`, so they can be marked "from [desktop]".
    pub from_desktop: BTreeSet<String>,
    /// The same for `[hardware]`'s video decoding.
    pub from_hardware: BTreeSet<String>,
    /// Packages only there because of `[network]`.
    pub from_network: BTreeSet<String>,
    /// Packages only there because of `[flatpak]` (Flatpak itself).
    pub from_flatpak: BTreeSet<String>,
    /// `[flatpak]`: remotes to add, apps to install and remove.
    pub flatpak: crate::flatpak::Changes,
    /// `[network] dns_cache`: write NetworkManager's setting (true) or
    /// remove it (false).
    pub dns_cache: Option<bool>,
    /// The installer's copy of bunny in /usr/local/bin goes, now that bunny
    /// is (or is about to be) a package ([`crate::bunny_copy`]).
    pub bunny_copy: bool,
    /// `[boot] secure_boot` is on and sbctl hasn't made keys yet: they're
    /// made before anything is installed, so the kernel is signed with them.
    pub secure_boot_keys: bool,
    /// Packages to compile instead of downloading (`prebuilt = false`),
    /// passed to emerge as `--usepkg-exclude`.
    pub compile_from_source: Vec<String>,
    /// A change of Gentoo profile (`[system] profile`), or why not.
    pub profile: crate::profile::Wanted,
    /// ufw rules to add before turning ufw on (SSH, KDE Connect).
    pub firewall_rules: Vec<crate::firewall::Rule>,
    /// The processor's microcode package, when bunny adds it (an Intel
    /// computer) rather than the config.
    pub from_microcode: Option<&'static str>,
    /// Kernels whose startup image is rebuilt so the newest microcode is in
    /// it (older than the microcode, or the microcode is being installed).
    pub microcode_images: Vec<String>,
}

/// What `bunny plan` (and the switch's preview) says first when a switch
/// stopped part-way: that this one finishes it. `nothing_else`: everything
/// else already matches the config.
fn finish_words(note: &crate::unfinished::Unfinished, nothing_else: bool) -> String {
    let doing = if note.summary.is_empty() {
        String::new()
    } else {
        format!(" (it was doing: {})", note.summary)
    };
    let rest = if nothing_else {
        "Everything else already matches your config. A switch installs what was\n  \
         still waiting (if anything was), runs its last steps again (services,\n  \
         the boot menu) and clears the note."
    } else {
        "A switch finishes it: what's listed below, and packages that were still\n  \
         waiting to be installed."
    };
    format!("A switch didn't finish{doing}.\n  {rest}\n\n")
}

/// The note shown after something `[desktop]` adds.
pub const FROM_DESKTOP: &str = "(from [desktop])";
pub const FROM_HARDWARE: &str = "(from [hardware]: video decoding)";
pub const FROM_NETWORK: &str = "(from [network]: DNS cache)";
pub const FROM_FLATPAK: &str = "(from [flatpak]: installs the apps)";
pub const FROM_MICROCODE: &str = "(from [hardware]: the processor's own updates)";

#[derive(Debug, PartialEq)]
pub struct UseChange {
    pub atom: String,
    /// Flags set on the system now (empty if none).
    pub from: Vec<String>,
    /// Flags the config asks for (empty if none).
    pub to: Vec<String>,
}

/// How many installed packages a change of global USE flags rebuilds, and
/// what that costs: they're compiled here, since Gentoo's prebuilt packages
/// are built with the profile's flags.
fn rebuild_note(rebuilds: &[String]) -> String {
    const SHOWN: usize = 6;
    if rebuilds.is_empty() {
        return "    No installed package has the global USE flags that change, so they don't\n    \
                rebuild anything; packages installed later get them. emerge may still\n    \
                offer to rebuild packages whose own defaults changed since they were\n    \
                built (it asks first).\n"
            .into();
    }
    let short = |atom: &String| atom.rsplit('/').next().unwrap_or(atom).to_string();
    let mut names: Vec<String> = rebuilds.iter().take(SHOWN).map(short).collect();
    if rebuilds.len() > SHOWN {
        names.push(format!("and {} more", rebuilds.len() - SHOWN));
    }
    let count = match rebuilds.len() {
        1 => "1 installed package".to_string(),
        n => format!("About {n} installed packages"),
    };
    let mut out = String::new();
    let _ = write!(
        out,
        "    {count} will be rebuilt to match: {}.\n    \
         Gentoo's prebuilt packages are built with its default flags, so any of\n    \
         these built with other flags compile on this computer instead of\n    \
         downloading, now and at every update.\n",
        names.join(", ")
    );
    out
}

impl Plan {
    /// `name`, marked "(from [desktop])" when that's where it comes from.
    pub fn label(&self, name: &str) -> String {
        if self.from_desktop.contains(name) {
            format!("{name}   {FROM_DESKTOP}")
        } else if self.from_hardware.contains(name) {
            format!("{name}   {FROM_HARDWARE}")
        } else if self.from_network.contains(name) {
            format!("{name}   {FROM_NETWORK}")
        } else if self.from_flatpak.contains(name) {
            format!("{name}   {FROM_FLATPAK}")
        } else if self.from_microcode == Some(name) {
            format!("{name}   {FROM_MICROCODE}")
        } else {
            name.to_string()
        }
    }

    fn labels(&self, names: &[String]) -> Vec<String> {
        names.iter().map(|n| self.label(n)).collect()
    }

    /// Whether this plan downloads or builds anything, so it needs free room
    /// on the disk. A plan that only takes things away doesn't: that's how
    /// you free a full disk.
    pub fn needs_room(&self) -> bool {
        !self.add_packages.is_empty()
            || !self.use_changes.is_empty()
            || !self.keyword_changes.is_empty()
            || !self.license_changes.is_empty()
            || !self.hardware_changes.is_empty()
            || !self.build_changes.is_empty()
            || !self.add_repositories.is_empty()
            || self.check_after_sync
    }

    /// Nothing for a switch to do. Each change counted here also needs a
    /// line in `bunny diff` (`diff.rs`; its test `one_change_each` lists
    /// them all), or diff says "they differ" without saying where.
    pub fn is_empty(&self) -> bool {
        self.unfinished.is_none() && self.nothing_else()
    }

    /// Whether nothing differs from the config, a stopped switch aside
    /// (`bunny status` says that one on its own line).
    pub fn nothing_else(&self) -> bool {
        self.add_packages.is_empty()
            && self.remove_packages.is_empty()
            && self.use_changes.is_empty()
            && self.keyword_changes.is_empty()
            && self.license_changes.is_empty()
            && self.hardware_changes.is_empty()
            && self.build_changes.is_empty()
            && self.add_repositories.is_empty()
            && self.remove_repositories.is_empty()
            && self.move_own_repository.is_empty()
            && !self.check_after_sync
            && self.enable_services.is_empty()
            && self.network_stops.is_empty()
            && self.firewall_rules.is_empty()
            && self.security.is_empty()
            && self.boot.is_empty()
            && self.console_font.is_empty()
            && !self.udev_ready
            && self.boot_check.is_none()
            && self.earlier_versions.is_none()
            && self.backup_service.is_none()
            && self.microcode_images.is_empty()
            && self.files.is_empty()
            && self.dark.is_empty()
            && self.dns_cache.is_none()
            && self.flatpak.is_empty()
            && !self.bunny_copy
            && !self.secure_boot_keys
            && !matches!(self.profile, crate::profile::Wanted::Change(_))
    }

    /// The changes, each as a short phrase: "+ tmux", "start cronie",
    /// "USE flags for firefox, mpv" (one phrase for all USE changes).
    pub fn summary_parts(&self) -> Vec<String> {
        let short = |atom: &String| {
            let name = atom.split(':').next().unwrap_or(atom);
            name.rsplit('/').next().unwrap_or(name).to_string()
        };
        let mut parts: Vec<String> = Vec::new();
        if let crate::profile::Wanted::Change(c) = &self.profile {
            parts.push(format!("{} profile", c.to.name()));
        }
        parts.extend(
            self.add_repositories
                .iter()
                .map(|r| format!("+ repository {r}")),
        );
        if !self.move_own_repository.is_empty() {
            parts.push("bunny repository's new address".into());
        }
        parts.extend(self.add_packages.iter().map(|a| format!("+ {}", short(a))));
        parts.extend(
            self.remove_packages
                .iter()
                .map(|a| format!("- {}", short(a))),
        );
        let shown_use = self.shown_use_changes();
        if !shown_use.is_empty() {
            let names: Vec<_> = shown_use.iter().map(|c| short(&c.atom)).collect();
            parts.push(format!("USE flags for {}", names.join(", ")));
        }
        parts.extend(
            self.hardware_changes
                .iter()
                .map(|c| c.group.plain().to_string()),
        );
        parts.extend(
            self.build_changes
                .iter()
                .map(|c| c.setting.plain().to_string()),
        );
        if !self.keyword_changes.is_empty() {
            let names: Vec<_> = self
                .keyword_changes
                .iter()
                .map(|c| short(&c.atom))
                .collect();
            parts.push(format!("testing versions for {}", names.join(", ")));
        }
        if !self.license_changes.is_empty() {
            let names: Vec<_> = self
                .license_changes
                .iter()
                .map(|c| {
                    if c.atom == crate::config::ALL_PACKAGES {
                        "every package".to_string()
                    } else {
                        short(&c.atom)
                    }
                })
                .collect();
            parts.push(format!("licences for {}", names.join(", ")));
        }
        parts.extend(
            self.remove_repositories
                .iter()
                .map(|r| format!("- repository {r}")),
        );
        parts.extend(self.enable_services.iter().map(|s| format!("start {s}")));
        parts.extend(
            self.network_stops
                .iter()
                .map(|s| format!("{s} off at boot")),
        );
        if !self.security.is_empty() {
            if let Some(p) = self.security.privilege {
                parts.push(format!("admin rights: {}", p.command()));
            }
        }
        if !self.boot.kernel_options.is_empty() {
            parts.push("kernel options".into());
        }
        if !self.boot.other_starts.is_empty() {
            parts.push("other starts in the boot menu".into());
        }
        if self.boot.install_module.is_some() {
            parts.push("boot menu undo".into());
        }
        if !self.boot.tidy.is_empty() {
            parts.push("tidier boot menu".into());
        }
        if !self.console_font.is_empty() {
            parts.push("console font".into());
        }
        if self.udev_ready {
            parts.push("wait for drivers at start".into());
        }
        match self.boot_check {
            Some(crate::boot_check::Change::Add) => parts.push("check each start".into()),
            Some(crate::boot_check::Change::Remove) => parts.push("no start check".into()),
            None => {}
        }
        match self.earlier_versions {
            Some(crate::earlier::Change::Add) => parts.push("earlier versions of files".into()),
            Some(crate::earlier::Change::Remove) => {
                parts.push("no earlier versions of files".into())
            }
            Some(crate::earlier::Change::CantHere(_)) | None => {}
        }
        match self.backup_service {
            Some(crate::backup::by_itself::Change::Add(_)) => {
                parts.push("backups by themselves".into())
            }
            Some(crate::backup::by_itself::Change::Remove) => {
                parts.push("no backups by themselves".into())
            }
            None => {}
        }
        if !self.microcode_images.is_empty() {
            parts.push("microcode in the startup image".into());
        }
        if !self.files.is_empty() {
            parts.push(crate::words::count(self.files.len(), "file", "files"));
        }
        if !self.dark.is_empty() {
            parts.push("dark by default".into());
        }
        if self.dns_cache.is_some() {
            parts.push("DNS cache".into());
        }
        parts.extend(
            self.flatpak
                .install
                .iter()
                .map(|a| format!("+ flatpak {}", short_app(a))),
        );
        parts.extend(
            self.flatpak
                .remove
                .iter()
                .map(|a| format!("- flatpak {}", short_app(a))),
        );
        if self.flatpak.install.is_empty() && !self.flatpak.add_remotes.is_empty() {
            parts.push("flatpak remotes".into());
        }
        if self.bunny_copy {
            parts.push("bunny from its package".into());
        }
        if self.secure_boot_keys {
            parts.push("Secure Boot keys".into());
        }
        if !self.firewall_rules.is_empty() {
            parts.push("firewall rules".into());
        }
        if self.boot.remove_entry {
            parts.push("- boot menu undo".into());
        }
        parts
    }

    /// How many changes [`Plan::summary`] lists (before it shortens the
    /// list), so a count next to it always matches.
    pub fn change_count(&self) -> usize {
        self.summary_parts().len()
    }

    /// A one-line summary, e.g. "+ tmux, + cronie, start cronie".
    pub fn summary(&self) -> String {
        let mut parts = self.summary_parts();
        if parts.is_empty() && self.unfinished.is_some() {
            // Only a stopped switch's last steps are left (its note says what
            // it was doing).
            return "finishing the switch that stopped".into();
        }
        const MAX: usize = 6;
        let extra = parts.len().saturating_sub(MAX);
        parts.truncate(MAX);
        let mut text = parts.join(", ");
        if extra > 0 {
            text.push_str(&format!(" and {extra} more"));
        }
        text
    }

    /// The USE changes worth showing. A package being removed loses its
    /// flags too (moving from sudo to doas showed "~ app-admin/sudo:
    /// -sendmail → (none)" next to "- app-admin/sudo"), which says nothing
    /// new, so that line is left out. bunny still tidies the flags away.
    pub fn shown_use_changes(&self) -> Vec<&UseChange> {
        self.use_changes
            .iter()
            .filter(|c| {
                !(c.to.is_empty()
                    && self
                        .remove_packages
                        .iter()
                        .any(|r| plain_name(r) == plain_name(&c.atom)))
            })
            .collect()
    }

    /// The package this plan installs that brings service `name`, for a
    /// service that isn't installed yet. Known pairs first, then a package
    /// with the service's name (NetworkManager ↔ net-misc/networkmanager).
    fn provider_in_plan(&self, name: &str) -> Option<&str> {
        if !self.missing_services.iter().any(|m| m == name) {
            return None;
        }
        let known = KNOWN_SERVICE_PACKAGES
            .iter()
            .find(|(service, _)| *service == name)
            .map(|(_, package)| *package);
        self.add_packages.iter().map(|p| plain_name(p)).find(|p| {
            Some(*p) == known
                || p.rsplit('/')
                    .next()
                    .is_some_and(|short| short.eq_ignore_ascii_case(name))
        })
    }

    /// The lines that add `names` to the config's list `key`, and where they
    /// go. `why` is how the sentence starts, with `{}` for "it" or "them".
    fn lines_to_add(&self, why: &str, key: &str, names: &[String]) -> String {
        let why = why.replace("{}", if names.len() == 1 { "it" } else { "them" });
        let left_out = crate::lines_to_write::left_out(names.len());
        let mut out = crate::lines_to_write::shown(&why, &self.lists.add_to(key, names));
        out.push('\n');
        if !left_out.is_empty() {
            let _ = writeln!(out, "  {left_out}\n");
        }
        out
    }

    /// The plan, explained for humans.
    pub fn render(&self) -> String {
        let mut out = String::new();
        if self.is_empty() {
            out.push_str("✓ This system already matches your config. Nothing to do.\n");
        }
        if let Some(note) = &self.unfinished {
            out.push_str(&finish_words(note, self.nothing_else()));
        }

        match &self.profile {
            crate::profile::Wanted::Change(c) => {
                let _ = writeln!(out, "Profile: {} → {}", c.from.name(), c.to.name());
                out.push_str(match c.to {
                    crate::profile::Profile::Desktop => {
                        "  Gentoo's desktop profile: the features most desktops need (Wayland, X,\n  \
                         sound, D-Bus, …) are on by default. Packages whose features change are\n  \
                         downloaded again (Gentoo prebuilds for this profile) or rebuilt.\n\n"
                    }
                    crate::profile::Profile::Minimal => {
                        "  Gentoo's plain profile: only what a system needs is on by default.\n  \
                         Packages whose features change are downloaded again or rebuilt;\n  \
                         a desktop still works, with more settings in bunny.toml.\n\n"
                    }
                });
            }
            // A note, not ⚠: nothing is wrong with the system.
            crate::profile::Wanted::Unsupported(why) => {
                let _ = writeln!(out, "· Profile: {why}\n");
            }
            crate::profile::Wanted::Nothing => {}
        }

        if !self.add_repositories.is_empty() {
            section(&mut out, "Repositories to add", "+", &self.add_repositories);
            if self.check_after_sync {
                // `section` ends with a blank line: put the note just under the list.
                out.pop();
                out.push_str(
                    "  Packages from them are checked once they're downloaded (during the switch).\n\n",
                );
            }
        }
        // Bunny Linux's own repository needs no warning.
        if self
            .add_repositories
            .iter()
            .any(|r| crate::overlays::built_in(r).is_none())
        {
            // A note, not a warning: "·" rather than ⚠, because ⚠ and ✗ mean
            // "something went wrong" (developer mode's "auto" reports them).
            out.push_str(
                "  · Repositories besides Gentoo's own aren't checked by Gentoo's developers,\n    \
                 and their packages run build steps as root. Only add ones you trust.\n\n",
            );
        }
        if !self.move_own_repository.is_empty() {
            let _ = writeln!(
                out,
                "Bunny Linux's repository moved on GitHub; its address will be updated:\n  \
                 {}\n  in {}\n",
                crate::overlays::OWN_GIT,
                self.move_own_repository
                    .iter()
                    .map(|f| f.file_name().unwrap_or_default().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        if !self.remove_repositories.is_empty() {
            section(
                &mut out,
                "Repositories no longer in your config (bunny stops using them)",
                "-",
                &self.remove_repositories,
            );
            out.push_str(
                "  Packages you installed from them stay installed, but get no more updates.\n\n",
            );
        }
        if self.check_after_sync && self.add_repositories.is_empty() {
            out.push_str(
                "Repositories in your config still to be downloaded; packages are checked once\n\
                 they are (during the switch).\n\n",
            );
        }

        if !self.unknown_packages.is_empty() {
            out.push_str("✗ These packages don't exist in your package repositories:\n");
            for name in &self.unknown_packages {
                let _ = writeln!(out, "  ? {name}");
            }
            out.push_str(
                "  Check the spelling at https://packages.gentoo.org and fix it in your config.\n\n",
            );
        }

        let installable: Vec<String> = self
            .add_packages
            .iter()
            .filter(|p| !self.unknown_packages.contains(p))
            .cloned()
            .collect();
        section(
            &mut out,
            "Packages to install",
            "+",
            &self.labels(&installable),
        );
        if !self.remove_packages.is_empty() {
            section(
                &mut out,
                "Packages not in your config (would be removed)",
                "-",
                &self.remove_packages,
            );
            if !self.removal_requested {
                out.push_str(&self.lines_to_add("To keep {}", "packages", &self.remove_packages));
            } else {
                out.push('\n');
            }
        }

        let stop_services: Vec<&(String, String)> = self
            .stop_services
            .iter()
            .filter(|(s, _)| !self.network_stops.contains(s))
            .collect();
        if !stop_services.is_empty() {
            out.push_str("Stops starting at boot (its package is removed):\n");
            for (service, package) in stop_services {
                let _ = writeln!(out, "  - {service} (from {package})");
            }
            out.push('\n');
        }

        let shown_use = self.shown_use_changes();
        if !shown_use.is_empty() {
            out.push_str("USE flag changes:\n");
            for change in shown_use {
                let show = |flags: &[String]| {
                    if flags.is_empty() {
                        "(none)".to_string()
                    } else {
                        flags.join(" ")
                    }
                };
                let mark = if self.from_desktop.contains(&change.atom) {
                    format!("   {FROM_DESKTOP}")
                } else if self.from_hardware.contains(&change.atom) {
                    format!("   {FROM_HARDWARE}")
                } else if change.to.iter().any(|f| f == "dist-kernel")
                    && !change.from.iter().any(|f| f == "dist-kernel")
                {
                    "   (dist-kernel: rebuilt with each kernel update)".to_string()
                } else if self.use_not_installed.contains(&change.atom) {
                    "   (not installed; applies when it is)".to_string()
                } else {
                    String::new()
                };
                let _ = writeln!(
                    out,
                    "  ~ {}: {} → {}{mark}",
                    change.atom,
                    show(&change.from),
                    show(&change.to)
                );
            }
            out.push('\n');
        }

        for note in [
            crate::use_check::note(&self.unknown_flags),
            crate::use_check::decided_note(&self.decided_flags),
        ]
        .into_iter()
        .flatten()
        {
            out.push_str(&note);
            out.push('\n');
        }

        if !self.hardware_changes.is_empty() {
            out.push_str("Graphics cards and CPU features ([hardware]):\n");
            for change in &self.hardware_changes {
                let _ = writeln!(
                    out,
                    "  ~ {} ({}): {} → {}",
                    change.group.plain(),
                    change.group.portage(),
                    crate::hardware::show(&change.from),
                    change.render_to()
                );
            }
            out.push_str(
                "    Packages that use them (Mesa, video codecs, crypto libraries…) are rebuilt\n    \
                 to match. Settings that differ from Gentoo's prebuilt packages mean those\n    \
                 packages compile on this computer instead of downloading.\n\n",
            );
        }

        if !self.build_changes.is_empty() {
            out.push_str("How packages are compiled ([build], in /etc/portage/make.conf):\n");
            for change in &self.build_changes {
                let _ = writeln!(
                    out,
                    "  ~ {} ({}): {} → {}",
                    change.setting.plain(),
                    change.setting.portage(),
                    crate::make_conf::show(&change.from),
                    change.render_to()
                );
                if !change.added.is_empty() {
                    let _ = writeln!(
                        out,
                        "    {} from [desktop]: Wayland apps need it, and the minimal profile\n    \
                         leaves it off. To keep it off, put \"-{}\" in [build] use.",
                        change.added.join(", "),
                        change.added[0]
                    );
                }
            }
            if self
                .build_changes
                .iter()
                .any(|c| !c.setting.rebuilds() && c.setting != crate::make_conf::Setting::Features)
            {
                if self
                    .build_changes
                    .iter()
                    .any(crate::make_conf::stops_prebuilt)
                {
                    out.push_str(
                        "    Compile jobs and compiler options (C and Rust) count for packages\n    \
                         compiled from now on: nothing is rebuilt for them.\n",
                    );
                } else {
                    out.push_str(
                        "    Compile jobs and compiler options (C and Rust) count for packages\n    \
                         compiled from now on: nothing is rebuilt for them, and prebuilt\n    \
                         packages are still downloaded as Gentoo built them.\n",
                    );
                }
            }
            for change in &self.build_changes {
                out.push_str(&crate::make_conf::features_note(change, &self.lists));
            }
            if self.build_changes.iter().any(|c| c.setting.rebuilds()) {
                out.push_str(&rebuild_note(&self.build_rebuilds));
            }
            out.push_str(
                "    make.conf is backed up first, and undoing this change puts it back.\n\n",
            );
        }

        if !self.keyword_changes.is_empty() {
            out.push_str("Versions to accept beyond stable ones ([pkg] keywords):\n");
            for change in &self.keyword_changes {
                let show = |k: &[String]| {
                    if k.is_empty() {
                        "stable only".to_string()
                    } else {
                        k.join(" ")
                    }
                };
                let _ = writeln!(
                    out,
                    "  ~ {}: {} → {}",
                    change.atom,
                    show(&change.from),
                    show(&change.to)
                );
            }
            out.push('\n');
        }

        if !self.license_changes.is_empty() {
            out.push_str("Licences to accept ([pkg] license, [system] licenses):\n");
            for change in &self.license_changes {
                let _ = writeln!(
                    out,
                    "  ~ {}: {} → {}",
                    licence_target(&change.atom),
                    show_licences(&change.atom, &change.from),
                    show_licences(&change.atom, &change.to)
                );
            }
            out.push('\n');
        }

        let heading = format!("Services to start at boot ({})", self.init_name);
        let services: Vec<String> = self
            .enable_services
            .iter()
            .map(|name| match self.provider_in_plan(name) {
                Some(package) => format!(
                    "{} (comes with {package}, installed in this switch)",
                    self.label(name)
                ),
                None => self.label(name),
            })
            .collect();
        section(&mut out, &heading, "+", &services);
        if !self.network_takes_over_from.is_empty() {
            let _ = writeln!(
                out,
                "Network: NetworkManager takes over from {}.\n  \
                 It starts at the next restart, not during this switch, so the\n  \
                 connection you're using now (SSH, Wi-Fi) keeps working until then.\n  \
                 It doesn't know your Wi-Fi network yet: after restarting, connect once with\n      \
                 bunny wifi\n",
                self.network_takes_over_from.join(", ")
            );
        }
        if !self.network_stops.is_empty() {
            out.push_str("Stops starting at boot (NetworkManager handles the network):\n");
            for name in &self.network_stops {
                let _ = writeln!(out, "  - {name}");
            }
            out.push_str(
                "  Two programs managing the network fight over it (addresses come and go).\n  \
                 They keep running until the next restart, so this connection isn't cut.\n  \
                 To keep one anyway, add it to `services`.\n\n",
            );
        }

        if !self.firewall_rules.is_empty() {
            out.push_str("Firewall (ufw), before it's turned on:\n");
            for rule in &self.firewall_rules {
                let _ = writeln!(
                    out,
                    "  + allow {} (ufw {}): {}",
                    rule.what,
                    rule.args.join(" "),
                    rule.why
                );
            }
            out.push('\n');
        }

        let missing: Vec<&String> = self
            .missing_services
            .iter()
            .filter(|name| self.provider_in_plan(name).is_none())
            .collect();
        if !missing.is_empty() {
            out.push_str("Note: these services aren't installed yet:\n");
            for name in missing {
                let _ = writeln!(out, "  ? {}", self.label(name));
            }
            out.push_str(
                "  If a package in your config provides them, they'll be enabled after it's installed.\n\n",
            );
        }

        if !self.leftover_services.is_empty() {
            out.push_str(
                "Warning: these are set to start at boot, but they're no longer installed\n\
                 (probably left behind when a package was removed). Your init system will\n\
                 complain about them on every boot:\n",
            );
            for name in &self.leftover_services {
                let _ = writeln!(
                    out,
                    "  ! {name}    fix: {} rc-update del {name}",
                    crate::security::admin()
                );
            }
            out.push('\n');
        }

        if !self.security.problems.is_empty() {
            out.push_str("✗ [security] would lock you out, so bunny won't apply it:\n");
            for problem in &self.security.problems {
                let _ = writeln!(out, "  • {problem}");
            }
            if self.security.nobody {
                let add =
                    self.lists
                        .add_to_section("security", "admins", crate::security::YOUR_NAME);
                out.push_str(&crate::lines_to_write::shown("To stay an admin", &add));
            }
            out.push('\n');
        }
        if let (false, Some(p)) = (self.security.is_empty(), self.security.privilege) {
            let _ = writeln!(out, "Admin rights ({}):", p.command());
            if let Some((path, text)) = &self.security.file {
                let _ = writeln!(
                    out,
                    "  ~ write {} so the wheel group can use {} (checked before it's put in place)",
                    path.display(),
                    p.command()
                );
                let kept = crate::security::kept_rules(text);
                if kept > 0 {
                    let _ = writeln!(
                        out,
                        "    Your other {kept} line{} in it stay, after bunny's rule.",
                        if kept == 1 { "" } else { "s" }
                    );
                }
            }
            for user in &self.security.add_to_wheel {
                let _ = writeln!(out, "  + add {user} to the wheel group");
            }
            out.push('\n');
        }

        if let Some(versions) = &self.boot.install_module {
            out.push_str("Boot menu:\n");
            if self.boot.images_only {
                let _ = writeln!(
                    out,
                    "  + put the \"Undo the last change\" step back in the startup image (kernel {})",
                    versions.join(", ")
                );
                out.push_str(
                    "    That image doesn't have the undo step, or has an older version of it\n\
                     \x20   (made before the step was added or updated, or put back from a backup),\n\
                     \x20   so a change made now couldn't be undone from the boot menu.\n\
                     \x20   The startup image is rebuilt; the old one is backed up first.\n\n",
                );
            } else {
                let _ = writeln!(
                    out,
                    "  + add an \"Undo the last change\" step to the startup image (kernel {})",
                    versions.join(", ")
                );
                out.push_str(
                    "    The startup image is rebuilt; the old one is backed up first.\n\
                     \x20   After each change, the boot menu gets an entry that undoes it.\n\n",
                );
            }
        }
        let options = &self.boot.kernel_options;
        if !options.is_empty() {
            let file = if self.boot.limine {
                "Limine's menu"
            } else {
                "/etc/default/grub"
            };
            let _ = writeln!(out, "Kernel options ([boot] kernel_options, {file}):");
            for o in &options.add {
                let _ = writeln!(out, "  + {o}");
            }
            for o in &options.remove {
                let _ = writeln!(out, "  - {o}");
            }
            out.push_str(if self.boot.limine {
                "    They take effect at the next start. bunny rewrites the menu with them.\n\n"
            } else {
                "    They take effect at the next start. The file is backed up first, and \
                 undoing this change puts it back.\n\n"
            });
        }
        let starts = &self.boot.other_starts;
        if !starts.is_empty() {
            out.push_str("Other starts in the boot menu ([boot] other_starts):\n");
            for (title, name) in &starts.add {
                let _ = writeln!(out, "  + {title} (the firmware's \"{name}\")");
            }
            for (title, name) in &starts.remove {
                let _ = writeln!(out, "  - {title} (the firmware's \"{name}\")");
            }
            out.push_str(
                "    Picking one restarts the computer once, straight into it.\n    \
                 The restart after that is Bunny Linux again.\n\n",
            );
        }
        if !self.boot.tidy.is_empty() {
            out.push_str("Boot menu, tidied:\n");
            for item in &self.boot.tidy {
                let _ = writeln!(out, "  ~ {}", item.describe());
            }
            out.push_str(
                "    The files are backed up first, and undoing this change puts them back.\n\n",
            );
        }
        if !self.microcode_images.is_empty() {
            out.push_str(
                "Startup image, rebuilt so the processor's newest microcode loads at start:\n",
            );
            for version in &self.microcode_images {
                let _ = writeln!(out, "  ~ kernel {version}");
            }
            out.push_str(
                "    The old image is backed up first. Without this, the processor runs the \
                 older\n    microcode from the computer's firmware.\n\n",
            );
        }
        if !self.console_font.is_empty() {
            out.push_str("Console font, so ✓ ✗ ⚠ show on the text console:\n");
            for step in &self.console_font {
                let _ = writeln!(out, "  + {}", step.describe());
            }
            out.push_str(
                "    /etc/conf.d/consolefont is backed up first, and undoing this change puts it back.\n\n",
            );
        }
        if self.udev_ready {
            out.push_str(&crate::udev_ready::render());
        }
        if let Some(change) = self.boot_check {
            out.push_str(&crate::boot_check::render(change));
        }
        if let Some(change) = &self.earlier_versions {
            out.push_str(&crate::earlier::render(change));
        }
        if let Some(change) = self.backup_service {
            out.push_str(&crate::backup::by_itself::render(change));
        }
        if let Some(who) = self.dns_cache_bypassed {
            let _ = writeln!(
                out,
                "DNS cache: set up, but {who} writes /etc/resolv.conf, so lookups go to \
                 {who}'s DNS instead of the cache. That works; to use the cache, turn \
                 {who}'s DNS off (`tailscale set --accept-dns=false`), which also stops \
                 its names (MagicDNS) and sending lookups through an exit node.\n"
            );
        }
        if !self.files_unreadable.is_empty() {
            let _ = writeln!(
                out,
                "Files: not compared, because only root can read {}. To compare them \
                 too, run with doas.\n",
                self.files_unreadable.join(", ")
            );
        }
        if !self.files.is_empty() {
            out.push_str("Files ([files] in bunny.toml):\n");
            for change in &self.files {
                let _ = writeln!(out, "{}", change.line(&self.files_dir));
            }
            out.push_str(
                "    The old files are backed up first, and undoing this change puts them back.\n\n",
            );
        }
        if !self.dark.is_empty() || !self.dark.yours.is_empty() {
            out.push_str("Dark by default ([desktop] dark):\n");
            for path in &self.dark.write {
                let _ = writeln!(out, "  + /{path}");
            }
            for path in &self.dark.remove {
                let _ = writeln!(out, "  - /{path}");
            }
            for path in &self.dark.yours {
                let _ = writeln!(
                    out,
                    "  · /{path} is yours, so it's left alone (bunny's would set dark there)"
                );
            }
            if !self.dark.write.is_empty() {
                out.push_str(
                    "    Apps follow it from their next start; your own settings still win.\n",
                );
            }
            out.push('\n');
        }
        if self.secure_boot_keys {
            let _ = writeln!(
                out,
                "Secure Boot ([boot] secure_boot):\n  + {} and your own keys (sbctl create-keys, \
                 kept in /var/lib/sbctl, root only)\n    Made before anything is installed, so \
                 the kernel is signed with them. GRUB is set up to start with them and \
                 signed.\n    Nothing changes in the firmware: `bunny secure-boot enroll` \
                 does that afterwards.\n",
                crate::secureboot::SBCTL
            );
        }
        if self.bunny_copy {
            let _ = writeln!(
                out,
                "bunny itself:\n  - /{} (the installer's copy, backed up first)\n    \
                 bunny then runs from its package (/{}), which `bunny update` keeps up to date.\n",
                crate::bunny_copy::COPY,
                crate::bunny_copy::PACKAGED
            );
        }
        match self.dns_cache {
            Some(true) => {
                let _ = writeln!(
                    out,
                    "DNS cache ([network] dns_cache):\n  + /{} (NetworkManager runs dnsmasq \
                     and asks it first)\n    It counts once NetworkManager restarts (or the \
                     computer does).\n",
                    crate::network::CONF
                );
            }
            Some(false) => {
                let _ = writeln!(
                    out,
                    "DNS cache ([network] dns_cache):\n  - /{}\n",
                    crate::network::CONF
                );
            }
            None => {}
        }
        out.push_str(&crate::flatpak::render(&self.flatpak, &self.lists));
        if self.boot.remove_entry {
            out.push_str("Boot menu:\n  - remove bunny's entries (Undo the last change, Earlier versions)\n\n");
        }
        if let Some(path) = &self.security.not_checked {
            let _ = writeln!(
                out,
                "Admin rights: not checked, because {} can only be read as root.\n  \
                 To check it too, run with {}: {} bunny plan\n",
                path.display(),
                crate::security::admin(),
                crate::security::admin()
            );
        }
        if self.boot.needs_root {
            let _ = writeln!(
                out,
                "Boot menu: not checked, because /boot can only be read as root.\n  \
                 To check it too, run with {}: {} bunny plan\n",
                crate::security::admin(),
                crate::security::admin()
            );
        }
        let starts = &self.boot.other_starts;
        for (title, name) in &starts.missing {
            let _ = writeln!(
                out,
                "Note: {title} isn't in the boot menu, because the firmware has no start called \
                 \"{name}\".\n  It has: {}.\n  Write one of those names in [boot] \
                 other_starts, exactly as it is here.\n",
                starts.firmware.join(", ")
            );
        }
        if !self.boot.problems.is_empty() {
            out.push_str("Note: the boot menu's undo entry can't be set up on this system:\n");
            for problem in &self.boot.problems {
                let _ = writeln!(out, "  • {problem}");
            }
            out.push_str("  Everything else still works.\n\n");
        }

        if !self.extra_repositories.is_empty() {
            out.push_str("Also set up, but not in your config's repositories (left alone):\n");
            for name in &self.extra_repositories {
                let _ = writeln!(out, "  · {name}");
            }
            out.push_str(&self.lines_to_add(
                "To have {} in your config too",
                "repositories",
                &self.extra_repositories,
            ));
            out.push_str(
                "  That's enough for a repository on Gentoo's list (https://repos.gentoo.org).\n  \
                 bunny can't get any other one by itself: on your next computer, set it up\n  \
                 there first (its own page or GitHub says how).\n\n",
            );
        }

        if !self.extra_services.is_empty() {
            out.push_str("Also starting at boot, but not in your config (left alone):\n");
            for name in &self.extra_services {
                let _ = writeln!(out, "  · {name}");
            }
            out.push_str(&self.lines_to_add(
                "To have {} in your config too",
                "services",
                &self.extra_services,
            ));
        }

        out.trim_end().to_string() + "\n"
    }
}

/// The last part of a Flatpak app ID, for summaries: `org.videolan.VLC` →
/// `VLC`.
fn short_app(id: &str) -> &str {
    id.rsplit('.').next().unwrap_or(id)
}

fn section(out: &mut String, heading: &str, mark: &str, items: &[String]) {
    if items.is_empty() {
        return;
    }
    let _ = writeln!(out, "{heading}:");
    for item in items {
        let _ = writeln!(out, "  {mark} {item}");
    }
    out.push('\n');
}

/// The services among `services` whose start script comes from one of
/// `removing`: removing the package takes the script away, so the service
/// should stop starting at boot too. Scripts no package installed (written
/// by hand) never count.
pub fn services_of_removed(
    init: &dyn init::InitSystem,
    root: &Path,
    services: &[String],
    removing: &[String],
) -> Vec<(String, String)> {
    if services.is_empty() || removing.is_empty() {
        return Vec::new();
    }
    let files: Vec<String> = services.iter().map(|s| init.service_file(s)).collect();
    let owners = portage::file_owners(root, &files);
    services
        .iter()
        .filter_map(|s| {
            let owner = owners.get(&init.service_file(s))?;
            removing
                .iter()
                .any(|r| plain_name(r) == owner)
                .then(|| (s.clone(), owner.clone()))
        })
        .collect()
}

/// NetworkManager's service name.
pub const NETWORK_MANAGER: &str = "NetworkManager";

/// The package NetworkManager's service comes with.
pub const NETWORK_MANAGER_PACKAGE: &str = "net-misc/networkmanager";

/// Services that manage the network themselves, and stop working (or cut
/// the connection) once NetworkManager takes the network over: iwd and
/// wpa_supplicant (Wi-Fi), dhcpcd, connman, and netifrc's `net.<device>`
/// (not `net.lo`).
fn is_network_service(name: &str) -> bool {
    matches!(name, "iwd" | "wpa_supplicant" | "dhcpcd" | "connman")
        || (name.starts_with("net.") && name != "net.lo")
}

/// Packages in `wanted` that no repository in `/var/db/repos` has and that
/// aren't installed. Skipped (empty) when there are no repositories to check.
/// Uses the same package index as `bunny search` and `bunny add`.
pub fn unknown_packages(root: &Path, wanted: &[String]) -> Vec<String> {
    if wanted.is_empty() {
        return Vec::new();
    }
    let available: BTreeSet<String> = crate::repo::all(root).into_iter().map(|p| p.name).collect();
    if available.is_empty() {
        return Vec::new();
    }
    let installed: BTreeSet<String> = crate::lock::installed_packages(root)
        .unwrap_or_default()
        .into_keys()
        .map(|k| k.split(':').next().unwrap_or(&k).to_string())
        .collect();
    wanted
        .iter()
        .filter(|atom| {
            let plain = atom.split(':').next().unwrap_or(atom);
            !available.contains(plain) && !installed.contains(plain)
        })
        .cloned()
        .collect()
}

/// What a licence line is for: a package, or every package for `*/*`.
pub fn licence_target(atom: &str) -> String {
    if atom == crate::config::ALL_PACKAGES {
        "every package ([system] licenses)".to_string()
    } else {
        atom.to_string()
    }
}

/// Licences as a plan or diff shows them: "(none)" for a package, and
/// "as make.conf says" when `[system] licenses` isn't set.
pub fn show_licences(atom: &str, names: &[String]) -> String {
    match (names.is_empty(), atom == crate::config::ALL_PACKAGES) {
        (true, true) => "as make.conf says".to_string(),
        (true, false) => "(none)".to_string(),
        _ => names.join(" "),
    }
}

/// Compares bunny's package.license file with the config's `[pkg] license`
/// and `[system] licenses` (other files there are left alone).
fn license_changes(config: &Config, root: &Path) -> Vec<UseChange> {
    changes_in(portage::read_bunny_licenses(root), config.licenses())
}

/// Each atom whose words differ (in any order) between `current` and
/// `wanted`.
fn changes_in(
    current: BTreeMap<String, Vec<String>>,
    wanted: BTreeMap<String, Vec<String>>,
) -> Vec<UseChange> {
    let as_set = |k: &[String]| k.iter().cloned().collect::<BTreeSet<_>>();
    let mut atoms: BTreeSet<&String> = wanted.keys().collect();
    atoms.extend(current.keys());
    atoms
        .into_iter()
        .filter_map(|atom| {
            let from = current.get(atom).cloned().unwrap_or_default();
            let to = wanted.get(atom).cloned().unwrap_or_default();
            (as_set(&from) != as_set(&to)).then(|| UseChange {
                atom: atom.clone(),
                from,
                to,
            })
        })
        .collect()
}

/// Compares bunny's package.accept_keywords file with the config's
/// `[pkg] keywords` (other files there are left alone).
fn keyword_changes(config: &Config, root: &Path) -> Vec<UseChange> {
    changes_in(portage::read_bunny_keywords(root), config.keywords())
}

/// Compares the flags in effect (from every package.use file) with the config.
/// Order doesn't matter: `pgo -telemetry` equals `-telemetry pgo`.
fn use_changes(config: &Config, root: &Path) -> Result<Vec<UseChange>> {
    let current = import::read_package_use(root)?.flags;
    let effective = config.use_flags();
    let wanted: BTreeMap<&String, &Vec<String>> = effective.iter().collect();

    let as_set = |flags: &[String]| flags.iter().cloned().collect::<BTreeSet<_>>();
    let mut atoms: BTreeSet<&String> = wanted.keys().copied().collect();
    atoms.extend(current.keys().filter(|a| !current[*a].is_empty()));

    Ok(atoms
        .into_iter()
        .filter_map(|atom| {
            let from = current.get(atom).cloned().unwrap_or_default();
            let to = wanted.get(atom).map(|f| (*f).clone()).unwrap_or_default();
            (as_set(&from) != as_set(&to)).then(|| UseChange {
                atom: atom.clone(),
                from,
                to,
            })
        })
        .collect())
}

/// Services whose package has a different name.
const KNOWN_SERVICE_PACKAGES: &[(&str, &str)] = &[
    ("bluetooth", "net-wireless/bluez"),
    ("sshd", "net-misc/openssh"),
    ("chronyd", "net-misc/chrony"),
    ("cupsd", "net-print/cups"),
    ("tailscale", "net-vpn/tailscale"),
];

/// `category/name` without a slot (`net-misc/freerdp:3` → `net-misc/freerdp`).
pub(crate) fn plain_name(atom: &str) -> &str {
    atom.split(':').next().unwrap_or(atom)
}

/// Compare `config` to the system rooted at `root`.
pub fn make(config: &Config, root: &Path) -> Result<Plan> {
    if config.boot.secure_boot && config.boot.loader == crate::boot::Loader::Limine {
        anyhow::bail!(
            "[boot] secure_boot works with GRUB for now, and this computer starts with Limine.\n  \
             With Secure Boot, Limine's menu has to be locked into Limine itself, which \
             bunny can't keep right through updates and undo yet.\n  Fix: take \
             `secure_boot = true` out of [boot] until then; nothing was changed."
        );
    }
    let current_world = portage::read_world(root).context("Couldn't read the world set")?;
    let wanted_world = portage::wanted_world(config, root);

    let use_changes = use_changes(config, root)?;

    let init = init::for_config(config.system.init, root);
    let enabled = init
        .enabled_services()
        .context("Couldn't read which services start at boot")?;
    let user_enabled = init
        .user_services()
        .context("Couldn't read which services start at boot")?;
    let wanted_services: BTreeSet<String> = config.wanted_services().into_iter().collect();

    let configured = portage::configured_repositories(root);
    let wanted_repos: BTreeSet<String> = config.repositories.iter().cloned().collect();
    let check_after_sync = wanted_repos
        .iter()
        .any(|r| !portage::repo_downloaded(root, r));
    let to_add: Vec<String> = wanted_world.difference(&current_world).cloned().collect();
    let from_desktop: BTreeSet<String> = wanted_world
        .iter()
        .chain(&wanted_services)
        .chain(config.use_flags().keys())
        .filter(|name| config.added_by_desktop(name))
        .cloned()
        .collect();
    let from_hardware: BTreeSet<String> = wanted_world
        .iter()
        .chain(config.use_flags().keys())
        .filter(|name| config.added_by_hardware(name) && !from_desktop.contains(*name))
        .cloned()
        .collect();
    let from_network: BTreeSet<String> = wanted_world
        .iter()
        .filter(|name| config.added_by_network(name) && !from_desktop.contains(*name))
        .cloned()
        .collect();
    let from_flatpak: BTreeSet<String> = wanted_world
        .iter()
        .filter(|name| config.added_by_flatpak(name) && !from_desktop.contains(*name))
        .cloned()
        .collect();

    let use_not_installed = {
        let installed: BTreeSet<String> = crate::lock::installed_packages(root)
            .unwrap_or_default()
            .into_keys()
            .map(|k| plain_name(&k).to_string())
            .collect();
        let adding: BTreeSet<&str> = to_add.iter().map(|a| plain_name(a)).collect();
        use_changes
            .iter()
            .map(|c| c.atom.clone())
            .filter(|atom| {
                let plain = plain_name(atom);
                !installed.contains(plain) && !adding.contains(plain)
            })
            .collect()
    };

    let unfinished =
        crate::unfinished::read(root).filter(|n| n.what == crate::unfinished::What::Switch);
    let removals_left = match &unfinished {
        Some(note) => crate::unfinished::removals_left(root, note, &wanted_world, &current_world),
        None => Vec::new(),
    };
    let mut remove_packages: Vec<String> =
        current_world.difference(&wanted_world).cloned().collect();
    remove_packages.extend(removals_left.iter().cloned());
    let stop_services = services_of_removed(
        &*init,
        root,
        &user_enabled
            .difference(&wanted_services)
            .cloned()
            .collect::<Vec<_>>(),
        &remove_packages,
    );

    let enable_services: Vec<String> = wanted_services.difference(&enabled).cloned().collect();
    let network_manager_coming = init.service_exists(NETWORK_MANAGER)
        || to_add
            .iter()
            .any(|p| plain_name(p) == NETWORK_MANAGER_PACKAGE);
    let network_stops: Vec<String> =
        if wanted_services.contains(NETWORK_MANAGER) && network_manager_coming {
            enabled
                .difference(&wanted_services)
                .filter(|s| is_network_service(s))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
    let network_takes_over_from = if enable_services.iter().any(|s| s == NETWORK_MANAGER) {
        enabled
            .iter()
            .filter(|s| is_network_service(s))
            .cloned()
            .collect()
    } else {
        Vec::new()
    };

    let build_changes = crate::make_conf::changes(&config.wanted_build(), root);
    Ok(Plan {
        init_name: init.name(),
        lists: crate::lines_to_write::Lists::of(config),
        network_takes_over_from,
        use_not_installed,
        compile_from_source: config.compile_from_source(),
        profile: crate::profile::wanted(root, config.system.profile),
        unknown_packages: if check_after_sync {
            Vec::new()
        } else {
            unknown_packages(root, &to_add)
        },
        unknown_flags: crate::use_check::unknown_flags(config, root),
        decided_flags: Vec::new(),
        keyword_changes: keyword_changes(config, root),
        license_changes: license_changes(config, root),
        hardware_changes: {
            let (all, bunnys) = import::read_package_use(root)?.hardware_groups();
            crate::hardware::changes(&config.hardware, &all, &bunnys)
        },
        build_rebuilds: build_changes
            .iter()
            .flat_map(|c| crate::make_conf::rebuilds(c, root))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
        build_changes,
        add_repositories: wanted_repos
            .iter()
            .filter(|r| !configured.contains_key(*r))
            .cloned()
            .collect(),
        move_own_repository: crate::overlays::old_own_addresses(root),
        remove_repositories: configured
            .iter()
            .filter(|(name, ours)| **ours && !wanted_repos.contains(*name))
            .map(|(name, _)| name.clone())
            .collect(),
        extra_repositories: configured
            .iter()
            .filter(|(name, ours)| !**ours && !wanted_repos.contains(*name))
            .map(|(name, _)| name.clone())
            .collect(),
        check_after_sync,
        // In the config but not installed, even if the world file lists it
        // (emerge can leave a package out and still record it there).
        add_packages: wanted_world
            .iter()
            .filter(|a| {
                !current_world.contains(*a) || portage::is_installed(root, a) == Some(false)
            })
            .cloned()
            .collect(),
        remove_packages,
        removals_left,
        unfinished,
        use_changes,
        enable_services,
        missing_services: wanted_services
            .iter()
            .filter(|s| !init.service_exists(s) && !enabled.contains(*s))
            .cloned()
            .collect(),
        extra_services: user_enabled
            .difference(&wanted_services)
            .filter(|s| init.service_exists(s))
            .filter(|s| !stop_services.iter().any(|(name, _)| name == *s))
            .filter(|s| !network_stops.contains(*s))
            .cloned()
            .collect(),
        stop_services,
        network_stops,
        removal_requested: false,
        from_desktop,
        from_hardware,
        from_network,
        from_flatpak,
        flatpak: crate::flatpak::changes(
            &config.flatpak,
            root,
            current_world.contains(crate::flatpak::PACKAGE)
                && !wanted_world.contains(crate::flatpak::PACKAGE),
        ),
        dns_cache: crate::network::change(&config.network, root),
        bunny_copy: crate::bunny_copy::goes(root, &to_add),
        secure_boot_keys: config.boot.secure_boot && !crate::secureboot::has_keys(root),
        boot: crate::boot::changes(&config.boot, root),
        console_font: crate::console_font::needed(root),
        udev_ready: crate::udev_ready::needed(root),
        boot_check: crate::boot_check::change(config.boot.check, root),
        earlier_versions: crate::earlier::change(&config.backup, root),
        backup_service: crate::backup::by_itself::change(&config.backup, root),
        from_microcode: crate::microcode::wanted(config, root)
            .filter(|m| !config.packages.iter().any(|p| p == m)),
        microcode_images: if to_add.iter().any(|p| p == crate::microcode::INTEL)
            && crate::microcode::can_rebuild(root)
        {
            // Installed in this switch: every image is older than it.
            crate::boot::kernels(root)
        } else {
            crate::microcode::stale_images(root)
        },
        files: crate::files::changes(&config.files, &config.files_dir(), root),
        files_unreadable: crate::files::unreadable(&config.files, root),
        dns_cache_bypassed: crate::network::bypassed_by(&config.network, root),
        files_dir: config.files_dir(),
        dark: crate::dark::changes(config.desktop.dark, root),
        security: config
            .security
            .as_ref()
            .map(|s| crate::security::changes(s, root))
            .unwrap_or_default(),
        leftover_services: enabled
            .iter()
            .filter(|s| !init.service_exists(s))
            .cloned()
            .collect(),
        firewall_rules: crate::firewall::needed(
            root,
            &crate::firewall::Wanted {
                enabled: &enabled,
                services: &wanted_services,
                packages: &wanted_world,
                adding: &to_add,
            },
        ),
    })
}

#[cfg(test)]
mod tests {

    #[test]
    fn only_taking_things_away_needs_no_room() {
        let removing = Plan {
            remove_packages: vec!["app-misc/tmux".into()],
            ..Plan::default()
        };
        assert!(!removing.needs_room());
        assert!(!Plan::default().needs_room());
        let adding = Plan {
            add_packages: vec!["app-misc/tmux".into()],
            remove_packages: vec!["app-misc/screen".into()],
            ..Plan::default()
        };
        assert!(adding.needs_room());
        let syncing = Plan {
            check_after_sync: true,
            ..Plan::default()
        };
        assert!(syncing.needs_room());
    }

    #[test]
    fn the_change_count_matches_the_summary() {
        // From the Saturday test: "2 changes not applied yet: + tree,
        // tidier boot menu, console font" (three things listed).
        let p = Plan {
            add_packages: vec!["app-text/tree".into()],
            boot: crate::boot::Changes {
                install_module: Some(vec!["6.12.58".into()]),
                ..Default::default()
            },
            console_font: vec![
                crate::console_font::Step::Font,
                crate::console_font::Step::Setting,
            ],
            ..Plan::default()
        };
        assert_eq!(p.summary(), "+ tree, boot menu undo, console font");
        assert_eq!(p.change_count(), 3);

        // Shortened summaries still count everything.
        let many = Plan {
            add_packages: (1..=9).map(|n| format!("app-misc/p{n}")).collect(),
            ..Plan::default()
        };
        assert!(many.summary().ends_with("and 3 more"), "{}", many.summary());
        assert_eq!(many.change_count(), 9);
    }

    use super::*;

    #[test]
    fn asks_for_admin_rights_to_check_the_boot_menu() {
        let plan = Plan {
            boot: crate::boot::Changes {
                needs_root: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let text = plan.render();
        assert!(
            text.contains("Boot menu: not checked, because /boot can only be read as root."),
            "{text}"
        );
        assert!(text.contains(" bunny plan"), "{text}");
        assert!(!text.contains("can't be set up"), "{text}");
    }

    #[test]
    fn a_removed_package_shows_no_use_line() {
        let plan = Plan {
            init_name: "OpenRC",
            remove_packages: vec!["app-admin/sudo".into()],
            add_packages: vec!["app-admin/doas".into()],
            use_changes: vec![
                UseChange {
                    atom: "app-admin/sudo".into(),
                    from: vec!["-sendmail".into()],
                    to: vec![],
                },
                UseChange {
                    atom: "app-admin/doas".into(),
                    from: vec![],
                    to: vec!["persist".into()],
                },
            ],
            ..Default::default()
        };
        let text = plan.render();
        assert!(!text.contains("~ app-admin/sudo"), "{text}");
        assert!(
            text.contains("~ app-admin/doas: (none) → persist"),
            "{text}"
        );
        assert!(!plan.summary_parts().iter().any(|p| p.contains("sudo,")));
    }

    #[test]
    fn a_service_from_a_package_in_the_plan_is_not_a_note() {
        let plan = Plan {
            init_name: "OpenRC",
            add_packages: vec!["net-misc/networkmanager".into()],
            enable_services: vec!["NetworkManager".into(), "foo".into()],
            missing_services: vec!["NetworkManager".into(), "foo".into()],
            ..Default::default()
        };
        let text = plan.render();
        assert!(
            text.contains(
                "+ NetworkManager (comes with net-misc/networkmanager, installed in this switch)"
            ),
            "{text}"
        );
        assert!(text.contains("aren't installed yet:\n  ? foo\n"), "{text}");
        assert!(!text.contains("? NetworkManager"), "{text}");
    }

    #[test]
    fn says_when_admin_rights_were_not_checked() {
        let plan = Plan {
            init_name: "OpenRC",
            security: crate::security::Changes {
                not_checked: Some("/etc/doas.conf".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let text = plan.render();
        assert!(
            text.contains(
                "Admin rights: not checked, because /etc/doas.conf can only be read as root."
            ),
            "{text}"
        );
    }

    #[test]
    fn shows_firewall_rules_before_ufw_starts() {
        let plan = Plan {
            init_name: "OpenRC",
            enable_services: vec!["ufw".into()],
            firewall_rules: vec![crate::firewall::Rule {
                args: &["allow", "ssh"],
                port: "22",
                what: "SSH",
                why: "sshd starts at boot here",
            }],
            ..Default::default()
        };
        let text = plan.render();
        assert!(
            text.contains("Firewall (ufw), before it's turned on:\n  + allow SSH (ufw allow ssh): sshd starts at boot here\n"),
            "{text}"
        );
        assert!(plan.summary().contains("firewall rules"));
    }

    fn fake_root() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for d in ["var/lib/portage", "etc/runlevels/default", "etc/init.d"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(
            root.join(portage::WORLD_FILE),
            "app-editors/neovim\napp-misc/old-thing\n",
        )
        .unwrap();
        for s in ["sshd", "elogind"] {
            std::fs::write(root.join("etc/init.d").join(s), "").unwrap();
        }
        std::fs::write(root.join("etc/runlevels/default/elogind"), "").unwrap();
        dir
    }

    /// The lines the plan shows for the list `key`, as someone would copy
    /// them: the four-space block after the sentence that names it.
    fn lines_to_copy(text: &str, key: &str) -> String {
        text.lines()
            .skip_while(|l| !l.contains(&format!("right after the `[` of `{key}`:")))
            .skip(2)
            .take_while(|l| l.starts_with("    "))
            .map(|l| format!("{l}\n"))
            .collect()
    }

    #[test]
    fn whats_only_on_the_system_shows_lines_that_work_when_pasted() {
        let root = fake_root();
        let conf = root.path().join("etc/portage/repos.conf");
        std::fs::create_dir_all(&conf).unwrap();
        std::fs::write(
            conf.join("eselect-repo.conf"),
            "[guru]\nlocation = /var/db/repos/guru\n",
        )
        .unwrap();
        let file = root.path().join("bunny.toml");
        let mut toml = "packages = [\"app-editors/neovim\"]\nservices = [\"sshd\"]\n\
                        repositories = [\"bunny\"]\n"
            .to_string();
        std::fs::write(&file, &toml).unwrap();
        let load = || Config::load_for_host(&file, None).unwrap();
        let text = make(&load(), root.path()).unwrap().render();
        assert!(
            text.contains(&format!(
                "  To keep it, add this line to {}, right after the `[` of `packages`:\n\n    \
                 \"app-misc/old-thing\",\n\n",
                file.display()
            )),
            "{text}"
        );
        assert!(text.contains("https://repos.gentoo.org"), "{text}");

        for key in ["packages", "services", "repositories"] {
            let lines = lines_to_copy(&text, key);
            assert_eq!(lines.lines().count(), 1, "{key}: {text}");
            let list = format!("{key} = [");
            toml = toml.replace(&list, &format!("{list}\n{lines}"));
        }
        std::fs::write(&file, &toml).unwrap();
        let after = make(&load(), root.path()).unwrap();
        assert!(after.remove_packages.is_empty(), "{toml}");
        assert!(after.extra_services.is_empty(), "{toml}");
        assert!(after.extra_repositories.is_empty(), "{toml}");
    }

    #[test]
    fn a_removal_you_asked_for_shows_no_lines_to_keep_it() {
        let plan = Plan {
            remove_packages: vec!["app-misc/old-thing".into()],
            removal_requested: true,
            ..Default::default()
        };
        assert!(!plan.render().contains("To keep it"));
    }

    #[test]
    fn plans_the_difference() {
        let root = fake_root();
        let config = Config::parse(
            r#"
            packages = ["app-editors/neovim", "www-client/firefox"]
            services = ["sshd", "bluetooth"]
            [pkg."www-client/firefox"]
            use = ["pgo"]
            "#,
        )
        .unwrap();
        let plan = make(&config, root.path()).unwrap();
        assert_eq!(plan.add_packages, ["www-client/firefox"]);
        assert_eq!(plan.remove_packages, ["app-misc/old-thing"]);
        assert_eq!(
            plan.use_changes,
            [UseChange {
                atom: "www-client/firefox".into(),
                from: vec![],
                to: vec!["pgo".into()],
            }]
        );
        assert_eq!(plan.enable_services, ["bluetooth", "sshd"]);
        assert_eq!(plan.missing_services, ["bluetooth"]);
        assert_eq!(plan.extra_services, ["elogind"]);
        assert!(!plan.is_empty());
        assert!(plan.render().contains("Packages to install"));
        assert_eq!(
            plan.summary(),
            "+ firefox, - old-thing, USE flags for firefox, start bluetooth, start sshd"
        );
    }

    /// On an Intel computer bunny adds Intel's microcode, marked as its
    /// own, and rebuilds the startup image once it's in.
    #[test]
    fn an_intel_computer_gets_its_microcode() {
        let root = fake_root();
        let r = root.path();
        std::fs::create_dir_all(r.join("proc")).unwrap();
        std::fs::write(
            r.join("proc/cpuinfo"),
            "vendor_id\t: GenuineIntel\nflags\t\t: fpu sse2\n",
        )
        .unwrap();
        std::fs::create_dir_all(r.join("usr/bin")).unwrap();
        std::fs::write(r.join("usr/bin/dracut"), "").unwrap();
        std::fs::create_dir_all(r.join("lib/modules/6.18.9")).unwrap();
        std::fs::create_dir_all(r.join("boot")).unwrap();
        std::fs::write(r.join("boot/initramfs-6.18.9.img"), "").unwrap();
        let config = Config::parse("packages = [\"app-editors/neovim\"]").unwrap();
        let plan = make(&config, r).unwrap();
        assert_eq!(plan.add_packages, [crate::microcode::INTEL]);
        assert_eq!(plan.microcode_images, ["6.18.9"]);
        let text = plan.render();
        assert!(
            text.contains("intel-microcode   (from [hardware]: the processor's own updates)"),
            "{text}"
        );
        assert!(
            text.contains(
                "rebuilt so the processor's newest microcode loads at start:\n  ~ kernel 6.18.9\n"
            ),
            "{text}"
        );
        // Turned off: nothing.
        let config =
            Config::parse("packages = [\"app-editors/neovim\"]\n[hardware]\nmicrocode = false")
                .unwrap();
        let plan = make(&config, r).unwrap();
        assert!(plan.add_packages.is_empty());
        assert!(plan.microcode_images.is_empty());
    }

    #[test]
    fn flags_already_set_in_other_files_need_no_change() {
        let root = fake_root();
        let file = root.path().join("etc/portage/package.use/mine");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "www-client/firefox -telemetry pgo\napp-misc/old a\n").unwrap();
        let config =
            Config::parse("[pkg.\"www-client/firefox\"]\nuse = [\"pgo\", \"-telemetry\"]").unwrap();
        let plan = make(&config, root.path()).unwrap();
        // firefox matches; app-misc/old's flag isn't in the config.
        assert_eq!(
            plan.use_changes,
            [UseChange {
                atom: "app-misc/old".into(),
                from: vec!["a".into()],
                to: vec![],
            }]
        );
    }

    #[test]
    fn finds_leftover_services() {
        let root = fake_root();
        // Enabled at boot, but no start script: left behind by a removed package.
        std::fs::write(root.path().join("etc/runlevels/default/tlp"), "").unwrap();
        let config = Config::parse("services = [\"elogind\", \"tlp\"]").unwrap();
        let plan = make(&config, root.path()).unwrap();
        assert_eq!(plan.leftover_services, ["tlp"]);
        assert!(plan.missing_services.is_empty());
        assert!(plan
            .render()
            .contains(&format!("{} rc-update del tlp", crate::security::admin())));
    }

    #[test]
    fn finds_packages_that_dont_exist() {
        let root = fake_root();
        let r = root.path();
        std::fs::create_dir_all(r.join("var/db/repos/gentoo/app-misc/tmux")).unwrap();
        std::fs::create_dir_all(r.join("var/db/repos/gentoo/net-misc/freerdp")).unwrap();
        // Installed from a repository that's gone: still counts as known.
        std::fs::create_dir_all(r.join("var/db/pkg/app-misc/oldtool-1.0")).unwrap();
        let config = Config::parse(
            r#"packages = ["app-misc/tmux", "app-misc/tmuxx", "net-misc/freerdp:3", "app-misc/oldtool"]"#,
        )
        .unwrap();
        let plan = make(&config, r).unwrap();
        assert_eq!(plan.unknown_packages, ["app-misc/tmuxx"]);
        assert!(plan
            .render()
            .contains("don't exist in your package repositories"));
        assert!(!plan.render().contains("+ app-misc/tmuxx"));
    }

    #[test]
    fn services_in_the_boot_runlevel_count_as_enabled() {
        let root = fake_root();
        let boot = root.path().join("etc/runlevels/boot");
        std::fs::create_dir_all(&boot).unwrap();
        std::fs::write(boot.join("sshd"), "").unwrap();
        let config = Config::parse("services = [\"sshd\", \"elogind\"]").unwrap();
        let plan = make(&config, root.path()).unwrap();
        assert!(plan.enable_services.is_empty(), "{plan:#?}");
    }

    #[test]
    fn desktop_settings_are_planned_and_marked() {
        let root = fake_root();
        let r = root.path();
        std::fs::write(r.join("etc/init.d/dbus"), "").unwrap();
        let config = Config::parse(
            "packages = [\"app-editors/neovim\", \"app-misc/old-thing\"]\n\
             services = [\"elogind\"]\n[desktop]\nwayland = true\n",
        )
        .unwrap();
        let plan = make(&config, r).unwrap();
        assert_eq!(plan.add_packages, ["sys-apps/dbus", "sys-auth/elogind"]);
        assert_eq!(plan.enable_services, ["dbus"]);
        let atoms: Vec<&str> = plan.use_changes.iter().map(|c| c.atom.as_str()).collect();
        assert_eq!(atoms, ["sys-auth/pambase", "sys-auth/seatd"]);
        let text = plan.render();
        assert!(
            text.contains("  + sys-apps/dbus   (from [desktop])\n"),
            "{text}"
        );
        assert!(text.contains("  ~ sys-auth/pambase: (none) → elogind   (from [desktop])\n"));
        assert!(text.contains("  + dbus   (from [desktop])\n"));
        // elogind is in `services` too, so it's yours, not [desktop]'s.
        assert!(!plan.from_desktop.contains("elogind"));
    }

    #[test]
    fn a_package_in_the_world_file_but_not_installed_is_still_to_add() {
        // emerge can leave a package out (only a testing version) and still
        // write it in the world file; the plan mustn't call that done.
        let root = fake_root();
        let r = root.path();
        let config =
            Config::parse("packages = [\"app-editors/neovim\", \"gui-wm/dwl\"]\n").unwrap();
        std::fs::write(portage::world_path(r), "app-editors/neovim\ngui-wm/dwl\n").unwrap();
        std::fs::create_dir_all(r.join("var/db/pkg/app-editors/neovim-0.11.5")).unwrap();
        let plan = make(&config, r).unwrap();
        assert_eq!(plan.add_packages, ["gui-wm/dwl"]);
        assert!(plan.remove_packages.is_empty());
        // Installed under another name prefix doesn't count (dwl vs dwlb).
        std::fs::create_dir_all(r.join("var/db/pkg/gui-wm/dwlb-0.2")).unwrap();
        assert_eq!(make(&config, r).unwrap().add_packages, ["gui-wm/dwl"]);
        std::fs::create_dir_all(r.join("var/db/pkg/gui-wm/dwl-0.7-r1")).unwrap();
        assert!(make(&config, r).unwrap().add_packages.is_empty());
    }

    #[test]
    fn a_flag_the_package_does_not_have_is_shown() {
        // The G16: Firefox's ebuild no longer has `lto`, and emerge said
        // nothing about it.
        let root = fake_root();
        let r = root.path();
        let cache = r.join("var/db/repos/gentoo/metadata/md5-cache/www-client");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("firefox-140.0"), "IUSE=pgo -telemetry\n").unwrap();
        let config = Config::parse(
            "packages = [\"www-client/firefox\"]\n\
             [pkg.\"www-client/firefox\"]\nuse = [\"pgo\", \"lto\"]\n",
        )
        .unwrap();
        let text = make(&config, r).unwrap().render();
        assert!(
            text.contains(
                "USE flags that do nothing (the package doesn't have them):\n  \
                           ⚠ www-client/firefox: lto\n"
            ),
            "{text}"
        );
        assert!(!text.contains("firefox: pgo"), "{text}");
    }

    #[test]
    fn flags_for_a_package_that_isnt_installed_say_so() {
        // From the Saturday evening test: `~ sys-auth/elogind: (none) → doc`
        // on a system without elogind, then "nothing to install".
        let root = fake_root();
        let r = root.path();
        std::fs::write(portage::world_path(r), "app-editors/neovim\n").unwrap();
        std::fs::create_dir_all(r.join("var/db/pkg/app-editors/neovim-0.11.5")).unwrap();
        let config = Config::parse(
            "packages = [\"app-editors/neovim\", \"app-misc/tmux\"]\n\
             [pkg.\"app-editors/neovim\"]\nuse = [\"lua\"]\n\
             [pkg.\"app-misc/tmux\"]\nuse = [\"vim-syntax\"]\n\
             [pkg.\"sys-auth/elogind\"]\nuse = [\"doc\"]\n",
        )
        .unwrap();
        let plan = make(&config, r).unwrap();
        // Installed (neovim) and being added (tmux): flags apply now.
        assert_eq!(
            plan.use_not_installed.iter().collect::<Vec<_>>(),
            ["sys-auth/elogind"]
        );
        let text = plan.render();
        assert!(
            text.contains("~ sys-auth/elogind: (none) → doc   (not installed; applies when it is)"),
            "{text}"
        );
        assert!(!text.contains("neovim: (none) → lua   (not"), "{text}");
    }

    #[test]
    fn desktop_matches_the_same_settings_made_by_hand() {
        // The dry run's manual steps, then the same thing as [desktop]:
        // nothing to do either way.
        let root = fake_root();
        let r = root.path();
        let boot = r.join("etc/runlevels/boot");
        std::fs::create_dir_all(&boot).unwrap();
        std::fs::remove_file(r.join("etc/runlevels/default/elogind")).unwrap();
        std::fs::write(boot.join("elogind"), "").unwrap();
        std::fs::write(r.join("etc/init.d/dbus"), "").unwrap();
        std::fs::write(r.join("etc/runlevels/default/dbus"), "").unwrap();
        std::fs::create_dir_all(r.join("etc/portage/package.use")).unwrap();
        std::fs::write(
            r.join("etc/portage/package.use/zz-bunny"),
            "sys-auth/pambase elogind\nsys-auth/seatd elogind\n",
        )
        .unwrap();
        std::fs::write(
            r.join(portage::WORLD_FILE),
            "app-editors/neovim\nsys-apps/dbus\nsys-auth/elogind\n",
        )
        .unwrap();
        // The wayland USE flag for every package, in make.conf by hand.
        std::fs::write(r.join(crate::make_conf::MAKE_CONF), "USE=\"wayland\"\n").unwrap();
        let by_hand = Config::parse(
            "packages = [\"app-editors/neovim\", \"sys-apps/dbus\", \"sys-auth/elogind\"]\n\
             services = [\"elogind\", \"dbus\"]\n\
             [pkg.\"sys-auth/pambase\"]\nuse = [\"elogind\"]\n\
             [pkg.\"sys-auth/seatd\"]\nuse = [\"elogind\"]\n",
        )
        .unwrap();
        let plan = make(&by_hand, r).unwrap();
        assert!(plan.is_empty(), "{plan:#?}");
        let desktop =
            Config::parse("packages = [\"app-editors/neovim\"]\n[desktop]\nwayland = true\n")
                .unwrap();
        let plan = make(&desktop, r).unwrap();
        assert!(plan.is_empty(), "{plan:#?}");
        assert!(plan.extra_services.is_empty());

        // Without it, [desktop] turns it on and says so.
        std::fs::write(r.join(crate::make_conf::MAKE_CONF), "USE=\"X\"\n").unwrap();
        let plan = make(&desktop, r).unwrap();
        let text = plan.render();
        assert!(
            text.contains("~ global USE flags (USE): X → X wayland\n"),
            "{text}"
        );
        assert!(
            text.contains("wayland from [desktop]: Wayland apps need it"),
            "{text}"
        );
        assert!(text.contains("put \"-wayland\" in [build] use"), "{text}");
    }

    #[test]
    fn matching_system_has_empty_plan() {
        let root = fake_root();
        let config = Config::parse(
            r#"
            packages = ["app-editors/neovim", "app-misc/old-thing"]
            services = ["elogind"]
            "#,
        )
        .unwrap();
        let plan = make(&config, root.path()).unwrap();
        assert!(plan.is_empty(), "{plan:#?}");
        assert!(plan.render().contains("already matches"));
    }

    #[test]
    fn the_repository_trust_note_is_not_a_problem() {
        // Developer mode's report = "auto" sends any command that shows ⚠ or ✗;
        // a switch that adds a repository and works must not be one of them.
        let plan = Plan {
            add_repositories: vec!["guru".into()],
            ..Plan::default()
        };
        let shown = plan.render();
        assert!(shown.contains("Only add ones you trust"), "{shown}");
        let worked = crate::dev::Meta {
            exit_code: Some(0),
            ..crate::dev::Meta::default()
        };
        assert!(!crate::dev::had_problem(&worked, &shown), "{shown}");
    }
}
