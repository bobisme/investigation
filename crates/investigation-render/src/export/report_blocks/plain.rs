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
fn capital(text: &str) -> String {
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
    fn title_sentence(&self, record: &Record) -> String {
        sentence(
            &self
                .input
                .title(record)
                .unwrap_or_else(|| "Untitled".to_owned()),
        )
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

    /// A cited record's state as a parenthesis after its label, or nothing.
    fn noted(&self, record: &Record) -> String {
        let words = self.state_words(record);
        if words.is_empty() {
            String::new()
        } else {
            format!(" ({})", words.trim_end_matches('.'))
        }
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
            let state = vocab::phrase_or_word(Of::Case, &status);
            let _ = writeln!(
                self.out,
                "**Draft.** The case is {}; what follows may change.",
                state.trim_end_matches('.').to_lowercase()
            );
        }
        let mut lines: Vec<String> = Vec::new();
        if let Some(objective) = text_at(body, "objective").filter(|text| text.trim() != title) {
            lines.push(format!("- Objective: {}", sentence(&prose(objective))));
        }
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

    /// `## Questions`, unless the case has one question whose wording is the
    /// title and whose recorded answer, if any, is an answer's statement.
    pub fn plain_questions(&mut self, title: &str) {
        let questions = self.records(&[Kind::Question]);
        let statements: Vec<&str> = self
            .records(&[Kind::Conclusion])
            .into_iter()
            .filter_map(|conclusion| text_at(&conclusion.body, "statement"))
            .collect();
        let restated = |question: &Record| {
            self.input.title(question).as_deref() == Some(title)
                && text_at(&question.body, "answer")
                    .is_none_or(|answer| statements.contains(&answer))
                && text_at(&question.body, "context").is_none()
        };
        if questions.is_empty() || (questions.len() == 1 && restated(questions[0])) {
            return;
        }
        self.plain_heading("Questions");
        for question in questions.iter().take(MAX_LISTED) {
            let what = self.title_sentence(question);
            self.plain_item("", question, &what);
            if let Some(answer) = text_at(&question.body, "answer") {
                let _ = writeln!(
                    self.out,
                    "  - Recorded answer: {}",
                    sentence(&statement(answer))
                );
            }
            if let Some(context) = text_at(&question.body, "context") {
                let _ = writeln!(self.out, "  - Context: {}", sentence(&prose(context)));
            }
        }
        more(&mut self.out, "", questions.len(), MAX_LISTED);
    }

    // ------------------------------------------------------------ Methods

    /// `## Methods`: plans and runs, when any is recorded.
    pub fn plain_methods(&mut self) {
        let inquiries = self.records(&[Kind::Inquiry]);
        let runs = self.records(&[Kind::Run]);
        if inquiries.is_empty() && runs.is_empty() {
            return;
        }
        self.plain_heading("Methods");
        for inquiry in inquiries.iter().take(MAX_LISTED) {
            let what = self.title_sentence(inquiry);
            self.plain_item("", inquiry, &what);
            let body = &inquiry.body;
            let title = self.input.title(inquiry);
            for (label, path) in [("Purpose", "purpose"), ("Method", "method")] {
                if let Some(text) =
                    text_at(body, path).filter(|text| Some(*text) != title.as_deref())
                {
                    let _ = writeln!(self.out, "  - {label}: {}", sentence(&prose(text)));
                }
            }
            self.each("  ", "Control", body.get("controls"));
            self.each("  ", "Limit", body.get("limits"));
            self.each(
                "  ",
                "Desired observation",
                body.get("desired_observations"),
            );
        }
        more(&mut self.out, "", inquiries.len(), MAX_LISTED);
        for run in runs.iter().take(MAX_LISTED) {
            self.plain_run("", run);
        }
        more(&mut self.out, "", runs.len(), MAX_LISTED);
    }

    /// One run: what it found in words, then its intent, environment,
    /// changed variables, measurement fields, flags and observations.
    pub fn plain_run(&mut self, indent: &str, record: &'a Record) {
        let body = &record.body;
        let word = |path: &str| text_at(body, path).unwrap_or("unknown").replace('_', " ");
        let validity = word("evidence_validity");
        let mut what = format!(
            "{} Execution {}; evidence {}; evidence validity {}",
            self.title_sentence(record),
            word("execution_status"),
            word("evidence_completeness"),
            validity
        );
        if validity == "invalid" {
            what.push_str("; its results must not ground claims");
        }
        what.push('.');
        self.plain_item(indent, record, &what);
        let inner = format!("{indent}  ");
        let title = self.input.title(record);
        if let Some(intent) =
            text_at(body, "intent.intent").filter(|text| Some(*text) != title.as_deref())
        {
            let _ = writeln!(self.out, "{inner}- Intent: {}", sentence(&prose(intent)));
        }
        let plans = self.cited_labels(body.get("intent").and_then(|intent| intent.get("plan_ref")));
        self.label_line(&inner, "Carries out", &plans);
        if let Some(environment) = text_at(body, "environment") {
            let _ = writeln!(
                self.out,
                "{inner}- Environment: {}",
                sentence(&prose(environment))
            );
        }
        let changed: Vec<String> = self
            .changed_variables(record)
            .iter()
            .take(MAX_ITEMS)
            .map(|variable| prose(variable))
            .collect();
        if !changed.is_empty() {
            let _ = writeln!(
                self.out,
                "{inner}- Variables changed: {}",
                changed.join("; ")
            );
        }
        if let Some(repetition) = measurement_fields::recorded_repetition(body) {
            let _ = writeln!(
                self.out,
                "{inner}- Repetition series: {}",
                code(&repetition.series)
            );
        }
        self.measurement(&inner, record);
        self.flags(&inner, record);
        let produced: Vec<String> = self
            .produced(record)
            .iter()
            .map(|observation| format!("{}{}", self.label(observation), self.noted(observation)))
            .collect();
        self.label_line(&inner, "Observations from this run", &produced);
    }

    // ------------------------------------------------------- Observations

    /// `## Original observations`, when any is included.
    pub fn plain_observations(&mut self) {
        let observations = self.records(&[Kind::Observation]);
        if observations.is_empty() {
            return;
        }
        self.plain_heading("Original observations");
        for observation in observations.iter().take(MAX_LISTED) {
            self.plain_observation("", observation);
        }
        more(&mut self.out, "", observations.len(), MAX_LISTED);
    }

    /// One observation: its statement or value, its state, the file and
    /// lines it cites with its quote as a bounded inert block, and its
    /// recorded limits. Validity, evidence kind, extraction method and the
    /// records behind the file are in the appendix.
    pub fn plain_observation(&mut self, indent: &str, record: &'a Record) {
        let Some(body) = observation_body(record) else {
            let label = self.label(record);
            let _ = writeln!(
                self.out,
                "{indent}- {label}: the stored body cannot be read as an observation; nothing more is shown."
            );
            self.caveats(record, &format!("{indent}  "));
            return;
        };
        let what = match &body.value {
            ObservationValue::Text { statement: text } => sentence(&statement(text)),
            ObservationValue::Measurement { value, unit } => {
                format!("Measured {} {}.", code(value.as_str()), code(unit))
            }
            ObservationValue::Binary { description, .. } => format!(
                "A binary value: {}",
                sentence(&or_not_recorded(description.as_deref()))
            ),
        };
        self.plain_item(indent, record, &what);
        let inner = format!("{indent}  ");
        match &body.basis {
            ObservationBasis::Source { text_quote, .. } => {
                let cite = self.cite(record);
                match text_quote
                    .exact
                    .as_deref()
                    .filter(|exact| !exact.is_empty())
                {
                    Some(exact) => {
                        let (shown, cut) = bounded_excerpt(exact);
                        let _ = writeln!(self.out, "{inner}- {cite}:\n");
                        self.out
                            .push_str(&fenced_block(&shown, &format!("{inner}  ")));
                        if cut {
                            let _ = writeln!(
                                self.out,
                                "\n{inner}  Quote cut at {EXCERPT_CHARS} characters or \
                                 {EXCERPT_LINES} lines; the citation names the full span."
                            );
                        }
                        self.out.push('\n');
                    }
                    None => {
                        let _ = writeln!(self.out, "{inner}- {cite}.");
                    }
                }
            }
            ObservationBasis::Assertion { assertion, .. } => {
                let _ = writeln!(
                    self.out,
                    "{inner}- Not source-backed: an attributed assertion: {}",
                    sentence(&prose(assertion))
                );
            }
        }
        if !body.variables_changed.is_empty() {
            let changed: Vec<String> = body
                .variables_changed
                .iter()
                .take(MAX_ITEMS)
                .map(|variable| prose(variable))
                .collect();
            let _ = writeln!(
                self.out,
                "{inner}- Variables changed: {}",
                changed.join("; ")
            );
        }
        for limitation in body.limitations.iter().take(MAX_ITEMS) {
            let _ = writeln!(
                self.out,
                "{inner}- Limitation: {}",
                sentence(&prose(limitation))
            );
        }
        more(&mut self.out, &inner, body.limitations.len(), MAX_ITEMS);
        self.judgments(&inner, record);
        let runs = self.cited_labels(record.body.get("run_ref"));
        self.label_line(&inner, "From", &runs);
    }

    // ------------------------------------------------------- Alternatives

    /// `## Alternatives`: each explanation with what would rule it out and
    /// the assessments for and against it, then each option.
    pub fn plain_alternatives(&mut self) {
        let hypotheses = self.records(&[Kind::Hypothesis]);
        let options = self.records(&[Kind::Option]);
        if hypotheses.is_empty() && options.is_empty() {
            return;
        }
        self.plain_heading("Alternatives");
        let assessments = self.records(&[Kind::Assessment]);
        for hypothesis in hypotheses.iter().take(MAX_LISTED) {
            let what = self.title_sentence(hypothesis);
            self.plain_item("", hypothesis, &what);
            self.statement_if_cut("  ", hypothesis);
            let body = &hypothesis.body;
            if let Some(applicability) = text_at(body, "applicability") {
                let _ = writeln!(
                    self.out,
                    "  - Applies to: {}",
                    sentence(&prose(applicability))
                );
            }
            self.each("  ", "Would rule it out", body.get("possible_falsifiers"));
            let id = hypothesis.header.id.to_string();
            let judged: Vec<&Record> = assessments
                .iter()
                .copied()
                .filter(|assessment| text_at(&assessment.body, "subject_ref.id") == Some(&id))
                .collect();
            for assessment in judged.iter().take(MAX_ITEMS) {
                let relation = vocab::phrase_or_word(
                    Of::Relation,
                    text_at(&assessment.body, "relation").unwrap_or("unknown"),
                );
                let reason = text_at(&assessment.body, "rationale").map_or_else(
                    || "rationale not recorded.".to_owned(),
                    |text| sentence(&prose(text)),
                );
                let state = self.state_words(assessment);
                let mut line = format!("  - {relation} ({}): {reason}", self.label(assessment));
                if !state.is_empty() {
                    let _ = write!(line, " {state}");
                }
                let _ = writeln!(self.out, "{line}");
                self.caveats(assessment, "    ");
            }
            more(&mut self.out, "  ", judged.len(), MAX_ITEMS);
        }
        more(&mut self.out, "", hypotheses.len(), MAX_LISTED);
        for option in options.iter().take(MAX_LISTED) {
            let what = self.title_sentence(option);
            self.plain_item("", option, &what);
            if let Some(reason) = text_at(&option.body, "reason") {
                let _ = writeln!(self.out, "  - Reason: {}", sentence(&prose(reason)));
            }
        }
        more(&mut self.out, "", options.len(), MAX_LISTED);
    }

    // -------------------------------------------------------- Conclusions

    /// `## Supported conclusions`, when any is included.
    pub fn plain_conclusions(&mut self) {
        let conclusions = self.records(&[Kind::Conclusion]);
        if conclusions.is_empty() {
            return;
        }
        self.plain_heading("Supported conclusions");
        for conclusion in conclusions.iter().take(MAX_LISTED) {
            self.plain_conclusion(conclusion);
        }
        more(&mut self.out, "", conclusions.len(), MAX_LISTED);
    }

    /// One conclusion with every element §15.3 names, in plain words. Its
    /// confidence, likelihood, claim form and reviewed basis digest are in
    /// the appendix.
    pub fn plain_conclusion(&mut self, record: &'a Record) {
        let body = &record.body;
        let claim = text_at(body, "statement")
            .filter(|text| !text.trim().is_empty())
            .map_or_else(
                || self.title_sentence(record),
                |text| sentence(&statement(text)),
            );
        self.plain_item("", record, &format!("**{claim}**"));
        let i = "  ";
        let _ = writeln!(
            self.out,
            "{i}- Scope: {} Significance: {}",
            sentence(&or_not_recorded(text_at(body, "scope"))),
            sentence(&or_not_recorded(text_at(body, "significance")))
        );
        self.plain_review(i, record);
        let evidence = self.cited_labels(body.get("support_refs"));
        if evidence.is_empty() {
            let _ = writeln!(self.out, "{i}- Evidence: none cited.");
        } else {
            self.label_line(i, "Evidence", &evidence);
        }
        // What it confirms, rules out and what would change it (ADR 0029),
        // derived once by `investigation_view::account`.
        let account = self.account(record).unwrap_or_default();
        self.plain_account(i, &account);
        // A rival named in `contradiction_refs` is listed above; the rest is
        // recorded against the claim.
        let against: Vec<String> = refs(body.get("contradiction_refs"))
            .into_iter()
            .filter(|reference| reference.id.kind() != Kind::Hypothesis)
            .filter_map(|reference| {
                let record = self.shown(reference.id)?;
                Some(format!(
                    "{}{}",
                    self.id_text(reference.id),
                    self.noted(record)
                ))
            })
            .collect();
        self.label_line(i, "Recorded against it", &against);
        self.plain_contradiction(i, record);
        if let Some(text) = text_at(body, "uncertainty") {
            let _ = writeln!(
                self.out,
                "{i}- Stated uncertainty: {}",
                sentence(&prose(text))
            );
        }
        let caveats = strings(body.get("caveats"));
        if caveats.is_empty() {
            let _ = writeln!(self.out, "{i}- Recorded caveat: none.");
        }
        self.each(i, "Recorded caveat", body.get("caveats"));
        self.plain_would_change(i, &account);
        self.plain_dissent(i, record);
        self.plain_causal(i, record);
    }

    /// The recorded causal account: each named cause with its role, then
    /// the causal test's readings before the change, with it and with it
    /// undone, and the failure boundary.
    fn plain_causal(&mut self, indent: &str, record: &Record) {
        let body = &record.body;
        for factor in body["causal_factors"]
            .as_array()
            .into_iter()
            .flatten()
            .take(MAX_ITEMS)
        {
            let Some(reference) = refs(factor.get("hypothesis_ref")).first().copied() else {
                continue;
            };
            let Some(hypothesis) = self.shown(reference.id) else {
                continue;
            };
            let _ = writeln!(
                self.out,
                "{indent}- Named cause, {} (role {}): {}{}",
                self.id_text(reference.id),
                text_at(factor, "role")
                    .unwrap_or("unknown")
                    .replace('_', " "),
                self.title_sentence(hypothesis),
                {
                    let state = self.state_words(hypothesis);
                    if state.is_empty() {
                        String::new()
                    } else {
                        format!(" {state}")
                    }
                }
            );
            self.caveats(hypothesis, &format!("{indent}  "));
        }
        let Some(test) = body.get("causal_test").filter(|test| !test.is_null()) else {
            return;
        };
        let _ = writeln!(
            self.out,
            "{indent}- Causal test of {}:",
            code(text_at(test, "variable").unwrap_or("not recorded"))
        );
        let inner = format!("{indent}  ");
        for (label, key) in [
            ("Before the change", "baseline"),
            ("With the change", "treatment"),
            ("With the change undone", "reversal"),
        ] {
            let readings = self.cited_labels(test.get(key));
            self.label_line(&inner, label, &readings);
        }
        if let Some(boundary) = test.get("failure_boundary").filter(|b| !b.is_null()) {
            let _ = writeln!(
                self.out,
                "{inner}- Fails at: {} {} {}.",
                text_at(boundary, "operator")
                    .unwrap_or("unknown")
                    .replace('_', " "),
                code(text_at(boundary, "value").unwrap_or_default()),
                code(text_at(boundary, "unit").unwrap_or_default())
            );
        }
    }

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
    fn shown_label(&self, id: &str) -> Option<String> {
        let id = id.parse::<Id>().ok()?;
        self.shown(id)?;
        Some(self.id_text(id))
    }

    /// `reason. Evidence: Observation 1 and Observation 3.`
    fn reasoning(&self, reason: &str, evidence: &[String]) -> String {
        let mut text = sentence(&or_not_recorded(Some(reason)));
        let shown: Vec<String> = evidence
            .iter()
            .filter_map(|id| self.shown_label(id))
            .collect();
        if !shown.is_empty() {
            let _ = write!(text, " Evidence: {}.", listed(&shown));
        }
        text
    }

    /// What the conclusion confirms, the rivals it rules out with why, the
    /// rivals it names against itself and the live rivals of its question
    /// it leaves unaddressed (ADR 0029). A withheld hypothesis is left out:
    /// the export policy gives the conclusion its fixed caveat.
    fn plain_account(&mut self, indent: &str, account: &ConclusionAccount) {
        let rows = account
            .confirmed
            .iter()
            .map(|explanation| ("Confirms", explanation))
            .chain(
                account
                    .ruled_out
                    .iter()
                    .map(|explanation| ("Rules out", explanation)),
            )
            .chain(
                account
                    .named_against
                    .iter()
                    .map(|explanation| ("Does not rule out", explanation)),
            )
            .chain(
                account
                    .unaddressed
                    .iter()
                    .map(|explanation| ("Does not address", explanation)),
            );
        let inner = format!("{indent}  ");
        for (label, explanation) in rows.take(MAX_ITEMS) {
            let Some(name) = self.shown_label(&explanation.id) else {
                continue;
            };
            // A rival ruled out by this answer whose own record is still
            // open says so: the answer rules it out, the record does not.
            let state = if label == "Rules out" && explanation.live() {
                "The explanation itself is still open.".to_owned()
            } else {
                capital(&sentence(&investigation_view::account::lifecycle_words(
                    &explanation.lifecycle,
                )))
            };
            let _ = writeln!(
                self.out,
                "{indent}- {label} {name}: {} {state}",
                sentence(&statement(&explanation.statement)),
            );
            if let Some(hypothesis) = explanation
                .id
                .parse::<Id>()
                .ok()
                .and_then(|id| self.shown(id))
            {
                self.caveats(hypothesis, &inner);
            }
            if let Some(disposition) = &explanation.disposition {
                let _ = writeln!(
                    self.out,
                    "{inner}- Set aside because: {}",
                    self.reasoning(&disposition.reason, &disposition.evidence)
                );
            }
            let reasons = if label == "Confirms" {
                &explanation.support
            } else {
                &explanation.against
            };
            let side = if label == "Confirms" {
                "For it"
            } else {
                "Against it"
            };
            for reasoning in reasons.iter().take(MAX_ITEMS) {
                let assessment = self
                    .shown_label(&reasoning.assessment)
                    .map_or_else(String::new, |name| format!(" ({name})"));
                let _ = writeln!(
                    self.out,
                    "{inner}- {side}{assessment}: {}",
                    self.reasoning(&reasoning.reason, &reasoning.evidence)
                );
            }
        }
    }

    /// What would change the claim (ADR 0029): its own statements, what
    /// would change its confidence, and the falsifiers of the explanations
    /// it confirms. Always shown, "not recorded" when empty (ADR 0028 item
    /// 2.6).
    fn plain_would_change(&mut self, indent: &str, account: &ConclusionAccount) {
        if account.would_change.is_empty() {
            let _ = writeln!(self.out, "{indent}- Would change it: not recorded.");
        }
        for change in account.would_change.iter().take(MAX_ITEMS) {
            let text = match &change.source {
                ChangeSource::Falsifier { hypothesis } => match self.shown_label(hypothesis) {
                    Some(name) => format!(
                        "{} (falsifier of {name}).",
                        prose(&change.text).trim_end_matches('.')
                    ),
                    None => sentence(&prose(&change.text)),
                },
                _ => sentence(&prose(&change.text)),
            };
            let _ = writeln!(self.out, "{indent}- Would change it: {text}");
        }
        more(&mut self.out, indent, account.would_change.len(), MAX_ITEMS);
    }

    /// Other included reviews of the record and the objections to it, one
    /// line each.
    fn plain_dissent(&mut self, indent: &str, record: &Record) {
        let id = record.header.id;
        let validating = refs(record.body.get("review_ref")).first().map(|r| r.id);
        let reviews: Vec<&'a Record> = self
            .input
            .notes
            .naming_subject(Kind::Review, id)
            .iter()
            .copied()
            .filter(|review| Some(review.header.id) != validating && self.input.includes(review))
            .collect();
        let objections: Vec<&'a Record> = self
            .input
            .notes
            .naming_subject(Kind::Objection, id)
            .iter()
            .copied()
            .filter(|objection| self.input.includes(objection))
            .collect();
        for review in reviews.iter().take(MAX_ITEMS) {
            let kind = text_at(&review.body, "kind")
                .unwrap_or("unknown")
                .replace('_', " ");
            let mut what = format!("a {kind} review");
            if let Some(verdict) = text_at(&review.body, "verdict") {
                let _ = write!(
                    what,
                    " that {}",
                    vocab::phrase_or_word(Of::Verdict, verdict)
                );
            }
            what.push('.');
            let label = self.label(review);
            let state = self.state_words(review);
            let _ = writeln!(
                self.out,
                "{indent}- Other review, {label}: {what}{}",
                if state.is_empty() {
                    String::new()
                } else {
                    format!(" {state}")
                }
            );
            self.caveats(review, &format!("{indent}  "));
        }
        more(&mut self.out, indent, reviews.len(), MAX_ITEMS);
        for objection in objections.iter().take(MAX_ITEMS) {
            let severity = text_at(&objection.body, "severity")
                .unwrap_or("unknown")
                .replace('_', " ");
            let label = self.label(objection);
            let _ = writeln!(
                self.out,
                "{indent}- Objection, {label}, {severity}: {} {}",
                sentence(&whole_or_not_recorded(text_at(
                    &objection.body,
                    "statement"
                ))),
                self.state_words(objection)
            );
            self.caveats(objection, &format!("{indent}  "));
        }
        more(&mut self.out, indent, objections.len(), MAX_ITEMS);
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

    /// `## Open issues`, when anything is open: questions, objections,
    /// records that need review, are disputed or hold on conditions, and
    /// what the retrospective records as still unknown.
    pub fn plain_open_issues(&mut self) {
        let mut lines = String::new();
        std::mem::swap(&mut lines, &mut self.out);
        for question in self
            .records(&[Kind::Question])
            .into_iter()
            .filter(|question| {
                matches!(
                    text_at(&question.body, "disposition"),
                    Some("open" | "deferred")
                )
            })
        {
            let what = self.title_sentence(question);
            self.plain_item("", question, &what);
        }
        for objection in self
            .records(&[Kind::Objection])
            .into_iter()
            .filter(|objection| lifecycle(objection) == Some("open"))
        {
            let severity = text_at(&objection.body, "severity")
                .unwrap_or("unknown")
                .replace('_', " ");
            let what = format!(
                "{severity}: {}",
                sentence(&whole_or_not_recorded(text_at(
                    &objection.body,
                    "statement"
                )))
            );
            self.plain_item("", objection, &what);
        }
        let unsettled: Vec<&'a Record> = self
            .records(&[
                Kind::Conclusion,
                Kind::Decision,
                Kind::Assessment,
                Kind::Comparison,
            ])
            .into_iter()
            .filter(|record| self.unsettled(record))
            .collect();
        for record in unsettled {
            let what = self.title_sentence(record);
            self.plain_item("", record, &what);
        }
        for retrospective in self.current_retrospectives() {
            let unknowns = strings(retrospective.body.get("residual_unknowns"));
            for unknown in unknowns.iter().take(MAX_ITEMS) {
                let _ = writeln!(self.out, "- Still unknown: {}", sentence(&prose(unknown)));
            }
            more(&mut self.out, "", unknowns.len(), MAX_ITEMS);
            if !unknowns.is_empty() {
                self.caveats(retrospective, "  ");
            }
        }
        std::mem::swap(&mut lines, &mut self.out);
        if !lines.is_empty() {
            self.plain_heading("Open issues");
            self.out.push_str(&lines);
        }
    }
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
