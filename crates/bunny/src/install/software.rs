//! The two questions `bunny install` asks about software (the maintainer,
//! December 13, 2026: a must in every way of installing):
//!
//! - which licences to accept: free software only, free software and
//!   firmware (recommended), or everything;
//! - ready-made programs from Gentoo (minutes), or compile everything on
//!   this computer, tuned to its CPU (hours).
//!
//! Each answer is written into the new system's config, so it's one line to
//! change later: `[system] licenses` in `bunny.toml`, and `[build]` in this
//! computer's host file.

use anyhow::Result;

/// Which licences packages may have (Portage's ACCEPT_LICENSE).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum Licences {
    /// Free software only (Gentoo's @FREE group).
    Free,
    /// Free software, plus firmware and other programs that may be shared
    /// as they are (@FREE and @BINARY-REDISTRIBUTABLE). Recommended: most
    /// Wi-Fi cards and graphics need firmware.
    #[default]
    Firmware,
    /// Every licence, including programs like NVIDIA's driver, Steam and
    /// Spotify.
    All,
}

impl Licences {
    /// make.conf's ACCEPT_LICENSE.
    pub fn accept_license(self) -> &'static str {
        match self {
            Licences::Free => "-* @FREE",
            Licences::Firmware => "-* @FREE @BINARY-REDISTRIBUTABLE",
            Licences::All => "*",
        }
    }

    /// `[system] licenses` in bunny.toml.
    pub fn config_list(self) -> &'static str {
        match self {
            Licences::Free => "[\"@FREE\"]",
            Licences::Firmware => "[\"@FREE\", \"@BINARY-REDISTRIBUTABLE\"]",
            Licences::All => "[\"*\"]",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Licences::Free => "free software only",
            Licences::Firmware => "free software and firmware",
            Licences::All => "every licence",
        }
    }
}

/// Where programs come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Build {
    /// Gentoo's ready-made (prebuilt) packages when they exist; the rest is
    /// compiled.
    #[default]
    Prebuilt,
    /// Everything compiled on this computer, tuned to its CPU.
    CompileAll,
}

impl Build {
    pub fn describe(self) -> &'static str {
        match self {
            Build::Prebuilt => "ready-made programs",
            Build::CompileAll => "everything compiled on this computer",
        }
    }
}

/// The compiler options for compiling everything: tuned to this CPU, so the
/// programs may not run on a different one.
pub const TUNED_CFLAGS: &str = "-march=native -O2 -pipe";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Software {
    pub licences: Licences,
    pub build: Build,
}

impl Software {
    /// bunny itself, as a package (so `bunny update` updates it): the
    /// ready-made release, or compiled with everything else.
    pub fn bunny(self) -> &'static str {
        match self.build {
            Build::Prebuilt => "app-admin/bunny-bin",
            Build::CompileAll => "app-admin/bunny",
        }
    }

    /// The kernel package: ready-made, or compiled with everything else.
    pub fn kernel(self) -> &'static str {
        match self.build {
            Build::Prebuilt => "sys-kernel/gentoo-kernel-bin",
            Build::CompileAll => "sys-kernel/gentoo-kernel",
        }
    }

    /// Whether linux-firmware can be installed (its licence isn't free).
    pub fn firmware(self) -> bool {
        self.licences != Licences::Free
    }

    /// The `[build]` section for this computer's host file, when it differs
    /// from Gentoo's defaults. Leaving out "getbinpkg" is what keeps bunny
    /// compiling everything (the plan says so if it ever changes).
    pub fn host_build(self) -> Option<String> {
        match self.build {
            Build::Prebuilt => None,
            Build::CompileAll => Some(format!(
                "\n# Compile everything on this computer, tuned to its CPU (chosen at\n\
                 # install). For Gentoo's ready-made packages instead, change features to\n\
                 # [\"getbinpkg\", \"binpkg-request-signature\"] and remove cflags.\n\
                 [build]\n\
                 cflags = \"{TUNED_CFLAGS}\"\n\
                 features = [\"binpkg-request-signature\"]\n"
            )),
        }
    }

    /// One line for the summary before installing.
    pub fn summary(self) -> String {
        format!("{}; {}", self.licences.describe(), self.build.describe())
    }
}

/// What the install itself applies, from the very first package: from the
/// answers (the starter config), or from your own config's settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// make.conf's ACCEPT_LICENSE.
    pub accept_license: String,
    /// Compile everything (no `getbinpkg`).
    pub compile: bool,
    /// make.conf's CFLAGS (and C++, Fortran), when set.
    pub cflags: Option<String>,
    pub kernel: &'static str,
    /// Whether linux-firmware goes in the host file.
    pub firmware: bool,
    /// The host file's `[build]`; `None` when the config already has it.
    pub host_build: Option<String>,
}

impl Software {
    pub fn applied(self) -> Applied {
        Applied {
            accept_license: self.licences.accept_license().to_string(),
            compile: self.build == Build::CompileAll,
            cflags: (self.build == Build::CompileAll).then(|| TUNED_CFLAGS.to_string()),
            kernel: self.kernel(),
            firmware: self.firmware(),
            host_build: self.host_build(),
        }
    }
}

const DIST_KERNELS: [&str; 2] = ["sys-kernel/gentoo-kernel", "sys-kernel/gentoo-kernel-bin"];

/// What your own config says, so the install follows it from the first
/// package instead of only after its first switch: its licences, whether
/// it compiles everything (`[build] features` without "getbinpkg"), its
/// compiler options, and which of Gentoo's kernels it lists.
pub fn from_config(cfg: &crate::config::Config) -> Applied {
    let accept_license = match &cfg.system.licenses {
        Some(list) if list.iter().any(|l| l == "*") => "*".to_string(),
        Some(list) => format!("-* {}", list.join(" ")),
        None => Licences::default().accept_license().to_string(),
    };
    let compile = cfg
        .build
        .features
        .as_ref()
        .is_some_and(|f| !f.iter().any(|x| x == "getbinpkg"));
    let kernel = DIST_KERNELS
        .into_iter()
        .find(|k| cfg.packages.iter().any(|p| p == k))
        .unwrap_or(if compile {
            DIST_KERNELS[0]
        } else {
            DIST_KERNELS[1]
        });
    let free_only = cfg
        .system
        .licenses
        .as_ref()
        .is_some_and(|l| l.iter().all(|x| x == "@FREE"));
    Applied {
        accept_license,
        compile,
        cflags: cfg.build.cflags.clone(),
        kernel,
        firmware: !free_only
            || cfg
                .packages
                .iter()
                .any(|p| p == "sys-kernel/linux-firmware"),
        host_build: None,
    }
}

impl Applied {
    /// What `bunny install` adds to the new system's make.conf.
    pub fn make_conf(&self) -> String {
        let mut out = String::new();
        if self.compile {
            out.push_str("\n# Added by bunny install: compile everything on this computer.\n");
        } else {
            out.push_str(
                "\n# Added by bunny install: prebuilt packages from Gentoo when they exist.\n\
                 FEATURES=\"getbinpkg binpkg-request-signature\"\n",
            );
        }
        if let Some(flags) = &self.cflags {
            for var in ["CFLAGS", "CXXFLAGS", "FCFLAGS", "FFLAGS"] {
                out.push_str(&format!("{var}=\"{flags}\"\n"));
            }
        }
        if self.compile {
            out.push_str("FEATURES=\"-getbinpkg\"\n");
        }
        out.push_str(&format!("ACCEPT_LICENSE=\"{}\"\n", self.accept_license));
        out
    }
}

/// What the command line already answered.
#[derive(Debug, Default, Clone, Copy)]
pub struct Given {
    pub licences: Option<Licences>,
    pub compile_all: bool,
    /// `--yes`: anything not given takes its recommended answer, without
    /// asking.
    pub recommended: bool,
}

/// Asks what `given` doesn't answer.
pub fn ask(given: Given, ask: &mut dyn FnMut(&str) -> Result<String>) -> Result<Software> {
    let licences = match given.licences {
        Some(l) => l,
        None if given.recommended => Licences::default(),
        None => {
            println!(
                "\nWhich software may be installed?\n  \
                 1  Free software only. Some Wi-Fi cards and graphics won't work\n     \
                 without firmware.\n  \
                 2  Free software and firmware. Recommended: what most hardware\n     \
                 needs to work.\n  \
                 3  Everything, including programs like NVIDIA's driver, Steam\n     \
                 and Spotify.\n\
                 Changing it later is one line in bunny.toml ([system] licenses)."
            );
            choose(
                ask,
                "Licences [2]: ",
                &[Licences::Free, Licences::Firmware, Licences::All],
                1,
            )?
        }
    };
    let build = if given.compile_all {
        Build::CompileAll
    } else if given.recommended {
        Build::default()
    } else {
        println!(
            "\nHow should programs be installed?\n  \
             1  Download ready-made programs. Recommended: minutes.\n  \
             2  Compile everything on this computer: hours, tuned to its CPU.\n\
             Switching later is one line in this computer's settings ([build])."
        );
        choose(
            ask,
            "Programs [1]: ",
            &[Build::Prebuilt, Build::CompileAll],
            0,
        )?
    };
    Ok(Software { licences, build })
}

/// A numbered choice; Enter takes `default` (an index). Asks again on
/// anything else.
fn choose<T: Copy>(
    ask: &mut dyn FnMut(&str) -> Result<String>,
    question: &str,
    options: &[T],
    default: usize,
) -> Result<T> {
    loop {
        let answer = ask(question)?;
        let answer = answer.trim();
        if answer.is_empty() {
            return Ok(options[default]);
        }
        match answer.parse::<usize>() {
            Ok(n) if (1..=options.len()).contains(&n) => return Ok(options[n - 1]),
            _ => println!(
                "Type a number from 1 to {}, or press Enter for {}.",
                options.len(),
                default + 1
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answers(list: &[&str]) -> impl FnMut(&str) -> Result<String> {
        let mut v: Vec<String> = list.iter().rev().map(|s| s.to_string()).collect();
        move |_| Ok(v.pop().expect("asked more questions than expected"))
    }

    #[test]
    fn enter_takes_the_recommended_answers() {
        let s = ask(Given::default(), &mut answers(&["", ""])).unwrap();
        assert_eq!(s, Software::default());
        assert_eq!(s.licences, Licences::Firmware);
        assert_eq!(s.build, Build::Prebuilt);
    }

    #[test]
    fn numbers_choose_and_nonsense_is_asked_again() {
        let s = ask(Given::default(), &mut answers(&["9", "free", "1", "2"])).unwrap();
        assert_eq!(s.licences, Licences::Free);
        assert_eq!(s.build, Build::CompileAll);
    }

    #[test]
    fn given_answers_are_never_asked() {
        let given = Given {
            licences: Some(Licences::All),
            compile_all: true,
            recommended: false,
        };
        let s = ask(given, &mut answers(&[])).unwrap();
        assert_eq!(s.licences, Licences::All);
        assert_eq!(s.build, Build::CompileAll);
        let rec = Given {
            recommended: true,
            ..Given::default()
        };
        assert_eq!(ask(rec, &mut answers(&[])).unwrap(), Software::default());
    }

    #[test]
    fn make_conf_follows_both_answers() {
        let default = Software::default().applied().make_conf();
        assert!(default.contains("FEATURES=\"getbinpkg binpkg-request-signature\""));
        assert!(default.contains("ACCEPT_LICENSE=\"-* @FREE @BINARY-REDISTRIBUTABLE\""));
        let compile = Software {
            licences: Licences::All,
            build: Build::CompileAll,
        }
        .applied()
        .make_conf();
        assert!(compile.contains("CFLAGS=\"-march=native -O2 -pipe\""));
        assert!(compile.contains("FEATURES=\"-getbinpkg\""));
        assert!(!compile.contains("FEATURES=\"getbinpkg"));
        assert!(compile.contains("ACCEPT_LICENSE=\"*\""));
    }

    #[test]
    fn compiling_everything_includes_the_kernel_and_free_only_drops_firmware() {
        let s = Software {
            licences: Licences::Free,
            build: Build::CompileAll,
        };
        assert_eq!(s.kernel(), "sys-kernel/gentoo-kernel");
        assert!(!s.firmware());
        assert_eq!(Software::default().kernel(), "sys-kernel/gentoo-kernel-bin");
        assert!(Software::default().firmware());
    }

    #[test]
    fn your_own_config_is_followed_from_the_first_package() {
        let cfg = crate::config::Config::parse(
            "packages = [\"sys-kernel/gentoo-kernel\"]\n\
             [system]\nlicenses = [\"@FREE\", \"Spotify\"]\n\
             [build]\ncflags = \"-march=znver4 -O2 -pipe\"\nfeatures = [\"parallel-fetch\"]\n",
        )
        .unwrap();
        let a = from_config(&cfg);
        assert_eq!(a.accept_license, "-* @FREE Spotify");
        assert!(a.compile);
        assert_eq!(a.kernel, "sys-kernel/gentoo-kernel");
        assert_eq!(a.host_build, None);
        let conf = a.make_conf();
        assert!(conf.contains("CFLAGS=\"-march=znver4 -O2 -pipe\""));
        assert!(conf.contains("FEATURES=\"-getbinpkg\""));

        // A plain config: prebuilt, the ready-made kernel, firmware.
        let plain = from_config(&crate::config::Config::parse("packages = []\n").unwrap());
        assert_eq!(plain, Software::default().applied());
    }

    #[test]
    fn host_build_only_when_compiling() {
        assert_eq!(Software::default().host_build(), None);
        let s = Software {
            build: Build::CompileAll,
            ..Software::default()
        };
        let text = s.host_build().unwrap();
        assert!(text.contains("[build]"));
        assert!(text.contains("cflags = \"-march=native -O2 -pipe\""));
        assert!(text.contains("features = [\"binpkg-request-signature\"]"));
    }
}
