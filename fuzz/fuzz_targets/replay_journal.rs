#![no_main]

#[path = "support/journal.rs"]
mod journal;

use std::path::{Path, PathBuf};

use investigation_store::journal::{JournalErrorKind, hash_bytes, replay_case};
use journal::{ReadOnlyJournal, assert_diagnostic, event_path, fixture};
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

fuzz_target!(|bytes: &[u8]| {
    let Some((&scenario, bytes)) = bytes.split_first() else {
        return;
    };
    let fixture = fixture();
    let mut files = fixture.files.clone();
    let path = event_path(2);
    let later = event_path(3);
    let expected = match scenario % 8 {
        0 => None,
        1 => {
            let event = files.get_mut(&path).unwrap();
            let offset = bytes
                .iter()
                .take(2)
                .fold(0usize, |offset, &byte| (offset << 8) | usize::from(byte));
            event.truncate(offset % (event.len() - 2));
            Some(JournalErrorKind::CorruptEvent)
        }
        2 | 5 | 6 => {
            let mut event: Value = serde_json::from_slice(&files[&path]).unwrap();
            let (field, value, expected) = match scenario % 8 {
                2 => (
                    "previous_hash",
                    json!(format!("sha256:{}", "0".repeat(64))),
                    JournalErrorKind::ParentHashMismatch,
                ),
                5 => (
                    "schema_version",
                    json!("inv.event.future"),
                    JournalErrorKind::UnsupportedEventVersion,
                ),
                _ => (
                    "request_hash",
                    json!(format!("sha256:{}", "0".repeat(64))),
                    JournalErrorKind::RequestHashMismatch,
                ),
            };
            event[field] = value;
            files.insert(path.clone(), serde_json::to_vec(&event).unwrap());
            Some(expected)
        }
        3 => {
            files.remove(&path);
            Some(JournalErrorKind::MissingEvent)
        }
        4 => {
            files.insert(PathBuf::from("case/events/2.json"), files[&path].clone());
            Some(JournalErrorKind::DuplicateSequence)
        }
        _ => {
            files.insert(path.clone(), bytes[..bytes.len().min(32768)].to_vec());
            None
        }
    };
    // Faults never touch the last event, so its bytes are the expected head.
    let head = hash_bytes(&files[&later]);
    let journal = ReadOnlyJournal::new(&files);
    match replay_case(&journal, Path::new("case"), fixture.workspace, fixture.case) {
        Ok(replay) => {
            assert!(expected.is_none());
            assert_eq!(replay.snapshot.sequence, 3);
            assert_eq!(replay.state.sequence(), 3);
            assert_eq!(replay.events.len(), 3);
            assert_eq!(replay.snapshot.head_hash, head);
        }
        Err(error) => {
            assert_ne!(scenario % 8, 0, "unmodified fixture must replay");
            if let Some(expected) = expected {
                assert_eq!(error.kind, expected);
                if expected == JournalErrorKind::DuplicateSequence {
                    assert_eq!(
                        journal.reads.borrow().len(),
                        1,
                        "duplicate detected before opening event files"
                    );
                } else {
                    assert_eq!(error.object, path, "replay blamed another file");
                }
            }
            // Replay reads ahead of the event it is checking, so the reads do
            // not show where it stopped. The verdict on a bad event must not
            // depend on the events after it.
            if error.object == path && error.kind != JournalErrorKind::MissingEvent {
                files.remove(&later);
                let shortened = ReadOnlyJournal::new(&files);
                let Err(alone) = replay_case(
                    &shortened,
                    Path::new("case"),
                    fixture.workspace,
                    fixture.case,
                ) else {
                    panic!("a later event changed the verdict on event 2");
                };
                assert_eq!((alone.kind, &alone.object), (error.kind, &error.object));
            }
            assert_diagnostic(error);
        }
    }
});
