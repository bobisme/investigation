//! The workspace reading list. A row needs one verified case, never a deep
//! brief or a watcher. Keep only its bounded display fields between requests.
use std::{collections::BTreeMap, path::Path, sync::PoisonError};

use investigation_core::{
    classification::{AudiencePolicy, Classifier, Field},
    decision_ops::{EffectiveDecision, effective_decision_with},
    finishing::{FinishingStatus, case_finishing_steps},
    freshness::FreshnessIndex,
    header::UtcTimestamp,
    identity::{Id, Kind},
    review::EffectiveDisposition,
    review_ops::effective_disposition_with,
    state::{Record, State},
    wire::Failure,
};
use investigation_store::{Store, store::exposure::event_path};
use investigation_view::{
    text::when,
    watch::{FileStamp, HeadFiles},
};

use super::{Response, Server, escape_html, guide::Guide, open_store};
use crate::views::record_title_in;

pub(super) fn home(server: &Server, auto_open: bool) -> Response {
    if let Some(case) = server.case {
        return Response::redirect(&format!("/case/{case}/"));
    }
    list(server, auto_open).unwrap_or_else(|failure| Response::text(500, &failure.to_string()))
}

fn list(server: &Server, auto_open: bool) -> Result<Response, Failure> {
    let mut store = open_store(server)?;
    let cases = store.case_ids()?;
    let guide = server.reading_guide();
    if auto_open
        && guide.is_none()
        && let [case] = &cases[..]
    {
        return Ok(Response::redirect(&format!("/case/{case}/")));
    }
    let mut cache = server.picker.lock().unwrap_or_else(PoisonError::into_inner);
    // Never hold the workspace lock across cases. Keep unavailable rows
    // navigable and retry them on the next visit.
    let mut rows = Vec::with_capacity(cases.len());
    let mut fresh = BTreeMap::new();
    for case in cases {
        let citation = guide
            .as_ref()
            .and_then(|g| g.citation(case))
            .map(|(head, id)| (head.to_owned(), id));
        let entry = cache
            .remove(&case)
            .filter(|entry| entry.citation == citation && entry.files.is_current(entry.stamp))
            .or_else(|| Entry::read(&mut store, case, guide.as_ref(), citation));
        if let Some(entry) = entry {
            rows.push((case, entry.row.clone()));
            fresh.insert(case, entry);
        } else {
            rows.push((case, Row::unavailable("Could not read this case")));
        }
    }
    *cache = fresh;
    drop(cache);
    // A case id is not a clock. Use it only as a stable tie-breaker.
    rows.sort_by(|(a, left), (b, right)| {
        right
            .changed
            .as_ref()
            .map(UtcTimestamp::instant_key)
            .cmp(&left.changed.as_ref().map(UtcTimestamp::instant_key))
            .then_with(|| a.cmp(b))
    });
    Ok(Response::new(
        200,
        "text/html; charset=utf-8",
        page(&server.root, &rows, guide.as_ref()),
    ))
}

pub(super) type Cache = BTreeMap<Id, Entry>;

pub(super) struct Entry {
    files: HeadFiles,
    stamp: Option<FileStamp>,
    row: Row,
    citation: Option<(String, Id)>,
}

impl Entry {
    fn read(
        store: &mut Store,
        case: Id,
        guide: Option<&Guide>,
        citation: Option<(String, Id)>,
    ) -> Option<Self> {
        let replay = store.case(case).ok()?;
        let last = &replay.events.last()?.event;
        let sequence = last.sequence;
        let path = |n| event_path(case, n).map(|path| store.workspace().root().join(path));
        let files = HeadFiles {
            sequence,
            head: path(sequence)?,
            next: path(sequence.checked_add(1)?)?,
        };
        let stamp = FileStamp::of(&files.head).ok();
        let mut row = Row::read(&replay.state, case, &last.recorded_at)?;
        row.guide_status =
            guide.and_then(|g| g.status(case, replay.snapshot.head_hash.as_str(), &replay.state));
        Some(Self {
            files,
            stamp,
            row,
            citation,
        })
    }
}

#[derive(Clone)]
struct Row {
    guide_status: Option<&'static str>,
    title: String,
    lifecycle: &'static str,
    phase: &'static str,
    changed: Option<UtcTimestamp>,
    preview: Option<(String, String)>,
}

impl Row {
    fn unavailable(title: &str) -> Self {
        Self {
            guide_status: None,
            title: title.to_owned(),
            lifecycle: "Unavailable",
            phase: "Unavailable",
            changed: None,
            preview: None,
        }
    }

    fn read(state: &State, case: Id, changed: &UtcTimestamp) -> Option<Self> {
        let classifier = Classifier::new(state);
        let policy = AudiencePolicy::default();
        let root = state.current(case)?;
        if !classifier.may_show(root, Field::Title, &policy) {
            return Some(Self::unavailable("Title withheld"));
        }
        let lifecycle = match root.body["lifecycle"].as_str() {
            Some("active") => "Active",
            Some("paused") => "Paused",
            Some("closed") => "Closed",
            _ => "Unknown",
        };
        let phase = if progress_visible(state) {
            case_finishing_steps(state, case)
                .ok()
                .map_or("Status unavailable", |steps| {
                    phase(
                        lifecycle,
                        Some(steps.status),
                        steps.steps.first().map(|s| s.step.as_str()),
                    )
                })
        } else {
            "Status unavailable"
        };
        // Describe the latest visible answer explicitly as such. A more
        // recent answer is not necessarily the answer to the main question.
        let preview =
            state
                .records_of_kind(Kind::Conclusion)
                .filter(|r| {
                    matches!(
                        r.body["status"].as_str(),
                        Some("candidate" | "review_ready" | "validated")
                    )
                })
                .chain(state.records_of_kind(Kind::Decision).filter(|r| {
                    matches!(r.body["lifecycle"].as_str(), Some("proposed" | "accepted"))
                }))
                .filter(|r| {
                    classifier.may_show(r, Field::Title, &policy)
                        && classifier.may_show(r, Field::Summary, &policy)
                })
                .max_by_key(|r| r.header.acceptance_sequence)
                .map(|r| {
                    let kind = if r.header.id.kind() == Kind::Decision {
                        "decision"
                    } else {
                        "finding"
                    };
                    let label = format!("Latest {kind} · {}", preview_status(state, r));
                    (label, record_title_in(state, r))
                });
        Some(Self {
            guide_status: None,
            title: root.body["title"].as_str()?.to_owned(),
            lifecycle,
            phase,
            changed: classifier
                .may_show(root, Field::Metadata, &policy)
                .then(|| changed.clone()),
            preview,
        })
    }

    fn render(&self, case: Id) -> String {
        let time = self.changed.as_ref().map_or_else(String::new, |timestamp| {
            let iso = timestamp.to_string();
            format!(
                "<time datetime=\"{iso}\" title=\"{iso}\">{}</time>",
                when(&iso).as_deref().unwrap_or(&iso)
            )
        });
        let preview = self
            .preview
            .as_ref()
            .map_or_else(String::new, |(label, text)| {
                format!(
                    "<span class=\"preview\"><strong>{label}</strong> <bdi>{}</bdi></span>",
                    escape_html(text)
                )
            });
        let label = if self.lifecycle != "Unknown" && !self.phase.starts_with(self.lifecycle) {
            format!("{} · {}", self.phase, self.lifecycle)
        } else {
            self.phase.to_string()
        };
        format!(
            "<li data-phase=\"{}\" data-state=\"{}\"><a href=\"/case/{case}/\">\
            <span class=\"topic\"><bdi>{}</bdi>{preview}</span>\
            <span class=\"info\"><span class=\"phase\">{label}</span> <code>{case}</code>{time}</span>\
            </a></li>",
            self.phase,
            self.lifecycle,
            escape_html(&self.title)
        )
    }
}

/// Progress combines the case's records. Do not expose a derived status when
/// any of those records is outside this audience's view.
pub(crate) fn progress_visible(state: &State) -> bool {
    let classifier = Classifier::new(state);
    let policy = AudiencePolicy::default();
    state
        .records()
        .all(|r| classifier.may_show(r, Field::Content, &policy))
}

/// Use the first step in the core's ordered plan. A pending review
/// cannot start while a rival explanation still needs to be addressed.
pub(super) fn phase(
    lifecycle: &str,
    status: Option<FinishingStatus>,
    first_step: Option<&str>,
) -> &'static str {
    use FinishingStatus as Status;
    match (lifecycle, status, first_step) {
        ("Paused", _, _) => "Paused",
        ("Closed", Some(Status::Reopen), _) => "Closed · needs attention",
        ("Closed", Some(Status::Final), _) => "Closed",
        ("Active", Some(Status::Draft), Some("answer_needs_review" | "answer_not_reviewed")) => {
            "Awaiting review"
        }
        ("Active", Some(Status::Draft), Some("retrospective_missing" | "case_not_closed")) => {
            "Awaiting closure"
        }
        (
            "Active",
            Some(Status::Draft),
            Some("alternative_open" | "reasoning_missing" | "change_condition_missing"),
        ) => "Refine answer",
        ("Active", Some(Status::Draft | Status::NoAnswer), _) => "Research",
        _ => "Status unavailable",
    }
}

pub(super) fn preview_status(state: &State, answer: &Record) -> &'static str {
    let index = FreshnessIndex::build(state, answer.header.case_id);
    match effective_disposition_with(state, &index, answer) {
        EffectiveDisposition::NeedsReview => "Needs review",
        EffectiveDisposition::Disputed => "Disputed",
        EffectiveDisposition::Conditional => "Conditional",
        EffectiveDisposition::Current if answer.header.id.kind() == Kind::Decision => {
            match effective_decision_with(state, &index, answer) {
                Ok(EffectiveDecision::Proposed) => "Proposed",
                Ok(EffectiveDecision::Accepted) => "Accepted",
                Ok(EffectiveDecision::Conditional) => "Conditional",
                _ => "Needs review",
            }
        }
        EffectiveDisposition::Current => match answer.body["status"].as_str() {
            Some("validated") => "Validated",
            Some("review_ready") => "Ready for review",
            _ => "Candidate",
        },
    }
}

fn page(root: &Path, rows: &[(Id, Row)], guide: Option<&Guide>) -> String {
    let name = if root.ends_with("casework") {
        root.parent().unwrap_or(root)
    } else {
        root
    };
    let name = name
        .file_name()
        .unwrap_or(root.as_os_str())
        .to_string_lossy();
    let title = escape_html(&name);
    let path = escape_html(&root.to_string_lossy());
    let mut html = format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Cases · {title}</title><link rel="stylesheet" href="/app.css">
<link rel="stylesheet" href="/picker.css"></head>
<body><main id="picker">
<header><p class="kicker">Cases · Read only</p><h1><bdi>{title}</bdi></h1>
<details><summary>Workspace path</summary><code>{path}</code></details></header>"#
    );
    if rows.is_empty() {
        html.push_str("<p>No cases yet. Reload this page after the first case is recorded.</p>");
    } else {
        if let Some(guide) = guide {
            html.push_str(
                &guide.render(
                    rows.iter()
                        .map(|(id, row)| (*id, row.title.as_str(), row.guide_status)),
                ),
            );
        }
        html.push_str(r#"<div id="all-cases" tabindex="-1"></div><div class="filters" hidden>
<input type="search" id="find" autocomplete="off" aria-label="Search cases" placeholder="Search by topic, workload, case or bone">
<select id="state" aria-label="Case status"><option value="">All statuses</option>
<optgroup label="Case status"><option>Active</option><option>Paused</option><option>Closed</option></optgroup>
<optgroup label="Progress"><option>Research</option><option>Refine answer</option><option>Awaiting review</option><option>Awaiting closure</option><option>Closed · needs attention</option></optgroup></select>
<button type="button" id="reset">Reset</button></div>
<div class="list-head"><span id="count" role="status"></span><span>Latest change first</span></div>
<ul aria-label="Cases by last change">"#);
        for (id, row) in rows {
            html.push_str(&row.render(*id));
        }
        html.push_str("</ul><p id=\"empty\" hidden>No matches. Try another search or reset the filters.</p><script src=\"/time.js\"></script><script src=\"/picker.js\"></script>");
    }
    html.push_str("</main></body></html>");
    html
}

#[cfg(test)]
mod phase_tests {
    use super::{FinishingStatus as S, phase};
    use investigation_core::finishing::FinishingStepKind as K;
    #[test]
    fn labels_respect_lifecycle_and_finishing_rules() {
        let label = |life, status, steps: &[K]| {
            phase(life, Some(status), steps.first().map(|s| s.as_str()))
        };
        assert_eq!(label("Active", S::NoAnswer, &[]), "Research");
        assert_eq!(
            label(
                "Active",
                S::Draft,
                &[K::AlternativeOpen, K::AnswerNotReviewed]
            ),
            "Refine answer"
        );
        assert_eq!(
            label("Active", S::Draft, &[K::AnswerNotReviewed]),
            "Awaiting review"
        );
        assert_eq!(
            label(
                "Active",
                S::Draft,
                &[K::RetrospectiveMissing, K::CaseNotClosed]
            ),
            "Awaiting closure"
        );
        assert_eq!(
            label("Active", S::Draft, &[K::QuestionOpen, K::CaseNotClosed]),
            "Research"
        );
        assert_eq!(label("Closed", S::Reopen, &[]), "Closed · needs attention");
        assert_eq!(label("Closed", S::Final, &[]), "Closed");
        assert_eq!(label("Paused", S::Draft, &[]), "Paused");
        assert_eq!(phase("Active", None, None), "Status unavailable");
    }
}
