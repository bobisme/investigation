//! Later sealed family sets (W14.01b): `scripts/seal-release-families.py
//! self-test`.
//!
//! The self-test copies the registry and the release directory into a
//! temporary directory and seals throwaway synthetic sets with a throwaway
//! passphrase. It checks that the committed first set is untouched and keeps
//! verifying, that set `s2` seals once under `sets/s2/` with opaque
//! commitments, verifies with and without its key and opens, and that a set
//! reusing registered bytes, a foreign ID, a tampered ciphertext, a stray file
//! or a missing manifest is refused.

use std::{path::Path, process::Command};

use serde_json::Value;

fn repository() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

#[test]
fn a_second_sealed_set_seals_beside_the_first_without_changing_it() {
    let output = Command::new("python3")
        .arg(repository().join("scripts/seal-release-families.py"))
        .arg("self-test")
        .current_dir(repository())
        .output()
        .expect("python3 runs the seal self-test");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "the self-test printed no report ({error}): {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    assert!(output.status.success(), "{report:#}");
    assert_eq!(report["failed"], serde_json::json!([]), "{report:#}");
    assert!(report["checks"].as_u64().unwrap() >= 23, "{report:#}");
}
