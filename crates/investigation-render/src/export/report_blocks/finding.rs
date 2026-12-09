//! The finding-first parts of an analysis report (ADR 0028, bn-3m2y). Pure.
//!
//! An analysis report reuses the case report's answer blocks
//! (`report_blocks::answer`), called "Finding" there, with three parts of
//! its own: "Measurements" in place of "Evidence" (one table row per
//! measurement a finding rests on, baseline first, with what the run
//! changed, the value, the effective validity and the window; how each was
//! read and its limitations under the table), "Reproduce" (the run
//! environments, the producer runs and the plan's method and controls),
//! and "Uncertainty and what would change this" in place of "Caveats and
//! what would change this". A finding whose measurements are all invalid
//! says so in bold under its table: a partial or failed run cannot be
//! mistaken for proof (plan 1.2).
//!
//! After the findings: "Runs that are not evidence" (every invalid, failed,
//! crashed or incomplete run, cited or not), "Other measurements" (the
//! measurements no finding uses) and "Decisions" in one line each.

use investigation_core::evidence::MeasurementValidity;
use investigation_view::vocab::{self, Of};

use super::answer::{open_ended, quoted_place};
use super::plain::{capital, listed, sentence};
use super::*;
use crate::export::decision_record::chosen_id;

/// Characters of a run's name in a table cell.
/// A run's name is a title and is never cut short in practice; the bound
/// only keeps a hostile one from breaking the table.
const NAME_CHARS: usize = 400;

/// Environment keys whose value is shown bare, in this order, before the
/// others.
const BARE_KEYS: [&str; 4] = ["machine", "host", "workload", "workload_mix"];

/// A run that is not evidence, as its line shows it.
struct SetAside {
    name: String,
    values: Vec<String>,
    issues: String,
    reasons: String,
    changed: Vec<String>,
    tail: String,
    caveats: String,
}

/// What the runs of some observations changed, each once, as code.
fn changed_in(observations: &[&Record]) -> Vec<String> {
    let mut changed: Vec<String> = Vec::new();
    for observation in observations {
        let Some(body) = observation_body(observation) else {
            continue;
        };
        for variable in &body.variables_changed {
            let text = code(variable);
            if !changed.contains(&text) {
                changed.push(text);
            }
        }
    }
    changed
}

/// Names as one phrase: "control-short and optimization-a-short latency
/// captures" when they end in the same words, else listed.
fn together(names: &[String]) -> String {
    let [first, rest @ ..] = names else {
        return String::new();
    };
    if rest.is_empty() {
        return first.clone();
    }
    let words: Vec<Vec<&str>> = names.iter().map(|name| name.split(' ').collect()).collect();
    let shortest = words.iter().map(Vec::len).min().unwrap_or(0);
    let mut shared = 0;
    while shared + 1 < shortest
        && words
            .iter()
            .all(|each| each[each.len() - 1 - shared] == words[0][words[0].len() - 1 - shared])
    {
        shared += 1;
    }
    if shared == 0 {
        return listed(names);
    }
    let heads: Vec<String> = words
        .iter()
        .map(|each| each[..each.len() - shared].join(" "))
        .collect();
    let tail = words[0][words[0].len() - shared..].join(" ");
    format!("{} {tail}s", listed(&heads))
}

/// One measurement in a finding's table.
struct Row<'a> {
    observation: &'a Record,
    body: ObservationBody,
    name: String,
    validity: MeasurementValidity,
}

/// A recorded run environment as key and value pairs, when it is a JSON
/// object of scalars.
fn environment(run: &Record) -> Option<BTreeMap<String, String>> {
    let text = text_at(&run.body, "environment")?;
    let value: Value = serde_json::from_str(text).ok()?;
    value
        .as_object()?
        .iter()
        .map(|(key, value)| {
            let text = match value {
                Value::String(text) => text.clone(),
                Value::Number(number) => number.to_string(),
                Value::Bool(flag) => flag.to_string(),
                _ => return None,
            };
            Some((key.clone(), text))
        })
        .collect()
}

/// One environment setting in words: a bare value for a machine or a
/// workload, "30 s warm-up" for a key in seconds, else "key `value`".
fn setting(key: &str, value: &str) -> String {
    if BARE_KEYS.contains(&key) {
        return prose(value);
    }
    if let Some(stem) = key.strip_suffix("_s") {
        let stem = if stem == "warmup" {
            "warm-up".to_owned()
        } else {
            stem.replace('_', " ")
        };
        return format!("{} s {stem}", prose(value));
    }
    format!("{} {}", key.replace('_', " "), code(value))
}

/// Settings in reading order: bare keys first, the rest by name.
fn ordered(keys: impl Iterator<Item = String>) -> Vec<String> {
    let mut keys: Vec<String> = keys.collect();
    keys.sort_by_key(|key| {
        (
            BARE_KEYS
                .iter()
                .position(|bare| *bare == key)
                .unwrap_or(BARE_KEYS.len()),
            key.clone(),
        )
    });
    keys.dedup();
    keys
}

/// A sentence as a clause inside another: no final full stop, and a lower
/// first letter unless the word is an acronym.
fn clause(text: &str) -> String {
    let text = open_ended(text.trim());
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if !second.is_uppercase() => {
            format!("{}{}", first.to_lowercase(), &text[first.len_utf8()..])
        }
        _ => text.to_owned(),
    }
}

impl<'a> Report<'_, 'a> {
    /// The body of an analysis report, between the status line and the
    /// appendix.
    pub fn findings_first(&mut self, title: &str) {
        self.findings = true;
        self.answer_first(title);
    }

    /// The observations a finding rests on: those it cites, then those its
    /// supporting assessments weigh, each once, in that order.
    pub(super) fn finding_observations(&self, conclusion: &Record) -> Vec<&'a Record> {
        let mut out: Vec<&'a Record> = Vec::new();
        let mut push = |record: &'a Record| {
            if !out.iter().any(|seen| seen.header.id == record.header.id) {
                out.push(record);
            }
        };
        for reference in refs(conclusion.body.get("support_refs")) {
            let Some(record) = self.shown(reference.id) else {
                continue;
            };
            match record.header.id.kind() {
                Kind::Observation => push(record),
                Kind::Assessment => {
                    for weighed in refs(record.body.get("evidence_refs")) {
                        if let Some(observation) = self
                            .shown(weighed.id)
                            .filter(|record| record.header.id.kind() == Kind::Observation)
                        {
                            push(observation);
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The included run an observation came from.
    fn run_of(&self, observation: &Record) -> Option<&'a Record> {
        refs(observation.body.get("run_ref"))
            .first()
            .and_then(|reference| self.shown(reference.id))
    }

    /// An observation's validity: its judged validity, else its own.
    fn validity_of(&self, observation: &Record, body: &ObservationBody) -> MeasurementValidity {
        self.judged_validity(observation).unwrap_or(body.validity)
    }

    /// A measurement's row: the run it came from, else its own title.
    fn row(&self, observation: &'a Record) -> Option<Row<'a>> {
        let body = observation_body(observation)?;
        if !matches!(body.value, ObservationValue::Measurement { .. }) {
            return None;
        }
        let name = self
            .run_of(observation)
            .map_or_else(|| self.bare(observation), |run| self.bare(run));
        let validity = self.validity_of(observation, &body);
        Some(Row {
            observation,
            body,
            name,
            validity,
        })
    }

    /// `Measurements`: the table, how the values were read and their
    /// limitations; then any other observation the finding rests on, quoted.
    pub(super) fn measurements(&mut self, conclusion: &'a Record) {
        let observations = self.finding_observations(conclusion);
        let mut rows: Vec<Row<'a>> = Vec::new();
        let mut other: Vec<&'a Record> = Vec::new();
        for observation in observations {
            match self.row(observation) {
                Some(row) => rows.push(row),
                None => other.push(observation),
            }
        }
        // The baseline first: a run that changed nothing.
        rows.sort_by_key(|row| !row.body.variables_changed.is_empty());
        let also: Vec<&'a Record> = refs(conclusion.body.get("support_refs"))
            .into_iter()
            .filter_map(|reference| self.shown(reference.id))
            .filter(|record| {
                !matches!(
                    record.header.id.kind(),
                    Kind::Observation | Kind::Assessment
                )
            })
            .collect();
        if rows.is_empty() && other.is_empty() && also.is_empty() {
            self.line("No measurement is cited.");
            return;
        }
        if !rows.is_empty() {
            self.table(&rows);
            let invalid = rows
                .iter()
                .filter(|row| row.validity == MeasurementValidity::Invalid)
                .count();
            if invalid == rows.len() {
                let valid_elsewhere = !also.is_empty()
                    || other.iter().any(|record| {
                        observation_body(record).is_some_and(|body| {
                            self.validity_of(record, &body) != MeasurementValidity::Invalid
                        })
                    });
                self.nothing_valid(&rows, valid_elsewhere);
            } else {
                self.how_read(&rows);
                if invalid > 0 {
                    let names: Vec<String> = rows
                        .iter()
                        .filter(|row| row.validity == MeasurementValidity::Invalid)
                        .map(|row| row.name.clone())
                        .collect();
                    let _ = writeln!(
                        self.out,
                        "\n**The invalid {} not evidence for or against this finding:** {}.",
                        if invalid == 1 {
                            "measurement is"
                        } else {
                            "measurements are"
                        },
                        listed(&names)
                    );
                }
            }
            for row in &rows {
                self.evidenced.insert(row.observation.header.id);
            }
        }
        for observation in other.iter().take(MAX_ITEMS) {
            self.quoted_observation(observation);
        }
        more(&mut self.out, "", other.len(), MAX_ITEMS);
        for record in also.iter().take(MAX_ITEMS) {
            let state = self.state_words(record);
            let _ = writeln!(
                self.out,
                "- Also rests on: {}{}",
                self.title_sentence(record),
                if state.is_empty() {
                    String::new()
                } else {
                    format!(" {state}")
                }
            );
            self.caveats(record, "  ");
        }
    }

    /// The measurement table, one row per measurement.
    fn table(&mut self, rows: &[Row<'a>]) {
        self.line("| Run | Changed | Value | Validity | Window |");
        self.line("|---|---|---|---|---|");
        // A row that changed nothing is the baseline only beside a row that
        // changed something.
        let compared = rows
            .iter()
            .any(|row| !row.body.variables_changed.is_empty());
        for row in rows.iter().take(MAX_LISTED) {
            let changed = if row.body.variables_changed.is_empty() {
                if compared {
                    "nothing (baseline)".to_owned()
                } else {
                    "nothing recorded".to_owned()
                }
            } else {
                row.body
                    .variables_changed
                    .iter()
                    .map(|variable| crate::text::table_code(variable))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let value = match &row.body.value {
                ObservationValue::Measurement { value, unit } => {
                    crate::text::table_code(&format!("{} {unit}", value.as_str()))
                }
                _ => "not a measurement".to_owned(),
            };
            let mut validity = match row.validity {
                MeasurementValidity::Invalid => "**invalid**".to_owned(),
                MeasurementValidity::Partial => "partly valid".to_owned(),
                other => validity_word(other).replace('_', " "),
            };
            // What else holds of the observation: retracted, withdrawn,
            // needing review.
            let said = vocab::phrase_or_word(Of::Validity, validity_word(row.validity));
            let state = self.state_words(row.observation);
            let extra = state.replacen(&said, "", 1);
            if !extra.trim().is_empty() {
                let _ = write!(
                    validity,
                    "; {}",
                    crate::text::inline_text(&clause(extra.trim()), NAME_CHARS)
                );
            }
            let _ = writeln!(
                self.out,
                "| {} | {changed} | {value} | {validity} | {} |",
                crate::text::inline_text(&row.name, NAME_CHARS),
                window(&row.body)
            );
        }
        more(&mut self.out, "", rows.len(), MAX_LISTED);
        self.out.push('\n');
    }

    /// How the values were read and where from, said once when every row
    /// shares the method; then each limitation, once, with the runs it
    /// belongs to when not all.
    fn how_read(&mut self, rows: &[Row<'a>]) {
        let methods: Vec<Option<&str>> = rows
            .iter()
            .map(|row| {
                row.body
                    .extraction_method
                    .as_deref()
                    .filter(|text| !text.trim().is_empty())
            })
            .collect();
        let (places, states): (Vec<String>, Vec<String>) = rows
            .iter()
            .map(|row| quoted_place(&self.cited_at(row.observation)))
            .unzip();
        let shared_state = states.iter().all(|state| *state == states[0]);
        if methods.iter().all(|method| *method == methods[0]) {
            let mut line = format!(
                "- How read: {}",
                methods[0].map_or_else(
                    || "not recorded.".to_owned(),
                    |method| sentence(&prose(method))
                )
            );
            if shared_state {
                let mut unique = places.clone();
                unique.dedup();
                let _ = write!(
                    line,
                    " {}",
                    sentence(&format!("{}, {}", capital(&listed(&unique)), states[0]))
                );
            } else {
                let cited: Vec<String> = places
                    .iter()
                    .zip(&states)
                    .map(|(place, state)| format!("{place}, {state}"))
                    .collect();
                let _ = write!(line, " {}", sentence(&capital(&cited.join("; "))));
            }
            let _ = writeln!(self.out, "{line}");
        } else {
            for ((row, method), (place, state)) in
                rows.iter().zip(&methods).zip(places.iter().zip(&states))
            {
                let _ = writeln!(
                    self.out,
                    "- How read, {}: {} {}",
                    row.name,
                    method.map_or_else(
                        || "not recorded.".to_owned(),
                        |method| sentence(&prose(method))
                    ),
                    sentence(&capital(&format!("{place}, {state}")))
                );
            }
        }
        let mut limitations: Vec<(String, Vec<String>)> = Vec::new();
        for row in rows {
            for limitation in &row.body.limitations {
                let text = sentence(&prose(limitation));
                match limitations.iter_mut().find(|(seen, _)| *seen == text) {
                    Some((_, names)) => {
                        if !names.contains(&row.name) {
                            names.push(row.name.clone());
                        }
                    }
                    None => limitations.push((text, vec![row.name.clone()])),
                }
            }
        }
        let mut names: Vec<&String> = rows.iter().map(|row| &row.name).collect();
        names.dedup();
        for (text, of) in limitations.iter().take(MAX_ITEMS) {
            if of.len() == names.len() {
                let _ = writeln!(self.out, "- Limitation: {text}");
            } else {
                let _ = writeln!(self.out, "- Limitation, {}: {text}", listed(of));
            }
        }
        more(&mut self.out, "", limitations.len(), MAX_ITEMS);
    }

    /// The bold line under a table whose every measurement is invalid.
    fn nothing_valid(&mut self, rows: &[Row<'a>], valid_elsewhere: bool) {
        let (lead, are) = match rows.len() {
            1 => (
                "This measurement is not evidence for or against this finding.",
                "It is invalid",
            ),
            2 => (
                "Neither measurement is evidence for or against this finding.",
                "Both are invalid",
            ),
            _ => (
                "None of these measurements is evidence for or against this finding.",
                "All are invalid",
            ),
        };
        let mut reasons: Vec<String> = Vec::new();
        for row in rows {
            for limitation in &row.body.limitations {
                let text = clause(&prose(limitation));
                if !reasons.contains(&text) {
                    reasons.push(text);
                }
            }
        }
        let mut line = format!("**{lead}** {are}");
        if reasons.is_empty() {
            line.push('.');
        } else {
            let _ = write!(line, ": {}.", reasons.join("; "));
        }
        if !valid_elsewhere {
            line.push_str(" The finding rests on nothing valid.");
        }
        let _ = writeln!(self.out, "{line}");
    }

    /// `Reproduce`: the environments of the runs a finding rests on, the
    /// producer runs and the plans for its question.
    pub(super) fn reproduce(&mut self, conclusion: &'a Record) {
        let mut runs: Vec<&'a Record> = Vec::new();
        for observation in self.finding_observations(conclusion) {
            if let Some(run) = self.run_of(observation)
                && !runs.iter().any(|seen| seen.header.id == run.header.id)
            {
                runs.push(run);
            }
        }
        self.environments(&runs);
        self.producer_runs(&runs);
        // A repetition series is counted whole: every included run in it.
        let series: BTreeSet<String> = runs
            .iter()
            .filter_map(|run| measurement_fields::recorded_repetition(&run.body))
            .map(|repetition| repetition.series)
            .collect();
        if !series.is_empty() {
            let members: Vec<&'a Record> = self
                .records(&[Kind::Run])
                .into_iter()
                .filter(|run| {
                    measurement_fields::recorded_repetition(&run.body)
                        .is_some_and(|repetition| series.contains(&repetition.series))
                })
                .collect();
            self.repetitions(&members);
        }
        for plan in self.plans_for(conclusion).iter().take(MAX_ITEMS) {
            let body = &plan.body;
            let mut line = format!(
                "- Plan: {}",
                sentence(&or_not_recorded(text_at(body, "method")))
            );
            let controls: Vec<String> = strings(body.get("controls"))
                .iter()
                .enumerate()
                .map(|(index, control)| {
                    if index == 0 {
                        open_ended(&prose(control)).to_owned()
                    } else {
                        clause(&prose(control))
                    }
                })
                .collect();
            if !controls.is_empty() {
                let _ = write!(line, " Controls: {}.", controls.join("; "));
            }
            let _ = writeln!(self.out, "{line}");
            self.caveats(plan, "  ");
        }
    }

    /// One line: the settings every run shares, then each that differs
    /// with the runs that had it.
    fn environments(&mut self, runs: &[&'a Record]) {
        if runs.is_empty() {
            return;
        }
        let parsed: Vec<Option<BTreeMap<String, String>>> =
            runs.iter().map(|run| environment(run)).collect();
        if parsed.iter().any(Option::is_none) {
            // Not structured: each distinct environment as recorded.
            let mut seen: Vec<String> = Vec::new();
            for run in runs {
                if let Some(text) = text_at(&run.body, "environment") {
                    let text = prose(text);
                    if !seen.contains(&text) {
                        let _ = writeln!(
                            self.out,
                            "- Environment, {}: {}",
                            self.bare(run),
                            sentence(&text)
                        );
                        seen.push(text);
                    }
                }
            }
            return;
        }
        let maps: Vec<BTreeMap<String, String>> = parsed.into_iter().flatten().collect();
        let keys = ordered(maps.iter().flat_map(|map| map.keys().cloned()));
        let mut shared: Vec<String> = Vec::new();
        let mut differ: Vec<String> = Vec::new();
        for key in keys {
            let values: Vec<Option<&String>> = maps.iter().map(|map| map.get(&key)).collect();
            if values.iter().all(|value| *value == values[0]) {
                if let Some(value) = values[0] {
                    shared.push(setting(&key, value));
                }
                continue;
            }
            let mut groups: Vec<(String, Vec<String>)> = Vec::new();
            for (run, value) in runs.iter().zip(&values) {
                let value = value.map_or_else(|| "not recorded".to_owned(), |value| code(value));
                let name = self.bare(run);
                match groups.iter_mut().find(|(seen, _)| *seen == value) {
                    Some((_, names)) => names.push(name),
                    None => groups.push((value, vec![name])),
                }
            }
            let parts: Vec<String> = groups
                .iter()
                .map(|(value, names)| format!("{value} for {}", listed(names)))
                .collect();
            differ.push(format!("{} {}", key.replace('_', " "), parts.join(", ")));
        }
        let mut line = String::from("- Environment: ");
        line.push_str(&shared.join(", "));
        if !differ.is_empty() {
            if !shared.is_empty() {
                line.push_str("; ");
            }
            line.push_str(&differ.join("; "));
        }
        let _ = writeln!(self.out, "{}", sentence(&line));
    }

    /// One line per producer: the external runs it made.
    fn producer_runs(&mut self, runs: &[&'a Record]) {
        let mut tools: Vec<(String, Vec<String>)> = Vec::new();
        for run in runs {
            let Some(external) = text_at(&run.body, "external_ref") else {
                continue;
            };
            let tool = text_at(&run.body, "tool")
                .map_or_else(|| "a producer not recorded".to_owned(), prose);
            match tools.iter_mut().find(|(seen, _)| *seen == tool) {
                Some((_, names)) => names.push(code(external)),
                None => tools.push((tool, vec![code(external)])),
            }
        }
        for (tool, names) in tools {
            let _ = writeln!(
                self.out,
                "- {}: {}, by {tool}.",
                if names.len() == 1 { "Run" } else { "Runs" },
                listed(&names)
            );
        }
    }

    /// The included plans for a finding: those for its question, and those
    /// its supporting assessments read a margin or an interval against.
    fn plans_for(&self, conclusion: &Record) -> Vec<&'a Record> {
        let question = self.question_of(conclusion);
        let mut plans: Vec<&'a Record> = Vec::new();
        for reference in refs(conclusion.body.get("support_refs")) {
            let Some(assessment) = self
                .shown(reference.id)
                .filter(|record| record.header.id.kind() == Kind::Assessment)
            else {
                continue;
            };
            for path in [
                "equivalence.inquiry_ref",
                "equivalence_evaluation.margin.inquiry_ref",
            ] {
                if let Some(plan) = refs(value_at(&assessment.body, path))
                    .first()
                    .and_then(|reference| self.shown(reference.id))
                    && !plans.iter().any(|seen| seen.header.id == plan.header.id)
                {
                    plans.push(plan);
                }
            }
        }
        if let Some(question) = question {
            for plan in self.records(&[Kind::Inquiry]) {
                if refs(plan.body.get("question_ref"))
                    .first()
                    .is_some_and(|reference| reference.id == question)
                    && !plans.iter().any(|seen| seen.header.id == plan.header.id)
                {
                    plans.push(plan);
                }
            }
        }
        plans
    }

    /// `Runs that are not evidence` and `Other measurements`, after the
    /// findings.
    pub(super) fn beyond_findings(&mut self, current: &[&'a Record]) {
        let mut cited: BTreeMap<Id, Vec<String>> = BTreeMap::new();
        for conclusion in current {
            let label = self.label(conclusion);
            for observation in self.finding_observations(conclusion) {
                cited
                    .entry(observation.header.id)
                    .or_default()
                    .push(label.clone());
            }
        }
        let observations = self.records(&[Kind::Observation]);
        let of_run = |run: &Record| -> Vec<&'a Record> {
            observations
                .iter()
                .copied()
                .filter(|observation| {
                    refs(observation.body.get("run_ref"))
                        .first()
                        .is_some_and(|reference| reference.id == run.header.id)
                })
                .collect()
        };
        let mut not_evidence: Vec<(&'a Record, Vec<&'a Record>, Vec<String>)> = Vec::new();
        let mut set_aside: BTreeSet<Id> = BTreeSet::new();
        for run in self.records(&[Kind::Run]) {
            let produced = of_run(run);
            let mut issues: Vec<String> = Vec::new();
            let word = |path: &str| text_at(&run.body, path).unwrap_or("not_recorded");
            if word("execution_status") != "completed" {
                issues.push(format!(
                    "execution {}",
                    word("execution_status").replace('_', " ")
                ));
            }
            if word("evidence_completeness") != "complete" {
                issues.push(format!(
                    "evidence {}",
                    word("evidence_completeness").replace('_', " ")
                ));
            }
            let all_invalid = !produced.is_empty()
                && produced.iter().all(|observation| {
                    observation_body(observation).is_some_and(|body| {
                        self.validity_of(observation, &body) == MeasurementValidity::Invalid
                    })
                });
            if word("evidence_validity") == "invalid" || all_invalid {
                issues.push("invalid".to_owned());
            }
            if issues.is_empty() {
                continue;
            }
            set_aside.insert(run.header.id);
            for observation in &produced {
                set_aside.insert(observation.header.id);
            }
            not_evidence.push((run, produced, issues));
        }
        if !not_evidence.is_empty() {
            self.plain_heading("Runs that are not evidence");
            self.line(
                "Invalid, failed, crashed and incomplete runs. None of them supports or counts \
                 against any finding.\n",
            );
            // Runs set aside for the same reasons, with the same caveats and
            // cited by the same findings, share one line (bn-aug0).
            let mut groups: Vec<(String, Vec<SetAside>)> = Vec::new();
            for (run, produced, issues) in not_evidence.iter().take(MAX_LISTED) {
                let values: Vec<String> = produced
                    .iter()
                    .filter_map(|observation| match observation_body(observation)?.value {
                        ObservationValue::Measurement { value, unit } => {
                            Some(code(&format!("{} {unit}", value.as_str())))
                        }
                        _ => None,
                    })
                    .collect();
                let mut reasons = String::new();
                self.limitations(&mut reasons, produced);
                let labels: Vec<String> = produced
                    .iter()
                    .filter_map(|observation| cited.get(&observation.header.id))
                    .flatten()
                    .cloned()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                let mut tail = String::new();
                if !labels.is_empty() {
                    let _ = write!(tail, " Cited by {}.", listed(&labels));
                }
                let input = self.input;
                let caveats: String = input
                    .caveats(run)
                    .iter()
                    .map(|caveat| format!("  - Caveat: {}\n", caveat.text()))
                    .collect();
                let key = format!(
                    "{}\u{0}{reasons}\u{0}{tail}\u{0}{caveats}",
                    issues.join(", ")
                );
                let entry = SetAside {
                    name: self.bare(run),
                    values,
                    issues: issues.join(", "),
                    reasons,
                    changed: changed_in(produced),
                    tail,
                    caveats,
                };
                match groups.iter_mut().find(|(seen, _)| *seen == key) {
                    Some((_, entries)) => entries.push(entry),
                    None => groups.push((key, vec![entry])),
                }
            }
            for (_, entries) in &groups {
                let names: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
                let values: Vec<String> = entries
                    .iter()
                    .flat_map(|entry| entry.values.iter().cloned())
                    .collect();
                let first = &entries[0];
                let mut line = format!("- {}: ", together(&names));
                if !values.is_empty() {
                    let _ = write!(line, "{}, ", listed(&values));
                }
                let _ = write!(line, "{}.{}", first.issues, first.reasons);
                if entries.iter().all(|entry| entry.changed == first.changed) {
                    if !first.changed.is_empty() {
                        let _ = write!(line, " Changed: {}.", listed(&first.changed));
                    }
                } else {
                    for entry in entries.iter().filter(|entry| !entry.changed.is_empty()) {
                        let _ = write!(
                            line,
                            " Changed in {}: {}.",
                            entry.name,
                            listed(&entry.changed)
                        );
                    }
                }
                line.push_str(&first.tail);
                let _ = writeln!(self.out, "{line}");
                self.out.push_str(&first.caveats);
            }
            more(&mut self.out, "", not_evidence.len(), MAX_LISTED);
        }

        let other: Vec<&'a Record> = observations
            .iter()
            .copied()
            .filter(|observation| {
                !cited.contains_key(&observation.header.id)
                    && !set_aside.contains(&observation.header.id)
                    && !self.evidenced.contains(&observation.header.id)
            })
            .collect();
        let (measured, said): (Vec<&'a Record>, Vec<&'a Record>) =
            other.into_iter().partition(|observation| {
                observation_body(observation)
                    .is_some_and(|body| matches!(body.value, ObservationValue::Measurement { .. }))
            });
        if !measured.is_empty() {
            self.plain_heading("Other measurements");
            self.line("Measurements that no finding uses.\n");
            for observation in measured.iter().take(MAX_LISTED) {
                let Some(row) = self.row(observation) else {
                    continue;
                };
                let value = match &row.body.value {
                    ObservationValue::Measurement { value, unit } => {
                        code(&format!("{} {unit}", value.as_str()))
                    }
                    _ => String::new(),
                };
                let mut line = format!("- {}: {value}.", row.name);
                let state = self.state_words(observation);
                if !state.is_empty() {
                    let _ = write!(line, " {state}");
                }
                let _ = write!(line, " {}", sentence(&capital(&self.cited_at(observation))));
                self.result_details(&mut line, &[*observation]);
                let _ = writeln!(self.out, "{line}");
                self.caveats(observation, "  ");
            }
            more(&mut self.out, "", measured.len(), MAX_LISTED);
        }
        if !said.is_empty() {
            self.plain_heading("Other observations");
            for observation in said.iter().take(MAX_LISTED) {
                self.quoted_observation(observation);
            }
            more(&mut self.out, "", said.len(), MAX_LISTED);
        }
    }

    /// The limitations of some observations, each once.
    fn limitations(&self, line: &mut String, observations: &[&'a Record]) {
        let mut limitations: Vec<String> = Vec::new();
        for observation in observations {
            let Some(body) = observation_body(observation) else {
                continue;
            };
            for limitation in &body.limitations {
                let text = sentence(&prose(limitation));
                if !limitations.contains(&text) {
                    limitations.push(text);
                }
            }
        }
        for text in limitations.iter().take(MAX_ITEMS) {
            let _ = write!(line, " {text}");
        }
    }

    /// The limitations of some observations, each once, then what their
    /// runs changed.
    fn result_details(&self, line: &mut String, observations: &[&'a Record]) {
        let mut limitations: Vec<String> = Vec::new();
        let mut changed: Vec<String> = Vec::new();
        for observation in observations {
            let Some(body) = observation_body(observation) else {
                continue;
            };
            for limitation in &body.limitations {
                let text = sentence(&prose(limitation));
                if !limitations.contains(&text) {
                    limitations.push(text);
                }
            }
            for variable in &body.variables_changed {
                let text = code(variable);
                if !changed.contains(&text) {
                    changed.push(text);
                }
            }
        }
        for text in limitations.iter().take(MAX_ITEMS) {
            let _ = write!(line, " {text}");
        }
        if !changed.is_empty() {
            let _ = write!(line, " Changed: {}.", listed(&changed));
        }
    }

    /// `Decisions` in an analysis report: one line each; the decision record
    /// gives each choice in full.
    pub(super) fn decisions_in_brief(&mut self) {
        let decisions = self.records(&[Kind::Decision]);
        if decisions.is_empty() {
            return;
        }
        self.plain_heading("Decisions");
        for decision in decisions.iter().take(MAX_LISTED) {
            let body = &decision.body;
            let option = match text_at(body, "choice.kind") {
                Some("select") => match chosen_id(body).and_then(|id| self.shown(id)) {
                    Some(option) => format!("{}.", self.bare(option)),
                    None => "The chosen option is not included for this audience.".to_owned(),
                },
                Some("defer") => "Deferred.".to_owned(),
                _ => match chosen_id(body).and_then(|id| self.shown(id)) {
                    Some(option) => format!("{}.", self.bare(option)),
                    None => "The choice is not recorded.".to_owned(),
                },
            };
            let mut line = format!("- {}: {option}", self.label(decision));
            let state = self.state_words(decision);
            if !state.is_empty() {
                let _ = write!(line, " {state}");
            }
            if let Some(review) = refs(body.get("review_ref"))
                .first()
                .and_then(|reference| self.shown(reference.id))
                .and_then(|review| self.authority_sentence(review))
            {
                let _ = write!(line, " {review}");
            }
            line.push_str(" The decision record gives the choice in full.");
            let _ = writeln!(self.out, "{line}");
            self.caveats(decision, "  ");
        }
        more(&mut self.out, "", decisions.len(), MAX_LISTED);
    }
}

/// A measurement's window: "300 samples in 120 s".
fn window(body: &ObservationBody) -> String {
    let Some(fields) = &body.measurement else {
        return "not recorded".to_owned();
    };
    let count = match &fields.sample_count {
        Some(Knowledge::Known(count)) => Some(format!(
            "{count} sample{}",
            if *count == 1 { "" } else { "s" }
        )),
        _ => None,
    };
    let span = match &fields.observation_window {
        Some(Knowledge::Known(quantity)) => {
            Some(format!("{} {}", quantity.value.as_str(), quantity.unit))
        }
        _ => None,
    };
    match (count, span) {
        (Some(count), Some(span)) => crate::text::inline_text(&format!("{count} in {span}"), 60),
        (Some(count), None) => count,
        (None, Some(span)) => crate::text::inline_text(&span, 60),
        (None, None) => "not recorded".to_owned(),
    }
}
