//! The core commands work with no network. Each runs in a new network
//! namespace, where not even loopback is up, with a cleared environment.
//!
//! The test needs util-linux `unshare` and unprivileged user namespaces. It
//! fails, and does not skip, where it cannot make the namespace.

use std::{fs, path::Path, process::Command};

use serde_json::Value;

/// `program` in a new network namespace, as the current user.
fn isolated(cwd: &Path, program: &str) -> Command {
    let mut command = Command::new("unshare");
    command
        .args(["--user", "--map-current-user", "--net", "--", program])
        .current_dir(cwd)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", cwd);
    command
}

fn require_isolation(cwd: &Path) {
    let help = "cannot prove the commands work offline: `unshare --user --net` does not run \
                here. Install util-linux and allow unprivileged user namespaces (Ubuntu 24.04: \
                sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0)";
    let output = isolated(cwd, "readlink")
        .arg("/proc/self/ns/net")
        .output()
        .unwrap_or_else(|error| panic!("{help}: {error}"));
    assert!(
        output.status.success(),
        "{help}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let inside = String::from_utf8(output.stdout).unwrap();
    let host = fs::read_link("/proc/self/ns/net").unwrap();
    assert_ne!(inside.trim(), host.to_str().unwrap(), "{help}");
}

fn investigation(cwd: &Path, args: &[&str]) -> Value {
    let output = isolated(cwd, env!("CARGO_BIN_EXE_investigation"))
        .args(args)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn a_case_is_recorded_read_and_checked_with_no_network() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    require_isolation(cwd);
    fs::write(cwd.join("source.txt"), "09:12 driver 4.2 installed\n").unwrap();

    investigation(cwd, &["init", "casework", "--import-root", "."]);
    let receipt = investigation(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            "agent:investigator",
            "start",
            "What stalled the jobs?",
            "--attach",
            "source.txt",
        ],
    );
    let source = receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|change| change["id"].as_str())
        .find(|id| id.starts_with("src-"))
        .unwrap();
    investigation(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            "agent:investigator",
            "observation",
            "add",
            "Driver 4.2 was installed at 09:12",
            "--source",
            source,
            "--quote",
            "driver 4.2 installed",
        ],
    );
    let brief = investigation(cwd, &["--workspace", "casework", "brief"]);
    assert_eq!(brief["evidence"][0]["source_ref"]["id"], source);
    investigation(cwd, &["--workspace", "casework", "workspace", "check"]);
}
