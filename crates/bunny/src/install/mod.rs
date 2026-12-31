//! `bunny install`: put Bunny Linux on a computer, from the live USB.
//!
//! Part 1, guided: pick a disk, see exactly what will be erased, type the
//! disk's name to confirm, and get the standard layout (encrypted by
//! default) with a minimal system on it: OpenRC, a kernel, networking, one
//! user with sudo, and bunny. Packages come from Gentoo's binary host.
//!
//! Part 2, the config: the new system gets a `bunny.toml` (a starter one from
//! your answers, or yours with `--config`) and `hosts/<host name>.toml`, and
//! its first `bunny switch` and `bunny lock` run before you restart.
//!
//! - `crate::disks` (shared with `bunny disk`): which disks can be used, and
//!   what's on them
//! - `layout`: the partitions, encryption, subvolumes and fstab
//! - `system`: the base system, its settings, and the rest inside it
//! - `starter`: the starter `bunny.toml` and this computer's host file
//! - `first_config`: your config in the new system, its first switch, and
//!   its git history
//! - `mounted`: `--mounted`, partitions you made and mounted yourself
//! - `names`: which user names are accepted, and why not
//! - `signature`: checking Gentoo's signature on the downloaded stage3
//! - `software`: the licence and prebuilt-or-compile questions
//! - `quiet`: a real install's runner: one line per step, the tools'
//!   output in the install's log

pub mod first_config;
pub mod layout;
pub mod mounted;
pub mod names;
pub mod questions;
pub mod quiet;
pub mod signature;
pub mod software;
pub mod starter;
pub mod system;

use anyhow::Result;

use crate::apply::Runner;
use layout::Choices;
use system::Account;

/// Does the whole install, in order. On a failure after the disk was
/// touched, everything is unmounted and locked again, so running it again
/// starts cleanly.
pub fn run(
    choices: &Choices,
    account: &Account,
    password: &str,
    config: &first_config::Source,
    edit: bool,
    runner: &mut dyn Runner,
) -> Result<Finished> {
    let home_key = system::home_key_path();
    // From here the disk is being changed. Ctrl+C no longer stops bunny on
    // the spot, which left the new system mounted and the disk unlocked (the
    // G16, December 15: the next `bunny install` said the disk was in use).
    // The tool that's running gets the Ctrl+C and stops; bunny notices,
    // stops too, and puts everything away below.
    let _careful = (!runner.dry()).then(crate::interrupt::Careful::start);
    let stop_if_asked = || -> Result<()> {
        if crate::interrupt::happened() {
            anyhow::bail!("Stopped with Ctrl+C.");
        }
        Ok(())
    };
    let result = (|| -> Result<Finished> {
        let uuids = match &choices.mounted {
            // Your own partitions: nothing to prepare.
            Some(mounted) => mounted.uuids(),
            None => {
                if choices.home_disk.is_some() && choices.encrypt {
                    make_key(&home_key, runner)?;
                }
                layout::prepare(choices, password, &home_key, runner)?;
                layout::read_uuids(choices, runner)?
            }
        };
        stop_if_asked()?;
        let offset = system::resume_offset(choices, runner)?;
        let cmdline = choices.cmdline(&uuids, offset.as_deref());
        system::unpack_stage3(choices, runner)?;
        stop_if_asked()?;
        system::configure(choices, account, &uuids, &cmdline, &home_key, runner)?;
        stop_if_asked()?;
        system::install_inside(choices, account, password, runner)?;
        stop_if_asked()?;
        match choices.loader {
            crate::boot::Loader::Grub => system::tidy_boot_menu(choices, runner)?,
            crate::boot::Loader::Limine => {
                system::limine_menu(choices, &uuids.root_fs, &cmdline, runner)?
            }
        }
        let config_path = first_config::put_in_place(config, choices, account, &uuids, runner)?;
        stop_if_asked()?;
        let mut edited_ok = true;
        if edit {
            // Problems left after editing: the config as it was before the
            // edit is put back (it was checked then), so the install goes on
            // with it and your edits wait next to it.
            match first_config::edit(&config_path, &account.hostname, runner) {
                Ok(first_config::Edited::Good) => {}
                Ok(first_config::Edited::PutBack(edits)) => {
                    let admin = admin_in(&config_path);
                    println!(
                        "{}",
                        put_back_note(&config_path, &edits, &choices.mnt, admin)
                    );
                }
                Err(err) => {
                    println!(
                        "{}",
                        crate::progress::say(&format!(
                            "\n⚠ {err:#}. bunny didn't apply it; fix it after restarting."
                        ))
                    );
                    edited_ok = false;
                }
            }
        }
        let switched =
            edited_ok && first_config::first_switch(choices, account, &config_path, runner)?;
        // After the switch, so the first commit has bunny.lock too.
        first_config::start_history(config, choices, account, runner)?;
        Ok(Finished { switched })
    })();
    runner.steps_finished(result.is_ok());
    if result.is_ok() {
        keep_log(runner.log_file().as_deref(), choices, runner);
        let args: Vec<String> = std::env::args().skip(1).collect();
        keep_recording(
            crate::dev::current_recording().as_deref(),
            &args,
            choices,
            account,
            runner,
        );
    }
    let _ = system::finish(choices, runner);
    first_config::clean_up(config, runner);
    if !runner.dry() {
        let _ = std::fs::remove_file(&home_key);
    }
    if result.is_ok() {
        return result;
    }
    // It failed or was stopped: say whether everything was put away, so the
    // next `bunny install` isn't a surprise.
    let left = if runner.dry() {
        None
    } else {
        system::left_behind(
            choices,
            &std::fs::read_to_string("/proc/mounts").unwrap_or_default(),
            std::path::Path::new("/dev/mapper"),
        )
    };
    if crate::interrupt::happened() {
        anyhow::bail!("{}", stopped_message(choices, left.as_deref()));
    }
    if let Some(left) = left {
        println!("{}", crate::progress::say(&format!("\n⚠ {left}")));
    }
    result
}

/// What's said after Ctrl+C stopped an install: where that leaves the disk,
/// and what to do next.
/// After `--edit` inside the new system ended with a mistake left: the
/// config was put back as before the edit, and the edits wait next to it.
/// Paths are shown as they'll be in the new system, not under the mount, and
/// the commands use the admin tool that system will have (`admin`).
fn put_back_note(
    config_path: &std::path::Path,
    edits: &std::path::Path,
    mnt: &std::path::Path,
    admin: &str,
) -> String {
    let inside = |p: &std::path::Path| match p.strip_prefix(mnt) {
        Ok(rel) => format!("/{}", rel.display()),
        Err(_) => p.display().to_string(),
    };
    let (config, edits) = (inside(config_path), inside(edits));
    crate::progress::say(&format!(
        "\n⚠ Your edits still had a mistake, so bunny put back {config} as it was before \
         you edited it, and goes on with that.\n  \
         Your edits are kept in {edits}. After restarting, fix the line named above, \
         copy it over {config} and apply it:\n    \
         {admin} cp {edits} {config}\n    \
         {admin} bunny switch"
    ))
}

/// The admin command (`sudo` or `doas`) the config at `path` chooses under
/// `[security]`: the one the new system will have once it's applied. sudo,
/// the default, when it says nothing or can't be read. Not
/// `security::admin()`, which reads the running system's config (here, the
/// live USB's).
fn admin_in(path: &std::path::Path) -> &'static str {
    crate::config::Config::load(path)
        .ok()
        .and_then(|c| c.security)
        .map(|s| s.privilege.command())
        .unwrap_or("sudo")
}

fn stopped_message(choices: &Choices, left: Option<&str>) -> String {
    let mut out = String::from(
        "Stopped with Ctrl+C. The install isn't finished, so the new system won't start yet.",
    );
    match (left, choices.mounted.is_some()) {
        (Some(left), _) => {
            out.push_str("\n  ");
            out.push_str(left);
        }
        (None, true) => out.push_str(
            "\n  Your partitions are still mounted, as you had them. To carry on, run the \
             same bunny install command again: it starts from the beginning.",
        ),
        (None, false) => out.push_str(&format!(
            "\n  bunny unmounted it{}, so nothing is left in use. To carry on, run the same \
             bunny install command again: it starts from the beginning.",
            if choices.encrypt {
                " and locked the disk again"
            } else {
                ""
            }
        )),
    }
    out
}

/// Copies the install's log (what the tools printed) into the new system's
/// `/var/log/bunny/`, so it's still there after restarting. Never stops the
/// install.
fn keep_log(log: Option<&std::path::Path>, choices: &Choices, runner: &dyn Runner) {
    let (Some(log), false) = (log, runner.dry()) else {
        return;
    };
    let Some(name) = log.file_name() else {
        return;
    };
    let dir = choices.mnt.join("var/log/bunny");
    if std::fs::create_dir_all(&dir).is_ok() && std::fs::copy(log, dir.join(name)).is_ok() {
        println!(
            "{}",
            crate::progress::say(&format!(
                "\n  What each tool printed is in /var/log/bunny/{} (in the new system too).",
                name.to_string_lossy()
            ))
        );
    }
}

/// When this install is being recorded (developer mode, on by default on a
/// preview USB), copies the recording into your home folder in the new
/// system, so `bunny report` there sends it after the first start. Never
/// stops the install.
fn keep_recording(
    log: Option<&std::path::Path>,
    args: &[String],
    choices: &Choices,
    account: &Account,
    runner: &mut dyn Runner,
) {
    let Some(log) = log else {
        return;
    };
    let user = &account.username;
    let home = format!("/home/{user}");
    let sessions = ".local/state/bunny/sessions";
    say(runner, "Keeping the recording of this install (developer mode)", "Copies the recording of this install into your home folder in the new system,\nso `bunny report` can send it after the first start.");
    if runner.dry() {
        would(
            runner,
            "copy",
            &format!("{} to {home}/{sessions}/", log.display()),
        );
        return;
    }
    let to = choices.mnt.join(&home[1..]).join(sessions);
    let copied = crate::dev::copy_recording(log, &to, args).and_then(|_| {
        let owned = runner.run(&[
            "chroot".into(),
            choices.mnt.to_string_lossy().into_owned(),
            "chown".into(),
            "-R".into(),
            format!("{user}:"),
            format!("{home}/.local"),
        ])?;
        if owned {
            Ok(())
        } else {
            anyhow::bail!("couldn't give it to {user}")
        }
    });
    match copied {
        Ok(()) => println!(
            "  ✓ It's in {home}/{sessions}/. After restarting, `bunny report` sends it\n    \
             (it shows what it sends and asks first)."
        ),
        Err(err) => println!(
            "{}",
            crate::progress::say(&format!(
                "  ⚠ Couldn't copy it into the new system ({err:#}).\n    \
             It's still on the USB, in {}, until you restart.",
                log.display()
            ))
        ),
    }
}

/// Starts a step: `==> Partitioning /dev/vda`. On a plain-words dry run
/// (`--dry-run` without `--verbose`) it's followed by what the step does,
/// since its commands aren't shown.
pub(crate) fn say(runner: &dyn Runner, title: &str, what: &str) {
    runner.step_started(title);
    print!("{}", heading(runner.describes_steps(), title, what));
}

fn heading(describe: bool, title: &str, what: &str) -> String {
    let mut out = format!("\n==> {title}\n");
    if describe {
        for line in what.lines() {
            out.push_str(&format!("    {line}\n"));
        }
    }
    out
}

/// `  (would write) /etc/fstab` on a dry run that lists every command and
/// file (`--dry-run --verbose`); nothing on a plain-words one.
pub(crate) fn would(runner: &dyn Runner, verb: &str, what: &str) {
    if !runner.describes_steps() {
        println!("  (would {verb}) {what}");
    }
}

/// How the install ended.
#[derive(Debug)]
pub struct Finished {
    /// The first `bunny switch` ran and the lock was written.
    pub switched: bool,
}

/// A random key for the /home disk, readable only by root.
fn make_key(path: &std::path::Path, runner: &dyn Runner) -> Result<()> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    if runner.dry() {
        would(
            runner,
            "make",
            &format!("a random key for the /home disk in {}", path.display()),
        );
        return Ok(());
    }
    let mut key = [0u8; 64];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut key)?;
    let _ = std::fs::remove_file(path);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o400)
        .open(path)?;
    use std::io::Write;
    file.write_all(&key)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records commands and does nothing.
    #[derive(Default)]
    struct Recorded(Vec<String>, bool);
    impl Runner for Recorded {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            self.0.push(cmd.join(" "));
            Ok(true)
        }
        fn dry(&self) -> bool {
            self.1
        }
    }

    #[test]
    fn a_put_back_config_names_both_files_inside_the_new_system() {
        let mnt = std::path::Path::new("/mnt/bunny");
        let note = put_back_note(
            &mnt.join("etc/bunny/bunny.toml"),
            &mnt.join("etc/bunny/bunny.toml.edited"),
            mnt,
            "sudo",
        );
        assert!(note.contains("put back /etc/bunny/bunny.toml"), "{note}");
        assert!(
            note.contains("sudo cp /etc/bunny/bunny.toml.edited /etc/bunny/bunny.toml"),
            "{note}"
        );
        assert!(note.contains("sudo bunny switch"), "{note}");
        assert!(!note.contains("/mnt/bunny"), "{note}");
        for line in note.lines() {
            assert!(line.chars().count() <= 80, "too wide: {line}");
        }
    }

    #[test]
    fn the_put_back_commands_use_the_admin_tool_the_config_chooses() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("bunny.toml");

        // doas chosen: sudo won't be there after the first switch.
        std::fs::write(&config, "[security]\nprivilege = \"doas\"\n").unwrap();
        assert_eq!(admin_in(&config), "doas");
        let note = put_back_note(
            &config,
            &dir.path().join("bunny.toml.edited"),
            dir.path(),
            admin_in(&config),
        );
        assert!(
            note.contains("doas cp /bunny.toml.edited /bunny.toml"),
            "{note}"
        );
        assert!(note.contains("doas bunny switch"), "{note}");
        assert!(!note.contains("sudo"), "{note}");

        // Nothing said, or a file that can't be read: sudo, the default.
        std::fs::write(&config, "packages = []\n").unwrap();
        assert_eq!(admin_in(&config), "sudo");
        assert_eq!(admin_in(&dir.path().join("missing.toml")), "sudo");
    }

    fn account() -> Account {
        Account {
            username: "you".into(),
            hostname: "laptop".into(),
            ssh: false,
            timezone: "UTC".into(),
            keymap: "us".into(),
        }
    }

    #[test]
    fn a_recorded_install_is_copied_into_your_home_folder() {
        let usb = tempfile::tempdir().unwrap();
        let log = usb.path().join("20261119-201500-install.log");
        std::fs::write(&log, "recorded\n").unwrap();
        let mnt = tempfile::tempdir().unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt: mnt.path().to_path_buf(),
            ..Default::default()
        };
        let mut r = Recorded::default();
        keep_recording(
            Some(&log),
            &["install".into()],
            &choices,
            &account(),
            &mut r,
        );
        let sessions = mnt.path().join("home/you/.local/state/bunny/sessions");
        assert!(sessions.join("20261119-201500-install.log").is_file());
        assert!(sessions.join("20261119-201500-install.toml").is_file());
        assert_eq!(
            r.0,
            [format!(
                "chroot {} chown -R you: /home/you/.local",
                mnt.path().display()
            )]
        );
    }

    #[test]
    fn nothing_is_copied_when_not_recording_or_on_a_dry_run() {
        let mnt = tempfile::tempdir().unwrap();
        let choices = Choices {
            disk: "/dev/vda".into(),
            mnt: mnt.path().to_path_buf(),
            ..Default::default()
        };
        let mut r = Recorded::default();
        keep_recording(None, &[], &choices, &account(), &mut r);
        let log = mnt.path().join("x-install.log");
        std::fs::write(&log, "").unwrap();
        let mut dry = Recorded(Vec::new(), true);
        keep_recording(Some(&log), &[], &choices, &account(), &mut dry);
        assert!(r.0.is_empty() && dry.0.is_empty());
        assert!(!mnt.path().join("home").exists());
    }

    #[test]
    fn a_plain_dry_run_says_what_each_step_does() {
        let text = heading(
            true,
            "Partitioning /dev/vda",
            "Erases the old partition table.\nMakes two partitions.",
        );
        assert_eq!(
            text,
            "\n==> Partitioning /dev/vda\n    Erases the old partition table.\n    Makes two partitions.\n"
        );
        // A real install (and --verbose) shows only the step's name.
        assert_eq!(
            heading(false, "Partitioning /dev/vda", "Erases…"),
            "\n==> Partitioning /dev/vda\n"
        );
    }

    #[test]
    fn a_plain_dry_run_goes_through_every_step() {
        // The whole install against nothing: every step runs, no command
        // does anything, and nothing on this computer is touched.
        let choices = Choices {
            disk: "/dev/vda".into(),
            encrypt: true,
            home_disk: Some("/dev/vdb".into()),
            swap_mib: 1024,
            hibernate: true,
            mnt: "/nonexistent/bunny-test".into(),
            ..Default::default()
        };
        let account = Account {
            username: "you".into(),
            hostname: "laptop".into(),
            ssh: false,
            timezone: "UTC".into(),
            keymap: "us".into(),
        };
        let mut runner = crate::apply::StepsRunner;
        let finished = run(
            &choices,
            &account,
            "a password",
            &first_config::Source::Starter,
            false,
            &mut runner,
        )
        .unwrap();
        assert!(finished.switched);
        assert!(!std::path::Path::new("/nonexistent/bunny-test").exists());
    }

    /// A runner that records what it's asked to run and says it's a dry
    /// run, so nothing on this computer is touched.
    #[derive(Default)]
    struct DryRecorded(Vec<String>);
    impl Runner for DryRecorded {
        fn run(&mut self, cmd: &[String]) -> Result<bool> {
            self.0.push(cmd.join(" "));
            Ok(true)
        }
        fn dry(&self) -> bool {
            true
        }
    }

    /// Roadmap queue 18 (the G16, December 15): Ctrl+C stops the install
    /// at the next step, and the new system is still unmounted and the
    /// disk locked, in that order, so the same command can be run again.
    #[test]
    fn ctrl_c_stops_the_install_and_still_puts_everything_away() {
        let choices = Choices {
            disk: "/dev/vda".into(),
            encrypt: true,
            mnt: "/nonexistent/bunny-test".into(),
            ..Default::default()
        };
        let account = account();
        crate::interrupt::press_ctrl_c_in_this_test();
        let mut runner = DryRecorded::default();
        let err = run(
            &choices,
            &account,
            "a password",
            &first_config::Source::Starter,
            false,
            &mut runner,
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.starts_with("Stopped with Ctrl+C. The install isn't finished"),
            "{err}"
        );
        assert!(
            err.contains("run the same bunny install command again"),
            "{err}"
        );
        let ran = runner.0;
        assert!(
            !ran.iter().any(|c| c.starts_with("chroot ")),
            "nothing more was started in the new system: {ran:#?}"
        );
        let unmount = ran
            .iter()
            .position(|c| c == "umount --recursive /nonexistent/bunny-test")
            .expect("unmounted");
        let lock = ran
            .iter()
            .position(|c| c == "cryptsetup close bunny-root")
            .expect("locked");
        assert!(unmount < lock, "{ran:#?}");
        assert_eq!(
            lock,
            ran.len() - 1,
            "locking the disk is the last thing: {ran:#?}"
        );
    }

    #[test]
    fn the_stop_message_says_where_that_leaves_the_disk() {
        let mut choices = Choices {
            disk: "/dev/vda".into(),
            encrypt: true,
            ..Default::default()
        };
        let said = stopped_message(&choices, None);
        assert!(
            said.contains("bunny unmounted it and locked the disk again"),
            "{said}"
        );
        assert!(said.contains("it starts from the beginning"), "{said}");
        choices.encrypt = false;
        let said = stopped_message(&choices, None);
        assert!(
            said.contains("bunny unmounted it, so nothing is left in use"),
            "{said}"
        );
        // Something couldn't be put away: the commands, not "all is well".
        let said = stopped_message(
            &choices,
            Some("Something is still using it.\n    umount --recursive /mnt/bunny"),
        );
        assert!(said.contains("umount --recursive /mnt/bunny"), "{said}");
        assert!(!said.contains("nothing is left in use"), "{said}");
    }
}
