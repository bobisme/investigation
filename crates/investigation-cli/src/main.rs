//! Local command-line frontend.

/// Replay and reads build and drop many small JSON values; mimalloc made the
/// release binary 19-38% faster per command than the system allocator
/// (bn-73j5: --version 11.2 -> 6.9 ms, brief 34.7 -> 25.7 ms, a 56-line
/// batch 261 -> 211 ms), for ~12 MB more peak memory on a large case.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod archive;
mod batch;
mod blindspots;
mod brief;
mod brief_delta;
mod bundle_import;
mod calibration;
mod capture;
mod capture_schema;
mod case_finish;
mod citation;
mod close_refusal;
mod closed_case;
mod config;
mod demo;
mod discover;
mod docs;
mod doctor;
mod dry_run;
mod evidence;
mod explain;
mod export;
mod exposure;
mod first_use;
mod frontier;
mod global_help;
mod guide;
mod handoff;
#[cfg(test)]
mod help_lint;
mod help_teach;
mod inherited_trust;
mod init_existing;
mod integration;
mod journal_repair;
mod layout_repair;
mod lessons;
mod lineage;
mod logging;
mod migrate;
mod next;
mod noun_list;
mod obsidian_setup;
mod onboard;
mod question_targeting;
mod quote_hint;
mod quote_numbers;
mod read_only;
mod report;
mod report_check;
mod report_draft;
mod report_evidence;
mod report_submit;
mod retention;
mod retrospective;
mod review_packet;
mod review_queue;
mod review_routes;
mod schema;
mod scope;
mod search;
mod selection;
mod shortcuts;
mod snapshot;
mod source_text;
mod synopsis;
mod tldr;
mod unretained;
mod vault;
mod vault_clean;
mod vault_copy_map;
mod vault_note_snapshot;
mod vault_reconcile;
mod vault_remove;
mod vault_unrelease;
mod view_text;
mod views;
mod web;

use std::{
    env,
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{ColorChoice, FromArgMatches, Parser, Subcommand, ValueEnum, error::ErrorKind};
use investigation_core::{
    PROGRAM_NAME,
    authored_text::escape_for_terminal,
    command::Command as RecordCommand,
    command::RevisionRef,
    freshness::FreshnessIndex,
    gap_rules::{enumerate_gaps, rank_next},
    header::Actor,
    identity::{ResolveError, resolve_prefix},
    input::MAX_REQUEST_BYTES,
    wire::{
        CommitResult, CommitStatus, ErrorCode, Failure, Guidance, GuidanceKind, Receipt,
        ResponseVersion,
    },
};
use investigation_store::{Store, Workspace, store::ReceiptLookup, workspace::WorkspaceError};
use serde::Serialize;
use serde_json::{Value, json};

use brief::BriefInputs;
use selection::{
    open_workspace, require_case_agreement, select_actor, workspace_argv, workspace_failure,
};
use views::ViewDepth;

/// Keep the first complete recording example in the first twenty lines
/// for readers who pipe `--help` through head (bn-3dri, bn-m2n2).
const WHEN_TO_USE: &str = concat!(
    "\
Keep source bytes and attributed findings together to test explanations and hand off a case.

Example: a deploy failed and deploy.log is in the working directory.
If AGENT is unset, add --actor agent:NAME to start.
  investigation start 'Why did the deploy fail?' --attach ./deploy.log
start creates ./casework when needed. Replace SOURCE_ID with the ID it prints.
A batch labels items with o1: and refers to them with @o1. Use the numbered source lines.
investigation --workspace ./casework batch - <<'EOF'
  o1: observation add 'The log reported 12 failed checks' \\
      --source SOURCE_ID --lines 12 --caveat 'One deploy log'
  h1: hypothesis add 'The failed checks blocked deployment' \\
      --falsifier 'The gate passed'
  assessment add @h1 --relation supports \\
      --evidence @o1 --reason 'The failures occurred during deploy'
EOF

When a corrected export arrives, keep it and revise the earlier observation in one batch.
The update quotes both the reason for the correction and the new count. Labels carry across batches.
investigation --workspace ./casework batch - <<'EOF'
  s2: source add ./update.txt
  observation add 'The corrected log counts 9 failures after removing duplicates' \\
      --source @s2 --lines 2-3 --caveat 'One deploy only' \\
      --revises @o1 --revision-note 'The initial count included duplicate entries'
EOF

Use AGENT=agent:NAME for session attribution. A new workspace remembers an explicit
--actor from start. AGENT overrides that default, and a write can pass --actor.
If a write reply is lost, use its command ID from stderr as KEY with the same actor:
  investigation --workspace ./casework receipt KEY
Save the case state for review or handoff:
  investigation --workspace ./casework brief > review.md
Plan what remains before closing:
  investigation --workspace ./casework case finish
To write up the case, ",
    help_teach::finish_path!(),
    ".\nUse next for open gaps and show ID for a record. List operations with investigation schema --list."
);

/// The end of the short root help (bn-2138, bn-m2n2).
const SHORT_HELP_POINTER: &str = "\
Quick reference by task:
  investigation docs tldr
Full command descriptions and exit codes:
  investigation docs help";

/// The last line of the workflow section in the full root help.
const FULL_HELP_POINTER: &str =
    "Quick reference: investigation docs tldr, also at the end of this help.";

/// The root commands by job (bn-3dri). clap has no subcommand groups, so the
/// root help template lists these, each with the one-line description of
/// its own `Command`; `help_lint` checks that every visible command is in
/// exactly one group.
pub(crate) const GROUPS: &[(&str, &[&str])] = &[
    ("Start", &["init", "start", "demo", "onboard", "docs"]),
    (
        "Evidence",
        &["source", "observation", "measurement", "note", "capture"],
    ),
    (
        "Reasoning",
        &[
            "hypothesis",
            "option",
            "assessment",
            "conclusion",
            "decision",
            "question",
            "objection",
            "comparison",
            "batch",
            "record",
            "schema",
        ],
    ),
    (
        "Read and hand off",
        &[
            "brief",
            "next",
            "show",
            "explain",
            "search",
            "discover",
            "case",
            "gaps",
            "review",
            "retrospective",
            "report",
            "export",
            "web",
            "receipt",
        ],
    ),
    ("Methods", &["method"]),
    (
        "Workspace",
        &["workspace", "archive", "vault", "integration"],
    ),
];

/// The width the short root help's command index wraps at.
const INDEX_WIDTH: usize = 100;

/// The groups the short root help lists by command name only. Workspace
/// care is not part of the case loop, and its verbs name a viewer, which the
/// default help does not (neutrality X3, `scripts/check-neutrality.py`).
const INDEX_NAMES_ONLY: &[&str] = &["Workspace"];

/// Verbs the short root help's index leaves out, each still listed by its
/// noun's help and by `docs help`: `report`'s line stays one line (bn-2gmb,
/// the root-help gate on the first 60 lines).
const INDEX_OMITTED: &[(&str, &str)] = &[("report", "request-review"), ("report", "list")];

/// Nouns the short root help's index leaves out, each still in its group of
/// `docs help` and reached from the commands that name it (`next`, `gaps
/// list`, the write receipts): the first lines of `--help` stay as agents
/// adopted them (bn-3xf8, `measurement assess`).
pub(crate) const INDEX_UNLISTED: &[&str] = &["measurement"];

/// One entry of the short root help's index: the command, and for a noun
/// its visible verbs, read from the live tree so the index cannot go stale.
pub(crate) fn index_entry(root: &clap::Command, heading: &str, name: &str) -> String {
    if INDEX_NAMES_ONLY.contains(&heading) {
        return name.to_owned();
    }
    let mut verbs: Vec<&str> = root
        .find_subcommand(name)
        .map(|command| {
            command
                .get_subcommands()
                .filter(|verb| !verb.is_hide_set() && verb.get_name() != "help")
                .filter(|verb| !INDEX_OMITTED.contains(&(name, verb.get_name())))
                .map(clap::Command::get_name)
                .collect()
        })
        .unwrap_or_default();
    // The writes first and list last, as the descriptions name them; the
    // list shortcuts join the tree ahead of the writes.
    verbs.sort_by_key(|verb| *verb == "list");
    if verbs.is_empty() {
        name.to_owned()
    } else {
        format!("{name} ({})", verbs.join(", "))
    }
}

/// The root help (bn-2138, after bn-5giq): description, [`WHEN_TO_USE`],
/// usage, the commands, the options. The short form, which `--help` prints,
/// lists each group with each noun's verbs, followed by options and pointers
/// to the quick reference and full help. The full form (`docs help`) gives each command its
/// one-line description and ends with the quick reference and exit codes.
pub(crate) fn root_template(root: &clap::Command, full: bool) -> String {
    let mut groups = String::new();
    if full {
        let width = GROUPS
            .iter()
            .flat_map(|(_, names)| names.iter())
            .map(|name| name.len())
            .max()
            .unwrap_or(0);
        for (heading, names) in GROUPS {
            groups.push_str(&format!("{heading}:\n"));
            for name in *names {
                let about = root
                    .find_subcommand(name)
                    .and_then(clap::Command::get_about)
                    .map(ToString::to_string)
                    .unwrap_or_default();
                groups.push_str(&format!("  {name:<width$}  {about}\n"));
            }
            groups.push('\n');
        }
        groups.push_str("Run investigation COMMAND --help for one command.\n\n");
    } else {
        groups.push_str("Commands by job (run investigation COMMAND --help for details):\n");
        for (heading, names) in GROUPS {
            let mut line = format!("  {heading}:");
            let names: Vec<&&str> = names
                .iter()
                .filter(|name| !INDEX_UNLISTED.contains(name))
                .collect();
            let last = names.len() - 1;
            for (index, name) in names.iter().enumerate() {
                let mut entry = index_entry(root, heading, name);
                if index < last {
                    entry.push(',');
                }
                if line.len() + 1 + entry.len() > INDEX_WIDTH {
                    groups.push_str(&line);
                    groups.push('\n');
                    line = format!("    {entry}");
                } else {
                    line.push(' ');
                    line.push_str(&entry);
                }
            }
            groups.push_str(&line);
            groups.push('\n');
        }
        groups.push('\n');
    }
    format!(
        "{{about-with-newline}}\n{{before-help}}{{usage-heading}} {{usage}}\n\n{groups}Options:\n{{options}}{{after-help}}"
    )
}

/// The full root help, as `docs help` prints it (bn-2138): every command
/// with its description, the quick reference by task and the exit codes.
pub(crate) fn full_root() -> clap::Command {
    let root = help_teach::command_tree();
    let template = root_template(&root, true);
    root.help_template(template)
        .before_help(format!("{WHEN_TO_USE}\n{FULL_HELP_POINTER}"))
        .after_help(format!(
            "{}\n\nNext: {}",
            root_after_help(),
            help_teach::ROOT_NEXT
        ))
}

/// The text of [`full_root`].
pub(crate) fn full_root_help() -> String {
    full_root().bin_name(PROGRAM_NAME).render_help().to_string()
}

const INGEST_HELP: &str = "\
To retain one local file in a case, use source add; it needs no manifest and extracts the text
that observations quote:
  investigation --workspace ./casework source add ./FILE --case <ID>
source ingest reads a manifest that lists files, a producer-run envelope or a producer bundle.
Run investigation schema ingest for the manifest.";

const SOURCE_HELP: &str = "\
A source is a file whose exact bytes the case keeps. source add retains one local file and its
text; start and source add print the source ID (src-...) that source read and
observation add --source take.
Examples:
  investigation --workspace ./casework source add ./deploy.log
  investigation --workspace ./casework source list
  investigation --workspace ./casework source read <SOURCE_ID> --whole
Next: investigation --workspace ./casework observation add 'STATEMENT' --source <SOURCE_ID> --lines 12";

/// The end of the full root help: the quick reference, then exit codes.
fn root_after_help() -> String {
    format!(
        "{}\n\n{}",
        tldr::text(),
        "\
Exit codes: 0 success, 2 invalid input, 3 missing workspace, case or reference, 4 conflict,
5 gate refused, 6 integrity failure, 7 busy, IO or unknown durability, 8 batch partly
written (refused_lines lists the rest). A failure names its
cause and the retry that repairs it. Writes print a generated command ID on stderr; reconcile
a lost response with receipt KEY."
    )
}

#[derive(Parser)]
#[command(
    name = PROGRAM_NAME,
    version,
    about = "Preserve evidence, test explanations, and evaluate options",
    before_help = WHEN_TO_USE,
    after_help = SHORT_HELP_POINTER,
    color = ColorChoice::Never,
    arg_required_else_help = true
)]
struct Cli {
    #[command(flatten)]
    global: Global,
    #[command(subcommand)]
    command: Commands,
}

/// Flags every command takes, listed under their own heading in each help
/// (bn-wp1b) so a command's own options come first.
#[derive(clap::Args, Clone)]
#[command(next_help_heading = "Global options")]
pub(crate) struct Global {
    /// Open this workspace instead of discovering the nearest investigation.toml.
    #[arg(long, global = true, value_name = "PATH")]
    pub(crate) workspace: Option<PathBuf>,
    /// Select a case by full ID or unique case- prefix.
    #[arg(long, global = true, value_name = "ID")]
    pub(crate) case: Option<String>,
    /// Attribute writes to TYPE:NAME, for example agent:investigator. Default: the actor init --actor recorded, or AGENT.
    #[arg(long, global = true, value_name = "TYPE:NAME")]
    pub(crate) actor: Option<Actor>,
    /// Self-reported session label for evidence reads and writes, or INVESTIGATION_SESSION.
    #[arg(long, global = true, value_name = "LABEL")]
    pub(crate) session: Option<investigation_core::inherited_trust::Session>,
    /// Output format: text (the default) or json, one JSON object.
    #[arg(
        long,
        global = true,
        value_enum,
        value_name = "FORMAT",
        overrides_with = "json"
    )]
    format: Option<Format>,
    #[arg(long, global = true, hide = true, overrides_with = "format")]
    json: bool,
    /// Reject commands that write or export; INVESTIGATION_READ_ONLY=1 does the same.
    // Enforced from the parsed matches by `read_only::refusal` before dispatch.
    #[arg(long, global = true)]
    #[allow(dead_code)]
    read_only: bool,
    /// Accepted for compatibility; output is never colored.
    #[arg(long, global = true, hide = true)]
    no_color: bool,
    /// Accepted for compatibility; output is never paged.
    #[arg(long, global = true, hide = true)]
    no_pager: bool,
    /// Diagnostic logs on stderr: -v info, -vv debug, -vvv trace. INVESTIGATION_LOG sets a level.
    #[arg(short = 'v', long = "verbose", global = true, action = clap::ArgAction::Count)]
    #[allow(dead_code)]
    verbose: u8,
    /// Only log errors on stderr.
    #[arg(short = 'q', long, global = true)]
    #[allow(dead_code)]
    quiet: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Text,
    Json,
    // Renders as text: it is already the human-readable form and carries no color.
    // Hidden from help (bn-3dri): it is the same as text.
    #[value(hide = true)]
    Pretty,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a workspace beside your files.
    #[command(
        after_help = "Examples:\n  investigation init ./casework --actor agent:investigator --no-vault --import-root .\n  investigation init ./casework --existing-vault ~/Notes --managed-prefix Investigation\n--actor records ACTOR in local/actor.toml as this machine's actor for writes in the workspace that name no actor. --actor on a write and AGENT take precedence; each write's receipt names its actor and source, and warns when AGENT overrode this one.\n--existing-vault renders the casebook into one folder (--managed-prefix, default Investigation) of a vault you already have instead of the workspace's vault/; nothing outside that folder is written or read. On an existing workspace it writes the same setting. To change the prefix: vault remove, then init --existing-vault VAULT --managed-prefix NEW, then vault render; your notes in the old folder stay where they are."
    )]
    Init {
        /// New or empty directory for the workspace, or an existing workspace; --workspace PATH also works.
        /// A PATH inside another workspace is refused unless --nested.
        #[arg(value_name = "PATH")]
        path: Option<PathBuf>,
        /// Create the workspace even though PATH lies inside another workspace.
        #[arg(long)]
        nested: bool,
        /// Skip creation of the optional Markdown vault.
        #[arg(long, conflicts_with = "existing_vault")]
        no_vault: bool,
        /// Render into one folder of this existing vault instead of the workspace's vault/
        /// (absolute or relative folder outside the workspace; nothing outside the folder is touched).
        #[arg(long, value_name = "VAULT")]
        existing_vault: Option<PathBuf>,
        /// The folder of --existing-vault the renderer manages: one to four nested folder
        /// names, such as Investigation or Projects/Investigation [default: Investigation].
        #[arg(long, value_name = "FOLDER", requires = "existing_vault")]
        managed_prefix: Option<String>,
        /// Let the workspace retain copies of files beneath DIR (read-only; repeatable).
        /// On an existing workspace PATH, adds DIR to its import roots.
        #[arg(long = "import-root", value_name = "DIR")]
        import_roots: Vec<PathBuf>,
    },
    /// Generate a worked tutorial workspace.
    #[command(after_help = demo::after_help())]
    Demo(demo::Args),
    /// Write several records in one call: one noun command per line, one transaction.
    #[command(after_help = batch::AFTER_HELP)]
    Batch {
        /// The batch file, or - for stdin (the default).
        #[arg(value_name = "FILE|-", default_value = "-")]
        input: PathBuf,
        /// Stable idempotency key for the whole batch; derived from the case, actor and exact content if omitted, so the same content replays.
        #[arg(long, value_name = "KEY")]
        command_id: Option<String>,
        /// Use shorter text receipts (JSON is unchanged).
        #[arg(long)]
        concise: bool,
        /// Print the one transaction the batch makes without submitting it.
        #[arg(long, conflicts_with = "dry_run")]
        print_envelope: bool,
        /// Write nothing if any line is refused; by default the valid lines are written.
        #[arg(long)]
        atomic: bool,
        #[arg(long, help = dry_run::HELP)]
        dry_run: bool,
    },
    /// Write any operation as one JSON transaction.
    #[command(
        after_help = "Run investigation schema record for the envelope. Run investigation schema --list for operations.\nExamples:\n  investigation record --input transaction.json\n  investigation record --input transaction.json --dry-run\n--dry-run checks the transaction against the current snapshot like a commit and writes nothing."
    )]
    Record {
        /// Read from this file, or use - to read stdin.
        #[arg(long, value_name = "FILE|-")]
        input: PathBuf,
        #[arg(long, help = dry_run::HELP)]
        dry_run: bool,
    },
    /// Open a case on a question, with its first file.
    #[command(
        after_help = "Examples:\n  investigation start 'Why did requests time out?' --attach ./results.log --actor agent:investigator\n  investigation --workspace ./casework --actor agent:investigator start 'Why did requests time out?' --attach ./results.log --dry-run\nWith no workspace (none encloses the working directory, or --workspace names a missing or\nempty directory), start creates one: ./casework or the --workspace PATH, with the working\ndirectory as its import root, no vault, and --actor recorded as this machine's actor.\nOtherwise FILE must lie beneath an import root of the workspace; use - to read the attachment\nfrom stdin. Without --actor or AGENT, the case is attributed to the actor init --actor recorded\non this machine. start prints the case and source IDs, the file's numbered lines when it is\nshort text, and the batch form to record with."
    )]
    Start {
        /// The question the case investigates.
        question: String,
        /// Local file to retain as the first source, or - for stdin.
        #[arg(long, value_name = "FILE|-")]
        attach: PathBuf,
        /// Stable idempotency key; generated if omitted.
        #[arg(long, value_name = "KEY")]
        command_id: Option<String>,
        /// Use shorter text receipts (JSON is unchanged).
        #[arg(long)]
        concise: bool,
        #[arg(long, help = dry_run::HELP)]
        dry_run: bool,
    },
    /// Retain and read source files: add, ingest, read, list, withdraw.
    #[command(subcommand, after_help = SOURCE_HELP)]
    Source(SourceCommand),
    /// Record an external program's run: begin, append, attach, finalize, recover.
    #[command(subcommand)]
    Capture(capture::CaptureCommand),
    /// List the operations and print their schemas and examples.
    #[command(
        after_help = "Examples:\n  investigation schema --list\n  investigation schema case.create\n  investigation schema record --schema-only"
    )]
    Schema(schema::Args),
    /// Show the model and the next valid step in this workspace.
    Onboard,
    /// Print the offline docs: agents, skill, tldr and more.
    #[command(after_help = docs::AFTER_HELP)]
    Docs(docs::Args),
    /// Rank gaps and flag stale evidence links on resolved questions.
    #[command(after_help = next::AFTER_HELP)]
    Next {
        /// Maximum gaps and, separately, maximum stale question links to show (1 to 3).
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=3))]
        limit: u8,
        #[command(flatten)]
        snapshot: snapshot::SnapshotArgs,
    },
    /// Every detected gap, and a structural audit: list, audit.
    #[command(subcommand)]
    Gaps(GapsCommand),
    /// Method cards: list, show.
    #[command(subcommand)]
    Method(guide::MethodCommand),
    /// Look up a write by its command ID.
    #[command(
        after_help = "Use the original command ID and actor.\nExample: investigation receipt create-case-1 --actor agent:investigator"
    )]
    Receipt {
        /// Command ID (key) of the original write.
        #[arg(value_name = "KEY")]
        key: String,
    },
    /// Read one record at title, summary or full depth.
    #[command(after_help = SHOW_HELP)]
    Show {
        /// Record to read: a full ID or a unique typed prefix.
        id: String,
        /// How much of the record to print.
        #[arg(long, value_enum, default_value = "summary")]
        depth: ViewDepth,
        /// Inspect an exact historical revision.
        #[arg(long, value_name = "REVISION")]
        at: Option<u64>,
        /// List every evidence reference of a conclusion or decision and every
        /// record that cites this one; without it the first 16 evidence
        /// references and the first 20 citing records are listed and the rest
        /// counted.
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        snapshot: snapshot::SnapshotArgs,
    },
    /// Read the case as a bounded handoff for a successor agent or a reviewer.
    #[command(after_help = brief::AFTER_HELP)]
    Brief(brief::Args),
    /// Print the case's report for the person the agent answers to.
    #[command(
        after_help = report::AFTER_HELP,
        args_conflicts_with_subcommands = true,
        override_usage = "investigation report [OPTIONS] | investigation report draft [OPTIONS] | investigation report evidence <CONCLUSION> [OPTIONS] | investigation report check <FILE> [OPTIONS] | investigation report submit <FILE> [OPTIONS] | investigation report request-review <REPORT_ID> | investigation report list [OPTIONS]"
    )]
    Report(report::Args),
    /// Open a read-only case viewer in the browser.
    #[command(after_help = web::AFTER_HELP)]
    Web(web::Args),
    /// Trace the evidence and assessments behind one record.
    #[command(after_help = explain::AFTER_HELP)]
    Explain(explain::Args),
    /// Cases in this workspace: new, list, close, pause, reopen.
    #[command(subcommand)]
    Case(CaseCommand),
    /// Review aids: queue, packet, retrospective, calibration.
    #[command(subcommand)]
    Review(ReviewCommand),
    /// The case's account of its own process: draft, record.
    #[command(subcommand)]
    Retrospective(RetrospectiveCommand),
    /// Find records by text.
    #[command(after_help = search::AFTER_HELP)]
    Search(search::Args),
    /// Discover workspaces and search casework under a directory
    #[command(after_help = discover::AFTER_HELP)]
    Discover(discover::Args),
    /// Workspace care: check, repair, migrate, config, doctor, retention, exposure.
    #[command(subcommand)]
    Workspace(WorkspaceCommand),
    /// Publish and maintain the Markdown vault.
    #[command(subcommand, after_help = vault::AFTER_HELP)]
    Vault(VaultTop),
    /// Write a report or handoff bundle of one case.
    #[command(after_help = export::after_help())]
    Export(export::Args),
    /// Verify an export, or restore or fork a workspace archive.
    #[command(subcommand, after_help = archive::AFTER_HELP)]
    Archive(archive::ArchiveCommand),
    /// Show, apply or remove agent instructions in a file you name.
    #[command(subcommand, after_help = integration::AFTER_HELP)]
    Integration(integration::IntegrationCommand),
    /// Print the program version; the same as --version.
    // Hidden: agents guess `version` before `--version`, so accept it quietly.
    #[command(hide = true)]
    Version,
}

/// `source`: the derived leaves. `add` and `withdraw` are catalog shortcuts
/// that `shortcuts::augment` adds to this parent.
#[derive(Subcommand)]
enum SourceCommand {
    /// Retain files from a JSON manifest or a producer bundle.
    #[command(after_help = INGEST_HELP)]
    Ingest {
        /// Read the JSON manifest, producer-run envelope or producer-bundle.json from FILE, or - for stdin.
        #[arg(long, value_name = "FILE|-")]
        input: PathBuf,
        #[arg(long, help = dry_run::HELP)]
        dry_run: bool,
    },
    #[command(flatten)]
    Read(evidence::EvidenceCommand),
    /// List the sources of the case and the text each one reads as.
    #[command(after_help = evidence::LIST_HELP)]
    List,
}

/// `case`: `list` here; `new`, `close`, `pause` and `reopen` are catalog
/// shortcuts that `shortcuts::augment` adds.
#[derive(Subcommand)]
enum CaseCommand {
    /// List every case in this workspace.
    #[command(after_help = CASE_LIST_HELP)]
    List,
    /// Plan the remaining closing steps and draft an editable batch when eligible.
    #[command(after_help = case_finish::AFTER_HELP)]
    Finish,
}

#[derive(Subcommand)]
enum GapsCommand {
    /// List every detected gap, with filters and paging.
    #[command(after_help = frontier::AFTER_HELP)]
    List(frontier::Args),
    /// Audit the recorded structure for missing rivals, criteria and reviews.
    #[command(after_help = blindspots::AFTER_HELP)]
    Audit(blindspots::Args),
}

#[derive(Subcommand)]
enum ReviewCommand {
    /// Read a blinded review packet: question, evidence and criteria, no conclusion.
    #[command(after_help = review_packet::AFTER_HELP)]
    Packet(review_packet::Args),
    /// Read a case's retrospectives and lessons, its process digest, or admitted lessons.
    #[command(after_help = retrospective::AFTER_HELP)]
    Retrospective(retrospective::Args),
    /// Brier calibration of resolved likelihoods by self-reported model family.
    #[command(after_help = calibration::AFTER_HELP)]
    Calibration(calibration::Args),
    /// Decisions awaiting acceptance and conclusions awaiting review, across every case.
    #[command(after_help = review_queue::AFTER_HELP)]
    Queue(review_queue::Args),
}

#[derive(Subcommand)]
enum RetrospectiveCommand {
    /// Compute the process digest a retrospective cites (review retrospective --draft).
    #[command(after_help = retrospective::DRAFT_AFTER_HELP)]
    Draft(retrospective::DraftArgs),
}

#[derive(Subcommand)]
enum WorkspaceCommand {
    /// Verify the journal, blobs and index without repairing them.
    #[command(after_help = "Example: investigation --workspace ./casework workspace check")]
    Check,
    /// Repair workspace layout, journal formatting, staging or the index.
    #[command(subcommand)]
    Repair(RepairCommand),
    /// Dry-run or apply a workspace format migration, with a verified backup first.
    #[command(after_help = migrate::AFTER_HELP)]
    Migrate(migrate::Args),
    /// Read the effective workspace settings and where each value comes from.
    #[command(subcommand, after_help = config::AFTER_HELP)]
    Config(config::ConfigCommand),
    /// Report versions, capabilities, limits, filesystem support and workspace health.
    #[command(after_help = doctor::AFTER_HELP)]
    Doctor(doctor::Args),
    /// Preview removing stored bytes, or reclaim bytes nothing holds.
    #[command(subcommand, after_help = retention::AFTER_HELP)]
    Retention(retention::RetentionCommand),
    /// Find where exposed text lives in this workspace; removes nothing.
    #[command(after_help = exposure::AFTER_HELP)]
    Exposure(exposure::Args),
}

/// `vault`: the vault's own commands, and the viewer setup of a vault you name.
#[derive(Subcommand)]
enum VaultTop {
    #[command(flatten)]
    Vault(vault::VaultCommand),
    /// Show, and with --apply write, named Obsidian viewer settings in a vault you name.
    #[command(name = "obsidian-setup", after_help = obsidian_setup::SETUP_HELP)]
    ObsidianSetup(obsidian_setup::SetupArgs),
}

const CASE_LIST_HELP: &str = "\
Each line: the case ID, its state, its head sequence and its title.
Examples:
  investigation --workspace ./casework case list
Next: investigation --workspace ./casework --case <CASE_ID> brief";

#[derive(Subcommand)]
enum RepairCommand {
    /// Preview or restore empty directories and ignored lock files after checkout.
    #[command(after_help = layout_repair::AFTER_HELP)]
    Layout(layout_repair::Args),
    /// Rebuild the disposable index from the verified journal.
    #[command(
        after_help = "Run investigation workspace check before and after rebuilding.\nExample: investigation workspace repair index"
    )]
    Index,
    /// Remove capture staging once its Run is finalized and its bytes are canonical.
    #[command(after_help = capture::RETIRE_HELP)]
    Staging {
        /// Retire this handle's staging and report it in any state.
        #[arg(long, value_name = "HANDLE")]
        handle: Option<String>,
    },
    /// Restore the written bytes of journal files another program reformatted.
    #[command(after_help = journal_repair::AFTER_HELP)]
    Journal(journal_repair::Args),
}

/// The exit of a batch that wrote some lines and refused others (bn-22op):
/// distinct from every refusal, which writes nothing.
pub(crate) const PARTIAL_EXIT: u8 = 8;

pub(crate) struct Output {
    value: Value,
    text: String,
    exit: u8,
    /// Printed on stderr ahead of the output, in either format (`report`
    /// names its kind and status there, so stdout holds the report alone).
    notice: String,
}

impl Output {
    /// Put `text` before the output's text.
    pub(crate) fn prepend_text(&mut self, text: &str) {
        self.text.insert_str(0, text);
    }

    /// Text for stderr, printed ahead of the output.
    pub(crate) fn set_notice(&mut self, notice: String) {
        self.notice = notice;
    }

    /// Set a top-level field of the JSON value.
    pub(crate) fn set_field(&mut self, key: &str, value: Value) {
        if let Some(object) = self.value.as_object_mut() {
            object.insert(key.to_owned(), value);
        }
    }

    pub(crate) fn new(value: impl Serialize, text: String) -> Self {
        Self {
            value: serde_json::to_value(value).expect("CLI response serializes"),
            text,
            exit: 0,
            notice: String::new(),
        }
    }

    pub(crate) fn success(result: &str, mut value: Value, text: String) -> Self {
        let object = value.as_object_mut().expect("CLI response is an object");
        object.insert("schema_version".into(), json!(ResponseVersion::V1));
        object.insert("ok".into(), json!(true));
        object.insert("result".into(), json!(result));
        Self::new(value, text)
    }

    /// A refusal whose text the command wrote itself: the JSON is the
    /// failure, the text is `text` on stderr, and the exit code is the
    /// failure's (`report check` lists each problem with its fix).
    pub(crate) fn refusal_with_text(failure: Failure, text: String) -> Self {
        let exit = failure.exit_code();
        Self {
            exit,
            ..Self::new(failure, text)
        }
    }

    fn failure(failure: Failure) -> Self {
        // A busy workspace means another writer held it for the whole wait
        // and nothing was committed: the repair is the same command again
        // (bn-37wu).
        let failure = if failure.error.code == ErrorCode::WorkspaceBusy
            && failure
                .error
                .repair
                .as_ref()
                .is_none_or(|repair| repair.argv.is_none())
        {
            failure.with_argv(
                std::iter::once(PROGRAM_NAME.to_owned())
                    .chain(
                        env::args_os()
                            .skip(1)
                            .map(|arg| arg.to_string_lossy().into_owned()),
                    )
                    .collect(),
            )
        } else {
            failure
        };
        let exit = failure.exit_code();
        let mut text = failure.to_string();
        // A refused close lists its finishing steps and their commands in
        // the message (bn-1ane), and a refused --require-final its review
        // routes (bn-13gs); the JSON is not repeated after it.
        let finishing = failure.error.expected.as_ref().is_some_and(|expected| {
            expected.get(close_refusal::STEPS_KEY).is_some()
                || expected.get(review_routes::ROUTES_KEY).is_some()
        });
        // The text names what the JSON's error.expected and error.actual hold
        // (bn-3i61): a refusal's message alone does not say which inputs or
        // revisions it wanted.
        for (label, value) in [
            ("Expected", &failure.error.expected),
            ("Actual", &failure.error.actual),
        ] {
            if finishing {
                continue;
            }
            if let Some(value) = value.as_ref().filter(|value| !value.is_null()) {
                // A list whose every item the message already names adds
                // nothing to the text (bn-wp1b: an ambiguous prefix lists its
                // matches with titles).
                let named = value.as_array().is_some_and(|items| {
                    !items.is_empty()
                        && items
                            .iter()
                            .all(|item| item.as_str().is_some_and(|item| text.contains(item)))
                });
                if named {
                    continue;
                }
                text.push_str(&format!("\n{label}: {}", bounded_json(value)));
            }
        }
        if !finishing {
            push_repair(&mut text, failure.error.repair.as_ref());
        }
        // Every further refusal of the same attempt, each with its repair.
        let more = &failure.error.additional_errors;
        if !more.is_empty() {
            text.push_str(&format!(
                "\n{} more refusal(s) in this transaction:",
                more.len()
            ));
            for detail in more {
                text.push_str("\n- ");
                if let Some(path) = detail.path.as_deref().filter(|path| !path.is_empty()) {
                    text.push_str(&format!("{path}: "));
                }
                text.push_str(&detail.message);
                let mut repair = String::new();
                push_repair(&mut repair, detail.repair.as_ref());
                text.push_str(&repair.replace('\n', "\n  "));
            }
        }
        Self {
            exit,
            ..Self::new(failure, text)
        }
    }
}

/// A JSON value on one line, at most 600 characters; the JSON form has all of it.
fn bounded_json(value: &Value) -> String {
    const LIMIT: usize = 600;
    let text = value.to_string();
    if text.chars().count() <= LIMIT {
        return text;
    }
    let cut: String = text.chars().take(LIMIT).collect();
    format!("{cut}… (truncated; --format json has all of it)")
}

fn push_repair(text: &mut String, repair: Option<&investigation_core::wire::Repair>) {
    if let Some(repair) = repair {
        if let Some(argv) = &repair.argv {
            text.push_str(&format!("\nRetry or inspect with {}", display_argv(argv)));
        }
        if let Some(schema) = &repair.schema {
            text.push_str(&format!("\nSee investigation schema {schema}"));
        }
    }
}

/// Read presentation switches before clap validates the rest of the command.
/// Stop at the positional separator so an operand named --json stays an operand.
fn requested_format(args: &[OsString]) -> Format {
    // `pretty` renders as text: there is no separate terminal rendering, and
    // a terminal and a pipe therefore receive the same output.
    let mut format = match env::var("FORMAT").as_deref() {
        Ok("json") => Format::Json,
        _ => Format::Text,
    };
    let mut args = args.iter().skip(1).peekable();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--") => break,
            Some("--json" | "--format=json") => format = Format::Json,
            Some("--format=text" | "--format=pretty") => format = Format::Text,
            Some("--format") => match args.peek().and_then(|arg| arg.to_str()) {
                Some("json") => {
                    args.next();
                    format = Format::Json;
                }
                Some("text" | "pretty") => {
                    args.next();
                    format = Format::Text;
                }
                _ => {}
            },
            _ => {}
        }
    }
    format
}

fn dispatch(cli: Cli) -> Result<Output, Failure> {
    let global = cli.global;
    match cli.command {
        Commands::Schema(args) => schema::describe(args, &global),
        Commands::Init {
            path,
            no_vault,
            existing_vault,
            managed_prefix,
            import_roots,
            nested,
        } => init(
            path.as_deref(),
            !no_vault,
            &import_roots,
            nested,
            existing_vault
                .as_deref()
                .map(|vault| (vault, managed_prefix.as_deref())),
            &global,
        ),
        Commands::Demo(args) => demo::run(args),
        Commands::Discover(args) => discover::run(&global, args),
        Commands::Onboard => onboard::run(&global),
        Commands::Docs(args) => docs::run(args),
        Commands::Method(command) => guide::method(command, &global),
        Commands::Workspace(WorkspaceCommand::Doctor(args)) => doctor::run(args, &global),
        Commands::Workspace(WorkspaceCommand::Config(command)) => config::run(&global, command),
        Commands::Workspace(WorkspaceCommand::Repair(RepairCommand::Layout(args))) => {
            layout_repair::run(&global, args)
        }
        Commands::Integration(command) => integration::run(command),
        Commands::Archive(command) => archive::run(command, &global),
        Commands::Vault(VaultTop::ObsidianSetup(args)) => {
            obsidian_setup::run(obsidian_setup::ObsidianCommand::Setup(args))
        }
        Commands::Web(args) => web::run(&global, args),
        Commands::Version => Ok(version_output(format!(
            "{PROGRAM_NAME} {}",
            env!("CARGO_PKG_VERSION")
        ))),
        command => {
            // start creates the workspace when there is none (bn-h5r7), so
            // a first case is one command.
            let created = match &command {
                Commands::Start {
                    attach, dry_run, ..
                } if !dry_run => first_use::start_workspace(&global, attach)?,
                _ => None,
            };
            let workspace = match &created {
                Some(created) => open_workspace(Some(&created.root))?,
                None => open_workspace(global.workspace.as_deref())?,
            };
            let mut store = Store::open(workspace);
            let concise_start = matches!(&command, Commands::Start { concise: true, .. });
            let is_lookup = matches!(command, Commands::Receipt { .. });
            let mut output = dispatch_open(&mut store, &global, command)?;
            if !is_lookup {
                handoff::add_to_receipt(
                    &mut store,
                    global.case.as_deref(),
                    &mut output,
                    concise_start,
                )?;
            }
            if let Some(created) = created {
                first_use::announce_created(&mut output, &created, concise_start);
            }
            Ok(output)
        }
    }
}

fn dispatch_open(store: &mut Store, global: &Global, command: Commands) -> Result<Output, Failure> {
    {
        {
            match command {
                Commands::Batch {
                    input,
                    command_id,
                    print_envelope,
                    atomic,
                    concise,
                    dry_run,
                } => dry_run::run(store, dry_run, |store| {
                    batch::run(
                        store,
                        global,
                        &input,
                        command_id.clone(),
                        print_envelope,
                        !dry_run,
                        atomic,
                        concise,
                    )
                }),
                Commands::Record { input, dry_run } => {
                    dry_run::run(store, dry_run, |store| record(store, global, &input))
                }
                Commands::Source(SourceCommand::Ingest { input, dry_run }) => {
                    dry_run::run(store, dry_run, |store| {
                        evidence::ingest(store, global, &input)
                    })
                }
                Commands::Source(SourceCommand::Read(command)) => {
                    evidence::read(store, global, command)
                }
                Commands::Source(SourceCommand::List) => evidence::list(store, global),
                Commands::Case(CaseCommand::List) => selection::case_list(store),
                Commands::Case(CaseCommand::Finish) => case_finish::run(store, global),
                Commands::Start {
                    question,
                    attach,
                    command_id,
                    concise,
                    dry_run,
                } => dry_run::run(store, dry_run, |store| {
                    evidence::start(
                        store,
                        global,
                        &question,
                        &attach,
                        command_id.as_deref(),
                        concise,
                    )
                }),
                Commands::Capture(command) => capture::run(store, global, command),
                Commands::Receipt { key } => lookup_receipt(store, global, &key),
                Commands::Show {
                    id,
                    depth,
                    at,
                    all,
                    snapshot,
                } => show(store, global, &id, depth, at, all, &snapshot),
                Commands::Brief(args) => brief(store, global, args),
                Commands::Report(args) => report::run(
                    store,
                    global,
                    args,
                    requested_format(&env::args_os().collect::<Vec<_>>()),
                ),
                Commands::Explain(args) => explain::run(store, global, args),
                Commands::Next { limit, snapshot } => {
                    next::run(store, global, usize::from(limit), &snapshot)
                }
                Commands::Gaps(GapsCommand::List(args)) => frontier::run(store, global, args),
                Commands::Gaps(GapsCommand::Audit(args)) => blindspots::run(store, global, args),
                Commands::Search(args) => search::run(store, global, args),
                Commands::Review(ReviewCommand::Retrospective(args)) => {
                    retrospective::run(store, global, args)
                }
                Commands::Retrospective(RetrospectiveCommand::Draft(args)) => {
                    retrospective::draft(store, global, args)
                }
                Commands::Review(ReviewCommand::Calibration(args)) => {
                    calibration::run(store, global, args)
                }
                Commands::Review(ReviewCommand::Queue(args)) => {
                    review_queue::run(store, global, args)
                }
                Commands::Review(ReviewCommand::Packet(args)) => {
                    review_packet::run(store, global, args)
                }
                Commands::Workspace(WorkspaceCommand::Check) => check(store),
                Commands::Workspace(WorkspaceCommand::Exposure(args)) => {
                    exposure::run(store, global, args)
                }
                Commands::Workspace(WorkspaceCommand::Retention(command)) => {
                    retention::run(store, global, command)
                }
                Commands::Vault(VaultTop::Vault(command)) => vault::run(store, global, command),
                Commands::Export(args) => export::run(store, global, args),
                Commands::Workspace(WorkspaceCommand::Migrate(args)) => migrate::run(store, &args),
                Commands::Workspace(WorkspaceCommand::Repair(RepairCommand::Staging {
                    handle,
                })) => capture::retire(store, handle.as_deref()),
                Commands::Workspace(WorkspaceCommand::Repair(RepairCommand::Journal(args))) => {
                    journal_repair::run(store, &args)
                }
                Commands::Workspace(WorkspaceCommand::Repair(RepairCommand::Index)) => {
                    let cases = store.repair_index()?;
                    let text = format!("index  rebuilt  {} case(s)", cases.len());
                    Ok(Output::success(
                        "index_rebuilt",
                        json!({ "cases": cases }),
                        text,
                    ))
                }
                Commands::Schema(_)
                | Commands::Init { .. }
                | Commands::Demo(_)
                | Commands::Discover(_)
                | Commands::Onboard
                | Commands::Docs(_)
                | Commands::Method(_)
                | Commands::Workspace(WorkspaceCommand::Doctor(_) | WorkspaceCommand::Config(_))
                | Commands::Workspace(WorkspaceCommand::Repair(RepairCommand::Layout(_)))
                | Commands::Integration(_)
                | Commands::Archive(_)
                | Commands::Vault(VaultTop::ObsidianSetup(_))
                | Commands::Web(_)
                | Commands::Version => {
                    unreachable!("workspace-independent command")
                }
            }
        }
    }
}

fn show(
    store: &mut Store,
    global: &Global,
    selector: &str,
    depth: ViewDepth,
    at: Option<u64>,
    all: bool,
    pin: &snapshot::SnapshotArgs,
) -> Result<Output, Failure> {
    let case = selection::select_case_for(store, global.case.as_deref(), selector)?;
    let mut retry = workspace_argv(store.workspace());
    retry.extend([
        "--case".into(),
        case.to_string(),
        "show".into(),
        selector.into(),
        "--format".into(),
        "json".into(),
    ]);
    let pinned = snapshot::resolve(store.case(case)?, pin, retry)?;
    show_pinned(store, &pinned, case, selector, depth, at, all)
}

/// `show` of one record of `case` at the snapshot `pinned` already resolved,
/// so that a reader of many records verifies the case once (`web`).
pub(crate) fn show_pinned(
    store: &mut Store,
    pinned: &snapshot::Pinned,
    case: investigation_core::identity::Id,
    selector: &str,
    depth: ViewDepth,
    at: Option<u64>,
    all: bool,
) -> Result<Output, Failure> {
    let replay = pinned.read();
    let today = pinned.today();
    let mut prefix = workspace_argv(store.workspace());
    prefix.extend(["--case".into(), case.to_string()]);
    let records = brief::follow_up(&prefix, &["brief"]);
    let id = resolve_prefix(
        selector,
        replay.state.records().map(|record| record.header.id),
    )
    .map_err(|error| match error {
        ResolveError::InvalidPrefix => Failure::new(
            ErrorCode::InvalidInput,
            "Supply an ID or unique typed prefix.",
        )
        .at("/id")
        .with_argv(records),
        ResolveError::NotFound => Failure::new(
            ErrorCode::UnknownReference,
            "No record in this case matches that ID.",
        )
        .at("/id")
        .with_argv(records),
        ResolveError::Ambiguous(candidates) => {
            views::ambiguous_reference(&replay.state, &candidates, "/id", "Use a full ID.")
        }
    })?;
    let record = match at {
        Some(revision) => replay.state.revision(RevisionRef { id, revision }),
        None => replay.state.current(id),
    };
    let index = FreshnessIndex::build(&replay.state, case);
    let effective = record
        .map(|record| views::effective_state_as_of(store, replay, &index, record, today))
        .unwrap_or_default();
    let mut view = views::show_record_revision(replay, today, id, at, depth, &effective)
        .map_err(|error| Failure::new(ErrorCode::UnknownReference, error.to_string()))?;
    if let Some(label) = pinned.label() {
        view["historical_read"] = label;
    }
    // A bounded evidence list names the read that lists it whole (bn-1m4q).
    if let Some(record) = record
        && view["omitted_evidence_refs"].as_u64().is_some()
    {
        if all {
            view["evidence_refs"] = json!(views::basis_evidence(replay, record));
            view["omitted_evidence_refs"] = json!(0);
        } else if view["omitted_evidence_refs"]
            .as_u64()
            .is_some_and(|n| n > 0)
        {
            let mut argv = prefix.clone();
            argv.extend(["show".into(), id.to_string()]);
            if let Some(revision) = at {
                argv.extend(["--at".into(), revision.to_string()]);
            }
            argv.extend(
                snapshot::pin_argv(&replay.snapshot)
                    .into_iter()
                    .filter(|_| pinned.label().is_some()),
            );
            argv.extend(["--depth".into(), "full".into(), "--all".into()]);
            view["omitted_evidence_argv"] = json!(argv);
        }
    }
    if view["content_state"] != "restricted"
        && let Some((key, origins)) =
            record.and_then(|record| views::origin_projection(replay, record))
    {
        view[key] = origins;
    }
    if view["content_state"] != "restricted"
        && at.is_none()
        && let Some(record) = record
    {
        for (key, links) in views::revision_projection(store, replay, today, record) {
            view[key] = links;
        }
    }
    if view["content_state"] != "restricted"
        && at.is_none()
        && let Some(record) = record
    {
        synopsis::show_fields(
            &mut view,
            &replay.state,
            today.unwrap_or(&replay.state),
            &index,
            record,
            depth,
        );
        inherited_trust::synopsis_fields(&mut view, replay, depth);
    }
    if depth != ViewDepth::Title
        && view["content_state"] != "restricted"
        && id.kind() == investigation_core::identity::Kind::Hypothesis
        && let Some(record) = record
    {
        view["rivals"] = views::rivals(replay, today, record);
    }
    if depth == ViewDepth::Full
        && at.is_none()
        && let Some(record) = record
    {
        if view["content_state"] != "restricted"
            && let Some(basis) = views::review_basis(replay, record)
        {
            view["review_basis"] = basis;
        }
        if id.kind() == investigation_core::identity::Kind::Question {
            view["pareto"] = json!(investigation_core::decision_ops::pareto(
                &replay.state,
                case,
                id
            )?);
            if let Some(analysis) =
                investigation_core::weighting::weighted_analysis(&replay.state, case, id)?
            {
                view["weighted_analysis"] = json!(analysis);
            }
        }
        if id.kind() == investigation_core::identity::Kind::Case {
            view["method_packs"] = json!(store.method_packs(&replay.state, case, None)?);
        }
    }
    // An Observation's citation: the file and lines of its quote, and the
    // read that prints them (bn-1sob).
    // One citation per quoted passage (ADR 0034): the first as `citation`,
    // the rest, when any, as `more_citations`.
    let citations = if depth != ViewDepth::Title && view["content_state"] != "restricted" {
        record.map_or_else(Vec::new, |record| {
            citation::of_record(store, &replay.state, today, record)
        })
    } else {
        Vec::new()
    };
    if let Some((first, more)) = citations.split_first() {
        view["citation"] = json!(first);
        if !more.is_empty() {
            view["more_citations"] = json!(more);
        }
    }
    // Who cites this record (bn-1o6o). Current records only: a historical
    // read (`--at`) shows an old revision, and the reverse links of today
    // would not belong to it.
    let mut cited_more = String::new();
    if depth != ViewDepth::Title
        && at.is_none()
        && view["content_state"] != "restricted"
        && record.is_some()
    {
        let limit = (!all).then_some(views::CITED_BY_SHOWN);
        let (listed, total) = views::cited_by(
            &replay.state,
            today.unwrap_or(&replay.state),
            case,
            id,
            limit,
        );
        if total > listed.len() {
            let mut argv = prefix.clone();
            argv.extend(["show".into(), id.to_string(), "--all".into()]);
            argv.extend(
                snapshot::pin_argv(&replay.snapshot)
                    .into_iter()
                    .filter(|_| pinned.label().is_some()),
            );
            cited_more = display_argv(&argv);
            view["cited_by_argv"] = json!(argv);
        }
        view["cited_by"] = json!(listed);
        view["cited_by_total"] = json!(total);
    }
    let text = views::authored_text_lines(&mut view);
    let mut text = format!("{id}  {text}");
    for line in citations
        .iter()
        .flat_map(|citation| citation::show_lines(citation, &prefix))
    {
        text.push('\n');
        text.push_str(&line);
    }
    // What a conclusion confirms, rules out and what would change it (ADR
    // 0029), in plain words.
    for line in views::account_lines(&view["account"]) {
        text.push('\n');
        text.push_str(&line);
    }
    text.push_str(&views::challenges_text(&view));
    text.push_str(&views::objection_text(&view));
    text.push_str(&views::rivals_text(&view));
    text.push_str(&views::cited_by_text(&view, &cited_more));
    text.push_str(&synopsis::text_line(&view));
    text.push_str(&inherited_trust::text(&view));
    text.push_str(&investigation_core::confidence::text(&view));
    text.push_str(&investigation_core::likelihood::text(&view));
    text.push_str(&investigation_core::review_independence::text(&view));
    text.push_str(&investigation_core::coverage::text(&view));
    if depth == ViewDepth::Full {
        let next = view_text::show_full_argv(&prefix, id, at, &replay.snapshot);
        let text = view_text::show_full(&view, &text, &next);
        return Ok(Output::success("record_shown", view, text));
    }
    // The full view prints every recorded field whole; a bounded one says
    // which title it cut and the cheapest read that prints the whole text
    // (bn-h778, bn-30cw). At summary depth a record whose summary holds its
    // whole text is not listed: this output already prints it.
    let shown = id.to_string();
    let shown_whole =
        depth == ViewDepth::Summary && record.is_some_and(views::summary_prints_title);
    if let Some(line) = views::cut_titles_line(&view, &prefix, |cut| {
        (!(shown_whole && cut == shown)).then(|| views::whole_title_read(&replay.state, cut))
    }) {
        text.push('\n');
        text.push_str(&line);
    }
    if depth == ViewDepth::Summary {
        let whole = view_text::show_full_argv(&prefix, id, at, &replay.snapshot);
        let text = view_text::show_summary(&view, &text, &whole);
        return Ok(Output::success("record_shown", view, text));
    }
    Ok(Output::success("record_shown", view, text))
}

fn brief(store: &mut Store, global: &Global, args: brief::Args) -> Result<Output, Failure> {
    // Text defaults to the compact level (bn-36nm: the standard text
    // repeated each observation's quote in its summary and citation); JSON
    // keeps the standard level, its published default.
    let level = args.level.unwrap_or(
        if requested_format(&env::args_os().collect::<Vec<_>>()) == Format::Json {
            brief::BriefLevel::Standard
        } else {
            brief::BriefLevel::Compact
        },
    );
    let case = selection::select_case(store, global.case.as_deref())?;
    let mut prefix = workspace_argv(store.workspace());
    prefix.extend(["--case".into(), case.to_string()]);
    let orientation = level == brief::BriefLevel::Orientation;
    let retry = brief::follow_up(&prefix, &["brief"]);
    let pinned = snapshot::resolve(store.case(case)?, &args.snapshot, retry)?;
    let replay = pinned.read();
    let today = pinned.today();
    if orientation && let Some(since) = &args.since {
        let mut tail = vec!["brief", "--since", since.as_str(), "--level", "compact"];
        let pin = snapshot::pin_argv(&replay.snapshot);
        tail.extend(pin.iter().map(String::as_str));
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--level orientation reads one snapshot; use --level compact with --since.",
        )
        .at("--level")
        .with_argv(brief::follow_up(&prefix, &tail)));
    }
    // The default (summary) depth: the case's state, caveats and evidence
    // without the stored record (bn-2c08).
    let mut argv = prefix.clone();
    argv.extend(["show".into(), case.to_string()]);
    argv.extend(snapshot::pin_argv(&replay.snapshot));
    argv.extend(["--format".into(), "json".into()]);
    let inventory = enumerate_gaps(&replay.state, &replay.snapshot, case)?;
    let next = rank_next(&replay.state, &inventory, 3);
    // As in `next` and `frontier`: a sparse choice's inventory holds hundreds
    // of thousands of gaps, and the brief need not wait on freeing them.
    investigation_store::store::free_later(inventory);
    let index = FreshnessIndex::build(&replay.state, case);
    let mut effective = replay
        .state
        .current(case)
        .map(|record| views::effective_state_as_of(store, replay, &index, record, today))
        .unwrap_or_default();
    let primary = investigation_core::brief_select::primary_outcome(&replay.state);
    let outcomes: Vec<_> = replay
        .state
        .records()
        .filter(|record| {
            matches!(
                record.header.id.kind(),
                investigation_core::identity::Kind::Conclusion
                    | investigation_core::identity::Kind::Decision
            )
        })
        .collect();
    let evidence = replay.state.records().filter(|record| {
        matches!(
            record.header.id.kind(),
            investigation_core::identity::Kind::Observation
                | investigation_core::identity::Kind::Comparison
        )
    });
    let record_effective: std::collections::BTreeMap<_, _> = outcomes
        .iter()
        .copied()
        .chain(evidence)
        .filter(|record| {
            !orientation || primary.is_some_and(|primary| primary.header.id == record.header.id)
        })
        .map(|record| {
            (
                record.header.id,
                views::effective_state_as_of(store, replay, &index, record, today),
            )
        })
        .collect();
    if let Some(primary) = primary {
        let overlay = &record_effective[&primary.header.id];
        effective.material_caveat = overlay.material_caveat.clone();
        effective.contradiction = overlay.contradiction.clone();
    }
    // A gap that names a record the brief's default audience may not see is
    // left out, as `show` leaves out such a record (ADR 0029 item 3).
    let classifier =
        investigation_core::classification::Classifier::new(today.unwrap_or(&replay.state));
    let policy = investigation_core::classification::AudiencePolicy::default();
    let shown = |item: &&investigation_core::next_rank::Recommendation| {
        item.subject_refs.iter().all(|reference| {
            replay.state.current(reference.id).is_none_or(|record| {
                classifier.may_show(
                    record,
                    investigation_core::classification::Field::Title,
                    &policy,
                )
            })
        })
    };
    // The brief is a hand-off within a byte budget: it names a finishing
    // step (ADR 0031) only when that step is the first thing to do, and then
    // only that one; `next` lists the rest.
    let visible: Vec<_> = next.recommendations.iter().filter(shown).collect();
    let recommendations: Vec<_> = visible
        .iter()
        .copied()
        .enumerate()
        .filter(|(index, item)| {
            *index == 0 || investigation_core::finishing::finishing_rank(&item.rule_id) == 0
        })
        .map(|(_, item)| item)
        .collect();
    let left_out = visible.len() - recommendations.len();
    effective.gaps.push(json!({
        "snapshot":next.snapshot,
        "rule_version":next.rule_version,
        "counts":next.counts,
        "recommendations":recommendations.iter().map(|item| json!({
            "action_id":item.action_id,"gap_id":item.gap_id,"rule_id":item.rule_id,
            "subject_refs":item.subject_refs,"purpose":item.purpose,
            "status_prerequisites":item.prerequisites,"unresolved_fields":item.unresolved_fields,
            "schema_operation":item.schema_operation,"external_effects":item.external_effects,
            "outcome_branches":item.outcome_branches,"deferral_alternative":item.deferral_alternative
        })).collect::<Vec<_>>(),
        "remaining_recommendations":next.remaining_recommendations + left_out,
        "limits":next.limits
    }));
    let inputs = BriefInputs {
        effective,
        next_actions: vec![json!({"kind":"local_read","argv":argv,"snapshot":replay.snapshot})],
        record_effective,
        omissions: synopsis::brief_omission(
            &replay.state,
            today.unwrap_or(&replay.state),
            &index,
            &workspace_argv(store.workspace()),
            &snapshot::pin_argv(&replay.snapshot),
        )
        .into_iter()
        .collect(),
        primary_outcome: primary.map(|record| record.header.id),
        historical: pinned.label(),
        read_prefix: prefix.clone(),
        // A brief of the case shows citations at every level (bn-36nm: the
        // compact default keeps each quote once, in its cite line).
        citations: if args.since.is_none() && !orientation {
            citation::citations(store, replay, today)
        } else {
            Default::default()
        },
        // A compact brief with no budget given keeps the header and every
        // cite line, then a fixed room (bn-2i3f).
        compact_room: (args.max_bytes.is_none() && args.since.is_none())
            .then_some(brief::COMPACT_ROOM),
        ..BriefInputs::default()
    };
    // A current read also names files in the import roots that the case
    // holds no copy of (bn-2da7); the section's bytes come off the budget.
    let unretained = (!orientation && pinned.label().is_none())
        .then(|| unretained::section(store.workspace(), &replay.state))
        .flatten();
    let reserved = unretained.as_ref().map_or(0, |section| {
        brief::encoded_len(&json!({"unretained": section}))
    });
    let max_bytes = args.max_bytes.unwrap_or(brief::DEFAULT_MAX_BYTES);
    let budget = max_bytes.saturating_sub(1 + reserved);
    let brief::BriefView {
        value: mut view,
        omitted_observation_read,
    } = match &args.since {
        Some(since) => {
            let since = brief_delta::resolve_since(replay, since, &prefix)?;
            brief_delta::delta(store, replay, today, &since, level, budget, &inputs).map(|value| {
                brief::BriefView {
                    value,
                    omitted_observation_read: None,
                }
            })
        }
        None => brief::brief(replay, today, &index, level, budget, &inputs),
    }
    .map_err(|error| {
        let mut failure =
            Failure::new(ErrorCode::BudgetTooSmall, error.to_string()).at("/max_bytes");
        let minimum = error.minimum_bytes + 1 + reserved;
        failure.error.expected = Some(json!({"minimum_bytes":minimum}));
        failure.error.actual = Some(json!({"requested_bytes":max_bytes}));
        let minimum = minimum.to_string();
        let mut tail = vec!["brief", "--level", level.as_str(), "--max-bytes", &minimum];
        if let Some(since) = &args.since {
            tail.extend(["--since", since]);
        }
        let pin = snapshot::pin_argv(&replay.snapshot);
        tail.extend(pin.iter().map(String::as_str));
        failure.with_argv(brief::follow_up(&prefix, &tail))
    })?;
    if orientation {
        let text = brief::orientation_text(&view);
        return Ok(Output::new(view, text));
    }
    let mut text = view_text::brief(&view, omitted_observation_read.as_deref());
    // Each record a batch label names shows it beside its ID, so a later
    // batch can write `@o1` without a list kept by hand (bn-164c).
    let mut labels = brief::id_labels(&shortcuts::case_labels(replay));
    if !labels.is_empty() {
        // Keep every label when possible. If the optional map would exceed
        // the response budget, retry with only IDs present in the structured
        // brief, then omit labels if even that subset does not fit.
        fn collect_ids(value: &Value, ids: &mut std::collections::BTreeSet<String>) {
            match value {
                Value::Object(object) => {
                    if let Some(id) = object.get("id").and_then(Value::as_str) {
                        ids.insert(id.to_owned());
                    }
                    for value in object.values() {
                        collect_ids(value, ids);
                    }
                }
                Value::Array(values) => {
                    for value in values {
                        collect_ids(value, ids);
                    }
                }
                _ => {}
            }
        }
        view["labels"] = json!(labels);
        if brief::encoded_len(&view) > budget {
            let mut shown_ids = std::collections::BTreeSet::new();
            collect_ids(&view, &mut shown_ids);
            labels.retain(|id, _| shown_ids.contains(id));
            if labels.is_empty() {
                if let Some(object) = view.as_object_mut() {
                    let _ = object.remove("labels");
                }
            } else {
                view["labels"] = json!(labels);
                if brief::encoded_len(&view) > budget {
                    labels.clear();
                    if let Some(object) = view.as_object_mut() {
                        let _ = object.remove("labels");
                    }
                }
            }
        }
        text = brief::annotate_labels(&text, &labels);
    }
    if let Some(line) = views::cut_titles_line(&view, &prefix, |cut| {
        Some(views::whole_title_read(&replay.state, cut))
    }) {
        let at = ["\nLimit: ", "\nNext: "]
            .iter()
            .filter_map(|marker| text.find(marker))
            .min()
            .unwrap_or(text.len());
        text.insert_str(at, &format!("\n{line}"));
    }
    if let Some(section) = unretained {
        let at = ["\nLimit: ", "\nNext: "]
            .iter()
            .filter_map(|marker| text.find(marker))
            .min()
            .unwrap_or(text.len());
        text.insert_str(at, &format!("\n{}", unretained::text(&section)));
        view["unretained"] = section;
    }
    Ok(Output::new(view, text))
}

fn init(
    path: Option<&Path>,
    vault: bool,
    import_roots: &[PathBuf],
    nested: bool,
    existing: Option<(&Path, Option<&str>)>,
    global: &Global,
) -> Result<Output, Failure> {
    let (path, flag) = first_use::init_destination(path, global.workspace.as_deref())?;
    if let Some(failure) = first_use::nested_init_refusal(path).filter(|_| !nested) {
        return Err(failure.at(flag.unwrap_or("PATH")));
    }
    let existing = existing
        .map(|(vault, prefix)| init_existing::check(vault, prefix, path))
        .transpose()?;
    let import_roots = import_roots
        .iter()
        .map(|root| {
            std::fs::canonicalize(root)
                .ok()
                .filter(|root| root.is_dir())
                .ok_or_else(|| {
                    let failure = Failure::new(
                        ErrorCode::InvalidInput,
                        format!(
                            "Import root {} is not an existing directory. Name the directory that holds the files.",
                            root.display()
                        ),
                    )
                    .at("--import-root");
                    match first_use::import_root_repair(root).and_then(|parent| {
                        first_use::with_replaced_value(env::args_os(), "--import-root", root, &parent)
                    }) {
                        Some(argv) => failure.with_argv(argv),
                        None => failure,
                    }
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut added = Vec::new();
    let mut setting_changed = None;
    let setting = existing
        .as_ref()
        .map(|setting| (setting.vault.clone(), setting.prefix.clone()));
    let (workspace, result) =
        match Workspace::init_with_settings(path, vault, &import_roots, setting) {
            Ok(workspace) => (workspace, "initialized"),
            Err(error @ WorkspaceError::WorkspaceAlreadyExists(_)) => {
                if path.join("investigation.toml").is_file() {
                    let mut workspace = Workspace::open(path).map_err(workspace_failure)?;
                    selection::refuse_unwritable(&workspace)?;
                    if let Some(setting) = &existing {
                        setting_changed = Some(init_existing::apply(&mut workspace, setting)?);
                    }
                    added = workspace
                        .add_import_roots(&import_roots)
                        .map_err(|error| workspace_failure(error).at("--import-root"))?;
                    let result = if setting_changed == Some(true) {
                        "existing_vault_set"
                    } else if added.is_empty() {
                        "already_initialized"
                    } else {
                        "import_roots_added"
                    };
                    (workspace, result)
                } else {
                    return Err(first_use::nonempty_init_repair(
                        workspace_failure(error),
                        path,
                        flag,
                        import_roots.is_empty(),
                    ));
                }
            }
            Err(error @ WorkspaceError::InvalidImportRoot(_)) => {
                return Err(workspace_failure(error).at("--import-root"));
            }
            Err(error) => return Err(workspace_failure(error)),
        };
    let actor_setting = match &global.actor {
        Some(actor) => {
            let previous = workspace
                .set_local_actor(actor)
                .map_err(|error| workspace_failure(error).at("--actor"))?;
            Some((actor.clone(), previous))
        }
        None => None,
    };
    let local_actor = match &actor_setting {
        Some((actor, _)) => Some(actor.clone()),
        None => workspace.local_actor().map_err(workspace_failure)?,
    };
    let vault = workspace.config().vault_policy.uses_workspace_vault();
    let path = workspace.root().to_string_lossy();
    let configured_roots = &workspace.config().import_roots;
    let start = first_use::start_step(&path, local_actor.as_ref());
    let mut text = format!(
        "{}  {result}  {path}\nstate/  canonical\ncache/  disposable\nlocal/  machine-local\n{}",
        workspace.id(),
        if vault {
            "vault/  optional projection\n"
        } else {
            ""
        },
    );
    let projection = existing
        .as_ref()
        .map(|setting| init_existing::describe(setting, setting_changed));
    if let Some((_, line)) = &projection {
        text.push_str(line);
    }
    for root in configured_roots {
        let state = if added.contains(root) { "  added" } else { "" };
        text.push_str(&format!("import root  {}{state}\n", root.display()));
    }
    if let Some((actor, previous)) = &actor_setting {
        text.push_str(&first_use::actor_setting_text(actor, previous.as_ref()));
    }
    text.push_str(&first_use::start_text(&path, false, local_actor.as_ref()));
    if configured_roots.is_empty() {
        text.push_str(&format!(
            "\nNo import roots are configured, so FILE paths are refused. {}",
            first_use::import_root_advice(&workspace)
        ));
    }
    let mut value = json!({
        "workspace": path,
        "workspace_id": workspace.id(),
        "genesis_sequence": workspace.sequence(),
        "layout": {
            "canonical": "state/",
            "disposable": "cache/",
            "machine_local": "local/",
            "projection": vault.then_some("vault/"),
        },
        "import_roots": configured_roots,
        "added_import_roots": added,
        "next": [start]
    });
    if let Some((actor, previous)) = &actor_setting {
        value["actor_setting"] = first_use::actor_setting_value(actor, previous.as_ref());
    }
    if let Some((projection, _)) = projection {
        value["projection"] = projection;
    }
    Ok(Output::success(result, value, text))
}

pub(crate) fn read_input(path: &Path) -> Result<Vec<u8>, Failure> {
    let read = |error| {
        let hint = if path.to_string_lossy().trim_start().starts_with(['{', '[']) {
            " --input takes a file path; pass - and pipe inline JSON on stdin."
        } else {
            ""
        };
        Failure::new(
            ErrorCode::IoFailure,
            format!("Read input {}: {error}.{hint}", path.display()),
        )
        .at("--input")
    };
    let mut bytes = Vec::new();
    let limit = MAX_REQUEST_BYTES as u64 + 1;
    if path == Path::new("-") {
        io::stdin()
            .lock()
            .take(limit)
            .read_to_end(&mut bytes)
            .map_err(read)?;
    } else {
        File::open(path)
            .map_err(read)?
            .take(limit)
            .read_to_end(&mut bytes)
            .map_err(read)?;
    }
    Ok(bytes)
}

fn record(store: &mut Store, global: &Global, input: &Path) -> Result<Output, Failure> {
    let input = fill_envelope(store, global, read_input(input)?)?;
    let (mut command, _) = RecordCommand::parse(&input)?;
    let input = inherited_trust::declare_session(global, &mut command, input)?;
    select_actor(
        store.workspace(),
        global.actor.as_ref(),
        Some(&command.actor),
    )?;
    require_case_agreement(store, global.case.as_deref(), command.case_id)?;
    let mut receipt = store.record(&input).map_err(|failure| {
        let failure = record_repair(store, &command, failure);
        let envelope = serde_json::to_value(&command).unwrap_or_default();
        quote_hint::point_record_at_nearest_passage(store, &envelope, failure)
    })?;
    if receipt.next.is_empty()
        && let (Some(case), Some(change)) = (command.case_id, receipt.updated.first())
    {
        receipt.next.push(Guidance {
            kind: GuidanceKind::LocalRead,
            argv: [
                PROGRAM_NAME.to_owned(),
                "show".to_owned(),
                change.id.to_string(),
                "--case".to_owned(),
                case.to_string(),
                "--format".to_owned(),
                "json".to_owned(),
            ]
            .into(),
        });
    }
    Ok(receipt_output(store.workspace(), receipt))
}

/// The envelope with what the command line says (bn-fvt3): `case_id` from
/// `--case`, or the selected case, when it is absent or null and the
/// transaction does not create a case; `actor` from `--actor` or the
/// workspace actor when absent. A value the envelope gives is kept, and
/// `require_case_agreement` and `select_actor` then refuse a disagreement.
/// Input that is not a JSON object is left for the parser to refuse.
fn fill_envelope(store: &mut Store, global: &Global, input: Vec<u8>) -> Result<Vec<u8>, Failure> {
    let Ok(Value::Object(mut envelope)) = serde_json::from_slice::<Value>(&input) else {
        return Ok(input);
    };
    let creates_case = envelope
        .get("operations")
        .and_then(Value::as_array)
        .and_then(|operations| operations.first())
        .and_then(|operation| operation.get("op"))
        .and_then(Value::as_str)
        == Some("case.create");
    let mut changed = false;
    if !creates_case && envelope.get("case_id").is_none_or(Value::is_null) {
        // With no --case and no single case to select, the parser refuses
        // the missing case_id at its path.
        match selection::select_case(store, global.case.as_deref()) {
            Ok(case) => {
                envelope.insert("case_id".to_owned(), json!(case));
                changed = true;
            }
            // A --case that selects nothing is the error to report.
            Err(failure) if global.case.is_some() => return Err(failure),
            Err(_) => {}
        }
    }
    if !envelope.contains_key("actor")
        && let Ok(actor) = select_actor(store.workspace(), global.actor.as_ref(), None)
    {
        envelope.insert("actor".to_owned(), json!(actor));
        changed = true;
    }
    Ok(if changed {
        serde_json::to_vec(&Value::Object(envelope)).expect("a JSON object serializes")
    } else {
        input
    })
}

fn is_extension_failure(failure: &Failure) -> bool {
    failure.error.path.as_deref().is_some_and(|path| {
        path.strip_prefix("/operations/")
            .and_then(|rest| rest.split_once('/'))
            .is_some_and(|(_, rest)| rest.starts_with("extensions"))
    }) && failure.error.repair.is_some()
}

/// Whether the refusal's repair schema names a catalog operation other than
/// the refused one.
fn names_other_operation(failure: &Failure, refused: &str) -> bool {
    failure
        .error
        .repair
        .as_ref()
        .and_then(|repair| repair.schema.as_deref())
        .is_some_and(|schema| {
            schema != refused
                && investigation_core::catalog::standard_catalog()
                    .get(schema)
                    .is_some()
        })
}

/// [`record_repair_one`] for the refusal and each of its `additional_errors`,
/// so every refusal of one attempt carries a runnable repair (bn-29t7).
fn record_repair(store: &mut Store, command: &RecordCommand, mut failure: Failure) -> Failure {
    let additional = std::mem::take(&mut failure.error.additional_errors);
    let mut failure = record_repair_one(store, command, failure);
    failure.error.additional_errors = additional
        .into_iter()
        .map(|detail| {
            let mut one = Failure::new(detail.code, String::new());
            *one.error = detail;
            *record_repair_one(store, command, one).error
        })
        .collect();
    failure
}

fn record_repair_one(store: &mut Store, command: &RecordCommand, mut failure: Failure) -> Failure {
    let operation = failure
        .error
        .path
        .as_deref()
        .and_then(|path| {
            let operation = path
                .strip_prefix("/operations/")?
                .split('/')
                .next()?
                .parse::<usize>()
                .ok()?;
            command.operations.get(operation)
        })
        .or_else(|| command.operations.first());
    // A refused pack extension already names its repair (method pack adoption);
    // it is not about the operation's payload or a case-local reference.
    if is_extension_failure(&failure) {
        return with_workspace_repair(store.workspace(), failure);
    }
    // A gate or reference refusal names the refused operation's schema,
    // unless the operation already named another operation's: the step to
    // take first, such as question.resolve before an answered close or
    // option.disposition before decision.accept (bn-29t7). The same rule
    // keeps an argv the operation gave (below).
    if matches!(
        failure.error.code,
        ErrorCode::GateFailed | ErrorCode::UnknownReference
    ) && let Some(operation) = operation
        && !names_other_operation(&failure, &operation.op)
    {
        failure = failure.with_schema(&operation.op);
    }
    // An invalid payload field with no repair names its operation's schema,
    // which states the field (bn-29t7).
    if failure.error.code == ErrorCode::InvalidInput
        && failure
            .error
            .repair
            .as_ref()
            .is_none_or(|repair| repair.schema.is_none() && repair.argv.is_none())
        && failure
            .error
            .path
            .as_deref()
            .is_some_and(|path| path.contains("/payload"))
        && let Some(operation) = operation
    {
        failure = failure.with_schema(&operation.op);
    }
    if failure.error.code == ErrorCode::UnknownReference
        && let Some(case) = command.case_id
        && let Ok(replay) = store.case(case)
    {
        let expected_kind = failure.error.path.as_deref().and_then(|path| {
            let (_, pointer) = path.split_once("/payload")?;
            let value = operation?.payload.pointer(pointer)?;
            let id = value.as_str().or_else(|| value.get("id")?.as_str())?;
            id.parse::<investigation_core::identity::Id>()
                .ok()
                .map(|id| id.kind())
        });
        let refs: Vec<_> = replay
            .state
            .records()
            .filter(|record| expected_kind.is_none_or(|kind| record.header.id.kind() == kind))
            .take(3)
            .map(|record| record.reference())
            .collect();
        // A repair the operation already gave (a forward `rival_refs`
        // alias reads the schema that shows the order) is kept.
        let repaired = failure
            .error
            .repair
            .as_ref()
            .is_some_and(|repair| repair.argv.is_some());
        if let Some(first) = refs.first().filter(|_| !repaired) {
            failure = failure.with_argv(vec![
                PROGRAM_NAME.into(),
                "show".into(),
                first.id.to_string(),
                "--case".into(),
                case.to_string(),
                "--format".into(),
                "json".into(),
            ]);
        }
        failure.error.actual =
            Some(json!({"case_local_references":refs,"snapshot":replay.snapshot}));
    }
    // A repair that reads the case names the request's case, so following
    // it works in a workspace with several cases.
    if let Some(case) = command.case_id
        && let Some(argv) = failure
            .error
            .repair
            .as_mut()
            .and_then(|repair| repair.argv.as_mut())
        && argv.first().is_some_and(|program| program == PROGRAM_NAME)
        && argv.get(1).is_some_and(|name| {
            ["show", "brief", "explain", "next", "gaps", "review"].contains(&name.as_str())
        })
        && !argv.iter().any(|word| word == "--case")
    {
        // After the record ID of `show ID`, or the leaf of `gaps list`, as
        // other repairs place it.
        let at = if matches!(argv[1].as_str(), "show" | "gaps" | "review") {
            3
        } else {
            2
        }
        .min(argv.len());
        argv.splice(at..at, ["--case".to_owned(), case.to_string()]);
    }
    with_workspace_repair(store.workspace(), failure)
}

fn lookup_receipt(store: &mut Store, global: &Global, key: &str) -> Result<Output, Failure> {
    if key.is_empty() || key.chars().count() > 128 || key.chars().any(char::is_control) {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "Use a command ID with 1–128 characters and no control characters.",
        )
        .at("/command_id"));
    }
    // A lookup reads a receipt; it is not attributed itself. Without an
    // actor, the command ID names the receipt when one actor used it
    // (bn-fvt3: the old repair named a placeholder actor, whose lookup then
    // found nothing).
    let actor = match selection::read_actor(store.workspace(), global.actor.as_ref(), None) {
        Ok(actor) => actor,
        Err(failure) if global.actor.is_none() => {
            let mut actors = store
                .actors_of(key)
                .map_err(|failure| receipt_read_failure(store.workspace(), failure))?;
            match actors.len() {
                0 => return Err(failure),
                1 => actors.remove(0),
                _ => {
                    let names: Vec<String> = actors.iter().map(ToString::to_string).collect();
                    let mut argv = workspace_argv(store.workspace());
                    argv.extend([
                        "--actor".to_owned(),
                        names[0].clone(),
                        "receipt".to_owned(),
                        key.to_owned(),
                    ]);
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        format!(
                            "Several actors used command ID {key}: {}. Name one with --actor.",
                            names.join(", ")
                        ),
                    )
                    .at("/actor")
                    .with_argv(argv));
                }
            }
        }
        Err(failure) => return Err(failure),
    };
    // The defaulted actor (AGENT or the workspace actor) may not be the one
    // that wrote: the command ID's only actor then names the receipt.
    let actor = if global.actor.is_none()
        && matches!(
            store.receipt(&actor, key),
            Ok(ReceiptLookup::NotFoundAtSnapshot { .. })
        ) {
        match store.actors_of(key).as_deref() {
            Ok([only]) => only.clone(),
            _ => actor,
        }
    } else {
        actor
    };
    let selected = global
        .case
        .as_deref()
        .map(|selector| selection::select_case(store, Some(selector)))
        .transpose()
        .map_err(|failure| receipt_read_failure(store.workspace(), failure))?;
    match store
        .receipt(&actor, key)
        .map_err(|failure| receipt_read_failure(store.workspace(), failure))?
    {
        ReceiptLookup::Found { receipt } => {
            if let Some(case) = selected {
                let replay = store
                    .case(case)
                    .map_err(|failure| receipt_read_failure(store.workspace(), failure))?;
                if !replay
                    .events
                    .iter()
                    .any(|event| event.event.transaction_id == receipt.transaction_id)
                {
                    return Err(Failure::new(
                        ErrorCode::UnknownReference,
                        "The command receipt belongs to a different case.",
                    )
                    .at("/case_id"));
                }
            }
            let items = batch::receipt_items(&receipt);
            let mut output = receipt_output(store.workspace(), *receipt);
            batch::describe_batch_receipt(&mut output, key, items);
            Ok(output)
        }
        ReceiptLookup::NotFoundAtSnapshot { cases } => {
            let mut output = Output::success(
                "not_found_at_snapshot",
                json!({ "command_id": key, "actor": actor, "cases": cases }),
                format!("{key}  not_found_at_snapshot"),
            );
            // A batch stopped after its source add lines committed, by a
            // crash or a refusal (bn-b1ei): those commits are listed.
            batch::committed_source_lines(store, &actor, key, &mut output)
                .map_err(|failure| receipt_read_failure(store.workspace(), failure))?;
            Ok(output)
        }
    }
}

fn receipt_read_failure(workspace: &Workspace, mut failure: Failure) -> Failure {
    if failure.exit_code() >= 6 {
        failure.commit_status = CommitStatus::Unknown;
    }
    with_workspace_repair(workspace, failure)
}

pub(crate) fn receipt_output(workspace: &Workspace, mut receipt: Receipt) -> Output {
    if receipt.next.is_empty() {
        receipt.next.push(Guidance {
            kind: GuidanceKind::LocalRead,
            argv: [PROGRAM_NAME, "workspace", "check", "--format", "json"]
                .map(str::to_owned)
                .to_vec(),
        });
    }
    for next in &mut receipt.next {
        scope_argv(workspace, &mut next.argv);
    }
    let mut text = receipt.transaction_id.to_string();
    // A retry says so: its lines are otherwise those of the first commit.
    if receipt.result == CommitResult::AlreadyCommitted {
        text.push_str("  already_committed");
    }
    for change in receipt.created.iter().chain(&receipt.updated) {
        text.push_str(&format!("\n{}  revision {}", change.id, change.revision));
    }
    for warning in &receipt.warnings {
        text.push_str(&format!("\nWarning: {warning}"));
    }
    if let Some(next) = receipt.next.first() {
        text.push_str(&format!("\nNext: {}", display_argv(&next.argv)));
    }
    Output::new(receipt, text)
}

fn with_workspace_repair(workspace: &Workspace, mut failure: Failure) -> Failure {
    if let Some(argv) = failure
        .error
        .repair
        .as_mut()
        .and_then(|repair| repair.argv.as_mut())
    {
        scope_argv(workspace, argv);
    }
    failure
}

pub(crate) fn scope_argv(workspace: &Workspace, argv: &mut Vec<String>) {
    if argv.first().is_some_and(|program| program == PROGRAM_NAME)
        && !argv
            .get(1)
            .is_some_and(|arg| arg == "--workspace" || arg == "init")
    {
        if argv.get(1).is_some_and(|command| command == "receipt")
            && argv.get(2).is_some_and(|key| key.starts_with('-'))
        {
            let key = argv.remove(2);
            argv.extend(["--".to_owned(), key]);
        }
        argv.splice(0..1, workspace_argv(workspace));
    }
}

pub(crate) fn display_argv(argv: &[String]) -> String {
    argv.iter()
        .map(|part| {
            if !part.is_empty()
                && part.bytes().all(|byte| {
                    byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'.' | b'_' | b'/' | b'-')
                })
            {
                part.clone()
            } else {
                format!("'{}'", part.replace('\'', "'\"'\"'"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn check(store: &mut Store) -> Result<Output, Failure> {
    let mut report = store.check()?;
    let integrity_ok = report.integrity_ok();
    let mut text = format!(
        "{}  {} case(s)  {} verified blob(s)",
        if integrity_ok {
            "verified"
        } else {
            "integrity failure"
        },
        report.heads.len(),
        report.verified_blobs,
    );
    if report.reference_only_artifacts > 0 {
        text.push_str(&format!(
            "  {} reference-only artifact(s) not retained or checked",
            report.reference_only_artifacts
        ));
    }
    if report.reclaimed_blobs > 0 {
        text.push_str(&format!(
            "  {} reclaimed blob(s) that only withdrawn references record",
            report.reclaimed_blobs
        ));
    }
    for issue in &mut report.issues {
        text.push_str(&format!("\n{}  {}", issue.code, issue.reason));
        if let Some(argv) = &mut issue.repair {
            scope_argv(store.workspace(), argv);
            text.push_str(&format!("\nRepair: {}", display_argv(argv)));
        }
    }
    let workspace = store.workspace();
    if let Some(fork) = workspace.fork() {
        text.push_str(&format!(
            "\nworkspace {}  fork of {} at recovery head {}",
            workspace.id(),
            fork.origin_workspace_id,
            fork.origin_recovery_head
        ));
    }
    let mut report = serde_json::to_value(report).expect("check report serializes");
    report["workspace_id"] = json!(workspace.id());
    if let Some(fork) = workspace.fork() {
        report["fork"] = json!(fork);
    }
    if let Ok((format, _)) = store.format_status() {
        report["format"] = json!(format);
    }
    let mut output = Output::success("checked", report, text);
    output.value["ok"] = json!(integrity_ok);
    if !integrity_ok {
        output.exit = ErrorCode::IntegrityFailure.exit_code();
    }
    Ok(output)
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().collect();
    logging::init(&args);
    let format = requested_format(&args);
    let mut parser = help_teach::command_tree();
    let help = help_argv(&parser, &args);
    // Parse in place: cloning the whole tree first cost several ms on every
    // process start (bn-2dba). The error paths below build a fresh, unbuilt
    // tree, as they had before the parse built this one.
    let parsed = parser
        .try_get_matches_from_mut(&args)
        .or_else(|error| spread_and_parse(&args, error));
    let mut output = match parsed {
        Ok(mut matches) => {
            // `open_workspace` refuses a write this program must not make
            // to the workspace's format (W11.15, ADR 0014).
            selection::note_write_intent(read_only::writing_command(&matches));
            if let Some(refusal) = read_only::refusal(&matches) {
                Output::failure(refusal)
            } else if let Some((kind, global, page)) = noun_list::from_matches(&mut matches) {
                open_workspace(global.workspace.as_deref())
                    .map(Store::open)
                    .and_then(|mut store| noun_list::run(&mut store, &global, kind, page))
                    .unwrap_or_else(Output::failure)
            } else if let Some(shortcut) = shortcuts::from_matches(&mut matches) {
                dispatch_shortcut(shortcut).unwrap_or_else(Output::failure)
            } else {
                match Cli::from_arg_matches_mut(&mut matches) {
                    Ok(cli) => dispatch(cli).unwrap_or_else(Output::failure),
                    Err(error) => parse_error(error, help),
                }
            }
        }
        Err(error) => first_use::parse_repair(&error, &help_teach::command_tree(), &args)
            .map_or_else(|| parse_error(error, help), Output::failure),
    };
    // Every write's receipt names its actor and where it came from (bn-2wct).
    selection::stamp_attribution(&mut output);
    review_queue::stamp(&mut output);

    // Authored and recorded text never reaches a terminal with a literal
    // control, bidirectional override or invisible character.
    // A docs page prints byte for byte; every other text drops the
    // trailing --format json of the commands it suggests (bn-wp1b).
    // A report prints as written too (bn-3hne).
    let verbatim = output.value["result"] == "docs_page" || output.value["result"] == "report";
    let commands = if verbatim {
        output.text.trim_end().to_owned()
    } else {
        text_commands(output.text.trim_end())
    };
    // A workspace found among the working directory's children is named
    // once, ahead of the text (bn-xy53), or on stderr ahead of a report or
    // a report draft, whose stdout an agent sends to a file (bn-1fmq);
    // onboard names it itself.
    let (commands, notice) = match selection::take_discovered() {
        Some(display)
            if output.value["result"] == "report" || output.value["result"] == "report_draft" =>
        {
            (
                commands,
                format!(
                    "Workspace: {display} (found in the working directory)\n{}",
                    output.notice
                ),
            )
        }
        Some(display) => (
            format!("Workspace: {display} (found in the working directory)\n{commands}"),
            output.notice.clone(),
        ),
        None => (commands, output.notice.clone()),
    };
    if !notice.trim().is_empty() {
        let _ = writeln!(
            io::stderr().lock(),
            "{}",
            escape_for_terminal(notice.trim_end())
        );
    }
    let text = escape_for_terminal(&commands);
    let result = match format {
        Format::Json => writeln!(
            io::stdout().lock(),
            "{}",
            escape_for_terminal(&output.value.to_string())
        ),
        Format::Text | Format::Pretty
            if output.exit != 0 && output.value.get("error").is_some() =>
        {
            writeln!(io::stderr().lock(), "{text}")
        }
        Format::Text | Format::Pretty => writeln!(io::stdout().lock(), "{text}"),
    };
    match result {
        Ok(()) => ExitCode::from(output.exit),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::from(output.exit),
        Err(_) => ExitCode::from(ErrorCode::IoFailure.exit_code()),
    }
}

/// `--evidence A B`: parse again with the flag repeated (bn-h5r7). The
/// first refusal stands when that parse fails too.
fn spread_and_parse(
    args: &[std::ffi::OsString],
    error: clap::Error,
) -> Result<clap::ArgMatches, clap::Error> {
    let words: Option<Vec<String>> = args
        .iter()
        .map(|arg| arg.to_str().map(str::to_owned))
        .collect();
    words
        .and_then(|words| shortcuts::spread_record_values(&error, &words))
        .and_then(|spread| help_teach::command_tree().try_get_matches_from(spread).ok())
        .ok_or(error)
}

/// Text output names its follow-up commands without `--format json`: a
/// reader of text gets text from them too (bn-wp1b). JSON output keeps the
/// argv arrays unchanged. Only a line that runs this program and ends with
/// the flag changes; prose that mentions `--format json` stays.
fn text_commands(text: &str) -> String {
    const FLAG: &str = " --format json";
    let program = format!("{PROGRAM_NAME} ");
    let mut out = String::with_capacity(text.len());
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let stripped = line.trim_end();
        match stripped.strip_suffix(FLAG) {
            Some(command) if command.contains(&program) => out.push_str(command),
            _ => out.push_str(line),
        }
    }
    out
}

/// The help argv for the deepest subcommand named on the command line, so a
/// refused flag points at the help that lists the flags of that subcommand.
fn help_argv(root: &clap::Command, args: &[OsString]) -> Vec<String> {
    let takes_value = |command: &clap::Command, long: &str| {
        command
            .get_arguments()
            .chain(root.get_arguments())
            .find(|arg| arg.get_long() == Some(long))
            .is_some_and(|arg| arg.get_action().takes_values())
    };
    let mut argv = vec![PROGRAM_NAME.to_owned()];
    let mut command = root;
    let mut args = args.iter().skip(1);
    while let Some(arg) = args.next().and_then(|arg| arg.to_str()) {
        if arg == "--" {
            break;
        } else if let Some(long) = arg.strip_prefix("--") {
            if !long.contains('=') && takes_value(command, long) {
                args.next();
            }
        } else if arg.starts_with('-') {
            continue;
        } else if let Some(subcommand) = command.find_subcommand(arg) {
            argv.push(subcommand.get_name().to_owned());
            command = subcommand;
        } else {
            break;
        }
    }
    argv.extend(["--help", "--format", "json"].map(str::to_owned));
    argv
}

fn parse_error(error: clap::Error, help: Vec<String>) -> Output {
    match error.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            // A subcommand's help keeps the global options it uses (bn-q44b).
            let text = global_help::compact(&error.to_string());
            Output::success("help", json!({ "help": text }), text)
        }
        ErrorKind::DisplayVersion => version_output(error.to_string()),
        ErrorKind::InvalidSubcommand if help.len() == 4 => {
            // An unknown word in the command position of the root. In the
            // W17.03 help-only runs agents passed prose here, as if the CLI
            // were a note taker, then spent a call on --help.
            let word = error
                .get(clap::error::ContextKind::InvalidSubcommand)
                .map(ToString::to_string)
                .unwrap_or_default();
            if let Some(words) = command_words(&help_teach::command_tree(), &word) {
                let shown = words.join(" ");
                let message = format!(
                    "{}\n'{word}' reached investigation as one argument, but its words are a command. \
Pass them as separate arguments: investigation {shown} --help\n\
(A shell that does not split an unquoted variable, such as zsh with c='{word}', passes it whole; \
write ${{=c}} there, or spell the words out.)",
                    error.to_string().trim_end()
                );
                let mut repair = vec![PROGRAM_NAME.to_owned()];
                repair.extend(words);
                repair.push("--help".to_owned());
                return Output::failure(
                    Failure::new(ErrorCode::InvalidInput, message).with_argv(repair),
                );
            }
            let (advice, repair) = if word.contains(char::is_whitespace) {
                (ROOT_PROSE_ADVICE, first_use::prose_repair())
            } else {
                (ROOT_WORD_ADVICE, help)
            };
            let message = format!("{}\n{advice}", error.to_string().trim_end());
            Output::failure(Failure::new(ErrorCode::InvalidInput, message).with_argv(repair))
        }
        _ => Output::failure(
            Failure::new(ErrorCode::InvalidInput, error.to_string()).with_argv(help),
        ),
    }
}

/// The words of `argument` when it holds several and they name a command
/// path, such as `option add`: one argument a shell failed to split.
fn command_words(root: &clap::Command, argument: &str) -> Option<Vec<String>> {
    let words: Vec<&str> = argument.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }
    let mut command = root;
    let mut path = Vec::new();
    for word in words {
        command = command.find_subcommand(word)?;
        path.push(command.get_name().to_owned());
    }
    Some(path)
}

const SHOW_HELP: &str = "\
Every depth shows the record's title, status, freshness and caveats. --depth
summary, the default, adds its synopsis, evidence references and the other
computed sections; full adds the whole stored record and, for a Conclusion or
Decision, review_basis: the read set a review cites. Read at the default depth;
use full when you need a recorded field or that read set. These names differ from brief --level (compact, standard, deep), which sets how
much of a whole case a brief includes.

Without --case, in a workspace with several cases, the case is the one that
holds the ID. A prefix that matches records in several cases is refused with
CASE_REQUIRED, which names the cases and gives the retry with --case.

Examples:
  investigation --workspace ./casework show <ID>
  investigation --workspace ./casework --case <CASE_ID> show <ID>";

const ROOT_PROSE_ADVICE: &str = "\
investigation takes a command first, not free text. To start a case from a local file
(start creates ./casework when there is no workspace):
  investigation start 'QUESTION' --attach FILE --actor agent:investigator";

const ROOT_WORD_ADVICE: &str = "\
investigation --help lists the commands by group. Common writes have their own commands, such as
observation add and assessment add; batch FILE writes several, one command per line.";

fn version_output(text: String) -> Output {
    Output::success(
        "version",
        json!({ "program": PROGRAM_NAME, "version": env!("CARGO_PKG_VERSION") }),
        text,
    )
}

fn dispatch_shortcut(shortcut: shortcuts::ParsedShortcut) -> Result<Output, Failure> {
    let workspace = open_workspace(shortcut.global.workspace.as_deref())?;
    let mut store = Store::open(workspace);
    let case = shortcut.global.case.clone();
    let mut output = shortcuts::run(&mut store, shortcut)?;
    handoff::add_to_receipt(&mut store, case.as_deref(), &mut output, false)?;
    Ok(output)
}

#[cfg(test)]
mod text_command_tests {
    use super::text_commands;

    #[test]
    fn text_drops_the_trailing_json_flag_of_a_suggested_command() {
        assert_eq!(
            text_commands("Next: investigation brief --format json\nkeep --format json"),
            "Next: investigation brief\nkeep --format json"
        );
    }
}
