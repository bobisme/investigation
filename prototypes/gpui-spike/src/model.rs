//! A rough Rust port of the part of `prototypes/case-viewer/generate.py`
//! (`Case`, `AppModel.summary()` and helpers) that the spike's screens need.
//! It reads the prototype's dump JSON. Plain data only, so a model built on
//! the watcher thread can be sent to the UI thread.

use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

/// A piece of running text: plain words, or a link that covers only a noun or a count.
#[derive(Clone, Debug)]
pub enum Part {
    T(String),
    L {
        to: String,
        t: String,
        title: Option<String>,
    },
}

fn t(s: impl Into<String>) -> Part {
    Part::T(s.into())
}
fn l(to: impl Into<String>, text: impl Into<String>, title: Option<String>) -> Part {
    Part::L {
        to: to.into(),
        t: text.into(),
        title,
    }
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub key: String,
    pub n: usize,
    pub word: String,
}

#[derive(Clone, Debug)]
pub struct TrustRow {
    pub label: String,
    pub parts: Vec<Part>,
    pub bar: Vec<Seg>,
    pub after: Vec<Part>,
    pub mark: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct OpenItem {
    pub tier: &'static str,
    pub to: String,
    pub heading: String,
    pub tag: String,
    pub rank: Option<i64>,
    pub links: Vec<Part>,
}

#[derive(Clone, Debug)]
pub struct Summary {
    pub question: String,
    pub question_to: String,
    pub answer_kind: String,
    pub answers: Vec<(String, String, Vec<String>)>,
    pub but: Option<Vec<Part>>,
    pub but_to_row: bool,
    pub trust: Vec<TrustRow>,
    pub notes: Vec<String>,
    pub open: Vec<OpenItem>,
    pub remark: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Head {
    pub to: String,
    pub name: String,
    pub full: String,
    pub flag: bool,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub to: String,
    pub outcome: String,
    pub uncertain: bool,
    pub why: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Grid {
    pub rows: Vec<Head>,
    pub cols: Vec<Head>,
    pub cells: Vec<Vec<Option<Cell>>>,
    pub uncertain: usize,
}

#[derive(Clone, Debug)]
pub struct ListRow {
    pub to: String,
    pub title: String,
    pub badge: String,
}

#[derive(Clone, Debug)]
pub struct Record {
    pub kind: String,
    pub title: String,
    pub badges: Vec<String>,
    pub fields: Vec<(String, Vec<Part>)>,
}

pub struct Model {
    pub case_title: String,
    pub sequence: i64,
    pub evaluative: bool,
    pub summary: Summary,
    pub grid: Option<Grid>,
    pub tests: Vec<(String, Vec<ListRow>)>,
    pub evidence: Vec<ListRow>,
    pub records: HashMap<String, Record>,
}

// ---- vocabulary --------------------------------------------------------

/// (label, tone) for a status key; tone is good/warn/bad/info/muted.
pub fn status(key: &str) -> (String, &'static str) {
    let (w, tone) = match key {
        "current" => ("Current", "good"),
        "stale" | "needs_review" => ("Stale", "warn"),
        "superseded" => ("Superseded", "muted"),
        "rejected" => ("Rejected", "bad"),
        "rejected_within_scope" => ("Rejected (within scope)", "bad"),
        "retracted" => ("Retracted", "muted"),
        "validated" => ("Validated", "good"),
        "proposed" => ("Proposed", "info"),
        "open" => ("Open", "info"),
        "answered" => ("Answered", "good"),
        "valid" => ("Valid", "good"),
        "invalid" => ("Invalid measurement", "bad"),
        "unknown" => ("Unknown", "muted"),
        "submitted" => ("Submitted", "info"),
        "supports" => ("Supports", "good"),
        "contradicts" => ("Contradicts", "bad"),
        "gaps_identified" => ("Found gaps", "warn"),
        "failed" => ("Failed", "bad"),
        "blocked" => ("Blocked", "warn"),
        "accepted" => ("Accepted", "good"),
        "conditional" => ("Accepted on conditions", "warn"),
        "eligible" => ("Eligible", "info"),
        "challenged" => ("Challenged", "warn"),
        "meets" => ("Meets", "good"),
        "partially_meets" => ("Partly meets", "warn"),
        "fails" => ("Fails", "bad"),
        "hard" => ("Hard criterion", "info"),
        "soft" => ("Soft criterion", "muted"),
        "chosen" => ("Chosen", "good"),
        "not_chosen" => ("Not chosen", "muted"),
        "s_stalled" => ("Stalled", "warn"),
        "s_stop" => ("Stop or defer", "muted"),
        "t_positive" => ("Valid positive", "good"),
        "t_negative" => ("Valid negative", "info"),
        "t_invalid" => ("Invalid measurement", "bad"),
        "t_failed" => ("Failed", "bad"),
        "t_blocked" => ("Blocked", "warn"),
        "t_other" => ("Valid, not classified", "muted"),
        "g_ready" => ("Ready to do", "info"),
        "g_source" => ("Needs evidence", "info"),
        "g_external" => ("Needs action outside the case", "warn"),
        "g_quality" => ("Blocked by a bad measurement", "warn"),
        "g_stale" => ("Stale", "warn"),
        "g_deferred" => ("Deferred", "info"),
        "g_resolved" => ("Resolved", "info"),
        other => return (other.replace('_', " "), "muted"),
    };
    (w.to_string(), tone)
}

fn st_word(key: &str) -> String {
    status(key).0.to_lowercase()
}

fn gap_badge(st: &str) -> &'static str {
    match st {
        "ready_to_analyze" => "g_ready",
        "requires_source" => "g_source",
        "requires_external_action" => "g_external",
        "blocked_by_quality" => "g_quality",
        "stale_due_to_revision" => "g_stale",
        "deferred" => "g_deferred",
        "resolved" => "g_resolved",
        _ => "unknown",
    }
}

fn kind_name(k: &str) -> &'static str {
    match k {
        "case" => "Case",
        "q" => "Question",
        "hyp" => "Explanation",
        "concl" => "Conclusion",
        "assess" => "Assessment",
        "obs" => "Observation",
        "run" => "Test",
        "inq" => "Plan",
        "src" => "Source",
        "art" => "File",
        "rev" => "Review",
        "retro" => "Retrospective",
        "ann" => "Annotation",
        "dec" => "Decision",
        "opt" => "Option",
        "cmp" => "Comparison",
        "crit" => "Criterion",
        "asm" => "Assumption",
        "gap" => "Open gap",
        _ => "Record",
    }
}

// ---- JSON helpers ------------------------------------------------------

static NULL: Value = Value::Null;

fn g<'a>(v: &'a Value, path: &[&str]) -> &'a Value {
    let mut cur = v;
    for k in path {
        cur = cur.get(k).unwrap_or(&NULL);
    }
    cur
}
fn s<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    g(v, path).as_str()
}
fn arr<'a>(v: &'a Value, path: &[&str]) -> &'a [Value] {
    g(v, path).as_array().map(|a| a.as_slice()).unwrap_or(&[])
}
fn ref_ids(v: &Value, path: &[&str]) -> Vec<String> {
    arr(v, path)
        .iter()
        .filter_map(|r| r.get("id").and_then(Value::as_str))
        .map(str::to_string)
        .collect()
}
fn uniq(v: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in v {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}
fn is_full_id(s: &str) -> bool {
    let Some((k, rest)) = s.split_once('_') else {
        return false;
    };
    !k.is_empty()
        && k.bytes().all(|b| b.is_ascii_lowercase())
        && rest.len() == 36
        && rest.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
fn kind(id: &str) -> &str {
    id.split('_').next().unwrap_or("")
}
fn first_words(text: &str, n: usize) -> String {
    let parts: Vec<&str> = text
        .trim()
        .trim_end_matches('.')
        .split_whitespace()
        .collect();
    let mut out = parts.iter().take(n).copied().collect::<Vec<_>>().join(" ");
    if parts.len() > n {
        out.push('…');
    }
    out
}
fn strip_parens(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for ch in text.chars() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_string()
}
fn has_digit(w: &str) -> bool {
    w.chars().any(|c| c.is_ascii_digit())
}
fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

// ---- the case ----------------------------------------------------------

pub struct Case {
    d: Value,
    case_id: String,
    incoming: HashMap<String, Vec<(String, String)>>,
    test_kinds: HashMap<String, &'static str>,
    test_names: HashMap<String, String>,
    gap_ids: Vec<(String, String)>,
}

impl Case {
    pub fn new(d: Value) -> Case {
        let case_id = s(&d, &["brief", "case", "id"]).unwrap_or("").to_string();
        let mut c = Case {
            d,
            case_id,
            incoming: HashMap::new(),
            test_kinds: HashMap::new(),
            test_names: HashMap::new(),
            gap_ids: vec![],
        };
        let mut edges = vec![];
        for (rid, rec) in c.recs() {
            walk(rid, g(rec, &["record", "body"]), "", &mut edges);
        }
        for (src, field, dst) in edges {
            c.incoming.entry(dst).or_default().push((src, field));
        }
        for r in c.ids("run") {
            let k = c.test_kind(&r);
            c.test_kinds.insert(r, k);
        }
        c.test_names = c.build_test_names();
        c.gap_ids = arr(&c.d, &["frontier", "gaps"])
            .iter()
            .enumerate()
            .map(|(i, gp)| {
                (
                    s(gp, &["gap_id"]).unwrap_or("").to_string(),
                    format!("gap-{}", i + 1),
                )
            })
            .collect();
        c
    }
    fn recs(&self) -> &Map<String, Value> {
        static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
        self.d
            .get("records")
            .and_then(Value::as_object)
            .unwrap_or_else(|| EMPTY.get_or_init(Map::new))
    }
    fn rec(&self, id: &str) -> &Value {
        self.recs().get(id).unwrap_or(&NULL)
    }
    fn has(&self, id: &str) -> bool {
        self.recs().contains_key(id)
    }
    fn body(&self, id: &str) -> &Value {
        g(self.rec(id), &["record", "body"])
    }
    fn seq(&self, id: &str) -> i64 {
        g(self.rec(id), &["record", "header", "acceptance_sequence"])
            .as_i64()
            .unwrap_or(0)
    }
    fn state(&self, id: &str) -> String {
        s(self.rec(id), &["effective_status", "state"])
            .unwrap_or("unknown")
            .to_string()
    }
    fn ids(&self, k: &str) -> Vec<String> {
        let p = format!("{k}_");
        let mut v: Vec<String> = self
            .recs()
            .keys()
            .filter(|r| r.starts_with(&p))
            .cloned()
            .collect();
        v.sort_by_key(|r| self.seq(r));
        v
    }
    fn gaps(&self) -> &[Value] {
        arr(&self.d, &["frontier", "gaps"])
    }
    fn gap_handle(&self, gap_id: &str) -> Option<String> {
        self.gap_ids
            .iter()
            .find(|(g, _)| g == gap_id)
            .map(|(_, h)| h.clone())
    }

    pub fn title(&self, id: &str) -> String {
        if !self.has(id) {
            return format!("{} (not readable)", kind_name(kind(id)));
        }
        let b = self.body(id);
        let text: Option<String> = match kind(id) {
            "obs" => {
                let v = g(b, &["value"]);
                if s(v, &["kind"]) == Some("measurement") {
                    let run = s(b, &["run_ref", "id"]);
                    let what = run
                        .and_then(|r| s(self.body(r), &["intent", "intent"]))
                        .or(s(b, &["extraction_method"]))
                        .unwrap_or("measured value");
                    let num = match g(v, &["value"]) {
                        Value::String(x) => x.clone(),
                        Value::Null => String::new(),
                        other => other.to_string(),
                    };
                    Some(format!(
                        "{} — {what}",
                        format!("{num} {}", s(v, &["unit"]).unwrap_or("")).trim()
                    ))
                } else {
                    s(v, &["statement"]).map(str::to_string)
                }
            }
            "run" => s(b, &["intent", "intent"]).map(str::to_string),
            "inq" => s(b, &["purpose"]).map(str::to_string),
            "ann" => s(b, &["content", "text"]).map(str::to_string),
            "src" => s(b, &["identity"]).map(str::to_string),
            "assess" => s(b, &["rationale"]).map(str::to_string),
            "q" => s(b, &["wording"]).map(str::to_string),
            "hyp" | "concl" => s(b, &["statement"]).map(str::to_string),
            "opt" => s(b, &["description"]).map(str::to_string),
            "crit" => s(b, &["name"]).map(str::to_string),
            "asm" | "obj" => s(b, &["claim"])
                .or(s(b, &["statement"]))
                .map(str::to_string),
            "dec" => s(b, &["choice", "option_ref", "id"])
                .filter(|o| self.has(o))
                .map(|o| self.title(o)),
            "cmp" => match (s(b, &["option_ref", "id"]), s(b, &["criterion_ref", "id"])) {
                (Some(o), Some(k)) => Some(format!(
                    "{} — {}: {}",
                    self.title(o),
                    self.title(k),
                    s(b, &["outcome"])
                        .unwrap_or("not recorded")
                        .replace('_', " ")
                )),
                _ => None,
            },
            _ => None,
        };
        text.or_else(|| s(self.rec(id), &["title"]).map(str::to_string))
            .unwrap_or_else(|| id.to_string())
    }

    // -- tests ---------------------------------------------------------
    fn attached(&self, run: &str) -> Vec<String> {
        ref_ids(self.body(run), &["artifact_refs"])
    }
    fn run_observations(&self, run: &str) -> Vec<String> {
        let mine = self.attached(run);
        let mut out = vec![];
        for oid in self.ids("obs") {
            let ob = self.body(&oid);
            match s(ob, &["run_ref", "id"]) {
                Some(r) if r == run => out.push(oid),
                Some(_) => {}
                None => {
                    let Some(art) = s(ob, &["basis", "artifact_ref", "id"]) else {
                        continue;
                    };
                    let mut arts = vec![art.to_string()];
                    for o in arr(self.rec(art), &["lineage", "origins"]) {
                        if let Some(a) = s(o, &["artifact_ref", "id"]) {
                            arts.push(a.to_string());
                        }
                    }
                    let owners: Vec<String> = self
                        .ids("run")
                        .into_iter()
                        .filter(|r| self.attached(r).iter().any(|a| arts.contains(a)))
                        .collect();
                    if owners == [run.to_string()] && mine.iter().any(|a| arts.contains(a)) {
                        out.push(oid);
                    }
                }
            }
        }
        out
    }
    fn cell_states_for(&self, ids: &[String]) -> Vec<String> {
        let mut out = vec![];
        for (rid, rec) in self.recs() {
            if !rid.starts_with("ann_") {
                continue;
            }
            for cell in arr(rec, &["coverage", "cells"]) {
                let refs = ref_ids(cell, &["record_refs"]);
                if refs.iter().any(|r| ids.contains(r)) {
                    out.push(s(cell, &["state"]).unwrap_or("").to_string());
                }
            }
        }
        out
    }
    fn test_kind(&self, run: &str) -> &'static str {
        let b = self.body(run);
        let es = s(b, &["execution_status"]);
        let ev = s(b, &["evidence_validity"]);
        let obs = self.run_observations(run);
        if es == Some("failed") {
            return "t_failed";
        }
        if es.is_some() && es != Some("completed") {
            return "t_blocked";
        }
        let bad = obs.iter().any(|o| {
            s(self.rec(o), &["measurement_validity", "state"]) == Some("invalid")
                || s(self.body(o), &["validity"]) == Some("invalid")
        });
        if ev == Some("invalid") || bad {
            return "t_invalid";
        }
        if ev != Some("valid") {
            return "t_other";
        }
        let mut cells = self.cell_states_for(&[run.to_string()]);
        if cells.is_empty() {
            cells = self.cell_states_for(&obs);
        }
        if cells.iter().any(|c| c == "observed_positive") {
            return "t_positive";
        }
        if cells.iter().any(|c| c == "observed_negative_within_scope") {
            return "t_negative";
        }
        let mut cite: Vec<String> = obs.clone();
        cite.push(run.to_string());
        let (mut sup, mut con) = (false, false);
        for a in self.ids("assess") {
            let ab = self.body(&a);
            if ref_ids(ab, &["evidence_refs"])
                .iter()
                .any(|r| cite.contains(r))
            {
                match s(ab, &["relation"]) {
                    Some("supports") => sup = true,
                    Some("contradicts") => con = true,
                    _ => {}
                }
            }
        }
        if con && !sup {
            "t_negative"
        } else if sup {
            "t_positive"
        } else {
            "t_other"
        }
    }

    // -- short names ---------------------------------------------------
    fn build_test_names(&self) -> HashMap<String, String> {
        let runs = self.ids("run");
        let place: HashMap<&String, Option<String>> = runs
            .iter()
            .map(|r| {
                (
                    r,
                    place_name(s(self.body(r), &["environment"]).unwrap_or("")),
                )
            })
            .collect();
        let day: HashMap<&String, Option<String>> =
            runs.iter().map(|r| (r, self.test_day(r))).collect();
        let mut names = HashMap::new();
        for r in &runs {
            let Some(p) = &place[r] else { continue };
            if runs.iter().filter(|x| place[x].as_ref() == Some(p)).count() == 1 {
                names.insert(r.clone(), p.clone());
            } else if let Some(d) = &day[r] {
                if runs
                    .iter()
                    .filter(|x| place[x].as_ref() == Some(p) && day[x].as_ref() == Some(d))
                    .count()
                    == 1
                {
                    names.insert(r.clone(), format!("{p}|{d}"));
                }
            }
        }
        names
    }
    fn test_day(&self, run: &str) -> Option<String> {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let b = self.body(run);
        for text in [s(b, &["environment"]), s(b, &["intent", "intent"])]
            .into_iter()
            .flatten()
        {
            let w: Vec<&str> = text
                .split(|c: char| !c.is_alphanumeric())
                .filter(|x| !x.is_empty())
                .collect();
            for pair in w.windows(2) {
                if pair[0].len() <= 2
                    && pair[0].chars().all(|c| c.is_ascii_digit())
                    && MONTHS.contains(&pair[1])
                {
                    return Some(format!("{} {}", pair[0], pair[1]));
                }
            }
        }
        None
    }
    fn short_name(&self, id: &str) -> (String, bool) {
        let fmt = |n: &String, what: &str| match n.split_once('|') {
            Some((p, d)) => format!("the {p} {what} on {d}"),
            None => format!("the {n} {what}"),
        };
        match kind(id) {
            "run" if self.test_names.contains_key(id) => {
                return (fmt(&self.test_names[id], "test"), true);
            }
            "obs" => {
                if let Some(n) =
                    s(self.body(id), &["run_ref", "id"]).and_then(|r| self.test_names.get(r))
                {
                    return (fmt(n, "reading"), true);
                }
            }
            "opt" => return self.grid_label(id, true),
            "crit" => {
                let (label, derived) = self.grid_label(id, false);
                let mut c = label.chars();
                let lower = c
                    .next()
                    .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
                    .unwrap_or_default();
                return (if derived { lower } else { label.to_lowercase() }, derived);
            }
            _ => {}
        }
        (format!("“{}”", first_words(&self.title(id), 5)), false)
    }

    /// A 2-3 word grid header and whether the viewer shortened the title (port of `grid_label`).
    pub fn grid_label(&self, id: &str, noun: bool) -> (String, bool) {
        const PREPS: [&str; 11] = [
            "through", "during", "per", "on", "for", "at", "in", "to", "from", "with", "by",
        ];
        const FILLER: [&str; 10] = [
            "a", "an", "the", "every", "each", "all", "two", "three", "four", "both",
        ];
        let full = self.title(id);
        let tt = strip_parens(full.split(',').next().unwrap_or(""))
            .trim_end_matches('.')
            .to_string();
        let words: Vec<&str> = tt.split_whitespace().collect();
        if words.len() <= 3 {
            return (tt.clone(), tt != full);
        }
        let keep = |ws: &[&str]| -> Vec<String> {
            ws.iter()
                .filter(|w| !FILLER.contains(&w.to_lowercase().as_str()) && !has_digit(w))
                .map(|w| w.to_string())
                .collect()
        };
        let is_prep = |w: &str| PREPS.contains(&w.to_lowercase().as_str());
        let cut = words
            .iter()
            .enumerate()
            .position(|(i, w)| i > 0 && is_prep(w));
        let mut label: Option<String> = None;
        if matches!(kind(id), "opt" | "dec") {
            let obj = keep(match cut {
                Some(c) => &words[1..c],
                None => &words[1..],
            });
            let tail: Vec<String> = obj.iter().rev().take(2).rev().cloned().collect();
            if !obj.is_empty() && noun {
                return (format!("the {}", tail.join(" ")), true);
            }
            if !obj.is_empty() {
                label = Some(format!("{} {}", words[0], tail.join(" ")));
            }
        } else if let Some(c) = cut {
            let measure = &words[..c];
            let prep = words[c].to_lowercase();
            let mut ctx = keep(&words[c + 1..]);
            let nxt = words[c + 1..].iter().position(|w| is_prep(w));
            if measure.len() == 1 {
                let last = words.iter().rposition(|w| is_prep(w)).unwrap_or(c);
                let tail = keep(&words[last + 1..]);
                if !tail.is_empty() {
                    let t2: Vec<String> = tail.iter().rev().take(2).rev().cloned().collect();
                    let mut lb = format!(
                        "{} {} {}",
                        measure[0],
                        words[last].to_lowercase(),
                        t2.join(" ")
                    );
                    if !lb.ends_with('s')
                        && words[last].eq_ignore_ascii_case("on")
                        && words
                            .get(last + 1)
                            .map(|w| w.eq_ignore_ascii_case("every"))
                            .unwrap_or(false)
                    {
                        lb.push('s');
                    }
                    label = Some(lb);
                }
            } else if prep == "per" || ctx.is_empty() {
                label = Some(measure[measure.len().saturating_sub(2)..].join(" "));
            } else {
                if let Some(n) = nxt {
                    ctx = keep(&words[c + 1..c + 1 + n]);
                }
                let m = if ctx.len() > 1 {
                    format!("{}-{}", ctx[0], ctx[ctx.len() - 1])
                } else {
                    ctx.join("-")
                };
                label = Some(format!(
                    "{} {}",
                    m.to_lowercase(),
                    measure[measure.len() - 1]
                ));
            }
        }
        let label = label.unwrap_or_else(|| first_words(&tt, 3));
        (cap(&label), true)
    }

    fn gap_heading(&self, gp: &Value) -> String {
        let rule = s(gp, &["rule_id"]).unwrap_or("");
        let subj = ref_ids(gp, &["subject_refs"]);
        let name = |i: usize| {
            subj.get(i)
                .map(|x| self.short_name(x).0)
                .unwrap_or_else(|| "it".into())
        };
        match rule {
            "case.blockers_unchanged" => {
                let (ids, steps) = stall_info(gp);
                let n = ids.len();
                format!(
                    "Stalled: {n} blocker{} unchanged{}",
                    if n == 1 { "" } else { "s" },
                    steps
                        .map(|s| format!(" for {s}+ steps"))
                        .unwrap_or_default()
                )
            }
            "run.outcome_incomplete_or_unknown" if !subj.is_empty() => {
                let n = name(0);
                match s(self.body(&subj[0]), &["execution_status"]) {
                    Some("failed") => match n.strip_prefix("the ") {
                        Some(rest) => format!("Settle the failed {rest}"),
                        None => format!("Settle the failed test {n}"),
                    },
                    Some("blocked") => format!("Unblock {n}, or defer it"),
                    _ => format!("Record the result of {n}"),
                }
            }
            "hypothesis.no_assessment" => format!("Weigh the evidence on {}", name(0)),
            "inquiry.confirmatory_plan_unfrozen" => {
                format!("Lock the plan {} before running it", name(0))
            }
            "observation.invalid_or_missing_source_match" => {
                let n = name(0);
                match n.strip_prefix("the ") {
                    Some(rest) => format!("Check the invalid {rest}"),
                    None => format!("Check the invalid reading {n}"),
                }
            }
            "decision.accepted_with_unresolved_hard_cell" => {
                "Settle the open must-have in the accepted decision".into()
            }
            "decision.hard_criterion_cell_unknown" if !subj.is_empty() => {
                let b = self.body(&subj[0]);
                match (s(b, &["criterion_ref", "id"]), s(b, &["option_ref", "id"])) {
                    (Some(k), Some(o)) => format!(
                        "Settle {} for {}",
                        self.short_name(k).0,
                        self.short_name(o).0
                    ),
                    _ => format!("Settle the comparison {}", name(0)),
                }
            }
            "decision.option_criterion_cell_missing" if subj.len() == 2 => {
                format!("Compare {} on {}", name(0), name(1))
            }
            "review.stale_read_set" => format!("Recheck the review {}", name(0)),
            _ => s(gp, &["reason"])
                .map(|r| first_words(r, 9))
                .unwrap_or_else(|| rule.to_string()),
        }
    }

    fn badges(&self, id: &str) -> Vec<String> {
        let b = self.body(id);
        let rec = self.rec(id);
        let one = |x: Option<&str>| vec![x.unwrap_or("unknown").to_string()];
        match kind(id) {
            "concl" => vec![
                self.state(id),
                s(rec, &["freshness", "effective"])
                    .unwrap_or("unknown")
                    .to_string(),
            ],
            "obs" => one(s(rec, &["measurement_validity", "state"]).or(s(b, &["validity"]))),
            "run" => vec![
                self.test_kinds
                    .get(id)
                    .copied()
                    .unwrap_or("t_other")
                    .to_string(),
            ],
            "assess" => one(s(b, &["relation"])),
            "inq" => one(s(b, &["lifecycle"])),
            "q" => vec![
                s(b, &["disposition"])
                    .map(str::to_string)
                    .unwrap_or_else(|| self.state(id)),
            ],
            "rev" => vec![
                s(b, &["verdict"])
                    .map(str::to_string)
                    .unwrap_or_else(|| self.state(id)),
            ],
            "cmp" => one(s(b, &["outcome"])),
            "crit" => vec![
                s(b, &["kind"])
                    .filter(|k| *k == "hard" || *k == "soft")
                    .map(str::to_string)
                    .unwrap_or_else(|| self.state(id)),
            ],
            "opt" => {
                let st = self.state(id);
                let out = [
                    "ineligible",
                    "rejected",
                    "ruled_out",
                    "withdrawn",
                    "retracted",
                    "superseded",
                ];
                match self.choice_role(id) {
                    Some(role) if !out.contains(&st.as_str()) => vec![role.to_string()],
                    _ => vec![st],
                }
            }
            "src" | "art" | "ann" | "retro" => vec![],
            _ => vec![self.state(id)],
        }
    }

    fn current_conclusions(&self) -> Vec<String> {
        self.ids("concl")
            .into_iter()
            .filter(|r| !["rejected", "superseded", "retracted"].contains(&self.state(r).as_str()))
            .collect()
    }
    fn current_decisions(&self) -> Vec<String> {
        self.ids("dec")
            .into_iter()
            .filter(|r| {
                !["rejected", "superseded", "retracted", "withdrawn"]
                    .contains(&self.state(r).as_str())
            })
            .collect()
    }
    fn choice_role(&self, id: &str) -> Option<&'static str> {
        for d in self.current_decisions() {
            let b = self.body(&d);
            if s(b, &["choice", "option_ref", "id"]) == Some(id) {
                return Some("chosen");
            }
            if ref_ids(b, &["compared_alternatives"])
                .iter()
                .any(|x| x == id)
            {
                return Some("not_chosen");
            }
        }
        None
    }
    fn uncertain(&self) -> Vec<String> {
        uniq(
            self.current_decisions()
                .iter()
                .flat_map(|d| {
                    ref_ids(
                        self.rec(d),
                        &["challenges", "accepted_over", "uncertain_comparisons"],
                    )
                })
                .collect(),
        )
    }
    fn reviews_of(&self, id: &str) -> Vec<String> {
        let mut found: Vec<String> = s(self.body(id), &["review_ref", "id"])
            .map(|r| vec![r.to_string()])
            .unwrap_or_default();
        for (src, f) in self.incoming.get(id).map(|v| v.as_slice()).unwrap_or(&[]) {
            if src.starts_with("rev_") && f == "subject_ref" {
                found.push(src.clone());
            }
        }
        let mut v = uniq(found);
        v.sort_by_key(|r| self.seq(r));
        v
    }
    fn predecessors(&self, id: &str) -> Vec<String> {
        let (mut out, mut todo) = (Vec::<String>::new(), vec![id.to_string()]);
        while let Some(x) = todo.pop() {
            let mut prev: Vec<String> = s(self.body(&x), &["supersedes", "id"])
                .map(|p| vec![p.to_string()])
                .unwrap_or_default();
            for (src, f) in self.incoming.get(&x).map(|v| v.as_slice()).unwrap_or(&[]) {
                if f == "successor_ref" {
                    prev.push(src.clone());
                }
            }
            for p in prev {
                if self.has(&p) && p != id && !out.contains(&p) {
                    out.push(p.clone());
                    todo.push(p);
                }
            }
        }
        out
    }
    fn blocked(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .ids("run")
            .into_iter()
            .filter(|r| {
                matches!(
                    self.test_kinds.get(r).copied(),
                    Some("t_blocked" | "t_failed")
                )
            })
            .collect();
        for gp in self.gaps() {
            if s(gp, &["status"]) == Some("blocked_by_quality") {
                for x in ref_ids(gp, &["subject_refs"]) {
                    if !out.contains(&x) {
                        out.push(x);
                    }
                }
            }
        }
        out
    }
    fn names(&self, ids: &[String]) -> Vec<Part> {
        let mut out = vec![];
        for (i, r) in ids.iter().enumerate() {
            if i > 0 {
                out.push(t(", "));
            }
            let full = self.title(r);
            let short = self.grid_label(r, false).0;
            out.push(l(r.clone(), short.clone(), (short != full).then_some(full)));
        }
        out
    }

    // -- the summary ---------------------------------------------------
    fn challenge_state(&self, rev: &str) -> Vec<Part> {
        let b = self.body(rev);
        if s(b, &["verdict"]) != Some("gaps_identified") {
            return vec![];
        }
        let qs = uniq(
            arr(b, &["novel_gaps"])
                .iter()
                .flat_map(|gp| ref_ids(gp, &["record_refs"]))
                .filter(|r| kind(r) == "q" && self.has(r))
                .collect(),
        );
        if qs.is_empty() {
            return vec![t(", not yet answered by a later review")];
        }
        let open: Vec<&String> = qs
            .iter()
            .filter(|q| s(self.body(q), &["disposition"]) == Some("open"))
            .collect();
        if let Some(q) = open.first() {
            let link = l(
                (*q).clone(),
                if qs.len() == 1 {
                    "question"
                } else {
                    "questions"
                },
                Some(self.title(q)),
            );
            if qs.len() == 1 {
                return vec![t(", its "), link, t(" is still open")];
            }
            return vec![
                t(format!(", {} of its {} ", open.len(), qs.len())),
                link,
                t(" are still open"),
            ];
        }
        vec![
            t(", since answered: "),
            l(qs[0].clone(), "its question", Some(self.title(&qs[0]))),
        ]
    }

    pub fn summary(&self) -> Summary {
        let brief = g(&self.d, &["brief"]);
        let cur = self.current_conclusions();
        let decs = self.current_decisions();
        let answers: Vec<String> = cur.iter().chain(decs.iter()).cloned().collect();
        let answer_kind = answers
            .first()
            .map(|a| kind_name(kind(a)).to_lowercase())
            .unwrap_or_else(|| "conclusion".into());
        let qs = uniq(
            answers
                .iter()
                .filter_map(|a| s(self.body(a), &["question_ref", "id"]).map(str::to_string))
                .collect(),
        );
        let q = (qs.len() == 1 && self.has(&qs[0])).then(|| qs[0].clone());
        let question = q
            .as_ref()
            .and_then(|q| s(self.body(q), &["wording"]).map(str::to_string))
            .or_else(|| s(self.body(&self.case_id), &["objective"]).map(str::to_string))
            .unwrap_or_default();
        let open_q: Vec<String> = self
            .ids("q")
            .into_iter()
            .filter(|x| s(self.body(x), &["disposition"]) == Some("open"))
            .collect();
        let unlinked = answers
            .iter()
            .any(|a| s(self.body(a), &["question_ref", "id"]).is_none());
        let remark = if unlinked && !open_q.is_empty() {
            Some(format!(
                "{} {} still recorded as open; nothing links the {answer_kind} to a question.",
                open_q.len(),
                if open_q.len() == 1 {
                    "question is"
                } else {
                    "questions are"
                }
            ))
        } else if q
            .as_ref()
            .map(|q| s(self.body(q), &["disposition"]) == Some("open"))
            .unwrap_or(false)
            && !answers.is_empty()
        {
            Some(format!(
                "The question this {answer_kind} answers is still recorded as open."
            ))
        } else {
            None
        };

        // Trust rows.
        let mut rows: Vec<TrustRow> = vec![];
        let mut notes: Vec<String> = vec![];
        let mut mark = |n: &str| -> usize {
            if !notes.iter().any(|x| x == n) {
                notes.push(n.to_string());
            }
            notes.iter().position(|x| x == n).unwrap() + 1
        };
        let row = |label: &str, parts: Vec<Part>| TrustRow {
            label: label.into(),
            parts,
            bar: vec![],
            after: vec![],
            mark: None,
        };
        let mut has_conditions = false;
        for a in &answers {
            let over = g(self.rec(a), &["challenges", "accepted_over"]);
            let hard: Vec<String> = ref_ids(over, &["conditional_hard_criteria"])
                .into_iter()
                .filter(|r| self.has(r))
                .collect();
            if !hard.is_empty() {
                let mut parts = vec![
                    t("Accepted although "),
                    l(
                        a.clone(),
                        plural(hard.len(), "hard criterion", "hard criteria"),
                        None,
                    ),
                    t(format!(
                        " {} met only on conditions: ",
                        if hard.len() == 1 { "is" } else { "are" }
                    )),
                ];
                parts.extend(self.names(&hard));
                let mut r = row("Conditions", parts);
                if hard.iter().any(|h| self.grid_label(h, false).1) {
                    r.mark = Some(mark(
                        "short names, from each title (hover for the full title)",
                    ));
                }
                rows.push(r);
                has_conditions = true;
            }
            let objs: Vec<String> = ref_ids(over, &["open_objections"])
                .into_iter()
                .filter(|r| self.has(r))
                .collect();
            if !objs.is_empty() {
                rows.push(row(
                    "Objections",
                    vec![
                        t("Accepted although "),
                        l(
                            a.clone(),
                            plural(objs.len(), "objection", "objections"),
                            None,
                        ),
                        t(format!(
                            " {} still open",
                            if objs.len() == 1 { "is" } else { "are" }
                        )),
                    ],
                ));
            }
        }
        let asm: Vec<String> = uniq(
            answers
                .iter()
                .flat_map(|a| ref_ids(self.body(a), &["assumption_refs"]))
                .filter(|x| self.has(x))
                .collect(),
        );
        if asm.len() == 1 {
            rows.push(row(
                "Assumption",
                vec![
                    l(asm[0].clone(), "1", None),
                    t(format!(", {}: ", st_word(&self.state(&asm[0])))),
                    l(asm[0].clone(), self.title(&asm[0]), None),
                ],
            ));
        } else if asm.len() > 1 {
            let mut by: BTreeMap<String, usize> = BTreeMap::new();
            for r in &asm {
                *by.entry(st_word(&self.state(r))).or_default() += 1;
            }
            let txt = by
                .iter()
                .map(|(k, v)| format!("{v} {k}"))
                .collect::<Vec<_>>()
                .join(" · ");
            rows.push(row(
                "Assumptions",
                vec![
                    l("sec:options", asm.len().to_string(), None),
                    t(format!(": {txt}")),
                ],
            ));
        }
        // Reviews: the current answer's own, then those of what it replaced.
        let mut about: Vec<(String, bool)> = answers.iter().map(|a| (a.clone(), false)).collect();
        for a in &answers {
            for p in self.predecessors(a) {
                if !about.iter().any(|(x, _)| *x == p) {
                    about.push((p, true));
                }
            }
        }
        let mut rv: Vec<(String, bool)> = vec![];
        for (rid, older) in &about {
            for r in self.reviews_of(rid) {
                if !rv.iter().any(|(x, _)| *x == r) {
                    rv.push((r, *older));
                }
            }
        }
        rv.sort_by_key(|(r, _)| self.seq(r));
        let mine: Vec<&String> = rv.iter().filter(|(_, o)| !o).map(|(r, _)| r).collect();
        if let Some(last) = mine.last() {
            let mut words: Vec<(String, usize)> = vec![];
            for r in &mine {
                let b = self.body(r);
                let (k, v) = (
                    s(b, &["kind"]).unwrap_or(""),
                    s(b, &["verdict"]).unwrap_or(""),
                );
                let w = match (k, v) {
                    ("validation", "supports") => "validated",
                    ("blindspot", "gaps_identified") => "challenged",
                    _ => continue,
                };
                match words.last_mut() {
                    Some((lw, n)) if lw == w => *n += 1,
                    _ => words.push((w.to_string(), 1)),
                }
            }
            let phrase = words
                .iter()
                .map(|(w, n)| {
                    format!(
                        "{w}{}",
                        match n {
                            1 => String::new(),
                            2 => " twice".into(),
                            n => format!(" {n} times"),
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join(", then ");
            let b = self.body(last);
            let kind_label = if s(b, &["kind"]) == Some("blindspot") {
                "Blindspot challenge".to_string()
            } else {
                format!("{} review", cap(s(b, &["kind"]).unwrap_or("?")))
            };
            let verdict = s(b, &["verdict"]).unwrap_or("");
            let vw = match verdict {
                "supports" => "supports it".to_string(),
                "gaps_identified" => "found gaps".into(),
                "refutes" => "refutes it".into(),
                "weakens" => "weakens it".into(),
                o => st_word(o),
            };
            let mut parts = vec![
                t(if phrase.is_empty() {
                    "Latest: ".to_string()
                } else {
                    format!("{}: ", cap(&phrase))
                }),
                l((*last).clone(), kind_label, None),
                t(format!(" {vw}")),
            ];
            parts.extend(self.challenge_state(last));
            if rv.len() > 1 {
                parts.push(t(" · "));
                parts.push(l("sec:reviews", format!("{} earlier", rv.len() - 1), None));
            }
            let mut r = row("Reviews", parts);
            if !phrase.is_empty() {
                r.mark = Some(mark(
                    "the review summary, from each review's kind and verdict; whether a challenge is open, from the questions it raised (the product records no status for a challenge)",
                ));
            }
            rows.push(r);
        }
        // Tallies.
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for r in self.ids("run") {
            *kinds.entry(self.test_kinds[&r]).or_default() += 1;
        }
        let order = [
            "t_positive",
            "t_negative",
            "t_invalid",
            "t_failed",
            "t_blocked",
            "t_other",
        ];
        let bar: Vec<Seg> = order
            .iter()
            .filter_map(|k| {
                kinds.get(k).map(|n| Seg {
                    key: k.to_string(),
                    n: *n,
                    word: st_word(k),
                })
            })
            .collect();
        if !bar.is_empty() {
            let total: usize = bar.iter().map(|x| x.n).sum();
            let m = mark("the test groups, from each test's execution and evidence fields");
            rows.push(TrustRow {
                label: "Tests".into(),
                parts: vec![l("sec:tests", total.to_string(), None), t(": ")],
                bar,
                after: vec![],
                mark: Some(m),
            });
        }
        let cmp_ids = uniq(
            answers
                .iter()
                .flat_map(|a| ref_ids(self.body(a), &["comparison_refs"]))
                .collect(),
        );
        if !cmp_ids.is_empty() {
            let mut out: BTreeMap<String, usize> = BTreeMap::new();
            for x in &cmp_ids {
                *out.entry(
                    s(self.body(x), &["outcome"])
                        .unwrap_or("unknown")
                        .to_string(),
                )
                .or_default() += 1;
            }
            let words = [
                ("meets", "meet"),
                ("partially_meets", "partly"),
                ("fails", "fail"),
                ("unknown", "unknown"),
            ];
            let bar: Vec<Seg> = words
                .iter()
                .filter_map(|(k, w)| {
                    out.get(*k).map(|n| Seg {
                        key: k.to_string(),
                        n: *n,
                        word: w.to_string(),
                    })
                })
                .collect();
            let unc = self.uncertain();
            let after = if unc.is_empty() {
                vec![]
            } else {
                vec![
                    t(" · "),
                    l(
                        "sec:comparisons",
                        format!("{} uncertain →", unc.len()),
                        None,
                    ),
                ]
            };
            rows.push(TrustRow {
                label: "Comparisons".into(),
                parts: vec![
                    l("sec:comparisons", cmp_ids.len().to_string(), None),
                    t(": "),
                ],
                bar,
                after,
                mark: None,
            });
        }
        let hyps = self.ids("hyp");
        if !hyps.is_empty() {
            let mut by: Vec<(String, usize)> = vec![];
            for r in &hyps {
                let st = self.state(r);
                let k = if st.starts_with("rejected") {
                    "rejected".to_string()
                } else {
                    st
                };
                match by.iter_mut().find(|(x, _)| *x == k) {
                    Some((_, n)) => *n += 1,
                    None => by.push((k, 1)),
                }
            }
            by.sort_by_key(|(k, _)| k == "rejected");
            let bar = by
                .into_iter()
                .map(|(k, n)| Seg {
                    word: if k == "rejected" {
                        "ruled out".into()
                    } else {
                        st_word(&k)
                    },
                    key: k,
                    n,
                })
                .collect();
            rows.push(TrustRow {
                label: "Explanations".into(),
                parts: vec![l("sec:options", hyps.len().to_string(), None), t(": ")],
                bar,
                after: vec![],
                mark: None,
            });
        }
        // Set aside.
        let gone = [
            "rejected",
            "superseded",
            "retracted",
            "withdrawn",
            "ruled_out",
            "ineligible",
        ];
        let mut phrases: Vec<(String, bool)> = vec![];
        let n_dec = self
            .ids("dec")
            .iter()
            .filter(|r| gone.contains(&self.state(r).as_str()))
            .count();
        let n_concl = self
            .ids("concl")
            .iter()
            .filter(|r| gone.contains(&self.state(r).as_str()))
            .count();
        if hyps.is_empty() {
            let n = hyps
                .iter()
                .filter(|h| self.state(h).starts_with("rejected"))
                .count();
            if n > 0 {
                phrases.push((plural(n, "rival explanation", "rival explanations"), false));
            }
        }
        if n_concl > 0 {
            phrases.push((
                if n_concl == 1 {
                    "earlier conclusion".into()
                } else {
                    plural(n_concl, "earlier conclusion", "earlier conclusions")
                },
                false,
            ));
        }
        if n_dec > 0 {
            phrases.push((
                if n_dec == 1 {
                    "earlier decision".into()
                } else {
                    plural(n_dec, "earlier decision", "earlier decisions")
                },
                false,
            ));
        }
        let n_out = self
            .ids("opt")
            .iter()
            .filter(|o| {
                let st = self.state(o);
                st.starts_with("rejected") || gone.contains(&st.as_str())
            })
            .count();
        if n_out > 0 {
            phrases.push((
                plural(n_out, "option ruled out", "options ruled out"),
                false,
            ));
        }
        let chosen: Vec<String> = answers
            .iter()
            .filter_map(|a| s(self.body(a), &["choice", "option_ref", "id"]).map(str::to_string))
            .collect();
        let others = uniq(
            answers
                .iter()
                .flat_map(|a| ref_ids(self.body(a), &["compared_alternatives"]))
                .collect(),
        )
        .into_iter()
        .filter(|o| !chosen.contains(o) && self.has(o) && !gone.contains(&self.state(o).as_str()))
        .count();
        if others > 0 {
            phrases.push((plural(others, "other option", "other options"), true));
        }
        if !phrases.is_empty() {
            let mut parts = vec![];
            for (i, (p, _)) in phrases.iter().enumerate() {
                if i > 0 {
                    parts.push(t(if i == phrases.len() - 1 {
                        " and "
                    } else {
                        ", "
                    }));
                }
                let to = if p.contains("option") || p.contains("explanation") {
                    "sec:options"
                } else {
                    "sec:answers"
                };
                parts.push(l(to, if i == 0 { cap(p) } else { p.clone() }, None));
            }
            let mut r = row("Set aside", parts);
            if phrases.iter().any(|(_, d)| *d) {
                r.mark = Some(mark(
                    "“other options”, from the decision's choice; options record no chosen state",
                ));
            }
            rows.push(r);
        }

        // The "But" line.
        let mc = g(brief, &["material_caveat"]);
        let but = (s(mc, &["state"]) == Some("known")).then(|| {
            let contra = ref_ids(brief, &["contradiction", "references"]);
            let conds: Vec<String> = arr(mc, &["conditions"])
                .iter()
                .filter_map(|x| s(x, &["criterion_ref", "id"]).map(str::to_string))
                .filter(|k| self.has(k))
                .collect();
            if contra.is_empty() && !conds.is_empty() && has_conditions {
                vec![
                    t("But "),
                    l(
                        "row:conditions",
                        format!(
                            "{} unresolved →",
                            if conds.len() == 1 {
                                "1 condition is".to_string()
                            } else {
                                format!("{} conditions are", conds.len())
                            }
                        ),
                        None,
                    ),
                ]
            } else if contra.is_empty() && !conds.is_empty() {
                let mut v = vec![t(format!(
                    "But {} conditions are unresolved: ",
                    conds.len()
                ))];
                v.extend(self.names(&conds));
                v
            } else {
                let mut v = vec![t(format!(
                    "But: {}",
                    s(mc, &["value"]).or(s(mc, &["reason"])).unwrap_or("")
                ))];
                if let Some(c) = contra.first() {
                    v.push(t(" See "));
                    v.push(l(
                        c.clone(),
                        if contra.len() > 1 {
                            "the contradicting readings"
                        } else {
                            "the contradicting reading"
                        },
                        None,
                    ));
                    v.push(t(" →"));
                }
                v
            }
        });

        Summary {
            question,
            question_to: q.unwrap_or_else(|| self.case_id.clone()),
            answer_kind,
            answers: answers
                .iter()
                .map(|a| (a.clone(), self.title(a), self.badges(a)))
                .collect(),
            but,
            but_to_row: has_conditions,
            trust: rows,
            notes,
            open: self.open_items(),
            remark,
        }
    }

    fn open_items(&self) -> Vec<OpenItem> {
        let mut items: Vec<OpenItem> = vec![];
        let mut seen: Vec<(String, String)> = vec![];
        let blocked = self.blocked();
        let mut ranked: Vec<&Value> = arr(&self.d, &["next", "recommendations"]).iter().collect();
        ranked.sort_by_key(|r| r.get("rank").and_then(Value::as_i64).unwrap_or(0));
        let gap_by_id = |id: &str| self.gaps().iter().find(|gp| s(gp, &["gap_id"]) == Some(id));
        for r in ranked {
            let Some(gp) = s(r, &["gap_id"]).and_then(gap_by_id) else {
                continue;
            };
            let gid = s(gp, &["gap_id"]).unwrap_or("").to_string();
            let subs: Vec<String> = ref_ids(gp, &["subject_refs"])
                .into_iter()
                .filter(|x| *x != self.case_id)
                .collect();
            if !subs.is_empty() && subs.iter().all(|x| seen.iter().any(|(s, _)| s == x)) {
                continue;
            }
            let mut item = OpenItem {
                tier: "next",
                to: format!("gap:{gid}"),
                heading: self.gap_heading(gp),
                tag: String::new(),
                rank: r.get("rank").and_then(Value::as_i64),
                links: vec![],
            };
            if s(gp, &["rule_id"]) == Some("case.blockers_unchanged") {
                item.tag = "s_stalled".into();
                for (i, b) in stall_info(gp).0.iter().enumerate() {
                    if i > 0 {
                        item.links.push(t(", "));
                    }
                    match seen.iter().find(|(x, _)| x == b) {
                        Some((_, at)) => {
                            let pos = items
                                .iter()
                                .position(|it| it.to == *at)
                                .map(|p| p + 1)
                                .unwrap_or(0);
                            item.links
                                .push(l(at.clone(), format!("item {pos} above"), None));
                        }
                        None => item
                            .links
                            .push(l(b.clone(), brief_name(&self.title(b), 9), None)),
                    }
                }
            } else {
                let own: Vec<String> = subs
                    .iter()
                    .filter(|x| blocked.contains(x))
                    .filter_map(|x| self.badges(x).into_iter().next())
                    .collect();
                item.tag = own
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| gap_badge(s(gp, &["status"]).unwrap_or("")).to_string());
            }
            let to = item.to.clone();
            items.push(item);
            for x in subs {
                if !seen.iter().any(|(s, _)| *s == x) {
                    seen.push((x, to.clone()));
                }
            }
        }
        for rid in &blocked {
            if seen.iter().any(|(s, _)| s == rid) {
                continue;
            }
            let gp = self
                .gaps()
                .iter()
                .find(|gp| ref_ids(gp, &["subject_refs"]) == [rid.clone()]);
            let (to, heading) = match gp {
                Some(gp) => (
                    format!("gap:{}", s(gp, &["gap_id"]).unwrap_or("")),
                    self.gap_heading(gp),
                ),
                None => (rid.clone(), self.title(rid)),
            };
            items.push(OpenItem {
                tier: "blocked",
                to: to.clone(),
                heading,
                tag: self.badges(rid).into_iter().next().unwrap_or_default(),
                rank: None,
                links: vec![],
            });
            seen.push((rid.clone(), to));
        }
        if let Some(sod) = g(&self.d, &["next", "stop_or_defer"]).as_object() {
            let reason = sod
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("Stop or defer");
            items.push(OpenItem {
                tier: "stop",
                to: "stop".into(),
                heading: reason.to_string(),
                tag: "s_stop".into(),
                rank: None,
                links: vec![],
            });
        }
        items
    }

    pub fn grid(&self) -> Option<Grid> {
        let cmps = self.ids("cmp");
        if cmps.is_empty() {
            return None;
        }
        let dec = self.current_decisions().into_iter().next();
        let db = dec.as_deref().map(|d| self.body(d)).unwrap_or(&NULL);
        let chosen = s(db, &["choice", "option_ref", "id"]).map(str::to_string);
        let mut opts = ref_ids(db, &["compared_alternatives"]);
        if opts.is_empty() {
            opts = self.ids("opt");
        }
        let mut ordered: Vec<String> = chosen
            .iter()
            .filter(|c| opts.contains(c))
            .cloned()
            .collect();
        ordered.extend(opts.into_iter().filter(|o| Some(o) != chosen.as_ref()));
        let mut crits = self.ids("crit");
        crits.sort_by_key(|k| s(self.body(k), &["kind"]) != Some("hard"));
        let unc = self.uncertain();
        let mut cell: HashMap<(String, String), String> = HashMap::new();
        for x in &cmps {
            let b = self.body(x);
            if g(b, &["retracted"]).as_bool().unwrap_or(false) {
                continue;
            }
            if let (Some(o), Some(k)) =
                (s(b, &["option_ref", "id"]), s(b, &["criterion_ref", "id"]))
            {
                cell.insert((o.to_string(), k.to_string()), x.clone());
            }
        }
        let head = |id: &String, flag: bool| {
            let (name, _) = self.grid_label(id, false);
            Head {
                to: id.clone(),
                name,
                full: self.title(id),
                flag,
            }
        };
        Some(Grid {
            rows: ordered
                .iter()
                .map(|o| head(o, Some(o) == chosen.as_ref()))
                .collect(),
            cols: crits
                .iter()
                .map(|k| head(k, s(self.body(k), &["kind"]) == Some("hard")))
                .collect(),
            cells: ordered
                .iter()
                .map(|o| {
                    crits
                        .iter()
                        .map(|k| {
                            cell.get(&(o.clone(), k.clone())).map(|x| {
                                let u = unc.contains(x);
                                Cell {
                                    to: x.clone(),
                                    outcome: s(self.body(x), &["outcome"])
                                        .unwrap_or("unknown")
                                        .to_string(),
                                    uncertain: u,
                                    why: u.then(|| self.uncertain_why(x)),
                                }
                            })
                        })
                        .collect()
                })
                .collect(),
            uncertain: unc.len(),
        })
    }
    fn uncertain_why(&self, x: &str) -> String {
        let b = self.body(x);
        let mut why =
            vec!["The decision was accepted although this comparison is uncertain.".to_string()];
        let ov = arr(self.rec(x), &["observation_validity"]);
        if s(b, &["outcome"]).unwrap_or("unknown") == "unknown" {
            why.push("Its result is unknown.".into());
        } else if ov.is_empty() {
            why.push("It cites no evidence.".into());
        } else if ov.iter().any(|o| s(o, &["basis"]) != Some("assessed")) {
            why.push("The reading it cites was recorded, but its measurement was never assessed (inferred by this viewer).".into());
        }
        if let Some(u) = s(b, &["uncertainty"]) {
            why.push(format!("Its own note: {u}"));
        }
        why.join(" ")
    }

    pub fn tests(&self) -> Vec<(String, Vec<ListRow>)> {
        let order = [
            "t_positive",
            "t_negative",
            "t_invalid",
            "t_failed",
            "t_blocked",
            "t_other",
        ];
        order
            .iter()
            .filter_map(|k| {
                let rows: Vec<ListRow> = self
                    .ids("run")
                    .into_iter()
                    .filter(|r| self.test_kinds[r] == *k)
                    .map(|r| ListRow {
                        title: self.title(&r),
                        badge: k.to_string(),
                        to: r,
                    })
                    .collect();
                (!rows.is_empty()).then(|| (status(k).0, rows))
            })
            .collect()
    }
    pub fn evidence(&self) -> Vec<ListRow> {
        self.ids("obs")
            .into_iter()
            .rev()
            .map(|o| ListRow {
                title: self.title(&o),
                badge: self.badges(&o).into_iter().next().unwrap_or_default(),
                to: o,
            })
            .collect()
    }

    /// A generic record screen: title, badges, the body's text fields, its references as links, and backlinks.
    pub fn record(&self, id: &str) -> Record {
        if let Some(gid) = id.strip_prefix("gap:") {
            let gp = self
                .gaps()
                .iter()
                .find(|gp| s(gp, &["gap_id"]) == Some(gid))
                .unwrap_or(&NULL);
            let mut fields = vec![(
                "The product's wording".to_string(),
                self.rich(s(gp, &["reason"]).unwrap_or("")),
            )];
            let subs = ref_ids(gp, &["subject_refs"]);
            if !subs.is_empty() {
                fields.push(("About".into(), self.link_list(&subs)));
            }
            let rule = s(gp, &["rule_id"]).unwrap_or("").to_string();
            fields.push(("Rule".into(), vec![t(rule)]));
            let handle = self.gap_handle(gid).unwrap_or_default();
            return Record {
                kind: format!("Open gap {handle}"),
                title: self.gap_heading(gp),
                badges: vec![gap_badge(s(gp, &["status"]).unwrap_or("")).to_string()],
                fields,
            };
        }
        if id == "stop" {
            let sod = g(&self.d, &["next", "stop_or_defer"]);
            let alts: Vec<Part> = arr(sod, &["alternatives"])
                .iter()
                .enumerate()
                .flat_map(|(i, a)| {
                    let mut v = vec![];
                    if i > 0 {
                        v.push(t("\n"));
                    }
                    v.push(t(format!("• {}", s(a, &["purpose"]).unwrap_or(""))));
                    v
                })
                .collect();
            return Record {
                kind: "Stop or defer".into(),
                title: s(sod, &["reason"]).unwrap_or("").into(),
                badges: vec!["s_stop".into()],
                fields: vec![("Alternatives".into(), alts)],
            };
        }
        let b = self.body(id);
        let mut fields = vec![];
        if let Some(obj) = b.as_object() {
            for (k, v) in obj {
                if [
                    "read_set",
                    "memberships",
                    "evidence_links",
                    "case_ref",
                    "related_refs",
                ]
                .contains(&k.as_str())
                {
                    continue;
                }
                let label = cap(&k.replace('_', " "));
                let mut ids = vec![];
                collect_ids(v, &mut ids);
                let ids = uniq(ids);
                match v {
                    Value::String(x) if !x.is_empty() && !is_full_id(x) => {
                        fields.push((label, self.rich(x)))
                    }
                    Value::Number(n) => fields.push((label, vec![t(n.to_string())])),
                    Value::Bool(x) => fields.push((label, vec![t(x.to_string())])),
                    _ if !ids.is_empty() => fields.push((label, self.link_list(&ids))),
                    Value::Object(o) => {
                        let txt: Vec<String> = o
                            .iter()
                            .filter_map(|(k2, v2)| {
                                v2.as_str()
                                    .filter(|x| !x.is_empty())
                                    .map(|x| format!("{}: {x}", k2.replace('_', " ")))
                            })
                            .collect();
                        if !txt.is_empty() {
                            fields.push((label, self.rich(&txt.join("; "))));
                        }
                    }
                    Value::Array(a) if a.iter().all(Value::is_string) && !a.is_empty() => fields
                        .push((
                            label,
                            self.rich(
                                &a.iter()
                                    .filter_map(Value::as_str)
                                    .collect::<Vec<_>>()
                                    .join("; "),
                            ),
                        )),
                    _ => {}
                }
            }
        }
        let back: Vec<String> = uniq(
            self.incoming
                .get(id)
                .map(|v| v.iter().map(|(s, _)| s.clone()).collect())
                .unwrap_or_default(),
        );
        if !back.is_empty() {
            fields.push(("Linked from".into(), self.link_list(&back)));
        }
        Record {
            kind: kind_name(kind(id)).into(),
            title: self.title(id),
            badges: self.badges(id),
            fields,
        }
    }
    fn link_list(&self, ids: &[String]) -> Vec<Part> {
        let mut out = vec![];
        for (i, r) in ids.iter().enumerate() {
            if i > 0 {
                out.push(t(" · "));
            }
            let full = self.title(r);
            out.push(l(
                r.clone(),
                format!("{} {}", kind_name(kind(r)), first_words(&full, 8)),
                Some(full),
            ));
        }
        out
    }
    /// Text with full record IDs turned into links.
    fn rich(&self, text: &str) -> Vec<Part> {
        let mut out = vec![];
        let mut buf = String::new();
        for tok in split_keep(text) {
            let core =
                tok.trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'));
            if is_full_id(core) {
                let (pre, post) = tok.split_once(core).unwrap();
                buf.push_str(pre);
                out.push(t(std::mem::take(&mut buf)));
                out.push(l(
                    core,
                    format!(
                        "{} {}",
                        kind_name(kind(core)).to_lowercase(),
                        first_words(&self.title(core), 4)
                    ),
                    Some(self.title(core)),
                ));
                buf.push_str(post);
            } else {
                buf.push_str(tok);
            }
        }
        out.push(t(buf));
        out
    }

    pub fn model(&self) -> Model {
        Model {
            case_title: s(&self.d, &["brief", "case", "title"])
                .unwrap_or("")
                .to_string(),
            sequence: g(&self.d, &["meta", "snapshot", "sequence"])
                .as_i64()
                .unwrap_or(0),
            evaluative: !self.ids("dec").is_empty(),
            summary: self.summary(),
            grid: self.grid(),
            tests: self.tests(),
            evidence: self.evidence(),
            records: HashMap::new(),
        }
    }
}

fn split_keep(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    for (i, ch) in text.char_indices() {
        if ch.is_whitespace() {
            if start < i {
                out.push(&text[start..i]);
            }
            out.push(&text[i..i + ch.len_utf8()]);
            start = i + ch.len_utf8();
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

fn collect_ids(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(x) if is_full_id(x) => out.push(x.clone()),
        Value::Object(o) => {
            if let Some(id) = o
                .get("id")
                .and_then(Value::as_str)
                .filter(|x| is_full_id(x))
            {
                out.push(id.to_string());
                return;
            }
            o.values().for_each(|x| collect_ids(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| collect_ids(x, out)),
        _ => {}
    }
}

fn walk(rid: &str, node: &Value, path: &str, edges: &mut Vec<(String, String, String)>) {
    match node {
        Value::Object(o) => {
            if let Some(id) = o
                .get("id")
                .and_then(Value::as_str)
                .filter(|x| is_full_id(x) && !path.is_empty())
            {
                edges.push((rid.to_string(), path.to_string(), id.to_string()));
                return;
            }
            for (k, v) in o {
                let p = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                walk(rid, v, &p, edges);
            }
        }
        Value::Array(a) => a.iter().for_each(|v| walk(rid, v, path, edges)),
        Value::String(x) if is_full_id(x) && !path.is_empty() => {
            edges.push((rid.to_string(), path.to_string(), x.clone()))
        }
        _ => {}
    }
}

fn place_name(env: &str) -> Option<String> {
    let mut tt = strip_parens(env.split(',').next().unwrap_or(""));
    for sep in [" on ", " by ", " for ", " at ", " in "] {
        if let Some(i) = tt.find(sep).filter(|i| *i > 0) {
            tt.truncate(i);
        }
    }
    let mut words: Vec<String> = tt
        .split_whitespace()
        .filter(|w| !has_digit(w))
        .map(str::to_string)
        .collect();
    if words.is_empty() {
        return None;
    }
    if words.len() == 1
        || words[1]
            .chars()
            .next()
            .map(char::is_lowercase)
            .unwrap_or(false)
    {
        let mut c = words[0].chars();
        words[0] = c
            .next()
            .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
            .unwrap_or_default();
    }
    Some(words.into_iter().take(5).collect::<Vec<_>>().join(" "))
}

fn brief_name(text: &str, n: usize) -> String {
    let mut tt = text.trim().trim_end_matches('.').to_string();
    let cut = [" for ", " from ", " before ", " on ", " during ", ", "]
        .iter()
        .filter_map(|sep| {
            tt.find(sep)
                .filter(|i| *i > 0 && tt[..*i].split_whitespace().count() >= 3)
        })
        .min();
    if let Some(c) = cut {
        tt.truncate(c);
    }
    first_words(&tt, n).replace('…', "")
        + if tt.split_whitespace().count() > n {
            "…"
        } else {
            ""
        }
}

fn stall_info(gp: &Value) -> (Vec<String>, Option<i64>) {
    let items = arr(gp, &["stall", "journal_items"]);
    let mut ids = uniq(items.iter().flat_map(|it| ref_ids(it, &["refs"])).collect());
    let mut since: Vec<i64> = items
        .iter()
        .filter_map(|it| {
            s(it, &["fact"])
                .and_then(|f| f.split("transactions_since:").nth(1))
                .and_then(|x| {
                    x.chars()
                        .take_while(char::is_ascii_digit)
                        .collect::<String>()
                        .parse()
                        .ok()
                })
        })
        .collect();
    let reason = s(gp, &["reason"]).unwrap_or("");
    if ids.is_empty() {
        ids = reason
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| is_full_id(w) && !w.starts_with("case_"))
            .map(str::to_string)
            .collect();
    }
    if since.is_empty() {
        if let Some(rest) = reason.split("at least ").nth(1) {
            if let Ok(n) = rest
                .chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
            {
                since.push(n);
            }
        }
    }
    (ids, since.into_iter().min())
}

pub fn load(path: &std::path::Path) -> Result<Model, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let v: Value =
        serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))?;
    let case = Case::new(v);
    let mut m = case.model();
    // Record screens are cheap; build them all so the UI never needs the raw JSON.
    let mut ids: Vec<String> = case.recs().keys().cloned().collect();
    ids.extend(
        case.gaps()
            .iter()
            .filter_map(|gp| s(gp, &["gap_id"]).map(|x| format!("gap:{x}"))),
    );
    ids.push("stop".into());
    for id in ids {
        let r = case.record(&id);
        m.records.insert(id, r);
    }
    Ok(m)
}
