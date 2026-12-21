//! `investigation docs tldr`: a short command reference by task, also printed at
//! the end of the full root help (`docs help`, which `--help` names; bn-2138)
//! under QUICK REFERENCE (bn-5giq).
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
        heading: "Open a case on one file; with no workspace, start creates ./casework beside your files",
        commands: &["investigation start 'QUESTION' --attach ./FILE --actor agent:investigator"],
    },
    Task {
        heading: "Retain one more file in the case (or as s2: source add ./FILE in a batch)",
        commands: &["investigation --workspace ./casework source add ./FILE"],
    },
    Task {
        heading: "Read a retained source",
        commands: &["investigation --workspace ./casework source read <SOURCE_ID> --whole"],
    },
    Task {
        heading: "Write several records in one call: one command per line after <<'EOF', then EOF; o1: labels a line, @o1 names it later; a trailing \\ continues a command",
        commands: &["investigation --workspace ./casework batch - <<'EOF'"],
    },
    Task {
        heading: "Record what source lines show: --lines N[-M] quotes them and records the reading valid; --validity unknown if it may not hold",
        commands: &[
            "investigation --workspace ./casework observation add 'STATEMENT' --source <SOURCE_ID> --lines 12 --caveat 'CAVEAT'",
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
        heading: "Answer: name the explanation it confirms, each rival it rules out and what would change it",
        commands: &[
            "investigation --workspace ./casework conclusion add 'ANSWER' --support <OBS_ID> --scope 'SCOPE' --confirms <HYP_ID> --rules-out <RIVAL_HYP_ID> --would-change 'WHAT WOULD CHANGE IT'",
        ],
    },
    Task {
        heading: "Add a note to a record",
        commands: &["investigation --workspace ./casework note add 'TEXT' --on <RECORD_ID>"],
    },
    Task {
        heading: "Find casework under an explicit project directory",
        commands: &["investigation discover ./projects --query 'connection pool'"],
    },
    Task {
        heading: "Resume: read the case, then its next gaps",
        commands: &[
            "investigation --workspace ./casework brief",
            "investigation --workspace ./casework next",
        ],
    },
    Task {
        heading: "Read one record: its state, caveats and evidence",
        commands: &["investigation --workspace ./casework show <ID>"],
    },
    Task {
        heading: "Hand off what you added: your first write receipt's Handoff command; a reviewer who needs the whole case: brief",
        commands: &[
            "investigation --workspace ./casework brief --since <SNAPSHOT> > handoff.md",
            "investigation --workspace ./casework brief > review.md",
        ],
    },
    Task {
        heading: concat!(
            "Use case finish to plan closure or hand off the next step, then ",
            crate::help_teach::finish_path!()
        ),
        commands: &[
            "investigation --workspace ./casework report draft > report.md",
            "investigation --workspace ./casework report check report.md",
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

/// The lines of a batch written after a here-document command: two-space
/// indent, each command's flags on continuation lines (bn-h5r7).
const BATCH_LINES: &str = "  o1: observation add 'WHAT LINE 12 SHOWS' \\
      --source <SOURCE_ID> --lines 12 --caveat 'CAVEAT'
  h1: hypothesis add 'AN EXPLANATION' \\
      --falsifier 'WHAT WOULD RULE IT OUT'
  assessment add @h1 --relation supports \\
      --evidence @o1 --reason 'WHY'
EOF";

/// The batch lines that follow `command`, if it opens a here-document.
fn here_document(command: &str) -> Option<&'static str> {
    command.ends_with("<<'EOF'").then_some(BATCH_LINES)
}

/// The reference as text: a QUICK REFERENCE heading, then each task with its
/// commands indented under it, in the layout of `bn tldr`.
pub(crate) fn text() -> String {
    let mut text = String::from("QUICK REFERENCE\n");
    for task in TASKS {
        text.push_str(&format!("\n  {}\n\n", task.heading));
        for command in task.commands {
            text.push_str(&format!("      {command}\n"));
            // The batch lines keep the reference's indent; EOF does not,
            // since the shell ends a here-document only at an unindented EOF.
            for line in here_document(command).into_iter().flat_map(str::lines) {
                if line == "EOF" {
                    text.push_str("EOF\n");
                } else {
                    text.push_str(&format!("      {line}\n"));
                }
            }
        }
    }
    text.pop();
    text
}

pub(crate) fn run() -> Output {
    let tasks: Vec<_> = TASKS
        .iter()
        .map(|task| {
            let mut entry = json!({"task": task.heading, "commands": task.commands});
            if let Some(lines) = task.commands.iter().find_map(|c| here_document(c)) {
                entry["here_document"] = json!(lines);
            }
            entry
        })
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
