//! Naming a withheld record: the guard over copies (bn-1baz) and the fixed
//! words that replace its ID in authored text (bn-2d24). Pure.
//!
//! A record's ID says that the record exists. Inclusion keeps every withheld
//! record out of what a kind renders from records, but text can still name
//! one: a human note, a producer's file, an authored statement. The framework
//! therefore scans a planned export once, after its kind planned it and
//! before identifiers are remapped (a remapped ID would still say that a
//! record is there). What it does depends on whose bytes they are:
//!
//! - **Guarded files** may not be altered, so the whole plan is refused
//!   ([`RenderError::Withheld`]) and nothing is written. Leaving the file out
//!   instead would show the audience a gap, so only the publisher learns of
//!   it, with the record to change. Every planned path is guarded too.
//! - **Rendered files** hold authored text (a statement, a lesson, a source
//!   title, a reason), which often names records by ID, as the help teaches.
//!   Refusing would take the whole report away, so each withheld ID in them
//!   becomes [`NOT_SHOWN`]: the same words for every record, in canonical and
//!   remapped output alike. Only the publisher learns which IDs were
//!   replaced and whose text holds them ([`Replaced`]).
//! - **A quotation in a rendered file** is evidence: with a word replaced it
//!   would be a false quote. [`ExportInput::passages`] leaves the whole
//!   excerpt out instead, the report says so where the quote would stand, and
//!   the publisher gets the omission ([`super::Omitted::Quote`]).
//! - **A rebuilt producer envelope** is re-imported under its own digest, so
//!   it is left out rather than reworded (`producer_bundle`).
//!
//! [`ExportRenderer::guard`](super::ExportRenderer::guard) says which files
//! are guarded:
//!
//! | Scope | Guarded | Kinds |
//! |---|---|---|
//! | [`GuardScope::EveryFile`] | every file | `web`, and any kind that does not choose |
//! | [`GuardScope::Copies`] | the files reported by [`ExportInput::copied_verbatim`]; the rest are reworded | the reports and `producer-bundle` |
//!
//! The vault path of a listed human file is guarded for every kind that lists
//! one ([`super::human_files`]).
//!
//! An ID is found in any letter case (ADR 0026) and only whole: `obs-a7x` is
//! not found in `obs-a7x3`. In a `.json` file an escape such as `\n` ends
//! the word before it. The case's own ID is the export's subject and is
//! excepted.

use std::{borrow::Cow, collections::BTreeSet};

use investigation_core::{human_file::NoteSnapshot, identity::Id, state::Record};
use serde::Serialize;
use serde_json::Value;

use super::{ExportInput, archive::human_member, identifiers::id_tokens};
use crate::{PlanBuilder, RenderError, RenderPlan};

/// What replaces the ID of a withheld record in rendered text. It says
/// nothing about the record, and holds no character that Markdown, a table
/// cell, HTML or JSON reads as markup on its own.
pub const NOT_SHOWN: &str = "(record not shown)";

/// A withheld record whose ID [`NOT_SHOWN`] replaced. For the publisher
/// only: it is never written into the export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Replaced {
    /// The withheld record.
    pub id: Id,
    /// The shown records whose own text names it, in ID order.
    pub held_by: Vec<Id>,
}

/// Which planned files of a kind may not name a withheld record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardScope {
    /// Every file.
    EveryFile,
    /// The byte-for-byte copies of retained evidence. In every other file
    /// [`NOT_SHOWN`] replaces the ID.
    Copies,
}

/// The IDs `bytes` hold in any letter case (ADR 0026).
pub(super) fn ids_in(bytes: &[u8]) -> Vec<Id> {
    id_tokens(&bytes.to_ascii_lowercase())
        .map(|(_, _, id)| id)
        .collect()
}

/// `text` with the ID of every record `withheld` admits, in any letter case,
/// replaced by [`NOT_SHOWN`], and the IDs replaced.
pub fn replace_withheld(text: &str, withheld: impl Fn(Id) -> bool) -> (String, BTreeSet<Id>) {
    let (bytes, ids) = replace(text.as_bytes(), false, withheld);
    let text = String::from_utf8(bytes.into_owned()).expect("only whole ASCII words were replaced");
    (text, ids)
}

/// [`replace_withheld`] over the bytes of a file; `json` when it is JSON.
fn replace(
    bytes: &[u8],
    json: bool,
    withheld: impl Fn(Id) -> bool,
) -> (Cow<'_, [u8]>, BTreeSet<Id>) {
    let words = searchable(bytes, json);
    let mut ids = BTreeSet::new();
    let mut out = Vec::new();
    let mut last = 0;
    for (start, end, id) in id_tokens(&words) {
        if !withheld(id) {
            continue;
        }
        ids.insert(id);
        out.extend_from_slice(&bytes[last..start]);
        out.extend_from_slice(NOT_SHOWN.as_bytes());
        last = end;
    }
    if ids.is_empty() {
        return (Cow::Borrowed(bytes), ids);
    }
    out.extend_from_slice(&bytes[last..]);
    (Cow::Owned(out), ids)
}

/// `bytes` in lower case, at the same offsets. In JSON each escape is
/// blanked: the `n` of `\n` is no letter of the word after it.
fn searchable(bytes: &[u8], json: bool) -> Vec<u8> {
    let mut words = bytes.to_ascii_lowercase();
    let mut at = 0;
    while json && at < words.len() {
        if words[at] != b'\\' {
            at += 1;
            continue;
        }
        let length = if words.get(at + 1) == Some(&b'u') {
            6
        } else {
            2
        };
        let end = (at + length).min(words.len());
        words[at..end].fill(b' ');
        at = end;
    }
    words
}

fn is_json(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

/// The first withheld record the bytes of the file at `path` name.
pub(super) fn body_names(input: &ExportInput<'_>, path: &str, bytes: &[u8]) -> Option<Id> {
    if input.inclusion.withholds_nothing() {
        return None;
    }
    id_tokens(&searchable(bytes, is_json(path)))
        .map(|(_, _, id)| id)
        .find(|id| input.withheld(*id))
}

/// Refuse `plan` when a path, or a file `scope` guards, names a withheld
/// record.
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
        let guarded = scope == GuardScope::EveryFile || copy_of.is_some();
        let Some(record) = input.names_withheld(path.as_bytes()).or_else(|| {
            guarded
                .then(|| body_names(input, path, entry.content()))
                .flatten()
        }) else {
            continue;
        };
        return Err(RenderError::Withheld {
            path: path.to_owned(),
            copy_of: human_path(input, path),
            record,
            held_by: copy_of.or_else(|| authors_of(input, record).next()),
            audience: input.audience,
            // A remap copies no file whose bytes hold an ID.
            remap_leaves_out: copy_of.is_some()
                && !input.remapped()
                && input.names_withheld(path.as_bytes()).is_none(),
        });
    }
    Ok(())
}

/// `plan` with [`NOT_SHOWN`] in place of every withheld ID in the files that
/// are not copies, and the IDs replaced. Copies keep their bytes.
pub(super) fn reword(
    input: &ExportInput<'_>,
    plan: RenderPlan,
) -> Result<(RenderPlan, BTreeSet<Id>), RenderError> {
    let mut replaced = BTreeSet::new();
    if input.inclusion.withholds_nothing() {
        return Ok((plan, replaced));
    }
    let mut files = PlanBuilder::new(plan.generation().clone());
    for entry in plan.entries() {
        let path = entry.path().as_str();
        let content = if input.verbatim.held_by(path).is_some() {
            Cow::Borrowed(entry.content())
        } else {
            let (content, ids) = replace(entry.content(), is_json(path), |id| input.withheld(id));
            replaced.extend(ids);
            content
        };
        files.add(
            entry.phase(),
            entry.path().clone(),
            content.into_owned(),
            entry.projects(),
        )?;
    }
    Ok((files.finish(), replaced))
}

/// The publisher's account of the `replaced` IDs.
pub(super) fn account(input: &ExportInput<'_>, replaced: &BTreeSet<Id>) -> Vec<Replaced> {
    replaced
        .iter()
        .map(|id| {
            let mut held_by: Vec<Id> = authors_of(input, *id).collect();
            held_by.sort_unstable();
            Replaced { id: *id, held_by }
        })
        .collect()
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

/// The shown records whose own text names `withheld`. A reference to it is
/// not text: a kind leaves that out by itself.
fn authors_of<'i>(input: &'i ExportInput<'_>, withheld: Id) -> impl Iterator<Item = Id> + 'i {
    input
        .case
        .state()
        .records()
        .filter(|record| input.includes(record))
        .filter(move |record| text_names(record, withheld))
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

    fn reworded(text: &str) -> String {
        replace_withheld(text, |id| id.to_string() == "obs-a7x").0
    }

    #[test]
    fn a_withheld_id_becomes_the_fixed_words_wherever_it_stands() {
        for (text, shown) in [
            ("See obs-a7x.", "See (record not shown)."),
            ("OBS-A7X's value", "(record not shown)'s value"),
            ("run `obs-a7x` now", "run `(record not shown)` now"),
            ("| obs-a7x | 3 |", "| (record not shown) | 3 |"),
            (
                "[obs-a7x](#obs-a7x)",
                "[(record not shown)](#(record not shown))",
            ),
            ("é obs-a7x é", "é (record not shown) é"),
            ("obs-a7x,obs-a7x", "(record not shown),(record not shown)"),
        ] {
            assert_eq!(reworded(text), shown);
        }
        let (_, ids) = replace_withheld("obs-a7x and obs-b2k", |_| true);
        assert_eq!(ids.len(), 2);
    }

    #[test]
    fn a_shown_id_a_longer_id_and_a_word_stay_as_written() {
        for text in [
            "obs-b2k is shown",
            "obs-a7x3 only starts the same",
            "xobs-a7x",
            "case-study and run-off",
            "obs-a7",
            // The words hold no ID, so replacing again changes nothing.
            NOT_SHOWN,
        ] {
            assert_eq!(reworded(text), text);
        }
    }

    #[test]
    fn a_json_escape_hides_no_id_and_the_text_stays_json() {
        let text = "one\nobs-a7x\ttwo \\obs-a7x \u{1}obs-a7x \"obs-a7x\"";
        let json = serde_json::to_vec(&serde_json::json!({ "text": text })).unwrap();
        let (out, ids) = replace(&json, true, |_| true);
        assert_eq!(ids.len(), 1);
        let value: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(value["text"], text.replace("obs-a7x", NOT_SHOWN));
    }
}
