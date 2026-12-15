//! Gaps closed by the CLI conventions audit (docs/cli-conventions-audit.md).

use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:conventions-test";

fn invoke(cwd: &Path, args: &[&str], env: &[(&str, &str)], stdin: &[u8]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_investigation"));
    command
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .envs(env.iter().copied())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut process = command.spawn().unwrap();
    process.stdin.take().unwrap().write_all(stdin).unwrap();
    process.wait_with_output().unwrap()
}

fn json(cwd: &Path, args: &[&str], exit: i32) -> Value {
    let output = invoke(cwd, &[&["--format", "json"], args].concat(), &[], b"");
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn text(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn pretty_is_accepted_everywhere_text_is_and_renders_the_same_text() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let reference = invoke(cwd, &["schema", "--list", "--format", "text"], &[], b"");
    assert_eq!(reference.status.code(), Some(0));
    for (args, env) in [
        (vec!["schema", "--list", "--format", "pretty"], vec![]),
        (vec!["schema", "--list", "--format=pretty"], vec![]),
        (vec!["--format", "pretty", "schema", "--list"], vec![]),
        (vec!["schema", "--list"], vec![("FORMAT", "pretty")]),
        (
            vec!["schema", "--list", "--format", "pretty"],
            vec![("FORMAT", "json")],
        ),
    ] {
        let output = invoke(cwd, &args, &env, b"");
        assert_eq!(output.status.code(), Some(0), "{args:?} {output:?}");
        assert_eq!(text(&output), text(&reference), "{args:?}");
        assert!(!text(&output).contains('\u{1b}'));
    }
    // The last explicit format wins, also across pretty and json.
    let output = invoke(
        cwd,
        &["schema", "--list", "--format", "pretty", "--json"],
        &[],
        b"",
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["result"], "schema_list");
}

#[test]
fn version_subcommand_matches_the_version_flag_and_stays_out_of_help() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let flag = invoke(cwd, &["--version"], &[], b"");
    let command = invoke(cwd, &["version"], &[], b"");
    assert_eq!(command.status.code(), Some(0));
    assert_eq!(text(&command), text(&flag));
    assert_eq!(json(cwd, &["version"], 0), json(cwd, &["--version"], 0));
    assert_eq!(json(cwd, &["version"], 0)["result"], "version");
    let help = json(cwd, &["--help"], 0);
    assert!(!help["help"].as_str().unwrap().contains("\n  version "));
}

#[test]
fn a_refused_argument_points_at_the_help_of_the_subcommand_it_was_given_to() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let help = |path: &[&str]| {
        let mut argv = vec!["investigation"];
        argv.extend(path);
        argv.extend(["--help", "--format", "json"]);
        json!(argv)
    };
    for (args, path) in [
        (
            vec!["workspace", "doctor", "--fix"],
            vec!["workspace", "doctor"],
        ),
        (
            vec!["--workspace", "vault", "vault", "render", "--bogus"],
            vec!["vault", "render"],
        ),
        (
            vec!["--case=case_0", "workspace", "repair", "staging", "--bogus"],
            vec!["workspace", "repair", "staging"],
        ),
        (vec!["case", "new", "--bogus"], vec!["case", "new"]),
        (vec!["typo", "--bogus"], vec![]),
        (vec!["--bogus", "--", "doctor"], vec![]),
    ] {
        let failure = json(cwd, &args, 2);
        assert_eq!(failure["error"]["code"], "INVALID_INPUT", "{args:?}");
        assert_eq!(failure["error"]["repair"]["argv"], help(&path), "{args:?}");
    }
}

#[test]
fn error_text_is_punctuated_and_names_the_os_reason_not_a_debug_dump() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let failure = json(cwd, &["next"], 3);
    let message = failure["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("up to the filesystem root. Run investigation init PATH"),
        "{message}"
    );

    json(
        cwd,
        &["init", "work", "--no-vault", "--import-root", "."],
        0,
    );
    let created = json(
        cwd,
        &[
            "--workspace",
            "work",
            "--actor",
            ACTOR,
            "case",
            "new",
            "Conventions",
            "--command-id",
            "case-1",
        ],
        0,
    );
    let case = created["created"][0]["id"].as_str().unwrap().to_owned();
    let manifest = json!({
        "schema_version": "inv.ingest.v1", "command_id": "ingest-1", "actor": ACTOR,
        "case_id": case, "source": {"title": "missing", "format": "text/plain"},
        "paths": ["missing.txt"],
    });
    let output = invoke(
        cwd,
        &["--workspace", "work", "source", "ingest", "--input", "-"],
        &[],
        manifest.to_string().as_bytes(),
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("No such file or directory"), "{stderr}");
    assert!(!stderr.contains("Os {"), "{stderr}");

    // A failure at the document root has no empty ": " path prefix.
    let output = invoke(
        cwd,
        &["--workspace", "work", "source", "ingest", "--input", "-"],
        &[],
        b"not json",
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stderr.starts_with(':'), "{stderr}");
}

#[test]
fn an_unknown_record_id_repairs_to_the_case_brief() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    json(cwd, &["init", "work", "--no-vault"], 0);
    let created = json(
        cwd,
        &[
            "--workspace",
            "work",
            "--actor",
            ACTOR,
            "case",
            "new",
            "Conventions",
            "--command-id",
            "case-1",
        ],
        0,
    );
    let case = created["created"][0]["id"].as_str().unwrap();
    let unknown = "obs-68tk0gpw";
    for (command, selector, exit) in [
        ("show", unknown, 3),
        ("explain", unknown, 3),
        ("show", "obs_nothex", 2),
    ] {
        let failure = json(
            cwd,
            &["--workspace", "work", "--case", case, command, selector],
            exit,
        );
        let argv = failure["error"]["repair"]["argv"].as_array().unwrap();
        let tail: Vec<_> = argv.iter().rev().take(4).rev().collect();
        assert_eq!(
            tail,
            [case, "brief", "--format", "json"]
                .map(|part| json!(part))
                .iter()
                .collect::<Vec<_>>(),
            "{command} {selector}: {failure}"
        );
    }
}

#[test]
fn a_text_receipt_for_a_retry_says_already_committed() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    json(cwd, &["init", "work", "--no-vault"], 0);
    let args = [
        "--workspace",
        "work",
        "--actor",
        ACTOR,
        "case",
        "new",
        "Retry",
        "--command-id",
        "case-1",
        "--format",
        "text",
    ];
    let first = text(&invoke(cwd, &args, &[], b""));
    let retry = text(&invoke(cwd, &args, &[], b""));
    let first_line = first.lines().next().unwrap();
    assert!(first_line.starts_with("tx-") && !first_line.contains("already_committed"));
    assert_eq!(
        retry.lines().next().unwrap(),
        format!("{first_line}  already_committed")
    );
}

/// W17.03 help-only arm: a successor ran `cd casework` and then
/// `--workspace ./casework`, was told to run init, and nested a second
/// workspace. The refusal now names the enclosing workspace instead.
#[test]
fn a_relative_workspace_from_inside_a_workspace_names_the_enclosing_one() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path().canonicalize().unwrap();
    let output = invoke(&cwd, &["init", "casework", "--no-vault"], &[], b"");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let inside = cwd.join("casework");
    let root = inside.display().to_string();
    let failure = json(&inside, &["--workspace", "./casework", "brief"], 3);
    assert_eq!(failure["error"]["code"], "WORKSPACE_REQUIRED");
    let message = failure["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(&format!("inside the workspace {root}")),
        "{message}"
    );
    assert!(!message.contains("Run investigation init"), "{message}");
    assert_eq!(
        failure["error"]["repair"]["argv"],
        json!([
            "investigation",
            "--workspace",
            root,
            "onboard",
            "--format",
            "json"
        ])
    );
    // Outside any workspace the advice is unchanged.
    let elsewhere = json(&cwd, &["--workspace", "./nope", "brief"], 3);
    assert!(
        elsewhere["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Run investigation init PATH")
    );
}

/// W17.03: agents passed prose to `--limitations`; help and the refusal now
/// say that the value is a JSON array of strings and show one.
#[test]
fn a_string_list_flag_says_it_takes_a_json_array_of_strings() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let help = invoke(cwd, &["observation", "add", "--help"], &[], b"");
    assert!(
        text(&help).contains(
            r#"limitations: a JSON array of strings, for example '["first item","second item"]'"#
        ),
        "{help:?}"
    );
    let refused = invoke(
        cwd,
        &[
            "observation",
            "add",
            "x",
            "--source",
            "src_1",
            "--limitations",
            "only one log",
        ],
        &[],
        b"",
    );
    assert_eq!(refused.status.code(), Some(2));
    let stderr = String::from_utf8(refused.stderr).unwrap();
    assert!(
        stderr.contains("value must be a JSON array of strings"),
        "{stderr}"
    );
}

/// W17.03: most refused quotes in the first-use runs held a typed `\n` for a
/// line break; the refusal now says so.
#[test]
fn a_quote_with_a_typed_newline_is_explained() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    std::fs::write(cwd.join("two.txt"), "line one\nline two\n").unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
        &[],
        b"",
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    let started = json(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "start",
            "Q",
            "--attach",
            "two.txt",
            "--command-id",
            "start-1",
        ],
        0,
    );
    let source = started["items"][0]["source_id"].as_str().unwrap();
    for (key, quote, advice) in [
        ("q1", r"line one\nline two", "typed \\n"),
        (
            "q2",
            "line one line two",
            "do not shorten, reword or join lines",
        ),
    ] {
        let failure = json(
            cwd,
            &[
                "--workspace",
                "casework",
                "--actor",
                ACTOR,
                "observation",
                "add",
                "x",
                "--source",
                source,
                "--quote",
                quote,
                "--command-id",
                key,
            ],
            2,
        );
        let message = failure["error"]["message"].as_str().unwrap();
        assert!(
            message.starts_with("OBSERVATION_TEXT_QUOTE_NOT_FOUND"),
            "{message}"
        );
        assert!(message.contains(advice), "{message}");
    }
}

/// W17.03: an investigator in the import root passed `--attach ../source.txt`;
/// the refusal now names the file of that name in the import root and repairs
/// to it.
#[test]
fn a_wrong_relative_attachment_repairs_to_the_file_in_the_import_root() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path().canonicalize().unwrap();
    std::fs::write(cwd.join("source.txt"), "one line\n").unwrap();
    let init = invoke(
        &cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
        &[],
        b"",
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    let failure = json(
        &cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "start",
            "Q",
            "--attach",
            "../source.txt",
            "--command-id",
            "start-1",
        ],
        2,
    );
    let found = cwd.join("source.txt").display().to_string();
    let message = failure["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(&format!("The file exists at {found}.")),
        "{message}"
    );
    let argv = failure["error"]["repair"]["argv"].as_array().unwrap();
    assert!(argv.iter().any(|arg| arg == &json!(found)), "{argv:?}");
}

/// W17.03: help-only agents passed prose where the command goes, then spent
/// a call on --help. The refusal now shows the two first-use steps; an
/// unknown single word points at the operations.
#[test]
fn prose_in_the_command_position_is_answered_with_the_first_steps() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let prose = json(cwd, &["Initial discovery of the source"], 2);
    let message = prose["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("takes a command first, not free text"),
        "{message}"
    );
    assert!(
        message.contains("investigation start 'QUESTION' --attach FILE --actor agent:investigator"),
        "{message}"
    );
    // With no workspace near, the repair is the first step itself (bn-gef3);
    // beside a workspace it is onboard, which names that workspace's next step.
    assert_eq!(
        prose["error"]["repair"]["argv"],
        json!([
            "investigation",
            "init",
            "./casework",
            "--actor",
            "agent:investigator",
            "--no-vault",
            "--import-root",
            ".",
            "--format",
            "json"
        ])
    );
    std::fs::create_dir(cwd.join("casework")).unwrap();
    std::fs::write(cwd.join("casework/investigation.toml"), "").unwrap();
    let beside = json(cwd, &["Initial discovery of the source"], 2);
    assert_eq!(
        beside["error"]["repair"]["argv"],
        json!(["investigation", "onboard", "--format", "json"])
    );
    // An unknown word points at the noun commands and record; its repair stays the root help.
    for word in ["hypothesize", "obseve"] {
        let refused = json(cwd, &[word], 2);
        let message = refused["error"]["message"].as_str().unwrap();
        assert!(message.contains("batch FILE writes several"), "{message}");
        assert_eq!(
            refused["error"]["repair"]["argv"],
            json!(["investigation", "--help", "--format", "json"])
        );
    }
    // A group's unknown subcommand is unchanged: its own help.
    let group = json(cwd, &["case", "bogus"], 2);
    assert_eq!(
        group["error"]["repair"]["argv"],
        json!(["investigation", "case", "--help", "--format", "json"])
    );
}

#[test]
fn record_reads_point_to_top_level_show_and_keep_selectors() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let cases = [
        (
            vec![
                "--workspace",
                "casework",
                "--case",
                "case-5x3",
                "conclusion",
                "show",
                "concl-t7n",
            ],
            vec![
                "investigation",
                "--format",
                "json",
                "--workspace",
                "casework",
                "--case",
                "case-5x3",
                "show",
                "concl-t7n",
            ],
        ),
        (
            vec!["inspect", "concl-t7n"],
            vec!["investigation", "--format", "json", "show", "concl-t7n"],
        ),
        (
            vec!["conclusion", "view", "concl-t7n"],
            vec!["investigation", "--format", "json", "show", "concl-t7n"],
        ),
        (
            vec!["--workspace", "inspect", "inspect", "concl-t7n"],
            vec![
                "investigation",
                "--format",
                "json",
                "--workspace",
                "inspect",
                "show",
                "concl-t7n",
            ],
        ),
        (
            vec!["source", "show", "src-a"],
            vec!["investigation", "--format", "json", "show", "src-a"],
        ),
        (
            vec!["question", "show", "q-a"],
            vec!["investigation", "--format", "json", "show", "q-a"],
        ),
    ];
    for (args, expected) in cases {
        let refused = json(cwd, &args, 2);
        let message = refused["error"]["message"].as_str().unwrap();
        let id = expected.last().unwrap();
        let hint = format!("To read one record: investigation show {id}");
        assert!(message.contains(&hint), "{message}");
        assert_eq!(refused["error"]["repair"]["argv"], json!(expected));
    }
    let output = invoke(cwd, &["conclusion", "get", "concl-t7n"], &[], b"");
    assert_eq!(output.status.code(), Some(2));
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(
        message.contains("To read one record: investigation show concl-t7n"),
        "{message}"
    );
    assert!(
        message.contains("investigation show concl-t7n"),
        "{message}"
    );

    let output = invoke(cwd, &["inspect", "concl-t7n"], &[], b"");
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(
        message.contains("To read one record: investigation show concl-t7n"),
        "{message}"
    );

    let selector_value = json(cwd, &["--workspace", "inspect"], 2);
    assert!(
        !selector_value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("To read one record")
    );
    for args in [vec!["conclusion", "show"], vec!["case", "show", "case-5x3"]] {
        let refused = json(cwd, &args, 2);
        assert!(
            !refused["error"]["message"]
                .as_str()
                .unwrap()
                .contains("To read one record")
        );
    }
}

/// W17.03: an init repaired from a non-empty directory names an example actor
/// when the call named none, so the next start is not refused.
#[test]
fn an_init_repair_names_an_actor_when_the_call_named_none() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path().canonicalize().unwrap();
    std::fs::write(cwd.join("source.txt"), "one line\n").unwrap();
    let root = cwd.display().to_string();
    let refused = json(&cwd, &["init", "--workspace", &root], 2);
    let argv = refused["error"]["repair"]["argv"].as_array().unwrap();
    let tail: Vec<_> = argv[argv.len() - 2..].to_vec();
    assert_eq!(
        tail,
        vec![json!("--actor"), json!("agent:investigator")],
        "{argv:?}"
    );
    let named = json(
        &cwd,
        &["init", "--workspace", &root, "--actor", "agent:me"],
        2,
    );
    let argv = named["error"]["repair"]["argv"].as_array().unwrap();
    assert_eq!(
        argv.iter().filter(|arg| *arg == "--actor").count(),
        1,
        "{argv:?}"
    );
}

/// W17.03: source lines that start with "- " were refused as unknown flags
/// when passed as TEXT or --quote, and agents looped on the refusal.
#[test]
fn text_values_may_start_with_a_hyphen() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    std::fs::write(cwd.join("dash.txt"), "- Each line here\nplain line\n").unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
        &[],
        b"",
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    let started = json(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "start",
            "Q",
            "--attach",
            "dash.txt",
            "--command-id",
            "start-1",
        ],
        0,
    );
    let source = started["items"][0]["source_id"].as_str().unwrap();
    for (index, args) in [
        vec![
            "observation",
            "add",
            "x",
            "--source",
            source,
            "--quote",
            "- Each line here",
        ],
        vec!["observation", "add", "- Each line here", "--source", source],
        vec!["observation", "add", "--source", source, "- Each line here"],
    ]
    .into_iter()
    .enumerate()
    {
        let key = format!("dash-{index}");
        let mut argv = vec!["--workspace", "casework", "--actor", ACTOR];
        argv.extend(args);
        argv.extend(["--command-id", &key]);
        let receipt = json(cwd, &argv, 0);
        assert_eq!(receipt["result"], "committed", "{receipt}");
    }
}

/// bn-gef3: the run-4 help-only misses. A command written as a flag, a
/// workspace path where the command expects its own argument, and a file
/// given to `source` without `add` each get a refusal whose repair is the
/// command that works; `source add` in a workspace with no case repairs to
/// `start` with the same file.
#[test]
fn first_use_slips_of_the_help_only_runs_repair_to_the_working_command() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path().canonicalize().unwrap();
    let cwd = cwd.as_path();
    std::fs::write(cwd.join("source.txt"), "one line\n").unwrap();

    let flag = json(cwd, &["--init", "Investigation into the overbaking"], 2);
    let message = flag["error"]["message"].as_str().unwrap();
    assert!(
        message.starts_with("--init is not an option: init is a command"),
        "{message}"
    );
    assert_eq!(flag["error"]["repair"]["argv"][1], json!("init"));
    let other = json(cwd, &["--brief"], 2);
    assert_eq!(
        other["error"]["repair"]["argv"],
        json!(["investigation", "brief", "--help", "--format", "json"])
    );
    // An unknown flag that names no command keeps the generic refusal.
    let bogus = json(cwd, &["--bogus"], 2);
    assert_eq!(
        bogus["error"]["repair"]["argv"],
        json!(["investigation", "--help", "--format", "json"])
    );

    let init = invoke(
        cwd,
        &[
            "init",
            "ws",
            "--no-vault",
            "--import-root",
            ".",
            "--format",
            "json",
        ],
        &[],
        b"",
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    let source = cwd.join("source.txt").display().to_string();
    let positional = json(
        cwd,
        &[
            "start",
            "ws",
            "--actor",
            ACTOR,
            "What happened?",
            "--attach",
            &source,
        ],
        2,
    );
    let repair: Vec<String> =
        serde_json::from_value(positional["error"]["repair"]["argv"].clone()).unwrap();
    assert_eq!(
        repair,
        [
            "investigation",
            "--workspace",
            "ws",
            "--format",
            "json",
            "start",
            "--actor",
            ACTOR,
            "What happened?",
            "--attach",
            &source
        ]
    );
    assert!(
        positional["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("ws is a workspace"),
        "{positional}"
    );

    let bare = json(cwd, &["--workspace", "ws", "source", &source], 2);
    let repair: Vec<String> =
        serde_json::from_value(bare["error"]["repair"]["argv"].clone()).unwrap();
    assert_eq!(
        repair,
        [
            "investigation",
            "--format",
            "json",
            "--workspace",
            "ws",
            "source",
            "add",
            &source
        ]
    );
    let no_case = json(
        cwd,
        &[
            "--workspace",
            "ws",
            "--actor",
            ACTOR,
            "source",
            "add",
            &source,
        ],
        3,
    );
    let repair: Vec<String> =
        serde_json::from_value(no_case["error"]["repair"]["argv"].clone()).unwrap();
    assert_eq!(
        &repair[3..],
        [
            "--actor", ACTOR, "start", "QUESTION", "--attach", &source, "--format", "json"
        ]
    );
    // The repaired start runs.
    let mut start = repair[1..].to_vec();
    let question = start.iter().position(|word| word == "QUESTION").unwrap();
    start[question] = "What happened?".to_owned();
    let started = invoke(
        cwd,
        &start.iter().map(String::as_str).collect::<Vec<_>>(),
        &[],
        b"",
    );
    assert_eq!(started.status.code(), Some(0), "{started:?}");
}

/// bn-2da7: in the 038d6b1f trial, agents retaining one late file ran
/// `ingest ./FILE` or `ingest --input FILE` on the file itself, then dug
/// through the ingest schema. Both refusals now repair to `source add FILE`
/// with the invocation's other options, and the repair commits; a manifest
/// that does not match the schema keeps its schema repair and names
/// `source add` as the one-file route.
#[test]
fn ingest_given_a_source_file_repairs_to_source_add() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path().canonicalize().unwrap();
    let cwd = cwd.as_path();
    std::fs::write(cwd.join("source.txt"), "one line\n").unwrap();
    std::fs::write(cwd.join("later.txt"), "a later line\n").unwrap();
    let init = invoke(
        cwd,
        &["init", "ws", "--no-vault", "--import-root", "."],
        &[],
        b"",
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    let started = json(
        cwd,
        &[
            "--workspace",
            "ws",
            "--actor",
            ACTOR,
            "start",
            "Q",
            "--attach",
            "./source.txt",
            "--command-id",
            "start-1",
        ],
        0,
    );
    let case = started["created"][0]["id"].as_str().unwrap().to_owned();

    let positional = json(
        cwd,
        &[
            "--workspace",
            "ws",
            "--actor",
            ACTOR,
            "source",
            "ingest",
            "./later.txt",
        ],
        2,
    );
    let repair: Vec<String> =
        serde_json::from_value(positional["error"]["repair"]["argv"].clone()).unwrap();
    assert_eq!(
        repair,
        [
            "investigation",
            "--format",
            "json",
            "--workspace",
            "ws",
            "--actor",
            ACTOR,
            "source",
            "add",
            "./later.txt"
        ]
    );
    assert!(
        positional["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("source ingest takes no file argument"),
        "{positional}"
    );

    let input = json(
        cwd,
        &[
            "--workspace",
            "ws",
            "--case",
            &case,
            "source",
            "ingest",
            "--input",
            "later.txt",
            "--actor",
            ACTOR,
        ],
        2,
    );
    assert_eq!(input["error"]["path"], json!("--input"), "{input}");
    let repair: Vec<String> =
        serde_json::from_value(input["error"]["repair"]["argv"].clone()).unwrap();
    assert_eq!(
        repair,
        [
            "investigation",
            "--format",
            "json",
            "--workspace",
            "ws",
            "--case",
            &case,
            "source",
            "add",
            "later.txt",
            "--actor",
            ACTOR
        ]
    );
    let added = invoke(
        cwd,
        &repair[1..].iter().map(String::as_str).collect::<Vec<_>>(),
        &[],
        b"",
    );
    assert_eq!(added.status.code(), Some(0), "{added:?}");

    std::fs::write(cwd.join("manifest.json"), r#"{"paths":["later.txt"]}"#).unwrap();
    let manifest = json(
        cwd,
        &[
            "--workspace",
            "ws",
            "source",
            "ingest",
            "--input",
            "manifest.json",
        ],
        2,
    );
    assert_eq!(manifest["error"]["repair"]["schema"], json!("ingest"));
    assert!(
        manifest["error"]["message"]
            .as_str()
            .unwrap()
            .ends_with("source add FILE needs no manifest."),
        "{manifest}"
    );
}

/// bn-2da7: `schema ingest` leads with the one-file command and a minimal
/// manifest; with a real case ID, that manifest commits and retains its files
/// with decoded text.
#[test]
fn schema_ingest_example_commits_once_the_case_is_filled_in() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path().canonicalize().unwrap();
    let cwd = cwd.as_path();
    for name in ["source.txt", "results.log", "retry.log"] {
        std::fs::write(cwd.join(name), "one line\n").unwrap();
    }
    let init = invoke(
        cwd,
        &["init", "ws", "--no-vault", "--import-root", "."],
        &[],
        b"",
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    let started = json(
        cwd,
        &[
            "--workspace",
            "ws",
            "--actor",
            ACTOR,
            "start",
            "Q",
            "--attach",
            "./source.txt",
            "--command-id",
            "start-1",
        ],
        0,
    );
    let case = started["created"][0]["id"].as_str().unwrap();
    let schema = json(cwd, &["schema", "ingest"], 0);
    assert_eq!(
        [&schema["one_file"][3], &schema["one_file"][4]],
        [&json!("source"), &json!("add")]
    );
    let mut example = schema["example"].clone();
    example["case_id"] = json!(case);
    example["actor"] = json!(ACTOR);
    std::fs::write(cwd.join("manifest.json"), example.to_string()).unwrap();
    let receipt = json(
        cwd,
        &[
            "--workspace",
            "ws",
            "source",
            "ingest",
            "--input",
            "manifest.json",
        ],
        0,
    );
    assert_eq!(receipt["result"], "committed", "{receipt}");
    let items = receipt["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{receipt}");
    assert!(items.iter().all(|item| item["text_status"] == "decoded"));
}

/// bn-2da7: a current brief names files in the import roots whose bytes the
/// case holds no copy of, says that this is not a judgement of the file, and
/// drops a file once `source add` retains it. The workspace itself, hidden
/// and empty files are never listed, and a pinned historical brief has no
/// such section.
#[test]
fn brief_names_files_beside_the_case_that_it_has_not_retained() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path().canonicalize().unwrap();
    let cwd = cwd.as_path();
    std::fs::write(cwd.join("source.txt"), "one line\n").unwrap();
    let init = invoke(
        cwd,
        &["init", "ws", "--no-vault", "--import-root", "."],
        &[],
        b"",
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    json(
        cwd,
        &[
            "--workspace",
            "ws",
            "--actor",
            ACTOR,
            "start",
            "Q",
            "--attach",
            "./source.txt",
            "--command-id",
            "start-1",
        ],
        0,
    );
    let brief = json(cwd, &["--workspace", "ws", "brief"], 0);
    assert!(brief.get("unretained").is_none(), "{brief}");

    std::fs::write(cwd.join("later.txt"), "a later line\n").unwrap();
    std::fs::write(cwd.join(".hidden"), "x\n").unwrap();
    std::fs::write(cwd.join("empty.ready"), "").unwrap();
    let brief = json(cwd, &["--workspace", "ws", "brief"], 0);
    assert_eq!(
        brief["unretained"]["files"],
        json!([{"path": "later.txt", "size_bytes": 13}]),
        "{brief}"
    );
    let shown = invoke(cwd, &["--workspace", "ws", "brief"], &[], b"");
    let shown = text(&shown);
    assert!(
        shown.contains(
            "not retained  1 file in the import roots, not in this case: later.txt (13 bytes)"
        ),
        "{shown}"
    );
    assert!(
        shown.contains("it is not a judgement of the file"),
        "{shown}"
    );

    let added = invoke(
        cwd,
        &[
            "--workspace",
            "ws",
            "--actor",
            ACTOR,
            "source",
            "add",
            "later.txt",
            "--command-id",
            "add-1",
        ],
        &[],
        b"",
    );
    assert_eq!(added.status.code(), Some(0), "{added:?}");
    let brief = json(cwd, &["--workspace", "ws", "brief"], 0);
    assert!(brief.get("unretained").is_none(), "{brief}");
    // Only files of a retained size are hashed (bn-3dri): a renamed copy of
    // retained bytes is still retained, and other bytes of the same size are
    // still listed.
    std::fs::copy(cwd.join("later.txt"), cwd.join("copy.txt")).unwrap();
    std::fs::write(cwd.join("same-size.txt"), "a diff line\n\n").unwrap();
    let brief = json(cwd, &["--workspace", "ws", "brief"], 0);
    assert_eq!(
        brief["unretained"]["files"],
        json!([{"path": "same-size.txt", "size_bytes": 13}]),
        "{brief}"
    );
    std::fs::remove_file(cwd.join("same-size.txt")).unwrap();
    // A historical read shows the record as it was, with no listing.
    std::fs::write(cwd.join("third.txt"), "another\n").unwrap();
    let pinned = json(cwd, &["--workspace", "ws", "brief", "--snapshot", "1"], 0);
    assert_eq!(pinned["historical"], json!(true), "{pinned}");
    assert!(pinned.get("unretained").is_none(), "{pinned}");
}

/// bn-z9cw: a shell that does not split `$c` passes `option add` as one
/// argument. The refusal says so and shows the words apart; real prose keeps
/// the first-steps advice.
#[test]
fn a_command_passed_as_one_argument_is_named_not_treated_as_prose() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    for (joined, apart) in [
        ("option add", ["option", "add"]),
        ("observation add", ["observation", "add"]),
        ("decision propose", ["decision", "propose"]),
    ] {
        let refused = json(cwd, &[joined, "--help"], 2);
        let message = refused["error"]["message"].as_str().unwrap();
        assert!(message.contains("as one argument"), "{message}");
        assert!(
            message.contains(&format!("investigation {joined} --help")),
            "{message}"
        );
        assert!(!message.contains("not free text"), "{message}");
        assert_eq!(
            refused["error"]["repair"]["argv"],
            json!(["investigation", apart[0], apart[1], "--help"])
        );
    }
    // Words that are not a command path stay prose.
    for prose in ["option nonsense", "Initial discovery of the source"] {
        let refused = json(cwd, &[prose], 2);
        let message = refused["error"]["message"].as_str().unwrap();
        assert!(message.contains("not free text"), "{message}");
        assert!(!message.contains("as one argument"), "{message}");
    }
}

#[test]
fn observation_correct_help_distinguishes_new_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let output = invoke(dir.path(), &["observation", "correct", "--help"], &[], b"");
    assert!(output.status.success());
    let help = text(&output);
    let usage = help.find("Usage:").unwrap();
    let intro = &help[..usage];
    assert!(intro.contains("existing observation"), "{help}");
    assert!(intro.contains("add a separate observation"), "{help}");
    assert!(
        intro.contains("observation add")
            && intro.contains("--revises OBS_ID")
            && intro.contains("--revision-note"),
        "{help}"
    );
}
