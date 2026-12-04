//! `report check FILE` (ADR 0035, items 3 and 4; bn-1fr8): verify a report
//! an agent wrote against the case. Deterministic, with no model call.
//!
//! The report cites the case in two ways, and both are read:
//! - a record ID in backticks, such as `` (`obs-1bw`) ``: any backticked word
//!   with the form of a record ID (a record prefix, a hyphen, base36);
//! - a quote: a line `` `FILE` lines A–B (`OBS`): `` (or `line A`) and, at
//!   once under it, a fenced block that equals source lines A–B byte for
//!   byte, without their line endings, inside one passage `OBS` recorded
//!   (ADR 0034's [`ObservationBasis::quotes`] through the case's citations).
//!
//! The result is refused, pass with warnings, or pass. A refusal is what
//! the report cannot say (an ID that does not resolve or is withheld from
//! the audience, a quote that is not its source, a "Final." the case does
//! not support, an answer or rival left out, a rival named with a state the
//! case contradicts, a self-review called independent, a `report draft`
//! slot). A warning is what a reviewer should weigh (an unmatched caveat, a
//! long quote, a quote of an observation that is not valid and active, an
//! objection or superseded answer left unnamed, a long body). Each problem
//! names its report line and the fix.
//!
//! [`ObservationBasis::quotes`]: investigation_core::evidence::ObservationBasis::quotes

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::PathBuf,
};

use investigation_core::{
    classification::{AudiencePolicy, Classifier, Field},
    evidence::ArtifactBody,
    freshness::{Freshness, FreshnessIndex},
    identity::{Id, Kind},
    state::{Record, State},
    wire::{Digest, ErrorCode, Failure},
};
use investigation_render::export::{ExportSnapshot, Pin};
use investigation_store::{Store, journal::hash_bytes};
use investigation_view::account::{self, ConclusionAccount, Explanation};
use serde_json::{Value, json};

use crate::{
    Global, Output,
    export::AudienceArg,
    selection::{select_case, workspace_argv},
    snapshot::SnapshotArgs,
};

/// A quote longer than this many lines warns (ADR 0028 item 6's limit).
pub(crate) const QUOTE_LINES: usize = 12;
/// A quote longer than this many characters warns.
pub(crate) const QUOTE_CHARS: usize = 1200;
/// A body longer than this many lines before `Terms` warns.
const BODY_LINES: usize = 120;

/// What the check does not check, stated with every result.
const NOT_CHECKED: &str = "whether each sentence says no more than the records it cites. \
A review of the report checks that.";

#[derive(clap::Args)]
pub(crate) struct Args {
    /// The report to check: a Markdown file the agent wrote.
    #[arg(value_name = "FILE")]
    file: PathBuf,
    /// Who the report is for: a cited record or quoted source withheld from it is refused.
    #[arg(long, value_enum, value_name = "AUDIENCE", default_value = "internal")]
    audience: AudienceArg,
    #[command(flatten)]
    snapshot: SnapshotArgs,
}

/// `report check --help` text after the options.
pub(crate) const AFTER_HELP: &str = "\
Checks a report you wrote against the case, without a model: it opens
with its # title (nothing above it, such as a notice from stderr); every
backticked record ID resolves in the case and is visible to the audience;
every quote (a line `FILE` lines A-B (`OBS`): and a fenced text block under
it) equals those source lines byte for byte, inside a passage OBS recorded;
\"Final.\" only when the case is closed and each answer is validated and
current with no open objection; every current conclusion is cited; every
rival explanation is named with the words for its state (\"ruled out\",
\"open\", \"set aside\"); no self-review is called independent; no draft slot
or ~~~material block is left. Those are refused, each with its report
line and the fix.

Warnings do not refuse: a caveat of a cited conclusion or of its validating
review that no paragraph or list item matches (half of its words of three or
more letters), a quote over 12 lines or 1,200 characters, a quote of an
observation that is not valid and active, an objection or superseded answer
the report does not name, a body over 120 lines before Terms.

It does not check whether each sentence says no more than the records it
cites; a review of the report does. Exit 0 on pass, with or without
warnings; exit 5 when refused, with every problem in error.actual.problems.";

/// One paragraph, list item or heading of the report, outside fences.
struct Unit {
    /// One-based line of its first line.
    line: usize,
    text: String,
}

/// One backticked record ID.
struct Cite {
    line: usize,
    unit: Option<usize>,
    id: String,
}

/// One quote: its citation line and the fenced block under it.
struct Quote {
    line: usize,
    file: String,
    start: u64,
    end: u64,
    observation: String,
    block: Option<Vec<String>>,
}

/// Why the report does not open with a `# ` title.
enum TitleProblem {
    /// No line holds text.
    Empty,
    /// The first line with text, and that text.
    Stray { line: usize, text: String },
}

/// The report, read as lines, units, citations and quotes.
struct Report {
    lines: Vec<String>,
    units: Vec<Unit>,
    cites: Vec<Cite>,
    quotes: Vec<Quote>,
    /// Lines of a quote line with no fenced block under it.
    bare_quotes: Vec<usize>,
    /// The first and last line of each `material` block from `report
    /// draft` (bn-313r).
    material: Vec<(usize, usize)>,
}

/// A fence opening: its character and length.
fn fence_open(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start();
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let length = trimmed.chars().take_while(|c| *c == first).count();
    (length >= 3).then_some((first, length))
}

/// Whether `line` closes a fence opened with `fence`.
fn fence_close(line: &str, fence: (char, usize)) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty()
        && trimmed.chars().all(|c| c == fence.0)
        && trimmed.chars().count() >= fence.1
}

fn heading(line: &str) -> bool {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&hashes) && line[hashes..].starts_with(' ')
}

fn list_item(line: &str) -> bool {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix(['-', '*', '+']) {
        return rest.starts_with(' ');
    }
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && {
        let rest = &trimmed[digits..];
        rest.starts_with(". ") || rest.starts_with(") ")
    }
}

/// The backticked spans of one line: a run of backticks opens a span that
/// the next run of the same length closes.
fn code_spans(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut spans = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] != '`' {
            at += 1;
            continue;
        }
        let length = chars[at..].iter().take_while(|c| **c == '`').count();
        let open = at + length;
        let mut cursor = open;
        let mut closed = None;
        while cursor < chars.len() {
            if chars[cursor] == '`' {
                let run = chars[cursor..].iter().take_while(|c| **c == '`').count();
                if run == length {
                    closed = Some(cursor);
                    break;
                }
                cursor += run;
            } else {
                cursor += 1;
            }
        }
        match closed {
            Some(close) => {
                spans.push(
                    chars[open..close]
                        .iter()
                        .collect::<String>()
                        .trim()
                        .to_owned(),
                );
                at = close + length;
            }
            None => at = open,
        }
    }
    spans
}

/// Whether `word` has the form of a record ID: a record prefix, a hyphen,
/// then base36. Bone IDs (`bn-30cw`) and other words are not.
fn record_form(word: &str) -> bool {
    let Some((prefix, hash)) = word.split_once('-') else {
        return false;
    };
    Kind::from_prefix(prefix).is_some_and(record_kind)
        && !hash.is_empty()
        && hash
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
}

/// Kinds of records a case holds and a report may cite.
fn record_kind(kind: Kind) -> bool {
    !matches!(
        kind,
        Kind::Transaction | Kind::Handle | Kind::Checkpoint | Kind::Import | Kind::Workspace
    )
}

/// A quote line, `` `FILE` lines A–B (`OBS`): `` or `` `FILE` line A (`OBS`): ``.
fn quote_line(line: &str) -> Option<(String, u64, u64, String)> {
    let rest = line.trim().strip_prefix('`')?;
    let (file, rest) = rest.split_once('`')?;
    let rest = rest.trim_start();
    let rest = rest
        .strip_prefix("lines ")
        .or_else(|| rest.strip_prefix("line "))?;
    let digits = |text: &str| -> Option<(u64, usize)> {
        let count = text.chars().take_while(char::is_ascii_digit).count();
        (count > 0).then(|| text[..count].parse().ok().map(|n| (n, count)))?
    };
    let (start, used) = digits(rest)?;
    let mut rest = &rest[used..];
    let mut end = start;
    let trimmed = rest.trim_start();
    if let Some(after) = trimmed
        .strip_prefix('\u{2013}')
        .or_else(|| trimmed.strip_prefix('-'))
    {
        let after = after.trim_start();
        let (last, used) = digits(after)?;
        end = last;
        rest = &after[used..];
    }
    let inner = rest.trim().strip_prefix("(`")?.strip_suffix("`):")?;
    (!file.is_empty() && start <= end && record_form(inner))
        .then(|| (file.to_owned(), start, end, inner.to_owned()))
}

impl Report {
    fn parse(text: &str) -> Self {
        let lines: Vec<String> = text
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
            .collect();
        let mut units: Vec<Unit> = Vec::new();
        let mut open: Option<usize> = None;
        let mut cites = Vec::new();
        let mut quotes = Vec::new();
        let mut bare_quotes = Vec::new();
        let mut material = Vec::new();
        let mut index = 0;
        while index < lines.len() {
            let line = &lines[index];
            let number = index + 1;
            if let Some(fence) = fence_open(line) {
                // A fence no quote line introduced: skip its body.
                let info = line.trim_start().trim_start_matches(fence.0).trim();
                open = None;
                index += 1;
                while index < lines.len() && !fence_close(&lines[index], fence) {
                    index += 1;
                }
                if info == "material" {
                    material.push((number, (index + 1).min(lines.len())));
                }
                index += 1;
                continue;
            }
            if line.trim().is_empty() || line.trim() == "---" {
                open = None;
                index += 1;
                continue;
            }
            let starts = heading(line) || list_item(line) || open.is_none();
            if starts {
                units.push(Unit {
                    line: number,
                    text: line.trim().to_owned(),
                });
                open = Some(units.len() - 1);
            } else if let Some(unit) = open {
                units[unit].text.push(' ');
                units[unit].text.push_str(line.trim());
            }
            if heading(line) {
                open = None;
            }
            for span in code_spans(line) {
                if record_form(&span) {
                    cites.push(Cite {
                        line: number,
                        unit: Some(units.len() - 1),
                        id: span,
                    });
                }
            }
            index += 1;
            if let Some((file, start, end, observation)) = quote_line(line) {
                open = None;
                let fence = lines.get(index).and_then(|next| fence_open(next));
                let block = fence.map(|fence| {
                    let mut body = Vec::new();
                    index += 1;
                    while index < lines.len() && !fence_close(&lines[index], fence) {
                        body.push(lines[index].clone());
                        index += 1;
                    }
                    index += 1;
                    body
                });
                if block.is_none() {
                    bare_quotes.push(number);
                }
                quotes.push(Quote {
                    line: number,
                    file,
                    start,
                    end,
                    observation,
                    block,
                });
            }
        }
        Self {
            lines,
            units,
            cites,
            quotes,
            bare_quotes,
            material,
        }
    }

    /// The first unit that cites `id`.
    fn first_unit(&self, id: &str) -> Option<&Unit> {
        self.cites
            .iter()
            .find(|cite| cite.id == id)
            .and_then(|cite| cite.unit)
            .map(|unit| &self.units[unit])
    }

    fn cited(&self, id: &str) -> bool {
        self.cites.iter().any(|cite| cite.id == id)
    }

    /// The status line: the first line that opens with `**Final.**` or
    /// `**Draft.**`, before the first `## ` heading.
    fn status(&self) -> Option<(usize, bool)> {
        for (index, line) in self.lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("## ") {
                break;
            }
            if trimmed.starts_with("**Final.**") {
                return Some((index + 1, true));
            }
            if trimmed.starts_with("**Draft.**") {
                return Some((index + 1, false));
            }
        }
        None
    }

    /// What is wrong with the opening, when the first non-blank line is not
    /// a `# ` title.
    fn title_problem(&self) -> Option<TitleProblem> {
        let Some((index, line)) = self
            .lines
            .iter()
            .enumerate()
            .find(|(_, line)| !line.trim().is_empty())
        else {
            return Some(TitleProblem::Empty);
        };
        (!line.starts_with("# ")).then(|| TitleProblem::Stray {
            line: index + 1,
            text: line.trim().to_owned(),
        })
    }

    /// Lines before the `Terms` line, or every line.
    fn body_lines(&self) -> usize {
        self.lines
            .iter()
            .position(|line| line.trim_start().starts_with("Terms:"))
            .unwrap_or_else(|| {
                self.lines.len()
                    - usize::from(self.lines.last().is_some_and(|line| line.is_empty()))
            })
    }
}

/// Content words: lowercase words of three or more letters or digits.
fn content_words(text: &str) -> BTreeSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= 3)
        .map(str::to_owned)
        .collect()
}

/// Words that, just before a state word in the same clause, deny it:
/// "not ruled out", "has not yet been ruled out", "never confirmed", "no
/// longer open".
const NEGATIONS: [&str; 5] = ["not", "never", "no", "cannot", "nor"];

/// Whether `text` says `words` as a state: a whole-word match, ignoring
/// case, that no negation in the three words before it, in the same clause,
/// denies. "Not ruled out" does not say "ruled out" (bn-pfa8).
fn says(text: &str, words: &str) -> bool {
    let lower = text.to_lowercase();
    lower.match_indices(words).any(|(at, _)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + words.len()..].chars().next();
        if before.is_some_and(char::is_alphanumeric) || after.is_some_and(char::is_alphanumeric) {
            return false;
        }
        // The clause before the match: back to the last , ; : . ( or dash.
        let clause = lower[..at]
            .rsplit(|c: char| {
                matches!(
                    c,
                    ',' | ';' | ':' | '.' | '(' | ')' | '\u{2013}' | '\u{2014}'
                )
            })
            .next()
            .unwrap_or_default();
        !clause
            .split(|c: char| !(c.is_alphanumeric() || c == '\''))
            .filter(|word| !word.is_empty())
            .rev()
            .take(3)
            .any(|word| NEGATIONS.contains(&word) || word.ends_with("n't"))
    })
}

/// A problem that refuses the report, at a line or for the whole report.
struct Problem {
    line: Option<usize>,
    message: String,
    fix: String,
    argv: Option<Vec<String>>,
}

/// A warning kept with the report.
struct Warning {
    line: Option<usize>,
    message: String,
}

/// The state words a rival needs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RivalState {
    RuledOut,
    Open,
    SetAside,
}

impl RivalState {
    pub(crate) const fn words(self) -> &'static str {
        match self {
            Self::RuledOut => "ruled out",
            Self::Open => "open",
            Self::SetAside => "set aside",
        }
    }
}

pub(crate) struct Rival {
    pub(crate) conclusion: String,
    pub(crate) id: String,
    pub(crate) state: RivalState,
    /// Why the case says so, in a few words.
    pub(crate) why: String,
    /// What it is, for a rival the report leaves out: "a rival that
    /// concl-3ir rules out".
    pub(crate) role: String,
}

/// The rivals of one conclusion (ADR 0035 item 4): the hypotheses of the
/// question it answers that it does not confirm.
pub(crate) fn rivals(account: &ConclusionAccount, records: &[(String, &Record)]) -> Vec<Rival> {
    let concl = &account.conclusion;
    let mut out: Vec<Rival> = Vec::new();
    let mut push = |id: &str, state: RivalState, why: String, role: String| {
        if !out.iter().any(|rival| rival.id == id) {
            out.push(Rival {
                conclusion: concl.clone(),
                id: id.to_owned(),
                state,
                why,
                role,
            });
        }
    };
    for rival in &account.ruled_out {
        push(
            &rival.id,
            RivalState::RuledOut,
            format!("{concl} rules it out"),
            format!("a rival that {concl} rules out"),
        );
    }
    for rival in &account.kept_open {
        push(
            &rival.id,
            RivalState::Open,
            format!("{concl} keeps it open"),
            format!("a rival that {concl} keeps open"),
        );
    }
    for rival in account.unaddressed.iter().chain(&account.named_against) {
        match disposed(rival) {
            Some((state, why)) => {
                let role = format!("a rival of {concl}'s question, {why}");
                push(&rival.id, state, why, role);
            }
            None => push(
                &rival.id,
                RivalState::Open,
                format!("still open; {concl} does not address it"),
                format!("a rival that is still open and that {concl} does not address"),
            ),
        }
    }
    let confirmed: BTreeSet<&str> = account.confirmed.iter().map(|h| h.id.as_str()).collect();
    for (id, record) in records {
        if id.starts_with("hyp-")
            && !confirmed.contains(id.as_str())
            && record.body["question_ref"]["id"]
                .as_str()
                .is_some_and(|question| account.questions.iter().any(|q| q == question))
        {
            match record.body["lifecycle"].as_str() {
                Some("rejected_within_scope") => push(
                    id,
                    RivalState::RuledOut,
                    "ruled out within its scope".to_owned(),
                    format!("a rival of {concl}'s question, ruled out within its scope"),
                ),
                Some("retired") => push(
                    id,
                    RivalState::SetAside,
                    "retired".to_owned(),
                    format!("a rival of {concl}'s question that was retired"),
                ),
                _ => {}
            }
        }
    }
    out
}

/// The state of a rival from its own disposition, when it has one.
fn disposed(rival: &Explanation) -> Option<(RivalState, String)> {
    match rival.lifecycle.as_str() {
        "rejected_within_scope" => Some((
            RivalState::RuledOut,
            "ruled out within its scope".to_owned(),
        )),
        "retired" => Some((RivalState::SetAside, "retired".to_owned())),
        _ => None,
    }
}

/// What stands between the case and a report that says "Final." (ADR 0035
/// item 4): per current conclusion an open objection, a validation that
/// needs review or no validation, then a case that is not closed. Empty
/// when "Final." is true. `report check` refuses each; `report draft`
/// writes "Draft." and names them.
pub(crate) enum Blocker {
    Objection {
        conclusion: Id,
        objections: Vec<String>,
    },
    NeedsReview(Id),
    NotValidated {
        conclusion: Id,
        status: String,
    },
    NotClosed,
}

pub(crate) fn final_blockers(
    state: &State,
    case: Id,
    conclusions: &[&Record],
    records: &[(String, &Record)],
) -> Vec<Blocker> {
    let freshness = FreshnessIndex::build(state, case);
    let mut blockers = Vec::new();
    for record in conclusions {
        let id = record.header.id;
        let objections: Vec<String> = records
            .iter()
            .filter(|(_, record)| record.header.id.kind() == Kind::Objection)
            .filter(|(_, record)| record.body["subject_ref"]["id"] == id.to_string())
            .filter(|(_, record)| record.body["status"] == "open")
            .map(|(id, _)| id.clone())
            .collect();
        let validated = record.body["status"] == "validated";
        let current = freshness
            .get(id)
            .is_none_or(|fresh| fresh.freshness == Freshness::Current && !fresh.needs_review());
        if !objections.is_empty() {
            blockers.push(Blocker::Objection {
                conclusion: id,
                objections,
            });
        } else if validated && !current {
            blockers.push(Blocker::NeedsReview(id));
        } else if !validated {
            blockers.push(Blocker::NotValidated {
                conclusion: id,
                status: record.body["status"]
                    .as_str()
                    .unwrap_or("recorded")
                    .to_owned(),
            });
        }
    }
    let closed = state
        .current(case)
        .and_then(|record| record.body["lifecycle"].as_str())
        == Some("closed");
    if !closed {
        blockers.push(Blocker::NotClosed);
    }
    blockers
}

/// The strict policy of an export audience, as the check and the draft
/// read the case.
pub(crate) fn strict_policy(audience: investigation_render::Audience) -> AudiencePolicy {
    use investigation_core::classification::Audience;
    AudiencePolicy::strict(match audience {
        investigation_render::Audience::Public => Audience::Public,
        investigation_render::Audience::Internal => Audience::Internal,
        investigation_render::Audience::Restricted => Audience::Restricted,
    })
}

/// The retained bytes of an artifact as text, when they are here, match
/// their digest and are UTF-8.
pub(crate) fn retained_text(store: &Store, artifact: Option<&Record>) -> Option<String> {
    artifact
        .and_then(|artifact| serde_json::from_value::<ArtifactBody>(artifact.body.clone()).ok())
        .and_then(|body| body.digest)
        .and_then(|digest| {
            store
                .retained_bytes(&digest)
                .ok()
                .filter(|bytes| hash_bytes(bytes) == digest)
        })
        .and_then(|bytes| String::from_utf8(bytes).ok())
}

/// Lines `start` to `end` (one-based) of `text`, without their line
/// endings, as the check compares a quote with them.
pub(crate) fn source_lines(text: &str, start: u64, end: u64) -> Vec<&str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .skip(
            usize::try_from(start)
                .unwrap_or(usize::MAX)
                .saturating_sub(1),
        )
        .take(usize::try_from(end.saturating_sub(start) + 1).unwrap_or(usize::MAX))
        .collect()
}

/// Whether a conclusion or other record no longer counts.
pub(crate) fn inactive(body: &Value) -> bool {
    body["retracted"] == true
        || matches!(
            body["status"].as_str(),
            Some("retracted" | "withdrawn" | "rejected" | "superseded")
        )
}

pub(crate) fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

/// The first unit whose words hold at least half of `caveat`'s.
fn caveat_line(report: &Report, caveat: &str) -> Option<usize> {
    let wanted = content_words(caveat);
    if wanted.is_empty() {
        return None;
    }
    report
        .units
        .iter()
        .find(|unit| {
            let words = content_words(&unit.text);
            wanted.intersection(&words).count() * 2 >= wanted.len()
        })
        .map(|unit| unit.line)
}

/// A caveat, cut to its first sentence or 80 characters.
fn short(text: &str) -> String {
    let cut: String = text.chars().take(80).collect();
    if cut.len() < text.len() {
        format!("{cut}…")
    } else {
        cut
    }
}

/// The first byte, one-based, where two lines differ.
fn first_difference(written: &str, source: &str) -> usize {
    written
        .bytes()
        .zip(source.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| written.len().min(source.len()))
        + 1
}

fn lines_label(start: u64, end: u64) -> String {
    if start == end {
        format!("line {start}")
    } else {
        format!("lines {start}-{end}")
    }
}

pub(crate) fn run(store: &mut Store, global: &Global, args: Args) -> Result<Output, Failure> {
    evaluate(store, global, &args.file, args.audience, &args.snapshot).map(|(output, _)| output)
}

/// What a passing check found, for `report submit` to record (bn-2gmb).
pub(crate) struct Passed {
    /// The report, byte for byte.
    pub(crate) text: String,
    pub(crate) case: Id,
    /// The journal sequence the check read.
    pub(crate) snapshot: u64,
    pub(crate) audience: investigation_render::Audience,
    /// The status line says "Final.".
    pub(crate) final_: bool,
    /// Every cited record but the case, at the revision the check read.
    pub(crate) cited: Vec<investigation_core::command::RevisionRef>,
    /// Each warning with its report line.
    pub(crate) warnings: Vec<(Option<usize>, String)>,
    /// The case argv prefix the check used.
    pub(crate) prefix: Vec<String>,
}

/// Run the check. The output is what `report check` prints; `Passed` is
/// there exactly when the check passed.
pub(crate) fn evaluate(
    store: &mut Store,
    global: &Global,
    file: &std::path::Path,
    audience: AudienceArg,
    snapshot: &SnapshotArgs,
) -> Result<(Output, Option<Passed>), Failure> {
    struct Args<'a> {
        file: &'a std::path::Path,
        audience: AudienceArg,
        snapshot: &'a SnapshotArgs,
    }
    let args = Args {
        file,
        audience,
        snapshot,
    };
    let bytes = fs::read(args.file).map_err(|error| {
        let mut failure = Failure::new(
            ErrorCode::InvalidInput,
            format!("Could not read the report file: {error}"),
        )
        .at("FILE");
        failure.error.actual = Some(json!({"file": args.file.to_string_lossy()}));
        failure
    })?;
    let text = String::from_utf8(bytes).map_err(|_| {
        Failure::new(
            ErrorCode::InvalidInput,
            "The report file is not UTF-8 text. Write the report as Markdown in UTF-8.",
        )
        .at("FILE")
    })?;
    let case = select_case(store, global.case.as_deref())?;
    let mut prefix = workspace_argv(store.workspace());
    prefix.extend(["--case".into(), case.to_string()]);
    let audience = args.audience.audience();
    let head_hash = args
        .snapshot
        .head_hash
        .as_deref()
        .map(str::parse::<Digest>)
        .transpose()
        .map_err(|error| Failure::new(ErrorCode::InvalidInput, error).at("--head-hash"))?;
    let pin = Pin {
        sequence: args.snapshot.snapshot,
        head_hash,
    };
    let snapshot = ExportSnapshot::read(store, case, &pin)?;
    let state = snapshot.case().state();
    let head = snapshot.case().head().clone();
    let classifier = Classifier::new(snapshot.today().unwrap_or(state));
    let policy = strict_policy(audience);
    let report = Report::parse(&text);
    let file_name = args.file.to_string_lossy().into_owned();
    let report_text = text.clone();

    let argv = |words: &[&str]| -> Vec<String> {
        let mut argv = prefix.clone();
        argv.extend(words.iter().map(|word| (*word).to_owned()));
        argv
    };
    let shown = |argv: &[String]| crate::display_argv(argv);
    let mut problems: Vec<Problem> = Vec::new();
    let mut warnings: Vec<Warning> = Vec::new();

    let records: Vec<(String, &Record)> = state
        .records()
        .filter(|record| record.header.case_id == case)
        .map(|record| (record.header.id.to_string(), record))
        .collect();
    let of_case = |id: &str| -> Option<&Record> {
        let parsed: Id = id.parse().ok()?;
        state
            .current(parsed)
            .filter(|record| record.header.case_id == case || parsed == case)
    };
    let visible = |record: &Record, field: Field| classifier.may_show(record, field, &policy);

    // Every backticked record ID resolves in the case and is visible.
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut by_kind: BTreeMap<Kind, usize> = BTreeMap::new();
    for cite in &report.cites {
        if !seen.insert(&cite.id) {
            continue;
        }
        match of_case(&cite.id) {
            None => problems.push(Problem {
                line: Some(cite.line),
                message: format!("{} does not resolve in {case}.", cite.id),
                fix: format!(
                    "Cite a record of this case, or remove the backticks if it is not a record: {}",
                    shown(&argv(&["search", &cite.id]))
                ),
                argv: Some(argv(&["search", &cite.id])),
            }),
            Some(record) if !visible(record, Field::Identity) => problems.push(Problem {
                line: Some(cite.line),
                message: format!(
                    "{} is withheld from the {} audience.",
                    cite.id,
                    audience.as_str()
                ),
                fix: "Leave it out, or write a separate report for an audience that may see it."
                    .to_owned(),
                argv: None,
            }),
            // The case itself is checked, not counted as a cited record.
            Some(record) if record.header.id.kind() == Kind::Case => {}
            Some(record) => *by_kind.entry(record.header.id.kind()).or_default() += 1,
        }
    }
    let resolved: usize = by_kind.values().sum();

    // The title: a report opens with it (ADR 0035 item 2). A stray first
    // line is most often a command's notice that went into the file with
    // the draft (bn-1fmq).
    match report.title_problem() {
        Some(TitleProblem::Empty) => problems.push(Problem {
            line: None,
            message: "the report is empty.".to_owned(),
            fix: "Write the report from report draft, opening with its \"# \" title.".to_owned(),
            argv: None,
        }),
        Some(TitleProblem::Stray { line, text }) => problems.push(Problem {
            line: Some(line),
            message: format!(
                "the report must open with its \"# \" title, but its first line is \"{}\".",
                short(&text)
            ),
            fix: "Remove the lines above the title, or add one. A command's notice on stderr, \
such as \"Workspace: ./casework (found in the working directory)\", is not part of the report: \
send only stdout to the file (report draft > report.md, without 2>&1)."
                .to_owned(),
            argv: None,
        }),
        None => {}
    }

    // Draft slots.
    for (index, line) in report.lines.iter().enumerate() {
        if line.contains("<!-- write:") {
            problems.push(Problem {
                line: Some(index + 1),
                message: "a slot from report draft is still here.".to_owned(),
                fix: "Write the text it asks for in your own words, and remove the slot."
                    .to_owned(),
                argv: None,
            });
        }
    }

    // Material blocks: notes to choose from, not text.
    for (first, last) in &report.material {
        problems.push(Problem {
            line: Some(*first),
            message: format!(
                "a block of material from report draft is still here (lines {first}-{last})."
            ),
            fix:
                "Say what the reader needs from it in your own words, move a quote you keep out of \
the block as it is, and delete the block."
                    .to_owned(),
            argv: None,
        });
    }

    // Quotes.
    let mut quote_lines: Vec<String> = Vec::new();
    let mut quotes_ok = 0;
    for line in &report.bare_quotes {
        problems.push(Problem {
            line: Some(*line),
            message: "a quote line with no fenced block under it.".to_owned(),
            fix: "Put the quoted lines in a ```text block right under it, or cite the observation by ID only."
                .to_owned(),
            argv: None,
        });
    }
    for quote in &report.quotes {
        let Some(block) = &quote.block else {
            continue;
        };
        let place = format!("{} {}", quote.file, lines_label(quote.start, quote.end));
        let Some(observation) = of_case(&quote.observation) else {
            // The ID check above refuses it.
            continue;
        };
        if observation.header.id.kind() != Kind::Observation {
            problems.push(Problem {
                line: Some(quote.line),
                message: format!(
                    "{} is not an observation, so it records no passage to quote.",
                    quote.observation
                ),
                fix: "Name the observation that recorded these lines.".to_owned(),
                argv: None,
            });
            continue;
        }
        let read = argv(&["show", &quote.observation]);
        let passages: Vec<_> = snapshot
            .citations()
            .get(&observation.header.id)
            .map(|citations| citations.iter().collect())
            .unwrap_or_default();
        let located: Vec<_> = passages
            .iter()
            .filter_map(|citation| citation.lines.map(|span| (citation, span)))
            .collect();
        if located.is_empty() {
            problems.push(Problem {
                line: Some(quote.line),
                message: format!(
                    "{} records no line passage, so it cannot be quoted by line.",
                    quote.observation
                ),
                fix: format!(
                    "Cite it by ID only; the bundle shows its basis: {}",
                    shown(&read)
                ),
                argv: Some(read),
            });
            continue;
        }
        let source_name = located[0]
            .0
            .source
            .as_ref()
            .map(|source| source.name.clone())
            .unwrap_or_default();
        if source_name != quote.file {
            problems.push(Problem {
                line: Some(quote.line),
                message: format!(
                    "`{}` is not the source {} quotes: it recorded `{source_name}`.",
                    quote.file, quote.observation
                ),
                fix: format!("Name the source as the case recorded it: {}", shown(&read)),
                argv: Some(read),
            });
            continue;
        }
        let Some((citation, span)) = located
            .iter()
            .find(|(_, span)| span.start <= quote.start && quote.end <= span.end)
        else {
            let recorded: Vec<String> = located
                .iter()
                .map(|(_, span)| lines_label(span.start, span.end))
                .collect();
            problems.push(Problem {
                line: Some(quote.line),
                message: format!(
                    "{place} lies outside the passage {} recorded ({}).",
                    quote.observation,
                    recorded.join(", ")
                ),
                fix: format!(
                    "Quote lines inside it, or cite the observation that recorded these lines: {}",
                    shown(&read)
                ),
                argv: Some(read),
            });
            continue;
        };
        // The source bytes, for this audience.
        let source_visible = citation
            .source
            .as_ref()
            .and_then(|source| source.id.parse::<Id>().ok())
            .and_then(|id| state.current(id))
            .is_none_or(|source| visible(source, Field::Content));
        let artifact = citation
            .artifact
            .as_deref()
            .and_then(|id| id.parse::<Id>().ok())
            .and_then(|id| state.current(id));
        if !source_visible
            || !visible(observation, Field::Content)
            || artifact.is_some_and(|artifact| !visible(artifact, Field::Content))
        {
            problems.push(Problem {
                line: Some(quote.line),
                message: format!(
                    "{place} comes from a source withheld from the {} audience.",
                    audience.as_str()
                ),
                fix: "Leave the quote out, or write a separate report for an audience that may see it."
                    .to_owned(),
                argv: None,
            });
            continue;
        }
        let text = retained_text(store, artifact);
        let source_read = {
            let id = citation
                .source
                .as_ref()
                .map(|source| source.id.clone())
                .or_else(|| citation.artifact.clone())
                .unwrap_or_default();
            argv(&[
                "source",
                "read",
                &id,
                "--lines",
                &format!("{}-{}", quote.start, quote.end),
            ])
        };
        let Some(text) = text else {
            problems.push(Problem {
                line: Some(quote.line),
                message: format!(
                    "the bytes of {place} are not retained here as text, so the quote cannot be checked."
                ),
                fix: format!("Cite {} by ID only.", quote.observation),
                argv: None,
            });
            continue;
        };
        let wanted = source_lines(&text, quote.start, quote.end);
        let differs = block
            .iter()
            .zip(&wanted)
            .position(|(written, source)| written != source);
        let fix = format!(
            "Copy the lines exactly, or quote fewer: {}",
            shown(&source_read)
        );
        if let Some(at) = differs {
            let number = quote.start + at as u64;
            problems.push(Problem {
                line: Some(quote.line),
                message: format!(
                    "the quote is not {place}: line {number} differs from byte {} on.",
                    first_difference(&block[at], wanted[at])
                ),
                fix,
                argv: Some(source_read),
            });
            continue;
        }
        if block.len() != wanted.len() {
            problems.push(Problem {
                line: Some(quote.line),
                message: format!(
                    "the quote is not {place}: it has {} line(s), and the citation names {}.",
                    block.len(),
                    wanted.len()
                ),
                fix,
                argv: Some(source_read),
            });
            continue;
        }
        quotes_ok += 1;
        quote_lines.push(format!(
            "line {}  {place} ({} records {})",
            quote.line,
            quote.observation,
            lines_label(span.start, span.end)
        ));
        let chars: usize = block.iter().map(|line| line.chars().count()).sum();
        if block.len() > QUOTE_LINES || chars > QUOTE_CHARS {
            warnings.push(Warning {
                line: Some(quote.line),
                message: format!(
                    "the quote of {place} is {} lines and {chars} characters, over {QUOTE_LINES} lines or {QUOTE_CHARS} characters. Quote just the lines that make the point.",
                    block.len()
                ),
            });
        }
        let validity = observation.body["validity"].as_str().unwrap_or("unknown");
        if validity != "valid" || inactive(&observation.body) {
            let status = if inactive(&observation.body) {
                observation.body["status"].as_str().unwrap_or("retracted")
            } else {
                validity
            };
            warnings.push(Warning {
                line: Some(quote.line),
                message: format!(
                    "{} is {status}, not valid and active. Say so where the report quotes it.",
                    quote.observation
                ),
            });
        }
    }

    // Answers: every current conclusion is cited.
    let conclusions: Vec<&Record> = records
        .iter()
        .filter(|(_, record)| record.header.id.kind() == Kind::Conclusion)
        .filter(|(_, record)| !inactive(&record.body))
        .filter(|(_, record)| visible(record, Field::Identity))
        .map(|(_, record)| *record)
        .collect();
    let mut cited_answers = Vec::new();
    for record in &conclusions {
        let id = record.header.id.to_string();
        if report.cited(&id) {
            cited_answers.push(id);
        } else {
            problems.push(Problem {
                line: None,
                message: format!("{id}, a current conclusion of {case}, is not cited."),
                fix: format!(
                    "Cite it where the report gives the answer: {}",
                    shown(&argv(&["show", &id]))
                ),
                argv: Some(argv(&["show", &id])),
            });
        }
    }

    // The status line.
    let status_words;
    match report.status() {
        None => {
            status_words = "none".to_owned();
            problems.push(Problem {
                line: None,
                message: "the report has no status line.".to_owned(),
                fix: format!(
                    "Open it with \"**Final.**\" or \"**Draft.**\", the case ID `{case}` and each answer's conclusion ID."
                ),
                argv: None,
            });
        }
        Some((line, final_)) => {
            for cite in report.cites.iter().filter(|cite| cite.line == line) {
                if cite.id.starts_with("case-") && cite.id != case.to_string() {
                    problems.push(Problem {
                        line: Some(line),
                        message: format!("the status line names {}, but this is {case}.", cite.id),
                        fix: format!(
                            "Name {case}, or check the report against its own case with --case {}.",
                            cite.id
                        ),
                        argv: None,
                    });
                }
            }
            if final_ {
                let blockers = final_blockers(state, case, &conclusions, &records);
                for blocker in &blockers {
                    let next = argv(&["next"]);
                    let (message, fix, fix_argv) = match blocker {
                        Blocker::Objection {
                            conclusion,
                            objections,
                        } => {
                            let list =
                                argv(&["objection", "list", "--under", &conclusion.to_string()]);
                            (
                                format!(
                                    "\"Final.\" but {conclusion} has an open objection ({}).",
                                    objections.join(", ")
                                ),
                                format!(
                                    "Write \"Draft.\", or settle {}: {}",
                                    objections[0],
                                    shown(&list)
                                ),
                                list,
                            )
                        }
                        Blocker::NeedsReview(conclusion) => (
                            format!("\"Final.\" but {conclusion} is validated and needs review."),
                            format!("Write \"Draft.\", or finish it: {}", shown(&next)),
                            next,
                        ),
                        Blocker::NotValidated { conclusion, status } => (
                            format!("\"Final.\" but {conclusion} is {status}, not validated."),
                            format!("Write \"Draft.\", or finish it: {}", shown(&next)),
                            next,
                        ),
                        // After the answers' own problems: one problem per
                        // line, and an open objection or an unvalidated
                        // answer says more.
                        Blocker::NotClosed => (
                            format!("\"Final.\" but {case} is not closed."),
                            format!("Write \"Draft.\", or finish the case: {}", shown(&next)),
                            next,
                        ),
                    };
                    problems.push(Problem {
                        line: Some(line),
                        message,
                        fix,
                        argv: Some(fix_argv),
                    });
                }
                status_words = if blockers.is_empty() {
                    let fine: Vec<String> = conclusions
                        .iter()
                        .map(|record| record.header.id.to_string())
                        .collect();
                    format!(
                        "Final: {case} is closed and {} {} validated and current",
                        fine.join(", "),
                        if fine.len() == 1 { "is" } else { "are" }
                    )
                } else {
                    "Final: refused".to_owned()
                };
            } else {
                status_words = format!(
                    "Draft: {case} is {}",
                    state
                        .current(case)
                        .and_then(|record| record.body["lifecycle"].as_str())
                        .unwrap_or("open")
                );
            }
        }
    }

    // Rivals, caveats and history of each cited current conclusion.
    let account_records =
        account::Records::new(records.iter().map(|(id, record)| account::Record {
            id,
            revision: record.header.revision.0,
            body: &record.body,
            visible: classifier.may_show(record, Field::Title, &policy),
        }));
    let mut rival_lines = Vec::new();
    let mut rival_count = 0;
    let mut rivals_named = 0;
    let mut caveat_lines = Vec::new();
    let mut history_lines = Vec::new();
    let mut all_rivals: Vec<Rival> = Vec::new();
    // A rival withheld from the audience is not asked for: the report
    // could not cite it.
    let shown_records: Vec<(String, &Record)> = records
        .iter()
        .filter(|(_, record)| visible(record, Field::Identity))
        .map(|(id, record)| (id.clone(), *record))
        .collect();
    for answer in &cited_answers {
        let Some(account) = account_records.account(answer) else {
            continue;
        };
        for rival in rivals(&account, &shown_records) {
            if !all_rivals.iter().any(|known| known.id == rival.id) {
                all_rivals.push(rival);
            }
        }
        // A confirmed explanation called "ruled out".
        for confirmed in &account.confirmed {
            if let Some(unit) = report.first_unit(&confirmed.id)
                && says(&unit.text, "ruled out")
                && !says(&unit.text, "confirmed")
            {
                problems.push(Problem {
                    line: Some(unit.line),
                    message: format!(
                        "{} is called \"ruled out\", but {answer} confirms it.",
                        confirmed.id
                    ),
                    fix: "Say that the answer confirms it, or change the answer first.".to_owned(),
                    argv: None,
                });
            }
        }
        // Caveats of the answer and of the review that validated it.
        let record = of_case(answer).expect("a cited current conclusion resolves");
        let caveats = strings(&record.body["caveats"]);
        let found: Vec<usize> = caveats
            .iter()
            .filter_map(|caveat| caveat_line(&report, caveat))
            .collect();
        for caveat in &caveats {
            if caveat_line(&report, caveat).is_none() {
                warnings.push(Warning {
                    line: None,
                    message: format!(
                        "a caveat of {answer} is not found in the text: \"{}\"",
                        short(caveat)
                    ),
                });
            }
        }
        if !caveats.is_empty() {
            caveat_lines.push(format!(
                "{} of {} caveats of {answer} found{}",
                found.len(),
                caveats.len(),
                lines_list(&found)
            ));
        }
        let review = record.body["review_ref"]["id"].as_str().and_then(&of_case);
        if let Some(review) = review {
            let review_id = review.header.id.to_string();
            let caveats = strings(&review.body["caveats"]);
            let mut found = Vec::new();
            let mut missing = Vec::new();
            for (index, caveat) in caveats.iter().enumerate() {
                match caveat_line(&report, caveat) {
                    Some(line) => found.push(line),
                    None => missing.push(format!(
                        "{review_id} caveat {}: \"{}\"",
                        index + 1,
                        short(caveat)
                    )),
                }
            }
            if !caveats.is_empty() {
                caveat_lines.push(format!(
                    "{} of {} caveats of the validating review {review_id} found{}",
                    found.len(),
                    caveats.len(),
                    lines_list(&found)
                ));
            }
            for missing in missing {
                warnings.push(Warning {
                    line: None,
                    message: format!(
                        "a caveat of the validating review is not found in the text: {missing}"
                    ),
                });
            }
        }
        // History: objections to the answer, earlier reviews of it.
        let subject = |record: &Record| record.body["subject_ref"]["id"] == answer.as_str();
        let objections: Vec<&(String, &Record)> = records
            .iter()
            .filter(|(_, record)| record.header.id.kind() == Kind::Objection && subject(record))
            .collect();
        for (id, objection) in &objections {
            if !report.cited(id) {
                warnings.push(Warning {
                    line: None,
                    message: format!(
                        "{id}, an objection to {answer} ({}), is not named. Say what it raised and how it was settled.",
                        objection.body["status"].as_str().unwrap_or("open")
                    ),
                });
            }
        }
        let validating = record.body["review_ref"]["id"].as_str().unwrap_or_default();
        let earlier: Vec<&String> = records
            .iter()
            .filter(|(id, record)| {
                record.header.id.kind() == Kind::Review && subject(record) && id != validating
            })
            .map(|(id, _)| id)
            .collect();
        if !objections.is_empty() || !earlier.is_empty() {
            let named: Vec<String> = objections
                .iter()
                .filter(|(id, _)| report.cited(id))
                .map(|(id, record)| {
                    format!("{id}, {}", record.body["status"].as_str().unwrap_or("open"))
                })
                .collect();
            history_lines.push(format!(
                "{} of {} objection(s) on {answer} cited{}; {} of {} earlier review(s) cited",
                named.len(),
                objections.len(),
                if named.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", named.join("; "))
                },
                earlier.iter().filter(|id| report.cited(id)).count(),
                earlier.len()
            ));
        }
    }
    // Open objections to the conclusion that rules a rival out, or to the
    // rival itself: they contest the ruling, and the report names them
    // beside the case's words (bn-pfa8).
    let contesting = |conclusion: &str, rival: &str| -> Vec<String> {
        records
            .iter()
            .filter(|(_, record)| record.header.id.kind() == Kind::Objection)
            .filter(|(_, record)| record.body["status"] == "open")
            .filter(|(_, record)| {
                let subject = &record.body["subject_ref"]["id"];
                *subject == conclusion || *subject == rival
            })
            .filter(|(_, record)| visible(record, Field::Identity))
            .map(|(id, _)| id.clone())
            .collect()
    };
    for rival in &all_rivals {
        rival_count += 1;
        let words = rival.state.words();
        let Some(unit) = report.first_unit(&rival.id) else {
            problems.push(Problem {
                line: None,
                message: format!("{}, {}, is not named.", rival.id, rival.role),
                fix: format!("Name it with \"{words}\"."),
                argv: None,
            });
            continue;
        };
        let has = |words: &str| says(&unit.text, words);
        // A unit that says the rival's state words names it with its
        // state; "confirmed" there may be about the answer's own
        // explanation.
        let ok = has(words);
        if ok {
            rivals_named += 1;
            let said = phrase(&unit.text, words);
            rival_lines.push(format!(
                "line {}  {} \"{said}\" ({})",
                unit.line, rival.id, rival.why
            ));
            continue;
        }
        // The state word the text uses instead, if any.
        let called = ["confirmed", "ruled out", "set aside", "open"]
            .into_iter()
            .find(|word| *word != words && has(word));
        let (message, fix, argv_fix) = match (called, rival.state) {
            (Some(word), RivalState::Open) => {
                let amend = argv(&[
                    "conclusion",
                    "amend",
                    &rival.conclusion,
                    "--rules-out",
                    &rival.id,
                    "--reason",
                    "TEXT",
                ]);
                (
                    format!(
                        "{} is called \"{word}\", but {} does not rule it out and it is still open.",
                        rival.id, rival.conclusion
                    ),
                    format!("Say \"open\", or record the ruling: {}", shown(&amend)),
                    Some(amend),
                )
            }
            (Some(word), _) => (
                format!(
                    "{} is called \"{word}\", but the case says {}.",
                    rival.id, rival.why
                ),
                format!("Say \"{words}\"."),
                None,
            ),
            (_, RivalState::RuledOut) if !contesting(&rival.conclusion, &rival.id).is_empty() => {
                let objections = contesting(&rival.conclusion, &rival.id);
                let named: Vec<String> = objections.iter().map(|id| format!("`{id}`")).collect();
                let list = argv(&["objection", "list", "--under", &rival.conclusion]);
                (
                    format!(
                        "{} is {}; the case says {}, and {} {} it (open).",
                        rival.id,
                        called.map_or_else(
                            || "named without its state".to_owned(),
                            |word| format!("called \"{word}\"")
                        ),
                        rival.why,
                        objections.join(", "),
                        if objections.len() == 1 {
                            "contests"
                        } else {
                            "contest"
                        }
                    ),
                    format!(
                        "Keep the case's words and name the objection, for example: \"`{}` is ruled out by `{}`; {} {} this (open)\". \
To say something else, change the case first (settle the objection, or amend or reopen the answer): {}",
                        rival.id,
                        rival.conclusion,
                        named.join(", "),
                        if objections.len() == 1 {
                            "contests"
                        } else {
                            "contest"
                        },
                        shown(&list)
                    ),
                    Some(list),
                )
            }
            (None, _) => (
                format!(
                    "{} is named without its state; the case says {}.",
                    rival.id, rival.why
                ),
                format!("Say \"{words}\" where it is first named."),
                None,
            ),
        };
        problems.push(Problem {
            line: Some(unit.line),
            message,
            fix,
            argv: argv_fix,
        });
    }

    // A self-review called independent.
    for unit in &report.units {
        let lower = unit.text.to_lowercase();
        if !lower.contains("independent") && !lower.contains("separate session") {
            continue;
        }
        for cite in report.cites.iter().filter(|cite| {
            cite.unit
                .is_some_and(|at| report.units[at].line == unit.line)
        }) {
            let Some(review) = of_case(&cite.id).filter(|r| r.header.id.kind() == Kind::Review)
            else {
                continue;
            };
            if review.body["context_isolation"] == "same_session_self_review" {
                problems.push(Problem {
                    line: Some(unit.line),
                    message: format!(
                        "{} is a self-review in the same session, but the text calls it {}.",
                        cite.id,
                        if lower.contains("independent") {
                            "\"independent\""
                        } else {
                            "\"in a separate session\""
                        }
                    ),
                    fix: "Call it a self-review in the same session.".to_owned(),
                    argv: None,
                });
            }
        }
    }

    // Superseded answers the report does not name.
    for (id, record) in &records {
        if record.header.id.kind() == Kind::Conclusion
            && record.body["status"] == "superseded"
            && visible(record, Field::Identity)
            && !report.cited(id)
        {
            warnings.push(Warning {
                line: None,
                message: format!(
                    "{id}, an earlier answer superseded by {}, is not named. Say what it said and what changed it.",
                    record.body["successor_ref"]["id"].as_str().unwrap_or("a later one")
                ),
            });
        }
    }

    // A long body.
    let body = report.body_lines();
    if body > BODY_LINES {
        warnings.push(Warning {
            line: None,
            message: format!(
                "the body is {body} lines before Terms, over {BODY_LINES}. Keep just enough evidence to make each point; the bundle holds the rest."
            ),
        });
    }

    // One problem per report line, the first found: fixing it may change
    // what else the line needs. Problems of the whole report all stay.
    let mut lines_seen = BTreeSet::new();
    problems.retain(|problem| problem.line.is_none_or(|line| lines_seen.insert(line)));
    problems.sort_by_key(|problem| problem.line.unwrap_or(usize::MAX));
    let head_hash = head.head_hash.to_string();
    let short_hash: String = head_hash.chars().take(19).collect();
    let where_ = format!(
        "{case} at snapshot {} (head {short_hash}...), audience {}",
        head.sequence,
        audience.as_str()
    );
    let verdict = if !problems.is_empty() {
        "refused"
    } else if warnings.is_empty() {
        "pass"
    } else {
        "pass_with_warnings"
    };
    let kinds: Vec<String> = by_kind
        .iter()
        .map(|(kind, count)| format!("{count} {}", kind_words(*kind, *count)))
        .collect();
    let distinct = seen.iter().filter(|id| !id.starts_with("case-")).count();
    let problem_values: Vec<Value> = problems
        .iter()
        .map(|problem| {
            json!({
                "line": problem.line,
                "problem": problem.message,
                "fix": problem.fix,
                "argv": problem.argv,
            })
        })
        .collect();
    let warning_values: Vec<Value> = warnings
        .iter()
        .map(|warning| json!({"line": warning.line, "warning": warning.message}))
        .collect();
    let value = json!({
        "file": file_name,
        "case": case.to_string(),
        "snapshot": {"sequence": head.sequence, "head_hash": head_hash},
        "audience": audience.as_str(),
        "verdict": verdict,
        "status": status_words,
        "records": {"cited": distinct, "resolved": resolved},
        "quotes": {"checked": report.quotes.len(), "match": quotes_ok, "lines": quote_lines},
        "answers": {"current": conclusions.len(), "cited": cited_answers},
        "rivals": {"count": rival_count, "named": rivals_named, "lines": rival_lines},
        "caveats": caveat_lines,
        "history": history_lines,
        "problems": problem_values,
        "warnings": warning_values,
        "body_lines": body,
        "not_checked": NOT_CHECKED,
    });

    let mut text = String::new();
    if problems.is_empty() {
        let head_line = if warnings.is_empty() {
            "pass".to_owned()
        } else {
            format!("pass with {}", count(warnings.len(), "warning"))
        };
        let _ = writeln!(text, "report check: {head_line}. {where_}");
        let _ = writeln!(text, "  status    {status_words}");
        let _ = writeln!(
            text,
            "  records   {distinct} cited, {resolved} resolve: {}",
            kinds.join(", ")
        );
        let _ = writeln!(
            text,
            "  quotes    {quotes_ok} of {} match their source bytes, inside the passage their observation recorded",
            report.quotes.len()
        );
        for line in &quote_lines {
            let _ = writeln!(text, "              {line}");
        }
        let _ = writeln!(
            text,
            "  answers   {} of {} current conclusion(s) cited: {}",
            cited_answers.len(),
            conclusions.len(),
            cited_answers.join(", ")
        );
        let _ = writeln!(
            text,
            "  rivals    {rivals_named} of {rival_count} named with their state"
        );
        for line in &rival_lines {
            let _ = writeln!(text, "              {line}");
        }
        for (index, line) in caveat_lines.iter().enumerate() {
            let label = if index == 0 { "caveats" } else { "" };
            let _ = writeln!(text, "  {label:<9} {line}");
        }
        for (index, line) in history_lines.iter().enumerate() {
            let label = if index == 0 { "history" } else { "" };
            let _ = writeln!(text, "  {label:<9} {line}");
        }
        for (index, warning) in warnings.iter().enumerate() {
            let label = if index == 0 { "warnings" } else { "" };
            let at = warning
                .line
                .map(|line| format!("line {line}: "))
                .unwrap_or_default();
            let _ = writeln!(text, "  {label:<9} {at}{}", warning.message);
        }
        let _ = writeln!(text, "  not checked: {NOT_CHECKED}");
        // Record the report (bn-2gmb), then hand it over in the bundle that
        // shows it first, with every record beside it (bn-3jki).
        let submit = argv(&[
            "report",
            "submit",
            &file_name,
            "--audience",
            audience.as_str(),
        ]);
        let export = argv(&["export", "--kind", "web", "--audience", audience.as_str()]);
        let _ = write!(
            text,
            "next: record it: {}; then hand over the case with it: {}",
            shown(&submit),
            shown(&export)
        );
        let mut output = Output::success("report_check", value, text);
        output.set_field(
            "next",
            json!([
                {"kind": "local_write", "argv": submit},
                {"kind": "local_read", "argv": export},
            ]),
        );
        let cited = seen
            .iter()
            .filter_map(|id| of_case(id))
            .filter(|record| record.header.id.kind() != Kind::Case)
            .map(Record::reference)
            .collect();
        let passed = Passed {
            text: report_text,
            case,
            snapshot: head.sequence,
            audience,
            final_: report.status().is_some_and(|(_, final_)| final_),
            cited,
            warnings: warnings
                .iter()
                .map(|warning| (warning.line, warning.message.clone()))
                .collect(),
            prefix,
        };
        return Ok((output, Some(passed)));
    }
    let _ = writeln!(
        text,
        "report check: refused, {}. {where_}",
        count(problems.len(), "problem")
    );
    for problem in &problems {
        let at = problem
            .line
            .map_or_else(|| "-".to_owned(), |line| format!("line {line}"));
        let _ = writeln!(text, "  {at:<8} {}", problem.message);
        let _ = writeln!(text, "           {}", problem.fix);
    }
    for warning in &warnings {
        let at = warning
            .line
            .map(|line| format!("line {line}: "))
            .unwrap_or_default();
        let _ = writeln!(text, "  warning  {at}{}", warning.message);
    }
    let _ = write!(
        text,
        "Fix each problem and run report check again. Not checked: {NOT_CHECKED}"
    );
    let mut failure = Failure::new(
        ErrorCode::GateFailed,
        format!(
            "report check refused {file_name}: {} problem(s).",
            problems.len()
        ),
    )
    .at("FILE");
    failure.error.actual = Some(value);
    Ok((Output::refusal_with_text(failure, text), None))
}

/// `1 problem`, `4 problems`.
fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// `(lines 62, 60, 52)`, or nothing.
fn lines_list(lines: &[usize]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = lines.iter().map(ToString::to_string).collect();
    format!(" (lines {})", lines.join(", "))
}

/// The words of `text` that say `words`, with their case as written, and
/// the word before them when it is part of the phrase ("Left open",
/// "stays open").
fn phrase(text: &str, words: &str) -> String {
    let lower = text.to_lowercase();
    let Some(at) = lower.find(words) else {
        return words.to_owned();
    };
    let end = at + words.len();
    let before = text[..at].trim_end();
    let previous = before
        .rsplit(|c: char| !c.is_alphanumeric())
        .next()
        .filter(|word| !word.is_empty() && words == "open")
        .filter(|word| {
            matches!(
                word.to_lowercase().as_str(),
                "left" | "stays" | "still" | "kept" | "remains" | "stay" | "keep" | "leave"
            )
        });
    match previous {
        Some(word) => format!("{word} {}", &text[at..end]),
        None => text[at..end].to_owned(),
    }
}

fn kind_words(kind: Kind, count: usize) -> String {
    let one = match kind {
        Kind::Case => "case",
        Kind::Question => "question",
        Kind::Source => "source",
        Kind::Artifact => "artifact",
        Kind::Observation => "observation",
        Kind::Hypothesis => "hypothesis",
        Kind::Assumption => "assumption",
        Kind::Option => "option",
        Kind::Criterion => "criterion",
        Kind::Comparison => "comparison",
        Kind::Assessment => "assessment",
        Kind::Conclusion => "conclusion",
        Kind::Decision => "decision",
        Kind::Review => "review",
        Kind::Objection => "objection",
        Kind::Annotation => "note",
        Kind::Retrospective => "retrospective",
        Kind::Inquiry => "inquiry",
        Kind::Run => "run",
        _ => "record",
    };
    if count == 1 {
        one.to_owned()
    } else if one == "hypothesis" {
        "hypotheses".to_owned()
    } else if one == "criterion" {
        "criteria".to_owned()
    } else if one == "inquiry" {
        "inquiries".to_owned()
    } else {
        format!("{one}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quote_line_reads_its_file_lines_and_observation() {
        assert_eq!(
            quote_line("`evidence/run-spread.txt` lines 4\u{2013}9 (`obs-ies`):"),
            Some((
                "evidence/run-spread.txt".to_owned(),
                4,
                9,
                "obs-ies".to_owned()
            ))
        );
        assert_eq!(
            quote_line("`a.txt` line 5 (`obs-qu9`):"),
            Some(("a.txt".to_owned(), 5, 5, "obs-qu9".to_owned()))
        );
        assert_eq!(
            quote_line("`a.txt` lines 3-4 (`obs-1`):").map(|q| q.2),
            Some(4)
        );
        assert_eq!(quote_line("`a.txt` lines 5-4 (`obs-1`):"), None);
        assert_eq!(quote_line("`a.txt` line 5 (`bn-30cw`):"), None);
        assert_eq!(quote_line("See `a.txt` line 5."), None);
    }

    #[test]
    fn only_backticked_record_ids_are_citations() {
        let report = Report::parse(
            "# T\n\nWe fixed it (bn-30cw, `bn-30cw`). See `obs-1bw` and `case/index.html`.\n\n```text\n`obs-zz9`\n```\n",
        );
        let ids: Vec<&str> = report.cites.iter().map(|cite| cite.id.as_str()).collect();
        assert_eq!(ids, ["obs-1bw"]);
        assert_eq!(report.cites[0].line, 3);
    }

    #[test]
    fn units_are_paragraphs_list_items_and_headings() {
        let report =
            Report::parse("# Title\n\nOne line\nand two.\n\n- item `hyp-1`\n  goes on\n- next\n");
        let texts: Vec<(usize, &str)> = report
            .units
            .iter()
            .map(|unit| (unit.line, unit.text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                (1, "# Title"),
                (3, "One line and two."),
                (6, "- item `hyp-1` goes on"),
                (8, "- next"),
            ]
        );
    }

    #[test]
    fn a_caveat_matches_a_unit_with_half_its_content_words() {
        let caveat = "Model calls and input per call are not independent: each call re-sends the conversation so far.";
        // 3 of its 14 distinct words: calls, are, the.
        let report = Report::parse("- The calls are linked.\n");
        assert_eq!(caveat_line(&report, caveat), None);
        // 9 of 14: each, call, sends, the, conversation, far, calls, and, are.
        let report = Report::parse(
            "Intro.\n\n- Each call sends the conversation so far again, so calls and tokens are linked.\n",
        );
        assert_eq!(caveat_line(&report, caveat), Some(3));
    }

    #[test]
    fn a_report_opens_with_its_title() {
        assert!(
            Report::parse("\n# T\n\n**Draft.** x\n")
                .title_problem()
                .is_none()
        );
        assert!(matches!(
            Report::parse(" \n\n").title_problem(),
            Some(TitleProblem::Empty)
        ));
        let stray = Report::parse("Workspace: ./casework (found in the working directory)\n# T\n")
            .title_problem();
        assert!(matches!(
            stray,
            Some(TitleProblem::Stray { line: 1, ref text })
                if text.starts_with("Workspace: ./casework")
        ));
        // A second-level heading first is not a title.
        assert!(Report::parse("## Summary\n").title_problem().is_some());
    }

    #[test]
    fn a_denied_state_word_does_not_say_the_state() {
        assert!(says(
            "`hyp-1ca` is ruled out by `concl-2ho`; `obj-me4` contests this (open).",
            "ruled out"
        ));
        assert!(!says("`hyp-1ca` is weakened, not ruled out.", "ruled out"));
        assert!(!says("It has not yet been ruled out.", "ruled out"));
        assert!(!says("It isn't ruled out.", "ruled out"));
        assert!(!says("It is no longer open.", "open"));
        // A negation in an earlier clause does not deny it.
        assert!(says("The fix was not tested, so it stays open.", "open"));
        assert!(says(
            "Not the cause: ruled out by this answer.",
            "ruled out"
        ));
        // One plain use is enough.
        assert!(says(
            "Not ruled out at first; later ruled out by `concl-1`.",
            "ruled out"
        ));
        assert!(says("**Ruled out by this answer.**", "ruled out"));
    }

    #[test]
    fn state_words_are_whole_words_in_any_case() {
        assert!(says("Left open. The fix", "open"));
        assert!(!says("It was reopened", "open"));
        assert!(says("**Ruled out by this answer.**", "ruled out"));
        assert_eq!(
            phrase("- **X (`hyp-2pw`).** Left open. The", "open"),
            "Left open"
        );
        assert_eq!(
            phrase("This explanation stays open (`hyp-3f4`).", "open"),
            "stays open"
        );
        assert_eq!(phrase("Ruled out. The two", "ruled out"), "Ruled out");
    }
}
