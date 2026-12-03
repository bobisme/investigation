//! `observation list`, `hypothesis list`, `assessment list`, `conclusion list`,
//! `option list`, `decision list` (bn-3dri), `question list` (bn-2mp3) and
//! `objection list` (bn-2zzv): the case's current records of
//! one kind, one line each. In the first 48-family run of the restructured
//! tree, agents ran `observation list` and its kin, which did not exist, to
//! find the IDs their next write needed.

use clap::{ArgMatches, Command, FromArgMatches};
use investigation_core::{
    PROGRAM_NAME,
    classification::{AudiencePolicy, Classifier, Field},
    identity::Kind,
    wire::Failure,
};
use investigation_store::Store;
use serde_json::{Value, json};

use crate::{Global, Output, selection::select_case, views::record_title};

/// The nouns with a `list` command, their record kind and plural.
pub(crate) const LISTED: &[(&str, Kind, &str)] = &[
    ("observation", Kind::Observation, "observations"),
    ("hypothesis", Kind::Hypothesis, "hypotheses"),
    ("assessment", Kind::Assessment, "assessments"),
    ("conclusion", Kind::Conclusion, "conclusions"),
    ("option", Kind::Option, "options"),
    ("decision", Kind::Decision, "decisions"),
    ("question", Kind::Question, "questions"),
    ("objection", Kind::Objection, "objections"),
];

/// The body fields a line shows beside the ID, when they hold a string.
const STATE_FIELDS: &[&str] = &[
    "lifecycle",
    "status",
    "relation",
    "validity",
    "disposition",
    "severity",
];

/// The `list` leaf of `noun`.
pub(crate) fn leaf(noun: &str) -> Option<Command> {
    let (_, _, plural) = LISTED.iter().find(|(name, _, _)| *name == noun)?;
    Some(Command::new("list").about(format!(
        "List the case's current {plural}, one line each: ID, state and title"
    )))
}

/// The record kind of a parsed `NOUN list` command line, with its globals.
pub(crate) fn from_matches(matches: &mut ArgMatches) -> Option<(Kind, Global)> {
    let (noun, sub) = matches.subcommand()?;
    if sub.subcommand_name() != Some("list") {
        return None;
    }
    let (_, kind, _) = LISTED.iter().find(|(name, _, _)| *name == noun)?;
    let kind = *kind;
    let global = Global::from_arg_matches_mut(matches).ok()?;
    Some((kind, global))
}

pub(crate) fn run(store: &mut Store, global: &Global, kind: Kind) -> Result<Output, Failure> {
    let (noun, _, plural) = LISTED
        .iter()
        .find(|(_, listed, _)| *listed == kind)
        .expect("a listed kind");
    let case = select_case(store, global.case.as_deref())?;
    let replay = store.case(case)?;
    let policy = AudiencePolicy::default();
    let classifier = Classifier::new(&replay.state);
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    for record in replay.state.records_of_kind(kind) {
        let id = record.header.id;
        let mut fields = serde_json::Map::new();
        let mut line = id.to_string();
        for key in STATE_FIELDS {
            if let Some(value) = record.body.get(*key).and_then(Value::as_str) {
                line.push_str(&format!("  {key} {value}"));
                fields.insert((*key).to_owned(), json!(value));
            }
        }
        // A reopened hypothesis says what it was reopened from (bn-2bwy).
        if kind == Kind::Hypothesis
            && let Some(from) = record
                .body
                .pointer("/reopened_from/lifecycle")
                .and_then(Value::as_str)
        {
            line.push_str(&format!("  reopened_from {from}"));
            fields.insert("reopened_from".to_owned(), json!(from));
        }
        // An assessment names what it weighs and with what.
        if kind == Kind::Assessment {
            if let Some(subject) = record
                .body
                .pointer("/subject_ref/id")
                .and_then(Value::as_str)
            {
                line.push_str(&format!("  on {subject}"));
                // Text names the hypothesis by its title (bn-wp1b).
                if let Some(weighed) = subject
                    .parse::<investigation_core::identity::Id>()
                    .ok()
                    .and_then(|id| replay.state.current(id))
                    .filter(|weighed| classifier.may_show(weighed, Field::Title, &policy))
                {
                    line.push_str(&format!(" [authored_data]: {:?}", record_title(weighed)));
                }
                fields.insert("subject".to_owned(), json!(subject));
            }
            let evidence: Vec<&str> = record
                .body
                .get("evidence_refs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|reference| reference.get("id").and_then(Value::as_str))
                .collect();
            if !evidence.is_empty() {
                line.push_str(&format!("  evidence {}", evidence.join(",")));
                fields.insert("evidence".to_owned(), json!(evidence));
            }
        }
        let title = classifier
            .may_show(record, Field::Title, &policy)
            .then(|| record_title(record));
        match &title {
            Some(title) => line.push_str(&format!("  title [authored_data]: {title:?}")),
            None => line.push_str("  (title withheld)"),
        }
        // What would settle an objection (bn-2r83), quoted as authored text.
        if kind == Kind::Objection
            && let Some(settle) = record.body.get("would_settle").and_then(Value::as_str)
            && classifier.may_show(record, Field::Summary, &policy)
        {
            line.push_str(&format!(
                "\n  {}",
                investigation_core::authored_text::quoted(
                    "would_settle",
                    investigation_core::authored_text::AUTHORED_DATA,
                    settle
                )
            ));
            fields.insert("would_settle".to_owned(), json!(settle));
        }
        lines.push(line);
        rows.push(json!({
            "id": id,
            "revision": record.header.revision,
            "fields": fields,
            "title": title,
        }));
    }
    let text = if lines.is_empty() {
        format!("{case}  no {plural} yet. {PROGRAM_NAME} {noun} add --help shows how to add one.")
    } else {
        lines.join("\n")
    };
    Ok(Output::success(
        &format!("{noun}_list"),
        json!({ "case": case, "records": rows }),
        text,
    ))
}
