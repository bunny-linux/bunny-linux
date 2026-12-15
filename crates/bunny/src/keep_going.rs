//! `bunny update` keeps going when one package fails (emerge's
//! `--keep-going`): everything else is updated, and bunny says which
//! packages were held back and why.
//!
//! emerge ends such a run with a list (Portage's `Scheduler.py`):
//!
//! ```text
//!  * The following package has failed to build, install, or execute postinst:
//!  *
//!  *  (media-libs/foo-1.2:0/0::gentoo, ebuild scheduled for merge), Log file:
//!  *   '/var/tmp/portage/media-libs/foo-1.2/temp/build.log'
//!  *  (app-misc/bar-2.0:0/0::gentoo, ebuild scheduled for merge)
//!  *
//! ```
//!
//! A package that needed a failed one is in the list too, without a log,
//! and earlier emerge said why it was left out:
//!
//! ```text
//!  * emerge --keep-going: app-misc/bar-2.0 dropped because it requires
//!  * >=media-libs/foo-1.2
//! ```

use crate::explain;

/// A package emerge didn't install in a `--keep-going` run.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeldBack {
    /// `category/name`
    pub name: String,
    /// The version that wasn't installed.
    pub version: String,
    /// Why, in plain words.
    pub why: String,
    /// Its build log, when it failed itself.
    pub log: Option<String>,
}

/// The packages emerge's `--keep-going` summary lists, with why each one
/// was held back. Empty when emerge didn't print the summary (it stopped
/// for another reason: then it isn't a "kept going" run).
pub fn held_back(output: &str) -> Vec<HeldBack> {
    let output = explain::strip_ansi(output);
    let lines: Vec<&str> = output.lines().map(body).collect();
    // The heading, wrapped at 72 characters, so it usually takes two lines.
    let Some(heading) = lines
        .iter()
        .rposition(|l| l.starts_with("The following") && l.contains("failed to build"))
    else {
        return Vec::new();
    };
    let Some(start) =
        (heading..lines.len().min(heading + 2)).find(|&i| lines[i].ends_with("postinst:"))
    else {
        return Vec::new();
    };
    let requires = dropped(&lines);
    let mut found: Vec<HeldBack> = Vec::new();
    let mut entries = lines[start + 1..].iter().skip_while(|l| l.is_empty());
    while let Some(line) = entries.next() {
        let Some(rest) = line.strip_prefix('(') else {
            break;
        };
        // "media-libs/foo-1.2:0/0::gentoo, ebuild scheduled for merge), Log file:"
        let Some(atom) = rest.split([':', ',']).next() else {
            continue;
        };
        let (name, version) = crate::emerge::split_cpv(atom);
        let log = if line.ends_with("Log file:") {
            entries
                .next()
                .map(|l| l.trim().trim_matches('\'').to_string())
                .filter(|p| p.starts_with('/'))
        } else {
            None
        };
        let why = if let Some(needs) = requires.iter().find(|(n, _)| *n == name) {
            format!("it needs {}, which couldn't be installed", needs.1)
        } else if log.is_some() || line.contains("postinst failed") {
            explain::what_went_wrong(phase(&lines, &name).as_deref())
        } else {
            "it isn't available any more (masked or removed)".to_string()
        };
        if !found.iter().any(|h| h.name == name) {
            found.push(HeldBack {
                name,
                version,
                why,
                log,
            });
        }
    }
    found
}

/// A line without emerge's ` * ` in front.
fn body(line: &str) -> &str {
    let line = line.trim();
    match line.strip_prefix('*') {
        Some(rest) => rest.trim(),
        None => line,
    }
}

/// "emerge --keep-going: app-misc/bar-2.0 dropped because it requires …",
/// possibly over several lines: (`app-misc/bar`, what it requires).
fn dropped(lines: &[&str]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("emerge --keep-going:") else {
            continue;
        };
        let mut text = rest.trim().to_string();
        for more in &lines[i + 1..] {
            if more.is_empty()
                || more.starts_with("emerge --keep-going:")
                || more.starts_with(">>>")
                || more.starts_with("Messages for package")
            {
                break;
            }
            text.push(' ');
            text.push_str(more);
        }
        let Some((cpv, needs)) = text.split_once(" dropped because it requires ") else {
            continue;
        };
        let (name, _) = crate::emerge::split_cpv(cpv.split_whitespace().next().unwrap_or(cpv));
        if !found.iter().any(|(n, _): &(String, String)| *n == name) {
            found.push((name, needs.trim().to_string()));
        }
    }
    found
}

/// The step a package failed in, from "ERROR: cat/pkg-1.0::gentoo failed
/// (compile phase):".
fn phase(lines: &[&str], name: &str) -> Option<String> {
    lines.iter().find_map(|l| {
        let rest = l.split("ERROR: ").nth(1)?;
        let atom = rest.split_whitespace().next()?;
        (explain::base_name(atom) == name)
            .then(|| rest.split(" failed (").nth(1)?.split(' ').next())
            .flatten()
            .map(str::to_string)
    })
}

/// What `bunny update` says about them, after its summary.
pub fn render(held: &[HeldBack]) -> String {
    let mut out = format!(
        "⚠ {} held back; everything else is updated:\n",
        crate::words::count(held.len(), "package was", "packages were")
    );
    for h in held {
        out.push_str(&format!(
            "    {} {}: not installed, because {}.\n",
            h.name, h.version, h.why
        ));
        if let Some(log) = &h.log {
            out.push_str(&format!(
                "      Why, in the last lines of its log: tail -n 40 {log}\n"
            ));
        }
    }
    out.push_str(
        "  They stay at the versions you had, and bunny.lock records those.\n  \
         Often a newer version fixes it: run `bunny update` again in a few days.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEPT_GOING: &str = "\
>>> Completed (1 of 3) app-misc/tmux-3.5a::gentoo
 * ERROR: media-libs/foo-1.2::gentoo failed (compile phase):
 *   emake failed
>>> Failed to emerge media-libs/foo-1.2, Log file:
>>>  '/var/tmp/portage/media-libs/foo-1.2/temp/build.log'
 * emerge --keep-going: app-misc/bar-2.0 dropped because it requires
 * >=media-libs/foo-1.2
 * Messages for package app-misc/bar-2.0:
 * emerge --keep-going: app-misc/bar-2.0 dropped because it requires
 * >=media-libs/foo-1.2
 *
 * The following 2 packages have failed to build, install, or execute
 * postinst:
 *
 *  (media-libs/foo-1.2:0/0::gentoo, ebuild scheduled for merge), Log file:
 *   '/var/tmp/portage/media-libs/foo-1.2/temp/build.log'
 *  (app-misc/bar-2.0:0/0::gentoo, ebuild scheduled for merge)
 *
";

    #[test]
    fn reads_the_failed_and_the_dropped() {
        // emerge wraps its heading at 72 characters.
        let joined = KEPT_GOING.replace("execute\n * postinst:", "execute postinst:");
        let held = held_back(&joined);
        assert_eq!(
            held,
            vec![
                HeldBack {
                    name: "media-libs/foo".into(),
                    version: "1.2".into(),
                    why: "compiling it went wrong".into(),
                    log: Some("/var/tmp/portage/media-libs/foo-1.2/temp/build.log".into()),
                },
                HeldBack {
                    name: "app-misc/bar".into(),
                    version: "2.0".into(),
                    why: "it needs >=media-libs/foo-1.2, which couldn't be installed".into(),
                    log: None,
                },
            ]
        );
    }

    #[test]
    fn reads_a_heading_wrapped_over_two_lines() {
        let held = held_back(KEPT_GOING);
        assert_eq!(held.len(), 2, "{held:?}");
    }

    #[test]
    fn a_prebuilt_package_loses_its_build_number() {
        let out = " * The following package has failed to build, install, or execute postinst:\n\
                   *\n\
                   *  (app-editors/vim-9.2.1202-6:0/0::gentoo, binary scheduled for merge) \
                   (postinst failed), Log file:\n\
                   *   '/var/tmp/portage/app-editors/vim-9.2.1202/temp/build.log'\n\
                   *\n";
        let held = held_back(out);
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].name, "app-editors/vim");
        assert_eq!(held[0].version, "9.2.1202");
        assert_eq!(held[0].why, "the reason is in its log");
    }

    #[test]
    fn no_summary_means_not_a_kept_going_run() {
        assert!(held_back(">>> Failed to emerge a/b-1, Log file:\n").is_empty());
        assert!(held_back("").is_empty());
    }

    #[test]
    fn says_what_was_held_back_and_what_to_do() {
        let text = render(&held_back(KEPT_GOING));
        assert!(
            text.starts_with("⚠ 2 packages were held back; everything else is updated:\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "    media-libs/foo 1.2: not installed, because compiling it went wrong.\n      \
                 Why, in the last lines of its log: tail -n 40 \
                 /var/tmp/portage/media-libs/foo-1.2/temp/build.log\n"
            ),
            "{text}"
        );
        assert!(text.contains("app-misc/bar 2.0: not installed, because it needs"));
        assert!(text.contains("run `bunny update` again"));
    }
}
