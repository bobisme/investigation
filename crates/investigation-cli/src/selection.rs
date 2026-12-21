use std::{collections::BTreeMap, env, io, path::Path};

use investigation_core::{
    PROGRAM_NAME,
    classification::{AudiencePolicy, Classifier, Field},
    header::{Actor, ActorResolutionError, resolve_actor},
    identity::{Id, Kind, ResolveError, resolve_prefix},
    wire::{ActorSource, Attribution, ErrorCode, Failure},
};
use investigation_store::{Store, Workspace, workspace::WorkspaceError};
use serde_json::json;

thread_local! {
    /// The command this invocation runs when it writes, so opening the
    /// workspace can refuse a write the workspace's format forbids.
    static WRITE_INTENT: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// The working directory's one child workspace, when discovery used it.
    static DISCOVERED: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

/// Writing commands the format gate lets through: an export only reads the
/// workspace, and migrate applies the format rules itself.
const FORMAT_EXEMPT: [&str; 2] = ["export", "workspace migrate"];

/// Record which command this invocation runs, when it writes.
pub(crate) fn note_write_intent(command: Option<String>) {
    WRITE_INTENT.with(|intent| *intent.borrow_mut() = command);
}

/// Refuse a writing command on a workspace whose format this program must
/// not write: a newer format, a migration in progress, or a required
/// migration (W11.15, ADR 0014). Reads pass. Every commit checks the format
/// again under the coordination lock.
pub(crate) fn refuse_unwritable(workspace: &Workspace) -> Result<(), Failure> {
    let Some(command) = WRITE_INTENT.with(|intent| intent.borrow().clone()) else {
        return Ok(());
    };
    if FORMAT_EXEMPT.contains(&command.as_str()) {
        return Ok(());
    }
    let format = workspace.format();
    match investigation_store::migration::write_refusal(format) {
        None => Ok(()),
        Some(refusal) => {
            let mut failure = investigation_store::store::format_failure(&refusal, format);
            if let Some(actual) = failure.error.actual.as_mut() {
                actual["command"] = json!(command);
            }
            Err(failure)
        }
    }
}

pub(crate) fn open_workspace(path: Option<&Path>) -> Result<Workspace, Failure> {
    let workspace = open_workspace_ungated(path)?;
    refuse_unwritable(&workspace)?;
    Ok(workspace)
}

fn open_workspace_ungated(path: Option<&Path>) -> Result<Workspace, Failure> {
    // The command's effect governs layout requirements even without the
    // optional --read-only guard. Web request threads are readers too.
    let open = if WRITE_INTENT.with(|intent| intent.borrow().is_none()) {
        Workspace::open_for_read
    } else {
        Workspace::open
    };
    match path {
        Some(path) => open(path).map_err(|error| {
            if matches!(&error, WorkspaceError::Io { source, .. } if source.kind() == io::ErrorKind::NotFound)
                && !path.join("investigation.toml").is_file()
            {
                return enclosing_workspace_hint(path).unwrap_or_else(|| {
                    workspace_failure(WorkspaceError::WorkspaceNotFound(path.to_owned()))
                });
            }
            workspace_failure(error)
        }),
        None => {
            let cwd = env::current_dir().map_err(|error| {
                Failure::new(ErrorCode::IoFailure, format!("Read working directory: {error}"))
            })?;
            let error = match Workspace::locate(&cwd).and_then(|root| open(&root)) {
                Ok(workspace) => return Ok(workspace),
                Err(error) => error,
            };
            let failure = workspace_failure(error);
            if failure.error.code != ErrorCode::WorkspaceRequired {
                return Err(failure);
            }
            // Nothing upward: a single workspace among the working
            // directory's children is the one `init casework` just made, as
            // onboard already finds it (bn-xy53). Two or more stay an error.
            match crate::first_use::nearby_workspaces().as_slice() {
                [] => Err(failure),
                [(path, display)] => {
                    let workspace = open(path).map_err(workspace_failure)?;
                    DISCOVERED.with(|found| *found.borrow_mut() = Some(display.clone()));
                    Ok(workspace)
                }
                nearby => {
                    let names: Vec<&str> = nearby.iter().map(|(_, display)| display.as_str()).collect();
                    Err(Failure::new(
                        ErrorCode::WorkspaceRequired,
                        format!(
                            "{} Workspaces exist at {}; pass --workspace with one of them.",
                            failure.error.message,
                            names.join(", ")
                        ),
                    )
                    .with_argv(
                        [PROGRAM_NAME, "--workspace", names[0], "onboard", "--format", "json"]
                            .map(str::to_owned)
                            .to_vec(),
                    ))
                }
            }
        }
    }
}

/// The child directory this invocation's workspace was found in, without
/// --workspace and with nothing upward (bn-xy53), taken once so the text
/// says it once.
pub(crate) fn take_discovered() -> Option<String> {
    DISCOVERED.with(|found| found.borrow_mut().take())
}

/// `--workspace PATH` named no workspace, but the working directory is inside
/// one, typically after `cd` into it with a relative PATH: name that one
/// instead of suggesting `init`, which would nest a second workspace.
fn enclosing_workspace_hint(path: &Path) -> Option<Failure> {
    let workspace = Workspace::discover(&env::current_dir().ok()?).ok()?;
    let root = workspace.root().display().to_string();
    let missing = WorkspaceError::WorkspaceNotFound(path.to_owned());
    Some(
        Failure::new(
            ErrorCode::WorkspaceRequired,
            format!(
                "{missing}. The working directory is inside the workspace {root}; \
                 pass --workspace {root}. Do not run init here."
            ),
        )
        .with_argv(
            [
                PROGRAM_NAME,
                "--workspace",
                &root,
                "onboard",
                "--format",
                "json",
            ]
            .map(str::to_owned)
            .to_vec(),
        ),
    )
}

pub(crate) fn workspace_failure(error: WorkspaceError) -> Failure {
    let code = match &error {
        WorkspaceError::WorkspaceNotFound(_) => ErrorCode::WorkspaceRequired,
        WorkspaceError::Io { .. }
        | WorkspaceError::FilesystemDetection { .. }
        | WorkspaceError::Serialization(_)
        | WorkspaceError::Identity(_) => ErrorCode::IoFailure,
        WorkspaceError::WorkspaceAlreadyExists(_)
        | WorkspaceError::InvalidRoot(_)
        | WorkspaceError::SymlinkRejected(_)
        | WorkspaceError::InvalidImportRoot(_)
        | WorkspaceError::UnsupportedFilesystem { .. } => ErrorCode::InvalidInput,
        _ => ErrorCode::IntegrityFailure,
    };
    let advice = match &error {
        WorkspaceError::UnsupportedFilesystem { .. } => " Choose a local workspace path.",
        _ if code == ErrorCode::WorkspaceRequired => {
            " Run investigation init PATH or pass --workspace PATH."
        }
        _ => "",
    };
    let mut message = error.to_string();
    if !advice.is_empty() && !message.ends_with(['.', '!', '?']) {
        message.push('.');
    }
    let failure = Failure::new(code, format!("{message}{advice}"));
    if code == ErrorCode::WorkspaceRequired {
        failure.with_argv(
            [PROGRAM_NAME, "onboard", "--format", "json"]
                .map(str::to_owned)
                .to_vec(),
        )
    } else {
        failure
    }
}

/// Marks that a text receipt has shown the local-actor warning (bn-wp1b).
const LOCAL_ACTOR_NOTICE_FILE: &str = "local/actor-warning-shown";

thread_local! {
    /// Where the local-actor warning's marker lives, when the local actor
    /// decided this invocation's attribution.
    static LOCAL_ACTOR_NOTICE: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
    /// The actor this invocation's write was attributed to, and why, so the
    /// receipt can say so (bn-2wct). Set by [`select_actor`] only; stamped
    /// on the output once, by [`stamp_attribution`].
    static ATTRIBUTION: std::cell::RefCell<Option<Attribution>> =
        const { std::cell::RefCell::new(None) };
}

/// The warning a receipt carries when `AGENT` took precedence over the actor
/// that `init --actor` recorded for the same workspace.
pub(crate) const AGENT_OVERRIDES_LOCAL: &str = "actor.agent_overrides_local";

/// Put the attribution of this invocation's write on its receipt: the
/// `attribution` object, the warnings it implies, and one `Actor:` line in
/// the text. The one place every write's receipt gets it, so no receipt
/// constructor carries it. A failure or a read is left as it is.
pub(crate) fn stamp_attribution(output: &mut crate::Output) {
    let Some(attribution) = ATTRIBUTION.with(|used| used.borrow().clone()) else {
        return;
    };
    // A partly written batch committed a receipt too (bn-22op).
    if output.exit != 0 && output.exit != crate::PARTIAL_EXIT {
        return;
    }
    let writing = WRITE_INTENT.with(|intent| intent.borrow().is_some());
    let value = &mut output.value;
    // The journal receipt: the response itself, or the one it embeds (a
    // capture's `commit`, a consultation's `consultation_receipt`). A write
    // whose response has none (a bundle import, a vault note snapshot or
    // reconcile) carries the attribution at its top level. A read that named
    // an actor (a retention preview, a printed envelope) carries none.
    let receipt = if value.get("transaction_id").is_some() {
        value
    } else if let Some(nested) = ["commit", "receipt", "consultation_receipt"]
        .into_iter()
        .find(|key| value[*key].get("transaction_id").is_some())
    {
        &mut value[nested]
    } else if writing && value.is_object() {
        value
    } else {
        return;
    };
    let warnings = attribution_warnings(&attribution);
    receipt["attribution"] = json!(attribution);
    if let Some(list) = receipt["warnings"].as_array_mut() {
        list.extend(warnings.iter().map(|warning| json!(warning)));
    }
    let mut lines = vec![format!(
        "Actor: {} (from {})",
        attribution.actor,
        attribution.source.describe()
    )];
    // The local-actor warning prints in text once per workspace (bn-wp1b);
    // every JSON receipt still carries it in warnings.
    let already_shown = attribution.source == ActorSource::LocalActor
        && LOCAL_ACTOR_NOTICE.with(|notice| {
            notice.borrow().as_ref().is_some_and(|marker| {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(marker)
                    .is_err()
            })
        });
    lines.extend(
        warnings
            .iter()
            .skip(usize::from(already_shown))
            .map(|warning| format!("Warning: {warning}")),
    );
    // Before the suggested next command, where the receipt's own warnings end.
    let text = &mut output.text;
    let at = text
        .match_indices('\n')
        .map(|(index, _)| index)
        .find(|index| {
            let rest = &text[index + 1..];
            // A batch receipt's "Not written" block is the last before Next.
            rest.starts_with("Next: ")
                || rest.starts_with("Commit: ")
                || rest.starts_with("Not written: ")
        });
    let block = lines.join("\n");
    match at {
        Some(index) => text.insert_str(index, &format!("\n{block}")),
        None if text.is_empty() => text.push_str(&block),
        None => text.push_str(&format!("\n{block}")),
    }
}

fn attribution_warnings(attribution: &Attribution) -> Vec<String> {
    let mut warnings = Vec::new();
    if attribution.source == ActorSource::LocalActor {
        warnings.push(format!(
            "Attributed to {}, the actor that init --actor recorded for this machine \
             ({}). Pass --actor to attribute work to someone else.",
            attribution.actor,
            investigation_store::workspace::LOCAL_ACTOR_FILE
        ));
    }
    if let Some(local) = &attribution.overrides_local_actor {
        warnings.push(format!(
            "{AGENT_OVERRIDES_LOCAL}: attributed to {}, from AGENT, not {local}, the actor that \
             init --actor recorded for this workspace ({}); AGENT takes precedence. Pass \
             --actor {local} to use the recorded actor.",
            attribution.actor,
            investigation_store::workspace::LOCAL_ACTOR_FILE
        ));
    }
    warnings
}

/// The actor a write is attributed to, recorded for its receipt.
pub(crate) fn select_actor(
    workspace: &Workspace,
    flag: Option<&Actor>,
    envelope: Option<&Actor>,
) -> Result<Actor, Failure> {
    let attribution = attribute(workspace, flag, envelope, true)?;
    let actor = attribution.actor.clone();
    ATTRIBUTION.with(|used| *used.borrow_mut() = Some(attribution));
    Ok(actor)
}

/// The actor a read names (a receipt lookup, a schema form, a session read),
/// with no attribution recorded: a read has no receipt.
pub(crate) fn read_actor(
    workspace: &Workspace,
    flag: Option<&Actor>,
    envelope: Option<&Actor>,
) -> Result<Actor, Failure> {
    attribute(workspace, flag, envelope, true).map(|attribution| attribution.actor)
}

/// Resolve an ordinary write default without changing the current receipt notice.
pub(crate) fn default_actor_without_notice(workspace: &Workspace) -> Result<Actor, Failure> {
    attribute(workspace, None, None, false).map(|attribution| attribution.actor)
}

fn attribute(
    workspace: &Workspace,
    flag: Option<&Actor>,
    envelope: Option<&Actor>,
    mark_notice: bool,
) -> Result<Attribution, Failure> {
    let config = workspace.config().actor.as_ref();
    let environment = if flag.or(envelope).or(config).is_none() {
        env::var_os("AGENT")
            .map(|value| {
                value
                    .to_str()
                    .and_then(|value| value.parse::<Actor>().ok())
                    .ok_or_else(|| {
                        Failure::new(
                            ErrorCode::InvalidInput,
                            "AGENT must be a valid actor identifier. Pass --actor to override it.",
                        )
                        .at("AGENT")
                    })
            })
            .transpose()?
    } else {
        None
    };

    // The machine-local setting is the last resort: it applies only where
    // the call would otherwise be refused for a missing actor.
    let local = if flag
        .or(envelope)
        .or(config)
        .or(environment.as_ref())
        .is_none()
    {
        workspace.local_actor().map_err(workspace_failure)?
    } else {
        None
    };
    if mark_notice && local.is_some() {
        LOCAL_ACTOR_NOTICE.with(|notice| {
            *notice.borrow_mut() = Some(workspace.root().join(LOCAL_ACTOR_NOTICE_FILE));
        });
    }
    let source = if flag.is_some() {
        ActorSource::Flag
    } else if envelope.is_some() {
        ActorSource::Request
    } else if config.is_some() {
        ActorSource::WorkspaceConfig
    } else if environment.is_some() {
        ActorSource::Environment
    } else {
        ActorSource::LocalActor
    };
    // AGENT decided, though init recorded another actor here: say so. An
    // unreadable setting changes nothing, as before (it is not consulted).
    let overrides_local_actor = match &environment {
        Some(agent) if source == ActorSource::Environment => workspace
            .local_actor()
            .ok()
            .flatten()
            .filter(|recorded| recorded != agent),
        _ => None,
    };

    resolve_actor(
        flag,
        envelope,
        config,
        environment.as_ref().or(local.as_ref()),
    )
    .map(|actor| Attribution {
        actor,
        source,
        overrides_local_actor,
    })
    .map_err(|error| match error {
        ActorResolutionError::Conflict => {
            let mut failure = Failure::new(
                ErrorCode::InvalidInput,
                "--actor must match the request actor.",
            )
            .at("/actor");
            failure.error.expected = Some(json!(flag));
            failure.error.actual = Some(json!(envelope));
            failure
        }
        ActorResolutionError::Missing => {
            let failure = Failure::new(
                ErrorCode::InvalidInput,
                "Specify an attributed actor with --actor or AGENT, for example --actor agent:investigator. To name it once for this machine, run investigation init DIR --actor ACTOR.",
            )
            .at("/actor");
            match crate::first_use::with_example_actor(env::args_os()) {
                Some(argv) => failure.with_argv(argv),
                None => failure,
            }
        }
    })
}

/// Resolve `--case` (or the only case) from the published case IDs. Nothing
/// is verified here; the command verifies the case it then reads.
pub(crate) fn select_case(store: &mut Store, selector: Option<&str>) -> Result<Id, Failure> {
    let mut cases = store.case_ids()?;
    if let Some(selector) = selector {
        return resolve_case_prefix(selector, cases.iter().copied());
    }
    if let [case] = cases.as_slice() {
        return Ok(*case);
    }
    in_creation_order(store, &mut cases);

    let message = if cases.is_empty() {
        "Create a case with investigation start QUESTION --attach FILE, or with investigation case new TITLE.".to_owned()
    } else {
        format!(
            "Select a case with --case ID. The workspace has {} cases: {}.",
            cases.len(),
            listed_cases(store, &cases)
        )
    };
    let mut failure = Failure::new(ErrorCode::CaseRequired, message).at("/case_id");
    failure.error.actual = Some(json!(cases));
    let argv = workspace_argv(store.workspace());
    if cases.is_empty()
        && let Some(start) = crate::first_use::start_for_source_add(argv.clone())
    {
        return Err(failure.with_argv(start));
    }
    let mut argv = argv;
    argv.extend(["onboard", "--format", "json"].map(str::to_owned));
    Err(failure.with_argv(argv))
}

/// [`select_case`] for a read that names a record by `id`, a full ID or a
/// typed prefix (bn-1lau). Without `--case`, in a workspace with several
/// cases, the case is the one that holds the record: an ID names its case,
/// so this is not a guess. A prefix that matches records in several cases is
/// refused with `CASE_REQUIRED`, which names those cases and repeats this
/// invocation with `--case` set to the first. A typed ID that no case holds
/// is `UNKNOWN_REFERENCE`. Text that is not a typed ID selects as
/// [`select_case`] does.
pub(crate) fn select_case_for(
    store: &mut Store,
    selector: Option<&str>,
    id: &str,
) -> Result<Id, Failure> {
    if selector.is_some() {
        return select_case(store, selector);
    }
    let cases = store.case_ids()?;
    if cases.len() < 2 || resolve_prefix(id, std::iter::empty()) == Err(ResolveError::InvalidPrefix)
    {
        return select_case(store, selector);
    }
    let mut holders: Vec<Id> = store.locate_records(id)?.into_keys().collect();
    in_creation_order(store, &mut holders);
    match holders.as_slice() {
        [case] => Ok(*case),
        [] => {
            let mut failure = Failure::new(
                ErrorCode::UnknownReference,
                format!(
                    "No case in this workspace holds a record that matches {id}. List a case's outcomes and evidence with investigation --case ID brief."
                ),
            )
            .at("/id");
            failure.error.actual = Some(json!({"id": id, "cases": cases}));
            Err(failure)
        }
        [first, ..] => {
            let mut failure = Failure::new(
                ErrorCode::CaseRequired,
                format!(
                    "{id} matches records in {} cases: {}. Select one with --case ID, or give a longer ID.",
                    holders.len(),
                    listed_cases(store, &holders)
                ),
            )
            .at("/case_id");
            failure.error.actual = Some(json!(holders));
            match with_case(env::args_os(), *first) {
                Some(argv) => Err(failure.with_argv(argv)),
                None => Err(failure),
            }
        }
    }
}

/// A `CASE_REQUIRED` refusal for a write without `--case`, made specific when
/// the record IDs the command names are all held by one case (bn-3dnp): the
/// message says which case holds them and the repaired invocation adds
/// `--case`. The case is never selected here. IDs held by several cases or
/// by none, or IDs split across cases, leave the refusal unchanged (the list).
pub(crate) fn name_case_of_ids(
    store: &mut Store,
    mut failure: Failure,
    candidates: impl IntoIterator<Item = String>,
) -> Failure {
    if failure.error.code != ErrorCode::CaseRequired
        || failure.error.path.as_deref() != Some("/case_id")
    {
        return failure;
    }
    let mut seen: Vec<String> = Vec::new();
    let mut holding: Option<(String, Id)> = None;
    for word in candidates {
        let word = word
            .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .to_owned();
        let typed = word.split_once('-').is_some_and(|(tag, rest)| {
            !tag.is_empty()
                && !rest.is_empty()
                && tag.chars().all(|c| c.is_ascii_lowercase())
                && rest.chars().all(|c| c.is_ascii_alphanumeric())
        });
        if !typed || seen.contains(&word) || word.starts_with("case-") {
            continue;
        }
        if seen.len() >= 64 {
            break;
        }
        seen.push(word.clone());
        let Ok(found) = store.locate_records(&word) else {
            continue;
        };
        let holders: Vec<Id> = found.into_keys().collect();
        match holders.as_slice() {
            [] => {}
            [case] => match &holding {
                Some((_, held)) if held != case => return failure,
                Some(_) => {}
                None => holding = Some((word.clone(), *case)),
            },
            _ => return failure,
        }
    }
    let Some((id, case)) = holding else {
        return failure;
    };
    failure.error.message = format!(
        "{id} is in {case}. Select it with --case {case}; a write does not pick the case for you."
    );
    failure.error.actual = Some(json!({"id": id, "cases": [case]}));
    failure.error.repair = None;
    match with_case(env::args_os(), case) {
        Some(argv) => failure.with_argv(argv),
        None => failure,
    }
}

/// This invocation again with `--case CASE` before its first argument.
/// `None` when an argument is not UTF-8 or the invocation has no command.
fn with_case(args: impl Iterator<Item = std::ffi::OsString>, case: Id) -> Option<Vec<String>> {
    let rest: Option<Vec<String>> = args.skip(1).map(|arg| arg.into_string().ok()).collect();
    let rest = rest.filter(|rest| !rest.is_empty())?;
    let mut argv = vec![
        PROGRAM_NAME.to_owned(),
        "--case".to_owned(),
        case.to_string(),
    ];
    argv.extend(rest);
    Some(argv)
}

/// Cases a `CASE_REQUIRED` message lists by ID; `error.actual` holds all.
const MAX_LISTED_CASES: usize = 8;
/// Characters of a case title the list shows.
const MAX_LISTED_TITLE_CHARS: usize = 60;

/// The first [`MAX_LISTED_CASES`] case IDs, each with its title when the
/// default audience may see it, and how many were omitted. A case that does
/// not verify is listed by ID alone; selecting it reports why.
/// Sort `cases` in the order they were created, oldest first: a case ID
/// carries no time (ADR 0026). A case that cannot be read sorts last, by ID.
fn in_creation_order(store: &mut Store, cases: &mut [Id]) {
    let created: BTreeMap<Id, (String, u32)> = cases
        .iter()
        .filter_map(|&case| {
            let replay = store.case(case).ok()?;
            let record = replay.state.current(case)?;
            let (whole, nanos) = record.header.created_at.instant_key();
            Some((case, (whole.to_owned(), nanos)))
        })
        .collect();
    cases.sort_by(|a, b| match (created.get(a), created.get(b)) {
        (Some(x), Some(y)) => x.cmp(y).then(a.cmp(b)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.cmp(b),
    });
}

/// The generic refusals a lookup of a record ID gives when the selected case
/// does not hold it (bn-z9cw).
const NOT_IN_CASE_SOURCE: &str = "No Source or Artifact matches in the selected case.";
const NOT_IN_CASE_RECORD: &str = "No matching record exists in the selected case.";

/// A lookup that found no record in the selected case, made specific when
/// another case of the workspace holds the ID: the message names that case
/// and the repair. Sources and Artifacts belong to one case, so for those
/// the repair is `source add FILE` here or `--case`. Any other failure, and
/// an ID no case holds, comes back unchanged.
pub(crate) fn name_holding_case(
    store: &mut Store,
    mut failure: Failure,
    selector: Option<&str>,
) -> Failure {
    let source = failure.error.message == NOT_IN_CASE_SOURCE;
    if failure.error.code != ErrorCode::UnknownReference
        || !(source || failure.error.message == NOT_IN_CASE_RECORD)
    {
        return failure;
    }
    let Some(id) = selector else {
        return failure;
    };
    let Ok(found) = store.locate_records(id) else {
        return failure;
    };
    let mut holders: Vec<Id> = found.into_keys().collect();
    if holders.is_empty() {
        return failure;
    }
    in_creation_order(store, &mut holders);
    let listed = listed_cases(store, &holders);
    let plural = if holders.len() == 1 { "case" } else { "cases" };
    let first = holders[0];
    failure.error.message = if source {
        format!(
            "{id} is in {plural} {listed}, not in the selected case; sources are per case. Add the file to this case with source add FILE, or select {first} with --case {first}."
        )
    } else {
        format!(
            "{id} is in {plural} {listed}, not in the selected case. Select it with --case {first}."
        )
    };
    failure.error.actual = Some(json!({"id": id, "cases": holders}));
    failure
}

/// `case list`: every case in the workspace, oldest first, with its state,
/// head sequence and title (a title above the default audience is withheld).
pub(crate) fn case_list(store: &mut Store) -> Result<crate::Output, Failure> {
    let heads = store.list_cases()?;
    let mut ids: Vec<Id> = heads.iter().map(|head| head.case_id).collect();
    in_creation_order(store, &mut ids);
    let policy = AudiencePolicy::default();
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    for case in ids {
        let head = heads
            .iter()
            .find(|head| head.case_id == case)
            .map(|head| head.snapshot.sequence);
        let (state, title) = match store.case(case) {
            Ok(replay) => match replay.state.current(case) {
                Some(record) => {
                    let state = record
                        .body
                        .get("lifecycle")
                        .and_then(|value| value.as_str())
                        .unwrap_or("unknown")
                        .to_owned();
                    let title = Classifier::new(&replay.state)
                        .may_show(record, Field::Title, &policy)
                        .then(|| record.body.get("title").and_then(|value| value.as_str()))
                        .flatten()
                        .map(str::to_owned);
                    (state, title)
                }
                None => ("unreadable".to_owned(), None),
            },
            Err(_) => ("unreadable".to_owned(), None),
        };
        lines.push(format!(
            "{case}  {state}  head {}  {}",
            head.map_or_else(|| "?".to_owned(), |sequence| sequence.to_string()),
            title.as_deref().map_or_else(
                || "(title withheld)".to_owned(),
                |title| format!("title [authored_data]: {title:?}")
            )
        ));
        rows.push(json!({"id": case, "state": state, "head": head, "title": title}));
    }
    let text = if lines.is_empty() {
        format!("No cases yet. Open one with: {PROGRAM_NAME} start 'QUESTION' --attach ./FILE")
    } else {
        lines.join("\n")
    };
    Ok(crate::Output::success(
        "case_list",
        json!({ "cases": rows }),
        text,
    ))
}

fn listed_cases(store: &mut Store, cases: &[Id]) -> String {
    let policy = AudiencePolicy::default();
    let mut parts: Vec<String> = cases
        .iter()
        .take(MAX_LISTED_CASES)
        .map(|&case| {
            let Ok(replay) = store.case(case) else {
                return case.to_string();
            };
            let Some(record) = replay.state.current(case) else {
                return case.to_string();
            };
            if !Classifier::new(&replay.state).may_show(record, Field::Title, &policy) {
                return format!("{case} (title restricted)");
            }
            match record.body.get("title").and_then(|title| title.as_str()) {
                Some(title) => {
                    let mut shown: String = title.chars().take(MAX_LISTED_TITLE_CHARS).collect();
                    if title.chars().count() > MAX_LISTED_TITLE_CHARS {
                        shown.push('…');
                    }
                    format!("{case} {shown:?}")
                }
                None => case.to_string(),
            }
        })
        .collect();
    if let Some(omitted) = cases.len().checked_sub(MAX_LISTED_CASES).filter(|n| *n > 0) {
        parts.push(format!(
            "and {omitted} more (error.actual lists every case ID)"
        ));
    }
    parts.join(", ")
}

fn resolve_case_prefix(selector: &str, ids: impl Iterator<Item = Id>) -> Result<Id, Failure> {
    if !selector.starts_with("case-") {
        return Err(invalid_case_selector());
    }
    resolve_prefix(selector, ids).map_err(|error| match error {
        ResolveError::InvalidPrefix => invalid_case_selector(),
        ResolveError::NotFound => Failure::new(
            ErrorCode::UnknownReference,
            "No case matches the supplied ID.",
        )
        .at("/case_id"),
        ResolveError::Ambiguous(ids) => {
            let mut failure = Failure::new(
                ErrorCode::AmbiguousReference,
                "The case prefix matches several cases. Use a full case ID.",
            )
            .at("/case_id");
            failure.error.actual = Some(json!(ids));
            failure
        }
    })
}

fn invalid_case_selector() -> Failure {
    Failure::new(
        ErrorCode::InvalidInput,
        "Supply a case ID or a unique case- prefix.",
    )
    .at("/case_id")
}

pub(crate) fn require_case_agreement(
    store: &mut Store,
    selector: Option<&str>,
    envelope: Option<Id>,
) -> Result<(), Failure> {
    let Some(selector) = selector else {
        return Ok(());
    };
    let selected = match selector.parse::<Id>() {
        Ok(id) if id.kind() == Kind::Case => id,
        _ => select_case(store, Some(selector))?,
    };
    if Some(selected) != envelope {
        let mut failure = Failure::new(
            ErrorCode::InvalidInput,
            "--case must match the request case_id. Omit --case when creating a case.",
        )
        .at("/case_id");
        failure.error.expected = Some(json!(selected));
        failure.error.actual = Some(json!(envelope));
        return Err(failure);
    }
    Ok(())
}

/// A `--case` given to a command whose input already names its case (a
/// capture handle, a vault path) must select that case: a mismatch is
/// refused, never silently overridden. `owner` says what named the case.
pub(crate) fn require_selected_case(
    store: &mut Store,
    selector: Option<&str>,
    case: Id,
    owner: &str,
) -> Result<(), Failure> {
    let Some(selector) = selector else {
        return Ok(());
    };
    let selected = match selector.parse::<Id>() {
        Ok(id) if id.kind() == Kind::Case => id,
        _ => select_case(store, Some(selector))?,
    };
    if selected != case {
        let mut failure = Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "--case must name {case}, the case of {owner}. Omit --case: {owner} names its case."
            ),
        )
        .at("--case");
        failure.error.expected = Some(json!(case));
        failure.error.actual = Some(json!(selected));
        return Err(failure);
    }
    Ok(())
}

pub(crate) fn workspace_argv(workspace: &Workspace) -> Vec<String> {
    vec![
        PROGRAM_NAME.into(),
        "--workspace".into(),
        workspace.root().to_string_lossy().into_owned(),
    ]
}
