//! `--under ID`: read only the thread of one record (bn-34a9).

use std::collections::BTreeSet;

use investigation_core::{
    identity::{Id, ResolveError, resolve_prefix},
    state::State,
    thread::LinkIndex,
    wire::{ErrorCode, Failure},
};

/// The thread a read is limited to.
pub(crate) struct Scope {
    pub(crate) root: Id,
    pub(crate) thread: BTreeSet<Id>,
    pub(crate) links: LinkIndex,
}

/// The option help every `--under` carries.
pub(crate) const UNDER_HELP: &str =
    "Only records tied to this record by citations, in either direction";

const FINDS_IDS: &str = "search WORDS or NOUN list finds record IDs.";

impl Scope {
    /// How many records of each kind the thread holds, by kind prefix.
    pub(crate) fn by_kind(&self) -> serde_json::Value {
        let mut counts = std::collections::BTreeMap::new();
        for id in &self.thread {
            *counts.entry(id.kind().prefix()).or_insert(0usize) += 1;
        }
        serde_json::json!(counts)
    }

    /// Resolve `selector` (a full ID or unique typed prefix) among the current
    /// records of `case` and walk its thread.
    pub(crate) fn resolve(state: &State, case: Id, selector: &str) -> Result<Self, Failure> {
        let candidates = state
            .records()
            .filter(|record| record.header.case_id == case)
            .map(|record| record.header.id);
        let root = resolve_prefix(selector, candidates).map_err(|error| match error {
            ResolveError::InvalidPrefix => Failure::new(
                ErrorCode::InvalidInput,
                format!(
                    "--under takes a record ID or unique typed prefix such as q-iz8. {FINDS_IDS}"
                ),
            )
            .at("--under"),
            ResolveError::NotFound => Failure::new(
                ErrorCode::UnknownReference,
                format!("No current record of the selected case matches {selector}. {FINDS_IDS}"),
            )
            .at("--under"),
            ResolveError::Ambiguous(candidates) => {
                crate::views::ambiguous_reference(state, &candidates, "--under", "Use a full ID.")
            }
        })?;
        let links = LinkIndex::build(state, case);
        let thread = links.thread(root);
        Ok(Self {
            root,
            thread,
            links,
        })
    }
}
