//! `bunny backup --restore`: everything in a backup, in a new folder
//! ([`crate::backup::restore`]). This asks the questions.

use std::path::Path;
use std::process::ExitCode;

use anyhow::{anyhow, bail, Context, Result};

use super::{confirm, Default};
use crate::apply::Runner;
use crate::backup::{copy, named, restore, FOLDER};
use crate::config::Config;
use crate::config_repo::Person;

/// How many backups the question lists. Any other can still be chosen.
const SHOW: usize = 15;

const NOTHING: &str = "Nothing was changed.";

/// What was asked for on the command line.
pub(crate) struct Wanted<'a> {
    /// The new folder's name.
    pub name: Option<&'a str>,
    /// Don't ask anything.
    pub yes: bool,
}

pub(crate) fn restore_cmd(
    folder: Option<&Path>,
    wanted: &Wanted,
    config: &Path,
    root: &Path,
) -> Result<ExitCode> {
    let real_system = root == Path::new("/");
    // Mistakes are found before the password is asked for.
    if let Some(why) = wanted.name.and_then(restore::bad_name) {
        bail!("Not restored: the new folder can't have that name: {why}.");
    }
    let said = match folder {
        Some(folder) => {
            let drive = folder
                .canonicalize()
                .with_context(|| format!("Not restored: there's no folder {}", folder.display()))?;
            if let Some(code) = super::elevate(real_system)? {
                return Ok(code);
            }
            from_drive(
                &drive,
                wanted,
                root,
                super::runner_for(real_system).as_mut(),
            )?
        }
        None => {
            let device = named::find(root, &named_drive(config)?).map_err(not_restored)?;
            if let Some(code) = super::elevate(real_system)? {
                return Ok(code);
            }
            let mut runner = super::runner_for(real_system);
            // Ctrl+C stops the copying, not bunny: it still has to unmount.
            let _careful = crate::interrupt::Careful::start();
            let drive = named::mount(root, device, runner.as_mut()).map_err(not_restored)?;
            let done = from_drive(drive.at(), wanted, root, runner.as_mut());
            drive.end(done, runner.as_mut())?
        }
    };
    println!("{said}");
    Ok(ExitCode::SUCCESS)
}

/// The UUID of the drive in the config.
fn named_drive(config: &Path) -> Result<String> {
    let which = || {
        "Not restored: which drive? Mount it, and say where it is:\n    \
         bunny backup /mnt/backup --restore"
    };
    // A new computer may not have a config at all.
    if !config.exists() {
        bail!(which());
    }
    let cfg = Config::load(config)?;
    if let Some(problem) = cfg.backup.problems().first() {
        bail!("Not restored: {}", cfg.show(problem));
    }
    cfg.backup.drive.with_context(which)
}

/// Finding and mounting the drive is shared with making a backup, which says
/// "Not backed up" when it fails.
fn not_restored(err: anyhow::Error) -> anyhow::Error {
    let said = format!("{err:#}");
    let why = said.strip_prefix("Not backed up: ").unwrap_or(&said);
    anyhow!("Not restored: {why}")
}

/// Restores from the drive mounted at `drive`. Returns what to say.
fn from_drive(
    drive: &Path,
    wanted: &Wanted,
    root: &Path,
    runner: &mut dyn Runner,
) -> Result<String> {
    if runner
        .output(&["rsync".into(), "--version".into()])
        .is_err()
    {
        bail!(
            "Not restored: bunny copies your files with rsync, which isn't installed.\n  \
             To install it: bunny add net-misc/rsync"
        );
    }
    let person = Person::invoking(root).context(
        "Not restored: bunny doesn't know whose home folder to use.\n  \
         Run it as your own user, not as root: it asks for your password by itself",
    )?;
    if !person.home.is_dir() && !runner.dry() {
        bail!(
            "Not restored: your home folder ({}) isn't there, and that's where the files go.",
            person.home.display()
        );
    }
    let computers = restore::computers(drive)?;
    let Some(computer) = which_computer(&computers, wanted.yes)? else {
        return Ok(NOTHING.to_string());
    };
    let Some(backup) = which_backup(computer, wanted.yes)? else {
        return Ok(NOTHING.to_string());
    };
    let files = restore::files_of(drive, &computer.name, backup)?;
    // Nothing may tidy up these backups while one is being read.
    let _in_use = copy::lock(&drive.join(FOLDER).join(&computer.name)).map_err(not_restored)?;

    let usual = restore::usual_name(&computer.name, taken_at(backup));
    let name = match wanted.name {
        Some(name) => name.to_string(),
        None if wanted.yes => usual,
        None => match which_name(&restore::free_name(&person.home, &usual))? {
            Some(name) => name,
            None => return Ok(NOTHING.to_string()),
        },
    };
    let name = restore::free_name(&person.home, &name);

    println!("Measuring the backup…");
    let needed = restore::measure(&files, runner)?;
    let free = crate::space::usage(&person.home).map(|(_, free)| free);
    if crate::interrupt::happened() {
        return Ok(NOTHING.to_string());
    }
    if let Some(why) = restore::wont_fit(needed, free) {
        bail!(why);
    }
    let size = |bytes: Option<u64>| bytes.map_or("unknown".to_string(), crate::space::size);
    println!(
        "\nAll the files this backup has from /home are copied to a new folder:\n  \
         from  {}, {} ({})\n  \
         to    {} ({} free)\n  \
         The files you have now stay as they are, and so does the backup.",
        computer.name,
        when(backup),
        size(needed),
        person.home.join(&name).display(),
        size(free)
    );
    if !wanted.yes && !confirm("Restore now?", Default::Yes)? {
        return Ok(NOTHING.to_string());
    }
    restore::bring_back(&files, &person, &name, needed, runner)
}

/// Whose files? Only asked when there's more than one, and then without an
/// answer for Enter: the computer you want may well not be this one.
fn which_computer(
    computers: &[restore::Computer],
    yes: bool,
) -> Result<Option<&restore::Computer>> {
    if let [only] = computers {
        return Ok(Some(only));
    }
    if yes {
        let names: Vec<&str> = computers.iter().map(|c| c.name.as_str()).collect();
        bail!(
            "Not restored: this drive has backups of {}, so bunny has to ask which one.\n  \
             Run the same command without --yes.",
            names.join(" and ")
        );
    }
    println!("Which computer's files?");
    let width = computers.iter().map(|c| c.name.len()).max().unwrap_or(0);
    for (i, computer) in computers.iter().enumerate() {
        println!(
            "  {}) {:width$}  last backed up {}",
            i + 1,
            computer.name,
            when(&computer.backups[0])
        );
    }
    Ok(ask_number(computers.len(), None)?.map(|i| &computers[i]))
}

/// Which of this computer's backups? Enter takes the newest.
fn which_backup(computer: &restore::Computer, yes: bool) -> Result<Option<&String>> {
    let backups = &computer.backups;
    if yes || backups.len() == 1 {
        return Ok(backups.first());
    }
    println!("Which backup of {}?", computer.name);
    for (i, backup) in backups.iter().take(SHOW).enumerate() {
        let newest = if i == 0 { " (the newest)" } else { "" };
        println!("  {}) {}{newest}", i + 1, when(backup));
    }
    if let Some(oldest) = backups.iter().skip(SHOW).last() {
        println!("  …\n  {}) {}", backups.len(), when(oldest));
    }
    Ok(ask_number(backups.len(), Some(0))?.map(|i| &backups[i]))
}

/// The new folder's name; Enter takes `usual`. None: no answer.
fn which_name(usual: &str) -> Result<Option<String>> {
    loop {
        let Some(answer) = ask(&format!("Name of the new folder [{usual}]: "))? else {
            return Ok(None);
        };
        let name = match answer.trim() {
            "" => usual,
            typed => typed,
        };
        match restore::bad_name(name) {
            None => return Ok(Some(name.to_string())),
            Some(why) => println!("  That can't be a folder's name: {why}."),
        }
    }
}

/// Asks for a number from 1 to `len` and returns it counted from 0. None: no
/// answer, which never picks anything.
fn ask_number(len: usize, enter: Option<usize>) -> Result<Option<usize>> {
    let hint = enter.map_or(String::new(), |i| format!(" [{}]", i + 1));
    loop {
        let Some(answer) = ask(&format!("Choose 1 to {len}{hint}: "))? else {
            return Ok(None);
        };
        if let Some(picked) = parse_number(&answer, len, enter) {
            return Ok(Some(picked));
        }
        println!("  Type a number from 1 to {len}.");
    }
}

fn parse_number(answer: &str, len: usize, enter: Option<usize>) -> Option<usize> {
    match answer.trim() {
        "" => enter,
        typed => typed
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=len).contains(n))
            .map(|n| n - 1),
    }
}

/// One line from the terminal. None: Ctrl+C, or no more input.
fn ask(question: &str) -> Result<Option<String>> {
    use std::io::Write;
    print!("{question}");
    std::io::stdout().flush()?;
    let answer = crate::interrupt::read_line()?;
    if answer.is_none() {
        println!();
    }
    Ok(answer)
}

fn taken_at(backup: &str) -> i64 {
    crate::earlier::stamp_time(backup).unwrap_or(0)
}

/// When a backup was made, in this computer's time zone: `December 28, 5:02 PM`.
fn when(backup: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    crate::rollback::epoch_local_time(taken_at(backup), now).unwrap_or_else(|| backup.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_only_answers_when_there_is_a_usual_answer() {
        assert_eq!(parse_number("\n", 3, Some(0)), Some(0));
        assert_eq!(parse_number("\n", 3, None), None);
        assert_eq!(parse_number(" 3 \n", 3, None), Some(2));
        for wrong in ["0", "4", "y", "-1", "1 2"] {
            assert_eq!(parse_number(wrong, 3, Some(0)), None, "{wrong}");
        }
    }

    #[test]
    fn yes_never_guesses_whose_files() {
        let computer = |name: &str| restore::Computer {
            name: name.to_string(),
            backups: vec!["20261228-120000".into(), "20261227-120000".into()],
        };
        let both = [computer("desktop"), computer("laptop")];
        let why = which_computer(&both, true).unwrap_err().to_string();
        assert!(why.contains("backups of desktop and laptop"), "{why}");
        let only = which_computer(&both[1..], true).unwrap().unwrap();
        assert_eq!(only.name, "laptop");
        let newest = which_backup(only, true).unwrap().unwrap();
        assert_eq!(newest, "20261228-120000");
    }

    #[test]
    fn a_drive_that_isnt_there_says_not_restored() {
        let err = anyhow!("Not backed up: the drive named in your config isn't there.");
        let said = not_restored(err).to_string();
        assert!(said.starts_with("Not restored: the drive"), "{said}");
        // A backup that's running doesn't say "Not backed up".
        let folder = tempfile::tempdir().unwrap();
        let _running = copy::lock(folder.path()).unwrap();
        let said = not_restored(copy::lock(folder.path()).unwrap_err()).to_string();
        assert!(said.starts_with("Not restored: Another backup"), "{said}");
    }

    #[test]
    fn without_a_config_it_asks_for_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("bunny.toml");
        for make_it in [false, true] {
            if make_it {
                std::fs::write(&config, "packages = []\n").unwrap();
            }
            let why = named_drive(&config).unwrap_err().to_string();
            assert!(why.contains("bunny backup /mnt/backup --restore"), "{why}");
        }
    }
}
