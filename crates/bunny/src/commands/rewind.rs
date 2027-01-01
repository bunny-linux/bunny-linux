//! `bunny rewind`: earlier versions of your files ([`crate::earlier`]).

use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;

use crate::earlier::{self, find, same_name};

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub(crate) fn rewind_cmd(
    path: Option<&Path>,
    restore: Option<usize>,
    take_now: bool,
    keep_taking: bool,
    root: &Path,
) -> anyhow::Result<ExitCode> {
    let real_system = root == Path::new("/");
    if keep_taking {
        if real_system && !super::is_root() {
            anyhow::bail!(
                "`--keep-taking` is for the {} service, which runs as root.",
                earlier::SERVICE
            );
        }
        earlier::take::keep_taking(root);
    }
    if take_now {
        if let Some(code) = super::elevate(real_system)? {
            return Ok(code);
        }
        let mut runner = super::runner_for(real_system);
        let said = earlier::take::take_now(root, runner.as_mut(), now())?;
        println!("✓ Earlier versions of your files: {said}.");
        return Ok(ExitCode::SUCCESS);
    }
    let Some(path) = path else {
        print!("{}", find::render_summary(&earlier::list(root), now()));
        return Ok(ExitCode::SUCCESS);
    };
    // Listing and bringing back need no root: the earlier versions keep
    // your files' owners and permissions.
    let cwd = std::env::current_dir().context("Couldn't tell which folder you're in")?;
    let shown = find::absolute(path, &cwd);
    let rel = find::inside_home(&shown)?;
    let found = find::versions_of(root, &rel);
    let Some(number) = restore else {
        print!(
            "{}",
            find::render_list(&shown, &found, !earlier::list(root).is_empty(), now())
        );
        if found.is_empty() {
            print!("{}", in_other_folders(root, &shown, &cwd));
        }
        return Ok(ExitCode::SUCCESS);
    };
    let Some(version) = number.checked_sub(1).and_then(|i| found.get(i)) else {
        anyhow::bail!(
            "There's no earlier version {number} of {}: the list has {}.\n  To see them: \
             bunny rewind {}",
            shown.display(),
            found.len(),
            path.display()
        );
    };
    let mut runner = super::runner_for(real_system);
    let said = find::restore(root, &rel, &shown, version, runner.as_mut(), now())?;
    println!("{said}");
    Ok(ExitCode::SUCCESS)
}

/// Where else the person has a file of that name, or nothing when their
/// home folder isn't in /home (root's isn't).
fn in_other_folders(root: &Path, shown: &Path, cwd: &Path) -> String {
    let home = std::env::var_os("HOME")
        .and_then(|home| find::inside_home(&find::absolute(Path::new(&home), cwd)).ok());
    let (Some(home), Some(name)) = (home, shown.file_name()) else {
        return String::new();
    };
    same_name::render(&same_name::look(root, &home, name, same_name::LOOK_FOR))
}
