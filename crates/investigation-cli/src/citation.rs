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

/// The citation an item carries, read back with its `source_title`.
fn of_item(item: &Value) -> Option<Citation> {
    if !item["citation"].is_object() {
        return None;
    }
    Citation::from_value(&item["citation"], item["source_title"].as_str())
}

/// The cite line of one evidence item: `"FILE" line N "QUOTE"`, with FILE
/// its source as citations name it. Only for current evidence in use with a
/// verified quote, or a verified line selector without a quote, whose span
/// was located in the source bytes; any other citation stays with its item,
/// which states why it is not current.
pub(crate) fn cite(item: &Value) -> Option<String> {
    use investigation_core::authored_text::quote;
    let current = item["freshness"]["effective"]
        .as_str()
        .or_else(|| item["freshness"]["state"].as_str())
        == Some("current");
    if !current || item["evidentiary_use"]["state"] != "in_use" {
        return None;
    }
    let citation = of_item(item)?;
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

/// The `citations` section of a brief: one cite line per evidence item that
/// has one, in the order the evidence is listed. It is filled before the
/// evidence, so every quote and line fits even when evidence items do not.
pub(crate) fn section(evidence: &[Value]) -> Vec<Value> {
    evidence
        .iter()
        .filter_map(|item| {
            let span = &item["citation"];
            let mut entry = json!({
                "observation": item["id"].clone(),
                "lines": span["lines"].clone(),
                "cite": cite(item)?,
                "content_trust": "untrusted_evidence",
            });
            if span["bytes"].is_object() {
                entry["bytes"] = span["bytes"].clone();
            }
            Some(entry)
        })
        .collect()
}

/// The brief `citation` of every Observation `brief` can list, keyed by its
/// ID.
pub(crate) fn citations(
    store: &Store,
    replay: &CaseReplay,
    today: Option<&State>,
) -> BTreeMap<Id, Value> {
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
        .filter(|(_, citation)| {
            citation.quote.is_some() || citation.lines.is_some() || citation.bytes.is_some()
        })
        .map(|(id, citation)| (id, citation.brief_value()))
        .collect()
}

/// The citation of one Observation that `show` and `explain` print, with
/// the ID `source read` takes for its lines; `None` for any other record,
/// an attributed assertion, or content the default audience may not see.
pub(crate) fn of_record(
    store: &Store,
    state: &State,
    today: Option<&State>,
    record: &Record,
) -> Option<Citation> {
    if record.header.id.kind() != Kind::Observation || record.body["basis"]["kind"] != "source" {
        return None;
    }
    let classifier = Classifier::new(today.unwrap_or(state));
    if !classifier.may_show(record, Field::Content, &AudiencePolicy::default()) {
        return None;
    }
    let ids = [record.header.id];
    let mut citation = investigation_render::citation::citations(store, state, today, Some(&ids))
        .remove(&record.header.id)?;
    citation.read_id = read_id(state, &citation);
    Some(citation)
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

/// The text lines of one brief citation: the state and location, then the
/// quote.
pub(crate) fn text_lines(item: &Value) -> Vec<String> {
    use investigation_core::authored_text::{AUTHORED_DATA, UNTRUSTED_EVIDENCE, quoted};
    let Some(citation) = of_item(item) else {
        return Vec::new();
    };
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
