//! This computer's disks and what's on them, from `lsblk --json`: for
//! `bunny install` (which ones can be used) and `bunny disk` (which shows
//! them, see `disk_view.rs`).
//!
//! `bunny install` offers a disk only if nothing on it is in use: nothing mounted
//! (that includes the USB drive the installer runs from), no active swap,
//! nothing opened on top of it (an unlocked encrypted partition, LVM,
//! RAID), and no part of a btrfs that's mounted from another disk. Everything on it is listed, so the preview can say exactly what
//! will be erased.

use std::path::Path;

use anyhow::{bail, Context, Result};
use serde_json::Value;

use crate::apply::Runner;

/// The `lsblk` command `bunny install` uses, for [`parse`].
pub const LSBLK: &[&str] = &[
    "lsblk",
    "--json",
    "--bytes",
    "--output",
    "NAME,PATH,SIZE,TYPE,MODEL,TRAN,RM,RO,MOUNTPOINTS,FSTYPE,LABEL",
];

/// The one `bunny disk` uses: also how full each file system is, and which
/// kind of drive it is.
pub const LSBLK_WITH_SPACE: &[&str] = &[
    "lsblk",
    "--json",
    "--bytes",
    "--output",
    "NAME,PATH,SIZE,TYPE,MODEL,TRAN,RM,RO,MOUNTPOINTS,FSTYPE,LABEL,ROTA,UUID,FSUSED,FSAVAIL,PARTTYPENAME",
];

/// What `command` (one of the two above) prints, or what's in `file`
/// instead (for testing).
pub fn ask_lsblk(command: &[&str], file: Option<&Path>, runner: &mut dyn Runner) -> Result<String> {
    match file {
        Some(file) => std::fs::read_to_string(file)
            .with_context(|| format!("Couldn't read {}", file.display())),
        None => runner
            .output(&command.iter().map(|s| s.to_string()).collect::<Vec<_>>())?
            .context("Couldn't list the disks (lsblk failed)"),
    }
}

/// Fills in the formats and names lsblk left blank. Gentoo can build lsblk
/// without udev, and then it only knows them when root runs it: your user
/// would see a computer full of drives with nothing recognisable on them.
/// So your user asks udev, which noted them, and root asks the drive itself.
/// It only reads.
pub fn look_closer(disks: &mut [Disk], root: bool, runner: &mut dyn Runner) {
    for disk in disks {
        if disk.parts.is_empty() && disk.fstype.is_none() && disk.size > 0 {
            let found = ask_about(&disk.path, root, runner);
            (disk.fstype, disk.label, disk.uuid) = (found.fstype, found.label, found.uuid);
        }
        for part in disk.parts.iter_mut().filter(|p| p.fstype.is_none()) {
            let found = ask_about(&part.path, root, runner);
            (part.fstype, part.label, part.uuid) = (found.fstype, found.label, found.uuid);
        }
    }
}

/// The format, name and number of what's on `device`. Both tools print
/// `KEY=value` lines, udev's with other keys. One that isn't there or finds
/// nothing leaves them blank: that's shown as "can't tell", not an error.
fn ask_about(device: &str, root: bool, runner: &mut dyn Runner) -> Part {
    let (cmd, keys) = if root {
        (
            vec!["blkid", "-p", "-o", "export", device],
            ["TYPE", "LABEL", "UUID"],
        )
    } else {
        (
            vec!["udevadm", "info", "--query=property", "--name", device],
            ["ID_FS_TYPE", "ID_FS_LABEL_ENC", "ID_FS_UUID"],
        )
    };
    let cmd: Vec<String> = cmd.iter().map(|s| s.to_string()).collect();
    let said = runner.output(&cmd).ok().flatten().unwrap_or_default();
    let [fstype, label, uuid] = keys.map(|key| {
        said.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .map(unescape)
    });
    Part {
        fstype,
        label,
        uuid,
        ..Default::default()
    }
}

/// A space in a name is `\x20` from udev and `\ ` from blkid.
fn unescape(value: &str) -> String {
    let mut out = Vec::new();
    let mut rest = value.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        if byte != b'\\' {
            out.push(byte);
            continue;
        }
        let code = after
            .strip_prefix(b"x")
            .and_then(|hex| std::str::from_utf8(hex.get(..2)?).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        if let Some(code) = code {
            out.push(code);
            rest = &after[3..];
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Notes which disks are in use through another one: a btrfs over several
/// disks is mounted, and lsblk shows that on only one of them. `joined` is
/// what [`crate::joined_drives::mounted`] found.
pub fn note_joined(disks: &mut [Disk], joined: &[Vec<String>]) {
    for disk in disks {
        let names = disk.kernel_names();
        for devices in joined {
            if devices.iter().any(|d| names.contains(d)) {
                let others = devices.iter().filter(|d| !names.contains(d));
                disk.joined_with.extend(others.cloned());
            }
        }
    }
}

/// Where dracut mounts the USB drive the live system started from.
pub const LIVE_MOUNT: &str = "/run/initramfs/live";

/// Smallest disk worth installing on.
pub const MIN_SIZE: u64 = 20_000_000_000;

/// Something on a disk: a partition, or what's opened on top of one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub path: String,
    pub size: u64,
    pub kind: String,
    pub fstype: Option<String>,
    pub label: Option<String>,
    pub mounted: Vec<String>,
    /// The file system's own number: the same on every drive it spans.
    pub uuid: Option<String>,
    /// Bytes used and still free, when it's mounted.
    pub used: Option<u64>,
    pub free: Option<u64>,
    /// What the partition table says it's for (`Microsoft reserved`).
    pub purpose: Option<String>,
}

/// A whole disk.
#[derive(Debug, Clone, PartialEq)]
pub struct Disk {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub model: Option<String>,
    /// How it's connected: `nvme`, `sata`, `usb`, …
    pub transport: Option<String>,
    pub removable: bool,
    pub read_only: bool,
    /// Whether it has spinning plates (a hard drive), when asked for.
    pub rotational: Option<bool>,
    /// Its partitions, and anything opened on them, depth first.
    pub parts: Vec<Part>,
    /// Mount points directly on the disk (no partition table).
    pub mounted: Vec<String>,
    pub fstype: Option<String>,
    pub label: Option<String>,
    pub uuid: Option<String>,
    pub used: Option<u64>,
    pub free: Option<u64>,
    /// The other devices of a mounted btrfs that's partly on this disk
    /// (`sdb1`), from [`note_joined`].
    pub joined_with: Vec<String>,
}

impl Disk {
    /// The kernel's names for the disk and its partitions: `sda`, `sda1`.
    fn kernel_names(&self) -> Vec<String> {
        let parts = self.parts.iter().filter(|p| p.kind == "part");
        let names = parts.map(|p| p.path.trim_start_matches("/dev/").to_string());
        names.chain([self.name.clone()]).collect()
    }

    /// Why this disk can't be used, or `None` if it can.
    pub fn unusable(&self) -> Option<String> {
        if self.is_live_usb() {
            return Some("it's the USB drive you started from".into());
        }
        if self.read_only {
            return Some("it's read-only".into());
        }
        if self.size < MIN_SIZE {
            return Some(format!(
                "it's too small ({}; at least 20 GB)",
                size(self.size)
            ));
        }
        let mounted: Vec<&String> = self
            .mounted
            .iter()
            .chain(self.parts.iter().flat_map(|p| &p.mounted))
            .collect();
        if let Some(m) = mounted.first() {
            return Some(if m.as_str() == "[SWAP]" {
                "it's in use as swap".into()
            } else {
                format!("it's in use (mounted at {m})")
            });
        }
        if let Some(p) = self
            .parts
            .iter()
            .find(|p| p.kind != "part" && p.kind != "disk")
        {
            return Some(format!("it's in use ({} is open on it)", p.path));
        }
        if !self.joined_with.is_empty() {
            return Some(format!(
                "it's in use (one btrfs is on it and on {})",
                self.joined_with.join(", ")
            ));
        }
        None
    }

    /// Whether this is the USB drive the live system started from (dracut
    /// mounts it at `/run/initramfs/live`).
    pub fn is_live_usb(&self) -> bool {
        self.mounted
            .iter()
            .chain(self.parts.iter().flat_map(|p| &p.mounted))
            .any(|m| m == LIVE_MOUNT)
    }

    /// One line for the list of disks: `nvme0n1  512 GB  Samsung SSD 980 (NVMe)`.
    pub fn describe(&self) -> String {
        let mut out = format!("{}  {}", self.name, size(self.size));
        if let Some(model) = &self.model {
            out.push_str(&format!("  {model}"));
        }
        let how = match self.transport.as_deref() {
            Some("nvme") => Some("NVMe"),
            Some("sata") | Some("ata") => Some("SATA"),
            Some("usb") => Some("USB"),
            Some("virtio") | None if self.name.starts_with("vd") => Some("virtual disk"),
            _ => None,
        };
        if let Some(how) = how {
            out.push_str(&format!(" ({how})"));
        }
        out
    }

    /// What's on the disk now, one line each, for "this will be erased".
    pub fn contents(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(fs) = &self.fstype {
            out.push(format!("the whole disk is {fs}"));
        }
        for p in self.parts.iter().filter(|p| p.kind == "part") {
            let mut line = format!("{}  {}", p.path, size(p.size));
            match (&p.fstype, &p.label) {
                (Some(fs), Some(label)) => line.push_str(&format!("  {} \"{label}\"", fs_name(fs))),
                (Some(fs), None) => line.push_str(&format!("  {}", fs_name(fs))),
                (None, _) => line.push_str("  (no filesystem)"),
            }
            out.push(line);
        }
        if out.is_empty() {
            out.push("nothing (it's empty)".into());
        }
        out
    }
}

/// What to say when none of `disks` can be installed on. When the only disk
/// found is the USB drive the live system started from, that usually means
/// the computer's own disk isn't seen at all, so say where to look.
pub fn none_usable(disks: &[Disk]) -> String {
    let others = disks.iter().filter(|d| !d.is_live_usb()).count();
    if others == 0 {
        "There's no disk Bunny Linux can be installed on.\n  \
         The USB drive you started from is left out on purpose, and no other\n  \
         disk was found. Check that the computer's disk is fitted, and that it's\n  \
         turned on in the firmware settings (BIOS/UEFI). On many laptops an NVMe\n  \
         disk only shows up when the storage mode (\"SATA Operation\") is AHCI,\n  \
         not RAID or Intel RST. Then run lsblk to see which disks Linux finds."
            .into()
    } else {
        "There's no disk Bunny Linux can be installed on.\n  \
         Disks that are in use (mounted, or unlocked) can't be erased: unmount them first."
            .into()
    }
}

/// Filesystem types in words people know.
pub fn fs_name(fstype: &str) -> String {
    match fstype {
        "vfat" => "FAT (EFI or USB)".into(),
        "ntfs" => "NTFS (Windows)".into(),
        "BitLocker" => "BitLocker (encrypted Windows)".into(),
        "crypto_LUKS" => "encrypted (LUKS)".into(),
        "apfs" | "hfsplus" => "macOS".into(),
        "swap" => "swap".into(),
        other => other.to_string(),
    }
}

/// Sizes the way disk makers count them: `512 GB`, `1.0 TB`, `105 MB`.
pub fn size(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb < 1.0 {
        format!("{:.0} MB", bytes as f64 / 1e6)
    } else if gb >= 1000.0 {
        format!("{:.1} TB", gb / 1000.0)
    } else if gb >= 10.0 {
        format!("{gb:.0} GB")
    } else {
        format!("{gb:.1} GB")
    }
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// lsblk gives sizes as numbers, or as strings on older versions.
fn number(v: &Value, key: &str) -> u64 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

/// A number lsblk leaves empty when it doesn't know (`null`).
fn maybe_number(v: &Value, key: &str) -> Option<u64> {
    v.get(key).filter(|x| !x.is_null()).map(|_| number(v, key))
}

/// lsblk gives flags as booleans, or as "0"/"1" on older versions.
fn flag(v: &Value, key: &str) -> bool {
    match v.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.trim() == "1",
        Some(Value::Number(n)) => n.as_u64() == Some(1),
        _ => false,
    }
}

fn mountpoints(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = match v.get("mountpoints") {
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(|m| m.as_str().map(String::from))
            .collect(),
        _ => Vec::new(),
    };
    if let Some(m) = text(v, "mountpoint") {
        out.push(m);
    }
    out
}

fn collect_parts(children: Option<&Value>, out: &mut Vec<Part>) {
    for child in children.and_then(|c| c.as_array()).into_iter().flatten() {
        out.push(Part {
            path: text(child, "path")
                .unwrap_or_else(|| format!("/dev/{}", text(child, "name").unwrap_or_default())),
            size: number(child, "size"),
            kind: text(child, "type").unwrap_or_default(),
            fstype: text(child, "fstype"),
            label: text(child, "label"),
            mounted: mountpoints(child),
            uuid: text(child, "uuid"),
            used: maybe_number(child, "fsused"),
            free: maybe_number(child, "fsavail"),
            purpose: text(child, "parttypename"),
        });
        collect_parts(child.get("children"), out);
    }
}

/// The whole disks in `lsblk`'s output (not CD drives, loop devices or
/// compressed RAM).
pub fn parse(json: &str) -> Result<Vec<Disk>> {
    let v: Value = serde_json::from_str(json).context("Couldn't read lsblk's list of disks")?;
    let Some(devices) = v.get("blockdevices").and_then(|d| d.as_array()) else {
        bail!("lsblk's list of disks didn't have the expected shape");
    };
    let mut disks = Vec::new();
    for d in devices {
        let name = text(d, "name").unwrap_or_default();
        if text(d, "type").as_deref() != Some("disk") || name.starts_with("zram") {
            continue;
        }
        let mut parts = Vec::new();
        collect_parts(d.get("children"), &mut parts);
        disks.push(Disk {
            path: text(d, "path").unwrap_or_else(|| format!("/dev/{name}")),
            name,
            size: number(d, "size"),
            model: text(d, "model"),
            transport: text(d, "tran"),
            removable: flag(d, "rm"),
            read_only: flag(d, "ro"),
            rotational: d.get("rota").map(|_| flag(d, "rota")),
            parts,
            mounted: mountpoints(d),
            fstype: text(d, "fstype"),
            label: text(d, "label"),
            uuid: text(d, "uuid"),
            used: maybe_number(d, "fsused"),
            free: maybe_number(d, "fsavail"),
            joined_with: Vec::new(),
        });
    }
    Ok(disks)
}

/// The path of partition `n` on `disk`: `/dev/sda1`, `/dev/nvme0n1p1`.
pub fn partition(disk: &str, n: u32) -> String {
    if disk.ends_with(|c: char| c.is_ascii_digit()) {
        format!("{disk}p{n}")
    } else {
        format!("{disk}{n}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A laptop booted from the installer USB: an NVMe disk with Windows,
    /// a second SATA disk that's empty, the USB drive (mounted), and zram.
    const LSBLK_JSON: &str = r#"{
   "blockdevices": [
      {"name":"sda", "path":"/dev/sda", "size":500107862016, "type":"disk", "model":"CT500MX500SSD1", "tran":"sata", "rm":false, "ro":false, "mountpoints":[null], "fstype":null, "label":null},
      {"name":"sdb", "path":"/dev/sdb", "size":15376000000, "type":"disk", "model":"USB Flash Disk", "tran":"usb", "rm":true, "ro":false, "mountpoints":[null], "fstype":"iso9660", "label":"BUNNY",
         "children": [
            {"name":"sdb1", "path":"/dev/sdb1", "size":15376000000, "type":"part", "rm":true, "ro":false, "mountpoints":["/run/initramfs/live"], "fstype":"iso9660", "label":"BUNNY"}
         ]
      },
      {"name":"zram0", "path":"/dev/zram0", "size":8000000000, "type":"disk", "mountpoints":["[SWAP]"]},
      {"name":"nvme0n1", "path":"/dev/nvme0n1", "size":512110190592, "type":"disk", "model":"Samsung SSD 980 PRO 512GB", "tran":"nvme", "rm":false, "ro":false, "mountpoints":[null], "fstype":null, "label":null,
         "children": [
            {"name":"nvme0n1p1", "path":"/dev/nvme0n1p1", "size":104857600, "type":"part", "mountpoints":[null], "fstype":"vfat", "label":"SYSTEM"},
            {"name":"nvme0n1p2", "path":"/dev/nvme0n1p2", "size":16777216, "type":"part", "mountpoints":[null], "fstype":null, "label":null},
            {"name":"nvme0n1p3", "path":"/dev/nvme0n1p3", "size":511000000000, "type":"part", "mountpoints":[null], "fstype":"ntfs", "label":"Windows"}
         ]
      },
      {"name":"sr0", "path":"/dev/sr0", "size":1073741312, "type":"rom", "mountpoints":[null]}
   ]
}"#;

    #[test]
    fn lists_whole_disks_only() {
        let disks = parse(LSBLK_JSON).unwrap();
        let names: Vec<_> = disks.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["sda", "sdb", "nvme0n1"]);
    }

    #[test]
    fn says_why_a_disk_cant_be_used() {
        let disks = parse(LSBLK_JSON).unwrap();
        assert_eq!(disks[0].unusable(), None);
        assert_eq!(
            disks[1].unusable().unwrap(),
            "it's the USB drive you started from"
        );
        let mut small = disks[0].clone();
        small.size = 15_376_000_000;
        assert_eq!(
            small.unusable().unwrap(),
            "it's too small (15 GB; at least 20 GB)"
        );
        assert_eq!(disks[2].unusable(), None);

        let mut usb = disks[1].clone();
        usb.size = 64_000_000_000;
        assert_eq!(
            usb.unusable().unwrap(),
            "it's the USB drive you started from"
        );

        let mut opened = disks[0].clone();
        opened.parts.push(Part {
            path: "/dev/mapper/root".into(),
            size: 1,
            kind: "crypt".into(),
            ..Default::default()
        });
        assert_eq!(
            opened.unusable().unwrap(),
            "it's in use (/dev/mapper/root is open on it)"
        );
    }

    #[test]
    fn a_disk_in_use_through_another_one_is_refused() {
        let mut disks = parse(LSBLK_JSON).unwrap();
        // What lsblk says: both are free.
        assert_eq!(disks[0].unusable(), None);
        assert_eq!(disks[2].unusable(), None);
        let joined = ["nvme0n1p3", "sda"].map(str::to_string).to_vec();
        note_joined(&mut disks, &[joined]);
        assert_eq!(
            disks[0].unusable().unwrap(),
            "it's in use (one btrfs is on it and on nvme0n1p3)"
        );
        assert_eq!(
            disks[2].unusable().unwrap(),
            "it's in use (one btrfs is on it and on sda)"
        );
    }

    #[test]
    fn no_disk_but_the_usb_says_where_to_look() {
        let disks = parse(LSBLK_JSON).unwrap();
        assert!(disks[1].is_live_usb());
        assert!(!disks[0].is_live_usb() && !disks[2].is_live_usb());

        // Only the USB drive it started from (zram and the DVD drive aren't
        // disks to install on, so parse leaves them out).
        let only_usb: Vec<Disk> = disks.iter().filter(|d| d.is_live_usb()).cloned().collect();
        let msg = none_usable(&only_usb);
        let flat = msg.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(msg.starts_with("There's no disk Bunny Linux can be installed on."));
        assert!(
            flat.contains("The USB drive you started from is left out on purpose"),
            "{msg}"
        );
        assert!(flat.contains("no other disk was found"), "{msg}");
        assert!(flat.contains("fitted"), "{msg}");
        assert!(flat.contains("firmware"), "{msg}");
        assert!(flat.contains("NVMe") && flat.contains("RAID"), "{msg}");
        assert!(flat.contains("lsblk"), "{msg}");
        assert!(!flat.contains("unmount"), "{msg}");
        // No disks at all reads the same.
        assert_eq!(none_usable(&[]), msg);
        // Lines fit the 80-column console.
        assert!(msg.lines().all(|l| l.chars().count() <= 80), "{msg}");

        // Another disk that's there but in use: the old advice.
        let mut busy = disks[0].clone();
        busy.parts.push(Part {
            path: "/dev/sda1".into(),
            size: 1,
            kind: "part".into(),
            fstype: Some("ext4".into()),
            mounted: vec!["/mnt".into()],
            ..Default::default()
        });
        let msg = none_usable(&[busy, disks[1].clone()]);
        assert!(msg.contains("unmount them first"), "{msg}");
        assert!(!msg.contains("left out on purpose"), "{msg}");
    }

    #[test]
    fn describes_disks_and_what_is_on_them() {
        let disks = parse(LSBLK_JSON).unwrap();
        assert_eq!(
            disks[2].describe(),
            "nvme0n1  512 GB  Samsung SSD 980 PRO 512GB (NVMe)"
        );
        assert_eq!(disks[0].describe(), "sda  500 GB  CT500MX500SSD1 (SATA)");
        assert_eq!(
            disks[2].contents(),
            [
                "/dev/nvme0n1p1  105 MB  FAT (EFI or USB) \"SYSTEM\"",
                "/dev/nvme0n1p2  17 MB  (no filesystem)",
                "/dev/nvme0n1p3  511 GB  NTFS (Windows) \"Windows\"",
            ]
        );
        assert_eq!(disks[0].contents(), ["nothing (it's empty)"]);
    }

    #[test]
    fn old_lsblk_strings_still_work() {
        let json = r#"{"blockdevices":[{"name":"vda","size":"64424509440","type":"disk","rm":"0","ro":"1","mountpoint":null}]}"#;
        let disks = parse(json).unwrap();
        assert_eq!(disks[0].path, "/dev/vda");
        assert_eq!(disks[0].size, 64_424_509_440);
        assert!(disks[0].read_only);
        assert_eq!(disks[0].describe(), "vda  64 GB (virtual disk)");
    }

    #[test]
    fn fills_in_what_lsblk_left_blank() {
        /// Knows one ext4 drive, called "Été games".
        struct Tools(Vec<String>);
        impl Runner for Tools {
            fn run(&mut self, cmd: &[String]) -> Result<bool> {
                panic!("ran {cmd:?}");
            }
            fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
                self.0.push(cmd.join(" "));
                let said = match cmd[0].as_str() {
                    "blkid" => "LABEL=Été\\ games\nUUID=u\nTYPE=ext4\n",
                    _ => {
                        "ID_FS_LABEL=_t__games\nID_FS_LABEL_ENC=\\xc3\\x89t\\xc3\\xa9\\x20games\n\
                          ID_FS_UUID=u\nID_FS_TYPE=ext4\n"
                    }
                };
                Ok((cmd.last().unwrap() == "/dev/sda").then(|| said.to_string()))
            }
        }
        for (root, command) in [
            (true, "blkid -p -o export"),
            (false, "udevadm info --query=property --name"),
        ] {
            let mut disks = parse(LSBLK_JSON).unwrap();
            let mut tools = Tools(Vec::new());
            look_closer(&mut disks, root, &mut tools);
            // Only about what lsblk had no format for.
            assert_eq!(
                tools.0,
                [
                    format!("{command} /dev/sda"),
                    format!("{command} /dev/nvme0n1p2")
                ]
            );
            assert_eq!(disks[0].fstype.as_deref(), Some("ext4"));
            assert_eq!(disks[0].label.as_deref(), Some("Été games"));
            assert_eq!(disks[0].uuid.as_deref(), Some("u"));
            assert_eq!(disks[2].parts[1].fstype, None);
            assert_eq!(disks[2].parts[2].label.as_deref(), Some("Windows"));
        }
    }

    #[test]
    fn a_name_that_ends_halfway_is_no_problem() {
        assert_eq!(unescape("a\\x2"), "ax2");
        assert_eq!(unescape("a\\"), "a");
        assert_eq!(unescape("a\\x5cb"), "a\\b");
    }

    #[test]
    fn names_partitions() {
        assert_eq!(partition("/dev/sda", 1), "/dev/sda1");
        assert_eq!(partition("/dev/vda", 2), "/dev/vda2");
        assert_eq!(partition("/dev/nvme0n1", 2), "/dev/nvme0n1p2");
        assert_eq!(partition("/dev/mmcblk0", 1), "/dev/mmcblk0p1");
    }

    #[test]
    fn sizes_read_like_the_box_says() {
        assert_eq!(size(512_110_190_592), "512 GB");
        assert_eq!(size(2_000_398_934_016), "2.0 TB");
        assert_eq!(size(2_147_483_648), "2.1 GB");
    }
}
