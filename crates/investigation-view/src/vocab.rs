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
        "An explanation still in play: not yet ruled in or out.",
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
        "concl" => &["The deciding test", "What is against it", "Caveats"],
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
            "The exact text it cites",
            "Came from the test",
            "It contradicts",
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
