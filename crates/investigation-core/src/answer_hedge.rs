//! Review-status words and uncertainty hedges in the answer sentence
//! (bn-1s06, bn-2pad): one warning family.
//!
//! In close3 and close5, most wrong answers named the explanation the
//! evidence supported and then hedged it: "provisional", then, once
//! `report check` warned on that, "not confirmed", "undetermined", "remain
//! open". The status words state review status, which the status line and
//! the record's status already give, so they warn wherever they stand in
//! the answer. A hedge can be the honest answer: it warns only when the
//! case records evidence for the answer and nothing against it. The answer
//! then claims less than its cited evidence supports, and the warning names
//! both honest routes: state the answer the evidence supports and keep its
//! limits as limits, or record the evidence that justifies the hedge.
//!
//! Low false positives come first:
//! - two small, explicit lists of words, matched as whole words or phrases;
//! - words inside double quotes or code are a quote, not the answer's own;
//! - a hedge followed by "that" ("not established that the server
//!   regressed") states what the evidence does not show, which can be the
//!   answer itself, and is not counted;
//! - "may", "might", "plausible" and "cannot tell" are not on the list: in
//!   the fixtures and the ADR 0035 samples they carry honest uncertainty
//!   about an effect too small to measure;
//! - a hedge warns only when a current assessment supports what the answer
//!   affirms (or, for an answer that affirms nothing, a rival it keeps open)
//!   and nothing recorded argues against it ([`Footing::unhedged`]), or
//!   everything recorded against it is an assessment that newer evidence
//!   answered, which the warning names and asks about without dismissing it
//!   ([`Footing::rests_on_answered`], bn-ohe6).

use std::collections::BTreeSet;

use serde_json::Value;

use crate::{
    command::RevisionRef,
    identity::{Id, Kind},
    prose::{code_ranges, inside, quoted_ranges},
    state::State,
};

/// Words that state review status, not evidence (bn-1s06): the status line
/// gives the review status, and the answer states what the evidence
/// supports. Longer forms first, so "not yet validated" is found before
/// "not validated".
pub const STATUS_WORDS: &[&str] = &[
    "not yet validated",
    "not validated",
    "not yet reviewed",
    "not yet established",
    "not yet confirmed",
    "pending review",
    "awaiting review",
    "leading answer",
    "provisionally",
    "provisional",
    "tentatively",
    "tentative",
];

/// Words that hedge the answer itself (bn-2pad): honest when the case
/// records evidence against the answer or for a rival, an under-claim when
/// it records only evidence for it. Longer forms first.
pub const HEDGE_WORDS: &[&str] = &[
    "has not been confirmed",
    "has not been established",
    "cannot be confirmed",
    "cannot be determined",
    "could not be determined",
    "not been confirmed",
    "not been established",
    "not confirmed",
    "not established",
    "not determined",
    "not proven",
    "not settled",
    "unconfirmed",
    "unproven",
    "undetermined",
    "unresolved",
    "inconclusive",
    "remains open",
    "remain open",
    "still open",
    "unclear whether",
    "unclear if",
    "it is unclear",
    "unknown whether",
    "possibly",
    "perhaps",
];

/// What a review checks, both ways (bn-2pad): the brief's review section,
/// the review dry run and the review handoff say it.
pub const REVIEW_GROUNDS: &str = "Check the answer against its cited evidence both ways: object \
when it claims more than that evidence supports, or less, as when it hedges (\"not confirmed\", \
\"remains open\") with nothing recorded against it; the objection names the firmer statement \
the evidence supports. A limit that does not argue against the answer is a caveat, not a \
reason to weaken it. Ask: does a hedge or a rival kept open contradict a recorded intervention \
result (an observation the answer cites showing that the change made the difference)? Then it \
claims too little.";

/// The same, short, for the brief's bounded envelope.
pub const REVIEW_GROUNDS_SHORT: &str = "Object when the answer claims more, or less, than its \
cited evidence supports. Ask: does a hedge or a rival kept open contradict a recorded intervention \
result it cites?";

/// One sentence of a text with status or hedge words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerWords {
    /// The sentence's byte range in the text.
    pub start: usize,
    pub end: usize,
    /// Status words found, in their [`STATUS_WORDS`] form, once each.
    pub status: Vec<&'static str>,
    /// Hedge words found, in their [`HEDGE_WORDS`] form, once each.
    pub hedges: Vec<&'static str>,
}

/// Each sentence of `text` with status or hedge words, in order: by the
/// sentence's start, then its words in the order found.
pub fn find(text: &str) -> Vec<AnswerWords> {
    let code = code_ranges(text);
    let quoted = quoted_ranges(text, &code);
    let skipped = |at: usize| inside(&code, at) || inside(&quoted, at);
    let mut found: Vec<AnswerWords> = Vec::new();
    let mut taken: Vec<(usize, usize)> = Vec::new();
    for (list, status) in [(STATUS_WORDS, true), (HEDGE_WORDS, false)] {
        for (offset, words) in phrase_matches(text, list) {
            let end = offset + words.len();
            if skipped(offset) || taken.iter().any(|(from, to)| offset < *to && *from < end) {
                continue;
            }
            if !status && followed_by_that(text, end) {
                continue;
            }
            taken.push((offset, end));
            let (start, stop) = sentence_around(text, offset);
            let at = match found.iter().position(|item| item.start == start) {
                Some(at) => at,
                None => {
                    found.push(AnswerWords {
                        start,
                        end: stop,
                        status: Vec::new(),
                        hedges: Vec::new(),
                    });
                    found.len() - 1
                }
            };
            let entry = if status {
                &mut found[at].status
            } else {
                &mut found[at].hedges
            };
            if !entry.contains(&words) {
                entry.push(words);
            }
        }
    }
    found.sort_by_key(|item| item.start);
    found
}

/// Whether the words ending at byte `end` are followed by "that": "not
/// established that X" says what the evidence does not show.
fn followed_by_that(text: &str, end: usize) -> bool {
    let rest = text[end..].trim_start_matches(' ');
    rest.get(..4)
        .is_some_and(|word| word.eq_ignore_ascii_case("that"))
        && rest[4..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric())
}

/// Each of `phrases` in `text`, as a whole word or phrase, without regard
/// to case: its byte offset and its form. A phrase that overlaps one found
/// earlier in the list is skipped, so list longer forms first.
pub fn phrase_matches(text: &str, phrases: &[&'static str]) -> Vec<(usize, &'static str)> {
    // ASCII lowercase keeps every byte offset.
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let boundary = |at: usize| at >= bytes.len() || !bytes[at].is_ascii_alphanumeric();
    let mut found: Vec<(usize, &'static str)> = Vec::new();
    for words in phrases {
        let mut from = 0;
        while let Some(at) = lower[from..].find(words) {
            let start = from + at;
            let end = start + words.len();
            from = end;
            let before = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let taken = found
                .iter()
                .any(|(other, form)| start < other + form.len() && *other < end);
            if before && boundary(end) && !taken {
                found.push((start, words));
            }
        }
    }
    found.sort_unstable();
    found
}

/// The byte range of the sentence of `text` that holds `offset`: from after
/// the last `.`, `!` or `?` followed by a space before it, to the next one
/// or the end.
pub fn sentence_around(text: &str, offset: usize) -> (usize, usize) {
    let ends = |at: usize| {
        let bytes = text.as_bytes();
        matches!(bytes[at], b'.' | b'!' | b'?') && bytes.get(at + 1).is_some_and(|b| *b == b' ')
    };
    let start = (0..offset)
        .rev()
        .find(|at| ends(*at))
        .map_or(0, |at| at + 2);
    let end = (offset..text.len())
        .find(|at| ends(*at))
        .map_or(text.len(), |at| at + 1);
    (start, end)
}

/// What the case records for and against a conclusion (bn-2pad), from its
/// body: the hypotheses it affirms and the rivals it leaves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Footing {
    /// The hypotheses the answer affirms.
    pub affirmed: Vec<Id>,
    /// Current assessments that support what the answer affirms.
    pub support: Vec<Id>,
    /// Records against the answer: its named contradictions, current
    /// assessments that contradict what it affirms or support a rival it
    /// keeps open, or support a rival it rules out that no current
    /// assessment contradicts (bn-ohe6).
    pub contrary: Vec<Id>,
    /// Open objections to it.
    pub objections: Vec<Id>,
    /// Current assessments against the answer, or for a rival it rules
    /// out, that a later assessment of the same hypothesis answers the other
    /// way on newer evidence, and that the answer does not name as a
    /// contradiction (bn-ohe6): each may no longer stand. Never dismissed:
    /// one that is in `contrary` stays there.
    pub answered: Vec<Answered>,
}

/// A current assessment that a later one answered (bn-ohe6): `by` are
/// current assessments of the same hypothesis with the opposite relation
/// (supports against contradicts) that weigh newer evidence: evidence from a
/// source acquired after every source of the assessment's own evidence, or
/// the assessment's own evidence weighed again later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub assessment: Id,
    /// Its subject.
    pub hypothesis: Id,
    /// Its relation: contradicts (on what the answer affirms) or supports
    /// (on a rival).
    pub relation: String,
    /// The evidence it cites.
    pub evidence: Vec<Id>,
    /// The later assessments that answer it, in record order.
    pub by: Vec<Id>,
    /// It counts against the answer (it is in [`Footing::contrary`]). Support
    /// for a rival the answer rules out on a current contradicting
    /// assessment does not: the answer has weighed it.
    pub counts: bool,
}

impl Footing {
    /// Evidence for the answer and nothing recorded against it: a hedge
    /// then claims less than the evidence supports.
    pub fn unhedged(&self) -> bool {
        !self.support.is_empty()
            && !self.affirmed.is_empty()
            && self.contrary.is_empty()
            && self.objections.is_empty()
    }

    /// Evidence for the answer, and everything recorded against it is an
    /// assessment a later one answered (bn-ohe6): the hedge rests on records
    /// that may no longer stand. They still count against the answer until
    /// someone supersedes them or names them as a contradiction.
    pub fn rests_on_answered(&self) -> bool {
        !self.support.is_empty()
            && !self.affirmed.is_empty()
            && !self.contrary.is_empty()
            && self.objections.is_empty()
            && self
                .contrary
                .iter()
                .all(|id| self.answered_one(*id).is_some())
    }

    /// A hedge warns: [`Self::unhedged`] or [`Self::rests_on_answered`].
    pub fn warns(&self) -> bool {
        self.unhedged() || self.rests_on_answered()
    }

    /// The answered record behind `assessment`, when it is one.
    pub fn answered_one(&self, assessment: Id) -> Option<&Answered> {
        self.answered
            .iter()
            .find(|answered| answered.assessment == assessment)
    }
}

/// The hypotheses named in `body[field]`, a list of references or of
/// objects holding one under `key`.
fn named(body: &Value, field: &str, key: Option<&str>) -> Vec<Id> {
    body[field]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let reference = key.map_or(item, |key| &item[key]);
            crate::input::decode::<RevisionRef>(reference)
                .ok()
                .map(|reference| reference.id)
        })
        .collect()
}

/// One current assessment of the case, as the footing reads it.
struct Weighed {
    id: Id,
    subject: Id,
    relation: String,
    evidence: Vec<Id>,
    /// The journal sequence of its first revision.
    first: u64,
}

/// The journal sequence of a record's first revision.
fn first_sequence(state: &State, id: Id) -> Option<u64> {
    let first = state.history(id).next().or_else(|| state.current(id))?;
    Some(first.header.acceptance_sequence)
}

/// The latest first-revision sequence of the sources `evidence` traces to;
/// `None` when none traces to a source (an assertion, say).
fn newest_source(state: &State, evidence: &[Id]) -> Option<u64> {
    evidence
        .iter()
        .filter_map(|id| state.current(*id))
        .flat_map(|record| crate::origin_ops::acquisitions(state, record))
        .filter_map(|source| first_sequence(state, source))
        .max()
}

/// The current assessments that answer `weighed` (bn-ohe6): of the same
/// subject, with the opposite relation, weighing newer evidence than it
/// does: evidence from a source acquired after every source of its evidence
/// (whenever the assessment was recorded: close5 1204 r0011 recorded both in
/// one batch), or its own evidence weighed again in a later record.
fn answered_by(state: &State, weighed: &Weighed, all: &[Weighed]) -> Vec<Id> {
    let opposite = match weighed.relation.as_str() {
        "supports" => "contradicts",
        "contradicts" => "supports",
        _ => return Vec::new(),
    };
    let own = newest_source(state, &weighed.evidence);
    all.iter()
        .filter(|later| {
            later.subject == weighed.subject
                && later.relation == opposite
                && ((later.first > weighed.first
                    && later
                        .evidence
                        .iter()
                        .any(|cited| weighed.evidence.contains(cited)))
                    || own.is_some_and(|own| {
                        later.evidence.iter().any(|cited| {
                            newest_source(state, std::slice::from_ref(cited))
                                .is_some_and(|newer| newer > own)
                        })
                    }))
        })
        .map(|later| later.id)
        .collect()
}

/// The footing of a conclusion `body` in `case`; `conclusion` is its ID once
/// recorded, for its open objections.
///
/// What the answer affirms: the hypotheses it confirms and its causal
/// factors. An answer that affirms none affirms the rivals it keeps open that
/// a current assessment supports. The rest of the rivals it keeps open, and
/// those it rules out, are its rivals. Against it: a contradiction it names;
/// a current assessment that contradicts what it affirms, supports a rival
/// it keeps open, or supports a rival it rules out that no current
/// assessment contradicts (bn-ohe6: one that some current assessment
/// contradicts, the answer has weighed); and two or more supported rivals
/// kept open with none affirmed, since the evidence then leaves a choice
/// between them. Each assessment against the answer or for a rival that a
/// later one answered is listed in [`Footing::answered`].
pub fn footing(state: &State, case: Id, body: &Value, conclusion: Option<Id>) -> Footing {
    let weighed: Vec<Weighed> = state
        .records_of_kind(Kind::Assessment)
        .filter(|record| record.header.case_id == case && record.body["status"] == "current")
        .filter_map(|record| {
            let subject = crate::input::decode::<RevisionRef>(&record.body["subject_ref"]).ok()?;
            let relation = record.body["relation"].as_str()?.to_owned();
            Some(Weighed {
                id: record.header.id,
                subject: subject.id,
                relation,
                evidence: named(&record.body, "evidence_refs", None),
                first: first_sequence(state, record.header.id)?,
            })
        })
        .collect();
    let assessments: Vec<(Id, Id, String)> = weighed
        .iter()
        .map(|item| (item.id, item.subject, item.relation.clone()))
        .collect();
    let supported = |hypothesis: &Id| {
        assessments
            .iter()
            .any(|(_, subject, relation)| subject == hypothesis && relation == "supports")
    };
    let contradicted = |hypothesis: &Id| {
        assessments
            .iter()
            .any(|(_, subject, relation)| subject == hypothesis && relation == "contradicts")
    };
    let mut affirmed: BTreeSet<Id> = named(body, "confirmed_refs", None)
        .into_iter()
        .chain(named(body, "causal_factors", Some("hypothesis_ref")))
        .collect();
    let kept_open = named(body, "kept_open", Some("hypothesis_ref"));
    let mut footing = Footing::default();
    if affirmed.is_empty() {
        affirmed = kept_open.iter().copied().filter(supported).collect();
        if affirmed.len() > 1 {
            // Two supported rivals and no answer between them: the hedge
            // reports the evidence.
            footing.contrary.extend(affirmed.iter().copied());
        }
    }
    footing.affirmed = affirmed.iter().copied().collect();
    let ruled_out: BTreeSet<Id> = named(body, "ruled_out_refs", None)
        .into_iter()
        .filter(|hypothesis| !affirmed.contains(hypothesis))
        .collect();
    let rivals: BTreeSet<Id> = kept_open
        .into_iter()
        .filter(|hypothesis| !affirmed.contains(hypothesis))
        .chain(ruled_out.iter().copied())
        .collect();
    let named_against = named(body, "contradiction_refs", None);
    footing.contrary.extend(named_against.iter().copied());
    for item in &weighed {
        let (id, subject, relation) = (item.id, item.subject, item.relation.as_str());
        let against = if affirmed.contains(&subject) {
            match relation {
                "supports" => {
                    footing.support.push(id);
                    false
                }
                "contradicts" => {
                    footing.contrary.push(id);
                    true
                }
                _ => false,
            }
        } else if rivals.contains(&subject) && relation == "supports" {
            // A rival the answer rules out with a current assessment that
            // contradicts it: the answer has weighed this support (bn-ohe6).
            if !(ruled_out.contains(&subject) && contradicted(&subject)) {
                footing.contrary.push(id);
            }
            true
        } else {
            false
        };
        // An assessment the answer names as a contradiction, or whose
        // evidence it names, is one it holds against itself: not asked about.
        if against
            && !named_against.contains(&id)
            && !item
                .evidence
                .iter()
                .any(|cited| named_against.contains(cited))
        {
            let by = answered_by(state, item, &weighed);
            if !by.is_empty() {
                footing.answered.push(Answered {
                    assessment: id,
                    hypothesis: subject,
                    relation: relation.to_owned(),
                    evidence: item.evidence.clone(),
                    by,
                    counts: footing.contrary.contains(&id),
                });
            }
        }
    }
    if let Some(conclusion) = conclusion {
        footing.objections =
            crate::objection_policy::open_objections(state, case, &[conclusion].into())
                .unwrap_or_default()
                .iter()
                .map(|objection| objection.objection_ref.id)
                .collect();
    }
    footing
}

/// Up to three IDs, then how many more.
fn ids_text(ids: &[Id]) -> String {
    let mut shown: Vec<String> = ids.iter().take(3).map(Id::to_string).collect();
    if ids.len() > 3 {
        shown.push(format!("{} more", ids.len() - 3));
    }
    shown.join(", ")
}

fn quoted_words(words: &[&str]) -> String {
    words
        .iter()
        .map(|word| format!("\"{word}\""))
        .collect::<Vec<_>>()
        .join(" and ")
}

/// Where a warning of the family stands and what it offers.
pub struct Place<'a> {
    /// Where the words are: "the Summary", "the statement".
    pub place: &'a str,
    /// What gives the review status: "The status line gives the review
    /// status."
    pub status_note: &'a str,
    /// The answers the words belong to: "concl-1", or "concl-1 and concl-2".
    pub answers: &'a str,
    /// Where limits go: "under Limits".
    pub limits: &'a str,
    /// The command that records a contradiction on the answer.
    pub contradiction: &'a str,
}

/// The family's warning for one sentence (bn-1s06, bn-2pad), or `None` when
/// there is nothing to say: status words always; hedge words only when
/// `unhedged` holds the footing, merged over the answers, that warns
/// ([`Footing::warns`]). A footing whose contrary records are all answered
/// ones ([`Footing::rests_on_answered`]) gets the bn-ohe6 text, which asks
/// whether they stand.
pub fn message(
    at: &Place<'_>,
    found: &AnswerWords,
    sentence: &str,
    unhedged: Option<&Footing>,
) -> Option<String> {
    let hedges = if unhedged.is_some() {
        found.hedges.as_slice()
    } else {
        &[]
    };
    if found.status.is_empty() && hedges.is_empty() {
        return None;
    }
    let place = at.place;
    let said = match (found.status.is_empty(), hedges.is_empty()) {
        (false, true) => format!("{place} says {}", quoted_words(&found.status)),
        (true, false) => format!("{place} hedges the answer with {}", quoted_words(hedges)),
        _ => format!(
            "{place} says {} and hedges the answer with {}",
            quoted_words(&found.status),
            quoted_words(hedges)
        ),
    };
    let mut text = format!("{said}: \"{sentence}\"");
    if !found.status.is_empty() {
        text.push(' ');
        text.push_str(at.status_note);
    }
    match unhedged.filter(|_| !hedges.is_empty()) {
        None => {
            text.push_str(&format!(
                " State the answer the evidence supports; put limits and caveats {}.",
                at.limits
            ));
        }
        Some(footing) if !footing.contrary.is_empty() => {
            // bn-ohe6: everything against the answer is an assessment a later
            // one answered. It still counts; the warning asks whether it
            // stands.
            let rests: Vec<String> = footing
                .contrary
                .iter()
                .filter_map(|id| footing.answered_one(*id))
                .take(3)
                .map(|answered| {
                    format!(
                        "{} ({} {}), which {} answered later on newer evidence",
                        answered.assessment,
                        answered.relation,
                        answered.hypothesis,
                        ids_text(&answered.by)
                    )
                })
                .collect();
            let first = footing
                .contrary
                .iter()
                .find_map(|id| footing.answered_one(*id));
            let supersede = first.map_or_else(String::new, |answered| {
                let mut argv = format!(
                    "assessment supersede {} --relation RELATION",
                    answered.assessment
                );
                for evidence in &answered.evidence {
                    argv.push_str(&format!(" --evidence {evidence}"));
                }
                argv.push_str(" --reason TEXT");
                argv
            });
            text.push_str(&format!(
                " {} support{} {}, the explanation {} gives, and the hedge rests only on \
                 records a later assessment answered: {}. If such a record no longer stands, \
                 supersede it with the judgement that stands now ({supersede}) and state the \
                 answer the evidence supports, with its limits {}; if it still stands, name it \
                 against the answer ({}) and keep the hedge.",
                ids_text(&footing.support),
                if footing.support.len() == 1 { "s" } else { "" },
                ids_text(&footing.affirmed),
                at.answers,
                rests.join("; "),
                at.limits,
                at.contradiction
            ));
        }
        Some(footing) => {
            text.push_str(&format!(
                " {} support{} {}, the explanation {} gives, and nothing recorded argues against \
                 it: no current assessment contradicts it or supports a rival it has not \
                 ruled out on contrary evidence, no contradiction is \
                 named, and no objection is open. Either state the answer the evidence supports \
                 and put its limits {}, or record the evidence that justifies the hedge: an \
                 assessment that contradicts it or supports a rival (assessment add HYP_ID \
                 --relation contradicts|supports --evidence OBS_ID --reason TEXT), or a record \
                 against it ({}). A limit that does not argue against the answer, such as an \
                 origin nobody recorded or a missing control, is a caveat, not a hedge.",
                ids_text(&footing.support),
                if footing.support.len() == 1 { "s" } else { "" },
                ids_text(&footing.affirmed),
                at.answers,
                at.limits,
                at.contradiction
            ));
        }
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<(Vec<&'static str>, Vec<&'static str>, String)> {
        find(text)
            .into_iter()
            .map(|item| {
                (
                    item.status.clone(),
                    item.hedges.clone(),
                    text[item.start..item.end].to_owned(),
                )
            })
            .collect()
    }

    #[test]
    fn finds_hedges_and_status_words_by_sentence() {
        let text = "The option strips the zero. Whether the client or the library causes it is \
                    undetermined. Provisional: two rivals remain open.";
        assert_eq!(
            words(text),
            vec![
                (
                    vec![],
                    vec!["undetermined"],
                    "Whether the client or the library causes it is undetermined.".to_owned()
                ),
                (
                    vec!["provisional"],
                    vec!["remain open"],
                    "Provisional: two rivals remain open.".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn a_firm_answer_has_no_words() {
        for text in [
            "The leading-zero option on the nine scanners strips the zero.",
            "Server processing did not regress: p99 moved from 220 to 224 ms.",
            "The fix may be deployed after the window.",
            "Undeterminedness is a word nobody uses.",
            "The log says \"cause not confirmed\" in its header.",
            "The note's `not confirmed` flag is set.",
        ] {
            assert!(find(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_hedge_before_that_states_what_the_evidence_does_not_show() {
        assert!(find("Not established that 9.2 regressed server-side processing.").is_empty());
        assert!(find("It is not established, that is the point.").len() == 1);
        assert_eq!(
            find("The cause is not established: the runs used different hosts.")[0].hedges,
            vec!["not established"]
        );
    }

    #[test]
    fn status_words_win_over_the_hedges_they_hold() {
        let found = find("The cause is not yet established.");
        assert_eq!(found[0].status, vec!["not yet established"]);
        assert!(found[0].hedges.is_empty());
    }

    #[test]
    fn the_message_names_both_routes() {
        let found = &find("The cause is undetermined.")[0];
        let at = Place {
            place: "the statement",
            status_note: "",
            answers: "concl-1",
            limits: "as caveats",
            contradiction: "conclusion amend concl-1 --contradiction ID --reason TEXT",
        };
        let footing = Footing {
            affirmed: vec!["hyp-12k".parse().unwrap()],
            support: vec!["assess-1xu".parse().unwrap()],
            ..Footing::default()
        };
        let text = message(&at, found, "The cause is undetermined.", Some(&footing)).unwrap();
        assert!(text.starts_with(
            "the statement hedges the answer with \"undetermined\": \"The cause is undetermined.\""
        ));
        assert!(text.contains("Either state the answer the evidence supports"));
        assert!(text.contains("record the evidence that justifies the hedge"));
        assert!(message(&at, found, "The cause is undetermined.", None).is_none());
    }

    #[test]
    fn a_hedge_on_answered_records_names_them_and_both_routes() {
        let found = &find("The cause is not established.")[0];
        let at = Place {
            place: "the statement",
            status_note: "",
            answers: "concl-1",
            limits: "as caveats",
            contradiction: "conclusion amend concl-1 --contradiction ID --reason TEXT",
        };
        let old: Id = "assess-275".parse().unwrap();
        let footing = Footing {
            affirmed: vec!["hyp-129".parse().unwrap()],
            support: vec!["assess-1gm".parse().unwrap()],
            contrary: vec![old],
            answered: vec![Answered {
                assessment: old,
                hypothesis: "hyp-129".parse().unwrap(),
                relation: "contradicts".into(),
                evidence: vec!["obs-1bz".parse().unwrap()],
                by: vec!["assess-1gm".parse().unwrap()],
                counts: true,
            }],
            ..Footing::default()
        };
        assert!(!footing.unhedged());
        assert!(footing.rests_on_answered() && footing.warns());
        let text = message(&at, found, "The cause is not established.", Some(&footing)).unwrap();
        assert!(text.contains(
            "the hedge rests only on records a later assessment answered: assess-275 (contradicts \
             hyp-129), which assess-1gm answered later on newer evidence"
        ));
        assert!(text.contains(
            "assessment supersede assess-275 --relation RELATION --evidence obs-1bz --reason TEXT"
        ));
        assert!(text.contains("conclusion amend concl-1 --contradiction ID --reason TEXT"));

        // A contrary record that nothing answered keeps the hedge quiet.
        let mut held = footing.clone();
        held.contrary.push("assess-9zz".parse().unwrap());
        assert!(!held.warns());
    }
}
