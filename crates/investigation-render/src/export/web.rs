//! `web`: the case at one snapshot as inert, self-contained HTML for one
//! audience (ADR 0035 item 8, ADR 0025, plan §15.4's optional inert HTML).
//! Pure.
//!
//! ```text
//! DIR/
//!   index.html               the written report with its banner, or the case overview
//!   case/index.html          every shown record, one section each: case/index.html#obs-ies
//!   sources/<artifact>.html  retained text, one anchor per line: sources/art-x.html#L12
//!   case-report.md           the generated report, byte for byte as `export --kind case-report`
//!   Attachments/…, human/…   the review copy's exact bytes, as `review-vault` copies them
//!   export-manifest.json     written last
//! ```
//!
//! **One page of records.** Every record the audience may see has a section
//! on `case/index.html` whose `id` is the record ID, so a citation resolves
//! to `case/index.html#obs-ies` whatever the record's kind. One page keeps
//! the anchors stable when a kind gains a folder, and an agent reads or
//! greps one file. The sections are the `review-vault` notes, planned by
//! that kind on the same input (the same inclusion, caveats, omissions and
//! withheld-ID guard) and rendered from Markdown by [`markdown`]: their
//! wikilinks become anchors, and the review-copy banner is said once at the
//! top instead of in every section. An observation's section links the
//! lines it quotes in the source page.
//!
//! **The written report first.** When the case holds a current report
//! record for the export's audience and the export includes it,
//! `index.html` opens with a banner the bundle writes (when it was checked,
//! the verdict and warnings, whether it needs review, its reviews and open
//! objections, and any fixed caveat) and then the report, rendered from its
//! stored bytes. Each code span holding a record ID the bundle shows links
//! to its section. A report is withheld when a record it cites is
//! (`cites_withheld`, ADR 0035 item 9), and a report whose text names any
//! withheld record is left out and reported as an omission. Without a shown
//! report, `index.html` says that this export holds no written report for
//! the audience and shows the case overview.
//!
//! **Sources.** Each shown Artifact whose content the audience may see, not
//! withdrawn, and whose retained bytes the caller read is a page of
//! numbered lines. Bytes that are not UTF-8 text, that name a withheld
//! record, or that hold identifiers in a remapped export are left out and
//! reported as an [`Omission`].
//!
//! **Inert.** No page loads anything: there is no script, stylesheet link,
//! image, frame, form or font, and a Content-Security-Policy of
//! `default-src 'none'` with inline styles only says so to the browser.
//! Links go to anchors and files of the bundle; the written report may also
//! keep a link to an https address, which opens only when clicked. Pages read the
//! same with scripts off, since there are none.
//!
//! **Deterministic.** Everything is ordered by record ID, path or line, and
//! no time is read, so the same snapshot, audience and identifiers give the
//! same bytes. Identifiers are remapped after planning like any kind's.

pub mod chart;
mod markdown;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

use investigation_core::{
    classification::Field,
    derivation,
    evidence::{ArtifactAvailability, ArtifactRole, ObservationBody},
    header::ClassificationLevel,
    identity::{Id, Kind},
    report_ops::{self, ReportBody},
    state::{Record, State},
    wire::Digest,
};

use self::markdown::{Links, escape, https, render};
use super::{
    ExportInput, ExportRenderer, ExportSnapshot, Inclusion, Omission, OmissionReason, Omitted,
    case_report::CaseReport,
    review_vault::{self, ReviewVault},
};
use crate::{
    Audience, Phase, PlanBuilder, PlanPath, RenderError,
    citation::verification::{
        VERIFICATION_LIMIT, VERIFICATION_TRUNCATED, VerificationArchives, VerificationContext,
    },
    layout,
    note::REVIEW_BANNER,
    records::reviews,
};

/// The `--kind` value.
pub const KIND: &str = "web";

/// Output format of this kind. It renders the review-vault notes, so a
/// change to their bytes (`review_vault::VERSION`, the vault templates)
/// changes the pages too.
/// v3 (bn-2mzd): with canonical IDs, the Human Files section links the copy
/// of a snapshot whose bytes hold identifiers instead of saying it was not
/// copied, and the omission is gone.
/// v4 (bn-2war): the `case-report.md` it holds words a copied human file as
/// `case-report.v28`.
pub const VERSION: &str = "inv.export.web.v4";

/// The first page.
pub const INDEX_FILE: &str = "index.html";

/// The page of records.
pub const CASE_FILE: &str = "case/index.html";

/// The most retained bytes one source page shows. The caller reads no
/// larger artifact, and the kind reports it as not read.
pub const MAX_SOURCE_BYTES: u64 = 8 * 1024 * 1024;

pub struct Web;

impl ExportRenderer for Web {
    fn version(&self) -> &'static str {
        VERSION
    }

    fn plan(&self, input: &ExportInput<'_>, files: &mut PlanBuilder) -> Result<(), RenderError> {
        let case_id = input.case.case_id();
        let withheld = review_vault::withheld_forms(input.inclusion, case_id);
        // Every omission is reported before the notes that state
        // completeness are planned.
        let sources = source_pages(input, &withheld);
        let report = written_report(input, &withheld);

        let mut vault = PlanBuilder::new(files.generation().clone());
        ReviewVault.plan(input, &mut vault)?;
        let mut companion = PlanBuilder::new(files.generation().clone());
        CaseReport.plan(input, &mut companion)?;
        let vault = vault.finish();
        let companion = companion.finish();

        let sections = sections(&vault, case_id);
        let anchors: BTreeMap<String, String> = sections
            .iter()
            .map(|section| (section.target.clone(), section.anchor.clone()))
            .collect();
        let held: BTreeSet<String> = vault
            .entries()
            .iter()
            .chain(companion.entries())
            .map(|entry| entry.path().as_str().to_owned())
            .chain(sources.keys().map(|artifact| source_path(*artifact)))
            .chain([INDEX_FILE.to_owned(), CASE_FILE.to_owned()])
            .collect();
        let site = Site {
            anchors: &anchors,
            held: &held,
            ids: sections
                .iter()
                .filter_map(|section| section.anchor.parse::<Id>().ok())
                .collect(),
        };

        let title = input
            .case
            .state()
            .current(case_id)
            .and_then(|record| input.title(record))
            .unwrap_or_else(|| "Case".to_owned());
        let mut pages: Vec<(Phase, String, String)> = Vec::new();
        for (artifact, page) in &sources {
            pages.push((Phase::Records, source_path(*artifact), page.clone()));
        }
        pages.push((
            Phase::Views,
            CASE_FILE.to_owned(),
            case_page(input, &site, &sections, &sources, &title),
        ));
        pages.push((
            Phase::Entry,
            INDEX_FILE.to_owned(),
            index_page(input, &site, &sections, report, &title),
        ));
        for (phase, path, html) in pages {
            review_vault::guard(&path, html.as_bytes(), &withheld)?;
            files.add(phase, PlanPath::new(path)?, html, None)?;
        }
        // The review copy's exact bytes, and the generated report with the
        // human files it copies; a path both plan holds the same bytes.
        let mut copied = BTreeSet::new();
        for entry in vault.entries().iter().chain(companion.entries()) {
            let path = entry.path().as_str();
            if path.ends_with(".md") && path != super::case_report::FILE {
                continue;
            }
            if copied.insert(path.to_owned()) {
                review_vault::guard(path, entry.content(), &withheld)?;
                files.add(
                    entry.phase(),
                    entry.path().clone(),
                    entry.content().to_vec(),
                    entry.projects(),
                )?;
            }
        }
        Ok(())
    }
}

/// The retained bytes a web export reads: every Artifact the audience may
/// see in full, not withdrawn, retained here and at most
/// [`MAX_SOURCE_BYTES`]. The caller reads exactly these, checked against
/// their digests, and hands them to [`super::plan_export_with`].
pub fn source_digests(snapshot: &ExportSnapshot, audience: Audience) -> Vec<Digest> {
    let state = snapshot.case().state();
    let inclusion = Inclusion::new(state, snapshot.today(), audience);
    let mut digests: Vec<Digest> = state
        .records_of_kind(Kind::Artifact)
        .filter(|record| source_candidate(&inclusion, record))
        .filter_map(|record| {
            let body = derivation::artifact_body(state, record.reference())?;
            (body.role() != ArtifactRole::Manifest
                && body.size_bytes.unwrap_or(0) <= MAX_SOURCE_BYTES)
                .then_some(body.digest)?
        })
        .collect();
    digests.sort();
    digests.dedup();
    digests
}

fn source_candidate(inclusion: &Inclusion<'_>, record: &Record) -> bool {
    inclusion.includes(record)
        && inclusion.may_show(record, Field::Content)
        && !inclusion.availability_withdrawn(record.header.id)
}

fn source_path(artifact: Id) -> String {
    format!("sources/{artifact}.html")
}

/// The source page of each shown Artifact whose text may be shown, by
/// artifact ID. Each one left out is reported.
fn source_pages(input: &ExportInput<'_>, withheld: &BTreeSet<Id>) -> BTreeMap<Id, String> {
    let state = input.case.state();
    let identifiers = review_vault::case_identifiers(input);
    let mut pages = BTreeMap::new();
    for record in state.records_of_kind(Kind::Artifact) {
        if !source_candidate(input.inclusion, record) {
            continue;
        }
        let Some(body) = derivation::artifact_body(state, record.reference()) else {
            continue;
        };
        // An ingest manifest describes the bytes; it is not evidence to read.
        let role = body.role();
        if role == ArtifactRole::Manifest {
            continue;
        }
        let (Some(digest), ArtifactAvailability::Retained) = (body.digest, body.availability)
        else {
            continue;
        };
        let id = record.header.id;
        let omit = |reason| input.omit(Omission::new(Omitted::SourceText, reason).of(id));
        let Some(bytes) = input.retained.get(&digest) else {
            omit(OmissionReason::BytesNotRead);
            continue;
        };
        let Ok(text) = std::str::from_utf8(bytes) else {
            omit(OmissionReason::NotText);
            continue;
        };
        if text.contains('\0') {
            omit(OmissionReason::NotText);
            continue;
        }
        if review_vault::ids_in(bytes).any(|named| withheld.contains(&named)) {
            omit(OmissionReason::BytesHoldIdentifiers);
            continue;
        }
        if input.remapped() && review_vault::holds_identifiers(bytes, &identifiers) {
            omit(OmissionReason::IdentifiersRemapped);
            continue;
        }
        // The file name the source was added under, as citations name it.
        let name = state
            .revision(body.source)
            .filter(|source| input.includes(source))
            .and_then(crate::citation::display_name)
            .unwrap_or_else(|| id.to_string());
        pages.insert(id, source_page(&name, role.as_str(), id, &digest, text));
    }
    pages
}

fn source_page(name: &str, role: &str, artifact: Id, digest: &Digest, text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut body = format!(
        "<h1>{} ({role})</h1>\n<p>The retained bytes of artifact <a href=\"../{CASE_FILE}#{artifact}\"><code>{artifact}</code></a> \
         as text: {} bytes, {} lines, digest <code>{}</code>. Each line has an anchor: <code>#L12</code> is line 12.</p>\n\
         <pre class=\"source\">\n",
        escape(name),
        text.len(),
        lines.len(),
        escape(digest.as_str()),
    );
    for (index, line) in lines.iter().enumerate() {
        let number = index + 1;
        let _ = writeln!(
            body,
            "<span id=\"L{number}\"><a href=\"#L{number}\">{number:>5}</a> {}</span>",
            escape(&shown_line(line))
        );
    }
    body.push_str("</pre>\n");
    page(&format!("{name} ({role}, {artifact})"), "../", &body)
}

/// A source line with every control or invisible format character except
/// a tab shown as a `\u{...}` escape, as quotes are elsewhere.
fn shown_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for c in line.chars() {
        if c == '\t' || !(c.is_control() || is_invisible(c)) {
            out.push(c);
        } else {
            let _ = write!(out, "\\u{{{:x}}}", c as u32);
        }
    }
    out
}

const fn is_invisible(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// The current written report the bundle shows first, if any.
struct Shown<'r> {
    record: &'r Record,
}

fn written_report<'r>(input: &ExportInput<'r>, withheld: &BTreeSet<Id>) -> Option<Shown<'r>> {
    let level = match input.audience {
        Audience::Public => ClassificationLevel::Public,
        Audience::Internal => ClassificationLevel::Internal,
        Audience::Restricted => ClassificationLevel::Restricted,
    };
    let state: &'r State = input.case.state();
    let record = report_ops::current_report(state, input.case.case_id(), level)?;
    if !input.includes(record) {
        return None;
    }
    let text = record.body["text"].as_str().unwrap_or_default();
    if review_vault::ids_in(text.as_bytes()).any(|id| withheld.contains(&id)) {
        input.omit(
            Omission::new(Omitted::WrittenReport, OmissionReason::RestsOnWithheld)
                .of(record.header.id),
        );
        return None;
    }
    Some(Shown { record })
}

/// One section of the page of records: a review-vault note.
struct Section {
    /// The wikilink target of its note: the path without `.md`.
    target: String,
    /// Its `id` on the page: the record ID, `view-…` or a fixed name.
    anchor: String,
    /// Where it sorts.
    rank: usize,
    title: String,
    markdown: String,
}

/// The sections of the notes `vault` planned, in reading order: the case
/// Overview, each record folder in layout order, the views, then the notes
/// about what the copy holds. `Start Here.md` is the first page's job.
fn sections(vault: &crate::RenderPlan, case_id: Id) -> Vec<Section> {
    let case_prefix = format!("{}/{case_id}/", layout::CASES);
    let mut found: Vec<Section> = Vec::new();
    for entry in vault.entries() {
        let path = entry.path().as_str();
        let Some(target) = path.strip_suffix(".md") else {
            continue;
        };
        let (anchor, rank) = if path == layout::START_HERE {
            continue;
        } else if let Some(rest) = target.strip_prefix(&case_prefix) {
            match rest.split_once('/') {
                None if rest == layout::OVERVIEW.trim_end_matches(".md") => {
                    (case_id.to_string(), 0)
                }
                Some((folder, name)) if folder == layout::VIEWS => {
                    (format!("view-{}", slug(name)), 100)
                }
                Some((folder, name)) => match layout::RECORD_FOLDERS
                    .iter()
                    .position(|(_, shown, _)| *shown == folder)
                {
                    Some(position) if name.parse::<Id>().is_ok() => (name.to_owned(), position + 1),
                    _ => (slug(target), 150),
                },
                None => (slug(target), 150),
            }
        } else {
            (slug(target), 200)
        };
        let text = String::from_utf8_lossy(entry.content()).into_owned();
        let markdown = without_frontmatter(&text).replace(REVIEW_BANNER, "");
        let title = markdown
            .lines()
            .find_map(|line| line.strip_prefix("# "))
            .unwrap_or(target)
            .to_owned();
        found.push(Section {
            target: target.to_owned(),
            anchor,
            rank,
            title,
            markdown,
        });
    }
    found.sort_by(|a, b| (a.rank, &a.target).cmp(&(b.rank, &b.target)));
    found
}

fn without_frontmatter(text: &str) -> &str {
    text.strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map_or(text, |(_, body)| body)
}

/// Lowercase letters, digits and dashes.
fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// What the bundle holds, for resolving links from any page.
struct Site<'s> {
    /// Wikilink target to section anchor.
    anchors: &'s BTreeMap<String, String>,
    /// Every file path the bundle holds.
    held: &'s BTreeSet<String>,
    /// The records with a section.
    ids: BTreeSet<Id>,
}

/// Link resolution for one page: `root` leads from the page to the bundle
/// root, `section` names the section being rendered, and `external` lets
/// authored links to https addresses through.
struct PageLinks<'s> {
    site: &'s Site<'s>,
    root: &'static str,
    /// The prefix of a link to the page of records from this page.
    records: &'static str,
    section: String,
    external: bool,
    archive_refs: Option<&'s BTreeMap<Id, VerificationArchives>>,
}

impl Links for PageLinks<'_> {
    fn wiki(&self, target: &str) -> Option<String> {
        let (path, fragment) = match target.split_once('#') {
            Some((path, fragment)) => (path, Some(fragment)),
            None => (target, None),
        };
        if path == layout::START_HERE.trim_end_matches(".md") {
            return Some(format!("{}{INDEX_FILE}", self.root));
        }
        if let Some(anchor) = self.site.anchors.get(path) {
            return Some(
                match fragment.and_then(|fragment| fragment.strip_prefix('^')) {
                    Some(block) if block_name(block) => {
                        format!("{}#{anchor}--{block}", self.records)
                    }
                    _ => format!("{}#{anchor}", self.records),
                },
            );
        }
        self.site
            .held
            .contains(path)
            .then(|| format!("{}{path}", self.root))
    }

    fn link(&self, destination: &str) -> Option<String> {
        if let Some(fragment) = destination.strip_prefix('#') {
            return block_name(fragment).then(|| destination.to_owned());
        }
        if self.site.held.contains(destination) {
            return Some(format!("{}{destination}", self.root));
        }
        if self.external {
            return https(destination);
        }
        None
    }

    fn record(&self, code: &str) -> Option<String> {
        // A file the bundle holds, such as `case/index.html`.
        if self.site.held.contains(code) {
            return Some(format!("{}{code}", self.root));
        }
        let id: Id = code.trim().parse().ok()?;
        if self.archive_refs.is_some_and(|refs| refs.contains_key(&id)) {
            return Some(format!("#verification-{id}"));
        }
        self.site
            .ids
            .contains(&id)
            .then(|| format!("{}#{id}", self.records))
    }

    fn block(&self, anchor: &str) -> Option<String> {
        (block_name(anchor) && !self.section.is_empty())
            .then(|| format!("{}--{anchor}", self.section))
    }
}

fn block_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn case_page(
    input: &ExportInput<'_>,
    site: &Site<'_>,
    sections: &[Section],
    sources: &BTreeMap<Id, String>,
    title: &str,
) -> String {
    let mut body = format!(
        "<h1>Case records: {}</h1>\n<p class=\"copy\">{}</p>\n",
        escape(title),
        escape(COPY)
    );
    body.push_str("<nav class=\"toc\">\n<h2>Contents</h2>\n<ul>\n");
    for section in sections {
        let _ = writeln!(
            body,
            "<li><a href=\"#{}\">{}</a> <code>{}</code></li>",
            escape(&section.anchor),
            escape(&plain_title(&section.title)),
            escape(&section.anchor)
        );
    }
    body.push_str("</ul>\n</nav>\n");
    let state = input.case.state();
    let context = VerificationContext {
        pinned: state,
        today: input.evidence.current_state(),
        case: input.case.case_id(),
        visible: &|r| input.inclusion.may_show(r, Field::Content),
    };
    for section in sections {
        let links = PageLinks {
            site,
            root: "../",
            records: "",
            section: section.anchor.clone(),
            external: false,
            archive_refs: None,
        };
        let _ = writeln!(body, "<section id=\"{}\">", escape(&section.anchor));
        body.push_str(&render(&section.markdown, &links, 1));
        if let Ok(id) = section.anchor.parse::<Id>()
            && let Some(record) = state.current(id)
        {
            body.push_str(&read_in_bundle(input, record, sources));
            if record.header.id.kind() == Kind::Observation {
                let archives = context.archives(record.reference());
                body.push_str(&archive_notes(input, id, &archives, ""));
            }
        }
        body.push_str("</section>\n");
    }
    page(&format!("Case records: {title}"), "../", &body)
}

/// A title as plain text: the note heading without Markdown escapes.
fn plain_title(title: &str) -> String {
    let mut out = String::new();
    let mut chars = title.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(char::is_ascii_punctuation) {
            continue;
        }
        out.push(c);
    }
    out
}

/// Where an Artifact's text or an Observation's quoted lines are in the
/// bundle's source pages.
fn read_in_bundle(
    input: &ExportInput<'_>,
    record: &Record,
    sources: &BTreeMap<Id, String>,
) -> String {
    let id = record.header.id;
    match id.kind() {
        Kind::Artifact if sources.contains_key(&id) => format!(
            "<p class=\"read\">Read the retained text: <a href=\"../{}\">{}</a></p>\n",
            source_path(id),
            source_path(id)
        ),
        Kind::Observation => {
            let Ok(evidence) = input.evidence.resolve(record.reference()) else {
                return String::new();
            };
            let artifact = evidence.artifact.id;
            let has_page = sources.contains_key(&artifact)
                && input
                    .case
                    .state()
                    .current(artifact)
                    .is_some_and(|r| r.reference() == evidence.artifact);
            let Ok(body) = ObservationBody::from_stored(&record.body) else {
                return String::new();
            };
            let mut html = String::new();
            let mut links = Vec::new();
            for (citation, (selector, _)) in evidence.passages.into_iter().zip(body.basis.quotes())
            {
                if citation.quote.is_none()
                    && let Some(note) = crate::citation::non_text_selection(&selector.selector)
                {
                    let _ = writeln!(html, "<p>{}</p>", escape(note));
                }
                let Some(span) = citation
                    .lines
                    .filter(|_| has_page && citation.bytes_state.is_none())
                else {
                    continue;
                };
                let name = citation
                    .source
                    .as_ref()
                    .map_or_else(|| artifact.to_string(), |source| source.name.clone());
                let link = if span.start == span.end {
                    format!(
                        "<a href=\"../{}#L{}\">{} line {}</a>",
                        source_path(artifact),
                        span.start,
                        escape(&name),
                        span.start
                    )
                } else {
                    format!(
                        "<a href=\"../{}#L{}\">{} lines {}\u{2013}{}</a>",
                        source_path(artifact),
                        span.start,
                        escape(&name),
                        span.start,
                        span.end
                    )
                };
                links.push(link);
            }
            if !links.is_empty() {
                let _ = writeln!(
                    html,
                    "<p class=\"read\">Read the quoted lines in the source: {}</p>",
                    links.join(", ")
                );
            }
            html
        }
        _ => String::new(),
    }
}

fn index_page(
    input: &ExportInput<'_>,
    site: &Site<'_>,
    sections: &[Section],
    report: Option<Shown<'_>>,
    title: &str,
) -> String {
    let case_id = input.case.case_id();
    let snapshot = input.snapshot();
    let mut body = format!("<h1>{}</h1>\n", escape(title));
    let at = if input.remapped() {
        "as exported".to_owned()
    } else {
        format!("at snapshot {}", snapshot.sequence)
    };
    let _ = writeln!(
        body,
        "<p class=\"basis\">Case <a href=\"{CASE_FILE}#{case_id}\"><code>{case_id}</code></a> {at}, for the \
         <code>{audience}</code> audience; the export is {completeness} (export-manifest.json lists every file \
         with its digest). Records: <a href=\"{CASE_FILE}\">{CASE_FILE}</a>. The generated report: \
         <a href=\"{companion}\">{companion}</a>.</p>\n<p class=\"copy\">{copy}</p>",
        audience = input.audience.as_str(),
        completeness = input.shortfall().completeness().as_str(),
        companion = super::case_report::FILE,
        copy = escape(COPY),
    );
    match report {
        Some(shown) => body.push_str(&report_block(input, site, shown.record)),
        None => {
            let _ = writeln!(
                body,
                "<section id=\"no-report\" class=\"banner\"><p>This export holds no written report for the \
                 <code>{}</code> audience. The case overview follows; every record is on \
                 <a href=\"{CASE_FILE}\">{CASE_FILE}</a>.</p></section>",
                input.audience.as_str()
            );
            if let Some(overview) = sections.iter().find(|section| section.rank == 0) {
                let links = PageLinks {
                    site,
                    root: "",
                    records: CASE_FILE,
                    section: String::new(),
                    external: false,
                    archive_refs: None,
                };
                let _ = writeln!(body, "<article id=\"overview\">");
                body.push_str(&render(&overview.markdown, &links, 1));
                body.push_str("</article>\n");
            }
        }
    }
    page(title, "", &body)
}

/// The banner, the report rendered from its stored bytes, and its warnings.
fn report_block(input: &ExportInput<'_>, site: &Site<'_>, record: &Record) -> String {
    let body = &record.body;
    let id = record.header.id;
    let warnings: Vec<&serde_json::Value> =
        body["warnings"].as_array().into_iter().flatten().collect();
    let banner = check_line(body, !input.remapped());
    let mut html = format!(
        "<section id=\"report-banner\" class=\"banner\">\n<p>{}",
        escape(&banner)
    );
    html.push_str(&standing(input, record));
    if !warnings.is_empty() {
        html.push_str(" <a href=\"#warnings\">The warnings</a>.");
    }
    let _ = writeln!(
        html,
        "</p>\n<p>{}. Record <a href=\"{CASE_FILE}#{id}\"><code>{id}</code></a> revision {}, digest <code>{}</code>.</p>",
        escape(&report_ops::plain_summary(body)),
        record.header.revision.0,
        escape(body["digest"].as_str().unwrap_or_default())
    );
    for caveat in input.caveats(record) {
        let _ = writeln!(html, "<p class=\"caveat\">{}</p>", escape(caveat.text()));
    }
    html.push_str("</section>\n<article id=\"report\">\n");
    let archives = checked_archives(input, body);
    let links = PageLinks {
        site,
        root: "",
        records: CASE_FILE,
        section: "report".to_owned(),
        external: true,
        archive_refs: Some(&archives),
    };
    let state = input.case.state();
    let charts = chart::Evidence {
        state,
        case: input.case.case_id(),
        submitted: Some(record),
        visible: &|r| {
            site.ids.contains(&r.header.id)
                && input.includes(r)
                && input.inclusion.may_show(r, Field::Content)
                && (r.header.id.kind() != Kind::Artifact
                    || site.held.contains(&source_path(r.header.id)))
        },
        text: &|r| {
            let digest = derivation::artifact_body(state, r.reference())?.digest?;
            std::str::from_utf8(input.retained.get(&digest)?)
                .ok()
                .map(str::to_owned)
        },
    };
    html.push_str(&markdown::report(
        body["text"].as_str().unwrap_or_default(),
        &links,
        0,
        Some(&charts),
    ));
    html.push_str("</article>\n");
    for (&id, artifacts) in &archives {
        html.push_str(&archive_notes(input, id, artifacts, CASE_FILE));
    }
    if !warnings.is_empty() {
        html.push_str("<section id=\"warnings\">\n<h2>Warnings of the check</h2>\n<ul>\n");
        for warning in warnings {
            let text = escape(warning["warning"].as_str().unwrap_or_default());
            match warning["line"].as_u64() {
                Some(line) => {
                    let _ = writeln!(html, "<li>line {line}: {text}</li>");
                }
                None => {
                    let _ = writeln!(html, "<li>{text}</li>");
                }
            }
        }
        html.push_str("</ul>\n</section>\n");
    }
    html
}

fn checked_archives(
    input: &ExportInput<'_>,
    body: &serde_json::Value,
) -> BTreeMap<Id, VerificationArchives> {
    let (Some(checked), Ok(report)) = (
        input.report_basis,
        investigation_core::input::decode::<ReportBody>(body),
    ) else {
        return BTreeMap::new();
    };
    let today = input.evidence.current_state();
    let inclusion = Inclusion::new(checked, Some(today), input.audience);
    let context = VerificationContext {
        pinned: checked,
        today,
        case: input.case.case_id(),
        visible: &|r| input.includes(r) && inclusion.may_show(r, Field::Content),
    };
    report
        .cited_refs
        .into_iter()
        .filter_map(|pin| {
            if !matches!(pin.id.kind(), Kind::Observation | Kind::Conclusion)
                || !checked
                    .current(pin.id)
                    .is_some_and(|r| r.reference() == pin)
                || !viewer_has_citation(&report.text, pin.id)
            {
                return None;
            }
            let archives = context.archives(pin);
            archives.has_content().then_some((pin.id, archives))
        })
        .collect()
}

fn archive_notes(
    input: &ExportInput<'_>,
    id: Id,
    archives: &VerificationArchives,
    records: &str,
) -> String {
    if !archives.has_content() {
        return String::new();
    }
    let mut html =
        format!("<section id=\"verification-{id}\"><h2>Linked measurement artifacts</h2>\n");
    if archives.truncated {
        let _ = writeln!(html, "<p>{VERIFICATION_TRUNCATED}</p>");
    }
    if !records.is_empty() {
        let _ = writeln!(
            html,
            "<p><a href=\"{records}#{id}\">Open the cited record in the case copy</a>.</p>"
        );
    }
    if archives.artifacts.is_empty() {
        html.push_str("</section>\n");
        return html;
    }
    let _ = writeln!(html, "<p>{VERIFICATION_LIMIT}</p>");
    html.push_str("<ul>\n");
    for link in &archives.artifacts {
        let archive = &link.archive;
        let path = link
            .path
            .iter()
            .map(|pin| format!("<code>{}@{}</code>", pin.id, pin.revision))
            .collect::<Vec<_>>()
            .join(" → ");
        let kind = link.kind.replace('_', " ");
        let qualification = crate::note::wire_word(&link.qualification).replace('_', " ");
        let availability = crate::note::wire_word(&archive.recorded_availability).replace('_', " ");
        let integrity = crate::note::wire_word(&archive.recorded_integrity).replace('_', " ");
        let usage = crate::note::wire_word(&archive.use_state).replace('_', " ");
        let size = archive.size_bytes.map_or_else(
            || "size not recorded".into(),
            |size| format!("{size} bytes"),
        );
        let digest = archive
            .digest
            .as_ref()
            .map_or("not recorded", |digest| digest.as_str());
        let _ = writeln!(
            html,
            "<li><p>{path}: {kind} ({qualification}), judged observation revision {}. Artifact <code>{}@{}</code>, source <code>{}@{}</code>. Recorded: {size}, {availability}, integrity {integrity}, digest <code>{}</code>. Current evidentiary use: {usage}.</p>",
            link.judged_revision,
            archive.artifact.id,
            archive.artifact.revision,
            archive.source.id,
            archive.source.revision,
            escape(digest)
        );
        if !archive.has_text_basis {
            html.push_str("<p>No disclosable text derivative.</p>\n");
        }
        for limit in &link.limits {
            let _ = writeln!(html, "<p>Judgment limit: {}</p>", escape(limit));
        }
        let available = archive.bytes_state.is_none()
            && archive
                .digest
                .as_ref()
                .and_then(|digest| input.retained.get(digest))
                .is_some_and(|bytes| Some(bytes.len() as u64) == archive.size_bytes);
        if available {
            html.push_str("<p>The retained bytes matched the digest at export. The archive is not embedded here.</p>\n");
        } else {
            html.push_str(
                "<p>No digest-checked bytes for this archive are available in this copy.</p>\n",
            );
        }
        if available
            && !input.remapped()
            && let Some(argv) = archive.read_args()
        {
            let _ = writeln!(
                html,
                "<p>From the original workspace: <code>investigation --read-only --case {} {}</code>. Continue by byte ranges (end excluded).</p>",
                input.case.case_id(),
                escape(&argv.join(" "))
            );
        }
        if let Some(limit) = archive.read_limit {
            let _ = writeln!(html, "<p>{}</p>", escape(limit));
        }
        if input
            .case
            .state()
            .current(archive.artifact.id)
            .is_some_and(|r| r.reference() == archive.artifact && input.includes(r))
        {
            let _ = writeln!(
                html,
                "<p><a href=\"{records}#{}\">View the artifact record</a>.</p>",
                archive.artifact.id
            );
        }
        html.push_str("</li>\n");
    }
    html.push_str("</ul></section>\n");
    html
}

/// What the check said of a submitted report: "Report checked at snapshot 12
/// (pass, 4 warnings). " A remapped export names no snapshot. The bundle's
/// banner and the live viewer's Report screen say it the same way.
pub fn check_line(body: &serde_json::Value, with_snapshot: bool) -> String {
    let warnings = body["warnings"].as_array().map_or(0, Vec::len);
    let mut line = if with_snapshot {
        format!(
            "Report checked at snapshot {}",
            body["snapshot"].as_u64().unwrap_or_default()
        )
    } else {
        "Report checked".to_owned()
    };
    let _ = write!(
        line,
        " ({}). ",
        match warnings {
            0 => "pass".to_owned(),
            1 => "pass, 1 warning".to_owned(),
            n => format!("pass, {n} warnings"),
        }
    );
    line
}

/// Resolves the links of a written report inside the live viewer: a record
/// the viewer shows is a link to its screen (`#ID`); an https address
/// stays a link; nothing else resolves.
struct ViewerLinks<'s> {
    shown: &'s BTreeSet<Id>,
    observations: Option<&'s BTreeSet<Id>>,
    cited: std::cell::RefCell<BTreeSet<Id>>,
}

impl<'s> ViewerLinks<'s> {
    fn new(shown: &'s BTreeSet<Id>) -> Self {
        Self {
            shown,
            observations: None,
            cited: Default::default(),
        }
    }
}

impl Links for ViewerLinks<'_> {
    fn wiki(&self, _target: &str) -> Option<String> {
        None
    }

    fn link(&self, destination: &str) -> Option<String> {
        https(destination)
    }

    fn record(&self, code: &str) -> Option<String> {
        let id: Id = code.trim().parse().ok()?;
        if id.kind() == Kind::Observation
            && self
                .observations
                .is_some_and(|observations| !observations.contains(&id))
        {
            return None;
        }
        self.shown.contains(&id).then(|| format!("#{id}"))
    }

    fn block(&self, _anchor: &str) -> Option<String> {
        None
    }

    fn report_citation(&self, code: &str) -> bool {
        let Ok(id) = code.trim().parse() else {
            return false;
        };
        if !self
            .observations
            .is_some_and(|observations| observations.contains(&id))
        {
            return false;
        }
        self.cited.borrow_mut().insert(id);
        true
    }
}

/// A written report's Markdown as inert HTML for the live viewer, by the
/// same renderer as the web export's first page (bn-25cg). `shown` is the
/// records the viewer has a screen for; `shift` moves the report's headings
/// down so the page keeps one top heading.
pub fn viewer_report_html(markdown: &str, shown: &BTreeSet<Id>, shift: usize) -> String {
    render(markdown, &ViewerLinks::new(shown), shift)
}

/// Render the checked report with its visible, revision-bound chart data.
pub fn viewer_charts_html(
    markdown: &str,
    shown: &BTreeSet<Id>,
    charts: &chart::Evidence<'_>,
) -> String {
    let links = ViewerLinks::new(shown);
    markdown::report(markdown, &links, 1, Some(charts))
}

/// Render the checked report and mark its inline observation citations.
pub fn viewer_checked_report_html(
    markdown: &str,
    shown: &BTreeSet<Id>,
    charts: &chart::Evidence<'_>,
    observations: &BTreeSet<Id>,
) -> (String, BTreeSet<Id>) {
    let links = ViewerLinks {
        shown,
        observations: Some(observations),
        cited: Default::default(),
    };
    let html = markdown::report(markdown, &links, 1, Some(charts));
    (html, links.cited.into_inner())
}

/// A lazy viewer read must be for an observation actually cited in the
/// report's inline code. Use the same parsing as the Report screen.
pub fn viewer_has_citation(markdown: &str, observation: Id) -> bool {
    let shown = BTreeSet::from([observation]);
    let links = ViewerLinks {
        shown: &shown,
        observations: Some(&shown),
        cited: Default::default(),
    };
    render(markdown, &links, 1);
    links.cited.into_inner().contains(&observation)
}

/// The report's standing in words: its freshness, its reviews and its open
/// objections, from the records the export shows.
fn standing(input: &ExportInput<'_>, record: &Record) -> String {
    let notes = input.notes;
    let id = record.header.id;
    let mut words = String::new();
    match notes.effective(record).map(|effective| effective.freshness.as_str()) {
        Some("needs_review") => words.push_str(
            "Needs review: a record it cites, or an answer or explanation of the case, changed after it was checked. ",
        ),
        Some("stale") => words.push_str("Stale: what it rests on changed after it was checked. "),
        Some("disputed") => words.push_str("Disputed: an open objection challenges it. "),
        _ => {}
    }
    let shown = |other: &&Record| input.includes(other);
    let reviews: Vec<&Record> = notes
        .naming_subject(Kind::Review, id)
        .iter()
        .copied()
        .filter(shown)
        .filter(|review| review.body["status"].as_str() != Some("superseded"))
        .collect();
    match reviews.last() {
        None if input.caveats(record).is_empty() => words.push_str("Not reviewed."),
        None => words.push_str("No review is shown."),
        Some(review) => {
            let verdict = match review.body["verdict"].as_str() {
                Some("supports") => "supports it",
                Some("objects") => "objects to it",
                Some("inconclusive") => "is inconclusive",
                _ => "is recorded",
            };
            let _ = write!(
                words,
                "Reviewed: <a href=\"{CASE_FILE}#{rev}\"><code>{rev}</code></a> {verdict}",
                rev = review.header.id
            );
            match reviews::freshness_word(notes, review) {
                "current" => words.push('.'),
                word => {
                    let _ = write!(
                        words,
                        ", and that review is {word}: the report changed after it."
                    );
                }
            }
            if reviews.len() > 1 {
                let _ = write!(words, " {} reviews in all.", reviews.len());
            }
        }
    }
    let open: Vec<Id> = notes
        .naming_subject(Kind::Objection, id)
        .iter()
        .copied()
        .filter(shown)
        .filter(|objection| objection.body["status"].as_str() == Some("open"))
        .map(|objection| objection.header.id)
        .collect();
    for objection in open {
        let _ = write!(
            words,
            " Open objection: <a href=\"{CASE_FILE}#{objection}\"><code>{objection}</code></a>."
        );
    }
    words
}

/// What every page says the bundle is.
const COPY: &str = "A read-only copy of one case at one verified snapshot, for one audience. It \
    shows only what that audience may see, cannot resume the investigation, and nothing edited \
    here is recorded.";

const CSS: &str = "body{font:16px/1.5 system-ui,sans-serif;max-width:52rem;margin:1rem auto;padding:0 1rem;color:#1b1b1b;background:#fff}\
nav.top{font-size:.9rem;border-bottom:1px solid #ccc;padding-bottom:.5rem}\
section{border-top:1px solid #ddd;margin-top:2rem}\
.banner{background:#f4f1e8;border:1px solid #d8cfb0;padding:.5rem 1rem}\
.caveat{font-weight:bold}\
pre{overflow-x:auto;background:#f6f6f6;padding:.5rem}\
pre.source span:target{background:#fff3b0}\
pre.source a{color:#777;text-decoration:none}\
table{border-collapse:collapse}td,th{border:1px solid #ccc;padding:.2rem .4rem;vertical-align:top}\
blockquote{border-left:4px solid #ccc;margin-left:0;padding-left:1rem}\
@media (prefers-color-scheme:dark){body{color:#e6e6e6;background:#161616}.banner{background:#2a271d;border-color:#5a5136}pre{background:#222}pre.source span:target{background:#4a4320}}";

/// One HTML page: no script, no external resource, and a policy that loads
/// none. `root` leads from the page to the bundle root.
fn page(title: &str, root: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\">\n\
         <meta name=\"referrer\" content=\"no-referrer\">\n<title>{title}</title>\n<style>{CSS}{figures}</style>\n</head>\n<body>\n\
         <nav class=\"top\"><a href=\"{root}{INDEX_FILE}\">Report</a> \u{b7} <a href=\"{root}{CASE_FILE}\">Records</a> \u{b7} \
         <a href=\"{root}{companion}\">Generated report</a> \u{b7} <a href=\"{root}{manifest}\">Manifest</a></nav>\n\
         {body}</body>\n</html>\n",
        title = escape(title),
        figures = if body.contains("class=\"ig-figure\"") {
            chart::CSS
        } else {
            ""
        },
        companion = super::case_report::FILE,
        manifest = super::MANIFEST_FILE,
    )
}

#[cfg(test)]
mod viewer_tests {
    use super::*;

    #[test]
    fn the_viewer_links_shown_records_and_keeps_markup_inert() {
        let shown: BTreeSet<Id> = ["obs-abc".parse().unwrap()].into();
        let html = viewer_report_html(
            "# T\n\nSee `obs-abc` and `obs-xyz`.\n\n<script>alert(1)</script>\n\n[x](javascript:alert(1)) ![i](a.png) <img src=x onerror=alert(1)>\n",
            &shown,
            1,
        );
        assert!(
            html.contains("<a href=\"#obs-abc\"><code>obs-abc</code></a>"),
            "{html}"
        );
        assert!(!html.contains("href=\"#obs-xyz\""), "{html}");
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("<img"), "{html}");
        assert!(!html.contains("javascript:"), "{html}");
        assert!(html.contains("&lt;script&gt;"), "{html}");
        assert!(html.contains("<h2>"), "{html}");
    }

    #[test]
    fn report_citation_markers_use_original_utf8_offsets_and_only_inline_code() {
        let source = "# Title\r\n\r\n> [!note] α `obs-abc`\r\n\r\n\
            Another τ `obs-abc`, [@obs-abc], {{quote:obs-abc}}, and an unbound `obs-def`.\r\n\
            \r\n```\r\n`obs-abc`\r\n```\r\n";
        let ids: BTreeSet<Id> = ["obs-abc".parse().unwrap()].into();
        let shown: BTreeSet<Id> = ["obs-abc".parse().unwrap(), "obs-def".parse().unwrap()].into();
        let links = ViewerLinks {
            shown: &shown,
            observations: Some(&ids),
            cited: Default::default(),
        };
        let rendered = render(source, &links, 1);
        for (ordinal, ((start, token), line)) in
            source.match_indices("`obs-abc`").zip([3, 5]).enumerate()
        {
            let end = start + token.len();
            let ordinal = ordinal + 1;
            assert!(
                rendered.contains(&format!(
                    "data-report-cite=\"{ordinal}\" data-start=\"{start}\" data-end=\"{end}\" data-line=\"{line}\""
                )),
                "{rendered}"
            );
        }
        assert_eq!(rendered.matches("data-report-cite=").count(), 2);
        assert!(!rendered.contains("href=\"#obs-def\""), "{rendered}");
        assert_eq!(links.cited.into_inner(), ids);
    }

    #[test]
    fn the_check_line_matches_the_banner() {
        let body = serde_json::json!({"snapshot": 12, "warnings": [{}, {}]});
        assert_eq!(
            check_line(&body, true),
            "Report checked at snapshot 12 (pass, 2 warnings). "
        );
        assert_eq!(
            check_line(&body, false),
            "Report checked (pass, 2 warnings). "
        );
    }
}
