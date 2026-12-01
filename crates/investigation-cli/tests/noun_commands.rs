//! bn-3dri: the noun commands (`observation add`, `hypothesis add`,
//! `assessment add`, `option compare`, `decision propose`, `case pause`, ...)
//! write the same transaction as `record`. Each command's `--print-envelope`
//! request commits through `record`, and the command itself, run after with
//! the same command ID, is the identical retry of that commit.
//! `case list`, `source list` and `source read SRC_ID` read.

use std::{
    path::Path,
    process::{Command, Output, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:noun-test";

fn invoke(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

fn json(cwd: &Path, args: &[&str], exit: i32) -> Value {
    let output = invoke(
        cwd,
        &[
            &[
                "--workspace",
                "casework",
                "--actor",
                ACTOR,
                "--format",
                "json",
            ],
            args,
        ]
        .concat(),
    );
    assert_eq!(output.status.code(), Some(exit), "{args:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Commit `args` as its printed envelope through `record`, retry the command
/// itself with the same command ID, and return the last created ID.
fn write(cwd: &Path, key: &str, args: &[&str]) -> String {
    let with_key = [args, &["--command-id", key]].concat();
    let envelope = json(cwd, &[&with_key[..], &["--print-envelope"]].concat(), 0);
    assert_eq!(envelope["command_id"], json!(key), "{envelope}");
    let path = cwd.join(format!("{key}.json"));
    std::fs::write(&path, serde_json::to_vec(&envelope).unwrap()).unwrap();
    let recorded = json(cwd, &["record", "--input", path.to_str().unwrap()], 0);
    assert_eq!(recorded["ok"], json!(true), "{recorded}");
    let retried = json(cwd, &with_key, 0);
    assert_eq!(
        retried["created"], recorded["created"],
        "{args:?}: {retried}"
    );
    assert_eq!(
        retried["changed"], recorded["changed"],
        "{args:?}: {retried}"
    );
    recorded["created"]
        .as_array()
        .and_then(|created| created.last())
        .or_else(|| recorded["changed"].as_array().and_then(|c| c.last()))
        .and_then(|change| change["id"].as_str())
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn noun_commands_write_what_record_writes() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(
        cwd.join("deploy.log"),
        "deploy api v2.3.1 started\nERROR migration 0042 failed: column \"region\" already exists\ndeploy aborted\n",
    )
    .unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    let start = invoke(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "start",
            "Why did the deploy fail?",
            "--attach",
            "deploy.log",
        ],
    );
    let shown = String::from_utf8(start.stdout).unwrap();
    assert!(shown.contains("\nsource  src-"), "{shown}");
    // bn-36nm: start prints the batch form to record with, in text.
    let step = shown
        .lines()
        .find(|line| line.starts_with("Record each arrival"))
        .unwrap();
    assert!(!step.contains("--format"), "{shown}");
    assert!(shown.contains("--lines 2 --caveat"), "{shown}");
    assert!(shown.contains(" batch - <<'EOF'"), "{shown}");

    let cases = json(cwd, &["case", "list"], 0);
    assert_eq!(cases["cases"].as_array().unwrap().len(), 1, "{cases}");
    assert_eq!(cases["cases"][0]["state"], json!("active"), "{cases}");
    let sources = json(cwd, &["source", "list"], 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    assert!(source.starts_with("src-"), "{sources}");
    let read = json(cwd, &["source", "read", &source, "--lines", "2:2"], 0);
    assert!(read.to_string().contains("migration 0042 failed"), "{read}");

    let observation = write(
        cwd,
        "obs-1",
        &[
            "observation",
            "add",
            "Migration 0042 failed",
            "--source",
            &source,
            "--quote",
            "ERROR migration 0042 failed",
            "--validity",
            "valid",
        ],
    );
    assert!(observation.starts_with("obs-"), "{observation}");

    // The case has no question yet: the first hypothesis records one from
    // the case title in the same transaction, and says so.
    let printed = json(
        cwd,
        &[
            "hypothesis",
            "add",
            "The migration ran twice",
            "--print-envelope",
        ],
        0,
    );
    assert_eq!(
        printed["operations"][0]["op"],
        json!("question.create"),
        "{printed}"
    );
    assert_eq!(
        printed["operations"][0]["payload"]["wording"],
        json!("Why did the deploy fail?")
    );
    let hypothesis = write(
        cwd,
        "hyp-1",
        &[
            "hypothesis",
            "add",
            "The migration ran twice",
            "--falsifier",
            "Only one run is logged",
        ],
    );
    assert!(hypothesis.starts_with("hyp-"), "{hypothesis}");
    // Now the question exists and is the default.
    let printed = json(cwd, &["option", "add", "Roll back", "--print-envelope"], 0);
    assert_eq!(
        printed["operations"].as_array().unwrap().len(),
        1,
        "{printed}"
    );
    assert!(
        printed["operations"][0]["payload"]["question_ref"]["id"]
            .as_str()
            .unwrap()
            .starts_with("q-"),
        "{printed}"
    );

    let assessment = write(
        cwd,
        "assess-1",
        &[
            "assessment",
            "add",
            &hypothesis,
            "--relation",
            "supports",
            "--evidence",
            &observation,
            "--reason",
            "The column already exists",
        ],
    );
    assert!(assessment.starts_with("assess-"), "{assessment}");
    let option = write(
        cwd,
        "opt-1",
        &[
            "option",
            "add",
            "Roll back to v2.3.0",
            "--tradeoff",
            "Loses region",
        ],
    );
    let criterion = write(
        cwd,
        "crit-1",
        &[
            "option",
            "criterion",
            "Downtime",
            "--kind",
            "soft",
            "--direction",
            "lower",
            "--scale",
            "Minutes of downtime",
            "--unit",
            "min",
        ],
    );
    let comparison = write(
        cwd,
        "cmp-1",
        &[
            "option",
            "compare",
            &option,
            "--criterion",
            &criterion,
            "--outcome",
            "meets",
            "--reason",
            "Rollback takes two minutes",
            "--evidence",
            &observation,
        ],
    );
    assert!(comparison.starts_with("cmp-"), "{comparison}");
    let decision = write(
        cwd,
        "dec-1",
        &[
            "decision",
            "propose",
            &option,
            "--consequence",
            "Region data waits for the fix",
            "--reopen-trigger",
            "The fix ships",
            "--comparison",
            &comparison,
        ],
    );
    assert!(decision.starts_with("dec-"), "{decision}");
    let conclusion = write(
        cwd,
        "concl-1",
        &[
            "conclusion",
            "add",
            "Migration 0042 broke the deploy",
            "--support",
            &observation,
            "--scope",
            "The 14:02 deploy",
            "--significance",
            "Fix the migration before redeploying",
        ],
    );
    assert!(conclusion.starts_with("concl-"), "{conclusion}");
    write(
        cwd,
        "note-1",
        &[
            "note",
            "add",
            "Check the schema history",
            "--on",
            &observation,
        ],
    );
    write(
        cwd,
        "pause-1",
        &["case", "pause", "--reason", "Waiting for the vendor log"],
    );
    let cases = json(cwd, &["case", "list"], 0);
    assert_eq!(cases["cases"][0]["state"], json!("paused"), "{cases}");
    write(
        cwd,
        "reopen-1",
        &["case", "reopen", "--reason", "The vendor log arrived"],
    );
    write(
        cwd,
        "amend-1",
        &[
            "hypothesis",
            "amend",
            &hypothesis,
            "--statement",
            "Migration 0042 ran twice",
            "--reason",
            "Narrowed",
        ],
    );
    write(
        cwd,
        "correct-1",
        &[
            "observation",
            "correct",
            &observation,
            "Migration 0042 failed on column region",
            "--quote",
            "column \"region\" already exists",
            "--reason",
            "More exact",
        ],
    );
    let corrected = json(cwd, &["show", &observation, "--depth", "full"], 0);
    assert_eq!(
        corrected["record"]["body"]["basis"]["text_quote"]["exact"],
        json!("column \"region\" already exists"),
        "{corrected}"
    );
    assert_eq!(
        corrected["record"]["body"]["validity"],
        json!("valid"),
        "{corrected}"
    );
}

#[test]
fn choices_come_from_every_branch_of_the_schema() {
    let help = invoke(cwd_free(), &["source", "withdraw", "--help"]);
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("corrected_by_erratum"), "{help}");
    assert!(help.contains("other"), "{help}");
}

fn cwd_free() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Owner decision (bn-3dri): `-h` and `--help` print the same help.
#[test]
fn short_and_long_help_are_identical() {
    for path in [
        &[][..],
        &["start"],
        &["source"],
        &["source", "read"],
        &["observation", "add"],
        &["hypothesis", "add"],
        &["option", "compare"],
        &["decision", "propose"],
        &["case", "list"],
        &["gaps", "list"],
        &["review", "packet"],
        &["workspace", "check"],
        &["workspace", "repair", "journal"],
        &["vault", "obsidian-setup"],
        &["method", "show"],
        &["docs"],
    ] {
        let short = invoke(cwd_free(), &[path, &["-h"]].concat());
        let long = invoke(cwd_free(), &[path, &["--help"]].concat());
        assert_eq!(short.status.code(), Some(0), "{path:?}");
        assert_eq!(short.stdout, long.stdout, "{path:?}");
    }
}

/// Iteration 2 of bn-3dri: the repairs and reads that the first 48-family
/// run showed agents needing.
#[test]
fn validity_relation_and_list_repairs() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("deploy.log"), "ERROR migration 0042 failed\n").unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    json(
        cwd,
        &[
            "start",
            "Why did the deploy fail?",
            "--attach",
            "deploy.log",
        ],
        0,
    );
    let sources = json(cwd, &["source", "list"], 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    let observation = write(
        cwd,
        "obs-u",
        &[
            "observation",
            "add",
            "Migration 0042 failed",
            "--source",
            &source,
            "--quote",
            "migration 0042 failed",
            "--validity",
            "unknown",
        ],
    );
    let hypothesis = write(
        cwd,
        "hyp-u",
        &["hypothesis", "add", "The migration ran twice"],
    );

    // Unknown validity: the refusal's repair is the command that records
    // the judgement, with the real IDs, and it commits.
    let refused = json(
        cwd,
        &[
            "assessment",
            "add",
            &hypothesis,
            "--relation",
            "supports",
            "--evidence",
            &observation,
            "--reason",
            "r",
        ],
        5,
    );
    assert_eq!(refused["error"]["code"], json!("GATE_FAILED"), "{refused}");
    let repair: Vec<String> =
        serde_json::from_value(refused["error"]["repair"]["argv"].clone()).unwrap();
    let at = repair
        .iter()
        .position(|word| word == "observation")
        .unwrap();
    assert_eq!(
        repair[at..],
        [
            "observation",
            "correct",
            observation.as_str(),
            "--validity",
            "valid",
            "--reason",
            "WHY THE READING HOLDS"
        ],
        "{refused}"
    );
    assert!(repair.contains(&"--case".to_owned()), "{repair:?}");
    let mut argv: Vec<&str> = repair[1..].iter().map(String::as_str).collect();
    argv.retain(|word| *word != "--format");
    let corrected = invoke(cwd, &argv);
    assert_eq!(corrected.status.code(), Some(0), "{corrected:?}");
    let shown = json(cwd, &["show", &observation, "--depth", "full"], 0);
    assert_eq!(
        shown["record"]["body"]["validity"],
        json!("valid"),
        "{shown}"
    );
    assert_eq!(
        shown["record"]["body"]["value"]["statement"],
        json!("Migration 0042 failed"),
        "{shown}"
    );
    json(
        cwd,
        &[
            "assessment",
            "add",
            &hypothesis,
            "--relation",
            "supports",
            "--evidence",
            &observation,
            "--reason",
            "r",
        ],
        0,
    );

    // An invented relation: the repair is the same command with the
    // relation the word meant.
    let refused = json(
        cwd,
        &[
            "assessment",
            "add",
            &hypothesis,
            "--relation",
            "weakens",
            "--evidence",
            &observation,
            "--reason",
            "r",
        ],
        2,
    );
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("non_diagnostic (bears on neither side)"),
        "{refused}"
    );
    let repair = refused["error"]["repair"]["argv"].to_string();
    assert!(
        repair.contains("\"contradicts\"") && !repair.contains("weakens"),
        "{refused}"
    );

    // The list commands, and `list observation` written the other way round.
    let listed = json(cwd, &["observation", "list"], 0);
    assert_eq!(listed["records"][0]["id"], json!(observation), "{listed}");
    assert_eq!(
        listed["records"][0]["fields"]["validity"],
        json!("valid"),
        "{listed}"
    );
    let listed = json(cwd, &["assessment", "list"], 0);
    assert_eq!(
        listed["records"][0]["fields"]["subject"],
        json!(hypothesis),
        "{listed}"
    );
    assert_eq!(json(cwd, &["conclusion", "list"], 0)["records"], json!([]));
    let refused = json(cwd, &["list", "observation"], 2);
    assert!(
        refused["error"]["repair"]["argv"]
            .to_string()
            .contains("\"observation\",\"list\""),
        "{refused}"
    );
}

/// Old names point to their new commands; clap's own tip sent `frontier`
/// to `note`.
#[test]
fn renamed_commands_name_their_replacement() {
    for (old, new) in [
        (&["frontier"][..], &["gaps", "list"][..]),
        (&["observe", "TEXT"], &["observation", "add", "TEXT"]),
        (&["evidence", "read", "SRC"], &["source", "read", "SRC"]),
        (&["tldr"], &["docs", "tldr"]),
    ] {
        let args = [&["--workspace", "casework", "--format", "json"][..], old].concat();
        let output = invoke(cwd_free(), &args);
        assert_eq!(output.status.code(), Some(2), "{old:?}: {output:?}");
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        let repair: Vec<String> =
            serde_json::from_value(value["error"]["repair"]["argv"].clone()).unwrap();
        assert_eq!(repair[repair.len() - new.len()..], *new, "{old:?}: {value}");
        assert!(repair.contains(&"--workspace".to_owned()), "{value}");
        assert!(
            !value["error"]["message"]
                .as_str()
                .unwrap()
                .contains("similar"),
            "{value}"
        );
    }
}

/// `schema` with no argument lists the operations.
#[test]
fn bare_schema_lists_operations() {
    let bare = invoke(cwd_free(), &["schema"]);
    let listed = invoke(cwd_free(), &["schema", "--list"]);
    assert_eq!(bare.status.code(), Some(0), "{bare:?}");
    assert_eq!(bare.stdout, listed.stdout);
}

/// bn-h5r7: a record-list flag takes several records after one flag
/// (`--support A B`) or between commas (`--support A,B`), as if repeated.
/// A word that is the command's own argument stays refused, as before.
#[test]
fn record_flags_take_several_values() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("deploy.log"), "ERROR one\nERROR two\n").unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    json(cwd, &["start", "Why?", "--attach", "deploy.log"], 0);
    let sources = json(cwd, &["source", "list"], 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    let first = write(
        cwd,
        "obs-m1",
        &[
            "observation",
            "add",
            "one",
            "--source",
            &source,
            "--lines",
            "1",
        ],
    );
    let second = write(
        cwd,
        "obs-m2",
        &[
            "observation",
            "add",
            "two",
            "--source",
            &source,
            "--lines",
            "2",
        ],
    );
    let refs = |support: &[&str]| {
        let envelope = json(
            cwd,
            &[
                &[
                    "conclusion",
                    "add",
                    "C",
                    "--scope",
                    "s",
                    "--significance",
                    "g",
                ][..],
                support,
                &["--print-envelope"],
            ]
            .concat(),
            0,
        );
        envelope["operations"][0]["payload"]["support_refs"].clone()
    };
    let repeated = refs(&["--support", &first, "--support", &second]);
    assert_eq!(repeated.as_array().map(Vec::len), Some(2), "{repeated}");
    assert_eq!(refs(&["--support", &first, &second]), repeated);
    let joined = format!("{first},{second}");
    assert_eq!(refs(&["--support", &joined]), repeated);

    // In a batch, labels too.
    let lines = format!(
        "o1: observation add 'one again' --source {source} --lines 1\n\
         c1: conclusion add 'D' --support @o1 {first} {second} --scope s --significance g\n\
         c2: conclusion add 'E' --support @o1,{first} --scope s --significance g\n"
    );
    std::fs::write(cwd.join("lines.txt"), lines).unwrap();
    let batch = json(cwd, &["batch", "lines.txt"], 0);
    let text = batch.to_string();
    assert!(!text.contains("unexpected argument"), "{batch}");

    let hypothesis = write(cwd, "hyp-m", &["hypothesis", "add", "H"]);
    let output = invoke(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "assessment",
            "add",
            "--relation",
            "inconclusive",
            "--evidence",
            &first,
            &second,
            &hypothesis,
            "--reason",
            "r",
        ],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(stderr.contains("unexpected argument"), "{stderr}");
}

/// bn-h5r7, ADR 0027: an observation quoted by --lines or --quote, with no
/// --validity, is valid by default and says so; a stated validity wins and
/// a correction with --validity clears the default; an observation that
/// quotes only itself stays unknown. A conclusion needs no --significance.
#[test]
fn quoted_observations_default_to_valid() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("deploy.log"), "ERROR one\nretry ok\nthird\n").unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    json(cwd, &["start", "Why?", "--attach", "deploy.log"], 0);
    let sources = json(cwd, &["source", "list"], 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    let add = |key: &str, extra: &[&str]| {
        write(
            cwd,
            key,
            &[
                &["observation", "add", "a reading", "--source", &source][..],
                extra,
            ]
            .concat(),
        )
    };
    let lines = add("obs-d1", &["--lines", "1"]);
    let quoted = add("obs-d2", &["--quote", "retry ok"]);
    let stated = add("obs-d3", &["--lines", "3", "--validity", "unknown"]);
    let validity = |id: &str| {
        let shown = json(cwd, &["show", id, "--depth", "full"], 0);
        let body = &shown["record"]["body"];
        (
            body["validity"].as_str().unwrap_or_default().to_owned(),
            body["validity_default"].as_str().map(str::to_owned),
        )
    };
    assert_eq!(validity(&lines), ("valid".into(), Some("quoted".into())));
    assert_eq!(validity(&quoted), ("valid".into(), Some("quoted".into())));
    assert_eq!(validity(&stated), ("unknown".into(), None));

    let brief = invoke(cwd, &["--workspace", "casework", "brief"]);
    let text = String::from_utf8_lossy(&brief.stdout);
    assert!(
        text.contains(&format!(
            "{lines}  active / current  use in_use  validity valid (default: quoted)"
        )),
        "{text}"
    );

    json(
        cwd,
        &[
            "observation",
            "correct",
            &quoted,
            "--validity",
            "partial",
            "--reason",
            "checked",
        ],
        0,
    );
    assert_eq!(validity(&quoted), ("partial".into(), None));

    // The default makes a quoted reading usable as support at once.
    let hypothesis = write(cwd, "hyp-d", &["hypothesis", "add", "One error"]);
    write(
        cwd,
        "assess-d",
        &[
            "assessment",
            "add",
            &hypothesis,
            "--relation",
            "supports",
            "--evidence",
            &lines,
            "--reason",
            "r",
        ],
    );
    write(
        cwd,
        "concl-d",
        &[
            "conclusion",
            "add",
            "One error",
            "--support",
            &lines,
            "--scope",
            "This log",
        ],
    );
}

/// bn-h5r7: a batch command may continue on the next line after a trailing
/// backslash, with blank lines and # comments between commands. A refusal
/// names the command's number, not the physical line, and its resend is the
/// joined command.
#[test]
fn batch_lines_continue_after_a_backslash() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("deploy.log"), "ERROR one\nretry ok\n").unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    json(cwd, &["start", "Why?", "--attach", "deploy.log"], 0);
    let sources = json(cwd, &["source", "list"], 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    let lines = format!(
        "# first reading\n  o1: observation add 'One error' \\\n      --source {source} --lines 1\n\n  \
         h1: hypothesis add 'H' \\\n      --falsifier 'F'\n  \
         a1: assessment add @h1 --relation weakens \\\n      --evidence @o1 --reason 'R'\n"
    );
    std::fs::write(cwd.join("lines.txt"), lines).unwrap();
    let batch = json(cwd, &["batch", "lines.txt"], 8);
    let refused = &batch["refused_lines"];
    assert_eq!(refused.as_array().map(Vec::len), Some(1), "{batch}");
    assert_eq!(refused[0]["line"], json!(3), "{batch}");
    let resend = refused[0]["resend"].as_str().unwrap_or_default();
    assert!(
        resend.contains("--relation contradicts --evidence '@o1' --reason R")
            && refused[0]["command"]
                == json!("a1: assessment add @h1 --relation weakens --evidence @o1 --reason 'R'")
            && !resend.contains('\\')
            && !resend.contains('\n'),
        "{batch}"
    );
}

/// bn-h5r7: a line that starts with a flag is the rest of the command above
/// it whose backslash was lost: it joins that command and the receipt says
/// so. After a blank line it belongs to no command, and the batch is refused.
#[test]
fn a_flag_line_joins_the_command_above() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("deploy.log"), "ERROR one\n").unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    json(cwd, &["start", "Why?", "--attach", "deploy.log"], 0);
    let sources = json(cwd, &["source", "list"], 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    std::fs::write(
        cwd.join("joined.txt"),
        format!("  o1: observation add 'One error'\n      --source {source} --lines 1\n"),
    )
    .unwrap();
    let joined = json(cwd, &["batch", "joined.txt"], 0);
    assert_eq!(
        joined["items"]["o1"]
            .as_str()
            .map(|id| id.starts_with("obs-")),
        Some(true),
        "{joined}"
    );
    let warned = joined["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning
                .as_str()
                .unwrap_or_default()
                .starts_with("Line 1: a line below it starts with --source")
        });
    assert!(warned, "{joined}");

    std::fs::write(
        cwd.join("orphan.txt"),
        "hypothesis add 'H'\n\n--falsifier 'F'\n",
    )
    .unwrap();
    let refused = json(cwd, &["batch", "orphan.txt"], 2);
    let message = refused["error"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("starts with the flag --falsifier"),
        "{refused}"
    );
}
