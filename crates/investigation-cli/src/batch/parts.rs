//! A batch that runs as ordered transactions (bn-1ane, ADR 0032).
//!
//! The core revises only a committed record: a revision names the exact
//! revision it replaces, IDs are minted at commit, and a review binds to its
//! subject's committed basis (read set and basis digest). So a line that
//! revises or reviews what an earlier line of the same batch writes needs
//! that line committed first. The batch then splits itself, before writing
//! anything, at each such line: part 1 is the lines before the first split,
//! and so on. Each part is one transaction, written whole or not at all,
//! under the batch's command ID (part 1) or `COMMAND_ID.part-N`. The first
//! part refused stops the batch; the parts before it stay committed, and a
//! fixed resend with the same `--command-id` replays them by their command
//! IDs and continues. `--atomic` and `--print-envelope` take one
//! transaction, so a batch that needs parts is refused with them before
//! anything is written. A dry run checks part 1 and lists the later lines as
//! not checked.
//!
//! The split points are found from the lines' words, before any is built,
//! so a resend finds the same parts.

use std::collections::BTreeMap;

use investigation_core::{
    identity::Id,
    wire::{ErrorCode, Failure},
};
use investigation_store::{Store, store::ReceiptLookup};
use serde_json::{Value, json};

use super::{
    AddedSource, CREATES, Line, PartContext, parse_shortcut, shorten, with_unchecked, write_part,
};
use crate::{Output, shortcuts};

/// One transaction of a batch: the lines it holds, by index into the batch's
/// lines, and why it starts where it does (none for part 1).
pub(super) struct Part {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) why: Option<String>,
}

/// Operations that read the committed state of the record they name first,
/// so that record cannot be one an earlier line of the same transaction
/// writes.
fn reads_committed_target(operation: &str) -> bool {
    shortcuts::REVISES.contains(&operation) || operation == "review.submit"
}

/// What the lines of the current part write so far.
#[derive(Default)]
struct Written {
    /// Names (label, line number) of the items the part's lines create,
    /// with the line that creates each.
    created: BTreeMap<String, usize>,
    /// The target words of the records the part's lines revise, with the
    /// line that revises each.
    revised: BTreeMap<String, usize>,
    /// The part's operations so far.
    operations: Vec<&'static str>,
}

/// The batch's parts. A batch with no line that needs an earlier one
/// committed is one part, and runs as before.
pub(super) fn split(store: &mut Store, case: Id, lines: &[Line]) -> Vec<Part> {
    let committed: BTreeMap<String, Id> = store
        .case(case)
        .map(|replay| shortcuts::case_labels(&replay))
        .unwrap_or_default();
    // A target as a word: a committed `@LABEL` is its record's ID.
    let target_word = |word: &str| -> String {
        word.strip_prefix('@')
            .and_then(|name| committed.get(name))
            .map_or_else(|| word.to_owned(), Id::to_string)
    };
    let mut parts = vec![Part {
        start: 0,
        end: 0,
        why: None,
    }];
    let mut written = Written::default();
    for (index, line) in lines.iter().enumerate() {
        let Ok((parsed, spec)) = parse_shortcut(store, case, line) else {
            // Its part refuses it; a line that names its items is held.
            continue;
        };
        let investigation_core::catalog::ShortcutTarget::Operation(operation) = spec.target else {
            continue;
        };
        let target = spec
            .arguments
            .iter()
            .find(|argument| argument.positional)
            .and_then(|argument| parsed.values.get(argument.id))
            .cloned();
        let number = line.number;
        let why = match (&target, operation) {
            (Some(target), _)
                if reads_committed_target(operation)
                    && target
                        .strip_prefix('@')
                        .is_some_and(|name| written.created.contains_key(name)) =>
            {
                let by = written.created[&target[1..]];
                Some(format!(
                    "line {number} ({}) names {target}, which line {by} of this batch creates; \
                     it revises or reviews a committed record",
                    shorten(&line.text)
                ))
            }
            (Some(target), "review.submit")
                if written.revised.contains_key(&target_word(target)) =>
            {
                let by = written.revised[&target_word(target)];
                Some(format!(
                    "line {number} ({}) reviews {target} at its committed basis, which line \
                     {by} of this batch revises",
                    shorten(&line.text)
                ))
            }
            (_, "retrospective.record")
                if written
                    .operations
                    .iter()
                    .any(|operation| *operation != "question.resolve") =>
            {
                Some(format!(
                    "line {number} ({}) records the retrospective against the committed process \
                     digest, which the lines before it change",
                    shorten(&line.text)
                ))
            }
            (_, "case.close")
                if parsed.values.contains_key("answer")
                    && written.operations.iter().any(|operation| {
                        !matches!(*operation, "question.resolve" | "retrospective.record")
                    }) =>
            {
                Some(format!(
                    "line {number} ({}) answers the question with the committed validated \
                     answers, which the lines before it change",
                    shorten(&line.text)
                ))
            }
            _ => None,
        };
        if let Some(why) = why {
            parts.last_mut().expect("a part").end = index;
            parts.push(Part {
                start: index,
                end: index,
                why: Some(why),
            });
            written = Written::default();
        }
        if CREATES.iter().any(|(op, _)| *op == operation) {
            if let Some(label) = &line.label {
                written.created.insert(label.clone(), number);
            }
            written.created.insert(number.to_string(), number);
        }
        if let Some(target) = &target
            && shortcuts::REVISES.contains(&operation)
        {
            written.revised.insert(target_word(target), number);
        }
        written.operations.push(operation);
    }
    parts.last_mut().expect("a part").end = lines.len();
    parts
}

/// The line numbers of `part`, as a receipt names them.
fn span(part: &Part, lines: &[Line]) -> String {
    let first = lines[part.start].number;
    let last = lines[part.end - 1].number;
    if first == last {
        format!("line {first}")
    } else {
        format!("lines {first}–{last}")
    }
}

/// The command ID of part `index` (0-based): the batch's for part 1.
fn part_command_id(command_id: &str, index: usize) -> String {
    if index == 0 {
        command_id.to_owned()
    } else {
        format!("{command_id}.part-{}", index + 1)
    }
}

/// What a committed part wrote, for the receipt.
struct Committed {
    span: String,
    command_id: String,
    transaction_id: String,
    why: Option<String>,
    replayed: bool,
    /// Each record written, `ID revision N`.
    records: Vec<String>,
    warnings: Vec<String>,
    /// Labels and line numbers of the items created, with their IDs.
    items: BTreeMap<String, String>,
}

impl Committed {
    fn value(&self, number: usize) -> Value {
        json!({
            "part": number,
            "lines": self.span,
            "command_id": self.command_id,
            "transaction_id": self.transaction_id,
            "split_because": self.why,
            "replayed": self.replayed,
            "items": self.items,
            "warnings": self.warnings,
        })
    }

    fn text(&self, number: usize) -> String {
        let mut text = format!(
            "  part {number}, {}: {} ({}){}",
            self.span,
            self.transaction_id,
            self.command_id,
            if self.replayed {
                ", committed earlier; replayed"
            } else {
                ""
            }
        );
        if let Some(why) = &self.why {
            text.push_str(&format!("\n    new transaction because {why}"));
        }
        if !self.records.is_empty() {
            text.push_str(&format!("\n    wrote {}", self.records.join(", ")));
        }
        for warning in &self.warnings {
            text.push_str(&format!("\n    Warning: {warning}"));
        }
        text
    }

    fn from_receipt(
        receipt: &investigation_core::wire::Receipt,
        span: String,
        why: Option<String>,
        replayed: bool,
    ) -> Self {
        let items = receipt
            .created
            .iter()
            .filter_map(|change| {
                let name = change.client_ref.as_deref()?.strip_prefix("batch-")?;
                let name = name.strip_prefix("line-").unwrap_or(name);
                Some((name.to_owned(), change.id.to_string()))
            })
            .collect();
        Self {
            span,
            command_id: receipt.command_id.clone(),
            transaction_id: receipt.transaction_id.to_string(),
            why,
            replayed,
            records: receipt
                .created
                .iter()
                .chain(&receipt.updated)
                .map(|change| format!("{} revision {}", change.id, change.revision))
                .collect(),
            warnings: receipt.warnings.clone(),
            items,
        }
    }
}

/// Run `parts` of `lines` in order; see the module documentation.
pub(super) fn run(
    store: &mut Store,
    context: PartContext<'_>,
    parts: Vec<Part>,
    lines: Vec<Line>,
    sources: Vec<AddedSource>,
    layout_warnings: Vec<String>,
) -> Result<Output, Failure> {
    let count = parts.len();
    let first_split = &parts[1];
    let split_line = lines[first_split.start].number;
    let why = first_split.why.clone().unwrap_or_default();
    for (flag, given) in [
        ("--atomic", context.atomic),
        ("--print-envelope", context.print_envelope),
    ] {
        if given {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "This batch needs {count} transactions, in order: {why}. {flag} takes one \
                     transaction, so nothing was written. Leave out {flag} to let the batch \
                     write its parts in order, each whole or not at all, or send the lines \
                     before line {split_line} as one batch and the rest after it."
                ),
            )
            .at(format!("line {split_line}")));
        }
    }
    // A dry run checks part 1; the later parts read what it commits.
    if context.preview {
        let first = &parts[0];
        let unchecked: Vec<(usize, String)> = parts
            .iter()
            .enumerate()
            .skip(1)
            .flat_map(|(index, part)| {
                lines[part.start..part.end].iter().map(move |line| {
                    (
                        line.number,
                        format!(
                            "it is in part {} of {count} of this batch, which runs after the \
                             part before it commits; a dry run checks part 1 only.",
                            index + 1
                        ),
                    )
                })
            })
            .collect();
        let part_lines = lines[first.start..first.end].to_vec();
        let mut output = write_part(store, context, part_lines, sources, layout_warnings)?;
        output.value["parts"] = json!({"count": count, "checked": 1, "split_because": why});
        with_unchecked(&mut output, &unchecked, &lines);
        return Ok(output);
    }
    let PartContext {
        global,
        case,
        actor,
        command_id,
        generated,
        print_envelope,
        announce,
        atomic: _,
        concise,
        preview,
        sources_written,
        planned,
        earlier_lines: _,
    } = context;
    let mut committed: Vec<Committed> = Vec::new();
    let mut earlier_lines: BTreeMap<String, Id> = BTreeMap::new();
    let mut sources = Some(sources);
    let mut layout_warnings = Some(layout_warnings);
    let mut last: Option<Output> = None;
    // Part 1's `source add` lines, as its receipt lists them.
    let mut sources_text: Option<String> = None;
    let mut sources_value: Option<Value> = None;
    for (index, part) in parts.iter().enumerate() {
        let key = part_command_id(&command_id, index);
        let part_lines = lines[part.start..part.end].to_vec();
        // A resend replays a committed part by its command ID, unbuilt: the
        // later parts changed what it read.
        if let ReceiptLookup::Found { receipt } = store.receipt(actor, &key)? {
            remember_lines(&receipt, &mut earlier_lines);
            committed.push(Committed::from_receipt(
                &receipt,
                span(part, &lines),
                part.why.clone(),
                true,
            ));
            continue;
        }
        let part_context = PartContext {
            global,
            case,
            actor,
            command_id: key.clone(),
            generated,
            print_envelope,
            announce: announce && index == 0,
            atomic: true,
            concise,
            preview,
            sources_written: sources_written && index == 0,
            planned: planned.clone(),
            earlier_lines: earlier_lines.clone(),
        };
        let written = write_part(
            store,
            part_context,
            part_lines,
            sources.take().unwrap_or_default(),
            layout_warnings.take().unwrap_or_default(),
        );
        let refused = match written {
            Ok(output) if output.exit != crate::PARTIAL_EXIT => {
                let receipt: investigation_core::wire::Receipt =
                    serde_json::from_value(receipt_part(&output.value)).map_err(|error| {
                        Failure::new(
                            ErrorCode::IntegrityFailure,
                            format!("A batch part's receipt did not read back: {error}"),
                        )
                    })?;
                remember_lines(&receipt, &mut earlier_lines);
                committed.push(Committed::from_receipt(
                    &receipt,
                    span(part, &lines),
                    part.why.clone(),
                    false,
                ));
                if index == 0 {
                    sources_text = output
                        .text
                        .lines()
                        .find(|line| line.starts_with("Sources added first"))
                        .map(str::to_owned);
                    sources_value = output.value.get("batch_sources").cloned();
                }
                last = Some(output);
                if index + 1 < count {
                    investigation_store::test_pause::pause_at(&format!(
                        "{}_{}",
                        investigation_store::test_pause::BATCH_PART_COMMITTED,
                        index + 1
                    ));
                }
                continue;
            }
            // Part 1's source lines committed and the part was refused.
            Ok(output) => Err(output),
            Err(failure) => Ok(failure),
        };
        if committed.is_empty() {
            // Nothing of the batch's own lines is written.
            return match refused {
                Ok(mut failure) => {
                    failure.error.message.push_str(&format!(
                        "\nThis batch runs as {count} transactions; part 1 ({}) was refused, so \
                         the lines after it were not checked.",
                        span(part, &lines)
                    ));
                    Err(failure)
                }
                Err(output) => Ok(output),
            };
        }
        return partly_written(
            store,
            case,
            &committed,
            index,
            &parts,
            &lines,
            refused,
            &command_id,
        );
    }
    let mut output = match last {
        Some(output) => output,
        // Every part was committed before: the replay's receipt is the case
        // now.
        None => replayed_output(store, case)?,
    };
    let summary: Vec<String> = committed
        .iter()
        .enumerate()
        .map(|(index, part)| part.text(index + 1))
        .collect();
    // The parts list each one's records and warnings; the last part's own
    // receipt lines give way to the batch's items and the case state.
    let state_at = ["\nCase now: ", "\nCase if this batch commits: "]
        .iter()
        .filter_map(|heading| output.text.find(heading))
        .min();
    let rest = match state_at {
        Some(at) => output.text[at + 1..].to_owned(),
        None => output.text.clone(),
    };
    let items_text: Vec<String> = committed
        .iter()
        .flat_map(|part| part.items.iter())
        .filter(|(name, _)| !name.chars().all(|c| c.is_ascii_digit()))
        .map(|(name, id)| format!("@{name} {id}"))
        .collect();
    let earlier = super::earlier_labels(store, case, |name| {
        committed
            .iter()
            .any(|part| part.items.iter().any(|(item, _)| item == name))
            || lines.iter().any(|line| line.label.as_deref() == Some(name))
    });
    output.text = format!(
        "Written as {count} transactions, in order:\n{}{}{}{}\n{rest}",
        summary.join("\n"),
        sources_text
            .map(|text| format!("\n{text}"))
            .unwrap_or_default(),
        if items_text.is_empty() {
            String::new()
        } else {
            format!("\n{}", super::wrapped("Items:", &items_text))
        },
        earlier
            .as_ref()
            .map(|(line, _)| format!("\n{line}"))
            .unwrap_or_default(),
    );
    if let Some((_, value)) = earlier {
        output.value["earlier_labels"] = value;
    }
    output.value["parts"] = Value::Array(
        committed
            .iter()
            .enumerate()
            .map(|(index, part)| part.value(index + 1))
            .collect(),
    );
    let mut items = serde_json::Map::new();
    for part in &committed {
        for (name, id) in &part.items {
            items.insert(name.clone(), json!(id));
        }
    }
    if !items.is_empty() {
        output.value["items"] = Value::Object(items);
    }
    if let Some(sources) = sources_value {
        output.value["batch_sources"] = sources;
    }
    Ok(output)
}

/// The receipt fields of a batch output's JSON, without the batch's own.
fn receipt_part(value: &Value) -> Value {
    let mut receipt = value.clone();
    if let Some(fields) = receipt.as_object_mut() {
        let known = [
            "schema_version",
            "ok",
            "result",
            "command_id",
            "transaction_id",
            "snapshot",
            "created",
            "updated",
            "artifacts",
            "observation_checks",
            "projection",
            "warnings",
            "next",
            "attribution",
        ];
        fields.retain(|key, _| known.contains(&key.as_str()));
    }
    receipt
}

/// `@N` of a committed part's lines, for the parts after it.
fn remember_lines(
    receipt: &investigation_core::wire::Receipt,
    earlier_lines: &mut BTreeMap<String, Id>,
) {
    for change in &receipt.created {
        if let Some(number) = change
            .client_ref
            .as_deref()
            .and_then(|client_ref| client_ref.strip_prefix("batch-line-"))
        {
            earlier_lines.insert(number.to_owned(), change.id);
        }
    }
}

/// The receipt of a resend whose every part was committed before: the case
/// state now.
fn replayed_output(store: &mut Store, case: Id) -> Result<Output, Failure> {
    let (state_value, state_lines) = super::case_state(&store.case(case)?.state);
    Ok(Output::success(
        "already_committed",
        json!({"case_state": state_value}),
        state_lines,
    ))
}

/// The receipt of a batch whose parts before `refused_at` committed and
/// whose part `refused_at` was refused: exit 8, what each committed part
/// wrote, the refusal, and every line not written.
#[allow(clippy::too_many_arguments)]
fn partly_written(
    store: &mut Store,
    case: Id,
    committed: &[Committed],
    refused_at: usize,
    parts: &[Part],
    lines: &[Line],
    refused: Result<Failure, Output>,
    command_id: &str,
) -> Result<Output, Failure> {
    let part = &parts[refused_at];
    let (reason, details) = match &refused {
        Ok(failure) => {
            // The part wrote nothing; the batch's own words say what to
            // resend.
            let message = failure
                .error
                .message
                .split("\nNothing was written.")
                .next()
                .unwrap_or_default()
                .to_owned();
            let mut details = vec![message];
            details.extend(
                failure
                    .error
                    .additional_errors
                    .iter()
                    .map(|detail| detail.message.clone()),
            );
            (failure.error.message.clone(), details)
        }
        Err(output) => {
            let text = output.text.clone();
            (text.clone(), vec![text])
        }
    };
    let not_written: Vec<Value> = lines
        .iter()
        .enumerate()
        .skip(part.start)
        .map(|(at, line)| {
            let in_part = parts
                .iter()
                .position(|candidate| (candidate.start..candidate.end).contains(&at))
                .unwrap_or(refused_at);
            json!({
                "line": line.number,
                "label": line.label,
                "command": line.text,
                "reason": if in_part == refused_at {
                    format!("part {} was refused", refused_at + 1)
                } else {
                    format!("part {} runs after part {}, which was refused", in_part + 1, refused_at + 1)
                },
                "resend": line.text,
            })
        })
        .collect();
    let summary: Vec<String> = committed
        .iter()
        .enumerate()
        .map(|(index, part)| part.text(index + 1))
        .collect();
    let (state_value, state_lines) = super::case_state(&store.case(case)?.state);
    let first_unwritten = lines[part.start].number;
    let text = format!(
        "Written in parts: {} of {} committed:\n{}\n{state_lines}\nPart {} ({}) was refused, so lines \
         {first_unwritten}–{} are not written:\n{}\nNext: fix the refused lines \
         and resend the whole batch as `{program} batch FIXED_FILE --command-id {command_id}` (the fixed file has other content, so name the key): the committed parts replay \
         by their command IDs and the batch continues at part {}.",
        committed.len(),
        parts.len(),
        summary.join("\n"),
        refused_at + 1,
        span(part, lines),
        lines.last().map_or(first_unwritten, |line| line.number),
        details
            .iter()
            .map(|detail| format!("  {}", detail.replace('\n', "\n  ")))
            .collect::<Vec<_>>()
            .join("\n"),
        refused_at + 1,
        program = investigation_core::PROGRAM_NAME,
    );
    let mut output = Output::success(
        "partially_committed",
        json!({
            "parts": committed
                .iter()
                .enumerate()
                .map(|(index, part)| part.value(index + 1))
                .collect::<Vec<_>>(),
            "refused_part": refused_at + 1,
            "refusal": reason,
            "refused_lines": not_written,
            "case_state": state_value,
            "resend_command_id": command_id,
        }),
        text,
    );
    output.exit = crate::PARTIAL_EXIT;
    Ok(output)
}
