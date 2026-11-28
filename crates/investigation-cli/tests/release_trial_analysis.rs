//! The release-trial analysis (W14.13, plan §20.5):
//! `scripts/test-analyze-release-trial.py`, run against the built binary.
//!
//! The tests run the preregistered analysis on synthetic graded rows: a known
//! paired effect with variant, model and equal-domain averaging; stratified
//! resampling that keeps each domain's family count; a fixed-seed, exactly
//! reproducible bootstrap; missing and timed-out runs scored 0 and counted as
//! attempted; the verdict on each threshold edge; and refusal of a
//! development, exploratory, unfrozen, tampered or wrong-digest trial,
//! checked against the harness's own `gate_evidence()`. They then analyse a
//! development dry run of the harness end to end, which is refused without
//! `--allow-non-gate` and labelled NOT GATE EVIDENCE with it.

use std::{path::Path, process::Command};

fn repository() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

#[test]
fn the_release_trial_analysis_applies_the_preregistered_rule() {
    let output = Command::new("python3")
        .arg("-B")
        .arg(repository().join("scripts/test-analyze-release-trial.py"))
        .arg("--bin")
        .arg(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(repository())
        .output()
        .expect("python3 runs the analysis tests");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("11 of 11 analysis tests passed."),
        "{stdout}"
    );
}
