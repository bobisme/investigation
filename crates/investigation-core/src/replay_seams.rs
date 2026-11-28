//! Deterministic clock and ID seams for replaying a fixture through the
//! normal commit path (`investigation demo`).
//!
//! [`SystemClock`](crate::header::SystemClock) and
//! [`SystemIdSource`](crate::identity::SystemIdSource) consult this module
//! first. While a [`Replay`] guard is alive on the current thread, the clock
//! returns the time last given to [`Replay::set_now`] and IDs come from a
//! seeded sequence, so identical fixed inputs give identical canonical bytes.
//! Without a guard nothing changes. The seams are per thread, so a replay
//! never leaks into another thread's commits or into concurrent tests.
//!
//! Seed material is a seeded sequence. The IDs it gives still pass the
//! workspace's taken check, so a replay mints the same IDs only from the
//! same starting workspace (ADR 0026).

use std::{cell::RefCell, collections::BTreeSet};

use crate::{header::UtcTimestamp, identity::Id};

struct Seams {
    now: UtcTimestamp,
    seed: u64,
    generated: u64,
    /// IDs minted under this replay: a replay keeps its own record, so it
    /// mints the same IDs whatever else this process minted.
    minted: BTreeSet<Id>,
}

thread_local! {
    static SEAMS: RefCell<Option<Seams>> = const { RefCell::new(None) };
}

/// Installed deterministic seams; dropping the guard restores the system
/// clock and ID generator on this thread.
#[must_use = "the seams are removed when the guard is dropped"]
pub struct Replay(());

/// Replay seams are already installed on this thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlreadyInstalled;

impl Replay {
    /// Install seeded seams on this thread with the clock at `now`.
    pub fn install(seed: u64, now: UtcTimestamp) -> Result<Self, AlreadyInstalled> {
        SEAMS.with(|seams| {
            let mut seams = seams.borrow_mut();
            if seams.is_some() {
                return Err(AlreadyInstalled);
            }
            *seams = Some(Seams {
                now,
                seed,
                generated: 0,
                minted: BTreeSet::new(),
            });
            Ok(Self(()))
        })
    }

    /// Set the time every later clock read returns until the next call.
    pub fn set_now(&self, now: UtcTimestamp) {
        SEAMS.with(|seams| {
            if let Some(seams) = seams.borrow_mut().as_mut() {
                seams.now = now;
            }
        });
    }
}

impl Drop for Replay {
    fn drop(&mut self) {
        SEAMS.with(|seams| *seams.borrow_mut() = None);
    }
}

/// The replay clock's time, when seams are installed on this thread.
pub(crate) fn now() -> Option<UtcTimestamp> {
    SEAMS.with(|seams| seams.borrow().as_ref().map(|seams| seams.now.clone()))
}

/// The next seeded seed material, when seams are installed on this thread.
pub(crate) fn next_seed() -> Option<[u8; 16]> {
    SEAMS.with(|seams| seams.borrow_mut().as_mut().map(Seams::next))
}

/// Whether this thread's replay minted `id`, recording it when `record`;
/// `None` without a replay.
pub(crate) fn minted(id: Id, record: bool) -> Option<bool> {
    SEAMS.with(|seams| {
        seams.borrow_mut().as_mut().map(|seams| {
            if record {
                !seams.minted.insert(id)
            } else {
                seams.minted.contains(&id)
            }
        })
    })
}

impl Seams {
    fn next(&mut self) -> [u8; 16] {
        self.generated += 1;
        let high = splitmix64(self.seed ^ splitmix64(self.generated));
        let low = splitmix64(high ^ self.generated);
        let mut seed = [0; 16];
        seed[..8].copy_from_slice(&high.to_be_bytes());
        seed[8..].copy_from_slice(&low.to_be_bytes());
        seed
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        header::{Clock, SystemClock},
        identity::{Id, IdSource, Kind, SystemIdSource},
    };

    fn at(text: &str) -> UtcTimestamp {
        text.parse().unwrap()
    }

    fn run(seed: u64) -> Vec<(UtcTimestamp, Id)> {
        let replay = Replay::install(seed, at("2026-11-23T07:31:57.165981548Z")).unwrap();
        let mut out = Vec::new();
        for now in [
            "2026-11-23T07:31:57.165981548Z",
            "2026-11-23T07:31:58.000000001Z",
            "2026-11-23T07:31:57.000000000Z",
        ] {
            replay.set_now(at(now));
            for _ in 0..3 {
                out.push((
                    SystemClock.now_utc(),
                    SystemIdSource.next_id(Kind::Observation).unwrap(),
                ));
            }
        }
        out
    }

    #[test]
    fn seeded_replay_repeats_exactly() {
        let seeds = |seed| {
            let _replay = Replay::install(seed, at("2026-11-23T07:31:57.165981548Z")).unwrap();
            (0..4).map(|_| next_seed().unwrap()).collect::<Vec<_>>()
        };
        assert_eq!(seeds(7), seeds(7));
        assert_ne!(seeds(7), seeds(8));
        let first = run(7);
        assert_eq!(first, run(7));
        assert_ne!(first, run(8));
        assert_eq!(first[3].0, at("2026-11-23T07:31:58.000000001Z"));
        let unique: BTreeSet<_> = first.iter().map(|(_, id)| *id).collect();
        assert_eq!(unique.len(), first.len());
    }

    #[test]
    fn without_a_guard_the_system_seams_are_unchanged() {
        drop(Replay::install(1, at("2000-01-01T00:00:00.0Z")).unwrap());
        assert_ne!(
            SystemClock.now_utc(),
            at("2000-01-01T00:00:00.0Z"),
            "dropping the guard restores the system clock"
        );
        let _replay = Replay::install(1, at("2000-01-01T00:00:00.0Z")).unwrap();
        assert!(Replay::install(1, at("2000-01-01T00:00:00.0Z")).is_err());
        assert!(
            std::thread::spawn(|| now().is_none()).join().unwrap(),
            "another thread keeps the system seams"
        );
    }
}
