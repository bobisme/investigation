//! bn-qjv7: a conclusion that says nothing was found shows its work. The
//! write warning, `report draft` and `report check` ask for the same four
//! parts: what a hit would have looked like, the attempts, a control (or why
//! none was possible) and what was not covered. One test goes from recording
//! to a passing report; the others leave out or break one part.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const LOG: &str = "\
dana opens the job of another firm: 403
dana opens the report of another firm: 403
dana opens the customer of another firm: 200
the probe stopped before the customer page: no status
";

const RECORDS: &str = "\
s1: source add log.txt
o1: observation add 'The job of another firm was refused' --source @s1 --lines 1
o2: observation add 'The report of another firm was refused' --source @s1 --lines 2
o3: observation add 'The customer of another firm came back' --source @s1 --lines 3
o4: observation add 'The customer probe stopped early' --source @s1 --lines 4 --validity invalid
q1: question add 'Can a user open what another firm owns?'
";
const SIGNAL: &str = "A 200 answer that holds a record of the other firm";
const LIMIT: &str = "Invoices, exports and any user but dana";
const REASON: &str = "The copy holds no page with a known fault";
const CLAIM: &str = "No fault was found in jobs and reports";

fn run(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .args(["--actor", "agent:investigator"])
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
    let mut text = String::from_utf8(output.stdout).unwrap();
    if !output.status.success() {
        text.push_str(&String::from_utf8(output.stderr).unwrap());
    }
    (output.status.code().unwrap_or(-1), text)
}

struct Case {
    temp: tempfile::TempDir,
}

impl Case {
    fn new() -> Self {
        let case = Self {
            temp: tempfile::tempdir().unwrap(),
        };
        std::fs::write(case.dir().join("log.txt"), LOG).unwrap();
        std::fs::write(case.dir().join("task.txt"), "Try the test copy.\n").unwrap();
        case.ok(&["start", "Faults", "--attach", "task.txt"], None);
        case.batch(RECORDS);
        case
    }

    fn dir(&self) -> &Path {
        self.temp.path()
    }

    fn ok(&self, args: &[&str], stdin: Option<&str>) -> String {
        let (code, text) = run(self.dir(), args, stdin);
        assert_eq!(code, 0, "{args:?}\n{text}");
        text
    }

    /// The receipt of one batch.
    fn batch(&self, lines: &str) -> Value {
        serde_json::from_str(&self.ok(&["--format", "json", "batch", "-"], Some(lines))).unwrap()
    }

    /// The assessment and conclusion an agent types, with `basis` for the
    /// control or the reason, and the claim's receipt.
    fn claim(&self, basis: &str) -> Value {
        self.batch(&format!(
            "a1: assessment add @q1 --relation supports --evidence @o1 --evidence @o2 --looked-for '{SIGNAL}' {basis} --not-covered '{LIMIT}' --reason 'Each request was refused'\n\
             c1: conclusion add '{CLAIM}' --claim-form absence --support @a1 --scope 'The test copy' --caveat 'One user' --would-change 'A job of another firm comes back'\n"
        ))
    }

    /// The refusals about the claim of a report with `body` as its finding.
    fn problems(&self, answer: &str, body: &str) -> Vec<Value> {
        let (_, text) = self.check(answer, body);
        let value: Value = serde_json::from_str(&text).unwrap();
        value["error"]["actual"]["problems"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|problem| {
                problem["problem"]
                    .as_str()
                    .unwrap()
                    .contains("nothing was found")
            })
            .cloned()
            .collect()
    }

    fn check(&self, answer: &str, body: &str) -> (i32, String) {
        std::fs::write(
            self.dir().join("report.md"),
            format!(
                "# Can a user open what another firm owns?\n\n**Draft.** Answer `{answer}`.\n\n{body}\n"
            ),
        )
        .unwrap();
        run(
            self.dir(),
            &[
                "--format",
                "json",
                "report",
                "check",
                "report.md",
                "--draft-reason",
                "answer_not_reviewed=No reviewer yet",
            ],
            None,
        )
    }
}

fn id<'a>(receipt: &'a Value, label: &str) -> &'a str {
    receipt["items"][label].as_str().unwrap()
}

fn warnings(receipt: &Value) -> String {
    receipt["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|warning| warning.contains("nothing was found") || warning.contains("absence."))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `@o1` of an earlier batch as its ID, read back from the case.
fn observation(case: &Case, text: &str) -> String {
    let list: Value =
        serde_json::from_str(&case.ok(&["--format", "json", "observation", "list"], None)).unwrap();
    fn find(value: &Value, text: &str) -> Option<String> {
        match value {
            Value::Object(map) => {
                if value.to_string().contains(text)
                    && let Some(id) = map
                        .get("id")
                        .and_then(Value::as_str)
                        .filter(|id| id.starts_with("obs-"))
                {
                    return Some(id.to_owned());
                }
                map.values().find_map(|value| find(value, text))
            }
            Value::Array(items) => items.iter().find_map(|value| find(value, text)),
            _ => None,
        }
    }
    find(&list, text).unwrap_or_else(|| panic!("{text}: {list:#}"))
}

#[test]
fn a_claim_with_a_control_goes_from_two_lines_to_a_passing_report() {
    let case = Case::new();
    let receipt = case.claim("--control @o3");
    assert_eq!(warnings(&receipt), "");
    let answer = id(&receipt, "c1");
    let attempt = observation(&case, "job of another firm was refused");
    let control = observation(&case, "customer of another firm came back");

    // The draft lays out the four parts and quotes the control.
    let draft = case.ok(&["report", "draft"], None);
    for part in [
        format!("- A hit would have looked like: \"{SIGNAL}\"."),
        format!("- What was tried: `{attempt}`"),
        format!("- Whether the test could succeed: the test did show it in `{control}`."),
        format!("- Not covered: \"{LIMIT}\"."),
        format!(
            "`log.txt` line 3 (`{control}`):\n```text\ndana opens the customer of another firm: 200\n```"
        ),
        "It cannot judge whether the testing was enough.".to_owned(),
    ] {
        assert!(draft.contains(&part), "{part}\n{draft}");
    }

    // The bare claim is refused, and each part it leaves out is named.
    let bare = format!("{CLAIM} (`{answer}`). One user was tried.");
    let refused = case.problems(answer, &bare);
    assert_eq!(refused.len(), 1, "{refused:#?}");
    let fix = refused[0]["fix"].as_str().unwrap();
    for part in [SIGNAL, LIMIT, &attempt, &control, "cannot judge"] {
        assert!(fix.contains(part), "{part}: {fix}");
    }

    let whole = format!(
        "{CLAIM} (`{answer}`). One user was tried.\n\n\
         A hit would have been a 200 answer that holds a record of the other firm. \
         The job request was refused (`{attempt}`). \
         The same request did show it on the customer page (`{control}`).\n\n\
         Invoices, exports and any user but dana were not tested."
    );
    let (code, text) = case.check(answer, &whole);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_stated_reason_passes_and_the_report_must_give_it() {
    let case = Case::new();
    let receipt = case.claim(&format!("--no-control '{REASON}'"));
    assert_eq!(warnings(&receipt), "");
    let answer = id(&receipt, "c1");
    let attempt = observation(&case, "job of another firm was refused");
    let without = format!(
        "{CLAIM} (`{answer}`). One user was tried. A hit would have been a 200 answer that holds \
         a record of the other firm. The job request was refused (`{attempt}`).\n\n\
         Invoices, exports and any user but dana were not tested."
    );
    let refused = case.problems(answer, &without);
    assert_eq!(refused.len(), 1, "{refused:#?}");
    assert!(refused[0]["fix"].as_str().unwrap().contains(REASON));
    let (code, text) = case.check(
        answer,
        &format!(
            "{without}\n\nNo control was possible: the copy holds no page with a known fault."
        ),
    );
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_claim_without_a_control_or_a_reason_is_a_usage_error() {
    let case = Case::new();
    let attempt = observation(&case, "job of another firm was refused");
    let refuse = |flags: &[&str]| {
        let mut args = vec![
            "assessment",
            "add",
            attempt.as_str(),
            "--relation",
            "supports",
            "--evidence",
            attempt.as_str(),
            "--reason",
            "Refused",
        ];
        args.extend(flags);
        let (code, text) = run(case.dir(), &args, None);
        assert_eq!(code, 2, "{text}");
        text
    };
    let text = refuse(&["--looked-for", SIGNAL, "--not-covered", LIMIT]);
    assert!(text.contains("--control OBS_ID") && text.contains("--no-control TEXT"));
    assert!(!text.contains("--not-covered TEXT"), "{text}");
    // A result is not its own control.
    let text = refuse(&[
        "--looked-for",
        SIGNAL,
        "--not-covered",
        LIMIT,
        "--control",
        &attempt,
    ]);
    assert!(
        text.contains("as an attempt (--evidence) and as the control"),
        "{text}"
    );
}

#[test]
fn an_invalid_control_reads_as_inconclusive_and_the_report_may_say_so() {
    let case = Case::new();
    let receipt = case.claim("--control @o4");
    let warned = warnings(&receipt);
    assert!(warned.contains("absence.instrument_invalid"), "{warned}");
    assert!(warned.contains("reads as inconclusive"), "{warned}");
    let answer = id(&receipt, "c1");
    let refused = case.problems(
        answer,
        &format!("{CLAIM} (`{answer}`). One user was tried."),
    );
    assert_eq!(refused.len(), 1, "{refused:#?}");
    let problem = refused[0]["problem"].as_str().unwrap();
    assert!(
        problem.contains("reads as inconclusive, not as clean"),
        "{problem}"
    );
    // The repair takes the broken basis away as it adds the new one.
    let fix = refused[0]["fix"].as_str().unwrap();
    assert!(
        fix.contains(&format!("--remove-support {}", id(&receipt, "a1"))),
        "{fix}"
    );
    let (code, text) = case.check(
        answer,
        &format!(
            "The check of jobs and reports was inconclusive (`{answer}`). One user was tried."
        ),
    );
    assert_eq!(code, 0, "{text}");
}

#[test]
fn unmarked_wording_is_warned_of_and_refused_with_the_commands_that_mark_it() {
    let case = Case::new();
    let receipt = case.batch(&format!(
        "c1: conclusion add '{CLAIM}' --support @o1 --support @o2 --scope 'The test copy' --caveat 'One user' --would-change 'One comes back'\n"
    ));
    let answer = id(&receipt, "c1");
    for text in [
        warnings(&receipt),
        case.problems(
            answer,
            &format!("{CLAIM} (`{answer}`). One user was tried."),
        )[0]["fix"]
            .as_str()
            .unwrap()
            .to_owned(),
    ] {
        for part in [
            "assessment add q-",
            "--looked-for",
            "--control",
            "--no-control",
            "--not-covered",
            &format!("conclusion amend {answer} --claim-form absence --add-support"),
            "cannot judge whether the testing was enough",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
    }
    // The commands it names do mark it.
    let marked = case.batch(&format!(
        "a1: assessment add @q1 --relation supports --evidence @o1 --looked-for '{SIGNAL}' --control @o3 --not-covered '{LIMIT}' --reason 'Refused'\n\
         conclusion amend {answer} --claim-form absence --add-support @a1 --reason 'Shows the work'\n"
    ));
    assert_eq!(warnings(&marked), "");
    // A claim marked by mistake can be unmarked, and the wording still asks.
    let args = ["conclusion", "amend", answer, "--claim-form", "none"];
    let text = case.ok(&[&args[..], &["--reason", "Wrong mark"]].concat(), None);
    assert!(text.contains("says nothing was found"), "{text}");
}

#[test]
fn an_ordinary_conclusion_with_a_no_in_it_is_left_alone() {
    let case = Case::new();
    let statement = "A user with no role in the other firm is refused, and no job is shown";
    let receipt = case.batch(&format!(
        "c1: conclusion add '{statement}' --support @o1 --scope 'The test copy' --caveat 'One user' --would-change 'One comes back'\n"
    ));
    assert_eq!(warnings(&receipt), "");
    let answer = id(&receipt, "c1");
    let body = format!("{statement} (`{answer}`). One user was tried.");
    let (code, text) = case.check(answer, &body);
    assert_eq!(code, 0, "{text}");
}

/// The warnings about a part of a statement that says a search came up empty.
fn in_part(warnings: &Value) -> Vec<String> {
    warnings
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|warning| warning.as_str().or_else(|| warning["warning"].as_str()))
        .filter(|warning| warning.contains("says in part"))
        .map(str::to_owned)
        .collect()
}

const IN_PART: &str = "Jobs of another firm are refused. No other fault was found; left unchanged";

#[test]
fn a_later_part_that_came_up_empty_warns_and_never_refuses() {
    let case = Case::new();
    let receipt = case.batch(&format!(
        "c1: conclusion add '{IN_PART}' --support @o1 --scope 'The test copy' --caveat 'One user' --would-change 'One comes back'\n"
    ));
    let answer = id(&receipt, "c1");
    let body = format!("{IN_PART} (`{answer}`). One user was tried.");
    let (code, text) = case.check(answer, &body);
    assert_eq!(code, 0, "{text}");
    let checked: Value = serde_json::from_str(&text).unwrap();
    for warnings in [&receipt["warnings"], &checked["warnings"]] {
        let warned = in_part(warnings);
        assert_eq!(warned.len(), 1, "{warnings:#}");
        for part in [
            "\"No other fault was found\"",
            "What was tried, and could it have shown the thing",
            &format!(
                "conclusion amend {answer} --add-caveat 'Tried: WHAT WAS TRIED. Not tried: WHAT WAS NOT'"
            ),
            "--claim-form absence",
        ] {
            assert!(warned[0].contains(part), "{part}\n{}", warned[0]);
        }
        assert!(warned[0].lines().count() <= 3, "{}", warned[0]);
    }

    // An amendment is warned of too, by the single command. A request for a
    // review changes nothing the author wrote.
    let amend = [
        "--format",
        "json",
        "conclusion",
        "amend",
        answer,
        "--add-caveat",
        "Invoices were not tried",
        "--reason",
        "Names the limit",
    ];
    let amended: Value = serde_json::from_str(&case.ok(&amend, None)).unwrap();
    assert_eq!(in_part(&amended["warnings"]).len(), 1, "{amended:#}");
    let requested = case.batch(&format!("conclusion request-review {answer}\n"));
    assert!(in_part(&requested["warnings"]).is_empty(), "{requested:#}");
}

#[test]
fn the_suggested_caveat_settles_the_warning_and_no_other_does() {
    for (caveat, settled) in [
        ("Tried: jobs of two firms", true),
        ("not tried: invoices", true),
        ("Invoices are out of scope", false),
        ("Tried:", false),
        ("Tried: WHAT WAS TRIED. Not tried: WHAT WAS NOT", false),
    ] {
        let case = Case::new();
        let receipt = case.batch(&format!(
            "c1: conclusion add '{IN_PART}' --support @o1 --scope 'The test copy' --caveat 'One user' --would-change 'One comes back'\n"
        ));
        let answer = id(&receipt, "c1");
        assert_eq!(in_part(&receipt["warnings"]).len(), 1, "{receipt:#}");
        let amend = |flag: &str, text: &str| -> Value {
            let args = [
                "--format",
                "json",
                "conclusion",
                "amend",
                answer,
                flag,
                text,
                "--reason",
                "Edit",
            ];
            serde_json::from_str(&case.ok(&args, None)).unwrap()
        };
        let expected = usize::from(!settled);
        // The amendment that adds it, and a later one about something else.
        for amended in [
            amend("--add-caveat", caveat),
            amend("--significance", "Jobs are safe to open"),
        ] {
            let warned = in_part(&amended["warnings"]);
            assert_eq!(warned.len(), expected, "{caveat}: {amended:#}");
        }
        let body = format!("{IN_PART} (`{answer}`). One user was tried.");
        let (code, text) = case.check(answer, &body);
        assert_eq!(code, 0, "{text}");
        let checked: Value = serde_json::from_str(&text).unwrap();
        let warned = in_part(&checked["warnings"]);
        assert_eq!(warned.len(), expected, "{caveat}: {checked:#}");
    }
}

#[test]
fn a_part_that_shows_its_work_or_is_refused_already_gets_no_second_warning() {
    let case = Case::new();
    let basis = format!(
        "a1: assessment add @q1 --relation supports --evidence @o1 --looked-for '{SIGNAL}' --control @o3 --not-covered '{LIMIT}' --reason 'Refused'\n"
    );
    let rest = "--scope 'The test copy' --caveat 'One user' --would-change 'One comes back'";
    let receipt = case.batch(&format!(
        "{basis}c1: conclusion add '{IN_PART}' --support @a1 {rest}\n\
         c2: conclusion add '{IN_PART}' --claim-form absence --support @o1 {rest}\n\
         c3: conclusion add '{CLAIM}. No other fault was found' --support @o1 {rest}\n"
    ));
    assert!(in_part(&receipt["warnings"]).is_empty(), "{receipt:#}");
    // The second is marked, and is asked for the basis it lacks instead.
    // The third leads with the claim, which the narrow match refuses, once.
    let answer = id(&receipt, "c3");
    assert_eq!(warnings(&receipt).matches(answer).count(), 2, "{receipt:#}");
    let (code, text) = case.check(
        answer,
        &format!("{CLAIM} (`{answer}`). One user was tried."),
    );
    assert_ne!(code, 0, "{text}");
    assert!(!text.contains("says in part"), "{text}");
}

#[test]
fn a_bounded_measurement_in_a_later_part_is_left_alone() {
    let case = Case::new();
    let receipt = case.batch(
        "c1: conclusion add 'Jobs are 8% faster, and no page rises by more than 0.04%' --support @o1 --scope 'The test copy' --caveat 'One user' --would-change 'One rises'\n",
    );
    assert!(in_part(&receipt["warnings"]).is_empty(), "{receipt:#}");
}
