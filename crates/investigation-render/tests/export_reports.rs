//! The `case-report` and `analysis-report` exports (W11.04).
//!
//! - Scenarios A, C and D: the checked-in workspaces under
//!   `fixtures/vault-goldens/`, copied to a temporary folder and exported for
//!   every audience. Their records are `internal`, so restricted and internal
//!   exports are complete and public withholds every record.
//! - A small causal case built through real operations, in the shape of
//!   Scenario B's measurements: repeated runs with typed measurement fields,
//!   a causal test, a validated conclusion whose support is retracted
//!   afterwards (a stale review basis), a conclusion with confidence and
//!   likelihood, and a conclusion resting on a restricted observation.
//!
//! Every report is checked for its fixed section order, the elements §15.4
//! requires, byte-identical output for the same inputs, and that nothing
//! withheld appears in any byte or file name.

use std::{fs, path::Path};

use investigation_core::{
    basis::basis_digest,
    command::RevisionRef,
    identity::Id,
    measurement_flags,
    review_ops::required_read_set,
    wire::{CommitResult, Receipt},
};
use investigation_render::{
    Audience, VerifiedSnapshot,
    export::{
        Caveat, ExportPlan, ExportSnapshot, IdentifierMode, Pin, Retained, kind, plan_export,
        plan_export_remap,
    },
};
use investigation_store::{Store, Workspace};
use serde_json::{Value, json};

const KINDS: [&str; 2] = ["case-report", "analysis-report"];
const AUDIENCES: [Audience; 3] = [Audience::Public, Audience::Internal, Audience::Restricted];
const SCENARIOS: [&str; 4] = ["scenario-a", "scenario-b", "scenario-c", "scenario-d"];

/// The sections a plain case-report may have, in order (bn-ug5e). Each
/// but the appendix is left out when it would list nothing.
/// The sections of an answer-first case report, in order (ADR 0028 items 2
/// and 4); "Answer" stands for "Answer N" too.
const CASE_SECTIONS: &[&str] = &[
    "Answer",
    "Earlier answers",
    "Other results",
    "What is known",
    "Live explanations",
    "Ruled out",
    "Decisions",
    "Open questions",
    "Human files relied on",
    "Appendix: records and verification",
];
/// The sections of a finding-first analysis report, in order (ADR 0028,
/// bn-3m2y); "Finding" stands for "Finding N" too.
const ANALYSIS_SECTIONS: &[&str] = &[
    "Finding",
    "Earlier findings",
    "What is known",
    "Live explanations",
    "Ruled out",
    "Runs that are not evidence",
    "Other measurements",
    "Other observations",
    "Decisions",
    "Open questions",
    "Appendix: records and verification",
];
/// The parts of an answer or finding, `##` sections of their own when the
/// report has one.
const PARTS: &[&str] = &[
    "Why",
    "Evidence",
    "Measurements",
    "Alternatives considered",
    "Reproduce",
    "Caveats and what would change this",
    "Uncertainty and what would change this",
];

// ------------------------------------------------------------- Scenarios

/// Directories a workspace must have; git keeps no empty directory.
const REQUIRED: [&str; 13] = [
    "state/cases",
    "state/events",
    "state/blobs/sha256",
    "state/checkpoints",
    "state/staging",
    "state/locks",
    "state/tmp",
    "cache",
    "local",
    "exports",
    "vault/Notes",
    "vault/Boards",
    "vault/Inbox",
];

fn copy(from: &Path, to: &Path, reverse: bool) {
    fs::create_dir_all(to).unwrap();
    let mut entries: Vec<_> = fs::read_dir(from)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    if reverse {
        entries.reverse();
    }
    for path in entries {
        let destination = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy(&path, &destination, reverse);
        } else {
            fs::copy(&path, &destination).unwrap();
        }
    }
}

/// A copy of one checked-in scenario workspace, opened.
fn scenario(name: &str, target: &Path, reverse: bool) -> Store {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/vault-goldens")
        .join(name)
        .join("workspace");
    copy(&source, target, reverse);
    for directory in REQUIRED {
        fs::create_dir_all(target.join(directory)).unwrap();
    }
    Store::open(Workspace::open(target).unwrap())
}

fn cases(store: &Store) -> Vec<Id> {
    let mut cases: Vec<Id> = fs::read_dir(store.workspace().root().join("state/cases"))
        .unwrap()
        .map(|entry| {
            entry
                .unwrap()
                .file_name()
                .into_string()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect();
    cases.sort();
    cases
}

fn plan(store: &mut Store, case: Id, name: &str, audience: Audience) -> ExportPlan {
    let snapshot = ExportSnapshot::read(store, case, &Pin::default()).unwrap();
    plan_export(kind(name).unwrap(), &snapshot, audience).unwrap()
}

/// The report's text with canonical IDs: a remapped (public) export is
/// restored through the publisher's mapping, so a check for a canonical ID
/// means the same thing in every audience. [`raw_text`] is what is written.
fn text(plan: &ExportPlan) -> String {
    String::from_utf8(plan.identifiers().restore(raw_text(plan).as_bytes())).unwrap()
}

fn raw_text(plan: &ExportPlan) -> String {
    assert_eq!(plan.files().entries().len(), 1);
    let name = format!("{}.md", plan.kind().name);
    String::from_utf8(plan.files().entry(&name).unwrap().content().to_vec()).unwrap()
}

/// [`bytes`] restored to canonical IDs, for leak checks by canonical ID.
fn restored(plan: &ExportPlan) -> Vec<(String, String)> {
    let identifiers = plan.identifiers();
    let restore = |text: &str| String::from_utf8(identifiers.restore(text.as_bytes())).unwrap();
    bytes(plan)
        .into_iter()
        .map(|(path, body)| (restore(&path), restore(&body)))
        .collect()
}

/// Every file name and its text, the manifest included.
fn bytes(plan: &ExportPlan) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = plan
        .files()
        .entries()
        .iter()
        .map(|entry| {
            (
                entry.path().as_str().to_owned(),
                String::from_utf8(entry.content().to_vec()).unwrap(),
            )
        })
        .collect();
    out.push((
        "export-manifest.json".to_owned(),
        String::from_utf8(plan.manifest_bytes().to_vec()).unwrap(),
    ));
    out
}

/// The `## ` headings of a report, in order.
fn sections(report: &str) -> Vec<&str> {
    report
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .collect()
}

/// The body of a plain report: everything before its appendix.
fn body(report: &str) -> &str {
    report
        .split("\n## Appendix: records and verification\n")
        .next()
        .unwrap()
}

/// The label a plain report's body gives `id`, read from its appendix.
fn label_of(report: &str, id: &str) -> String {
    let needle = format!(": `{id}` revision");
    report
        .lines()
        .map(str::trim_start)
        .find(|line| line.starts_with("- ") && line.contains(&needle))
        .map(|line| line[2..line.find(&needle).unwrap()].to_owned())
        .unwrap_or_else(|| panic!("{id} is not in the appendix\n{report}"))
}

/// The body block of the record `id` names in a plain report.
fn labelled(report: &str, id: &str) -> String {
    let label = label_of(report, id);
    let body = body(report);
    let heading = format!("\n## {label}\n");
    if body.contains(&heading) || single(body, &label) {
        return answer_text(body, &label);
    }
    block(body, &format!("- {label}: "))
}

/// The block of the answer `label` and every section after it up to the
/// next answer, as one text: a single answer's Why, Evidence and so on sit
/// in `##` sections of their own.
fn answer_text(body: &str, label: &str) -> String {
    let start = body
        .find(&format!("\n## {label}\n"))
        .or_else(|| {
            label
                .strip_suffix(" 1")
                .and_then(|word| body.find(&format!("\n## {word}\n")))
        })
        .unwrap_or_else(|| panic!("{label} not in\n{body}"));
    let rest = &body[start + 1..];
    // The next `##` heading that is not one of the block's own parts.
    let mut end = rest.len();
    let mut at = 1;
    while let Some(next) = rest[at..].find("\n## ") {
        let heading = rest[at + next + 4..].lines().next().unwrap_or_default();
        if !PARTS.contains(&heading) {
            end = at + next + 1;
            break;
        }
        at += next + 1;
    }
    rest[..end].to_owned()
}

/// Whether `label` ("Answer 1", "Finding 1") is the report's only block,
/// headed by its word alone.
fn single(body: &str, label: &str) -> bool {
    label
        .strip_suffix(" 1")
        .is_some_and(|word| body.contains(&format!("\n## {word}\n")))
}

/// Every ID of the case's records, from the appendix lines that name them.
fn appendix_ids(report: &str) -> Vec<String> {
    let appendix = report
        .split("\n## Appendix: records and verification\n")
        .nth(1)
        .unwrap_or_default();
    appendix
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|token| {
            token.split_once('-').is_some_and(|(prefix, rest)| {
                investigation_core::identity::Kind::from_prefix(prefix).is_some()
                    && !rest.is_empty()
                    && rest.chars().all(|c| c.is_ascii_alphanumeric())
            })
        })
        .map(str::to_owned)
        .collect()
}

fn assert_shape(plan: &ExportPlan, label: &str) {
    let report = text(plan);
    let (word, known) = if plan.kind().name == "case-report" {
        ("Answer", CASE_SECTIONS)
    } else {
        ("Finding", ANALYSIS_SECTIONS)
    };
    let mut shown: Vec<&str> = sections(&report)
        .into_iter()
        .map(|section| {
            if section.starts_with(word) && !section.starts_with("Findings") {
                word
            } else {
                section
            }
        })
        .collect();
    shown.dedup();
    // A single block's parts are `##` sections of their own.
    shown.retain(|section| !PARTS.contains(section));
    let mut order = known.iter();
    for section in &shown {
        assert!(
            order.any(|known| known == section),
            "{label}: {section} out of order in {shown:?}"
        );
    }
    assert_eq!(shown.last(), Some(&"Appendix: records and verification"));
    assert_plain(&report, label);
    assert!(report.starts_with("# "), "{label}");
    assert_eq!(
        plan.manifest().versions.renderer,
        match plan.kind().name {
            "case-report" => "inv.export.case-report.v27",
            _ => "inv.export.analysis-report.v20",
        }
    );
    // Confidence and likelihood never share a line, let alone a sentence.
    for line in report.lines() {
        assert!(
            !(line.contains("Confidence") && line.contains("Likelihood")),
            "{label}: {line}"
        );
    }
    // A recorded validation or acceptance is never printed on its own when
    // the effective state differs.
    for line in report.lines() {
        if line.contains("(recorded `validated`") || line.contains("(recorded `accepted`") {
            let effective_matches = line.contains("effective `validated` (recorded `validated`)")
                || line.contains("effective `accepted` (recorded `accepted`)");
            assert!(
                effective_matches || line.contains("which does not hold as it stands"),
                "{label}: {line}"
            );
        }
    }
}

/// A plain report's body names no record by ID alone, and no digest or head
/// hash, and a recorded validation or acceptance that no longer holds is
/// never shown on its own (bn-ug5e). An ID appears only beside its label,
/// "Observation 15 (`obs-1v6`)" or "Observation 5 (`obs-jm8`; …)", where a
/// caveat, a state or a reason names a record (bn-10oy).
fn assert_plain(report: &str, label: &str) {
    // The draft banner's "Next step:" names the case in the `next` command
    // it gives (ADR 0028 item 8); no other line names a record.
    let named: String = body(report)
        .lines()
        .filter(|line| !line.starts_with("Next step: "))
        .collect::<Vec<_>>()
        .join("\n");
    for id in appendix_ids(report) {
        for (at, _) in named.match_indices(&id) {
            let after = &named[at + id.len()..];
            // A longer ID that starts with this one.
            if after.starts_with(|c: char| c.is_ascii_alphanumeric()) {
                continue;
            }
            assert!(
                named[..at].ends_with(" (`")
                    && (after.starts_with("`)") || after.starts_with("`;")),
                "{label}: the body names {id} without its label"
            );
        }
    }
    let body = body(report);
    assert!(!body.contains("sha256:"), "{label}: a digest in the body");
    for line in report.lines() {
        let Some(rest) = line.strip_prefix("- ") else {
            continue;
        };
        let Some((name, detail)) = rest.split_once(": `") else {
            continue;
        };
        for word in ["validated", "accepted"] {
            if detail.contains(&format!("recorded `{word}`, effective `")) {
                let heading = body.contains(&format!("\n## {name}\n")) || single(body, name);
                let item = if heading {
                    answer_text(body, name)
                } else {
                    block(body, &format!("- {name}: "))
                };
                let first = item
                    .lines()
                    .find(|line| line.starts_with("**") || line.starts_with("- "))
                    .unwrap_or_default();
                assert!(
                    first.contains(", but ") || first.contains(" on conditions: "),
                    "{label}: {first}"
                );
            }
        }
    }
}

/// No withheld record is named anywhere in the export, nor any of `above`.
fn assert_nothing_withheld_leaks(plan: &ExportPlan, case: Id, above: &[&str]) {
    let files = restored(plan);
    for exclusion in plan.exclusions() {
        if exclusion.id == case {
            continue; // The case ID names the snapshot the export is of.
        }
        let id = exclusion.id.to_string();
        for (path, body) in &files {
            assert!(!path.contains(&id), "{path} names withheld {id}");
            assert!(!body.contains(&id), "{path} names withheld {id}");
        }
    }
    for needle in above {
        for (path, body) in &files {
            assert!(
                !path.contains(needle) && !body.contains(needle),
                "{path}: {needle}"
            );
        }
    }
}

fn each_scenario_export(audience: Audience, check: impl Fn(&str, Id, &ExportPlan)) {
    let directory = tempfile::tempdir().unwrap();
    for name in SCENARIOS {
        let mut store = scenario(name, &directory.path().join(name), false);
        for case in cases(&store) {
            for report in KINDS {
                let plan = plan(&mut store, case, report, audience);
                assert_shape(&plan, &format!("{name} {case} {report}"));
                check(name, case, &plan);
            }
        }
    }
}

#[test]
fn restricted_reports_of_scenarios_a_c_d_are_complete_and_carry_no_caveat() {
    each_scenario_export(Audience::Restricted, |name, case, plan| {
        assert!(plan.complete(), "{name} {case}: {:?}", plan.exclusions());
        assert!(plan.caveated().is_empty());
        let report = text(plan);
        assert!(
            !report.contains("- Caveat: Material that")
                && !report.contains("- Caveat: Part of what"),
            "{name} {case}"
        );
        assert!(
            report.contains("| Audience | `restricted` |")
                || report.contains("- Audience: restricted. ")
        );
    });
}

#[test]
fn internal_reports_of_scenarios_a_c_d_are_complete_and_carry_no_caveat() {
    each_scenario_export(Audience::Internal, |name, case, plan| {
        assert!(plan.complete(), "{name} {case}: {:?}", plan.exclusions());
        assert!(plan.caveated().is_empty());
        let report = text(plan);
        assert!(
            !report.contains("- Caveat: Material that")
                && !report.contains("- Caveat: Part of what"),
            "{name} {case}"
        );
        assert!(!report.contains("Not included for this audience"));
    });
}

#[test]
fn public_reports_of_scenarios_a_c_d_withhold_every_internal_record() {
    let directory = tempfile::tempdir().unwrap();
    for name in SCENARIOS {
        let mut store = scenario(name, &directory.path().join(name), false);
        for case in cases(&store) {
            let replay = store.case(case).unwrap();
            let titles: Vec<String> = replay
                .state
                .records()
                .filter_map(|record| record.body.get("title").and_then(Value::as_str))
                .map(str::to_owned)
                .collect();
            for report in KINDS {
                let plan = plan(&mut store, case, report, Audience::Public);
                let label = format!("{name} {case} {report}");
                assert_shape(&plan, &label);
                assert!(!plan.complete(), "{label}");
                assert!(plan.caveated().is_empty(), "{label}");
                let text = text(&plan);
                assert!(
                    text.contains("- Not included for this audience.")
                        || text.contains("The case record is not included for this audience."),
                    "{label}"
                );
                assert!(!text.contains("- Caveat: "), "{label}");
                // Every record of these scenarios is internal: nothing but the
                // case ID that names the snapshot is shown.
                for record in replay.state.records() {
                    if record.header.id != case {
                        assert!(!text.contains(&record.header.id.to_string()), "{label}");
                    }
                }
                let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
                assert_nothing_withheld_leaks(&plan, case, &titles);
            }
        }
    }
}

#[test]
fn reports_of_scenarios_a_c_d_are_byte_identical_for_the_same_inputs() {
    let directory = tempfile::tempdir().unwrap();
    for name in SCENARIOS {
        let mut first = scenario(name, &directory.path().join(name).join("a"), false);
        let mut second = scenario(name, &directory.path().join(name).join("b"), true);
        for case in cases(&first) {
            for report in KINDS {
                for audience in AUDIENCES {
                    let one = plan(&mut first, case, report, audience);
                    let again = plan(&mut first, case, report, audience);
                    let other = plan(&mut second, case, report, audience);
                    assert_eq!(bytes(&one), bytes(&again), "{name} {case} {report}");
                    assert_eq!(bytes(&one), bytes(&other), "{name} {case} {report}");
                    assert_eq!(one.manifest().export_id, other.manifest().export_id);
                }
            }
        }
    }
}

fn exported(name: &str, report: &str) -> Vec<(Id, String)> {
    let directory = tempfile::tempdir().unwrap();
    let mut store = scenario(name, &directory.path().join(name), false);
    cases(&store)
        .into_iter()
        .map(|case| {
            (
                case,
                text(&plan(&mut store, case, report, Audience::Internal)),
            )
        })
        .collect()
}

/// The line naming `needle` and every line under it that is indented
/// deeper, up to the next line at the same or a shallower depth.
fn block<'r>(report: &'r str, needle: &str) -> String {
    let lines: Vec<&'r str> = report.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{needle} not in report"));
    let depth = |line: &str| line.len() - line.trim_start().len();
    let base = depth(lines[start]);
    let mut out = vec![lines[start]];
    out.extend(
        lines[start + 1..]
            .iter()
            .take_while(|line| line.is_empty() || depth(line) > base)
            .copied(),
    );
    out.join("\n")
}

#[test]
fn scenario_a_case_report_contains_every_required_element() {
    let reports = exported("scenario-a", "case-report");
    let main = &reports
        .iter()
        .find(|(_, text)| text.contains("synthetic lookup stall"))
        .unwrap()
        .1;
    // The status line, then the case's framing; the mode is in the appendix.
    // The case is closed, but Answer 2 is not validated, so it is not final
    // as `report draft` reads it (bn-i2dd).
    assert!(main.contains(
        "\n**Draft.** Closed as answered on 2026-12-07, but not final: Answer 2 is not \
         validated.\n"
    ));
    assert!(!main.contains("**Final.**"));
    assert!(
        main.contains("- Reopen condition: A comparable scheduler-only toggle changes the result.")
    );
    assert!(main.contains(
        "- The case: `case-t18` revision 2, status `closed`, outcome `answered`, mode `explain`."
    ));
    // Plans and runs are listed in the appendix; a run whose results the
    // answers do not use stays visible under "Other results".
    assert_eq!(label_of(main, "q-1ls"), "Question 1");
    let inquiry = block(main, "- Plan 1: `inq-2we`");
    for element in [
        "  - Method: ",
        "  - Control: ",
        "  - Limit: ",
        "  - Desired observation: ",
    ] {
        assert!(inquiry.contains(element), "{element}\n{inquiry}");
    }
    let other = body(main).split("\n## Other results\n").nth(1).unwrap();
    assert!(
        other.contains(
            "- Inspect trace with an unmapped, jumping clock: execution completed, evidence \
             validity invalid. Its results cannot be trusted, so they are not evidence either way."
        ),
        "{other}"
    );
    // Answer first (ADR 0028): the validated answer leads, with why it
    // holds, its evidence quoted under it, its rival and its caveats.
    let validated = labelled(main, "concl-3gc");
    assert!(validated.starts_with("## Answer 1\n"), "{validated}");
    for element in [
        // bn-vne1: the blindspot review of an earlier version is named;
        // the validating review is not the only one.
        "Validated: a review accepted it on the recorded evidence. Reviewed last: in a separate \
         session that saw the answer, after a review of an earlier version that found gaps.",
        "- Answers: Which factor explains the connection-hold overshoot in the retained workload?",
        "- Scope: Synthetic build family build-7c2a",
        " Significance: Release the connection",
        "### Why\n\n- Confirmed explanation: A checked-out connection is held during the \
         asynchronous wait. Role: trigger.",
        "- Causal test of `release_before_await`: `28007 ms` before the change, `102 ms` with it, \
         `28104 ms` when it was undone. The failure boundary is at least `25000 ms`.",
        "- Reasoning: not recorded.",
        // The quote under the claim: the file and line, its state and an
        // inert block (bn-1sob, ADR 0028 item 6).
        "### Evidence\n\nThe slow trace records a 28-second callback wait. `trace-slow.json` line \
         16, quote verified:\n```text\ncallback returned after 28 seconds\n```\n",
        "Measured `28007 ms`. `trace-slow.json` the whole file, no quote; selector verified. How \
         it was read: ",
        // ADR 0029: a rival in `contradiction_refs` is named against the
        // claim, not ruled out.
        "### Alternatives considered\n\nScheduler delay alone accounts for the connection-hold \
         overshoot. **Still open:** the answer does not rule it out.",
        "- Caveat: The scheduler may contribute",
        "- Would change it: The failure persists with the supposed factor isolated.\n",
        "- Reviewer's caveat: Only the scoped fixture workload was tested.",
        "- A blindspot review found gaps.",
        "- Still unknown: The scheduler's independent contribution",
    ] {
        assert!(validated.contains(element), "{element}\n{validated}");
    }
    assert!(!validated.contains("severity score"));
    assert!(main.contains("quotes artifact `art-1c6` revision 1 of source `src-358` revision 1"));
    // The candidate with the same statement says what it shares instead of
    // repeating it.
    let candidate = labelled(main, "concl-ibs");
    assert!(
        candidate.contains("Candidate: put forward as an answer, not yet reviewed."),
        "{candidate}"
    );
    assert!(
        candidate.contains(
            "- Question, scope, significance and alternatives considered: the \
             same as Answer 1."
        ),
        "{candidate}"
    );
    assert!(candidate.contains("`0 count` with it"), "{candidate}");
    // Confidence, the review's method and basis are in the appendix.
    assert!(
        main.contains(
            "  - Method: Read the retained captures for the control, toggle, and reversal."
        )
    );
    // The retrospective's account, with exact references, in the appendix.
    let retrospective = block(main, "- Retrospective 1: `retro-2im`");
    assert!(retrospective.contains("describes the case at sequence 29"));
    assert!(retrospective.contains("  - Effective step: "));
    assert!(retrospective.contains(
        "  - Invalid or misleading step: The unmapped clock could not order events. (support \
         `run-1da`)"
    ));
    assert!(retrospective.contains("  - No reusable lesson: "));
}

/// Plan 15.4, item by item, for the analysis report: reproduction
/// conditions, baselines, runs and controls, uncertainty, and the
/// root-cause or measurement assessment (bn-3m2y).
#[test]
fn scenario_a_analysis_report_contains_every_required_element() {
    let reports = exported("scenario-a", "analysis-report");
    let main = &reports
        .iter()
        .find(|(_, text)| text.contains("synthetic lookup stall"))
        .unwrap()
        .1;
    let finding = labelled(main, "concl-3gc");
    // A part is `###` under "Finding N", `##` under a single "Finding".
    let part = |name: &str| -> String {
        finding
            .split(&format!("## {name}\n"))
            .nth(1)
            .unwrap_or_else(|| panic!("{name} missing\n{finding}"))
            .split("\n#")
            .next()
            .unwrap()
            .to_owned()
    };
    for (element, found) in [
        // Repro conditions: the run environment, and the plan in the
        // appendix with its method, controls and limits.
        (
            "repro conditions",
            part("Reproduce").contains(
                "- Environment, Measure the slow capture: Synthetic build family build-7c2a, \
                 burst-3-40-concurrent",
            ),
        ),
        (
            "repro conditions: the plan",
            ["  - Method: ", "  - Control: ", "  - Limit: "]
                .iter()
                .all(|element| block(main, "- Plan 1: `inq-2we`").contains(element)),
        ),
        // Baselines: the baseline row first, then what each run changed.
        (
            "baselines",
            part("Measurements").contains(
                "| Measure the slow capture | nothing (baseline) | `28007 ms` | valid | not \
                 recorded |\n| Enable release before await | `release_before_await` | `102 ms` |",
            ),
        ),
        // Runs and controls: the measurement table with validity, and the
        // invalid run listed as not evidence, never as support.
        (
            "runs",
            part("Measurements")
                .trim_start()
                .starts_with("| Run | Changed | Value | Validity | Window |\n"),
        ),
        (
            "an invalid run is not evidence",
            body(main)
                .split("\n## Runs that are not evidence\n")
                .nth(1)
                .is_some_and(|rest| {
                    rest.contains("- Inspect trace with an unmapped, jumping clock: invalid.")
                }),
        ),
        (
            "controls: what each run changed",
            block(main, ": `run-2i5` revision")
                .contains("  - Variables changed: `release_before_await`."),
        ),
        // Uncertainty, and what would change the finding.
        (
            "uncertainty",
            part("Uncertainty and what would change this").contains(
                "- Caveat: The scheduler may contribute; the incompatible-build trial cannot \
                 isolate its effect.",
            ),
        ),
        (
            "what would change it",
            part("Uncertainty and what would change this").contains(
                "- Would change it: The failure persists with the supposed factor isolated.",
            ),
        ),
        // The root-cause assessment: the finding, its confirmed
        // explanation and causal test, and the rival it leaves open.
        (
            "root-cause assessment",
            finding.starts_with(
                "## Finding 1\n\n**Holding the database connection across the asynchronous wait \
                 explains the overshoot in these recorded attempts.** Validated:",
            ),
        ),
        (
            "causal account",
            part("Why").contains(
                "- Causal test of `release_before_await`: `28007 ms` before the change, `102 ms` \
                 with it, `28104 ms` when it was undone.",
            ),
        ),
        (
            "alternatives",
            part("Alternatives considered")
                .contains("Scheduler delay alone accounts for the connection-hold overshoot."),
        ),
        // How each value was read stays in the appendix too (Scenario A
        // records no typed measurement fields; Scenario B's test checks
        // them).
        (
            "how each value was read",
            block(main, ": `obs-2tn` revision").contains("  - Extraction method: "),
        ),
    ] {
        assert!(found, "{element}\n{main}");
    }
}

/// Plan 15.4, item by item, for the decision record of Scenario C: context,
/// options, hard constraints, criteria, evidence, choice, tradeoffs,
/// consequences, revisit trigger and the unresolved blindspot and criterion
/// warnings (bn-3m2y). A decision is never worded as a validated finding
/// (plan 15.3).
#[test]
fn scenario_c_decision_record_contains_every_required_element() {
    let reports = exported("scenario-c", "decision-record");
    let main = &reports[0].1;
    let shown = body(main);
    for (element, needle) in [
        (
            "context",
            "- Objective: Choose a queue for the synthetic application. Why it matters: Select a \
             maintainable queue with recoverable acknowledged jobs.\n",
        ),
        (
            "context: the question",
            "- Answers: Which queue design should the application use?\n",
        ),
        (
            "options",
            "\n### Options considered\n\nAll three options are eligible",
        ),
        ("hard constraints", " (hard, at most 60 seconds) |"),
        (
            "hard constraints to verify",
            "- Condition to verify, Recovery time after acknowledged enqueue: ",
        ),
        (
            "criteria",
            "| Option | Recovery time after acknowledged enqueue (hard, at most 60 seconds) | ",
        ),
        ("criteria: soft and weighted", " (soft, weight 2) |"),
        (
            "evidence",
            "\n### Evidence\n\nMeasured `110 seconds`. `recovery-tests.json`",
        ),
        (
            "choice",
            "\n## Choice 1\n\n**Retain database-backed queue (do-nothing baseline).** Proposed, not accepted.",
        ),
        (
            "tradeoffs",
            "- Trade-off: The benchmark suggests higher enqueue latency; costs are estimates.\n",
        ),
        (
            "consequences",
            "- Consequence: Retain the existing database queue pending the hard-condition check.\n",
        ),
        (
            "revisit trigger",
            "- Reopen when: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day.\n",
        ),
        (
            "criterion warning",
            "Needs review: the limit on recovery time after acknowledged enqueue changed from \
             at most 300 seconds to at most 60 seconds after it was written.",
        ),
        (
            "blindspot warning",
            "- A challenge to the earlier decision found gaps: ",
        ),
        ("unknown hard cell", "| unknown |"),
        (
            "earlier decision",
            "\n## Earlier decisions\n\n- Retain database-backed queue (do-nothing baseline): accepted on two conditions, then replaced by Choice 1.",
        ),
    ] {
        assert!(shown.contains(needle), "{element}: {needle}\n{main}");
    }
    let words = shown.to_lowercase();
    assert!(
        !words
            .split(|c: char| !c.is_alphabetic())
            .any(|word| word == "validated"),
        "{main}"
    );
}

#[test]
fn an_inconclusive_case_says_so_with_its_reopen_condition() {
    for report in KINDS {
        // Both kinds say it under their status line (bn-ug5e, bn-3m2y).
        let status_of = |text: &str| -> String { body(text).to_owned() };
        let a = exported("scenario-a", report);
        let sample = &a
            .iter()
            .find(|(_, text)| text.contains("matched production sample"))
            .unwrap()
            .1;
        let status = status_of(sample);
        assert!(
            status.contains(
                "**Final.** Closed as inconclusive on 2026-12-07.\n\nThis case is inconclusive"
            ),
            "{status}"
        );
        assert!(sample.contains("- Reopen condition: A compatible sample is supplied."));
        assert!(sample.contains("- Retrospective waived: "));

        let c = exported("scenario-c", report);
        let status = status_of(&c[0].1);
        assert!(status.contains("This case is inconclusive"), "{report}");
        assert!(c[0].1.contains(
            "- Reopen condition: A reviewed comparison addresses the 60-second threshold"
        ));

        // An open case says it is not settled. (Every golden case is closed
        // since the ADR 0026 rebuild, so the open one is made here.)
        let directory = tempfile::tempdir().unwrap();
        let mut store = scenario("scenario-d", &directory.path().join("open"), false);
        let open = submit(
            &mut store,
            &format!("open-{report}"),
            None,
            "case.create",
            json!({"mode":"explore", "title":"Is the north gauge drifting?"}),
            json!([]),
        )
        .created[0]
            .id;
        let open_id = open.to_string();
        let open = text(&plan(&mut store, open, report, Audience::Internal));
        // With no answer yet, the draft banner (bn-hs4l) says so and points
        // at `next`.
        assert!(
            open.contains(&format!(
                "**Draft.** No answer is recorded yet; what follows may change.\n\nNext step: \
                 `investigation --case {open_id} next` names it.\n"
            )),
            "{open}"
        );
    }
}

#[test]
fn scenario_c_marks_superseded_decisions_and_stale_acceptance() {
    let report = &exported("scenario-c", "case-report")[0].1;
    let successor = label_of(report, "dec-1l6");
    let superseded = labelled(report, "dec-344");
    assert!(
        superseded
            .lines()
            .next()
            .unwrap()
            .contains(&format!(" Replaced by {successor} (`dec-1l6`). ")),
        "{superseded}"
    );
    assert!(report.contains("recorded `superseded`, accepted with review `rev-3oj` revision 1, superseded by `dec-1l6` revision 1."));
    let later = labelled(report, "dec-1l6");
    assert!(later.contains(&format!(
        "Replaces {} (`dec-344`).",
        label_of(report, "dec-344")
    )));
    // The case report lists each decision in one line (bn-aug0); the
    // decision record says why the earlier acceptance needs review.
    let record = &exported("scenario-c", "decision-record")[0].1;
    let earlier = body(record);
    assert!(
        earlier.contains(
            "Needs review: the limit on recovery time after acknowledged enqueue changed from at \
             most 300 seconds to at most 60 seconds after it was written."
        ),
        "{earlier}"
    );
}

#[test]
fn scenario_d_annotates_withdrawn_inputs_where_they_are_cited() {
    let report = &exported("scenario-d", "case-report")[0].1;
    assert!(
        body(report).contains(
            "64 frames. Needs review: Source 1 (`src-ubt`) was withdrawn. Partly withdrawn from use as \
             evidence. `primary-specification.txt` line 14, quote verified:\n```text\n"
        ),
        "{report}"
    );
    let validated = labelled(report, "concl-mjq");
    assert!(validated.starts_with("## Answer 1\n"), "{validated}");
    assert!(validated.contains(
        "\n- Would change it: A later erratum or a conformance statement for the named build.\n"
    ));
    // The stale assessment is annotated in place where the conclusion
    // cites it; its confidence is in the appendix.
    assert!(
        validated.contains(
            "- Recorded against it: The specification, a trade article and a blog all state 64 \
             frames. Needs review: Source 1 (`src-ubt`) was withdrawn."
        ),
        "{validated}"
    );
    let appendix = block(report, "- Answer 1: `concl-mjq`");
    assert!(appendix.contains("  - Confidence: `low`."), "{appendix}");
}

// --------------------------------------------------- A causal case, built

const ACTOR: &str = "agent:export-reports-test";
const RESTRICTED: &str = "HERONMARK";
const QUOTE: &str = "p99 went from 12 ms to 41 ms ```";

fn reference(id: Id, revision: u64) -> Value {
    json!({"id":id, "revision":revision})
}

fn submit(
    store: &mut Store,
    key: &str,
    case: Option<Id>,
    op: &str,
    payload: Value,
    preconditions: Value,
) -> Receipt {
    let input = json!({
        "schema_version":"inv.command.v1", "command_id":key, "case_id":case,
        "actor":ACTOR, "preconditions":preconditions, "operations":[{"op":op, "payload":payload}]
    });
    let receipt = store
        .record(&serde_json::to_vec(&input).unwrap())
        .unwrap_or_else(|failure| panic!("{key}: {failure:?}"));
    assert_eq!(
        receipt.result,
        CommitResult::Committed,
        "{key}: {receipt:?}"
    );
    receipt
}

fn create(store: &mut Store, key: &str, case: Id, op: &str, payload: Value) -> Id {
    submit(store, key, Some(case), op, payload, json!([])).created[0].id
}

fn current(
    store: &mut Store,
    case: Id,
    id: Id,
) -> (investigation_core::state::Record, Vec<RevisionRef>) {
    let snapshot = VerifiedSnapshot::read(store).unwrap();
    let case = snapshot.case(case).unwrap();
    let record = case.state().current(id).unwrap().clone();
    let read_set = required_read_set(case.state(), &record).unwrap();
    (record, read_set)
}

fn run(
    store: &mut Store,
    key: &str,
    case: Id,
    changed: &[&str],
    validity: &str,
    extra: Value,
) -> Id {
    let mut payload = json!({
        "intent":{"kind":"exploration", "intent":format!("{key} intent")},
        "producer":"agent:producer", "artifact_refs":[],
        "environment":"Synthetic build 9 on the warm path",
        "execution_status":"completed", "evidence_completeness":"complete",
        "evidence_validity":validity,
        "evidence_kind":if changed.is_empty() { "observational" } else { "interventional" },
        "variables_changed":changed
    });
    for (key, value) in extra.as_object().unwrap() {
        payload[key] = value.clone();
    }
    create(store, key, case, "run.record", payload)
}

/// A measurement read from one line of the retained capture.
fn measured(
    store: &mut Store,
    key: &str,
    case: Id,
    (line, value): (u64, &str),
    run: Id,
    changed: &[&str],
    capture: &(Id, Value),
) -> Id {
    create(
        store,
        key,
        case,
        "observation.add",
        json!({
            "value":{"kind":"measurement", "value":value, "unit":"ms"},
            "basis":{"kind":"source", "artifact_ref":reference(capture.0, 1),
                "selector":{"schema_version":"inv.selector.v1", "artifact_digest":capture.1["digest"],
                    "selector":{"type":"text_lines", "start_line":line, "end_line":line,
                        "encoding":"utf-8", "parser_version":"inv.text.utf8.v1"}},
                "text_quote":null},
            "extraction_method":"Read the p99 from the capture line.", "validity":"valid",
            "quality":[], "limitations":[format!("{key} covers a synthetic workload only.")],
            "evidence_kind":if changed.is_empty() { "observational" } else { "interventional" },
            "variables_changed":changed, "observed_at":null, "run_ref":reference(run, 1)
        }),
    )
}

fn conclusion(store: &mut Store, key: &str, case: Id, support: &[Id], extra: Value) -> Id {
    let mut payload = json!({
        "statement":format!("{key} statement"), "scope":"The synthetic warm path only.",
        "significance":"Keep the arena on the warm path.",
        "support_refs":support.iter().map(|id| reference(*id, 1)).collect::<Vec<_>>(),
        "contradiction_refs":[], "caveats":[format!("{key} recorded caveat")],
        "causal_factors":[], "confidence":null, "likelihood":null
    });
    for (key, value) in extra.as_object().unwrap() {
        payload[key] = value.clone();
    }
    create(store, key, case, "conclusion.create", payload)
}

struct Causal {
    _directory: tempfile::TempDir,
    store: Store,
    case: Id,
    validated: Id,
    retracted: Id,
    judged: Id,
    resting: Id,
    secret: Id,
}

fn causal() -> Causal {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("workspace");
    Workspace::init(&root, true).unwrap();
    let config = root.join("investigation.toml");
    let contents = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        contents.replace("import_roots = []", "import_roots = [\".\"]"),
    )
    .unwrap();
    let mut store = Store::open(Workspace::open(&root).unwrap());
    let s = &mut store;
    let case = submit(
        s,
        "case",
        None,
        "case.create",
        json!({"title":"Why did p99 rise after the allocator change?", "mode":"explain"}),
        json!([]),
    )
    .created[0]
        .id;
    // A quoted capture backs the validated conclusion with verified bytes.
    let path = root.join("capture.txt");
    fs::write(&path, format!("start\n{QUOTE}\n41\n40\n12\n42\n77\n")).unwrap();
    let manifest = json!({
        "schema_version":"inv.ingest.v1", "command_id":"capture", "actor":ACTOR, "case_id":case,
        "source":{"title":"capture", "format":"text/plain"},
        "paths":[path], "classification":"internal", "extract_text":true
    });
    let capture = s
        .ingest(&serde_json::to_vec(&manifest).unwrap(), None)
        .unwrap_or_else(|failure| panic!("{failure:?}"));
    let capture = serde_json::to_value(&capture.items[0]).unwrap();
    let derivative: Id = capture["derivative_id"].as_str().unwrap().parse().unwrap();
    let capture = (derivative, capture);
    let question = create(
        s,
        "question",
        case,
        "question.create",
        json!({"wording":"Did the allocator change raise p99?", "importance":"normal"}),
    );
    let factor = create(
        s,
        "factor",
        case,
        "hypothesis.create",
        json!({"question_ref":reference(question, 1), "statement":"The allocator change raises p99.",
            "assumption_refs":[], "rival_refs":[], "applicability":"Warm path",
            "possible_falsifiers":["p99 stays high with the old allocator."]}),
    );
    // A repetition series: two repeats sharing one setup run, one of them
    // with incomplete evidence.
    let setup = run(s, "setup", case, &[], "valid", json!({}));
    let repeat = |id: &str| {
        json!({"series":"warm-path", "acquisition":{"namespace":"bench", "external_id":id},
            "setup_refs":[reference(setup, 1)]})
    };
    let fields = json!({
        "workload":{"state":"known", "value":"read90-write10"},
        "sample_count":{"state":"known", "value":95},
        "statistic":{"state":"known", "value":{"kind":"quantile", "quantile":"0.99",
            "population":{"state":"known", "value":"completed_attempts"},
            "combination":{"state":"known", "value":"single_run"}}},
        "attempts":{
            "started":{"count":{"state":"known", "value":100}, "definition":{"state":"known", "value":"Requests sent."}},
            "observed":{"count":{"state":"known", "value":95}, "definition":{"state":"known", "value":"Requests that finished."}}
        },
        "trial_order":{"state":"known", "value":"sequential"}
    });
    let baseline_run = run(
        s,
        "baseline-run",
        case,
        &[],
        "valid",
        json!({"repetition":repeat("attempt-1"), "measurement":fields}),
    );
    let partial_run = run(
        s,
        "partial-run",
        case,
        &[],
        "valid",
        json!({"repetition":repeat("attempt-2"), "evidence_completeness":"partial"}),
    );
    let treatment_run = run(
        s,
        "treatment-run",
        case,
        &["old_allocator"],
        "valid",
        json!({}),
    );
    let reversal_run = run(
        s,
        "reversal-run",
        case,
        &["old_allocator"],
        "valid",
        json!({}),
    );
    let baseline = measured(s, "baseline", case, (3, "41"), baseline_run, &[], &capture);
    let _partial = measured(s, "partial", case, (4, "40"), partial_run, &[], &capture);
    let treatment = measured(
        s,
        "treatment",
        case,
        (5, "12"),
        treatment_run,
        &["old_allocator"],
        &capture,
    );
    let reversal = measured(
        s,
        "reversal",
        case,
        (6, "42"),
        reversal_run,
        &["old_allocator"],
        &capture,
    );

    let quoted = create(
        s,
        "quoted",
        case,
        "observation.add",
        json!({
            "value":{"kind":"text", "statement":"p99 rose after the allocator change."},
            "basis":{"kind":"source", "artifact_ref":reference(capture.0, 1),
                "selector":{"schema_version":"inv.selector.v1", "artifact_digest":capture.1["digest"],
                    "selector":{"type":"text_lines", "start_line":2, "end_line":2,
                        "encoding":"utf-8", "parser_version":"inv.text.utf8.v1"}},
                "text_quote":{"exact":QUOTE}},
            "validity":"valid", "quality":[], "limitations":["One capture."],
            "evidence_kind":"observational", "variables_changed":[]
        }),
    );

    // A validated causal conclusion whose support is retracted afterwards.
    let validated = conclusion(
        s,
        "validated",
        case,
        &[quoted, baseline, treatment, reversal],
        json!({
            "causal_factors":[{"hypothesis_ref":reference(factor, 1), "role":"trigger"}],
            "causal_test":{"variable":"old_allocator", "factor_ref":reference(factor, 1),
                "baseline":reference(baseline, 1), "treatment":reference(treatment, 1),
                "reversal":reference(reversal, 1),
                "failure_boundary":{"operator":"at_least", "value":"30", "unit":"ms"}}
        }),
    );
    let (record, read_set) = current(s, case, validated);
    let mut preconditions = vec![json!(record.reference())];
    preconditions.extend(read_set.iter().map(|reference| json!(reference)));
    submit(
        s,
        "request-review",
        Some(case),
        "conclusion.request_review",
        json!({"conclusion_ref":reference(validated, 1)}),
        json!(preconditions),
    );
    let (record, read_set) = current(s, case, validated);
    let review = create(
        s,
        "review",
        case,
        "review.submit",
        json!({
            "kind":"validation", "subject_ref":record.reference(),
            "basis_digest":basis_digest(&record).unwrap(), "read_set":read_set,
            "method":"Read the captures.", "materials_examined":[reference(quoted, 1)],
            "shared_dependencies":[], "objection_refs":[], "verdict":"supports",
            "caveats":["Synthetic captures only."], "context_isolation":"fresh_context_unblinded",
            "context":{
                "saw_original_conclusion":{"state":"known","value":true},
                "gathered_new_evidence":{"state":"known","value":false},
                "method_or_source_changes":[], "activity":"Read the recorded basis.",
                "dependencies":"shared", "dependence_basis":"Same captures."
            }
        }),
    );
    let (record, read_set) = current(s, case, validated);
    let mut preconditions = vec![json!(record.reference()), reference(review, 1)];
    preconditions.extend(read_set.iter().map(|reference| json!(reference)));
    submit(
        s,
        "validate",
        Some(case),
        "conclusion.validate",
        json!({"conclusion_ref":record.reference(), "review_ref":reference(review, 1)}),
        json!(preconditions),
    );
    submit(
        s,
        "retract",
        Some(case),
        "observation.retract",
        json!({"observation_ref":reference(reversal, 1),
            "revision_reason":"The reversal capture came from another build."}),
        json!([]),
    );

    // Confidence and likelihood, recorded together, rendered apart.
    let judged = conclusion(
        s,
        "judged",
        case,
        &[baseline],
        json!({
            "confidence":{"level":"low", "rationale":"One baseline capture.",
                "limitations":["One build."], "what_would_change_it":"A second build.",
                "downgrade_reasons":{"completeness":"concern", "consistency":"ok",
                    "directness":"ok", "precision":"not_assessed", "validity":"ok"}},
            "likelihood":{"estimate":"likely", "resolution_condition":"The next rerun repeats it."}
        }),
    );

    // A conclusion resting on a restricted measurement.
    let secret = measured(
        s,
        &format!("{RESTRICTED}-secret"),
        case,
        (7, "77"),
        baseline_run,
        &[],
        &capture,
    );
    let resting = conclusion(s, "resting", case, &[secret], json!({}));
    let subject = current(s, case, secret).0.reference();
    submit(
        s,
        "raise",
        Some(case),
        "classification.raise",
        json!({"subject_ref":subject, "level":"restricted", "reason":format!("{RESTRICTED} reason")}),
        json!([]),
    );
    Causal {
        _directory: directory,
        store,
        case,
        validated,
        retracted: reversal,
        judged,
        resting,
        secret,
    }
}

fn causal_plan(fixture: &mut Causal, report: &str, audience: Audience) -> ExportPlan {
    plan(&mut fixture.store, fixture.case, report, audience)
}

/// ADR 0028 items 2 and 6 (bn-2n8v): an answer names every explanation it
/// confirms, a quote two answers share is shown once and called "quoted
/// above" after, and a superseded answer moves to "Earlier answers".
#[test]
fn answers_name_each_confirmed_factor_share_quotes_and_list_earlier_answers() {
    let mut fixture = causal();
    let case = fixture.case;
    let s = &mut fixture.store;
    let snapshot = VerifiedSnapshot::read(s).unwrap();
    let validated = snapshot
        .case(case)
        .unwrap()
        .state()
        .current(fixture.validated)
        .unwrap()
        .clone();
    let quoted = validated.body["support_refs"][0]["id"]
        .as_str()
        .unwrap()
        .parse::<Id>()
        .unwrap();
    let question = create(
        s,
        "second-question",
        case,
        "question.create",
        json!({"wording":"What else raised p99?", "importance":"normal"}),
    );
    let hypothesis = |s: &mut Store, key: &str, statement: &str| {
        create(
            s,
            key,
            case,
            "hypothesis.create",
            json!({"question_ref":reference(question, 1), "statement":statement,
                "assumption_refs":[], "rival_refs":[], "applicability":"Warm path",
                "possible_falsifiers":[]}),
        )
    };
    let arena = hypothesis(s, "arena", "The arena grows on the warm path.");
    let lock = hypothesis(s, "lock", "The allocator lock is contended.");
    let earlier = conclusion(s, "earlier", case, &[quoted], json!({}));
    let later = conclusion(
        s,
        "later",
        case,
        &[quoted],
        json!({"confirmed_refs":[reference(arena, 1), reference(lock, 1)]}),
    );
    let (record, _) = current(s, case, earlier);
    submit(
        s,
        "supersede",
        Some(case),
        "conclusion.disposition",
        json!({"conclusion_ref":record.reference(), "status":"superseded",
            "reason":"The later answer names both factors.", "evidence_refs":[],
            "successor_ref":reference(later, 1)}),
        json!([record.reference()]),
    );

    let plan = causal_plan(&mut fixture, "case-report", Audience::Internal);
    assert_shape(&plan, "case-report");
    let report = text(&plan);
    let body = body(&report);
    let block = labelled(&report, &later.to_string());
    for explanation in [
        "- Confirmed explanation: The arena grows on the warm path.",
        "- Confirmed explanation: The allocator lock is contended.",
    ] {
        assert!(block.contains(explanation), "{explanation}\n{block}");
    }
    // The quote is shown in full once, under the first answer that cites it.
    assert_eq!(body.matches(QUOTE).count(), 1, "{body}");
    assert!(
        block.contains(
            "p99 rose after the allocator change. `capture / capture.txt` line 2, quoted above."
        ),
        "{block}"
    );
    let earlier_answers = body
        .split("\n## Earlier answers\n")
        .nth(1)
        .unwrap_or_else(|| panic!("{body}"));
    assert!(
        earlier_answers.contains("earlier statement")
            && earlier_answers.contains("The later answer names both factors."),
        "{earlier_answers}"
    );
    assert!(!block.contains("earlier statement"), "{block}");
}

#[test]
fn a_stale_reviewed_conclusion_is_never_printed_as_simply_validated() {
    let mut fixture = causal();
    for report in KINDS {
        for audience in [Audience::Internal, Audience::Restricted] {
            let plan = causal_plan(&mut fixture, report, audience);
            assert_shape(&plan, report);
            let text = text(&plan);
            let retracted = fixture.retracted.to_string();
            let validated = labelled(&text, &fixture.validated.to_string());
            let first = validated
                .lines()
                .find(|line| line.starts_with("**"))
                .unwrap();
            assert!(
                first.contains(" Validated, but needs review now: "),
                "{first}"
            );
            assert!(
                !first.contains("Validated: a review accepted it"),
                "{first}"
            );
            assert!(
                validated.contains(". The review: Needs review: "),
                "{validated}"
            );
            // The retracted support is annotated where it is cited: beside
            // its quote, or in its table row.
            assert!(label_of(&text, &retracted).starts_with("Observation "));
            let part = if report == "case-report" {
                "Evidence\n"
            } else {
                "Measurements\n"
            };
            assert!(
                validated
                    .split(part)
                    .nth(1)
                    .is_some_and(|evidence| evidence.contains("Retracted.")
                        || evidence.contains("; retracted |")),
                "{validated}"
            );
        }
    }
}

#[test]
fn confidence_and_likelihood_are_shown_on_separate_lines() {
    let mut fixture = causal();
    for report in KINDS {
        let text = text(&causal_plan(&mut fixture, report, Audience::Internal));
        let judged = fixture.judged.to_string();
        // Both kinds keep them in the appendix (bn-ug5e, bn-3m2y).
        let label = label_of(&text, &judged);
        let (judged, body_block) = (
            block(&text, &format!("- {label}: `{judged}`")),
            labelled(&text, &judged),
        );
        let confidence = judged
            .lines()
            .find(|line| line.contains("- Confidence: `low`."))
            .unwrap();
        let likelihood = judged
            .lines()
            .find(|line| line.contains("- Likelihood: `likely`."))
            .unwrap();
        assert_ne!(confidence, likelihood);
        assert!(!confidence.contains("ikelihood") && !likelihood.contains("onfidence"));
        assert!(judged.contains("Resolved when: The next rerun repeats it."));
        assert!(
            body_block.contains("\n- Would change it: A second build."),
            "{body_block}"
        );
    }
}

#[test]
fn the_analysis_report_shows_runs_measurements_flags_and_repetition() {
    let mut fixture = causal();
    let text = text(&causal_plan(
        &mut fixture,
        "analysis-report",
        Audience::Restricted,
    ));
    let (shown, appendix) = text
        .split_once("\n## Appendix: records and verification\n")
        .unwrap();
    // Every typed field, as recorded, is in the appendix.
    for element in [
        "    - Workload: read90-write10",
        "    - Sample count, as stated: `95`",
        "    - Statistic: `quantile` at `0.99`, population `completed_attempts`, combination `single_run`",
        "    - Trial order: `sequential`",
        "    - Attempts `started`: `100` (Requests sent.)",
        "    - Attempts `observed`: `95` (Requests that finished.)",
        ", evidence completeness `partial`",
    ] {
        assert!(appendix.contains(element), "{element}\n{appendix}");
    }
    // The repetition series, counted, where the finding says how to
    // reproduce it.
    assert!(
        shown.contains(
            "- Series `warm-path`: 1 of 2 repeats completed with complete, valid evidence"
        ),
        "{shown}"
    );
    // Every advisory flag the rules raise on an included record is named.
    let state = fixture.store.case(fixture.case).unwrap().state;
    for flag in measurement_flags::case_flags(&state, fixture.case) {
        if flag.subject_ref.id == fixture.secret {
            continue;
        }
        assert!(
            text.contains(&format!("`{}`", flag.flag_id)),
            "{}",
            flag.flag_id
        );
    }
    // The causal test names its variable and its failure boundary; the
    // partial run is listed as not evidence.
    assert!(
        shown.contains("- Causal test of `old_allocator`: "),
        "{shown}"
    );
    assert!(
        shown.contains("The failure boundary is at least `30 ms`."),
        "{shown}"
    );
    let set_aside = shown
        .split("\n## Runs that are not evidence\n")
        .nth(1)
        .unwrap();
    assert!(set_aside.contains("evidence partial"), "{set_aside}");
}

#[test]
fn withheld_material_never_reaches_either_report() {
    let mut fixture = causal();
    for report in KINDS {
        let restricted = causal_plan(&mut fixture, report, Audience::Restricted);
        assert!(restricted.complete());
        assert!(text(&restricted).contains(&fixture.secret.to_string()));
        if report == "case-report" {
            assert!(text(&restricted).contains(RESTRICTED));
        }

        let internal = causal_plan(&mut fixture, report, Audience::Internal);
        assert!(!internal.complete());
        let shown = text(&internal);
        let resting = labelled(&shown, &fixture.resting.to_string());
        assert!(
            resting.contains(".**")
                && resting.contains(&format!("\n- Caveat: {}\n", Caveat::BasisWithheld.text())),
            "{resting}"
        );
        let none = if report == "case-report" {
            "\nNo evidence is cited.\n"
        } else {
            "\nNo measurement is cited.\n"
        };
        assert!(resting.contains(none), "{resting}");
        // Only the fixed caveat texts appear as policy caveats: in the
        // appendix, where no recorded caveat is listed.
        let listed = shown
            .split_once("\n## Appendix: records and verification\n")
            .map_or(shown.as_str(), |(_, appendix)| appendix);
        for line in listed
            .lines()
            .filter(|line| line.trim_start().starts_with("- Caveat: "))
        {
            let shown = line.trim_start().trim_start_matches("- Caveat: ");
            assert!(
                [
                    Caveat::BasisWithheld.text(),
                    Caveat::ChallengeWithheld.text()
                ]
                .contains(&shown),
                "{line}"
            );
        }
        assert_nothing_withheld_leaks(&internal, fixture.case, &[RESTRICTED]);

        let public = causal_plan(&mut fixture, report, Audience::Public);
        assert!(!public.complete());
        assert!(!text(&public).contains(&fixture.resting.to_string()));
        assert_nothing_withheld_leaks(&public, fixture.case, &[RESTRICTED, "allocator"]);
    }
}

#[test]
fn the_causal_reports_are_byte_identical_for_the_same_inputs() {
    let mut fixture = causal();
    for report in KINDS {
        for audience in AUDIENCES {
            let first = causal_plan(&mut fixture, report, audience);
            let second = causal_plan(&mut fixture, report, audience);
            assert_eq!(bytes(&first), bytes(&second), "{report}");
            assert_eq!(first.manifest().export_id, second.manifest().export_id);
        }
    }
}

/// W11.13: with IDs remapped, both kinds name the bundle instead of the case
/// snapshot and show no journal sequence, head hash or command that needs
/// one, including a retrospective's (Scenario C has one). Planning would
/// fail closed on a leftover canonical head or ID; restoring through the
/// publisher's mapping gives back every canonical record ID shown.
#[test]
fn remapped_reports_name_the_bundle_and_show_no_sequence_or_head() {
    let directory = tempfile::tempdir().unwrap();
    let mut retrospectives = 0;
    for name in SCENARIOS {
        let mut store = scenario(name, &directory.path().join(name), false);
        for case in cases(&store) {
            let snapshot = ExportSnapshot::read(&mut store, case, &Pin::default()).unwrap();
            let head = store.case(case).unwrap().snapshot.head_hash.to_string();
            for report in KINDS {
                let label = format!("{name} {case} {report}");
                let plan = plan_export_remap(
                    kind(report).unwrap(),
                    &snapshot,
                    Audience::Internal,
                    &Retained::none(),
                    true,
                )
                .unwrap_or_else(|error| panic!("{label}: {error}"));
                assert_eq!(plan.identifiers().mode(), IdentifierMode::Remapped);
                let raw = raw_text(&plan);
                assert!(
                    raw.contains("| Bundle | ") || raw.contains(", bundle `sha256:"),
                    "{label}"
                );
                assert!(!raw.contains("| Snapshot | "), "{label}");
                assert!(!raw.contains(", snapshot "), "{label}");
                assert!(!raw.contains("brief --snapshot"), "{label}");
                assert!(!raw.contains(" at sequence "), "{label}");
                assert!(!raw.contains(&head), "{label}");
                assert!(raw.contains("ask the publisher"), "{label}");
                assert!(!raw.contains(&case.to_string()), "{label}");
                let restored = text(&plan);
                assert!(restored.contains(&case.to_string()), "{label}");
                if report == "case-report" {
                    // The appendix lists each retrospective by label and ID,
                    // with no sequence or head when IDs are remapped.
                    for line in restored.lines().filter(|line| {
                        line.strip_prefix("- Retrospective ")
                            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
                    }) {
                        retrospectives += 1;
                        assert!(line.contains(": `retro-"), "{label}: {line}");
                        assert!(!line.contains("describes the case at"), "{label}: {line}");
                    }
                }
            }
        }
    }
    assert!(retrospectives > 0, "a retrospective was checked");
}

/// Scenario B as recorded (W14.11), the `demo --scenario performance` case,
/// in the shape of ADR 0028's sample (bn-3m2y): each finding's measurements
/// in one table, baseline first, with validity; a finding resting only on
/// invalid captures says so in bold; every invalid run is listed as not
/// evidence, cited or not; the measurements no finding uses stay visible;
/// the typed fields, judgments and advisory flags are in the appendix.
#[test]
fn scenario_b_analysis_report_shows_its_recorded_measurement_evidence() {
    let reports = exported("scenario-b", "analysis-report");
    assert_eq!(reports.len(), 1);
    let main = &reports[0].1;
    let shown = body(main);
    assert!(main.contains("**Final.** Closed as inconclusive on "));
    assert!(main.contains(
        "- Reopen condition: Run the frozen confirmatory repeat plan with the allocator reverted \
         alone."
    ));
    let first = labelled(main, "concl-2zu");
    for element in [
        "**The slab-v2 allocator change causes the p99 regression.** Candidate: put forward as an \
         answer, not yet reviewed.",
        "| control latency capture | nothing (baseline) | `28.8 ms` | valid | 300 samples in 120 s |\n\
         | treatment latency capture | `runtime`, `allocator`, `revision` | `55.3 ms` | valid | \
         300 samples in 120 s |\n",
        "- Environment: fixture-host-1, ledgerd-mixed-requests, read90-write10, 30 s warm-up; \
         revision `marlin-1.8` for control latency capture, `marlin-1.9` for treatment latency \
         capture.",
        "- Plan: Three interleaved repeat pairs, then the allocator alone reverted on marlin-1.9. \
         Controls: Same workload and read90-write10 mix; ",
        "## Uncertainty and what would change this\n\n- Caveat: The runtime and the allocator \
         changed together between these builds.",
    ] {
        assert!(first.contains(element), "{element}\n{first}");
    }
    // A finding whose captures are all invalid rests on nothing valid.
    assert!(
        shown.contains(
            "| control-short latency capture | nothing (baseline) | `22.6 ms` | **invalid** | 40 \
             samples in 8 s |"
        ),
        "{shown}"
    );
    assert!(
        shown.contains(
            "\n**Neither measurement is evidence for or against this finding.** Both are invalid: \
             monitor self-check failed; capture stopped early; 8 s observed of 300 s planned. The \
             finding rests on nothing valid.\n"
        ),
        "{shown}"
    );
    // Every invalid run, cited or not, is listed as not evidence.
    let set_aside = shown
        .split("\n## Runs that are not evidence\n")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap();
    for line in [
        "- treatment-debug-logging latency capture: `79.1 ms`, invalid.",
        "- control-short and optimization-a-short latency captures: `22.6 ms` and `21.4 ms`, \
         invalid. Monitor self-check failed. Capture stopped early; 8 s observed of 300 s planned. \
         Changed in optimization-a-short latency capture: `allocator`. Cited by Finding 5.",
    ] {
        assert!(set_aside.contains(line), "{line}\n{set_aside}");
    }
    assert!(set_aside.contains(" Cited by "), "{set_aside}");
    let other = shown.split("\n## Other measurements\n").nth(1).unwrap();
    assert!(
        other.contains("- optimization-a latency capture: `40.4 ms`."),
        "{other}"
    );
    assert!(
        !other.contains("79.1 ms"),
        "an invalid run is not listed as a measurement"
    );
    // The debug-logging capture's field, judgment and flag, in the
    // appendix under its observation.
    let appendix = main
        .split("\n## Appendix: records and verification\n")
        .nth(1)
        .unwrap();
    let logged = block(appendix, ": `obs-1wi` revision");
    for element in [
        "    - Instrumentation changed: `true`",
        "  - Measurement validity: effective `invalid` (recorded with the observation `unknown`)",
        "    - Judgment `invalid` by `agent:scenario-b`",
        "  - Advisory flags, rule version `measurement-flags.v1`; a flag never changes validity:",
        "    - `measurement.instrumentation_changed`: Instrumentation changed relative to the \
         compared runs",
    ] {
        assert!(logged.contains(element), "{element}\n{logged}");
    }
    for flag in [
        "measurement.quantile_below_order_statistic_bound",
        "measurement.sequential_trial_order",
        "measurement.closed_loop_without_intended_send_timing",
        "measurement.completion_only_statistic",
    ] {
        assert!(appendix.contains(&format!("- `{flag}`: ")), "{flag}");
    }
    let decisions = shown.split("\n## Decisions\n").nth(1).unwrap();
    assert!(decisions.contains(
        ": Keep the Marlin 1.9 build with slab-v2. Proposed, not accepted. The decision record \
         gives the choice in full."
    ));
}

/// Scenario B's case report: an inconclusive closure with its reopen
/// condition, original observations with their judged validity, the
/// decision as a choice, and the retrospective.
#[test]
fn scenario_b_case_report_contains_every_required_element() {
    let reports = exported("scenario-b", "case-report");
    let main = &reports[0].1;
    assert!(main.contains("**Final.** Closed as inconclusive on "));
    assert!(main.contains("\nThis case is inconclusive: the recorded evidence did not settle"));
    assert!(main.contains("- Reopen condition: Run the frozen confirmatory repeat plan"));
    // A measurement no answer uses stays visible under "Other results",
    // with its effective validity in words.
    let other = body(main).split("\n## Other results\n").nth(1).unwrap();
    assert!(
        other.contains(
            "Measured `79.1 ms`. Invalid: the reading cannot be trusted, so it is not evidence \
             either way. `tidepool-bench"
        ),
        "{other}"
    );
    assert!(
        other.contains("- Changed: `runtime`, `allocator`, `revision` and `debug_logging`."),
        "{other}"
    );
    let decision = labelled(main, "dec-2kt");
    assert!(
        decision.starts_with(&format!(
            "- {}: Keep the Marlin 1.9 build with slab-v2. Proposed, not accepted. The decision \
             record gives the choice in full.",
            label_of(main, "dec-2kt")
        )),
        "{decision}"
    );
    assert!(main.contains(": `retro-1qz` revision "));
}
