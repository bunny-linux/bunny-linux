//! Reading a config the way `bunny check` does, for the fuzzer and its
//! tests.
//!
//! The fuzzer (`crates/bunny/fuzz/`, run an hour a day on GitHub's machines
//! by `.github/workflows/fuzz.yml`) feeds random bytes to [`check_bytes`],
//! millions of times. A config can be wrong in any way at all, but bunny
//! must never crash ("panic") on one: it must say what's wrong, naming the
//! file. Every input that ever made it panic is kept in
//! `crates/bunny/fuzz-cases/`, and `cargo test` reads them all again, so a
//! crash that was fixed can't come back unnoticed.

use std::path::Path;

use crate::config::Config;

/// The computer name the host file is read for. Any name works; this one
/// says where the file came from if it's ever left behind.
const HOST: &str = "fuzz";

/// Writes `input` into `dir` as a config (and a host file), then reads them
/// as `bunny check` would: the config, its problems, each problem as it's
/// shown to people, and the lists the other commands make from it.
///
/// Everything before the first zero byte is `bunny.toml`; everything after
/// it, if there is one, is `hosts/fuzz.toml`. A zero byte can't be in a
/// real config, so this lets one random input be both files.
///
/// Panics only on a bug: bunny panicking, or a broken config whose message
/// doesn't name the file it's in.
pub fn check_bytes(dir: &Path, input: &[u8]) {
    let (config, host) = match input.iter().position(|&byte| byte == 0) {
        Some(at) => (&input[..at], Some(&input[at + 1..])),
        None => (input, None),
    };
    let config_path = dir.join("bunny.toml");
    let host_path = dir.join("hosts").join(format!("{HOST}.toml"));
    write_or_remove(&config_path, Some(config));
    write_or_remove(&host_path, host);

    match Config::load_with(&config_path, Some(HOST), None) {
        Ok(config) => {
            for problem in config.problems() {
                config.show(&problem);
            }
            config.repositories_without_git();
            config.use_flags();
            config.keywords();
            config.licenses();
            config.wanted_services();
            config.wanted_build();
            config.compile_from_source();
            config.dist_kernel_use();
        }
        Err(err) => {
            // `{:#}` is the whole message, with the file it's about.
            let message = format!("{err:#}");
            assert!(
                message.contains("bunny.toml") || message.contains("fuzz.toml"),
                "a broken config's message doesn't say which file: {message}"
            );
        }
    }
}

/// Writes `text` to `path` (making its folder), or removes the file when
/// there's no text, so an earlier input's host file isn't read again.
fn write_or_remove(path: &Path, text: Option<&[u8]>) {
    match text {
        Some(text) => {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder).expect("the fuzzer's folder can be made");
            }
            std::fs::write(path, text).expect("the fuzzer's file can be written");
        }
        None => {
            // Not there is fine: that's what we want.
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The inputs that once made bunny panic (see this file's top).
    fn saved_cases() -> Vec<PathBuf> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz-cases");
        let mut cases: Vec<PathBuf> = std::fs::read_dir(&folder)
            .expect("crates/bunny/fuzz-cases exists")
            .map(|entry| entry.expect("a readable entry").path())
            .filter(|path| path.file_name().is_some_and(|n| n != "README.md"))
            .collect();
        cases.sort();
        cases
    }

    #[test]
    fn saved_crashes_stay_fixed() {
        let dir = tempfile::tempdir().unwrap();
        for case in saved_cases() {
            println!("reading {}", case.display());
            check_bytes(dir.path(), &std::fs::read(&case).unwrap());
        }
    }

    #[test]
    fn the_test_configs_read() {
        // The configs the VM tests install (the fuzzer starts from these).
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/vm/configs");
        let dir = tempfile::tempdir().unwrap();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            check_bytes(dir.path(), &std::fs::read(&path).unwrap());
            let config = Config::load_with(&dir.path().join("bunny.toml"), None, None);
            assert!(
                config.is_ok(),
                "{} doesn't read: {config:?}",
                path.display()
            );
        }
    }

    #[test]
    fn broken_inputs_are_explained_not_crashed_on() {
        let dir = tempfile::tempdir().unwrap();
        let inputs: &[&[u8]] = &[
            b"",
            b"\xff\xfe not text",
            b"packages = [",
            b"[system]\nprofile = 7",
            b"packages = [\"a/b\"]\n\0[boot]\nloader = \"nope\"",
            b"packages = []\n\0\xff",
            b"[files]\n\"/etc/../../x\" = { source = \"\" }",
        ];
        for input in inputs {
            check_bytes(dir.path(), input);
        }
    }

    #[test]
    fn a_host_file_from_an_earlier_input_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        check_bytes(
            dir.path(),
            b"packages = []\n\0packages = [\"app-misc/tree\"]",
        );
        assert!(dir.path().join("hosts/fuzz.toml").is_file());
        check_bytes(dir.path(), b"packages = []\n");
        assert!(!dir.path().join("hosts/fuzz.toml").exists());
    }
}
