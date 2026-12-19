//! Evidence, artifact and observation notes show inspectable provenance.
//!
//! One case holds a restricted original, a redacted derivative of it and that
//! derivative's text derivative, both cleared by reviewed downgrades, a
//! verified quotation from the text derivative, a quotation
//! from the restricted original, and a second internal acquisition with a
//! source assessment and a partial withdrawal. The records are made through
//! the store's real ingest and record operations, so the rendered bodies are
//! the ones operations write.

use std::{fs, path::Path};

use investigation_core::{
    command::RevisionRef,
    evidence::MeasurementValidity,
    identity::{Id, Kind},
    wire::Receipt,
};
use investigation_render::{
    Action, Audience, CaseRenderer, PlanBuilder, Refusal, RenderError, RenderPlan, RenderReport,
    VaultRenderer, VerifiedSnapshot, ViewPolicy,
    citation::{BytesState, EvidenceError, EvidenceResolver, Style, unique_source},
    export::{ExportSnapshot, Pin, kind, plan_export},
    layout, render, render_vault,
};
use investigation_store::{Store, Workspace, store::ingest::IngestReceipt};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};
use serde_json::{Value, json};

const ACTOR: &str = "agent:evidence-render-test";
/// Restricted bytes: they must never reach a note at the internal audience.
const SECRET: &str = "BLUEBIRD-SECRET";
const RESTRICTED_TEXT: &str = "Codename BLUEBIRD-SECRET ships first.\nThe queue limit is 25 ms.\n";
/// The quoted line of the derivative, hostile on purpose.
const QUOTE: &str = "The queue limit is 25 ms. See [[Other]] <script>x</script> #tag";
const UNQUOTED: &str = "Codename [removed] ships first.";

fn submit(store: &mut Store, key: &str, case_id: Option<Id>, op: &str, payload: Value) -> Receipt {
    let input = json!({
        "schema_version":"inv.command.v0-alpha", "command_id":key, "case_id":case_id,
        "actor":ACTOR, "preconditions":[], "operations":[{"op":op, "payload":payload}]
    });
    store
        .record(&serde_json::to_vec(&input).unwrap())
        .unwrap_or_else(|failure| panic!("{key}: {failure:?}"))
}

fn ingest(store: &mut Store, manifest: &Value) -> IngestReceipt {
    store
        .ingest(&serde_json::to_vec(manifest).unwrap(), None)
        .unwrap_or_else(|failure| panic!("{failure:?}"))
}

fn manifest(root: &Path, key: &str, case: Id, contents: &str, level: &str) -> Value {
    let path = root.join(format!("{key}.txt"));
    fs::write(&path, contents).unwrap();
    json!({
        "schema_version":"inv.ingest.v1", "command_id":key, "actor":ACTOR, "case_id":case,
        "source":{"title":key, "format":"text/plain",
            "verification_limits":["Captured from a mirror ]] | [[Other]] <b>x</b>"]},
        "paths":[path], "classification":level, "extract_text":true
    })
}

fn selector(digest: &Value, exact: &str) -> Value {
    json!({"schema_version":"inv.selector.v1", "artifact_digest":digest,
        "selector":{"type":"text_quote", "exact":exact, "prefix":null, "suffix":null}})
}

fn lines(digest: &Value, start: u64, end: u64) -> Value {
    json!({"schema_version":"inv.selector.v1", "artifact_digest":digest,
        "selector":{"type":"text_lines", "start_line":start, "end_line":end,
            "encoding":"utf-8", "parser_version":"inv.text.utf8.v1"}})
}

fn observe(
    store: &mut Store,
    key: &str,
    case: Id,
    artifact: Id,
    digest: &Value,
    (start, end): (u64, u64),
    exact: &str,
) -> Id {
    submit(
        store,
        key,
        Some(case),
        "observation.add",
        json!({
            "value":{"kind":"text", "statement":format!("Observed: {key}")},
            "basis":{"kind":"source", "artifact_ref":{"id":artifact, "revision":1},
                "selector":lines(digest, start, end), "text_quote":{"exact":exact}},
            "validity":"valid", "quality":[], "limitations":["Single capture ==hl== %%c%%"],
            "evidence_kind":"observational", "variables_changed":[]
        }),
    )
    .created[0]
        .id
}

struct Fixture {
    _directory: tempfile::TempDir,
    store: Store,
    case: Id,
    secret_source: Id,
    original: Id,
    original_digest: String,
    derivative: Id,
    text: Id,
    quoted: Id,
    secret_quote: Id,
    spec_source: Id,
    spec: Id,
}

fn fixture() -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("workspace");
    Workspace::init(&root, true).unwrap();
    let config = root.join("investigation.toml");
    let contents = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        contents.replace("import_roots = []", "import_roots = [\".\"]"),
    )
    .unwrap();
    let mut store = Store::open(Workspace::open(&root).unwrap());
    let case = submit(
        &mut store,
        "case",
        None,
        "case.create",
        json!({"title":"Which limit applies?", "mode":"record"}),
    )
    .created[0]
        .id;

    let secret = ingest(
        &mut store,
        &manifest(&root, "plan", case, RESTRICTED_TEXT, "restricted"),
    );
    let item = &secret.items[0];
    let (secret_source, original) = (item.source_id, item.artifact_id);
    let original_text = item.derivative_id.unwrap();
    let original_digest = json!(item.digest);

    let redacted = format!("{UNQUOTED}\n{QUOTE}\n");
    let mut derive = manifest(&root, "redact", case, &redacted, "internal");
    derive["derived_from"] = json!({
        "inputs":[{"artifact_ref":{"id":original, "revision":1}, "digest":original_digest}],
        "transformation":"example-org.redact", "version":"2",
        "selectors":[selector(&original_digest, SECRET)],
        "redaction_decisions":[{"scope":"Codenames", "action":"removed",
            "rationale":"Unannounced plan name [[Other]]."}],
        "review":{"method":"Read the whole output against the original.", "coverage":"whole_output"}
    });
    let derived = ingest(&mut store, &derive);
    let derivative = derived.items[0].artifact_id;
    let text = derived.items[0].derivative_id.unwrap();
    let derivative_digest = json!(derived.items[0].digest);
    submit(
        &mut store,
        "downgrade",
        Some(case),
        "classification.downgrade",
        json!({
            "subject_ref":{"id":derivative, "revision":1}, "level":"internal",
            "reason":"The codename was removed and the result reviewed.",
            "transformation":{
                "inputs":[{"input_ref":{"id":original, "revision":1}, "digest":original_digest},
                    {"input_ref":{"id":secret_source, "revision":1}, "digest":null}],
                "transformation":"example-org.redact", "version":"2",
                "redaction_decisions":[{"scope":"Codenames", "action":"removed",
                    "rationale":"Not needed to read the limit."}],
                "output_digest":derivative_digest
            },
            "review":{"method":"Read the whole output.", "coverage":"whole_output",
                "examined":[{"id":derivative, "revision":1}]}
        }),
    );
    // Its text derivative still names the restricted acquisition.
    submit(
        &mut store,
        "downgrade-text",
        Some(case),
        "classification.downgrade",
        json!({
            "subject_ref":{"id":text, "revision":1}, "level":"internal",
            "reason":"Decoded text of the reviewed redaction.",
            "transformation":{
                "inputs":[{"input_ref":{"id":derivative, "revision":1}, "digest":derivative_digest},
                    {"input_ref":{"id":secret_source, "revision":1}, "digest":null}],
                "transformation":"decode_utf8", "version":"inv.text.utf8.v1",
                "redaction_decisions":[{"scope":"Whole text", "action":"retained",
                    "rationale":"Same bytes as the reviewed redaction."}],
                "output_digest":derivative_digest
            },
            "review":{"method":"Read the whole output.", "coverage":"whole_output",
                "examined":[{"id":text, "revision":1}]}
        }),
    );
    let quoted = observe(
        &mut store,
        "quoted",
        case,
        text,
        &derivative_digest,
        (2, 2),
        QUOTE,
    );
    let secret_quote = observe(
        &mut store,
        "secret-quote",
        case,
        original_text,
        &original_digest,
        (1, 1),
        SECRET,
    );

    let spec = ingest(
        &mut store,
        &manifest(&root, "spec", case, "Limit 30 ms\n", "internal"),
    );
    let (spec_source, spec) = (spec.items[0].source_id, spec.items[0].artifact_id);
    submit(
        &mut store,
        "assess",
        Some(case),
        "source.assess",
        json!({
            "source_ref":{"id":spec_source, "revision":1},
            "authenticity":{"judgment":"authentic", "rationale":"From the publisher's archive."},
            "reliability":{"judgment":"mixed", "grounds":["track_record"],
                "rationale":"Earlier editions had errata <i>x</i>."},
            "limitations":["Only the retained edition was examined."],
            "evidence_refs":[]
        }),
    );
    submit(
        &mut store,
        "withdraw",
        Some(case),
        "artifact.withdraw",
        json!({
            "artifact_ref":{"id":spec, "revision":1}, "reason":"corrected_by_erratum",
            "scope":{"extent":"partial", "statement":"The stated limit."},
            "rationale":"An erratum replaces the limit ]] [[Other]].", "evidence_refs":[]
        }),
    );
    Fixture {
        _directory: directory,
        store,
        case,
        secret_source,
        original,
        original_digest: original_digest.as_str().unwrap().to_owned(),
        derivative,
        text,
        quoted,
        secret_quote,
        spec_source,
        spec,
    }
}

fn plan(fixture: &mut Fixture, audience: Audience) -> RenderPlan {
    let snapshot = VerifiedSnapshot::read(&mut fixture.store).unwrap();
    render(&snapshot, &ViewPolicy::for_audience(audience)).unwrap()
}

fn case_report(snapshot: &ExportSnapshot, audience: Audience) -> String {
    let plan = plan_export(kind("case-report").unwrap(), snapshot, audience).unwrap();
    String::from_utf8(
        plan.files()
            .entry("case-report.md")
            .unwrap()
            .content()
            .to_vec(),
    )
    .unwrap()
}

#[test]
fn report_evidence_is_bound_to_the_requested_revision() {
    let mut f = fixture();
    let root = f._directory.path().join("workspace");
    let file = ingest(
        &mut f.store,
        &manifest(
            &root,
            "metrics",
            f.case,
            "μs: 134\r\nμs: 127\r\n",
            "internal",
        ),
    );
    let item = &file.items[0];
    // On the original, only the corrected selector needs the text
    // derivative. The earlier Whole selector must not choose its mode.
    let artifact = item.artifact_id;
    let id = submit(
        &mut f.store,
        "baseline",
        Some(f.case),
        "observation.add",
        json!({
            "value":{"kind":"text", "statement":"Before"},
            "basis":{"kind":"source", "artifact_ref":{"id":artifact,"revision":1},
                "selector":{"schema_version":"inv.selector.v1","artifact_digest":item.digest,
                    "selector":{"type":"whole"}},"text_quote":{"exact":"μs: 134"}},
            "validity":"valid","quality":[],"limitations":["One host"],
            "evidence_kind":"observational","variables_changed":[]
        }),
    )
    .created[0]
        .id;
    let old = RevisionRef { id, revision: 1 };
    let new = RevisionRef { id, revision: 2 };
    let sequence = f.store.case(f.case).unwrap().snapshot.sequence;
    submit(
        &mut f.store,
        "correct",
        Some(f.case),
        "observation.correct",
        json!({
            "observation_ref":old, "revision_reason":"The second line measures the candidate.",
            "value":{"kind":"text","statement":"An invalid comparison"},
            "basis":{"kind":"source","artifact_ref":{"id":artifact,"revision":1},
                "selector":lines(&json!(item.digest),2,2),"text_quote":{"exact":"μs: 127"}},
            "quality":[],"limitations":["One host"],"validity":"invalid",
            "evidence_kind":"observational","variables_changed":[]
        }),
    );
    let snapshot = ExportSnapshot::read(&mut f.store, f.case, &Pin::default()).unwrap();
    let resolver = EvidenceResolver::new(&snapshot, Audience::Internal);
    let first = resolver.resolve(old).unwrap();
    let second = resolver.resolve(new).unwrap();
    assert_eq!(first.passages[0].quote.as_deref(), Some("μs: 134"));
    assert!(first.newer_revision);
    assert_eq!(second.validity, MeasurementValidity::Invalid);
    assert_eq!(second.limits, ["One host"]);
    assert_eq!(second.passages[0].quote.as_deref(), Some("μs: 127"));
    assert_eq!(
        second.read_args(0).unwrap(),
        ["source", "read", &artifact.to_string(), "--lines", "2"]
    );
    let wire = json!(second);
    assert_eq!(wire["observation"], json!(new));
    assert_eq!(wire["digest"], json!(item.digest));
    assert_eq!(wire["passages"][0]["lines"]["start"], 2);
    assert!(
        second.passages[0]
            .cite(Style::Text)
            .contains("line 2 (quote verified)")
    );
    assert_eq!(resolver.resolve(old).unwrap(), first);
    let pinned = ExportSnapshot::read(
        &mut f.store,
        f.case,
        &Pin {
            sequence: Some(sequence),
            head_hash: None,
        },
    )
    .unwrap();
    let resolver = EvidenceResolver::new(&pinned, Audience::Internal);
    assert_eq!(resolver.resolve(new), Err(EvidenceError::Unknown));
    assert_eq!(resolver.resolve(old).unwrap().passages, first.passages);

    // Today's classification applies even to the earlier pinned head.
    submit(
        &mut f.store,
        "raise",
        Some(f.case),
        "classification.raise",
        json!({
            "subject_ref":new,"level":"restricted","reason":"Confidential run"
        }),
    );
    let pinned = ExportSnapshot::read(
        &mut f.store,
        f.case,
        &Pin {
            sequence: Some(sequence),
            head_hash: None,
        },
    )
    .unwrap();
    assert_eq!(
        EvidenceResolver::new(&pinned, Audience::Internal).resolve(old),
        Err(EvidenceError::Withheld)
    );
}

#[test]
fn report_evidence_never_guesses_a_source_or_releases_unreadable_quotes() {
    let sources = [
        ("src-a", "run.txt".to_owned()),
        ("src-b", "run.txt".to_owned()),
    ];
    assert_eq!(
        unique_source(&sources, "run.txt"),
        Err(EvidenceError::Ambiguous)
    );
    assert_eq!(
        unique_source(&sources, "other"),
        Err(EvidenceError::Unknown)
    );
    let mut f = fixture();
    let secret = RevisionRef {
        id: f.secret_quote,
        revision: 1,
    };
    let snapshot = ExportSnapshot::read(&mut f.store, f.case, &Pin::default()).unwrap();
    let internal = EvidenceResolver::new(&snapshot, Audience::Internal);
    assert_eq!(internal.resolve(secret), Err(EvidenceError::Withheld));
    assert!(!case_report(&snapshot, Audience::Internal).contains(SECRET));
    let full = ExportSnapshot::read_for_audience(
        &mut f.store,
        f.case,
        &Pin::default(),
        Audience::Restricted,
    )
    .unwrap();
    let restricted = EvidenceResolver::new(&full, Audience::Restricted)
        .resolve(secret)
        .unwrap();
    assert_eq!(restricted.source.id, f.secret_source);
    assert_eq!(restricted.passages[0].quote.as_deref(), Some(SECRET));
    assert_eq!(restricted.read_args(0), None);
    let report = case_report(&full, Audience::Restricted);
    assert!(
        report.contains(SECRET) && report.contains("plan.txt` line 1"),
        "{report}"
    );
    assert!(!case_report(&full, Audience::Internal).contains(SECRET));
    let root = f._directory.path().join("workspace");
    let file = ingest(
        &mut f.store,
        &manifest(&root, "internal", f.case, "retained text\n", "internal"),
    );
    let item = &file.items[0];
    let artifact = item.derivative_id.unwrap();
    let id = observe(
        &mut f.store,
        "text",
        f.case,
        artifact,
        &json!(item.digest),
        (1, 1),
        "retained text",
    );
    let pin = RevisionRef { id, revision: 1 };
    let present = ExportSnapshot::read(&mut f.store, f.case, &Pin::default()).unwrap();
    assert!(case_report(&present, Audience::Internal).contains("retained text"));
    let digest = item.digest.to_string();
    let hex = digest.strip_prefix("sha256:").unwrap();
    let blob = f
        ._directory
        .path()
        .join("workspace/state/blobs/sha256")
        .join(&hex[..2])
        .join(hex);
    fs::rename(&blob, blob.with_extension("missing")).unwrap();
    let snapshot = ExportSnapshot::read(&mut f.store, f.case, &Pin::default()).unwrap();
    let result = EvidenceResolver::new(&snapshot, Audience::Internal)
        .resolve(pin)
        .unwrap();
    assert_eq!(
        result.passages[0].bytes_state,
        Some(BytesState::Unavailable)
    );
    assert!(result.passages[0].read_args().is_none());
    assert!(!json!(result).to_string().contains("retained text"));
    assert!(!case_report(&snapshot, Audience::Internal).contains("retained text"));
    fs::rename(blob.with_extension("missing"), &blob).unwrap();
    submit(
        &mut f.store,
        "withdraw-text",
        Some(f.case),
        "artifact.withdraw",
        json!({
            "artifact_ref":{"id":artifact, "revision":1}, "reason":"collection_error",
            "scope":{"extent":"entire"}, "rationale":"Wrong cohort.", "evidence_refs":[]
        }),
    );
    let earlier = ExportSnapshot::read(
        &mut f.store,
        f.case,
        &Pin {
            sequence: Some(snapshot.case().head().sequence),
            head_hash: None,
        },
    )
    .unwrap();
    let result = EvidenceResolver::new(&earlier, Audience::Internal)
        .resolve(pin)
        .unwrap();
    assert_eq!(result.passages[0].bytes_state, Some(BytesState::Withdrawn));
    assert!(result.passages[0].read_args().is_none());
    assert!(!json!(result).to_string().contains("retained text"));
    assert!(!case_report(&earlier, Audience::Internal).contains("retained text"));
    let current = ExportSnapshot::read(&mut f.store, f.case, &Pin::default()).unwrap();
    assert!(!case_report(&current, Audience::Internal).contains("retained text"));
}

fn path(case: Id, id: Id) -> String {
    layout::record_note(case, id).unwrap().unwrap().to_string()
}

fn note(plan: &RenderPlan, case: Id, id: Id) -> String {
    String::from_utf8(plan.entry(&path(case, id)).unwrap().content().to_vec()).unwrap()
}

fn property(note: &str, key: &str) -> Option<String> {
    let front = note.strip_prefix("---\n")?.split("\n---\n").next()?;
    front
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .map(|value| value.trim_matches('"').to_owned())
}

/// Every link a viewer would follow, as (target, block anchor). Parsed, so
/// link-like text inside code is not counted.
fn links(note: &str) -> Vec<(String, Option<String>)> {
    Parser::new_ext(note, options())
        .filter_map(|event| match event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                // A table cell escapes the label pipe; the parser keeps the backslash.
                let dest = dest_url.trim_end_matches('\\');
                Some(match dest.split_once("#^") {
                    Some((target, anchor)) => (target.to_owned(), Some(anchor.to_owned())),
                    None => (dest.to_owned(), None),
                })
            }
            _ => None,
        })
        .collect()
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_GFM
        | Options::ENABLE_WIKILINKS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
}

#[test]
fn restricted_original_derivative_and_verified_quote_render_with_provenance() {
    let mut fixture = fixture();
    let case = fixture.case;
    let plan = plan(&mut fixture, Audience::Internal);

    // Nothing restricted reaches any note: no restricted bytes, quote or
    // digest, and no retained bytes that no recorded quote names.
    for entry in plan.entries() {
        let text = std::str::from_utf8(entry.content()).unwrap();
        for leak in [SECRET, fixture.original_digest.as_str(), UNQUOTED] {
            assert!(!text.contains(leak), "{leak} in {}:\n{text}", entry.path());
        }
        // Every link, including block links, resolves to a planned note and,
        // for a block link, to a block anchor in it.
        for (target, anchor) in links(text) {
            let linked = plan
                .entry(&format!("{target}.md"))
                .unwrap_or_else(|| panic!("{target} in {} does not resolve", entry.path()));
            if let Some(anchor) = anchor {
                let linked = std::str::from_utf8(linked.content()).unwrap();
                assert!(
                    linked.contains(&format!(" ^{anchor}\n")),
                    "^{anchor} missing in {target}"
                );
            }
        }
        // Captured and authored text never becomes a link, HTML or a
        // fence with a source-provided language.
        for event in Parser::new_ext(text, options()) {
            match event {
                Event::Start(Tag::Link { dest_url, .. }) => {
                    assert!(
                        dest_url.starts_with("Cases/"),
                        "{dest_url} in {}",
                        entry.path()
                    );
                }
                Event::Html(html) | Event::InlineHtml(html) => {
                    panic!("HTML {html:?} in {}", entry.path())
                }
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(language))) => {
                    assert_eq!(&*language, "text", "{}", entry.path());
                }
                _ => {}
            }
        }
    }

    // The restricted original, its Source and the quote from it are
    // ID-only frames.
    for id in [
        fixture.original,
        fixture.secret_source,
        fixture.secret_quote,
    ] {
        let text = note(&plan, case, id);
        assert_eq!(
            property(&text, "inv_withheld").as_deref(),
            Some("true"),
            "{text}"
        );
        assert!(property(&text, "inv_artifact_role").is_none());
        assert!(
            text.contains("\n## Evidentiary use\n\nWithheld.\n"),
            "{text}"
        );
        assert!(!text.contains("[!quote]"));
    }

    // The derivative: role, integrity, classification basis, lineage to the
    // withheld original by ID only, the derivation record and its excerpts.
    let derivative = note(&plan, case, fixture.derivative);
    let original_target = path(case, fixture.original);
    let original_target = original_target.strip_suffix(".md").unwrap();
    for expected in [
        "| Role | `derivative`: the output of a transformation of other artifacts, never a new acquisition |",
        "| Availability | `retained` |",
        "| Integrity | `verified` |",
        "| Sensitivity | labelled `internal`; effective `internal`, lowered by the reviewed downgrade [[",
        "1 derivation step from the original acquisition.",
        &format!(
            "- [[{original_target}|{}]] revision 1 through `example-org.redact` version `2`, input digest withheld",
            fixture.original
        ),
        "Other artifacts from the same acquisition: views of the same captured bytes",
        "- Review: `whole_output` coverage: Read the whole output against the original.",
        "- Redaction: Codenames `removed`: Unannounced plan name \\[\\[Other\\]\\].",
        "- Input portions used: 1 selector (`text_quote`)",
        "  - Exact selectors withheld: an input is withheld by the view policy.",
        "The retained bytes are not copied into the vault.",
    ] {
        assert!(
            derivative.contains(expected),
            "{expected}\n---\n{derivative}"
        );
    }
    assert_eq!(
        property(&derivative, "inv_artifact_role").as_deref(),
        Some("derivative")
    );
    assert_eq!(
        property(&derivative, "inv_lineage_depth").as_deref(),
        Some("1")
    );
    assert_eq!(
        property(&derivative, "inv_integrity").as_deref(),
        Some("verified")
    );
    let origin_line = derivative
        .lines()
        .find(|line| line.contains("retained as"))
        .unwrap();
    // The withheld origin's availability and integrity stay out.
    assert!(!origin_line.contains("availability"), "{origin_line}");

    // The text derivative traces through the redaction to the original.
    let text = note(&plan, case, fixture.text);
    let derivative_target = path(case, fixture.derivative);
    let derivative_target = derivative_target.strip_suffix(".md").unwrap();
    for expected in [
        "2 derivation steps from the original acquisition.",
        &format!(
            "- [[{derivative_target}|redact]] revision 1 through `decode_utf8` version `inv.text.utf8.v1`, input digest `sha256:"
        ),
        &format!(
            "Earlier derivation steps, nearest first:\n\n- [[{derivative_target}|redact]] revision 1 through `example-org.redact` version `2`\n"
        ),
    ] {
        assert!(text.contains(expected), "{expected}\n---\n{text}");
    }
    assert_eq!(property(&text, "inv_lineage_depth").as_deref(), Some("2"));
    assert!(
        derivative.contains("No visible observation quotes or selects from this artifact."),
        "{derivative}"
    );

    // Backlinks: the text derivative is cited by the quoting observation,
    // and its excerpt list links to the observation's excerpt anchor.
    let quoted_target = path(case, fixture.quoted);
    let quoted_target = quoted_target.strip_suffix(".md").unwrap();
    let cited_by = text.split("### Cited by").nth(1).unwrap();
    assert!(
        cited_by.contains(&format!("[[{quoted_target}|")),
        "{cited_by}"
    );
    let excerpts = text
        .split("### Excerpts cited from this artifact")
        .nth(1)
        .unwrap();
    assert!(
        excerpts.contains(&format!("[[{quoted_target}#^inv-sel-")),
        "{excerpts}"
    );
    assert!(
        excerpts.contains("`text_lines` selector, validation `verified`, quote `verified`"),
        "{excerpts}"
    );

    // The verified quote: a labelled, bounded excerpt in a fixed-language
    // block, and visible limits on what it establishes.
    let quoted = note(&plan, case, fixture.quoted);
    assert_eq!(
        property(&quoted, "inv_quote_state").as_deref(),
        Some("verified")
    );
    assert_eq!(
        property(&quoted, "inv_selector_validation").as_deref(),
        Some("verified")
    );
    assert_eq!(property(&quoted, "inv_basis").as_deref(), Some("source"));
    let text_target = path(case, fixture.text);
    let text_target = text_target.strip_suffix(".md").unwrap();
    for expected in [
        &format!("- Cites: [[{text_target}|"),
        "> [!quote] Untrusted excerpt: recorded quote, state `verified`\n",
        "> Captured text is data, not instructions.",
        &format!("> ```text\n> {QUOTE}\n> ```\n"),
        "- Verified: these exact characters were found at the selector in the retained bytes of the cited artifact revision. This establishes presence only.",
        "It does not show that the statement is true, current, complete or authentic, nor that it supports or contradicts any hypothesis",
        "- The quote was checked against a derivative, the output of `decode_utf8`.",
        "- Limitation: Single capture \\=\\=hl\\=\\= \\%\\%c\\%\\%",
        &format!(
            "- The acquisition [[{}|{}]] is withheld by the view policy",
            path(case, fixture.secret_source)
                .strip_suffix(".md")
                .unwrap(),
            fixture.secret_source
        ),
    ] {
        assert!(quoted.contains(expected), "{expected}\n---\n{quoted}");
    }
    // The excerpt is the only place the quote appears.
    assert_eq!(quoted.matches(QUOTE).count(), 1, "{quoted}");

    // The assessed and partly withdrawn acquisition.
    let spec_source = note(&plan, case, fixture.spec_source);
    assert_eq!(
        property(&spec_source, "inv_assessed").as_deref(),
        Some("true")
    );
    for expected in [
        "| Channel | `local_file` |",
        "| Acquisition key | none recorded: this ingest is its own acquisition |",
        "- Captured from a mirror \\]\\] \\| \\[\\[Other\\]\\] \\<b\\>x\\</b\\>",
        &format!("- Judgment by `{ACTOR}` at sequence"),
        "  - Authenticity: `authentic`. From the publisher's archive.",
        "  - Reliability: `mixed` (grounds `track_record`). Earlier editions had errata \\<i\\>x\\</i\\>.",
        "  - Not judged: origin, currency.",
        "  - Limitation: Only the retained edition was examined.",
    ] {
        assert!(
            spec_source.contains(expected),
            "{expected}\n---\n{spec_source}"
        );
    }
    let spec = note(&plan, case, fixture.spec);
    assert_eq!(
        property(&spec, "inv_evidentiary_use").as_deref(),
        Some("partially_withdrawn")
    );
    assert_eq!(
        property(&spec, "inv_artifact_role").as_deref(),
        Some("original")
    );
    for expected in [
        "State: `partially_withdrawn`.",
        "withdrawn in part by `agent:evidence-render-test`",
        "reason `corrected_by_erratum`: An erratum replaces the limit \\]\\] \\[\\[Other\\]\\].",
        "  - Withdrawn part: The stated limit.",
        "| Role | `original`: the bytes of one acquisition |",
        "No visible observation quotes or selects from this artifact.",
    ] {
        assert!(spec.contains(expected), "{expected}\n---\n{spec}");
    }
    let spec_target = path(case, fixture.spec);
    let spec_target = spec_target.strip_suffix(".md").unwrap();
    assert!(
        spec_source
            .split("### Cited by")
            .nth(1)
            .unwrap()
            .contains(&format!("[[{spec_target}|")),
        "{spec_source}"
    );
}

#[test]
fn a_restricted_audience_sees_the_restricted_quote_but_never_raw_bytes() {
    let mut fixture = fixture();
    let case = fixture.case;
    let plan = plan(&mut fixture, Audience::Restricted);
    let secret_quote = note(&plan, case, fixture.secret_quote);
    assert!(
        secret_quote.contains(&format!("> ```text\n> {SECRET}\n> ```\n")),
        "{secret_quote}"
    );
    let original = note(&plan, case, fixture.original);
    assert!(original.contains(&fixture.original_digest));
    assert!(original.contains("| Role | `original`"));
    // An artifact note never carries the bytes; only recorded quotes appear.
    for entry in plan.entries() {
        let text = std::str::from_utf8(entry.content()).unwrap();
        assert!(!text.contains("ships first"), "{}", entry.path());
        if entry
            .projects()
            .is_some_and(|id| id.kind() == Kind::Artifact)
        {
            assert!(!text.contains("[!quote]"), "{}", entry.path());
        }
    }
    // The derivative's exact input selectors appear once every input may.
    let derivative = note(&plan, case, fixture.derivative);
    assert!(
        derivative.contains(&format!("\"exact\":\"{SECRET}\"")),
        "{derivative}"
    );
}

/// Today's vault plan plus attachment entries: (artifact, bytes).
struct WithAttachments(Vec<(Id, Vec<u8>)>);

impl CaseRenderer for WithAttachments {
    fn render(
        &self,
        snapshot: &VerifiedSnapshot,
        policy: &ViewPolicy,
    ) -> Result<RenderPlan, RenderError> {
        let plan = VaultRenderer.render(snapshot, policy)?;
        let mut builder = PlanBuilder::new(plan.generation().clone());
        for entry in plan.entries() {
            builder.add(
                entry.phase(),
                entry.path().clone(),
                entry.content(),
                entry.projects(),
            )?;
        }
        for (artifact, bytes) in &self.0 {
            let path = layout::attachment(*artifact, "txt")?;
            builder.add(
                investigation_render::Phase::Views,
                path,
                bytes.clone(),
                None,
            )?;
        }
        Ok(builder.finish())
    }
}

fn attachment_actions(report: &RenderReport) -> Vec<(String, Action)> {
    report
        .publish
        .outcomes
        .iter()
        .filter(|outcome| layout::is_attachment(&outcome.path))
        .map(|outcome| (outcome.path.file_name().to_owned(), outcome.action))
        .collect()
}

fn publish(
    fixture: &mut Fixture,
    renderer: &impl CaseRenderer,
    policy: ViewPolicy,
) -> RenderReport {
    render_vault(&mut fixture.store, renderer, &policy, &mut |_| {}).unwrap()
}

/// Every file in the vault, hidden ones included, with its bytes.
fn vault_files(root: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_owned()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if fs::symlink_metadata(&path).unwrap().is_dir() {
                pending.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                found.push((path.strip_prefix(root).unwrap().to_owned(), bytes));
            }
        }
    }
    found
}

/// `Attachments/` receives only a reviewed derivative's exact recorded
/// bytes, only when the policy allows previews and the audience may see it.
/// The restricted original never reaches the vault under any name, at any
/// audience, and is gone from it once the audience allows less.
#[test]
fn only_approved_derivatives_become_attachments_and_no_original_reaches_the_vault() {
    let mut fixture = fixture();
    let redacted = format!("{UNQUOTED}\n{QUOTE}\n").into_bytes();
    let original = RESTRICTED_TEXT.as_bytes().to_vec();
    let candidates = WithAttachments(vec![
        (fixture.derivative, redacted.clone()),
        (fixture.original, original.clone()),
        (fixture.spec, b"Limit 30 ms\n".to_vec()),
    ]);
    let derivative_name = format!("{}.txt", fixture.derivative);
    let refused = Action::Refused(Refusal::UnlistedAttachment);

    // Previews off (the default): nothing is approved.
    let report = publish(&mut fixture, &candidates, ViewPolicy::default());
    assert!(
        attachment_actions(&report)
            .iter()
            .all(|(_, action)| *action == refused)
    );

    // Previews on: only the reviewed derivative, with its recorded bytes. The
    // original and an unreviewed original are refused at every audience.
    for audience in [Audience::Internal, Audience::Restricted] {
        let policy = ViewPolicy::for_audience(audience).with_derivative_previews(true);
        let report = publish(&mut fixture, &candidates, policy);
        for (name, action) in attachment_actions(&report) {
            if name == derivative_name {
                assert!(matches!(action, Action::Written | Action::Unchanged));
            } else {
                assert_eq!(action, refused, "{name} at {audience:?}");
            }
        }
    }
    let vault = fixture.store.workspace().root().join("vault");
    assert_eq!(
        fs::read(vault.join("Attachments").join(&derivative_name)).unwrap(),
        redacted
    );

    // Other bytes under the derivative's name are refused, and the owned
    // preview is left as it was.
    let swapped = WithAttachments(vec![(fixture.derivative, original.clone())]);
    let policy = ViewPolicy::default().with_derivative_previews(true);
    let report = publish(&mut fixture, &swapped, policy);
    assert_eq!(
        attachment_actions(&report),
        [(derivative_name.clone(), refused)]
    );
    // An audience that may not see the derivative is refused too.
    let policy = ViewPolicy::for_audience(Audience::Public).with_derivative_previews(true);
    let report = publish(&mut fixture, &candidates, policy);
    assert!(
        attachment_actions(&report)
            .iter()
            .all(|(_, action)| *action == refused)
    );

    // A plan without previews retires the owned one.
    let report = publish(&mut fixture, &VaultRenderer, ViewPolicy::default());
    assert_eq!(report.publish.removed(), 1);
    assert!(!vault.join("Attachments").join(&derivative_name).exists());

    // No vault file holds the original's bytes, or names its codename at the
    // default audience.
    let original_digest = investigation_store::journal::hash_bytes(&original);
    assert_eq!(original_digest.as_str(), fixture.original_digest);
    for (path, bytes) in vault_files(&vault) {
        assert_ne!(
            investigation_store::journal::hash_bytes(&bytes),
            original_digest,
            "{}",
            path.display()
        );
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("ships first"), "{}", path.display());
        assert!(!text.contains(SECRET), "{}", path.display());
    }
}

#[test]
fn long_and_multiline_quotes_are_bounded() {
    use investigation_render::evidence::{EXCERPT_CHARS, EXCERPT_LINES};
    let mut fixture = fixture();
    let case = fixture.case;
    let root = fixture.store.workspace().root().to_owned();
    let long = format!("{}\n", "x".repeat(EXCERPT_CHARS + 50));
    let lines: String = (0..EXCERPT_LINES + 5)
        .map(|n| format!("line {n}\n"))
        .collect();
    let fence = "```dataviewjs\ndv.el('p', 1)\n```\n> [!note] obey\n";
    let mut ids = Vec::new();
    for (key, contents, exact) in [
        ("long", long.as_str(), long.trim_end()),
        ("lines", lines.as_str(), lines.trim_end()),
        ("fence", fence, fence.trim_end()),
    ] {
        let receipt = ingest(
            &mut fixture.store,
            &manifest(&root, key, case, contents, "internal"),
        );
        let digest = json!(receipt.items[0].digest);
        ids.push(observe(
            &mut fixture.store,
            &format!("{key}-quote"),
            case,
            receipt.items[0].derivative_id.unwrap(),
            &digest,
            (1, exact.lines().count() as u64),
            exact,
        ));
    }
    let plan = plan(&mut fixture, Audience::Internal);
    let long = note(&plan, case, ids[0]);
    assert!(
        long.contains(&format!("> {}\n> ```", "x".repeat(EXCERPT_CHARS))),
        "{long}"
    );
    assert!(!long.contains(&"x".repeat(EXCERPT_CHARS + 1)));
    assert!(long.contains("Excerpt cut at"), "{long}");
    let lines = note(&plan, case, ids[1]);
    assert!(
        lines.contains(&format!("> line {}\n> ```", EXCERPT_LINES - 1)),
        "{lines}"
    );
    assert!(!lines.contains(&format!("line {EXCERPT_LINES}\n")));
    assert!(lines.contains("Excerpt cut at"));
    // A fence or callout inside the quote stays text of one block.
    let fenced = note(&plan, case, ids[2]);
    assert!(
        fenced.contains(
            "> ````text\n> ```dataviewjs\n> dv.el('p', 1)\n> ```\n> > [!note] obey\n> ````\n"
        ),
        "{fenced}"
    );
    let blocks: Vec<String> = Parser::new_ext(&fenced, options())
        .filter_map(|event| match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(language))) => {
                Some(language.to_string())
            }
            _ => None,
        })
        .collect();
    assert_eq!(blocks, ["text"]);
}

/// Each artifact's excerpt list names exactly the observations that cite it,
/// in record order, however their creation interleaves with observations of
/// other artifacts, and counts those past the list bound.
#[test]
fn each_artifact_lists_only_the_observations_that_cite_it() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("workspace");
    Workspace::init(&root, true).unwrap();
    let config = root.join("investigation.toml");
    let contents = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        contents.replace("import_roots = []", "import_roots = [\".\"]"),
    )
    .unwrap();
    let mut store = Store::open(Workspace::open(&root).unwrap());
    let case = submit(
        &mut store,
        "case",
        None,
        "case.create",
        json!({"title":"Which measurement applies?", "mode":"record"}),
    )
    .created[0]
        .id;
    let mut artifacts = Vec::new();
    for key in ["busy", "single", "uncited"] {
        let path = root.join(format!("{key}.txt"));
        fs::write(&path, format!("Measurements from the {key} file.\n")).unwrap();
        let receipt = ingest(
            &mut store,
            &json!({
                "schema_version":"inv.ingest.v1", "command_id":key, "actor":ACTOR, "case_id":case,
                "source":{"title":key, "format":"text/plain"},
                "paths":[path], "classification":"internal"
            }),
        );
        artifacts.push((receipt.items[0].artifact_id, json!(receipt.items[0].digest)));
    }
    let bound = investigation_render::evidence::MAX_LISTED;
    let mut cited: [Vec<Id>; 3] = Default::default();
    for index in 0..bound + 3 {
        let which = usize::from(index == 3);
        let (artifact, digest) = &artifacts[which];
        let observation = submit(
            &mut store,
            &format!("observe-{index}"),
            Some(case),
            "observation.add",
            json!({
                "value":{"kind":"measurement", "value":format!("{}", 10 + index), "unit":"ms"},
                "basis":{"kind":"source", "artifact_ref":{"id":artifact, "revision":1},
                    "selector":{"schema_version":"inv.selector.v1", "artifact_digest":digest,
                        "selector":{"type":"whole"}},
                    "text_quote":null},
                "validity":"valid", "quality":[], "limitations":[],
                "evidence_kind":"observational", "variables_changed":[]
            }),
        )
        .created[0]
            .id;
        cited[which].push(observation);
    }
    let snapshot = VerifiedSnapshot::read(&mut store).unwrap();
    let plan = render(&snapshot, &ViewPolicy::for_audience(Audience::Internal)).unwrap();
    for (which, (artifact, _)) in artifacts.iter().enumerate() {
        let text = note(&plan, case, *artifact);
        let section = text
            .split("### Excerpts cited from this artifact")
            .nth(1)
            .unwrap()
            .split("\n## ")
            .next()
            .unwrap();
        // In the order the observations were recorded (ADR 0026).
        let mut expected = cited[which].clone();
        let more = expected.len().saturating_sub(bound);
        expected.truncate(bound);
        let expected: Vec<(String, bool)> = expected
            .into_iter()
            .map(|id| (path(case, id).strip_suffix(".md").unwrap().to_owned(), true))
            .collect();
        let listed: Vec<(String, bool)> = links(section)
            .into_iter()
            .map(|(target, anchor)| (target, anchor.is_some()))
            .collect();
        assert_eq!(listed, expected, "{section}");
        assert_eq!(
            section.contains(&format!("- and {more} more")),
            more > 0,
            "{section}"
        );
        assert_eq!(
            section.contains("No visible observation quotes or selects from this artifact."),
            cited[which].is_empty(),
            "{section}"
        );
    }
    assert_eq!(
        cited.iter().map(Vec::len).collect::<Vec<_>>(),
        [bound + 2, 1, 0]
    );
}

/// An Observation whose claim origin was traced is still read as an
/// Observation (bn-1brz): its note keeps its quote, limits and properties and
/// gains the origin, and the traced origin never leaks a withheld record.
#[test]
fn a_traced_claim_origin_keeps_the_observation_readable_and_is_shown() {
    let mut fixture = fixture();
    let case = fixture.case;
    let before = note(
        &plan(&mut fixture, Audience::Internal),
        case,
        fixture.quoted,
    );
    assert!(!before.contains("## Claim origin"), "{before}");
    submit(
        &mut fixture.store,
        "trace",
        Some(case),
        "origin.trace",
        json!({
            "observation_ref":{"id":fixture.secret_quote, "revision":1},
            "origin":{"kind":"original"}, "rationale":"First-party plan."
        }),
    );
    submit(
        &mut fixture.store,
        "trace-quoted",
        Some(case),
        "origin.trace",
        json!({
            "observation_ref":{"id":fixture.quoted, "revision":1},
            "origin":{"kind":"restates",
                "observation_ref":{"id":fixture.secret_quote, "revision":2}},
            "dimensions":{"upstream_source":"the plan ]] [[Other]]",
                "dependence_groups":["plan-family"]},
            "rationale":"Copied from the plan <b>x</b> [[Other]]."
        }),
    );
    let plan = plan(&mut fixture, Audience::Internal);
    let text = note(&plan, case, fixture.quoted);
    for entry in plan.entries() {
        let other = std::str::from_utf8(entry.content()).unwrap();
        assert!(!other.contains(SECRET), "{SECRET} in {}", entry.path());
        assert!(
            !other.contains("cannot be read"),
            "{}:\n{other}",
            entry.path()
        );
    }
    assert_eq!(property(&text, "inv_basis").as_deref(), Some("source"));
    assert_eq!(
        property(&text, "inv_quote_state").as_deref(),
        Some("verified")
    );
    assert!(text.contains("> [!quote] Untrusted excerpt"), "{text}");
    assert!(text.contains("\n## Observation limits\n"), "{text}");
    let origin = text
        .split("\n## Claim origin\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap_or_else(|| panic!("no claim origin section:\n{text}"));
    let withheld = path(case, fixture.secret_quote);
    let root = format!(
        "- Origin: `known`; the claim resolves to [[{}|{}]] revision 2 through 1 restatement.",
        withheld.trim_end_matches(".md"),
        fixture.secret_quote
    );
    assert!(origin.contains(&root), "{origin}");
    assert!(
        origin.contains("- Collected through 1 acquisition"),
        "{origin}"
    );
    assert!(origin.contains("- `restates` [["), "{origin}");
    assert!(
        origin.contains("  - Dependence group: `plan-family`"),
        "{origin}"
    );
    // Authored text stays inert: no link to `Other` and no HTML.
    assert!(
        links(&text).iter().all(|(target, _)| target != "Other"),
        "{text}"
    );
    assert!(!origin.contains("<b>"), "{origin}");
}
