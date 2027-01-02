use super::install::interrupted_message;
use super::package_use::copy_tree;
use super::*;

#[test]
fn explains_a_ctrl_c_during_install() {
    let outcome = Outcome {
        snapshot: Some(PathBuf::from("/.snapshots/bunny-20261118-042343")),
        log: Some(PathBuf::from("/var/log/bunny/20261118-042343-emerge.log")),
        ..Outcome::default()
    };
    let text = interrupted_message(
        Some(&(102, 102, "www-client/firefox".to_string())),
        &["www-client/firefox".to_string()],
        &outcome,
        "bunny switch",
    );
    assert!(
        text.starts_with("Stopped with Ctrl+C while installing."),
        "{text}"
    );
    assert!(
        text.contains(
            "101 of 102 packages finished installing.\n  www-client/firefox was in progress"
        ),
        "{text}"
    );
    assert!(
        text.contains("Your config still lists www-client/firefox"),
        "{text}"
    );
    assert!(text.contains("`bunny rollback`, then restart"), "{text}");
    assert!(text.contains("/.snapshots/bunny-20261118-042343"), "{text}");
    assert!(
        text.contains("`bunny switch` picks up where this stopped"),
        "{text}"
    );
    assert!(
        text.contains("emerge's output so far is in /var/log/bunny/"),
        "{text}"
    );

    let early = interrupted_message(None, &[], &Outcome::default(), "bunny update");
    assert!(early.contains("`bunny update` picks up"), "{early}");
    assert!(
        early.contains("hadn't started installing anything"),
        "{early}"
    );
    assert!(
        !early.contains("rollback"),
        "no snapshot, so no rollback to offer: {early}"
    );
}
use crate::plan;

/// Records commands instead of running them.
#[derive(Default)]
struct Recorder {
    commands: Vec<String>,
    fail: Option<&'static str>,
    /// What emerge "prints" when its output is captured.
    emerge_output: String,
}

impl Runner for Recorder {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        let line = cmd.join(" ");
        let ok = self.fail.is_none_or(|f| !line.contains(f));
        self.commands.push(line);
        Ok(ok)
    }

    fn run_captured(&mut self, cmd: &[String]) -> Result<(bool, String)> {
        Ok((self.run(cmd)?, self.emerge_output.clone()))
    }
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .unwrap()
}

#[test]
fn system_runner_captures_and_passes_through() {
    // A question with no newline (like emerge's "[Yes/No]"), output on
    // both stdout and stderr, and a failing exit code.
    let cmd = cmd(&[
        "sh",
        "-c",
        "printf 'Continue? [Yes/No] '; echo oops >&2; echo done; exit 3",
    ]);
    let (ok, text) = SystemRunner.run_captured(&cmd).unwrap();
    assert!(!ok);
    assert!(text.contains("Continue? [Yes/No] "), "{text}");
    assert!(text.contains("oops"), "{text}");
    assert!(text.contains("done"), "{text}");
}

#[test]
fn failed_emerge_is_explained() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Recorder {
        fail: Some("@world"),
        emerge_output: fixture("use-change-swtpm.txt"),
        ..Default::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &opts())
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("emerge stopped"), "{err}");
    assert!(err.contains("✗ swtpm needs gnutls"), "{err}");
    assert!(err.contains("[pkg.\"net-libs/gnutls\"]"), "{err}");
    assert!(err.contains("Nothing is lost"), "{err}");
    assert!(err.contains("bunny-20261116-120000"), "{err}");
}

#[test]
fn unknown_emerge_failure_says_so() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Recorder {
        fail: Some("@world"),
        emerge_output: "something new and strange\n".into(),
        ..Default::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &opts())
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("doesn't recognise emerge's message yet"),
        "{err}"
    );
}

#[test]
fn emerge_notices_become_tips() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Recorder {
        emerge_output: format!("\u{1b}[32m*\u{1b}[0m{}", fixture("news-and-depclean.txt")),
        ..Default::default()
    };
    let outcome = switch(&config, root.path(), &plan, &mut runner, &opts()).unwrap();
    // The news is passed on; emerge's "remove unused packages" reminder
    // isn't, since bunny just did that.
    assert_eq!(outcome.tips.len(), 1, "{:#?}", outcome.tips);
    assert!(outcome.tips[0].contains("26 announcements"));
}

#[test]
fn kept_lines_remember_their_file_on_later_switches() {
    let root = fake_system();
    let r = root.path();
    let use_dir = r.join(portage::PACKAGE_USE_DIR);
    std::fs::create_dir_all(&use_dir).unwrap();
    std::fs::write(use_dir.join("ranges"), "<dev-lang/rust-2 nightly\n").unwrap();
    let config = Config::parse(CONFIG).unwrap();
    for _ in 0..2 {
        let plan = plan::make(&config, r).unwrap();
        let mut runner = Recorder::default();
        switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    }
    let kept = std::fs::read_to_string(use_dir.join(portage::KEPT_USE_FILE)).unwrap();
    assert!(
        kept.contains("# from /etc/portage/package.use/ranges\n<dev-lang/rust-2 nightly"),
        "{kept}"
    );
    assert!(!kept.contains(portage::KEPT_USE_FILE), "{kept}");
}

#[test]
fn asks_emerge_for_colors_on_a_terminal() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Recorder::default();
    let opts = Options {
        color: true,
        ..opts()
    };
    switch(&config, root.path(), &plan, &mut runner, &opts).unwrap();
    assert!(
        runner.commands[1].contains("--color=y @world"),
        "{}",
        runner.commands[1]
    );
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn fake_system() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        portage::WORLD_FILE,
        "app-editors/neovim\napp-misc/old\n",
    );
    write(
        root,
        "etc/portage/package.use/mine",
        "www-client/firefox pgo\n",
    );
    write(root, "etc/portage/package.use/odd", "<dev-libs/x-2 y\n");
    write(root, "etc/init.d/sshd", "");
    std::fs::create_dir_all(root.join(".snapshots")).unwrap();
    dir
}

fn opts() -> Options {
    Options {
        yes: false,
        stamp: "20261116-120000".into(),
        update_all: false,
        color: false,
        // These tests cover emerge's own output and questions; the quiet
        // path has its own tests below.
        verbose: true,
        confirm: |_, _| Ok(true),
    }
}

const CONFIG: &str = r#"
    packages = ["app-editors/neovim", "app-shells/zsh"]
    services = ["sshd", "bluetooth"]
    [pkg."www-client/firefox"]
    use = ["pgo", "-telemetry"]
"#;

/// Builds startup images (dracut makes the file it's asked for).
#[derive(Default)]
struct ImageBuilder {
    commands: Vec<String>,
}

impl Runner for ImageBuilder {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        self.commands.push(cmd.join(" "));
        if cmd[0] == "dracut" {
            std::fs::write(&cmd[2], "image with the console settings").unwrap();
        }
        Ok(true)
    }
}

#[test]
fn new_dracut_settings_for_the_console_rebuild_the_startup_images() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/share/consolefonts/eurlatgr.psfu.gz", "font");
    write(r, "etc/init.d/consolefont", "");
    write(r, "etc/conf.d/consolefont", "consolefont=\"default8x16\"\n");
    write(r, "usr/bin/dracut", "");
    write(r, "boot/initramfs-6.18.67.img", "old image");
    std::fs::create_dir_all(r.join("lib/modules/6.18.67")).unwrap();
    let config = Config::parse(r#"packages = ["app-editors/neovim", "app-misc/old"]"#).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(
        plan.console_font
            .contains(&crate::console_font::Step::Dracut),
        "{:?}",
        plan.console_font
    );
    let mut runner = ImageBuilder::default();
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let image = r.join("boot/initramfs-6.18.67.img");
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c == &format!("dracut --force {}.bunny-new 6.18.67", image.display())),
        "{:#?}",
        runner.commands
    );
    assert_eq!(
        std::fs::read_to_string(&image).unwrap(),
        "image with the console settings"
    );
    assert_eq!(
        std::fs::read_to_string(outcome.backup_dir.join("initramfs-6.18.67.img")).unwrap(),
        "old image"
    );
    assert!(r.join(crate::console_font::DRACUT_CONF).is_file());
}

#[test]
fn a_switch_sets_up_the_console_font_on_an_existing_system() {
    // An existing Gentoo system: kbd's font and OpenRC's consolefont
    // service, with Gentoo's stock setting. Only bunny install set the
    // font up before.
    let root = fake_system();
    let r = root.path();
    write(r, "usr/share/consolefonts/eurlatgr.psfu.gz", "font");
    write(r, "etc/init.d/consolefont", "");
    write(r, "etc/conf.d/consolefont", "consolefont=\"default8x16\"\n");
    let config = Config::parse(r#"packages = ["app-editors/neovim", "app-misc/old"]"#).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.console_font.len(), 3, "{:?}", plan.console_font);
    let shown = plan.render();
    assert!(shown.contains("Console font, so ✓ ✗ ⚠ show"), "{shown}");
    assert!(plan.summary().contains("console font"));

    let mut runner = Recorder::default();
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let c = &runner.commands;
    assert!(
        c.iter().any(|l| l.contains(" make-console-font ")),
        "{c:#?}"
    );
    assert!(
        c.iter().any(|l| l == "rc-update add consolefont boot"),
        "{c:#?}"
    );
    assert_eq!(
        std::fs::read_to_string(r.join("etc/conf.d/consolefont")).unwrap(),
        "consolefont=\"bunny\"\n"
    );
    assert_eq!(
        std::fs::read_to_string(outcome.backup_dir.join("etc/conf.d/consolefont")).unwrap(),
        "consolefont=\"default8x16\"\n"
    );
}

#[test]
fn switches_a_system() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Recorder::default();
    let outcome = switch(&config, root.path(), &plan, &mut runner, &opts()).unwrap();

    // Commands, in order: snapshot, install, remove (asks), enable + start service.
    assert_eq!(runner.commands.len(), 5, "{:#?}", runner.commands);
    assert!(runner.commands[0].starts_with("btrfs subvolume snapshot -r "));
    assert!(runner.commands[0].ends_with(".snapshots/bunny-20261116-120000"));
    assert_eq!(
        runner.commands[1],
        "emerge --update --deep --newuse --verbose --ask @world"
    );
    assert_eq!(runner.commands[2], "emerge --depclean --ask");
    assert_eq!(runner.commands[3], "rc-update add sshd default");
    assert_eq!(runner.commands[4], "rc-service sshd start");

    // bluetooth isn't installed: noted, not enabled.
    assert!(outcome.notes.iter().any(|n| n.contains("bluetooth")));

    // Files: world written, package.use adopted, old files backed up.
    let r = root.path();
    assert_eq!(
        std::fs::read_to_string(r.join(portage::WORLD_FILE)).unwrap(),
        "app-editors/neovim\napp-shells/zsh\n"
    );
    let use_dir = r.join(portage::PACKAGE_USE_DIR);
    let bunny_file = std::fs::read_to_string(use_dir.join(portage::BUNNY_USE_FILE)).unwrap();
    assert!(bunny_file.contains("www-client/firefox pgo -telemetry"));
    let kept = std::fs::read_to_string(use_dir.join(portage::KEPT_USE_FILE)).unwrap();
    assert!(kept.contains("<dev-libs/x-2 y"));
    assert!(!use_dir.join("mine").exists());
    assert!(outcome.backup_dir.join("package.use/mine").exists());
    assert!(outcome.backup_dir.join("world").exists());

    // Afterwards the plan has no USE or world differences left.
    let after = plan::make(&config, r).unwrap();
    assert!(after.use_changes.is_empty(), "{:#?}", after.use_changes);
    assert!(after.add_packages.is_empty() && after.remove_packages.is_empty());
}

#[test]
fn services_only_start_where_openrc_runs() {
    // A system still being installed: they start with the computer.
    let root = fake_system();
    let r = root.path();
    write(r, "etc/init.d/sshd", "");
    let config =
        Config::parse("packages = [\"app-editors/neovim\"]\nservices = [\"sshd\"]\n").unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Recorder::default();
    let mut services = services::ServiceCommands::new(false);
    services.running = false;
    let mut outcome = Outcome::default();
    enable_services(&config, r, &plan, &mut runner, &mut services, &mut outcome).unwrap();
    assert_eq!(runner.commands, ["rc-update add sshd default"]);
    assert!(outcome.notes.is_empty(), "{:?}", outcome.notes);
}

#[test]
fn desktop_section_sets_up_elogind() {
    let root = fake_system();
    let r = root.path();
    write(r, "etc/init.d/dbus", "");
    write(r, "etc/init.d/elogind", "");
    let config = Config::parse(
        "packages = [\"app-editors/neovim\"]\nservices = [\"sshd\"]\n\
         [desktop]\nwayland = true\n",
    )
    .unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Recorder::default();
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();

    let services: Vec<&String> = runner
        .commands
        .iter()
        .filter(|c| c.starts_with("rc-"))
        .collect();
    assert_eq!(
        services,
        [
            "rc-update add dbus default",
            "rc-service dbus start",
            "rc-update add elogind boot",
            "rc-service elogind start",
            "rc-update add sshd default",
            "rc-service sshd start",
        ]
    );
    assert_eq!(
        std::fs::read_to_string(r.join(portage::WORLD_FILE)).unwrap(),
        "app-editors/neovim\nsys-apps/dbus\nsys-auth/elogind\n"
    );
    let bunny_file = std::fs::read_to_string(
        r.join(portage::PACKAGE_USE_DIR)
            .join(portage::BUNNY_USE_FILE),
    )
    .unwrap();
    assert!(
        bunny_file.contains("sys-auth/pambase elogind\n"),
        "{bunny_file}"
    );
    assert!(
        bunny_file.contains("sys-auth/seatd elogind\n"),
        "{bunny_file}"
    );
    assert!(
        outcome
            .notes
            .iter()
            .any(|n| n.contains("Restart the computer once before starting a desktop")),
        "{:#?}",
        outcome.notes
    );
    // One note about it, not "log out" as well.
    assert!(
        !outcome
            .notes
            .iter()
            .any(|n| n.contains("Log out and back in")),
        "{:#?}",
        outcome.notes
    );

    // Afterwards there's nothing left to do for it.
    write(r, "etc/runlevels/boot/elogind", "");
    write(r, "etc/runlevels/default/dbus", "");
    write(r, "etc/runlevels/default/sshd", "");
    let after = plan::make(&config, r).unwrap();
    assert!(after.use_changes.is_empty(), "{:#?}", after.use_changes);
    assert!(after.enable_services.is_empty() && after.add_packages.is_empty());
}

#[test]
fn yes_skips_emerge_questions_but_never_for_removal() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Recorder::default();
    let opts = Options {
        yes: true,
        ..opts()
    };
    switch(&config, root.path(), &plan, &mut runner, &opts).unwrap();
    assert!(!runner.commands[1].contains("--ask"));
    assert_eq!(runner.commands[2], "emerge --depclean --ask");
}

#[test]
fn failed_snapshot_changes_nothing() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Recorder {
        fail: Some("snapshot"),
        ..Default::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &opts()).unwrap_err();
    assert!(err.to_string().contains("nothing was changed"));
    assert_eq!(runner.commands.len(), 1);
    assert!(root.path().join("etc/portage/package.use/mine").exists());
}

#[test]
fn failed_emerge_points_to_the_backup() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Recorder {
        fail: Some("@world"),
        ..Default::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &opts()).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("backed up in"), "{text}");
    assert!(text.contains("bunny-20261116-120000"), "{text}");
}

#[test]
fn running_twice_is_safe() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    for stamp in ["a", "b"] {
        let plan = plan::make(&config, root.path()).unwrap();
        let opts = Options {
            yes: true,
            stamp: stamp.into(),
            update_all: false,
            color: false,
            verbose: true,
            confirm: |_, _| Ok(true),
        };
        switch(&config, root.path(), &plan, &mut Recorder::default(), &opts).unwrap();
    }
    let kept = std::fs::read_to_string(
        root.path()
            .join(portage::PACKAGE_USE_DIR)
            .join(portage::KEPT_USE_FILE),
    )
    .unwrap();
    // The kept line is still there exactly once.
    assert_eq!(kept.matches("<dev-libs/x-2 y").count(), 1, "{kept}");
}

/// Answers each command with canned output (matched by a piece of the
/// command line), and feeds it line by line like emerge would.
#[derive(Default)]
struct Scripted {
    commands: Vec<String>,
    replies: Vec<(&'static str, bool, String)>,
    /// What bunny's Portage helper answers, per command (`plan`,
    /// `depclean`). Not listed: the helper isn't available.
    helper: Vec<(&'static str, String)>,
    /// What other read-only commands answer (`portageq`), by a piece of
    /// the command line. Not listed: no answer.
    outputs: Vec<(&'static str, &'static str)>,
}

impl Scripted {
    fn reply(&mut self, line: &str) -> (bool, String) {
        self.commands.push(line.to_string());
        self.replies
            .iter()
            .find(|(pat, _, _)| line.contains(pat))
            .map(|(_, ok, out)| (*ok, out.clone()))
            .unwrap_or((true, String::new()))
    }
}

impl Runner for Scripted {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        Ok(self.reply(&cmd.join(" ")).0)
    }

    fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
        // The helper's command line holds the whole script; record just
        // what it was asked.
        if cmd[0] == "python3" && cmd[1] == "-c" {
            let asked = cmd[3..].join(" ");
            self.commands.push(format!("(helper) {asked}"));
            return Ok(self
                .helper
                .iter()
                .find(|(what, _)| *what == asked)
                .map(|(_, json)| json.clone()));
        }
        let line = cmd.join(" ");
        Ok(self
            .outputs
            .iter()
            .find(|(pat, _)| line.contains(pat))
            .map(|(_, out)| {
                self.commands.push(line.clone());
                out.to_string()
            }))
    }

    fn run_quiet(
        &mut self,
        cmd: &[String],
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(bool, String)> {
        let (ok, out) = self.reply(&cmd.join(" "));
        out.lines().for_each(on_line);
        Ok((ok, out))
    }
}

fn quiet(yes: bool, answer: bool) -> Options {
    Options {
        yes,
        verbose: false,
        confirm: if answer {
            |_, _| Ok(true)
        } else {
            |_, _| Ok(false)
        },
        ..opts()
    }
}

const PRETEND: &str = "[binary   N     ] acct-group/nullmail-0-r2::gentoo\n\
                       [binary   N     ] app-misc/tmux-3.6a::gentoo\n\
                       [binary   N     ] app-editors/neovim-0.11.5::gentoo\n\
                       [binary   N     ] app-shells/zsh-5.9-r6::gentoo\n";
const INSTALL: &str = ">>> Emerging binary (1 of 2) acct-group/nullmail-0-r2::gentoo\n\
                       >>> Emerging binary (2 of 2) app-misc/tmux-3.6a::gentoo\n\
                       \n * Messages for package app-misc/tmux-3.6a:\n\n * Read the manual.\n";

#[test]
fn quiet_install_asks_emerge_first_then_installs_without_its_questions() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![
            ("--pretend --update", true, PRETEND.into()),
            ("--quiet-build=y", true, INSTALL.into()),
        ],
        ..Scripted::default()
    };
    let outcome = switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(false, true),
    )
    .unwrap();
    let emerges: Vec<&String> = runner
        .commands
        .iter()
        .filter(|c| c.starts_with("emerge --"))
        .collect();
    assert!(emerges[0].starts_with("emerge --pretend --update --deep --newuse"));
    assert!(emerges[1].contains("--quiet-build=y @world"));
    // emerge never asks itself, even if EMERGE_DEFAULT_OPTS says --ask.
    assert!(emerges[1].contains("--ask=n"), "{}", emerges[1]);
    assert!(
        !emerges[1].replace("--ask=n", "").contains("--ask"),
        "{}",
        emerges[1]
    );
    assert_eq!(
        outcome.messages,
        [(
            "app-misc/tmux".to_string(),
            vec!["Read the manual.".to_string()]
        )]
    );
    let log = outcome.log.expect("log saved");
    assert!(std::fs::read_to_string(log)
        .unwrap()
        .contains(">>> Emerging binary (2 of 2)"));
}

#[test]
fn a_message_to_enable_a_service_the_switch_enabled_is_left_out() {
    let root = fake_system();
    let r = root.path();
    write(r, "etc/init.d/elogind", "");
    let config =
        Config::parse("packages = [\"app-misc/tmux\"]\nservices = [\"elogind\"]\n").unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.enable_services, ["elogind"]);
    let install = format!(
        "{INSTALL}\n * Messages for package sys-auth/elogind-255.17:\n\n\
         * elogind is currently not started from any runlevel.\n\
         * You may add it to the boot runlevel by:\n\
         * # rc-update add elogind boot\n * \n\
         * Alternatively, you can leave elogind out of any\n\
         * runlevel. It will then be started automatically\n\
         * when the first service calls it via dbus, or\n\
         * the first user logs into the system.\n"
    );
    let mut runner = Scripted {
        replies: vec![
            ("--pretend --update", true, PRETEND.into()),
            ("--quiet-build=y", true, install),
        ],
        ..Scripted::default()
    };
    let outcome = switch(&config, r, &plan, &mut runner, &quiet(false, true)).unwrap();
    assert_eq!(
        outcome.messages,
        [(
            "app-misc/tmux".to_string(),
            vec!["Read the manual.".to_string()]
        )]
    );
    // emerge's log still has it.
    let log = std::fs::read_to_string(outcome.log.expect("log saved")).unwrap();
    assert!(log.contains("not started from any runlevel"));
}

#[test]
fn a_message_stays_when_enabling_the_service_failed() {
    let root = fake_system();
    let r = root.path();
    write(r, "etc/init.d/elogind", "");
    let config =
        Config::parse("packages = [\"app-misc/tmux\"]\nservices = [\"elogind\"]\n").unwrap();
    let plan = plan::make(&config, r).unwrap();
    let install = format!(
        "{INSTALL}\n * Messages for package sys-auth/elogind-255.17:\n\n\
         * # rc-update add elogind boot\n"
    );
    let mut runner = Scripted {
        replies: vec![
            ("--pretend --update", true, PRETEND.into()),
            ("--quiet-build=y", true, install),
            ("rc-update add elogind", false, "no".into()),
        ],
        ..Scripted::default()
    };
    let outcome = switch(&config, r, &plan, &mut runner, &quiet(false, true)).unwrap();
    assert_eq!(outcome.messages.len(), 2, "{:?}", outcome.messages);
}

/// emerge's answer for a package that only has a testing version, asked
/// about by name.
const MASKED: &str = "!!! All ebuilds that could satisfy \"app-shells/zsh\" have been masked.\n\
                      !!! One of the following masked packages is required to complete your request:\n\
                      - app-shells/zsh-5.9-r6::gentoo (masked by: ~amd64 keyword)\n";

#[test]
fn a_package_emerge_quietly_leaves_out_is_explained_not_ignored() {
    // Updating @world, emerge skips a package it can't install (only a
    // testing version) with a warning, and plans nothing for it. bunny
    // must not then say the system matches the config.
    let root = fake_system();
    let world = portage::world_path(root.path());
    let world_before = std::fs::read_to_string(&world).unwrap();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    assert!(plan.add_packages.contains(&"app-shells/zsh".to_string()));
    let mut runner = Scripted {
        replies: vec![
            (
                "--pretend --update",
                true,
                "[binary   N     ] app-editors/neovim-0.11.5::gentoo\n".into(),
            ),
            (
                "--pretend --verbose --color=n --ask=n app-shells/zsh",
                false,
                MASKED.into(),
            ),
        ],
        ..Scripted::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &quiet(true, true))
        .unwrap_err()
        .to_string();
    assert!(err.contains("nothing was changed"), "{err}");
    assert!(err.contains("app-shells/zsh"), "{err}");
    assert!(!runner.commands.iter().any(|c| c.contains("--quiet-build")));
    assert_eq!(std::fs::read_to_string(&world).unwrap(), world_before);
}

#[test]
fn saying_no_to_extra_packages_puts_everything_back() {
    let root = fake_system();
    let use_dir = root.path().join(portage::PACKAGE_USE_DIR);
    let world = portage::world_path(root.path());
    let world_before = std::fs::read_to_string(&world).unwrap();
    let files_before: Vec<_> = std::fs::read_dir(&use_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();

    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![("--pretend --update", true, PRETEND.into())],
        ..Scripted::default()
    };
    let err = switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(false, false),
    )
    .unwrap_err();
    assert!(err.is::<Cancelled>());
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c.starts_with("btrfs subvolume delete")),
        "the empty generation is deleted: {:?}",
        runner.commands
    );
    assert!(!runner.commands.iter().any(|c| c.contains("--quiet-build")));
    assert_eq!(std::fs::read_to_string(&world).unwrap(), world_before);
    let mut files_after: Vec<_> = std::fs::read_dir(&use_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let mut files_before = files_before;
    files_before.sort();
    files_after.sort();
    assert_eq!(files_after, files_before);
}

#[test]
fn use_changes_emerge_still_wants_are_offered_and_nothing_changes() {
    // The helper finds nothing more (the scripted runner gives it no
    // answer), but emerge's own message lists USE changes: bunny offers
    // those instead of stopping (December 5, firefox-bin's second round).
    let root = fake_system();
    let world = portage::world_path(root.path());
    let world_before = std::fs::read_to_string(&world).unwrap();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![("--pretend --update", false, fixture("use-change-swtpm.txt"))],
        ..Scripted::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap_err();
    let Ok(NeedsChanges(resolution)) = err.downcast::<NeedsChanges>() else {
        panic!("expected the USE changes to be offered");
    };
    let gnutls = &resolution.use_flags["net-libs/gnutls"];
    assert_eq!(gnutls.get("pkcs11"), Some(&true));
    assert_eq!(gnutls.get("tools"), Some(&true));
    assert_eq!(std::fs::read_to_string(&world).unwrap(), world_before);
}

#[test]
fn a_newer_slot_held_back_by_the_lock_is_a_choice_and_nothing_changes() {
    // The G16, December 16: Firefox picked LLVM 23 and bunny.lock held lld
    // at 22. The switch asks what to do instead of showing emerge's mask
    // message (and before the resolver spends minutes on it).
    let root = fake_system();
    let world = portage::world_path(root.path());
    let world_before = std::fs::read_to_string(&world).unwrap();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![(
            "--pretend --update",
            false,
            fixture("masked-by-lock-llvm.txt"),
        )],
        ..Scripted::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap_err();
    assert!(crate::apply::changed_nothing(&err));
    let Ok(super::HeldByLock { holds, .. }) = err.downcast::<super::HeldByLock>() else {
        panic!("expected the lock's hold to be offered as a choice");
    };
    assert_eq!(holds.len(), 1);
    assert_eq!(holds[0].package, "llvm-core/lld");
    assert_eq!(holds[0].wanted_slot.as_deref(), Some("23"));
    assert_eq!(holds[0].needed_by.as_deref(), Some("www-client/firefox"));
    assert!(
        !runner.commands.iter().any(|c| c.contains("resolve")),
        "the resolver isn't asked: {:?}",
        runner.commands
    );
    assert_eq!(std::fs::read_to_string(&world).unwrap(), world_before);
}

#[test]
fn a_refusal_without_settings_to_offer_changes_nothing_and_is_explained() {
    let root = fake_system();
    let world = portage::world_path(root.path());
    let world_before = std::fs::read_to_string(&world).unwrap();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![("--pretend --update", false, fixture("slot-conflict.txt"))],
        ..Scripted::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &quiet(true, true))
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("before installing anything, so nothing was changed"),
        "{err}"
    );
    assert_eq!(std::fs::read_to_string(&world).unwrap(), world_before);
}

#[test]
fn a_flag_that_needs_systemd_is_explained_before_the_resolver_runs() {
    // The tinderbox, December 27: tmux with USE="systemd". The resolver
    // spent minutes and suggested turning it on for dbus as well.
    let root = fake_system();
    let world = portage::world_path(root.path());
    let world_before = std::fs::read_to_string(&world).unwrap();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![("--pretend --update", false, fixture("systemd-flag.txt"))],
        ..Scripted::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &quiet(true, true))
        .unwrap_err()
        .to_string();
    assert!(err.contains("so nothing was changed"), "{err}");
    assert!(err.contains("tmux's USE flag `systemd`"), "{err}");
    assert!(!err.contains("dbus"), "{err}");
    assert!(
        !runner.commands.iter().any(|c| c.contains("resolve")),
        "the resolver isn't asked: {:?}",
        runner.commands
    );
    assert_eq!(std::fs::read_to_string(&world).unwrap(), world_before);
}

#[test]
fn a_refusal_is_explained_from_the_helpers_data() {
    let root = fake_system();
    let world = portage::world_path(root.path());
    let world_before = std::fs::read_to_string(&world).unwrap();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    // The helper says why; emerge's text is still asked for the log, and
    // says something only it knows about (a slot conflict).
    let text = format!(
        "{}\n\n{}",
        fixture("keyword-testing.txt"),
        fixture("slot-conflict.txt")
    );
    let mut runner = Scripted {
        replies: vec![("--pretend --update", false, text)],
        helper: vec![(
            "plan",
            r#"{"ok": false, "reason": "portage couldn't work out a plan", "problems": [{"kind": "keywords", "name": "dev-qt/qtbase", "version": "6.10.1", "keyword": "~amd64", "required_by": ["gui-apps/quickshell", "gui-wm/hyprland"]}], "helper": 3}"#
                .into(),
        )],
        ..Scripted::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &quiet(true, true))
        .unwrap_err()
        .to_string();
    assert!(runner.commands.iter().any(|c| c == "(helper) plan"));
    assert!(
        err.contains("before installing anything, so nothing was changed"),
        "{err}"
    );
    // From the data: the chain the text doesn't have, and only once.
    assert!(err.contains("quickshell → hyprland"), "{err}");
    assert_eq!(
        err.matches("only available as a testing version").count(),
        1,
        "{err}"
    );
    // From the text: the kind the helper didn't report.
    for e in crate::explain::explain(&fixture("slot-conflict.txt")) {
        assert!(err.contains(&e.title), "{err}");
    }
    assert_eq!(std::fs::read_to_string(&world).unwrap(), world_before);
}

#[test]
fn the_profile_changes_before_emerge_and_comes_back_when_cancelled() {
    const PLAIN: &str = "../../var/db/repos/gentoo/profiles/default/linux/amd64/23.0";
    let link = |root: &std::path::Path| {
        std::fs::read_link(root.join(crate::profile::LINK))
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    let config = Config::parse(&format!("{CONFIG}\n[system]\nprofile = \"desktop\"\n")).unwrap();

    // Said no at emerge's list: the profile goes back.
    let root = fake_system();
    std::os::unix::fs::symlink(PLAIN, root.path().join(crate::profile::LINK)).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    assert!(
        plan.render().contains("Profile: minimal → desktop"),
        "{}",
        plan.render()
    );
    assert!(
        plan.summary().contains("desktop profile"),
        "{}",
        plan.summary()
    );
    // A new profile changes features, so emerge rebuilds more than the plan
    // listed: that's what makes it ask.
    let list = "[binary  N    ] app-shells/zsh-5.9::gentoo\n\
                [binary   R    ] dev-libs/glib-2.86.3::gentoo  USE=\"dbus*\"\n";
    let mut runner = Scripted {
        replies: vec![("--pretend", true, list.into())],
        ..Scripted::default()
    };
    let result = switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(false, false),
    );
    assert!(result.unwrap_err().is::<super::Cancelled>());
    assert_eq!(link(root.path()), PLAIN);

    // Said yes: emerge plans with the desktop profile already in place.
    let root = fake_system();
    std::os::unix::fs::symlink(PLAIN, root.path().join(crate::profile::LINK)).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![("--pretend", true, list.into())],
        ..Scripted::default()
    };
    switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap();
    assert_eq!(link(root.path()), format!("{PLAIN}/desktop"));
    // Nothing left to do for it afterwards.
    assert!(matches!(
        plan::make(&config, root.path()).unwrap().profile,
        crate::profile::Wanted::Nothing
    ));
}

#[test]
fn a_new_profile_alone_runs_emerge() {
    // Nothing else changes, but the profile's defaults do: emerge has to
    // bring the packages in line, or the system only says "desktop".
    let plan = Plan {
        profile: crate::profile::Wanted::Change(crate::profile::Change {
            from: crate::profile::Profile::Minimal,
            to: crate::profile::Profile::Desktop,
            target: "../../var/db/repos/gentoo/profiles/default/linux/amd64/23.0/desktop".into(),
        }),
        ..Plan::default()
    };
    assert!(super::needs_emerge(&plan, &opts()));
    assert!(!super::needs_emerge(&Plan::default(), &opts()));
}

#[test]
fn a_refusal_the_resolver_can_fix_asks_for_its_settings() {
    let root = fake_system();
    let world = portage::world_path(root.path());
    let world_before = std::fs::read_to_string(&world).unwrap();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![("--pretend --update", false, fixture("keyword-testing.txt"))],
        helper: vec![
            (
                "plan",
                r#"{"ok": false, "reason": "portage couldn't work out a plan", "problems": [], "helper": 4}"#
                    .into(),
            ),
            (
                "resolve",
                r#"{"ok": true, "resolved": true, "use": {"dev-qt/qtbase": {"wayland": true}}, "keywords": {"dev-qt/qtbase": "~amd64"}, "compile": [], "why": {}, "rounds": 2, "helper": 4}"#
                    .into(),
            ),
        ],
        ..Scripted::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap_err();
    assert!(runner.commands.iter().any(|c| c == "(helper) resolve"));
    let resolution = &err
        .downcast_ref::<super::NeedsChanges>()
        .expect("NeedsChanges")
        .0;
    assert!(resolution.use_flags["dev-qt/qtbase"]["wayland"]);
    assert!(super::changed_nothing(&err));
    // Nothing was installed, and the files were put back.
    assert!(!runner
        .commands
        .iter()
        .any(|c| c.starts_with("emerge --update") && !c.contains("--pretend")));
    assert_eq!(std::fs::read_to_string(&world).unwrap(), world_before);
}

#[test]
fn packages_to_compile_are_never_taken_prebuilt() {
    let root = fake_system();
    let config = Config::parse(&format!(
        "{CONFIG}\n[pkg.\"dev-util/shader-slang\"]\nprebuilt = false\n"
    ))
    .unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    assert_eq!(plan.compile_from_source, ["dev-util/shader-slang"]);
    let mut runner = Scripted::default();
    let _ = switch(&config, root.path(), &plan, &mut runner, &quiet(true, true));
    let c = &runner.commands;
    assert!(
        c.iter()
            .any(|l| l == "(helper) plan --usepkg-exclude=dev-util/shader-slang"),
        "{c:#?}"
    );
    let emerges: Vec<&String> = c
        .iter()
        .filter(|l| l.starts_with("emerge ") && l.contains("--update"))
        .collect();
    assert!(!emerges.is_empty(), "{c:#?}");
    assert!(
        emerges
            .iter()
            .all(|l| l.contains("--usepkg-exclude=dev-util/shader-slang")),
        "{c:#?}"
    );
}

#[test]
fn quiet_removal_lists_and_always_asks() {
    let root = fake_system();
    let config = Config::parse("packages = []").unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    assert!(!plan.remove_packages.is_empty());
    let depclean = "All selected packages: =app-text/tree-2.2.1\n\nNumber to remove:     1\n";
    // --yes, but the user says no at the removal question.
    let mut runner = Scripted {
        replies: vec![("--depclean --pretend", true, depclean.into())],
        ..Scripted::default()
    };
    let outcome = switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(true, false),
    )
    .unwrap();
    assert!(!runner
        .commands
        .iter()
        .any(|c| c == "emerge --depclean --color=n --ask=n"));
    assert!(outcome.notes.iter().any(|n| n.contains("weren't removed")));

    let mut runner = Scripted {
        replies: vec![("--depclean --pretend", true, depclean.into())],
        ..Scripted::default()
    };
    switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap();
    assert!(runner
        .commands
        .iter()
        .any(|c| c == "emerge --depclean --color=n --ask=n"));
}

#[test]
fn a_plain_remove_asks_once() {
    // The plan showed "- app-misc/old" and the user said yes to it (not
    // --yes). emerge wants to remove exactly that, so bunny doesn't ask a
    // second time. (The answer here would be no, so a second question
    // would leave it installed.)
    let root = fake_system();
    let config = Config::parse(r#"packages = ["app-editors/neovim"]"#).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    assert_eq!(plan.remove_packages, ["app-misc/old"]);
    let just_that = "All selected packages: =app-misc/old-1.0\n\nNumber to remove:     1\n";
    let mut runner = Scripted {
        replies: vec![("--depclean --pretend", true, just_that.into())],
        ..Scripted::default()
    };
    let outcome = switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(false, false),
    )
    .unwrap();
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c == "emerge --depclean --color=n --ask=n"),
        "{:#?}",
        runner.commands
    );
    assert!(!outcome.notes.iter().any(|n| n.contains("weren't removed")));

    // emerge wants more than the plan showed: ask (and the answer is no).
    let more = "All selected packages: =app-misc/old-1.0 =dev-libs/libold-2\n\n\
                Number to remove:     2\n";
    let mut runner = Scripted {
        replies: vec![("--depclean --pretend", true, more.into())],
        ..Scripted::default()
    };
    let outcome = switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(false, false),
    )
    .unwrap();
    assert!(!runner
        .commands
        .iter()
        .any(|c| c == "emerge --depclean --color=n --ask=n"));
    assert!(outcome.notes.iter().any(|n| n.contains("weren't removed")));
}

#[test]
fn compares_the_removal_list_with_the_plan() {
    use super::install::same_as_planned;
    let r = |name: &str| crate::helper::Removal {
        name: name.into(),
        version: "1".into(),
        needed_by: vec![],
    };
    let planned = vec!["app-text/tree".to_string()];
    assert!(same_as_planned(&[r("app-text/tree")], &planned));
    assert!(same_as_planned(
        &[r("app-text/tree")],
        &["app-text/tree:0".into()]
    ));
    assert!(!same_as_planned(
        &[r("app-text/tree"), r("dev-libs/x")],
        &planned
    ));
    assert!(!same_as_planned(&[r("dev-libs/x")], &planned));
    assert!(!same_as_planned(&[], &[]));
}

const HELPER_DEPCLEAN: &str = r#"{"ok": true, "removals": [{"name": "acct-user/nullmail", "version": "0-r2", "slot": "0", "needed_by": ["mail-mta/nullmailer"]}, {"name": "mail-mta/nullmailer", "version": "2.2-r2", "slot": "0", "needed_by": []}], "helper": 2}"#;

#[test]
fn removal_list_comes_from_the_helper_and_only_those_are_removed() {
    let root = fake_system();
    let config = Config::parse("packages = []").unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        helper: vec![("depclean", HELPER_DEPCLEAN.into())],
        ..Scripted::default()
    };
    switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap();
    let c = &runner.commands;
    assert!(c.iter().any(|l| l == "(helper) depclean"), "{c:#?}");
    // emerge's text isn't needed.
    assert!(
        !c.iter().any(|l| l.contains("--depclean --pretend")),
        "{c:#?}"
    );
    assert!(
        c.iter().any(|l| l
            == "emerge --depclean --color=n --ask=n =acct-user/nullmail-0-r2 =mail-mta/nullmailer-2.2-r2"),
        "{c:#?}"
    );

    // Saying no removes nothing, as before.
    let mut runner = Scripted {
        helper: vec![("depclean", HELPER_DEPCLEAN.into())],
        ..Scripted::default()
    };
    let outcome = switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(true, false),
    )
    .unwrap();
    assert!(!runner
        .commands
        .iter()
        .any(|l| l.starts_with("emerge --depclean --color=n")));
    assert!(outcome.notes.iter().any(|n| n.contains("weren't removed")));
}

#[test]
fn removal_falls_back_to_emerges_text_when_the_helper_cant_answer() {
    let root = fake_system();
    let config = Config::parse("packages = []").unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let depclean = "All selected packages: =app-text/tree-2.2.1\n\nNumber to remove:     1\n";
    let mut runner = Scripted {
        replies: vec![("--depclean --pretend", true, depclean.into())],
        helper: vec![(
            "depclean",
            r#"{"ok": false, "reason": "portage couldn't work out what to remove", "helper": 2}"#
                .into(),
        )],
        ..Scripted::default()
    };
    switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap();
    let c = &runner.commands;
    let asked = c.iter().position(|l| l == "(helper) depclean").unwrap();
    let pretend = c
        .iter()
        .position(|l| l.contains("--depclean --pretend"))
        .unwrap();
    assert!(asked < pretend, "{c:#?}");
    // The text path removes as it always did: emerge's own full list.
    assert!(
        c.iter().any(|l| l == "emerge --depclean --color=n --ask=n"),
        "{c:#?}"
    );
}

#[test]
fn removal_list_says_why_when_portage_does() {
    let list = crate::helper::parse_depclean(HELPER_DEPCLEAN).unwrap();
    let text = super::install::describe_removals(&list);
    assert_eq!(
        text,
        "\nThese packages aren't needed anymore (nothing you asked for uses them):\n  \
         - acct-user/nullmail   0-r2    (only mail-mta/nullmailer used it)\n  \
         - mail-mta/nullmailer  2.2-r2\n"
    );
}

#[test]
fn unreadable_depclean_output_falls_back_to_emerges_own_question() {
    let root = fake_system();
    let config = Config::parse("packages = []").unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![("--depclean --pretend", true, "Number to remove: 3\n".into())],
        ..Scripted::default()
    };
    switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap();
    assert!(runner
        .commands
        .iter()
        .any(|c| c == "emerge --depclean --ask"));
}

#[test]
fn system_runner_runs_quietly_line_by_line() {
    let cmd = cmd(&[
        "sh",
        "-c",
        "echo '>>> Emerging (1 of 2) a/b-1'; printf 'bad \\377 byte\\n'; echo err >&2; echo '>>> Emerging (2 of 2) a/c-2'; exit 1",
    ]);
    let mut seen = Vec::new();
    let (ok, text) = SystemRunner
        .run_quiet(&cmd, &mut |l| seen.push(l.to_string()))
        .unwrap();
    assert!(!ok);
    assert_eq!(seen.len(), 4, "{seen:?}");
    assert!(seen.contains(&">>> Emerging (2 of 2) a/c-2".to_string()));
    assert!(text.contains("bad"));
    assert!(text.contains("err"));
}

#[test]
fn no_second_question_when_emerge_wants_only_what_the_plan_showed() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let mut plan = plan::make(&config, root.path()).unwrap();
    plan.add_packages.clear();
    plan.use_changes = vec![crate::plan::UseChange {
        atom: "app-admin/sudo".into(),
        from: vec![],
        to: vec!["-sendmail".into()],
    }];
    let mut runner = Scripted {
        replies: vec![(
            "--pretend --update",
            true,
            "[ebuild   R    ] app-admin/sudo-1.9.17_p2::gentoo\n".into(),
        )],
        ..Scripted::default()
    };
    // The answer would be "no" if asked; it must not be asked.
    switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(false, false),
    )
    .unwrap();
    assert!(runner
        .commands
        .iter()
        .any(|c| c.contains("--quiet-build=y")));
}

/// A system set up for the boot menu's undo entry: GRUB, dracut, one
/// kernel, booted with root=UUID=.
fn bootable_system() -> tempfile::TempDir {
    let dir = fake_system();
    let r = dir.path();
    write(r, "boot/grub/grub.cfg", "");
    write(r, "usr/bin/dracut", "");
    write(r, "boot/vmlinuz-6.12.58", "kernel");
    write(r, "boot/initramfs-6.12.58.img", "old image");
    std::fs::create_dir_all(r.join("lib/modules/6.12.58")).unwrap();
    write(
        r,
        "proc/cmdline",
        "BOOT_IMAGE=/@/boot/vmlinuz-6.12.58 root=UUID=1234-abcd ro rootflags=subvol=@\n",
    );
    write(r, "proc/sys/kernel/osrelease", "6.12.58\n");
    dir
}

const BOOT_CONFIG: &str = "packages = [\"app-editors/neovim\"]\n[boot]\nundo_entry = true\n";

/// Pretends to be btrfs and dracut: the snapshot copies the system's
/// /boot and dracut module into /.snapshots, and dracut writes an image.
struct Builder {
    root: PathBuf,
    dracut_ok: bool,
    commands: Vec<String>,
    /// /boot is its own filesystem, so snapshots don't include it.
    separate_boot: bool,
}

impl Runner for Builder {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        self.commands.push(cmd.join(" "));
        Ok(true)
    }

    fn run_quiet(&mut self, cmd: &[String], _: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
        self.commands.push(cmd.join(" "));
        match cmd[0].as_str() {
            "dracut" if self.dracut_ok => {
                std::fs::write(&cmd[2], "new image with the undo step").unwrap();
                Ok((true, String::new()))
            }
            "dracut" => Ok((false, "dracut: something went wrong".into())),
            "btrfs" => {
                let target = PathBuf::from(&cmd[5]);
                // Module first: copying sets new times, and the image must
                // look newer than the module, as it is on a real snapshot.
                for sub in [crate::boot::MODULE_DIR, "boot"] {
                    let from = self.root.join(sub);
                    if from.exists() && !(self.separate_boot && sub == "boot") {
                        copy_tree(&from, &target.join(sub)).unwrap();
                    }
                }
                if self.separate_boot {
                    // A real snapshot keeps the module's time, which is
                    // older than the startup image built from it.
                    let module = target
                        .join(crate::boot::MODULE_DIR)
                        .join("bunny-rollback.sh");
                    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
                    std::fs::File::options()
                        .write(true)
                        .open(module)
                        .unwrap()
                        .set_modified(old)
                        .unwrap();
                }
                Ok((true, String::new()))
            }
            _ => Ok((true, String::new())),
        }
    }
}

#[test]
fn undo_entry_is_set_up_in_one_switch() {
    let root = bootable_system();
    let r = root.path();
    let config = Config::parse(BOOT_CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(plan.boot.install_module.is_some(), "{:?}", plan.boot);
    let mut runner = Builder {
        root: r.to_path_buf(),
        dracut_ok: true,
        commands: vec![],
        separate_boot: false,
    };
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();

    // Module first, then the snapshot (so the snapshot has it).
    let dracut = runner
        .commands
        .iter()
        .position(|c| c.starts_with("dracut"))
        .unwrap();
    let snap = runner
        .commands
        .iter()
        .position(|c| c.starts_with("btrfs"))
        .unwrap();
    assert!(dracut < snap, "{:?}", runner.commands);
    assert_eq!(
        std::fs::read_to_string(r.join("boot/initramfs-6.12.58.img")).unwrap(),
        "new image with the undo step"
    );
    assert!(outcome.backup_dir.join("initramfs-6.12.58.img").exists());
    // The start-up service that finishes an undo from the boot menu.
    assert!(r.join("etc/init.d/bunny-finish-undo").is_file());
    assert!(std::fs::symlink_metadata(r.join("etc/runlevels/boot/bunny-finish-undo")).is_ok());

    let cfg = std::fs::read_to_string(r.join(crate::boot::BUNNY_CFG)).unwrap();
    assert!(cfg.contains("linux /@snapshots/bunny-20261116-120000/boot/vmlinuz-6.12.58 root=UUID=1234-abcd ro rootflags=subvol=@ bunny.rollback=bunny-20261116-120000"), "{cfg}");
    assert!(cfg.contains("menuentry 'Undo the last change ("), "{cfg}");
    // Earlier versions lists the generation too, with Go back to it.
    assert!(
        cfg.contains("submenu 'Earlier versions (1 saved)'"),
        "{cfg}"
    );
    assert!(
        cfg.contains("menuentry 'Go back to this version ("),
        "{cfg}"
    );
    // GRUB reads bunny.cfg right after the system's own entries.
    let script = std::fs::read_to_string(r.join(crate::boot::GRUBD_SCRIPT)).unwrap();
    assert!(script.contains("bunny.cfg"));
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c.starts_with("grub-mkconfig -o ")),
        "{:?}",
        runner.commands
    );
    assert!(
        outcome
            .notes
            .iter()
            .any(|n| n.contains("Undo the last change")),
        "{:?}",
        outcome.notes
    );

    // Next time the module is already there: nothing to plan for [boot].
    assert!(plan::make(&config, r).unwrap().boot.is_empty());
}

#[test]
fn an_old_startup_image_is_rebuilt_so_the_undo_entry_works() {
    // From the laptop: after a startup image was put back from a backup,
    // every switch said "The boot menu's undo entry wasn't updated: the
    // saved generation's startup image doesn't have the undo step yet",
    // while the plan offered nothing. Now the plan offers to rebuild that
    // image, and the switch makes the undo entry.
    let root = bootable_system();
    let r = root.path();
    let config = Config::parse(BOOT_CONFIG).unwrap();
    let mut runner = Builder {
        root: r.to_path_buf(),
        dracut_ok: true,
        commands: vec![],
        separate_boot: false,
    };
    let plan = plan::make(&config, r).unwrap();
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();

    // The image is put back from a backup: older than the module.
    let module = r.join(crate::boot::MODULE_DIR).join("bunny-rollback.sh");
    let set = |path: &Path, secs: u64| {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs))
            .unwrap();
    };
    write(r, "boot/initramfs-6.12.58.img", "image from a backup");
    set(&module, 2_000_000_000);
    set(&r.join("boot/initramfs-6.12.58.img"), 1_000_000_000);
    let module_time = std::fs::metadata(&module).unwrap().modified().unwrap();

    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.boot.install_module, Some(vec!["6.12.58".to_string()]));
    assert!(plan.boot.images_only);
    assert!(
        plan.render()
            .contains("put the \"Undo the last change\" step back"),
        "{}",
        plan.render()
    );
    runner.commands.clear();
    let mut later = opts();
    later.stamp = "20261116-130000".into();
    let outcome = switch(&config, r, &plan, &mut runner, &later).unwrap();
    assert_eq!(
        std::fs::read_to_string(r.join("boot/initramfs-6.12.58.img")).unwrap(),
        "new image with the undo step"
    );
    assert!(outcome.backup_dir.join("initramfs-6.12.58.img").exists());
    // The module itself was left as it was.
    assert_eq!(
        std::fs::metadata(&module).unwrap().modified().unwrap(),
        module_time
    );
    assert!(
        !outcome.notes.iter().any(|n| n.contains("wasn't updated")),
        "{:?}",
        outcome.notes
    );
    let cfg = std::fs::read_to_string(r.join(crate::boot::BUNNY_CFG)).unwrap();
    assert!(
        cfg.contains("bunny.rollback=bunny-20261116-130000"),
        "{cfg}"
    );
}

/// Gentoo's GRUB files, as a Gentoo install leaves them.
fn add_gentoo_grub(r: &Path) {
    use std::os::unix::fs::PermissionsExt;
    write(
        r,
        "etc/default/grub",
        "GRUB_THEME=\"/usr/share/grub/themes/gentoo_glass/theme.txt\"\nGRUB_DISTRIBUTOR=\"Bunny Linux\"\n",
    );
    for name in ["10_linux", "30_uefi-firmware", "31_efi_bootnext"] {
        let path = format!("etc/grub.d/{name}");
        write(r, &path, "#! /bin/sh\n");
        std::fs::set_permissions(r.join(&path), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o111 != 0
}

#[test]
fn a_switch_tidies_the_boot_menu_of_an_existing_system() {
    use crate::boot::tidy::{self, Tidy};
    let root = bootable_system();
    let r = root.path();
    add_gentoo_grub(r);
    // bunny's own menu script is already there from an earlier switch.
    write(r, crate::boot::GRUBD_SCRIPT, crate::boot::GRUBD_TEXT);
    let config = Config::parse(BOOT_CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(
        plan.boot.tidy,
        vec![
            Tidy::Theme,
            Tidy::Titles,
            Tidy::BootNext,
            Tidy::KeepOnReinstall
        ]
    );
    let shown = plan.render();
    assert!(shown.contains("Boot menu, tidied:"), "{shown}");
    assert!(shown.contains("turn off Gentoo's menu theme"), "{shown}");
    assert!(shown.contains("\"(EFI BootNext)\""), "{shown}");

    let mut runner = Builder {
        root: r.to_path_buf(),
        dracut_ok: true,
        commands: vec![],
        separate_boot: false,
    };
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();

    let grub = std::fs::read_to_string(r.join(tidy::DEFAULT_GRUB)).unwrap();
    assert!(grub.contains("#GRUB_THEME="), "{grub}");
    assert!(is_executable(&r.join(tidy::OWN_SCRIPT)));
    assert!(!is_executable(&r.join(tidy::LINUX_SCRIPT)));
    assert!(!is_executable(&r.join(tidy::BOOTNEXT_SCRIPT)));
    assert!(is_executable(&r.join("etc/grub.d/30_uefi-firmware")));
    // Backed up as they were.
    let backup = &outcome.backup_dir;
    assert!(std::fs::read_to_string(backup.join(tidy::DEFAULT_GRUB))
        .unwrap()
        .starts_with("GRUB_THEME="));
    assert!(is_executable(&backup.join(tidy::LINUX_SCRIPT)));
    assert!(is_executable(&backup.join(tidy::BOOTNEXT_SCRIPT)));
    // After the files changed, the menu is rebuilt once.
    let mkconfig: Vec<_> = runner
        .commands
        .iter()
        .filter(|c| c.starts_with("grub-mkconfig -o "))
        .collect();
    assert_eq!(mkconfig.len(), 1, "{:?}", runner.commands);
    // In the snapshot? The files are in /etc, so undo puts them back: the
    // snapshot is taken before they change.
    let snap = runner
        .commands
        .iter()
        .position(|c| c.starts_with("btrfs"))
        .unwrap();
    let rebuilt = runner
        .commands
        .iter()
        .position(|c| c.starts_with("grub-mkconfig"))
        .unwrap();
    assert!(snap < rebuilt);

    assert!(plan::make(&config, r).unwrap().boot.tidy.is_empty());
}

#[test]
fn a_switch_that_reinstalled_grub_tidies_the_menu_again() {
    use crate::boot::tidy;
    use std::os::unix::fs::PermissionsExt;
    let root = bootable_system();
    let r = root.path();
    add_gentoo_grub(r);
    write(r, crate::boot::GRUBD_SCRIPT, crate::boot::GRUBD_TEXT);
    let config = Config::parse(BOOT_CONFIG).unwrap();
    tidy::apply(r, &tidy::needed(r), &r.join("var/lib/bunny/backups/1")).unwrap();
    // Tidy when the plan was made...
    let plan = plan::make(&config, r).unwrap();
    assert!(plan.boot.tidy.is_empty());
    assert!(!plan.render().contains("Boot menu, tidied"));
    // ...then the switch's emerge reinstalled GRUB, without bunny's Portage
    // settings (a GRUB from before them): its files are back as Gentoo had them.
    std::fs::set_permissions(
        r.join(tidy::LINUX_SCRIPT),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    std::fs::set_permissions(
        r.join(tidy::BOOTNEXT_SCRIPT),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();

    let mut runner = Builder {
        root: r.to_path_buf(),
        dracut_ok: true,
        commands: vec![],
        separate_boot: false,
    };
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(!is_executable(&r.join(tidy::LINUX_SCRIPT)));
    assert!(!is_executable(&r.join(tidy::BOOTNEXT_SCRIPT)));
    assert!(tidy::needed(r).is_empty());
    assert!(
        outcome
            .notes
            .iter()
            .any(|n| n.starts_with("GRUB was reinstalled in this switch")),
        "{:?}",
        outcome.notes
    );
    // grub.cfg is written again, once, so the menu shows it.
    let mkconfig = runner
        .commands
        .iter()
        .filter(|c| c.starts_with("grub-mkconfig -o "))
        .count();
    assert_eq!(mkconfig, 1, "{:?}", runner.commands);
    // Backed up as GRUB put them back, so undo has them too.
    assert!(is_executable(&outcome.backup_dir.join(tidy::LINUX_SCRIPT)));
}

#[test]
fn a_tidy_menu_after_a_switch_rebuilds_nothing_extra() {
    let root = bootable_system();
    let r = root.path();
    add_gentoo_grub(r);
    write(r, crate::boot::GRUBD_SCRIPT, crate::boot::GRUBD_TEXT);
    let config = Config::parse(BOOT_CONFIG).unwrap();
    crate::boot::tidy::apply(
        r,
        &crate::boot::tidy::needed(r),
        &r.join("var/lib/bunny/backups/1"),
    )
    .unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Builder {
        root: r.to_path_buf(),
        dracut_ok: true,
        commands: vec![],
        separate_boot: false,
    };
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(
        !outcome.notes.iter().any(|n| n.contains("boot menu files")),
        "{:?}",
        outcome.notes
    );
}

#[test]
fn the_boot_menu_is_left_alone_without_undo_entry() {
    let root = bootable_system();
    let r = root.path();
    add_gentoo_grub(r);
    let config = Config::parse("packages = [\"app-editors/neovim\"]\n").unwrap();
    assert!(plan::make(&config, r).unwrap().boot.tidy.is_empty());
}

#[test]
fn a_failed_startup_image_build_changes_nothing() {
    let root = bootable_system();
    let r = root.path();
    let config = Config::parse(BOOT_CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Builder {
        root: r.to_path_buf(),
        dracut_ok: false,
        commands: vec![],
        separate_boot: false,
    };
    let err = switch(&config, r, &plan, &mut runner, &opts())
        .unwrap_err()
        .to_string();
    assert!(err.contains("Couldn't rebuild the startup image"), "{err}");
    assert!(!runner.commands.iter().any(|c| c.starts_with("btrfs")));
    assert!(!r.join(crate::boot::MODULE_DIR).exists());
    assert_eq!(
        std::fs::read_to_string(r.join("boot/initramfs-6.12.58.img")).unwrap(),
        "old image"
    );
    assert!(!r.join(crate::boot::CUSTOM_CFG).exists());
}

#[test]
fn undo_entry_boots_the_kernel_kept_on_a_separate_boot() {
    let root = bootable_system();
    let r = root.path();
    // /boot is the EFI partition; / is encrypted btrfs.
    write(
        r,
        "proc/self/mountinfo",
        "22 1 0:21 /@ / rw shared:1 - btrfs /dev/mapper/root rw,subvol=/@\n\
         24 22 259:1 / /boot rw shared:3 - vfat /dev/vda1 rw\n",
    );
    write(r, "dev/vda1", "");
    std::fs::create_dir_all(r.join("dev/disk/by-uuid")).unwrap();
    std::os::unix::fs::symlink("../../vda1", r.join("dev/disk/by-uuid/ABCD-1234")).unwrap();
    write(r, "boot/intel-uc.img", "microcode");

    let config = Config::parse(BOOT_CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Builder {
        root: r.to_path_buf(),
        dracut_ok: true,
        commands: vec![],
        separate_boot: true,
    };
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();

    // The generation's kernel files are kept on /boot.
    let saved = crate::kernels::load(r, "bunny-20261116-120000").unwrap();
    assert_eq!(saved.len(), 3, "{saved:?}");
    assert_eq!(
        std::fs::read_to_string(r.join("boot/bunny/files/initramfs-6.12.58.img")).unwrap(),
        "new image with the undo step"
    );

    let cfg = std::fs::read_to_string(r.join(crate::boot::BUNNY_CFG)).unwrap();
    assert!(
        cfg.contains("search --no-floppy --fs-uuid --set=root ABCD-1234"),
        "{cfg}"
    );
    assert!(cfg.contains("linux /bunny/files/vmlinuz-6.12.58 root=UUID=1234-abcd ro rootflags=subvol=@ bunny.rollback=bunny-20261116-120000"), "{cfg}");
    assert!(
        cfg.contains("initrd /bunny/files/intel-uc.img /bunny/files/initramfs-6.12.58.img"),
        "{cfg}"
    );
    assert!(
        outcome
            .notes
            .iter()
            .any(|n| n.contains("Undo the last change")),
        "{:?}",
        outcome.notes
    );
}

/// Records commands, answers `wget` with Gentoo's list of repositories, and
/// "downloads" a repository by making its folder with one package in it.
struct WithRepos {
    root: PathBuf,
    commands: Vec<String>,
    /// What `emaint sync` says when run quietly, and whether it works.
    emaint_says: Option<(bool, &'static str)>,
}

const REPO_LIST: &str = r#"<repositories version="1.0">
  <repo quality="experimental" status="official"><name>guru</name>
    <description lang="en">Gentoo User Repository</description>
    <source type="git">https://anongit.gentoo.org/git/repo/proj/guru.git</source></repo>
</repositories>"#;

impl Runner for WithRepos {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        let line = cmd.join(" ");
        if let Some(name) = line.strip_prefix("emaint sync --repo ") {
            write(
                &self.root,
                &format!("var/db/repos/{name}/metadata/md5-cache/gui-wm/mangowm-0.12.5"),
                "DESCRIPTION=A Wayland compositor\n",
            );
        }
        self.commands.push(line);
        Ok(true)
    }
    fn run_quiet(&mut self, cmd: &[String], _: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
        let ok = self.run(cmd)?;
        Ok(match (cmd[0].as_str(), self.emaint_says) {
            ("emaint", Some((ok, said))) => (ok, said.to_string()),
            _ => (ok, String::new()),
        })
    }
    fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
        self.commands.push(cmd.join(" "));
        Ok(cmd
            .first()
            .is_some_and(|c| c == "wget")
            .then(|| REPO_LIST.to_string()))
    }
}

const WITH_GURU: &str = r#"
    packages = ["app-editors/neovim", "gui-wm/mangowm"]
    repositories = ["guru"]
    [pkg."gui-wm/mangowm"]
    keywords = ["~amd64"]
"#;

#[test]
fn adds_a_repository_and_testing_versions() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/git", "");
    write(
        r,
        "var/db/repos/gentoo/metadata/md5-cache/app-editors/neovim-0.11",
        "DESCRIPTION=Vim fork\n",
    );
    // A package.accept_keywords that's a single file moves into the folder.
    write(r, portage::KEYWORDS_DIR, "dev-libs/mine ~amd64\n");
    let config = Config::parse(WITH_GURU).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.add_repositories, ["guru"]);
    assert!(plan.check_after_sync);
    assert!(
        plan.unknown_packages.is_empty(),
        "checked after the download"
    );
    assert_eq!(plan.keyword_changes[0].to, ["~amd64"]);
    let shown = plan.render();
    assert!(shown.contains("Repositories to add:\n  + guru"), "{shown}");
    assert!(
        shown.contains("aren't checked by Gentoo's developers"),
        "{shown}"
    );
    assert!(
        shown.contains("~ gui-wm/mangowm: stable only → ~amd64"),
        "{shown}"
    );
    assert!(
        plan.summary().starts_with("+ repository guru"),
        "{}",
        plan.summary()
    );

    let mut runner = WithRepos {
        root: r.to_path_buf(),
        commands: Vec::new(),
        emaint_says: None,
    };
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let c = &runner.commands;
    let sync = c
        .iter()
        .position(|l| l == "emaint sync --repo guru")
        .expect("synced");
    let emerge = c
        .iter()
        .position(|l| l.starts_with("emerge --update"))
        .expect("installed");
    assert!(
        sync < emerge,
        "the repository is downloaded before installing: {c:#?}"
    );

    let conf = std::fs::read_to_string(portage::repo_conf_path(r, "guru")).unwrap();
    assert!(conf.contains("[guru]\nlocation = /var/db/repos/guru\nsync-type = git\nsync-uri = https://anongit.gentoo.org/git/repo/proj/guru.git"), "{conf}");
    let kw = r.join(portage::KEYWORDS_DIR);
    assert!(
        std::fs::read_to_string(kw.join(portage::BUNNY_KEYWORDS_FILE))
            .unwrap()
            .contains("gui-wm/mangowm ~amd64")
    );
    assert_eq!(
        std::fs::read_to_string(kw.join(portage::KEPT_KEYWORDS_FILE)).unwrap(),
        "dev-libs/mine ~amd64\n"
    );

    // Afterwards nothing is left to do for repositories or keywords.
    let after = plan::make(&config, r).unwrap();
    assert!(after.add_repositories.is_empty() && after.keyword_changes.is_empty());
    assert!(!after.check_after_sync);

    // Taking guru out of the config stops bunny using it.
    let without = Config::parse("packages = [\"app-editors/neovim\"]").unwrap();
    let plan = plan::make(&without, r).unwrap();
    assert_eq!(plan.remove_repositories, ["guru"]);
    assert_eq!(plan.keyword_changes[0].from, ["~amd64"]);
    let outcome = switch(&without, r, &plan, &mut runner, &opts()).unwrap();
    assert!(!portage::repo_conf_path(r, "guru").exists());
    assert!(!kw.join(portage::BUNNY_KEYWORDS_FILE).exists());
    assert!(outcome
        .notes
        .iter()
        .any(|n| n.contains("stopped using the guru repository")));
}

/// What `emaint sync --repo guru` prints for a first download.
const EMAINT_GURU: &str = "Cloning into '/var/db/repos/guru'...\n\
     Performing Global Updates\n\
     (Could take a couple of minutes if you have a lot of binary packages.)\n\
     /var/db/repos/gentoo/profiles/updates/1Q-2026\n\
     Action: sync for repo: guru, returned code = 0\n";

#[test]
fn downloading_a_repository_keeps_emaints_output_in_the_log() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/git", "");
    let config = Config::parse(WITH_GURU).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = WithRepos {
        root: r.to_path_buf(),
        commands: Vec::new(),
        emaint_says: Some((true, EMAINT_GURU)),
    };
    let opts = quiet(true, true);
    // The rest of the switch (emerge) isn't what this test is about.
    let _ = switch(&config, r, &plan, &mut runner, &opts);
    assert!(runner
        .commands
        .iter()
        .any(|l| l == "emaint sync --repo guru"));
    let log = r.join(format!("var/log/bunny/{}-download-guru.log", opts.stamp));
    let kept = std::fs::read_to_string(&log).expect("emaint's output is in the log");
    assert!(kept.starts_with("$ emaint sync --repo guru\n"), "{kept}");
    assert!(kept.contains("Performing Global Updates"), "{kept}");
    assert!(kept.contains("returned code = 0"), "{kept}");
}

#[test]
fn a_failed_repository_download_shows_the_end_and_where_the_log_is() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/git", "");
    let config = Config::parse(WITH_GURU).unwrap();
    let plan = plan::make(&config, r).unwrap();
    // emaint exits 0 here, but its summary line says the sync failed.
    let mut runner = WithRepos {
        root: r.to_path_buf(),
        commands: Vec::new(),
        emaint_says: Some((
            true,
            "fatal: unable to access 'https://anongit.gentoo.org/git/repo/proj/guru.git/': \
             Could not resolve host: anongit.gentoo.org\n\
             Action: sync for repo: guru, returned code = 128\n",
        )),
    };
    let opts = quiet(true, true);
    let err = switch(&config, r, &plan, &mut runner, &opts)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("Couldn't download the guru repository"),
        "{err}"
    );
    assert!(err.contains("Could not resolve host"), "{err}");
    assert!(err.contains("Check that this computer is online"), "{err}");
    assert!(
        err.contains(&format!("{}-download-guru.log", opts.stamp)),
        "{err}"
    );
    assert!(!runner.commands.iter().any(|l| l.starts_with("emerge")));
}

/// What `emaint sync --repo guru` prints when the server answers with an
/// error (codeberg.org did this to hyproverlay in a nightly test).
const EMAINT_SERVER_ERROR: &str = "Cloning into '.'...\n\
     fatal: unable to access 'https://anongit.gentoo.org/git/repo/proj/guru.git/': \
     The requested URL returned error: 504\n\
     !!! git clone error in /var/db/repos/guru\n\
     Action: sync for repo: guru, returned code = 128\n";

/// A repository server that answers with an error for its first `busy`
/// downloads, then works.
struct BusyServer {
    repos: WithRepos,
    busy: usize,
}

impl Runner for BusyServer {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        self.repos.run(cmd)
    }
    fn run_quiet(&mut self, cmd: &[String], _: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
        let ok = self.repos.run(cmd)?;
        if cmd[0] != "emaint" {
            return Ok((ok, String::new()));
        }
        if self.busy > 0 {
            self.busy -= 1;
            return Ok((true, EMAINT_SERVER_ERROR.to_string()));
        }
        Ok((true, EMAINT_GURU.to_string()))
    }
    fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
        self.repos.output(cmd)
    }
}

fn busy_server(root: &Path, busy: usize) -> BusyServer {
    BusyServer {
        repos: WithRepos {
            root: root.to_path_buf(),
            commands: Vec::new(),
            emaint_says: None,
        },
        busy,
    }
}

fn downloads(runner: &BusyServer) -> usize {
    runner
        .repos
        .commands
        .iter()
        .filter(|l| *l == "emaint sync --repo guru")
        .count()
}

#[test]
fn a_server_error_is_tried_again_and_the_download_goes_on() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/git", "");
    let config = Config::parse(WITH_GURU).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = busy_server(r, 2);
    // The rest of the switch (emerge) isn't what this test is about.
    let result = switch(&config, r, &plan, &mut runner, &quiet(true, true));
    if let Err(e) = &result {
        assert!(!e.to_string().contains("Couldn't download"), "{e}");
    }
    assert_eq!(downloads(&runner), 3);
}

#[test]
fn a_server_that_keeps_failing_is_blamed_not_this_computer() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/git", "");
    let config = Config::parse(WITH_GURU).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = busy_server(r, 10);
    let err = switch(&config, r, &plan, &mut runner, &quiet(true, true))
        .unwrap_err()
        .to_string();
    assert_eq!(downloads(&runner), 3, "three tries, then it stops");
    assert!(
        err.contains("Couldn't download the guru repository"),
        "{err}"
    );
    assert!(err.contains("returned error: 504"), "{err}");
    assert!(
        err.contains("answered with an error (504) on all 3 tries"),
        "{err}"
    );
    assert!(
        err.contains("on the server's side, not this computer's connection"),
        "{err}"
    );
    assert!(!err.contains("Check that this computer is online"), "{err}");
    assert!(!runner
        .repos
        .commands
        .iter()
        .any(|l| l.starts_with("emerge")));
}

#[test]
fn an_empty_folder_left_by_a_failed_download_is_downloaded_again() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/git", "");
    // What a failed first download leaves: the repository's settings, and
    // an empty folder that emaint made before git failed.
    std::fs::create_dir_all(r.join("var/db/repos/guru")).unwrap();
    let config = Config::parse(WITH_GURU).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(
        plan.check_after_sync,
        "the packages are checked after it arrives"
    );
    let mut runner = busy_server(r, 0);
    let _ = switch(&config, r, &plan, &mut runner, &quiet(true, true));
    assert_eq!(downloads(&runner), 1);
}

#[test]
fn only_server_errors_count_as_a_busy_server() {
    use super::repositories::server_error;
    assert_eq!(server_error(EMAINT_SERVER_ERROR), Some("504".to_string()));
    let not_found = "fatal: unable to access 'https://x/': The requested URL returned error: 404";
    assert_eq!(
        server_error(not_found),
        None,
        "a wrong address: trying again won't help"
    );
    assert_eq!(
        server_error("Could not resolve host: anongit.gentoo.org"),
        None
    );
}

#[test]
fn a_misspelled_package_is_caught_after_the_new_repository_arrives() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/git", "");
    let config =
        Config::parse("packages = [\"gui-wm/mangowmm\"]\nrepositories = [\"guru\"]\n").unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = WithRepos {
        root: r.to_path_buf(),
        commands: Vec::new(),
        emaint_says: None,
    };
    let err = switch(&config, r, &plan, &mut runner, &opts())
        .unwrap_err()
        .to_string();
    assert!(err.contains("gui-wm/mangowmm"), "{err}");
    assert!(err.contains("nothing was installed"), "{err}");
    assert!(!runner.commands.iter().any(|l| l.starts_with("emerge")));
}

#[test]
fn a_switch_moves_the_bunny_repository_to_its_new_address() {
    let root = fake_system();
    let r = root.path();
    let old = "[bunny]\nlocation = /var/db/repos/bunny\n\
               sync-uri = https://github.com/bunnyos-dev/bunny-overlay.git\n";
    write(r, "etc/portage/repos.conf/eselect-repo.conf", old);
    std::fs::create_dir_all(r.join("var/db/repos/bunny")).unwrap();
    let config = Config::parse("packages = [\"app-editors/neovim\", \"app-misc/old\"]\n").unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(!plan.is_empty());
    let shown = plan.render();
    assert!(shown.contains("repository moved on GitHub"), "{shown}");
    assert!(shown.contains("in eselect-repo.conf"), "{shown}");

    let mut runner = Recorder::default();
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let conf = std::fs::read_to_string(r.join("etc/portage/repos.conf/eselect-repo.conf")).unwrap();
    assert!(
        conf.contains("sync-uri = https://github.com/bunny-linux/bunny-overlay.git"),
        "{conf}"
    );
    assert!(conf.contains("location = /var/db/repos/bunny"));
    let backup = r.join("var/lib/bunny/backups/20261116-120000/repos.conf/eselect-repo.conf");
    assert_eq!(std::fs::read_to_string(backup).unwrap(), old);
    assert!(outcome.notes.iter().any(|n| n.contains("moved on GitHub")));
    // Nothing is downloaded for it, and the next plan has nothing to move.
    assert!(!runner.commands.iter().any(|c| c.starts_with("emaint")));
    assert!(plan::make(&config, r)
        .unwrap()
        .move_own_repository
        .is_empty());
}

#[test]
fn bunny_linuxs_own_repository_needs_no_list_and_no_warning() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/git", "");
    let config = Config::parse("repositories = [\"bunny\"]\n").unwrap();
    assert!(config.problems().is_empty());
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.add_repositories, ["bunny"]);
    let shown = plan.render();
    assert!(shown.contains("Repositories to add:\n  + bunny"), "{shown}");
    assert!(!shown.contains("aren't checked"), "{shown}");
    let mut runner = WithRepos {
        root: r.to_path_buf(),
        commands: Vec::new(),
        emaint_says: None,
    };
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    // Gentoo's list isn't downloaded: bunny knows where its own lives.
    assert!(
        !runner.commands.iter().any(|c| c.starts_with("wget")),
        "{:#?}",
        runner.commands
    );
    assert!(runner
        .commands
        .iter()
        .any(|c| c == "emaint sync --repo bunny"));
    let conf = std::fs::read_to_string(portage::repo_conf_path(r, "bunny")).unwrap();
    assert!(
        conf.contains("sync-uri = https://github.com/bunny-linux/bunny-overlay.git"),
        "{conf}"
    );

    // With another repository too, the list is fetched for that one, and
    // the warning is about it.
    let both = Config::parse("repositories = [\"bunny\", \"guru\"]\n").unwrap();
    let plan = plan::make(&both, r).unwrap();
    assert_eq!(plan.add_repositories, ["guru"]);
    assert!(plan.render().contains("aren't checked"));
}

#[test]
fn says_so_when_a_repository_isnt_in_gentoos_list() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/git", "");
    let config = Config::parse("repositories = [\"nosuchrepo\"]\n").unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = WithRepos {
        root: r.to_path_buf(),
        commands: Vec::new(),
        emaint_says: None,
    };
    let err = switch(&config, r, &plan, &mut runner, &opts())
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("no repository called \"nosuchrepo\" in Gentoo's list"),
        "{err}"
    );
    assert!(!portage::repo_conf_path(r, "nosuchrepo").exists());
}

#[test]
fn keywords_are_put_back_when_the_switch_is_cancelled() {
    let root = fake_system();
    let r = root.path();
    let config = Config::parse(
        "packages = [\"app-editors/neovim\", \"app-shells/zsh\"]\n[pkg.\"app-shells/zsh\"]\nkeywords = [\"~amd64\"]\n",
    )
    .unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Scripted {
        replies: vec![("--pretend --update", true, PRETEND.into())],
        ..Scripted::default()
    };
    let err = switch(&config, r, &plan, &mut runner, &quiet(false, false)).unwrap_err();
    assert!(err.is::<Cancelled>());
    assert!(
        !r.join(portage::KEYWORDS_DIR).exists(),
        "no keywords file was left"
    );
}

#[test]
fn errors_say_whether_anything_changed() {
    let early = nothing_changed(anyhow::anyhow!("the snapshot failed"));
    assert!(changed_nothing(&early));
    assert_eq!(early.to_string(), "the snapshot failed");
    assert!(changed_nothing(&anyhow::Error::new(Cancelled)));
    assert!(!changed_nothing(&anyhow::anyhow!("emerge stopped")));
    // Marking twice keeps the original kind.
    assert!(nothing_changed(anyhow::Error::new(Cancelled)).is::<Cancelled>());
}

#[test]
fn a_failed_snapshot_counts_as_nothing_changed() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Recorder {
        fail: Some("snapshot"),
        ..Recorder::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &opts()).unwrap_err();
    assert!(changed_nothing(&err), "{err:#}");
}

#[test]
fn a_quiet_switch_keeps_openrcs_lines_in_the_services_log() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/share/consolefonts/eurlatgr.psfu.gz", "font");
    write(r, "etc/init.d/consolefont", "");
    write(r, "etc/conf.d/consolefont", "consolefont=\"default8x16\"\n");
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Scripted {
        replies: vec![
            ("--pretend --update", true, PRETEND.into()),
            ("--quiet-build=y", true, INSTALL.into()),
            (
                "rc-update add",
                true,
                " * service sshd added to runlevel default\n".into(),
            ),
            (
                "rc-service consolefont",
                true,
                " * WARNING: you are stopping a boot service\n \
                 * Caching service dependencies ... [ ok ]\n"
                    .into(),
            ),
            // sshd doesn't start: its note points to the log.
            (
                "rc-service sshd",
                false,
                " * ERROR: sshd failed to start\n".into(),
            ),
        ],
        ..Scripted::default()
    };
    let outcome = switch(&config, r, &plan, &mut runner, &quiet(true, true)).unwrap();
    let c = &runner.commands;
    for wanted in [
        "rc-update add sshd default",
        "rc-service sshd start",
        "rc-update add consolefont boot",
        "rc-service consolefont restart",
    ] {
        assert!(c.iter().any(|l| l == wanted), "{wanted}: {c:#?}");
    }
    let log = r.join("var/log/bunny/20261116-120000-services.log");
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(text.contains("$ rc-update add sshd default\n * service sshd added"));
    assert!(text.contains("WARNING: you are stopping a boot service"));
    assert!(text.contains("$ rc-service sshd start\n * ERROR: sshd failed to start\n(failed)"));
    let notes = outcome.notes.join("\n");
    assert!(
        notes.contains("\"sshd\" will start at boot, but didn't start now"),
        "{notes}"
    );
    assert!(
        notes.contains("What OpenRC printed is in /var/log/bunny/20261116-120000-services.log."),
        "{notes}"
    );
}

#[test]
fn hardware_goes_into_bunnys_package_use_file() {
    let root = fake_system();
    let r = root.path();
    // The Gentoo wiki's way, in a file of your own; and cpuid2cpuflags'.
    write(
        r,
        "etc/portage/package.use/00video_cards",
        "*/* VIDEO_CARDS: -* nvidia\n",
    );
    write(
        r,
        "etc/portage/package.use/00cpuflags",
        "*/* CPU_FLAGS_X86: aes avx\n",
    );
    // [hardware] in the host file sets the graphics cards only.
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("bunny.toml");
    std::fs::write(&config_path, CONFIG).unwrap();
    write(
        dir.path(),
        "hosts/laptop.toml",
        "[hardware]\nvideo_cards = [\"intel\", \"nvidia\"]\n",
    );
    let config = Config::load_for_host(&config_path, Some("laptop")).unwrap();

    let plan = plan::make(&config, r).unwrap();
    assert_eq!(
        plan.hardware_changes.len(),
        1,
        "{:#?}",
        plan.hardware_changes
    );
    let text = plan.render();
    assert!(
        text.contains("~ graphics cards (VIDEO_CARDS): nvidia → intel nvidia"),
        "{text}"
    );
    assert!(
        plan.summary().contains("graphics cards"),
        "{}",
        plan.summary()
    );

    let mut runner = Recorder::default();
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c.starts_with("emerge --update --deep --newuse")),
        "{:#?}",
        runner.commands
    );
    let use_dir = r.join(portage::PACKAGE_USE_DIR);
    let ours = std::fs::read_to_string(use_dir.join(portage::BUNNY_USE_FILE)).unwrap();
    assert!(
        ours.starts_with(
            "# Managed by bunny. Edit bunny.toml instead of this file.\n\
             */* VIDEO_CARDS: -* intel nvidia\n"
        ),
        "{ours}"
    );
    assert!(!ours.contains("CPU_FLAGS_X86"), "{ours}");
    // The CPU flags line isn't [hardware]'s, so it's kept word for word;
    // the old graphics line is replaced by bunny's.
    let kept = std::fs::read_to_string(use_dir.join(portage::KEPT_USE_FILE)).unwrap();
    assert!(kept.contains("*/* CPU_FLAGS_X86: aes avx"), "{kept}");
    assert!(!kept.contains("VIDEO_CARDS"), "{kept}");
    assert!(!use_dir.join("00video_cards").exists());

    // Nothing left to do afterwards.
    let after = plan::make(&config, r).unwrap();
    assert!(
        after.hardware_changes.is_empty(),
        "{:#?}",
        after.hardware_changes
    );

    // Taken out of [hardware] again: bunny's line goes.
    let plain = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&plain, r).unwrap();
    assert_eq!(plan.hardware_changes.len(), 1);
    assert!(
        plan.render()
            .contains("intel nvidia → not managed by bunny any more"),
        "{}",
        plan.render()
    );
    switch(&plain, r, &plan, &mut Recorder::default(), &opts()).unwrap();
    let ours = std::fs::read_to_string(use_dir.join(portage::BUNNY_USE_FILE)).unwrap();
    assert!(!ours.contains("VIDEO_CARDS"), "{ours}");
    assert!(plan::make(&plain, r).unwrap().hardware_changes.is_empty());
}

#[test]
fn writes_licences_and_puts_them_back_when_cancelled() {
    let root = fake_system();
    let r = root.path();
    // The workaround from the Saturday evening test: a package.license
    // that's a single file of your own.
    write(r, portage::LICENSE_DIR, "media-sound/spotify Spotify\n");
    let config = Config::parse(
        "packages = [\"app-editors/neovim\", \"media-sound/spotify\"]\n\
         [system]\nlicenses = [\"@FREE\", \"@BINARY-REDISTRIBUTABLE\"]\n\
         [pkg.\"media-sound/spotify\"]\nlicense = [\"Spotify\"]\n",
    )
    .unwrap();
    let with_spotify = format!("{PRETEND}[ebuild  N     ] media-sound/spotify-1.3.4.479::gentoo\n");
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.license_changes.len(), 2, "{:?}", plan.license_changes);
    let shown = plan.render();
    assert!(
        shown.contains(
            "Licences to accept ([pkg] license, [system] licenses):\n  \
             ~ every package ([system] licenses): as make.conf says → @FREE @BINARY-REDISTRIBUTABLE\n  \
             ~ media-sound/spotify: (none) → Spotify\n"
        ),
        "{shown}"
    );
    assert!(
        plan.summary()
            .contains("licences for every package, spotify"),
        "{}",
        plan.summary()
    );

    // Cancelled at the question: everything as it was.
    let mut runner = Scripted {
        replies: vec![("--pretend --update", true, with_spotify.clone())],
        ..Scripted::default()
    };
    let err = switch(&config, r, &plan, &mut runner, &quiet(false, false)).unwrap_err();
    assert!(err.is::<Cancelled>(), "{err:#}");
    assert_eq!(
        std::fs::read_to_string(r.join(portage::LICENSE_DIR)).unwrap(),
        "media-sound/spotify Spotify\n",
        "your file is back where it was"
    );

    // Applied: bunny's file next to yours, which moved into the folder.
    let mut runner = Scripted {
        replies: vec![("--pretend --update", true, with_spotify.clone())],
        ..Scripted::default()
    };
    switch(&config, r, &plan, &mut runner, &quiet(false, true)).unwrap();
    let dir = r.join(portage::LICENSE_DIR);
    assert_eq!(
        std::fs::read_to_string(dir.join(portage::BUNNY_LICENSE_FILE)).unwrap(),
        "# Managed by bunny. Edit bunny.toml ([pkg] license, [system] licenses) instead.\n\
         */* -* @FREE @BINARY-REDISTRIBUTABLE\n\
         media-sound/spotify Spotify\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join(portage::KEPT_LICENSE_FILE)).unwrap(),
        "media-sound/spotify Spotify\n"
    );
    assert!(plan::make(&config, r).unwrap().license_changes.is_empty());

    // Taken out of the config: bunny's file goes, yours stays.
    let without = Config::parse("packages = [\"app-editors/neovim\"]").unwrap();
    let plan = plan::make(&without, r).unwrap();
    assert_eq!(plan.license_changes[1].from, ["Spotify"]);
    assert!(plan.render().contains(
        "~ every package ([system] licenses): @FREE @BINARY-REDISTRIBUTABLE → as make.conf says"
    ));
    let mut runner = Scripted::default();
    switch(&without, r, &plan, &mut runner, &quiet(false, true)).unwrap();
    assert!(!dir.join(portage::BUNNY_LICENSE_FILE).exists());
    assert!(dir.join(portage::KEPT_LICENSE_FILE).exists());
}

/// Records commands, and "removes" the packages under `var/db/pkg/<gone>`
/// when emerge's cleanup runs (unless it fails, like a no to its question).
struct Depclean<'a> {
    root: &'a Path,
    gone: &'a str,
    removes: bool,
    commands: Vec<String>,
}

impl Runner for Depclean<'_> {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        let line = cmd.join(" ");
        if line.contains("--depclean") {
            self.commands.push(line);
            if self.removes {
                std::fs::remove_dir_all(self.root.join("var/db/pkg").join(self.gone)).unwrap();
            }
            return Ok(self.removes);
        }
        self.commands.push(line);
        Ok(true)
    }

    fn run_captured(&mut self, cmd: &[String]) -> Result<(bool, String)> {
        Ok((self.run(cmd)?, String::new()))
    }
}

/// The G16: iwd and dhcpcd were taken out of the config, removed, and
/// still listed as starting at boot. A greetd service written by hand
/// (no package has it) stays.
fn network_moved_to_networkmanager() -> (tempfile::TempDir, Config) {
    let root = fake_system();
    let r = root.path();
    write(
        r,
        portage::WORLD_FILE,
        "app-editors/neovim\nnet-misc/dhcpcd\n",
    );
    write(
        r,
        "var/db/pkg/net-misc/dhcpcd-10.2.4/CONTENTS",
        "dir /etc/init.d\nobj /etc/init.d/dhcpcd 0123abcd 1700000000\n",
    );
    for service in ["dhcpcd", "greetd"] {
        write(r, &format!("etc/init.d/{service}"), "");
        std::os::unix::fs::symlink(format!("/etc/init.d/{service}"), {
            std::fs::create_dir_all(r.join("etc/runlevels/default")).unwrap();
            r.join("etc/runlevels/default").join(service)
        })
        .unwrap();
    }
    let config = Config::parse(r#"packages = ["app-editors/neovim"]"#).unwrap();
    (root, config)
}

#[test]
fn a_removed_package_stops_its_service_at_boot() {
    let (root, config) = network_moved_to_networkmanager();
    let r = root.path();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(
        plan.stop_services,
        [("dhcpcd".to_string(), "net-misc/dhcpcd".to_string())]
    );
    assert_eq!(plan.extra_services, ["greetd"]);
    let shown = plan.render();
    assert!(
        shown.contains(
            "Stops starting at boot (its package is removed):\n  - dhcpcd (from net-misc/dhcpcd)\n"
        ),
        "{shown}"
    );

    let mut runner = Depclean {
        root: r,
        gone: "net-misc",
        removes: true,
        commands: Vec::new(),
    };
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let removed = runner
        .commands
        .iter()
        .position(|c| c.contains("--depclean"))
        .unwrap();
    let stopped = runner
        .commands
        .iter()
        .position(|c| c == "rc-update del dhcpcd default")
        .expect("dhcpcd taken out of the runlevel");
    assert!(removed < stopped, "{:#?}", runner.commands);
    assert!(!runner.commands.iter().any(|c| c.contains("del greetd")));
}

#[test]
fn a_cleanup_you_said_no_to_keeps_the_service() {
    let (root, config) = network_moved_to_networkmanager();
    let r = root.path();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Depclean {
        root: r,
        gone: "net-misc",
        removes: false,
        commands: Vec::new(),
    };
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(
        !runner
            .commands
            .iter()
            .any(|c| c.starts_with("rc-update del")),
        "{:#?}",
        runner.commands
    );
}

#[test]
fn networkmanager_taking_over_waits_for_a_restart() {
    // The G16: NetworkManager started during the switch, took Wi-Fi from
    // iwd, and cut the SSH session running the switch.
    let root = fake_system();
    let r = root.path();
    std::fs::create_dir_all(r.join("etc/runlevels/default")).unwrap();
    for service in ["iwd", "dhcpcd", "NetworkManager"] {
        write(r, &format!("etc/init.d/{service}"), "");
    }
    for service in ["iwd", "dhcpcd"] {
        std::os::unix::fs::symlink(
            format!("/etc/init.d/{service}"),
            r.join("etc/runlevels/default").join(service),
        )
        .unwrap();
    }
    let config = Config::parse(
        r#"packages = ["app-editors/neovim", "app-misc/old"]
        services = ["NetworkManager"]"#,
    )
    .unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.network_takes_over_from, ["dhcpcd", "iwd"]);
    let shown = plan.render();
    assert!(
        shown.contains("Network: NetworkManager takes over from dhcpcd, iwd.\n"),
        "{shown}"
    );
    assert!(shown.contains("bunny wifi"), "{shown}");
    assert!(shown.lines().all(|l| l.chars().count() <= 80), "{shown}");

    let mut runner = Recorder::default();
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(runner
        .commands
        .iter()
        .any(|c| c == "rc-update add NetworkManager default"));
    assert!(
        !runner
            .commands
            .iter()
            .any(|c| c == "rc-service NetworkManager start"),
        "{:#?}",
        runner.commands
    );
    let note = outcome
        .notes
        .iter()
        .find(|n| n.contains("starts at the next restart"))
        .expect("a note about the restart");
    // The command stays on one line, so it can be copied.
    let shown = crate::progress::note(note);
    assert!(shown.contains("\n        bunny wifi"), "{shown}");
    // The old ones stop starting at boot, but aren't stopped now.
    for service in ["dhcpcd", "iwd"] {
        assert!(
            runner
                .commands
                .iter()
                .any(|c| c == &format!("rc-update del {service} default")),
            "{:#?}",
            runner.commands
        );
        assert!(!runner
            .commands
            .iter()
            .any(|c| c == &format!("rc-service {service} stop")));
    }
    let added = runner
        .commands
        .iter()
        .position(|c| c == "rc-update add NetworkManager default")
        .unwrap();
    let taken_out = runner
        .commands
        .iter()
        .position(|c| c == "rc-update del dhcpcd default")
        .unwrap();
    assert!(
        added < taken_out,
        "NetworkManager first: {:#?}",
        runner.commands
    );
}

/// The G16 (December 16): NetworkManager already starts at boot, dhcpcd
/// was taken out of `packages` and `services`, but its package stayed
/// (something else still needs it, or the cleanup was declined), so
/// dhcpcd kept starting at boot beside NetworkManager, "left alone".
fn networkmanager_with_dhcpcd_left_over(services: &str) -> (tempfile::TempDir, Config) {
    let root = fake_system();
    let r = root.path();
    write(
        r,
        "var/db/pkg/net-misc/dhcpcd-10.2.4/CONTENTS",
        "dir /etc/init.d\nobj /etc/init.d/dhcpcd 0123abcd 1700000000\n",
    );
    std::fs::create_dir_all(r.join("etc/runlevels/default")).unwrap();
    for service in ["dhcpcd", "iwd", "NetworkManager", "greetd"] {
        write(r, &format!("etc/init.d/{service}"), "");
        std::os::unix::fs::symlink(
            format!("/etc/init.d/{service}"),
            r.join("etc/runlevels/default").join(service),
        )
        .unwrap();
    }
    let config = Config::parse(&format!(
        r#"packages = ["app-editors/neovim", "app-misc/old"]
        services = [{services}]"#
    ))
    .unwrap();
    (root, config)
}

#[test]
fn a_network_service_left_beside_networkmanager_stops_at_boot() {
    let (root, config) = networkmanager_with_dhcpcd_left_over(r#""NetworkManager""#);
    let r = root.path();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.network_stops, ["dhcpcd", "iwd"]);
    // Not "left alone" any more; greetd, which isn't a network service, is.
    assert_eq!(plan.extra_services, ["greetd"]);
    assert!(plan.network_takes_over_from.is_empty());
    assert!(!plan.is_empty());
    assert!(
        plan.summary_parts().ends_with(&[
            "dhcpcd off at boot".to_string(),
            "iwd off at boot".to_string()
        ]),
        "{:?}",
        plan.summary_parts()
    );
    let shown = plan.render();
    assert!(
        shown.contains(
            "Stops starting at boot (NetworkManager handles the network):\n  - dhcpcd\n  - iwd\n"
        ),
        "{shown}"
    );
    assert!(shown.contains("this connection isn't cut"), "{shown}");
    assert!(!shown.contains("(left alone):\n  · dhcpcd"), "{shown}");
    assert!(shown.lines().all(|l| l.chars().count() <= 80), "{shown}");

    let mut runner = Recorder::default();
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    for service in ["dhcpcd", "iwd"] {
        assert!(runner
            .commands
            .iter()
            .any(|c| c == &format!("rc-update del {service} default")));
    }
    assert!(!runner.commands.iter().any(|c| c.contains("del greetd")));
    assert!(!runner.commands.iter().any(|c| c.starts_with("rc-service")));
    assert!(
        !outcome.notes.iter().any(|n| n.contains("dhcpcd")),
        "{:#?}",
        outcome.notes
    );
}

#[test]
fn a_network_service_you_list_is_kept_beside_networkmanager() {
    // iwd as NetworkManager's Wi-Fi backend: in `services`, so it stays.
    let (root, config) = networkmanager_with_dhcpcd_left_over(r#""NetworkManager", "iwd""#);
    let plan = plan::make(&config, root.path()).unwrap();
    assert_eq!(plan.network_stops, ["dhcpcd"]);
}

#[test]
fn without_networkmanager_network_services_are_left_alone() {
    let (root, config) = networkmanager_with_dhcpcd_left_over(r#""greetd""#);
    let plan = plan::make(&config, root.path()).unwrap();
    assert!(plan.network_stops.is_empty());
    assert_eq!(plan.extra_services, ["NetworkManager", "dhcpcd", "iwd"]);
}

#[test]
fn networkmanager_not_installed_keeps_the_old_network_at_boot() {
    // In `services`, but nothing installs it: taking dhcpcd away would
    // leave no network after a restart.
    let (root, config) = networkmanager_with_dhcpcd_left_over(r#""NetworkManager""#);
    let r = root.path();
    std::fs::remove_file(r.join("etc/runlevels/default/NetworkManager")).unwrap();
    std::fs::remove_file(r.join("etc/init.d/NetworkManager")).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(plan.network_stops.is_empty());
    assert_eq!(plan.extra_services, ["dhcpcd", "greetd", "iwd"]);
}

#[test]
fn networkmanager_that_cant_start_at_boot_keeps_the_old_network() {
    // The failure case: NetworkManager is installed but `rc-update add`
    // fails. dhcpcd and iwd stay at boot, and a note says why.
    let (root, config) = networkmanager_with_dhcpcd_left_over(r#""NetworkManager""#);
    let r = root.path();
    std::fs::remove_file(r.join("etc/runlevels/default/NetworkManager")).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.network_stops, ["dhcpcd", "iwd"]);
    assert_eq!(plan.enable_services, ["NetworkManager"]);
    let mut runner = Recorder {
        fail: Some("rc-update add NetworkManager"),
        ..Recorder::default()
    };
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(
        !runner
            .commands
            .iter()
            .any(|c| c.starts_with("rc-update del")),
        "{:#?}",
        runner.commands
    );
    assert!(
        outcome.notes.iter().any(|n| n.starts_with(
            "dhcpcd, iwd still start at boot: NetworkManager isn't set to start at boot"
        )),
        "{:#?}",
        outcome.notes
    );
}

#[test]
fn a_network_service_whose_package_goes_is_shown_once() {
    // dhcpcd out of `packages` too: the NetworkManager reason is the one
    // shown, and the removal still takes it out.
    let (root, config) = networkmanager_with_dhcpcd_left_over(r#""NetworkManager""#);
    let r = root.path();
    write(
        r,
        portage::WORLD_FILE,
        "app-editors/neovim\napp-misc/old\nnet-misc/dhcpcd\n",
    );
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.network_stops, ["dhcpcd", "iwd"]);
    let shown = plan.render();
    assert!(!shown.contains("its package is removed"), "{shown}");
    assert!(shown.contains("- net-misc/dhcpcd"), "{shown}");
}

#[test]
fn networkmanager_on_its_own_starts_right_away() {
    let root = fake_system();
    let r = root.path();
    write(r, "etc/init.d/NetworkManager", "");
    let config = Config::parse(
        r#"packages = ["app-editors/neovim", "app-misc/old"]
        services = ["NetworkManager"]"#,
    )
    .unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(plan.network_takes_over_from.is_empty());
    assert!(!plan.render().contains("takes over"));
    let mut runner = Recorder::default();
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(runner
        .commands
        .iter()
        .any(|c| c == "rc-service NetworkManager start"));
}

#[test]
fn allows_ssh_before_turning_the_firewall_on() {
    let root = fake_system();
    std::fs::write(root.path().join("etc/init.d/ufw"), "").unwrap();
    let mut plan = plan::make(&Config::parse(CONFIG).unwrap(), root.path()).unwrap();
    plan.enable_services = vec!["ufw".into()];
    plan.firewall_rules = vec![crate::firewall::Rule {
        args: &["allow", "ssh"],
        port: "22",
        what: "SSH",
        why: "test",
    }];
    let config = Config::parse(CONFIG).unwrap();
    let mut runner = Recorder::default();
    switch(&config, root.path(), &plan, &mut runner, &opts()).unwrap();
    let allow = runner
        .commands
        .iter()
        .position(|c| c == "ufw allow ssh")
        .expect("ufw allow ssh");
    let start = runner
        .commands
        .iter()
        .position(|c| c == "rc-service ufw start")
        .expect("ufw started");
    assert!(allow < start, "{:#?}", runner.commands);
}

#[test]
fn a_firewall_rule_ufw_saved_but_couldnt_apply_yet_is_not_a_failure() {
    // In the VM: `ufw allow ssh` before ufw's service had started printed
    // "ERROR: problem running" and failed, but saved the rule.
    let ssh = crate::firewall::Rule {
        args: &["allow", "ssh"],
        port: "22",
        what: "SSH",
        why: "test",
    };
    let switch_with = |saved: bool| {
        let root = fake_system();
        std::fs::write(root.path().join("etc/init.d/ufw"), "").unwrap();
        if saved {
            std::fs::create_dir_all(root.path().join("etc/ufw")).unwrap();
            std::fs::write(
                root.path().join("etc/ufw/user.rules"),
                "### tuple ### allow tcp 22 0.0.0.0/0 any 0.0.0.0/0 in\n",
            )
            .unwrap();
        }
        let config = Config::parse(CONFIG).unwrap();
        let mut plan = plan::make(&config, root.path()).unwrap();
        plan.enable_services = vec!["ufw".into()];
        plan.firewall_rules = vec![ssh];
        let mut runner = Scripted {
            replies: vec![("ufw allow ssh", false, "ERROR: problem running".into())],
            ..Default::default()
        };
        switch(&config, root.path(), &plan, &mut runner, &opts()).unwrap()
    };
    let rule_note = |o: &Outcome| o.notes.iter().any(|n| n.contains("firewall rule"));
    assert!(!rule_note(&switch_with(true)));
    assert!(rule_note(&switch_with(false)));
}

#[test]
fn a_circle_is_broken_with_prebuilt_copies_then_emerge_is_asked_again() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let cycle = "\
 * Error: circular dependencies:

(dev-libs/glib-2.84.4:2/2::gentoo, ebuild scheduled for merge) depends on
 (dev-python/docutils-0.22:0/0::gentoo, ebuild scheduled for merge) (buildtime)
  (dev-libs/glib-2.84.4:2/2::gentoo, ebuild scheduled for merge) (buildtime_slot_op)

 * Note that circular dependencies can often be avoided by temporarily
";
    let mut runner = Scripted {
        replies: vec![
            ("--pretend --update", false, cycle.into()),
            (
                "--usepkgonly --color=n --ask=n --quiet dev-python/docutils",
                false,
                String::new(),
            ),
            ("--usepkgonly", true, String::new()),
        ],
        ..Scripted::default()
    };
    let err = switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(false, true),
    )
    .unwrap_err();
    let c = &runner.commands;
    assert!(
        c.iter()
            .any(|l| l == "emerge --oneshot --usepkgonly --color=n --ask=n --quiet dev-libs/glib"),
        "{c:#?}"
    );
    assert!(
        c.iter().any(|l| l.ends_with("--quiet dev-python/docutils")),
        "{c:#?}"
    );
    // Asked again once, not in a loop.
    assert_eq!(
        c.iter()
            .filter(|l| l.contains("--pretend --update"))
            .count(),
        2,
        "{c:#?}"
    );
    // Still a circle: explained, with what to do.
    assert!(
        format!("{err:#}").contains("need each other to be built"),
        "{err:#}"
    );

    // Saying no installs nothing.
    let mut runner = Scripted {
        replies: vec![("--pretend --update", false, cycle.into())],
        ..Scripted::default()
    };
    let _ = switch(
        &config,
        root.path(),
        &plan,
        &mut runner,
        &quiet(false, false),
    );
    assert!(!runner.commands.iter().any(|l| l.contains("--usepkgonly")));
}

#[test]
fn kernel_options_are_written_and_the_menu_rebuilt() {
    let root = fake_system();
    let r = root.path();
    std::fs::create_dir_all(r.join("etc/default")).unwrap();
    std::fs::write(r.join("etc/default/grub"), "GRUB_DISTRIBUTOR=\"Gentoo\"\n").unwrap();
    std::fs::create_dir_all(r.join("boot/grub")).unwrap();
    std::fs::write(r.join("boot/grub/grub.cfg"), "linux /vmlinuz root=UUID=1\n").unwrap();
    let text = format!("{CONFIG}\n[boot]\nkernel_options = [\"i915.enable_dpcd_backlight=1\"]\n");
    let config = Config::parse(&text).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(
        plan.boot.kernel_options.add,
        ["i915.enable_dpcd_backlight=1"]
    );
    assert!(plan.render().contains("+ i915.enable_dpcd_backlight=1"));
    let mut runner = Scripted::default();
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let grub = std::fs::read_to_string(r.join("etc/default/grub")).unwrap();
    assert!(
        grub.contains("GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX i915.enable_dpcd_backlight=1\"")
    );
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c.starts_with("grub-mkconfig")),
        "{:?}",
        runner.commands
    );
    assert!(plan::make(&config, r)
        .unwrap()
        .boot
        .kernel_options
        .is_empty());
}

#[test]
fn build_settings_go_into_make_conf_without_running_emerge() {
    const MAKE_CONF: &str = "COMMON_FLAGS=\"-O2 -pipe\"\nCFLAGS=\"${COMMON_FLAGS}\"\n\
                             CXXFLAGS=\"${COMMON_FLAGS}\"\nUSE=\"mine\"\n";
    let root = fake_system();
    let r = root.path();
    let path = r.join(crate::make_conf::MAKE_CONF);
    std::fs::write(&path, MAKE_CONF).unwrap();
    let before = plan::make(&Config::parse(CONFIG).unwrap(), r).unwrap();
    assert!(before.build_changes.is_empty());
    let config = Config::parse(&format!(
        "{CONFIG}\n[build]\nmakeopts = \"-j8\"\ncflags = \"-march=native -O2 -pipe\"\n"
    ))
    .unwrap();
    let plan = plan::make(&config, r).unwrap();
    let shown = plan.render();
    assert!(
        shown.contains("  ~ compile jobs (MAKEOPTS): not set → -j8\n"),
        "{shown}"
    );
    assert!(
        shown.contains("  ~ compiler options (CFLAGS): -O2 -pipe → -march=native -O2 -pipe\n"),
        "{shown}"
    );

    // Said no at emerge's list: make.conf is as it was.
    let list = "[binary  N    ] app-shells/zsh-5.9::gentoo\n\
                [ebuild  N    ] dev-libs/extra-1.0::gentoo\n";
    let mut runner = Scripted {
        replies: vec![("--pretend", true, list.into())],
        ..Scripted::default()
    };
    let result = switch(&config, r, &plan, &mut runner, &quiet(false, false));
    assert!(result.unwrap_err().is::<super::Cancelled>());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), MAKE_CONF);

    // Only [build] changes: written and backed up, and emerge has nothing
    // to do (it doesn't rebuild for these).
    let only_build = Plan {
        build_changes: plan.build_changes.clone(),
        ..Plan::default()
    };
    assert!(!only_build.is_empty());
    assert_eq!(only_build.summary(), "compile jobs, compiler options");
    assert!(!super::needs_emerge(&only_build, &opts()));
    let mut runner = Scripted::default();
    let outcome = switch(&config, r, &only_build, &mut runner, &opts()).unwrap();
    assert!(!runner.commands.iter().any(|c| c.starts_with("emerge")));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with(MAKE_CONF), "{text}");
    assert!(text.contains("\nMAKEOPTS=\"-j8\"\n"), "{text}");
    assert_eq!(
        std::fs::read_to_string(outcome.backup_dir.join("make.conf.before")).unwrap(),
        MAKE_CONF
    );
    assert!(plan::make(&config, r).unwrap().build_changes.is_empty());
}

#[test]
fn global_use_flags_go_into_make_conf_and_rebuild_what_has_them() {
    let root = fake_system();
    let r = root.path();
    let path = r.join(crate::make_conf::MAKE_CONF);
    std::fs::write(&path, "USE=\"X\"\n").unwrap();
    write(r, "var/db/pkg/media-video/mpv-0.39.0/IUSE", "X wayland\n");
    write(r, "var/db/pkg/media-video/mpv-0.39.0/USE", "X amd64\n");
    let config =
        Config::parse(&format!("{CONFIG}\n[build]\nuse = [\"wayland\", \"-X\"]\n")).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.build_rebuilds, ["media-video/mpv"]);
    let shown = plan.render();
    assert!(
        shown.contains("  ~ global USE flags (USE): X → -X wayland\n"),
        "{shown}"
    );
    assert!(
        shown.contains("1 installed package will be rebuilt to match: mpv.\n"),
        "{shown}"
    );
    assert!(!shown.contains("Compile jobs"), "{shown}");

    // Only the USE change: emerge runs with --newuse, then the cleanup.
    let only_use = Plan {
        build_changes: plan.build_changes.clone(),
        build_rebuilds: plan.build_rebuilds.clone(),
        ..Plan::default()
    };
    assert!(super::needs_emerge(&only_use, &opts()));
    let mut runner = Recorder::default();
    switch(&config, r, &only_use, &mut runner, &opts()).unwrap();
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c.starts_with("emerge --update --deep --newuse")),
        "{:#?}",
        runner.commands
    );
    assert!(
        runner.commands.iter().any(|c| c.contains("--depclean")),
        "{:#?}",
        runner.commands
    );
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("USE=\"X\"\n"), "{text}");
    assert!(text.contains("\nUSE=\"wayland -X\"\n"), "{text}");
    assert!(plan::make(&config, r).unwrap().build_changes.is_empty());
}

#[test]
fn desktop_wayland_puts_the_wayland_flag_on_top_of_make_conf() {
    // The G16 with Hyprland: [desktop] wayland = true, no [build], and
    // apps built without Wayland. The switch now turns it on for them.
    let root = fake_system();
    let r = root.path();
    let path = r.join(crate::make_conf::MAKE_CONF);
    std::fs::write(&path, "USE=\"X\"\n").unwrap();
    write(r, "var/db/pkg/media-libs/mesa-25.1.0/IUSE", "X wayland\n");
    write(r, "var/db/pkg/media-libs/mesa-25.1.0/USE", "X amd64\n");
    let config = Config::parse(&format!("{CONFIG}\n[desktop]\nwayland = true\n")).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.build_rebuilds, ["media-libs/mesa"]);
    let only_use = Plan {
        build_changes: plan.build_changes.clone(),
        build_rebuilds: plan.build_rebuilds.clone(),
        ..Plan::default()
    };
    let mut runner = Recorder::default();
    switch(&config, r, &only_use, &mut runner, &opts()).unwrap();
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c.starts_with("emerge --update --deep --newuse")),
        "{:#?}",
        runner.commands
    );
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("USE=\"X\"\n"), "{text}");
    assert!(text.contains("\nUSE=\"${USE} wayland\"\n"), "{text}");
    assert!(plan::make(&config, r).unwrap().build_changes.is_empty());
}

#[test]
fn features_without_getbinpkg_say_prebuilt_packages_stop() {
    const MAKE_CONF: &str = "MAKEOPTS=\"-j4\"\nFEATURES=\"getbinpkg binpkg-request-signature\"\n";
    let root = fake_system();
    let r = root.path();
    let path = r.join(crate::make_conf::MAKE_CONF);
    std::fs::write(&path, MAKE_CONF).unwrap();
    let config = Config::parse(&format!(
        "{CONFIG}\n[build]\nmakeopts = \"-j8\"\nfeatures = [\"parallel-fetch\"]\n"
    ))
    .unwrap();
    let plan = plan::make(&config, r).unwrap();
    let shown = plan.render();
    assert!(
        shown.contains(
            "  ~ Portage features (FEATURES): binpkg-request-signature getbinpkg → parallel-fetch\n"
        ),
        "{shown}"
    );
    assert!(shown.contains("Prebuilt packages: OFF."), "{shown}");
    // Not the usual promise that prebuilt packages are still downloaded.
    assert!(!shown.contains("still downloaded"), "{shown}");

    // Nothing to rebuild: written without running emerge.
    let only_build = Plan {
        build_changes: plan.build_changes.clone(),
        ..Plan::default()
    };
    assert!(!super::needs_emerge(&only_build, &opts()));
    let mut runner = Scripted::default();
    switch(&config, r, &only_build, &mut runner, &opts()).unwrap();
    assert!(!runner.commands.iter().any(|c| c.starts_with("emerge")));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with(MAKE_CONF), "{text}");
    assert!(text.contains("\nFEATURES=\"parallel-fetch\"\n"), "{text}");
    assert!(plan::make(&config, r).unwrap().build_changes.is_empty());
}

#[test]
fn update_puts_a_new_portage_first() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let portageq = |portage: bool| Scripted {
        replies: vec![
            ("--pretend --update", true, PRETEND.into()),
            ("--quiet-build=y @world", true, INSTALL.into()),
        ],
        outputs: vec![
            ("best_version", "sys-apps/portage-3.0.70\n"),
            (
                "best_visible",
                if portage {
                    "sys-apps/portage-3.0.72\n"
                } else {
                    "sys-apps/portage-3.0.70\n"
                },
            ),
        ],
        ..Scripted::default()
    };
    let update = Options {
        update_all: true,
        ..quiet(true, true)
    };
    let emerges = |runner: &Scripted| -> Vec<String> {
        runner
            .commands
            .iter()
            .filter(|c| c.starts_with("emerge --"))
            .cloned()
            .collect()
    };

    let mut runner = portageq(true);
    switch(&config, root.path(), &plan, &mut runner, &update).unwrap();
    let ran = emerges(&runner);
    assert!(
        ran[0].starts_with("emerge --oneshot --update")
            && ran[0].ends_with("sys-apps/portage")
            && ran[0].contains("--ask=n"),
        "{ran:?}"
    );
    // Then the rest, planned by the new Portage.
    assert!(ran[1].starts_with("emerge --pretend --update"), "{ran:?}");

    // Portage is current: no extra step.
    let mut runner = portageq(false);
    switch(&config, root.path(), &plan, &mut runner, &update).unwrap();
    assert!(
        !emerges(&runner).iter().any(|c| c.contains("--oneshot")),
        "{:?}",
        runner.commands
    );

    // A plain switch (`bunny add`) leaves Portage to emerge's own list.
    let mut runner = portageq(true);
    switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap();
    assert!(!runner.commands.iter().any(|c| c.contains("portageq")));
}

#[test]
fn a_failed_portage_update_stops_before_the_rest() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![("--oneshot --update", false, "!!! something broke\n".into())],
        outputs: vec![
            ("best_version", "sys-apps/portage-3.0.70"),
            ("best_visible", "sys-apps/portage-3.0.72"),
        ],
        ..Scripted::default()
    };
    let update = Options {
        update_all: true,
        ..quiet(true, true)
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &update)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("Updating Portage on its own didn't work"),
        "{err}"
    );
    assert!(!runner.commands.iter().any(|c| c.contains("@world")));
}

// ---- GRUB's boot code after emerge installs GRUB ----

/// emerge's output when it updated GRUB (and something else).
const GRUB_UPDATED: &str = ">>> Emerging binary (1 of 2) sys-boot/grub-2.12-r6::gentoo\n\
                            >>> Completed (1 of 2) sys-boot/grub-2.12-r6::gentoo\n\
                            >>> Emerging binary (2 of 2) app-editors/neovim-0.11.5::gentoo\n\
                            >>> Completed (2 of 2) app-editors/neovim-0.11.5::gentoo\n";
const NEOVIM_ONLY: &str = ">>> Emerging binary (1 of 1) app-editors/neovim-0.11.5::gentoo\n\
                           >>> Completed (1 of 1) app-editors/neovim-0.11.5::gentoo\n";
const NAMED_GRUB: &str = "boot/EFI/Bunny Linux/grubx64.efi";
const FALLBACK_GRUB: &str = "boot/EFI/BOOT/BOOTX64.EFI";
const GRUB_MODULE: &str = "boot/grub/x86_64-efi/normal.mod";

/// A system set up by `bunny install`: the EFI partition is /boot, with
/// GRUB named "Bunny Linux" and the fallback copy.
fn installed_with_grub() -> tempfile::TempDir {
    let dir = fake_system();
    let r = dir.path();
    write(
        r,
        "proc/self/mountinfo",
        "30 1 0:30 /@ / rw - btrfs /dev/mapper/bunny-root rw\n\
         40 30 254:1 / /boot rw,relatime - vfat /dev/vda1 rw,fmask=0077\n",
    );
    write(r, "boot/grub/grub.cfg", "old menu\n");
    write(r, NAMED_GRUB, "old GRUB boot code");
    write(r, FALLBACK_GRUB, "old GRUB boot code");
    write(r, GRUB_MODULE, "old module");
    dir
}

/// Records commands; emerge prints `emerge_output`, and grub-install
/// writes new boot code (or, for a command containing `fail`, writes half
/// of it and fails, as when the EFI partition is full).
struct GrubRunner {
    root: PathBuf,
    commands: Vec<String>,
    emerge_output: String,
    fail: Option<&'static str>,
    dry: bool,
}

impl GrubRunner {
    fn new(root: &Path, emerge_output: &str) -> GrubRunner {
        GrubRunner {
            root: root.to_path_buf(),
            commands: vec![],
            emerge_output: emerge_output.to_string(),
            fail: None,
            dry: false,
        }
    }

    fn grub_installs(&self) -> Vec<&String> {
        self.commands
            .iter()
            .filter(|c| c.starts_with("grub-install"))
            .collect()
    }
}

impl Runner for GrubRunner {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        self.commands.push(cmd.join(" "));
        Ok(true)
    }

    fn run_captured(&mut self, cmd: &[String]) -> Result<(bool, String)> {
        self.commands.push(cmd.join(" "));
        Ok((true, self.emerge_output.clone()))
    }

    fn run_quiet(&mut self, cmd: &[String], _: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
        let line = cmd.join(" ");
        self.commands.push(line.clone());
        if cmd[0] != "grub-install" {
            return Ok((true, String::new()));
        }
        let file = if line.contains("--removable") {
            FALLBACK_GRUB
        } else {
            NAMED_GRUB
        };
        write(&self.root, GRUB_MODULE, "new module");
        if self.fail.is_some_and(|f| line.contains(f)) {
            write(&self.root, file, "new GR");
            return Ok((
                false,
                "Installing for x86_64-efi platform.\n\
                 grub-install: error: cannot copy `/usr/lib/grub/x86_64-efi/core.efi': \
                 No space left on device.\n"
                    .into(),
            ));
        }
        write(&self.root, file, "new GRUB boot code");
        Ok((
            true,
            "Installing for x86_64-efi platform.\nInstallation finished.\n".into(),
        ))
    }

    fn dry(&self) -> bool {
        self.dry
    }
}

#[test]
fn a_grub_update_refreshes_both_copies_of_its_boot_code_then_the_menu() {
    let root = installed_with_grub();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner::new(r, GRUB_UPDATED);
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();

    let efi = format!("--efi-directory={}", r.join("boot").display());
    let boot = format!("--boot-directory={}", r.join("boot").display());
    assert_eq!(
        runner.grub_installs(),
        vec![
            &format!("grub-install --target=x86_64-efi {efi} {boot} --bootloader-id=Bunny Linux"),
            &format!("grub-install --target=x86_64-efi {efi} {boot} --removable"),
        ]
    );
    // The menu is rebuilt after, with the new GRUB.
    let last_install = runner
        .commands
        .iter()
        .rposition(|c| c.starts_with("grub-install"))
        .unwrap();
    let mkconfig = runner
        .commands
        .iter()
        .position(|c| c.starts_with("grub-mkconfig -o "))
        .expect("the menu is rebuilt");
    assert!(last_install < mkconfig, "{:?}", runner.commands);
    for file in [NAMED_GRUB, FALLBACK_GRUB] {
        assert_eq!(
            std::fs::read_to_string(r.join(file)).unwrap(),
            "new GRUB boot code"
        );
    }
    // The old boot code is kept in the backup folder.
    let backup = outcome.backup_dir.join("grub-boot-code");
    assert_eq!(
        std::fs::read_to_string(backup.join("efi/EFI/BOOT/BOOTX64.EFI")).unwrap(),
        "old GRUB boot code"
    );
    assert_eq!(
        std::fs::read_to_string(backup.join("boot/grub/x86_64-efi/normal.mod")).unwrap(),
        "old module"
    );
    let note = outcome
        .notes
        .iter()
        .find(|n| n.starts_with("GRUB itself was updated, so bunny refreshed its boot code"))
        .unwrap_or_else(|| panic!("{:?}", outcome.notes));
    assert!(
        note.contains(
            "(/boot): EFI/Bunny Linux/grubx64.efi and the fallback copy EFI/BOOT/BOOTX64.EFI"
        ),
        "{note}"
    );
    // No sbctl here: nothing about Secure Boot.
    assert!(!outcome.notes.iter().any(|n| n.contains("sbctl")));
}

#[test]
fn without_a_grub_update_nothing_extra_runs() {
    let root = installed_with_grub();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner::new(r, NEOVIM_ONLY);
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(runner.grub_installs().is_empty(), "{:?}", runner.commands);
    assert!(
        !runner
            .commands
            .iter()
            .any(|c| c.starts_with("grub-mkconfig")),
        "{:?}",
        runner.commands
    );
    assert!(!outcome.notes.iter().any(|n| n.contains("GRUB")));
    assert_eq!(
        std::fs::read_to_string(r.join(NAMED_GRUB)).unwrap(),
        "old GRUB boot code"
    );
}

#[test]
fn another_boot_loader_is_left_alone_when_grub_updates() {
    let root = fake_system();
    let r = root.path();
    write(
        r,
        "proc/self/mountinfo",
        "40 30 254:1 / /efi rw - vfat /dev/vda1 rw\n",
    );
    write(r, "efi/EFI/BOOT/BOOTX64.EFI", "systemd-boot");
    write(r, "efi/EFI/systemd/systemd-bootx64.efi", "systemd-boot");
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner::new(r, GRUB_UPDATED);
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(runner.grub_installs().is_empty(), "{:?}", runner.commands);
    assert!(!outcome.notes.iter().any(|n| n.contains("GRUB")));
    assert_eq!(
        std::fs::read_to_string(r.join("efi/EFI/BOOT/BOOTX64.EFI")).unwrap(),
        "systemd-boot"
    );
}

#[test]
fn a_test_root_only_prints_grub_install() {
    let root = installed_with_grub();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner {
        dry: true,
        ..GrubRunner::new(r, GRUB_UPDATED)
    };
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    // Run through the runner (which only prints them on a test root)...
    assert_eq!(runner.grub_installs().len(), 2, "{:?}", runner.commands);
    // ...and the system isn't touched.
    for file in [NAMED_GRUB, FALLBACK_GRUB] {
        assert_eq!(
            std::fs::read_to_string(r.join(file)).unwrap(),
            "old GRUB boot code"
        );
    }
}

#[test]
fn a_failed_grub_install_puts_the_old_boot_code_back() {
    let root = installed_with_grub();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    // The named copy works, then the fallback copy is half written.
    let mut runner = GrubRunner {
        fail: Some("--removable"),
        ..GrubRunner::new(r, GRUB_UPDATED)
    };
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    for file in [NAMED_GRUB, FALLBACK_GRUB] {
        assert_eq!(
            std::fs::read_to_string(r.join(file)).unwrap(),
            "old GRUB boot code",
            "{file}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(r.join(GRUB_MODULE)).unwrap(),
        "old module"
    );
    assert!(!r.join("boot/EFI/BOOT/BOOTX64.EFI.bunny-old").exists());
    assert!(!r.join("boot/grub/x86_64-efi.bunny-failed").exists());
    let note = outcome
        .notes
        .iter()
        .find(|n| n.contains("refreshing its boot code on the EFI partition (/boot) failed"))
        .unwrap_or_else(|| panic!("{:?}", outcome.notes));
    assert!(note.contains("No space left on device"), "{note}");
    assert!(
        note.contains(
            "bunny put the old boot code back, so the computer starts with the GRUB it had before"
        ),
        "{note}"
    );
    assert!(
        note.contains("grub-install --target=x86_64-efi --efi-directory=/boot --bootloader-id=\"Bunny Linux\""),
        "{note}"
    );
    // The menu isn't rebuilt by the new GRUB for the old boot code.
    assert!(!runner
        .commands
        .iter()
        .any(|c| c.starts_with("grub-mkconfig")));
}

#[test]
fn secure_boot_signing_is_explained_when_sbctl_is_there() {
    let root = installed_with_grub();
    let r = root.path();
    write(r, "usr/bin/sbctl", "");
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner::new(r, GRUB_UPDATED);
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let note = outcome
        .notes
        .iter()
        .find(|n| n.contains("sbctl"))
        .unwrap_or_else(|| panic!("{:?}", outcome.notes));
    assert!(
        note.contains("sbctl sign -s '/boot/EFI/Bunny Linux/grubx64.efi'"),
        "{note}"
    );
    assert!(
        note.contains("sbctl sign -s '/boot/EFI/BOOT/BOOTX64.EFI'"),
        "{note}"
    );
}

#[test]
fn an_unmounted_efi_partition_is_explained_not_guessed() {
    let root = installed_with_grub();
    let r = root.path();
    write(
        r,
        "proc/self/mountinfo",
        "30 1 0:30 /@ / rw - btrfs /dev/vda2 rw\n",
    );
    write(r, "etc/fstab", "UUID=ABCD /boot vfat umask=0077 0 2\n");
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner::new(r, GRUB_UPDATED);
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(runner.grub_installs().is_empty());
    assert!(
        outcome
            .notes
            .iter()
            .any(|n| n.contains("the EFI partition isn't mounted (/etc/fstab puts it at /boot)")),
        "{:?}",
        outcome.notes
    );
}

#[test]
fn grub_installed_before_emerge_stopped_still_gets_its_boot_code() {
    let root = installed_with_grub();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let stopped = format!(
        "{}>>> Emerging (2 of 2) app-editors/neovim-0.11.5::gentoo\n\
         something new and strange\n",
        GRUB_UPDATED.lines().take(2).collect::<Vec<_>>().join("\n") + "\n"
    );
    let mut runner = Scripted {
        replies: vec![
            ("--pretend --update", true, PRETEND.into()),
            ("--quiet-build=y", false, stopped),
        ],
        ..Scripted::default()
    };
    let err = switch(&config, r, &plan, &mut runner, &quiet(true, true))
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("emerge stopped"), "{err}");
    assert!(
        err.contains("GRUB itself was updated, so bunny refreshed its boot code"),
        "{err}"
    );
    assert_eq!(
        runner
            .commands
            .iter()
            .filter(|c| c.starts_with("grub-install"))
            .count(),
        2,
        "{:?}",
        runner.commands
    );
    assert!(runner.commands.last().unwrap().starts_with("grub-mkconfig"));
}

mod limine_updates;
mod unhappy;

// ---- `bunny update` keeps going past a package that fails ----

/// emerge with --keep-going: tmux installed, neovim failed to compile.
const KEPT_GOING: &str = ">>> Emerging binary (1 of 2) app-misc/tmux-3.6a::gentoo\n\
>>> Completed (1 of 2) app-misc/tmux-3.6a::gentoo\n\
 * ERROR: app-editors/neovim-0.11.5::gentoo failed (compile phase):\n\
>>> Failed to emerge app-editors/neovim-0.11.5, Log file:\n\
>>>  '/var/tmp/portage/app-editors/neovim-0.11.5/temp/build.log'\n\
 *\n\
 * The following package has failed to build, install, or execute\n\
 * postinst:\n\
 *\n\
 *  (app-editors/neovim-0.11.5:0/0.11::gentoo, ebuild scheduled for merge), Log file:\n\
 *   '/var/tmp/portage/app-editors/neovim-0.11.5/temp/build.log'\n\
 *\n";

#[test]
fn an_update_keeps_going_past_a_package_that_fails() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let update = Options {
        update_all: true,
        ..quiet(true, true)
    };
    let mut runner = Scripted {
        replies: vec![
            ("--pretend --update", true, PRETEND.into()),
            ("--quiet-build=y", false, KEPT_GOING.into()),
        ],
        ..Scripted::default()
    };
    let outcome = switch(&config, root.path(), &plan, &mut runner, &update).unwrap();
    let install = runner
        .commands
        .iter()
        .find(|c| c.contains("--quiet-build=y"))
        .unwrap();
    assert!(install.contains("--keep-going=y"), "{install}");
    assert_eq!(outcome.installed, vec!["app-misc/tmux".to_string()]);
    assert_eq!(outcome.held_back.len(), 1);
    assert_eq!(outcome.held_back[0].name, "app-editors/neovim");
    assert_eq!(outcome.held_back[0].why, "compiling it went wrong");
    // The rest of the switch ran: it finished and recorded itself.
    assert!(crate::notes::read_state(root.path()).is_some());
}

#[test]
fn a_switch_still_stops_at_a_package_that_fails() {
    // Only `bunny update` keeps going; `bunny add` and `bunny switch` stop
    // and explain, as before.
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let mut runner = Scripted {
        replies: vec![
            ("--pretend --update", true, PRETEND.into()),
            ("--quiet-build=y", false, KEPT_GOING.into()),
        ],
        ..Scripted::default()
    };
    let err = switch(&config, root.path(), &plan, &mut runner, &quiet(true, true)).unwrap_err();
    assert!(format!("{err:#}").contains("neovim"), "{err:#}");
    assert!(!runner.commands.iter().any(|c| c.contains("--keep-going")));
}

#[test]
fn an_update_that_installed_nothing_is_still_a_failure() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let update = Options {
        update_all: true,
        ..quiet(true, true)
    };
    let nothing = KEPT_GOING.replace(">>> Completed (1 of 2) app-misc/tmux-3.6a::gentoo\n", "");
    let mut runner = Scripted {
        replies: vec![
            ("--pretend --update", true, PRETEND.into()),
            ("--quiet-build=y", false, nothing),
        ],
        ..Scripted::default()
    };
    assert!(switch(&config, root.path(), &plan, &mut runner, &update).is_err());
}

#[test]
fn a_verbose_update_keeps_going_too() {
    let root = fake_system();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, root.path()).unwrap();
    let update = Options {
        update_all: true,
        ..opts()
    };
    let mut runner = Recorder {
        fail: Some("@world"),
        emerge_output: KEPT_GOING.into(),
        ..Recorder::default()
    };
    let outcome = switch(&config, root.path(), &plan, &mut runner, &update).unwrap();
    assert!(runner
        .commands
        .iter()
        .any(|c| c.contains("--keep-going=y") && c.ends_with("@world")));
    assert_eq!(outcome.held_back.len(), 1);
}

#[test]
fn flatpak_apps_come_after_flatpak_itself_and_before_the_cleanup() {
    let root = fake_system();
    let r = root.path();
    write(r, "usr/bin/flatpak", "");
    let config = Config::parse(&format!(
        "{CONFIG}\n[flatpak]\napps = [\"org.videolan.VLC\"]\n"
    ))
    .unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(plan.add_packages.contains(&"sys-apps/flatpak".to_string()));
    assert_eq!(plan.flatpak.install, vec!["org.videolan.VLC"]);
    let text = plan.render();
    assert!(
        text.contains("sys-apps/flatpak   (from [flatpak]: installs the apps)"),
        "{text}"
    );
    assert!(text.contains("  + org.videolan.VLC"), "{text}");
    assert!(
        plan.summary_parts().contains(&"+ flatpak VLC".to_string()),
        "{:?}",
        plan.summary_parts()
    );

    let mut runner = Recorder::default();
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(
        !outcome.notes.iter().any(|n| n.contains("Flatpak")),
        "{:#?}",
        outcome.notes
    );
    let at = |what: &str| {
        runner
            .commands
            .iter()
            .position(|c| c.contains(what))
            .unwrap_or_else(|| panic!("no `{what}` in {:#?}", runner.commands))
    };
    assert!(at("@world") < at("flatpak install"));
    assert!(at("flatpak install") < at("--depclean"));
    assert!(at("remote-add") < at("flatpak install"));
    assert_eq!(
        crate::flatpak::recorded(r),
        ["org.videolan.VLC".to_string()].into_iter().collect()
    );

    // The app is there now (as Flatpak would leave it): nothing more to do.
    let app = r.join("var/lib/flatpak/app/org.videolan.VLC");
    std::fs::create_dir_all(&app).unwrap();
    std::os::unix::fs::symlink("x86_64/stable", app.join("current")).unwrap();
    write(r, "var/lib/flatpak/repo/config", "[remote \"flathub\"]\n");
    let again = plan::make(&config, r).unwrap();
    assert!(again.flatpak.is_empty(), "{:#?}", again.flatpak);

    // Taken out of the list: bunny removes the app it installed.
    let without = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&without, r).unwrap();
    assert_eq!(plan.flatpak.remove, vec!["org.videolan.VLC"]);
    assert!(plan
        .remove_packages
        .contains(&"sys-apps/flatpak".to_string()));
    assert!(plan.flatpak.stranded.is_empty());
}

/// `[boot] secure_boot` on a system without keys: sbctl is installed and
/// the keys made *before* the main install (so the kernel it builds is
/// signed with them); GRUB's unsigned copies are set up for Secure Boot
/// (no shim, modules built in) and signed, without a GRUB update.
#[test]
fn secure_boot_makes_keys_first_then_sets_up_and_signs_grub() {
    let root = installed_with_grub();
    let r = root.path();
    let text = format!("{CONFIG}\n    [boot]\n    secure_boot = true\n");
    let config = Config::parse(&text).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(plan.secure_boot_keys);
    assert!(plan.render().contains("Secure Boot ([boot] secure_boot)"));
    assert!(plan.summary_parts().iter().any(|p| p == "Secure Boot keys"));
    let mut runner = GrubRunner::new(r, NEOVIM_ONLY);
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();

    let at = |start: &str| {
        runner
            .commands
            .iter()
            .position(|c| c.starts_with(start))
            .unwrap_or_else(|| panic!("no {start}: {:?}", runner.commands))
    };
    let sbctl = at("emerge --oneshot --noreplace --quiet --color=n --ask=n app-crypt/sbctl");
    let keys = at("sbctl create-keys");
    let main = at("emerge --update --deep --newuse");
    assert!(sbctl < keys && keys < main, "{:?}", runner.commands);

    let installs = runner.grub_installs();
    assert_eq!(installs.len(), 2, "{:?}", runner.commands);
    for install in &installs {
        assert!(
            install.contains("--disable-shim-lock --modules="),
            "{install}"
        );
    }
    let signed: Vec<&String> = runner
        .commands
        .iter()
        .filter(|c| c.starts_with("sbctl sign -s "))
        .collect();
    assert_eq!(signed.len(), 2, "{:?}", runner.commands);
    assert!(signed.iter().any(|c| c.ends_with("EFI/BOOT/BOOTX64.EFI")));
    assert!(
        outcome.notes.iter().any(|n| n.starts_with(
            "Secure Boot is on ([boot] secure_boot), so bunny refreshed GRUB's boot code"
        )),
        "{:?}",
        outcome.notes
    );
    assert!(outcome
        .notes
        .iter()
        .any(|n| n.contains("signed with your Secure Boot keys")));
}

/// Once GRUB is signed, a switch without a GRUB update leaves it alone.
#[test]
fn secure_boot_leaves_signed_grub_alone() {
    use crate::secureboot::tests::{pe_signed_with, OWN};
    let root = installed_with_grub();
    let r = root.path();
    // What sbctl leaves: signed with your key.
    for file in [NAMED_GRUB, FALLBACK_GRUB] {
        std::fs::write(r.join(file), pe_signed_with(OWN)).unwrap();
    }
    write(r, crate::secureboot::DB_CERT, OWN);
    write(r, crate::secureboot::DB_KEY, "key");
    let text = format!("{CONFIG}\n    [boot]\n    secure_boot = true\n");
    let config = Config::parse(&text).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(!plan.secure_boot_keys, "the keys are there");
    let mut runner = GrubRunner::new(r, NEOVIM_ONLY);
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    assert!(runner.grub_installs().is_empty(), "{:?}", runner.commands);
    assert!(!runner.commands.iter().any(|c| c.starts_with("sbctl")));
}

/// A kernel from a ready-made package keeps the signature it was built
/// with, which the firmware refuses once only your keys are in: bunny
/// signs it with yours. One already signed with yours is left alone.
#[test]
fn secure_boot_signs_kernels_not_signed_with_your_key() {
    use crate::secureboot::tests::{pe_signed_with, OTHER, OWN};
    let root = installed_with_grub();
    let r = root.path();
    for file in [NAMED_GRUB, FALLBACK_GRUB] {
        std::fs::write(r.join(file), pe_signed_with(OWN)).unwrap();
    }
    write(r, crate::secureboot::DB_KEY, "key");
    write(r, crate::secureboot::DB_CERT, OWN);
    std::fs::write(
        r.join("boot/vmlinuz-6.18.10-gentoo-dist"),
        pe_signed_with(OTHER),
    )
    .unwrap();
    std::fs::write(
        r.join("boot/vmlinuz-6.18.9-gentoo-dist"),
        pe_signed_with(OWN),
    )
    .unwrap();
    let text = format!("{CONFIG}\n    [boot]\n    secure_boot = true\n");
    let config = Config::parse(&text).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner::new(r, NEOVIM_ONLY);
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let signed: Vec<&String> = runner
        .commands
        .iter()
        .filter(|c| c.starts_with("sbctl sign -s "))
        .collect();
    assert_eq!(signed.len(), 1, "{:?}", runner.commands);
    assert!(
        signed[0].ends_with("boot/vmlinuz-6.18.10-gentoo-dist"),
        "{signed:?}"
    );
    assert!(
        runner.grub_installs().is_empty(),
        "GRUB is signed with yours"
    );
    assert!(
        outcome
            .notes
            .iter()
            .any(|n| n.starts_with("Signed 1 kernel with your Secure Boot keys")),
        "{:?}",
        outcome.notes
    );
}

/// With Secure Boot on, a switch keeps a public copy of your certificate,
/// readable by anyone, so `bunny status` as your user can check the
/// firmware has it.
#[test]
fn secure_boot_keeps_a_public_copy_of_your_certificate() {
    use crate::secureboot::tests::{pe_signed_with, OWN};
    use std::os::unix::fs::PermissionsExt;
    let root = installed_with_grub();
    let r = root.path();
    for file in [NAMED_GRUB, FALLBACK_GRUB] {
        std::fs::write(r.join(file), pe_signed_with(OWN)).unwrap();
    }
    write(r, crate::secureboot::DB_KEY, "key");
    write(r, crate::secureboot::DB_CERT, OWN);
    let text = format!("{CONFIG}\n    [boot]\n    secure_boot = true\n");
    let config = Config::parse(&text).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner::new(r, NEOVIM_ONLY);
    switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let copy = r.join(crate::secureboot::PUBLIC_CERT);
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), OWN);
    let mode = std::fs::metadata(&copy).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o644);
}

/// The boot menu's undo entries start kernel copies in /boot/bunny/files:
/// with Secure Boot on, a copy not signed with your key (made before Secure
/// Boot was set up) is signed too, with plain `sbctl sign` (no `-s`: old
/// copies are deleted later). Startup images aren't EFI programs: left alone.
#[test]
fn secure_boot_signs_the_undo_kernel_copies() {
    use crate::secureboot::tests::{pe_signed_with, OWN};
    let root = installed_with_grub();
    let r = root.path();
    for file in [NAMED_GRUB, FALLBACK_GRUB] {
        std::fs::write(r.join(file), pe_signed_with(OWN)).unwrap();
    }
    write(r, crate::secureboot::DB_KEY, "key");
    write(r, crate::secureboot::DB_CERT, OWN);
    write(
        r,
        "boot/bunny/files/vmlinuz-6.18.9-gentoo-dist",
        "not signed",
    );
    std::fs::write(
        r.join("boot/bunny/files/vmlinuz-6.18.9-gentoo-dist~2"),
        pe_signed_with(OWN),
    )
    .unwrap();
    write(
        r,
        "boot/bunny/files/initramfs-6.18.9-gentoo-dist.img",
        "image",
    );
    let text = format!("{CONFIG}\n    [boot]\n    secure_boot = true\n");
    let config = Config::parse(&text).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = GrubRunner::new(r, NEOVIM_ONLY);
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let copies: Vec<&String> = runner
        .commands
        .iter()
        .filter(|c| c.contains("boot/bunny/files/"))
        .collect();
    assert_eq!(copies.len(), 1, "{:?}", runner.commands);
    assert!(copies[0].starts_with("sbctl sign "), "{copies:?}");
    assert!(!copies[0].starts_with("sbctl sign -s"), "{copies:?}");
    assert!(
        copies[0].ends_with("boot/bunny/files/vmlinuz-6.18.9-gentoo-dist"),
        "{copies:?}"
    );
    assert!(
        outcome
            .notes
            .iter()
            .any(|n| n.starts_with("Signed the boot menu's undo copies")),
        "{:?}",
        outcome.notes
    );
}

/// Limine's menu has to be locked into Limine first: refused, plainly.
#[test]
fn secure_boot_with_limine_is_refused_for_now() {
    let root = installed_with_grub();
    let text = format!("{CONFIG}\n    [boot]\n    loader = \"limine\"\n    secure_boot = true\n");
    let config = Config::parse(&text).unwrap();
    let err = plan::make(&config, root.path()).unwrap_err().to_string();
    assert!(err.contains("works with GRUB for now"), "{err}");
    assert!(err.contains("nothing was changed"), "{err}");
}
