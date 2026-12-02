//! The citation of each Observation the CLI shows: in a brief, in `show`
//! and in `explain` (bn-1sob). The facts come from
//! `investigation_render::citation::citations`, the wording from
//! `investigation_view::citation`, so every surface cites alike: the source
//! file, the lines (or bytes) of its quote, the exact recorded quote and the
//! quote state the core recorded.
//!
//! The quote state is shown exactly as recorded, in plain words; only
//! `verified` means the core found the quote in the retained bytes. A line
//! span is given only for a verified quote or a verified `text_lines`
//! selector, located in the same bytes (see
//! `investigation_store::store::cited_lines`). Content that the effective
//! classification hides is never shown or read: such an Observation gets no
//! citation.

use std::collections::BTreeMap;

use investigation_core::{
    brief_select,
    classification::{AudiencePolicy, Classifier, Field},
    identity::{Id, Kind},
    state::{Record, State},
};
use investigation_render::citation::{Citation, Style};
use investigation_store::{Store, journal::CaseReplay};
use serde_json::{Value, json};

/// How to cite, stated once at the top of a brief that shows citations.
pub(crate) const GUIDE: &str = "Cite each quote alone, exactly as its cite line prints it. Never merge lines into a range or list.";

/// The citations an item carries, read back with its `source_title`: its
/// `citation`, then each of `more_citations`, one per quoted passage in
/// order (ADR 0034).
fn of_item(item: &Value) -> Vec<Citation> {
    if !item["citation"].is_object() {
        return Vec::new();
    }
    std::iter::once(&item["citation"])
        .chain(item["more_citations"].as_array().into_iter().flatten())
        .filter_map(|value| Citation::from_value(value, item["source_title"].as_str()))
        .collect()
}

/// The cite line of one citation of an evidence item: `"FILE" line N
/// "QUOTE"`, with FILE its source as citations name it. Only for current
/// evidence in use with a verified quote, or a verified line selector
/// without a quote, whose span was located in the source bytes; any other
/// citation stays with its item, which states why it is not current.
fn cite(item: &Value, citation: &Citation) -> Option<String> {
    use investigation_core::authored_text::quote;
    let current = item["freshness"]["effective"]
        .as_str()
        .or_else(|| item["freshness"]["state"].as_str())
        == Some("current");
    if !current || item["evidentiary_use"]["state"] != "in_use" {
        return None;
    }
    item["source_title"].as_str()?;
    let at = citation
        .lines
        .or(citation.bytes)
        .and_then(|_| citation.place(Style::Text))?;
    let source = citation.source_label(Style::Text);
    match (citation.quote_state.as_str(), citation.quote.as_deref()) {
        ("verified", Some(exact)) => Some(format!("{source} {at} {}", quote(exact))),
        ("not_applicable", None) => Some(format!("{source} {at}")),
        _ => None,
    }
}

/// The `citations` section of a brief: one cite line per quoted passage of
/// each evidence item that has one (ADR 0034), in the order the evidence is
/// listed. It is filled before the evidence, so every quote and line fits
/// even when evidence items do not.
pub(crate) fn section(evidence: &[Value]) -> Vec<Value> {
    evidence
        .iter()
        .flat_map(|item| {
            of_item(item)
                .into_iter()
                .filter_map(|citation| {
                    let mut entry = json!({
                        "observation": item["id"].clone(),
                        "lines": json!(citation.lines),
                        "cite": cite(item, &citation)?,
                        "content_trust": "untrusted_evidence",
                    });
                    if let Some(bytes) = citation.bytes {
                        entry["bytes"] = json!(bytes);
                    }
                    Some(entry)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The brief citations of every Observation `brief` can list, keyed by its
/// ID: one per quoted passage, in order (ADR 0034). An item carries the
/// first as `citation` and the rest as `more_citations`.
pub(crate) fn citations(
    store: &Store,
    replay: &CaseReplay,
    today: Option<&State>,
) -> BTreeMap<Id, Vec<Value>> {
    let state = &replay.state;
    let classifier = Classifier::new(today.unwrap_or(state));
    let policy = AudiencePolicy::default();
    let ids: Vec<Id> = brief_select::evidence(state)
        .into_iter()
        .filter(|record| record.header.id.kind() == Kind::Observation)
        .filter(|record| may_cite(&record.body))
        .filter(|record| classifier.may_show(record, Field::Content, &policy))
        .map(|record| record.header.id)
        .collect();
    if ids.is_empty() {
        return BTreeMap::new();
    }
    investigation_render::citation::citations(store, state, today, Some(&ids))
        .into_iter()
        // Nothing to cite by line or by quote.
        .filter(|(_, citations)| {
            citations.iter().any(|citation| {
                citation.quote.is_some() || citation.lines.is_some() || citation.bytes.is_some()
            })
        })
        .map(|(id, citations)| (id, citations.iter().map(Citation::brief_value).collect()))
        .collect()
}

/// The citations of one Observation that `show` and `explain` print, one
/// per quoted passage in order (ADR 0034), each with the ID `source read`
/// takes for its lines; empty for any other record, an attributed
/// assertion, or content the default audience may not see.
pub(crate) fn of_record(
    store: &Store,
    state: &State,
    today: Option<&State>,
    record: &Record,
) -> Vec<Citation> {
    if record.header.id.kind() != Kind::Observation || record.body["basis"]["kind"] != "source" {
        return Vec::new();
    }
    let classifier = Classifier::new(today.unwrap_or(state));
    if !classifier.may_show(record, Field::Content, &AudiencePolicy::default()) {
        return Vec::new();
    }
    let ids = [record.header.id];
    let mut citations = investigation_render::citation::citations(store, state, today, Some(&ids))
        .remove(&record.header.id)
        .unwrap_or_default();
    for citation in &mut citations {
        citation.read_id = read_id(state, citation);
    }
    citations
}

/// The ID `source read` takes to print a citation's lines: the source when
/// `source read SRC` reads the cited artifact (or the text derivative a
/// cited original reads through), so the reader names the file they know;
/// otherwise the artifact.
fn read_id(state: &State, citation: &Citation) -> Option<String> {
    let artifact = citation.artifact.clone()?;
    let Some(source) = citation.source.as_ref() else {
        return Some(artifact);
    };
    let Ok(read) = crate::shortcuts::resolve_text_artifact(&source.id, state) else {
        return Some(artifact);
    };
    let reads_it = read.to_string() == artifact
        || state.current(read).is_some_and(|derivative| {
            derivative.body["transforms"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|transform| transform["input"]["id"].as_str() == Some(artifact.as_str()))
        });
    Some(if reads_it {
        source.id.clone()
    } else {
        artifact
    })
}

/// Whether a stored Observation body can have a brief citation: a source
/// basis with a recorded quote or a line selector. Checked before the body
/// is decoded, so a case of unquoted measurements costs no decoding.
fn may_cite(body: &Value) -> bool {
    let basis = &body["basis"];
    basis["kind"] == "source"
        && (basis["text_quote"]["exact"].is_string()
            || basis["selector"]["selector"]["type"] == "text_lines")
}

/// The text lines `show` prints for a citation: what it cites, in plain
/// words, then the read that prints the cited lines, when one can run.
pub(crate) fn show_lines(citation: &Citation, read_prefix: &[String]) -> Vec<String> {
    let mut out = vec![format!("cites {}", citation.cite(Style::Text))];
    if let Some(args) = citation.read_args() {
        let mut argv = read_prefix.to_vec();
        argv.extend(args);
        out.push(format!("read: {}", crate::display_argv(&argv)));
    }
    out
}

/// The text lines of an item's brief citations, one passage after another
/// (ADR 0034): each one's state and location, then its quote.
pub(crate) fn text_lines(item: &Value) -> Vec<String> {
    of_item(item)
        .iter()
        .flat_map(|citation| citation_lines(item, citation))
        .collect()
}

fn citation_lines(item: &Value, citation: &Citation) -> Vec<String> {
    use investigation_core::authored_text::{AUTHORED_DATA, UNTRUSTED_EVIDENCE, quoted};
    let mut head = vec!["citation".to_owned()];
    let state = citation.quote_state.as_str();
    if citation.quote.is_some() || state != "not_applicable" {
        head.push(format!("quote {state}"));
    }
    match citation.lines.or(citation.bytes) {
        Some(_) => head.extend(citation.place(Style::Text)),
        None => {
            if let Some(reason) = &citation.lines_unavailable {
                head.push(format!("line not located: {reason}"));
            }
        }
    }
    // A citation of a record that is no longer current, or no longer in
    // evidentiary use, says so on the same line.
    if let Some(freshness) = item["freshness"]["effective"]
        .as_str()
        .or_else(|| item["freshness"]["state"].as_str())
        .filter(|state| *state != "current")
    {
        head.push(format!("freshness {freshness}"));
    }
    if let Some(usage) = item["evidentiary_use"]["state"]
        .as_str()
        .filter(|state| *state != "in_use")
    {
        head.push(format!("use {usage}"));
    }
    // The source to cite: the item's own source title, or standard input
    // and a name two sources share, by ID.
    if let Some(source) = citation.source.as_ref() {
        if source.standard_input || source.disambiguate {
            head.push(format!("source {}", citation.source_label(Style::Text)));
        } else {
            head.push(quoted("source", AUTHORED_DATA, &source.name));
        }
    }
    let mut out = vec![
        head.into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("  "),
    ];
    if let Some(quote) = &citation.quote {
        out.push(quoted("quote", UNTRUSTED_EVIDENCE, quote));
    }
    out
}
