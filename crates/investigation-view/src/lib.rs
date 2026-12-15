//! The read-only view of one case (ADR 0025 item 4).
//!
//! [`build`] turns the verified reads of one case into a [`CaseView`]: the
//! summary in three groups, the section lists and one screen per record,
//! with every derivation the case-viewer prototype made in the browser
//! (`prototypes/case-viewer/generate.py` and `app.js`). A frontend only lays
//! the view out. Whatever the viewer works out for itself rather than reads
//! from a recorded field carries a "derived" note with its wording.
//!
//! The input, [`Reads`], is the JSON the read commands print for one case at
//! one snapshot: `brief --level deep`, `next`, `gaps list`, `gaps audit`,
//! `retrospective`, `show --depth full` of every record, `show --at` of the
//! revisions a stale synopsis described, and `source read` of every
//! observation's selector. The CLI gathers it in-process through the same
//! functions those commands run. This crate has no HTTP, HTML or GUI
//! dependency, so a native frontend can reuse it unchanged.
//!
//! The view's JSON is private to the frontends built with this binary
//! (ADR 0025 item 5); it is not a v1 contract.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub mod account;
mod case;
pub mod citation;
mod json;
mod model;
mod names;
mod readings;
mod summary;
mod support_comparisons;
pub mod text;
pub mod vocab;
pub mod watch;

use crate::json::J;

/// The verified reads of one case at one snapshot, as the read commands
/// print them.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Reads {
    /// `workspace` (the path the product's own argvs name), `snapshot`
    /// (`sequence`, `head_hash`), `version`, `generated_at` and `commands`
    /// (each `{"argv": [...]}`: the read commands that give the same JSON).
    #[serde(default)]
    pub meta: Value,
    /// `brief --level deep`.
    #[serde(default)]
    pub brief: Value,
    /// `next`.
    #[serde(default)]
    pub next: Value,
    /// `blindspots`.
    #[serde(default)]
    pub blindspots: Value,
    /// `retrospective`.
    #[serde(default)]
    pub retrospective: Value,
    /// `frontier`, every page: `{"gaps": [...], "limits": [...]}`.
    #[serde(default)]
    pub frontier: Value,
    /// `show ID --depth full` of every record of the case, by full ID.
    #[serde(default)]
    pub records: BTreeMap<String, Value>,
    /// `show ID --at REVISION --depth full`, keyed `ID@REVISION`, for each
    /// revision a stale synopsis was written about.
    #[serde(default)]
    pub history: BTreeMap<String, Value>,
    /// `source read ARTIFACT --selector-file -` of each observation's
    /// selector, by observation ID.
    #[serde(default)]
    pub excerpts: BTreeMap<String, Value>,
    /// `source read ARTIFACT --lines 1:10` of each CSV source cited.
    #[serde(default)]
    pub csv_headers: BTreeMap<String, Value>,
    /// The case's written report for the viewer's audience, ready to show
    /// (bn-25cg): `{"present": true, ...}` with its check line, standing,
    /// warnings and rendered HTML, or `{"present": false, ...}` with what
    /// the case still lacks. Null when the caller reads no report.
    #[serde(default)]
    pub report: Value,
}

/// How commands on the page name the workspace.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The workspace path shown in every command on the page.
    pub display_workspace: String,
}

/// What a person reads of one case. Its JSON is the page's own format,
/// versioned with the binary.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CaseView {
    /// Title, snapshot, record count, the Status key's words.
    pub meta: Value,
    /// Every status as `[key, label, glyph, tone, meaning]`, in key order.
    pub status: Vec<[String; 5]>,
    /// One screen per record, gap (`gap-N`) and `stop-or-defer`, by route.
    pub records: BTreeMap<String, Value>,
    /// The section lists, by route.
    pub sections: Value,
    /// The three-group summary.
    pub summary: Value,
    /// The written report screen's data, passed through from the reads.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub report: Value,
}

/// The view of one case, from its verified reads.
pub fn build(reads: &Reads, options: &Options) -> CaseView {
    let case = case::Case::new(reads, &options.display_workspace);
    let mut model = model::Model::new(case);
    model.build_records();
    let gaps: Vec<Value> = reads.frontier.at("gaps").arr().to_vec();
    for g in &gaps {
        if let Some(route) = model.gap_route(g) {
            let record = model.gap_record(g);
            model.records.insert(route, record);
        }
    }
    if let Some(stop) = model.stop_record() {
        model.records.insert("stop-or-defer".into(), stop);
    }
    let meta = meta(&model);
    let sections = model.sections();
    let summary = model.summary();
    CaseView {
        meta,
        status: vocab::STATUS
            .iter()
            .map(|(key, label, glyph, tone, meaning)| {
                [key, label, glyph, tone, meaning].map(|part| (*part).to_owned())
            })
            .collect(),
        records: std::mem::take(&mut model.records),
        sections,
        summary,
        report: reads.report.clone(),
    }
}

pub use names::WORDED_GAP_RULES;

/// The plain heading and sentence this viewer gives one gap of a case
/// (derived). The heading is `None` for a rule without written wording;
/// the page then heads the gap with its sentence.
pub fn gap_words(reads: &Reads, options: &Options, gap: &Value) -> (Option<String>, String) {
    let case = case::Case::new(reads, &options.display_workspace);
    (names::gap_heading(&case, gap), names::plain_gap(&case, gap))
}

/// The sentence-case label of a product status or a viewer label, if this
/// viewer words it.
pub fn status_label(key: &str) -> Option<&'static str> {
    vocab::status_label(key)
}

/// The badge key and heading of a gap status, if this viewer words it.
pub fn gap_status_words(status: &str) -> Option<(&'static str, &'static str)> {
    vocab::GAP_STATUS
        .iter()
        .find(|row| row.0 == status)
        .map(|row| (row.1, row.2))
}

fn meta(model: &model::Model) -> Value {
    let c = &model.c;
    let m = &c.d.meta;
    let words: Vec<Value> = vocab::WORDS
        .iter()
        .filter(|(kind, ..)| kind.is_none_or(|kind| !c.ids(kind).is_empty()))
        .map(|(_, ours, theirs)| json!([ours, theirs]))
        .collect();
    let latest = c
        .recs
        .values()
        .filter_map(|rec| case::header(Some(rec)).at("recorded_at").as_str())
        .max()
        .unwrap_or_default();
    let commands: Vec<String> = m
        .at("commands")
        .arr()
        .iter()
        .map(|x| {
            let mut argv = vec![json!("investigation")];
            argv.extend(x.at("argv").arr().iter().cloned());
            c.argv(&argv)
        })
        .collect();
    json!({
        "title": c.d.brief.path(&["case", "title"]).s().unwrap_or("Case"),
        "case": c.case_id,
        "sequence": m.path(&["snapshot", "sequence"]),
        "head": m.path(&["snapshot", "head_hash"]),
        "version": m.at("version"),
        "generated": m.at("generated_at"),
        "caseLifecycle": m.at("case_lifecycle"),
        "casePhase": m.at("case_phase"),
        "caseChanged": m.at("case_changed"),
        "records": c.recs.len(),
        "words": words,
        "recordedAt": text::when(latest),
        "commands": commands,
    })
}
