//! `--read-only`: the one place that says which commands may write.
//!
//! Every leaf command of the clap tree, including catalog shortcuts, is
//! classified once in [`EFFECTS`]. The check runs on the parsed argv before
//! dispatch, so a refused command never opens the workspace, takes the commit
//! lock or creates a file. A test walks the live command tree and fails when a
//! command is missing here or listed here but gone, so a new command cannot
//! ship without an effect.
//!
//! The mode is switched on by `--read-only` or by `INVESTIGATION_READ_ONLY`
//! (any value except `0`, `false`, `no`, `off`), so a host can enforce it
//! without trusting the agent's argv.

use clap::{ArgMatches, parser::ValueSource};
use investigation_core::wire::{ErrorCode, Failure};
use serde_json::json;

/// Name of the environment variable that enables the mode.
pub(crate) const ENV: &str = "INVESTIGATION_READ_ONLY";

/// What a command does to the workspace or to files outside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Never writes workspace data and never exports. Like `search`
    /// refreshing `cache/index.sqlite`, a read may replace disposable files
    /// under `cache/` (recorded blob verdicts), best effort: they are never
    /// canonical, and a read that cannot write them hashes again.
    Read,
    /// Writes workspace data, exports files or changes a file the user
    /// names outside the workspace (`integration apply`).
    Write,
    /// A read, except that these flags (clap argument ids) make it write.
    ReadUnlessFlag(&'static [&'static str]),
    /// A write, except that any of these flags (clap argument ids) turns it
    /// into a dry read.
    WriteUnlessFlag(&'static [&'static str]),
}

/// Declared once: command path and its effect. Parent commands are not listed.
pub(crate) const EFFECTS: &[(&str, Effect)] = &[
    ("init", Effect::Write),
    // Creates a new workspace at a fresh or empty PATH, like init, and
    // replays a fixture into it; refuses a non-empty PATH and writes nothing
    // outside it.
    ("demo", Effect::Write),
    // --dry-run validates against the current snapshot and writes nothing:
    // no journal, blob, staging, cache entry or index.
    ("record", Effect::WriteUnlessFlag(&["dry_run"])),
    (
        "batch",
        Effect::WriteUnlessFlag(&["dry_run", "print_envelope"]),
    ),
    ("source ingest", Effect::WriteUnlessFlag(&["dry_run"])),
    ("start", Effect::WriteUnlessFlag(&["dry_run"])),
    ("source read", Effect::Read),
    ("capture begin", Effect::Write),
    ("capture append", Effect::Write),
    ("capture attach", Effect::Write),
    ("capture finalize", Effect::Write),
    ("capture recover", Effect::Read),
    ("schema", Effect::Read),
    ("onboard", Effect::Read),
    // --install FILE writes the agents block into the file it names.
    ("docs", Effect::ReadUnlessFlag(&["install"])),
    ("next", Effect::Read),
    ("gaps list", Effect::Read),
    ("gaps audit", Effect::Read),
    ("method show", Effect::Read),
    ("method list", Effect::Read),
    ("receipt", Effect::Read),
    ("show", Effect::Read),
    ("brief", Effect::Read),
    // Prints the report; --out FILE writes it to a new file.
    ("report", Effect::ReadUnlessFlag(&["out"])),
    ("report check", Effect::Read),
    ("report draft", Effect::Read),
    ("report evidence", Effect::Read),
    ("report submit", Effect::Write),
    ("report request-review", Effect::Write),
    // Serves reads on 127.0.0.1; it has no route that writes.
    ("web", Effect::Read),
    ("explain", Effect::Read),
    ("review packet", Effect::Read),
    ("review retrospective", Effect::ReadUnlessFlag(&["consult"])),
    ("retrospective draft", Effect::Read),
    (
        "retrospective record",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    ("review calibration", Effect::Read),
    ("review queue", Effect::Read),
    ("search", Effect::Read),
    ("discover", Effect::Read),
    ("workspace check", Effect::Read),
    // Reads every workspace file; writes nothing, not even cache entries.
    ("workspace exposure", Effect::Read),
    // Runs artifact.expire against an in-memory copy of the state and reads
    // obligations under the commit lock; writes nothing.
    ("workspace retention preview", Effect::Read),
    // Removes stored blobs nothing holds; records and journals are unchanged.
    // --all without --apply is a dry run that writes nothing, but the named
    // form writes without any flag, so the leaf stays a write: read-only
    // mode refuses the dry run too (fail closed).
    ("workspace retention reclaim", Effect::Write),
    ("workspace repair index", Effect::Write),
    (
        "workspace repair layout",
        Effect::ReadUnlessFlag(&["apply"]),
    ),
    // A dry run by default; --apply writes a backup archive under exports/
    // (or --backup), the marker's format section and derived state.
    ("workspace migrate", Effect::ReadUnlessFlag(&["apply"])),
    ("workspace repair staging", Effect::Write),
    // Restores the written bytes of reformatted journal files; --dry-run
    // reports them and writes nothing.
    (
        "workspace repair journal",
        Effect::WriteUnlessFlag(&["dry_run"]),
    ),
    (
        "observation add",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "observation correct",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "measurement assess",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "observation retract",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "note add",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "hypothesis add",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "hypothesis amend",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "hypothesis dispose",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "option add",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "option amend",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "option dispose",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "option criterion",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "option compare",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "assessment add",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "assessment retract",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "conclusion add",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "conclusion amend",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "conclusion request-review",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "conclusion validate",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "conclusion supersede",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "conclusion retract",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "decision propose",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "decision accept",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "review submit",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "comparison revise",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "objection raise",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "objection resolve",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "objection withdraw",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "assessment supersede",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "question add",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "question resolve",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "case close",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "case pause",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "case reopen",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "source withdraw",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "case new",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    (
        "source add",
        Effect::WriteUnlessFlag(&["print_envelope", "dry_run"]),
    ),
    ("source list", Effect::Read),
    ("case list", Effect::Read),
    ("case finish", Effect::Read),
    ("observation list", Effect::Read),
    ("hypothesis list", Effect::Read),
    ("assessment list", Effect::Read),
    ("objection list", Effect::Read),
    ("conclusion list", Effect::Read),
    ("report list", Effect::Read),
    ("option list", Effect::Read),
    ("decision list", Effect::Read),
    ("question list", Effect::Read),
    // Writes the vault, its manifest and the conflicts area under local/.
    ("vault render", Effect::Write),
    ("vault status", Effect::Read),
    ("vault conflicts", Effect::Read),
    // Creates one new file under the vault's human-owned Boards/; never
    // replaces a file and records nothing.
    ("vault copy-map", Effect::Write),
    // Retains a human file's bytes and records an annotation (two commits);
    // the file itself is only read.
    ("vault snapshot-note", Effect::Write),
    // Reads the case and the live human files; writes nothing.
    ("vault note-snapshots", Effect::Read),
    // Writes files into a new directory, inside exports/ or outside the
    // workspace; never changes canonical state.
    ("export", Effect::Write),
    // Reads an export directory; writes only a private restored copy below
    // --scratch, outside any workspace, and removes it.
    ("archive verify", Effect::Read),
    // Publish a verified archive as a workspace at a new or empty PATH and
    // render its vault; nothing is written outside PATH.
    ("archive restore", Effect::Write),
    ("archive fork", Effect::Write),
    // Removes stale archive pin records below local/pins; never a live pin.
    ("archive pins release", Effect::Write),
    // Moves observed files into Notes/Reconciled/ or local/conflicts/,
    // updates the manifest and renders; propose-change also records a
    // change. --dry-run checks and prints only.
    ("vault reconcile", Effect::WriteUnlessFlag(&["dry_run"])),
    // Deletes generated vault files the manifest proves owned.
    ("vault remove", Effect::WriteUnlessFlag(&["dry_run"])),
    // Preview by default; --apply deletes set-aside bytes under
    // local/conflicts/{discarded,proposed}/ that still hash to their names.
    ("vault clean-conflicts", Effect::ReadUnlessFlag(&["apply"])),
    // Ends a release in the render manifest and renders; the path must be
    // empty, so no file of the person's is touched.
    ("vault unrelease", Effect::WriteUnlessFlag(&["dry_run"])),
    // `doctor bundle` requires --preview and writes no archive.
    // Reads investigation.toml and local/actor.toml; never writes or prints a secret.
    ("workspace config list", Effect::Read),
    ("workspace config get", Effect::Read),
    ("workspace config path", Effect::Read),
    // Rewrite investigation.toml for the one settable key.
    ("workspace config set", Effect::Write),
    ("workspace config unset", Effect::Write),
    ("workspace doctor", Effect::Read),
    ("workspace doctor bundle", Effect::Read),
    // Apply and remove change one file the user names outside any workspace,
    // like an export; --dry-run prints the diff and writes nothing.
    // Preview by default; --apply changes named keys of one file in the
    // vault's configuration folder, outside the workspace.
    ("vault obsidian-setup", Effect::ReadUnlessFlag(&["apply"])),
    ("integration show", Effect::Read),
    ("integration inspect", Effect::Read),
    ("integration apply", Effect::WriteUnlessFlag(&["dry_run"])),
    ("integration remove", Effect::WriteUnlessFlag(&["dry_run"])),
    // Hidden spelling of --version.
    ("version", Effect::Read),
];

fn effect_of(path: &str) -> Option<Effect> {
    EFFECTS
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, effect)| *effect)
}

fn flag_given(matches: &ArgMatches, id: &str) -> bool {
    matches.try_contains_id(id).unwrap_or(false)
        && matches.value_source(id) == Some(ValueSource::CommandLine)
}

fn enabled(matches: &ArgMatches) -> bool {
    let flag = matches.try_get_one::<bool>("read_only").ok().flatten() == Some(&true);
    flag || env_enabled(std::env::var(ENV).ok().as_deref())
}

/// Any set value switches the mode on except the usual spellings of "off".
fn env_enabled(value: Option<&str>) -> bool {
    value.is_some_and(|v| {
        !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "" | "0" | "false" | "no" | "off"
        )
    })
}

/// Why this invocation writes, or `None` when it only reads.
fn write_reason(path: &str, leaf: &ArgMatches) -> Option<String> {
    match effect_of(path) {
        // An unclassified command is refused: fail closed.
        None => Some(format!("`{path}` has no declared effect")),
        Some(Effect::Read) => None,
        Some(Effect::Write) => Some(format!("`{path}` writes or exports")),
        Some(Effect::ReadUnlessFlag(flags)) => flags
            .iter()
            .find(|flag| flag_given(leaf, flag))
            .map(|flag| format!("`{path} --{flag}` writes")),
        Some(Effect::WriteUnlessFlag(flags)) => (!flags.iter().any(|flag| flag_given(leaf, flag)))
            .then(|| {
                let flags: Vec<_> = flags
                    .iter()
                    .map(|flag| format!("--{}", flag.replace('_', "-")))
                    .collect();
                format!("`{path}` writes unless {} is given", flags.join(" or "))
            }),
    }
}

/// The leaf command path of a parsed command line and its matches.
fn leaf(matches: &ArgMatches) -> (String, &ArgMatches) {
    let mut names = Vec::new();
    let mut leaf = matches;
    while let Some((name, next)) = leaf.subcommand() {
        names.push(name);
        leaf = next;
    }
    (names.join(" "), leaf)
}

/// The command path when this invocation writes, `None` when it reads.
pub(crate) fn writing_command(matches: &ArgMatches) -> Option<String> {
    let (path, leaf) = leaf(matches);
    write_reason(&path, leaf).map(|_| path)
}

/// The refusal for this parsed command line, if read-only mode forbids it.
pub(crate) fn refusal(matches: &ArgMatches) -> Option<Failure> {
    if !enabled(matches) {
        return None;
    }
    let (path, leaf) = leaf(matches);
    let reason = write_reason(&path, leaf)?;
    let alternatives: Vec<&str> = EFFECTS
        .iter()
        .filter(|(_, effect)| matches!(effect, Effect::Read | Effect::ReadUnlessFlag(_)))
        .map(|(name, _)| *name)
        .collect();
    let mut failure = Failure::new(
        ErrorCode::InvalidInput,
        format!(
            "READ_ONLY_REFUSED: {reason} and read-only mode is on (--read-only or {ENV}). \
             Nothing was changed. Read-only commands: {}.",
            alternatives.join(", ")
        ),
    )
    .at("--read-only");
    failure.error.expected = Some(json!({
        "reason": "READ_ONLY_REFUSED",
        "read_only_commands": alternatives,
    }));
    failure.error.actual = Some(json!({ "command": path }));
    Some(failure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use std::collections::BTreeSet;

    fn leaves(command: &clap::Command, prefix: &str, out: &mut BTreeSet<String>) {
        let subs: Vec<_> = command
            .get_subcommands()
            .filter(|sub| sub.get_name() != "help")
            .collect();
        // A parent that runs without a subcommand is itself a command.
        if subs.is_empty() || (!prefix.is_empty() && !command.is_subcommand_required_set()) {
            out.insert(prefix.to_owned());
        }
        for sub in subs {
            let path = if prefix.is_empty() {
                sub.get_name().to_owned()
            } else {
                format!("{prefix} {}", sub.get_name())
            };
            leaves(sub, &path, out);
        }
    }

    #[test]
    fn env_spellings() {
        assert!(env_enabled(Some("1")) && env_enabled(Some("true")));
        assert!(!env_enabled(None) && !env_enabled(Some("0")) && !env_enabled(Some("Off")));
    }

    #[test]
    fn every_leaf_command_has_a_declared_effect_and_no_stale_entries() {
        let tree = crate::shortcuts::augment(crate::Cli::command());
        let mut live = BTreeSet::new();
        leaves(&tree, "", &mut live);
        let declared: BTreeSet<String> = EFFECTS.iter().map(|(n, _)| (*n).to_owned()).collect();
        assert_eq!(declared.len(), EFFECTS.len(), "duplicate effect entries");
        let missing: Vec<_> = live.difference(&declared).collect();
        assert!(
            missing.is_empty(),
            "commands without an effect: {missing:?}"
        );
        let stale: Vec<_> = declared.difference(&live).collect();
        assert!(stale.is_empty(), "effects for missing commands: {stale:?}");
    }

    #[test]
    fn flags_named_by_effects_exist_on_their_commands() {
        let tree = crate::shortcuts::augment(crate::Cli::command());
        for (path, effect) in EFFECTS {
            let flags: &[&str] = match effect {
                Effect::ReadUnlessFlag(flags) | Effect::WriteUnlessFlag(flags) => flags,
                _ => continue,
            };
            let mut command = &tree;
            for part in path.split(' ') {
                command = command.find_subcommand(part).expect("command exists");
            }
            for flag in flags {
                assert!(
                    command.get_arguments().any(|arg| arg.get_id() == *flag),
                    "{path} has no argument {flag}"
                );
            }
        }
    }
}
