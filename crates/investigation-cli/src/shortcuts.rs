//! Catalog-generated single-operation flag shortcuts.

use std::{collections::BTreeMap, io::Write, path::PathBuf};

use clap::{Arg, ArgAction, ArgMatches, Command, FromArgMatches, builder::ValueParser};
use investigation_core::{
    catalog::{
        SHORTCUT_PARENTS, ShortcutDescriptor, ShortcutTarget, shortcuts as shortcut_specs,
        standard_catalog,
    },
    command::{Command as RecordCommand, Operation},
    header::Actor,
    identity::{Id, IdSource, Kind, ResolveError, SystemIdSource, resolve_prefix},
    wire::{ErrorCode, Failure},
};
use investigation_store::{Store, store::ingest};
use schemars::schema_for;
use serde_json::{Value, json};

use crate::{
    Global, Output, evidence, receipt_output,
    selection::{select_actor, select_case},
    with_workspace_repair,
};

#[derive(Clone)]
pub(crate) struct ParsedShortcut {
    pub(crate) global: Global,
    pub(crate) path: Vec<String>,
    pub(crate) values: BTreeMap<String, String>,
    /// The values of each repeatable flag, in order.
    pub(crate) lists: BTreeMap<String, Vec<String>>,
    /// The command-line position of each value in `lists`, to order the
    /// values of different flags (`--applies-when` after its `--lesson`).
    pub(crate) positions: BTreeMap<String, Vec<usize>>,
    /// Flags that take one value but were given again (bn-306e): the id and
    /// every value given. Refused by `refuse_repeated` with a repair.
    pub(crate) repeated: BTreeMap<String, Vec<String>>,
    pub(crate) payload_overrides: BTreeMap<String, Value>,
    pub(crate) command_id: Option<String>,
    pub(crate) print_envelope: bool,
    pub(crate) dry_run: bool,
    /// `source add --allow-duplicate`: add bytes the case already holds.
    pub(crate) allow_duplicate: bool,
    /// The `client_ref` of the Source a `source add` line of a batch adds,
    /// `batch-LABEL` (bn-b1ei): set by the batch, never by a flag.
    pub(crate) source_ref: Option<String>,
}

/// A repeatable flag that names records (`--evidence`, `--support`,
/// `--rival`, …): it takes several values, by repeating it, by commas, or
/// after one flag (bn-h5r7).
fn is_record_list(argument: &investigation_core::catalog::ShortcutArgument) -> bool {
    argument.multiple && !argument.positional && argument.value_name.ends_with("ID")
}

/// The `--NAME` of every record-list flag of every shortcut.
fn record_list_flags() -> Vec<String> {
    let mut flags: Vec<String> = shortcut_specs()
        .iter()
        .flat_map(|spec| spec.arguments.iter())
        .filter(|argument| is_record_list(argument))
        .filter_map(|argument| argument.long.map(|long| format!("--{long}")))
        .collect();
    flags.sort();
    flags.dedup();
    flags
}

/// `--evidence @o1 @o2`, refused by the parser at `@o2`, as
/// `--evidence @o1 --evidence @o2` (bn-h5r7). Each word after the flag's
/// value up to the next option gets the flag. `None` when the refused word
/// does not follow such a flag's value. The caller parses the result
/// again and keeps the first refusal when that parse fails too, as when
/// the last word was the command's own argument.
pub(crate) fn spread_record_values(error: &clap::Error, args: &[String]) -> Option<Vec<String>> {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    if error.kind() != ErrorKind::UnknownArgument {
        return None;
    }
    let Some(ContextValue::String(refused)) = error.get(ContextKind::InvalidArg) else {
        return None;
    };
    let flags = record_list_flags();
    let flag_of = |word: &str| {
        let name = word.split_once('=').map_or(word, |(name, _)| name);
        flags.iter().find(|flag| *flag == name).cloned()
    };
    let is_value = |word: &str| !word.starts_with('-') || word == "-";
    let at = args.iter().position(|word| word == refused)?;
    // Walk back over values to the flag that owns them.
    let mut start = at;
    while start > 0 && is_value(&args[start - 1]) {
        start -= 1;
    }
    let owner = start.checked_sub(1)?;
    let flag = flag_of(&args[owner])?;
    let first_extra = if args[owner].contains('=') {
        owner + 1
    } else {
        owner + 2
    };
    if first_extra > at {
        return None;
    }
    let mut out: Vec<String> = args[..first_extra].to_vec();
    let mut index = first_extra;
    while index < args.len() && is_value(&args[index]) {
        out.push(flag.clone());
        out.push(args[index].clone());
        index += 1;
    }
    out.extend_from_slice(&args[index..]);
    Some(out)
}

/// Add catalog-declared shortcuts to the regular CLI command tree. A parent
/// the derived tree already has (`source`, `case`) gains the shortcut
/// leaves; the others are created here.
pub(crate) fn augment(command: Command) -> Command {
    let catalog = standard_catalog();
    let mut root = command;
    for (parent_name, about) in SHORTCUT_PARENTS {
        let leaves: Vec<Command> = shortcut_specs()
            .iter()
            .filter(|spec| spec.path[0] == *parent_name)
            .map(|spec| shortcut_leaf(spec, catalog))
            .chain(crate::noun_list::leaf(parent_name))
            .collect();
        if root.find_subcommand(parent_name).is_some() {
            root = root.mut_subcommand(*parent_name, |parent| {
                leaves
                    .into_iter()
                    .fold(parent.about(*about), Command::subcommand)
            });
        } else {
            let parent = Command::new(*parent_name)
                .about(*about)
                .subcommand_required(true);
            root = root.subcommand(leaves.into_iter().fold(parent, Command::subcommand));
        }
    }
    // `report list` (bn-2gmb): the written reports, beside the derived
    // `report` subcommands.
    if let Some(list) = crate::noun_list::leaf("report")
        && root.find_subcommand("report").is_some()
    {
        root = root.mut_subcommand("report", |report| report.subcommand(list));
    }
    root
}

/// Values a payload field's schema allows that the operation always refuses,
/// left out of a shortcut's choices: a question is never resolved as open.
/// What a refused choice of a review flag says: the word the caller meant
/// when it is a common synonym, and each choice with its meaning, one line
/// each. Other flags keep the plain list.
fn choice_refusal(operation: &str, path: &str, input: &str, values: &[String]) -> String {
    let plain = format!("expected one of: {}", values.join(", "));
    if operation != "review.submit" {
        return plain;
    }
    let meaning = |value: &str| -> String {
        match (path, value) {
            ("verdict", "supports") => "the subject holds; the review accepts it".to_owned(),
            ("verdict", "objects") => {
                "the subject does not hold as recorded; say why with a caveat or an objection"
                    .to_owned()
            }
            ("verdict", "inconclusive") => "the review could not decide".to_owned(),
            ("context_isolation", word) => investigation_view::vocab::phrase_or_word(
                investigation_view::vocab::Of::Isolation,
                word,
            ),
            _ => String::new(),
        }
    };
    let list = |values: &[String]| {
        values
            .iter()
            .map(|value| format!("\n  {value}: {}", meaning(value)))
            .collect::<String>()
    };
    match path {
        "verdict"
            if matches!(
                input.to_ascii_lowercase().as_str(),
                "approve" | "approved" | "accept" | "accepted" | "agree" | "lgtm" | "yes" | "pass"
            ) =>
        {
            format!(
                "there is no verdict {input:?}; a review that accepts the subject says --verdict supports. The choices:{}",
                list(values)
            )
        }
        "verdict" | "context_isolation" => {
            format!("expected one of:{}", list(values))
        }
        _ => plain,
    }
}

const REFUSED_CHOICES: &[(&str, &str, &str)] = &[("question.resolve", "disposition", "open")];

/// The string choices of a top-level payload field, if it is an enum.
/// Help text without its final period, as clap derive prints doc comments
/// (bn-3dri), so shortcut and derive options read alike.
fn bare(text: &str) -> String {
    text.strip_suffix('.').unwrap_or(text).to_owned()
}

fn top_level_choices(schema: &Value, path: &str) -> Option<Vec<String>> {
    if path.contains('.') {
        return None;
    }
    let property = property_schema(schema, schema, path)?;
    enum_values(schema, dereference(schema, property))
}

// Keep the common evidence workflow legible; the catalog and schema retain
// the complete payload reference. These descriptions change presentation only.
fn observation_help(path: &[&str], id: &str) -> Option<&'static str> {
    match (path, id) {
        (["observation", "add"], "text") => Some("Statement. Also the default exact quote"),
        (["observation", "add"], "source") => {
            Some("One source or artifact. Add another observation for another source")
        }
        (["observation", "add"], "lines") => {
            Some("Exact source lines. Repeat for ordered, non-overlapping ranges")
        }
        (["observation", "add"], "quote") => {
            Some("Exact span within lines. Once, or once per range in order")
        }
        (["observation", "add"], "value") => {
            Some("Measurement number. Requires --unit and one --lines, with no quote")
        }
        (["observation", "add"], "unit") => {
            Some("Measurement unit. Requires --value. Match the criterion unit")
        }
        (["observation", "add"], "caveat") => Some("Limitation of the reading. Repeatable"),
        (["observation", "add"], "validity") => Some(
            "Judgement of the reading. Defaults to valid for an exact quote, otherwise unknown. Unknown or invalid cannot support or contradict",
        ),
        (["observation", "correct"], "observation") => {
            Some("Observation to correct. Its history is kept")
        }
        (["observation", "correct"], "text") => {
            Some("Corrected statement. Defaults to the current statement")
        }
        (["observation", "correct"], "reason") => Some("Why the observation is corrected"),
        (["observation", "correct"], "source") => {
            Some("Different source to quote. Defaults to the current source")
        }
        (["observation", "correct"], "lines") => {
            Some("Exact source lines. Repeat for ordered ranges. Defaults to current passages")
        }
        (["observation", "correct"], "quote") => Some(
            "Exact quote. Defaults to statement with --source, otherwise current quote. With lines, use one span or one per range",
        ),
        (["observation", "correct"], "validity") => Some(
            "Judgement of the reading. Defaults to current validity. Unknown or invalid cannot support or contradict",
        ),
        (["observation", "add" | "correct"], "revises") => {
            Some("Earlier claim this quoted passage revises. Repeatable. Requires --revision-note")
        }
        (["observation", "add" | "correct"], "revision_note") => {
            Some("What the passage changes. One note covers all --revises")
        }
        _ => None,
    }
}

fn shortcut_leaf(
    spec: &ShortcutDescriptor,
    catalog: &investigation_core::catalog::Catalog,
) -> Command {
    let schema = shortcut_schema(spec, catalog);
    let example = match spec.target {
        ShortcutTarget::Operation(name) => catalog
            .get(name)
            .and_then(|descriptor| descriptor.example())
            .cloned(),
        ShortcutTarget::Ingest => None,
    };
    let leaf_name = spec.path.last().expect("shortcut path is nonempty");
    let mut leaf = Command::new(*leaf_name)
        .about(spec.summary)
        .arg(
            Arg::new("command_id")
                .long("command-id")
                .value_name("KEY")
                .help("Stable idempotency key; generated if omitted"),
        )
        .arg(
            Arg::new("print_envelope")
                .long("print-envelope")
                .action(ArgAction::SetTrue)
                .help("Print the exact one-operation request without submitting it"),
        )
        .arg(
            Arg::new("dry_run")
                .long("dry-run")
                .action(ArgAction::SetTrue)
                .conflicts_with("print_envelope")
                .help(crate::dry_run::HELP),
        );
    if spec.path == ["observation", "correct"] {
        leaf = leaf.before_help("Correct an existing observation whose recorded reading is wrong. Its history remains\n\nFor new evidence revising an earlier claim, add a separate observation. Select the lines that support the reason and new reading. The earlier observation stays unchanged:\n  investigation observation add 'New finding' --source SOURCE_ID --lines 2-3 --revises OBS_ID --revision-note 'The source corrected its earlier claim'\n\nPayload reference: investigation schema observation.correct");
    }
    if spec.path == ["observation", "add"] {
        leaf = leaf.before_help("Payload reference: investigation schema observation.add");
    }
    if spec.target == ShortcutTarget::Ingest {
        leaf = leaf.arg(
            Arg::new("allow_duplicate")
                .long("allow-duplicate")
                .action(ArgAction::SetTrue)
                .help(
                    "Add a file whose bytes the case already holds, as another Source; \
                     without it such a file is refused",
                ),
        );
    }
    for argument in spec.arguments {
        assert!(
            argument
                .payload_paths
                .iter()
                .all(|path| has_schema_path(&schema, path)),
            "shortcut {} argument {} maps to absent payload field",
            spec.path.join(" "),
            argument.id
        );
        // Source lines often start with "- " (bullets); a TEXT value may
        // begin with a hyphen. W17.03 runs looped on clap refusing them.
        let mut arg = Arg::new(argument.id)
            .value_name(argument.value_name)
            .help(
                observation_help(spec.path, argument.id)
                    .map(str::to_owned)
                    .unwrap_or_else(|| bare(argument.help)),
            )
            .required(argument.required)
            .allow_hyphen_values(argument.value_name == "TEXT");
        if !argument.multiple && !argument.positional && repeat_is_refused(spec, argument.id) {
            // Clap would say only "cannot be used multiple times"; accept
            // the repeat and refuse it with a repair (bn-306e).
            arg = arg.action(ArgAction::Append);
        }
        if argument.multiple {
            arg = arg.action(ArgAction::Append);
            if argument.positional {
                arg = arg.num_args(1..);
            } else if is_record_list(argument) {
                // `--evidence @o1,@o2` is two records (bn-h5r7); no ID
                // or label holds a comma.
                arg = arg.value_delimiter(',');
            }
        }
        if argument.positional && argument.value_name == "TEXT" {
            // A lone `--name` is a mistyped option, not prose: once `note`
            // needs no `--on`, it would otherwise become the note's text.
            arg = arg.value_parser(ValueParser::new(|input: &str| {
                if input.len() > 2
                    && input.starts_with("--")
                    && !input.contains(char::is_whitespace)
                {
                    Err(format!(
                        "unexpected argument {input}; this command has no such option, and TEXT that looks like an option is refused"
                    ))
                } else {
                    Ok(input.to_owned())
                }
            }));
        }
        if argument.positional {
            arg = arg.index(positional_index(spec, argument.id));
        } else if let Some(long) = argument.long {
            arg = arg.long(long);
        }
        if let ShortcutTarget::Operation(operation) = spec.target
            && let [path] = argument.payload_paths
            && let Some(mut values) = top_level_choices(&schema, path)
        {
            values.retain(|value| !REFUSED_CHOICES.contains(&(operation, path, value.as_str())));
            let description = observation_help(spec.path, argument.id).unwrap_or(argument.help);
            let help = if matches!(spec.path, ["observation", "add" | "correct"]) {
                format!(
                    "{}. Choices: {}",
                    description.trim_end_matches('.'),
                    values.join(", ")
                )
            } else {
                format!("{} Choices: {}", description, values.join(", "))
            };
            arg = arg.help(help);
            arg = arg.value_parser(ValueParser::new(move |input: &str| {
                if values.iter().any(|candidate| candidate == input) {
                    Ok(input.to_owned())
                } else {
                    Err(choice_refusal(operation, path, input, &values))
                }
            }));
        }
        leaf = leaf.arg(arg);
    }
    // Every field's value parser reads the same root schema: share one copy
    // rather than deep-cloning it per field on every process start (bn-2dba).
    let shared_schema = std::sync::Arc::new(schema.clone());
    for field in generated_fields(spec, &schema, example.as_ref()) {
        let field_id: &'static str = Box::leak(generated_id(&field.path).into_boxed_str());
        let long: &'static str = Box::leak(field.flag.clone().into_boxed_str());
        let enum_choices = enum_values(&schema, dereference(&schema, &field.schema));
        let description = if matches!(spec.path, ["observation", "add" | "correct"]) {
            if let Some(choices) = &enum_choices {
                format!("Choices: {}", choices.join(", "))
            } else if is_string_schema(&schema, &field.schema) {
                "Catalog field".to_owned()
            } else if is_string_array_schema(&schema, &field.schema) {
                format!(
                    "{}: a JSON array of strings, for example {STRING_ARRAY_EXAMPLE}",
                    field.path
                )
            } else {
                "Catalog field (structured values use JSON)".to_owned()
            }
        } else if let Some(choices) = &enum_choices {
            format!(
                "Catalog payload field {}. Choices: {}.",
                field.path,
                choices.join(", ")
            )
        } else if is_string_schema(&schema, &field.schema) {
            format!("Catalog payload field {}.", field.path)
        } else if is_string_array_schema(&schema, &field.schema) {
            format!(
                "Catalog payload field {}: a JSON array of strings, for example {STRING_ARRAY_EXAMPLE}.",
                field.path
            )
        } else {
            format!(
                "Catalog payload field {} (structured values use JSON).",
                field.path
            )
        };
        let mut arg = Arg::new(field_id)
            .long(long)
            .value_name("VALUE")
            .help(bare(&description))
            .required(field.required);
        let property = field.schema.clone();
        let root_schema = std::sync::Arc::clone(&shared_schema);
        arg = arg.value_parser(ValueParser::new(move |input: &str| {
            parse_cli_value(input, &property, &root_schema)
        }));
        leaf = leaf.arg(arg);
    }
    leaf
}

#[derive(Clone)]
struct GeneratedField {
    path: String,
    flag: String,
    schema: Value,
    required: bool,
}

fn shortcut_schema(
    spec: &ShortcutDescriptor,
    catalog: &investigation_core::catalog::Catalog,
) -> Value {
    match spec.target {
        ShortcutTarget::Operation(name) => serde_json::to_value(
            catalog
                .get(name)
                .expect("shortcut target exists")
                .payload_schema()
                .expect("payload schema"),
        )
        .expect("operation schema serializes"),
        ShortcutTarget::Ingest => {
            serde_json::to_value(schema_for!(investigation_store::store::ingest::Manifest))
                .expect("manifest schema serializes")
        }
    }
}

fn generated_fields(
    spec: &ShortcutDescriptor,
    schema: &Value,
    example: Option<&Value>,
) -> Vec<GeneratedField> {
    let mapped_paths: std::collections::BTreeSet<_> = spec
        .arguments
        .iter()
        .flat_map(|arg| arg.payload_paths.iter().copied())
        .collect();
    let mapped_roots: std::collections::BTreeSet<_> = mapped_paths
        .iter()
        .filter_map(|path| path.split('.').next())
        .collect();
    let mut fields = Vec::new();
    if spec.target == ShortcutTarget::Ingest {
        fields.extend(fields_at(
            schema,
            "",
            &mapped_roots,
            &[
                "schema_version",
                "command_id",
                "actor",
                "actor_descriptor",
                "session",
                "case_id",
                "new_case",
                "paths",
                "content",
            ],
            example,
        ));
        let mapped_source: std::collections::BTreeSet<_> = mapped_paths
            .iter()
            .filter_map(|path| path.strip_prefix("source."))
            .collect();
        fields.extend(fields_at(schema, "source", &mapped_source, &[], None));
    } else {
        // The command word of `conclusion supersede` and `conclusion retract`
        // fixes the status, and only supersede names a successor (bn-3o68).
        let excluded: &[&str] = if disposition_status(spec.path).is_some() {
            &["role", "status", "successor_ref"]
        } else {
            &["role"]
        };
        fields.extend(fields_at(schema, "", &mapped_roots, excluded, example));
    }
    fields
}

fn fields_at(
    schema: &Value,
    prefix: &str,
    mapped: &std::collections::BTreeSet<&str>,
    excluded: &[&str],
    example: Option<&Value>,
) -> Vec<GeneratedField> {
    let Some(properties) = schema_properties(schema, prefix) else {
        return Vec::new();
    };
    let required: std::collections::BTreeSet<_> = schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    properties
        .iter()
        .filter_map(|(name, property)| {
            if excluded.contains(&name.as_str()) || mapped.contains(name.as_str()) {
                return None;
            }
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}.{name}")
            };
            let example_has_value = example
                .and_then(|value| path.split('.').try_fold(value, |value, key| value.get(key)))
                .is_some();
            Some(GeneratedField {
                flag: name.replace('_', "-"),
                path,
                schema: property.clone(),
                required: required.contains(name.as_str()) && !example_has_value,
            })
        })
        .collect()
}

fn schema_properties<'a>(
    schema: &'a Value,
    path: &str,
) -> Option<&'a serde_json::Map<String, Value>> {
    let current = if path.is_empty() {
        schema
    } else {
        let mut current = schema;
        for segment in path.split('.') {
            current = property_schema(schema, current, segment)?;
        }
        current
    };
    dereference(schema, current)
        .get("properties")
        .and_then(Value::as_object)
}

fn dereference<'a>(root: &'a Value, schema: &'a Value) -> &'a Value {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str)
        && let Some(name) = reference.strip_prefix("#/$defs/")
        && let Some(target) = root.get("$defs").and_then(|defs| defs.get(name))
    {
        return dereference(root, target);
    }
    schema
}

fn property_schema<'a>(root: &'a Value, schema: &'a Value, name: &str) -> Option<&'a Value> {
    if let Some(child) = schema.get("properties").and_then(|props| props.get(name)) {
        return Some(child);
    }
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str)
        && let Some(definition) = reference.strip_prefix("#/$defs/")
        && let Some(target) = root.get("$defs").and_then(|defs| defs.get(definition))
    {
        return property_schema(root, target, name);
    }
    for key in ["oneOf", "anyOf", "allOf"] {
        if let Some(variants) = schema.get(key).and_then(Value::as_array)
            && let Some(child) = variants
                .iter()
                .find_map(|variant| property_schema(root, variant, name))
        {
            return Some(child);
        }
    }
    None
}

fn generated_id(path: &str) -> String {
    format!("generated__{}", path.replace('.', "__"))
}

fn parse_cli_value(input: &str, schema: &Value, root: &Value) -> Result<Value, String> {
    let schema = dereference(root, schema);
    let enum_values = enum_values(root, schema);
    if let Some(values) = enum_values
        && values.iter().any(|value| value == input)
    {
        return Ok(Value::String(input.to_owned()));
    }
    let kind = schema.get("type").and_then(Value::as_str).or_else(|| {
        schema
            .get("type")
            .and_then(Value::as_array)
            .and_then(|types| {
                types
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|kind| *kind != "null")
            })
    });
    if kind == Some("string") {
        return Ok(Value::String(input.to_owned()));
    }
    // A measurement as written, NUMBER UNIT (bn-h5r7): `175 ms`.
    if let Some(measurement) = measurement_words(input, schema, root) {
        return Ok(measurement);
    }
    if is_string_array_schema(root, schema) {
        return serde_json::from_str(input).map_err(|error| {
            format!(
                "value must be a JSON array of strings, for example {STRING_ARRAY_EXAMPLE}: {error}"
            )
        });
    }
    serde_json::from_str(input)
        .map_err(|error| format!("value must be valid JSON for this catalog field: {error}"))
}

/// `NUMBER UNIT` for a field whose schema is a measurement (properties
/// `decimal` and `unit`): `{"decimal":"175","unit":"ms"}`. Anything else,
/// JSON included, is left to the JSON parser.
fn measurement_words(input: &str, schema: &Value, root: &Value) -> Option<Value> {
    let is_measurement = |schema: &Value| {
        let schema = dereference(root, schema);
        schema.get("properties").is_some_and(|properties| {
            properties.get("decimal").is_some() && properties.get("unit").is_some()
        })
    };
    let variants = ["anyOf", "oneOf"]
        .iter()
        .filter_map(|key| schema.get(*key).and_then(Value::as_array))
        .flatten();
    if !is_measurement(schema) && !variants.into_iter().any(is_measurement) {
        return None;
    }
    let input = input.trim();
    let split = input
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || *c == '.' || *c == '-'))
        .map_or(input.len(), |(at, _)| at);
    let (number, unit) = input.split_at(split);
    let unit = unit.trim();
    (!number.is_empty()
        && number.parse::<f64>().is_ok()
        && !unit.is_empty()
        && !unit.starts_with(['{', '"']))
    .then(|| serde_json::json!({"decimal": number, "unit": unit}))
}

/// How help and errors show a value for an array-of-strings field.
const STRING_ARRAY_EXAMPLE: &str = r#"'["first item","second item"]'"#;

fn is_string_array_schema(root: &Value, schema: &Value) -> bool {
    let schema = dereference(root, schema);
    let array = schema.get("type").and_then(Value::as_str) == Some("array")
        || schema
            .get("type")
            .and_then(Value::as_array)
            .is_some_and(|types| {
                types.iter().any(|kind| kind.as_str() == Some("array"))
                    && types
                        .iter()
                        .all(|kind| matches!(kind.as_str(), Some("array" | "null")))
            });
    array
        && schema
            .get("items")
            .is_some_and(|items| is_string_schema(root, items))
}

fn enum_values(root: &Value, schema: &Value) -> Option<Vec<String>> {
    if let Some(values) = schema.get("enum").and_then(Value::as_array).map(|items| {
        items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    }) {
        return Some(values);
    }
    if let Some(value) = schema.get("const").and_then(Value::as_str) {
        return Some(vec![value.to_owned()]);
    }
    for key in ["oneOf", "anyOf", "allOf"] {
        if let Some(items) = schema.get(key).and_then(Value::as_array) {
            // A union of string branches: every branch's values, so
            // `oneOf: [{enum: [other]}, {const: corrected_by_erratum}, ...]`
            // offers them all.
            let values: Vec<String> = items
                .iter()
                .filter_map(|item| enum_values(root, dereference(root, item)))
                .flatten()
                .collect();
            if !values.is_empty() {
                return Some(values);
            }
        }
    }
    None
}

fn is_string_schema(root: &Value, schema: &Value) -> bool {
    let schema = dereference(root, schema);
    schema.get("type").and_then(Value::as_str) == Some("string")
        || schema
            .get("type")
            .and_then(Value::as_array)
            .is_some_and(|types| {
                types.iter().any(|kind| kind.as_str() == Some("string"))
                    && types
                        .iter()
                        .all(|kind| matches!(kind.as_str(), Some("string" | "null")))
            })
}

fn positional_index(spec: &ShortcutDescriptor, arg_id: &str) -> usize {
    spec.arguments
        .iter()
        .take_while(|argument| argument.id != arg_id)
        .filter(|argument| argument.positional)
        .count()
        + 1
}

fn has_schema_path(schema: &Value, path: &str) -> bool {
    path.split('.')
        .all(|part| has_schema_property(schema, part))
}

fn has_schema_property(schema: &Value, property: &str) -> bool {
    if let Some(properties) = schema.get("properties").and_then(Value::as_object)
        && properties.contains_key(property)
    {
        return true;
    }
    match schema {
        Value::Object(map) => map
            .values()
            .any(|value| has_schema_property(value, property)),
        Value::Array(items) => items
            .iter()
            .any(|value| has_schema_property(value, property)),
        _ => false,
    }
}

pub(crate) fn from_matches(matches: &mut ArgMatches) -> Option<ParsedShortcut> {
    let (first, first_matches) = matches.subcommand()?;
    let (path, values_matches) = if let Some((second, second_matches)) = first_matches.subcommand()
    {
        (vec![first.to_owned(), second.to_owned()], second_matches)
    } else {
        (vec![first.to_owned()], first_matches)
    };
    let spec = shortcut_specs().iter().find(|spec| {
        spec.path
            == path
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice()
    })?;
    let catalog = standard_catalog();
    let schema = shortcut_schema(spec, catalog);
    let example = match spec.target {
        ShortcutTarget::Operation(name) => catalog
            .get(name)
            .and_then(|descriptor| descriptor.example())
            .cloned(),
        ShortcutTarget::Ingest => None,
    };
    let mut values = BTreeMap::new();
    let mut lists = BTreeMap::new();
    let mut positions = BTreeMap::new();
    let mut repeated = BTreeMap::new();
    for argument in spec.arguments {
        if argument.multiple {
            if let Some(found) = values_matches.get_many::<String>(argument.id) {
                lists.insert(argument.id.to_owned(), found.cloned().collect());
            }
            if let Some(found) = values_matches.indices_of(argument.id) {
                positions.insert(argument.id.to_owned(), found.collect());
            }
            if argument.id == "lines" {
                split_lines_lists(&mut lists, &mut positions);
            }
        } else if let Some(found) = values_matches.get_many::<String>(argument.id) {
            let found: Vec<String> = found.cloned().collect();
            values.insert(argument.id.to_owned(), found[0].clone());
            if found.len() > 1 {
                repeated.insert(argument.id.to_owned(), found);
            }
        }
    }
    let mut payload_overrides = BTreeMap::new();
    for field in generated_fields(spec, &schema, example.as_ref()) {
        if let Some(value) = values_matches.get_one::<Value>(&generated_id(&field.path)) {
            payload_overrides.insert(field.path, value.clone());
        }
    }
    let command_id = values_matches.get_one::<String>("command_id").cloned();
    let print_envelope = values_matches.get_flag("print_envelope");
    let dry_run = values_matches.get_flag("dry_run");
    let allow_duplicate = values_matches
        .try_get_one::<bool>("allow_duplicate")
        .ok()
        .flatten()
        .copied()
        .unwrap_or(false);
    let global = crate::Global::from_arg_matches_mut(matches).ok()?;
    Some(ParsedShortcut {
        global,
        path,
        values,
        lists,
        positions,
        repeated,
        payload_overrides,
        command_id,
        print_envelope,
        dry_run,
        allow_duplicate,
        source_ref: None,
    })
}

/// The one-value flags whose repeat is accepted by the parser and refused
/// with a repair (bn-306e): the event schema holds one source per
/// observation quote and one reopen trigger per decision.
fn repeat_is_refused(spec: &ShortcutDescriptor, id: &str) -> bool {
    matches!(
        (spec.path.first().copied(), id),
        (Some("observation"), "source") | (Some("decision"), "reopen_trigger")
    )
}

/// Refuse a one-value flag given twice, naming the repair (bn-306e).
pub(crate) fn refuse_repeated(shortcut: &ParsedShortcut) -> Result<(), Failure> {
    if let Some(sources) = shortcut.repeated.get("source") {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "--source was given {} times ({}), but an observation quotes one source: each quote is pinned to its source's digest. Record one observation per source, each with its own --lines and --quote, then cite them together (--support or --evidence on the later records); a batch holds both lines.",
                sources.len(),
                sources.join(", ")
            ),
        )
        .at("--source"));
    }
    if let Some(triggers) = shortcut.repeated.get("reopen_trigger") {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "--reopen-trigger was given {} times, but a decision records one reopen trigger. Join them in one flag: --reopen-trigger {:?}.",
                triggers.len(),
                triggers.join("; ")
            ),
        )
        .at("--reopen-trigger"));
    }
    Ok(())
}

pub(crate) fn run(store: &mut Store, shortcut: ParsedShortcut) -> Result<Output, Failure> {
    refuse_repeated(&shortcut)?;
    let spec = shortcut_specs()
        .iter()
        .find(|spec| {
            spec.path
                == shortcut
                    .path
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .as_slice()
        })
        .expect("parsed shortcut has catalog descriptor");
    let generated = shortcut.command_id.is_none();
    let command_id = shortcut
        .command_id
        .clone()
        .unwrap_or_else(generated_command_id);
    let actor = select_actor(store.workspace(), shortcut.global.actor.as_ref(), None)?;
    // A dry run announces no command ID: nothing is written under it.
    let announce = generated && !shortcut.dry_run;
    crate::dry_run::run(store, shortcut.dry_run, |store| match spec.target {
        ShortcutTarget::Operation(operation) => {
            run_operation(store, operation, &shortcut, &actor, &command_id, announce)
        }
        ShortcutTarget::Ingest => run_ingest(store, spec, &shortcut, &actor, &command_id, announce),
    })
    .map_err(|failure| {
        // The flag the refusal points at holds the ID that matched nothing.
        let selector = failure
            .error
            .path
            .as_deref()
            .map(|path| path.trim_start_matches("--").trim_start_matches('/'))
            .and_then(|key| {
                shortcut
                    .values
                    .get(key)
                    .or_else(|| shortcut.lists.get(key).and_then(|list| list.first()))
            })
            .cloned();
        crate::selection::name_holding_case(store, failure, selector.as_deref())
    })
}

/// [`select_case`] for a write: without `--case`, a refusal names the case
/// that holds the record IDs the command names (bn-3dnp).
fn select_case_naming_ids(store: &mut Store, shortcut: &ParsedShortcut) -> Result<Id, Failure> {
    select_case(store, shortcut.global.case.as_deref()).map_err(|failure| {
        let words = shortcut
            .values
            .values()
            .cloned()
            .chain(shortcut.lists.values().flatten().cloned())
            .flat_map(|value| {
                value
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            });
        crate::selection::name_case_of_ids(store, failure, words)
    })
}

pub(crate) fn generated_command_id() -> String {
    // Made before the commit lock, so the workspace cannot check it.
    SystemIdSource
        .next_unchecked_id(Kind::Transaction)
        .expect("transaction id generation")
        .to_string()
}

/// The `command_id:` line printed before a write whose ID was generated, with
/// the command that reconciles the write if its result is lost (bn-fvt3).
pub(crate) fn announce_generated_id(command_id: &str) -> Result<(), Failure> {
    announce_generated_id_with_style(command_id, false)
}

pub(crate) fn announce_generated_id_with_style(
    command_id: &str,
    concise: bool,
) -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().collect();
    let workspace = args.iter().enumerate().find_map(|(index, arg)| {
        arg.strip_prefix("--workspace=")
            .map(str::to_owned)
            .or_else(|| {
                (arg == "--workspace")
                    .then(|| args.get(index + 1).cloned())
                    .flatten()
            })
    });
    let mut reconcile = vec![investigation_core::PROGRAM_NAME.to_owned()];
    if let Some(workspace) = workspace {
        reconcile.extend(["--workspace".to_owned(), workspace]);
    }
    reconcile.extend(["receipt".to_owned(), command_id.to_owned()]);
    let reconcile = crate::display_argv(&reconcile);
    let os_args: Vec<_> = std::env::args_os().collect();
    let concise = concise && crate::requested_format(&os_args) != crate::Format::Json;
    let notice = if concise {
        format!("command_id recovery (if result lost): {reconcile}")
    } else {
        format!("command_id: {command_id} (if the result is lost: {reconcile})")
    };
    writeln!(std::io::stderr().lock(), "{notice}").map_err(|error| {
        Failure::new(
            ErrorCode::IoFailure,
            format!("Could not announce command ID before write: {error}"),
        )
    })
}

fn run_operation(
    store: &mut Store,
    operation: &str,
    shortcut: &ParsedShortcut,
    actor: &Actor,
    command_id: &str,
    generated: bool,
) -> Result<Output, Failure> {
    let case_id = if operation == "case.create" {
        if shortcut.global.case.is_some() {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "case new creates a standalone case; omit --case.",
            )
            .at("--case"));
        }
        None
    } else {
        Some(select_case_naming_ids(store, shortcut)?)
    };
    let Built {
        payload,
        question,
        preconditions,
        resolve,
        notes,
        before,
        ..
    } = {
        // A retry of a write that also recorded the case question must send
        // the same transaction again, question first, although that question
        // now exists: the records this command ID already created.
        // So must a retry of a revision: it names the revision the record
        // had before the commit, not the one the commit made.
        let earlier = earlier_commit(store, actor, command_id, generated)?;
        build_operation_payload(store, operation, shortcut, &earlier, None)?
    };
    let catalog = standard_catalog();
    let descriptor = catalog.get(operation).expect("target operation exists");
    descriptor.validate_payload(&payload)?;
    let mut operations = Vec::new();
    if let Some(question) = &question {
        operations.push(Operation {
            op: "question.create".to_owned(),
            client_ref: Some(NEW_QUESTION.to_owned()),
            payload: question.clone(),
            extensions: None,
        });
    }
    if let Some(resolve) = resolve {
        operations.push(Operation {
            op: "question.resolve".to_owned(),
            client_ref: None,
            payload: resolve,
            extensions: None,
        });
    }
    for (op, payload) in before {
        operations.push(Operation {
            client_ref: before_client_ref(&op, &payload),
            op,
            payload,
            extensions: None,
        });
    }
    operations.push(Operation {
        op: operation.to_owned(),
        client_ref: None,
        payload: payload.clone(),
        extensions: None,
    });
    let request = RecordCommand {
        schema_version: investigation_core::command::CommandVersion::V1,
        command_id: command_id.to_owned(),
        case_id,
        actor: actor.clone(),
        actor_descriptor: None,
        preconditions,
        operations,
        session: crate::inherited_trust::select_session(&shortcut.global)?,

        human_confirmation: None,
    };
    let envelope = serde_json::to_value(&request).expect("shortcut envelope serializes");
    let bytes = serde_json::to_vec(&envelope).expect("shortcut envelope serializes");
    let _ = RecordCommand::parse(&bytes)?;
    if shortcut.print_envelope {
        return Ok(Output::new(
            envelope.clone(),
            serde_json::to_string_pretty(&envelope).expect("envelope serializes"),
        ));
    }
    if generated {
        announce_generated_id(command_id)?;
    }
    let mut receipt = store
        .record(&bytes)
        .map_err(|failure| validity_repair(store, failure, &envelope, actor))
        .map_err(|failure| with_workspace_repair(store.workspace(), failure))
        .map_err(|failure| {
            crate::question_targeting::explain_option_question(store, &envelope, failure)
        })
        .map_err(|failure| match (operation, case_id) {
            // One refusal lists every step left before the close (bn-1ane).
            ("case.close", Some(case)) => {
                crate::close_refusal::with_finishing(store, case, shortcut, failure)
            }
            _ => failure,
        })
        .map_err(|failure| {
            if operation == "decision.accept" && shortcut.values.contains_key("self") {
                self_refused_by_rule(failure)
            } else {
                failure
            }
        })
        .map_err(|failure| {
            let quote = envelope
                .pointer(&format!(
                    "/operations/{}/payload/basis/text_quote/exact",
                    usize::from(question.is_some())
                ))
                .and_then(Value::as_str);
            let failure = crate::first_use::explain_quote_failure(failure, quote);
            crate::quote_hint::point_at_nearest_passage(store, &envelope, quote, failure)
        })?;
    // The authority explanation is a note, not a warning (bn-2b21).
    let (authority_notes, notes): (Vec<String>, Vec<String>) =
        notes.into_iter().partition(|note| {
            note.starts_with(AUTHORITY_NOTE_PREFIX) || note.starts_with(SELF_NOTE_PREFIX)
        });
    receipt.warnings.extend(notes);
    if operation == "annotation.add" && !shortcut.values.contains_key("on") {
        receipt.warnings.push(format!(
            "--on was omitted, so the note is on the selected case {}.",
            request.case_id.expect("annotation.add selects a case")
        ));
    }
    if let Some(question) = &question {
        receipt.warnings.push(format!(
            "The case had no open question, so this write also recorded one from the case title: {}. Name another with --question.",
            question["wording"]
        ));
    }
    if matches!(operation, "conclusion.create" | "conclusion.amend")
        && let Some(case) = request.case_id
    {
        let mut case_argv = crate::selection::workspace_argv(store.workspace());
        case_argv.extend(["--case".to_owned(), case.to_string()]);
        let state = &store.case(case)?.state;
        let mut warnings = crate::views::account_warnings(state, &receipt);
        warnings.extend(crate::nothing_found::receipt_warnings(
            &case_argv, state, &receipt,
        ));
        warnings.extend(crate::empty_search::receipt_warnings(
            &case_argv, state, &receipt,
        ));
        receipt.warnings.extend(warnings);
    }
    // bn-c6qc: a number of the text that the quoted lines do not hold.
    if operation == "observation.add"
        && let Some(case) = request.case_id
    {
        let warnings =
            crate::quote_numbers::receipt_warnings(&store.case(case)?.state, &receipt, |_| {
                String::new()
            });
        receipt.warnings.extend(warnings);
    }
    // bn-26ba: a review or objection on a closed case's answer names the
    // reopen; a close on an answer only its author self-reviewed says so.
    if matches!(
        operation,
        "review.submit" | "objection.raise" | "case.close"
    ) && let Some(case) = request.case_id
    {
        let mut case_argv = crate::selection::workspace_argv(store.workspace());
        case_argv.extend(["--case".to_owned(), case.to_string()]);
        let state = &store.case(case)?.state;
        let warnings = if operation == "case.close" {
            crate::closed_case::close_notes(state, case, &case_argv)
        } else {
            crate::closed_case::review_notes(state, case, &receipt.created, &case_argv)
        };
        receipt.warnings.extend(warnings);
        // bn-1s0p: the other answers the same reviewer is to review.
        if operation == "review.submit"
            && let Some(note) =
                crate::review_routes::also_review_note(state, case, &receipt.created, &case_argv)
        {
            receipt.warnings.push(note);
        }
    }
    // bn-1td4: a decision or conclusion this write leaves for another actor.
    if matches!(operation, "decision.propose" | "conclusion.request_review")
        && let Some(case) = request.case_id
    {
        let program = crate::selection::workspace_argv(store.workspace());
        crate::review_queue::note_receipt(&program, &store.case(case)?.state, case, &receipt);
    }
    let accepted_line = match (operation, request.case_id) {
        ("decision.accept", Some(case)) if !store.is_dry_run() => accepted_line(
            store,
            case,
            &payload,
            &receipt,
            actor,
            Acceptance::of(&authority_notes),
        )?,
        _ => None,
    };
    let mut output = receipt_output(store.workspace(), receipt);
    // The receipt's own next step is a `show` of what was written. In the
    // first 48-family run (bn-3dri), investigators followed it, or ran a brief,
    // after every write; the text names the cheaper path instead. The JSON
    // receipt keeps its `next`.
    if let Some(at) = output.text.rfind("\nNext: ") {
        output.text.truncate(at);
        output.text.push_str(WRITE_NEXT);
    }
    if let Some(line) = accepted_line {
        let mut lines = format!("\n{line}");
        for note in &authority_notes {
            let message = note_message(note);
            lines.push_str(&format!("\nNote: {message}"));
        }
        let at = ["\nWarning: ", "\nNext: "]
            .iter()
            .filter_map(|marker| output.text.find(marker))
            .min()
            .unwrap_or(output.text.len());
        output.text.insert_str(at, &lines);
        if !authority_notes.is_empty() {
            output.value["notes"] = json!(
                authority_notes
                    .iter()
                    .map(|note| json!({
                        "code": if note.starts_with(SELF_NOTE_PREFIX) {
                            "decision.accepted_by_proposer"
                        } else {
                            "decision.accepted_as_authority"
                        },
                        "message": note_message(note),
                    }))
                    .collect::<Vec<_>>()
            );
        }
        // What is left for the case, as `next` ranks it, instead of the
        // generic next write.
        if let Some(step) = case_request_next(store, &shortcut.global, request.case_id)
            && let Some(at) = output.text.rfind("\nNext: ")
        {
            output.text.truncate(at);
            output.text.push_str(&format!("\nNext: {step}"));
        }
    }
    if matches!(operation, "case.close" | "case.pause")
        && let Some(case) = request.case_id
    {
        if operation == "case.close" {
            crate::handoff::after_close(store, case, &mut output);
        }
        crate::handoff::reading_guide(store, case, &mut output);
    }
    Ok(output)
}

/// A `--self` acceptance refused by a pack policy or guardrail that needs a
/// distinct actor or a human confirmation (ADR 0041): say that `--self`
/// relaxes only the default proposer refusal, name the rule, and say who can
/// accept. The blockers stay in `expected`.
fn self_refused_by_rule(mut failure: Failure) -> Failure {
    let Some(expected) = failure.error.expected.clone() else {
        return failure;
    };
    let mut rules = Vec::new();
    for (key, name_key, required_key) in [
        ("policy_blockers", "policy", "input"),
        ("guardrail_blockers", "guardrail", "requirement"),
    ] {
        for blocker in expected[key].as_array().into_iter().flatten() {
            let required = blocker[required_key].as_str().unwrap_or("?");
            if matches!(required, "distinct_actor" | "human_confirmation") {
                rules.push(format!(
                    "{} ({required}, pack {})",
                    blocker[name_key].as_str().unwrap_or("?"),
                    blocker["pack_id"].as_str().unwrap_or("?"),
                ));
            }
        }
    }
    if rules.is_empty() {
        return failure;
    }
    failure.error.message = format!(
        "--self does not apply here: a rule this workspace or pack chose requires someone other than the proposer to accept: {}. --self relaxes only the default proposer refusal, never a rule a pack or guardrail set. Another actor (or, for human_confirmation, a confirming person other than the writer) accepts it with decision accept DEC. Nothing was written.",
        rules.join("; ")
    );
    failure
}

/// The prefix of the note an authority acceptance writes; the receipt prints
/// the rest as a `Note:`, with the code in the JSON `notes`.
const AUTHORITY_NOTE_PREFIX: &str = "decision.accepted_as_authority:";

/// The prefix of the note a self-acceptance writes (ADR 0041).
const SELF_NOTE_PREFIX: &str = "decision.accepted_by_proposer:";

fn note_message(note: &str) -> &str {
    note.strip_prefix(AUTHORITY_NOTE_PREFIX)
        .or_else(|| note.strip_prefix(SELF_NOTE_PREFIX))
        .unwrap_or(note)
        .trim()
}

/// How a committed `decision accept` was made, for its plain line.
#[derive(Clone, Copy, PartialEq)]
enum Acceptance {
    Review,
    Authority,
    Proposer,
}

impl Acceptance {
    fn of(notes: &[String]) -> Self {
        if notes.iter().any(|note| note.starts_with(SELF_NOTE_PREFIX)) {
            Self::Proposer
        } else if notes.is_empty() {
            Self::Review
        } else {
            Self::Authority
        }
    }
}

/// The plain line a committed `decision accept` prints after the IDs: that
/// the decision is accepted, by whom and on which review (bn-2b21).
fn accepted_line(
    store: &mut Store,
    case: Id,
    payload: &Value,
    receipt: &investigation_core::wire::Receipt,
    actor: &Actor,
    how: Acceptance,
) -> Result<Option<String>, Failure> {
    if receipt.result != investigation_core::wire::CommitResult::Committed {
        return Ok(None);
    }
    let Some(decision) = payload["decision_ref"]["id"]
        .as_str()
        .and_then(|id| id.parse::<Id>().ok())
    else {
        return Ok(None);
    };
    let review = receipt
        .created
        .iter()
        .map(|change| change.id)
        .find(|id| id.kind() == Kind::Review)
        .map(|id| id.to_string())
        .or_else(|| payload["review_ref"]["id"].as_str().map(str::to_owned));
    let replay = store.case(case)?;
    let title = replay
        .state
        .current(decision)
        .map(|record| crate::views::record_title_in(&replay.state, record))
        .unwrap_or_default();
    let title = investigation_core::authored_text::quote(&title);
    let recorded = review.map_or_else(String::new, |review| format!("; {review} records it"));
    Ok(Some(match how {
        Acceptance::Proposer => format!(
            "Accepted {decision} ({title}) by its proposer {actor}, no second actor{recorded}."
        ),
        Acceptance::Authority => {
            format!("Accepted {decision} ({title}) by {actor} as the deciding authority{recorded}.")
        }
        Acceptance::Review => format!("Accepted {decision} ({title}){recorded}."),
    }))
}

/// What `next` would print first for the case, in one line: the step and its
/// first command. `None` when `next` names nothing.
fn case_request_next(
    store: &mut Store,
    global: &crate::Global,
    case: Option<Id>,
) -> Option<String> {
    let mut global = global.clone();
    global.case = Some(case?.to_string());
    let output =
        crate::next::run(store, &global, 1, &crate::snapshot::SnapshotArgs::default()).ok()?;
    let first = output.value["recommendations"].get(0)?;
    let purpose = first["purpose"].as_str()?;
    let argv = first["commands"]
        .get(0)
        .or_else(|| {
            first["inspect_argv"]
                .as_array()
                .map(|_| &first["inspect_argv"])
        })
        .and_then(Value::as_array)?;
    let argv: Vec<String> = argv
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    Some(format!("{purpose} {}", crate::display_argv(&argv)))
}

/// The text receipt's last line after a noun-command write.
const WRITE_NEXT: &str = concat!(
    "\nNext: the next write; several in one call with investigation batch FILE, \
one command per line. To finish: next until the case closes, or say what is left, then ",
    crate::help_teach::finish_path!(),
    "; brief is for a handoff or a review."
);

/// The placeholder reason of the validity repair: the caller states why the
/// reading holds; nothing here can judge that.
const VALIDITY_REASON: &str = "WHY THE READING HOLDS";

/// The placeholder check of a measurement's validity repair.
const MEASUREMENT_CHECK: &str = "HOW YOU CHECKED IT";

/// An Observation of unknown validity cited as support or contradiction
/// (bn-3dri): the gate's remedy names record operations, and agents then
/// looked for a `measurement` command. Name the command that records the
/// judgement, with the cited Observation's ID, as the repair of each such
/// refusal.
pub(crate) fn validity_repair(
    store: &mut Store,
    mut failure: Failure,
    envelope: &Value,
    actor: &Actor,
) -> Failure {
    let case = envelope["case_id"].as_str().map(str::to_owned);
    // The measurements of the case: their validity is judged with
    // `measurement assess` (bn-3xf8); a quote or code reading with
    // `observation correct`.
    let measurements: std::collections::BTreeSet<String> = case
        .as_deref()
        .and_then(|case| case.parse::<Id>().ok())
        .and_then(|case| store.case(case).ok())
        .map(|replay| {
            replay
                .state
                .records_of_kind(Kind::Observation)
                .filter(|record| investigation_core::measurement_ops::is_measurement(&record.body))
                .map(|record| record.header.id.to_string())
                .collect()
        })
        .unwrap_or_default();
    let repair = |detail: &mut investigation_core::wire::ErrorDetail| {
        if detail.code != ErrorCode::GateFailed
            || detail
                .actual
                .as_ref()
                .and_then(|actual| actual.get("effective_validity"))
                .and_then(Value::as_str)
                != Some("unknown")
        {
            return;
        }
        // An assessment's evidence names the refused reference by path; a
        // conclusion's support gate names it in `actual.observation`.
        let named = detail
            .actual
            .as_ref()
            .and_then(|actual| actual.get("observation"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let Some(id) = named
            .or_else(|| {
                detail
                    .path
                    .as_deref()
                    .and_then(|path| envelope.pointer(&format!("{path}/id")))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .filter(|id| id.starts_with("obs-"))
        else {
            return;
        };
        let id = id.as_str();
        if let Some(at) = detail.message.find(" To use it, judge its validity first") {
            detail.message.truncate(at);
        }
        let measurement = measurements.contains(id);
        if measurement {
            detail.message.push_str(&format!(
                " To use it, check the measurement, then record that its reading holds with measurement assess {id} --validity valid --reason '{VALIDITY_REASON}' --check '{MEASUREMENT_CHECK}'."
            ));
        } else {
            detail.message.push_str(&format!(
                " To use it, check the reading, then record that it holds with observation correct {id} --validity valid --reason '{VALIDITY_REASON}'."
            ));
        }
        let mut argv = vec![investigation_core::PROGRAM_NAME.to_owned()];
        if let Some(case) = &case {
            argv.extend(["--case".to_owned(), case.clone()]);
        }
        argv.extend(["--actor".to_owned(), actor.to_string()]);
        if measurement {
            argv.extend(
                [
                    "measurement",
                    "assess",
                    id,
                    "--validity",
                    "valid",
                    "--reason",
                    VALIDITY_REASON,
                    "--check",
                    MEASUREMENT_CHECK,
                ]
                .map(str::to_owned),
            );
        } else {
            argv.extend(
                [
                    "observation",
                    "correct",
                    id,
                    "--validity",
                    "valid",
                    "--reason",
                    VALIDITY_REASON,
                ]
                .map(str::to_owned),
            );
        }
        crate::scope_argv(store.workspace(), &mut argv);
        detail.repair = Some(investigation_core::wire::Repair {
            argv: Some(argv),
            schema: None,
        });
    };
    repair(&mut failure.error);
    for detail in &mut failure.error.additional_errors {
        repair(detail);
    }
    rival_repair(store, envelope, &mut failure.error);
    for detail in &mut failure.error.additional_errors {
        rival_repair(store, envelope, detail);
    }
    threshold_repair(&mut failure.error);
    answers_repair(&mut failure.error);
    retrospective_repair(&mut failure.error);
    open_questions_repair(store, envelope, &mut failure.error);
    for detail in &mut failure.error.additional_errors {
        threshold_repair(detail);
        answers_repair(detail);
        retrospective_repair(detail);
        open_questions_repair(store, envelope, detail);
    }
    failure
}

/// `hypothesis add` on a closed case (bn-3n76): refused. It would open a
/// question the closed case and its report do not answer, so the case is
/// reopened first, with a reason. A batch line after `case reopen` passes.
fn closed_case_refusal(
    store: &Store,
    state: &investigation_core::state::State,
    case: Id,
    batch: Option<&BatchRefs>,
) -> Result<(), Failure> {
    let closed = state
        .current(case)
        .is_some_and(|record| record.body["lifecycle"] == "closed");
    if !closed || batch.is_some_and(|batch| batch.reopened.get()) {
        return Ok(());
    }
    let mut argv = vec![investigation_core::PROGRAM_NAME.to_owned()];
    argv.extend(
        [
            "--case",
            &case.to_string(),
            "case",
            "reopen",
            "--reason",
            "TEXT",
        ]
        .map(str::to_owned),
    );
    crate::scope_argv(store.workspace(), &mut argv);
    let message = format!(
        "{case} is closed; a new hypothesis would open a question that the closed case and its \
         report do not answer. Reopen the case first, saying why: {}",
        crate::display_argv(&argv)
    );
    Err(Failure::new(ErrorCode::GateFailed, message)
        .at("--case")
        .with_argv(argv))
}

/// The client reference of a question a shortcut records first, when the
/// case has none open (bn-3dri): `start` records the case title, not a
/// question, and an agent's first `hypothesis add` must not stop on that.
pub(crate) const NEW_QUESTION: &str = "question";

/// A shortcut's operation payload, an optional question to record first,
/// and the transaction preconditions.
pub(crate) struct Built {
    pub(crate) payload: Value,
    pub(crate) question: Option<Value>,
    pub(crate) preconditions: Vec<investigation_core::command::RevisionRef>,
    /// `case close --answer` (bn-1ane): the `question.resolve` payload the
    /// close's transaction runs first.
    pub(crate) resolve: Option<Value>,
    /// What the command filled in for the caller, for the receipt.
    pub(crate) notes: Vec<String>,
    /// Operations the same transaction runs just before this one: an
    /// objecting review's withdrawal of each new objection it records as a
    /// caveat instead (bn-185e).
    pub(crate) before: Vec<(String, Value)>,
    /// The client references of objections an earlier line of the batch
    /// raises that this review records as caveats instead (bn-185e): the
    /// batch leaves those raises out.
    pub(crate) dropped: Vec<String>,
}

pub(crate) fn build_operation_payload(
    store: &mut Store,
    operation: &str,
    shortcut: &ParsedShortcut,
    earlier: &Earlier,
    batch: Option<&BatchRefs>,
) -> Result<Built, Failure> {
    let mut question = None;
    let mut resolve = None;
    let mut notes = Vec::new();
    let mut before = Vec::new();
    let mut dropped = Vec::new();
    let mut preconditions = Vec::new();
    let catalog = standard_catalog();
    let mut payload = catalog
        .get(operation)
        .and_then(|descriptor| descriptor.example())
        .cloned()
        .unwrap_or_else(|| json!({}));
    if operation == "case.create" {
        payload["title"] = json!(value(shortcut, "title"));
        payload["mode"] = json!(
            shortcut
                .values
                .get("mode")
                .map(String::as_str)
                .unwrap_or("explore")
        );
    } else {
        let case = select_case_naming_ids(store, shortcut)?;
        // The reviewer, and whether this is a dry run: an objecting review
        // asks of the reviewer's new objections (bn-185e).
        let reviewer = match (operation, batch.and_then(|batch| batch.actor.clone())) {
            ("review.submit", Some(actor)) => Some(actor),
            ("review.submit", None) => Some(select_actor(
                store.workspace(),
                shortcut.global.actor.as_ref(),
                None,
            )?),
            ("decision.accept", Some(actor)) => Some(actor),
            ("decision.accept", None) => Some(select_actor(
                store.workspace(),
                shortcut.global.actor.as_ref(),
                None,
            )?),
            _ => None,
        };
        let dry_run = store.is_dry_run();
        // The program, workspace and case, for commands a note names.
        let mut case_argv = crate::selection::workspace_argv(store.workspace());
        case_argv.extend(["--case".to_owned(), case.to_string()]);
        let replay = store.case(case)?;
        let state = &replay.state;
        // A single command names a committed batch item as `@LABEL` too.
        let own;
        let batch = match batch {
            Some(batch) => Some(batch),
            None => {
                own = BatchRefs {
                    committed: case_labels(&replay),
                    ..BatchRefs::default()
                };
                Some(&own)
            }
        };
        let at = Refs {
            state,
            shortcut,
            case,
            earlier,
            new_question: std::cell::RefCell::new(None),
            operation,
            batch,
        };
        if operation == "hypothesis.create" {
            closed_case_refusal(store, state, case, batch)?;
        }
        if operation == "case.close" && shortcut.values.contains_key("answer") {
            resolve = Some(close_answer(&at)?);
        }
        if matches!(operation, "case.close" | "case.pause" | "case.reopen") {
            preconditions.push(
                serde_json::from_value(at.current(case)).expect("a current ref is a RevisionRef"),
            );
        }
        payload = match operation {
            "observation.add" => {
                let source = value(shortcut, "source");
                let passages = observation_passages(
                    store,
                    &replay,
                    shortcut,
                    source,
                    value(shortcut, "text"),
                )?;
                let reading = measured_reading(shortcut)?;
                let mut basis = source_basis(state, source, &passages)?;
                if let Some(number) = shortcut.values.get("value").filter(|_| reading.is_some()) {
                    // A measurement quotes no text: the core takes the
                    // selector alone (the lines), so its quote and further
                    // passages are dropped (bn-16w0).
                    if shortcut
                        .lists
                        .get("lines")
                        .is_some_and(|lines| lines.len() > 1)
                        || shortcut.lists.contains_key("quote")
                    {
                        return Err(Failure::new(
                            ErrorCode::InvalidInput,
                            "A measurement cites one range of its source and quotes no text: give --lines N or --lines N-M once, and no --quote. For a second reading, record a second observation.",
                        )
                        .at("--lines"));
                    }
                    basis["text_quote"] = Value::Null;
                    if let Some(object) = basis.as_object_mut() {
                        object.remove("more_quotes");
                    }
                    if shortcut.lists.contains_key("lines")
                        && let Some(read) = passages.first()
                        && !read.quote.contains(number.trim())
                    {
                        notes.push(format!(
                            "The cited lines do not contain {}. Check --lines names the line that states the number.",
                            number.trim()
                        ));
                    }
                }
                let mut body = json!({
                    "value": reading.clone().unwrap_or_else(
                        || json!({"kind":"text","statement":value(shortcut,"text")})),
                    "basis": basis,
                    "extraction_method":"direct_read",
                    "validity": shortcut.values.get("validity").map_or("unknown", String::as_str),
                    "quality":[],"limitations": at.texts("caveat"),
                    "evidence_kind":"observational","variables_changed":[],"observed_at":null,"run_ref":null
                });
                // No --validity, and the reading quotes its source by
                // --lines or --quote: valid by default once the core
                // verifies the quote (bn-h5r7, ADR 0027). The statement
                // quoted as itself gets no default.
                if !shortcut.values.contains_key("validity")
                    && reading.is_none()
                    && (shortcut.lists.contains_key("lines")
                        || shortcut.lists.contains_key("quote"))
                {
                    body["validity_default"] = json!("quoted");
                }
                // The core's quoted default needs a verified text quote, and
                // a measurement has none, so its validity is the author's
                // judgement or a measurement assessment (bn-16w0).
                if reading.is_some() && body["validity"] != "valid" {
                    notes.push(
                        "This measurement is not judged valid, so a comparison that cites it stays unverified and decision.accept refuses the hard criterion it measures. If the cited line holds, record it with --validity valid (your judgement), or judge it afterwards with measurement assess OBS --validity valid --reason WHY --check HOW."
                            .to_owned(),
                    );
                }
                set_revises(&at, shortcut, &mut body)?;
                body
            }
            "observation.correct" => {
                let target = at.one("observation", Some(Kind::Observation))?;
                let current = &state
                    .current(
                        target["id"]
                            .as_str()
                            .and_then(|id| id.parse().ok())
                            .expect("resolved"),
                    )
                    .expect("resolved current observation")
                    .body;
                let mut body = json!({
                    "observation_ref": target,
                    "revision_reason": value(shortcut, "reason"),
                    "value": {"kind":"text","statement":value(shortcut,"text")},
                    "basis": current.get("basis").cloned().unwrap_or(Value::Null),
                    "extraction_method":"direct_read","validity":"unknown","quality":[],"limitations":[],
                    "evidence_kind":"observational","variables_changed":[],"observed_at":null,"run_ref":null
                });
                // TEXT is optional (bn-3dri): `observation correct OBS
                // --validity valid --reason WHY` records a judgement of the
                // current reading and keeps its statement.
                let statement = shortcut.values.get("text").cloned().or_else(|| {
                    current
                        .pointer("/value/statement")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                });
                if let Some(statement) = &statement {
                    body["value"]["statement"] = json!(statement);
                } else if let Some(kept) = current.get("value") {
                    body["value"] = kept.clone();
                }
                for key in [
                    "extraction_method",
                    "validity",
                    "validity_default",
                    "quality",
                    "limitations",
                    "evidence_kind",
                    "variables_changed",
                    "observed_at",
                    "run_ref",
                ] {
                    if let Some(kept) = current.get(key) {
                        body[key] = kept.clone();
                    }
                }
                // A stated validity is the author's judgement, not a default.
                if let Some(validity) = shortcut.values.get("validity") {
                    body["validity"] = json!(validity);
                    if let Some(object) = body.as_object_mut() {
                        object.remove("validity_default");
                    }
                }
                // The basis is rebuilt as a request: the stored basis carries
                // resolved fields the request schema refuses. Same source and
                // quote unless --source or --quote names others; a new source
                // without a quote quotes the statement.
                let current_source = current
                    .pointer("/basis/artifact_ref/id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let current_quote = current
                    .pointer("/basis/text_quote/exact")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                // Further passages the current revision quotes (ADR 0034).
                let current_more = current
                    .pointer("/basis/more_quotes")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                let source = shortcut.values.get("source").cloned().or(current_source);
                if let Some(source) = source {
                    if shortcut.lists.contains_key("lines") {
                        let passages = observation_passages(
                            store,
                            &replay,
                            shortcut,
                            &source,
                            statement.as_deref().unwrap_or_default(),
                        )?;
                        body["basis"] = source_basis(state, &source, &passages)?;
                    } else if current_more > 0 {
                        // Never drop a passage silently: a new source or
                        // quote names every passage it keeps by --lines.
                        if shortcut.values.contains_key("source")
                            || shortcut.lists.contains_key("quote")
                        {
                            return Err(Failure::new(
                                ErrorCode::InvalidInput,
                                format!(
                                    "This observation quotes {} passages of its source. Give --lines for each passage the corrected observation quotes (repeat --lines, in order), with --quote within one of them when a quote is a span inside its lines.",
                                    current_more + 1
                                ),
                            )
                            .at("--lines"));
                        }
                        body["basis"] = kept_basis(state, &current["basis"])?;
                    } else {
                        let quote = shortcut
                            .lists
                            .get("quote")
                            .and_then(|quotes| quotes.first())
                            .cloned()
                            .or_else(|| {
                                if shortcut.values.contains_key("source") {
                                    statement.clone()
                                } else {
                                    current_quote.clone().or_else(|| statement.clone())
                                }
                            })
                            .unwrap_or_default();
                        if shortcut
                            .lists
                            .get("quote")
                            .is_some_and(|quotes| quotes.len() > 1)
                        {
                            return Err(several_quotes_need_lines());
                        }
                        body["basis"] =
                            source_basis(state, &source, &[Passage { quote, lines: None }])?;
                    }
                }
                set_revises(&at, shortcut, &mut body)?;
                body
            }
            "measurement.assess" => {
                // The same payload a `measurement.assess` envelope carries.
                // --check is an assessor-justified equivalent; --evidence
                // names the records it rests on.
                let mut payload = json!({
                    "observation_ref": at.one("observation", Some(Kind::Observation))?,
                    "channel": shortcut.values.get("channel"),
                    "validity": value(shortcut, "validity"),
                    "rationale": value(shortcut, "reason"),
                    "limits": at.texts("caveat"),
                    "verification": [],
                });
                match shortcut.values.get("check") {
                    Some(check) => {
                        payload["verification"] = json!([{
                            "kind": "equivalent",
                            "justification": check,
                            "evidence_refs": at.many("evidence", None)?,
                        }]);
                    }
                    None if shortcut.lists.contains_key("evidence") => {
                        return Err(Failure::new(
                            ErrorCode::InvalidInput,
                            "--evidence names the records a check rests on; it needs --check TEXT saying how you checked the reading.",
                        )
                        .at("--check"));
                    }
                    None => {}
                }
                payload
            }
            "observation.retract" => json!({
                "observation_ref": at.one("observation", Some(Kind::Observation))?,
                "revision_reason": value(shortcut, "reason"),
            }),
            "annotation.add" => {
                // Without --on the note is on the selected case (W17.08): agents
                // reached for a case-level note and were refused.
                payload["subject_refs"] = match shortcut.values.get("on") {
                    // An item of the batch this line is in (bn-2kek).
                    Some(on) if on.starts_with('@') => json!([at.resolve(on, None, "--on")?]),
                    on => {
                        let subject_id = match on {
                            None => case,
                            Some(on) => resolve_kind_prefix(on, state, Kind::Case, "/on")
                                .or_else(|_| resolve_any_subject(on, state))?,
                        };
                        json!([at.current(subject_id)])
                    }
                };
                payload["content"] = json!({"kind":"text","text":value(shortcut,"text")});
                payload["role"] = json!("note");
                payload
            }
            "hypothesis.create" => json!({
                "statement": value(shortcut, "statement"),
                "question_ref": at.question()?,
                "possible_falsifiers": at.texts("falsifier"),
                "rival_refs": at.many("rival", Some(Kind::Hypothesis))?,
                "assumption_refs": at.many("assumption", None)?,
                "applicability": with_caveats(shortcut.values.get("applicability").cloned(), &at.texts("caveat")),
            }),
            "hypothesis.amend" => {
                let target = at.one("hypothesis", Some(Kind::Hypothesis))?;
                let current = at.body(&target);
                let mut replacement = json!({});
                for key in [
                    "applicability",
                    "assumption_refs",
                    "possible_falsifiers",
                    "question_ref",
                    "rival_refs",
                    "statement",
                ] {
                    replacement[key] = current.get(key).cloned().unwrap_or(Value::Null);
                }
                if let Some(statement) = shortcut.values.get("statement") {
                    replacement["statement"] = json!(statement);
                }
                if let Some(applicability) = shortcut.values.get("applicability") {
                    replacement["applicability"] = json!(applicability);
                }
                if shortcut.lists.contains_key("caveat") {
                    let base = replacement["applicability"].as_str().map(str::to_owned);
                    replacement["applicability"] = json!(with_caveats(base, &at.texts("caveat")));
                }
                if shortcut.lists.contains_key("falsifier") {
                    replacement["possible_falsifiers"] = json!(at.texts("falsifier"));
                }
                if shortcut.lists.contains_key("rival") {
                    replacement["rival_refs"] = json!(at.many("rival", Some(Kind::Hypothesis))?);
                }
                json!({"hypothesis_ref": target, "rationale": value(shortcut, "reason"), "replacement": replacement})
            }
            "hypothesis.disposition" => {
                let hypothesis = at.one("hypothesis", Some(Kind::Hypothesis))?;
                let mut evidence = at.many("evidence", None)?;
                // Ruled out with no --evidence: cite the assessments that
                // contradict it and what they cite, and say so (bn-1ane). The
                // assessments are cited too, so retracting one makes the
                // rejection needs_review (bn-2bwy).
                if evidence.is_empty()
                    && value(shortcut, "lifecycle") == "rejected_within_scope"
                    && let Some(id) = hypothesis["id"]
                        .as_str()
                        .and_then(|id| id.parse::<Id>().ok())
                {
                    let (assessments, cited) =
                        investigation_core::finishing::contradicting_evidence(state, id);
                    if !cited.is_empty() {
                        let ids = |refs: &[investigation_core::command::RevisionRef]| {
                            refs.iter()
                                .map(|reference| reference.id.to_string())
                                .collect::<Vec<_>>()
                                .join(", ")
                        };
                        notes.push(format!(
                            "--evidence was omitted, so the disposal cites the assessments \
                             that contradict {id} ({}) and their evidence: {}.",
                            ids(&assessments),
                            ids(&cited)
                        ));
                        evidence = assessments
                            .iter()
                            .chain(&cited)
                            .map(|reference| json!(reference))
                            .collect();
                    }
                }
                json!({
                    "hypothesis_ref": hypothesis,
                    "lifecycle": value(shortcut, "lifecycle"),
                    "rationale": value(shortcut, "reason"),
                    "evidence_refs": evidence,
                })
            }
            "option.create" => json!({
                "description": value(shortcut, "description"),
                "question_ref": at.question()?,
                "tradeoff_notes": at.texts("tradeoff"),
                "dependencies": at.texts("dependency"),
                "feasibility": shortcut.values.get("feasibility"),
                "context": shortcut.values.get("context"),
            }),
            "option.amend" => {
                let target = at.one("option", Some(Kind::Option))?;
                let current = at.body(&target);
                let keep = |key: &str| current.get(key).cloned().unwrap_or_else(|| json!([]));
                json!({
                    "option_ref": target,
                    "reason": value(shortcut, "reason"),
                    "description": shortcut.values.get("description").map_or_else(|| keep("description"), |text| json!(text)),
                    "tradeoff_notes": if shortcut.lists.contains_key("tradeoff") { json!(at.texts("tradeoff")) } else { keep("tradeoff_notes") },
                    "dependencies": if shortcut.lists.contains_key("dependency") { json!(at.texts("dependency")) } else { keep("dependencies") },
                })
            }
            "option.disposition" => json!({
                "option_ref": at.one("option", Some(Kind::Option))?,
                "lifecycle": value(shortcut, "lifecycle"),
                "reason": value(shortcut, "reason"),
                "criterion_ref": at.optional("criterion", Some(Kind::Criterion))?,
            }),
            "criterion.create" => json!({
                "name": value(shortcut, "name"),
                "kind": value(shortcut, "kind"),
                // A pass/fail criterion needs no direction or scale
                // (bn-h5r7): unordered, measured by its name.
                "preferred_direction": shortcut.values.get("direction").map_or("unordered", String::as_str),
                "scale": {"description": shortcut.values.get("scale").map_or_else(|| value(shortcut, "name"), String::as_str), "unit": shortcut.values.get("unit"), "anchors": []},
                "scope": {"kind": "all_options", "question_ref": at.question()?},
                "threshold": criterion_threshold(shortcut)?,
                "overlaps": [],
            }),
            "comparison.add" => {
                let measured = measured_comparison(&at, &mut notes)?;
                let mut payload = json!({
                "option_ref": at.one("option", Some(Kind::Option))?,
                "criterion_ref": at.one("criterion", Some(Kind::Criterion))?,
                "outcome": measured.as_ref().map_or_else(|| value(shortcut, "outcome").to_owned(), |m| m.outcome.clone()),
                "rationale": value(shortcut, "reason"),
                "evidence_refs": at.many("evidence", None)?,
                "assumption_refs": [],
                // Without --basis the reason is the qualitative basis, or the
                // reason nothing is known for outcome unknown.
                // A measured --value is the basis itself (bn-h5r7).
                "basis": if shortcut.values.contains_key("value")
                    || shortcut.payload_overrides.contains_key("value")
                    || measured.is_some()
                {
                    Value::Null
                } else if value(shortcut, "outcome") == "unknown" {
                    json!({"kind": "unknown", "reason": value(shortcut, "reason")})
                } else {
                    json!({"kind": "qualitative", "statement": value(shortcut, "reason")})
                },
                "method": shortcut.values.get("method").map_or("inspection", String::as_str),
                "uncertainty": shortcut.values.get("uncertainty").map_or("not stated", String::as_str),
                });
                if let Some(measured) = measured {
                    payload["value"] = json!({"decimal": measured.decimal, "unit": measured.unit});
                    let cited = payload["evidence_refs"]
                        .as_array_mut()
                        .expect("evidence is a list");
                    if !cited.contains(&measured.observation) {
                        cited.insert(0, measured.observation);
                    }
                }
                payload
            }
            "assessment.add" => {
                let mut payload = json!({
                    "subject_ref": at.one("subject", None)?,
                    "relation": value(shortcut, "relation"),
                    "evidence_refs": at.many("evidence", None)?,
                    "rationale": with_caveats(Some(value(shortcut, "reason").to_owned()), &at.texts("caveat")
                        .iter().map(|caveat| format!("Caveat: {caveat}")).collect::<Vec<_>>()),
                    "rival_expectations": at.texts("rival_expectation")
                        .iter()
                        .map(|text| rival_expectation(&at, text))
                        .collect::<Result<Vec<_>, _>>()?,
                });
                if let Some(absence) = absence_block(&at, shortcut, &payload["evidence_refs"])? {
                    payload["absence"] = absence;
                }
                payload
            }
            "assessment.supersede" => {
                let assessment = at.one("assessment", Some(Kind::Assessment))?;
                json!({
                    "assessment_ref": assessment,
                    "replacement": {
                        "subject_ref": superseded_subject(state, &assessment)?,
                        "relation": value(shortcut, "relation"),
                        "evidence_refs": at.many("evidence", None)?,
                        "rationale": with_caveats(Some(value(shortcut, "reason").to_owned()), &at.texts("caveat")
                            .iter().map(|caveat| format!("Caveat: {caveat}")).collect::<Vec<_>>()),
                        "rival_expectations": at.texts("rival_expectation")
                            .iter()
                            .map(|text| rival_expectation(&at, text))
                            .collect::<Result<Vec<_>, _>>()?,
                    },
                    "rationale": shortcut.values.get("why").map_or(
                        "The evidence or subject it weighed changed; the judgment is restated.",
                        String::as_str,
                    ),
                })
            }
            "assessment.retract" => json!({
                "assessment_ref": at.one("assessment", Some(Kind::Assessment))?,
                "rationale": value(shortcut, "reason"),
            }),
            "conclusion.create" => {
                let mut payload = json!({
                    "statement": value(shortcut, "statement"),
                    "support_refs": at.many("support", None)?,
                    "scope": value(shortcut, "scope"),
                    "significance": value(shortcut, "significance"),
                    "caveats": caveats(shortcut),
                    "contradiction_refs": at.many("contradiction", None)?,
                });
                // ADR 0029: each relation only when given, as the stored
                // body keeps it, so a request without one is unchanged.
                for (flag, key) in [
                    ("confirms", "confirmed_refs"),
                    ("rules_out", "ruled_out_refs"),
                ] {
                    if shortcut.lists.contains_key(flag) {
                        payload[key] = json!(at.many(flag, Some(Kind::Hypothesis))?);
                    }
                }
                if shortcut.lists.contains_key("would_change") {
                    payload["would_change"] = json!(at.texts("would_change"));
                }
                if let Some(kept) = kept_open(&at, shortcut)? {
                    payload["kept_open"] = json!(kept);
                }
                if let Some(form) = shortcut.values.get("claim_form") {
                    payload["claim_form"] = json!(form);
                }
                payload
            }
            "conclusion.amend" => {
                let target = at.one("conclusion", Some(Kind::Conclusion))?;
                let current = at.body(&target);
                let mut replacement = json!({});
                for key in [
                    "causal_factors",
                    "causal_test",
                    "caveats",
                    "claim_form",
                    "confidence",
                    "confirmed_refs",
                    "contradiction_refs",
                    "likelihood",
                    "ruled_out_refs",
                    "scope",
                    "significance",
                    "statement",
                    "support_refs",
                    "would_change",
                    "kept_open",
                ] {
                    if let Some(field) = current.get(key) {
                        replacement[key] = field.clone();
                    }
                }
                for key in ["statement", "scope", "significance"] {
                    if let Some(given) = shortcut.values.get(key) {
                        replacement[key] = json!(given);
                    }
                }
                match shortcut.values.get("claim_form").map(String::as_str) {
                    None => {}
                    Some("none") => {
                        if let Some(object) = replacement.as_object_mut() {
                            object.remove("claim_form");
                        }
                    }
                    Some(form @ ("absence" | "equivalence")) => {
                        replacement["claim_form"] = json!(form);
                    }
                    Some(_) => {
                        return Err(Failure::new(
                            ErrorCode::InvalidInput,
                            "--claim-form is absence, equivalence or none.",
                        )
                        .at("--claim-form"));
                    }
                }
                if shortcut.lists.contains_key("support") {
                    replacement["support_refs"] = json!(at.many("support", None)?);
                }
                // bn-rhu0: --add-support and --remove-support change the
                // stored list one ID at a time; --support restates it.
                if shortcut.lists.contains_key("add_support")
                    || shortcut.lists.contains_key("remove_support")
                {
                    if shortcut.lists.contains_key("support") {
                        return Err(Failure::new(
                            ErrorCode::InvalidInput,
                            "--support replaces the whole support list; --add-support and --remove-support change it one ID at a time. Use one or the other.",
                        )
                        .at("--support"));
                    }
                    let id_of = |reference: &Value| reference["id"].clone();
                    let mut support: Vec<Value> = replacement["support_refs"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    let removed = at.many("remove_support", None)?;
                    let added = at.many("add_support", None)?;
                    for gone in &removed {
                        if added.iter().any(|new| id_of(new) == id_of(gone)) {
                            return Err(Failure::new(
                                ErrorCode::InvalidInput,
                                format!(
                                    "{} is in both --add-support and --remove-support. Give it to one.",
                                    id_of(gone).as_str().unwrap_or_default()
                                ),
                            )
                            .at("--remove-support"));
                        }
                        let before = support.len();
                        support.retain(|kept| id_of(kept) != id_of(gone));
                        if support.len() == before {
                            return Err(Failure::new(
                                ErrorCode::InvalidInput,
                                format!(
                                    "{} is not in the support list of {}, so --remove-support cannot remove it. Its support: {}.",
                                    id_of(gone).as_str().unwrap_or_default(),
                                    target["id"].as_str().unwrap_or_default(),
                                    support
                                        .iter()
                                        .filter_map(|kept| kept["id"].as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                ),
                            )
                            .at("--remove-support"));
                        }
                    }
                    // An ID already there is cited at its current revision
                    // (a re-pin), not repeated.
                    for new in added {
                        match support.iter().position(|kept| id_of(kept) == id_of(&new)) {
                            Some(place) => support[place] = new,
                            None => support.push(new),
                        }
                    }
                    replacement["support_refs"] = Value::Array(support);
                }
                if shortcut.lists.contains_key("contradiction") {
                    replacement["contradiction_refs"] = json!(at.many("contradiction", None)?);
                }
                // ADR 0029: each given list replaces the stored one; a list
                // not given is kept as it stands.
                if shortcut.lists.contains_key("confirms") {
                    replacement["confirmed_refs"] =
                        json!(at.many("confirms", Some(Kind::Hypothesis))?);
                }
                if shortcut.lists.contains_key("rules_out") {
                    replacement["ruled_out_refs"] =
                        json!(at.many("rules_out", Some(Kind::Hypothesis))?);
                }
                if shortcut.lists.contains_key("would_change") {
                    replacement["would_change"] = json!(at.texts("would_change"));
                }
                // Rivals kept open (bn-39v3). Each entry carries its own
                // reason, so --keeps-open adds to the list, replacing the
                // entry for the same rival, and a rival now confirmed or
                // ruled out leaves it: the command never restates reasons.
                let named = |key: &str| -> Vec<Value> {
                    replacement[key]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|reference| reference["id"].clone())
                        .collect()
                };
                let elsewhere: Vec<Value> =
                    [named("confirmed_refs"), named("ruled_out_refs")].concat();
                let given = kept_open(&at, shortcut)?.unwrap_or_default();
                let mut kept: Vec<Value> = replacement["kept_open"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                kept.retain(|entry| {
                    let id = &entry["hypothesis_ref"]["id"];
                    !elsewhere.contains(id)
                        && !given
                            .iter()
                            .any(|new| new["hypothesis_ref"]["id"] == *id && !id.is_null())
                });
                kept.extend(given);
                if kept.is_empty() {
                    if let Some(object) = replacement.as_object_mut() {
                        object.remove("kept_open");
                    }
                } else {
                    replacement["kept_open"] = Value::Array(kept);
                }
                if shortcut.lists.contains_key("caveat")
                    || shortcut.values.contains_key("limitations")
                {
                    replacement["caveats"] = json!(caveats(shortcut));
                }
                // `--add-caveat` adds to the caveats as they now stand
                // (bn-rh35); a caveat already there is not repeated.
                if let Some(added) = shortcut.lists.get("add_caveat") {
                    let mut all: Vec<Value> = replacement["caveats"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    for caveat in added.iter().filter(|caveat| !caveat.trim().is_empty()) {
                        if !all.iter().any(|kept| kept == caveat) {
                            all.push(json!(caveat));
                        }
                    }
                    replacement["caveats"] = Value::Array(all);
                }
                // bn-rhu0: the receipt names what each list gained and lost.
                let changes = list_changes(&current, &replacement);
                if !changes.is_empty() {
                    notes.push(format!(
                        "conclusion.lists_changed: this amend changed {}: {}.",
                        target["id"].as_str().unwrap_or_default(),
                        changes.join("; ")
                    ));
                }
                json!({"conclusion_ref": target, "reason": value(shortcut, "reason"), "replacement": replacement})
            }
            "comparison.revise" => {
                let target = at.one("comparison", Some(Kind::Comparison))?;
                let current = at.body(&target);
                let mut replacement = json!({});
                for key in [
                    "outcome",
                    "method",
                    "value",
                    "basis",
                    "evidence_refs",
                    "assumption_refs",
                    "limitations",
                    "uncertainty",
                    "rationale",
                    "absence",
                ] {
                    if let Some(field) = current.get(key).filter(|field| !field.is_null()) {
                        replacement[key] = field.clone();
                    }
                }
                for key in ["option_ref", "criterion_ref"] {
                    // The same option and criterion, at their current revisions.
                    let id = current[key]["id"]
                        .as_str()
                        .and_then(|id| id.parse::<Id>().ok());
                    replacement[key] = id.map_or(Value::Null, |id| at.current(id));
                }
                for (flag, key) in [
                    ("outcome", "outcome"),
                    ("rationale", "rationale"),
                    ("method", "method"),
                    ("uncertainty", "uncertainty"),
                ] {
                    if let Some(given) = shortcut.values.get(flag) {
                        replacement[key] = json!(given);
                    }
                }
                if shortcut.lists.contains_key("evidence") {
                    replacement["evidence_refs"] = json!(at.many("evidence", None)?);
                }
                // A basis in words follows the new outcome and rationale, as
                // option compare writes it; a measured basis is kept.
                let worded = matches!(
                    replacement["basis"]["kind"].as_str(),
                    None | Some("qualitative" | "unknown")
                );
                if worded
                    && (shortcut.values.contains_key("outcome")
                        || shortcut.values.contains_key("rationale"))
                {
                    let rationale = replacement["rationale"].clone();
                    replacement["basis"] = if replacement["outcome"] == "unknown" {
                        json!({"kind": "unknown", "reason": rationale})
                    } else {
                        json!({"kind": "qualitative", "statement": rationale})
                    };
                }
                json!({"comparison_ref": target, "reason": value(shortcut, "reason"), "replacement": replacement})
            }
            "conclusion.request_review" => json!({
                "conclusion_ref": at.one("conclusion", Some(Kind::Conclusion))?,
            }),
            "conclusion.validate" => json!({
                "conclusion_ref": at.one("conclusion", Some(Kind::Conclusion))?,
                "review_ref": at.one("review", Some(Kind::Review))?,
            }),
            // `conclusion supersede` and `conclusion retract` (bn-3o68): the
            // command word fixes the status.
            "conclusion.disposition" => {
                let status = disposition_status(&shortcut.path)
                    .expect("a conclusion.disposition command names its status");
                let mut payload = json!({
                    "conclusion_ref": at.one("conclusion", Some(Kind::Conclusion))?,
                    "status": status,
                    "reason": value(shortcut, "reason"),
                    "evidence_refs": at.many("evidence", None)?,
                });
                if status == "superseded" {
                    payload["successor_ref"] = at.one("by", Some(Kind::Conclusion))?;
                }
                payload
            }
            "decision.propose" => {
                let mut chosen = at.optional("option", Some(Kind::Option))?;
                let choice_kind = match (&chosen, shortcut.values.get("defer")) {
                    (Some(_), None) => "select",
                    (None, Some(_)) => "defer",
                    _ => {
                        return Err(Failure::new(
                            ErrorCode::InvalidInput,
                            "Name the chosen option (OPT_ID) or pass --defer REASON, not both and not neither.",
                        )
                        .at("OPT_ID"));
                    }
                };
                let question = at.question()?;
                let mut alternatives = at.many("alternative", Some(Kind::Option))?;
                if let Some(option) = chosen
                    .clone()
                    .filter(|option| !alternatives.contains(option))
                {
                    alternatives.insert(0, option);
                }
                // ADR 0038: a proposed choice is made eligible in this
                // transaction, so the proposal pins the revision that
                // disposition writes and a review reads the eligible set.
                if let Some(option) = chosen.clone() {
                    let reason = shortcut
                        .values
                        .get("eligible_because")
                        .cloned()
                        .unwrap_or_else(|| {
                            "Chosen by a decision proposal of this question.".to_owned()
                        });
                    // An option an earlier line of this batch adds has no
                    // revision to dispose in the same transaction.
                    let made = if let Some(id) =
                        option["id"].as_str().and_then(|id| id.parse::<Id>().ok())
                        && let Some(record) = state.current(id)
                        && (record.body["lifecycle"] == json!("proposed")
                            || at.earlier.updated.contains_key(&id))
                        && at
                            .batch
                            .is_none_or(|batch| !batch.revised.borrow().contains_key(&id))
                    {
                        let revision = option["revision"].as_u64().unwrap_or(1);
                        Some((id.to_string(), json!({"id": id, "revision": revision + 1})))
                    } else {
                        None
                    };
                    // An option an earlier line of this batch adds (bn-3sjq)
                    // is created eligible by the batch, at its own line.
                    if made.is_none()
                        && let Some(client_ref) = option["client_ref"].as_str()
                        && let Some(batch) = at.batch
                    {
                        batch
                            .eligible
                            .borrow_mut()
                            .insert(client_ref.to_owned(), reason.clone());
                        notes.push(format!(
                            "decision.option_made_eligible: {} was proposed; this write also made it eligible (reason: {reason}). Pass --eligible-because TEXT to give another reason.",
                            client_ref.strip_prefix("batch-").unwrap_or(client_ref)
                        ));
                    }
                    if let Some((name, pinned)) = made {
                        before.push((
                            "option.disposition".to_owned(),
                            json!({"option_ref": option, "lifecycle": "eligible", "reason": reason, "criterion_ref": null}),
                        ));
                        for slot in alternatives.iter_mut() {
                            if *slot == option {
                                *slot = pinned.clone();
                            }
                        }
                        chosen = Some(pinned);
                        notes.push(format!(
                            "decision.option_made_eligible: {name} was proposed; this write also made it eligible (reason: {reason}). Pass --eligible-because TEXT to give another reason."
                        ));
                    }
                }
                let choice = match (&chosen, shortcut.values.get("defer")) {
                    (Some(option), _) if choice_kind == "select" => {
                        json!({"kind": "select", "option_ref": option})
                    }
                    (_, Some(reason)) => json!({"kind": "defer", "reason": reason}),
                    _ => unreachable!("one of the choice kinds"),
                };
                // ADR 0038: with no --comparison, cite the option's current
                // comparisons; any --comparison replaces the default.
                let comparisons = if shortcut.lists.contains_key("comparison") {
                    at.many("comparison", Some(Kind::Comparison))?
                } else if let Some(option) = &chosen {
                    let (cited, line) = default_comparisons(&at, option, &question)?;
                    notes.extend(line);
                    cited
                } else {
                    Vec::new()
                };
                let mut hard_conditions = Vec::new();
                for item in at.texts("hard_condition") {
                    let (criterion, reason) = item.split_once('=').unwrap_or((item.as_str(), ""));
                    if reason.trim().is_empty() {
                        return Err(Failure::new(
                            ErrorCode::InvalidInput,
                            format!(
                                "--hard-condition {criterion} needs a reason: --hard-condition CRIT_ID='WHY IT IS ACCEPTED UNMEASURED'."
                            ),
                        )
                        .at("--hard-condition"));
                    }
                    let criterion =
                        at.resolve(criterion, Some(Kind::Criterion), "--hard-condition")?;
                    hard_conditions
                        .push(json!({"criterion_ref": criterion, "reason": reason.trim()}));
                }
                json!({
                    "question_ref": question,
                    "choice": choice,
                    "compared_alternatives": alternatives,
                    "comparison_refs": comparisons,
                    "evidence_refs": at.many("evidence", None)?,
                    "consequences": at.texts("consequence"),
                    "tradeoffs": at.texts("tradeoff"),
                    "reopen_trigger": value(shortcut, "reopen_trigger"),
                    "hard_conditions": hard_conditions,
                    "reversal_conditions": [],
                    "assumption_refs": [],
                })
            }
            "review.submit" => {
                examined_objection_refusal(&at, shortcut, store.workspace())?;
                let mut review = review_submission(&at, &replay, shortcut)?;
                let reviewer = reviewer.as_ref().ok_or_else(|| {
                    Failure::new(
                        ErrorCode::IntegrityFailure,
                        "review submit has no reviewer.",
                    )
                })?;
                review_objections(
                    &at,
                    reviewer,
                    &case_argv,
                    &mut review,
                    &mut notes,
                    &mut before,
                    &mut dropped,
                )?;
                if dry_run {
                    review_origins_note(&at, &review, &mut notes);
                }
                review
            }
            "retrospective.record" => retrospective_account(&replay, case, shortcut, earlier)?,
            "objection.raise" => {
                let evidence = at.many("evidence", None)?;
                let mut payload = json!({
                    "subject_ref": at.one("subject", None)?,
                    "statement": value(shortcut, "statement"),
                    "scope": value(shortcut, "scope"),
                    "severity": value(shortcut, "severity"),
                    "review_ref": at.optional("review", Some(Kind::Review))?,
                    "evidence_refs": if evidence.is_empty() {
                        json!({"state": "unknown"})
                    } else {
                        json!({"state": "known", "value": evidence})
                    },
                });
                // What would settle it (bn-2r83), when given.
                if let Some(settle) = shortcut.values.get("would_settle") {
                    payload["would_settle"] = json!(settle);
                }
                payload
            }
            "objection.resolve" => {
                let review = at.optional("review", Some(Kind::Review))?;
                let mut body = json!({
                    "objection_ref": at.one("objection", Some(Kind::Objection))?,
                    "reason": value(shortcut, "reason"),
                    "evidence_refs": at.many("evidence", None)?,
                });
                if let Some(review) = review {
                    body["review_ref"] = review;
                }
                body
            }
            "objection.withdraw" => json!({
                "objection_ref": at.one("objection", Some(Kind::Objection))?,
                "reason": value(shortcut, "reason"),
                "evidence_refs": [],
            }),
            "decision.accept" => {
                if shortcut.values.contains_key("self") {
                    for other in ["review", "method"] {
                        if shortcut.values.contains_key(other) {
                            return Err(Failure::new(
                                ErrorCode::InvalidInput,
                                format!(
                                    "--self accepts your own decision on a review it records itself, with the reason as its method; it cannot be combined with --{other}. Drop one of them."
                                ),
                            )
                            .at("--self"));
                        }
                    }
                    if shortcut.values["self"].trim().is_empty() {
                        return Err(Failure::new(
                            ErrorCode::InvalidInput,
                            "--self needs a reason: one sentence on why no second actor is needed, for example --self 'within the lead's delegated authority for perf work'.",
                        )
                        .at("--self"));
                    }
                }
                if shortcut.values.contains_key("self") {
                    for other in ["review", "method"] {
                        if shortcut.values.contains_key(other) {
                            return Err(Failure::new(
                                ErrorCode::InvalidInput,
                                format!(
                                    "--self accepts your own decision on a review it records itself, with the reason as its method; it cannot be combined with --{other}. Drop one of them."
                                ),
                            )
                            .at("--self"));
                        }
                    }
                    if shortcut.values["self"].trim().is_empty() {
                        return Err(Failure::new(
                            ErrorCode::InvalidInput,
                            "--self needs a reason: one sentence on why no second actor is needed, for example --self 'within the lead's delegated authority for perf work'.",
                        )
                        .at("--self"));
                    }
                }
                if shortcut.values.contains_key("review") && shortcut.values.contains_key("method")
                {
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        "--method describes the review this command records when it is given no --review; with --review REV the review already states its method. Drop one of them.",
                    )
                    .at("--method"));
                }
                let decision = at.one("decision", Some(Kind::Decision))?;
                let review_ref = match at.optional("review", Some(Kind::Review))? {
                    Some(review) => review,
                    None => {
                        let actor = reviewer.as_ref().ok_or_else(|| {
                            Failure::new(
                                ErrorCode::IntegrityFailure,
                                "decision accept has no accepting actor.",
                            )
                        })?;
                        authority_review(
                            &at,
                            &replay,
                            shortcut,
                            actor,
                            &decision,
                            &mut before,
                            &mut notes,
                        )?
                    }
                };
                json!({"decision_ref": decision, "review_ref": review_ref})
            }
            "case.close" => json!({
                "outcome": value(shortcut, "outcome"),
                "reason": value(shortcut, "reason"),
                "reopen_condition": shortcut.values.get("reopen_condition"),
                "retrospective_ref": at.optional("retrospective", Some(Kind::Retrospective))?,
                "retrospective_waived": shortcut.values.get("retrospective_waived"),
                "unresolved_questions": at.many("unresolved", Some(Kind::Question))?,
            }),
            "case.pause" | "case.reopen" => json!({"reason": value(shortcut, "reason")}),
            "question.create" => json!({
                "wording": value(shortcut, "wording"),
                "context": shortcut.values.get("context"),
                "scope": shortcut.values.get("scope").map(|scope| json!({"state": "known", "value": scope})),
                "importance": shortcut.values.get("importance").map_or("normal", String::as_str),
                "parent": at.optional("parent", Some(Kind::Question))?,
            }),
            "question.resolve" => question_resolution(&at, store.workspace())?,
            "source.withdraw" => json!({
                "source_ref": at.one("source", Some(Kind::Source))?,
                "reason": value(shortcut, "category"),
                "rationale": value(shortcut, "reason"),
                "scope": {"extent": "entire"},
                "evidence_refs": at.many("evidence", None)?,
            }),
            _ => {
                return Err(Failure::new(
                    ErrorCode::IntegrityFailure,
                    format!("Unsupported shortcut target {operation:?}."),
                ));
            }
        };
        preconditions.extend(review_preconditions(state, operation, &payload));
        question = at.new_question.into_inner();
    }
    for (path, value) in &shortcut.payload_overrides {
        // `--caveat` and the generated `--limitations` together: both kept.
        if path == "limitations"
            && let (Some(given), Some(Value::Array(caveats))) =
                (value.as_array(), payload.get("limitations"))
        {
            let mut all = caveats.clone();
            all.extend(given.iter().cloned());
            payload["limitations"] = Value::Array(all);
            continue;
        }
        set_json_path(&mut payload, path, value.clone());
    }
    Ok(Built {
        payload,
        question,
        preconditions,
        resolve,
        notes,
        before,
        dropped,
    })
}

/// `case close --answer TEXT` (bn-1ane): resolve the case's only open
/// question with the answer, citing the case's validated Conclusions and
/// accepted Decisions, in the close's own transaction.
fn close_answer(at: &Refs<'_>) -> Result<Value, Failure> {
    let answer = value(at.shortcut, "answer");
    if answer.trim().is_empty() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--answer is empty; state the answer.",
        )
        .at("--answer"));
    }
    if at.shortcut.values.get("outcome").map(String::as_str) != Some("answered") {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--answer resolves the case's open question with the answer, so it goes with \
             --outcome answered.",
        )
        .at("--answer"));
    }
    let question = at.question_to_resolve().map_err(|mut failure| {
        if failure.error.path.as_deref() == Some("Q_ID") {
            failure.error.path = Some("--answer".to_owned());
            failure.error.message.push_str(
                " case close --answer resolves only the case's one open question; resolve \
                 the others with question resolve first.",
            );
        }
        failure
    })?;
    let evidence: Vec<Value> = at
        .state
        .records()
        .filter(|record| record.header.case_id == at.case)
        .filter(|record| match record.header.id.kind() {
            Kind::Conclusion => record.body["status"] == "validated",
            Kind::Decision => {
                record.body["status"] == "accepted" || record.body["lifecycle"] == "accepted"
            }
            _ => false,
        })
        .map(|record| json!(record.reference()))
        .collect();
    if evidence.is_empty() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--answer cites the case's validated conclusions and accepted decisions as the \
             answer's evidence, and none is validated or accepted yet. Validate the answer \
             first (conclusion validate CONCL_ID --review REV_ID), or resolve the question \
             with question resolve --answer TEXT --evidence ID and close without --answer.",
        )
        .at("--answer"));
    }
    Ok(json!({
        "question_ref": question,
        "disposition": "answered",
        "reason": answer,
        "answer": answer,
        "evidence_refs": evidence,
    }))
}

/// The transaction preconditions a promotion's gate requires, computed from
/// the current case as the gate computes them (bn-3i61): `conclusion
/// request-review` and `conclusion validate` pass as typed. None when a named
/// record is not current in the snapshot (a batch label, or a stale revision):
/// the operation then reports its own refusal, with the expected set.
/// `retrospective record` (bn-3dld): the account bound to the case's head.
/// Each step and lesson cites the record IDs its text names, each one a
/// same-case record at the snapshot (bn-2rss); one that names none cites the
/// records the process digest cites. Finer citations go through
/// `record --input`.
fn retrospective_account(
    head: &investigation_store::journal::CaseReplay,
    case: Id,
    shortcut: &ParsedShortcut,
    earlier: &Earlier,
) -> Result<Value, Failure> {
    // A resend of a committed account reads the snapshot that commit read,
    // so its case revision, snapshot and digest citations match (bn-11k5).
    let pinned =
        match earlier.read_sequence {
            Some(sequence) if sequence < head.snapshot.sequence => {
                let head_hash = head.state.verified_snapshot(sequence).cloned().ok_or_else(
                    || {
                        Failure::new(
                            ErrorCode::IntegrityFailure,
                            "The snapshot an earlier commit of this command read is not a verified \
                     snapshot of the case journal.",
                        )
                    },
                )?;
                Some(head.at_snapshot(&investigation_core::wire::Snapshot {
                    sequence,
                    head_hash,
                })?)
            }
            _ => None,
        };
    let replay = pinned.as_ref().unwrap_or(head);
    let digest = investigation_core::retrospective_digest::process_digest(
        &replay.state,
        &replay.snapshot,
        case,
    )?;
    let mut support: Vec<Id> = Vec::new();
    for id in digest
        .items
        .iter()
        .map(|item| item.cite)
        .chain(digest.expected_versus_actual.iter().map(|entry| entry.cite))
    {
        if !support.contains(&id) {
            support.push(id);
        }
    }
    let list = |id: &str| shortcut.lists.get(id).cloned().unwrap_or_default();
    // The records one item cites: the IDs its text names, else the digest's.
    let cites = |flag: &str, text: &str| -> Result<Vec<Id>, Failure> {
        let option = format!("--{}", flag.replace('_', "-"));
        let mut named: Vec<Id> = Vec::new();
        for name in investigation_view::text::ids_in(text) {
            let cited = name
                .parse::<Id>()
                .ok()
                .and_then(|id| replay.state.record_at(id, replay.snapshot.sequence))
                .filter(|record| record.header.case_id == case)
                .filter(|record| {
                    !matches!(
                        record.header.id.kind(),
                        Kind::Annotation | Kind::Retrospective
                    )
                });
            let Some(record) = cited else {
                return Err(Failure::new(
                    ErrorCode::UnknownReference,
                    format!(
                        "{option} names {name}, which is not a record of this case that a \
                         retrospective can cite (annotations and retrospectives cannot be \
                         cited). Correct the ID, or name none to cite the records \
                         retrospective draft lists."
                    ),
                )
                .at(option));
            };
            if !named.contains(&record.header.id) {
                named.push(record.header.id);
            }
        }
        if !named.is_empty() {
            return Ok(named);
        }
        if support.is_empty() {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "{option} names no record ID, so it would cite the records of the process \
                     digest, and retrospective draft lists none for this case. Name the \
                     records in its text, or cite them through record --input (schema \
                     retrospective.record)."
                ),
            )
            .at(option));
        }
        Ok(support.clone())
    };
    let steps = |flag: &str| -> Result<Vec<Value>, Failure> {
        list(flag)
            .into_iter()
            .map(|description| {
                let support = cites(flag, &description)?;
                Ok(json!({"description": description, "support_refs": support}))
            })
            .collect()
    };
    // Each --applies-when and --transfer-limits belongs to the --lesson
    // before it on the command line.
    let lessons = list("lesson");
    let lesson_at = shortcut
        .positions
        .get("lesson")
        .cloned()
        .unwrap_or_default();
    let mut details: Vec<[Option<String>; 2]> = vec![[None, None]; lessons.len()];
    for (slot, flag) in ["applies_when", "transfer_limits"].into_iter().enumerate() {
        let at = shortcut.positions.get(flag).cloned().unwrap_or_default();
        for (value, position) in list(flag).into_iter().zip(at) {
            let Some(owner) = lesson_at.iter().rposition(|lesson| *lesson < position) else {
                return Err(Failure::new(
                    ErrorCode::InvalidInput,
                    format!(
                        "--{} describes the --lesson before it; put it after a --lesson.",
                        flag.replace('_', "-")
                    ),
                )
                .at(format!("--{}", flag.replace('_', "-"))));
            };
            if details[owner][slot].replace(value).is_some() {
                return Err(Failure::new(
                    ErrorCode::InvalidInput,
                    format!(
                        "--{} is given twice for the lesson {:?}.",
                        flag.replace('_', "-"),
                        lessons[owner]
                    ),
                )
                .at(format!("--{}", flag.replace('_', "-"))));
            }
        }
    }
    let lessons: Vec<Value> = lessons
        .into_iter()
        .zip(details)
        .map(|(guidance, [applies_when, transfer_limits])| {
            let support = cites("lesson", &guidance)?;
            Ok(json!({
                "guidance": guidance,
                "applies_when": applies_when.unwrap_or_else(|| "Cases like this one.".to_owned()),
                "support_refs": support,
                "transfer_limits": transfer_limits
                    .unwrap_or_else(|| "Drawn from one case; not checked elsewhere.".to_owned()),
            }))
        })
        .collect::<Result<_, Failure>>()?;
    let mut payload = json!({
        "case_ref": digest.record_template["case_ref"],
        "snapshot": digest.record_template["snapshot"],
        "methods_attempted": list("method")
            .into_iter()
            .map(|name| json!({"name": name, "inquiry_ref": null}))
            .collect::<Vec<_>>(),
        "effective_steps": steps("worked")?,
        "invalid_or_misleading_steps": steps("misled")?,
        "none_observed_reason": shortcut.values.get("none_misled"),
        "costs_or_constraints": list("costs").join("; "),
        "residual_unknowns": list("residual"),
        "lessons": lessons,
    });
    if let Some(reason) = shortcut.values.get("no_lesson_reason") {
        payload["no_reusable_lesson_reason"] = json!(reason);
    }
    Ok(payload)
}

/// The case's live Conclusions (not rejected, retracted or superseded), each
/// with its title, in creation order.
fn live_conclusions(state: &investigation_core::state::State) -> Vec<(Id, String)> {
    state
        .records_of_kind(Kind::Conclusion)
        .filter(|record| {
            !matches!(
                record.body["status"].as_str(),
                Some("rejected" | "retracted" | "superseded")
            )
        })
        .map(|record| (record.header.id, crate::views::record_title(record)))
        .collect()
}

/// `question resolve` with the case's IDs: `question`, the answer, and the
/// only live conclusion as evidence, or a `CONCL_ID` placeholder.
fn resolve_argv(
    workspace: &investigation_store::Workspace,
    state: &investigation_core::state::State,
    case: Id,
    question: Option<&str>,
    answer: Option<&str>,
) -> Vec<String> {
    let evidence = match live_conclusions(state).as_slice() {
        [(only, _)] => only.to_string(),
        _ => "CONCL_ID".to_owned(),
    };
    let mut argv = vec![
        investigation_core::PROGRAM_NAME.to_owned(),
        "--case".to_owned(),
        case.to_string(),
        "question".to_owned(),
        "resolve".to_owned(),
    ];
    argv.extend(question.map(str::to_owned));
    argv.extend([
        "--answer".to_owned(),
        answer.unwrap_or("ANSWER").to_owned(),
        "--evidence".to_owned(),
        evidence,
    ]);
    crate::scope_argv(workspace, &mut argv);
    argv
}

/// An answered close refused for open questions (bn-2mp3): the command that
/// answers the first one, with the case's IDs. The schema stays.
fn open_questions_repair(
    store: &mut Store,
    envelope: &Value,
    detail: &mut investigation_core::wire::ErrorDetail,
) {
    if detail.code != ErrorCode::GateFailed
        || !detail
            .path
            .as_deref()
            .is_some_and(|path| path.ends_with("/payload/unresolved_questions"))
    {
        return;
    }
    let Some(question) = detail
        .expected
        .as_ref()
        .and_then(Value::as_array)
        .and_then(|open| open.first())
        .and_then(|first| first["id"].as_str())
        .map(str::to_owned)
    else {
        return;
    };
    let Some((case, replay)) = envelope["case_id"]
        .as_str()
        .and_then(|case| case.parse::<Id>().ok())
        .and_then(|case| Some((case, store.case(case).ok()?)))
    else {
        return;
    };
    let argv = resolve_argv(
        store.workspace(),
        &replay.state,
        case,
        Some(&question),
        None,
    );
    let schema = detail
        .repair
        .as_ref()
        .and_then(|repair| repair.schema.clone());
    detail.repair = Some(investigation_core::wire::Repair {
        argv: Some(argv),
        schema,
    });
}

/// `question resolve [Q_ID]` (bn-2mp3): the named question, or the case's only
/// open one. `--answer` alone answers it, and its reason defaults to the
/// answer; any other disposition needs `--reason`. An answer needs the record
/// it rests on, and the refusal names the command with the case's IDs.
fn question_resolution(
    at: &Refs<'_>,
    workspace: &investigation_store::Workspace,
) -> Result<Value, Failure> {
    let shortcut = at.shortcut;
    let answer = shortcut
        .values
        .get("answer")
        .filter(|answer| !answer.trim().is_empty());
    let disposition = match (shortcut.values.get("disposition"), answer) {
        (Some(given), _) => given.as_str(),
        (None, Some(_)) => "answered",
        (None, None) => {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "Say how the question ends: --answer TEXT --evidence CONCL_ID answers it; \
                 --disposition inconclusive, deferred or superseded with --reason WHY ends it \
                 unanswered.",
            )
            .at("--answer"));
        }
    };
    let question = at.question_to_resolve()?;
    let evidence = at.many("evidence", None)?;
    if disposition == "answered" && (answer.is_none() || evidence.is_empty()) {
        let (message, flag) = if answer.is_none() {
            (
                "--disposition answered needs --answer TEXT, the answer in a sentence or two, and \
                 --evidence with the record it rests on."
                    .to_owned(),
                "--answer",
            )
        } else {
            let conclusions = live_conclusions(at.state);
            let listed = if conclusions.is_empty() {
                String::new()
            } else {
                format!(
                    " The case's conclusions: {}.",
                    conclusions
                        .iter()
                        .map(|(id, title)| investigation_core::authored_text::quoted(
                            &id.to_string(),
                            investigation_core::authored_text::AUTHORED_DATA,
                            title
                        ))
                        .collect::<Vec<_>>()
                        .join("; ")
                )
            };
            (
                format!(
                    "An answer needs the record it rests on: add --evidence with a conclusion, \
                     decision or observation ID, prefix or batch @item.{listed} Nothing was written."
                ),
                "--evidence",
            )
        };
        let argv = resolve_argv(
            workspace,
            at.state,
            at.case,
            question["id"].as_str(),
            answer.map(String::as_str),
        );
        let mut failure = Failure::new(ErrorCode::InvalidInput, message).at(flag);
        failure.error.repair = Some(investigation_core::wire::Repair {
            argv: Some(argv),
            schema: None,
        });
        return Err(failure);
    }
    let reason = match (shortcut.values.get("reason"), answer) {
        (Some(reason), _) => reason.clone(),
        (None, Some(answer)) if disposition == "answered" => answer.clone(),
        (None, _) => {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "--disposition {disposition} needs --reason WHY: why the question ends \
                     {disposition}. Only an answer gives its own reason."
                ),
            )
            .at("--reason"));
        }
    };
    Ok(json!({
        "question_ref": question,
        "disposition": disposition,
        "reason": reason,
        "answer": answer,
        "evidence_refs": evidence,
    }))
}

/// `review submit --examined OBJ` (bn-32cp): an objection is not material a
/// review examines; the review answers it. Refused with the flag that does
/// that and the command repaired: each objection moves from --examined to
/// --answers. Core review validation stays as it is.
fn examined_objection_refusal(
    at: &Refs,
    shortcut: &ParsedShortcut,
    workspace: &investigation_store::Workspace,
) -> Result<(), Failure> {
    let subject = at.one("subject", None)?["id"]
        .as_str()
        .unwrap_or("SUBJECT_ID")
        .to_owned();
    let given = shortcut.lists.get("examined").cloned().unwrap_or_default();
    let is_objection = |selector: &String| {
        !selector.starts_with('@')
            && resolve_any_subject(selector, at.state).is_ok_and(|id| id.kind() == Kind::Objection)
    };
    let Some(first) = given.iter().find(|selector| is_objection(selector)) else {
        return Ok(());
    };
    let mut argv = vec![
        investigation_core::PROGRAM_NAME.to_owned(),
        "--case".to_owned(),
        at.case.to_string(),
        "review".to_owned(),
        "submit".to_owned(),
        subject,
    ];
    for flag in ["verdict", "method", "isolation"] {
        if let Some(text) = shortcut.values.get(flag) {
            argv.extend([format!("--{flag}"), text.clone()]);
        }
    }
    let kept = given.iter().filter(|selector| !is_objection(selector));
    for selector in kept {
        argv.extend(["--examined".to_owned(), selector.clone()]);
    }
    let answered = shortcut.lists.get("answers").into_iter().flatten();
    let moved = given.iter().filter(|selector| is_objection(selector));
    for selector in answered.chain(moved) {
        argv.extend(["--answers".to_owned(), selector.clone()]);
    }
    crate::scope_argv(workspace, &mut argv);
    Err(Failure::new(
        ErrorCode::InvalidInput,
        format!(
            "{first} is an objection. --examined takes observation, assessment, artifact, \
             source, run, comparison, conclusion, hypothesis or option IDs. To answer an \
             objection, pass --answers {first}: {}",
            crate::display_argv(&argv)
        ),
    )
    .at("--examined")
    .with_argv(argv))
}

/// `review submit SUBJECT_ID`: the subject's current basis (as `show
/// SUBJECT_ID --depth full` prints it) with the reviewer's answers. The read
/// set is the basis read set plus the examined materials and the answered
/// objections. Open objections are not cited for the reviewer (ADR 0017).
fn review_submission(
    at: &Refs,
    replay: &investigation_store::journal::CaseReplay,
    shortcut: &ParsedShortcut,
) -> Result<Value, Failure> {
    let subject = at.one("subject", None)?;
    let record = subject["id"]
        .as_str()
        .and_then(|id| id.parse::<Id>().ok())
        .and_then(|id| at.state.current(id))
        .ok_or_else(|| {
            Failure::new(
                ErrorCode::InvalidInput,
                "review submit reviews a committed Conclusion, Decision or Report. Commit the \
                 subject, then submit the review in a later command or batch.",
            )
            .at("SUBJECT_ID")
        })?;
    let basis = crate::views::review_basis(replay, record).ok_or_else(|| {
        Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "review submit reviews a Conclusion, Decision or Report; {} is a {:?}.",
                record.header.id,
                record.header.id.kind()
            ),
        )
        .at("SUBJECT_ID")
    })?;
    if let Some(error) = basis.get("unavailable") {
        let mut failure = Failure::new(ErrorCode::GateFailed, "");
        failure.error = serde_json::from_value(error.clone()).map_err(|_| {
            Failure::new(
                ErrorCode::IntegrityFailure,
                "The review basis failure did not parse.",
            )
        })?;
        return Err(failure);
    }
    let examined = at.many("examined", None)?;
    let answers = at.many("answers", Some(Kind::Objection))?;
    let supersedes = at.many("supersedes", Some(Kind::Review))?;
    let mut read_set: Vec<Value> = basis["read_set"].as_array().cloned().unwrap_or_default();
    for reference in examined.iter().chain(&answers) {
        if !read_set.contains(reference) {
            read_set.push(reference.clone());
        }
    }
    let knowledge = |flag: &str| -> Result<Value, Failure> {
        match shortcut.values.get(flag).map_or("unknown", String::as_str) {
            "yes" => Ok(json!({"state": "known", "value": true})),
            "no" => Ok(json!({"state": "known", "value": false})),
            "unknown" => Ok(json!({"state": "unknown"})),
            other => Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "--{} takes yes, no or unknown, not {other:?}.",
                    flag.replace('_', "-")
                ),
            )
            .at(format!("--{}", flag.replace('_', "-")))),
        }
    };
    let method = value(shortcut, "method");
    // A supporting review resolves the objections it answers (ADR 0030).
    let resolution = (value(shortcut, "verdict") == "supports" && !answers.is_empty()).then(|| {
        shortcut
            .values
            .get("resolution")
            .cloned()
            .unwrap_or_else(|| format!("Answered by a supporting review: {method}"))
    });
    if resolution.is_none() && shortcut.values.contains_key("resolution") {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--resolution records how a supporting review answers the objections it --answers; \
             give --verdict supports and --answers OBJ_ID, or resolve the objection later with \
             objection resolve.",
        )
        .at("--resolution"));
    }
    let mut body = json!({
        "kind": "validation",
        "subject_ref": basis["subject_ref"],
        "basis_digest": basis["basis_digest"],
        "read_set": read_set,
        "method": method,
        "materials_examined": examined,
        "shared_dependencies": at.texts("shared_dependency"),
        "objection_refs": answers,
        "verdict": value(shortcut, "verdict"),
        "caveats": at.texts("caveat"),
        "context_isolation": value(shortcut, "isolation"),
        "context": {
            "saw_original_conclusion": knowledge("saw_conclusion")?,
            "gathered_new_evidence": knowledge("new_evidence")?,
            "method_or_source_changes": [],
            "activity": shortcut.values.get("activity").map_or(method, String::as_str),
            "dependencies": shortcut.values.get("dependencies").map_or("unknown", String::as_str),
            "dependence_basis": shortcut
                .values
                .get("dependence_basis")
                .map_or("Not stated.", String::as_str),
        },
    });
    if let Some(resolution) = resolution {
        body["objection_resolution"] = json!(resolution);
    }
    if !supersedes.is_empty() {
        body["supersedes"] = json!(supersedes);
    }
    review_declarations(at, shortcut, record, &mut body["context"])?;
    Ok(body)
}

/// The `client_ref` a `review.submit` that `decision accept` writes first
/// carries, so the acceptance in the same transaction cites it (ADR 0039).
pub(crate) fn authority_alias(decision: &Value) -> String {
    format!(
        "authority-review-{}",
        decision["id"].as_str().unwrap_or("decision")
    )
}

/// The alias of an operation a line writes first: only the review an
/// authority acceptance cites has one.
pub(crate) fn before_client_ref(op: &str, payload: &Value) -> Option<String> {
    (op == "review.submit").then(|| authority_alias(&payload["subject_ref"]))
}

/// `decision accept DEC` with no `--review` (ADR 0039): the accepting actor,
/// who must not be the proposer, is the deciding authority. The command
/// writes a supporting review of the decision and the acceptance in one
/// transaction, so it commits whole or not at all. The review says so: its
/// method names the authority acceptance, it carries
/// [`AUTHORITY_CAVEAT`](investigation_view::vocab::AUTHORITY_CAVEAT), it
/// declares the context it cannot vouch for as unknown, and it claims no
/// independent re-check. Returns the reference the acceptance cites.
fn authority_review(
    at: &Refs<'_>,
    replay: &investigation_store::journal::CaseReplay,
    shortcut: &ParsedShortcut,
    actor: &Actor,
    decision: &Value,
    before: &mut Vec<(String, Value)>,
    notes: &mut Vec<String>,
) -> Result<Value, Failure> {
    let record = decision["id"]
        .as_str()
        .and_then(|id| id.parse::<Id>().ok())
        .and_then(|id| at.state.current(id))
        .ok_or_else(|| {
            Failure::new(
                ErrorCode::InvalidInput,
                "decision accept accepts a committed Decision. Commit the proposal, then accept it in a later command or batch.",
            )
            .at("DEC_ID")
        })?;
    let proposers = investigation_core::pack_policy::content_authors(at.state, record)?;
    let own = shortcut.values.get("self");
    if own.is_some() && !actor.is_among(&proposers) {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "--self is for the proposer accepting its own decision, and {} was not proposed by {actor}. Run decision accept {} with no --self to accept it as the deciding authority.",
                record.header.id, record.header.id
            ),
        )
        .at("--self"));
    }
    if own.is_none() && actor.is_among(&proposers) {
        let names: Vec<String> = proposers.iter().map(ToString::to_string).collect();
        return Err(Failure::new(
            ErrorCode::GateFailed,
            format!(
                "{} was proposed by {}, which is the actor of this command ({actor}). A decision is not accepted by its proposer: another actor, the deciding authority, runs decision accept {} (no --review is needed), with --actor ACTOR. To accept on a review you or another reviewer already recorded, pass --review REV. If you decide alone, accept it as its proposer with decision accept {} --self REASON; the record says no second actor looked.",
                record.header.id,
                names.join(", "),
                record.header.id,
                record.header.id,
            ),
        )
        .at("--actor"));
    }
    let method = match own {
        Some(reason) => {
            format!(
                "Accepted by its proposer {actor}, with no second actor: {}",
                reason.trim()
            )
        }
        None => shortcut
            .values
            .get("method")
            .cloned()
            .unwrap_or_else(|| format!("Accepted by {actor} as the deciding authority")),
    };
    let mut synthetic = shortcut.clone();
    synthetic.path = vec!["review".to_owned(), "submit".to_owned()];
    synthetic.values.clear();
    synthetic.lists.clear();
    synthetic.positions.clear();
    synthetic.payload_overrides.clear();
    for (key, text) in [
        ("subject", shortcut.values.get("decision").cloned().unwrap_or_default()),
        ("verdict", "supports".to_owned()),
        ("method", method.clone()),
        (
            "isolation",
            if own.is_some() {
                "same_session_self_review"
            } else {
                "fresh_context_unblinded"
            }
            .to_owned(),
        ),
        ("work_kind", "unknown".to_owned()),
        ("read_other_reviews", "unknown".to_owned()),
        (
            "activity",
            format!("{method}. The accepting actor did not re-run the evidence."),
        ),
        (
            "dependence_basis",
            if own.is_some() {
                "The proposer accepted its own decision; no second actor is involved and nothing here is independent (ADR 0041)."
            } else {
                "Independence rests on the accepting actor being different from the proposer, not on a blinded re-check (ADR 0039)."
            }
            .to_owned(),
        ),
    ] {
        synthetic.values.insert(key.to_owned(), text);
    }
    synthetic.lists.insert(
        "prior_involvement".to_owned(),
        if own.is_some() {
            vec![format!("{actor} proposed this decision")]
        } else {
            vec!["unknown".to_owned()]
        },
    );
    synthetic.lists.insert(
        "caveat".to_owned(),
        vec![
            if own.is_some() {
                investigation_view::vocab::SELF_ACCEPTANCE_CAVEAT
            } else {
                investigation_view::vocab::AUTHORITY_CAVEAT
            }
            .to_owned(),
        ],
    );
    let inner = Refs {
        state: at.state,
        shortcut: &synthetic,
        case: at.case,
        earlier: at.earlier,
        new_question: std::cell::RefCell::new(None),
        operation: "review.submit",
        batch: at.batch,
    };
    let review = review_submission(&inner, replay, &synthetic)?;
    before.push(("review.submit".to_owned(), review));
    notes.push(if own.is_some() {
        format!(
            "{SELF_NOTE_PREFIX} {actor} proposed this decision and accepted it with --self: a review by {actor} was recorded with it (isolation same_session_self_review). The record says it was accepted by its proposer and no second actor looked; a later review by another actor can still be recorded."
        )
    } else {
        format!(
        "{AUTHORITY_NOTE_PREFIX} No --review was given, so a supporting review by {actor} as the deciding authority was recorded with it (method: {method}; context unknown). It is an authority acceptance, not a blinded validation. Pass --review REV to accept on another review."
        )
    });
    Ok(json!({"client_ref": authority_alias(decision)}))
}

/// One objection the reviewer raised on the subject since their last review
/// of it (bn-185e): committed, or raised by an earlier line of this batch.
struct NewObjection {
    /// How the reviewer names it: its ID, or `@LABEL` for a batch item.
    name: String,
    /// The objection reference a payload takes.
    reference: Value,
    statement: String,
    would_settle: Option<String>,
}

/// The open objections `reviewer` raised on `subject` after their last
/// review of it, and those an earlier line of this batch raises on it, not
/// counting the ones this review --answers. A retry of a committed command
/// reads them as that commit did.
fn new_objections(
    at: &Refs<'_>,
    reviewer: &Actor,
    subject: Id,
    answers: &[Value],
) -> Vec<NewObjection> {
    let answered: Vec<&str> = answers
        .iter()
        .filter_map(|reference| reference["id"].as_str())
        .collect();
    let first_sequence = |id: Id| {
        at.state
            .history(id)
            .map(|record| record.header.acceptance_sequence)
            .min()
            .unwrap_or(0)
    };
    let last_review = at
        .state
        .records_of_kind(Kind::Review)
        .filter(|record| {
            record.header.case_id == at.case
                && record.header.created_by == *reviewer
                && record.body["subject_ref"]["id"] == json!(subject)
                && !at.earlier.created.contains(&record.header.id)
        })
        .map(|record| first_sequence(record.header.id))
        .max();
    let mut found: Vec<NewObjection> = at
        .state
        .records_of_kind(Kind::Objection)
        .filter(|record| {
            let id = record.header.id;
            record.header.case_id == at.case
                && record.header.created_by == *reviewer
                && record.body["subject_ref"]["id"] == json!(subject)
                && (record.body["status"] == "open" || at.earlier.updated.contains_key(&id))
                && !answered.contains(&id.to_string().as_str())
                && last_review.is_none_or(|last| first_sequence(id) > last)
        })
        .map(|record| NewObjection {
            name: record.header.id.to_string(),
            reference: at.current(record.header.id),
            statement: record.body["statement"].as_str().unwrap_or("").to_owned(),
            would_settle: record.body["would_settle"].as_str().map(str::to_owned),
        })
        .collect();
    if let Some(batch) = at.batch {
        for (name, client_ref, payload) in batch.raised.borrow().iter() {
            if payload["subject_ref"]["id"] == json!(subject) {
                found.push(NewObjection {
                    name: name.clone(),
                    reference: json!({"client_ref": client_ref}),
                    statement: payload["statement"].as_str().unwrap_or("").to_owned(),
                    would_settle: payload["would_settle"].as_str().map(str::to_owned),
                });
            }
        }
    }
    found
}

/// The end of a review caveat recorded for an objection whose settling
/// evidence cannot be obtained (bn-185e), with what would have settled it.
pub(crate) const NOT_OBTAINABLE_SETTLE: &str =
    "what would settle it cannot be obtained in this case";

/// The same, for an objection that named nothing that would settle it.
pub(crate) const NOT_OBTAINABLE_NOTHING: &str = "nothing obtainable in this case would settle it";

/// Whether a review caveat records an objection withdrawn because what would
/// settle it cannot be obtained (bn-2pad): `report draft` puts it under
/// Limits.
pub(crate) fn not_obtainable_caveat(caveat: &str) -> bool {
    caveat.contains(&format!("({NOT_OBTAINABLE_SETTLE}: "))
        || caveat.ends_with(&format!("({NOT_OBTAINABLE_NOTHING})"))
}

/// What a not-obtainable caveat means for the answer (bn-2pad): in close5,
/// such caveats moved into the answer's statement as a hedge.
pub(crate) const CAVEAT_IS_A_LIMIT: &str = "It is a limit of the answer: report draft puts it \
under Limits, and the answer's statement need not weaken for it unless evidence contradicts the \
answer.";

/// `--obtainable` on an objecting review (bn-185e): for each objection the
/// reviewer raised on the subject since their last review of it, whether
/// the evidence that would settle it can be obtained in this case. `yes`
/// keeps it an objection. `no` records it as a caveat of this review and
/// withdraws the objection in the same transaction, as its raiser. A
/// missing answer refuses the review with the flag in both forms.
fn review_objections(
    at: &Refs<'_>,
    reviewer: &Actor,
    case_argv: &[String],
    review: &mut Value,
    notes: &mut Vec<String>,
    before: &mut Vec<(String, Value)>,
    dropped: &mut Vec<String>,
) -> Result<(), Failure> {
    let given = at.texts("obtainable");
    let verdict = value(at.shortcut, "verdict");
    if verdict != "objects" {
        if given.is_empty() {
            return Ok(());
        }
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--obtainable answers, for an objecting review, whether what would settle each new \
             objection can be obtained in this case; give it with --verdict objects, or drop it.",
        )
        .at("--obtainable"));
    }
    let subject = review["subject_ref"]["id"]
        .as_str()
        .and_then(|id| id.parse::<Id>().ok())
        .ok_or_else(|| Failure::new(ErrorCode::IntegrityFailure, "The review has no subject."))?;
    let answers: Vec<Value> = review["objection_refs"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let new = new_objections(at, reviewer, subject, &answers);
    // Each answer: `OBJ=yes|no`, or a bare `yes|no` when there is one new
    // objection.
    let mut answer: Vec<Option<bool>> = vec![None; new.len()];
    for item in &given {
        let (selector, word) = match item.rsplit_once('=') {
            Some((selector, word)) => (Some(selector.trim()), word.trim()),
            None => (None, item.trim()),
        };
        let obtainable = match word {
            "yes" => true,
            "no" => false,
            other => {
                return Err(Failure::new(
                    ErrorCode::InvalidInput,
                    format!(
                        "--obtainable takes OBJ_ID=yes or OBJ_ID=no (or yes or no alone for a \
                         review with one new objection), not {other:?}."
                    ),
                )
                .at("--obtainable"));
            }
        };
        let index = match selector {
            None if new.len() == 1 => 0,
            None => {
                let names: Vec<&str> = new.iter().map(|item| item.name.as_str()).collect();
                return Err(Failure::new(
                    ErrorCode::InvalidInput,
                    if names.is_empty() {
                        format!(
                            "--obtainable {item}: you raised no open objection on {subject} since \
                             your last review of it, so there is nothing to answer; drop the flag."
                        )
                    } else {
                        format!(
                            "--obtainable {item}: this review has {} new objections ({}); name \
                             each, as --obtainable OBJ_ID=yes or --obtainable OBJ_ID=no.",
                            names.len(),
                            names.join(", ")
                        )
                    },
                )
                .at("--obtainable"));
            }
            Some(selector) => {
                let reference = at.resolve(selector, Some(Kind::Objection), "--obtainable")?;
                let same = |item: &NewObjection| match (
                    reference.get("client_ref"),
                    item.reference.get("client_ref"),
                ) {
                    (Some(left), Some(right)) => left == right,
                    (None, None) => reference["id"] == item.reference["id"],
                    _ => false,
                };
                if let Some(index) = new.iter().position(same) {
                    index
                } else if let Some(note) = earlier_objection_note(
                    at, reviewer, subject, &reference, item, obtainable, case_argv,
                ) {
                    // bn-2zn3: an objection on the subject raised before
                    // this review: the flag is ignored, with a note.
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                    continue;
                } else {
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        format!(
                            "--obtainable {item}: {selector} is not an objection on {subject}; \
                             --obtainable answers only for objections on it that are new in \
                             this review ({}).",
                            if new.is_empty() {
                                "there are none".to_owned()
                            } else {
                                new.iter()
                                    .map(|item| item.name.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            }
                        ),
                    )
                    .at("--obtainable"));
                }
            }
        };
        answer[index] = Some(obtainable);
    }
    let missing: Vec<&NewObjection> = new
        .iter()
        .zip(&answer)
        .filter(|(_, answer)| answer.is_none())
        .map(|(item, _)| item)
        .collect();
    if let Some(first) = missing.first() {
        let names: Vec<&str> = missing.iter().map(|item| item.name.as_str()).collect();
        let settle = first
            .would_settle
            .as_deref()
            .map(|text| format!(" (would settle it: {text:?})"))
            .unwrap_or_default();
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "An objecting review says, for each objection you raised since your last review \
                 of {subject}, whether the evidence that would settle it can be obtained in this \
                 case; unanswered: {}{settle}. Add --obtainable {}=yes to keep it as an \
                 objection, or --obtainable {}=no to record it as a caveat of this review \
                 instead of as an objection; one flag per objection.",
                names.join(", "),
                first.name,
                first.name
            ),
        )
        .at("--obtainable"));
    }
    let mut caveats: Vec<Value> = review["caveats"].as_array().cloned().unwrap_or_default();
    for (item, obtainable) in new.iter().zip(answer) {
        if obtainable == Some(false) {
            let caveat = match &item.would_settle {
                Some(settle) => format!("{} ({NOT_OBTAINABLE_SETTLE}: {settle})", item.statement),
                None => format!("{} ({NOT_OBTAINABLE_NOTHING})", item.statement),
            };
            if !caveats.contains(&json!(caveat)) {
                caveats.push(json!(caveat));
            }
            match item.reference.get("client_ref").and_then(Value::as_str) {
                // Raised by an earlier line of this batch: not raised at all.
                Some(client_ref) => {
                    dropped.push(client_ref.to_owned());
                    notes.push(format!(
                        "{} is recorded as a caveat of this review, not raised as an objection: \
                         what would settle it cannot be obtained in this case. {CAVEAT_IS_A_LIMIT}",
                        item.name
                    ));
                }
                None => {
                    before.push((
                        "objection.withdraw".to_owned(),
                        json!({
                            "objection_ref": item.reference,
                            "reason": "Recorded as a caveat of the raiser's objecting review: \
                                       what would settle it cannot be obtained in this case.",
                            "evidence_refs": [],
                        }),
                    ));
                    notes.push(format!(
                        "{} is recorded as a caveat of this review, not as an objection: what \
                         would settle it cannot be obtained in this case. The objection is \
                         withdrawn. {CAVEAT_IS_A_LIMIT}",
                        item.name
                    ));
                }
            }
        }
    }
    review["caveats"] = Value::Array(caveats);
    if !new.is_empty() && before.len() + dropped.len() == new.len() {
        notes.push(format!(
            "Every objection this review raised is now a caveat. If nothing else is wrong with \
             {subject}, a review that supports it with those caveats says so: --verdict supports \
             --caveat TEXT."
        ));
    }
    Ok(())
}

/// `--obtainable OBJ=yes|no` naming an objection on the subject that is not
/// new in this review (bn-2zn3): in close4, second-round reviewers named the
/// objections of their own earlier review and were refused, then retried.
/// The flag is ignored with this note: the objection stands, and for `no`,
/// how its raiser withdraws it with a reason. `None` when `reference` is not
/// a recorded objection on `subject` in this case, which stays refused.
fn earlier_objection_note(
    at: &Refs<'_>,
    reviewer: &Actor,
    subject: Id,
    reference: &Value,
    item: &str,
    obtainable: bool,
    case_argv: &[String],
) -> Option<String> {
    let id: Id = reference["id"].as_str()?.parse().ok()?;
    let record = at.state.current(id)?;
    if id.kind() != Kind::Objection
        || record.header.case_id != at.case
        || record.body["subject_ref"]["id"] != json!(subject)
    {
        return None;
    }
    let status = record.body["status"].as_str().unwrap_or("open");
    let own = record.header.created_by == *reviewer;
    let raised = if own {
        "you raised it in an earlier review".to_owned()
    } else {
        format!("{} raised it before this review", record.header.created_by)
    };
    let mut note = if status == "open" {
        format!(
            "--obtainable {item} is ignored: {id} is not new in this review; {raised}, and it \
             stands as an open objection on {subject}. --obtainable answers only for objections \
             new in this review."
        )
    } else {
        format!(
            "--obtainable {item} is ignored: {id} is not new in this review; {raised}, and it \
             is {status}. --obtainable answers only for objections new in this review."
        )
    };
    if !obtainable && status == "open" {
        if own {
            let mut argv = case_argv.to_vec();
            argv.extend(
                [
                    "objection",
                    "withdraw",
                    &id.to_string(),
                    "--reason",
                    "What would settle it cannot be obtained in this case.",
                ]
                .map(str::to_owned),
            );
            note.push_str(&format!(
                " If what would settle it cannot be obtained, withdraw it with a reason: {}",
                crate::display_argv(&argv)
            ));
        } else {
            note.push_str(
                " Only its raiser can withdraw it; to record the limit in this review, add \
                 --caveat TEXT.",
            );
        }
    }
    Some(note)
}

/// The review dry run (bn-185e): the sources the subject's basis rests on
/// beside the case's others and the same-standard rule, before the review
/// is recorded.
fn review_origins_note(at: &Refs<'_>, review: &Value, notes: &mut Vec<String>) {
    let Some(subject) = review["subject_ref"]["id"]
        .as_str()
        .and_then(|id| id.parse::<Id>().ok())
        .and_then(|id| at.state.current(id))
    else {
        return;
    };
    let origins = crate::views::subject_source_origins(at.state, at.case, &[subject]);
    if let Some(note) = investigation_core::source_origins::review_note(subject.header.id, &origins)
    {
        notes.push(note);
    }
}

/// The review context's work kind, prior involvement and reads of other
/// reviews (bn-1ane): from their flags, else, for a same-session
/// self-review, what that isolation already says: the review is a
/// self-review by the session that recorded the subject, and it read no
/// other review when the subject has none. Other isolations leave an
/// unflagged declaration undeclared, and the receipt says so.
fn review_declarations(
    at: &Refs<'_>,
    shortcut: &ParsedShortcut,
    subject: &investigation_core::state::Record,
    context: &mut Value,
) -> Result<(), Failure> {
    let self_review = value(shortcut, "isolation") == "same_session_self_review";
    let known = |value: Value| json!({"state": "known", "value": value});
    let unknown = json!({"state": "unknown"});
    let refused = |flag: &str, given: &str, allowed: &str| {
        Failure::new(
            ErrorCode::InvalidInput,
            format!("--{flag} takes {allowed}, not {given:?}."),
        )
        .at(format!("--{flag}"))
    };
    match shortcut.values.get("work_kind").map(String::as_str) {
        Some("unknown") => context["work_kind"] = unknown.clone(),
        Some(
            kind @ ("self_review"
            | "independent_interpretation"
            | "rerun"
            | "independent_method_validation"),
        ) => context["work_kind"] = known(json!(kind)),
        Some(other) => {
            return Err(refused(
                "work-kind",
                other,
                "self_review, independent_interpretation, rerun, independent_method_validation or unknown",
            ));
        }
        None if self_review => context["work_kind"] = known(json!("self_review")),
        None => {}
    }
    match shortcut.lists.get("prior_involvement").map(Vec::as_slice) {
        Some([only]) if only == "unknown" => context["prior_involvement"] = unknown.clone(),
        Some([only]) if only == "none" => context["prior_involvement"] = known(json!([])),
        Some(parts) => context["prior_involvement"] = known(json!(parts)),
        None if self_review => {
            context["prior_involvement"] =
                known(json!(["Recorded the reviewed subject in the same session"]));
        }
        None => {}
    }
    match shortcut
        .values
        .get("read_other_reviews")
        .map(String::as_str)
    {
        Some("yes") => context["read_other_reviews"] = known(json!(true)),
        Some("no") => context["read_other_reviews"] = known(json!(false)),
        Some("unknown") => context["read_other_reviews"] = unknown,
        Some(other) => return Err(refused("read-other-reviews", other, "yes, no or unknown")),
        None if self_review => {
            let subject_id = subject.header.id.to_string();
            let reviewed = at.state.records_of_kind(Kind::Review).any(|review| {
                review.body["subject_ref"]["id"].as_str() == Some(subject_id.as_str())
                    || review.body["content"]["subject_ref"]["id"].as_str()
                        == Some(subject_id.as_str())
            });
            context["read_other_reviews"] = if reviewed {
                unknown
            } else {
                known(json!(false))
            };
        }
        None => {}
    }
    Ok(())
}

/// `assessment supersede`: the replacement weighs the superseded
/// assessment's subject, at its current revision.
fn superseded_subject(
    state: &investigation_core::state::State,
    assessment: &Value,
) -> Result<Value, Failure> {
    let subject = assessment["id"]
        .as_str()
        .and_then(|id| id.parse::<Id>().ok())
        .and_then(|id| state.current(id))
        .and_then(|record| {
            record.body["subject_ref"]["id"]
                .as_str()?
                .parse::<Id>()
                .ok()
        })
        .and_then(|id| state.current(id))
        .ok_or_else(|| {
            Failure::new(
                ErrorCode::InvalidInput,
                "The assessment's subject is not in this case; weigh it with assessment add.",
            )
            .at("ASSESS_ID")
        })?;
    Ok(json!(subject.reference()))
}

/// The preconditions of `conclusion validate` on a review an earlier line
/// of the same batch submits (bn-1ane): that review's read set and the
/// conclusion, as validation checks them.
pub(crate) fn same_batch_validation_preconditions(
    store: &mut Store,
    case: Id,
    validate: &Value,
    review: &Value,
) -> Result<Vec<investigation_core::command::RevisionRef>, Failure> {
    let replay = store.case(case)?;
    let state = &replay.state;
    let Some(conclusion) = serde_json::from_value::<investigation_core::command::RevisionRef>(
        validate["conclusion_ref"].clone(),
    )
    .ok()
    .and_then(|reference| state.current(reference.id)) else {
        return Ok(Vec::new());
    };
    let read_set: Vec<investigation_core::command::RevisionRef> =
        serde_json::from_value(review["read_set"].clone()).unwrap_or_default();
    Ok(investigation_core::review_ops::read_set_preconditions(
        state, conclusion, &read_set,
    ))
}

fn review_preconditions(
    state: &investigation_core::state::State,
    operation: &str,
    payload: &Value,
) -> Vec<investigation_core::command::RevisionRef> {
    use investigation_core::review_ops;
    let current = |field: &str| {
        let reference: investigation_core::command::RevisionRef =
            serde_json::from_value(payload.get(field)?.clone()).ok()?;
        state
            .current(reference.id)
            .filter(|record| record.header.revision.0 == reference.revision)
    };
    match operation {
        "conclusion.request_review" => current("conclusion_ref")
            .and_then(|record| review_ops::request_review_preconditions(state, record).ok())
            .unwrap_or_default(),
        "conclusion.validate" => {
            let (Some(conclusion), Some(review)) =
                (current("conclusion_ref"), current("review_ref"))
            else {
                return Vec::new();
            };
            serde_json::from_value::<review_ops::ValidationReviewBody>(review.body.clone())
                .map(|body| {
                    review_ops::validate_preconditions(
                        state,
                        conclusion,
                        &body,
                        Some(review.reference()),
                    )
                })
                .unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// The expectations `--rival-expectation` takes, as recorded.
const EXPECTATIONS: [&str; 4] = [
    "more_expected",
    "equally_expected",
    "less_expected",
    "not_assessed",
];

/// One `--rival-expectation HYP:EXPECTATION:REASON` (bn-1vsc): the rival by
/// ID, prefix or batch `@item`, the expectation, and the reason, which may
/// hold colons.
fn rival_expectation(at: &Refs<'_>, text: &str) -> Result<Value, Failure> {
    let refuse = |message: String| {
        Err(Failure::new(ErrorCode::InvalidInput, message).at("--rival-expectation"))
    };
    let mut parts = text.splitn(3, ':');
    let (Some(rival), Some(expectation), Some(reason)) = (parts.next(), parts.next(), parts.next())
    else {
        return refuse(format!(
            "--rival-expectation {text:?} needs HYP:EXPECTATION:REASON, for example \
             hyp-2pi:less_expected:'The log names the disk, not the network'."
        ));
    };
    let expectation = expectation.trim();
    if !EXPECTATIONS.contains(&expectation) {
        return refuse(format!(
            "{expectation:?} is not an expectation. --rival-expectation takes {}.",
            EXPECTATIONS.join(", ")
        ));
    }
    if reason.trim().is_empty() {
        return refuse(format!(
            "--rival-expectation {text:?} names no reason; give why, or not_assessed with why it \
             was not judged."
        ));
    }
    Ok(json!({
        "rival_ref": at.resolve(rival.trim(), Some(Kind::Hypothesis), "--rival-expectation")?,
        "expectation": expectation,
        "rationale": reason.trim(),
    }))
}

/// A refused assessment that does not compare every live rival names them,
/// each with the `--rival-expectation` that answers it (bn-1vsc).
fn rival_repair(
    store: &mut Store,
    envelope: &Value,
    detail: &mut investigation_core::wire::ErrorDetail,
) {
    if detail.code != ErrorCode::GateFailed
        || !detail
            .path
            .as_deref()
            .is_some_and(|path| path.ends_with("/rival_expectations"))
    {
        return;
    }
    let Some(missing) = detail.expected.as_ref().and_then(Value::as_array) else {
        return;
    };
    let state = envelope["case_id"]
        .as_str()
        .and_then(|case| case.parse::<Id>().ok())
        .and_then(|case| store.case(case).ok());
    let lines: Vec<String> = missing
        .iter()
        .filter_map(|expected| expected["rival_ref"]["id"].as_str())
        .map(|id| {
            let title = state
                .as_ref()
                .and_then(|replay| replay.state.current(id.parse().ok()?))
                .and_then(|record| record.body["statement"].as_str().map(str::to_owned))
                .map(|statement| format!(" ({statement:?})"))
                .unwrap_or_default();
            format!("--rival-expectation {id}:not_assessed:'WHY'{title}")
        })
        .collect();
    if lines.is_empty() {
        return;
    }
    detail.message.push_str(&format!(
        " Live rivals not compared: give one --rival-expectation HYP:EXPECTATION:REASON for each \
         (EXPECTATION is {}): {}.",
        EXPECTATIONS.join(", "),
        lines.join("; ")
    ));
}

/// The measured-threshold flags and the operator each one names (bn-2908).
const OPERATOR_FLAGS: [(&str, &str); 5] = [
    ("less-than", "less_than"),
    ("at-most", "at_most"),
    ("equal", "equal"),
    ("at-least", "at_least"),
    ("greater-than", "greater_than"),
];

/// The criterion's threshold: `--threshold` (words or JSON), or one of
/// `--at-most N`, `--at-least N`, `--less-than N`, `--greater-than N`,
/// `--equal N` with `--unit` as a measured threshold (bn-2908).
fn criterion_threshold(shortcut: &ParsedShortcut) -> Result<Value, Failure> {
    let given: Vec<(&str, &str, &String)> = OPERATOR_FLAGS
        .iter()
        .filter_map(|(flag, operator)| {
            shortcut
                .values
                .get(*flag)
                .map(|number| (*flag, *operator, number))
        })
        .collect();
    let text = shortcut.values.get("threshold").map(String::as_str);
    let Some(&(flag, operator, number)) = given.first() else {
        return threshold(text);
    };
    if given.len() > 1 {
        let names: Vec<String> = given.iter().map(|(flag, ..)| format!("--{flag}")).collect();
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "{} each set the measured threshold; keep one. A criterion has one operator: \
                 --at-most N means no more than N, --at-least N no less than N.",
                names.join(" and ")
            ),
        )
        .at(format!("--{flag}")));
    }
    if text.is_some() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "--{flag} and --threshold both set the threshold; keep one. For a measured \
                 threshold use --{flag} N --unit UNIT alone; for one in words use --threshold 'TEXT' alone."
            ),
        )
        .at("--threshold"));
    }
    let Some(unit) = shortcut.values.get("unit").map(|unit| unit.trim()) else {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "--{flag} {number} is a measured threshold and needs its unit. Add --unit UNIT \
                 (us, ms, %); the unit is the criterion's, and a measurement is compared in it."
            ),
        )
        .at("--unit"));
    };
    if unit.is_empty() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--unit is empty; name the unit (us, ms, %).",
        )
        .at("--unit"));
    }
    let number = number.trim();
    if serde_json::from_value::<investigation_core::input::DecimalString>(json!(number)).is_err() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "--{flag} {number:?} is not a plain decimal number. Give digits with an optional \
                 point and sign (20, 0.5, -3), and the unit in --unit; no unit, thousands \
                 separator or exponent in the number."
            ),
        )
        .at(format!("--{flag}")));
    }
    Ok(json!({"kind":"measured","operator":operator,"value":{"decimal":number,"unit":unit}}))
}

/// `--threshold` (bn-2ycn): a JSON object as given, or plain text as a
/// qualitative threshold, the requirement in words.
fn threshold(given: Option<&str>) -> Result<Value, Failure> {
    let Some(given) = given.map(str::trim) else {
        return Ok(Value::Null);
    };
    if given.starts_with('{') {
        return serde_json::from_str(given).map_err(|error| {
            Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "--threshold starts with {{ but is not valid JSON ({error}). Give the \
                     requirement in words, or a measured threshold as JSON."
                ),
            )
            .at("--threshold")
        });
    }
    if given.is_empty() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--threshold is empty; give the requirement in words.",
        )
        .at("--threshold"));
    }
    Ok(json!({"kind": "qualitative", "requirement": given}))
}

/// A hard criterion refused for a missing threshold names `--threshold`
/// (bn-2ycn).
fn threshold_repair(detail: &mut investigation_core::wire::ErrorDetail) {
    if detail
        .path
        .as_deref()
        .is_some_and(|path| path.ends_with("/payload/threshold"))
        && detail
            .message
            .contains("hard criterion requires a checkable threshold")
        && !detail.message.contains("--threshold")
    {
        detail.message.push_str(
            " Pass --threshold 'WHAT AN OPTION MUST MEET', in words, or a measured threshold: \
             --at-most 10 --unit min (also --at-least, --less-than, --greater-than, --equal).",
        );
    }
}

/// A close that needs its retrospective account (bn-3suf): name the flags.
/// Only a case that is not material may waive it (bn-1ane): a material
/// case's refusal does not offer the waiver.
fn retrospective_repair(detail: &mut investigation_core::wire::ErrorDetail) {
    if detail
        .path
        .as_deref()
        .is_some_and(|path| path.ends_with("/payload/retrospective_ref"))
        && !detail.message.contains("--retrospective-ref")
    {
        if detail.code == ErrorCode::RetrospectiveRequired {
            detail.message.push_str(
                " With case close, pass --retrospective-ref RETRO_ID: take the draft with \
                 retrospective draft, then record the account with retrospective record.",
            );
        } else {
            detail.message.push_str(
                " With case close, pass --retrospective-ref RETRO_ID (record the account from \
                 retrospective draft first), or --retrospective-waived 'WHY': this case has no \
                 material work, so it may waive the account.",
            );
        }
    }
}

/// A supporting review that leaves an open objection unanswered (bn-3suf):
/// name the `review submit` flag that cites each one.
fn answers_repair(detail: &mut investigation_core::wire::ErrorDetail) {
    if !detail
        .path
        .as_deref()
        .is_some_and(|path| path.ends_with("/payload/objection_refs"))
        || detail.message.contains("--answers")
    {
        return;
    }
    let open: Vec<String> = detail
        .actual
        .as_ref()
        .and_then(|actual| actual["open_objections"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|open| open["objection_ref"]["id"].as_str())
        .map(|id| format!("--answers {id}"))
        .collect();
    if !open.is_empty() {
        detail.message.push_str(&format!(
            " With review submit, cite each one it answers: {}.",
            open.join(" ")
        ));
    }
}

/// The `absence` block of `assessment add` from its plain flags (bn-qjv7), or
/// `None` when none is given. The attempts are the evidence, a control is an
/// opportunity record that is not one of them, and what was not covered is the
/// block's stated limit. All the parts are asked for at once here, so that a
/// missing one is a usage error and not an inconclusive record.
fn absence_block(
    at: &Refs,
    shortcut: &ParsedShortcut,
    evidence: &Value,
) -> Result<Option<Value>, Failure> {
    let text = |key: &str| shortcut.values.get(key);
    let controlled = shortcut.lists.contains_key("control");
    let (signal, reason, limit) = (text("looked_for"), text("no_control"), text("not_covered"));
    if signal.is_none() && reason.is_none() && limit.is_none() && !controlled {
        return Ok(None);
    }
    let refuse =
        |message: String, flag: &str| Err(Failure::new(ErrorCode::InvalidInput, message).at(flag));
    let mut missing = Vec::new();
    if signal.is_none() {
        missing.push("--looked-for TEXT (what a hit would have looked like)");
    }
    if !controlled && reason.is_none() {
        missing.push("--control OBS_ID (a result where the same test did show it) or --no-control TEXT (why none was possible)");
    }
    if limit.is_none() {
        missing.push("--not-covered TEXT (what was not tried)");
    }
    if !missing.is_empty() {
        return refuse(
            format!(
                "An assessment that nothing was found also needs {}.",
                missing.join("; ")
            ),
            "--looked-for",
        );
    }
    if controlled && reason.is_some() {
        return refuse(
            "--control names a result that shows the test could succeed; --no-control says why there is none. Give one.".to_owned(),
            "--no-control",
        );
    }
    let mut absence = json!({"expected_signal": signal, "detection_limit": limit});
    if let Some(reason) = reason {
        absence["justified_equivalent"] = json!(reason);
    }
    if controlled {
        let controls = at.many("control", Some(Kind::Observation))?;
        if let Some(attempt) = controls.iter().find(|control| {
            evidence
                .as_array()
                .into_iter()
                .flatten()
                .any(|attempt| attempt == *control)
        }) {
            return refuse(
                format!(
                    "{} is given as an attempt (--evidence) and as the control. A control is another result, where the same test did show what was looked for. If there is none, say why with --no-control.",
                    attempt["id"].as_str().unwrap_or("One observation")
                ),
                "--control",
            );
        }
        absence["opportunity"] = json!({
            "description": "A result where the same test did show what was looked for.",
            "refs": controls,
        });
    }
    Ok(Some(absence))
}

/// `base` with each caveat appended, joined by "; "; none when both are empty.
fn with_caveats(base: Option<String>, caveats: &[String]) -> Option<String> {
    let parts: Vec<&str> = base
        .iter()
        .map(String::as_str)
        .chain(caveats.iter().map(String::as_str))
        .filter(|part| !part.trim().is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// `--lines 9,14` and `--lines 2-5,7-10` are sugar for repeating `--lines`
/// once per element (bn-jps1): split each comma list into its elements, in
/// order, so the rest of the command sees exactly the repeated-flag form. A
/// list with an empty element is left whole, and `observation_passages`
/// refuses it with a message.
fn split_lines_lists(
    lists: &mut BTreeMap<String, Vec<String>>,
    positions: &mut BTreeMap<String, Vec<usize>>,
) {
    let Some(given) = lists.get("lines") else {
        return;
    };
    let at = positions.get("lines").cloned().unwrap_or_default();
    let (mut split, mut split_at) = (Vec::new(), Vec::new());
    for (index, item) in given.iter().enumerate() {
        let position = at.get(index).copied().unwrap_or_default();
        let parts: Vec<&str> = item.split(',').collect();
        if parts.len() > 1 && parts.iter().all(|part| !part.trim().is_empty()) {
            for part in parts {
                split.push(part.trim().to_owned());
                split_at.push(position);
            }
        } else {
            split.push(item.clone());
            split_at.push(position);
        }
    }
    lists.insert("lines".to_owned(), split);
    if positions.contains_key("lines") {
        positions.insert("lines".to_owned(), split_at);
    }
}

/// One quoted passage an observation shortcut records: its exact quote and,
/// with `--lines`, the lines it was read from.
struct Passage {
    quote: String,
    lines: Option<(u64, u64)>,
}

fn several_quotes_need_lines() -> Failure {
    Failure::new(
        ErrorCode::InvalidInput,
        "Several --quote need --lines to place them: give one --lines per passage, in order, and --quote within one of them or once per --lines.",
    )
    .at("--quote")
}

/// The exact quoted passages of an observation (bn-1a7q, ADR 0034): with
/// `--lines N[-M]`, the text of those lines of `source`'s decoded
/// derivative, read through the verified evidence path, so the agent need
/// not copy it; `--quote` alone, or within those lines; else `statement`.
/// The basis records each as the same text quote a copied one makes.
///
/// `--lines` repeats: each range is its own passage, in the order given
/// (ADR 0034). Overlapping ranges are refused, and so is a range that does
/// not read, before anything is written. One `--quote` must lie within
/// exactly one range; several are matched to the ranges in order.
///
/// With `--lines`, the lines read are returned too (bn-1sob): the basis
/// selects them, so the core verifies each quote within its lines and a
/// line that repeats elsewhere in the source is still placed and verified.
fn observation_passages(
    store: &Store,
    replay: &investigation_store::journal::CaseReplay,
    shortcut: &ParsedShortcut,
    source: &str,
    statement: &str,
) -> Result<Vec<Passage>, Failure> {
    let quotes = shortcut.lists.get("quote").cloned().unwrap_or_default();
    let given = shortcut.lists.get("lines").cloned().unwrap_or_default();
    if given.is_empty() {
        if quotes.len() > 1 {
            return Err(several_quotes_need_lines());
        }
        return Ok(vec![Passage {
            quote: quotes
                .first()
                .cloned()
                .unwrap_or_else(|| statement.to_owned()),
            lines: None,
        }]);
    }
    let range = crate::source_text::parse_line_span;
    let mut read: Vec<((u64, u64), String)> = Vec::new();
    for lines in &given {
        // A comma list was split into one --lines each when parsed
        // (bn-jps1); what is left with a comma has an empty element.
        if lines.contains(',') {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "--lines {lines:?} has an empty element: give lines or ranges separated by single commas, for example --lines 9,14 or --lines 2-5,7-10."
                ),
            )
            .at("--lines"));
        }
        let Some((start, end)) = range(lines) else {
            let reversed = lines
                .split_once(['-', ':'])
                .and_then(|(a, b)| {
                    Some((a.trim().parse::<u64>().ok()?, b.trim().parse::<u64>().ok()?))
                })
                .is_some_and(|(a, b)| a >= 1 && b < a);
            let hint = if reversed {
                " The range is reversed: write the smaller line first."
            } else {
                ""
            };
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!("--lines takes a line N or a range N-M (or N:M) of the source, 1-based, for example --lines 12 or --lines 12-14, or a comma list such as --lines 9,14; got {lines:?}.{hint}"),
            )
            .at("--lines"));
        };
        read.push(((start, end), String::new()));
    }
    // Overlapping ranges cite a line twice (ADR 0034).
    for (at, ((start, end), _)) in read.iter().enumerate() {
        if let Some(((other_start, other_end), _)) = read[..at]
            .iter()
            .find(|((other_start, other_end), _)| start <= other_end && other_start <= end)
        {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "--lines {other_start}-{other_end} and --lines {start}-{end} overlap: give each line once. Merge them into one range (--lines {}-{}), or split them so no line is in both.",
                    other_start.min(start),
                    other_end.max(end)
                ),
            )
            .at("--lines"));
        }
    }
    let artifact = resolve_text_artifact(source, &replay.state)?;
    let record = replay
        .state
        .current(artifact)
        .expect("resolved current artifact");
    for ((start, end), text) in &mut read {
        let (start, end) = (*start, *end);
        let excerpt = store
            .evidence_read(
                replay,
                record,
                crate::source_text::lines(record, start, end),
            )
            .map_err(|mut failure| {
                if failure.error.path.as_deref() == Some("/basis/selector") {
                    failure.error.path = Some("--lines".to_owned());
                    if failure.error.message.contains("is past the end") {
                        failure.error.message =
                            format!("{} (in source {source})", failure.error.message);
                    }
                }
                failure
            })?;
        let investigation_store::store::evidence_read::Excerpt::Text { text: lines, .. } =
            excerpt.excerpt
        else {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "--lines reads a text source; this source has no decoded text. Pass --quote instead.",
            )
            .at("--lines"));
        };
        let lines = lines.trim_end_matches(['\n', '\r']).to_owned();
        if lines.trim().is_empty() {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "Lines {start}-{end} of the source are blank; name the lines that hold the text."
                ),
            )
            .at("--lines"));
        }
        *text = lines;
    }
    let not_within = |(start, end): (u64, u64)| {
        Failure::new(
            ErrorCode::InvalidInput,
            format!("--quote is not within lines {start}-{end}. Drop --quote to record the whole lines, or name the lines that hold it."),
        )
        .at("--quote")
    };
    let mut passages: Vec<Passage> = read
        .iter()
        .map(|(lines, text)| Passage {
            quote: text.clone(),
            lines: Some(*lines),
        })
        .collect();
    match quotes.as_slice() {
        [] => {}
        // One quote per range, in order.
        many if many.len() == read.len() => {
            for (passage, (quote, (lines, text))) in passages.iter_mut().zip(many.iter().zip(&read))
            {
                if !text.contains(quote.as_str()) {
                    return Err(not_within(*lines));
                }
                passage.quote = quote.clone();
            }
        }
        // One quote within exactly one of several ranges.
        [quote] => {
            let within: Vec<usize> = read
                .iter()
                .enumerate()
                .filter(|(_, (_, text))| text.contains(quote.as_str()))
                .map(|(at, _)| at)
                .collect();
            match within.as_slice() {
                [at] => passages[*at].quote = quote.clone(),
                [] => {
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        "--quote is not within any of the --lines given. Drop --quote to record the whole lines, or name the lines that hold it.",
                    )
                    .at("--quote"));
                }
                _ => {
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        "--quote is within more than one of the --lines given. Give one --quote per --lines, in the same order, so each quote has its range.",
                    )
                    .at("--quote"));
                }
            }
        }
        _ => {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "{} --quote for {} --lines: give one --quote within one range, or one --quote per --lines in the same order.",
                    quotes.len(),
                    read.len()
                ),
            )
            .at("--quote"));
        }
    }
    Ok(passages)
}

/// `--keeps-open HYP`, each with the `--open-reason TEXT` after it
/// (bn-39v3), as `kept_open` entries; `None` when neither flag is given.
fn kept_open(at: &Refs<'_>, shortcut: &ParsedShortcut) -> Result<Option<Vec<Value>>, Failure> {
    if !shortcut.lists.contains_key("keeps_open") && !shortcut.lists.contains_key("open_reason") {
        return Ok(None);
    }
    let rivals = at.many("keeps_open", Some(Kind::Hypothesis))?;
    let rival_at = shortcut
        .positions
        .get("keeps_open")
        .cloned()
        .unwrap_or_default();
    let reasons = at.texts("open_reason");
    let reason_at = shortcut
        .positions
        .get("open_reason")
        .cloned()
        .unwrap_or_default();
    let mut paired: Vec<Option<String>> = vec![None; rivals.len()];
    for (reason, position) in reasons.into_iter().zip(reason_at) {
        let Some(owner) = rival_at.iter().rposition(|rival| *rival < position) else {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "--open-reason says why the --keeps-open rival before it stays open; put it after a --keeps-open.",
            )
            .at("--open-reason"));
        };
        if paired[owner].replace(reason).is_some() {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "Give one --open-reason for each --keeps-open, right after it.",
            )
            .at("--open-reason"));
        }
    }
    rivals
        .into_iter()
        .zip(paired)
        .map(|(rival, reason)| {
            let reason = reason.ok_or_else(|| {
                Failure::new(
                    ErrorCode::InvalidInput,
                    "Say why each --keeps-open rival stays open: add --open-reason TEXT right after it.",
                )
                .at("--keeps-open")
            })?;
            Ok(json!({"hypothesis_ref": rival, "reason": reason}))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// A conclusion's caveats: each `--caveat`, then `--limitations`, the
/// observation flag agents also pass to conclusions (bn-2kek): a JSON array
/// of strings, or one text.
/// What an amend added to and removed from each list of a conclusion, by
/// the record IDs a list cites (a repeated ID at a new revision is no
/// change) and by the words of `would_change` (bn-rhu0).
fn list_changes(before: &Value, after: &Value) -> Vec<String> {
    let names = |body: &Value, key: &str| -> Vec<String> {
        body[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| match item {
                Value::String(text) => Some(format!(
                    "\"{}\"",
                    investigation_core::authored_text::display_title(text, 80)
                )),
                other => other["id"]
                    .as_str()
                    .or_else(|| other["hypothesis_ref"]["id"].as_str())
                    .map(str::to_owned),
            })
            .collect()
    };
    let mut lines = Vec::new();
    for (key, label) in [
        ("support_refs", "support"),
        ("contradiction_refs", "contradiction"),
        ("confirmed_refs", "confirms"),
        ("ruled_out_refs", "rules out"),
        ("kept_open", "keeps open"),
        ("would_change", "would change"),
    ] {
        let (old, new) = (names(before, key), names(after, key));
        let added: Vec<&String> = new.iter().filter(|name| !old.contains(name)).collect();
        let removed: Vec<&String> = old.iter().filter(|name| !new.contains(name)).collect();
        let join = |names: Vec<&String>| {
            names
                .into_iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut parts = Vec::new();
        if !added.is_empty() {
            parts.push(format!("added {}", join(added)));
        }
        if !removed.is_empty() {
            parts.push(format!("removed {}", join(removed)));
        }
        if !parts.is_empty() {
            lines.push(format!("{label} {}", parts.join(", ")));
        }
    }
    lines
}

fn caveats(shortcut: &ParsedShortcut) -> Vec<String> {
    let mut caveats = shortcut.lists.get("caveat").cloned().unwrap_or_default();
    if let Some(given) = shortcut.values.get("limitations") {
        match serde_json::from_str::<Vec<String>>(given) {
            Ok(items) => caveats.extend(items),
            Err(_) => caveats.push(given.clone()),
        }
    }
    caveats.retain(|caveat| !caveat.trim().is_empty());
    caveats
}

/// The basis of a text observation that quotes `passages` from `source`:
/// the first over the whole text, or, with its lines, over those lines of it
/// (bn-1sob), so the quote is verified where the caller placed it; each
/// further passage, over its own lines, in `more_quotes` (ADR 0034).
fn source_basis(
    state: &investigation_core::state::State,
    source: &str,
    passages: &[Passage],
) -> Result<Value, Failure> {
    let source_id = resolve_text_artifact(source, state)?;
    let record = state.current(source_id).expect("resolved current artifact");
    let artifact = artifact_body(record)?;
    let digest = artifact.digest.ok_or_else(|| {
        Failure::new(
            ErrorCode::GateFailed,
            "The selected decoded text Artifact has no digest; choose a retained derivative.",
        )
        .at("--source")
    })?;
    let selector = |lines: Option<(u64, u64)>| match lines {
        Some((start, end)) => {
            json!(crate::source_text::lines(record, start, end).selector)
        }
        None => json!({"type":"whole"}),
    };
    let (first, more) = passages.split_first().expect("one passage at least");
    let mut basis = json!({"kind":"source","artifact_ref":{"id":source_id,"revision":record.header.revision.0},
        "selector":{"schema_version":"inv.selector.v1","artifact_digest":digest,"selector":selector(first.lines)},
        "text_quote":{"exact":first.quote,"prefix":null,"suffix":null}});
    if !more.is_empty() {
        basis["more_quotes"] = more
            .iter()
            .map(|passage| {
                json!({
                    "selector":{"schema_version":"inv.selector.v1","artifact_digest":digest,
                        "selector":selector(passage.lines)},
                    "text_quote":{"exact":passage.quote,"prefix":null,"suffix":null},
                })
            })
            .collect();
    }
    Ok(basis)
}

/// The current basis of an Observation as a request that keeps every
/// passage (ADR 0034): the stored selectors and quotes without the states
/// the core recorded, on the current revision of the cited artifact.
fn kept_basis(state: &investigation_core::state::State, stored: &Value) -> Result<Value, Failure> {
    let unreadable = || {
        Failure::new(
            ErrorCode::IntegrityFailure,
            "The current observation's basis cannot be read back as a request.",
        )
    };
    let id: Id = stored["artifact_ref"]["id"]
        .as_str()
        .and_then(|id| id.parse().ok())
        .ok_or_else(unreadable)?;
    let artifact = state.current(id).ok_or_else(unreadable)?;
    let request = |passage: &Value| {
        let selector = &passage["selector"];
        let quote = &passage["text_quote"];
        json!({
            "selector":{"schema_version":selector["schema_version"],
                "artifact_digest":selector["artifact_digest"],"selector":selector["selector"]},
            "text_quote":{"exact":quote["exact"],"prefix":quote["prefix"],"suffix":quote["suffix"]},
        })
    };
    let mut basis = request(stored);
    basis["kind"] = json!("source");
    basis["artifact_ref"] = json!({"id": id, "revision": artifact.header.revision.0});
    basis["more_quotes"] = stored["more_quotes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(request)
        .collect();
    Ok(basis)
}

/// What an earlier commit of `command_id` created and revised, so a retry
/// sends the same request; nothing when the ID was generated just now.
pub(crate) fn earlier_commit(
    store: &mut Store,
    actor: &Actor,
    command_id: &str,
    generated: bool,
) -> Result<Earlier, Failure> {
    let mut earlier = Earlier::default();
    if !generated
        && let investigation_store::store::ReceiptLookup::Found { receipt } =
            store.receipt(actor, command_id)?
    {
        earlier.created = receipt.created.iter().map(|change| change.id).collect();
        earlier.updated = receipt
            .updated
            .iter()
            .map(|change| (change.id, change.revision.saturating_sub(1).max(1)))
            .collect();
        // One commit is one event, so it read the head just before its own.
        earlier.read_sequence = receipt.snapshot.sequence.checked_sub(1);
    }
    Ok(earlier)
}

/// The items of a batch (bn-2kek) that later lines refer to as `@LABEL` or
/// `@N`: each one's client reference and record kind.
#[derive(Default)]
pub(crate) struct BatchRefs {
    pub(crate) labels: std::cell::RefCell<BTreeMap<String, (String, Kind)>>,
    /// Labels of earlier batches in the case (bn-1a7q), each the item its
    /// latest batch created: a later batch names it as `@LABEL` too.
    pub(crate) committed: BTreeMap<String, Id>,
    /// Whether an earlier line already records the case question.
    pub(crate) question_queued: std::cell::Cell<bool>,
    /// Whether an earlier line reopens the case (bn-3n76): a later
    /// `hypothesis add` then writes to an open case.
    pub(crate) reopened: std::cell::Cell<bool>,
    /// Each committed record an earlier line revises, with the revision it
    /// has after that line (bn-151c): a later line reads it there.
    pub(crate) revised: std::cell::RefCell<BTreeMap<Id, u64>>,
    /// The batch's actor; a single command selects its own.
    pub(crate) actor: Option<Actor>,
    /// Each objection an earlier line raises (bn-185e): the name a later
    /// line gives it (`@LABEL` or `@N`), its client reference and payload.
    pub(crate) raised: std::cell::RefCell<Vec<(String, String, Value)>>,
    /// Each comparison an earlier line adds (ADR 0038): its client reference
    /// with the option and criterion it compares, so a later proposal of that
    /// option cites it by default.
    pub(crate) compared: std::cell::RefCell<Vec<(String, Value, Value)>>,
    /// Options of this batch that the line being built proposes (bn-3sjq),
    /// each with the eligibility reason: the batch writes the option
    /// `eligible` where an earlier line creates it, since a disposition
    /// cannot name an option its own transaction creates.
    pub(crate) eligible: std::cell::RefCell<BTreeMap<String, String>>,
    /// Each measurement an earlier line records (bn-16w0): its client
    /// reference with the decimal and unit, so a later `option compare
    /// --measured-by @LABEL` reads the number.
    pub(crate) measured: std::cell::RefCell<BTreeMap<String, (String, String)>>,
    /// Each criterion an earlier line defines: its client reference and
    /// payload, so a measured comparison reads its unit and threshold.
    pub(crate) criteria: std::cell::RefCell<BTreeMap<String, Value>>,
}

/// The committed record `operation` revises and the revision it then has,
/// as `payload` names it: a later batch line reads that revision (bn-151c).
pub(crate) fn revised_target(operation: &str, payload: &Value) -> Option<(Id, u64)> {
    if !REVISES.contains(&operation) {
        return None;
    }
    // A measurement's assessment revises the Observation it judges.
    let noun = match operation.split('.').next()? {
        "measurement" => "observation",
        noun => noun,
    };
    let target = payload.get(format!("{noun}_ref"))?;
    let id = target.get("id")?.as_str()?.parse::<Id>().ok()?;
    let revision = target.get("revision")?.as_u64()?;
    Some((id, revision + 1))
}

/// The labels of the case's batches, each the item its latest batch created
/// under it (bn-1a7q): `o1:` in a batch is the client_ref `batch-o1`. A
/// batch's `s1: source add FILE` line commits on its own, its Source's
/// change named `batch-s1` too (bn-b1ei), so the label stays bound when the
/// rest of that batch is refused.
pub(crate) fn case_labels(
    replay: &investigation_store::journal::CaseReplay,
) -> BTreeMap<String, Id> {
    let mut labels = BTreeMap::new();
    for verified in &replay.events {
        for change in &verified.event.accepted.created {
            if let Some(label) = change
                .client_ref
                .as_deref()
                .and_then(|client_ref| client_ref.strip_prefix("batch-"))
                && !label.starts_with("line-")
            {
                labels.insert(label.to_owned(), change.id);
            }
        }
    }
    labels
}

/// Whether `source` of `case` retains the bytes of the file `given` names: a
/// resent batch line that adds the same file under the same label is that
/// Source (bn-b1ei). A file that cannot be read or is outside the import
/// roots is not; ingest then refuses it with its own message.
pub(crate) fn source_holds_file(
    store: &mut Store,
    case: investigation_core::identity::Id,
    source: investigation_core::identity::Id,
    given: &str,
) -> Result<bool, Failure> {
    let Ok(path) =
        crate::first_use::check_attachment(store.workspace(), std::path::Path::new(given), None)
    else {
        return Ok(false);
    };
    let Some(digest) = file_digest(&path) else {
        return Ok(false);
    };
    let replay = store.case(case)?;
    let source = source.to_string();
    Ok(replay
        .state
        .records()
        .filter(|record| record.header.id.kind() == Kind::Artifact)
        .any(|record| {
            record.body.get("digest").and_then(Value::as_str) == Some(digest.as_str())
                && record.body.pointer("/source/id").and_then(Value::as_str)
                    == Some(source.as_str())
        }))
}

/// The status a `conclusion.disposition` command writes, by its command
/// word: `supersede` writes `superseded`, `retract` writes `retracted`
/// (bn-3o68). `None` for any other path.
pub(crate) fn disposition_status(path: &[impl AsRef<str>]) -> Option<&'static str> {
    match path
        .iter()
        .map(AsRef::as_ref)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["conclusion", "supersede"] => Some("superseded"),
        ["conclusion", "retract"] => Some("retracted"),
        _ => None,
    }
}

/// Operations that revise a record they read from the case: their target
/// must be committed, not an item of the same batch.
pub(crate) const REVISES: &[&str] = &[
    "observation.correct",
    "observation.retract",
    "measurement.assess",
    "hypothesis.amend",
    "hypothesis.disposition",
    "option.amend",
    "option.disposition",
    "assessment.retract",
    "conclusion.amend",
    "comparison.revise",
    "conclusion.request_review",
    "conclusion.validate",
    "conclusion.disposition",
    "decision.accept",
    "source.withdraw",
    "question.resolve",
    "objection.resolve",
    "objection.withdraw",
    "assessment.supersede",
];

/// What an earlier commit of the same command ID created and revised.
#[derive(Default)]
pub(crate) struct Earlier {
    created: Vec<Id>,
    /// Each revised record with the revision it had before that commit.
    updated: std::collections::BTreeMap<Id, u64>,
    /// The snapshot sequence that commit read: a payload bound to the head
    /// (`retrospective record`) is rebuilt there, so a resend after later
    /// commits sends the same request (bn-11k5).
    read_sequence: Option<u64>,
}

/// `id` at its current revision, or, for a record an earlier commit of this
/// command revised, at the revision that commit read.
fn current_ref(state: &investigation_core::state::State, id: Id, earlier: &Earlier) -> Value {
    let record = state.current(id).expect("resolved current record");
    let revision = earlier
        .updated
        .get(&id)
        .copied()
        .unwrap_or(record.header.revision.0);
    json!({"id": id, "revision": revision})
}

/// `--revises OBS_ID` (repeatable) with its one `--revision-note`: the
/// earlier observations whose claim this passage of its source revises
/// (ADR 0037). Each link carries the note; the core pins the revisions,
/// refuses a self-link, a retracted or foreign observation and a passage
/// that quotes no source.
fn set_revises(at: &Refs<'_>, shortcut: &ParsedShortcut, body: &mut Value) -> Result<(), Failure> {
    let note = shortcut.values.get("revision_note");
    if !shortcut.lists.contains_key("revises") {
        if note.is_some() {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "--revision-note says what the passage changes about the earlier claim; it needs --revises OBS_ID naming that observation.",
            )
            .at("--revision-note"));
        }
        return Ok(());
    }
    let Some(note) = note else {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--revises needs --revision-note TEXT: what this passage changes about the earlier claim (it withdraws, corrects or rescopes it).",
        )
        .at("--revision-note"));
    };
    let links: Vec<Value> = at
        .many("revises", Some(Kind::Observation))?
        .into_iter()
        .map(|target| json!({"observation_ref": target, "note": note}))
        .collect();
    body["revises"] = json!(links);
    Ok(())
}

/// The comparisons `decision propose` cites when it is given none (ADR 0038):
/// for each active criterion that applies to the chosen option, its one
/// current, non-retracted Comparison, and the comparisons of the option that
/// earlier lines of the batch add. Two current comparisons for one criterion
/// are refused, not guessed. Returns the references and the receipt note.
fn default_comparisons(
    at: &Refs<'_>,
    option: &Value,
    question: &Value,
) -> Result<(Vec<Value>, Vec<String>), Failure> {
    use investigation_core::decision_ops::{EffectiveComparison, effective_comparison_with};
    let state = at.state;
    let mut cited: Vec<(String, Value, String)> = Vec::new();
    let mut skipped = Vec::new();
    let option_id = option["id"].as_str().and_then(|id| id.parse::<Id>().ok());
    let question_id = question["id"].as_str().and_then(|id| id.parse::<Id>().ok());
    if let (Some(option_id), Some(question_id)) = (option_id, question_id) {
        let index = investigation_core::freshness::FreshnessIndex::build(state, at.case);
        for criterion in state.records_of_kind(Kind::Criterion).filter(|criterion| {
            criterion.header.case_id == at.case
                && criterion.body["lifecycle"] == json!("active")
                && criterion.body["question_ref"]["id"] == json!(question_id)
                && (criterion.body["option_refs"].is_null()
                    || criterion.body["option_refs"]
                        .as_array()
                        .is_some_and(|refs| refs.iter().any(|r| r["id"] == json!(option_id))))
        }) {
            let mut current = Vec::new();
            for record in state.records_of_kind(Kind::Comparison).filter(|record| {
                record.header.case_id == at.case
                    && record.body["option_ref"]["id"] == json!(option_id)
                    && record.body["criterion_ref"]["id"] == json!(criterion.header.id)
                    && record.body["retracted"] != json!(true)
            }) {
                match effective_comparison_with(state, &index, record) {
                    Ok(EffectiveComparison::Current) => current.push(record),
                    _ => skipped.push(record.header.id.to_string()),
                }
            }
            match current.as_slice() {
                [] => {}
                [only] => cited.push((
                    criterion.header.id.to_string(),
                    at.current(only.header.id),
                    format!(
                        "{} ({} {})",
                        only.header.id,
                        criterion.header.id,
                        only.body["outcome"].as_str().unwrap_or("recorded")
                    ),
                )),
                several => {
                    let ids: Vec<String> =
                        several.iter().map(|r| r.header.id.to_string()).collect();
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        format!(
                            "{} comparisons are current for criterion {} of the chosen option: {}. Name the one this decision rests on: --comparison {}.",
                            ids.len(),
                            criterion.header.id,
                            ids.join(", "),
                            ids[0]
                        ),
                    )
                    .at("--comparison"));
                }
            }
        }
    }
    // Comparisons an earlier line of the batch adds for this option.
    if let Some(batch) = at.batch {
        let key = |reference: &Value| {
            reference["id"]
                .as_str()
                .or_else(|| reference["client_ref"].as_str())
                .map(str::to_owned)
        };
        let wanted = key(option);
        for (client_ref, compared_option, criterion) in batch.compared.borrow().iter() {
            if wanted.is_some() && key(compared_option) == wanted {
                let criterion_key = key(criterion).unwrap_or_default();
                cited.retain(|(existing, _, _)| *existing != criterion_key);
                cited.push((
                    criterion_key,
                    json!({"client_ref": client_ref}),
                    format!("{client_ref} (added by this batch)"),
                ));
            }
        }
    }
    let mut notes = Vec::new();
    if !cited.is_empty() {
        notes.push(format!(
            "decision.comparisons_defaulted: no --comparison was given, so the proposal cites the option's current comparisons: {}. Pass --comparison ID to cite others.",
            cited.iter().map(|(_, _, line)| line.as_str()).collect::<Vec<_>>().join(", ")
        ));
    }
    if !skipped.is_empty() {
        notes.push(format!(
            "decision.comparisons_skipped: {} needs review and is not cited; comparison revise it first.",
            skipped.join(", ")
        ));
    }
    Ok((
        cited
            .into_iter()
            .map(|(_, reference, _)| reference)
            .collect(),
        notes,
    ))
}

/// Resolves the record arguments of one shortcut against the case state.
struct Refs<'a> {
    state: &'a investigation_core::state::State,
    shortcut: &'a ParsedShortcut,
    case: Id,
    /// What an earlier commit of this command ID created and revised.
    earlier: &'a Earlier,
    /// The question to record first, when `question()` found none open.
    new_question: std::cell::RefCell<Option<Value>>,
    /// The operation being built.
    operation: &'a str,
    /// The batch this write is a line of, if any.
    batch: Option<&'a BatchRefs>,
}

impl Refs<'_> {
    fn resolve(&self, selector: &str, kind: Option<Kind>, flag: &str) -> Result<Value, Failure> {
        if let Some(label) = selector.strip_prefix('@') {
            return self.batch_item(label, kind, flag);
        }
        let id = match kind {
            Some(kind) => resolve_kind_prefix(selector, self.state, kind, flag),
            None => resolve_any_subject(selector, self.state),
        }
        .map_err(|mut failure| {
            failure.error.path = Some(flag.to_owned());
            if matches!(
                failure.error.code,
                ErrorCode::InvalidInput | ErrorCode::UnknownReference
            ) && failure.error.actual.is_none()
                && let Some(batch) = self.batch
            {
                let labels = batch.labels.borrow();
                let actual_kind = labels
                    .get(selector)
                    .map(|(_, kind)| *kind)
                    .or_else(|| batch.committed.get(selector).map(|id| id.kind()));
                if actual_kind.is_some() && (kind.is_none() || actual_kind == kind) {
                    failure.error.actual = Some(json!({"batch_label": selector}));
                }
            }
            failure
        })?;
        Ok(self.current(id))
    }

    /// `id` at its current revision, or at the one an earlier line of this
    /// batch gives it (bn-151c).
    fn current(&self, id: Id) -> Value {
        match self
            .batch
            .and_then(|batch| batch.revised.borrow().get(&id).copied())
        {
            Some(revision) => json!({"id": id, "revision": revision}),
            None => current_ref(self.state, id, self.earlier),
        }
    }

    /// `@LABEL` or `@N`: an item an earlier line of the batch creates.
    fn batch_item(&self, label: &str, kind: Option<Kind>, flag: &str) -> Result<Value, Failure> {
        let Some(batch) = self.batch else {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "@{label} names an item of a batch; it works only inside investigation batch. \
                     Outside one, pass the record's ID."
                ),
            )
            .at(flag));
        };
        let labels = batch.labels.borrow();
        if !labels.contains_key(label)
            && let Some(id) = batch.committed.get(label).copied()
        {
            if let Some(kind) = kind
                && kind != id.kind()
            {
                return Err(Failure::new(
                    ErrorCode::InvalidInput,
                    format!(
                        "@{label} is {id}, a {:?}; {flag} takes a {kind:?}.",
                        id.kind()
                    ),
                )
                .at(flag));
            }
            return Ok(self.current(id));
        }
        let Some((client_ref, created)) = labels.get(label) else {
            // This batch's labels, then the case's earlier ones with their IDs.
            let numbered = |key: &str| key.chars().all(|c| c.is_ascii_digit());
            let mut known: Vec<String> = labels
                .keys()
                .filter(|key| !numbered(key))
                .map(|key| format!("@{key}"))
                .collect();
            known.extend(
                batch
                    .committed
                    .iter()
                    .filter(|(key, _)| !numbered(key) && !labels.contains_key(key.as_str()))
                    .map(|(key, id)| format!("@{key} {id}")),
            );
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "No earlier line of this batch or case is @{label}. A line refers to an item an \
                     earlier line or batch creates, by its label or line number{}.",
                    if known.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", known.join(", "))
                    }
                ),
            )
            .at(flag));
        };
        if let Some(kind) = kind
            && kind != *created
        {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!("@{label} is a {created:?}; {flag} takes a {kind:?}."),
            )
            .at(flag));
        }
        Ok(json!({ "client_ref": client_ref }))
    }

    /// Whether `id` is the shortcut's positional target.
    fn is_target(&self, id: &str) -> bool {
        shortcut_specs()
            .iter()
            .find(|spec| {
                spec.path
                    .iter()
                    .copied()
                    .eq(self.shortcut.path.iter().map(String::as_str))
            })
            .and_then(|spec| spec.arguments.iter().find(|argument| argument.id == id))
            .is_none_or(|argument| argument.positional)
    }

    fn flag_name(&self, id: &str) -> String {
        let spec = shortcut_specs().iter().find(|spec| {
            spec.path
                .iter()
                .copied()
                .eq(self.shortcut.path.iter().map(String::as_str))
        });
        let argument =
            spec.and_then(|spec| spec.arguments.iter().find(|argument| argument.id == id));
        match argument {
            Some(argument) if argument.positional => argument.value_name.to_owned(),
            Some(argument) => format!("--{}", argument.long.unwrap_or(id)),
            None => id.to_owned(),
        }
    }

    fn one(&self, id: &str, kind: Option<Kind>) -> Result<Value, Failure> {
        let selector = value(self.shortcut, id);
        let in_batch = selector.strip_prefix('@').is_some_and(|label| {
            self.batch
                .is_some_and(|batch| batch.labels.borrow().contains_key(label))
        });
        // Only the record a revision targets must be committed; a field
        // that takes a new record, such as validate's --review, may name an
        // item of the batch (bn-1ane).
        if in_batch && REVISES.contains(&self.operation) && self.is_target(id) {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "{selector} is created in this batch; {} revises a committed record. Run it \
                     after the batch, with the ID the batch receipt prints.",
                    self.operation
                ),
            )
            .at(self.flag_name(id)));
        }
        self.resolve(selector, kind, &self.flag_name(id))
    }

    fn optional(&self, id: &str, kind: Option<Kind>) -> Result<Option<Value>, Failure> {
        self.shortcut
            .values
            .get(id)
            .map(|selector| self.resolve(selector, kind, &self.flag_name(id)))
            .transpose()
    }

    fn many(&self, id: &str, kind: Option<Kind>) -> Result<Vec<Value>, Failure> {
        self.shortcut
            .lists
            .get(id)
            .into_iter()
            .flatten()
            .map(|selector| self.resolve(selector, kind, &self.flag_name(id)))
            .collect()
    }

    fn texts(&self, id: &str) -> Vec<String> {
        self.shortcut.lists.get(id).cloned().unwrap_or_default()
    }

    fn body(&self, reference: &Value) -> Value {
        reference["id"]
            .as_str()
            .and_then(|id| id.parse::<Id>().ok())
            .and_then(|id| self.state.current(id))
            .map(|record| record.body.clone())
            .unwrap_or_else(|| json!({}))
    }

    /// `Q_ID`, or the case's only open question (bn-2mp3). A retry of a
    /// resolution counts the question it resolved as still open, so it sends
    /// the same request.
    fn question_to_resolve(&self) -> Result<Value, Failure> {
        if self.shortcut.values.contains_key("question") {
            return self.one("question", Some(Kind::Question));
        }
        let open: Vec<Id> = self
            .state
            .records_of_kind(Kind::Question)
            .filter(|record| {
                record.body["disposition"] == json!("open")
                    || self.earlier.updated.contains_key(&record.header.id)
            })
            .map(|record| record.header.id)
            .collect();
        match open.as_slice() {
            [only] => Ok(self.current(*only)),
            [] => {
                let in_batch = self.batch.is_some_and(|batch| {
                    batch.question_queued.get()
                        || batch
                            .labels
                            .borrow()
                            .values()
                            .any(|(_, kind)| *kind == Kind::Question)
                });
                let message = if in_batch {
                    "The case's open question is recorded by an earlier line of this batch; \
                     question resolve revises a committed question. Run it after the batch, \
                     with the question ID the batch receipt prints."
                } else {
                    "The case has no open question to resolve. question list shows its \
                     questions; name a deferred one as Q_ID to resolve it."
                };
                Err(Failure::new(ErrorCode::UnknownReference, message).at("Q_ID"))
            }
            several => {
                let mut failure =
                    crate::views::ambiguous_reference(self.state, several, "Q_ID", "");
                failure.error.message = failure.error.message.replacen(
                    "Several records match. ",
                    &format!(
                        "The case has {} open questions; name the one to resolve as Q_ID, for \
                         example {} question resolve {} --answer TEXT --evidence CONCL_ID. Open \
                         questions:",
                        several.len(),
                        investigation_core::PROGRAM_NAME,
                        several[0]
                    ),
                    1,
                );
                Err(failure)
            }
        }
    }

    /// `--question`, or the case's only open question.
    fn question(&self) -> Result<Value, Failure> {
        if let Some(selector) = self.shortcut.values.get("question") {
            return self.resolve(selector, Some(Kind::Question), "--question");
        }
        let open: Vec<Id> = self
            .state
            .records()
            .filter(|record| {
                record.header.id.kind() == Kind::Question
                    && record.body["disposition"] == json!("open")
                    && !self.earlier.created.contains(&record.header.id)
            })
            .map(|record| record.header.id)
            .collect();
        // Questions this batch records (bn-1bpy): the case-title question a
        // line queued, and each question an earlier line adds, once each
        // although it is named by its label and by its line number.
        let mut in_batch: Vec<(String, String)> = Vec::new();
        if let Some(batch) = self.batch {
            if batch.question_queued.get() {
                in_batch.push((
                    NEW_QUESTION.to_owned(),
                    "the case-title question".to_owned(),
                ));
            }
            let labels = batch.labels.borrow();
            for (name, (client_ref, kind)) in labels.iter() {
                if *kind != Kind::Question || in_batch.iter().any(|(r, _)| r == client_ref) {
                    continue;
                }
                // Prefer a given label over the line number.
                let best = labels
                    .iter()
                    .filter(|(_, (other, _))| other == client_ref)
                    .map(|(key, _)| key)
                    .find(|key| !key.chars().all(|c| c.is_ascii_digit()))
                    .unwrap_or(name);
                in_batch.push((
                    client_ref.clone(),
                    format!("@{best}, recorded by this batch"),
                ));
            }
        }
        match (open.as_slice(), in_batch.as_slice()) {
            ([only], []) => Ok(self.current(*only)),
            ([], [(client_ref, _)]) => Ok(json!({"client_ref": client_ref})),
            ([], []) => {
                let title = self
                    .state
                    .current(self.case)
                    .and_then(|record| record.body["title"].as_str().map(str::to_owned))
                    .unwrap_or_else(|| "The case question".to_owned());
                *self.new_question.borrow_mut() =
                    Some(json!({"wording": title, "importance": "normal"}));
                Ok(json!({"client_ref": NEW_QUESTION}))
            }
            (several, batch_made) => {
                let mut listed: Vec<String> = several
                    .iter()
                    .map(|id| {
                        let wording = self
                            .state
                            .current(*id)
                            .and_then(|record| record.body["wording"].as_str().map(str::to_owned))
                            .unwrap_or_default();
                        format!("{id} {wording:?}")
                    })
                    .collect();
                listed.extend(batch_made.iter().map(|(_, what)| what.clone()));
                let mut failure = Failure::new(
                    ErrorCode::AmbiguousReference,
                    format!(
                        "The case has {} open questions ({}); this line does not say which one it \
                         belongs to, and a wrong default files it under another question. Name \
                         one with --question Q_ID (or --question @LABEL for a question of this \
                         batch).",
                        listed.len(),
                        listed.join("; ")
                    ),
                )
                .at("--question");
                failure.error.actual = Some(json!(several));
                Err(failure)
            }
        }
    }
}

fn run_ingest(
    store: &mut Store,
    _spec: &ShortcutDescriptor,
    shortcut: &ParsedShortcut,
    actor: &Actor,
    command_id: &str,
    generated: bool,
) -> Result<Output, Failure> {
    let given: Vec<PathBuf> = shortcut
        .lists
        .get("path")
        .into_iter()
        .flatten()
        .map(PathBuf::from)
        .collect();
    let mut paths = Vec::new();
    for given in &given {
        let path = if shortcut.print_envelope {
            crate::first_use::attachment_path(store.workspace(), given)
        } else {
            crate::first_use::check_attachment(store.workspace(), given, None)?
        };
        if path.as_os_str() == std::ffi::OsStr::new("-") {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "source add PATH accepts a local file; use ingest --input for streamed source content.",
            )
            .at("PATH"));
        }
        paths.push(path);
    }
    let several = paths.len() > 1;
    if several && shortcut.values.contains_key("identity") {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--identity names one Source; with several paths each Source's identity is TITLE / FILE. \
             Add the files one by one to give each its own identity.",
        )
        .at("--identity"));
    }
    let path = &paths[0];
    let case = select_case(store, shortcut.global.case.as_deref())?;
    let title = shortcut
        .values
        .get("title")
        .cloned()
        .or_else(|| {
            (!several)
                .then(|| path.file_name().and_then(|s| s.to_str()).map(str::to_owned))
                .flatten()
        })
        .unwrap_or_else(|| {
            if several {
                "Attached files"
            } else {
                "Attached source"
            }
            .into()
        });
    let mut source = json!({"title":title,"producer":null,"publisher":null,"identity":null,"format":null,"context":null,"verification_limits":[]});
    for key in [
        "producer",
        "publisher",
        "identity",
        "source_format",
        "context",
    ] {
        if let Some(value) = shortcut.values.get(key) {
            let manifest_key = if key == "source_format" {
                "format"
            } else {
                key
            };
            source[manifest_key] = json!(value);
        }
    }
    let mut manifest = json!({"schema_version":ingest::IngestVersion::V1,"command_id":command_id,"actor":actor,"case_id":case,"source":source,"paths":paths,"extract_text":true});
    for (path, value) in &shortcut.payload_overrides {
        set_json_path(&mut manifest, path, value.clone());
    }
    let bytes = serde_json::to_vec(&manifest).expect("shortcut ingest manifest serializes");
    ingest::parse_manifest(&bytes)?;
    if shortcut.print_envelope {
        return Ok(Output::new(
            manifest.clone(),
            serde_json::to_string_pretty(&manifest).expect("manifest serializes"),
        ));
    }
    // A retry of a committed add replays its receipt: its own Sources hold
    // the bytes then, which is no duplicate.
    let replay = !generated
        && matches!(
            store.receipt(actor, command_id)?,
            investigation_store::store::ReceiptLookup::Found { .. }
        );
    let mut held = Vec::new();
    if !replay {
        let mut digests: Vec<(String, &PathBuf)> = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let Some(digest) = file_digest(path) else {
                continue;
            };
            let file = given[index].display();
            if let Some((_, other)) = digests.iter().find(|(seen, _)| *seen == digest) {
                if !shortcut.allow_duplicate {
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        format!(
                            "{file} has the same bytes as {}, given earlier in this command; \
                             nothing was added. Give each file once, or pass --allow-duplicate \
                             to add both.",
                            other.display()
                        ),
                    )
                    .at("PATH"));
                }
            } else if let Some(source) = already_held(store, case, &digest)? {
                if !shortcut.allow_duplicate {
                    return Err(Failure::new(
                        ErrorCode::InvalidInput,
                        format!(
                            "{file} has the same bytes as {source}, which the case already \
                             holds; nothing was added. Quote {source} in observations so the \
                             evidence stays on one source, or pass --allow-duplicate to add \
                             another Source anyway."
                        ),
                    )
                    .at("PATH"));
                }
                held.push(source);
            }
            digests.push((digest, path));
        }
    }
    if generated {
        announce_generated_id(command_id)?;
    }
    // Delegate byte retention, source/artifact creation, hashing and proof to the canonical ingest implementation.
    let mut output =
        evidence::submit_shortcut_manifest(store, &bytes, shortcut.source_ref.as_deref())?;
    for source in held {
        // bn-fvt3: a second `source add` of the same file made a second
        // Source silently, and observations then split across the two.
        // bn-2k5b: refused unless --allow-duplicate; then this warning.
        let warning = format!(
            "The case already holds these bytes as {source}; this add made another Source. Quote {source} in observations so the evidence stays on one source."
        );
        let at = output.text.find("\nNext: ").unwrap_or(output.text.len());
        output.text.insert_str(at, &format!("\nWarning: {warning}"));
        if let Some(warnings) = output
            .value
            .get_mut("warnings")
            .and_then(Value::as_array_mut)
        {
            warnings.push(json!(warning));
        } else {
            output.value["warnings"] = json!([warning]);
        }
    }
    Ok(output)
}

/// The digest of a file's bytes; none for a file that cannot be read, which
/// is left for ingest to refuse.
fn file_digest(path: &std::path::Path) -> Option<String> {
    use sha2::Digest as _;
    let bytes = std::fs::read(path).ok()?;
    Some(format!("sha256:{:x}", sha2::Sha256::digest(&bytes)))
}

/// The Source of a retained Artifact in `case` with these bytes, if any.
fn already_held(
    store: &mut Store,
    case: investigation_core::identity::Id,
    digest: &str,
) -> Result<Option<investigation_core::identity::Id>, Failure> {
    let replay = store.case(case)?;
    Ok(replay
        .state
        .records()
        .filter(|record| record.header.id.kind() == Kind::Artifact)
        .filter(|record| record.body.get("digest").and_then(Value::as_str) == Some(digest))
        .filter_map(|record| {
            record
                .body
                .pointer("/source/id")
                .and_then(Value::as_str)
                .and_then(|id| id.parse().ok())
        })
        .next())
}

/// `observation add --value N --unit U` as the Observation's measurement
/// value; `None` for a text observation (bn-16w0).
fn measured_reading(shortcut: &ParsedShortcut) -> Result<Option<Value>, Failure> {
    let (number, unit) = (shortcut.values.get("value"), shortcut.values.get("unit"));
    let (number, unit) = match (number, unit) {
        (None, None) => return Ok(None),
        (Some(number), Some(unit)) => (number.trim(), unit.trim()),
        (Some(_), None) => {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "--value records a measurement and needs its unit. Add --unit UNIT, spelled as the criterion it will measure declares it (us, ms, %).",
            )
            .at("--unit"));
        }
        (None, Some(_)) => {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "--unit names the unit of a measurement and needs its number. Add --value DECIMAL, the number as the source writes it (27.4).",
            )
            .at("--value"));
        }
    };
    if unit.is_empty() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--unit is empty; name the unit (us, ms, %).",
        )
        .at("--unit"));
    }
    if serde_json::from_value::<investigation_core::input::DecimalString>(json!(number)).is_err() {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "--value {number:?} is not a plain decimal number. Give digits with an optional point and sign (27.4, 0.5, -3), and the unit in --unit; no unit, thousands separator or exponent in the number."
            ),
        )
        .at("--value"));
    }
    Ok(Some(
        json!({"kind": "measurement", "value": number, "unit": unit}),
    ))
}

/// What `option compare --measured-by` takes from the Observation and the
/// criterion (bn-16w0).
struct MeasuredComparison {
    observation: Value,
    decimal: String,
    unit: String,
    outcome: String,
}

fn measured_comparison(
    at: &Refs<'_>,
    notes: &mut Vec<String>,
) -> Result<Option<MeasuredComparison>, Failure> {
    let shortcut = at.shortcut;
    let Some(selector) = shortcut.values.get("measured_by") else {
        if !shortcut.values.contains_key("outcome") {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                "--outcome is required: meets, fails, partially_meets, unknown or not_applicable. To let a measurement decide a hard criterion with a measured threshold, record the reading with observation add 'TEXT' --source S --lines N --value DECIMAL --unit UNIT and pass --measured-by OBS_ID instead.",
            )
            .at("--outcome"));
        }
        return Ok(None);
    };
    if shortcut.payload_overrides.contains_key("value") {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            "--measured-by takes the value from the observation; drop --value (the JSON value), or drop --measured-by to state the value yourself.",
        )
        .at("--value"));
    }
    let observation = at.one("measured_by", Some(Kind::Observation))?;
    let criterion = at.one("criterion", Some(Kind::Criterion))?;
    let reading = |observation: &Value| -> Option<(String, String)> {
        if let Some(client) = observation["client_ref"].as_str() {
            return at.batch?.measured.borrow().get(client).cloned();
        }
        let body = at.body(observation);
        (body["value"]["kind"] == "measurement").then(|| {
            (
                body["value"]["value"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                body["value"]["unit"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            )
        })
    };
    let Some((decimal, unit)) = reading(&observation) else {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "{selector} records its reading as text, not as a measurement, so it has no number for a threshold to judge. Record the reading again with observation add 'TEXT' --source S --lines N --value DECIMAL --unit UNIT, and pass that observation to --measured-by."
            ),
        )
        .at("--measured-by"));
    };
    let terms = if let Some(client) = criterion["client_ref"].as_str() {
        at.batch
            .and_then(|batch| batch.criteria.borrow().get(client).cloned())
    } else {
        Some(at.body(&criterion))
    }
    .unwrap_or_else(|| json!({}));
    let declared = terms.pointer("/scale/unit").and_then(Value::as_str);
    let criterion_name = value(shortcut, "criterion");
    if declared != Some(unit.as_str()) {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            match declared {
                Some(declared) => format!(
                    "{selector} reads {decimal} {unit}, but criterion {criterion_name} declares the unit {declared}. Record the reading in {declared} (observation add 'TEXT' --source S --lines N --value DECIMAL --unit {declared}) and pass that observation to --measured-by, or compare against a criterion whose unit is {unit}."
                ),
                None => format!(
                    "Criterion {criterion_name} declares no unit, so it cannot take a measurement of {decimal} {unit}. Define the criterion with --unit {unit} (option criterion NAME --kind hard --unit {unit} --at-most N)."
                ),
            },
        )
        .at("--measured-by"));
    }
    let given = shortcut.values.get("outcome");
    let decided = (terms["kind"] == "hard" && terms["threshold"]["kind"] == "measured")
        .then(|| threshold_outcome(&terms["threshold"], &decimal))
        .flatten();
    let outcome = match (decided, given) {
        (Some(decided), Some(given)) if given != decided => {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "{decimal} {unit} {} the threshold of criterion {criterion_name}, so the outcome is {decided}, not {given}. Drop --outcome to take it from the number, or pass --outcome {decided}.",
                    if decided == "meets" { "meets" } else { "does not meet" }
                ),
            )
            .at("--outcome"));
        }
        (Some(decided), _) => decided.to_owned(),
        (None, Some(given)) => given.clone(),
        (None, None) => {
            return Err(Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "Criterion {criterion_name} has no measured hard threshold to judge {decimal} {unit} by, so the number does not decide the outcome. Pass --outcome meets|fails|partially_meets with your reason."
                ),
            )
            .at("--outcome"));
        }
    };
    if let Some(id) = observation["id"]
        .as_str()
        .and_then(|id| id.parse::<Id>().ok())
        && let Some(record) = at.state.current(id)
        && investigation_core::measurement_ops::effective_validity(at.state, record)
            != investigation_core::evidence::MeasurementValidity::Valid
    {
        notes.push(format!(
            "{selector} is not judged valid, so this comparison is unverified and decision.accept refuses a hard criterion it measures. Judge it with measurement assess {selector} --validity valid --reason WHY --check HOW (the check is an instrument check, a comparable control or a justified equivalent)."
        ));
    }
    Ok(Some(MeasuredComparison {
        observation,
        decimal,
        unit,
        outcome,
    }))
}

/// `meets` or `fails` for `decimal` against a measured threshold JSON.
fn threshold_outcome(threshold: &Value, decimal: &str) -> Option<&'static str> {
    use std::cmp::Ordering;
    let number = |value: &Value| {
        serde_json::from_value::<investigation_core::input::DecimalString>(value.clone()).ok()
    };
    let measured = number(&json!(decimal))?;
    let limit = number(&threshold["value"]["decimal"])?;
    let order = measured.numeric_cmp(&limit);
    let meets = match threshold["operator"].as_str()? {
        "less_than" => order == Ordering::Less,
        "at_most" => order != Ordering::Greater,
        "equal" => order == Ordering::Equal,
        "at_least" => order != Ordering::Less,
        "greater_than" => order == Ordering::Greater,
        _ => return None,
    };
    Some(if meets { "meets" } else { "fails" })
}

fn value<'a>(shortcut: &'a ParsedShortcut, key: &str) -> &'a str {
    shortcut
        .values
        .get(key)
        .map(String::as_str)
        .unwrap_or_default()
}

fn set_json_path(value: &mut Value, path: &str, replacement: Value) {
    let mut parts = path.split('.').peekable();
    let mut current = value;
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            current[part] = replacement;
            return;
        }
        if !current.get(part).is_some_and(Value::is_object) {
            current[part] = json!({});
        }
        current = &mut current[part];
    }
}

pub(crate) fn resolve_text_artifact(
    selector: &str,
    state: &investigation_core::state::State,
) -> Result<Id, Failure> {
    let requested = resolve_prefix(
        selector,
        state
            .records()
            .map(|record| record.header.id)
            .filter(|id| matches!(id.kind(), Kind::Source | Kind::Artifact)),
    )
    .map_err(|error| match error {
        ResolveError::InvalidPrefix => Failure::new(
            ErrorCode::InvalidInput,
            "Supply a Source ID, Artifact ID, or unique typed prefix.",
        )
        .at("--source"),
        ResolveError::NotFound => Failure::new(
            ErrorCode::UnknownReference,
            "No Source or Artifact matches in the selected case.",
        )
        .at("--source"),
        ResolveError::Ambiguous(ids) => {
            let mut failure = Failure::new(
                ErrorCode::AmbiguousReference,
                "Several Sources or Artifacts match. Use the exact decoded-text Artifact ID.",
            )
            .at("--source");
            failure.error.actual = Some(json!(ids));
            failure
        }
    })?;
    if requested.kind() == Kind::Source {
        let derivatives = state
            .records()
            .filter(|record| record.header.id.kind() == Kind::Artifact)
            .filter_map(|record| {
                artifact_body(record)
                    .ok()
                    .map(|body| (record.header.id, body))
            })
            // Text of the Source's own bytes, not of a derivative tracing to it.
            .filter(|(_, body)| {
                body.source.id == requested
                    && is_decoded_text(body)
                    && decodes_original(state, body)
            })
            .map(|(id, _)| id)
            .collect::<Vec<_>>();
        return unique_text_artifact(
            derivatives,
            "The Source has no decoded UTF-8 text Artifact. Use a Source with a retained text derivative or pass a specific decoded-text Artifact ID. To retain a text file with its text, run source add FILE, or ingest a manifest with \"extract_text\": true.",
        );
    }

    let artifact_record = state.current(requested).expect("resolved current Artifact");
    let body = artifact_body(artifact_record)?;
    if is_decoded_text(&body) {
        return Ok(requested);
    }
    let derivatives = state
        .records()
        .filter(|record| record.header.id.kind() == Kind::Artifact)
        .filter_map(|record| {
            artifact_body(record)
                .ok()
                .map(|body| (record.header.id, body))
        })
        .filter(|(_, candidate)| {
            candidate.source.id == body.source.id
                && candidate.transforms.iter().any(|transform| {
                    transform.input.id == requested
                        && transform.input.revision == artifact_record.header.revision.0
                        && transform.transformation == "decode_utf8"
                        && transform.version
                            == investigation_store::store::ingest::TEXT_PARSER_VERSION
                })
        })
        .map(|(id, _)| id)
        .collect::<Vec<_>>();
    unique_text_artifact(
        derivatives,
        "The Artifact has no decoded UTF-8 text derivative. Use the derivative Artifact ID returned by source add or ingest.",
    )
}

fn artifact_body(
    record: &investigation_core::state::Record,
) -> Result<investigation_core::evidence::ArtifactBody, Failure> {
    serde_json::from_value(record.body.clone()).map_err(|error| {
        Failure::new(
            ErrorCode::IntegrityFailure,
            format!("Stored Artifact body is invalid: {error}"),
        )
    })
}

fn is_decoded_text(body: &investigation_core::evidence::ArtifactBody) -> bool {
    body.transforms.iter().any(|transform| {
        transform.transformation == "decode_utf8"
            && transform.version == investigation_store::store::ingest::TEXT_PARSER_VERSION
    })
}

fn decodes_original(
    state: &investigation_core::state::State,
    body: &investigation_core::evidence::ArtifactBody,
) -> bool {
    body.transforms.iter().all(|transform| {
        investigation_core::derivation::artifact_body(state, transform.input).is_some_and(|input| {
            input.role() == investigation_core::evidence::ArtifactRole::Original
        })
    })
}

fn unique_text_artifact(ids: Vec<Id>, missing_message: &str) -> Result<Id, Failure> {
    match ids.as_slice() {
        [id] => Ok(*id),
        [] => Err(Failure::new(ErrorCode::GateFailed, missing_message).at("--source")),
        _ => {
            let mut failure = Failure::new(
                ErrorCode::AmbiguousReference,
                "Several decoded UTF-8 text Artifacts match. Pass the exact derivative Artifact ID with --source.",
            )
            .at("--source");
            failure.error.actual = Some(json!(ids));
            Err(failure)
        }
    }
}

fn resolve_kind_prefix(
    selector: &str,
    state: &investigation_core::state::State,
    kind: Kind,
    path: &str,
) -> Result<Id, Failure> {
    resolve_prefix(
        selector,
        state
            .records()
            .map(|r| r.header.id)
            .filter(|id| id.kind() == kind),
    )
    .map_err(|error| match error {
        ResolveError::InvalidPrefix => Failure::new(
            ErrorCode::InvalidInput,
            "Supply a typed record ID or unique prefix.",
        )
        .at(path),
        ResolveError::NotFound => Failure::new(
            ErrorCode::UnknownReference,
            "No matching record exists in the selected case.",
        )
        .at(path),
        ResolveError::Ambiguous(ids) => {
            crate::views::ambiguous_reference(state, &ids, path, "Use a longer ID prefix.")
        }
    })
}

pub(crate) fn resolve_any_subject(
    selector: &str,
    state: &investigation_core::state::State,
) -> Result<Id, Failure> {
    resolve_prefix(selector, state.records().map(|r| r.header.id)).map_err(|error| match error {
        ResolveError::InvalidPrefix => Failure::new(
            ErrorCode::InvalidInput,
            "Supply a typed record ID or unique prefix.",
        )
        .at("/on"),
        ResolveError::NotFound => Failure::new(
            ErrorCode::UnknownReference,
            "No matching record exists in the selected case.",
        )
        .at("/on"),
        ResolveError::Ambiguous(ids) => {
            crate::views::ambiguous_reference(state, &ids, "/on", "Use a longer ID prefix.")
        }
    })
}
