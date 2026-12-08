//! bn-16w0: a hard criterion is measured from the CLI, with no JSON.
//!
//! `observation add --value N --unit U` records a measurement Observation;
//! `option compare --measured-by OBS` takes its number and unit as the
//! comparison's measured value, computes meets or fails from the criterion's
//! measured threshold and cites the observation. The accept gate then finds
//! the criterion measured, with no `--hard-condition`.

#[path = "support/choice.rs"]
mod choice;

use std::fs;

use choice::{ACTOR, REVIEWER, envelope, run, workspace};
use serde_json::{Value, json};

const LOG: &str = "tick bench, 1000 ticks\nTick takes 27.4 us at p99\nTick takes 12.5 us at p50\n";
const THRESHOLD: &str =
    r#"{"kind":"measured","operator":"at_most","value":{"decimal":"20","unit":"us"}}"#;

struct Case {
    ws: std::path::PathBuf,
    case: String,
    source: String,
}

impl Case {
    fn new(root: &std::path::Path, name: &str) -> Self {
        let ws = workspace(root, name);
        fs::write(ws.parent().unwrap().join("tick.log"), LOG).unwrap();
        let mut me = Self {
            ws,
            case: String::new(),
            source: String::new(),
        };
        let create = |me: &Self, key: &str, case: Option<&str>, op: &str, payload: Value| {
            let (exit, receipt) = run(
                &me.ws,
                &["record", "--input", "-"],
                Some(&envelope(key, case, ACTOR, op, payload)),
            );
            assert_eq!(exit, 0, "{receipt:#}");
            receipt["created"][0]["id"].as_str().unwrap().to_owned()
        };
        me.case = create(
            &me,
            "k1",
            None,
            "case.create",
            json!({"title":"Which tick design?","mode":"evaluate","objective":"Choose",
                "decision_relevance":"Pick one"}),
        );
        let case = me.case.clone();
        create(
            &me,
            "k2",
            Some(&case),
            "question.create",
            json!({"wording":"Which tick design?","importance":"high","context":"Two"}),
        );
        me.ok(&["source", "add", "./tick.log"]);
        let sources = me.ok(&["source", "list"]);
        me.source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
        me
    }

    fn go(&self, args: &[&str]) -> (i32, Value) {
        let mut all = vec!["--case", self.case.as_str(), "--actor", ACTOR];
        all.extend_from_slice(args);
        run(&self.ws, &all, None)
    }

    fn ok(&self, args: &[&str]) -> Value {
        let (exit, receipt) = self.go(args);
        assert_eq!(exit, 0, "{args:?}: {receipt:#}");
        receipt
    }

    fn id(&self, args: &[&str]) -> String {
        self.ok(args)["created"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn show(&self, id: &str) -> Value {
        self.ok(&["show", id, "--depth", "full"])["record"]["body"].clone()
    }
}

fn warnings(receipt: &Value) -> String {
    receipt["warnings"].to_string()
}

fn message(receipt: &Value) -> String {
    receipt["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn a_measured_observation_decides_a_hard_criterion_and_the_decision_is_accepted() {
    let root = tempfile::tempdir().unwrap();
    let c = Case::new(root.path(), "measured");
    let crit = c.id(&[
        "option",
        "criterion",
        "Tick latency",
        "--kind",
        "hard",
        "--direction",
        "lower",
        "--unit",
        "us",
        "--threshold",
        THRESHOLD,
    ]);
    let fast = c.id(&["option", "add", "Fast tick"]);
    let slow = c.id(&["option", "add", "Slow tick"]);
    // 12.5 us meets "at most 20 us"; 27.4 us fails it.
    let good = c.id(&[
        "observation",
        "add",
        "Tick takes 12.5 us at p50",
        "--source",
        &c.source,
        "--lines",
        "3",
        "--value",
        "12.5",
        "--unit",
        "us",
        "--validity",
        "valid",
    ]);
    let body = c.show(&good);
    assert_eq!(
        body["value"],
        json!({"kind":"measurement","value":"12.5","unit":"us"})
    );
    assert_eq!(body["validity"], "valid", "{body:#}");
    let bad = c.id(&[
        "observation",
        "add",
        "Tick takes 27.4 us at p99",
        "--source",
        &c.source,
        "--lines",
        "2",
        "--value",
        "27.4",
        "--unit",
        "us",
        "--validity",
        "valid",
    ]);
    let fast_cmp = c.id(&[
        "option",
        "compare",
        &fast,
        "--criterion",
        &crit,
        "--measured-by",
        &good,
        "--reason",
        "Measured at p50",
    ]);
    let cmp = c.show(&fast_cmp);
    assert_eq!(cmp["outcome"], "meets", "{cmp:#}");
    assert_eq!(cmp["value"]["decimal"], "12.5");
    assert_eq!(cmp["value"]["unit"], "us");
    assert_eq!(cmp["evidence_refs"][0]["id"], good.as_str());
    // A value past the threshold is recorded as fails, from the number.
    let slow_cmp = c.id(&[
        "option",
        "compare",
        &slow,
        "--criterion",
        &crit,
        "--measured-by",
        &bad,
        "--reason",
        "Measured at p99",
    ]);
    assert_eq!(c.show(&slow_cmp)["outcome"], "fails");

    let proposal = c.ok(&[
        "decision",
        "propose",
        &fast,
        "--consequence",
        "Ship the fast tick",
        "--reopen-trigger",
        "p50 passes 20 us",
    ]);
    assert!(
        !warnings(&proposal).contains("Hard criteria"),
        "{proposal:#}"
    );
    let decision = proposal["created"][0]["id"].as_str().unwrap().to_owned();
    let (exit, review) = run(
        &c.ws,
        &[
            "--case",
            &c.case,
            "--actor",
            REVIEWER,
            "review",
            "submit",
            &decision,
            "--verdict",
            "supports",
            "--method",
            "Read it",
            "--isolation",
            "fresh_context_unblinded",
        ],
        None,
    );
    assert_eq!(exit, 0, "{review:#}");
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    let accepted = c.ok(&["decision", "accept", &decision, "--review", &review]);
    assert_eq!(c.show(&decision)["lifecycle"], "accepted", "{accepted:#}");
}

#[test]
fn a_unit_mismatch_is_refused_with_the_repair_and_a_text_observation_is_not_a_measurement() {
    let root = tempfile::tempdir().unwrap();
    let c = Case::new(root.path(), "mismatch");
    let crit = c.id(&[
        "option",
        "criterion",
        "Tick latency",
        "--kind",
        "hard",
        "--unit",
        "ms",
        "--threshold",
        r#"{"kind":"measured","operator":"at_most","value":{"decimal":"20","unit":"ms"}}"#,
    ]);
    let option = c.id(&["option", "add", "Fast tick"]);
    let micro = c.id(&[
        "observation",
        "add",
        "Tick takes 12.5 us at p50",
        "--source",
        &c.source,
        "--lines",
        "3",
        "--value",
        "12.5",
        "--unit",
        "us",
        "--validity",
        "valid",
    ]);
    let (exit, refusal) = c.go(&[
        "option",
        "compare",
        &option,
        "--criterion",
        &crit,
        "--measured-by",
        &micro,
        "--reason",
        "x",
    ]);
    assert_ne!(exit, 0, "{refusal:#}");
    let text = message(&refusal);
    assert!(
        text.contains("12.5 us") && text.contains("declares the unit ms"),
        "{text}"
    );
    assert!(text.contains("--unit ms"), "{text}");

    let prose = c.id(&[
        "observation",
        "add",
        "Tick takes 12.5 us at p50",
        "--source",
        &c.source,
        "--lines",
        "3",
    ]);
    let (exit, refusal) = c.go(&[
        "option",
        "compare",
        &option,
        "--criterion",
        &crit,
        "--measured-by",
        &prose,
        "--reason",
        "x",
    ]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(
        message(&refusal).contains("--value DECIMAL --unit UNIT"),
        "{refusal:#}"
    );

    // --value needs --unit and a plain decimal; nothing is written.
    let (exit, refusal) = c.go(&[
        "observation",
        "add",
        "Tick takes 12.5 us at p50",
        "--source",
        &c.source,
        "--value",
        "12.5",
    ]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(message(&refusal).contains("--unit"), "{refusal:#}");
    let (exit, refusal) = c.go(&[
        "observation",
        "add",
        "Tick takes 12.5 us at p50",
        "--source",
        &c.source,
        "--value",
        "12.5us",
        "--unit",
        "us",
    ]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(message(&refusal).contains("plain decimal"), "{refusal:#}");
}

#[test]
fn a_stated_outcome_that_the_number_contradicts_is_refused_and_a_soft_criterion_needs_one() {
    let root = tempfile::tempdir().unwrap();
    let c = Case::new(root.path(), "outcome");
    let hard = c.id(&[
        "option",
        "criterion",
        "Tick latency",
        "--kind",
        "hard",
        "--unit",
        "us",
        "--threshold",
        THRESHOLD,
    ]);
    let soft = c.id(&[
        "option",
        "criterion",
        "Tick jitter",
        "--kind",
        "soft",
        "--unit",
        "us",
    ]);
    let option = c.id(&["option", "add", "Slow tick"]);
    let bad = c.id(&[
        "observation",
        "add",
        "Tick takes 27.4 us at p99",
        "--source",
        &c.source,
        "--lines",
        "2",
        "--value",
        "27.4",
        "--unit",
        "us",
        "--validity",
        "valid",
    ]);
    let (exit, refusal) = c.go(&[
        "option",
        "compare",
        &option,
        "--criterion",
        &hard,
        "--measured-by",
        &bad,
        "--outcome",
        "meets",
        "--reason",
        "x",
    ]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(message(&refusal).contains("does not meet"), "{refusal:#}");
    let (exit, refusal) = c.go(&[
        "option",
        "compare",
        &option,
        "--criterion",
        &soft,
        "--measured-by",
        &bad,
        "--reason",
        "x",
    ]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(message(&refusal).contains("--outcome"), "{refusal:#}");
    let cmp = c.id(&[
        "option",
        "compare",
        &option,
        "--criterion",
        &soft,
        "--measured-by",
        &bad,
        "--outcome",
        "partially_meets",
        "--reason",
        "Jitter is a preference",
    ]);
    assert_eq!(c.show(&cmp)["value"]["decimal"], "27.4");
    // No --outcome and no --measured-by is still refused at once.
    let (exit, refusal) = c.go(&[
        "option",
        "compare",
        &option,
        "--criterion",
        &soft,
        "--reason",
        "x",
    ]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(message(&refusal).contains("--measured-by"), "{refusal:#}");
}

#[test]
fn the_json_value_path_is_unchanged_and_a_batch_measures_by_label() {
    let root = tempfile::tempdir().unwrap();
    let c = Case::new(root.path(), "batch");
    let crit = c.id(&[
        "option",
        "criterion",
        "Tick latency",
        "--kind",
        "hard",
        "--unit",
        "us",
        "--threshold",
        THRESHOLD,
    ]);
    let option = c.id(&["option", "add", "Fast tick"]);
    let other = c.id(&["option", "add", "Other tick"]);
    let obs = c.id(&[
        "observation",
        "add",
        "Tick takes 12.5 us at p50",
        "--source",
        &c.source,
        "--lines",
        "3",
    ]);
    // The JSON path, as before: --value JSON, --outcome, --evidence.
    let cmp = c.id(&[
        "option",
        "compare",
        &other,
        "--criterion",
        &crit,
        "--outcome",
        "meets",
        "--reason",
        "By hand",
        "--evidence",
        &obs,
        "--value",
        r#"{"decimal":"12.5","unit":"us"}"#,
    ]);
    assert_eq!(c.show(&cmp)["value"]["decimal"], "12.5");
    // A batch: the observation, the comparison and the criterion by label.
    let batch = format!(
        "m1: observation add 'Tick takes 12.5 us at p50' --source {src} --lines 3 --value 12.5 --unit us --validity valid\n\
         c1: option compare {option} --criterion {crit} --measured-by @m1 --reason 'Measured'\n",
        src = c.source
    );
    let (exit, receipt) = run(
        &c.ws,
        &["--case", &c.case, "--actor", ACTOR, "batch", "-"],
        Some(batch.as_bytes()),
    );
    assert_eq!(exit, 0, "{receipt:#}");
    let compared = receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .find(|created| created["id"].as_str().unwrap().starts_with("cmp-"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let body = c.show(&compared);
    assert_eq!(body["outcome"], "meets", "{body:#}");
    assert_eq!(body["value"]["unit"], "us");
    assert!(
        body["evidence_refs"][0]["id"]
            .as_str()
            .unwrap()
            .starts_with("obs-")
    );
}

#[test]
fn a_measurement_not_judged_valid_says_so_and_a_later_assessment_makes_it_count() {
    let root = tempfile::tempdir().unwrap();
    let c = Case::new(root.path(), "unjudged");
    let crit = c.id(&[
        "option",
        "criterion",
        "Tick latency",
        "--kind",
        "hard",
        "--unit",
        "us",
        "--threshold",
        THRESHOLD,
    ]);
    let option = c.id(&["option", "add", "Fast tick"]);
    let receipt = c.ok(&[
        "observation",
        "add",
        "Tick takes 12.5 us at p50",
        "--source",
        &c.source,
        "--lines",
        "3",
        "--value",
        "12.5",
        "--unit",
        "us",
    ]);
    let obs = receipt["created"][0]["id"].as_str().unwrap().to_owned();
    assert!(
        warnings(&receipt).contains("is not judged valid"),
        "{receipt:#}"
    );
    assert!(
        warnings(&receipt).contains("--validity valid"),
        "{receipt:#}"
    );
    // A line that does not hold the number is noted.
    let off = c.ok(&[
        "observation",
        "add",
        "Tick takes 12.5 us at p50",
        "--source",
        &c.source,
        "--lines",
        "1",
        "--value",
        "12.5",
        "--unit",
        "us",
        "--validity",
        "valid",
    ]);
    assert!(warnings(&off).contains("do not contain 12.5"), "{off:#}");
    let compared = c.ok(&[
        "option",
        "compare",
        &option,
        "--criterion",
        &crit,
        "--measured-by",
        &obs,
        "--reason",
        "Measured",
    ]);
    assert!(
        warnings(&compared).contains("measurement assess"),
        "{compared:#}"
    );
    let proposal = c.ok(&[
        "decision",
        "propose",
        &option,
        "--consequence",
        "Ship it",
        "--reopen-trigger",
        "Slower",
    ]);
    let decision = proposal["created"][0]["id"].as_str().unwrap().to_owned();
    let (exit, review) = run(
        &c.ws,
        &[
            "--case",
            &c.case,
            "--actor",
            REVIEWER,
            "review",
            "submit",
            &decision,
            "--verdict",
            "supports",
            "--method",
            "Read it",
            "--isolation",
            "fresh_context_unblinded",
        ],
        None,
    );
    assert_eq!(exit, 0, "{review:#}");
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    let (exit, refusal) = c.go(&["decision", "accept", &decision, "--review", &review]);
    assert_ne!(
        exit, 0,
        "an unjudged measurement does not measure the criterion: {refusal:#}"
    );
    let assessed = c.ok(&[
        "measurement",
        "assess",
        &obs,
        "--validity",
        "valid",
        "--reason",
        "The log line is the bench output",
        "--check",
        "Read the bench log line itself",
    ]);
    assert_eq!(assessed["ok"], true, "{assessed:#}");
}

/// bn-2908: `--at-most 20 --unit us` stores the JSON form's payload, and
/// the whole path from the flag to an accepted decision needs no JSON.
#[test]
fn an_at_most_flag_stores_the_json_threshold_and_the_decision_is_accepted() {
    let root = tempfile::tempdir().unwrap();
    let c = Case::new(root.path(), "flags");
    let by_flag = c.id(&[
        "option",
        "criterion",
        "Tick latency",
        "--kind",
        "hard",
        "--direction",
        "lower",
        "--unit",
        "us",
        "--at-most",
        "20",
    ]);
    let by_json = c.id(&[
        "option",
        "criterion",
        "Tick latency json",
        "--kind",
        "soft",
        "--direction",
        "lower",
        "--unit",
        "us",
        "--threshold",
        THRESHOLD,
    ]);
    let flagged = c.show(&by_flag);
    assert_eq!(flagged["threshold"], c.show(&by_json)["threshold"]);
    assert_eq!(
        flagged["threshold"],
        serde_json::from_str::<Value>(THRESHOLD).unwrap()
    );
    let least = c.id(&[
        "option",
        "criterion",
        "Floor",
        "--kind",
        "soft",
        "--unit",
        "us",
        "--at-least",
        "5",
    ]);
    assert_eq!(c.show(&least)["threshold"]["operator"], "at_least");

    let fast = c.id(&["option", "add", "Fast tick"]);
    let good = c.id(&[
        "observation",
        "add",
        "Tick takes 12.5 us at p50",
        "--source",
        &c.source,
        "--lines",
        "3",
        "--value",
        "12.5",
        "--unit",
        "us",
        "--validity",
        "valid",
    ]);
    let cmp = c.id(&[
        "option",
        "compare",
        &fast,
        "--criterion",
        &by_flag,
        "--measured-by",
        &good,
        "--reason",
        "Measured at p50",
    ]);
    assert_eq!(c.show(&cmp)["outcome"], "meets");
    let proposal = c.ok(&[
        "decision",
        "propose",
        &fast,
        "--consequence",
        "Ship the fast tick",
        "--reopen-trigger",
        "p50 passes 20 us",
    ]);
    let decision = proposal["created"][0]["id"].as_str().unwrap().to_owned();
    let (exit, review) = run(
        &c.ws,
        &[
            "--case",
            &c.case,
            "--actor",
            REVIEWER,
            "review",
            "submit",
            &decision,
            "--verdict",
            "supports",
            "--method",
            "Read it",
            "--isolation",
            "fresh_context_unblinded",
        ],
        None,
    );
    assert_eq!(exit, 0, "{review:#}");
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    c.ok(&["decision", "accept", &decision, "--review", &review]);
    assert_eq!(c.show(&decision)["lifecycle"], "accepted");

    // A batch line takes the same flags.
    let batch = "k9: option criterion 'Batch latency' --kind soft --unit ms --greater-than 3\n";
    let (exit, receipt) = run(
        &c.ws,
        &["--case", &c.case, "--actor", ACTOR, "batch", "-"],
        Some(batch.as_bytes()),
    );
    assert_eq!(exit, 0, "{receipt:#}");
    let id = receipt["created"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        c.show(&id)["threshold"],
        json!({"kind":"measured","operator":"greater_than","value":{"decimal":"3","unit":"ms"}})
    );
}

#[test]
fn a_threshold_flag_misuse_is_refused_with_the_repair() {
    let root = tempfile::tempdir().unwrap();
    let c = Case::new(root.path(), "flag-refusals");
    let base = ["option", "criterion", "Tick latency", "--kind", "hard"];
    let with = |extra: &[&str]| {
        let mut args = base.to_vec();
        args.extend_from_slice(extra);
        c.go(&args)
    };
    let (exit, refusal) = with(&["--unit", "us", "--at-most", "20", "--at-least", "5"]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(message(&refusal).contains("keep one"), "{refusal:#}");
    let (exit, refusal) = with(&["--at-most", "20"]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(message(&refusal).contains("--unit UNIT"), "{refusal:#}");
    let (exit, refusal) = with(&["--unit", "us", "--at-most", "20 us"]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(message(&refusal).contains("plain decimal"), "{refusal:#}");
    let (exit, refusal) = with(&["--unit", "us", "--at-most", "20", "--threshold", THRESHOLD]);
    assert_ne!(exit, 0, "{refusal:#}");
    assert!(message(&refusal).contains("keep one"), "{refusal:#}");
    // A qualitative text threshold still works.
    c.ok(&[
        "option",
        "criterion",
        "Readable",
        "--kind",
        "hard",
        "--threshold",
        "Reads cleanly",
    ]);
}
