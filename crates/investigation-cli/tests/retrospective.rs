//! The process digest (§8.6) through the public CLI: a read bound to the
//! verified snapshot, whose items and template feed `retrospective.record`.
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:cli-test";

fn run(cwd: &Path, args: &[&str], stdin: Option<&Value>, exit: i32) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_investigation"));
    command
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut process = command.spawn().unwrap();
    if let Some(stdin) = stdin {
        let mut pipe = process.stdin.take().unwrap();
        pipe.write_all(&serde_json::to_vec(stdin).unwrap()).unwrap();
    }
    let output = process.wait_with_output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(exit), "{stdout}");
    serde_json::from_str::<Value>(&stdout).expect(&stdout)
}

fn record(root: &Path, key: &str, case: &Value, op: &str, payload: Value, exit: i32) -> Value {
    let command = json!({
        "schema_version":"inv.command.v1","command_id":key,"case_id":case,"actor":ACTOR,
        "preconditions":[],"operations":[{"op":op,"payload":payload}],
    });
    run(
        root,
        &["record", "--input", "-", "--json"],
        Some(&command),
        exit,
    )
}

#[test]
fn draft_digest_is_a_snapshot_bound_read_that_grounds_the_recorded_account() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    run(root, &["init", ".", "--no-vault", "--json"], None, 0);
    let created = record(
        root,
        "case",
        &Value::Null,
        "case.create",
        json!({"title":"Why is the stage slow?","mode":"explain",
               "expectations":{"expected_answer_or_choice":"The local queue grows.","surprising_outcomes":[]}}),
        0,
    );
    let case = created["created"][0]["id"].clone();
    let failed = record(
        root,
        "run",
        &case,
        "run.record",
        json!({"intent":{"kind":"exploration","intent":"Trace one burst."},"producer":"agent:producer",
               "artifact_refs":[],"execution_status":"failed","evidence_completeness":"missing",
               "evidence_kind":"observational","variables_changed":[]}),
        0,
    )["created"][0]["id"]
        .clone();
    let case_arg = case.as_str().unwrap();
    let draft = [
        "--case",
        case_arg,
        "--read-only",
        "review",
        "retrospective",
        "--draft",
        "--json",
    ];
    let digest = run(root, &draft, None, 0);
    assert_eq!(digest["schema_version"], "inv.retrospective-digest.v1");
    assert!(
        digest["coverage"]
            .as_str()
            .unwrap()
            .contains("recorded work only")
    );
    let ids: Vec<_> = digest["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    let run_id = failed.as_str().unwrap();
    assert_eq!(
        ids,
        [
            format!("run.failed/{run_id}"),
            format!("run.incomplete/{run_id}")
        ]
    );
    let entries = digest["expected_versus_actual"].as_array().unwrap();
    assert_eq!(entries[0]["expected"], "The local queue grows.");
    assert_eq!(entries[0]["actual_state"], "no_outcome_recorded");
    assert_eq!(entries[1]["expected_state"], "no_expectation_recorded");
    assert_eq!(
        run(root, &draft, None, 0),
        digest,
        "the digest is a deterministic read"
    );
    // Without --draft the command reads the recorded account, of which there is none yet.
    let read = run(
        root,
        &[
            "--case",
            case_arg,
            "--read-only",
            "review",
            "retrospective",
            "--json",
        ],
        None,
        0,
    );
    assert_eq!(read["result"], "retrospective_read");
    assert_eq!(read["retrospectives"], json!([]));

    let mut payload = digest["record_template"].clone();
    let fields = payload.as_object_mut().unwrap();
    fields.extend(json!({
        "methods_attempted":[{"name":"Burst tracing"}],"effective_steps":[],
        "invalid_or_misleading_steps":[{"description":"The trace run failed.","support_refs":[failed]}],
        "costs_or_constraints":"One synthetic session.","residual_unknowns":["The cause of the stall."],
        "lessons":[{"guidance":"Confirm the tracer attaches before the burst.","applies_when":"Short synthetic bursts.",
                    "support_refs":[],"transfer_limits":"One case; tracer specifics may differ."}],
    }).as_object().unwrap().clone());
    let rejected = record(
        root,
        "uncited",
        &case,
        "retrospective.record",
        payload.clone(),
        5,
    );
    assert_eq!(
        rejected["error"]["path"],
        "/operations/0/payload/lessons/0/support_refs"
    );
    let argv = rejected["error"]["repair"]["argv"].as_array().unwrap();
    let tail = &argv[argv.len() - 7..];
    assert_eq!(
        tail,
        [
            json!("--case"),
            case.clone(),
            json!("review"),
            json!("retrospective"),
            json!("--draft"),
            json!("--format"),
            json!("json")
        ]
    );
    payload["lessons"][0]["support_refs"] = json!([failed]);
    let accepted = record(root, "cited", &case, "retrospective.record", payload, 0);
    assert_eq!(accepted["created"][0]["revision"], 1);

    // bn-3suf: case close cites the account by ID (or prefix) with
    // --retrospective-ref, not as JSON; a record of another kind is refused
    // at the flag.
    let retrospective = accepted["created"][0]["id"].as_str().unwrap();
    let close = |reference: &str, exit: i32| {
        run(
            root,
            &[
                "--actor",
                ACTOR,
                "--case",
                case_arg,
                "case",
                "close",
                "--outcome",
                "inconclusive",
                "--reason",
                "The trace run failed.",
                "--retrospective-ref",
                reference,
                "--json",
            ],
            None,
            exit,
        )
    };
    let unnamed = run(
        root,
        &[
            "--actor",
            ACTOR,
            "--case",
            case_arg,
            "case",
            "close",
            "--outcome",
            "inconclusive",
            "--reason",
            "The trace run failed.",
            "--json",
        ],
        None,
        5,
    );
    let message = unnamed["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("--retrospective-ref RETRO_ID")
            && message.contains(&format!("It is material because Run {run_id} failed"))
            && !message.contains("--retrospective-waived"),
        "{unnamed:#}"
    );
    let refused = close(run_id, 3);
    assert_eq!(
        refused["error"]["path"], "--retrospective-ref",
        "{refused:#}"
    );
    let closed = close(&retrospective[..retrospective.len() - 1], 0);
    assert_eq!(closed["result"], "committed", "{closed:#}");
    let shown = run(
        root,
        &["--case", case_arg, "case", "list", "--json"],
        None,
        0,
    );
    assert!(shown.to_string().contains("closed"), "{shown:#}");
}

/// bn-3dld: `retrospective draft` is the digest of `review retrospective
/// --draft`, and `retrospective record` records the account without JSON:
/// each step and lesson cites the digest's records, and `--applies-when` and
/// `--transfer-limits` belong to the `--lesson` before them.
#[test]
fn retrospective_record_cites_the_draft_and_closes_the_case() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    run(root, &["init", ".", "--no-vault", "--json"], None, 0);
    let created = record(
        root,
        "case",
        &Value::Null,
        "case.create",
        json!({"title":"Why is the stage slow?","mode":"explain",
               "expectations":{"expected_answer_or_choice":"The local queue grows.","surprising_outcomes":[]}}),
        0,
    );
    let case = created["created"][0]["id"].as_str().unwrap().to_owned();
    let failed = record(
        root,
        "run",
        &json!(case),
        "run.record",
        json!({"intent":{"kind":"exploration","intent":"Trace one burst."},"producer":"agent:producer",
               "artifact_refs":[],"execution_status":"failed","evidence_completeness":"missing",
               "evidence_kind":"observational","variables_changed":[]}),
        0,
    )["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let at = |args: &[&str], exit: i32| {
        run(
            root,
            &[
                &["--actor", ACTOR, "--case", case.as_str()][..],
                args,
                &["--json"],
            ]
            .concat(),
            None,
            exit,
        )
    };
    let draft = at(&["retrospective", "draft"], 0);
    assert_eq!(draft, at(&["review", "retrospective", "--draft"], 0));

    let account = [
        "retrospective",
        "record",
        "--method",
        "Burst tracing",
        "--misled",
        "The trace run failed.",
        "--costs",
        "One synthetic session.",
        "--residual",
        "The cause of the stall.",
        "--lesson",
        "Confirm the tracer attaches before the burst.",
        "--applies-when",
        "Short synthetic bursts.",
        "--lesson",
        "Keep one failed run as a control.",
        "--transfer-limits",
        "Tracer specifics may differ.",
    ];
    let envelope = at(&[&account[..], &["--print-envelope"]].concat(), 0);
    let payload = &envelope["operations"][0]["payload"];
    assert_eq!(payload["snapshot"], draft["record_template"]["snapshot"]);
    assert_eq!(payload["case_ref"], draft["record_template"]["case_ref"]);
    // The digest items and the expectations: the failed run and the case.
    let cited = json!([failed, case]);
    assert_eq!(
        payload["invalid_or_misleading_steps"][0]["support_refs"],
        cited
    );
    assert_eq!(
        payload["lessons"][0]["applies_when"],
        "Short synthetic bursts."
    );
    assert_eq!(payload["lessons"][0]["support_refs"], cited);
    assert_eq!(
        payload["lessons"][1]["transfer_limits"],
        "Tracer specifics may differ."
    );
    assert_eq!(
        payload["lessons"][1]["applies_when"],
        "Cases like this one."
    );

    // A lesson detail before any --lesson is refused at its flag.
    let refused = at(
        &[
            "retrospective",
            "record",
            "--costs",
            "c",
            "--none-misled",
            "n",
            "--applies-when",
            "x",
            "--lesson",
            "L",
        ],
        2,
    );
    assert_eq!(refused["error"]["path"], "--applies-when", "{refused:#}");

    let recorded = at(&account, 0);
    let retrospective = recorded["created"][0]["id"].as_str().unwrap();
    assert!(retrospective.starts_with("retro"), "{recorded:#}");
    let closed = at(
        &[
            "case",
            "close",
            "--outcome",
            "inconclusive",
            "--reason",
            "The trace run failed.",
            "--retrospective-ref",
            retrospective,
        ],
        0,
    );
    assert_eq!(closed["result"], "committed", "{closed:#}");
}

/// bn-2rss: each step and lesson cites the record IDs its own text names, not
/// one set for all; an item that names none cites the draft's records, and an
/// ID that is not a citable record of the case is refused at its flag. The
/// case report shows each item's own support.
#[test]
fn each_retrospective_item_cites_the_records_its_text_names() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    run(root, &["init", ".", "--no-vault", "--json"], None, 0);
    let created = record(
        root,
        "case",
        &Value::Null,
        "case.create",
        json!({"title":"Why is the stage slow?","mode":"explain",
               "expectations":{"expected_answer_or_choice":"The local queue grows.","surprising_outcomes":[]}}),
        0,
    );
    let case = created["created"][0]["id"].as_str().unwrap().to_owned();
    let run_of = |key: &str, status: &str, intent: &str| {
        record(
            root,
            key,
            &json!(case),
            "run.record",
            json!({"intent":{"kind":"exploration","intent":intent},"producer":"agent:producer",
                   "artifact_refs":[],"execution_status":status,"evidence_completeness":"missing",
                   "evidence_kind":"observational","variables_changed":[]}),
            0,
        )["created"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let failed = run_of("failed", "failed", "Trace one burst.");
    let traced = run_of("traced", "completed", "Trace a second burst.");
    let at = |args: &[&str], exit: i32| {
        run(
            root,
            &[
                &["--actor", ACTOR, "--case", case.as_str()][..],
                args,
                &["--json"],
            ]
            .concat(),
            None,
            exit,
        )
    };
    let draft = at(&["retrospective", "draft"], 0);
    // The draft's records: each item's and expectation's cite, once each.
    let mut drawn: Vec<Value> = Vec::new();
    for entry in ["items", "expected_versus_actual"]
        .iter()
        .flat_map(|key| draft[*key].as_array().unwrap())
    {
        if !drawn.contains(&entry["cite"]) {
            drawn.push(entry["cite"].clone());
        }
    }
    assert!(drawn.len() > 1, "{draft:#}");
    let drawn = Value::Array(drawn);

    let worked = format!("The second trace ({traced}) showed the queue growing.");
    let misled = format!("The first trace ({failed}) failed before the burst.");
    let lesson = format!("Keep a failed run ({failed}) beside a good one ({traced}, {failed}).");
    let account = [
        "retrospective",
        "record",
        "--method",
        "Burst tracing",
        "--worked",
        &worked,
        "--worked",
        "Reading the queue length by hand.",
        "--misled",
        &misled,
        "--costs",
        "One synthetic session.",
        "--lesson",
        &lesson,
    ];
    let envelope = at(&[&account[..], &["--print-envelope"]].concat(), 0);
    let payload = &envelope["operations"][0]["payload"];
    assert_eq!(
        payload["effective_steps"][0]["support_refs"],
        json!([traced])
    );
    assert_eq!(payload["effective_steps"][1]["support_refs"], drawn);
    assert_eq!(
        payload["invalid_or_misleading_steps"][0]["support_refs"],
        json!([failed])
    );
    assert_eq!(
        payload["lessons"][0]["support_refs"],
        json!([failed, traced]),
        "named once each, in text order"
    );

    // An ID that is no record of this case is refused at its flag.
    for (flag, text) in [
        ("--worked", "The trace (obs-zzz9) helped.".to_owned()),
        ("--lesson", "Trace first, as obs-zzz9 shows.".to_owned()),
    ] {
        let refused = at(
            &[
                "retrospective",
                "record",
                "--costs",
                "c",
                "--none-misled",
                "n",
                flag,
                &text,
                "--print-envelope",
            ],
            3,
        );
        assert_eq!(refused["error"]["code"], "UNKNOWN_REFERENCE", "{refused:#}");
        assert_eq!(refused["error"]["path"], flag, "{refused:#}");
        assert!(
            refused["error"]["message"]
                .as_str()
                .unwrap()
                .contains("names obs-zzz9"),
            "{refused:#}"
        );
    }

    let recorded = at(&account, 0);
    let retrospective = recorded["created"][0]["id"].as_str().unwrap().to_owned();
    let shown = at(&["show", &retrospective, "--depth", "full"], 0);
    let body = &shown["record"]["body"];
    assert_eq!(body["effective_steps"][0]["support_refs"], json!([traced]));
    assert_eq!(
        body["invalid_or_misleading_steps"][0]["support_refs"],
        json!([failed])
    );

    // The report's appendix shows each item's own support.
    at(
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--out",
            "exports/report",
        ],
        0,
    );
    let report = std::fs::read_to_string(root.join("exports/report/case-report.md")).unwrap();
    let line = |start: &str| {
        report
            .lines()
            .find(|line| line.contains(start))
            .unwrap_or_else(|| panic!("no line with {start:?}:\n{report}"))
            .to_owned()
    };
    let step = line("showed the queue growing");
    assert!(step.contains(&traced) && !step.contains(&failed), "{step}");
    let step = line("failed before the burst");
    assert!(step.contains(&failed) && !step.contains(&traced), "{step}");
}
