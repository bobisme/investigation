//! bn-3hne: `investigation report` prints the report of the current case for
//! the person the agent answers to. It is the bytes `export` writes for the
//! same snapshot, kind and audience; it writes nothing into the workspace
//! and runs under `--read-only`; `--kind auto` chooses by the case's mode
//! and content and says which on stderr, so stdout holds the report alone.
//! Each run logs its command and output; `cargo test --test report --
//! --nocapture` shows them.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";

/// The demo scenarios, the kind `--kind auto` chooses for each and why. The
/// performance case (scenario B) is a measurement study with a frozen
/// equivalence margin; the debug case's runs test an explanation, which a
/// case report gives; the choice case weighs three options against its
/// criteria, with no choice accepted; the research case is none of these.
const DEMOS: &[(&str, &str, &str)] = &[
    (
        "debug",
        "case-report",
        "no decision is accepted, no two options are compared, and no frozen equivalence \
         margin or measurement-validity judgment marks a measurement study",
    ),
    (
        "performance",
        "analysis-report",
        "it is a measurement study: a frozen plan sets an equivalence margin",
    ),
    (
        "research",
        "case-report",
        "no decision is accepted, no two options are compared, and no frozen equivalence \
         margin or measurement-validity judgment marks a measurement study",
    ),
    (
        "choice",
        "decision-record",
        "comparisons weigh two or more options against criteria",
    ),
];

fn run(cwd: &Path, args: &[&str]) -> (i32, Vec<u8>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .env_remove("INVESTIGATION_READ_ONLY")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let code = output.status.code().unwrap_or(-1);
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!("$ investigation {}", args.join(" "));
    println!("  exit {code}, {} byte(s) on stdout", output.stdout.len());
    for line in stderr.lines() {
        println!("  {line}");
    }
    (code, output.stdout, stderr)
}

fn ok(cwd: &Path, args: &[&str]) -> (Vec<u8>, String) {
    let (code, stdout, stderr) = run(cwd, args);
    assert_eq!(
        code,
        0,
        "{args:?}\n{}\n{stderr}",
        String::from_utf8_lossy(&stdout)
    );
    (stdout, stderr)
}

fn json_of(cwd: &Path, args: &[&str]) -> Value {
    let args = [args, &["--format", "json"]].concat();
    let (stdout, _) = ok(cwd, &args);
    serde_json::from_slice(&stdout).unwrap()
}

fn demo(cwd: &Path, scenario: &str) {
    ok(cwd, &["demo", "--scenario", scenario, scenario]);
}

/// The main file `export` writes for `kind` and `audience`.
fn exported(cwd: &Path, workspace: &str, kind: &str, audience: &str, out: &str) -> Vec<u8> {
    ok(
        cwd,
        &[
            "--workspace",
            workspace,
            "export",
            "--kind",
            kind,
            "--audience",
            audience,
            "--out",
            out,
        ],
    );
    std::fs::read(cwd.join(out).join(format!("{kind}.md"))).unwrap()
}

/// Every file under `root` with its bytes.
fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                files.insert(
                    path.strip_prefix(root).unwrap().to_path_buf(),
                    std::fs::read(&path).unwrap(),
                );
            }
        }
    }
    files
}

/// `--kind auto` on the four demo scenarios: the kind on stderr, the report
/// alone on stdout, and the same bytes as `export`'s file for that kind,
/// from stdout, from `--out FILE` and in `--format json`.
#[test]
fn report_prints_the_bytes_export_writes_and_names_the_kind_it_chose() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    for (scenario, kind, why) in DEMOS {
        demo(cwd, scenario);
        let (stdout, stderr) = ok(cwd, &["--workspace", scenario, "report"]);
        assert!(
            stderr.starts_with(&format!("Kind: {kind}, because {why}. ")),
            "{scenario}: {stderr}"
        );
        assert!(
            stderr.contains("--kind case, analysis or decision chooses another."),
            "{stderr}"
        );
        // The status follows the kind on stderr; demos are drafts.
        assert!(
            stderr.lines().nth(1).unwrap().starts_with("Draft"),
            "{stderr}"
        );
        assert!(!stderr.contains("command_id"), "{stderr}");
        let file = exported(
            cwd,
            scenario,
            kind,
            "internal",
            &format!("{scenario}-export"),
        );
        assert_eq!(
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&file),
            "{scenario}"
        );
        assert_eq!(stdout, file, "{scenario}");
        // Nothing but the report on stdout: no command ID, kind or status.
        let text = String::from_utf8(stdout).unwrap();
        assert!(text.starts_with("# "), "{text}");
        assert!(!text.contains("command_id") && !text.contains("Kind: "));
        // The appendix ends with how to keep a verifiable copy.
        let last = text.lines().last().unwrap();
        assert!(
            last.starts_with("- A verifiable copy: `investigation --case ")
                && last.contains(&format!(
                    " export --kind {kind} --audience internal --snapshot "
                )),
            "{last}"
        );

        let out = format!("{scenario}.md");
        let (receipt, _) = ok(cwd, &["--workspace", scenario, "report", "--out", &out]);
        assert_eq!(std::fs::read(cwd.join(&out)).unwrap(), file);
        let receipt = String::from_utf8(receipt).unwrap();
        assert!(receipt.starts_with("Draft"), "{receipt}");
        assert!(
            receipt.ends_with(&format!("wrote {out}  {} byte(s)\n", file.len())),
            "{receipt}"
        );

        let json = json_of(cwd, &["--workspace", scenario, "report"]);
        assert_eq!(json["schema_version"], "inv.response.v1", "{json}");
        assert_eq!(json["ok"], true);
        assert_eq!(json["result"], "report");
        assert_eq!(json["kind"], *kind);
        assert_eq!(json["kind_chosen"], "auto");
        assert_eq!(json["kind_reason"], *why);
        assert_eq!(json["status"], "draft");
        assert_eq!(json["report"].as_str().unwrap().as_bytes(), file);
        assert!(
            json["banner"][0].as_str().unwrap().starts_with("Draft"),
            "{json}"
        );
        assert!(json["snapshot"]["head_hash"].is_string(), "{json}");
        assert_eq!(json["identifiers"], "canonical");
    }

    // --kind chooses another; its bytes are export's for that kind.
    let (stdout, stderr) = ok(
        cwd,
        &["--workspace", "debug", "report", "--kind", "analysis"],
    );
    assert!(
        stderr.starts_with("Kind: analysis-report, because --kind analysis."),
        "{stderr}"
    );
    assert_eq!(
        stdout,
        exported(
            cwd,
            "debug",
            "analysis-report",
            "internal",
            "debug-analysis"
        )
    );

    // Public remaps IDs as export does, to the same bytes.
    let (stdout, _) = ok(
        cwd,
        &["--workspace", "research", "report", "--audience", "public"],
    );
    let public = exported(cwd, "research", "case-report", "public", "research-public");
    assert_eq!(stdout, public);
    let case = json_of(cwd, &["--workspace", "research", "brief"])["case"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!String::from_utf8_lossy(&stdout).contains(&case));
    // It is incomplete: the appendix says export marks that in its manifest,
    // and does not name a manifest the printed report lacks.
    let public = String::from_utf8(stdout).unwrap();
    assert!(
        public.contains(
            "Incomplete: something was withheld from this audience or left out. `export` marks \
             this in the manifest it writes beside the report, and lists what was withheld in \
             its own output, never in the export."
        ),
        "{public}"
    );
    assert!(!public.contains("export-manifest.json says so"), "{public}");

    // --no-appendix: the body alone, the same bytes up to the appendix.
    let (full, _) = ok(cwd, &["--workspace", "choice", "report"]);
    let (body, _) = ok(cwd, &["--workspace", "choice", "report", "--no-appendix"]);
    let body = String::from_utf8(body).unwrap();
    let full = String::from_utf8(full).unwrap();
    assert!(!body.contains("## Appendix"), "{body}");
    assert!(body.ends_with('\n') && !body.ends_with("\n\n"), "{body}");
    assert!(full.starts_with(&body), "{body}");
    assert!(full[body.len()..].starts_with("\n## Appendix: records and verification\n"));
}

/// `report` reads: under `--read-only` it prints the report and no file of
/// the workspace changes; `--out` is a write, refused there, and never
/// replaces a file.
#[test]
fn report_writes_nothing_into_the_workspace_and_runs_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    demo(cwd, "debug");
    let workspace = cwd.join("debug");
    // A first read may fill disposable caches; the snapshot is taken after.
    ok(cwd, &["--workspace", "debug", "brief"]);
    let before = tree(&workspace);
    let (stdout, _) = ok(cwd, &["--workspace", "debug", "--read-only", "report"]);
    assert!(stdout.starts_with(b"# "));
    json_of(cwd, &["--workspace", "debug", "--read-only", "report"]);
    let (code, _, stderr) = run(cwd, &["--workspace", "debug", "report"]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(tree(&workspace), before, "report changed the workspace");

    let (code, stdout, stderr) = run(
        cwd,
        &[
            "--workspace",
            "debug",
            "--read-only",
            "report",
            "--out",
            "r.md",
        ],
    );
    assert_eq!(code, 2, "{stderr}");
    assert!(stdout.is_empty());
    assert!(stderr.contains("READ_ONLY_REFUSED"), "{stderr}");
    assert!(!cwd.join("r.md").exists());

    std::fs::write(cwd.join("kept.md"), "mine\n").unwrap();
    let (code, _, stderr) = run(cwd, &["--workspace", "debug", "report", "--out", "kept.md"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("--out: The --out file already exists"),
        "{stderr}"
    );
    assert_eq!(
        std::fs::read_to_string(cwd.join("kept.md")).unwrap(),
        "mine\n"
    );
    let (code, _, stderr) = run(
        cwd,
        &[
            "--workspace",
            "debug",
            "report",
            "--out",
            "debug/state/report.md",
        ],
    );
    assert_eq!(code, 2, "{stderr}");
    assert!(!workspace.join("state/report.md").exists());
}

/// A case of some hundred records: `report` stays within the warm read
/// budget of plan §10.5 (250 ms p95, set for release builds). A debug build
/// is several times slower, so here the bound is that budget times the
/// debug factor `brief` shows on the same case, and `just bench` measures
/// it on release builds against 250 ms.
#[test]
fn the_report_of_a_large_case_stays_within_the_read_budget() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let log: String = (0..200)
        .map(|index| {
            format!(
                "12:{:02}:{:02} job {index}: waited on the pool\n",
                index / 60,
                index % 60
            )
        })
        .collect();
    std::fs::write(cwd.join("pool.log"), log).unwrap();
    ok(
        cwd,
        &[
            "start",
            "What held the pool?",
            "--attach",
            "./pool.log",
            "--actor",
            ACTOR,
        ],
    );
    let source = json_of(cwd, &["--workspace", "casework", "source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for chunk in 0..4 {
        let mut lines = String::new();
        for index in 0..40 {
            let line = chunk * 40 + index + 1;
            lines.push_str(&format!(
                "o{index}: observation add 'Job {line} waited on the pool' --source {source} --lines {line}\n"
            ));
        }
        for index in 0..8 {
            lines.push_str(&format!(
                "h{index}: hypothesis add 'Cause {chunk}-{index} held the pool' --falsifier 'A free connection {chunk}-{index}'\n\
                 assessment add @h{index} --relation supports --evidence @o{} --evidence @o{} --reason 'Both waits fall inside it'\n",
                index * 5,
                index * 5 + 1
            ));
        }
        lines.push_str(&format!(
            "conclusion add 'Cause {chunk}-0 held the pool' --support @o0 --support @o1 --scope 'This log' --caveat 'One log' --confirms @h0\n"
        ));
        let words = [
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
            "batch",
            "-",
        ];
        let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
            .current_dir(cwd)
            .env_remove("AGENT")
            .args(words)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(lines.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    }
    let records = json_of(cwd, &["--workspace", "casework", "brief"]);
    assert!(records["case"]["id"].is_string(), "{records}");

    // Warm: each command once untimed, then the fastest of five.
    let fastest = |args: &[&str]| {
        ok(cwd, args);
        (0..5)
            .map(|_| {
                let at = Instant::now();
                ok(cwd, args);
                at.elapsed()
            })
            .min()
            .unwrap()
    };
    let brief = fastest(&["--workspace", "casework", "brief", "--format", "json"]);
    let report = fastest(&["--workspace", "casework", "report"]);
    println!("brief {brief:?}, report {report:?}");
    // The read budget, scaled by how much slower than it this build reads a
    // brief, but never below the budget itself.
    let budget = Duration::from_millis(250);
    let factor = (brief.as_secs_f64() / budget.as_secs_f64()).max(1.0);
    assert!(
        report.as_secs_f64() <= 2.0 * factor * budget.as_secs_f64(),
        "report took {report:?}; brief took {brief:?}"
    );
}

/// `report --help`, as printed, is the golden
/// `fixtures/development/report-help.txt`; it says when to use `report` and
/// when `brief`. `INVESTIGATION_BLESS_HELP=1` rewrites it.
#[test]
fn report_help_says_when_to_use_it_and_when_brief() {
    let dir = tempfile::tempdir().unwrap();
    let (stdout, _) = ok(dir.path(), &["report", "--help"]);
    let help = String::from_utf8(stdout).unwrap();
    for taught in [
        "for the person the agent answers to",
        "successor agent or a reviewer",
        "use brief",
        "--read-only",
        "--kind auto",
        "--require-final",
        "use export",
    ] {
        assert!(help.contains(taught), "{taught}\n{help}");
    }
    let golden =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/development/report-help.txt");
    if std::env::var_os("INVESTIGATION_BLESS_HELP").is_some() {
        std::fs::write(&golden, &help).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&golden).unwrap_or_default(),
        help,
        "report help changed; INVESTIGATION_BLESS_HELP=1 rewrites the golden"
    );
    // brief's help points the other way.
    let (stdout, _) = ok(dir.path(), &["brief", "--help"]);
    let brief = String::from_utf8(stdout).unwrap();
    assert!(
        brief.contains("successor agent or a")
            && brief.contains(
                "write the report instead:\nrun report draft, write its slots, run report check, then report submit."
            ),
        "{brief}"
    );
    // Root help teaches the report sequence. The quick reference gives
    // copyable commands (ADR 0035).
    let (stdout, _) = ok(dir.path(), &["--help"]);
    let root = String::from_utf8(stdout).unwrap();
    assert!(
        root.contains("run report draft, write its slots, run report check, then report submit"),
        "{root}"
    );
    let (stdout, _) = ok(dir.path(), &["docs", "tldr"]);
    let quick = String::from_utf8(stdout).unwrap();
    assert!(
        quick.contains("investigation --workspace ./casework report draft > report.md\n")
            && quick.contains("investigation --workspace ./casework report check report.md\n"),
        "{quick}"
    );
}

/// bn-2elb: an attached text file is recorded as three Artifacts by design:
/// the original bytes, its UTF-8 text derivative (`decode_utf8`, the same
/// bytes and digest, which quotes read) and the retained import request.
/// The report appendix and `show SRC` say which is which, so the two files
/// with one digest do not read as a duplicate write.
#[test]
fn a_sources_files_say_what_each_is() {
    let dir = tempfile::tempdir().unwrap();
    let sources = dir.path().join("sources");
    std::fs::create_dir(&sources).unwrap();
    let file = sources.join("notes.txt");
    std::fs::write(&file, "first line\nsecond line\n").unwrap();
    ok(
        dir.path(),
        &[
            "init",
            "ws",
            "--no-vault",
            "--import-root",
            &sources.display().to_string(),
        ],
    );
    let started = json_of(
        dir.path(),
        &[
            "--workspace",
            "ws",
            "--actor",
            ACTOR,
            "start",
            "Why is the second line there?",
            "--attach",
            &file.display().to_string(),
        ],
    );
    let created: Vec<&str> = started["created"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    let source = created.iter().find(|id| id.starts_with("src-")).unwrap();
    let artifacts: Vec<&str> = created
        .iter()
        .copied()
        .filter(|id| id.starts_with("art-"))
        .collect();
    assert_eq!(artifacts.len(), 3, "{started}");

    let (stdout, _) = ok(
        dir.path(),
        &["--workspace", "ws", "report", "--kind", "case"],
    );
    let report = String::from_utf8(stdout).unwrap();
    let files: Vec<&str> = report
        .lines()
        .filter(|line| line.starts_with("  - File "))
        .collect();
    assert_eq!(files.len(), 3, "{report}");
    let line_of = |role: &str| {
        files
            .iter()
            .find(|line| line.contains(&format!(" ({role}): ")))
            .unwrap_or_else(|| panic!("no {role} file line:\n{report}"))
    };
    let original = line_of("original");
    assert!(
        original.contains(", the acquired bytes, bytes `sha256:"),
        "{original}"
    );
    let original_id = artifacts
        .iter()
        .find(|id| original.contains(&format!("`{id}` revision 1")))
        .unwrap();
    let derivative = line_of("derivative");
    assert!(
        derivative.contains(&format!(
            ", decode_utf8 of `{original_id}` revision 1, the same bytes, bytes `sha256:"
        )),
        "{derivative}"
    );
    let manifest = line_of("manifest");
    assert!(
        manifest.contains(", the retained import request, bytes `sha256:"),
        "{manifest}"
    );

    let (stdout, _) = ok(dir.path(), &["--workspace", "ws", "show", source]);
    let show = String::from_utf8(stdout).unwrap();
    for title in [
        "\"original: the acquired bytes\"".to_owned(),
        format!(
            "\"derivative: decode_utf8 of {original_id}, the same bytes (text/plain; charset=utf-8)\""
        ),
        "\"manifest: the retained import request (application/json)\"".to_owned(),
    ] {
        assert!(show.contains(&title), "{title} not in:\n{show}");
    }
}

/// bn-2war: `report` writes only the Markdown, so it must not say that a
/// human file's copy lies beside it. It says `export` makes the copy, and in
/// that export the path it names holds the captured bytes.
#[test]
fn report_names_the_human_file_copy_that_only_export_writes() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    demo(cwd, "debug");
    let case = json_of(cwd, &["--workspace", "debug", "brief"])["case"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    // A snapshot as earlier workspaces hold it (ADR 0043): the bytes
    // retained by an ingest, then a note annotation naming the file.
    let note: &[u8] = b"# Plan\n\nThe proxy timeout is 30 s.\n";
    let inbox = cwd.join("debug/inbox");
    std::fs::create_dir_all(&inbox).unwrap();
    std::fs::write(inbox.join("plan.md"), note).unwrap();
    let write = |name: &str, value: Value| {
        std::fs::write(cwd.join(name), value.to_string()).unwrap();
    };
    write(
        "ingest.json",
        serde_json::json!({
            "schema_version": "inv.ingest.v1", "command_id": "note-bytes", "actor": ACTOR,
            "case_id": case,
            "source": {"title": "Human file snapshot: Notes/plan.md",
                "identity": "Notes/plan.md", "format": "text/markdown"},
            "paths": [inbox.join("plan.md")], "classification": "internal",
            "extract_text": false
        }),
    );
    let ingested = json_of(
        cwd,
        &[
            "--workspace",
            "debug",
            "source",
            "ingest",
            "--input",
            "ingest.json",
        ],
    );
    let item = &ingested["items"][0];
    write(
        "annotate.json",
        serde_json::json!({
            "schema_version": "inv.command.v1", "command_id": "note-annotation",
            "case_id": case, "actor": ACTOR, "preconditions": [],
            "operations": [{"op": "annotation.add", "payload": {
                "subject_refs": [{"id": case, "revision": 1}],
                "content": {"kind": "artifact",
                    "artifact_ref": {"id": item["artifact_id"], "revision": 1},
                    "digest": item["digest"]},
                "role": "note",
                "classification": {"level": "internal", "reason": null, "tags": []},
                "human_file": {"path": "Notes/plan.md"}}}]
        }),
    );
    ok(
        cwd,
        &["--workspace", "debug", "record", "--input", "annotate.json"],
    );

    let member = format!(
        "human/sha256/{}",
        item["digest"]
            .as_str()
            .unwrap()
            .trim_start_matches("sha256:")
    );
    for (flag, kind) in [("case", "case-report"), ("decision", "decision-record")] {
        let (stdout, _) = ok(cwd, &["--workspace", "debug", "report", "--kind", flag]);
        let out = format!("{flag}-export");
        let file = exported(cwd, "debug", kind, "internal", &out);
        assert_eq!(
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&file),
            "{kind}"
        );
        assert_eq!(stdout, file, "{kind}");

        let report = String::from_utf8(stdout).unwrap();
        assert!(!report.contains("beside this report"), "{report}");
        assert!(
            report.contains("| `Notes/plan.md` | note snapshot | `human` | `export` copies it |"),
            "{report}"
        );
        assert!(
            report.contains(&format!(
                "; `export` of this report puts the captured copy at `{member}`;"
            )),
            "{report}"
        );
        assert_eq!(std::fs::read(cwd.join(&out).join(&member)).unwrap(), note);
    }
    assert!(!cwd.join("human").exists(), "report wrote a copy");
}
