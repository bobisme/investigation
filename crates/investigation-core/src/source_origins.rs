//! What the case records about where each of its sources came from, side by
//! side, for the point of objecting (bn-3rck).
//!
//! An objection that a source's origin is not traced holds equally for every
//! source whose origin nobody recorded. Read one record at a time, a reviewer
//! sees `origin.state unknown` only on the evidence it checks, and then holds
//! that source to a stricter standard than the rest. These rows put the
//! sources an objection's evidence rests on beside every other source of the
//! case, with the same facts for each: the current origin judgments of its
//! standing and how many of the claims read from it carry an origin trace.
//! They state recorded facts only; they judge nothing and refuse nothing.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    authored_text::{AUTHORED_DATA, quoted},
    command::RevisionRef,
    derivation,
    identity::{Id, Kind},
    input, origin_ops, source_ops,
    state::{Record, State},
};

/// Sources listed at most; the rest are counted.
pub const MAX_LISTED: usize = 8;

/// What is recorded about where one source came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceOrigin {
    pub source_ref: RevisionRef,
    /// The file or name the source identity gives.
    pub name: String,
    /// Whether the evidence in question rests on this source.
    pub cited: bool,
    /// Current judgments of the source's origin in its standing, one per
    /// assessor; empty when nobody judged it.
    pub origin_judgments: Vec<String>,
    /// Active observations read from the source.
    pub claims: usize,
    /// Of those, the ones whose claim origin someone traced.
    pub claims_traced: usize,
}

/// Every current source of a case, cited ones first, with what is recorded
/// about its origin. Empty when `evidence` rests on no source.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceOrigins {
    pub sources: Vec<SourceOrigin>,
    /// Sources not listed past [`MAX_LISTED`].
    pub omitted: usize,
}

impl SourceOrigins {
    pub fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    /// Whether more than one source is listed or counted: there is another
    /// source to hold to the same standard.
    pub fn compares(&self) -> bool {
        self.sources.len() + self.omitted > 1
    }

    /// Whether the case has a source the evidence does not rest on.
    pub fn has_uncited(&self) -> bool {
        self.omitted > 0 || self.sources.iter().any(|source| !source.cited)
    }

    /// One line per source, joined with `; `, for a receipt or `show`.
    pub fn text(&self) -> String {
        let mut rows: Vec<String> = self.sources.iter().map(row).collect();
        if self.omitted > 0 {
            rows.push(format!("{} more source(s) not listed", self.omitted));
        }
        rows.join("; ")
    }

    /// The sources the evidence rests on, as `ID "name"`, joined.
    pub fn cited_names(&self) -> String {
        self.sources
            .iter()
            .filter(|source| source.cited)
            .map(|source| {
                quoted(
                    &source.source_ref.id.to_string(),
                    AUTHORED_DATA,
                    &source.name,
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn row(source: &SourceOrigin) -> String {
    let name = quoted(
        &source.source_ref.id.to_string(),
        AUTHORED_DATA,
        &source.name,
    );
    let cited = if source.cited { " (cited)" } else { "" };
    let judged = if source.origin_judgments.is_empty() {
        "origin not judged".to_owned()
    } else {
        format!("origin judged {}", source.origin_judgments.join(" and "))
    };
    format!(
        "{name}{cited}: {judged}, claim origin traced for {} of {} observations",
        source.claims_traced, source.claims
    )
}

fn retracted(record: &Record) -> bool {
    record.body["status"] == "retracted" || record.body["retracted"] == true
}

pub(crate) fn refs_in(body: &Value, fields: &[&str]) -> Vec<RevisionRef> {
    fields
        .iter()
        .filter_map(|field| body.get(*field).and_then(Value::as_array))
        .flatten()
        .filter_map(|item| input::decode::<RevisionRef>(item).ok())
        .collect()
}

/// Sources one evidence record rests on: an observation's or an artifact's
/// acquisitions, a source itself, and for a record that cites observations
/// (an assessment or a comparison) the sources of those.
fn sources_of(state: &State, reference: RevisionRef, depth: u8) -> BTreeSet<Id> {
    let Some(record) = state.revision(reference) else {
        return BTreeSet::new();
    };
    match reference.id.kind() {
        Kind::Source => BTreeSet::from([reference.id]),
        Kind::Observation => origin_ops::acquisitions(state, record),
        Kind::Artifact => derivation::lineage(state, reference)
            .map(|lineage| lineage.acquisitions())
            .unwrap_or_default(),
        _ if depth == 0 => refs_in(
            &record.body,
            &["evidence_refs", "support_refs", "contradiction_refs"],
        )
        .into_iter()
        .filter(|cited| cited.id.kind() != reference.id.kind())
        .flat_map(|cited| sources_of(state, cited, depth + 1))
        .collect(),
        _ => BTreeSet::new(),
    }
}

/// What the case records about the origin of each of its sources, with the
/// ones `evidence` rests on marked cited and listed first.
pub fn source_origins(state: &State, case: Id, evidence: &[RevisionRef]) -> SourceOrigins {
    let cited = cited_sources(state, evidence);
    if cited.is_empty() {
        return SourceOrigins::default();
    }
    let mut sources: Vec<SourceOrigin> = rows(state, case, &cited)
        .into_iter()
        .map(|(source, _)| source)
        .collect();
    let omitted = sources.len().saturating_sub(MAX_LISTED);
    sources.truncate(MAX_LISTED);
    SourceOrigins { sources, omitted }
}

/// The sources `evidence` rests on.
pub fn cited_sources(state: &State, evidence: &[RevisionRef]) -> BTreeSet<Id> {
    evidence
        .iter()
        .flat_map(|reference| sources_of(state, *reference, 0))
        .collect()
}

/// Every current source of the case, with the ones in `cited` marked and
/// listed first, none left out, each with whether its record names a
/// producer or a publisher (bn-3srt).
pub fn rows(state: &State, case: Id, cited: &BTreeSet<Id>) -> Vec<(SourceOrigin, bool)> {
    let observations: Vec<(BTreeSet<Id>, bool)> = state
        .records_of_kind(Kind::Observation)
        .filter(|record| record.header.case_id == case && !retracted(record))
        .map(|record| {
            let traced =
                origin_ops::origin_log(&record.body).is_ok_and(|log| !log.traces.is_empty());
            (origin_ops::acquisitions(state, record), traced)
        })
        .collect();
    let mut sources: Vec<(SourceOrigin, bool)> = state
        .records_of_kind(Kind::Source)
        .filter(|record| {
            record.header.case_id == case
                && (cited.contains(&record.header.id) || !source_ops::entirely_withdrawn(record))
        })
        .map(|record| {
            let id = record.header.id;
            let from: Vec<bool> = observations
                .iter()
                .filter(|(acquisitions, _)| acquisitions.contains(&id))
                .map(|(_, traced)| *traced)
                .collect();
            let mut origin_judgments: Vec<String> = source_ops::standing(record)
                .map(|standing| {
                    standing
                        .dimensions
                        .into_iter()
                        .filter(|dimension| {
                            dimension.dimension == source_ops::SourceDimension::Origin
                        })
                        .flat_map(|dimension| dimension.current)
                        .map(|judgment| judgment.judgment)
                        .collect()
                })
                .unwrap_or_default();
            origin_judgments.sort();
            origin_judgments.dedup();
            let named = ["producer", "publisher"]
                .iter()
                .any(|key| record.body.get(*key).and_then(Value::as_str).is_some());
            (
                SourceOrigin {
                    source_ref: record.reference(),
                    name: source_name(record),
                    cited: cited.contains(&id),
                    origin_judgments,
                    claims: from.len(),
                    claims_traced: from.iter().filter(|traced| **traced).count(),
                },
                named,
            )
        })
        .collect();
    sources.sort_by_key(|(source, _)| (!source.cited, source.source_ref.id));
    sources
}

fn source_name(record: &Record) -> String {
    ["title", "name", "identity", "publisher", "locator"]
        .iter()
        .find_map(|key| record.body.get(*key).and_then(Value::as_str))
        .map(|text| investigation_view::citation::source_name(text).to_owned())
        .unwrap_or_else(|| record.header.id.to_string())
}

/// The same-standard rule (bn-3rck), as the warnings, the brief and the
/// review dry run state it.
pub const SAME_STANDARD: &str = "Hold every source to the same standard: a limit they share, such \
as an origin nobody recorded, is a caveat on the answer, not an objection to one of them.";

/// What a reviewer reads before the review is recorded (bn-185e): the
/// sources the subject's basis rests on beside the case's others, the
/// same-standard rule when there is more than one source, and what an
/// objecting review then asks of each new objection. Never a refusal.
pub fn review_note(subject: Id, origins: &SourceOrigins) -> Option<String> {
    if origins.is_empty() {
        return None;
    }
    let mut text = format!(
        "{subject} rests on {}. Recorded about where each source of the case came from: {}.",
        origins.cited_names(),
        origins.text()
    );
    if origins.compares() {
        text.push(' ');
        text.push_str(SAME_STANDARD);
    }
    text.push_str(
        " An objection names evidence that can still be obtained in this case and would change \
         the answer; --verdict objects asks of each objection you raised since your last review \
         of it: --obtainable OBJ_ID=yes keeps it, --obtainable OBJ_ID=no records it as a caveat \
         of the review. ",
    );
    text.push_str(crate::answer_hedge::REVIEW_GROUNDS);
    Some(text)
}

/// The receipt warning for an objection whose evidence rests on sources
/// (bn-3rck): the sources side by side, the same-standard rule when the case
/// has others, and, when the objection names what would settle it, whether
/// that can be obtained in the case. Never a refusal.
pub fn objection_warning(objection: Id, origins: &SourceOrigins, settles: bool) -> Option<String> {
    if origins.is_empty() {
        return None;
    }
    let mut text = format!(
        "{objection} rests on {}. Recorded about where each source of the case came from: {}.",
        origins.cited_names(),
        origins.text()
    );
    if origins.has_uncited() {
        text.push(' ');
        text.push_str(SAME_STANDARD);
    }
    if settles {
        text.push_str(&format!(
            " Can what --would-settle names be obtained in this case? If not, it is a caveat: \
             withdraw your objection (objection withdraw {objection} --reason TEXT) and state the \
             limit with review submit --caveat TEXT."
        ));
    }
    Some(text)
}
