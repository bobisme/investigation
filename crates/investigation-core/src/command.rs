//! Transaction input shared by the frontends and the store.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::{
    header::{Actor, ActorDescriptor},
    identity::{Id, Kind},
    input::{self, InputError},
    wire::{Digest, ErrorCode, Failure},
};

pub const MAX_OPERATIONS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum CommandVersion {
    #[serde(rename = "inv.command.v1", alias = "inv.command.v0-alpha")]
    V1,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub schema_version: CommandVersion,
    #[schemars(length(min = 1, max = 128))]
    pub command_id: String,
    // The case the transaction writes to; null or absent only for a
    // standalone `case.create`. The schema has always published it as
    // optional; `parse` reads an absent one as null (bn-fvt3), and `record`
    // fills it from `--case`. Serde's own default would change the
    // published v1 schema.
    #[serde(deserialize_with = "required_case")]
    pub case_id: Option<Id>,
    pub actor: Actor,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor_descriptor: Option<ActorDescriptor>,
    pub preconditions: Vec<RevisionRef>,
    #[schemars(length(min = 1, max = 128))]
    pub operations: Vec<Operation>,
    /// Self-reported session. At commit the store records on the transaction
    /// the evidence reads this actor made through investigation under it, for
    /// the inherited trust of authored text. Absent means unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<crate::inherited_trust::Session>,
    /// An attributed claim that a person confirmed named guarded writes, for
    /// a pinned pack guardrail that requires one. Recorded as stated;
    /// investigation does not authenticate people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub human_confirmation: Option<crate::guardrails::HumanConfirmation>,
}

fn required_case<'de, D: Deserializer<'de>>(decoder: D) -> Result<Option<Id>, D::Error> {
    Option::<Id>::deserialize(decoder)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    pub op: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 128))]
    pub client_ref: Option<String>,
    #[schemars(with = "std::collections::BTreeMap<String, Value>")]
    pub payload: Value,
    /// Optional fields declared by method packs the case has adopted, keyed
    /// by pack ID: `{"<pack id>": {"<property>": value}}`. They are stored on
    /// the record this operation creates, or on the single record it revises,
    /// after a check against the pinned pack's property schemas. An object
    /// replaces that pack's fields on the record; `null` removes them. The
    /// core never interprets them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<std::collections::BTreeMap<String, Value>>,
}

/// An exact revision already issued by the store.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct RevisionRef {
    pub id: Id,
    #[schemars(range(min = 1))]
    #[serde(deserialize_with = "positive_revision")]
    pub revision: u64,
}

fn positive_revision<'de, D: Deserializer<'de>>(decoder: D) -> Result<u64, D::Error> {
    let revision = u64::deserialize(decoder)?;
    if revision == 0 {
        return Err(serde::de::Error::custom("Revision starts at 1"));
    }
    Ok(revision)
}

/// An alias of a record created by an earlier operation in this transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClientRef {
    #[schemars(length(min = 1, max = 128))]
    pub client_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Reference {
    Existing(RevisionRef),
    Client(ClientRef),
}

/// Keep the original parsed request alongside typed input. Structural equality
/// compares parsed fields and attachment digests in order, independent of file
/// location, key order, or presentation options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticRequest {
    pub input: Value,
    pub attachments: Vec<Digest>,
}

impl Command {
    pub fn parse(bytes: &[u8]) -> Result<(Self, SemanticRequest), Failure> {
        let mut input = input::parse_request(bytes).map_err(input_failure)?;
        if let Value::Object(envelope) = &mut input {
            envelope.entry("case_id").or_insert(Value::Null);
        }
        let command: Self = input::decode(&input)
            .map_err(|error| explain_envelope(&input, input_failure(error)))?;
        command.validate_shape()?;
        Ok((
            command,
            SemanticRequest {
                input,
                attachments: Vec::new(),
            },
        ))
    }

    /// All entry points share these semantic envelope requirements. The catalog
    /// separately validates operation-specific payloads and cross-record rules.
    pub fn validate_shape(&self) -> Result<(), Failure> {
        self.validate_envelope(false)
    }

    /// Shape of a transaction that a store pipeline composes itself, never one
    /// read from a frontend: it may open with `case.create` and then record into
    /// that case atomically, as `ingest` does for a new case.
    pub fn validate_composed_shape(&self) -> Result<(), Failure> {
        self.validate_envelope(true)
    }

    fn validate_envelope(&self, composed: bool) -> Result<(), Failure> {
        if !valid_token(&self.command_id) {
            return Err(field(
                "/command_id",
                "Use a command ID with 1–128 characters and no control characters.",
            ));
        }
        if self.operations.is_empty() {
            return Err(Failure::new(
                ErrorCode::EmptyTransaction,
                "Supply at least one operation.",
            )
            .at("/operations")
            .with_schema("record"));
        }
        if self.operations.len() > MAX_OPERATIONS {
            return Err(field(
                "/operations",
                "Submit at most 128 operations per transaction.",
            ));
        }
        let creates_case =
            (composed || self.operations.len() == 1) && self.operations[0].op == "case.create";
        match self.case_id {
            None if creates_case && self.preconditions.is_empty() => {}
            Some(id) if id.kind() == Kind::Case && !creates_case => {}
            _ => {
                return Err(field(
                    "/case_id",
                    "A standalone case.create requires null case_id and no preconditions. Other transactions require a case ID.",
                ));
            }
        }
        for (index, precondition) in self.preconditions.iter().enumerate() {
            if precondition.revision == 0 {
                return Err(field(
                    format!("/preconditions/{index}/revision"),
                    "Revision starts at 1.",
                ));
            }
        }
        if let Some(confirmation) = &self.human_confirmation {
            crate::guardrails::validate_confirmation(confirmation)?;
        }
        for (index, operation) in self.operations.iter().enumerate() {
            if operation.op == "case.create" && (!creates_case || index > 0) {
                return Err(field(
                    format!("/operations/{index}/op"),
                    "Submit case.create as a standalone transaction.",
                ));
            }
            if operation
                .client_ref
                .as_deref()
                .is_some_and(|token| !valid_token(token))
            {
                return Err(field(
                    format!("/operations/{index}/client_ref"),
                    "Use an alias with 1–128 characters and no control characters.",
                ));
            }
            if !operation.payload.is_object() {
                return Err(field(
                    format!("/operations/{index}/payload"),
                    "Supply a JSON object as the operation payload.",
                ));
            }
        }
        Ok(())
    }
}

fn valid_token(token: &str) -> bool {
    !token.is_empty() && token.chars().count() <= 128 && !token.chars().any(char::is_control)
}

fn field(path: impl Into<String>, message: impl Into<String>) -> Failure {
    Failure::new(ErrorCode::InvalidInput, message)
        .at(path)
        .with_schema("record")
}

/// An envelope decode failure that names the field and what it needs
/// (bn-fvt3: "Field does not match the expected schema" with an empty path
/// cost task-6 runs a retry per field). Only schema facts are added: field
/// names and serde's `expected` clause, never the value given.
fn explain_envelope(input: &Value, mut failure: Failure) -> Failure {
    let Err(error) = serde_path_to_error::deserialize::<_, Command>(input) else {
        return failure;
    };
    let detail = error.inner().to_string();
    let base = failure.error.path.clone().unwrap_or_default();
    let name = |text: &str| text.split('`').nth(1).map(str::to_owned);
    let (path, explanation) = if let Some(rest) = detail.strip_prefix("missing field ") {
        let Some(field) = name(rest) else {
            return failure;
        };
        (
            format!("{base}/{field}"),
            format!("the required field `{field}` is missing."),
        )
    } else if detail.starts_with("unknown field ") {
        let fields = detail
            .split_once("expected ")
            .map(|(_, expected)| expected.trim_start_matches("one of ").replace('`', ""))
            .unwrap_or_default();
        (
            base,
            format!("this field is not allowed here; the fields are {fields}."),
        )
    } else if let Some((_, expected)) = detail
        .split_once(", expected ")
        .filter(|_| detail.starts_with("invalid ") || detail.starts_with("unknown variant "))
    {
        let expected = expected.split(" at line ").next().unwrap_or(expected);
        (base, format!("expected {}.", expected.replace('`', "")))
    } else {
        return failure;
    };
    let hint = match path.as_str() {
        "/actor" => {
            " An actor is TYPE:NAME, for example agent:investigator; record fills it from --actor."
        }
        "/case_id" => " record fills it from --case.",
        "/schema_version" => " Use \"inv.command.v1\".",
        _ => "",
    };
    failure.error.message = format!("{}: {explanation}{hint}", failure.error.message);
    failure.error.path = Some(path);
    failure
}

pub fn input_failure(error: InputError) -> Failure {
    Failure::new(ErrorCode::InvalidInput, error.message)
        .at(error.path)
        .with_schema("record")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const CASE_ID: &str = "case-000000000001";

    fn request() -> Value {
        json!({
            "schema_version": "inv.command.v0-alpha",
            "command_id": "example-create-question-01",
            "case_id": CASE_ID,
            "actor": "agent:investigator-1",
            "preconditions": [],
            "operations": [{
                "op": "question.create",
                "client_ref": "principal-question",
                "payload": {
                    "title": "Why did p99 latency rise?",
                    "decision": "Identify the leading cause.",
                    "scope": "Synthetic workload on two builds."
                }
            }]
        })
    }

    fn parse(value: &Value) -> Result<(Command, SemanticRequest), Failure> {
        Command::parse(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn only_composed_transactions_may_create_a_case_and_record_into_it() {
        let mut request = request();
        request["case_id"] = Value::Null;
        request["operations"] = json!([
            {"op": "case.create", "payload": {"title": "Runs", "mode": "record"}},
            {"op": "run.start", "payload": {}},
        ]);
        let command: Command = serde_json::from_value(request.clone()).unwrap();
        assert_eq!(
            command.validate_shape().unwrap_err().error.path.as_deref(),
            Some("/case_id")
        );
        assert!(command.validate_composed_shape().is_ok());

        request["operations"] = json!([
            {"op": "case.create", "payload": {"title": "Runs"}},
            {"op": "case.create", "payload": {"title": "Again"}},
        ]);
        let command: Command = serde_json::from_value(request.clone()).unwrap();
        assert_eq!(
            command
                .validate_composed_shape()
                .unwrap_err()
                .error
                .path
                .as_deref(),
            Some("/operations/1/op")
        );
        request["case_id"] = json!(CASE_ID);
        request["operations"] = json!([{"op": "run.start", "payload": {}}]);
        let command: Command = serde_json::from_value(request).unwrap();
        assert!(command.validate_composed_shape().is_ok());
        assert!(command.validate_shape().is_ok());
    }

    #[test]
    fn command_scope_and_limits() {
        let mut request = request();
        assert!(parse(&request).is_ok());
        request["operations"][0]["unexpected"] = json!(true);
        assert_eq!(
            parse(&request).unwrap_err().error.path.as_deref(),
            Some("/operations/0/unexpected")
        );
        request["operations"] = json!([]);
        assert_eq!(
            parse(&request).unwrap_err().error.code,
            ErrorCode::EmptyTransaction
        );
        request["operations"] = json!(vec![
            json!({"op":"question.create","payload":{}});
            MAX_OPERATIONS + 1
        ]);
        assert_eq!(
            parse(&request).unwrap_err().error.path.as_deref(),
            Some("/operations")
        );
        request["operations"] = json!([{"op":"case.create","payload":{}}]);
        assert_eq!(
            parse(&request).unwrap_err().error.path.as_deref(),
            Some("/case_id")
        );
        request["case_id"] = Value::Null;
        assert!(parse(&request).is_ok());
        // Absent agrees with the schema, which publishes case_id as optional.
        request.as_object_mut().unwrap().remove("case_id");
        assert!(parse(&request).is_ok(), "an absent case_id is null");
    }

    #[test]
    fn exact_references_exclude_aliases() {
        let revision = json!({"id":CASE_ID,"revision":1});
        let client = json!({"client_ref":"principal-question"});
        assert!(matches!(
            input::decode(&revision).unwrap(),
            Reference::Existing(_)
        ));
        assert!(matches!(
            input::decode(&client).unwrap(),
            Reference::Client(_)
        ));
        let both = json!({"id":CASE_ID,"revision":1,"client_ref":"principal-question"});
        assert!(input::decode::<Reference>(&both).is_err());
        assert!(input::decode::<Reference>(&json!({"id":CASE_ID,"revision":0})).is_err());
    }

    #[test]
    fn semantic_retries_compare_parsed_values_and_ordered_attachment_digests() {
        let input = request();
        let (_, compact) = parse(&input).unwrap();
        let reordered = input
            .as_object()
            .unwrap()
            .iter()
            .rev()
            .map(|(key, value)| {
                format!(
                    "{}: {}",
                    serde_json::to_string(key).unwrap(),
                    serde_json::to_string_pretty(value).unwrap()
                )
            })
            .collect::<Vec<_>>()
            .join(",\n");
        let (_, pretty) = Command::parse(format!("{{\n{reordered}\n}}").as_bytes()).unwrap();
        assert_eq!(compact, pretty);
        let a: Digest = format!("sha256:{}", "1".repeat(64)).parse().unwrap();
        let b: Digest = format!("sha256:{}", "2".repeat(64)).parse().unwrap();
        let a_then_b = SemanticRequest {
            attachments: vec![a.clone(), b.clone()],
            ..compact
        };
        let b_then_a = SemanticRequest {
            attachments: vec![b, a],
            ..pretty
        };
        assert_ne!(a_then_b, b_then_a);
    }
}
