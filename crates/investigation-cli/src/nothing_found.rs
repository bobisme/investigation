//! A conclusion that says nothing was found shows its work (bn-qjv7).
//!
//! "No fault was found in X" is worth what was tried. The claim is a
//! conclusion with `claim_form: absence` that rests on an assessment with an
//! `absence` block, and [`investigation_core::absence_gate`] says whether that
//! basis holds. This module adds only the words around the gate: the flags of
//! `assessment add` that fill the block, the receipt warning, the lines of
//! `report draft` and the refusals of `report check`. The four parts are what
//! a hit would have looked like (`expected_signal`), the attempts
//! (`evidence_refs`), a control (`opportunity`) or the reason why none was
//! possible (`justified_equivalent`), and what was not covered
//! (`detection_limit`).
//!
//! Nothing here judges whether the testing was enough. [`NOT_JUDGED`] says so
//! wherever the parts are asked for.

use investigation_core::{
    absence_gate::{self, AbsenceClaim},
    identity::{Id, Kind},
    prose::{code_ranges, quoted_ranges, sentence_ends},
    state::{Record, State},
    wire::Receipt,
};

/// What the gate cannot tell, said beside each request for the parts.
pub(crate) const NOT_JUDGED: &str =
    "The tool checks that these parts are there. It cannot judge whether the testing was enough.";

/// Words that tie the clause after them to another claim: "because no row was
/// found" gives a reason, and is not itself the claim.
pub(crate) const TIES: &[&str] = &[
    "because",
    "since",
    "so",
    "therefore",
    "hence",
    "thus",
    "if",
    "when",
    "whenever",
    "unless",
    "until",
    "where",
    "which",
    "who",
    "that",
    "whose",
    "although",
    "though",
];
/// Verbs of looking, in the form "no X was VERB".
pub(crate) const FOUND: &[&str] = &[
    "found",
    "seen",
    "observed",
    "detected",
    "identified",
    "discovered",
    "noticed",
    "reproduced",
];
pub(crate) const AUXILIARIES: &[&str] = &["is", "are", "was", "were", "been", "be", "being"];
/// Finite verbs that show the sentence claims something else: "no request seen
/// in the trace is slower than 2 ms".
pub(crate) const OTHER_CLAIM: &[&str] = &[
    "is", "are", "was", "were", "has", "have", "had", "does", "do", "did", "can", "could", "will",
    "would", "may", "might", "must", "should",
];
/// Words that open a phrase of scope before the claim: "In sign-in, no fault
/// was found".
pub(crate) const SCOPES: &[&str] = &[
    "in", "within", "across", "among", "during", "after", "under", "on", "at", "for", "with",
    "from", "over", "by", "despite",
];
/// The longest "X" in "no X was found", in words.
pub(crate) const NAMED: usize = 14;

pub(crate) fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '-' | '_' | '.' | '%')))
        .map(|word| word.trim_matches(['.', '\'', '-']).to_lowercase())
        .filter(|word| !word.is_empty())
        .collect()
}

/// Whether the claim a statement leads with is that a search found nothing.
///
/// Narrow on purpose, since a match refuses a report. It reads the first
/// sentence only, and only these forms, at its start or after one phrase of
/// scope: "no X was found" (seen, observed, detected, ...), "nothing was
/// found", "no evidence of X", "we found no X" and "the tests found no X".
/// A "no" that describes how something behaves ("a request with no token is
/// refused") matches none of them, nor does a clause that gives a reason.
pub(crate) fn says_nothing_found(statement: &str) -> bool {
    let code = code_ranges(statement);
    let quoted = quoted_ranges(statement, &code);
    let end = sentence_ends(statement, &code, &quoted)
        .first()
        .copied()
        .unwrap_or(statement.len());
    // What stands in code or quotes is someone else's words.
    let mut sentence = String::new();
    let mut at = 0;
    let mut spans: Vec<_> = code.iter().chain(&quoted).collect();
    spans.sort_unstable();
    for (start, _, _, close) in spans {
        if *start >= at && *close <= end {
            sentence.push_str(&statement[at..*start]);
            sentence.push_str(" quoted ");
            at = *close;
        }
    }
    sentence.push_str(statement.get(at..end).unwrap_or_default());
    if leads(&words(&sentence)) {
        return true;
    }
    sentence.split_once(", ").is_some_and(|(scope, rest)| {
        words(scope)
            .first()
            .is_some_and(|word| SCOPES.contains(&word.as_str()))
            && leads(&words(rest))
    })
}

fn leads(sentence: &[String]) -> bool {
    let sentence: Vec<&str> = sentence.iter().map(String::as_str).collect();
    // A reason or a condition: the sentence claims something about its cause.
    let tied = |words: &[&str]| words.iter().any(|word| TIES.contains(word));
    let mut rest = sentence.as_slice();
    if let ["there", "is" | "are" | "was" | "were", tail @ ..] = rest {
        rest = tail;
    }
    match rest {
        [
            "no",
            "evidence" | "sign" | "signs" | "trace" | "indication",
            "of" | "that" | "for",
            ..,
        ] => true,
        ["no", tail @ ..] | ["nothing", tail @ ..] => {
            let nothing = rest[0] == "nothing";
            let Some(verb) = tail
                .iter()
                .take(NAMED + 1)
                .position(|word| FOUND.contains(word))
            else {
                return false;
            };
            if tied(tail) || (verb == 0 && !nothing) {
                return false;
            }
            let passive = tail[..verb].iter().any(|word| AUXILIARIES.contains(word));
            passive || !tail[verb..].iter().any(|word| OTHER_CLAIM.contains(word))
        }
        _ => {
            let Some(verb) = sentence.iter().position(|word| {
                matches!(*word, "found" | "find" | "detected" | "saw" | "observed")
            }) else {
                return false;
            };
            let (before, after) = (&sentence[..verb], &sentence[verb + 1..]);
            let searcher = match before {
                ["we" | "i", ..] | ["testing", ..] => true,
                ["the" | "our" | "these" | "this" | "all", who, ..] => matches!(
                    *who,
                    "test" | "tests" | "testing" | "review" | "audit" | "investigation"
                ),
                _ => false,
            };
            let none = matches!(after, ["no" | "nothing", ..])
                || (matches!(after, ["any" | "anything", ..])
                    && before
                        .iter()
                        .any(|word| matches!(*word, "not" | "didn't" | "couldn't" | "never")));
            searcher && none && !tied(before) && !tied(after)
        }
    }
}

/// What a claim of an absence still lacks, in words; empty when it holds.
pub(crate) fn lacks(state: &State, conclusion: &Record) -> Vec<String> {
    let claims = absence_gate::absence_claims(state, conclusion);
    if claims.is_empty() {
        return vec!["no assessment in its support says what was looked for, what was tried, how the test was shown to work and what was not covered".to_owned()];
    }
    let mut lacks = Vec::new();
    for claim in &claims {
        let id = claim.record_ref.id;
        for item in &claim.evaluation.missing {
            let refs: Vec<String> = item.refs.iter().map(|r| r.id.to_string()).collect();
            let named = if refs.is_empty() {
                String::new()
            } else {
                format!(" ({})", refs.join(", "))
            };
            lacks.push(format!(
                "{id}: {}{named}",
                item.message.trim_end_matches('.')
            ));
        }
        if claim.basis.detection_limit.is_none() {
            lacks.push(format!("{id}: It does not say what was not covered"));
        }
    }
    // Another basis under the same support that does not hold blocks it too.
    if lacks.is_empty()
        && let Err(failure) = absence_gate::promotion_gate(state, conclusion)
    {
        lacks.push(failure.error.message);
    }
    lacks
}

/// The two commands that record the basis of `conclusion` and mark it, with
/// the IDs the case already has. Words in capitals are the author's to write.
pub(crate) fn commands(prefix: &[String], state: &State, conclusion: &Record) -> [Vec<String>; 2] {
    let case = conclusion.header.case_id;
    let claims = absence_gate::absence_claims(state, conclusion);
    let support: Vec<Id> = conclusion.body["support_refs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|reference| reference["id"].as_str()?.parse().ok())
        .collect();
    let mut attempts: Vec<Id> = claims
        .iter()
        .flat_map(|claim| claim.attempts.iter().map(|attempt| attempt.id))
        .chain(
            support
                .iter()
                .copied()
                .filter(|id| matches!(id.kind(), Kind::Observation | Kind::Run)),
        )
        .collect();
    attempts.sort();
    attempts.dedup();
    let mut questions = state
        .records_of_kind(Kind::Question)
        .filter(|question| question.header.case_id == case)
        .map(|question| question.header.id);
    let subject = match (questions.next(), questions.next()) {
        (Some(question), None) => question,
        _ => case,
    };
    let argv =
        |words: Vec<String>| -> Vec<String> { prefix.iter().cloned().chain(words).collect() };
    let text = |words: &[&str]| {
        words
            .iter()
            .map(|word| (*word).to_owned())
            .collect::<Vec<_>>()
    };
    let mut assess = text(&["assessment", "add"]);
    assess.push(subject.to_string());
    assess.extend(text(&["--relation", "supports"]));
    if attempts.is_empty() {
        assess.extend(text(&["--evidence", "ATTEMPT_OBS_ID"]));
    }
    for attempt in attempts {
        assess.extend(["--evidence".to_owned(), attempt.to_string()]);
    }
    assess.extend(text(&[
        "--looked-for",
        "WHAT A HIT WOULD HAVE LOOKED LIKE",
        "--control",
        "OBS_ID_WHERE_THE_TEST_DID_SHOW_IT",
        "--not-covered",
        "WHAT WAS NOT TRIED",
        "--reason",
        "WHY THE ATTEMPTS SUPPORT IT",
    ]));
    let mut amend = text(&["conclusion", "amend"]);
    amend.push(conclusion.header.id.to_string());
    amend.extend(text(&[
        "--claim-form",
        "absence",
        "--add-support",
        "THE_NEW_ASSESSMENT_ID",
    ]));
    for claim in claims {
        amend.extend([
            "--remove-support".to_owned(),
            claim.record_ref.id.to_string(),
        ]);
    }
    amend.extend(text(&["--reason", "Shows the work behind nothing found"]));
    [argv(assess), argv(amend)]
}

/// The commands as the text of a warning or a fix.
pub(crate) fn how(prefix: &[String], state: &State, conclusion: &Record) -> String {
    let [assess, amend] = commands(prefix, state, conclusion);
    let closed = state
        .current(conclusion.header.case_id)
        .is_some_and(|case| case.body["lifecycle"] == "closed");
    let reopen = if closed {
        let mut reopen = prefix.to_vec();
        reopen.extend(["case", "reopen", "--reason", "TEXT"].map(str::to_owned));
        format!("Reopen the case first: {}\n", crate::display_argv(&reopen))
    } else {
        String::new()
    };
    format!(
        "{reopen}Record the work, then point the conclusion at it:\nRun: {}\nRun: {}\nIf no control was possible, give --no-control 'WHY' instead of --control.",
        crate::display_argv(&assess),
        crate::display_argv(&amend)
    )
}

/// Receipt warnings for the conclusions this write made or changed: one that
/// says nothing was found and is not marked, or is marked and does not show
/// its work.
pub(crate) fn receipt_warnings(prefix: &[String], state: &State, receipt: &Receipt) -> Vec<String> {
    let mut warnings = Vec::new();
    for change in receipt.created.iter().chain(&receipt.updated) {
        if change.id.kind() != Kind::Conclusion {
            continue;
        }
        let Some(record) = state.current(change.id).filter(|record| live(record)) else {
            continue;
        };
        let id = change.id;
        let problem = if absence_gate::claims_absence(record) {
            let lacks = lacks(state, record);
            if lacks.is_empty() {
                continue;
            }
            format!(
                "{id} says nothing was found, but it does not show its work, so it reads as inconclusive: {}.",
                lacks.join("; ")
            )
        } else if unmarked(record) {
            format!(
                "{id} says nothing was found, and the case does not hold what that rests on. report check refuses it until it does."
            )
        } else {
            continue;
        };
        let warning = format!("{problem} {} {NOT_JUDGED}", how(prefix, state, record));
        if !warnings.contains(&warning) {
            warnings.push(warning);
        }
    }
    warnings
}

/// Whether a conclusion says nothing was found and declares no claim form.
pub(crate) fn unmarked(conclusion: &Record) -> bool {
    conclusion.body["claim_form"].is_null()
        && conclusion.body["statement"]
            .as_str()
            .is_some_and(says_nothing_found)
}

pub(crate) fn live(conclusion: &Record) -> bool {
    !matches!(
        conclusion.body["status"].as_str(),
        Some("superseded" | "retracted" | "rejected" | "withdrawn")
    )
}

/// Each claim's parts as one line each, for the material of `report draft`.
/// `id` gives a record's ID when the audience may see it.
pub(crate) fn draft_lines(claim: &AbsenceClaim, id: &impl Fn(Id) -> Option<String>) -> String {
    let list = |refs: &[investigation_core::command::RevisionRef]| -> String {
        let shown: Vec<String> = refs
            .iter()
            .filter_map(|reference| id(reference.id))
            .map(|id| format!("`{id}`"))
            .collect();
        if shown.is_empty() {
            "(withheld)".to_owned()
        } else {
            shown.join(", ")
        }
    };
    let said = |text: &Option<String>| {
        text.as_deref()
            .map_or_else(|| "NOT RECORDED".to_owned(), |text| format!("\"{text}\""))
    };
    let basis = &claim.basis;
    let shown_to_work = if !claim.controls.is_empty() {
        format!("the test did show it in {}", list(&claim.controls))
    } else if let Some(reason) = &basis.justified_equivalent {
        format!("no control was possible: \"{reason}\"")
    } else if let Some(opportunity) = &basis.opportunity {
        format!("\"{}\"", opportunity.description)
    } else {
        "NOT RECORDED".to_owned()
    };
    format!(
        "- A hit would have looked like: {}.\n- What was tried: {}.\n- Whether the test could succeed: {shown_to_work}.\n- Not covered: {}.\n",
        said(&basis.expected_signal),
        list(&claim.attempts),
        said(&basis.detection_limit),
    )
}

#[cfg(test)]
mod tests {
    use super::says_nothing_found;

    #[test]
    fn a_claim_that_leads_with_nothing_found_matches() {
        for statement in [
            "No security fault was found in sign-in, sessions, roles, jobs, job documents or web pages within the tests run",
            "No fault found in sign-in",
            "Within the tests run, no fault was found in sign-in.",
            "No regression above 2% was seen on any of the 35 workloads",
            "Nothing was found in the job pages",
            "Nothing unusual was observed after the restart",
            "There is no evidence of a leak in the pool",
            "There was no sign of a second writer",
            "We found no way to read another firm's record",
            "We did not find any missing check in the job pages",
            "The tests found no fault in sign-in",
            "Testing sign-in and sessions found nothing",
            "No memory leak has been detected over 24 hours",
        ] {
            assert!(says_nothing_found(statement), "{statement}");
        }
    }

    #[test]
    fn an_ordinary_conclusion_with_a_no_in_it_does_not_match() {
        for statement in [
            "Sign-in refuses a request with no token",
            "The cache makes no difference to the cold start",
            "No request seen in the trace is slower than 2 ms",
            "No request that was seen twice is billed twice",
            "No lock is held while the row is written",
            "The parser found no newline, so it read past the buffer",
            "The worker found no free slot and exited",
            "The deploy failed because no migration was found",
            "No migration was found, so the deploy stopped",
            "The export is empty when nothing was found",
            "The page prints \"no fault was found\" for every input",
            "`No row was found` is the text of the 404 page",
            "The pool leaks a connection. No other cause was found.",
            "The two builds are not different in speed",
            "None of the three variants justified adoption",
            "No.",
            "",
        ] {
            assert!(!says_nothing_found(statement), "{statement}");
        }
    }
}
