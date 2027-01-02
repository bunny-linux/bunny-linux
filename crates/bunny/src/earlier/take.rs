//! Taking an earlier version, and the service's hourly loop.
//!
//! Each time: a read-only snapshot of `/home` (instant on btrfs: it holds
//! only what changes afterwards), then the old ones are thinned out
//! ([`super::keep`]). When the disk is nearly full no new one is taken and
//! the oldest goes instead, so earlier versions never fill the disk.

use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Result};

use super::{list, Version, FOLDER, HOME};
use crate::apply::Runner;

/// How often a new one is taken.
const EVERY: i64 = 3_600;
/// How often the loop looks at the clock. Short, because a computer that
/// slept doesn't count the time asleep in a plain wait.
pub(crate) const LOOK_EVERY: Duration = Duration::from_secs(60);
/// Below this much free room no new one is taken…
const LOW_FREE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// …or below this share of the disk free.
const LOW_FREE_PERCENT: u64 = 5;

/// What one turn does.
#[derive(Debug, Default, PartialEq)]
pub struct Steps {
    /// Make the folder they go in first (a subvolume of its own).
    pub make_folder: bool,
    /// The new one's name, unless the disk is nearly full.
    pub take: Option<String>,
    /// Old ones to delete.
    pub remove: Vec<String>,
    /// The disk is nearly full: why nothing new was taken.
    pub low_space: Option<String>,
}

/// Whether the disk holding /home is nearly full (`total` and `free` in
/// bytes); then what to say.
fn low_space(total: u64, free: u64) -> Option<String> {
    let low = free < LOW_FREE_BYTES || (total > 0 && free * 100 / total < LOW_FREE_PERCENT);
    low.then(|| {
        format!(
            "the disk is nearly full ({} free), so no new earlier version was taken, \
             and the oldest one goes to make room",
            crate::space::size(free)
        )
    })
}

/// Works out one turn: `have` the versions there are, `now` the time,
/// `space` the disk's total and free bytes (if known).
pub fn steps(folder_exists: bool, have: &[Version], now: i64, space: Option<(u64, u64)>) -> Steps {
    let low = space.and_then(|(total, free)| low_space(total, free));
    let name = crate::commands::timestamp_at(now);
    let take = (low.is_none() && !have.iter().any(|v| v.name == name)).then_some(name);
    let mut times: Vec<i64> = have.iter().map(|v| v.taken).collect();
    if take.is_some() {
        times.push(now);
    }
    let mut remove_times = super::keep::to_remove(&times, now);
    if low.is_some() && have.len() > 1 {
        // Nearly full: the oldest goes too, one each turn (btrfs frees the
        // room a little later, so it isn't measured again straight away).
        // The newest always stays.
        if let Some(oldest) = have.first() {
            if !remove_times.contains(&oldest.taken) {
                remove_times.push(oldest.taken);
            }
        }
    }
    let remove = have
        .iter()
        .filter(|v| remove_times.contains(&v.taken))
        .map(|v| v.name.clone())
        .collect();
    Steps {
        make_folder: !folder_exists,
        take,
        remove,
        low_space: low,
    }
}

fn btrfs(args: &[&str]) -> Vec<String> {
    std::iter::once("btrfs")
        .chain(args.iter().copied())
        .map(String::from)
        .collect()
}

/// Takes one now and thins out the old ones. Returns what happened, in a
/// line; an error says what went wrong in plain words.
pub fn take_now(root: &Path, runner: &mut dyn Runner, now: i64) -> Result<String> {
    if let Some(why) = super::cant_keep_here(root) {
        bail!("Earlier versions of your files can't be kept here: {why}.");
    }
    let folder = root.join(FOLDER);
    let space = crate::space::usage(&root.join(HOME));
    let todo = steps(folder.is_dir(), &list(root), now, space);
    let home = root.join(HOME).display().to_string();
    let path = |name: &str| folder.join(name).display().to_string();

    if todo.make_folder
        && !runner.run(&btrfs(&[
            "subvolume",
            "create",
            &folder.display().to_string(),
        ]))?
    {
        bail!(
            "Couldn't make /{FOLDER}, where earlier versions go (btrfs subvolume create \
             failed; what it said is above)."
        );
    }
    let mut said = Vec::new();
    if let Some(name) = &todo.take {
        if !runner.run(&btrfs(&["subvolume", "snapshot", "-r", &home, &path(name)]))? {
            bail!(
                "Couldn't take an earlier version of /{HOME} (btrfs subvolume snapshot \
                 failed; what it said is above). The ones before it are still there."
            );
        }
        said.push(format!("took {name}"));
    }
    if let Some(why) = &todo.low_space {
        said.push(why.clone());
    }
    let mut not_removed = Vec::new();
    for name in &todo.remove {
        if !runner.run(&btrfs(&["subvolume", "delete", &path(name)]))? {
            not_removed.push(name.clone());
        }
    }
    let removed = todo.remove.len() - not_removed.len();
    if removed > 0 {
        said.push(format!(
            "removed {}",
            crate::words::count(removed, "older one", "older ones")
        ));
    }
    if !not_removed.is_empty() {
        said.push(format!(
            "couldn't remove {} (btrfs subvolume delete failed; it's tried again next time)",
            not_removed.join(", ")
        ));
    }
    Ok(said.join("; "))
}

/// Whether it's time for a new one, when there's one every `every` seconds
/// (an hour, in what follows): an hour after the last try (it may
/// have failed: then it waits an hour too, rather than trying every
/// minute), or, when the service has only just started, an hour after the
/// newest there is. Also when that time is in the future: the clock went
/// back.
pub fn due(newest: Option<i64>, last_try: Option<i64>, now: i64, every: i64) -> bool {
    match last_try.or(newest) {
        None => true,
        Some(last) => now - last >= every || last > now + LOOK_EVERY.as_secs() as i64,
    }
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The service's loop: one now, then one every hour, until it's stopped.
/// It writes only problems (to its log, through the service), and a line
/// when it starts.
pub fn keep_taking(root: &Path) -> ! {
    let mut runner = crate::apply::SystemRunner;
    let mut last_try = None;
    println!(
        "{}: keeping earlier versions of /{HOME}, every hour",
        crate::commands::timestamp_at(now())
    );
    loop {
        let now = now();
        let newest = list(root).last().map(|v| v.taken);
        if due(newest, last_try, now, EVERY) {
            last_try = Some(now);
            let stamp = crate::commands::timestamp_at(now);
            match take_now(root, &mut runner, now) {
                Ok(said) if said.contains("couldn't") || said.contains("nearly full") => {
                    eprintln!("{stamp}: {said}");
                }
                Ok(_) => {}
                Err(err) => eprintln!("{stamp}: ✗ {err:#}"),
            }
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_000_000;
    const GIB: u64 = 1024 * 1024 * 1024;

    fn version(taken: i64) -> Version {
        Version {
            name: crate::commands::timestamp_at(taken),
            taken,
        }
    }

    #[test]
    fn the_first_turn_makes_the_folder_and_takes_one() {
        let s = steps(false, &[], NOW, Some((500 * GIB, 300 * GIB)));
        assert!(s.make_folder);
        assert_eq!(s.take, Some(crate::commands::timestamp_at(NOW)));
        assert!(s.remove.is_empty());
        assert_eq!(s.low_space, None);
    }

    #[test]
    fn an_hour_later_one_more_and_the_old_ones_thinned() {
        // Two from the same hour two days ago: the older of them goes.
        let have = [
            version(NOW - 2 * 86_400 - 120),
            version(NOW - 2 * 86_400 - 60),
            version(NOW - 3_600),
        ];
        let s = steps(true, &have, NOW, Some((500 * GIB, 300 * GIB)));
        assert!(!s.make_folder);
        assert!(s.take.is_some());
        assert_eq!(s.remove, vec![have[0].name.clone()]);
    }

    #[test]
    fn a_nearly_full_disk_takes_none_and_lets_the_oldest_go() {
        let have = [version(NOW - 7_200), version(NOW - 3_600)];
        let s = steps(true, &have, NOW, Some((500 * GIB, GIB)));
        assert_eq!(s.take, None);
        assert_eq!(s.remove, vec![have[0].name.clone()]);
        let why = s.low_space.unwrap();
        assert!(
            why.starts_with("the disk is nearly full (1.0 GB free)"),
            "{why}"
        );
        // The last one left stays, however full the disk is.
        let s = steps(true, &have[1..], NOW, Some((500 * GIB, GIB)));
        assert!(s.remove.is_empty());
        // Less than five percent free counts as nearly full too.
        let s = steps(true, &[], NOW, Some((100 * GIB, 4 * GIB)));
        assert!(s.low_space.is_some());
        let s = steps(true, &[], NOW, Some((100 * GIB, 6 * GIB)));
        assert!(s.low_space.is_none());
    }

    #[test]
    fn the_same_second_twice_takes_one() {
        let have = [version(NOW)];
        let s = steps(true, &have, NOW, None);
        assert_eq!(s.take, None);
        assert!(s.remove.is_empty());
    }

    #[test]
    fn due_once_an_hour_and_when_the_clock_went_back() {
        assert!(due(None, None, NOW, EVERY));
        assert!(!due(Some(NOW - 1_800), None, NOW, EVERY));
        assert!(due(Some(NOW - 3_600), None, NOW, EVERY));
        // A failed try waits an hour too, instead of trying every minute.
        assert!(!due(Some(NOW - 7_200), Some(NOW - 60), NOW, EVERY));
        assert!(!due(None, Some(NOW - 60), NOW, EVERY));
        // The clock was set back a day: the newest is "tomorrow".
        assert!(due(Some(NOW + 86_400), None, NOW, EVERY));
    }

    #[test]
    fn a_folder_that_cant_keep_them_is_refused_before_any_command() {
        struct Never;
        impl Runner for Never {
            fn run(&mut self, cmd: &[String]) -> Result<bool> {
                panic!("ran {cmd:?}");
            }
        }
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("home")).unwrap();
        let err = take_now(root.path(), &mut Never, NOW).unwrap_err();
        assert!(
            err.to_string()
                .starts_with("Earlier versions of your files can't be kept here: /home isn't"),
            "{err}"
        );
    }
}
