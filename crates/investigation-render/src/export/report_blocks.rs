//! Blocks shared by the report kinds (`case-report`, `analysis-report`). Pure.
//!
//! Every block follows the export contract in the module documentation of
//! `export`:
//!
//! - A record, or anything derived from it (its ID, title, a count, a value
//!   it holds), appears only when [`ExportInput::includes`] admits it. A
//!   reference to a record that is not included is left out, never replaced
//!   by a placeholder, and an empty list reads "none listed", which is true
//!   whether or not something was withheld.
//! - Every line that shows a record's standing (its effective state, an
//!   in-place annotation, its lifecycle) is followed by that record's
//!   [`ExportInput::caveats`], each rendered word for word.
//! - Effective states come from `input.notes`, computed on the full pinned
//!   snapshot before anything was withheld. A recorded `validated` or
//!   `accepted` that no longer holds is printed beside its effective state
//!   with a statement that it no longer holds, never on its own.
//! - Stale, retracted, superseded and withdrawn inputs are annotated where
//!   they are cited, not only in a list of their own.
//! - Content derived from records that is not itself one (an advisory
//!   flag's reason) is left out when it read anything not included, and
//!   reported through [`ExportInput::admits`] so the export reads
//!   incomplete.
//! - Authored text is escaped prose ([`prose`]); captured excerpts are
//!   bounded plain-text blocks ([`fenced_block`]). Confidence and likelihood
//!   are always on separate lines, never in one sentence.

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

use investigation_core::{
    command::RevisionRef,
    derivation,
    evidence::{MeasurementValidity, ObservationBasis, ObservationBody, ObservationValue},
    header::Knowledge,
    identity::{Id, Kind},
    measurement_fields::{self, MeasurementFields, SampleSet},
    measurement_flags, measurement_ops, objection_policy,
    review::ObjectionSeverity,
    source_ops::{self, UseState},
    state::{Record, State},
};
use serde_json::Value;

use investigation_view::account::{ConclusionAccount, Record as AccountRecord, Records};

use super::{ExportInput, Omission, Omitted, dependent_rule};
use crate::{
    citation::Style,
    evidence::{prose, statement},
    note::{text_at, value_at, wire_word},
    records::{effective_word, lifecycle, refs, scalar_word, token, wire},
    text::{fenced_block, inline_code},
};

/// Records listed per section; the rest are counted.
pub(super) const MAX_LISTED: usize = 50;
/// References or authored items listed per field; the rest are counted.
pub(super) const MAX_ITEMS: usize = 16;
/// Items per retrospective highlight list.
const MAX_HIGHLIGHTS: usize = 5;

/// Lifecycle words that mark an input as no longer standing as recorded.
const ENDED: &[&str] = &[
    "retracted",
    "withdrawn",
    "superseded",
    "retired",
    "rejected",
    "invalid",
];

/// The typed Observation body, read from its own fields only
/// ([`ObservationBody::from_stored`]).
fn observation_body(record: &Record) -> Option<ObservationBody> {
    ObservationBody::from_stored(&record.body).ok()
}

fn code(text: &str) -> String {
    inline_code(text)
}

fn or_not_recorded(text: Option<&str>) -> String {
    text.filter(|text| !text.trim().is_empty())
        .map_or_else(|| "not recorded".to_owned(), prose)
}

fn strings(value: Option<&Value>) -> Vec<&str> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .collect()
}

fn more(out: &mut String, indent: &str, total: usize, shown: usize) {
    if total > shown {
        let _ = writeln!(out, "{indent}- \u{2026} and {} more", total - shown);
    }
}

fn knowledge<T>(value: &Knowledge<T>, shown: impl Fn(&T) -> String) -> String {
    match value {
        Knowledge::Known(value) => shown(value),
        Knowledge::Unknown => "recorded as unknown".to_owned(),
    }
}

mod answer;
mod appendix;
mod banner;
mod choice;
mod finding;
mod plain;

pub(super) use appendix::Appendix;
pub use appendix::without_appendix;

/// Where the draft banner goes until the report finishes: a line no
/// recorded text can hold.
const BANNER_MARK: &str = "\u{0}draft-banner\u{0}";

/// One report being written: the input it may show and the text so far.
pub(super) struct Report<'i, 'a> {
    pub input: &'i ExportInput<'a>,
    pub out: String,
    /// The label each included record has in a plain report's body
    /// ("Answer 2"), or `None` for a report that names records by ID
    /// (bn-ug5e; see [`Self::plain`]).
    labels: Option<BTreeMap<Id, String>>,
    /// Whether a plain report is writing its appendix, where records are
    /// named by ID and revision.
    in_appendix: Cell<bool>,
    /// The observations whose quote a plain report has shown, so a later
    /// claim names the file and lines and says "quoted above" (ADR 0028
    /// item 6).
    quoted: BTreeSet<Id>,
    /// The observations a plain report has shown as evidence of an answer
    /// or a rival, so "Other results" lists only the rest.
    evidenced: BTreeSet<Id>,
    /// Whether the body is an analysis report's: "Finding" blocks with
    /// Measurements, Reproduce and Uncertainty parts (bn-3m2y).
    findings: bool,
    /// The answers and choices shown under an unnumbered heading, which the
    /// banner calls "the answer" or "the choice".
    lone: BTreeSet<Id>,
    /// The case's status word when a draft banner is to be written at
    /// [`BANNER_MARK`], once the body has labelled every answer and choice
    /// (bn-hs4l).
    banner_at: Option<String>,
    /// How a closed case closed, "Closed as answered on DAY", when its
    /// status is not "Final." (bn-i2dd): an answer is not validated and
    /// current, or the submitted report is a Draft. Worded at
    /// [`BANNER_MARK`] like the draft banner.
    closed_how: Option<String>,
}

impl<'i, 'a> Report<'i, 'a> {
    pub fn new(input: &'i ExportInput<'a>) -> Self {
        Self {
            input,
            out: String::new(),
            labels: None,
            in_appendix: Cell::new(false),
            quoted: BTreeSet::new(),
            evidenced: BTreeSet::new(),
            findings: false,
            lone: BTreeSet::new(),
            banner_at: None,
            closed_how: None,
        }
    }

    pub fn finish(mut self) -> String {
        if let Some(status) = self.banner_at.take() {
            let banner = match self.closed_how.take() {
                Some(how) => self.closed_status(&how),
                None => self.banner_status(&status),
            };
            self.out = self
                .out
                .replacen(&format!("{BANNER_MARK}\n"), &banner.markdown(), 1);
            self.input.status.set(banner);
        }
        self.out
    }

    fn state(&self) -> &'a State {
        self.input.case.state()
    }

    /// The case record, when it is included.
    pub fn case_record(&self) -> Option<&'a Record> {
        self.state()
            .current(self.input.case.case_id())
            .filter(|record| self.input.includes(record))
    }

    /// Included current records of `kinds` in this case, kind by kind in
    /// creation order.
    pub fn records(&self, kinds: &[Kind]) -> Vec<&'a Record> {
        let case = self.input.case.case_id();
        kinds
            .iter()
            .flat_map(|kind| self.state().records_of_kind(*kind))
            .filter(|record| record.header.case_id == case && self.input.includes(record))
            .collect()
    }

    /// How the report names a record: its label in a plain report's body,
    /// else its ID as code.
    pub fn id_text(&self, id: Id) -> String {
        match &self.labels {
            Some(labels) if !self.in_appendix.get() => plain::label_of(labels, id, self.input),
            _ => code(&id.to_string()),
        }
    }

    /// How the report names a record a reader must be able to look up: in
    /// a plain report's body its label with its ID, "Observation 15
    /// (`obs-1v6`)", so a caveat or review history can be traced without
    /// the appendix (bn-10oy); elsewhere its ID as code, as
    /// [`Self::id_text`].
    pub fn traced(&self, id: Id) -> String {
        match &self.labels {
            Some(labels) if !self.in_appendix.get() => format!(
                "{} ({})",
                plain::label_of(labels, id, self.input),
                code(&id.to_string())
            ),
            _ => code(&id.to_string()),
        }
    }

    /// The current record a reference names, when it is included.
    fn shown(&self, id: Id) -> Option<&'a Record> {
        self.state()
            .current(id)
            .filter(|record| self.input.includes(record))
    }

    pub fn line(&mut self, text: &str) {
        let _ = writeln!(self.out, "{text}");
    }

    /// The policy's fixed caveats of a shown record, one line each.
    pub fn caveats(&mut self, record: &Record, indent: &str) {
        for caveat in self.input.caveats(record) {
            let _ = writeln!(self.out, "{indent}- Caveat: {}", caveat.text());
        }
    }

    // ------------------------------------------------------------ Standing

    // ---------------------------------------------------------- References

    /// Bare included IDs, such as a retrospective step's support.
    fn id_list(&self, value: Option<&Value>) -> String {
        let ids: Vec<String> = value
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| item.as_str()?.parse::<Id>().ok())
            .filter(|id| self.shown(*id).is_some())
            .map(|id| self.id_text(id))
            .collect();
        if ids.is_empty() {
            "none listed".to_owned()
        } else {
            let total = ids.len();
            let mut text = ids
                .into_iter()
                .take(MAX_ITEMS)
                .collect::<Vec<_>>()
                .join(", ");
            if total > MAX_ITEMS {
                let _ = write!(text, " and {} more", total - MAX_ITEMS);
            }
            text
        }
    }

    // -------------------------------------------------------- Observations

    /// How an included source-backed observation cites its source, as this
    /// audience may see it, one cite per quoted passage in order (ADR 0034):
    /// `` `pool.log` lines 1–2 (quote verified) ``. Never empty.
    fn cites(&self, record: &Record) -> Vec<String> {
        let citations = self.input.citations(record);
        if citations.is_empty() {
            return vec!["the cited source".to_owned()];
        }
        citations
            .iter()
            .map(|citation| {
                let cite = citation.cite(Style::Markdown);
                // A plain body names the source that tells two captures
                // apart, or that holds standard input, by its label.
                match (&self.labels, &citation.source) {
                    (Some(_), Some(source)) => match source.id.parse::<Id>() {
                        Ok(id) => cite.replace(
                            &format!("({})", code(&source.id)),
                            &format!("({})", self.id_text(id)),
                        ),
                        Err(_) => cite,
                    },
                    _ => cite,
                }
            })
            .collect()
    }

    // --------------------------------------------------------- Measurement

    /// The typed measurement fields of an observation or run, one per line.
    pub fn measurement(&mut self, indent: &str, record: &Record) {
        let Some(fields) = measurement_fields::recorded_fields(record) else {
            return;
        };
        let _ = writeln!(self.out, "{indent}- Measurement fields, as recorded:");
        let inner = format!("{indent}  ");
        for line in field_lines(&fields) {
            let _ = writeln!(self.out, "{inner}- {line}");
        }
    }

    /// The measurement validity of an observation that carries judgments:
    /// the effective validity beside the one recorded with it, then each
    /// current judgment with what it contributes now, its rationale and its
    /// limits. Nothing is recomputed; no journal sequence is shown.
    pub fn judgments(&mut self, indent: &str, record: &Record) {
        if record.header.id.kind() != Kind::Observation {
            return;
        }
        let Ok(view) = measurement_ops::validity_view(self.state(), record) else {
            return;
        };
        if view.judgments_kept == 0 {
            return;
        }
        let _ = writeln!(
            self.out,
            "{indent}- Measurement validity: effective {} (recorded with the observation {}){}",
            code(validity_word(view.state)),
            code(validity_word(view.recorded)),
            if view.disagreement {
                "; the current judgments disagree"
            } else {
                ""
            }
        );
        let log = measurement_ops::judgment_log(&record.body).unwrap_or_default();
        let inner = format!("{indent}  ");
        let judged: Vec<_> = view
            .current
            .iter()
            .filter(|judgment| judgment.accepted_at_sequence.is_some())
            .collect();
        for judgment in judged.iter().take(MAX_ITEMS) {
            let mut line = format!(
                "{inner}- Judgment {} by {}",
                code(validity_word(judgment.validity)),
                code(&judgment.assessor.to_string())
            );
            if let Some(channel) = &judgment.channel {
                let _ = write!(line, " on channel {}", code(channel));
            }
            if judgment.contributes != judgment.validity {
                let _ = write!(
                    line,
                    "; contributes {} now, because its verification changed since it was recorded",
                    code(validity_word(judgment.contributes))
                );
            }
            let _ = writeln!(self.out, "{line}");
            let recorded = log.judgments.iter().rev().find(|entry| {
                entry.assessor == judgment.assessor && entry.channel == judgment.channel
            });
            if let Some(recorded) = recorded {
                let _ = writeln!(
                    self.out,
                    "{inner}  - Rationale: {}",
                    prose(&recorded.rationale)
                );
                for limit in recorded.limits.iter().take(MAX_ITEMS) {
                    let _ = writeln!(self.out, "{inner}  - Limit: {}", prose(limit));
                }
            }
        }
        more(&mut self.out, &inner, judged.len(), MAX_ITEMS);
    }

    /// The effective measurement validity of an observation that carries
    /// judgments, or `None` when nobody judged it.
    pub fn judged_validity(&self, record: &Record) -> Option<MeasurementValidity> {
        if record.header.id.kind() != Kind::Observation {
            return None;
        }
        measurement_ops::validity_view(self.state(), record)
            .ok()
            .filter(|view| view.judgments_kept > 0)
            .map(|view| view.state)
    }

    /// Advisory measurement flags on one record, when a rule raised any.
    pub fn flags(&mut self, indent: &str, record: &Record) {
        let Some(report) = measurement_flags::record_flags(self.state(), record) else {
            return;
        };
        if report.flags.is_empty() {
            return;
        }
        let _ = writeln!(
            self.out,
            "{indent}- Advisory flags, rule version {}; a flag never changes validity:",
            code(&report.rule_version)
        );
        let inner = format!("{indent}  ");
        for flag in &report.flags {
            // A reason quotes the fields it read; it is shown only when every
            // record the rule read is included, and reported as left out
            // otherwise.
            let read = flag
                .fields
                .iter()
                .map(|field| field.record_ref.id)
                .chain(flag.related_refs.iter().map(|reference| reference.id));
            let readable = self.input.admits(read, |reason| {
                Omission::new(Omitted::FlagReason, reason)
                    .of(record.header.id)
                    .at(flag.flag_id.clone())
            });
            if readable {
                let _ = writeln!(
                    self.out,
                    "{inner}- {}: {}",
                    code(&flag.flag_id),
                    prose(&flag.reason)
                );
            } else {
                let _ = writeln!(self.out, "{inner}- {}", code(&flag.flag_id));
            }
        }
        more(
            &mut self.out,
            &inner,
            report.flags.len() + report.omitted,
            report.flags.len(),
        );
    }

    // ---------------------------------------------------------------- Runs

    /// The variables a run changed: those recorded on the run and those its
    /// included observations record, sorted and without repeats.
    pub fn changed_variables(&self, run: &Record) -> Vec<String> {
        let mut changed: BTreeSet<String> = strings(run.body.get("variables_changed"))
            .into_iter()
            .map(str::to_owned)
            .collect();
        for observation in self.produced(run) {
            changed.extend(
                strings(observation.body.get("variables_changed"))
                    .into_iter()
                    .map(str::to_owned),
            );
        }
        changed.into_iter().collect()
    }

    /// Included observations that cite `run` as the run that produced them.
    pub fn produced(&self, run: &Record) -> Vec<&'a Record> {
        let mut found: Vec<&'a Record> = Vec::new();
        for citation in self.input.notes.citations(run.header.id) {
            if citation.field != "run_ref" || citation.by.kind() != Kind::Observation {
                continue;
            }
            if let Some(record) = self.shown(citation.by)
                && !found.iter().any(|seen| seen.header.id == record.header.id)
            {
                found.push(record);
            }
        }
        let state = self.input.case.state();
        found.sort_by_key(|record| state.creation_key(record.header.id));
        found
    }

    /// Repetition series among the included runs: how many repeats were
    /// recorded and how many completed with complete, valid evidence.
    pub fn repetitions(&mut self, runs: &[&Record]) {
        let mut series: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
        for run in runs {
            if let Some(repetition) = measurement_fields::recorded_repetition(&run.body) {
                series.entry(repetition.series).or_default().push(run);
            }
        }
        if series.is_empty() {
            self.line("- No repetition series is recorded.");
            return;
        }
        for (name, members) in series {
            let usable = members
                .iter()
                .filter(|run| {
                    text_at(&run.body, "execution_status") == Some("completed")
                        && text_at(&run.body, "evidence_completeness") == Some("complete")
                        && text_at(&run.body, "evidence_validity") == Some("valid")
                })
                .count();
            let ids: Vec<String> = members
                .iter()
                .take(MAX_ITEMS)
                .map(|run| self.id_text(run.header.id))
                .collect();
            let _ = writeln!(
                self.out,
                "- Series {}: {usable} of {} repeat{} completed with complete, valid evidence ({}). \
                 Whether each repeat reproduced the result is shown by its observations.",
                code(&name),
                members.len(),
                if members.len() == 1 { "" } else { "s" },
                ids.join(", ")
            );
        }
    }

    // --------------------------------------------------------- Conclusions

    /// The account of an included conclusion over the included records of
    /// its case (ADR 0029).
    fn account(&self, record: &Record) -> Option<ConclusionAccount> {
        let case = self.input.case.case_id();
        let rows: Vec<(String, &Record)> = self
            .state()
            .records()
            .filter(|other| other.header.case_id == case)
            .map(|other| (other.header.id.to_string(), other))
            .collect();
        Records::new(rows.iter().map(|(id, other)| AccountRecord {
            id,
            revision: other.header.revision.0,
            body: &other.body,
            visible: self.input.includes(other),
        }))
        .account(&record.header.id.to_string())
    }

    // -------------------------------------------------------- Case framing

    // ----------------------------------------------------- Closing sections

    /// The entries at `key` that may appear: see
    /// [`ExportInput::retrospective_entries`].
    fn cited_entries(&self, retrospective: &'a Record, key: &str) -> Vec<&'a Value> {
        self.input
            .retrospective_entries(retrospective, key)
            .into_iter()
            .map(|(_, entry)| entry)
            .collect()
    }

    fn highlights(&mut self, retrospective: &'a Record) {
        let body = &retrospective.body;
        let methods: Vec<&str> = body["methods_attempted"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|method| text_at(method, "name"))
            .collect();
        for method in methods.iter().take(MAX_HIGHLIGHTS) {
            let _ = writeln!(self.out, "  - Method attempted: {}", prose(method));
        }
        more(&mut self.out, "  ", methods.len(), MAX_HIGHLIGHTS);
        for (label, key) in [
            ("Effective step", "effective_steps"),
            ("Invalid or misleading step", "invalid_or_misleading_steps"),
        ] {
            let steps = self.cited_entries(retrospective, key);
            for step in steps.iter().take(MAX_HIGHLIGHTS) {
                let _ = writeln!(
                    self.out,
                    "  - {label}: {} (support {})",
                    or_not_recorded(text_at(step, "description")),
                    self.id_list(step.get("support_refs"))
                );
            }
            more(&mut self.out, "  ", steps.len(), MAX_HIGHLIGHTS);
        }
        let unknowns = strings(body.get("residual_unknowns"));
        for unknown in unknowns.iter().take(MAX_HIGHLIGHTS) {
            let _ = writeln!(self.out, "  - Residual unknown: {}", prose(unknown));
        }
        more(&mut self.out, "  ", unknowns.len(), MAX_HIGHLIGHTS);
        let lessons = self.cited_entries(retrospective, "lessons");
        let recorded = body["lessons"]
            .as_array()
            .is_some_and(|all| !all.is_empty());
        if lessons.is_empty() {
            if recorded {
                // As in `method-retrospective`: every lesson cites a record
                // not shown here.
                self.line("  - No lesson is shown to this audience.");
            } else {
                let _ = writeln!(
                    self.out,
                    "  - No reusable lesson: {}",
                    or_not_recorded(text_at(body, "no_reusable_lesson_reason"))
                );
            }
        }
        for lesson in lessons.iter().take(MAX_HIGHLIGHTS) {
            let _ = writeln!(
                self.out,
                "  - Proposed lesson: {} (support {})\n    - Applies when: {}\n    - Transfer limits: {}",
                or_not_recorded(text_at(lesson, "guidance")),
                self.id_list(lesson.get("support_refs")),
                or_not_recorded(text_at(lesson, "applies_when")),
                or_not_recorded(text_at(lesson, "transfer_limits"))
            );
        }
        more(&mut self.out, "  ", lessons.len(), MAX_HIGHLIGHTS);
        if !lessons.is_empty() {
            self.line(
                "  - A lesson is a bounded proposal with stated transfer limits; recording one \
                 changes no method pack and no other case.",
            );
        }
    }
}

/// The recorded measurement fields as lines, in a fixed order. Nothing is
/// derived from another field.
fn field_lines(fields: &MeasurementFields) -> Vec<String> {
    let mut lines = Vec::new();
    let text = |value: &String| prose(value);
    let quantity = |value: &measurement_fields::Quantity| {
        format!("{} {}", code(value.value.as_str()), code(&value.unit))
    };
    if let Some(unit) = &fields.unit {
        lines.push(format!("Unit: {}", knowledge(unit, |unit| code(unit))));
    }
    if let Some(workload) = &fields.workload {
        lines.push(format!("Workload: {}", knowledge(workload, text)));
    }
    if let Some(window) = &fields.observation_window {
        lines.push(format!(
            "Observation window: {}",
            knowledge(window, quantity)
        ));
    }
    if let Some(warmup) = &fields.warmup {
        lines.push(format!("Warm-up: {}", knowledge(warmup, quantity)));
    }
    if let Some(count) = &fields.sample_count {
        lines.push(format!(
            "Sample count, as stated: {}",
            knowledge(count, |count| code(&count.to_string()))
        ));
    }
    if let Some(samples) = &fields.samples {
        let (shape, count, unit) = match samples {
            SampleSet::Flat { unit, values } => ("flat", values.len(), unit),
            SampleSet::Leveled { unit, samples } => ("leveled", samples.len(), unit),
        };
        lines.push(format!(
            "Raw samples: {} {} values in {}",
            code(&count.to_string()),
            code(shape),
            code(unit)
        ));
    }
    if let Some(statistic) = &fields.statistic {
        lines.push(format!(
            "Statistic: {}",
            knowledge(statistic, |statistic| {
                let mut text = code(&wire_word(&statistic.kind));
                if let Some(quantile) = &statistic.quantile {
                    let _ = write!(text, " at {}", code(quantile.as_str()));
                }
                if let Some(population) = &statistic.population {
                    let _ = write!(
                        text,
                        ", population {}",
                        knowledge(population, |word| code(&wire_word(word)))
                    );
                }
                if let Some(combination) = &statistic.combination {
                    let _ = write!(
                        text,
                        ", combination {}",
                        knowledge(combination, |word| code(&wire_word(word)))
                    );
                }
                text
            })
        ));
    }
    if let Some(order) = &fields.trial_order {
        lines.push(format!(
            "Trial order: {}",
            knowledge(order, |word| code(&wire_word(word)))
        ));
    }
    if let Some(model) = &fields.load_model {
        lines.push(format!(
            "Load model: {}",
            knowledge(model, |model| format!(
                "loop {}, timed from intended send {}",
                knowledge(&model.load_loop, |word| code(&wire_word(word))),
                knowledge(&model.timed_from_intended_send, |flag| code(
                    &flag.to_string()
                ))
            ))
        ));
    }
    if let Some(attempts) = &fields.attempts {
        for (name, count) in attempts.entries() {
            lines.push(format!(
                "Attempts {}: {} ({})",
                code(name),
                knowledge(&count.count, |count| code(&count.to_string())),
                knowledge(&count.definition, text)
            ));
        }
    }
    for (label, identity) in [
        ("Environment identity", &fields.environment_identity),
        ("Tool identity", &fields.tool_identity),
    ] {
        if let Some(identity) = identity {
            lines.push(format!(
                "{label}: {}",
                knowledge(identity, |components| {
                    let shown: Vec<String> = components
                        .iter()
                        .take(MAX_ITEMS)
                        .map(|(name, value)| {
                            format!("{} {}", code(name), knowledge(value, |value| code(value)))
                        })
                        .collect();
                    if shown.is_empty() {
                        "none named".to_owned()
                    } else {
                        shown.join(", ")
                    }
                })
            ));
        }
    }
    if let Some(changed) = &fields.instrumentation_changed {
        lines.push(format!(
            "Instrumentation changed: {}",
            knowledge(changed, |flag| code(&flag.to_string()))
        ));
    }
    for limitation in fields.limitations.iter().take(MAX_ITEMS) {
        lines.push(format!("Limitation: {}", prose(limitation)));
    }
    if lines.is_empty() {
        lines.push("none recorded".to_owned());
    }
    lines
}

/// The wire word of a measurement validity.
pub(super) const fn validity_word(validity: MeasurementValidity) -> &'static str {
    match validity {
        MeasurementValidity::Unknown => "unknown",
        MeasurementValidity::Valid => "valid",
        MeasurementValidity::Invalid => "invalid",
        MeasurementValidity::Partial => "partial",
    }
}
