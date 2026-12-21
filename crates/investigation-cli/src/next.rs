//! CLI adapter for read-only gap ranking and question evidence freshness.

use std::collections::BTreeSet;

use investigation_core::authored_text::{AUTHORED_DATA, quoted};
use investigation_core::classification::{AudiencePolicy, Classifier, Field};
use investigation_core::command::RevisionRef;
use investigation_core::freshness::{Trigger, dependency_edges, successor_change};
use investigation_core::gap_page::GapFilter;
use investigation_core::gap_rules::enumerate_gaps;
use investigation_core::guidance::{self, GUIDANCE_RULE_VERSION, TriggerContext};
use investigation_core::identity::{Id, Kind};
use investigation_core::next_rank::{NextResponse, rank_next};
use investigation_core::state::{Record, State};
use investigation_store::Store;
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    Global, Output, display_argv,
    frontier::snapshot_argv,
    selection::{select_case, workspace_argv},
    snapshot::{self, SnapshotArgs},
};
use investigation_core::catalog::standard_catalog;
use investigation_core::wire::Failure;

pub(crate) const AFTER_HELP: &str = "\
Ranks up to three open gaps by ordinal factors read from recorded structure and
shows each factor with its source. It is a heuristic, not a probability or score.
Separately, shows up to --limit stale evidence links on resolved questions,
including in closed cases. Frontier and freshness inspection routes read the
same snapshot, even after new writes.

--snapshot SEQUENCE [--head-hash DIGEST] ranks the case as known at that head and
labels the output historical; a wrong head hash is refused. Method pack
availability follows today's workspace.

Examples:
  investigation --workspace ./casework next
  investigation --workspace ./casework --case <ID> next --snapshot 12 --head-hash <DIGEST>";

pub(crate) fn run(
    store: &mut Store,
    global: &Global,
    limit: usize,
    pin: &SnapshotArgs,
) -> Result<Output, Failure> {
    let limit = limit.min(3);
    let case_id = select_case(store, global.case.as_deref())?;
    let mut retry = workspace_argv(store.workspace());
    retry.extend(["--case".into(), case_id.to_string(), "next".into()]);
    retry.extend(["--limit".into(), limit.to_string()]);
    retry.extend(["--format".into(), "json".into()]);
    let pinned = snapshot::resolve(store.case(case_id)?, pin, retry)?;
    let replay = pinned.read();
    // A stall's raw-data read stays on this snapshot when it is pinned.
    let stall_pin = pinned
        .label()
        .map(|_| snapshot::pin_argv(&replay.snapshot))
        .unwrap_or_default();
    let inventory = enumerate_gaps(&replay.state, &replay.snapshot, case_id)?;
    let mut response = rank_next(&replay.state, &inventory, limit);
    if let Some(finishing) = response.finishing.as_mut() {
        crate::review_routes::for_declared_session(finishing, &replay.state, replay, global);
    }
    let mut value = serde_json::to_value(&response).expect("next response serializes");
    let workspace = workspace_argv(store.workspace());
    // Every query path reads this response's snapshot, even after new writes.
    let frontier =
        |filter: &GapFilter| snapshot_argv(&workspace, case_id, &response.snapshot, filter);
    value["frontier_argv"] = json!(frontier(&GapFilter::default()));
    for (index, entry) in response.not_ranked.iter().enumerate() {
        value["not_ranked"][index]["frontier_argv"] = json!(frontier(&entry.filter));
    }
    for (index, entry) in response.withheld.iter().enumerate() {
        value["withheld"][index]["frontier_argv"] = json!(frontier(&entry.filter));
    }
    for (index, recommendation) in response.recommendations.iter().enumerate() {
        if let Some(group) = &recommendation.group {
            value["recommendations"][index]["group"]["frontier_argv"] =
                json!(frontier(&group.filter));
        }
    }
    // Guidance comes from the built-in pack and the case's available pins only.
    let packs = store.method_packs(&replay.state, case_id, None)?;
    let mode = TriggerContext::evaluate(&replay.state, case_id, &inventory).mode;
    snapshot::label_output(&mut value, &pinned);
    value["guidance_rule_version"] = json!(GUIDANCE_RULE_VERSION);
    let unavailable: Vec<_> = packs.iter().filter(|pack| !pack.is_available()).collect();
    if !unavailable.is_empty() {
        value["unavailable_method_packs"] = json!(unavailable);
    }
    let catalog = standard_catalog();
    // `get_mut`, not indexing: indexing a missing key would insert a null.
    if let Some(alternatives) = value
        .get_mut("stop_or_defer")
        .and_then(|stop| stop.get_mut("alternatives"))
        .and_then(Value::as_array_mut)
    {
        for alternative in alternatives {
            if let Some(operation) = alternative["operation"].as_str()
                && catalog.available_operation(operation).is_ok()
            {
                let mut schema_argv = workspace.clone();
                schema_argv.extend([
                    "schema".into(),
                    operation.into(),
                    "--format".into(),
                    "json".into(),
                ]);
                alternative["schema_argv"] = json!(schema_argv);
            }
        }
    }
    for item in value["recommendations"]
        .as_array_mut()
        .into_iter()
        .flatten()
    {
        if let (Some(id), Some(revision)) = (
            item["subject_refs"][0]["id"].as_str(),
            item["subject_refs"][0]["revision"].as_u64(),
        ) {
            let mut argv = workspace.clone();
            argv.extend([
                "show".into(),
                id.into(),
                "--case".into(),
                case_id.to_string(),
                "--at".into(),
                revision.to_string(),
                "--format".into(),
                "json".into(),
            ]);
            item["inspect_argv"] = json!(argv);
        }
        if let Some(operation) = item["schema_operation"].as_str().map(str::to_owned)
            && catalog.available_operation(&operation).is_ok()
        {
            let mut schema_argv = workspace.clone();
            schema_argv.extend([
                "schema".into(),
                operation.clone(),
                "--format".into(),
                "json".into(),
            ]);
            item["schema_argv"] = json!(schema_argv);
        }
        // Each stall move that records names its schema; a read names `show`.
        for stall_move in item
            .get_mut("stall")
            .and_then(|stall| stall.get_mut("moves"))
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let mut argv = workspace.clone();
            if let Some(operation) = stall_move["operation"].as_str() {
                if catalog.available_operation(operation).is_err() {
                    continue;
                }
                argv.extend(["schema".into(), operation.into()]);
                argv.extend(["--format".into(), "json".into()]);
                stall_move["schema_argv"] = json!(argv);
            } else if stall_move["kind"] == "inspect_raw_data"
                && let Some(target) = stall_move["target_refs"][0]["id"].as_str()
            {
                argv.extend(["show".into(), target.into(), "--case".into()]);
                argv.push(case_id.to_string());
                argv.extend(stall_pin.iter().cloned());
                argv.extend(["--format".into(), "json".into()]);
                stall_move["inspect_argv"] = json!(argv);
            }
        }
        // At most one card per recommendation, chosen by the rule that produced it.
        if let Some(card) = item["rule_id"]
            .as_str()
            .and_then(|rule| guidance::card_for_rule(&packs, mode, rule))
        {
            let mut guide_argv = workspace.clone();
            guide_argv.extend([
                "--case".into(),
                case_id.to_string(),
                "method".into(),
                "show".into(),
                card.card.clone(),
                "--pack".into(),
                card.pack_id.clone(),
                "--format".into(),
                "json".into(),
            ]);
            item["guide"] = json!(card);
            item["guide"]["argv"] = json!(guide_argv);
        }
        item["result_caveat"] = json!(
            "This route reads recorded state only; it does not execute or validate an external action."
        );
    }
    // Each finishing command in full, with the workspace and case, and on
    // the recommendation of each ready step its commands (ADR 0031).
    let case_argv = {
        let mut argv = workspace.clone();
        argv.extend(["--case".into(), case_id.to_string()]);
        argv
    };
    let question_freshness = QuestionFreshness::collect(&pinned, case_id, &case_argv, limit);
    if let Some(freshness) = &question_freshness {
        value["question_freshness"] = json!(freshness);
    }
    if let Some(finishing) = &response.finishing {
        let full = |command: &investigation_core::finishing::FinishingCommand| {
            finishing_argv(&case_argv, &command.args)
        };
        value["finishing"] = finishing_json(finishing, &case_argv);
        for (index, recommendation) in response.recommendations.iter().enumerate() {
            if let Some(step) = finishing
                .steps
                .iter()
                .find(|step| step.gap_id.as_deref() == Some(recommendation.gap_id.as_str()))
            {
                value["recommendations"][index]["finishing_step"] = json!(step.position);
                if let Some(routes) = &step.review_routes {
                    value["recommendations"][index]["review_routes"] =
                        crate::review_routes::routes_json(routes, &full);
                }
                value["recommendations"][index]["commands"] = json!(
                    step.commands
                        .iter()
                        .map(|command| finishing_argv(&case_argv, &command.args))
                        .collect::<Vec<_>>()
                );
            }
        }
    }
    // An operation a noun command writes is offered as that command, with
    // the gap's subject filled in, where no finishing step already gives
    // the commands (bn-1m4q).
    for item in value["recommendations"]
        .as_array_mut()
        .into_iter()
        .flatten()
    {
        let has_commands = item["commands"]
            .as_array()
            .is_some_and(|list| !list.is_empty());
        if let Some(operation) = item["schema_operation"].as_str()
            && !has_commands
            && let Some(words) =
                crate::schema::noun_words(operation, item["subject_refs"][0]["id"].as_str())
        {
            let mut argv = case_argv.clone();
            argv.extend(words);
            item["commands"] = json!([argv]);
        }
    }
    // Text names what each step is about, by title (bn-wp1b); JSON keeps
    // its subject_refs.
    let titles: std::collections::BTreeMap<String, String> = response
        .recommendations
        .iter()
        .flat_map(|recommendation| recommendation.subject_refs.iter())
        .filter_map(|reference| {
            let record = replay.state.current(reference.id)?;
            Some((
                reference.id.to_string(),
                crate::views::record_title_in(&replay.state, record),
            ))
        })
        .collect();
    // A closed case to reopen (bn-26ba) writes its report after it closes
    // again: the reopen leads instead.
    let reopen = response.finishing.as_ref().is_some_and(|finishing| {
        finishing.status == investigation_core::finishing::FinishingStatus::Reopen
    });
    if !reopen && let Some(step) = report_step(&replay.state, case_id, &case_argv) {
        value["report_step"] = step;
    }
    let text = render_text(&value, &response, &titles, question_freshness.as_ref());
    investigation_store::store::free_later(inventory);
    Ok(Output::new(value, text))
}

#[derive(Serialize)]
struct QuestionFreshness {
    stale_link_count: usize,
    remaining_links: usize,
    links: Vec<StaleQuestionLink>,
    guidance: &'static str,
}

#[derive(Serialize)]
pub(crate) struct StaleQuestionEvidence {
    pub(crate) question_ref: RevisionRef,
    pub(crate) cited_evidence_ref: RevisionRef,
    pub(crate) current_evidence_ref: RevisionRef,
    pub(crate) trigger: Trigger,
}

/// Walk resolved questions at the requested snapshot. The caller supplies
/// its disclosure policy and a classifier that can enforce today's limits.
pub(crate) fn stale_question_evidence<'a>(
    state: &'a State,
    classifier: &'a Classifier<'_>,
    policy: &'a AudiencePolicy,
    case: Id,
) -> impl Iterator<Item = (&'a Record, StaleQuestionEvidence)> + 'a {
    state
        .records_of_kind(Kind::Question)
        .filter(move |question| {
            question.header.case_id == case
                && matches!(
                    question.body["disposition"].as_str(),
                    Some("answered" | "inconclusive" | "deferred")
                )
                && classifier.may_show(question, Field::Lineage, policy)
        })
        .flat_map(move |question| {
            let mut seen = BTreeSet::new();
            dependency_edges(question)
                .into_iter()
                .flatten()
                .filter_map(move |edge| {
                    let cited = edge.target;
                    if edge.field != "evidence_refs" || !seen.insert(cited) {
                        return None;
                    }
                    let previous = state.revision(cited)?;
                    let current = state.current(cited.id)?;
                    let current_ref = current.reference();
                    if current_ref == cited
                        || !classifier.may_show(previous, Field::Content, policy)
                        || !classifier.may_show(current, Field::Content, policy)
                    {
                        return None;
                    }
                    let trigger = successor_change(state, case, cited)?;
                    Some((
                        question,
                        StaleQuestionEvidence {
                            question_ref: question.reference(),
                            cited_evidence_ref: cited,
                            current_evidence_ref: current_ref,
                            trigger,
                        },
                    ))
                })
        })
}

#[derive(Serialize)]
struct StaleQuestionLink {
    #[serde(flatten)]
    evidence: StaleQuestionEvidence,
    question_title: String,
    content_trust: Value,
    question_argv: Vec<String>,
    cited_evidence_argv: Vec<String>,
    current_evidence_argv: Vec<String>,
}

impl QuestionFreshness {
    fn collect(
        pinned: &snapshot::Pinned,
        case_id: Id,
        case_argv: &[String],
        limit: usize,
    ) -> Option<Self> {
        let replay = pinned.read();
        let state = &replay.state;
        let classifier = Classifier::new(pinned.today().unwrap_or(state));
        let policy = AudiencePolicy::default();
        let show = |reference: RevisionRef| {
            crate::view_text::show_full_argv(
                case_argv,
                reference.id,
                Some(reference.revision),
                &replay.snapshot,
            )
        };
        let mut links = Vec::new();
        let mut stale_link_count = 0;
        for (question, evidence) in stale_question_evidence(state, &classifier, &policy, case_id) {
            stale_link_count += 1;
            if links.len() < limit {
                links.push(StaleQuestionLink {
                    question_title: crate::views::record_title(question),
                    content_trust: json!({"question_title": AUTHORED_DATA}),
                    question_argv: show(evidence.question_ref),
                    cited_evidence_argv: show(evidence.cited_evidence_ref),
                    current_evidence_argv: show(evidence.current_evidence_ref),
                    evidence,
                });
            }
        }
        (stale_link_count > 0).then(|| Self {
            stale_link_count,
            remaining_links: stale_link_count - links.len(),
            links,
            guidance: "Compare both evidence revisions and review whether the recorded resolution still holds. If that review finds a replacement answer is needed, record and resolve a follow-up question linked to this one (question add --parent), preserving the original resolution and citations.",
        })
    }

    fn render_text(&self, text: &mut String) {
        text.push_str(&format!(
            "Question evidence freshness: {} stale link(s), separate from gap counts.\n",
            self.stale_link_count,
        ));
        for link in &self.links {
            let evidence = &link.evidence;
            let label = format!(
                "{}@{}",
                evidence.question_ref.id, evidence.question_ref.revision
            );
            text.push_str(&format!(
                "   {}: evidence {} cited revision {}, current at this snapshot revision {} ({}).\n",
                quoted(&label, AUTHORED_DATA, &link.question_title),
                evidence.cited_evidence_ref.id,
                evidence.cited_evidence_ref.revision,
                evidence.current_evidence_ref.revision,
                evidence.trigger.describe(),
            ));
            for (label, argv) in [
                ("question", &link.question_argv),
                ("cited evidence", &link.cited_evidence_argv),
                ("current evidence", &link.current_evidence_argv),
            ] {
                text.push_str(&format!("   Inspect {label}: {}\n", display_argv(argv)));
            }
        }
        if self.remaining_links > 0 {
            text.push_str(&format!(
                "   +{} more stale link(s).\n",
                self.remaining_links
            ));
        }
        text.push_str(&format!("   {}\n", self.guidance));
    }
}

/// The report step after close (ADR 0035 item 6, bn-2gmb): on a closed case
/// with no current written report, write one, check it and submit it. A
/// report that needs review is named with why. `None` on an open or paused
/// case, or when a report is current.
pub(crate) fn report_step(
    state: &investigation_core::state::State,
    case_id: investigation_core::identity::Id,
    case_argv: &[String],
) -> Option<Value> {
    let closed = state
        .current(case_id)
        .is_some_and(|case| case.body["lifecycle"] == "closed");
    if !closed {
        return None;
    }
    let index = investigation_core::freshness::FreshnessIndex::build(state, case_id);
    let reports: Vec<_> = investigation_core::report_ops::reports(state, case_id).collect();
    if reports
        .iter()
        .any(|report| !index.assess(state, report).needs_review())
    {
        return None;
    }
    let stale: Vec<Value> = reports
        .iter()
        .map(|report| {
            let freshness = index.assess(state, report);
            json!({
                "report_ref": report.reference(),
                "freshness": freshness.label(),
                "reasons": freshness
                    .reasons
                    .iter()
                    .map(|reason| reason.describe())
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let with = |words: &[&str]| {
        let mut argv = case_argv.to_vec();
        argv.extend(words.iter().map(|word| (*word).to_owned()));
        argv
    };
    let reason = if stale.is_empty() {
        "The case is closed and has no written report. Write one for the person you answer to, check it and submit it (ADR 0035)."
    } else {
        "The case is closed and its written report needs review: the case changed after it was checked. Check it again and submit a new revision."
    };
    Some(json!({
        "reason": reason,
        "reports": stale,
        "steps": [
            {"step": "draft", "purpose": "Save as report.md and write the findings. Add --starter to keep exact excerpts and limits in place.", "argv": with(&["report", "draft"])},
            {"step": "check", "purpose": "Optional preview. Submit runs the same check.", "argv": with(&["report", "check", "report.md"])},
            {"step": "submit", "purpose": "Check and record the report for the viewer.", "argv": with(&["report", "submit", "report.md"])},
            {"step": "export", "purpose": "Hand over the case with the report first: inert HTML with every record and source.", "argv": with(&["export", "--kind", "web", "--audience", "internal"])},
        ],
    }))
}

/// The finishing steps as JSON, each command and each review route's
/// commands with its whole `argv` (the workspace and case from
/// `case_argv`). `next`, and `report draft` on an unfinished case
/// (bn-1z3i), give the same object.
pub(crate) fn finishing_json(
    finishing: &investigation_core::finishing::FinishingSteps,
    case_argv: &[String],
) -> Value {
    let full = |command: &investigation_core::finishing::FinishingCommand| {
        finishing_argv(case_argv, &command.args)
    };
    let mut value = json!(finishing);
    for (index, step) in finishing.steps.iter().enumerate() {
        for (number, command) in step.commands.iter().enumerate() {
            value["steps"][index]["commands"][number]["argv"] = json!(full(command));
        }
        if let Some(routes) = &step.review_routes {
            value["steps"][index]["review_routes"] =
                crate::review_routes::routes_json(routes, &full);
        }
    }
    value
}

/// A finishing command in full: the program, workspace and case, then its
/// words.
fn finishing_argv(case_argv: &[String], words: &[String]) -> Vec<String> {
    let mut argv = case_argv.to_vec();
    argv.extend(words.iter().cloned());
    argv
}

fn argv_text(value: &Value) -> Option<String> {
    let argv = value
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    Some(display_argv(&argv))
}

fn render_text(
    value: &Value,
    response: &NextResponse,
    titles: &std::collections::BTreeMap<String, String>,
    question_freshness: Option<&QuestionFreshness>,
) -> String {
    let mut text = format!(
        "case {}  snapshot {}  rules {}\n",
        response.case_id, response.snapshot.sequence, response.rule_version
    );
    text.push_str(&snapshot::label_text(value));
    for recommendation in &response.recommendations {
        text.push_str(&format!(
            "{}. {}\n   {}\n   unresolved inputs: {}\n",
            recommendation.rank,
            recommendation.purpose,
            recommendation.action_kind,
            if recommendation.unresolved_fields.is_empty() {
                "none recorded".to_owned()
            } else {
                recommendation.unresolved_fields.join(", ")
            }
        ));
        for reference in &recommendation.subject_refs {
            let id = reference.id.to_string();
            if let Some(title) = titles.get(&id) {
                text.push_str(&format!(
                    "   about {}\n",
                    investigation_core::authored_text::quoted(
                        &id,
                        investigation_core::authored_text::AUTHORED_DATA,
                        title
                    )
                ));
            }
        }
        if let Some(argv) =
            value["recommendations"][recommendation.rank - 1]["inspect_argv"].as_array()
        {
            let argv = argv
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>();
            text.push_str(&format!("   Inspect: {}\n", display_argv(&argv)));
        }
        let commands = value["recommendations"][recommendation.rank - 1]["commands"]
            .as_array()
            .is_some_and(|list| !list.is_empty());
        if let Some(argv) = value["recommendations"][recommendation.rank - 1]["schema_argv"]
            .as_array()
            .filter(|_| !commands)
        {
            let argv = argv
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>();
            text.push_str(&format!("   Schema: {}\n", display_argv(&argv)));
        }
        for argv in value["recommendations"][recommendation.rank - 1]["commands"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let Some(command) = argv_text(argv) {
                text.push_str(&format!("   Run: {command}\n"));
            }
        }
        let routes = &value["recommendations"][recommendation.rank - 1]["review_routes"];
        if routes.is_object() {
            text.push_str(&crate::review_routes::routes_text_compact(routes, "   "));
        }
        let guide = &value["recommendations"][recommendation.rank - 1]["guide"];
        if let (Some(card), Some(pack), Some(summary)) = (
            guide["card"].as_str(),
            guide["pack_id"].as_str(),
            guide["summary"].as_str(),
        ) {
            text.push_str(&format!("   Guide: {card} ({pack})  {summary}\n"));
        }
        let decision_value = &recommendation.decision_value;
        text.push_str(&format!(
            "   Value: {}  {}\n",
            decision_value.decision_effect, decision_value.basis
        ));
        if let Some(stall) = &recommendation.stall {
            let thresholds = stall
                .thresholds
                .iter()
                .map(|threshold| format!("{} {}", threshold.name, threshold.value))
                .collect::<Vec<_>>()
                .join(", ");
            text.push_str(&format!(
                "   Stall: {} at sequences {} (threshold {thresholds})\n",
                stall.pattern,
                stall
                    .journal_items
                    .iter()
                    .map(|item| item.sequence.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            for stall_move in &stall.moves {
                let kind = serde_json::to_value(stall_move.kind)
                    .ok()
                    .and_then(|kind| kind.as_str().map(str::to_owned))
                    .unwrap_or_default();
                text.push_str(&format!(
                    "   Move {kind}{}: {}\n",
                    stall_move
                        .operation
                        .as_deref()
                        .map(|operation| format!(
                            " ({})",
                            crate::schema::noun_name(operation)
                                .unwrap_or_else(|| operation.to_owned())
                        ))
                        .unwrap_or_default(),
                    stall_move.purpose
                ));
            }
        }
        if let Some(advice) = &recommendation.advice {
            text.push_str(&crate::frontier::advice_line(advice));
        }
        if let Some(narrower) = &decision_value.narrower_value {
            text.push_str(&format!(
                "   Every recorded outcome leaves the disposition unchanged; ranked by its narrower value: {narrower}\n"
            ));
        }
        if !recommendation.outcome_branches.is_empty() {
            for branch in &recommendation.outcome_branches {
                // The outcome is a recorded prediction: quoted data, never
                // part of the tool's sentence.
                text.push_str(&format!(
                    "   {} → {}\n",
                    investigation_core::authored_text::quoted(
                        "outcome",
                        investigation_core::authored_text::AUTHORED_DATA,
                        &branch.outcome
                    ),
                    branch.consequence
                ));
            }
        }
        if let Some(group) = &recommendation.group {
            text.push_str(&format!(
                "   Group: {} gaps of {} read criterion {} ({} ranked, {} withheld)\n",
                group.gap_count,
                group.rule_id,
                group.criterion_ref.id,
                group.ranked_count,
                group.withheld_count
            ));
            if let Some(route) = argv_text(
                &value["recommendations"][recommendation.rank - 1]["group"]["frontier_argv"],
            ) {
                text.push_str(&format!("   Group gaps: {route}\n"));
            }
        }
    }
    if response.remaining_recommendations > 0 {
        text.push_str(&format!(
            "{} more ranked recommendation(s); {} ranked gaps in all.\n",
            response.remaining_recommendations, response.ranked_gap_total
        ));
    }
    for (index, withheld) in response.withheld.iter().enumerate() {
        text.push_str(&format!(
            "Withheld: {} soft-criterion gap(s) for disqualified option {}\n",
            withheld.gap_count, withheld.option_ref.id
        ));
        if let Some(route) = argv_text(&value["withheld"][index]["frontier_argv"]) {
            text.push_str(&format!("   {route}\n"));
        }
    }
    if let Some(stop) = &response.stop_or_defer {
        text.push_str(&format!("Stop or defer: {}\n", stop.reason));
        for alternative in &stop.alternatives {
            text.push_str(&format!(
                "   {}  {}\n",
                crate::schema::noun_name(&alternative.operation)
                    .unwrap_or_else(|| alternative.operation.clone()),
                alternative.purpose
            ));
        }
    }
    if let Some(finishing) = &response.finishing {
        let shown: std::collections::BTreeSet<&str> = response
            .recommendations
            .iter()
            .map(|recommendation| recommendation.gap_id.as_str())
            .collect();
        // The command that lists every step, from the frontier route's
        // workspace and case words.
        let list_all = value["frontier_argv"].as_array().and_then(|argv| {
            let words: Vec<String> = argv
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            let end = words.iter().position(|word| word == "gaps")?;
            let mut command = words[..end].to_vec();
            command.extend(["--format", "json", "next"].map(str::to_owned));
            Some(display_argv(&command))
        });
        text.push_str(&finishing_text(
            finishing,
            &value["finishing"],
            &shown,
            list_all.as_deref(),
            FINISHING_ENTRY_CAP,
        ));
    }
    if let Some(freshness) = question_freshness {
        freshness.render_text(&mut text);
    }
    if let Some(reason) = value["report_step"]["reason"].as_str() {
        text.push_str(&format!("Report: {reason}\n"));
        for report in value["report_step"]["reports"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let reasons: Vec<&str> = report["reasons"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .take(3)
                .collect();
            text.push_str(&format!(
                "   {} is {}: {}\n",
                report["report_ref"]["id"].as_str().unwrap_or_default(),
                report["freshness"].as_str().unwrap_or_default(),
                reasons.join("; ")
            ));
        }
        for (index, step) in value["report_step"]["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            text.push_str(&format!(
                "   {}. {}  {}\n",
                index + 1,
                argv_text(&step["argv"]).unwrap_or_default(),
                step["purpose"].as_str().unwrap_or_default()
            ));
        }
    }
    text.push_str(&format!(
        "Counts: source {}, external {}, quality-blocked {}, stale {}, deferred {}\n",
        response.counts.requires_source,
        response.counts.requires_external_action,
        response.counts.blocked_by_quality,
        response.counts.stale_due_to_revision,
        response.counts.deferred,
    ));
    for (index, entry) in response.not_ranked.iter().enumerate() {
        if entry.count > 0
            && let Some(route) = argv_text(&value["not_ranked"][index]["frontier_argv"])
        {
            let status = serde_json::to_value(entry.status)
                .ok()
                .and_then(|status| status.as_str().map(str::to_owned))
                .unwrap_or_default();
            text.push_str(&format!("Not ranked ({status}): {route}\n"));
        }
    }
    // The frontier route, with its snapshot cursor, only when this answer
    // leaves gaps out (bn-wp1b); JSON always carries frontier_argv.
    let shown = response.recommendations.len();
    let left_out = response.ranked_gap_total > shown
        || response.remaining_recommendations > 0
        || response.not_ranked.iter().any(|entry| entry.count > 0)
        || !response.withheld.is_empty();
    if left_out && let Some(route) = argv_text(&value["frontier_argv"]) {
        text.push_str(&format!("Frontier at this snapshot: {route}\n"));
    }
    for pack in value["unavailable_method_packs"]
        .as_array()
        .into_iter()
        .flatten()
    {
        text.push_str(&format!(
            "Method pack {} {} is pinned but unavailable ({}); its cards are not used.\n",
            pack["pack_id"].as_str().unwrap_or(""),
            pack["version"].as_str().unwrap_or(""),
            pack["unavailable_reason"].as_str().unwrap_or(""),
        ));
    }
    text.push_str("No detected gaps means no gap was emitted by this rule version; it does not mean the investigation is complete.");
    text
}

/// How many step entries (after grouping) `next` prints before it points at
/// the full list (bn-17mp).
const FINISHING_ENTRY_CAP: usize = 10;

/// The finishing steps, in the order of the work: what can be done now, and
/// what waits for which earlier step.
///
/// Steps of one shape (same words and commands, differing only in the first
/// record ID) print as one entry with one Run line (bn-17mp); entries are
/// numbered 1, 2, ... and "after step N" names an entry. The first entry
/// with review routes (bn-13gs) prints them; later entries point back at it.
/// An entry a shown recommendation (`shown`, by gap ID) already printed
/// commands for does not repeat them. At most [`FINISHING_ENTRY_CAP`] entries
/// print; `list_all` is the command that lists every step. `value` is the
/// `finishing` JSON, whose commands carry their `argv`.
pub(crate) fn finishing_text(
    finishing: &investigation_core::finishing::FinishingSteps,
    value: &Value,
    shown: &std::collections::BTreeSet<&str>,
    list_all: Option<&str>,
    entry_cap: usize,
) -> String {
    let count = finishing.steps.len();
    let mut text = format!(
        "Finishing: {count} step{} between this case and a final answer:\n",
        if count == 1 { "" } else { "s" }
    );
    // Group by shape: the summary and command words with the first subject
    // ID masked, and the same readiness.
    let shape = |step: &investigation_core::finishing::FinishingStep| -> String {
        let mask = |word: &str| match step.subject_refs.first() {
            Some(first) => word.replace(&first.id.to_string(), "\u{1}"),
            None => word.to_owned(),
        };
        let mut key = format!("{:?}|{}", step.ready, mask(&step.summary));
        for argv in value["steps"][step.position - 1]["commands"]
            .as_array()
            .into_iter()
            .flatten()
        {
            for word in argv["argv"].as_array().into_iter().flatten() {
                key.push('\u{2}');
                key.push_str(&mask(word.as_str().unwrap_or_default()));
            }
            key.push('\u{3}');
        }
        key
    };
    let mut groups: Vec<Vec<&investigation_core::finishing::FinishingStep>> = Vec::new();
    let mut shapes: Vec<String> = Vec::new();
    for step in &finishing.steps {
        let key = if step.subject_refs.is_empty() {
            format!("unique{}", step.position)
        } else {
            shape(step)
        };
        match shapes.iter().position(|known| *known == key) {
            Some(index) => groups[index].push(step),
            None => {
                shapes.push(key);
                groups.push(vec![step]);
            }
        }
    }
    let number = |position: usize| {
        groups
            .iter()
            .position(|group| group.iter().any(|step| step.position == position))
            .map_or(position, |index| index + 1)
    };
    let mut routes_at: Option<usize> = None;
    for (index, group) in groups.iter().enumerate().take(entry_cap) {
        let entry = index + 1;
        let first = group[0];
        let when = step_when_numbered(finishing, first, &number);
        text.push_str(&format!("  {entry}. {when}: {}\n", first.summary));
        if group.len() > 1 {
            let others: Vec<String> = group[1..]
                .iter()
                .filter_map(|step| step.subject_refs.first().map(|r| r.id.to_string()))
                .collect();
            text.push_str(&format!(
                "     Same for {} others: {}\n",
                others.len(),
                others.join(", ")
            ));
        }
        let is_shown = |step: &investigation_core::finishing::FinishingStep| {
            step.gap_id
                .as_deref()
                .is_some_and(|gap| shown.contains(gap))
        };
        // The commands come from the first member no recommendation
        // printed them for (bn-2huj); placeholders where IDs are unknown.
        if let Some(rep) = group.iter().find(|step| !is_shown(step)) {
            for argv in value["steps"][rep.position - 1]["commands"]
                .as_array()
                .into_iter()
                .flatten()
            {
                if let Some(command) = argv_text(&argv["argv"]) {
                    text.push_str(&format!("     Run: {command}\n"));
                }
            }
            if group.len() > 1 {
                text.push_str("     (The same command for each other ID.)\n");
            }
        }
        if let Some(rep) = group.iter().find(|step| !is_shown(step))
            && value["steps"][rep.position - 1]["review_routes"].is_object()
        {
            match routes_at {
                None => {
                    routes_at = Some(entry);
                    text.push_str(&crate::review_routes::routes_text_compact(
                        &value["steps"][rep.position - 1]["review_routes"],
                        "     ",
                    ));
                }
                Some(earlier) => text.push_str(&format!(
                    "     Review routes: as for step {earlier} above.\n"
                )),
            }
        }
    }
    if groups.len() > entry_cap {
        let hidden: usize = groups[entry_cap..].iter().map(Vec::len).sum();
        text.push_str(&format!(
            "  +{hidden} more step{}{}\n",
            if hidden == 1 { "" } else { "s" },
            list_all.map_or(String::new(), |command| format!(": run {command}"))
        ));
    }
    text
}

/// When a finishing step can be taken: "now", "deferred", "after step N",
/// "after inquiry ID" or "once answered".
fn step_when(
    finishing: &investigation_core::finishing::FinishingSteps,
    step: &investigation_core::finishing::FinishingStep,
) -> String {
    step_when_numbered(finishing, step, &|position| position)
}

/// [`step_when`], naming the step a step waits for by `number(position)`.
fn step_when_numbered(
    finishing: &investigation_core::finishing::FinishingSteps,
    step: &investigation_core::finishing::FinishingStep,
    number: &dyn Fn(usize) -> usize,
) -> String {
    if step.ready {
        if step.gap_status == Some(investigation_core::gap_rules::GapStatus::Deferred) {
            "deferred".to_owned()
        } else {
            "now".to_owned()
        }
    } else if let Some(position) = step.waits_for.and_then(|kind| {
        // The earlier step of that kind on one of this step's records,
        // else the first of that kind.
        let shares = |earlier: &&investigation_core::finishing::FinishingStep| {
            earlier
                .subject_refs
                .iter()
                .any(|reference| step.subject_refs.iter().any(|own| own.id == reference.id))
        };
        let of_kind = || {
            finishing
                .steps
                .iter()
                .filter(|earlier| earlier.step == kind)
        };
        of_kind()
            .find(shares)
            .or_else(|| of_kind().next())
            .map(|earlier| earlier.position)
    }) {
        format!("after step {}", number(position))
    } else if !step.open_inquiry_refs.is_empty() {
        format!(
            "after inquiry {}",
            step.open_inquiry_refs
                .iter()
                .map(|reference| reference.id.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    } else {
        // Not ready and waiting on nothing recorded: the question has no
        // answer yet, which the rest of `next` works toward.
        "once answered".to_owned()
    }
}

/// The finishing steps of an unfinished case as `report draft` prints them
/// (bn-1z3i): one numbered line per step, as `finishing_text` words it,
/// then the commands that take it and its review routes. `value` is
/// [`finishing_json`]'s object. Each line starts with `indent`.
pub(crate) fn finishing_plan_text(
    finishing: &investigation_core::finishing::FinishingSteps,
    value: &Value,
    indent: &str,
) -> String {
    let mut text = String::new();
    for step in &finishing.steps {
        text.push_str(&format!(
            "{indent}{}. {}: {}\n",
            step.position,
            step_when(finishing, step),
            step.summary
        ));
        let json = &value["steps"][step.position - 1];
        let routes = &json["review_routes"];
        for argv in json["commands"].as_array().into_iter().flatten() {
            if let Some(command) = argv_text(&argv["argv"]) {
                text.push_str(&format!("{indent}   Run: {command}\n"));
            }
        }
        if routes.is_object() {
            text.push_str(&crate::review_routes::routes_text(
                routes,
                &format!("{indent}   "),
            ));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use investigation_core::{identity::Id, wire::Snapshot};

    #[test]
    fn text_output_is_explicit_about_unknowns_and_not_completion() {
        let id: Id = "case-000000000001".parse().unwrap();
        let response = NextResponse {
            schema_version: "inv.next.v1".into(),
            snapshot: Snapshot {
                sequence: 3,
                head_hash: format!("sha256:{}", "a".repeat(64)).parse().unwrap(),
            },
            rule_version: investigation_core::next_rank::NEXT_RULE_VERSION.into(),
            case_id: id,
            recommendations: vec![],
            counts: investigation_core::next_rank::GapCounts {
                ready_to_analyze: 0,
                requires_source: 0,
                requires_external_action: 0,
                blocked_by_quality: 1,
                stale_due_to_revision: 0,
                deferred: 1,
                resolved: 0,
            },
            remaining_recommendations: 0,
            ranked_gap_total: 0,
            not_ranked: vec![],
            withheld: vec![],
            stop_or_defer: None,
            finishing: None,
            limits: vec![],
        };
        let rendered = render_text(
            &serde_json::to_value(&response).unwrap(),
            &response,
            &std::collections::BTreeMap::new(),
            None,
        );
        assert!(rendered.contains("quality-blocked 1"));
        assert!(rendered.contains("not mean the investigation is complete"));
    }
}
