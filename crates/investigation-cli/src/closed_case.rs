//! Receipt notes of writes about a closed case's answer (bn-26ba).
//!
//! In close4, an investigator validated its answer on its own same-session
//! self-review and closed the case before anyone else reviewed it; the
//! reviewer then objected, or a later record made the validation stale, and
//! no later phase reopened the case. Nothing reopens a case on its own: the
//! receipt of such a review or objection says the case is closed and names
//! the reopen, and the close itself says when its answer was validated only
//! on its author's self-review.

use investigation_core::{
    finishing::{FinishingStatus, case_finishing_steps},
    identity::{Id, Kind},
    state::State,
    wire::RecordChange,
};

/// `case reopen --reason TEXT` in full, after `case_argv` (the program,
/// workspace and case).
fn reopen_argv(case_argv: &[String]) -> String {
    let mut argv = case_argv.to_vec();
    argv.extend(["case", "reopen", "--reason", "TEXT"].map(str::to_owned));
    crate::display_argv(&argv)
}

fn closed(state: &State, case: Id) -> bool {
    state
        .current(case)
        .is_some_and(|record| record.body["lifecycle"] == "closed")
}

fn subject(state: &State, id: Id) -> Option<Id> {
    state.current(id)?.body["subject_ref"]["id"]
        .as_str()?
        .parse()
        .ok()
}

/// A review that does not support an answer, or an objection to one,
/// recorded on a closed case: one note that the case is closed and that
/// acting on it needs `case reopen` first, with the command. When the case's
/// finishing steps now lead with the reopen, the note names why, as `next`
/// does. A supporting review, or a review of a report, adds nothing.
pub(crate) fn review_notes(
    state: &State,
    case: Id,
    created: &[RecordChange],
    case_argv: &[String],
) -> Vec<String> {
    if !closed(state, case) {
        return Vec::new();
    }
    let written: Vec<&'static str> = created
        .iter()
        .filter_map(|change| {
            let record = state.current(change.id)?;
            let what = match change.id.kind() {
                Kind::Review if record.body["verdict"] != "supports" => "review",
                Kind::Objection => "objection",
                _ => return None,
            };
            let answer = subject(state, change.id)?;
            matches!(answer.kind(), Kind::Conclusion | Kind::Decision).then_some(what)
        })
        .collect();
    let Some(first) = written.first() else {
        return Vec::new();
    };
    let what = if written.iter().all(|what| what == first) {
        *first
    } else {
        "review and objection"
    };
    let reopen = reopen_argv(case_argv);
    let why = case_finishing_steps(state, case)
        .ok()
        .filter(|finishing| finishing.status == FinishingStatus::Reopen)
        .and_then(|finishing| finishing.steps.first().map(|step| step.summary.clone()))
        .and_then(|summary| {
            summary
                .split_once(". Reopen the case")
                .map(|(why, _)| why.to_owned())
        });
    vec![match why {
        Some(why) => format!(
            "{why}. The {what} is recorded, but a closed case and its report do not act on what \
             is recorded after the close. To act on it, reopen the case first: {reopen}; next \
             then gives the steps that follow, ending in closing it again."
        ),
        None => format!(
            "Case {case} is closed. The {what} is recorded, but a closed case and its report do \
             not act on what is recorded after the close. To act on it, reopen the case first: \
             {reopen}."
        ),
    }]
}

/// `case close` with an answer validated only on its author's same-session
/// self-review, which no one else has reviewed: one note per such answer.
/// The close stands; the note says what the report discloses and that a
/// review by someone else after the close needs the case reopened to act
/// on it.
pub(crate) fn close_notes(state: &State, case: Id, case_argv: &[String]) -> Vec<String> {
    let mut notes = Vec::new();
    for conclusion in state.records().filter(|record| {
        record.header.case_id == case
            && record.header.id.kind() == Kind::Conclusion
            && record.body["status"] == "validated"
    }) {
        let id = conclusion.header.id;
        let Some(review) = conclusion.body["review_ref"]["id"]
            .as_str()
            .and_then(|review| review.parse::<Id>().ok())
            .and_then(|review| state.current(review))
        else {
            continue;
        };
        if review.body["context_isolation"] != "same_session_self_review" {
            continue;
        }
        let Some(author) = state
            .revision(investigation_core::command::RevisionRef { id, revision: 1 })
            .map(|first| &first.header.recorded_by)
        else {
            continue;
        };
        let reviewed_by_other = state.records().any(|other| {
            other.header.case_id == case
                && other.header.id.kind() == Kind::Review
                && other.header.recorded_by != *author
                && subject(state, other.header.id) == Some(id)
        });
        if reviewed_by_other || review.header.recorded_by != *author {
            continue;
        }
        notes.push(format!(
            "{id} is validated only on its author's same-session self-review ({}), and no one \
             else has reviewed it; the report discloses that. A review by someone else after the \
             close that objects, or a record that makes the validation stale, needs the case \
             reopened to act on it: {}.",
            review.header.id,
            reopen_argv(case_argv)
        ));
    }
    notes
}
