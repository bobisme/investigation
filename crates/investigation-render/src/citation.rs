//! The facts behind each Observation's citation, gathered once from the
//! verified records and the retained bytes (bn-1sob). The wording lives in
//! [`investigation_view::citation`]; reports, `show`, `explain`, the brief
//! and the web viewer all take their citations from [`citations`].
//!
//! - The source is named by its display name (the file it was added as, see
//!   [`source_name`]), made safe for display: local absolute paths are
//!   elided. A source read from standard input is marked so, and sources
//!   that share a name are marked to be told apart by ID. A source whose
//!   title the default audience may not see is not named.
//! - The span is located where the core proved it when the Observation was
//!   accepted ([`Store::cited_lines`]): lines for text, the byte range for
//!   bytes without usable lines. Content the default audience may not see
//!   is never read.
//! - Withdrawn or unavailable bytes are marked. When the bytes are gone, a
//!   recorded line or byte selector still gives its own span.
//!
//! Each caller applies its own disclosure on top: an export names a source
//! or a span only when its audience includes the records they come from.

use std::collections::{BTreeMap, BTreeSet};

use investigation_core::{
    authored_text::display_title,
    classification::{AudiencePolicy, Classifier, Field},
    command::RevisionRef,
    evidence::{
        ArtifactBody, ObservationBasis, ObservationBody, SelectorKind, SourceBody, TextQuoteState,
    },
    identity::{Id, Kind},
    input,
    source_ops::{self, UseState},
    state::{Record, State},
};
use investigation_store::{
    Store,
    durable::DurableFs,
    store::cited_lines::{CitedLines, CitedSpan},
};
pub use investigation_view::citation::{
    BytesState, Citation, Selector, SourceName, Span, Style, source_name,
};

mod resolver;
pub use resolver::{EvidenceError, EvidenceResolver, ResolvedEvidence, unique_source};
pub mod verification;

/// Explain a structured or raw selection when it carries no text passage.
pub fn non_text_selection(selector: &SelectorKind) -> Option<&'static str> {
    match selector {
        SelectorKind::JsonPointer { .. } => {
            Some("A JSON pointer selects structured data, with no text passage.")
        }
        SelectorKind::ByteRange { .. } => {
            Some("A byte range selects raw bytes, with no verified text passage.")
        }
        SelectorKind::TableCell { .. }
        | SelectorKind::TimeWindow { .. }
        | SelectorKind::CodeSpan { .. }
        | SelectorKind::ExternalSelector { .. } => {
            Some("This selector has no supported text read here.")
        }
        _ => None,
    }
}

/// Longest source name shown, in characters.
const NAME_CHARS: usize = 160;

/// The citations of each source-backed Observation among `observations`
/// (every Observation of `state` when `None`), keyed by its ID: one per
/// quoted passage, the first then each of `basis.more_quotes` in order (ADR
/// 0034), never empty. `today` is the current state when `state` is pinned
/// before it: disclosure, and whether the bytes are withdrawn, follow it.
pub fn citations<F: DurableFs>(
    store: &Store<F>,
    state: &State,
    today: Option<&State>,
    observations: Option<&[Id]>,
) -> BTreeMap<Id, Vec<Citation>> {
    let wanted: Option<BTreeSet<Id>> = observations.map(|ids| ids.iter().copied().collect());
    let records = state.records_of_kind(Kind::Observation).filter(|record| {
        wanted
            .as_ref()
            .is_none_or(|wanted| wanted.contains(&record.header.id))
    });
    gather(
        store,
        state,
        today.unwrap_or(state),
        AudiencePolicy::default(),
        records,
    )
    .into_iter()
    .map(|(reference, facts)| (reference.id, facts))
    .collect()
}

/// Keep historical facts separate so ID-only consumers cannot accidentally
/// replace a current observation with an older one (or vice versa).
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct SnapshotCitations {
    pub current: BTreeMap<Id, Vec<Citation>>,
    pub earlier: BTreeMap<RevisionRef, Vec<Citation>>,
}

pub(crate) fn snapshot_citations<F: DurableFs>(
    store: &Store<F>,
    state: &State,
    today: Option<&State>,
    policy: AudiencePolicy,
    observation: Option<Id>,
) -> SnapshotCitations {
    let records = state
        .records_of_kind(Kind::Observation)
        .filter(|record| observation.is_none_or(|id| id == record.header.id))
        .flat_map(|record| state.history(record.header.id));
    let mut facts = SnapshotCitations::default();
    for (pin, passages) in gather(store, state, today.unwrap_or(state), policy, records) {
        if state.current(pin.id).is_some_and(|r| r.reference() == pin) {
            facts.current.insert(pin.id, passages);
        } else {
            facts.earlier.insert(pin, passages);
        }
    }
    facts
}

fn gather<'a, F: DurableFs>(
    store: &Store<F>,
    state: &State,
    current: &State,
    policy: AudiencePolicy,
    records: impl Iterator<Item = &'a Record>,
) -> BTreeMap<RevisionRef, Vec<Citation>> {
    let classifier = Classifier::new(current);
    let bodies: Vec<_> = records
        .filter(|record| record.body["basis"]["kind"] == "source")
        .filter_map(|record| {
            ObservationBody::from_stored(&record.body)
                .ok()
                .map(|body| (record.reference(), body))
        })
        .collect();
    // One span per quoted passage, keyed by the Observation and the
    // passage's place in `ObservationBasis::quotes` (ADR 0034).
    let spans: Vec<((RevisionRef, usize), CitedSpan<'_>)> = bodies
        .iter()
        .filter_map(|(id, body)| match &body.basis {
            ObservationBasis::Source { artifact_ref, .. } => {
                Some(body.basis.quotes().into_iter().enumerate().map(
                    move |(at, (selector, quote))| {
                        (
                            (*id, at),
                            CitedSpan {
                                artifact: *artifact_ref,
                                selector,
                                quote,
                            },
                        )
                    },
                ))
            }
            ObservationBasis::Assertion { .. } => None,
        })
        .flatten()
        .collect();
    if spans.is_empty() {
        return BTreeMap::new();
    }
    let mut located = store.cited_lines_for(state, current, &spans, policy);
    let shared = shared_names(state);
    let mut out: BTreeMap<RevisionRef, Vec<Citation>> = BTreeMap::new();
    for (key, span) in spans {
        let (id, _) = key;
        let quote = span
            .quote
            .exact
            .as_deref()
            .filter(|exact| !exact.is_empty())
            .map(str::to_owned);
        let mut citation = Citation {
            source: None,
            artifact: Some(span.artifact.id.to_string()),
            read_id: None,
            quote,
            quote_state: wire(&span.quote.state),
            selector: Some(Selector {
                kind: wire(&span.selector.selector),
                validation: wire(&span.selector.validation),
                pointer: match &span.selector.selector {
                    SelectorKind::JsonPointer { pointer, .. } => Some(pointer.clone()),
                    _ => None,
                },
            }),
            ..Citation::default()
        };
        if let Some(artifact) = state.revision(span.artifact) {
            citation.source = source(state, &classifier, &policy, artifact, &shared);
            citation.bytes_state = bytes_state(current, artifact);
        }
        match located.remove(&key).unwrap_or(CitedLines::NotApplicable) {
            CitedLines::Located { start, end } => citation.lines = Some(Span { start, end }),
            CitedLines::Bytes { start, end } => citation.bytes = Some(Span { start, end }),
            CitedLines::NotLocated(reason) => {
                citation.lines_unavailable = Some(reason.to_owned());
            }
            CitedLines::BytesUnavailable(reason) => {
                citation.bytes_state = Some(BytesState::Unavailable);
                // A recorded line or byte selector keeps its own span.
                let verified = span.quote.state == TextQuoteState::NotApplicable;
                match span.selector.selector {
                    SelectorKind::TextLines {
                        start_line,
                        end_line,
                        ..
                    } if verified => {
                        citation.lines = Some(Span {
                            start: start_line,
                            end: end_line,
                        });
                    }
                    SelectorKind::ByteRange { start, end } if verified => {
                        citation.bytes = Some(Span { start, end });
                    }
                    _ => citation.lines_unavailable = Some(reason.to_owned()),
                }
            }
            CitedLines::NotApplicable => {}
        }
        // Spans come in passage order, so each list keeps it.
        out.entry(id).or_default().push(citation);
    }
    out
}

/// A serde enum as its wire word: `verified`, `not_applicable`, or for a
/// tagged selector its JSON, whose `type` the caller reads.
fn wire<T: serde::Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(word)) => word,
        Ok(serde_json::Value::Object(object)) => object
            .get("type")
            .and_then(serde_json::Value::as_str)
            .map_or_else(|| "unknown".to_owned(), str::to_owned),
        _ => "unknown".to_owned(),
    }
}

/// The source an artifact revision comes from, named as a reader should
/// look for it, or `None` when its title may not be shown.
fn source(
    state: &State,
    classifier: &Classifier<'_>,
    policy: &AudiencePolicy,
    artifact: &Record,
    shared: &BTreeSet<String>,
) -> Option<SourceName> {
    let body: ArtifactBody = input::decode(&artifact.body).ok()?;
    let record = state.revision(body.source)?;
    if !classifier.may_show(record, Field::Title, policy) {
        return None;
    }
    let name = display_name(record)?;
    Some(SourceName {
        disambiguate: shared.contains(&name),
        standard_input: standard_input(record),
        id: record.header.id.to_string(),
        name,
    })
}

/// The safe display name of a source: its file name, local absolute paths
/// elided.
pub fn display_name(record: &Record) -> Option<String> {
    let identity = record.body["identity"]
        .as_str()
        .or_else(|| record.body["title"].as_str())?;
    let name = display_title(source_name(identity), NAME_CHARS);
    (!name.is_empty()).then_some(name)
}

/// Whether a source's bytes were read from standard input: ingest records a
/// stream it was handed with the `producer` channel and the method a local
/// file has, `local byte snapshot` (a producer run records its own method).
pub fn standard_input(record: &Record) -> bool {
    let Ok(body) = input::decode::<SourceBody>(&record.body) else {
        return false;
    };
    body.acquisition.channel == investigation_core::evidence::AcquisitionChannel::Producer
        && body.acquisition.method.as_deref() == Some("local byte snapshot")
        && body.producer.is_none()
}

/// Display names that more than one current source of the case carries.
fn shared_names(state: &State) -> BTreeSet<String> {
    let mut seen = BTreeMap::<String, usize>::new();
    for record in state.records_of_kind(Kind::Source) {
        if let Some(name) = display_name(record) {
            *seen.entry(name).or_default() += 1;
        }
    }
    seen.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name)
        .collect()
}

/// Whether the cited artifact's bytes are withdrawn or not retained, as of
/// `today`.
fn bytes_state(today: &State, artifact: &Record) -> Option<BytesState> {
    let record = today.current(artifact.header.id).unwrap_or(artifact);
    if source_ops::evidentiary_use(today, record).state == UseState::Withdrawn {
        return Some(BytesState::Withdrawn);
    }
    let body: ArtifactBody = input::decode(&record.body).ok()?;
    (body.availability != investigation_core::evidence::ArtifactAvailability::Retained)
        .then_some(BytesState::Unavailable)
}
