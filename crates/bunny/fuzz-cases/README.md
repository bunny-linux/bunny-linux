# Inputs that once made bunny panic

Each file here is a config (and, after a zero byte, a host file) that the
fuzzer found made bunny crash while reading it. `cargo test` reads every
one again (`saved_crashes_stay_fixed` in `src/config_fuzz.rs`), so a crash
that was fixed can't come back without a test failing.

When the daily fuzz run (`.github/workflows/fuzz.yml`) finds a crash, it
opens an issue labelled `fuzz` with the input attached. To fix it:

1. Download the input from the issue's run (the `fuzz-crash` files) and
   put it here under a name that says what it does, for example
   `empty-files-source.toml`.
2. Run `cargo test saved_crashes_stay_fixed`: it fails.
3. Fix bunny so the config gets a plain message naming the file and line
   instead of a crash, and run the test again: it passes.

To run the fuzzer yourself (it needs Rust nightly):

    cargo install cargo-fuzz
    cd crates/bunny
    cargo +nightly fuzz run config -- -max_total_time=600
