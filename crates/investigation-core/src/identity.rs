//! Typed short identifiers (ADR 0026): `<prefix>-<hash>`, such as `obs-a7x`.
//! The prefix names the record kind and the hash is lowercase base36 from
//! the owner's `terseid` crate. IDs identify records; they carry no time and
//! do not establish causality or order. Order comes from the journal
//! (acceptance sequence, then the order a transaction created its records).
//!
//! An ID is unique within its workspace. Only the workspace's single writer
//! mints IDs, under its commit lock, and it asks the workspace whether each
//! candidate is taken. The hash length grows with the number of IDs of that
//! kind the workspace holds (terseid's birthday bound), so a small case keeps
//! three-character hashes.
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{
    collections::BTreeSet,
    fmt,
    str::FromStr,
    sync::{Mutex, PoisonError},
};

/// The fewest hash characters an ID has.
pub const MIN_HASH_LEN: usize = 3;
/// The most hash characters an ID has. terseid's generator stays at or
/// below this length unless every candidate it tries up to 12 characters is
/// taken; minting refuses its last-resort forms instead.
pub const MAX_HASH_LEN: usize = 12;
/// The longest hash terseid's adaptive length chooses before its fallbacks.
const ADAPTIVE_MAX_HASH_LEN: usize = 8;

/// The published pattern of every ID.
pub const ID_PATTERN: &str = "^(case|q|src|art|obs|hyp|asm|opt|crit|cmp|assess|concl|dec|rev|obj|ann|retro|inq|run|rpt|tx|handle|checkpoint|import|ws)-[0-9a-z]{3,12}$";

impl schemars::JsonSchema for Id {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Id".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type":"string", "pattern": ID_PATTERN})
    }
}

/// Prefixes not explicitly illustrated in the plan are conventional and provisional.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Kind {
    Case,
    Question,
    Source,
    Artifact,
    Observation,
    Hypothesis,
    Assumption,
    Option,
    Criterion,
    Comparison,
    Assessment,
    Conclusion,
    Decision,
    Review,
    Objection,
    Annotation,
    Retrospective,
    Inquiry,
    Run,
    /// A report the agent wrote and `report check` passed (ADR 0035, bn-2gmb).
    Report,
    Transaction,
    Handle,
    Checkpoint,
    Import,
    Workspace,
}
impl Kind {
    pub const ALL: &'static [Self] = &[
        Self::Case,
        Self::Question,
        Self::Source,
        Self::Artifact,
        Self::Observation,
        Self::Hypothesis,
        Self::Assumption,
        Self::Option,
        Self::Criterion,
        Self::Comparison,
        Self::Assessment,
        Self::Conclusion,
        Self::Decision,
        Self::Review,
        Self::Objection,
        Self::Annotation,
        Self::Retrospective,
        Self::Inquiry,
        Self::Run,
        Self::Report,
        Self::Transaction,
        Self::Handle,
        Self::Checkpoint,
        Self::Import,
        Self::Workspace,
    ];
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Case => "case",
            Self::Question => "q",
            Self::Source => "src",
            Self::Artifact => "art",
            Self::Observation => "obs",
            Self::Hypothesis => "hyp",
            Self::Assumption => "asm",
            Self::Option => "opt",
            Self::Criterion => "crit",
            Self::Comparison => "cmp",
            Self::Assessment => "assess",
            Self::Conclusion => "concl",
            Self::Decision => "dec",
            Self::Review => "rev",
            Self::Objection => "obj",
            Self::Annotation => "ann",
            Self::Retrospective => "retro",
            Self::Inquiry => "inq",
            Self::Run => "run",
            Self::Report => "rpt",
            Self::Transaction => "tx",
            Self::Handle => "handle",
            Self::Checkpoint => "checkpoint",
            Self::Import => "import",
            Self::Workspace => "ws",
        }
    }
    /// The kind whose prefix is `prefix`.
    pub fn from_prefix(prefix: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|kind| kind.prefix() == prefix)
    }
}
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.prefix())
    }
}

/// A typed ID. The hash is held inline, so an ID stays `Copy`; unused bytes
/// are zero, which makes the derived order the order of the text: by kind,
/// then by hash as a string.
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Id {
    kind: Kind,
    hash: [u8; MAX_HASH_LEN],
    len: u8,
}
impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({self})")
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IdError {
    InvalidFormat,
    UnknownPrefix(String),
    InvalidHash,
    WrongKind { expected: Kind, actual: Kind },
}
impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for IdError {}
impl Id {
    /// The ID of `kind` with this hash: 3 to 12 characters of lowercase
    /// base36.
    pub fn new(kind: Kind, hash: &str) -> Result<Self, IdError> {
        let bytes = hash.as_bytes();
        if !(MIN_HASH_LEN..=MAX_HASH_LEN).contains(&bytes.len())
            || !bytes
                .iter()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
        {
            return Err(IdError::InvalidHash);
        }
        let mut inline = [0; MAX_HASH_LEN];
        inline[..bytes.len()].copy_from_slice(bytes);
        Ok(Self {
            kind,
            hash: inline,
            len: u8::try_from(bytes.len()).map_err(|_| IdError::InvalidHash)?,
        })
    }
    /// The ID of `kind` whose hash is terseid's 8-character hash of
    /// `seed`, which always holds a digit. For values derived from others,
    /// such as an export's remapped IDs; never for minting.
    pub fn derived(kind: Kind, seed: impl AsRef<[u8]>) -> Self {
        Self::new(kind, &terseid::hash(seed, ADAPTIVE_MAX_HASH_LEN))
            .expect("terseid hashes are lowercase base36 of the asked length")
    }
    pub const fn kind(self) -> Kind {
        self.kind
    }
    /// The base36 hash after the prefix.
    pub fn hash(&self) -> &str {
        // Only ASCII base36 bytes are ever stored.
        std::str::from_utf8(&self.hash[..usize::from(self.len)]).unwrap_or_default()
    }
    pub fn expect_kind(self, expected: Kind) -> Result<Self, IdError> {
        if self.kind == expected {
            Ok(self)
        } else {
            Err(IdError::WrongKind {
                expected,
                actual: self.kind,
            })
        }
    }
}
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.kind, self.hash())
    }
}
impl FromStr for Id {
    type Err = IdError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (prefix, hash) = s.split_once('-').ok_or(IdError::InvalidFormat)?;
        let kind =
            Kind::from_prefix(prefix).ok_or_else(|| IdError::UnknownPrefix(prefix.to_owned()))?;
        Self::new(kind, hash)
    }
}
impl Serialize for Id {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Where IDs are minted: seed material for the hash, and the IDs already
/// taken there. The workspace's writer supplies a source that knows the
/// workspace's IDs (`investigation-store`); a source that knows none still
/// never repeats an ID this process minted.
pub trait IdSource {
    /// Fresh seed material for one ID. terseid hashes it with a nonce.
    fn next_seed(&mut self) -> [u8; 16];
    /// Whether `id` is already used where this source mints.
    fn is_taken(&mut self, _id: Id) -> bool {
        false
    }
    /// How many IDs of `kind` exist where this source mints: terseid picks
    /// the hash length from it.
    fn count(&mut self, _kind: Kind) -> usize {
        0
    }
    /// A new ID of `kind`, taken neither here nor in this process.
    fn next_id(&mut self, kind: Kind) -> Result<Id, IdError> {
        self.next_id_unless(kind, &|_| false)
    }
    /// A new ID of `kind` that is also not `also_taken`, such as an ID an
    /// unfinished transaction has already minted.
    fn next_id_unless(
        &mut self,
        kind: Kind,
        also_taken: &dyn Fn(Id) -> bool,
    ) -> Result<Id, IdError> {
        mint(self, kind, min_hash_len(kind), also_taken)
    }
    /// A new ID of `kind` for a value the minter cannot check against the
    /// workspace, such as a command ID made up before the commit lock:
    /// [`UNCHECKED_HASH_LEN`] characters at least.
    fn next_unchecked_id(&mut self, kind: Kind) -> Result<Id, IdError> {
        mint(self, kind, UNCHECKED_HASH_LEN, &|_| false)
    }
}

/// The hash length of an ID no workspace index can check: 36^8 values, so
/// 10,000 of them collide with odds of about 1 in 50,000.
pub const UNCHECKED_HASH_LEN: usize = 8;

/// The shortest hash of a minted ID of `kind`. Records and transactions are
/// in the workspace index, so the writer checks every candidate and starts
/// at three characters. Capture handles, checkpoints, import temporaries
/// and workspaces are not, so they start at [`UNCHECKED_HASH_LEN`].
pub const fn min_hash_len(kind: Kind) -> usize {
    match kind {
        Kind::Handle | Kind::Checkpoint | Kind::Import | Kind::Workspace => UNCHECKED_HASH_LEN,
        _ => MIN_HASH_LEN,
    }
}

fn mint<S: IdSource + ?Sized>(
    source: &mut S,
    kind: Kind,
    min_len: usize,
    also_taken: &dyn Fn(Id) -> bool,
) -> Result<Id, IdError> {
    let seed = source.next_seed();
    let count = source.count(kind);
    let source = std::cell::RefCell::new(source);
    let generator = terseid::IdGenerator::new(
        terseid::IdConfig::new(kind.prefix())
            .min_hash_length(min_len)
            .max_hash_length(ADAPTIVE_MAX_HASH_LEN.max(min_len)),
    );
    let minted = generator.generate(
        |nonce| {
            let mut bytes = seed.to_vec();
            bytes.extend_from_slice(&nonce.to_be_bytes());
            bytes
        },
        count,
        |candidate| match candidate.parse::<Id>() {
            Ok(id) => also_taken(id) || minted_here(id) || source.borrow_mut().is_taken(id),
            // terseid's last-resort forms exceed the published pattern.
            Err(_) => false,
        },
    );
    let id: Id = minted.parse()?;
    remember(id);
    Ok(id)
}

/// Every ID this process minted, so that a source that knows no workspace,
/// as in tests and fixtures, never repeats one. A replay keeps its own.
static MINTED: Mutex<BTreeSet<Id>> = Mutex::new(BTreeSet::new());

fn minted_here(id: Id) -> bool {
    if let Some(minted) = crate::replay_seams::minted(id, false) {
        return minted;
    }
    MINTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&id)
}

fn remember(id: Id) {
    if crate::replay_seams::minted(id, true).is_some() {
        return;
    }
    MINTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id);
}

/// System seed material: a fresh UUIDv7's bytes, of which 74 bits are
/// random. A [`crate::replay_seams::Replay`] on this thread supplies seeded
/// material instead, so a replay mints the same IDs.
pub struct SystemIdSource;
impl IdSource for SystemIdSource {
    fn next_seed(&mut self) -> [u8; 16] {
        if let Some(seed) = crate::replay_seams::next_seed() {
            return seed;
        }
        *uuid::Uuid::now_v7().as_bytes()
    }
}

/// Numbered IDs for tests and fixtures: the `n`th ID minted, of any kind,
/// is `<prefix>-<n as 12 hex digits>`, so IDs sort in the order they were
/// minted. It never consults a workspace or the process record.
#[derive(Clone, Debug, Default)]
pub struct NumberedIds(pub u64);
impl IdSource for NumberedIds {
    fn next_seed(&mut self) -> [u8; 16] {
        let mut seed = [0; 16];
        seed[8..].copy_from_slice(&self.0.to_be_bytes());
        seed
    }
    fn next_id_unless(&mut self, kind: Kind, _: &dyn Fn(Id) -> bool) -> Result<Id, IdError> {
        self.0 += 1;
        numbered(kind, self.0)
    }
}

/// The ID [`NumberedIds`] mints `n`th: `<prefix>-<n as 12 hex digits>`.
pub fn numbered(kind: Kind, n: u64) -> Result<Id, IdError> {
    Id::new(kind, &format!("{n:012x}"))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolveError {
    InvalidPrefix,
    NotFound,
    Ambiguous(Vec<Id>),
}
/// Resolve a typed textual prefix (`obs-a7`, or a full ID) against known
/// IDs. Candidates are sorted and deduplicated; callers must resolve before
/// any mutation.
pub fn resolve_prefix(
    prefix: &str,
    candidates: impl IntoIterator<Item = Id>,
) -> Result<Id, ResolveError> {
    let (kind, fragment) = prefix.split_once('-').ok_or(ResolveError::InvalidPrefix)?;
    // `case-` alone is the prefix every case shares.
    if Kind::from_prefix(kind).is_none()
        || !fragment
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
    {
        return Err(ResolveError::InvalidPrefix);
    }
    let mut matches: Vec<_> = candidates
        .into_iter()
        .filter(|id| id.to_string().starts_with(prefix))
        .collect();
    matches.sort();
    matches.dedup();
    // A full ID names itself even when it is also the start of a longer one.
    if let Some(exact) = matches.iter().find(|id| id.to_string() == prefix) {
        return Ok(*exact);
    }
    match matches.len() {
        0 => Err(ResolveError::NotFound),
        1 => Ok(matches[0]),
        _ => Err(ResolveError::Ambiguous(matches)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_order_by_kind_then_hash_text() {
        let texts = ["a7x", "a7x0", "a7xz", "b00", "zzz", "0aa", "9zzzzzzzzzzz"];
        let ids: Vec<Id> = [Kind::Case, Kind::Option, Kind::Criterion, Kind::Workspace]
            .into_iter()
            .flat_map(|kind| texts.iter().map(move |text| Id::new(kind, text).unwrap()))
            .collect();
        for a in &ids {
            for b in &ids {
                let expected = (a.kind, a.hash()).cmp(&(b.kind, b.hash()));
                assert_eq!(a.cmp(b), expected, "{a} vs {b}");
                assert_eq!(a.cmp(b) == std::cmp::Ordering::Equal, a == b);
            }
        }
    }
    #[test]
    fn all_prefixes_round_trip_and_reject_wrong_kind() {
        for &kind in Kind::ALL {
            let id = Id::new(kind, "a7x").unwrap();
            assert_eq!(id.to_string(), format!("{}-a7x", kind.prefix()));
            assert_eq!(id.to_string().parse::<Id>().unwrap(), id);
            if kind != Kind::Case {
                assert!(id.expect_kind(Kind::Case).is_err());
            }
        }
        for bad in [
            "case_01890f3e-7c00-7000-8000-000000000001",
            "case-01890f3e-7c00-7000-8000-000000000001",
            "case-A7X",
            "case-a7",
            "case-a7x3q9a7x3q9a",
            "obs-a7x ",
            "observation-a7x",
            "case-",
        ] {
            assert!(bad.parse::<Id>().is_err(), "{bad}");
        }
    }
    #[test]
    fn resolution_is_unambiguous() {
        let a: Id = "case-a7x".parse().unwrap();
        let b: Id = "case-a7q".parse().unwrap();
        let c: Id = "case-a7x2".parse().unwrap();
        assert_eq!(
            resolve_prefix("case-a7", [b, a]),
            Err(ResolveError::Ambiguous(vec![b, a]))
        );
        assert_eq!(resolve_prefix("case-a7x", [a, b, c]), Ok(a));
        assert_eq!(resolve_prefix("case-a7x2", [a, b, c]), Ok(c));
        assert_eq!(
            resolve_prefix("case_a7", [a]),
            Err(ResolveError::InvalidPrefix)
        );
        assert_eq!(
            resolve_prefix("case-A7", [a]),
            Err(ResolveError::InvalidPrefix)
        );
        // The bare kind is the prefix all its IDs share.
        assert_eq!(
            resolve_prefix("case-", [a, b]),
            Err(ResolveError::Ambiguous(vec![b, a]))
        );
        assert_eq!(resolve_prefix("case-", [a]), Ok(a));
    }
    #[test]
    fn minting_avoids_taken_ids_and_grows_with_the_count() {
        struct Crowded(u8, usize);
        impl IdSource for Crowded {
            fn next_seed(&mut self) -> [u8; 16] {
                self.0 = self.0.wrapping_add(1);
                [self.0; 16]
            }
            fn is_taken(&mut self, id: Id) -> bool {
                // Every 3-character candidate is taken.
                id.hash().len() == 3
            }
            fn count(&mut self, _: Kind) -> usize {
                self.1
            }
        }
        let id = Crowded(0, 0).next_id(Kind::Observation).unwrap();
        assert_eq!(id.kind(), Kind::Observation);
        assert_eq!(id.hash().len(), 4, "{id}");
        let id = Crowded(1, 5_000).next_id(Kind::Observation).unwrap();
        assert!(id.hash().len() >= 5, "{id}");
    }
    #[test]
    fn system_source_never_repeats_and_schema_matches() {
        let ids: BTreeSet<Id> = (0..2_000)
            .map(|_| SystemIdSource.next_id(Kind::Case).unwrap())
            .collect();
        assert_eq!(ids.len(), 2_000);
        assert!(ids.iter().all(|id| id.hash().len() == 3));
        let schema = serde_json::to_value(schemars::schema_for!(Id)).unwrap();
        assert_eq!(schema["pattern"], ID_PATTERN);
        let prefixes: Vec<_> = Kind::ALL.iter().map(|kind| kind.prefix()).collect();
        assert!(ID_PATTERN.starts_with(&format!("^({})-", prefixes.join("|"))));
    }
}
