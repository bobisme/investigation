//! A later observation that revises an earlier claim of its source (ADR 0037).
//!
//! A source can take back its own claim: a later run corrects a log, a later
//! entry a ledger. Both passages are recorded and each quote is accurate. The
//! later Observation holds `revises: [{observation_ref, note}]`, pinned like
//! any reference; the earlier one is not changed. This module reads the link
//! from both sides, from the projection only:
//!
//! - [`revisers`] of an observation: the current, unretracted Observations
//!   whose `revises` names it;
//! - [`evidence_warnings`]: the `observation.revised_by_later` warning of a
//!   write that cites a revised observation as evidence;
//! - [`rests_on_revised`]: a Conclusion whose support cites a revised
//!   observation without citing its reviser or naming the reviser in a
//!   caveat, the finishing rule `conclusion.rests_on_revised_claim`.
//!
//! The link says the source revised its claim, not that the revision is
//! right. Both observations stay valid evidence of what the source said.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::{
    command::RevisionRef,
    identity::{Id, Kind},
    input,
    state::{Record, State},
};

/// The finishing rule that asks about a conclusion resting on a revised claim.
pub const RESTS_ON_REVISED: &str = "conclusion.rests_on_revised_claim";

/// The warning code of a write that cites a revised observation.
pub const WARNING: &str = "observation.revised_by_later";

/// One stored revision link of an Observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Revision {
    /// The earlier Observation, at the revision pinned when the link was made.
    pub observation_ref: RevisionRef,
    /// What the later passage changes about the earlier claim.
    pub note: String,
}

/// An Observation that revises another one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reviser {
    /// The reviser at its current revision.
    pub reference: RevisionRef,
    /// What its passage changes about the earlier claim.
    pub note: String,
}

fn retracted(record: &Record) -> bool {
    record.body["status"] == "retracted" || record.body["retracted"] == true
}

/// The revision links an Observation record holds, in the order recorded.
pub fn revises_of(record: &Record) -> Vec<Revision> {
    if record.header.id.kind() != Kind::Observation {
        return Vec::new();
    }
    record.body["revises"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some(Revision {
                observation_ref: input::decode(item.get("observation_ref")?).ok()?,
                note: item.get("note")?.as_str()?.to_owned(),
            })
        })
        .collect()
}

/// For each revised Observation of `case`, the current unretracted
/// Observations that revise it, in the order they were accepted.
pub fn reviser_map(state: &State, case: Id) -> BTreeMap<Id, Vec<Reviser>> {
    let mut found: BTreeMap<Id, Vec<(u64, Reviser)>> = BTreeMap::new();
    for record in state.records() {
        if record.header.case_id != case || retracted(record) {
            continue;
        }
        for revision in revises_of(record) {
            found.entry(revision.observation_ref.id).or_default().push((
                record.header.acceptance_sequence,
                Reviser {
                    reference: record.reference(),
                    note: revision.note,
                },
            ));
        }
    }
    found
        .into_iter()
        .map(|(id, mut revisers)| {
            revisers.sort_by_key(|(sequence, reviser)| (*sequence, reviser.reference.id));
            (
                id,
                revisers.into_iter().map(|(_, reviser)| reviser).collect(),
            )
        })
        .collect()
}

/// The revisers of one Observation, in the order they were accepted.
pub fn revisers(state: &State, case: Id, observation: Id) -> Vec<Reviser> {
    state
        .case_revisers(case)
        .get(&observation)
        .cloned()
        .unwrap_or_default()
}

/// The IDs a body cites in `fields`.
fn cited_ids(body: &Value, fields: &[&str]) -> BTreeSet<Id> {
    fields
        .iter()
        .filter_map(|field| body.get(*field).and_then(Value::as_array))
        .flatten()
        .filter_map(|item| input::decode::<RevisionRef>(item).ok())
        .map(|reference| reference.id)
        .collect()
}

/// Revised observations among `cited` whose revisers `cited` does not also
/// hold, each with its revisers.
fn unrevised(
    state: &State,
    case: Id,
    cited: &BTreeSet<Id>,
    named: &dyn Fn(&Reviser) -> bool,
) -> Vec<(Id, Vec<Reviser>)> {
    let map = state.case_revisers(case);
    cited
        .iter()
        .filter(|id| id.kind() == Kind::Observation)
        .filter_map(|id| {
            let revisers: Vec<Reviser> = map.get(id)?.clone();
            let missing: Vec<Reviser> = revisers
                .into_iter()
                .filter(|reviser| !cited.contains(&reviser.reference.id) && !named(reviser))
                .collect();
            (!missing.is_empty()).then_some((*id, missing))
        })
        .collect()
}

fn names(revisers: &[Reviser]) -> String {
    revisers
        .iter()
        .map(|reviser| reviser.reference.id.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn quoted_note(revisers: &[Reviser]) -> String {
    revisers
        .iter()
        .map(|reviser| {
            format!(
                "{} \"{}\"",
                reviser.reference.id,
                crate::authored_text::display_title(&reviser.note, 120)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// One `observation.revised_by_later` warning for each revised observation in
/// `open`, in the words of the record written (ADR 0037).
fn warnings_for(record: &str, open: Vec<(Id, Vec<Reviser>)>) -> Vec<String> {
    open.into_iter()
        .map(|(earlier, revisers)| {
            format!(
                "{WARNING}: {record} cites {earlier}, which a later passage of its source revises: {}. Both stay evidence of what the source said; cite {} as well, or say in a caveat that names {} why the earlier claim still holds. The revision does not say which passage is right.",
                quoted_note(&revisers),
                names(&revisers),
                if revisers.len() == 1 { "it" } else { "them" },
            )
        })
        .collect()
}

/// One `observation.revised_by_later` warning for each Observation that
/// `evidence` cites and a later passage of its source revises, unless the
/// same write also cites the reviser. `record` names the written record in
/// the words of the warning.
pub fn evidence_warnings(
    state: &State,
    case: Id,
    record: &str,
    evidence: &[RevisionRef],
) -> Vec<String> {
    let cited: BTreeSet<Id> = evidence.iter().map(|reference| reference.id).collect();
    warnings_for(record, unrevised(state, case, &cited, &|_| false))
}

/// Warn on `ctx` for each revised observation the written record cites
/// (never a refusal). `evidence` is the pinned evidence the record cites.
pub fn warn_evidence(
    ctx: &mut crate::state::OperationContext<'_>,
    record: &str,
    evidence: &[RevisionRef],
) {
    let Some(case) = ctx.case_id() else { return };
    for warning in evidence_warnings(ctx.state(), case, record, evidence) {
        ctx.warn(warning);
    }
}

/// Warn on `ctx` for each revised observation a written Conclusion body's
/// support cites without its reviser, as the finishing step reads it: a
/// caveat that names the reviser's ID, or a citation of it, ends the warning.
pub fn warn_conclusion(ctx: &mut crate::state::OperationContext<'_>, conclusion: Id, body: &Value) {
    let Some(case) = ctx.case_id() else { return };
    let open = rests_on_revised(ctx.state(), case, body);
    for warning in warnings_for(&format!("conclusion {conclusion}"), open) {
        ctx.warn(warning);
    }
}

/// The references of `body` under `field`, as stored.
pub fn refs_of(body: &Value, field: &str) -> Vec<RevisionRef> {
    body.get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| input::decode::<RevisionRef>(item).ok())
        .collect()
}

/// A live Conclusion's support that cites a revised observation and neither
/// cites its reviser nor names the reviser's ID in a caveat (ADR 0037).
pub fn rests_on_revised(state: &State, case: Id, conclusion: &Value) -> Vec<(Id, Vec<Reviser>)> {
    let support = cited_ids(conclusion, &["support_refs"]);
    if support.is_empty() {
        return Vec::new();
    }
    let mut cited = support.clone();
    cited.extend(cited_ids(conclusion, &["contradiction_refs"]));
    let caveats: Vec<&str> = conclusion["caveats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let named = |reviser: &Reviser| {
        let id = reviser.reference.id.to_string();
        caveats.iter().any(|caveat| caveat.contains(&id))
    };
    unrevised(state, case, &support, &|_| false)
        .into_iter()
        .filter_map(|(earlier, revisers)| {
            let open: Vec<Reviser> = revisers
                .into_iter()
                .filter(|reviser| !cited.contains(&reviser.reference.id) && !named(reviser))
                .collect();
            (!open.is_empty()).then_some((earlier, open))
        })
        .collect()
}
