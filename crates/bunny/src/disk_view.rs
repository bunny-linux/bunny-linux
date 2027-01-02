//! What `bunny disk` prints: each drive as one long bar, with plain names
//! for what's on it. It only reads what [`crate::disks`] found.
//!
//! A drive is cut into [`Piece`]s: one per partition, together with whatever
//! is opened on it (an unlocked encrypted partition, LVM, RAID), because to
//! a person those are one thing.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;

use crate::commands::is_root;
use crate::disks::{self, fs_name, size, Disk, Part};
use crate::progress::{say, wrap, MESSAGE_WIDTH};
use crate::words::count;
use crate::{apply, security, wifi};

/// How many characters wide a drive's bar is.
const BAR: usize = 60;

/// Partitions smaller than this aren't shown (an old-style "extended"
/// partition is 1 KB, and holds nothing itself).
pub(crate) const TOO_SMALL: u64 = 1_000_000;

/// Space outside every partition is only shown from this size: a little is
/// always left over.
const WORTH_SAYING: u64 = 1_000_000_000;

/// Free space, and space in no partition, in the bar.
const FREE: char = '░';
const NO_PARTITION: char = '·';

/// `bunny disk`. `lsblk` is a file to read instead of asking lsblk.
pub fn command(devices: bool, lsblk: Option<&Path>) -> anyhow::Result<ExitCode> {
    let mut disks = disks::ask_lsblk(disks::LSBLK_WITH_SPACE, lsblk, &mut apply::SystemRunner)
        .and_then(|json| disks::parse(&json))
        .context(
            "Couldn't see this computer's drives. Nothing was changed.\n  \
             bunny asks the program lsblk for them. To see what's wrong with it, run: lsblk",
        )?;
    // A made-up computer (`--lsblk`) has no drives to look at.
    if lsblk.is_none() {
        disks::look_closer(&mut disks, is_root(), &mut apply::SystemRunner);
    }
    let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let view = View {
        system: system_name(&os_release),
        devices,
        console: wifi::on_console(),
        root: is_root(),
    };
    print!("{}", view.render(&disks));
    Ok(ExitCode::SUCCESS)
}

/// How to show the drives.
pub struct View {
    /// What the running system calls itself ("Bunny Linux").
    pub system: String,
    /// Also show device names, formats and folders.
    pub devices: bool,
    /// The plain Linux console, whose fonts have fewer block characters.
    pub console: bool,
    /// Running as root, so bunny could read the drives themselves.
    pub root: bool,
}

/// One stretch of a drive.
struct Piece<'a> {
    /// The partition (or the whole drive), then what's opened on it.
    parts: Vec<&'a Part>,
    /// It's a btrfs that spans several drives and is in use.
    shared: bool,
}

/// `NAME=` from `/etc/os-release`.
pub fn system_name(os_release: &str) -> String {
    os_release
        .lines()
        .find_map(|line| line.strip_prefix("NAME="))
        .map(|name| clean(name.trim_matches(['"', '\''])))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Your system".into())
}

/// Names come from the drives themselves, and anyone can name a USB stick:
/// no control characters (they could redraw the terminal), and not too long.
pub(crate) fn clean(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    if name.chars().count() <= 40 {
        return name;
    }
    let start: String = name.chars().take(39).collect();
    format!("{start}…")
}

impl View {
    pub fn render(&self, disks: &[Disk]) -> String {
        // An empty card reader is a drive of 0 bytes.
        let mut disks: Vec<&Disk> = disks.iter().filter(|d| d.size > 0).collect();
        if disks.is_empty() {
            return "bunny found no drives in this computer.\n".into();
        }
        disks.sort_by_key(|d| !holds_the_system(d)); // the system's drive first

        let whole: Vec<Part> = disks.iter().map(|d| whole_drive(d)).collect();
        let all_parts: Vec<&Part> = whole
            .iter()
            .chain(disks.iter().flat_map(|d| &d.parts))
            .collect();
        let several = btrfs_on_several_drives(&all_parts);
        let mut out = format!(
            "{} in this computer:\n",
            count(disks.len(), "drive", "drives")
        );
        let mut something_unknown = false;
        for (disk, whole) in disks.iter().zip(&whole) {
            let pieces = pieces(disk, whole, &several);
            something_unknown |= pieces.is_empty() || pieces.iter().any(Piece::is_unknown);
            out.push('\n');
            out.push_str(&self.drive(disk, &pieces));
        }
        out.push_str("\nThis only looks: nothing was changed.\n");
        if something_unknown && !self.root {
            out.push_str(&format!(
                "To let bunny look closer at what it can't tell: {} bunny disk\n",
                security::admin()
            ));
        }
        let all: Vec<Disk> = disks.into_iter().cloned().collect();
        if crate::disk_use::any_to_open(&all) {
            out.push_str("To open a drive that has files on it already: bunny disk --use\n");
        }
        if !self.devices {
            out.push_str("To see device names too: bunny disk --devices\n");
        }
        out
    }

    fn drive(&self, disk: &Disk, pieces: &[Piece]) -> String {
        let model = disk.model.as_deref().map(clean);
        let title = self.title(disk, pieces);
        let mut about = vec![kind(disk).to_string(), size(disk.size)];
        about.extend(model.filter(|m| *m != title));
        if self.devices {
            about.push(clean(&disk.path));
        }
        let mut out = format!("{title}  ({})\n", about.join(", "));
        out.push_str(&say(&format!("  {}\n", self.sentence(disk, pieces))));
        if pieces.is_empty() {
            return out;
        }

        let outside = disk
            .size
            .saturating_sub(pieces.iter().map(Piece::size).sum());
        let outside = Some(outside).filter(|bytes| *bytes >= WORTH_SAYING);
        out.push_str(&format!("\n  {}\n", self.bar(pieces, outside)));

        out.push_str(&self.list(pieces, outside));
        out
    }

    /// The list under the bar: what each character stands for, and how much.
    fn list(&self, pieces: &[Piece], outside: Option<u64>) -> String {
        let mut rows: Vec<(char, String, String)> = pieces
            .iter()
            .enumerate()
            .map(|(i, p)| (self.mark(i), self.name(p), p.space()))
            .collect();
        let free: Vec<u64> = pieces.iter().filter_map(Piece::free).collect();
        if !free.is_empty() {
            rows.push((FREE, "Free".into(), size(free.iter().sum())));
        }
        if let Some(bytes) = outside {
            rows.push((NO_PARTITION, "Not set up yet".into(), size(bytes)));
        }
        let width = rows.iter().map(|r| r.1.chars().count()).max().unwrap_or(0);
        let mut out = String::new();
        for (i, (mark, name, space)) in rows.iter().enumerate() {
            out.push_str(&format!("  {mark} {name:width$}  {space}\n"));
            if let Some(piece) = pieces.get(i).filter(|_| self.devices) {
                out.push_str(&wrap(&piece.device(), "      ", "        ", MESSAGE_WIDTH));
                out.push('\n');
            }
        }
        out
    }

    /// The drive's name: what it's for if bunny can tell, otherwise what's
    /// biggest on it, otherwise what the maker calls it.
    fn title(&self, disk: &Disk, pieces: &[Piece]) -> String {
        if disk.is_live_usb() {
            return "The USB drive you started from".into();
        }
        if holds_the_system(disk) {
            return "This computer".into();
        }
        pieces
            .iter()
            .max_by_key(|p| p.size())
            .and_then(Piece::label)
            .or_else(|| disk.model.as_deref().map(clean))
            .unwrap_or_else(|| "A drive without a name".into())
    }

    /// One plain sentence about the drive.
    fn sentence(&self, disk: &Disk, pieces: &[Piece]) -> String {
        if disk.is_live_usb() {
            return "The system you're using now runs from it.".into();
        }
        if holds_the_system(disk) {
            return format!("{} runs from it.", self.system);
        }
        if pieces.is_empty() {
            return "Nothing on it that Linux recognises. It may be new.".into();
        }
        let folders: Vec<String> = pieces.iter().flat_map(Piece::folders).collect();
        if !folders.is_empty() {
            let shown = folders.iter().take(3).cloned().collect::<Vec<_>>();
            let more = if folders.len() > 3 { " and more" } else { "" };
            return format!("In use: its files are at {}{more}.", shown.join(", "));
        }
        if pieces.iter().any(|p| p.shared) {
            return "In use, together with another drive.".into();
        }
        if pieces.iter().any(|p| p.is_swap_in_use()) {
            return "In use as swap (room for what doesn't fit in memory).".into();
        }
        if pieces.iter().any(|p| p.parts.len() > 1) {
            return "In use: something on it is unlocked, or it's part of a set of drives.".into();
        }
        if pieces.iter().all(Piece::is_locked) {
            return "Locked: it opens with its password.".into();
        }
        if pieces.iter().all(Piece::is_a_mystery) {
            return "bunny can't tell what's on it. It isn't empty: it may be part of a set of \
                    drives, or in a format Linux doesn't know."
                .into();
        }
        "Not mounted (opened) now, so bunny can't see how full it is.".into()
    }

    /// What a piece is, in plain words.
    fn name(&self, piece: &Piece) -> String {
        let at = |folder: &str| piece.mounts().any(|m| m == folder);
        let name = if at("/") && at("/home") {
            format!("{} and your files", self.system)
        } else if at("/") {
            self.system.clone()
        } else if at("/home") {
            "Your files".into()
        } else if at("/boot") || at("/boot/efi") || at("/efi") {
            "Start-up files".into()
        } else if piece.is_swap_in_use() {
            "Swap".into()
        } else if let Some(label) = piece.label() {
            label
        } else if let Some(folder) = piece.folders().first() {
            folder.clone()
        } else {
            match piece.format() {
                _ if piece.is_locked() => return "Locked (encrypted)".into(),
                Some(format) if part_of_a_set(format) => "Part of a set of drives".into(),
                Some(format) => clean(&fs_name(format)),
                None => piece.purpose().unwrap_or("Unknown").into(),
            }
        };
        if piece.parts.iter().any(|p| p.kind == "crypt") {
            format!("{name}, encrypted")
        } else {
            name
        }
    }

    /// Which character piece number `i` has in the bar and in the list.
    /// Neighbours always differ, so it reads without colours.
    fn mark(&self, i: usize) -> char {
        let marks = if self.console {
            // In every console font (see `wifi::console_bars`).
            ['█', '#', '=']
        } else {
            ['█', '▓', '▒']
        };
        marks[i % marks.len()]
    }

    fn bar(&self, pieces: &[Piece], outside: Option<u64>) -> String {
        let mut stretches: Vec<(char, u64)> = Vec::new();
        for (i, piece) in pieces.iter().enumerate() {
            let free = piece.free().unwrap_or(0).min(piece.size());
            stretches.push((self.mark(i), piece.size() - free));
            stretches.push((FREE, free));
        }
        stretches.push((NO_PARTITION, outside.unwrap_or(0)));
        stretches.retain(|(_, bytes)| *bytes > 0);
        let widths = widths(&stretches.iter().map(|s| s.1).collect::<Vec<_>>());
        stretches
            .iter()
            .zip(widths)
            .map(|((mark, _), width)| mark.to_string().repeat(width))
            .collect()
    }
}

/// How many of the bar's [`BAR`] characters each size gets: its share, but
/// at least one, so nothing on the drive is invisible. The biggest gives or
/// takes what rounding leaves.
fn widths(sizes: &[u64]) -> Vec<usize> {
    let total: u64 = sizes.iter().sum();
    let mut widths: Vec<usize> = sizes
        .iter()
        .map(|s| ((*s as f64 / total as f64 * BAR as f64).round() as usize).max(1))
        .collect();
    let mut sum: usize = widths.iter().sum();
    while sum != BAR {
        let Some(biggest) = widths.iter_mut().max() else {
            break;
        };
        if sum < BAR {
            *biggest += BAR - sum;
        } else if *biggest > 1 {
            *biggest -= 1;
        } else {
            break; // more pieces than characters
        }
        sum = widths.iter().sum();
    }
    widths
}

/// The drive itself as a [`Part`], for one with no partitions.
pub(crate) fn whole_drive(disk: &Disk) -> Part {
    Part {
        path: disk.path.clone(),
        size: disk.size,
        kind: "disk".into(),
        fstype: disk.fstype.clone(),
        label: disk.label.clone(),
        mounted: disk.mounted.clone(),
        uuid: disk.uuid.clone(),
        used: disk.used,
        free: disk.free,
        purpose: None,
    }
}

/// A drive cut into pieces. Empty when there's nothing on it.
fn pieces<'a>(disk: &'a Disk, whole: &'a Part, several: &BTreeSet<&str>) -> Vec<Piece<'a>> {
    let mut groups: Vec<Vec<&Part>> = Vec::new();
    // No partitions: a file system, or something opened, right on the drive.
    if disk.parts.first().is_none_or(|p| p.kind != "part") {
        groups.push(vec![whole]);
    }
    for part in &disk.parts {
        match groups.last_mut() {
            // What's opened on a partition comes right after it.
            Some(group) if part.kind != "part" => group.push(part),
            _ => groups.push(vec![part]),
        }
    }
    groups
        .into_iter()
        .filter(|group| group[0].size >= TOO_SMALL)
        .filter(|group| {
            let first = group[0];
            first.kind == "part"
                || first.fstype.is_some()
                || !first.mounted.is_empty()
                || group.len() > 1
        })
        .map(|parts| Piece {
            shared: parts
                .iter()
                .any(|p| p.uuid.as_deref().is_some_and(|u| several.contains(u))),
            parts,
        })
        .collect()
}

/// The numbers of btrfs file systems that are in use and on more than one
/// drive. lsblk shows such a file system as mounted on only one of them.
fn btrfs_on_several_drives<'a>(parts: &[&'a Part]) -> BTreeSet<&'a str> {
    let btrfs = |p: &&&'a Part| p.fstype.as_deref() == Some("btrfs");
    parts
        .iter()
        .filter(btrfs)
        .filter(|p| !p.mounted.is_empty())
        .filter_map(|p| p.uuid.as_deref())
        .filter(|uuid| {
            let same = |p: &&&Part| p.uuid.as_deref() == Some(uuid);
            parts.iter().filter(same).count() > 1
        })
        .collect()
}

impl Piece<'_> {
    fn size(&self) -> u64 {
        self.parts[0].size
    }

    fn used(&self) -> Option<u64> {
        self.used_and_free().map(|(used, _)| used)
    }

    fn free(&self) -> Option<u64> {
        self.used_and_free().map(|(_, free)| free)
    }

    /// Bytes used and free. LVM can hold several file systems in one piece,
    /// so they're added up; if one isn't mounted nobody knows how full it
    /// is, and then the piece only shows its size. The same goes for one
    /// spread over several drives: its numbers are for all of them.
    fn used_and_free(&self) -> Option<(u64, u64)> {
        let (mut used, mut free) = (0, 0);
        for part in self.parts.iter().filter(|p| !p.is_only_a_container()) {
            if part.mounted.iter().any(|m| m == "[SWAP]") {
                used += part.size;
            } else {
                used += part.used?;
                free += part.free?;
            }
        }
        // A little over is only rounding (a small read-only image).
        let fits = used + free <= self.size() + self.size() / 20;
        let known = used + free > 0 && fits;
        (known && !self.shared).then_some((used, free))
    }

    /// "120 GB used", or its whole size when nobody can tell.
    fn space(&self) -> String {
        match self.used() {
            Some(used) => format!("{} used", size(used)),
            None => size(self.size()),
        }
    }

    fn mounts(&self) -> impl Iterator<Item = &str> {
        self.parts
            .iter()
            .flat_map(|p| p.mounted.iter().map(String::as_str))
    }

    /// The folders it's mounted at (swap isn't one).
    fn folders(&self) -> Vec<String> {
        self.mounts()
            .filter(|m| m.starts_with('/'))
            .map(clean)
            .collect()
    }

    fn is_swap_in_use(&self) -> bool {
        self.mounts().any(|m| m == "[SWAP]")
    }

    /// The name somebody gave it, the innermost one.
    fn label(&self) -> Option<String> {
        self.parts
            .iter()
            .rev()
            .find_map(|p| p.label.as_deref())
            .map(clean)
            .filter(|label| !label.trim().is_empty())
    }

    /// The innermost format.
    fn format(&self) -> Option<&str> {
        self.parts.iter().rev().find_map(|p| p.fstype.as_deref())
    }

    fn is_locked(&self) -> bool {
        self.parts.len() == 1 && self.format() == Some("crypto_LUKS")
    }

    /// No format, and the partition table doesn't say what it's for either.
    fn is_unknown(&self) -> bool {
        self.format().is_none() && self.purpose().is_none()
    }

    /// Plain words for small partitions that never hold files.
    fn purpose(&self) -> Option<&'static str> {
        match self.parts[0].purpose.as_deref() {
            Some("Microsoft reserved") => Some("Kept free by Windows"),
            Some("BIOS boot") => Some("Start-up files"),
            _ => None,
        }
    }

    fn is_a_mystery(&self) -> bool {
        self.format().is_none_or(part_of_a_set)
    }

    /// For `--devices`: `/dev/sda1, ext4, at /mnt/games`.
    fn device(&self) -> String {
        let mut out = clean(&self.parts[0].path);
        if let Some(format) = self.format() {
            out.push_str(&format!(", {}", clean(format)));
        }
        let folders = self.folders();
        if !folders.is_empty() {
            out.push_str(&format!(", at {}", folders.join(", ")));
        }
        out
    }
}

impl Part {
    /// It only holds what's opened on it (encryption, LVM, RAID).
    fn is_only_a_container(&self) -> bool {
        self.fstype
            .as_deref()
            .is_some_and(|f| f == "crypto_LUKS" || part_of_a_set(f))
    }
}

/// Whether a format means "one drive of several", so the files can't be
/// read from this one alone.
pub(crate) fn part_of_a_set(format: &str) -> bool {
    format.ends_with("_member") || format == "bcache"
}

/// Whether the running system is on this disk.
pub(crate) fn holds_the_system(disk: &Disk) -> bool {
    disk.mounted
        .iter()
        .chain(disk.parts.iter().flat_map(|p| &p.mounted))
        .any(|m| m == "/")
}

pub(crate) fn kind(disk: &Disk) -> &'static str {
    match disk.transport.as_deref() {
        Some("usb") => "USB drive",
        _ if disk.name.starts_with("vd") => "virtual disk",
        _ if disk.name.starts_with("mmcblk") => "memory card",
        _ if disk.rotational == Some(true) => "hard drive",
        _ if disk.rotational == Some(false) => "SSD",
        _ => "drive",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disks::parse;

    /// What lsblk says about a computer with a Bunny install (encrypted), a
    /// drive with games, a new one, a stick with a nasty name, one half of a
    /// RAID, a locked drive and an empty card reader.
    const LSBLK: &str = r#"{"blockdevices": [
  {"name":"sda","path":"/dev/sda","size":4000787030016,"type":"disk","model":"WDC WD40EZRZ-00G","tran":"sata","rota":true,"mountpoints":[null],"children":[
     {"name":"sda1","path":"/dev/sda1","size":4000785104896,"type":"part","fstype":"ext4","label":"Games","uuid":"g","mountpoints":["/mnt/games"],"fsused":1200000000000,"fsavail":2700000000000}]},
  {"name":"nvme0n1","path":"/dev/nvme0n1","size":1000204886016,"type":"disk","model":"Samsung SSD 990 PRO 1TB","tran":"nvme","rota":false,"mountpoints":[null],"children":[
     {"name":"nvme0n1p1","path":"/dev/nvme0n1p1","size":2147483648,"type":"part","fstype":"vfat","label":"BOOT","uuid":"e","mountpoints":["/boot"],"fsused":300000000,"fsavail":1847000000},
     {"name":"nvme0n1p2","path":"/dev/nvme0n1p2","size":500000000000,"type":"part","fstype":"crypto_LUKS","uuid":"l","mountpoints":[null],"children":[
        {"name":"root","path":"/dev/mapper/root","size":499980000000,"type":"crypt","fstype":"btrfs","label":"bunny","uuid":"b","mountpoints":["/home","/","/var/log"],"fsused":250000000000,"fsavail":248000000000}]}]},
  {"name":"sdb","path":"/dev/sdb","size":2000398934016,"type":"disk","model":"CT2000MX500SSD1","tran":"sata","rota":false,"mountpoints":[null]},
  {"name":"sdc","path":"/dev/sdc","size":64000000000,"type":"disk","tran":"usb","rota":true,"mountpoints":[null],"fstype":"exfat","label":"Pho\u001b[2Jtos","uuid":"p"},
  {"name":"sdd","path":"/dev/sdd","size":500000000000,"type":"disk","model":"Old disk","tran":"sata","rota":true,"mountpoints":[null],"fstype":"linux_raid_member","uuid":"r"},
  {"name":"sde","path":"/dev/sde","size":500000000000,"type":"disk","model":"Secret","tran":"sata","rota":true,"mountpoints":[null],"fstype":"crypto_LUKS","uuid":"s"},
  {"name":"sdf","path":"/dev/sdf","size":0,"type":"disk","model":"Card Reader","tran":"usb","mountpoints":[null]}
]}"#;

    fn view() -> View {
        View {
            system: "Bunny Linux".into(),
            devices: false,
            console: false,
            root: true,
        }
    }

    /// The part of the output about the drive called `title`.
    fn drive(out: &str, title: &str) -> String {
        out.split("\n\n")
            .skip_while(|block| !block.starts_with(title))
            .take(2)
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    #[test]
    fn the_system_s_drive_comes_first_in_plain_words() {
        let out = view().render(&parse(LSBLK).unwrap());
        let expected = "\
6 drives in this computer:

This computer  (SSD, 1.0 TB, Samsung SSD 990 PRO 1TB)
  Bunny Linux runs from it.

  █░▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░░░░░░░··············&
  █ Start-up files                         300 MB used
  ▓ Bunny Linux and your files, encrypted  250 GB used
  ░ Free                                   250 GB
  · Not set up yet                         498 GB
";
        let (start, end) = expected.split_once('&').unwrap();
        let shown_bar = out.lines().nth(5).unwrap();
        assert_eq!(shown_bar.trim_start().chars().count(), BAR, "{out}");
        assert!(out.starts_with(&start[..start.find('█').unwrap()]), "{out}");
        assert!(out.contains(end), "{out}");
        assert!(!out.contains("/dev/"), "device names only if asked: {out}");
    }

    #[test]
    fn says_what_each_drive_is_for_and_how_full() {
        let out = view().render(&parse(LSBLK).unwrap());
        let games = drive(&out, "Games");
        assert!(
            games.starts_with("Games  (hard drive, 4.0 TB, WDC WD40EZRZ-00G)\n  In use: its files are at /mnt/games."),
            "{out}"
        );
        assert!(
            games.contains("█ Games  1.2 TB used\n  ░ Free   2.7 TB"),
            "{games}"
        );
        let new = drive(&out, "CT2000MX500SSD1");
        assert!(
            new.contains("(SSD, 2.0 TB)\n  Nothing on it that Linux recognises."),
            "{new}"
        );
        assert!(
            !out.contains("Card Reader"),
            "an empty slot isn't a drive: {out}"
        );
    }

    #[test]
    fn a_drive_it_cant_read_is_never_called_empty() {
        let out = view().render(&parse(LSBLK).unwrap());
        for (title, says) in [
            ("Old disk", "It isn't empty"),
            ("Secret", "Locked: it opens with its password."),
        ] {
            let shown = drive(&out, title);
            assert!(shown.contains(says), "{shown}");
            assert!(!shown.contains("It may be new"), "{shown}");
        }
        assert!(out.contains("█ Part of a set of drives  500 GB"), "{out}");
        assert!(out.contains("█ Locked (encrypted)  500 GB"), "{out}");
    }

    #[test]
    fn a_name_on_a_stick_cant_redraw_the_terminal() {
        let out = view().render(&parse(LSBLK).unwrap());
        assert!(!out.contains('\u{1b}'), "{out:?}");
        assert!(out.contains("Pho[2Jtos  (USB drive, 64 GB)"), "{out}");
        assert!(
            drive(&out, "Pho").contains("Not mounted (opened) now"),
            "{out}"
        );
        assert_eq!(clean(&"x".repeat(60)).chars().count(), 40);
    }

    #[test]
    fn device_names_when_asked() {
        let out = View {
            devices: true,
            ..view()
        }
        .render(&parse(LSBLK).unwrap());
        assert!(
            out.contains("Samsung SSD 990 PRO 1TB, /dev/nvme0n1)"),
            "{out}"
        );
        assert!(
            out.contains("      /dev/nvme0n1p2, btrfs, at /home, /, /var/log\n"),
            "{out}"
        );
        assert!(!out.contains("--devices"), "{out}");
    }

    #[test]
    fn the_plain_console_only_gets_characters_its_font_has() {
        let out = View {
            console: true,
            ..view()
        }
        .render(&parse(LSBLK).unwrap());
        assert!(!out.contains(['▓', '▒']), "{out}");
        assert!(out.contains("# Bunny Linux and your files"), "{out}");
    }

    #[test]
    fn a_btrfs_over_two_drives_is_in_use_on_both() {
        let json = r#"{"blockdevices": [
  {"name":"sda","size":1000000000000,"type":"disk","model":"One","fstype":"btrfs","uuid":"x","mountpoints":["/mnt/big"],"fsused":900000000000,"fsavail":1000000000000},
  {"name":"sdb","size":1000000000000,"type":"disk","model":"Two","fstype":"btrfs","uuid":"x","mountpoints":[null]}]}"#;
        let out = view().render(&parse(json).unwrap());
        let two = drive(&out, "Two");
        assert!(
            two.contains("In use, together with another drive."),
            "{out}"
        );
        // The numbers are for both drives together, so neither shows them.
        assert!(!out.contains("used\n") && !out.contains("Free"), "{out}");
    }

    #[test]
    fn everything_on_lvm_counts() {
        // The morning review's drive: / and /home on one LVM partition.
        let home = r#","mountpoints":["/home"],"fsused":850000000000,"fsavail":3000000000"#;
        let json = |home: &str| {
            format!(
                r#"{{"blockdevices": [{{"name":"sda","size":1000000000000,"type":"disk","rota":false,"children":[
  {{"name":"sda1","size":1000000000000,"type":"part","fstype":"LVM2_member","children":[
    {{"name":"vg-root","size":100000000000,"type":"lvm","fstype":"ext4","uuid":"r","mountpoints":["/"],"fsused":50000000000,"fsavail":45000000000}},
    {{"name":"vg-home","size":899000000000,"type":"lvm","fstype":"ext4","uuid":"h"{home}}}]}}]}}]}}"#
            )
        };
        let out = view().render(&parse(&json(home)).unwrap());
        assert!(
            out.contains("Bunny Linux and your files  900 GB used"),
            "{out}"
        );
        assert!(out.contains("Free                        48 GB"), "{out}");
        // One of them isn't mounted: nobody can tell, so only the size.
        let out = view().render(&parse(&json("")).unwrap());
        assert!(out.contains("█ Bunny Linux  1.0 TB\n"), "{out}");
        assert!(!out.contains("used"), "{out}");
    }

    #[test]
    fn says_how_to_let_it_look_closer_only_when_that_can_help() {
        let hint = "look closer";
        let as_you = View {
            root: false,
            ..view()
        };
        let disks = parse(LSBLK).unwrap();
        assert!(as_you.render(&disks).contains(hint));
        assert!(!view().render(&disks).contains(hint));
        // Windows' reserved partition never has a format: that's no mystery.
        let windows = r#"{"blockdevices": [{"name":"sda","size":500000000000,"type":"disk","children":[
  {"name":"sda1","size":16777216,"type":"part","parttypename":"Microsoft reserved"},
  {"name":"sda2","size":499000000000,"type":"part","fstype":"ntfs"}]}]}"#;
        let out = as_you.render(&parse(windows).unwrap());
        assert!(out.contains("Kept free by Windows"), "{out}");
        assert!(!out.contains(hint), "{out}");
    }

    #[test]
    fn every_line_fits_the_console() {
        for devices in [false, true] {
            let out = View { devices, ..view() }.render(&parse(LSBLK).unwrap());
            assert!(out.lines().all(|l| l.chars().count() <= 80), "{out}");
        }
    }

    #[test]
    fn nothing_on_a_drive_is_invisible_and_the_bar_stays_as_long() {
        assert_eq!(widths(&[1, 1_000_000, 1]), [1, BAR - 2, 1]);
        assert_eq!(widths(&[1, 1, 1]).iter().sum::<usize>(), BAR);
        assert_eq!(widths(&[5]), [BAR]);
        // More pieces than characters: one each, and it ends.
        assert_eq!(widths(&[1; BAR + 5]).len(), BAR + 5);
    }

    #[test]
    fn the_system_s_name() {
        assert_eq!(
            system_name("ID=bunny\nNAME=\"Bunny Linux\"\n"),
            "Bunny Linux"
        );
        assert_eq!(system_name("NAME=Gentoo"), "Gentoo");
        assert_eq!(system_name(""), "Your system");
    }

    #[test]
    fn no_drives_at_all() {
        let out = view().render(&[]);
        assert_eq!(out, "bunny found no drives in this computer.\n");
    }
}
