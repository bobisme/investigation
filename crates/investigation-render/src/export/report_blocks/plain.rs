//! Plain wording for the report body (bn-ug5e, ADR 0028 items 2 and 5).
//! Pure.
//!
//! A plain report names each record in its body by a label: the name of its
//! kind in the report vocabulary and its place among the included records of
//! that kind, in the order they were recorded ("Answer 2", "Observation 3").
//! The appendix ([`super::appendix`]) pairs each label with the record's ID
//! and revision, so the body carries no record ID and no digest. Labels count
//! only included records, so a withheld record leaves no gap in the numbers.
//!
//! States are shown in the words of `investigation_view::vocab`, the one
//! vocabulary the web viewer and the reports share. The export contract of
//! [`super`] holds unchanged: a record appears only when included, every line
//! that shows a record's standing is followed by its policy caveats, and a
//! recorded `validated` or `accepted` that no longer holds is never shown on
//! its own ("Validated, but needs review now: …").

use investigation_view::vocab::{self, Of};

use super::*;

/// The kinds a plain report labels, in the order its appendix lists them.
pub(super) const LABELLED: &[Kind] = &[
    Kind::Question,
    Kind::Conclusion,
    Kind::Decision,
    Kind::Hypothesis,
    Kind::Assessment,
    Kind::Assumption,
    Kind::Option,
    Kind::Criterion,
    Kind::Comparison,
    Kind::Observation,
    Kind::Inquiry,
    Kind::Run,
    Kind::Review,
    Kind::Objection,
    Kind::Retrospective,
    Kind::Source,
    Kind::Artifact,
    Kind::Annotation,
];

/// The name of a record's kind in a report's body.
fn kind_label(kind: Kind) -> &'static str {
    vocab::body_name(kind.prefix()).unwrap_or("Record")
}

/// The body label of `id`: its own when the report labelled it, "the case"
/// for the case, else the name of its kind alone (a record of another case;
/// the appendix does not list it).
pub(super) fn label_of(labels: &BTreeMap<Id, String>, id: Id, input: &ExportInput<'_>) -> String {
    if let Some(label) = labels.get(&id) {
        return label.clone();
    }
    if id == input.case.case_id() {
        return "the case".to_owned();
    }
    format!("{} of another case", kind_label(id.kind()))
}

/// Authored text as a sentence: a full stop is added when it ends without
/// punctuation (ADR 0028 item 5). Nothing else changes.
pub(crate) fn sentence(text: &str) -> String {
    let text = text.trim_end();
    if text.is_empty() {
        return String::new();
    }
    if text.ends_with(['.', '!', '?', '\u{2026}']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

/// `text` with its first letter in upper case.
pub(super) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Labels joined as a list: "A", "A and B", "A, B and C".
pub(super) fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Why an effective state asks for attention: the short word and the
/// detail ("needs review", "Question 1 changed after it was written").
struct Unsettled {
    word: &'static str,
    detail: String,
}

impl<'i, 'a> Report<'i, 'a> {
    /// A report that writes its body in plain words, naming records by
    /// label (see the module documentation).
    pub fn plain(input: &'i ExportInput<'a>) -> Self {
        let mut report = Self::new(input);
        let mut labels = BTreeMap::new();
        for kind in LABELLED {
            for (index, record) in report.records(&[*kind]).iter().enumerate() {
                labels.insert(
                    record.header.id,
                    format!("{} {}", kind_label(*kind), index + 1),
                );
            }
        }
        report.labels = Some(labels);
        report
    }

    /// A `##` heading after exactly one blank line, whatever the block
    /// before it ended with.
    pub fn plain_heading(&mut self, title: &str) {
        let kept = self.out.trim_end_matches('\n').len();
        self.out.truncate(kept);
        let _ = write!(self.out, "\n\n## {title}\n\n");
    }

    /// The body label of an included record.
    pub fn label(&self, record: &Record) -> String {
        self.id_text(record.header.id)
    }

    /// `- Label: title. state` and the record's policy caveats.
    pub fn plain_item(&mut self, indent: &str, record: &Record, what: &str) {
        let label = self.label(record);
        let state = self.state_words(record);
        let mut line = format!("{indent}- {label}: {what}");
        if !state.is_empty() {
            let _ = write!(line, " {state}");
        }
        let _ = writeln!(self.out, "{}", line.trim_end());
        self.caveats(record, &format!("{indent}  "));
    }

    /// The record's display title as a sentence.
    pub(super) fn title_sentence(&self, record: &Record) -> String {
        sentence(
            &self
                .input
                .title(record)
                .unwrap_or_else(|| "Untitled".to_owned()),
        )
    }

    /// What a record says, whole: a question's wording is part of what an
    /// answer to it means, so it is never cut (bn-h778, bn-3m2y). Other
    /// records read as their shown title.
    pub(super) fn wording(&self, record: &Record) -> String {
        if record.header.id.kind() == Kind::Question
            && self.input.includes(record)
            && let Some(text) =
                text_at(&record.body, "wording").filter(|text| !text.trim().is_empty())
        {
            return sentence(&prose(text));
        }
        self.title_sentence(record)
    }

    // ------------------------------------------------------------ States

    /// Why the record needs review, in words: the first freshness reason,
    /// naming the record it comes from when that record is shown.
    fn cause(&self, record: &Record) -> Option<String> {
        let effective = self.input.notes.effective(record)?;
        let reason = effective.reasons.first()?;
        let verb = vocab::phrase_or_word(Of::Trigger, &wire_word(&reason.trigger));
        Some(if self.shown(reason.cause.id).is_some() {
            format!("{} {verb}", self.id_text(reason.cause.id))
        } else {
            format!("something it rests on {verb}")
        })
    }

    /// The effective state when it asks for attention.
    fn unsettled_state(&self, record: &Record) -> Option<Unsettled> {
        let word = match effective_word(self.input.notes, record) {
            Some(word) => word,
            None => {
                let effective = self.input.notes.effective(record)?;
                effective.freshness.as_str().to_owned()
            }
        };
        let generic = |word: &str| {
            vocab::phrase(Of::Effective, word)
                .and_then(|phrase| phrase.split_once(": "))
                .map_or_else(String::new, |(_, detail)| {
                    detail.trim_end_matches('.').to_owned()
                })
        };
        match word.as_str() {
            "needs_review" | "stale" => Some(Unsettled {
                word: "needs review",
                detail: self
                    .cause(record)
                    .unwrap_or_else(|| generic("needs_review")),
            }),
            "disputed" => Some(Unsettled {
                word: "disputed",
                detail: generic("disputed"),
            }),
            "conditional" => Some(Unsettled {
                word: "conditional",
                detail: generic("conditional"),
            }),
            _ => None,
        }
    }

    /// A record's state in plain words, as one or more sentences; empty
    /// when there is nothing to say beyond what its section says.
    pub fn state_words(&self, record: &Record) -> String {
        let kind = record.header.id.kind();
        let recorded = lifecycle(record).map(wire);
        let unsettled = self.unsettled_state(record);
        let mut parts: Vec<String> = Vec::new();
        let of = match kind {
            Kind::Conclusion => Some(Of::Conclusion),
            Kind::Decision => Some(Of::Decision),
            Kind::Hypothesis => Some(Of::Hypothesis),
            Kind::Question => Some(Of::Question),
            Kind::Objection => Some(Of::Objection),
            _ => None,
        };
        let replaced = refs(record.body.get("superseded_by"))
            .first()
            .is_some_and(|reference| self.shown(reference.id).is_some());
        match (of, recorded.as_deref()) {
            // "Replaced by Answer N" below says it.
            (Some(_), Some("superseded")) if replaced => {}
            (Some(of), Some(word)) => {
                let held = matches!(word, "validated" | "accepted");
                match &unsettled {
                    Some(now) if now.word == "conditional" && held => parts.push(format!(
                        "{} on conditions: {}.",
                        capital(&word.replace('_', " ")),
                        now.detail
                    )),
                    Some(now) if held => parts.push(format!(
                        "{}, but {} now: {}.",
                        capital(&word.replace('_', " ")),
                        now.word,
                        now.detail
                    )),
                    Some(now) => {
                        parts.push(sentence(&capital(&vocab::phrase_or_word(of, word))));
                        parts.push(format!("{}: {}.", capital(now.word), now.detail));
                    }
                    None => parts.push(sentence(&capital(&vocab::phrase_or_word(of, word)))),
                }
            }
            _ => {
                if let Some(word) = recorded.as_deref().filter(|word| ENDED.contains(word))
                    && kind == Kind::Observation
                {
                    parts.push(sentence(&capital(&word.replace('_', " "))));
                }
                if kind == Kind::Observation
                    && let Some(body) = observation_body(record)
                {
                    let validity = self.judged_validity(record).unwrap_or(body.validity);
                    if validity != MeasurementValidity::Valid {
                        parts.push(vocab::phrase_or_word(Of::Validity, validity_word(validity)));
                    }
                } else if let Some(word) = recorded.as_deref().filter(|word| {
                    !matches!(
                        *word,
                        "current" | "active" | "submitted" | "recorded" | "open"
                    )
                }) {
                    parts.push(sentence(&capital(
                        &vocab::label(word).map_or_else(|| word.replace('_', " "), str::to_owned),
                    )));
                }
                if let Some(now) = unsettled {
                    parts.push(format!("{}: {}.", capital(now.word), now.detail));
                }
            }
        }
        if matches!(kind, Kind::Observation | Kind::Artifact | Kind::Source) {
            match source_ops::evidentiary_use(self.state(), record).state {
                UseState::InUse => {}
                UseState::PartiallyWithdrawn => {
                    parts.push("Partly withdrawn from use as evidence.".to_owned());
                }
                UseState::Withdrawn => parts.push("Withdrawn from use as evidence.".to_owned()),
            }
        }
        for (label, field) in [("Replaces", "supersedes"), ("Replaced by", "superseded_by")] {
            if let Some(reference) = refs(record.body.get(field)).first()
                && self.shown(reference.id).is_some()
            {
                parts.push(format!("{label} {}.", self.id_text(reference.id)));
            }
        }
        parts.join(" ")
    }

    /// The included records `value` references, as labels with their state
    /// and any change of revision since they were cited.
    fn cited_labels(&self, value: Option<&Value>) -> Vec<String> {
        refs(value)
            .into_iter()
            .filter_map(|reference| {
                let record = self.shown(reference.id)?;
                let mut notes: Vec<String> = Vec::new();
                if record.header.revision.0 != reference.revision {
                    notes.push(format!(
                        "cited at revision {}, now at revision {}",
                        reference.revision, record.header.revision.0
                    ));
                }
                let words = self.state_words(record);
                if !words.is_empty() {
                    notes.push(words.trim_end_matches('.').to_owned());
                }
                let mut text = self.id_text(reference.id);
                if !notes.is_empty() {
                    let _ = write!(text, " ({})", notes.join("; "));
                }
                Some(text)
            })
            .collect()
    }

    /// `- Label: item, item and item` when anything is listed; the rest
    /// beyond [`MAX_ITEMS`] are counted.
    fn label_line(&mut self, indent: &str, label: &str, items: &[String]) {
        if items.is_empty() {
            return;
        }
        let mut shown: Vec<String> = items.iter().take(MAX_ITEMS).cloned().collect();
        if items.len() > MAX_ITEMS {
            shown.push(format!("{} more", items.len() - MAX_ITEMS));
        }
        let _ = writeln!(self.out, "{indent}- {label}: {}.", listed(&shown));
    }

    /// `- Label: text` for each authored string at `value`.
    fn each(&mut self, indent: &str, label: &str, value: Option<&Value>) {
        let items = strings(value);
        for item in items.iter().take(MAX_ITEMS) {
            let _ = writeln!(self.out, "{indent}- {label}: {}", sentence(&prose(item)));
        }
        more(&mut self.out, indent, items.len(), MAX_ITEMS);
    }

    // ------------------------------------------------------- Case framing

    /// The status line under the title: "**Final.** Closed as answered on
    /// DAY." or "**Draft.** …", then the case's framing as bullets: the
    /// objective when it differs from the title, decision relevance, scope,
    /// exclusions, the closure reason and reopen condition. Only what is
    /// recorded is listed.
    pub fn status_block(&mut self, title: &str) {
        let Some(case) = self.case_record() else {
            self.line("The case record is not included for this audience.");
            return;
        };
        let body = &case.body;
        let status = wire(lifecycle(case).unwrap_or("not_recorded"));
        let outcome = text_at(body, "closure_outcome").map(wire);
        if status == "closed" {
            let how = outcome.as_deref().map_or_else(
                || "Closed; no outcome is recorded".to_owned(),
                |word| format!("Closed as {}", vocab::phrase_or_word(Of::Outcome, word)),
            );
            let day = self
                .input
                .record_time(&case.header.recorded_at.to_string())
                .map(|time| format!(" on {}", time.chars().take(10).collect::<String>()))
                .unwrap_or_default();
            let _ = writeln!(self.out, "**Final.** {how}{day}.");
            if outcome.as_deref() == Some("inconclusive") {
                self.line(
                    "\nThis case is inconclusive: the recorded evidence did not settle its \
                     question, and nothing below is a settled answer.",
                );
            }
        } else {
            self.draft_banner(&status);
        }
        let mut lines: Vec<String> = Vec::new();
        if let Some(objective) = text_at(body, "objective").filter(|text| text.trim() != title) {
            lines.push(format!("- Objective: {}", sentence(&prose(objective))));
        }
        let caveats: Vec<String> = self
            .input
            .caveats(case)
            .iter()
            .map(|caveat| format!("- Caveat: {}", caveat.text()))
            .collect();
        if !caveats.is_empty() || !lines.is_empty() {
            self.out.push('\n');
        }
        for line in caveats.iter().chain(&lines) {
            let _ = writeln!(self.out, "{line}");
        }
    }

    /// The status line of a case that is not closed.
    ///
    /// Hook for bn-hs4l: the draft banner of ADR 0028 item 8 ("**Draft.** N
    /// steps stand between this and a final answer:", the numbered steps
    /// from the finishing rules of bn-2p6n, and "Next step:") replaces this
    /// one line. Everything after the status line stays as it is.
    pub fn draft_banner(&mut self, status: &str) {
        let state = vocab::phrase_or_word(Of::Case, status);
        let _ = writeln!(
            self.out,
            "**Draft.** The case is {}; what follows may change.",
            state.trim_end_matches('.').to_lowercase()
        );
    }

    /// The case's own facts that are not its answer: decision relevance,
    /// scope, exclusions and how it was closed. The appendix lists them
    /// under the case (bn-2n8v).
    pub fn case_facts(&self, case: &Record) -> Vec<String> {
        let body = &case.body;
        let status = wire(lifecycle(case).unwrap_or("not_recorded"));
        let outcome = text_at(body, "closure_outcome").map(wire);
        let mut lines: Vec<String> = Vec::new();
        if let Some(relevance) = text_at(body, "decision_relevance") {
            lines.push(format!(
                "- Decision relevance: {}",
                sentence(&prose(relevance))
            ));
        }
        if let Some(scope) = text_at(body, "scope") {
            lines.push(format!("- Scope: {}", sentence(&prose(scope))));
        }
        for exclusion in strings(body.get("exclusions")).iter().take(MAX_ITEMS) {
            lines.push(format!("- Excluded: {}", sentence(&prose(exclusion))));
        }
        if status == "closed" {
            lines.push(format!(
                "- Closure reason: {}",
                sentence(&or_not_recorded(text_at(body, "transition_reason")))
            ));
        }
        let closure = body.get("closure").filter(|value| !value.is_null());
        if let Some(closure) = closure {
            lines.push(format!(
                "- Reopen condition: {}",
                sentence(&or_not_recorded(text_at(closure, "reopen_condition")))
            ));
            let unresolved = self.cited_labels(closure.get("unresolved_questions"));
            if !unresolved.is_empty() {
                lines.push(format!("- Unresolved at closure: {}.", listed(&unresolved)));
            }
            if let Some(reason) = text_at(closure, "retrospective_waived") {
                lines.push(format!(
                    "- Retrospective waived: {}",
                    sentence(&prose(reason))
                ));
            }
        } else if outcome.is_some() {
            lines.push("- Reopen condition: not recorded.".to_owned());
        }
        lines
    }

    // ------------------------------------------------------------ Methods

    // ------------------------------------------------------- Observations

    // ------------------------------------------------------- Alternatives

    // -------------------------------------------------------- Conclusions

    /// One decision: its state, the choice, tradeoffs, consequences, reopen
    /// trigger, strongest contradiction and review.
    pub fn plain_decision(&mut self, record: &'a Record) {
        let body = &record.body;
        let what = self.title_sentence(record);
        self.plain_item("", record, &what);
        let i = "  ";
        let options = self.cited_labels(
            body.get("choice")
                .and_then(|choice| choice.get("option_ref")),
        );
        if options.is_empty() {
            let _ = writeln!(
                self.out,
                "{i}- Choice: {}.",
                text_at(body, "choice.kind")
                    .unwrap_or("unknown")
                    .replace('_', " ")
            );
        } else {
            self.label_line(i, "Chose", &options);
        }
        self.each(i, "Tradeoff", body.get("tradeoffs"));
        self.each(i, "Consequence", body.get("consequences"));
        if let Some(expected) = text_at(body, "expected_outcome") {
            let _ = writeln!(
                self.out,
                "{i}- Expected outcome: {}",
                sentence(&prose(expected))
            );
        }
        let _ = writeln!(
            self.out,
            "{i}- Reopen trigger: {}",
            sentence(&or_not_recorded(text_at(body, "reopen_trigger")))
        );
        for (label, path) in [
            ("Check when", "check_when"),
            ("Change reason", "change_reason"),
        ] {
            if let Some(text) = text_at(body, path) {
                let _ = writeln!(self.out, "{i}- {label}: {}", sentence(&prose(text)));
            }
        }
        self.plain_contradiction(i, record);
        self.plain_review(i, record);
    }

    /// `## Decisions`, when any is included.
    pub fn plain_decisions(&mut self) {
        let decisions = self.records(&[Kind::Decision]);
        if decisions.is_empty() {
            return;
        }
        self.plain_heading("Decisions");
        for decision in decisions.iter().take(MAX_LISTED) {
            self.plain_decision(decision);
        }
        more(&mut self.out, "", decisions.len(), MAX_LISTED);
    }

    /// The validating or accepting review in one line: how separate it was
    /// from the work and its verdict, then the reviewer's caveats.
    fn plain_review(&mut self, indent: &str, record: &Record) {
        let decision = record.header.id.kind() == Kind::Decision;
        let Some(reference) = refs(record.body.get("review_ref")).first().copied() else {
            let _ = writeln!(
                self.out,
                "{indent}- Review: none accepted {}.",
                if decision {
                    "it, so the choice is not accepted"
                } else {
                    "it, so it is not validated"
                }
            );
            return;
        };
        let Some(review) = self.shown(reference.id) else {
            let _ = writeln!(self.out, "{indent}- Review: not listed.");
            return;
        };
        let body = &review.body;
        let isolation = text_at(body, "context_isolation").map_or_else(
            || "how separate it was from the work is not recorded".to_owned(),
            |word| vocab::phrase_or_word(Of::Isolation, word),
        );
        let mut line = format!("{indent}- Reviewed in {}: {isolation}", self.label(review));
        if let Some(verdict) = text_at(body, "verdict") {
            let _ = write!(line, "; it {}", vocab::phrase_or_word(Of::Verdict, verdict));
        }
        line.push('.');
        let state = self.state_words(review);
        if !state.is_empty() {
            let _ = write!(line, " {state}");
        }
        let _ = writeln!(self.out, "{line}");
        self.caveats(review, &format!("{indent}  "));
        for caveat in strings(body.get("caveats")).iter().take(MAX_ITEMS) {
            let _ = writeln!(
                self.out,
                "{indent}  - Reviewer's caveat: {}",
                sentence(&prose(caveat))
            );
        }
    }

    /// The strongest included open objection on the record or its basis,
    /// critical first; nothing when there is none. A plain body has no
    /// fallback to the first contradicting record: the account rows and
    /// "Recorded against it" already name every one.
    fn plain_contradiction(&mut self, indent: &str, record: &Record) {
        let mut open =
            objection_policy::relevant_open_objections(self.state(), record).unwrap_or_default();
        open.retain(|objection| self.shown(objection.objection_ref.id).is_some());
        open.sort_by_key(|objection| {
            (
                objection.severity != ObjectionSeverity::Critical,
                objection.objection_ref.id,
            )
        });
        if let Some(strongest) = open.first() {
            let mut line = format!(
                "{indent}- Strongest contradiction: {}, {} and open",
                self.id_text(strongest.objection_ref.id),
                wire_word(&strongest.severity)
            );
            if strongest.subject_ref.id != record.header.id
                && self.shown(strongest.subject_ref.id).is_some()
            {
                let _ = write!(line, ", against {}", self.id_text(strongest.subject_ref.id));
            }
            let _ = writeln!(
                self.out,
                "{line}: {}",
                sentence(&statement(&strongest.statement))
            );
            if let Some(objection) = self.shown(strongest.objection_ref.id) {
                self.caveats(objection, &format!("{indent}  "));
            }
            if open.len() > 1 {
                let _ = writeln!(
                    self.out,
                    "{indent}  - {} more open objection{} on this record or its basis.",
                    open.len() - 1,
                    if open.len() == 2 { "" } else { "s" }
                );
            }
        }
    }

    /// The label of an account's hypothesis, or a record of its evidence,
    /// when it is shown.
    pub(super) fn shown_label(&self, id: &str) -> Option<String> {
        let id = id.parse::<Id>().ok()?;
        self.shown(id)?;
        Some(self.id_text(id))
    }

    // ---------------------------------------------------------- Human files

    /// `## Human files relied on`, when the report relies on any: each
    /// person-owned file as captured, and the records that rely on it. The
    /// digests, sizes and annotations are in the appendix.
    pub fn plain_human_files(&mut self, human: &[crate::export::human_files::Shown]) {
        if human.is_empty() {
            return;
        }
        self.plain_heading("Human files relied on");
        self.out
            .push_str("| File | Role | Owner | Copy | Relied on by |\n|---|---|---|---|---|\n");
        for item in human {
            let snapshot = &item.snapshot;
            let subjects: Vec<String> = item
                .subjects
                .iter()
                .map(|subject| self.id_text(subject.id))
                .collect();
            let _ = writeln!(
                self.out,
                "| {} | {} | {} | {} | {} |",
                code(&snapshot.file.path),
                snapshot
                    .role()
                    .trim_start_matches("human_")
                    .replace('_', " "),
                code(&snapshot.file.owner),
                item.member.as_ref().map_or_else(
                    |reason| (*reason).to_owned(),
                    |_| "copied beside this report".to_owned()
                ),
                if subjects.is_empty() {
                    "none included".to_owned()
                } else {
                    listed(&subjects)
                }
            );
        }
    }

    // ---------------------------------------------------------- Open issues
}

#[cfg(test)]
mod tests {
    use investigation_core::{
        basis::MembershipRule,
        case::{CaseClosureOutcome, CaseLifecycle, QuestionDisposition},
        evaluate::DecisionLifecycle,
        evidence::MeasurementValidity,
        explain::HypothesisLifecycle,
        freshness::{Freshness, Trigger},
        review::{
            AssessmentRelation, BlindspotVerdict, ConclusionStatus, ContextIsolation, Dependence,
            EffectiveDisposition, ObjectionStatus, ValidationVerdict,
        },
    };
    use investigation_view::vocab::{Of, phrase};
    use serde::Serialize;

    use super::{listed, sentence};

    /// The recorded word of a value: a unit variant's name, or the `kind`
    /// of a tagged one.
    fn word(value: &impl Serialize) -> String {
        match serde_json::to_value(value).unwrap() {
            serde_json::Value::String(word) => word,
            serde_json::Value::Object(map) => map["kind"].as_str().unwrap().to_owned(),
            other => panic!("{other}"),
        }
    }

    fn assert_phrased<T: Serialize + std::fmt::Debug>(of: Of, values: &[T]) {
        for value in values {
            assert!(
                phrase(of, &word(value)).is_some(),
                "{of:?} {value:?} has no phrase in investigation_view::vocab"
            );
        }
    }

    /// Every value of every core enum a report puts in words has a phrase
    /// in the one vocabulary. Each list is checked against an exhaustive
    /// match, so a new variant does not compile until it is listed here,
    /// and the test then fails until `vocab.rs` has its phrase.
    #[test]
    fn every_recorded_state_a_report_names_has_a_plain_phrase() {
        use ConclusionStatus as C;
        let _ = |v: C| match v {
            C::Candidate
            | C::ReviewReady
            | C::Validated
            | C::Rejected
            | C::Retracted
            | C::Superseded => {}
        };
        assert_phrased(
            Of::Conclusion,
            &[
                C::Candidate,
                C::ReviewReady,
                C::Validated,
                C::Rejected,
                C::Retracted,
                C::Superseded,
            ],
        );

        use HypothesisLifecycle as H;
        let _ = |v: H| match v {
            H::Proposed | H::Active | H::RejectedWithinScope | H::Retired => {}
        };
        assert_phrased(
            Of::Hypothesis,
            &[H::Proposed, H::Active, H::RejectedWithinScope, H::Retired],
        );

        use DecisionLifecycle as D;
        let _ = |v: D| match v {
            D::Proposed | D::Accepted | D::Superseded => {}
        };
        assert_phrased(Of::Decision, &[D::Proposed, D::Accepted, D::Superseded]);

        use QuestionDisposition as Q;
        let _ = |v: Q| match v {
            Q::Open | Q::Answered | Q::Inconclusive | Q::Deferred | Q::Superseded => {}
        };
        assert_phrased(
            Of::Question,
            &[
                Q::Open,
                Q::Answered,
                Q::Inconclusive,
                Q::Deferred,
                Q::Superseded,
            ],
        );

        use CaseLifecycle as L;
        let _ = |v: L| match v {
            L::Active | L::Paused | L::Closed => {}
        };
        assert_phrased(Of::Case, &[L::Active, L::Paused, L::Closed]);

        use CaseClosureOutcome as O;
        let _ = |v: O| match v {
            O::Answered | O::Chosen | O::Inconclusive | O::Abandoned | O::Superseded => {}
        };
        assert_phrased(
            Of::Outcome,
            &[
                O::Answered,
                O::Chosen,
                O::Inconclusive,
                O::Abandoned,
                O::Superseded,
            ],
        );

        use EffectiveDisposition as E;
        let _ = |v: E| match v {
            E::Current | E::NeedsReview | E::Disputed | E::Conditional => {}
        };
        assert_phrased(
            Of::Effective,
            &[E::Current, E::NeedsReview, E::Disputed, E::Conditional],
        );

        use Freshness as F;
        let _ = |v: F| match v {
            F::Current | F::NeedsReview | F::Disputed => {}
        };
        assert_phrased(Of::Freshness, &[F::Current, F::NeedsReview, F::Disputed]);

        use ValidationVerdict as V;
        let _ = |v: V| match v {
            V::Supports | V::Objects | V::Inconclusive => {}
        };
        assert_phrased(Of::Verdict, &[V::Supports, V::Objects, V::Inconclusive]);
        use BlindspotVerdict as B;
        let _ = |v: B| match v {
            B::GapsIdentified | B::NoGapIdentifiedWithinScope | B::Inconclusive => {}
        };
        assert_phrased(
            Of::Verdict,
            &[
                B::GapsIdentified,
                B::NoGapIdentifiedWithinScope,
                B::Inconclusive,
            ],
        );

        use ContextIsolation as I;
        let _ = |v: I| match v {
            I::SameSessionSelfReview
            | I::FreshContextUnblinded
            | I::FreshContextBlinded
            | I::ExternalEvidenceBacked => {}
        };
        assert_phrased(
            Of::Isolation,
            &[
                I::SameSessionSelfReview,
                I::FreshContextUnblinded,
                I::FreshContextBlinded,
                I::ExternalEvidenceBacked,
            ],
        );

        use Dependence as P;
        let _ = |v: P| match v {
            P::Shared | P::PartlyShared | P::IndependentOnStatedDimensions | P::Unknown => {}
        };
        assert_phrased(
            Of::Dependence,
            &[
                P::Shared,
                P::PartlyShared,
                P::IndependentOnStatedDimensions,
                P::Unknown,
            ],
        );

        use MeasurementValidity as M;
        let _ = |v: M| match v {
            M::Unknown | M::Valid | M::Invalid | M::Partial => {}
        };
        assert_phrased(
            Of::Validity,
            &[M::Unknown, M::Valid, M::Invalid, M::Partial],
        );

        use ObjectionStatus as J;
        let _ = |v: J| match v {
            J::Open | J::Resolved | J::Withdrawn => {}
        };
        assert_phrased(Of::Objection, &[J::Open, J::Resolved, J::Withdrawn]);

        use AssessmentRelation as R;
        let _ = |v: R| match v {
            R::Supports | R::Contradicts | R::NonDiagnostic | R::Inconclusive => {}
        };
        assert_phrased(
            Of::Relation,
            &[
                R::Supports,
                R::Contradicts,
                R::NonDiagnostic,
                R::Inconclusive,
            ],
        );

        use Trigger as T;
        let triggers = [
            T::Withdrawn,
            T::Retracted,
            T::Retired,
            T::Rejected,
            T::Superseded,
            T::MaterialRevision,
            T::InvalidMeasurement,
            T::ValidityLowered {
                from: M::Valid,
                to: M::Partial,
            },
            T::AvailabilityRemoved,
            T::ExternalMismatch,
            T::SourceConcern { dimensions: vec![] },
            T::AssumptionDisposition {
                from: None,
                to: None,
            },
            T::CriticalObjection,
            T::MembershipChanged {
                rule: MembershipRule::OpenObjections,
            },
            T::ObjectionRaisedAfterReview,
            T::BasisExpanded,
            T::RivalReopened,
            T::ContraryAssessment,
            T::CheckSetChanged,
            T::MissingDependency,
            T::CircularBasis,
            T::UnreadableBasis,
        ];
        for trigger in &triggers {
            match trigger {
                T::Withdrawn
                | T::Retracted
                | T::Retired
                | T::Rejected
                | T::Superseded
                | T::MaterialRevision
                | T::InvalidMeasurement
                | T::ValidityLowered { .. }
                | T::AvailabilityRemoved
                | T::ExternalMismatch
                | T::SourceConcern { .. }
                | T::AssumptionDisposition { .. }
                | T::CriticalObjection
                | T::MembershipChanged { .. }
                | T::ObjectionRaisedAfterReview
                | T::BasisExpanded
                | T::RivalReopened
                | T::ContraryAssessment
                | T::CheckSetChanged
                | T::MissingDependency
                | T::CircularBasis
                | T::UnreadableBasis => {}
            }
        }
        assert_phrased(Of::Trigger, &triggers);
    }

    #[test]
    fn authored_text_becomes_a_sentence_and_labels_a_list() {
        assert_eq!(sentence("One job in one log"), "One job in one log.");
        assert_eq!(sentence("Is it?"), "Is it?");
        assert_eq!(sentence("cut at a word\u{2026}"), "cut at a word\u{2026}");
        assert_eq!(listed(&[]), "");
        assert_eq!(listed(&["A".to_owned()]), "A");
        assert_eq!(
            listed(&["A".to_owned(), "B".to_owned(), "C".to_owned()]),
            "A, B and C"
        );
    }
}
