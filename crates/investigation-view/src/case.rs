//! One case's records with the links between them: titles, kinds, incoming
//! references and the derived kind of each test result. Ports the
//! prototype's `Case` class.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::Value;

use crate::{
    Reads,
    json::{J, NULL, pystr},
    text::{chars_prefix, is_full_id, shell_join},
    vocab::kind_name,
};

pub(crate) fn body(record: Option<&Value>) -> &Value {
    record.map_or(&NULL, |record| record.path(&["record", "body"]))
}

pub(crate) fn header(record: Option<&Value>) -> &Value {
    record.map_or(&NULL, |record| record.path(&["record", "header"]))
}

pub(crate) fn kind_of(rid: &str) -> &str {
    rid.split('_').next().unwrap_or_default()
}

pub(crate) struct Case<'a> {
    pub(crate) d: &'a Reads,
    pub(crate) recs: &'a BTreeMap<String, Value>,
    pub(crate) case_id: String,
    pub(crate) display_workspace: String,
    /// Who cites each record, and through which field path.
    pub(crate) incoming: HashMap<String, Vec<(String, String)>>,
    pub(crate) retro_by_id: HashMap<String, &'a Value>,
    /// Annotations that carry a coverage plan.
    pub(crate) coverage: Vec<(&'a str, &'a Value)>,
    pub(crate) test_kinds: HashMap<String, (String, String)>,
    /// Each test's short name: its place, and the day when places repeat.
    pub(crate) test_names: std::cell::OnceCell<HashMap<String, (String, Option<String>)>>,
    by_kind: HashMap<String, Vec<String>>,
}

impl<'a> Case<'a> {
    pub(crate) fn new(d: &'a Reads, display_workspace: &str) -> Self {
        let recs = &d.records;
        let mut edges = Vec::new();
        for (rid, rec) in recs {
            walk(rid, body(Some(rec)), "", &mut edges);
        }
        let mut incoming: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for (src, field, dst) in edges {
            incoming.entry(dst).or_default().push((src, field));
        }
        let retro_by_id = d
            .retrospective
            .at("retrospectives")
            .arr()
            .iter()
            .filter_map(|retro| Some((retro.at("id").s()?.to_owned(), retro)))
            .collect();
        let coverage = recs
            .iter()
            .filter(|(rid, rec)| rid.starts_with("ann_") && rec.at("coverage").truthy())
            .map(|(rid, rec)| (rid.as_str(), rec.at("coverage")))
            .collect();
        let mut by_kind: HashMap<String, Vec<String>> = HashMap::new();
        for rid in recs.keys() {
            by_kind
                .entry(kind_of(rid).to_owned())
                .or_default()
                .push(rid.clone());
        }
        for ids in by_kind.values_mut() {
            ids.sort_by_key(|rid| seq_of(recs.get(rid)));
        }
        let mut case = Case {
            d,
            recs,
            case_id: d
                .brief
                .path(&["case", "id"])
                .s()
                .unwrap_or_default()
                .to_owned(),
            display_workspace: display_workspace.to_owned(),
            incoming,
            retro_by_id,
            coverage,
            test_kinds: HashMap::new(),
            test_names: std::cell::OnceCell::new(),
            by_kind,
        };
        let kinds = case
            .ids("run")
            .iter()
            .map(|rid| (rid.clone(), case.test_kind(rid)))
            .collect();
        case.test_kinds = kinds;
        case
    }

    pub(crate) fn rec(&self, rid: &str) -> Option<&'a Value> {
        self.recs.get(rid)
    }

    pub(crate) fn body(&self, rid: &str) -> &'a Value {
        body(self.recs.get(rid))
    }

    /// The records of one kind, in journal order.
    pub(crate) fn ids(&self, kind: &str) -> &[String] {
        self.by_kind.get(kind).map(Vec::as_slice).unwrap_or(&[])
    }

    pub(crate) fn seq(&self, rid: &str) -> i64 {
        seq_of(self.recs.get(rid))
    }

    pub(crate) fn state(&self, rid: &str) -> String {
        self.recs
            .get(rid)
            .and_then(|rec| rec.path(&["effective_status", "state"]).s())
            .unwrap_or("unknown")
            .to_owned()
    }

    pub(crate) fn test_kind_of(&self, rid: &str) -> &str {
        self.test_kinds
            .get(rid)
            .map_or("t_other", |kind| kind.0.as_str())
    }

    /// A record's title in plain words, by kind.
    pub(crate) fn title(&self, rid: &str) -> String {
        self.title_inner(rid, false)
    }

    /// The title cut to 110 characters.
    pub(crate) fn short_title(&self, rid: &str) -> String {
        self.title_inner(rid, true)
    }

    fn title_inner(&self, rid: &str, short: bool) -> String {
        let k = kind_of(rid);
        let Some(rec) = self.recs.get(rid) else {
            return format!("{} (not readable)", kind_name(k).unwrap_or("Record"));
        };
        let b = body(Some(rec));
        let text: Option<String> = match k {
            "obs" => {
                let v = b.at("value");
                if v.at("kind").as_str() == Some("measurement") {
                    let what = b
                        .at("run_ref")
                        .rid()
                        .and_then(|run| self.body(run).path(&["intent", "intent"]).s());
                    let unit = match v.at("unit") {
                        Value::Null => String::new(),
                        unit => pystr(unit),
                    };
                    let reading = format!("{} {unit}", pystr(v.at("value")));
                    let what = what
                        .or_else(|| b.at("extraction_method").s())
                        .unwrap_or("measured value");
                    Some(format!("{} — {what}", reading.trim()))
                } else {
                    v.at("statement").s().map(str::to_owned)
                }
            }
            "run" => b.path(&["intent", "intent"]).s().map(str::to_owned),
            "inq" => b.at("purpose").s().map(str::to_owned),
            "ann" => b.path(&["content", "text"]).s().map(str::to_owned),
            "art" => b.at("source").rid().map(|src| {
                let role = if b.at("role").as_str() == Some("original") {
                    "original file"
                } else {
                    "text copy"
                };
                format!("{} ({role})", self.title(src))
            }),
            // "trade-article.txt / trade-article.txt": a source whose title
            // and locator are the same reads once.
            "src" => b
                .at("identity")
                .s()
                .map(|identity| match identity.split_once(" / ") {
                    Some((left, right)) if left.trim() == right.trim() => left.trim().to_owned(),
                    _ => identity.to_owned(),
                }),
            "assess" => b.at("rationale").s().map(str::to_owned),
            "retro" => self.retro_by_id.get(rid).map(|retro| {
                format!(
                    "Retrospective written at step {}",
                    pystr(retro.path(&["snapshot", "sequence"]))
                )
            }),
            "q" => b.at("wording").s().map(str::to_owned),
            "hyp" | "concl" => b.at("statement").s().map(qualified),
            "opt" => b.at("description").s().map(str::to_owned),
            "crit" => b.at("name").s().map(str::to_owned),
            "asm" | "obj" => b
                .at("claim")
                .s()
                .or_else(|| b.at("statement").s())
                .map(str::to_owned),
            "dec" => b
                .path(&["choice", "option_ref"])
                .rid()
                .filter(|opt| self.recs.contains_key(*opt))
                .map(|opt| self.title(opt)),
            "cmp" => match (b.at("option_ref").rid(), b.at("criterion_ref").rid()) {
                (Some(opt), Some(crit)) => Some(format!(
                    "{} — {}: {}",
                    self.short_title(opt),
                    self.short_title(crit),
                    b.at("outcome")
                        .s()
                        .unwrap_or("not recorded")
                        .replace('_', " ")
                )),
                _ => None,
            },
            _ => None,
        };
        let text = text
            .filter(|text| !text.is_empty())
            .or_else(|| rec.at("title").s().map(str::to_owned))
            .unwrap_or_else(|| rid.to_owned());
        if short && text.chars().count() > 110 {
            return format!("{}…", chars_prefix(&text, 107).trim_end());
        }
        text
    }

    pub(crate) fn kind_name(&self, rid: &str) -> String {
        let k = kind_of(rid);
        if k == "ann" {
            let rec = self.recs.get(rid);
            if rec.is_some_and(|rec| rec.at("coverage").truthy()) {
                return "Coverage plan".into();
            }
            return match body(rec).at("role").as_str() {
                Some("synopsis") => "Synopsis".into(),
                _ => "Note".into(),
            };
        }
        let name = kind_name(k).unwrap_or("Record");
        if k == "retro" && self.retro_superseded(rid) {
            return format!("{name} (superseded)");
        }
        name.into()
    }

    pub(crate) fn retro_superseded(&self, rid: &str) -> bool {
        self.retro_by_id
            .get(rid)
            .is_some_and(|retro| retro.at("status").as_str() == Some("superseded"))
    }

    // ---- tests ---------------------------------------------------------

    fn attached(&self, run: &str) -> BTreeSet<&'a str> {
        self.body(run)
            .at("artifact_refs")
            .arr()
            .iter()
            .filter_map(J::rid)
            .collect()
    }

    /// Observations a test produced: by `run_ref`, or, for an observation
    /// with no `run_ref`, by quoting a file this test and no other attached
    /// (derived). The second item says which.
    pub(crate) fn run_observations(&self, run: &str) -> Vec<(String, &'static str)> {
        let mine = self.attached(run);
        let mut out = Vec::new();
        for oid in self.ids("obs") {
            let ob = self.body(oid);
            match ob.at("run_ref").rid() {
                Some(owner) if owner == run => {
                    out.push((oid.clone(), "run_ref"));
                    continue;
                }
                Some(_) => continue,
                None => {}
            }
            let Some(art) = ob.path(&["basis", "artifact_ref"]).rid() else {
                continue;
            };
            let mut arts: BTreeSet<&str> = BTreeSet::from([art]);
            for origin in origins(self.recs.get(art)) {
                if let Some(id) = origin.at("artifact_ref").rid() {
                    arts.insert(id);
                }
            }
            if mine.is_disjoint(&arts) {
                continue;
            }
            let owners: Vec<&String> = self
                .ids("run")
                .iter()
                .filter(|other| !self.attached(other).is_disjoint(&arts))
                .collect();
            if owners.len() == 1 && owners[0] == run {
                out.push((oid.clone(), "attached_file"));
            }
        }
        out
    }

    /// Coverage cells that name any of `ids`, with their plan.
    pub(crate) fn cells_for(&self, ids: &[String]) -> Vec<(&'a str, &'a Value)> {
        let mut out = Vec::new();
        for (ann, cover) in &self.coverage {
            for cell in cover.at("cells").arr() {
                let named = cell
                    .at("record_refs")
                    .arr()
                    .iter()
                    .filter_map(J::rid)
                    .any(|rid| ids.iter().any(|id| id == rid));
                if named {
                    out.push((*ann, cell));
                }
            }
        }
        out
    }

    fn assessments_citing(&self, ids: &[String]) -> Vec<&String> {
        self.ids("assess")
            .iter()
            .filter(|aid| {
                self.body(aid)
                    .at("evidence_refs")
                    .arr()
                    .iter()
                    .filter_map(J::rid)
                    .any(|rid| ids.iter().any(|id| id == rid))
            })
            .collect()
    }

    /// The kind of result a test gave, and why (derived; `Case.test_kind`).
    fn test_kind(&self, run: &str) -> (String, String) {
        let b = self.body(run);
        let es = b.at("execution_status");
        let ev = b.at("evidence_validity");
        let obs: Vec<String> = self
            .run_observations(run)
            .into_iter()
            .map(|(o, _)| o)
            .collect();
        let facts = format!(
            "execution status “{}”, evidence validity “{}”, evidence completeness “{}”",
            pystr(es),
            pystr(ev),
            pystr(b.at("evidence_completeness"))
        );
        let done = |key: &str, why: String| (key.to_owned(), why);
        if es.as_str() == Some("failed") {
            return done("t_failed", format!("The product records {facts}."));
        }
        if es.s().is_some_and(|status| status != "completed") {
            return done("t_blocked", format!("The product records {facts}."));
        }
        let bad = obs.iter().any(|oid| {
            self.recs.get(oid).is_some_and(|rec| {
                rec.path(&["measurement_validity", "state"]).as_str() == Some("invalid")
            }) || self.body(oid).at("validity").as_str() == Some("invalid")
        });
        if ev.as_str() == Some("invalid") || bad {
            let tail = if bad {
                "; its reading is marked invalid."
            } else {
                "."
            };
            return done("t_invalid", format!("The product records {facts}{tail}"));
        }
        if ev.as_str() != Some("valid") {
            return done("t_other", format!("The product records {facts}."));
        }
        let mut cells = self.cells_for(&[run.to_owned()]);
        if cells.is_empty() {
            cells = self.cells_for(&obs);
        }
        let states: BTreeSet<&str> = cells
            .iter()
            .filter_map(|(_, cell)| cell.at("state").as_str())
            .collect();
        if states.contains("observed_positive") {
            return done(
                "t_positive",
                format!(
                    "The product records {facts}, and a coverage cell it fills says “observed positive”."
                ),
            );
        }
        if states.contains("observed_negative_within_scope") {
            return done(
                "t_negative",
                format!(
                    "The product records {facts}, and a coverage cell it fills says “observed negative within scope”."
                ),
            );
        }
        let mut cited = vec![run.to_owned()];
        cited.extend(obs.iter().cloned());
        let mut supports = Vec::new();
        let mut contradicts = Vec::new();
        for aid in self.assessments_citing(&cited) {
            let ab = self.body(aid);
            let subject = ab.at("subject_ref").rid().unwrap_or_default().to_owned();
            match ab.at("relation").as_str() {
                Some("supports") => supports.push(subject),
                Some("contradicts") => contradicts.push(subject),
                _ => {}
            }
        }
        let names = |ids: &[String]| {
            ids.iter()
                .map(|id| self.short_title(id))
                .collect::<Vec<_>>()
                .join("; ")
        };
        if !contradicts.is_empty() && supports.is_empty() {
            return done(
                "t_negative",
                format!(
                    "The product records {facts}. An assessment cites its result as contradicting: {}.",
                    names(&contradicts)
                ),
            );
        }
        if !supports.is_empty() {
            return done(
                "t_positive",
                format!(
                    "The product records {facts}. An assessment cites its result as supporting: {}.",
                    names(&supports)
                ),
            );
        }
        done(
            "t_other",
            format!("The product records {facts}, and nothing says whether it found an effect."),
        )
    }

    /// The label of a lesson from what it cites, and one row per citation:
    /// (record, badge key, what it is). Derived (`Case.lesson_label`).
    pub(crate) fn lesson_label(
        &self,
        lesson: &Value,
    ) -> (&'static str, Vec<(String, String, String)>) {
        let mut rows = Vec::new();
        let mut ok = true;
        for reference in lesson.at("support_refs").arr() {
            let Some(rid) = reference.as_str().or_else(|| reference.rid()) else {
                continue;
            };
            let good;
            match kind_of(rid) {
                "run" => {
                    let kind = self.test_kind_of(rid).to_owned();
                    good = kind == "t_positive" || kind == "t_negative";
                    let what = if good {
                        "a test that worked"
                    } else {
                        "a test without a valid result"
                    };
                    rows.push((rid.to_owned(), kind, what.to_owned()));
                }
                "obs" => {
                    let ob = self.body(rid);
                    let validity = self
                        .recs
                        .get(rid)
                        .and_then(|rec| rec.path(&["measurement_validity", "state"]).s())
                        .or_else(|| ob.at("validity").s());
                    let run_ok = ob.at("run_ref").rid().is_some_and(|run| {
                        matches!(
                            self.test_kinds.get(run).map(|k| k.0.as_str()),
                            Some("t_positive" | "t_negative")
                        )
                    });
                    if run_ok && validity == Some("valid") {
                        good = true;
                        rows.push((
                            rid.to_owned(),
                            "valid".into(),
                            "an observation from a test that worked".into(),
                        ));
                    } else {
                        good = false;
                        let limits: Vec<String> =
                            ob.at("limitations").arr().iter().map(pystr).collect();
                        let mut what = String::from("an observation that is not a test result");
                        if !limits.is_empty() {
                            what.push_str(&format!(" ({})", limits.join("; ")));
                        }
                        rows.push((
                            rid.to_owned(),
                            validity.unwrap_or("unknown").to_owned(),
                            what,
                        ));
                    }
                }
                _ => {
                    good = false;
                    rows.push((
                        rid.to_owned(),
                        self.state(rid),
                        "a record that is not a test".into(),
                    ));
                }
            }
            ok = ok && good;
        }
        if rows.is_empty() {
            ok = false;
        }
        (if ok { "l_valid" } else { "l_unverified" }, rows)
    }

    /// An argv the product printed, with its workspace shown as the page shows it.
    pub(crate) fn argv(&self, argv: &[Value]) -> String {
        let workspace = self.d.meta.at("workspace").as_str();
        let parts: Vec<String> = argv
            .iter()
            .map(|part| {
                let text = part
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| pystr(part));
                if Some(text.as_str()) == workspace {
                    self.display_workspace.clone()
                } else {
                    text
                }
            })
            .collect();
        shell_join(&parts)
    }

    /// A command a person can run against this workspace.
    pub(crate) fn cmd(&self, args: &[&str]) -> String {
        let mut argv = vec!["investigation", "--workspace", &self.display_workspace];
        argv.extend_from_slice(args);
        shell_join(&argv)
    }
}

fn seq_of(record: Option<&Value>) -> i64 {
    header(record).at("acceptance_sequence").i().unwrap_or(0)
}

pub(crate) fn origins(record: Option<&Value>) -> &[Value] {
    record.map_or(&[], |record| record.path(&["lineage", "origins"]).arr())
}

/// Every reference in a record body: (from, field path, to).
fn walk(rid: &str, node: &Value, path: &str, edges: &mut Vec<(String, String, String)>) {
    match node {
        Value::Object(map) => {
            if let Some(id) = map.get("id").and_then(Value::as_str)
                && is_full_id(id)
                && !path.is_empty()
            {
                edges.push((rid.to_owned(), path.to_owned(), id.to_owned()));
                return;
            }
            for (key, value) in map {
                let next = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                walk(rid, value, &next, edges);
            }
        }
        Value::Array(items) => {
            for item in items {
                walk(rid, item, path, edges);
            }
        }
        Value::String(text) if !path.is_empty() && is_full_id(text) => {
            edges.push((rid.to_owned(), path.to_owned(), text.clone()));
        }
        _ => {}
    }
}

/// A statement whose author starts it with a lower-case qualifier, such as
/// "conditional: 48 frames …", reads as a sentence: "Conditional: 48 frames
/// …". The qualifier is the author's wording, not a product status.
fn qualified(statement: &str) -> String {
    if let Some((word, _)) = statement.split_once(": ") {
        let is_word = !word.is_empty() && word.chars().all(|ch| ch.is_ascii_lowercase());
        if is_word && word.len() <= 20 {
            return crate::text::upper_first(statement);
        }
    }
    statement.to_owned()
}
