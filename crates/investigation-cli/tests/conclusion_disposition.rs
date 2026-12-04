//! bn-3o68: `conclusion supersede CONCL --by NEW --reason TEXT` and
//! `conclusion retract CONCL --reason TEXT` write `conclusion.disposition`
//! from the command line, as single commands and as labelled batch lines.
//! The case report then lists both under "Earlier answers". Each refusal
//! names what is wrong: an answer already replaced, a successor that is
//! the answer itself or no longer active. Each step logs its command, exit
//! code and output; `cargo test --test conclusion_disposition -- --nocapture`
//! shows them.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
";

/// One logged run of the binary in `cwd`: its exit code, stdout and stderr.
fn run(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(text) = stdin {
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!("$ investigation {}", args.join(" "));
    if let Some(text) = stdin {
        println!("  stdin:\n{text}");
    }
    println!("  exit {code}\n  stdout:\n{stdout}\n  stderr:\n{stderr}");
    (code, stdout, stderr)
}

/// `args` in the case workspace, as text; asserts the exit code.
fn text(cwd: &Path, args: &[&str], exit: i32) -> String {
    let args = [&["--workspace", "casework", "--actor", ACTOR], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, exit, "{args:?}\n{stdout}\n{stderr}");
    format!("{stdout}{stderr}")
}

/// `args` in the case workspace, as JSON; asserts the exit code.
fn json_of(cwd: &Path, args: &[&str], exit: i32) -> Value {
    let args = [
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
        ],
        args,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, exit, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

/// One batch as JSON; asserts the exit code and returns the item IDs by
/// label.
fn batch(cwd: &Path, lines: &str) -> Value {
    let args = [
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "--format",
        "json",
        "batch",
        "-",
    ];
    let (code, stdout, stderr) = run(cwd, &args, Some(lines));
    assert_eq!(code, 0, "{lines}\n{stdout}\n{stderr}");
    let receipt: Value =
        serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    receipt["items"].clone()
}

fn id(items: &Value, label: &str) -> String {
    items[label]
        .as_str()
        .unwrap_or_else(|| panic!("no @{label} in {items}"))
        .to_owned()
}

/// The status, change reason and successor of one conclusion, as
/// `show --depth full` prints them in JSON.
fn disposition(cwd: &Path, conclusion: &str) -> (String, String, Option<String>) {
    let shown = json_of(cwd, &["show", conclusion, "--depth", "full"], 0);
    let body = &shown["record"]["body"];
    (
        body["status"].as_str().unwrap_or_default().to_owned(),
        body["change_reason"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        body["successor_ref"]["id"].as_str().map(str::to_owned),
    )
}

/// The pool case with one observation pair and a first answer `@c1`.
fn pool_case(cwd: &Path) -> Value {
    std::fs::write(cwd.join("pool.log"), POOL_LOG).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "What held the connection?",
            "--attach",
            "./pool.log",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let sources = json_of(cwd, &["source", "list"], 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    batch(
        cwd,
        &format!(
            "\
o1: observation add 'Job 41 held conn-7' --source {source} --lines 1
o2: observation add 'The pool then timed out' --source {source} --lines 2
c1: conclusion add 'The wait held the connection' --support @o1 --scope 'This log'
"
        ),
    )
}

/// The Earlier answers section of the internal case report.
fn earlier_answers(cwd: &Path) -> String {
    text(
        cwd,
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--out",
            "report",
        ],
        0,
    );
    let report = std::fs::read_to_string(cwd.join("report").join("case-report.md")).unwrap();
    report
        .split("\n## Earlier answers\n")
        .nth(1)
        .unwrap_or_else(|| panic!("no Earlier answers in\n{report}"))
        .split("\n## ")
        .next()
        .unwrap()
        .to_owned()
}

/// The bone's sequence: a later answer replaces the first in one batch, by
/// label; another answer is retracted on its own line; the report lists
/// both under Earlier answers with their reasons, and the live answer stays
/// out of that section.
#[test]
fn supersede_and_retract_through_the_cli_reach_earlier_answers() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let items = pool_case(cwd);
    let first = id(&items, "c1");

    // The later answer and the supersession in one batch: @c2 names the
    // successor the same batch creates.
    let later = batch(
        cwd,
        "\
c2: conclusion add 'The wait held the only connection, so the pool timed out' \\
    --support @o1 --support @o2 --scope 'This log'
conclusion supersede @c1 --by @c2 --reason 'The later answer names the timeout'
",
    );
    let second = id(&later, "c2");
    assert_eq!(
        disposition(cwd, &first),
        (
            "superseded".to_owned(),
            "The later answer names the timeout".to_owned(),
            Some(second.clone()),
        )
    );

    // A third answer, then its retraction as one command with evidence.
    let third = id(
        &batch(
            cwd,
            "c3: conclusion add 'A leak exhausted the pool' --support @o2 --scope 'This log'\n",
        ),
        "c3",
    );
    let receipt = text(
        cwd,
        &[
            "conclusion",
            "retract",
            &third,
            "--reason",
            "Nothing leaked: conn-7 came back",
            "--evidence",
            &id(&items, "o2"),
        ],
        0,
    );
    assert!(
        receipt.contains(&format!("{third}  revision 2")),
        "{receipt}"
    );
    assert_eq!(
        disposition(cwd, &third),
        (
            "retracted".to_owned(),
            "Nothing leaked: conn-7 came back".to_owned(),
            None,
        )
    );

    let earlier = earlier_answers(cwd);
    for expected in [
        "The wait held the connection. Replaced by a later answer. Reason: The later answer names the timeout.",
        "A leak exhausted the pool. Retracted: withdrawn by its author; it no longer counts. Reason: Nothing leaked: conn-7 came back.",
    ] {
        assert!(earlier.contains(expected), "{expected}\n{earlier}");
    }
    assert!(!earlier.contains("so the pool timed out"), "{earlier}");
}

/// Each refusal names what is wrong, and nothing is written.
#[test]
fn refusals_name_the_status_and_the_successor() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let items = pool_case(cwd);
    let first = id(&items, "c1");
    let second = id(
        &batch(
            cwd,
            "c2: conclusion add 'The wait held the only connection' --support @o1 --scope 'This log'\n",
        ),
        "c2",
    );

    // A conclusion cannot supersede itself.
    let refused = text(
        cwd,
        &[
            "conclusion",
            "supersede",
            &first,
            "--by",
            &first,
            "--reason",
            "Self",
        ],
        5,
    );
    assert!(
        refused.contains(
            "A conclusion cannot supersede itself: name the later conclusion that replaces it."
        ),
        "{refused}"
    );

    text(
        cwd,
        &[
            "conclusion",
            "supersede",
            &first,
            "--by",
            &second,
            "--reason",
            "Names the only connection",
        ],
        0,
    );
    // An answer already replaced says by which.
    let refused = text(
        cwd,
        &["conclusion", "retract", &first, "--reason", "Again"],
        5,
    );
    assert!(
        refused.contains(&format!(
            "Conclusion {first} is already superseded by {second}; only an active conclusion can be superseded or retracted."
        )),
        "{refused}"
    );
    // A successor that is no longer active.
    let refused = text(
        cwd,
        &[
            "conclusion",
            "supersede",
            &second,
            "--by",
            &first,
            "--reason",
            "Back",
        ],
        5,
    );
    assert!(
        refused.contains(&format!(
            "Successor {first} is superseded; the successor must be an active conclusion."
        )),
        "{refused}"
    );
    // The command word fixes the status: neither command takes --status,
    // and retract names no successor.
    for args in [
        vec![
            "conclusion",
            "retract",
            second.as_str(),
            "--reason",
            "R",
            "--status",
            "rejected",
        ],
        vec![
            "conclusion",
            "retract",
            second.as_str(),
            "--reason",
            "R",
            "--by",
            first.as_str(),
        ],
        vec![
            "conclusion",
            "supersede",
            second.as_str(),
            "--by",
            first.as_str(),
            "--reason",
            "R",
            "--status",
            "retracted",
        ],
        vec!["conclusion", "retract", second.as_str()],
        vec!["conclusion", "supersede", second.as_str(), "--reason", "R"],
    ] {
        let refused = text(cwd, &args, 2);
        assert!(refused.contains("error:"), "{args:?}\n{refused}");
    }
    // Nothing above changed the second answer.
    assert_eq!(disposition(cwd, &second).0, "candidate");
}

/// `--print-envelope` shows the operation each command writes, with the
/// status its word fixes.
#[test]
fn each_command_word_writes_its_status() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let items = pool_case(cwd);
    let first = id(&items, "c1");
    let envelope = json_of(
        cwd,
        &[
            "conclusion",
            "retract",
            &first,
            "--reason",
            "R",
            "--print-envelope",
        ],
        0,
    );
    let operation = &envelope["operations"][0];
    assert_eq!(operation["op"], "conclusion.disposition", "{envelope}");
    assert_eq!(operation["payload"]["status"], "retracted", "{envelope}");
    assert!(
        operation["payload"].get("successor_ref").is_none(),
        "{envelope}"
    );
    let envelope = json_of(
        cwd,
        &[
            "conclusion",
            "supersede",
            &first,
            "--by",
            &first,
            "--reason",
            "R",
            "--print-envelope",
        ],
        0,
    );
    let payload = &envelope["operations"][0]["payload"];
    assert_eq!(payload["status"], "superseded", "{envelope}");
    assert_eq!(payload["successor_ref"]["id"], first.as_str(), "{envelope}");
}

/// The help of `conclusion supersede` and `conclusion retract`, as printed,
/// is the golden `fixtures/development/conclusion-disposition-help.txt`.
/// `INVESTIGATION_BLESS_HELP=1` rewrites it for review as a git diff.
#[test]
fn disposition_help_teaches_the_commands() {
    let dir = tempfile::tempdir().unwrap();
    let mut actual = String::new();
    for (command, taught) in [
        (
            "supersede",
            &[
                "--by <CONCL_ID>",
                "--reason <TEXT>",
                "--evidence <ID>",
                "conclusion supersede <CONCL_ID> --by @c2",
                "Earlier answers",
            ][..],
        ),
        (
            "retract",
            &[
                "--reason <TEXT>",
                "--evidence <ID>",
                "use conclusion supersede instead",
                "Earlier answers",
            ][..],
        ),
    ] {
        let (code, stdout, stderr) = run(dir.path(), &["conclusion", command, "--help"], None);
        assert_eq!(code, 0, "{stderr}");
        for taught in taught {
            assert!(
                stdout.contains(taught),
                "{taught} in conclusion {command} --help"
            );
        }
        // The command word fixes the status; no flag sets it.
        assert!(!stdout.contains("--status"), "conclusion {command} --help");
        actual.push_str(&format!(
            "$ investigation conclusion {command} --help\n{stdout}\n"
        ));
    }
    let (code, stdout, stderr) = run(dir.path(), &["conclusion", "--help"], None);
    assert_eq!(code, 0, "{stderr}");
    for verb in ["supersede", "retract"] {
        assert!(
            stdout.contains(&format!("  {verb} ")),
            "{verb} in conclusion --help"
        );
    }
    let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/development/conclusion-disposition-help.txt");
    if std::env::var_os("INVESTIGATION_BLESS_HELP").is_some() {
        std::fs::write(&golden, &actual).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&golden).unwrap_or_default(),
        actual,
        "conclusion disposition help changed; INVESTIGATION_BLESS_HELP=1 rewrites the golden"
    );
}
