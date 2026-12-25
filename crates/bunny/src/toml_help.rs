//! TOML mistakes in plain words (roadmap 19d).
//!
//! The TOML reader says where a mistake is (the line, with a `^` under
//! it) but in its own words: "invalid array, expected `]`", "invalid type:
//! string, expected a sequence", "unknown field". This adds what that means
//! and what to change, under the reader's own message, which stays (it
//! shows the line).

use serde::de::DeserializeOwned;

/// Reads `text` as `T`; a mistake comes back with the reader's message and,
/// under it, what it means and a `Fix:` line.
pub fn parse<T: DeserializeOwned>(text: &str) -> anyhow::Result<T> {
    toml::from_str(text).map_err(|err| {
        let said = shorten_long_lines(&err.to_string());
        let line = err.span().map(|span| line_at(text, span.start));
        match explain(err.message(), text, line) {
            Some(help) => anyhow::anyhow!("{}\n{help}", said.trim_end()),
            None => anyhow::anyhow!("{}", said.trim_end()),
        }
    })
}

/// The longest line of the reader's message shown in full. The reader
/// shows the whole line with the mistake, so a file with one enormous
/// line (found by the fuzzer: 100,000 brackets) filled the screen.
const LONGEST_LINE: usize = 200;

/// `message` with each line longer than [`LONGEST_LINE`] cut short, with
/// "…" where it was cut.
fn shorten_long_lines(message: &str) -> String {
    message
        .lines()
        .map(|line| match line.char_indices().nth(LONGEST_LINE) {
            Some((cut, _)) => format!("{}…", &line[..cut]),
            None => line.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The line (from 1) that byte `at` is on.
fn line_at(text: &str, at: usize) -> usize {
    text.get(..at)
        .map(|before| before.matches('\n').count() + 1)
        .unwrap_or(1)
}

/// What the reader's `message` means, and the fix. `line` is the line the
/// reader points at.
pub fn explain(message: &str, text: &str, line: Option<usize>) -> Option<String> {
    let first = message.lines().next().unwrap_or("");
    let words = |meaning: &str, fix: &str| Some(format!("In plain words: {meaning}\nFix: {fix}"));

    if let Some(name) = between(first, "unknown field `", "`") {
        let known = names(message);
        return match closest(name, &known) {
            Some(near) => words(
                &format!("bunny has no setting called `{name}` here. The closest one is `{near}`."),
                &format!("change `{name}` to `{near}`, if that's the one you meant."),
            ),
            None if known.is_empty() => words(
                &format!("bunny has no setting called `{name}` here."),
                "take the line out, or check the name in the Guide's \"bunny.toml reference\".",
            ),
            None => words(
                &format!(
                    "bunny has no setting called `{name}` here. The ones it knows here are \
                     listed above."
                ),
                "use one of those names, or check the Guide's \"bunny.toml reference\".",
            ),
        };
    }
    if let Some(value) = between(first, "unknown variant `", "`") {
        let choices = names(message);
        return match closest(value, &choices) {
            Some(near) => words(
                &format!(
                    "\"{value}\" isn't one of the choices for this setting. The closest one is \
                     \"{near}\"."
                ),
                &format!("change \"{value}\" to \"{near}\", if that's the one you meant."),
            ),
            None => words(
                &format!(
                    "\"{value}\" isn't one of the choices for this setting. The choices: {}.",
                    choices
                        .iter()
                        .map(|c| format!("\"{c}\""))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                "use one of those, spelled the same way, in quotes.",
            ),
        };
    }
    if let Some(name) = between(message, "duplicate key `", "`") {
        return words(
            &format!("`{name}` is set twice in this file (a setting, or a [section] header)."),
            &format!("keep one `{name}` and put everything for it there."),
        );
    }
    if first.starts_with("invalid type:") {
        let key = line
            .and_then(|n| text.lines().nth(n - 1))
            .and_then(|l| l.split('=').next())
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty() && !k.starts_with('['))
            .unwrap_or_else(|| "name".into());
        let wanted = first.rsplit("expected ").next().unwrap_or("");
        return if wanted.starts_with("a sequence") {
            words(
                "this setting is a list, even for one item.",
                &format!("put the value in square brackets, like {key} = [\"…\"]."),
            )
        } else if wanted.starts_with("a boolean") {
            words(
                "this setting is on or off.",
                &format!("write {key} = true or {key} = false, without quotes."),
            )
        } else if wanted.starts_with("a string") {
            words(
                "this setting is a piece of text.",
                &format!("put the value in quotes, like {key} = \"…\"."),
            )
        } else if wanted.starts_with("a map") || wanted.contains("struct") {
            words(
                "this is a [section] with settings of its own, not a single value.",
                &format!(
                    "write it as a section: a line [{key}], with its settings on the lines under it."
                ),
            )
        } else {
            words(
                "the value is a different kind of thing than this setting takes.",
                "compare the line with the example in the Guide's \"bunny.toml reference\".",
            )
        };
    }
    if message.contains("expected `]`") || first.contains("invalid array") {
        // The reader gives up at the first thing that can't be in a list;
        // the mistake is at the end of the last line with something on it
        // before that (blank lines and comments skipped).
        let before = line.and_then(|n| {
            text.lines()
                .take(n - 1)
                .enumerate()
                .filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
                .map(|(i, _)| i + 1)
                .last()
        });
        let above = match before {
            Some(n) => format!(
                " The line shown is where the reader gave up; the mistake is usually at the \
                 end of line {n}."
            ),
            None => String::new(),
        };
        return words(
            &format!("a list that opens with [ isn't closed, or two items have no comma between them.{above}"),
            "add the missing ] at the end of the list, or the missing comma between two items.",
        );
    }
    if first.contains("invalid basic string")
        || first.contains("invalid string")
        || first.contains("invalid literal string")
    {
        return words(
            "a piece of text opens with a quote and never closes.",
            "add the closing \" at the end of the text on the line shown.",
        );
    }
    if first.contains("invalid table header") || message.contains("expected `.`, `]`") {
        return words(
            "a [section] header isn't closed or has something after it.",
            "write the header alone on its line, like [boot], or [pkg.\"category/name\"] for a package.",
        );
    }
    if message.contains("expected `.`, `=`") || first.contains("invalid key") {
        return words(
            "this line isn't `name = value`. A value in the wrong place, or a setting without \
             its `=`.",
            "write each setting as name = value on its own line; text goes in quotes.",
        );
    }
    if first.contains("invalid inline table") || message.contains("expected `}`") {
        return words(
            "a group in curly brackets { } isn't closed.",
            "add the missing }, with a comma between its settings.",
        );
    }
    if first.contains("recursion limit exceeded") {
        return words(
            "brackets [ ] or { } sit inside each other far more times than bunny reads (a real \
             config needs two or three).",
            "look for brackets that open and never close, and check that this file really is a \
             bunny.toml.",
        );
    }
    None
}

/// The text between `start` and the next `end` in `text`.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = text.split_once(start)?.1;
    Some(rest.split_once(end)?.0)
}

/// The names the reader says it knows ("expected one of `a`, `b`" or
/// "expected `a` or `b`").
fn names(message: &str) -> Vec<String> {
    let Some((_, listed)) = message.split_once("expected ") else {
        return Vec::new();
    };
    listed
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The name in `known` that `name` is most likely a misspelling of.
fn closest(name: &str, known: &[String]) -> Option<String> {
    let lower = name.to_lowercase().replace('-', "_");
    known
        .iter()
        .map(|k| (distance(&lower, k), k))
        .filter(|(d, k)| *d <= 2 && *d < k.chars().count().max(lower.chars().count()) / 2 + 1)
        .min_by_key(|(d, _)| *d)
        .map(|(_, k)| k.clone())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Sample {
        #[serde(default)]
        packages: Vec<String>,
        #[serde(default)]
        boot: Boot,
    }

    #[derive(Debug, Default, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Boot {
        #[serde(default)]
        undo_entry: bool,
        #[serde(default)]
        loader: Option<String>,
        #[serde(default)]
        menu: Option<Menu>,
    }

    #[derive(Debug, serde::Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Menu {
        Hidden,
        Always,
    }

    #[test]
    fn a_value_that_isnt_one_of_the_choices() {
        let said = mistake("[boot]\nmenu = \"hiden\"\n");
        assert!(said.contains("The closest one is \"hidden\"."), "{said}");
        assert!(
            said.contains("Fix: change \"hiden\" to \"hidden\""),
            "{said}"
        );
        let said = mistake("[boot]\nmenu = \"sometimes\"\n");
        assert!(
            said.contains("The choices: \"hidden\", \"always\"."),
            "{said}"
        );
        assert!(said.contains("Fix: use one of those"), "{said}");
    }

    fn mistake(text: &str) -> String {
        parse::<Sample>(text).unwrap_err().to_string()
    }

    #[test]
    fn very_deep_brackets_in_plain_words_and_short() {
        // Found by the fuzzer: the reader's own words were only "recursion
        // limit exceeded", under the whole 100,000-character line.
        let said = mistake(&format!("packages = {}", "[".repeat(100_000)));
        assert!(said.contains("sit inside each other"), "{said}");
        assert!(said.contains("Fix: look for brackets"), "{said}");
        assert!(said.len() < 2_000, "{} characters", said.len());
        assert!(said.contains('…'), "{said}");
    }

    #[test]
    fn long_lines_are_cut_at_a_character_not_a_byte() {
        let line = "é".repeat(LONGEST_LINE + 5);
        let short = shorten_long_lines(&format!("first\n{line}\nlast"));
        let lines: Vec<&str> = short.lines().collect();
        assert_eq!(lines[0], "first");
        assert_eq!(lines[1].chars().count(), LONGEST_LINE + 1);
        assert!(lines[1].ends_with('…'));
        assert_eq!(lines[2], "last");
        assert_eq!(shorten_long_lines("short"), "short");
    }

    #[test]
    fn a_misspelled_setting_gets_the_closest_name() {
        let said = mistake("[boot]\nundo_entri = true\n");
        assert!(said.contains("line 2"), "{said}");
        assert!(
            said.contains("no setting called `undo_entri` here. The closest one is `undo_entry`."),
            "{said}"
        );
        assert!(
            said.contains("Fix: change `undo_entri` to `undo_entry`"),
            "{said}"
        );
        // Nothing close: it points at the list, and doesn't guess.
        let said = mistake("[boot]\nwallpaper = true\n");
        assert!(
            said.contains("The ones it knows here are listed above."),
            "{said}"
        );
        assert!(!said.contains("closest"), "{said}");
    }

    #[test]
    fn a_value_of_the_wrong_kind_says_how_to_write_it() {
        let said = mistake("packages = \"app-editors/nano\"\n");
        assert!(
            said.contains("this setting is a list, even for one item."),
            "{said}"
        );
        assert!(
            said.contains("Fix: put the value in square brackets, like packages = [\"…\"]."),
            "{said}"
        );
        let said = mistake("[boot]\nundo_entry = \"yes\"\n");
        assert!(
            said.contains("Fix: write undo_entry = true or undo_entry = false, without quotes."),
            "{said}"
        );
        let said = mistake("[boot]\nloader = true\n");
        assert!(
            said.contains("Fix: put the value in quotes, like loader = \"…\"."),
            "{said}"
        );
        let said = mistake("boot = \"grub\"\n");
        assert!(
            said.contains("Fix: write it as a section: a line [boot]"),
            "{said}"
        );
    }

    /// The reader points at the line after an unclosed list; bunny says to
    /// look one line up.
    #[test]
    fn an_unclosed_list_points_one_line_up() {
        let said = mistake("packages = [\"app-editors/nano\"\n[boot]\nundo_entry = true\n");
        assert!(
            said.contains("isn't closed, or two items have no comma"),
            "{said}"
        );
        assert!(said.contains("at the end of line 1."), "{said}");
        // Blank lines and comments between don't count.
        let said = mistake("packages = [\n    \"a/b\"\n\n# next\n[boot]\n");
        assert!(said.contains("at the end of line 2."), "{said}");
        assert!(said.contains("Fix: add the missing ]"), "{said}");
        let said = mistake("packages = [\"a/b\" \"c/d\"]\n");
        assert!(said.contains("Fix: add the missing ]"), "{said}");
    }

    #[test]
    fn other_common_slips() {
        let said = mistake("packages = [\"app-editors/nano]\n");
        assert!(
            said.contains("opens with a quote and never closes"),
            "{said}"
        );
        let said = mistake("[boot]\nundo_entry = true\n[boot]\nloader = \"grub\"\n");
        assert!(said.contains("`boot` is set twice"), "{said}");
        let said = mistake("[boot\nundo_entry = true\n");
        assert!(said.contains("Fix:"), "{said}");
        let said = mistake("packages\n");
        assert!(said.contains("isn't `name = value`"), "{said}");
    }

    #[test]
    fn every_explanation_has_a_fix() {
        for text in [
            "[boot]\nundo_entri = true\n",
            "packages = \"x\"\n",
            "packages = [\"a/b\"\n",
            "packages = [\"a/b]\n",
            "[boot\n",
            "packages\n",
            "[boot]\n[boot]\n",
        ] {
            let said = mistake(text);
            assert!(said.contains("In plain words: "), "{text:?}: {said}");
            assert!(said.contains("\nFix: "), "{text:?}: {said}");
        }
    }
}
