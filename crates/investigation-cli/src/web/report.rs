//! The live Report screen: checked prose and observation passages at its
//! original snapshot, with disclosure and byte availability governed today.

use std::collections::{BTreeMap, BTreeSet};

use investigation_core::{
    classification::{AudiencePolicy, Classifier, Field},
    command::RevisionRef,
    evidence::{
        EvidenceSelector, ObservationBody, ObservationValue, SelectorKind, SelectorRequest,
    },
    freshness::FreshnessIndex,
    header::ClassificationLevel,
    identity::{Id, Kind},
    input,
    report_ops::{self, ReportBody},
    retention_ops,
    source_ops::{self, UseState},
    state::Record,
    wire::Snapshot,
};
use investigation_render::{
    Audience,
    citation::{
        BytesState, Citation, EvidenceError, EvidenceResolver, ResolvedEvidence, Style,
        display_name, non_text_selection,
        verification::{VERIFICATION_LIMIT, VERIFICATION_TRUNCATED, VerificationContext},
    },
    export::{
        ExportSnapshot, Inclusion, Pin,
        web::{chart, check_line, viewer_checked_report_html, viewer_has_citation},
    },
};
use investigation_store::{
    Store,
    journal::CaseReplay,
    store::evidence_read::{Excerpt, MAX_EXCERPT_BYTES, recorded_text_derivative},
};
use investigation_view::{
    citation::{Span, quote_words, selector_words},
    text::id_spans,
};
use serde_json::{Value, json};

pub(super) const LEVEL: ClassificationLevel = ClassificationLevel::Internal;

const CONTEXT_LINES: usize = 48;
const LEADING_LINES: usize = 8;

pub(super) enum ContextPage {
    Around,
    From(usize),
    Before(usize),
}

#[derive(Clone, Copy, serde::Serialize)]
struct LineSpan {
    start: usize,
    end: usize,
}

struct ContextBounds {
    lines: Option<LineSpan>,
    skipped: Option<LineSpan>,
}

impl ContextPage {
    pub(super) fn parse(query: &str) -> Option<Self> {
        if query.is_empty() {
            return Some(Self::Around);
        }
        let (direction, line) = query.split_once('=')?;
        let line = line.parse().ok().filter(|line| *line > 0)?;
        match direction {
            "from" => Some(Self::From(line)),
            "before" => Some(Self::Before(line)),
            _ => None,
        }
    }

    /// A contiguous page of complete lines, with a separate notice for an
    /// adjacent run of lines too long to display. Numbering stays 1-based.
    fn bounds(self, cited: Span, ends: &[usize]) -> Option<ContextBounds> {
        let fits = |start: usize, end: usize| {
            let before = if start == 1 { 0 } else { ends[start - 2] };
            ends[end - 1] - before <= MAX_EXCERPT_BYTES
        };
        let forward = |start: usize, limit: usize| {
            let last = limit.min(start + CONTEXT_LINES - 1);
            let end = (start..=last)
                .rev()
                .find(|&end| fits(start, end))
                .unwrap_or(start);
            LineSpan { start, end }
        };
        let cited_start = usize::try_from(cited.start).ok()?;
        if !(1..=ends.len()).contains(&cited_start) {
            return None;
        }
        match self {
            Self::Around if fits(cited_start, cited_start) => {
                // Reserve room for the cited lines before adding leading
                // context, even when the leading lines would fit on their own.
                let cited_end = usize::try_from(cited.end).ok()?.min(ends.len());
                let required_end = forward(cited_start, cited_end).end;
                let wanted = cited_start.saturating_sub(LEADING_LINES).max(1);
                let start = (wanted.max(required_end.saturating_sub(CONTEXT_LINES - 1))
                    ..=cited_start)
                    .find(|&start| fits(start, required_end))?;
                let skipped = (start > wanted && !fits(start - 1, start - 1)).then(|| {
                    let first = (1..start)
                        .rev()
                        .take_while(|&line| !fits(line, line))
                        .last()
                        .unwrap_or(start - 1);
                    LineSpan {
                        start: first,
                        end: start - 1,
                    }
                });
                Some(ContextBounds {
                    lines: Some(forward(start, ends.len())),
                    skipped,
                })
            }
            Self::Before(line) => {
                let seam = line.checked_sub(1)?;
                if !(1..=ends.len()).contains(&seam) {
                    return None;
                }
                let end = (1..=seam).rev().find(|&line| fits(line, line));
                let skipped = (end != Some(seam)).then(|| LineSpan {
                    start: end.unwrap_or(0) + 1,
                    end: seam,
                });
                // Work backwards so the page meets the seam even when the
                // byte budget cuts it short.
                let lines = end.map(|end| {
                    let first = end.saturating_sub(CONTEXT_LINES - 1).max(1);
                    let start = (first..=end).find(|&start| fits(start, end)).unwrap_or(end);
                    LineSpan { start, end }
                });
                Some(ContextBounds { lines, skipped })
            }
            page => {
                let seam = match page {
                    Self::From(line) => line,
                    _ => cited_start,
                };
                if !(1..=ends.len()).contains(&seam) {
                    return None;
                }
                let start = (seam..=ends.len()).find(|&line| fits(line, line));
                let skipped = (start != Some(seam)).then(|| LineSpan {
                    start: seam,
                    end: start.map_or(ends.len(), |line| line - 1),
                });
                Some(ContextBounds {
                    lines: start.map(|start| forward(start, ends.len())),
                    skipped,
                })
            }
        }
    }
}

/// A submitted report validated against the verified case journal. Both the
/// viewer and the raw Markdown route go through this disclosure decision.
pub(super) struct Checked<'a> {
    pub(super) record: &'a Record,
    pub(super) body: ReportBody,
    snapshot: Snapshot,
    pinned: CaseReplay,
}

impl<'a> Checked<'a> {
    pub(super) fn read(head: &'a CaseReplay, case: Id, pin: Option<RevisionRef>) -> Option<Self> {
        let current = report_ops::current_report(&head.state, case, LEVEL)?;
        let record = match pin {
            Some(pin) if pin.id == current.header.id => head.state.revision(pin)?,
            Some(_) => return None,
            None => current,
        };
        let policy = policy();
        let today = Classifier::new(&head.state);
        let visible = |r: &Record| today.may_show(r, Field::Content, &policy);
        if !visible(record) {
            return None;
        }
        let body: ReportBody = input::decode(&record.body).ok()?;
        if body.audience != LEVEL
            || body.bytes != body.text.len() as u64
            || body.digest.as_str() != report_ops::text_digest(&body.text)
            || body.snapshot >= record.header.acceptance_sequence
        {
            return None;
        }
        let snapshot = Snapshot {
            sequence: body.snapshot,
            head_hash: head.state.verified_snapshot(body.snapshot)?.clone(),
        };
        let pinned = head.at_snapshot(&snapshot).ok()?;
        let then = Classifier::new(&pinned.state);
        let visible_at_check = |r: &Record| then.may_show(r, Field::Content, &policy);
        let mut seen = BTreeSet::new();
        for pin in &body.cited_refs {
            pinned.state.current(pin.id).filter(|r| {
                r.reference() == *pin
                    && r.header.case_id == case
                    && seen.insert(pin.id)
                    && visible_at_check(r)
                    && visible(r)
            })?;
        }
        // Literal IDs outside citation syntax can still disclose a protected
        // record. A legacy hand-written source quote may have no direct pin.
        if names_hidden_id(&body.text, &today, &policy)
            || quotes_hidden_source(&body.text, &then, &today, &policy)
        {
            return None;
        }
        Some(Self {
            record,
            body,
            snapshot,
            pinned,
        })
    }

    /// Direct observation pins and conclusions with archive results or a
    /// discovery limit can open evidence in place.
    pub(super) fn view(
        &self,
        store: &Store,
        today: &CaseReplay,
        case: Id,
        records: &BTreeMap<String, Value>,
    ) -> Value {
        let classifier = Classifier::new(&today.state);
        let policy = policy();
        let shown: BTreeSet<Id> = records
            .iter()
            .filter(|(_, shown)| shown["content_state"] != "restricted")
            .filter_map(|(id, _)| id.parse().ok())
            .collect();
        let charts = chart::Evidence {
            state: &today.state,
            case,
            submitted: Some(self.record),
            visible: &|r| {
                shown.contains(&r.header.id) && classifier.may_show(r, Field::Content, &policy)
            },
            text: &|r| {
                (!retention_ops::bytes_withdrawn(&today.state, None, r.header.id))
                    .then(|| crate::report_check::retained_text(store, Some(r)))
                    .flatten()
            },
        };
        let body = &self.record.body;
        let warnings: Vec<_> = self
            .body
            .warnings
            .iter()
            .filter(|warning| !names_hidden_id(&warning.warning, &classifier, &policy))
            .collect();
        let inclusion = Inclusion::new(&self.pinned.state, Some(&today.state), Audience::Internal);
        let context = VerificationContext {
            pinned: &self.pinned.state,
            today: &today.state,
            case,
            visible: &|r| shown.contains(&r.header.id) && inclusion.may_show(r, Field::Content),
        };
        let evidence_ids = self
            .body
            .cited_refs
            .iter()
            .filter(|pin| {
                pin.id.kind() == Kind::Observation
                    || (pin.id.kind() == Kind::Conclusion && context.archives(**pin).has_content())
            })
            .map(|pin| pin.id)
            .collect();
        let (html, cited) =
            viewer_checked_report_html(&self.body.text, &shown, &charts, &evidence_ids);
        let citations: BTreeMap<_, _> = self
            .body
            .cited_refs
            .iter()
            .filter(|pin| cited.contains(&pin.id))
            .map(|pin| (pin.id, pin.revision))
            .collect();
        let freshness = FreshnessIndex::build(&today.state, case).assess(&today.state, self.record);
        let mut seen = BTreeSet::new();
        let reasons: Vec<_> = freshness
            .reasons
            .iter()
            .map(|reason| {
                let may_show = |record: Option<&Record>| {
                    record.is_some_and(|r| classifier.may_show(r, Field::Content, &policy))
                };
                if may_show(today.state.revision(reason.cause))
                    && reason.path.iter().all(|step| {
                        may_show(today.state.current(step.record))
                            && may_show(today.state.revision(step.cites))
                    })
                {
                    reason.describe()
                } else {
                    "Part of the report’s basis changed.".to_owned()
                }
            })
            .filter(|reason| seen.insert(reason.clone()))
            .collect();
        json!({
            "present": true,
            "id": self.record.header.id,
            "revision": self.record.header.revision.0,
            "stance": self.body.stance,
            "audience": self.body.audience,
            "snapshot": self.body.snapshot,
            "digest": self.body.digest,
            "check": if warnings.len() == self.body.warnings.len() {
                check_line(body, true).trim_end().trim_end_matches('.').to_owned()
            } else {
                format!("Report checked at snapshot {}", self.body.snapshot)
            },
            "summary": (warnings.len() == self.body.warnings.len())
                .then(|| report_ops::plain_summary(body)),
            "warnings": warnings,
            "freshness": freshness.label(),
            "needs_review": freshness.needs_review(),
            "reasons": reasons,
            "html": html,
            "citations": citations,
        })
    }

    /// Resolve one occurrence's observation at the checked revision. The
    /// watcher caches report prose; passages are read on demand, including
    /// when reopened from browser history.
    pub(super) fn evidence(
        &self,
        store: &mut Store,
        today: &CaseReplay,
        case: Id,
        pin: RevisionRef,
    ) -> Option<Value> {
        if !matches!(pin.id.kind(), Kind::Observation | Kind::Conclusion) || !self.cites(pin) {
            return None;
        }
        let record = self.pinned.state.revision(pin)?;
        let observation = pin.id.kind() == Kind::Observation;
        let inclusion = Inclusion::new(&self.pinned.state, Some(&today.state), Audience::Internal);
        let context = VerificationContext {
            pinned: &self.pinned.state,
            today: &today.state,
            case,
            visible: &|r| inclusion.may_show(r, Field::Content),
        };
        let mut scope = crate::selection::workspace_argv(store.workspace());
        scope.extend(["--read-only".into(), "--case".into(), case.to_string()]);
        let discovered = context.archives(pin);
        if !observation && !discovered.has_content() {
            return None;
        }
        let archives: Vec<Value> = discovered
            .artifacts
            .into_iter()
            .map(|mut link| {
                crate::source_text::check_linked_artifact(
                    store,
                    context.pinned,
                    context.today,
                    &mut link.archive,
                );
                let command = link
                    .archive
                    .read_args()
                    .map(|args| crate::display_argv(&[&scope[..], &args].concat()));
                let mut item = json!(link);
                item["command"] = json!(command);
                item
            })
            .collect();
        // A concurrent commit may revoke disclosure. Do not combine a stale
        // policy state with a freshly read passage or archive check.
        let (passages, statement, method, validity, limits) = if observation {
            let body = ObservationBody::from_stored(&record.body).ok()?;
            let passages = match self.resolve_observation(store, today, pin)? {
                Ok(resolved) => {
                    let artifact = self.pinned.state.revision(resolved.artifact)?;
                    let source = resolved.passages.first()?.source.as_ref()?;
                    let passages = resolved
                        .passages
                        .iter()
                        .zip(body.basis.quotes())
                        .map(|(citation, (selector, _))| {
                            passage(
                                store,
                                &self.pinned,
                                artifact,
                                citation,
                                selector,
                                resolved.evidentiary_use,
                            )
                        })
                        .collect::<Vec<_>>();
                    json!({
                        "source": if source.standard_input { "standard input" } else { &source.name },
                        "source_ref": resolved.source,
                        "artifact_ref": resolved.artifact,
                        "digest": resolved.digest,
                        "use": resolved.evidentiary_use,
                        "freshness": resolved.freshness,
                        "corrections": resolved.corrections,
                        "passages": passages,
                    })
                }
                Err(EvidenceError::NoSource) => json!({"note": "No source passage was recorded."}),
                Err(_) => return None,
            };
            let statement = match &body.value {
                ObservationValue::Text { statement } => statement.clone(),
                ObservationValue::Measurement { value, unit } => {
                    format!("{} {unit}", value.as_str())
                }
                ObservationValue::Binary { description, .. } => description
                    .clone()
                    .unwrap_or_else(|| "Binary evidence".into()),
            };
            let mut limits = body.limitations;
            if let Some(measurement) = body.measurement {
                for limit in measurement.limitations {
                    if !limits.contains(&limit) {
                        limits.push(limit);
                    }
                }
            }
            (
                passages,
                Some(statement),
                body.extraction_method,
                json!(body.validity),
                limits,
            )
        } else {
            if store.case(case).ok()?.snapshot != today.snapshot {
                return None;
            }
            // The report already supplies the prose. Only show the pinned
            // support path here, and leave ordinary record views available.
            (json!({}), None, None, Value::Null, Vec::new())
        };
        let current = today.state.current(pin.id).filter(|r| {
            r.reference() != pin
                && Classifier::new(&today.state).may_show(r, Field::Content, &policy())
        });
        let mut argv = scope;
        argv.extend([
            "show".into(),
            pin.id.to_string(),
            "--at".into(),
            pin.revision.to_string(),
            "--depth".into(),
            "full".into(),
        ]);
        argv.extend(crate::snapshot::pin_argv(&self.snapshot));
        Some(json!({
            "revision": pin.revision,
            "snapshot": self.snapshot.sequence,
            "kind": if observation { "observation" } else { "conclusion" },
            "lifecycle": record.body["status"],
            "statement": statement,
            "method": method,
            "validity": validity,
            "limits": limits,
            "source": passages,
            "current": current.map(|r| r.header.revision.0),
            "command": crate::display_argv(&argv),
            "verification_artifacts": archives,
            "verification_limit": (!archives.is_empty()).then_some(VERIFICATION_LIMIT),
            "verification_truncation": discovered.truncated.then_some(VERIFICATION_TRUNCATED),
        }))
    }

    fn cites(&self, pin: RevisionRef) -> bool {
        self.body.cited_refs.contains(&pin) && viewer_has_citation(&self.body.text, pin.id)
    }

    fn resolve_observation(
        &self,
        store: &mut Store,
        today: &CaseReplay,
        pin: RevisionRef,
    ) -> Option<Result<ResolvedEvidence, EvidenceError>> {
        let snapshot = ExportSnapshot::read_observation(
            store,
            self.record.header.case_id,
            &Pin {
                sequence: Some(self.snapshot.sequence),
                head_hash: Some(self.snapshot.head_hash.clone()),
            },
            Audience::Internal,
            pin.id,
        )
        .ok()?;
        (*snapshot.latest() == today.snapshot)
            .then(|| EvidenceResolver::new(&snapshot, Audience::Internal).resolve(pin))
    }

    /// Additional lines are an on-demand read of the exact text used by the
    /// cited passage. Never resolve a client-supplied source, artifact or title.
    pub(super) fn source_context(
        &self,
        store: &mut Store,
        today: &CaseReplay,
        pin: RevisionRef,
        index: usize,
        page: ContextPage,
    ) -> Option<Value> {
        if pin.id.kind() != Kind::Observation || !self.cites(pin) {
            return None;
        }
        let resolved = self.resolve_observation(store, today, pin)?.ok()?;
        let citation = resolved.passages.get(index)?;
        let observation = self.pinned.state.revision(pin)?;
        let body = ObservationBody::from_stored(&observation.body).ok()?;
        let (selector, _) = *body.basis.quotes().get(index)?;
        let cited_lines = context_lines(citation, selector, resolved.evidentiary_use)?;
        let artifact = today.state.current(resolved.artifact.id)?;
        if artifact.reference() != resolved.artifact
            || crate::source_text::artifact_body(artifact)?.source != resolved.source
        {
            return None;
        }
        let derivative =
            recorded_text_derivative(&self.pinned.state, artifact).map(Record::reference);
        if recorded_text_derivative(&today.state, artifact).map(Record::reference) != derivative {
            return None;
        }
        let (ends, through) = store.text_lines_of(today, artifact).ok()?;
        if through != derivative {
            return None;
        }
        let bounds = page.bounds(cited_lines, &ends)?;
        let mut numbered = None;
        if let Some(LineSpan { start, end }) = bounds.lines {
            let read = store
                .evidence_read(
                    today,
                    artifact,
                    crate::source_text::lines(artifact, start as u64, end as u64),
                )
                .ok()?;
            if read.artifact != resolved.artifact
                || read.source != resolved.source
                || read.text_derivative != derivative
            {
                return None;
            }
            let Excerpt::Text { text, .. } = read.excerpt else {
                return None;
            };
            numbered = Some(crate::source_text::numbered(&text, start as u64));
        }
        if store.case(self.record.header.case_id).ok()?.snapshot != today.snapshot {
            return None;
        }
        let visible = bounds.lines.or(bounds.skipped)?;
        let covered = bounds.skipped.unwrap_or(visible);
        // Use the displayed lines as the seam when reversing direction so
        // the notice follows the reader across the skipped lines both ways.
        Some(json!({
            "artifact": resolved.artifact,
            "text_derivative": derivative,
            "lines": bounds.lines,
            "skipped": bounds.skipped,
            "earlier": (visible.start.min(covered.start) > 1).then_some(visible.start),
            "later": (visible.end.max(covered.end) < ends.len()).then_some(visible.end + 1),
            "numbered": numbered,
        }))
    }
}

fn policy() -> AudiencePolicy {
    crate::report_check::strict_policy(Audience::Internal)
}

fn names_hidden_id(text: &str, classifier: &Classifier<'_>, policy: &AudiencePolicy) -> bool {
    let lower = text.to_ascii_lowercase();
    id_spans(&lower).into_iter().any(|(start, end)| {
        lower[start..end]
            .parse()
            .ok()
            .and_then(|id| classifier.state().current(id))
            .is_some_and(|record| !classifier.may_show(record, Field::Content, policy))
    })
}

fn quotes_hidden_source(
    text: &str,
    then: &Classifier<'_>,
    today: &Classifier<'_>,
    policy: &AudiencePolicy,
) -> bool {
    let pinned = then.state();
    let sources: BTreeMap<_, _> = pinned
        .records_of_kind(Kind::Source)
        .flat_map(|source| pinned.history(source.header.id))
        .filter_map(|source| Some((source.reference(), display_name(source)?)))
        .collect();
    let names: Vec<_> = sources
        .values()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let quoted = crate::report_check::quoted_source_names(text, &names);
    if quoted.is_empty() {
        return false;
    }
    let hidden = |r: &Record| {
        !then.may_show(r, Field::Content, policy) || !today.may_show(r, Field::Content, policy)
    };
    let not_readable = |r: &Record| {
        hidden(r)
            || retention_ops::bytes_withdrawn(pinned, Some(today.state()), r.header.id)
            || source_ops::evidentiary_use(today.state(), r).state == UseState::Withdrawn
    };
    let quotes = |pin| sources.get(&pin).is_some_and(|name| quoted.contains(name));
    sources
        .keys()
        .copied()
        .filter(|pin| quotes(*pin))
        .any(|pin| pinned.revision(pin).is_some_and(hidden))
        || pinned.records_of_kind(Kind::Artifact).any(|artifact| {
            input::decode(&artifact.body["source"]).is_ok_and(quotes)
                && (not_readable(artifact)
                    || recorded_text_derivative(pinned, artifact).is_some_and(not_readable))
        })
}

fn passage(
    store: &Store,
    pinned: &CaseReplay,
    artifact: &Record,
    citation: &Citation,
    selector: &EvidenceSelector,
    usage: UseState,
) -> Value {
    let (text, note) = excerpt(store, pinned, artifact, citation, selector);
    let selection = match &selector.selector {
        SelectorKind::Whole => "Whole artifact".into(),
        SelectorKind::TextLines {
            start_line,
            end_line,
            ..
        } => format!("Text lines {start_line}–{end_line}"),
        SelectorKind::TextQuote { .. } => "Exact text selector".into(),
        SelectorKind::ByteRange { start, end } => format!("Bytes {start}–{end} (end exclusive)"),
        SelectorKind::JsonPointer { pointer, .. } => format!("JSON pointer {pointer}"),
        SelectorKind::TableCell { .. } => "Table cell selector".into(),
        SelectorKind::TimeWindow { .. } => "Time window selector".into(),
        SelectorKind::CodeSpan { .. } => "Code span selector".into(),
        SelectorKind::ExternalSelector { .. } => "External selector".into(),
    };
    let verification = match (citation.quote_state.as_str(), text.is_some()) {
        ("verified", true) => "Quoted text matches the retained source.",
        ("verified", false) => "The quote was recorded as verified; it cannot be reproduced here.",
        (state, _) => quote_words(state),
    };
    json!({
        "place": citation.place(Style::Prose),
        "selection": selection,
        "selector": selector_words(citation.selector.as_ref().map_or("", |s| s.validation.as_str())),
        "verification": verification,
        "excerpt": text,
        "note": note,
        "context": text.is_some() && context_lines(citation, selector, usage).is_some(),
    })
}

fn context_lines(
    citation: &Citation,
    selector: &EvidenceSelector,
    usage: UseState,
) -> Option<Span> {
    // A partial withdrawal is prose, not a selector we could exclude from
    // a wider read. The recorded excerpt still follows its existing rules.
    if usage != UseState::InUse
        || citation.bytes_state.is_some()
        || !matches!(citation.quote_state.as_str(), "verified" | "not_applicable")
        || !matches!(
            selector.selector,
            SelectorKind::TextLines { .. } | SelectorKind::TextQuote { .. }
        )
    {
        return None;
    }
    citation.read_id.as_ref()?;
    citation.lines
}

fn excerpt(
    store: &Store,
    pinned: &CaseReplay,
    artifact: &Record,
    citation: &Citation,
    selector: &EvidenceSelector,
) -> (Option<String>, Option<&'static str>) {
    match citation.bytes_state {
        Some(BytesState::Withdrawn) => {
            return (None, Some("Source withdrawn from evidentiary use."));
        }
        Some(BytesState::Unavailable) => return (None, Some("Source bytes are unavailable.")),
        None => {}
    }
    if citation.quote_state == "verified" && citation.verified() {
        return (citation.quote.clone(), None);
    }
    // For a selection without a stored quote, read the digest-bound selector
    // after the resolver has granted access. No fallback to another revision.
    if citation.quote_state == "not_applicable"
        && citation.lines.is_some()
        && citation.read_id.is_some()
    {
        let request = SelectorRequest {
            schema_version: selector.schema_version,
            artifact_digest: selector.artifact_digest.clone(),
            selector: selector.selector.clone(),
        };
        if let Ok(read) = store.evidence_read(pinned, artifact, request)
            && let Excerpt::Text { text, .. } = read.excerpt
        {
            return (Some(text), None);
        }
        return (None, Some("No retained text excerpt is available."));
    }
    let note = non_text_selection(&selector.selector)
        .unwrap_or("No verified text excerpt is available for this selection.");
    (None, Some(note))
}

pub(super) fn absent(next: &Value) -> Value {
    let steps: Vec<Value> = next["finishing"]["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|step| json!({"position": step["position"], "summary": step["summary"]}))
        .collect();
    json!({
        "present": false,
        "audience": "internal",
        "lead": next["finishing"]["status"],
        "reason": next["report_step"]["reason"],
        "steps": steps,
    })
}
