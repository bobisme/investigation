//! bn-185e (ADR 0030 addendum): the same-standard check before the review is
//! recorded. In the close3 co-run reviewers chained `objection raise` and
//! `review submit` in one shell line, so the bn-3rck warning in the raise
//! receipt printed after the review was recorded. `brief` and the `review
//! submit` dry run now list the sources the answer rests on beside the
//! others, with the same-standard rule; an objecting review says, for each
//! objection the reviewer raised since their last review, whether what would
//! settle it can be obtained in this case (`--obtainable OBJ=yes|no`), and
//! `no` records it as a caveat of the review instead.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";
const REVIEWER: &str = "agent:reviewer";
const SAME: &str = "Hold every source to the same standard: a limit they share, such as an origin nobody recorded, is a caveat on the answer, not an objection to one of them.";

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
    println!(
        "$ investigation {}\n  exit {code}\n{stdout}{stderr}",
        args.join(" ")
    );
    (code, stdout, stderr)
}

/// `args` as `actor` in the case workspace; the exit code and all output.
fn as_actor(cwd: &Path, actor: &str, args: &[&str]) -> (i32, String) {
    let args = [&["--workspace", "casework", "--actor", actor], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    (code, format!("{stdout}{stderr}"))
}

fn json_as(cwd: &Path, actor: &str, args: &[&str]) -> Value {
    let args = [
        &[
            "--workspace",
            "casework",
            "--actor",
            actor,
            "--format",
            "json",
        ],
        args,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

fn batch_as(cwd: &Path, actor: &str, extra: &[&str], lines: &str) -> (i32, String) {
    let args = [
        &["--workspace", "casework", "--actor", actor, "batch", "-"][..],
        extra,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &args, Some(lines));
    (code, format!("{stdout}{stderr}"))
}

/// A case whose answer rests on two sources, neither with a recorded origin:
/// the first log and a later follow-up note.
fn two_source_case(cwd: &Path) -> (String, String) {
    std::fs::write(
        cwd.join("pool.log"),
        "12:00:01 pool: checkout conn-7 for job 41\n12:00:31 pool: wait timeout, 0 free connections\n",
    )
    .unwrap();
    std::fs::write(
        cwd.join("followup.txt"),
        "Follow-up: with the callback wait removed, 0 of 73 runs timed out.\n",
    )
    .unwrap();
    let (code, out) = {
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
        (code, format!("{stdout}{stderr}"))
    };
    assert_eq!(code, 0, "{out}");
    let pool = json_as(cwd, ACTOR, &["source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (code, out) = batch_as(
        cwd,
        ACTOR,
        &[],
        &format!(
            "\
s2: source add ./followup.txt
o1: observation add 'Job 41 checked out conn-7' --source {pool} --lines 1
o2: observation add 'The pool timed out with 0 free connections' --source {pool} --lines 2
o3: observation add 'Without the callback wait, 0 of 73 runs timed out' --source @s2 --lines 1
c1: conclusion add 'The callback wait held the only connection' \\
    --support @o1 --support @o2 --support @o3 --scope 'This pool' --caveat 'One pool'
"
        ),
    );
    assert_eq!(code, 0, "{out}");
    let followup = json_as(cwd, ACTOR, &["source", "list"])["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|source| source["id"].as_str().unwrap().to_owned())
        .find(|id| *id != pool)
        .unwrap();
    (pool, followup)
}

fn raise(cwd: &Path, statement: &str) -> String {
    json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            "@c1",
            statement,
            "--scope",
            "Support",
            "--severity",
            "material",
            "--evidence",
            "@o3",
            "--would-settle",
            "A provenance trace of the follow-up note",
        ],
    )["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

const OBJECTS: &[&str] = &[
    "review",
    "submit",
    "@c1",
    "--verdict",
    "objects",
    "--method",
    "Re-read both sources",
    "--isolation",
    "fresh_context_unblinded",
];

fn reviews(cwd: &Path) -> Vec<Value> {
    let conclusion = json_as(cwd, ACTOR, &["conclusion", "list"])["records"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let shown = json_as(cwd, ACTOR, &["show", &conclusion]);
    find(&shown, "review_independence")["summary"]["reviews"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The first value under `key`, anywhere in `value`.
fn find(value: &Value, key: &str) -> Value {
    match value {
        Value::Object(map) => map.get(key).cloned().unwrap_or_else(|| {
            map.values()
                .map(|value| find(value, key))
                .find(|found| !found.is_null())
                .unwrap_or(Value::Null)
        }),
        Value::Array(items) => items
            .iter()
            .map(|value| find(value, key))
            .find(|found| !found.is_null())
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn status(cwd: &Path, id: &str) -> Value {
    json_as(cwd, ACTOR, &["show", id, "--depth", "full"])["record"]["body"]["status"].clone()
}

#[test]
fn brief_and_the_review_dry_run_show_the_sources_side_by_side() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, followup) = two_source_case(cwd);
    let pool_row = format!(
        "{pool} [authored_data]: \"pool.log\" (cited): origin not judged, claim origin traced for 0 of 2 observations"
    );
    let followup_row = format!(
        "{followup} [authored_data]: \"followup.txt\" (cited): origin not judged, claim origin traced for 0 of 1 observations"
    );

    // brief, text: the rows after the outcomes, then the rule.
    let (code, brief) = as_actor(cwd, REVIEWER, &["brief"]);
    assert_eq!(code, 0, "{brief}");
    let line = brief
        .lines()
        .find(|line| line.starts_with("source_origins  for concl-"))
        .unwrap_or_else(|| panic!("{brief}"));
    assert!(
        line.contains(&pool_row) && line.contains(&followup_row),
        "{line}"
    );
    assert!(
        brief.contains(&format!("\nsame_standard  {SAME}\n")),
        "{brief}"
    );

    // brief, JSON: the same rows, at the default level too.
    for level in ["compact", "standard"] {
        let json = json_as(cwd, REVIEWER, &["brief", "--level", level]);
        let answer = json["outcomes"][0]["id"].clone();
        assert_eq!(
            json["source_origins_for"],
            serde_json::json!([answer]),
            "{json:#}"
        );
        let sources = json["source_origins"]["sources"].as_array().unwrap();
        assert_eq!(sources.len(), 2, "{json:#}");
        assert!(sources.iter().all(|source| source["cited"] == true));
        let late = sources
            .iter()
            .find(|source| source["source_ref"]["id"] == followup.as_str())
            .unwrap();
        assert_eq!(late["claims"], 1);
        assert_eq!(late["claims_traced"], 0);
        assert_eq!(late["origin_judgments"], serde_json::json!([]));
        assert_eq!(json["same_standard"], SAME);
    }

    // The review dry run, before anything is recorded.
    let dry = json_as(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            "@c1",
            "--verdict",
            "supports",
            "--method",
            "Re-read both sources",
            "--isolation",
            "fresh_context_unblinded",
            "--dry-run",
        ],
    );
    let note = dry["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .find(|line| line.contains("Recorded about where each source"))
        .unwrap_or_else(|| panic!("{dry:#}"))
        .to_owned();
    assert!(
        note.contains(&pool_row) && note.contains(&followup_row),
        "{note}"
    );
    assert!(note.contains(SAME), "{note}");
    assert!(note.contains("--obtainable OBJ_ID=no"), "{note}");
    assert!(reviews(cwd).is_empty());

    // A committed review does not repeat it.
    let committed = json_as(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            "@c1",
            "--verdict",
            "supports",
            "--method",
            "Re-read both sources",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert!(
        !committed
            .to_string()
            .contains("Recorded about where each source"),
        "{committed:#}"
    );
}

#[test]
fn an_objecting_review_says_whether_each_new_objection_can_be_settled() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    two_source_case(cwd);
    let first = raise(cwd, "The follow-up's origin is not traced");

    // Without --obtainable: refused, with both forms; nothing written.
    let (code, refused) = as_actor(cwd, REVIEWER, OBJECTS);
    assert_ne!(code, 0, "{refused}");
    assert!(
        refused.contains(&format!("unanswered: {first}"))
            && refused.contains(&format!("--obtainable {first}=yes"))
            && refused.contains(&format!("--obtainable {first}=no")),
        "{refused}"
    );
    assert!(reviews(cwd).is_empty());
    assert_eq!(status(cwd, &first), "open");

    // A word other than yes or no, and an objection that is not new.
    let (code, out) = as_actor(
        cwd,
        REVIEWER,
        &[OBJECTS, &["--obtainable", "maybe"]].concat(),
    );
    assert_ne!(code, 0);
    assert!(
        out.contains("--obtainable takes OBJ_ID=yes or OBJ_ID=no"),
        "{out}"
    );

    // no: a caveat of the review, and the objection withdrawn, in one write.
    let no = format!("{first}=no");
    let receipt = json_as(cwd, REVIEWER, &[OBJECTS, &["--obtainable", &no]].concat());
    assert!(
        receipt.to_string().contains(&format!(
            "{first} is recorded as a caveat of this review, not as an objection"
        )),
        "{receipt:#}"
    );
    assert!(
        receipt
            .to_string()
            .contains("Every objection this review raised is now a caveat"),
        "{receipt:#}"
    );
    assert_eq!(status(cwd, &first), "withdrawn");
    let recorded = reviews(cwd);
    assert_eq!(recorded.len(), 1, "{recorded:#?}");
    let review_id = recorded[0]["review_ref"]["id"].as_str().unwrap().to_owned();
    let review = json_as(cwd, ACTOR, &["show", &review_id, "--depth", "full"]);
    assert_eq!(
        review["record"]["body"]["caveats"],
        serde_json::json!([
            "The follow-up's origin is not traced (what would settle it cannot be obtained in this case: A provenance trace of the follow-up note)"
        ]),
        "{review:#}"
    );

    // An objection raised before that review is not new to a later one, and
    // one raised after it is: yes alone keeps the only new one open. Naming
    // the earlier one is ignored, with a note (bn-2zn3).
    let second = raise(cwd, "The follow-up does not say which pool");
    let receipt = json_as(
        cwd,
        REVIEWER,
        &[
            OBJECTS,
            &[
                "--obtainable",
                &format!("{first}=yes"),
                "--obtainable",
                "yes",
                "--supersedes",
                &review_id,
            ],
        ]
        .concat(),
    );
    assert!(
        receipt.to_string().contains(&format!(
            "--obtainable {first}=yes is ignored: {first} is not new in this review; you raised \
             it in an earlier review, and it is withdrawn."
        )),
        "{receipt:#}"
    );
    assert_eq!(status(cwd, &second), "open");

    // No new objection since: an objecting review needs no --obtainable.
    let latest = reviews(cwd)
        .iter()
        .filter(|review| review["standing"]["state"] != "superseded")
        .map(|review| review["review_ref"]["id"].as_str().unwrap().to_owned())
        .next_back()
        .unwrap();
    json_as(
        cwd,
        REVIEWER,
        &[OBJECTS, &["--supersedes", &latest]].concat(),
    );

    // Another actor's objection is not the reviewer's to answer.
    let (code, out) = as_actor(
        cwd,
        ACTOR,
        &[
            "objection",
            "raise",
            "@c1",
            "One pool only",
            "--scope",
            "Scope",
            "--severity",
            "material",
            "--would-settle",
            "A second pool's run",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = as_actor(cwd, "agent:second-reviewer", OBJECTS);
    assert_eq!(code, 0, "{out}");

    // --obtainable with another verdict is refused.
    let (code, out) = as_actor(
        cwd,
        "agent:third-reviewer",
        &[
            "review",
            "submit",
            "@c1",
            "--verdict",
            "inconclusive",
            "--method",
            "Read",
            "--isolation",
            "fresh_context_unblinded",
            "--obtainable",
            "yes",
        ],
    );
    assert_ne!(code, 0);
    assert!(out.contains("give it with --verdict objects"), "{out}");
}

/// bn-2zn3: in close4, about 6 second-round reviewers passed --obtainable for
/// the objections of their own earlier review and were refused ("is not an
/// open objection you raised on concl-… since your last review of it"), then
/// retried. Such an entry is ignored with a note that the objection stands,
/// and for `no`, the command that withdraws it with a reason. An ID that is
/// not an objection on the subject is still refused, and a new objection
/// still needs its answer.
#[test]
fn obtainable_for_an_earlier_objection_is_a_note_not_a_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    two_source_case(cwd);
    let first = raise(cwd, "The follow-up's origin is not traced");
    let yes = format!("{first}=yes");
    json_as(cwd, REVIEWER, &[OBJECTS, &["--obtainable", &yes]].concat());
    let review_id = reviews(cwd)[0]["review_ref"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(status(cwd, &first), "open");

    // Second round: a new objection, and the earlier one named again.
    let second = raise(cwd, "The follow-up does not say which pool");
    let no = format!("{first}=no");
    let second_yes = format!("{second}=yes");

    // The new objection still needs its answer.
    let (code, out) = as_actor(
        cwd,
        REVIEWER,
        &[OBJECTS, &["--obtainable", &no, "--supersedes", &review_id]].concat(),
    );
    assert_ne!(code, 0, "{out}");
    assert!(out.contains(&format!("unanswered: {second}")), "{out}");

    // An ID that is not an objection on the subject is still refused.
    let hypothesis = json_as(
        cwd,
        ACTOR,
        &[
            "hypothesis",
            "add",
            "Another job held it",
            "--applicability",
            "This pool",
        ],
    )["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let elsewhere = json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            &hypothesis,
            "The note has no date",
            "--scope",
            "Observation",
            "--severity",
            "material",
            "--would-settle",
            "The note's date",
        ],
    )["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (code, out) = as_actor(
        cwd,
        REVIEWER,
        &[
            OBJECTS,
            &[
                "--obtainable",
                &format!("{elsewhere}=no"),
                "--obtainable",
                &second_yes,
                "--supersedes",
                &review_id,
            ],
        ]
        .concat(),
    );
    assert_ne!(code, 0, "{out}");
    assert!(
        out.contains(&format!("{elsewhere} is not an objection on concl-")),
        "{out}"
    );
    assert_eq!(reviews(cwd).len(), 1);

    // The earlier objection, named with no: ignored, with a note; it stands.
    let receipt = json_as(
        cwd,
        REVIEWER,
        &[
            OBJECTS,
            &[
                "--obtainable",
                &no,
                "--obtainable",
                &second_yes,
                "--supersedes",
                &review_id,
            ],
        ]
        .concat(),
    );
    let notes: Vec<&str> = receipt["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let note = notes
        .iter()
        .find(|note| note.starts_with(&format!("--obtainable {no} is ignored")))
        .unwrap_or_else(|| panic!("{receipt:#}"));
    assert!(
        note.contains(&format!(
            "{first} is not new in this review; you raised it in an earlier review, and it \
             stands as an open objection on concl-"
        )),
        "{note}"
    );
    let command = note
        .split_once("withdraw it with a reason: ")
        .unwrap_or_else(|| panic!("{note}"))
        .1;
    assert!(
        command.starts_with("investigation --workspace ")
            && command.ends_with(&format!(
                "objection withdraw {first} --reason 'What would settle it cannot be obtained \
                 in this case.'"
            )),
        "{command}"
    );
    assert!(command.contains(" --case case-"), "{command}");
    assert_eq!(status(cwd, &first), "open");
    assert_eq!(status(cwd, &second), "open");
    let review = reviews(cwd)
        .into_iter()
        .find(|review| review["standing"]["state"] != "superseded")
        .unwrap();
    let shown = json_as(
        cwd,
        ACTOR,
        &[
            "show",
            review["review_ref"]["id"].as_str().unwrap(),
            "--depth",
            "full",
        ],
    );
    assert_eq!(
        shown["record"]["body"]["caveats"],
        serde_json::json!([]),
        "{shown:#}"
    );

    // The command the note gives withdraws it.
    let (code, out) = as_actor(
        cwd,
        REVIEWER,
        &[
            "objection",
            "withdraw",
            &first,
            "--reason",
            "What would settle it cannot be obtained in this case.",
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(status(cwd, &first), "withdrawn");
}

#[test]
fn a_batch_raises_and_answers_in_one_transaction() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    two_source_case(cwd);
    let objections = |cwd: &Path| {
        json_as(cwd, ACTOR, &["objection", "list"])["records"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let raise_line = "x1: objection raise @c1 'The follow-up is relayed' --scope Support --severity material --evidence @o3 --would-settle 'The original lab record'\n";
    let review_line = "review submit @c1 --verdict objects --method 'Re-read both sources' --isolation fresh_context_unblinded";

    // --atomic: the refused review line writes nothing, the raise included.
    let (code, out) = batch_as(
        cwd,
        REVIEWER,
        &["--atomic"],
        &format!("{raise_line}{review_line}\n"),
    );
    assert_ne!(code, 0, "{out}");
    assert!(
        out.contains("--obtainable @x1=yes") && out.contains("--obtainable @x1=no"),
        "{out}"
    );
    assert!(objections(cwd).is_empty(), "{out}");
    assert!(reviews(cwd).is_empty());

    // The same batch with the answer: the objection is not raised, and the
    // review records it as a caveat, in one transaction.
    let (code, out) = batch_as(
        cwd,
        REVIEWER,
        &[],
        &format!("{raise_line}{review_line} --obtainable @x1=no\n"),
    );
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Line 1: not raised; line 2 records it as a caveat of its review."),
        "{out}"
    );
    assert!(objections(cwd).is_empty(), "{out}");
    let recorded = reviews(cwd);
    assert_eq!(recorded.len(), 1);
    let review_id = recorded[0]["review_ref"]["id"].as_str().unwrap();
    let review = json_as(cwd, ACTOR, &["show", review_id, "--depth", "full"]);
    assert_eq!(
        review["record"]["body"]["caveats"][0],
        "The follow-up is relayed (what would settle it cannot be obtained in this case: The original lab record)"
    );

    // A partial batch writes the raise and lists the review line; resent
    // with the answer, its label names the committed objection.
    let (code, out) = batch_as(
        cwd,
        REVIEWER,
        &[],
        &format!(
            "{}{review_line}\n",
            raise_line
                .replace("x1:", "x2:")
                .replace("is relayed", "is unsigned")
        ),
    );
    assert_eq!(code, 8, "{out}");
    let raised = objections(cwd);
    assert_eq!(raised.len(), 1, "{raised:#?}");
    let raised = raised[0]["id"].as_str().unwrap().to_owned();
    assert_eq!(status(cwd, &raised), "open");
    let (code, out) = batch_as(
        cwd,
        REVIEWER,
        &[],
        &format!("{review_line} --obtainable @x2=no\n"),
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(status(cwd, &raised), "withdrawn");
}
