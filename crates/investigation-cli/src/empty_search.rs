//! A clause anywhere in a conclusion that says a search, test or comparison
//! came up empty (bn-28gm, ADR 0044).
//!
//! [`nothing_found::says_nothing_found`] reads the first sentence and a few
//! forms, because a match there refuses a report. Real claims of this kind
//! often stand in a later sentence ("... No small change found; left
//! unchanged") or name no search at all ("no remaining lever reaches 5%").
//! This reading finds those, and may only warn: some of what it matches is no
//! such claim.
//!
//! The line it draws, from the statements of real casebooks:
//!
//! - A claim about what one searches for (a lever, a fix, a cause) is in, and
//!   one about a list that was measured in full is out: "no workload rises by
//!   more than 0.04%".
//! - A test that did not show an effect is in, unless the clause says how
//!   large an effect would have shown: "no regression past 0.04%".
//! - "It gave no gain", "with no change to X" and "X is unchanged" are out.
//!   The same words state a design property or a measured result, and nothing
//!   in them tells the two apart.

use investigation_core::{
    absence_gate,
    identity::Kind,
    prose::{code_ranges, inside, quoted_ranges, sentence_ends},
    state::{Record, State},
    wire::Receipt,
};
use serde_json::Value;

use crate::nothing_found::{self, AUXILIARIES, FOUND, NAMED, OTHER_CLAIM, SCOPES, TIES, words};

/// Things one searches for and may not find. "No lever reaches 5%" is a claim
/// about a search, whose end nobody can see. "No workload rises by 0.3%" is
/// not: the workloads are a list, and each was measured.
const SOUGHT: &[&str] = &[
    "lever",
    "levers",
    "cut",
    "cuts",
    "fix",
    "fixes",
    "way",
    "ways",
    "cause",
    "causes",
    "explanation",
    "explanations",
    "candidate",
    "candidates",
    "alternative",
    "alternatives",
    "workaround",
    "workarounds",
    "optimization",
    "optimizations",
    "improvement",
    "improvements",
];
/// What a test looks for in order to rule it out. A clause that is only "no
/// regression" says the test ran and came up empty.
const TROUBLE: &[&str] = &[
    "regression",
    "regressions",
    "fault",
    "faults",
    "bug",
    "bugs",
    "defect",
    "defects",
    "leak",
    "leaks",
    "vulnerability",
    "vulnerabilities",
];
/// Effects a comparison may fail to show.
const EFFECT: &[&str] = &[
    "change",
    "changes",
    "difference",
    "differences",
    "effect",
    "effects",
    "improvement",
    "improvements",
    "gain",
    "gains",
    "slowdown",
    "slowdowns",
    "benefit",
    "correlation",
    "trend",
    "evidence",
    "sign",
    "signs",
];
/// What "no lever" must do for the clause to say that none qualifies. "No fix
/// is needed" says something else.
const QUALIFIES: &[&str] = &[
    "reach",
    "reaches",
    "reached",
    "clear",
    "clears",
    "cleared",
    "meet",
    "meets",
    "met",
    "pay",
    "pays",
    "paid",
    "qualifies",
    "qualified",
    "exists",
    "exist",
    "existed",
    "remains",
    "remain",
    "remained",
    "works",
    "worked",
    "explains",
    "explained",
    "survives",
    "survived",
    "left",
];
/// Verbs before "no lever": "the export offers no cut".
const OFFERS: &[&str] = &[
    "offers", "offer", "offered", "leaves", "leave", "left", "has", "have", "had", "is", "are",
    "was", "were",
];
/// Words that speak of what a test can tell apart: "no measurable gain".
const TELLABLE: &[&str] = &[
    "measurable",
    "detectable",
    "discernible",
    "noticeable",
    "significant",
    "systematic",
    "repeatable",
    "reproducible",
];
/// Who searches, where the narrow match has only tests and reviews.
const SEARCHERS: &[&str] = &[
    "we",
    "i",
    "test",
    "tests",
    "testing",
    "review",
    "audit",
    "investigation",
    "search",
    "sweep",
    "scan",
    "comparison",
    "comparisons",
    "profile",
    "profiling",
    "experiment",
    "experiments",
    "measurement",
    "measurements",
    "control",
    "controls",
    "rerun",
    "reruns",
];
/// Words that open a bound: "no regression past 0.04%".
const BOUNDS: &[&str] = &["above", "past", "beyond", "exceeding", "than"];
/// Words that open a bound only before a percentage: "over 0.3%", and not
/// "over all workloads".
const BOUNDS_A_SHARE: &[&str] = &["over", "under", "below", "within"];
/// Conditions: a clause beside one says how something behaves.
const CONDITIONS: &[&str] = &["if", "when", "whenever", "unless", "until", "where"];
/// The caveat the warning suggests. The words in capitals are the author's to
/// replace, and a caveat that still holds one of them settles nothing.
const SUGGESTED_CAVEAT: &str = "Tried: WHAT WAS TRIED. Not tried: WHAT WAS NOT";
const UNFILLED: &[&str] = &["WHAT WAS TRIED", "WHAT WAS NOT"];
/// How a caveat that settles the warning starts, in any case.
const SETTLES: &[&str] = &["tried:", "not tried:"];
/// What a review or a request for one changes on a conclusion. Any other
/// change is an amendment.
const REVIEWED: &[&str] = &["status", "gate_policy", "review_ref", "reviewed_basis"];
/// The most words of the statement a warning quotes.
const QUOTED: usize = 24;

/// The clause of `statement` that says a search, test or comparison came up
/// empty, in its own words. `None` when no clause does.
pub(crate) fn clause(statement: &str) -> Option<String> {
    let code = code_ranges(statement);
    let quoted = quoted_ranges(statement, &code);
    let mut from = 0;
    for end in sentence_ends(statement, &code, &quoted) {
        let sentence = from..end;
        from = end;
        // "If no row was found, ..." says how something behaves.
        if words(&statement[sentence.clone()])
            .first()
            .is_some_and(|word| CONDITIONS.contains(&word.as_str()))
        {
            continue;
        }
        // Each clause, as the places it may be read from and its end. A comma
        // may stand inside one ("no fault, leak or crash was found"), so what
        // follows a comma is one more place to read from.
        let mut clauses = vec![(vec![sentence.start], sentence.end)];
        for (at, c) in statement[sentence.clone()].char_indices() {
            let at = sentence.start + at;
            if inside(&code, at) || inside(&quoted, at) {
                continue;
            }
            let next = at + c.len_utf8();
            let spaced = statement[next..].starts_with(char::is_whitespace);
            let (starts, end) = clauses.last_mut().expect("one clause is always open");
            match c {
                ',' if spaced => starts.push(next),
                ';' | '(' | ')' | '\u{2013}' | '\u{2014}' => {
                    *end = at;
                    clauses.push((vec![next], sentence.end));
                }
                ':' if spaced => {
                    *end = at;
                    clauses.push((vec![next], sentence.end));
                }
                '-' if spaced && statement[..at].ends_with(char::is_whitespace) => {
                    *end = at;
                    clauses.push((vec![next], sentence.end));
                }
                _ => {}
            }
        }
        for (starts, end) in clauses {
            // The last place first, so that the warning quotes the least.
            for start in starts.into_iter().rev() {
                let read = words(&unquoted(&statement[start..end], start, &code, &quoted));
                let read: Vec<&str> = read.iter().map(String::as_str).collect();
                if came_up_empty(&read) {
                    return Some(cut(&statement[start..end]));
                }
            }
        }
    }
    None
}

/// `text`, which starts at byte `from`, with what stands in code or quotes
/// replaced by one word: those are someone else's words.
fn unquoted(
    text: &str,
    from: usize,
    code: &[(usize, usize, usize, usize)],
    quoted: &[(usize, usize, usize, usize)],
) -> String {
    let mut spans: Vec<_> = code.iter().chain(quoted).collect();
    spans.sort_unstable();
    let mut plain = String::new();
    let mut at = from;
    let end = from + text.len();
    for (start, _, _, close) in spans {
        if *start >= at && *close <= end {
            plain.push_str(&text[at - from..*start - from]);
            plain.push_str(" quoted ");
            at = *close;
        }
    }
    plain.push_str(&text[at - from..]);
    plain
}

/// A clause as the warning quotes it: on one line, and at most [`QUOTED`]
/// words from shortly before the word that denies.
fn cut(clause: &str) -> String {
    let clause = clause.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ','));
    let all: Vec<&str> = clause.split_whitespace().collect();
    if all.len() <= QUOTED {
        return all.join(" ");
    }
    let denies = all.iter().position(|word| {
        let word = word.to_lowercase();
        matches!(word.as_str(), "no" | "none" | "nothing" | "not" | "cannot")
            || word.ends_with("n't")
    });
    let from = denies.unwrap_or_default().saturating_sub(QUOTED / 3);
    let to = all.len().min(from + QUOTED);
    format!(
        "{}{}{}",
        if from > 0 { "... " } else { "" },
        all[from..to].join(" "),
        if to < all.len() { " ..." } else { "" }
    )
}

/// Whether `words` state how large an effect would have shown. That answers
/// what the warning asks, so a clause that does is a measurement.
fn bounded(words: &[&str]) -> bool {
    words.iter().enumerate().any(|(at, word)| {
        BOUNDS.contains(word)
            || (BOUNDS_A_SHARE.contains(word)
                && words.get(at + 1).is_some_and(|next| next.ends_with('%')))
    })
}

/// Whether the subject of the verb that ends `before` is one who searches:
/// "the second sweep found", and not "it answered from a search and found".
fn searcher(before: &[&str]) -> bool {
    let subject = &before[..before.len().saturating_sub(1)];
    subject
        .iter()
        .take(2)
        .chain(subject.last())
        .any(|word| SEARCHERS.contains(word))
}

fn came_up_empty(clause: &[&str]) -> bool {
    let has = |words: &[&str], list: &[&str]| words.iter().any(|word| list.contains(word));
    let mut rest = clause;
    while let ["and" | "but" | "with" | "yet" | "still", tail @ ..] = rest {
        rest = tail;
    }
    if let ["there", "is" | "are" | "was" | "were", tail @ ..] = rest {
        rest = tail;
    }
    if let ["no" | "nothing", tail @ ..] = rest
        && (found_none(rest[0] == "nothing", tail) || none_qualifies(tail))
    {
        return true;
    }
    if let ["none", "was" | "were", verb, ..] | ["none", verb, ..] = rest
        && FOUND.contains(verb)
    {
        return true;
    }
    // "In the second sweep no fault was found", with no comma.
    if clause.first().is_some_and(|word| SCOPES.contains(word))
        && let Some(at) = clause
            .iter()
            .position(|word| matches!(*word, "no" | "nothing"))
        && !has(&clause[..at], TIES)
        && found_none(clause[at] == "nothing", &clause[at + 1..])
    {
        return true;
    }
    for (at, word) in clause.iter().enumerate() {
        let (before, after) = (&clause[..at], &clause[at + 1..]);
        if has(before, CONDITIONS) || has(before, &["that", "which", "who", "because"]) {
            break;
        }
        let near = &after[..after.len().min(4)];
        let empty = match *word {
            "no" => {
                let verb = before.last().copied().unwrap_or_default();
                let searched = searcher(before);
                has(&after[..after.len().min(1)], TELLABLE)
                    || (matches!(verb, "show" | "shows" | "showed" | "shown")
                        && (searched || has(near, EFFECT) || has(near, TROUBLE))
                        && !bounded(after))
                    || (matches!(verb, "found" | "find" | "finds" | "saw" | "detected") && searched)
                    || (OFFERS.contains(&verb) && has(near, SOUGHT))
            }
            "nothing" => {
                matches!(
                    before.last(),
                    Some(&("found" | "finds" | "saw" | "detected"))
                ) && searcher(before)
            }
            "not" | "didn't" | "don't" | "doesn't" | "couldn't" | "cannot" => match after {
                ["regress" | "reproduce" | "recur" | "reappear", ..]
                | ["be", "reproduced", ..]
                | ["reproduced", ..] => true,
                ["show" | "reveal", "a" | "an" | "any", ..] => {
                    (has(near, EFFECT) || has(near, TROUBLE)) && !bounded(after)
                }
                [
                    "find" | "detect" | "observe" | "see",
                    "a" | "an" | "any" | "anything",
                    ..,
                ] => searcher(before) || before.last().is_some_and(|word| SEARCHERS.contains(word)),
                _ => false,
            },
            _ => false,
        };
        if empty {
            return true;
        }
    }
    false
}

/// The noun of "no other small lever", as its place in `tail`: the first word
/// the lists know, before a phrase that holds nouns of its own.
fn noun(tail: &[&str]) -> Option<usize> {
    tail.iter()
        .take(6)
        .take_while(|word| !SCOPES.contains(word) && !TIES.contains(word))
        .position(|word| SOUGHT.contains(word) || TROUBLE.contains(word))
}

/// Whether "no" or "nothing" before `tail` reads "no X was found". Unlike the
/// narrow match, X may hold a clause: "no lever that keeps Y was found".
fn found_none(nothing: bool, tail: &[&str]) -> bool {
    if let [
        "evidence" | "sign" | "signs" | "trace" | "indication",
        "of" | "that" | "for",
        ..,
    ] = tail
    {
        return true;
    }
    let named = &tail[..tail.len().min(NAMED + 1)];
    let Some(verb) = named.iter().position(|word| FOUND.contains(word)) else {
        return false;
    };
    let after = &tail[verb + 1..];
    let Some(auxiliary) = verb
        .checked_sub(1)
        .map(|at| tail[at])
        .filter(|word| AUXILIARIES.contains(word))
    else {
        // "No small change found", and not "nothing found here blocks it".
        return (verb > 0 || nothing)
            && after.first().is_none_or(|word| SCOPES.contains(word))
            && !after.iter().any(|word| OTHER_CLAIM.contains(word));
    };
    let until = after
        .iter()
        .position(|word| TIES.contains(word))
        .unwrap_or(after.len());
    // "No request that was seen twice is billed twice".
    if after[..until].iter().any(|word| OTHER_CLAIM.contains(word)) {
        return false;
    }
    // "No row was found, so the job stopped" and "no row is found" tell how
    // something behaves, unless the row is a thing one searches for.
    let consequence = matches!(
        after.get(until),
        Some(&("so" | "therefore" | "hence" | "thus"))
    );
    let present = matches!(auxiliary, "is" | "are" | "be" | "being");
    noun(tail).is_some() || !(consequence || present)
}

/// Whether "no" before `tail` says that no thing one searches for qualifies,
/// or is "no regression" with at most a place after it.
fn none_qualifies(tail: &[&str]) -> bool {
    let Some(at) = noun(tail) else {
        return false;
    };
    let after = &tail[at + 1..];
    if SOUGHT.contains(&tail[at]) {
        return after
            .iter()
            .take(NAMED)
            .any(|word| QUALIFIES.contains(word));
    }
    let place = after
        .first()
        .is_none_or(|word| SCOPES.contains(word) || *word == "elsewhere");
    place && !bounded(after) && !after.iter().any(|word| OTHER_CLAIM.contains(word))
}

/// Whether a caveat says what was tried or what was not, in the form the
/// warning suggests. What it says is not judged.
fn settles(caveat: &str) -> bool {
    let caveat = caveat.trim();
    SETTLES.iter().any(|start| {
        caveat
            .get(..start.len())
            .is_some_and(|open| open.eq_ignore_ascii_case(start))
            && caveat[start.len()..].contains(char::is_alphanumeric)
    }) && !UNFILLED.iter().any(|words| caveat.contains(words))
}

/// The warning about a conclusion that says so in a part of its statement, or
/// `None`: it declares a claim form, a caveat says what was tried or not, it
/// rests on an assessment that shows the work, or the narrow match already
/// asks for more.
pub(crate) fn warning(prefix: &[String], state: &State, conclusion: &Record) -> Option<String> {
    let statement = conclusion.body["statement"].as_str()?;
    if !conclusion.body["claim_form"].is_null() || nothing_found::says_nothing_found(statement) {
        return None;
    }
    if conclusion.body["caveats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(settles)
    {
        return None;
    }
    let said = clause(statement)?;
    let shown = absence_gate::absence_claims(state, conclusion)
        .iter()
        .any(|claim| claim.evaluation.satisfied && claim.basis.detection_limit.is_some());
    if shown {
        return None;
    }
    let id = conclusion.header.id;
    let run = |words: &[&str]| {
        let mut argv = prefix.to_vec();
        argv.extend(words.iter().map(|word| (*word).to_owned()));
        crate::display_argv(&argv)
    };
    Some(format!(
        "{id} says in part that a search or test came up empty: {}. What was tried, and could it have shown the thing if it was there? If the case does not say, record one of these:\n\
         - a caveat that starts \"Tried:\" or \"Not tried:\", which settles this warning: {}\n\
         - that part as its own conclusion, on an assessment made with --looked-for: {}",
        investigation_core::authored_text::quote(&said),
        run(&[
            "conclusion",
            "amend",
            &id.to_string(),
            "--add-caveat",
            SUGGESTED_CAVEAT,
            "--reason",
            "TEXT",
        ]),
        run(&[
            "conclusion",
            "add",
            "THAT PART",
            "--claim-form",
            "absence",
            "--support",
            "ASSESS_ID",
        ]),
    ))
}

/// [`warning`] for each conclusion this write added or amended. A review or a
/// change of status writes a revision too, and says nothing new.
pub(crate) fn receipt_warnings(prefix: &[String], state: &State, receipt: &Receipt) -> Vec<String> {
    let mut warnings = Vec::new();
    for change in receipt.created.iter().chain(&receipt.updated) {
        if change.id.kind() != Kind::Conclusion {
            continue;
        }
        let Some(record) = state
            .current(change.id)
            .filter(|record| nothing_found::live(record))
        else {
            continue;
        };
        let before = record
            .header
            .acceptance_sequence
            .checked_sub(1)
            .and_then(|sequence| state.record_at(change.id, sequence));
        if before.is_some_and(|before| authored(before) == authored(record)) {
            continue;
        }
        if let Some(warning) = warning(prefix, state, record)
            && !warnings.contains(&warning)
        {
            warnings.push(warning);
        }
    }
    warnings
}

/// The body of a conclusion without what a review sets.
fn authored(conclusion: &Record) -> Value {
    let mut body = conclusion.body.clone();
    if let Some(fields) = body.as_object_mut() {
        fields.retain(|field, _| !REVIEWED.contains(&field.as_str()));
    }
    body
}

#[cfg(test)]
mod tests {
    use super::{SUGGESTED_CAVEAT, clause, settles};
    use crate::nothing_found::says_nothing_found;

    #[test]
    fn a_part_that_came_up_empty_is_quoted() {
        for (statement, said) in [
            // The five of a real casebook that the narrow match misses.
            (
                "The reload gap is spread over the front end; warm work is near parity. No lever of >=5% that keeps diagnostics and compile decisions identical was found; the integer entry is a net win.",
                "No lever of >=5% that keeps diagnostics and compile decisions identical was found",
            ),
            (
                "Copy-records is per-row store work: row import and one heap array plus malloc per output row. No small change found; left unchanged.",
                "No small change found",
            ),
            (
                "Lever 1 was tested and was not realised. No other lever at 5% or more with identical observables was found in the policy-eval map at 01883919.",
                "No other lever at 5% or more with identical observables was found in the policy-eval map at 01883919",
            ),
            (
                "No regression. The 104.7 us board-2 reading is process-level noise on a 3-sample row",
                "No regression",
            ),
            (
                "The remaining gap is fixed cost: schema validation and cold cache misses; no remaining lever keeping diagnostics identical reaches 5% of reject",
                "no remaining lever keeping diagnostics identical reaches 5% of reject",
            ),
            // The same kinds in other words.
            (
                "The pool leaks a connection. No other cause was found.",
                "No other cause was found",
            ),
            (
                "Sign-in is slow (no fault, leak or lost row was seen in the store)",
                "no fault, leak or lost row was seen in the store",
            ),
            (
                "The worker is fixed. In the second sweep no lost job was seen",
                "In the second sweep no lost job was seen",
            ),
            (
                "The index is 8% faster, with no regressions",
                "with no regressions",
            ),
            (
                "The retry fixes the upload, and the hang did not reproduce in 40 runs",
                "and the hang did not reproduce in 40 runs",
            ),
            (
                "Reads are faster; the tests did not show any change in memory",
                "the tests did not show any change in memory",
            ),
            (
                "The patch is safe. The sweep found nothing",
                "The sweep found nothing",
            ),
            (
                "The queue is the bottleneck. There is no evidence of a second one",
                "There is no evidence of a second one",
            ),
            (
                "The new parser is smaller, with no measurable gain in speed",
                "with no measurable gain in speed",
            ),
            ("Six pages were read. None was found", "None was found"),
        ] {
            assert!(!says_nothing_found(statement), "{statement}");
            assert_eq!(clause(statement).as_deref(), Some(said), "{statement}");
        }
    }

    #[test]
    fn an_ordinary_statement_of_fact_is_left_alone() {
        for statement in [
            // A list that was measured in full, with the bound.
            "The cut saves 8%, and no workload rises by more than 0.04%",
            "Telemetry falls 7%, with no workload over +0.3% on the 35-workload sweep",
            "Import is 4% cheaper, with no regression past 0.04% elsewhere",
            "The controls show no cost beyond 1 ns on three workloads",
            "None of the three variants justified adoption",
            "None of levers 2-4 pays within the gate",
            // A design property, or the result of a change that was measured.
            "The call is 2.8% faster with no semantic change and no retained memory",
            "Allocations fall 15%, with no change to diagnostics or programs",
            "The pool saves 5% of instructions but no cycles",
            "The cache makes no difference to the cold start",
            "The keep costs what malloc costs; it does not pay",
            // A "no" that opens an answer or a decision.
            "No: 96-byte nodes make steering about 8 percent faster",
            "No per-check arena: the internal route stops at borrowed types",
            "No fix is needed in the export path",
            // How something behaves.
            "Sign-in refuses a request with no token",
            "The parser found no newline, so it read past the buffer",
            "The job stops early. No migration was found, so the deploy stopped",
            "The page is empty. If no row was found, nothing was logged",
            "The deploy failed because no migration was found",
            "Each miss is slow: no row is found in the first shard",
            "The run is short. No request that was seen twice is billed twice",
            "Six faults were missed. Nothing found here blocks the switch",
            "It answered from a search hit, or found nothing that way",
            // What was not established, which claims no search.
            "No option is yet shown to meet all hard constraints",
            "The source does not show that uploads got slower",
            // Someone else's words.
            "The page prints \"no fault was found\" for every input",
            "The log ends with `no regression`",
            "",
        ] {
            assert_eq!(clause(statement), None, "{statement}");
        }
    }

    #[test]
    fn only_a_filled_in_caveat_of_the_suggested_form_settles_it() {
        for caveat in [
            "Tried: two sweeps. Not tried: cold starts",
            "Not tried: cold starts",
            "  tried: two sweeps",
            "NOT TRIED: cold starts",
        ] {
            assert!(settles(caveat), "{caveat}");
        }
        for caveat in [
            "One user",
            "We tried: two sweeps",
            "Tried two sweeps",
            "Tried:",
            "Not tried: .",
            SUGGESTED_CAVEAT,
            "Tried: two sweeps. Not tried: WHAT WAS NOT",
            "",
        ] {
            assert!(!settles(caveat), "{caveat}");
        }
    }

    #[test]
    fn a_long_clause_is_cut_around_the_word_that_denies() {
        let statement = format!(
            "The {} tests did not show any change in {}",
            "very ".repeat(20),
            "all of the many stores ".repeat(5)
        );
        let said = clause(&statement).unwrap();
        assert!(
            said.starts_with("... very") && said.ends_with(" ..."),
            "{said}"
        );
        assert!(said.contains("tests did not show any change"), "{said}");
    }
}
