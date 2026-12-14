//! Read-only finishing plan and editable batch for the final, reviewed steps.

use std::{collections::BTreeSet, fmt::Write as _};

use investigation_core::{
    finishing::{
        FinishingCommand, FinishingStatus, FinishingStepKind, FinishingSteps, RETRO_ID,
        case_finishing_steps,
    },
    wire::Failure,
};
use investigation_store::Store;
use serde::Serialize;
use serde_json::json;

use crate::{
    Global, Output,
    close_refusal::format_batch_line,
    display_argv, next,
    selection::{select_case, workspace_argv},
};

pub(crate) const AFTER_HELP: &str = "\
Reads the current finishing plan. Once review and other prerequisites are
settled, it prints an editable batch for the remaining question resolution,
retrospective and close steps that can run together. Save the lines to
finish.txt, add your own values, then run the printed atomic dry run and apply
commands. With --format json, use batch_template.lines and the provided argv.
If work remains, follow the listed steps. If closed, follow the report steps.

Example:
  investigation --workspace ./casework case finish";

#[derive(Serialize)]
struct BatchTemplate {
    file: &'static str,
    lines: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    retrospective_draft_argv: Option<Vec<String>>,
    dry_run_argv: Vec<String>,
    apply_argv: Vec<String>,
}

pub(crate) fn run(store: &mut Store, global: &Global) -> Result<Output, Failure> {
    let case = select_case(store, global.case.as_deref())?;
    let mut argv = workspace_argv(store.workspace());
    argv.extend(["--case".into(), case.to_string()]);
    let replay = store.case(case)?;
    let mut plan = case_finishing_steps(&replay.state, case)?;
    crate::review_routes::for_declared_session(&mut plan, &replay.state, &replay, global);
    let finishing = next::finishing_json(&plan, &argv);
    let mut write_argv = argv.clone();
    if let Some(actor) = &global.actor {
        write_argv.extend(["--actor".into(), actor.to_string()]);
    }
    if let Some(session) = &global.session {
        write_argv.extend(["--session".into(), session.to_string()]);
    }
    let paused = replay
        .state
        .current(case)
        .is_some_and(|record| record.body["lifecycle"] == "paused");
    let template = if paused {
        None
    } else {
        batch_template(&plan, &write_argv)
    };
    let mut text = format!("{case}  snapshot {}\n", replay.snapshot.sequence);
    let mut value = json!({
        "case_id": case,
        "snapshot": replay.snapshot,
        "finishing": finishing,
        "advice": [],
    });

    let status = match (plan.status, template) {
        _ if paused => {
            let reopen = with_args(&write_argv, &["case", "reopen", "--reason", ""]);
            let close_help = with_args(&argv, &["case", "close", "--help"]);
            let _ = writeln!(
                text,
                "Paused. To resume, fill the reason in {}",
                display_argv(&reopen)
            );
            let _ = writeln!(
                text,
                "To close while paused, see {}",
                display_argv(&close_help)
            );
            value["reopen_template_argv"] = json!(reopen);
            value["close_help_argv"] = json!(close_help);
            "paused"
        }
        (FinishingStatus::Final, _) => {
            text.push_str("Closed.\n");
            if let Some(report) = next::report_step(&replay.state, case, &argv) {
                if let Some(reason) = report["reason"].as_str() {
                    let _ = writeln!(text, "{reason}");
                }
                for step in report["steps"].as_array().into_iter().flatten() {
                    let command: Vec<String> = serde_json::from_value(step["argv"].clone())
                        .expect("report step contains argv");
                    let _ = writeln!(text, "  {}", display_argv(&command));
                }
                value["report_step"] = report;
            } else {
                let report = with_args(&argv, &["report"]);
                let _ = writeln!(text, "Read the report with {}", display_argv(&report));
                value["report_argv"] = json!(report);
            }
            "closed"
        }
        (FinishingStatus::NoAnswer, _) => {
            let next = with_args(&argv, &["next"]);
            let _ = writeln!(text, "No recorded answer. Run {}", display_argv(&next));
            value["next_argv"] = json!(next);
            let close_help = with_args(&argv, &["case", "close", "--help"]);
            let _ = writeln!(
                text,
                "For an unresolved outcome, see {}",
                display_argv(&close_help)
            );
            value["close_help_argv"] = json!(close_help);
            "no_answer"
        }
        (_, Some(template)) => {
            if let Some(draft) = &template.retrospective_draft_argv {
                let _ = writeln!(text, "Read the process digest: {}", display_argv(draft));
            }
            let _ = writeln!(
                text,
                "Save these lines to {} and fill every blank value:",
                template.file
            );
            for line in &template.lines {
                let _ = writeln!(text, "{line}");
            }
            let _ = writeln!(text, "Dry run: {}", display_argv(&template.dry_run_argv));
            let _ = writeln!(
                text,
                "Apply after a successful dry run: {}",
                display_argv(&template.apply_argv)
            );
            value["batch_template"] = json!(template);
            "template"
        }
        (status, None) => {
            if status == FinishingStatus::Reopen {
                text.push_str("Closed. Changes since closure call for review.\n");
            } else {
                text.push_str("Work remains before drafting a closing batch.\n");
            }
            text.push_str("Fill the placeholders in any suggested commands before running them.\n");
            let full = with_args(&argv, &["case", "finish", "--format", "json"]);
            text.push_str(&next::finishing_text(
                &plan,
                &finishing,
                &BTreeSet::new(),
                Some(&display_argv(&full)),
                2,
            ));
            "blocked"
        }
    };
    value["status"] = json!(status);
    Ok(Output::success("case_finish", value, text))
}

fn with_args(base: &[String], args: &[&str]) -> Vec<String> {
    base.iter()
        .cloned()
        .chain(args.iter().map(|word| (*word).to_owned()))
        .collect()
}

fn batch_template(plan: &FinishingSteps, argv: &[String]) -> Option<BatchTemplate> {
    if plan.status != FinishingStatus::Draft {
        return None;
    }
    let mut retrospective_draft_argv = None;
    let mut lines = vec!["# Replace each empty quoted argument with your own value.".into()];
    for step in &plan.steps {
        use FinishingStepKind::*;
        match step.step {
            // Only use recorded, reviewed evidence when the plan identifies
            // one unambiguous answer to the question.
            QuestionOpen if step.takeable_by(None) && step.subject_refs.len() == 2 => {
                lines.push(incomplete_line(step.commands.first()?, None));
            }
            RetrospectiveMissing if step.open_inquiry_refs.is_empty() => {
                retrospective_draft_argv = Some(with_args(argv, &["retrospective", "draft"]));
                lines.push(
                    "# Use --misled when something misled you, or --none-misled with your reason."
                        .into(),
                );
                lines.push(
                    "# For a transferable lesson, use --lesson, --applies-when and --transfer-limits in place of --no-lesson-reason.".into(),
                );
                lines.push(incomplete_line(step.commands.get(1)?, Some("finish-retro")));
            }
            CaseNotClosed if step.open_inquiry_refs.is_empty() => {
                let mut command = step.commands.first()?.clone();
                let outcome = command.args.iter().position(|word| word == "--outcome")? + 1;
                lines.push(format!(
                    "# Confirm the closing outcome (the plan suggests {}) and state why.",
                    std::mem::take(&mut command.args[outcome])
                ));
                // A waiver requires a separate judgment about materiality.
                if command
                    .args
                    .iter()
                    .any(|word| word == "--retrospective-waived")
                {
                    lines.push(
                        "# Give an explicit waiver reason only if the case had no material work."
                            .into(),
                    );
                }
                lines.push(incomplete_line(&command, None));
            }
            _ => return None,
        }
    }
    let apply_argv = with_args(argv, &["batch", "finish.txt", "--atomic"]);
    let dry_run_argv = with_args(&apply_argv, &["--dry-run"]);
    Some(BatchTemplate {
        file: "finish.txt",
        lines,
        retrospective_draft_argv,
        dry_run_argv,
        apply_argv,
    })
}

fn incomplete_line(command: &FinishingCommand, label: Option<&str>) -> String {
    let words = command
        .args
        .iter()
        .map(|word| {
            if word == RETRO_ID {
                "@finish-retro".to_owned()
            } else if command.fill.contains(word) {
                // Empty values are rejected by the existing validators.
                String::new()
            } else {
                word.clone()
            }
        })
        .collect::<Vec<_>>();
    format_batch_line(&words, label)
}
