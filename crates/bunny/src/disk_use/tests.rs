use super::*;
use crate::disks::parse;

/// The system on nvme0n1 (next to a Windows), a drive with games, a camera
/// card, two that are copies of each other, a locked one, a new one, one
/// half of a RAID, and a drive that's open already.
const LSBLK: &str = r#"{"blockdevices": [
  {"name":"nvme0n1","size":1000000000000,"type":"disk","children":[
     {"name":"nvme0n1p1","size":500000000000,"type":"part","fstype":"btrfs","uuid":"aaaaaaaa-0000","mountpoints":["/","/home"]},
     {"name":"nvme0n1p2","size":499000000000,"type":"part","fstype":"ntfs","label":"Windows","uuid":"01D0000000000000"}]},
  {"name":"sda","size":4000000000000,"type":"disk","model":"WDC WD40EZRZ","rota":true,"children":[
     {"name":"sda1","size":200000000,"type":"part","fstype":"vfat","uuid":"E0F1-0000","parttypename":"EFI System"},
     {"name":"sda2","size":3999000000000,"type":"part","fstype":"ext4","label":"My Games!","uuid":"0f3a1c52-8d1e"}]},
  {"name":"sdb","size":64000000000,"type":"disk","tran":"usb","fstype":"exfat","label":"Photos","uuid":"AB12-CD34"},
  {"name":"sdc","size":100000000000,"type":"disk","model":"Copy","fstype":"btrfs","label":"Twin","uuid":"bbbbbbbb-1111"},
  {"name":"sdd","size":100000000000,"type":"disk","model":"Copy","fstype":"btrfs","label":"Twin","uuid":"bbbbbbbb-1111"},
  {"name":"sde","size":100000000000,"type":"disk","model":"Secret","fstype":"crypto_LUKS","uuid":"cccccccc-2222"},
  {"name":"sdf","size":100000000000,"type":"disk","model":"Brand new"},
  {"name":"sdg","size":100000000000,"type":"disk","model":"Half","fstype":"linux_raid_member","uuid":"dddddddd-3333"},
  {"name":"sdh","size":100000000000,"type":"disk","model":"Opened","children":[
     {"name":"sdh1","size":99000000000,"type":"part","fstype":"ext4","label":"Music","uuid":"eeeeeeee-4444","mountpoints":["/mnt/music"]}]},
  {"name":"sdi","size":100000000000,"type":"disk","model":"Unlocked","fstype":"crypto_LUKS","uuid":"ffffffff-5555","children":[
     {"name":"safe","path":"/dev/mapper/safe","size":99000000000,"type":"crypt","fstype":"ext4","uuid":"99999999-6666"}]}
]}"#;

fn all() -> Vec<Candidate> {
    candidates(&parse(LSBLK).unwrap())
}

fn you() -> Option<User> {
    Some(User {
        name: "you".into(),
        uid: 1000,
        gid: 1000,
    })
}

/// Knows one partition by its number: My Games.
struct Findfs;

impl Runner for Findfs {
    fn run(&mut self, _cmd: &[String]) -> Result<bool> {
        unreachable!("findfs only looks")
    }
    fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
        assert_eq!(cmd[0], "findfs");
        Ok((cmd[1] == "PARTUUID=1234-02").then(|| "/dev/sda2\n".to_string()))
    }
}

fn plan_for<'a>(all: &'a [Candidate], drive: &str, fstab: &str, root: &Path) -> Plan<'a> {
    let (what, format) = named(all, drive).unwrap();
    Plan::new(what, format, you(), fstab, root, &mut Findfs)
}

#[test]
fn only_drives_with_readable_files_that_nothing_uses_can_be_opened() {
    let all = all();
    let ready: Vec<&str> = all
        .iter()
        .filter(|c| c.ready().is_ok())
        .map(|c| c.part.path.as_str())
        .collect();
    assert_eq!(ready, ["/dev/sda2", "/dev/sdb"]);
}

#[test]
fn a_drive_that_cant_be_opened_says_why() {
    let all = all();
    for (drive, why) in [
        ("Windows", "the drive your system runs from"),
        ("sda1", "start-up files"),
        ("sdc", "can't tell it apart from another drive"),
        ("sde", "locked"),
        ("Brand new", "Linux recognises nothing on it"),
        ("Half", "a set of drives"),
        ("music", "Its files are at /mnt/music"),
        ("Unlocked", "something on it is unlocked"),
        ("nonsense", "There's no drive called nonsense"),
    ] {
        let said = named(&all, drive).err().unwrap().to_string();
        assert!(said.contains(why), "{drive}: {said}");
        assert!(said.contains("Nothing was changed"), "{drive}: {said}");
    }
}

#[test]
fn a_name_two_drives_have_is_never_guessed() {
    let said = named(&all(), "twin").err().unwrap().to_string();
    assert!(said.contains("More than one drive"), "{said}");
    assert!(
        said.contains("/dev/sdc)") && said.contains("/dev/sdd)"),
        "{said}"
    );
    let said = ask_which(&all(), true).err().unwrap().to_string();
    assert!(said.contains("--yes doesn't guess"), "{said}");
}

#[test]
fn with_nothing_to_open_it_goes_through_your_other_drives() {
    let mut rest = all();
    rest.retain(|c| c.ready().is_err());
    let said = ask_which(&rest, false).err().unwrap().to_string();
    assert!(said.contains("• Secret: it's locked"), "{said}");
    assert!(!said.contains("Windows"), "{said}");
}

#[test]
fn a_linux_drive_keeps_its_owners_and_a_windows_one_becomes_yours() {
    let root = tempfile::tempdir().unwrap();
    let all = all();
    let games = plan_for(&all, "my games!", "", root.path());
    assert_eq!(
        games.mount_cmd().join(" "),
        "mount -t ext4 -o nosuid,nodev UUID=0f3a1c52-8d1e /mnt/my-games"
    );
    assert_eq!(
        games.fstab_line(),
        "UUID=0f3a1c52-8d1e  /mnt/my-games  ext4  nosuid,nodev,nofail  0 0"
    );
    let photos = plan_for(&all, "/dev/sdb", "", root.path());
    assert_eq!(
        photos.mount_cmd().join(" "),
        "mount -t exfat -o nosuid,nodev,iocharset=utf8,uid=1000,gid=1000 \
         UUID=AB12-CD34 /mnt/photos"
    );
}

#[test]
fn a_name_from_a_drive_cant_lead_anywhere_else() {
    for (label, folder) in [
        ("My Passport", "my-passport"),
        ("../../etc", "etc"),
        ("a b\\040c\n/ x", "a-b-040c-x"),
        ("Été", "été"),
        ("--", "drive"),
        ("", "drive"),
    ] {
        assert_eq!(folder_name(label), folder, "{label:?}");
    }
    assert!(folder_name(&"long ".repeat(50)).len() <= 40);
}

#[test]
fn a_folder_with_something_in_it_is_never_used() {
    let root = tempfile::tempdir().unwrap();
    let all = all();
    let folder = |fstab: &str| plan_for(&all, "Photos", fstab, root.path()).folder;
    std::fs::create_dir_all(root.path().join("mnt/photos")).unwrap();
    assert_eq!(folder(""), Path::new("/mnt/photos"));
    std::fs::write(root.path().join("mnt/photos/holiday.jpg"), "").unwrap();
    assert_eq!(folder(""), Path::new("/mnt/photos-2"));
    std::os::unix::fs::symlink("/etc", root.path().join("mnt/photos-2")).unwrap();
    assert_eq!(folder(""), Path::new("/mnt/photos-3"));
    // Another drive goes there at the next start.
    let other = "UUID=1111-2222 /mnt/photos-3 vfat defaults 0 0\n";
    assert_eq!(folder(other), Path::new("/mnt/photos-4"));
}

#[test]
fn a_drive_that_fstab_knows_opens_the_way_it_says() {
    let root = tempfile::tempdir().unwrap();
    let all = all();
    for line in [
        "UUID=AB12-CD34 /data/my\\040photos exfat ro 0 0",
        "LABEL=\"Photos\" /data/my\\040photos exfat ro 0 0",
        "/dev/sdb /data/my\\040photos exfat ro 0 0",
    ] {
        let plan = plan_for(&all, "Photos", line, root.path());
        assert_eq!(plan.mount_cmd(), ["mount", "/data/my photos"], "{line}");
        assert!(plan.how_to_keep_it().contains("already"), "{line}");
    }
    let plan = plan_for(&all, "Photos", "# UUID=AB12-CD34 /old auto", root.path());
    assert_eq!(plan.folder, Path::new("/mnt/photos"));
}

#[test]
fn fstab_can_name_a_drive_by_a_name_with_a_space_or_by_its_partition() {
    let root = tempfile::tempdir().unwrap();
    let all = all();
    for (line, folder) in [
        ("LABEL=My\\040Games! /games ext4 defaults 0 0", "/games"),
        ("PARTUUID=1234-02 /games ext4 defaults 0 0", "/games"),
        ("PARTUUID=1234-99 /other ext4 defaults 0 0", "/mnt/my-games"),
        ("PARTUUID=1234-02 none swap defaults 0 0", "/mnt/my-games"),
    ] {
        let plan = plan_for(&all, "My Games!", line, root.path());
        assert_eq!(plan.folder, Path::new(folder), "{line}");
    }
}

/// Mounts nothing; says so, or fails like mount does.
struct Mount(Option<&'static str>);

impl Runner for Mount {
    fn run(&mut self, _cmd: &[String]) -> Result<bool> {
        unreachable!("mount's own words are never shown as they come")
    }
    fn run_quiet(
        &mut self,
        cmd: &[String],
        _on_line: &mut dyn FnMut(&str),
    ) -> Result<(bool, String)> {
        assert_eq!(cmd[0], "mount");
        Ok((self.0.is_none(), self.0.unwrap_or_default().into()))
    }
}

#[test]
fn it_says_where_the_files_are_and_how_to_keep_it_that_way() {
    let root = tempfile::tempdir().unwrap();
    let all = all();
    let plan = plan_for(&all, "Photos", "", root.path());
    let said = plan.open(root.path(), &mut Mount(None)).unwrap();
    assert!(said.starts_with("✓ Photos is open."), "{said}");
    assert!(said.contains(&format!("\n    {}\n", plan.fstab_line())));
    assert!(said.contains("umount /mnt/photos"), "{said}");
    assert!(root.path().join("mnt/photos").is_dir());
}

#[test]
fn a_mount_that_fails_leaves_no_folder_and_says_what_to_do() {
    let root = tempfile::tempdir().unwrap();
    let all = all();
    let plan = plan_for(&all, "Photos", "", root.path());
    for (mount_says, advice) in [
        ("mount: unknown filesystem type 'exfat'.", "restart"),
        ("mount: can't read superblock on /dev/sdb.", "damaged"),
    ] {
        let err = plan.open(root.path(), &mut Mount(Some(mount_says)));
        let said = err.unwrap_err().to_string();
        assert!(said.contains(advice), "{said}");
        assert!(said.contains(&format!("    {mount_says}")), "{said}");
        assert!(!root.path().join("mnt/photos").exists());
    }
}

#[test]
fn a_top_folder_that_isnt_yours_says_how_to_make_it_yours() {
    let root = tempfile::tempdir().unwrap();
    let all = all();
    let mut plan = plan_for(&all, "My Games!", "", root.path());
    let owner = std::fs::metadata(root.path()).unwrap().uid();
    let as_user = |uid| {
        Some(User {
            uid,
            ..you().unwrap()
        })
    };
    plan.user = as_user(owner);
    assert_eq!(plan.cant_write(root.path()), None);
    plan.user = as_user(owner + 1);
    let said = plan.cant_write(root.path()).unwrap();
    assert!(said.contains("chown you: /mnt/my-games"), "{said}");
    // Another computer's system: its top has to stay root's.
    std::fs::create_dir(root.path().join("etc")).unwrap();
    assert_eq!(plan.cant_write(root.path()), None);
}

#[test]
fn parts_without_your_files_are_found_without_lsblk_s_help() {
    /// blkid for a Windows drive: files, start-up files, its repair tools.
    struct Blkid;
    impl Runner for Blkid {
        fn run(&mut self, _cmd: &[String]) -> Result<bool> {
            unreachable!()
        }
        fn output(&mut self, cmd: &[String]) -> Result<Option<String>> {
            let kind = match cmd.join(" ").as_str() {
                "blkid -p -o export /dev/sdb1" => "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7",
                "blkid -p -o export /dev/sdb2" => "c12a7328-f81f-11d2-ba4b-00a0c93ec93b",
                "blkid -p -o export /dev/sdb3" => "de94bba4-06d1-4d40-a16a-bfd50179d6ac",
                other => panic!("asked {other}"),
            };
            Ok(Some(format!("TYPE=vfat\nPART_ENTRY_TYPE={kind}\n")))
        }
    }
    let json = r#"{"blockdevices": [{"name":"sdb","size":9000000000,"type":"disk","children":[
      {"name":"sdb1","size":4000000000,"type":"part","fstype":"vfat","uuid":"AAAA-1111"},
      {"name":"sdb2","size":4000000000,"type":"part","fstype":"vfat","uuid":"BBBB-2222"},
      {"name":"sdb3","size":600000000,"type":"part","fstype":"ntfs","uuid":"CCCCCCCC33333333"}]}]}"#;
    let mut disks = parse(json).unwrap();
    find_special_parts(&mut disks, &mut Blkid);
    let all = candidates(&disks);
    assert!(all[0].ready().is_ok());
    assert!(all[1].ready().unwrap_err().contains("start-up files"));
    assert!(all[2].ready().unwrap_err().contains("repair tools"));
}
