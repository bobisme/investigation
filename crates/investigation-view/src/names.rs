//! Short names and plain wording the viewer derives: the short heading and
//! plain sentence of each gap, short names of tests, readings, options and
//! criteria, and the 2–3 word labels of the comparison grid. Ports
//! `plain_gap`, `gap_heading`, `short_name`, `grid_label` and `stall_info`.

use std::collections::HashMap;

use serde_json::Value;

use crate::{
    case::{Case, kind_of},
    json::{J, dedupe},
    text::{
        day_month, drop_parens, first_words, id_spans, ids_in, lower_first, place_name,
        upper_first, words,
    },
    vocab::kind_name,
};

/// The IDs a gap is about.
pub(crate) fn subjects(g: &Value) -> Vec<String> {
    g.at("subject_refs")
        .arr()
        .iter()
        .filter_map(|s| s.rid().map(str::to_owned))
        .collect()
}

/// Every gap rule this viewer words in plain language: a heading and a
/// sentence. The gap rules of `investigation_core::gap_explain` and the
/// measurement flags of `investigation_core::measurement_flags::flag_id`;
/// a CLI test fails when the product emits a rule missing here.
pub const WORDED_GAP_RULES: &[&str] = &[
    "assessment.answered_later",
    "conclusion.rests_on_revised_claim",
    "artifact.repeated_identical_bytes",
    "case.blockers_unchanged",
    "case.collection_without_consequence",
    "case.planned_inquiries_exhausted",
    "case.answered_not_closed",
    "case.preserve_declared_time_sensitive_source",
    "case.ready_to_close_without_retrospective",
    "comparison.stale_dependency_revision",
    "conclusion.candidate_not_in_review",
    "conclusion.causal_claim_without_rival_account",
    "conclusion.disputed",
    "conclusion.no_recorded_reasoning",
    "conclusion.nothing_would_change_it",
    "conclusion.review_ready_not_validated",
    "conclusion.rivals_unaddressed",
    "decision.accepted_with_unresolved_hard_cell",
    "decision.hard_criterion_cell_missing",
    "decision.hard_criterion_cell_unknown",
    "decision.option_criterion_cell_missing",
    "decision.proposed_not_accepted",
    "freshness.needs_review",
    "hypothesis.contradicted_still_live",
    "hypothesis.disposition_needs_review",
    "hypothesis.no_assessment",
    "inquiry.confirmatory_plan_unfrozen",
    "observation.invalid_or_missing_source_match",
    "observation.validity_context_missing",
    "option.unaddressed",
    "question.answer_recorded_but_open",
    "review.stale_read_set",
    "run.outcome_incomplete_or_unknown",
    "run.repeated_same_failure",
    "measurement.quantile_sample_count_unrecorded",
    "measurement.quantile_below_order_statistic_bound",
    "measurement.flat_samples",
    "measurement.sequential_trial_order",
    "measurement.closed_loop_without_intended_send_timing",
    "measurement.quantiles_combined_across_runs",
    "measurement.completion_only_statistic",
    "measurement.instrumentation_changed",
    "measurement.compared_workload_differs",
    "measurement.compared_load_model_differs",
    "measurement.compared_warmup_differs",
    "measurement.compared_tool_identity_differs",
    "measurement.outcome_from_completion_only_statistic",
];

/// Text from the product with every full ID replaced by the record's short
/// title in quotes, and ` rN` revision suffixes after an ID spelled out, so
/// no reason sentence shows a raw ID.
pub(crate) fn without_ids(c: &Case, text: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (start, end) in id_spans(text) {
        out.push_str(&text[last..start]);
        let id = &text[start..end];
        out.push_str(&record_phrase(c, id));
        last = end;
        // " r2" right after an ID is its revision.
        let rest = &text[end..];
        if let Some(digits) = rest.strip_prefix(" r") {
            let n: String = digits.chars().take_while(char::is_ascii_digit).collect();
            if !n.is_empty() {
                out.push_str(&format!(" (revision {n})"));
                last = end + 2 + n.len();
            }
        }
    }
    out.push_str(&text[last..]);
    out
}

/// "the comparison “…”": a record's kind in lower case and its short title.
fn record_phrase(c: &Case, id: &str) -> String {
    let kind = kind_name(kind_of(id)).unwrap_or("record").to_lowercase();
    if c.rec(id).is_some() {
        format!("the {kind} “{}”", first_words(&c.title(id), 6))
    } else {
        format!("a {kind} outside this case")
    }
}

/// A comparison named by its option and criterion when both are known.
fn comparison_name(c: &Case, id: &str) -> String {
    let b = c.body(id);
    match (b.at("option_ref").rid(), b.at("criterion_ref").rid()) {
        (Some(opt), Some(crit)) if c.rec(opt).is_some() && c.rec(crit).is_some() => {
            format!("{} on {}", short_name(c, opt).0, short_name(c, crit).0)
        }
        _ => short_name(c, id).0,
    }
}

/// What a `freshness.needs_review` gap's reason says changed: the first
/// record it names other than the subject, and its revision.
fn changed_dependency(g: &Value, subject: Option<&String>) -> Option<(String, Option<String>)> {
    let reason = g.at("reason").as_str().unwrap_or_default();
    let spans = id_spans(reason);
    let (start, end) = spans
        .into_iter()
        .find(|(s, e)| Some(&reason[*s..*e].to_owned()) != subject)?;
    let id = reason[start..end].to_owned();
    let revision = reason[end..]
        .strip_prefix(" r")
        .map(|rest| {
            rest.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .filter(|n| !n.is_empty());
    Some((id, revision))
}

/// The quoted titles of the subjects whose ID starts with one of
/// `prefixes`, such as `concl-` (a gap lists its subjects by kind, so a
/// position does not say which record is which).
fn names_of(c: &Case, subjects: &[String], prefixes: &[&str]) -> String {
    subjects
        .iter()
        .filter(|s| prefixes.iter().any(|prefix| s.starts_with(prefix)))
        .map(|s| format!("“{}”", c.short_title(s)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The short name of the first subject whose ID starts with `prefix`.
fn first_of(c: &Case, subjects: &[String], prefix: &str) -> String {
    subjects
        .iter()
        .find(|s| s.starts_with(prefix))
        .map_or_else(|| "it".to_owned(), |s| short_name(c, s).0)
}

fn lower_kind(rid: &str) -> String {
    kind_name(kind_of(rid)).unwrap_or("record").to_lowercase()
}

/// A gap in plain words (derived): what is missing and how to settle it.
pub(crate) fn plain_gap(c: &Case, g: &Value) -> String {
    let rule = g.at("rule_id").as_str().unwrap_or_default();
    let subj = subjects(g);
    let names = subj
        .iter()
        .filter(|s| **s != c.case_id)
        .map(|s| format!("“{}”", c.short_title(s)))
        .collect::<Vec<_>>()
        .join(", ");
    let reason = without_ids(c, g.at("reason").as_str().unwrap_or_default());
    let first = subj.first().map(String::as_str).unwrap_or_default();
    match rule {
        "run.outcome_incomplete_or_unknown" => {
            let status = match subj
                .first()
                .and_then(|s| c.body(s).at("execution_status").as_str())
            {
                Some("failed") => "failed",
                Some("blocked") => "is blocked",
                _ => "is unfinished",
            };
            if status == "failed" {
                // A failed run is a result; only what it showed is missing.
                format!(
                    "The test {names} failed, and nothing records what it showed. Record an observation from it, or record that its result stays unknown (that is how you defer it)."
                )
            } else {
                format!(
                    "The test {names} {status} and has no recorded final result. Record what became of it, or record that its result stays unknown (that is how you defer it)."
                )
            }
        }
        "case.blockers_unchanged" => {
            let items: Vec<String> = ids_in(g.at("reason").as_str().unwrap_or_default())
                .into_iter()
                .filter(|x| *x != c.case_id)
                .map(|x| format!("“{}”", c.short_title(&x)))
                .collect();
            format!(
                "These blockers have not moved while other work went on: {}. Decide whether to keep going, defer, or stop with an honest inconclusive result.",
                items.join("; ")
            )
        }
        "hypothesis.no_assessment" => {
            format!("Nobody has yet weighed any evidence for or against the explanation {names}.")
        }
        "hypothesis.disposition_needs_review" => format!(
            "The explanation {names} was ruled out or set aside on a basis that no longer holds. Reopen it, citing what changed, or reopen it and rule it out again on current evidence."
        ),
        "inquiry.confirmatory_plan_unfrozen" => format!(
            "The planned check {names} is still a draft. Lock its predictions and controls before running it, so the results cannot reshape them."
        ),
        "observation.invalid_or_missing_source_match" => format!(
            "The reading {names} is marked invalid, so it cannot count as evidence. Correct it only after checking the source file."
        ),
        "observation.validity_context_missing" => format!(
            "{} has no assessment of whether it is valid. A value or the recorder's own statement alone does not establish that; record a measurement assessment.",
            subj.first().map_or_else(
                || "The measurement".to_owned(),
                |s| upper_first(&short_name(c, s).0)
            )
        ),
        "decision.accepted_with_unresolved_hard_cell" => format!(
            "The accepted decision {names} still has a must-have criterion whose comparison is unresolved. Settle that comparison, or keep the decision conditional."
        ),
        "decision.hard_criterion_cell_unknown" => format!(
            "The result of the comparison {names} is unknown, and it is a must-have criterion. Do not count it as a pass or a fail; find evidence that settles it."
        ),
        "decision.option_criterion_cell_missing" | "decision.hard_criterion_cell_missing" if subj.len() == 2 => format!(
            "No comparison is recorded for the option “{}” on the {}criterion “{}”.",
            c.short_title(&subj[0]),
            if rule == "decision.hard_criterion_cell_missing" { "must-have " } else { "" },
            c.short_title(&subj[1])
        ),
        "decision.option_criterion_cell_missing" | "decision.hard_criterion_cell_missing" => format!(
            "An option has no comparison on a {}criterion ({names}). Compare them, or record why the pair does not apply.",
            if rule == "decision.hard_criterion_cell_missing" { "must-have " } else { "" },
        ),
        "review.stale_read_set" => format!(
            "The review {names} read records that have changed since. Re-read them and record whether its verdict still holds."
        ),
        "freshness.needs_review" => {
            let kind = lower_kind(first);
            match changed_dependency(g, subj.first()) {
                Some((dep, revision)) => format!(
                    "The {kind} {names} relies on {}, which has changed{}. Re-read it and record whether the {kind} still holds.",
                    record_phrase(c, &dep),
                    revision.map(|n| format!(" (now revision {n})")).unwrap_or_default()
                ),
                None => format!(
                    "Something the {kind} {names} relies on has changed. Re-read what it cites and record whether it still holds."
                ),
            }
        }
        "artifact.repeated_identical_bytes" => format!(
            "The same file was attached {} times ({names}) and nothing yet uses it. Record what it shows, or stop collecting it.",
            subj.len()
        ),
        "case.collection_without_consequence" => "Several recent steps added evidence, but none recorded what follows from it. Weigh what was collected before collecting more.".into(),
        "case.planned_inquiries_exhausted" => "Every planned check has failed, been blocked or settled nothing. Plan a different check, defer, or close with an honest inconclusive result.".into(),
        "case.preserve_declared_time_sensitive_source" => "The case says a source will not stay available. Retain it before it is lost.".into(),
        "case.ready_to_close_without_retrospective" => "The case is answered and every question is resolved, but no retrospective covers its work. Record what was tried and what is still unknown before closing.".into(),
        "case.answered_not_closed" => "The case is answered and every question is resolved, but it is not closed. Close it.".into(),
        "assessment.answered_later" => format!(
            "The assessment {} weighs against the answer {}, and a later assessment weighs newer evidence the other way. Is it still current? Supersede it if it no longer stands, or name its evidence against the answer.",
            names_of(c, &subj, &["assess-"]),
            names_of(c, &subj, &["concl-"])
        ),
        "conclusion.rests_on_revised_claim" => format!(
            "The conclusion {} rests on an observation that a later passage of its source revises. Cite the revising observation, or say in a caveat that names it why the earlier claim still holds.",
            names_of(c, &subj, &["concl-"])
        ),
        "conclusion.no_recorded_reasoning" => format!(
            "The conclusion {} confirms {}, which no assessment supports. Record why the evidence supports it.",
            names_of(c, &subj, &["concl-"]),
            names_of(c, &subj, &["hyp-"])
        ),
        "conclusion.rivals_unaddressed" => format!(
            "The conclusion {} neither confirms nor rules out {}. Say which it rules out, or keep each open with --keeps-open and a reason.",
            names_of(c, &subj, &["concl-"]),
            names_of(c, &subj, &["hyp-"])
        ),
        "conclusion.nothing_would_change_it" => format!(
            "The conclusion {names} records nothing that would change it. Say what observation would."
        ),
        "conclusion.candidate_not_in_review" => format!(
            "The conclusion {names} has not been reviewed. Request a review, then check and validate it."
        ),
        "conclusion.review_ready_not_validated" => format!(
            "The conclusion {names} is ready for review but not validated. Review it, then validate it on the review."
        ),
        "decision.proposed_not_accepted" => format!(
            "The decision {names} is proposed, not accepted. Review it, then accept it on the review."
        ),
        "hypothesis.contradicted_still_live" => format!(
            "Every assessment of the explanation {names} contradicts it, yet it is still open. Rule it out with that evidence."
        ),
        "option.unaddressed" => format!(
            "The option {names} of an answered choice is neither ruled out nor kept as eligible. Rule it out on the criterion it fails, or mark it eligible and say why."
        ),
        "question.answer_recorded_but_open" => format!(
            "The question {} is still open although {} answers it. Resolve it with that answer.",
            names_of(c, &subj, &["q-"]),
            names_of(c, &subj, &["concl-", "dec-"])
        ),
        "comparison.stale_dependency_revision" => format!(
            "The comparison {names} was made against an older version of its option or criterion. Check whether its result still holds."
        ),
        "conclusion.causal_claim_without_rival_account" => format!(
            "The conclusion {names} names a cause but records no rival explanation it ruled out, and no reason none is needed. Record the rival account, or why alternatives do not apply."
        ),
        "conclusion.disputed" => format!(
            "The conclusion {names} is disputed or has an open objection. Answer the objection, or revise the conclusion."
        ),
        "run.repeated_same_failure" => format!(
            "The last few tests of {names} all failed in the same way. Change the approach, fix what keeps failing, or defer."
        ),
        r if r.starts_with("measurement.") => {
            // The product's measurement flags are already plain sentences;
            // they name no record, so say which reading they are about.
            if names.is_empty() { reason } else { format!("{reason} ({names})") }
        }
        // A rule this viewer does not know yet: the product's sentence,
        // with its IDs replaced by titles.
        _ => if names.is_empty() { reason } else { format!("{reason} ({names})") },
    }
}

/// The blockers of a stalled gap, and the fewest steps any of them has
/// stayed unchanged.
pub(crate) fn stall_info(g: &Value) -> (Vec<String>, Option<u64>) {
    let items = g.path(&["stall", "journal_items"]).arr();
    let mut ids: Vec<String> = dedupe(items.iter().flat_map(|it| {
        it.at("refs")
            .arr()
            .iter()
            .filter_map(|r| r.rid().map(str::to_owned))
    }));
    let mut since: Vec<u64> = items
        .iter()
        .filter_map(|it| {
            number_after(
                it.at("fact").as_str().unwrap_or_default(),
                "transactions_since:",
            )
        })
        .collect();
    let reason = g.at("reason").as_str().unwrap_or_default();
    if ids.is_empty() {
        ids = ids_in(reason)
            .into_iter()
            .filter(|x| !x.starts_with("case-"))
            .collect();
    }
    if since.is_empty() {
        since.extend(at_least_later(reason));
    }
    (ids, since.into_iter().min())
}

fn number_after(text: &str, marker: &str) -> Option<u64> {
    let mut from = 0;
    while let Some(at) = text[from..].find(marker) {
        let start = from + at + marker.len();
        let digits: String = text[start..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if !digits.is_empty() {
            return digits.parse().ok();
        }
        from = start;
    }
    None
}

/// `at least (\d+) later`.
fn at_least_later(text: &str) -> Option<u64> {
    let mut from = 0;
    while let Some(at) = text[from..].find("at least ") {
        let start = from + at + "at least ".len();
        let digits: String = text[start..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if !digits.is_empty() && text[start + digits.len()..].starts_with(" later") {
            return digits.parse().ok();
        }
        from = start;
    }
    None
}

/// The day a test names, from its environment or its intent.
fn test_day(c: &Case, run: &str) -> Option<String> {
    let b = c.body(run);
    [b.at("environment"), b.path(&["intent", "intent"])]
        .into_iter()
        .find_map(|text| day_month(text.as_str().unwrap_or_default()))
}

fn test_names<'c>(c: &'c Case) -> &'c HashMap<String, (String, Option<String>)> {
    c.test_names.get_or_init(|| {
        let runs = c.ids("run");
        let place: Vec<Option<String>> = runs
            .iter()
            .map(|r| place_name(c.body(r).at("environment").as_str().unwrap_or_default()))
            .collect();
        let day: Vec<Option<String>> = runs.iter().map(|r| test_day(c, r)).collect();
        let mut names = HashMap::new();
        for (index, run) in runs.iter().enumerate() {
            let Some(here) = &place[index] else {
                continue;
            };
            let same_place = place.iter().filter(|p| p.as_ref() == Some(here)).count();
            if same_place == 1 {
                names.insert(run.clone(), (here.clone(), None));
            } else if let Some(today) = &day[index] {
                let same_day = (0..runs.len())
                    .filter(|&i| place[i].as_ref() == Some(here) && day[i].as_ref() == Some(today))
                    .count();
                if same_day == 1 {
                    names.insert(run.clone(), (here.clone(), Some(today.clone())));
                }
            }
        }
        names
    })
}

/// A short noun phrase for a record in a heading, and whether the viewer
/// derived it from a place field or shortened a title.
pub(crate) fn short_name(c: &Case, rid: &str) -> (String, bool) {
    let names = test_names(c);
    let phrase = |(place, day): &(String, Option<String>), noun: &str| {
        let on = day
            .as_ref()
            .map(|day| format!(" on {day}"))
            .unwrap_or_default();
        (format!("the {place} {noun}{on}"), true)
    };
    match kind_of(rid) {
        "run" if names.contains_key(rid) => return phrase(&names[rid], "test"),
        "obs" => {
            if let Some(name) = c
                .body(rid)
                .at("run_ref")
                .rid()
                .and_then(|run| names.get(run))
            {
                return phrase(name, "reading");
            }
            // "79.1 ms — treatment-debug-logging latency capture": a value
            // and what the test did, read as one noun phrase.
            let title = c.title(rid);
            if let Some((value, label)) = title.split_once(" — ") {
                return (reading_phrase(value, label), false);
            }
        }
        "opt" => return grid_label_noun(c, rid, true),
        "crit" => {
            let (label, derived) = grid_label(c, rid);
            let label = if derived {
                lower_first(&label)
            } else {
                label.to_lowercase()
            };
            return (label, derived);
        }
        _ => {}
    }
    (format!("“{}”", first_words(&c.title(rid), 5)), false)
}

/// Verbs a test's intent may start with, and the noun for what they do.
const ACTIVITY: &[(&str, &str)] = &[
    ("Search", "search"),
    ("Query", "query"),
    ("Scan", "scan"),
    ("Read", "reading"),
    ("Measure", "measurement"),
    ("Inspect", "inspection"),
    ("Log", "log"),
    ("Film", "recording"),
    ("Record", "recording"),
    ("Count", "count"),
    ("Compare", "comparison"),
];

/// A field path in running text read as words: "recovery_p95.value" is
/// "recovery p95".
fn field_words(text: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            if word.contains('_') || word.contains('.') {
                let word = word.strip_suffix(".value").unwrap_or(word);
                word.replace(['_', '.'], " ")
            } else {
                word.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Determiners an object phrase may already start with.
const DETERMINERS: &[&str] = &[
    "the", "a", "an", "each", "every", "all", "both", "its", "this",
];

/// A reading named from its value and what its test did (derived):
/// "79.1 ms — treatment-debug-logging latency capture" is "the 79.1 ms
/// treatment-debug-logging latency capture"; "0 hits — Search Corvin edition
/// index for errata and …" is "the empty search of the Corvin edition index
/// for errata"; "102 ms — Revert the named toggle" is "the 102 ms reading
/// after “Revert the named toggle”".
pub(crate) fn reading_phrase(value: &str, label: &str) -> String {
    let value = value.trim();
    let empty = value
        .split_whitespace()
        .next()
        .and_then(|n| n.parse::<f64>().ok())
        .is_some_and(|n| n == 0.0);
    let first = label.split_whitespace().next().unwrap_or_default();
    let starts_upper = first.chars().next().is_some_and(char::is_uppercase);
    if !starts_upper {
        return format!("the {value} {}", first_words(label, 6));
    }
    if let Some((_, noun)) = ACTIVITY.iter().find(|(verb, _)| *verb == first) {
        let rest = label[first.len()..].trim_start();
        // The object, up to a second clause: "X for errata and conformance
        // statements" keeps "X for errata".
        let object = rest.split(" and ").next().unwrap_or(rest);
        // "Read reported p99 from retained benchmark JSON": what was read,
        // not where from.
        let object = if *noun == "reading" {
            object.split(" from ").next().unwrap_or(object)
        } else {
            object
        };
        let object = first_words(&field_words(object.trim()), 7);
        let lead = object
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_lowercase();
        let object = if DETERMINERS.contains(&lead.as_str()) {
            lower_first(&object)
        } else {
            format!("the {object}")
        };
        return if empty {
            format!("the empty {noun} of {object}")
        } else {
            format!("the {value} {noun} of {object}")
        };
    }
    format!("the {value} reading after “{}”", first_words(label, 5))
}

const GRID_PREPS: &[&str] = &[
    "through", "during", "per", "on", "for", "at", "in", "to", "from", "with", "by",
];
const GRID_FILLER: &[&str] = &[
    "a", "an", "the", "every", "each", "all", "two", "three", "four", "both",
];

fn is_prep(word: &str) -> bool {
    GRID_PREPS.contains(&word.to_lowercase().as_str())
}

fn keep<'w>(ws: &[&'w str]) -> Vec<&'w str> {
    ws.iter()
        .copied()
        .filter(|w| {
            !GRID_FILLER.contains(&w.to_lowercase().as_str())
                && !w.chars().any(|c| c.is_ascii_digit())
        })
        .collect()
}

fn last_two<'s, 'w>(ws: &'s [&'w str]) -> &'s [&'w str] {
    &ws[ws.len().saturating_sub(2)..]
}

/// A 2–3 word header for the comparison grid, and whether the viewer had to
/// shorten the title (derived). Criteria keep the measure's head word with
/// its context ("Power-cut temperature"); options keep the verb and the last
/// two words of the object ("Lease reach-in cooler").
pub(crate) fn grid_label(c: &Case, rid: &str) -> (String, bool) {
    grid_label_noun(c, rid, false)
}

fn grid_label_noun(c: &Case, rid: &str, noun: bool) -> (String, bool) {
    let full = c.title(rid);
    let first = full.split(',').next().unwrap_or_default();
    let cleaned = drop_parens(first);
    let t = cleaned.trim().trim_end_matches('.');
    let ws = words(t);
    if ws.len() <= 3 {
        return (t.to_owned(), t != full);
    }
    let cut = ws
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, w)| is_prep(w))
        .map(|(i, _)| i);
    let mut label: Option<String> = None;
    if matches!(kind_of(rid), "opt" | "dec") {
        let object = keep(match cut {
            Some(cut) => &ws[1..cut],
            None => &ws[1..],
        });
        if !object.is_empty() && noun {
            return (format!("the {}", last_two(&object).join(" ")), true);
        }
        if !object.is_empty() {
            let mut parts = vec![ws[0]];
            parts.extend_from_slice(last_two(&object));
            label = Some(parts.join(" "));
        }
    } else if let Some(cut) = cut {
        let measure = &ws[..cut];
        let prep = ws[cut].to_lowercase();
        let mut ctx = keep(&ws[cut + 1..]);
        let next = ws[cut + 1..].iter().position(|w| is_prep(w));
        if measure.len() == 1 {
            // "Open to pantry volunteers on every distribution day": the verb and its last phrase.
            let last = ws.iter().rposition(|w| is_prep(w)).unwrap_or(cut);
            let tail = keep(&ws[last + 1..]);
            if !tail.is_empty() {
                let mut text = format!("{} {}", measure[0], ws[last].to_lowercase());
                for w in last_two(&tail) {
                    text.push(' ');
                    text.push_str(w);
                }
                if !text.ends_with('s')
                    && ws[last].to_lowercase() == "on"
                    && ws
                        .get(last + 1)
                        .is_some_and(|w| w.to_lowercase() == "every")
                {
                    text.push('s');
                }
                label = Some(text);
            }
        } else if prep == "per" || ctx.is_empty() {
            label = Some(last_two(measure).join(" "));
        } else {
            if let Some(next) = next {
                ctx = keep(&ws[cut + 1..cut + 1 + next]);
            }
            label = Some(match ctx.as_slice() {
                [] => last_two(measure).join(" "),
                [only] => format!("{} {}", only.to_lowercase(), measure[measure.len() - 1]),
                [first, .., last] => format!(
                    "{}-{} {}",
                    first.to_lowercase(),
                    last.to_lowercase(),
                    measure[measure.len() - 1]
                ),
            });
        }
    }
    let label = label.unwrap_or_else(|| first_words(t, 3));
    (upper_first(&label), true)
}

/// A short imperative heading for a gap, from its rule and subjects; none
/// when no wording is written for the rule.
pub(crate) fn gap_heading(c: &Case, g: &Value) -> Option<String> {
    let rule = g.at("rule_id").as_str().unwrap_or_default();
    let subj = subjects(g);
    let name = |i: usize| {
        subj.get(i)
            .map_or_else(|| "it".to_owned(), |s| short_name(c, s).0)
    };
    Some(match rule {
        "case.blockers_unchanged" => {
            let (ids, steps) = stall_info(g);
            let n = ids.len();
            let mut text = format!(
                "Stalled: {n} blocker{} unchanged",
                if n == 1 { "" } else { "s" }
            );
            if let Some(steps) = steps.filter(|steps| *steps > 0) {
                text.push_str(&format!(" for {steps}+ steps"));
            }
            text
        }
        "run.outcome_incomplete_or_unknown" if !subj.is_empty() => {
            let n = name(0);
            match c.body(&subj[0]).at("execution_status").as_str() {
                Some("failed") => match n.strip_prefix("the ") {
                    Some(rest) => format!("Record what the failed {rest} showed"),
                    None => format!("Record what the failed test {n} showed"),
                },
                Some("blocked") => format!("Unblock {n}, or defer it"),
                _ => format!("Record the result of {n}"),
            }
        }
        "hypothesis.no_assessment" => format!("Weigh the evidence on {}", name(0)),
        "hypothesis.disposition_needs_review" => format!("Reopen {}", name(0)),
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
            let b = c.body(&subj[0]);
            match (b.at("criterion_ref").rid(), b.at("option_ref").rid()) {
                (Some(crit), Some(opt)) => {
                    format!(
                        "Settle {} for {}",
                        short_name(c, crit).0,
                        short_name(c, opt).0
                    )
                }
                _ => format!("Settle the comparison {}", name(0)),
            }
        }
        "decision.option_criterion_cell_missing" if subj.len() == 2 => {
            format!(
                "Compare {} on {}",
                short_name(c, &subj[0]).0,
                short_name(c, &subj[1]).0
            )
        }
        "decision.hard_criterion_cell_missing" if subj.len() == 2 => {
            format!(
                "Compare {} on the must-have {}",
                short_name(c, &subj[0]).0,
                short_name(c, &subj[1]).0
            )
        }
        "decision.option_criterion_cell_missing" | "decision.hard_criterion_cell_missing" => {
            "Fill an empty cell of the comparison grid".into()
        }
        "review.stale_read_set" => format!("Recheck the review {}", name(0)),
        "freshness.needs_review" => {
            let kind = subj
                .first()
                .map_or_else(|| "record".to_owned(), |s| lower_kind(s));
            let what = match changed_dependency(g, subj.first()) {
                Some((dep, revision)) => {
                    let dep_kind = lower_kind(&dep);
                    let rev = revision
                        .map(|n| format!(" (revision {n})"))
                        .unwrap_or_default();
                    if dep_kind == "comparison" && c.rec(&dep).is_some() {
                        format!(
                            ": its comparison of {} changed{rev}",
                            comparison_name(c, &dep)
                        )
                    } else if c.rec(&dep).is_some() {
                        format!(": the {dep_kind} {} changed{rev}", short_name(c, &dep).0)
                    } else {
                        format!(": a {dep_kind} it relies on changed{rev}")
                    }
                }
                None => ": something it relies on changed".into(),
            };
            let subject = match subj.first() {
                Some(s) if kind_of(s) == "comparison" || kind_of(s) == "cmp" => {
                    format!("comparison of {}", comparison_name(c, s))
                }
                _ => format!("{kind} {}", name(0)),
            };
            format!("Recheck the {subject}{what}")
        }
        "observation.validity_context_missing" => format!("Check {}", name(0)),
        "artifact.repeated_identical_bytes" => {
            "Use the repeated file, or stop collecting it".into()
        }
        "case.collection_without_consequence" => {
            "Weigh what was collected before collecting more".into()
        }
        "case.planned_inquiries_exhausted" => {
            "Every planned check is spent: plan another, defer or stop".into()
        }
        "case.preserve_declared_time_sensitive_source" => {
            "Keep the source that will not stay available".into()
        }
        "case.ready_to_close_without_retrospective" => {
            "Record a retrospective before closing".into()
        }
        "case.answered_not_closed" => "Close the answered case".into(),
        "assessment.answered_later" => format!("Ask whether {} still stands", name(0)),
        "conclusion.rests_on_revised_claim" => {
            format!("Meet the later passage {} rests on", name(0))
        }
        "conclusion.no_recorded_reasoning" => {
            format!(
                "Record the reasoning behind {}",
                first_of(c, &subj, "concl-")
            )
        }
        "conclusion.rivals_unaddressed" => format!(
            "Settle the alternatives {} leaves open",
            first_of(c, &subj, "concl-")
        ),
        "conclusion.nothing_would_change_it" => format!("Say what would change {}", name(0)),
        "conclusion.candidate_not_in_review" | "conclusion.review_ready_not_validated" => {
            format!("Review and validate {}", name(0))
        }
        "decision.proposed_not_accepted" => format!("Review and accept {}", name(0)),
        "hypothesis.contradicted_still_live" => format!("Rule out {}", name(0)),
        "option.unaddressed" => format!("Rule out or keep {}", name(0)),
        "question.answer_recorded_but_open" => format!("Resolve {} with its answer", name(0)),
        "comparison.stale_dependency_revision" => match subj.first() {
            Some(s) if c.rec(s).is_some() => {
                format!("Recheck the comparison of {}", comparison_name(c, s))
            }
            _ => format!("Recheck the comparison {}", name(0)),
        },
        "conclusion.causal_claim_without_rival_account" => {
            format!("Record a rival explanation for {}", name(0))
        }
        "conclusion.disputed" => format!("Answer the dispute over {}", name(0)),
        "run.repeated_same_failure" => {
            format!(
                "Change the approach: {} keeps failing the same way",
                name(0)
            )
        }
        "measurement.quantile_sample_count_unrecorded" => {
            format!("Record the sample count behind {}", name(0))
        }
        "measurement.quantile_below_order_statistic_bound" => {
            format!("Too few samples for the tail quantile of {}", name(0))
        }
        "measurement.flat_samples" => format!("Record how the samples of {} were taken", name(0)),
        "measurement.sequential_trial_order" => {
            format!("Interleave the trials behind {}", name(0))
        }
        "measurement.closed_loop_without_intended_send_timing" => {
            format!("Time {} from the intended send", name(0))
        }
        "measurement.quantiles_combined_across_runs" => {
            format!("Do not pool quantiles across runs in {}", name(0))
        }
        "measurement.completion_only_statistic" => {
            format!("Count the timed-out attempts in {}", name(0))
        }
        "measurement.outcome_from_completion_only_statistic" => {
            format!("Recheck {}: it counts completed attempts only", name(0))
        }
        "measurement.instrumentation_changed" => {
            format!("Instrumentation changed for {}", name(0))
        }
        "measurement.compared_workload_differs" => {
            format!("The workloads differ for {}", name(0))
        }
        "measurement.compared_load_model_differs" => {
            format!("The load models differ for {}", name(0))
        }
        "measurement.compared_warmup_differs" => {
            format!("The warm-up periods differ for {}", name(0))
        }
        "measurement.compared_tool_identity_differs" => {
            format!("The measuring tools differ for {}", name(0))
        }
        _ => return None,
    })
}
