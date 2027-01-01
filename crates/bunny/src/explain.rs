//! `bunny explain`: turn emerge's messages into plain English with a fix.
//!
//! Each recogniser looks for one kind of message. Unknown messages produce
//! nothing, and the caller says so honestly instead of guessing.

use std::fmt::Write as _;

use crate::import::strip_version;

mod needs_systemd;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Severity {
    /// emerge stopped because of this.
    Problem,
    /// Something risky emerge suggested, or something to watch out for.
    Warning,
    /// Good to know, nothing is wrong.
    Info,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Explanation {
    pub severity: Severity,
    /// One sentence: what happened.
    pub title: String,
    /// Extra lines: why, or what's involved.
    pub details: Vec<String>,
    /// What to do about it.
    pub fix: Option<String>,
}

impl Explanation {
    fn new(severity: Severity, title: impl Into<String>) -> Self {
        Self {
            severity,
            title: title.into(),
            details: Vec::new(),
            fix: None,
        }
    }

    fn detail(mut self, line: impl Into<String>) -> Self {
        self.details.push(line.into());
        self
    }

    fn fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = Some(fix.into());
        self
    }

    pub fn render(&self) -> String {
        let icon = match self.severity {
            Severity::Problem => "✗",
            Severity::Warning => "⚠",
            Severity::Info => "ℹ",
        };
        let mut out = format!("{icon} {}\n", self.title);
        for line in &self.details {
            let _ = writeln!(out, "  {line}");
        }
        if let Some(fix) = &self.fix {
            // Nothing is wrong with an info item, so it gets a tip, not a fix.
            let label = match self.severity {
                Severity::Info => "Tip:",
                _ => "Fix:",
            };
            let mut lines = fix.lines();
            if let Some(first) = lines.next() {
                let _ = writeln!(out, "  {label} {first}");
            }
            for line in lines {
                let _ = writeln!(out, "       {line}");
            }
        }
        out
    }
}

/// Explains everything bunny recognises in `output`, most important first.
/// The start of the explanation for emerge's "remove obsolete packages"
/// reminder (left out of switch tips, since bunny just did that).
pub const DEPCLEAN_REMINDER: &str = "emerge reminds you to remove unused packages";

pub fn explain(output: &str) -> Vec<Explanation> {
    finish(recognise(output).into_iter().map(|(_, e)| e).collect())
}

/// Which recogniser an explanation came from. The first three are the kinds
/// bunny's Portage helper also reports as data.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Use,
    Keywords,
    Masked,
    Systemd,
    Other,
}

/// Whether emerge stopped because something would bring in systemd. No USE
/// flag or testing version bunny could add changes that.
pub fn needs_systemd(output: &str) -> bool {
    recognise(output)
        .iter()
        .any(|(kind, _)| *kind == Kind::Systemd)
}

/// Everything recognised in emerge's text, with the kind of each.
fn recognise(output: &str) -> Vec<(Kind, Explanation)> {
    // Color codes are invisible on screen but break reading the text.
    let output = strip_ansi(output);
    let lines: Vec<&str> = output.lines().map(str::trim_end).collect();
    // The cause of everything else in the message, so it's said alone.
    let systemd = needs_systemd::explain(&lines);
    if !systemd.is_empty() {
        return systemd.into_iter().map(|e| (Kind::Systemd, e)).collect();
    }
    let mut found = Vec::new();
    let mut add = |kind, list: Vec<Explanation>| found.extend(list.into_iter().map(|e| (kind, e)));
    add(Kind::Use, use_changes(&lines));
    add(Kind::Keywords, keyword_changes(&lines));
    add(Kind::Masked, masked(&lines));
    add(Kind::Other, license_changes(&lines));
    add(Kind::Other, no_such_package(&lines));
    add(Kind::Other, skipped_world_entries(&lines));
    add(Kind::Other, slot_conflicts(&lines));
    add(Kind::Other, blockers(&lines));
    add(Kind::Other, circular(&lines));
    add(Kind::Other, disk_full(&lines));
    add(Kind::Other, fetch_failures(&lines));
    add(Kind::Other, failed_packages(&lines));
    add(Kind::Other, portage_crash(&lines));
    add(Kind::Other, config_updates(&lines));
    add(Kind::Other, notices(&lines));
    found
}

/// Explains a refused plan: the problems bunny's Portage helper reported as
/// data, plus anything else recognised in emerge's text. For each kind the
/// helper reported, its data replaces the text (which stays the fallback for
/// kinds it didn't report). One exception: when emerge's text says its own
/// USE suggestion breaks a package's rules, the text's explanation of that
/// is kept, since the helper doesn't report those rules yet.
pub fn explain_with_problems(
    output: &str,
    problems: &[crate::helper::Problem],
) -> Vec<Explanation> {
    let text = recognise(output);
    let mut data = from_problems(problems);
    if text.iter().any(|(kind, _)| *kind == Kind::Systemd) {
        data.clear();
    }
    if text
        .iter()
        .any(|(kind, e)| *kind == Kind::Use && is_rules_conflict(e))
    {
        data.retain(|(kind, _)| *kind != Kind::Use);
    }
    let covered: Vec<Kind> = data.iter().map(|(kind, _)| *kind).collect();
    let mut found: Vec<Explanation> = data.into_iter().map(|(_, e)| e).collect();
    found.extend(
        text.into_iter()
            .filter(|(kind, _)| !covered.contains(kind))
            .map(|(_, e)| e),
    );
    finish(found)
}

/// Explanations built from the helper's data.
fn from_problems(problems: &[crate::helper::Problem]) -> Vec<(Kind, Explanation)> {
    use crate::helper::Problem;
    let chain =
        |by: &[String]| -> Vec<String> { by.iter().map(|n| short(n).to_string()).collect() };
    problems
        .iter()
        .map(|p| match p {
            Problem::Keywords {
                name,
                version,
                keyword,
                required_by,
            } => {
                let e = if version.contains("9999") || keyword == "**" {
                    live_version(
                        name,
                        &format!("={name}-{version} {keyword}"),
                        &chain(required_by),
                        false,
                    )
                } else {
                    testing_version(name, keyword, &chain(required_by))
                };
                (Kind::Keywords, e)
            }
            Problem::Masked {
                name,
                file: Some(file),
                atom,
                required_by,
                ..
            } if file.ends_with(&format!("/{}", crate::lock_hold::PIN_FILE_NAME)) => (
                Kind::Masked,
                held_by_lock(
                    name,
                    atom.as_deref()
                        .and_then(crate::lock_hold::slot_of)
                        .as_deref(),
                    required_by.first().map(String::as_str),
                ),
            ),
            Problem::Masked {
                name,
                reasons,
                comment,
                required_by,
                ..
            } => {
                let keyword = reasons
                    .iter()
                    .find_map(|r| r.strip_suffix(" keyword").filter(|k| k.starts_with('~')));
                let e = if reasons.iter().any(|r| r == "package.mask") {
                    masked_on_purpose(name, comment.as_deref())
                } else if let Some(keyword) = keyword {
                    testing_version(name, keyword, &chain(required_by))
                } else if reasons.iter().any(|r| r == "missing keyword") {
                    not_for_this_computer(name)
                } else {
                    Explanation::new(
                        Severity::Problem,
                        format!(
                            "{} can't be installed: Gentoo marks it as masked ({}).",
                            short(name),
                            reasons.join(", ")
                        ),
                    )
                    .fix("run the same bunny command with --verbose to see emerge's full message.")
                };
                (Kind::Masked, e)
            }
            Problem::Use {
                name,
                changes,
                required_by,
                ..
            } => {
                let flags = changes
                    .iter()
                    .map(|(flag, on)| {
                        if *on {
                            flag.clone()
                        } else {
                            format!("-{flag}")
                        }
                    })
                    .collect();
                (
                    Kind::Use,
                    use_change(name, flags, required_by.first().cloned()),
                )
            }
        })
        .collect()
}

/// Most important first, each once.
fn finish(mut found: Vec<Explanation>) -> Vec<Explanation> {
    found.sort_by_key(|e| match e.severity {
        Severity::Problem => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    });
    // emerge repeats some notices (news at the start and the end), so show
    // each explanation once.
    let mut seen = std::collections::HashSet::new();
    found.retain(|e| seen.insert(e.title.clone()));
    found
}

/// The start of the note for an update emerge skipped for now.
pub const SKIPPED_UPDATE: &str = "emerge left out an update of ";

/// Folds two or more "emerge left out an update" notes into one line, so
/// they don't drown the message that matters (a failed download followed
/// by twelve of them, each with the same tip). The full list stays in
/// emerge's log, which `bunny explain` reads; `log` is its path.
pub fn fold_skipped(found: Vec<Explanation>, log: Option<&std::path::Path>) -> Vec<Explanation> {
    let is_skipped = |e: &Explanation| e.title.starts_with(SKIPPED_UPDATE);
    let names: Vec<String> = found
        .iter()
        .filter(|e| is_skipped(e))
        .filter_map(|e| {
            let rest = e.title.strip_prefix(SKIPPED_UPDATE)?;
            Some(rest.split(" for now").next()?.to_string())
        })
        .collect();
    if names.len() < 2 {
        return found;
    }
    let shown = match names.len() {
        2 => format!("{} and {}", names[0], names[1]),
        3 => format!("{}, {} and {}", names[0], names[1], names[2]),
        n => format!(
            "{}, {}, {} and {} more",
            names[0],
            names[1],
            names[2],
            n - 3
        ),
    };
    let fix = match log {
        Some(log) => format!(
            "nothing to do; they usually come in with a later `bunny update`.\n\
             To see each one: bunny explain {}",
            log.display()
        ),
        None => "nothing to do; they usually come in with a later `bunny update`.".to_string(),
    };
    let folded = Explanation::new(
        Severity::Info,
        format!("emerge left out {} updates for now ({shown}).", names.len()),
    )
    .fix(fix);
    let mut out = Vec::with_capacity(found.len());
    let mut placed = false;
    for e in found {
        if is_skipped(&e) {
            if !placed {
                out.push(folded.clone());
                placed = true;
            }
        } else {
            out.push(e);
        }
    }
    out
}

/// Removes terminal color codes (`ESC [ ... letter`) from captured output.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                // Parameters, then one final letter.
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// `>=net-libs/gnutls-3.8.13:0/30::gentoo[ssl]` → `net-libs/gnutls`
pub fn base_name(atom: &str) -> String {
    let atom = atom.trim().trim_matches('"');
    let atom = atom.trim_start_matches(['<', '>', '=', '~', '!']);
    let atom = atom.split("::").next().unwrap_or(atom);
    let atom = atom.split('[').next().unwrap_or(atom);
    let atom = atom.split(':').next().unwrap_or(atom);
    let atom = atom.trim_end_matches('*');
    let name = strip_version(atom).unwrap_or(atom);
    // A prebuilt package can have a build number after its version
    // ("foo-9-r2-2"), and only that was cut. Names never end in a version.
    strip_version(name).unwrap_or(name).to_string()
}

/// `net-libs/gnutls` → `gnutls`
fn short(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// The bunny.toml snippet that sets these USE flags.
fn use_snippet(package: &str, flags: &[String]) -> String {
    let quoted: Vec<String> = flags.iter().map(|f| format!("\"{f}\"")).collect();
    format!(
        "add this to your bunny.toml, then run {} again:\n\
         [pkg.\"{package}\"]\n\
         use = [{}]",
        crate::words::again(),
        quoted.join(", ")
    )
}

fn use_change(package: &str, flags: Vec<String>, needed_by: Option<String>) -> Explanation {
    let on: Vec<&str> = flags
        .iter()
        .filter(|f| !f.starts_with('-'))
        .map(String::as_str)
        .collect();
    let off: Vec<&str> = flags.iter().filter_map(|f| f.strip_prefix('-')).collect();
    let who = needed_by
        .map(|n| short(&n).to_string())
        .unwrap_or_else(|| "Something you're installing".to_string());
    let mut what = Vec::new();
    if !on.is_empty() {
        what.push(format!("these features turned on: {}", on.join(", ")));
    }
    if !off.is_empty() {
        what.push(format!("these features turned off: {}", off.join(", ")));
    }
    Explanation::new(
        Severity::Problem,
        format!(
            "{who} needs {} built with {}.",
            short(package),
            what.join(" and ")
        ),
    )
    .detail(format!(
        "This only rebuilds {}; nothing else changes.",
        short(package)
    ))
    .fix(use_snippet(package, &flags))
}

/// Both forms: emerge's "USE changes are necessary" list, and the
/// "(Change USE: +a +b)" line.
fn use_changes(lines: &[&str]) -> Vec<Explanation> {
    let mut found = Vec::new();

    // Form 1: "- net-libs/gnutls-3.8.13::gentoo (Change USE: +pkcs11 +tools)"
    let form1_start = found.len();
    let mut form1_conflict = None;
    for (i, line) in lines.iter().enumerate() {
        let Some(start) = line.find("(Change USE:") else {
            continue;
        };
        let atom = line
            .trim_start_matches(['-', ' '])
            .split_whitespace()
            .next();
        let Some(atom) = atom else { continue };
        let inside = &line[start + "(Change USE:".len()..];
        // "(Change USE: -X, this change violates use flag constraints defined
        // by …: '<rules>')": emerge's own suggestion breaks the rules.
        if let Some(at) = inside.find("this change violates") {
            let (suggested, rest) = inside.split_at(at);
            let flags = suggested
                .split_whitespace()
                .map(|f| f.trim_end_matches(',').trim_start_matches('+').to_string())
                .filter(|f| !f.is_empty())
                .collect();
            let rule = match (rest.find('\''), rest.rfind('\'')) {
                (Some(a), Some(b)) if b > a => &rest[a + 1..b],
                _ => "",
            };
            form1_conflict = Some(flag_rules_conflict(&base_name(atom), flags, rule));
            continue;
        }
        let inside = inside.trim_end().trim_end_matches(')');
        let flags = inside
            .split_whitespace()
            .map(|f| f.trim_start_matches('+').to_string())
            .collect();
        let needed_by = lines[i..]
            .iter()
            .find_map(|l| l.split("(dependency required by \"").nth(1))
            .map(|rest| base_name(rest.split('"').next().unwrap_or(rest)));
        found.push(use_change(&base_name(atom), flags, needed_by));
    }
    if let Some(c) = form1_conflict {
        let others = found.drain(form1_start..).collect();
        found.push(fold_attempt(c, others));
    }

    // Form 2: the list after "The following USE changes are necessary".
    for block in blocks_after(lines, "The following USE changes are necessary") {
        let mut needed_by = None;
        // If emerge's suggestion breaks a package's rules, the other changes
        // in the same suggestion are part of an attempt that doesn't work.
        let start = found.len();
        let mut conflict = None;
        for line in block {
            if let Some(rest) = line.strip_prefix("# required by ") {
                needed_by.get_or_insert_with(|| {
                    base_name(rest.split_whitespace().next().unwrap_or(rest))
                });
                continue;
            }
            let mut words = line.split_whitespace();
            let Some(atom) = words.next() else { continue };
            if !atom.contains('/') {
                continue;
            }
            // emerge's own suggestion breaks the package's rules: it couldn't
            // find a working set of flags at all.
            if let Some(at) = line.find("this change violates") {
                let (suggested, rest) = line.split_at(at);
                let flags = suggested
                    .split_whitespace()
                    .skip(1)
                    .map(|f| f.trim_end_matches(',').to_string())
                    .filter(|f| !f.is_empty())
                    .collect();
                let rule = rest
                    .split_once('\'')
                    .map(|(_, r)| r.trim_end().trim_end_matches('\''))
                    .unwrap_or("");
                conflict = Some(flag_rules_conflict(&base_name(atom), flags, rule));
                needed_by.take();
                continue;
            }
            let flags = words.map(String::from).collect();
            found.push(use_change(&base_name(atom), flags, needed_by.take()));
        }
        if let Some(c) = conflict {
            let others = found.drain(start..).collect();
            found.push(fold_attempt(c, others));
        }
    }
    // emerge often prints the same suggestion in both forms. If any of them
    // broke a package's rules, every other suggestion is part of an attempt
    // that doesn't work: fold them all into the first conflict, once each.
    if let Some(first) = found.iter().position(is_rules_conflict) {
        let mut conflict = found.remove(first);
        let mut others = Vec::new();
        found.retain(|e| {
            if is_rules_conflict(e) {
                return true;
            }
            others.push(e.title.clone());
            false
        });
        let mentioned = conflict.details.join("\n");
        others.retain(|t| !mentioned.contains(t.trim_end_matches('.')));
        others.dedup();
        if !others.is_empty() {
            conflict = fold_attempt(
                conflict,
                others
                    .into_iter()
                    .map(|t| Explanation::new(Severity::Problem, t))
                    .collect(),
            );
        }
        found.insert(0, conflict);
    }
    found
}

fn is_rules_conflict(e: &Explanation) -> bool {
    e.title
        .starts_with("emerge couldn't find a set of features")
}

/// The other changes emerge suggested alongside a broken one belong to the
/// same attempt that doesn't work: mention them inside the conflict rather
/// than offering each as a fix.
fn fold_attempt(mut conflict: Explanation, others: Vec<Explanation>) -> Explanation {
    let titles: Vec<String> = others
        .iter()
        .map(|e| e.title.trim_end_matches('.').to_string())
        .collect();
    if !titles.is_empty() {
        conflict = conflict.detail(format!(
            "emerge also suggested this as part of the same attempt; skip it too: {}.",
            titles.join("; ")
        ));
    }
    conflict
}

/// emerge couldn't find USE flags that satisfy a package's rules
/// (REQUIRED_USE): its suggested change breaks them.
fn flag_rules_conflict(package: &str, suggested: Vec<String>, rule: &str) -> Explanation {
    let name = short(package);
    let describe = |f: &String| match f.strip_prefix('-') {
        Some(off) => format!("turning {off} off"),
        None => format!("turning {f} on"),
    };
    let suggestion: Vec<String> = suggested.iter().map(describe).collect();
    let mut e = Explanation::new(
        Severity::Problem,
        format!("emerge couldn't find a set of features that works for {name}."),
    );
    if !suggestion.is_empty() {
        e = e.detail(format!(
            "Its suggested fix ({}) breaks {name}'s own rules, so don't use it.",
            suggestion.join(", ")
        ));
    }
    let rules = required_use_rules(rule);
    if !rules.is_empty() {
        e = e.detail(format!("{name}'s rules:"));
        for r in rules {
            e = e.detail(format!("  • {r}"));
        }
    }
    let display = ["X", "wayland"]
        .iter()
        .all(|f| rule.split_whitespace().any(|t| t == *f));
    let fix = if display {
        format!(
            "{name} needs a way to show things on screen, and nothing is turned on.\n\
             On a desktop, turn on the one you use (wayland or X), for example:\n\
             [pkg.\"{package}\"]\n\
             use = [\"wayland\"]\n\
             Then run the same bunny command again. If another package then needs the\n\
             same flag, bunny will say so."
        )
    } else {
        format!(
            "turn on features that meet the rules above in [pkg.\"{package}\"], then run the\n\
             same bunny command again."
        )
    };
    e.fix(fix)
}

/// Gentoo's REQUIRED_USE syntax in words, one rule per line:
/// `any-of ( X wayland )` → "at least one of: X, wayland",
/// `egl? ( any-of ( X drm ) )` → "if egl is on: at least one of: X, drm".
fn required_use_rules(rule: &str) -> Vec<String> {
    let tokens: Vec<&str> = rule.split_whitespace().collect();
    let mut pos = 0;
    let mut rules = Vec::new();
    while pos < tokens.len() {
        match required_use_item(&tokens, &mut pos) {
            Some(text) => rules.push(text),
            None => break,
        }
    }
    rules
}

fn required_use_item(tokens: &[&str], pos: &mut usize) -> Option<String> {
    let token = *tokens.get(*pos)?;
    *pos += 1;
    let group = |tokens: &[&str], pos: &mut usize| -> Option<Vec<String>> {
        if tokens.get(*pos) != Some(&"(") {
            return None;
        }
        *pos += 1;
        let mut items = Vec::new();
        while tokens.get(*pos).is_some_and(|t| *t != ")") {
            items.push(required_use_item(tokens, pos)?);
        }
        *pos += 1; // ")"
        Some(items)
    };
    let quantified = |word: &str, tokens: &[&str], pos: &mut usize| {
        group(tokens, pos).map(|items| format!("{word}: {}", items.join(", ")))
    };
    match token {
        "||" | "any-of" => quantified("at least one of", tokens, pos),
        "^^" | "exactly-one-of" => quantified("exactly one of", tokens, pos),
        "??" | "at-most-one-of" => quantified("at most one of", tokens, pos),
        "(" => {
            *pos -= 1;
            group(tokens, pos).map(|items| format!("all of: {}", items.join(", ")))
        }
        t if t.ends_with('?') => {
            let flag = t.trim_end_matches('?');
            let condition = match flag.strip_prefix('!') {
                Some(off) => format!("if {off} is off"),
                None => format!("if {flag} is on"),
            };
            let items = group(tokens, pos)?;
            Some(format!("{condition}: {}", items.join("; ")))
        }
        t => Some(match t.strip_prefix('!') {
            Some(off) => format!("{off} off"),
            None => t.to_string(),
        }),
    }
}

/// Lines after a heading, up to the next blank line (skipping emerge's
/// "(see ... man page)" note).
fn blocks_after<'a>(lines: &[&'a str], heading: &str) -> Vec<Vec<&'a str>> {
    let mut blocks = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if !line.contains(heading) {
            continue;
        }
        let block = lines[i + 1..]
            .iter()
            .map(|l| l.trim())
            .skip_while(|l| l.starts_with("(see "))
            .take_while(|l| !l.is_empty())
            .collect();
        blocks.push(block);
    }
    blocks
}

fn keyword_changes(lines: &[&str]) -> Vec<Explanation> {
    let mut found = Vec::new();
    let written = lines
        .iter()
        .any(|l| l.contains("Autounmask changes successfully written"));
    for block in blocks_after(lines, "The following keyword changes are necessary") {
        let mut chain: Vec<String> = block
            .iter()
            .filter_map(|l| l.strip_prefix("# required by "))
            .map(|r| r.split_whitespace().next().unwrap_or(r))
            .filter(|r| r.contains('/'))
            .map(|r| short(&base_name(r)).to_string())
            .collect();
        chain.dedup();
        for line in block.iter().filter(|l| !l.starts_with('#')) {
            let mut words = line.split_whitespace();
            let (Some(atom), keyword) = (words.next(), words.next().unwrap_or("")) else {
                continue;
            };
            let package = base_name(atom);
            let live = atom.contains("9999") || keyword == "**";
            if live {
                found.push(live_version(&package, line, &chain, written));
            } else {
                found.push(testing_version(&package, keyword, &chain));
            }
        }
    }
    found
}

/// emerge's "The following license changes are necessary": a licence that
/// isn't accepted by default (Spotify's, say). bunny never accepts one
/// without asking, so the fix is a line in bunny.toml.
fn license_changes(lines: &[&str]) -> Vec<Explanation> {
    let mut found = Vec::new();
    for block in blocks_after(lines, "The following license changes are necessary") {
        for line in block
            .iter()
            .filter(|l| !l.starts_with('#') && !l.trim_start().starts_with('('))
        {
            let mut words = line.split_whitespace();
            let Some(atom) = words.next().filter(|a| a.contains('/')) else {
                continue;
            };
            let names: Vec<&str> = words
                .filter(|n| crate::config::is_licence_name(n))
                .collect();
            if names.is_empty() {
                continue;
            }
            found.push(licence_needed(&base_name(atom), &names));
        }
    }
    found
}

/// A licence that isn't accepted by default, and how to accept it.
fn licence_needed(package: &str, names: &[&str]) -> Explanation {
    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    Explanation::new(
        Severity::Problem,
        format!(
            "{} has a licence that isn't accepted by default ({}).",
            short(package),
            names.join(" ")
        ),
    )
    .detail("Usually that means it isn't free software, or it can't be shared freely.")
    .detail(format!(
        "The terms are in /var/db/repos/gentoo/licenses/{} (or the same folder in its repository).",
        names[0]
    ))
    .fix(format!(
        "if you agree to them, add this to bunny.toml, then run the command again:\n\
         [pkg.\"{package}\"]\n\
         license = [{}]",
        quoted.join(", ")
    ))
}

/// "It's needed because of: a → b."
fn because(chain: &[String]) -> Option<String> {
    (!chain.is_empty()).then(|| format!("It's needed because of: {}.", chain.join(" → ")))
}

/// emerge wants a live (`9999`) or any-keyword (`**`) version: risky.
/// `line` is emerge's suggestion; `written`: emerge saved it in `._cfg` files.
fn live_version(package: &str, line: &str, chain: &[String], written: bool) -> Explanation {
    let mut e = Explanation::new(
        Severity::Warning,
        format!(
            "emerge wants to use the live development version of {} ({line}).",
            short(package)
        ),
    )
    .detail("That's unreleased code built straight from the developers' git repository,")
    .detail("not a tested release. Don't accept this.");
    if let Some(because) = because(chain) {
        e = e.detail(because);
    }
    let mut fix = String::from(
        "run the command again with --autounmask=n to see the real problem,\n\
         and paste that into `bunny explain`.",
    );
    if written {
        let a = crate::security::admin();
        fix.push_str(&format!(
            "\nemerge saved this suggestion in waiting files. Delete them, don't accept them:\n\
             {a} find /etc/portage -name '._cfg*' -exec grep -l '9999' {{}} + | xargs -r {a} rm -v",
        ));
    }
    e.fix(fix)
}

/// Only a testing version would do. An empty `keyword` means `~amd64`.
fn testing_version(package: &str, keyword: &str, chain: &[String]) -> Explanation {
    let title = if keyword.is_empty() {
        format!(
            "{} is only available as a testing version right now.",
            short(package)
        )
    } else {
        format!(
            "{} is only available as a testing version ({keyword}) right now.",
            short(package)
        )
    };
    let mut e = Explanation::new(Severity::Problem, title).detail(
        "Testing versions work for most people but haven't been declared stable by Gentoo yet.",
    );
    if let Some(because) = because(chain) {
        e = e.detail(because);
    }
    let keyword = if keyword.is_empty() {
        "~amd64"
    } else {
        keyword
    };
    e.fix(format!(
        "to allow testing versions of it, add this to bunny.toml, then run\n\
         the command again:\n\
         [pkg.\"{package}\"]\n\
         keywords = [\"{keyword}\"]"
    ))
}

/// No version has a keyword for this kind of computer.
fn not_for_this_computer(package: &str) -> Explanation {
    Explanation::new(
        Severity::Problem,
        format!(
            "{} isn't available for your kind of computer (CPU architecture).",
            short(package)
        ),
    )
}

/// Masked by bunny's own pins: bunny.lock keeps every package at the version
/// installed, and this needs a newer one (or a newer slot).
fn held_by_lock(package: &str, slot: Option<&str>, needed_by: Option<&str>) -> Explanation {
    let wanted = match slot {
        Some(slot) => format!("{} {slot}", short(package)),
        None => format!("a newer {}", short(package)),
    };
    let title = match needed_by {
        Some(needer) => format!(
            "bunny.lock is holding back {wanted}, which {} needs.",
            short(needer)
        ),
        None => format!("bunny.lock is holding back {wanted}."),
    };
    Explanation::new(Severity::Problem, title)
        .detail("bunny.lock keeps every package at the version you have. Anything newer counts as")
        .detail("an update, and updates wait for `bunny update`. This isn't Gentoo blocking it.")
        .fix(
            "run the same bunny command without --yes: it offers to keep the version you have\n\
             (a USE flag that picks it, written to bunny.toml) or to let the newer one in for\n\
             that switch only. Or update everything on purpose: `bunny update`.",
        )
}

/// In Gentoo's package.mask, with its comment when there is one.
fn masked_on_purpose(package: &str, comment: Option<&str>) -> Explanation {
    let mut e = Explanation::new(
        Severity::Problem,
        format!(
            "Gentoo has blocked {} on purpose (it's \"masked\").",
            short(package)
        ),
    );
    if let Some(comment) = comment.filter(|c| !c.is_empty()) {
        e = e.detail(format!("Gentoo's reason: {comment}"));
    }
    e.fix(format!(
        "it's usually best not to use it. Remove {package} from your bunny.toml,\n\
         or look for a replacement."
    ))
}

fn masked(lines: &[&str]) -> Vec<Explanation> {
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("!!! All ebuilds that could satisfy \"") else {
            continue;
        };
        let atom = rest.split('"').next().unwrap_or(rest);
        let package = base_name(atom);
        let following = &lines[i + 1..];
        // bunny's own pins, not Gentoo's mask: a newer version than
        // bunny.lock allows. The switch asks what to do about it.
        let block = following.iter().take_while(|l| {
            !l.starts_with("For more information") && !l.starts_with("!!! All ebuilds")
        });
        if block.clone().any(|l| crate::lock_hold::is_pin_file_line(l)) {
            let needed_by = block.clone().find_map(|l| {
                let quoted = l.trim().strip_prefix("(dependency required by \"")?;
                let atom = quoted.split('"').next()?;
                (!atom.starts_with('@')).then(|| base_name(atom))
            });
            found.push(held_by_lock(
                &package,
                crate::lock_hold::slot_of(atom).as_deref(),
                needed_by.as_deref(),
            ));
            continue;
        }
        // One line per version, and they can differ: a live `-9999` version
        // usually has no keyword at all, the releases may be testing
        // versions, blocked on purpose, or need a licence. Explain the
        // easiest way in: the version with the fewest obstacles (the newest
        // one first when they tie), skipping versions with no keyword for
        // this computer unless every version is like that. Then say what
        // stands in its way, the deliberate block first (a keyword or a
        // licence wouldn't get past it).
        let versions: Vec<Obstacles> = following
            .iter()
            // The version lines ("- cat/pkg-1.0::repo (masked by: …)") run
            // until "For more information", with a licence's notes and
            // blank lines between them.
            .take_while(|l| {
                !l.starts_with("For more information") && !l.starts_with("!!! All ebuilds")
            })
            .filter(|l| l.trim_start().starts_with("- "))
            .filter_map(|l| l.split("(masked by: ").nth(1))
            // Only the closing one: "license(s))" ends in two.
            .map(|r| Obstacles::read(r.trim_end().strip_suffix(')').unwrap_or(r)))
            .collect();
        let usable: Vec<&Obstacles> = versions.iter().filter(|o| !o.no_keyword).collect();
        let easiest = usable
            .iter()
            .copied()
            .min_by_key(|o| o.count())
            .or_else(|| versions.first());
        // Gentoo's comment explaining the mask: the "# " lines after the
        // package.mask file name, minus the first (author and date).
        let comment: Vec<String> = following
            .iter()
            .skip_while(|l| !l.ends_with("package.mask:"))
            .skip(2)
            .take_while(|l| l.starts_with('#'))
            .map(|l| l.trim_start_matches('#').trim().to_string())
            .collect();

        let Some(o) = easiest else {
            found.push(masked_on_purpose(&package, Some(&comment.join(" "))));
            continue;
        };
        if o.mask {
            found.push(masked_on_purpose(&package, Some(&comment.join(" "))));
            continue;
        }
        if !o.licences.is_empty() {
            let names: Vec<&str> = o.licences.iter().map(String::as_str).collect();
            found.push(licence_needed(&package, &names));
        }
        if let Some(keyword) = &o.keyword {
            // Same words as the helper's data gives, so the two agree.
            found.push(testing_version(&package, keyword, &[]));
        }
        if o.licences.is_empty() && o.keyword.is_none() {
            found.push(not_for_this_computer(&package));
        }
        continue;
    }
    found
}

/// What stands in one version's way, from emerge's "(masked by: …)".
struct Obstacles {
    /// `package.mask`: blocked on purpose (Gentoo's, or your own file).
    mask: bool,
    /// A testing keyword it needs (`~amd64`).
    keyword: Option<String>,
    /// No keyword for this computer at all (a live `-9999` version, or
    /// another architecture's package).
    no_keyword: bool,
    /// Licences to accept: `|| ( ) name license(s)`.
    licences: Vec<String>,
}

impl Obstacles {
    fn read(reason: &str) -> Obstacles {
        let mut o = Obstacles {
            mask: false,
            keyword: None,
            no_keyword: false,
            licences: Vec::new(),
        };
        for part in reason.split(',').map(str::trim) {
            if part == "package.mask" {
                o.mask = true;
            } else if part == "missing keyword" {
                o.no_keyword = true;
            } else if let Some(names) = part.strip_suffix("license(s)") {
                o.licences = names
                    .split_whitespace()
                    .filter(|n| crate::config::is_licence_name(n))
                    .map(str::to_string)
                    .collect();
            } else if let Some(kw) = part.strip_suffix(" keyword").filter(|k| k.starts_with('~')) {
                o.keyword = Some(kw.to_string());
            }
        }
        o
    }

    fn count(&self) -> usize {
        usize::from(self.mask)
            + usize::from(self.keyword.is_some())
            + usize::from(!self.licences.is_empty())
            + usize::from(self.no_keyword)
    }
}

/// "there are no ebuilds to satisfy" (but not the "built with USE flags"
/// variant, which is a USE change): usually a typo or a removed package.
fn no_such_package(lines: &[&str]) -> Vec<Explanation> {
    lines
        .iter()
        .filter_map(|l| l.split("there are no ebuilds to satisfy \"").nth(1))
        .map(|rest| base_name(rest.split('"').next().unwrap_or(rest)))
        .map(|package| {
            Explanation::new(
                Severity::Problem,
                format!("There's no package called {package}."),
            )
            .detail("It may be a typo, or the package was renamed or removed from Gentoo.")
            .fix(format!(
                "check the name at https://packages.gentoo.org and fix it in your bunny.toml\n\
                 (look for \"{}\").",
                short(&package)
            ))
        })
        .collect()
}

/// "Ebuilds for the following packages are either all masked or don't
/// exist": emerge skips them and carries on, so this is easy to miss.
fn skipped_world_entries(lines: &[&str]) -> Vec<Explanation> {
    let Some(i) = lines
        .iter()
        .position(|l| l.contains("masked or don't exist:"))
    else {
        return Vec::new();
    };
    let packages: Vec<String> = lines[i + 1..]
        .iter()
        .map(|l| l.trim())
        .take_while(|l| !l.is_empty() && !l.starts_with("!!!"))
        .flat_map(|l| l.split_whitespace())
        .filter(|w| w.contains('/'))
        .map(String::from)
        .collect();
    if packages.is_empty() {
        return Vec::new();
    }
    vec![Explanation::new(
        Severity::Warning,
        format!(
            "emerge skipped {} because it couldn't find {}.",
            packages.join(", "),
            if packages.len() == 1 { "it" } else { "them" }
        ),
    )
    .detail("Everything else was handled normally.")
    .detail("Usually it's a typo, or the package was renamed, removed or blocked by Gentoo.")
    .fix("check the name at https://packages.gentoo.org and fix it in your bunny.toml.")]
}

/// One package in a slot conflict: a version emerge has in mind, what kind
/// it is, and who wants it.
struct Contender {
    version: String,
    kind: &'static str,
    wanted_by: Vec<(String, String, &'static str)>,
}

/// `(cat/pkg-1.0-1:0/0::gentoo, binary scheduled for merge)` → the
/// package, its version (without a prebuilt package's build number) and
/// what kind it is.
fn read_entry(text: &str) -> Option<(String, String, &'static str)> {
    let inside = text.trim().trim_start_matches('(');
    let (cpv, rest) = inside.split_once(", ")?;
    let kind = if rest.starts_with("binary") {
        "prebuilt"
    } else if rest.starts_with("installed") {
        "installed"
    } else {
        "to compile"
    };
    let cpv = cpv.split("::").next().unwrap_or(cpv);
    let cpv = cpv.split(':').next().unwrap_or(cpv);
    // A prebuilt package's build number: `-1` after the version.
    let cpv = if kind == "prebuilt" {
        match cpv.rsplit_once('-') {
            Some((head, n)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => head,
            _ => cpv,
        }
    } else {
        cpv
    };
    let name = base_name(cpv);
    let version = cpv
        .strip_prefix(&name)
        .map(|v| v.trim_start_matches('-'))
        .filter(|v| !v.is_empty())
        .unwrap_or(cpv)
        .to_string();
    Some((name, version, kind))
}

/// Slot conflicts: emerge wants two versions of one package at once
/// ("Multiple package instances within a single package slot", or a
/// "skipped due to a dependency conflict" warning). Each package's block
/// is its own explanation: which versions, of what kind, and who wants
/// each. When a prebuilt package wants an older version than another
/// prebuilt one brings, that's Gentoo's prebuilt packages being built at
/// different times, and it says so.
fn slot_conflicts(lines: &[&str]) -> Vec<Explanation> {
    let mut found = Vec::new();
    let Some(start) = lines.iter().position(|l| {
        l.contains("Multiple package instances within a single package slot")
            || l.contains("have been skipped due to a dependency conflict")
    }) else {
        return found;
    };
    let skipped = lines[start].contains("skipped");
    // Blocks: `cat/pkg:slot` at the start of a line, then its entries.
    let mut i = start + 1;
    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("!!!") && i > start + 2
            || line.starts_with("It may be possible")
            || line.starts_with("NOTE:")
        {
            break;
        }
        let is_block = !line.starts_with(' ')
            && line.contains('/')
            && line.contains(':')
            && !line.contains(' ');
        if !is_block {
            i += 1;
            continue;
        }
        let package = base_name(line);
        let mut contenders: Vec<Contender> = Vec::new();
        // "pulled in by": the lines below want this version. "conflicts
        // with": they want another one.
        let mut against = false;
        i += 1;
        while i < lines.len() && (lines[i].is_empty() || lines[i].starts_with(' ')) {
            let l = lines[i].trim();
            if l.starts_with('(') {
                against = l.ends_with("conflicts with");
                if let Some((_, version, kind)) = read_entry(l) {
                    contenders.push(Contender {
                        version,
                        kind,
                        wanted_by: Vec::new(),
                    });
                }
            } else if let Some((wanted, rest)) = l.split_once(" required by (") {
                if let Some((who, version, kind)) = read_entry(rest) {
                    // `conflicts with` lists who wants another version than
                    // the one above: that's a contender of its own.
                    let asked = wanted
                        .trim_start_matches(|c: char| !c.is_ascii_alphanumeric())
                        .split('[')
                        .next()
                        .unwrap_or(wanted);
                    let asked = asked
                        .split(':')
                        .next()
                        .unwrap_or(asked)
                        .strip_prefix(&package)
                        .map(|v| v.trim_start_matches('-').trim_end_matches('*').to_string())
                        .unwrap_or_default();
                    let pinned = against
                        && !matches!(contenders.last(),
                            Some(c) if asked.is_empty() || c.version.starts_with(&asked));
                    if pinned {
                        contenders.push(Contender {
                            version: if asked.is_empty() {
                                "another version".into()
                            } else {
                                asked
                            },
                            kind: "",
                            wanted_by: Vec::new(),
                        });
                    }
                    if let Some(c) = contenders.last_mut() {
                        c.wanted_by.push((who, version, kind));
                    }
                }
            }
            i += 1;
        }
        if contenders.len() < 2 {
            continue;
        }
        let title = if skipped {
            format!(
                "{SKIPPED_UPDATE}{} for now (two versions are wanted).",
                short(&package)
            )
        } else {
            format!(
                "Two packages need different, incompatible versions of {}.",
                short(&package)
            )
        };
        let mut e = Explanation::new(
            // A skipped update is only a note: emerge carries on without it.
            if skipped {
                Severity::Info
            } else {
                Severity::Problem
            },
            title,
        );
        for c in &contenders {
            let kind = if c.kind.is_empty() {
                String::new()
            } else {
                format!(" ({})", c.kind)
            };
            let who: Vec<String> = c
                .wanted_by
                .iter()
                .map(|(w, v, k)| format!("{} {v} ({k})", short(w)))
                .collect();
            if who.is_empty() {
                e = e.detail(format!("• {} {}{kind}", short(&package), c.version));
            } else {
                e = e.detail(format!(
                    "• {} {}{kind}, wanted by {}",
                    short(&package),
                    c.version,
                    who.join(", ")
                ));
            }
        }
        // A prebuilt package pinned to an older version: Gentoo's prebuilt
        // packages were built at different times.
        let stale: Option<&(String, String, &str)> = contenders
            .iter()
            .skip(1)
            .flat_map(|c| &c.wanted_by)
            .find(|(_, _, k)| *k == "prebuilt");
        let fix = if skipped {
            // Never suggest compiling something just to get a skipped
            // update: that can pull in a lot (mesa_clc needs a whole LLVM).
            "nothing to do. emerge carries on without this update, and it\n\
             usually comes in by itself with a later `bunny update`, once\n\
             Gentoo's prebuilt packages catch up. Don't compile anything to\n\
             get it sooner."
                .to_string()
        } else if let Some((who, _, _)) = stale {
            format!(
                "Gentoo's prebuilt packages were built at slightly different\n\
                 times, so the prebuilt {} still expects the other {}.\n\
                 Usually `bunny update` fixes it within a few days. To fix it now,\n\
                 compile {} instead of downloading it:\n\
                 [pkg.\"{who}\"]\n\
                 prebuilt = false",
                short(who),
                short(&package),
                short(who),
            )
        } else {
            let names: Vec<String> = contenders
                .iter()
                .flat_map(|c| &c.wanted_by)
                .map(|(w, _, _)| short(w).to_string())
                .collect();
            match names.as_slice() {
                [a, b, ..] => format!(
                    "one of them is usually outdated. Update or remove {b} (or {a}),\n\
                     then run {} again.",
                    crate::words::again()
                ),
                _ => "update or remove whichever of them is outdated, then try again.".into(),
            }
        };
        found.push(e.fix(fix));
    }
    found
}

/// "circular dependencies": packages emerge would compile that need each
/// other to be built. (A switch first offers to install their prebuilt
/// copies, which usually breaks it; this is what's left when that didn't.)
fn circular(lines: &[&str]) -> Vec<Explanation> {
    let names = crate::apply::cycle_names(&lines.join("\n"));
    if names.is_empty() {
        return Vec::new();
    }
    let short: Vec<&str> = names.iter().map(|n| short(n)).collect();
    let mut circle = short.join(" → ");
    if let Some(first) = short.first() {
        circle.push_str(&format!(" → {first}"));
    }
    vec![Explanation::new(
        Severity::Problem,
        "Some packages need each other to be built, so emerge can't pick an order.",
    )
    .detail(format!("The circle: {circle}"))
    .fix(
        "it usually comes from adding several big things at once (a desktop and\n\
         Steam's 32-bit libraries). Add them in two steps: take the newest ones\n\
         out of your config, switch, then add them back and switch again.\n\
         Or install the prebuilt copy of one of them first, e.g.\n\
             emerge --oneshot --usepkgonly "
            .to_string()
            + names.first().map(String::as_str).unwrap_or(""),
    )]
}

fn blockers(lines: &[&str]) -> Vec<Explanation> {
    let mut found = Vec::new();
    for line in lines {
        if !line.starts_with("[blocks") {
            continue;
        }
        // [blocks B      ] app-misc/a ("app-misc/a" is soft blocking app-shells/b-4.1.2)
        let Some(inside) = line.split_once('(').map(|(_, r)| r) else {
            continue;
        };
        let words: Vec<&str> = inside.trim_end_matches(')').split_whitespace().collect();
        let (Some(blocker), Some(blocked)) = (words.first(), words.last()) else {
            continue;
        };
        let (blocker, blocked) = (base_name(blocker), base_name(blocked));
        found.push(
            Explanation::new(
                Severity::Problem,
                format!(
                    "{} and {} can't be installed at the same time.",
                    short(&blocked),
                    short(&blocker)
                ),
            )
            .fix(format!(
                "pick one. To keep {}, remove {blocker} from your bunny.toml and run `bunny switch`.",
                short(&blocked)
            )),
        );
    }
    found
}

/// The packages whose download failed: the ones emerge says "Fetch failed
/// for", and failed packages ("Failed to emerge") whose file is in a
/// "Couldn't download" line. emerge's quiet output sometimes shows only
/// the download part of the log, without the "Fetch failed" line (the G16).
fn download_failed_packages(lines: &[&str]) -> Vec<String> {
    let files = download_failed_files(lines);
    let mut found: Vec<String> = Vec::new();
    let named = lines
        .iter()
        .filter_map(|l| l.split("Fetch failed for '").nth(1))
        .map(|rest| base_name(rest.split('\'').next().unwrap_or(rest)));
    let failed = failure_logs(&lines.join("\n"))
        .into_iter()
        .map(|f| base_name(&f.package))
        .filter(|p| {
            files
                .iter()
                .any(|f| f.starts_with(&format!("{}-", short(p))))
        });
    for package in named.chain(failed) {
        if !found.contains(&package) {
            found.push(package);
        }
    }
    found
}

/// The files that couldn't be downloaded ("!!! Couldn't download 'x'").
fn download_failed_files<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let mut files: Vec<&str> = Vec::new();
    for file in lines
        .iter()
        .filter_map(|l| l.split("Couldn't download '").nth(1))
        .filter_map(|rest| rest.split('\'').next())
    {
        if !files.contains(&file) {
            files.push(file);
        }
    }
    files
}

/// The disk filled up while emerge was downloading or building.
fn disk_full(lines: &[&str]) -> Vec<Explanation> {
    if !lines.iter().any(|l| l.contains("No space left on device")) {
        return Vec::new();
    }
    vec![Explanation::new(
        Severity::Problem,
        "The disk filled up while emerge was working.",
    )
    .detail("emerge stopped there. Packages it had already finished stay installed;")
    .detail("the one it was on wasn't.")
    .detail("If this was a switch or an update, bunny took a snapshot first, so")
    .detail("`bunny rollback` takes you back to how it was before.")
    .fix(
        "free some space (`bunny clean --keep 3` removes all but the newest\n\
             3 generations; more ways in the Guide: Free up space), then run\n\
             the switch again: it picks up where this stopped.",
    )]
}

fn fetch_failures(lines: &[&str]) -> Vec<Explanation> {
    let files = download_failed_files(lines);
    // Whether a server said the file isn't there (404).
    let not_found = lines
        .iter()
        .any(|l| l.contains("ERROR 404") || l.contains("404 Not Found"));
    let mut packages: Vec<Option<String>> = download_failed_packages(lines)
        .into_iter()
        .map(Some)
        .collect();
    if packages.is_empty() && !files.is_empty() {
        // A download failed, but nothing says for which package.
        packages.push(None);
    }
    packages
        .into_iter()
        .map(|package| {
            let (title, name) = match &package {
                Some(p) => (
                    format!("Couldn't download the source code for {}.", short(p)),
                    short(p).to_string(),
                ),
                None => ("Couldn't download a package's source code.".to_string(), "it".to_string()),
            };
            let mut e = Explanation::new(Severity::Problem, title);
            let own: Vec<&&str> = files
                .iter()
                .filter(|f| package.as_ref().is_none_or(|p| f.starts_with(&format!("{}-", short(p)))))
                .collect();
            for file in if own.is_empty() { files.iter().collect() } else { own } {
                e = e.detail(format!("The file: {file}"));
            }
            if not_found {
                e.detail("The server said the file isn't there (404): it was moved or removed,")
                    .detail("so the package's recipe points at an old address.")
                    .fix(format!(
                        "this isn't your connection. Remove {name} from your\n\
                         config for now, and add it back in a few days, once its\n\
                         repository is fixed."
                    ))
            } else if no_dns(lines) {
                e.detail("This computer couldn't look up the download servers' addresses (DNS),")
                    .detail("so it never reached them. The servers are probably fine.")
                    .fix(DNS_FIX)
            } else {
                e.detail("Either the internet connection dropped or the download server is down.")
                    .fix("check your connection and run the command again. If it keeps failing,\nthe server may be down; try again later.")
            }
        })
        .collect()
}

/// A package emerge couldn't build or install: "Failed to emerge
/// cat/pkg-1.0, Log file:" and the log's path on the next line. With
/// emerge's quiet output that's all the screen shows; the reason is in
/// the log (see `failure_logs`). Packages whose download failure is
/// already explained are left out.
fn failed_packages(lines: &[&str]) -> Vec<Explanation> {
    let fetch_failed = download_failed_packages(lines);
    let phase = |package: &str| {
        lines.iter().find_map(|l| {
            let rest = l.split("ERROR: ").nth(1)?;
            (base_name(rest.split_whitespace().next()?) == package)
                .then(|| rest.split(" failed (").nth(1)?.split(' ').next())
                .flatten()
        })
    };
    let mut found = Vec::new();
    let mut seen = Vec::new();
    for log in failure_logs(&lines.join("\n")) {
        let package = base_name(&log.package);
        if fetch_failed.contains(&package) || seen.contains(&package) {
            continue;
        }
        seen.push(package.clone());
        if package.starts_with("sys-libs/glibc")
            && lines
                .iter()
                .any(|l| l.contains("Downgrading glibc is not supported"))
        {
            found.push(glibc_cant_go_back());
            continue;
        }
        let what = what_went_wrong(phase(&package));
        let mut e = Explanation::new(
            Severity::Problem,
            format!("{} couldn't be installed ({what}).", short(&package)),
        );
        if let Some(path) = &log.path {
            e = e.detail(format!("Its log: {path}"));
        }
        let fix = match &log.path {
            Some(path) => format!(
                "the last lines of the log usually say why:\n    tail -n 40 {path}\n\
                 Often a newer version fixes it: try again after `bunny update`\n\
                 in a few days, or remove {} from your config for now.",
                short(&package)
            ),
            None => format!(
                "run the same command with --verbose to see why. Often a newer\n\
                 version fixes it, or remove {} from your config for now.",
                short(&package)
            ),
        };
        found.push(e.fix(fix));
    }
    found
}

/// glibc's own refusal to go back to an older version. bunny never asks for
/// that (`apply/keep_glibc.rs`), so this is for plain emerge.
fn glibc_cant_go_back() -> Explanation {
    Explanation::new(
        Severity::Problem,
        "glibc can't go back to an older version, so emerge stopped.".to_string(),
    )
    .detail("glibc is the library nearly every program needs. The one you have is newer")
    .detail("than the one in your package list, usually because the list is a day behind.")
    .detail("Your system is fine: the glibc you have stays.")
    .fix("run `bunny update` tomorrow. It gets a newer package list.")
}

/// A failed package's step in plain words, from emerge's "ERROR: cat/pkg-1.0
/// failed (compile phase)".
pub fn what_went_wrong(phase: Option<&str>) -> String {
    match phase {
        Some("compile") => "compiling it went wrong".to_string(),
        Some("configure") => "getting it ready to compile went wrong".to_string(),
        Some("install") | Some("preinst") | Some("postinst") => {
            "installing it went wrong".to_string()
        }
        Some(p) => format!("its {p} step went wrong"),
        None => "the reason is in its log".to_string(),
    }
}

/// Explains a failed emerge, with the end of each failed package's log
/// (under `root`). With emerge's quiet output the screen only says "Failed
/// to emerge …, Log file: …"; why (a download that failed, the step that
/// broke) is in the log.
pub fn explain_with_logs(root: &std::path::Path, output: &str) -> Vec<Explanation> {
    let mut text = output.to_string();
    for log in failure_logs(output) {
        let Some(path) = log.path else { continue };
        let Ok(bytes) = std::fs::read(root.join(path.trim_start_matches('/'))) else {
            continue;
        };
        let log_text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = log_text.lines().collect();
        text.push('\n');
        text.push_str(&lines[lines.len().saturating_sub(200)..].join("\n"));
    }
    explain(&text)
}

/// A package emerge says it failed on, with its log file.
#[derive(Debug, Clone, PartialEq)]
pub struct FailureLog {
    /// `category/name-version`
    pub package: String,
    pub path: Option<String>,
}

/// The packages emerge failed on ("Failed to emerge …" or "Failed to
/// install …"), and their logs. bunny reads the end of each log to
/// explain what emerge's quiet output leaves out.
pub fn failure_logs(output: &str) -> Vec<FailureLog> {
    let output = strip_ansi(output);
    let lines: Vec<&str> = output.lines().map(str::trim_end).collect();
    let mut found: Vec<FailureLog> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(rest) = line
            .split("Failed to emerge ")
            .nth(1)
            .or_else(|| line.split("Failed to install ").nth(1))
        else {
            continue;
        };
        let package = rest
            .split([',', ' '])
            .next()
            .unwrap_or(rest)
            .trim()
            .to_string();
        if !package.contains('/') {
            continue;
        }
        // The path is on the next line, or a few lines on: emerge's
        // "Jobs: …" status line can come in between.
        let path = line
            .ends_with("Log file:")
            .then(|| {
                lines[i + 1..].iter().take(4).find_map(|l| {
                    let p = l.trim().trim_start_matches(">>>").trim();
                    p.starts_with("'/")
                        .then(|| p.trim_matches('\'').to_string())
                })
            })
            .flatten();
        if !found.iter().any(|f| f.package == package) {
            found.push(FailureLog { package, path });
        }
    }
    found
}

/// emerge (Portage, which is written in Python) crashed with a Python
/// error: a "Traceback" and an error line. That's a problem inside
/// Portage, not in the config, and usually goes away when run again
/// (most often a download that went wrong). The error line that matters
/// is the last one, after the last traceback.
fn portage_crash(lines: &[&str]) -> Vec<Explanation> {
    let Some(last_tb) = lines
        .iter()
        .rposition(|l| l.starts_with("Traceback (most recent call last):"))
    else {
        return Vec::new();
    };
    // The error: the first line after the traceback that isn't part of it
    // (its lines are indented: `  File "…"` and the code below each).
    let error = lines[last_tb + 1..]
        .iter()
        .find(|l| !l.is_empty() && !l.starts_with(' '))
        .map(|l| l.trim().to_string());
    let downloading = lines.iter().any(|l| {
        l.contains("Fetching ")
            || l.contains("BinpkgFetcher")
            || l.contains("urlopen")
            || l.contains("URLError")
            || l.contains("Connection")
    });
    let mut e = Explanation::new(
        Severity::Problem,
        "emerge itself crashed: an error inside Portage, not in your config.",
    );
    if downloading && no_dns(lines) {
        e = e
            .detail("It happened while downloading: this computer couldn't look up the")
            .detail("server's address (DNS), so it never reached it.");
    } else if downloading {
        e = e
            .detail("It happened while downloading packages, so it's most likely the connection")
            .detail("or Gentoo's download server having a moment.");
    }
    if let Some(error) = error {
        e = e.detail(format!("Portage's error: {error}"));
    }
    if downloading && no_dns(lines) {
        return vec![e.fix(DNS_FIX)];
    }
    vec![e.fix(
        "run the same bunny command again: it usually works the second time,\n\
         and anything already installed stays installed. If it keeps happening,\n\
         please report it with emerge's full message.",
    )]
}

/// Whether a download failed because no address could be looked up
/// ("Temporary failure in name resolution" and its wget/curl wordings),
/// rather than a server not answering.
fn no_dns(lines: &[&str]) -> bool {
    lines.iter().any(|l| {
        l.contains("Temporary failure in name resolution")
            || l.contains("unable to resolve host address")
            || l.contains("Could not resolve host")
            || l.contains("Name or service not known")
    })
}

const DNS_FIX: &str = "check that names work: ping -c 1 gentoo.org\n\
     If that fails too, the usual causes are another big download (a Steam\n\
     update) filling the connection or a Pi-hole's lookup limit, the DNS\n\
     server being down, or Tailscale's MagicDNS. Then run the command again.";

fn config_updates(lines: &[&str]) -> Vec<Explanation> {
    let written = lines
        .iter()
        .any(|l| l.contains("Autounmask changes successfully written"));
    lines
        .iter()
        .filter_map(|l| l.split("IMPORTANT: ").nth(1))
        .filter(|rest| rest.contains("config files in") || rest.starts_with("config file '"))
        .map(|rest| {
            // "3 config files in '/etc' need updating." or, for one,
            // "config file '/etc/default/grub' needs updating."
            let n = if rest.starts_with("config file '") {
                "1"
            } else {
                rest.split_whitespace().next().unwrap_or("Some")
            };
            if written {
                Explanation::new(
                    Severity::Warning,
                    format!("emerge saved its suggested changes in {n} waiting config files."),
                )
                .detail("They do nothing until you accept them with dispatch-conf or etc-update.")
                .fix("read the warnings above before accepting anything.")
            } else {
                Explanation::new(
                    Severity::Info,
                    if n == "1" {
                        "1 config file has a new version waiting to be merged.".to_string()
                    } else {
                        format!("{n} config files have new versions waiting to be merged.")
                    },
                )
                .fix(format!(
                    "run `{} dispatch-conf` to review them.",
                    crate::security::admin()
                ))
            }
        })
        .collect()
}

fn notices(lines: &[&str]) -> Vec<Explanation> {
    let mut found = Vec::new();
    for line in lines {
        if let Some(rest) = line.split("IMPORTANT: ").nth(1) {
            if rest.contains("news items need reading") {
                let n = rest.split_whitespace().next().unwrap_or("Some");
                let explanation = if n == "1" {
                    Explanation::new(
                        Severity::Info,
                        "Gentoo has 1 announcement you haven't read.".to_string(),
                    )
                    .detail("It's about a change that might need your attention. It may not apply to you.")
                    .fix("run `eselect news read` to read it.")
                } else {
                    Explanation::new(
                        Severity::Info,
                        format!("Gentoo has {n} announcements you haven't read."),
                    )
                    .detail("They're about changes that might need your attention. Most won't apply to you.")
                    .fix("run `eselect news read` to read them.")
                };
                found.push(explanation);
            }
        }
        if line.contains("An update to Portage is available") {
            found.push(
                Explanation::new(
                    Severity::Info,
                    "A new version of Portage (the tool that installs packages) is available.",
                )
                .detail("Gentoo recommends updating it on its own, before anything else.")
                .fix("run `bunny update`: it updates Portage first, then everything else."),
            );
        }
        if line.contains("it is important to remove obsolete packages with") {
            found.push(Explanation::new(
                Severity::Info,
                format!("{DEPCLEAN_REMINDER}. bunny does that for you during `bunny switch`."),
            ));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every version blocked on purpose: masked, even though some are
    /// also testing versions (the canary's staged mask, December 16).
    #[test]
    fn masked_everywhere_beats_testing() {
        let out = "\
!!! All ebuilds that could satisfy \"app-misc/tmux\" have been masked.
!!! One of the following masked packages is required to complete your request:
- app-misc/tmux-9999::gentoo (masked by: package.mask, missing keyword)
- app-misc/tmux-3.8a::gentoo (masked by: package.mask, ~amd64 keyword)
- app-misc/tmux-3.8::gentoo (masked by: package.mask)

For more information, see the MASKED PACKAGES section in the emerge
";
        let found = explain(out);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].render().contains("masked"),
            "{}",
            found[0].render()
        );
        assert!(
            !found[0].render().contains("testing"),
            "{}",
            found[0].render()
        );
    }

    /// A licence, written emerge's newer way ("|| ( ) name license(s)"),
    /// with a licence note and a blank line between the versions: the
    /// licence, not "not for your computer" (the canary, December 16).
    #[test]
    fn a_licence_in_the_masked_list() {
        let out = "\
!!! All ebuilds that could satisfy \"sys-kernel/linux-firmware\" have been masked.
!!! One of the following masked packages is required to complete your request:
- sys-kernel/linux-firmware-99999999::gentoo (masked by: || ( ) linux-fw-redistributable license(s), missing keyword)
A copy of the 'linux-fw-redistributable' license is located at '/var/db/repos/gentoo/licenses/linux-fw-redistributable'.

- sys-kernel/linux-firmware-20261124::gentoo (masked by: || ( ) linux-fw-redistributable license(s), ~amd64 keyword)
- sys-kernel/linux-firmware-20261019::gentoo (masked by: || ( ) linux-fw-redistributable license(s))

For more information, see the MASKED PACKAGES section in the emerge
";
        let found = explain(out);
        assert_eq!(found.len(), 1, "{found:?}");
        let text = found[0].render();
        assert!(text.contains("licence that isn't accepted"), "{text}");
        assert!(text.contains("linux-fw-redistributable"), "{text}");
        assert!(
            text.contains("[pkg.\"sys-kernel/linux-firmware\"]"),
            "{text}"
        );
    }

    /// A version that needs both a licence and a testing keyword: both are
    /// said, so one fix isn't followed by a second refusal.
    #[test]
    fn a_licence_and_a_testing_keyword_are_both_said() {
        let out = "\
!!! All ebuilds that could satisfy \"games-util/steam-launcher\" have been masked.
!!! One of the following masked packages is required to complete your request:
- games-util/steam-launcher-1.0::steam-overlay (masked by: || ( ) ValveSteamLicense license(s), ~amd64 keyword)

For more information, see the MASKED PACKAGES section in the emerge
";
        let found = explain(out);
        assert_eq!(found.len(), 2, "{found:?}");
        let all: String = found.iter().map(|e| e.render()).collect();
        assert!(all.contains("ValveSteamLicense"), "{all}");
        assert!(all.contains("testing version"), "{all}");
    }

    #[test]
    fn masked_explains_the_testing_version_when_only_the_live_one_has_no_keyword() {
        let text = "!!! All ebuilds that could satisfy \"gui-wm/dwl\" have been masked.\n\
                    !!! One of the following masked packages is required to complete your request:\n\
                    - gui-wm/dwl-9999::gentoo (masked by: missing keyword)\n\
                    - gui-wm/dwl-0.9::gentoo (masked by: ~amd64 keyword)\n\
                    - gui-wm/dwl-0.8::gentoo (masked by: ~amd64 keyword)\n\
                    \n\
                    For more information, see the MASKED PACKAGES section in the emerge\n";
        let found = explain(text);
        assert_eq!(found.len(), 1);
        let shown = found[0].render();
        assert!(
            shown.contains("only available as a testing version"),
            "{shown}"
        );
        assert!(shown.contains("keywords = [\"~amd64\"]"), "{shown}");
        // Only the live version, with no keyword: not for this computer.
        let live = "!!! All ebuilds that could satisfy \"x/y\" have been masked.\n\
                    - x/y-9999::gentoo (masked by: missing keyword)\n\n";
        assert!(explain(live)[0].render().contains("CPU architecture"));
    }

    fn fixture(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    #[test]
    fn explains_the_portage_update_notice() {
        let text = " * An update to Portage is available. It is _highly_ recommended\n\
                    * that you update Portage now, before any other packages are updated.\n\
                    \n * To update Portage, run 'emerge --oneshot sys-apps/portage' now.\n";
        let found = explain(text);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].severity, Severity::Info);
        assert!(found[0].render().contains("bunny update"));
    }

    #[test]
    fn strips_colors() {
        assert_eq!(
            strip_ansi("\u{1b}[32;01m * \u{1b}[39;49;00mIMPORTANT: 3 news items"),
            " * IMPORTANT: 3 news items"
        );
        let colored =
            fixture("use-change-swtpm.txt").replace("emerge:", "\u{1b}[31;01memerge:\u{1b}[0m");
        assert_eq!(explain(&strip_ansi(&colored)).len(), 1);
    }

    #[test]
    fn licence_changes_from_the_spotify_switch() {
        let found = explain(&fixture("license-spotify.txt"));
        let text: String = found.iter().map(Explanation::render).collect();
        assert!(
            text.contains("spotify has a licence that isn't accepted by default (Spotify)."),
            "{text}"
        );
        assert!(
            text.contains("[pkg.\"media-sound/spotify\"]\n       license = [\"Spotify\"]"),
            "{text}"
        );
        assert!(text.contains("[pkg.\"media-libs/widevine\"]"), "{text}");
    }

    #[test]
    fn base_names() {
        assert_eq!(base_name(">=net-libs/gnutls-3.8.13"), "net-libs/gnutls");
        assert_eq!(
            base_name("net-libs/gnutls-3.8.13::gentoo"),
            "net-libs/gnutls"
        );
        assert_eq!(
            base_name("\"net-libs/gnutls:=[pkcs11,tools]\""),
            "net-libs/gnutls"
        );
        assert_eq!(base_name("=dev-libs/openssl-3.6.9999"), "dev-libs/openssl");
        assert_eq!(base_name("dev-libs/openssl:0"), "dev-libs/openssl");
        assert_eq!(
            base_name("=dev-libs/openssl-1.1*:0/1.1="),
            "dev-libs/openssl"
        );
        assert_eq!(base_name("app-crypt/swtpm"), "app-crypt/swtpm");
        // Prebuilt packages, with a build number after the version.
        assert_eq!(base_name("app-misc/foo-9-r2-2:0/0::gentoo"), "app-misc/foo");
        assert_eq!(base_name("app-misc/foo-3.5a-1"), "app-misc/foo");
    }

    #[test]
    fn use_change_from_the_real_swtpm_error() {
        let found = explain(&fixture("use-change-swtpm.txt"));
        assert_eq!(found.len(), 1, "{found:#?}");
        let e = &found[0];
        assert_eq!(e.severity, Severity::Problem);
        assert_eq!(
            e.title,
            "swtpm needs gnutls built with these features turned on: pkcs11, tools."
        );
        let fix = e.fix.as_deref().unwrap();
        assert!(fix.contains("[pkg.\"net-libs/gnutls\"]"), "{fix}");
        assert!(fix.contains("use = [\"pkcs11\", \"tools\"]"), "{fix}");
    }

    /// The text inside `<pre ... id="{id}">…</pre>` on a website page.
    fn site_pre(page: &str, id: &str) -> String {
        let marker = format!("id=\"{id}\">");
        let start = page
            .find(&marker)
            .unwrap_or_else(|| panic!("no <pre id=\"{id}\"> on the page"))
            + marker.len();
        let end = start + page[start..].find("</pre>").expect("the <pre> ends");
        page[start..end]
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&amp;", "&")
    }

    /// The download page shows emerge's message beside bunny's explanation
    /// of it. Both must be real: the emerge side from the captured fixture,
    /// the bunny side exactly what bunny prints today. If this fails after
    /// changing a message, update site/download.html to match.
    #[test]
    fn the_download_page_shows_what_bunny_really_says() {
        let page_path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/download.html");
        // A source tarball of bunny alone (an ebuild's) has no website.
        if !page_path.exists() {
            eprintln!("No site/download.html here; skipping the website check.");
            return;
        }
        let page = std::fs::read_to_string(&page_path)
            .unwrap_or_else(|e| panic!("{}: {e}", page_path.display()));
        let emerge = fixture("use-change-swtpm.txt");

        let shown_emerge = site_pre(&page, "emerge-says");
        assert!(
            emerge.contains(shown_emerge.trim()),
            "the page's emerge message isn't the captured one:\n{shown_emerge}"
        );

        let shown_bunny = site_pre(&page, "bunny-says");
        let said: String = explain(&emerge).iter().map(|e| e.render()).collect();
        assert_eq!(shown_bunny.trim_end(), strip_ansi(&said).trim_end());
    }

    #[test]
    fn use_change_list_form() {
        let found = explain(&fixture("use-change-list.txt"));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].title.starts_with("swtpm needs gnutls"));
    }

    #[test]
    fn live_version_is_flagged_as_risky() {
        let found = explain(&fixture("keyword-live-openssl.txt"));
        let e = &found[0];
        assert_eq!(e.severity, Severity::Warning);
        assert!(
            e.title.contains("live development version of openssl"),
            "{}",
            e.title
        );
        assert!(e.details.iter().any(|d| d.contains("Don't accept")));
        assert!(
            e.details
                .iter()
                .any(|d| d.contains("mit-krb5 → krb5 → cifs-utils")),
            "{:?}",
            e.details
        );
        let fix = e.fix.as_deref().unwrap();
        assert!(fix.contains("--autounmask=n"));
        assert!(fix.contains("._cfg"), "{fix}");
        // And the waiting config files are a warning, not routine.
        assert!(found
            .iter()
            .any(|e| e.severity == Severity::Warning && e.title.contains("waiting config files")));
    }

    #[test]
    fn testing_version() {
        let found = explain(&fixture("keyword-testing.txt"));
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].title,
            "qtbase is only available as a testing version (~amd64) right now."
        );
        let fix = found[0].fix.as_deref().unwrap();
        assert!(
            fix.contains("[pkg.\"dev-qt/qtbase\"]\nkeywords = [\"~amd64\"]"),
            "{fix}"
        );
    }

    #[test]
    fn masked_package_with_reason() {
        let found = explain(&fixture("masked.txt"));
        assert_eq!(found.len(), 1);
        assert!(found[0].title.contains("blocked oldbrowser on purpose"));
        assert_eq!(
            found[0].details,
            ["Gentoo's reason: Unmaintained, many open security bugs. Removal on 2026-11-30."]
        );
    }

    #[test]
    fn no_such_package() {
        let found = explain(&fixture("no-such-package.txt"));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].title, "There's no package called app-misc/tmuxx.");
        // The USE-flag variant of the message is not mistaken for this.
        assert!(explain(&fixture("use-change-swtpm.txt"))
            .iter()
            .all(|e| !e.title.starts_with("There's no package")));
    }

    #[test]
    fn skipped_world_entry_from_the_vm() {
        let found = explain(&fixture("world-missing-package.txt"));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].severity, Severity::Warning);
        assert_eq!(
            found[0].title,
            "emerge skipped app-misc/tmuxx because it couldn't find it."
        );
    }

    #[test]
    fn slot_conflict() {
        let found = explain(&fixture("slot-conflict.txt"));
        assert_eq!(found.len(), 1);
        let e = &found[0];
        assert_eq!(
            e.title,
            "Two packages need different, incompatible versions of openssl."
        );
        assert_eq!(
            e.details,
            [
                "• openssl 3.3.2 (to compile), wanted by curl 8.10.1 (installed)",
                "• openssl 1.1.1w (installed), wanted by old-app 2.0 (installed)"
            ]
        );
        assert!(e.fix.as_deref().unwrap().contains("old-app"));
    }

    #[test]
    fn blocker() {
        let found = explain(&fixture("blocker.txt"));
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].title,
            "fish and fishfetch can't be installed at the same time."
        );
    }

    #[test]
    fn portage_crash_is_said_plainly() {
        let found = explain(&fixture("portage-crash-fetch.txt"));
        assert_eq!(found.len(), 1, "{found:#?}");
        let shown = found[0].render();
        assert!(shown.contains("emerge itself crashed"), "{shown}");
        assert!(shown.contains("not in your config"), "{shown}");
        // This one was a DNS failure, so it says that, and what to check.
        assert!(
            shown.contains("while downloading: this computer couldn't look up"),
            "{shown}"
        );
        // The error that matters: after the last traceback, not the first.
        assert!(
            shown.contains("Portage's error: urllib.error.URLError"),
            "{shown}"
        );
        assert!(!shown.contains("AssertionError"), "{shown}");
        assert!(shown.contains("run the command again"), "{shown}");
        // Not a wall of Python.
        assert!(!shown.contains("File \""), "{shown}");
        // Every line indented under the item, none past 80 columns.
        for line in shown.lines().skip(1) {
            assert!(line.starts_with("  "), "{shown}");
        }
        // Portage's own error is quoted as it is; everything bunny writes fits.
        assert!(
            shown
                .lines()
                .filter(|l| !l.contains("Portage's error"))
                .all(|l| l.chars().count() <= 80),
            "{shown}"
        );
    }

    #[test]
    fn each_slot_conflict_is_its_own_explanation() {
        // Captured on the test machine: two separate conflicts, both from
        // prebuilt packages built at different times. They used to be
        // mixed into one list.
        let found = explain(&fixture("slot-conflict-prebuilt.txt"));
        assert_eq!(found.len(), 2, "{found:#?}");
        let libclc = found[0].render();
        assert!(libclc.contains("an update of libclc"), "{libclc}");
        assert!(libclc.contains("libclc 23.1.6 (to compile)"), "{libclc}");
        assert!(
            libclc.contains("libclc 22, wanted by mesa_clc 26.2.7 (prebuilt)"),
            "{libclc}"
        );
        // Only a note, and it never says to compile something for it.
        assert!(libclc.contains("Tip: nothing to do"), "{libclc}");
        assert!(!libclc.contains("prebuilt = false"), "{libclc}");
        assert!(found.iter().all(|e| e.severity == Severity::Info));
        let spirv = found[1].render();
        assert!(spirv.contains("an update of spirv-tools"), "{spirv}");
        assert!(
            spirv.contains("spirv-tools 1.4.363.0 (prebuilt)"),
            "{spirv}"
        );
        assert!(
            spirv.contains("spirv-tools 1.4.357.0, wanted by glslang 1.4.357.0 (prebuilt)"),
            "{spirv}"
        );
        assert!(!spirv.contains("prebuilt = false"), "{spirv}");
        assert!(!spirv.contains("libclc"), "{spirv}");
        for shown in [&libclc, &spirv] {
            assert!(shown.lines().all(|l| l.chars().count() <= 80), "{shown}");
        }
    }

    #[test]
    fn a_failed_package_is_explained_not_only_the_news() {
        // With quiet output the screen only says "Failed to emerge"; on
        // the G16 the only thing bunny explained was the news line.
        let found = explain(&fixture("failed-quiet.txt"));
        let first = found[0].render();
        assert!(
            first.contains("✗ foo couldn't be installed (the reason is in its log)."),
            "{first}"
        );
        assert!(
            first.contains("tail -n 40 /var/tmp/portage/app-misc/foo-6.1.2/temp/build.log"),
            "{first}"
        );
        assert_eq!(
            failure_logs(&fixture("failed-quiet.txt")),
            [FailureLog {
                package: "app-misc/foo-6.1.2".into(),
                path: Some("/var/tmp/portage/app-misc/foo-6.1.2/temp/build.log".into()),
            }]
        );
    }

    #[test]
    fn a_404_says_the_file_is_gone_not_your_connection() {
        let text = format!(
            "{}\n{}",
            fixture("failed-quiet.txt"),
            fixture("build-log-404.txt")
        );
        let found = explain(&text);
        let problems: Vec<&Explanation> = found
            .iter()
            .filter(|e| e.severity == Severity::Problem)
            .collect();
        assert_eq!(problems.len(), 1, "{found:#?}");
        let shown = problems[0].render();
        assert!(
            shown.contains("Couldn't download the source code for foo."),
            "{shown}"
        );
        assert!(shown.contains("The file: foo-6.1.2.tar.gz"), "{shown}");
        assert!(shown.contains("isn't there (404)"), "{shown}");
        assert!(shown.contains("this isn't your connection"), "{shown}");
        assert!(shown.lines().all(|l| l.chars().count() <= 80), "{shown}");
    }

    #[test]
    fn glibc_refusing_to_go_back_says_what_to_do() {
        let shown: Vec<String> = explain(
            " * ERROR: sys-libs/glibc-2.43-r8::gentoo failed (preinst phase):\n\
             \x20*   Downgrading glibc is not supported and a sure way to destruction.\n\
             >>> Failed to emerge sys-libs/glibc-2.43-r8, Log file:\n\
             >>>  '/var/tmp/portage/sys-libs/glibc-2.43-r8/temp/build.log'\n",
        )
        .iter()
        .filter(|e| e.severity == Severity::Problem)
        .map(Explanation::render)
        .collect();
        assert_eq!(shown.len(), 1, "{shown:#?}");
        assert!(shown[0].contains("can't go back"), "{}", shown[0]);
        assert!(
            shown[0].contains("run `bunny update` tomorrow"),
            "{}",
            shown[0]
        );
        // It used to say this, about a package nobody has in their config.
        assert!(!shown[0].contains("remove glibc"), "{}", shown[0]);
    }

    #[test]
    fn the_g16s_404_is_a_download_problem() {
        // The real output: emerge's status line between "Log file:" and the
        // path, and the download part of the log without "Fetch failed".
        let text = fixture("fetch-404-g16.txt");
        assert_eq!(
            failure_logs(&text)[0].path.as_deref(),
            Some("/var/tmp/portage/media-video/linux-enable-ir-emitter-7.0.0_beta/temp/build.log")
        );
        let found = explain(&text);
        let problems: Vec<String> = found
            .iter()
            .filter(|e| e.severity == Severity::Problem)
            .map(Explanation::render)
            .collect();
        assert_eq!(problems.len(), 1, "{problems:#?}");
        let shown = &problems[0];
        assert!(
            shown.contains("Couldn't download the source code for linux-enable-ir-emitter."),
            "{shown}"
        );
        assert!(
            shown.contains("The file: linux-enable-ir-emitter-7.0.0_beta.tar.gz\n"),
            "{shown}"
        );
        assert!(shown.contains("isn't there (404)"), "{shown}");
        assert!(shown.contains("Remove linux-enable-ir-emitter"), "{shown}");
        assert!(shown.lines().all(|l| l.chars().count() <= 80), "{shown}");
    }

    #[test]
    fn the_step_that_failed_is_named() {
        let text = format!(
            "{}\n{}",
            fixture("failed-quiet.txt"),
            fixture("build-log-compile.txt")
        );
        let found = explain(&text);
        assert!(
            found[0].title == "foo couldn't be installed (compiling it went wrong).",
            "{found:#?}"
        );
    }

    #[test]
    fn fetch_failure() {
        let found = explain(&fixture("fetch-failed.txt"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Couldn't download the source code for foo.");
    }

    #[test]
    fn notices_are_info() {
        let found = explain(&fixture("news-and-depclean.txt"));
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|e| e.severity == Severity::Info));
        assert!(found[0].title.contains("26 announcements"));
    }

    #[test]
    fn one_announcement_is_singular() {
        let found = notices(&[" * IMPORTANT: 1 news items need reading for repository 'gentoo'."]);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].title,
            "Gentoo has 1 announcement you haven't read."
        );
        assert!(
            found[0].render().contains("read it"),
            "{}",
            found[0].render()
        );
    }

    #[test]
    fn repeated_notices_are_shown_once() {
        let news = fixture("news-and-depclean.txt");
        let found = explain(&format!("{news}\nlots of output\n{news}"));
        assert_eq!(found.len(), 2, "{found:#?}");
    }

    #[test]
    fn info_items_get_a_tip() {
        let text = explain(&fixture("news-and-depclean.txt"))[0].render();
        assert!(
            text.contains("  Tip: run `eselect news read` to read them."),
            "{text}"
        );
    }

    #[test]
    fn a_full_disk_is_explained() {
        let output = ">>> Compiling source in /var/tmp/portage/dev-lang/go-1.23.4/work/go ...\n\
                      cp: error writing 'pkg/tool/linux_amd64/compile': No space left on device\n\
                      * ERROR: dev-lang/go-1.23.4::gentoo failed (compile phase):\n";
        let found = explain(output);
        let e = found
            .iter()
            .find(|e| e.title == "The disk filled up while emerge was working.")
            .unwrap_or_else(|| panic!("{found:?}"));
        assert_eq!(e.severity, Severity::Problem);
        let text = e.render();
        assert!(text.contains("bunny rollback"), "{text}");
        assert!(text.contains("bunny clean --keep 3"), "{text}");
        for line in text.lines() {
            assert!(line.chars().count() <= 80, "{line}");
        }
        assert!(explain("all fine\n")
            .iter()
            .all(|e| !e.title.starts_with("The disk filled up")));
    }

    #[test]
    fn unknown_output_explains_nothing() {
        assert!(explain("Calculating dependencies... done!\n").is_empty());
    }

    #[test]
    fn renders_with_icons_and_aligned_fix() {
        let text = explain(&fixture("use-change-swtpm.txt"))[0].render();
        assert!(text.starts_with("✗ swtpm needs gnutls"));
        assert!(text.contains("\n  Fix: add this to your bunny.toml"));
        assert!(
            text.contains("\n       [pkg.\"net-libs/gnutls\"]\n"),
            "{text}"
        );
    }

    #[test]
    fn a_suggestion_that_breaks_the_rules_is_explained_in_words() {
        let found = explain(&fixture("required-use-mpv.txt"));
        let conflict = found
            .iter()
            .find(|e| e.title.contains("couldn't find a set of features"))
            .expect("conflict explained");
        let text = conflict.render();
        assert!(text.contains("works for mpv."), "{text}");
        assert!(
            text.contains("Its suggested fix (turning X off) breaks mpv's own rules"),
            "{text}"
        );
        assert!(text.contains("• at least one of: cli, libmpv"), "{text}");
        assert!(
            text.contains("• if egl is on: at least one of: X, drm, wayland"),
            "{text}"
        );
        assert!(text.contains("• if xv is on: X"), "{text}");
        assert!(text.contains("use = [\"wayland\"]"), "{text}");
        // No flag salad from the rule text.
        assert!(!found.iter().any(|e| e.render().contains("\"violates\"")));
        // The other change was part of the same failed attempt: folded in,
        // not offered as a fix of its own.
        assert_eq!(
            found
                .iter()
                .filter(|e| e.severity == Severity::Problem)
                .count(),
            1
        );
        assert!(
            text.contains(
                "skip it too: mpv needs vulkan-loader built with these features turned on: X"
            ),
            "{text}"
        );
    }

    #[test]
    fn required_use_in_words() {
        assert_eq!(
            required_use_rules("^^ ( a b ) !c? ( d ) ( e f ) || ( g )"),
            [
                "exactly one of: a, b",
                "if c is off: d",
                "all of: e, f",
                "at least one of: g"
            ]
        );
    }

    #[test]
    fn broken_flag_rules_are_found_through_color_codes_and_spacing() {
        let plain = fixture("required-use-mpv.txt");
        let colored = plain.replace(
            ">=media-video/mpv-0.41.0-r2 -X, this change",
            ">=media-video/mpv-0.41.0-r2 \x1b[31;01m-X\x1b[39;49;00m,  this change",
        );
        for text in [plain, colored] {
            let found = explain(&text);
            let text = found
                .iter()
                .map(Explanation::render)
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                text.contains("couldn't find a set of features that works for mpv"),
                "{text}"
            );
            assert!(text.contains("(turning X off)"), "{text}");
            assert!(!text.contains("\"violates\""), "{text}");
        }
    }

    #[test]
    fn broken_flag_rules_in_the_change_use_form() {
        let found = explain(&fixture("required-use-mpv-change-use.txt"));
        assert_eq!(
            found
                .iter()
                .filter(|e| e.severity == Severity::Problem)
                .count(),
            1,
            "{found:?}"
        );
        let text = found[0].render();
        assert!(
            text.contains("couldn't find a set of features that works for mpv"),
            "{text}"
        );
        assert!(text.contains("(turning X off)"), "{text}");
        assert!(text.contains("• if xv is on: X"), "{text}");
        assert!(
            text.contains("skip it too: mpv needs vulkan-loader"),
            "{text}"
        );
        assert!(!text.contains("\"violates\""), "{text}");
    }

    #[test]
    fn the_same_broken_attempt_in_both_forms_is_one_problem() {
        let both = format!(
            "{}\n{}",
            fixture("required-use-mpv.txt"),
            fixture("required-use-mpv-change-use.txt")
        );
        let found = explain(&both);
        let problems: Vec<_> = found
            .iter()
            .filter(|e| e.severity == Severity::Problem)
            .collect();
        assert_eq!(problems.len(), 1, "{found:?}");
        let text = problems[0].render();
        assert_eq!(text.matches("vulkan-loader").count(), 1, "{text}");
    }

    // From the Portage helper's data (`bunny-portage.py plan`, helper 3).

    use crate::helper::Problem;

    fn keywords(name: &str, version: &str, keyword: &str, by: &[&str]) -> Problem {
        Problem::Keywords {
            name: name.into(),
            version: version.into(),
            keyword: keyword.into(),
            required_by: by.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn data_testing_version_matches_the_text_explanation() {
        let data = explain_with_problems(
            "",
            &[keywords(
                "dev-qt/qtbase",
                "6.10.1",
                "~amd64",
                &["gui-apps/quickshell"],
            )],
        );
        let text = explain(&fixture("keyword-testing.txt"));
        assert_eq!(data, text);
        assert!(data[0]
            .fix
            .as_deref()
            .unwrap()
            .contains("[pkg.\"dev-qt/qtbase\"]\nkeywords = [\"~amd64\"]"));
    }

    #[test]
    fn data_live_version_is_a_warning() {
        let found = explain_with_problems(
            "",
            &[keywords(
                "dev-libs/openssl",
                "9999",
                "**",
                &["net-misc/curl"],
            )],
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].severity, Severity::Warning);
        assert!(found[0]
            .title
            .contains("live development version of openssl"));
        assert!(found[0].title.contains("=dev-libs/openssl-9999 **"));
        assert!(found[0].details.iter().any(|d| d.contains("curl")));
    }

    #[test]
    fn data_replaces_the_text_for_its_kind_only() {
        // The text has a keyword change and a slot conflict; the data has
        // the keyword change. It's explained once, from the data, and the
        // slot conflict still comes from the text.
        let text = format!(
            "{}\n\n{}",
            fixture("keyword-testing.txt"),
            fixture("slot-conflict.txt")
        );
        let found =
            explain_with_problems(&text, &[keywords("dev-qt/qtbase", "6.10.1", "~amd64", &[])]);
        let testing: Vec<_> = found
            .iter()
            .filter(|e| e.title.contains("testing version"))
            .collect();
        assert_eq!(testing.len(), 1, "{found:#?}");
        // From the data: no "needed because of" (the data said nothing).
        assert!(testing[0].details.iter().all(|d| !d.contains("because")));
        let from_text = explain(&fixture("slot-conflict.txt"));
        assert!(!from_text.is_empty());
        for e in from_text {
            assert!(found.contains(&e), "{e:#?}");
        }
    }

    #[test]
    fn without_data_the_text_is_used() {
        for name in ["keyword-testing.txt", "masked.txt", "use-change-swtpm.txt"] {
            let text = fixture(name);
            assert_eq!(explain_with_problems(&text, &[]), explain(&text), "{name}");
        }
    }

    /// emerge's message when bunny.lock's pins hold back a newer slot (the
    /// G16, December 16: Firefox picked LLVM 23, lld 22 was installed).
    const HELD_BY_LOCK: &str = "\
!!! All ebuilds that could satisfy \"llvm-core/lld:23\" have been masked.
!!! One of the following masked packages is required to complete your request:
- llvm-core/lld-23.1.2::gentoo (masked by: package.mask)
/etc/portage/package.mask/zz-bunny-lock:
# Managed by bunny: keeps packages at the versions in bunny.lock.
# Run `bunny update` to move to newer versions on purpose.

(dependency required by \"www-client/firefox-146.0.1::gentoo\" [ebuild])
(dependency required by \"@selected\" [set])
(dependency required by \"@world\" [argument])

For more information, see the MASKED PACKAGES section in the emerge manpage
";

    #[test]
    fn bunnys_own_pins_arent_called_gentoos_mask() {
        let found = explain(HELD_BY_LOCK);
        assert_eq!(found.len(), 1, "{found:#?}");
        let text = found[0].render();
        assert!(
            text.starts_with("✗ bunny.lock is holding back lld 23, which firefox needs.\n"),
            "{text}"
        );
        assert!(!text.contains("Gentoo has blocked"), "{text}");
        assert!(text.contains("without --yes"), "{text}");
        assert!(text.contains("`bunny update`"), "{text}");

        // From the helper's data: the same words.
        let data = explain_with_problems(
            "",
            &[Problem::Masked {
                name: "llvm-core/lld".into(),
                reasons: vec!["package.mask".into()],
                comment: Some("Run `bunny update` to move to newer versions on purpose.".into()),
                file: Some("/etc/portage/package.mask/zz-bunny-lock".into()),
                atom: Some("llvm-core/lld:23".into()),
                required_by: vec!["www-client/firefox".into()],
            }],
        );
        assert_eq!(data, found);
    }

    #[test]
    fn data_masked_package() {
        let masked = |reasons: &[&str], comment: Option<&str>| Problem::Masked {
            name: "www-client/oldbrowser".into(),
            reasons: reasons.iter().map(|s| s.to_string()).collect(),
            comment: comment.map(String::from),
            file: None,
            atom: None,
            required_by: vec![],
        };
        // On purpose, with Gentoo's reason: the same as from the text.
        let data = explain_with_problems(
            "",
            &[masked(
                &["package.mask"],
                Some("Unmaintained, many open security bugs. Removal on 2026-11-30."),
            )],
        );
        assert_eq!(data, explain(&fixture("masked.txt")));

        let testing = explain_with_problems("", &[masked(&["~amd64 keyword"], None)]);
        assert!(testing[0].title.contains("testing version (~amd64)"));
        let cpu = explain_with_problems("", &[masked(&["missing keyword"], None)]);
        assert!(cpu[0].title.contains("kind of computer"));
        let other = explain_with_problems("", &[masked(&["EAPI 99"], None)]);
        assert!(other[0].title.contains("masked (EAPI 99)"), "{other:#?}");
    }

    #[test]
    fn data_use_change_matches_the_text_explanation() {
        let data = explain_with_problems(
            "",
            &[Problem::Use {
                name: "net-libs/gnutls".into(),
                version: "3.8.13".into(),
                changes: [("pkcs11".to_string(), true), ("tools".to_string(), true)]
                    .into_iter()
                    .collect(),
                required_by: vec!["app-crypt/swtpm".into()],
            }],
        );
        assert_eq!(data, explain(&fixture("use-change-swtpm.txt")));

        let off = explain_with_problems(
            "",
            &[Problem::Use {
                name: "media-video/mpv".into(),
                version: "0.40.0".into(),
                changes: [("lua".to_string(), false)].into_iter().collect(),
                required_by: vec![],
            }],
        );
        assert!(off[0].title.contains("turned off: lua"), "{off:#?}");
        assert!(off[0].fix.as_deref().unwrap().contains("use = [\"-lua\"]"));
    }

    #[test]
    fn a_flag_rules_conflict_in_the_text_wins_over_use_data() {
        // emerge's own USE suggestion breaks mpv's rules: only the text says
        // that, so its explanation is kept and the data's plain change isn't
        // shown on its own.
        let text = fixture("required-use-mpv.txt");
        let found = explain_with_problems(
            &text,
            &[Problem::Use {
                name: "media-video/mpv".into(),
                version: "0.40.0".into(),
                changes: [("lua".to_string(), true)].into_iter().collect(),
                required_by: vec![],
            }],
        );
        assert_eq!(found, explain(&text));
    }

    #[test]
    fn a_dns_failure_is_not_blamed_on_the_server() {
        let text = "\
>>> Downloading 'https://distfiles.gentoo.org/distfiles/ab/foo-1.0.tar.gz'
--2026-11-29 20:01:02--  https://distfiles.gentoo.org/distfiles/ab/foo-1.0.tar.gz
Resolving distfiles.gentoo.org... failed: Temporary failure in name resolution.
wget: unable to resolve host address 'distfiles.gentoo.org'
!!! Couldn't download 'foo-1.0.tar.gz'. Aborting.
 * Fetch failed for 'app-misc/foo-1.0', Log file:
";
        let found = explain(text);
        let shown: String = found.iter().map(Explanation::render).collect();
        assert!(shown.contains("couldn't look up"), "{shown}");
        assert!(!shown.contains("server is down"), "{shown}");
        assert!(shown.contains("ping -c 1 gentoo.org"), "{shown}");
        let crash = explain(&fixture("portage-crash-fetch.txt"));
        let shown: String = crash.iter().map(Explanation::render).collect();
        assert!(shown.contains("(DNS)"), "{shown}");
    }

    #[test]
    fn a_circle_of_packages_is_explained() {
        let text = "\
 * Error: circular dependencies:

(dev-libs/glib-2.84.4:2/2::gentoo, ebuild scheduled for merge) depends on
 (dev-python/docutils-0.22:0/0::gentoo, ebuild scheduled for merge) (buildtime)
  (dev-libs/glib-2.84.4:2/2::gentoo, ebuild scheduled for merge) (buildtime_slot_op)

 * Note that circular dependencies can often be avoided by temporarily
";
        let found = explain(text);
        let shown: String = found.iter().map(Explanation::render).collect();
        assert!(shown.contains("need each other to be built"), "{shown}");
        assert!(shown.contains("glib → docutils → glib"), "{shown}");
        assert!(shown.contains("--usepkgonly dev-libs/glib"), "{shown}");
    }

    #[test]
    fn one_waiting_config_file_is_explained_too() {
        let one = explain(" * IMPORTANT: config file '/etc/default/grub' needs updating.\n");
        let shown: String = one.iter().map(Explanation::render).collect();
        assert!(
            shown.contains("1 config file has a new version waiting to be merged."),
            "{shown}"
        );
        let many = explain(" * IMPORTANT: 3 config files in '/etc' need updating.\n");
        let shown: String = many.iter().map(Explanation::render).collect();
        assert!(
            shown.contains("3 config files have new versions waiting to be merged."),
            "{shown}"
        );
    }
}
