//! Which reviews a later review supersedes, and which reviews are current
//! (ADR 0033).
//!
//! A review is superseded by a later review of the same subject by the same
//! recording actor when the later review names it in `supersedes`, or when
//! the later review is a validation review that answers (`objection_refs`)
//! an Objection raised in the earlier one (`review_ref`). Supersession is
//! read from the later review at read time. The earlier review is not
//! revised: it stays in the case at its revision, with its verdict, and
//! everything that cites it keeps its citation. A superseded review raises
//! no `review.stale_read_set` gap, and views say "superseded by" the review
//! that replaced it.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use crate::{
    basis::ObjectionBody,
    command::RevisionRef,
    identity::{Id, Kind},
    state::{Record, State},
};

/// How a review stands now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ReviewStanding {
    /// Nothing it read has changed in a way it must recheck.
    Current,
    /// Records it read have changed since: `changed` names the revisions it
    /// read.
    Stale { changed: Vec<RevisionRef> },
    /// A later review by the same reviewer replaced it.
    Superseded {
        by: RevisionRef,
        /// `supersedes` when the later review names it; `answered_objection`
        /// when the later review answers an objection raised in it.
        how: SupersededHow,
    },
}

impl ReviewStanding {
    /// One word: `current`, `stale` or `superseded`.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Stale { .. } => "stale",
            Self::Superseded { .. } => "superseded",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SupersededHow {
    Supersedes,
    AnsweredObjection,
}

fn reference(value: &Value) -> Option<RevisionRef> {
    serde_json::from_value(value.clone()).ok()
}

fn refs(value: &Value) -> Vec<RevisionRef> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(reference)
        .collect()
}

fn subject(record: &Record) -> Option<Id> {
    reference(&record.body["subject_ref"]).map(|subject| subject.id)
}

/// Whether `later` may supersede `earlier`: both reviews of one subject,
/// recorded by one actor, `earlier` created first.
fn replaces(state: &State, earlier: &Record, later: &Record) -> bool {
    earlier.header.id != later.header.id
        && earlier.header.id.kind() == Kind::Review
        && earlier.header.case_id == later.header.case_id
        && earlier.header.recorded_by == later.header.recorded_by
        && subject(earlier).is_some()
        && subject(earlier) == subject(later)
        && state.creation_rank(earlier.header.id) < state.creation_rank(later.header.id)
}

/// The reviews `later` supersedes, with how, in the order it names them.
fn superseded_by_one(state: &State, later: &Record) -> Vec<(Id, SupersededHow)> {
    let mut found = Vec::new();
    for named in refs(&later.body["supersedes"]) {
        found.push((named.id, SupersededHow::Supersedes));
    }
    if later.body["kind"] == "validation" {
        for objection in refs(&later.body["objection_refs"]) {
            let raised_in = state
                .revision(objection)
                .and_then(|record| {
                    serde_json::from_value::<ObjectionBody>(record.body.clone()).ok()
                })
                .and_then(|body| body.review_ref);
            if let Some(review) = raised_in {
                found.push((review.id, SupersededHow::AnsweredObjection));
            }
        }
    }
    found
        .into_iter()
        .filter(|(id, _)| {
            state
                .current(*id)
                .is_some_and(|earlier| replaces(state, earlier, later))
        })
        .collect()
}

/// Every superseded review of `case`, with the review that superseded it
/// first (in creation order) and how.
pub fn superseded(state: &State, case: Id) -> BTreeMap<Id, (RevisionRef, SupersededHow)> {
    let mut reviews: Vec<&Record> = state
        .records()
        .filter(|record| record.header.case_id == case && record.header.id.kind() == Kind::Review)
        .collect();
    reviews.sort_by_key(|record| state.creation_rank(record.header.id));
    let mut out = BTreeMap::new();
    for later in reviews {
        for (id, how) in superseded_by_one(state, later) {
            out.entry(id).or_insert((later.reference(), how));
        }
    }
    out
}

/// The review that superseded `review`, if any.
pub fn superseded_by(state: &State, review: &Record) -> Option<(RevisionRef, SupersededHow)> {
    superseded(state, review.header.case_id).remove(&review.header.id)
}

/// The revisions in `review`'s read set that changed since in a way its
/// reader must recheck: the predicate of the `review.stale_read_set` gap
/// rule and of the freshness index ([`crate::freshness::benign_successor_for`]).
pub fn stale_reads(state: &State, case: Id, review: &Record) -> Vec<RevisionRef> {
    refs(&review.body["read_set"])
        .into_iter()
        .filter(|reference| {
            state
                .current(reference.id)
                .is_some_and(|current| current.reference() != *reference)
                && crate::freshness::benign_successor_for(state, case, *reference, review).is_none()
        })
        .collect()
}

/// How `review` stands now, given the case's supersessions.
pub fn standing(
    state: &State,
    superseded: &BTreeMap<Id, (RevisionRef, SupersededHow)>,
    review: &Record,
) -> ReviewStanding {
    if let Some((by, how)) = superseded.get(&review.header.id) {
        return ReviewStanding::Superseded { by: *by, how: *how };
    }
    let changed = stale_reads(state, review.header.case_id, review);
    if changed.is_empty() {
        ReviewStanding::Current
    } else {
        ReviewStanding::Stale { changed }
    }
}

/// The reviews a submission names in `supersedes`, checked against the
/// recording actor and the subject: each must be a review of `subject`
/// recorded by `actor` and not superseded already. Returns the refusal
/// message for the first that is not.
pub(crate) fn check_named(
    state: &State,
    case: Id,
    actor: &crate::header::Actor,
    subject: Id,
    named: &[RevisionRef],
) -> Result<(), (usize, String)> {
    let already = superseded(state, case);
    for (index, reference) in named.iter().enumerate() {
        let Some(record) = state.revision(*reference) else {
            continue;
        };
        let id = reference.id;
        if self::subject(record) != Some(subject) {
            let reviewed = self::subject(record)
                .map_or_else(|| "another record".to_owned(), |id| id.to_string());
            return Err((
                index,
                format!(
                    "{id} reviews {reviewed}, not {subject}: a review supersedes only an earlier \
                     review of the same subject. Leave {id} out of supersedes."
                ),
            ));
        }
        if &record.header.recorded_by != actor {
            return Err((
                index,
                format!(
                    "{id} was recorded by {}, not {actor}: a review supersedes only the same \
                     reviewer's earlier review. Another reviewer's review stays beside this one; \
                     leave {id} out of supersedes.",
                    record.header.recorded_by
                ),
            ));
        }
        if let Some((by, _)) = already.get(&id) {
            return Err((
                index,
                format!(
                    "{id} is already superseded by {}. Leave it out of supersedes.",
                    by.id
                ),
            ));
        }
    }
    Ok(())
}
