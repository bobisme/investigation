//! bn-3srt: an answer that discounts one source for an origin limit another
//! source it rests on shares. `conclusion add`, `conclusion amend` and
//! `report check` warn; nothing is refused.

use std::{
    collections::BTreeMap,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:investigator";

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
    println!("  exit {code}\n  stdout:\n{stdout}\n  stderr:\n{stderr}");
    (code, stdout, stderr)
}

/// `args` in the case workspace, as JSON; asserts exit 0.
fn json(cwd: &Path, args: &[&str]) -> Value {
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
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

fn batch(cwd: &Path, lines: &str) -> BTreeMap<String, String> {
    let args = [
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "--format",
        "json",
        "batch",
        "-",
    ];
    let (code, stdout, stderr) = run(cwd, &args, Some(lines));
    assert_eq!(code, 0, "{lines}\n{stdout}\n{stderr}");
    let receipt: Value = serde_json::from_str(&stdout).unwrap();
    receipt["items"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(label, id)| (label.clone(), id.as_str().unwrap().to_owned()))
        .collect()
}

/// The unequal-discount warnings of a receipt.
fn unequal(receipt: &Value) -> Vec<String> {
    receipt["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|line| line.starts_with("conclusion.unequal_discount"))
        .map(str::to_owned)
        .collect()
}

/// The unequal-discount warnings of a `report check` of `file`.
fn report_unequal(cwd: &Path, file: &str) -> Vec<Value> {
    let args = [
        "--workspace",
        "casework",
        "--format",
        "json",
        "report",
        "check",
        file,
    ];
    let (_, stdout, stderr) = run(cwd, &args, None);
    let value: Value =
        serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}\n{stderr}"));
    // A Draft that leaves a step the actor can take is refused (bn-3nbw);
    // the warnings are the same either way.
    let warnings = if value["warnings"].is_array() {
        &value["warnings"]
    } else {
        &value["error"]["actual"]["warnings"]
    };
    warnings
        .as_array()
        .into_iter()
        .flatten()
        .filter(|warning| {
            warning["warning"]
                .as_str()
                .is_some_and(|text| text.contains("which has the same recorded origin"))
        })
        .cloned()
        .collect()
}

const SOURCE: &str = "\
Support log: 73 sheets lost their final row on export.
Timer disabled: the final row was still lost.
";

const UPDATE: &str = "\
Follow-up: all 73 affected sheets have 500n+1 rows.
Paging end condition fixed: 0 of 73 lost the final row.
";

/// The close3 shape: a first source and a late follow-up, both ingested
/// with no producer, no origin judgment and no claim-origin trace, and an
/// answer resting on both.
#[test]
fn an_answer_that_discounts_one_of_two_alike_sources_warns() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("source.txt"), SOURCE).unwrap();
    std::fs::write(cwd.join("update.txt"), UPDATE).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "Why do exports lose their final row?",
            "--attach",
            "./source.txt",
            "--actor",
            ACTOR,
            "--format",
            "json",
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let started: Value = serde_json::from_str(&stdout).unwrap();
    let case = started["created"][0]["id"].as_str().unwrap().to_owned();
    let first = started["items"][0]["source_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let ids = batch(
        cwd,
        &format!(
            "\
s2: source add ./update.txt
o1: observation add 'The timer did not stop the loss' --source {first} --lines 2
o2: observation add 'Fixing the paging end condition stopped the loss' --source @s2 --lines 2
h1: hypothesis add 'The paging loop ends one row early'
"
        ),
    );
    let (o1, o2) = (ids["o1"].clone(), ids["o2"].clone());
    let late = json(cwd, &["source", "list"])["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|source| source["id"].as_str().unwrap().to_owned())
        .find(|id| *id != first)
        .unwrap();

    // conclusion add: the statement discounts update.txt, which shares
    // source.txt's recorded origin.
    let added = json(
        cwd,
        &[
            "conclusion",
            "add",
            "The paging loop ends one row early; the fix result in update.txt is unverified",
            "--support",
            &o1,
            "--support",
            &o2,
            "--scope",
            "CSV exports",
        ],
    );
    let concl = added["created"][0]["id"].as_str().unwrap().to_owned();
    let found = unequal(&added);
    assert_eq!(found.len(), 1, "{added:#}");
    assert_eq!(
        found[0],
        format!(
            "conclusion.unequal_discount: the statement calls {late} [authored_data]: \"update.txt\" \"unverified\", but the answer also rests on {first} [authored_data]: \"source.txt\", which has the same recorded origin: no producer or publisher recorded, origin not judged, claim origin traced for none of its observations. Hold both to one standard: a limit both share is stated once, as a caveat (investigation conclusion amend {concl} --add-caveat TEXT --reason TEXT), and the answer follows the evidence. If the sources do differ, record how (a source.assess origin judgment, or origin.trace on its observations)."
        )
    );

    // The amend says the same for a source named by ID and backticked.
    let amend = |statement: &str| {
        json(
            cwd,
            &[
                "conclusion",
                "amend",
                &concl,
                "--statement",
                statement,
                "--reason",
                "Reworded",
            ],
        )
    };
    let amended = amend(&format!(
        "The paging loop ends one row early; `{late}` is secondhand"
    ));
    assert_eq!(unequal(&amended).len(), 1, "{amended:#}");

    // No discount word: no warning.
    let firm =
        amend("The paging loop ends one row early: fixing it stopped the loss in update.txt");
    assert!(unequal(&firm).is_empty(), "{firm:#}");
    // A limit stated for both sources alike: no warning.
    let both =
        amend("The paging loop ends one row early; source.txt and update.txt are both unverified");
    assert!(unequal(&both).is_empty(), "{both:#}");

    // A caveat that discounts only update.txt (close3: "update.txt
    // provenance and author unverified") under a firm statement warns.
    let caveat = |caveat: &str| {
        json(
            cwd,
            &[
                "conclusion",
                "amend",
                &concl,
                "--statement",
                "The paging loop ends one row early: fixing it stopped the loss",
                "--caveat",
                caveat,
                "--reason",
                "Caveat",
            ],
        )
    };
    let one = caveat("update.txt provenance and author unverified");
    let found = unequal(&one);
    assert_eq!(found.len(), 1, "{one:#}");
    assert_eq!(
        found[0],
        format!(
            "conclusion.unequal_discount: the caveat \"update.txt provenance and author unverified\" calls {late} [authored_data]: \"update.txt\" \"unverified\" and names only it, but the answer also rests on {first} [authored_data]: \"source.txt\", which has the same recorded origin: no producer or publisher recorded, origin not judged, claim origin traced for none of its observations. Hold both to one standard: name both in one caveat, as a limit they share, or record how they differ (a source.assess origin judgment, or origin.trace on its observations)."
        )
    );
    // A caveat that names both sources states the limit they share.
    let shared =
        caveat("Neither source.txt nor update.txt records its author; both are unverified");
    assert!(unequal(&shared).is_empty(), "{shared:#}");

    // report check reads the Summary the same way.
    let report_with = |summary: &str, limits: &str| {
        format!(
            "# Why exports lose their final row\n\
             \n\
             **Draft.** Case `{case}`. Answer `{concl}`.\n\
             \n\
             ## Summary\n\
             \n\
             {summary}\n\
             \n\
             ## Findings\n\
             \n\
             The timer did not stop the loss (`{o1}`). Fixing the paging end condition did (`{o2}`).\n\
             \n\
             ## Limits\n\
             \n\
             {limits}\n"
        )
    };
    let report = |summary: &str| report_with(summary, "Neither file records who wrote it.");
    std::fs::write(
        cwd.join("hedged.md"),
        report(&format!(
            "The paging loop ends one row early (`{concl}`). The only test of it is `update.txt`, which is untraced."
        )),
    )
    .unwrap();
    let found = report_unequal(cwd, "hedged.md");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0]["line"], 7);
    assert!(
        found[0]["warning"]
            .as_str()
            .unwrap()
            .starts_with(&format!(
                "the Summary calls {late} [authored_data]: \"update.txt\" \"untraced\", but the answer also rests on {first}"
            )),
        "{found:#?}"
    );
    std::fs::write(
        cwd.join("firm.md"),
        report(&format!(
            "The paging loop ends one row early (`{concl}`): fixing it stopped the loss in `update.txt`."
        )),
    )
    .unwrap();
    assert!(report_unequal(cwd, "firm.md").is_empty());
    // The Limits section, one caveat per item: an item that names only
    // update.txt warns at its line; one that names both does not.
    let firm_summary = format!(
        "The paging loop ends one row early (`{concl}`): fixing it stopped the loss in `update.txt`."
    );
    std::fs::write(
        cwd.join("limits.md"),
        report_with(
            &firm_summary,
            "- The fix result rests on `update.txt`, which is untraced.\n- XLSX was not checked.",
        ),
    )
    .unwrap();
    let found = report_unequal(cwd, "limits.md");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0]["line"], 15);
    assert!(
        found[0]["warning"].as_str().unwrap().starts_with(&format!(
            "the Limits item calls {late} [authored_data]: \"update.txt\" \"untraced\" and names only it"
        )),
        "{found:#?}"
    );
    std::fs::write(
        cwd.join("shared.md"),
        report_with(
            &firm_summary,
            "- Neither `source.txt` nor `update.txt` records its author; both are untraced.",
        ),
    )
    .unwrap();
    assert!(report_unequal(cwd, "shared.md").is_empty());

    // Once source.txt's origin is judged, update.txt's recorded origin is
    // weaker than it: discounting update.txt is no longer unequal.
    let envelope = json!({
        "schema_version":"inv.command.v1","command_id":"judge-first-origin",
        "case_id":case,"actor":ACTOR,"preconditions":[],
        "operations":[{"op":"source.assess","payload":{
            "source_ref":{"id":first,"revision":1},
            "origin":{"judgment":"primary","rationale":"The support team wrote the log."}}}]
    });
    let args = ["--workspace", "casework", "record", "--input", "-"];
    let (code, stdout, stderr) = run(cwd, &args, Some(&envelope.to_string()));
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let weaker =
        amend("The paging loop ends one row early; the fix result in update.txt is unverified");
    assert!(unequal(&weaker).is_empty(), "{weaker:#}");
    assert!(report_unequal(cwd, "hedged.md").is_empty());
}
