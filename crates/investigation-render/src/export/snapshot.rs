//! The one disk read of an export: a case pinned to one verified head.

use std::collections::BTreeMap;

use investigation_core::{
    classification::AudiencePolicy,
    evidence::ArtifactBody,
    identity::Id,
    report_ops::{ReportBody, current_report, text_digest},
    state::State,
    wire::{Digest, ErrorCode, Failure, Snapshot},
};
use investigation_store::{Store, durable::DurableFs, store::evidence_read::MAX_EXCERPT_BYTES};
use serde_json::json;

use crate::{
    Audience, CaseSnapshot, VerifiedSnapshot, ViewPolicy,
    citation::{Citation, SnapshotCitations, snapshot_citations},
};

/// Which head to export: the current one, or an earlier verified one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pin {
    /// A verified case journal sequence; `None` is the current head.
    pub sequence: Option<u64>,
    /// The head hash required at `sequence`.
    pub head_hash: Option<Digest>,
}

/// A case at one verified head, with today's state beside it when the head
/// is an earlier one. Holds no file handle or path.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportSnapshot {
    case_id: Id,
    pinned: VerifiedSnapshot,
    latest: Snapshot,
    today: Option<State>,
    long_citations: BTreeMap<Id, Vec<(u64, u64)>>,
    pub(crate) citations: SnapshotCitations,
    pub(crate) report_basis: Option<State>,
}

impl ExportSnapshot {
    /// Verify the case journal under the commit lock, then pin it. The lock
    /// is released before this returns, so planning never blocks a commit.
    pub fn read<F: DurableFs>(
        store: &mut Store<F>,
        case_id: Id,
        pin: &Pin,
    ) -> Result<Self, Failure> {
        Self::read_for_audience(store, case_id, pin, Audience::Internal)
    }

    /// Capture locations under the export's clearance. The audience must
    /// still pass inclusion at rendering time; CLI read access is separate.
    pub fn read_for_audience<F: DurableFs>(
        store: &mut Store<F>,
        case_id: Id,
        pin: &Pin,
        audience: Audience,
    ) -> Result<Self, Failure> {
        Self::read_selected(store, case_id, pin, audience, None, false)
    }

    /// A web export also needs the submitted report's original checked state.
    pub fn read_web<F: DurableFs>(
        store: &mut Store<F>,
        case_id: Id,
        pin: &Pin,
        audience: Audience,
    ) -> Result<Self, Failure> {
        Self::read_selected(store, case_id, pin, audience, None, true)
    }

    /// Verify a snapshot for one observation without reading the retained
    /// passages of every other observation in the case.
    pub fn read_observation<F: DurableFs>(
        store: &mut Store<F>,
        case_id: Id,
        pin: &Pin,
        audience: Audience,
        observation: Id,
    ) -> Result<Self, Failure> {
        Self::read_selected(store, case_id, pin, audience, Some(observation), false)
    }

    fn read_selected<F: DurableFs>(
        store: &mut Store<F>,
        case_id: Id,
        pin: &Pin,
        audience: Audience,
        observation: Option<Id>,
        web: bool,
    ) -> Result<Self, Failure> {
        let policy = AudiencePolicy::strict(
            ViewPolicy::for_audience(audience)
                .audience_policy()
                .audience,
        );
        let workspace_id = store.workspace().id();
        let head = store.case(case_id)?;
        let latest = head.snapshot.clone();
        let report_basis = |replay| {
            web.then(|| checked_report_basis(replay, case_id, audience))
                .flatten()
        };
        let Some(sequence) = pin.sequence else {
            let citations = snapshot_citations(store, &head.state, None, policy, observation);
            return Ok(Self {
                case_id,
                long_citations: long_citations(&head.state, &citations.current),
                report_basis: report_basis(&head),
                pinned: VerifiedSnapshot::single_case(workspace_id, case_id, head),
                latest,
                today: None,
                citations,
            });
        };
        let head_hash = match &pin.head_hash {
            Some(hash) => hash.clone(),
            None => head
                .state
                .verified_snapshot(sequence)
                .cloned()
                .ok_or_else(|| {
                    let mut failure = Failure::new(
                        ErrorCode::UnknownReference,
                        "The sequence is not a verified snapshot of this case journal.",
                    )
                    .at("--snapshot");
                    failure.error.expected = Some(json!({"latest": latest}));
                    failure
                })?,
        };
        let snapshot = Snapshot {
            sequence,
            head_hash,
        };
        if snapshot == latest {
            let citations = snapshot_citations(store, &head.state, None, policy, observation);
            return Ok(Self {
                case_id,
                long_citations: long_citations(&head.state, &citations.current),
                report_basis: report_basis(&head),
                pinned: VerifiedSnapshot::single_case(workspace_id, case_id, head),
                latest,
                today: None,
                citations,
            });
        }
        let pinned = head.at_snapshot(&snapshot)?;
        let citations =
            snapshot_citations(store, &pinned.state, Some(&head.state), policy, observation);
        Ok(Self {
            case_id,
            long_citations: long_citations(&pinned.state, &citations.current),
            report_basis: report_basis(&pinned),
            pinned: VerifiedSnapshot::single_case(workspace_id, case_id, pinned),
            latest,
            today: Some(head.state),
            citations,
        })
    }

    pub const fn case_id(&self) -> Id {
        self.case_id
    }

    /// A snapshot holding only the pinned case.
    pub const fn pinned(&self) -> &VerifiedSnapshot {
        &self.pinned
    }

    /// The pinned case.
    pub fn case(&self) -> &CaseSnapshot {
        self.pinned
            .case(self.case_id)
            .expect("an export snapshot holds its case")
    }

    /// The case's current head when the export was read.
    pub const fn latest(&self) -> &Snapshot {
        &self.latest
    }

    /// Today's state when the pinned head is an earlier one.
    pub const fn today(&self) -> Option<&State> {
        self.today.as_ref()
    }

    /// Whether the export pins an earlier head than the current one.
    pub const fn historical(&self) -> bool {
        self.today.is_some()
    }

    /// The one-based, inclusive lines each Observation cites in an Artifact
    /// too large for one `source read`, keyed by Observation ID: where
    /// `brief` locates its citation. Citations of smaller Artifacts, and
    /// those that cannot be located, are absent.
    pub const fn long_citations(&self) -> &BTreeMap<Id, Vec<(u64, u64)>> {
        &self.long_citations
    }

    /// The citation of every source-backed Observation of the pinned case,
    /// keyed by Observation ID, one per quoted passage
    /// ([`crate::citation::citations`]).
    pub const fn citations(&self) -> &BTreeMap<Id, Vec<Citation>> {
        &self.citations.current
    }
}

fn checked_report_basis(
    replay: &investigation_store::journal::CaseReplay,
    case: Id,
    audience: Audience,
) -> Option<State> {
    let level = ViewPolicy::for_audience(audience)
        .audience_policy()
        .audience
        .clearance();
    let record = current_report(&replay.state, case, level)?;
    let body: ReportBody = investigation_core::input::decode(&record.body).ok()?;
    if body.audience != level
        || body.snapshot >= record.header.acceptance_sequence
        || body.bytes != body.text.len() as u64
        || body.digest.as_str() != text_digest(&body.text)
    {
        return None;
    }
    let snapshot = Snapshot {
        sequence: body.snapshot,
        head_hash: replay.state.verified_snapshot(body.snapshot)?.clone(),
    };
    Some(replay.at_snapshot(&snapshot).ok()?.state)
}

/// The lines each Observation cites in an Artifact that holds more bytes
/// than one `source read` prints, the only ones a reader must read in line
/// ranges, taken from the case's citations: one span per quoted passage, in
/// order (ADR 0034).
fn long_citations(
    state: &State,
    citations: &BTreeMap<Id, Vec<Citation>>,
) -> BTreeMap<Id, Vec<(u64, u64)>> {
    let long = |artifact: &str| {
        artifact
            .parse::<Id>()
            .ok()
            .and_then(|id| state.current(id))
            .and_then(|record| serde_json::from_value::<ArtifactBody>(record.body.clone()).ok())
            .and_then(|body| body.size_bytes)
            .is_some_and(|size| size > MAX_EXCERPT_BYTES as u64)
    };
    citations
        .iter()
        .map(|(id, citations)| {
            let spans: Vec<(u64, u64)> = citations
                .iter()
                .filter(|citation| citation.artifact.as_deref().is_some_and(long))
                .filter(|citation| citation.bytes_state.is_none())
                .filter_map(|citation| citation.lines.map(|lines| (lines.start, lines.end)))
                .collect();
            (*id, spans)
        })
        .filter(|(_, spans)| !spans.is_empty())
        .collect()
}
