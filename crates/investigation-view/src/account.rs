//! What a conclusion confirms, what it rules out and what would change it
//! (bn-1amh, ADR 0029), derived at read time from the current records of its
//! case. Nothing here is written: the conclusion names hypotheses in
//! `confirmed_refs` and `ruled_out_refs` (and, for a causal claim, in
//! `causal_factors`), and this module joins them to what the case already
//! records about each one.
//!
//! - *Confirmed explanations*: `confirmed_refs`, then the `causal_factors`
//!   hypotheses not already named. Each carries its falsifiers and the
//!   reasons of the current assessments that support it: the answer's
//!   "because".
//! - *Ruled-out rivals*: `ruled_out_refs`, each with its lifecycle, its
//!   disposition reason and evidence when it was rejected or retired, and
//!   the current assessments that contradict it.
//! - *Named against it*: hypotheses in `contradiction_refs` that are not
//!   ruled out. `contradiction_refs` means "recorded against this claim"
//!   (ADR 0029, item 2): a rival named there is acknowledged, not ruled out.
//! - *Not addressed*: live hypotheses of the same question as a confirmed
//!   explanation that the conclusion does not name at all, and that no other
//!   current conclusion settles ([`Records::confirmed_by_another`], bn-2uep).
//! - *What would change it*: `would_change`, `confidence.what_would_change_it`
//!   and the falsifiers of the confirmed explanations.
//!
//! The caller says which records the reader may see ([`Record::visible`]).
//! A record the reader may not see is never named or counted; the account
//! then sets [`ConclusionAccount::withheld`], and a caller shows its fixed
//! caveat. Every surface (`show`, `explain`, the brief, receipts, reports
//! and the web viewer) builds its lines from [`Records::account`], so they
//! cannot disagree.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::json::J;

/// One current record of the case, as the caller reads it.
#[derive(Clone, Copy, Debug)]
pub struct Record<'a> {
    /// The record ID, such as `hyp-2h1`.
    pub id: &'a str,
    /// Its current revision.
    pub revision: u64,
    /// Its stored body.
    pub body: &'a Value,
    /// Whether the reader may see it. A record the reader may not see is
    /// never named or counted.
    pub visible: bool,
}

/// The current records of one case, in journal order, ready to derive the
/// account of any of its conclusions.
#[derive(Clone, Debug, Default)]
pub struct Records<'a> {
    order: Vec<Record<'a>>,
    by_id: BTreeMap<&'a str, usize>,
}

/// How a hypothesis came to be a confirmed explanation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Via {
    /// Named in `confirmed_refs` (`--confirms`).
    ConfirmedRefs,
    /// Named as a causal factor (`causal_factors[].hypothesis_ref`).
    CausalFactors,
}

/// One assessment's reasoning about a hypothesis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reasoning {
    /// The assessment.
    pub assessment: String,
    /// Its rationale, as recorded: authored text.
    pub reason: String,
    /// The evidence it cites that the reader may see, in recorded order.
    pub evidence: Vec<String>,
}

/// Why a rejected or retired hypothesis was set aside: its disposition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disposition {
    /// The disposition's reason (`rationale`), as recorded: authored text.
    pub reason: String,
    /// The evidence the disposition cites that the reader may see.
    pub evidence: Vec<String>,
}

/// One hypothesis as the conclusion names it, read at its current revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Explanation {
    /// The hypothesis.
    pub id: String,
    /// The revision the conclusion names, when it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cited_revision: Option<u64>,
    /// Its current revision.
    pub revision: u64,
    /// Its statement, as recorded: authored text.
    pub statement: String,
    /// `proposed`, `active`, `rejected_within_scope` or `retired`.
    pub lifecycle: String,
    /// The question it explains, when recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    /// Its recorded falsifiers: authored text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub falsifiers: Vec<String>,
    /// For a confirmed explanation: how the conclusion names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<Via>,
    /// Its disposition, when it was rejected or retired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<Disposition>,
    /// The lifecycle it was reopened from, when a rejected or retired
    /// hypothesis was reopened (bn-2bwy).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reopened_from: Option<String>,
    /// Current assessments that support it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub support: Vec<Reasoning>,
    /// Current assessments that contradict it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub against: Vec<Reasoning>,
    /// For a rival kept open: why the conclusion leaves it open, as
    /// recorded (authored text).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_reason: Option<String>,
}

impl Explanation {
    /// Whether the hypothesis is still in play: `proposed` or `active`.
    pub fn live(&self) -> bool {
        live(&self.lifecycle)
    }

    /// How it came to be live again, in running text, when a rejected or
    /// retired hypothesis was reopened (bn-2bwy): "reopened after it was
    /// ruled out within this scope".
    pub fn reopened_words(&self) -> Option<String> {
        self.reopened_from
            .as_deref()
            .filter(|_| self.live())
            .map(|from| format!("reopened after it was {}", lifecycle_words(from)))
    }

    /// Its state in running text: the lifecycle words, and for a reopened
    /// hypothesis what it was reopened from.
    pub fn state_words(&self) -> String {
        let words = lifecycle_words(&self.lifecycle);
        match self.reopened_words() {
            Some(reopened) => format!("{words}, {reopened}"),
            None => words,
        }
    }

    /// Its state as a confirmed explanation, in running text (bn-2nja). A
    /// hypothesis has no "confirmed" lifecycle: confirmation lives on the
    /// conclusion, so a live hypothesis is "confirmed by this conclusion",
    /// not "still open". One that has since ended keeps its lifecycle words,
    /// a contradiction worth seeing.
    pub fn confirmed_words(&self) -> String {
        if !self.live() {
            return format!(
                "confirmed here, but the hypothesis itself is {}",
                lifecycle_words(&self.lifecycle)
            );
        }
        match self.reopened_words() {
            Some(reopened) => format!("confirmed by this conclusion, {reopened}"),
            None => "confirmed by this conclusion".to_owned(),
        }
    }
}

/// Where a "would change it" sentence comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangeSource {
    /// The conclusion's own `would_change`.
    Conclusion,
    /// The conclusion's `confidence.what_would_change_it`.
    Confidence,
    /// A falsifier of a confirmed explanation.
    Falsifier { hypothesis: String },
}

/// One observation that would change the answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WouldChange {
    /// The sentence, as recorded: authored text.
    pub text: String,
    /// Where it was recorded.
    pub source: ChangeSource,
}

/// Something the reader should know about the relations as they stand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConcernKind {
    /// A confirmed explanation was since ruled out or set aside.
    ConfirmedNotLive,
    /// A ruled-out rival has no current contradicting assessment and no
    /// disposition evidence: nothing on record counts against it.
    RuledOutWithoutEvidence,
}

/// One concern, about one hypothesis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Concern {
    pub kind: ConcernKind,
    pub hypothesis: String,
}

/// What a conclusion confirms, what it rules out and what would change it.
/// Its JSON is the `account` object of `show`, `explain` and the brief; it
/// is not a v1 contract.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConclusionAccount {
    /// The conclusion.
    pub conclusion: String,
    /// The explanations it affirms, `confirmed_refs` first.
    pub confirmed: Vec<Explanation>,
    /// The rivals it rules out.
    pub ruled_out: Vec<Explanation>,
    /// Hypotheses its `contradiction_refs` names against it, not ruled out.
    pub named_against: Vec<Explanation>,
    /// Rivals it keeps open on purpose (`kept_open`), each with why. They are
    /// addressed (bn-39v3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_open: Vec<Explanation>,
    /// Live hypotheses of the same question that it does not name and that no
    /// other current conclusion confirms uncontested.
    pub unaddressed: Vec<Explanation>,
    /// What would change it.
    pub would_change: Vec<WouldChange>,
    /// The questions its confirmed explanations explain.
    pub questions: Vec<String>,
    /// Concerns about the relations as they stand.
    pub concerns: Vec<Concern>,
    /// Something bearing on these relations is withheld from this reader. It
    /// is not named or counted.
    pub withheld: bool,
}

/// A hypothesis lifecycle in plain words, in running text (ADR 0028, item
/// 5): the phrase of the one report vocabulary ([`crate::vocab`]), with its
/// first letter in lower case and no full stop.
pub fn lifecycle_words(lifecycle: &str) -> String {
    crate::vocab::running(crate::vocab::Of::Hypothesis, lifecycle)
        .unwrap_or_else(|| "state not recorded".to_owned())
}

fn live(lifecycle: &str) -> bool {
    matches!(lifecycle, "proposed" | "active")
}

fn ended(lifecycle: &str) -> bool {
    matches!(lifecycle, "rejected_within_scope" | "retired")
}

/// Whether a conclusion still counts: not rejected, retracted or superseded.
fn current(conclusion: &Value) -> bool {
    !matches!(
        conclusion.at("status").as_str(),
        Some("rejected" | "retracted" | "withdrawn" | "superseded")
    ) && conclusion.at("retracted") != &Value::Bool(true)
}

/// The IDs of an array of references, or of one reference.
fn ids(value: &Value) -> Vec<(&str, Option<u64>)> {
    fn one(reference: &Value) -> Option<(&str, Option<u64>)> {
        reference
            .rid()
            .map(|id| (id, reference.at("revision").as_u64()))
    }
    match value {
        Value::Array(items) => items.iter().filter_map(one).collect(),
        Value::Object(_) => one(value).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn texts(value: &Value) -> Vec<String> {
    value
        .arr()
        .iter()
        .filter_map(|text| text.s().map(str::to_owned))
        .collect()
}

impl<'a> Records<'a> {
    /// The current records of one case, in journal order.
    pub fn new(records: impl IntoIterator<Item = Record<'a>>) -> Self {
        let order: Vec<Record<'a>> = records.into_iter().collect();
        let by_id = order
            .iter()
            .enumerate()
            .map(|(index, record)| (record.id, index))
            .collect();
        Self { order, by_id }
    }

    fn get(&self, id: &str) -> Option<&Record<'a>> {
        self.by_id.get(id).map(|index| &self.order[*index])
    }

    /// Visible questions linked to a conclusion, through explanations it
    /// confirms or a question resolution citing it. A link alone does not
    /// establish that a question has been answered.
    pub fn linked_questions(&self, account: &ConclusionAccount) -> BTreeSet<String> {
        self.order
            .iter()
            .filter(|r| r.visible && r.id.starts_with("q-"))
            .filter(|r| {
                account.questions.iter().any(|q| q == r.id)
                    || r.body
                        .at("evidence_refs")
                        .arr()
                        .iter()
                        .any(|reference| reference.rid() == Some(account.conclusion.as_str()))
            })
            .map(|r| r.id.to_owned())
            .collect()
    }

    /// Whether another current conclusion of the case confirms `hypothesis`,
    /// so that it is not an open or unaddressed rival of `conclusion`
    /// (bn-2uep). One question can have several true answers: three separate
    /// faults are three confirmed explanations, not rivals of each other.
    ///
    /// It stays a rival when the current conclusions disagree about it: one
    /// rules it out, keeps it open or names it against itself. A conclusion
    /// that was rejected, retracted or superseded counts on neither side. Nor
    /// does one the reader may not see: `withheld` is then set, and the
    /// hypothesis is listed as before.
    ///
    /// Every surface that asks for a rival reads this, through
    /// [`Self::account`] or directly.
    pub fn confirmed_by_another(
        &self,
        conclusion: &str,
        hypothesis: &str,
        withheld: &mut bool,
    ) -> bool {
        let mut confirmed = false;
        let mut contested = false;
        for other in &self.order {
            if !other.id.starts_with("concl-") || other.id == conclusion || !current(other.body) {
                continue;
            }
            let body = other.body;
            let names = |refs: &Value| ids(refs).iter().any(|(id, _)| *id == hypothesis);
            let confirms = names(body.at("confirmed_refs"))
                || body
                    .at("causal_factors")
                    .arr()
                    .iter()
                    .any(|factor| names(factor.at("hypothesis_ref")));
            let contests = names(body.at("ruled_out_refs"))
                || names(body.at("contradiction_refs"))
                || body
                    .at("kept_open")
                    .arr()
                    .iter()
                    .any(|open| names(open.at("hypothesis_ref")));
            if !other.visible {
                *withheld |= confirms || contests;
                continue;
            }
            confirmed |= confirms;
            contested |= contests;
        }
        confirmed && !contested
    }

    /// The account of conclusion `id`, or `None` when it is not a record
    /// of these, or the reader may not see it.
    pub fn account(&self, id: &str) -> Option<ConclusionAccount> {
        let conclusion = self.get(id).filter(|record| record.visible)?;
        let body = conclusion.body;
        let mut account = ConclusionAccount {
            conclusion: id.to_owned(),
            ..ConclusionAccount::default()
        };
        let mut withheld = false;
        let mut named: BTreeSet<String> = BTreeSet::new();

        let mut confirmed: Vec<(&str, Option<u64>, Via)> = ids(body.at("confirmed_refs"))
            .into_iter()
            .map(|(id, revision)| (id, revision, Via::ConfirmedRefs))
            .collect();
        for factor in body.at("causal_factors").arr() {
            for (id, revision) in ids(factor.at("hypothesis_ref")) {
                if !confirmed.iter().any(|(named, ..)| *named == id) {
                    confirmed.push((id, revision, Via::CausalFactors));
                }
            }
        }
        for (hypothesis, revision, via) in confirmed {
            named.insert(hypothesis.to_owned());
            match self.explanation(hypothesis, revision, &mut withheld) {
                Some(mut explanation) => {
                    explanation.via = Some(via);
                    account.confirmed.push(explanation);
                }
                None => withheld = true,
            }
        }
        for (hypothesis, revision) in ids(body.at("ruled_out_refs")) {
            named.insert(hypothesis.to_owned());
            match self.explanation(hypothesis, revision, &mut withheld) {
                Some(explanation) => account.ruled_out.push(explanation),
                None => withheld = true,
            }
        }
        // Rivals it keeps open, each with why (bn-39v3): addressed, so
        // never listed as not addressed.
        for open in body.at("kept_open").arr() {
            let Some((hypothesis, revision)) = ids(open.at("hypothesis_ref")).into_iter().next()
            else {
                continue;
            };
            if !named.insert(hypothesis.to_owned()) {
                continue;
            }
            match self.explanation(hypothesis, revision, &mut withheld) {
                Some(mut explanation) => {
                    explanation.open_reason = open.at("reason").s().map(str::to_owned);
                    account.kept_open.push(explanation);
                }
                None => withheld = true,
            }
        }
        for (other, revision) in ids(body.at("contradiction_refs")) {
            if !other.starts_with("hyp-") || !named.insert(other.to_owned()) {
                continue;
            }
            match self.explanation(other, revision, &mut withheld) {
                Some(explanation) => account.named_against.push(explanation),
                None => withheld = true,
            }
        }

        // Live explanations of the same question that it does not name and
        // that no other current conclusion settles.
        let questions: BTreeSet<&str> = account
            .confirmed
            .iter()
            .filter_map(|explanation| explanation.question.as_deref())
            .collect();
        account.questions = questions.iter().map(|q| (*q).to_owned()).collect();
        if !questions.is_empty() {
            for record in &self.order {
                if !record.id.starts_with("hyp-")
                    || named.contains(record.id)
                    || !live(record.body.at("lifecycle").as_str().unwrap_or_default())
                    || !record
                        .body
                        .at("question_ref")
                        .rid()
                        .is_some_and(|question| questions.contains(question))
                {
                    continue;
                }
                if self.confirmed_by_another(id, record.id, &mut withheld) {
                    continue;
                }
                match self.explanation(record.id, None, &mut withheld) {
                    Some(explanation) => account.unaddressed.push(explanation),
                    None => withheld = true,
                }
            }
        }

        // What would change it: its own words, its confidence, then the
        // falsifiers of what it confirms. Each sentence once.
        let mut changes: Vec<WouldChange> = texts(body.at("would_change"))
            .into_iter()
            .map(|text| WouldChange {
                text,
                source: ChangeSource::Conclusion,
            })
            .collect();
        if let Some(text) = body.path(&["confidence", "what_would_change_it"]).s() {
            changes.push(WouldChange {
                text: text.to_owned(),
                source: ChangeSource::Confidence,
            });
        }
        for explanation in &account.confirmed {
            for falsifier in &explanation.falsifiers {
                changes.push(WouldChange {
                    text: falsifier.clone(),
                    source: ChangeSource::Falsifier {
                        hypothesis: explanation.id.clone(),
                    },
                });
            }
        }
        let mut seen = BTreeSet::new();
        changes.retain(|change| seen.insert(change.text.trim().to_owned()));
        account.would_change = changes;

        for explanation in &account.confirmed {
            if ended(&explanation.lifecycle) {
                account.concerns.push(Concern {
                    kind: ConcernKind::ConfirmedNotLive,
                    hypothesis: explanation.id.clone(),
                });
            }
        }
        for explanation in &account.ruled_out {
            let disposed_with_evidence = explanation
                .disposition
                .as_ref()
                .is_some_and(|disposition| !disposition.evidence.is_empty());
            if explanation.against.is_empty() && !disposed_with_evidence {
                account.concerns.push(Concern {
                    kind: ConcernKind::RuledOutWithoutEvidence,
                    hypothesis: explanation.id.clone(),
                });
            }
        }
        account.withheld = withheld;
        Some(account)
    }

    /// One hypothesis at its current revision, with the assessments about
    /// it; `None` when it is not a visible hypothesis of these records.
    fn explanation(
        &self,
        id: &str,
        cited_revision: Option<u64>,
        withheld: &mut bool,
    ) -> Option<Explanation> {
        let record = self
            .get(id)
            .filter(|record| record.id.starts_with("hyp-"))?;
        if !record.visible {
            return None;
        }
        let body = record.body;
        let lifecycle = body.at("lifecycle").as_str().unwrap_or_default().to_owned();
        let disposition = ended(&lifecycle).then(|| Disposition {
            reason: body.at("rationale").as_str().unwrap_or_default().to_owned(),
            evidence: self.visible_ids(body.at("evidence_refs"), withheld),
        });
        let mut support = Vec::new();
        let mut against = Vec::new();
        for assessment in &self.order {
            let about = assessment.body.at("subject_ref").rid() == Some(id);
            if !assessment.id.starts_with("assess-") || !about {
                continue;
            }
            // A retracted or superseded assessment no longer reasons.
            if assessment
                .body
                .at("status")
                .as_str()
                .is_some_and(|status| status != "current")
                || assessment.body.at("retracted") == &Value::Bool(true)
            {
                continue;
            }
            let list = match assessment.body.at("relation").as_str() {
                Some("supports") => &mut support,
                Some("contradicts") => &mut against,
                _ => continue,
            };
            if !assessment.visible {
                *withheld = true;
                continue;
            }
            list.push(Reasoning {
                assessment: assessment.id.to_owned(),
                reason: assessment
                    .body
                    .at("rationale")
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                evidence: self.visible_ids(assessment.body.at("evidence_refs"), withheld),
            });
        }
        Some(Explanation {
            id: id.to_owned(),
            cited_revision,
            revision: record.revision,
            statement: body.at("statement").as_str().unwrap_or_default().to_owned(),
            lifecycle,
            question: body.at("question_ref").rid().map(str::to_owned),
            falsifiers: texts(body.at("possible_falsifiers")),
            via: None,
            disposition,
            reopened_from: body
                .at("reopened_from")
                .at("lifecycle")
                .as_str()
                .map(str::to_owned),
            support,
            against,
            open_reason: None,
        })
    }

    /// The referenced IDs the reader may see; sets `withheld` for any other.
    fn visible_ids(&self, refs: &Value, withheld: &mut bool) -> Vec<String> {
        ids(refs)
            .into_iter()
            .filter_map(|(id, _)| {
                if self.get(id).is_some_and(|record| !record.visible) {
                    *withheld = true;
                    return None;
                }
                Some(id.to_owned())
            })
            .collect()
    }
}

impl ConclusionAccount {
    /// Whether the conclusion names no relation and nothing would change it:
    /// surfaces print nothing for it.
    pub fn is_empty(&self) -> bool {
        self.confirmed.is_empty()
            && self.ruled_out.is_empty()
            && self.kept_open.is_empty()
            && self.named_against.is_empty()
            && self.would_change.is_empty()
            && !self.withheld
    }

    /// The relations in plain words, one line each, for the text form of
    /// `show`, `explain` and the brief. `quote` delimits and escapes
    /// authored text for a terminal line. Empty when [`Self::is_empty`].
    pub fn text_lines(&self, quote: &dyn Fn(&str) -> String) -> Vec<String> {
        let mut lines = Vec::new();
        if self.is_empty() {
            return lines;
        }
        let evidence = |ids: &[String]| -> String {
            if ids.is_empty() {
                String::new()
            } else {
                format!("; evidence {}", ids.join(", "))
            }
        };
        let name = |explanation: &Explanation| -> String {
            format!("{} {}", explanation.id, quote(&explanation.statement))
        };
        for explanation in &self.confirmed {
            let via = match explanation.via {
                Some(Via::CausalFactors) => ", a causal factor",
                _ => "",
            };
            lines.push(format!(
                "Confirms: {} ({}{via})",
                name(explanation),
                explanation.confirmed_words()
            ));
            if explanation.support.is_empty() {
                lines.push("  Because: no current assessment supports it".to_owned());
            }
            for reasoning in &explanation.support {
                lines.push(format!(
                    "  Because ({}): {}{}",
                    reasoning.assessment,
                    quote(&reasoning.reason),
                    evidence(&reasoning.evidence)
                ));
            }
        }
        for explanation in &self.ruled_out {
            let state = if let Some(reopened) = explanation.reopened_words() {
                format!("the hypothesis itself is open again, {reopened}")
            } else if explanation.live() {
                "the hypothesis itself is still open".to_owned()
            } else {
                lifecycle_words(&explanation.lifecycle)
            };
            lines.push(format!("Rules out: {} ({state})", name(explanation)));
            if let Some(disposition) = &explanation.disposition {
                lines.push(format!(
                    "  Set aside because: {}{}",
                    quote(&disposition.reason),
                    evidence(&disposition.evidence)
                ));
            }
            for reasoning in &explanation.against {
                lines.push(format!(
                    "  Against it ({}): {}{}",
                    reasoning.assessment,
                    quote(&reasoning.reason),
                    evidence(&reasoning.evidence)
                ));
            }
        }
        for explanation in &self.kept_open {
            lines.push(format!(
                "Left open: {} ({})",
                name(explanation),
                lifecycle_words(&explanation.lifecycle)
            ));
            lines.push(format!(
                "  Because: {}",
                quote(explanation.open_reason.as_deref().unwrap_or_default())
            ));
            for reasoning in &explanation.against {
                lines.push(format!(
                    "  Against it ({}): {}{}",
                    reasoning.assessment,
                    quote(&reasoning.reason),
                    evidence(&reasoning.evidence)
                ));
            }
        }
        for explanation in &self.named_against {
            lines.push(format!(
                "Named against it, not ruled out: {} ({})",
                name(explanation),
                explanation.state_words()
            ));
        }
        if self.would_change.is_empty() {
            lines.push("Would change it: not recorded".to_owned());
        }
        for change in &self.would_change {
            let from = match &change.source {
                ChangeSource::Falsifier { hypothesis } => format!(" (falsifier of {hypothesis})"),
                ChangeSource::Confidence => " (from its confidence)".to_owned(),
                ChangeSource::Conclusion => String::new(),
            };
            lines.push(format!("Would change it: {}{from}", quote(&change.text)));
        }
        for explanation in &self.unaddressed {
            lines.push(format!(
                "Not addressed: {} ({}), another explanation of the same question",
                name(explanation),
                explanation.state_words()
            ));
        }
        for concern in &self.concerns {
            lines.push(format!("Concern: {}", concern.sentence()));
        }
        if self.withheld {
            lines.push(
                "Withheld: material bearing on these relations is withheld from this reader."
                    .to_owned(),
            );
        }
        lines
    }

    /// The receipt warnings a write of this conclusion earns (ADR 0029,
    /// items 4 and 5): live rivals of the same question it leaves
    /// unaddressed, with the flag that rules each out, and ruled-out rivals
    /// that nothing on record counts against. `quote` delimits authored
    /// text. Warnings advise; nothing is refused.
    pub fn receipt_warnings(&self, quote: &dyn Fn(&str) -> String) -> Vec<String> {
        let mut warnings = Vec::new();
        if !self.unaddressed.is_empty() {
            let count = self.unaddressed.len();
            let listed: Vec<String> = self
                .unaddressed
                .iter()
                .map(|explanation| format!("{} {}", explanation.id, quote(&explanation.statement)))
                .collect();
            let flags: Vec<String> = self
                .unaddressed
                .iter()
                .map(|explanation| format!("--rules-out {}", explanation.id))
                .collect();
            // bn-39v3: keeping a rival open is recorded, not read from a
            // caveat, so the warning names the flag that records it.
            warnings.push(if count == 1 {
                format!(
                    "1 other explanation of the same question is not addressed: {}. If the \
                     evidence rules it out, add {}; if it stays open, add --keeps-open {} \
                     --open-reason TEXT to say why.",
                    listed[0], flags[0], self.unaddressed[0].id
                )
            } else {
                format!(
                    "{count} other explanations of the same question are not addressed: {}. Add \
                     --rules-out for each one the evidence rules out ({}); keep each other one \
                     open with --keeps-open ID --open-reason TEXT, saying why.",
                    listed.join(", "),
                    flags.join(" ")
                )
            });
        }
        for concern in &self.concerns {
            if concern.kind == ConcernKind::RuledOutWithoutEvidence {
                warnings.push(concern.sentence());
            }
        }
        warnings
    }
}

impl Concern {
    /// The concern in plain words.
    pub fn sentence(&self) -> String {
        let id = &self.hypothesis;
        match self.kind {
            ConcernKind::ConfirmedNotLive => {
                format!("The answer confirms {id}, which has since been ruled out or set aside.")
            }
            ConcernKind::RuledOutWithoutEvidence => format!(
                "Nothing on record counts against {id}, which the answer rules out: add an \
                 assessment that contradicts it (assessment add {id} --relation contradicts \
                 --evidence OBS_ID --reason WHY), or dispose it with --evidence."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn quote(text: &str) -> String {
        format!("{text:?}")
    }

    /// The pool case of bn-3n92: h1 confirmed with two supporting
    /// assessments; rival h2 contradicted by o3 and disposed.
    fn pool() -> Vec<(String, u64, Value)> {
        vec![
            (
                "q-1".into(),
                1,
                json!({"wording": "What held the connection?"}),
            ),
            ("obs-1".into(), 1, json!({"statement": "held"})),
            ("obs-2".into(), 1, json!({"statement": "timeout"})),
            ("obs-3".into(), 1, json!({"statement": "released"})),
            (
                "hyp-1".into(),
                1,
                json!({"statement": "The callback wait held the only connection",
                    "lifecycle": "proposed", "question_ref": {"id": "q-1", "revision": 1},
                    "possible_falsifiers": ["A free connection during the wait"]}),
            ),
            (
                "hyp-2".into(),
                2,
                json!({"statement": "A leak elsewhere exhausted the pool",
                    "lifecycle": "rejected_within_scope", "question_ref": {"id": "q-1", "revision": 1},
                    "rationale": "conn-7 was released when the callback arrived",
                    "evidence_refs": [{"id": "obs-3", "revision": 1}]}),
            ),
            (
                "assess-1".into(),
                1,
                json!({"subject_ref": {"id": "hyp-1", "revision": 1}, "relation": "supports",
                    "status": "current", "rationale": "The timeout falls inside the held checkout",
                    "evidence_refs": [{"id": "obs-1", "revision": 1}, {"id": "obs-2", "revision": 1}]}),
            ),
            (
                "assess-2".into(),
                1,
                json!({"subject_ref": {"id": "hyp-1", "revision": 1}, "relation": "supports",
                    "status": "current", "rationale": "Only conn-7 was checked out",
                    "evidence_refs": [{"id": "obs-1", "revision": 1}]}),
            ),
            (
                "assess-3".into(),
                1,
                json!({"subject_ref": {"id": "hyp-2", "revision": 1}, "relation": "contradicts",
                    "status": "current", "rationale": "conn-7 came back, so nothing leaked",
                    "evidence_refs": [{"id": "obs-3", "revision": 1}]}),
            ),
            (
                "assess-4".into(),
                1,
                json!({"subject_ref": {"id": "hyp-1", "revision": 1}, "relation": "supports",
                    "status": "retracted", "rationale": "Retracted reasoning",
                    "evidence_refs": []}),
            ),
            (
                "concl-1".into(),
                1,
                json!({"statement": "The callback wait held the connection",
                    "support_refs": [{"id": "obs-1", "revision": 1}],
                    "contradiction_refs": [], "causal_factors": [],
                    "confirmed_refs": [{"id": "hyp-1", "revision": 1}],
                    "ruled_out_refs": [{"id": "hyp-2", "revision": 1}]}),
            ),
        ]
    }

    fn records<'a>(rows: &'a [(String, u64, Value)], hidden: &[&str]) -> Records<'a> {
        Records::new(rows.iter().map(|(id, revision, body)| Record {
            id,
            revision: *revision,
            body,
            visible: !hidden.contains(&id.as_str()),
        }))
    }

    #[test]
    fn linked_questions_include_resolutions_and_only_visible_explanations_and_questions() {
        let mut rows = pool();
        rows.push((
            "q-2".into(),
            2,
            json!({
                "disposition":"answered", "evidence_refs":[{"id":"concl-1","revision":1}]
            }),
        ));
        let linked = |hidden: &[&str]| {
            let records = records(&rows, hidden);
            records.linked_questions(&records.account("concl-1").unwrap())
        };
        assert_eq!(linked(&[]), BTreeSet::from(["q-1".into(), "q-2".into()]));
        assert_eq!(linked(&["hyp-1"]), BTreeSet::from(["q-2".into()]));
        assert_eq!(linked(&["q-2"]), BTreeSet::from(["q-1".into()]));
        assert!(linked(&["q-1", "q-2"]).is_empty());
    }

    #[test]
    fn a_confirmed_explanation_reads_as_confirmed_not_as_still_open() {
        let rows = pool();
        let account = records(&rows, &[]).account("concl-1").unwrap();
        let mut h = account.confirmed[0].clone();
        assert_eq!(h.confirmed_words(), "confirmed by this conclusion");
        h.reopened_from = Some("rejected_within_scope".into());
        assert_eq!(
            h.confirmed_words(),
            "confirmed by this conclusion, reopened after it was ruled out within this scope"
        );
        h.reopened_from = None;
        h.lifecycle = "rejected_within_scope".into();
        assert_eq!(
            h.confirmed_words(),
            "confirmed here, but the hypothesis itself is ruled out within this scope"
        );
    }

    #[test]
    fn a_confirmed_explanation_carries_the_reasons_of_its_supporting_assessments() {
        let rows = pool();
        let account = records(&rows, &[]).account("concl-1").unwrap();
        assert_eq!(account.confirmed.len(), 1);
        let h1 = &account.confirmed[0];
        assert_eq!(h1.id, "hyp-1");
        assert_eq!(h1.via, Some(Via::ConfirmedRefs));
        let reasons: Vec<&str> = h1.support.iter().map(|r| r.reason.as_str()).collect();
        assert_eq!(
            reasons,
            [
                "The timeout falls inside the held checkout",
                "Only conn-7 was checked out"
            ],
            "both current supporting assessments, never the retracted one"
        );
        assert_eq!(h1.support[0].evidence, ["obs-1", "obs-2"]);
        assert_eq!(account.questions, ["q-1"]);
        assert_eq!(
            account.would_change,
            [WouldChange {
                text: "A free connection during the wait".into(),
                source: ChangeSource::Falsifier {
                    hypothesis: "hyp-1".into()
                },
            }]
        );
        assert!(account.concerns.is_empty());
        assert!(!account.withheld);
    }

    #[test]
    fn a_ruled_out_rival_carries_its_disposition_and_the_evidence_against_it() {
        let rows = pool();
        let account = records(&rows, &[]).account("concl-1").unwrap();
        let h2 = &account.ruled_out[0];
        assert_eq!(h2.lifecycle, "rejected_within_scope");
        assert_eq!(h2.cited_revision, Some(1));
        assert_eq!(h2.revision, 2);
        let disposition = h2.disposition.as_ref().unwrap();
        assert_eq!(
            disposition.reason,
            "conn-7 was released when the callback arrived"
        );
        assert_eq!(disposition.evidence, ["obs-3"]);
        assert_eq!(h2.against.len(), 1);
        assert_eq!(h2.against[0].assessment, "assess-3");
        assert_eq!(h2.against[0].evidence, ["obs-3"]);
        assert!(account.unaddressed.is_empty());
        let lines = account.text_lines(&quote);
        assert_eq!(
            lines,
            [
                "Confirms: hyp-1 \"The callback wait held the only connection\" (confirmed by this conclusion)",
                "  Because (assess-1): \"The timeout falls inside the held checkout\"; evidence obs-1, obs-2",
                "  Because (assess-2): \"Only conn-7 was checked out\"; evidence obs-1",
                "Rules out: hyp-2 \"A leak elsewhere exhausted the pool\" (ruled out within this scope)",
                "  Set aside because: \"conn-7 was released when the callback arrived\"; evidence obs-3",
                "  Against it (assess-3): \"conn-7 came back, so nothing leaked\"; evidence obs-3",
                "Would change it: \"A free connection during the wait\" (falsifier of hyp-1)",
            ]
        );
    }

    #[test]
    fn a_rival_disposed_without_evidence_is_a_concern_and_a_receipt_warning() {
        let mut rows = pool();
        // h2 set aside by disposition alone, and its assessment retracted.
        rows[5].2 = json!({"statement": "A leak elsewhere exhausted the pool",
            "lifecycle": "retired", "question_ref": {"id": "q-1", "revision": 1},
            "rationale": "Out of scope for this log", "evidence_refs": []});
        rows[8].2["status"] = json!("retracted");
        let account = records(&rows, &[]).account("concl-1").unwrap();
        let h2 = &account.ruled_out[0];
        assert!(h2.against.is_empty());
        assert_eq!(
            h2.disposition.as_ref().unwrap().reason,
            "Out of scope for this log"
        );
        assert_eq!(
            account.concerns,
            [Concern {
                kind: ConcernKind::RuledOutWithoutEvidence,
                hypothesis: "hyp-2".into()
            }]
        );
        let warnings = account.receipt_warnings(&quote);
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].starts_with("Nothing on record counts against hyp-2"),
            "{warnings:?}"
        );
    }

    #[test]
    fn live_rivals_left_unaddressed_are_listed_with_the_flag_that_rules_them_out() {
        let mut rows = pool();
        let concl = rows.last_mut().unwrap();
        concl.2["ruled_out_refs"] = json!([]);
        rows[5].2["lifecycle"] = json!("proposed");
        let account = records(&rows, &[]).account("concl-1").unwrap();
        assert!(account.ruled_out.is_empty());
        let unaddressed: Vec<&str> = account.unaddressed.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(unaddressed, ["hyp-2"]);
        assert_eq!(
            account.receipt_warnings(&quote),
            [
                "1 other explanation of the same question is not addressed: hyp-2 \"A leak elsewhere \
              exhausted the pool\". If the evidence rules it out, add --rules-out hyp-2; if it stays \
              open, add --keeps-open hyp-2 --open-reason TEXT to say why."
            ]
        );
    }

    /// bn-39v3: a rival kept open with a reason is addressed: listed with
    /// why, never as not addressed, and the warning stops.
    #[test]
    fn a_rival_kept_open_is_addressed_and_listed_with_why() {
        let mut rows = pool();
        let concl = rows.last_mut().unwrap();
        concl.2["ruled_out_refs"] = json!([]);
        concl.2["kept_open"] = json!([{"hypothesis_ref":{"id":"hyp-2","revision":1},
            "reason":"One log cannot rule out a leak"}]);
        rows[5].2["lifecycle"] = json!("proposed");
        let account = records(&rows, &[]).account("concl-1").unwrap();
        assert!(account.unaddressed.is_empty());
        let kept: Vec<(&str, Option<&str>)> = account
            .kept_open
            .iter()
            .map(|e| (e.id.as_str(), e.open_reason.as_deref()))
            .collect();
        assert_eq!(kept, [("hyp-2", Some("One log cannot rule out a leak"))]);
        assert!(account.receipt_warnings(&quote).is_empty());
        let text = account.text_lines(&quote).join("\n");
        assert!(
            text.contains(
                "Left open: hyp-2 \"A leak elsewhere exhausted the pool\" (still open)\n  Because: \
                 \"One log cannot rule out a leak\""
            ),
            "{text}"
        );
        assert!(!text.contains("Not addressed"), "{text}");
    }

    #[test]
    fn a_withheld_rival_is_never_named_or_counted() {
        let rows = pool();
        // A lower audience may not see h2 nor the assessment against it.
        let account = records(&rows, &["hyp-2", "assess-3"])
            .account("concl-1")
            .unwrap();
        assert!(account.ruled_out.is_empty());
        assert!(account.unaddressed.is_empty());
        assert!(account.withheld);
        let json = serde_json::to_string(&account).unwrap();
        let text = account.text_lines(&quote).join("\n");
        for shown in [&json, &text] {
            assert!(!shown.contains("A leak elsewhere"), "{shown}");
            assert!(!shown.contains("hyp-2"), "{shown}");
            assert!(!shown.contains("nothing leaked"), "{shown}");
        }
        assert!(text.contains("Withheld: material bearing on these relations"));
        // Unaddressed: a withheld live rival is not counted in the warning.
        let mut rows = pool();
        rows.last_mut().unwrap().2["ruled_out_refs"] = json!([]);
        rows[5].2["lifecycle"] = json!("proposed");
        let account = records(&rows, &["hyp-2"]).account("concl-1").unwrap();
        assert!(account.unaddressed.is_empty());
        assert!(account.receipt_warnings(&quote).is_empty());
    }

    #[test]
    fn causal_factors_count_as_confirmed_and_the_conclusion_names_its_own_changes_first() {
        let mut rows = pool();
        let concl = rows.last_mut().unwrap();
        concl.2["confirmed_refs"] = json!([]);
        concl.2["ruled_out_refs"] = json!([]);
        concl.2["causal_factors"] =
            json!([{"hypothesis_ref": {"id": "hyp-1", "revision": 1}, "role": "trigger"}]);
        concl.2["would_change"] =
            json!(["Another job timed out", "A free connection during the wait"]);
        concl.2["confidence"] = json!({"level": "low", "rationale": "r",
            "limitations": [], "what_would_change_it": "A second log"});
        let account = records(&rows, &[]).account("concl-1").unwrap();
        assert_eq!(account.confirmed[0].via, Some(Via::CausalFactors));
        let changes: Vec<(&str, &ChangeSource)> = account
            .would_change
            .iter()
            .map(|change| (change.text.as_str(), &change.source))
            .collect();
        assert_eq!(
            changes,
            [
                ("Another job timed out", &ChangeSource::Conclusion),
                (
                    "A free connection during the wait",
                    &ChangeSource::Conclusion
                ),
                ("A second log", &ChangeSource::Confidence),
            ],
            "a falsifier the conclusion already states is shown once"
        );
    }

    #[test]
    fn a_conclusion_that_names_nothing_has_an_empty_account_and_prints_nothing() {
        let mut rows = pool();
        let concl = rows.last_mut().unwrap();
        concl.2["confirmed_refs"] = json!([]);
        concl.2["ruled_out_refs"] = json!([]);
        let account = records(&rows, &[]).account("concl-1").unwrap();
        assert!(account.is_empty());
        assert!(account.text_lines(&quote).is_empty());
        assert!(account.unaddressed.is_empty(), "no question is known");
    }

    #[test]
    fn a_rival_named_against_the_claim_is_not_ruled_out_and_a_confirmed_one_that_ended_is_a_concern()
     {
        let mut rows = pool();
        rows[4].2["lifecycle"] = json!("retired");
        rows[5].2["lifecycle"] = json!("active");
        let concl = rows.last_mut().unwrap();
        concl.2["ruled_out_refs"] = json!([]);
        concl.2["contradiction_refs"] =
            json!([{"id": "hyp-2", "revision": 1}, {"id": "obs-3", "revision": 1}]);
        let account = records(&rows, &[]).account("concl-1").unwrap();
        let named: Vec<&str> = account
            .named_against
            .iter()
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(named, ["hyp-2"]);
        assert!(
            account.unaddressed.is_empty(),
            "named against it is addressed"
        );
        assert_eq!(account.concerns[0].kind, ConcernKind::ConfirmedNotLive);
    }

    /// bn-2uep: the pool case with a second conclusion that confirms the
    /// other explanation of the same question.
    fn two_answers(second: Value) -> Vec<(String, u64, Value)> {
        let mut rows = pool();
        rows.last_mut().unwrap().2["ruled_out_refs"] = json!([]);
        rows[5].2["lifecycle"] = json!("proposed");
        rows.push(("concl-2".into(), 1, second));
        rows
    }

    fn unaddressed(
        rows: &[(String, u64, Value)],
        hidden: &[&str],
        id: &str,
    ) -> (Vec<String>, bool) {
        let account = records(rows, hidden).account(id).unwrap();
        (
            account.unaddressed.iter().map(|e| e.id.clone()).collect(),
            account.withheld,
        )
    }

    #[test]
    fn an_explanation_another_current_conclusion_confirms_is_not_a_rival() {
        let none = (Vec::<String>::new(), false);
        for confirms in [
            json!({"status": "candidate", "confirmed_refs": [{"id": "hyp-2", "revision": 1}]}),
            json!({"status": "validated",
                "causal_factors": [{"hypothesis_ref": {"id": "hyp-2", "revision": 1}}]}),
        ] {
            let rows = two_answers(confirms);
            assert_eq!(unaddressed(&rows, &[], "concl-1"), none);
            let account = records(&rows, &[]).account("concl-1").unwrap();
            assert!(account.receipt_warnings(&quote).is_empty());
            // It works in the other direction too.
            assert_eq!(unaddressed(&rows, &[], "concl-2"), none);
        }
    }

    #[test]
    fn a_confirmer_that_no_longer_counts_leaves_the_rival_unaddressed() {
        for ended in [
            json!({"status": "superseded"}),
            json!({"status": "rejected"}),
            json!({"status": "retracted"}),
            json!({"status": "candidate", "retracted": true}),
        ] {
            let mut second = ended;
            second["confirmed_refs"] = json!([{"id": "hyp-2", "revision": 1}]);
            let rows = two_answers(second);
            assert_eq!(unaddressed(&rows, &[], "concl-1").0, ["hyp-2"]);
        }
    }

    #[test]
    fn an_explanation_the_conclusions_disagree_about_stays_a_rival() {
        let hyp = json!({"id": "hyp-2", "revision": 1});
        for (contest, counts) in [
            (json!({"ruled_out_refs": [hyp]}), true),
            (json!({"contradiction_refs": [hyp]}), true),
            (
                json!({"kept_open": [{"hypothesis_ref": hyp, "reason": "r"}]}),
                true,
            ),
            (
                json!({"ruled_out_refs": [hyp], "status": "superseded"}),
                false,
            ),
        ] {
            let mut rows = two_answers(json!({"status": "candidate", "confirmed_refs": [hyp]}));
            rows.push(("concl-3".into(), 1, contest.clone()));
            let expected: &[&str] = if counts { &["hyp-2"] } else { &[] };
            assert_eq!(unaddressed(&rows, &[], "concl-1").0, expected, "{contest}");
        }
    }

    #[test]
    fn a_withheld_confirmer_settles_nothing_and_is_disclosed_as_withheld() {
        let rows = two_answers(
            json!({"status": "candidate", "confirmed_refs": [{"id": "hyp-2", "revision": 1}]}),
        );
        let (listed, withheld) = unaddressed(&rows, &["concl-2"], "concl-1");
        assert_eq!(listed, ["hyp-2"]);
        assert!(withheld);
    }
}
