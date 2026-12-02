//! A subcommand's help keeps only the global options its own text uses
//! (bn-q44b).
//!
//! clap prints every global option under `Global options:` in every
//! subcommand's help: eight lines, about 840 bytes, the same each time. In
//! the finishing eval an agent read subcommand help 125 times in 40
//! sessions, and every later model call of the session paid for it again
//! (bn-2tg7). So a subcommand's help keeps the global options that its own
//! text (description, arguments, examples, `Next:` line) names, such as
//! `--workspace` in its examples, and replaces the others with one line that
//! names them and points at the root help, which describes them all. The
//! root help lists them under `Options:` and is left as it is.

/// The heading clap prints above the global options of a subcommand.
const HEADING: &str = "Global options:";

/// Where the global options are described.
const POINTER: &str = "investigation --help describes them";

/// The long flag of one option line, and its short flag if it has one.
fn flags(line: &str) -> Option<(&str, Option<&str>)> {
    let trimmed = line.trim_start();
    let (short, rest) = match trimmed.strip_prefix('-') {
        Some(after) if !after.starts_with('-') => {
            let (short, rest) = trimmed.split_once(", ")?;
            (Some(short), rest)
        }
        _ => (None, trimmed),
    };
    let long = rest.split([' ', '.', '=']).next()?;
    long.starts_with("--").then_some((long, short))
}

/// Whether `text` names `flag` as a word: not as part of a longer flag.
pub(crate) fn names(text: &str, flag: &str) -> bool {
    text.match_indices(flag).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + flag.len()..].chars().next();
        !before.is_some_and(|c| c == '-' || c.is_alphanumeric())
            && !after.is_some_and(|c| c == '-' || c == '_' || c.is_alphanumeric())
    })
}

/// Whether a line of the section starts an option: `-x, --long` or
/// `--long` at the option indent. A long-form help puts each option's
/// description on the deeper-indented lines after it.
fn starts_option(line: &str) -> bool {
    let indent = line.len() - line.trim_start().len();
    indent <= 6 && line.trim_start().starts_with('-')
}

/// The help with its `Global options:` section cut to the options the rest
/// of the help names, plus one line naming the others. A help without that
/// section (the root help) is returned unchanged. Short form (one line per
/// option) and long form (each option, its description below it, a blank
/// line between options) are both handled.
pub(crate) fn compact(help: &str) -> String {
    let lines: Vec<&str> = help.split('\n').collect();
    let Some(start) = lines.iter().position(|line| line.trim_end() == HEADING) else {
        return help.to_owned();
    };
    // The section ends at the next line that starts in the first column.
    let end = lines[start + 1..]
        .iter()
        .position(|line| !line.trim().is_empty() && !line.starts_with(char::is_whitespace))
        .map_or(lines.len(), |offset| start + 1 + offset);
    let rest = lines[..start]
        .iter()
        .chain(&lines[end..])
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    let mut entries: Vec<Vec<&str>> = Vec::new();
    for line in &lines[start + 1..end] {
        if starts_option(line) || entries.is_empty() {
            entries.push(vec![line]);
        } else if let Some(entry) = entries.last_mut() {
            entry.push(line);
        }
    }
    for entry in &mut entries {
        while entry.last().is_some_and(|line| line.trim().is_empty()) {
            entry.pop();
        }
    }
    entries.retain(|entry| !entry.is_empty());
    let long_form = entries.iter().any(|entry| entry.len() > 1);
    let mut kept = Vec::new();
    let mut others = Vec::new();
    for entry in entries {
        match flags(entry[0]) {
            Some((long, short))
                if names(&rest, long) || short.is_some_and(|short| names(&rest, short)) =>
            {
                kept.push(entry);
            }
            Some((long, _)) => others.push(long),
            None => kept.push(entry),
        }
    }
    let mut section = Vec::new();
    if kept.is_empty() {
        section.push(format!("{HEADING} {}; {POINTER}", others.join(", ")));
    } else {
        section.push(HEADING.to_owned());
        for (index, entry) in kept.iter().enumerate() {
            if long_form && index > 0 {
                section.push(String::new());
            }
            section.extend(entry.iter().map(|line| (*line).to_owned()));
        }
        if !others.is_empty() {
            if long_form {
                section.push(String::new());
            }
            section.push(format!("  Also {}; {POINTER}", others.join(", ")));
        }
    }
    if end < lines.len() {
        section.push(String::new());
    }
    lines[..start]
        .iter()
        .map(|line| (*line).to_owned())
        .chain(section)
        .chain(lines[end..].iter().map(|line| (*line).to_owned()))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELP: &str = "\
Do a thing

Usage: investigation thing [OPTIONS]

Options:
      --verbosely  Not the global flag
  -h, --help       Print help

Global options:
      --workspace <PATH>   Open this workspace
      --case <ID>          Select a case
  -v, --verbose...         Diagnostic logs
  -q, --quiet              Only log errors

Examples:
  investigation --workspace ./casework thing -q

Next: investigation --workspace ./casework brief";

    #[test]
    fn the_used_options_stay_and_one_line_names_the_rest() {
        let compacted = compact(HELP);
        assert!(compacted.contains("\nGlobal options:\n      --workspace <PATH>   Open this workspace\n  -q, --quiet              Only log errors\n  Also --case, --verbose; investigation --help describes them\n\nExamples:"), "{compacted}");
        assert!(compacted.contains("--verbosely  Not the global flag"));
    }

    #[test]
    fn a_help_that_names_no_global_option_gets_one_line() {
        let help = HELP
            .replace("--workspace ./casework ", "")
            .replace("thing -q", "thing");
        let compacted = compact(&help);
        assert!(compacted.contains("\nGlobal options: --workspace, --case, --verbose, --quiet; investigation --help describes them\n\nExamples:"), "{compacted}");
    }

    #[test]
    fn a_long_form_help_keeps_each_used_option_with_its_description() {
        let help = "\
Usage: investigation report [OPTIONS]

Global options:
      --workspace <PATH>
          Open this workspace

      --case <ID>
          Select a case

  -q, --quiet
          Only log errors

Examples:
  investigation report --case <ID>
";
        assert_eq!(
            compact(help),
            "\
Usage: investigation report [OPTIONS]

Global options:
      --case <ID>
          Select a case

  Also --workspace, --quiet; investigation --help describes them

Examples:
  investigation report --case <ID>
"
        );
    }

    #[test]
    fn a_help_without_global_options_is_unchanged() {
        let root =
            "Usage: investigation <COMMAND>\n\nOptions:\n      --workspace <PATH>  Open it\n";
        assert_eq!(compact(root), root);
    }
}
