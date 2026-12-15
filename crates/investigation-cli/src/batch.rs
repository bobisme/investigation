//! `investigation batch [FILE|-]` (bn-2kek): several noun-command writes in one
//! call and one transaction.
//!
//! After bn-3dri, investigators opened a case in most runs but wrote one record
//! per call: 22 CLI calls a run, and 17 of 96 haiku runs out of output.
//! `record --input` writes several operations at once, but as JSON envelopes,
//! and only 8 calls in 384 runs used it. A batch takes the commands agents
//! already write, one per line:
//!
//! ```text
//! o1: observation add 'Migration 0042 failed' --source src-1 --quote 'migration 0042 failed' --validity valid
//! h1: hypothesis add 'The migration ran twice'
//! assessment add @h1 --relation supports --evidence @o1 --reason 'The log shows two runs'
//! ```
//!
//! A line may start with a label (`o1:`); a later line names that item as
//! `@o1`, or by its line number, `@1`. The lines are parsed with the live
//! command tree, built with the same code as each command alone, validated
//! together and committed atomically with one receipt.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use investigation_core::identity::Id;
use investigation_core::{
    PROGRAM_NAME,
    catalog::{ShortcutTarget, shortcuts as shortcut_specs, standard_catalog},
    command::{Command as RecordCommand, Operation, RevisionRef},
    identity::Kind,
    wire::{ErrorCode, ErrorDetail, Failure, Repair},
};
use investigation_store::Store;
use serde_json::{Value, json};

mod parts;

use crate::{
    Global, Output, read_input, receipt_output,
    selection::{select_actor, select_case},
    shortcuts::{self, BatchRefs, NEW_QUESTION},
    with_workspace_repair,
};

/// The most command lines one batch takes.
const MAX_LINES: usize = 200;

/// Each creating operation and the kind of record it creates, so a later
/// line's `@LABEL` can be checked against the kind its flag takes.
const CREATES: &[(&str, Kind)] = &[
    ("observation.add", Kind::Observation),
    ("hypothesis.create", Kind::Hypothesis),
    ("option.create", Kind::Option),
    ("criterion.create", Kind::Criterion),
    ("comparison.add", Kind::Comparison),
    ("assessment.add", Kind::Assessment),
    ("conclusion.create", Kind::Conclusion),
    ("decision.propose", Kind::Decision),
    ("annotation.add", Kind::Annotation),
    ("question.create", Kind::Question),
    // A close in the same batch cites it as `@LABEL` (bn-1ane).
    ("retrospective.record", Kind::Retrospective),
    // A validation in the same batch cites it as `@LABEL` (bn-1ane).
    ("review.submit", Kind::Review),
    // A review line of the same batch answers it with --obtainable @LABEL
    // (bn-185e).
    ("objection.raise", Kind::Objection),
];

/// Root options a line may repeat from a single command; the batch's own
/// values apply. Valued ones take the next word.
const VALUED_GLOBALS: &[&str] = &["--workspace", "--case", "--format", "--session"];
const FLAG_GLOBALS: &[&str] = &[
    "--read-only",
    "--no-color",
    "--no-pager",
    "-q",
    "--quiet",
    "-v",
    "-vv",
    "-vvv",
];

pub(crate) const AFTER_HELP: &str = "\
Use a batch for more than one write. One command per line, as you would type it
after investigation; the case, workspace and actor come from the batch command.
Start a line with a label (o1:) and refer to that item as @o1 in later lines,
or in later batches of the same case; @1 names line 1 of this batch. A line
ending in \\ continues on the next line. Blank lines and lines starting with #
are skipped. A line that starts with a flag joins the command above it, with a
warning. Line numbers, in @N and in refusals, count commands.

Name source lines with --lines N or --lines N-M (as source read numbers them):
the CLI records their exact text as the quote, so you need not copy it. Add each
caveat with --caveat TEXT.

Every line is checked first. The valid lines are written in one transaction
with one receipt; a refused line, and any line that names its item, is listed
with its repair. A conclusion, decision, disposition or acceptance waits until
no line is refused. Resend only the lines listed: written items keep their labels.
A line that names a record an earlier line revises (dispose, amend) reads it at
that new revision, and is held back with that line if it is refused. A line that
revises or reviews a record an earlier line creates, or reviews one it revises,
needs that line committed: the batch then runs as ordered transactions, each
whole or not at all, and its receipt lists them. A refused part stops the batch;
resend it fixed as batch FILE --command-id KEY, with the key the receipt prints
(a fixed file has other content, so it gets another key unless you name it),
and the committed parts replay.
review submit and retrospective record lines take a label (v1:, r1:) that
conclusion validate --review @v1 and case close --retrospective-ref @r1 cite.
A batch that wrote some lines and not others exits 8; its JSON lists each line
not written in refused_lines (line, label, command, reason, resend).
--atomic writes nothing unless every line is valid, in one transaction.
source add lines retain their files first, each in its own commit; later
lines and later batches name the new Source as @LABEL. When the other lines
are refused, the receipt lists the Sources added; resend the batch fixed and
a source line whose label names a Source with the same file is skipped.
Without --command-id the key comes from the case, the actor, --atomic, the
exact bytes of the batch and the files its source add lines name: the same
content sent again replays the earlier batch and writes nothing new, and the
receipt says so (Replayed an earlier batch; replayed: true in JSON). Every
receipt names its key (Command ID; batch_command_id). To write the same
content again on purpose, pass a new --command-id KEY. Change one byte and it
is a new batch. A batch with a --command-id replays by that key whatever its
content.
--dry-run checks source add lines too and adds nothing; the lines that quote
their Sources are checked when the batch runs. Its IDs are placeholders.

Record what decides the question, with its caveats: the observations an answer
rests on, the explanations still in play, and how the evidence bears on them.
To finish, follow next until the case closes, or say what is left, then run
report; brief is for a handoff or a review.

A batch written and run in one command, one per arrival of evidence:
investigation --workspace ./casework batch - <<'EOF'
  o1: observation add 'Migration 0042 failed' \\
      --source <SOURCE_ID> --lines 12 --caveat 'One run of the log'
  h1: hypothesis add 'The migration ran twice' \\
      --falsifier 'Only one run is logged'
  assessment add @h1 --relation supports \\
      --evidence @o1 --reason 'The column already existed'
  conclusion add 'Migration 0042 broke the deploy' \\
      --support @o1 --scope 'The 14:02 deploy'
EOF
A file that arrives later goes in the batch that records it: s2: source add ./FILE, then
--source @s2 in later lines. The receipt ends with the case state; no read-back is needed.

Examples:
  investigation --workspace ./casework batch writes.txt
  investigation --workspace ./casework batch writes.txt --dry-run";

/// One command line of the batch.
#[derive(Clone)]
struct Line {
    /// Its 1-based number among the command lines, for `@N`.
    number: usize,
    /// The line as given, for messages.
    text: String,
    label: Option<String>,
    words: Vec<String>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run(
    store: &mut Store,
    global: &Global,
    input: &Path,
    command_id: Option<String>,
    print_envelope: bool,
    announce: bool,
    atomic: bool,
    concise: bool,
) -> Result<Output, Failure> {
    let bytes = read_input(input)?;
    let text = String::from_utf8(bytes).map_err(|_| {
        Failure::new(ErrorCode::InvalidInput, "The batch is not UTF-8 text.").at("FILE")
    })?;
    let input_digest = investigation_store::journal::hash_bytes(text.as_bytes()).to_string();
    let (lines, layout_warnings) = lines(&text)?;
    let actor = select_actor(store.workspace(), global.actor.as_ref(), None)?;
    let case = select_case(store, global.case.as_deref()).map_err(|failure| {
        let words = text
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        crate::selection::name_case_of_ids(store, failure, words)
    })?;
    // The snapshot before anything this batch writes, for the handoff line.
    let before = store.case(case)?.snapshot.sequence;
    let preview = store.is_dry_run();
    // `generated`: the key is the CLI's, derived from the content, not the
    // caller's. It is announced, and replays like a given key (bn-37vu).
    let generated = command_id.is_none();
    let command_id = match command_id {
        Some(key) => key,
        None => derived_key(store, case, &actor, atomic, &input_digest, &lines),
    };
    let mut output = run_lines(
        store,
        global,
        command_id.clone(),
        generated,
        print_envelope,
        announce,
        atomic,
        concise,
        lines,
        layout_warnings,
        actor,
        case,
    )?;
    note_key(&mut output, &command_id, generated);
    if !preview {
        crate::handoff::add_long(&mut output, store.workspace(), case, before);
    }
    not_written_last(&mut output.text);
    // Keep detailed text for warnings, partial results, replays and multi-part writes.
    if concise
        && !preview
        && output.exit == 0
        && output.value["result"] == "committed"
        && output.value["warnings"]
            .as_array()
            .is_some_and(Vec::is_empty)
        && output.value["parts"].is_null()
        && output.value["skipped_sources"].is_null()
        && output.value["batch_sources"]
            .as_array()
            .is_none_or(|sources| sources.iter().all(|source| source["skipped"].is_null()))
        && output.value["reading_guide"].is_null()
        && output.value["next_finishing_step"].is_null()
    {
        let items = output.value["items"]
            .as_object()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|(label, id)| {
                        id.as_str()
                            .map(|id| format!("{} {id}", compact_label(label)))
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        let sources = output.value["batch_sources"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|source| {
                source["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(move |id| {
                        id.as_str().map(|id| {
                            let label = source["label"]
                                .as_str()
                                .map(str::to_owned)
                                .unwrap_or_else(|| source["line"].to_string());
                            format!("{} {id}", compact_label(&label))
                        })
                    })
            })
            .collect::<Vec<_>>()
            .join("; ");
        if let Some(since) = output.value["handoff"]["since"].as_u64() {
            let key = if generated {
                String::new()
            } else {
                format!("\nCommand ID: {command_id}")
            };
            let sources = if sources.is_empty() {
                String::new()
            } else {
                format!("\nSources: {sources}")
            };
            output.text = format!(
                "{}{key}{sources}\nItems: {items}\nNext: batch or brief --since {since} for handoff (snapshot before this write).",
                output.value["transaction_id"].as_str().unwrap_or_default()
            );
        }
    }
    Ok(output)
}

fn compact_label(label: &str) -> String {
    if label.chars().all(|c| c.is_ascii_digit()) {
        format!("line {label}")
    } else {
        format!("@{label}")
    }
}

/// Move the "Not written" warning, with its lines, to the end of the text,
/// just before `Next:`: agents read a receipt through `tail`, and the lines
/// not written are the part they act on (bn-3jd7). The JSON keeps the warning
/// where it was.
fn not_written_last(text: &mut String) {
    let Some(start) = text.find("\nWarning: Not written: ") else {
        return;
    };
    let body = start + "\nWarning: ".len();
    let mut cursor = body;
    let end = loop {
        match text[cursor..].find('\n') {
            None => break text.len(),
            Some(offset) => {
                let newline = cursor + offset;
                if text[newline + 1..].starts_with(' ') {
                    cursor = newline + 1;
                } else {
                    break newline;
                }
            }
        }
    };
    let block = text[body..end].to_owned();
    text.replace_range(start..end, "");
    let block = format!("\n{block}");
    match text.rfind("\nNext: ") {
        Some(at) => text.insert_str(at, &block),
        None => text.push_str(&block),
    }
}

/// The key of a batch given no `--command-id` (bn-37vu): the case, the
/// actor, whether it is `--atomic`, the exact bytes of the batch, and the
/// bytes of each file a `source add` line names, so the same content again is
/// the same batch and replays, and any change is a new one.
fn derived_key(
    store: &mut Store,
    case: Id,
    actor: &investigation_core::header::Actor,
    atomic: bool,
    input_digest: &str,
    lines: &[Line],
) -> String {
    let mut material = format!(
        "investigation batch key v1\ncase {case}\nactor {actor}\natomic {atomic}\nbatch {input_digest}\n"
    );
    for line in lines.iter().filter(|line| is_source_add(line)) {
        let Ok((parsed, _)) = parse_shortcut(store, case, line) else {
            continue;
        };
        for path in parsed.lists.get("path").into_iter().flatten() {
            let digest = std::fs::read(path)
                .map(|bytes| investigation_store::journal::hash_bytes(&bytes).to_string())
                .unwrap_or_else(|_| "unreadable".to_owned());
            material.push_str(&format!("source {path} {digest}\n"));
        }
    }
    let digest = investigation_store::journal::hash_bytes(material.as_bytes()).to_string();
    let hex = digest.strip_prefix("sha256:").unwrap_or(&digest);
    format!("batch-{}", &hex[..32])
}

/// Name the key a batch used in its receipt, text and JSON, and say plainly
/// when the batch replayed an earlier one (bn-37vu).
fn note_key(output: &mut Output, command_id: &str, generated: bool) {
    let replayed = output.value["result"] == "already_committed";
    output.value["batch_command_id"] = json!(command_id);
    output.value["key_derived"] = json!(generated);
    output.value["replayed"] = json!(replayed);
    let source = if generated {
        "derived from the case, the actor and this exact content"
    } else {
        "given with --command-id"
    };
    let mut note = format!("\nCommand ID: {command_id} ({source}).");
    if replayed {
        note.push_str(&format!(
            "\nReplayed an earlier batch: this exact batch was already written under that command ID, so nothing new was written and the receipt above is the earlier one. To write this content again on purpose, pass a new --command-id (for example `--command-id {command_id}-again`)."
        ));
    }
    let at = output.text.rfind("\nNext: ").unwrap_or(output.text.len());
    output.text.insert_str(at, &note);
}

#[allow(clippy::too_many_arguments)]
fn run_lines(
    store: &mut Store,
    global: &Global,
    command_id: String,
    generated: bool,
    print_envelope: bool,
    announce: bool,
    atomic: bool,
    concise: bool,
    lines: Vec<Line>,
    layout_warnings: Vec<String>,
    actor: investigation_core::header::Actor,
    case: Id,
) -> Result<Output, Failure> {
    // `source add` lines retain their files first, each its own commit; the
    // rest of the batch then names each new Source by its ID (bn-2k5b).
    let preview = store.is_dry_run();
    let SourceLines {
        rest: lines,
        added: sources,
        refused: source_refused,
        held: source_held,
        planned,
    } = add_sources(
        store,
        global,
        case,
        &actor,
        &command_id,
        lines,
        print_envelope || atomic,
        announce && generated,
        concise,
    )?;
    if let Some((detail, entry)) = source_refused {
        return sources_partial(
            store,
            case,
            sources,
            &[detail],
            &source_held,
            &lines,
            vec![entry],
            layout_warnings,
        );
    }
    if lines.is_empty() {
        let mut output = sources_output(sources);
        if preview {
            let (value, text) = case_state(&store.state_after_write(case)?);
            output.value["case_state"] = value;
            output.text.push('\n');
            output.text.push_str(&state_text(text, true));
        }
        return Ok(output);
    }
    // Whether a `source add` line of this batch committed: then a refusal of
    // the rest is a batch partly written, not nothing (bn-b1ei). A dry run
    // commits none.
    let sources_written = !preview && sources.iter().any(|source| !source.skipped());
    if sources_written {
        investigation_store::test_pause::pause_at(
            investigation_store::test_pause::BATCH_SOURCES_COMMITTED,
        );
    }
    let context = PartContext {
        global,
        case,
        actor: &actor,
        command_id: command_id.clone(),
        generated,
        print_envelope,
        announce,
        atomic,
        concise,
        preview,
        sources_written,
        planned,
        earlier_lines: BTreeMap::new(),
    };
    // A line that revises or reviews what an earlier line of this batch
    // writes needs that write committed first: the batch then runs as
    // ordered transactions, one per part (bn-1ane, ADR 0032).
    let parts = parts::split(store, case, &lines);
    if parts.len() == 1 {
        return write_part(store, context, lines, sources, layout_warnings);
    }
    parts::run(store, context, parts, lines, sources, layout_warnings)
}

/// What one transaction of a batch needs besides its lines.
pub(crate) struct PartContext<'a> {
    global: &'a Global,
    case: Id,
    actor: &'a investigation_core::header::Actor,
    /// The transaction's command ID: the batch's, or `COMMAND_ID.part-N`.
    command_id: String,
    generated: bool,
    print_envelope: bool,
    announce: bool,
    atomic: bool,
    concise: bool,
    preview: bool,
    /// Whether the batch's `source add` lines committed before this.
    sources_written: bool,
    planned: BTreeSet<String>,
    /// `@N` of the lines earlier parts of the batch committed, by line
    /// number, with the item each created.
    earlier_lines: BTreeMap<String, Id>,
}

/// Write `lines` as one transaction and build its receipt: the whole batch,
/// or one part of a batch that runs in parts.
fn write_part(
    store: &mut Store,
    context: PartContext<'_>,
    lines: Vec<Line>,
    sources: Vec<AddedSource>,
    layout_warnings: Vec<String>,
) -> Result<Output, Failure> {
    let PartContext {
        global,
        case,
        actor,
        command_id,
        generated,
        print_envelope,
        announce,
        atomic,
        concise,
        preview,
        sources_written,
        planned,
        earlier_lines,
    } = context;
    let earlier = shortcuts::earlier_commit(store, actor, &command_id, false)?;
    // Labels of the case's earlier batches; a later one shadows an earlier.
    let mut committed = shortcuts::case_labels(&store.case(case)?);
    committed.extend(earlier_lines);
    let batch = BatchRefs {
        committed,
        actor: Some(actor.clone()),
        ..BatchRefs::default()
    };
    let catalog = standard_catalog();
    let mut operations: Vec<Operation> = Vec::new();
    let mut preconditions: Vec<RevisionRef> = Vec::new();
    // The line of each operation, by index; the question a line records
    // first has the line that needed it.
    let mut line_of: Vec<usize> = Vec::new();
    let mut question_wording = None;
    let mut notes_on_case = Vec::new();
    // What a line filled in for the caller (bn-1ane), for the receipt.
    let mut line_notes: Vec<String> = Vec::new();
    let mut refusals: Vec<ErrorDetail> = Vec::new();
    // Each refused line, structured, for a partial batch's `refused_lines`.
    let mut refused: Vec<Value> = Vec::new();
    // Labels and line numbers of lines not written, and why each held line
    // waits: a refused line, or one that names an item a not-written line
    // creates (bn-1a7q).
    let mut unwritten_names: BTreeSet<String> = BTreeSet::new();
    let mut held: Vec<(usize, String)> = Vec::new();
    // The names each line refers to (`@NAME`), for dependants of a refusal
    // at commit.
    let mut uses: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    // The line that revised each committed record (bn-151c): a later line
    // reading that revision builds on it.
    let mut revisers: BTreeMap<Id, (u64, usize)> = BTreeMap::new();
    // A dry run checks a source line without adding its Source (bn-28yx):
    // the lines that name that Source, and their dependants, are not
    // checked; the commit checks them.
    let mut unchecked: Vec<(usize, String)> = Vec::new();
    let mut unchecked_names = planned;
    let planned_names = unchecked_names.clone();
    for line in &lines {
        let names: BTreeSet<String> = line
            .words
            .iter()
            .filter_map(|word| word.strip_prefix('@'))
            .map(str::to_owned)
            .collect();
        if let Some(blocking) = names.iter().find(|name| unchecked_names.contains(*name)) {
            let reason = if planned_names.contains(blocking) {
                format!(
                    "it names @{blocking}, a Source this dry run checks but does not add; the \
                     batch checks this line when it runs."
                )
            } else {
                format!(
                    "it names @{blocking}, which this dry run did not check; the batch checks \
                     this line when it runs."
                )
            };
            unchecked.push((line.number, reason));
            unchecked_names.extend(own_names(line));
            continue;
        }
        if let Some(blocking) = names.iter().find(|name| unwritten_names.contains(*name)) {
            held.push((line.number, names_reason(blocking)));
            unwritten_names.extend(own_names(line));
            continue;
        }
        uses.insert(line.number, names);
        batch.eligible.borrow_mut().clear();
        let result = (|| -> Result<(), Failure> {
            if let Some(label) = &line.label
                && batch.labels.borrow().contains_key(label)
            {
                return Err(Failure::new(
                    ErrorCode::InvalidInput,
                    format!("{label}: labels an earlier line too; give each item its own label."),
                ));
            }
            let (parsed, operation) = parse_line(store, case, line)?;
            let built = shortcuts::build_operation_payload(
                store,
                operation,
                &parsed,
                &earlier,
                Some(&batch),
            )?;
            catalog
                .get(operation)
                .expect("a shortcut targets a catalog operation")
                .validate_payload(&built.payload)
                .map_err(|mut failure| {
                    // A field typed as a committed revision takes no client
                    // reference, so an item of this batch cannot go there.
                    if line.words.iter().any(|word| word.starts_with('@')) {
                        failure.error.message.push_str(
                            " An @ item of this batch works only where the field takes a new \
                             record; this field needs a committed ID, so write this line in a \
                             later batch with the ID this one prints.",
                        );
                    }
                    failure
                })?;
            let created = CREATES
                .iter()
                .find(|(op, _)| *op == operation)
                .map(|(_, kind)| *kind);
            let client_ref = match (&line.label, created) {
                (Some(label), None) => {
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        format!(
                            "{label}: labels an item a line creates; {operation} creates none. \
                             Drop the label."
                        ),
                    ));
                }
                (Some(label), Some(_)) => Some(format!("batch-{label}")),
                (None, Some(_)) => Some(format!("batch-line-{}", line.number)),
                (None, None) => None,
            };
            if let Some(question) = built.question
                && !batch.question_queued.get()
            {
                question_wording = question["wording"].as_str().map(str::to_owned);
                operations.push(Operation {
                    op: "question.create".to_owned(),
                    client_ref: Some(NEW_QUESTION.to_owned()),
                    payload: question,
                    extensions: None,
                });
                // The question belongs to the batch, not to the line.
                line_of.push(0);
                batch.question_queued.set(true);
            }
            if operation == "annotation.add" && !parsed.values.contains_key("on") {
                notes_on_case.push(line.number);
            }
            // A line that reads a revision an earlier line writes depends on
            // that line, as if it named its label.
            let mut read = Vec::new();
            revision_refs(&built.payload, &mut read);
            for (id, revision) in read {
                if let Some((written, by)) = revisers.get(&id)
                    && *written == revision
                    && *by != line.number
                {
                    uses.entry(line.number).or_default().insert(by.to_string());
                }
            }
            if operation == "case.reopen" {
                batch.reopened.set(true);
            }
            if let Some((id, revision)) = shortcuts::revised_target(operation, &built.payload) {
                batch.revised.borrow_mut().insert(id, revision);
                revisers.insert(id, (revision, line.number));
            }
            // Close, pause and reopen revise the case: a later line reads it
            // at the revision they write (bn-1eqd).
            if matches!(operation, "case.close" | "case.pause" | "case.reopen") {
                for precondition in &built.preconditions {
                    if precondition.id.kind() == investigation_core::identity::Kind::Case {
                        // The transaction pins the case at one revision, so
                        // a second change to it cannot commit with the first.
                        if revisers.contains_key(&precondition.id) {
                            return Err(Failure::new(
                                ErrorCode::InvalidInput,
                                format!(
                                    "{operation} changes the case again; an earlier line of \
                                     this batch already changed it. Run this line in a later \
                                     batch."
                                ),
                            ));
                        }
                        let revision = precondition.revision + 1;
                        batch.revised.borrow_mut().insert(precondition.id, revision);
                        revisers.insert(precondition.id, (revision, line.number));
                    }
                }
            }
            // `case close --answer` resolves the question in the close's own
            // transaction: a later line reads it at the revision the
            // resolution writes (bn-1pwe).
            if let Some(resolve) = &built.resolve
                && let Some(target) = resolve.get("question_ref")
                && let Some(id) = target
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| id.parse::<investigation_core::identity::Id>().ok())
                && let Some(revision) = target.get("revision").and_then(Value::as_u64)
            {
                batch.revised.borrow_mut().insert(id, revision + 1);
                revisers.insert(id, (revision + 1, line.number));
            }
            let mut line_preconditions = built.preconditions;
            // Validation on a review this batch submits: that review's read
            // set and the conclusion (bn-1ane).
            if operation == "conclusion.validate"
                && let Some(alias) = built.payload["review_ref"]["client_ref"].as_str()
                && let Some(review) = operations
                    .iter()
                    .find(|operation| operation.client_ref.as_deref() == Some(alias))
            {
                line_preconditions.extend(shortcuts::same_batch_validation_preconditions(
                    store,
                    case,
                    &built.payload,
                    &review.payload,
                )?);
            }
            for precondition in line_preconditions {
                if !preconditions.contains(&precondition) {
                    preconditions.push(precondition);
                }
            }
            for note in built.notes {
                line_notes.push(format!("Line {}: {note}", line.number));
            }
            // `case close --answer`: the question's resolution first, in the
            // same transaction (bn-1ane).
            if let Some(resolve) = built.resolve {
                operations.push(Operation {
                    op: "question.resolve".to_owned(),
                    client_ref: None,
                    payload: resolve,
                    extensions: None,
                });
                line_of.push(line.number);
            }
            // An objection an earlier line raises that this review records
            // as a caveat is not raised (bn-185e).
            for client_ref in &built.dropped {
                if let Some(index) = operations
                    .iter()
                    .position(|operation| operation.client_ref.as_deref() == Some(client_ref))
                {
                    operations.remove(index);
                    let raised_on = line_of.remove(index);
                    line_notes.push(format!(
                        "Line {raised_on}: not raised; line {} records it as a caveat of its \
                         review.",
                        line.number
                    ));
                }
                batch
                    .raised
                    .borrow_mut()
                    .retain(|(_, raised, _)| raised != client_ref);
            }
            // An objecting review's withdrawals of the objections it records
            // as caveats, just before it (bn-185e).
            for (op, payload) in built.before {
                // A disposition the line writes first: a later line reads
                // the option at the revision it writes (ADR 0038).
                if let Some((id, revision)) = shortcuts::revised_target(&op, &payload) {
                    batch.revised.borrow_mut().insert(id, revision);
                    revisers.insert(id, (revision, line.number));
                }
                operations.push(Operation {
                    client_ref: shortcuts::before_client_ref(&op, &payload),
                    op,
                    payload,
                    extensions: None,
                });
                line_of.push(line.number);
            }
            // An objection this line raises is a new objection of a later
            // review line of the batch (bn-185e).
            if operation == "objection.raise"
                && let Some(client_ref) = &client_ref
            {
                let name = format!(
                    "@{}",
                    line.label
                        .clone()
                        .unwrap_or_else(|| line.number.to_string())
                );
                batch
                    .raised
                    .borrow_mut()
                    .push((name, client_ref.clone(), built.payload.clone()));
            }
            if operation == "comparison.add"
                && let Some(client_ref) = &client_ref
            {
                batch.compared.borrow_mut().push((
                    client_ref.clone(),
                    built.payload["option_ref"].clone(),
                    built.payload["criterion_ref"].clone(),
                ));
            }
            if let Some(client_ref) = &client_ref {
                if operation == "observation.add" && built.payload["value"]["kind"] == "measurement"
                {
                    batch.measured.borrow_mut().insert(
                        client_ref.clone(),
                        (
                            built.payload["value"]["value"]
                                .as_str()
                                .unwrap_or_default()
                                .to_owned(),
                            built.payload["value"]["unit"]
                                .as_str()
                                .unwrap_or_default()
                                .to_owned(),
                        ),
                    );
                }
                if operation == "criterion.create" {
                    batch
                        .criteria
                        .borrow_mut()
                        .insert(client_ref.clone(), built.payload.clone());
                }
            }
            operations.push(Operation {
                op: operation.to_owned(),
                client_ref: client_ref.clone(),
                payload: built.payload,
                extensions: None,
            });
            line_of.push(line.number);
            // A proposal of an option this batch adds: the option's own line
            // writes it eligible (bn-3sjq).
            for (option, reason) in std::mem::take(&mut *batch.eligible.borrow_mut()) {
                if let Some(created) = operations.iter_mut().find(|operation| {
                    operation.op == "option.create"
                        && operation.client_ref.as_deref() == Some(option.as_str())
                }) {
                    created.payload["eligibility_reason"] = serde_json::json!(reason);
                }
            }
            if let (Some(client_ref), Some(kind)) = (client_ref, created) {
                let mut labels = batch.labels.borrow_mut();
                if let Some(label) = &line.label {
                    labels.insert(label.clone(), (client_ref.clone(), kind));
                }
                labels.insert(line.number.to_string(), (client_ref, kind));
            }
            Ok(())
        })();
        if let Err(mut failure) = result {
            suggest_batch_label(&mut failure.error, line, &batch);
            refused.push(refused_entry(
                line,
                &failure.error.message,
                resend_for(&failure.error, line),
            ));
            refusals.push(at_line(*failure.error, line));
            unwritten_names.extend(own_names(line));
        }
    }
    let session = crate::inherited_trust::select_session(global)?;
    let envelope_of = |operations: &[Operation], preconditions: &[RevisionRef]| {
        let request = RecordCommand {
            schema_version: investigation_core::command::CommandVersion::V1,
            command_id: command_id.clone(),
            case_id: Some(case),
            actor: actor.clone(),
            actor_descriptor: None,
            preconditions: preconditions.to_vec(),
            operations: operations.to_vec(),
            session: session.clone(),
            human_confirmation: None,
        };
        serde_json::to_value(&request).expect("batch envelope serializes")
    };
    // The question a line records first (line 0) is not a write of its own.
    let writes = |line_of: &[usize]| line_of.iter().any(|number| *number > 0);
    // A refused line holds back the batch's summaries (bn-1a7q: a conclusion
    // was committed while the assessment against it was refused).
    if !refusals.is_empty() && !atomic {
        hold_summaries(
            &mut operations,
            &mut line_of,
            &mut held,
            &mut unwritten_names,
            &uses,
            &lines,
        );
    }
    // A dry run whose other lines all wait for its Sources: the source lines'
    // plans are the answer.
    if refusals.is_empty() && !writes(&line_of) && !unchecked.is_empty() {
        let mut output = sources_output(sources);
        with_unchecked(&mut output, &unchecked, &lines);
        let (value, text) = case_state(&store.state_after_write(case)?);
        output.value["case_state"] = value;
        output.text.push('\n');
        output.text.push_str(&state_text(text, true));
        return Ok(output);
    }
    // All-or-nothing, or nothing left to write: the refusal is the answer.
    if !refusals.is_empty() && (atomic || !writes(&line_of)) {
        if sources_written {
            return sources_partial(
                store,
                case,
                sources,
                &refusals,
                &held,
                &lines,
                refused,
                layout_warnings,
            );
        }
        return Err(refusal(store, refusals, &held, &lines));
    }
    if announce && generated && !print_envelope && !sources_written {
        shortcuts::announce_generated_id_with_style(&command_id, concise)?;
    }
    // A refusal at commit names its operations; without --atomic their lines
    // and the lines that name their items are set aside and the rest is
    // committed, at most three times.
    let mut attempts = 0;
    let mut receipt = loop {
        let envelope = envelope_of(&operations, &preconditions);
        let bytes = serde_json::to_vec(&envelope).expect("batch envelope serializes");
        let _ = RecordCommand::parse(&bytes)?;
        if print_envelope {
            return Ok(Output::new(
                envelope.clone(),
                serde_json::to_string_pretty(&envelope).expect("envelope serializes"),
            ));
        }
        let failure = match store.record(&bytes) {
            Ok(receipt) => break receipt,
            Err(failure) => failure,
        };
        // A resend of a batch that the store partly refused at commit (bn-3jd7):
        // the first run wrote only some lines, so the whole envelope is a
        // different request under this key. The lines whose items the
        // receipt does not list are the lines not written; they are named,
        // and the rest is sent again, which replays the receipt.
        if failure.error.code == ErrorCode::IdempotencyKeyReused
            && attempts < 3
            && let investigation_store::store::ReceiptLookup::Found { receipt: first } =
                store.receipt(actor, &command_id)?
        {
            let written: BTreeSet<&str> = first
                .created
                .iter()
                .filter_map(|change| change.client_ref.as_deref())
                .collect();
            let missing: BTreeSet<usize> = operations
                .iter()
                .zip(&line_of)
                .filter(|(operation, number)| {
                    **number > 0
                        && operation.client_ref.as_deref().is_some_and(|name| {
                            name.starts_with("batch-") && !written.contains(name)
                        })
                })
                .map(|(_, number)| *number)
                .collect();
            if !missing.is_empty() {
                attempts += 1;
                for line in lines.iter().filter(|line| missing.contains(&line.number)) {
                    let reason = "this batch did not write it when it first ran, because the \
                                  store refused it at commit. The reason is not stored; resend \
                                  it alone to see the reason now.";
                    refused.push(refused_entry(line, reason, None));
                    refusals.push(at_line(
                        *Failure::new(ErrorCode::InvalidInput, reason).error,
                        line,
                    ));
                }
                set_aside(
                    missing,
                    &mut operations,
                    &mut line_of,
                    &mut held,
                    &mut unwritten_names,
                    &uses,
                    &lines,
                );
                hold_summaries(
                    &mut operations,
                    &mut line_of,
                    &mut held,
                    &mut unwritten_names,
                    &uses,
                    &lines,
                );
                if writes(&line_of) {
                    continue;
                }
            }
        }
        let failure = shortcuts::validity_repair(store, failure, &envelope, actor);
        let failure = with_workspace_repair(store.workspace(), failure);
        let failure = crate::question_targeting::explain_option_question(store, &envelope, failure);
        let (failure, entries) = by_line(failure, &line_of, &lines);
        attempts += 1;
        let refused_lines: BTreeSet<usize> = std::iter::once(&*failure.error)
            .chain(failure.error.additional_errors.iter())
            .filter_map(operation_index)
            .filter_map(|index| line_of.get(index).copied())
            .filter(|number| *number > 0)
            .collect();
        if atomic || attempts >= 3 || refused_lines.is_empty() {
            let mut details: Vec<ErrorDetail> = refusals.clone();
            details.insert(0, (*failure.error).clone());
            details.extend(failure.error.additional_errors.iter().cloned());
            if refusals.is_empty() && held.is_empty() {
                return Err(with_committed_sources(failure, &sources));
            }
            if sources_written && !atomic {
                refused.extend(entries);
                return sources_partial(
                    store,
                    case,
                    sources,
                    &details,
                    &held,
                    &lines,
                    refused,
                    layout_warnings,
                );
            }
            return Err(refusal(store, details, &held, &lines));
        }
        let mut detail = (*failure.error).clone();
        detail.additional_errors = Vec::new();
        refused.extend(entries);
        refusals.push(detail);
        refusals.extend(failure.error.additional_errors.iter().cloned());
        // Set aside the refused lines and, transitively, the lines naming
        // them; then the summaries.
        set_aside(
            refused_lines,
            &mut operations,
            &mut line_of,
            &mut held,
            &mut unwritten_names,
            &uses,
            &lines,
        );
        hold_summaries(
            &mut operations,
            &mut line_of,
            &mut held,
            &mut unwritten_names,
            &uses,
            &lines,
        );
        if !writes(&line_of) {
            if sources_written {
                return sources_partial(
                    store,
                    case,
                    sources,
                    &refusals,
                    &held,
                    &lines,
                    refused,
                    layout_warnings,
                );
            }
            return Err(refusal(store, refusals, &held, &lines));
        }
    };
    let partial = !refusals.is_empty() || !held.is_empty();
    if partial {
        receipt
            .warnings
            .insert(0, not_written(&refusals, &held, &lines, WRITTEN));
        refused.extend(held_entries(&held, &lines));
        refused.sort_by_key(|entry| entry["line"].as_u64());
    }
    receipt.warnings.extend(layout_warnings);
    if let Some(wording) = &question_wording {
        receipt.warnings.push(format!(
            "The case had no open question, so this batch also recorded one from the case title: {wording:?}. Name another with --question."
        ));
    }
    for number in notes_on_case {
        receipt.warnings.push(format!(
            "Line {number}: --on was omitted, so the note is on the case {case}."
        ));
    }
    receipt.warnings.extend(line_notes);
    // What each written conclusion leaves unaddressed (ADR 0029).
    // A dry run reads the state its plan would leave (bn-28yx).
    let after = store.state_after_write(case)?;
    let case_updated = receipt.updated.iter().any(|change| change.id == case);
    let warnings = crate::views::account_warnings(&after, &receipt);
    receipt.warnings.extend(warnings);
    // bn-c6qc: a number of an observation's text that its quoted lines do not
    // hold, named by the batch line that wrote it.
    let drift = crate::quote_numbers::receipt_warnings(&after, &receipt, |client_ref| {
        match client_ref.and_then(|name| name.strip_prefix("batch-")) {
            Some(name) => match name.strip_prefix("line-") {
                Some(number) => format!("Line {number}: "),
                None => format!("@{name}: "),
            },
            None => String::new(),
        }
    });
    receipt.warnings.extend(drift);
    // bn-26ba: a review or objection on a closed case's answer names the
    // reopen; a close on an answer only its author self-reviewed says so.
    {
        let mut case_argv = crate::selection::workspace_argv(store.workspace());
        case_argv.extend(["--case".into(), case.to_string()]);
        let closed_here = case_updated
            && after
                .current(case)
                .is_some_and(|record| record.body["lifecycle"] == "closed");
        if closed_here {
            let notes = crate::closed_case::close_notes(&after, case, &case_argv);
            receipt.warnings.extend(notes);
        } else {
            let notes =
                crate::closed_case::review_notes(&after, case, &receipt.created, &case_argv);
            receipt.warnings.extend(notes);
        }
    }
    // bn-1td4: a decision or conclusion this batch leaves for another actor.
    if !preview {
        let program = crate::selection::workspace_argv(store.workspace());
        crate::review_queue::note_receipt(&program, &after, case, &receipt);
    }
    let labels: serde_json::Map<String, Value> = receipt
        .created
        .iter()
        .filter_map(|change| {
            let name = change.client_ref.as_deref()?.strip_prefix("batch-")?;
            let name = name
                .strip_prefix("line-")
                .map_or(name.to_owned(), |n| n.to_owned());
            Some((name, json!(change.id)))
        })
        .collect();
    let mut output = receipt_output(store.workspace(), receipt);
    with_sources(&mut output, &sources);
    if !labels.is_empty() {
        // One wrapped line (bn-3jd7): a reader of the tail sees the end of
        // the receipt, not thirty lines of labels.
        let listed: Vec<String> = labels
            .iter()
            .map(|(name, id)| format!("@{name} {}", id.as_str().unwrap_or_default()))
            .collect();
        let at = output.text.rfind("\nNext: ").unwrap_or(output.text.len());
        output.text.insert_str(
            at,
            &format!(
                "\n{}",
                wrapped(
                    &format!("Items{}:", if preview { PLACEHOLDERS } else { "" }),
                    &listed
                )
            ),
        );
        output.value["items"] = Value::Object(labels.clone());
    }
    // The labels of the case's earlier batches, so a later batch can name
    // them without a list kept by hand (bn-164c).
    // Not those this batch defines, written or refused: a refused `c1:` is not
    // a collision with an earlier batch's `@c1` (bn-3jd7).
    let defined: BTreeSet<String> = lines
        .iter()
        .filter_map(|line| line.label.clone())
        .chain(sources.iter().filter_map(|source| source.label.clone()))
        .collect();
    if let Some((line, value)) = earlier_labels(store, case, |name| {
        labels.contains_key(name) || defined.contains(name)
    }) {
        let at = output.text.rfind("\nNext: ").unwrap_or(output.text.len());
        output.text.insert_str(at, &format!("\n{line}"));
        output.value["earlier_labels"] = value;
    }
    if preview {
        output.value["placeholder_ids"] = json!(true);
    }
    with_unchecked(&mut output, &unchecked, &lines);
    // The case after this batch, in a few lines, so no brief is needed to
    // see it (bn-36nm: 196 of 298 haiku batch calls chained `&& brief`); a
    // dry run's is the state its plan would leave (bn-28yx).
    let (state_value, state_lines) = case_state(&after);
    if let Some(at) = output.text.rfind("\nNext: ") {
        output.text.truncate(at);
    }
    output.text.push('\n');
    output.text.push_str(&state_text(state_lines, preview));
    // Once the case records an answer, the first finishing step that can be
    // taken now, with its command (ADR 0031).
    let finishing = if partial {
        None
    } else {
        // A dry run's is the step after its plan, as its case state is
        // (bn-1ane).
        investigation_core::finishing::case_finishing_steps(&after, case)?
            .next_step()
            .cloned()
    };
    if partial {
        output
            .text
            .push_str("\nNext: fix the lines not written and resend only them in another batch.");
    } else if let Some(step) = &finishing {
        let mut case_argv = crate::selection::workspace_argv(store.workspace());
        case_argv.extend(["--case".into(), case.to_string()]);
        let mut argv = case_argv.clone();
        if let Some(command) = step.commands.first() {
            argv.extend(command.args.iter().cloned());
        }
        let more = if step.commands.len() > 1 {
            " (next prints the rest of the step)"
        } else {
            ""
        };
        output.text.push_str(&format!(
            "\nNext: {} Run: {}{more}",
            step.summary,
            crate::display_argv(&argv)
        ));
        let mut value = serde_json::to_value(step).expect("a step serializes");
        // As in `next`: each command also spelled in full, ready to run.
        for (number, command) in step.commands.iter().enumerate() {
            let mut full = case_argv.clone();
            full.extend(command.args.iter().cloned());
            value["commands"][number]["argv"] = serde_json::json!(full);
        }
        output.value["next_finishing_step"] = value;
    } else {
        output.text.push_str("\nNext: no read-back is needed; this is the case state. Another batch when more evidence arrives; brief > FILE when you write a review or hand off (brief --since SNAPSHOT > FILE lists only what you added; see Handoff).");
    }
    output.value["case_state"] = state_value;
    if case_updated
        && after
            .current(case)
            .is_some_and(|r| matches!(r.body["lifecycle"].as_str(), Some("paused" | "closed")))
    {
        crate::handoff::reading_guide(store, case, &mut output);
    }
    // Part written, part not: a distinct exit (bn-22op), and each line not
    // written with its reason and the line to resend.
    if partial {
        output.value["refused_lines"] = Value::Array(refused);
        output.exit = crate::PARTIAL_EXIT;
    }
    Ok(output)
}

/// A few lines of the case: counts of current records, the open questions
/// and the conclusions with their status, recorded confidence, support and
/// caveats.
pub(crate) fn case_state(state: &investigation_core::state::State) -> (Value, String) {
    use investigation_core::{brief_select, identity::Kind};
    let short = |text: &str| -> String {
        let text = text.trim();
        if text.chars().count() > 90 {
            format!("{}…", text.chars().take(89).collect::<String>())
        } else {
            text.to_owned()
        }
    };
    // Current records of each kind; a retracted, superseded or withdrawn
    // one is counted apart under its status (bn-28yx: two retracted
    // observations were counted, and called valid).
    let status = |record: &investigation_core::state::Record| -> Option<String> {
        record.body["status"]
            .as_str()
            .or(record.body["lifecycle"].as_str())
            .filter(|status| matches!(*status, "retracted" | "superseded" | "withdrawn"))
            .map(str::to_owned)
    };
    let mut gone: BTreeMap<String, Vec<(&str, usize)>> = BTreeMap::new();
    let mut live = |kind: Kind, name: &'static str| {
        let mut current = 0;
        let mut ended: BTreeMap<String, usize> = BTreeMap::new();
        for record in state.records_of_kind(kind) {
            match status(record) {
                Some(status) => *ended.entry(status).or_default() += 1,
                None => current += 1,
            }
        }
        for (status, count) in ended {
            gone.entry(status).or_default().push((name, count));
        }
        current
    };
    let observations: Vec<_> = state
        .records_of_kind(Kind::Observation)
        .filter(|record| status(record).is_none())
        .collect();
    let valid = observations
        .iter()
        .filter(|record| record.body["validity"] == "valid")
        .count();
    let mut counts = vec![
        ("observations", live(Kind::Observation, "observations")),
        ("hypotheses", live(Kind::Hypothesis, "hypotheses")),
        ("assessments", live(Kind::Assessment, "assessments")),
        ("options", live(Kind::Option, "options")),
        ("conclusions", live(Kind::Conclusion, "conclusions")),
        ("decisions", live(Kind::Decision, "decisions")),
    ];
    debug_assert_eq!(counts[0].1, observations.len());
    counts.retain(|(name, count)| *count > 0 || matches!(*name, "observations" | "conclusions"));
    let mut parts: Vec<String> = counts
        .iter()
        .map(|(name, count)| format!("{count} {name}"))
        .collect();
    if let Some(first) = parts.first_mut() {
        first.push_str(&format!(" ({valid} valid)"));
    }
    let mut now = parts.join(", ");
    for (status, kinds) in &gone {
        now.push_str(&format!(
            "; {status}, not counted: {}",
            kinds
                .iter()
                .map(|(name, count)| format!("{count} {name}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let mut lines = vec![format!("Case now: {now}")];
    let questions = brief_select::unresolved_questions(state);
    for question in questions.iter().take(2) {
        lines.push(format!(
            "Open question {}: {:?}",
            question.header.id,
            short(question.body["wording"].as_str().unwrap_or_default())
        ));
    }
    if questions.len() > 2 {
        lines.push(format!("  and {} more open questions", questions.len() - 2));
    }
    let conclusions: Vec<_> = state
        .records_of_kind(Kind::Conclusion)
        .filter(|record| {
            !matches!(
                record.body["status"].as_str(),
                Some("retracted" | "superseded" | "rejected")
            )
        })
        .collect();
    let mut listed = Vec::new();
    for conclusion in &conclusions {
        let body = &conclusion.body;
        let status = body["status"].as_str().unwrap_or("unknown");
        let confidence = body["confidence"].as_str().unwrap_or("not recorded");
        let support = body["support_refs"].as_array().map_or(0, Vec::len);
        let caveats = body["caveats"].as_array().map_or(0, Vec::len);
        listed.push(json!({
            "id": conclusion.header.id, "status": status, "confidence": body["confidence"],
            "support": support, "caveats": caveats,
        }));
        if listed.len() <= 3 {
            lines.push(format!(
                "Conclusion {} {status}, confidence {confidence}, {support} support, {caveats} caveat(s): {:?}",
                conclusion.header.id,
                short(body["statement"].as_str().unwrap_or_default())
            ));
        }
    }
    if conclusions.len() > 3 {
        lines.push(format!(
            "  and {} more conclusions (conclusion list)",
            conclusions.len() - 3
        ));
    }
    let value = json!({
        "counts": counts.iter().map(|(name, count)| (name.to_string(), json!(count))).collect::<serde_json::Map<_, _>>(),
        "valid_observations": valid,
        "open_questions": questions.iter().map(|q| json!(q.header.id)).collect::<Vec<_>>(),
        "conclusions": listed,
    });
    let mut value = value;
    // Records counted apart, by status and kind (bn-28yx).
    if !gone.is_empty() {
        value["not_counted"] = gone
            .iter()
            .map(|(status, kinds)| {
                (
                    status.clone(),
                    kinds
                        .iter()
                        .map(|(name, count)| ((*name).to_owned(), json!(count)))
                        .collect::<serde_json::Map<_, _>>()
                        .into(),
                )
            })
            .collect::<serde_json::Map<_, _>>()
            .into();
    }
    (value, lines.join("\n"))
}

/// The command lines: blank lines and `#` comments skipped, a line ending
/// in a backslash joined to the next. A line that starts with a flag cannot
/// be a command: it is the rest of the command above it whose backslash was
/// lost, and joins it with a warning (bn-h5r7). After a blank line or a
/// comment there is no command above it, and the batch is refused.
fn lines(text: &str) -> Result<(Vec<Line>, Vec<String>), Failure> {
    // Commands as text, each with whether a blank line or comment preceded it.
    let mut commands: Vec<(String, bool)> = Vec::new();
    let mut warnings = Vec::new();
    let mut pending = String::new();
    let mut after_gap = false;
    for raw in text.lines() {
        let raw = raw.trim_end();
        // A continuation's indent is layout, not text: one space joins it.
        let raw = if pending.is_empty() {
            raw
        } else {
            raw.trim_start()
        };
        if let Some(head) = raw.strip_suffix('\\') {
            pending.push_str(head.trim_end());
            pending.push(' ');
            continue;
        }
        pending.push_str(raw);
        let line = std::mem::take(&mut pending);
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            after_gap = true;
            continue;
        }
        if line.starts_with("--") {
            let flag = line.split_whitespace().next().unwrap_or(line);
            let above_number = commands.len();
            match commands.last_mut() {
                Some((above, _)) if !after_gap => {
                    warnings.push(format!(
                        "Line {above_number}: a line below it starts with {flag}, so it was \
                         joined to line {above_number}. End a line with \\ to continue a \
                         command.",
                    ));
                    above.push(' ');
                    above.push_str(line);
                    continue;
                }
                _ => {
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        format!(
                            "A line of the batch starts with the flag {flag}, after a blank \
                             line, a comment or nothing: it belongs to no command. Put it on \
                             the command's line, or end the command's last line with \\ and \
                             continue on the next."
                        ),
                    ));
                }
            }
        }
        commands.push((line.to_owned(), after_gap));
        after_gap = false;
    }
    let mut out = Vec::new();
    for (line, _) in &commands {
        let line = line.as_str();
        let number = out.len() + 1;
        let (label, rest) = split_label(line);
        let words = split_words(rest).map_err(|message| {
            Failure::new(ErrorCode::InvalidInput, format!("Line {number}: {message}"))
        })?;
        // Validate every line before the batch can commit a source or a record.
        if words.iter().any(|word| is_actor_word(word)) && !actor_words_are_payload(&words) {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "Line {number}: --actor is a global option for the whole batch. Remove it \
                     from the line and put it before batch, for example: \
                     investigation --actor agent:NAME batch FILE."
                ),
            )
            .at("--actor"));
        }
        out.push(Line {
            number,
            text: line.to_owned(),
            label,
            words,
        });
    }
    if !pending.trim().is_empty() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "The batch ends in a backslash: the last line continues past the end.",
        ));
    }
    if out.is_empty() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "The batch has no command lines. Write one command per line, for example: \
             observation add 'TEXT' --source SOURCE_ID --lines N",
        ));
    }
    if out.len() > MAX_LINES {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "The batch has {} command lines; one batch takes at most {MAX_LINES}.",
                out.len()
            ),
        ));
    }
    Ok((out, warnings))
}

/// A named TEXT argument may consume a word that looks like an option.
fn actor_words_are_payload(words: &[String]) -> bool {
    let (args, _) = shortcut_args(words);
    let root = crate::help_teach::command_tree();
    shortcut_matches(&root, &args).is_ok_and(|matches| !matches.contains_id("actor"))
}

fn is_actor_word(word: &str) -> bool {
    word == "--actor" || word.starts_with("--actor=")
}

/// `o1: observation add ...` → (`o1`, `observation add ...`). A label is a
/// letter, then letters, digits, `_` or `-`, then a colon and a space.
fn split_label(line: &str) -> (Option<String>, &str) {
    if let Some((head, rest)) = line.split_once(": ")
        && head.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && head
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return (Some(head.to_owned()), rest.trim_start());
    }
    (None, line)
}

/// Shell-style words: single quotes keep everything, double quotes take
/// `\"`, `\\`, `\$` and `` \` `` escapes, a backslash outside quotes escapes the
/// next character. No expansion of any kind.
fn split_words(line: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => return Err("a single quote is not closed".to_owned()),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c @ ('"' | '\\' | '$' | '`')) => word.push(c),
                            Some(c) => {
                                word.push('\\');
                                word.push(c);
                            }
                            None => return Err("a double quote is not closed".to_owned()),
                        },
                        Some(c) => word.push(c),
                        None => return Err("a double quote is not closed".to_owned()),
                    }
                }
            }
            '\\' => {
                in_word = true;
                if let Some(c) = chars.next() {
                    word.push(c);
                }
            }
            c if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

/// The labelled items a batch's receipt lists, by label (a line number for a
/// line without one): empty when the receipt is not a batch's.
pub(crate) fn receipt_items(receipt: &investigation_core::wire::Receipt) -> BTreeMap<String, Id> {
    receipt
        .created
        .iter()
        .filter_map(|change| {
            let name = change.client_ref.as_deref()?.strip_prefix("batch-")?;
            let name = name.strip_prefix("line-").unwrap_or(name);
            Some((name.to_owned(), change.id))
        })
        .collect()
}

/// What `receipt KEY` adds for a batch (bn-3jd7): its items on one wrapped
/// line, and a plain statement that the lines it did not write are not kept
/// in the receipt, with the way to see them again: resending the same batch
/// re-checks each line now and lists those not written.
pub(crate) fn describe_batch_receipt(output: &mut Output, key: &str, items: BTreeMap<String, Id>) {
    if items.is_empty() {
        return;
    }
    let listed: Vec<String> = items
        .iter()
        .map(|(name, id)| format!("@{name} {id}"))
        .collect();
    let note = format!(
        "{}\nA batch's receipt lists what it wrote. The lines it did not write, and why, are not \
         stored: resend the same batch with --command-id {key} to see which lines it did not write \
         (the receipt of that resend names them).",
        wrapped("Items:", &listed)
    );
    let at = output.text.rfind("\nNext: ").unwrap_or(output.text.len());
    output.text.insert_str(at, &format!("\n{note}"));
    output.value["items"] = json!(items);
    output.value["refused_lines_stored"] = json!(false);
}

/// `PREFIX entry, entry, …` on lines of about 100 columns, each continuation
/// aligned under the first entry. It is not indented by two spaces, so a
/// reader that drops `^  @` lines (as agents do) still sees it (bn-3jd7).
pub(super) fn wrapped(prefix: &str, entries: &[String]) -> String {
    const WIDTH: usize = 100;
    // A long heading (the dry run's) stands on its own line.
    let own_line = prefix.chars().count() > 30;
    let indent = " ".repeat(if own_line {
        2
    } else {
        prefix.chars().count() + 1
    });
    let mut text = prefix.to_owned();
    let mut column = text.chars().count();
    if own_line {
        text.push('\n');
        text.push_str(&indent);
        column = indent.len();
    }
    for (index, entry) in entries.iter().enumerate() {
        let last = index + 1 == entries.len();
        let piece = if last {
            entry.clone()
        } else {
            format!("{entry},")
        };
        let width = piece.chars().count();
        if index > 0 && column + 1 + width > WIDTH {
            text.push('\n');
            text.push_str(&indent);
            column = indent.len();
        } else if own_line && index == 0 {
            // The first entry follows the indent just written.
        } else {
            text.push(' ');
            column += 1;
        }
        text.push_str(&piece);
        column += width;
    }
    text
}

/// The case's labels that `this` does not name, as a text line and a JSON
/// object: `Earlier labels: @h1 hyp-1og, @o1 obs-zaj`. At most
/// `EARLIER_LABELS_SHOWN` are listed; `brief` shows each beside its record.
pub(super) fn earlier_labels(
    store: &mut Store,
    case: Id,
    this: impl Fn(&str) -> bool,
) -> Option<(String, Value)> {
    const EARLIER_LABELS_SHOWN: usize = 12;
    let labels = shortcuts::case_labels(&store.case(case).ok()?);
    let earlier: Vec<(&String, &Id)> = labels
        .iter()
        .filter(|(name, _)| !this(name) && !name.chars().all(|c| c.is_ascii_digit()))
        .collect();
    if earlier.is_empty() {
        return None;
    }
    let mut entries: Vec<String> = earlier
        .iter()
        .take(EARLIER_LABELS_SHOWN)
        .map(|(name, id)| format!("@{name} {id}"))
        .collect();
    if earlier.len() > EARLIER_LABELS_SHOWN {
        entries.push(format!(
            "(+{} more; brief lists each beside its record)",
            earlier.len() - EARLIER_LABELS_SHOWN
        ));
    }
    let line = wrapped("Earlier labels:", &entries);
    let value = Value::Object(
        earlier
            .iter()
            .map(|(name, id)| ((*name).clone(), json!(id)))
            .collect(),
    );
    Some((line, value))
}

/// One `source add` line of a batch, as committed: its line, label and the
/// receipt of its ingest. A line skipped because its label already names a
/// Source with the file's bytes (bn-b1ei) has no receipt.
struct AddedSource {
    number: usize,
    label: Option<String>,
    sources: Vec<String>,
    output: Option<Output>,
    /// A dry run's plan: checked, with placeholder IDs, and not added
    /// (bn-28yx).
    planned: bool,
}

impl AddedSource {
    fn skipped(&self) -> bool {
        self.output.is_none()
    }
}

/// What the `source add` lines of a batch did: the lines left for the
/// batch's own transaction, the Sources added or found, and, when a source
/// line was refused after others committed, its refusal and the lines that
/// then wait (bn-b1ei).
struct SourceLines {
    rest: Vec<Line>,
    added: Vec<AddedSource>,
    refused: Option<(ErrorDetail, Value)>,
    held: Vec<(usize, String)>,
    /// In a dry run, the names (label and line number) of the Sources it
    /// checked but did not add (bn-28yx).
    planned: BTreeSet<String>,
}

/// Whether a line is `source add` (bn-2k5b), by its first command words.
fn is_source_add(line: &Line) -> bool {
    let words: Vec<&str> = line
        .words
        .iter()
        .map(String::as_str)
        .filter(|word| !word.starts_with('-'))
        .take(3)
        .collect();
    words.windows(2).any(|pair| pair == ["source", "add"])
}

/// Run the batch's `source add` lines (bn-2k5b), in order, each as its own
/// ingest under `COMMAND_ID.source-N`, so a resent batch with the same
/// command ID replays them. A labelled line names its Source's change
/// `batch-LABEL` (bn-b1ei): a later batch names it as `@LABEL`, and a resent
/// batch skips a line whose label already names a Source with the same bytes. A later line
/// names the new Source as `@LABEL` or `@N`, and an earlier batch's Source
/// as `@LABEL`; each such word is replaced by its ID. The other lines are
/// returned for the batch's own transaction.
#[allow(clippy::too_many_arguments)]
fn add_sources(
    store: &mut Store,
    global: &Global,
    case: Id,
    actor: &investigation_core::header::Actor,
    command_id: &str,
    lines: Vec<Line>,
    envelope_only: bool,
    announce: bool,
    concise: bool,
) -> Result<SourceLines, Failure> {
    let mut rest = Vec::new();
    let mut added: Vec<AddedSource> = Vec::new();
    let mut announced = false;
    // The Sources earlier batches of the case labelled.
    let names_any = |line: &Line| line.words.iter().any(|word| word.contains('@'));
    let committed: BTreeMap<String, Id> = if lines
        .iter()
        .any(|line| names_any(line) || is_source_add(line))
    {
        shortcuts::case_labels(&store.case(case)?)
            .into_iter()
            .filter(|(_, id)| id.kind() == Kind::Source)
            .collect()
    } else {
        BTreeMap::new()
    };
    let mut lines = lines.into_iter();
    while let Some(line) = lines.next() {
        if !is_source_add(&line) {
            rest.push(line);
            continue;
        }
        let result = (|| -> Result<AddedSource, Failure> {
            if envelope_only {
                return Err(Failure::new(
                    ErrorCode::InvalidInput,
                    "source add retains its files in a commit of its own, before the rest of \
                     the batch, so a batch with --atomic or --print-envelope cannot hold it. \
                     Run source add first, or leave out that flag; --dry-run checks it.",
                ));
            }
            let (mut parsed, spec) = parse_shortcut(store, case, &line)?;
            if spec.target != ShortcutTarget::Ingest {
                return Err(Failure::new(
                    ErrorCode::InvalidInput,
                    "the line does not parse as source add",
                ));
            }
            let paths = parsed.lists.get("path").map_or(0, Vec::len);
            if let (Some(label), true) = (&line.label, paths > 1) {
                return Err(Failure::new(
                    ErrorCode::InvalidInput,
                    format!(
                        "{label}: labels one Source; this line adds {paths}. Give each file its \
                         own labelled line."
                    ),
                ));
            }
            for (flag, given) in [
                ("--print-envelope", parsed.print_envelope),
                ("--dry-run", parsed.dry_run),
                ("--command-id", parsed.command_id.is_some()),
            ] {
                if given {
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        format!(
                            "{flag} applies to the whole batch: pass it to batch, not to a line."
                        ),
                    )
                    .at(flag));
                }
            }
            parsed.global.case = Some(case.to_string());
            parsed.global.actor = global.actor.clone();
            let line_command = format!("{command_id}.source-{}", line.number);
            // A resent batch: a line whose label already names a Source with
            // the file's bytes is that Source. A resend with the same command
            // ID replays its own receipt instead.
            let replay = matches!(
                store.receipt(actor, &line_command)?,
                investigation_store::store::ReceiptLookup::Found { .. }
            );
            if let Some(label) = &line.label
                && let Some(existing) = committed.get(label).copied()
                && let Some([file]) = parsed.lists.get("path").map(Vec::as_slice)
                && !replay
                && shortcuts::source_holds_file(store, case, existing, file)?
            {
                return Ok(AddedSource {
                    number: line.number,
                    label: Some(label.clone()),
                    sources: vec![existing.to_string()],
                    output: None,
                    planned: false,
                });
            }
            // The label names the Source's change, as `batch-LABEL` names
            // every other batch item: a later batch reads it there.
            parsed.source_ref = line.label.as_ref().map(|label| format!("batch-{label}"));
            parsed.command_id = Some(line_command);
            if announce && !announced {
                shortcuts::announce_generated_id_with_style(command_id, concise)?;
                announced = true;
            }
            let output = shortcuts::run(store, parsed)?;
            let sources = output.value["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|item| item["source_id"].as_str().map(str::to_owned))
                .collect();
            // In a dry run the store checks the ingest and retains nothing:
            // the file is staged outside the workspace and dropped.
            Ok(AddedSource {
                number: line.number,
                label: line.label.clone(),
                sources,
                output: Some(output),
                planned: store.is_dry_run(),
            })
        })();
        match result {
            Ok(source) => added.push(source),
            Err(failure) => {
                let entry = refused_entry(
                    &line,
                    &failure.error.message,
                    resend_for(&failure.error, &line),
                );
                let detail = at_line(*failure.error, &line);
                // Nothing committed: the refusal is the answer.
                if added
                    .iter()
                    .all(|source| source.skipped() || source.planned)
                {
                    let mut failure = Failure::new(detail.code, "");
                    failure.error = Box::new(detail);
                    return Err(failure);
                }
                // Sources committed before it: the batch is partly written
                // (bn-b1ei). The lines after it, and the other lines, wait
                // for it unchecked.
                let reason = format!(
                    "source add line {} was refused, so this line was not checked; resend it \
                     with that line.",
                    line.number
                );
                rest.extend(lines);
                let held = rest
                    .iter()
                    .map(|waiting| (waiting.number, reason.clone()))
                    .collect();
                rest.push(line);
                rest.sort_by_key(|line| line.number);
                return Ok(SourceLines {
                    rest,
                    added,
                    refused: Some((detail, entry)),
                    held,
                    planned: BTreeSet::new(),
                });
            }
        }
    }
    // A later line names each new Source by its ID, and a Source an earlier
    // batch labelled, unless a line of this batch takes that label.
    let own: BTreeSet<&str> = rest
        .iter()
        .filter_map(|line| line.label.as_deref())
        .collect();
    let mut names: BTreeMap<String, String> = committed
        .iter()
        .filter(|(label, _)| !own.contains(label.as_str()))
        .map(|(label, id)| (format!("@{label}"), id.to_string()))
        .collect();
    // A dry run's planned Sources are not in the case: the lines naming them
    // are not checked (bn-28yx).
    let planned: BTreeSet<String> = added
        .iter()
        .filter(|source| source.planned)
        .flat_map(|source| {
            source
                .label
                .iter()
                .cloned()
                .chain(std::iter::once(source.number.to_string()))
        })
        .collect();
    for name in &planned {
        names.remove(&format!("@{name}"));
    }
    names.extend(
        added
            .iter()
            .filter(|source| source.sources.len() == 1 && !source.planned)
            .flat_map(|source| {
                let id = source.sources[0].clone();
                source
                    .label
                    .iter()
                    .cloned()
                    .chain(std::iter::once(source.number.to_string()))
                    .map(move |name| (format!("@{name}"), id.clone()))
            }),
    );
    for line in &mut rest {
        for word in &mut line.words {
            if let Some(id) = names.get(word.as_str()) {
                *word = id.clone();
            } else if let Some((flag, name)) = word.split_once('=')
                && let Some(id) = names.get(name)
            {
                *word = format!("{flag}={id}");
            }
        }
    }
    Ok(SourceLines {
        rest,
        added,
        refused: None,
        held: Vec::new(),
        planned,
    })
}

/// The `source add` lines of batch `command_id` that committed, each under
/// `COMMAND_ID.source-N`, added to the answer of a receipt lookup that finds
/// no transaction of the batch itself (bn-b1ei): it stopped after them.
pub(crate) fn committed_source_lines(
    store: &mut Store,
    actor: &investigation_core::header::Actor,
    command_id: &str,
    output: &mut Output,
) -> Result<(), Failure> {
    let keys: Vec<String> = (1..=MAX_LINES)
        .map(|number| format!("{command_id}.source-{number}"))
        .collect();
    let commands: Vec<(&investigation_core::header::Actor, &str)> =
        keys.iter().map(|key| (actor, key.as_str())).collect();
    let found = store.receipts(&commands)?;
    let mut listed = Vec::new();
    let mut text = Vec::new();
    for ((number, key), lookup) in (1..).zip(&keys).zip(found) {
        let investigation_store::store::ReceiptLookup::Found { receipt } = lookup else {
            continue;
        };
        let sources: Vec<String> = receipt
            .created
            .iter()
            .filter(|change| change.id.kind() == Kind::Source)
            .map(|change| change.id.to_string())
            .collect();
        text.push(format!("line {number}: {} ({key})", sources.join(", ")));
        listed.push(json!({
            "line": number,
            "sources": sources,
            "command_id": key,
            "transaction_id": receipt.transaction_id,
        }));
    }
    if !listed.is_empty() {
        output.text.push_str(&format!(
            "\nA batch under this command ID committed its source add lines, each on its own: {}. \
             Nothing else of that batch is in the journal; resend it as `{program} batch FILE --command-id \
             {command_id}` and those lines replay.",
            text.join("; "),
            program = investigation_core::PROGRAM_NAME,
        ));
        output.value["batch_sources"] = Value::Array(listed);
    }
    Ok(())
}

/// The output of a batch of only `source add` lines: the receipt of each
/// line that ran, and the lines skipped because their Source was there.
fn sources_output(sources: Vec<AddedSource>) -> Output {
    let (ran, skipped): (Vec<AddedSource>, Vec<AddedSource>) =
        sources.into_iter().partition(|source| !source.skipped());
    let planned = ran.iter().any(|source| source.planned);
    let ran_text: Vec<String> = ran.iter().map(source_text).collect();
    let mut outputs = ran.into_iter().filter_map(|source| source.output);
    let mut output = match outputs.next() {
        Some(output) => output,
        None => Output::success("unchanged", json!({}), String::new()),
    };
    let rest: Vec<Output> = outputs.collect();
    for other in &rest {
        output.text.push_str(&format!("\n{}", other.text));
    }
    let first = output.value.get("items").cloned();
    output.value["batch_sources"] = json!(
        first
            .into_iter()
            .chain(rest.iter().map(|other| other.value["items"].clone()))
            .collect::<Vec<_>>()
    );
    if planned {
        let listed: Vec<String> = ran_text;
        let at = output.text.rfind("\nNext: ").unwrap_or(output.text.len());
        output.text.insert_str(
            at,
            &format!(
                "\nSources the batch would add first{PLACEHOLDERS}: {}",
                listed.join("; ")
            ),
        );
        output.value["placeholder_ids"] = json!(true);
    }
    if !skipped.is_empty() {
        let line = format!(
            "Sources added first: {}",
            skipped
                .iter()
                .map(source_text)
                .collect::<Vec<_>>()
                .join("; ")
        );
        if output.text.is_empty() {
            output.text = line;
        } else {
            output.text.insert_str(0, &format!("{line}\n"));
        }
        output.value["skipped_sources"] = json!(
            skipped
                .iter()
                .map(|source| json!({
                    "line": source.number,
                    "label": source.label,
                    "sources": source.sources,
                }))
                .collect::<Vec<_>>()
        );
    }
    output
}

/// One `source add` line as a receipt lists it.
fn source_text(source: &AddedSource) -> String {
    let label = source
        .label
        .as_ref()
        .map_or(String::new(), |label| format!(" @{label}"));
    format!(
        "line {}{label}: {}{}",
        source.number,
        source.sources.join(", "),
        if source.skipped() {
            format!(
                " (already added under @{}; not added again)",
                source.label.as_deref().unwrap_or_default()
            )
        } else {
            String::new()
        }
    )
}

/// The `batch_sources` entries of a batch receipt.
fn sources_value(sources: &[AddedSource]) -> Value {
    Value::Array(
        sources
            .iter()
            .map(|source| {
                let mut entry = json!({
                    "line": source.number,
                    "label": source.label,
                    "sources": source.sources,
                    "command_id": source.output.as_ref().map(|output| output.value["command_id"].clone()),
                });
                if source.skipped() {
                    entry["skipped"] = json!(true);
                }
                entry
            })
            .collect(),
    )
}

/// The batch receipt with the Sources its `source add` lines committed, or,
/// in a dry run, would add.
fn with_sources(output: &mut Output, sources: &[AddedSource]) {
    if sources.is_empty() {
        return;
    }
    let text: Vec<String> = sources.iter().map(source_text).collect();
    let at = output.text.rfind("\nNext: ").unwrap_or(output.text.len());
    output.text.insert_str(
        at,
        &format!("\n{}: {}", sources_heading(sources), text.join("; ")),
    );
    output.value["batch_sources"] = sources_value(sources);
}

/// The heading of the source lines in a receipt: in a dry run, said to be a
/// plan with placeholder IDs (bn-28yx).
fn sources_heading(sources: &[AddedSource]) -> String {
    if sources.iter().any(|source| source.planned) {
        format!("Sources the batch would add first{PLACEHOLDERS}")
    } else {
        "Sources added first".to_owned()
    }
}

/// How a dry-run receipt marks its IDs (bn-28yx).
const PLACEHOLDERS: &str = " (placeholder IDs, not the real ones: the real run replaces every ID listed here with a different one; do not copy them, name items by label)";

/// The case-state lines of a receipt; a dry run's are the state its plan
/// would leave, and say so (bn-28yx).
fn state_text(text: String, preview: bool) -> String {
    match text.strip_prefix("Case now: ") {
        Some(rest) if preview => format!("Case if this batch commits: {rest}"),
        _ => text,
    }
}

/// The lines a dry run did not check, because they name a Source it plans
/// but does not add (bn-28yx): a warning each, and `unchecked_lines`.
fn with_unchecked(output: &mut Output, unchecked: &[(usize, String)], lines: &[Line]) {
    if unchecked.is_empty() {
        return;
    }
    let mut entries = Vec::new();
    let mut text = format!(
        "Not checked in this dry run: {} line(s), which the batch checks when it runs:",
        unchecked.len()
    );
    for (number, reason) in unchecked {
        let Some(line) = lines.iter().find(|line| line.number == *number) else {
            continue;
        };
        text.push_str(&format!(
            "\n  Line {} ({}): {reason}",
            line.number,
            shorten(&line.text)
        ));
        entries.push(json!({
            "line": line.number,
            "label": line.label,
            "command": line.text,
            "reason": reason,
        }));
    }
    let at = output.text.rfind("\nNext: ").unwrap_or(output.text.len());
    output.text.insert_str(at, &format!("\nWarning: {text}"));
    if let Some(warnings) = output.value["warnings"].as_array_mut() {
        warnings.push(json!(text));
    } else {
        output.value["warnings"] = json!([text]);
    }
    output.value["unchecked_lines"] = Value::Array(entries);
}

/// The receipt of a batch whose `source add` lines committed and whose other
/// lines were all refused or held back (bn-b1ei): what was written, each line
/// that was not, and the case now. It exits 8, as a batch partly written.
#[allow(clippy::too_many_arguments)]
fn sources_partial(
    store: &mut Store,
    case: Id,
    sources: Vec<AddedSource>,
    refusals: &[ErrorDetail],
    held: &[(usize, String)],
    lines: &[Line],
    mut refused: Vec<Value>,
    layout_warnings: Vec<String>,
) -> Result<Output, Failure> {
    let listed: Vec<String> = sources.iter().map(source_text).collect();
    let value = sources_value(&sources);
    let base = sources
        .into_iter()
        .find_map(|source| source.output)
        .expect("a source line committed");
    let mut output = base;
    let warning = not_written(
        refusals,
        held,
        lines,
        "Only the source add lines above are written, each in a commit of its own; their \
         labels name them as @LABEL in later lines and later batches of this case. Fix the lines below and resend only them, \
         or resend the whole batch fixed: a source add line whose label already names a Source \
         with the same file is skipped:",
    );
    let mut warnings = vec![warning];
    warnings.extend(layout_warnings);
    output.value["warnings"] = json!(warnings);
    output.value["batch_sources"] = value;
    refused.extend(held_entries(held, lines));
    refused.sort_by_key(|entry| entry["line"].as_u64());
    output.value["refused_lines"] = Value::Array(refused);
    let (state_value, state_lines) = case_state(&store.case(case)?.state);
    output.value["case_state"] = state_value;
    let mut text = format!(
        "Sources added first (committed): {}. The other lines were not written.",
        listed.join("; ")
    );
    for warning in &warnings {
        text.push_str(&format!("\nWarning: {warning}"));
    }
    text.push('\n');
    text.push_str(&state_lines);
    text.push_str("\nNext: fix the lines not written and resend only them in another batch.");
    output.text = text;
    output.exit = crate::PARTIAL_EXIT;
    Ok(output)
}

fn parse_line(
    store: &mut Store,
    case: investigation_core::identity::Id,
    line: &Line,
) -> Result<(shortcuts::ParsedShortcut, &'static str), Failure> {
    let (parsed, spec) = parse_shortcut(store, case, line)?;
    let operation = match spec.target {
        ShortcutTarget::Operation(operation) => operation,
        ShortcutTarget::Ingest => {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "source add retains a file and cannot be part of a batch. Run it first, on its \
                 own; its receipt prints the source ID the batch's observations quote.",
            ));
        }
    };
    if operation == "case.create" {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "case new opens another case and cannot be part of a batch.",
        ));
    }
    for (flag, given) in [
        ("--print-envelope", parsed.print_envelope),
        ("--dry-run", parsed.dry_run),
        ("--command-id", parsed.command_id.is_some()),
    ] {
        if given {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!("{flag} applies to the whole batch: pass it to batch, not to a line."),
            )
            .at(flag));
        }
    }
    let mut parsed = parsed;
    parsed.global.case = Some(case.to_string());
    Ok((parsed, operation))
}

fn shortcut_args(words: &[String]) -> (Vec<String>, Option<String>) {
    let words = without_program_name(words);
    let mut args = vec![PROGRAM_NAME.to_owned()];
    let mut line_case = None;
    let mut index = 0;
    while index < words.len() {
        let word = &words[index];
        let (name, inline) = match word.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_owned())),
            _ => (word.as_str(), None),
        };
        if VALUED_GLOBALS.contains(&name) {
            let value = match inline {
                Some(value) => value,
                None if words
                    .get(index + 1)
                    .is_some_and(|word| !is_actor_word(word)) =>
                {
                    index += 1;
                    words[index].clone()
                }
                None => String::new(),
            };
            if name == "--case" {
                line_case = Some(value);
            }
        } else if FLAG_GLOBALS.contains(&word.as_str()) {
        } else {
            args.push(word.clone());
        }
        index += 1;
    }
    (args, line_case)
}

fn shortcut_matches(
    root: &clap::Command,
    args: &[String],
) -> Result<clap::ArgMatches, clap::Error> {
    root.clone().try_get_matches_from(args).or_else(|error| {
        shortcuts::spread_record_values(&error, args)
            .and_then(|spread| root.clone().try_get_matches_from(spread).ok())
            .ok_or(error)
    })
}

/// A line parsed with the live command tree, and its shortcut descriptor.
fn parse_shortcut(
    store: &mut Store,
    case: investigation_core::identity::Id,
    line: &Line,
) -> Result<
    (
        shortcuts::ParsedShortcut,
        &'static investigation_core::catalog::ShortcutDescriptor,
    ),
    Failure,
> {
    let (args, line_case) = shortcut_args(&line.words);
    if let Some(selector) = line_case
        && select_case(store, Some(&selector))? != case
    {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "--case {selector} names another case; every line of a batch writes to the \
                 batch's case {case}. Run a separate batch for the other case."
            ),
        )
        .at("--case"));
    }
    let root = crate::help_teach::command_tree();
    let mut matches = match shortcut_matches(&root, &args) {
        Ok(matches) => matches,
        Err(error) => {
            let os: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
            if let Some(failure) = crate::first_use::parse_repair(&error, &root, &os) {
                return Err(failure);
            }
            let rendered = error.render().to_string();
            let mut first = rendered
                .lines()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("the line does not parse")
                .trim_start_matches("error: ")
                .to_owned();
            // The flags a line leaves out are listed below that line
            // (bn-1ane): name them.
            if first.ends_with("were not provided:") {
                let missing: Vec<&str> = rendered
                    .lines()
                    .skip_while(|line| !line.ends_with("were not provided:"))
                    .skip(1)
                    .take_while(|line| line.starts_with("  "))
                    .map(str::trim)
                    .collect();
                if !missing.is_empty() {
                    first = format!("{first} {}", missing.join(" "));
                }
            }
            return Err(Failure::new(ErrorCode::InvalidInput, first));
        }
    };
    let path = command_path(&matches);
    let parsed = shortcuts::from_matches(&mut matches).ok_or_else(|| {
        Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "`{path}` is not a write a batch holds. A batch holds the noun writes: \
                 observation, hypothesis, option, assessment, conclusion, decision, question, note \
                 and case commands. Run reads such as brief or show on their own."
            ),
        )
    })?;
    shortcuts::refuse_repeated(&parsed)?;
    let spec = shortcut_specs()
        .iter()
        .find(|spec| {
            spec.path
                .iter()
                .copied()
                .eq(parsed.path.iter().map(String::as_str))
        })
        .expect("a parsed shortcut has a descriptor");
    Ok((parsed, spec))
}

/// The subcommand words of parsed matches, for messages.
fn command_path(matches: &clap::ArgMatches) -> String {
    let mut words = Vec::new();
    let mut current = matches;
    while let Some((name, sub)) = current.subcommand() {
        words.push(name.to_owned());
        current = sub;
    }
    words.join(" ")
}

/// Suggest the @ form only for a failed ID option whose value is a known label.
fn suggest_batch_label(detail: &mut ErrorDetail, line: &Line, batch: &BatchRefs) {
    let verified_label = detail
        .actual
        .as_ref()
        .and_then(|actual| actual.get("batch_label"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    if verified_label.is_some() {
        detail.actual = None;
    }
    if !matches!(
        detail.code,
        ErrorCode::InvalidInput | ErrorCode::UnknownReference
    ) {
        return;
    }
    let Some(flag) = detail.path.as_deref() else {
        return;
    };
    let mut words = line.words.clone();
    let mut candidates = Vec::new();
    for (index, word) in words.iter().enumerate() {
        if !flag.starts_with("--") && verified_label.as_deref() == Some(word.as_str()) {
            candidates.push((index, word.as_str(), false));
        } else if word == flag {
            if let Some(value) = words.get(index + 1) {
                candidates.push((index + 1, value.as_str(), false));
            }
        } else if let Some(value) = word.strip_prefix(flag).and_then(|s| s.strip_prefix('=')) {
            candidates.push((index, value, true));
        }
    }
    let [(index, label, equals)] = candidates.as_slice() else {
        return;
    };
    let labels = batch.labels.borrow();
    let kind = labels
        .get(*label)
        .map(|(_, kind)| *kind)
        .or_else(|| batch.committed.get(*label).map(|id| id.kind()));
    if !(if flag == "--source" {
        matches!(kind, Some(Kind::Source | Kind::Artifact))
    } else {
        verified_label.as_deref() == Some(*label)
    }) {
        return;
    }
    let index = *index;
    let equals = *equals;
    let label = (*label).to_owned();
    words[index] = if equals {
        format!("{flag}=@{label}")
    } else {
        format!("@{label}")
    };
    detail.message.push_str(&format!(
        " Did you mean @{label}? Batch labels take an @ prefix."
    ));
    detail.repair = Some(Repair {
        argv: Some(words),
        schema: None,
    });
}

/// A refusal of one line, with the line named in its message.
fn at_line(mut detail: ErrorDetail, line: &Line) -> ErrorDetail {
    let resend = resend_for(&detail, line);
    detail.message = format!(
        "Line {} ({}): {}",
        line.number,
        shorten(&line.text),
        detail.message
    );
    if let Some(resend) = resend {
        detail
            .message
            .push_str(&format!("\n    Resend as: {resend}"));
    }
    // A repair naming this batch's @ items is not runnable on its own, so
    // only the line is kept.
    if detail
        .repair
        .as_ref()
        .and_then(|repair| repair.argv.as_ref())
        .is_some_and(|argv| argv.iter().any(|word| word.starts_with('@')))
    {
        detail.repair = None;
    }
    detail
}

/// A repair that is the same command, fixed, as the batch line to resend
/// (bn-1a7q).
fn resend_for(detail: &ErrorDetail, line: &Line) -> Option<String> {
    let argv = detail.repair.as_ref()?.argv.as_ref()?;
    let words = command_words(argv);
    let same = |count: usize| {
        words
            .iter()
            .take(count)
            .eq(line_words(line).iter().take(count))
    };
    if !same(2) || words.iter().any(|word| word == "--help" || word == "-h") {
        return None;
    }
    let mut resend = line
        .label
        .as_ref()
        .map(|label| format!("{label}: "))
        .unwrap_or_default();
    resend.push_str(&crate::display_argv(&words));
    Some(resend)
}

/// One `refused_lines` entry of a partial batch (bn-22op): the line, its
/// label, the command as given, why it was not written, and the line to
/// resend when the refusal names a fixed one.
fn refused_entry(line: &Line, reason: &str, resend: Option<String>) -> Value {
    json!({
        "line": line.number,
        "label": line.label,
        "command": line.text,
        "reason": reason,
        "resend": resend,
    })
}

/// A repair argv without the program name and the root options a batch
/// supplies itself.
fn command_words(argv: &[String]) -> Vec<String> {
    let argv = without_program_name(argv);
    let mut words = Vec::new();
    let mut index = 0;
    while index < argv.len() {
        let word = &argv[index];
        if word == "--actor" || VALUED_GLOBALS.contains(&word.as_str()) {
            index += 2;
            continue;
        }
        if FLAG_GLOBALS.contains(&word.as_str()) {
            index += 1;
            continue;
        }
        words.push(word.clone());
        index += 1;
    }
    words
}

/// A line copied from a single command may keep the program name.
fn without_program_name(words: &[String]) -> &[String] {
    let skip = usize::from(
        words
            .first()
            .is_some_and(|word| word == PROGRAM_NAME || word.ends_with("/investigation")),
    );
    &words[skip..]
}

/// The line's words without a program name or root options.
fn line_words(line: &Line) -> Vec<String> {
    command_words(&line.words)
}

/// The first words of a line, for a message.
fn shorten(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().take(4).collect();
    let mut short = words.join(" ");
    if text.split_whitespace().count() > 4 {
        short.push_str(" …");
    }
    short
}

/// A commit refusal, with the line of each refused operation named.
fn by_line(mut failure: Failure, line_of: &[usize], lines: &[Line]) -> (Failure, Vec<Value>) {
    let mut entries = Vec::new();
    let mut name = |detail: &mut ErrorDetail| {
        let Some(index) = detail
            .path
            .as_deref()
            .and_then(|path| path.strip_prefix("/operations/"))
            .and_then(|rest| rest.split('/').next())
            .and_then(|index| index.parse::<usize>().ok())
        else {
            return;
        };
        if detail
            .message
            .starts_with("OBSERVATION_TEXT_QUOTE_NOT_FOUND")
        {
            detail.message.push_str(
                ": the quote is not in the source's text. Name the source lines instead of \
                 copying them: --lines N or --lines N-M.",
            );
        }
        if let Some(line) = line_of
            .get(index)
            .and_then(|number| lines.iter().find(|line| line.number == *number))
        {
            entries.push(refused_entry(
                line,
                &detail.message,
                resend_for(detail, line),
            ));
            let named = at_line(detail.clone(), line);
            detail.message = named.message;
        }
    };
    name(&mut failure.error);
    for detail in &mut failure.error.additional_errors {
        name(detail);
    }
    (failure, entries)
}

/// A line's own names: its label and its line number.
fn own_names(line: &Line) -> Vec<String> {
    line.label
        .iter()
        .cloned()
        .chain(std::iter::once(line.number.to_string()))
        .collect()
}

/// The operation index an error path names, `/operations/N/...`.
fn operation_index(detail: &ErrorDetail) -> Option<usize> {
    detail
        .path
        .as_deref()?
        .strip_prefix("/operations/")?
        .split('/')
        .next()?
        .parse()
        .ok()
}

/// Operations that sum up or settle the batch's evidence: held back when
/// any other line of the batch is refused.
const SUMMARIES: &[&str] = &[
    "conclusion.create",
    "conclusion.amend",
    "conclusion.request_review",
    "conclusion.validate",
    "conclusion.disposition",
    "decision.propose",
    "decision.accept",
    "hypothesis.disposition",
    "option.disposition",
    "question.resolve",
];

const SUMMARY_REASON: &str =
    "another line in this batch was refused; resend it with the fixed lines.";

fn names_reason(name: &str) -> String {
    if name.chars().all(|c| c.is_ascii_digit()) {
        return format!(
            "it builds on line {name}, which is not written; resend it with that line."
        );
    }
    format!("it names @{name}, which is not written; resend it with that line.")
}

/// Every `{"id", "revision"}` reference in a payload.
fn revision_refs(value: &Value, out: &mut Vec<(Id, u64)>) {
    match value {
        Value::Object(map) => {
            if let (Some(id), Some(revision)) = (
                map.get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| id.parse::<Id>().ok()),
                map.get("revision").and_then(Value::as_u64),
            ) {
                out.push((id, revision));
            }
            for value in map.values() {
                revision_refs(value, out);
            }
        }
        Value::Array(items) => {
            for value in items {
                revision_refs(value, out);
            }
        }
        _ => {}
    }
}

/// Removes the lines `start` and, transitively, the lines naming their
/// items, from the operations; each dependant is held with its reason.
fn set_aside(
    start: BTreeSet<usize>,
    operations: &mut Vec<Operation>,
    line_of: &mut Vec<usize>,
    held: &mut Vec<(usize, String)>,
    unwritten_names: &mut BTreeSet<String>,
    uses: &BTreeMap<usize, BTreeSet<String>>,
    lines: &[Line],
) {
    let mut removed = start;
    for number in &removed {
        if let Some(line) = lines.iter().find(|line| line.number == *number) {
            unwritten_names.extend(own_names(line));
        }
    }
    loop {
        let more: Vec<(usize, String)> = uses
            .iter()
            .filter(|(number, _)| !removed.contains(number))
            .filter(|(number, _)| line_of.contains(number))
            .filter_map(|(number, names)| {
                names
                    .iter()
                    .find(|name| unwritten_names.contains(*name))
                    .map(|name| (*number, name.clone()))
            })
            .collect();
        if more.is_empty() {
            break;
        }
        for (number, name) in more {
            removed.insert(number);
            held.push((number, names_reason(&name)));
            if let Some(line) = lines.iter().find(|line| line.number == number) {
                unwritten_names.extend(own_names(line));
            }
        }
    }
    let kept: Vec<(Operation, usize)> = operations
        .iter()
        .cloned()
        .zip(line_of.iter().copied())
        .filter(|(_, number)| !removed.contains(number) || *number == 0)
        .collect();
    *operations = kept
        .iter()
        .map(|(operation, _)| operation.clone())
        .collect();
    *line_of = kept.iter().map(|(_, number)| *number).collect();
}

/// Holds back the summary lines still to be written, and the lines naming
/// their items.
fn hold_summaries(
    operations: &mut Vec<Operation>,
    line_of: &mut Vec<usize>,
    held: &mut Vec<(usize, String)>,
    unwritten_names: &mut BTreeSet<String>,
    uses: &BTreeMap<usize, BTreeSet<String>>,
    lines: &[Line],
) {
    let summaries: BTreeSet<usize> = operations
        .iter()
        .zip(line_of.iter())
        .filter(|(operation, number)| **number > 0 && SUMMARIES.contains(&operation.op.as_str()))
        .map(|(_, number)| *number)
        .collect();
    if summaries.is_empty() {
        return;
    }
    held.extend(
        summaries
            .iter()
            .map(|number| (*number, SUMMARY_REASON.to_owned())),
    );
    set_aside(
        summaries,
        operations,
        line_of,
        held,
        unwritten_names,
        uses,
        lines,
    );
}

/// The lines held back, each with why.
fn held_details(held: &[(usize, String)], lines: &[Line]) -> Vec<ErrorDetail> {
    let mut held = held.to_vec();
    held.sort_by_key(|(number, _)| *number);
    held.dedup_by_key(|(number, _)| *number);
    held.iter()
        .filter_map(|(number, reason)| {
            let line = lines.iter().find(|line| line.number == *number)?;
            let mut detail = Failure::new(ErrorCode::InvalidInput, reason.clone()).error;
            detail.message = format!(
                "Line {} ({}) held back: {}",
                line.number,
                shorten(&line.text),
                detail.message
            );
            Some(*detail)
        })
        .collect()
}

/// The `refused_lines` entries of the lines held back: each is resent as
/// given, with the line it waits for.
fn held_entries(held: &[(usize, String)], lines: &[Line]) -> Vec<Value> {
    let mut held = held.to_vec();
    held.sort_by_key(|(number, _)| *number);
    held.dedup_by_key(|(number, _)| *number);
    held.iter()
        .filter_map(|(number, reason)| {
            let line = lines.iter().find(|line| line.number == *number)?;
            Some(refused_entry(
                line,
                &format!("held back: {reason}"),
                Some(line.text.clone()),
            ))
        })
        .collect()
}

/// A failure of the batch's own transaction that names no line, after its
/// `source add` lines committed: the message says which (bn-b1ei).
fn with_committed_sources(mut failure: Failure, sources: &[AddedSource]) -> Failure {
    let written: Vec<String> = sources
        .iter()
        .filter(|source| !source.skipped())
        .map(source_text)
        .collect();
    if !written.is_empty() {
        failure.error.message.push_str(&format!(
            " The batch's source add lines were committed before it: {}; later lines and later \
             batches name them as @LABEL.",
            written.join("; ")
        ));
    }
    failure
}

/// The refusal of a batch that wrote nothing.
fn refusal(
    store: &Store,
    details: Vec<ErrorDetail>,
    held: &[(usize, String)],
    lines: &[Line],
) -> Failure {
    let mut details = details;
    details.extend(held_details(held, lines));
    let first = details.remove(0);
    let mut failure = Failure::new(first.code, first.message.clone());
    *failure.error = first;
    failure.error.additional_errors = details;
    failure.error.message.push_str(&format!(
        "\nNothing was written. Fix the lines named here and resend only them{}.",
        if held.is_empty() {
            ""
        } else {
            " with the lines held back"
        }
    ));
    with_workspace_repair(store.workspace(), failure)
}

const WRITTEN: &str = "The other lines are written; later lines and later batches name them as @LABEL. Fix \
                       these and resend only them:";

/// The receipt warning of a batch that wrote some lines and not others.
fn not_written(
    refusals: &[ErrorDetail],
    held: &[(usize, String)],
    lines: &[Line],
    written: &str,
) -> String {
    let mut text = format!(
        "Not written: {} line(s). {written}",
        refusals.len() + held_details(held, lines).len()
    );
    for detail in refusals.iter().chain(held_details(held, lines).iter()) {
        text.push_str("\n  ");
        text.push_str(&detail.message);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_split_like_a_shell_without_expansion() {
        assert_eq!(
            split_words(r#"observation add 'It''s "fine"' --quote "a \"b\" \$c" x\ y"#).unwrap(),
            [
                "observation",
                "add",
                "Its \"fine\"",
                "--quote",
                "a \"b\" $c",
                "x y"
            ]
        );
        assert!(split_words("observation add 'open").is_err());
    }

    #[test]
    fn labels_and_continuations() {
        let lines =
            lines("# setup\n\no1: observation add 'A' \\\n  --source s\nhypothesis add 'H'\n")
                .unwrap()
                .0;
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].label.as_deref(), Some("o1"));
        assert_eq!(lines[0].words, ["observation", "add", "A", "--source", "s"]);
        assert_eq!(lines[1].label, None);
        assert_eq!(lines[1].number, 2);
        // A statement with a colon is not a label.
        assert_eq!(split_label("note add 'Check: later'").0, None);
    }
}
