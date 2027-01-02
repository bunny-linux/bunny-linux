//! Which folder on the drive is this computer's.
//!
//! The folder has the computer's name, but two computers can have the same
//! one. Sharing a folder would mix up their files, and a backup removes what
//! was cut short before it, which could be the other computer's. So each
//! folder says which `/home` it's of, by the UUID of the file system `/home`
//! is on. That stays the same after an undo or a new name for the computer,
//! and differs after a new install.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::FOLDER;
use crate::apply::Runner;
use crate::earlier::{is_uuid, HOME};

/// The file that says it, in the computer's folder. The UUID is its first line.
const NOTE: &str = "which-home.txt";
const WHY: &str = "\
The line above is the UUID of the /home these backups are of. bunny reads it,
so two computers with the same name don't share a folder. Leave this file here.
";

/// This computer's place on a drive.
#[derive(Debug)]
pub struct Place {
    pub folder: PathBuf,
    /// The UUID that goes in its [`NOTE`].
    home: String,
    /// The computer's name, when another computer's folder has it already
    /// and this one got a number.
    pub name_taken: Option<String>,
}

/// Where this computer's backups go on the drive seen at `drive`. Changes
/// nothing.
pub fn place(drive: &Path, root: &Path, runner: &mut dyn Runner) -> Result<Place> {
    place_of(&this_home(root, runner)?, drive, root)
}

/// The UUID of `/home`'s file system. The few kinds without one all count
/// as the same.
fn this_home(root: &Path, runner: &mut dyn Runner) -> Result<String> {
    let home = root.join(HOME).display().to_string();
    let ask = ["findmnt", "-nvro", "UUID", "--target", &home];
    let said = runner.output(&ask.map(str::to_string))?.unwrap_or_default();
    // With two drives mounted there, the last one is the one you see.
    let uuid = said.lines().last().unwrap_or_default().trim();
    Ok(if is_uuid(uuid) { uuid } else { "unknown" }.to_string())
}

/// The folder that's `home`'s already, or else the computer's name, with a
/// number when another computer has that one.
fn place_of(home: &str, drive: &Path, root: &Path) -> Result<Place> {
    let all = drive.join(FOLDER);
    let mut others = Vec::new();
    for name in folders_in(&all)? {
        match read_note(&all.join(&name))? {
            Some(whose) if whose == home => {
                return Ok(Place {
                    folder: all.join(name),
                    home: whose,
                    name_taken: None,
                })
            }
            Some(_) => others.push(name),
            None => {}
        }
    }
    let computer = computer_name(root);
    let mut name = computer.clone();
    let mut number = 1;
    while others.contains(&name) {
        number += 1;
        name = format!("{computer} {number}");
    }
    Ok(Place {
        folder: all.join(name),
        home: home.to_string(),
        name_taken: (number > 1).then_some(computer),
    })
}

impl Place {
    /// Writes down whose the folder is, unless it says so already.
    pub fn write_note(&self) -> Result<()> {
        if read_note(&self.folder)?.is_some() {
            return Ok(());
        }
        let text = format!("{}\n\n{WHY}", self.home);
        // Replaces a link instead of writing where it leads.
        crate::atomic::write_with_mode(&self.folder.join(NOTE), text, 0o644).with_context(|| {
            format!(
                "Not backed up: couldn't write to {}. Nothing was copied",
                self.folder.display()
            )
        })
    }
}

fn computer_name(root: &Path) -> String {
    crate::config::this_host(root)
        .filter(|name| crate::commands::valid_hostname(name))
        .unwrap_or_else(|| "this-computer".to_string())
}

/// The names of the folders in `all`, in order. None when it isn't there.
fn folders_in(all: &Path) -> Result<Vec<String>> {
    let couldnt = || cant_read(all);
    let entries = match std::fs::read_dir(all) {
        Ok(entries) => entries,
        Err(err) if not_there(&err) => return Ok(Vec::new()),
        Err(err) => return Err(err).with_context(couldnt),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.with_context(couldnt)?;
        if entry.file_type().with_context(couldnt)?.is_dir() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// Whose a folder is. `None` when it doesn't say: a new one, or one from
/// before bunny wrote this down.
fn read_note(folder: &Path) -> Result<Option<String>> {
    let note = folder.join(NOTE);
    match std::fs::symlink_metadata(&note) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => return Ok(None),
        Err(err) if not_there(&err) => return Ok(None),
        // Guessing could mix two computers' files.
        Err(err) => return Err(err).with_context(|| cant_read(&note)),
    }
    let text = std::fs::read(&note).with_context(|| cant_read(&note))?;
    let text = String::from_utf8_lossy(&text);
    Ok(Some(text.lines().next().unwrap_or("").trim().to_string()))
}

fn not_there(err: &std::io::Error) -> bool {
    matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn cant_read(path: &Path) -> String {
    format!(
        "Not backed up: couldn't read {}, which says whose backups are on the drive. \
         Nothing was changed",
        path.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINE: &str = "0f3a1c52-8d1e-4f0b-9a55-1c2d3e4f5a6b";
    const OTHER: &str = "77777777-8d1e-4f0b-9a55-1c2d3e4f5a6b";

    /// A drive, and a computer called `name`.
    fn setup(name: &str) -> (tempfile::TempDir, tempfile::TempDir) {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("etc/conf.d")).unwrap();
        call_it(root.path(), name);
        (tempfile::tempdir().unwrap(), root)
    }

    fn call_it(root: &Path, name: &str) {
        let conf = root.join("etc/conf.d/hostname");
        std::fs::write(conf, format!("hostname=\"{name}\"\n")).unwrap();
    }

    /// Finds the place for `home` and makes it, as a backup does. Returns
    /// the folder's name.
    fn back_up(drive: &Path, root: &Path, home: &str) -> String {
        let place = place_of(home, drive, root).unwrap();
        std::fs::create_dir_all(&place.folder).unwrap();
        place.write_note().unwrap();
        place.folder.file_name().unwrap().to_string_lossy().into()
    }

    #[test]
    fn the_folder_has_the_computers_name() {
        let (drive, root) = setup("laptop");
        assert_eq!(back_up(drive.path(), root.path(), MINE), "laptop");
        assert_eq!(back_up(drive.path(), root.path(), MINE), "laptop");
        // A name that would lead somewhere else isn't used as a folder.
        let (drive, root) = setup("../../etc");
        assert_eq!(back_up(drive.path(), root.path(), MINE), "this-computer");
    }

    #[test]
    fn the_home_you_see_is_the_one_that_counts() {
        struct Findmnt(&'static str);
        impl Runner for Findmnt {
            fn run(&mut self, cmd: &[String]) -> Result<bool> {
                panic!("ran {cmd:?}");
            }
            fn output(&mut self, _: &[String]) -> Result<Option<String>> {
                Ok(Some(self.0.to_string()))
            }
        }
        let home = |said| this_home(Path::new("/"), &mut Findmnt(said)).unwrap();
        assert_eq!(home("0f3a1c52-8d1e-4f0b-9a55-1c2d3e4f5a6b\n"), MINE);
        // Another drive mounted over it: findmnt prints both.
        let both = "77777777-8d1e-4f0b-9a55-1c2d3e4f5a6b\n0f3a1c52-8d1e-4f0b-9a55-1c2d3e4f5a6b\n";
        assert_eq!(home(both), MINE);
        // No UUID, as with ZFS.
        assert_eq!(home("\n"), "unknown");
    }

    #[test]
    fn two_computers_with_one_name_never_share() {
        let (drive, root) = setup("laptop");
        let (drive, root) = (drive.path(), root.path());
        assert_eq!(back_up(drive, root, OTHER), "laptop");
        let place = place_of(MINE, drive, root).unwrap();
        assert_eq!(place.name_taken.as_deref(), Some("laptop"));
        assert_eq!(back_up(drive, root, MINE), "laptop 2");
        let place = place_of(MINE, drive, root).unwrap();
        assert_eq!(place.name_taken, None, "only said the first time");
        assert_eq!(back_up(drive, root, "unknown"), "laptop 3");
        // Each finds its own again, also when the first one is gone.
        assert_eq!(back_up(drive, root, OTHER), "laptop");
        std::fs::remove_dir_all(drive.join(FOLDER).join("laptop")).unwrap();
        assert_eq!(back_up(drive, root, MINE), "laptop 2");
    }

    #[test]
    fn a_damaged_note_is_never_taken_for_ours() {
        let (drive, root) = setup("laptop");
        back_up(drive.path(), root.path(), OTHER);
        let note = drive.path().join(FOLDER).join("laptop").join(NOTE);
        // Damaged: somebody's, but not ours.
        std::fs::write(&note, "").unwrap();
        assert_eq!(back_up(drive.path(), root.path(), MINE), "laptop 2");
    }

    #[test]
    fn a_renamed_computer_goes_on_in_its_folder() {
        let (drive, root) = setup("laptop");
        back_up(drive.path(), root.path(), MINE);
        call_it(root.path(), "desktop");
        assert_eq!(back_up(drive.path(), root.path(), MINE), "laptop");
    }

    #[test]
    fn a_folder_that_doesnt_say_whose_it_is_becomes_ours() {
        let (drive, root) = setup("laptop");
        let old = drive.path().join(FOLDER).join("laptop");
        std::fs::create_dir_all(&old).unwrap();
        // A link isn't read, and never written through.
        let elsewhere = drive.path().join("elsewhere");
        std::os::unix::fs::symlink(&elsewhere, old.join(NOTE)).unwrap();
        assert_eq!(back_up(drive.path(), root.path(), MINE), "laptop");
        assert!(!elsewhere.exists());
        assert_eq!(read_note(&old).unwrap().as_deref(), Some(MINE));
    }
}
