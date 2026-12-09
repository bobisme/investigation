//! bn-31rg, ADR 0039: a deciding actor accepts a proposed decision in one
//! command. `decision accept DEC`, run by an actor other than the proposer,
//! records a supporting review as the deciding authority and the acceptance
//! in one transaction. The proposer is refused, naming itself and saying
//! another actor must accept; `--review REV` keeps its behaviour.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const WORKER: &str = "agent:worker";
const LEAD: &str = "agent:lead";

const NOTE: &str = "\
Option A, plain CSV, is readable without vendor software.
Option B, Lattice 2, is readable without vendor software and fits in 3 TB.
Option C, the vendor format, needs the vendor reader to open.
";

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
    println!("  exit {code}");
    for line in stdout.lines().chain(stderr.lines()) {
        println!("    {line}");
    }
    (code, stdout, stderr)
}

fn inv(cwd: &Path, actor: &str, words: &[&str]) -> (i32, String) {
    let all = [&["--workspace", "casework", "--actor", actor], words].concat();
    let (code, stdout, stderr) = run(cwd, &all, None);
    (code, format!("{stdout}{stderr}"))
}

fn json(cwd: &Path, actor: &str, words: &[&str], stdin: Option<&str>) -> Value {
    let all = [
        &[
            "--workspace",
            "casework",
            "--actor",
            actor,
            "--format",
            "json",
        ],
        words,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &all, stdin);
    assert_eq!(code, 0, "{all:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

/// A case in which the worker proposes the choice of option B. Returns the
/// decision's ID.
fn proposed(cwd: &Path) -> String {
    proposed_with(cwd, " --hard-condition @k1='Read once from the note'")
}

/// As [`proposed`], with the proposal's extra flags.
fn proposed_with(cwd: &Path, flags: &str) -> String {
    proposed_as(cwd, flags, WORKER)
}

/// As [`proposed_with`], recorded by `worker`.
fn proposed_as(cwd: &Path, flags: &str, worker: &str) -> String {
    std::fs::write(cwd.join("note.txt"), NOTE).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "Which archive format should we use?",
            "--attach",
            "./note.txt",
            "--actor",
            worker,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let source = json(cwd, worker, &["source", "list"], None)["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let receipt = json(
        cwd,
        worker,
        &["batch", "-"],
        Some(&format!(
            "\
o1: observation add 'A is readable without vendor software' --source {source} --lines 1
o2: observation add 'B is readable without vendor software and fits' --source {source} --lines 2
o3: observation add 'C needs the vendor reader' --source {source} --lines 3
k1: option criterion 'No vendor software' --kind hard --threshold 'Readable without vendor software'
p1: option add 'Option A, plain CSV'
p2: option add 'Option B, Lattice 2'
p3: option add 'Option C, vendor format'
option compare @p1 --criterion @k1 --outcome meets --reason 'Plain text' --evidence @o1
option compare @p2 --criterion @k1 --outcome meets --reason 'Open spec' --evidence @o2
option compare @p3 --criterion @k1 --outcome fails --reason 'Vendor reader' --evidence @o3
option dispose @p3 --lifecycle ruled_out --criterion @k1 --reason 'Needs the vendor reader'
option dispose @p1 --lifecycle eligible --reason 'Meets the hard criterion but is larger'
d: decision propose @p2 --consequence 'Archive in Lattice 2' --reopen-trigger 'B fails a read test' --alternative @p1 --alternative @p3{flags}
"
        )),
    );
    receipt["items"]["d"].as_str().unwrap().to_owned()
}

fn accepted(cwd: &Path, decision: &str) -> bool {
    let (code, text) = inv(cwd, LEAD, &["show", decision]);
    assert_eq!(code, 0, "{text}");
    text.contains(&format!("{decision}  accepted"))
}

/// The reviews of `decision`, as `show` counts them.
fn review_count(cwd: &Path, decision: &str) -> usize {
    let (code, text) = inv(cwd, LEAD, &["show", decision]);
    assert_eq!(code, 0, "{text}");
    text.lines()
        .find_map(|line| line.strip_prefix("Reviews: "))
        .and_then(|rest| rest.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

#[test]
fn the_lead_accepts_a_workers_decision_in_one_command() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    assert!(!accepted(cwd, &decision));

    let (code, text) = inv(cwd, LEAD, &["decision", "accept", &decision]);
    assert_eq!(code, 0, "{text}");
    assert!(accepted(cwd, &decision), "{text}");
    // The receipt says plainly that it is accepted, then explains the
    // authority as a note, not a warning (bn-2b21).
    let review_id_in_receipt = text
        .lines()
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    assert!(review_id_in_receipt.starts_with("rev-"), "{text}");
    let accepted_line = text
        .lines()
        .find(|line| line.starts_with("Accepted "))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(
        accepted_line.starts_with(&format!("Accepted {decision} (\""))
            && accepted_line.ends_with(&format!(
                ") by agent:lead as the deciding authority; {review_id_in_receipt} records it."
            )),
        "{text}"
    );
    assert!(
        text.contains("\nNote: ")
            && text.contains("It is an authority acceptance, not a blinded validation"),
        "{text}"
    );
    assert!(!text.contains("Warning: decision.accepted"), "{text}");
    assert!(!text.contains("Warning: No --review"), "{text}");
    // The Accepted line follows the IDs and precedes the note.
    assert!(
        text.find("Accepted ").unwrap() < text.find("Note: ").unwrap()
            && text.find("revision 2").unwrap() < text.find("Accepted ").unwrap(),
        "{text}"
    );
    // Next names what is left for the case, not the generic next write.
    let next = text
        .lines()
        .find(|line| line.starts_with("Next: "))
        .unwrap();
    assert!(next.starts_with("Next: "), "{text}");
    assert!(!next.contains("the next write"), "{text}");
    // The JSON keeps the code, as a note.
    let other = {
        let dir2 = tempfile::tempdir().unwrap();
        let decision2 = proposed(dir2.path());
        json(dir2.path(), LEAD, &["decision", "accept", &decision2], None)
    };
    assert_eq!(
        other["notes"][0]["code"], "decision.accepted_as_authority",
        "{other:#}"
    );
    assert!(
        !other["warnings"].to_string().contains("authority"),
        "{other:#}"
    );
    assert_eq!(review_count(cwd, &decision), 1);

    // The review: supporting, fresh context unblinded, the authority caveat,
    // context declared unknown, recorded by the accepting actor.
    let decision_json = json(cwd, LEAD, &["show", &decision, "--depth", "full"], None);
    let review_id = decision_json["record"]["body"]["review_ref"]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{decision_json:#}"))
        .to_owned();
    let review = json(cwd, LEAD, &["show", &review_id, "--depth", "full"], None);
    let body = &review["record"]["body"];
    assert_eq!(body["verdict"], "supports", "{review:#}");
    assert_eq!(body["context_isolation"], "fresh_context_unblinded");
    assert_eq!(
        body["method"],
        "Accepted by agent:lead as the deciding authority"
    );
    assert_eq!(
        body["caveats"][0],
        "Authority acceptance: the accepting actor decided; this is not a blinded validation."
    );
    assert_eq!(body["context"]["work_kind"]["state"], "unknown");
    assert_eq!(body["context"]["read_other_reviews"]["state"], "unknown");
    assert!(
        !text.contains("does not declare context"),
        "no undeclared-context warning: {text}"
    );

    // The decision record export, and the brief, show it as an authority
    // acceptance and not as a blinded validation.
    let out = cwd.join("out");
    let (code, text) = inv(
        cwd,
        LEAD,
        &[
            "export",
            "--kind",
            "decision-record",
            "--audience",
            "internal",
            "--out",
            out.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{text}");
    let record = std::fs::read_to_string(out.join("decision-record.md")).unwrap();
    assert!(
        record.contains(
            "Accepted by agent:lead as the deciding authority, not a blinded validation: the accepting actor did not re-check the evidence independently."
        ),
        "{record}"
    );
    let (code, brief) = inv(cwd, LEAD, &["brief"]);
    assert_eq!(code, 0, "{brief}");
    assert!(
        brief.contains("(authority acceptance, not a blinded validation)"),
        "{brief}"
    );
    let brief_json = json(cwd, LEAD, &["brief"], None);
    assert!(
        brief_json
            .to_string()
            .contains("\"authority_acceptance\":true"),
        "{brief_json:#}"
    );
}

#[test]
fn a_method_overrides_the_default() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    let (code, text) = inv(
        cwd,
        LEAD,
        &[
            "decision",
            "accept",
            &decision,
            "--method",
            "Read the comparison and the note; B is the only open format that fits",
        ],
    );
    assert_eq!(code, 0, "{text}");
    let decision_json = json(cwd, LEAD, &["show", &decision, "--depth", "full"], None);
    let review_id = decision_json["record"]["body"]["review_ref"]["id"]
        .as_str()
        .unwrap();
    let review = json(cwd, LEAD, &["show", review_id, "--depth", "full"], None);
    assert_eq!(
        review["record"]["body"]["method"],
        "Read the comparison and the note; B is the only open format that fits"
    );
    // The marker stays whatever the method says.
    assert_eq!(
        review["record"]["body"]["caveats"][0],
        "Authority acceptance: the accepting actor decided; this is not a blinded validation."
    );
}

#[test]
fn the_proposer_cannot_accept_its_own_decision() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    let (code, text) = inv(cwd, WORKER, &["decision", "accept", &decision]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("was proposed by agent:worker"), "{text}");
    assert!(
        text.contains("A decision is not accepted by its proposer: another actor"),
        "{text}"
    );
    // Nothing was written: no review, still proposed.
    assert_eq!(review_count(cwd, &decision), 0);
    assert!(!accepted(cwd, &decision));
}

/// bn-3jrs, ADR 0040: a bare actor (AGENT=worker) and `agent:worker` are one
/// identity, so the bare proposer's own session cannot accept either way.
#[test]
fn a_bare_actor_proposer_is_refused_as_its_agent_form() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed_as(
        cwd,
        " --hard-condition @k1='Read once from the note'",
        "worker",
    );
    let (code, text) = inv(cwd, WORKER, &["decision", "accept", &decision]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("was proposed by worker"), "{text}");
    assert_eq!(review_count(cwd, &decision), 0);
    assert!(!accepted(cwd, &decision));
    // The recorded actor is not rewritten, and another actor still accepts.
    let (code, text) = inv(cwd, LEAD, &["decision", "accept", &decision]);
    assert_eq!(code, 0, "{text}");
    assert!(accepted(cwd, &decision), "{text}");
}

/// A different type prefix is a different identity: `human:worker` accepts
/// what the bare `worker` proposed.
#[test]
fn a_human_of_the_same_name_may_accept_a_bare_actors_decision() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed_as(
        cwd,
        " --hard-condition @k1='Read once from the note'",
        "worker",
    );
    let (code, text) = inv(cwd, "human:worker", &["decision", "accept", &decision]);
    assert_eq!(code, 0, "{text}");
    assert!(accepted(cwd, &decision), "{text}");
}

#[test]
fn a_refused_acceptance_writes_no_review() {
    // The hard criterion is neither measured nor conditioned, so decision.accept
    // refuses it. The review the command would have written first is not kept:
    // the one transaction commits whole or not at all.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed_with(cwd, "");
    let (code, text) = inv(cwd, LEAD, &["decision", "accept", &decision]);
    assert_ne!(code, 0, "{text}");
    assert!(
        text.contains("Acknowledge uncertain hard criterion"),
        "{text}"
    );
    assert_eq!(review_count(cwd, &decision), 0);
    assert!(!accepted(cwd, &decision));
}

#[test]
fn the_review_path_still_accepts() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    let receipt = json(
        cwd,
        LEAD,
        &[
            "review",
            "submit",
            &decision,
            "--verdict",
            "supports",
            "--method",
            "Re-read the comparison",
            "--isolation",
            "fresh_context_unblinded",
        ],
        None,
    );
    let review = receipt["created"][0]["id"].as_str().unwrap().to_owned();
    let (code, text) = inv(
        cwd,
        LEAD,
        &["decision", "accept", &decision, "--review", &review],
    );
    assert_eq!(code, 0, "{text}");
    assert!(accepted(cwd, &decision), "{text}");
    assert!(!text.contains("deciding authority"), "{text}");
    // The review form gets the same plain line, without the authority wording.
    assert!(
        text.lines()
            .any(|line| line.starts_with(&format!("Accepted {decision} (\""))
                && line.ends_with(&format!("); {review} records it."))),
        "{text}"
    );
    assert!(!text.contains("Note:"), "{text}");
}

#[test]
fn method_with_review_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    let (code, text) = inv(
        cwd,
        LEAD,
        &[
            "decision", "accept", &decision, "--review", "rev-aaa", "--method", "x",
        ],
    );
    assert_ne!(code, 0, "{text}");
    assert!(
        text.contains("--method describes the review this command records"),
        "{text}"
    );
}

#[test]
fn a_batch_line_accepts_in_one_step() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    let line = format!("decision accept {decision} --method 'Decided in the batch'\n");
    let receipt = json(cwd, LEAD, &["batch", "-"], Some(&line));
    assert!(receipt.to_string().contains("authority"), "{receipt:#}");
    assert!(accepted(cwd, &decision));
    assert_eq!(review_count(cwd, &decision), 1);
}

#[test]
fn a_batch_line_by_the_proposer_is_refused_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    let line = format!("decision accept {decision}\n");
    let all = ["--workspace", "casework", "--actor", WORKER, "batch", "-"];
    let (code, stdout, stderr) = run(cwd, &all, Some(&line));
    assert_ne!(code, 0, "{stdout}\n{stderr}");
    let text = format!("{stdout}{stderr}");
    assert!(text.contains("was proposed by agent:worker"), "{text}");
    assert_eq!(review_count(cwd, &decision), 0);
    assert!(!accepted(cwd, &decision));
}

#[test]
fn review_submit_repairs_the_common_wrong_words() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    let (code, text) = inv(
        cwd,
        LEAD,
        &[
            "review",
            "submit",
            &decision,
            "--verdict",
            "approve",
            "--method",
            "x",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_ne!(code, 0, "{text}");
    assert!(
        text.contains("a review that accepts the subject says --verdict supports"),
        "{text}"
    );
    let (code, text) = inv(
        cwd,
        LEAD,
        &[
            "review",
            "submit",
            &decision,
            "--verdict",
            "accept",
            "--method",
            "x",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("--verdict supports"), "{text}");
    let (code, text) = inv(
        cwd,
        LEAD,
        &[
            "review",
            "submit",
            &decision,
            "--verdict",
            "supports",
            "--method",
            "x",
            "--isolation",
            "none",
        ],
    );
    assert_ne!(code, 0, "{text}");
    for expected in [
        "same_session_self_review: a self-review in the same session (low independence)",
        "fresh_context_unblinded: in a separate session that saw the answer",
        "fresh_context_blinded: in a separate session that did not see the answer",
        "external_evidence_backed: checked against evidence from outside the case",
    ] {
        assert!(text.contains(expected), "{expected}\n{text}");
    }
    assert_eq!(review_count(cwd, &decision), 0);
}
