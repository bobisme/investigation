//! Exports: immutable files rendered from one exact, verified case snapshot.
//!
//! An export is where a case leaves the tool's control, so the properties that
//! matter (determinism, positive inclusion, a truthful manifest, a fresh
//! destination) belong to this one pipeline rather than to each kind:
//!
//! ```text
//!  journal ──ExportSnapshot::read(store, case, pin)──▶ pinned case snapshot + today's state
//!                                   │
//!            plan_export(kind, &snapshot, audience)   pure: no filesystem, clock, randomness, network or model
//!                                   ▼
//!            ExportPlan { files, manifest, exclusions }
//!                                   │
//!            write_export(&plan, out)                 only into a new or empty directory; never overwrites
//!                                   ▼
//!            DIR/<kind files> … DIR/export-manifest.json (written last)
//! ```
//!
//! - [`KINDS`] is the one registry of the §15.4 kinds: name, product
//!   ([`Product`]), purpose, required content and, once implemented, its
//!   [`ExportRenderer`]. A kind without a renderer is listed and refused with
//!   [`ExportError::KindNotAvailable`]; it is never approximated by another.
//! - [`ExportSnapshot`] pins one case to a verified head (the current head
//!   unless `--snapshot` names an earlier one) and keeps today's state beside
//!   it: disclosure always follows today's classification.
//! - [`Inclusion`] is positive inclusion under the strict audience policy
//!   (no ID-only placeholders, [`POLICY_VERSION`]): a record appears only
//!   when both its pinned and its current revision may be shown to the
//!   audience, and when nothing that challenges it or that it rests on is
//!   withheld, unless the audience may be told so by a fixed [`Caveat`]
//!   (internal and restricted may; public may not, and gets the record
//!   withheld instead). Effective state and the material bearing on each
//!   record are computed on the full pinned snapshot before anything is
//!   filtered ([`ExportInput::notes`]), so withholding a record never makes
//!   another one read stronger. Every withheld record of the case is an
//!   [`Exclusion`]; any exclusion makes the export `incomplete`, and the
//!   exact exclusions and caveated records go only to the publisher, never
//!   into the export. The table of what each audience gets is in the
//!   `inclusion` module documentation.
//! - [`Omission`]s are content a kind leaves out beyond record inclusion: a
//!   lesson, matrix row, gap or finding resting on what the audience may
//!   not see, or bytes the export cannot copy exactly. The kind reports
//!   each one ([`ExportInput::omit`], [`ExportInput::admits`]); any omission
//!   makes the export `incomplete` too, and only the publisher learns what
//!   was left out. What the export says instead is in the `omission` module
//!   documentation.
//! - [`ExportManifest`] (`inv.export-manifest.v1`) names the snapshot, the
//!   framework, renderer and schema versions, the audience and policy
//!   version, completeness, included source digests, supersession links and
//!   every file with its digest. It holds no time, path or other case, so the
//!   same snapshot, kind and policy give byte-identical files and manifest.
//! - [`Identifiers`] decide what the audience sees of record IDs and the
//!   snapshot. Public exports, and any export with `--remap-ids`, are
//!   rewritten after the kind plans them: every record ID becomes an
//!   opaque one assigned for this export, consistently across file names,
//!   bodies and the manifest, and the manifest names the bundle (sequence 0,
//!   a bundle digest) instead of the case journal. The canonical snapshot
//!   and the ID mapping go only to the publisher. Internal and restricted
//!   exports keep canonical IDs by default, and their manifest says so. A workspace archive is always canonical and
//!   refuses remapping. The table and the rules are in the `identifiers`
//!   module documentation.
//! - [`write_export`] writes a plan into a directory that does not exist or
//!   is empty, creating every file without replacing anything, and the
//!   manifest last. A failed write removes what it created.
//!
//! - A planned file that names a record withheld from the audience refuses
//!   the export (the `withheld` module): every file of a kind, or its copies
//!   of retained bytes alone when [`ExportRenderer::guard`] says so. In the
//!   kind's other files the fixed words [`NOT_SHOWN`] replace the ID, and
//!   only the publisher learns of it ([`ExportPlan::replaced`]).
//!
//! Adding a kind: write a unit type implementing [`ExportRenderer`] in a new
//! module here (pure: the planner purity test lists it), set it as the
//! `renderer` of its [`KINDS`] row, and add the module to the purity test.
//! The kind's whole contract with the audience policy is two calls, asked
//! on every channel it emits (bodies, titles, links, file names, tables,
//! counts, previews, summaries, search entries):
//!
//! - [`ExportInput::includes`] before a record, or anything derived from it,
//!   appears at all. Count only included records.
//! - [`ExportInput::caveats`] for each included record it shows: render
//!   every returned [`Caveat::text`] beside the record wherever its standing
//!   (title with a state, summary, table row) appears. Never paraphrase or
//!   drop it, and never add your own words about withheld material.
//!
//! And one report: whenever it leaves out content that is not itself a
//! withheld record (an entry, row, cell, status, gap, reason, file or bytes
//! of something it shows), [`ExportInput::omit`] it, or decide with
//! [`ExportInput::admits`], which reports the omission when it refuses. A
//! kind that prints completeness itself must report first and then ask
//! [`ExportInput::shortfall`].
//!
//! - Identifiers need no code in a kind: write canonical IDs, and the
//!   framework remaps them when the export is remapped. Take the snapshot
//!   to show from [`ExportInput::snapshot`] (never `case.head()`): its
//!   sequence is 0 when remapped, and [`ExportInput::remapped`] says so. Do
//!   not show other journal sequences or head hashes in a remapped export;
//!   a leftover head hash or canonical ID refuses the plan. Show a time the
//!   workspace stamped on a record only through
//!   [`ExportInput::record_time`] ([`RecordTimes`]: exact, the day, or not
//!   at all, by audience and identifier mode).
//!
//! Kinds that need more than records (retained bytes for attachments or an
//! archive, selected human notes) take them as explicit, digest-checked
//! inputs on [`ExportInput`], never by reading the workspace while planning:
//! [`Retained`] holds bytes checked against their digests, and
//! [`ExportInput::retained`] hands them to a case kind through
//! [`plan_export_with`].
//!
//! The workspace archive ([`Scope::All`]) is planned from every case, not
//! one: [`archive::plan_archive`] reads an [`archive::ArchiveSource`], uses
//! the same inclusion rule, manifest and writer, and refuses rather than
//! writes an incomplete archive. `archive verify` ([`verify`]) checks any
//! export directory against its manifest offline and, for an archive, the
//! chains and blobs, by restoring a private copy and running `check`.

mod analysis_report;
pub mod archive;
mod case_report;
mod decision_record;
mod handoff;
mod human_files;
mod identifiers;
mod inclusion;
mod manifest;
mod method_retrospective;
mod omission;
pub mod producer_bundle;
mod record_times;
mod report_blocks;
pub mod restore;
mod retained;
pub mod review_vault;
mod snapshot;
pub mod source;
mod status;
pub mod verify;
pub mod web;
mod withheld;
mod write;

use std::fmt;

use investigation_core::{
    PROGRAM_NAME,
    command::RevisionRef,
    derivation,
    identity::{Id, Kind},
    state::Record,
    wire::{Digest, ErrorCode, Failure},
};
use investigation_store::journal::hash_bytes;
use serde_json::Value;

use crate::{
    Audience, CaseSnapshot, Generation, PlanBuilder, RenderError, RenderPlan, ViewPolicy,
    note::NoteContext,
};

pub use identifiers::{ExportIdentity, IdentifierMode, Identifiers, REMAP_VERSION, Verbatim};
pub use inclusion::{Caveat, Caveated, Exclusion, Inclusion, caveats_approved, dependent_rule};
pub use manifest::{
    Completeness, ExportManifest, FileDigest, MANIFEST_SCHEMA, ManifestPolicy, ManifestSnapshot,
    ManifestVersions, SourceDigest, Statements, Supersession, manifest_schema,
};
pub use omission::{Omission, OmissionReason, Omissions, Omitted, Shortfall};
pub use record_times::RecordTimes;
pub use report_blocks::without_appendix;
pub use retained::{DigestMismatch, Retained};
pub use snapshot::{ExportSnapshot, Pin};
pub use status::{ReportState, ReportStatus, StatusSlot};
pub use withheld::{GuardScope, NOT_SHOWN, Replaced, replace_withheld};
pub use write::{Written, write_export};

/// Version of the shared pipeline: snapshot pinning, manifest and
/// destination rules. Bump it when any of them changes the bytes written;
/// the audience policy has its own [`POLICY_VERSION`].
/// v2 (W11.13): the manifest states its identifier mode, and public or
/// `--remap-ids` exports carry remapped IDs and a bundle snapshot.
/// v3 (bn-1vg8): completeness also counts what a kind left out beyond
/// record inclusion ([`Omission`]), with its own fixed statement.
pub const FRAMEWORK_VERSION: &str = "inv.export.v3";

/// Version of the export audience policy. v1: strict positive inclusion by
/// effective classification, judged at the pinned and the current revision,
/// with no placeholders for withheld records. v2 (W11.02): also the
/// dependent-record layer, so a record that rests on or is challenged by
/// withheld material carries a fixed caveat (internal, restricted) or is
/// withheld itself (public). v3 (bn-3jki): a written report that cites a
/// withheld record is withheld for every audience (`cites_withheld`).
pub const POLICY_VERSION: &str = "inv.export-policy.v3";

/// The manifest's file name inside every export. It is written last.
pub const MANIFEST_FILE: &str = "export-manifest.json";

/// What an export is for. Review exports and recovery archives have
/// different completeness and security guarantees (§16.3).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Product {
    /// A rendered document about the case for a reader.
    Report,
    /// A curated, browsable copy of the case for reviewers; not resumable.
    Review,
    /// The canonical state needed to recover the workspace; resumable.
    Archive,
    /// Structured records for another tool to read.
    Bundle,
}

impl Product {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Report => "report",
            Self::Review => "review",
            Self::Archive => "archive",
            Self::Bundle => "bundle",
        }
    }

    /// Whether an export of this product can restore canonical state.
    pub const fn resumable(self) -> bool {
        matches!(self, Self::Archive)
    }
}

/// What one export of a kind covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// One case at one verified snapshot ([`plan_export`]).
    Case,
    /// Every case, each at its verified head ([`archive::plan_archive`]).
    All,
}

/// Plans one kind's files. Implementations must be pure: no filesystem,
/// clock, randomness, network or model call, and no hash-order iteration.
pub trait ExportRenderer: Sync {
    /// Identifies this kind's output format. Bump it whenever the bytes
    /// planned for the same input change.
    fn version(&self) -> &'static str;

    /// What one export covers; a case unless the kind says otherwise.
    fn scope(&self) -> Scope {
        Scope::Case
    }

    /// Which of the planned files may not name a withheld record. A kind
    /// that does not choose is refused for any file that names one; in the
    /// files a kind leaves unguarded, [`NOT_SHOWN`] replaces the ID.
    fn guard(&self) -> GuardScope {
        GuardScope::EveryFile
    }

    /// Add this kind's files to `files`. Show a record's content only when
    /// [`ExportInput::includes`] admits it, and always with its
    /// [`ExportInput::caveats`]. The manifest file name is reserved.
    fn plan(&self, input: &ExportInput<'_>, files: &mut PlanBuilder) -> Result<(), RenderError>;
}

/// One row of the kind registry.
pub struct KindSpec {
    /// The `--kind` value.
    pub name: &'static str,
    pub product: Product,
    /// Intended use, one line.
    pub purpose: &'static str,
    /// What the kind must contain (§15.4).
    pub contains: &'static str,
    renderer: Option<&'static dyn ExportRenderer>,
}

impl KindSpec {
    /// Whether this build can produce the kind.
    pub const fn available(&self) -> bool {
        self.renderer.is_some()
    }

    /// What one export of the kind covers.
    pub fn scope(&self) -> Scope {
        self.renderer
            .map_or(Scope::Case, |renderer| renderer.scope())
    }
}

impl fmt::Debug for KindSpec {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("KindSpec")
            .field("name", &self.name)
            .field("product", &self.product)
            .field("available", &self.available())
            .finish_non_exhaustive()
    }
}

/// Every export kind, in the order §15.4 lists them.
pub const KINDS: &[KindSpec] = &[
    KindSpec {
        name: "handoff",
        product: Product::Report,
        purpose: "Continue the case as a fresh agent or person.",
        contains: "Snapshot, question, knowns and unknowns, strongest counterargument, next investigation step.",
        renderer: Some(&handoff::Handoff),
    },
    KindSpec {
        name: "case-report",
        product: Product::Report,
        purpose: "Report a general inquiry.",
        contains: "Objective, methods, original observations, alternatives, supported conclusions, limits, open issues, retrospective highlights.",
        renderer: Some(&case_report::CaseReport),
    },
    KindSpec {
        name: "analysis-report",
        product: Product::Report,
        purpose: "Report a causal or empirical case.",
        contains: "Reproduction conditions, baselines, runs and controls, uncertainty, root-cause or measurement assessment.",
        renderer: Some(&analysis_report::AnalysisReport),
    },
    KindSpec {
        name: "decision-record",
        product: Product::Report,
        purpose: "Record an evaluative decision, ADR-like.",
        contains: "Context, options, hard constraints, criteria, evidence, choice, tradeoffs, consequences, revisit trigger, unresolved warnings.",
        renderer: Some(&decision_record::DecisionRecord),
    },
    KindSpec {
        name: "method-retrospective",
        product: Product::Report,
        purpose: "Learn from a completed or paused inquiry.",
        contains: "Approaches attempted, effective and invalid routes, constraints, limits, proposed lessons and reviewer status.",
        renderer: Some(&method_retrospective::MethodRetrospective),
    },
    KindSpec {
        name: "workspace-archive",
        product: Product::Archive,
        purpose: "Recover canonical state in full.",
        contains: "Journal, retained blobs, schemas and owner configuration, with an integrity manifest.",
        renderer: Some(&archive::ArchiveRenderer),
    },
    KindSpec {
        name: "producer-bundle",
        product: Product::Bundle,
        purpose: "Hand recorded runs to another tool.",
        contains: "Versioned structured records, mappings, original lineage, completeness.",
        renderer: Some(&producer_bundle::ProducerBundleRenderer),
    },
    KindSpec {
        name: web::KIND,
        product: Product::Review,
        purpose: "Hand over the case with its written report, for people and agents to read offline.",
        contains: "The written report first with a banner of its check and review, every shown record with a stable anchor, retained sources as numbered lines, and the generated case report; inert HTML.",
        renderer: Some(&web::Web),
    },
];

/// The registry row for `name`.
pub fn kind(name: &str) -> Option<&'static KindSpec> {
    KINDS.iter().find(|spec| spec.name == name)
}

/// Every kind name, in registry order.
pub fn kind_names() -> Vec<&'static str> {
    KINDS.iter().map(|spec| spec.name).collect()
}

/// Names of the kinds this build can produce.
pub fn available_kinds() -> Vec<&'static str> {
    KINDS
        .iter()
        .filter(|spec| spec.available())
        .map(|spec| spec.name)
        .collect()
}

/// What a kind renderer plans from. Everything is in memory.
pub struct ExportInput<'a> {
    pub kind: &'static KindSpec,
    pub audience: Audience,
    /// The pinned case snapshot.
    pub case: &'a CaseSnapshot,
    /// Titles, freshness and effective states computed on the full pinned
    /// snapshot, before inclusion. Its own visibility answers use the
    /// working-vault policy; ask [`Self::includes`] before showing content.
    pub notes: &'a NoteContext<'a>,
    pub inclusion: &'a Inclusion<'a>,
    /// Revision-bound report facts under the same disclosure policy.
    pub evidence: &'a crate::citation::EvidenceResolver<'a>,
    pub(crate) report_basis: Option<&'a investigation_core::state::State>,
    /// Retained bytes the caller read and checked against their digests
    /// before planning; empty unless given to [`plan_export_with`]. Copy
    /// bytes only of records [`Self::includes`] admits.
    pub retained: &'a Retained,
    /// The snapshot the export names and whether IDs are remapped.
    pub identity: &'a ExportIdentity,
    /// The lines each Observation cites in an Artifact too large for one
    /// `source read`; see [`ExportSnapshot::long_citations`].
    pub long_citations: &'a std::collections::BTreeMap<Id, Vec<(u64, u64)>>,
    /// The citation of every source-backed Observation; see
    /// [`ExportSnapshot::citations`]. Show one only through
    /// [`Self::citation`], which applies this audience.
    pub citations: &'a std::collections::BTreeMap<Id, Vec<crate::citation::Citation>>,
    /// What the kind reported leaving out; see [`Self::omit`].
    pub(crate) omissions: &'a Omissions,
    /// The files the kind copied byte for byte; see [`Self::copied_verbatim`].
    pub(crate) verbatim: &'a Verbatim,
    /// `next`'s finishing steps on the pinned snapshot (`inv.finishing.v1`),
    /// which a report's draft banner words (bn-hs4l); `None` when they
    /// could not be computed.
    pub finishing: Option<&'a investigation_core::finishing::FinishingSteps>,
    /// Where a report kind leaves the status it opens with (bn-3hne).
    pub(crate) status: &'a StatusSlot,
}

impl ExportInput<'_> {
    /// Whether the record's title, summary and content may appear, and be
    /// counted. Ask it on every channel before a record, or anything derived
    /// from it, appears.
    pub fn includes(&self, record: &Record) -> bool {
        self.inclusion.includes(record)
    }

    /// The citations of an included source-backed Observation as this
    /// audience may see them (bn-1sob): one per quoted passage, the first
    /// then each further one in order (ADR 0034); empty when it has none.
    /// The source is named only when it is included, and the span only when
    /// the cited Artifact is. A remapped export rewrites the IDs it holds
    /// with every other ID.
    ///
    /// A quote that names a withheld record is left out; [`Self::passages`]
    /// says which.
    pub fn citations(&self, observation: &Record) -> Vec<crate::citation::Citation> {
        self.passages(observation)
            .into_iter()
            .map(|(citation, _)| citation)
            .collect()
    }

    /// [`Self::citations`], each with whether its quote is left out because
    /// it names a withheld record (bn-2d24). A quote is never reworded: it
    /// would no longer be what the source says. A kind that would show the
    /// quote says that the excerpt is withheld, and reports an
    /// [`Omitted::Quote`].
    pub fn passages(&self, observation: &Record) -> Vec<(crate::citation::Citation, bool)> {
        let Ok(evidence) = self.evidence.resolve(observation.reference()) else {
            return Vec::new();
        };
        evidence
            .passages
            .into_iter()
            .map(|mut citation| {
                // Reports print no command; `source read` is not an export's to offer.
                citation.read_id = None;
                let withheld = citation
                    .quote
                    .take_if(|quote| self.names_withheld(quote.as_bytes()).is_some())
                    .is_some();
                (citation, withheld)
            })
            .collect()
    }

    /// Whether remapping identifiers will rewrite part of `quote`, so that
    /// it no longer reads as the source does. A kind says so beside it. Not
    /// asked for `restricted`, whose output bn-2d24 leaves as it was; the
    /// audience decides, not what was withheld, which the words would tell.
    pub fn remap_alters(&self, quote: &str) -> bool {
        self.audience != Audience::Restricted
            && self.remapped()
            && identifiers::remap_alters(self.case, quote.as_bytes())
    }

    /// The fixed caveats to show beside an included record wherever its
    /// standing appears, in a fixed order; empty when it needs none. Render
    /// each [`Caveat::text`] as given.
    pub fn caveats(&self, record: &Record) -> &[Caveat] {
        self.inclusion.caveats(record)
    }

    /// Report content this kind left out beyond record inclusion. Any
    /// omission makes the export incomplete; the publisher alone learns
    /// what it was. Reporting the same omission again keeps one.
    pub fn omit(&self, omission: Omission) {
        self.omissions.report(omission);
    }

    /// The first record withheld from this audience that `text` names by ID,
    /// in any letter case; the case itself is excepted.
    pub fn names_withheld(&self, text: &[u8]) -> Option<Id> {
        if self.inclusion.withholds_nothing() {
            return None;
        }
        withheld::ids_in(text)
            .into_iter()
            .find(|id| self.withheld(*id))
    }

    /// Whether `id` is a record withheld from this audience, other than the
    /// case itself.
    fn withheld(&self, id: Id) -> bool {
        id != self.case.case_id() && self.inclusion.withholds(id)
    }

    /// Report that the file planned at `path` is a byte-for-byte copy of
    /// retained evidence with `digest`, held by the shown record `held_by`.
    /// The plan is refused if the file names a withheld record (bn-1baz), is
    /// missing or, after identifiers are remapped, hashes to anything else
    /// (bn-397s). Copy bytes into a remapped export only when the shared
    /// identifier guard (`may_hold_identifier`) finds nothing in them.
    pub fn copied_verbatim(&self, path: &str, digest: Digest, held_by: Id) {
        self.verbatim.report(path, digest, held_by);
    }

    /// Why content resting on the records `ids` names may not appear:
    /// `None` when every one of them is included, else
    /// [`OmissionReason::RestsOnWithheld`] when any is withheld, else
    /// [`OmissionReason::RestsOnUnresolved`] (a record the snapshot does
    /// not hold, which cannot be judged for the audience).
    pub fn rests_on(&self, ids: impl IntoIterator<Item = Id>) -> Option<OmissionReason> {
        let state = self.case.state();
        let mut reason = None;
        for id in ids {
            match state.current(id) {
                Some(record) if self.includes(record) => {}
                Some(_) => return Some(OmissionReason::RestsOnWithheld),
                None => reason = Some(OmissionReason::RestsOnUnresolved),
            }
        }
        reason
    }

    /// Whether content resting on `ids` may appear. When it may not, the
    /// omission `omitted` builds from the reason is reported and this
    /// returns false: the kind then leaves the content out.
    pub fn admits(
        &self,
        ids: impl IntoIterator<Item = Id>,
        omitted: impl FnOnce(OmissionReason) -> Omission,
    ) -> bool {
        match self.rests_on(ids) {
            None => true,
            Some(reason) => {
                self.omit(omitted(reason));
                false
            }
        }
    }

    /// The entries of a Retrospective's `field` (`effective_steps`,
    /// `invalid_or_misleading_steps` or `lessons`) that may appear, with
    /// their index. A step or lesson is authored text that may restate what
    /// it cites, and a caveat cannot vouch for that text, so an entry citing
    /// any record withheld from the audience, or one the snapshot does not
    /// hold, is left out for every audience and reported as an omission
    /// (W11.06, bn-91gz). Every kind that shows such entries asks this.
    pub fn retrospective_entries<'r>(
        &self,
        retrospective: &'r Record,
        field: &str,
    ) -> Vec<(usize, &'r Value)> {
        let content = if field == "lessons" {
            Omitted::Lesson
        } else {
            Omitted::Step
        };
        retrospective.body[field]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(index, entry)| {
                let cited = entry
                    .get("support_refs")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|id| id.as_str()?.parse::<Id>().ok());
                self.admits(cited, |reason| {
                    Omission::new(content, reason)
                        .of(retrospective.header.id)
                        .at(format!("{field}[{index}]"))
                })
            })
            .collect()
    }

    /// What made the export incomplete so far, for a kind that prints its
    /// own completeness: report every omission before asking.
    pub fn shortfall(&self) -> Shortfall {
        Shortfall::of(
            !self.inclusion.exclusions().is_empty(),
            !self.omissions.is_empty(),
        )
    }

    /// The snapshot to show: the case snapshot, or the bundle when IDs are
    /// remapped (sequence 0, a bundle digest). Never show `case.head()`.
    pub const fn snapshot(&self) -> &ManifestSnapshot {
        &self.identity.snapshot
    }

    /// Whether this export's IDs and snapshot are remapped. A remapped export
    /// must not show journal sequences or head hashes, and shows record
    /// times only as [`Self::record_times`] allows.
    pub fn remapped(&self) -> bool {
        self.identity.mode == IdentifierMode::Remapped
    }

    /// How precisely this export shows the times the workspace stamped on
    /// records (bn-18la): exact when canonical, the day when remapped,
    /// none for public.
    pub const fn record_times(&self) -> RecordTimes {
        RecordTimes::for_export(self.audience, self.identity.mode)
    }

    /// The text to show for a record time (`recorded_at`, `created_at`, a
    /// stamped `acquired_at`), or `None` when it may not show. Every kind
    /// that shows one takes its text from here.
    pub fn record_time(&self, time: &str) -> Option<String> {
        self.record_times().show(time)
    }

    /// The record's safe display title when it is included. A title derived
    /// from other records (a comparison's option and criterion, a decision's
    /// choice) draws only on included ones; when it cannot be built, for any
    /// reason, the record gets a neutral label naming its kind, never an ID,
    /// so a withheld record leaves no trace and no difference behind.
    ///
    /// A remapped export shows no journal sequence, so a retrospective there
    /// is labelled by its kind, not by the sequence it describes.
    pub fn title(&self, record: &Record) -> Option<String> {
        if !self.includes(record) {
            return None;
        }
        if self.remapped() && record.header.id.kind() == Kind::Retrospective {
            return Some("Retrospective".to_owned());
        }
        self.notes
            .title_shown(record, &|other| self.includes(other))
            .or_else(|| match record.header.id.kind() {
                Kind::Decision => Some("Decision".to_owned()),
                Kind::Comparison => Some("Comparison".to_owned()),
                _ => None,
            })
    }
}

/// A planned export: the kind's files, its manifest, and the exact
/// exclusions, omissions and caveated records, which only the publisher
/// sees.
#[derive(Debug, Clone)]
pub struct ExportPlan {
    kind: &'static KindSpec,
    files: RenderPlan,
    manifest: ExportManifest,
    manifest_bytes: Vec<u8>,
    exclusions: Vec<Exclusion>,
    omissions: Vec<Omission>,
    caveated: Vec<Caveated>,
    replaced: Vec<Replaced>,
    identifiers: Identifiers,
    status: Option<ReportStatus>,
}

impl ExportPlan {
    /// The status a report kind opens with, as its main file says it (IDs
    /// remapped as the files are); `None` for a kind without one
    /// (bn-3hne).
    pub const fn status(&self) -> Option<&ReportStatus> {
        self.status.as_ref()
    }

    pub const fn kind(&self) -> &'static KindSpec {
        self.kind
    }

    /// The kind's files in publish order, without the manifest.
    pub fn files(&self) -> &RenderPlan {
        &self.files
    }

    pub const fn manifest(&self) -> &ExportManifest {
        &self.manifest
    }

    /// The exact bytes of [`MANIFEST_FILE`].
    pub fn manifest_bytes(&self) -> &[u8] {
        &self.manifest_bytes
    }

    /// Records the audience policy withheld, in ID order. Private to the
    /// publisher: they are never written into the export.
    pub fn exclusions(&self) -> &[Exclusion] {
        &self.exclusions
    }

    /// Content the kind left out beyond record inclusion, in a fixed
    /// order. Private to the publisher: never written into the export.
    pub fn omissions(&self) -> &[Omission] {
        &self.omissions
    }

    /// Records shown with caveats, in ID order. Private to the publisher.
    pub fn caveated(&self) -> &[Caveated] {
        &self.caveated
    }

    /// Withheld records whose IDs the kind's text held and [`NOT_SHOWN`]
    /// replaced, in ID order. Private to the publisher.
    pub fn replaced(&self) -> &[Replaced] {
        &self.replaced
    }

    /// Nothing withheld and nothing left out: the manifest reads
    /// `complete` exactly when this holds.
    pub fn complete(&self) -> bool {
        self.exclusions.is_empty() && self.omissions.is_empty()
    }

    /// The canonical snapshot and, when remapped, the ID mapping. Private to
    /// the publisher: never written into the export.
    pub const fn identifiers(&self) -> &Identifiers {
        &self.identifiers
    }
}

/// Why an export was not produced. Nothing is written in any of these cases
/// except [`ExportError::Destination`] and [`ExportError::Render`] raised
/// while writing, after which the files written are removed again.
#[derive(Debug)]
pub enum ExportError {
    /// The kind is registered but this build has no renderer for it.
    KindNotAvailable { kind: &'static str },
    /// The plan was refused or could not be built.
    Render(RenderError),
    /// The destination exists and is not an empty directory.
    DestinationNotEmpty,
    /// The destination exists, and this kind is written only into a
    /// directory the export creates (a review copy).
    DestinationExists,
    /// The destination is a link, not a directory, or not a single new name.
    DestinationUnsafe(&'static str),
    /// A destination file operation failed.
    Destination { path: String, error: std::io::Error },
    /// `--require-complete` was given and the policy withheld records or
    /// the kind left content out, or the kind is never written incomplete
    /// (an archive).
    Incomplete {
        exclusions: Vec<Exclusion>,
        omissions: Vec<Omission>,
    },
    /// The kind must show every record as recorded (an archive), and the
    /// policy would show these only with caveats.
    Caveated { caveated: Vec<Caveated> },
    /// The kind covers every case and has its own planning entry.
    AllCases { kind: &'static str },
    /// An archive holds every byte, so it is made only for this audience.
    ArchiveAudience { required: &'static str },
    /// The planner needed retained bytes the caller did not read.
    MissingRetained { digest: Digest },
    /// IDs cannot be remapped in a kind that restores canonical state.
    RemapResumable { kind: &'static str },
    /// A remapped plan still held a canonical identifier, or two
    /// identifiers would share one remapped value.
    IdentifierRefused { path: String, reason: &'static str },
}

impl From<RenderError> for ExportError {
    fn from(error: RenderError) -> Self {
        Self::Render(error)
    }
}

impl ExportError {
    pub fn to_failure(&self) -> Failure {
        let code = match self {
            Self::KindNotAvailable { .. }
            | Self::DestinationUnsafe(_)
            | Self::DestinationNotEmpty
            | Self::DestinationExists
            | Self::AllCases { .. }
            | Self::ArchiveAudience { .. }
            | Self::RemapResumable { .. } => ErrorCode::InvalidInput,
            Self::Incomplete { .. } | Self::Caveated { .. } | Self::IdentifierRefused { .. } => {
                ErrorCode::GateFailed
            }
            Self::MissingRetained { .. } => ErrorCode::IntegrityFailure,
            Self::Render(error) => return error.to_failure(),
            Self::Destination { .. } => ErrorCode::IoFailure,
        };
        Failure::new(code, self.to_string())
    }
}

impl fmt::Display for ExportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KindNotAvailable { kind } => write!(
                formatter,
                "The export kind {kind} is planned but this build cannot produce it yet. \
                 Available kinds: {}.",
                available_kinds().join(", ")
            ),
            Self::Render(error) => write!(formatter, "{error}"),
            Self::DestinationNotEmpty => formatter.write_str(
                "The destination already exists and is not empty. An export never \
                 overwrites or merges; name a new directory with --out.",
            ),
            Self::DestinationExists => formatter.write_str(
                "The destination already exists. A review copy is written only into a new \
                 directory, so it never lands beside or inside other files; name a directory \
                 that does not exist with --out.",
            ),
            Self::DestinationUnsafe(reason) => {
                write!(formatter, "The destination is refused: {reason}.")
            }
            Self::Destination { path, error } => write!(
                formatter,
                "{path}: {error}. The files this export created were removed."
            ),
            Self::Incomplete {
                exclusions,
                omissions,
            } => write!(
                formatter,
                "The audience policy withholds {} record(s) and the export would leave out {} \
                 further item(s), so it would be incomplete, and it must be complete \
                 (--require-complete, or an archive). Nothing was written.",
                exclusions.len(),
                omissions.len()
            ),
            Self::Caveated { caveated } => write!(
                formatter,
                "The audience policy would show {} record(s) only with caveats, and an archive \
                 copies every record as recorded. Nothing was written.",
                caveated.len()
            ),
            Self::AllCases { kind } => write!(
                formatter,
                "The export kind {kind} covers every case of the workspace and is planned \
                 by its own entry, not from one case."
            ),
            Self::ArchiveAudience { required } => write!(
                formatter,
                "A workspace archive copies every journal event and retained byte, and a hash \
                 chain cannot leave one out, so it is made only for the {required} audience. \
                 For a copy to share, export a report or review kind instead."
            ),
            Self::MissingRetained { digest } => write!(
                formatter,
                "The retained bytes of {digest} were not read before planning. Run \
                 investigation workspace check."
            ),
            Self::RemapResumable { kind } => write!(
                formatter,
                "The export kind {kind} restores canonical state, so its IDs cannot be \
                 remapped; export it without --remap-ids."
            ),
            Self::IdentifierRefused { path, reason } => write!(
                formatter,
                "The export was refused because {reason}{}. Nothing was written.",
                if path.is_empty() {
                    String::new()
                } else {
                    format!(" ({path})")
                }
            ),
        }
    }
}

impl std::error::Error for ExportError {}

/// Plan `kind` for `snapshot` and `audience` with the audience's default
/// identifiers: remapped for public, canonical otherwise. Pure: the same
/// snapshot, kind and policy give a byte-identical plan and manifest.
pub fn plan_export(
    kind: &'static KindSpec,
    snapshot: &ExportSnapshot,
    audience: Audience,
) -> Result<ExportPlan, ExportError> {
    plan_export_with(kind, snapshot, audience, &Retained::none())
}

/// [`plan_export`] with retained bytes the kind may copy, read and checked
/// against their digests by the caller.
pub fn plan_export_with(
    kind: &'static KindSpec,
    snapshot: &ExportSnapshot,
    audience: Audience,
    retained: &Retained,
) -> Result<ExportPlan, ExportError> {
    plan_export_remap(kind, snapshot, audience, retained, false)
}

/// [`plan_export_with`], with `remap_ids` remapping IDs for any audience
/// (public always is). A resumable kind refuses remapping.
pub fn plan_export_remap(
    kind: &'static KindSpec,
    snapshot: &ExportSnapshot,
    audience: Audience,
    retained: &Retained,
    remap_ids: bool,
) -> Result<ExportPlan, ExportError> {
    plan_case(kind, snapshot, audience, retained, remap_ids, true)
}

/// The plan of a report kind without the copies of retained bytes it would
/// put beside its main file, for a caller that prints that file alone. The
/// main file is the one [`plan_export_with`] plans, byte for byte. What a
/// copy names is not shown, so it refuses nothing here.
pub fn plan_report(
    kind: &'static KindSpec,
    snapshot: &ExportSnapshot,
    audience: Audience,
    retained: &Retained,
) -> Result<ExportPlan, ExportError> {
    plan_case(kind, snapshot, audience, retained, false, false)
}

fn plan_case(
    kind: &'static KindSpec,
    snapshot: &ExportSnapshot,
    audience: Audience,
    retained: &Retained,
    remap_ids: bool,
    copies: bool,
) -> Result<ExportPlan, ExportError> {
    let renderer = kind
        .renderer
        .ok_or(ExportError::KindNotAvailable { kind: kind.name })?;
    if renderer.scope() != Scope::Case {
        return Err(ExportError::AllCases { kind: kind.name });
    }
    let policy = ViewPolicy::for_audience(audience);
    let pinned = snapshot.pinned();
    let case = snapshot.case();
    let generation = Generation::new(renderer.version(), pinned, &policy);
    let notes = NoteContext::new(case, &policy, &generation);
    let evidence = crate::citation::EvidenceResolver::new(snapshot, audience);
    let inclusion = &evidence.inclusion;
    let mode = IdentifierMode::for_audience(audience, remap_ids);
    let mut remapper = identifiers::Remapper::new(kind, case, audience, mode)?;
    let identity = remapper.identity();
    let omissions = Omissions::new();
    let verbatim = Verbatim::new();
    let finishing =
        investigation_core::finishing::case_finishing_steps(case.state(), case.case_id()).ok();
    let status = StatusSlot::new();
    let input = ExportInput {
        kind,
        audience,
        case,
        notes: &notes,
        inclusion,
        evidence: &evidence,
        report_basis: snapshot.report_basis.as_ref(),
        retained,
        identity: &identity,
        long_citations: snapshot.long_citations(),
        citations: snapshot.citations(),
        omissions: &omissions,
        verbatim: &verbatim,
        finishing: finishing.as_ref(),
        status: &status,
    };
    let mut files = PlanBuilder::new(generation.clone());
    renderer.plan(&input, &mut files)?;
    let mut files = files.finish();
    let none = Verbatim::new();
    if !copies {
        files = without_copies(&files, &verbatim)?;
    }
    withheld::guard(&input, &files, renderer.guard())?;
    let (files, mut replaced) = withheld::reword(&input, files)?;
    let files = remapper.plan(
        files,
        &verified_chain(snapshot),
        case.state().records().map(|record| record.header.id),
        if copies { &verbatim } else { &none },
    )?;
    if files.entry(MANIFEST_FILE).is_some() {
        return Err(RenderError::DuplicatePath(MANIFEST_FILE.to_owned()).into());
    }
    let exclusions = inclusion.exclusions();
    let omissions = omissions.list();
    let caveated = inclusion.caveated();
    let shortfall = Shortfall::of(!exclusions.is_empty(), !omissions.is_empty());
    let completeness = shortfall.completeness();
    let (sources, supersession) = manifest_parts(case.state(), |record| input.includes(record));
    let parts = remap_parts(&mut remapper, sources, supersession)?;
    let status = status
        .take()
        .map(|status| {
            status.try_map(|line| {
                let (line, ids) = replace_withheld(line, |id| input.withheld(id));
                replaced.extend(ids);
                remapper.line(&line)
            })
        })
        .transpose()?;
    let snapshot = remapper.exported_snapshot().clone();
    let mut plan = finish_plan_identified(
        kind,
        renderer,
        files,
        snapshot,
        ManifestPolicy {
            version: POLICY_VERSION.to_owned(),
            audience: audience.as_str().to_owned(),
            placeholders: false,
        },
        parts,
        completeness,
        Statements::fixed(shortfall, audience, mode),
        Withheld {
            exclusions,
            omissions,
            caveated,
        },
        remapper.finish(),
    );
    plan.status = status;
    plan.replaced = withheld::account(&input, &replaced);
    Ok(plan)
}

/// `files` without the byte-for-byte copies `verbatim` reports.
fn without_copies(files: &RenderPlan, verbatim: &Verbatim) -> Result<RenderPlan, RenderError> {
    let mut kept = PlanBuilder::new(files.generation().clone());
    for entry in files.entries() {
        if verbatim.held_by(entry.path().as_str()).is_none() {
            kept.add(
                entry.phase(),
                entry.path().clone(),
                entry.content().to_vec(),
                entry.projects(),
            )?;
        }
    }
    Ok(kept.finish())
}

/// Every head hash the case's verified journal has had: the pinned chain
/// from genesis, and today's when the pin is an earlier head.
fn verified_chain(snapshot: &ExportSnapshot) -> Vec<&Digest> {
    let case = snapshot.case();
    let pinned = case.state();
    let mut chain: Vec<_> = (0..=case.head().sequence)
        .filter_map(|sequence| pinned.verified_snapshot(sequence))
        .collect();
    if let Some(today) = snapshot.today() {
        chain.extend(
            (case.head().sequence + 1..=snapshot.latest().sequence)
                .filter_map(|sequence| today.verified_snapshot(sequence)),
        );
    }
    chain.push(&snapshot.latest().head_hash);
    chain
}

/// The manifest's references as the export shows them.
fn remap_parts(
    remapper: &mut identifiers::Remapper,
    sources: Vec<SourceDigest>,
    supersession: Vec<Supersession>,
) -> Result<(Vec<SourceDigest>, Vec<Supersession>), ExportError> {
    let sources = sources
        .into_iter()
        .map(|source| {
            Ok(SourceDigest {
                artifact: remapper.reference(source.artifact)?,
                sha256: source.sha256,
            })
        })
        .collect::<Result<_, ExportError>>()?;
    let supersession = supersession
        .into_iter()
        .map(|link| {
            Ok(Supersession {
                record: remapper.reference(link.record)?,
                supersedes: link
                    .supersedes
                    .map(|reference| remapper.reference(reference))
                    .transpose()?,
                superseded_by: link
                    .superseded_by
                    .map(|reference| remapper.reference(reference))
                    .transpose()?,
            })
        })
        .collect::<Result<_, ExportError>>()?;
    Ok((sources, supersession))
}

/// The manifest's `sources` and `supersession` entries for the records of
/// `state` that `includes` admits.
pub(crate) fn manifest_parts(
    state: &investigation_core::state::State,
    includes: impl Fn(&Record) -> bool,
) -> (Vec<SourceDigest>, Vec<Supersession>) {
    let included = || state.records().filter(|record| includes(record));
    let sources = included()
        .filter(|record| record.header.id.kind() == Kind::Artifact)
        .filter_map(|record| {
            let digest = derivation::artifact_body(state, record.reference())?.digest?;
            Some(SourceDigest {
                artifact: record.reference(),
                sha256: digest,
            })
        })
        .collect();
    let supersession = included()
        .filter_map(|record| {
            let visible = |reference: Option<RevisionRef>| {
                reference.filter(|reference| state.current(reference.id).is_some_and(&includes))
            };
            let supersedes = visible(revision_ref(&record.body["supersedes"]));
            let superseded_by = visible(revision_ref(&record.body["superseded_by"]));
            (supersedes.is_some() || superseded_by.is_some()).then(|| Supersession {
                record: record.reference(),
                supersedes,
                superseded_by,
            })
        })
        .collect();
    (sources, supersession)
}

/// What the publisher alone learns about one plan.
pub(crate) struct Withheld {
    pub exclusions: Vec<Exclusion>,
    pub omissions: Vec<Omission>,
    pub caveated: Vec<Caveated>,
}

/// Build the manifest over planned `files` and wrap both in a plan, with
/// canonical identifiers (a workspace archive's).
#[allow(clippy::too_many_arguments)]
pub(crate) fn finish_plan(
    kind: &'static KindSpec,
    renderer: &dyn ExportRenderer,
    files: RenderPlan,
    snapshot: ManifestSnapshot,
    policy: ManifestPolicy,
    parts: (Vec<SourceDigest>, Vec<Supersession>),
    completeness: Completeness,
    statements: Statements,
    withheld: Withheld,
) -> ExportPlan {
    let identifiers = Identifiers::canonical_only(snapshot.clone());
    finish_plan_identified(
        kind,
        renderer,
        files,
        snapshot,
        policy,
        parts,
        completeness,
        statements,
        withheld,
        identifiers,
    )
}

/// [`finish_plan`] with the plan's identifiers; `snapshot`, `parts` and
/// `files` are as the export shows them.
#[allow(clippy::too_many_arguments)]
fn finish_plan_identified(
    kind: &'static KindSpec,
    renderer: &dyn ExportRenderer,
    files: RenderPlan,
    snapshot: ManifestSnapshot,
    policy: ManifestPolicy,
    (sources, supersession): (Vec<SourceDigest>, Vec<Supersession>),
    completeness: Completeness,
    statements: Statements,
    Withheld {
        exclusions,
        omissions,
        caveated,
    }: Withheld,
    identifiers: Identifiers,
) -> ExportPlan {
    let file_digests: Vec<FileDigest> = files
        .entries()
        .iter()
        .map(|entry| FileDigest {
            path: entry.path().as_str().to_owned(),
            sha256: entry.sha256().clone(),
            bytes: entry.content().len() as u64,
        })
        .collect();
    let versions = ManifestVersions {
        framework: FRAMEWORK_VERSION.to_owned(),
        renderer: renderer.version().to_owned(),
        manifest_schema: MANIFEST_SCHEMA.to_owned(),
        freshness_rules: investigation_core::freshness::FRESHNESS_RULES_VERSION,
    };
    let export_id = export_id(
        kind.name,
        &versions,
        &policy,
        &snapshot,
        &file_digests,
        completeness,
    );
    let manifest = ExportManifest {
        schema_version: MANIFEST_SCHEMA.to_owned(),
        export_id,
        kind: kind.name.to_owned(),
        product: kind.product,
        resumable: kind.product.resumable(),
        generator: PROGRAM_NAME.to_owned(),
        versions,
        snapshot,
        identifiers: Some(identifiers.mode()),
        policy,
        completeness,
        sources,
        supersession,
        files: file_digests,
        statements,
    };
    let mut manifest_bytes =
        serde_json::to_vec_pretty(&manifest).expect("export manifest serializes");
    manifest_bytes.push(b'\n');
    ExportPlan {
        kind,
        files,
        manifest,
        manifest_bytes,
        exclusions,
        omissions,
        caveated,
        replaced: Vec::new(),
        identifiers,
        status: None,
    }
}

fn revision_ref(value: &Value) -> Option<RevisionRef> {
    serde_json::from_value(value.clone()).ok()
}

/// The `export_id` a manifest's own fields and file digests give. A
/// manifest whose `export_id` differs was edited after it was written.
pub fn expected_export_id(manifest: &ExportManifest) -> String {
    export_id(
        &manifest.kind,
        &manifest.versions,
        &manifest.policy,
        &manifest.snapshot,
        &manifest.files,
        manifest.completeness,
    )
}

/// `exp_<sha256 hex>` over everything the manifest attests: equal exports
/// share it, and any change to their bytes or completeness changes it.
/// `archive verify` recomputes it from a manifest's own fields.
pub(crate) fn export_id(
    kind: &str,
    versions: &ManifestVersions,
    policy: &ManifestPolicy,
    snapshot: &ManifestSnapshot,
    files: &[FileDigest],
    completeness: Completeness,
) -> String {
    let mut text = format!(
        "inv.export-id.v1\nkind {kind}\nframework {}\nrenderer {}\npolicy {} {}\ncase {} {} {}\ncompleteness {}\n",
        versions.framework,
        versions.renderer,
        policy.version,
        policy.audience,
        snapshot.case_id,
        snapshot.sequence,
        snapshot.head_hash,
        completeness.as_str(),
    );
    for file in files {
        text.push_str(&format!("file {} {}\n", file.sha256, file.path));
    }
    let digest = hash_bytes(text.as_bytes());
    format!("exp_{}", digest.as_str().trim_start_matches("sha256:"))
}

#[cfg(test)]
mod tests;
