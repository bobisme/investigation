//! `explain` text draws the walk as a tree (bn-2n7y): each record once, under
//! the record that references it, an Artifact named by its Source, and the
//! records cut for the budget named with the command that expands one.
//!
//! The fixture has the dogfood's shape: three Sources, two Observations that
//! quote one shared Artifact, two assessments of one hypothesis and a review
//! whose read set spans the whole chain. Regenerate the golden with
//! `INVESTIGATION_WRITE_EXPLAIN_GOLDEN=1 cargo test -p investigation-cli --test explain_tree`.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:tree-test";
const REVIEWER: &str = "agent:tree-reviewer";
const GOLDEN: &str = "fixtures/development/explain-tree.txt";

fn cli(cwd: &Path, args: &[&str], stdin: Option<&[u8]>) -> String {
    let mut process = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()
        .unwrap();
    if let Some(stdin) = stdin {
        process.stdin.take().unwrap().write_all(stdin).unwrap();
    }
    let output = process.wait_with_output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "{args:?}\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
}

fn json_of(cwd: &Path, args: &[&str]) -> Value {
    let mut argv = args.to_vec();
    argv.push("--json");
    let out = cli(cwd, &argv, None);
    serde_json::from_str(&out).expect(&out)
}

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    conclusion: String,
}

impl Fixture {
    fn workspace(&self) -> PathBuf {
        self.root.join("casework")
    }

    fn args<'a>(&'a self, tail: &[&'a str]) -> Vec<&'a str> {
        let mut args = vec!["--workspace", "casework", "--actor", ACTOR];
        args.extend(tail);
        args
    }

    fn text(&self, tail: &[&str]) -> String {
        let mut args = self.args(&["explain", &self.conclusion]);
        args.extend(tail);
        cli(&self.root, &args, None)
    }

    fn json(&self, tail: &[&str]) -> Value {
        let mut args = self.args(&["explain", &self.conclusion]);
        args.extend(tail);
        json_of(&self.root, &args)
    }

    fn body(&self, id: &str) -> Value {
        json_of(&self.root, &self.args(&["show", id, "--depth", "full"]))["record"]["body"].clone()
    }
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    fs::write(
        root.join("overlap.txt"),
        "alpha line one\nalpha line two\nalpha line three\n",
    )
    .unwrap();
    fs::write(root.join("plan-diff.txt"), "plan a\nplan b\nplan c\n").unwrap();
    fs::write(root.join("spread.txt"), "spread 1\nspread 2\n").unwrap();
    cli(
        &root,
        &[
            "init",
            "casework",
            "--no-vault",
            "--import-root",
            ".",
            "--actor",
            ACTOR,
            "--json",
        ],
        None,
    );
    let mut work = Fixture {
        _dir: dir,
        root,
        conclusion: String::new(),
    };
    let root = work.root.clone();
    cli(
        &root,
        &work.args(&[
            "start",
            "Why did the overlap grow?",
            "--attach",
            "overlap.txt",
            "--command-id",
            "start",
            "--json",
        ]),
        None,
    );
    for (file, key) in [("plan-diff.txt", "add-plan"), ("spread.txt", "add-spread")] {
        cli(
            &root,
            &work.args(&["source", "add", file, "--command-id", key, "--json"]),
            None,
        );
    }
    let sources = json_of(&root, &work.args(&["source", "list"]));
    let source = |name: &str| {
        sources["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|source| source["title"].as_str().unwrap().ends_with(name))
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (overlap, plan, spread) = (
        source("overlap.txt"),
        source("plan-diff.txt"),
        source("spread.txt"),
    );
    let batch = format!(
        "o1: observation add 'Overlap starts at line one' --source {overlap} --lines 1 --validity valid
o2: observation add 'Overlap continues at line three' --source {overlap} --lines 3 --validity valid
o3: observation add 'The plan changed b' --source {plan} --lines 2 --validity valid
o4: observation add 'The spread is two' --source {spread} --lines 2 --validity valid
h1: hypothesis add 'The plan change grew the overlap' --falsifier 'No plan change'
a1: assessment add @h1 --relation supports --evidence @o1 --evidence @o3 --reason 'Plan b precedes the overlap'
a2: assessment add @h1 --relation supports --evidence @o2 --evidence @o4 --reason 'The spread agrees'
c1: conclusion add 'The plan change grew the overlap' --support @a1 --support @a2 --support @o1 --scope 'This run' --significance 'Revert plan b'
"
    );
    fs::write(root.join("writes.txt"), batch).unwrap();
    let receipt = json_of(
        &root,
        &work.args(&["batch", "writes.txt", "--atomic", "--command-id", "writes"]),
    );
    work.conclusion = receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|change| change["id"].as_str().filter(|id| id.starts_with("concl-")))
        .unwrap_or_else(|| panic!("{receipt:#}"))
        .to_owned();
    // A review whose read set is the conclusion's whole review basis.
    let shown = json_of(
        &root,
        &work.args(&["show", &work.conclusion, "--depth", "full"]),
    );
    let basis = &shown["review_basis"];
    assert!(
        basis["read_set"].as_array().unwrap().len() >= 8,
        "{basis:#}"
    );
    let review = json!({
        "schema_version":"inv.command.v1","command_id":"review","case_id":shown["record"]["header"]["case_id"],
        "actor":REVIEWER,"preconditions":[],
        "operations":[{"op":"review.submit","payload":{
            "kind":"validation","subject_ref":basis["subject_ref"],"basis_digest":basis["basis_digest"],
            "read_set":basis["read_set"],"method":"Read the recorded basis.","materials_examined":[],
            "shared_dependencies":[],"objection_refs":[],"verdict":"supports","caveats":["One reading."],
            "context_isolation":"fresh_context_unblinded","context":{
                "saw_original_conclusion":{"state":"known","value":true},
                "gathered_new_evidence":{"state":"known","value":false},
                "method_or_source_changes":[],"activity":"Read the recorded basis.",
                "dependencies":"shared","dependence_basis":"Same recorded data."}}}]
    });
    cli(
        &root,
        &[
            "--workspace",
            "casework",
            "--actor",
            REVIEWER,
            "record",
            "--input",
            "-",
            "--json",
        ],
        Some(&serde_json::to_vec(&review).unwrap()),
    );
    work
}

/// One edge the text prints: the record above, the record below, the field
/// and direction of `via`, and whether it is a `see` line.
#[derive(Debug)]
struct Edge {
    parent: String,
    child: String,
    field: String,
    direction: String,
    see: bool,
    /// The text line the edge is printed on.
    line: usize,
}

const KINDS: &[&str] = &[
    "case", "q", "src", "art", "obs", "hyp", "asm", "opt", "crit", "cmp", "assess", "concl", "dec",
    "rev", "obj", "ann", "retro", "inq", "run", "rpt", "tx",
];

/// A record ID token: a record kind, a dash, and lowercase alphanumerics.
fn is_id(token: &str) -> bool {
    token.split_once('-').is_some_and(|(kind, rest)| {
        KINDS.contains(&kind)
            && !rest.is_empty()
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}

/// The drawn records (subject first) and every edge of the tree part of the
/// text: the lines before the first unindented line after the subject.
fn parse(text: &str) -> (Vec<String>, Vec<Edge>) {
    let mut drawn = Vec::new();
    let mut edges = Vec::new();
    // The last record drawn at each indent level.
    let mut stack: Vec<String> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let level = (line.len() - trimmed.len()) / 2;
        if number > 0 && level == 0 {
            break;
        }
        let mut tokens = trimmed.split_whitespace();
        let first = tokens.next().unwrap_or("");
        let (see, id) = if first == "see" {
            (true, tokens.next().unwrap_or("").to_owned())
        } else if is_id(first)
            && tokens
                .next()
                .is_some_and(|revision| revision.starts_with('r'))
        {
            (false, first.to_owned())
        } else {
            continue;
        };
        if !see {
            stack.truncate(level);
            stack.push(id.clone());
            drawn.push(id.clone());
        }
        if level == 0 {
            continue;
        }
        let via = trimmed
            .split_once(" via ")
            .unwrap_or_else(|| panic!("no via: {line}"))
            .1;
        for (field, direction) in via_fields(via, see) {
            edges.push(Edge {
                parent: stack[level - 1].clone(),
                child: id.clone(),
                field,
                direction,
                see,
                line: number,
            });
        }
    }
    (drawn, edges)
}

/// The fields and directions after `via`. A drawn record has one,
/// `FIELD (DIRECTION)`; a see line joins every field of one parent to its
/// target, each run of one direction closed by it (bn-2gf6):
/// `a, b (cites), c (cited_by): drawn under P`.
fn via_fields(via: &str, see: bool) -> Vec<(String, String)> {
    let via = if see {
        via.rsplit_once(": drawn ")
            .unwrap_or_else(|| panic!("no drawn: {via}"))
            .0
    } else {
        let close = via
            .find(')')
            .unwrap_or_else(|| panic!("no direction: {via}"));
        &via[..=close]
    };
    let mut out = Vec::new();
    let mut run = Vec::new();
    for item in via.split(", ") {
        match item.split_once(" (") {
            Some((field, rest)) => {
                let direction = rest.strip_suffix(')').unwrap_or_else(|| panic!("{via}"));
                run.push(field);
                out.extend(
                    run.drain(..)
                        .map(|field| (field.to_owned(), direction.to_owned())),
                );
            }
            None => run.push(item),
        }
    }
    assert!(run.is_empty(), "a field without a direction: {via}");
    out
}

/// Every record ID found at a dotted body path, through arrays and objects.
fn ids_at(body: &Value, path: &str) -> BTreeSet<String> {
    fn collect(value: &Value, out: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                if let Some(id) = map.get("id").and_then(Value::as_str) {
                    out.insert(id.to_owned());
                }
                for value in map.values() {
                    collect(value, out);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| collect(item, out)),
            _ => {}
        }
    }
    let mut level = vec![body];
    for key in path.split('.') {
        level = level
            .into_iter()
            .flat_map(|value| match value {
                Value::Array(items) => items.iter().map(|item| &item[key]).collect(),
                other => vec![&other[key]],
            })
            .collect();
    }
    let mut out = BTreeSet::new();
    level.into_iter().for_each(|value| collect(value, &mut out));
    out
}

/// Every printed parent -> child edge is a reference in the records: the
/// citing record's body names the cited record at that field, or for a
/// `cited_by` edge the child names the parent as its subject.
fn assert_edges_are_references(work: &Fixture, edges: &[Edge]) {
    let mut bodies: BTreeMap<String, Value> = BTreeMap::new();
    let mut body = |id: &str| {
        bodies
            .entry(id.to_owned())
            .or_insert_with(|| work.body(id))
            .clone()
    };
    for edge in edges {
        let (citer, cited, field) = match edge.direction.as_str() {
            "cites" => (&edge.parent, &edge.child, edge.field.as_str()),
            "cited_by" => {
                assert!(
                    ["assessed_by", "objected_by", "reviewed_by"].contains(&edge.field.as_str()),
                    "{edge:?}"
                );
                (&edge.child, &edge.parent, "subject_ref")
            }
            other => panic!("unknown direction {other}: {edge:?}"),
        };
        assert!(
            ids_at(&body(citer), field).contains(cited),
            "printed edge is not a recorded reference: {edge:?}"
        );
    }
}

/// IDs in order of first appearance become KIND-N; paths and digests are
/// masked, so the golden does not depend on generated IDs.
fn normalized(text: &str, workspace: &Path) -> String {
    let text = text.replace(workspace.to_str().unwrap(), "<WORKSPACE>");
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = String::new();
    let mut token = String::new();
    let flush = |token: &mut String,
                 out: &mut String,
                 names: &mut BTreeMap<String, String>,
                 counts: &mut BTreeMap<String, usize>| {
        if token.starts_with("sha256:") {
            out.push_str("sha256:<HASH>");
        } else if is_id(token) && !token.starts_with("sha256") {
            let kind = token.split_once('-').unwrap().0.to_owned();
            let name = names.entry(token.clone()).or_insert_with(|| {
                let count = counts.entry(kind.clone()).or_default();
                *count += 1;
                format!("{kind}-{count}")
            });
            out.push_str(name);
        } else {
            out.push_str(token);
        }
        token.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == ':' {
            token.push(c);
        } else {
            flush(&mut token, &mut out, &mut names, &mut counts);
            out.push(c);
        }
    }
    flush(&mut token, &mut out, &mut names, &mut counts);
    out
}

#[test]
fn the_tree_draws_each_record_once_under_a_record_that_references_it() {
    let work = fixture();
    let view = work.json(&["--max-bytes", "1000000"]);
    let text = work.text(&["--max-bytes", "1000000"]);
    let (drawn, edges) = parse(&text);

    // Every walked record is drawn, once.
    let walked: Vec<&str> = std::iter::once(&view["subject"])
        .chain(view["nodes"].as_array().unwrap())
        .map(|node| node["id"].as_str().unwrap())
        .collect();
    let unique: BTreeSet<&String> = drawn.iter().collect();
    assert_eq!(
        unique.len(),
        drawn.len(),
        "a record is drawn twice:\n{text}"
    );
    assert_eq!(
        unique,
        walked
            .iter()
            .map(|id| (*id).to_owned())
            .collect::<Vec<_>>()
            .iter()
            .collect(),
        "{text}"
    );
    assert!(view["omitted_items"]["nodes"] == 0, "{view:#}");

    // Each tree edge is the child's own via, so the child sits under the
    // record the walk reached it from.
    for edge in edges.iter().filter(|edge| !edge.see) {
        let node = view["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == edge.child.as_str())
            .unwrap();
        assert_eq!(node["via"]["from"], edge.parent.as_str(), "{text}");
        assert_eq!(node["via"]["field"], edge.field.as_str(), "{text}");
    }
    // The shared Artifact is drawn once and referenced again by a see line.
    assert!(
        edges
            .iter()
            .any(|edge| edge.see && edge.child.starts_with("art-")),
        "{text}"
    );
    assert_edges_are_references(&work, &edges);

    // Each source sits under an Artifact that belongs to it, and every
    // Artifact is named by its Source, not its media type.
    for edge in edges.iter().filter(|edge| edge.child.starts_with("src-")) {
        assert!(edge.parent.starts_with("art-"), "{edge:?}\n{text}");
    }
    assert!(!text.contains("text/plain"), "{text}");
    for name in ["overlap.txt", "plan-diff.txt", "spread.txt"] {
        assert!(
            text.lines()
                .any(|line| line.trim_start().starts_with("art-") && line.contains(name)),
            "no Artifact named {name}:\n{text}"
        );
    }

    let rendered = normalized(&text, &work.workspace()) + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .join(GOLDEN);
    if std::env::var_os("INVESTIGATION_WRITE_EXPLAIN_GOLDEN").is_some() {
        fs::write(&path, &rendered).unwrap();
    }
    let golden = fs::read_to_string(&path).unwrap();
    assert!(
        rendered == golden,
        "explain text changed; regenerate with INVESTIGATION_WRITE_EXPLAIN_GOLDEN=1\n{rendered}"
    );
}

#[test]
fn every_printed_edge_is_a_reference_at_every_bound() {
    let work = fixture();
    // Shapes of the same walk: shallow, few nodes, and byte cuts.
    for tail in [
        &["--depth", "1"][..],
        &["--depth", "2"],
        &["--depth", "3", "--max-nodes", "6"],
        &["--max-nodes", "9"],
        &["--max-bytes", "1000000"],
    ] {
        let text = work.text(tail);
        let (drawn, edges) = parse(&text);
        let unique: BTreeSet<&String> = drawn.iter().collect();
        assert_eq!(unique.len(), drawn.len(), "{tail:?}: drawn twice\n{text}");
        assert_edges_are_references(&work, &edges);
        // One see line per parent and target, its fields joined (bn-2gf6).
        let mut see_lines: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        for edge in edges.iter().filter(|edge| edge.see) {
            let line = *see_lines
                .entry((&edge.parent, &edge.child))
                .or_insert(edge.line);
            assert_eq!(line, edge.line, "{tail:?}: two see lines {edge:?}\n{text}");
        }
    }
}

#[test]
fn nodes_cut_for_the_budget_are_named_with_the_command_that_expands_one() {
    let work = fixture();
    let full = work.json(&["--max-bytes", "1000000"]);
    let total = full["nodes"].as_array().unwrap().len();
    // The largest budget that cuts some nodes but not all of them.
    let (budget, view) = (4_000..60_000)
        .rev()
        .step_by(1_000)
        .map(|bytes| (bytes, work.json(&["--max-bytes", &bytes.to_string()])))
        .find(|(_, view)| {
            let cut = view["omitted_items"]["nodes"].as_u64().unwrap_or(0) as usize;
            cut > 0 && cut < total
        })
        .expect("some budget cuts part of the walk");
    let budget = budget.to_string();
    let text = work.text(&["--max-bytes", &budget]);
    let kept: BTreeSet<&str> = view["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node["id"].as_str().unwrap())
        .collect();
    let cut: Vec<&Value> = full["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|node| !kept.contains(node["id"].as_str().unwrap()))
        .collect();
    let tail = text
        .split_once("Omitted for budget: ")
        .unwrap_or_else(|| panic!("{text}"))
        .1;
    assert!(
        tail.starts_with(&format!("{} node(s), not drawn:", cut.len())),
        "{text}"
    );
    for node in &cut {
        let line = format!(
            "  {} via {} ({}) from {}",
            node["id"].as_str().unwrap(),
            node["via"]["field"].as_str().unwrap(),
            node["via"]["direction"].as_str().unwrap(),
            node["via"]["from"].as_str().unwrap()
        );
        assert!(tail.lines().any(|tail| tail == line), "{line}\n{text}");
    }
    let (drawn, edges) = parse(&text);
    assert_edges_are_references(&work, &edges);
    for node in &cut {
        assert!(
            !drawn.iter().any(|id| id == node["id"].as_str().unwrap()),
            "{text}"
        );
    }
    let read_all = text
        .lines()
        .find_map(|line| line.strip_prefix("Read all: "))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(!read_all.contains("--format json"), "{read_all}");
    // The expand command runs as printed, from one cut node.
    let expand = text
        .lines()
        .find_map(|line| line.strip_prefix("Expand one: "))
        .unwrap_or_else(|| panic!("{text}"));
    let one = cut[0]["id"].as_str().unwrap();
    let argv: Vec<String> = expand
        .replace("<ID>", one)
        .split_whitespace()
        .skip(1)
        .map(str::to_owned)
        .collect();
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let expanded = cli(&work.root, &args, None);
    assert!(expanded.starts_with(&format!("{one} r")), "{expanded}");
}
