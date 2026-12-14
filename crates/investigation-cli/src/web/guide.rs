//! Optional editorial copy for the web viewer. Never passed to case reads,
//! reports, or the store. Only the verified case supplies the review label.
use std::{collections::BTreeMap, fmt::Write as _, fs::File, io::Read, path::Path};

use investigation_core::{
    classification::{AudiencePolicy, Classifier, Field},
    identity::{Id, Kind},
    state::State,
    wire::{ErrorCode, Failure},
};
use serde::Deserialize;

use super::{Server, escape_html as esc, open_store, picker};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Guide {
    goal: String,
    #[serde(default)]
    terms: Vec<(String, String)>,
    topics: Vec<Topic>,
    #[serde(skip)]
    index: BTreeMap<Id, (usize, usize)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Topic {
    title: String,
    context: String,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    case: Id,
    head_hash: String,
    record: Id,
    heading: Option<String>,
    #[serde(default)]
    finding_headings: BTreeMap<Id, String>,
    outcome: String,
    text: String,
    #[serde(default)]
    highlight: bool,
    comparison: Option<Comparison>,
}

/// Just two like-for-like numbers from the pinned source. No inferred
/// units, direction of improvement, or calculation of a speedup.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Comparison {
    caption: String,
    values: [(String, f64); 2],
}

impl Comparison {
    fn render(&self, html: &mut String) {
        let max = self.values[0].1.max(self.values[1].1);
        if max <= 0.0 || self.values.iter().any(|(_, n)| *n < 0.0) {
            return;
        }
        let _ = write!(
            html,
            "<figure><figcaption>{}</figcaption>",
            esc(&self.caption)
        );
        for (label, value) in &self.values {
            let _ = write!(
                html,
                r#"<div><span>{}</span><meter aria-hidden="true" value="{value}" max="{max}"></meter><b>{value}</b></div>"#,
                esc(label)
            );
        }
        html.push_str("</figure>");
    }
}

impl Guide {
    pub(super) fn load(path: &Path) -> Result<Self, Failure> {
        let invalid = |reason: String| {
            Failure::new(
                ErrorCode::InvalidInput,
                format!("Cannot load reading guide: {reason}"),
            )
            .at("--reading-guide")
        };
        if !path.is_file() {
            return Err(invalid("expected a regular file".into()));
        }
        let file = File::open(path).map_err(|e| invalid(e.to_string()))?;
        if !file
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 1_048_576)
        {
            return Err(invalid("expected a regular file of at most 1 MiB".into()));
        }
        let mut guide: Self =
            serde_json::from_reader(file.take(1_048_576)).map_err(|e| invalid(e.to_string()))?;
        for (i, topic) in guide.topics.iter().enumerate() {
            for (j, entry) in topic.entries.iter().enumerate() {
                if entry.case.kind() != Kind::Case
                    || guide.index.insert(entry.case, (i, j)).is_some()
                {
                    return Err(invalid(format!(
                        "expected a unique case ID, got {}",
                        entry.case
                    )));
                }
            }
        }
        Ok(guide)
    }

    fn entry(&self, case: Id) -> Option<(&Topic, &Entry)> {
        let &(i, j) = self.index.get(&case)?;
        let topic = &self.topics[i];
        Some((topic, &topic.entries[j]))
    }

    // A cached visibility decision applies only to this head and source.
    pub(super) fn citation(&self, case: Id) -> Option<(&str, Id)> {
        let (_, entry) = self.entry(case)?;
        Some((&entry.head_hash, entry.record))
    }

    pub(super) fn status(&self, case: Id, head: &str, state: &State) -> Option<&'static str> {
        let (_, entry) = self.entry(case)?;
        if entry.head_hash != head || !picker::progress_visible(state) {
            return None;
        }
        let classifier = Classifier::new(state);
        let policy = AudiencePolicy::default();
        for id in [case, entry.record] {
            let record = state.current(id)?;
            if ![Field::Metadata, Field::Title, Field::Summary]
                .into_iter()
                .all(|f| classifier.may_show(record, f, &policy))
            {
                return None;
            }
        }
        let r = state.current(entry.record)?;
        match entry.record.kind() {
            Kind::Conclusion
                if matches!(
                    r.body["status"].as_str(),
                    Some("candidate" | "review_ready" | "validated")
                ) =>
            {
                Some(picker::preview_status(state, r))
            }
            Kind::Case if entry.record == case => Some("Case"),
            Kind::Question => Some("Question"),
            Kind::Assessment => Some("Assessment"),
            Kind::Observation if r.body["retracted"] != true && r.body["status"] != "retracted" => {
                Some("Observation")
            }
            _ => None,
        }
    }

    pub(super) fn case_intro(&self, server: &Server, case: Id) -> Option<String> {
        let (topic, entry) = self.entry(case)?;
        let replay = open_store(server).ok()?.case(case).ok()?;
        let head = replay.snapshot.head_hash.as_str();
        let status = self.status(case, head, &replay.state)?;
        let mut html = format!(
            r##"<template id="guide-note" data-head="{head}" data-heading="{}"><aside class="guide-note">
            <div class="guide-label"><strong>{}</strong> · Reading guide · <a href="/cases/#guide-{case}">{}</a></div>
            <p>{}</p>"##,
            esc(entry.heading.as_deref().unwrap_or_default()),
            esc(&entry.outcome),
            esc(&topic.title),
            esc(&entry.text)
        );
        if let Some(comparison) = &entry.comparison {
            comparison.render(&mut html);
        }
        let _ = write!(
            html,
            r##"<div class="guide-credit"><a href="#{}">View source →</a> · {status} · {}</div>
            <details class="guide-background"><summary>Background and original question</summary>
            <p>{}</p><p><strong>Original question</strong> {}</p>"##,
            entry.record,
            entry.record,
            esc(&topic.context),
            esc(replay.state.current(case)?.body["title"].as_str()?)
        );
        if !self.terms.is_empty() {
            html.push_str("<details><summary>Terms explained</summary>");
            self.term_list(&mut html);
            html.push_str("</details>");
        }
        html.push_str("</details></aside>");
        for (id, label) in &entry.finding_headings {
            if matches!(id.kind(), Kind::Conclusion | Kind::Decision)
                && replay.state.current(*id).is_some_and(|r| {
                    Classifier::new(&replay.state).may_show(
                        r,
                        Field::Title,
                        &AudiencePolicy::default(),
                    )
                })
            {
                let _ = write!(
                    html,
                    r#"<span hidden data-finding="{id}">{}</span>"#,
                    esc(label)
                );
            }
        }
        html.push_str("</template>");
        Some(html)
    }

    fn term_list(&self, html: &mut String) {
        html.push_str("<dl>");
        for (term, meaning) in &self.terms {
            let _ = write!(html, "<dt>{}</dt><dd>{}</dd>", esc(term), esc(meaning));
        }
        html.push_str("</dl>");
    }

    /// Rows arrive newest first. Uncovered cases still have their ordinary
    /// rows, including when a guide belongs to a different workspace.
    pub(super) fn render<'a>(
        &self,
        rows: impl Iterator<Item = (Id, &'a str, Option<&'static str>)>,
    ) -> String {
        let mut current = BTreeMap::new();
        let mut recent = Vec::new();
        let mut uncovered = Vec::new();
        for (case, title, status) in rows {
            if let Some(label) = status {
                current.insert(case, label);
                if recent.len() < 3 && !self.entry(case).is_some_and(|(_, e)| e.highlight) {
                    recent.push(case);
                }
            } else {
                uncovered.push((case, title));
            }
        }
        let total = current.len() + uncovered.len();
        if current.is_empty() {
            return "<p>No guide entries match the current cases. Showing the case list.</p>"
                .into();
        }
        let mut html = format!(
            r##"<section id="guide" aria-label="Reading guide">
        <nav><span>Reading guide · {} of {total} cases</span><a href="#all-cases">Browse all {total} cases ↓</a></nav>
        <h2>{}</h2><p class="origin">Interpretations of selected evidence. Follow a source for the original finding and its limits.</p>"##,
            current.len(),
            esc(&self.goal)
        );
        if !uncovered.is_empty() {
            let _ = write!(
                html,
                "<details class=\"uncovered\"><summary>New or missing from this guide ({})</summary>",
                uncovered.len()
            );
            for (case, title) in uncovered {
                let _ = write!(
                    html,
                    r#"<a class="recent" href="/case/{case}/"><bdi>{}</bdi> · {case}</a>"#,
                    esc(title)
                );
            }
            html.push_str("</details>");
        }
        for e in self
            .topics
            .iter()
            .flat_map(|t| &t.entries)
            .filter(|e| e.highlight && current.contains_key(&e.case))
            .take(4)
        {
            let _ = write!(
                html,
                r##"<a class="highlight" href="#guide-{}"><strong>{}</strong><span>{} <small>{} ↘</small></span></a>"##,
                e.case,
                esc(&e.outcome),
                esc(&e.text),
                current[&e.case]
            );
        }
        if !self.terms.is_empty() {
            html.push_str("<details class=\"terms\"><summary>Terms explained</summary>");
            self.term_list(&mut html);
            html.push_str("</details>");
        }
        if !recent.is_empty() {
            html.push_str("<h3>Other recent updates</h3>");
        }
        for case in recent {
            if let Some((topic, e)) = self.entry(case) {
                let _ = write!(
                    html,
                    r##"<a class="recent" href="#guide-{case}"><strong>{}</strong> {} ↘</a>"##,
                    esc(&topic.title),
                    esc(&e.text)
                );
            }
        }
        html.push_str("<h3>Explore by topic</h3>");
        for topic in &self.topics {
            let count = topic
                .entries
                .iter()
                .filter(|e| current.contains_key(&e.case))
                .count();
            if count == 0 {
                continue;
            }
            let _ = write!(
                html,
                r#"<details class="story"><summary><b>{}</b> <small>({count})</small></summary><p class="context">{}</p>"#,
                esc(&topic.title),
                esc(&topic.context)
            );
            for e in &topic.entries {
                let Some(status) = current.get(&e.case) else {
                    continue;
                };
                let case = e.case;
                let _ = write!(
                    html,
                    r#"<article id="guide-{case}" tabindex="-1"><strong>{}</strong><div><p>{}</p>"#,
                    esc(&e.outcome),
                    esc(&e.text),
                );
                if let Some(comparison) = &e.comparison {
                    comparison.render(&mut html);
                }
                let _ = write!(
                    html,
                    r#"<a href="/case/{case}/">Read case · {case}</a> <a href="/case/{case}/#{}">Source · {}</a> <small>{status}</small></div></article>"#,
                    e.record, e.record
                );
            }
            html.push_str("</details>");
        }
        html.push_str("</section>");
        html
    }
}
