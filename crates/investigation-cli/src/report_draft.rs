//! `report draft` (ADR 0035 item 5; bn-2u2h): print the material of a
//! written report, in the shape of ADR 0035 item 2, filled from the case.
//!
//! The draft gives the title and the status line with the true state, ready
//! to keep. By default the remaining case material comes in
//! `~~~material` blocks: each conclusion statement, the explanations it
//! names and the assessments behind them, line quotes already in citation
//! form, the ones that decide first (two per named explanation: what the
//! assessments behind it cite, then what rules out a rival, then the rest
//! of the answer's evidence, shortest first; bn-1810),
//! each rival with its state words and the evidence that decided it, each
//! caveat of a conclusion and of its validating review, the objections and
//! revisions for "How the answer changed" and what would change the answer.
//! Every place where the agent must write in its own words, the finding
//! headings included, is a `<!-- write: … -->` slot. `report check` refuses
//! a slot and a material block, so the agent chooses what to keep: an
//! eval's closers kept the draft's notes verbatim when they were plain list
//! items (bn-313r). A draft is a list of material, not a report.
//!
//! It reads the case with the rules `report check` uses (the same rivals,
//! the same blockers of "Final.", the same source bytes and audience), so an
//! unedited default draft is refused only for its slots and material blocks, and
//! with the material blocks' fences taken away, only for its slots.
//! The opt-in starter puts some quotes and recorded limits in place
//! while keeping the writing slots and the notes needed to finish.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

use investigation_core::{
    absence_gate,
    classification::{Classifier, Field},
    command::RevisionRef,
    identity::{Id, Kind},
    measurement_flags,
    state::Record,
    wire::{Digest, ErrorCode, Failure},
};
use investigation_render::{
    Audience,
    export::{
        ExportSnapshot, Pin, replace_withheld,
        web::chart::{Chart, Evidence},
    },
};
use investigation_store::Store;
use investigation_view::account::{self, Explanation, Reasoning};
use serde_json::json;

use crate::{
    Global, Output,
    export::{AudienceArg, replaced_warning},
    nothing_found,
    report_check::{
        Blocker, QUOTE_CHARS, QUOTE_LINES, RivalState, final_blockers, inactive, retained_text,
        rivals, source_lines, strict_policy, strings,
    },
    selection::{select_case, workspace_argv},
    snapshot::SnapshotArgs,
};

/// Quotes per named explanation (ADR 0035 item 5: "the one or two"),
/// chosen by how directly the answer rests on them (bn-1810).
const QUOTES_PER_EXPLANATION: usize = 2;

#[derive(clap::Args)]
pub(crate) struct Args {
    /// Who the report is for: records withheld from this audience are left out.
    #[arg(long, value_enum, value_name = "AUDIENCE", default_value = "internal")]
    audience: AudienceArg,
    /// Put reusable evidence and recorded limits in place for editing.
    #[arg(long)]
    starter: bool,
    #[command(flatten)]
    snapshot: SnapshotArgs,
}

/// `report draft --help` text after the options.
pub(crate) const AFTER_HELP: &str = "\
Prints the material of a report you write for the person you answer to,
filled from the case. The title and the status line, with the case's true
state and the Full case line, are ready to keep. Each <!-- write: ... -->
slot marks text you write in your own words, in short, plain sentences: one
idea per sentence, active voice, common words. Each ~~~material block holds
notes to choose from, not text: each answer, the explanations it names and
the assessments behind them, quotes of their evidence already in citation
form (what the assessments that decide cite first), each rival with the words for its state and what decided it,
the caveats, the objections and revisions, what would change the answer.
Move the decisive quote out unchanged. You can also move a suggested chart
after checking its labels and scope. Write the rest in your own words.
Delete every material block and slot, then run report check on the file.
It refuses any left in. Nothing is written into the workspace.
Use report evidence CONCLUSION to trace one finding's sources and limits.

With --starter, directly relevant quotes may already be under their finding.
Check that they support what you write. For a single answer, plain recorded
limits and what would change the answer may already be in place. Review them,
fill the slots, and delete the remaining material blocks before checking.

Optional figures in web reports. Add a chart fence after the supporting
paragraph. Replace the example IDs with valid measured observations:

~~~chart
title: Request latency
type: before-after
data:
  Before: obs-a
  After: obs-b
~~~

If the draft suggests source: obs-ID, check the comparison against that
observation. Keep the values, units and row names together. You can edit
the title or discard the block.

For retained CSV or TSV replace data and its rows with source: src-ID,
x: LABEL_COLUMN and y: VALUE_COLUMN on separate lines. Or enter numbers
in place of IDs and add unit: ms. Keep the evidence citations in prose.
Types: comparison (default), before-after, line, scatter, stacked, heatmap,
flow, timeline. For several columns use series: A, B and comma-separated
values per row. For notes use annotate: with indented label: text rows.

Open the Summary with a short answer to the whole question. Cite the decisive
evidence and state the main limit beside it. For comparisons give one line per
workload with the baseline, result, units and scope. Distinguish proposals from
accepted decisions. Each finding lists its linked questions or flags a missing
link. A confirmed hypothesis links its question. When the evidence settles a
question, question resolve Q_ID --answer TEXT --evidence CONCL_ID links it too.
After evidence changes, draft to a new file, revise the report, run report
check and submit the revision for the same audience.

When the case is not finished, a block under the status line, and stderr,
list the finishing steps next gives, with their commands. Take them first,
then draft again. Hand over a Draft only for the steps that need someone
else, and say which. A closed case whose answer has an open objection or a
stale validation is not finished either: the block's first step reopens it.";

/// Record text made safe to print in the draft: on one line, with no
/// backtick (which would make a word a citation or a code span) and no
/// HTML comment opener (which could read as a slot).
fn plain(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('`', "'")
        .replace("<!--", "< !--")
}

/// The records this audience may not see, and the observations whose quote
/// was left out because it names one (bn-2d24). An authored mention becomes
/// fixed words, as in an export; a quote is never reworded, or it would no
/// longer be what the source says.
struct Withheld<'a> {
    is: &'a dyn Fn(Id) -> bool,
    quotes: RefCell<BTreeSet<Id>>,
}

impl Withheld<'_> {
    fn named_in(&self, text: &str) -> bool {
        !replace_withheld(text, self.is).1.is_empty()
    }
}

fn slot(what: &str) -> String {
    format!("<!-- write: {what} -->")
}

/// A block of material: notes from the case for the agent to choose from,
/// in a `~~~material` fence longer than any run of tildes in them, which
/// `report check` refuses if left in (bn-313r). The quotes inside are in
/// citation form, so one moved out as it is passes the check.
fn material(body: &str) -> String {
    let body = body.trim_end();
    let longest = body
        .lines()
        .flat_map(|line| line.split(|c| c != '~').map(str::len))
        .max()
        .unwrap_or(0);
    let fence = "~".repeat((longest + 1).max(3));
    format!("{fence}material\n{body}\n{fence}\n")
}

/// Only reuse normalized, ordinary prose as a list item. Leave markup,
/// links and display-control characters in the material for the author.
fn starter_prose(text: &str, source_names: &BTreeSet<&str>) -> bool {
    !text.is_empty()
        && !text.contains(['<', '>', '[', ']', '*', '_', '~', '&', '\\'])
        && !text.contains("://")
        && !unsafe_display(text)
        // Bare or quoted names can make a line citation in report check.
        && !source_names.iter().any(|name| {
            text.match_indices(*name).any(|(index, _)| {
                let rest = text[index + name.len()..]
                    .trim_start_matches(['"', '”', '\'', '’', ','])
                    .trim_start()
                    .to_ascii_lowercase();
                rest.starts_with("line ") || rest.starts_with("lines ")
            })
        })
}

fn unsafe_display(text: &str) -> bool {
    text.chars().any(|c| {
        (c.is_control() && c != '\t')
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
    })
}

/// The words for how a review was isolated, safe beside its ID: a
/// same-session review is never called independent or separate.
fn isolation_words(review: &Record) -> &'static str {
    if investigation_view::vocab::is_self_acceptance(&review.body) {
        return "an acceptance by its proposer, with no second actor";
    }
    if investigation_view::vocab::is_authority_acceptance(&review.body) {
        return "an acceptance by the deciding authority, not a blinded validation";
    }
    match review.body["context_isolation"].as_str() {
        Some("same_session_self_review") => "a self-review in the same session",
        Some("fresh_context_unblinded" | "fresh_context_blinded") => {
            "a review in a separate session"
        }
        Some("external_evidence_backed") => "a review backed by external evidence",
        _ => "a review",
    }
}

/// One quote ready to print: the citation line and the fenced block.
struct QuoteText {
    label: Option<String>,
    chars: usize,
    text: String,
    starter_safe: bool,
}

/// Move safe exact blocks out of the notes without recomputing or duplicating
/// them. Keep any fallback quotes in their original order.
fn reuse_quotes(quotes: &mut Vec<QuoteText>, out: &mut String, label: &str) {
    let mut wrote_label = false;
    quotes.retain(|quote| {
        if !quote.starter_safe {
            return true;
        }
        if !wrote_label {
            let _ = writeln!(out, "{label}");
            wrote_label = true;
        }
        let _ = writeln!(out, "\n{}", quote.text);
        false
    });
}

/// Up to `limit` quotes of `evidence`, in its order, skipping each
/// observation already quoted or that has no quote; marks those picked.
fn pick<'a>(
    evidence: impl Iterator<Item = &'a String>,
    limit: usize,
    quoted: &mut BTreeSet<String>,
    quote: &mut impl FnMut(&str) -> Option<QuoteText>,
) -> Vec<QuoteText> {
    let mut picked = Vec::new();
    for id in evidence {
        if picked.len() == limit {
            break;
        }
        if quoted.contains(id) {
            continue;
        }
        if let Some(text) = quote(id) {
            quoted.insert(id.clone());
            picked.push(text);
        }
    }
    picked
}

/// The fence for `lines`: longer than any run of backticks in them.
fn fence(lines: &[&str]) -> String {
    let longest = lines
        .iter()
        .flat_map(|line| line.split(|c| c != '`').map(str::len))
        .max()
        .unwrap_or(0);
    "`".repeat((longest + 1).max(3))
}

/// Only reuse a short, unambiguous row label next to the exact reading.
/// Evidence is data: no newlines, fence markers, options or free-form prose.
fn row_label(line: &str, value: &str, unit: &str) -> Option<String> {
    let line = line.trim();
    let numeric = line.strip_suffix(unit).unwrap_or(line).trim_end();
    let left = numeric.strip_suffix(value)?.trim_end_matches(' ');
    let label = left.strip_suffix(['|', ',', '\t', ':'])?.trim();
    simple_label(label)
}

fn simple_label(label: &str) -> Option<String> {
    let safe = |c: char| c.is_alphanumeric() || " -_./()%+".contains(c);
    (label.chars().count() <= 48
        && label.chars().any(char::is_alphanumeric)
        && label.chars().all(safe))
    .then(|| label.to_owned())
}

/// A single comparison within this finding. Never guess a baseline, metric
/// direction or treatment from the order of the conclusion's citations.
fn suggested_chart(
    answer: &Record,
    evidence: &Evidence<'_>,
    mut label: impl FnMut(Id) -> Option<String>,
) -> Option<String> {
    let state = evidence.state;
    if !(evidence.visible)(answer) {
        return None;
    }
    let test = &answer.body["causal_test"];
    let roles = [
        ("baseline", "Baseline"),
        ("treatment", "With change"),
        ("reversal", "Undone"),
    ];
    let causal = test.is_object();
    let refs: Vec<_> = if causal {
        roles.iter().map(|(key, _)| &test[key]).collect()
    } else {
        answer.body["support_refs"].as_array()?.iter().collect()
    };
    let mut readings = Vec::new();
    let mut reported = Vec::new();
    for reference in refs {
        let r = serde_json::from_value::<RevisionRef>(reference.clone()).ok()?;
        if !causal && r.id.kind() != Kind::Observation {
            continue;
        }
        let obs = state.current(r.id)?;
        if r != obs.reference() || !(evidence.visible)(obs) {
            return None;
        }
        if causal || obs.body["value"]["kind"] == "measurement" {
            if readings.len() == 6 {
                return None;
            }
            readings.push(obs);
        } else if obs.body["value"]["kind"] == "text" {
            reported.push(r.id);
        }
    }
    if !measurement_flags::record_flags(state, answer)?
        .flags
        .is_empty()
    {
        return None;
    }
    if readings.is_empty() && !causal {
        let spec = reported
            .into_iter()
            .take(12)
            .find_map(|id| evidence.reported_comparison(id))?;
        return Some(format!(
            "\nOptional figure from reported values. Verify the workload, labels and scope before moving it. Keep the citation.\n~~~chart\n{spec}~~~\n"
        ));
    }
    if !(2..=6).contains(&readings.len())
        || readings
            .iter()
            .map(|r| r.header.id)
            .collect::<BTreeSet<_>>()
            .len()
            != readings.len()
    {
        return None;
    }
    let first = &readings[0].body;
    let meta = &first["measurement"];
    for obs in &readings {
        let fields = &obs.body["measurement"];
        for key in ["workload", "statistic"] {
            if fields[key] != meta[key]
                || (!fields[key].is_null() && fields[key]["state"] != "known")
            {
                return None;
            }
        }
        if !causal
            && (obs.body["basis"]["artifact_ref"] != first["basis"]["artifact_ref"]
                || obs.body["basis"]["artifact_ref"].is_null())
        {
            return None;
        }
    }
    let title = if causal {
        simple_label(test["variable"].as_str()?)?
    } else {
        let workload = simple_label(meta["workload"]["value"].as_str()?)?;
        let statistic = &meta["statistic"]["value"];
        let metric = match statistic["kind"].as_str()? {
            "mean" => "Mean".to_owned(),
            "minimum" => "Minimum".to_owned(),
            "maximum" => "Maximum".to_owned(),
            "quantile" => format!("Quantile {}", statistic["quantile"].as_str()?),
            _ => return None,
        };
        format!("{metric} · {workload}")
    };
    let mut spec = format!("title: {title}\ndata:\n");
    for (index, obs) in readings.iter().enumerate() {
        let id = obs.header.id;
        let name = if causal {
            roles[index].1.to_owned()
        } else {
            label(id)?
        };
        let _ = writeln!(spec, "  {name}: {id}");
    }
    // Same unit, availability, validity and syntax rules as report check.
    Chart::parse(&spec, Some(evidence)).ok()?;
    Some(format!(
        "\nOptional figure. Check the labels and scope. Move this block beside the finding if it helps. Keep the citations.\n~~~chart\n{spec}~~~\n"
    ))
}

fn ids(list: &[impl std::fmt::Display]) -> String {
    list.iter()
        .map(|id| format!("`{id}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn run(
    store: &mut Store,
    global: &Global,
    args: Args,
    format: crate::Format,
) -> Result<Output, Failure> {
    let case = select_case(store, global.case.as_deref())?;
    let audience = args.audience.audience();
    let head_hash = args
        .snapshot
        .head_hash
        .as_deref()
        .map(str::parse::<Digest>)
        .transpose()
        .map_err(|error| Failure::new(ErrorCode::InvalidInput, error).at("--head-hash"))?;
    let pin = Pin {
        sequence: args.snapshot.snapshot,
        head_hash,
    };
    let snapshot = ExportSnapshot::read(store, case, &pin)?;
    let state = snapshot.case().state();
    let head = snapshot.case().head().clone();
    let classifier = Classifier::new(snapshot.today().unwrap_or(state));
    let policy = strict_policy(audience);
    let visible = |record: &Record, field: Field| classifier.may_show(record, field, &policy);
    let withheld = Withheld {
        is: &|id| {
            id != case
                && state
                    .current(id)
                    .is_some_and(|record| !visible(record, Field::Identity))
        },
        quotes: RefCell::default(),
    };
    let records: Vec<(String, &Record)> = state
        .records()
        .filter(|record| record.header.case_id == case)
        .map(|record| (record.header.id.to_string(), record))
        .collect();
    let shown_records: Vec<(String, &Record)> = records
        .iter()
        .filter(|(_, record)| visible(record, Field::Identity))
        .map(|(id, record)| (id.clone(), *record))
        .collect();
    // A record the draft may cite: of this case and visible.
    let cite = |id: &str| -> Option<&Record> {
        let parsed: Id = id.parse().ok()?;
        state
            .current(parsed)
            .filter(|record| record.header.case_id == case)
            .filter(|record| visible(record, Field::Identity))
    };
    // Its text, when the audience may read it.
    let text_of = |record: &Record, key: &str| -> Option<String> {
        visible(record, Field::Content)
            .then(|| record.body[key].as_str().map(plain))
            .flatten()
            .filter(|text| !text.is_empty())
    };
    let case_record = state.current(case);
    let case_visible = case_record.is_some_and(|record| visible(record, Field::Identity));
    let conclusions: Vec<&Record> = records
        .iter()
        .filter(|(_, record)| record.header.id.kind() == Kind::Conclusion)
        .filter(|(_, record)| !inactive(&record.body))
        .filter(|(_, record)| visible(record, Field::Identity))
        .map(|(_, record)| *record)
        .collect();
    let blockers = final_blockers(state, case, &conclusions);
    let final_ = blockers.is_empty() && !conclusions.is_empty();
    let account_records =
        account::Records::new(records.iter().map(|(id, record)| account::Record {
            id,
            revision: record.header.revision.0,
            body: &record.body,
            visible: classifier.may_show(record, Field::Title, &policy),
        }));
    let mut slots = 0;
    let mut slot = |what: &str| {
        slots += 1;
        slot(what)
    };

    let starter = args.starter;
    // A flat list cannot say which answer each condition qualifies. For a
    // public report the writer also needs to vet the authored prose itself.
    let single_answer_starter = starter && conclusions.len() == 1 && audience != Audience::Public;
    let source_names: BTreeSet<&str> = if single_answer_starter {
        snapshot
            .citations()
            .values()
            .flatten()
            .filter_map(|citation| citation.source.as_ref().map(|source| source.name.as_str()))
            .collect()
    } else {
        BTreeSet::new()
    };
    let reusable_prose = |text: &str| starter_prose(text, &source_names);
    let mut out = String::new();
    let title = case_record
        .filter(|record| visible(record, Field::Title))
        .and_then(|record| record.body["title"].as_str().map(plain))
        .unwrap_or_else(|| "Report".to_owned());
    let _ = writeln!(out, "# {title}\n");

    // The status line, with the true state.
    let case_words = if case_visible {
        format!("Case `{case}`")
    } else {
        "The case".to_owned()
    };
    let lifecycle = case_record
        .and_then(|record| record.body["lifecycle"].as_str())
        .unwrap_or("open");
    let answer_words: Vec<String> = conclusions
        .iter()
        .map(|record| {
            let id = record.header.id;
            if record.body["status"] == "validated" {
                let review = record.body["review_ref"]["id"].as_str().and_then(cite);
                match review {
                    Some(review) => format!(
                        "`{id}`, validated by {} (`{}`)",
                        isolation_words(review),
                        review.header.id
                    ),
                    None => format!("`{id}`, validated"),
                }
            } else {
                format!(
                    "`{id}`, {}",
                    record.body["status"].as_str().unwrap_or("recorded")
                )
            }
        })
        .collect();
    let answers = match answer_words.len() {
        0 => "No answer is recorded yet.".to_owned(),
        1 => format!("Answer {}.", answer_words[0]),
        _ => format!("Answers {}.", answer_words.join("; ")),
    };
    if final_ {
        let day = case_record
            .filter(|_| audience != Audience::Public)
            .map(|record| {
                let time = record.header.recorded_at.to_string();
                format!(", closed {}", time.chars().take(10).collect::<String>())
            })
            .unwrap_or_else(|| ", closed".to_owned());
        let _ = writeln!(
            out,
            "**Final.** {case_words}{day}. {answers} Full case: `case/index.html`.\n"
        );
    } else {
        let reasons: Vec<String> = blockers
            .iter()
            .map(|blocker| match blocker {
                Blocker::Objection {
                    conclusion,
                    objections,
                } => format!("`{conclusion}` has an open objection ({})", ids(objections)),
                Blocker::NeedsReview(conclusion) => format!("`{conclusion}` needs review"),
                Blocker::NotValidated { conclusion, status } => {
                    format!("`{conclusion}` is {status}, not validated")
                }
                Blocker::NotClosed => format!("the case is {lifecycle}, not closed"),
            })
            .collect();
        let reasons = if conclusions.is_empty() {
            "no answer is recorded".to_owned()
        } else {
            reasons.join("; ")
        };
        let _ = writeln!(
            out,
            "**Draft.** {case_words}, {lifecycle}. {answers} Not final: {reasons}. Full case: `case/index.html`.\n"
        );
    }
    // On an unfinished case, the finishing steps `next` gives, under the
    // status line and on stderr (bn-1z3i): a closer that drafted without
    // running `next` handed over a Draft it could have finished.
    let mut case_argv = workspace_argv(store.workspace());
    case_argv.extend(["--case".into(), case.to_string()]);
    let mut finishing = investigation_core::finishing::case_finishing_steps(state, case)?;
    crate::review_routes::for_declared_session(
        &mut finishing,
        state,
        snapshot.case().sessions(),
        global,
    );
    let finishing_value = crate::next::finishing_json(&finishing, &case_argv);
    let unfinished = (!final_ && !finishing.steps.is_empty())
        .then(|| unfinished_text(&finishing, &finishing_value, &case_argv));
    if let Some(text) = &unfinished {
        let _ = writeln!(out, "{}", material(text));
    }

    let mut blocks = usize::from(unfinished.is_some());
    // Give the writer the state of the reader's report, even before close
    // (when `next` still leads with the remaining investigation work).
    let mut handoff = String::new();
    for (id, record) in &shown_records {
        if !matches!(record.header.id.kind(), Kind::Decision | Kind::Report)
            || !visible(record, Field::Content)
        {
            continue;
        }
        match record.header.id.kind() {
            Kind::Report if record.body["audience"] == audience.as_str() => {
                let index = investigation_core::freshness::FreshnessIndex::build(state, case);
                if index.assess(state, record).needs_review() {
                    let _ = writeln!(
                        handoff,
                        "The submitted report {id} needs review. Check what changed with show {id}. Revise the affected claims and citations, run report check and submit a new revision for the same audience."
                    );
                }
            }
            Kind::Decision => match record.body["lifecycle"].as_str() {
                Some("proposed") => {
                    let _ = writeln!(
                        handoff,
                        "Decision `{id}` is a proposal. Say what remains to decide."
                    );
                }
                Some("accepted") => {
                    let _ = writeln!(
                        handoff,
                        "Decision `{id}` was accepted. Check its current standing before recommending action."
                    );
                }
                _ => {}
            },
            _ => {}
        }
    }
    if !handoff.is_empty() {
        blocks += 1;
        let _ = writeln!(out, "{}", material(&handoff));
    }

    let _ = writeln!(out, "## Summary\n");
    let _ = writeln!(
        out,
        "{}\n",
        slot(
            "the answer to the whole question in one or two sentences. Cite the decisive observation and state the main limit beside the result. If the evidence answers only part, say which. For comparisons give one line per workload with baseline, result, units, scope and source. The status line gives the review status"
        )
    );
    let _ = writeln!(
        out,
        "**What to do:** {}\n",
        slot(
            "list outstanding work and what the reader should do next, if anything. Distinguish proposed decisions from accepted ones"
        )
    );

    // Findings: one per current conclusion.
    let _ = writeln!(out, "## Findings\n");
    let mut caveats: Vec<String> = Vec::new();
    let mut review_caveats: Vec<String> = Vec::new();
    let mut withdrawn_caveats: Vec<(String, String)> = Vec::new();
    let mut would_change: Vec<String> = Vec::new();
    let mut all_rivals = Vec::new();
    let mut history: Vec<String> = Vec::new();
    for (index, record) in conclusions.iter().enumerate() {
        let id = record.header.id.to_string();
        let statement = text_of(record, "statement").unwrap_or_else(|| "(withheld)".to_owned());
        let _ = writeln!(
            out,
            "### {}. {}\n",
            index + 1,
            slot("what this finding shows, as a short claim in plain words")
        );
        let _ = writeln!(
            out,
            "{}\n",
            slot(if starter {
                "write the finding and its scope. Check any quote already in place against your claim. Move any other decisive quote unchanged, with its fence directly under the citation. Delete the material block"
            } else {
                "this finding in short, plain sentences, from the material below; add a numbered finding for each further point. Move the decisive quote out unchanged, directly under its citation with no blank line. Delete the material block"
            })
        );
        let scope = text_of(record, "scope")
            .map(|scope| format!(" Scope: {scope}."))
            .unwrap_or_default();
        // The notes of this finding, inside its material block.
        let mut notes = format!("Answer `{id}` says: \"{statement}\".{scope}\n");
        let account = account_records.account(&id);
        // Reuse the short labels while selecting quotes. Do not retain or
        // re-read every full excerpt just to construct a suggestion.
        let mut labels = BTreeMap::new();
        let mut quote_for = |id: &str| {
            let q = quote(store, state, &snapshot, id, &cite, &visible, &withheld)?;
            if let Some(label) = &q.label {
                labels.insert(id.to_owned(), label.clone());
            }
            Some(q)
        };
        let mut quoted: BTreeSet<String> = BTreeSet::new();
        // Quotes in groups, each with what it is evidence of.
        let mut quotes: Vec<(String, Vec<QuoteText>)> = Vec::new();
        let mut reused_quotes = String::new();
        let may_reuse_quotes = starter && visible(record, Field::Content);
        if let Some(account) = &account {
            let questions = account_records.linked_questions(account);
            if questions.is_empty() {
                let _ = writeln!(
                    notes,
                    "No visible question link for `{id}`. State the scope of this finding. If it settles a question, use question resolve Q_ID --answer TEXT --evidence {id} and draft again. Otherwise leave the question open."
                );
            }
            for question in questions {
                if let Some(q) = cite(&question) {
                    let wording = text_of(q, "wording")
                        .map(|text| format!(": \"{text}\""))
                        .unwrap_or_default();
                    let _ = writeln!(notes, "Linked question `{question}`{wording}");
                }
            }
            for explanation in &account.confirmed {
                let Some(hypothesis) = cite(&explanation.id) else {
                    continue;
                };
                // The answer's own relation, not a verdict of the draft's:
                // a hedged answer names a candidate (bn-313r).
                let _ = writeln!(
                    notes,
                    "Answer `{id}` names `{}`{}: \"{}\".",
                    explanation.id,
                    match explanation.via {
                        Some(account::Via::CausalFactors) => " as a causal factor",
                        _ => "",
                    },
                    text_of(hypothesis, "statement").unwrap_or_default()
                );
                for reasoning in &explanation.support {
                    let _ = writeln!(
                        notes,
                        "- {}",
                        reasoning_line("supports it", reasoning, &cite)
                    );
                }
                // The deciding quotes: the evidence of the assessments
                // that support it, in the order they cite it (bn-1810).
                let evidence = explanation
                    .support
                    .iter()
                    .flat_map(|reasoning| reasoning.evidence.iter());
                let mut picked = pick(
                    evidence,
                    QUOTES_PER_EXPLANATION,
                    &mut quoted,
                    &mut quote_for,
                );
                let label = format!("For `{}`:", explanation.id);
                if may_reuse_quotes
                    && visible(hypothesis, Field::Content)
                    && explanation.support.iter().all(|reasoning| {
                        cite(&reasoning.assessment).is_some_and(|r| visible(r, Field::Content))
                    })
                {
                    reuse_quotes(&mut picked, &mut reused_quotes, &label);
                }
                if !picked.is_empty() {
                    quotes.push((label, picked));
                }
            }
            if !starter || visible(record, Field::Content) {
                would_change.extend(account.would_change.iter().map(|item| plain(&item.text)));
            }
            for rival in rivals(account, &shown_records) {
                if !all_rivals
                    .iter()
                    .any(|known: &crate::report_check::Rival| known.id == rival.id)
                {
                    all_rivals.push(rival);
                }
            }
        }
        // The four parts of a claim that nothing was found, with the control's
        // own words first among the quotes (bn-qjv7).
        if visible(record, Field::Content)
            && (absence_gate::claims_absence(record) || nothing_found::unmarked(record))
        {
            let shown = |id: Id| cite(&id.to_string()).map(|_| id.to_string());
            let claims: Vec<_> = absence_gate::absence_claims(state, record)
                .into_iter()
                .filter(|claim| {
                    cite(&claim.record_ref.id.to_string())
                        .is_some_and(|assessment| visible(assessment, Field::Content))
                })
                .collect();
            let _ = writeln!(
                notes,
                "This finding says nothing was found. Say all four of these in it, and cite the control and an attempt. {}",
                nothing_found::NOT_JUDGED
            );
            for claim in &claims {
                notes.push_str(&nothing_found::draft_lines(claim, &shown));
            }
            let lacks = if absence_gate::claims_absence(record) {
                nothing_found::lacks(state, record)
            } else {
                vec!["the case does not hold what it rests on".to_owned()]
            };
            if !lacks.is_empty() {
                let _ = writeln!(
                    notes,
                    "It reads as inconclusive, not as clean: {}. {}\nOr say in the finding that it is inconclusive.",
                    lacks.join("; "),
                    nothing_found::how(&case_argv, state, record)
                );
            }
            for (label, refs) in [
                (
                    "The control, where the test did show it:",
                    claims.iter().flat_map(|c| &c.controls).collect::<Vec<_>>(),
                ),
                (
                    "What was tried:",
                    claims.iter().flat_map(|c| &c.attempts).collect(),
                ),
            ] {
                let ids: Vec<String> = refs
                    .iter()
                    .map(|reference| reference.id.to_string())
                    .collect();
                let picked = pick(
                    ids.iter(),
                    QUOTES_PER_EXPLANATION,
                    &mut quoted,
                    &mut quote_for,
                );
                if !picked.is_empty() {
                    quotes.push((label.to_owned(), picked));
                }
            }
        }
        // A record against the answer that a later assessment answered
        // (bn-ohe6): it still counts, so the finding asks whether it stands.
        notes.push_str(&answered_lines(state, case, record, &case_argv, &cite));
        let support: Vec<String> = record.body["support_refs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|reference| reference["id"].as_str())
            .filter(|id| cite(id).is_some())
            .map(str::to_owned)
            .collect();
        if !support.is_empty() {
            let _ = writeln!(notes, "Evidence the answer cites: {}.", ids(&support));
        }
        // Up to two quotes per named explanation (at least two per answer):
        // after the explanations' own, what rules out a rival, in the
        // order its assessments and disposition cite it, then the rest of
        // the evidence the answer cites, shortest first (bn-1810).
        let named = account
            .as_ref()
            .map_or(0, |account| account.confirmed.len());
        let budget = QUOTES_PER_EXPLANATION * named.max(1);
        let mut left = budget.saturating_sub(quoted.len());
        if let Some(account) = &account {
            for rival in &account.ruled_out {
                if left == 0 {
                    break;
                }
                let evidence = rival
                    .against
                    .iter()
                    .flat_map(|reasoning| reasoning.evidence.iter())
                    .chain(rival.disposition.iter().flat_map(|d| d.evidence.iter()));
                let picked = pick(evidence, left, &mut quoted, &mut quote_for);
                left -= picked.len();
                if !picked.is_empty() {
                    let label = if cite(&rival.id).is_some() {
                        format!("Evidence that `{}` is ruled out:", rival.id)
                    } else {
                        "Evidence that rules out a rival:".to_owned()
                    };
                    quotes.push((label, picked));
                }
            }
        }
        if left > 0 {
            let mut rest: Vec<QuoteText> = support
                .iter()
                .filter(|id| !quoted.contains(*id))
                .filter_map(|id| quote_for(id))
                .collect();
            // Stable: equal lengths keep the answer's order.
            rest.sort_by_key(|quote| quote.chars);
            rest.truncate(left);
            if may_reuse_quotes && named == 0 && quoted.is_empty() {
                reuse_quotes(&mut rest, &mut reused_quotes, "Evidence the answer cites:");
            }
            if !rest.is_empty() {
                let label = if named == 0 && quotes.is_empty() {
                    "Evidence the answer cites, shortest first:"
                } else {
                    "Other evidence the answer cites, shortest first:"
                };
                quotes.push((label.to_owned(), rest));
            }
        }
        if !quotes.is_empty() {
            notes.push_str("\nQuotes in citation form, the evidence that decides first:\n");
        }
        for (label, group) in &quotes {
            let _ = write!(notes, "\n{label}\n");
            for quote in group {
                let _ = write!(notes, "\n{}", quote.text);
            }
        }
        let evidence = Evidence {
            state,
            case,
            submitted: None,
            visible: &|r| visible(r, Field::Identity) && visible(r, Field::Content),
            text: &|artifact| retained_text(store, Some(artifact)),
        };
        let disputed = blockers.iter().any(|b| match b {
            Blocker::NeedsReview(id) | Blocker::Objection { conclusion: id, .. } => {
                *id == record.header.id
            }
            _ => false,
        });
        if !disputed
            && let Some(figure) = suggested_chart(record, &evidence, |id| {
                let id = id.to_string();
                labels
                    .remove(&id)
                    .or_else(|| {
                        quote(store, state, &snapshot, &id, &cite, &visible, &withheld)?.label
                    })
            })
            // Its row names are the source's, so it is not reworded either.
            && !withheld.named_in(&figure)
        {
            notes.push_str(&figure);
        }
        out.push_str(&reused_quotes);
        blocks += 1;
        let _ = writeln!(out, "{}", material(&notes));
        if visible(record, Field::Content) {
            caveats.extend(strings(&record.body["caveats"]).iter().map(|c| plain(c)));
            would_change.extend(
                strings(&record.body["would_change"])
                    .iter()
                    .map(|c| plain(c)),
            );
        }
        if let Some(review) = record.body["review_ref"]["id"].as_str().and_then(cite)
            && visible(review, Field::Content)
        {
            review_caveats.extend(strings(&review.body["caveats"]).iter().map(|c| plain(c)));
        }
        // An objection a reviewer withdrew because what would settle it
        // cannot be obtained is a review caveat (bn-185e), on whichever
        // review recorded it: a limit of the answer (bn-2pad).
        for (review_id, review) in &records {
            if review.header.id.kind() != Kind::Review
                || review.body["subject_ref"]["id"].as_str() != Some(id.as_str())
                || !visible(review, Field::Content)
                || (starter && !visible(review, Field::Identity))
            {
                continue;
            }
            for caveat in strings(&review.body["caveats"]) {
                let caveat = plain(&caveat);
                if crate::shortcuts::not_obtainable_caveat(&caveat)
                    && !review_caveats.contains(&caveat)
                    && !withdrawn_caveats.iter().any(|(_, seen)| *seen == caveat)
                {
                    withdrawn_caveats.push((review_id.clone(), caveat));
                }
            }
        }
        history.extend(changes(state, record, &records, &cite, &text_of));
    }
    if conclusions.is_empty() {
        let _ = writeln!(out, "{}\n", slot("what the case found so far"));
    }

    // The options of an answered choice other than the chosen one, each a
    // rival under its own label (bn-yni5): one still proposed comes with
    // the commands that rule it out or keep it.
    let option_notes = option_lines(state, case, &case_argv, &cite, &text_of);
    // What else we considered: each rival with its state words.
    if !all_rivals.is_empty() || !option_notes.is_empty() {
        let _ = writeln!(out, "## What else we considered\n");
        let _ = writeln!(
            out,
            "{}\n",
            slot(if starter && option_notes.is_empty() {
                "keep each rival's backticked hypothesis ID and its state (ruled out, open, set aside) together. Explain the alternative and cite the deciding evidence. Delete the material block"
            } else if option_notes.is_empty() {
                "each rival in plain words where you first name it, with the case's word for its state (ruled out, open, set aside) and the evidence that decided it; then delete the material block"
            } else {
                "each rival in plain words where you first name it, with the case's word for its state (ruled out, open, set aside) and the evidence that decided it. Name each option by its own label as the case words it (for example \"Option C\"), not only by what a hypothesis says of it; for an option with no disposition, record one first with a command from the material. Then delete the material block"
            })
        );
        let mut notes = String::new();
        for rival in &all_rivals {
            let record = cite(&rival.id);
            let statement = record
                .and_then(|record| text_of(record, "statement"))
                .unwrap_or_default();
            let words = match rival.state {
                RivalState::RuledOut => "Ruled out",
                RivalState::Open => "Open",
                RivalState::SetAside => "Set aside",
            };
            let why = rival.why.trim_start_matches("still open; ");
            let mut line = format!("- `{}` \"{statement}\": {words}: {}.", rival.id, plain(why));
            let explanation = account_records
                .account(&rival.conclusion)
                .and_then(|account| {
                    account
                        .ruled_out
                        .into_iter()
                        .chain(account.kept_open)
                        .chain(account.named_against)
                        .chain(account.unaddressed)
                        .find(|explanation| explanation.id == rival.id)
                });
            if let Some(explanation) = &explanation {
                line.push_str(&decided(explanation, &cite));
            } else if let Some(record) = record
                && let Some(reason) = record.body["disposition"]["reason"]
                    .as_str()
                    .or_else(|| record.body["disposition_reason"].as_str())
            {
                let _ = write!(line, " {}.", plain(reason));
            }
            let _ = writeln!(notes, "{line}");
        }
        notes.push_str(&option_notes.join(""));
        blocks += 1;
        let _ = writeln!(out, "{}", material(&notes));
    }

    // Superseded and retracted answers.
    for (id, record) in &shown_records {
        if record.header.id.kind() == Kind::Conclusion
            && matches!(
                record.body["status"].as_str(),
                Some("superseded" | "retracted")
            )
        {
            let statement = text_of(record, "statement").unwrap_or_default();
            let how = match record.body["successor_ref"]["id"].as_str().and_then(cite) {
                Some(successor) => format!("superseded by `{}`", successor.header.id),
                None => record.body["status"]
                    .as_str()
                    .unwrap_or("withdrawn")
                    .to_owned(),
            };
            let reason = text_of(record, "change_reason")
                .map(|reason| format!(": {reason}"))
                .unwrap_or_default();
            history.push(format!("- `{id}` \"{statement}\": {how}{reason}."));
        }
    }
    if !history.is_empty() {
        let _ = writeln!(out, "## How the answer changed\n");
        let _ = writeln!(
            out,
            "{}\n",
            slot(
                "one line per version: what it said, and what changed it; then delete the material block"
            )
        );
        blocks += 1;
        let _ = writeln!(out, "{}", material(&history.join("\n")));
    }

    let _ = writeln!(out, "## Limits\n");
    let limits: Vec<String> = caveats
        .iter()
        .map(|caveat| format!("- {caveat}"))
        .chain(
            review_caveats
                .iter()
                .map(|caveat| format!("- From the review: {caveat}")),
        )
        .chain(withdrawn_caveats.iter().map(|(review, caveat)| {
            format!("- From review `{review}`, an objection withdrawn as not obtainable: {caveat}")
        }))
        .collect();
    let reuse_limits = single_answer_starter
        && !limits.is_empty()
        && caveats
            .iter()
            .chain(&review_caveats)
            .chain(withdrawn_caveats.iter().map(|(_, text)| text))
            .all(|text| reusable_prose(text));
    let _ = writeln!(
        out,
        "{}\n",
        slot(match (limits.is_empty(), withdrawn_caveats.is_empty()) {
            (false, true) if reuse_limits =>
                "verify the recorded limits below and add any missing limit",
            (false, false) if reuse_limits =>
                "verify the recorded limits below, including any objection withdrawn as not obtainable. Add any missing limit. The answer's statement need not weaken for that objection unless evidence contradicts the answer",
            (true, _) => "the limits in plain words",
            (false, true) => {
                "the limits in plain words: say or deal with each caveat of the material below once, in your own words; then delete the material block"
            }
            (false, false) => {
                "the limits in plain words: say or deal with each caveat of the material below once, in your own words; then delete the material block. An objection withdrawn as not obtainable is a limit and belongs here: the answer's statement need not weaken for it unless evidence contradicts the answer"
            }
        })
    );
    if reuse_limits {
        let _ = writeln!(out, "{}\n", limits.join("\n"));
    } else if !limits.is_empty() {
        blocks += 1;
        let _ = writeln!(out, "{}", material(&limits.join("\n")));
    }

    let _ = writeln!(out, "## What would change this\n");
    let mut seen = BTreeSet::new();
    let changes: Vec<&String> = would_change
        .iter()
        .filter(|item| seen.insert(item.as_str()))
        .collect();
    let reuse_changes = single_answer_starter
        && !changes.is_empty()
        && changes.iter().all(|text| reusable_prose(text));
    let changes: Vec<String> = changes.iter().map(|item| format!("- {item}")).collect();
    let _ = writeln!(
        out,
        "{}\n",
        slot(if changes.is_empty() {
            "what evidence would change the answer, in plain words"
        } else if reuse_changes {
            "check that the conditions below say what evidence would change this answer"
        } else {
            "what evidence would change the answer, in plain words, from the material below; then delete the material block"
        })
    );
    if reuse_changes {
        let _ = writeln!(out, "{}\n", changes.join("\n"));
    } else if !changes.is_empty() {
        blocks += 1;
        let _ = writeln!(out, "{}", material(&changes.join("\n")));
    }
    let _ = writeln!(out, "---");
    let _ = writeln!(
        out,
        "Terms: {}",
        slot("define each word a reader outside the project would not know")
    );
    let (out, replaced) = replace_withheld(&out, withheld.is);
    let left_out = withheld.quotes.take();

    let mut prefix = workspace_argv(store.workspace());
    prefix.extend(["--case".into(), case.to_string()]);
    let mut check = prefix;
    check.extend([
        "report".to_owned(),
        "check".to_owned(),
        "report.md".to_owned(),
        "--audience".to_owned(),
        audience.as_str().to_owned(),
    ]);
    let value = json!({
        "case": case.to_string(),
        "snapshot": {"sequence": head.sequence, "head_hash": head.head_hash.to_string()},
        "audience": audience.as_str(),
        "status": if final_ { "final" } else { "draft" },
        "slots": slots,
        "material": blocks,
        "draft": out,
    });
    let mut output = Output::success("report_draft", value, out.trim_end().to_owned());
    output.set_field("next", json!([{"kind": "local_read", "argv": check}]));
    let mut notice = String::new();
    if let Some(text) = unfinished {
        output.set_field("finishing", finishing_value);
        if format != crate::Format::Json {
            notice = text;
        }
    }
    // For the person who runs the command, never in the draft (bn-2d24).
    if let Some(warning) = replaced_warning(replaced.len()) {
        output.set_field("replaced", json!(replaced));
        let _ = writeln!(notice, "{warning}");
    }
    if !left_out.is_empty() {
        output.set_field("quotes_left_out", json!(left_out));
        let _ = writeln!(
            notice,
            "warning: left out the quote of {}: the quote or its file name names a record withheld \
             from this audience, and neither is ever reworded.",
            ids(&left_out.iter().collect::<Vec<_>>())
        );
    }
    output.set_notice(notice);
    Ok(output)
}

/// One material line per current assessment against `conclusion`, or for its
/// rival, that a later assessment of the same hypothesis answered on newer
/// evidence (bn-ohe6, `answer_hedge::footing`'s `answered`), with the two
/// commands that settle it: supersede it, or name its evidence against the
/// answer. Support for a rival the answer rules out on contrary evidence
/// does not count against it; its line offers the supersede only. A line is
/// written only when the audience may see every record it names.
fn answered_lines<'r>(
    state: &'r investigation_core::state::State,
    case: Id,
    conclusion: &Record,
    case_argv: &[String],
    cite: &dyn Fn(&str) -> Option<&'r Record>,
) -> String {
    let footing = investigation_core::answer_hedge::footing(
        state,
        case,
        &conclusion.body,
        Some(conclusion.header.id),
    );
    let command = |words: &[String]| {
        let mut argv = case_argv.to_vec();
        argv.extend(words.iter().cloned());
        crate::display_argv(&argv)
    };
    let concl = conclusion.header.id.to_string();
    let named: Vec<String> = conclusion.body["contradiction_refs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|reference| reference["id"].as_str().map(str::to_owned))
        .collect();
    let mut lines = String::new();
    for answered in &footing.answered {
        let shown = std::iter::once(&answered.assessment)
            .chain([&answered.hypothesis])
            .chain(&answered.by)
            .chain(&answered.evidence)
            .all(|id| cite(&id.to_string()).is_some());
        if !shown {
            continue;
        }
        let id = answered.assessment.to_string();
        let evidence: Vec<String> = answered.evidence.iter().map(Id::to_string).collect();
        let mut supersede: Vec<String> = ["assessment", "supersede", &id, "--relation", "RELATION"]
            .map(str::to_owned)
            .to_vec();
        for cited in &evidence {
            supersede.extend(["--evidence".to_owned(), cited.clone()]);
        }
        supersede.extend(["--reason", "TEXT", "--why", "TEXT"].map(str::to_owned));
        let relation = if answered.relation == "contradicts" {
            format!("contradicts `{}`", answered.hypothesis)
        } else {
            format!(
                "supports `{}`, a rival of this answer,",
                answered.hypothesis
            )
        };
        let by = format!(
            "{} later weigh{} newer evidence the other way, and nothing revised `{id}`",
            ids(&answered.by),
            if answered.by.len() == 1 { "s" } else { "" },
        );
        if !answered.counts {
            // Support for a rival the answer rules out on contrary evidence:
            // the answer has weighed it, so only its own standing is asked.
            let _ = writeln!(
                lines,
                "- `{id}` {relation} still stands in the case, but {by}. If it no longer stands, supersede it with the judgement that stands now: `{}`; if it does, say in What else we considered why the rival is ruled out all the same.",
                command(&supersede),
            );
            continue;
        }
        // `--contradiction` replaces the list: repeat what the answer names.
        let mut named = named.clone();
        for cited in &evidence {
            if !named.contains(cited) {
                named.push(cited.clone());
            }
        }
        let mut keep: Vec<String> = ["conclusion", "amend", &concl].map(str::to_owned).to_vec();
        for cited in &named {
            keep.extend(["--contradiction".to_owned(), cited.clone()]);
        }
        keep.extend(["--reason".to_owned(), "TEXT".to_owned()]);
        let _ = writeln!(
            lines,
            "- `{id}` {relation} and still counts against this answer, but {by}. Is it still current? If it no longer stands, supersede it with the judgement that stands now: `{}`; if it does, name it against the answer and say why in the finding: `{}`. Until one of them is recorded, a hedge in the answer rests on it.",
            command(&supersede),
            command(&keep),
        );
    }
    lines
}

/// One material line per option of an answered question that no live
/// Decision selects (bn-yni5), labelled as the case words it, with its
/// state; a proposed one names the `option dispose` commands that rule it
/// out (on a criterion a comparison says it fails, when there is one) or
/// mark it eligible. Options the audience may not see are left out.
fn option_lines<'r>(
    state: &'r investigation_core::state::State,
    case: Id,
    case_argv: &[String],
    cite: &dyn Fn(&str) -> Option<&'r Record>,
    text_of: &dyn Fn(&Record, &str) -> Option<String>,
) -> Vec<String> {
    let command = |words: &[&str]| {
        let mut argv = case_argv.to_vec();
        argv.extend(words.iter().map(|word| (*word).to_owned()));
        crate::display_argv(&argv)
    };
    let mut lines = Vec::new();
    for option in investigation_core::finishing::answered_options(state, case) {
        let id = option.option.id.to_string();
        let Some(record) = cite(&id) else {
            continue;
        };
        if option.selected {
            continue;
        }
        let label = text_of(record, "description")
            .map(|label| format!(" \"{label}\""))
            .unwrap_or_default();
        let reason = text_of(record, "disposition_reason")
            .map(|reason| format!(": {reason}"))
            .unwrap_or_default();
        let line = match option.lifecycle.as_str() {
            "proposed" => {
                let criterion = option
                    .failed_criteria
                    .first()
                    .map_or_else(|| "CRIT_ID".to_owned(), |c| c.id.to_string());
                format!(
                    "- Option `{id}`{label}: no disposition recorded, so the case does not say whether it was set aside. Rule it out: `{}`; or mark it eligible and say why (a contender not chosen, or the answer's own choice): `{}`.",
                    command(&[
                        "option",
                        "dispose",
                        &id,
                        "--lifecycle",
                        "ruled_out",
                        "--criterion",
                        &criterion,
                        "--reason",
                        "TEXT",
                    ]),
                    command(&[
                        "option",
                        "dispose",
                        &id,
                        "--lifecycle",
                        "eligible",
                        "--reason",
                        "TEXT",
                    ]),
                )
            }
            "ruled_out" => {
                let on = record.body["criterion_ref"]["id"]
                    .as_str()
                    .and_then(cite)
                    .map(|criterion| format!(" on `{}`", criterion.header.id))
                    .unwrap_or_default();
                format!("- Option `{id}`{label}: Ruled out{on}{reason}.")
            }
            "eligible" => format!(
                "- Option `{id}`{label}: Open, eligible and not selected by a decision{reason}."
            ),
            other => format!("- Option `{id}`{label}: Set aside ({other}){reason}."),
        };
        lines.push(format!("{line}\n"));
    }
    lines
}

/// The lead sentence of an unfinished case's finishing steps in a draft.
pub(crate) const UNFINISHED_LEAD: &str = "The case is not finished. Finish it first, then draft again; hand over a Draft only for the steps that need someone else, and say which.";

/// What `report draft` says of an unfinished case (bn-1z3i): the lead, then
/// each finishing step `next` gives, numbered, with its commands and review
/// routes. `value` is `next::finishing_json`'s object.
fn unfinished_text(
    finishing: &investigation_core::finishing::FinishingSteps,
    value: &serde_json::Value,
    case_argv: &[String],
) -> String {
    let count = finishing.steps.len();
    let mut next = case_argv.to_vec();
    next.push("next".into());
    // A closed case to reopen (bn-26ba): the lead says so, with the command.
    let lead = if finishing.status == investigation_core::finishing::FinishingStatus::Reopen {
        let mut reopen = case_argv.to_vec();
        reopen.extend(["case", "reopen", "--reason", "TEXT"].map(str::to_owned));
        format!(
            "The case is closed, but its answer has an open objection or a validation that needs \
             review, so it must be reopened to finish: {}. Then take the steps below, which end in \
             closing it again, and draft again; hand over a Draft only for the steps that need \
             someone else, and say which.",
            crate::display_argv(&reopen)
        )
    } else {
        UNFINISHED_LEAD.to_owned()
    };
    format!(
        "{lead}\n{count} finishing step{} remain{}, as next gives {}:\n{}After each step, run {} to see what is left.\n",
        if count == 1 { "" } else { "s" },
        if count == 1 { "s" } else { "" },
        if count == 1 { "it" } else { "them" },
        crate::next::finishing_plan_text(finishing, value, ""),
        crate::display_argv(&next)
    )
}

/// "`assess-1` supports it: REASON; evidence `obs-1`, `obs-2`."
fn reasoning_line<'a>(
    relation: &str,
    reasoning: &Reasoning,
    cite: &impl Fn(&str) -> Option<&'a Record>,
) -> String {
    let assessment = if cite(&reasoning.assessment).is_some() {
        format!("`{}` {relation}", reasoning.assessment)
    } else {
        format!("An assessment {relation}")
    };
    let evidence: Vec<String> = reasoning
        .evidence
        .iter()
        .filter(|id| cite(id).is_some())
        .cloned()
        .collect();
    let evidence = if evidence.is_empty() {
        String::new()
    } else {
        format!("; evidence {}", ids(&evidence))
    };
    format!("{assessment}: {}{evidence}.", plain(&reasoning.reason))
}

/// What decided a rival: its disposition, its kept-open reason and the
/// assessments against it, on the same line.
fn decided<'a>(explanation: &Explanation, cite: &impl Fn(&str) -> Option<&'a Record>) -> String {
    let mut out = String::new();
    if let Some(disposition) = &explanation.disposition {
        let evidence: Vec<String> = disposition
            .evidence
            .iter()
            .filter(|id| cite(id).is_some())
            .cloned()
            .collect();
        let _ = write!(out, " Disposed: {}", plain(&disposition.reason));
        if !evidence.is_empty() {
            let _ = write!(out, " (evidence {})", ids(&evidence));
        }
        out.push('.');
    }
    if let Some(reason) = &explanation.open_reason {
        let _ = write!(out, " Why: {}.", plain(reason));
    }
    for reasoning in &explanation.against {
        let _ = write!(
            out,
            " {}",
            reasoning_line("argues against it", reasoning, cite)
        );
    }
    out
}

/// One version of a conclusion's statement: the record revisions it spans
/// and why the next version changed it.
struct Version {
    statement: String,
    first: u64,
    last: u64,
    why: Option<String>,
}

impl Version {
    const fn new(statement: String, revision: u64) -> Self {
        Self {
            statement,
            first: revision,
            last: revision,
            why: None,
        }
    }
}

/// The "How the answer changed" lines of one conclusion: each version of
/// its statement and what changed it, each review of it and each
/// objection to it. Empty when no review objected, no objection was raised
/// and the statement never changed.
fn changes<'a>(
    state: &'a investigation_core::state::State,
    record: &Record,
    records: &[(String, &'a Record)],
    cite: &impl Fn(&str) -> Option<&'a Record>,
    text_of: &impl Fn(&Record, &str) -> Option<String>,
) -> Vec<String> {
    let id = record.header.id.to_string();
    let mut lines = Vec::new();
    // Versions: the revisions where the statement changed, each with the
    // reason the next one gave and the record revisions it spans, so that
    // "version 3" and a record's "rev 8" can be told apart (bn-313r).
    let mut versions: Vec<Version> = Vec::new();
    for revision in state.history(record.header.id) {
        let Some(statement) = text_of(revision, "statement") else {
            continue;
        };
        let number = revision.header.revision.0;
        match versions.last_mut() {
            Some(last) if last.statement == statement => last.last = number,
            Some(last) => {
                last.why = text_of(revision, "change_reason");
                versions.push(Version::new(statement, number));
            }
            None => versions.push(Version::new(statement, number)),
        }
    }
    if versions.len() > 1 {
        let count = versions.len();
        for (index, version) in versions.iter().enumerate() {
            let after = if index + 1 == count {
                " This is the current answer.".to_owned()
            } else {
                version
                    .why
                    .as_ref()
                    .map(|why| format!(" Changed: {why}."))
                    .unwrap_or_default()
            };
            let revisions = if version.first == version.last {
                format!("revision {}", version.first)
            } else {
                format!("revisions {}\u{2013}{}", version.first, version.last)
            };
            lines.push(format!(
                "- `{id}` version {} ({revisions} of the record): \"{}\".{after}",
                index + 1,
                version.statement
            ));
        }
    }
    let about = |kind: Kind| -> Vec<&(String, &Record)> {
        records
            .iter()
            .filter(|(other, _)| cite(other).is_some())
            .filter(|(_, other)| {
                other.header.id.kind() == kind && other.body["subject_ref"]["id"] == id.as_str()
            })
            .collect()
    };
    let reviews = about(Kind::Review);
    let objections = about(Kind::Objection);
    for (review_id, review) in &reviews {
        let verdict = review.body["verdict"].as_str().unwrap_or("recorded");
        let validated = record.body["review_ref"]["id"] == review_id.as_str();
        lines.push(format!(
            "- `{review_id}`, {}: {verdict}{}.",
            isolation_words(review),
            if validated {
                "; it validated the answer"
            } else {
                ""
            }
        ));
    }
    for (objection_id, objection) in &objections {
        let statement = text_of(objection, "statement").unwrap_or_default();
        let status = objection.body["status"].as_str().unwrap_or("open");
        let settled = text_of(objection, "resolution_reason")
            .map(|reason| format!(": {reason}"))
            .unwrap_or_default();
        lines.push(format!(
            "- `{objection_id}` \"{statement}\": {status}{settled}."
        ));
    }
    let objected = !objections.is_empty()
        || reviews
            .iter()
            .any(|(_, review)| review.body["verdict"] != "supports");
    if objected || versions.len() > 1 || reviews.len() > 1 {
        lines
    } else {
        Vec::new()
    }
}

/// The quote of one observation's first line passage, in citation form,
/// when its source bytes are retained and visible: the whole passage, or
/// its leading lines that fit the check's quote limits.
fn quote<'a>(
    store: &Store,
    state: &investigation_core::state::State,
    snapshot: &ExportSnapshot,
    observation: &str,
    cite: &impl Fn(&str) -> Option<&'a Record>,
    visible: &impl Fn(&Record, Field) -> bool,
    withheld: &Withheld<'_>,
) -> Option<QuoteText> {
    let record = cite(observation)?;
    if record.header.id.kind() != Kind::Observation
        || !visible(record, Field::Content)
        || inactive(&record.body)
        || record.body["validity"].as_str().unwrap_or("unknown") != "valid"
    {
        return None;
    }
    let citation = snapshot
        .citations()
        .get(&record.header.id)?
        .iter()
        .find(|citation| citation.lines.is_some())?;
    let span = citation.lines?;
    let name = citation.source.as_ref()?.name.clone();
    let source_visible = citation
        .source
        .as_ref()
        .and_then(|source| source.id.parse::<Id>().ok())
        .and_then(|id| state.current(id))
        .is_none_or(|source| visible(source, Field::Content));
    let artifact = citation
        .artifact
        .as_deref()
        .and_then(|id| id.parse::<Id>().ok())
        .and_then(|id| state.current(id));
    if name.contains('`')
        || !source_visible
        || artifact.is_some_and(|artifact| !visible(artifact, Field::Content))
    {
        return None;
    }
    let text = retained_text(store, artifact)?;
    let all = source_lines(&text, span.start, span.end);
    let wanted = usize::try_from(span.end - span.start + 1).ok()?;
    if all.len() != wanted || all.iter().any(|line| line.contains("<!-- write:")) {
        return None;
    }
    // The file name is part of the citation the check resolves.
    if withheld.named_in(&name) || all.iter().any(|line| withheld.named_in(line)) {
        withheld.quotes.borrow_mut().insert(record.header.id);
        return None;
    }
    // A passage over the check's limits is offered by its leading lines
    // that fit, which the check allows (ADR 0035 item 3); the agent may
    // quote fewer still (bn-1810).
    let mut lines: Vec<&str> = Vec::new();
    let mut chars = 0;
    for line in &all {
        let more = line.chars().count();
        if lines.len() == QUOTE_LINES || chars + more > QUOTE_CHARS {
            break;
        }
        chars += more;
        lines.push(line);
    }
    if lines.is_empty() {
        return None;
    }
    let end = span.start + u64::try_from(lines.len()).ok()? - 1;
    let label = if span.start == end {
        format!("line {}", span.start)
    } else {
        format!("lines {}\u{2013}{}", span.start, end)
    };
    let fence = fence(&lines);
    let mut out = String::new();
    if lines.len() < all.len() {
        let _ = writeln!(
            out,
            "(`{observation}` recorded lines {}\u{2013}{}; the leading lines that fit the quote limits:)",
            span.start, span.end
        );
    }
    let _ = write!(out, "`{name}` {label} (`{observation}`):\n{fence}text\n");
    for line in &lines {
        out.push_str(line);
        out.push('\n');
    }
    let _ = writeln!(out, "{fence}");
    let value = &record.body["value"];
    let label = (span.start == span.end && value["kind"] == "measurement")
        .then(|| row_label(all[0], value["value"].as_str()?, value["unit"].as_str()?))
        .flatten();
    Some(QuoteText {
        label,
        chars,
        text: out,
        // An ordinary recorded filename in a code span and the exact quote
        // in a dynamically sized code fence. Reserve report syntax for
        // the report itself, even when it appears in the source bytes.
        starter_safe: !name.is_empty()
            && name.parse::<Id>().is_err()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b" ._/-".contains(&b))
            && lines
                .iter()
                .all(|line| !line.trim_start().starts_with("Terms:") && !unsafe_display(line)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_prose_keeps_markup_and_potential_citations_in_material() {
        let source_names = BTreeSet::from(["evidence/trace.log"]);
        assert!(starter_prose("A second trace would help.", &source_names));
        for text in [
            "Only <a href=x>a trace</a> remains.",
            "See [trace](link).",
            "See evidence/trace.log, line 3.",
            "See \"evidence/trace.log\" lines 2–3.",
        ] {
            assert!(!starter_prose(text, &source_names), "{text}");
        }
    }

    #[test]
    fn labels_only_come_from_unambiguous_source_rows() {
        for line in ["Cold | 2 ms", "Cold: 2ms", "Cold,2", "Cold\t2"] {
            assert_eq!(row_label(line, "2", "ms").as_deref(), Some("Cold"));
        }
        for line in [
            "Not cold 2 ms",
            "Cold,12 ms",
            "Cold,2 s",
            "Cold,2,2",
            "~~~chart: 2",
            "x: y: 2",
            "A\nB: 2",
            "Cold | 2 ms more",
        ] {
            assert!(row_label(line, "2", "ms").is_none(), "{line}");
        }
    }

    #[test]
    fn record_text_cannot_cite_or_open_a_slot() {
        assert_eq!(
            plain("Rules out `hyp-1`\n  and <!-- write: x -->"),
            "Rules out 'hyp-1' and < !-- write: x -->"
        );
    }

    #[test]
    fn a_fence_is_longer_than_any_backtick_run() {
        assert_eq!(fence(&["plain"]), "```");
        assert_eq!(fence(&["a ```` b"]), "`````");
    }
}
