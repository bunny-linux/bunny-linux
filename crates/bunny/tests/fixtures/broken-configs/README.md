# Broken configs

One folder per mistake someone could make in `bunny.toml` or a host file.
A test (`config::tests::every_broken_config_says_where_and_what_to_do`)
reads each one the way `bunny check` does and fails unless the message:

- names the **file** the mistake is in (`bunny.toml` or `hosts/laptop.toml`),
- names the **line** to look at,
- has a **Fix:** line saying what to change,
- and contains every phrase in the case's `says`.

So a message can't quietly go vague again. On December 16 a host file with
`services = [""]` gave "isn't a valid service name" without saying which
of two files it was in; that's the first case here.

## Adding a case

1. Make a folder named after the mistake, in plain words.
2. Put the broken `bunny.toml` in it, and `hosts/laptop.toml` if the
   mistake is in the host file (the test reads it as the computer
   "laptop"). One mistake per case.
3. Add `expect.toml`:

   ```toml
   file = "hosts/laptop.toml"   # where the mistake is
   line = 5                     # the line someone should look at
   says = ["isn't a valid service name", "Fix: Use the plain service name"]
   ```

4. `cargo test broken_config`. If bunny's message doesn't name the file and
   line or has no Fix, fix bunny, not the expectation.

Mistakes that need the package repositories to notice (a misspelled package
name, a USE flag the package doesn't have, a version the lock holds back)
are checked in the VM instead: `tests/vm/broken-configs.sh`.
