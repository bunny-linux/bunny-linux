//! The progress line during installs and removals:
//!
//! `⠹ [101/102] Compiling www-client/firefox 153.7.0  ·  37%  ·  24m 10s`
//!
//! On a terminal it's redrawn several times a second by its own thread, so
//! the spinner keeps turning while a long build prints nothing. It shows how
//! long the current package has taken, a percentage when the build log has
//! counters (or when it's known how much will be copied), and otherwise how
//! long the same package took last time. It's cut to the terminal's width, because a wrapped line can't be redrawn in
//! place. When the output isn't a terminal, each step is one plain line.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
const TICK: Duration = Duration::from_millis(120);
/// How often the build log is read for a percentage.
const LOG_EVERY: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Step {
    text: String,
    started: Option<Instant>,
    /// The build log to read a percentage from (packages being compiled).
    build_log: Option<PathBuf>,
    /// How long this package took last time, in seconds.
    usually: Option<u64>,
    /// The drive this step copies to (a backup).
    filling: Option<Filling>,
}

/// A drive that's being copied to. How far along that is shows in how much
/// fuller the drive got, so the program that copies needn't say.
struct Filling {
    drive: PathBuf,
    free_before: u64,
    /// How much will be copied.
    needed: u64,
}

impl Filling {
    fn percent(&self) -> Option<u8> {
        let (_, free) = crate::space::usage(&self.drive)?;
        filled(self.free_before, free, self.needed)
    }
}

/// How much of `needed` has arrived. At most 99: the step is only done when
/// the program that copies says so. Nothing below 1: btrfs counts new files
/// up to half a minute late, and a 0 that stays looks stuck.
fn filled(free_before: u64, free: u64, needed: u64) -> Option<u8> {
    let arrived = free_before.saturating_sub(free);
    let percent = arrived.saturating_mul(100).checked_div(needed)?;
    (percent > 0).then_some(percent.min(99) as u8)
}

struct Shared {
    step: Step,
    stop: bool,
}

pub struct Ticker {
    shared: Arc<Mutex<Shared>>,
    thread: Option<std::thread::JoinHandle<()>>,
    terminal: bool,
}

impl Ticker {
    pub fn new() -> Ticker {
        let terminal = std::io::IsTerminal::is_terminal(&std::io::stdout());
        let shared = Arc::new(Mutex::new(Shared {
            step: Step::default(),
            stop: false,
        }));
        let thread = terminal.then(|| {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || draw_loop(&shared))
        });
        Ticker {
            shared,
            thread,
            terminal,
        }
    }

    /// Starts a new step. `build_log` and `usually` add a percentage or an
    /// estimate for packages being compiled.
    pub fn step(&mut self, text: &str, build_log: Option<PathBuf>, usually: Option<u64>) {
        if !self.terminal {
            println!("  {text}");
            return;
        }
        if let Ok(mut s) = self.shared.lock() {
            s.step = Step {
                text: text.to_string(),
                started: Some(Instant::now()),
                build_log,
                usually,
                filling: None,
            };
        }
    }

    /// Adds a percentage to the step that's running: `needed` bytes are about
    /// to be copied to the drive that holds `folder`.
    pub fn will_copy(&mut self, folder: &Path, needed: u64) {
        let Some((_, free_before)) = crate::space::usage(folder) else {
            return;
        };
        if let Ok(mut s) = self.shared.lock() {
            s.step.filling = Some(Filling {
                drive: folder.to_path_buf(),
                free_before,
                needed,
            });
        }
    }

    /// Stops the spinner and clears its line.
    pub fn finish(&mut self) {
        if let Ok(mut s) = self.shared.lock() {
            s.stop = true;
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        self.finish();
    }
}

fn draw_loop(shared: &Mutex<Shared>) {
    use std::io::Write;
    let mut frame = 0usize;
    let mut percent: Option<u8> = None;
    let mut last_read: Option<Instant> = None;
    let mut log_for: Option<PathBuf> = None;
    let mut drawn = false;
    loop {
        let line = {
            let Ok(s) = shared.lock() else { break };
            if s.stop {
                break;
            }
            let Some(started) = s.step.started else {
                drop(s);
                std::thread::sleep(TICK);
                continue;
            };
            if log_for != s.step.build_log {
                log_for = s.step.build_log.clone();
                percent = None;
                last_read = None;
            }
            if let Some(log) = &s.step.build_log {
                if last_read.is_none_or(|t| t.elapsed() >= LOG_EVERY) {
                    percent = read_tail(log).and_then(|t| crate::emerge::build_percent(&t));
                    last_read = Some(Instant::now());
                }
            }
            compose(
                FRAMES[frame % FRAMES.len()],
                &s.step.text,
                started.elapsed().as_secs(),
                percent.or_else(|| s.step.filling.as_ref()?.percent()),
                s.step.usually,
            )
        };
        let width = terminal_width().unwrap_or(80);
        print!("\r\x1b[2K{}", fit(&line, width.saturating_sub(1)));
        let _ = std::io::stdout().flush();
        drawn = true;
        frame += 1;
        std::thread::sleep(TICK);
    }
    if drawn {
        print!("\r\x1b[2K");
        let _ = std::io::stdout().flush();
    }
}

/// The line itself: spinner, step, then what's known about how far along it is.
pub fn compose(
    spinner: char,
    text: &str,
    elapsed: u64,
    percent: Option<u8>,
    usually: Option<u64>,
) -> String {
    let mut line = format!("  {spinner} {text}");
    if let Some(p) = percent {
        line.push_str(&format!("  ·  {p}%"));
    }
    // Times only once a step is slow enough to wonder about.
    if elapsed >= 3 {
        line.push_str(&format!("  ·  {}", duration(elapsed)));
        if percent.is_none() {
            if let Some(usual) = usually.filter(|u| *u >= 60) {
                line.push_str(&format!(" (last time: {})", duration(usual)));
            }
        }
    }
    line
}

/// `24m 10s`, `1h 05m`, `42s`.
pub fn duration(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m {:02}s", secs / 60, secs % 60),
        _ => format!("{}h {:02}m", secs / 3600, secs % 3600 / 60),
    }
}

/// Cuts a line to `width` characters, so it never wraps.
pub fn fit(line: &str, width: usize) -> String {
    if line.chars().count() <= width {
        return line.to_string();
    }
    let mut cut: String = line.chars().take(width.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// The widest line bunny's own messages use: the Linux console's 80
/// columns, so a long sentence never breaks inside a word there.
pub const MESSAGE_WIDTH: usize = 80;

/// Wraps `text` at word breaks so no line is wider than `width` columns.
/// The first line starts with `first`, the others with `rest` (usually
/// spaces, to line up under the first). Line breaks already in the text
/// are kept. A single word longer than a line is left whole.
pub fn wrap(text: &str, first: &str, rest: &str, width: usize) -> String {
    let mut out = String::new();
    let mut prefix = first;
    for paragraph in text.split('\n') {
        let mut line = String::from(prefix);
        let mut empty = true;
        for word in paragraph.split_whitespace() {
            let fits = line.chars().count() + 1 + word.chars().count() <= width;
            if !empty && !fits {
                out.push_str(&line);
                out.push('\n');
                line = String::from(rest);
                empty = true;
            }
            if !empty {
                line.push(' ');
            }
            line.push_str(word);
            empty = false;
        }
        out.push_str(line.trim_end());
        out.push('\n');
        prefix = rest;
    }
    out.pop();
    out
}

/// A note under a command's summary: `  Note: …`, wrapped at word breaks
/// for an 80-column console, the following lines lined up under the text.
pub fn note(text: &str) -> String {
    wrap(text, "  Note: ", "        ", MESSAGE_WIDTH)
}

/// One of bunny's own messages, ready to print: each line wider than an
/// 80-column console is wrapped at word breaks, its following lines lined up
/// under its text (after its indent and a mark like `✓ `, `✗ `, `⚠ `, `• `,
/// `Note: `, `Fix: `). Lines that fit are left exactly as they are, and so are lines
/// indented four spaces or more: those are quoted output or commands to
/// copy, which shouldn't be broken up.
pub fn say(text: &str) -> String {
    say_within(text, MESSAGE_WIDTH)
}

/// `say` for text that will be indented afterwards: wraps at `width`.
pub fn say_within(text: &str, width: usize) -> String {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let indent = line.len() - line.trim_start_matches(' ').len();
        if line.chars().count() <= width || indent >= 4 {
            out.push(line.to_string());
            continue;
        }
        let body = &line[indent..];
        let mark = [
            "✓ ", "✗ ", "⚠ ", "ℹ ", "· ", "• ", "+ ", "- ", "~ ", "? ", "==> ", "Note: ", "Fix: ",
            "Tip: ",
        ]
        .iter()
        .find(|m| body.starts_with(**m))
        .map_or(0, |m| m.chars().count());
        let rest = " ".repeat(indent + mark);
        let first: String = line.chars().take(indent + mark).collect();
        let words: String = line.chars().skip(indent + mark).collect();
        out.push(wrap(&words, &first, &rest, width));
    }
    out.join("\n")
}

/// The last few KB of a file (build logs can be hundreds of MB).
fn read_tail(path: &std::path::Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(16 * 1024)))
        .ok()?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// The terminal's width in columns.
fn terminal_width() -> Option<usize> {
    // SAFETY: TIOCGWINSZ only writes into the winsize struct we pass.
    unsafe {
        let mut size: libc::winsize = std::mem::zeroed();
        (libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) == 0 && size.ws_col > 0)
            .then_some(size.ws_col as usize)
    }
}

/// Where Portage keeps a package's build log while it compiles.
pub fn build_log(root: &std::path::Path, name: &str, version: &str) -> PathBuf {
    let (category, package) = name.split_once('/').unwrap_or(("", name));
    root.join("var/tmp/portage")
        .join(category)
        .join(format!("{package}-{version}"))
        .join("temp/build.log")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_wrap_at_word_breaks_on_an_80_column_console() {
        let text = "If this change stops the system from starting, pick \"Undo the last change\" \
                    in the boot menu (hold Shift or Esc while starting if the menu is hidden).";
        let wrapped = note(text);
        for line in wrapped.lines() {
            assert!(line.chars().count() <= 80, "too wide: {line:?}");
        }
        assert!(wrapped.starts_with("  Note: If this change"));
        // Every word is still whole, in order.
        let words: Vec<&str> = wrapped.split_whitespace().skip(1).collect();
        assert_eq!(words, text.split_whitespace().collect::<Vec<_>>());
        // The later lines line up under the text.
        for line in wrapped.lines().skip(1) {
            assert!(line.starts_with("        ") && !line.starts_with("         "));
        }
        assert!(wrapped.lines().count() >= 2);
    }

    #[test]
    fn a_bullet_wraps_under_its_text() {
        let line = format!(
            "  • libglvnd 1.7.0 (prebuilt), wanted by {}",
            "mesa 25.2 (installed), ".repeat(3)
        );
        let said = say(&line);
        let lines: Vec<&str> = said.lines().collect();
        assert!(lines.len() > 1, "{said}");
        assert!(
            lines[1].starts_with("    ") && !lines[1].starts_with("     "),
            "{said}"
        );
        assert!(
            lines.iter().all(|l| l.chars().count() <= MESSAGE_WIDTH),
            "{said}"
        );
    }

    #[test]
    fn say_wraps_only_the_lines_too_wide() {
        // The developer-mode line that broke `dev-util/` | `github-cli`.
        let text = "  (developer mode) Couldn't send a report (the GitHub CLI (gh) isn't \
                    installed. Install it with `bunny add dev-util/github-cli`, then sign in \
                    with `gh auth login`).\n  `bunny report` sends it later.";
        let said = say(text);
        for line in said.lines() {
            assert!(line.chars().count() <= MESSAGE_WIDTH, "{said}");
            assert!(line.starts_with("  "), "{said}");
        }
        assert!(said.contains("`bunny add dev-util/github-cli`"), "{said}");
        assert!(
            said.ends_with("\n  `bunny report` sends it later."),
            "{said}"
        );
        assert_eq!(
            said.split_whitespace().collect::<Vec<_>>(),
            text.split_whitespace().collect::<Vec<_>>()
        );

        // Short lines, blank lines, and lined-up columns stay as they are.
        let short = "✓ Done.\n\n  name    version\n  tmux    3.6a";
        assert_eq!(say(short), short);
        // A mark lines the rest up under the text.
        let marked = format!("⚠ {}", "word ".repeat(30).trim_end());
        let said = say(&marked);
        assert!(
            said.lines().skip(1).all(|l| l.starts_with("  word")),
            "{said}"
        );
        // Quoted output and commands (indented 4 or more) aren't broken up.
        let quoted = format!("    {}", "x ".repeat(50).trim_end());
        assert_eq!(say(&quoted), quoted);
    }

    #[test]
    fn wrap_keeps_short_text_and_line_breaks_and_long_words() {
        assert_eq!(note("Short."), "  Note: Short.");
        assert_eq!(wrap("one\ntwo", "> ", "  ", 80), "> one\n  two");
        let long = "x".repeat(100);
        assert_eq!(
            wrap(&long, "", "", 80),
            long,
            "a word wider than a line stays whole"
        );
        assert_eq!(wrap("a b c", "", "", 3), "a b\nc");
    }

    #[test]
    fn composes_the_line() {
        let text = "[101/102] Compiling www-client/firefox 153.7.0";
        assert_eq!(
            compose('⠹', text, 1, None, None),
            format!("  ⠹ {text}"),
            "nothing extra in the first seconds"
        );
        assert_eq!(
            compose('⠹', text, 1450, Some(37), Some(4800)),
            format!("  ⠹ {text}  ·  37%  ·  24m 10s"),
            "a real percentage beats last time's estimate"
        );
        assert_eq!(
            compose('⠹', text, 1450, None, Some(4800)),
            format!("  ⠹ {text}  ·  24m 10s (last time: 1h 20m)")
        );
        assert_eq!(
            compose('⠹', text, 30, None, Some(20)),
            format!("  ⠹ {text}  ·  30s"),
            "quick packages don't need last time"
        );
    }

    #[test]
    fn formats_durations() {
        assert_eq!(duration(42), "42s");
        assert_eq!(duration(1450), "24m 10s");
        assert_eq!(duration(3900), "1h 05m");
    }

    #[test]
    fn never_wider_than_the_terminal() {
        assert_eq!(fit("short", 80), "short");
        let cut = fit(
            "⠹ [101/102] Compiling www-client/firefox 153.7.0  ·  24m 10s",
            30,
        );
        assert_eq!(cut.chars().count(), 30);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn a_copy_s_percentage_comes_from_how_full_the_drive_got() {
        assert_eq!(filled(1000, 1000, 400), None);
        assert_eq!(filled(1000, 900, 400), Some(25));
        // Something else on the drive was deleted meanwhile.
        assert_eq!(filled(1000, 1200, 400), None);
        // All there, and more: not done until the copying program says so.
        assert_eq!(filled(1000, 600, 400), Some(99));
        assert_eq!(filled(1000, 0, 400), Some(99));
        assert_eq!(filled(1000, 1000, 0), None, "nothing to copy");
    }

    #[test]
    fn knows_where_the_build_log_is() {
        assert_eq!(
            build_log(std::path::Path::new("/"), "www-client/firefox", "153.7.0"),
            PathBuf::from("/var/tmp/portage/www-client/firefox-153.7.0/temp/build.log")
        );
    }

    #[test]
    fn reads_the_end_of_a_long_log() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("build.log");
        let mut text = "[1/100] start\n".repeat(5000);
        text.push_str("[60/100] nearly\n");
        std::fs::write(&log, text).unwrap();
        let tail = read_tail(&log).unwrap();
        assert!(tail.len() <= 16 * 1024);
        assert_eq!(crate::emerge::build_percent(&tail), Some(60));
    }
}
