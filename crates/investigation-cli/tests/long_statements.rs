//! bn-h778: text output never cuts a statement mid-word.
//!
//! The notes-drop dogfood (item 12) printed a conclusion's statement as
//! "... the size of the drop is w", joined statement and scope with no
//! separator, and escaped parentheses as `\(`. Here the pool case of bn-3n92
//! carries a conclusion whose statement is about 400 characters, with
//! parentheses, and each surface is checked:
//!
//! - the exported case-report and `show --depth full` print it whole;
//! - `brief`, `show` and `explain` cut its title between two words, end it
//!   with an ellipsis, and print one line naming the cheapest read that
//!   shows it whole: the default `show`, whose summary carries the statement
//!   (bn-30cw); `show` itself prints no such line about its own record;
//! - the summary separates the statement from the scope ("Holds for:").
//!
//! Each step logs its command, exit code and output; `cargo test --
//! --nocapture` shows them.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
";

/// 399 characters, with parentheses, a semicolon and colons.
const STATEMENT: &str = "The callback wait held the only pool connection (conn-7) for the whole \
thirty-second window between checkout at 12:00:01 and the timeout at 12:00:31, so job 41 starved \
every other caller; the leak hypothesis fails because conn-7 came back the moment the callback \
arrived at 12:00:45, and nothing else in this log checks out or keeps a connection, which bounds \
the size of the drop to one job waiting";

fn run(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String) {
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
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    (code, stdout)
}

fn text(cwd: &Path, args: &[&str]) -> String {
    let args = [&["--workspace", "casework", "--actor", ACTOR], args].concat();
    run(cwd, &args, None).1
}

fn json_of(cwd: &Path, args: &[&str]) -> Value {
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
    let out = run(cwd, &args, None).1;
    serde_json::from_str(&out).unwrap_or_else(|error| panic!("{error}: {out}"))
}

/// The pool case of bn-3n92 up to its conclusion, whose statement is
/// [`STATEMENT`]. Returns the conclusion's ID.
fn pool_case(cwd: &Path) -> String {
    pool_case_titled(cwd, "What held the connection?")
}

/// [`pool_case`] started with `title`.
fn pool_case_titled(cwd: &Path, title: &str) -> String {
    std::fs::write(cwd.join("pool.log"), POOL_LOG).unwrap();
    run(
        cwd,
        &["start", title, "--attach", "./pool.log", "--actor", ACTOR],
        None,
    );
    let sources = json_of(cwd, &["source", "list"]);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    let lines = format!(
        "\
o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source {source} --lines 1-2
o2: observation add 'The pool then ran out of connections' --source {source} --lines 3
o3: observation add 'Job 41 released conn-7 only when the callback arrived' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' --falsifier 'A free connection during the wait'
h2: hypothesis add 'A leak elsewhere exhausted the pool' --rival @h1
assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 \\
    --reason 'The timeout falls inside the held checkout' \\
    --rival-expectation @h2:less_expected:'A leak would not release conn-7'
assessment add @h2 --relation contradicts --evidence @o3 \\
    --reason 'conn-7 came back when the callback arrived' \\
    --rival-expectation @h1:more_expected:'The callback released it'
c1: conclusion add '{STATEMENT}' \\
    --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log'
"
    );
    run(
        cwd,
        &["--workspace", "casework", "--actor", ACTOR, "batch", "-"],
        Some(&lines),
    );
    let conclusions = json_of(cwd, &["conclusion", "list"]);
    conclusions["records"][0]["id"].as_str().unwrap().to_owned()
}

/// The quoted title of `id` on its line of `output`, without the quotes: the
/// line that starts with the ID, or the title line right after `show`'s state
/// line for it (bn-2c08).
fn quoted_title<'a>(output: &'a str, id: &str) -> &'a str {
    let lines: Vec<&str> = output.lines().collect();
    let line = lines
        .iter()
        .enumerate()
        .find_map(|(index, line)| {
            let line = *line;
            let own =
                line.trim_start().starts_with(id) && line.contains("title [authored_data]: \"");
            let after_state = line.starts_with("title [authored_data]: \"")
                && index > 0
                && lines[index - 1].starts_with(id);
            (own || after_state).then_some(line)
        })
        .unwrap_or_else(|| panic!("no title line for {id}:\n{output}"));
    let start = line.find("title [authored_data]: \"").unwrap() + "title [authored_data]: \"".len();
    let rest = &line[start..];
    &rest[..rest.find('"').unwrap()]
}

/// A bounded title: shorter than the statement, ends with the ellipsis, and
/// what it keeps is a prefix of the statement that ends a word.
fn assert_cut_at_a_word(title: &str) {
    let kept = title
        .strip_suffix('\u{2026}')
        .unwrap_or_else(|| panic!("no ellipsis: {title:?}"));
    assert!(STATEMENT.starts_with(kept), "{title:?}");
    assert!(kept.len() > 40, "{title:?}");
    assert_eq!(
        STATEMENT[kept.len()..].chars().next(),
        Some(' '),
        "the cut ends a word: {title:?}"
    );
}

#[test]
fn a_long_statement_is_whole_where_it_is_the_claim_and_cut_between_words_elsewhere() {
    assert!((390..=410).contains(&STATEMENT.chars().count()));
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = pool_case(cwd);
    let read_whole = format!("show {conclusion} prints the whole text.");

    // The report prints the statement whole, with bare parentheses.
    text(
        cwd,
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--out",
            "report",
        ],
    );
    let report = std::fs::read_to_string(cwd.join("report/case-report.md")).unwrap();
    assert!(report.contains(&format!("\n**{STATEMENT}.** ")), "{report}");
    assert!(!report.contains("\\("), "no escaped parenthesis: {report}");
    // Every cut title ends a word; "… and N more" counts a list.
    for line in report
        .lines()
        .filter(|line| line.contains('\u{2026}') && !line.contains("\u{2026} and "))
    {
        if let Some(at) = line.find('\u{2026}') {
            let before = line[..at].chars().last();
            assert!(
                before.is_some_and(|c| !c.is_whitespace()),
                "the marker follows a word: {line}"
            );
        }
    }

    // `show --depth full` prints the statement whole and needs no cut line.
    let full = text(cwd, &["show", &conclusion, "--depth", "full"]);
    assert!(
        full.contains(&format!("body.statement [authored_data]: \"{STATEMENT}\"")),
        "{full}"
    );
    assert!(!full.contains("Cut: "), "{full}");

    // `show` cuts the title at a word; its summary prints the statement
    // whole, so it needs no cut line (bn-30cw), and separates the statement
    // from the scope. At title depth the line points at the default `show`.
    let shown = text(cwd, &["show", &conclusion]);
    assert_cut_at_a_word(quoted_title(&shown, &conclusion));
    assert!(!shown.contains("Cut: "), "{shown}");
    let titled = text(cwd, &["show", &conclusion, "--depth", "title"]);
    assert!(titled.contains(&read_whole), "{titled}");
    assert!(
        shown.contains(&format!("{STATEMENT}. Holds for: This log\"")),
        "{shown}"
    );

    // `brief` and `explain` do the same with their bounded titles.
    let brief = text(cwd, &["brief"]);
    assert_cut_at_a_word(quoted_title(&brief, &conclusion));
    assert!(brief.contains(&read_whole), "{brief}");
    let explained = text(cwd, &["explain", &conclusion]);
    assert_cut_at_a_word(quoted_title(&explained, &conclusion));
    assert!(explained.contains(&read_whole), "{explained}");

    // The JSON title is the same bounded text; the body keeps the statement.
    let view = json_of(cwd, &["show", &conclusion, "--depth", "full"]);
    let title = view["title"].as_str().unwrap();
    assert!(title.chars().count() <= 160, "{title}");
    assert_cut_at_a_word(title);
    assert_eq!(view["record"]["body"]["statement"], STATEMENT);
}

/// bn-30cw: each cut ID is pointed at the cheapest read that prints its whole
/// text. `start` makes the case's title its objective too, so its summary
/// carries it, as the conclusion's summary carries its statement; a case made
/// with another objective prints its title whole only at `--depth full`.
#[test]
fn a_cut_line_points_each_record_at_the_cheapest_whole_read() {
    // Over the 160 characters a title keeps, within the 256 a case title
    // may have.
    let case_title = format!("{} (the pool case)", &STATEMENT[..200]);
    assert!((161..=256).contains(&case_title.chars().count()));
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = pool_case_titled(cwd, &case_title);
    let pool = json_of(cwd, &["brief"])["case"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let cut_line = |output: &str| {
        output
            .lines()
            .find(|line| line.starts_with("Cut: "))
            .unwrap_or_else(|| panic!("no cut line:\n{output}"))
            .to_owned()
    };
    let brief = cut_line(&text(cwd, &["brief"]));
    assert!(brief.starts_with("Cut: 3 titles"), "{brief}");
    assert!(
        brief.contains(&pool) && brief.contains(&conclusion),
        "{brief}"
    );
    assert!(brief.ends_with(" show ID prints each whole."), "{brief}");
    let shown = text(cwd, &["show", &pool]);
    assert!(!shown.contains("Cut: "), "{shown}");
    assert!(shown.contains(&case_title), "{shown}");

    // Another case whose objective is not its title.
    let made = json_of(
        cwd,
        &[
            "case",
            "new",
            &case_title,
            "--objective",
            "Find what held the connection",
        ],
    );
    let case = made["created"][0]["id"].as_str().unwrap().to_owned();
    let whole = format!("show {case} --depth full prints the whole text.");
    let shown = text(cwd, &["--case", &case, "show", &case]);
    assert!(!shown.contains(&case_title), "{shown}");
    assert!(cut_line(&shown).ends_with(&whole), "{shown}");
    let titled = text(cwd, &["--case", &case, "show", &case, "--depth", "title"]);
    assert!(cut_line(&titled).ends_with(&whole), "{titled}");
    let brief = text(cwd, &["--case", &case, "brief"]);
    assert!(cut_line(&brief).ends_with(&whole), "{brief}");
    let full = text(cwd, &["--case", &case, "show", &case, "--depth", "full"]);
    assert!(full.contains(&case_title), "{full}");
    assert!(!full.contains("Cut: "), "{full}");
}
