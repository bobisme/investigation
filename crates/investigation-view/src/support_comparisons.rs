//! Percent comparisons explicitly printed in a conclusion's cited text rows.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    case::{Case, header, kind_of},
    citation::Citation,
    json::J,
};

#[derive(PartialEq, Serialize)]
struct Percent<'a> {
    text: &'a str,
    value: f64,
}

struct QuotedRow<'a> {
    name: &'a str,
    values: Vec<Percent<'a>>,
}

/// Admits column-aligned logs whose rows are a name followed by labeled,
/// signed percentages. Reads the recorded values without choosing a baseline.
fn percent_row(line: &str) -> Option<(Vec<&str>, QuotedRow<'_>)> {
    fn identifier(token: &str) -> bool {
        token.bytes().any(|b| b.is_ascii_alphabetic())
            && token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }

    let line = line.trim();
    let boundary = line.find([' ', '\t'])?;
    let (name, rest) = line.split_at(boundary);
    // A column break separates the row name from the labeled measurements.
    // A sentence that merely mentions signed percentages is not a data row.
    if !identifier(name) || !(rest.starts_with("  ") || rest.starts_with('\t')) {
        return None;
    }
    let mut tokens = rest.split_ascii_whitespace();
    let mut columns = Vec::new();
    let mut values = Vec::new();
    while let Some(column) = tokens.next() {
        let value = tokens.next()?;
        if !identifier(column) || columns.contains(&column) {
            return None;
        }
        values.push(Percent {
            text: value,
            value: percent_value(value)?,
        });
        columns.push(column);
    }
    (columns.len() >= 2).then_some((columns, QuotedRow { name, values }))
}

fn percent_value(text: &str) -> Option<f64> {
    let number = text.strip_suffix('%')?;
    let unsigned = number.strip_prefix(['+', '-'])?;
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let valid = unsigned.split_once('.').map_or_else(
        || digits(unsigned),
        |(whole, fraction)| digits(whole) && digits(fraction),
    );
    if !valid {
        return None;
    }
    let value: f64 = number.parse().ok()?;
    // Reject values that cannot be plotted, including a nonzero decimal
    // that is too small for a finite chart coordinate to distinguish from zero.
    (value.is_finite() && (value != 0.0 || unsigned.bytes().all(|b| matches!(b, b'0' | b'.'))))
        .then_some(value)
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct GroupKey<'a> {
    source: &'a str,
    source_revision: u64,
    artifact: &'a str,
    artifact_revision: u64,
    run: Option<(&'a str, u64)>,
    columns: Vec<&'a str>,
}

struct Row<'a> {
    quoted: QuotedRow<'a>,
    observation: &'a str,
    revision: u64,
}

struct Group<'a> {
    source_name: String,
    rows: BTreeMap<u64, Row<'a>>,
    conflicted: bool,
}

impl<'a> Group<'a> {
    fn insert(&mut self, line: u64, row: Row<'a>) {
        if let Some(previous) = self.rows.get(&line) {
            self.conflicted |= previous.quoted.name != row.quoted.name
                || previous.quoted.values != row.quoted.values;
        } else {
            self.rows.insert(line, row);
        }
    }

    fn view(self, key: GroupKey<'_>) -> Option<Value> {
        let mut names = BTreeSet::new();
        if self.conflicted || self.rows.values().any(|row| !names.insert(row.quoted.name)) {
            return None;
        }
        let rows: Vec<_> = self.rows.into_iter().map(|(line, row)| {
            json!({
                "name": row.quoted.name, "line": line, "values": row.quoted.values, "route": row.observation,
                "observation": {"id": row.observation, "revision": row.revision, "route": row.observation},
            })
        }).collect();
        Some(json!({
            "source": {"id": key.source, "revision": key.source_revision, "name": self.source_name, "route": key.source},
            "artifact": {"id": key.artifact, "revision": key.artifact_revision},
            "unit": "%", "columns": key.columns, "rows": rows,
        }))
    }
}

/// Every cell must come from the pinned revision of a directly cited
/// observation and from a whole, verified line in a retained excerpt.
/// Only identical artifacts, source revisions, run refs and columns share a
/// chart. Repeat labels at different lines make the series ambiguous.
pub(crate) fn from_support(case: &Case<'_>, support: &Value) -> Vec<Value> {
    let mut groups = BTreeMap::new();
    for reference in support.arr() {
        let Some((observation, revision)) = record_ref(reference) else {
            continue;
        };
        let Some(shown) = case.rec(observation) else {
            continue;
        };
        if kind_of(observation) != "obs"
            || header(Some(shown)).at("revision").as_u64() != Some(revision)
            || shown.path(&["effective_status", "state"]) != "active"
            || shown.path(&["measurement_validity", "state"]) != "valid"
            || shown.path(&["measurement_validity", "disagreement"]) == true
        {
            continue;
        }
        let body = case.body(observation);
        let run = body.at("run_ref");
        let run = if run.is_null() {
            None
        } else if let Some(pinned) = record_ref(run) {
            Some(pinned)
        } else {
            continue;
        };
        let Some(artifact) = record_ref(body.path(&["basis", "artifact_ref"])) else {
            continue;
        };
        if shown.path(&["freshness", "state"]) != "current" {
            continue;
        }
        for (index, citation) in std::iter::once(shown.at("citation"))
            .chain(shown.at("more_citations").arr())
            .enumerate()
        {
            let key = if index == 0 {
                observation.to_owned()
            } else {
                format!("{observation}#{index}")
            };
            let Some(read) = case.d.excerpts.get(&key) else {
                continue;
            };
            let Some(passage) = verified_rows(citation, read, artifact, run) else {
                continue;
            };
            let Passage {
                key,
                source_name,
                start,
                rows,
            } = passage;
            if case.rec(key.source).is_none() {
                continue;
            }
            let group = groups.entry(key).or_insert_with(|| Group {
                source_name,
                rows: BTreeMap::new(),
                conflicted: false,
            });
            for (line, quoted) in (start..).zip(rows) {
                group.insert(
                    line,
                    Row {
                        quoted,
                        observation,
                        revision,
                    },
                );
            }
        }
    }
    groups
        .into_iter()
        .filter_map(|(key, group)| group.view(key))
        .collect()
}

fn record_ref(reference: &Value) -> Option<(&str, u64)> {
    Some((reference.rid()?, reference.at("revision").as_u64()?))
}

struct Passage<'a> {
    key: GroupKey<'a>,
    source_name: String,
    start: u64,
    rows: Vec<QuotedRow<'a>>,
}

fn verified_rows<'a>(
    value: &Value,
    read: &'a Value,
    artifact: (&'a str, u64),
    run: Option<(&'a str, u64)>,
) -> Option<Passage<'a>> {
    let citation = Citation::from_value(value, None)?;
    let (source, source_revision) = record_ref(read.at("source"))?;
    let source_name = citation.source.as_ref()?;
    if citation.bytes_state.is_some()
        || citation.quote_state != "verified"
        || citation
            .selector
            .as_ref()
            .is_none_or(|s| s.kind != "text_lines" || s.validation != "verified")
        || citation.artifact.as_deref()? != artifact.0
        || record_ref(read.at("artifact"))? != artifact
        || source_name.id != source
        || read.get("ok").is_some_and(|ok| ok != true)
        || read.path(&["evidentiary_use", "state"]) != "in_use"
    {
        return None;
    }
    let span = citation.lines?;
    let quote = citation.quote.as_deref()?;
    let mut text = read.path(&["excerpt", "text"]).s()?.lines();
    if span.start == 0 || !text.clone().eq(quote.lines()) {
        return None;
    }
    let (columns, row) = percent_row(text.next()?)?;
    let mut rows = vec![row];
    for line in text {
        let (labels, row) = percent_row(line)?;
        if labels != columns {
            return None;
        }
        rows.push(row);
    }
    if span.end.checked_sub(span.start)? != u64::try_from(rows.len() - 1).ok()? {
        return None;
    }
    Some(Passage {
        key: GroupKey {
            source,
            source_revision,
            artifact: artifact.0,
            artifact_revision: artifact.1,
            run,
            columns,
        },
        source_name: citation.source_label(crate::citation::Style::Prose),
        start: span.start,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, Reads, build};

    fn add_observation(reads: &mut Reads, id: &str, artifact: &str, first: u64, quote: &str) {
        let last = first + quote.lines().count() as u64 - 1;
        reads.records.insert("src-a".into(), json!({}));
        reads.records.insert(
            id.into(),
            json!({
                "citation": {
                    "artifact": artifact, "lines": {"start": first, "end": last},
                    "quote": quote, "quote_state": "verified",
                    "selector": {"type": "text_lines", "validation": "verified"},
                    "source": {"id": "src-a", "name": "sweep.txt"},
                },
                "effective_status": {"state": "active"},
                "freshness": {"state": "current"},
                "measurement_validity": {"state": "valid"},
                "record": {"header": {"revision": 1}, "body": {
                    "basis": {"artifact_ref": {"id": artifact, "revision": 1}},
                    "value": {"kind": "text", "statement": "A regression reached +900%."},
                }},
            }),
        );
        reads.excerpts.insert(
            id.into(),
            json!({
                "artifact": {"id": artifact, "revision": 1},
                "source": {"id": "src-a", "revision": 1},
                "evidentiary_use": {"state": "in_use"},
                "excerpt": {"text": format!("{quote}\n")},
            }),
        );
    }

    fn support(ids: &[&str]) -> Value {
        Value::Array(
            ids.iter()
                .map(|id| json!({"id": id, "revision": 1}))
                .collect(),
        )
    }

    #[test]
    fn the_conclusion_shows_only_direct_verified_support_with_exact_values_and_lines() {
        let mut reads = Reads::default();
        add_observation(
            &mut reads,
            "obs-a",
            "art-a",
            29,
            "module-package  bone +0.338%  aa -0.029%\ntransfer-ledger  bone +0.575%  aa -0.001%",
        );
        add_observation(
            &mut reads,
            "obs-b",
            "art-a",
            1,
            "steering  bone -1.746%  aa -0.000000000000005%",
        );
        add_observation(
            &mut reads,
            "obs-c",
            "art-a",
            2,
            "unrelated  bone +99%  aa +1%",
        );
        add_observation(
            &mut reads,
            "obs-d",
            "art-b",
            29,
            "module-package  bone +2.300%  aa -0.000%",
        );
        reads.records.insert(
            "concl-a".into(),
            json!({"record": {"header": {"revision": 1}, "body": {
                "statement": "The gate was +0.3%.", "would_change": ["A repeat under +0.3%"],
                "support_refs": support(&["obs-a", "obs-b", "obs-a", "obs-d"]),
                "contradiction_refs": support(&["obs-c"]),
            }}}),
        );
        let view = build(&reads, &Options::default());
        let comparisons = view.records["concl-a"]["comparisons"].as_array().unwrap();
        assert_eq!(comparisons.len(), 2);
        let first = &comparisons[0];
        assert_eq!(first["columns"], json!(["bone", "aa"]));
        assert_eq!(first["unit"], "%");
        assert_eq!(first["source"]["route"], "src-a");
        assert!(first.get("threshold").is_none());
        assert_eq!(first["rows"].as_array().unwrap().len(), 3);
        assert_eq!(first["rows"][0]["line"], 1);
        assert_eq!(first["rows"][0]["route"], "obs-b");
        assert_eq!(first["rows"][0]["values"][1]["text"], "-0.000000000000005%");
        assert_eq!(first["rows"][0]["values"][1]["value"], -0.000000000000005);
        assert_eq!(first["rows"][1]["line"], 29);
        assert_eq!(first["rows"][2]["line"], 30);
        assert_eq!(comparisons[1]["rows"][0]["values"][1]["text"], "-0.000%");
    }

    #[test]
    fn different_runs_stay_separate_and_repeated_names_within_one_run_are_ambiguous() {
        let mut reads = Reads::default();
        add_observation(
            &mut reads,
            "obs-a",
            "art-a",
            1,
            "workload  bone +1%  aa +0%",
        );
        add_observation(
            &mut reads,
            "obs-b",
            "art-a",
            2,
            "workload  bone +2%  aa +0%",
        );
        let support = support(&["obs-a", "obs-b"]);
        assert!(from_support(&Case::new(&reads, ""), &support).is_empty());
        for (obs, run) in [("obs-a", "run-a"), ("obs-b", "run-b")] {
            reads.records.get_mut(obs).unwrap()["record"]["body"]["run_ref"] =
                json!({"id": run, "revision": 1});
        }
        let comparisons = from_support(&Case::new(&reads, ""), &support);
        assert_eq!(comparisons.len(), 2);
        assert_eq!(comparisons[0]["rows"][0]["line"], 1);
        assert_eq!(comparisons[1]["rows"][0]["line"], 2);
    }

    #[test]
    fn never_uses_prose_partial_unverified_or_unpinned_evidence() {
        for line in [
            "workload bone +1% aa +0%",
            "workload  bone +1%  aa +0% under the gate",
            "workload  bone 1%  aa +0%",
            "workload  bone +1ms  aa +0%",
            "workload  bone +1%  bone +0%",
            "workload  bone +1e2%  aa +0%",
            "workload  bone +NaN%  aa +0%",
        ] {
            assert!(percent_row(line).is_none(), "{line}");
        }
        let mut original = Reads::default();
        add_observation(
            &mut original,
            "obs-a",
            "art-a",
            1,
            "workload  bone +1%  aa +0%",
        );
        let support = support(&["obs-a"]);
        assert_eq!(from_support(&Case::new(&original, ""), &support).len(), 1);
        let patches: [fn(&mut Value, &mut Value); 7] = [
            |shown, _| shown["record"]["header"]["revision"] = json!(2),
            |shown, _| shown["citation"]["quote_state"] = json!("ambiguous"),
            |shown, _| shown["citation"]["bytes_state"] = json!("withdrawn"),
            |shown, _| shown["measurement_validity"]["disagreement"] = json!(true),
            |shown, _| shown["citation"]["lines"]["end"] = json!(2),
            |_, read| read["excerpt"]["text"] = json!("prefix workload  bone +1%  aa +0%"),
            |_, read| read["artifact"]["revision"] = json!(2),
        ];
        for patch in patches {
            let mut reads = original.clone();
            patch(
                reads.records.get_mut("obs-a").unwrap(),
                reads.excerpts.get_mut("obs-a").unwrap(),
            );
            assert!(from_support(&Case::new(&reads, ""), &support).is_empty());
        }
    }
}
