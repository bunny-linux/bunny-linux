//! Switches that go wrong part-way: Ctrl+C or a killed emerge, a write that
//! fails (a full or read-only disk), GRUB's tools failing after a GRUB
//! update. Each checks what the Guide promises ("When something goes
//! wrong"): the snapshot is there, nothing claims success, files are never
//! half-written and the old ones are in the backup folder, and the message
//! says what happened in plain words.
//!
//! A failed write is simulated with [`crate::atomic::test_failures`]: the
//! file is written half-way, then the disk "fills up".

use super::*;
use crate::atomic::{staged_name, test_failures::fail_writes_to};

const STAMP: &str = "20261116-120000";

/// Like [`Scripted`], and also: the snapshot command makes the snapshot's
/// folder (so `bunny status` and `rollback list` see it), and the install
/// can stop part-way, with or without Ctrl+C.
#[derive(Default)]
struct Stopping {
    commands: Vec<String>,
    /// What the install prints before it stops.
    install_output: String,
    /// The install was stopped by Ctrl+C (else emerge was killed).
    ctrl_c: bool,
    /// The install stops (else it finishes).
    stops: bool,
}

impl Runner for Stopping {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        self.commands.push(cmd.join(" "));
        Ok(true)
    }

    fn run_quiet(
        &mut self,
        cmd: &[String],
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(bool, String)> {
        let line = cmd.join(" ");
        self.commands.push(line.clone());
        if cmd[..3] == ["btrfs", "subvolume", "snapshot"] {
            std::fs::create_dir_all(cmd.last().unwrap()).unwrap();
            return Ok((true, String::new()));
        }
        if line.contains("--pretend --update") {
            return Ok((true, PRETEND.to_string()));
        }
        if line.contains("--quiet-build=y") {
            self.install_output.lines().for_each(&mut *on_line);
            if self.stops && self.ctrl_c {
                crate::interrupt::press_ctrl_c_in_this_test();
            }
            return Ok((!self.stops, self.install_output.clone()));
        }
        Ok((true, String::new()))
    }
}

/// emerge got through the first package and was on the second.
const HALF_INSTALLED: &str = ">>> Emerging binary (1 of 2) acct-group/nullmail-0-r2::gentoo\n\
                              >>> Completed (1 of 2) acct-group/nullmail-0-r2::gentoo\n\
                              >>> Emerging binary (2 of 2) app-misc/tmux-3.6a::gentoo\n";

fn snapshot(r: &Path) -> PathBuf {
    r.join(".snapshots").join(format!("bunny-{STAMP}"))
}

fn after_the_install(commands: &[String]) -> Vec<&String> {
    let at = commands
        .iter()
        .position(|c| c.contains("--quiet-build=y"))
        .expect("the install ran");
    commands[at + 1..].iter().collect()
}

// 1. Stopped part-way.

#[test]
fn ctrl_c_during_emerge_keeps_the_snapshot_and_says_what_the_guide_says() {
    let root = fake_system();
    let r = root.path();
    write(r, "etc/bunny/bunny.toml", CONFIG);
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Stopping {
        install_output: HALF_INSTALLED.into(),
        ctrl_c: true,
        stops: true,
        ..Default::default()
    };
    let err = switch(&config, r, &plan, &mut runner, &quiet(true, true)).unwrap_err();
    let text = err.to_string();

    // The words the Guide shows (tasks/when-things-go-wrong.md).
    assert!(
        text.starts_with("Stopped with Ctrl+C while installing."),
        "{text}"
    );
    assert!(
        text.contains("1 of 2 packages finished installing.\n  app-misc/tmux was in progress"),
        "{text}"
    );
    assert!(text.contains("Your config still lists"), "{text}");
    assert!(text.contains("will show it as not applied yet"), "{text}");
    assert!(text.contains("`bunny rollback`, then restart"), "{text}");
    assert!(
        text.contains(&format!("/.snapshots/bunny-{STAMP}")),
        "{text}"
    );
    assert!(
        text.contains("`bunny switch` picks up where this stopped"),
        "{text}"
    );
    assert!(text.contains("emerge's output so far is in"), "{text}");

    // Something did change, so `bunny add` keeps the config as you edited it.
    assert!(!changed_nothing(&err));
    assert!(!err.is::<Cancelled>(), "a stop is a failure, not a no");

    // The snapshot stays (with its note): it's the way back.
    assert!(snapshot(r).is_dir());
    assert!(crate::notes::note_path(r, &format!("bunny-{STAMP}")).is_file());
    assert!(
        !runner
            .commands
            .iter()
            .any(|c| c.contains("subvolume delete")),
        "{:?}",
        runner.commands
    );
    // Nothing ran after emerge stopped: no clean-up, no services.
    assert_eq!(
        after_the_install(&runner.commands),
        Vec::<&String>::new(),
        "{:?}",
        runner.commands
    );
    // The old files are in the backup folder; emerge's output is kept.
    let backup = r.join("var/lib/bunny/backups").join(STAMP);
    assert!(backup.join("world").is_file());
    assert!(backup.join("package.use/mine").is_file());
    assert!(r
        .join(format!("var/log/bunny/{STAMP}-emerge.log"))
        .is_file());

    // Nothing claims it worked: `bunny status` has no "last switch", still
    // shows the config as not applied, and lists the snapshot to go back to.
    assert_eq!(crate::notes::read_state(r), None);
    let status = crate::status::gather(&r.join("etc/bunny/bunny.toml"), r, 0);
    assert_eq!(status.last, None);
    assert!(
        matches!(
            status.config_state,
            crate::status::ConfigState::Differs { .. }
        ),
        "{:?}",
        status.config_state
    );
    let generations = status.generations.as_ref().expect("/.snapshots is there");
    assert!(
        generations
            .iter()
            .any(|g| g.name == format!("bunny-{STAMP}")),
        "{generations:?}"
    );
    // …and says the switch was stopped with Ctrl+C, with both ways on.
    let unfinished = status
        .unfinished
        .clone()
        .expect("the stopped switch is noted");
    assert_eq!(unfinished.stopped, Some(crate::unfinished::Why::CtrlC));
    assert_eq!(unfinished.what, crate::unfinished::What::Switch);
    assert_eq!(unfinished.at, STAMP);
    assert_eq!(
        unfinished.generation.as_deref(),
        Some(format!("bunny-{STAMP}").as_str())
    );
    let shown = status.render();
    assert!(
        shown.contains("⚠ Unfinished    a switch was stopped with Ctrl+C"),
        "{shown}"
    );
    // The note is the system's, not the snapshot's: rolling back to the
    // snapshot (taken before the note) takes it away.
    assert!(!snapshot(r).join(crate::unfinished::FILE).exists());
    no_half_written_files(&r.join("var/lib/bunny"));
}

#[test]
fn after_a_ctrl_c_the_same_switch_finishes_the_job() {
    let root = fake_system();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut stopped = Stopping {
        install_output: HALF_INSTALLED.into(),
        ctrl_c: true,
        stops: true,
        ..Default::default()
    };
    switch(&config, r, &plan, &mut stopped, &quiet(true, true)).unwrap_err();

    // Run again (the Guide's "Finish it later"), on a new thread so this
    // one's Ctrl+C is behind it, as in a new bunny command.
    let dir = r.to_path_buf();
    let second = std::thread::spawn(move || {
        let config = Config::parse(CONFIG).unwrap();
        let plan = plan::make(&config, &dir).unwrap();
        let mut runner = Stopping {
            install_output: INSTALL.into(),
            ..Default::default()
        };
        let opts = Options {
            stamp: "20261116-130000".into(),
            ..quiet(true, true)
        };
        switch(&config, &dir, &plan, &mut runner, &opts).map(|_| ())
    })
    .join()
    .unwrap();
    second.unwrap();
    let state = crate::notes::read_state(r).expect("the finished switch is recorded");
    assert_eq!(state.last, crate::notes::Kind::Switch);
    assert_eq!(state.at, "20261116-130000");
    // Finished: the note about the stopped one is gone.
    assert_eq!(crate::unfinished::read(r), None);
    // Both snapshots are there: before the stopped one, and before this one.
    assert!(snapshot(r).is_dir());
    assert!(r.join(".snapshots/bunny-20261116-130000").is_dir());
}

#[test]
fn emerge_killed_without_ctrl_c_is_reported_as_stopped_not_done() {
    // The out-of-memory killer, a crash, a power button: emerge just ends.
    let root = fake_system();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Stopping {
        install_output: format!("{HALF_INSTALLED}Killed\n"),
        stops: true,
        ..Default::default()
    };
    let err = switch(&config, r, &plan, &mut runner, &quiet(true, true)).unwrap_err();
    let text = err.to_string();
    assert!(
        text.starts_with("emerge stopped, so the changes weren't installed."),
        "{text}"
    );
    // It doesn't guess: it shows the end of emerge's output.
    assert!(text.contains("The end of it:"), "{text}");
    assert!(text.contains("Killed"), "{text}");
    assert!(text.contains("Nothing is lost"), "{text}");
    assert!(
        text.contains(&format!("/.snapshots/bunny-{STAMP}")),
        "{text}"
    );
    assert!(text.contains("emerge's full output is in"), "{text}");
    assert!(!changed_nothing(&err));
    // Not Ctrl+C: a switch that stopped part-way.
    let unfinished = crate::unfinished::read(r).expect("the stopped switch is noted");
    assert_eq!(unfinished.stopped, Some(crate::unfinished::Why::Error));
    assert!(snapshot(r).is_dir());
    assert_eq!(crate::notes::read_state(r), None);
    assert!(after_the_install(&runner.commands).is_empty());
}

/// A switch that changes nothing (you say no at emerge's list) leaves the
/// note of an earlier stopped switch as it was: that one still isn't done.
#[test]
fn a_switch_that_changes_nothing_keeps_the_earlier_note() {
    let root = fake_system();
    let r = root.path();
    let earlier = crate::unfinished::Unfinished {
        what: crate::unfinished::What::Switch,
        at: "20261116-110000".into(),
        summary: "+ go".into(),
        generation: Some("bunny-20261116-110000".into()),
        stopped: Some(crate::unfinished::Why::CtrlC),
    };
    crate::unfinished::start(r, &earlier).unwrap();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Stopping::default();
    // No to emerge's list (it has more than the plan).
    let err = switch(&config, r, &plan, &mut runner, &quiet(false, false)).unwrap_err();
    assert!(err.is::<Cancelled>(), "{err:#}");
    assert_eq!(crate::unfinished::read(r), Some(earlier));
}

/// A switch that finishes leaves no note (and never left one in its
/// snapshot).
#[test]
fn a_finished_switch_leaves_no_note() {
    let root = fake_system();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = Stopping {
        install_output: INSTALL.into(),
        ..Default::default()
    };
    switch(&config, r, &plan, &mut runner, &quiet(true, true)).unwrap();
    assert_eq!(crate::unfinished::read(r), None);
    assert!(!snapshot(r).join(crate::unfinished::FILE).exists());
}

/// The power went off while a switch was removing a package (fix 44, found
/// by the power-cuts-random VM test): the world file already left it out
/// (step 3), emerge hadn't removed it yet (step 6), and the note stayed.
/// Returns the stopped switch's note.
fn cut_during_the_removal(r: &Path) -> crate::unfinished::Unfinished {
    let at = "20261116-110000";
    // Before the switch: neovim and old. The backup has that world file.
    write(
        r,
        &format!("var/lib/bunny/backups/{at}/world"),
        "app-editors/neovim\napp-misc/old\n",
    );
    // Step 3 wrote the new one; both packages are still installed.
    write(r, portage::WORLD_FILE, "app-editors/neovim\n");
    write(r, "var/db/pkg/app-editors/neovim-0.10.2/CONTENTS", "");
    write(r, "var/db/pkg/app-misc/old-1.0/CONTENTS", "");
    let note = crate::unfinished::Unfinished {
        what: crate::unfinished::What::Switch,
        at: at.into(),
        summary: "- old".into(),
        generation: Some(format!("bunny-{at}")),
        stopped: None,
    };
    crate::unfinished::start(r, &note).unwrap();
    note
}

#[test]
fn a_cut_during_the_removal_is_finished_by_the_same_switch() {
    let root = fake_system();
    let r = root.path();
    let note = cut_during_the_removal(r);
    let config = Config::parse(r#"packages = ["app-editors/neovim"]"#).unwrap();

    // Before the fix the plan was empty here ("Nothing to do"), so the
    // package stayed and so did the note.
    let plan = plan::make(&config, r).unwrap();
    assert!(!plan.is_empty());
    assert_eq!(plan.remove_packages, ["app-misc/old"]);
    assert_eq!(plan.removals_left, ["app-misc/old"]);
    assert_eq!(plan.unfinished, Some(note));
    let shown = plan.render();
    assert!(
        shown.starts_with("A switch didn't finish (it was doing: - old).\n"),
        "{shown}"
    );
    assert!(shown.contains("  - app-misc/old"), "{shown}");

    // The removal is what the plan showed, so it isn't asked again (the
    // answer here would be no).
    let mut runner = Scripted {
        replies: vec![(
            "--depclean --pretend",
            true,
            "All selected packages: =app-misc/old-1.0\n\nNumber to remove:     1\n".into(),
        )],
        ..Scripted::default()
    };
    let opts = Options {
        stamp: "20261116-130000".into(),
        ..quiet(false, false)
    };
    let outcome = switch(&config, r, &plan, &mut runner, &opts).unwrap();
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c == "emerge --depclean --color=n --ask=n"),
        "{:#?}",
        runner.commands
    );
    assert!(!outcome.notes.iter().any(|n| n.contains("weren't removed")));
    // Finished: the note goes, and the switch is recorded.
    assert_eq!(crate::unfinished::read(r), None);
    let state = crate::notes::read_state(r).expect("the finishing switch is recorded");
    assert_eq!(state.at, "20261116-130000");
}

/// The power went off while emerge was installing, after the package you
/// asked for was in and before the others were (found by the
/// power-cuts-random VM test, December 31). Nothing differs from the config
/// any more, so only asking emerge again finds what was still waiting.
#[test]
fn a_cut_during_the_install_installs_what_was_still_waiting() {
    let root = fake_system();
    let r = root.path();
    let config = Config::parse(r#"packages = ["app-editors/neovim"]"#).unwrap();
    write(r, portage::WORLD_FILE, "app-editors/neovim\n");
    write(r, "var/db/pkg/app-editors/neovim-0.11.5/CONTENTS", "");
    std::fs::remove_file(r.join("etc/portage/package.use/mine")).unwrap();
    let note = crate::unfinished::Unfinished {
        what: crate::unfinished::What::Switch,
        at: "20261116-110000".into(),
        summary: "+ neovim".into(),
        generation: None,
        stopped: None,
    };
    crate::unfinished::start(r, &note).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(plan.nothing_else(), "{}", plan.render());

    let mut runner = Scripted {
        replies: vec![(
            "--pretend --update",
            true,
            "[binary     U  ] net-misc/curl-8.23.0-r1::gentoo [8.22.0::gentoo]\n".into(),
        )],
        ..Scripted::default()
    };
    switch(&config, r, &plan, &mut runner, &quiet(false, true)).unwrap();
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c.contains("--quiet-build=y")),
        "the rest is installed: {:#?}",
        runner.commands
    );
    assert_eq!(crate::unfinished::read(r), None);
}

#[test]
fn a_stopped_switch_with_nothing_left_still_runs_its_last_steps() {
    // The removal had finished; the cut came after it (services, the boot
    // menu). The plan has nothing else, but the switch runs, so the note goes.
    let root = fake_system();
    let r = root.path();
    cut_during_the_removal(r);
    std::fs::remove_dir_all(r.join("var/db/pkg/app-misc")).unwrap();
    // The switch had written package.use too (step 3).
    std::fs::remove_file(r.join("etc/portage/package.use/mine")).unwrap();
    let config = Config::parse(r#"packages = ["app-editors/neovim"]"#).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(plan.removals_left.is_empty() && plan.remove_packages.is_empty());
    assert!(plan.nothing_else(), "{}", plan.render());
    assert!(!plan.is_empty());
    assert_eq!(plan.summary(), "finishing the switch that stopped");
    let shown = plan.render();
    assert!(!shown.contains("Nothing to do"), "{shown}");
    assert!(
        shown.contains("Everything else already matches your config"),
        "{shown}"
    );

    let mut runner = Scripted::default();
    switch(&config, r, &plan, &mut runner, &quiet(false, true)).unwrap();
    // emerge's cleanup runs again (it may have been cut in the middle).
    assert!(
        runner.commands.iter().any(|c| c.contains("--depclean")),
        "{:#?}",
        runner.commands
    );
    assert_eq!(crate::unfinished::read(r), None);
}

#[test]
fn an_update_that_stopped_is_left_to_bunny_update() {
    // `bunny update` always runs everything again; a switch with nothing
    // to do mustn't clear its note and pretend the update finished.
    let root = fake_system();
    let r = root.path();
    let note = crate::unfinished::Unfinished {
        what: crate::unfinished::What::Update,
        ..cut_during_the_removal(r)
    };
    crate::unfinished::start(r, &note).unwrap();
    let config = Config::parse(r#"packages = ["app-editors/neovim"]"#).unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert_eq!(plan.unfinished, None);
    assert!(plan.removals_left.is_empty());
}

// 2 and 3. A write that fails: a full disk, a read-only disk.

/// No `.name.bunny-new` left anywhere under `dir`.
fn no_half_written_files(dir: &Path) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        assert!(
            !name.ends_with(".bunny-new"),
            "half-written file left: {}",
            path.display()
        );
        if entry.file_type().unwrap().is_dir() {
            no_half_written_files(&path);
        }
    }
}

const MAKE_CONF: &str = "COMMON_FLAGS=\"-O2 -pipe\"\nUSE=\"mine\"\n";

fn with_build() -> Config {
    Config::parse(&format!("{CONFIG}\n[build]\nmakeopts = \"-j8\"\n")).unwrap()
}

#[test]
fn a_full_disk_while_writing_make_conf_changes_nothing_and_says_so() {
    let root = fake_system();
    let r = root.path();
    write(r, crate::make_conf::MAKE_CONF, MAKE_CONF);
    let config = with_build();
    let plan = plan::make(&config, r).unwrap();
    assert!(!plan.build_changes.is_empty());
    fail_writes_to("make.conf", libc::ENOSPC);
    let mut runner = Recorder::default();
    let err = switch(&config, r, &plan, &mut runner, &opts()).unwrap_err();

    // The make.conf you had, whole; its copy in the backup folder.
    assert_eq!(
        std::fs::read_to_string(r.join(crate::make_conf::MAKE_CONF)).unwrap(),
        MAKE_CONF
    );
    let backup = r.join("var/lib/bunny/backups").join(STAMP);
    assert_eq!(
        std::fs::read_to_string(backup.join("make.conf.before")).unwrap(),
        MAKE_CONF
    );
    no_half_written_files(&r.join("etc"));
    // In plain words, and marked as "nothing changed" (so `bunny add` puts
    // the config back). Not a "no" at a question: the exit code is 1.
    let text = format!("{err:#}");
    assert!(text.contains("make.conf"), "{text}");
    assert!(text.contains("the disk is full"), "{text}");
    assert!(text.contains("bunny clean"), "{text}");
    assert!(!text.contains("os error"), "{text}");
    assert!(changed_nothing(&err));
    assert!(!err.is::<Cancelled>());
    // The snapshot of a switch that changed nothing goes too; emerge never ran.
    assert!(runner
        .commands
        .iter()
        .any(|c| c.contains("subvolume delete")));
    assert!(!runner.commands.iter().any(|c| c.contains("@world")));
    assert_eq!(crate::notes::read_state(r), None);
}

#[test]
fn a_read_only_disk_while_writing_make_conf_is_explained() {
    let root = fake_system();
    let r = root.path();
    write(r, crate::make_conf::MAKE_CONF, MAKE_CONF);
    let config = with_build();
    let plan = plan::make(&config, r).unwrap();
    fail_writes_to("make.conf", libc::EROFS);
    let err = switch(&config, r, &plan, &mut Recorder::default(), &opts()).unwrap_err();
    let text = format!("{err:#}");
    assert!(text.contains("mounted read-only"), "{text}");
    assert!(changed_nothing(&err));
    assert_eq!(
        std::fs::read_to_string(r.join(crate::make_conf::MAKE_CONF)).unwrap(),
        MAKE_CONF
    );
}

#[test]
fn a_full_disk_while_writing_package_use_leaves_no_half_file() {
    let root = fake_system();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    fail_writes_to(portage::BUNNY_USE_FILE, libc::ENOSPC);
    let mut runner = Recorder::default();
    let err = switch(&config, r, &plan, &mut runner, &opts()).unwrap_err();
    let text = format!("{err:#}");
    assert!(text.contains("package.use"), "{text}");
    assert!(text.contains("the disk is full"), "{text}");
    // Never half of bunny's file; your files are in the backup folder.
    assert!(!r
        .join(portage::PACKAGE_USE_DIR)
        .join(portage::BUNNY_USE_FILE)
        .exists());
    no_half_written_files(&r.join("etc"));
    let backup = r.join("var/lib/bunny/backups").join(STAMP);
    assert_eq!(
        std::fs::read_to_string(backup.join("package.use/mine")).unwrap(),
        "www-client/firefox pgo\n"
    );
    // Put back like a cancelled switch: your files are where they were.
    assert!(changed_nothing(&err), "{text}");
    assert_eq!(
        std::fs::read_to_string(r.join("etc/portage/package.use/mine")).unwrap(),
        "www-client/firefox pgo\n"
    );
    // emerge never ran, and nothing claims it worked.
    assert!(!runner.commands.iter().any(|c| c.contains("@world")));
    assert_eq!(crate::notes::read_state(r), None);
}

/// A write that fails while the package files are being written (here the
/// world file, the last of them) puts back everything the switch had already
/// changed, like a cancelled switch: make.conf, package.use, and the snapshot
/// goes.
#[test]
fn a_full_disk_while_writing_the_package_files_puts_everything_back() {
    let root = fake_system();
    let r = root.path();
    write(r, crate::make_conf::MAKE_CONF, MAKE_CONF);
    let world = std::fs::read_to_string(r.join(portage::WORLD_FILE)).unwrap();
    let config = with_build();
    let plan = plan::make(&config, r).unwrap();
    fail_writes_to("world", libc::ENOSPC);
    let mut runner = Recorder::default();
    let err = switch(&config, r, &plan, &mut runner, &opts()).unwrap_err();
    assert!(changed_nothing(&err), "{err:#}");
    assert_eq!(
        std::fs::read_to_string(r.join(crate::make_conf::MAKE_CONF)).unwrap(),
        MAKE_CONF
    );
    assert_eq!(
        std::fs::read_to_string(r.join("etc/portage/package.use/mine")).unwrap(),
        "www-client/firefox pgo\n"
    );
    assert_eq!(
        std::fs::read_to_string(r.join(portage::WORLD_FILE)).unwrap(),
        world
    );
    assert!(runner
        .commands
        .iter()
        .any(|c| c.contains("subvolume delete")));
}

#[test]
fn a_full_disk_while_moving_a_repository_keeps_the_old_repos_conf() {
    let root = fake_system();
    let r = root.path();
    let old = "[bunny]\nlocation = /var/db/repos/bunny\n\
               sync-uri = https://github.com/bunnyos-dev/bunny-overlay.git\n";
    write(r, "etc/portage/repos.conf/eselect-repo.conf", old);
    std::fs::create_dir_all(r.join("var/db/repos/bunny")).unwrap();
    let config = Config::parse("packages = [\"app-editors/neovim\", \"app-misc/old\"]\n").unwrap();
    let plan = plan::make(&config, r).unwrap();
    assert!(!plan.move_own_repository.is_empty());
    fail_writes_to("eselect-repo.conf", libc::ENOSPC);
    let mut runner = Recorder::default();
    let err = switch(&config, r, &plan, &mut runner, &opts()).unwrap_err();
    let text = format!("{err:#}");
    assert!(text.contains("eselect-repo.conf"), "{text}");
    assert!(text.contains("the disk is full"), "{text}");
    assert_eq!(
        std::fs::read_to_string(r.join("etc/portage/repos.conf/eselect-repo.conf")).unwrap(),
        old
    );
    let backup = r.join("var/lib/bunny/backups").join(STAMP);
    assert_eq!(
        std::fs::read_to_string(backup.join("repos.conf/eselect-repo.conf")).unwrap(),
        old
    );
    no_half_written_files(&r.join("etc"));
    // Stopped before the package files: package.use is untouched, and the
    // snapshot of a switch that changed nothing is dropped.
    assert!(r.join("etc/portage/package.use/mine").is_file());
    assert!(runner
        .commands
        .iter()
        .any(|c| c.contains("subvolume delete")));
    assert_eq!(crate::notes::read_state(r), None);
}

#[test]
fn a_full_disk_while_copying_files_keeps_each_file_whole() {
    let root = fake_system();
    let r = root.path();
    write(r, "etc/a.conf", "old a\n");
    write(r, "etc/b.conf", "old b\n");
    write(r, "src/a.conf", "new a\n");
    write(r, "src/b.conf", "new b\n");
    let change = |name: &str| crate::files::Change {
        target: format!("/etc/{name}"),
        source: r.join("src").join(name),
        mode: 0o644,
        kind: crate::files::Kind::Changed { lines: 1 },
    };
    let config = Config::parse(CONFIG).unwrap();
    let plan = Plan {
        files: vec![change("a.conf"), change("b.conf")],
        ..Plan::default()
    };
    fail_writes_to("b.conf", libc::ENOSPC);
    let err = switch(&config, r, &plan, &mut Recorder::default(), &opts()).unwrap_err();
    let text = format!("{err:#}");
    assert!(text.contains("b.conf"), "{text}");
    assert!(text.contains("the disk is full"), "{text}");
    // The first went in; the second is still the old one, whole. Both old
    // ones are in the backup folder.
    assert_eq!(
        std::fs::read_to_string(r.join("etc/a.conf")).unwrap(),
        "new a\n"
    );
    assert_eq!(
        std::fs::read_to_string(r.join("etc/b.conf")).unwrap(),
        "old b\n"
    );
    let backup = r
        .join("var/lib/bunny/backups")
        .join(STAMP)
        .join("files/etc");
    assert_eq!(
        std::fs::read_to_string(backup.join("a.conf")).unwrap(),
        "old a\n"
    );
    assert_eq!(
        std::fs::read_to_string(backup.join("b.conf")).unwrap(),
        "old b\n"
    );
    no_half_written_files(&r.join("etc"));
    assert_eq!(crate::notes::read_state(r), None);
}

#[test]
fn a_full_disk_while_writing_doas_or_sudo_keeps_your_admin_rights() {
    use crate::security::Privilege;
    for (privilege, file, old) in [
        (Privilege::Doas, "etc/doas.conf", "permit persist :wheel\n"),
        (
            Privilege::Sudo,
            "etc/sudoers.d/bunny",
            "%wheel ALL=(ALL:ALL) ALL\n",
        ),
    ] {
        let root = fake_system();
        let r = root.path();
        write(r, file, old);
        let path = r.join(file);
        let config = Config::parse(CONFIG).unwrap();
        let plan = Plan {
            security: crate::security::Changes {
                file: Some((path.clone(), "permit nopass :wheel\n".into())),
                privilege: Some(privilege),
                ..Default::default()
            },
            ..Plan::default()
        };
        let name = path.file_name().unwrap().to_string_lossy();
        fail_writes_to(&format!("{name}.bunny-new"), libc::ENOSPC);
        let mut runner = Recorder::default();
        let err = switch(&config, r, &plan, &mut runner, &opts()).unwrap_err();
        let text = format!("{err:#}");
        assert!(text.contains(file), "{text}");
        assert!(text.contains("the disk is full"), "{text}");
        // The file you have still works: untouched, nothing half-written
        // beside it, and its checker never saw half a file.
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old, "{file}");
        no_half_written_files(&r.join("etc"));
        assert!(
            !runner
                .commands
                .iter()
                .any(|c| c.starts_with("doas -C") || c.starts_with("visudo")),
            "{:?}",
            runner.commands
        );
        assert!(!staged_name(&path).exists());
        assert_eq!(crate::notes::read_state(r), None);
    }
}

// 4. GRUB's tools failing after a GRUB update.

#[test]
fn a_failed_first_grub_install_puts_the_boot_code_back_and_stops_there() {
    let root = installed_with_grub();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    // The named copy is half-written when the EFI partition fills up.
    let mut runner = GrubRunner {
        fail: Some("--bootloader-id"),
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
    // The fallback copy isn't tried after the first failed.
    assert_eq!(runner.grub_installs().len(), 1, "{:?}", runner.commands);
    let note = outcome
        .notes
        .iter()
        .find(|n| n.contains("refreshing its boot code on the EFI partition (/boot) failed"))
        .unwrap_or_else(|| panic!("{:?}", outcome.notes));
    assert!(note.contains("No space left on device"), "{note}");
    assert!(note.contains("bunny put the old boot code back"), "{note}");
    assert!(note.contains("df -h /boot"), "{note}");
    assert!(
        !runner
            .commands
            .iter()
            .any(|c| c.starts_with("grub-mkconfig")),
        "{:?}",
        runner.commands
    );
}

/// [`GrubRunner`], with grub-mkconfig writing half a menu and failing.
struct MkconfigFails(GrubRunner);

impl Runner for MkconfigFails {
    fn run(&mut self, cmd: &[String]) -> Result<bool> {
        self.0.run(cmd)
    }

    fn run_captured(&mut self, cmd: &[String]) -> Result<(bool, String)> {
        self.0.run_captured(cmd)
    }

    fn run_quiet(&mut self, cmd: &[String], on: &mut dyn FnMut(&str)) -> Result<(bool, String)> {
        if cmd[0] == "grub-mkconfig" {
            self.0.commands.push(cmd.join(" "));
            std::fs::write(&cmd[2], "menuentry 'Bunny Linux' {\n\tlinux /vmlin").unwrap();
            return Ok((false, "grub-mkconfig: error: out of space\n".into()));
        }
        self.0.run_quiet(cmd, on)
    }
}

#[test]
fn a_failed_grub_mkconfig_after_a_grub_update_keeps_the_old_menu_and_says_so() {
    let root = installed_with_grub();
    let r = root.path();
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    let mut runner = MkconfigFails(GrubRunner::new(r, GRUB_UPDATED));
    let outcome = switch(&config, r, &plan, &mut runner, &opts()).unwrap();
    let runner = runner.0;
    assert!(
        runner
            .commands
            .iter()
            .any(|c| c.starts_with("grub-mkconfig")),
        "{:?}",
        runner.commands
    );
    // The half-written menu is replaced by the one from before.
    assert_eq!(
        std::fs::read_to_string(r.join("boot/grub/grub.cfg")).unwrap(),
        "old menu\n"
    );
    assert!(!r.join("boot/grub/grub.cfg.bunny-old").exists());
    // grub-install worked, so both copies of the boot code are the new
    // GRUB's (never one old and one new), and the old ones are kept.
    for file in [NAMED_GRUB, FALLBACK_GRUB] {
        assert_eq!(
            std::fs::read_to_string(r.join(file)).unwrap(),
            "new GRUB boot code",
            "{file}"
        );
    }
    assert!(outcome.backup_dir.join("grub-boot-code").is_dir());
    // You're told, with the command to run.
    let note = outcome
        .notes
        .iter()
        .find(|n| n.contains("boot menu wasn't rebuilt"))
        .unwrap_or_else(|| panic!("{:?}", outcome.notes));
    assert!(
        note.contains("grub-mkconfig -o /boot/grub/grub.cfg"),
        "{note}"
    );
}

#[test]
fn a_full_disk_while_writing_package_use_keeps_your_keywords_and_licences() {
    // The copies of package.accept_keywords and package.license are taken
    // before package.use is written; before, a stop at package.use found no
    // copy of them yet, and putting back would have removed them.
    let root = fake_system();
    let r = root.path();
    write(
        r,
        "etc/portage/package.accept_keywords/mine",
        "app-misc/new ~amd64\n",
    );
    write(r, "etc/portage/package.license", "app-misc/new Mine\n");
    let config = Config::parse(CONFIG).unwrap();
    let plan = plan::make(&config, r).unwrap();
    fail_writes_to(portage::BUNNY_USE_FILE, libc::ENOSPC);
    let mut runner = Recorder::default();
    let err = switch(&config, r, &plan, &mut runner, &opts()).unwrap_err();
    assert!(changed_nothing(&err), "{err:#}");
    assert_eq!(
        std::fs::read_to_string(r.join("etc/portage/package.accept_keywords/mine")).unwrap(),
        "app-misc/new ~amd64\n"
    );
    assert_eq!(
        std::fs::read_to_string(r.join("etc/portage/package.license")).unwrap(),
        "app-misc/new Mine\n"
    );
    assert!(runner
        .commands
        .iter()
        .any(|c| c.contains("subvolume delete")));
    no_half_written_files(&r.join("etc"));
}
