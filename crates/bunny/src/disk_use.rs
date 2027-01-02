//! `bunny disk --use`: opens a drive that has files on it already, in a
//! folder of its own, and says how to keep it that way.
//!
//! It never formats, and never touches the drive the system runs from. All
//! it changes is one new folder in `/mnt` and what's mounted until the next
//! start. The line for `/etc/fstab` is shown, not written.

use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context, Result};

use crate::apply::{PrintRunner, Runner, SystemRunner};
use crate::commands::{confirm, elevate, Default};
use crate::config_repo::Person;
use crate::disk_view::{clean, holds_the_system, kind, part_of_a_set, whole_drive, TOO_SMALL};
use crate::disks::{self, size, Disk, Part};
use crate::earlier::is_uuid;
use crate::interrupt;
use crate::progress::say;
use crate::security::admin;

/// A format bunny can open.
#[derive(Debug, PartialEq)]
struct Format {
    /// What lsblk calls it.
    name: &'static str,
    /// What `mount` calls it.
    linux: &'static str,
    /// For Windows' formats: the option that keeps letters like é in file
    /// names right. These formats don't know Linux's users either, so one
    /// user gets all the files.
    windows: Option<&'static str>,
}

const fn format(name: &'static str, linux: &'static str, windows: Option<&'static str>) -> Format {
    Format {
        name,
        linux,
        windows,
    }
}

/// The ones the VM test `disk-use` opens. NTFS is `ntfs3`: in some kernels
/// plain `ntfs` can only read.
const FORMATS: [Format; 6] = [
    format("ext4", "ext4", None),
    format("btrfs", "btrfs", None),
    format("xfs", "xfs", None),
    format("exfat", "exfat", Some("iocharset=utf8")),
    format("vfat", "vfat", Some("utf8")),
    format("ntfs", "ntfs3", Some("iocharset=utf8")),
];

/// What lsblk calls the partitions that never hold your files.
const START_UP: &str = "EFI System";
const WINDOWS_REPAIR: &str = "Windows recovery environment";

/// What to do, from the command line.
pub struct Options<'a> {
    /// A drive's name, or its device name. bunny asks when there's none.
    pub drive: Option<&'a str>,
    pub yes: bool,
    pub root: &'a Path,
    /// A file to read instead of asking lsblk (for testing).
    pub lsblk: Option<&'a Path>,
}

/// A part of a drive that could be opened, or why it can't be.
struct Candidate {
    /// What its owner called it, else the drive's maker.
    name: String,
    /// "hard drive, WDC WD40EZRZ"
    drive: String,
    part: Part,
    /// On the drive the system runs from.
    on_own_drive: bool,
    problem: Option<String>,
}

pub fn command(options: &Options) -> Result<ExitCode> {
    // A made-up computer's drives are never opened on this one.
    let real = options.root == Path::new("/") && options.lsblk.is_none();
    // First, because only root can see what's on every drive.
    if let Some(code) = elevate(real)? {
        return Ok(code);
    }
    let mut runner: Box<dyn Runner> = if real {
        Box::new(SystemRunner)
    } else {
        Box::new(PrintRunner)
    };
    let json = disks::ask_lsblk(disks::LSBLK_WITH_SPACE, options.lsblk, &mut SystemRunner)?;
    let mut disks = disks::parse(&json)?;
    if real {
        disks::look_closer(&mut disks, true, &mut SystemRunner);
        find_special_parts(&mut disks, &mut SystemRunner);
    }

    let all = candidates(&disks);
    let (chosen, format) = match options.drive {
        Some(given) => named(&all, given)?,
        None => ask_which(&all, options.yes)?,
    };
    let user = Person::invoking(options.root).and_then(|p| User::of(&p.name, options.root));
    let fstab = std::fs::read_to_string(options.root.join("etc/fstab")).unwrap_or_default();
    let plan = Plan::new(chosen, format, user, &fstab, options.root, runner.as_mut());

    println!("{}", say(&plan.preview()));
    if !options.yes && !confirm("Open it?", Default::Yes)? {
        println!("Nothing was changed.");
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}", say(&plan.open(options.root, runner.as_mut())?));
    Ok(ExitCode::SUCCESS)
}

/// Whether `bunny disk` can offer `--use`.
pub fn any_to_open(disks: &[Disk]) -> bool {
    candidates(disks).iter().any(|c| c.ready().is_ok())
}

/// Marks the partitions that hold a computer's start-up files, or Windows'
/// repair tools. lsblk only says so when it was built with udev, so bunny
/// asks the drive itself.
fn find_special_parts(disks: &mut [Disk], runner: &mut dyn Runner) {
    let parts = disks.iter_mut().flat_map(|d| &mut d.parts);
    for part in parts
        .filter(|p| p.purpose.is_none() && matches!(p.fstype.as_deref(), Some("vfat" | "ntfs")))
    {
        let ask = ["blkid", "-p", "-o", "export", &part.path].map(str::to_string);
        let said = runner.output(&ask).ok().flatten().unwrap_or_default();
        let kind = said
            .lines()
            .find_map(|line| line.strip_prefix("PART_ENTRY_TYPE="));
        // The number of each kind in a GPT, and in an old-style partition table.
        part.purpose = match kind {
            Some("c12a7328-f81f-11d2-ba4b-00a0c93ec93b" | "0xef") => Some(START_UP.into()),
            Some("de94bba4-06d1-4d40-a16a-bfd50179d6ac" | "0x27") => Some(WINDOWS_REPAIR.into()),
            _ => None,
        };
    }
}

/// Every part of every drive, with why it can't be opened if it can't.
fn candidates(disks: &[Disk]) -> Vec<Candidate> {
    let whole: Vec<Part> = disks.iter().map(whole_drive).collect();
    let everything: Vec<&Part> = whole
        .iter()
        .chain(disks.iter().flat_map(|d| &d.parts))
        .collect();
    let mut found = Vec::new();
    for (disk, whole) in disks.iter().zip(&whole) {
        let parts = if disk.parts.first().is_some_and(|p| p.kind == "part") {
            disk.parts.as_slice()
        } else {
            std::slice::from_ref(whole)
        };
        for (i, part) in parts.iter().enumerate() {
            // What's opened on a part comes right after it, and isn't one.
            if part.size < TOO_SMALL || !["part", "disk"].contains(&part.kind.as_str()) {
                continue;
            }
            let opened = if part.kind == "disk" {
                disk.parts.first()
            } else {
                parts.get(i + 1).filter(|next| next.kind != "part")
            };
            let model = disk.model.as_deref().map(clean);
            let label = part.label.as_deref().map(clean);
            let mut drive = kind(disk).to_string();
            if let Some(model) = &model {
                drive.push_str(&format!(", {model}"));
            }
            found.push(Candidate {
                name: label
                    .filter(|l| !l.trim().is_empty())
                    .or(model)
                    .unwrap_or_else(|| "A drive without a name".into()),
                drive,
                on_own_drive: on_own_drive(disk),
                problem: problem(disk, part, opened.is_some(), &everything),
                part: part.clone(),
            });
        }
    }
    found
}

fn on_own_drive(disk: &Disk) -> bool {
    holds_the_system(disk) || disk.is_live_usb()
}

/// Why `part` can't be opened, as the end of a sentence about it.
fn problem(disk: &Disk, part: &Part, opened: bool, everything: &[&Part]) -> Option<String> {
    let why = if on_own_drive(disk) {
        "it's on the drive your system runs from, which bunny leaves alone.".into()
    } else if let Some(at) = part.mounted.first() {
        if at == "[SWAP]" {
            "it's in use as swap (room for what doesn't fit in memory).".into()
        } else {
            format!("it's open already. Its files are at {}", clean(at))
        }
    } else if opened {
        "it's in use: something on it is unlocked, or it's part of a set of drives.".into()
    } else if part
        .purpose
        .as_deref()
        .is_some_and(|p| p.starts_with("EFI"))
    {
        "it holds a computer's start-up files, not yours.".into()
    } else if part.purpose.as_deref() == Some(WINDOWS_REPAIR) {
        "it holds Windows' repair tools, not your files.".into()
    } else {
        match part.fstype.as_deref() {
            None => "Linux recognises nothing on it. It may be new: a new drive has to be \
                     formatted first, which bunny can't do yet."
                .into(),
            Some("crypto_LUKS") => "it's locked (encrypted), and bunny can't unlock drives yet. \
                                    Most file managers can, when you click it."
                .into(),
            Some(format) if part_of_a_set(format) => {
                "it's one of a set of drives that only work together.".into()
            }
            Some(format) if known(format).is_none() => {
                format!("bunny can't open its format yet ({}).", clean(format))
            }
            // A btrfs over two drives, or a drive and its exact copy: Linux
            // could open either.
            Some(_) if !is_the_only_one(part, everything) => {
                "bunny can't tell it apart from another drive: it's a copy of one, or one \
                 btrfs spans both."
                    .into()
            }
            Some(_) => return None,
        }
    };
    Some(why)
}

/// Whether its number can be used to find it, now and at every start.
fn is_the_only_one(part: &Part, everything: &[&Part]) -> bool {
    part.uuid.as_deref().is_some_and(is_uuid)
        && everything.iter().filter(|p| p.uuid == part.uuid).count() == 1
}

fn known(format: &str) -> Option<&'static Format> {
    FORMATS.iter().find(|f| f.name == format)
}

impl Candidate {
    /// Its format when it can be opened, else why not.
    fn ready(&self) -> std::result::Result<&'static Format, &str> {
        match (&self.problem, self.part.fstype.as_deref().and_then(known)) {
            (None, Some(format)) => Ok(format),
            (problem, _) => Err(problem
                .as_deref()
                .unwrap_or("bunny doesn't know its format.")),
        }
    }

    /// "Games  (4.0 TB, hard drive, WDC WD40EZRZ, /dev/sda1)"
    fn describe(&self) -> String {
        format!(
            "{}  ({}, {}, {})",
            self.name,
            size(self.part.size),
            self.drive,
            clean(&self.part.path)
        )
    }

    fn is_called(&self, given: &str) -> bool {
        self.part.path == given
            || self.part.path.strip_prefix("/dev/") == Some(given)
            || self.name.to_lowercase() == given.to_lowercase()
    }
}

/// A drive to open, and its format.
type Ready<'a> = (&'a Candidate, &'static Format);

/// The one somebody named on the command line.
fn named<'a>(all: &'a [Candidate], given: &str) -> Result<Ready<'a>> {
    let called: Vec<&Candidate> = all.iter().filter(|c| c.is_called(given)).collect();
    match called.as_slice() {
        [] => bail!(
            "There's no drive called {given}. Nothing was changed.\n  \
             To see the names of your drives: bunny disk --devices"
        ),
        [one] => match one.ready() {
            Ok(format) => Ok((one, format)),
            Err(why) => bail!("Can't open {}: {why}\n  Nothing was changed.", one.name),
        },
        several => bail!(
            "More than one drive is called {given}. Nothing was changed.\n  \
             Use the name at the end of its line instead, like {}:\n{}",
            several[0].part.path,
            list(several, "•")
        ),
    }
}

/// Asks which one, unless there's only one.
fn ask_which(all: &[Candidate], yes: bool) -> Result<Ready<'_>> {
    let ready: Vec<Ready> = all
        .iter()
        .filter_map(|c| Some((c, c.ready().ok()?)))
        .collect();
    let drives: Vec<&Candidate> = ready.iter().map(|(c, _)| *c).collect();
    match drives.as_slice() {
        [] => bail!(nothing_to_open(all)),
        [_] => Ok(ready[0]),
        several if yes => bail!(
            "There's more than one drive to open, and --yes doesn't guess. Nothing was \
             changed.\n  Name it: bunny disk --use <drive>\n{}",
            list(several, "•")
        ),
        several => {
            println!("Drives you can open:\n");
            for (i, one) in several.iter().enumerate() {
                println!("{}", say(&format!("  {}. {}", i + 1, one.describe())));
            }
            println!();
            let most = several.len();
            loop {
                print!("Which one? (1–{most}): ");
                std::io::stdout().flush()?;
                let Some(answer) = interrupt::read_line()? else {
                    bail!("Cancelled. Nothing was changed.");
                };
                match answer.trim().parse::<usize>() {
                    Ok(i) if (1..=most).contains(&i) => return Ok(ready[i - 1]),
                    _ => println!("Type a number from the list."),
                }
            }
        }
    }
}

fn list(candidates: &[&Candidate], mark: &str) -> String {
    let lines: Vec<String> = candidates
        .iter()
        .map(|c| format!("  {mark} {}", c.describe()))
        .collect();
    lines.join("\n")
}

/// Why nothing can be opened, drive by drive. The system's own isn't worth
/// a line.
fn nothing_to_open(all: &[Candidate]) -> String {
    let mut out = "There's no drive to open. Nothing was changed.".to_string();
    for c in all.iter().filter(|c| !c.on_own_drive) {
        if let Err(why) = c.ready() {
            out.push_str(&format!("\n  • {}: {why}", c.name));
        }
    }
    out.push_str("\n  If yours isn't here, plug it in and run the same command again.");
    out
}

/// Who ran bunny: the files on a Windows drive become theirs.
#[derive(Clone)]
struct User {
    name: String,
    uid: u32,
    gid: u32,
}

impl User {
    fn of(name: &str, root: &Path) -> Option<User> {
        let passwd = std::fs::read_to_string(root.join("etc/passwd")).ok()?;
        let line = passwd.lines().find(|l| l.split(':').next() == Some(name))?;
        let fields: Vec<&str> = line.split(':').collect();
        Some(User {
            name: name.to_string(),
            uid: fields.get(2)?.parse().ok()?,
            gid: fields.get(3)?.parse().ok()?,
        })
    }
}

/// Opening one drive.
struct Plan<'a> {
    what: &'a Candidate,
    format: &'static Format,
    user: Option<User>,
    /// Where its files will be (`/mnt/games`).
    folder: PathBuf,
    /// `/etc/fstab` has a line for it already, so that decides how.
    in_fstab: bool,
}

impl<'a> Plan<'a> {
    fn new(
        what: &'a Candidate,
        format: &'static Format,
        user: Option<User>,
        fstab: &str,
        root: &Path,
        runner: &mut dyn Runner,
    ) -> Plan<'a> {
        let known = folder_in_fstab(fstab, &what.part, runner);
        Plan {
            in_fstab: known.is_some(),
            folder: known.unwrap_or_else(|| free_folder(what, fstab, root)),
            what,
            format,
            user,
        }
    }

    fn preview(&self) -> String {
        format!(
            "Open this drive as it is:\n  {}\n  Its files will be in {}\n  \
             Nothing on it is erased.",
            self.what.describe(),
            self.folder.display()
        )
    }

    /// `UUID=…`, which finds the same drive whatever it's plugged into.
    fn by_number(&self) -> String {
        format!(
            "UUID={}",
            self.what.part.uuid.as_deref().unwrap_or_default()
        )
    }

    /// `nosuid,nodev`: a program or device file on the drive gets no rights
    /// here.
    fn mount_options(&self) -> String {
        let mut options = "nosuid,nodev".to_string();
        if let Some(names) = self.format.windows {
            options.push_str(&format!(",{names}"));
            if let Some(user) = &self.user {
                options.push_str(&format!(",uid={},gid={}", user.uid, user.gid));
            }
        }
        options
    }

    fn mount_cmd(&self) -> Vec<String> {
        let folder = self.folder.display().to_string();
        if self.in_fstab {
            return vec!["mount".into(), folder];
        }
        vec![
            "mount".into(),
            "-t".into(),
            self.format.linux.into(),
            "-o".into(),
            self.mount_options(),
            self.by_number(),
            folder,
        ]
    }

    /// The line that opens it at every start. `nofail`: the computer starts
    /// without the drive too. The last 0: Linux doesn't check the drive
    /// first, because OpenRC stops the start when such a check fails.
    fn fstab_line(&self) -> String {
        format!(
            "{}  {}  {}  {},nofail  0 0",
            self.by_number(),
            self.folder.display(),
            self.format.linux,
            self.mount_options()
        )
    }

    /// Makes the folder and mounts the drive there. Returns what to say.
    fn open(&self, root: &Path, runner: &mut dyn Runner) -> Result<String> {
        if runner.dry() {
            runner.run(&self.mount_cmd())?;
            return Ok(format!(
                "A try-out: nothing was opened.\n{}",
                self.how_to_keep_it()
            ));
        }
        let folder = root.join(self.folder.strip_prefix("/").unwrap_or(&self.folder));
        let is_new = !folder.exists();
        std::fs::create_dir_all(&folder).with_context(|| {
            format!(
                "Couldn't make the folder {}. The drive wasn't opened.",
                folder.display()
            )
        })?;
        let (ok, said) = runner.run_quiet(&self.mount_cmd(), &mut |_| {})?;
        if !ok {
            if is_new {
                // Only ever an empty folder: remove_dir refuses others.
                let _ = std::fs::remove_dir(&folder);
            }
            bail!(self.why_it_failed(&said));
        }
        let mut out = format!(
            "✓ {} is open. Its files are in:\n    {}",
            self.what.name,
            self.folder.display()
        );
        if let Some(note) = self.cant_write(&folder) {
            out.push_str(&format!("\n{note}"));
        }
        out.push_str(&format!(
            "\nBefore you unplug it:\n    {} umount {}\n{}",
            admin(),
            self.folder.display(),
            self.how_to_keep_it()
        ));
        Ok(out)
    }

    fn how_to_keep_it(&self) -> String {
        if self.in_fstab {
            return "It has a line in /etc/fstab already, which says when it opens.".into();
        }
        format!(
            "\nIt's open until you restart. To open it at every start, add this line at the \
             end of /etc/fstab, the list of drives Linux opens when it starts:\n\n    {}\n\n\
             To open that file: {} nano /etc/fstab",
            self.fstab_line(),
            admin()
        )
    }

    /// Says so when the person who ran bunny can't add files to the drive.
    fn cant_write(&self, folder: &Path) -> Option<String> {
        if is_read_only(folder) {
            return Some(
                "⚠ Linux opened it for reading only, so you can't change anything on it. It \
                 may have a switch against writing, or be damaged."
                    .into(),
            );
        }
        let user = self.user.as_ref()?;
        let top = std::fs::metadata(folder).ok()?;
        let yours = top.uid() == user.uid || top.mode() & 0o002 != 0;
        // Another system's drive: its top has to stay the administrator's.
        let a_system = folder.join("etc").is_dir();
        (!yours && !a_system).then(|| {
            format!(
                "Its top folder isn't yours, so you can't add files there yet. To make it \
                 yours (the files on it keep their owners):\n    {} chown {}: {}",
                admin(),
                user.name,
                self.folder.display()
            )
        })
    }

    fn why_it_failed(&self, said: &str) -> String {
        let why = if said.contains("unknown filesystem type") {
            "The Linux kernel you're running can't read its format. If you updated since the \
             computer last started, restart and run the same command again."
        } else if self.format.name == "ntfs" {
            "Windows may not have let go of it: start Windows, choose Restart (not Shut \
             down), unplug the drive once Windows has closed, and try again. If that doesn't \
             help, let Windows check the drive."
        } else {
            "Unplug it, plug it back in, and run the same command again. If that doesn't \
             help, the drive may be damaged."
        };
        format!(
            "Couldn't open {}. Nothing on it was erased.\n  {why}\n  What mount said:\n    {}",
            self.what.name,
            said.trim().replace('\n', "\n    ")
        )
    }
}

fn is_read_only(folder: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(folder.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: statvfs is plain data that the call fills in, and path ends
    // with a zero.
    let mut about: libc::statvfs = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::statvfs(path.as_ptr(), &mut about) } == 0;
    ok && about.f_flag & libc::ST_RDONLY != 0
}

/// Lines of fstab as (drive, folder), without comments.
fn fstab_entries(fstab: &str) -> impl Iterator<Item = (String, PathBuf)> + '_ {
    fstab.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        let drive = words.next().filter(|w| !w.starts_with('#'))?;
        let folder = words.next()?;
        // fstab writes a space in a name as \040.
        let name = |word: &str| word.replace("\\040", " ");
        Some((name(drive).replace('"', ""), name(folder).into()))
    })
}

/// Where fstab already puts this drive.
fn folder_in_fstab(fstab: &str, part: &Part, runner: &mut dyn Runner) -> Option<PathBuf> {
    let uuid = part.uuid.as_deref()?;
    let mut names = vec![
        format!("UUID={uuid}"),
        format!("/dev/disk/by-uuid/{uuid}"),
        part.path.clone(),
    ];
    if let Some(label) = &part.label {
        names.push(format!("LABEL={label}"));
    }
    fstab_entries(fstab)
        .filter(|(_, folder)| folder.is_absolute())
        .find(|(drive, _)| names.contains(drive) || is_partition(drive, part, runner))
        .map(|(_, folder)| folder)
}

/// Whether fstab names `part` by its place in the partition table
/// (`PARTUUID=…`). `findfs` looks up which device that is now.
fn is_partition(drive: &str, part: &Part, runner: &mut dyn Runner) -> bool {
    if !drive.starts_with("PARTUUID=") && !drive.starts_with("PARTLABEL=") {
        return false;
    }
    let found = runner.output(&["findfs".to_string(), drive.to_string()]);
    found.ok().flatten().is_some_and(|f| f.trim() == part.path)
}

/// A folder in `/mnt` named after the drive, that nothing uses yet.
fn free_folder(what: &Candidate, fstab: &str, root: &Path) -> PathBuf {
    let name = folder_name(what.part.label.as_deref().unwrap_or_default());
    let taken: Vec<PathBuf> = fstab_entries(fstab).map(|(_, folder)| folder).collect();
    (1..)
        .map(|n| match n {
            1 => Path::new("/mnt").join(&name),
            n => Path::new("/mnt").join(format!("{name}-{n}")),
        })
        .find(|folder| {
            let here = root.join(folder.strip_prefix("/").unwrap_or(folder));
            !taken.contains(folder) && is_free(&here)
        })
        .expect("there's always a higher number")
}

/// "My Passport" → "my-passport". The name comes from the drive, and ends up
/// in a path, a command and fstab: only letters, digits and dashes get in.
fn folder_name(label: &str) -> String {
    let words: Vec<String> = label
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let name: String = words.join("-").chars().take(40).collect();
    match name.trim_end_matches('-') {
        "" => "drive".to_string(),
        name => name.to_string(),
    }
}

/// Not there yet, or an empty folder with nothing mounted in it.
fn is_free(folder: &Path) -> bool {
    let Ok(about) = std::fs::symlink_metadata(folder) else {
        return true;
    };
    let above = folder.parent().and_then(|p| std::fs::metadata(p).ok());
    about.is_dir()
        && above.is_some_and(|above| above.dev() == about.dev())
        && std::fs::read_dir(folder).is_ok_and(|mut files| files.next().is_none())
}

#[cfg(test)]
mod tests;
