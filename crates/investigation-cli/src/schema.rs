use std::{collections::BTreeMap, env};

use clap::ArgGroup;
use investigation_core::{
    PROGRAM_NAME,
    catalog::{Catalog, OperationDescriptor, Status, standard_catalog, wire_schema},
    command::CommandVersion,
    identity::{Id, Kind},
    wire::{ErrorCode, Failure},
};
use investigation_store::Store;
use serde_json::{Value, json};

use crate::{
    Global, Output,
    selection::{open_workspace, read_actor, select_case, workspace_argv},
};

const WIRE_SCHEMAS: &[&str] = &[
    "record",
    "receipt",
    "error",
    "ingest",
    "ingest-receipt",
    "evidence-selector",
    "producer-run",
    "producer-run-receipt",
    "audit",
    "method-pack",
    "export-manifest",
    "dry-run",
    "producer-bundle",
];
const RESERVED_WIRE_SCHEMAS: &[&str] = &[];

fn wire_names() -> Vec<&'static str> {
    WIRE_SCHEMAS
        .iter()
        .chain(crate::capture_schema::NAMES)
        .copied()
        .collect()
}

#[derive(clap::Args)]
#[command(group(ArgGroup::new("selection").args(["operation", "list"])))]
pub(crate) struct Args {
    /// Operation or wire schema name. Use --list to see the available names.
    operation: Option<String>,
    /// With a noun, the verb of its command: schema assessment add is
    /// schema assessment.add.
    #[arg(hide = true)]
    verb: Option<String>,
    /// List available operations by workflow stage; also what schema with no argument prints.
    #[arg(long)]
    list: bool,
    /// Include reserved operation and wire names along with the active catalog.
    #[arg(long, requires = "list")]
    include_deferred: bool,
    /// Return the JSON Schema object by itself.
    #[arg(long, requires = "operation")]
    schema_only: bool,
    /// Print the whole description: lifecycle, transaction example and payload schema.
    #[arg(long, requires = "operation")]
    full: bool,
}

pub(crate) fn describe(args: Args, global: &Global) -> Result<Output, Failure> {
    let catalog = standard_catalog();
    // `schema` alone lists the operations (bn-3dri: agents ran it bare,
    // usually piped to head, and got a usage error).
    let Some(name) = args.operation.as_deref().filter(|_| !args.list) else {
        return Ok(list(&catalog, args.include_deferred));
    };
    // `schema NOUN VERB` (bn-1a7q: `schema assessment add` was refused seven
    // times in one run): the operation that command writes.
    let joined;
    let name = match args.verb.as_deref() {
        None => name,
        Some(verb) => {
            joined = investigation_core::catalog::shortcuts()
                .iter()
                .find(|spec| spec.path == [name, verb])
                .map(|spec| match spec.target {
                    investigation_core::catalog::ShortcutTarget::Operation(op) => op.to_owned(),
                    investigation_core::catalog::ShortcutTarget::Ingest => "ingest".to_owned(),
                })
                .unwrap_or_else(|| format!("{name}.{verb}"));
            joined.as_str()
        }
    };
    if let Some(schema) = crate::capture_schema::schema(name) {
        return Ok(if args.schema_only {
            raw(schema)
        } else {
            crate::capture_schema::describe(name)
        });
    }
    if let Some(schema) = wire_value(name) {
        return Ok(if args.schema_only {
            raw(schema)
        } else {
            let purpose = match name {
                "record" => "Submit a transaction with investigation record --input FILE.",
                "receipt" => "Inspect the result of an accepted transaction.",
                "ingest" => {
                    "Retain original source bytes with investigation source ingest --input FILE."
                }
                "ingest-receipt" => "Inspect the receipt and retained items from ingest or start.",
                "evidence-selector" => {
                    "Choose a digest-bound selection for investigation source read."
                }
                "producer-run" => {
                    "Record one completed producer run with investigation source ingest --input ENVELOPE."
                }
                "producer-run-receipt" => {
                    "Inspect the Run, retained items and outcomes from a producer-run ingest."
                }
                "audit" => {
                    "Read the response of investigation gaps audit, a read-only structural audit."
                }
                "export-manifest" => {
                    "Read export-manifest.json, written last into every directory investigation export creates."
                }
                "producer-bundle" => {
                    "Read producer-bundle.json from investigation export --kind producer-bundle, or re-import it with investigation source ingest --input."
                }
                "dry-run" => {
                    "Read the would-be receipt that a write given --dry-run returns without committing."
                }
                "method-pack" => {
                    "Author an inv.method-pack.v1 TOML file (tables decode to this shape); retain it with ingest and pin it with method_pack.adopt."
                }
                _ => "Inspect the shape of an error and its repair guidance.",
            };
            let mut value = json!({"name": name, "purpose": purpose});
            let mut text = format!("{name}  {purpose}\n");
            if name == "ingest" {
                // bn-2da7: agents retaining one file read this 16.7 KB schema
                // several times to build a manifest. Lead with the one-file
                // command and a minimal manifest, then the schema.
                let (one_file, example) = ingest_example();
                text.push_str(&format!(
                    "One local file needs no manifest: {}\nMinimal manifest (paths resolve beneath configured import roots)\n{}\nSchema\n",
                    one_file.join(" "),
                    pretty(&example)
                ));
                value["one_file"] = json!(one_file);
                value["example"] = example;
            }
            text.push_str(&pretty(&schema));
            value["schema"] = schema;
            if name == "producer-run" {
                let (example, behavior) = producer_run_example();
                text.push_str(&format!(
                    "\nSchematic example (paths resolve beneath configured import roots)\n{}\nBehavior: {}",
                    pretty(&example),
                    behavior.join(" ")
                ));
                value["example"] = example;
                value["behavior"] = json!(behavior);
            }
            Output::success("schema", value, text)
        });
    }

    let Some(descriptor) = catalog.get(name) else {
        return noun(name, &catalog).ok_or_else(|| unknown(name, &catalog));
    };
    if args.schema_only {
        let schema = descriptor.payload_schema().ok_or_else(|| {
            Failure::new(
                ErrorCode::InvalidInput,
                "This operation does not have a published schema yet.",
            )
            .at("operation")
            .with_argv(list_argv())
        })?;
        return Ok(raw(
            serde_json::to_value(schema).expect("payload schema serializes")
        ));
    }

    let mut description = serde_json::to_value(descriptor).expect("descriptor serializes");
    let info = descriptor.info();
    let mut report = format!(
        "{name}  {}\nWhen: {}\nLifecycle: {}\nEffects: {}\nReturns: {}\nRevisions: {}\nRetry: {}\nRepair: {}",
        info.summary,
        info.when_to_use,
        info.lifecycle,
        info.effects,
        info.returns,
        info.revision_rule,
        info.idempotency,
        info.repair,
    );
    let available = catalog.available_operation(name).is_ok();
    description["available"] = json!(available);
    if available && let Some(example) = descriptor.example() {
        let transaction = transaction_form(descriptor, example, global)?;
        report.push_str(&format!(
            "\nTransaction example ({})\n{}\nGuidance: {}",
            transaction["status"].as_str().unwrap_or_default(),
            pretty(&transaction["input"]),
            transaction["guidance"].as_str().unwrap_or_default(),
        ));
        if let Some(fields) = transaction["unresolved_fields"]
            .as_array()
            .filter(|fields| !fields.is_empty())
        {
            report.push_str(&format!(
                "\nResolve: {}",
                fields
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        description["transaction_example"] = transaction;
    } else if !available {
        report.push_str("\nAvailability: deferred");
        if let Some(example) = descriptor.example() {
            report.push_str(&format!("\nPayload example\n{}", pretty(example)));
        }
    }
    if !info.related.is_empty() {
        report.push_str(&format!("\nRelated: {}", info.related.join(", ")));
    }
    if let Some(schema) = descriptor.payload_schema() {
        report.push_str(&format!(
            "\nPayload schema\n{}",
            serde_json::to_string_pretty(schema).expect("schema serializes")
        ));
    }
    if !args.full {
        // bn-2kek: the full text of `schema observation.add` is 23 KB and
        // agents read it to find one flag. The text leads with the command
        // and the fields; --full and the JSON keep everything.
        report = compact(descriptor, name);
    }
    Ok(Output::success("schema", description, report))
}

/// The words of the first noun command that writes `operation`, as `next`
/// and `gaps list` print it in place of the operation's schema (bn-1m4q):
/// the command path, then each required argument. The first required
/// positional that names a record takes `subject` when it is of that
/// record's kind; every other required argument is its placeholder.
/// `None` when no noun command writes the operation.
/// `None` too when several commands write it: `conclusion supersede` and
/// `conclusion retract` both write `conclusion.disposition`, and only the
/// status tells them apart, so a suggestion never guesses the word (bn-3o68).
pub(crate) fn noun_words(operation: &str, subject: Option<&str>) -> Option<Vec<String>> {
    let spec = only_command(operation)?;
    let subject = subject.and_then(|id| {
        let kind = id.parse::<investigation_core::identity::Id>().ok()?.kind();
        Some((id, format!("{kind:?}").to_lowercase()))
    });
    let mut words: Vec<String> = spec.path.iter().map(|word| (*word).to_owned()).collect();
    let mut filled = false;
    for argument in spec.arguments.iter().filter(|argument| argument.required) {
        let names_subject = argument.positional
            && !filled
            && subject.as_ref().is_some_and(|(_, kind)| {
                // A gap about a Review is not one a review's or objection's
                // subject_ref takes: the review's own subject is.
                argument.payload_paths.first().is_some_and(|path| {
                    (*path == "subject_ref" && kind != "review") || *path == format!("{kind}_ref")
                })
            });
        if let Some(long) = argument.long {
            words.push(format!("--{long}"));
        }
        match (&subject, names_subject) {
            (Some((id, _)), true) => {
                filled = true;
                words.push((*id).to_owned());
            }
            _ => words.push(argument.value_name.to_owned()),
        }
    }
    Some(words)
}

/// The noun command words of `operation` without its arguments, for a line
/// that names what to record: `question add` for `question.create`.
/// `None` when no command, or more than one, writes it (see [`noun_words`]).
pub(crate) fn noun_name(operation: &str) -> Option<String> {
    only_command(operation).map(|spec| spec.path.join(" "))
}

/// The one noun command that writes `operation`, or `None` when there is
/// none or more than one.
fn only_command(
    operation: &str,
) -> Option<&'static investigation_core::catalog::ShortcutDescriptor> {
    let mut specs = investigation_core::catalog::shortcuts().iter().filter(|spec| {
        matches!(spec.target, investigation_core::catalog::ShortcutTarget::Operation(op) if op == operation)
    });
    let spec = specs.next()?;
    specs.next().is_none().then_some(spec)
}

/// The noun commands that write `operation`.
fn commands_for(operation: &str) -> Vec<String> {
    investigation_core::catalog::shortcuts()
        .iter()
        .filter(|spec| {
            matches!(spec.target, investigation_core::catalog::ShortcutTarget::Operation(op) if op == operation)
        })
        .map(|spec| {
            let mut words = vec![PROGRAM_NAME.to_owned()];
            words.extend(spec.path.iter().map(|word| (*word).to_owned()));
            for argument in spec.arguments {
                match (argument.long, argument.required) {
                    (None, true) => words.push(argument.value_name.to_owned()),
                    (None, false) => words.push(format!("[{}]", argument.value_name)),
                    (Some(long), true) => words.push(format!("--{long} {}", argument.value_name)),
                    _ => {}
                }
            }
            words.join(" ")
        })
        .collect()
}

/// The short text report of one operation.
fn compact(descriptor: &OperationDescriptor, name: &str) -> String {
    let info = descriptor.info();
    let mut report = format!("{name}  {}", info.summary);
    if info.when_to_use != info.summary {
        report.push_str(&format!("\nWhen: {}", info.when_to_use));
    }
    let commands = commands_for(name);
    for command in &commands {
        report.push_str(&format!("\nCommand: {command}"));
    }
    // One line for every command's options; commands that share an
    // operation share options once (bn-3o68).
    let mut options: Vec<String> = Vec::new();
    for spec in investigation_core::catalog::shortcuts().iter().filter(|spec| {
        matches!(spec.target, investigation_core::catalog::ShortcutTarget::Operation(op) if op == name)
    }) {
        for argument in spec.arguments.iter().filter(|argument| !argument.required) {
            if let Some(long) = argument.long {
                let repeat = if argument.multiple { " (repeatable)" } else { "" };
                let option = format!("--{long} {}{repeat}", argument.value_name);
                if !options.contains(&option) {
                    options.push(option);
                }
            }
        }
    }
    if !options.is_empty() {
        report.push_str(&format!("\nOptions: {}", options.join(", ")));
    }
    if !commands.is_empty() {
        report.push_str(
            "\nSeveral writes in one call: investigation batch FILE, one command per line.",
        );
    }
    if let Some(schema) = descriptor.payload_schema() {
        let schema = serde_json::to_value(schema).expect("payload schema serializes");
        let required: Vec<&str> = schema["required"]
            .as_array()
            .map(|names| names.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        if let Some(properties) = schema["properties"].as_object() {
            let fields: Vec<String> = properties
                .keys()
                .map(|field| {
                    if required.contains(&field.as_str()) {
                        format!("{field} (required)")
                    } else {
                        field.clone()
                    }
                })
                .collect();
            report.push_str(&format!("\nPayload fields: {}", fields.join(", ")));
        }
    }
    report.push_str(&format!(
        "\nMore: investigation schema {name} --full prints the lifecycle, a transaction example and the payload schema."
    ));
    report
}

/// `schema NOUN` (bn-2kek: agents ran `schema observation` nine times in one
/// 48-family run): the noun's operations, and the commands that write them.
fn noun(name: &str, catalog: &Catalog) -> Option<Output> {
    // The noun as given, then a plural made singular: `hypothesis` must not
    // lose its own final s (the first bn-2kek run: `schema hypothesis` was
    // refused three times).
    let given = name.replace('-', "_");
    let singular = given
        .strip_suffix("ses")
        .map(|stem| format!("{stem}sis"))
        .or_else(|| given.strip_suffix('s').map(str::to_owned));
    let of = |noun: &str| -> Vec<&'static str> {
        catalog
            .available()
            .map(|operation| operation.info().name)
            .filter(|operation| operation.split('.').next() == Some(noun))
            .collect()
    };
    let (noun, operations) = std::iter::once(given.clone())
        .chain(singular)
        .map(|noun| {
            let operations = of(&noun);
            (noun, operations)
        })
        .find(|(_, operations)| !operations.is_empty())?;
    let mut text = format!("{noun} operations\n");
    let mut listed = Vec::new();
    for operation in &operations {
        let descriptor = catalog
            .get(operation)
            .expect("an available operation is in the catalog");
        let commands = commands_for(operation);
        text.push_str(&format!("  {operation}  {}\n", descriptor.info().summary));
        for command in &commands {
            text.push_str(&format!("    {command}\n"));
        }
        listed.push(json!({"operation": operation, "summary": descriptor.info().summary, "commands": commands}));
    }
    text.push_str("Next: investigation schema OPERATION for one operation's fields.");
    Some(Output::success(
        "schema",
        json!({"noun": noun, "operations": listed}),
        text,
    ))
}

/// A wire schema served by name, other than the capture schemas.
fn wire_value(name: &str) -> Option<Value> {
    let wire = match name {
        "ingest" => Some(investigation_store::store::ingest::manifest_schema()),
        "ingest-receipt" => Some(investigation_store::store::ingest::receipt_schema()),
        "producer-run" => Some(investigation_store::store::ingest::producer_run::envelope_schema()),
        "producer-run-receipt" => {
            Some(investigation_store::store::ingest::producer_run::receipt_schema())
        }
        "audit" => Some(investigation_core::blindspot::audit_schema()),
        "method-pack" => Some(investigation_core::method_pack::schema()),
        "export-manifest" => Some(investigation_render::export::manifest_schema()),
        "dry-run" => Some(crate::dry_run::schema()),
        "producer-bundle" => Some(investigation_render::export::producer_bundle::bundle_schema()),
        _ => wire_schema(name),
    }?;
    Some(serde_json::to_value(wire).expect("wire schema serializes"))
}

/// The published v1 contracts as `scripts/check-v1-schemas.py` lays them out
/// under `schemas/v1`: file name and JSON bytes, `catalog.json` included. A
/// workspace archive carries them so its journal can be read without this
/// program.
pub(crate) fn published_documents() -> Vec<(String, Vec<u8>)> {
    let catalog = standard_catalog();
    let mut documents = BTreeMap::<String, Value>::new();
    let mut wire = serde_json::Map::new();
    for name in wire_names() {
        let file = format!(
            "{}.schema.json",
            if name == "record" { "command" } else { name }
        );
        let mut schema = crate::capture_schema::schema(name)
            .or_else(|| wire_value(name))
            .expect("every wire name has a schema");
        schema["$id"] = json!(format!("urn:investigation:schema:v1:wire:{name}"));
        wire.insert(name.to_owned(), json!(file));
        documents.insert(file, schema);
    }
    let mut groups = BTreeMap::<&str, Vec<&str>>::new();
    for operation in catalog.available() {
        let info = operation.info();
        groups.entry(info.stage).or_default().push(info.name);
    }
    let mut operations = serde_json::Map::new();
    for operation in catalog.available() {
        let name = operation.info().name;
        let Some(payload) = operation.payload_schema() else {
            continue;
        };
        let file = format!("operations/{name}.schema.json");
        let mut schema = serde_json::to_value(payload).expect("payload schema serializes");
        schema["$id"] = json!(format!("urn:investigation:schema:v1:operation:{name}"));
        operations.insert(name.to_owned(), json!(file));
        documents.insert(file, schema);
    }
    let reserved: Vec<_> = catalog
        .operations()
        .filter(|descriptor| descriptor.status() == Status::Deferred)
        .map(|descriptor| descriptor.info().name)
        .collect();
    let stages: Vec<_> = groups
        .into_iter()
        .map(|(stage, operations)| json!({"stage": stage, "operations": operations}))
        .collect();
    documents.insert(
        "catalog.json".to_owned(),
        json!({
            "schema_version": "inv.catalog.v1",
            "wire_schemas": wire,
            "operations": operations,
            "stages": stages,
            "reserved_operations": reserved,
            "reserved_wire_schemas": RESERVED_WIRE_SCHEMAS,
        }),
    );
    documents
        .into_iter()
        .map(|(file, value)| {
            let mut bytes = serde_json::to_vec_pretty(&value).expect("schema serializes");
            bytes.push(b'\n');
            (file, bytes)
        })
        .collect()
}

fn list(catalog: &Catalog, include_deferred: bool) -> Output {
    let mut groups = BTreeMap::<&str, Vec<&str>>::new();
    for operation in catalog.available() {
        let info = operation.info();
        groups.entry(info.stage).or_default().push(info.name);
    }
    let mut text: Vec<_> = groups
        .iter()
        .map(|(stage, names)| format!("{stage}  {}", names.join(", ")))
        .collect();
    let wire_schemas = wire_names();
    text.push(format!("wire  {}", wire_schemas.join(", ")));
    text.push("Inspect: investigation schema OPERATION".into());
    let stages: Vec<_> = groups
        .into_iter()
        .map(|(stage, operations)| json!({"stage": stage, "operations": operations}))
        .collect();
    let mut value = json!({"stages": stages, "wire_schemas": wire_schemas});
    if include_deferred {
        let reserved: Vec<_> = catalog
            .operations()
            .filter(|descriptor| descriptor.status() == Status::Deferred)
            .map(|descriptor| descriptor.info().name)
            .collect();
        text.push(format!("reserved operations  {}", reserved.join(", ")));
        text.push(format!(
            "reserved wire  {}",
            RESERVED_WIRE_SCHEMAS.join(", ")
        ));
        value["reserved_operations"] = json!(reserved);
        value["reserved_wire_schemas"] = json!(RESERVED_WIRE_SCHEMAS);
    }
    Output::success("schema_list", value, text.join("\n"))
}

/// The plan's schematic envelope. It is relative to an existing fixture
/// directory: put the directory in `import_roots` and `ingest` resolves the path.
/// The one-file command, and a minimal manifest that retains two files with
/// their decoded text.
fn ingest_example() -> (Vec<String>, Value) {
    (
        [
            PROGRAM_NAME,
            "--workspace",
            "./casework",
            "source",
            "add",
            "./FILE",
            "--case",
            "<CASE_ID>",
            "--format",
            "json",
        ]
        .map(str::to_owned)
        .to_vec(),
        json!({
            "schema_version": "inv.ingest.v1",
            "command_id": "ingest-logs-1",
            "actor": "agent:investigator",
            "case_id": "<CASE_ID>",
            "source": {"title": "Request logs"},
            "paths": ["results.log", "retry.log"],
            "extract_text": true
        }),
    )
}

fn producer_run_example() -> (Value, [&'static str; 6]) {
    (
        json!({
            "schema_version": "inv.producer-run.v1",
            "producer": {"name": "example-benchmark", "version": "0.1.0", "instance": "local-a"},
            "external_run_id": "bench-run-002",
            "intent": {"label": "compare two queue settings", "external_plan_digest": null},
            "execution": {"state": "completed", "exit_code": 0, "started_at": null, "ended_at": null, "clock_quality": "unknown"},
            "environment": {"revision": "build-abc123", "workload": "fixture-small", "machine": "controlled-fixture"},
            "artifacts": [
                {"role": "original-output", "path": "./bench-result.json", "expected_sha256": null, "media_type": "application/json", "classification": "internal"}
            ],
            "assertions": [{"kind": "reported_metric", "name": "latency.p99", "value": 18.7, "unit": "ms", "validity_claim": "producer_reported"}],
            "controls": [{"name": "steady-load", "producer_result": "reported_pass"}],
            "receipts": [],
            "limitations": ["Single synthetic workload; representative production profile not established"]
        }),
        [
            "Records one Run plus a Source and Artifact for the envelope bytes and for each retained artifact, in one transaction.",
            "Without --case it creates a minimal record-mode case. The actor comes from --actor or settings; the command ID is derived from the content.",
            "producer.name and external_run_id identify the attempt: identical content records nothing, changed content revises the same Run and Sources.",
            "Assertions, controls and receipts stay attributed producer claims on the Run; no Observation, Assessment or Conclusion is created.",
            "Execution state and exit code set no measurement validity; the Run's evidence_validity stays unknown.",
            "A missing artifact or an expected_sha256 mismatch affects that item only and makes the Run's evidence completeness partial.",
        ],
    )
}

fn raw(schema: Value) -> Output {
    let text = pretty(&schema);
    Output::new(schema, text)
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("JSON value serializes")
}

fn list_argv() -> Vec<String> {
    [PROGRAM_NAME, "schema", "--list", "--format", "json"]
        .map(str::to_owned)
        .to_vec()
}

fn unknown(name: &str, catalog: &Catalog) -> Failure {
    let mut suggestions: Vec<_> = catalog
        .available()
        .map(|operation| operation.info().name)
        .chain(wire_names())
        .map(|candidate| (edit_distance(name, candidate), candidate))
        .filter(|(distance, _)| *distance <= 3)
        .collect();
    suggestions.sort_unstable();
    let suggestions: Vec<_> = suggestions
        .into_iter()
        .take(3)
        .map(|(_, name)| name)
        .collect();
    let message = if suggestions.is_empty() {
        "Unknown operation. Run investigation schema --list.".into()
    } else {
        format!(
            "Unknown operation. Did you mean {}?",
            suggestions.join(", ")
        )
    };
    let mut failure = Failure::new(ErrorCode::InvalidInput, message)
        .at("operation")
        .with_argv(list_argv());
    failure.error.expected = Some(json!(suggestions));
    failure
}

fn edit_distance(input: &str, candidate: &str) -> usize {
    let candidate: Vec<_> = candidate.chars().collect();
    let mut row: Vec<_> = (0..=candidate.len()).collect();
    for (index, left) in input.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = index + 1;
        for (column, right) in candidate.iter().enumerate() {
            let above = row[column + 1];
            row[column + 1] = (above + 1)
                .min(row[column] + 1)
                .min(diagonal + usize::from(left != *right));
            diagonal = above;
        }
    }
    row[candidate.len()]
}

fn transaction_form(
    descriptor: &OperationDescriptor,
    example: &Value,
    global: &Global,
) -> Result<Value, Failure> {
    let name = descriptor.info().name;
    let workspace = match open_workspace(global.workspace.as_deref()) {
        Ok(workspace) => Some(workspace),
        Err(failure)
            if global.workspace.is_none() && failure.error.code == ErrorCode::WorkspaceRequired =>
        {
            None
        }
        Err(failure) => return Err(failure),
    };
    let mut unresolved_fields = Vec::new();
    let actor = workspace
        .as_ref()
        .and_then(|workspace| read_actor(workspace, global.actor.as_ref(), None).ok())
        .or_else(|| global.actor.clone())
        .or_else(|| env::var("AGENT").ok().and_then(|actor| actor.parse().ok()));
    if actor.is_none() {
        unresolved_fields.push("/actor".into());
    }

    let mut case = None;
    let mut case_revision = None;
    if name != "case.create" {
        if let Some(workspace) = &workspace {
            let mut store = Store::open(workspace.clone());
            match select_case(&mut store, global.case.as_deref()) {
                Ok(id) => {
                    case = Some(id);
                    let replay = store.case(id)?;
                    case_revision = replay
                        .state
                        .current(id)
                        .map(|record| record.header.revision.0);
                }
                Err(failure) if failure.error.code == ErrorCode::CaseRequired => {}
                Err(failure) => return Err(failure),
            }
        }
        if case.is_none() {
            unresolved_fields.push("/case_id".into());
        }
    }

    let mut operations = example_operations(name, example);
    substitute_references(
        &mut operations,
        "/operations",
        case.zip(case_revision),
        &mut unresolved_fields,
    );
    if !matches!(name, "case.create" | "question.create") {
        unresolved_fields.push("/preconditions".into());
    }
    let mut argv = workspace
        .as_ref()
        .map(workspace_argv)
        .unwrap_or_else(|| vec![PROGRAM_NAME.into(), "--workspace".into(), "PATH".into()]);
    argv.extend(["record", "--input", "transaction.json", "--format", "json"].map(str::to_owned));
    Ok(json!({
        "status": if unresolved_fields.is_empty() && workspace.is_some() { "runnable_example" } else { "incomplete_form" },
        "workspace_required": workspace.is_none(),
        "unresolved_fields": unresolved_fields,
        "guidance": guidance(name),
        "input": {
            "schema_version": CommandVersion::V1,
            "command_id": format!("example-{}", name.replace('.', "-")),
            "case_id": case,
            "actor": actor,
            "preconditions": [],
            "operations": operations,
        },
        "argv": argv,
    }))
}

/// The alias the first of two rival hypotheses declares in the
/// `hypothesis.create` transaction example.
const FIRST_RIVAL: &str = "first-rival";

/// The operations of a transaction example: the operation once, or for
/// `hypothesis.create` two rivals created in order (DF.03). The second names
/// the first by its alias, because an alias names only an earlier operation;
/// the rivalry counts in both directions, so the first needs no forward
/// reference.
fn example_operations(name: &str, example: &Value) -> Value {
    if name != "hypothesis.create" {
        return json!([{"op": name, "payload": example}]);
    }
    let mut second = example.clone();
    second["statement"] = json!("A slow consumer holds each burst in the queue.");
    second["possible_falsifiers"] = json!(["Consumer latency stays flat during a burst."]);
    second["rival_refs"] = json!([{"client_ref": FIRST_RIVAL}]);
    json!([
        {"op": name, "client_ref": FIRST_RIVAL, "payload": example},
        {"op": name, "client_ref": "second-rival", "payload": second},
    ])
}

/// What a transaction example tells its reader beyond its input.
fn guidance(name: &str) -> String {
    let mut text = "Choose a unique command_id for your write. Reuse that ID only with identical \
                    input and attribution."
        .to_owned();
    if name == "hypothesis.create" {
        text.push_str(
            " Rivals in one transaction: create them in order and let each name only those \
             before it in rival_refs, by client_ref. An alias names only an earlier operation, \
             and a rivalry recorded once counts in both directions.",
        );
    }
    text
}

/// Only the selected case has an unambiguous correspondence with a catalog reference.
fn substitute_references(
    value: &mut Value,
    path: &str,
    case: Option<(Id, u64)>,
    unresolved: &mut Vec<String>,
) {
    match value {
        Value::Object(fields) => {
            if let Some(id) = fields
                .get("id")
                .and_then(Value::as_str)
                .and_then(|id| id.parse::<Id>().ok())
                && id.kind() == Kind::Case
                && let Some((case_id, revision)) = case
            {
                fields.insert("id".into(), json!(case_id));
                if fields.contains_key("revision") {
                    fields.insert("revision".into(), json!(revision));
                }
                return;
            }
            for (field, value) in fields {
                let field = field.replace('~', "~0").replace('/', "~1");
                substitute_references(value, &format!("{path}/{field}"), case, unresolved);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter_mut().enumerate() {
                substitute_references(value, &format!("{path}/{index}"), case, unresolved);
            }
        }
        Value::String(id) => {
            if let Ok(reference) = id.parse::<Id>() {
                if let Some((case_id, _)) = case
                    && reference.kind() == Kind::Case
                {
                    *id = case_id.to_string();
                } else {
                    unresolved.push(path.into());
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use investigation_core::catalog::{ShortcutTarget, shortcuts};

    /// bn-3o68: two commands write `conclusion.disposition`. A suggestion
    /// built from the operation alone cannot know the status, so it names
    /// no command rather than the wrong one; each command fixes its status.
    #[test]
    fn an_operation_two_commands_write_is_never_suggested_by_guess() {
        let conclusion = "concl-000000000001";
        assert_eq!(noun_words("conclusion.disposition", Some(conclusion)), None);
        assert_eq!(noun_name("conclusion.disposition"), None);
        // An operation one command writes is still suggested.
        assert_eq!(
            noun_words("conclusion.validate", Some(conclusion)).unwrap(),
            ["conclusion", "validate", conclusion, "--review", "REV_ID"]
        );
        // Every operation several commands write is refused the same way.
        let mut shared = Vec::new();
        for spec in shortcuts() {
            let ShortcutTarget::Operation(operation) = spec.target else {
                continue;
            };
            let writers = shortcuts()
                .iter()
                .filter(|other| matches!(other.target, ShortcutTarget::Operation(op) if op == operation))
                .count();
            if writers > 1 {
                assert_eq!(noun_words(operation, None), None, "{operation}");
                shared.push(spec.path.join(" "));
            }
        }
        assert_eq!(shared, ["conclusion supersede", "conclusion retract"]);
        // Each command that writes the disposition names its own status.
        for path in &shared {
            let words: Vec<&str> = path.split(' ').collect();
            assert!(
                crate::shortcuts::disposition_status(&words).is_some(),
                "{path} names no status"
            );
        }
        assert_eq!(
            crate::shortcuts::disposition_status(&["conclusion", "supersede"]),
            Some("superseded")
        );
        assert_eq!(
            crate::shortcuts::disposition_status(&["conclusion", "retract"]),
            Some("retracted")
        );
    }
}
