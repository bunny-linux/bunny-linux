//! Replacing a file whole.
//!
//! The new contents are written beside the file under a hidden temporary
//! name (`.<name>.bunny-new`, which Portage skips when it reads a folder
//! like package.use), flushed to disk, then moved over the file in one
//! step, and the folder is flushed too, so the move itself is on the disk
//! before bunny goes on. If anything fails part-way (a full disk, a
//! read-only disk, the power going off), the old file is still there
//! exactly as it was, never half of a new one, and the temporary file is
//! removed.
//!
//! [`flush`] does the flushing part for a file another program wrote
//! (grub-mkconfig's menu, dracut's startup image). The boot files live on
//! the EFI partition (FAT), where Linux can keep a new file in memory for
//! half a minute: a power cut in that time could leave an empty boot menu.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Writes `contents` to `path` as described above. A file that was there
/// keeps its permissions; a link is followed, so the file it points at is
/// the one replaced (as a plain write would).
pub fn write(path: &Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    replace(&follow_link(path), contents.as_ref(), None, |_| Ok(()))
}

/// The same, with a last step on the new file before it goes in place
/// (signing a boot file). `finish` gets the temporary file's path; when it
/// fails, the old file stays and the temporary one is removed.
pub fn write_then(
    path: &Path,
    contents: impl AsRef<[u8]>,
    finish: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    replace(&follow_link(path), contents.as_ref(), None, finish)
}

/// The same, with `mode` as the new file's permissions. Whatever is at
/// `path` is replaced, a link included (`[files]` puts its own file there).
pub fn write_with_mode(path: &Path, contents: impl AsRef<[u8]>, mode: u32) -> std::io::Result<()> {
    replace(path, contents.as_ref(), Some(mode), |_| Ok(()))
}

fn replace(
    path: &Path,
    contents: &[u8],
    mode: Option<u32>,
    finish: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let staged = staged_name(path);
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&staged)?;
        write_all(&mut file, path, contents)?;
        file.sync_all()?;
        let mode = mode.or_else(|| {
            std::fs::metadata(path)
                .ok()
                .map(|m| m.permissions().mode() & 0o7777)
        });
        if let Some(mode) = mode {
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(mode))?;
        }
        finish(&staged)?;
        // Whatever `finish` changed has to be on the disk too.
        std::fs::File::open(&staged)?.sync_all()?;
        std::fs::rename(&staged, path)?;
        flush_folder(path);
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    result.map_err(plain)
}

/// Makes sure a file someone else wrote (and its name in its folder) is
/// on the disk, not only in memory, so a power cut right after can't leave
/// it empty or half-written.
pub fn flush(path: &Path) -> std::io::Result<()> {
    std::fs::File::open(path)?.sync_all()?;
    flush_folder(path);
    Ok(())
}

/// Flushes the folder `path` is in, so a file just created or renamed there
/// keeps its name after a power cut (flushing the file alone saves what's
/// in it, not the folder's entry for it). Best effort: the file itself is
/// already safe, and a few filesystems can't flush a folder at all.
fn flush_folder(path: &Path) {
    let folder = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if let Ok(dir) = std::fs::File::open(folder) {
        let _ = dir.sync_all();
    }
}

/// Copies `from` over `to` the same way (for putting a backup back).
pub fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    let bytes = std::fs::read(from)?;
    write(to, bytes)
}

/// The temporary name `path` is written under first.
pub fn staged_name(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.bunny-new"))
}

fn follow_link(path: &Path) -> PathBuf {
    let is_link = std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
    if is_link {
        if let Ok(target) = std::fs::canonicalize(path) {
            return target;
        }
    }
    path.to_path_buf()
}

/// Says what a disk error means in plain words. Other errors are left as
/// they are.
pub fn plain(err: std::io::Error) -> std::io::Error {
    let text = match err.raw_os_error() {
        Some(libc::ENOSPC) | Some(libc::EDQUOT) => {
            "the disk is full, so the file was left as it was. Free some space \
             (`bunny clean` removes old versions you don't need), then run the same \
             command again"
        }
        Some(libc::EROFS) => {
            "the disk is mounted read-only, so the file was left as it was. This \
             usually means the filesystem found an error; restart, then run the same \
             command again"
        }
        _ => return err,
    };
    std::io::Error::new(err.kind(), text)
}

#[cfg(not(test))]
fn write_all(file: &mut std::fs::File, _path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    file.write_all(bytes)
}

/// In tests, a write can be made to fail half-way, like a disk filling up.
#[cfg(test)]
fn write_all(file: &mut std::fs::File, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if let Some(code) = test_failures::failing(&name) {
        file.write_all(&bytes[..bytes.len() / 2])?;
        return Err(std::io::Error::from_raw_os_error(code));
    }
    file.write_all(bytes)
}

#[cfg(test)]
pub mod test_failures {
    use std::cell::RefCell;

    thread_local! {
        static FAILING: RefCell<Vec<(String, i32)>> = const { RefCell::new(Vec::new()) };
    }

    /// From now on (in this test's thread), writing a file called `name`
    /// stops half-way with OS error `code` (`libc::ENOSPC`: the disk is full).
    pub fn fail_writes_to(name: &str, code: i32) {
        FAILING.with(|f| f.borrow_mut().push((name.to_string(), code)));
    }

    pub(super) fn failing(name: &str) -> Option<i32> {
        FAILING.with(|f| {
            f.borrow()
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, code)| *code)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn replaces_a_file_and_keeps_its_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("make.conf");
        std::fs::write(&path, "old\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        write(&path, "new\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new\n");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o640);
        assert!(!staged_name(&path).exists());
    }

    #[test]
    fn the_last_step_runs_before_the_new_file_is_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("BOOTX64.EFI");
        std::fs::write(&path, "old").unwrap();
        write_then(&path, "new", |staged| {
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
            std::fs::write(staged, "new, signed")
        })
        .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new, signed");

        let err = write_then(&path, "newer", |_| Err(std::io::Error::other("no key")));
        assert_eq!(err.unwrap_err().to_string(), "no key");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new, signed");
        assert!(!staged_name(&path).exists());
    }

    #[test]
    fn a_full_disk_leaves_the_old_file_whole() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("world");
        std::fs::write(&path, "app-editors/neovim\n").unwrap();
        test_failures::fail_writes_to("world", libc::ENOSPC);
        let err = write(&path, "app-editors/neovim\napp-shells/zsh\n").unwrap_err();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "app-editors/neovim\n"
        );
        assert!(!staged_name(&path).exists(), "no half-written file left");
        let text = err.to_string();
        assert!(text.starts_with("the disk is full"), "{text}");
        assert!(text.contains("bunny clean"), "{text}");
    }

    #[test]
    fn a_read_only_disk_is_said_plainly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doas.conf");
        test_failures::fail_writes_to("doas.conf", libc::EROFS);
        let err = write(&path, "permit :wheel\n").unwrap_err();
        assert!(err.to_string().contains("mounted read-only"), "{err}");
        assert!(!path.exists());
        assert!(!staged_name(&path).exists());
    }

    #[test]
    fn flush_works_on_a_file_another_program_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("grub.cfg");
        std::fs::write(&path, "menuentry\n").unwrap();
        flush(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "menuentry\n");
        // A file that isn't there is an error, not a quiet "fine".
        assert!(flush(&dir.path().join("missing.img")).is_err());
    }

    #[test]
    fn writes_through_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real.conf");
        let link = dir.path().join("make.conf");
        std::fs::write(&real, "old\n").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write(&link, "new\n").unwrap();
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "new\n");
    }
}
