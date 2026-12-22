//! The guard against naming a withheld record (bn-1baz). Pure.
//!
//! A record's ID says that the record exists. Inclusion keeps every withheld
//! record out of what a kind renders from records, but text can still name
//! one: a human note, a producer's file, an authored statement. The framework
//! therefore scans a planned export once, after its kind planned it and
//! before identifiers are remapped (a remapped ID would still say that a
//! record is there), and refuses the whole plan
//! ([`RenderError::Withheld`]) when a guarded file name or body names a
//! withheld record. Nothing is written. Leaving the file out instead would
//! show the audience a gap, so only the publisher learns of it, with the
//! record to change.
//!
//! [`ExportRenderer::guard`](super::ExportRenderer::guard) says which files
//! are guarded:
//!
//! | Scope | Guarded | Kinds |
//! |---|---|---|
//! | [`GuardScope::EveryFile`] | every file | `web`, and any kind that does not choose |
//! | [`GuardScope::Copies`] | the files reported by [`ExportInput::copied_verbatim`] | the reports and `producer-bundle` |
//!
//! The kinds that guard copies alone render authored text (a statement, a
//! lesson, a source title) as recorded, and such text often names records by
//! ID. An ID in it that is withheld is shown; the export is not refused.
//! The vault path of a listed human file is guarded for every kind that lists
//! one ([`super::human_files`]).
//!
//! An ID is found in any letter case (ADR 0026). The case's own ID is the
//! export's subject and is excepted.

use investigation_core::{human_file::NoteSnapshot, identity::Id, state::Record};
use serde_json::Value;

use super::{ExportInput, archive::human_member, identifiers::id_tokens};
use crate::{RenderError, RenderPlan};

/// Which planned files of a kind may not name a withheld record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardScope {
    /// Every file.
    EveryFile,
    /// The byte-for-byte copies of retained evidence.
    Copies,
}

/// The IDs `bytes` hold in any letter case (ADR 0026).
pub(super) fn ids_in(bytes: &[u8]) -> Vec<Id> {
    id_tokens(&bytes.to_ascii_lowercase())
        .map(|(_, _, id)| id)
        .collect()
}

/// The first withheld record a path or body names.
fn named(input: &ExportInput<'_>, path: &str, bytes: &[u8]) -> Option<Id> {
    input
        .names_withheld(path.as_bytes())
        .or_else(|| input.names_withheld(bytes))
}

/// Refuse `plan` when a file `scope` guards names a withheld record.
pub(super) fn guard(
    input: &ExportInput<'_>,
    plan: &RenderPlan,
    scope: GuardScope,
) -> Result<(), RenderError> {
    if input.inclusion.withholds_nothing() {
        return Ok(());
    }
    for entry in plan.entries() {
        let path = entry.path().as_str();
        let copy_of = input.verbatim.held_by(path);
        if scope == GuardScope::Copies && copy_of.is_none() {
            continue;
        }
        let Some(record) = named(input, path, entry.content()) else {
            continue;
        };
        return Err(RenderError::Withheld {
            path: path.to_owned(),
            copy_of: human_path(input, path),
            record,
            held_by: copy_of.or_else(|| author_of(input, record)),
            audience: input.audience,
            // A remap copies no file whose bytes hold an ID.
            remap_leaves_out: copy_of.is_some()
                && !input.remapped()
                && input.names_withheld(path.as_bytes()).is_none(),
        });
    }
    Ok(())
}

/// The vault path of the shown human file the member `path` was captured from.
fn human_path(input: &ExportInput<'_>, path: &str) -> Option<String> {
    let state = input.case.state();
    NoteSnapshot::all(state)
        .into_iter()
        .filter(|note| human_member(&note.sha256) == path)
        .find(|note| {
            state
                .revision(note.annotation)
                .is_some_and(|annotation| input.includes(annotation))
        })
        .map(|note| note.file.path)
}

/// The first shown record whose own text names `withheld`. A reference to it
/// is not text: a kind leaves that out by itself.
fn author_of(input: &ExportInput<'_>, withheld: Id) -> Option<Id> {
    input
        .case
        .state()
        .records()
        .filter(|record| input.includes(record))
        .find(|record| text_names(record, withheld))
        .map(|record| record.header.id)
}

fn text_names(record: &Record, id: Id) -> bool {
    fn walk(value: &Value, id: Id, reference: &str) -> bool {
        match value {
            Value::String(text) => text != reference && ids_in(text.as_bytes()).contains(&id),
            Value::Array(items) => items.iter().any(|item| walk(item, id, reference)),
            Value::Object(fields) => fields.values().any(|field| walk(field, id, reference)),
            _ => false,
        }
    }
    walk(&record.body, id, &id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_found_in_a_path_or_body_in_any_letter_case_and_only_whole() {
        let id: Id = "obs-a7x".parse().unwrap();
        for text in ["Cases/c/obs-a7x.md", "OBS-A7X", "[[obs-a7x|t]]"] {
            assert_eq!(ids_in(text.as_bytes()), [id], "{text}");
        }
        for text in ["clean", "obs-a7x3 is another", "xobs-a7x"] {
            assert!(!ids_in(text.as_bytes()).contains(&id), "{text}");
        }
    }
}
