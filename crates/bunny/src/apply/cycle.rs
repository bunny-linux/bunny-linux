//! Breaking a circle of packages that need each other to be built.
//!
//! On a fresh system the prebuilt glib can be a revision behind Gentoo's
//! tree, so emerge plans to compile glib, which needs docutils, which needs
//! pillow, which needs harfbuzz, which needs glib: "circular dependencies",
//! and the switch stops (the G16 install, November 2026). Installing
//! Gentoo's prebuilt copies of the packages in the circle first
//! (`emerge --oneshot --usepkgonly`) breaks it, and emerge's plan then goes
//! through. bunny asks first, does that, and asks emerge again.

use anyhow::Result;

use super::{cmd, Options, Runner};

/// The packages in emerge's "circular dependencies" message that it planned
/// to compile (`ebuild scheduled for merge`), as `category/name`, in the
/// order of the circle.
pub fn compiled_in_cycle(output: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut inside = false;
    for line in output.lines() {
        if line.contains("circular dependencies:") {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("* ") {
            break;
        }
        // (dev-libs/glib-2.84.4:2/2::gentoo, ebuild scheduled for merge) depends on
        let Some(rest) = trimmed.strip_prefix('(') else {
            continue;
        };
        let Some((atom, kind)) = rest.split_once(", ") else {
            continue;
        };
        if !kind.starts_with("ebuild scheduled") {
            continue;
        }
        let name = crate::explain::base_name(atom);
        if !name.is_empty() && !found.contains(&name) {
            found.push(name);
        }
    }
    found
}

/// The circle as one line: `glib → docutils → pillow → harfbuzz → glib`.
pub fn describe(names: &[String]) -> String {
    let short = |n: &String| n.rsplit('/').next().unwrap_or(n).to_string();
    let mut parts: Vec<String> = names.iter().map(short).collect();
    if let Some(first) = parts.first().cloned() {
        parts.push(first);
    }
    parts.join(" → ")
}

/// Offers to install the prebuilt copies of `names`, and does it. Returns
/// whether at least one was installed (then asking emerge again is worth
/// it). Asks first unless `--yes`.
pub fn break_cycle(names: &[String], runner: &mut dyn Runner, opts: &Options) -> Result<bool> {
    println!(
        "{}",
        crate::progress::say(&format!(
            "\n· emerge planned to compile packages that need each other to be built: {}. \
             Gentoo's prebuilt copies of them break that circle. bunny can install those \
             first (one at a time, only ones that are prebuilt), then ask emerge again.",
            describe(names)
        ))
    );
    if !opts.yes && !(opts.confirm)("Install the prebuilt copies first?", true)? {
        return Ok(false);
    }
    let mut any = false;
    for name in names {
        let install = cmd(&[
            "emerge",
            "--oneshot",
            "--usepkgonly",
            "--color=n",
            "--ask=n",
            "--quiet",
            name,
        ]);
        let mut progress = crate::progress::Ticker::new();
        progress.step(&format!("Installing the prebuilt {name}…"), None, None);
        let (ok, _) = runner.run_quiet(&install, &mut |_| {})?;
        progress.finish();
        if ok {
            any = true;
            println!("  ✓ {name} (prebuilt)");
        } else {
            println!("  · {name}: no prebuilt copy that fits, left to emerge");
        }
    }
    Ok(any)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const CYCLE: &str = "\
Calculating dependencies... done!

 * Error: circular dependencies:

(dev-libs/glib-2.84.4:2/2::gentoo, ebuild scheduled for merge) depends on
 (dev-python/docutils-0.22:0/0::gentoo, ebuild scheduled for merge) (buildtime)
  (dev-python/pillow-11.3.0:0/0::gentoo, ebuild scheduled for merge) (buildtime_slot_op)
   (media-libs/harfbuzz-11.4.5:0/7.0.0::gentoo, binary scheduled for merge) (buildtime)
    (dev-libs/glib-2.84.4:2/2::gentoo, ebuild scheduled for merge) (buildtime_slot_op)

It might be possible to break this cycle
by applying the following change:
- dev-python/pillow-11.3.0 (Change USE: -truetype)

 * Note that circular dependencies can often be avoided by temporarily
 * disabling USE flags that trigger optional dependencies.
";

    #[test]
    fn finds_the_packages_to_compile_in_the_circle() {
        assert_eq!(
            compiled_in_cycle(CYCLE),
            ["dev-libs/glib", "dev-python/docutils", "dev-python/pillow"]
        );
        assert_eq!(
            describe(&compiled_in_cycle(CYCLE)),
            "glib → docutils → pillow → glib"
        );
        assert!(compiled_in_cycle("emerge: there are no ebuilds to satisfy \"x\".").is_empty());
    }
}
