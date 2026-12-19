//! A cold agent in an ordinary working directory reaches a receipt naming a
//! case and its retained source by following onboarding, and a successor
//! started in the same directory finds the workspace and its limitation.

use std::{fs, path::Path, process::Command};

use serde_json::Value;

fn investigation(cwd: &Path, args: &[&str]) -> (i32, Value, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value = serde_json::from_str(&stdout).unwrap_or(Value::Null);
    (
        output.status.code().unwrap(),
        value,
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn argv(step: &Value) -> Vec<String> {
    step["argv"]
        .as_array()
        .unwrap()
        .iter()
        .skip(1)
        .map(|part| part.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn onboarding_reaches_a_source_and_case_receipt_in_two_further_calls() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    fs::write(cwd.join("source.txt"), "09:12 driver 4.2 installed\n").unwrap();
    fs::write(cwd.join("NOTES.md"), "").unwrap();

    let (code, onboard, _) = investigation(cwd, &["onboard", "--format", "json"]);
    assert_eq!(code, 0);
    assert_eq!(onboard["state"], "no_workspace");
    let next = onboard["next"].as_array().unwrap();
    assert_eq!(next[0]["kind"], "initialize_workspace");
    assert_eq!(next[1]["kind"], "start_case_with_source");

    let init: Vec<String> = argv(&next[0]);
    let init: Vec<&str> = init.iter().map(String::as_str).collect();
    let (code, initialized, _) = investigation(cwd, &init);
    assert_eq!(code, 0, "{initialized}");
    assert_eq!(initialized["result"], "initialized");
    assert_eq!(
        initialized["import_roots"][0].as_str().unwrap(),
        fs::canonicalize(cwd).unwrap().to_str().unwrap()
    );

    // Fill only the declared unresolved fields of the onboarding template.
    let start: Vec<String> = argv(&next[1])
        .into_iter()
        .map(|part| match part.as_str() {
            "QUESTION" => "What stalled the jobs?".to_owned(),
            "FILE" => "./source.txt".to_owned(),
            _ => part,
        })
        .collect();
    let start: Vec<&str> = start.iter().map(String::as_str).collect();
    let (code, receipt, stderr) = investigation(cwd, &start);
    assert_eq!(code, 0, "{receipt}");
    assert!(stderr.starts_with("command_id: tx-"), "{stderr}");
    let created: Vec<&str> = receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["id"].as_str().unwrap())
        .collect();
    assert!(created.iter().any(|id| id.starts_with("case-")));
    let source = created
        .iter()
        .find(|id| id.starts_with("src-"))
        .copied()
        .unwrap();

    let workspace = cwd.join("casework");
    let (code, observed, _) = investigation(
        cwd,
        &[
            "--workspace",
            workspace.to_str().unwrap(),
            "--actor",
            "agent:investigator",
            "observation",
            "add",
            "Driver 4.2 was installed at 09:12",
            "--source",
            source,
            "--quote",
            "driver 4.2 installed",
            "--limitations",
            r#"["Only one server log was exported."]"#,
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 0, "{observed}");

    // A successor in the same directory uses the workspace (bn-xy53).
    let (code, brief, stderr) = investigation(cwd, &["brief", "--format", "json"]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(brief["evidence"][0]["source_ref"]["id"], source);
    let (code, onboard, _) = investigation(cwd, &["onboard", "--format", "json"]);
    assert_eq!(code, 0);
    assert_eq!(onboard["state"], "case_selected");
    let handoff = onboard["next"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["kind"] == "read_handoff")
        .unwrap();
    let brief: Vec<String> = argv(handoff);
    let brief: Vec<&str> = brief.iter().map(String::as_str).collect();
    let (code, brief, _) = investigation(cwd, &brief);
    assert_eq!(code, 0);
    let evidence = &brief["evidence"][0];
    assert_eq!(evidence["source_ref"]["id"], source);
    assert_eq!(
        evidence["recorded_limitations"][0],
        "Only one server log was exported."
    );
}

#[test]
fn paths_outside_import_roots_explain_the_repair() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    fs::write(cwd.join("source.txt"), "x\n").unwrap();
    let (code, _, _) = investigation(cwd, &["init", "casework", "--no-vault", "--format", "json"]);
    assert_eq!(code, 0);
    let (code, refused, _) = investigation(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            "agent:investigator",
            "start",
            "Q?",
            "--attach",
            "source.txt",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 2);
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.contains("none are configured"), "{message}");
    assert!(message.contains("--import-root"), "{message}");
    let (code, refused, _) = investigation(
        cwd,
        &[
            "init",
            "other",
            "--import-root",
            "missing-directory",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 2);
    assert_eq!(refused["error"]["path"], "--import-root");
    assert!(!cwd.join("other").exists());
}

fn strings(argv: &Value) -> Vec<String> {
    argv.as_array()
        .unwrap()
        .iter()
        .map(|part| part.as_str().unwrap().to_owned())
        .collect()
}

fn run_argv(cwd: &Path, argv: &[String]) -> (i32, Value, String) {
    assert_eq!(argv[0], "investigation");
    let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    investigation(cwd, &args)
}

#[test]
fn an_existing_workspace_gains_an_import_root_through_the_repair() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    fs::write(cwd.join("source.txt"), "09:12 driver 4.2 installed\n").unwrap();
    let (code, initialized, _) =
        investigation(cwd, &["init", "casework", "--no-vault", "--format", "json"]);
    assert_eq!(code, 0);
    assert_eq!(initialized["import_roots"], serde_json::json!([]));
    let pointer = fs::read_to_string(cwd.join("casework/README.txt")).unwrap();
    assert!(pointer.contains("investigation --workspace DIR brief"));
    assert!(!pointer.contains(cwd.to_str().unwrap()));

    let start = [
        "--workspace",
        "casework",
        "--actor",
        "agent:investigator",
        "start",
        "What changed?",
        "--attach",
        "source.txt",
        "--format",
        "json",
    ];
    let (code, refused, _) = investigation(cwd, &start);
    assert_eq!(code, 2, "{refused}");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(!message.contains("investigation.toml"), "{message}");
    let repair = strings(&refused["error"]["repair"]["argv"]);
    assert_eq!(repair[1], "init");
    assert_eq!(repair[3], "--import-root");
    let (code, added, _) = run_argv(cwd, &repair);
    assert_eq!(code, 0, "{added}");
    assert_eq!(added["result"], "import_roots_added");
    assert_eq!(added["workspace_id"], initialized["workspace_id"]);
    let root = fs::canonicalize(cwd).unwrap();
    assert_eq!(
        added["added_import_roots"],
        serde_json::json!([root.to_str().unwrap()])
    );
    let (code, again, _) = run_argv(cwd, &repair);
    assert_eq!(code, 0);
    assert_eq!(again["result"], "already_initialized");
    assert_eq!(again["added_import_roots"], serde_json::json!([]));

    let (code, receipt, _) = investigation(cwd, &start);
    assert_eq!(code, 0, "{receipt}");
    // The JSON receipt's next write is the observation template.
    let step = &receipt["next_write"];
    assert_eq!(step["kind"], "record_observation");
    let template = strings(&step["argv"]);
    assert!(template.contains(&"observation".to_owned()) && template.contains(&"add".to_owned()));
    // bn-36nm: the template names source lines and a caveat.
    for placeholder in ["STATEMENT", "--lines", "N", "--caveat", "LIMITATION"] {
        assert!(template.contains(&placeholder.to_owned()), "{template:?}");
    }
    assert_eq!(
        step["unresolved_fields"],
        serde_json::json!(["STATEMENT", "N", "LIMITATION"])
    );
    let filled: Vec<String> = template
        .into_iter()
        .map(|part| match part.as_str() {
            "STATEMENT" => "Driver 4.2 was installed at 09:12".to_owned(),
            "N" => "1".to_owned(),
            "LIMITATION" => "One log only.".to_owned(),
            _ => part,
        })
        .collect();
    let (code, observed, _) = run_argv(cwd, &filled);
    assert_eq!(code, 0, "{observed}");
    // The v1 receipt list still holds only local reads.
    for step in receipt["next"].as_array().unwrap() {
        assert_eq!(step["kind"], "local_read");
    }
}

#[test]
fn a_missing_relative_attachment_names_the_resolved_path_and_import_roots() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    fs::write(cwd.join("source.txt"), "x\n").unwrap();
    let (code, _, _) = investigation(
        cwd,
        &[
            "init",
            "casework",
            "--no-vault",
            "--import-root",
            ".",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 0);
    let inside = cwd.join("casework");
    let root = fs::canonicalize(cwd).unwrap();
    let (code, refused, _) = investigation(
        &inside,
        &[
            "--actor",
            "agent:investigator",
            "start",
            "Q?",
            "--attach",
            "source.txt",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 2, "{refused}");
    let error = &refused["error"];
    assert_eq!(error["path"], "--attach");
    let resolved = root.join("casework/source.txt");
    assert_eq!(error["actual"]["resolved_path"], resolved.to_str().unwrap());
    assert_eq!(
        error["expected"]["import_roots"],
        serde_json::json!([root.to_str().unwrap()])
    );
    let message = error["message"].as_str().unwrap();
    assert!(message.contains(resolved.to_str().unwrap()), "{message}");
    assert!(message.contains(root.to_str().unwrap()), "{message}");
    let repair = strings(&error["repair"]["argv"]);
    assert!(repair.contains(&root.join("source.txt").to_str().unwrap().to_owned()));
    let (code, receipt, _) = run_argv(&inside, &repair);
    assert_eq!(code, 0, "{receipt}");

    // A file found nowhere has no argv, only the resolved path and roots.
    let (code, refused, _) = investigation(
        &inside,
        &[
            "--actor",
            "agent:investigator",
            "start",
            "Q?",
            "--attach",
            "absent.txt",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 2);
    assert!(refused["error"]["repair"].is_null());
    assert_eq!(
        refused["error"]["actual"]["resolved_path"],
        root.join("casework/absent.txt").to_str().unwrap()
    );
}

/// After `init casework --import-root .`, later commands from the same
/// directory use the one child workspace and say so once in text, as onboard
/// does; two child workspaces stay an error naming both, and --workspace
/// still wins (bn-xy53).
#[test]
fn the_one_child_workspace_is_used_without_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let text = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
            .current_dir(cwd)
            .env_remove("AGENT")
            .env_remove("FORMAT")
            .args(args)
            .output()
            .unwrap();
        (
            output.status.code().unwrap(),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    let (code, _, stderr) = text(&["init", "casework", "--import-root", ".", "--no-vault"]);
    assert_eq!(code, 0, "{stderr}");

    let (code, stdout, stderr) = text(&["case", "list"]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        stdout
            .matches("Workspace: ./casework (found in the working directory)")
            .count(),
        1,
        "{stdout}"
    );
    let (code, stdout, _) = text(&["onboard"]);
    assert_eq!(code, 0);
    assert_eq!(
        stdout.matches("Workspace: ./casework").count(),
        1,
        "{stdout}"
    );
    let (code, value, stderr) = investigation(cwd, &["case", "list", "--format", "json"]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(value["result"], "case_list");

    let (code, _, stderr) = text(&["init", "second", "--no-vault"]);
    assert_eq!(code, 0, "{stderr}");
    let (code, _, stderr) = text(&["case", "list"]);
    assert_eq!(code, 3, "{stderr}");
    assert!(
        stderr.contains("Workspaces exist at ./casework, ./second"),
        "{stderr}"
    );

    let (code, stdout, stderr) = text(&["--workspace", "./second", "case", "list"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(
        !stdout.contains("found in the working directory"),
        "{stdout}"
    );
}

/// With no workspace, start creates ./casework (bn-h5r7): one command from an
/// ordinary directory to a case, its source and the file's numbered lines;
/// without an actor nothing is created.
#[test]
fn start_creates_the_workspace_when_there_is_none() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    fs::write(cwd.join("source.txt"), "boot ok\nretry storm at 14:02\n").unwrap();

    let (code, refused, _) = investigation(
        cwd,
        &[
            "start",
            "Why the storm?",
            "--attach",
            "source.txt",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 2, "{refused}");
    assert_eq!(refused["error"]["path"], "--actor");
    assert!(!cwd.join("casework").exists());

    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .args([
            "start",
            "Why the storm?",
            "--attach",
            "source.txt",
            "--actor",
            "agent:investigator",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.starts_with("workspace  created  "), "{text}");
    assert!(text.contains("  2 | retry storm at 14:02"), "{text}");
    assert!(text.contains("batch - <<'EOF'"), "{text}");
    assert!(!text.contains("\nNext: "), "{text}");
    assert!(cwd.join("casework/investigation.toml").is_file());

    // The created workspace records the actor; a batch needs no --actor, and
    // a pass/fail criterion and a measured comparison need no JSON.
    let workspace = cwd.join("casework");
    let source = text
        .lines()
        .find_map(|line| line.strip_prefix("source  "))
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap()
        .to_owned();
    let lines = format!(
        "o1: observation add 'Storm at 14:02' --source {source} --lines 2 --validity valid --caveat 'One host'\n\
         p1: option add 'Fewer retries' --tradeoff 'More errors'\n\
         k1: option criterion 'No storm' --kind hard --threshold 'No storm in a deploy'\n\
         k2: option criterion 'Peak rate' --kind soft --direction lower --scale 'Requests' --unit 'req/s'\n\
         option compare @p1 --criterion @k1 --outcome meets --reason 'Fewer retries' --evidence @o1\n"
    );
    fs::write(cwd.join("b1.txt"), lines).unwrap();
    let (code, receipt, _) = investigation(
        cwd,
        &[
            "--workspace",
            workspace.to_str().unwrap(),
            "batch",
            "b1.txt",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 0, "{receipt}");
    fs::write(
        cwd.join("b2.txt"),
        "option compare @p1 --criterion @k2 --outcome meets --reason 'Measured' --evidence @o1 --value '120 req/s'\n",
    )
    .unwrap();
    let (code, receipt, _) = investigation(
        cwd,
        &[
            "--workspace",
            workspace.to_str().unwrap(),
            "batch",
            "b2.txt",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, 0, "{receipt}");
}

#[test]
fn start_warns_only_when_the_next_default_actor_differs() {
    fn run(cwd: &Path, agent: Option<&str>, args: &[&str]) -> String {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_investigation"));
        cmd.current_dir(cwd)
            .env_remove("AGENT")
            .env_remove("FORMAT")
            .args(args);
        if let Some(agent) = agent {
            cmd.env("AGENT", agent);
        }
        let output = cmd.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    fs::write(cwd.join("source.txt"), "evidence\n").unwrap();
    let hint = "Repeat --actor on writes to keep this identity. The default differs.";
    let start = [
        "start",
        "Question?",
        "--attach",
        "source.txt",
        "--actor",
        "agent:author",
    ];
    // A new workspace remembers the explicit actor, unless AGENT overrides it.
    assert!(!run(cwd, None, &start).contains(hint));
    assert!(!run(cwd, Some("agent:author"), &start).contains(hint));
    let differing = run(cwd, Some("agent:other"), &start);
    assert!(differing.contains(hint), "{differing}");
    assert!(differing.contains("--actor agent:author"), "{differing}");
    // Run both printed commands as written, including workspace quoting.
    for concise in [false, true] {
        let fresh = tempfile::Builder::new()
            .prefix("agent's case ")
            .tempdir()
            .unwrap();
        fs::write(fresh.path().join("source.txt"), "evidence\n").unwrap();
        let mut args = start.to_vec();
        if concise {
            args.push("--concise");
        }
        let output = run(fresh.path(), Some("agent:other"), &args);
        assert!(output.contains(hint), "{output}");
        let command = output
            .lines()
            .map(|line| line.strip_prefix("Next: ").unwrap_or(line))
            .find(|line| line.starts_with("investigation ") && line.contains(" batch - "))
            .expect("the suggested batch command")
            .split_once(" batch - ")
            .unwrap()
            .0;
        // The program path is a positional parameter, as in help_examples.rs.
        let result = Command::new("/bin/sh")
            .current_dir(fresh.path())
            .env("AGENT", "agent:other")
            .env("FORMAT", "json")
            .arg("-c")
            .arg(format!(
                "binary=$1\ninvestigation() {{ \"$binary\" \"$@\"; }}\n{command} batch - <<'EOF'\nnote add 'A follow-up'\nEOF\n"
            ))
            .args(["start-example", env!("CARGO_BIN_EXE_investigation")])
            .output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let receipt: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(receipt["attribution"]["actor"], "agent:author", "{receipt}");
    }
    // Explicit workspace selection must use that workspace local actor.
    let explicit = [
        "--workspace",
        "casework",
        "start",
        "Question?",
        "--attach",
        "source.txt",
        "--actor",
        "agent:other",
    ];
    assert!(run(cwd, None, &explicit).contains(hint));
    // Existing init actor is the default without AGENT.
    let other = [
        "start",
        "Question?",
        "--attach",
        "source.txt",
        "--actor",
        "agent:other",
    ];
    assert!(run(cwd, None, &other).contains(hint));
    let implicit = ["start", "Question?", "--attach", "source.txt"];
    assert!(!run(cwd, Some("agent:other"), &implicit).contains(hint));
    let json = [
        "start",
        "Question?",
        "--attach",
        "source.txt",
        "--actor",
        "agent:other",
        "--format",
        "json",
    ];
    let output = run(cwd, None, &json);
    assert!(!output.contains(hint));
    assert!(serde_json::from_str::<Value>(&output).is_ok());
}
