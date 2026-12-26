//! The daytime tinderbox round (`tests/vm/tinderbox.sh`, fixes list item 17)
//! decides with `tests/vm/helpers/tinderbox-judge.sh` whether a failed
//! bunny command said what went wrong and what to do. A check that has
//! drifted would fill the issue with false LOOK lines, or let bad messages
//! through, so its own examples run here too, on every `cargo test`.

use std::path::Path;
use std::process::Command;

#[test]
fn the_tinderbox_message_check_judges_its_examples_right() {
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/vm/helpers/tinderbox-judge.sh");
    let run = Command::new("sh")
        .arg(&script)
        .arg("--self-test")
        .output()
        .expect("sh runs");
    let said =
        String::from_utf8_lossy(&run.stdout).into_owned() + &String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{said}");
    assert!(said.contains("all examples judged right"), "{said}");
}
