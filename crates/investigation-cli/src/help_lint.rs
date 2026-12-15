//! Help lint: every command and subcommand teaches its own use.
//!
//! The test walks the live clap tree (shortcuts included) and renders each
//! command's `--help`. A command passes when its help has
//!
//! 1. a one-line description (first line, non-empty, one line),
//! 2. a `Usage:` line,
//! 3. an `Example:` or `Examples:` label, or a `QUICK REFERENCE` block
//!    (the root help, bn-5giq), followed by at least one
//!    `investigation ...` line,
//! 4. a `Next:` line naming the next `investigation ...` command to run,
//! 5. every argument has help text,
//! 6. every `investigation ...` line parses against the live tree, and
//! 7. no example depends on an environment variable assignment, `export` or
//!    `cd`; examples pass flags such as `--workspace` instead,
//! 8. the description ends without a period, like every clap derive one, and
//! 9. no example or `Next:` line passes `--format json`: text is the
//!    default, and agents copied the flag into every call (bn-3dri).
//!
//! 10. a subcommand's help has a `Global options` line that points at the
//!     root help, and shows every global option that its examples or
//!     `Next:` line pass (bn-q44b; `global_help.rs` cuts the rest).
//!
//! `-h` printing the same help as `--help` is checked on the binary in
//! `tests/noun_commands.rs`.
//!
//! The root help also lists every visible command in exactly one group of
//! `GROUPS`. It is a compact index with a worked case update,
//! within a byte budget, and names its full form, `docs help`, which gives
//! each command its description and the exit codes; the full form passes the
//! same lint (bn-2138).
//!
//! The built-in `help` command is exempt. The core examples also run in a
//! fixture workspace in `tests/help_examples.rs`.

use clap::Command as Cmd;
use investigation_core::PROGRAM_NAME;

/// Every command path in the live tree, root first, excluding `help` and
/// hidden commands, which `--help` never shows and so cannot teach.
fn paths(command: &clap::Command, prefix: &[String], out: &mut Vec<Vec<String>>) {
    out.push(prefix.to_vec());
    for sub in command.get_subcommands() {
        if sub.get_name() == "help" || sub.is_hide_set() {
            continue;
        }
        let mut path = prefix.to_vec();
        path.push(sub.get_name().to_owned());
        paths(sub, &path, out);
    }
}

fn find<'a>(root: &'a clap::Command, path: &[String]) -> &'a clap::Command {
    path.iter().fold(root, |command, name| {
        command.find_subcommand(name).expect("path exists")
    })
}

/// The `investigation ...` command lines in a help text, with the label line
/// (`Example:`, `Examples:`, `Next:`) they sit under, if any.
fn command_lines(help: &str) -> Vec<(String, String)> {
    let start = format!("{PROGRAM_NAME} ");
    let mut label = String::new();
    let mut found = Vec::new();
    // Inside QUICK REFERENCE, blank lines separate tasks; an unindented line
    // ends the block.
    let mut quick = false;
    for line in help.lines() {
        let trimmed = line.trim();
        if trimmed == "QUICK REFERENCE" {
            quick = true;
            "Examples:".clone_into(&mut label);
            continue;
        }
        if quick {
            if trimmed.is_empty() || line.starts_with(char::is_whitespace) {
                if trimmed.starts_with(&start) {
                    found.push((label.clone(), trimmed.to_owned()));
                }
                continue;
            }
            quick = false;
            label.clear();
        }
        if let Some(rest) = trimmed
            .strip_prefix("Example:")
            .or_else(|| trimmed.strip_prefix("Next:"))
        {
            label = trimmed[..trimmed.len() - rest.len()].to_owned();
            if rest.trim().starts_with(&start) {
                found.push((label.clone(), rest.trim().to_owned()));
            }
        } else if trimmed.starts_with("Examples:") {
            "Examples:".clone_into(&mut label);
        } else if trimmed.starts_with(&start) {
            found.push((label.clone(), trimmed.to_owned()));
        } else if trimmed.is_empty() {
            label.clear();
        }
    }
    found
}

/// Replace `<NAME>` placeholders with a plain word so the line can parse.
fn placeholders(line: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in line.chars() {
        match c {
            '<' => {
                inside = true;
                out.push_str("PLACEHOLDER");
            }
            '>' if inside => inside = false,
            _ if inside => {}
            c => out.push(c),
        }
    }
    out
}

/// Everything wrong with one command's help; empty when it passes.
fn lint(root: &clap::Command, path: &[String]) -> Vec<String> {
    let name = if path.is_empty() {
        PROGRAM_NAME.to_owned()
    } else {
        format!("{PROGRAM_NAME} {}", path.join(" "))
    };
    let mut problems = Vec::new();
    // The help as the binary prints it: global options cut to those the
    // help names (bn-q44b).
    let rendered = crate::global_help::compact(
        &find(root, path)
            .clone()
            .bin_name(&name)
            .render_long_help()
            .to_string(),
    );
    let first = rendered.lines().next().unwrap_or("").trim();
    if first.is_empty() {
        problems.push("no one-line description".to_owned());
    } else if first.len() > 120 {
        problems.push(format!(
            "description is {} chars; keep it to one line",
            first.len()
        ));
    }
    if first.ends_with('.') {
        problems.push("description ends with a period".to_owned());
    }
    if !rendered.contains("Usage:") {
        problems.push("no Usage: line".to_owned());
    }
    let lines = command_lines(&rendered);
    if !path.is_empty() {
        let section: Vec<&str> = rendered
            .lines()
            .skip_while(|line| !line.starts_with("Global options:"))
            .enumerate()
            .take_while(|(index, line)| {
                *index == 0 || !line.starts_with(|c: char| !c.is_whitespace())
            })
            .map(|(_, line)| line)
            .collect();
        if section.is_empty() {
            problems.push("no `Global options` line".to_owned());
        }
        let globals = root
            .get_arguments()
            .filter(|arg| arg.is_global_set() && !arg.is_hide_set())
            .filter_map(|arg| arg.get_long().map(|long| format!("--{long}")));
        for flag in globals {
            let used = lines
                .iter()
                .any(|(_, line)| crate::global_help::names(line, &flag));
            let shown = section.iter().skip(1).any(|line| {
                !line.trim_start().starts_with("Also ")
                    && line
                        .split_whitespace()
                        .take(2)
                        .any(|word| word.trim_end_matches([',', '.']) == flag)
            });
            if used && !shown {
                problems.push(format!(
                    "an example passes the global option {flag}, which the help does not show"
                ));
            }
        }
    }
    let has = |label: &str| {
        lines
            .iter()
            .any(|(l, _)| l == label || (label == "Example:" && l == "Examples:"))
    };
    if !has("Example:") {
        problems.push("no `Example:` line with an investigation command".to_owned());
    }
    if !has("Next:") {
        problems.push("no `Next:` line naming the next investigation command".to_owned());
    }
    for arg in find(root, path).get_arguments() {
        if !arg.is_hide_set() && arg.get_help().is_none() && arg.get_long_help().is_none() {
            problems.push(format!("argument `{}` has no help text", arg.get_id()));
        }
    }
    for line in rendered.lines().map(str::trim) {
        let shown = line
            .strip_prefix("Example:")
            .or_else(|| line.strip_prefix("Next:"))
            .map_or(line, str::trim);
        if !shown.contains(&format!("{PROGRAM_NAME} ")) {
            continue;
        }
        let before = shown.split(PROGRAM_NAME).next().unwrap_or("");
        let labelled = shown.len() != line.len();
        let env_like = |w: &str| matches!(w, "cd" | "export" | "env" | "&&") || w.contains('=');
        let mut before_words = before.split_whitespace();
        let env_or_cd = if labelled {
            before_words.any(env_like)
        } else {
            before_words.clone().next().is_some() && before_words.all(env_like)
        };
        if env_or_cd || (labelled && (shown.contains("&&") || shown.contains("; "))) {
            problems.push(format!(
                "`{shown}` depends on cd, env vars or chaining; use flags"
            ));
        }
    }
    for (_, line) in &lines {
        if line.contains("--format json") {
            problems.push(format!(
                "`{line}` passes --format json; text is the default"
            ));
        }
        // A here-document (bn-h5r7) is the shell's: the command ends before it.
        let command = line.split(" <<").next().unwrap_or(line);
        let argv = crate::docs::words(&placeholders(command));
        if let Err(error) = root.clone().try_get_matches_from(&argv) {
            let reason = error.to_string();
            problems.push(format!(
                "`{line}` does not parse: {}",
                reason.lines().next().unwrap_or("")
            ));
        }
    }
    problems
}

#[test]
fn every_command_help_teaches_its_own_use() {
    // Built, as the binary's parser is, so that each subcommand carries the
    // global options its help prints.
    let mut root = crate::help_teach::command_tree();
    root.build();
    let mut all = Vec::new();
    paths(&root, &[], &mut all);
    assert!(
        all.len() > 30,
        "tree walk found only {} commands",
        all.len()
    );
    let mut failures = Vec::new();
    for path in &all {
        let problems = lint(&root, path);
        if !problems.is_empty() {
            failures.push(format!("{}: {problems:#?}", path.join(" ")));
        }
    }
    assert!(
        failures.is_empty(),
        "{} commands fail the help lint:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn every_root_command_is_in_one_group() {
    let root = crate::help_teach::command_tree();
    let grouped: Vec<&str> = crate::GROUPS
        .iter()
        .flat_map(|(_, names)| names.iter().copied())
        .collect();
    for command in root.get_subcommands() {
        let name = command.get_name();
        if command.is_hide_set() || name == "help" {
            continue;
        }
        let count = grouped.iter().filter(|each| **each == name).count();
        assert_eq!(count, 1, "{name} is in {count} root help groups");
    }
    for name in grouped {
        assert!(
            root.find_subcommand(name)
                .is_some_and(|command| !command.is_hide_set()),
            "group names {name}, which is not a visible command"
        );
    }
}

/// The bytes the short root help may use (bn-2138): every fresh agent
/// session reads it, so each byte is paid again in every later model call of
/// that session. It was 8.7 KB before the command descriptions and the exit
/// codes moved to `docs help`. The quick reference also lives there and in
/// `docs tldr` (bn-m2n2).
const ROOT_HELP_BUDGET: usize = 4_500;

#[test]
fn the_root_help_is_a_short_index_that_names_the_full_help() {
    let short = crate::help_teach::command_tree()
        .bin_name(PROGRAM_NAME)
        .render_long_help()
        .to_string();
    assert!(
        short.len() <= ROOT_HELP_BUDGET,
        "the root help is {} bytes, over its budget of {ROOT_HELP_BUDGET}",
        short.len()
    );
    assert!(
        short.contains("\n  investigation docs help\n"),
        "the root help names the full help: {short}"
    );
    let full = crate::full_root_help();
    assert!(full.contains("\nQUICK REFERENCE\n") && full.contains("\nExit codes: "));
    assert!(short.contains("\n  investigation docs tldr\n"), "{short}");
    assert!(!short.contains("\nQUICK REFERENCE\n"));
    assert!(full.contains(&format!("\n{}\n", crate::tldr::text())));
    assert!(!short.contains("\nExit codes: "));
    let root = crate::help_teach::command_tree();
    for (heading, name) in crate::GROUPS
        .iter()
        .flat_map(|(heading, names)| names.iter().map(move |name| (*heading, *name)))
    {
        let index = crate::index_entry(&root, heading, name);
        assert!(
            crate::INDEX_UNLISTED.contains(&name) || short.contains(&index),
            "the index lacks {index}"
        );
        let about = root
            .find_subcommand(name)
            .and_then(clap::Command::get_about)
            .map(ToString::to_string)
            .unwrap_or_default();
        assert!(
            full.lines()
                .any(|line| line.trim_start().starts_with(name) && line.ends_with(&about)),
            "the full help lacks the description of {name}"
        );
    }
}

#[test]
fn the_full_root_help_teaches_its_own_use() {
    let problems = lint(&crate::full_root(), &[]);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_lint_rejects_thin_help() {
    let bare = Cmd::new(PROGRAM_NAME).subcommand(Cmd::new("thin").about("Does a thing"));
    assert!(lint(&bare, &["thin".to_owned()]).len() >= 2);
    let env = Cmd::new(PROGRAM_NAME).subcommand(
        Cmd::new("x")
            .about("X")
            .after_help("Example: AGENT=a investigation x\nNext: investigation x"),
    );
    assert!(!lint(&env, &["x".to_owned()]).is_empty());
}
