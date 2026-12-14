//! A refused `case close` lists every step left, at once (bn-1ane).
//!
//! The core refuses a close at its first blocker: an open question, then on
//! the next attempt the retrospective. The refusal here keeps the core's
//! reason and adds the case's finishing steps (ADR 0031) that come before
//! the close, in order, each with its commands and the case's real IDs, and
//! one finishing batch that takes them all, so a caller fixes everything in
//! one pass. The JSON carries the same steps in `error.expected`.

use investigation_core::{
    finishing::{FinishingCommand, FinishingStep, FinishingStepKind, case_finishing_steps},
    identity::Id,
    wire::{ErrorCode, Failure, Repair},
};
use investigation_store::store::Store;
use serde_json::{Value, json};

use crate::{display_argv, selection::workspace_argv, shortcuts::ParsedShortcut};

/// The key of `error.expected` that holds the steps; the text renderer
/// prints the message, which lists them, and not the JSON again.
pub(crate) const STEPS_KEY: &str = "finishing_steps";

/// Steps whose absence the close itself refuses; the others are the
/// finishing path the close does not check.
fn close_needs(step: FinishingStepKind) -> bool {
    matches!(
        step,
        FinishingStepKind::QuestionOpen | FinishingStepKind::RetrospectiveMissing
    )
}

/// `failure`, a refusal of `case close` on `case`, with the finishing steps
/// left before the close. Other refusals, and a case with no step left
/// before the close, keep the core's refusal as it is.
pub(crate) fn with_finishing(
    store: &mut Store,
    case: Id,
    given: &ParsedShortcut,
    mut failure: Failure,
) -> Failure {
    if !matches!(
        failure.error.code,
        ErrorCode::GateFailed | ErrorCode::RetrospectiveRequired | ErrorCode::RetrospectiveStale
    ) {
        return failure;
    }
    let Ok(replay) = store.case(case) else {
        return failure;
    };
    let Ok(mut finishing) = case_finishing_steps(&replay.state, case) else {
        return failure;
    };
    crate::review_routes::for_declared_session(
        &mut finishing,
        &replay.state,
        &replay,
        &given.global,
    );
    let before: Vec<&FinishingStep> = finishing
        .steps
        .iter()
        .filter(|step| step.step != FinishingStepKind::CaseNotClosed)
        .collect();
    if before.is_empty() {
        return failure;
    }
    let close = finishing
        .steps
        .iter()
        .find(|step| step.step == FinishingStepKind::CaseNotClosed);
    let mut case_argv = workspace_argv(store.workspace());
    case_argv.extend(["--case".to_owned(), case.to_string()]);
    let full = |command: &FinishingCommand| {
        let mut argv = case_argv.clone();
        argv.extend(command.args.iter().cloned());
        argv
    };

    let needed: Vec<String> = before
        .iter()
        .filter(|step| close_needs(step.step))
        .map(|step| step.position.to_string())
        .collect();
    let mut text = format!(
        "\n{} step{} left before the close, in order{}:",
        before.len(),
        if before.len() == 1 { " is" } else { "s are" },
        match needed.as_slice() {
            [] => String::new(),
            [one] => format!("; the close itself needs step {one}"),
            many => format!("; the close itself needs steps {}", many.join(", ")),
        }
    );
    for step in &before {
        text.push_str(&format!("\n{}. {}", step.position, step.summary));
        for command in &step.commands {
            text.push_str(&format!("\n   Run: {}", display_argv(&full(command))));
        }
        if let Some(routes) = &step.review_routes {
            let routes = crate::review_routes::routes_json(routes, &full);
            text.push('\n');
            text.push_str(crate::review_routes::routes_text(&routes, "   ").trim_end_matches('\n'));
        }
    }
    let lines = batch_lines(&before, close.map(|step| close_words(step, given)));
    let mut batch_argv = case_argv.clone();
    batch_argv.extend(["batch".to_owned(), "FILE".to_owned()]);
    text.push_str(&format!(
        "\nOr take every step and the close in one batch: write these lines to FILE, put your \
         own words in place of each word in capitals, and run {}\n{}",
        display_argv(&batch_argv),
        lines
            .iter()
            .map(|line| format!("  {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    ));
    let steps: Vec<Value> = before
        .iter()
        .map(|step| {
            let mut value = json!({
                "position": step.position,
                "step": step.step,
                "close_needs": close_needs(step.step),
                "summary": step.summary,
                "commands": step.commands.iter().map(&full).collect::<Vec<_>>(),
            });
            if let Some(routes) = &step.review_routes {
                value["review_routes"] = crate::review_routes::routes_json(routes, &full);
            }
            value
        })
        .collect();
    let mut expected = json!({
        STEPS_KEY: steps,
        "finishing_batch": lines,
        "batch_argv": batch_argv,
    });
    if let Some(refused) = failure.error.expected.take() {
        expected["refusal_expected"] = refused;
    }
    failure.error.expected = Some(expected);
    // The repair is the first step now, not the draft.
    failure.error.message = failure
        .error
        .message
        .replace("; the repair drafts a Retrospective.", ".");
    failure.error.message.push_str(&text);
    // The first step's first command is the repair; the message lists the
    // rest.
    if let Some(command) = before.first().and_then(|step| step.commands.first()) {
        failure.error.repair = Some(Repair {
            argv: Some(full(command)),
            schema: failure.error.repair.take().and_then(|repair| repair.schema),
        });
    }
    failure
}

/// The close's words: the finishing close command with the caller's own
/// outcome and reason in place of its placeholders.
fn close_words(step: &FinishingStep, given: &ParsedShortcut) -> Vec<String> {
    let mut words = step
        .commands
        .first()
        .map(|command| command.args.clone())
        .unwrap_or_default();
    for (flag, key) in [("--outcome", "outcome"), ("--reason", "reason")] {
        if let (Some(at), Some(value)) = (
            words.iter().position(|word| word == flag),
            given.values.get(key),
        ) && at + 1 < words.len()
        {
            words[at + 1] = value.clone();
        }
    }
    words
}

/// One batch line per write command of `steps`, then the close. A review
/// line gets a label that the validation after it cites in place of
/// `REV_ID`; a retrospective line gets one the close cites in place of
/// `RETRO_ID`. Commands that only read (`retrospective draft`) stay out.
fn batch_lines(steps: &[&FinishingStep], close: Option<Vec<String>>) -> Vec<String> {
    use investigation_core::finishing::{RETRO_ID, REV_ID};
    let mut lines = Vec::new();
    let mut reviews = 0;
    let mut review = None;
    let mut retrospective = None;
    let words = steps
        .iter()
        .flat_map(|step| step.commands.iter().map(|command| command.args.clone()))
        .chain(close);
    for mut words in words {
        if words.starts_with(&["retrospective".to_owned(), "draft".to_owned()]) {
            continue;
        }
        for word in &mut words {
            if word == REV_ID
                && let Some(label) = &review
            {
                *word = format!("@{label}");
            } else if word == RETRO_ID
                && let Some(label) = &retrospective
            {
                *word = format!("@{label}");
            }
        }
        let label = if words.starts_with(&["review".to_owned(), "submit".to_owned()]) {
            reviews += 1;
            let label = format!("v{reviews}");
            review = Some(label.clone());
            Some(label)
        } else if words.starts_with(&["retrospective".to_owned(), "record".to_owned()]) {
            retrospective = Some("r1".to_owned());
            retrospective.clone()
        } else {
            None
        };
        lines.push(format_batch_line(&words, label.as_deref()));
    }
    lines
}

pub(crate) fn format_batch_line(words: &[String], label: Option<&str>) -> String {
    // A batch item reads as `@LABEL`, unquoted.
    let line = words
        .iter()
        .map(|word| {
            if word.starts_with('@') {
                word.clone()
            } else {
                display_argv(std::slice::from_ref(word))
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    match label {
        Some(label) => format!("{label}: {line}"),
        None => line,
    }
}
