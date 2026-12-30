//! The new system's config, and its first `bunny switch`.
//!
//! The config is either the starter one bunny writes from your answers, or
//! your own (`--config`: a file, or a git repository with `bunny.toml` at
//! its top). Your own is checked before any disk is touched. It goes in
//! `/etc/bunny/` with this computer's host file, and the first switch and
//! lock run inside the new system, so it starts already matching its config
//! (generation 1, "as installed").

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::layout::{Choices, Uuids};
use super::starter;
use super::system::Account;
use crate::apply::Runner;
use crate::config::{self, Config};

/// Where the config goes in the new system, relative to its root.
pub const DIR: &str = "etc/bunny";
/// Where `--config` repositories are cloned before the install.
const CLONE_DIR: &str = "/run/bunny-install-config";

/// Where the config comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// Written by bunny from your answers.
    Starter,
    /// Your own `bunny.toml`.
    File(PathBuf),
    /// A git repository with `bunny.toml` at the top, already cloned here.
    Repo { url: String, dir: PathBuf },
}

/// A `--config` value that's a git repository, as a URL git understands.
/// `github:you/my-system` is short for `https://github.com/you/my-system`.
pub fn git_url(given: &str) -> Option<String> {
    if let Some(rest) = given.strip_prefix("github:") {
        let rest = rest.trim_matches('/');
        return (rest.split('/').count() == 2 && !rest.contains(' '))
            .then(|| format!("https://github.com/{rest}"));
    }
    let looks_like_git = given.starts_with("https://")
        || given.starts_with("http://")
        || given.starts_with("ssh://")
        || given.starts_with("git@")
        || given.ends_with(".git");
    (looks_like_git && !Path::new(given).exists()).then(|| given.to_string())
}

/// Gets `--config` ready and checks it, before anything is erased.
pub fn prepare(given: Option<&str>, runner: &mut dyn Runner) -> Result<Source> {
    let Some(given) = given else {
        return Ok(Source::Starter);
    };
    let source = match git_url(given) {
        Some(url) => {
            println!("Getting your config from {url}");
            let dir = PathBuf::from(CLONE_DIR);
            if !runner.dry() {
                let _ = std::fs::remove_dir_all(&dir);
            }
            let ok = runner.run(&[
                "git".into(),
                "clone".into(),
                "--quiet".into(),
                url.clone(),
                dir.to_string_lossy().into_owned(),
            ])?;
            if !ok {
                bail!(
                    "Couldn't get {url}.\n  \
                     Check the address and that this computer is online. A private\n  \
                     repository needs its https:// address and a token, or copy the\n  \
                     config onto the USB and use --config with the file instead."
                );
            }
            Source::Repo { url, dir }
        }
        None => {
            let path = PathBuf::from(given);
            if !path.is_file() {
                bail!(
                    "--config: there's no file called {given}.\n  \
                     Give the path to a bunny.toml, or a git repository like github:you/my-system."
                );
            }
            Source::File(path)
        }
    };
    if runner.dry() && matches!(source, Source::Repo { .. }) {
        println!("  (dry run: the repository isn't cloned, so its config isn't checked)");
        return Ok(source);
    }
    let file = config_file(&source).expect("not the starter");
    if !file.is_file() {
        bail!(
            "The repository has no bunny.toml at its top.\n  \
             Put your config there (with any host files in hosts/), then try again."
        );
    }
    let cfg = Config::load_for_host(&file, None)?;
    let problems = cfg.problems();
    if !problems.is_empty() {
        let mut text = format!("{} has problems, so nothing was erased:\n", file.display());
        for p in problems {
            text.push_str(&format!("\n  • {}\n", cfg.show(&p)));
        }
        text.push_str("\nFix them, then run bunny install again.");
        bail!(text);
    }
    println!("✓ Your config ({}) looks good.", file.display());
    Ok(source)
}

/// The `bunny.toml` a source brings (none for the starter).
pub fn config_file(source: &Source) -> Option<PathBuf> {
    match source {
        Source::Starter => None,
        Source::File(path) => Some(path.clone()),
        Source::Repo { dir, .. } => Some(dir.join("bunny.toml")),
    }
}

fn write(runner: &dyn Runner, path: &Path, text: &str) -> Result<()> {
    if runner.dry() {
        super::would(runner, "write", &path.display().to_string());
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Couldn't create {}", parent.display()))?;
    }
    std::fs::write(path, text).with_context(|| format!("Couldn't write {}", path.display()))
}

/// Puts the config and this computer's host file in the new system.
/// Returns the config's path inside the new system's mount.
pub fn put_in_place(
    source: &Source,
    choices: &Choices,
    account: &Account,
    uuids: &Uuids,
    runner: &mut dyn Runner,
) -> Result<PathBuf> {
    let dir = choices.mnt.join(DIR);
    let config_path = dir.join("bunny.toml");
    super::say(
        runner,
        &format!("Writing your config to /{DIR}/bunny.toml"),
        &format!(
            "{}.\nAlso writes hosts/{}.toml with this computer's disk details.",
            match source {
                Source::Starter => "Writes a starter config from your answers",
                Source::File(_) => "Copies your config",
                Source::Repo { .. } => "Copies your config's repository (with its history)",
            },
            account.hostname
        ),
    );
    match source {
        Source::Starter => write(
            runner,
            &config_path,
            &starter::config(account, choices.software),
        )?,
        Source::File(path) => {
            if runner.dry() {
                super::would(
                    runner,
                    "copy",
                    &format!("{} to /{DIR}/bunny.toml", path.display()),
                );
            } else {
                std::fs::create_dir_all(&dir)?;
                std::fs::copy(path, &config_path)
                    .with_context(|| format!("Couldn't copy {}", path.display()))?;
            }
        }
        Source::Repo { dir: from, .. } => {
            // The whole repository, with its history, so `git pull` works later.
            if !runner.run(&[
                "cp".into(),
                "-a".into(),
                format!("{}/.", from.display()),
                dir.to_string_lossy().into_owned(),
            ])? {
                bail!("Couldn't copy your config into the new system.");
            }
        }
    }
    let host_path = config::host_path(&config_path, &account.hostname);
    let host_text = starter::host_file(choices, account, uuids);
    if !runner.dry() && host_path.is_file() {
        // The repository already has this computer's file: keep it, and put
        // the new record next to it.
        let beside = host_path.with_extension("toml.from-install");
        write(runner, &beside, &host_text)?;
        println!(
            "  Kept your hosts/{0}.toml. The disk details from this install are in\n  \
             hosts/{0}.toml.from-install if you want to copy them in.",
            account.hostname
        );
    } else {
        write(runner, &host_path, &host_text)?;
    }
    Ok(config_path)
}

/// What the install put in that the config doesn't have, so the first
/// switch would remove it. Empty means the config covers the whole system.
pub fn missing(cfg: &Config, choices: &Choices) -> Vec<&'static str> {
    starter::boot_packages(choices)
        .into_iter()
        .filter(|atom| !crate::emerge::asked_for(&cfg.packages, atom))
        .collect()
}

/// On a preview USB, a config of your own that installs the released bunny
/// (`app-admin/bunny-bin`): the first switch would replace the USB's newer
/// bunny with a release that may not read the config this install wrote,
/// and every bunny command after that would fail. The switch is skipped,
/// with what to change; until then the USB's copy of bunny stays.
pub fn release_bunny_on_preview(cfg: &Config, preview: bool) -> Option<String> {
    let release = "app-admin/bunny-bin";
    if !preview || !crate::emerge::asked_for(&cfg.packages, release) {
        return None;
    }
    Some(format!(
        "\n⚠ This USB is a preview (bunny's newest code), but your config installs the\n  \
         released bunny ({release}), which may not read what this install wrote.\n  \
         So bunny didn't run the first switch. After restarting, change\n  \
         {release} to {} in your config and run: sudo bunny switch\n  \
         (hosts/<this computer>.toml already accepts its newest version.)",
        starter::PREVIEW_BUNNY
    ))
}

/// Which editor opens the config: `--editor`, else `$EDITOR`, else nano
/// (the maintainer's choice for everyone new), else vi.
pub fn editor(chosen: Option<Editor>) -> String {
    if let Some(e) = chosen {
        return e.command().into();
    }
    std::env::var("EDITOR")
        .ok()
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| {
            if Path::new("/usr/bin/nano").exists() {
                "nano".into()
            } else {
                "vi".into()
            }
        })
}

/// `--editor`: the two the live USB has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Editor {
    Nano,
    Vim,
}

impl Editor {
    pub fn command(self) -> &'static str {
        match self {
            Editor::Nano => "nano",
            Editor::Vim => "vim",
        }
    }
}

/// What answering no to "Edit it again?" does, which depends on where the
/// file came from (roadmap fix 34: the question used to promise "the starter
/// settings that work" everywhere, which only one caller could keep).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IfYouStop {
    /// Stop here: the file keeps your changes, mistake included. For a file
    /// that is yours to keep (`--new-config`), and for `--edit` before the
    /// install, where nothing has been touched yet.
    KeepYourEdits,
    /// Put back the config as it was before this edit (it was checked then)
    /// and go on with it; your edits are saved next to it. For `--edit`
    /// inside the new system, where the install is already done.
    PutBack,
}

impl IfYouStop {
    fn question(self) -> &'static str {
        match self {
            IfYouStop::KeepYourEdits => {
                "Edit it again? (no stops here; the file keeps your edits and the mistake) [Y/n] "
            }
            IfYouStop::PutBack => {
                "Edit it again? (no puts back the config from before, and goes on) [Y/n] "
            }
        }
    }
}

/// How an edit inside the new system ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edited {
    /// The config is good, with your edits.
    Good,
    /// You stopped with a mistake left: the config is back as it was before
    /// the edit, and your edits are in this file next to it.
    PutBack(PathBuf),
}

/// Where your edits go when the config is put back: `bunny.toml.edited`.
pub fn edits_path(config_path: &Path) -> PathBuf {
    let mut name = config_path.as_os_str().to_owned();
    name.push(".edited");
    PathBuf::from(name)
}

/// Lets you edit the config inside the new system (`--edit` with your own
/// `--config`), until it's valid or you stop. Stopping puts the config back
/// as it was before the edit, so the first switch still runs with it.
pub fn edit(config_path: &Path, host: &str, runner: &mut dyn Runner) -> Result<Edited> {
    edit_inner(
        config_path,
        host,
        &editor(None),
        runner,
        IfYouStop::PutBack,
        &mut ask_again,
    )
}

/// Lets you edit a config before anything is installed (`--new-config`, and
/// `--edit` with the starter config), until it's valid or you stop. Stopping
/// leaves the file with your changes and ends with what to do next.
pub fn edit_with(
    config_path: &Path,
    host: &str,
    editor: &str,
    runner: &mut dyn Runner,
) -> Result<()> {
    edit_inner(
        config_path,
        host,
        editor,
        runner,
        IfYouStop::KeepYourEdits,
        &mut ask_again,
    )
    .map(|_| ())
}

/// Asks the question and reads the answer from the keyboard. Ctrl+C, or
/// the end of the input (nobody there to answer), counts as no: it used to
/// count as yes and open the editor again, over and over.
fn ask_again(question: &str) -> Result<String> {
    print!("{question}");
    use std::io::Write;
    std::io::stdout().flush()?;
    Ok(answer_or_no(crate::interrupt::read_line()?))
}

/// The answer read, or "n" when there was none.
fn answer_or_no(line: Option<String>) -> String {
    match line {
        Some(line) => line,
        None => {
            println!();
            "n".into()
        }
    }
}

/// The problems in the config, as the lines to show; empty means good.
fn problems_in(config_path: &Path, host: &str) -> Vec<String> {
    match Config::load_for_host(config_path, Some(host)) {
        Ok(cfg) => cfg
            .problems()
            .into_iter()
            .map(|p| format!("  • {}\n", cfg.show(&p)))
            .collect(),
        Err(err) => vec![crate::progress::say(&format!("  • {err:#}\n"))],
    }
}

fn edit_inner(
    config_path: &Path,
    host: &str,
    editor: &str,
    runner: &mut dyn Runner,
    if_you_stop: IfYouStop,
    ask: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<Edited> {
    let editor = editor.to_string();
    println!(
        "{}",
        crate::progress::say(&format!(
            "\n==> Your config is ready to edit. When you save and close {editor}, bunny \
         checks it. The Guide has examples: \
         https://bunnylinux.org/guide/"
        ))
    );
    // What the file said before, to put back if you stop.
    let before = if runner.dry() {
        None
    } else {
        std::fs::read_to_string(config_path).ok()
    };
    loop {
        if !runner.run(&[editor.clone(), config_path.to_string_lossy().into_owned()])? {
            println!("{editor} didn't finish normally.");
        }
        if runner.dry() {
            return Ok(Edited::Good);
        }
        let problems = problems_in(config_path, host);
        if problems.is_empty() {
            println!("✓ The config looks good.");
            return Ok(Edited::Good);
        }
        for line in &problems {
            println!("{line}");
        }
        let answer = ask(if_you_stop.question())?;
        let answer = answer.trim();
        if !(answer.eq_ignore_ascii_case("n") || answer.eq_ignore_ascii_case("no")) {
            continue;
        }
        let file = config_path.display();
        match (if_you_stop, &before) {
            (IfYouStop::PutBack, Some(before)) => {
                let edits = edits_path(config_path);
                std::fs::copy(config_path, &edits)
                    .with_context(|| format!("Couldn't save your edits as {}", edits.display()))?;
                std::fs::write(config_path, before)
                    .with_context(|| format!("Couldn't put back {file}"))?;
                if problems_in(config_path, host).is_empty() {
                    return Ok(Edited::PutBack(edits));
                }
                // The config had a problem before the edit too (it was
                // checked earlier, so this shouldn't happen): say so plainly.
                bail!(
                    "{file} still has problems, even as it was before this edit, so bunny \
                     didn't apply it.\n  Your edits are in {}.",
                    edits.display()
                );
            }
            _ => {
                // bunny's error printer wraps it, so it isn't wrapped here.
                bail!(
                    "Stopped. Nothing was installed or erased.\n  \
                     {file} keeps your changes, with the mistake above.\n  \
                     Fix that line ({editor} {file}), then check the file with:\n    \
                     bunny install --dry-run --config {file}"
                );
            }
        }
    }
}

/// The first `bunny switch` and `bunny lock`, inside the new system.
/// Returns false (after explaining) if they didn't finish; the system still
/// starts either way, so this never stops the install.
pub fn first_switch(
    choices: &Choices,
    account: &Account,
    config_path: &Path,
    runner: &mut dyn Runner,
) -> Result<bool> {
    let mnt = choices.mnt.to_string_lossy().into_owned();
    if !runner.dry() {
        let cfg = Config::load_for_host(config_path, Some(&account.hostname))?;
        let gone = missing(&cfg, choices);
        if !gone.is_empty() {
            println!(
                "\n⚠ Your config doesn't list some packages this computer needs to start:\n    {}\n  \
                 A switch would remove them, so bunny didn't run one. After restarting,\n  \
                 add them to hosts/{}.toml and run: sudo bunny switch",
                gone.join("\n    "),
                account.hostname
            );
            return Ok(false);
        }
        if let Some(why) = release_bunny_on_preview(&cfg, starter::on_preview_usb()) {
            println!("{why}");
            return Ok(false);
        }
    }
    super::say(
        runner,
        "Applying your config (the first bunny switch)",
        "Runs bunny switch and bunny lock inside the new system, so it starts\n\
         already matching your config, with its first saved version.",
    );
    let switched = runner.run(&[
        "chroot".into(),
        mnt.clone(),
        "/usr/local/bin/bunny".into(),
        "switch".into(),
        "--yes".into(),
        format!("/{DIR}/bunny.toml"),
    ])?;
    if !switched {
        println!(
            "\n⚠ The first bunny switch didn't finish (the message is above). The system is\n  \
             installed and will start. After restarting, run: sudo bunny switch"
        );
        return Ok(false);
    }
    // The switch installed bunny as a package and removed the installer's
    // copy (crate::bunny_copy), unless it couldn't.
    let bunny = if choices.mnt.join(crate::bunny_copy::PACKAGED).is_file()
        && !choices.mnt.join(crate::bunny_copy::COPY).is_file()
    {
        "/usr/bin/bunny"
    } else {
        "/usr/local/bin/bunny"
    };
    let locked = runner.run(&[
        "chroot".into(),
        mnt,
        bunny.into(),
        "lock".into(),
        format!("/{DIR}/bunny.toml"),
    ])?;
    if !locked {
        println!("\n⚠ Couldn't write bunny.lock. After restarting, run: sudo bunny lock");
        return Ok(false);
    }
    Ok(true)
}

/// Makes the new system's `/etc/bunny` a git repository with a first commit,
/// "As installed", so every change after it has a history. A repository
/// your config came from keeps its own history. Problems here are explained
/// and never stop the install.
pub fn start_history(
    source: &Source,
    choices: &Choices,
    account: &Account,
    runner: &mut dyn Runner,
) -> Result<()> {
    let dir = choices.mnt.join(DIR);
    // /etc/bunny belongs to root; without this, `git log` there as your
    // user fails with "detected dubious ownership".
    if let Err(e) = crate::config_repo::trust(&choices.mnt, &format!("/{DIR}"), runner) {
        println!(
            "\n⚠ {e:#}. To read /{DIR}'s history as yourself, run after restarting:\n    \
             sudo git config --system --add safe.directory /{DIR}"
        );
    }
    if matches!(source, Source::Repo { .. }) {
        println!(
            "{}",
            crate::progress::say(&format!(
                "\n  /{DIR} keeps the git history of the repository it came from. To save \
             this computer's hosts/{}.toml there too, run:\n    \
             cd /{DIR} && sudo git add hosts && sudo git commit",
                account.hostname
            ))
        );
        return Ok(());
    }
    super::say(
        runner,
        &format!("Starting your config's history (git, in /{DIR})"),
        "Makes /etc/bunny a git repository with a first commit, \"As installed\",\nso every later change can be saved and sent to GitHub with `bunny publish`.",
    );
    let who = crate::config_repo::Identity::placeholder(&account.username, &account.hostname);
    if !crate::config_repo::start(&dir, &who, "As installed", runner)? {
        println!(
            "{}",
            crate::progress::say(&format!(
                "\n⚠ Couldn't start the git history of /{DIR} (the message is above). \
             Everything else is installed. After restarting, `bunny publish` starts it."
            ))
        );
        return Ok(());
    }
    if !runner.dry() && !choices.mnt.join("usr/bin/git").exists() {
        println!(
            "  ⚠ Your config doesn't install git, so the new system can't read this history\n  \
             yet. After restarting: bunny add dev-vcs/git"
        );
    }
    println!(
        "{}",
        crate::progress::say(&format!(
            "  ✓ First commit: \"As installed\". Commits there are made as {} <{}> \
         (a placeholder email; `bunny publish` puts it on GitHub).",
            who.name, who.email
        ))
    );
    Ok(())
}

/// Removes a cloned `--config` repository from the live system.
pub fn clean_up(source: &Source, runner: &dyn Runner) {
    if let Source::Repo { dir, .. } = source {
        if !runner.dry() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> Account {
        Account {
            username: "you".into(),
            hostname: "laptop".into(),
            ssh: false,
            timezone: "UTC".into(),
            keymap: "us".into(),
        }
    }

    /// Records commands and does nothing.
    #[derive(Default)]
    struct Recorded(Vec<String>);
    impl Runner for Recorded {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            self.0.push(cmd.join(" "));
            Ok(true)
        }
    }

    /// An "editor" that adds a mistake to the file each time it's opened.
    #[derive(Default)]
    struct Breaks(usize);
    impl Runner for Breaks {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            let file = cmd.last().unwrap();
            let mut text = std::fs::read_to_string(file).unwrap();
            text.push_str("this is = = broken\n");
            std::fs::write(file, text).unwrap();
            self.0 += 1;
            Ok(true)
        }
    }

    const GOOD: &str = "packages = [\"app-misc/tmux\"]\n";

    fn a_config() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bunny.toml");
        std::fs::write(&path, GOOD).unwrap();
        (dir, path)
    }

    #[test]
    fn stopping_before_the_install_keeps_your_edits_and_says_so() {
        // --new-config and the early --edit: no keeps the file as you left
        // it, and the question says that (roadmap fix 34).
        let (_dir, path) = a_config();
        let mut asked = Vec::new();
        let err = edit_inner(
            &path,
            "laptop",
            "nano",
            &mut Breaks::default(),
            IfYouStop::KeepYourEdits,
            &mut |q: &str| {
                asked.push(q.to_string());
                Ok("n".into())
            },
        )
        .unwrap_err();
        // Compared with the line breaks taken out.
        let err = format!("{err:#}")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            asked,
            ["Edit it again? (no stops here; the file keeps your edits and the mistake) [Y/n] "]
        );
        assert!(!asked[0].contains("starter settings"));
        assert!(asked[0].chars().count() <= 80);
        assert!(err.contains("Nothing was installed or erased"), "{err}");
        assert!(err.contains("keeps your changes"), "{err}");
        assert!(err.contains("bunny install --dry-run --config"), "{err}");
        assert!(err.contains(&format!("nano {}", path.display())), "{err}");
        // The file is as you left it, mistake included.
        let now = std::fs::read_to_string(&path).unwrap();
        assert!(now.contains("this is = = broken"), "{now}");
        assert!(!edits_path(&path).exists());
    }

    #[test]
    fn stopping_inside_the_new_system_puts_the_config_back() {
        // The late --edit: no puts back what was there before the edit (it
        // was checked then) and saves your edits next to it.
        let (_dir, path) = a_config();
        let mut asked = Vec::new();
        let edited = edit_inner(
            &path,
            "laptop",
            "nano",
            &mut Breaks::default(),
            IfYouStop::PutBack,
            &mut |q: &str| {
                asked.push(q.to_string());
                Ok("no".into())
            },
        )
        .unwrap();
        assert_eq!(
            asked,
            ["Edit it again? (no puts back the config from before, and goes on) [Y/n] "]
        );
        let edits = edits_path(&path);
        assert_eq!(edited, Edited::PutBack(edits.clone()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), GOOD);
        let kept = std::fs::read_to_string(&edits).unwrap();
        assert!(kept.contains("this is = = broken"), "{kept}");
        assert_eq!(edits.file_name().unwrap(), "bunny.toml.edited");
    }

    #[test]
    fn yes_opens_the_editor_again() {
        let (_dir, path) = a_config();
        let mut editor = Breaks::default();
        let mut answers = vec!["n".to_string(), String::new(), "y".to_string()];
        let _ = edit_inner(
            &path,
            "laptop",
            "nano",
            &mut editor,
            IfYouStop::KeepYourEdits,
            &mut |_q: &str| Ok(answers.pop().unwrap()),
        );
        // y, then Enter (yes is the default), then n: three times in the editor.
        assert_eq!(editor.0, 3);
    }

    #[test]
    fn ctrl_c_or_no_input_counts_as_no() {
        assert_eq!(answer_or_no(None), "n");
        assert_eq!(answer_or_no(Some(String::new())), "");
        assert_eq!(answer_or_no(Some("y".into())), "y");
    }

    #[test]
    fn a_good_config_asks_nothing() {
        let (_dir, path) = a_config();
        let mut asked = 0;
        let edited = edit_inner(
            &path,
            "laptop",
            "nano",
            &mut Recorded::default(),
            IfYouStop::PutBack,
            &mut |_q: &str| {
                asked += 1;
                Ok("n".into())
            },
        )
        .unwrap();
        assert_eq!(edited, Edited::Good);
        assert_eq!(asked, 0);
        assert!(!edits_path(&path).exists());
    }

    #[test]
    fn understands_git_addresses() {
        assert_eq!(
            git_url("github:you/my-system").as_deref(),
            Some("https://github.com/you/my-system")
        );
        assert_eq!(
            git_url("https://example.org/you/system.git").as_deref(),
            Some("https://example.org/you/system.git")
        );
        assert_eq!(git_url("github:you"), None);
        assert_eq!(git_url("/root/bunny.toml"), None);
        assert_eq!(git_url("bunny.toml"), None);
    }

    #[test]
    fn checks_your_config_before_anything_is_erased() {
        let dir = tempfile::tempdir().unwrap();
        let good = dir.path().join("good.toml");
        std::fs::write(&good, "packages = [\"app-misc/tmux\"]\n").unwrap();
        let bad = dir.path().join("bad.toml");
        std::fs::write(&bad, "packages = [\"tmux\"]\n").unwrap();
        let mut r = Recorded::default();
        assert_eq!(
            prepare(Some(good.to_str().unwrap()), &mut r).unwrap(),
            Source::File(good.clone())
        );
        let err = prepare(Some(bad.to_str().unwrap()), &mut r)
            .unwrap_err()
            .to_string();
        assert!(err.contains("nothing was erased"), "{err}");
        assert!(err.contains("isn't a full package name"), "{err}");
        let err = prepare(Some("/nope.toml"), &mut r).unwrap_err().to_string();
        assert!(err.contains("there's no file called /nope.toml"), "{err}");
        assert_eq!(prepare(None, &mut r).unwrap(), Source::Starter);
        assert!(r.0.is_empty());
    }

    #[test]
    fn a_preview_stops_before_installing_an_older_bunny() {
        let release = Config::parse("packages = [\"app-admin/bunny-bin\"]\n").unwrap();
        let why = release_bunny_on_preview(&release, true).expect("stops on a preview");
        assert!(
            why.contains("change\n  app-admin/bunny-bin to app-admin/bunny"),
            "{why}"
        );
        // A release USB installs the release, as before.
        assert_eq!(release_bunny_on_preview(&release, false), None);
        // The compiled bunny is fine: the host file accepts its newest version.
        let compiled = Config::parse("packages = [\"app-admin/bunny\"]\n").unwrap();
        assert_eq!(release_bunny_on_preview(&compiled, true), None);
    }

    #[test]
    fn writes_the_starter_config_and_host_file() {
        let mnt = tempfile::tempdir().unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt: mnt.path().to_path_buf(),
            ..Default::default()
        };
        let path = put_in_place(
            &Source::Starter,
            &choices,
            &account(),
            &Uuids::default(),
            &mut Recorded::default(),
        )
        .unwrap();
        assert_eq!(path, mnt.path().join("etc/bunny/bunny.toml"));
        let cfg = Config::load_for_host(&path, Some("laptop")).unwrap();
        assert!(cfg.problems().is_empty());
        assert_eq!(cfg.host.as_ref().unwrap().name, "laptop");
        // Everything the install put in is in the config, so the first
        // switch removes nothing.
        assert!(missing(&cfg, &choices).is_empty());
        for atom in super::super::system::packages(&choices) {
            assert!(cfg.packages.iter().any(|p| p == atom), "{atom}");
        }
        // The same with a slot written behind a name: still in the config.
        let mut cfg = cfg;
        for p in &mut cfg.packages {
            p.push_str(":0");
        }
        assert!(missing(&cfg, &choices).is_empty());
        cfg.packages.clear();
        assert!(!missing(&cfg, &choices).is_empty());
    }

    #[test]
    fn keeps_a_host_file_your_repository_already_has() {
        let mnt = tempfile::tempdir().unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt: mnt.path().to_path_buf(),
            ..Default::default()
        };
        let hosts = mnt.path().join("etc/bunny/hosts");
        std::fs::create_dir_all(&hosts).unwrap();
        std::fs::write(hosts.join("laptop.toml"), "packages = []\n").unwrap();
        let repo = tempfile::tempdir().unwrap();
        let mut r = Recorded::default();
        put_in_place(
            &Source::Repo {
                url: "https://example.org/x".into(),
                dir: repo.path().to_path_buf(),
            },
            &choices,
            &account(),
            &Uuids::default(),
            &mut r,
        )
        .unwrap();
        assert!(r.0[0].starts_with("cp -a "), "{:?}", r.0);
        assert_eq!(
            std::fs::read_to_string(hosts.join("laptop.toml")).unwrap(),
            "packages = []\n"
        );
        assert!(hosts.join("laptop.toml.from-install").is_file());
    }

    #[test]
    fn starts_the_history_after_the_first_switch() {
        let mnt = tempfile::tempdir().unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt: mnt.path().to_path_buf(),
            ..Default::default()
        };
        std::fs::create_dir_all(mnt.path().join("etc/bunny")).unwrap();
        let mut r = Recorded::default();
        start_history(&Source::Starter, &choices, &account(), &mut r).unwrap();
        let d = mnt.path().join("etc/bunny");
        let d = d.display();
        assert_eq!(
            r.0,
            [
                format!("git -C {d} init --quiet -b main"),
                format!("git -C {d} config user.name you"),
                format!("git -C {d} config user.email you@laptop.local"),
                format!("git -C {d} add --all"),
                format!("git -C {d} commit --quiet -m As installed"),
            ]
        );
        assert!(mnt.path().join("etc/bunny/.gitignore").is_file());
        // Your user can read it: git trusts /etc/bunny system-wide.
        assert!(crate::config_repo::trusted(mnt.path(), "/etc/bunny"));

        // A config from a repository keeps that repository's history, and
        // is readable too.
        std::fs::remove_file(mnt.path().join("etc/gitconfig")).unwrap();
        let mut r = Recorded::default();
        let repo = Source::Repo {
            url: "https://example.org/x".into(),
            dir: "/run/x".into(),
        };
        start_history(&repo, &choices, &account(), &mut r).unwrap();
        assert!(r.0.is_empty(), "{:?}", r.0);
        assert!(crate::config_repo::trusted(mnt.path(), "/etc/bunny"));
    }

    #[test]
    fn wont_switch_away_what_the_computer_needs_to_start() {
        let mnt = tempfile::tempdir().unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt: mnt.path().to_path_buf(),
            ..Default::default()
        };
        let path = mnt.path().join("etc/bunny/bunny.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "packages = [\"app-misc/tmux\"]\n").unwrap();
        let mut r = Recorded::default();
        assert!(!first_switch(&choices, &account(), &path, &mut r).unwrap());
        assert!(r.0.is_empty(), "no switch was run: {:?}", r.0);

        // With the host file, it runs the switch and the lock inside.
        let host = config::host_path(&path, "laptop");
        std::fs::create_dir_all(host.parent().unwrap()).unwrap();
        std::fs::write(
            &host,
            starter::host_file(&choices, &account(), &Uuids::default()),
        )
        .unwrap();
        let mut r = Recorded::default();
        assert!(first_switch(&choices, &account(), &path, &mut r).unwrap());
        let m = mnt.path().display();
        assert_eq!(
            r.0,
            [
                format!("chroot {m} /usr/local/bin/bunny switch --yes /etc/bunny/bunny.toml"),
                format!("chroot {m} /usr/local/bin/bunny lock /etc/bunny/bunny.toml"),
            ]
        );
    }
}
