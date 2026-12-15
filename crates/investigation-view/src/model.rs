//! The record screens of the view: one entry per record, each a list of
//! labelled blocks. Ports the prototype's `AppModel` record methods.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

use crate::{
    case::{Case, kind_of},
    citation::{Citation, Style},
    json::{J, NULL, dedupe, dumps, obj, pystr},
    names::{gap_heading, grid_label, plain_gap, short_name, stall_info, subjects},
    text::{capitalize, id_spans, shell_quote},
    vocab::{CHOICE_NOTE, GRID_NOTE, OPT_OUT, gap_badge, lead},
};

pub(crate) struct Model<'a> {
    pub(crate) c: Case<'a>,
    pub(crate) gap_ids: HashMap<String, String>,
    pub(crate) records: BTreeMap<String, Value>,
}

/// `{"t": "text", "h": h, "v": v}` when `v` is something.
pub(crate) fn text(h: &str, v: &Value) -> Option<Value> {
    v.truthy().then(|| json!({"t": "text", "h": h, "v": v}))
}

pub(crate) fn text_s(h: &str, v: Option<String>) -> Option<Value> {
    text(h, &v.map_or(Value::Null, Value::String))
}

/// A bullet list of the values that are something.
pub(crate) fn items(h: &str, values: Vec<Value>) -> Option<Value> {
    let values: Vec<Value> = values.into_iter().filter(J::truthy).collect();
    (!values.is_empty()).then(|| json!({"t": "list", "h": h, "v": values}))
}

pub(crate) fn items_of(h: &str, values: &Value) -> Option<Value> {
    items(h, values.arr().to_vec())
}

pub(crate) fn derived(h: Option<&str>, v: impl Into<Value>, note: &str) -> Value {
    json!({"t": "derived", "h": h, "v": v.into(), "note": note})
}

// Let the overview reuse the record's exact wording and visibility rules.
// Display headings are prose and must not double as field identifiers.
fn overview(block: Option<Value>, role: &str) -> Option<Value> {
    with(block, vec![("overview", json!(role))])
}

fn with(block: Option<Value>, pairs: Vec<(&str, Value)>) -> Option<Value> {
    block.map(|mut block| {
        for (key, value) in pairs {
            block[key] = value;
        }
        block
    })
}

/// The recorded level from show, which defaults to not assessed.
pub(crate) fn conclusion_confidence(rec: &Value) -> String {
    rec.path(&["confidence", "level"])
        .s()
        .unwrap_or("not_assessed")
        .replace('_', " ")
}

/// The `id`s of an array of references.
pub(crate) fn ref_ids(refs: &Value) -> Vec<String> {
    refs.arr()
        .iter()
        .filter_map(|r| r.rid().map(str::to_owned))
        .collect()
}

fn some(ids: &[String]) -> Vec<Option<String>> {
    ids.iter().cloned().map(Some).collect()
}

fn one(id: Option<&str>) -> Vec<Option<String>> {
    vec![id.map(str::to_owned)]
}

impl<'a> Model<'a> {
    pub(crate) fn new(c: Case<'a>) -> Self {
        let gap_ids =
            c.d.frontier
                .at("gaps")
                .arr()
                .iter()
                .enumerate()
                .filter_map(|(index, gap)| {
                    Some((
                        gap.at("gap_id").as_str()?.to_owned(),
                        format!("gap-{}", index + 1),
                    ))
                })
                .collect();
        Model {
            c,
            gap_ids,
            records: BTreeMap::new(),
        }
    }

    /// A record's route and the ID the page shows: the record ID itself,
    /// which is letters, digits and one hyphen (ADR 0026).
    #[allow(clippy::unused_self)]
    pub(crate) fn hid(&self, rid: &str) -> String {
        rid.to_owned()
    }

    pub(crate) fn gap_route(&self, gap: &Value) -> Option<String> {
        gap.at("gap_id")
            .as_str()
            .and_then(|id| self.gap_ids.get(id).cloned())
    }

    /// Rows that link records, with an optional role line and excerpt each.
    pub(crate) fn refs(
        &self,
        h: Option<&str>,
        ids: Vec<Option<String>>,
        roles: Option<Vec<Value>>,
        ex: bool,
        empty: Option<&str>,
    ) -> Option<Value> {
        let mut rows = Vec::new();
        for (index, rid) in ids.iter().enumerate() {
            let Some(rid) = rid.as_deref().filter(|rid| !rid.is_empty()) else {
                continue;
            };
            let role = roles
                .as_ref()
                .and_then(|roles| roles.get(index).cloned())
                .unwrap_or(Value::Null);
            rows.push(json!({"id": self.hid(rid), "role": role, "ex": ex}));
        }
        if rows.is_empty() {
            return empty.map(|empty| json!({"t": "text", "h": h, "v": empty}));
        }
        Some(json!({"t": "refs", "h": h, "v": rows}))
    }

    pub(crate) fn refs_of(&self, h: &str, ids: &[String]) -> Option<Value> {
        self.refs(Some(h), some(ids), None, false, None)
    }

    fn refs_ex(&self, h: &str, ids: &[String]) -> Option<Value> {
        self.refs(Some(h), some(ids), None, true, None)
    }

    fn refs_one(&self, h: &str, id: Option<&str>) -> Option<Value> {
        self.refs(Some(h), one(id), None, false, None)
    }

    /// Product text with the record IDs in it as links.
    fn rich(&self, text: &str) -> Vec<Value> {
        let mut out = Vec::new();
        let mut at = 0;
        for (start, end) in id_spans(text) {
            if start > at {
                out.push(json!(text[at..start]));
            }
            out.push(json!({"id": self.hid(&text[start..end])}));
            at = end;
        }
        if at < text.len() {
            out.push(json!(text[at..]));
        }
        out
    }

    pub(crate) fn current_conclusions(&self) -> Vec<String> {
        let c = &self.c;
        c.ids("concl")
            .iter()
            .filter(|r| !matches!(c.state(r).as_str(), "rejected" | "superseded" | "retracted"))
            .cloned()
            .collect()
    }

    pub(crate) fn current_decisions(&self) -> Vec<String> {
        let c = &self.c;
        c.ids("dec")
            .iter()
            .filter(|r| {
                !matches!(
                    c.state(r).as_str(),
                    "rejected" | "superseded" | "retracted" | "withdrawn"
                )
            })
            .cloned()
            .collect()
    }

    pub(crate) fn badges(&self, rid: &str) -> Vec<String> {
        let c = &self.c;
        let rec = c.rec(rid).unwrap_or(&NULL);
        let b = c.body(rid);
        let s = |v: &Value| v.s().map(str::to_owned);
        let or_unknown = |v: Option<String>| v.unwrap_or_else(|| "unknown".into());
        match kind_of(rid) {
            "concl" => vec![
                c.state(rid),
                or_unknown(s(rec.path(&["freshness", "effective"]))),
            ],
            "obs" => vec![self.validity(rid)],
            "run" => vec![c.test_kind_of(rid).to_owned()],
            "assess" => vec![or_unknown(s(b.at("relation")))],
            "inq" => vec![or_unknown(s(b.at("lifecycle")))],
            "q" => vec![s(b.at("disposition")).unwrap_or_else(|| c.state(rid))],
            "rev" => vec![s(b.at("verdict")).unwrap_or_else(|| c.state(rid))],
            "retro" => vec![
                if c.retro_superseded(rid) {
                    "superseded"
                } else {
                    "current"
                }
                .into(),
            ],
            "ann" if b.at("role").as_str() == Some("synopsis") => {
                let current = rec.path(&["synopsis_binding", "state"]).as_str() == Some("current");
                vec![if current { "current" } else { "stale" }.into()]
            }
            "opt" => {
                // Chosen or Not chosen (derived), unless the product rules the option out.
                let state = c.state(rid);
                match self.choice_role(rid).1 {
                    Some(role) if !OPT_OUT.contains(&state.as_str()) => vec![role.into()],
                    _ => vec![state],
                }
            }
            "dec" => {
                let mut states = vec![c.state(rid)];
                if let Some(stage) = b.at("lifecycle").s()
                    && stage != states[0]
                {
                    let label = match (states[0].as_str(), stage) {
                        ("needs_review" | "disputed", "accepted") => "previously_accepted",
                        _ => stage,
                    };
                    states.push(label.to_owned());
                }
                states
            }
            "hyp" | "case" | "asm" | "obj" => vec![c.state(rid)],
            "cmp" => vec![or_unknown(s(b.at("outcome")))],
            "crit" => match b.at("kind").as_str() {
                Some(kind @ ("hard" | "soft")) => vec![kind.into()],
                _ => vec![c.state(rid)],
            },
            _ => vec![],
        }
    }

    /// An observation's validity: the assessed state, else the recorded one.
    pub(crate) fn validity(&self, rid: &str) -> String {
        let c = &self.c;
        let state = c
            .rec(rid)
            .and_then(|rec| rec.path(&["measurement_validity", "state"]).s())
            .or_else(|| c.body(rid).at("validity").s())
            .unwrap_or("unknown");
        // "Valid" only by the recorder's own word: the product's
        // observation.validity_context_missing gap says no assessment
        // establishes it yet, so the reading is held back as evidence.
        let unassessed = c.d.frontier.at("gaps").arr().iter().any(|g| {
            g.at("rule_id").as_str() == Some("observation.validity_context_missing")
                && subjects(g).iter().any(|s| s == rid)
        });
        if state == "valid" && unassessed {
            return "valid_unassessed".into();
        }
        state.to_owned()
    }

    /// The evidence path from an observation to the exact bytes it cites:
    /// its first quoted passage, with each further one (ADR 0034) under
    /// `more`, in order, when it has any.
    pub(crate) fn excerpt(&self, oid: &str) -> Value {
        let mut first = self.passage_excerpt(oid, 0);
        let count = self.c.body(oid).path(&["basis", "more_quotes"]).arr().len();
        if count > 0 {
            first["more"] = Value::Array(
                (1..=count)
                    .map(|at| self.passage_excerpt(oid, at))
                    .collect(),
            );
        }
        first
    }

    /// The evidence path of one quoted passage: 0 is the first, `n` the
    /// n-th of `basis.more_quotes`.
    fn passage_excerpt(&self, oid: &str, at: usize) -> Value {
        let c = &self.c;
        let ob = c.body(oid);
        let basis = ob.at("basis");
        let passage = if at == 0 {
            basis
        } else {
            basis.at("more_quotes").arr().get(at - 1).unwrap_or(&NULL)
        };
        let art = basis.at("artifact_ref").rid();
        let src = art.and_then(|art| c.body(art).at("source").rid());
        let key = if at == 0 {
            oid.to_owned()
        } else {
            format!("{oid}#{at}")
        };
        let excerpt =
            c.d.excerpts
                .get(&key)
                .map_or(&NULL, |read| read.at("excerpt"));
        let text = excerpt.at("text");
        // The citation `show` gives (bn-1sob): the file, the lines and the
        // quote state, worded as every other surface words them.
        let citation = c.recs.get(oid).and_then(|shown| {
            let value = if at == 0 {
                shown.at("citation")
            } else {
                shown
                    .at("more_citations")
                    .arr()
                    .get(at - 1)
                    .unwrap_or(&NULL)
            };
            Citation::from_value(value, None)
        });
        let lines =
            c.d.brief
                .at("citations")
                .arr()
                .iter()
                .filter(|cit| cit.at("observation").as_str() == Some(oid))
                .nth(at)
                .map(|cit| cit.at("lines"));
        let where_ = match &citation {
            Some(citation) => citation.place(Style::Prose),
            None => lines.filter(|lines| lines.truthy()).map(|lines| {
                let (start, end) = (pystr(lines.at("start")), pystr(lines.at("end")));
                if start == end {
                    format!("line {start}")
                } else {
                    format!("lines {start}–{end}")
                }
            }),
        };
        let head = art
            .and_then(|art| c.d.csv_headers.get(art))
            .and_then(|read| read.path(&["excerpt", "text"]).as_str())
            .unwrap_or_default();
        let hdr = head
            .lines()
            .find(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'));
        let header = match (hdr, text.as_str()) {
            (Some(hdr), Some(text)) if !text.is_empty() && hdr.trim() != text.trim() => json!(hdr),
            _ => Value::Null,
        };
        let sel = passage.at("selector");
        let s = sel.at("selector");
        let mut request = serde_json::Map::new();
        for key in ["artifact_digest", "schema_version", "selector"] {
            if let Some(value) = sel.get(key) {
                request.insert(key.into(), value.clone());
            }
        }
        // `json.dumps` keeps the dict's order: these three keys, in this order.
        let request = format!(
            "{{{}}}",
            ["artifact_digest", "schema_version", "selector"]
                .iter()
                .filter_map(|key| request
                    .get(*key)
                    .map(|value| format!("\"{key}\": {}", dumps(value, true))))
                .collect::<Vec<_>>()
                .join(", ")
        );
        // The cited lines read by the file's own source ID, when they can be;
        // otherwise the recorded selector, piped.
        let cmd = match citation.as_ref().and_then(Citation::read_args) {
            Some(args) => c.cmd(&args.iter().map(String::as_str).collect::<Vec<_>>()),
            None => format!(
                "echo {} | {}",
                shell_quote(&request),
                c.cmd(&[
                    "source",
                    "read",
                    art.unwrap_or_default(),
                    "--selector-file",
                    "-"
                ])
            ),
        };
        let src_title = match citation
            .as_ref()
            .filter(|citation| citation.source.is_some())
        {
            Some(citation) => citation.source_label(Style::Prose),
            None => src.map_or_else(|| "the source".to_owned(), |src| c.title(src)),
        };
        json!({
            "src": src.map(|src| self.hid(src)),
            "srcTitle": src_title,
            "cite": citation.as_ref().map(|citation| citation.cite(Style::Prose)),
            "verified": citation.as_ref().is_some_and(Citation::verified),
            // A checked JSON pointer can identify a value without a quote
            // or a line span. Keep that distinct from a verified quote.
            "checkedValue": excerpt.get("value").is_some() && citation.as_ref().is_some_and(|cite| {
                cite.bytes_state.is_none() && cite.quote_state == "not_applicable"
                    && cite.selector.as_ref().is_some_and(|s| s.kind == "json_pointer" && s.validation == "verified")
            }),
            "states": citation.as_ref().map_or_else(
                || "citation check not recorded".into(),
                Citation::state_words,
            ),
            "where": where_,
            "text": text.as_str().map(str::to_owned).or_else(|| excerpt.get("value").map(Value::to_string)),
            "jsonValue": excerpt.get("value").is_some(),
            "header": header,
            "selector": match (s.at("start"), s.at("end")) {
                (Value::Null, Value::Null) => pystr(s.at("type")),
                (start, end) => format!("{} {}–{}", pystr(s.at("type")), pystr(start), pystr(end)),
            },
            "check": sel.at("validation").s().unwrap_or("unknown"),
            "quote": passage.path(&["text_quote", "state"]).s().unwrap_or("unknown"),
            "selectorStatus": crate::citation::selector_words(sel.at("validation").s().unwrap_or_default()),
            "quoteStatus": crate::citation::quote_words(passage.path(&["text_quote", "state"]).s().unwrap_or_default()),
            "art": art.map(|art| self.hid(art)),
            "cmd": cmd,
        })
    }

    /// "Where this is used": each citing record once, with its roles joined.
    pub(crate) fn backlinks(&self, rid: &str, exclude: &[String]) -> Option<Value> {
        let c = &self.c;
        let mut ids: Vec<String> = Vec::new();
        let mut roles: Vec<Vec<&str>> = Vec::new();
        for (src, field) in c.incoming.get(rid).map(Vec::as_slice).unwrap_or(&[]) {
            if c.retro_superseded(src) || exclude.contains(src) {
                continue;
            }
            let skipped = crate::vocab::SKIP_FIELDS.iter().any(|skip| {
                field == skip
                    || field.starts_with(&format!("{skip}."))
                    || field.ends_with(&format!(".{skip}"))
            });
            if skipped {
                continue;
            }
            let last = field.rsplit('.').next().unwrap_or(field);
            let phrase = crate::vocab::field_phrase(field)
                .or_else(|| crate::vocab::field_phrase(last))
                .unwrap_or("refers to it");
            match ids.iter().position(|id| id == src) {
                None => {
                    ids.push(src.clone());
                    roles.push(vec![phrase]);
                }
                Some(at) if !roles[at].contains(&phrase) => roles[at].push(phrase),
                Some(_) => {}
            }
        }
        let labels = ids
            .iter()
            .zip(&roles)
            .map(|(id, roles)| json!(format!("{}: {}", c.kind_name(id), roles.join("; "))))
            .collect();
        self.refs(
            Some("Where this is used"),
            some(&ids),
            Some(labels),
            false,
            None,
        )
    }

    fn synopsis_block(&self, rid: &str) -> Option<Value> {
        let latest = self.c.rec(rid)?.path(&["authored_synopsis", "latest"]);
        if !latest.truthy() {
            return None;
        }
        let state = latest
            .at("state")
            .s()
            .or_else(|| latest.at("freshness").s());
        let key = if state == Some("current") {
            "current"
        } else {
            "stale"
        };
        let ann = latest
            .path(&["annotation_ref", "id"])
            .as_str()
            .unwrap_or_default();
        Some(json!({
            "t": "synopsis", "h": "Synopsis", "state": key, "v": latest.at("text"),
            "ann": self.hid(ann),
            "why": if key == "current" { Value::Null } else { json!(self.stale_reason(latest)) },
            "diff": self.diff(latest),
        }))
    }

    pub(crate) fn stale_reason(&self, binding: &Value) -> String {
        let c = &self.c;
        let reference = binding.at("subject_ref");
        let current = binding.at("subject_current");
        let mut out = Vec::new();
        for reason in binding.at("reasons").arr() {
            let trigger = reason
                .path(&["trigger", "kind"])
                .as_str()
                .unwrap_or_default()
                .replace('_', " ");
            let cause = reason.path(&["cause", "id"]).as_str().unwrap_or_default();
            if Some(cause) == reference.at("id").as_str() {
                out.push(format!(
                    "The {} it summarizes had a {trigger}.",
                    c.kind_name(cause).to_lowercase()
                ));
            } else {
                out.push(format!("{} had a {trigger}.", c.short_title(cause)));
            }
        }
        if reference.rid().is_some() && reference.at("revision") != current.at("revision") {
            out.push(format!(
                "It was written about revision {}; the record is now at revision {}.",
                pystr(reference.at("revision")),
                pystr(current.at("revision"))
            ));
        }
        if out.is_empty() {
            "The product marks it stale but gives no reason.".into()
        } else {
            out.join(" ")
        }
    }

    /// What changed between the revision a synopsis described and now.
    fn diff(&self, binding: &Value) -> Value {
        let c = &self.c;
        let reference = binding.at("subject_ref");
        let current = binding.at("subject_current");
        let Some(id) = reference.rid() else {
            return Value::Null;
        };
        if reference.at("revision") == current.at("revision") {
            return Value::Null;
        }
        let key = format!("{id}@{}", pystr(reference.at("revision")));
        let (Some(old), Some(new)) = (c.d.history.get(&key).filter(|v| v.truthy()), c.rec(id))
        else {
            return Value::Null;
        };
        let (ob, nb) = (crate::case::body(Some(old)), crate::case::body(Some(new)));
        let plain = |v: &Value| -> String { self.plain(v) };
        let mut keys: Vec<&String> = ob
            .as_object()
            .into_iter()
            .flat_map(|m| m.keys())
            .chain(nb.as_object().into_iter().flat_map(|m| m.keys()))
            .collect();
        keys.sort();
        keys.dedup();
        let rows: Vec<Value> = keys
            .into_iter()
            .filter(|k| ob.at(k) != nb.at(k))
            .map(|k| json!([k.replace('_', " "), plain(ob.at(k)), plain(nb.at(k))]))
            .collect();
        json!(rows)
    }

    fn plain(&self, value: &Value) -> String {
        match value {
            Value::Null => "nothing".into(),
            Value::String(text) if text.is_empty() => "nothing".into(),
            Value::Array(items) if items.is_empty() => "nothing".into(),
            Value::Array(items) => items
                .iter()
                .map(|item| self.plain(item))
                .collect::<Vec<_>>()
                .join("; "),
            Value::Object(_) if value.rid().is_some() => {
                self.c.short_title(value.rid().unwrap_or_default())
            }
            Value::String(text) => text.clone(),
            other => dumps(other, true),
        }
    }

    fn cmds(&self, rid: &str, extra: Vec<(String, String)>) -> Vec<Value> {
        let c = &self.c;
        let mut out = vec![json!([
            "Read it in full",
            c.cmd(&["show", rid, "--depth", "full"])
        ])];
        out.extend(extra.into_iter().map(|(label, cmd)| json!([label, cmd])));
        out.push(json!([
            "Add a note to it (no evidentiary standing; reload the page to see it)",
            c.cmd(&["note", "add", "YOUR NOTE", "--on", rid])
        ]));
        out
    }

    pub(crate) fn build_records(&mut self) {
        let ids: Vec<String> = self.c.recs.keys().cloned().collect();
        for rid in ids {
            let record = self.record(&rid);
            self.records.insert(self.hid(&rid), record);
        }
    }

    fn record(&self, rid: &str) -> Value {
        let c = &self.c;
        let k = kind_of(rid);
        let rec = c.rec(rid).unwrap_or(&NULL);
        let b = c.body(rid);
        let head = crate::case::header(Some(rec));
        let step = c.seq(rid);
        let mut out = obj(vec![
            ("handle", json!(self.hid(rid))),
            ("rid", json!(rid)),
            ("rev", head.at("revision").clone()),
            ("step", if step != 0 { json!(step) } else { Value::Null }),
            ("recorded", head.at("recorded_at").clone()),
            ("kind", json!(c.kind_name(rid))),
            ("title", json!(c.title(rid))),
            ("short", json!(c.short_title(rid))),
            ("badges", json!(self.badges(rid))),
            ("section", Value::Null),
            ("cmds", json!(self.cmds(rid, vec![]))),
        ]);
        if k == "obs" {
            out["excerpt"] = self.excerpt(rid);
            if let Some(pairs) = crate::readings::paired_rows(&out["excerpt"]) {
                out["pairs"] = pairs;
            }
        }
        let mut blocks: Vec<Option<Value>> = Vec::new();
        let section = match k {
            "case" => self.rec_case(b, &mut blocks),
            "q" => {
                blocks.extend([
                    text("Answer", b.at("answer")),
                    text("Reason for the resolution", b.at("resolution_reason")),
                    self.refs_of(
                        "Evidence for the resolution",
                        &ref_ids(b.at("evidence_refs")),
                    ),
                    text("Context", b.at("context")),
                    text("Importance", b.at("importance")),
                    self.backlinks(rid, &[]),
                ]);
                "conclusions"
            }
            "obj" => {
                // Preserve the direction of the two sets of references. A
                // resolution addresses this objection, never every caveat.
                blocks.extend([
                    self.refs_one("About", b.at("subject_ref").rid()),
                    text("Scope", b.at("scope")),
                    text("Severity", b.at("severity")),
                    text("Check requested", b.at("would_settle")),
                    self.refs_ex(
                        "Why it was raised",
                        &ref_ids(b.path(&["evidence_refs", "value"])),
                    ),
                    self.refs_one("Review that raised it", b.at("review_ref").rid()),
                    text("What happened", b.at("resolution_reason")),
                    self.refs_ex(
                        "Evidence for the resolution",
                        &ref_ids(b.at("resolution_evidence_refs")),
                    ),
                    self.refs_one("Answering review", b.at("resolution_review_ref").rid()),
                    self.backlinks(rid, &[]),
                ]);
                "explanations"
            }
            "concl" => {
                let comparisons = crate::support_comparisons::from_support(c, b.at("support_refs"));
                if !comparisons.is_empty() {
                    out["comparisons"] = Value::Array(comparisons);
                }
                self.rec_concl(rid, rec, b, &mut blocks, &mut out)
            }
            "hyp" => self.rec_hyp(rid, b, &mut blocks),
            "assess" => self.rec_assess(b, &mut blocks),
            "obs" => self.rec_obs(rid, b, &mut blocks),
            "run" => self.rec_run(rid, b, &mut blocks),
            "inq" => {
                blocks.extend([
                    text("Kind", b.path(&["inquiry", "mode"])),
                    text("Method", b.at("method")),
                    items_of("Controls", b.at("controls")),
                    items_of("Limits", b.at("limits")),
                    items_of("What it wants to observe", b.at("desired_observations")),
                    self.backlinks(rid, &[]),
                ]);
                "tests"
            }
            "ann" => self.rec_ann(rid, rec, b, &mut blocks, &mut out),
            "dec" => self.rec_dec(rid, rec, b, &mut blocks, &mut out),
            "opt" => self.rec_opt(rid, b, &mut blocks),
            "crit" => self.rec_crit(rid, b, &mut blocks),
            "cmp" => {
                blocks.extend([
                    self.refs_one("Option", b.at("option_ref").rid()),
                    self.refs_one("Criterion", b.at("criterion_ref").rid()),
                    text("Basis", b.path(&["basis", "statement"])),
                    text("Method", b.at("method")),
                    text("Uncertainty", b.at("uncertainty")),
                    text("Limitations", b.at("limitations")),
                    text("Why it changed", b.at("change_reason")),
                    self.refs_ex("Evidence", &ref_ids(b.at("evidence_refs"))),
                    self.refs_of("Assumptions", &ref_ids(b.at("assumption_refs"))),
                    self.backlinks(rid, &[]),
                ]);
                "explanations"
            }
            "asm" => {
                let doubt = if b.at("status").as_str() == Some("challenged") {
                    "Why it is in doubt"
                } else {
                    "Rationale"
                };
                blocks.extend([
                    text("If it is wrong", b.at("consequence")),
                    text(doubt, b.at("rationale")),
                    text("Materiality", b.at("materiality")),
                    self.refs_ex("Evidence", &ref_ids(b.at("evidence_refs"))),
                    self.backlinks(rid, &[]),
                ]);
                "explanations"
            }
            "rev" => self.rec_rev(b, &mut blocks, &mut out),
            "retro" => self.rec_retro(rid, &mut blocks, &mut out),
            "src" => {
                let arts: Vec<String> = c
                    .ids("art")
                    .iter()
                    .filter(|a| c.body(a).at("source").rid() == Some(rid))
                    .cloned()
                    .collect();
                let me = self.hid(rid);
                let quoting: Vec<String> = c
                    .ids("obs")
                    .iter()
                    .filter(|o| self.excerpt(o)["src"].as_str() == Some(me.as_str()))
                    .cloned()
                    .collect();
                blocks.extend([
                    text("Produced by", b.at("producer")),
                    text("Acquired by", b.path(&["acquisition", "method"])),
                    items_of("Limits", b.at("verification_limits")),
                    self.refs_of("Files", &arts),
                    self.refs_of("Observations that quote it", &quoting),
                ]);
                "sources"
            }
            "art" => {
                blocks.extend([
                    self.refs_one("Source", b.at("source").rid()),
                    text_s(
                        "File",
                        Some(format!(
                            "{}, {} bytes, integrity {}.",
                            pystr(b.at("format")),
                            pystr(b.at("size_bytes")),
                            pystr(b.at("integrity"))
                        )),
                    ),
                    self.backlinks(rid, &[]),
                ]);
                out["cmds"] = json!(self.cmds(
                    rid,
                    vec![(
                        "Read the whole file".into(),
                        c.cmd(&["source", "read", rid, "--whole"])
                    )]
                ));
                "sources"
            }
            _ => {
                blocks.push(self.backlinks(rid, &[]));
                ""
            }
        };
        // A subject can have several objections in different states.
        // The link is to the record, not to an inferred individual caveat.
        let objections: Vec<_> = c
            .incoming
            .get(rid)
            .into_iter()
            .flatten()
            .filter(|(src, field)| {
                src.starts_with("obj-")
                    && field == "subject_ref"
                    && c.rec(src)
                        .is_some_and(|r| r.at("content_state") != "restricted")
            })
            .map(|(src, _)| src.clone())
            .collect();
        if !objections.is_empty() {
            blocks.push(self.refs_of("Objections to this record", &objections));
            out["objections"] = json!(objections);
            if kind_of(rid) == "concl" {
                out["objectionScope"] = json!(b.at("scope").s());
            }
        }
        if !section.is_empty() {
            out["section"] = json!(section);
        }
        out["blocks"] = json!(blocks.into_iter().flatten().collect::<Vec<_>>());
        if out.get("lead").is_none() {
            out["lead"] = json!(lead(k));
        }
        if k == "retro" {
            // People see no step numbers; the step stays in the ID disclosure.
            let title = if c.retro_superseded(rid) {
                "What the case learned (earlier version)"
            } else {
                "What the case learned"
            };
            out["title"] = json!(title);
            out["short"] = json!(title);
        }
        out
    }

    fn rec_case(&self, b: &Value, blocks: &mut Vec<Option<Value>>) -> &'static str {
        let c = &self.c;
        let affected = ref_ids(c.d.brief.path(&["freshness", "overview", "affected"]));
        blocks.extend([
            text("Objective", b.at("objective")),
            text("Scope", b.path(&["scope", "value"])),
            self.refs_of("Questions", c.ids("q")),
            self.refs_of("Records that need review", &affected),
        ]);
        "summary"
    }

    fn rec_concl(
        &self,
        rid: &str,
        rec: &Value,
        b: &Value,
        bl: &mut Vec<Option<Value>>,
        out: &mut Value,
    ) -> &'static str {
        let c = &self.c;
        let cur = self.current_conclusions();
        if !cur.iter().any(|r| r == rid) {
            if let Some(succ) = b.at("successor_ref").rid() {
                bl.push(self.refs_one("Replaced by", Some(succ)));
            } else if let [first] = cur.as_slice() {
                bl.push(Some(derived(
                    Some("Replaced by"),
                    format!(
                        "The product names no replacement. The current conclusion is: {}",
                        c.short_title(first)
                    ),
                    "The product records no successor for this conclusion; the viewer points to the current one.",
                )));
                bl.push(self.refs(None, one(Some(first)), None, false, None));
            }
            bl.push(text("Why it changed", b.at("change_reason")));
            bl.push(self.refs_ex(
                "Evidence used to reject it",
                &ref_ids(b.at("disposition_evidence_refs")),
            ));
        }
        bl.extend([
            overview(text("Scope", b.at("scope")), "scope"),
            overview(
                text("What it means in practice", b.at("significance")),
                "significance",
            ),
            self.synopsis_block(rid),
        ]);
        let ct = b.at("causal_test");
        let mut causal: Vec<Option<String>> = Vec::new();
        if ct.truthy() {
            let fb = ct.at("failure_boundary");
            let get = |v: &Value, key: &str| match v.get(key) {
                None => String::new(),
                Some(value) => pystr(value),
            };
            bl.push(overview(text_s(
                "The deciding test",
                Some(format!(
                    "Changed one thing ({}) and read the result before, with the change, and with the change undone. It counts as an effect if the reading is {} {} {}.",
                    get(ct, "variable").replace('_', " "),
                    get(fb, "operator").replace('_', " "),
                    pystr(fb.at("value")),
                    pystr(fb.at("unit")),
                )),
            ), "experiment"));
            causal = ["baseline", "treatment", "reversal"]
                .iter()
                .map(|role| ct.at(role).rid().map(str::to_owned))
                .collect();
            bl.push(overview(crate::readings::comparison(c, ct), "test"));
            bl.push(self.refs(
                None,
                causal.clone(),
                Some(vec![
                    json!("Before"),
                    json!("With the change"),
                    json!("Change undone"),
                ]),
                true,
                None,
            ));
        }
        let sup: Vec<String> = ref_ids(b.at("support_refs"))
            .into_iter()
            .filter(|r| !causal.iter().any(|x| x.as_deref() == Some(r.as_str())))
            .collect();
        bl.push(self.refs_ex(
            if ct.truthy() {
                "What else it rests on"
            } else {
                "What it rests on"
            },
            &sup,
        ));
        let contra = ref_ids(b.at("contradiction_refs"));
        bl.push(self.refs(
            Some("What is against it"),
            some(&contra),
            Some(vec![json!("Contradiction"); contra.len()]),
            true,
            Some("No contradicting evidence is cited."),
        ));
        // What it confirms, rules out and what would change it (ADR 0029),
        // from the one derivation every surface uses.
        let records = self.account_records();
        let account = records.account(rid);
        if let Some(account) = &account {
            // A resolution can cite even a conclusion with no confirmed hypotheses.
            out["questions"] = json!(records.linked_questions(account));
        }
        if let Some(account) = account.filter(|account| !account.is_empty()) {
            let reasons = |explanation: &crate::account::Explanation, words: &str| -> Value {
                let mut parts = vec![capitalize(words)];
                if let Some(reason) = &explanation.open_reason {
                    parts.push(format!("left open because: {reason}"));
                }
                if let Some(disposition) = &explanation.disposition {
                    parts.push(format!("set aside because: {}", disposition.reason));
                }
                for reasoning in explanation.support.iter().chain(&explanation.against) {
                    parts.push(reasoning.reason.clone());
                }
                json!(parts.join(" · "))
            };
            for (h, list, empty) in [
                ("What it confirms", &account.confirmed, None),
                ("What it rules out", &account.ruled_out, None),
                ("What it keeps open", &account.kept_open, None),
                (
                    "Other explanations it does not address",
                    &account.unaddressed,
                    None::<&str>,
                ),
            ] {
                let ids: Vec<String> = list.iter().map(|e| e.id.clone()).collect();
                let confirming = h == "What it confirms";
                let roles: Vec<Value> = list
                    .iter()
                    .map(|e| {
                        let state = if confirming {
                            e.confirmed_words()
                        } else {
                            e.state_words()
                        };
                        reasons(e, &state)
                    })
                    .collect();
                bl.push(self.refs(Some(h), some(&ids), Some(roles), false, empty));
            }
            bl.push(overview(
                items(
                    "What would change it",
                    account
                        .would_change
                        .iter()
                        .map(|change| match &change.source {
                            crate::account::ChangeSource::Falsifier { hypothesis } => {
                                json!(format!(
                                    "{} (what would rule out {})",
                                    change.text,
                                    c.short_title(hypothesis)
                                ))
                            }
                            _ => json!(change.text),
                        })
                        .collect(),
                ),
                "change",
            ));
        }
        bl.push(overview(items_of("Caveats", b.at("caveats")), "caveats"));
        let conf = rec.at("confidence");
        bl.push(text_s("Confidence", Some(conclusion_confidence(rec))));
        bl.push(items(
            "Computed concerns",
            conf.at("computed_concerns")
                .arr()
                .iter()
                .map(|x| x.at("detail").clone())
                .collect(),
        ));
        let mut reviews: Vec<String> = b
            .at("review_ref")
            .rid()
            .map(str::to_owned)
            .into_iter()
            .collect();
        reviews.extend(self.incoming_reviews(rid));
        bl.push(self.refs_of("Reviews", &dedupe(reviews)));
        out["cmds"] = json!(self.cmds(
            rid,
            vec![("Walk its evidence chain".into(), c.cmd(&["explain", rid]))]
        ));
        "conclusions"
    }

    /// The records for the account of a conclusion in this case
    /// (ADR 0029). A restricted record carries no body and is not named.
    fn account_records(&self) -> crate::account::Records<'_> {
        let c = &self.c;
        let mut ids: Vec<&String> = c.recs.keys().collect();
        ids.sort_by_key(|id| (c.seq(id), (*id).clone()));
        crate::account::Records::new(ids.into_iter().map(|id| {
            let rec = c.rec(id);
            crate::account::Record {
                id,
                revision: crate::case::header(rec)
                    .at("revision")
                    .as_u64()
                    .unwrap_or_default(),
                body: c.body(id),
                visible: rec.is_some_and(|rec| rec.at("content_state") != "restricted"),
            }
        }))
    }

    fn incoming_reviews(&self, rid: &str) -> Vec<String> {
        self.c
            .incoming
            .get(rid)
            .into_iter()
            .flatten()
            .filter(|(src, field)| src.starts_with("rev-") && field == "subject_ref")
            .map(|(src, _)| src.clone())
            .collect()
    }

    fn rec_hyp(&self, rid: &str, b: &Value, bl: &mut Vec<Option<Value>>) -> &'static str {
        let c = &self.c;
        let assess: Vec<String> = c
            .ids("assess")
            .iter()
            .filter(|a| c.body(a).at("subject_ref").rid() == Some(rid))
            .cloned()
            .collect();
        let rel = |relation: &str| -> Vec<String> {
            assess
                .iter()
                .filter(|a| c.body(a).at("relation").as_str() == Some(relation))
                .cloned()
                .collect()
        };
        if c.state(rid).starts_with("rejected") {
            let mut live: Vec<String> = c
                .incoming
                .get(rid)
                .into_iter()
                .flatten()
                .filter(|(src, field)| {
                    src.starts_with("hyp-")
                        && (field == "alternative_to" || field == "rival_refs")
                        && !c.state(src).starts_with("rejected")
                })
                .map(|(src, _)| src.clone())
                .collect();
            // The earliest live rival, by creation time: an ID carries no
            // time (ADR 0026).
            live.sort_by_key(|x| {
                let created = crate::case::header(c.rec(x))
                    .at("created_at")
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                (created, x.clone())
            });
            if let Some(first) = live.first() {
                bl.push(Some(derived(
                    Some("Still in play instead"),
                    c.short_title(first),
                    "The product names this as a rival; the viewer treats the live rival as its replacement.",
                )));
                bl.push(self.refs(None, one(Some(first)), None, false, None));
            }
        }
        bl.extend([
            self.synopsis_block(rid),
            text("Applies to", b.at("applicability")),
            items_of("What would rule it out", b.at("possible_falsifiers")),
            self.refs(
                Some("What it rests on"),
                some(&rel("supports")),
                None,
                false,
                Some("No assessment supports it."),
            ),
            self.refs(
                Some("What is against it"),
                some(&rel("contradicts")),
                None,
                false,
                Some("No assessment contradicts it."),
            ),
            self.refs_of("Weighed as inconclusive", &rel("inconclusive")),
        ]);
        if assess.is_empty() {
            bl.push(text_s(
                "Note",
                Some(
                    "No assessment weighs any evidence for or against this explanation yet.".into(),
                ),
            ));
        }
        "explanations"
    }

    fn rec_assess(&self, b: &Value, bl: &mut Vec<Option<Value>>) -> &'static str {
        let c = &self.c;
        let rivals = b
            .at("rival_expectations")
            .arr()
            .iter()
            .map(|x| {
                json!(format!(
                    "{}: {}. {}",
                    c.short_title(x.path(&["rival_ref", "id"]).as_str().unwrap_or_default()),
                    pystr(x.at("expectation")).replace('_', " "),
                    pystr(x.at("rationale"))
                ))
            })
            .collect();
        bl.extend([
            text("Reasoning", b.at("rationale")),
            self.refs_one("About", b.at("subject_ref").rid()),
            crate::readings::measured_evidence(self, b.at("evidence_refs")),
            self.refs_ex("Evidence it weighs", &ref_ids(b.at("evidence_refs"))),
            items("Against rivals", rivals),
        ]);
        "explanations"
    }

    fn rec_obs(&self, rid: &str, b: &Value, bl: &mut Vec<Option<Value>>) -> &'static str {
        let c = &self.c;
        bl.push(Some(
            json!({"t": "excerpt", "h": "The exact text it cites", "id": self.hid(rid)}),
        ));
        bl.push(text("How it was read", b.at("extraction_method")));
        let mut limits = b.at("limitations").arr().to_vec();
        for limit in b.path(&["measurement", "limitations"]).arr() {
            if !limits.contains(limit) {
                limits.push(limit.clone());
            }
        }
        bl.push(items("Limits", limits));
        let judgments = b
            .path(&["measurement_assessment", "judgments"])
            .arr()
            .iter()
            .map(|j| {
                let mut judgment = format!(
                    "Judged {}: {}",
                    pystr(j.at("validity")),
                    pystr(j.at("rationale"))
                );
                for limit in j.at("limits").arr() {
                    judgment.push_str(&format!(" · {}", pystr(limit)));
                }
                json!(judgment)
            })
            .collect();
        bl.push(items("Validity judgments", judgments));
        bl.push(self.refs_one("Came from the test", b.at("run_ref").rid()));
        for (concl, field) in c.incoming.get(rid).into_iter().flatten() {
            if field == "contradiction_refs" && concl.starts_with("concl-") {
                bl.push(self.refs(
                    Some("It contradicts"),
                    one(Some(concl)),
                    Some(vec![json!("See the caveats on")]),
                    false,
                    None,
                ));
            }
        }
        bl.push(self.backlinks(rid, &[]));
        "evidence"
    }

    fn rec_run(&self, rid: &str, b: &Value, bl: &mut Vec<Option<Value>>) -> &'static str {
        let c = &self.c;
        let obs = c.run_observations(rid);
        let why = c
            .test_kinds
            .get(rid)
            .map(|k| k.1.clone())
            .unwrap_or_default();
        bl.push(Some(derived(
            Some("Why it is in this group"),
            why,
            "The product does not state a kind of result; this viewer derives it from the fields named.",
        )));
        let or_unknown = |v: &Value| v.s().unwrap_or("unknown").to_owned();
        bl.push(Some(
            json!({"t": "badges", "h": "What the product records", "v": [
                ["Ran", or_unknown(b.at("execution_status"))],
                ["Evidence", or_unknown(b.at("evidence_completeness"))],
                ["Validity", or_unknown(b.at("evidence_validity"))],
            ]}),
        ));
        bl.push(text("Where", b.at("environment")));
        let ids: Vec<String> = obs.iter().map(|(o, _)| o.clone()).collect();
        let roles = obs
            .iter()
            .map(|(_, how)| {
                if *how == "run_ref" {
                    Value::Null
                } else {
                    json!("From a file attached only to this test (derived)")
                }
            })
            .collect();
        bl.push(self.refs(
            Some("What it produced"),
            some(&ids),
            Some(roles),
            true,
            Some("Nothing: no observation came from it."),
        ));
        let mut cells = c.cells_for(&[rid.to_owned()]);
        if cells.is_empty() {
            cells = c.cells_for(&ids);
        }
        let places = cells
            .iter()
            .map(|(_, cell)| {
                let at = cell
                    .at("at")
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, v)| format!("{} {}", pystr(v).replace('_', " "), k.replace('_', " ")))
                    .collect::<Vec<_>>()
                    .join(", ");
                let state = cell
                    .at("state")
                    .as_str()
                    .unwrap_or_default()
                    .replace("attempted_", "attempted, ")
                    .replace('_', " ");
                let result = match cell.at("result") {
                    v if v.truthy() => pystr(v),
                    _ => String::new(),
                };
                json!(format!("{at}: {state}. {result}").trim_end())
            })
            .collect();
        bl.push(items("Where it sits in the coverage plan", places));
        bl.push(self.backlinks(rid, &ids));
        "tests"
    }

    fn rec_ann(
        &self,
        rid: &str,
        rec: &Value,
        b: &Value,
        bl: &mut Vec<Option<Value>>,
        out: &mut Value,
    ) -> &'static str {
        if rec.at("coverage").truthy() {
            let cv = rec.at("coverage");
            let title = format!("Coverage plan: {}", pystr(cv.at("title")));
            out["title"] = json!(title);
            out["short"] = json!(title);
            bl.extend([
                text("How much is covered", cv.path(&["percentage", "statement"])),
                self.coverage_table(cv),
                text("Applies to", cv.at("applicability")),
            ]);
            return "tests";
        }
        if b.at("role").as_str() == Some("synopsis") {
            let sb = rec.at("synopsis_binding");
            let state = out["badges"][0].as_str().unwrap_or_default().to_owned();
            bl.extend([
                Some(json!({"t": "quote", "h": "The synopsis", "v": b.path(&["content", "text"])})),
                self.refs_one("It summarizes", sb.at("subject_ref").rid()),
                text("Written by", sb.at("recorded_by")),
            ]);
            if state != "current" {
                bl.push(text_s("Why it is stale", Some(self.stale_reason(sb))));
                bl.push(Some(
                    json!({"t": "diff", "h": "What changed since", "v": self.diff(sb)}),
                ));
            }
            return "synopses";
        }
        let _ = rid;
        bl.extend([
            Some(json!({"t": "quote", "h": "The note", "v": b.path(&["content", "text"])})),
            self.refs_of("On", &ref_ids(b.at("subject_refs"))),
        ]);
        "synopses"
    }

    fn coverage_table(&self, cv: &Value) -> Option<Value> {
        let cells = cv.at("cells").arr();
        let mut dims: Vec<(String, Vec<String>)> = Vec::new();
        let ats = cells
            .iter()
            .map(|cell| cell.at("at"))
            .chain(cv.at("untested_sample").arr().iter());
        for at in ats {
            for (k, v) in at.as_object().into_iter().flatten() {
                let v = pystr(v);
                match dims.iter_mut().find(|(key, _)| key == k) {
                    Some((_, values)) => {
                        if !values.contains(&v) {
                            values.push(v);
                        }
                    }
                    None => dims.push((k.clone(), vec![v])),
                }
            }
        }
        if dims.len() != 2 {
            let lines = cells
                .iter()
                .map(|cell| {
                    json!(format!(
                        "{}: {}",
                        dumps(cell.at("at"), false),
                        pystr(cell.at("state"))
                    ))
                })
                .collect();
            return items("Cells", lines);
        }
        let (rk, rows) = &dims[0];
        let (ck, cols) = &dims[1];
        let lookup = |row: &str, col: &str| {
            cells.iter().rev().find(|cell| {
                pystr(cell.path(&["at", rk])) == row && pystr(cell.path(&["at", ck])) == col
            })
        };
        let grid: Vec<Value> = rows
            .iter()
            .map(|row| {
                let line: Vec<Value> = cols
                    .iter()
                    .map(|col| match lookup(row, col) {
                        None => json!({"v": "untested", "refs": []}),
                        Some(cell) => {
                            let mut v = cell
                                .at("state")
                                .as_str()
                                .unwrap_or_default()
                                .replace('_', " ");
                            if let Some(why) = cell.at("exclusion_reason").s() {
                                v.push_str(&format!(" ({why})"));
                            }
                            let refs: Vec<String> = ref_ids(cell.at("record_refs"))
                                .iter()
                                .map(|r| self.hid(r))
                                .collect();
                            json!({"v": v, "refs": refs})
                        }
                    })
                    .collect();
                json!([row.replace('_', " "), line])
            })
            .collect();
        Some(json!({
            "t": "table", "h": "Cells", "rk": rk, "ck": ck,
            "cols": cols.iter().map(|x| x.replace('_', " ")).collect::<Vec<_>>(),
            "rows": grid,
        }))
    }

    // ---- evaluative records ---------------------------------------------

    pub(crate) fn reviews_of(&self, rid: &str) -> Vec<String> {
        let c = &self.c;
        let mut found: Vec<String> = c
            .body(rid)
            .at("review_ref")
            .rid()
            .map(str::to_owned)
            .into_iter()
            .collect();
        found.extend(self.incoming_reviews(rid));
        let mut found = dedupe(found);
        found.sort_by_key(|r| c.seq(r));
        found
    }

    fn rec_dec(
        &self,
        rid: &str,
        rec: &Value,
        b: &Value,
        bl: &mut Vec<Option<Value>>,
        out: &mut Value,
    ) -> &'static str {
        let c = &self.c;
        let _ = rec;
        let ch = b.at("choice");
        let opt = ch.at("option_ref").rid();
        let alts: Vec<String> = ref_ids(b.at("compared_alternatives"))
            .into_iter()
            .filter(|r| Some(r.as_str()) != opt)
            .collect();
        let hard = b.at("hard_conditions");
        let chosen = if opt.is_some() {
            with(
                self.refs_one("Chosen", opt),
                vec![
                    ("badges", json!(["chosen"])),
                    ("derived", json!(CHOICE_NOTE)),
                ],
            )
        } else {
            text_s(
                "The choice",
                Some(pystr_or_empty(ch.at("kind")).replace('_', " ")),
            )
        };
        let not_chosen = if alts.is_empty() {
            None
        } else {
            with(
                self.refs_of("Not chosen", &alts),
                vec![
                    ("badges", json!(["not_chosen"])),
                    ("derived", json!(CHOICE_NOTE)),
                ],
            )
        };
        let conditions = if hard.truthy() {
            with(
                self.refs(
                    Some("Hard conditions"),
                    hard.arr()
                        .iter()
                        .map(|x| x.at("criterion_ref").rid().map(str::to_owned))
                        .collect(),
                    Some(hard.arr().iter().map(|x| x.at("reason").clone()).collect()),
                    false,
                    None,
                ),
                vec![("roleText", json!(true))],
            )
        } else {
            None
        };
        let current = self.current_decisions().iter().any(|d| d == rid);
        bl.extend([
            self.refs_one("Replaced by", b.at("superseded_by").rid()),
            text("Why it changed", b.at("change_reason")),
            chosen,
            not_chosen,
            conditions,
            overview(items_of("Trade-offs", b.at("tradeoffs")), "tradeoffs"),
            items_of("What it commits to", b.at("consequences")),
            overview(
                text("Expected outcome", b.at("expected_outcome")),
                "outcome",
            ),
            text("Check it", b.at("check_when")),
            overview(text("Reopen it if", b.at("reopen_trigger")), "change"),
            items(
                "Reversed if",
                b.at("reversal_conditions")
                    .arr()
                    .iter()
                    .map(|x| x.at("condition").clone())
                    .collect(),
            ),
            self.refs_of("Assumptions it rests on", &ref_ids(b.at("assumption_refs"))),
            self.refs_ex("Evidence it cites", &ref_ids(b.at("evidence_refs"))),
            if current {
                self.matrix(Some("How the options compared"), false)
            } else {
                self.refs_of("Comparisons it weighed", &ref_ids(b.at("comparison_refs")))
            },
            self.refs_one("Replaces", b.at("supersedes").rid()),
            self.refs_of("Reviews", &self.reviews_of(rid)),
            self.synopsis_block(rid),
        ]);
        out["cmds"] = json!(self.cmds(
            rid,
            vec![("Walk its evidence chain".into(), c.cmd(&["explain", rid]))]
        ));
        "conclusions"
    }

    /// The comparisons a current decision was accepted over although uncertain.
    pub(crate) fn uncertain(&self) -> Vec<String> {
        let c = &self.c;
        dedupe(self.current_decisions().iter().flat_map(|d| {
            ref_ids(c.rec(d).unwrap_or(&NULL).path(&[
                "challenges",
                "accepted_over",
                "uncertain_comparisons",
            ]))
        }))
    }

    /// Why a comparison is uncertain: the product lists it, and the viewer
    /// adds which rule the record meets (inferred).
    fn uncertain_why(&self, x: &str) -> String {
        let c = &self.c;
        let rec = c.rec(x).unwrap_or(&NULL);
        let b = c.body(x);
        let mut why = vec!["The decision was accepted although this comparison is uncertain (the product lists it under the decision's acceptance challenges).".to_owned()];
        let ov = rec.at("observation_validity").arr();
        if b.at("outcome").s().unwrap_or("unknown") == "unknown" {
            why.push("Its result is unknown.".into());
        } else if ov.is_empty() {
            why.push("It cites no evidence.".into());
        } else if ov
            .iter()
            .any(|o| o.at("basis").as_str() != Some("assessed"))
        {
            why.push("The reading it cites was recorded, but its measurement was never assessed (inferred by this viewer).".into());
        }
        if b.at("uncertainty").truthy() {
            why.push(format!("Its own note: {}", pystr(b.at("uncertainty"))));
        }
        why.join(" ")
    }

    /// Options (chosen first) against criteria (hard first).
    pub(crate) fn matrix(&self, h: Option<&str>, highlight: bool) -> Option<Value> {
        let c = &self.c;
        if c.ids("cmp").is_empty() {
            return None;
        }
        let decs = self.current_decisions();
        let db = decs.first().map_or(&NULL, |dec| c.body(dec));
        let chosen = db.path(&["choice", "option_ref"]).rid();
        let mut opts = ref_ids(db.at("compared_alternatives"));
        if opts.is_empty() {
            opts = c.ids("opt").to_vec();
        }
        let mut ordered: Vec<String> = chosen
            .filter(|chosen| opts.iter().any(|o| o == chosen))
            .map(str::to_owned)
            .into_iter()
            .collect();
        ordered.extend(opts.iter().filter(|o| Some(o.as_str()) != chosen).cloned());
        let mut crits = c.ids("crit").to_vec();
        crits.sort_by_key(|k| c.body(k).at("kind").as_str() != Some("hard"));
        let unc = self.uncertain();
        let mut cell: HashMap<(String, String), String> = HashMap::new();
        for x in c.ids("cmp") {
            let b = c.body(x);
            if b.at("retracted").truthy() {
                continue;
            }
            let key = (
                b.at("option_ref").rid().unwrap_or_default().to_owned(),
                b.at("criterion_ref").rid().unwrap_or_default().to_owned(),
            );
            cell.insert(key, x.clone());
        }
        let one = |o: &str, k: &str| -> Value {
            let Some(x) = cell.get(&(o.to_owned(), k.to_owned())) else {
                return Value::Null;
            };
            let uncertain = unc.contains(x);
            json!({
                "id": self.hid(x),
                "outcome": c.body(x).at("outcome").s().unwrap_or("unknown"),
                "unc": uncertain,
                "why": if uncertain { json!(self.uncertain_why(x)) } else { Value::Null },
            })
        };
        let rows: Vec<Value> = ordered
            .iter()
            .map(|o| json!({"id": self.hid(o), "name": grid_label(c, o).0, "full": c.title(o), "chosen": Some(o.as_str()) == chosen}))
            .collect();
        let cols: Vec<Value> = crits
            .iter()
            .map(|k| json!({"id": self.hid(k), "name": grid_label(c, k).0, "full": c.title(k), "hard": c.body(k).at("kind").as_str() == Some("hard")}))
            .collect();
        let cells: Vec<Value> = ordered
            .iter()
            .map(|o| json!(crits.iter().map(|k| one(o, k)).collect::<Vec<_>>()))
            .collect();
        Some(json!({
            "t": "matrix", "h": h, "highlight": highlight, "unc": unc.len(),
            "labelNote": GRID_NOTE, "rows": rows, "cols": cols, "cells": cells,
        }))
    }

    fn comparisons_of(&self, field: &str, rid: &str) -> Vec<String> {
        let c = &self.c;
        let mut ids: Vec<String> = c
            .ids("cmp")
            .iter()
            .filter(|x| c.body(x).at(field).rid() == Some(rid))
            .cloned()
            .collect();
        let order = |x: &String| match c.body(x).at("outcome").as_str() {
            Some("meets") => 0,
            Some("partially_meets") => 1,
            Some("fails") => 2,
            Some("unknown") => 3,
            _ => 4,
        };
        ids.sort_by_key(order);
        ids
    }

    /// The option's role in the current decision (derived from its choice).
    pub(crate) fn choice_role(&self, rid: &str) -> (Option<String>, Option<&'static str>) {
        for d in self.current_decisions() {
            let b = self.c.body(&d);
            if b.path(&["choice", "option_ref"]).rid() == Some(rid) {
                return (Some(d), Some("chosen"));
            }
            if ref_ids(b.at("compared_alternatives"))
                .iter()
                .any(|r| r == rid)
            {
                return (Some(d), Some("not_chosen"));
            }
        }
        (None, None)
    }

    fn rec_opt(&self, rid: &str, b: &Value, bl: &mut Vec<Option<Value>>) -> &'static str {
        let c = &self.c;
        let (d, role) = self.choice_role(rid);
        if let Some(d) = d {
            bl.push(with(
                self.refs_one("In the current decision", Some(&d)),
                vec![("badges", json!([role])), ("derived", json!(CHOICE_NOTE))],
            ));
            bl.push(Some(json!({"t": "badges", "h": "Recorded status", "v": [["The product's status", c.state(rid)]]})));
        }
        bl.push(self.refs_of("How it compared", &self.comparisons_of("option_ref", rid)));
        bl.extend([
            text("Why it is in the comparison", b.at("disposition_reason")),
            text("Feasibility", b.at("feasibility")),
            items_of("Trade-offs", b.at("tradeoff_notes")),
            self.backlinks(rid, c.ids("cmp")),
        ]);
        "explanations"
    }

    fn rec_crit(&self, rid: &str, b: &Value, bl: &mut Vec<Option<Value>>) -> &'static str {
        let c = &self.c;
        let sc = b.at("scale");
        let scale: Vec<String> = [
            sc.at("description")
                .truthy()
                .then(|| pystr(sc.at("description"))),
            sc.at("unit")
                .truthy()
                .then(|| format!("({})", pystr(sc.at("unit")))),
        ]
        .into_iter()
        .flatten()
        .collect();
        bl.push(self.refs_of(
            "How the options did",
            &self.comparisons_of("criterion_ref", rid),
        ));
        bl.extend([
            text_s("Scale", Some(scale.join(" "))),
            text("Better is", b.at("preferred_direction")),
            text_s(
                "Threshold",
                b.at("threshold")
                    .truthy()
                    .then(|| dumps(b.at("threshold"), false)),
            ),
            text("Why it weighs what it does", b.at("weighting_rationale")),
            self.backlinks(rid, c.ids("cmp")),
        ]);
        "explanations"
    }

    fn rec_rev(&self, b: &Value, bl: &mut Vec<Option<Value>>, out: &mut Value) -> &'static str {
        out["kind"] = json!(review_kind(b.at("kind")));
        let ctx = b.at("context");
        let yn = |v: &Value| match v {
            Value::Bool(true) => "yes".to_owned(),
            Value::Bool(false) => "no".to_owned(),
            Value::Null => "not recorded".to_owned(),
            _ => "None".to_owned(),
        };
        let novel = b.at("novel_gaps").arr();
        bl.extend([
            self.refs_one("About", b.at("subject_ref").rid()),
            text("Looked at", b.at("scope_examined")),
            text("Method", b.at("method")),
            items_of("Gaps it found", b.at("gaps")),
            items("New gaps it raised", novel.iter().map(|g| g.at("statement").clone()).collect()),
            self.refs_of(
                "Recorded as",
                &novel.iter().flat_map(|g| ref_ids(g.at("record_refs"))).collect::<Vec<_>>(),
            ),
            items_of("Reviewer caveats", b.at("caveats")),
            items(
                "Audit findings it accepted",
                b.at("gap_dispositions")
                    .arr()
                    .iter()
                    .map(|d| json!(format!("{}: {}", pystr(d.at("check_id")), pystr(d.at("disposition")))))
                    .collect(),
            ),
            ctx.truthy().then(|| {
                json!({"t": "text", "h": "Independence", "v": format!(
                    "Saw the original conclusion: {}. Gathered new evidence: {}. Shares material with the author: {}.",
                    yn(ctx.path(&["saw_original_conclusion", "value"])),
                    yn(ctx.path(&["gathered_new_evidence", "value"])),
                    pystr(ctx.at("dependencies")),
                )})
            }),
        ]);
        "reviews"
    }

    fn rec_retro(&self, rid: &str, bl: &mut Vec<Option<Value>>, out: &mut Value) -> &'static str {
        let c = &self.c;
        let r = c.retro_by_id.get(rid).copied().unwrap_or(&NULL);
        if r.at("status").as_str() == Some("superseded") {
            bl.push(self.refs_one("Replaced by", r.at("successor_ref").rid()));
            bl.push(text("Why it was replaced", r.at("superseded_reason")));
        }
        bl.push(text_s(
            "Describes the case at",
            Some(format!("step {}", pystr(r.path(&["snapshot", "sequence"])))),
        ));
        for (name, key) in [
            ("What worked", "effective_steps"),
            ("What misled or failed", "invalid_or_misleading_steps"),
        ] {
            let mut name = Some(name);
            for step in r.at(key).arr() {
                let ids: Vec<Option<String>> = step
                    .at("support_refs")
                    .arr()
                    .iter()
                    .map(|x| x.as_str().or_else(|| x.rid()).map(str::to_owned))
                    .collect();
                // An empty list still shows its description, as the prototype does.
                let mut block = self
                    .refs(name, ids, None, false, None)
                    .unwrap_or_else(|| json!({"t": "refs", "h": name, "v": []}));
                block["lead"] = step.at("description").clone();
                bl.push(Some(block));
                name = None;
            }
        }
        bl.push(items_of("Still unknown", r.at("residual_unknowns")));
        for lesson in r.at("lessons").arr() {
            let (key, rows) = c.lesson_label(lesson);
            let rests: Vec<Value> = rows
                .into_iter()
                .map(|(id, badge, what)| json!({"id": self.hid(&id), "badge": badge, "what": what}))
                .collect();
            bl.push(Some(json!({
                "t": "lesson", "h": "Lesson", "v": lesson.path(&["guidance", "text"]), "label": key,
                "review": lesson.at("review_status").s().unwrap_or("unknown"),
                "applies": lesson.path(&["applies_when", "text"]),
                "limits": lesson.path(&["transfer_limits", "text"]),
                "rests": rests,
            })));
        }
        bl.push(text("Costs and constraints", r.at("costs_or_constraints")));
        out["cmds"] = json!(self.cmds(
            rid,
            vec![(
                "Read all retrospectives".into(),
                c.cmd(&["review", "retrospective"])
            )]
        ));
        "retrospectives"
    }

    /// The screen of one open gap.
    pub(crate) fn gap_record(&self, g: &Value) -> Value {
        let c = &self.c;
        let status = g.at("status").as_str().unwrap_or_default();
        let key = gap_badge(status);
        let rec =
            c.d.next
                .at("recommendations")
                .arr()
                .iter()
                .find(|r| r.at("gap_id") == g.at("gap_id"));
        let effect = match g.at("decision_effect").as_str().unwrap_or_default() {
            "could_discriminate" => Some("Doing it could change which explanation wins."),
            "could_flip_choice" => Some("Doing it could change which option is chosen."),
            "context_only" => Some(if !c.ids("concl").is_empty() || c.ids("dec").is_empty() {
                "It adds context; it would not change the conclusion by itself."
            } else {
                "It adds context; it would not change the decision by itself."
            }),
            _ => None,
        };
        let mut cmds: Vec<Value> = g
            .at("inspect_argvs")
            .arr()
            .iter()
            .map(|a| json!(["Look at it", c.argv(a.arr())]))
            .collect();
        if let Some(guide) = rec.map(|r| r.at("guide")).filter(|g| g.at("argv").truthy()) {
            cmds.push(json!([
                format!("Method card: {}", pystr(guide.at("title"))),
                c.argv(guide.at("argv").arr())
            ]));
        }
        if g.at("schema_argv").truthy() {
            cmds.push(json!([
                format!(
                    "How to record it ({}); submit with record --input FILE",
                    pystr(g.at("suggested_operation"))
                ),
                c.argv(g.at("schema_argv").arr())
            ]));
        }
        let gap_id = g.at("gap_id").as_str().unwrap_or_default();
        cmds.push(json!([
            "Which rule found it",
            c.cmd(&["gaps", "list", "--explain", gap_id])
        ]));
        let plain = plain_gap(c, g);
        let head = gap_heading(c, g).unwrap_or_else(|| plain.clone());
        let stalled = g.at("rule_id").as_str() == Some("case.blockers_unchanged");
        let subs: Vec<String> = subjects(g)
            .into_iter()
            .filter(|x| *x != c.case_id)
            .collect();
        let named: Vec<(String, String)> = subs
            .iter()
            .filter_map(|x| {
                let (name, was_derived) = short_name(c, x);
                (was_derived && head.contains(&name)).then(|| (name, c.title(x)))
            })
            .collect();
        let short_block = if named.is_empty() {
            None
        } else {
            let from_place = subs
                .iter()
                .filter(|x| short_name(c, x).1)
                .all(|x| matches!(kind_of(x), "run" | "obs"));
            let note = if from_place {
                "Built by this viewer from the test's environment field (where it ran, or with what)."
            } else {
                "Shortened by this viewer: a test is named from its environment field, a criterion or option from its title."
            };
            Some(derived(
                Some("Short name"),
                named
                    .iter()
                    .map(|(n, t)| format!("“{n}” stands for: {t}"))
                    .collect::<Vec<_>>()
                    .join("; "),
                note,
            ))
        };
        let blocked = self.blocked();
        let show_status = stalled || subs.iter().any(|x| blocked.contains(x));
        let subtitle = subs
            .iter()
            .map(|x| c.title(x))
            .collect::<Vec<_>>()
            .join("; ");
        let blocks: Vec<Value> = [
            short_block,
            Some(derived(Some("What it means"), plain, "Plain wording by this viewer; the product's wording is below.")),
            show_status.then(|| json!({"t": "badges", "h": "Gap status", "v": [["The product's status", key]]})),
            if stalled { self.refs_of("The blockers", &stall_info(g).0) } else { None },
            text_s("Would it change the answer?", effect.map(str::to_owned)),
            Some(json!({"t": "rich", "h": "The product's wording", "v": self.rich(g.at("reason").as_str().unwrap_or_default())})),
            self.refs_of("About", &subjects(g)),
        ]
        .into_iter()
        .flatten()
        .collect();
        json!({
            "rid": g.at("gap_id"), "rev": null, "kind": "Open gap", "title": head, "short": head,
            "subtitle": if subtitle.is_empty() { Value::Null } else { json!(subtitle) },
            "lead": ["What it means", "Would it change the answer?", "The blockers"],
            "badges": [if stalled { "s_stalled" } else { key }],
            "section": "gaps",
            "rank": rec.map_or(Value::Null, |r| r.at("rank").clone()),
            "cmds": cmds,
            "blocks": blocks,
        })
    }

    /// Tests that are blocked or failed, and the subjects of quality gaps.
    pub(crate) fn blocked(&self) -> Vec<String> {
        let c = &self.c;
        let mut out: Vec<String> = c
            .ids("run")
            .iter()
            .filter(|r| matches!(c.test_kind_of(r), "t_blocked" | "t_failed"))
            .cloned()
            .collect();
        for g in c.d.frontier.at("gaps").arr() {
            if g.at("status").as_str() == Some("blocked_by_quality") {
                for s in subjects(g) {
                    if !out.contains(&s) {
                        out.push(s);
                    }
                }
            }
        }
        out
    }

    /// next's stop-or-defer option as its own screen.
    pub(crate) fn stop_record(&self) -> Option<Value> {
        let c = &self.c;
        let sod = c.d.next.at("stop_or_defer");
        if !sod.truthy() {
            return None;
        }
        let alts = sod.at("alternatives").arr();
        let cmds: Vec<Value> = alts
            .iter()
            .filter(|a| a.at("schema_argv").truthy())
            .map(|a| {
                json!([
                    format!("How to record it: {}", pystr(a.at("operation"))),
                    c.argv(a.at("schema_argv").arr())
                ])
            })
            .collect();
        let moves: Vec<Value> = alts
            .iter()
            .map(|a| {
                let purpose = pystr(a.at("purpose"));
                let plain = a
                    .at("operation")
                    .as_str()
                    .and_then(crate::vocab::move_words)
                    .map_or_else(|| purpose.clone(), str::to_owned);
                json!(format!("{plain} (The product: “{purpose}”)"))
            })
            .collect();
        let blocks: Vec<Value> = [
            text("Why it is offered", sod.at("reason")),
            Some(json!({"t": "list", "h": "The moves", "derived": "Plain wording by this viewer; the product's own wording is quoted in each line.", "v": moves})),
        ]
        .into_iter()
        .flatten()
        .collect();
        Some(json!({
            "rid": null, "rev": null, "kind": "Option from next", "title": "Or stop here, or defer",
            "short": "Or stop here, or defer", "badges": ["s_stop"], "section": "next",
            "lead": ["Why it is offered", "The moves"], "cmds": cmds, "blocks": blocks,
        }))
    }
}

pub(crate) fn review_kind(kind: &Value) -> String {
    if kind.as_str() == Some("blindspot") {
        "Blindspot challenge".into()
    } else {
        format!("{} review", capitalize(&pystr(kind)))
    }
}

fn pystr_or_empty(value: &Value) -> String {
    if value.truthy() {
        pystr(value)
    } else {
        String::new()
    }
}
