//! The startup image's undo step (`bunny-rollback.sh`), run for real with
//! `sh` against a folder that stands in for the btrfs top level. Subvolumes
//! are plain folders; `btrfs`, `mount` and `umount` are small fakes, and
//! `mv` is either one that knows `--exchange` or one too old for it.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::HOOK;

/// What kind of `mv` the startup image has.
#[derive(Clone, Copy)]
enum Mv {
    /// coreutils 9.5 and newer: `--exchange` works.
    New,
    /// Older: `--exchange` is refused and nothing changes.
    Old,
    /// Older, and the power goes right after `@` is moved aside.
    OldPowerCut,
}

struct Disk {
    dir: tempfile::TempDir,
}

impl Disk {
    /// A top level with `@` (holding `system`) and one generation.
    fn new(system: &str) -> Disk {
        let disk = Disk {
            dir: tempfile::tempdir().unwrap(),
        };
        disk.subvol("@", system);
        disk.subvol("@snapshots/bunny-a", "generation a");
        disk
    }

    fn top(&self) -> PathBuf {
        self.dir.path().join("top")
    }

    fn subvol(&self, name: &str, marker: &str) {
        let p = self.top().join(name);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("marker"), marker).unwrap();
    }

    /// The marker in `name`, if it's there.
    fn marker(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.top().join(name).join("marker")).ok()
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.top())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("log")).unwrap_or_default()
    }

    /// Runs the step as the startup image would, with `bunny.rollback=`
    /// set to `target` (empty: an ordinary start). Returns what it said.
    fn start(&self, target: &str, mv: Mv) -> String {
        let bin = self.dir.path().join("bin");
        let _ = std::fs::remove_dir_all(&bin);
        std::fs::create_dir_all(&bin).unwrap();
        let real_mv = which("mv");
        let log = self.dir.path().join("log");
        let log = log.display();
        fake(
            &bin,
            "mount",
            &format!("echo \"mount $*\" >> {log}\n[ -d \"$(eval echo \\${{$#}})\" ]"),
        );
        fake(&bin, "umount", &format!("echo \"umount $*\" >> {log}"));
        // btrfs: snapshots are copies, deleting removes, sync does nothing.
        fake(
            &bin,
            "btrfs",
            &format!(
                "echo \"btrfs $*\" >> {log}\n\
                 case \"$1 $2\" in\n\
                 \"subvolume snapshot\") [ \"$3\" = -r ] && shift; cp -a \"$3\" \"$4\" ;;\n\
                 \"subvolume delete\") rm -rf \"$3\" ;;\n\
                 *) true ;;\n\
                 esac"
            ),
        );
        let exchange = match mv {
            Mv::New => format!(
                "shift; [ \"$1\" = -T ] && shift\n  \
                 {real_mv} -T \"$1\" \"$1.swap\" && {real_mv} -T \"$2\" \"$1\" && {real_mv} -T \"$1.swap\" \"$2\"\n  \
                 exit $?"
            ),
            Mv::Old | Mv::OldPowerCut => {
                "echo \"mv: unrecognized option '--exchange'\" >&2; exit 1".to_string()
            }
        };
        // The power cut: right after @ is moved aside, everything stops.
        let cut = match mv {
            Mv::OldPowerCut => format!(
                "case \"$*\" in *\"/@ \"*@replaced-*) {real_mv} \"$@\"; kill -9 $PPID; exit 1 ;; esac\n"
            ),
            _ => String::new(),
        };
        fake(
            &bin,
            "mv",
            &format!(
                "echo \"mv $*\" >> {log}\n\
                 if [ \"$1\" = --exchange ]; then\n  {exchange}\nfi\n\
                 {cut}exec {real_mv} \"$@\""
            ),
        );

        let script = format!(
            "getarg() {{ [ \"$1\" = bunny.rollback= ] && printf '%s' '{target}'; }}\n\
             warn() {{ echo \"warn: $*\"; }}\n\
             info() {{ echo \"info: $*\"; }}\n\
             root=block:/dev/fake\n\
             {}",
            HOOK.replace("/run/bunny-top", &self.top().to_string_lossy())
        );
        let path = std::env::var("PATH").unwrap_or_default();
        let out = Command::new("sh")
            .arg("-c")
            .arg(script)
            .env("PATH", format!("{}:{path}", bin.display()))
            .output()
            .unwrap();
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    }
}

fn which(cmd: &str) -> String {
    let out = Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {cmd}"))
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn fake(bin: &Path, name: &str, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let p = bin.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn names_starting(disk: &Disk, prefix: &str) -> Vec<String> {
    disk.names()
        .into_iter()
        .filter(|n| n.starts_with(prefix))
        .collect()
}

#[test]
fn an_ordinary_start_only_looks() {
    let disk = Disk::new("current");
    let said = disk.start("", Mv::New);
    assert_eq!(disk.marker("@").as_deref(), Some("current"), "{said}");
    assert_eq!(disk.names(), ["@", "@snapshots"]);
    // Opened read-only, never written.
    let log = disk.log();
    assert!(log.contains("-o ro,subvolid=5"), "{log}");
    assert!(!log.contains("remount"), "{log}");
    assert!(!log.contains("mv "), "{log}");
    assert!(!said.contains("warn"), "{said}");
}

#[test]
fn undo_with_exchange_always_has_an_at() {
    let disk = Disk::new("current");
    let said = disk.start("bunny-a", Mv::New);
    assert_eq!(disk.marker("@").as_deref(), Some("generation a"), "{said}");
    let replaced = names_starting(&disk, "@replaced-");
    assert_eq!(replaced.len(), 1, "{:?}", disk.names());
    assert_eq!(disk.marker(&replaced[0]).as_deref(), Some("current"));
    assert!(names_starting(&disk, "@restoring-").is_empty());
    // One exchange instead of moving @ away; then the sync.
    let log = disk.log();
    assert!(log.contains("mv --exchange -T"), "{log}");
    let moves: Vec<&str> = log.lines().filter(|l| l.starts_with("mv ")).collect();
    assert!(
        !moves.iter().any(|l| l.contains("/@ ")),
        "@ was never moved on its own: {moves:?}"
    );
    assert!(log.contains("btrfs filesystem sync"), "{log}");
    assert!(said.contains("info: bunny: done"), "{said}");
}

#[test]
fn undo_with_an_older_mv_still_works() {
    let disk = Disk::new("current");
    let said = disk.start("bunny-a", Mv::Old);
    assert_eq!(disk.marker("@").as_deref(), Some("generation a"), "{said}");
    let replaced = names_starting(&disk, "@replaced-");
    assert_eq!(disk.marker(&replaced[0]).as_deref(), Some("current"));
    assert!(names_starting(&disk, "@restoring-").is_empty());
    // The refused --exchange isn't shown as a problem.
    assert!(!said.contains("unrecognized"), "{said}");
    assert!(!said.contains("warn"), "{said}");
}

// failure case: the power goes between the two renames (an older mv), so
// the disk has no @; the next start puts the system back as it was.
#[test]
fn a_power_cut_between_the_renames_is_mended_on_the_next_start() {
    let disk = Disk::new("current");
    disk.start("bunny-a", Mv::OldPowerCut);
    assert_eq!(
        disk.marker("@"),
        None,
        "the cut left no @: {:?}",
        disk.names()
    );
    assert_eq!(names_starting(&disk, "@replaced-").len(), 1);

    // The next start (an ordinary one, or the undo entry picked again).
    let said = disk.start("", Mv::Old);
    assert_eq!(disk.marker("@").as_deref(), Some("current"), "{said}");
    assert!(names_starting(&disk, "@replaced-").is_empty());
    assert!(said.contains("cut off half-way"), "{said}");
    assert!(said.contains("is back as it was"), "{said}");
    let log = disk.log();
    assert!(log.contains("remount,rw"), "{log}");
}

#[test]
fn mending_picks_the_newest_replaced_system() {
    let disk = Disk::new("unused");
    std::fs::remove_dir_all(disk.top().join("@")).unwrap();
    disk.subvol("@replaced-20261101-090000", "an old one");
    disk.subvol("@replaced-20261220-120000", "the newest");
    disk.subvol("@restoring-20261220-120000", "the copy");
    let said = disk.start("", Mv::New);
    assert_eq!(disk.marker("@").as_deref(), Some("the newest"), "{said}");
    assert_eq!(
        disk.marker("@replaced-20261101-090000").as_deref(),
        Some("an old one")
    );
    // The copy stays for bunny clean.
    assert!(disk.marker("@restoring-20261220-120000").is_some());
}

#[test]
fn no_at_and_nothing_to_put_back_says_so() {
    let disk = Disk::new("unused");
    std::fs::remove_dir_all(disk.top().join("@")).unwrap();
    let said = disk.start("", Mv::New);
    assert!(said.contains("no replaced system to put back"), "{said}");
    assert!(!disk.log().contains("remount"));
}
