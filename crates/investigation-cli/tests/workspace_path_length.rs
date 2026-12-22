//! bn-297c: what a default bounded read shows does not depend on where the
//! workspace is.
//!
//! Every printed command names the workspace by its absolute path. Those bytes
//! once counted against the default budget, so the same case read differently
//! on two machines. Here each scenario fixture is read at a short path and at
//! one of 200 bytes or more:
//!
//! - without `--max-bytes`, `brief` (every level, and `--since`) and `explain`
//!   are the same in both formats, once the path and the complete read's
//!   `--max-bytes`, which is a size with the path in it, are normalised;
//! - with `--max-bytes`, the printed output never exceeds it at either path.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::Value;

use crate::support::fixtures;

const LONG_PATH_BYTES: usize = 200;

/// Run from another directory, so a printed command must be complete.
fn read(args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir("/")
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .args(args)
        .output()
        .unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

struct Placed {
    root: PathBuf,
    case: String,
}

impl Placed {
    fn at(scenario: &str, root: &Path) -> Self {
        let root = fixtures::workspace(scenario, root, false);
        let mut cases: Vec<String> = fs::read_dir(root.join("state/cases"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.starts_with("case-"))
            .collect();
        // The scenario's main case: the one with the most events.
        cases.sort_by_key(|case| {
            fs::read_dir(root.join("state/cases").join(case).join("events"))
                .map_or(0, Iterator::count)
        });
        let case = cases.pop().unwrap();
        Self { root, case }
    }

    fn path(&self) -> &str {
        self.root.to_str().unwrap()
    }

    fn read(&self, tail: &[&str], format: &str) -> (bool, String) {
        let mut args = vec!["--workspace", self.path(), "--case", &self.case];
        args.extend(tail);
        args.extend(["--format", format]);
        read(&args)
    }

    fn ok(&self, tail: &[&str], format: &str) -> String {
        let (success, output) = self.read(tail, format);
        assert!(success, "{tail:?} at {}\n{output}", self.path());
        output
    }

    /// `output` without what may differ: the path, and the size in the
    /// complete read.
    fn normalised(&self, output: &str) -> String {
        let output = output.replace(self.path(), "WORKSPACE");
        let mut parts = output.split("--max-bytes");
        let mut out = parts.next().unwrap().to_owned();
        for part in parts {
            let part = part.trim_start_matches(['"', ',', ' ']);
            out.push_str("--max-bytes SIZE");
            out.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
        }
        out
    }
}

/// `scenario` at a short path and at a long one.
fn both(scenario: &str) -> (tempfile::TempDir, Placed, Placed) {
    let directory = tempfile::tempdir().unwrap();
    let base = directory.path().canonicalize().unwrap();
    let padding = LONG_PATH_BYTES
        .saturating_sub(base.to_str().unwrap().len() + 1)
        .max(100);
    let short = Placed::at(scenario, &base.join("w"));
    let long = Placed::at(scenario, &base.join("w".repeat(padding)));
    assert!(long.path().len() >= LONG_PATH_BYTES);
    assert_eq!(short.case, long.case);
    (directory, short, long)
}

/// Every bounded read of the case: the brief levels, two deltas and `explain`
/// of its leading outcome.
fn reads(placed: &Placed) -> Vec<Vec<String>> {
    let brief: Value =
        serde_json::from_str(&placed.ok(&["brief", "--level", "compact"], "json")).unwrap();
    let outcome = brief["outcomes"][0]["id"].as_str().unwrap();
    [
        &["brief"][..],
        &["brief", "--level", "compact"],
        &["brief", "--level", "standard"],
        &["brief", "--level", "deep"],
        &["brief", "--level", "orientation"],
        &["brief", "--since", "1", "--level", "compact"],
        &["brief", "--since", "1", "--level", "deep"],
        &["explain", outcome],
    ]
    .iter()
    .map(|tail| tail.iter().map(|part| (*part).to_owned()).collect())
    .collect()
}

#[test]
fn a_default_read_shows_the_same_at_a_short_and_a_long_workspace_path() {
    let mut cut = Vec::new();
    for scenario in fixtures::SCENARIOS {
        let (_directory, short, long) = both(scenario);
        for tail in reads(&short) {
            let tail: Vec<&str> = tail.iter().map(String::as_str).collect();
            for format in ["json", "text"] {
                let at = long.ok(&tail, format);
                assert_eq!(
                    short.normalised(&short.ok(&tail, format)),
                    long.normalised(&at),
                    "{scenario} {tail:?} {format}"
                );
                assert!(
                    at.contains(long.path()),
                    "{scenario} {tail:?} {format}: no command names the workspace"
                );
                assert!(!at.contains("stand-in"), "{scenario} {tail:?}: {at}");
            }
            // The complete read of a cut output is sized for the long path:
            // run as printed, from another directory, it leaves nothing out.
            let view: Value = serde_json::from_str(&long.ok(&tail, "json")).unwrap();
            let Some(argv) = view["complete_read_argv"].as_array() else {
                continue;
            };
            cut.push(tail.join(" "));
            let argv: Vec<&str> = argv.iter().map(|part| part.as_str().unwrap()).collect();
            let (success, complete) = read(&argv[1..]);
            assert!(success, "{argv:?}\n{complete}");
            let complete: Value = serde_json::from_str(&complete).unwrap();
            assert!(
                complete.get("complete_read_argv").is_none(),
                "{scenario} {tail:?}: the complete read is cut too: {}",
                complete["omitted"]
            );
        }
    }
    // Only a read its budget cut can show the fault.
    for level in ["compact", "standard", "deep"] {
        assert!(
            cut.contains(&format!("brief --level {level}")),
            "no {level} brief was cut: {cut:?}"
        );
    }
    assert!(cut.iter().any(|read| read.contains("--since")), "{cut:?}");
    assert!(cut.iter().any(|read| read.starts_with("explain")));
}

/// Neither a relative `--workspace` nor the acting name changes the output.
#[test]
fn a_brief_ignores_how_the_workspace_and_the_actor_are_given() {
    let (_directory, short, _) = both("scenario-b");
    let expected = short.ok(&["brief"], "text");
    let relative = short.path().trim_start_matches('/');
    let actor = format!("agent:{}", "a".repeat(80));
    let (success, output) = read(&[
        "--workspace",
        relative,
        "--case",
        &short.case,
        "--actor",
        &actor,
        "brief",
        "--format",
        "text",
    ]);
    assert!(success, "{output}");
    assert_eq!(output, expected);
}

#[test]
fn an_explicit_budget_is_never_exceeded_at_either_path() {
    for scenario in ["scenario-a", "scenario-b"] {
        let (_directory, short, long) = both(scenario);
        for tail in reads(&short) {
            for placed in [&short, &long] {
                let bounded = |bytes: usize| {
                    let bytes = bytes.to_string();
                    let mut args: Vec<&str> = tail.iter().map(String::as_str).collect();
                    args.extend(["--max-bytes", &bytes]);
                    placed.read(&args, "json")
                };
                let (success, refused) = bounded(1);
                assert!(!success, "{tail:?}");
                let refused: Value = serde_json::from_str(&refused).unwrap();
                let minimum = refused["error"]["expected"]["minimum_bytes"]
                    .as_u64()
                    .unwrap() as usize;
                assert!(!bounded(minimum - 1).0, "{tail:?}: {minimum} is not least");
                for budget in [minimum, minimum + 700, minimum + 3_000, 16_384, 32_768] {
                    let (success, output) = bounded(budget);
                    // An envelope can need more than a fixed budget here.
                    assert_eq!(success, budget >= minimum, "{tail:?} {budget}\n{output}");
                    assert!(
                        !success || output.len() <= budget,
                        "{scenario} {tail:?} at {} bytes of path: {} over {budget}",
                        placed.path().len(),
                        output.len()
                    );
                }
            }
        }
    }
}
