use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::Command,
};

use serde_json::{Value, json};

fn run(cwd: &Path, args: &[&str], status: i32) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_READ_ONLY")
        .env("AGENT", "agent:discovery-test")
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        output.status.code(),
        Some(status),
        "{args:?}\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
}

fn discovery(root: &Path, query: &str) -> Value {
    serde_json::from_str(&run(
        root,
        &[
            "discover",
            ".",
            "--query",
            query,
            "--read-only",
            "--format",
            "json",
        ],
        0,
    ))
    .unwrap()
}

#[test]
fn discover_scans_an_explicit_root_including_nested_workspaces_without_writing() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir(&root).unwrap();
    run(&root, &["init", ".", "--no-vault"], 0);
    run(&root, &["case", "new", "Orion pool outage"], 0);
    run(
        &root,
        &["init", "nested/casework", "--nested", "--no-vault"],
        0,
    );
    let nested = root.join("nested/casework");
    run(&nested, &["case", "new", "ORION POOL availability"], 0);
    run(temp.path(), &["init", "outside", "--no-vault"], 0);
    symlink(temp.path().join("outside"), root.join("alias")).unwrap();

    for name in [
        ".hidden",
        "cache",
        "state",
        "exports",
        "target",
        "node_modules",
    ] {
        let skipped = root.join(name).join("ignore-me");
        fs::create_dir_all(&skipped).unwrap();
        fs::write(skipped.join("investigation.toml"), "invalid").unwrap();
    }
    fs::remove_dir_all(nested.join("cache")).unwrap();
    let found = discovery(&root, "orion, pool");
    assert_eq!(found["complete"], true);
    let workspaces = found["workspaces"].as_array().unwrap();
    assert_eq!(workspaces.len(), 2, "{found}");
    for (workspace, path) in workspaces.iter().zip([&root, &nested]) {
        assert_eq!(workspace["status"], "readable");
        assert_eq!(workspace["path"], path.to_str().unwrap());
        let case = &workspace["cases"][0];
        assert_eq!(case["matches"][0]["kind"], "case_title");
        assert_eq!(case["brief_argv"][2], workspace["path"]);
        assert_eq!(case["brief_argv"][4], case["case_id"]);
        assert_eq!(case["brief_argv"][7], "orientation");
    }
    assert!(!nested.join("cache").exists(), "discover created a cache");
    assert_eq!(
        discovery(&root, "missing")["workspaces"][0]["cases"],
        json!([])
    );
    assert_eq!(
        discovery(&root, "orio")["workspaces"][0]["cases"],
        json!([])
    );

    let text = run(&root, &["discover", "."], 0);
    assert!(text.contains(nested.to_str().unwrap()), "{text}");
    assert!(text.contains("ORION POOL availability"), "{text}");
    assert_eq!(
        discovery(&nested, "pool")["workspaces"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    run(&root, &["discover", "alias"], 2);
}

#[test]
fn discover_distinguishes_invalid_workspaces_and_an_incomplete_scan() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    run(root, &["init", "journal", "--no-vault"], 0);
    let journal = root.join("journal");
    run(&journal, &["case", "new", "Private diagnostic bait"], 0);
    let case = fs::read_dir(journal.join("state/cases"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let event = fs::read_dir(case.join("events"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::set_permissions(&event, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(event, "private journal input").unwrap();
    fs::create_dir(root.join("marker")).unwrap();
    fs::write(
        root.join("marker/investigation.toml"),
        "private marker input",
    )
    .unwrap();
    let too_deep = root.join("a/b/c/d/e/f/g/h/i");
    fs::create_dir_all(&too_deep).unwrap();
    fs::write(too_deep.join("investigation.toml"), "").unwrap();

    let raw = run(root, &["discover", ".", "--format", "json"], 0);
    for secret in [
        "private journal input",
        "private marker input",
        "Private diagnostic bait",
    ] {
        assert!(!raw.contains(secret), "{raw}");
    }
    let found: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(found["complete"], false);
    assert_eq!(found["depth_limited"], true);
    let workspaces = found["workspaces"].as_array().unwrap();
    assert_eq!(workspaces.len(), 2);
    assert_eq!(workspaces[0]["status"], "unreadable");
    assert_eq!(workspaces[0]["stage"], "journal");
    assert_eq!(workspaces[1]["status"], "unreadable");
    assert_eq!(workspaces[1]["stage"], "layout");
}

#[test]
fn discover_matches_conclusions_and_hides_restricted_cases() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    run(
        root,
        &[
            "init",
            ".",
            "--no-vault",
            "--import-root",
            root.to_str().unwrap(),
        ],
        0,
    );
    fs::write(root.join("sample.txt"), "10 requests failed.\n").unwrap();
    let started: Value = serde_json::from_str(&run(
        root,
        &[
            "start",
            "Why did requests fail?",
            "--attach",
            "sample.txt",
            "--json",
        ],
        0,
    ))
    .unwrap();
    let id = |receipt: &Value, prefix: &str| {
        receipt["created"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|created| created["id"].as_str())
            .find(|id| id.starts_with(prefix))
            .unwrap()
            .to_owned()
    };
    let source = id(&started, "src-");
    let observation: Value = serde_json::from_str(&run(
        root,
        &[
            "observation",
            "add",
            "The log reports ten failed requests.",
            "--source",
            &source,
            "--lines",
            "1",
            "--json",
        ],
        0,
    ))
    .unwrap();
    run(
        root,
        &[
            "conclusion",
            "add",
            "Overlapping retries caused the queue to overflow.",
            "--support",
            &id(&observation, "obs-"),
            "--scope",
            "The sample log",
        ],
        0,
    );
    let receipt: Value = serde_json::from_str(&run(
        root,
        &[
            "case",
            "new",
            "Overlapping retries, confidential detail",
            "--json",
        ],
        0,
    ))
    .unwrap();
    let private = id(&receipt, "case-");
    let raise = json!({
        "schema_version": "inv.command.v1", "actor": "agent:discovery-test",
        "case_id": private, "command_id": "private-case", "preconditions": [],
        "operations": [{"op": "classification.raise", "payload": {
            "subject_ref": {"id": private, "revision": 1},
            "level": "restricted", "reason": "The title is confidential."
        }}]
    });
    fs::write(root.join("private.json"), raise.to_string()).unwrap();
    run(root, &["record", "--input", "private.json", "--json"], 0);

    let found = discovery(root, "overlapping retry");
    assert_eq!(found["workspaces"][0]["cases"], json!([]));
    let found = discovery(root, "OVERLAPPING RETRIES");
    let cases = found["workspaces"][0]["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1, "{found}");
    assert_eq!(cases[0]["matches"][0]["kind"], "conclusion");
    assert_eq!(cases[0]["matches"][0]["field"], "statement");
    assert!(
        cases[0]["matches"][0]["excerpt"]
            .as_str()
            .unwrap()
            .contains("overflow")
    );
    assert!(!found.to_string().contains(&private));
    assert_eq!(
        discovery(root, "confidential")["workspaces"][0]["cases"],
        json!([])
    );
    assert_eq!(
        discovery(root, "ten failed")["workspaces"][0]["cases"],
        json!([])
    );
}
