//! Random bytes as `bunny.toml` (and, after a zero byte, a host file):
//! bunny must never panic on them. What's checked is in
//! crates/bunny/src/config_fuzz.rs.

#![no_main]

use std::path::PathBuf;
use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;

/// A folder of this run's own for the two files, so runs side by side
/// (`cargo fuzz run --jobs`) don't read each other's.
fn folder() -> &'static PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = std::env::temp_dir().join(format!("bunny-fuzz-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("the fuzzer's folder can be made");
        folder
    })
}

fuzz_target!(|input: &[u8]| {
    bunny::config_fuzz::check_bytes(folder(), input);
});
