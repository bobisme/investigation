//! Common record metadata. Actor and source clocks are claims, not verified identity or causality.
use crate::identity::Id;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{collections::BTreeMap, fmt, str::FromStr};

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Actor(String);
impl JsonSchema for Actor {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Actor".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type":"string", "minLength":1, "maxLength":128, "pattern":"^[A-Za-z0-9:_.-]+$"})
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActorError;
impl fmt::Display for ActorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("actor must be a nonempty, bounded identifier using ASCII letters, digits, ':', '_', '-', or '.'")
    }
}
impl std::error::Error for ActorError {}
impl FromStr for Actor {
    type Err = ActorError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty()
            || s.len() > 128
            || !s
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'-' | b'.'))
        {
            return Err(ActorError);
        }
        Ok(Self(s.to_owned()))
    }
}
fn identity_of(name: &str) -> std::borrow::Cow<'_, str> {
    if name.contains(':') {
        std::borrow::Cow::Borrowed(name)
    } else {
        std::borrow::Cow::Owned(format!("agent:{name}"))
    }
}
/// [`Actor::same_identity`] for two actor strings that may not parse as actors.
pub fn same_actor_identity(a: &str, b: &str) -> bool {
    identity_of(a) == identity_of(b)
}
impl Actor {
    /// The actor as an identity: a bare `X` (an `AGENT` value written before
    /// the launcher added the type) is `agent:X`; any typed name keeps its type.
    fn identity(&self) -> std::borrow::Cow<'_, str> {
        identity_of(&self.0)
    }
    /// Whether two recorded actors are the same identity for independence
    /// checks. A bare `X` and `agent:X` are the same; `human:X` is not
    /// `agent:X`. Recorded events keep the exact string.
    pub fn same_identity(&self, other: &Actor) -> bool {
        self.identity() == other.identity()
    }
    /// Whether `actors` holds an identity equal to this one ([`Self::same_identity`]).
    pub fn is_among<'a>(&self, actors: impl IntoIterator<Item = &'a Actor>) -> bool {
        actors.into_iter().any(|other| self.same_identity(other))
    }
}
impl fmt::Display for Actor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl Serialize for Actor {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}
impl<'de> Deserialize<'de> for Actor {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    Human,
    Agent,
}
/// Every field is self-reported, including kind; it is not an authentication claim.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActorDescriptor {
    pub kind: ActorKind,
    pub model_family: Option<String>,
    pub model_version: Option<String>,
    pub harness: Option<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ActorResolutionError {
    Conflict,
    Missing,
}
/// Explicit flag and envelope must agree. Configuration and environment are fallbacks.
pub fn resolve_actor(
    flag: Option<&Actor>,
    envelope: Option<&Actor>,
    config: Option<&Actor>,
    environment: Option<&Actor>,
) -> Result<Actor, ActorResolutionError> {
    if let (Some(a), Some(b)) = (flag, envelope)
        && a != b
    {
        return Err(ActorResolutionError::Conflict);
    }
    flag.or(envelope)
        .or(config)
        .or(environment)
        .cloned()
        .ok_or(ActorResolutionError::Missing)
}

/// Explicit unknown is distinct from a known zero, empty string, or empty list.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "state",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Knowledge<T> {
    Unknown,
    Known(T),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClockQuality {
    Unknown,
    Unverified,
    Synchronized,
    Attested,
}
/// The original time and offset are source claims and must not determine ordering.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceTime {
    pub timestamp: Knowledge<String>,
    pub offset: Knowledge<String>,
    pub clock_quality: ClockQuality,
}
/// A validated UTC RFC 3339 timestamp with an explicit fractional precision.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct UtcTimestamp(String);
impl JsonSchema for UtcTimestamp {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "UtcTimestamp".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type":"string", "format":"date-time", "pattern":"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\\.[0-9]{1,9}Z$"})
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimestampError;
impl fmt::Display for TimestampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected valid UTC RFC 3339 timestamp with fractional precision")
    }
}
impl std::error::Error for TimestampError {}
impl FromStr for UtcTimestamp {
    type Err = TimestampError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((whole, fraction)) = s.strip_suffix('Z').and_then(|s| s.split_once('.')) else {
            return Err(TimestampError);
        };
        let valid_whole = whole.len() == 19
            && whole.bytes().enumerate().all(|(i, b)| match i {
                4 | 7 => b == b'-',
                10 => b == b'T',
                13 | 16 => b == b':',
                _ => b.is_ascii_digit(),
            });
        if !valid_whole
            || !(1..=9).contains(&fraction.len())
            || !fraction.bytes().all(|b| b.is_ascii_digit())
            || time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339)
                .is_err()
        {
            return Err(TimestampError);
        }
        Ok(Self(s.to_owned()))
    }
}
impl UtcTimestamp {
    /// A key that orders timestamps by the instant they name: the whole
    /// seconds as written (fixed width, UTC) and the fraction in
    /// nanoseconds.
    pub fn instant_key(&self) -> (&str, u32) {
        let (whole, fraction) = self
            .0
            .trim_end_matches('Z')
            .split_once('.')
            .unwrap_or((&self.0, ""));
        let nanos = format!("{fraction:0<9}").parse().unwrap_or(0);
        (whole, nanos)
    }
}
impl fmt::Display for UtcTimestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl<'de> Deserialize<'de> for UtcTimestamp {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}
/// Injectable clock for deterministic fixtures.
pub trait Clock {
    fn now_utc(&mut self) -> UtcTimestamp;
}
pub struct SystemClock;
impl Clock for SystemClock {
    fn now_utc(&mut self) -> UtcTimestamp {
        if let Some(now) = crate::replay_seams::now() {
            return now;
        }
        let now = time::OffsetDateTime::now_utc();
        let description = time::format_description::parse(
            "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:9]Z",
        )
        .expect("static timestamp format");
        now.format(&description)
            .expect("UTC timestamp formats")
            .parse()
            .expect("system UTC is valid")
    }
}

#[derive(
    Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct Revision(pub u64);
/// Header versions use e.g. `inv.record.v0-alpha`; event versions are independent.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub enum SchemaVersion {
    #[serde(rename = "inv.record.v0-alpha")]
    RecordV0Alpha,
}
// Ordered from least to most strict; comparisons rely on declaration order.
#[derive(
    Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ClassificationLevel {
    Public,
    #[default]
    Internal,
    Restricted,
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Classification {
    pub level: ClassificationLevel,
    pub reason: Option<String>,
    pub tags: Vec<String>,
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub references: Vec<Id>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecordHeader {
    pub id: Id,
    pub case_id: Id,
    pub schema_version: SchemaVersion,
    pub created_by: Actor,
    pub actor_descriptor_self_reported: Option<ActorDescriptor>,
    pub created_at: UtcTimestamp,
    pub recorded_at: UtcTimestamp,
    pub recorded_by: Actor,
    pub observed_at: Option<SourceTime>,
    pub acquired_at: Option<SourceTime>,
    pub acceptance_sequence: u64,
    pub revision: Revision,
    /// Earlier revisions of this ID, in acceptance order.
    pub history: Vec<Revision>,
    pub classification: Classification,
    pub provenance: Provenance,
    /// Opaque until a pinned pack supplies a schema. No executable semantics.
    pub extensions: BTreeMap<String, serde_json::Value>,
}

/// Bounded display text, never an identity: the one title sanitizer,
/// [`crate::authored_text::display_title`]. Controls, line breaks,
/// bidirectional overrides and invisible characters are removed, and markup
/// becomes inert look-alikes.
pub fn display_title(input: &str, max_chars: usize) -> String {
    crate::authored_text::display_title(input, max_chars)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_bare_actor_and_its_agent_form_are_one_identity() {
        let a = |s: &str| s.parse::<Actor>().unwrap();
        assert!(a("x").same_identity(&a("agent:x")));
        assert!(a("agent:x").same_identity(&a("x")));
        assert!(!a("human:x").same_identity(&a("agent:x")));
        assert!(!a("human:x").same_identity(&a("x")));
        assert!(!a("x").same_identity(&a("y")));
        assert!(a("agent:x").is_among(&[a("y"), a("x")]));
    }
    #[test]
    fn unknown_is_not_zero_or_empty() {
        assert_ne!(
            serde_json::to_string(&Knowledge::<u64>::Unknown).unwrap(),
            serde_json::to_string(&Knowledge::Known(0)).unwrap()
        );
        assert_ne!(
            serde_json::to_string(&Knowledge::<String>::Unknown).unwrap(),
            serde_json::to_string(&Knowledge::Known(String::new())).unwrap()
        );
        assert_eq!(
            Classification::default().level,
            ClassificationLevel::Internal
        );
    }
    #[test]
    fn actors_resolve_without_authentication_claims() {
        let a: Actor = "agent:investigator-1".parse().unwrap();
        let b: Actor = "human:bob".parse().unwrap();
        assert_eq!(
            resolve_actor(Some(&a), Some(&a), Some(&b), None),
            Ok(a.clone())
        );
        assert_eq!(
            resolve_actor(Some(&a), Some(&b), None, None),
            Err(ActorResolutionError::Conflict)
        );
        assert_eq!(resolve_actor(None, None, Some(&b), Some(&a)), Ok(b));
        assert_eq!(
            serde_json::from_str::<Actor>(&serde_json::to_string(&a).unwrap()).unwrap(),
            a
        );
    }
    #[test]
    fn title_is_bounded_and_safe() {
        assert_eq!(
            display_title("# Hello\n<script>", 10),
            "\u{ff03} Hello\u{2026}"
        );
    }
    #[test]
    fn timestamps_validate_and_clock_is_utc() {
        assert!("2026-11-22T15:10:01.123Z".parse::<UtcTimestamp>().is_ok());
        for bad in [
            "2026-11-22T15:10:01Z",
            "2026-02-30T15:10:01.1Z",
            "2026-11-22T15:10:01.1+00:00",
            "2026-11-22t15:10:01.1Z",
        ] {
            assert!(bad.parse::<UtcTimestamp>().is_err());
        }
        let t = SystemClock.now_utc();
        assert_eq!(t.to_string().parse::<UtcTimestamp>().unwrap(), t);
    }
    #[test]
    fn schema_version_is_not_arbitrary() {
        assert_eq!(
            serde_json::to_string(&SchemaVersion::RecordV0Alpha).unwrap(),
            "\"inv.record.v0-alpha\""
        );
        assert!(serde_json::from_str::<SchemaVersion>("\"anything\"").is_err());
    }
}
