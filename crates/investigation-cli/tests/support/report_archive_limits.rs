use std::{fs, time::Duration};

use serde_json::{Value, json};

use super::{ACTOR, Viewer, batch, browser, created, json_as, pool_case, run, show, submit};

const NOTICE: &str =
    "Linked measurement artifact discovery reached a limit; the list may be incomplete.";

#[test]
fn archive_limits_are_reported_across_cli_and_web_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let ids = pool_case(cwd);
    let [case, answer, o1, o2, h1, h2] =
        ["case", "c1", "o1", "o2", "h1", "h2"].map(|label| ids[label].as_str());
    let archives: Vec<_> = (0u8..64)
        .map(|index| {
            let file = format!("trace-{index:02}.bin");
            fs::write(cwd.join(&file), [0xff, index]).unwrap();
            json_as(cwd, ACTOR, &["source", "add", &file])["items"][0].clone()
        })
        .collect();
    let supported = show(cwd, o1);
    let artifact = supported["record"]["body"]["basis"]["artifact_ref"]["id"]
        .as_str()
        .unwrap();
    let artifact = show(cwd, artifact);
    let source = artifact["record"]["body"]["source"]["id"].as_str().unwrap();
    let observation = created(&json_as(
        cwd,
        ACTOR,
        &[
            "observation",
            "add",
            "The checkout was recorded.",
            "--source",
            source,
            "--lines",
            "1",
        ],
    ));
    let record = |key, operations| {
        let body = json!({
            "schema_version": "inv.command.v1", "command_id": key, "case_id": case,
            "actor": ACTOR, "preconditions": [], "operations": operations
        });
        let (code, stdout, stderr) = run(
            cwd,
            &["--workspace", "casework", "record", "--input", "-"],
            Some(&body.to_string()),
        );
        assert_eq!(code, 0, "{stdout}\n{stderr}");
    };
    let checks: Vec<_> = archives
        .chunks(32)
        .map(|group| {
            let evidence: Vec<_> = group
                .iter()
                .map(|item| json!({"id": item["artifact_id"], "revision": 1}))
                .collect();
            json!({
                "kind": "equivalent", "justification": "Read the checkout trace.",
                "evidence_refs": evidence
            })
        })
        .collect();
    record(
        "assess-checkout",
        json!([{"op": "measurement.assess", "payload": {
            "observation_ref": {"id": observation, "revision": 1},
            "validity": "valid", "verification": checks, "rationale": "Compared the raw traces.",
            "limits": []
        }}]),
    );
    let conclusions = batch(
        cwd,
        &format!(
            "archive: conclusion add 'The checkout has trace evidence' --support {observation} --scope 'The checkout' --would-change 'Another trace'\n"
        ),
    );
    let conclusion = &conclusions["archive"];
    let name = "archive-limits.md";
    fs::write(
        cwd.join(name),
        format!(
            "# What held the connection?\n\n**Draft.** Case `{case}`.\n\n\
            Answer `{answer}`: one log of one night. The job held conn-7 (`{o1}`), and the pool timed out (`{o2}`).\n\n\
            - `{h1}` is confirmed.\n- `{h2}` is ruled out.\n\n\
            Answer `{conclusion}`: the checkout is backed by the trace (`{observation}`).\n"
        ),
    )
    .unwrap();
    let (code, stdout, stderr) = submit(cwd, name, &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");

    let viewer = Viewer::start(cwd);
    let report = viewer.report_until(case, |report| report["present"] == true);
    let report_id = report["id"].as_str().unwrap();
    let report_rev = report["revision"].as_u64().unwrap();
    let get = |id, revision| {
        let (status, head, body) = viewer.fetch(&format!(
            "/case/{case}/report-evidence/{report_id}@{report_rev}/{id}@{revision}"
        ));
        assert_eq!(status, 200, "{head}");
        serde_json::from_slice::<Value>(&body).unwrap()
    };
    let export = |out: &str| {
        json_as(
            cwd,
            ACTOR,
            &[
                "export",
                "--kind",
                "web",
                "--audience",
                "internal",
                "--out",
                out,
            ],
        );
        ["index.html", "case/index.html"]
            .map(|path| fs::read_to_string(cwd.join(out).join(path)).unwrap())
    };
    let cli = |partial: bool| {
        let packet = json_as(cwd, ACTOR, &["report", "evidence", conclusion]);
        assert_eq!(
            packet["omissions"]["verification_truncated"],
            json!(partial.then_some(true))
        );
        let (code, out, err) = run(
            cwd,
            &[
                "--workspace",
                "casework",
                "--format",
                "text",
                "report",
                "evidence",
                conclusion,
            ],
            None,
        );
        assert_eq!(code, 0, "{out}\n{err}");
        assert_eq!(out.contains(NOTICE), partial);
    };
    let check_visible = |out, partial: bool| {
        cli(partial);
        for (id, rev) in [(conclusion.as_str(), 1), (observation.as_str(), 2)] {
            let evidence = get(id, rev);
            assert_eq!(
                evidence["verification_truncation"],
                json!(partial.then_some(NOTICE))
            );
            let artifacts = evidence["verification_artifacts"].as_array().unwrap();
            assert_eq!(artifacts.len(), 32);
            for (shown, original) in artifacts.iter().zip(&archives) {
                assert_eq!(shown["artifact"]["id"], original["artifact_id"]);
            }
        }
        let [report, case] = export(out);
        for (page, cited) in [
            (&report, conclusion.as_str()),
            (&case, observation.as_str()),
        ] {
            let anchor = format!("<section id=\"verification-{cited}\">");
            let block = page
                .split_once(&anchor)
                .unwrap()
                .1
                .split_once("</section>")
                .unwrap()
                .0;
            assert_eq!(block.contains(NOTICE), partial);
            assert_eq!(block.matches("judged observation revision").count(), 32);
            for item in &archives[32..] {
                assert!(!block.contains(item["artifact_id"].as_str().unwrap()));
                assert!(!block.contains(item["source_id"].as_str().unwrap()));
            }
        }
        assert!(report.contains(&format!("href=\"#verification-{conclusion}\"")));
    };
    check_visible("partial", true);
    if let Some(chrome) = browser::chromium() {
        let (browser_viewer, token) = Viewer::spawn(cwd);
        let mut page = browser::Browser::launch(&chrome, &cwd.join("profile"), 1024, 600);
        page.open(&format!(
            "http://127.0.0.1:{}/?token={token}",
            browser_viewer.port
        ));
        let button = format!(
            "[...document.querySelectorAll('button.report-cite')].find(\
             b => b.querySelector('code').textContent === '{conclusion}')"
        );
        let timeout = Duration::from_secs(20);
        assert!(page.wait(&button, timeout));
        page.eval(&format!("({button}).click()"));
        assert!(page.wait(
            &format!(
                "document.querySelector('.report-passage:not([hidden])')?.textContent.includes({})",
                json!(NOTICE)
            ),
            timeout
        ));
    }

    // The second group alone is enough to trigger the cap. With it withheld,
    // the same pinned report has exactly 32 disclosable archives.
    let restrictions: Vec<_> = archives[32..]
        .iter()
        .map(|item| {
            json!({"op": "classification.raise", "payload": {
                "subject_ref": {"id": item["source_id"], "revision": 1},
                "level": "restricted", "reason": "Private archive."
            }})
        })
        .collect();
    record("restrict-archives", json!(restrictions));
    check_visible("exact", false);
}
