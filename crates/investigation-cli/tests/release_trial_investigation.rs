//! The post-hoc release-trial failure investigation (bn-jua2):
//! `scripts/test-investigate-release-trial.py` on a small synthetic trial.
//!
//! The tests check the budget a stopped phase reached, CLI help reads,
//! error codes, retries and repeated calls, turn classes, update retention
//! and demotion at the handoff, the citation anchor, the descriptive paired
//! effect with and without exhausted cells, and that the script leaves a
//! read-only trial unchanged and refuses an output path inside it.

use std::{path::Path, process::Command};

fn repository() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

#[test]
fn the_release_trial_investigation_reads_a_trial_without_changing_it() {
    let output = Command::new("python3")
        .arg("-B")
        .arg(repository().join("scripts/test-investigate-release-trial.py"))
        .current_dir(repository())
        .output()
        .expect("python3 runs the investigation tests");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("5 of 5 investigation tests passed."),
        "{stdout}"
    );
}
