//! Export identifiers: canonical, or remapped to opaque values for one
//! export (W11.13). Pure.
//!
//! Identifiers are metadata that travels with every export. A record ID
//! links the export to the case journal and to every other export of it,
//! and a case journal sequence or head hash tells how many events the case
//! holds, withheld ones included. So the audience sees them only when it
//! may:
//!
//! | Audience | Default | `--remap-ids` |
//! |---|---|---|
//! | `public` | remapped, always | remapped |
//! | `internal`, `restricted` | canonical | remapped |
//!
//! A **canonical** export names the case snapshot (case ID, sequence, head
//! hash) and shows record IDs as recorded; its manifest says that they are
//! the case's own.
//!
//! A **remapped** export is rewritten after its kind has planned it, so no
//! kind needs code of its own for it:
//!
//! - Every ID in every file name and file body (ADR 0026: `obs-a7x`, a
//!   known prefix, a dash and lowercase base36, bounded by characters that
//!   are not letters or digits) becomes an opaque ID of the same kind: an
//!   8-character keyed digest of the original. That covers each ID the
//!   case holds, and any other ID-shaped value whose hash has a digit, such
//!   as one quoted from evidence; a word such as `case-study` is not an ID.
//!   The same original always gives the same value within the export, so
//!   links, file names, frontmatter and manifest references still agree.
//! - The manifest names the **bundle**, not the journal: the case ID is the
//!   remapped one, the sequence is 0 and the head hash is a bundle digest.
//!   The pinned head hash and the planner's generation ID, wherever a kind
//!   printed them, become the bundle values too.
//! - The key is a digest of the kind, the audience and the pinned case head,
//!   which the audience never sees, so the mapping cannot be recomputed or
//!   inverted from the export, and two kinds or audiences of one snapshot do
//!   not share IDs. The same snapshot, kind and audience always give the
//!   same values, so the export stays deterministic.
//! - The canonical snapshot and every pair of the mapping go only to the
//!   publisher ([`Identifiers`], the command's receipt), never into the
//!   export.
//! - The rewritten plan is checked before it is accepted: no head hash of the
//!   case's verified chain (pinned or today's) and no ID the case holds may
//!   remain. A kind that prints a journal sequence must
//!   take it from [`super::ExportInput::snapshot`], which is 0 when
//!   remapped; numbers cannot be checked generically.
//! - Revision numbers stay as recorded (bn-18la): a manifest `RevisionRef`
//!   pairs the remapped ID with the record's own revision, public exports
//!   included. Every kind's files cite records as "revision N" too, where
//!   the cited and the current revision tell a reader that a citation went
//!   stale, so a number dropped from the manifest alone would hide nothing
//!   and leave the manifest disagreeing with the files it lists; and v1
//!   requires `revision` ≥ 1, so no value could mean "not disclosed" as
//!   `sequence` 0 does. A revision number counts revisions of the shown
//!   record itself, never of another record: adding records that bear on
//!   nothing shown moves no shown number (the count-inference test covers
//!   remapped exports).
//! - Times the workspace stamped on records follow [`super::RecordTimes`]:
//!   the day only when remapped, none for public.
//! - A remapped export is a review product: it cannot restore canonical
//!   state, so a resumable kind refuses it.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

use investigation_core::{command::RevisionRef, identity::Id, wire::Digest};
use investigation_store::journal::hash_bytes;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{ExportError, KindSpec, ManifestSnapshot};
use crate::{Audience, CaseSnapshot, PlanBuilder, RenderPlan};

/// Version of the remapping: key derivation, value shape and the channels it
/// rewrites. Part of the key, so a change gives new values.
pub const REMAP_VERSION: &str = "inv.export-remap.v1";

/// Whether an export shows canonical identifiers or opaque ones.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum IdentifierMode {
    /// Record IDs as recorded. The snapshot is the case journal's.
    Canonical,
    /// Opaque IDs assigned for this export only; the snapshot names the
    /// bundle, and the publisher keeps the mapping.
    Remapped,
}

impl IdentifierMode {
    /// The mode for `audience`: public is always remapped, and any audience
    /// is when `remap_ids` asks for it.
    pub const fn for_audience(audience: Audience, remap_ids: bool) -> Self {
        if remap_ids || matches!(audience, Audience::Public) {
            Self::Remapped
        } else {
            Self::Canonical
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Canonical => "canonical",
            Self::Remapped => "remapped",
        }
    }
}

/// What a kind may show of the export's identity: the snapshot the manifest
/// names and whether IDs are remapped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportIdentity {
    pub mode: IdentifierMode,
    /// The case snapshot when canonical; the bundle when remapped.
    pub snapshot: ManifestSnapshot,
}

/// The publisher's side of an export's identifiers: the canonical snapshot
/// and, when remapped, every ID pair the export uses. Never written into the
/// export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identifiers {
    mode: IdentifierMode,
    canonical: ManifestSnapshot,
    exported: ManifestSnapshot,
    /// Canonical ID to exported ID.
    pairs: BTreeMap<String, String>,
    reverse: BTreeMap<String, String>,
}

impl Identifiers {
    /// Canonical identifiers naming `snapshot`, for a plan that is never
    /// remapped (a workspace archive).
    pub(super) fn canonical_only(snapshot: ManifestSnapshot) -> Self {
        Self {
            mode: IdentifierMode::Canonical,
            canonical: snapshot.clone(),
            exported: snapshot,
            pairs: BTreeMap::new(),
            reverse: BTreeMap::new(),
        }
    }

    pub const fn mode(&self) -> IdentifierMode {
        self.mode
    }

    /// The case snapshot the export was rendered from.
    pub const fn canonical_snapshot(&self) -> &ManifestSnapshot {
        &self.canonical
    }

    /// The snapshot the export's manifest names.
    pub const fn exported_snapshot(&self) -> &ManifestSnapshot {
        &self.exported
    }

    /// Every pair, canonical to exported, in canonical order; empty when
    /// canonical.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.pairs
            .iter()
            .map(|(canonical, exported)| (canonical.as_str(), exported.as_str()))
    }

    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// The value the export shows for a canonical ID; the same value when
    /// canonical.
    pub fn exported<'a>(&'a self, canonical: &'a str) -> Option<&'a str> {
        match self.mode {
            IdentifierMode::Canonical => Some(canonical),
            IdentifierMode::Remapped => self.pairs.get(canonical).map(String::as_str),
        }
    }

    /// The canonical ID behind a value the export shows.
    pub fn canonical<'a>(&'a self, exported: &'a str) -> Option<&'a str> {
        match self.mode {
            IdentifierMode::Canonical => Some(exported),
            IdentifierMode::Remapped => self.reverse.get(exported).map(String::as_str),
        }
    }

    /// `bytes` of the export with every exported ID put back to its
    /// canonical value, and the bundle head hash to the case head. For the
    /// publisher only.
    pub fn restore(&self, bytes: &[u8]) -> Vec<u8> {
        if self.mode == IdentifierMode::Canonical {
            return bytes.to_vec();
        }
        let restored = rewrite_ids(bytes, |id| {
            let text = id.to_string();
            Ok(self.reverse.get(&text).cloned().unwrap_or(text))
        })
        .unwrap_or_else(|_: ExportError| bytes.to_vec());
        replace_all(
            &restored,
            hex(&self.exported.head_hash).as_bytes(),
            hex(&self.canonical.head_hash).as_bytes(),
        )
    }
}

/// Builds an export's identifiers while it is planned.
pub(super) struct Remapper {
    mode: IdentifierMode,
    /// Hex key; empty when canonical.
    key: String,
    canonical: ManifestSnapshot,
    exported: ManifestSnapshot,
    pairs: BTreeMap<String, String>,
    /// Exported ID to canonical ID, also to refuse a collision.
    reverse: BTreeMap<String, String>,
    /// Every ID the case holds: rewritten wherever it appears, and refused
    /// if one remains.
    known: BTreeSet<Id>,
}

impl Remapper {
    pub(super) fn new(
        kind: &KindSpec,
        case: &CaseSnapshot,
        audience: Audience,
        mode: IdentifierMode,
    ) -> Result<Self, ExportError> {
        let canonical = ManifestSnapshot {
            case_id: case.case_id(),
            sequence: case.head().sequence,
            head_hash: case.head().head_hash.clone(),
        };
        let mut remapper = Self {
            mode,
            key: String::new(),
            exported: canonical.clone(),
            canonical,
            pairs: BTreeMap::new(),
            reverse: BTreeMap::new(),
            known: BTreeSet::new(),
        };
        if mode == IdentifierMode::Canonical {
            return Ok(remapper);
        }
        if kind.product.resumable() {
            return Err(ExportError::RemapResumable { kind: kind.name });
        }
        remapper.key = hex(&hash_bytes(
            format!(
                "{REMAP_VERSION}\nkind {}\naudience {}\ncase {}\nsequence {}\nhead {}\n",
                kind.name,
                audience.as_str(),
                remapper.canonical.case_id,
                remapper.canonical.sequence,
                remapper.canonical.head_hash,
            )
            .as_bytes(),
        ))
        .to_owned();
        remapper.exported = ManifestSnapshot {
            case_id: remapper.id(remapper.canonical.case_id)?,
            sequence: 0,
            head_hash: remapper.derived("bundle"),
        };
        Ok(remapper)
    }

    pub(super) fn identity(&self) -> ExportIdentity {
        ExportIdentity {
            mode: self.mode,
            snapshot: self.exported.clone(),
        }
    }

    pub(super) fn exported_snapshot(&self) -> &ManifestSnapshot {
        &self.exported
    }

    fn remapped(&self) -> bool {
        self.mode == IdentifierMode::Remapped
    }

    /// A digest of the key and `label`: the bundle head and the like.
    fn derived(&self, label: &str) -> Digest {
        hash_bytes(format!("{}\n{label}\n", self.key).as_bytes())
    }

    /// The ID the export shows for `id`.
    pub(super) fn id(&mut self, id: Id) -> Result<Id, ExportError> {
        if !self.remapped() {
            return Ok(id);
        }
        let canonical = id.to_string();
        if let Some(known) = self.pairs.get(&canonical) {
            return Ok(known.parse().expect("a remapped value is an ID"));
        }
        let exported = Id::derived(
            id.kind(),
            format!("{}\nid {canonical}\n", self.key).as_bytes(),
        );
        let opaque = exported.to_string();
        if self.reverse.contains_key(&opaque) {
            return Err(ExportError::IdentifierRefused {
                path: String::new(),
                reason: "two identifiers would share one remapped value",
            });
        }
        self.reverse.insert(opaque.clone(), canonical.clone());
        self.pairs.insert(canonical, opaque);
        Ok(exported)
    }

    /// The reference the manifest shows: the remapped ID at the record's own
    /// revision, which is kept (see the module documentation).
    pub(super) fn reference(&mut self, reference: RevisionRef) -> Result<RevisionRef, ExportError> {
        Ok(RevisionRef {
            id: self.id(reference.id)?,
            revision: reference.revision,
        })
    }

    /// Rewrite every file name and body of `files`, then check that nothing
    /// canonical remains. `chain` lists every head hash the case's verified
    /// journal has had, pinned and today; `ids` every record ID of the case.
    /// Neither may appear.
    /// Every file a kind copied verbatim ([`Verbatim`]) must still hash to
    /// its recorded digest afterwards, or the plan is refused: a remap never
    /// ships altered evidence.
    pub(super) fn plan(
        &mut self,
        files: RenderPlan,
        chain: &[&Digest],
        ids: impl Iterator<Item = Id>,
        verbatim: &Verbatim,
    ) -> Result<RenderPlan, ExportError> {
        if !self.remapped() {
            verbatim.check(files.entries().iter().map(|entry| {
                (
                    entry.path().as_str(),
                    entry.path().as_str(),
                    entry.content(),
                )
            }))?;
            return Ok(files);
        }
        let head = (
            hex(&self.canonical.head_hash).to_owned(),
            hex(&self.exported.head_hash).to_owned(),
        );
        let generation_id = files.generation().id().to_owned();
        let generation = (
            generation_id.trim_start_matches("gen_").to_owned(),
            hex(&self.derived(&format!("generation {generation_id}"))).to_owned(),
        );
        self.known.extend(ids);
        self.known.insert(self.canonical.case_id);
        let mut rewritten = Vec::with_capacity(files.entries().len());
        for entry in files.entries() {
            let path = self.text(entry.path().as_str().as_bytes(), &head, &generation)?;
            let path = String::from_utf8(path).expect("a rewritten path stays UTF-8");
            let content = self.text(entry.content(), &head, &generation)?;
            let projects = entry.projects().map(|id| self.id(id)).transpose()?;
            rewritten.push((
                entry.phase(),
                crate::PlanPath::new(path)?,
                content,
                projects,
            ));
        }
        let mut canonical: BTreeSet<Id> = self.known.clone();
        canonical.extend(
            self.pairs
                .keys()
                .filter_map(|value| value.parse::<Id>().ok()),
        );
        let mut runs = Runs::default();
        for (_, path, content, _) in &rewritten {
            runs.add(path.as_str(), path.as_str().as_bytes());
            runs.add(path.as_str(), content);
        }
        runs.check(chain, &canonical)?;
        verbatim.check(files.entries().iter().zip(&rewritten).map(
            |(entry, (_, path, content, _))| {
                (entry.path().as_str(), path.as_str(), content.as_slice())
            },
        ))?;
        let mut builder = PlanBuilder::new(files.generation().clone());
        for (phase, path, content, projects) in rewritten {
            builder.add(phase, path, content, projects)?;
        }
        Ok(builder.finish())
    }

    /// One line of text the kind wrote beside its files, such as a
    /// report's status (bn-3hne), with the record IDs rewritten as
    /// [`Self::plan`] rewrote the files'. Unchanged when nothing is
    /// remapped. Call it after [`Self::plan`].
    pub(super) fn line(&mut self, line: &str) -> Result<String, ExportError> {
        if !self.remapped() {
            return Ok(line.to_owned());
        }
        let rewritten = rewrite_ids(line.as_bytes(), |id| {
            let text = id.to_string();
            if self.reverse.contains_key(&text)
                || !(self.known.contains(&id) || id.hash().bytes().any(|b| b.is_ascii_digit()))
            {
                return Ok(text);
            }
            Ok(self.id(id)?.to_string())
        })?;
        Ok(String::from_utf8(rewritten).expect("a rewritten line stays UTF-8"))
    }

    fn text(
        &mut self,
        bytes: &[u8],
        head: &(String, String),
        generation: &(String, String),
    ) -> Result<Vec<u8>, ExportError> {
        let rewritten = rewrite_ids(bytes, |id| {
            let text = id.to_string();
            // A value the kind took from `ExportInput::snapshot` is already
            // remapped; rewriting is idempotent. A word that only looks
            // like an ID stays as written.
            if self.reverse.contains_key(&text)
                || !(self.known.contains(&id) || id.hash().bytes().any(|b| b.is_ascii_digit()))
            {
                return Ok(text);
            }
            Ok(self.id(id)?.to_string())
        })?;
        let rewritten = replace_all(&rewritten, head.0.as_bytes(), head.1.as_bytes());
        Ok(replace_all(
            &rewritten,
            generation.0.as_bytes(),
            generation.1.as_bytes(),
        ))
    }

    pub(super) fn finish(self) -> Identifiers {
        Identifiers {
            mode: self.mode,
            canonical: self.canonical,
            exported: self.exported,
            pairs: self.pairs,
            reverse: self.reverse,
        }
    }
}

/// The files a kind copied byte for byte from retained evidence, by planned
/// path, with the digest they must keep (bn-397s) and the record that holds
/// them, which a refusal names (bn-1baz). A kind reports each
/// through [`super::ExportInput::copied_verbatim`]; the remapper checks them
/// after rewriting.
#[derive(Debug, Default)]
pub struct Verbatim(RefCell<BTreeMap<String, (Digest, Id)>>);

impl Verbatim {
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn report(&self, path: &str, digest: Digest, held_by: Id) {
        self.0
            .borrow_mut()
            .insert(path.to_owned(), (digest, held_by));
    }

    /// The record whose retained bytes the file planned at `path` copies;
    /// `None` when it is not a copy.
    pub(super) fn held_by(&self, path: &str) -> Option<Id> {
        self.0.borrow().get(path).map(|(_, held_by)| *held_by)
    }

    /// `entries` as (planned path, written path, written bytes): every
    /// reported path must be written and hash to its digest.
    fn check<'e>(
        &self,
        entries: impl Iterator<Item = (&'e str, &'e str, &'e [u8])>,
    ) -> Result<(), ExportError> {
        let expected = self.0.borrow();
        let mut seen = 0;
        for (planned, written, bytes) in entries {
            let Some((digest, _)) = expected.get(planned) else {
                continue;
            };
            seen += 1;
            if &hash_bytes(bytes) != digest {
                return Err(ExportError::IdentifierRefused {
                    path: written.to_owned(),
                    reason: "bytes copied verbatim would no longer match their recorded digest",
                });
            }
        }
        if seen == expected.len() {
            Ok(())
        } else {
            Err(ExportError::IdentifierRefused {
                path: String::new(),
                reason: "a file reported as copied verbatim is not in the plan",
            })
        }
    }
}

/// Whether remapping an export of `case` rewrites something in `bytes`: an
/// ID, by the rule of [`Remapper::text`], or the pinned head hash.
pub(super) fn remap_alters(case: &CaseSnapshot, bytes: &[u8]) -> bool {
    id_tokens(bytes).any(|(_, _, id)| {
        case.state().current(id).is_some() || id.hash().bytes().any(|b| b.is_ascii_digit())
    }) || hex_runs(bytes, 64).contains(hex(&case.head().head_hash))
}

/// Whether `bytes` may hold an identifier a remap would rewrite: a run of
/// 32 or more hex digits (a digest, a head hash) or an ID-shaped value
/// (ADR 0026). Bytes that hold none are left unchanged by a remap.
pub(crate) fn may_hold_identifier(bytes: &[u8]) -> bool {
    let mut run = 0usize;
    for byte in bytes {
        run = if byte.is_ascii_hexdigit() { run + 1 } else { 0 };
        if run >= 32 {
            return true;
        }
    }
    // An ID typed in capitals is still the ID.
    id_tokens(&bytes.to_ascii_lowercase()).next().is_some()
}

/// The 64-digit hex runs and the IDs of a plan, each with the first file
/// that holds it, so the plan is checked against the case once, not per
/// file.
#[derive(Default)]
struct Runs {
    digests: BTreeMap<String, String>,
    ids: BTreeMap<Id, String>,
}

impl Runs {
    fn add(&mut self, path: &str, bytes: &[u8]) {
        for run in hex_runs(bytes, 64) {
            self.digests.entry(run).or_insert_with(|| path.to_owned());
        }
        for (_, _, id) in id_tokens(&bytes.to_ascii_lowercase()) {
            self.ids.entry(id).or_insert_with(|| path.to_owned());
        }
    }

    /// Refuse when a verified head hash of the case, or an ID the case
    /// holds, remains.
    fn check(&self, chain: &[&Digest], canonical: &BTreeSet<Id>) -> Result<(), ExportError> {
        let refused = |path: &String, reason| {
            Err(ExportError::IdentifierRefused {
                path: path.clone(),
                reason,
            })
        };
        if !self.digests.is_empty()
            && let Some(path) = chain
                .iter()
                .find_map(|digest| self.digests.get(hex(digest)))
        {
            return refused(
                path,
                "a case journal head hash would remain in a remapped export",
            );
        }
        if let Some(path) = self
            .ids
            .iter()
            .find_map(|(id, path)| canonical.contains(id).then_some(path))
        {
            return refused(
                path,
                "a canonical identifier would remain in a remapped export",
            );
        }
        Ok(())
    }
}

/// The lowercase runs of exactly `length` hex digits, bounded by non-hex
/// letters or digits.
fn hex_runs(bytes: &[u8], length: usize) -> BTreeSet<String> {
    let mut runs = BTreeSet::new();
    let mut start = 0;
    while start < bytes.len() {
        if !bytes[start].is_ascii_hexdigit() {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
            end += 1;
        }
        let bounded = (start == 0 || !bytes[start - 1].is_ascii_alphanumeric())
            && (end == bytes.len() || !bytes[end].is_ascii_alphanumeric());
        if end - start == length && bounded {
            runs.insert(String::from_utf8_lossy(&bytes[start..end]).to_ascii_lowercase());
        }
        start = end;
    }
    runs
}

/// The hex digits of a digest, without `sha256:`.
fn hex(digest: &Digest) -> &str {
    digest.as_str().trim_start_matches("sha256:")
}

/// Every ID-shaped value in `bytes` (ADR 0026), as (start, end, ID): a
/// known prefix, a dash and 3 to 12 lowercase base36 characters, bounded on
/// both sides by bytes that are not ASCII letters or digits.
pub(crate) fn id_tokens(bytes: &[u8]) -> impl Iterator<Item = (usize, usize, Id)> + '_ {
    let mut index = 0;
    std::iter::from_fn(move || {
        while index < bytes.len() {
            let start = index;
            if !bytes[start].is_ascii_lowercase()
                || (start > 0 && bytes[start - 1].is_ascii_alphanumeric())
            {
                index += 1;
                continue;
            }
            let mut dash = start;
            while dash < bytes.len() && bytes[dash].is_ascii_lowercase() {
                dash += 1;
            }
            if dash >= bytes.len() || bytes[dash] != b'-' {
                index = dash.max(start + 1);
                continue;
            }
            let mut end = dash + 1;
            while end < bytes.len()
                && (bytes[end].is_ascii_lowercase() || bytes[end].is_ascii_digit())
            {
                end += 1;
            }
            index = dash + 1;
            if end < bytes.len() && bytes[end].is_ascii_alphanumeric() {
                continue;
            }
            let Ok(text) = std::str::from_utf8(&bytes[start..end]) else {
                continue;
            };
            if let Ok(id) = text.parse::<Id>() {
                index = end;
                return Some((start, end, id));
            }
        }
        None
    })
}

/// `bytes` with every ID-shaped value replaced by `map` of it.
fn rewrite_ids(
    bytes: &[u8],
    mut map: impl FnMut(Id) -> Result<String, ExportError>,
) -> Result<Vec<u8>, ExportError> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut last = 0;
    for (start, end, id) in id_tokens(bytes).collect::<Vec<_>>() {
        out.extend_from_slice(&bytes[last..start]);
        out.extend_from_slice(map(id)?.as_bytes());
        last = end;
    }
    out.extend_from_slice(&bytes[last..]);
    Ok(out)
}

/// `bytes` with every occurrence of `from`, in either letter case, replaced
/// by `to`.
fn replace_all(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    if from.is_empty() || bytes.len() < from.len() {
        return bytes.to_vec();
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes.len() - index >= from.len()
            && bytes[index..index + from.len()].eq_ignore_ascii_case(from)
        {
            out.extend_from_slice(to);
            index += from.len();
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verbatim_copy_must_be_planned_and_keep_its_digest() {
        let verbatim = Verbatim::new();
        let artifact = "art-a7x".parse().unwrap();
        verbatim.report("runs/0001/files/out.json", hash_bytes(b"exact\n"), artifact);
        assert_eq!(verbatim.held_by("runs/0001/files/out.json"), Some(artifact));
        assert_eq!(verbatim.held_by("producer-bundle.json"), None);
        let path = "runs/0001/files/out.json";
        assert!(
            verbatim
                .check([(path, path, &b"exact\n"[..])].into_iter())
                .is_ok()
        );
        // Rewritten bytes, or a copy that is not planned at all, refuse.
        assert!(matches!(
            verbatim.check([(path, path, &b"altered\n"[..])].into_iter()),
            Err(ExportError::IdentifierRefused { path: written, .. }) if written == path
        ));
        assert!(verbatim.check(std::iter::empty()).is_err());
        assert!(Verbatim::new().check(std::iter::empty()).is_ok());
    }

    #[test]
    fn bytes_that_hold_no_identifier_are_told_apart_from_those_that_may() {
        assert!(!may_hold_identifier(
            b"{\"metric\":\"latency.p99\",\"value\":18.7}"
        ));
        assert!(may_hold_identifier(b"x obs-a7x3 y"));
        assert!(may_hold_identifier(b"[[Records/obs-a7x|t]]"));
        assert!(may_hold_identifier(b"0123456789ABCDEF0123456789abcdef"));
        assert!(!may_hold_identifier(b"0123456789abcdef0123456789abcde"));
        // Case does not hide an ID; a letter before it, a short hash or an
        // unknown kind makes it no ID.
        assert!(may_hold_identifier(b"OBS-A7X"));
        assert!(!may_hold_identifier(b"xobs-a7x, obs-a7, obs-, unknown-a7x"));
    }

    const OBS: &str = "obs-a7x3";
    const CASE: &str = "case-k2m";

    fn remapper(key: &str) -> Remapper {
        let canonical = ManifestSnapshot {
            case_id: CASE.parse().unwrap(),
            sequence: 12,
            head_hash: hash_bytes(b"head"),
        };
        Remapper {
            mode: IdentifierMode::Remapped,
            key: key.to_owned(),
            exported: canonical.clone(),
            canonical,
            pairs: BTreeMap::new(),
            reverse: BTreeMap::new(),
            known: BTreeSet::from([CASE.parse().unwrap(), "obs-abc".parse().unwrap()]),
        }
    }

    fn rewrite(remapper: &mut Remapper, text: &str) -> String {
        let none = (String::from("-"), String::from("-"));
        String::from_utf8(remapper.text(text.as_bytes(), &none, &none).unwrap()).unwrap()
    }

    #[test]
    fn every_occurrence_of_one_id_gets_one_opaque_value_and_links_still_agree() {
        let mut remapper = remapper("k1");
        let note = format!("[[Records/{OBS}|title]] {OBS} `{OBS}` see ref:{OBS}.");
        let path = format!("Records/{OBS}.md");
        let rewritten = rewrite(&mut remapper, &note);
        let rewritten_path = rewrite(&mut remapper, &path);
        assert!(!rewritten.contains(OBS), "{rewritten}");
        let opaque = remapper.pairs[OBS].clone();
        assert_eq!(rewritten_path, format!("Records/{opaque}.md"));
        assert!(rewritten.contains(&format!("[[Records/{opaque}|title]]")));
        assert_eq!(rewritten.matches(&opaque).count(), 4, "{rewritten}");
        let id: Id = opaque.parse().unwrap();
        assert_eq!(id.kind(), investigation_core::identity::Kind::Observation);
        // The private side puts it back.
        let identifiers = remapper.finish();
        assert_eq!(identifiers.canonical(&opaque), Some(OBS));
        let restored = String::from_utf8(identifiers.restore(rewritten.as_bytes())).unwrap();
        assert!(restored.contains(&format!("[[Records/{OBS}|title]]")));
        assert!(!restored.contains(&opaque));
    }

    #[test]
    fn values_depend_on_the_key_and_nothing_else() {
        let text = format!("{CASE} {OBS}");
        let first = rewrite(&mut remapper("k1"), &text);
        assert_eq!(first, rewrite(&mut remapper("k1"), &text));
        assert_ne!(first, rewrite(&mut remapper("k2"), &text));
    }

    #[test]
    fn a_value_already_remapped_is_left_as_it_is() {
        let mut remapper = remapper("k1");
        let case: Id = CASE.parse().unwrap();
        let shown = remapper.id(case).unwrap().to_string();
        let text = format!("{shown} and {CASE}");
        assert_eq!(
            rewrite(&mut remapper, &text),
            format!("{shown} and {shown}")
        );
    }

    #[test]
    fn only_bounded_ids_are_rewritten_and_words_stay() {
        let mut remapper = remapper("k1");
        // The case's own three-letter ID is rewritten; a word is not.
        assert_ne!(rewrite(&mut remapper, "obs-abc"), "obs-abc");
        let mut remapper = self::remapper("k1");
        let embedded = format!("x{OBS}");
        for text in [
            embedded.as_str(),
            "obs-a7x3Z",
            "case-study and run-off",
            "OBS-A7X3",
            "obs_a7x3",
            "not an id",
        ] {
            assert_eq!(rewrite(&mut remapper, text), text);
        }
        assert!(remapper.pairs.is_empty());
    }

    #[test]
    fn a_head_hash_or_a_canonical_id_left_behind_is_refused() {
        let canonical = BTreeSet::from([OBS.parse::<Id>().unwrap()]);
        let head = hash_bytes(b"older head");
        let check = |text: &str, chain: &[&Digest]| {
            let mut runs = Runs::default();
            runs.add("a.md", text.as_bytes());
            runs.check(chain, &canonical)
        };
        let error = check(&format!("reviewed at {head}"), &[&head]).unwrap_err();
        assert!(matches!(error, ExportError::IdentifierRefused { ref path, .. } if path == "a.md"));
        assert!(check(&format!("id {OBS}"), &[]).is_err());
        assert!(check("nothing here", &[&head]).is_ok());
    }
}
