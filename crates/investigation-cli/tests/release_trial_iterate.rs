//! The development loop (bn-32dc): `scripts/test-iterate.py`, run against the
//! built binary.
//!
//! The tests check seeded, domain-stratified and nested family subsets and the
//! reserve; whole paired blocks dealt to per-host lanes; the baseline
//! comparison on shared cells with the release-trial analyzer's estimator;
//! refusal of sealed trial and opened bundle paths; and the harness's
//! development-only `--subset-*` plan filters. They then run the loop end to
//! end on the stub backend: lanes that stop on a fake login check and resume
//! by themselves, grading, a saved baseline and a compared second run.

use std::{path::Path, process::Command};

fn repository() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

#[test]
fn the_development_loop_plans_deals_grades_and_compares() {
    let output = Command::new("python3")
        .arg("-B")
        .arg(repository().join("scripts/test-iterate.py"))
        .arg("--bin")
        .arg(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(repository())
        .output()
        .expect("python3 runs the iterate tests");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("56 of 56 iterate tests passed."),
        "{stdout}"
    );
}
