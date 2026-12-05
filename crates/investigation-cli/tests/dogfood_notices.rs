//! Three dogfood findings through the public CLI: an assessment that opposes
//! an earlier one from the same observation warns (bn-18lw), a material
//! objection needs `--would-settle` (bn-1te0), and `start` records the
//! question as the case title while the first write that needs a question
//! records it (bn-2psp).
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::Value;
use tempfile::TempDir;

struct Case {
    _dir: TempDir,
    root: PathBuf,
    case: String,
    source: String,
}

fn run(root: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_investigation"));
    command
        .current_dir(root)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(["--actor", "agent:cli-test"])
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut process = command.spawn().unwrap();
    if let Some(stdin) = stdin {
        process
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
    }
    let output = process.wait_with_output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

fn json(root: &Path, args: &[&str], stdin: Option<&str>) -> (i32, Value) {
    let mut all = vec!["--format", "json"];
    all.extend_from_slice(args);
    let (code, out) = run(root, &all, stdin);
    (code, serde_json::from_str(&out).expect(&out))
}

impl Case {
    fn new() -> Case {
        let dir = TempDir::new().unwrap();
        let root = dir.path().to_path_buf();
        fs::write(root.join("log.txt"), "first line\nsecond line\n").unwrap();
        let (code, out) = run(
            &root,
            &["start", "Why slow?", "--attach", "./log.txt"],
            None,
        );
        assert_eq!(code, 0, "{out}");
        let word = |prefix: &str| {
            out.split_whitespace()
                .find(|word| word.starts_with(prefix) && word.len() > prefix.len())
                .unwrap_or_else(|| panic!("no {prefix} in {out}"))
                .to_owned()
        };
        Case {
            case: word("case-"),
            source: word("src-"),
            root: root.join("casework"),
            _dir: dir,
        }
    }

    fn batch(&self, script: &str, extra: &[&str]) -> (i32, Value) {
        let workspace = self.root.to_str().unwrap();
        let mut args = vec!["--workspace", workspace, "--case", &self.case, "batch", "-"];
        args.extend_from_slice(extra);
        json(&self.root, &args, Some(script))
    }

    fn read(&self, args: &[&str]) -> String {
        let workspace = self.root.to_str().unwrap();
        let mut all = vec!["--workspace", workspace];
        all.extend_from_slice(args);
        let (code, out) = run(&self.root, &all, None);
        assert_eq!(code, 0, "{out}");
        out
    }

    /// An observation and a hypothesis, one batch; returns (observation, hypothesis).
    fn seed(&self) -> (String, String) {
        let script = format!(
            "o1: observation add 'the first line' --source {} --lines 1 --caveat 'one line'\n\
             h1: hypothesis add 'A compound cause' --falsifier 'no'\n",
            self.source
        );
        let (code, receipt) = self.batch(&script, &[]);
        assert_eq!(code, 0, "{receipt:#}");
        (
            receipt["items"]["o1"].as_str().unwrap().to_owned(),
            receipt["items"]["h1"].as_str().unwrap().to_owned(),
        )
    }
}

fn warnings(receipt: &Value) -> Vec<String> {
    receipt["warnings"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|warning| warning.as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn opposite(receipt: &Value) -> Vec<String> {
    warnings(receipt)
        .into_iter()
        .filter(|warning| warning.contains("assessment.opposite_relation"))
        .collect()
}

#[test]
fn opposite_assessment_from_the_same_observation_warns_but_commits() {
    let case = Case::new();
    let (obs, hyp) = case.seed();
    let add = |relation: &str| {
        let script =
            format!("assessment add {hyp} --relation {relation} --evidence {obs} --reason 'r'\n");
        case.batch(&script, &[])
    };
    let (code, first) = add("supports");
    assert_eq!(code, 0, "{first:#}");
    assert!(opposite(&first).is_empty(), "{first:#}");
    let earlier = first["created"][0]["id"].as_str().unwrap().to_owned();

    let (code, second) = add("contradicts");
    assert_eq!(code, 0, "{second:#}");
    assert_eq!(second["result"], "committed");
    let notices = opposite(&second);
    assert_eq!(notices.len(), 1, "{second:#}");
    assert!(notices[0].contains(&earlier), "{}", notices[0]);
    assert!(notices[0].contains(&obs), "{}", notices[0]);
    assert!(
        notices[0].contains(&format!("assessment supersede {earlier}")),
        "{}",
        notices[0]
    );

    // The same relation again is not opposite.
    let (_, third) = add("contradicts");
    assert_eq!(opposite(&third).len(), 1, "{third:#}");
}

#[test]
fn opposite_assessment_warns_inside_one_batch_and_in_a_dry_run() {
    let case = Case::new();
    let (obs, hyp) = case.seed();
    let script = format!(
        "assessment add {hyp} --relation supports --evidence {obs} --reason 'a'\n\
         assessment add {hyp} --relation contradicts --evidence {obs} --reason 'b'\n"
    );
    let (code, receipt) = case.batch(&script, &["--dry-run"]);
    assert_eq!(code, 0, "{receipt:#}");
    assert_eq!(opposite(&receipt).len(), 1, "{receipt:#}");
    let (code, receipt) = case.batch(&script, &[]);
    assert_eq!(code, 0, "{receipt:#}");
    assert_eq!(opposite(&receipt).len(), 1, "{receipt:#}");
}

#[test]
fn superseded_or_other_evidence_assessments_do_not_warn() {
    let case = Case::new();
    let (obs, hyp) = case.seed();
    let (_, first) = case.batch(
        &format!("assessment add {hyp} --relation supports --evidence {obs} --reason 'a'\n"),
        &[],
    );
    let earlier = first["created"][0]["id"].as_str().unwrap().to_owned();
    // Another observation: no shared evidence, no notice.
    let script = format!(
        "o2: observation add 'the second line' --source {} --lines 2 --caveat 'one line'\n\
         assessment add {hyp} --relation contradicts --evidence @o2 --reason 'b'\n",
        case.source
    );
    let (code, other) = case.batch(&script, &[]);
    assert_eq!(code, 0, "{other:#}");
    assert!(opposite(&other).is_empty(), "{other:#}");
    // Superseding the earlier one with the opposite relation is the
    // replacement the notice suggests: no notice.
    let workspace = case.root.to_str().unwrap();
    let (code, replaced) = json(
        &case.root,
        &[
            "--workspace",
            workspace,
            "--case",
            &case.case,
            "assessment",
            "supersede",
            &earlier,
            "--relation",
            "contradicts",
            "--evidence",
            &obs,
            "--reason",
            "changed my mind",
        ],
        None,
    );
    assert_eq!(code, 0, "{replaced:#}");
    assert!(opposite(&replaced).is_empty(), "{replaced:#}");
}

#[test]
fn material_objection_without_would_settle_is_refused_and_writes_nothing() {
    let case = Case::new();
    let (obs, hyp) = case.seed();
    let script = format!(
        "assessment add {hyp} --relation supports --evidence {obs} --reason 'a'\nconclusion add 'It is X' --support {obs} --scope 'here' --caveat 'c'\n"
    );
    let (code, receipt) = case.batch(&script, &[]);
    assert_eq!(code, 0, "{receipt:#}");
    let conclusion = receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|change| change["id"].as_str())
        .find(|id| id.starts_with("conc"))
        .unwrap()
        .to_owned();
    let before = case.read(&["objection", "list"]);
    let workspace = case.root.to_str().unwrap();
    let raise = |extra: &[&str]| {
        let mut args = vec![
            "--workspace",
            workspace,
            "--case",
            &case.case,
            "objection",
            "raise",
            &conclusion,
            "x",
            "--scope",
            "s",
        ];
        args.extend_from_slice(extra);
        json(&case.root, &args, None)
    };

    let (code, refused) = raise(&["--severity", "material"]);
    assert_eq!(code, 2, "{refused:#}");
    assert_eq!(refused["error"]["code"], "INVALID_INPUT");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--would-settle"),
        "{refused:#}"
    );
    let (code, dry) = raise(&["--severity", "material", "--dry-run"]);
    assert_eq!(code, 2, "{dry:#}");
    assert_eq!(case.read(&["objection", "list"]), before);

    let (code, accepted) = raise(&["--severity", "material", "--would-settle", "a second log"]);
    assert_eq!(code, 0, "{accepted:#}");
    assert!(
        warnings(&accepted)
            .iter()
            .all(|w| !w.contains("names nothing"))
    );

    // A critical objection keeps the warning-only behaviour.
    let (code, critical) = raise(&["--severity", "critical"]);
    assert_eq!(code, 0, "{critical:#}");
    assert!(
        warnings(&critical)
            .iter()
            .any(|w| w.contains("--would-settle TEXT")),
        "{critical:#}"
    );
}

#[test]
fn objection_raise_help_advertises_dry_run() {
    let dir = TempDir::new().unwrap();
    let (code, help) = run(dir.path(), &["objection", "raise", "--help"], None);
    assert_eq!(code, 0, "{help}");
    assert!(
        help.lines()
            .any(|line| line.contains("objection raise") && line.contains("--dry-run")),
        "{help}"
    );
}

#[test]
fn start_records_no_question_and_the_first_hypothesis_batch_records_it() {
    let case = Case::new();
    assert!(
        case.read(&["question", "list"])
            .contains("no questions yet")
    );
    assert!(
        case.read(&["show", &case.case])
            .contains("title [authored_data]: \"Why slow?\"")
    );

    // An observation-only batch needs no question and records none.
    let script = format!(
        "o1: observation add 'the first line' --source {} --lines 1 --caveat 'c'\n",
        case.source
    );
    let (code, receipt) = case.batch(&script, &[]);
    assert_eq!(code, 0, "{receipt:#}");
    assert!(
        warnings(&receipt)
            .iter()
            .all(|w| !w.contains("no open question")),
        "{receipt:#}"
    );
    assert!(
        case.read(&["question", "list"])
            .contains("no questions yet")
    );

    // The first hypothesis records the question from the case title.
    let (code, receipt) = case.batch("h1: hypothesis add 'A cause' --falsifier 'no'\n", &[]);
    assert_eq!(code, 0, "{receipt:#}");
    assert!(
        warnings(&receipt)
            .iter()
            .any(|w| w.contains("had no open question") && w.contains("Why slow?")),
        "{receipt:#}"
    );
    let questions = case.read(&["question", "list"]);
    assert!(
        questions.contains("Why slow?") && questions.contains("open"),
        "{questions}"
    );

    // Later batches do not record a second one.
    let (_, later) = case.batch("h2: hypothesis add 'Another cause' --falsifier 'no'\n", &[]);
    assert!(
        warnings(&later)
            .iter()
            .all(|w| !w.contains("no open question"))
    );
}
