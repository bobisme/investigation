//! CLI adapter for the complete, filterable, snapshot-bound gap inventory.
//!
//! `frontier` lists every gap the versioned rules emit, unranked and in stable
//! `gap_id` order. It reads only; it never assigns, schedules or dispatches
//! work. External systems may translate items into their own work records.

use std::collections::{BTreeMap, BTreeSet};

use clap::builder::PossibleValuesParser;
use investigation_core::{
    advice_feedback::{AdviceState, GapAdvice},
    catalog::standard_catalog,
    command::RevisionRef,
    finishing,
    gap_explain::{GapExplanation, explain_gap, require_rule},
    gap_page::{
        DEFAULT_GAP_PAGE_LIMIT, GapCursor, GapFilter, GapOrdering, GapPage, GapPageRequest,
        MAX_GAP_PAGE_LIMIT, page_gaps,
    },
    gap_rules::{Gap, GapStatus, enumerate_gaps},
    identity::{Id, Kind},
    state::State,
    wire::{ErrorCode, Failure, Snapshot},
};
use investigation_store::{Store, pinned::read_gap_page};
use serde_json::{Value, json};

use crate::{
    Global, Output, display_argv,
    selection::{select_case, workspace_argv},
    snapshot::{self, Pinned, SnapshotArgs},
};

const STATUSES: [&str; 7] = [
    "ready_to_analyze",
    "requires_source",
    "requires_external_action",
    "blocked_by_quality",
    "stale_due_to_revision",
    "deferred",
    "resolved",
];

const NOT_AN_ASSIGNMENT: &str = "A frontier item is not an assignment, an instruction to run a test, proof that the suggested operation is a good method, or a claim that every alternative was found. This command never creates or dispatches work.";

pub(crate) const AFTER_HELP: &str = "\
Every gap the versioned structural rules emit at one committed snapshot, unranked
and in stable gap_id order. Deferred and blocked gaps stay listed. Use next for a
ranked top three. Items describe missing or stale recorded information; they are
not assignments and nothing is dispatched.

Filters combine with AND; repeated values of one filter combine with OR.
--kind matches a gap when any of its subjects is a record of that kind. Pass a
prefix (hyp) or a name (hypothesis). --reads matches a gap whose read set names
that record ID.

A continuation cursor binds the case, snapshot, rule version, filters and order.
Later pages read the first page's snapshot even after new writes. Resend the same
filters with --cursor, or drop --cursor to restart at the current head.

--snapshot SEQUENCE [--head-hash DIGEST] lists the gaps of the case as known at
that head, labelled historical; a wrong head hash is refused. Its pages continue
with --cursor at the same snapshot. With --explain it explains the gap there.

Examples:
  investigation gaps list --case <ID>
  investigation gaps list --status requires_source,stale_due_to_revision
  investigation gaps list --kind hypothesis --limit 20
  investigation gaps list --rule decision.option_criterion_cell_missing --reads <CRITERION_ID>
  investigation gaps list --explain <GAP_ID>
  investigation gaps list --case <ID> --snapshot 12 --head-hash <DIGEST>";

#[derive(clap::Args)]
pub(crate) struct Args {
    /// Keep gaps with this status. Repeat or separate with commas.
    #[arg(
        long,
        value_name = "STATUS",
        value_delimiter = ',',
        value_parser = PossibleValuesParser::new(STATUSES)
    )]
    status: Vec<String>,
    /// Keep gaps with a subject of this record kind, such as hyp or hypothesis.
    #[arg(long, value_name = "KIND", value_delimiter = ',')]
    kind: Vec<String>,
    /// Keep gaps emitted by this rule ID.
    #[arg(long, value_name = "RULE_ID", value_delimiter = ',')]
    rule: Vec<String>,
    /// Keep gaps whose read set names this record ID.
    #[arg(long, value_name = "ID", value_delimiter = ',')]
    reads: Vec<String>,
    /// Return at most this many gaps per page (1 to 500).
    #[arg(long, value_name = "N", default_value_t = DEFAULT_GAP_PAGE_LIMIT)]
    limit: usize,
    /// Continue from a previous page's next_cursor, at that page's snapshot.
    #[arg(long, value_name = "CURSOR", conflicts_with = "snapshot")]
    cursor: Option<String>,
    /// Name the rule and version that emits GAP_ID, and what it reads.
    #[arg(
        long,
        value_name = "GAP_ID",
        conflicts_with_all = ["status", "kind", "rule", "reads", "limit", "cursor"]
    )]
    explain: Option<String>,
    #[command(flatten)]
    snapshot: SnapshotArgs,
}

pub(crate) fn run(store: &mut Store, global: &Global, args: Args) -> Result<Output, Failure> {
    let case_id = select_case(store, global.case.as_deref())?;
    let base = Base {
        workspace: workspace_argv(store.workspace()),
        case: case_id.to_string(),
        catalog: std::cell::OnceCell::new(),
    };
    if let Some(gap_id) = &args.explain {
        let pinned = snapshot::resolve(store.case(case_id)?, &args.snapshot, base.explain(gap_id))?;
        return explain(&base, case_id, gap_id, &pinned);
    }
    let filter = filter(&args)?;
    if args.snapshot.snapshot.is_some() {
        let restart = base.list(&filter, args.limit, None);
        let pinned = snapshot::resolve(store.case(case_id)?, &args.snapshot, restart)?;
        return pinned_page(&base, case_id, &filter, args.limit, &pinned);
    }
    let request = GapPageRequest {
        filter,
        ordering: GapOrdering::GapId,
        limit: args.limit,
        cursor: args.cursor.clone(),
    };
    let page = read_gap_page(store, case_id, &request).map_err(|failure| {
        match failure.error.path.as_deref() {
            Some("/cursor") => {
                let restart = base.list(&request.filter, request.limit, None);
                failure.with_argv(restart)
            }
            Some("/limit") => {
                let limit = request.limit.clamp(1, MAX_GAP_PAGE_LIMIT);
                let retry = base.list(&request.filter, limit, request.cursor.as_deref());
                failure.with_argv(retry)
            }
            _ => failure,
        }
    })?;
    // The finishing steps and reviewed subjects read the page's own
    // snapshot, and only when a gap on the page needs them (bn-32uz).
    let routes = if Routes::wanted(&page.gaps) {
        let head = store.case(case_id)?;
        let replay = if head.snapshot == page.snapshot {
            head
        } else {
            head.at_snapshot(&page.snapshot)?
        };
        let inventory = enumerate_gaps(&replay.state, &replay.snapshot, case_id)?;
        let routes = Routes::build(&replay.state, case_id, &inventory.gaps, &page.gaps);
        investigation_store::store::free_later(inventory);
        routes
    } else {
        Routes::default()
    };
    let mut value = page_value(&base, &page, &routes);
    value["historical"] = json!(false);
    let text = render_page(&value, &page);
    Ok(Output::new(value, text))
}

/// The first page of the inventory at a `--snapshot` pin. Its continuation
/// cursor stays on that snapshot; `restart_argv` reads the current head.
fn pinned_page(
    base: &Base,
    case_id: Id,
    filter: &GapFilter,
    limit: usize,
    pinned: &Pinned,
) -> Result<Output, Failure> {
    let replay = pinned.read();
    let inventory = enumerate_gaps(&replay.state, &replay.snapshot, case_id)?;
    let mut page =
        page_gaps(&inventory, filter, GapOrdering::GapId, limit, None).map_err(|failure| {
            if failure.error.path.as_deref() == Some("/limit") {
                let mut retry = base.list(filter, limit.clamp(1, MAX_GAP_PAGE_LIMIT), None);
                retry.splice(
                    retry.len() - 2..retry.len() - 2,
                    snapshot::pin_argv(&replay.snapshot),
                );
                failure.with_argv(retry)
            } else {
                failure
            }
        })?;
    if pinned.latest() != &page.snapshot {
        page.newer_head = Some(pinned.latest().clone());
    }
    let routes = Routes::build(&replay.state, case_id, &inventory.gaps, &page.gaps);
    let mut value = page_value(base, &page, &routes);
    snapshot::label_output(&mut value, pinned);
    let text = render_page(&value, &page);
    investigation_store::store::free_later(inventory);
    Ok(Output::new(value, text))
}

struct Base {
    workspace: Vec<String>,
    case: String,
    /// Built on the first schema argv, then shared by every gap on the page.
    catalog: std::cell::OnceCell<investigation_core::catalog::Catalog>,
}

impl Base {
    fn prefix(&self) -> Vec<String> {
        let mut argv = self.workspace.clone();
        argv.extend(["--case".into(), self.case.clone()]);
        argv
    }

    fn list(&self, filter: &GapFilter, limit: usize, cursor: Option<&str>) -> Vec<String> {
        let mut argv = self.prefix();
        argv.extend(["gaps".into(), "list".into()]);
        for status in &filter.statuses {
            argv.extend(["--status".into(), status_name(*status)]);
        }
        for kind in &filter.subject_kinds {
            argv.extend(["--kind".into(), kind.clone()]);
        }
        for rule in &filter.rule_ids {
            argv.extend(["--rule".into(), rule.clone()]);
        }
        for id in &filter.read_ids {
            argv.extend(["--reads".into(), id.to_string()]);
        }
        argv.extend(["--limit".into(), limit.to_string()]);
        if let Some(cursor) = cursor {
            argv.extend(["--cursor".into(), cursor.into()]);
        }
        argv.extend(["--format".into(), "json".into()]);
        argv
    }

    fn explain(&self, gap_id: &str) -> Vec<String> {
        let mut argv = self.prefix();
        argv.extend([
            "gaps".into(),
            "list".into(),
            "--explain".into(),
            gap_id.into(),
            "--format".into(),
            "json".into(),
        ]);
        argv
    }

    fn show(&self, subject: &RevisionRef) -> Vec<String> {
        let mut argv = self.workspace.clone();
        argv.extend([
            "show".into(),
            subject.id.to_string(),
            "--case".into(),
            self.case.clone(),
            "--at".into(),
            subject.revision.to_string(),
            "--format".into(),
            "json".into(),
        ]);
        argv
    }

    fn schema(&self, operation: &str) -> Option<Vec<String>> {
        self.catalog
            .get_or_init(standard_catalog)
            .available_operation(operation)
            .ok()?;
        let mut argv = self.workspace.clone();
        argv.extend([
            "schema".into(),
            operation.into(),
            "--format".into(),
            "json".into(),
        ]);
        Some(argv)
    }
}

fn status_name(status: GapStatus) -> String {
    serde_json::to_value(status)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .expect("gap status serializes as a string")
}

fn filter(args: &Args) -> Result<GapFilter, Failure> {
    let statuses = args
        .status
        .iter()
        .map(|status| {
            serde_json::from_value::<GapStatus>(json!(status)).map_err(|_| {
                Failure::new(
                    ErrorCode::InvalidInput,
                    format!("Unknown status {status:?}."),
                )
                .at("--status")
            })
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    let subject_kinds = args
        .kind
        .iter()
        .map(|kind| normalize_kind(kind))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let rule_ids = args
        .rule
        .iter()
        .map(|rule| require_rule(rule, "--rule").map(|()| rule.clone()))
        .collect::<Result<BTreeSet<_>, _>>()?;
    let read_ids = args
        .reads
        .iter()
        .map(|id| {
            id.trim().parse::<Id>().map_err(|_| {
                let mut failure = Failure::new(
                    ErrorCode::InvalidInput,
                    format!("Invalid record ID {id:?}."),
                )
                .at("--reads");
                failure.error.actual = Some(json!(id));
                failure
            })
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    Ok(GapFilter {
        statuses,
        subject_kinds,
        rule_ids,
        read_ids,
    })
}

/// A `frontier` argv whose first page reads `snapshot`, not the current head,
/// so a drill-down from another read stays on that read's snapshot.
pub(crate) fn snapshot_argv(
    workspace: &[String],
    case_id: Id,
    snapshot: &Snapshot,
    filter: &GapFilter,
) -> Vec<String> {
    let base = Base {
        workspace: workspace.to_vec(),
        case: case_id.to_string(),
        catalog: std::cell::OnceCell::new(),
    };
    let cursor = GapCursor::start(
        case_id,
        snapshot.clone(),
        filter.clone(),
        GapOrdering::GapId,
    );
    base.list(filter, DEFAULT_GAP_PAGE_LIMIT, Some(&cursor.encode()))
}

fn kind_name(kind: Kind) -> String {
    format!("{kind:?}").to_ascii_lowercase()
}

/// Accept a record kind prefix or its lowercase name, and bind the prefix.
fn normalize_kind(text: &str) -> Result<String, Failure> {
    let wanted = text.trim().to_ascii_lowercase();
    Kind::ALL
        .iter()
        .find(|kind| kind.prefix() == wanted || kind_name(**kind) == wanted)
        .map(|kind| kind.prefix().to_owned())
        .ok_or_else(|| {
            let mut failure = Failure::new(
                ErrorCode::InvalidInput,
                format!("Unknown record kind {text:?}; pass a kind prefix or name."),
            )
            .at("--kind");
            failure.error.expected = Some(json!(
                Kind::ALL
                    .iter()
                    .map(|kind| json!({"prefix": kind.prefix(), "name": kind_name(*kind)}))
                    .collect::<Vec<_>>()
            ));
            failure.error.actual = Some(json!(text));
            failure
        })
}

/// The rule that reports a review whose read set changed since.
const STALE_READ_SET: &str = "review.stale_read_set";

/// What a gap's commands are built from beyond its rule's operation
/// (bn-32uz): the commands of the finishing step that takes the gap, as
/// `next` gives them, and the subject each stale review reviewed.
#[derive(Default)]
struct Routes {
    /// The words of each finishing command, after the program, workspace
    /// and case, by the gap ID of the step.
    finishing: BTreeMap<String, Vec<Vec<String>>>,
    /// The record each review on the page reviewed, by the review.
    reviewed: BTreeMap<Id, Id>,
}

impl Routes {
    /// True when a gap on the page is a finishing step or a stale review.
    fn wanted(gaps: &[Gap]) -> bool {
        gaps.iter().any(|gap| {
            gap.rule_id == STALE_READ_SET || finishing::step_kind(&gap.rule_id).is_some()
        })
    }

    /// `inventory` is every gap of the case at the snapshot `state` reads;
    /// `page` the gaps to build routes for.
    fn build(state: &State, case_id: Id, inventory: &[Gap], page: &[Gap]) -> Self {
        if !Self::wanted(page) {
            return Self::default();
        }
        let finishing = if page
            .iter()
            .any(|gap| finishing::step_kind(&gap.rule_id).is_some())
        {
            finishing::finishing_steps(state, case_id, inventory)
                .steps
                .into_iter()
                .filter_map(|step| {
                    let commands = step.commands.into_iter().map(|command| command.args);
                    Some((step.gap_id?, commands.collect()))
                })
                .collect()
        } else {
            BTreeMap::new()
        };
        let reviewed = page
            .iter()
            .filter(|gap| gap.rule_id == STALE_READ_SET)
            .filter_map(|gap| {
                let review = gap.subject_refs.first()?;
                let record = state
                    .revision(*review)
                    .or_else(|| state.current(review.id))?;
                let subject: RevisionRef =
                    serde_json::from_value(record.body["subject_ref"].clone()).ok()?;
                Some((review.id, subject.id))
            })
            .collect();
        Self {
            finishing,
            reviewed,
        }
    }
}

fn item_value(base: &Base, gap: &Gap, routes: &Routes) -> Value {
    let mut item = serde_json::to_value(gap).expect("gap serializes");
    item["inspect_argvs"] = json!(
        gap.subject_refs
            .iter()
            .map(|subject| base.show(subject))
            .collect::<Vec<_>>()
    );
    if let Some(argv) = gap
        .suggested_operation
        .as_deref()
        .and_then(|operation| base.schema(operation))
    {
        item["schema_argv"] = json!(argv);
    }
    // A finishing step's gap is offered the step's commands, as `next`
    // offers them (bn-32uz): a conclusion that needs review and cites an
    // older revision is re-pinned before it is reviewed.
    if let Some(commands) = routes.finishing.get(&gap.gap_id) {
        item["commands"] = json!(
            commands
                .iter()
                .map(|words| {
                    let mut argv = base.prefix();
                    argv.extend(words.iter().cloned());
                    argv
                })
                .collect::<Vec<_>>()
        );
    } else if let Some(operation) = gap.suggested_operation.as_deref() {
        // An operation a noun command writes is offered as that command
        // (bn-1m4q). A stale review's fresh review is of the record it
        // reviewed, and supersedes it, which ends the gap (bn-32uz).
        let review = gap
            .subject_refs
            .first()
            .filter(|_| gap.rule_id == STALE_READ_SET);
        let reviewed = review.and_then(|review| routes.reviewed.get(&review.id));
        let subject = reviewed
            .copied()
            .or_else(|| gap.subject_refs.first().map(|subject| subject.id))
            .map(|id| id.to_string());
        if let Some(words) = crate::schema::noun_words(operation, subject.as_deref()) {
            let mut argv = base.prefix();
            argv.extend(words);
            if let (Some(review), Some(_)) = (review, reviewed) {
                argv.extend(["--supersedes".into(), review.id.to_string()]);
            }
            item["commands"] = json!([argv]);
        }
    }
    item["explain_argv"] = json!(base.explain(&gap.gap_id));
    item
}

fn page_value(base: &Base, page: &GapPage, routes: &Routes) -> Value {
    let mut value = serde_json::to_value(page).expect("gap page serializes");
    value["gaps"] = json!(
        page.gaps
            .iter()
            .map(|gap| item_value(base, gap, routes))
            .collect::<Vec<_>>()
    );
    let mut subjects = BTreeMap::<RevisionRef, Vec<&str>>::new();
    for gap in &page.gaps {
        for subject in &gap.subject_refs {
            subjects
                .entry(*subject)
                .or_default()
                .push(gap.gap_id.as_str());
        }
    }
    value["subjects"] = json!(
        subjects
            .into_iter()
            .map(|(subject, gap_ids)| json!({
                "id": subject.id,
                "revision": subject.revision,
                "gap_ids": gap_ids,
            }))
            .collect::<Vec<_>>()
    );
    if let Some(cursor) = &page.next_cursor {
        value["next_page_argv"] = json!(base.list(&page.filter, page.limit, Some(cursor)));
    }
    if page.newer_head.is_some() {
        value["restart_argv"] = json!(base.list(&page.filter, page.limit, None));
    }
    if let Some(limits) = value["limits"].as_array_mut() {
        limits.push(json!(NOT_AN_ASSIGNMENT));
    }
    value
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

fn render_page(value: &Value, page: &GapPage) -> String {
    let mut text = format!(
        "case {}  snapshot {}  rules {}\n",
        page.case_id, page.snapshot.sequence, page.rule_version
    );
    text.push_str(&snapshot::label_text(value));
    let shown_end = page.position + page.gaps.len();
    text.push_str(&format!(
        "gaps {}-{} of {} matching; {} in the inventory\n",
        if page.gaps.is_empty() {
            page.position
        } else {
            page.position + 1
        },
        shown_end,
        page.matching_total,
        page.inventory_total
    ));
    for (index, gap) in page.gaps.iter().enumerate() {
        let item = &value["gaps"][index];
        text.push_str(&format!(
            "{}\n   {}  {} ({})\n   {}\n",
            gap.gap_id,
            status_name(gap.status),
            gap.rule_id,
            gap.rule_version,
            gap.reason
        ));
        let subjects = gap
            .subject_refs
            .iter()
            .map(|subject| format!("{}@{}", subject.id, subject.revision))
            .collect::<Vec<_>>();
        text.push_str(&format!("   subjects: {}\n", subjects.join(", ")));
        if let Some(advice) = &gap.advice {
            text.push_str(&advice_line(advice));
        }
        let prerequisites = gap
            .prerequisites
            .iter()
            .map(|prerequisite| {
                let state = serde_json::to_value(prerequisite.state)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_default();
                format!("{} ({state})", prerequisite.name)
            })
            .collect::<Vec<_>>();
        text.push_str(&format!(
            "   prerequisites: {}\n",
            if prerequisites.is_empty() {
                "none recorded".to_owned()
            } else {
                prerequisites.join(", ")
            }
        ));
        for route in item["inspect_argvs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(argv_text)
        {
            text.push_str(&format!("   Show: {route}\n"));
        }
        let commands: Vec<String> = item["commands"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(argv_text)
            .collect();
        for route in &commands {
            text.push_str(&format!("   Run: {route}\n"));
        }
        if commands.is_empty()
            && let Some(route) = argv_text(&item["schema_argv"])
        {
            text.push_str(&format!("   Schema: {route}\n"));
        }
    }
    if let Some(route) = argv_text(&value["next_page_argv"]) {
        text.push_str(&format!("Next page: {route}\n"));
    }
    if let Some(head) = &page.newer_head {
        text.push_str(&format!(
            "Writes were committed after this snapshot (head {}); drop --cursor to read them.\n",
            head.sequence
        ));
    }
    text.push_str("No detected gaps means no gap was emitted by this rule version; it does not mean the investigation is complete.\n");
    text.push_str(NOT_AN_ASSIGNMENT);
    text
}

fn explain(base: &Base, case_id: Id, gap_id: &str, pinned: &Pinned) -> Result<Output, Failure> {
    let list = base.list(&GapFilter::default(), DEFAULT_GAP_PAGE_LIMIT, None);
    let replay = pinned.read();
    let inventory = enumerate_gaps(&replay.state, &replay.snapshot, case_id)?;
    let explanation = explain_gap(&replay.state, &inventory, gap_id)
        .map_err(|failure| failure.with_argv(list.clone()))?;
    let mut value = serde_json::to_value(&explanation).expect("gap explanation serializes");
    if let Some(gap) = &explanation.gap {
        let routes = Routes::build(
            &replay.state,
            case_id,
            &inventory.gaps,
            std::slice::from_ref(gap),
        );
        value["gap"] = item_value(base, gap, &routes);
    }
    value["frontier_argv"] = json!(list);
    snapshot::label_output(&mut value, pinned);
    let mut text = render_explanation(&explanation);
    let label = snapshot::label_text(&value);
    if !label.is_empty() {
        text.push('\n');
        text.push_str(label.trim_end());
    }
    Ok(Output::new(value, text))
}

fn render_explanation(explanation: &GapExplanation) -> String {
    let rule = &explanation.rule;
    let mut text = format!(
        "{}\n   rule {} ({})  emits {}\n   condition: {}\n   reads: {}\n   persistence: {}\n",
        explanation.gap_id,
        rule.rule_id,
        rule.rule_version,
        status_name(rule.emitted_status),
        rule.condition,
        rule.inspected_fields.join("; "),
        rule.persistence,
    );
    text.push_str(&format!(
        "case {}  snapshot {}: {}\n",
        explanation.case_id,
        explanation.snapshot.sequence,
        if explanation.emitted {
            "emitted"
        } else {
            "not emitted"
        }
    ));
    for subject in &explanation.subjects {
        text.push_str(&format!(
            "   subject {}: {}\n",
            subject.id,
            subject.current_revision.map_or_else(
                || "absent from the case".to_owned(),
                |revision| format!("revision {revision}")
            )
        ));
    }
    for limit in &explanation.limits {
        text.push_str(&format!("{limit}\n"));
    }
    text.trim_end().to_owned()
}

/// One indented line naming the advice feedback behind a gap, and each reason
/// a deferral lapsed. The authored reason stays in the annotation.
pub(crate) fn advice_line(advice: &GapAdvice) -> String {
    let mut text = match advice.state {
        AdviceState::Deferred => format!(
            "   advice: deferred by {} in {}@{}; rule status {}\n",
            advice.recorded_by,
            advice.feedback_ref.id,
            advice.feedback_ref.revision,
            status_name(advice.rule_status)
        ),
        AdviceState::Resurfaced => format!(
            "   advice: deferral {}@{} by {} no longer holds\n",
            advice.feedback_ref.id, advice.feedback_ref.revision, advice.recorded_by
        ),
        AdviceState::Resumed => format!(
            "   advice: resumed by {} in {}@{}\n",
            advice.recorded_by, advice.feedback_ref.id, advice.feedback_ref.revision
        ),
    };
    for change in &advice.resurfaced_because {
        text.push_str(&format!("     {}\n", change.description));
    }
    text
}
