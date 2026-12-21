//! The checked-in Scenario A, B, C and D workspaces under
//! `fixtures/scenarios/`.
//!
//! Tests only read the fixtures: they copy a workspace into a temporary
//! folder before opening it. `scripts/scenario-fixtures.py` rebuilds them
//! from the scenario proofs.
#![allow(dead_code)]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use investigation_render::{RenderPlan, VerifiedSnapshot, ViewPolicy, render};
use investigation_store::{Store, Workspace};

pub const SCENARIOS: [&str; 4] = ["scenario-a", "scenario-b", "scenario-c", "scenario-d"];

/// Directories a workspace must have; git keeps no empty directory.
const REQUIRED: [&str; 10] = [
    "state/cases",
    "state/events",
    "state/blobs/sha256",
    "state/checkpoints",
    "state/staging",
    "state/locks",
    "state/tmp",
    "cache",
    "local",
    "exports",
];

pub fn repository() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

fn fixture_root(scenario: &str) -> PathBuf {
    repository().join("fixtures/scenarios").join(scenario)
}

/// Copy one fixture workspace to `target`, creating entries in sorted order,
/// or in reverse order so a file system that lists a folder in creation
/// order lists every folder the other way round.
pub fn workspace(scenario: &str, target: &Path, reverse: bool) -> PathBuf {
    fn copy(from: &Path, to: &Path, reverse: bool) {
        fs::create_dir_all(to).unwrap();
        let mut entries: Vec<_> = fs::read_dir(from)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        entries.sort();
        if reverse {
            entries.reverse();
        }
        for path in entries {
            let destination = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy(&path, &destination, reverse);
            } else {
                fs::copy(&path, &destination).unwrap();
            }
        }
    }
    copy(&fixture_root(scenario), target, reverse);
    let mut required = REQUIRED;
    if reverse {
        required.reverse();
    }
    for directory in required {
        fs::create_dir_all(target.join(directory)).unwrap();
    }
    target.to_owned()
}

pub fn open(workspace: &Path) -> Store {
    Store::open(Workspace::open(workspace).unwrap())
}

/// The verified snapshot of a workspace and its record-note plan for the
/// default (`internal`) audience, the notes the web export renders.
pub fn plan(workspace: &Path) -> (VerifiedSnapshot, RenderPlan) {
    let mut store = open(workspace);
    let policy = ViewPolicy::default();
    let snapshot = VerifiedSnapshot::read(&mut store).unwrap();
    let plan = render(&snapshot, &policy).unwrap();
    (snapshot, plan)
}

/// A plan's files by path.
pub fn files(plan: &RenderPlan) -> BTreeMap<String, Vec<u8>> {
    plan.entries()
        .iter()
        .map(|entry| (entry.path().to_string(), entry.content().to_vec()))
        .collect()
}

/// Paths whose bytes differ between two file maps, or that only one has.
pub fn differences(
    expected: &BTreeMap<String, Vec<u8>>,
    found: &BTreeMap<String, Vec<u8>>,
) -> Vec<String> {
    let mut paths: Vec<&String> = expected.keys().chain(found.keys()).collect();
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .filter(|path| expected.get(*path) != found.get(*path))
        .cloned()
        .collect()
}
