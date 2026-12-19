//! The shortest valid path from an ordinary working directory to a receipt
//! that names a case and its retained source, and back for a successor.

use std::{
    env,
    ffi::OsString,
    fs,
    path::{Component, Path, PathBuf},
};

use investigation_core::{
    PROGRAM_NAME,
    header::Actor,
    wire::{ErrorCode, Failure},
};
use investigation_store::Workspace;
use serde_json::{Value, json};

/// A generic example actor. Callers can and should choose their own.
pub(crate) const EXAMPLE_ACTOR: &str = "agent:investigator";

fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

/// `init` for a workspace beside the files in the working directory, with
/// that directory as the only read-only import root and the example actor
/// recorded as this machine's actor for the workspace.
pub(crate) fn init_step() -> Value {
    json!({
        "kind":"initialize_workspace",
        "argv":argv(&[PROGRAM_NAME, "init", "./casework", "--actor", EXAMPLE_ACTOR, "--no-vault", "--import-root", ".", "--format", "json"]),
        "effect":"Creates ./casework, lets it retain copies of files beneath the working directory and records the actor for later writes on this machine. Nothing else is read."
    })
}

/// `start` with the question and file left for the caller to supply. The
/// argv names the actor explicitly: the workspace's machine-local actor when
/// one is recorded, else the example actor.
pub(crate) fn start_step(workspace: &str, actor: Option<&Actor>) -> Value {
    let actor = actor.map_or(EXAMPLE_ACTOR.to_owned(), ToString::to_string);
    json!({
        "kind":"start_case_with_source",
        "argv":argv(&[PROGRAM_NAME, "--workspace", workspace, "--actor", &actor, "start", "QUESTION", "--attach", "FILE", "--format", "json"]),
        "unresolved_fields":["QUESTION", "FILE"],
        "effect":"Opens an exploratory case and retains FILE as its first source in one transaction. The receipt names both."
    })
}

/// The batch form and the commands a case needs, printed by `init`, `start`
/// and `onboard` so an agent can record without reading help first (bn-36nm:
/// help, docs and schema were 37% of the tool output haiku re-sent). It leads
/// with a here-document, so a batch is written and run in one command, one
/// batch per arrival of evidence (bn-h5r7). `batch` and `brief` are the
/// commands to run; `source` the source ID.
pub(crate) fn record_guide(batch: &str, brief: &str, source: &str) -> String {
    format!(
        "\
Record each arrival of evidence with one batch, written and run in one command:
{batch} - <<'EOF'
  o1: observation add 'WHAT LINE 2 SHOWS' \\
      --source {source} --lines 2 --caveat 'LIMIT'
  h1: hypothesis add 'AN EXPLANATION' \\
      --falsifier 'WHAT WOULD RULE IT OUT'
  assessment add @h1 --relation supports \\
      --evidence @o1 --reason 'WHY'
  conclusion add 'THE ANSWER' \\
      --support @o1 --scope 'WHERE IT HOLDS' --caveat 'LIMIT'
EOF
A label (o1:) names an item; @o1 refers to it in later lines and later batches.
A trailing \\ continues a command on the next line; blank lines and # comments are skipped.
--lines N or N-M names source lines as nl -ba FILE numbers them; the CLI quotes them
and records the reading valid. Add --validity unknown or invalid when it may not hold.
A file that arrives later goes in the batch that records it:
  s2: source add FILE
  o2: observation add 'WHAT ITS LINE 3 SHOWS' \\
      --source @s2 --lines 3 --caveat 'LIMIT'
For a choice between options:
  p1: option add 'AN OPTION' --tradeoff 'ITS COST'
  k1: option criterion 'A CRITERION' --kind hard \\
      --threshold 'WHAT AN OPTION MUST MEET'
  option compare @p1 --criterion @k1 --outcome meets \\
      --reason 'WHY' --evidence @o1
Relations: supports, contradicts, non_diagnostic, inconclusive; only a valid observation
supports or contradicts. Outcomes: meets, fails, partially_meets, unknown.
The batch receipt ends with the case's state, so no brief, next or show is needed after it.
To save the case as a review or handoff file, in the same command, after the EOF line:
{brief} > FILE"
    )
}

/// Text for the two-command start path.
pub(crate) fn start_text(workspace: &str, init: bool, actor: Option<&Actor>) -> String {
    let actor = actor.map_or(EXAMPLE_ACTOR.to_owned(), ToString::to_string);
    let mut text = String::from("Start a case from a local file:\n");
    if init {
        text.push_str(&format!(
            "  {PROGRAM_NAME} init ./casework --actor {EXAMPLE_ACTOR} --no-vault --import-root . --format json\n"
        ));
    }
    text.push_str(&format!(
        "  {PROGRAM_NAME} --workspace {workspace} --actor {actor} start 'QUESTION' --attach FILE --format json\n\
         Replace QUESTION and FILE. Use your own actor name if you have one. The receipt names the case and the retained source.\n"
    ));
    text.push_str(&record_guide(
        &format!("{PROGRAM_NAME} --workspace {workspace} batch"),
        &format!("{PROGRAM_NAME} --workspace {workspace} brief"),
        "SOURCE_ID",
    ));
    text
}

/// The `init` destination: PATH, or `--workspace PATH` when PATH is omitted
/// or names the same directory. Also returns the flag that supplied it, so a
/// repair can rewrite the right argument.
pub(crate) fn init_destination<'a>(
    path: Option<&'a Path>,
    workspace: Option<&'a Path>,
) -> Result<(&'a Path, Option<&'static str>), Failure> {
    match (path, workspace) {
        (Some(path), None) => Ok((path, None)),
        (None, Some(workspace)) => Ok((workspace, Some("--workspace"))),
        (Some(path), Some(workspace)) if lexical(path) == lexical(workspace) => Ok((path, None)),
        (Some(_), Some(_)) => Err(Failure::new(
            ErrorCode::InvalidInput,
            "Pass the init destination once, as PATH; --workspace names a different directory.",
        )
        .at("--workspace")),
        (None, None) => {
            let failure = Failure::new(
                ErrorCode::InvalidInput,
                "Name a new directory for the workspace as PATH, for example ./casework.",
            )
            .at("PATH");
            match with_init_path(env::args_os(), Path::new("./casework"), Path::new(".")) {
                Some(argv) => Err(failure.with_argv(argv)),
                None => Err(failure),
            }
        }
    }
}

/// The current `init` invocation with PATH appended, and `--import-root
/// ROOT` when it names none.
fn with_init_path(
    args: impl Iterator<Item = OsString>,
    path: &Path,
    root: &Path,
) -> Option<Vec<String>> {
    let mut argv: Vec<String> = args
        .skip(1)
        .map(OsString::into_string)
        .collect::<Result<_, _>>()
        .ok()?;
    argv.push(path.to_str()?.to_owned());
    if !argv
        .iter()
        .any(|arg| arg == "--import-root" || arg.starts_with("--import-root="))
    {
        argv.extend(["--import-root".to_owned(), root.to_str()?.to_owned()]);
    }
    argv.insert(0, PROGRAM_NAME.to_owned());
    Some(with_init_actor(argv))
}

/// An `init` repair also names an example `--actor` when the call names none
/// and AGENT is unset, so the `start` that follows is not refused for a
/// missing actor. The agent sees the actor in the argv it runs; nothing is
/// recorded unless it runs it.
fn with_init_actor(mut argv: Vec<String>) -> Vec<String> {
    let named = argv
        .iter()
        .any(|arg| arg == "--actor" || arg.starts_with("--actor="));
    if !named && env::var_os("AGENT").is_none() {
        argv.extend(["--actor".to_owned(), EXAMPLE_ACTOR.to_owned()]);
    }
    argv
}

/// Repair for `init` on a directory that holds files but no workspace: the
/// same call on a new `casework` child, with the directory as an import root
/// when the call names none.
pub(crate) fn nonempty_init_repair(
    failure: Failure,
    path: &Path,
    flag: Option<&str>,
    no_import_roots: bool,
) -> Failure {
    let child = path.join("casework");
    let mut message = format!(
        "{}. Create the workspace in a new directory such as {}",
        failure.error.message.trim_end_matches('.'),
        child.display()
    );
    message.push_str(if no_import_roots {
        ", with this directory as an import root."
    } else {
        "."
    });
    let mut repaired = Failure::new(failure.error.code, message).at("PATH");
    repaired.commit_status = failure.commit_status;
    let argv = with_replaced_path(env::args_os(), flag, path, &child).and_then(|mut argv| {
        if no_import_roots {
            argv.extend(["--import-root".to_owned(), path.to_str()?.to_owned()]);
        }
        Some(with_init_actor(argv))
    });
    match argv {
        Some(argv) => repaired.with_argv(argv),
        None => repaired,
    }
}

/// `init PATH` where PATH lies inside an existing workspace would nest a
/// second workspace in it (W17.09): a successor ran `init ./casework` from
/// inside `casework`. Name the enclosing workspace instead. PATH that is
/// itself a workspace is not refused here; `init` reports it as initialized.
pub(crate) fn nested_init_refusal(path: &Path) -> Option<Failure> {
    if path.join("investigation.toml").is_file() {
        return None;
    }
    let root = Workspace::locate(path).ok()?;
    let root = root.to_str()?;
    Some(
        Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "{} lies inside the workspace {root}, so init would nest a second workspace in it. \
                 Use that workspace: pass --workspace {root}. To create a separate workspace inside it anyway, add --nested.",
                path.display()
            ),
        )
        .with_argv(argv(&[
            PROGRAM_NAME,
            "--workspace",
            root,
            "onboard",
            "--format",
            "json",
        ])),
    )
}

/// Text lines for the actor setting `init --actor` recorded.
pub(crate) fn actor_setting_text(actor: &Actor, previous: Option<&Actor>) -> String {
    let mut text = format!(
        "actor  {actor}  {}  machine-local",
        investigation_store::workspace::LOCAL_ACTOR_FILE
    );
    if let Some(previous) = previous.filter(|previous| *previous != actor) {
        text.push_str(&format!("  replaces {previous}"));
    }
    text.push_str(&format!(
        "\nWrites in this workspace on this machine that name no actor are attributed to {actor}; --actor and AGENT override it.\n"
    ));
    if let Some(agent) = env::var("AGENT")
        .ok()
        .filter(|agent| *agent != actor.to_string())
    {
        text.push_str(&format!(
            "AGENT is set to {agent}, so writes from this environment are attributed to {agent}.\n"
        ));
    }
    text
}

/// JSON for the actor setting `init --actor` recorded.
pub(crate) fn actor_setting_value(actor: &Actor, previous: Option<&Actor>) -> Value {
    json!({
        "actor": actor,
        "file": investigation_store::workspace::LOCAL_ACTOR_FILE,
        "scope": "machine_local",
        "replaced": previous.filter(|previous| *previous != actor),
        "applies_when": "a write names no actor through --actor, its request, the investigation.toml actor or AGENT",
    })
}

/// `init` on an existing workspace, which adds `directory` to its import roots.
pub(crate) fn add_import_root_argv(workspace: &Workspace, directory: &str) -> Vec<String> {
    let root = workspace.root().to_string_lossy();
    argv(&[
        PROGRAM_NAME,
        "init",
        &root,
        "--import-root",
        directory,
        "--format",
        "json",
    ])
}

/// Advice when no configured import root can supply a path.
pub(crate) fn import_root_advice(workspace: &Workspace) -> String {
    format!(
        "Add the file's directory with: {}",
        crate::display_argv(&add_import_root_argv(workspace, "DIR"))
    )
}

/// The observation template that follows a `start` receipt.
pub(crate) fn observe_step(workspace: &Workspace, actor: &str, case: &str, source: &str) -> Value {
    let mut argv = crate::workspace_argv(workspace);
    argv.extend(
        [
            "--actor",
            actor,
            "--case",
            case,
            "observation",
            "add",
            "STATEMENT",
            "--source",
            source,
            "--lines",
            "N",
            "--validity",
            "valid",
            "--caveat",
            "LIMITATION",
            "--format",
            "json",
        ]
        .map(str::to_owned),
    );
    json!({
        "kind":"record_observation",
        "argv":argv,
        "unresolved_fields":["STATEMENT", "N", "LIMITATION"],
        "effect":"Records what the source shows. N is the source line that shows it, quoted whole; LIMITATION says what the source cannot show."
    })
}

/// Configured import roots as absolute lexical paths.
fn configured_roots(workspace: &Workspace) -> Vec<PathBuf> {
    workspace
        .config()
        .import_roots
        .iter()
        .filter_map(|root| {
            lexical(&if root.is_absolute() {
                root.clone()
            } else {
                workspace.root().join(root)
            })
        })
        .collect()
}

/// Check a local FILE argument before ingest and return the path to submit.
/// A missing file is refused with the path it resolved to and the import
/// roots; a file outside every import root is refused with the `init`
/// command that adds its directory. `flag` names the argument, or `None` for
/// a positional one; the repair argv repeats the invocation with a found file.
pub(crate) fn check_attachment(
    workspace: &Workspace,
    given: &Path,
    flag: Option<&str>,
) -> Result<PathBuf, Failure> {
    let submitted = attachment_path(workspace, given);
    if given == Path::new("-") {
        return Ok(submitted);
    }
    let resolved = if given.is_absolute() {
        lexical(given)
    } else {
        env::current_dir()
            .ok()
            .and_then(|cwd| lexical(&cwd.join(given)))
    }
    .unwrap_or_else(|| given.to_owned());
    let roots = configured_roots(workspace);
    // Ingest also tries a relative path beneath each import root.
    let beneath_roots: Vec<PathBuf> = if given.is_absolute() {
        Vec::new()
    } else {
        roots
            .iter()
            .filter_map(|root| lexical(&root.join(given)))
            .filter(|path| path.is_file())
            .collect()
    };
    let exists = fs::symlink_metadata(&resolved).is_ok();
    let rewritten = submitted != given;
    let at = flag.unwrap_or("PATH");
    let detail = |failure: Failure| {
        let mut failure = failure.at(at);
        failure.error.actual = Some(json!({"resolved_path": resolved}));
        failure.error.expected = Some(json!({"import_roots": roots}));
        failure
    };
    let roots_text = if roots.is_empty() {
        "none are configured".to_owned()
    } else {
        roots
            .iter()
            .map(|root| root.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    if !exists && (rewritten || beneath_roots.is_empty()) {
        let mut message = format!(
            "{} resolves to {}, which does not exist. Relative paths are resolved against the working directory. Import roots: {roots_text}.",
            given.display(),
            resolved.display()
        );
        // A wrong relative prefix (`../source.txt` from the import root) is
        // common: suggest a file of the same name directly in an import root.
        let found = beneath_roots.first().cloned().or_else(|| {
            let name = given.file_name()?;
            roots
                .iter()
                .map(|root| root.join(name))
                .find(|path| path.is_file())
        });
        let found = found.as_ref();
        if let Some(found) = found {
            message.push_str(&format!(" The file exists at {}.", found.display()));
        }
        let failure = Failure::new(ErrorCode::InvalidInput, message);
        return Err(detail(
            match found.and_then(|found| with_replaced_path(env::args_os(), flag, given, found)) {
                Some(argv) => failure.with_argv(argv),
                None => failure,
            },
        ));
    }
    let inside = roots.iter().any(|root| resolved.starts_with(root));
    if exists && !inside && beneath_roots.is_empty() {
        let directory = fs::canonicalize(&resolved)
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf));
        let directory = directory.as_deref().and_then(Path::to_str).unwrap_or("DIR");
        let repair = add_import_root_argv(workspace, directory);
        // Adding a root changes the workspace for every later command, which
        // a reviewer should not do (bn-28yx); copying the file under an
        // existing root does not.
        let copy = match roots.first() {
            Some(root) => format!(
                "Copy the file under an import root and add the copy, for example: cp {} {}/, \
                 then source add {}/{}. ",
                crate::display_argv(&[resolved.display().to_string()]),
                root.display(),
                root.display(),
                resolved
                    .file_name()
                    .map_or_else(|| "FILE".into(), |name| name.to_string_lossy())
            ),
            None => String::new(),
        };
        let failure = Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "{} resolves to {}, which is outside the import roots ({roots_text}). {copy}Or add \
                 its directory to the workspace's import roots, which changes the workspace \
                 configuration for every later command: {}",
                given.display(),
                resolved.display(),
                crate::display_argv(&repair)
            ),
        )
        .with_argv(repair);
        return Err(detail(failure));
    }
    Ok(submitted)
}

/// The current invocation with `--actor` added, for a missing-actor repair.
/// Arguments that read stdin are not repeated, since stdin is consumed.
pub(crate) fn with_example_actor(args: impl Iterator<Item = OsString>) -> Option<Vec<String>> {
    let mut args = args.skip(1).map(|arg| arg.into_string().ok());
    let rest: Option<Vec<String>> = args.by_ref().collect();
    let rest = rest?;
    if rest
        .iter()
        .any(|arg| arg == "-" || arg == "--actor" || arg.starts_with("--actor="))
    {
        return None;
    }
    let mut argv = vec![
        PROGRAM_NAME.to_owned(),
        "--actor".to_owned(),
        EXAMPLE_ACTOR.to_owned(),
    ];
    argv.extend(rest);
    Some(argv)
}

/// Repair for an `--import-root` that names a file rather than a directory.
pub(crate) fn import_root_repair(root: &Path) -> Option<PathBuf> {
    fs::canonicalize(root)
        .ok()
        .filter(|path| path.is_file())
        .and_then(|path| path.parent().map(Path::to_path_buf))
}

/// The current invocation with one `FLAG VALUE` pair's value replaced.
pub(crate) fn with_replaced_value(
    args: impl Iterator<Item = OsString>,
    flag: &str,
    old: &Path,
    new: &Path,
) -> Option<Vec<String>> {
    let mut argv: Vec<String> = args
        .skip(1)
        .map(OsString::into_string)
        .collect::<Result<_, _>>()
        .ok()?;
    let index = argv
        .windows(2)
        .position(|pair| pair[0] == flag && Path::new(&pair[1]) == old)?;
    argv[index + 1] = new.to_str()?.to_owned();
    argv.insert(0, PROGRAM_NAME.to_owned());
    Some(argv)
}

/// The current invocation with a path argument replaced: the value after
/// `flag`, or else the only argument equal to `old`.
fn with_replaced_path(
    args: impl Iterator<Item = OsString>,
    flag: Option<&str>,
    old: &Path,
    new: &Path,
) -> Option<Vec<String>> {
    if let Some(flag) = flag {
        return with_replaced_value(args, flag, old, new);
    }
    let mut argv: Vec<String> = args
        .skip(1)
        .map(OsString::into_string)
        .collect::<Result<_, _>>()
        .ok()?;
    let mut matches = argv
        .iter()
        .enumerate()
        .filter(|(_, arg)| Path::new(arg) == old)
        .map(|(index, _)| index);
    let index = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    argv[index] = new.to_str()?.to_owned();
    argv.insert(0, PROGRAM_NAME.to_owned());
    Some(argv)
}

/// Explain a shortcut quote that does not occur in the source. The text
/// argument doubles as the quote unless `--quote` is given. In the first-use
/// trials most misses were a typed `\n` for a line break, or two lines joined.
pub(crate) fn explain_quote_failure(mut failure: Failure, quote: Option<&str>) -> Failure {
    if failure.error.message == "OBSERVATION_TEXT_QUOTE_NOT_FOUND" {
        failure.error.message.push_str(
            ": the quote must be copied exactly from the source text. TEXT is used as the quote unless --quote or --lines gives one. To quote whole lines, name them instead of copying: --lines N or --lines N-M, as source read numbers them.",
        );
        if quote.is_some_and(|quote| quote.contains("\\n")) {
            failure.error.message.push_str(
                " The quote contains a typed \\n, which the source does not; quote one line, or put a real line break in the argument.",
            );
        } else {
            failure.error.message.push_str(
                " Copy one passage character for character; do not shorten, reword or join lines.",
            );
        }
    }
    failure
}

/// Immediate child directories of `directory` that hold a workspace config.
/// Symbolic links are not followed.
pub(crate) fn child_workspaces(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut found: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| {
            fs::symlink_metadata(path.join("investigation.toml")).is_ok_and(|meta| meta.is_file())
        })
        .collect();
    found.sort();
    found.truncate(8);
    found
}

/// Child workspaces of the working directory, as `./name` display paths.
pub(crate) fn nearby_workspaces() -> Vec<(PathBuf, String)> {
    let Ok(cwd) = env::current_dir() else {
        return Vec::new();
    };
    child_workspaces(&cwd)
        .into_iter()
        .map(|path| {
            let display = path
                .file_name()
                .map(|name| format!("./{}", name.to_string_lossy()))
                .unwrap_or_else(|| path.display().to_string());
            (path, display)
        })
        .collect()
}

fn lexical(path: &Path) -> Option<PathBuf> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                normalized.push(component.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return None;
                }
            }
        }
    }
    Some(normalized)
}

/// Resolve a relative attachment against the working directory when the
/// result lies beneath a configured import root. Otherwise keep the path as
/// given, so ingest keeps resolving it beneath each import root.
///
/// Beneath the first root the path stays relative, so the acquisition label
/// keeps the caller's short name. Beneath a later root it becomes absolute,
/// because ingest tries a relative path against every root in order.
pub(crate) fn attachment_path(workspace: &Workspace, path: &Path) -> PathBuf {
    if path.is_absolute() || path == Path::new("-") {
        return path.to_owned();
    }
    let Some(candidate) = env::current_dir()
        .ok()
        .and_then(|cwd| lexical(&cwd.join(path)))
    else {
        return path.to_owned();
    };
    let roots = workspace.config().import_roots.iter().map(|root| {
        lexical(&if root.is_absolute() {
            root.clone()
        } else {
            workspace.root().join(root)
        })
    });
    for (index, root) in roots.enumerate() {
        let Some(relative) =
            root.and_then(|root| candidate.strip_prefix(&root).ok().map(Path::to_path_buf))
        else {
            continue;
        };
        if relative.as_os_str().is_empty() {
            break;
        }
        return if index == 0 { relative } else { candidate };
    }
    path.to_owned()
}

/// The repair for prose in the command position: `init` when no workspace
/// encloses or sits beside the working directory, else `onboard`, which
/// names the workspace's next step.
pub(crate) fn prose_repair() -> Vec<String> {
    let enclosing = env::current_dir().is_ok_and(|cwd| {
        cwd.ancestors()
            .any(|dir| dir.join("investigation.toml").is_file())
    });
    if enclosing || !nearby_workspaces().is_empty() {
        argv(&[PROGRAM_NAME, "onboard", "--format", "json"])
    } else {
        init_argv()
    }
}

/// The `init` command of the first step, as an argv.
fn init_argv() -> Vec<String> {
    argv(&[
        PROGRAM_NAME,
        "init",
        "./casework",
        "--actor",
        EXAMPLE_ACTOR,
        "--no-vault",
        "--import-root",
        ".",
        "--format",
        "json",
    ])
}

/// Repairs for parse errors that cost help-only agents their first calls in
/// the W17.03 runs (bn-gef3): a command written as a flag (`--init`), a
/// workspace path given where the command expects its own argument
/// (`start ./casework 'QUESTION'`), and a file given to `source` without
/// its subcommand. `None` leaves the error to the generic refusal.
pub(crate) fn parse_repair(
    error: &clap::Error,
    root: &clap::Command,
    args: &[OsString],
) -> Option<Failure> {
    let words: Vec<String> = args
        .iter()
        .skip(1)
        .map(|arg| arg.to_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    match error.kind() {
        clap::error::ErrorKind::UnknownArgument => misplaced_flag(error, &words)
            .or_else(|| command_as_flag(error, root, &words))
            .or_else(|| ingest_with_path(error, &words))
            .or_else(|| workspace_as_argument(root, &words)),
        clap::error::ErrorKind::InvalidSubcommand => source_without_subcommand(error, &words)
            .or_else(|| record_read_at_top_level(error, &words))
            .or_else(|| renamed_command(error, &words)),
        clap::error::ErrorKind::InvalidValue => {
            depth_name(error, &words).or_else(|| relation_value(error, &words))
        }
        clap::error::ErrorKind::ValueValidation => relation_value(error, &words),
        _ => None,
    }
}

/// Record kinds are read with the top-level `show ID` command. Repair the
/// common mistake of asking the kind group to `show`, `get`, `view`, or
/// `inspect` one record, retaining selectors such as `--workspace`/`--case`.
fn record_read_at_top_level(error: &clap::Error, words: &[String]) -> Option<Failure> {
    let invalid = match error.get(clap::error::ContextKind::InvalidSubcommand)? {
        clap::error::ContextValue::String(word) => word,
        _ => return None,
    };
    let command_at =
        (0..words.len()).find(|&at| is_command_word(words, at) && !words[at].starts_with('-'))?;
    let (kind_at, id_at) = if words[command_at] == *invalid
        && matches!(invalid.as_str(), "get" | "view" | "inspect")
    {
        (command_at, command_at + 1)
    } else if matches!(invalid.as_str(), "show" | "get" | "view" | "inspect")
        && words
            .get(command_at + 1)
            .is_some_and(|word| word == invalid)
        && READABLE_RECORD_GROUPS.contains(&words[command_at].as_str())
    {
        (command_at, command_at + 2)
    } else {
        return None;
    };
    let id = words.get(id_at).filter(|id| !id.starts_with('-'))?;
    let mut repair = words.to_vec();
    repair.splice(kind_at..=id_at, ["show".to_owned(), id.clone()]);
    let repair = std::iter::once(PROGRAM_NAME.to_owned())
        .chain(repair)
        .collect::<Vec<_>>();
    Some(
        Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "{0} records are read at the top level. To read one record: {0} show {1}",
                PROGRAM_NAME, id
            ),
        )
        .with_argv(repair),
    )
}

/// Root groups that name records and provide a list operation. `case` and
/// workflow groups also have lists, but their records are read differently.
const READABLE_RECORD_GROUPS: &[&str] = &[
    "observation",
    "hypothesis",
    "assessment",
    "conclusion",
    "option",
    "decision",
    "question",
    "objection",
    "source",
    "report",
];

/// The `brief --level` names and the `show --depth` names, in matching
/// order: a brief level and a record depth that read about as much.
const BRIEF_LEVELS: [&str; 3] = ["compact", "standard", "deep"];
const SHOW_DEPTHS: [&str; 3] = ["title", "summary", "full"];

/// `brief --level full` or `show --depth deep`: a depth name of the other
/// command (bn-1lau). The message lists both commands' names; the repair
/// is this invocation with the matching name when there is one, otherwise
/// the command's help.
fn depth_name(error: &clap::Error, words: &[String]) -> Option<Failure> {
    use clap::error::{ContextKind, ContextValue};
    let (Some(ContextValue::String(arg)), Some(ContextValue::String(value))) = (
        error.get(ContextKind::InvalidArg),
        error.get(ContextKind::InvalidValue),
    ) else {
        return None;
    };
    let (command, flag, own, other, other_flag) = if arg.starts_with("--level") {
        (
            "brief",
            "--level",
            BRIEF_LEVELS,
            SHOW_DEPTHS,
            "show --depth",
        )
    } else if arg.starts_with("--depth") {
        (
            "show",
            "--depth",
            SHOW_DEPTHS,
            BRIEF_LEVELS,
            "brief --level",
        )
    } else {
        return None;
    };
    if !words.iter().any(|word| word == command) {
        return None;
    }
    let matching = other
        .iter()
        .position(|name| name == value)
        .map(|at| own[at]);
    let mut message = format!(
        "{value:?} is not a {command} {flag} value. {command} {flag} takes {}, {} or {}; \
         {other_flag} takes {}, {} or {}.",
        own[0], own[1], own[2], other[0], other[1], other[2]
    );
    let repair = matching.and_then(|name| {
        message.push_str(&format!(
            " {other_flag} {value} reads about as much as {command} {flag} {name}."
        ));
        let mut replaced = false;
        let mut next_is_value = false;
        let argv: Vec<String> = words
            .iter()
            .map(|word| {
                if next_is_value {
                    next_is_value = false;
                    replaced = true;
                    return name.to_owned();
                }
                if word == flag {
                    next_is_value = true;
                } else if word
                    .strip_prefix(flag)
                    .and_then(|rest| rest.strip_prefix('='))
                    == Some(value)
                {
                    replaced = true;
                    return format!("{flag}={name}");
                }
                word.clone()
            })
            .collect();
        replaced.then(|| {
            std::iter::once(PROGRAM_NAME.to_owned())
                .chain(argv)
                .collect::<Vec<_>>()
        })
    });
    let repair =
        repair.unwrap_or_else(|| argv(&[PROGRAM_NAME, command, "--help", "--format", "json"]));
    Some(
        Failure::new(ErrorCode::InvalidInput, message)
            .at(flag)
            .with_argv(repair),
    )
}

/// `investigation --init ...`: a root command written as a flag.
fn command_as_flag(error: &clap::Error, root: &clap::Command, words: &[String]) -> Option<Failure> {
    let clap::error::ContextValue::String(flag) =
        error.get(clap::error::ContextKind::InvalidArg)?
    else {
        return None;
    };
    let name = flag.strip_prefix("--")?.split('=').next()?;
    let command = root.find_subcommand(name)?;
    let at = words
        .iter()
        .position(|word| word == flag || word.starts_with(&format!("{flag}=")))?;
    if words[..at]
        .iter()
        .any(|word| root.find_subcommand(word).is_some())
    {
        return None;
    }
    let name = command.get_name();
    let repair = if matches!(name, "init" | "start") {
        init_argv()
    } else {
        argv(&[PROGRAM_NAME, name, "--help", "--format", "json"])
    };
    let message = format!(
        "{flag} is not an option: {name} is a command, written without dashes. To start a case \
         from a local file:\n  {}\n  {PROGRAM_NAME} --workspace ./casework --actor {EXAMPLE_ACTOR} \
         start 'QUESTION' --attach FILE --format json",
        init_argv().join(" ")
    );
    Some(Failure::new(ErrorCode::InvalidInput, message).with_argv(repair))
}

/// Whether `path` is the root of a workspace.
fn is_workspace(path: &str) -> bool {
    Path::new(path).join("investigation.toml").is_file()
}

/// `investigation start ./casework 'QUESTION' ...`: a workspace path where
/// the command expects its own positional argument. The repair names it
/// with `--workspace` and keeps every other word.
fn workspace_as_argument(root: &clap::Command, words: &[String]) -> Option<Failure> {
    if words
        .iter()
        .any(|word| word == "--workspace" || word.starts_with("--workspace="))
    {
        return None;
    }
    // Long options of the whole tree that take a value, so that a value is
    // never taken for a positional argument.
    fn valued(command: &clap::Command, out: &mut Vec<String>) {
        for arg in command.get_arguments() {
            if let Some(long) = arg.get_long()
                && arg.get_action().takes_values()
            {
                out.push(format!("--{long}"));
            }
        }
        for sub in command.get_subcommands() {
            valued(sub, out);
        }
    }
    let mut flags = Vec::new();
    valued(root, &mut flags);
    let mut command = root;
    let mut skip = false;
    let mut found = None;
    for (index, word) in words.iter().enumerate() {
        if std::mem::take(&mut skip) {
            continue;
        }
        if word.starts_with('-') {
            skip = flags.contains(word);
            continue;
        }
        if let Some(sub) = command.find_subcommand(word) {
            command = sub;
            continue;
        }
        if command.get_name() == "init" {
            return None;
        }
        if is_workspace(word) {
            found = Some(index);
            break;
        }
    }
    let index = found?;
    let path = &words[index];
    let mut repair = argv(&[PROGRAM_NAME, "--workspace", path]);
    repair.extend(
        words
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != index)
            .map(|(_, word)| word.clone()),
    );
    let message = format!(
        "{path} is a workspace. Name it with --workspace {path} before the command; the \
         command's own arguments, such as the QUESTION of start, follow the command."
    );
    Some(Failure::new(ErrorCode::InvalidInput, message).with_argv(repair))
}

/// `investigation source FILE`: `source` needs its subcommand, `add`.
fn source_without_subcommand(error: &clap::Error, words: &[String]) -> Option<Failure> {
    let clap::error::ContextValue::String(word) =
        error.get(clap::error::ContextKind::InvalidSubcommand)?
    else {
        return None;
    };
    let at = words.iter().position(|each| each == word)?;
    if at == 0 || words[at - 1] != "source" || !Path::new(word).is_file() {
        return None;
    }
    let mut repair = vec![PROGRAM_NAME.to_owned()];
    repair.extend(words[..at].iter().cloned());
    repair.push("add".to_owned());
    repair.extend(words[at..].iter().cloned());
    let message = format!(
        "source takes a subcommand: source add {word} retains the file in an existing case. \
         With no case yet, {PROGRAM_NAME} start 'QUESTION' --attach {word} opens a case and \
         retains the file in one transaction."
    );
    Some(Failure::new(ErrorCode::InvalidInput, message).with_argv(repair))
}

/// `investigation source ingest ./FILE`: ingest reads a manifest from `--input`;
/// one local file is retained with `source add FILE` (bn-2da7: 58 positional
/// `ingest` calls in the 038d6b1f trial, each followed by a schema dig).
fn ingest_with_path(error: &clap::Error, words: &[String]) -> Option<Failure> {
    let clap::error::ContextValue::String(word) =
        error.get(clap::error::ContextKind::InvalidArg)?
    else {
        return None;
    };
    if !words.iter().any(|each| each == "ingest") || !Path::new(word).is_file() {
        return None;
    }
    let repair = ingest_as_source_add(words, word)?;
    let message = format!(
        "source ingest takes no file argument: it reads a JSON manifest from --input. To retain the \
         one file {word} in the case, run source add {word}; it extracts the text that \
         observations quote."
    );
    Some(Failure::new(ErrorCode::InvalidInput, message).with_argv(repair))
}

/// `words` (an invocation without the program name) with `ingest`, its
/// `--input` value and `file` replaced by `source add FILE`. The global
/// options, such as `--workspace`, `--case`, `--actor` and `--format`, stay.
/// `None` when `ingest` is not the command or stdin was the input.
pub(crate) fn ingest_as_source_add(words: &[String], file: &str) -> Option<Vec<String>> {
    let at = words.iter().position(|word| word == "ingest")?;
    let mut repair = vec![PROGRAM_NAME.to_owned()];
    // `source ingest` since bn-3dri: the parent word goes with the command.
    let head = if at > 0 && words[at - 1] == "source" {
        at - 1
    } else {
        at
    };
    repair.extend(words[..head].iter().cloned());
    repair.extend(["source".to_owned(), "add".to_owned(), file.to_owned()]);
    let mut rest = words[at + 1..].iter();
    while let Some(word) = rest.next() {
        if word == "--input" {
            if rest.next().is_some_and(|value| value == "-") {
                return None;
            }
        } else if word == "-" || word.starts_with("--input=-") {
            return None;
        } else if word != file && !word.starts_with("--input=") {
            repair.push(word.clone());
        }
    }
    Some(repair)
}

/// The invocation's words after the program name, when all are UTF-8.
pub(crate) fn invocation_words() -> Option<Vec<String>> {
    env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().ok())
        .collect()
}

/// For `source add FILE` in a workspace with no case: the `start` command
/// that opens a case and retains the same file.
pub(crate) fn start_for_source_add(workspace_argv: Vec<String>) -> Option<Vec<String>> {
    let words = invocation_words()?;
    let at = words
        .windows(2)
        .position(|pair| pair == ["source", "add"])?;
    let file = words.get(at + 2).filter(|word| !word.starts_with('-'))?;
    let mut argv = workspace_argv;
    if let Some(actor) = words.windows(2).find(|pair| pair[0] == "--actor") {
        argv.extend(actor.iter().cloned());
    }
    argv.extend(["start", "QUESTION", "--attach", file, "--format", "json"].map(str::to_owned));
    Some(argv)
}

/// Commands renamed by the bn-3dri restructure, old words first. There are no
/// aliases; a refusal names the new command, because clap's own "similar
/// subcommand" tip pointed `frontier` at `note`.
const RENAMED: &[(&[&str], &[&str])] = &[
    (&["evidence", "read"], &["source", "read"]),
    (&["evidence"], &["source", "read"]),
    (&["obsidian", "setup"], &["vault", "obsidian-setup"]),
    (&["obsidian"], &["vault", "obsidian-setup"]),
    (&["observe"], &["observation", "add"]),
    (&["ingest"], &["source", "ingest"]),
    (&["frontier"], &["gaps", "list"]),
    (&["blindspots"], &["gaps", "audit"]),
    (&["guide"], &["method", "show"]),
    (&["review-packet"], &["review", "packet"]),
    (&["calibration"], &["review", "calibration"]),
    (&["check"], &["workspace", "check"]),
    (&["exposure"], &["workspace", "exposure"]),
    (&["migrate"], &["workspace", "migrate"]),
    (&["doctor"], &["workspace", "doctor"]),
    (&["config"], &["workspace", "config"]),
    (&["retention"], &["workspace", "retention"]),
    (&["repair"], &["workspace", "repair"]),
    (&["tldr"], &["docs", "tldr"]),
];

/// The record nouns that have a `list` command, for `list observation`.
const LISTED_NOUNS: &[&str] = &[
    "observation",
    "hypothesis",
    "assessment",
    "conclusion",
    "option",
    "decision",
];

/// Root options that take a value, so a command word can be told from one.
const VALUED_GLOBALS: &[&str] = &["--workspace", "--case", "--actor", "--format", "--session"];

/// Whether `words[..at]` holds only root options, so `words[at]` is the
/// command word.
fn is_command_word(words: &[String], at: usize) -> bool {
    let mut index = 0;
    while index < at {
        let word = &words[index];
        if !word.starts_with('-') {
            return false;
        }
        index += if VALUED_GLOBALS.contains(&word.as_str()) {
            2
        } else {
            1
        };
    }
    index == at
}

/// `investigation frontier`, `investigation observe ...`: an old command
/// name; `investigation list observation`: a noun's list written the other
/// way round; `investigation measurement`: an operation name taken for a
/// command after a validity refusal (bn-3dri).
fn renamed_command(error: &clap::Error, words: &[String]) -> Option<Failure> {
    let clap::error::ContextValue::String(word) =
        error.get(clap::error::ContextKind::InvalidSubcommand)?
    else {
        return None;
    };
    let at = words.iter().position(|each| each == word)?;
    if !is_command_word(words, at) {
        return None;
    }
    let rest = &words[at..];
    let with = |old: usize, new: &[&str]| -> Vec<String> {
        std::iter::once(PROGRAM_NAME.to_owned())
            .chain(words[..at].iter().cloned())
            .chain(new.iter().map(|word| (*word).to_owned()))
            .chain(rest[old..].iter().cloned())
            .collect()
    };
    if word == "list"
        && let Some(noun) = rest
            .get(1)
            .filter(|noun| LISTED_NOUNS.contains(&noun.as_str()))
    {
        let message = format!("The noun comes first: {noun} list lists the case's {noun} records.");
        return Some(
            Failure::new(ErrorCode::InvalidInput, message).with_argv(with(2, &[noun, "list"])),
        );
    }
    let (old, new) = RENAMED.iter().find(|(old, _)| {
        old.len() <= rest.len() && old.iter().zip(rest).all(|(old, word)| old == word)
    })?;
    let message = format!(
        "{} was renamed: it is now {}. investigation --help lists every command.",
        old.join(" "),
        new.join(" ")
    );
    Some(Failure::new(ErrorCode::InvalidInput, message).with_argv(with(old.len(), new)))
}

/// The assessment relations, and words agents wrote for them (bn-3dri: 15
/// `--relation weakens` refusals in one 48-family run).
const RELATIONS: &[(&str, &[&str])] = &[
    (
        "supports",
        &[
            "support",
            "weakly_supports",
            "strengthens",
            "confirms",
            "corroborates",
            "consistent",
        ],
    ),
    (
        "contradicts",
        &[
            "contradict",
            "weakens",
            "weakly_contradicts",
            "refutes",
            "undermines",
            "disconfirms",
            "against",
            "opposes",
        ],
    ),
    (
        "non_diagnostic",
        &[
            "neutral",
            "irrelevant",
            "unrelated",
            "none",
            "independent",
            "non-diagnostic",
        ],
    ),
    (
        "inconclusive",
        &[
            "unclear",
            "mixed",
            "ambiguous",
            "uncertain",
            "partial",
            "unknown",
        ],
    ),
];

/// `assessment add ... --relation weakens`: the refusal lists the four
/// relations with what each means, and the repair is this invocation with
/// the relation the word most likely meant, or the command's help.
fn relation_value(error: &clap::Error, words: &[String]) -> Option<Failure> {
    use clap::error::{ContextKind, ContextValue};
    let (Some(ContextValue::String(arg)), Some(ContextValue::String(value))) = (
        error.get(ContextKind::InvalidArg),
        error.get(ContextKind::InvalidValue),
    ) else {
        return None;
    };
    if !arg.starts_with("--relation") {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    let meant = RELATIONS
        .iter()
        .find(|(name, words)| *name == lower || words.contains(&lower.as_str()))
        .map(|(name, _)| *name);
    let mut message = format!(
        "{value:?} is not a relation. --relation takes supports, contradicts (evidence against \
         the subject), non_diagnostic (bears on neither side) or inconclusive (cannot tell)."
    );
    let repair = match meant {
        Some(name) => {
            message.push_str(&format!(" For {value} use {name}."));
            let mut next_is_value = false;
            std::iter::once(PROGRAM_NAME.to_owned())
                .chain(words.iter().map(|word| {
                    if next_is_value {
                        next_is_value = false;
                        return name.to_owned();
                    }
                    if word == "--relation" {
                        next_is_value = true;
                    } else if word.starts_with("--relation=") {
                        return format!("--relation={name}");
                    }
                    word.clone()
                }))
                .collect()
        }
        None => {
            let at = words.iter().position(|word| word == "assessment")?;
            let mut help = vec![PROGRAM_NAME.to_owned()];
            help.extend(words.get(at..=at + 1)?.iter().cloned());
            help.push("--help".to_owned());
            help
        }
    };
    Some(
        Failure::new(ErrorCode::InvalidInput, message)
            .at("--relation")
            .with_argv(repair),
    )
}

/// The value of `flag` in `words` (`--flag VALUE` or `--flag=VALUE`), and
/// `words` without it.
fn take_flag(words: &[String], flag: &str) -> Option<(String, Vec<String>)> {
    let prefix = format!("{flag}=");
    let mut rest = Vec::new();
    let mut found = None;
    let mut index = 0;
    while index < words.len() {
        let word = &words[index];
        if found.is_none() && word == flag {
            found = Some(words.get(index + 1).cloned().unwrap_or_default());
            index += 2;
            continue;
        }
        if found.is_none()
            && let Some(value) = word.strip_prefix(&prefix)
        {
            found = Some(value.to_owned());
            index += 1;
            continue;
        }
        rest.push(word.clone());
        index += 1;
    }
    found.map(|value| (value, rest))
}

/// A JSON array of strings, or one text, as one line of text.
fn joined(value: &str) -> String {
    serde_json::from_str::<Vec<String>>(value)
        .map_or_else(|_| value.to_owned(), |items| items.join("; "))
}

/// `words` with `TEXT` added to `flag`'s value, or `flag TEXT` appended.
fn with_text(mut words: Vec<String>, flag: &str, text: &str, separator: &str) -> Vec<String> {
    if let Some(at) = words.iter().position(|word| word == flag)
        && let Some(value) = words.get_mut(at + 1)
    {
        value.push_str(separator);
        value.push_str(text);
    } else {
        words.extend([flag.to_owned(), text.to_owned()]);
    }
    words
}

/// `--limitations` and `--validity` on a write that has no such field
/// (bn-2kek: 13 `--limitations` refusals on assessment, conclusion and
/// hypothesis writes, and 3 `--validity` on hypothesis add, in one 48-family
/// run). Both are observation fields; the refusal says where the text
/// belongs, and the repair keeps it there.
fn misplaced_flag(error: &clap::Error, words: &[String]) -> Option<Failure> {
    let clap::error::ContextValue::String(given) =
        error.get(clap::error::ContextKind::InvalidArg)?
    else {
        return None;
    };
    let flag = given.split('=').next()?;
    let noun = ["assessment", "hypothesis", "conclusion"]
        .into_iter()
        .find(|noun| words.iter().any(|word| word == noun))?;
    let (value, rest) = take_flag(words, flag)?;
    let program = |words: Vec<String>| {
        std::iter::once(PROGRAM_NAME.to_owned())
            .chain(words)
            .collect::<Vec<_>>()
    };
    let (message, repair) = match (flag, noun) {
        ("--limitations", "assessment") => (
            "An assessment has no --limitations. A limitation of the evidence belongs on the \
             observation (observation add or observation correct --limitations), and one of the \
             answer on the conclusion (conclusion add --limitations). The repair adds the text to \
             --reason."
                .to_owned(),
            with_text(
                rest,
                "--reason",
                &format!("Limitation: {}", joined(&value)),
                " ",
            ),
        ),
        ("--limitations", "hypothesis") => (
            "A hypothesis has no --limitations. Say where it holds with --applicability, and what \
             would refute it with --falsifier. The repair passes the text as --applicability."
                .to_owned(),
            with_text(rest, "--applicability", &joined(&value), "; "),
        ),
        ("--question", "conclusion") => (
            "A conclusion has no --question. It is tied to a question through the hypotheses it \
             confirms: name a hypothesis of that question with conclusion add --confirms \
             HYP_ID (hypothesis add --question Q_ID puts a hypothesis on a question). The repair \
             drops --question; add --confirms to tie the conclusion."
                .to_owned(),
            rest,
        ),
        ("--evidence", "conclusion") => (
            "A conclusion has no --evidence (option compare and assessment add take it). Cite the \
             observations with conclusion add --support OBS_ID, once per observation. The repair \
             renames --evidence to --support."
                .to_owned(),
            words
                .iter()
                .map(|word| match word.strip_prefix("--evidence=") {
                    Some(value) => format!("--support={value}"),
                    None if word == "--evidence" => "--support".to_owned(),
                    None => word.clone(),
                })
                .collect(),
        ),
        ("--validity", _) => (
            format!(
                "A {noun} has no --validity: validity judges an observation's reading \
                 (observation add --validity, or observation correct OBS_ID --validity valid). \
                 The repair drops it."
            ),
            rest,
        ),
        _ => return None,
    };
    Some(
        Failure::new(ErrorCode::InvalidInput, message)
            .at(flag)
            .with_argv(program(repair)),
    )
}

/// A workspace `start` created because there was none (bn-h5r7).
pub(crate) struct CreatedWorkspace {
    pub(crate) root: PathBuf,
    import_roots: Vec<PathBuf>,
    actor: Option<Actor>,
}

/// Create the workspace `start` writes to when none exists: `--workspace
/// PATH` when PATH is missing or empty, else `./casework` when no workspace
/// encloses the working directory. The working directory (and the attached
/// file's directory, when outside it) is the import root; no vault is made;
/// `--actor` is recorded as this machine's actor, as `init --actor` does.
/// Without an actor from `--actor` or AGENT nothing is created: the refusal
/// names the flag.
pub(crate) fn start_workspace(
    global: &crate::Global,
    attach: &Path,
) -> Result<Option<CreatedWorkspace>, Failure> {
    let cwd = env::current_dir().map_err(|error| {
        Failure::new(
            ErrorCode::IoFailure,
            format!("Read working directory: {error}"),
        )
    })?;
    let root = match global.workspace.as_deref() {
        Some(path) => {
            let empty = fs::read_dir(path).map_or(true, |mut entries| entries.next().is_none());
            if path.join("investigation.toml").is_file() || !empty {
                return Ok(None);
            }
            cwd.join(path)
        }
        None => {
            if Workspace::locate(&cwd).is_ok() {
                return Ok(None);
            }
            let child = cwd.join("casework");
            if child.exists() {
                return Ok(None);
            }
            child
        }
    };
    let actor = global.actor.clone();
    if actor.is_none() && env::var_os("AGENT").is_none() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "start creates the workspace {} and needs an actor to attribute the case to. \
                 Pass --actor, for example --actor {EXAMPLE_ACTOR}.",
                root.display()
            ),
        )
        .at("--actor"));
    }
    let mut import_roots = vec![fs::canonicalize(&cwd).unwrap_or(cwd.clone())];
    if attach != Path::new("-")
        && let Some(parent) = fs::canonicalize(cwd.join(attach))
            .ok()
            .and_then(|file| file.parent().map(Path::to_path_buf))
        && !parent.starts_with(&import_roots[0])
    {
        import_roots.push(parent);
    }
    let workspace = Workspace::init_with_settings(&root, false, &import_roots, None)
        .map_err(crate::selection::workspace_failure)?;
    if let Some(actor) = &actor {
        workspace
            .set_local_actor(actor)
            .map_err(|error| crate::selection::workspace_failure(error).at("--actor"))?;
    }
    Ok(Some(CreatedWorkspace {
        root: workspace.root().to_path_buf(),
        import_roots,
        actor,
    }))
}

/// Say, first, that `start` created the workspace and where later commands
/// find it.
pub(crate) fn announce_created(
    output: &mut crate::Output,
    created: &CreatedWorkspace,
    concise: bool,
) {
    let root = created.root.display().to_string();
    let roots = created
        .import_roots
        .iter()
        .map(|root| root.display().to_string())
        .collect::<Vec<_>>();
    let mut text = format!(
        "workspace  created  {root}  (no workspace existed; import root {}; no vault)\n",
        roots.join(", ")
    );
    if let Some(actor) = &created.actor {
        text.push_str(&format!(
            "actor  {actor}  recorded for this workspace on this machine\n"
        ));
    }
    text.push_str(&format!("Later commands take --workspace {root}.\n"));
    if concise {
        text = format!("workspace created: {root} (no vault)\n");
    }
    output.prepend_text(&text);
    output.set_field(
        "workspace_created",
        json!({"workspace": root, "import_roots": roots, "local_actor": created.actor}),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actor_repair_repeats_the_invocation_unless_stdin_was_read() {
        let args = |parts: &[&str]| parts.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(
            with_example_actor(
                args(&["/tools/investigation", "start", "Q?", "--attach", "a.txt"]).into_iter()
            ),
            Some(
                [
                    "investigation",
                    "--actor",
                    EXAMPLE_ACTOR,
                    "start",
                    "Q?",
                    "--attach",
                    "a.txt"
                ]
                .map(str::to_owned)
                .to_vec()
            )
        );
        assert_eq!(
            with_example_actor(
                args(&["investigation", "start", "Q?", "--attach", "-"]).into_iter()
            ),
            None
        );
    }

    #[test]
    fn lexical_normalization_refuses_to_escape_the_root() {
        assert_eq!(
            lexical(Path::new("/work/casework/../source.txt")),
            Some(PathBuf::from("/work/source.txt"))
        );
        assert_eq!(
            lexical(Path::new("/work/./source.txt")),
            Some(PathBuf::from("/work/source.txt"))
        );
        assert_eq!(lexical(Path::new("/..")), None);
    }

    #[test]
    fn child_workspaces_lists_only_directories_with_a_config() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::create_dir(root.join("casework")).unwrap();
        fs::write(root.join("casework/investigation.toml"), "").unwrap();
        fs::create_dir(root.join("notes")).unwrap();
        fs::write(root.join("investigation.toml"), "").unwrap();
        assert_eq!(child_workspaces(root), vec![root.join("casework")]);
    }
}
