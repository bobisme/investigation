//! The finishing task (bn-3oq3): `scripts/test-grade-finish-report.py`, run
//! against the built binary.
//!
//! The rule-based grader reads a final report in either arm's shape and
//! checks (a) the case is closed and the report current, (b) the answer meets
//! the family key, (c) every quoted Evidence citation round-trips to the
//! original document's lines, and (d) every rival the answer does not hold is
//! named with what ruled it out. Hand-made reports (good, wrong answer,
//! broken citation, unnamed rival, draft, stale) each fail only their own
//! criterion; every planned development key grades its reference answers; a
//! case closed through the binary and exported with `--require-final`
//! passes; a draft is graded on (b)-(d) and its status honesty recorded
//! (bn-1j6s); a report the closer writes from `report draft`, checks,
//! submits and exports as web (bn-3dv5) is read by the same rules and passes;
//! and the harness plans, runs and grades both finishing tasks (`finish` with
//! the review loop, `finish-solo` without; bn-2ode, bn-1j6s) on the stub
//! backend.

use std::{path::Path, process::Command};

fn repository() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

#[test]
fn the_finishing_grader_reads_both_arms_reports() {
    let output = Command::new("python3")
        .arg("-B")
        .arg(repository().join("scripts/test-grade-finish-report.py"))
        .arg("--bin")
        .arg(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(repository())
        .output()
        .expect("python3 runs the finishing grader tests");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("137 of 137 finishing grader tests passed."),
        "{stdout}"
    );
}
