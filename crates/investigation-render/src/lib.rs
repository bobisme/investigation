//! Planning files from verified canonical snapshots: exports, reports and
//! the web viewer's pages. Everything here reads the journal through the
//! store and writes only into a new export directory; nothing is a second
//! source of truth.
//!
//! ```text
//!  journal ──Store::cases()──▶ VerifiedSnapshot          commit lock held only while reading
//!                                   │
//!            export::KINDS[kind].renderer.plan(...)       pure: no filesystem, clock or randomness
//!                                   ▼
//!                       RenderPlan { generation, entries: [{path, content, sha256}] }
//!                                   │
//!            export::write_export(...)                    a new directory, files by temp + rename
//! ```
//!
//! - [`snapshot`]: [`VerifiedSnapshot`] is the only planner input from disk.
//!   It is read once under the store's commit lock, which is released
//!   before any planning starts.
//! - [`plan`]: [`RenderPlan`] is plain data with a stable order. The same
//!   snapshot and policy yield a byte-identical plan.
//! - The record notes ([`note`], [`templates`], `records`, [`evidence`],
//!   [`layout`]): one Markdown note per record, the case Overview and the
//!   static table views. They are no longer published as a vault (ADR
//!   0043); the web export plans them for its audience and renders them as
//!   HTML ([`export::web`]). Authored text passes through the
//!   context-specific escapers in [`text`] and [`yaml`].
//! - [`policy`]: [`ViewPolicy`] carries the audience a plan is built for.
//! - Classification-aware planning: notes ask the core `Classifier` per
//!   field through [`note::NoteContext`]. Effective state is computed on the
//!   full snapshot first, so a visible record never reads stronger than it
//!   is. `tests/audience_policy.rs` scans every planned byte per audience.
//! - Exports ([`export`]): `export --kind KIND` pins one case to a verified
//!   head, plans a registered kind's files with the same pure planning and
//!   audience classification, and writes them with an
//!   `inv.export-manifest.v1` manifest into a fresh destination, never over
//!   anything. Kinds plug in through [`export::KINDS`].
//! - [`citation`]: the one resolution of what a record cites, for every
//!   read surface; [`migrate`]: workspace format migrations.

pub(crate) mod atomic;
pub mod citation;
pub mod error;
pub mod evidence;
pub mod export;
pub(crate) mod human_files;
pub mod layout;
pub mod marker;
pub mod migrate;
pub mod note;
pub mod plan;
pub mod policy;
pub(crate) mod records;
pub mod snapshot;
pub mod templates;
pub mod text;
pub mod yaml;

pub use error::RenderError;
pub use plan::{
    Generation, Phase, PlanBuilder, PlanEntry, PlanPath, RENDERER_VERSION, RenderPlan, render,
};
pub use policy::{Audience, ViewPolicy};
pub use snapshot::{CaseSnapshot, VerifiedSnapshot};
