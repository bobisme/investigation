//! The view model over the scenario fixtures: each derivation the prototype
//! made, read from a real case gathered in-process as `web` gathers it.

use std::path::Path;

use clap::Parser;
use investigation_core::identity::Id;
use investigation_view::{CaseView, Options, Reads};
use serde_json::{Value, json};

use crate::{Cli, dispatch};

/// A scenario fixture built with `demo` into a temporary folder, its reads
/// and its view.
struct Scenario {
    _dir: tempfile::TempDir,
    reads: Reads,
    view: CaseView,
}

fn scenario(name: &str) -> Scenario {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ws");
    let argv = [
        "investigation",
        "demo",
        path.to_str().unwrap(),
        "--scenario",
        name,
        "--format",
        "json",
    ];
    let demo = dispatch(Cli::try_parse_from(argv).unwrap())
        .unwrap_or_else(|failure| panic!("demo {name}: {failure}"));
    let case: Id = demo.value["case_id"].as_str().unwrap().parse().unwrap();
    let reads =
        super::gather(&path, case).unwrap_or_else(|failure| panic!("gather {name}: {failure}"));
    let view = build(&reads);
    Scenario {
        _dir: dir,
        reads,
        view,
    }
}

fn build(reads: &Reads) -> CaseView {
    investigation_view::build(
        reads,
        &Options {
            display_workspace: "./casework".into(),
        },
    )
}

fn labels(trust: &Value) -> Vec<&str> {
    trust["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["label"].as_str().unwrap())
        .collect()
}

/// Every route a section or record links to has a screen.
fn assert_links_resolve(view: &CaseView) {
    let sections = view.sections.as_object().unwrap();
    let known = |id: &str| {
        view.records.contains_key(id)
            || sections.contains_key(id)
            || matches!(id, "key" | "about" | "summary")
    };
    for (name, section) in sections {
        for group in section["groups"].as_array().unwrap() {
            for row in group["rows"].as_array().into_iter().flatten() {
                let row = row.as_str().unwrap();
                assert!(
                    known(row),
                    "section {name} lists {row}, which has no screen"
                );
            }
        }
    }
    for (route, record) in &view.records {
        for block in record["blocks"].as_array().into_iter().flatten() {
            if block["t"] == "refs" {
                for item in block["v"].as_array().unwrap() {
                    let id = item["id"].as_str().unwrap();
                    // A reference outside the case (`ex`) has no screen here.
                    assert!(
                        item["ex"] == true || known(id),
                        "{route} links to {id}, which has no screen"
                    );
                }
            }
        }
    }
    for item in view.summary["open"].as_array().unwrap() {
        assert!(
            known(item["id"].as_str().unwrap()),
            "open item {item} has no screen"
        );
    }
    for ids in ["observations", "openQuestionIds", "openComparisons"] {
        for item in view.summary[ids].as_array().unwrap() {
            assert!(known(item.as_str().unwrap()), "{ids} route {item}");
        }
    }
    for card in view.summary["cards"].as_array().unwrap() {
        assert!(known(card["id"].as_str().unwrap()));
        for id in card["questions"].as_array().unwrap() {
            assert!(known(id.as_str().unwrap()));
        }
    }
}

#[test]
fn explanatory_case_reads_as_a_conclusion_with_tests_grouped_by_result() {
    let s = scenario("debug");
    let summary = &s.view.summary;
    assert_eq!(summary["answerKind"], "conclusion");
    assert_eq!(s.view.sections["conclusions"]["name"], "Conclusions");
    assert_eq!(s.view.sections["explanations"]["name"], "Explanations");
    assert!(!summary["conclusion"].as_array().unwrap().is_empty());
    // Every record of the case has a screen: the reads list them all, not
    // only the ones another read mentions.
    let shown = s.reads.records.len();
    let screens = s
        .view
        .records
        .keys()
        .filter(|route| !route.starts_with("gap-") && *route != "stop-or-defer")
        .count();
    assert_eq!(screens, shown);
    assert_eq!(s.view.meta["records"], json!(shown));

    // Test result kinds: derived from execution and evidence fields, each
    // test saying why it is in its group.
    assert_eq!(summary["tests"], json!([["t_invalid", 1], ["t_other", 4]]));
    for (route, record) in s
        .view
        .records
        .iter()
        .filter(|(route, _)| route.starts_with("run-"))
    {
        let why = &record["blocks"][0];
        assert_eq!(why["h"], "Why it is in this group", "{route}");
        assert_eq!(why["t"], "derived", "{route}");
        assert!(
            record["badges"][0].as_str().unwrap().starts_with("t_"),
            "{route}"
        );
    }

    // Trust rows, with their derived footnotes.
    let trust = &summary["trust"];
    assert_eq!(labels(trust), ["Reviews", "Tests", "Explanations"]);
    assert_eq!(trust["notes"].as_array().unwrap().len(), 2);
    // The rebuilt Scenario A (ADR 0026) holds a later blindspot review.
    assert_eq!(
        summary["reviews"]["sentence"],
        "Validated, then challenged."
    );

    // The caveat and the record that contradicts the answer.
    assert!(
        summary["but"]["text"]
            .as_str()
            .unwrap()
            .starts_with("The scheduler may contribute")
    );
    assert_eq!(summary["but"]["contradiction"].as_array().unwrap().len(), 1);

    // The evidence path to its excerpt: each observation that cites a
    // selector has the verified excerpt and the command that prints it.
    let observations: Vec<_> = s
        .view
        .records
        .iter()
        .filter(|(route, _)| route.starts_with("obs-"))
        .collect();
    assert!(!observations.is_empty());
    for (route, record) in observations {
        let excerpt = &record["excerpt"];
        assert_eq!(excerpt["check"], "verified", "{route}");
        assert!(
            excerpt["cmd"].as_str().unwrap().contains("source read"),
            "{route}"
        );
        assert_eq!(record["blocks"][0]["t"], "excerpt", "{route}");
    }

    // Open items: next's ranked gaps in its order, then what next does not
    // rank, each with a plain title on its gap screen.
    let open = summary["open"].as_array().unwrap();
    let ranks: Vec<i64> = open
        .iter()
        .filter(|item| item["tier"] == "next")
        .map(|item| item["rank"].as_i64().unwrap())
        .collect();
    assert!(!ranks.is_empty());
    assert!(ranks.windows(2).all(|pair| pair[0] < pair[1]));
    for item in open.iter().filter(|item| item["tier"] == "blocked") {
        // A reading held back by a quality gap carries the gap's badge, not "Valid".
        assert_ne!(item["tags"][0], "valid", "{item}");
    }
    for (route, gap) in s
        .view
        .records
        .iter()
        .filter(|(route, _)| route.starts_with("gap-"))
    {
        // A heading built on a derived short name says what the name stands for first.
        let first = usize::from(gap["blocks"][0]["h"] == "Short name");
        assert_eq!(gap["blocks"][first]["h"], "What it means", "{route}");
        assert_eq!(gap["blocks"][first]["t"], "derived", "{route}");
        assert!(
            !gap["title"].as_str().unwrap_or_default().is_empty(),
            "{route}"
        );
    }
    assert_links_resolve(&s.view);
}

#[test]
fn evaluative_case_reads_as_a_decision_with_chosen_and_not_chosen_options() {
    let s = scenario("choice");
    let summary = &s.view.summary;
    assert_eq!(summary["answerKind"], "decision");
    assert_eq!(s.view.sections["conclusions"]["name"], "Decisions");
    assert_eq!(s.view.sections["explanations"]["name"], "Options");
    assert_eq!(
        summary["question"],
        "Which queue design should the application use?"
    );

    // Chosen and not chosen: derived from the decision's choice, and marked so.
    let options: Vec<(&String, &Value)> = s
        .view
        .records
        .iter()
        .filter(|(route, _)| route.starts_with("opt-"))
        .collect();
    let chosen: Vec<_> = options
        .iter()
        .filter(|(_, record)| record["badges"][0] == "chosen")
        .collect();
    let not_chosen: Vec<_> = options
        .iter()
        .filter(|(_, record)| record["badges"][0] == "not_chosen")
        .collect();
    assert_eq!((chosen.len(), not_chosen.len()), (1, 2));
    assert!(
        options
            .iter()
            .all(|(_, record)| record["blocks"][0]["derived"].is_string())
    );
    let set_aside = summary["ruledOut"].as_array().unwrap();
    let others = set_aside
        .iter()
        .find(|group| group["state"] == "not_chosen")
        .unwrap();
    assert_eq!(others["ids"].as_array().unwrap().len(), 2);
    assert!(others["derived"].is_string());
    assert!(
        set_aside
            .iter()
            .any(|group| group["kind"] == "dec" && group["state"] == "superseded")
    );

    // Short labels for criteria, with the full title kept and a note.
    let conditions = summary["but"]["conditions"].as_array().unwrap();
    assert!(!conditions.is_empty());
    for condition in conditions {
        let (label, title) = (
            condition["label"].as_str().unwrap(),
            condition["title"].as_str().unwrap(),
        );
        assert!(
            label.chars().count() < title.chars().count(),
            "{label} / {title}"
        );
    }
    assert!(summary["but"]["note"].is_string());

    // Trust rows for a decision: assumptions, reviews, comparisons, set aside.
    let trust = &summary["trust"];
    assert_eq!(
        labels(trust),
        ["Assumption", "Reviews", "Comparisons", "Set aside"]
    );
    assert_eq!(
        summary["comparisons"],
        json!([["meets", 1], ["partially_meets", 3], ["unknown", 11]])
    );
    let set_aside_row = trust["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["label"] == "Set aside")
        .unwrap();
    assert!(
        set_aside_row["mark"].is_number(),
        "“other options” is derived"
    );

    // The comparison grid: options against criteria, chosen first.
    let matrix = &s.view.sections["comparisons"]["matrix"];
    assert_eq!(matrix["cells"].as_array().unwrap().len(), 3);
    assert_links_resolve(&s.view);
}

#[test]
fn before_a_decision_the_reader_can_find_observations_and_outstanding_comparisons() {
    let mut reads = scenario("choice").reads;
    reads.records.retain(|rid, _| !rid.starts_with("dec-"));
    let view = build(&reads);
    let summary = &view.summary;
    assert_eq!(summary["cards"], json!([]));
    assert!(!summary["observations"].as_array().unwrap().is_empty());
    assert!(!summary["openQuestionIds"].as_array().unwrap().is_empty());
    let unknown = summary["openComparisons"].as_array().unwrap();
    assert!(!unknown.is_empty());
    for id in unknown {
        let body = &mut reads.records.get_mut(id.as_str().unwrap()).unwrap()["record"]["body"];
        assert_eq!(body["outcome"], "unknown");
        body["retracted"] = json!(true);
    }
    assert_eq!(build(&reads).summary["openComparisons"], json!([]));
    reads
        .records
        .retain(|rid, _| rid.starts_with("case-") || rid.starts_with("q-"));
    let empty = build(&reads).summary;
    assert_eq!(empty["observations"], json!([]));
    assert_eq!(empty["cards"], json!([]));
    assert!(empty["question"].is_string());
}

#[test]
fn an_answered_objection_does_not_resolve_another_or_erase_caveats() {
    let mut reads = scenario("debug").reads;
    let before = build(&reads);
    let card = &before.summary["cards"][0];
    let id = card["id"].as_str().unwrap();
    let observation = card["basis"][0].as_str().unwrap();
    let limits = json!(["No count at pier B", "Initial file includes test rides"]);
    reads.records.get_mut(id).unwrap()["record"]["body"]["scope"] = json!("One morning at pier A");
    reads.records.get_mut(id).unwrap()["record"]["body"]["caveats"] = limits.clone();
    let subject = json!({"id":id,"revision":1});
    reads.records.insert(
        "obj-first".into(),
        json!({
            "effective_status":{"state":"resolved"},
            "record":{"body":{
                "subject_ref":subject, "statement":"Could test rides be included?",
                "resolution_reason":"The auditor excluded all test rides.",
                "resolution_evidence_refs":[{"id":observation,"revision":1}]
            }}
        }),
    );
    reads.records.insert(
        "obj-other".into(),
        json!({
            "effective_status":{"state":"open"},
            "record":{"body":{
                "subject_ref":subject, "statement":"Was pier B counted?",
                "would_settle":"An independent count at pier B"
            }}
        }),
    );
    let view = build(&reads);
    let blocks = |key: &str| view.records[key]["blocks"].as_array().unwrap();
    let section = |key: &str, title: &str| {
        blocks(key)
            .iter()
            .find(|b| b["h"] == title)
            .map(|b| &b["v"])
    };
    assert_eq!(view.records[id]["objectionScope"], "One morning at pier A");
    assert_eq!(
        view.records[id]["objections"],
        json!(["obj-first", "obj-other"])
    );
    let links = section(id, "Objections to this record").unwrap();
    assert_eq!(links[0]["id"], "obj-first");
    assert_eq!(links[1]["id"], "obj-other");
    assert_eq!(section(id, "Caveats"), Some(&limits));
    assert_eq!(
        section("obj-first", "What happened").unwrap(),
        "The auditor excluded all test rides."
    );
    assert_eq!(
        section("obj-first", "Evidence for the resolution").unwrap()[0]["id"],
        observation
    );
    assert_eq!(
        section("obj-other", "Check requested").unwrap(),
        "An independent count at pier B"
    );
    assert!(section("obj-other", "What happened").is_none());
    assert!(section("obj-other", "Evidence for the resolution").is_none());
}

#[test]
fn a_finding_can_relate_to_multiple_questions_without_picking_one() {
    let mut reads = scenario("debug").reads;
    let before = build(&reads);
    let card = &before.summary["cards"][0];
    let id = card["id"].as_str().unwrap();
    let first = card["questions"][0].as_str().unwrap();
    assert_eq!(card["questions"], json!([first]));
    let mut other = reads.records[first].clone();
    other["record"]["body"] = json!({
        "wording": "What did the follow-up rule out?",
        "disposition": "answered",
        "answer": "The second timeout had the same cause.",
        "evidence_refs": [{"id":id,"revision":1}]
    });
    reads.records.insert("q-second".into(), other);
    let after = build(&reads);
    let questions = after.summary["cards"][0]["questions"].as_array().unwrap();
    assert_eq!(questions.len(), 2);
    assert!(questions.contains(&json!(first)));
    assert!(questions.contains(&json!("q-second")));
    assert!(
        after.records["q-second"]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["h"] == "Answer")
    );
    assert_links_resolve(&after);
}

#[test]
fn an_uncertain_comparison_says_which_rule_it_meets() {
    let s = scenario("choice");
    let mut reads = s.reads.clone();
    let decision = s.view.summary["conclusion"][0].as_str().unwrap().to_owned();
    let full = |route: &str| -> String {
        let record = &s.view.records[route];
        record["rid"]
            .as_str()
            .map_or_else(|| panic!("{route} has no full ID"), str::to_owned)
    };
    let comparisons: Vec<(String, String)> = s
        .view
        .records
        .keys()
        .filter(|route| route.starts_with("cmp-"))
        .map(|route| (route.clone(), full(route)))
        .collect();
    let outcome = |id: &str| {
        reads.records[id]["record"]["body"]["outcome"]
            .as_str()
            .unwrap_or("unknown")
            .to_owned()
    };
    let unknown = comparisons
        .iter()
        .find(|(_, id)| outcome(id) == "unknown")
        .unwrap()
        .clone();
    let known = comparisons
        .iter()
        .find(|(_, id)| outcome(id) != "unknown")
        .unwrap()
        .clone();
    let decision_id = full(&decision);
    reads.records.get_mut(&decision_id).unwrap()["challenges"] = json!({"accepted_over": {
        "uncertain_comparisons": [{"id": unknown.1}, {"id": known.1}],
    }});
    reads.records.get_mut(&known.1).unwrap()["observation_validity"] = json!([]);
    let view = build(&reads);
    let section = &view.sections["uncertain-comparisons"];
    assert!(
        section["intro"]
            .as_str()
            .unwrap()
            .starts_with("The 2 shaded cells")
    );
    let cells: Vec<&Value> = section["matrix"]["cells"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|row| row.as_array().unwrap())
        .filter(|cell| cell["unc"] == true)
        .collect();
    assert_eq!(cells.len(), 2);
    let why = |route: &str| {
        cells.iter().find(|cell| cell["id"] == route).unwrap()["why"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert!(
        why(&unknown.0).contains("Its result is unknown."),
        "{}",
        why(&unknown.0)
    );
    assert!(
        why(&known.0).contains("It cites no evidence."),
        "{}",
        why(&known.0)
    );
    let accepted = view.summary["acceptedOver"].as_array().unwrap();
    assert_eq!(accepted[0]["href"], "uncertain-comparisons");
    assert_eq!(accepted[0]["n"], 2);
}

#[test]
fn every_scenario_reads_with_every_link_resolved() {
    for name in ["debug", "performance", "research", "choice"] {
        let s = scenario(name);
        assert!(
            s.view.meta["title"]
                .as_str()
                .is_some_and(|title| !title.is_empty()),
            "{name}"
        );
        assert_eq!(
            s.view.status.len(),
            s.view
                .status
                .iter()
                .map(|row| &row[0])
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        );
        assert_links_resolve(&s.view);
        // Nothing the page shows carries Python's or Rust's spelling of a
        // missing value.
        let text = serde_json::to_string(&s.view).unwrap();
        assert!(
            !text.contains("\"None\"") && !text.contains("Some("),
            "{name}"
        );
    }
}

#[test]
fn the_reads_leave_the_workspace_journal_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ws");
    let argv = [
        "investigation",
        "demo",
        path.to_str().unwrap(),
        "--scenario",
        "research",
        "--format",
        "json",
    ];
    let demo = dispatch(Cli::try_parse_from(argv).unwrap()).unwrap();
    let case: Id = demo.value["case_id"].as_str().unwrap().parse().unwrap();
    let before = snapshot(&path.join("state"));
    super::gather(&path, case).unwrap();
    assert_eq!(snapshot(&path.join("state")), before);
}

fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                out.push((path.display().to_string(), std::fs::read(&path).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// Every string value a core enum serializes to, from its JSON schema, so a
/// variant added later is walked too.
fn enum_values(schema: &schemars::Schema) -> Vec<String> {
    fn walk(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                if let Some(Value::String(c)) = map.get("const") {
                    out.push(c.clone());
                }
                if let Some(Value::Array(values)) = map.get("enum") {
                    out.extend(values.iter().filter_map(|v| v.as_str().map(str::to_owned)));
                }
                for (key, v) in map {
                    if key != "enum" && key != "const" {
                        walk(v, out);
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(schema.as_value(), &mut out);
    assert!(!out.is_empty(), "no enum values in {:?}", schema.as_value());
    out
}

/// The measurement flag IDs the core crate defines, read from its source.
fn measurement_flag_ids() -> Vec<String> {
    let source = include_str!("../../../investigation-core/src/measurement_flags.rs");
    let module = source.split("pub mod flag_id {").nth(1).unwrap();
    let module = module.split("\n}").next().unwrap();
    let ids: Vec<String> = module
        .split('"')
        .filter(|part| part.starts_with("measurement."))
        .map(str::to_owned)
        .collect();
    assert!(ids.len() >= 13, "{ids:?}");
    ids
}

#[test]
fn every_gap_rule_and_status_the_product_can_emit_has_plain_words() {
    use investigation_core::{
        case::{CaseLifecycle, QuestionDisposition},
        evaluate::{
            ComparisonLifecycle, ComparisonOutcome, CriterionKind, CriterionLifecycle,
            DecisionLifecycle, OptionLifecycle,
        },
        evidence::MeasurementValidity,
        explain::{
            AssumptionStatus, EvidenceCompleteness, ExecutionStatus, HypothesisLifecycle,
            InquiryLifecycle,
        },
        freshness::Freshness,
        gap_rules::GapStatus,
        retrospective::RetrospectiveStatus,
        review::{
            AssessmentRelation, BlindspotVerdict, ConclusionStatus, ObjectionStatus, ReviewStatus,
            ValidationVerdict,
        },
    };
    use investigation_view::{WORDED_GAP_RULES, gap_status_words, gap_words, status_label};
    use schemars::schema_for;

    let s = scenario("performance");
    let options = Options {
        display_workspace: "./casework".into(),
    };
    let of_kind = |prefix: &str| -> String {
        s.reads
            .records
            .keys()
            .find(|id| id.starts_with(prefix))
            .cloned()
            .unwrap_or_else(|| format!("{prefix}zzzzzzzz"))
    };
    let (obs, dec, cmp) = (of_kind("obs-"), of_kind("dec-"), of_kind("cmp-"));
    let mut rules: Vec<String> = investigation_core::gap_explain::gap_rule_ids()
        .map(str::to_owned)
        .collect();
    rules.extend(measurement_flag_ids());
    let mut missing = Vec::new();
    for rule in &rules {
        if !WORDED_GAP_RULES.contains(&rule.as_str()) {
            missing.push(rule.clone());
            continue;
        }
        // A subject of each kind, a reason naming full IDs and a revision,
        // and a subject outside the case: no wording may show an ID or the rule.
        for subject in [obs.clone(), dec.clone(), "hyp-30khntet".into()] {
            let gap = json!({
                "rule_id": rule,
                "status": "ready_to_analyze",
                "subject_refs": [{"id": subject, "revision": 1}],
                "reason": format!("Effective freshness is proposed / needs_review: material revision: {cmp} r2 via {dec} comparison_refs."),
            });
            let (heading, sentence) = gap_words(&s.reads, &options, &gap);
            let heading = heading.unwrap_or_else(|| panic!("{rule}: no heading"));
            for text in [&heading, &sentence] {
                assert!(
                    investigation_view::text::id_spans(text).is_empty(),
                    "{rule}: {text}"
                );
                assert!(!text.contains(rule.as_str()), "{rule}: {text}");
                // The product's measurement flags are plain sentences and are
                // shown as written; every other rule has its own wording.
                if !rule.starts_with("measurement.") {
                    assert!(!text.contains("Effective freshness"), "{rule}: {text}");
                }
                assert!(!text.trim().is_empty(), "{rule}");
            }
        }
    }
    assert!(
        missing.is_empty(),
        "gap rules without plain words: {missing:?}"
    );

    for status in enum_values(&schema_for!(GapStatus)) {
        assert!(gap_status_words(&status).is_some(), "gap status {status}");
    }
    let schemas = [
        schema_for!(CaseLifecycle),
        schema_for!(QuestionDisposition),
        schema_for!(AssessmentRelation),
        schema_for!(ConclusionStatus),
        schema_for!(ReviewStatus),
        schema_for!(ValidationVerdict),
        schema_for!(BlindspotVerdict),
        schema_for!(ObjectionStatus),
        schema_for!(MeasurementValidity),
        schema_for!(HypothesisLifecycle),
        schema_for!(AssumptionStatus),
        schema_for!(InquiryLifecycle),
        schema_for!(ExecutionStatus),
        schema_for!(EvidenceCompleteness),
        schema_for!(OptionLifecycle),
        schema_for!(CriterionKind),
        schema_for!(CriterionLifecycle),
        schema_for!(ComparisonOutcome),
        schema_for!(ComparisonLifecycle),
        schema_for!(DecisionLifecycle),
        schema_for!(RetrospectiveStatus),
        schema_for!(Freshness),
    ];
    let unworded: Vec<String> = schemas
        .iter()
        .flat_map(enum_values)
        .filter(|value| status_label(value).is_none())
        .collect();
    assert!(
        unworded.is_empty(),
        "statuses without a label: {unworded:?}"
    );
}

#[test]
fn performance_keeps_every_finding_in_its_own_scope() {
    let s = scenario("performance");
    let summary = &s.view.summary;
    let cards = summary["cards"].as_array().unwrap();
    // One assessment-ready finding is not the answer to the whole case.
    assert_eq!(cards.len(), 7);
    assert_eq!(cards.len(), summary["conclusion"].as_array().unwrap().len());
    assert!(summary.get("also").is_none());
    let mut seen = std::collections::BTreeSet::new();
    for card in cards {
        let id = card["id"].as_str().unwrap();
        assert!(seen.insert(id));
        assert!(card.get("leadNote").is_none());
        assert!(card["but"].is_null() || card["but"]["owner"] == id);
    }
    let decision = cards.iter().find(|c| c["kind"] == "decision").unwrap();
    let question = decision["questions"][0].as_str().unwrap();
    assert!(question.starts_with("q-"));
    assert!(decision["but"].is_null());
    let linked: Vec<_> = cards
        .iter()
        .filter(|c| c["questions"] == json!([question]))
        .collect();
    assert_eq!(linked.len(), 2, "{cards:?}");
    assert!(linked.iter().any(|c| c["kind"] == "conclusion"));
    // A later validation step must not hide a different record with the same text.
    let equivalents: Vec<_> = cards
        .iter()
        .filter(|c| {
            s.view.records[c["id"].as_str().unwrap()]["title"]
                .as_str()
                .unwrap()
                .starts_with("Optimization A and the treatment build are practically equivalent")
        })
        .collect();
    assert_eq!(equivalents.len(), 2);
    let mut stages = vec![];
    for card in equivalents {
        assert!(card["but"]["text"].as_str().unwrap().contains("interval"));
        assert_eq!(card["questions"], json!([]));
        stages.push(
            s.view.records[card["id"].as_str().unwrap()]["badges"][0]
                .as_str()
                .unwrap(),
        );
    }
    stages.sort_unstable();
    assert_eq!(stages, ["candidate", "review_ready"]);
    // Every status shown has a sentence-case label.
    let keys: std::collections::BTreeSet<&str> =
        s.view.status.iter().map(|row| row[0].as_str()).collect();
    for key in ["review_ready", "candidate", "proposed"] {
        assert!(keys.contains(key), "{key}");
    }
    // Open items: no raw rule text or ID; invalid readings get a short title and the reason below.
    for item in summary["open"].as_array().unwrap() {
        let record = &s.view.records[item["id"].as_str().unwrap()];
        let title = record["short"].as_str().unwrap();
        assert!(
            investigation_view::text::id_spans(title).is_empty(),
            "{title}"
        );
        assert!(
            !title.contains("needs_review") && !title.contains("Effective freshness"),
            "{title}"
        );
        if item["tier"] == "blocked" {
            assert!(title.starts_with("Check the invalid "), "{title}");
            assert!(title.len() < 80, "{title}");
            assert!(
                item["note"].as_str().is_some_and(|n| !n.is_empty()),
                "{item}"
            );
        }
    }
    let first = &s.view.records[summary["open"][0]["id"].as_str().unwrap()];
    assert!(
        first["short"]
            .as_str()
            .unwrap()
            .starts_with("Recheck the decision "),
        "{}",
        first["short"]
    );
}

/// Words that cannot follow an article or start a derived name.
const CONNECTIVES: &[&str] = &["and", "or", "with", "of", "to", "from", "via", "but", "nor"];

/// What is wrong with one derived name or heading, if anything.
fn wording_problem(text: &str) -> Option<String> {
    use investigation_view::WORDED_GAP_RULES;
    if !investigation_view::text::id_spans(text).is_empty() {
        return Some("a full ID".into());
    }
    if WORDED_GAP_RULES.iter().any(|rule| text.contains(rule))
        || text.contains("needs_review")
        || text.contains("Effective freshness")
    {
        return Some("raw rule text".into());
    }
    if text.contains("0 hits") {
        return Some("a raw zero count".into());
    }
    // Quoted authored text (“…”) is the author's wording, not a derived
    // phrase: "Optimization A and the treatment" is not a dangling article.
    let mut derived = String::new();
    let mut quoted = false;
    for ch in text.chars() {
        match ch {
            '“' => quoted = true,
            '”' => {
                quoted = false;
                // Numbered, so two quotes in a row are not a doubled word.
                derived.push_str(&format!(" quote{} ", derived.len()));
            }
            _ if !quoted => derived.push(ch),
            _ => {}
        }
    }
    let words: Vec<String> = derived
        .split(|ch: char| !(ch.is_alphanumeric() || ch == '\'' || ch == '-'))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    for pair in words.windows(2) {
        if pair[0] == pair[1] && pair[0].chars().all(char::is_alphabetic) {
            return Some(format!("a doubled word “{}”", pair[0]));
        }
        if matches!(pair[0].as_str(), "the" | "a" | "an") && CONNECTIVES.contains(&pair[1].as_str())
        {
            return Some(format!("a dangling “{} {}”", pair[0], pair[1]));
        }
    }
    if let Some((left, right)) = text.split_once(" / ")
        && !left.is_empty()
        && right.starts_with(left.rsplit(['“', ' ']).next().unwrap_or(left))
    {
        return Some("a name repeated around “/”".into());
    }
    None
}

#[test]
fn derived_names_and_headings_in_every_scenario_read_as_plain_phrases() {
    assert!(wording_problem("Check the 0 hits Search Corvin edition index").is_some());
    assert!(wording_problem("Check the and bypassed callback queue reading").is_some());
    assert!(wording_problem("Check the empty search of the Corvin edition index").is_none());
    assert!(wording_problem("Say what would change “Optimization A and the treatment…”").is_none());
    for name in ["debug", "performance", "research", "choice"] {
        let s = scenario(name);
        let summary = &s.view.summary;
        assert!(
            summary["question"]
                .as_str()
                .is_some_and(|q| !q.trim().is_empty()),
            "{name}: the question is empty"
        );
        let mut texts: Vec<String> = Vec::new();
        for item in summary["open"].as_array().unwrap() {
            if let Some(record) = s.view.records.get(item["id"].as_str().unwrap()) {
                texts.push(record["short"].as_str().unwrap_or_default().to_owned());
            }
            if let Some(note) = item["note"].as_str() {
                texts.push(note.to_owned());
            }
        }
        for (route, record) in &s.view.records {
            if route.starts_with("gap-") {
                texts.push(record["title"].as_str().unwrap_or_default().to_owned());
                for block in record["blocks"].as_array().into_iter().flatten() {
                    if block["h"] == "Short name" || block["h"] == "What it means" {
                        texts.push(block["v"].as_str().unwrap_or_default().to_owned());
                    }
                }
            }
        }
        for card in summary["cards"].as_array().unwrap() {
            let title = s.view.records[card["id"].as_str().unwrap()]["title"]
                .as_str()
                .unwrap();
            assert!(
                !title.starts_with(|ch: char| ch.is_lowercase()),
                "{name}: an answer starts in lower case: {title}"
            );
        }
        let problems: Vec<String> = texts
            .iter()
            .filter_map(|text| wording_problem(text).map(|why| format!("{why}: {text}")))
            .collect();
        assert!(problems.is_empty(), "{name}: {problems:#?}");
    }
}
