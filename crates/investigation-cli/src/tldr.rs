//! `investigation docs tldr`: a short command reference by task, also printed at
//! the end of the root `--help` under QUICK REFERENCE (bn-5giq).
//!
//! Each task names one or two commands of the common path. The lines parse
//! against the live tree (`help_lint`), and the start lines run as written
//! (`tests/help_examples.rs`). Depth lives in `schema` and `docs agents`.

use serde_json::json;

use crate::Output;

/// One task and the commands that do it.
struct Task {
    heading: &'static str,
    commands: &'static [&'static str],
}

const TASKS: &[Task] = &[
    Task {
        heading: "Open a workspace beside your files, then a case on one file",
        commands: &[
            "investigation init ./casework --actor agent:investigator --no-vault --import-root .",
            "investigation --workspace ./casework start 'QUESTION' --attach ./FILE",
        ],
    },
    Task {
        heading: "Retain one more file in the case",
        commands: &["investigation --workspace ./casework source add ./FILE"],
    },
    Task {
        heading: "Read a retained source",
        commands: &["investigation --workspace ./casework source read <SOURCE_ID> --whole"],
    },
    Task {
        heading: "Write several records in one call: one command per line; o1: labels a line, @o1 names it in later lines and batches",
        commands: &["investigation --workspace ./casework batch writes.txt"],
    },
    Task {
        heading: "Record what source lines show: --lines N[-M] quotes them for you; --validity valid once checked",
        commands: &[
            "investigation --workspace ./casework observation add 'STATEMENT' --source <SOURCE_ID> --lines 12 --validity valid --caveat 'CAVEAT'",
        ],
    },
    Task {
        heading: "Propose an explanation, then weigh evidence on it",
        commands: &[
            "investigation --workspace ./casework hypothesis add 'STATEMENT'",
            "investigation --workspace ./casework assessment add <HYP_ID> --relation supports --evidence <OBS_ID> --reason 'WHY'",
        ],
    },
    Task {
        heading: "Add a note to a record",
        commands: &["investigation --workspace ./casework note add 'TEXT' --on <RECORD_ID>"],
    },
    Task {
        heading: "Resume: read the case, then its next gaps",
        commands: &[
            "investigation --workspace ./casework brief",
            "investigation --workspace ./casework next",
        ],
    },
    Task {
        heading: "Read one record in full",
        commands: &["investigation --workspace ./casework show <ID> --depth full"],
    },
    Task {
        heading: "Finish or hand off: one brief at the end; to pass files instead, export",
        commands: &[
            "investigation --workspace ./casework brief",
            "investigation --workspace ./casework export --kind handoff --audience internal",
        ],
    },
    Task {
        heading: "Any other record: find its operation, then write it as JSON",
        commands: &[
            "investigation schema --list",
            "investigation --workspace ./casework record --input FILE",
        ],
    },
    Task {
        heading: "Learn the model and the main loop",
        commands: &["investigation docs agents"],
    },
];

/// The reference as text: a QUICK REFERENCE heading, then each task with its
/// commands indented under it, in the layout of `bn tldr`.
pub(crate) fn text() -> String {
    let mut text = String::from("QUICK REFERENCE\n");
    for task in TASKS {
        text.push_str(&format!("\n  {}\n\n", task.heading));
        for command in task.commands {
            text.push_str(&format!("      {command}\n"));
        }
    }
    text.pop();
    text
}

pub(crate) fn run() -> Output {
    let tasks: Vec<_> = TASKS
        .iter()
        .map(|task| json!({"task": task.heading, "commands": task.commands}))
        .collect();
    Output::success("tldr", json!({ "tasks": tasks }), text())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_task_has_one_or_two_commands_and_no_format_flag() {
        for task in TASKS {
            assert!((1..=2).contains(&task.commands.len()), "{}", task.heading);
            for command in task.commands {
                assert!(!command.contains("--format"), "{command}");
            }
        }
        assert!(text().starts_with("QUICK REFERENCE\n\n  "));
        assert!(!text().ends_with('\n'));
    }
}
