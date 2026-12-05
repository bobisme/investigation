//! Source, artifact, observation and selector payloads. Source/artifact records
//! are produced by ingest; callers cannot create them with a standalone write.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, collections::BTreeMap};

use crate::{
    command::{Reference, RevisionRef},
    header::SourceTime,
    identity::{Id, Kind},
    input::DecimalString,
    wire::Digest,
};

/// The selector schema is versioned independently from record and command schemas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum SelectorVersion {
    #[serde(rename = "inv.selector.v1")]
    V1,
}

/// The actual discriminated union. `EvidenceSelector` binds this to a digest
/// and a core-computed validation result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum SelectorKind {
    Whole,
    ByteRange {
        start: u64,
        end: u64,
    },
    TextLines {
        start_line: u64,
        end_line: u64,
        encoding: String,
        parser_version: String,
    },
    TextQuote {
        exact: String,
        prefix: Option<String>,
        suffix: Option<String>,
    },
    JsonPointer {
        pointer: String,
        parser: Option<String>,
    },
    /// A cell of a named table. `extraction_version` names the reader that
    /// produced the table; the core resolves only its own declared delimited
    /// readers, `inv.table.csv.v1` and `inv.table.tsv.v1`, and never guesses a
    /// delimiter. `row_index` is zero-based over data rows after the header row;
    /// `row_identity` is the exact value of `key_column` in the selected row.
    TableCell {
        table: String,
        row_identity: Option<String>,
        row_index: Option<u64>,
        column: String,
        extraction_version: String,
        /// Header of the column that holds `row_identity`. Without it a
        /// `row_identity` cannot be checked and the selector stays `unavailable`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key_column: Option<String>,
    },
    TimeWindow {
        start: DecimalString,
        end: DecimalString,
        unit: String,
        coordinate_origin: String,
        channel: String,
    },
    CodeSpan {
        repository: String,
        commit: String,
        blob_digest: Digest,
        path: String,
        start_line: u64,
        end_line: u64,
    },
    ExternalSelector {
        namespace: String,
        schema_uri: String,
        schema_version: String,
        #[schemars(with = "serde_json::Value")]
        value: serde_json::Value,
        validator: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SelectorValidation {
    Unverified,
    Verified,
    Ambiguous,
    NotFound,
    Unavailable,
}

/// Accepted, persisted selector. Validation is computed by a trusted core
/// reader and must never be copied from an ingest/observation request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvidenceSelector {
    pub schema_version: SelectorVersion,
    pub artifact_digest: Digest,
    pub selector: SelectorKind,
    pub validation: SelectorValidation,
}

/// Request form deliberately lacks a validation field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SelectorRequest {
    pub schema_version: SelectorVersion,
    pub artifact_digest: Digest,
    pub selector: SelectorKind,
}

impl SelectorRequest {
    /// Engine-only conversion after selector verification has actually run.
    pub(crate) fn into_accepted(self, validation: SelectorValidation) -> EvidenceSelector {
        EvidenceSelector {
            schema_version: self.schema_version,
            artifact_digest: self.artifact_digest,
            selector: self.selector,
            validation,
        }
    }
}

impl SelectorKind {
    /// Structural checks that do not require opening artifact bytes.
    pub fn validate_shape(&self) -> Result<(), SelectorBlocker> {
        match self {
            Self::ByteRange { start, end } if start >= end => {
                Err(SelectorBlocker::EmptyOrReversedRange)
            }
            Self::TextLines {
                start_line,
                end_line,
                ..
            } if *start_line == 0 || start_line > end_line => {
                Err(SelectorBlocker::InvalidLineRange)
            }
            Self::TextQuote { exact, .. } if exact.is_empty() => Err(SelectorBlocker::EmptyQuote),
            Self::JsonPointer { pointer, .. }
                if !pointer.is_empty() && !pointer.starts_with('/') =>
            {
                Err(SelectorBlocker::InvalidJsonPointer)
            }
            Self::TableCell {
                row_identity,
                row_index,
                ..
            } if row_identity.is_none() && row_index.is_none() => {
                Err(SelectorBlocker::TableRowRequired)
            }
            Self::TableCell {
                table,
                column,
                extraction_version,
                key_column,
                row_identity,
                ..
            } if blank(table)
                || blank(column)
                || blank(extraction_version)
                || key_column.as_deref().is_some_and(blank)
                || row_identity.as_deref().is_some_and(str::is_empty) =>
            {
                Err(SelectorBlocker::DescriptorIncomplete)
            }
            Self::TimeWindow { start, end, .. } if start.numeric_cmp(end) != Ordering::Less => {
                Err(SelectorBlocker::InvalidTimeWindow)
            }
            Self::TimeWindow {
                unit,
                coordinate_origin,
                channel,
                ..
            } if blank(unit) || blank(coordinate_origin) || blank(channel) => {
                Err(SelectorBlocker::DescriptorIncomplete)
            }
            Self::CodeSpan {
                start_line,
                end_line,
                ..
            } if *start_line == 0 || start_line > end_line => {
                Err(SelectorBlocker::InvalidLineRange)
            }
            Self::CodeSpan {
                repository,
                commit,
                path,
                ..
            } if blank(repository) || blank(commit) || blank(path) => {
                Err(SelectorBlocker::DescriptorIncomplete)
            }
            Self::ExternalSelector {
                namespace,
                schema_uri,
                schema_version,
                validator,
                ..
            } if blank(namespace)
                || blank(schema_uri)
                || blank(schema_version)
                || validator.as_deref().is_some_and(blank) =>
            {
                Err(SelectorBlocker::DescriptorIncomplete)
            }
            _ => Ok(()),
        }
    }

    /// The wire name of the selector type, as in `{"type": ...}`.
    pub const fn type_name(&self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::ByteRange { .. } => "byte_range",
            Self::TextLines { .. } => "text_lines",
            Self::TextQuote { .. } => "text_quote",
            Self::JsonPointer { .. } => "json_pointer",
            Self::TableCell { .. } => "table_cell",
            Self::TimeWindow { .. } => "time_window",
            Self::CodeSpan { .. } => "code_span",
            Self::ExternalSelector { .. } => "external_selector",
        }
    }
}

/// The core's comma-separated table reader: RFC 4180 fields, a header row,
/// CRLF or LF row ends, every row as wide as the header.
pub const TABLE_CSV_READER: &str = "inv.table.csv.v1";
/// The core's tab-separated table reader: IANA `text/tab-separated-values`
/// fields with no quoting, a header row, every row as wide as the header.
pub const TABLE_TSV_READER: &str = "inv.table.tsv.v1";

fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorBlocker {
    EmptyOrReversedRange,
    InvalidLineRange,
    EmptyQuote,
    InvalidJsonPointer,
    TableRowRequired,
    InvalidTimeWindow,
    DescriptorIncomplete,
}

impl SelectorBlocker {
    pub const fn code(self) -> &'static str {
        match self {
            Self::EmptyOrReversedRange => "SELECTOR_RANGE_INVALID",
            Self::InvalidLineRange => "SELECTOR_LINE_RANGE_INVALID",
            Self::EmptyQuote => "SELECTOR_QUOTE_EMPTY",
            Self::InvalidJsonPointer => "SELECTOR_JSON_POINTER_INVALID",
            Self::TableRowRequired => "SELECTOR_TABLE_ROW_REQUIRED",
            Self::InvalidTimeWindow => "SELECTOR_TIME_WINDOW_INVALID",
            Self::DescriptorIncomplete => "SELECTOR_DESCRIPTOR_INCOMPLETE",
        }
    }

    /// What the selector needs, after the code (bn-29t7).
    pub const fn explanation(self) -> &'static str {
        match self {
            Self::EmptyOrReversedRange => "A byte_range needs start below end.",
            Self::InvalidLineRange => "Lines count from 1, and start_line may not exceed end_line.",
            Self::EmptyQuote => "A text_quote selector needs a nonempty exact passage.",
            Self::InvalidJsonPointer => {
                "A json_pointer is empty (the whole document) or starts with \"/\"."
            }
            Self::TableRowRequired => "A table_cell needs row_identity or row_index.",
            Self::InvalidTimeWindow => "A time_window needs start below end.",
            Self::DescriptorIncomplete => {
                "Every descriptor field of this selector type must be nonblank: see $defs/SelectorKind in the operation's schema."
            }
        }
    }

    /// The refusal message: the code, then what the selector needs.
    pub fn message(self) -> String {
        format!("{} {}", self.code(), self.explanation())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AcquisitionChannel {
    LocalFile,
    Producer,
    ExternalReference,
    Manual,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceAcquisition {
    pub channel: AcquisitionChannel,
    pub acquired_at: Option<SourceTime>,
    pub method: Option<String>,
    pub context: Option<String>,
    pub environment: Option<String>,
}

/// Ingest-produced body; attribution/provenance header is attached by the engine.
/// This retains source claims and limits, never a caller assertion of "verified".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceBody {
    pub producer: Option<String>,
    pub publisher: Option<String>,
    pub identity: Option<String>,
    pub acquisition: SourceAcquisition,
    pub access: SourceAccess,
    pub verification_limits: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, serde_json::Value>,
    /// Producer-supplied identity of the logical acquisition this Source records.
    /// Absent when the producer supplied none: each such ingest is its own acquisition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acquisition_key: Option<AcquisitionKey>,
    /// Digest of the manifest description that produced this revision. A new
    /// description of a known acquisition revises the Source; it is not a new trial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_digest: Option<Digest>,
    /// `withdrawn` while an entire withdrawal is in effect (`source.withdraw`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::source_ops::EvidentiaryStatus>,
    /// Append-only attributed withdrawals. Withdrawal is not erasure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub withdrawals: Vec<crate::source_ops::Withdrawal>,
    /// Append-only attributed judgments recorded by `source.assess`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_assessment: Option<crate::source_ops::SourceAssessmentLog>,
}

/// Producer namespace plus stable external ID identify one logical acquisition
/// attempt; `item` names one retained input within it. These are producer claims,
/// not verified identity, and they never merge distinct keys that share bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AcquisitionKey {
    pub namespace: String,
    pub external_id: String,
    pub item: String,
}

impl AcquisitionKey {
    /// Whether this key belongs to the same producer attempt, whatever the item.
    pub fn same_attempt(&self, namespace: &str, external_id: &str) -> bool {
        self.namespace == namespace && self.external_id == external_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceAccess {
    Public,
    LocalOnly,
    Restricted,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactAvailability {
    Retained,
    External,
    Partial,
    Missing,
    IntentionallyRemoved,
}

/// Integrity describes bytes; availability describes whether/how bytes can be
/// retrieved. This is computed during ingest or later verification, not input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactIntegrity {
    NotChecked,
    Verified,
    Mismatch,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactSensitivity {
    Public,
    Internal,
    Restricted,
}

/// One direct input of the transformation that produced a derivative. A
/// derivative with several inputs (an aggregation, a plot of two runs) lists one
/// entry per input with the same transformation and version. A chain of steps
/// is a derivative of a derivative: each step is its own Artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArtifactTransform {
    pub input: RevisionRef,
    #[schemars(length(min = 1, max = 256))]
    pub transformation: String,
    #[schemars(length(min = 1, max = 128))]
    pub version: String,
    /// Recorded digest of the input bytes the transformation read. Resolved by
    /// the core from the input record; absent on early text derivatives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_digest: Option<Digest>,
}

/// What an Artifact retains. Originals are the bytes of an acquisition; a
/// derivative is the output of a transformation of other Artifacts and never
/// a new acquisition; a manifest retains the import request itself.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactRole {
    Original,
    Derivative,
    Manifest,
}

impl ArtifactRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Derivative => "derivative",
            Self::Manifest => "manifest",
        }
    }
}

/// Ingest-produced accepted body, not a standalone ArtifactCreate payload.
/// Digest, size and integrity are derived from the captured bytes or explicit
/// external-reference state by ingest; callers cannot claim them as verified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArtifactBody {
    pub digest: Option<Digest>,
    pub size_bytes: Option<u64>,
    pub format: Option<String>,
    pub source: RevisionRef,
    pub transforms: Vec<ArtifactTransform>,
    pub availability: ArtifactAvailability,
    pub integrity: ArtifactIntegrity,
    pub sensitivity: ArtifactSensitivity,
    /// `withdrawn` while an entire withdrawal is in effect (`artifact.withdraw`).
    /// Withdrawal never changes `availability`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::source_ops::EvidentiaryStatus>,
    /// Append-only attributed withdrawals. Withdrawal is not erasure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub withdrawals: Vec<crate::source_ops::Withdrawal>,
    /// Explicit role. Records written before roles were recorded omit it; see
    /// [`ArtifactBody::role`] for how their role is read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<ArtifactRole>,
    /// How a derivative was produced, beyond its inputs in `transforms`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derivation: Option<crate::derivation::DerivationRecord>,
    /// Locator and verification log of a reference-only Artifact: its bytes
    /// are held elsewhere (`availability: external`) or were retained only
    /// after supplied bytes matched. See [`crate::external_ref`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external: Option<crate::external_ref::ExternalReference>,
    /// The attributed withdrawal of this reference's availability
    /// (`artifact.expire`), present once `availability` is
    /// `intentionally_removed` that way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub availability_change: Option<crate::retention_ops::AvailabilityChange>,
}

impl ArtifactBody {
    /// The keys of the typed body. A stored Artifact may also carry keys that
    /// other operations keep beside it (lifecycle, rationale, withdrawal
    /// reason); they are not part of it.
    pub const FIELDS: &'static [&'static str] = &[
        "digest",
        "size_bytes",
        "format",
        "source",
        "transforms",
        "availability",
        "integrity",
        "sensitivity",
        "status",
        "withdrawals",
        "role",
        "derivation",
        "external",
        "availability_change",
    ];

    /// The typed body of a stored Artifact, read from [`Self::FIELDS`] only,
    /// so a key another operation keeps beside it never makes the Artifact
    /// unreadable (bn-397s, as [`ObservationBody::from_stored`]). A `status`
    /// that is not an evidentiary status (`withdrawn`) is a lifecycle word
    /// kept beside the body, as the earlier metadata list treated it, and is
    /// read as no status. For read paths.
    pub fn from_stored(body: &serde_json::Value) -> Result<Self, serde_json::Error> {
        let typed: serde_json::Map<String, serde_json::Value> = body
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| Self::FIELDS.contains(&key.as_str()))
            .filter(|(key, value)| {
                key.as_str() != "status"
                    || value.is_null()
                    || serde_json::from_value::<crate::source_ops::EvidentiaryStatus>(
                        (*value).clone(),
                    )
                    .is_ok()
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        serde_json::from_value(serde_json::Value::Object(typed))
    }

    /// The recorded role, or for records without one: a derivative when it
    /// has transformation inputs, otherwise an original. Such records cannot
    /// mark a manifest; the ingest journal names those (`manifest` client ref).
    pub fn role(&self) -> ArtifactRole {
        self.role.unwrap_or(if self.transforms.is_empty() {
            ArtifactRole::Original
        } else {
            ArtifactRole::Derivative
        })
    }

    /// What this Artifact is, for a reader (bn-2elb): the original acquired
    /// bytes, the retained import request, or a derivative named by each
    /// transformation and the input it read, with "the same bytes" when the
    /// output digest equals that input's (a UTF-8 text derivative of a text
    /// file keeps its bytes, so one source lists two files with one digest).
    /// `input` writes an input reference, or `None` when the reader may not
    /// see it. Its role word is [`ArtifactRole::as_str`].
    pub fn role_detail(&self, input: impl Fn(RevisionRef) -> Option<String>) -> String {
        match self.role() {
            ArtifactRole::Original => "the acquired bytes".to_owned(),
            ArtifactRole::Manifest => "the retained import request".to_owned(),
            ArtifactRole::Derivative => {
                let steps: Vec<String> = self
                    .transforms
                    .iter()
                    .map(|transform| {
                        let mut step = match input(transform.input) {
                            Some(name) => format!("{} of {name}", transform.transformation),
                            None => format!("{} of another artifact", transform.transformation),
                        };
                        if self.digest.is_some() && transform.input_digest == self.digest {
                            step.push_str(", the same bytes");
                        }
                        step
                    })
                    .collect();
                if steps.is_empty() {
                    "a transformation of other artifacts".to_owned()
                } else {
                    steps.join("; ")
                }
            }
        }
    }

    pub fn validate_shape(&self) -> Result<(), ArtifactBlocker> {
        let derivative = self.role() == ArtifactRole::Derivative;
        if derivative == self.transforms.is_empty() {
            return Err(ArtifactBlocker::RoleDisagreesWithTransforms);
        }
        if !derivative && self.derivation.is_some() {
            return Err(ArtifactBlocker::RoleDisagreesWithTransforms);
        }
        match self.availability {
            ArtifactAvailability::Retained
                if self.digest.is_none() || self.size_bytes.is_none() =>
            {
                Err(ArtifactBlocker::RetainedBytesNeedDigestAndSize)
            }
            ArtifactAvailability::Retained
            | ArtifactAvailability::External
            | ArtifactAvailability::Partial
            | ArtifactAvailability::Missing
            | ArtifactAvailability::IntentionallyRemoved => Ok(()),
        }
    }

    pub fn validate_references(&self) -> Result<(), ArtifactBlocker> {
        if self.source.id.expect_kind(Kind::Source).is_err() {
            return Err(ArtifactBlocker::SourceReferenceWrongKind);
        }
        if self
            .transforms
            .iter()
            .any(|transform| transform.input.id.expect_kind(Kind::Artifact).is_err())
        {
            return Err(ArtifactBlocker::TransformReferenceWrongKind);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactBlocker {
    RetainedBytesNeedDigestAndSize,
    SourceReferenceWrongKind,
    TransformReferenceWrongKind,
    RoleDisagreesWithTransforms,
}

impl ArtifactBlocker {
    pub const fn code(self) -> &'static str {
        match self {
            Self::RetainedBytesNeedDigestAndSize => "ARTIFACT_RETAINED_BYTES_INCOMPLETE",
            Self::SourceReferenceWrongKind => "ARTIFACT_SOURCE_WRONG_KIND",
            Self::TransformReferenceWrongKind => "ARTIFACT_TRANSFORM_WRONG_KIND",
            Self::RoleDisagreesWithTransforms => "ARTIFACT_ROLE_TRANSFORMS_MISMATCH",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementValidity {
    Unknown,
    Valid,
    Invalid,
    Partial,
}

/// Why an Observation's validity was set without the author's judgement
/// (bn-h5r7, ADR 0027). `quoted`: the author gave no validity and the
/// Observation quotes its source exactly (a verified quote or line range),
/// so it records `valid`. The author can still record `unknown`, `invalid`
/// or `partial`, which clears the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ValidityDefault {
    Quoted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    Observational,
    Interventional,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ObservationValue {
    Text {
        statement: String,
    },
    Measurement {
        value: DecimalString,
        unit: String,
    },
    Binary {
        digest: Digest,
        description: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextQuoteRequest {
    #[schemars(length(min = 1))]
    pub exact: String,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextQuoteState {
    Unverified,
    Verified,
    Ambiguous,
    NotFound,
    Unavailable,
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextQuote {
    pub exact: Option<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub state: TextQuoteState,
}

/// One more quoted passage of the basis's artifact (ADR 0034): its own
/// positional selector and exact quote, verified like the first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoreQuoteRequest {
    pub selector: Box<SelectorRequest>,
    pub text_quote: TextQuoteRequest,
}

/// One more accepted quoted passage of the basis's artifact (ADR 0034).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoreQuote {
    pub selector: Box<EvidenceSelector>,
    pub text_quote: TextQuote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ObservationBasisRequest {
    Source {
        /// Distinguishes acquisitions even when their artifact bytes deduplicate.
        artifact_ref: Reference,
        selector: Box<SelectorRequest>,
        text_quote: Option<TextQuoteRequest>,
        /// Further passages of the same artifact, in the order given, each
        /// with its own positional selector and exact quote (ADR 0034): a
        /// comparison whose two values sit on separate lines stays one
        /// observation. Omitted when there are none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        more_quotes: Vec<MoreQuoteRequest>,
    },
    /// Explicitly attributed assertion, not a source-backed observation.
    Assertion {
        assertion: String,
        context: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ObservationBasis {
    Source {
        /// Exact source acquisition revision, resolved from the command reference.
        artifact_ref: RevisionRef,
        selector: Box<EvidenceSelector>,
        text_quote: TextQuote,
        /// Further verified passages of the same artifact, in order (ADR
        /// 0034). Read every passage through [`ObservationBasis::quotes`].
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        more_quotes: Vec<MoreQuote>,
    },
    Assertion {
        assertion: String,
        context: Option<String>,
    },
}

impl ObservationBasis {
    /// Every quoted passage of a source basis, the first selector and quote
    /// then each of `more_quotes` in order (ADR 0034); empty for an
    /// assertion. Readers use this, never the first selector alone, so no
    /// passage is dropped.
    pub fn quotes(&self) -> Vec<(&EvidenceSelector, &TextQuote)> {
        match self {
            Self::Source {
                selector,
                text_quote,
                more_quotes,
                ..
            } => std::iter::once((selector.as_ref(), text_quote))
                .chain(
                    more_quotes
                        .iter()
                        .map(|more| (more.selector.as_ref(), &more.text_quote)),
                )
                .collect(),
            Self::Assertion { .. } => Vec::new(),
        }
    }

    /// Whether every passage's quote is verified in the source bytes.
    pub fn quotes_verified(&self) -> bool {
        let quotes = self.quotes();
        !quotes.is_empty()
            && quotes
                .iter()
                .all(|(_, quote)| quote.state == TextQuoteState::Verified)
    }
}

impl ObservationBasisRequest {
    /// Every requested passage of a source basis, first then `more_quotes`
    /// in order (ADR 0034); empty for an assertion.
    pub fn quotes(&self) -> Vec<(&SelectorRequest, Option<&TextQuoteRequest>)> {
        match self {
            Self::Source {
                selector,
                text_quote,
                more_quotes,
                ..
            } => std::iter::once((selector.as_ref(), text_quote.as_ref()))
                .chain(
                    more_quotes
                        .iter()
                        .map(|more| (more.selector.as_ref(), Some(&more.text_quote))),
                )
                .collect(),
            Self::Assertion { .. } => Vec::new(),
        }
    }
}

/// Why `more_quotes` entry `index` is refused, before any byte is read
/// (ADR 0034): each entry is a positional selector of the first selector's
/// type (text_lines or byte_range) on the same artifact digest with a
/// nonblank quote, on a text value, and no two passages overlap.
pub fn more_quotes_blocker(
    value: &ObservationValue,
    basis: &ObservationBasisRequest,
) -> Option<(Option<usize>, ObservationBlocker)> {
    let ObservationBasisRequest::Source {
        selector,
        more_quotes,
        ..
    } = basis
    else {
        return None;
    };
    if more_quotes.is_empty() {
        return None;
    }
    if !matches!(value, ObservationValue::Text { .. }) {
        return Some((None, ObservationBlocker::NonTextQuoteNotApplicable));
    }
    let span = |kind: &SelectorKind| match kind {
        SelectorKind::TextLines {
            start_line,
            end_line,
            ..
        } => Some(("text_lines", *start_line, *end_line + 1)),
        SelectorKind::ByteRange { start, end } => Some(("byte_range", *start, *end)),
        _ => None,
    };
    let Some(first) = span(&selector.selector) else {
        return Some((None, ObservationBlocker::MoreQuotesNeedRanges));
    };
    let mut spans = vec![first];
    for (index, more) in more_quotes.iter().enumerate() {
        let at = Some(index);
        if more.selector.selector.validate_shape().is_err() {
            return Some((at, ObservationBlocker::SelectorInvalid));
        }
        if more.text_quote.exact.trim().is_empty() {
            return Some((at, ObservationBlocker::QuoteRequired));
        }
        if more.selector.artifact_digest != selector.artifact_digest {
            return Some((at, ObservationBlocker::ArtifactDigestMismatch));
        }
        match span(&more.selector.selector) {
            Some(span) if span.0 == first.0 => {
                if spans
                    .iter()
                    .any(|other| span.1 < other.2 && other.1 < span.2)
                {
                    return Some((at, ObservationBlocker::QuotesOverlap));
                }
                spans.push(span);
            }
            _ => return Some((at, ObservationBlocker::MoreQuotesNeedRanges)),
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ObservationAdd {
    pub value: ObservationValue,
    pub basis: ObservationBasisRequest,
    pub extraction_method: Option<String>,
    pub validity: MeasurementValidity,
    pub quality: Vec<String>,
    pub limitations: Vec<String>,
    pub evidence_kind: Option<EvidenceKind>,
    pub variables_changed: Vec<String>,
    pub observed_at: Option<SourceTime>,
    /// Optional typed measurement fields; see `measurement_fields`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measurement: Option<crate::measurement_fields::MeasurementFields>,
    /// Asks for `validity: valid` when the quote is verified; see
    /// [`ValidityDefault`]. Absent: the author's `validity` stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validity_default: Option<ValidityDefault>,
}

/// Persisted observation domain fields. `basis` stores the core-computed
/// selector/quote state; author attribution is supplied by RecordHeader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ObservationBody {
    pub value: ObservationValue,
    pub basis: ObservationBasis,
    pub extraction_method: Option<String>,
    pub validity: MeasurementValidity,
    pub quality: Vec<String>,
    pub limitations: Vec<String>,
    pub evidence_kind: Option<EvidenceKind>,
    pub variables_changed: Vec<String>,
    pub observed_at: Option<SourceTime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measurement: Option<crate::measurement_fields::MeasurementFields>,
    /// Present when `validity` is a default, not the author's judgement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validity_default: Option<ValidityDefault>,
}

impl ObservationBody {
    /// The keys of the typed body. A stored Observation also carries keys
    /// that other operations keep beside it (lifecycle, corrections, measurement
    /// assessments, `claim_origin`, guardrails); they are not part of it.
    pub const FIELDS: &'static [&'static str] = &[
        "value",
        "basis",
        "extraction_method",
        "validity",
        "quality",
        "limitations",
        "evidence_kind",
        "variables_changed",
        "observed_at",
        "measurement",
        "validity_default",
    ];

    /// The typed body of a stored Observation, read from [`Self::FIELDS`]
    /// only, so a key another operation keeps beside it never makes the
    /// Observation unreadable. For read paths; write paths that must reject
    /// unknown keys strip their own list of known metadata instead.
    pub fn from_stored(body: &serde_json::Value) -> Result<Self, serde_json::Error> {
        let typed: serde_json::Map<String, serde_json::Value> = body
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| Self::FIELDS.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        serde_json::from_value(serde_json::Value::Object(typed))
    }
}

impl ObservationAdd {
    /// Validate invariants that depend only on the typed request. Byte checks
    /// and quote verification are performed by trusted readers after this.
    pub fn validate_shape(&self) -> Result<(), ObservationBlocker> {
        if let Some((_, blocker)) = more_quotes_blocker(&self.value, &self.basis) {
            return Err(blocker);
        }
        match (&self.value, &self.basis) {
            (
                ObservationValue::Text { .. },
                ObservationBasisRequest::Source {
                    artifact_ref,
                    selector,
                    text_quote: Some(quote),
                    ..
                },
            ) => {
                validate_artifact_reference(artifact_ref)?;
                selector
                    .selector
                    .validate_shape()
                    .map_err(|_| ObservationBlocker::SelectorInvalid)?;
                if quote.exact.trim().is_empty() {
                    return Err(ObservationBlocker::QuoteRequired);
                }
                if matches!(selector.selector, SelectorKind::TextQuote { .. }) {
                    return Err(ObservationBlocker::PositionalSelectorRequired);
                }
                self.validate_value_and_intervention()
            }
            (
                ObservationValue::Text { .. },
                ObservationBasisRequest::Source {
                    text_quote: None, ..
                },
            ) => Err(ObservationBlocker::TextNeedsQuote),
            (
                _,
                ObservationBasisRequest::Source {
                    artifact_ref,
                    selector,
                    ..
                },
            ) => {
                validate_artifact_reference(artifact_ref)?;
                selector
                    .selector
                    .validate_shape()
                    .map_err(|_| ObservationBlocker::SelectorInvalid)?;
                self.validate_value_and_intervention()
            }
            (_, ObservationBasisRequest::Assertion { assertion, .. })
                if assertion.trim().is_empty() =>
            {
                Err(ObservationBlocker::AssertionNeedsLabel)
            }
            _ => self.validate_value_and_intervention(),
        }
    }

    fn validate_value_and_intervention(&self) -> Result<(), ObservationBlocker> {
        if matches!(&self.value, ObservationValue::Text { statement } if statement.trim().is_empty())
        {
            return Err(ObservationBlocker::ObservationValueRequired);
        }
        if matches!(&self.value, ObservationValue::Measurement { unit, .. } if unit.trim().is_empty())
        {
            return Err(ObservationBlocker::MeasurementUnitRequired);
        }
        if self.evidence_kind == Some(EvidenceKind::Interventional)
            && self.variables_changed.is_empty()
        {
            return Err(ObservationBlocker::InterventionNeedsChangedVariable);
        }
        if matches!(
            (&self.value, &self.basis),
            (
                ObservationValue::Measurement { .. } | ObservationValue::Binary { .. },
                ObservationBasisRequest::Source {
                    text_quote: Some(_),
                    ..
                }
            )
        ) {
            return Err(ObservationBlocker::NonTextQuoteNotApplicable);
        }
        Ok(())
    }

    /// Build the accepted body after the trusted store reader has checked the
    /// exact bytes. Never derive status arguments from caller-supplied claims.
    pub fn into_body(
        self,
        resolved_artifact_ref: Option<RevisionRef>,
        resolved_artifact_digest: Option<Digest>,
        selector_validation: Option<SelectorValidation>,
        quote_validation: Option<SelectorValidation>,
        more_validations: &[(SelectorValidation, Option<SelectorValidation>)],
    ) -> Result<ObservationBody, ObservationBlocker> {
        self.validate_shape()?;
        let basis = match self.basis {
            ObservationBasisRequest::Assertion { assertion, context } => {
                if resolved_artifact_ref.is_some() || resolved_artifact_digest.is_some() {
                    return Err(ObservationBlocker::UnexpectedArtifactReference);
                }
                ObservationBasis::Assertion { assertion, context }
            }
            ObservationBasisRequest::Source {
                artifact_ref,
                selector,
                text_quote,
                more_quotes,
            } => {
                let resolved_artifact_ref =
                    resolved_artifact_ref.ok_or(ObservationBlocker::ArtifactReferenceUnresolved)?;
                if let Reference::Existing(expected) = artifact_ref
                    && expected != resolved_artifact_ref
                {
                    return Err(ObservationBlocker::ArtifactReferenceMismatch);
                }
                if resolved_artifact_ref
                    .id
                    .expect_kind(Kind::Artifact)
                    .is_err()
                {
                    return Err(ObservationBlocker::ArtifactReferenceWrongKind);
                }
                if resolved_artifact_digest.as_ref() != Some(&selector.artifact_digest) {
                    return Err(ObservationBlocker::ArtifactDigestMismatch);
                }
                let validation =
                    selector_validation.ok_or(ObservationBlocker::SelectorValidationRequired)?;
                let selector = (*selector).into_accepted(validation);
                let text_quote = match text_quote {
                    Some(quote) => {
                        let state =
                            quote_validation.ok_or(ObservationBlocker::QuoteValidationRequired)?;
                        if state == SelectorValidation::NotFound {
                            return Err(ObservationBlocker::QuoteNotFound);
                        }
                        TextQuote {
                            exact: Some(quote.exact),
                            prefix: quote.prefix,
                            suffix: quote.suffix,
                            state: state.into(),
                        }
                    }
                    None => TextQuote {
                        exact: None,
                        prefix: None,
                        suffix: None,
                        state: TextQuoteState::NotApplicable,
                    },
                };
                if more_validations.len() != more_quotes.len() {
                    return Err(ObservationBlocker::SelectorValidationRequired);
                }
                let mut accepted = Vec::with_capacity(more_quotes.len());
                for (more, (selector_state, quote_state)) in
                    more_quotes.into_iter().zip(more_validations)
                {
                    let state = quote_state.ok_or(ObservationBlocker::QuoteValidationRequired)?;
                    if state == SelectorValidation::NotFound {
                        return Err(ObservationBlocker::QuoteNotFound);
                    }
                    accepted.push(MoreQuote {
                        selector: Box::new((*more.selector).into_accepted(*selector_state)),
                        text_quote: TextQuote {
                            exact: Some(more.text_quote.exact),
                            prefix: more.text_quote.prefix,
                            suffix: more.text_quote.suffix,
                            state: state.into(),
                        },
                    });
                }
                ObservationBasis::Source {
                    artifact_ref: resolved_artifact_ref,
                    selector: Box::new(selector),
                    text_quote,
                    more_quotes: accepted,
                }
            }
        };
        // A default stands only on a verified quote; otherwise the
        // validity is unknown, as when the author gives none.
        let (validity, validity_default) = match self.validity_default {
            Some(default) if basis_quote_verified(&basis) => {
                (MeasurementValidity::Valid, Some(default))
            }
            Some(_) => (MeasurementValidity::Unknown, None),
            None => (self.validity, None),
        };
        Ok(ObservationBody {
            value: self.value,
            basis,
            extraction_method: self.extraction_method,
            validity,
            quality: self.quality,
            limitations: self.limitations,
            evidence_kind: self.evidence_kind,
            variables_changed: self.variables_changed,
            observed_at: self.observed_at,
            measurement: self.measurement,
            validity_default,
        })
    }
}

/// The basis quotes its source exactly: every passage's quote is verified
/// (ADR 0034: a default needs them all).
fn basis_quote_verified(basis: &ObservationBasis) -> bool {
    basis.quotes_verified()
}

fn validate_artifact_reference(reference: &Reference) -> Result<(), ObservationBlocker> {
    if let Reference::Existing(reference) = reference
        && reference.id.expect_kind(Kind::Artifact).is_err()
    {
        return Err(ObservationBlocker::ArtifactReferenceWrongKind);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObservationBlocker {
    TextNeedsQuote,
    NonTextQuoteNotApplicable,
    AssertionNeedsLabel,
    ObservationValueRequired,
    MeasurementUnitRequired,
    InterventionNeedsChangedVariable,
    SelectorInvalid,
    QuoteRequired,
    SelectorValidationRequired,
    QuoteValidationRequired,
    QuoteNotFound,
    PositionalSelectorRequired,
    ArtifactReferenceUnresolved,
    ArtifactReferenceMismatch,
    ArtifactReferenceWrongKind,
    ArtifactDigestMismatch,
    UnexpectedArtifactReference,
    /// Two passages of one observation overlap (ADR 0034).
    QuotesOverlap,
    /// `more_quotes` needs ranges it can compare: text_lines or byte_range,
    /// of the first selector's type.
    MoreQuotesNeedRanges,
}

impl ObservationBlocker {
    pub const fn code(self) -> &'static str {
        match self {
            Self::TextNeedsQuote => "OBSERVATION_TEXT_QUOTE_REQUIRED",
            Self::NonTextQuoteNotApplicable => "OBSERVATION_TEXT_QUOTE_NOT_APPLICABLE",
            Self::AssertionNeedsLabel => "OBSERVATION_ASSERTION_LABEL_REQUIRED",
            Self::ObservationValueRequired => "OBSERVATION_VALUE_REQUIRED",
            Self::MeasurementUnitRequired => "OBSERVATION_MEASUREMENT_UNIT_REQUIRED",
            Self::InterventionNeedsChangedVariable => "OBSERVATION_INTERVENTION_VARIABLE_REQUIRED",
            Self::SelectorInvalid => "OBSERVATION_SELECTOR_INVALID",
            Self::QuoteRequired => "OBSERVATION_TEXT_QUOTE_REQUIRED",
            Self::SelectorValidationRequired => "OBSERVATION_SELECTOR_VALIDATION_REQUIRED",
            Self::QuoteValidationRequired => "OBSERVATION_QUOTE_VALIDATION_REQUIRED",
            Self::QuoteNotFound => "OBSERVATION_TEXT_QUOTE_NOT_FOUND",
            Self::PositionalSelectorRequired => "OBSERVATION_POSITIONAL_SELECTOR_REQUIRED",
            Self::ArtifactReferenceUnresolved => "OBSERVATION_ARTIFACT_REFERENCE_UNRESOLVED",
            Self::ArtifactReferenceMismatch => "OBSERVATION_ARTIFACT_REFERENCE_MISMATCH",
            Self::ArtifactReferenceWrongKind => "OBSERVATION_ARTIFACT_REFERENCE_WRONG_KIND",
            Self::ArtifactDigestMismatch => "OBSERVATION_ARTIFACT_DIGEST_MISMATCH",
            Self::UnexpectedArtifactReference => "OBSERVATION_ARTIFACT_REFERENCE_UNEXPECTED",
            Self::QuotesOverlap => "OBSERVATION_QUOTES_OVERLAP",
            Self::MoreQuotesNeedRanges => "OBSERVATION_MORE_QUOTES_RANGE_REQUIRED",
        }
    }

    /// What the payload needs, after the code (bn-29t7). Empty only for
    /// `QuoteNotFound`, which the CLI explains from the source text.
    pub const fn explanation(self) -> &'static str {
        match self {
            Self::TextNeedsQuote | Self::QuoteRequired => {
                "A text observation from a source needs basis.text_quote with the exact passage copied from the source."
            }
            Self::NonTextQuoteNotApplicable => {
                "Only a text value takes basis.text_quote; remove it for a measurement or binary value."
            }
            Self::AssertionNeedsLabel => {
                "basis.assertion must say who or what asserts the observation (nonblank text)."
            }
            Self::ObservationValueRequired => "value.statement must be nonblank text.",
            Self::MeasurementUnitRequired => {
                "A measurement value needs a nonblank value.unit, such as \"ms\"."
            }
            Self::InterventionNeedsChangedVariable => {
                "An interventional observation (evidence_kind \"interventional\") must name each variable the intervention changed in variables_changed, a nonempty array of strings; or use another evidence_kind."
            }
            Self::SelectorInvalid => {
                "basis.selector.selector has an invalid shape: see $defs/SelectorKind in `investigation schema observation.add --full`."
            }
            Self::SelectorValidationRequired | Self::QuoteValidationRequired => {
                "The selector could not be checked against the artifact bytes; cite a retained artifact."
            }
            Self::QuoteNotFound => "",
            Self::PositionalSelectorRequired => {
                "basis.selector must locate the passage by position (text_lines, byte_range or another positional type); the quote goes in basis.text_quote."
            }
            Self::ArtifactReferenceUnresolved => {
                "basis.artifact_ref names no artifact in this case."
            }
            Self::ArtifactReferenceMismatch => {
                "basis.artifact_ref is not the current revision of the cited artifact."
            }
            Self::ArtifactReferenceWrongKind => {
                "basis.artifact_ref must name an Artifact (art_ ID)."
            }
            Self::ArtifactDigestMismatch => {
                "basis.selector.artifact_digest must equal the cited artifact's digest."
            }
            Self::UnexpectedArtifactReference => {
                "An assertion basis cites no artifact; use a source basis to cite one."
            }
            Self::QuotesOverlap => {
                "Two quoted passages overlap. Give each line or range once: merge overlapping ranges into one, or split them so they do not share a line."
            }
            Self::MoreQuotesNeedRanges => {
                "basis.more_quotes takes ranges of the first selector's type, text_lines or byte_range, so they can be ordered and checked for overlap."
            }
        }
    }

    /// The refusal message: the code, then what the payload needs.
    pub fn message(self) -> String {
        match self.explanation() {
            "" => self.code().to_owned(),
            explanation => format!("{} {explanation}", self.code()),
        }
    }
}

impl From<SelectorValidation> for TextQuoteState {
    fn from(value: SelectorValidation) -> Self {
        match value {
            SelectorValidation::Unverified => Self::Unverified,
            SelectorValidation::Verified => Self::Verified,
            SelectorValidation::Ambiguous => Self::Ambiguous,
            SelectorValidation::NotFound => Self::NotFound,
            SelectorValidation::Unavailable => Self::Unavailable,
        }
    }
}

pub fn require_record_kind(id: Id, expected: Kind) -> Result<Id, KindMismatch> {
    id.expect_kind(expected).map_err(|_| KindMismatch {
        expected,
        actual: id.kind(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindMismatch {
    pub expected: Kind,
    pub actual: Kind,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// bn-397s: a stored Artifact is read from its typed fields only, so a
    /// key another operation keeps beside it never makes it unreadable on a
    /// read path, while the strict decode still refuses it.
    #[test]
    fn a_stored_artifact_reads_from_its_own_fields_only() {
        let schema = serde_json::to_value(schemars::schema_for!(ArtifactBody)).unwrap();
        let mut properties: Vec<&str> = schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        properties.sort_unstable();
        let mut fields = ArtifactBody::FIELDS.to_vec();
        fields.sort_unstable();
        assert_eq!(properties, fields, "FIELDS must list every typed key");

        let typed = serde_json::json!({
            "digest":null,"size_bytes":null,"format":null,
            "source":{"id":"src-000000000001","revision":1},
            "transforms":[],"availability":"retained","integrity":"not_checked",
            "sensitivity":"internal"
        });
        let mut stored = typed.clone();
        for (key, value) in [
            ("status", "active"),
            ("lifecycle", "active"),
            ("rationale", "kept beside the body"),
            ("withdrawal_reason", "none"),
        ] {
            stored[key] = serde_json::json!(value);
        }
        assert!(crate::input::decode::<ArtifactBody>(&stored).is_err());
        assert_eq!(
            ArtifactBody::from_stored(&stored).unwrap(),
            serde_json::from_value::<ArtifactBody>(typed).unwrap()
        );
        // A real evidentiary status is kept.
        stored["status"] = serde_json::json!("withdrawn");
        assert_eq!(
            ArtifactBody::from_stored(&stored).unwrap().status,
            Some(crate::source_ops::EvidentiaryStatus::Withdrawn)
        );
    }
}
