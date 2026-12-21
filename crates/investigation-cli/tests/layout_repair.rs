use std::{
    fs::{self, OpenOptions},
    os::unix::fs::{MetadataExt, symlink},
    path::Path,
    process::Command,
};

use serde_json::Value;

const REPAIR: &[&str] = &["workspace", "repair", "layout"];
const APPLY: &[&str] = &["workspace", "repair", "layout", "--apply"];
const COORDINATION: &str = "state/locks/commit.lock";
const QUESTION: &[&str] = &[
    "--actor",
    "agent:test",
    "question",
    "add",
    "What changed in the checkout?",
];

fn run(root: &Path, args: &[&str]) -> (bool, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(root)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_READ_ONLY")
        .env("INVESTIGATION_LOCK_WAIT_MS", "50")
        .args(args)
        .arg("--format")
        .arg("json")
        .output()
        .unwrap();
    let value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "{args:?}: {error}; stdout: {}; stderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (output.status.success(), value)
}

fn ok(root: &Path, args: &[&str]) -> Value {
    let (success, result) = run(root, args);
    assert!(success, "{args:?}: {result}");
    result
}

fn init_case(root: &Path) -> String {
    ok(root, &["init", "."]);
    let case = ok(
        root,
        &["--actor", "agent:test", "case", "new", "How did it break?"],
    );
    case["created"][0]["id"].as_str().unwrap().to_owned()
}

#[test]
fn layout_repair_is_explicit_and_restores_writes_to_an_existing_case() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let case = init_case(root);
    let case_dir = root.join("state/cases").join(&case);
    let first_event = case_dir.join("events/000000000001.json");
    let before = fs::read(&first_event).unwrap();
    let case_lock = format!("state/cases/{case}/commit.lock");
    for lock in [COORDINATION, &case_lock] {
        fs::remove_file(root.join(lock)).unwrap();
    }
    for dir in [
        "state/locks",
        "state/events",
        "state/staging",
        "state/tmp",
        "vault/Notes",
    ] {
        fs::remove_dir(root.join(dir)).unwrap();
    }
    let cache = root.join("cache");
    fs::rename(&cache, root.join("saved-cache")).unwrap();
    fs::create_dir(&cache).unwrap();
    assert!(!run(root, &["case", "list"]).0, "a read needs coordination");
    assert!(!run(root, QUESTION).0, "a write must not fix missing paths");
    let preview = ok(root, &["--read-only", "workspace", "repair", "layout"]);
    assert_eq!(preview["applied"], false, "{preview}");
    assert_eq!(
        preview["locks"],
        serde_json::json!([case_lock, COORDINATION])
    );
    assert_eq!(
        preview["directories"],
        serde_json::json!([
            "state/events",
            "state/staging",
            "state/locks",
            "state/tmp",
            "vault/Notes"
        ])
    );
    assert!(
        preview["warnings"][0]
            .as_str()
            .unwrap()
            .contains("Stop all processes"),
        "{preview}"
    );
    let preview_text = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(root)
        .args(REPAIR)
        .args(["--format", "text"])
        .output()
        .unwrap();
    assert!(preview_text.status.success());
    assert!(String::from_utf8_lossy(&preview_text.stdout).contains("Stop all processes"));
    let (success, refused) = run(
        root,
        &["--read-only", "workspace", "repair", "layout", "--apply"],
    );
    assert!(!success);
    assert!(
        refused.to_string().contains("READ_ONLY_REFUSED"),
        "{refused}"
    );
    assert!(!root.join("state/locks").exists());
    assert!(!root.join(&case_lock).exists());
    assert!(fs::read_dir(&cache).unwrap().next().is_none());

    let applied = ok(root, APPLY);
    assert_eq!(applied["applied"], true, "{applied}");
    assert_eq!(applied["locks"], preview["locks"]);
    assert_eq!(applied["directories"], preview["directories"]);
    let coordination_inode = fs::metadata(root.join(COORDINATION)).unwrap().ino();
    let case_inode = fs::metadata(root.join(&case_lock)).unwrap().ino();
    let again = ok(root, APPLY);
    assert_eq!(again["locks"], serde_json::json!([]));
    assert_eq!(again["directories"], serde_json::json!([]));
    assert_eq!(
        fs::metadata(root.join(COORDINATION)).unwrap().ino(),
        coordination_inode
    );
    assert_eq!(
        fs::metadata(root.join(&case_lock)).unwrap().ino(),
        case_inode
    );

    ok(root, &["workspace", "check"]);
    ok(root, QUESTION);
    assert_eq!(fs::read(first_event).unwrap(), before);
    assert!(case_dir.join("events/000000000002.json").is_file());
}

#[test]
fn layout_repair_respects_the_existing_coordination_lock() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let case = init_case(root);
    let lock_path = root.join(COORDINATION);
    fs::write(&lock_path, b"existing lock").unwrap();
    let inode = fs::metadata(&lock_path).unwrap().ino();
    let guard = OpenOptions::new().write(true).open(&lock_path).unwrap();
    guard.lock().unwrap();
    let case_lock = root.join("state/cases").join(case).join("commit.lock");
    fs::remove_file(&case_lock).unwrap();
    for args in [REPAIR, APPLY] {
        let (success, result) = run(root, args);
        assert!(!success, "{result}");
        assert!(result.to_string().contains("WORKSPACE_BUSY"), "{result}");
        assert!(!case_lock.exists());
    }
    drop(guard);
    ok(root, APPLY);
    assert_eq!(fs::metadata(&lock_path).unwrap().ino(), inode);
    assert_eq!(fs::read(lock_path).unwrap(), b"existing lock");
    assert!(case_lock.is_file());
}

#[test]
fn layout_repair_refuses_damage_and_redirects_before_creating_paths() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let case = init_case(root);
    let case_dir = root.join("state/cases").join(case);
    let events = case_dir.join("events");
    let scratch = tempfile::tempdir().unwrap();
    let real_events = scratch.path().join("events");
    fs::rename(&events, &real_events).unwrap();
    fs::remove_file(root.join(COORDINATION)).unwrap();
    fs::remove_dir(root.join("state/tmp")).unwrap();
    for target in [None, Some(&real_events)] {
        if let Some(target) = target {
            symlink(target, &events).unwrap();
        }
        let (success, result) = run(root, APPLY);
        assert!(!success, "{result}");
        assert!(result.to_string().contains("events"), "{result}");
        assert!(!root.join(COORDINATION).exists());
        assert!(!root.join("state/tmp").exists());
    }
    fs::remove_file(&events).unwrap();
    fs::rename(real_events, &events).unwrap();

    let first_event = events.join("000000000001.json");
    fs::remove_file(first_event).unwrap();
    let (success, result) = run(root, APPLY);
    assert!(!success, "{result}");
    assert!(result.to_string().contains("incomplete"), "{result}");
    assert!(!root.join(COORDINATION).exists());
}

#[test]
fn layout_repair_rejects_symlinked_config_marker_and_locks() {
    for relative in ["investigation.toml", "state/workspace.json", COORDINATION] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        init_case(root);
        let path = root.join(relative);
        let original = root.join("saved");
        fs::rename(&path, &original).unwrap();
        symlink(&original, &path).unwrap();
        let missing = root.join("state/tmp");
        fs::remove_dir(&missing).unwrap();
        let (success, result) = run(root, APPLY);
        assert!(!success, "{result}");
        assert!(result.to_string().contains("symbolic link"), "{result}");
        assert!(!missing.exists());
        assert!(path.symlink_metadata().unwrap().is_symlink());
    }
}

#[test]
fn layout_repair_refuses_a_wrong_type_instead_of_replacing_it() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let case = init_case(root);
    fs::remove_file(root.join(COORDINATION)).unwrap();
    let case_lock = root.join("state/cases").join(case).join("commit.lock");
    fs::remove_file(&case_lock).unwrap();
    fs::create_dir(&case_lock).unwrap();
    let (success, result) = run(root, APPLY);
    assert!(!success, "{result}");
    assert!(
        result.to_string().contains("expected a regular file"),
        "{result}"
    );
    assert!(case_lock.is_dir());
    assert!(!root.join(COORDINATION).exists());
}

#[test]
fn layout_repair_keeps_missing_staging_as_an_error_for_unfinalized_capture() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    ok(root, &["init", "."]);
    fs::write(
        root.join("begin.json"),
        serde_json::json!({
            "key": "missing-staging/begin",
            "actor": "agent:test",
            "producer": {"name": "layout-repair-test", "version": "0.1.0"},
            "external_run_id": "missing-staging",
            "intent": {"label": "staging test"},
            "case": {"kind": "new_record_case", "title": "Missing capture data"}
        })
        .to_string(),
    )
    .unwrap();
    ok(root, &["capture", "begin", "--input", "begin.json"]);

    let staging = root.join("state/staging");
    let tmp = root.join("state/tmp");
    let cache = root.join("cache");
    fs::rename(&staging, root.join("saved-staging")).unwrap();
    fs::remove_dir(&tmp).unwrap();
    fs::rename(&cache, root.join("saved-cache")).unwrap();
    fs::create_dir(&cache).unwrap();
    for args in [REPAIR, APPLY] {
        let (success, result) = run(root, args);
        assert!(!success, "{result}");
        assert!(
            result.to_string().contains("CAPTURE_STAGING_ROOT_MISSING"),
            "{result}"
        );
        assert!(!staging.exists());
        assert!(!tmp.exists());
        assert!(fs::read_dir(&cache).unwrap().next().is_none());
    }
    let (success, check) = run(root, &["workspace", "check"]);
    assert!(!success, "{check}");
    assert!(
        check.to_string().contains("CAPTURE_STAGING_ROOT_MISSING"),
        "{check}"
    );
    assert!(
        !check.to_string().contains("CAPTURE_STAGING_UNALLOCATED"),
        "{check}"
    );

    fs::remove_file(root.join(COORDINATION)).unwrap();
    let (success, result) = run(root, APPLY);
    assert!(!success, "{result}");
    assert!(
        result.to_string().contains("CAPTURE_STAGING_ROOT_MISSING"),
        "{result}"
    );
    assert!(!staging.exists());
    assert!(!tmp.exists());
    assert!(!root.join(COORDINATION).exists());
}
