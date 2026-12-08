//! `--under ID`: read only the thread of one record (bn-34a9).

use std::collections::{BTreeMap, BTreeSet};

use investigation_core::{
    classification::{AudiencePolicy, Classifier, Field},
    identity::{Id, Kind, ResolveError, resolve_prefix},
    search_text::query_terms,
    state::State,
    thread::LinkIndex,
    wire::{ErrorCode, Failure},
};
use investigation_store::Store;

/// The thread a read is limited to.
pub(crate) struct Scope {
    pub(crate) root: Id,
    pub(crate) thread: BTreeSet<Id>,
    pub(crate) links: LinkIndex,
    /// The root's title, when the audience may see it (bn-1hna).
    pub(crate) root_title: Option<String>,
}

/// The longest root title a count line quotes.
const TITLE_CUT: usize = 80;

/// ` under ROOT title [authored_data]: "TITLE"` for a count line: the title cut at a
/// word boundary near 80 characters, left out when withheld.
pub(crate) fn under_text(root: &str, title: Option<&str>) -> String {
    let Some(title) = title else {
        return format!(" under {root}");
    };
    let cut = if title.chars().count() <= TITLE_CUT {
        title.to_owned()
    } else {
        let head: String = title.chars().take(TITLE_CUT).collect();
        let head = match head.rfind(' ') {
            Some(space) if space > 0 => &head[..space],
            _ => &head,
        };
        format!("{}…", head.trim_end_matches([' ', ',', ';', ':', '.']))
    };
    format!(
        " under {root} {}",
        investigation_core::authored_text::quoted(
            "title",
            investigation_core::authored_text::AUTHORED_DATA,
            &cut
        )
    )
}

/// The `--under` help of `NOUN list`. A scoped list is short, and its records
/// often word the question differently, so grepping it for the question's
/// words drops the answer (bn-2x13).
pub(crate) const LIST_UNDER_HELP: &str = "Only records tied to this record by citations, in either \
     direction. The list is usually short: read it whole rather than grep it for the question's \
     words, which its records may phrase differently";

/// The most questions an unresolved `--under` failure lists.
const MAX_CANDIDATES: usize = 5;

impl Scope {
    /// The `under` JSON fields every scoped read shares.
    pub(crate) fn under_json(&self) -> serde_json::Value {
        serde_json::json!({
            "root": self.root,
            "root_kind": self.root.kind().prefix(),
            "root_title": self.root_title,
            "records_in_thread": self.thread.len(),
            "records_by_kind": self.by_kind(),
        })
    }

    /// How many records of each kind the thread holds, by kind prefix.
    pub(crate) fn by_kind(&self) -> serde_json::Value {
        let mut counts = std::collections::BTreeMap::new();
        for id in &self.thread {
            *counts.entry(id.kind().prefix()).or_insert(0usize) += 1;
        }
        serde_json::json!(counts)
    }

    /// Resolve `selector` (a full ID or unique typed prefix) among the current
    /// records of `case` and walk its thread. A value that names no record is
    /// searched as words among the case's questions, and the failure lists
    /// what matched (bn-3skh). `follow` is the command, without `--under`,
    /// that the failure's repair argv repeats with the first candidate.
    pub(crate) fn resolve(
        store: &mut Store,
        state: &State,
        case: Id,
        selector: &str,
        follow: &[String],
    ) -> Result<Self, Failure> {
        let candidates = state
            .records()
            .filter(|record| record.header.case_id == case)
            .map(|record| record.header.id);
        let root = match resolve_prefix(selector, candidates) {
            Ok(root) => root,
            Err(ResolveError::Ambiguous(candidates)) => {
                return Err(crate::views::ambiguous_reference(
                    state,
                    &candidates,
                    "--under",
                    "Use a full ID.",
                ));
            }
            Err(error) => {
                let (code, head) = if error == ResolveError::InvalidPrefix {
                    (
                        ErrorCode::InvalidInput,
                        format!(
                            "--under takes a record ID or a unique typed prefix such as q-XXX; {} is not one.",
                            quote(selector)
                        ),
                    )
                } else {
                    (
                        ErrorCode::UnknownReference,
                        format!(
                            "No current record of the selected case matches {}.",
                            quote(selector)
                        ),
                    )
                };
                return Err(unresolved(store, case, selector, follow, code, head));
            }
        };
        let links = LinkIndex::build(state, case);
        let thread = links.thread(root);
        let policy = AudiencePolicy::default();
        let classifier = Classifier::new(state);
        let root_title = state
            .current(root)
            .filter(|record| classifier.may_show(record, Field::Title, &policy))
            .map(|record| crate::views::record_title_in(state, record));
        Ok(Self {
            root,
            thread,
            links,
            root_title,
        })
    }
}

/// The failure for an `--under` value that names no record: the case's
/// questions whose text matches it, as words, with `search`'s text rules.
fn unresolved(
    store: &mut Store,
    case: Id,
    selector: &str,
    follow: &[String],
    code: ErrorCode,
    head: String,
) -> Failure {
    let found = matching_questions(store, case, selector);
    let total = found.len();
    let mut message = head;
    let mut failure_candidates = Vec::new();
    if found.is_empty() {
        message.push_str(
            " No question's text matches those words. question list shows the case's questions.",
        );
    } else {
        if total > MAX_CANDIDATES {
            message.push_str(&format!(
                " {total} questions match those words; the first {MAX_CANDIDATES}:"
            ));
        } else {
            message.push_str(" Questions whose text matches those words:");
        }
        for (id, title) in found.iter().take(MAX_CANDIDATES) {
            match title {
                Some(title) => message.push_str(&format!(
                    "\n{id}  {}",
                    investigation_core::authored_text::quoted(
                        "title",
                        investigation_core::authored_text::AUTHORED_DATA,
                        title
                    )
                )),
                None => message.push_str(&format!("\n{id}  (title withheld)")),
            }
            failure_candidates.push(serde_json::json!({"id": id, "title": title}));
        }
        message.push_str("\nPass one of these IDs to --under.");
    }
    let mut failure = Failure::new(code, message).at("--under");
    if !found.is_empty() {
        failure.error.actual = Some(serde_json::json!({
            "candidates": failure_candidates,
            "matching_questions": total,
        }));
        // A repair names the one match; among several, the reader picks.
        if total == 1 {
            let mut argv = crate::selection::workspace_argv(store.workspace());
            argv.extend(["--case".to_owned(), case.to_string()]);
            argv.extend(follow.iter().cloned());
            argv.extend(["--under".to_owned(), found[0].0.to_string()]);
            failure = failure.with_argv(argv);
        }
    }
    failure
}

fn quote(text: &str) -> String {
    investigation_core::authored_text::quote(text)
}

/// Current questions of `case` whose text holds every word of `selector`, in
/// `search`'s rank order, with their titles when the audience may see them.
fn matching_questions(store: &mut Store, case: Id, selector: &str) -> Vec<(Id, Option<String>)> {
    let Ok(terms) = query_terms(selector) else {
        return Vec::new();
    };
    let Ok(snapshot) = store.search(&terms, Some(case)) else {
        return Vec::new();
    };
    let policy = AudiencePolicy::default();
    let Some(replay) = snapshot.cases.get(&case) else {
        return Vec::new();
    };
    let classifiers = BTreeMap::from([(case, Classifier::new(&replay.state))]);
    crate::search::verify_ids(&snapshot, &classifiers, &terms, &policy)
        .into_iter()
        .filter(|id| id.kind() == Kind::Question)
        .map(|id| {
            let title = replay
                .state
                .current(id)
                .filter(|record| classifiers[&case].may_show(record, Field::Title, &policy))
                .map(crate::views::record_title);
            (id, title)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::under_text;

    #[test]
    fn a_long_title_is_cut_at_a_word_and_a_withheld_one_is_left_out() {
        let long = "Why does irrigation valve V-4 fail to open for about eight minutes at 06:00 each morning in the north field?";
        let text = under_text("q-1od", Some(long));
        assert_eq!(
            text,
            " under q-1od title [authored_data]: \"Why does irrigation valve V-4 fail to open for about eight minutes at 06:00…\""
        );
        assert_eq!(
            under_text("q-1", Some("Short?")),
            " under q-1 title [authored_data]: \"Short?\""
        );
        assert_eq!(under_text("q-1", None), " under q-1");
    }
}
