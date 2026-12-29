//! Single source of operation discovery, schemas, examples and dispatch.

use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, schema_for};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    case::{CaseCreate, QuestionCreate},
    command::{Command, input_failure},
    identity::Kind,
    input,
    state::OperationContext,
    wire::{ErrorCode, Failure, Receipt},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Active,
    Deferred,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct OperationInfo {
    pub name: &'static str,
    pub stage: &'static str,
    pub summary: &'static str,
    pub when_to_use: &'static str,
    pub lifecycle: &'static str,
    pub effects: &'static str,
    pub returns: &'static str,
    pub revision_rule: &'static str,
    pub idempotency: &'static str,
    pub repair: &'static str,
    pub related: &'static [&'static str],
}

/// Catalog-owned flag shortcut metadata. Field paths refer to the target
/// operation's payload schema; the CLI builds its clap arguments from these
/// mappings so shortcut flags are not duplicated in a second command schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutTarget {
    Operation(&'static str),
    Ingest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutArgument {
    pub id: &'static str,
    pub long: Option<&'static str>,
    pub positional: bool,
    pub value_name: &'static str,
    pub help: &'static str,
    /// Payload property paths affected by this argument. For ingest shortcuts
    /// paths refer to the manifest shape.
    pub payload_paths: &'static [&'static str],
    pub required: bool,
    /// A repeatable flag that fills a list (`--evidence A --evidence B`).
    pub multiple: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutDescriptor {
    pub path: &'static [&'static str],
    pub target: ShortcutTarget,
    pub summary: &'static str,
    pub arguments: &'static [ShortcutArgument],
}

/// A positional argument.
const fn pos(
    id: &'static str,
    value_name: &'static str,
    help: &'static str,
    payload_paths: &'static [&'static str],
    required: bool,
) -> ShortcutArgument {
    ShortcutArgument {
        id,
        long: None,
        positional: true,
        value_name,
        help,
        payload_paths,
        required,
        multiple: false,
    }
}

/// A `--long VALUE` flag; `multiple` makes it repeatable.
const fn flag(
    id: &'static str,
    long: &'static str,
    value_name: &'static str,
    help: &'static str,
    payload_paths: &'static [&'static str],
    required: bool,
    multiple: bool,
) -> ShortcutArgument {
    ShortcutArgument {
        id,
        long: Some(long),
        positional: false,
        value_name,
        help,
        payload_paths,
        required,
        multiple,
    }
}

const QUESTION_HELP: &str = "Question ID; default: the case's only open question.";

const CASE_NEW_ARGS: &[ShortcutArgument] = &[
    pos(
        "title",
        "TITLE",
        "Short bounded case title.",
        &["title"],
        true,
    ),
    flag(
        "mode",
        "mode",
        "MODE",
        "Case mode; defaults to explore.",
        &["mode"],
        false,
        false,
    ),
];
const CASE_CLOSE_ARGS: &[ShortcutArgument] = &[
    flag(
        "outcome",
        "outcome",
        "OUTCOME",
        "How the case ends.",
        &["outcome"],
        true,
        false,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why the case closes with this outcome.",
        &["reason"],
        true,
        false,
    ),
    flag(
        "reopen_condition",
        "reopen-condition",
        "TEXT",
        "The observable sign that should reopen the case.",
        &["reopen_condition"],
        false,
        false,
    ),
    flag(
        "retrospective",
        "retrospective-ref",
        "RETRO_ID",
        "The recorded retrospective account (ID, prefix or batch @item); see review \
         retrospective --draft.",
        &["retrospective_ref"],
        false,
        false,
    ),
    flag(
        "retrospective_waived",
        "retrospective-waived",
        "TEXT",
        "Why a minor case needs no retrospective; instead of --retrospective-ref.",
        &["retrospective_waived"],
        false,
        false,
    ),
    flag(
        "answer",
        "answer",
        "TEXT",
        "With --outcome answered: resolve the case's only open question with this answer in \
         the same transaction, citing the case's validated conclusions and accepted decisions.",
        &[],
        false,
        false,
    ),
    flag(
        "unresolved",
        "unresolved",
        "QUESTION_ID",
        "An open question left unresolved (repeatable).",
        &["unresolved_questions"],
        false,
        true,
    ),
];
const CASE_REASON_ARGS: &[ShortcutArgument] = &[flag(
    "reason",
    "reason",
    "TEXT",
    "Why, in one sentence.",
    &["reason"],
    true,
    false,
)];
const SOURCE_ADD_ARGS: &[ShortcutArgument] = &[
    ShortcutArgument {
        multiple: true,
        ..pos(
            "path",
            "PATH",
            "Local file to retain; several paths add one Source each, in one transaction.",
            &["paths"],
            true,
        )
    },
    flag(
        "title",
        "title",
        "TITLE",
        "Source title; defaults to the file name. With several paths, each Source is titled \
         TITLE / FILE.",
        &["source.title"],
        false,
        false,
    ),
    flag(
        "producer",
        "producer",
        "TEXT",
        "Source producer attribution.",
        &["source.producer"],
        false,
        false,
    ),
    flag(
        "publisher",
        "publisher",
        "TEXT",
        "Source publisher attribution.",
        &["source.publisher"],
        false,
        false,
    ),
    flag(
        "identity",
        "identity",
        "TEXT",
        "Source identity as supplied by the investigator.",
        &["source.identity"],
        false,
        false,
    ),
    flag(
        "source_format",
        "source-format",
        "TEXT",
        "Declared source format.",
        &["source.format"],
        false,
        false,
    ),
    flag(
        "context",
        "context",
        "TEXT",
        "Acquisition context.",
        &["source.context"],
        false,
        false,
    ),
];
const SOURCE_WITHDRAW_ARGS: &[ShortcutArgument] = &[
    pos(
        "source",
        "SOURCE_ID",
        "Source to withdraw from evidentiary use; its history stays.",
        &["source_ref"],
        true,
    ),
    flag(
        "category",
        "category",
        "CATEGORY",
        "Why the source is withdrawn.",
        &["reason"],
        true,
        false,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "The withdrawal in your words.",
        &["rationale"],
        true,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A Source, Artifact or Observation that grounds the withdrawal (repeatable).",
        &["evidence_refs"],
        false,
        true,
    ),
];
const OBSERVE_ARGS: &[ShortcutArgument] = &[
    pos(
        "text",
        "TEXT",
        "Observation statement and default exact quote; text remains attributed data.",
        &["value.statement"],
        true,
    ),
    flag(
        "source",
        "source",
        "SOURCE_OR_ARTIFACT_ID",
        "Source ID or Artifact ID; a Source must resolve to one decoded UTF-8 derivative. One source per observation; for a second source, add a second observation.",
        &["basis.artifact_ref", "basis.selector"],
        true,
        false,
    ),
    flag(
        "lines",
        "lines",
        "N|N-M",
        "The source line or lines the observation rests on (as source read numbers them); the CLI records them as the exact quote, so you need not copy it. Repeat it to cite several ranges of the same source, in order, each with its own quote; ranges may not overlap.",
        &["basis.text_quote", "basis.selector", "basis.more_quotes"],
        false,
        true,
    ),
    flag(
        "quote",
        "quote",
        "TEXT",
        "Exact text to quote when it is a span inside a line; with --lines it must lie within those lines. With several --lines, give it once within one range, or once per --lines in the same order.",
        &["basis.text_quote", "basis.selector", "basis.more_quotes"],
        false,
        true,
    ),
    flag(
        "value",
        "value",
        "DECIMAL",
        "Record the reading as a measurement: the number as written in the source (27.4, not 27.4 us). Needs --unit. A measurement quotes no text, so cite its line with --lines N (once) and judge it with --validity valid when the line holds; there is no quoted default for it. A hard criterion with a measured threshold is compared against it with option compare --measured-by.",
        &[],
        false,
        false,
    ),
    flag(
        "unit",
        "unit",
        "UNIT",
        "The measurement's unit, spelled exactly as the criterion declares it (us, ms, %). Needs --value.",
        &[],
        false,
        false,
    ),
    flag(
        "caveat",
        "caveat",
        "TEXT",
        "A limitation of the reading (repeatable), recorded in its limitations.",
        &[],
        false,
        true,
    ),
    flag(
        "revises",
        "revises",
        "OBS_ID",
        "An earlier observation of this case whose claim this passage of its source revises: withdraws, corrects or rescopes (repeatable). The later passage must quote a source; needs --revision-note. The earlier observation is not changed; show lists the link from both sides, and a write that cites the earlier one warns that this one revises it.",
        &["revises"],
        false,
        true,
    ),
    flag(
        "revision_note",
        "revision-note",
        "TEXT",
        "What the later passage changes about the earlier claim (required with --revises; one note covers every --revises of this write).",
        &["revises"],
        false,
        false,
    ),
    flag(
        "validity",
        "validity",
        "VALIDITY",
        "Your judgement that the reading holds. Default: valid when --lines or --quote quotes the source exactly, otherwise unknown. Say unknown, invalid or partial when the reading may not hold; an unknown or invalid observation cannot support or contradict.",
        &["validity"],
        false,
        false,
    ),
];
const OBSERVATION_CORRECT_ARGS: &[ShortcutArgument] = &[
    pos(
        "observation",
        "OBS_ID",
        "Observation to correct; its prior revision is kept.",
        &["observation_ref"],
        true,
    ),
    pos(
        "text",
        "TEXT",
        "The corrected statement; default: the current statement.",
        &["value.statement"],
        false,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why the observation is corrected.",
        &["revision_reason"],
        true,
        false,
    ),
    flag(
        "source",
        "source",
        "SOURCE_OR_ARTIFACT_ID",
        "Quote a different source; default: the source of the current revision.",
        &["basis.artifact_ref", "basis.selector"],
        false,
        false,
    ),
    flag(
        "lines",
        "lines",
        "N|N-M",
        "The source lines the corrected observation rests on, read as its exact quote; repeat it to cite several ranges of the source, in order. Default: the current passages.",
        &["basis.text_quote", "basis.selector", "basis.more_quotes"],
        false,
        true,
    ),
    flag(
        "quote",
        "quote",
        "TEXT",
        "The corrected exact quote; default: the statement when --source is given, else the current quote. With --lines it must lie within one range, or be given once per --lines in the same order.",
        &["basis.text_quote", "basis.selector", "basis.more_quotes"],
        false,
        true,
    ),
    flag(
        "validity",
        "validity",
        "VALIDITY",
        "Your judgement that the reading holds; default: the current validity. An unknown or invalid observation cannot support or contradict: cite it as inconclusive or non_diagnostic, or record valid once you have checked it.",
        &["validity"],
        false,
        false,
    ),
    flag(
        "revises",
        "revises",
        "OBS_ID",
        "An earlier observation of this case whose claim this passage of its source revises: withdraws, corrects or rescopes (repeatable). The corrected passage must quote a source; needs --revision-note. Default: the links of the current revision. The earlier observation is not changed; show lists the link from both sides, and a write that cites the earlier one warns that this one revises it.",
        &["revises"],
        false,
        true,
    ),
    flag(
        "revision_note",
        "revision-note",
        "TEXT",
        "What the later passage changes about the earlier claim (required with --revises; one note covers every --revises of this write).",
        &["revises"],
        false,
        false,
    ),
];
const MEASUREMENT_ASSESS_ARGS: &[ShortcutArgument] = &[
    pos(
        "observation",
        "OBS_ID",
        "The observation whose reading you judge; its current revision is judged.",
        &["observation_ref"],
        true,
    ),
    flag(
        "validity",
        "validity",
        "VALIDITY",
        "Your judgement of the reading: whether the instrument, setup and controls support interpreting it. valid and partial need --check.",
        &["validity"],
        true,
        false,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why the reading is judged so.",
        &["rationale"],
        true,
        false,
    ),
    flag(
        "check",
        "check",
        "TEXT",
        "How you checked it: the instrument check, control or equivalent the judgement relies on; needed for valid or partial.",
        &["verification"],
        false,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A record the check rests on (repeatable); needs --check.",
        &["verification"],
        false,
        true,
    ),
    flag(
        "channel",
        "channel",
        "NAME",
        "Judge one named channel or series of the observation; default: the whole observation.",
        &["channel"],
        false,
        false,
    ),
    flag(
        "caveat",
        "caveat",
        "TEXT",
        "A limit of the judgement (repeatable).",
        &["limits"],
        false,
        true,
    ),
];
const OBSERVATION_RETRACT_ARGS: &[ShortcutArgument] = &[
    pos(
        "observation",
        "OBS_ID",
        "Observation to retract; its history stays.",
        &["observation_ref"],
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why the observation leaves evidentiary use.",
        &["revision_reason"],
        true,
        false,
    ),
];
const NOTE_ARGS: &[ShortcutArgument] = &[
    pos(
        "text",
        "TEXT",
        "Narrative note; it has no evidentiary standing.",
        &["content.text"],
        true,
    ),
    flag(
        "on",
        "on",
        "RECORD_ID",
        "Subject record ID or unique prefix; without --on the note is on the selected case (the only case, or --case).",
        &["subject_refs"],
        false,
        false,
    ),
];
const HYPOTHESIS_ADD_ARGS: &[ShortcutArgument] = &[
    pos(
        "statement",
        "STATEMENT",
        "The candidate explanation.",
        &["statement"],
        true,
    ),
    flag(
        "question",
        "question",
        "QUESTION_ID",
        QUESTION_HELP,
        &["question_ref"],
        false,
        false,
    ),
    flag(
        "falsifier",
        "falsifier",
        "TEXT",
        "An observation that would refute it (repeatable).",
        &["possible_falsifiers"],
        false,
        true,
    ),
    flag(
        "rival",
        "rival",
        "HYP_ID",
        "A rival hypothesis (repeatable).",
        &["rival_refs"],
        false,
        true,
    ),
    flag(
        "assumption",
        "assumption",
        "ID",
        "An assumption it rests on (repeatable).",
        &["assumption_refs"],
        false,
        true,
    ),
    flag(
        "applicability",
        "applicability",
        "TEXT",
        "Where it applies.",
        &["applicability"],
        false,
        false,
    ),
    flag(
        "caveat",
        "caveat",
        "TEXT",
        "A caveat on where it holds (repeatable), added to its applicability.",
        &[],
        false,
        true,
    ),
];
const HYPOTHESIS_AMEND_ARGS: &[ShortcutArgument] = &[
    pos(
        "hypothesis",
        "HYP_ID",
        "Hypothesis to revise; unchanged fields are kept.",
        &["hypothesis_ref"],
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why it is revised.",
        &["rationale"],
        true,
        false,
    ),
    flag(
        "statement",
        "statement",
        "TEXT",
        "The new statement.",
        &["replacement.statement"],
        false,
        false,
    ),
    flag(
        "falsifier",
        "falsifier",
        "TEXT",
        "Replace the falsifiers (repeatable).",
        &["replacement.possible_falsifiers"],
        false,
        true,
    ),
    flag(
        "rival",
        "rival",
        "HYP_ID",
        "Replace the rivals (repeatable).",
        &["replacement.rival_refs"],
        false,
        true,
    ),
    flag(
        "applicability",
        "applicability",
        "TEXT",
        "The new applicability.",
        &["replacement.applicability"],
        false,
        false,
    ),
    flag(
        "caveat",
        "caveat",
        "TEXT",
        "A caveat on where it holds (repeatable), added to its applicability.",
        &[],
        false,
        true,
    ),
];
const HYPOTHESIS_DISPOSE_ARGS: &[ShortcutArgument] = &[
    pos(
        "hypothesis",
        "HYP_ID",
        "Hypothesis whose lifecycle changes.",
        &["hypothesis_ref"],
        true,
    ),
    flag(
        "lifecycle",
        "lifecycle",
        "LIFECYCLE",
        "The new lifecycle state. A rejected_within_scope or retired hypothesis can only be reopened, to active.",
        &["lifecycle"],
        true,
        false,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why.",
        &["rationale"],
        true,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A record that grounds the change, such as an observation or an assessment (repeatable). A reopening cites what withdrew the basis, such as the retracted assessment.",
        &["evidence_refs"],
        false,
        true,
    ),
];
const OPTION_ADD_ARGS: &[ShortcutArgument] = &[
    pos(
        "description",
        "DESCRIPTION",
        "The candidate choice.",
        &["description"],
        true,
    ),
    flag(
        "question",
        "question",
        "QUESTION_ID",
        QUESTION_HELP,
        &["question_ref"],
        false,
        false,
    ),
    flag(
        "tradeoff",
        "tradeoff",
        "TEXT",
        "A tradeoff note (repeatable).",
        &["tradeoff_notes"],
        false,
        true,
    ),
    flag(
        "dependency",
        "dependency",
        "TEXT",
        "Something the option depends on (repeatable).",
        &["dependencies"],
        false,
        true,
    ),
    flag(
        "feasibility",
        "feasibility",
        "TEXT",
        "How feasible it is.",
        &["feasibility"],
        false,
        false,
    ),
    flag(
        "context",
        "context",
        "TEXT",
        "Context for the option.",
        &["context"],
        false,
        false,
    ),
];
const OPTION_AMEND_ARGS: &[ShortcutArgument] = &[
    pos(
        "option",
        "OPT_ID",
        "Option to revise; unchanged fields are kept.",
        &["option_ref"],
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why it is revised.",
        &["reason"],
        true,
        false,
    ),
    flag(
        "description",
        "description",
        "TEXT",
        "The new description.",
        &["description"],
        false,
        false,
    ),
    flag(
        "tradeoff",
        "tradeoff",
        "TEXT",
        "Replace the tradeoff notes (repeatable).",
        &["tradeoff_notes"],
        false,
        true,
    ),
    flag(
        "dependency",
        "dependency",
        "TEXT",
        "Replace the dependencies (repeatable).",
        &["dependencies"],
        false,
        true,
    ),
];
const OPTION_DISPOSE_ARGS: &[ShortcutArgument] = &[
    pos(
        "option",
        "OPT_ID",
        "Option whose lifecycle changes.",
        &["option_ref"],
        true,
    ),
    flag(
        "lifecycle",
        "lifecycle",
        "LIFECYCLE",
        "The new lifecycle state.",
        &["lifecycle"],
        true,
        false,
    ),
    flag("reason", "reason", "TEXT", "Why.", &["reason"], true, false),
    flag(
        "criterion",
        "criterion",
        "CRIT_ID",
        "The criterion behind a ruling-out.",
        &["criterion_ref"],
        false,
        false,
    ),
];
const OPTION_CRITERION_ARGS: &[ShortcutArgument] = &[
    pos(
        "name",
        "NAME",
        "The criterion's short name.",
        &["name"],
        true,
    ),
    flag(
        "kind",
        "kind",
        "KIND",
        "hard: an option must meet it; soft: a preference.",
        &["kind"],
        true,
        false,
    ),
    flag(
        "direction",
        "direction",
        "DIRECTION",
        "Which values are better; default unordered.",
        &["preferred_direction"],
        false,
        false,
    ),
    flag(
        "scale",
        "scale",
        "TEXT",
        "What is measured, in words; default the criterion's name.",
        &["scale.description"],
        false,
        false,
    ),
    flag(
        "unit",
        "unit",
        "UNIT",
        "The unit of the scale.",
        &["scale.unit"],
        false,
        false,
    ),
    flag(
        "threshold",
        "threshold",
        "TEXT|JSON",
        "What an option must meet, in words (a qualitative threshold). A measured threshold is \
         --at-most N --unit U instead. A hard criterion needs one or the other.",
        &["threshold"],
        false,
        false,
    ),
    flag(
        "at-most",
        "at-most",
        "N",
        "The measured threshold: a reading must be at most N, a plain decimal. Needs --unit; not with --threshold or another operator.",
        &["threshold"],
        false,
        false,
    ),
    flag(
        "at-least",
        "at-least",
        "N",
        "The measured threshold: a reading must be at least N, a plain decimal. Needs --unit; not with --threshold or another operator.",
        &["threshold"],
        false,
        false,
    ),
    flag(
        "less-than",
        "less-than",
        "N",
        "The measured threshold: a reading must be less than N, a plain decimal. Needs --unit; not with --threshold or another operator.",
        &["threshold"],
        false,
        false,
    ),
    flag(
        "greater-than",
        "greater-than",
        "N",
        "The measured threshold: a reading must be greater than N, a plain decimal. Needs --unit; not with --threshold or another operator.",
        &["threshold"],
        false,
        false,
    ),
    flag(
        "equal",
        "equal",
        "N",
        "The measured threshold: a reading must be equal to N, a plain decimal. Needs --unit; not with --threshold or another operator.",
        &["threshold"],
        false,
        false,
    ),
    flag(
        "question",
        "question",
        "QUESTION_ID",
        QUESTION_HELP,
        &["scope"],
        false,
        false,
    ),
];
const OPTION_COMPARE_ARGS: &[ShortcutArgument] = &[
    pos(
        "option",
        "OPT_ID",
        "Option to compare.",
        &["option_ref"],
        true,
    ),
    flag(
        "criterion",
        "criterion",
        "CRIT_ID",
        "Criterion to compare it against.",
        &["criterion_ref"],
        true,
        false,
    ),
    flag(
        "outcome",
        "outcome",
        "OUTCOME",
        "How the option fares. Required, except with --measured-by against a hard criterion with a measured threshold, where the number decides it (meets or fails).",
        &["outcome"],
        false,
        false,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why.",
        &["rationale"],
        true,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A record the comparison rests on (repeatable).",
        &["evidence_refs"],
        false,
        true,
    ),
    flag(
        "measured_by",
        "measured-by",
        "OBS_ID",
        "A measurement observation (observation add --value N --unit U) whose number and unit are the comparison's measured value; it is cited as evidence. Its unit must be the criterion's unit.",
        &[],
        false,
        false,
    ),
    flag(
        "method",
        "method",
        "TEXT",
        "How it was compared; default inspection.",
        &["method"],
        false,
        false,
    ),
    flag(
        "uncertainty",
        "uncertainty",
        "TEXT",
        "What is uncertain; default not stated.",
        &["uncertainty"],
        false,
        false,
    ),
];
const COMPARISON_REVISE_ARGS: &[ShortcutArgument] = &[
    pos(
        "comparison",
        "CMP_ID",
        "Comparison to revise; its option and criterion stay, and unchanged fields are kept.",
        &[
            "comparison_ref",
            "replacement.option_ref",
            "replacement.criterion_ref",
        ],
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why it is revised.",
        &["reason"],
        true,
        false,
    ),
    flag(
        "outcome",
        "outcome",
        "OUTCOME",
        "How the option now fares.",
        &["replacement.outcome"],
        false,
        false,
    ),
    flag(
        "rationale",
        "rationale",
        "TEXT",
        "The new reasoning for the outcome; a qualitative basis restates it.",
        &["replacement.rationale"],
        false,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A record the comparison rests on (repeatable); replaces the recorded list.",
        &["replacement.evidence_refs"],
        false,
        true,
    ),
    flag(
        "method",
        "method",
        "TEXT",
        "How it was compared.",
        &["replacement.method"],
        false,
        false,
    ),
    flag(
        "uncertainty",
        "uncertainty",
        "TEXT",
        "What is uncertain.",
        &["replacement.uncertainty"],
        false,
        false,
    ),
];
const ASSESSMENT_ADD_ARGS: &[ShortcutArgument] = &[
    pos(
        "subject",
        "SUBJECT_ID",
        "The record weighed: a hypothesis, conclusion or other claim.",
        &["subject_ref"],
        true,
    ),
    flag(
        "relation",
        "relation",
        "RELATION",
        "How the evidence bears on the subject: contradicts is evidence against it, non_diagnostic bears on neither side, inconclusive cannot tell.",
        &["relation"],
        true,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "Evidence weighed, usually an observation (repeatable).",
        &["evidence_refs"],
        true,
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why the evidence bears on it so.",
        &["rationale"],
        true,
        false,
    ),
    flag(
        "caveat",
        "caveat",
        "TEXT",
        "A caveat on the judgement (repeatable), added to the reason.",
        &[],
        false,
        true,
    ),
    flag(
        "rival_expectation",
        "rival-expectation",
        "HYP:EXPECTATION:REASON",
        "How expected the evidence is under a live rival of the subject (repeatable, one per rival): \
         EXPECTATION is more_expected, equally_expected, less_expected or not_assessed. HYP may be \
         an @item of the batch.",
        &["rival_expectations"],
        false,
        true,
    ),
    // bn-qjv7: the parts of the `absence` block, which keeps its own JSON
    // flag, so these name no payload path.
    flag(
        "looked_for",
        "looked-for",
        "TEXT",
        "When nothing was found: what a hit would have looked like. --evidence then names the attempts. \
         Needs --not-covered, and --control or --no-control.",
        &[],
        false,
        false,
    ),
    flag(
        "control",
        "control",
        "OBS_ID",
        "When nothing was found: an observation where the same test did show what was looked for, so it could succeed (repeatable). Not one of the attempts.",
        &[],
        false,
        true,
    ),
    flag(
        "no_control",
        "no-control",
        "TEXT",
        "When nothing was found and no control was possible: why.",
        &[],
        false,
        false,
    ),
    flag(
        "not_covered",
        "not-covered",
        "TEXT",
        "When nothing was found: what was not tried, or what the test could have missed.",
        &[],
        false,
        false,
    ),
];
const REVIEW_SUBMIT_ARGS: &[ShortcutArgument] = &[
    pos(
        "subject",
        "SUBJECT_ID",
        "The Conclusion or Decision reviewed. Its current revision, basis_digest and read set \
         are filled in for you; show SUBJECT_ID --depth full lists that read set as \
         review_basis.read_set.",
        &["subject_ref", "basis_digest", "read_set"],
        true,
    ),
    flag(
        "verdict",
        "verdict",
        "VERDICT",
        "The review's finding. A supporting review must answer every open objection on the \
         subject (--answers), and resolves each one it answers.",
        &["verdict"],
        true,
        false,
    ),
    flag(
        "method",
        "method",
        "TEXT",
        "How the subject was reviewed.",
        &["method"],
        true,
        false,
    ),
    flag(
        "isolation",
        "isolation",
        "ISOLATION",
        "How separate the reviewer was from the work.",
        &["context_isolation"],
        true,
        false,
    ),
    flag(
        "caveat",
        "caveat",
        "TEXT",
        "A limit of the review (repeatable).",
        &["caveats"],
        false,
        true,
    ),
    flag(
        "examined",
        "examined",
        "ID",
        "A record examined beyond the subject's basis (repeatable); added to the read set: an \
         observation, assessment, artifact, source, run, comparison or conclusion, or a \
         hypothesis or option weighed against the subject.",
        &["materials_examined"],
        false,
        true,
    ),
    flag(
        "supersedes",
        "supersedes",
        "REV_ID",
        "An earlier review of this subject by the same reviewer that this review replaces \
         (repeatable). It stays in the case and reads superseded by this review; it raises no \
         stale-read gap. A review that --answers an objection raised in the reviewer's earlier \
         review supersedes that review without this flag.",
        &["supersedes"],
        false,
        true,
    ),
    flag(
        "answers",
        "answers",
        "OBJ_ID",
        "An open objection on the subject that the review answers (repeatable); added to the \
         read set. With --verdict supports the objection is resolved, with this review as its \
         basis.",
        &["objection_refs"],
        false,
        true,
    ),
    flag(
        "obtainable",
        "obtainable",
        "OBJ_ID=yes|no",
        "With --verdict objects, required once for each open objection you raised on the \
         subject since your last review of it: whether the evidence that would settle it can be \
         obtained in this case (repeatable; yes or no alone when there is one). yes keeps it an \
         objection; no records its statement as a caveat of this review and withdraws it.",
        &["caveats"],
        false,
        true,
    ),
    flag(
        "resolution",
        "resolution",
        "TEXT",
        "How a supporting review answers the objections it --answers; recorded as their \
         resolution reason. Default: \"Answered by a supporting review: \" and the method.",
        &["objection_resolution"],
        false,
        false,
    ),
    flag(
        "saw_conclusion",
        "saw-conclusion",
        "yes|no|unknown",
        "Whether the reviewer saw the original conclusion; default unknown.",
        &["context.saw_original_conclusion"],
        false,
        false,
    ),
    flag(
        "new_evidence",
        "new-evidence",
        "yes|no|unknown",
        "Whether the reviewer gathered new evidence; default unknown.",
        &["context.gathered_new_evidence"],
        false,
        false,
    ),
    flag(
        "work_kind",
        "work-kind",
        "WORK_KIND",
        "self_review, independent_interpretation, rerun, independent_method_validation or \
         unknown: what kind of review this is. Default with --isolation same_session_self_review: \
         self_review; otherwise undeclared.",
        &["context.work_kind"],
        false,
        false,
    ),
    flag(
        "prior_involvement",
        "prior-involvement",
        "TEXT",
        "The reviewer's part in the work reviewed, such as 'authored it' (repeatable); none \
         declares none, unknown declares it unknown. Default with --isolation \
         same_session_self_review: that the same session recorded the subject; otherwise \
         undeclared.",
        &["context.prior_involvement"],
        false,
        true,
    ),
    flag(
        "read_other_reviews",
        "read-other-reviews",
        "yes|no|unknown",
        "Whether the reviewer read another review of the subject first. Default with \
         --isolation same_session_self_review: no when the subject has no other review, else \
         unknown; otherwise undeclared.",
        &["context.read_other_reviews"],
        false,
        false,
    ),
    flag(
        "activity",
        "activity",
        "TEXT",
        "What the reviewer did; default the method.",
        &["context.activity"],
        false,
        false,
    ),
    flag(
        "dependencies",
        "dependencies",
        "DEPENDENCE",
        "shared, partly_shared, independent_on_stated_dimensions or unknown (the default): how \
         much the review shares with the work it checks.",
        &["context.dependencies"],
        false,
        false,
    ),
    flag(
        "dependence_basis",
        "dependence-basis",
        "TEXT",
        "Why the dependencies are as stated.",
        &["context.dependence_basis"],
        false,
        false,
    ),
    flag(
        "shared_dependency",
        "shared-dependency",
        "TEXT",
        "Something the review shares with the work, such as the same data (repeatable).",
        &["shared_dependencies"],
        false,
        true,
    ),
];
const RETROSPECTIVE_RECORD_ARGS: &[ShortcutArgument] = &[
    flag(
        "method",
        "method",
        "NAME",
        "A method the case tried (repeatable).",
        &["methods_attempted"],
        false,
        true,
    ),
    flag(
        "worked",
        "worked",
        "TEXT",
        "A step that worked (repeatable); it cites the record IDs its text names, else the draft's records.",
        &["effective_steps"],
        false,
        true,
    ),
    flag(
        "misled",
        "misled",
        "TEXT",
        "A step that was invalid, wasted or misleading (repeatable); it cites the record IDs its text names, else the draft's records.",
        &["invalid_or_misleading_steps"],
        false,
        true,
    ),
    flag(
        "none_misled",
        "none-misled",
        "WHY",
        "Why no step misled, instead of --misled.",
        &["none_observed_reason"],
        false,
        false,
    ),
    flag(
        "residual",
        "residual",
        "TEXT",
        "Something still unknown (repeatable).",
        &["residual_unknowns"],
        false,
        true,
    ),
    flag(
        "costs",
        "costs",
        "TEXT",
        "What the work cost or what constrained it (repeatable; joined with '; ').",
        &["costs_or_constraints", "case_ref", "snapshot"],
        true,
        true,
    ),
    flag(
        "lesson",
        "lesson",
        "GUIDANCE",
        "A proposed lesson (repeatable); it cites the record IDs its text names, else the draft's records.",
        &["lessons"],
        false,
        true,
    ),
    flag(
        "applies_when",
        "applies-when",
        "TEXT",
        "When the most recent --lesson applies; default: cases like this one.",
        &["lessons"],
        false,
        true,
    ),
    flag(
        "transfer_limits",
        "transfer-limits",
        "TEXT",
        "What limits the most recent --lesson elsewhere; default: drawn from one case.",
        &["lessons"],
        false,
        true,
    ),
    flag(
        "no_lesson_reason",
        "no-lesson-reason",
        "WHY",
        "Why the case offers no reusable lesson, instead of --lesson.",
        &["no_reusable_lesson_reason"],
        false,
        false,
    ),
];
const OBJECTION_RAISE_ARGS: &[ShortcutArgument] = &[
    pos(
        "subject",
        "SUBJECT_ID",
        "The record objected to, at its current revision: usually a Conclusion or Decision.",
        &["subject_ref"],
        true,
    ),
    pos(
        "statement",
        "STATEMENT",
        "The concern, in one sentence.",
        &["statement"],
        true,
    ),
    flag(
        "scope",
        "scope",
        "TEXT",
        "What part of the subject the concern bears on.",
        &["scope"],
        true,
        false,
    ),
    flag(
        "severity",
        "severity",
        "SEVERITY",
        "How much the concern weighs. A supporting review of the subject must answer it.",
        &["severity"],
        true,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A record that grounds the concern (repeatable); without one the evidence is unknown.",
        &["evidence_refs"],
        false,
        true,
    ),
    flag(
        "review",
        "review",
        "REV_ID",
        "The review that raised the concern, if any.",
        &["review_ref"],
        false,
        false,
    ),
    flag(
        "would_settle",
        "would-settle",
        "TEXT",
        "The evidence or check that could still be obtained and would settle the concern. A limit that nothing available can settle is a caveat on the answer, not an objection.",
        &["would_settle"],
        false,
        false,
    ),
];
const OBJECTION_RESOLVE_ARGS: &[ShortcutArgument] = &[
    pos(
        "objection",
        "OBJ_ID",
        "The open objection to resolve; without --review, one you raised.",
        &["objection_ref"],
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "How the objection is answered.",
        &["reason"],
        true,
        false,
    ),
    flag(
        "review",
        "review",
        "REV_ID",
        "A review of the disputed subject that answered it (ID, prefix or batch @item); with \
         one, --evidence is optional. For an objection someone else raised, a supporting \
         review that answers it, recorded by another actor.",
        &["review_ref"],
        false,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A record that answers it (repeatable); needed without --review. Alone, only for an \
         objection you raised.",
        &["evidence_refs"],
        false,
        true,
    ),
];
const OBJECTION_WITHDRAW_ARGS: &[ShortcutArgument] = &[
    pos(
        "objection",
        "OBJ_ID",
        "The open objection to withdraw, one you raised; its history stays.",
        &["objection_ref"],
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why it no longer applies.",
        &["reason"],
        true,
        false,
    ),
];
const ASSESSMENT_SUPERSEDE_ARGS: &[ShortcutArgument] = &[
    pos(
        "assessment",
        "ASSESS_ID",
        "Assessment to replace; it is marked superseded and its history stays.",
        &["assessment_ref"],
        true,
    ),
    flag(
        "relation",
        "relation",
        "RELATION",
        "How the evidence bears on the subject: contradicts is evidence against it, \
         non_diagnostic bears on neither side, inconclusive cannot tell.",
        &["replacement.relation"],
        true,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "Evidence weighed, usually an observation (repeatable).",
        &["replacement.evidence_refs"],
        true,
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why the evidence bears on the subject so.",
        &["replacement.rationale"],
        true,
        false,
    ),
    flag(
        "why",
        "why",
        "TEXT",
        "Why the earlier assessment is replaced; default: the evidence it cited changed.",
        &["rationale"],
        false,
        false,
    ),
    flag(
        "caveat",
        "caveat",
        "TEXT",
        "A caveat on the judgement (repeatable), added to the reason.",
        &[],
        false,
        true,
    ),
    flag(
        "rival_expectation",
        "rival-expectation",
        "HYP:EXPECTATION:REASON",
        "How expected the evidence is under a live rival of the subject (repeatable, one per \
         rival): EXPECTATION is more_expected, equally_expected, less_expected or not_assessed.",
        &["replacement.rival_expectations"],
        false,
        true,
    ),
];
const ASSESSMENT_RETRACT_ARGS: &[ShortcutArgument] = &[
    pos(
        "assessment",
        "ASSESS_ID",
        "Assessment to retract; its history stays.",
        &["assessment_ref"],
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why it is retracted.",
        &["rationale"],
        true,
        false,
    ),
];
const CONCLUSION_ADD_ARGS: &[ShortcutArgument] = &[
    pos(
        "statement",
        "STATEMENT",
        "The bounded claim.",
        &["statement"],
        true,
    ),
    flag(
        "support",
        "support",
        "ID",
        "A record that supports it, usually an observation (repeatable).",
        &["support_refs"],
        true,
        true,
    ),
    flag(
        "scope",
        "scope",
        "TEXT",
        "Where the claim holds.",
        &["scope"],
        true,
        false,
    ),
    flag(
        "significance",
        "significance",
        "TEXT",
        "What follows from it; optional.",
        &["significance"],
        false,
        false,
    ),
    flag(
        "caveat",
        "caveat",
        "TEXT",
        "A caveat (repeatable).",
        &["caveats"],
        false,
        true,
    ),
    flag(
        "limitations",
        "limitations",
        "JSON|TEXT",
        "Caveats as observation add takes its limitations: a JSON array of strings, or one text; added to --caveat.",
        &["caveats"],
        false,
        false,
    ),
    flag(
        "contradiction",
        "contradiction",
        "ID",
        "A record against it: evidence, or a rival it leaves open (repeatable).",
        &["contradiction_refs"],
        false,
        true,
    ),
    flag(
        "confirms",
        "confirms",
        "HYP_ID",
        "The explanation it affirms; its supporting assessments' reasons become the answer's reasoning (repeatable).",
        &["confirmed_refs"],
        false,
        true,
    ),
    flag(
        "rules_out",
        "rules-out",
        "HYP_ID",
        "A rival explanation it rejects; what contradicts that rival is shown as why (repeatable).",
        &["ruled_out_refs"],
        false,
        true,
    ),
    flag(
        "would_change",
        "would-change",
        "TEXT",
        "An observation that would change the answer (repeatable); the falsifiers of --confirms hypotheses are added when read.",
        &["would_change"],
        false,
        true,
    ),
    flag(
        "keeps_open",
        "keeps-open",
        "HYP_ID",
        "A rival explanation it keeps open on purpose; give why with --open-reason after it (repeatable).",
        &["kept_open"],
        false,
        true,
    ),
    flag(
        "open_reason",
        "open-reason",
        "TEXT",
        "Why the --keeps-open rival before it stays open.",
        &["kept_open"],
        false,
        true,
    ),
    flag(
        "claim_form",
        "claim-form",
        "FORM",
        "absence when the claim is that nothing was found: --support then names an assessment made with --looked-for. \
         equivalence when it is that two things do not differ in practice.",
        &["claim_form"],
        false,
        false,
    ),
];
/// `conclusion amend` (bn-fvt3): a conclusion could be revised only through
/// a `record` envelope. Unchanged fields are kept from the current revision.
const CONCLUSION_AMEND_ARGS: &[ShortcutArgument] = &[
    pos(
        "conclusion",
        "CONCL_ID",
        "Conclusion to revise; unchanged fields are kept.",
        &["conclusion_ref"],
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why it is revised.",
        &["reason"],
        true,
        false,
    ),
    flag(
        "statement",
        "statement",
        "TEXT",
        "The new claim.",
        &["replacement.statement"],
        false,
        false,
    ),
    flag(
        "support",
        "support",
        "ID",
        "REPLACES the whole supporting list (repeatable; restate every ID). To change one item use --add-support and --remove-support.",
        &["replacement.support_refs"],
        false,
        true,
    ),
    flag(
        "add_support",
        "add-support",
        "ID",
        "ADDS a supporting record and keeps the others (repeatable); an ID already there is re-pinned to its current revision. Not with --support.",
        &["replacement.support_refs"],
        false,
        true,
    ),
    flag(
        "remove_support",
        "remove-support",
        "ID",
        "REMOVES a supporting record and keeps the others (repeatable); refused when the ID is not in the list. Not with --support.",
        &["replacement.support_refs"],
        false,
        true,
    ),
    flag(
        "scope",
        "scope",
        "TEXT",
        "Where the claim holds.",
        &["replacement.scope"],
        false,
        false,
    ),
    flag(
        "significance",
        "significance",
        "TEXT",
        "What follows from it.",
        &["replacement.significance"],
        false,
        false,
    ),
    flag(
        "caveat",
        "caveat",
        "TEXT",
        "REPLACES the caveats (repeatable); --add-caveat keeps them.",
        &["replacement.caveats"],
        false,
        true,
    ),
    flag(
        "add_caveat",
        "add-caveat",
        "TEXT",
        "ADDS a caveat and keeps the others (repeatable).",
        &["replacement.caveats"],
        false,
        true,
    ),
    flag(
        "limitations",
        "limitations",
        "JSON|TEXT",
        "Caveats as a JSON array of strings, or one text; with --caveat, added to them.",
        &["replacement.caveats"],
        false,
        false,
    ),
    flag(
        "contradiction",
        "contradiction",
        "ID",
        "REPLACES the records against it (repeatable).",
        &["replacement.contradiction_refs"],
        false,
        true,
    ),
    flag(
        "confirms",
        "confirms",
        "HYP_ID",
        "REPLACES the explanations it affirms (repeatable).",
        &["replacement.confirmed_refs"],
        false,
        true,
    ),
    flag(
        "rules_out",
        "rules-out",
        "HYP_ID",
        "REPLACES the rivals it rejects (repeatable).",
        &["replacement.ruled_out_refs"],
        false,
        true,
    ),
    flag(
        "would_change",
        "would-change",
        "TEXT",
        "REPLACES what would change the answer (repeatable).",
        &["replacement.would_change"],
        false,
        true,
    ),
    flag(
        "keeps_open",
        "keeps-open",
        "HYP_ID",
        "ADDS a rival kept open on purpose, with --open-reason after it, and keeps the others (repeatable); a hypothesis ID already kept open has its reason replaced.",
        &["replacement.kept_open"],
        false,
        true,
    ),
    flag(
        "open_reason",
        "open-reason",
        "TEXT",
        "Why the --keeps-open rival before it stays open.",
        &["replacement.kept_open"],
        false,
        true,
    ),
    flag(
        "claim_form",
        "claim-form",
        "FORM",
        "absence when the claim is that nothing was found, equivalence when it is that two things do not differ in practice, none for neither.",
        &["replacement.claim_form"],
        false,
        false,
    ),
];
const CONCLUSION_REF_ARGS: &[ShortcutArgument] = &[pos(
    "conclusion",
    "CONCL_ID",
    "The conclusion.",
    &["conclusion_ref"],
    true,
)];
const CONCLUSION_VALIDATE_ARGS: &[ShortcutArgument] = &[
    pos(
        "conclusion",
        "CONCL_ID",
        "The reviewed conclusion.",
        &["conclusion_ref"],
        true,
    ),
    flag(
        "review",
        "review",
        "REV_ID",
        "The validation review (review.submit through record).",
        &["review_ref"],
        true,
        false,
    ),
];
const CONCLUSION_SUPERSEDE_ARGS: &[ShortcutArgument] = &[
    pos(
        "conclusion",
        "CONCL_ID",
        "The conclusion a later one replaces.",
        &["conclusion_ref"],
        true,
    ),
    flag(
        "by",
        "by",
        "CONCL_ID",
        "The active conclusion that replaces it.",
        &["successor_ref"],
        true,
        false,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why it is replaced.",
        &["reason"],
        true,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A record that grounds the change (repeatable).",
        &["evidence_refs"],
        false,
        true,
    ),
];
const CONCLUSION_RETRACT_ARGS: &[ShortcutArgument] = &[
    pos(
        "conclusion",
        "CONCL_ID",
        "The conclusion its author withdraws.",
        &["conclusion_ref"],
        true,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why it no longer counts.",
        &["reason"],
        true,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A record that grounds the change (repeatable).",
        &["evidence_refs"],
        false,
        true,
    ),
];
const QUESTION_ADD_ARGS: &[ShortcutArgument] = &[
    pos(
        "wording",
        "QUESTION",
        "The question, worded so an answer would settle it.",
        &["wording"],
        true,
    ),
    flag(
        "context",
        "context",
        "TEXT",
        "Why the question matters.",
        &["context"],
        false,
        false,
    ),
    flag(
        "scope",
        "scope",
        "TEXT",
        "What the question covers.",
        &["scope"],
        false,
        false,
    ),
    flag(
        "importance",
        "importance",
        "IMPORTANCE",
        "How much the answer matters; defaults to normal.",
        &["importance"],
        false,
        false,
    ),
    flag(
        "parent",
        "parent",
        "Q_ID",
        "The question this one refines (ID, prefix or batch @item).",
        &["parent"],
        false,
        false,
    ),
];
const QUESTION_RESOLVE_ARGS: &[ShortcutArgument] = &[
    pos(
        "question",
        "Q_ID",
        "Question to resolve; default: the case's only open question.",
        &["question_ref"],
        false,
    ),
    flag(
        "disposition",
        "disposition",
        "DISPOSITION",
        "How the question ends; defaults to answered when --answer is given.",
        &["disposition"],
        false,
        false,
    ),
    flag(
        "answer",
        "answer",
        "TEXT",
        "The answer, in one or two sentences.",
        &["answer"],
        false,
        false,
    ),
    flag(
        "reason",
        "reason",
        "TEXT",
        "Why it ends so; defaults to the answer when answered, required otherwise.",
        &["reason"],
        false,
        false,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "A conclusion, decision or observation behind it (repeatable; ID, prefix or batch \
         @item); an answer needs one.",
        &["evidence_refs"],
        false,
        true,
    ),
];
const DECISION_PROPOSE_ARGS: &[ShortcutArgument] = &[
    pos(
        "option",
        "OPT_ID",
        "The option chosen; omit it with --defer.",
        &["choice"],
        false,
    ),
    flag(
        "defer",
        "defer",
        "TEXT",
        "Defer the choice, for this reason, instead of choosing an option.",
        &["choice"],
        false,
        false,
    ),
    flag(
        "question",
        "question",
        "QUESTION_ID",
        QUESTION_HELP,
        &["question_ref"],
        false,
        false,
    ),
    flag(
        "reopen_trigger",
        "reopen-trigger",
        "TEXT",
        "What should reopen the decision; one per decision, so join several in one sentence.",
        &["reopen_trigger"],
        true,
        false,
    ),
    flag(
        "consequence",
        "consequence",
        "TEXT",
        "An expected consequence of the choice (repeatable).",
        &["consequences"],
        true,
        true,
    ),
    flag(
        "tradeoff",
        "tradeoff",
        "TEXT",
        "A tradeoff accepted (repeatable).",
        &["tradeoffs"],
        false,
        true,
    ),
    flag(
        "comparison",
        "comparison",
        "ID",
        "A comparison it rests on (repeatable); default: the option's current comparisons.",
        &["comparison_refs"],
        false,
        true,
    ),
    flag(
        "evidence",
        "evidence",
        "ID",
        "Evidence it rests on (repeatable).",
        &["evidence_refs"],
        false,
        true,
    ),
    flag(
        "alternative",
        "alternative",
        "OPT_ID",
        "Another option weighed (repeatable); the chosen one is included.",
        &["compared_alternatives"],
        false,
        true,
    ),
    flag(
        "hard_condition",
        "hard-condition",
        "CRIT_ID=TEXT",
        "Accept a hard criterion unmeasured, for this reason (repeatable).",
        &[],
        false,
        true,
    ),
    flag(
        "eligible_because",
        "eligible-because",
        "TEXT",
        "Why a proposed chosen option is eligible; default: it is chosen by this proposal.",
        &[],
        false,
        false,
    ),
];
const DECISION_ACCEPT_ARGS: &[ShortcutArgument] = &[
    pos(
        "decision",
        "DEC_ID",
        "The proposed decision.",
        &["decision_ref"],
        true,
    ),
    flag(
        "review",
        "review",
        "REV_ID",
        "The review that accepts it (review.submit through record). Omit it when you are not the decision's proposer: the command then records your supporting review as the deciding authority and accepts, in one transaction (ADR 0039).",
        &["review_ref"],
        false,
        false,
    ),
    flag(
        "method",
        "method",
        "TEXT",
        "With no --review: how you accepted it. Default: accepted by you as the deciding authority.",
        &[],
        false,
        false,
    ),
    flag(
        "self",
        "self",
        "REASON",
        "Accept your own proposed decision when you decide alone: one sentence on why no second actor is needed. The record says the proposer accepted it and no second actor looked (ADR 0041). Not with --review or --method.",
        &[],
        false,
        false,
    ),
];

const fn op(
    path: &'static [&'static str],
    name: &'static str,
    summary: &'static str,
    arguments: &'static [ShortcutArgument],
) -> ShortcutDescriptor {
    ShortcutDescriptor {
        path,
        target: ShortcutTarget::Operation(name),
        summary,
        arguments,
    }
}

const SHORTCUTS: &[ShortcutDescriptor] = &[
    ShortcutDescriptor {
        path: &["source", "add"],
        target: ShortcutTarget::Ingest,
        summary: "Retain one local file as a source",
        arguments: SOURCE_ADD_ARGS,
    },
    op(
        &["source", "withdraw"],
        "source.withdraw",
        "Withdraw a source from evidentiary use; its history stays",
        SOURCE_WITHDRAW_ARGS,
    ),
    op(
        &["observation", "add"],
        "observation.add",
        "Record what a source shows, quoting it exactly",
        OBSERVE_ARGS,
    ),
    op(
        &["observation", "correct"],
        "observation.correct",
        "Record a corrected revision of an observation",
        OBSERVATION_CORRECT_ARGS,
    ),
    op(
        &["observation", "retract"],
        "observation.retract",
        "Retract an observation from evidentiary use",
        OBSERVATION_RETRACT_ARGS,
    ),
    op(
        &["measurement", "assess"],
        "measurement.assess",
        "Judge whether a measurement's reading is valid, with how you checked it",
        MEASUREMENT_ASSESS_ARGS,
    ),
    op(
        &["note", "add"],
        "annotation.add",
        "Attach a note to a record or the case; a note is not evidence",
        NOTE_ARGS,
    ),
    op(
        &["hypothesis", "add"],
        "hypothesis.create",
        "Record a candidate explanation",
        HYPOTHESIS_ADD_ARGS,
    ),
    op(
        &["hypothesis", "amend"],
        "hypothesis.amend",
        "Revise a live hypothesis",
        HYPOTHESIS_AMEND_ARGS,
    ),
    op(
        &["hypothesis", "dispose"],
        "hypothesis.disposition",
        "Change a hypothesis's lifecycle: active, rejected or retired",
        HYPOTHESIS_DISPOSE_ARGS,
    ),
    op(
        &["option", "add"],
        "option.create",
        "Record a candidate choice",
        OPTION_ADD_ARGS,
    ),
    op(
        &["option", "amend"],
        "option.amend",
        "Revise an option",
        OPTION_AMEND_ARGS,
    ),
    op(
        &["option", "dispose"],
        "option.disposition",
        "Change an option's lifecycle: eligible, ruled out and more",
        OPTION_DISPOSE_ARGS,
    ),
    op(
        &["option", "criterion"],
        "criterion.create",
        "Define a criterion that options are compared against",
        OPTION_CRITERION_ARGS,
    ),
    op(
        &["option", "compare"],
        "comparison.add",
        "Compare one option against one criterion",
        OPTION_COMPARE_ARGS,
    ),
    op(
        &["assessment", "add"],
        "assessment.add",
        "Weigh evidence for or against a record",
        ASSESSMENT_ADD_ARGS,
    ),
    op(
        &["assessment", "supersede"],
        "assessment.supersede",
        "Replace an assessment with a new judgment of the same subject",
        ASSESSMENT_SUPERSEDE_ARGS,
    ),
    op(
        &["assessment", "retract"],
        "assessment.retract",
        "Retract an assessment; its history stays",
        ASSESSMENT_RETRACT_ARGS,
    ),
    op(
        &["conclusion", "add"],
        "conclusion.create",
        "Record a bounded claim with its support",
        CONCLUSION_ADD_ARGS,
    ),
    op(
        &["conclusion", "amend"],
        "conclusion.amend",
        "Revise a conclusion: its claim, scope, support or caveats",
        CONCLUSION_AMEND_ARGS,
    ),
    op(
        &["conclusion", "request-review"],
        "conclusion.request_review",
        "Move a candidate conclusion into review",
        CONCLUSION_REF_ARGS,
    ),
    op(
        &["conclusion", "validate"],
        "conclusion.validate",
        "Validate a reviewed conclusion",
        CONCLUSION_VALIDATE_ARGS,
    ),
    // Two commands write conclusion.disposition; each fixes its status
    // (bn-3o68). `rejected` has no command: a review rejects.
    op(
        &["conclusion", "supersede"],
        "conclusion.disposition",
        "Replace a conclusion with a later one; its history stays",
        CONCLUSION_SUPERSEDE_ARGS,
    ),
    op(
        &["conclusion", "retract"],
        "conclusion.disposition",
        "Retract a conclusion; its history stays",
        CONCLUSION_RETRACT_ARGS,
    ),
    op(
        &["question", "add"],
        "question.create",
        "Record another question the case must answer",
        QUESTION_ADD_ARGS,
    ),
    op(
        &["question", "resolve"],
        "question.resolve",
        "Answer a question, or end it inconclusive, deferred or superseded",
        QUESTION_RESOLVE_ARGS,
    ),
    op(
        &["decision", "propose"],
        "decision.propose",
        "Propose a choice of option, or defer it",
        DECISION_PROPOSE_ARGS,
    ),
    op(
        &["objection", "raise"],
        "objection.raise",
        "Record an open objection to a conclusion, decision or other record",
        OBJECTION_RAISE_ARGS,
    ),
    op(
        &["objection", "resolve"],
        "objection.resolve",
        "Resolve an open objection with the review or evidence that answers it",
        OBJECTION_RESOLVE_ARGS,
    ),
    op(
        &["objection", "withdraw"],
        "objection.withdraw",
        "Withdraw an open objection you raised; its history stays",
        OBJECTION_WITHDRAW_ARGS,
    ),
    op(
        &["comparison", "revise"],
        "comparison.revise",
        "Revise how an option fares against a criterion",
        COMPARISON_REVISE_ARGS,
    ),
    op(
        &["retrospective", "record"],
        "retrospective.record",
        "Record the case's retrospective account, citing its process digest",
        RETROSPECTIVE_RECORD_ARGS,
    ),
    op(
        &["review", "submit"],
        "review.submit",
        "Record a validation review of a conclusion, decision or report",
        REVIEW_SUBMIT_ARGS,
    ),
    op(
        &["decision", "accept"],
        "decision.accept",
        "Accept a reviewed decision",
        DECISION_ACCEPT_ARGS,
    ),
    op(
        &["case", "new"],
        "case.create",
        "Create an empty case with a title",
        CASE_NEW_ARGS,
    ),
    op(
        &["case", "close"],
        "case.close",
        "Close the case with an outcome",
        CASE_CLOSE_ARGS,
    ),
    op(
        &["case", "pause"],
        "case.pause",
        "Pause the case while something is outstanding",
        CASE_REASON_ARGS,
    ),
    op(
        &["case", "reopen"],
        "case.reopen",
        "Reopen a paused or closed case",
        CASE_REASON_ARGS,
    ),
];

/// The parents of the catalog shortcuts and their one-line descriptions.
/// `source` and `case` also hold derived commands (`source read`, `case list`).
pub const SHORTCUT_PARENTS: &[(&str, &str)] = &[
    (
        "source",
        "Retain and read source files: add, ingest, read, list, withdraw",
    ),
    (
        "observation",
        "Record what a source shows, in its exact words: add, correct, retract, list",
    ),
    (
        "measurement",
        "Judge whether a recorded measurement's reading holds: assess",
    ),
    ("note", "Attach a note that is not evidence: add"),
    (
        "hypothesis",
        "Candidate explanations: add, amend, dispose, list",
    ),
    (
        "option",
        "Candidate choices, their criteria and comparisons: add, amend, dispose, criterion, compare, list",
    ),
    (
        "assessment",
        "Weigh evidence for or against a record: add, supersede, retract, list",
    ),
    (
        "conclusion",
        "Bounded claims and their review: add, amend, request-review, validate, supersede, retract, list",
    ),
    (
        "question",
        "The case's questions and their answers: add, resolve, list",
    ),
    ("decision", "Choices among options: propose, accept, list"),
    (
        "review",
        "Review aids: submit, queue, packet, retrospective, calibration",
    ),
    (
        "objection",
        "Concerns about a record that a review must answer: raise, resolve, withdraw, list",
    ),
    (
        "retrospective",
        "The case's account of its own process: draft, record",
    ),
    (
        "comparison",
        "How options fare against criteria: revise (option compare adds one)",
    ),
    (
        "case",
        "Cases in this workspace: new, list, close, pause, reopen",
    ),
];

pub fn shortcuts() -> &'static [ShortcutDescriptor] {
    SHORTCUTS
}

type PayloadValidator = Box<dyn Fn(&Value) -> Result<(), Failure> + Send + Sync>;
type Handler = Box<dyn Fn(&Value, &mut OperationContext<'_>) -> Result<(), Failure> + Send + Sync>;

#[derive(Serialize)]
pub struct OperationDescriptor {
    #[serde(flatten)]
    info: OperationInfo,
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    payload_schema: Option<Schema>,
    #[serde(skip_serializing_if = "Option::is_none")]
    example: Option<Value>,
    #[serde(skip)]
    validate: Option<PayloadValidator>,
    #[serde(skip)]
    handler: Option<Handler>,
}

impl OperationDescriptor {
    pub fn info(&self) -> &OperationInfo {
        &self.info
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn payload_schema(&self) -> Option<&Schema> {
        self.payload_schema.as_ref()
    }

    pub fn example(&self) -> Option<&Value> {
        self.example.as_ref()
    }

    pub fn active<P: DeserializeOwned + JsonSchema + 'static>(
        info: OperationInfo,
        example: Value,
        validate: fn(&P) -> Result<(), Failure>,
        handler: fn(P, &mut OperationContext<'_>) -> Result<(), Failure>,
    ) -> Self {
        let shape = example.clone();
        let execute = move |value: &Value, context: &mut OperationContext<'_>| {
            let payload = decode(value, info.name, validate, &shape)?;
            handler(payload, context)
        };
        Self {
            status: Status::Active,
            handler: Some(Box::new(execute)),
            ..Self::deferred::<P>(info, example, validate)
        }
    }

    pub fn deferred<P: DeserializeOwned + JsonSchema + 'static>(
        info: OperationInfo,
        example: Value,
        validate: fn(&P) -> Result<(), Failure>,
    ) -> Self {
        Self {
            info,
            status: Status::Deferred,
            payload_schema: Some(schema_for!(P)),
            example: Some(example.clone()),
            validate: Some(Box::new(move |value| {
                decode(value, info.name, validate, &example).map(drop)
            })),
            handler: None,
        }
    }

    /// Reserve a name before the corresponding wire payload is stable.
    pub fn reserved(name: &'static str) -> Self {
        Self {
            info: OperationInfo {
                name,
                stage: "deferred",
                summary: "Reserved for a later contract.",
                when_to_use: "Discover the current operation set before submitting a transaction.",
                lifecycle: "Deferred.",
                effects: "None.",
                returns: "None.",
                revision_rule: "Deferred.",
                idempotency: "Deferred.",
                repair: "Choose an available operation.",
                related: &[],
            },
            status: Status::Deferred,
            payload_schema: None,
            example: None,
            validate: None,
            handler: None,
        }
    }

    /// Check an embedded example using the same typed decoder as execution.
    /// Deferred contracts can publish examples without exposing an executable handler.
    pub fn validate_example(&self) -> Result<(), Failure> {
        match (&self.validate, &self.example) {
            (Some(validate), Some(example)) => validate(example),
            (None, None) => Ok(()),
            _ => Err(Failure::new(
                ErrorCode::IntegrityFailure,
                "Incomplete operation example.",
            )),
        }
    }

    pub fn validate_payload(&self, value: &Value) -> Result<(), Failure> {
        self.available()?;
        let validate = self.validate.as_ref().ok_or_else(|| {
            Failure::new(
                ErrorCode::IntegrityFailure,
                "Available operation has no decoder.",
            )
        })?;
        validate(value)
    }

    pub(crate) fn execute(
        &self,
        value: &Value,
        context: &mut OperationContext<'_>,
    ) -> Result<(), Failure> {
        self.available()?(value, context)
    }

    fn available(&self) -> Result<&Handler, Failure> {
        self.handler.as_ref().ok_or_else(|| {
            Failure::new(
                ErrorCode::InvalidInput,
                format!("Operation {:?} is deferred.", self.info.name),
            )
            .with_schema("list")
        })
    }
}

#[derive(Default)]
pub struct Catalog {
    descriptors: BTreeMap<&'static str, OperationDescriptor>,
}

impl Catalog {
    pub fn new(
        descriptors: impl IntoIterator<Item = OperationDescriptor>,
    ) -> Result<Self, Failure> {
        let mut catalog = Self::default();
        for descriptor in descriptors {
            let name = descriptor.info.name;
            if catalog.descriptors.insert(name, descriptor).is_some() {
                return Err(Failure::new(
                    ErrorCode::IntegrityFailure,
                    format!("Duplicate operation name {name:?}."),
                ));
            }
        }
        Ok(catalog)
    }

    pub fn get(&self, name: &str) -> Option<&OperationDescriptor> {
        self.descriptors.get(name)
    }

    pub fn operations(&self) -> impl Iterator<Item = &OperationDescriptor> {
        self.descriptors.values()
    }

    pub fn available(&self) -> impl Iterator<Item = &OperationDescriptor> {
        self.operations()
            .filter(|descriptor| descriptor.status == Status::Active)
    }

    pub fn available_operation(&self, name: &str) -> Result<&OperationDescriptor, Failure> {
        let descriptor = self.get(name).ok_or_else(|| {
            Failure::new(
                ErrorCode::InvalidInput,
                "Unknown operation. Inspect the list of available operations.",
            )
            .with_schema("list")
        })?;
        descriptor.available()?;
        Ok(descriptor)
    }
}

fn decode<P: DeserializeOwned + JsonSchema>(
    value: &Value,
    operation: &str,
    validate: fn(&P) -> Result<(), Failure>,
    example: &Value,
) -> Result<P, Failure> {
    let payload = input::decode(value).map_err(|error| {
        let path = error.path.clone();
        let generic = error.message;
        let failure =
            crate::likelihood::explain_decode_failure(operation, value, input_failure(error));
        let failure = crate::confidence::explain_decode_failure(operation, value, failure);
        shape_hint::<P>(failure, generic, &path, value, operation, example).with_schema(operation)
    })?;
    validate(&payload).map_err(|error| error.with_schema(operation))?;
    Ok(payload)
}

/// A generic decode failure, explained from the payload schema: the enum
/// values, nested type or required fields the path needed, and one example
/// (bn-29t7). A failure a domain explainer already rewrote is kept.
fn shape_hint<P: JsonSchema>(
    mut failure: Failure,
    generic: &str,
    path: &str,
    value: &Value,
    operation: &str,
    example: &Value,
) -> Failure {
    if failure.error.message != generic || failure.error.expected.is_some() {
        return failure;
    }
    let Ok(schema) = serde_json::to_value(schema_for!(P)) else {
        return failure;
    };
    if let Some(hint) = crate::schema_hint::describe(&schema, value, path, Some(example)) {
        failure.error.message = hint.message(operation);
        failure.error.expected = Some(hint.detail);
    }
    failure
}

const COMMAND_IDEMPOTENCY: &str =
    "Retry the identical command with its original actor and command ID.";

/// Wire schemas that apply across the operation catalog.
pub fn wire_schema(name: &str) -> Option<Schema> {
    match name {
        "record" => Some(schema_for!(Command)),
        "receipt" => Some(schema_for!(Receipt)),
        "error" => Some(schema_for!(Failure)),
        "evidence-selector" => Some(schema_for!(crate::evidence::SelectorRequest)),
        _ => None,
    }
}

/// Public record operations and reserved names, built once per process.
///
/// Building the catalog generates and clones every operation's JSON schemas;
/// rebuilt per call it was most of a `batch` line's cost (~90 ms each in a
/// debug build, bn-iug5). The catalog is immutable once built.
pub fn standard_catalog() -> &'static Catalog {
    static CATALOG: std::sync::LazyLock<Catalog> = std::sync::LazyLock::new(build_standard_catalog);
    &CATALOG
}

fn build_standard_catalog() -> Catalog {
    Catalog::new(
        [
            OperationDescriptor::active(
                OperationInfo {
                    name: "case.create",
                    stage: "start",
                    summary: "Open a bounded investigation or recording session.",
                    when_to_use: "Start a new case to collect evidence or compare options.",
                    lifecycle: "Standalone transaction with null case_id.",
                    effects: "Create one case record.",
                    returns: "Case ID and revision 1.",
                    revision_rule: "No preconditions.",
                    idempotency: COMMAND_IDEMPOTENCY,
                    repair: "Use a standalone transaction with a nonempty title and case mode.",
                    related: &["question.create"],
                },
                json!({"title": "Request latency notes", "mode": "record"}),
                validate_case_create,
                |payload: CaseCreate, context| {
                    context.create(Kind::Case, record_body(payload.into_body())?)?;
                    Ok(())
                },
            ),
            OperationDescriptor::active(
                OperationInfo {
                    name: "question.create",
                    stage: "frame",
                    summary: "Add a question with an answer that matters to the case.",
                    when_to_use: "Record a question that should guide evidence collection.",
                    lifecycle: "Existing case.",
                    effects: "Create one question record.",
                    returns: "Question ID and revision 1.",
                    revision_rule: "If supplied, the parent identifies an exact question revision.",
                    idempotency: COMMAND_IDEMPOTENCY,
                    repair: "Provide answerable wording and either omit the parent or name an exact question revision in this case.",
                    related: &["question.resolve"],
                },
                json!({"wording": "Which phase accounts for variable request latency?",
                    "importance": "normal"}),
                validate_question_create,
                |payload: QuestionCreate, context| {
                    let parent = payload.parent.as_ref()
                        .map(|reference| context.resolve(reference, Kind::Question, "/parent"))
                        .transpose()?;
                    let body = payload.into_body(parent).map_err(|blocker| {
                        Failure::new(ErrorCode::UnknownReference, blocker.message()).at("/parent")
                    })?;
                    context.create(Kind::Question, record_body(body)?)?;
                    Ok(())
                },
            ),
        ]
        .into_iter()
        .chain(crate::case_ops::operations())
        .chain(crate::evaluate_ops::operations())
        .chain(crate::explain_ops::operations())
        .chain(crate::review_ops::operations())
        .chain(crate::report_ops::operations())
        .chain(crate::decision_ops::operations())
        .chain(crate::retrospective_ops::operations())
        .chain(crate::lessons_ops::operations())
        .chain(crate::observation_ops::operations())
        .chain(crate::method_pack_ops::operations())
        .chain(crate::measurement_ops::operations())
        .chain(crate::classification_ops::operations())
        .chain(crate::source_ops::operations())
        .chain(crate::retention_ops::operations())
        .chain(crate::origin_ops::operations())
        .chain(crate::likelihood::operations())
        .chain(crate::coverage_ops::operations())
        .chain(crate::selector_attest::operations())
        .chain(RESERVED_OPERATIONS.iter().copied().map(OperationDescriptor::reserved)),
    )
    .expect("standard operation names are unique")
}

/// Names reserved for a later contract. None remain reserved at present.
const RESERVED_OPERATIONS: &[&str] = &[];

fn record_body(payload: impl Serialize) -> Result<Value, Failure> {
    serde_json::to_value(payload).map_err(|error| {
        Failure::new(
            ErrorCode::IntegrityFailure,
            format!("Could not encode record: {error}"),
        )
    })
}

fn validate_case_create(payload: &CaseCreate) -> Result<(), Failure> {
    validate_text(&payload.title, 256, "/title")
}

fn validate_question_create(payload: &QuestionCreate) -> Result<(), Failure> {
    validate_text(&payload.wording, 2048, "/wording")
}

fn validate_text(value: &str, max: usize, path: &str) -> Result<(), Failure> {
    if value.trim().is_empty() || value.chars().count() > max {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!("Supply nonempty text no longer than {max} characters."),
        )
        .at(path));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_match_the_same_decoder_and_the_published_schema() {
        let catalog = standard_catalog();
        for descriptor in catalog.operations() {
            descriptor.validate_example().unwrap();
            if let Some(schema) = descriptor.payload_schema() {
                let schema = serde_json::to_value(schema).unwrap();
                let validator = jsonschema::validator_for(&schema).unwrap();
                validator
                    .validate(descriptor.example().unwrap())
                    .unwrap_or_else(|error| {
                        panic!(
                            "{} example does not match its schema: {error}",
                            descriptor.info().name
                        )
                    });
            }
        }
        assert!(
            catalog
                .get("case.pause")
                .unwrap()
                .payload_schema()
                .is_some()
        );
        assert_eq!(
            catalog.get("coverage.define").unwrap().status(),
            Status::Active
        );
        // A reserved name is listed but has no handler.
        let reserved = Catalog::new([OperationDescriptor::reserved("later.operation")]).unwrap();
        assert_eq!(
            reserved.get("later.operation").unwrap().status(),
            Status::Deferred
        );
        assert!(
            reserved
                .available()
                .all(|descriptor| descriptor.info().name != "later.operation")
        );
        assert!(
            reserved
                .available_operation("later.operation")
                .err()
                .unwrap()
                .error
                .message
                .contains("deferred")
        );
    }

    #[test]
    fn malformed_examples_and_duplicate_names_are_detected() {
        let info = *standard_catalog().get("case.pause").unwrap().info();
        let malformed = OperationDescriptor::deferred(
            info,
            json!({"reason": 3}),
            |_: &crate::case::CasePause| Ok(()),
        );
        assert!(malformed.validate_example().is_err());

        let too_short = OperationDescriptor::deferred(
            info,
            json!({"reason": ""}),
            |_: &crate::case::CasePause| Ok(()),
        );
        assert!(too_short.validate_example().is_ok());
        let schema = serde_json::to_value(too_short.payload_schema().unwrap()).unwrap();
        assert!(!jsonschema::is_valid(&schema, too_short.example().unwrap()));

        let duplicate = Catalog::new([
            OperationDescriptor::reserved("case.pause"),
            OperationDescriptor::reserved("case.pause"),
        ]);
        assert_eq!(
            duplicate.err().unwrap().error.code,
            ErrorCode::IntegrityFailure
        );
    }
}
