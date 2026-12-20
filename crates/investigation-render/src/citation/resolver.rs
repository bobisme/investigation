//! Report evidence (ADR 0042). Only snapshot capture touches the store. A lookup
//! takes an exact revision, never a title, prefix, or "latest" fallback.

use std::{cell::OnceCell, collections::BTreeSet};

use investigation_core::{
    classification::{AudiencePolicy, Classifier, Field},
    command::RevisionRef,
    evidence::{
        ArtifactBody, MeasurementValidity, ObservationBasis, ObservationBody, SelectorKind,
    },
    freshness::{Freshness, FreshnessIndex},
    identity::Kind,
    input, observation_revision,
    source_ops::{self, UseState},
    state::{Record, State},
    wire::Digest,
};
use investigation_store::store::evidence_read::{MAX_EXCERPT_BYTES, recorded_text_derivative};
use serde::Serialize;

use super::{BytesState, Citation};
use crate::{
    Audience, ViewPolicy,
    export::{Caveat, ExportSnapshot, Inclusion},
};

/// Internal reasons only. Never emit the distinction between a missing and
/// a withheld record, or include a candidate name or ID in that error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceError {
    Unknown,
    Withheld,
    Unavailable,
    Ambiguous,
    NoSource,
}

/// Name-based repair suggestions take visible candidates only. They are
/// never proof of a binding. An exact title beats a path suffix.
pub fn unique_source<'a>(
    sources: &'a [(&str, String)],
    file: &str,
) -> Result<(&'a str, &'a str), EvidenceError> {
    let exact = sources.iter().any(|(_, name)| name == file);
    let mut candidates = sources.iter().filter(|(_, name)| {
        if exact {
            name == file
        } else {
            name.split_once(" / ").is_some_and(|(_, path)| path == file)
        }
    });
    let (id, name) = candidates.next().ok_or(EvidenceError::Unknown)?;
    if candidates.next().is_some() {
        return Err(EvidenceError::Ambiguous);
    }
    Ok((id, name))
}

/// The observation's own state and the availability of its evidence are
/// independent. In particular, an invalid observation can quote exact bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvedEvidence {
    pub observation: RevisionRef,
    pub source: RevisionRef,
    pub artifact: RevisionRef,
    pub digest: Digest,
    pub validity: MeasurementValidity,
    pub lifecycle: String,
    pub freshness: Freshness,
    pub limits: Vec<String>,
    pub evidentiary_use: UseState,
    pub newer_revision: bool,
    pub corrections: Vec<RevisionRef>,
    pub passages: Vec<Citation>,
}

impl ResolvedEvidence {
    /// Arguments for the selected passage in the same case. Large byte
    /// selections start with the first chunk that `source read` accepts.
    pub fn read_args(&self, passage: usize) -> Option<Vec<String>> {
        self.passages
            .get(passage)?
            .report_read_args(MAX_EXCERPT_BYTES as u64)
    }
}

/// Reuse a snapshot's verified citation facts. The effective audience supplied
/// here must also be within the stored report's audience.
pub struct EvidenceResolver<'a> {
    snapshot: &'a ExportSnapshot,
    policy: AudiencePolicy,
    today: Classifier<'a>,
    pub(crate) inclusion: Inclusion<'a>,
    freshness: OnceCell<FreshnessIndex>,
    shared: BTreeSet<String>,
}

impl<'a> EvidenceResolver<'a> {
    pub fn new(snapshot: &'a ExportSnapshot, audience: Audience) -> Self {
        let state = snapshot.case().state();
        let policy = AudiencePolicy::strict(
            ViewPolicy::for_audience(audience)
                .audience_policy()
                .audience,
        );
        let today = Classifier::new(snapshot.today().unwrap_or(state));
        let inclusion = Inclusion::new(state, snapshot.today(), audience);
        // Even a disambiguation marker must not reveal a hidden namesake.
        let mut seen = BTreeSet::new();
        let shared = state
            .records_of_kind(Kind::Source)
            .filter(|r| inclusion.includes(r) && today.may_show(r, Field::Title, &policy))
            .filter_map(super::display_name)
            .filter(|name| !seen.insert(name.clone()))
            .collect();
        Self {
            snapshot,
            policy,
            today,
            inclusion,
            freshness: OnceCell::new(),
            shared,
        }
    }

    /// Whether this exact record may be shown at the pinned and current heads.
    pub fn visible(&self, record: &Record) -> bool {
        self.inclusion.includes(record) && self.today.may_show(record, Field::Content, &self.policy)
    }

    /// Fixed disclosure caveats for a record visible through this resolver.
    pub fn caveats(&self, record: &Record) -> &[Caveat] {
        if self.visible(record) {
            self.inclusion.caveats(record)
        } else {
            &[]
        }
    }

    pub(crate) fn current_state(&self) -> &State {
        self.today.state()
    }

    /// A restricted export cannot grant `source read` wider access.
    fn readable(&self, record: &Record) -> bool {
        self.visible(record)
            && self
                .today
                .may_show(record, Field::Content, &AudiencePolicy::default())
    }

    /// Pure lookup. A missing revision never resolves to its successor.
    pub fn resolve(&self, pin: RevisionRef) -> Result<ResolvedEvidence, EvidenceError> {
        let state = self.snapshot.case().state();
        let observation = state
            .revision(pin)
            .filter(|_| pin.id.kind() == Kind::Observation)
            .ok_or(EvidenceError::Unknown)?;
        if !self.visible(observation) {
            return Err(EvidenceError::Withheld);
        }
        let body = ObservationBody::from_stored(&observation.body)
            .map_err(|_| EvidenceError::Unavailable)?;
        let ObservationBasis::Source { artifact_ref, .. } = &body.basis else {
            return Err(EvidenceError::NoSource);
        };
        let artifact = state
            .revision(*artifact_ref)
            .ok_or(EvidenceError::Unavailable)?;
        let metadata: ArtifactBody =
            input::decode(&artifact.body).map_err(|_| EvidenceError::Unavailable)?;
        let source = state
            .revision(metadata.source)
            .ok_or(EvidenceError::Unavailable)?;
        if !self.visible(artifact) || !self.visible(source) {
            return Err(EvidenceError::Withheld);
        }
        let mut can_read = self.readable(artifact) && self.readable(source);
        let digest = metadata.digest.ok_or(EvidenceError::Unavailable)?;
        let quotes = body.basis.quotes();
        let mut passages = if state
            .current(pin.id)
            .is_some_and(|record| record.reference() == pin)
        {
            self.snapshot.citations().get(&pin.id)
        } else {
            self.snapshot.citations.earlier.get(&pin)
        }
        .cloned()
        .ok_or(EvidenceError::Unavailable)?;
        if quotes.len() != passages.len() || passages.is_empty() {
            return Err(EvidenceError::Unavailable);
        }
        let mut usage = source_ops::evidentiary_use(self.today.state(), artifact).state;
        let mut unavailable = self.inclusion.availability_withdrawn(artifact_ref.id);
        if quotes.iter().any(|(selector, _)| {
            matches!(
                selector.selector,
                SelectorKind::TextLines { .. } | SelectorKind::TextQuote { .. }
            )
        }) && let Some(text) = recorded_text_derivative(state, artifact)
        {
            if !self.visible(text) {
                return Err(EvidenceError::Withheld);
            }
            can_read &= self.readable(text);
            unavailable |= self.inclusion.availability_withdrawn(text.header.id);
            let through = source_ops::evidentiary_use(self.today.state(), text).state;
            if usage == UseState::InUse || through == UseState::Withdrawn {
                usage = through;
            }
        }
        for (citation, (selector, _)) in passages.iter_mut().zip(quotes) {
            if selector.artifact_digest != digest {
                return Err(EvidenceError::Unavailable);
            }
            // A snapshot captured for a lower clearance may lack the title.
            // Reconstruct only visible provenance; never invent a location.
            if citation.source.is_none() {
                citation.source =
                    super::source(state, &self.today, &self.policy, artifact, &self.shared);
            }
            let name = citation.source.as_mut().ok_or(EvidenceError::Unavailable)?;
            name.disambiguate = self.shared.contains(&name.name);
            if usage == UseState::Withdrawn {
                citation.bytes_state = Some(BytesState::Withdrawn);
            } else if unavailable {
                citation.bytes_state = Some(BytesState::Unavailable);
            }
            if citation.bytes_state.is_some()
                || (citation.quote_state == "verified"
                    && citation.lines.is_none()
                    && citation.bytes.is_none())
            {
                citation.quote = None;
            }
            if citation.bytes_state.is_none()
                && (citation.lines.is_some() || citation.bytes.is_some())
                && can_read
            {
                citation.read_id = citation.artifact.clone();
            }
        }
        let case = self.snapshot.case_id();
        let freshness = self
            .freshness
            .get_or_init(|| FreshnessIndex::build(state, case))
            .assess(state, observation);
        let corrections = observation_revision::revisers(self.today.state(), case, pin.id)
            .into_iter()
            .map(|r| r.reference)
            .filter(|reference| {
                self.today
                    .state()
                    .revision(*reference)
                    .is_some_and(|record| self.today.may_show(record, Field::Content, &self.policy))
            })
            .collect();
        Ok(ResolvedEvidence {
            observation: pin,
            artifact: *artifact_ref,
            source: metadata.source,
            digest,
            validity: body.validity,
            limits: body.limitations,
            lifecycle: freshness.lifecycle.unwrap_or_else(|| "active".into()),
            freshness: freshness.freshness,
            evidentiary_use: usage,
            newer_revision: self
                .today
                .state()
                .current(pin.id)
                .is_some_and(|r| r.reference() != pin),
            corrections,
            passages,
        })
    }
}
