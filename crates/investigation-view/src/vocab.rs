//! The words of the view: every status as a word, a shape, a tone and a
//! one-line meaning, and the plain phrases for product fields. Ported from
//! the prototype's `STATUS`, `GAP_STATUS`, `KIND_NAME`, `FIELD_PHRASE`,
//! `LEAD` and `WORDS`; the owner reviewed this wording over ten rounds.

/// (key, label, glyph, tone, meaning), in the order the Status key lists them.
pub(crate) const STATUS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "current",
        "Current",
        "●",
        "good",
        "Up to date with the record it describes.",
    ),
    (
        "stale",
        "Stale",
        "◐",
        "warn",
        "What it describes has changed since it was written; read the record itself.",
    ),
    (
        "needs_review",
        "Needs review",
        "◐",
        "warn",
        "Something it relies on changed; it may no longer hold as written.",
    ),
    (
        "superseded",
        "Superseded",
        "↷",
        "muted",
        "Replaced by a newer version; kept only as history.",
    ),
    (
        "rejected",
        "Rejected",
        "✕",
        "bad",
        "Ruled out by the recorded evidence.",
    ),
    (
        "rejected_within_scope",
        "Rejected (within scope)",
        "✕",
        "bad",
        "Ruled out by the recorded evidence, for the stated scope only.",
    ),
    (
        "retracted",
        "Retracted",
        "✕",
        "muted",
        "Withdrawn by its author; it no longer counts.",
    ),
    (
        "validated",
        "Validated",
        "✔",
        "good",
        "A review accepted it on the recorded evidence. It can still change if the evidence does.",
    ),
    (
        "proposed",
        "Proposed",
        "?",
        "info",
        "Under consideration. A proposed decision still awaits acceptance.",
    ),
    ("open", "Open", "○", "info", "Not answered yet."),
    (
        "answered",
        "Answered",
        "✔",
        "good",
        "Answered by a recorded conclusion.",
    ),
    ("active", "Active", "●", "good", "In use as evidence."),
    (
        "valid",
        "Valid",
        "✔",
        "good",
        "The reading was judged sound, so it counts as evidence.",
    ),
    (
        "invalid",
        "Invalid measurement",
        "⊘",
        "bad",
        "The reading cannot be trusted, so it is not evidence either way.",
    ),
    ("unknown", "Unknown", "…", "muted", "Not recorded."),
    (
        "recorded",
        "Recorded",
        "·",
        "muted",
        "Recorded; this kind of record has no further status.",
    ),
    (
        "submitted",
        "Submitted",
        "✎",
        "info",
        "A review someone recorded; it is not a vote and changes nothing by itself.",
    ),
    (
        "frozen",
        "Locked plan",
        "■",
        "good",
        "The plan's predictions and controls were locked before the results.",
    ),
    (
        "draft",
        "Draft plan",
        "□",
        "warn",
        "Not locked yet: its predictions and controls could still change after results arrive.",
    ),
    (
        "supports",
        "Supports",
        "▲",
        "good",
        "This assessment reads the evidence as in favour.",
    ),
    (
        "contradicts",
        "Contradicts",
        "▼",
        "bad",
        "This assessment reads the evidence as against.",
    ),
    (
        "inconclusive",
        "Inconclusive",
        "◇",
        "muted",
        "This assessment reads the evidence as saying nothing either way.",
    ),
    (
        "gaps_identified",
        "Found gaps",
        "◈",
        "warn",
        "The challenge found weaknesses; each is listed.",
    ),
    (
        "completed",
        "Completed",
        "✔",
        "good",
        "The attempt ran to the end.",
    ),
    (
        "failed",
        "Failed",
        "⚠",
        "bad",
        "The attempt did not work, so it says nothing either way.",
    ),
    (
        "blocked",
        "Blocked",
        "⏸",
        "warn",
        "Waiting on something outside the case.",
    ),
    ("missing", "Missing", "∅", "muted", "No evidence came back."),
    (
        "complete",
        "Complete",
        "✔",
        "good",
        "All the evidence the attempt was meant to produce came back.",
    ),
    (
        "proposed_unreviewed",
        "Unreviewed proposal",
        "?",
        "info",
        "Written by the investigator; nobody has reviewed it yet.",
    ),
    (
        "verified",
        "Verified",
        "✔",
        "good",
        "The quoted text was found in the retained file, byte for byte.",
    ),
    (
        "not_applicable",
        "No quote",
        "–",
        "muted",
        "The record names exact bytes instead of quoting text.",
    ),
    // Statuses of evaluative records (decisions, options, comparisons, assumptions).
    (
        "accepted",
        "Accepted",
        "✔",
        "good",
        "The decision was accepted.",
    ),
    (
        "previously_accepted",
        "Previously accepted",
        "↷",
        "muted",
        "The recorded decision lifecycle is accepted. Its effective status calls for renewed review.",
    ),
    (
        "conditional",
        "Accepted on conditions",
        "◑",
        "warn",
        "Accepted, but only while the recorded hard conditions hold.",
    ),
    (
        "eligible",
        "Eligible",
        "○",
        "info",
        "Still a valid option; nothing has ruled it out.",
    ),
    (
        "challenged",
        "Challenged",
        "◈",
        "warn",
        "Recorded as challenged: something recorded casts doubt on it.",
    ),
    (
        "meets",
        "Meets",
        "▲",
        "good",
        "The option meets this criterion.",
    ),
    (
        "partially_meets",
        "Partly meets",
        "◇",
        "warn",
        "The option meets this criterion only in part.",
    ),
    (
        "fails",
        "Fails",
        "▼",
        "bad",
        "The option does not meet this criterion.",
    ),
    (
        "hard",
        "Hard criterion",
        "■",
        "info",
        "A must-have: an option that fails it cannot be chosen.",
    ),
    (
        "soft",
        "Soft criterion",
        "□",
        "muted",
        "Weighed against the others; an option can fall short of it.",
    ),
    (
        "uncertain",
        "Uncertain",
        "?",
        "warn",
        "The decision was accepted although this comparison is uncertain, as the product lists it. In these cases that means its result is unknown, or the reading it cites was recorded but never assessed (inferred by this viewer).",
    ),
    (
        "chosen",
        "Chosen",
        "★",
        "good",
        "Derived: the option the decision's choice names.",
    ),
    (
        "not_chosen",
        "Not chosen",
        "☆",
        "muted",
        "Derived: compared in the decision but not the option its choice names. The option's own recorded status is on its screen.",
    ),
    (
        "s_stalled",
        "Stalled",
        "⧖",
        "warn",
        "Derived from the stall the product records: these blockers have not changed while later work was accepted.",
    ),
    // The stop-or-defer option of next.
    (
        "s_stop",
        "Stop or defer",
        "■",
        "muted",
        "The product's next output offers stopping or deferring as an alternative to the ranked steps.",
    ),
    // Groups of test results, derived by this viewer.
    (
        "t_positive",
        "Valid positive",
        "▲",
        "good",
        "The test worked and found the effect it looked for.",
    ),
    (
        "t_negative",
        "Valid negative",
        "▽",
        "info",
        "The test worked and found no effect. That is a real result: it counts against an explanation.",
    ),
    (
        "t_invalid",
        "Invalid measurement",
        "⊘",
        "bad",
        "The test ran but its reading cannot be trusted, so it is not evidence either way.",
    ),
    (
        "t_failed",
        "Failed",
        "⚠",
        "bad",
        "The test did not work (nothing usable came back), so it says nothing either way.",
    ),
    (
        "t_blocked",
        "Blocked",
        "⏸",
        "warn",
        "The test is waiting on something outside the case and has no result yet.",
    ),
    (
        "t_other",
        "Ran, effect not recorded",
        "◇",
        "muted",
        "The test ran and nothing marks its evidence invalid, but no coverage cell or assessment says whether it found an effect, so this viewer counts it as neither positive nor negative. The product records no kind of result for a test.",
    ),
    // Product statuses that the prototype cases never showed.
    (
        "valid_unassessed",
        "Validity not assessed",
        "?",
        "warn",
        "Only the recorder says this reading is valid. No measurement assessment establishes it, so the product does not yet count it as evidence.",
    ),
    (
        "candidate",
        "Candidate",
        "○",
        "muted",
        "Put forward as an answer; not yet marked ready for review.",
    ),
    (
        "review_ready",
        "Ready for review",
        "◔",
        "info",
        "Its author marks it ready for an independent review; nobody has validated it yet.",
    ),
    (
        "assessed",
        "Assessed",
        "●",
        "good",
        "The comparison has been judged.",
    ),
    ("closed", "Closed", "■", "muted", "The case is closed."),
    (
        "paused",
        "Paused",
        "‖",
        "warn",
        "Work on the case is paused.",
    ),
    (
        "deferred",
        "Deferred",
        "»",
        "muted",
        "Set aside for later on purpose.",
    ),
    (
        "disputed",
        "Disputed",
        "◐",
        "warn",
        "Something it relies on is contested, or an objection to it is open.",
    ),
    (
        "no_gap_identified_within_scope",
        "Found no gaps",
        "✓",
        "good",
        "The review found no gap within the scope it checked; that is not proof that nothing is missing.",
    ),
    (
        "non_diagnostic",
        "Not diagnostic",
        "◇",
        "muted",
        "The evidence does not tell the explanations apart.",
    ),
    (
        "objects",
        "Objects",
        "✕",
        "bad",
        "The validation review objects to it.",
    ),
    (
        "partial",
        "Partly valid",
        "◑",
        "warn",
        "The measurement is valid only in part.",
    ),
    (
        "resolved",
        "Resolved",
        "✓",
        "good",
        "The objection has been answered.",
    ),
    (
        "retired",
        "Retired",
        "■",
        "muted",
        "No longer in use; kept as history.",
    ),
    (
        "ruled_out",
        "Ruled out",
        "✕",
        "bad",
        "The product records the option as ruled out.",
    ),
    (
        "supported",
        "Supported",
        "▲",
        "good",
        "Evidence supports the assumption.",
    ),
    (
        "unassessed",
        "Unassessed",
        "○",
        "muted",
        "Nobody has checked the assumption yet.",
    ),
    (
        "withdrawn",
        "Withdrawn",
        "✕",
        "muted",
        "Withdrawn by whoever recorded it.",
    ),
    (
        "cancelled",
        "Cancelled",
        "■",
        "muted",
        "The test was cancelled before it finished.",
    ),
    (
        "running",
        "Running",
        "◔",
        "info",
        "The test is still running.",
    ),
    (
        "declared",
        "Declared",
        "○",
        "muted",
        "The test is planned but has not started.",
    ),
    (
        "holds",
        "Holds",
        "▲",
        "good",
        "The claim held when it was checked.",
    ),
    (
        "does_not_hold",
        "Does not hold",
        "▼",
        "bad",
        "The claim did not hold when it was checked.",
    ),
    // Lesson labels, derived by this viewer.
    (
        "l_valid",
        "Rests on valid tests",
        "✔",
        "good",
        "Every record this lesson cites is a test that worked and gave a valid result.",
    ),
    (
        "l_unverified",
        "Rests on unavailable or unverified sources",
        "⚠",
        "warn",
        "At least one record this lesson cites is not a valid test result, so the lesson is speculative.",
    ),
    // Gap statuses (GAP_BADGE).
    (
        "g_ready",
        "Ready to do",
        "▶",
        "info",
        "Can be done now from what is already recorded.",
    ),
    (
        "g_source",
        "Needs evidence",
        "∅",
        "info",
        "Nothing recorded yet bears on it; it needs new evidence.",
    ),
    (
        "g_external",
        "Needs action outside the case",
        "⏸",
        "warn",
        "Someone has to do or obtain something in the world first.",
    ),
    (
        "g_quality",
        "Blocked on measurement quality",
        "⊘",
        "warn",
        "A reading it depends on is invalid, or nobody has assessed whether it is valid.",
    ),
    (
        "g_stale",
        "Stale",
        "◐",
        "warn",
        "Something it relied on was revised.",
    ),
    (
        "g_deferred",
        "Deferred",
        "⇥",
        "info",
        "Put aside on purpose; still visible.",
    ),
    ("g_resolved", "Resolved", "✔", "info", "No longer open."),
];

/// (product gap status, badge key, heading, meaning), in the Gaps screen's order.
pub(crate) const GAP_STATUS: &[(&str, &str, &str, &str)] = &[
    (
        "ready_to_analyze",
        "g_ready",
        "Ready to do",
        "Can be done now from what is already recorded.",
    ),
    (
        "requires_source",
        "g_source",
        "Needs evidence",
        "Nothing recorded yet bears on it; it needs new evidence.",
    ),
    (
        "requires_external_action",
        "g_external",
        "Needs action outside the case",
        "Someone has to do or obtain something in the world first.",
    ),
    (
        "blocked_by_quality",
        "g_quality",
        "Blocked on measurement quality",
        "A reading it depends on is invalid, or nobody has assessed whether it is valid.",
    ),
    (
        "stale_due_to_revision",
        "g_stale",
        "Stale",
        "Something it relied on was revised.",
    ),
    (
        "deferred",
        "g_deferred",
        "Deferred",
        "Put aside on purpose; still visible.",
    ),
    ("resolved", "g_resolved", "Resolved", "No longer open."),
];

pub(crate) fn status_label(key: &str) -> Option<&'static str> {
    STATUS.iter().find(|row| row.0 == key).map(|row| row.1)
}

/// `st_word`: a status in running text, its label in lower case.
pub(crate) fn st_word(key: &str) -> String {
    status_label(key)
        .map(str::to_owned)
        .unwrap_or_else(|| key.replace('_', " "))
        .to_lowercase()
}

pub(crate) fn gap_badge(status: &str) -> &'static str {
    GAP_STATUS
        .iter()
        .find(|row| row.0 == status)
        .map_or("unknown", |row| row.1)
}

pub(crate) fn kind_name(kind: &str) -> Option<&'static str> {
    Some(match kind {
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
        "rpt" => "Report",
        "obj" => "Objection",
        _ => return None,
    })
}

/// Plain phrases for the field a record cites another through.
pub(crate) const FIELD_PHRASE: &[(&str, &str)] = &[
    ("support_refs", "cites it as support"),
    ("contradiction_refs", "cites it as a contradiction"),
    (
        "causal_test.baseline",
        "uses it as the before reading of its test",
    ),
    (
        "causal_test.treatment",
        "uses it as the with-change reading of its test",
    ),
    (
        "causal_test.reversal",
        "uses it as the change-undone reading of its test",
    ),
    ("causal_test.factor_ref", "tests it as a cause"),
    ("causal_factors.hypothesis_ref", "names it as a cause"),
    ("evidence_refs", "weighs it as evidence"),
    ("disposition_evidence_refs", "was rejected using it"),
    ("subject_ref", "is about it"),
    ("subject_refs", "is about it"),
    ("run_ref", "came from this test"),
    (
        "revises.observation_ref",
        "was revised by a later passage of its source",
    ),
    ("materials_examined", "examined it"),
    ("rival_refs", "names it as a rival"),
    ("alternative_to", "is an alternative to it"),
    ("question_ref", "addresses this question"),
    ("review_ref", "was validated by this review"),
    ("successor_ref", "was replaced by it"),
    (
        "effective_steps.support_refs",
        "cites it for a step that worked",
    ),
    (
        "invalid_or_misleading_steps.support_refs",
        "cites it for a step that misled",
    ),
    ("lessons.support_refs", "cites it for a lesson"),
    ("novel_gaps.record_refs", "raised it as a new gap"),
    ("artifact_refs", "attached this file"),
    ("basis.artifact_ref", "quotes this file"),
    (
        "methods_attempted.inquiry_ref",
        "names this plan as a method",
    ),
    (
        "rival_expectations.rival_ref",
        "weighed it against this rival",
    ),
    (
        "coverage_plan.links.record_refs",
        "places it in a coverage cell",
    ),
    ("comparison_refs", "weighs this comparison"),
    ("cited_refs", "cites it in the written report"),
    (
        "acceptance_challenges.uncertain_comparisons",
        "was accepted although this is uncertain",
    ),
    (
        "acceptance_challenges.conditional_hard_criteria",
        "was accepted with this criterion met only on conditions",
    ),
    ("criterion_ref", "judges on this criterion"),
    ("option_ref", "judges this option"),
    ("compared_alternatives", "compared this option"),
    ("choice.option_ref", "chose this option"),
    (
        "hard_conditions.criterion_ref",
        "makes this a hard condition",
    ),
    ("assumption_refs", "rests on this assumption"),
    (
        "reversal_conditions.assumption_ref",
        "would be reversed if this fails",
    ),
    (
        "reversal_conditions.comparison_ref",
        "would be reversed by a change here",
    ),
    (
        "reversal_conditions.criterion_ref",
        "would be reversed by a change here",
    ),
    (
        "reversal_conditions.option_ref",
        "would be reversed by a change here",
    ),
    ("supersedes", "replaces it"),
    ("superseded_by", "was replaced by it"),
    ("transforms.input", "was made from it"),
    (
        "inquiry.confirmatory.predictions.rival_ref",
        "predicts against this rival",
    ),
];

pub(crate) fn field_phrase(field: &str) -> Option<&'static str> {
    FIELD_PHRASE
        .iter()
        .find(|row| row.0 == field)
        .map(|row| row.1)
}

/// Fields whose references are bookkeeping, not use.
pub(crate) const SKIP_FIELDS: &[&str] = &[
    "read_set",
    "memberships",
    "evidence_links",
    "case_ref",
    "related_refs",
    "audited_subject_refs",
    "source",
    "lineage",
    "gate_policy",
];

/// The blocks a record screen shows first, by record kind.
pub(crate) fn lead(kind: &str) -> &'static [&'static str] {
    match kind {
        "concl" => &[
            "The deciding test",
            "What is against it",
            "Caveats",
            "Objections to this record",
            "Confidence",
        ],
        "obj" => &[
            "About",
            "What happened",
            "Evidence for the resolution",
            "Answering review",
            "Check requested",
        ],
        "dec" => &[
            "Chosen",
            "Hard conditions",
            "Reversed if",
            "How the options compared",
        ],
        "run" => &["Why it is in this group", "What it produced"],
        "hyp" => &[
            "Still in play instead",
            "What would rule it out",
            "What it rests on",
            "What is against it",
        ],
        "obs" => &[
            "Limits",
            "It contradicts",
            "The exact text it cites",
            "Came from the test",
        ],
        "rev" => &["About", "Gaps it found", "New gaps it raised"],
        "opt" => &["In the current decision", "How it compared"],
        "crit" => &["How the options did"],
        "cmp" => &["Basis", "Option", "Criterion"],
        "asm" => &["If it is wrong", "Why it is in doubt", "Rationale"],
        "assess" => &["About", "Reasoning"],
        "ann" => &[
            "The synopsis",
            "The note",
            "Why it is stale",
            "How much is covered",
        ],
        "q" => &["Context"],
        _ => &[],
    }
}

/// Words this page uses beside the product's own, for the kinds a case has.
pub(crate) const WORDS: &[(Option<&str>, &str, &str)] = &[
    (Some("run"), "Test", "Run"),
    (Some("inq"), "Plan", "Inquiry"),
    (Some("hyp"), "Explanation", "Hypothesis"),
    (
        Some("concl"),
        "Conclusion",
        "Conclusion: the answer to an explanatory question",
    ),
    (
        Some("dec"),
        "Decision",
        "Decision: the answer to an evaluative question, a choice among options",
    ),
    (
        Some("opt"),
        "Option",
        "Option: one of the choices a decision weighs",
    ),
    (
        Some("crit"),
        "Criterion",
        "Criterion: what options are judged on; a hard one is a must-have",
    ),
    (
        Some("cmp"),
        "Comparison",
        "Comparison: one option judged on one criterion; the cells of the grid",
    ),
    (
        Some("asm"),
        "Assumption",
        "Assumption: something the decision takes as true without testing it",
    ),
    (
        None,
        "Step",
        "journal sequence number (shown only under ID and commands)",
    ),
    (Some("ann"), "Note", "annotation (narrative note)"),
    (Some("ann"), "Synopsis", "annotation with the synopsis role"),
];

pub(crate) fn verdict_word(verdict: &str) -> String {
    match verdict {
        "supports" => "supports it".into(),
        "gaps_identified" => "found gaps".into(),
        "refutes" => "refutes it".into(),
        "weakens" => "weakens it".into(),
        other => st_word(other),
    }
}

/// Recorded states that rule an option out, so it is not "Not chosen".
pub(crate) const OPT_OUT: &[&str] = &[
    "ineligible",
    "rejected",
    "ruled_out",
    "withdrawn",
    "retracted",
    "superseded",
];

pub(crate) const GRID_NOTE: &str = "The short row and column labels are shortened by this viewer from each title; hover over or focus a label for the full title.";
pub(crate) const LABEL_NOTE: &str = "Short names are shortened by this viewer from each title; hover over or focus one for the full title.";
pub(crate) const CHOICE_NOTE: &str = "Derived by this viewer from the decision's choice reference. The product records no chosen or not-chosen state on options; each option's own status is on its screen.";

/// The plain wording of next's stop-or-defer moves, by operation.
pub(crate) fn move_words(operation: &str) -> Option<&'static str> {
    Some(match operation {
        "decision.propose" => {
            "Make a decision now, on conditions: name what is still unknown and what would reopen it."
        }
        "question.resolve" => {
            "Close the question as answered, inconclusive or deferred, and say why."
        }
        "case.pause" => "Pause the case, and record the risks left and what would restart it.",
        _ => return None,
    })
}

// ------------------------------------------------------------------ Reports

/// Which recorded field a state word comes from. The same word reads
/// differently by field: `proposed` is "Still open." on an explanation and
/// "Proposed, not accepted." on a decision (ADR 0028 item 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    /// A conclusion's recorded lifecycle.
    Conclusion,
    /// A hypothesis's recorded lifecycle.
    Hypothesis,
    /// A decision's recorded lifecycle.
    Decision,
    /// A question's recorded disposition.
    Question,
    /// A case's lifecycle.
    Case,
    /// A closed case's outcome, for "Closed as …".
    Outcome,
    /// The effective disposition a reviewable record has now.
    Effective,
    /// A record's effective freshness.
    Freshness,
    /// A validation or blindspot review's verdict.
    Verdict,
    /// How separate a review was from the work.
    Isolation,
    /// What a review shares with the work it checks.
    Dependence,
    /// An observation's measurement validity.
    Validity,
    /// An objection's status.
    Objection,
    /// An assessment's relation to its subject.
    Relation,
    /// Why a record needs review: what happened to the record it names,
    /// as a verb phrase after that record's label.
    Trigger,
}

/// (field, recorded word, plain phrase). Where ADR 0028 item 5 gives a
/// phrase it is used word for word; the rest take the label and meaning of
/// [`STATUS`] above, the wording the owner reviewed for the web viewer.
const PHRASES: &[(Of, &str, &str)] = &[
    (
        Of::Conclusion,
        "candidate",
        "Candidate: put forward as an answer, not yet reviewed.",
    ),
    (
        Of::Conclusion,
        "review_ready",
        "Ready for review: nobody has validated it yet.",
    ),
    (
        Of::Conclusion,
        "validated",
        "Validated: a review accepted it on the recorded evidence.",
    ),
    (
        Of::Conclusion,
        "rejected",
        "Rejected: ruled out by the recorded evidence.",
    ),
    (
        Of::Conclusion,
        "retracted",
        "Retracted: withdrawn by its author; it no longer counts.",
    ),
    (Of::Conclusion, "superseded", "Replaced by a later answer."),
    (Of::Hypothesis, "proposed", "Still open."),
    (Of::Hypothesis, "active", "Still open."),
    (
        Of::Hypothesis,
        "rejected_within_scope",
        "Ruled out within this scope.",
    ),
    (Of::Hypothesis, "retired", "Set aside."),
    (Of::Decision, "proposed", "Proposed, not accepted."),
    (Of::Decision, "accepted", "Accepted."),
    (Of::Decision, "superseded", "Replaced by a later choice."),
    (Of::Question, "open", "Open: not answered yet."),
    (Of::Question, "answered", "Answered."),
    (
        Of::Question,
        "inconclusive",
        "Inconclusive: the recorded evidence did not settle it.",
    ),
    (
        Of::Question,
        "deferred",
        "Deferred: set aside for later on purpose.",
    ),
    (Of::Question, "superseded", "Replaced by another question."),
    (Of::Case, "active", "Open."),
    (Of::Case, "paused", "Paused."),
    (Of::Case, "closed", "Closed."),
    (Of::Outcome, "answered", "answered"),
    (Of::Outcome, "chosen", "chosen"),
    (Of::Outcome, "inconclusive", "inconclusive"),
    (Of::Outcome, "abandoned", "abandoned"),
    (Of::Outcome, "superseded", "superseded by another case"),
    (Of::Effective, "current", "Current."),
    (
        Of::Effective,
        "needs_review",
        "Needs review: something it rests on changed after it was written.",
    ),
    (
        Of::Effective,
        "disputed",
        "Disputed: an objection to it, or to what it rests on, is open.",
    ),
    (
        Of::Effective,
        "conditional",
        "Accepted on conditions: it holds only while the recorded hard conditions do.",
    ),
    (Of::Freshness, "current", "current"),
    (Of::Freshness, "needs_review", "needs review"),
    (Of::Freshness, "disputed", "disputed"),
    (Of::Verdict, "supports", "supports it"),
    (Of::Verdict, "objects", "objects to it"),
    (Of::Verdict, "inconclusive", "inconclusive"),
    (Of::Verdict, "gaps_identified", "found gaps"),
    (
        Of::Verdict,
        "no_gap_identified_within_scope",
        "found no gap within the scope it checked",
    ),
    (
        Of::Isolation,
        "same_session_self_review",
        "a self-review in the same session (low independence)",
    ),
    (
        Of::Isolation,
        "fresh_context_unblinded",
        "in a separate session that saw the answer",
    ),
    (
        Of::Isolation,
        "fresh_context_blinded",
        "in a separate session that did not see the answer",
    ),
    (
        Of::Isolation,
        "external_evidence_backed",
        "checked against evidence from outside the case",
    ),
    (Of::Dependence, "shared", "shares its evidence"),
    (
        Of::Dependence,
        "partly_shared",
        "shares part of its evidence",
    ),
    (
        Of::Dependence,
        "independent_on_stated_dimensions",
        "is independent on the dimensions it states",
    ),
    (
        Of::Dependence,
        "unknown",
        "does not say what it shares with the work",
    ),
    (
        Of::Validity,
        "valid",
        "Valid: the reading was judged sound, so it counts as evidence.",
    ),
    (
        Of::Validity,
        "invalid",
        "Invalid: the reading cannot be trusted, so it is not evidence either way.",
    ),
    (
        Of::Validity,
        "partial",
        "Partly valid: the measurement is valid only in part.",
    ),
    (Of::Validity, "unknown", "Validity not assessed."),
    (Of::Objection, "open", "open"),
    (Of::Objection, "resolved", "answered"),
    (Of::Objection, "withdrawn", "withdrawn"),
    (Of::Relation, "supports", "For"),
    (Of::Relation, "contradicts", "Against"),
    (
        Of::Relation,
        "non_diagnostic",
        "Does not tell the explanations apart",
    ),
    (Of::Relation, "inconclusive", "Neither way"),
    (Of::Trigger, "withdrawn", "was withdrawn"),
    (Of::Trigger, "retracted", "was retracted"),
    (Of::Trigger, "retired", "was retired"),
    (Of::Trigger, "rejected", "was rejected"),
    (Of::Trigger, "superseded", "was replaced"),
    (
        Of::Trigger,
        "material_revision",
        "changed after it was written",
    ),
    (
        Of::Trigger,
        "invalid_measurement",
        "was judged an invalid measurement",
    ),
    (Of::Trigger, "validity_lowered", "was judged less valid"),
    (
        Of::Trigger,
        "availability_removed",
        "can no longer be read: its bytes were withdrawn",
    ),
    (
        Of::Trigger,
        "external_mismatch",
        "no longer matches the bytes held elsewhere",
    ),
    (
        Of::Trigger,
        "source_concern",
        "has a recorded concern about its source",
    ),
    (
        Of::Trigger,
        "assumption_disposition",
        "changed its standing as an assumption",
    ),
    (
        Of::Trigger,
        "critical_objection",
        "has an open critical objection",
    ),
    (Of::Trigger, "membership_changed", "changed what it covers"),
    (
        Of::Trigger,
        "objection_raised_after_review",
        "drew an objection after it was reviewed",
    ),
    (
        Of::Trigger,
        "basis_expanded",
        "gained basis after it was reviewed",
    ),
    (
        Of::Trigger,
        "rival_reopened",
        "is open again after the answer ruled it out",
    ),
    (
        Of::Trigger,
        "contrary_assessment",
        "was recorded later and weighs against what the answer confirms or rules out",
    ),
    (
        Of::Trigger,
        "changed_after_report",
        "changed after the report was checked",
    ),
    (
        Of::Trigger,
        "check_set_changed",
        "had its set of checks change",
    ),
    (
        Of::Trigger,
        "missing_dependency",
        "is missing from the case",
    ),
    (Of::Trigger, "circular_basis", "rests on itself in a loop"),
    (
        Of::Trigger,
        "unreadable_basis",
        "has a basis that cannot be read",
    ),
];

/// The plain phrase for a recorded state word of field `of`, or `None` for
/// a word this vocabulary does not know. Reports, the web viewer and the
/// text reads share it; render tests check that every value of each
/// mapped core enum has one.
pub fn phrase(of: Of, word: &str) -> Option<&'static str> {
    PHRASES
        .iter()
        .find(|(field, key, _)| *field == of && *key == word)
        .map(|row| row.2)
}

/// [`phrase`], or the word itself with spaces for underscores when the
/// vocabulary does not know it, so a new recorded word still reads.
pub fn phrase_or_word(of: Of, word: &str) -> String {
    phrase(of, word).map_or_else(|| word.replace('_', " "), str::to_owned)
}

/// The caveat of the review `decision accept DEC` records when it is given
/// no `--review` (ADR 0039). Readers know an authority acceptance by it: it
/// is the deciding authority's acceptance, not a blinded validation.
pub const AUTHORITY_CAVEAT: &str =
    "Authority acceptance: the accepting actor decided; this is not a blinded validation.";

/// The caveat of the review `decision accept DEC --self REASON` records
/// (ADR 0041). Readers know a self-acceptance by it: the proposer accepted its
/// own decision and no second actor looked.
pub const SELF_ACCEPTANCE_CAVEAT: &str =
    "Self-acceptance: the proposer accepted its own decision; no second actor looked at it.";

/// How every reader names a self-acceptance (ADR 0041).
pub const SELF_ACCEPTANCE_WORDS: &str = "accepted by its proposer, no second actor";

/// Whether a stored review body is a self-acceptance (ADR 0041).
pub fn is_self_acceptance(review: &serde_json::Value) -> bool {
    review["caveats"].as_array().is_some_and(|caveats| {
        caveats
            .iter()
            .any(|c| c.as_str() == Some(SELF_ACCEPTANCE_CAVEAT))
    })
}

/// Whether a stored review body is an authority acceptance (ADR 0039).
pub fn is_authority_acceptance(review: &serde_json::Value) -> bool {
    review["caveats"]
        .as_array()
        .is_some_and(|caveats| caveats.iter().any(|c| c.as_str() == Some(AUTHORITY_CAVEAT)))
}

/// How a report opens its sentence about the review that validated or
/// accepted an answer, without the full stop (bn-13gs). `isolation` is the
/// review's `context_isolation`; `author_only` is true when the answer's
/// author recorded that review and no one else has reviewed the answer.
/// A self-review reads "Reviewed only by its author, in the same session
/// (low independence); no one else has checked it"; any other review
/// "Reviewed once: " and how separate it was from the work. `next` quotes
/// the same words as what the report will say.
pub fn review_head(isolation: Option<&str>, author_only: bool) -> String {
    let separation = isolation.map_or_else(
        || "how separate it was from the work is not recorded".to_owned(),
        |word| phrase_or_word(Of::Isolation, word),
    );
    match (author_only, isolation) {
        (true, Some("same_session_self_review")) => "Reviewed only by its author, in the same \
                                                     session (low independence); no one else \
                                                     has checked it"
            .to_owned(),
        (true, _) => format!("Reviewed only by its author: {separation}"),
        (false, _) => format!("Reviewed once: {separation}"),
    }
}

/// How a report opens its sentence about the review that validated or
/// accepted an answer when the answer's author recorded that review after
/// someone else had reviewed the answer (bn-3t9d), without the full stop.
/// `earlier` holds the verdicts of the other reviewers' reviews of earlier
/// versions of the answer, `this_version` those of the version the author
/// reviewed. A self-review reads "Reviewed last by its author, in the same
/// session (low independence), after 2 reviews by someone else (2
/// objected); no one else has checked this version": it never reads as
/// independent, and it names what the others found.
pub fn review_head_after_others(
    isolation: Option<&str>,
    earlier: &[&str],
    this_version: &[&str],
) -> String {
    let mut line = match isolation {
        Some("same_session_self_review") => {
            "Reviewed last by its author, in the same session (low independence)".to_owned()
        }
        _ => format!(
            "Reviewed last by its author: {}",
            isolation.map_or_else(
                || "how separate it was from the work is not recorded".to_owned(),
                |word| phrase_or_word(Of::Isolation, word),
            )
        ),
    };
    if !earlier.is_empty() {
        line.push_str(&format!(
            ", after {}",
            reviews_of(
                earlier,
                "a review by someone else",
                "reviews by someone else"
            )
        ));
    }
    if this_version.is_empty() {
        line.push_str("; no one else has checked this version");
    } else {
        line.push_str(&format!(
            "; {}",
            reviews_of(
                this_version,
                "a review of this version by someone else",
                "reviews of this version by someone else",
            )
        ));
    }
    line
}

/// How a report opens its sentence about the review that validated or
/// accepted an answer when someone other than the answer's author recorded
/// that review (bn-vne1), without the full stop. `earlier` holds the
/// verdicts of the answer's other reviews of earlier versions, by anyone,
/// `this_version` those of the version this review read. With no other
/// review it reads "Reviewed once: " and how separate it was from the work;
/// after others, "Reviewed last: in a separate session that saw the answer,
/// after a review of an earlier version that objected". A same-session
/// review never reads as independent: "Reviewed once by someone other than
/// its author, in the same session (low independence); no other review has
/// checked it".
pub fn review_head_by_other(
    isolation: Option<&str>,
    earlier: &[&str],
    this_version: &[&str],
) -> String {
    let alone = earlier.is_empty() && this_version.is_empty();
    let count = if alone {
        "Reviewed once"
    } else {
        "Reviewed last"
    };
    let same_session = isolation == Some("same_session_self_review");
    let mut line = if same_session {
        format!("{count} by someone other than its author, in the same session (low independence)")
    } else {
        format!(
            "{count}: {}",
            isolation.map_or_else(
                || "how separate it was from the work is not recorded".to_owned(),
                |word| phrase_or_word(Of::Isolation, word),
            )
        )
    };
    let mut after = Vec::new();
    if !earlier.is_empty() {
        after.push(reviews_of(
            earlier,
            "a review of an earlier version",
            "reviews of earlier versions",
        ));
    }
    if !this_version.is_empty() {
        after.push(reviews_of(
            this_version,
            "another review of this version",
            "other reviews of this version",
        ));
    }
    if !after.is_empty() {
        line.push_str(&format!(", after {}", after.join(" and ")));
    }
    if same_session {
        line.push_str(match (alone, this_version.is_empty()) {
            (true, _) => "; no other review has checked it",
            (false, true) => "; no other review has checked this version",
            (false, false) => "",
        });
    }
    line
}

/// "a review by someone else that objected", or "2 reviews by someone else
/// (1 objected, 1 inconclusive)": the reviews of `verdicts`, named `one`
/// for a single review and `many` after the count.
fn reviews_of(verdicts: &[&str], one: &str, many: &str) -> String {
    let past = |verdict: &str| match verdict {
        "objects" => "objected".to_owned(),
        "supports" => "supported it".to_owned(),
        "inconclusive" => "was inconclusive".to_owned(),
        other => phrase_or_word(Of::Verdict, other),
    };
    if let [only] = verdicts {
        return format!("{one} that {}", past(only));
    }
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for verdict in verdicts {
        match counts.iter_mut().find(|(seen, _)| seen == verdict) {
            Some((_, count)) => *count += 1,
            None => counts.push((verdict, 1)),
        }
    }
    let parts: Vec<String> = counts
        .iter()
        .map(|(verdict, count)| {
            let word = match *verdict {
                "inconclusive" => "inconclusive".to_owned(),
                other => past(other),
            };
            format!("{count} {word}")
        })
        .collect();
    format!("{} {many} ({})", verdicts.len(), parts.join(", "))
}

/// [`phrase`] in running text: its first letter in lower case and no full
/// stop ("still open").
pub fn running(of: Of, word: &str) -> Option<String> {
    let phrase = phrase(of, word)?.trim_end_matches('.');
    let mut chars = phrase.chars();
    Some(
        chars
            .next()
            .map(|first| first.to_lowercase().chain(chars).collect())
            .unwrap_or_default(),
    )
}

/// The label of a status word, as the web viewer shows it.
pub fn label(word: &str) -> Option<&'static str> {
    status_label(word)
}

/// What a record of kind `prefix` is called in a report's body, where it is
/// named by this word and an ordinal ("Answer 2"), never by its ID; the
/// appendix pairs each label with the ID (ADR 0028). A conclusion is an
/// answer and a decision a choice, as the report calls them.
pub fn body_name(prefix: &str) -> Option<&'static str> {
    Some(match prefix {
        "concl" => "Answer",
        "dec" => "Choice",
        "obs" => "Observation",
        "art" => "File",
        "run" => "Run",
        _ => return kind_name(prefix),
    })
}

#[cfg(test)]
mod report_tests {
    use super::*;

    /// bn-3t9d: an author's review after someone else's never reads as
    /// independent, and says what the others found.
    #[test]
    fn a_review_by_the_author_after_others_names_them() {
        let self_review = Some("same_session_self_review");
        assert_eq!(
            review_head_after_others(self_review, &["objects", "objects"], &[]),
            "Reviewed last by its author, in the same session (low independence), after 2 reviews by someone else (2 objected); no one else has checked this version"
        );
        assert_eq!(
            review_head_after_others(self_review, &["inconclusive"], &[]),
            "Reviewed last by its author, in the same session (low independence), after a review by someone else that was inconclusive; no one else has checked this version"
        );
        assert_eq!(
            review_head_after_others(
                self_review,
                &["objects", "inconclusive", "objects"],
                &["objects"]
            ),
            "Reviewed last by its author, in the same session (low independence), after 3 reviews by someone else (2 objected, 1 inconclusive); a review of this version by someone else that objected"
        );
        let other = review_head_after_others(Some("fresh_context_unblinded"), &["objects"], &[]);
        assert!(
            other.starts_with("Reviewed last by its author: in a separate session"),
            "{other}"
        );
        for line in [
            review_head_after_others(self_review, &["objects"], &[]),
            review_head_after_others(self_review, &[], &["supports"]),
        ] {
            assert!(!line.contains("Reviewed once"), "{line}");
            assert!(line.contains("low independence"), "{line}");
        }
    }

    /// bn-vne1: a review by someone other than the author names the
    /// answer's other reviews, and a same-session one never reads as
    /// independent or as the author's.
    #[test]
    fn a_review_by_someone_else_names_the_other_reviews() {
        let unblinded = Some("fresh_context_unblinded");
        let self_review = Some("same_session_self_review");
        assert_eq!(
            review_head_by_other(unblinded, &[], &[]),
            review_head(unblinded, false)
        );
        assert_eq!(
            review_head_by_other(unblinded, &["objects", "objects"], &[]),
            "Reviewed last: in a separate session that saw the answer, after 2 reviews of earlier versions (2 objected)"
        );
        assert_eq!(
            review_head_by_other(unblinded, &["objects"], &["inconclusive"]),
            "Reviewed last: in a separate session that saw the answer, after a review of an earlier version that objected and another review of this version that was inconclusive"
        );
        assert_eq!(
            review_head_by_other(self_review, &[], &[]),
            "Reviewed once by someone other than its author, in the same session (low independence); no other review has checked it"
        );
        assert_eq!(
            review_head_by_other(self_review, &["objects"], &[]),
            "Reviewed last by someone other than its author, in the same session (low independence), after a review of an earlier version that objected; no other review has checked this version"
        );
        for line in [
            review_head_by_other(unblinded, &["objects"], &[]),
            review_head_by_other(self_review, &[], &[]),
            review_head_by_other(self_review, &[], &["objects"]),
        ] {
            assert!(!line.contains("Reviewed once:"), "{line}");
            assert!(!line.contains("by its author"), "{line}");
        }
    }

    #[test]
    fn report_phrases_follow_adr_0028_and_reuse_the_view_labels() {
        assert_eq!(
            phrase(Of::Conclusion, "validated"),
            Some("Validated: a review accepted it on the recorded evidence.")
        );
        assert_eq!(phrase(Of::Hypothesis, "proposed"), Some("Still open."));
        assert_eq!(
            running(Of::Hypothesis, "rejected_within_scope").as_deref(),
            Some("ruled out within this scope")
        );
        assert_eq!(
            phrase(Of::Decision, "proposed"),
            Some("Proposed, not accepted.")
        );
        assert_eq!(phrase(Of::Hypothesis, "validated"), None);
        assert_eq!(phrase_or_word(Of::Case, "new_state"), "new state");
        assert_eq!(body_name("concl"), Some("Answer"));
        assert_eq!(body_name("hyp"), Some("Explanation"));
        assert_eq!(body_name("run"), Some("Run"));
        assert_eq!(body_name("inq"), Some("Plan"));
        // One row per (field, word).
        for (index, row) in PHRASES.iter().enumerate() {
            assert!(
                !PHRASES[..index]
                    .iter()
                    .any(|other| other.0 == row.0 && other.1 == row.1),
                "{row:?} twice"
            );
        }
    }
}
