//! Discovery of artifacts named by measurement judgments. These are linked
//! inputs, separate from the observation's selected source passages.

use investigation_core::{
    classification::{AudiencePolicy, Classifier, Field},
    command::RevisionRef,
    evidence::{ArtifactAvailability, ArtifactBody, ArtifactIntegrity},
    freshness::dependency_edges,
    identity::{Id, Kind},
    measurement_ops::{Qualification, judgment_log},
    retention_ops::bytes_withdrawn,
    source_ops::{UseState, evidentiary_use},
    state::{Record, State},
    wire::Digest,
};
use investigation_store::store::{
    evidence_read::{MAX_EXCERPT_BYTES, MAX_SELECTOR_ARTIFACT_BYTES, recorded_text_derivative},
    ingest::TEXT_PARSER_VERSION,
};
use investigation_view::text::id_spans;
use serde::Serialize;

use super::{BytesState, Span};

pub const VERIFICATION_LIMIT: &str =
    "Linked by a recorded measurement judgment. Matching bytes establishes archive identity only.";
pub const VERIFICATION_TRUNCATED: &str =
    "Linked measurement artifact discovery reached a limit; the list may be incomplete.";

const MAX_STEPS: usize = 128;
const MAX_DEPTH: usize = 8;
const MAX_ARCHIVES: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkedArtifact {
    pub artifact: RevisionRef,
    pub source: RevisionRef,
    pub digest: Option<Digest>,
    pub size_bytes: Option<u64>,
    pub recorded_availability: ArtifactAvailability,
    pub recorded_integrity: ArtifactIntegrity,
    pub use_state: UseState,
    pub bytes_state: Option<BytesState>,
    /// Recorded text representation, if any. Never an implied passage.
    pub has_text_basis: bool,
    pub first_range: Option<Span>,
    pub read_limit: Option<&'static str>,
}

impl LinkedArtifact {
    /// An exact, current-revision CLI read. The caller supplies workspace scope
    /// separately. A historical reference must never substitute a newer one.
    pub fn read_args(&self) -> Option<Vec<String>> {
        let Span { start, end } = self.first_range?;
        let digest = self.digest.as_ref()?;
        Some(vec![
            "source".into(),
            "read".into(),
            self.artifact.id.to_string(),
            "--bytes".into(),
            format!("{start}:{end}"),
            "--expect-revision".into(),
            self.artifact.revision.to_string(),
            "--expect-digest".into(),
            digest.to_string(),
            "--format".into(),
            "json".into(),
        ])
    }

    pub fn unavailable(&mut self) {
        self.bytes_state = Some(BytesState::Unavailable);
        self.first_range = None;
        self.read_limit = None;
    }
}

#[derive(Serialize)]
pub struct VerificationArtifact {
    /// Includes the initiating citation and each exact reference on the way
    /// to the observation. Distinct paths stay distinct.
    pub path: Vec<RevisionRef>,
    pub kind: &'static str,
    pub qualification: Qualification,
    pub judged_revision: u64,
    pub judgment_sequence: u64,
    pub limits: Vec<String>,
    #[serde(flatten)]
    pub archive: LinkedArtifact,
}

#[derive(Default)]
pub struct VerificationArchives {
    pub artifacts: Vec<VerificationArtifact>,
    /// A disclosable entry was omitted or a disclosable path was left unexplored.
    pub truncated: bool,
}

impl VerificationArchives {
    pub fn has_content(&self) -> bool {
        self.truncated || !self.artifacts.is_empty()
    }
}

pub struct VerificationContext<'a> {
    pub pinned: &'a State,
    pub today: &'a State,
    pub case: Id,
    pub visible: &'a dyn Fn(&Record) -> bool,
}

impl VerificationContext<'_> {
    fn record(&self, reference: RevisionRef) -> Option<&Record> {
        self.pinned
            .revision(reference)
            .filter(|r| r.header.case_id == self.case && (self.visible)(r))
    }

    pub fn artifact(&self, pin: RevisionRef) -> Option<LinkedArtifact> {
        let artifact = self
            .record(pin)
            .filter(|r| r.header.id.kind() == Kind::Artifact)?;
        let body = ArtifactBody::from_stored(&artifact.body).ok()?;
        let source = self.record(body.source)?;
        let current = self.today.current(pin.id)?;
        let usage = evidentiary_use(self.today, current).state;
        let bytes_state = if usage == UseState::Withdrawn {
            Some(BytesState::Withdrawn)
        } else if bytes_withdrawn(self.pinned, Some(self.today), pin.id)
            || body.availability != ArtifactAvailability::Retained
            || body.integrity != ArtifactIntegrity::Verified
            || body.digest.is_none()
            || body.size_bytes.is_none()
        {
            Some(BytesState::Unavailable)
        } else {
            None
        };
        let classifier = Classifier::new(self.today);
        let policy = AudiencePolicy::default();
        let readable = |r| classifier.may_show(r, Field::Content, &policy);
        let first_range = body
            .size_bytes
            .filter(|size| (1..=MAX_SELECTOR_ARTIFACT_BYTES).contains(size))
            .filter(|_| {
                bytes_state.is_none()
                    && usage == UseState::InUse
                    && current.reference() == pin
                    && readable(current)
                    && readable(source)
            })
            .map(|size| Span {
                start: 0,
                end: size.min(MAX_EXCERPT_BYTES as u64),
            });
        let read_limit = if bytes_state.is_some() || first_range.is_some() {
            None
        } else if current.reference() != pin {
            Some("The cited artifact revision is not the current CLI read target.")
        } else if usage == UseState::PartiallyWithdrawn {
            Some("Partially withdrawn archive; no raw byte range is offered here.")
        } else if body.size_bytes == Some(0) {
            Some("The retained artifact is empty.")
        } else if body
            .size_bytes
            .is_some_and(|size| size > MAX_SELECTOR_ARTIFACT_BYTES)
        {
            Some("The artifact exceeds the native selector size limit.")
        } else {
            None
        };
        let has_text_basis = body.transforms.iter().any(|transform| {
            transform.transformation == "decode_utf8" && transform.version == TEXT_PARSER_VERSION
        }) || recorded_text_derivative(self.pinned, artifact)
            .is_some_and(|r| (self.visible)(r));
        Some(LinkedArtifact {
            artifact: pin,
            source: body.source,
            digest: body.digest,
            size_bytes: body.size_bytes,
            recorded_availability: body.availability,
            recorded_integrity: body.integrity,
            use_state: usage,
            bytes_state,
            has_text_basis,
            first_range,
            read_limit,
        })
    }

    /// Follow support or counterevidence edges, never reverse links or a
    /// review's enlarged read set. The current policy applies at every step.
    pub fn archives(&self, root: RevisionRef) -> VerificationArchives {
        let mut result = VerificationArchives::default();
        let Some(root_record) = self.record(root) else {
            return result;
        };
        let mut paths = vec![(root_record, vec![root])];
        for _ in 0..MAX_STEPS {
            let Some((record, path)) = paths.pop() else {
                return result;
            };
            if record.header.id.kind() == Kind::Observation {
                if self.observation_archives(record, &path, &mut result.artifacts) {
                    result.truncated = true;
                    return result;
                }
            } else if let Ok(edges) = dependency_edges(record) {
                let children = edges.into_iter().rev().filter_map(|edge| {
                    let eligible = matches!(
                        edge.field,
                        "support_refs"
                            | "contradiction_refs"
                            | "evidence_refs"
                            | "causal_test.baseline"
                            | "causal_test.treatment"
                            | "causal_test.reversal"
                            | "absence.opportunity.refs"
                    ) && matches!(
                        edge.target.id.kind(),
                        Kind::Conclusion | Kind::Assessment | Kind::Comparison | Kind::Observation
                    ) && !path.contains(&edge.target);
                    if eligible {
                        self.record(edge.target)
                    } else {
                        None
                    }
                });
                for record in children {
                    if path.len() == MAX_DEPTH {
                        result.truncated = true;
                        break;
                    }
                    let mut child = path.clone();
                    child.push(record.reference());
                    paths.push((record, child));
                }
            }
        }
        result.truncated |= !paths.is_empty();
        result
    }

    /// Returns true on the first disclosable archive beyond the display cap.
    fn observation_archives(
        &self,
        observation: &Record,
        path: &[RevisionRef],
        archives: &mut Vec<VerificationArtifact>,
    ) -> bool {
        let Ok(log) = judgment_log(&observation.body) else {
            return false;
        };
        for judgment in log.judgments {
            // A judgment can describe other materials used for its checks.
            // Disclose its authored limits only when all those inputs can be shown.
            let all_inputs_visible = judgment.verification.iter().all(|verification| {
                verification.request.evidence().1.iter().all(|&pin| {
                    if pin.id.kind() == Kind::Artifact {
                        self.artifact(pin).is_some()
                    } else {
                        self.record(pin).is_some()
                    }
                })
            });
            let limits: Vec<String> = if all_inputs_visible {
                judgment
                    .limits
                    .into_iter()
                    .filter(|text| {
                        let lower = text.to_ascii_lowercase();
                        id_spans(&lower).into_iter().all(|(start, end)| {
                            lower[start..end]
                                .parse()
                                .ok()
                                .and_then(|id| self.today.current(id))
                                .is_none_or(|record| (self.visible)(record))
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            for verification in judgment.verification {
                let (kind, refs) = verification.request.evidence();
                for &pin in refs {
                    if let Some(archive) = self.artifact(pin) {
                        if archives.len() == MAX_ARCHIVES {
                            return true;
                        }
                        archives.push(VerificationArtifact {
                            path: path.to_vec(),
                            kind,
                            qualification: verification.qualification,
                            judged_revision: judgment.observation_revision,
                            judgment_sequence: judgment.accepted_at_sequence,
                            limits: limits.clone(),
                            archive,
                        });
                    }
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod archive_limits {
    use investigation_core::{state::AcceptedTransaction, wire::RecordChange};
    use serde_json::{Value, json};

    use super::*;

    fn pin(kind: &str, n: usize) -> RevisionRef {
        RevisionRef {
            id: format!("{kind}-{n:012x}").parse().unwrap(),
            revision: 1,
        }
    }

    fn discover(
        graph: impl IntoIterator<Item = (RevisionRef, Vec<RevisionRef>)>,
        root: RevisionRef,
        hidden: Option<RevisionRef>,
    ) -> VerificationArchives {
        let case = pin("case", 1).id;
        let record = |pin: RevisionRef, body: Value| {
            serde_json::from_value::<Record>(json!({
                "header": {
                    "id": pin.id, "case_id": case, "schema_version": "inv.record.v0-alpha",
                    "created_by": "agent:archive-limits", "recorded_by": "agent:archive-limits",
                    "created_at": "2026-01-01T00:00:00.000Z",
                    "recorded_at": "2026-01-01T00:00:00.000Z",
                    "acceptance_sequence": 1, "revision": 1, "history": [], "extensions": {},
                    "classification": {"level": "internal", "tags": []},
                    "provenance": {"references": []}
                },
                "body": body
            }))
            .unwrap()
        };
        let records: Vec<_> = std::iter::once(record(pin("case", 1), json!({"title": "Limits"})))
            .chain(
                graph
                    .into_iter()
                    .map(|(pin, children)| record(pin, json!({"support_refs": children}))),
            )
            .collect();
        let created = records
            .iter()
            .map(|r| RecordChange {
                client_ref: None,
                id: r.header.id,
                revision: 1,
            })
            .collect();
        let mut state = State::default();
        state
            .apply(&AcceptedTransaction {
                case_id: case,
                sequence: 1,
                records,
                created,
                updated: Vec::new(),
                warnings: Vec::new(),
            })
            .unwrap();
        VerificationContext {
            pinned: &state,
            today: &state,
            case,
            visible: &|r| Some(r.reference()) != hidden,
        }
        .archives(root)
    }

    #[test]
    fn archive_limits_depth_counts_only_an_unexplored_visible_path() {
        let chain = |length| {
            (1..=length).map(move |n| {
                let next = if n < length { n + 1 } else { 1 };
                (pin("concl", n), vec![pin("concl", next)])
            })
        };
        let root = pin("concl", 1);
        assert!(!discover(chain(MAX_DEPTH), root, None).truncated);
        let overflow = discover(chain(MAX_DEPTH + 1), root, None);
        assert!(overflow.truncated);
        assert!(overflow.artifacts.is_empty());
        assert!(
            !discover(
                chain(MAX_DEPTH + 1),
                root,
                Some(pin("concl", MAX_DEPTH + 1))
            )
            .truncated
        );
    }

    #[test]
    fn archive_limits_steps_counts_only_an_unexplored_visible_path() {
        let root = pin("concl", 1);
        let wide = |length| {
            let leaves: Vec<_> = (2..=length).map(|n| pin("obs", n)).collect();
            std::iter::once((root, leaves.clone()))
                .chain(leaves.into_iter().map(|leaf| (leaf, vec![])))
        };
        assert!(!discover(wide(MAX_STEPS), root, None).truncated);
        let overflow = discover(wide(MAX_STEPS + 1), root, None);
        assert!(overflow.truncated);
        assert!(overflow.artifacts.is_empty());
        assert!(!discover(wide(MAX_STEPS + 1), root, Some(pin("obs", MAX_STEPS + 1))).truncated);
    }
}
