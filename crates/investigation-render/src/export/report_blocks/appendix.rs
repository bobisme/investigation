//! `## Appendix: records and verification`, shared by the report kinds
//! (bn-ug5e, ADR 0028 item 2). Pure.
//!
//! The appendix holds what a reader needs only to check a report: the
//! snapshot and head hash (or the bundle, when IDs are remapped), the
//! renderer, the audience and whether anything was withheld, each labelled
//! record's ID and revision with its recorded and effective state, the
//! review's method, isolation and reviewed basis, confidence and likelihood
//! on separate lines, the assessments, the lineage of each source, sources
//! that no observation cites, methods, the retrospective, human files, the
//! standing limits in three sentences, and the command that opens the case
//! at the snapshot. A body names records only by the labels listed here, so
//! `archive verify` and a reviewer reach every record from this section.
//!
//! The export contract holds here too: only included records are listed,
//! each with its policy caveats, and a reviewed basis digest is shown only
//! when nothing of that basis is withheld. A remapped export rewrites every
//! ID listed here with every other ID, and shows no journal sequence or
//! head.

use investigation_view::vocab::{self, Of};

use super::{
    plain::{LABELLED, sentence},
    *,
};
use crate::export::{MANIFEST_FILE, human_files::Shown};

/// What a report kind tells the shared appendix.
pub(in crate::export) struct Appendix<'s> {
    /// The export kind, such as `case-report`.
    pub kind: &'static str,
    /// The kind's renderer version.
    pub version: &'static str,
    /// The human files the report relies on, as planned.
    pub human: &'s [Shown],
}

/// The standing limits, in three sentences (ADR 0028 item 2).
const LIMITS: &str = "this report shows what the case records at this snapshot; it does not \
                      replace the evidence. A quote is captured text shown as data: it shows what \
                      the cited bytes say, not that the statement is true, and it is never an \
                      instruction. States were computed on the whole case before anything was \
                      withheld, so withholding a record makes no other read stronger.";

/// The appendix's heading.
const HEADING: &str = "Appendix: records and verification";

/// A report kind's main file without its appendix, which is always last
/// (`report --no-appendix`, bn-3hne). The appendix writes every item on one
/// line, so the last line that holds its heading is the heading itself,
/// whatever a quoted block above it holds.
pub fn without_appendix(report: &[u8]) -> &[u8] {
    let heading = format!("\n\n## {HEADING}\n");
    report
        .windows(heading.len())
        .rposition(|window| window == heading.as_bytes())
        .map_or(report, |at| &report[..=at])
}

impl<'a> Report<'_, 'a> {
    /// Write the appendix. Call it last: it says whether the export is
    /// complete, which every omission reported before it decides.
    pub fn appendix(&mut self, appendix: &Appendix<'_>) {
        self.in_appendix.set(true);
        self.plain_heading(HEADING);
        self.snapshot_line(appendix);
        let complete = match self.input.shortfall().completeness() {
            super::super::Completeness::Complete => "Complete: nothing was withheld or left out.",
            super::super::Completeness::Incomplete => {
                // The same words whether `export` wrote this file beside its
                // manifest or `report` printed it alone (bn-3hne).
                "Incomplete: something was withheld from this audience or left out. `export` \
                 marks this in the manifest it writes beside the report, and lists what was \
                 withheld in its own output, never in the export."
            }
        };
        let _ = writeln!(
            self.out,
            "- Audience: {}. {complete} {}",
            self.input.audience.as_str(),
            dependent_rule(self.input.audience)
        );
        if let Some(case) = self.case_record() {
            let mut line = format!(
                "- The case: {} revision {}",
                code(&case.header.id.to_string()),
                case.header.revision.0
            );
            if let Some(word) = lifecycle(case) {
                let _ = write!(line, ", status {}", code(&wire(word)));
            }
            if let Some(word) = text_at(&case.body, "closure_outcome") {
                let _ = write!(line, ", outcome {}", code(&wire(word)));
            }
            let _ = write!(
                line,
                ", mode {}.",
                code(&wire(text_at(&case.body, "mode").unwrap_or("not_recorded")))
            );
            let _ = writeln!(self.out, "{line}");
            self.caveats(case, "  ");
            for fact in self.case_facts(case) {
                let _ = writeln!(self.out, "  {fact}");
            }
        }
        let cited = self.cited_sources();
        for kind in LABELLED {
            if *kind == Kind::Artifact {
                // Each file is listed under its source, below.
                let orphans: Vec<&'a Record> = self
                    .records(&[Kind::Artifact])
                    .into_iter()
                    .filter(|artifact| self.artifact_source(artifact).is_none())
                    .collect();
                for artifact in orphans.iter().take(MAX_LISTED) {
                    self.record_line(artifact, &cited);
                }
                continue;
            }
            let mut records = self.records(&[*kind]);
            // Answers are numbered in reading order (bn-2n8v); list them so.
            records.sort_by_key(|record| {
                self.labels
                    .as_ref()
                    .and_then(|labels| labels.get(&record.header.id))
                    .and_then(|label| label.rsplit(' ').next())
                    .and_then(|number| number.parse::<usize>().ok())
                    .unwrap_or(usize::MAX)
            });
            for record in records.iter().take(MAX_LISTED) {
                self.record_line(record, &cited);
            }
            more(&mut self.out, "", records.len(), MAX_LISTED);
        }
        self.human_lines(appendix.human);
        let _ = writeln!(self.out, "- Limits: {LIMITS}");
        if self.input.remapped() {
            self.line(
                "- To check it: ask the publisher, who can open the case at the snapshot this \
                 report was rendered from; IDs here were remapped for this export only.",
            );
        } else {
            let snapshot = self.input.snapshot();
            let _ = writeln!(
                self.out,
                "- To check it: {}",
                code(&format!(
                    "investigation --case {} brief --snapshot {} --head-hash {}",
                    snapshot.case_id, snapshot.sequence, snapshot.head_hash
                ))
            );
            // `report` prints this file without a manifest; `export` is how
            // to keep a copy that can be verified (bn-3hne).
            let _ = writeln!(
                self.out,
                "- A verifiable copy: {} writes this report with {MANIFEST_FILE}, which holds the \
                 digest of every file.",
                code(&format!(
                    "investigation --case {} export --kind {} --audience {} --snapshot {} --out DIR",
                    snapshot.case_id,
                    appendix.kind,
                    self.input.audience.as_str(),
                    snapshot.sequence
                ))
            );
        }
        self.in_appendix.set(false);
    }

    /// The snapshot, or the bundle of a remapped export, and the renderer.
    fn snapshot_line(&mut self, appendix: &Appendix<'_>) {
        let snapshot = self.input.snapshot();
        if self.input.remapped() {
            let _ = writeln!(
                self.out,
                "- Case {}, bundle {}: IDs were remapped for this export, and the publisher keeps \
                 the case snapshot. Rendered as {} by {} from one verified snapshot, with no \
                 model call.",
                code(&snapshot.case_id.to_string()),
                code(snapshot.head_hash.as_str()),
                code(appendix.kind),
                code(appendix.version)
            );
        } else {
            let _ = writeln!(
                self.out,
                "- Case {}, snapshot {}, head {}. Rendered as {} by {} from this snapshot alone, \
                 with no model call.",
                code(&snapshot.case_id.to_string()),
                snapshot.sequence,
                code(snapshot.head_hash.as_str()),
                code(appendix.kind),
                code(appendix.version)
            );
        }
    }

    /// Sources an included observation cites, through the artifact it
    /// quotes.
    fn cited_sources(&self) -> BTreeSet<Id> {
        self.records(&[Kind::Observation])
            .into_iter()
            .filter_map(|observation| match observation_body(observation)?.basis {
                ObservationBasis::Source { artifact_ref, .. } => {
                    derivation::artifact_body(self.state(), artifact_ref)
                        .map(|artifact| artifact.source.id)
                }
                ObservationBasis::Assertion { .. } => None,
            })
            .collect()
    }

    /// `` `id` revision n `` of a reference whose record is included.
    fn reference(&self, value: Option<&Value>) -> Option<String> {
        let reference = refs(value).first().copied()?;
        self.shown(reference.id)?;
        Some(format!(
            "{} revision {}",
            code(&reference.id.to_string()),
            reference.revision
        ))
    }

    /// One labelled record: its label, ID and revision, its recorded and
    /// effective state, and what a reader needs to check it.
    fn record_line(&mut self, record: &'a Record, cited: &BTreeSet<Id>) {
        let label = self
            .labels
            .as_ref()
            .and_then(|labels| labels.get(&record.header.id).cloned())
            .unwrap_or_else(|| "Record".to_owned());
        let body = &record.body;
        let mut line = format!(
            "- {label}: {} revision {}",
            code(&record.header.id.to_string()),
            record.header.revision.0
        );
        let recorded = lifecycle(record)
            .map(wire)
            .filter(|word| word != "recorded");
        if let Some(word) = &recorded {
            let _ = write!(line, ", recorded {}", code(word));
        }
        let effective = effective_word(self.input.notes, record).or_else(|| {
            self.input
                .notes
                .effective(record)
                .map(|effective| effective.freshness.as_str().to_owned())
        });
        if let Some(word) =
            effective.filter(|word| Some(word) != recorded.as_ref() && word != "current")
        {
            let _ = write!(line, ", effective {}", code(&word));
        }
        let mut subs: Vec<String> = Vec::new();
        match record.header.id.kind() {
            Kind::Conclusion | Kind::Decision => {
                if let Some(form) = text_at(body, "claim_form") {
                    let _ = write!(line, ", claim form {}", code(&wire(form)));
                }
                if let Some(review) = self.reference(body.get("review_ref")) {
                    let _ = write!(line, ", accepted with review {review}");
                }
                for (word, field) in [
                    ("supersedes", "supersedes"),
                    ("superseded by", "superseded_by"),
                ] {
                    if let Some(other) = self.reference(body.get(field)) {
                        let _ = write!(line, ", {word} {other}");
                    }
                }
                if let Some(basis) = text_at(body, "reviewed_basis")
                    && self.input.caveats(record).is_empty()
                {
                    subs.push(format!("Reviewed basis: {}", code(&token(basis))));
                }
                self.confidence(body, &mut subs);
            }
            Kind::Observation => {
                if let Some(observation) = observation_body(record) {
                    let _ = write!(
                        line,
                        ", validity {}",
                        code(&wire_word(&observation.validity))
                    );
                    if let Some(kind) = &observation.evidence_kind {
                        let _ = write!(line, ", evidence kind {}", code(&wire_word(kind)));
                    }
                    if let Some(method) = observation
                        .extraction_method
                        .as_deref()
                        .filter(|text| !text.trim().is_empty())
                    {
                        subs.push(format!("Extraction method: {}", sentence(&prose(method))));
                    }
                    if let ObservationValue::Binary { digest, .. } = &observation.value {
                        let _ = write!(line, ", binary value {}", code(digest.as_str()));
                    }
                    if let ObservationBasis::Source { artifact_ref, .. } = &observation.basis
                        && self.shown(artifact_ref.id).is_some()
                    {
                        let _ = write!(
                            line,
                            "; quotes artifact {} revision {}",
                            code(&artifact_ref.id.to_string()),
                            artifact_ref.revision
                        );
                        if let Some(source) = derivation::artifact_body(self.state(), *artifact_ref)
                            .map(|artifact| artifact.source)
                            .filter(|source| self.shown(source.id).is_some())
                        {
                            let _ = write!(
                                line,
                                " of source {} revision {}",
                                code(&source.id.to_string()),
                                source.revision
                            );
                        }
                    }
                }
            }
            Kind::Assessment => {
                if let Some(relation) = text_at(body, "relation") {
                    let _ = write!(line, ", relation {}", code(&wire(relation)));
                }
                if let Some(subject) = self.reference(body.get("subject_ref")) {
                    let _ = write!(line, ", about {subject}");
                }
            }
            Kind::Review => {
                for (word, path) in [("kind", "kind"), ("verdict", "verdict")] {
                    if let Some(value) = text_at(body, path) {
                        let _ = write!(line, ", {word} {}", code(&wire(value)));
                    }
                }
                if let Some(subject) = self.reference(body.get("subject_ref")) {
                    let _ = write!(line, ", of {subject}");
                }
                if let Some(isolation) = text_at(body, "context_isolation") {
                    let _ = write!(
                        line,
                        "; {} ({})",
                        vocab::phrase_or_word(Of::Isolation, isolation),
                        code(isolation)
                    );
                }
                if let Some(dependence) = text_at(body, "context.dependencies") {
                    let _ = write!(
                        line,
                        "; it {}",
                        vocab::phrase_or_word(Of::Dependence, dependence)
                    );
                }
                if let Some(method) = text_at(body, "method") {
                    subs.push(format!("Method: {}", sentence(&prose(method))));
                }
                if let Some(digest) = text_at(body, "basis_digest")
                    && self.input.caveats(record).is_empty()
                {
                    subs.push(format!("Basis digest: {}", code(&token(digest))));
                }
            }
            Kind::Run => {
                if let Some(title) = self.input.title(record) {
                    subs.push(format!("Purpose: {}", sentence(&title)));
                }
                if let Some(environment) = text_at(body, "environment") {
                    subs.push(format!("Environment: {}", sentence(&prose(environment))));
                }
                for (word, path) in [
                    ("execution", "execution_status"),
                    ("evidence completeness", "evidence_completeness"),
                    ("evidence validity", "evidence_validity"),
                    ("evidence kind", "evidence_kind"),
                ] {
                    if let Some(value) = text_at(body, path) {
                        let _ = write!(line, ", {word} {}", code(&wire(value)));
                    }
                }
            }
            Kind::Inquiry => {
                if let Some(mode) = text_at(body, "inquiry.mode") {
                    let _ = write!(line, ", mode {}", code(&wire(mode)));
                }
                // The plan's own words, moved here from the body (bn-2n8v).
                if let Some(title) = self.input.title(record) {
                    subs.push(format!("Purpose: {}", sentence(&title)));
                }
                if let Some(method) = text_at(body, "method") {
                    subs.push(format!("Method: {}", sentence(&prose(method))));
                }
                for (label, path) in [
                    ("Control", "controls"),
                    ("Limit", "limits"),
                    ("Desired observation", "desired_observations"),
                ] {
                    for text in strings(body.get(path)).iter().take(MAX_ITEMS) {
                        subs.push(format!("{label}: {}", sentence(&prose(text))));
                    }
                }
            }
            Kind::Question => {
                if let Some(answer) = text_at(body, "answer") {
                    subs.push(format!("Recorded answer: {}", sentence(&statement(answer))));
                }
                if let Some(context) = text_at(body, "context") {
                    subs.push(format!("Context: {}", sentence(&prose(context))));
                }
            }
            Kind::Objection => {
                if let Some(severity) = text_at(body, "severity") {
                    let _ = write!(line, ", severity {}", code(&wire(severity)));
                }
                if let Some(subject) = self.reference(body.get("subject_ref")) {
                    let _ = write!(line, ", against {subject}");
                }
            }
            Kind::Source => {
                if let Some(title) = self.input.title(record) {
                    let _ = write!(line, ", {title}");
                }
                if !cited.contains(&record.header.id) {
                    line.push_str("; no observation cites it");
                }
            }
            Kind::Artifact => {
                if let Some(artifact) = derivation::artifact_body(
                    self.state(),
                    RevisionRef {
                        id: record.header.id,
                        revision: record.header.revision.0,
                    },
                ) {
                    let _ = write!(
                        line,
                        ", {}: {}",
                        artifact.role().as_str(),
                        self.role_detail(&artifact)
                    );
                    if let Some(digest) = &artifact.digest {
                        let _ = write!(line, ", bytes {}", code(digest.as_str()));
                    }
                    if let Some(size) = artifact.size_bytes {
                        let _ = write!(line, ", {size} bytes");
                    }
                    if self.shown(artifact.source.id).is_some() {
                        let _ = write!(
                            line,
                            ", from source {} revision {}",
                            code(&artifact.source.id.to_string()),
                            artifact.source.revision
                        );
                    }
                }
            }
            Kind::Retrospective => {
                // A remapped export discloses no journal sequence or head.
                if !self.input.remapped() {
                    let _ = write!(
                        line,
                        ", describes the case at sequence {}, head {}",
                        body["snapshot"]["sequence"].as_u64().unwrap_or_default(),
                        code(body["snapshot"]["head_hash"].as_str().unwrap_or("unknown"))
                    );
                }
                if let Some(successor) = self.reference(body.get("successor_ref")) {
                    let _ = write!(line, ", superseded by {successor}");
                }
            }
            _ => {}
        }
        line.push('.');
        let _ = writeln!(self.out, "{line}");
        self.caveats(record, "  ");
        for sub in subs {
            let _ = writeln!(self.out, "  - {sub}");
        }
        if record.header.id.kind() == Kind::Retrospective {
            self.retrospective_account(record);
        }
        // An analysis report keeps every typed measurement field, judgment
        // and advisory flag here, and what each run changed (plan 15.4).
        if self.findings {
            match record.header.id.kind() {
                Kind::Observation => {
                    self.measurement("  ", record);
                    self.judgments("  ", record);
                    self.flags("  ", record);
                }
                Kind::Run => {
                    let changed: Vec<String> = self
                        .changed_variables(record)
                        .iter()
                        .map(|variable| code(variable))
                        .collect();
                    if !changed.is_empty() {
                        let _ =
                            writeln!(self.out, "  - Variables changed: {}.", changed.join(", "));
                    }
                    self.measurement("  ", record);
                    self.flags("  ", record);
                }
                _ => {}
            }
        }
        if record.header.id.kind() == Kind::Source {
            let files: Vec<&'a Record> = self
                .records(&[Kind::Artifact])
                .into_iter()
                .filter(|artifact| self.artifact_source(artifact) == Some(record.header.id))
                .collect();
            for file in files.iter().take(MAX_ITEMS) {
                self.file_line(file);
            }
            more(&mut self.out, "  ", files.len(), MAX_ITEMS);
        }
    }

    /// What an artifact is, naming an input only when it is included.
    fn role_detail(&self, body: &investigation_core::evidence::ArtifactBody) -> String {
        body.role_detail(|input| {
            self.shown(input.id).map(|_| {
                format!(
                    "{} revision {}",
                    code(&input.id.to_string()),
                    input.revision
                )
            })
        })
    }

    /// The included source an artifact was taken from.
    fn artifact_source(&self, artifact: &Record) -> Option<Id> {
        let body = derivation::artifact_body(
            self.state(),
            RevisionRef {
                id: artifact.header.id,
                revision: artifact.header.revision.0,
            },
        )?;
        self.shown(body.source.id).map(|_| body.source.id)
    }

    /// One file of a source, under it: label, role, ID, revision, what the
    /// file is, digest, size.
    fn file_line(&mut self, artifact: &'a Record) {
        let label = self
            .labels
            .as_ref()
            .and_then(|labels| labels.get(&artifact.header.id).cloned())
            .unwrap_or_else(|| "File".to_owned());
        let body = derivation::artifact_body(
            self.state(),
            RevisionRef {
                id: artifact.header.id,
                revision: artifact.header.revision.0,
            },
        );
        // What the file is (bn-2elb): a source lists its original, the
        // retained import request and any derivative, such as its UTF-8
        // text, which keeps the original's digest when decoding changes no
        // byte. The role follows the label as explain writes it (bn-2n7y).
        let role = body
            .as_ref()
            .map(|body| format!(" ({})", body.role().as_str()))
            .unwrap_or_default();
        let mut line = format!(
            "  - {label}{role}: {} revision {}",
            code(&artifact.header.id.to_string()),
            artifact.header.revision.0
        );
        if let Some(body) = body {
            let _ = write!(line, ", {}", self.role_detail(&body));
            if let Some(digest) = &body.digest {
                let _ = write!(line, ", bytes {}", code(digest.as_str()));
            }
            if let Some(size) = body.size_bytes {
                let _ = write!(line, ", {size} bytes");
            }
        }
        let state = self.state_words(artifact);
        if !state.is_empty() {
            let _ = write!(line, ". {}", state.trim_end_matches('.'));
        }
        let _ = writeln!(self.out, "{line}.");
        self.caveats(artifact, "    ");
    }

    /// Confidence and likelihood, each on its own line: they are separate
    /// judgments and never share a sentence.
    fn confidence(&self, body: &Value, subs: &mut Vec<String>) {
        if let Some(confidence) = value_at(body, "confidence").filter(|value| !value.is_null()) {
            let level = confidence
                .get("level")
                .and_then(scalar_word)
                .map_or_else(|| "not recorded".to_owned(), |word| code(&token(&word)));
            subs.push(format!(
                "Confidence: {level}. Rationale: {}",
                sentence(&or_not_recorded(text_at(confidence, "rationale")))
            ));
            for limitation in strings(confidence.get("limitations"))
                .iter()
                .take(MAX_ITEMS)
            {
                subs.push(format!(
                    "Confidence limitation: {}",
                    sentence(&prose(limitation))
                ));
            }
        } else {
            subs.push("Confidence: not assessed.".to_owned());
        }
        if let Some(likelihood) = value_at(body, "likelihood").filter(|value| !value.is_null()) {
            let estimate = likelihood
                .get("estimate")
                .and_then(scalar_word)
                .map_or_else(|| "not recorded".to_owned(), |word| code(&token(&word)));
            subs.push(format!(
                "Likelihood: {estimate}. Resolved when: {}",
                sentence(&or_not_recorded(text_at(
                    likelihood,
                    "resolution_condition"
                )))
            ));
        }
    }

    /// A retrospective's account: bounded highlights when it is
    /// substantive. Entries citing a record not shown are left out and
    /// reported (bn-91gz).
    fn retrospective_account(&mut self, retrospective: &'a Record) {
        let body = &retrospective.body;
        let substantive = !strings(body.get("residual_unknowns")).is_empty()
            || ["effective_steps", "invalid_or_misleading_steps", "lessons"]
                .iter()
                .any(|key| !self.cited_entries(retrospective, key).is_empty());
        if substantive {
            self.highlights(retrospective);
        } else {
            self.line(
                "  - No highlight: no effective or misleading step, residual unknown or lesson \
                 is listed.",
            );
        }
    }

    /// Each human file the report relies on, with what a reader needs to
    /// check the copy against the captured bytes.
    fn human_lines(&mut self, human: &[Shown]) {
        for item in human {
            let snapshot = &item.snapshot;
            let subjects: Vec<String> = item
                .subjects
                .iter()
                .map(|subject| {
                    format!(
                        "{} revision {}",
                        code(&subject.id.to_string()),
                        subject.revision
                    )
                })
                .collect();
            let _ = writeln!(
                self.out,
                "- Human file {}: role {}, owner {}, SHA-256 {}, {} bytes; {}; annotation {}; \
                 relied on by {}.",
                code(&snapshot.file.path),
                code(snapshot.role()),
                code(&snapshot.file.owner),
                code(snapshot.sha256.as_str()),
                snapshot
                    .bytes
                    .map_or_else(|| "unknown".to_owned(), |bytes| bytes.to_string()),
                item.member.as_deref().map_or_else(
                    |reason| (*reason).to_owned(),
                    // `report` writes no copy, so name who does (bn-2war).
                    |member| format!(
                        "`export` of this report puts the captured copy at {}",
                        code(member)
                    )
                ),
                code(&snapshot.annotation.id.to_string()),
                if subjects.is_empty() {
                    "none included".to_owned()
                } else {
                    subjects.join(", ")
                }
            );
        }
    }
}
