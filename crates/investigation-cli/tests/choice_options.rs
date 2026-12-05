//! bn-yni5: the options of an answered choice are its rivals. An option the
//! case records but never disposes of is reported by `gaps audit`
//! (`option.unaddressed`, builtin-blindspot.v3), is a finishing step of
//! `next` with the same gap in `gaps list`, and is listed by its own label in
//! the report draft's "What else we considered" material with the commands
//! that rule it out or mark it eligible. Disposing of each option, or a
//! decision that selects it, ends all three.
//! `cargo test --test choice_options -- --nocapture` logs every command.

use std::{
    collections::BTreeMap,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";

const NOTE: &str = "\
Option A, plain CSV, is readable without vendor software.
Option B, Lattice 2, is readable without vendor software and fits in 3 TB.
Option C, the vendor format, needs the vendor reader to open.
";

fn run(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(text) = stdin {
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!("$ investigation {}", args.join(" "));
    println!("  exit {code}");
    for line in stdout.lines().chain(stderr.lines()) {
        println!("    {line}");
    }
    (code, stdout, stderr)
}

fn json(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, Value) {
    let args = [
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
    .concat();
    let (code, stdout, stderr) = run(cwd, &args, stdin);
    let value =
        serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}\n{stderr}"));
    (code, value)
}

fn batch(cwd: &Path, text: &str) -> BTreeMap<String, String> {
    let (code, receipt) = json(cwd, &["batch", "-"], Some(text));
    assert_eq!(code, 0, "{receipt:#}");
    receipt["items"]
        .as_object()
        .map(|items| {
            items
                .iter()
                .map(|(name, id)| (name.clone(), id.as_str().unwrap().to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

/// The archive choice: three options, one hard criterion that option C
/// fails, and no answer yet.
fn choice(cwd: &Path) -> BTreeMap<String, String> {
    std::fs::write(cwd.join("note.txt"), NOTE).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "Which archive format should we use?",
            "--attach",
            "./note.txt",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let (_, sources) = json(cwd, &["source", "list"], None);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    batch(
        cwd,
        &format!(
            "\
o1: observation add 'A is readable without vendor software' --source {source} --lines 1
o2: observation add 'B is readable without vendor software and fits' --source {source} --lines 2
o3: observation add 'C needs the vendor reader' --source {source} --lines 3
k1: option criterion 'No vendor software' --kind hard --threshold 'Readable without vendor software'
p1: option add 'Option A, plain CSV'
p2: option add 'Option B, Lattice 2'
p3: option add 'Option C, vendor format'
option compare @p1 --criterion @k1 --outcome meets --reason 'Plain text' --evidence @o1
option compare @p2 --criterion @k1 --outcome meets --reason 'Open spec' --evidence @o2
option compare @p3 --criterion @k1 --outcome fails --reason 'Vendor reader' --evidence @o3
"
        ),
    )
}

/// `option.unaddressed` findings of the audit: (subject, facts, related).
fn audit(cwd: &Path) -> Vec<(String, Vec<String>, Vec<String>)> {
    let (code, response) = json(cwd, &["gaps", "audit"], None);
    assert_eq!(code, 0, "{response:#}");
    assert_eq!(response["check_version"], "builtin-blindspot.v3");
    assert!(
        response["checks_run"]
            .as_array()
            .unwrap()
            .iter()
            .any(|run| run["check_id"] == "option.unaddressed")
    );
    let ids = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|reference| reference["id"].as_str().unwrap().to_owned())
            .collect()
    };
    response["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["check_id"] == "option.unaddressed")
        .map(|finding| {
            assert_eq!(finding["severity"], "material");
            let subjects = ids(&finding["subject_refs"]);
            assert_eq!(subjects.len(), 1);
            (
                subjects[0].clone(),
                finding["facts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|fact| fact["fact"].as_str().unwrap().to_owned())
                    .collect(),
                ids(&finding["related_refs"]),
            )
        })
        .collect()
}

/// The `option.unaddressed` gap IDs of `gaps list`.
fn listed(cwd: &Path) -> Vec<String> {
    let (code, page) = json(cwd, &["gaps", "list"], None);
    assert_eq!(code, 0, "{page:#}");
    page["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|gap| gap["rule_id"] == "option.unaddressed")
        .map(|gap| gap["gap_id"].as_str().unwrap().to_owned())
        .collect()
}

/// The `option.unaddressed` finishing steps of `next`: (gap ID, argv of
/// each command).
fn next_steps(cwd: &Path) -> Vec<(String, Vec<Vec<String>>)> {
    let (code, next) = json(cwd, &["next"], None);
    assert_eq!(code, 0, "{next:#}");
    next["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step["rule_id"] == "option.unaddressed")
        .map(|step| {
            (
                step["gap_id"].as_str().unwrap().to_owned(),
                step["commands"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|command| {
                        command["argv"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|word| word.as_str().unwrap().to_owned())
                            .collect()
                    })
                    .collect(),
            )
        })
        .collect()
}

/// The material of the draft's "What else we considered" section.
fn considered(cwd: &Path) -> String {
    let (code, draft, stderr) = run(cwd, &["--workspace", "casework", "report", "draft"], None);
    assert_eq!(code, 0, "{draft}\n{stderr}");
    let start = draft
        .find("## What else we considered")
        .unwrap_or_else(|| panic!("no rivals section:\n{draft}"));
    let rest = &draft[start..];
    let end = rest[2..].find("\n## ").map_or(rest.len(), |end| end + 2);
    rest[..end].to_owned()
}

#[test]
fn an_answered_choice_lists_each_option_it_never_disposed_of() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let items = choice(cwd);
    let (a, b, c, k1) = (&items["p1"], &items["p2"], &items["p3"], &items["k1"]);

    // No answer yet: comparing options is the work, not a gap.
    assert!(audit(cwd).is_empty());
    assert!(listed(cwd).is_empty());

    // The answer names B in its text, but no record selects it.
    batch(
        cwd,
        "c1: conclusion add 'Use Option B, Lattice 2' --support @o2 --scope 'The archive' \
         --significance 'Pick B' --caveat 'One note'\n",
    );
    let findings = audit(cwd);
    let subjects: Vec<&str> = findings.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(subjects, [a.as_str(), b.as_str(), c.as_str()]);
    let (_, c_facts, c_related) = &findings[2];
    assert!(
        c_facts.contains(&"failed_criteria:1".to_owned()),
        "{c_facts:?}"
    );
    assert_eq!(c_related, std::slice::from_ref(k1));
    let gap = |option: &str| format!("gap:option.unaddressed:{option}");
    for (option, facts, _) in &findings {
        assert!(
            facts.contains(&format!("frontier_gap:{}", gap(option))),
            "{facts:?}"
        );
    }

    // next and gaps list name the same gaps.
    let mut gaps = listed(cwd);
    gaps.sort();
    let steps = next_steps(cwd);
    let mut stepped: Vec<String> = steps.iter().map(|(gap, _)| gap.clone()).collect();
    stepped.sort();
    let mut expected = vec![gap(a), gap(b), gap(c)];
    expected.sort();
    assert_eq!(gaps, expected);
    assert_eq!(stepped, expected);
    let (_, c_commands) = steps.iter().find(|(id, _)| *id == gap(c)).unwrap();
    let tail = |argv: &[String]| argv[argv.len() - 8..].join(" ");
    assert_eq!(
        tail(&c_commands[0]),
        format!("dispose {c} --lifecycle ruled_out --criterion {k1} --reason TEXT")
    );
    assert!(c_commands[1].ends_with(&[
        "--lifecycle".to_owned(),
        "eligible".to_owned(),
        "--reason".to_owned(),
        "TEXT".to_owned()
    ]));

    // The draft lists each option by its label, with the commands.
    let section = considered(cwd);
    assert!(
        section.contains("Name each option by its own label"),
        "{section}"
    );
    for (option, label) in [
        (a, "Option A, plain CSV"),
        (b, "Option B, Lattice 2"),
        (c, "Option C, vendor format"),
    ] {
        assert!(
            section.contains(&format!(
                "Option `{option}` \"{label}\": no disposition recorded"
            )),
            "{section}"
        );
    }
    assert!(
        section.contains(&format!(
            "option dispose {c} --lifecycle ruled_out --criterion {k1} --reason TEXT"
        )),
        "{section}"
    );
    assert!(
        section.contains(&format!(
            "option dispose {a} --lifecycle ruled_out --criterion CRIT_ID --reason TEXT"
        )),
        "{section}"
    );

    // C ruled out on the criterion, A kept eligible, B chosen by a decision.
    batch(
        cwd,
        &format!(
            "\
option dispose {c} --lifecycle ruled_out --criterion {k1} --reason 'Needs the vendor reader'
option dispose {a} --lifecycle eligible --reason 'Meets the hard criterion but is larger'
decision propose {b} --consequence 'Archive in Lattice 2' --reopen-trigger 'B fails a read test' --alternative {a} --alternative {c}
"
        ),
    );
    assert!(audit(cwd).is_empty());
    assert!(listed(cwd).is_empty());
    assert!(next_steps(cwd).is_empty());
    let section = considered(cwd);
    assert!(
        section.contains(&format!(
            "Option `{c}` \"Option C, vendor format\": Ruled out on `{k1}`: Needs the vendor reader."
        )),
        "{section}"
    );
    assert!(
        section.contains(&format!(
            "Option `{a}` \"Option A, plain CSV\": Open, eligible and not selected by a decision: Meets the hard criterion but is larger."
        )),
        "{section}"
    );
    // The chosen option is the answer, not a rival.
    assert!(!section.contains(&format!("Option `{b}`")), "{section}");
}
