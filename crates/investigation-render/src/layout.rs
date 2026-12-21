//! Identity-based note paths and links. Pure.
//!
//! File names come only from validated record IDs, never from titles or other
//! authored text, so a title change never renames a file or breaks a link.

use investigation_core::identity::{Id, Kind};

use crate::{PlanPath, RenderError};

pub const START_HERE: &str = "Start Here.md";
pub const CASES: &str = "Cases";
pub const OVERVIEW: &str = "Overview.md";
pub const ATTACHMENTS: &str = "Attachments";
/// The folder of a case's static summary tables, beside its record folders.
pub const VIEWS: &str = "Views";

/// `Attachments/<artifact-id>.<extension>`, the only shape an attachment
/// may have. The extension is lowercase ASCII letters and digits.
pub fn attachment(artifact: Id, extension: &str) -> Result<PlanPath, RenderError> {
    if artifact.kind() != Kind::Artifact || !valid_extension(extension) {
        return Err(RenderError::InvalidPath {
            path: format!("{ATTACHMENTS}/{artifact}.{extension}"),
            reason: "an attachment is an artifact ID with a short lowercase extension",
        });
    }
    PlanPath::new(format!("{ATTACHMENTS}/{artifact}.{extension}"))
}

fn valid_extension(extension: &str) -> bool {
    (1..=8).contains(&extension.len())
        && extension
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// Record kinds with their own note, in display order: folder and singular name.
pub const RECORD_FOLDERS: &[(Kind, &str, &str)] = &[
    (Kind::Question, "Questions", "question"),
    (Kind::Hypothesis, "Hypotheses", "hypothesis"),
    (Kind::Option, "Options", "option"),
    (Kind::Criterion, "Criteria", "criterion"),
    (Kind::Comparison, "Comparisons", "comparison"),
    (Kind::Assumption, "Assumptions", "assumption"),
    (Kind::Source, "Sources", "source"),
    (Kind::Artifact, "Evidence", "evidence"),
    (Kind::Observation, "Observations", "observation"),
    (Kind::Inquiry, "Inquiries", "inquiry"),
    (Kind::Run, "Runs", "run"),
    (Kind::Assessment, "Assessments", "assessment"),
    (Kind::Conclusion, "Conclusions", "conclusion"),
    (Kind::Review, "Reviews", "review"),
    (Kind::Objection, "Objections", "objection"),
    (Kind::Retrospective, "Retrospectives", "retrospective"),
    (Kind::Report, "Reports", "report"),
    (Kind::Decision, "Decisions", "decision"),
    (Kind::Annotation, "Annotations", "annotation"),
];

/// Folder and singular name for a kind that has its own note.
pub fn record_kind(kind: Kind) -> Option<(&'static str, &'static str)> {
    RECORD_FOLDERS
        .iter()
        .find(|(candidate, _, _)| *candidate == kind)
        .map(|&(_, folder, name)| (folder, name))
}

pub fn start_here() -> Result<PlanPath, RenderError> {
    PlanPath::new(START_HERE)
}

pub fn case_overview(case_id: Id) -> Result<PlanPath, RenderError> {
    PlanPath::new(format!("{CASES}/{case_id}/{OVERVIEW}"))
}

/// `Cases/<case-id>/Views/<name>.md`: one static table view of a case. The
/// name is a fixed view name from the renderer, never data.
pub fn case_view(case_id: Id, name: &str) -> Result<PlanPath, RenderError> {
    PlanPath::new(format!("{CASES}/{case_id}/{VIEWS}/{name}.md"))
}

/// `Cases/<case-id>/<Folder>/<id>.md`, or `None` for kinds without a note.
pub fn record_note(case_id: Id, id: Id) -> Result<Option<PlanPath>, RenderError> {
    record_kind(id.kind())
        .map(|(folder, _)| PlanPath::new(format!("{CASES}/{case_id}/{folder}/{id}.md")))
        .transpose()
}

/// The link target for a planned note: its plan path without `.md`. Plan
/// paths never contain link-breaking characters.
pub fn link_target(path: &PlanPath) -> String {
    let full = path.as_str();
    full.strip_suffix(".md").unwrap_or(full).to_owned()
}

/// A wikilink relative to the plan root: the only way generated Markdown
/// links anywhere; the web export turns each into an anchor.
/// The target is a validated plan path, never data. `display` passes through
/// [`crate::text::display_text`] again, which leaves safe labels and record
/// IDs unchanged, so no caller can smuggle markup into a label; an empty
/// label falls back to the file name.
pub fn wikilink(path: &PlanPath, display: &str) -> String {
    let target = link_target(path);
    let target = target.as_str();
    debug_assert!(
        target
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.' | ' ')),
        "link target {target:?} is not built from identifiers"
    );
    let label = crate::text::display_text(display, usize::MAX)
        .unwrap_or_else(|| target.rsplit('/').next().unwrap_or(target).to_owned());
    format!("[[{target}|{label}]]")
}

/// A wikilink to one block of a planned note, such as an excerpt anchor.
/// The anchor is generated, never data: letters, digits and dashes only.
pub fn block_link(path: &PlanPath, anchor: &str, display: &str) -> String {
    debug_assert!(
        !anchor.is_empty()
            && anchor
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "block anchor {anchor:?} is not generated"
    );
    let link = wikilink(path, display);
    let target = link_target(path);
    link.replacen(
        &format!("[[{target}|"),
        &format!("[[{target}#^{anchor}|"),
        1,
    )
}

/// Stable lowercase kind word for `inv_kind` and tags, independent of folder
/// names and display labels.
pub const fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Case => "case",
        Kind::Question => "question",
        Kind::Source => "source",
        Kind::Artifact => "artifact",
        Kind::Observation => "observation",
        Kind::Hypothesis => "hypothesis",
        Kind::Assumption => "assumption",
        Kind::Option => "option",
        Kind::Criterion => "criterion",
        Kind::Comparison => "comparison",
        Kind::Assessment => "assessment",
        Kind::Conclusion => "conclusion",
        Kind::Decision => "decision",
        Kind::Review => "review",
        Kind::Objection => "objection",
        Kind::Annotation => "annotation",
        Kind::Retrospective => "retrospective",
        Kind::Report => "report",
        Kind::Inquiry => "inquiry",
        Kind::Run => "run",
        // Kinds without a note keep their ID prefix.
        other => other.prefix(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachments_have_one_shape() {
        let artifact: Id = "art-b302099a8057".parse().unwrap();
        let question: Id = "q-b302099a8057".parse().unwrap();
        let planned = attachment(artifact, "png").unwrap();
        assert_eq!(planned.as_str(), format!("Attachments/{artifact}.png"));
        assert!(attachment(question, "png").is_err());
        assert!(attachment(artifact, "PNG").is_err());
        assert!(attachment(artifact, "").is_err());
    }
}
