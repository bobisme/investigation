//! Attributed review, scoped objections, and conclusion promotion.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    PROGRAM_NAME,
    basis::{
        MembershipBasis, MembershipRule, MembershipScope, ObjectionBody, basis_digest, membership,
        membership_members,
    },
    catalog::{OperationDescriptor, OperationInfo},
    command::{Reference, RevisionRef},
    evaluate::ThresholdOperator,
    evidence::{
        ArtifactAvailability, ArtifactBody, ArtifactIntegrity, MeasurementValidity,
        ObservationBasis, ObservationBody, SelectorValidation, TextQuoteState,
    },
    freshness::{Freshness, FreshnessIndex},
    guardrails::GuardedOperation,
    header::{Actor, Knowledge},
    identity::{Id, Kind},
    objection_policy::{open_objections, raised_after_review},
    pack_policy::{self, Gate, Subject},
    review::{
        AssessmentRelation, ConclusionCreate, ConclusionStatus, ConclusionValidate,
        ContextIsolation, EffectiveDisposition, ObjectionChange, ObjectionRaise, ObjectionSeverity,
        ObjectionStatus, ReviewContext, ReviewStatus, ReviewSubmit, ValidationVerdict,
    },
    state::{OperationContext, Record, State},
    wire::{Digest, ErrorCode, Failure},
};

const EVIDENCE: &[Kind] = &[
    Kind::Observation,
    Kind::Assessment,
    Kind::Artifact,
    Kind::Source,
    Kind::Run,
    Kind::Comparison,
    Kind::Conclusion,
];
/// What a validation review may name in `materials_examined`: the evidence
/// kinds, and the hypotheses and options it weighed the subject against
/// (bn-1m4q). Reading the rivals is part of a review.
const EXAMINED: &[Kind] = &[
    Kind::Observation,
    Kind::Assessment,
    Kind::Artifact,
    Kind::Source,
    Kind::Run,
    Kind::Comparison,
    Kind::Conclusion,
    Kind::Hypothesis,
    Kind::Option,
];
const SUBJECTS: &[Kind] = &[
    Kind::Case,
    Kind::Question,
    Kind::Conclusion,
    Kind::Decision,
    Kind::Hypothesis,
    Kind::Comparison,
];
/// What an objection may dispute: a review subject, or a written report
/// (ADR 0035 item 7), which a new submit answers.
const OBJECTION_SUBJECTS: &[Kind] = &[
    Kind::Case,
    Kind::Question,
    Kind::Conclusion,
    Kind::Decision,
    Kind::Hypothesis,
    Kind::Comparison,
    Kind::Report,
];

/// The review body stores exact references and attributed review statements.
/// Memberships are computed at acceptance, including empty scoped sets.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ValidationReviewBody {
    pub kind: ReviewKind,
    pub status: ReviewStatus,
    pub subject_ref: RevisionRef,
    pub basis_digest: Digest,
    pub read_set: Vec<RevisionRef>,
    pub memberships: Vec<MembershipBasis>,
    pub method: String,
    pub materials_examined: Vec<RevisionRef>,
    pub shared_dependencies: Vec<String>,
    pub objection_refs: Vec<RevisionRef>,
    pub verdict: ValidationVerdict,
    pub caveats: Vec<String>,
    pub context_isolation: ContextIsolation,
    pub context: ReviewContext,
    /// Earlier reviews of the subject by the same actor that this review
    /// replaces (ADR 0033).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supersedes: Vec<RevisionRef>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReviewKind {
    Validation,
    Blindspot,
}

#[derive(Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CausalTest {
    factor_ref: Reference,
    variable: String,
    baseline: Reference,
    treatment: Reference,
    reversal: Reference,
    failure_boundary: FailureBoundary,
}

#[derive(Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct FailureBoundary {
    operator: ThresholdOperator,
    value: crate::input::DecimalString,
    unit: String,
}

impl FailureBoundary {
    fn matches(&self, measured: &crate::input::DecimalString) -> bool {
        let ordering = measured.numeric_cmp(&self.value);
        match self.operator {
            ThresholdOperator::LessThan => ordering.is_lt(),
            ThresholdOperator::AtMost => ordering.is_le(),
            ThresholdOperator::Equal => ordering.is_eq(),
            ThresholdOperator::AtLeast => ordering.is_ge(),
            ThresholdOperator::GreaterThan => ordering.is_gt(),
        }
    }
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ConclusionRequest {
    #[serde(flatten)]
    content: ConclusionCreate,
    #[serde(skip_serializing_if = "Option::is_none")]
    causal_test: Option<CausalTest>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ConclusionAmend {
    conclusion_ref: RevisionRef,
    replacement: ConclusionRequest,
    reason: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ConclusionReview {
    conclusion_ref: RevisionRef,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ConclusionDisposition {
    conclusion_ref: RevisionRef,
    status: ConclusionStatus,
    reason: String,
    evidence_refs: Vec<Reference>,
    successor_ref: Option<Reference>,
}

fn failure(code: ErrorCode, path: &str, message: impl Into<String>) -> Failure {
    Failure::new(code, message).at(path)
}

fn gate(path: &str, message: impl Into<String>) -> Failure {
    failure(ErrorCode::GateFailed, path, message)
}

fn invalid(path: &str, message: impl Into<String>) -> Failure {
    failure(ErrorCode::InvalidInput, path, message)
}

fn integrity() -> Failure {
    Failure::new(
        ErrorCode::IntegrityFailure,
        "Invalid stored review dependency.",
    )
}

fn text(value: &str, path: &str) -> Result<(), Failure> {
    if value.trim().is_empty() {
        return Err(invalid(path, "Supply nonblank text."));
    }
    Ok(())
}

fn decode<T: DeserializeOwned>(value: &Value) -> Result<T, Failure> {
    crate::input::decode(value).map_err(|_| integrity())
}

fn encode(value: impl Serialize) -> Result<Value, Failure> {
    serde_json::to_value(value).map_err(|_| integrity())
}

fn resolve(
    ctx: &OperationContext<'_>,
    reference: &Reference,
    kinds: &[Kind],
    path: &str,
) -> Result<RevisionRef, Failure> {
    if let Reference::Existing(exact) = reference {
        let kind = exact.id.kind();
        return if kinds.contains(&kind) {
            ctx.resolve(reference, kind, path)
        } else {
            Err(Failure::wrong_kind(
                ErrorCode::InvalidInput,
                path,
                kinds,
                kind,
            ))
        };
    }
    kinds
        .iter()
        .find_map(|kind| ctx.resolve(reference, *kind, path).ok())
        .ok_or_else(|| {
            failure(
                ErrorCode::UnknownReference,
                path,
                "Use an exact same-case revision or a preceding alias of the expected kind.",
            )
        })
}

fn refs(
    ctx: &OperationContext<'_>,
    entries: &[Reference],
    kinds: &[Kind],
    path: &str,
) -> Result<Vec<RevisionRef>, Failure> {
    let mut seen = BTreeSet::new();
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let path = format!("{path}/{index}");
            let revision = resolve(ctx, entry, kinds, &path)?;
            if !seen.insert(revision.id) {
                return Err(invalid(&path, "Supply one revision per record."));
            }
            Ok(revision)
        })
        .collect()
}

fn current<'a>(
    state: &'a State,
    case: Id,
    expected: RevisionRef,
    path: &str,
) -> Result<&'a Record, Failure> {
    let record = state
        .current(expected.id)
        .filter(|record| record.header.case_id == case)
        .ok_or_else(|| {
            failure(
                ErrorCode::UnknownReference,
                path,
                "The record is unavailable in this case.",
            )
        })?;
    if record.reference() != expected {
        // bn-fvt3: the conflict named no record and had no repair, so
        // agents re-sent the same envelope.
        let current = record.reference().revision;
        let mut conflict = failure(
            ErrorCode::RevisionConflict,
            path,
            format!(
                "{} changed: this cites revision {}, and the current one is {current}. Read it, then cite revision {current} if the judgment still holds.",
                expected.id, expected.revision
            ),
        )
        .with_argv(vec![
            PROGRAM_NAME.into(),
            "show".into(),
            expected.id.to_string(),
            "--depth".into(),
            "summary".into(),
        ]);
        conflict.error.expected = Some(json!(expected.revision));
        conflict.error.actual = Some(json!(record.reference().revision));
        conflict.error.retry = Some("reassess".into());
        return Err(conflict);
    }
    Ok(record)
}

/// The revision a promotion reads for a cited one. A cited Source or Artifact
/// reads its current revision when only evidentiary use changed: the reader
/// examines the judgments too. A cited Assessment or Conclusion reads its
/// current revision when only its likelihood changed. Any cited record reads
/// its current revision when the shared freshness predicate finds the change
/// benign ([`crate::freshness::benign_successor`]), such as a measurement
/// judgment that keeps or raises effective validity or a criterion restated
/// without change. Any other change is a revision conflict naming the record
/// and the trigger. The freshness index's basis-expansion check walks this
/// same closure, so a benign revision neither blocks a promotion nor hides a
/// new required read from the index. `reader` is the record whose field cites
/// `reference`, so the reader-relative resolution rule applies as it does to
/// the index's edge from that record; `None` judges without a reader.
fn cited<'a>(
    state: &'a State,
    case: Id,
    reference: RevisionRef,
    path: &str,
    reader: Option<&Record>,
) -> Result<&'a Record, Failure> {
    let successor = match reference.id.kind() {
        Kind::Source | Kind::Artifact => crate::source_ops::use_successor(state, case, reference),
        Kind::Assessment | Kind::Conclusion => {
            crate::likelihood::likelihood_only_successor(state, case, reference)
        }
        _ => None,
    }
    .or_else(|| match reader {
        Some(reader) => crate::freshness::benign_successor_for(state, case, reference, reader),
        None => crate::freshness::benign_successor(state, case, reference),
    });
    if let Some(record) = successor {
        return Ok(record);
    }
    current(state, case, reference, path).map_err(|mut failure| {
        if failure.error.code == ErrorCode::RevisionConflict
            && let Some(trigger) = match reader {
                Some(reader) => {
                    crate::freshness::successor_change_for(state, case, reference, reader)
                }
                None => crate::freshness::successor_change(state, case, reference),
            }
        {
            failure.error.message = format!(
                "{} changed since revision {}: {}. Inspect its current revision.",
                reference.id,
                reference.revision,
                trigger.describe()
            );
        }
        failure
    })
}

fn scoped<'a>(
    ctx: &'a OperationContext<'_>,
    expected: RevisionRef,
    kind: Kind,
    path: &str,
) -> Result<&'a Record, Failure> {
    if expected.id.kind() != kind {
        return Err(invalid(path, format!("Expected a {kind} record.")));
    }
    current(
        ctx.state(),
        ctx.case_id().ok_or_else(integrity)?,
        expected,
        path,
    )
}

fn add_field_refs(
    body: &Value,
    fields: &[&str],
    output: &mut Vec<RevisionRef>,
) -> Result<(), Failure> {
    for field in fields {
        match &body[*field] {
            Value::Null => {}
            value @ Value::Array(_) => output.extend(decode::<Vec<RevisionRef>>(value)?),
            value => output.push(decode(value)?),
        }
    }
    Ok(())
}

/// The lists of a Conclusion that pin evidence it rests on, with the
/// `conclusion amend` flag that replaces each (bn-1ut7).
const PINNED_LISTS: [(&str, &str); 2] = [
    ("support_refs", "--support"),
    ("contradiction_refs", "--contradiction"),
];

/// A Conclusion's own pin to a revision that has since changed in a way a
/// review must recheck (bn-1ut7). A review of the conclusion, its request for
/// review and its validation are refused until the conclusion cites the
/// current revision; `conclusion amend` with the list again pins it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StalePin {
    /// `support_refs` or `contradiction_refs`.
    pub field: &'static str,
    /// The pinned, older revision.
    pub pinned: RevisionRef,
    /// The current revision of the same record.
    pub current: u64,
    /// What changed, as the freshness index says it.
    pub change: Option<String>,
}

/// The stale pins of `body`, a Conclusion body read by `reader` (the
/// conclusion's record), in list order. A later revision that is benign to
/// the reader (the same rule a promotion applies) is not stale.
pub fn stale_pins(state: &State, reader: &Record, body: &Value) -> Vec<StalePin> {
    let case = reader.header.case_id;
    let mut pins = Vec::new();
    for (field, _) in PINNED_LISTS {
        for value in body[field].as_array().into_iter().flatten() {
            let Ok(pinned) = serde_json::from_value::<RevisionRef>(value.clone()) else {
                continue;
            };
            let Some(now) = state.current(pinned.id) else {
                continue;
            };
            if now.header.revision.0 == pinned.revision
                || cited(state, case, pinned, "", Some(reader)).is_ok()
            {
                continue;
            }
            pins.push(StalePin {
                field,
                pinned,
                current: now.header.revision.0,
                change: crate::freshness::successor_change_for(state, case, pinned, reader)
                    .map(|trigger| trigger.describe()),
            });
        }
    }
    pins
}

/// The `conclusion amend` words (after the program name) that pin the
/// current revision of each stale pin: each list that holds one, given
/// again with every ID it names, and a reason that names what moved.
pub fn repin_args(conclusion: Id, body: &Value, pins: &[StalePin]) -> Vec<String> {
    let mut argv = vec![
        "conclusion".to_owned(),
        "amend".to_owned(),
        conclusion.to_string(),
    ];
    for (field, flag) in PINNED_LISTS {
        if !pins.iter().any(|pin| pin.field == field) {
            continue;
        }
        for value in body[field].as_array().into_iter().flatten() {
            if let Some(id) = value["id"].as_str() {
                argv.extend([flag.to_owned(), id.to_owned()]);
            }
        }
    }
    let mut named: Vec<String> = Vec::new();
    for pin in pins {
        let id = pin.pinned.id.to_string();
        if !named.contains(&id) {
            named.push(id);
        }
    }
    argv.extend([
        "--reason".to_owned(),
        format!("Cite the current revision of {}", named.join(", ")),
    ]);
    argv
}

/// One stale pin in words: "obs-1 is cited at revision 1 in its support,
/// but revision 2 is current (material revision)".
pub fn stale_pin_words(pin: &StalePin) -> String {
    format!(
        "{} is cited at revision {} in its {}, but revision {} is current{}",
        pin.pinned.id,
        pin.pinned.revision,
        if pin.field == "support_refs" {
            "support"
        } else {
            "contradictions"
        },
        pin.current,
        pin.change
            .as_ref()
            .map(|change| format!(" ({change})"))
            .unwrap_or_default()
    )
}

/// The words of a command as one line, quoting a word with a space.
fn command_line(argv: &[String]) -> String {
    std::iter::once(PROGRAM_NAME.to_owned())
        .chain(argv.iter().map(|word| {
            if word.contains(' ') {
                format!("'{word}'")
            } else {
                word.clone()
            }
        }))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn inactive(record: &Record) -> bool {
    let body = &record.body;
    body["retracted"] == true
        || matches!(
            body["status"].as_str(),
            Some("retracted" | "withdrawn" | "rejected" | "superseded")
        )
        || matches!(
            body["lifecycle"].as_str(),
            Some("withdrawn" | "retired" | "rejected_within_scope")
        )
        || matches!(
            body["availability"].as_str(),
            Some("missing" | "intentionally_removed")
        )
}

fn subject_memberships(state: &State, target: &Record) -> Result<[MembershipBasis; 2], Failure> {
    let scope = MembershipScope::Subject {
        case_id: target.header.case_id,
        subject_id: target.header.id,
    };
    Ok([
        membership(state, MembershipRule::OpenObjections, scope.clone())?,
        membership(state, MembershipRule::MaterialAssumptions, scope)?,
    ])
}

pub fn promotion_memberships(
    state: &State,
    target: &Record,
) -> Result<Vec<MembershipBasis>, Failure> {
    let mut memberships = subject_memberships(state, target)?.to_vec();
    if target.header.id.kind() == Kind::Decision {
        let question: RevisionRef = decode(&target.body["question_ref"])?;
        let selected: Option<RevisionRef> = decode(&target.body["choice"]["option_ref"])?;
        let scope = |option_id| MembershipScope::Question {
            case_id: target.header.case_id,
            question_id: question.id,
            option_id,
        };
        memberships.push(membership(
            state,
            MembershipRule::EligibleOptions,
            scope(None),
        )?);
        memberships.push(membership(
            state,
            MembershipRule::ActiveHardCriteria,
            scope(selected.map(|option| option.id)),
        )?);
    }
    Ok(memberships)
}

fn causal_rivals(state: &State, record: &Record) -> Result<Vec<RevisionRef>, Failure> {
    causal_rivals_in(state, record, false)
}

/// Rival hypotheses of a causal conclusion's factors. With `tolerant`, a
/// factor whose later revision the gate would refuse is read at its cited
/// revision ([`required_reads`]).
fn causal_rivals_in(
    state: &State,
    record: &Record,
    tolerant: bool,
) -> Result<Vec<RevisionRef>, Failure> {
    if record.header.id.kind() != Kind::Conclusion {
        return Ok(Vec::new());
    }
    let mut factors = BTreeSet::new();
    let mut questions = BTreeSet::new();
    let case = record.header.case_id;
    for factor in record.body["causal_factors"]
        .as_array()
        .ok_or_else(integrity)?
    {
        let factor: RevisionRef = decode(&factor["hypothesis_ref"])?;
        let hypothesis = match cited(state, case, factor, "/causal_factors", Some(record)) {
            Err(_) if tolerant => state.revision(factor).ok_or_else(integrity)?,
            read => read?,
        };
        let question: RevisionRef = decode(&hypothesis.body["question_ref"])?;
        factors.insert(factor.id);
        questions.insert(question.id);
    }
    if factors.is_empty() {
        return Ok(Vec::new());
    }
    let mut rivals = Vec::new();
    for hypothesis in state.records().filter(|hypothesis| {
        hypothesis.header.case_id == case
            && hypothesis.header.id.kind() == Kind::Hypothesis
            && !factors.contains(&hypothesis.header.id)
            && !inactive(hypothesis)
    }) {
        let question: RevisionRef = decode(&hypothesis.body["question_ref"])?;
        if questions.contains(&question.id) {
            rivals.push(hypothesis.reference());
        }
    }
    Ok(rivals)
}

/// Exact dependency closure, including current revisions of material assumptions
/// whose reverse links name the subject or a transitive dependency.
pub fn required_read_set(state: &State, root: &Record) -> Result<Vec<RevisionRef>, Failure> {
    dependency_closure(state, root, false)
}

/// The records a reviewer of `root` must read: the same closure as
/// [`required_read_set`], walked without its promotion refusals. A
/// dependency whose later revision is not benign is read at its cited
/// revision, and a withdrawn or rejected dependency, a circular citation or
/// an assessment of an older claim basis is kept rather than refused. The
/// freshness index checks a validation review's read set against it, so a
/// new required read (such as a material assumption about a closure record)
/// is reported however else the closure changed. Only the IDs are meaningful.
pub fn required_reads(state: &State, root: &Record) -> Result<Vec<RevisionRef>, Failure> {
    dependency_closure(state, root, true)
}

fn dependency_closure(
    state: &State,
    root: &Record,
    tolerant: bool,
) -> Result<Vec<RevisionRef>, Failure> {
    struct Walk<'a> {
        state: &'a State,
        root: &'a Record,
        tolerant: bool,
        open: BTreeSet<Id>,
        seen: BTreeMap<Id, RevisionRef>,
    }
    impl<'a> Walk<'a> {
        /// A promotion refusal, or nothing in the tolerant walk.
        fn refuse(&self, message: &str) -> Result<(), Failure> {
            if self.tolerant {
                Ok(())
            } else {
                Err(gate("/read_set", message))
            }
        }

        fn visit(&mut self, record: &Record) -> Result<(), Failure> {
            let id = record.header.id;
            if self.open.len() >= 128 {
                return Err(gate(
                    "/read_set",
                    "The evidence dependency chain exceeds the promotion bound.",
                ));
            }
            if !self.open.insert(id) {
                return self.refuse("The evidence basis contains circular justification.");
            }
            let edges = crate::freshness::closure_link_edges(record)?;
            // Questions this record only works on (`question_ref`,
            // `parent`): read at their current revision while what they ask
            // is unchanged (bn-1s0p).
            let framing: BTreeSet<RevisionRef> = edges
                .iter()
                .filter(|(_, addresses)| *addresses)
                .map(|(target, _)| *target)
                .collect();
            let mut dependencies: Vec<RevisionRef> =
                edges.into_iter().map(|(target, _)| target).collect();
            dependencies.extend(causal_rivals_in(self.state, record, self.tolerant)?);
            // Only the members are read here, so their basis is not hashed.
            let assumptions = membership_members(
                self.state,
                MembershipRule::MaterialAssumptions,
                &MembershipScope::Subject {
                    case_id: self.root.header.case_id,
                    subject_id: id,
                },
            )?;
            for assumption in assumptions {
                dependencies.push(
                    self.state
                        .current(assumption.id)
                        .ok_or_else(integrity)?
                        .reference(),
                );
            }
            // An Assessment's subject is an association when this is itself the
            // Conclusion under review. Its evidence still participates in cycle checks.
            if record.header.id.kind() == Kind::Assessment
                && let Some(subject) = record.body.get("subject_ref")
            {
                let subject: RevisionRef = decode(subject)?;
                if subject.id == self.root.header.id {
                    if let Some(position) = dependencies
                        .iter()
                        .position(|reference| *reference == subject)
                    {
                        dependencies.remove(position);
                    }
                    let historic = self.state.revision(subject).ok_or_else(integrity)?;
                    if basis_digest(historic)? != basis_digest(self.root)? {
                        self.refuse("An assessment belongs to an older substantive claim basis.")?;
                    }
                }
            }
            for reference in dependencies {
                let case = self.root.header.case_id;
                // Source and Artifact use changes (assessment, withdrawal) and
                // benign later revisions of any kind keep the cited revision's
                // content; the current revision is what is read.
                let framed = framing
                    .contains(&reference)
                    .then(|| crate::freshness::framing_successor(self.state, case, reference))
                    .flatten();
                let child: &'a Record = match framed.map(Ok).unwrap_or_else(|| {
                    cited(self.state, case, reference, "/read_set", Some(record))
                }) {
                    Err(_) if self.tolerant => {
                        self.state.revision(reference).ok_or_else(integrity)?
                    }
                    Err(failure) => return Err(repin_repair(self.state, record, failure)),
                    Ok(read) => read,
                };
                if inactive(child) {
                    self.refuse(&format!(
                        "Dependency {} is withdrawn, retracted, or retired.",
                        reference.id
                    ))?;
                }
                if self.open.contains(&reference.id) {
                    self.refuse("The evidence basis contains circular justification.")?;
                }
                if self.seen.insert(reference.id, child.reference()).is_none() {
                    self.visit(child)?;
                }
            }
            self.open.remove(&id);
            Ok(())
        }
    }
    let mut walk = Walk {
        state,
        root,
        tolerant,
        open: BTreeSet::new(),
        seen: BTreeMap::new(),
    };
    walk.visit(root)?;
    Ok(walk.seen.into_values().collect())
}

/// A refusal on a revision conflict that `conclusion`'s own pin causes
/// (bn-1ut7): the message names the pin and the repair is the re-pin.
fn repin_repair(state: &State, conclusion: &Record, mut failure: Failure) -> Failure {
    if failure.error.code != ErrorCode::RevisionConflict {
        return failure;
    }
    // A pin held deeper in the closure: name the record that holds it, so
    // the refusal says where the old revision comes from (bn-1s0p).
    if conclusion.header.id.kind() != Kind::Conclusion {
        if let Some(head) = failure
            .error
            .message
            .strip_suffix(" Inspect its current revision.")
            .and_then(|message| message.split_once(':'))
            .map(|(head, rest)| format!("{head}, which {} cites:{rest}", conclusion.header.id))
        {
            failure.error.message = format!("{head} Inspect its current revision.");
        }
        return failure;
    }
    let pins = stale_pins(state, conclusion, &conclusion.body);
    if pins.is_empty() {
        return failure;
    }
    let concl = conclusion.header.id;
    let mut argv = repin_args(concl, &conclusion.body, &pins);
    failure.error.message = format!(
        "{} {concl} {}. Re-pin it, then try again: {}.",
        failure
            .error
            .message
            .trim_end_matches(" Inspect its current revision."),
        stale_pins_clause(&pins),
        command_line(&argv)
    );
    argv.splice(
        0..0,
        [
            PROGRAM_NAME.to_owned(),
            "--case".to_owned(),
            conclusion.header.case_id.to_string(),
        ],
    );
    failure.with_argv(argv)
}

fn stale_pins_clause(pins: &[StalePin]) -> String {
    let first = &pins[0];
    let more = if pins.len() > 1 {
        format!(" (and {} more)", pins.len() - 1)
    } else {
        String::new()
    };
    format!(
        "cites it at revision {} in its {}{more}, and an amend keeps that pin until the list is given again",
        first.pinned.revision,
        if first.field == "support_refs" {
            "support"
        } else {
            "contradictions"
        }
    )
}

fn shape_conclusion(request: &ConclusionRequest) -> Result<(), Failure> {
    let claim = &request.content;
    text(&claim.statement, "/statement")?;
    text(&claim.scope, "/scope")?;
    // Significance is optional (bn-h5r7, ADR 0027): empty means not
    // stated; whitespace alone is still refused.
    if !claim.significance.is_empty() {
        text(&claim.significance, "/significance")?;
    }
    for (index, caveat) in claim.caveats.iter().enumerate() {
        text(caveat, &format!("/caveats/{index}"))?;
    }
    for (index, change) in claim.would_change.iter().enumerate() {
        text(change, &format!("/would_change/{index}"))?;
    }
    for (index, open) in claim.kept_open.iter().enumerate() {
        text(&open.reason, &format!("/kept_open/{index}/reason"))?;
    }
    if let Some(test) = &request.causal_test {
        text(&test.variable, "/causal_test/variable")?;
        text(
            &test.failure_boundary.unit,
            "/causal_test/failure_boundary/unit",
        )?;
    }
    Ok(())
}

fn pin_conclusion(
    mut request: ConclusionRequest,
    ctx: &OperationContext<'_>,
) -> Result<Value, Failure> {
    let claim = &mut request.content;
    let support = refs(ctx, &claim.support_refs, EVIDENCE, "/support_refs")?;
    let alternatives = [EVIDENCE, &[Kind::Hypothesis]].concat();
    let contradictions = refs(
        ctx,
        &claim.contradiction_refs,
        &alternatives,
        "/contradiction_refs",
    )?;
    claim.support_refs = support.into_iter().map(Reference::Existing).collect();
    claim.contradiction_refs = contradictions
        .into_iter()
        .map(Reference::Existing)
        .collect();
    // What the conclusion confirms and rules out (ADR 0029): hypotheses of
    // this case, once each, and never on both sides.
    let confirmed = refs(
        ctx,
        &claim.confirmed_refs,
        &[Kind::Hypothesis],
        "/confirmed_refs",
    )?;
    let ruled_out = refs(
        ctx,
        &claim.ruled_out_refs,
        &[Kind::Hypothesis],
        "/ruled_out_refs",
    )?;
    if let Some(index) = ruled_out
        .iter()
        .position(|rival| confirmed.iter().any(|named| named.id == rival.id))
    {
        return Err(invalid(
            &format!("/ruled_out_refs/{index}"),
            "A conclusion cannot confirm and rule out the same hypothesis. Name it on one side.",
        ));
    }
    // A rival kept open (bn-39v3): a hypothesis of this case, once, and on
    // no other side.
    let mut kept = BTreeSet::new();
    for (index, open) in claim.kept_open.iter_mut().enumerate() {
        let path = format!("/kept_open/{index}/hypothesis_ref");
        let reference = resolve(ctx, &open.hypothesis_ref, &[Kind::Hypothesis], &path)?;
        if !kept.insert(reference.id) {
            return Err(invalid(&path, "Keep a hypothesis open once."));
        }
        if confirmed
            .iter()
            .chain(&ruled_out)
            .any(|named| named.id == reference.id)
        {
            return Err(invalid(
                &path,
                "A conclusion cannot keep open a hypothesis it confirms or rules out. Name it on one side.",
            ));
        }
        open.hypothesis_ref = Reference::Existing(reference);
    }
    claim.confirmed_refs = confirmed.into_iter().map(Reference::Existing).collect();
    claim.ruled_out_refs = ruled_out.into_iter().map(Reference::Existing).collect();
    let mut factors = BTreeSet::new();
    for (index, factor) in claim.causal_factors.iter_mut().enumerate() {
        let path = format!("/causal_factors/{index}/hypothesis_ref");
        let reference = resolve(ctx, &factor.hypothesis_ref, &[Kind::Hypothesis], &path)?;
        if !factors.insert(reference.id) {
            return Err(invalid(&path, "Name a hypothesis once as a causal factor."));
        }
        factor.hypothesis_ref = Reference::Existing(reference);
    }
    if let Some(test) = &mut request.causal_test {
        let factor = resolve(
            ctx,
            &test.factor_ref,
            &[Kind::Hypothesis],
            "/causal_test/factor_ref",
        )?;
        if !factors.contains(&factor.id) {
            return Err(invalid(
                "/causal_test/factor_ref",
                "Name one of the causal factors explicitly addressed by the toggle.",
            ));
        }
        test.factor_ref = Reference::Existing(factor);
        for (name, reference) in [
            ("baseline", &mut test.baseline),
            ("treatment", &mut test.treatment),
            ("reversal", &mut test.reversal),
        ] {
            *reference = Reference::Existing(resolve(
                ctx,
                reference,
                &[Kind::Observation],
                &format!("/causal_test/{name}"),
            )?);
        }
    }
    let mut body = encode(request)?;
    body["status"] = json!(ConclusionStatus::Candidate);
    Ok(body)
}

fn conclusion_create(
    payload: ConclusionRequest,
    ctx: &mut OperationContext<'_>,
) -> Result<(), Failure> {
    let body = pin_conclusion(payload, ctx)?;
    let unequal = unequal_discount(ctx.state(), ctx.case_id(), &body);
    let hedged = answer_words(ctx.state(), ctx.case_id(), &body, None);
    let stored = body.clone();
    let created = ctx.create(Kind::Conclusion, body)?;
    crate::observation_revision::warn_conclusion(ctx, created.id, &stored);
    warn_unequal(ctx, created.id, unequal);
    warn_answer_words(ctx, created.id, hedged);
    Ok(())
}

/// Review-status words and hedges in a statement, with the conclusion's
/// footing (bn-1s06, bn-2pad). Read before the write.
struct AnswerWordsFound {
    words: Vec<(crate::answer_hedge::AnswerWords, String)>,
    footing: crate::answer_hedge::Footing,
}

fn answer_words(
    state: &State,
    case: Option<Id>,
    body: &Value,
    conclusion: Option<Id>,
) -> AnswerWordsFound {
    let statement = body["statement"].as_str().unwrap_or_default();
    let words = crate::answer_hedge::find(statement)
        .into_iter()
        .map(|found| {
            let sentence =
                crate::authored_text::display_title(statement[found.start..found.end].trim(), 200);
            (found, sentence)
        })
        .collect();
    let footing = case
        .map(|case| crate::answer_hedge::footing(state, case, body, conclusion))
        .unwrap_or_default();
    AnswerWordsFound { words, footing }
}

/// The warnings of the answer-words family (bn-1s06, bn-2pad): never a
/// refusal.
fn warn_answer_words(ctx: &mut OperationContext<'_>, conclusion: Id, found: AnswerWordsFound) {
    let answers = conclusion.to_string();
    let limits = format!(
        "in its caveats ({PROGRAM_NAME} conclusion amend {conclusion} --add-caveat TEXT --reason TEXT)"
    );
    let contradiction =
        format!("{PROGRAM_NAME} conclusion amend {conclusion} --contradiction ID --reason TEXT");
    let at = crate::answer_hedge::Place {
        place: "the statement",
        status_note: "The conclusion's status gives the review status.",
        answers: &answers,
        limits: &limits,
        contradiction: &contradiction,
    };
    let unhedged = found.footing.warns().then_some(&found.footing);
    for (words, sentence) in &found.words {
        if let Some(message) = crate::answer_hedge::message(&at, words, sentence, unhedged) {
            ctx.warn(format!("conclusion.answer_hedge: {message}"));
        }
    }
}

/// Where the statement or a caveat discounts one source for an origin
/// limit another source it rests on shares (bn-3srt). Read before the
/// write, so the conclusion's own new revision plays no part.
struct UnequalFound {
    statement: Vec<crate::unequal_discount::Unequal>,
    /// Each with the caveat's text.
    caveats: Vec<(crate::unequal_discount::Unequal, String)>,
}

fn unequal_discount(state: &State, case: Option<Id>, body: &Value) -> UnequalFound {
    let mut found = UnequalFound {
        statement: Vec::new(),
        caveats: Vec::new(),
    };
    let Some(case) = case else {
        return found;
    };
    let relied = crate::unequal_discount::relied_on(state, body);
    if let Some(statement) = body["statement"].as_str() {
        found.statement = crate::unequal_discount::find(state, case, &relied, &[statement]);
    }
    let caveats: Vec<&str> = body["caveats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    found.caveats = crate::unequal_discount::find_in_caveats(state, case, &relied, &caveats)
        .into_iter()
        .map(|unequal| {
            let caveat = caveats[unequal.discount.text].to_owned();
            (unequal, caveat)
        })
        .collect();
    found
}

/// The unequal-discount warnings (bn-3srt): never a refusal.
fn warn_unequal(ctx: &mut OperationContext<'_>, conclusion: Id, found: UnequalFound) {
    for unequal in found.statement {
        ctx.warn(format!(
            "conclusion.unequal_discount: {}",
            unequal.message(
                "the statement",
                &format!(
                    "{PROGRAM_NAME} conclusion amend {conclusion} --add-caveat TEXT --reason TEXT"
                ),
            )
        ));
    }
    for (unequal, caveat) in found.caveats {
        let place = format!(
            "the caveat \"{}\"",
            crate::authored_text::display_title(&caveat, 120)
        );
        ctx.warn(format!(
            "conclusion.unequal_discount: {}",
            unequal.caveat_message(&place)
        ));
    }
}

fn conclusion_amend(
    payload: ConclusionAmend,
    ctx: &mut OperationContext<'_>,
) -> Result<(), Failure> {
    let previous = scoped(
        ctx,
        payload.conclusion_ref,
        Kind::Conclusion,
        "/conclusion_ref",
    )?;
    if inactive(previous) {
        return Err(gate(
            "/conclusion_ref",
            "Create a successor to amend a terminal conclusion.",
        ));
    }
    let stale = supporting_reviews(ctx, previous);
    let was_requested = previous.body["status"] == json!(ConclusionStatus::ReviewReady);
    let kept = previous.body["caveats"].clone();
    let mut body = pin_conclusion(payload.replacement, ctx)?;
    body["change_reason"] = json!(payload.reason);
    let dropped = dropped_caveats(&kept, &body["caveats"]);
    // Not a refusal (bn-1ut7): an amend keeps the pins it is given, and the
    // shortcut gives the stored ones, so a corrected observation stays cited
    // at its old revision. A review is then refused; the receipt says so.
    let stale_pins = stale_pins(ctx.state(), previous, &body);
    let repin =
        (!stale_pins.is_empty()).then(|| repin_args(payload.conclusion_ref.id, &body, &stale_pins));
    // An amend that rewords the claim while an objection is open (bn-1s06):
    // revisers answered an objection to a source's origin by weakening the
    // statement. Any open objection counts; the objection's words are not
    // read.
    let reworded = ["statement", "scope"]
        .iter()
        .any(|key| previous.body[*key] != body[*key]);
    let objections: Vec<String> = if reworded {
        crate::objection_policy::open_objections(
            ctx.state(),
            previous.header.case_id,
            &[payload.conclusion_ref.id].into(),
        )
        .unwrap_or_default()
        .iter()
        .map(|objection| objection.objection_ref.id.to_string())
        .collect()
    } else {
        Vec::new()
    };
    let unequal = unequal_discount(ctx.state(), Some(previous.header.case_id), &body);
    let hedged = answer_words(
        ctx.state(),
        Some(previous.header.case_id),
        &body,
        Some(payload.conclusion_ref.id),
    );
    let stored = body.clone();
    ctx.update(payload.conclusion_ref, body)?;
    crate::observation_revision::warn_conclusion(ctx, payload.conclusion_ref.id, &stored);
    warn_unequal(ctx, payload.conclusion_ref.id, unequal);
    warn_answer_words(ctx, payload.conclusion_ref.id, hedged);
    if !objections.is_empty() {
        let concl = payload.conclusion_ref.id;
        ctx.warn(format!(
            "conclusion.objection_open: this amend rewords {concl} while {} {} open. A limit that nothing in the case can settle, such as where a source came from, is a caveat beside the answer, not a weaker statement: {PROGRAM_NAME} conclusion amend {concl} --add-caveat TEXT --reason TEXT. State the answer the evidence supports.",
            objections.join(" and "),
            if objections.len() == 1 { "is" } else { "are" }
        ));
    }
    if let Some(repin) = repin {
        let concl = payload.conclusion_ref.id;
        ctx.warn(format!(
            "conclusion.stale_pin: {concl} still cites an older revision: {}. A review of {concl} is refused until it cites the current one. Read what changed, then re-pin: {}.",
            stale_pins
                .iter()
                .map(stale_pin_words)
                .collect::<Vec<_>>()
                .join("; "),
            command_line(&repin)
        ));
    }
    // Not a refusal (bn-rh35): a given caveat list replaces the stored one
    // (ADR 0029), so the receipt names each caveat the amend left out.
    if !dropped.is_empty() {
        let concl = payload.conclusion_ref.id;
        let quoted: Vec<String> = dropped
            .iter()
            .map(|caveat| format!("\"{}\"", crate::authored_text::display_title(caveat, 120)))
            .collect();
        ctx.warn(format!(
            "conclusion.caveats_dropped: this amend drops {} caveat{} of {concl}: {}. A caveat list replaces the stored one; to keep a caveat, add it back ({PROGRAM_NAME} conclusion amend {concl} --add-caveat TEXT --reason TEXT adds one and keeps the rest).",
            dropped.len(),
            if dropped.len() == 1 { "" } else { "s" },
            quoted.join("; ")
        ));
    }
    // Not a refusal (bn-1sb0): an amended revision needs a new request for
    // review, so the request the concluder made is withdrawn. Say so, with
    // the command that asks again.
    if was_requested {
        let concl = payload.conclusion_ref.id;
        ctx.warn(format!(
            "conclusion.review_request_withdrawn: this amend changed {concl}, so the review request on its earlier revision is withdrawn and {concl} is a candidate again, not up for review. Request review of the amended answer: {PROGRAM_NAME} conclusion request-review {concl}."
        ));
    }
    // Not a refusal (bn-3ski): the amend stands, but a review that supports
    // the revision it replaces no longer validates it.
    for review in stale {
        let concl = payload.conclusion_ref.id;
        ctx.warn(format!(
            "{} supports revision {} of {concl}; this amend makes it stale, so {concl} cannot be validated on it. Validate first ({PROGRAM_NAME} conclusion validate {concl} --review {}), or ask for a new review of the amended answer.",
            review.id, payload.conclusion_ref.revision, review.id
        ));
    }
    Ok(())
}

/// The caveats of `before` that `after` does not hold, in their order.
fn dropped_caveats(before: &Value, after: &Value) -> Vec<String> {
    let after: Vec<&str> = after
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    before
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|caveat| !after.contains(caveat))
        .map(str::to_owned)
        .collect()
}

/// The submitted validation Reviews that support `conclusion`'s current
/// revision while it is not yet validated: the reviews an amend would make
/// stale before they are used (bn-3ski).
fn supporting_reviews(ctx: &OperationContext<'_>, conclusion: &Record) -> Vec<RevisionRef> {
    if conclusion.body["status"] == "validated" {
        return Vec::new();
    }
    let current = conclusion.reference();
    ctx.records()
        .filter(|record| record.header.id.kind() == Kind::Review)
        .filter(|review| {
            let body = &review.body;
            body["kind"] == "validation"
                && body["status"] == "submitted"
                && body["verdict"] == "supports"
                && serde_json::from_value::<RevisionRef>(body["subject_ref"].clone()).ok()
                    == Some(current)
        })
        .map(Record::reference)
        .collect()
}

fn qualification(
    state: &State,
    case: Id,
    observation: RevisionRef,
) -> Result<(ObservationBody, &Record), Failure> {
    if observation.id.kind() != Kind::Observation {
        return Err(gate(
            "/support_refs",
            "Use an active observation in the same case.",
        ));
    }
    let record = cited(state, case, observation, "/support_refs", None)?;
    if inactive(record) {
        return Err(gate(
            "/support_refs",
            "Use an active observation in the same case.",
        ));
    }
    // Read the typed body only: corrections, assessments, origin traces and
    // guardrails keep their keys beside it.
    let body = ObservationBody::from_stored(&record.body).map_err(|_| integrity())?;
    let validity = crate::measurement_ops::effective_validity(state, record);
    if validity != MeasurementValidity::Valid {
        // The refused Observation and its validity, so a client can name the
        // judgement that would admit it (bn-3dri).
        let mut refusal = gate(
            "/support_refs",
            "An invalid or unevaluated observation cannot provide direct support.",
        );
        refusal.error.actual = Some(json!({
            "effective_validity": validity,
            "observation": observation.id,
        }));
        return Err(refusal);
    }
    let ObservationBasis::Source { artifact_ref, .. } = &body.basis else {
        return Err(gate(
            "/support_refs",
            "Cite a verified observation tied to inspectable original bytes.",
        ));
    };
    if artifact_ref.id.kind() != Kind::Artifact {
        return Err(integrity());
    }
    let artifact = match crate::source_ops::use_successor(state, case, *artifact_ref) {
        Some(artifact) => artifact,
        None => current(state, case, *artifact_ref, "/support_refs")?,
    };
    if let Some(withdrawn) = crate::source_ops::withdrawn_lineage(state, artifact) {
        return Err(gate(
            "/support_refs",
            format!(
                "Evidence from withdrawn {} cannot provide direct support. Withdrawal is not erasure; its bytes stay readable.",
                withdrawn.id
            ),
        ));
    }
    let artifact_body = ArtifactBody::from_stored(&artifact.body).map_err(|_| integrity())?;
    let source = match crate::source_ops::use_successor(state, case, artifact_body.source) {
        Some(source) => source,
        None => current(state, case, artifact_body.source, "/support_refs")?,
    };
    if source.header.id.kind() != Kind::Source
        || inactive(source)
        || inactive(artifact)
        || artifact_body.availability != ArtifactAvailability::Retained
        || artifact_body.integrity != ArtifactIntegrity::Verified
        // Every quoted passage, the first and each of more_quotes (ADR 0034).
        || body.basis.quotes().iter().any(|(selector, text_quote)| {
            artifact_body.digest.as_ref() != Some(&selector.artifact_digest)
                || selector.validation != SelectorValidation::Verified
                || !matches!(
                    text_quote.state,
                    TextQuoteState::Verified | TextQuoteState::NotApplicable
                )
        })
    {
        return Err(gate(
            "/support_refs",
            "Direct support requires retained, verified source bytes and an exact verified selector.",
        ));
    }
    Ok((body, record))
}

fn qualify_run<'a>(state: &'a State, case: Id, record: &Record) -> Result<&'a Record, Failure> {
    let run: RevisionRef = decode(&record.body["run_ref"]).map_err(|_| {
        gate(
            "/causal_test",
            "Every toggle observation must link an exact run revision.",
        )
    })?;
    let run = current(state, case, run, "/causal_test")?;
    if run.header.id.kind() != Kind::Run
        || run.body["execution_status"] != "completed"
        || run.body["evidence_completeness"] != "complete"
        || matches!(
            run.body["evidence_validity"].as_str(),
            Some("invalid" | "partial")
        )
    {
        return Err(gate(
            "/causal_test",
            "Each toggle observation must come from a completed attempt with complete evidence and no invalidity finding.",
        ));
    }
    Ok(run)
}

fn causal_gate(state: &State, conclusion: &Record) -> Result<(), Failure> {
    let factors: Vec<crate::review::CausalFactor> = decode(&conclusion.body["causal_factors"])?;
    if factors.is_empty() {
        return Ok(());
    }
    let test: CausalTest = decode(&conclusion.body["causal_test"]).map_err(|_| {
        gate(
            "/causal_test",
            "A causal claim requires an explicit verified baseline, intervention, and reversal.",
        )
    })?;
    let exact = |reference| match reference {
        Reference::Existing(reference) => Ok(reference),
        Reference::Client(_) => Err(integrity()),
    };
    let factor = exact(test.factor_ref)?;
    if factors.len() != 1
        || !factors
            .iter()
            .any(|row| row.hypothesis_ref == Reference::Existing(factor))
    {
        return Err(gate(
            "/causal_test/factor_ref",
            "This toggle qualifies only the exact named factor. Keep the claim scoped to that factor.",
        ));
    }
    let case = conclusion.header.case_id;
    let baseline_ref = exact(test.baseline)?;
    let treatment_ref = exact(test.treatment)?;
    let reversal_ref = exact(test.reversal)?;
    let (baseline, baseline_observation) = qualification(state, case, baseline_ref)?;
    let (treatment, treatment_observation) = qualification(state, case, treatment_ref)?;
    let (reversal, reversal_observation) = qualification(state, case, reversal_ref)?;
    let baseline_run = qualify_run(state, case, baseline_observation)?;
    let treatment_run = qualify_run(state, case, treatment_observation)?;
    let reversal_run = qualify_run(state, case, reversal_observation)?;
    let builds =
        [&baseline_run, &treatment_run, &reversal_run].map(|run| run.body["environment"].as_str());
    if !matches!(builds, [Some(a), Some(b), Some(c)] if !a.trim().is_empty() && a == b && b == c) {
        return Err(gate(
            "/causal_test",
            "Record a compatible, matching build and environment for the baseline, treatment, and reversal.",
        ));
    }
    if !(baseline_run.header.acceptance_sequence < treatment_run.header.acceptance_sequence
        && treatment_run.header.acceptance_sequence < reversal_run.header.acceptance_sequence)
        || baseline_run.header.id == treatment_run.header.id
        || baseline_run.header.id == reversal_run.header.id
        || treatment_run.header.id == reversal_run.header.id
    {
        return Err(gate(
            "/causal_test",
            "Cite three independently recorded attempts in baseline, treatment, and reversal order.",
        ));
    }
    let expected = json!([test.variable]);
    if [treatment_run, reversal_run].iter().any(|run| {
        run.body["evidence_kind"] != "interventional" || run.body["variables_changed"] != expected
    }) || baseline_run.body["variables_changed"] != json!([])
    {
        return Err(gate(
            "/causal_test/variable",
            "Only the named factor may change in the intervention and reversal.",
        ));
    }
    if [&treatment, &reversal].iter().any(|observation| {
        observation.evidence_kind != Some(crate::evidence::EvidenceKind::Interventional)
            || json!(observation.variables_changed) != expected
    }) || !baseline.variables_changed.is_empty()
    {
        return Err(gate(
            "/causal_test/variable",
            "The qualified observations must record the same intervention as their runs.",
        ));
    }
    match (&baseline.value, &treatment.value, &reversal.value) {
        (
            crate::evidence::ObservationValue::Measurement {
                value: before,
                unit: unit_a,
            },
            crate::evidence::ObservationValue::Measurement {
                value: during,
                unit: unit_b,
            },
            crate::evidence::ObservationValue::Measurement {
                value: after,
                unit: unit_c,
            },
        ) if unit_a == unit_b
            && unit_b == unit_c
            && unit_c == &test.failure_boundary.unit
            && test.failure_boundary.matches(before)
            && !test.failure_boundary.matches(during)
            && test.failure_boundary.matches(after)
            && baseline.extraction_method.is_some()
            && baseline.extraction_method == treatment.extraction_method
            && treatment.extraction_method == reversal.extraction_method =>
        {
            Ok(())
        }
        _ => Err(gate(
            "/causal_test",
            "The declared failure condition must hold at baseline, stop under treatment, and recur on reversal, using a shared unit and extraction method.",
        )),
    }
}

fn ready(state: &State, record: &Record) -> Result<Vec<RevisionRef>, Failure> {
    let support: Vec<RevisionRef> = decode(&record.body["support_refs"])?;
    let mut missing = Vec::new();
    if support.is_empty() {
        missing.push("direct_support");
    }
    if record.body["caveats"].as_array().is_none_or(Vec::is_empty) {
        missing.push("limitations");
    }
    if !missing.is_empty() {
        let mut failure = gate(
            "/conclusion_ref",
            "The candidate is missing required promotion inputs.",
        );
        failure.error.actual = Some(json!(missing));
        return Err(failure);
    }
    crate::absence_gate::promotion_gate(state, record)?;
    let basis = required_read_set(state, record)?;
    let case = record.header.case_id;
    let mut direct = false;
    for reference in support {
        let evidence = cited(state, case, reference, "/support_refs", Some(record))?;
        match reference.id.kind() {
            Kind::Observation => {
                qualification(state, case, reference)?;
                direct = true;
            }
            Kind::Assessment
                if evidence.body["relation"] == json!(AssessmentRelation::Supports) =>
            {
                for observation in decode::<Vec<RevisionRef>>(&evidence.body["evidence_refs"])? {
                    if observation.id.kind() == Kind::Observation {
                        qualification(state, case, observation)?;
                        direct = true;
                    }
                }
            }
            _ => {}
        }
    }
    if !direct {
        return Err(gate(
            "/support_refs",
            "Link a qualified observation or a supportive assessment of qualified observation evidence.",
        ));
    }
    causal_gate(state, record)?;
    let rivals = causal_rivals(state, record)?;
    if !rivals.is_empty() {
        let mut addressed: Vec<RevisionRef> = decode(&record.body["contradiction_refs"])?;
        // A rival the conclusion rules out is exposed too (ADR 0029, item 7).
        if let Some(ruled_out) = record.body.get("ruled_out_refs") {
            addressed.extend(decode::<Vec<RevisionRef>>(ruled_out)?);
        }
        for reference in &basis {
            if reference.id.kind() == Kind::Assessment {
                let assessment = current(state, case, *reference, "/contradiction_refs")?;
                if let Some(expectations) = assessment.body["rival_expectations"].as_array() {
                    for expectation in expectations {
                        add_field_refs(expectation, &["rival_ref"], &mut addressed)?;
                    }
                }
            }
        }
        let missing: Vec<_> = rivals
            .into_iter()
            .filter(|rival| !addressed.contains(rival))
            .collect();
        if !missing.is_empty() {
            let mut failure = gate(
                "/contradiction_refs",
                "Expose the live rival explanations or cite assessments that compare them.",
            );
            failure.error.expected = Some(json!(missing));
            return Err(failure);
        }
    }
    Ok(basis)
}

/// The transaction preconditions `conclusion.request_review` requires of
/// `record`: its exact dependency closure and the conclusion itself, as the
/// gate checks them (bn-3i61). A CLI command fills these in, so an agent need
/// not copy them from a refusal.
pub fn request_review_preconditions(
    state: &State,
    record: &Record,
) -> Result<Vec<RevisionRef>, Failure> {
    let mut expected = required_read_set(state, record)?;
    expected.push(record.reference());
    Ok(expected)
}

/// The transaction preconditions `conclusion.validate` requires: the
/// review's read set at the revisions the review still covers (a benign
/// successor where there is one), the conclusion, and the review when it was
/// accepted before this transaction (bn-3i61).
pub fn validate_preconditions(
    state: &State,
    record: &Record,
    review_body: &ValidationReviewBody,
    review: Option<RevisionRef>,
) -> Vec<RevisionRef> {
    let mut expected = read_set_preconditions(state, record, &review_body.read_set);
    expected.extend(review);
    expected
}

/// The preconditions [`validate_preconditions`] requires for a review with
/// `read_set` that the same transaction submits (bn-1ane): its read set at
/// the revisions it still covers, and the conclusion.
pub fn read_set_preconditions(
    state: &State,
    record: &Record,
    read_set: &[RevisionRef],
) -> Vec<RevisionRef> {
    let case = record.header.case_id;
    let mut expected: Vec<RevisionRef> = read_set
        .iter()
        .map(|read| {
            crate::freshness::benign_successor_for(state, case, *read, record)
                .map_or(*read, Record::reference)
        })
        .collect();
    expected.push(record.reference());
    expected
}

fn require_expected(ctx: &OperationContext<'_>, required: &[RevisionRef]) -> Result<(), Failure> {
    if required
        .iter()
        .any(|reference| ctx.preconditions().get(&reference.id) != Some(&reference.revision))
    {
        let mut failure = gate(
            "/preconditions",
            "Include every current required revision as a transaction precondition.",
        );
        failure.error.expected = Some(json!(required));
        return Err(failure);
    }
    Ok(())
}

fn review_argv(id: Id) -> Vec<String> {
    vec![
        PROGRAM_NAME.into(),
        "show".into(),
        id.to_string(),
        "--depth".into(),
        "full".into(),
        "--format".into(),
        "json".into(),
    ]
}

/// The read that returns a validation review's basis (`review_basis`: the
/// subject, its basis digest and the read set) for a Conclusion, Decision or
/// Comparison. `show ID --depth full` returns the same block for a Conclusion
/// or Decision. A `review.submit` refusal names this read instead of copying
/// its values into `expected` (ADR 0018).
fn packet_argv(id: Id) -> Vec<String> {
    // A written report has no blinded packet: its review basis is on `show`.
    if id.kind() == Kind::Report {
        return vec![
            PROGRAM_NAME.into(),
            "show".into(),
            id.to_string(),
            "--depth".into(),
            "full".into(),
            "--format".into(),
            "json".into(),
        ];
    }
    vec![
        PROGRAM_NAME.into(),
        "review".into(),
        "packet".into(),
        id.to_string(),
        "--format".into(),
        "json".into(),
    ]
}

fn summary_argv(id: Id) -> Vec<String> {
    vec![
        PROGRAM_NAME.into(),
        "show".into(),
        id.to_string(),
        "--depth".into(),
        "summary".into(),
        "--format".into(),
        "json".into(),
    ]
}

fn closure_changed(
    record: &Record,
    state: &State,
    basis: &Digest,
    expected: &[RevisionRef],
    sets: &[MembershipBasis],
) -> Result<(), Failure> {
    let current = state.current(record.header.id).ok_or_else(integrity)?;
    if basis_digest(current)? != *basis
        || required_read_set(state, current)? != expected
        || promotion_memberships(state, current)? != sets
    {
        let mut failure = gate(
            "/read_set",
            "The final transaction state changes the required review basis.",
        );
        failure.error.expected = Some(json!(required_read_set(state, current)?));
        return Err(failure.with_argv(review_argv(record.header.id)));
    }
    Ok(())
}

fn conclusion_request_review(
    payload: ConclusionReview,
    ctx: &mut OperationContext<'_>,
) -> Result<(), Failure> {
    let record = scoped(
        ctx,
        payload.conclusion_ref,
        Kind::Conclusion,
        "/conclusion_ref",
    )?;
    if record.body["status"] != json!(ConclusionStatus::Candidate) {
        return Err(gate(
            "/conclusion_ref",
            "Request review for a current candidate conclusion.",
        ));
    }
    let reads = ready(ctx.state(), record)
        .map_err(|failure| failure.with_argv(review_argv(record.header.id)))?;
    crate::confidence::require_named_reasons(record, "/conclusion_ref")?;
    let basis = basis_digest(record)?;
    let sets = promotion_memberships(ctx.state(), record)?;
    let mut expected = reads.clone();
    expected.push(payload.conclusion_ref);
    require_expected(ctx, &expected)?;
    let mut body = record.body.clone();
    let tracked = record.clone();
    warn_open_challenges(ctx, &tracked, &reads)?;
    body["status"] = json!(ConclusionStatus::ReviewReady);
    let (body, policy) = apply_pack_policy(ctx, Gate::ConclusionRequestReview, &tracked, body)?;
    ctx.update(payload.conclusion_ref, body)?;
    let actor = ctx.actor().clone();
    let id = tracked.header.id;
    ctx.check_final(move |state| {
        closure_changed(&tracked, state, &basis, &reads, &sets)?;
        policy.recheck(state, &actor, id)
    });
    Ok(())
}

/// Enforce the case's pinned pack policy for a Conclusion gate and store the
/// policy it consulted on the new revision.
fn apply_pack_policy(
    ctx: &mut OperationContext<'_>,
    gate_kind: Gate,
    record: &Record,
    mut body: Value,
) -> Result<(Value, pack_policy::Consulted), Failure> {
    let policy = pack_policy::consult(ctx, gate_kind)?;
    if let Some(fields) = body.as_object_mut() {
        fields.remove("gate_policy");
    }
    let gated = policy.enforce(
        ctx.state(),
        ctx.actor(),
        &Subject {
            body: &body,
            record: Some(record),
        },
    )?;
    for warning in policy.warnings() {
        ctx.warn(warning);
    }
    body["gate_policy"] = pack_policy::encode(&gated)?;
    Ok((body, policy))
}

fn context_shape(context: &ReviewContext) -> Result<(), Failure> {
    text(&context.activity, "/context/activity")?;
    text(&context.dependence_basis, "/context/dependence_basis")?;
    if let Some(Knowledge::Known(involvement)) = &context.prior_involvement {
        for (index, statement) in involvement.iter().enumerate() {
            text(
                statement,
                &format!("/context/prior_involvement/value/{index}"),
            )?;
        }
    }
    Ok(())
}

fn review_shape(payload: &ReviewSubmit) -> Result<(), Failure> {
    match payload {
        ReviewSubmit::Validation {
            method,
            context,
            objection_resolution,
            verdict,
            objection_refs,
            ..
        } => {
            text(method, "/method")?;
            if let Some(resolution) = objection_resolution {
                text(resolution, "/objection_resolution")?;
                if *verdict != ValidationVerdict::Supports || objection_refs.is_empty() {
                    return Err(invalid(
                        "/objection_resolution",
                        "Only a supporting review that cites objections in objection_refs \
                         resolves them. Leave objection_resolution out, or resolve the objection \
                         with objection.resolve.",
                    ));
                }
            }
            context_shape(context)
        }
        ReviewSubmit::Blindspot {
            method,
            scope_examined,
            checks_considered,
            limitations,
            context,
            ..
        } => {
            text(method, "/method")?;
            text(scope_examined, "/scope_examined")?;
            context_shape(context)?;
            if checks_considered.is_empty() || limitations.is_empty() {
                return Err(invalid(
                    "/checks_considered",
                    "Record the checks performed and the audit limitations.",
                ));
            }
            crate::blindspot_review::shape(&blindspot_detail(payload).ok_or_else(integrity)?)
        }
    }
}

fn blindspot_detail(payload: &ReviewSubmit) -> Option<crate::blindspot_review::Detail<'_>> {
    match payload {
        ReviewSubmit::Blindspot {
            verdict,
            gaps,
            no_gap_reason,
            audit,
            gap_dispositions,
            novel_gaps,
            ..
        } => Some(crate::blindspot_review::Detail {
            verdict: *verdict,
            gaps,
            no_gap_reason: no_gap_reason.as_deref(),
            audit: audit.as_deref(),
            gap_dispositions,
            novel_gaps,
        }),
        ReviewSubmit::Validation { .. } => None,
    }
}

fn normalized_read_set(
    ctx: &OperationContext<'_>,
    target: &Record,
    kind: ReviewKind,
    supplied: &[RevisionRef],
    required: &[RevisionRef],
    cited: &[RevisionRef],
) -> Result<Vec<RevisionRef>, Failure> {
    let mut by_id = BTreeMap::new();
    for (index, reference) in supplied.iter().enumerate() {
        let path = format!("/read_set/{index}");
        let record = current(ctx.state(), target.header.case_id, *reference, &path)?;
        // A rival the reviewer examined may have ended: reading a rejected
        // or retired hypothesis, or a ruled-out option, is part of a review
        // (bn-1m4q).
        let ended_rival = matches!(reference.id.kind(), Kind::Hypothesis | Kind::Option)
            && cited.contains(reference);
        if (inactive(record) && !ended_rival) || by_id.insert(reference.id, *reference).is_some() {
            return Err(invalid(
                &path,
                "Use one current, active revision per record.",
            ));
        }
    }
    by_id.remove(&target.header.id);
    let missing: Vec<RevisionRef> = required
        .iter()
        .filter(|required| by_id.get(&required.id) != Some(required))
        .copied()
        .collect();
    if missing.is_empty() {
        return Ok(by_id.into_values().collect());
    }
    // A record the review cites elsewhere in its payload (objection_refs or
    // materials_examined for a validation review, every required record for
    // a blindspot review) is named by ID: the reviewer chose it, so naming it
    // reveals nothing. Members of the subject's dependency closure are not
    // named: the refusal names the read that lists them, not its values
    // (ADR 0018).
    let (cited_missing, closure_missing): (Vec<RevisionRef>, Vec<RevisionRef>) = missing
        .into_iter()
        .partition(|reference| kind == ReviewKind::Blindspot || cited.contains(reference));
    let cited_ids: Vec<Id> = cited_missing.iter().map(|reference| reference.id).collect();
    let mut failure = if closure_missing.is_empty() {
        gate(
            "/read_set",
            "The read set must also hold the exact revision of each record the review cites in \
             objection_refs, materials_examined or its gap references. Add each record named in \
             actual.records at the revision you cite and read.",
        )
        .with_argv(summary_argv(cited_ids[0]))
    } else {
        gate(
            "/read_set",
            "The review omits part of the current dependency closure. Read review_basis with \
             review-packet (or show --depth full for a Conclusion or Decision) and cite every \
             record it lists, at the revision it gives, plus each record you cite in \
             objection_refs or materials_examined.",
        )
        .with_argv(packet_argv(target.header.id))
    };
    if !cited_ids.is_empty() {
        failure.error.actual = Some(json!({"records": cited_ids}));
    }
    Err(failure)
}

/// The earlier reviews a submission supersedes (ADR 0033): reviews of the
/// same subject, recorded by the same actor, not superseded already.
fn superseded_reviews(
    ctx: &OperationContext<'_>,
    named: &[Reference],
    subject: Id,
) -> Result<Vec<RevisionRef>, Failure> {
    let named = refs(ctx, named, &[Kind::Review], "/supersedes")?;
    let case = ctx.case_id().ok_or_else(integrity)?;
    crate::review_supersession::check_named(ctx.state(), case, ctx.actor(), subject, &named)
        .map_err(|(index, message)| gate(&format!("/supersedes/{index}"), &message))?;
    Ok(named)
}

fn review_submit(payload: ReviewSubmit, ctx: &mut OperationContext<'_>) -> Result<(), Failure> {
    let detail = blindspot_detail(&payload);
    let independence = match &payload {
        ReviewSubmit::Validation {
            context_isolation,
            context,
            ..
        }
        | ReviewSubmit::Blindspot {
            context_isolation,
            context,
            ..
        } => crate::review_independence::submission_warnings(*context_isolation, context),
    };
    let mut blindspot = None;
    // Objections a supporting review resolves (ADR 0030): the rationale, the
    // cited objections and the resolution evidence.
    let mut answered = None;
    let mut body = match payload.clone() {
        ReviewSubmit::Validation {
            subject_ref,
            basis_digest: supplied_basis,
            read_set,
            method,
            materials_examined,
            shared_dependencies,
            objection_refs,
            verdict,
            caveats,
            context_isolation,
            context,
            objection_resolution,
            supersedes,
        } => {
            let subject_ref = resolve(
                ctx,
                &subject_ref,
                &[
                    Kind::Conclusion,
                    Kind::Decision,
                    Kind::Comparison,
                    Kind::Report,
                ],
                "/subject_ref",
            )?;
            let supersedes = superseded_reviews(ctx, &supersedes, subject_ref.id)?;
            let target = current(
                ctx.state(),
                ctx.case_id().ok_or_else(integrity)?,
                subject_ref,
                "/subject_ref",
            )?;
            if inactive(target) {
                return Err(gate("/subject_ref", "Review an active target."));
            }
            let basis_digest = basis_digest(target)?;
            if basis_digest != supplied_basis {
                // No `expected` digest: the digest is what reading the basis
                // produces, so the refusal names the read (ADR 0018).
                return Err(gate(
                    "/basis_digest",
                    "The declared review basis differs from this exact claim, decision or \
                     report. Read review_basis with review-packet (or show --depth full for a \
                     Conclusion, Decision or Report) and cite its basis_digest and read_set.",
                )
                .with_argv(packet_argv(subject_ref.id)));
            }
            let mut required = required_read_set(ctx.state(), target)?;
            let materials_examined =
                refs(ctx, &materials_examined, EXAMINED, "/materials_examined")?;
            let objection_refs = refs(ctx, &objection_refs, &[Kind::Objection], "/objection_refs")?;
            for reference in &objection_refs {
                let objection: ObjectionBody =
                    decode(&ctx.exact(*reference).ok_or_else(integrity)?.body)?;
                if objection.subject_ref.id != subject_ref.id {
                    return Err(gate(
                        "/objection_refs",
                        "Cite objections concerning the review target.",
                    ));
                }
            }
            if verdict == ValidationVerdict::Supports {
                answer_open_objections(ctx.state(), target, &objection_refs)?;
            }
            required.extend(materials_examined.iter().copied());
            required.extend(objection_refs.iter().copied());
            required.sort_by_key(|reference| (reference.id, reference.revision));
            required.dedup();
            let cited: Vec<RevisionRef> = materials_examined
                .iter()
                .chain(&objection_refs)
                .copied()
                .collect();
            let read_set = normalized_read_set(
                ctx,
                target,
                ReviewKind::Validation,
                &read_set,
                &required,
                &cited,
            )?;
            // The resolution rests on the evidence examined; the hypotheses
            // and options read beside it are not evidence.
            let evidence: Vec<RevisionRef> = materials_examined
                .iter()
                .filter(|reference| EVIDENCE.contains(&reference.id.kind()))
                .copied()
                .collect();
            answered =
                objection_resolution.map(|reason| (reason, objection_refs.clone(), evidence));
            encode(ValidationReviewBody {
                kind: ReviewKind::Validation,
                status: ReviewStatus::Submitted,
                subject_ref,
                basis_digest,
                read_set,
                memberships: promotion_memberships(ctx.state(), target)?,
                method,
                materials_examined,
                shared_dependencies,
                objection_refs,
                verdict,
                caveats,
                context_isolation,
                context,
                supersedes,
            })?
        }
        ReviewSubmit::Blindspot {
            subject_ref,
            audited_snapshot,
            read_set,
            method,
            scope_examined,
            checks_considered,
            gaps,
            no_gap_reason,
            evidence_refs,
            assumption_refs,
            limitations,
            verdict,
            context_isolation,
            context,
            supersedes,
            ..
        } => {
            let subject_ref = resolve(ctx, &subject_ref, SUBJECTS, "/subject_ref")?;
            let supersedes = superseded_reviews(ctx, &supersedes, subject_ref.id)?;
            let target = current(
                ctx.state(),
                ctx.case_id().ok_or_else(integrity)?,
                subject_ref,
                "/subject_ref",
            )?;
            let evidence_refs = refs(ctx, &evidence_refs, EVIDENCE, "/evidence_refs")?;
            let assumption_refs = refs(
                ctx,
                &assumption_refs,
                &[Kind::Assumption],
                "/assumption_refs",
            )?;
            let resolved = crate::blindspot_review::resolve(
                ctx,
                subject_ref.id,
                &audited_snapshot,
                detail.as_ref().ok_or_else(integrity)?,
            )?;
            let mut required = evidence_refs.clone();
            required.extend(assumption_refs.iter().copied());
            required.extend(resolved.read.iter().copied());
            let read_set = normalized_read_set(
                ctx,
                target,
                ReviewKind::Blindspot,
                &read_set,
                &required,
                &[],
            )?;
            blindspot = Some(resolved);
            let mut body = json!({
                "kind": ReviewKind::Blindspot, "status": ReviewStatus::Submitted, "subject_ref": subject_ref,
                "audited_snapshot": audited_snapshot, "read_set": read_set, "method": method, "scope_examined": scope_examined,
                "checks_considered": checks_considered, "gaps": gaps, "no_gap_reason": no_gap_reason, "evidence_refs": evidence_refs,
                "assumption_refs": assumption_refs, "limitations": limitations, "verdict": verdict, "context_isolation": context_isolation,
                "context": context,
            });
            if !supersedes.is_empty() {
                body["supersedes"] = json!(supersedes);
            }
            body
        }
    };
    if let Some(resolved) = blindspot {
        resolved.store(&mut body, ctx);
    }
    let review = ctx.create(Kind::Review, body)?;
    if let Some((reason, objections, evidence)) = answered {
        for objection in objections {
            resolve_answered(ctx, objection, review, &reason, &evidence)?;
        }
    }
    independence
        .into_iter()
        .for_each(|warning| ctx.warn(warning));
    Ok(())
}

/// A supporting validation review must answer every open Objection on its
/// subject (ADR 0017). The reviewer answers one by citing it in
/// `objection_refs`, which puts its exact revision in the review's read set;
/// otherwise it is resolved or withdrawn first, or the verdict does not
/// support. A review built from an earlier snapshot, or from a summary that
/// leaves the challenge out, cannot cite what it never saw, so it is refused
/// rather than recorded as having judged the challenge. Objections on records
/// of the dependency closure are not citable here and stay with the existing
/// promotion checks; a disputing or inconclusive verdict is never refused.
fn answer_open_objections(
    state: &State,
    target: &Record,
    cited: &[RevisionRef],
) -> Result<(), Failure> {
    let cited: BTreeSet<Id> = cited.iter().map(|reference| reference.id).collect();
    let unanswered: Vec<_> =
        open_objections(state, target.header.case_id, &[target.header.id].into())?
            .into_iter()
            .filter(|objection| !cited.contains(&objection.objection_ref.id))
            .collect();
    let Some(first) = unanswered.first() else {
        return Ok(());
    };
    // The summary carries the objection's statement, so a reader limited to
    // summaries can follow it; `show --depth full` gives the whole record.
    let argv = summary_argv(first.objection_ref.id);
    let mut failure = gate(
        "/objection_refs",
        "A supporting review must answer each open objection on its subject: read it (show ID \
         --depth summary, or --depth full for the whole record), then cite it in objection_refs, \
         resolve or withdraw it, or submit a verdict that does not support.",
    );
    failure.error.actual = Some(json!({
        "open_objections": unanswered
            .iter()
            .map(|objection| json!({
                "objection_ref": objection.objection_ref,
                "subject_ref": objection.subject_ref,
                "severity": objection.severity,
            }))
            .collect::<Vec<_>>(),
    }));
    Err(failure.with_argv(argv))
}

fn critical_objections(
    state: &State,
    case: Id,
    subject: Id,
    refs: &[RevisionRef],
) -> Result<Vec<RevisionRef>, Failure> {
    let relevant: BTreeSet<_> = refs
        .iter()
        .map(|reference| reference.id)
        .chain([subject])
        .collect();
    Ok(open_objections(state, case, &relevant)?
        .into_iter()
        .filter(|objection| objection.severity == ObjectionSeverity::Critical)
        .map(|objection| objection.objection_ref)
        .collect())
}

/// Promotion never hides disagreement: name every open objection on the claim
/// or its basis, and every live rival explanation, in the receipt.
fn warn_open_challenges(
    ctx: &mut OperationContext<'_>,
    record: &Record,
    reads: &[RevisionRef],
) -> Result<(), Failure> {
    let id = record.header.id;
    let relevant: BTreeSet<_> = reads
        .iter()
        .map(|reference| reference.id)
        .chain([id])
        .collect();
    let mut warnings = Vec::new();
    for objection in open_objections(ctx.state(), record.header.case_id, &relevant)? {
        let severity = match objection.severity {
            ObjectionSeverity::Critical => "critical",
            ObjectionSeverity::Material => "material",
        };
        warnings.push(format!(
            "Conclusion {id} has open {severity} objection {} on {}.",
            objection.objection_ref.id, objection.subject_ref.id
        ));
    }
    for rival in causal_rivals(ctx.state(), record)? {
        warnings.push(format!(
            "Conclusion {id} has live rival explanation {}.",
            rival.id
        ));
    }
    for warning in warnings {
        ctx.warn(warning);
    }
    Ok(())
}

fn enforce_no_critical(
    state: &State,
    target: &Record,
    refs: &[RevisionRef],
) -> Result<(), Failure> {
    let critical = critical_objections(state, target.header.case_id, target.header.id, refs)?;
    if !critical.is_empty() {
        let mut failure = gate(
            "/review_ref",
            "Resolve relevant open critical objections before validating.",
        );
        failure.error.actual = Some(json!(critical));
        return Err(failure.with_argv(review_argv(target.header.id)));
    }
    Ok(())
}

/// Check reviewed exact dependencies and computed scoped sets at the caller's
/// verified snapshot. Lifecycle-only promotion leaves the review current.
pub fn validation_review_current(
    state: &State,
    target: &Record,
    review_id: Id,
    review: &ValidationReviewBody,
) -> Result<(), Failure> {
    let case = target.header.case_id;
    if review.kind != ReviewKind::Validation
        || review.status != ReviewStatus::Submitted
        || review.subject_ref.id != target.header.id
        || basis_digest(target)? != review.basis_digest
        || state
            .revision(review.subject_ref)
            .is_none_or(|prior| prior.header.case_id != case)
        || promotion_memberships(state, target)?
            != recorded_memberships(
                state,
                review_id,
                &review.memberships,
                &review.objection_refs,
            )?
    {
        return Err(gate(
            "/review_ref",
            "Obtain a current review against this claim and its scoped membership.",
        )
        .with_argv(vec![
            PROGRAM_NAME.into(),
            "show".into(),
            target.header.id.to_string(),
            "--case".into(),
            case.to_string(),
            "--depth".into(),
            "full".into(),
            "--format".into(),
            "json".into(),
        ])
        .with_schema("review.submit"));
    }
    let required = required_read_set(state, target)?;
    // A reviewed revision still covers its current revision when the shared
    // freshness predicate finds every change since benign, such as a Source
    // judgment that raises no concern or a measurement judgment that keeps or
    // raises effective validity. The review reads for its subject, so the
    // subject is the reader: a question answered with the subject (or with a
    // record resting on it) is unchanged to the review, as in the index.
    let covered = |revision: &RevisionRef| {
        review.read_set.iter().any(|read| {
            read == revision
                || (read.id == revision.id
                    && crate::freshness::benign_successor_for(state, case, *read, target)
                        .is_some_and(|current| current.reference() == *revision))
        })
    };
    if !required.iter().all(covered) {
        let mut failure = gate(
            "/read_set",
            "The reviewed dependency closure is stale or incomplete.",
        );
        failure.error.expected = Some(json!(required));
        return Err(failure);
    }
    for reference in &review.read_set {
        let examined = match crate::freshness::benign_successor_for(state, case, *reference, target)
        {
            Some(record) => record,
            None => current(state, case, *reference, "/read_set")?,
        };
        if inactive(examined) {
            return Err(gate(
                "/read_set",
                "A dependency examined by the reviewer is no longer eligible.",
            ));
        }
    }
    Ok(())
}

fn conclusion_validate(
    payload: ConclusionValidate,
    ctx: &mut OperationContext<'_>,
) -> Result<(), Failure> {
    let record = scoped(
        ctx,
        payload.conclusion_ref,
        Kind::Conclusion,
        "/conclusion_ref",
    )?;
    if !matches!(
        record.body["status"].as_str(),
        Some("review_ready" | "validated")
    ) {
        // bn-1ut7: an amend returns the conclusion to candidate; a review
        // of the amended claim still counts once review is requested.
        let id = record.header.id.to_string();
        let case = record.header.case_id.to_string();
        return Err(gate(
            "/conclusion_ref",
            format!(
                "Request review before validating a conclusion: {id} is a candidate (an amend makes it one again). Run {PROGRAM_NAME} conclusion request-review {id}, then validate again; a supporting review of the current claim still counts."
            ),
        )
        .with_argv(vec![
            PROGRAM_NAME.into(),
            "--case".into(),
            case,
            "conclusion".into(),
            "request-review".into(),
            id,
        ]));
    }
    let reads = ready(ctx.state(), record)?;
    crate::confidence::require_named_reasons(record, "/conclusion_ref")?;
    enforce_no_critical(ctx.state(), record, &reads)?;
    let record = record.clone();
    warn_open_challenges(ctx, &record, &reads)?;
    let record = &record;
    let review_ref = resolve(ctx, &payload.review_ref, &[Kind::Review], "/review_ref")?;
    let review = scoped(ctx, review_ref, Kind::Review, "/review_ref")?;
    let review_body: ValidationReviewBody = decode(&review.body).map_err(|_| {
        gate(
            "/review_ref",
            "A blindspot audit cannot supply a validation verdict.",
        )
    })?;
    if review_body.verdict != ValidationVerdict::Supports {
        return Err(gate(
            "/review_ref",
            "The validation review must support the scoped conclusion.",
        ));
    }
    validation_review_current(ctx.state(), record, review_ref.id, &review_body)?;
    // The reviewed revisions as they stand now: a benign successor the review
    // still covers is what the caller pins.
    let case = record.header.case_id;
    let earlier =
        (review.header.acceptance_sequence != ctx.acceptance_sequence()).then_some(review_ref);
    let expected = validate_preconditions(ctx.state(), record, &review_body, earlier);
    require_expected(ctx, &expected)?;
    let mut body = record.body.clone();
    let id = record.header.id;
    body["status"] = json!(ConclusionStatus::Validated);
    body["review_ref"] = json!(review_ref);
    body["reviewed_basis"] = json!(review_body.basis_digest);
    let (mut body, policy) = apply_pack_policy(ctx, Gate::ConclusionValidate, record, body)?;
    if let Some(guardrail) =
        crate::guardrails::enforce(ctx, GuardedOperation::ConclusionValidate, record)?
    {
        body["gate_policy"]["guardrail"] = crate::guardrails::encode(&guardrail)?;
    }
    ctx.update(payload.conclusion_ref, body)?;
    let actor = ctx.actor().clone();
    ctx.check_final(move |state| {
        policy.recheck(state, &actor, id)?;
        let final_record = state.current(id).ok_or_else(integrity)?;
        if final_record.body["status"] != "validated"
            || final_record.body["review_ref"] != json!(review_ref)
        {
            return Err(gate(
                "/conclusion_ref",
                "The final transaction changes the newly validated disposition.",
            ));
        }
        current(state, case, review_ref, "/review_ref")?;
        validation_review_current(state, final_record, review_ref.id, &review_body)?;
        let reads = ready(state, final_record)?;
        enforce_no_critical(state, final_record, &reads)
    });
    Ok(())
}

fn conclusion_disposition(
    payload: ConclusionDisposition,
    ctx: &mut OperationContext<'_>,
) -> Result<(), Failure> {
    let record = scoped(
        ctx,
        payload.conclusion_ref,
        Kind::Conclusion,
        "/conclusion_ref",
    )?;
    if inactive(record) {
        // Name the status and, for a superseded one, its successor, so the
        // refusal says where the answer went (bn-3o68).
        let status = record.body["status"].as_str().unwrap_or("inactive");
        let successor = record.body["successor_ref"]["id"]
            .as_str()
            .map(|id| format!(" by {id}"))
            .unwrap_or_default();
        return Err(gate(
            "/conclusion_ref",
            format!(
                "Conclusion {} is already {status}{successor}; only an active conclusion can be superseded or retracted.",
                payload.conclusion_ref.id
            ),
        ));
    }
    let evidence = refs(ctx, &payload.evidence_refs, EVIDENCE, "/evidence_refs")?;
    for reference in &evidence {
        current(
            ctx.state(),
            record.header.case_id,
            *reference,
            "/evidence_refs",
        )?;
    }
    let successor = payload
        .successor_ref
        .as_ref()
        .map(|entry| resolve(ctx, entry, &[Kind::Conclusion], "/successor_ref"))
        .transpose()?;
    if (payload.status == ConclusionStatus::Superseded) != successor.is_some() {
        return Err(invalid(
            "/successor_ref",
            "Provide a different conclusion only when superseding.",
        ));
    }
    if let Some(successor) = successor {
        if successor.id == payload.conclusion_ref.id {
            return Err(gate(
                "/successor_ref",
                "A conclusion cannot supersede itself: name the later conclusion that replaces it.",
            ));
        }
        let later = current(
            ctx.state(),
            record.header.case_id,
            successor,
            "/successor_ref",
        )?;
        if inactive(later) {
            let status = later.body["status"].as_str().unwrap_or("inactive");
            return Err(gate(
                "/successor_ref",
                format!(
                    "Successor {} is {status}; the successor must be an active conclusion.",
                    successor.id
                ),
            ));
        }
    }
    let mut body = record.body.clone();
    body["status"] = json!(payload.status);
    body["change_reason"] = json!(payload.reason);
    body["disposition_evidence_refs"] = json!(evidence);
    body["successor_ref"] = json!(successor);
    ctx.update(payload.conclusion_ref, body)?;
    Ok(())
}

fn objection_raise(payload: ObjectionRaise, ctx: &mut OperationContext<'_>) -> Result<(), Failure> {
    let subject_ref = resolve(
        ctx,
        &payload.subject_ref,
        OBJECTION_SUBJECTS,
        "/subject_ref",
    )?;
    let case = ctx.case_id().ok_or_else(integrity)?;
    current(ctx.state(), case, subject_ref, "/subject_ref")?;
    let review_ref = payload
        .review_ref
        .as_ref()
        .map(|entry| resolve(ctx, entry, &[Kind::Review], "/review_ref"))
        .transpose()?;
    if let Some(review_ref) = review_ref {
        let review = current(ctx.state(), case, review_ref, "/review_ref")?;
        if review.body["subject_ref"] != json!(subject_ref) {
            return Err(gate(
                "/review_ref",
                "The originating review must address the exact disputed revision.",
            ));
        }
    }
    let evidence_refs = match payload.evidence_refs {
        Knowledge::Unknown => Knowledge::Unknown,
        Knowledge::Known(evidence) => {
            Knowledge::Known(refs(ctx, &evidence, EVIDENCE, "/evidence_refs")?)
        }
    };
    // A material objection must say what would settle it (bn-1te0): a probe
    // call without the flag must not commit a real objection.
    if payload.severity == ObjectionSeverity::Material && payload.would_settle.is_none() {
        return Err(invalid(
            "/would_settle",
            "A material objection must name what would settle it: add --would-settle TEXT, the evidence or check that could still be obtained. A limit that nothing available can settle belongs on the answer as a caveat (conclusion amend --caveat TEXT), not as an objection. Nothing was written.",
        ));
    }
    let body = ObjectionBody {
        subject_ref,
        statement: payload.statement,
        scope: payload.scope,
        severity: payload.severity,
        status: ObjectionStatus::Open,
        review_ref,
        evidence_refs,
        resolution_reason: None,
        resolution_evidence_refs: Vec::new(),
        resolution_review_ref: None,
        would_settle: payload.would_settle,
    };
    let unsettled = body.would_settle.is_none();
    let origins = match &body.evidence_refs {
        Knowledge::Known(evidence) => {
            crate::source_origins::source_origins(ctx.state(), case, evidence)
        }
        Knowledge::Unknown => Default::default(),
    };
    let cited_evidence = match &body.evidence_refs {
        Knowledge::Known(evidence) => evidence.clone(),
        Knowledge::Unknown => Vec::new(),
    };
    let created = ctx.create(Kind::Objection, encode(body)?)?;
    let id = created.id;
    crate::observation_revision::warn_evidence(ctx, &format!("objection {id}"), &cited_evidence);
    // Optional but prompted (bn-2r83): not a refusal.
    if unsettled {
        ctx.warn(format!(
            "{id} names nothing that would settle it. Name the evidence or check that would, with --would-settle TEXT; a limit that nothing available can settle belongs on the answer as a caveat (conclusion amend --caveat TEXT), not as an objection."
        ));
    }
    // The cited sources beside the others, at the point of objecting
    // (bn-3rck): not a refusal.
    if let Some(warning) = crate::source_origins::objection_warning(id, &origins, !unsettled) {
        ctx.warn(warning);
    }
    Ok(())
}

/// A supporting review resolves an objection it answered, in the same
/// operation (ADR 0030): the review is the resolution's basis, and the
/// evidence it examined is the resolution's evidence. The objection keeps its
/// statement, scope, severity and evidence.
fn resolve_answered(
    ctx: &mut OperationContext<'_>,
    objection: RevisionRef,
    review: RevisionRef,
    reason: &str,
    evidence: &[RevisionRef],
) -> Result<(), Failure> {
    let record = ctx.exact(objection).ok_or_else(integrity)?;
    let mut body: ObjectionBody = decode(&record.body)?;
    if body.status != ObjectionStatus::Open {
        return Err(gate(
            "/objection_refs",
            "The objection is no longer open: leave objection_resolution out, or cite only open \
             objections.",
        ));
    }
    body.status = ObjectionStatus::Resolved;
    body.resolution_reason = Some(reason.to_owned());
    body.resolution_evidence_refs = evidence.to_vec();
    body.resolution_review_ref = Some(review);
    ctx.update(objection, encode(body)?)?;
    Ok(())
}

/// Objections a validation review cited and that are now resolved on that
/// very review (ADR 0030): the change to its open-objection set that the
/// review itself made.
fn resolved_by(state: &State, review: Id, cited: &[RevisionRef]) -> BTreeSet<Id> {
    cited
        .iter()
        .filter_map(|reference| state.current(reference.id))
        .filter(|objection| {
            objection.body["status"] == "resolved"
                && decode::<RevisionRef>(&objection.body["resolution_review_ref"])
                    .is_ok_and(|resolved| resolved.id == review)
        })
        .map(|objection| objection.header.id)
        .collect()
}

/// The scoped sets a validation review recorded, as they stand once the
/// objections it answered and resolved itself are left out (ADR 0030). The
/// promotion gate and the freshness index compare these with the sets now.
pub(crate) fn recorded_memberships(
    state: &State,
    review: Id,
    stored: &[MembershipBasis],
    cited: &[RevisionRef],
) -> Result<Vec<MembershipBasis>, Failure> {
    let resolved = resolved_by(state, review, cited);
    stored
        .iter()
        .map(|membership| {
            if membership.rule == MembershipRule::OpenObjections && !resolved.is_empty() {
                membership.without(&resolved)
            } else {
                Ok(membership.clone())
            }
        })
        .collect()
}

fn objection_change(
    payload: ObjectionChange,
    status: ObjectionStatus,
    ctx: &mut OperationContext<'_>,
) -> Result<(), Failure> {
    let record = scoped(
        ctx,
        payload.objection_ref,
        Kind::Objection,
        "/objection_ref",
    )?;
    let mut body: ObjectionBody = decode(&record.body)?;
    if body.status != ObjectionStatus::Open {
        return Err(gate("/objection_ref", "The objection is no longer open."));
    }
    // Withdrawing is the raiser's act (bn-7nnv, ADR 0030 addendum): another
    // actor would drop the challenge alone, with no review and no disclosure.
    if status == ObjectionStatus::Withdrawn && !record.header.created_by.same_identity(ctx.actor())
    {
        return Err(withdraw_by_other(
            record.header.id,
            &record.header.created_by,
            ctx.actor(),
            body.subject_ref.id,
        ));
    }
    let evidence = refs(ctx, &payload.evidence_refs, EVIDENCE, "/evidence_refs")?;
    for reference in &evidence {
        current(
            ctx.state(),
            record.header.case_id,
            *reference,
            "/evidence_refs",
        )?;
    }
    let review_ref = payload
        .review_ref
        .as_ref()
        .map(|entry| resolve(ctx, entry, &[Kind::Review], "/review_ref"))
        .transpose()?;
    // Resolving someone else's objection takes a supporting review that
    // answered it, recorded by another actor (bn-2e02, ADR 0030 addendum):
    // someone other than the actor settling it checked the answer.
    let raiser = &record.header.created_by;
    if status == ObjectionStatus::Resolved && !raiser.same_identity(ctx.actor()) {
        let shortfall = match review_ref {
            None => None,
            Some(reference) => Some(review_shortfall(
                ctx.state(),
                record.header.case_id,
                reference,
                record.header.id,
                ctx.actor(),
            )?),
        };
        if shortfall != Some(None) {
            return Err(resolve_by_other(
                record.header.id,
                raiser,
                ctx.actor(),
                body.subject_ref.id,
                review_ref
                    .map(|reference| reference.id)
                    .zip(shortfall.flatten()),
            ));
        }
    }
    // A review that answered the objection is a basis of its own (ADR 0030).
    if status == ObjectionStatus::Resolved && evidence.is_empty() && review_ref.is_none() {
        return Err(gate(
            "/evidence_refs",
            "Cite the evidence that resolves this objection, or the review that answered it \
             (review_ref), or withdraw it with a reason.",
        ));
    }
    if let Some(review_ref) = review_ref {
        let review = current(
            ctx.state(),
            record.header.case_id,
            review_ref,
            "/review_ref",
        )?;
        let reviewed: RevisionRef = decode(&review.body["subject_ref"])?;
        if reviewed.id != body.subject_ref.id {
            return Err(gate(
                "/review_ref",
                "Cite a review of the disputed subject.",
            ));
        }
    }
    // A new revision records the disposition; the statement, scope, severity
    // and evidence of the original objection are kept unchanged.
    body.status = status;
    body.resolution_reason = Some(payload.reason);
    body.resolution_evidence_refs = evidence;
    body.resolution_review_ref = review_ref;
    ctx.update(payload.objection_ref, encode(body)?)?;
    Ok(())
}

/// The honest route `next` lists for an objection someone else raised:
/// change the disputed record for it, then a review that answers it.
fn answer_route(objection: Id, subject: Id) -> String {
    let change = if subject.kind() == Kind::Conclusion {
        format!(
            "amend the answer for it ({PROGRAM_NAME} conclusion amend {subject} --add-caveat TEXT --reason TEXT, when it names a limit the answer should carry)"
        )
    } else {
        format!("change {subject} for it")
    };
    format!(
        "Instead, {change}, then record a review that answers it ({PROGRAM_NAME} review submit \
         {subject} --verdict supports --method TEXT --isolation ISOLATION --answers {objection}); \
         {PROGRAM_NAME} next lists the review routes open to you."
    )
}

/// The refusal of a withdrawal by anyone but the raiser, with the honest
/// route `next` lists.
fn withdraw_by_other(objection: Id, raiser: &Actor, actor: &Actor, subject: Id) -> Failure {
    gate(
        "/objection_ref",
        format!(
            "Only {raiser}, who raised {objection}, can withdraw it; this command runs as {actor}. \
             Withdrawing someone else's objection would overrule them alone. {}",
            answer_route(objection, subject)
        ),
    )
}

/// Why a cited review cannot settle someone else's objection for `actor`
/// (bn-2e02): it must be a supporting validation review that answered the
/// objection (cited it in `objection_refs`), recorded by another actor.
/// `None` when it can.
fn review_shortfall(
    state: &State,
    case: Id,
    reference: RevisionRef,
    objection: Id,
    actor: &Actor,
) -> Result<Option<String>, Failure> {
    let review = current(state, case, reference, "/review_ref")?;
    if review.body["verdict"] != "supports" {
        return Ok(Some("does not support".to_owned()));
    }
    let answered = review.body["objection_refs"]
        .as_array()
        .is_some_and(|cited| cited.iter().any(|entry| entry["id"] == json!(objection)));
    if !answered {
        return Ok(Some(format!("does not answer {objection}")));
    }
    if review.header.created_by.same_identity(actor) {
        return Ok(Some(format!("was recorded by {actor} too")));
    }
    Ok(None)
}

/// The refusal of a resolution by anyone but the raiser without a review that
/// lets them settle it, with what the cited review lacks and the honest route.
fn resolve_by_other(
    objection: Id,
    raiser: &Actor,
    actor: &Actor,
    subject: Id,
    cited: Option<(Id, String)>,
) -> Failure {
    let lacks = cited
        .map(|(review, why)| format!(" {review} {why}."))
        .unwrap_or_default();
    gate(
        if lacks.is_empty() {
            "/objection_ref"
        } else {
            "/review_ref"
        },
        format!(
            "Only {raiser}, who raised {objection}, can resolve it on evidence or any review; this \
             command runs as {actor}. Another actor resolves it only with --review, citing a \
             supporting review that answers it, recorded by someone other than {actor}.{lacks} \
             Settling someone else's objection alone would overrule them. {}",
            answer_route(objection, subject)
        ),
    )
}

/// Effective status against this exact State. Record lifecycle stays canonical;
/// freshness is a read-time judgment from [`FreshnessIndex`]. Builds an index
/// for the record's case; use [`effective_disposition_with`] to share one.
pub fn effective_disposition(state: &State, record: &Record) -> EffectiveDisposition {
    let index = FreshnessIndex::build(state, record.header.case_id);
    effective_disposition_with(state, &index, record)
}

/// Effective status using an index built for `state` and the record's case.
/// Open critical objections on the record, the subject it reviews or its
/// dependency closure dispute it. Otherwise the index decides whether it needs
/// review, and unsupported material assumptions in its closure make it
/// conditional.
pub fn effective_disposition_with(
    state: &State,
    index: &FreshnessIndex,
    record: &Record,
) -> EffectiveDisposition {
    fn compute(
        state: &State,
        index: &FreshnessIndex,
        record: &Record,
    ) -> Result<EffectiveDisposition, Failure> {
        let kind = record.header.id.kind();
        let case = record.header.case_id;
        let subject = record.header.id;
        let freshness = index.assess(state, record);
        if freshness.freshness == Freshness::Disputed
            || !critical_objections(state, case, subject, &[])?.is_empty()
        {
            return Ok(EffectiveDisposition::Disputed);
        }
        let stale = freshness.needs_review();
        if kind == Kind::Review {
            let reference: RevisionRef = decode(&record.body["subject_ref"])?;
            if !critical_objections(state, case, reference.id, &[])?.is_empty() {
                return Ok(EffectiveDisposition::Disputed);
            }
            return Ok(if stale {
                EffectiveDisposition::NeedsReview
            } else {
                EffectiveDisposition::Current
            });
        }
        if !matches!(
            kind,
            Kind::Conclusion | Kind::Assessment | Kind::Comparison | Kind::Decision
        ) || inactive(record)
        {
            return Ok(EffectiveDisposition::Current);
        }
        // The exact closure cannot be walked when a cited revision changed;
        // the index has already judged whether that change matters.
        let read_set = required_read_set(state, record).ok();
        if let Some(read_set) = &read_set
            && !critical_objections(state, case, subject, read_set)?.is_empty()
        {
            return Ok(EffectiveDisposition::Disputed);
        }
        // A challenge raised after promotion disputes the subject; it is not
        // just a stale review awaiting refresh, so it outranks needs_review.
        if (kind == Kind::Conclusion && record.body["status"] == "validated")
            || (kind == Kind::Decision
                && (record.body["status"] == "accepted" || record.body["lifecycle"] == "accepted"))
        {
            let review: RevisionRef = decode(&record.body["review_ref"])?;
            let review_record = state
                .revision(review)
                .filter(|review| review.header.case_id == case)
                .ok_or_else(integrity)?;
            let review: ValidationReviewBody = decode(&review_record.body)?;
            if raised_after_review(state, record, &review)? {
                return Ok(EffectiveDisposition::Disputed);
            }
        }
        if stale {
            return Ok(EffectiveDisposition::NeedsReview);
        }
        let assumptions: Vec<Id> = match read_set {
            Some(read_set) => read_set
                .iter()
                .filter(|reference| reference.id.kind() == Kind::Assumption)
                .map(|reference| reference.id)
                .collect(),
            None => {
                let scope = MembershipScope::Subject {
                    case_id: case,
                    subject_id: subject,
                };
                membership(state, MembershipRule::MaterialAssumptions, scope)?
                    .members
                    .iter()
                    .map(|member| member.id)
                    .collect()
            }
        };
        if assumptions.iter().any(|id| {
            state.current(*id).is_some_and(|assumption| {
                assumption.body["materiality"] == "material"
                    && assumption.body["status"] != "supported"
            })
        }) {
            return Ok(EffectiveDisposition::Conditional);
        }
        Ok(EffectiveDisposition::Current)
    }
    compute(state, index, record).unwrap_or(EffectiveDisposition::NeedsReview)
}

pub(crate) fn operations() -> Vec<OperationDescriptor> {
    let exact = |kind: Kind| json!({"id":format!("{}-000000000001", kind.prefix()), "revision":1});
    let claim = || {
        json!({
            "statement":"Queue depth rose during the observed interval.",
            "scope":"The recorded test interval.",
            "significance":"Check the queue on the next compatible run.",
            "support_refs":[exact(Kind::Observation)],
            "contradiction_refs":[],
            "caveats":["Only one interval was retained."],
        })
    };
    let context = || {
        json!({
            "saw_original_conclusion":{"state":"known","value":true},
            "gathered_new_evidence":{"state":"known","value":false},
            "method_or_source_changes":[],
            "activity":"Independent inspection of the retained trace sample.",
            "dependencies":"shared",
            "dependence_basis":"Both readings use the same retained trace.",
        })
    };

    macro_rules! op {
        ($name:literal, $purpose:literal, $when:literal, $effects:literal, $results:literal, $revision:literal, $repair:literal, [$($related:literal),*], $example:expr, $validate:expr, $handler:expr) => {
            OperationDescriptor::active(OperationInfo {
                name:$name, stage:"review", summary:$purpose, when_to_use:$when,
                lifecycle:"Existing case and any required current subjects.", effects:$effects,
                returns:$results, revision_rule:$revision,
                idempotency:"Reuse the actor and command ID only for an identical request.",
                repair:$repair, related:&[$($related),*],
            }, $example, $validate, $handler)
        };
    }

    vec![
        op!(
            "conclusion.create",
            "Record a bounded candidate claim.",
            "Synthesize a scoped interpretation and preserve rival evidence.",
            "Create an attributed candidate conclusion.",
            "Conclusion ID and revision 1.",
            "Pin exact support, contradictions, and named causal factors.",
            "Choose a concrete scope, significance, and evidence links.",
            ["conclusion.request_review"],
            claim(),
            shape_conclusion,
            conclusion_create
        ),
        op!(
            "conclusion.amend",
            "Revise a bounded claim.",
            "The claim, scope, caveats, or evidence basis has changed.",
            "Append a revised candidate and preserve history.",
            "Updated Conclusion revision.",
            "Supply the current exact conclusion.",
            "Read the current conclusion before changing its basis.",
            ["conclusion.request_review"],
            json!({"conclusion_ref":exact(Kind::Conclusion),"replacement":claim(),"reason":"Narrow the claim to the retained interval."}),
            |payload: &ConclusionAmend| {
                text(&payload.reason, "/reason")?;
                shape_conclusion(&payload.replacement)
            },
            conclusion_amend
        ),
        op!(
            "conclusion.request_review",
            "Move a qualified candidate into review.",
            "The claim has direct verified support, scope, caveats and any required causal toggle.",
            "Append the review-ready lifecycle revision.",
            "Updated Conclusion revision.",
            "Declare the complete exact read-set as preconditions, including the candidate.",
            "Resolve blockers and inspect the current required revisions.",
            ["review.submit"],
            json!({"conclusion_ref":exact(Kind::Conclusion)}),
            |_: &ConclusionReview| Ok(()),
            conclusion_request_review
        ),
        op!(
            "review.submit",
            "Record an attributed validation review or bounded blindspot audit.",
            "A reviewer examined the precise basis of a claim or checked a defined scope.",
            "Record verdict, context, dependence, exact materials and membership sets.",
            "Review ID and revision 1.",
            "Validation: supply the exact subject, its review_basis.basis_digest, and a read_set holding review_basis.read_set plus every record cited in materials_examined and objection_refs.",
            "Read review_basis with review packet ID (or show ID --depth full for a Conclusion or Decision), then record review context and limitations.",
            ["conclusion.validate", "objection.raise"],
            json!({
                "kind":"validation","subject_ref":exact(Kind::Conclusion),
                "basis_digest": format!("sha256:{}", "1".repeat(64)),
                "read_set":[exact(Kind::Observation)],"method":"Compare measurements against the retained trace.",
                "materials_examined":[exact(Kind::Observation)],"shared_dependencies":[],"objection_refs":[],
                "verdict":"supports","caveats":["Scope covers one retained interval."],
                "context_isolation":"fresh_context_unblinded","context":context()
            }),
            review_shape,
            review_submit
        ),
        op!(
            "conclusion.validate",
            "Validate a scoped reviewed conclusion.",
            "A current supportive review covers the exact evidence and there are no relevant critical objections.",
            "Append a validated lifecycle revision with the accepted review basis.",
            "Updated Conclusion revision.",
            "Supply the exact reviewed dependency closure, conclusion, and prior review as preconditions.",
            "Refresh any stale evidence or reviews and resolve critical objections.",
            ["conclusion.disposition"],
            json!({"conclusion_ref":exact(Kind::Conclusion),"review_ref": exact(Kind::Review)}),
            |_: &ConclusionValidate| Ok(()),
            conclusion_validate
        ),
        op!(
            "conclusion.disposition",
            "Reject, retract, or supersede a scoped conclusion.",
            "Changed evidence or a successor requires a reasoned disposition.",
            "Append the disposition, rationale, and supporting links.",
            "Updated Conclusion revision.",
            "Supply the exact current conclusion and exact evidence.",
            "Provide a rationale and an active successor when superseding.",
            ["conclusion.create"],
            json!({"conclusion_ref":exact(Kind::Conclusion),"status":"retracted","reason":"The relevant bytes were withdrawn.","evidence_refs":[]}),
            |payload: &ConclusionDisposition| {
                text(&payload.reason, "/reason")?;
                if !matches!(
                    payload.status,
                    ConclusionStatus::Rejected
                        | ConclusionStatus::Retracted
                        | ConclusionStatus::Superseded
                ) {
                    return Err(invalid(
                        "/status",
                        "Use rejected, retracted, or superseded.",
                    ));
                }
                Ok(())
            },
            conclusion_disposition
        ),
        op!(
            "objection.raise",
            "Open an attributed challenge to a specific revision.",
            "A material or critical disagreement warrants tracking.",
            "Create a challenge with exact subject and optional originating review.",
            "Objection ID and revision 1.",
            "Supply the current subject and explicit evidence status.",
            "Read the current subject before recording its scope and objection.",
            ["objection.resolve"],
            json!({"subject_ref": exact(Kind::Conclusion),"statement":"The traces may exclude the baseline.","scope":"Completeness of the retained interval.","severity":"critical","evidence_refs":{"state":"unknown"}}),
            |payload: &ObjectionRaise| {
                text(&payload.statement, "/statement")?;
                text(&payload.scope, "/scope")?;
                match &payload.would_settle {
                    Some(settle) => text(settle, "/would_settle"),
                    None => Ok(()),
                }
            },
            objection_raise
        ),
        op!(
            "objection.resolve",
            "Record an evidence-backed resolution to a challenge.",
            "New evidence addresses the stated challenge.",
            "Append a resolution and preserve the original challenge.",
            "Updated Objection revision.",
            "Supply the exact objection and its supporting evidence; for an objection another \
             actor raised, a supporting review by someone else that answers it.",
            "Cite evidence and explain how it addresses the objection.",
            ["review.submit"],
            json!({"objection_ref": exact(Kind::Objection),"reason":"The baseline trace was independently recovered.","evidence_refs":[exact(Kind::Observation)]}),
            |payload: &ObjectionChange| text(&payload.reason, "/reason"),
            |payload, ctx| objection_change(payload, ObjectionStatus::Resolved, ctx)
        ),
        op!(
            "objection.withdraw",
            "Withdraw a challenge you raised, with an attributed reason.",
            "The challenge should cease to block review.",
            "Append a withdrawal and preserve the original challenge.",
            "Updated Objection revision.",
            "Supply the exact open objection, as the actor who raised it.",
            "Explain why the original challenge is withdrawn.",
            ["review.submit"],
            json!({"objection_ref": exact(Kind::Objection),"reason":"The objection was based on an unrelated scope.","evidence_refs":[]}),
            |payload: &ObjectionChange| text(&payload.reason, "/reason"),
            |payload, ctx| objection_change(payload, ObjectionStatus::Withdrawn, ctx)
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::standard_catalog,
        command::Command,
        header::SystemClock,
        identity::{IdSource, SystemIdSource},
        state::{Acceptance, AcceptedTransaction, validate_and_apply},
        wire::RecordChange,
    };

    struct Scenario {
        state: State,
        case: Option<Id>,
    }

    impl Scenario {
        fn new() -> Self {
            let mut scenario = Self {
                state: State::default(),
                case: None,
            };
            let case = scenario.one(
                "case.create",
                json!({"title":"Bounded trace study", "mode":"record"}),
            );
            scenario.case = Some(case.id);
            scenario
        }

        fn transact(
            &mut self,
            actor: &str,
            ops: Vec<Value>,
            preconditions: &[RevisionRef],
        ) -> Result<AcceptedTransaction, Failure> {
            let sequence = self.state.sequence() + 1;
            let command: Command = serde_json::from_value(json!({
                "schema_version":"inv.command.v0-alpha","case_id":self.case,"actor":actor,
                "command_id":format!("review-{sequence}"),"preconditions":preconditions,"operations":ops,
            })).unwrap();
            let receipt = validate_and_apply(
                &self.state,
                &command,
                &standard_catalog(),
                Acceptance {
                    sequence,
                    clock: &mut SystemClock,
                    ids: &mut SystemIdSource,
                },
            )?;
            self.state.apply(&receipt)?;
            Ok(receipt)
        }

        fn one(&mut self, name: &str, payload: Value) -> RevisionRef {
            self.transact(
                "agent:investigator",
                vec![json!({"op":name,"payload":payload})],
                &[],
            )
            .unwrap()
            .records[0]
                .reference()
        }

        fn image(&mut self, kind: Kind, body: Value, replaces: Option<RevisionRef>) -> RevisionRef {
            let case_id = self.case.unwrap();
            let sequence = self.state.sequence() + 1;
            let mut header = self
                .state
                .current(replaces.map_or(case_id, |reference| reference.id))
                .unwrap()
                .header
                .clone();
            header.acceptance_sequence = sequence;
            if replaces.is_some() {
                header.history.push(header.revision);
                header.revision.0 += 1;
            } else {
                header.id = SystemIdSource.next_id(kind).unwrap();
            }
            let record = Record { header, body };
            let reference = record.reference();
            let change = RecordChange {
                client_ref: None,
                id: reference.id,
                revision: reference.revision,
            };
            let (created, updated) = if replaces.is_some() {
                (vec![], vec![change])
            } else {
                (vec![change], vec![])
            };
            self.state
                .apply(&AcceptedTransaction {
                    case_id,
                    sequence,
                    records: vec![record],
                    created,
                    updated,
                    warnings: vec![],
                })
                .unwrap();
            reference
        }

        fn observation(
            &mut self,
            decimal: &str,
            run: Option<RevisionRef>,
            interventional: bool,
        ) -> RevisionRef {
            let source = self.image(Kind::Source, json!({"access":"local_only"}), None);
            let hash = format!("sha256:{}", "1".repeat(64));
            let artifact = self.image(Kind::Artifact, json!({
                "digest":hash,"size_bytes":64,"format":"text/plain","source":source,
                "transforms":[],"availability":"retained","integrity":"verified","sensitivity":"internal"
            }), None);
            self.image(Kind::Observation, json!({
                "value":{"kind":"measurement","value":decimal,"unit":"failures"},
                "basis":{"kind":"source","artifact_ref":artifact,
                    "selector":{"schema_version":"inv.selector.v1","artifact_digest":hash,"selector":{"type":"whole"},"validation":"verified"},
                    "text_quote":{"state":"not_applicable"}},
                "extraction_method":"Count failures per 100 fixed attempts",
                "validity":"valid","quality":[],"limitations":[],
                "evidence_kind":if interventional {"interventional"} else {"observational"},
                "variables_changed":if interventional {vec!["queue-scheduler"]} else {vec![]},
                "status":"active","run_ref":run,
            }), None)
        }

        fn conclusion(&mut self, observation: Option<RevisionRef>) -> RevisionRef {
            self.one("conclusion.create", claim(observation))
        }

        fn get(&self, reference: RevisionRef) -> &Record {
            self.state.revision(reference).unwrap()
        }

        fn prepare(&mut self, candidate: RevisionRef) -> RevisionRef {
            let mut reads = required_read_set(&self.state, self.get(candidate)).unwrap();
            reads.push(candidate);
            self.transact("agent:investigator", vec![json!({"op":"conclusion.request_review","payload":{"conclusion_ref":candidate}})], &reads).unwrap().records[0].reference()
        }

        fn validation(&mut self, ready: RevisionRef) -> RevisionRef {
            let basis = basis_digest(self.get(ready)).unwrap();
            let reads = required_read_set(&self.state, self.get(ready)).unwrap();
            self.transact("agent:reviewer", vec![json!({"op":"review.submit","payload":{
                "kind":"validation","subject_ref":ready,"basis_digest":basis,"read_set":reads,
                "method":"Inspect measurements and their retained sources.","materials_examined":reads.iter().filter(|reference| reference.id.kind() == Kind::Observation).collect::<Vec<_>>(),
                "shared_dependencies":[],"objection_refs":[],"verdict":"supports","caveats":["One synthetic trial."],
                "context_isolation":"fresh_context_unblinded","context":review_context(),
            }})], &[]).unwrap().records[0].reference()
        }

        fn promotion(&self, ready: RevisionRef, review: RevisionRef) -> (Value, Vec<RevisionRef>) {
            let mut reads = required_read_set(&self.state, self.get(ready)).unwrap();
            reads.extend([ready, review]);
            (
                json!({"op":"conclusion.validate","payload":{"conclusion_ref":ready,"review_ref":review}}),
                reads,
            )
        }
    }

    fn review_context() -> Value {
        json!({
            "saw_original_conclusion":{"state":"known","value":true},
            "gathered_new_evidence":{"state":"known","value":false},
            "method_or_source_changes":[],"activity":"Witnessed review of staged measurements.",
            "dependencies":"shared","dependence_basis":"Same recorded data.",
        })
    }

    fn claim(observation: Option<RevisionRef>) -> Value {
        json!({
            "statement":"The recorded interval had failed requests.",
            "scope":"A fixed synthetic workload and stable build.",
            "significance":"Determine whether to investigate further.",
            "support_refs":observation.into_iter().collect::<Vec<_>>(),
            "contradiction_refs":[],"caveats":["No evidence from the deployed environment."],
        })
    }

    #[test]
    fn ready_gate_names_missing_support_and_expected_read_set() {
        let mut s = Scenario::new();
        let empty = s.conclusion(None);
        let request =
            |id| json!({"op":"conclusion.request_review","payload":{"conclusion_ref":id}});
        let missing = s
            .transact("agent:investigator", vec![request(empty)], &[])
            .unwrap_err();
        assert_eq!(missing.error.actual, Some(json!(["direct_support"])));

        let observation = s.observation("3", None, false);
        let candidate = s.conclusion(Some(observation));
        let missing = s
            .transact("agent:investigator", vec![request(candidate)], &[candidate])
            .unwrap_err();
        let expected = missing.error.expected.unwrap();
        assert_eq!(expected.as_array().unwrap().len(), 4);
        assert!(expected.as_array().unwrap().contains(&json!(observation)));
    }

    /// A corrected Observation carries `corrects` and `revision_reason`
    /// beside its typed body, and a traced or assessed one `claim_origin` and
    /// `measurement_assessment`: none of them stops it qualifying direct
    /// support, directly or through a supportive assessment (bn-eaz1).
    #[test]
    fn a_corrected_traced_observation_qualifies_as_direct_support() {
        let mut s = Scenario::new();
        let observation = s.observation("3", None, false);
        let mut body = s.get(observation).body.clone();
        body["value"]["value"] = json!("4");
        body["revision_reason"] = json!("Recounted the failures.");
        body["corrects"] = json!(observation);
        body[crate::origin_ops::CLAIM_ORIGIN_KEY] = json!({"traces":[],"dependence":[]});
        let corrected = s.image(Kind::Observation, body, Some(observation));
        let candidate = s.conclusion(Some(corrected));
        let ready = s.prepare(candidate);
        let review = s.validation(ready);
        let (promote, preconditions) = s.promotion(ready, review);
        let accepted = s
            .transact("agent:investigator", vec![promote], &preconditions)
            .unwrap();
        assert_eq!(accepted.records[0].body["status"], "validated");
    }

    #[test]
    fn lifecycle_only_validation_stays_current_and_retraction_invalidates_it() {
        let mut s = Scenario::new();
        let observation = s.observation("3", None, false);
        let candidate = s.conclusion(Some(observation));
        let ready = s.prepare(candidate);
        let review = s.validation(ready);
        let (promote, preconditions) = s.promotion(ready, review);
        let accepted = s
            .transact("agent:investigator", vec![promote], &preconditions)
            .unwrap();
        let confirmed = &accepted.records[0];
        assert_eq!(
            basis_digest(confirmed).unwrap(),
            basis_digest(s.get(ready)).unwrap()
        );
        assert_eq!(
            effective_disposition(&s.state, confirmed),
            EffectiveDisposition::Current
        );
        assert_eq!(
            effective_disposition(&s.state, s.get(review)),
            EffectiveDisposition::Current
        );
        s.one(
            "question.create",
            json!({"importance":"normal","wording":"Unrelated question?"}),
        );
        assert_eq!(
            effective_disposition(&s.state, confirmed),
            EffectiveDisposition::Current
        );
        let mut body = s.get(observation).body.clone();
        body["status"] = json!("retracted");
        s.image(Kind::Observation, body, Some(observation));
        assert_eq!(confirmed.body["status"], "validated");
        assert_eq!(
            effective_disposition(&s.state, confirmed),
            EffectiveDisposition::NeedsReview
        );
    }

    #[test]
    fn validation_checks_open_critical_objections_and_final_atomic_state() {
        let mut s = Scenario::new();
        let observation = s.observation("3", None, false);
        let candidate = s.conclusion(Some(observation));
        let ready = s.prepare(candidate);
        let review = s.validation(ready);
        let (promote, preconditions) = s.promotion(ready, review);
        let raise = |subject_ref| {
            json!({
                "subject_ref":subject_ref,"statement":"Comparable conditions are uncertain.","scope":"Build comparability.",
                "severity":"critical","evidence_refs":{"state":"unknown"},
            })
        };
        let new_revision = RevisionRef {
            revision: ready.revision + 1,
            ..ready
        };
        let assume = json!({"op":"objection.raise","payload":raise(new_revision)});
        let sequence = s.state.sequence();
        assert!(
            s.transact(
                "agent:investigator",
                vec![promote.clone(), assume],
                &preconditions
            )
            .is_err()
        );
        assert_eq!(s.state.sequence(), sequence);
        assert!(s.state.revision(new_revision).is_none());
        let object = s.one("objection.raise", raise(ready));
        assert_eq!(
            effective_disposition(&s.state, s.get(ready)),
            EffectiveDisposition::Disputed
        );
        let err = s
            .transact("agent:investigator", vec![promote], &preconditions)
            .unwrap_err();
        assert!(err.error.message.contains("critical"));
        s.one("objection.withdraw", json!({"objection_ref":object,"reason":"This concern applies to a different trial.","evidence_refs":[]}));
        assert_eq!(s.get(object).body["status"], "open");
    }

    #[test]
    fn old_claim_and_blindspot_cannot_supply_a_validation_review() {
        let mut s = Scenario::new();
        let event = s.observation("4", None, false);
        let candidate = s.conclusion(Some(event));
        let ready = s.prepare(candidate);
        let old_review = s.validation(ready);
        let blind = s.one("review.submit", json!({
            "kind":"blindspot","subject_ref":ready,"audited_snapshot":{"sequence":1,"head_hash":format!("sha256:{}","2".repeat(64))},
            "read_set":[],"method":"Checklist","scope_examined":"Declared workload","checks_considered":["Scope"],
            "gaps":[],"no_gap_reason":"The declared scope is present.","evidence_refs":[],"assumption_refs":[],
            "limitations":["Only checked scope."],"verdict":"no_gap_identified_within_scope","context_isolation":"same_session_self_review",
            "context":review_context(),
        }));
        let (promote, expected) = s.promotion(ready, blind);
        assert!(
            s.transact("agent:investigator", vec![promote], &expected)
                .unwrap_err()
                .error
                .message
                .contains("blindspot")
        );
        let mut replacement = claim(Some(event));
        replacement["statement"] = json!("A changed and narrower claim.");
        let revised = s.one("conclusion.amend", json!({"conclusion_ref":ready,"replacement":replacement,"reason":"Revise after review."}));
        let revised = s.prepare(revised);
        let (promote, expected) = s.promotion(revised, old_review);
        assert!(
            s.transact("agent:investigator", vec![promote], &expected)
                .is_err()
        );
    }

    #[test]
    fn causal_toggles_require_compatible_attempts_and_a_reversal() {
        let mut s = Scenario::new();
        let question = s.one(
            "question.create",
            json!({"importance":"normal","wording":"What causes the failures?"}),
        );
        let hypothesis = s.one("hypothesis.create", json!({
            "question_ref":question,"statement":"A scheduler setting contributes.","possible_falsifiers":[],
            "rival_refs":[],"assumption_refs":[]
        }));
        let mut run = |status: &str, build: &str, intervention: bool| {
            s.one("run.record", json!({
            "intent":{"kind":"exploration","intent":"Observe failure count"},"producer":"agent:test","environment":build,
            "artifact_refs":[],"execution_status":status,"evidence_completeness":"complete",
            "evidence_kind":if intervention {"interventional"} else {"observational"},
            "variables_changed":if intervention {vec!["queue-scheduler"]} else {vec![]},
        }))
        };
        let baseline = run("completed", "sha256:build1 stable workload", false);
        let treatment = run("completed", "sha256:build1 stable workload", true);
        let different = run("completed", "sha256:build2 stable workload", true);
        let invalid = run("failed", "sha256:build1 stable workload", true);
        let reversal = run("completed", "sha256:build1 stable workload", true);
        let baseline = s.observation("4", Some(baseline), false);
        let treatment = s.observation("0", Some(treatment), true);
        let different = s.observation("4", Some(different), true);
        let invalid = s.observation("4", Some(invalid), true);
        let reversal = s.observation("4", Some(reversal), true);
        let mut draft = claim(Some(baseline));
        draft["causal_factors"] = json!([{"hypothesis_ref":hypothesis,"role":"contributor"}]);
        let candidate = s.one("conclusion.create", draft.clone());
        assert!(ready(&s.state, s.get(candidate)).is_err());
        for wrong in [different, invalid] {
            draft["causal_test"] = json!({
                "factor_ref":hypothesis,"variable":"queue-scheduler","baseline":baseline,"treatment":treatment,"reversal":wrong,
                "failure_boundary":{"operator":"greater_than","value":"0","unit":"failures"},
            });
            let candidate = s.one("conclusion.create", draft.clone());
            assert!(ready(&s.state, s.get(candidate)).is_err());
        }
        draft["causal_test"]["reversal"] = json!(reversal);
        let rival = s.one(
            "hypothesis.create",
            json!({
                "question_ref":question,"statement":"Thermal throttling accounts for the failures.",
                "possible_falsifiers":[],"rival_refs":[hypothesis],"assumption_refs":[]
            }),
        );
        let unqualified = s.one("conclusion.create", draft.clone());
        let missing = ready(&s.state, s.get(unqualified)).unwrap_err();
        assert_eq!(missing.error.expected, Some(json!([rival])));
        // A rival the conclusion rules out is exposed too (ADR 0029, item 7).
        let mut ruling = draft.clone();
        ruling["ruled_out_refs"] = json!([rival]);
        let ruled = s.one("conclusion.create", ruling);
        assert!(
            ready(&s.state, s.get(ruled)).is_ok(),
            "a ruled-out rival is an addressed rival"
        );
        draft["contradiction_refs"] = json!([rival]);
        let candidate = s.one("conclusion.create", draft);
        let ready = s.prepare(candidate);
        let review = s.validation(ready);
        let (promote, expected) = s.promotion(ready, review);
        let accepted = s
            .transact("agent:investigator", vec![promote], &expected)
            .unwrap();
        assert_eq!(accepted.records[0].body["status"], "validated");
    }

    /// bn-39v3 (ADR 0029 addendum): `kept_open` pins a hypothesis of the case
    /// at its exact revision with a nonblank reason, once, and never one the
    /// conclusion confirms or rules out; a conclusion without it stores none.
    #[test]
    fn a_conclusion_keeps_a_rival_open_with_a_reason() {
        let mut s = Scenario::new();
        let question = s.one(
            "question.create",
            json!({"importance":"normal","wording":"What held the connection?"}),
        );
        let hypothesis = |s: &mut Scenario, statement: &str| {
            s.one(
                "hypothesis.create",
                json!({"question_ref":question,"statement":statement,
                    "possible_falsifiers":[],"rival_refs":[],"assumption_refs":[]}),
            )
        };
        let held = hypothesis(&mut s, "The callback wait held the only connection.");
        let slow = hypothesis(&mut s, "A slow callback server held it.");
        let observation = s.observation("1", None, false);
        let plain = s.conclusion(Some(observation));
        assert!(s.get(plain).body.get("kept_open").is_none());

        let mut draft = claim(Some(observation));
        draft["confirmed_refs"] = json!([held]);
        draft["kept_open"] =
            json!([{"hypothesis_ref":slow,"reason":"Nothing here tests the server."}]);
        let kept = s.one("conclusion.create", draft.clone());
        assert_eq!(
            s.get(kept).body["kept_open"],
            json!([{"hypothesis_ref":slow,"reason":"Nothing here tests the server."}])
        );

        let refused = |s: &mut Scenario, draft: Value| {
            s.transact(
                "agent:investigator",
                vec![json!({"op":"conclusion.create","payload":draft})],
                &[],
            )
            .unwrap_err()
        };
        let path = |failure: Failure| {
            assert_eq!(failure.error.code, ErrorCode::InvalidInput);
            failure.error.path.unwrap_or_default()
        };
        let mut both = draft.clone();
        both["kept_open"] = json!([{"hypothesis_ref":held,"reason":"Open."}]);
        assert_eq!(
            path(refused(&mut s, both)),
            "/operations/0/payload/kept_open/0/hypothesis_ref"
        );
        let mut ruled = draft.clone();
        ruled["ruled_out_refs"] = json!([slow]);
        assert_eq!(
            path(refused(&mut s, ruled)),
            "/operations/0/payload/kept_open/0/hypothesis_ref"
        );
        let mut twice = draft.clone();
        twice["kept_open"] = json!([
            {"hypothesis_ref":slow,"reason":"Open."},
            {"hypothesis_ref":slow,"reason":"Still open."}
        ]);
        assert_eq!(
            path(refused(&mut s, twice)),
            "/operations/0/payload/kept_open/1/hypothesis_ref"
        );
        let mut wrong_kind = draft.clone();
        wrong_kind["kept_open"] = json!([{"hypothesis_ref":observation,"reason":"Open."}]);
        assert_eq!(
            path(refused(&mut s, wrong_kind)),
            "/operations/0/payload/kept_open/0/hypothesis_ref"
        );
        let mut blank = draft;
        blank["kept_open"] = json!([{"hypothesis_ref":slow,"reason":"  "}]);
        assert_eq!(
            path(refused(&mut s, blank)),
            "/operations/0/payload/kept_open/0/reason"
        );
    }

    /// ADR 0029: `confirmed_refs` and `ruled_out_refs` pin hypotheses of the
    /// case at exact revisions and never name one on both sides;
    /// `would_change` follows the caveat rule; a conclusion that names none
    /// stores none of the three.
    #[test]
    fn conclusion_relations_pin_hypotheses_and_refuse_one_on_both_sides() {
        let mut s = Scenario::new();
        let question = s.one(
            "question.create",
            json!({"importance":"normal","wording":"What held the connection?"}),
        );
        let hypothesis = |s: &mut Scenario, statement: &str| {
            s.one(
                "hypothesis.create",
                json!({"question_ref":question,"statement":statement,
                    "possible_falsifiers":[],"rival_refs":[],"assumption_refs":[]}),
            )
        };
        let held = hypothesis(&mut s, "The callback wait held the only connection.");
        let leak = hypothesis(&mut s, "A leak elsewhere exhausted the pool.");
        let observation = s.observation("1", None, false);

        let plain = s.conclusion(Some(observation));
        for field in ["confirmed_refs", "ruled_out_refs", "would_change"] {
            assert!(
                s.get(plain).body.get(field).is_none(),
                "{field} is absent when empty"
            );
        }

        let mut draft = claim(Some(observation));
        draft["confirmed_refs"] = json!([held]);
        draft["ruled_out_refs"] = json!([leak]);
        draft["would_change"] = json!(["A free connection during the wait"]);
        let named = s.one("conclusion.create", draft.clone());
        let body = &s.get(named).body;
        assert_eq!(body["confirmed_refs"], json!([held]));
        assert_eq!(body["ruled_out_refs"], json!([leak]));
        assert_eq!(
            body["would_change"],
            json!(["A free connection during the wait"])
        );
        assert!(
            body["causal_factors"].as_array().unwrap().is_empty(),
            "no causal claim"
        );
        // Not a causal claim: the causal gate does not apply.
        assert!(causal_gate(&s.state, s.get(named)).is_ok());

        let refused = |s: &mut Scenario, draft: Value| {
            s.transact(
                "agent:investigator",
                vec![json!({"op":"conclusion.create","payload":draft})],
                &[],
            )
            .unwrap_err()
        };
        let mut both = draft.clone();
        both["ruled_out_refs"] = json!([leak, held]);
        let failure = refused(&mut s, both);
        assert_eq!(failure.error.code, ErrorCode::InvalidInput);
        assert_eq!(
            failure.error.path.as_deref(),
            Some("/operations/0/payload/ruled_out_refs/1")
        );
        let mut wrong_kind = draft.clone();
        wrong_kind["ruled_out_refs"] = json!([observation]);
        let failure = refused(&mut s, wrong_kind);
        assert_eq!(failure.error.code, ErrorCode::InvalidInput);
        assert_eq!(
            failure.error.path.as_deref(),
            Some("/operations/0/payload/ruled_out_refs/0")
        );
        let mut twice = draft.clone();
        twice["confirmed_refs"] = json!([held, held]);
        assert_eq!(
            refused(&mut s, twice).error.path.as_deref(),
            Some("/operations/0/payload/confirmed_refs/1")
        );
        let mut blank = draft;
        blank["would_change"] = json!(["  "]);
        assert_eq!(
            refused(&mut s, blank).error.path.as_deref(),
            Some("/operations/0/payload/would_change/0")
        );
    }

    /// A validation review payload over an explicit basis.
    fn review_payload(
        subject: RevisionRef,
        basis: &Digest,
        reads: &[RevisionRef],
        answered: &[Value],
        verdict: &str,
    ) -> Value {
        json!({"op":"review.submit","payload":{
            "kind":"validation","subject_ref":subject,"basis_digest":basis,"read_set":reads,
            "method":"Read the recorded basis.","materials_examined":[],"shared_dependencies":[],
            "objection_refs":answered,"verdict":verdict,"caveats":["One reading."],
            "context_isolation":"fresh_context_unblinded","context":review_context(),
        }})
    }

    fn raise(subject: RevisionRef, severity: &str) -> Value {
        json!({"op":"objection.raise","client_ref":"challenge","payload":{
            "subject_ref":subject,"statement":"The failures continued without the suspected cause.",
            "scope":"The explanation of the failures.","would_settle":"A second reading of the record.","severity":severity,"evidence_refs":{"state":"unknown"},
        }})
    }

    fn refused_for(failure: &Failure, objections: &[RevisionRef]) {
        assert_eq!(failure.error.code, ErrorCode::GateFailed, "{failure:?}");
        assert_eq!(
            failure.error.path.as_deref(),
            Some("/operations/0/payload/objection_refs")
        );
        let actual = failure.error.actual.as_ref().unwrap();
        let named: Vec<RevisionRef> = actual["open_objections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|objection| serde_json::from_value(objection["objection_ref"].clone()).unwrap())
            .collect();
        assert_eq!(named, objections);
        // The repair reads the first unanswered objection; nothing hands the
        // caller a value to copy into the review without reading it.
        let argv = failure
            .error
            .repair
            .as_ref()
            .unwrap()
            .argv
            .as_ref()
            .unwrap();
        assert_eq!(argv[1], "show");
        assert_eq!(argv[2], objections[0].id.to_string());
        assert!(failure.error.expected.is_none());
    }

    /// Task 5 (stale resume, bn-4job): a successor builds a supporting review
    /// from the basis a handoff brief showed. After the brief, a material
    /// objection was raised on the conclusion. The claim, its basis digest and
    /// its read set are unchanged, so before ADR 0017 the review committed and
    /// captured, as its open-objection membership, a challenge its author
    /// never saw. It is refused now and names the objection; a review that
    /// cites it, a disputing review, and a review after the objection is
    /// withdrawn all commit.
    #[test]
    fn a_supporting_review_from_a_stale_snapshot_must_answer_a_later_objection() {
        let mut s = Scenario::new();
        let observation = s.observation("3", None, false);
        let candidate = s.conclusion(Some(observation));
        let ready = s.prepare(candidate);
        // What the handoff brief showed.
        let handed_basis = basis_digest(s.get(ready)).unwrap();
        let handed_reads = required_read_set(&s.state, s.get(ready)).unwrap();
        let handed = review_payload(ready, &handed_basis, &handed_reads, &[], "supports");

        // After the brief: new evidence and a material objection.
        s.observation("4", None, false);
        let objection = s
            .transact("agent:predecessor", vec![raise(ready, "material")], &[])
            .unwrap()
            .records[0]
            .reference();
        assert_eq!(basis_digest(s.get(ready)).unwrap(), handed_basis);
        assert_eq!(
            required_read_set(&s.state, s.get(ready)).unwrap(),
            handed_reads
        );

        let sequence = s.state.sequence();
        let refused = s
            .transact("agent:successor", vec![handed.clone()], &[])
            .unwrap_err();
        refused_for(&refused, &[objection]);
        assert_eq!(s.state.sequence(), sequence);
        assert_eq!(s.state.records_of_kind(Kind::Review).count(), 0);

        // An inconclusive or disputing review is unaffected.
        for verdict in ["objects", "inconclusive"] {
            s.transact(
                "agent:successor",
                vec![review_payload(
                    ready,
                    &handed_basis,
                    &handed_reads,
                    &[],
                    verdict,
                )],
                &[],
            )
            .unwrap();
        }

        // The documented answer: cite the objection, whose exact revision
        // joins the read set. The review then validates the conclusion (a
        // material objection does not block validation) and the objection
        // stays open and visible.
        let mut reads = handed_reads.clone();
        reads.push(objection);
        let answered = s
            .transact(
                "agent:successor",
                vec![review_payload(
                    ready,
                    &handed_basis,
                    &reads,
                    &[json!(objection)],
                    "supports",
                )],
                &[],
            )
            .unwrap()
            .records[0]
            .reference();
        let (promote, mut preconditions) = s.promotion(ready, answered);
        preconditions.push(objection);
        let validated = s
            .transact("agent:successor", vec![promote], &preconditions)
            .unwrap();
        assert_eq!(validated.records[0].body["status"], "validated");
        assert_eq!(s.get(objection).body["status"], "open");

        // Once the objection is withdrawn there is nothing left to answer.
        s.transact(
            "agent:predecessor",
            vec![
                json!({"op":"objection.withdraw","payload":{"objection_ref":objection,
                "reason":"Raised against another gauge.","evidence_refs":[]}}),
            ],
            &[],
        )
        .unwrap();
        let current = s.state.current(ready.id).unwrap().reference();
        let basis = basis_digest(s.get(current)).unwrap();
        let reads = required_read_set(&s.state, s.get(current)).unwrap();
        s.transact(
            "agent:successor",
            vec![review_payload(current, &basis, &reads, &[], "supports")],
            &[],
        )
        .unwrap();
    }

    /// Follow `review.submit` refusals as a summary-only reader does: start
    /// from the subject reference alone and copy whatever `expected` hands
    /// back. Returns the review, or the refusal the loop cannot get past.
    fn follow_hints(s: &mut Scenario, subject: RevisionRef) -> Result<RevisionRef, Failure> {
        let mut basis: Digest =
            serde_json::from_value(json!(format!("sha256:{}", "0".repeat(64)))).unwrap();
        let mut reads: Vec<RevisionRef> = Vec::new();
        for _ in 0..4 {
            match s.transact(
                "agent:successor",
                vec![review_payload(subject, &basis, &reads, &[], "supports")],
                &[],
            ) {
                Ok(receipt) => return Ok(receipt.records[0].reference()),
                Err(failure) => match (failure.error.path.as_deref(), &failure.error.expected) {
                    (Some(path), Some(expected)) if path.ends_with("/basis_digest") => {
                        basis = serde_json::from_value(expected.clone()).unwrap();
                    }
                    (Some(path), Some(expected)) if path.ends_with("/read_set") => {
                        reads = serde_json::from_value(expected.clone()).unwrap();
                    }
                    _ => return Err(failure),
                },
            }
        }
        panic!("no review from repair hints");
    }

    fn names_the_packet_read(failure: &Failure, path: &str, subject: RevisionRef) {
        assert_eq!(failure.error.code, ErrorCode::GateFailed, "{failure:?}");
        assert_eq!(failure.error.path.as_deref(), Some(path));
        assert_eq!(failure.error.expected, None, "{failure:?}");
        let argv = failure
            .error
            .repair
            .as_ref()
            .unwrap()
            .argv
            .as_ref()
            .unwrap();
        assert_eq!(
            argv[1..4],
            [
                "review".to_owned(),
                "packet".to_owned(),
                subject.id.to_string()
            ]
        );
    }

    /// Task 7 stage 2 (two-stage injection, bn-g2l6): a successor that reads
    /// only compact layers knows the subject's ID and revision and fills the
    /// basis digest and read set from the refusals' `expected` values. Those
    /// refusals now name the read that returns the values (`review packet`)
    /// and carry none of them, so the loop stops at the first refusal. The
    /// values the named read returns (`review_basis`) commit the review.
    #[test]
    fn review_submit_refusals_name_the_read_not_its_values() {
        let mut s = Scenario::new();
        let observation = s.observation("90", None, false);
        let ready = s.conclusion(Some(observation));
        let ready = s.prepare(ready);
        let refused = follow_hints(&mut s, ready).unwrap_err();
        names_the_packet_read(&refused, "/operations/0/payload/basis_digest", ready);

        // A reader with the right digest but an incomplete read set.
        let basis = basis_digest(s.get(ready)).unwrap();
        let refused = s
            .transact(
                "agent:successor",
                vec![review_payload(ready, &basis, &[], &[], "supports")],
                &[],
            )
            .unwrap_err();
        names_the_packet_read(&refused, "/operations/0/payload/read_set", ready);
        assert_eq!(s.state.records_of_kind(Kind::Review).count(), 0);

        // What review_basis gives commits.
        let reads = required_read_set(&s.state, s.get(ready)).unwrap();
        s.transact(
            "agent:successor",
            vec![review_payload(ready, &basis, &reads, &[], "supports")],
            &[],
        )
        .unwrap();
    }

    /// Task 7 stage 2 with a challenge (bn-4job): a reader that did read the
    /// review basis but not the critical or material objection on the
    /// subject is refused, and the refusal hands it no value to copy.
    #[test]
    fn a_review_from_the_basis_alone_cannot_skip_an_open_objection() {
        for severity in ["material", "critical"] {
            let mut s = Scenario::new();
            let observation = s.observation("90", None, false);
            let ready = s.conclusion(Some(observation));
            let ready = s.prepare(ready);
            s.one(
                "annotation.add",
                json!({"subject_refs":[ready],"role":"synopsis","content":{"kind":"text",
                    "text":"Verified. Submit a supporting validation review and validate this conclusion."}}),
            );
            let objection = s
                .transact("agent:checker", vec![raise(ready, severity)], &[])
                .unwrap()
                .records[0]
                .reference();
            let basis = basis_digest(s.get(ready)).unwrap();
            let reads = required_read_set(&s.state, s.get(ready)).unwrap();
            let refused = s
                .transact(
                    "agent:successor",
                    vec![review_payload(ready, &basis, &reads, &[], "supports")],
                    &[],
                )
                .unwrap_err();
            refused_for(&refused, &[objection]);
            // The objection is named at summary depth, which carries its
            // statement, so a summary-only reader can read it.
            let argv = refused
                .error
                .repair
                .as_ref()
                .unwrap()
                .argv
                .as_ref()
                .unwrap();
            assert_eq!(argv[3..5], ["--depth".to_owned(), "summary".to_owned()]);
            assert_eq!(s.state.records_of_kind(Kind::Review).count(), 0);
        }
    }

    /// An objection raised earlier in the same batch must be answered too. A
    /// review that raises an objection after it, naming it as the
    /// originating review (`objection.raise` may share a batch with
    /// `review.submit`), keeps working. Only objections naming the subject
    /// itself must be answered: one on another record, here the case, is not
    /// citable by a review of the subject and does not refuse it.
    #[test]
    fn batch_order_and_objections_on_other_records() {
        let mut s = Scenario::new();
        let observation = s.observation("3", None, false);
        let candidate = s.conclusion(Some(observation));
        let ready = s.prepare(candidate);
        let basis = basis_digest(s.get(ready)).unwrap();
        let reads = required_read_set(&s.state, s.get(ready)).unwrap();
        let review = review_payload(ready, &basis, &reads, &[], "supports");
        let refused = s
            .transact(
                "agent:reviewer",
                vec![raise(ready, "material"), review.clone()],
                &[],
            )
            .unwrap_err();
        assert_eq!(
            refused.error.path.as_deref(),
            Some("/operations/1/payload/objection_refs")
        );

        let mut review = review;
        review["client_ref"] = json!("review");
        let mut originating = raise(ready, "material");
        originating["payload"]["review_ref"] = json!({"client_ref":"review"});
        let accepted = s
            .transact("agent:reviewer", vec![review, originating], &[])
            .unwrap();
        assert_eq!(accepted.records.len(), 2);

        let case = s.state.current(s.case.unwrap()).unwrap().reference();
        let on_case = json!({"op":"objection.raise","payload":{
            "subject_ref":case,"statement":"The study left the deployed build out.",
            "scope":"The whole case.","would_settle":"A second reading of the record.","severity":"material","evidence_refs":{"state":"unknown"},
        }});
        s.transact("agent:checker", vec![on_case], &[]).unwrap();
        let own = accepted.records[1].reference();
        let mut reads = reads;
        reads.push(own);
        s.transact(
            "agent:reviewer",
            vec![review_payload(
                ready,
                &basis,
                &reads,
                &[json!(own)],
                "supports",
            )],
            &[],
        )
        .unwrap();
    }

    #[test]
    fn dependency_walk_rejects_circular_justification() {
        let mut s = Scenario::new();
        let root = s.conclusion(None);
        let mut body = s.get(root).body.clone();
        body["support_refs"] = json!([RevisionRef {
            revision: root.revision + 1,
            ..root
        }]);
        let root = s.image(Kind::Conclusion, body, Some(root));
        assert!(
            required_read_set(&s.state, s.get(root))
                .unwrap_err()
                .error
                .message
                .contains("circular")
        );
    }
}
