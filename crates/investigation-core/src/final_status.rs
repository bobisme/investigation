//! Whether a case's report may say "Final." (ADR 0035 item 4; bn-i2dd).
//!
//! A report says "Final." only when the case is closed and each current
//! conclusion is validated, current and has no open objection. A closed case
//! is not enough: a review can object, or make a validation stale, after the
//! close. `report check` refuses a "Final." that breaks this, `report draft`
//! writes "Draft." and names what stands in the way, and the export headline
//! reads it the same way, so no surface says "Final." while another says
//! "Draft.".

use serde_json::Value;

use crate::{
    freshness::{Freshness, FreshnessIndex},
    identity::{Id, Kind},
    state::{Record, State},
};

/// One thing that stands between the case and a "Final." report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FinalBlocker {
    /// A current conclusion has open objections.
    Objection { conclusion: Id, objections: Vec<Id> },
    /// A validated conclusion is stale or needs review.
    NeedsReview(Id),
    /// A current conclusion is not validated; `status` is its status word.
    NotValidated { conclusion: Id, status: String },
    /// The case is not closed.
    NotClosed,
}

/// Whether a record body no longer counts: retracted, withdrawn, rejected or
/// superseded. `report check` reads observations by it too.
pub fn inactive(body: &Value) -> bool {
    body["retracted"] == true
        || matches!(
            body["status"].as_str(),
            Some("retracted" | "withdrawn" | "rejected" | "superseded")
        )
}

/// Whether a conclusion no longer answers: [`inactive`].
pub fn inactive_conclusion(record: &Record) -> bool {
    inactive(&record.body)
}

/// The current conclusions of `case` that `visible` admits, in creation
/// order, without the inactive ones.
pub fn current_conclusions(
    state: &State,
    case: Id,
    visible: impl Fn(&Record) -> bool,
) -> Vec<&Record> {
    state
        .records_of_kind(Kind::Conclusion)
        .filter(|record| record.header.case_id == case)
        .filter(|record| !inactive_conclusion(record))
        .filter(|record| visible(record))
        .collect()
}

/// What stands between `case` and a "Final." report: per conclusion of
/// `conclusions`, open objections, a validation that needs review or no
/// validation; then a case that is not closed. Empty when "Final." is true
/// for these conclusions. `report check`, `report draft`, the generated
/// reports and the `export` and `report` headlines all read it here.
pub fn final_blockers(state: &State, case: Id, conclusions: &[&Record]) -> Vec<FinalBlocker> {
    let freshness = FreshnessIndex::build(state, case);
    let mut blockers = Vec::new();
    for record in conclusions {
        let id = record.header.id;
        let objections: Vec<Id> = state
            .records_of_kind(Kind::Objection)
            .filter(|objection| objection.header.case_id == case)
            .filter(|objection| objection.body["subject_ref"]["id"] == id.to_string())
            .filter(|objection| objection.body["status"] == "open")
            .map(|objection| objection.header.id)
            .collect();
        let validated = record.body["status"] == "validated";
        let current = freshness
            .get(id)
            .is_none_or(|fresh| fresh.freshness == Freshness::Current && !fresh.needs_review());
        if !objections.is_empty() {
            blockers.push(FinalBlocker::Objection {
                conclusion: id,
                objections,
            });
        } else if validated && !current {
            blockers.push(FinalBlocker::NeedsReview(id));
        } else if !validated {
            blockers.push(FinalBlocker::NotValidated {
                conclusion: id,
                status: record.body["status"]
                    .as_str()
                    .unwrap_or("recorded")
                    .to_owned(),
            });
        }
    }
    let closed = state
        .current(case)
        .and_then(|record| record.body["lifecycle"].as_str())
        == Some("closed");
    if !closed {
        blockers.push(FinalBlocker::NotClosed);
    }
    blockers
}
