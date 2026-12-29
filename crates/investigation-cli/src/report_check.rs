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
//! Every line citation (`` `FILE` line N ``, or a source name written bare
//! with the same words) needs its quote, and the check verifies it
//! (bn-34jv): the fenced block right under its line, or the double-quoted
//! words of its sentence, which must appear in the cited lines, with "…"
//! for a cut. A citation with no quote holds only when a verified quote
//! shows its lines elsewhere in the report, and a plain-text fence with no
//! citation line above it is refused. So is a source name in quote marks
//! before its lines (`"source.txt" line 3`), which is no citation (bn-ady8).
//!
//! The result is refused, pass with warnings, or pass. A refusal is what
//! the report cannot say (an ID that does not resolve or is withheld from
//! the audience, a quote that is not its source, a "Final." the case does
//! not support, an answer or rival left out, a rival named with a state the
//! case contradicts, a self-review called independent, a `report draft`
//! slot). A warning is what a reviewer should weigh (an unmatched caveat, a
//! long quote, a quote of an observation that is not valid and active, an
//! objection or superseded answer left unnamed, a long body, review-status
//! words in the answer section, one of two sources with the same recorded
//! origin discounted there, a live hypothesis under another question that
//! the report does not name). Each problem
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
    absence_gate, answer_hedge,
    classification::{AudiencePolicy, Classifier, Field},
    evidence::ArtifactBody,
    identity::{Id, Kind},
    prose::{code_ranges, inside, quoted_ranges, sentence_ends},
    state::Record,
    unequal_discount,
    wire::{Digest, ErrorCode, Failure},
};
use investigation_render::{
    citation::{EvidenceResolver, unique_source},
    export::{ExportSnapshot, Pin},
};
use investigation_store::{Store, journal::hash_bytes};
use investigation_view::account::{self, ConclusionAccount, Explanation};
use serde_json::{Value, json};

use crate::{
    Global, Output, empty_search,
    export::AudienceArg,
    nothing_found,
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
    /// On a Draft, why a finishing step you could take now is left: STEP=TEXT, once per step, STEP as the check names it.
    #[arg(long = "draft-reason", value_name = "STEP=TEXT")]
    draft_reason: Vec<String>,
}

/// `report check --help` text after the options.
pub(crate) const AFTER_HELP: &str = "\
Checks a report you wrote against the case, without a model: it opens
with its # title (nothing above it, such as a notice from stderr); every
backticked record ID resolves in the case and is visible to the audience;
every quote (a line `FILE` lines A-B (`OBS`): and a fenced text block under
it) equals those source lines byte for byte, inside a passage OBS recorded;
every line citation (`FILE` line N) has its quote: that fenced block, or
\"quoted words\" in its sentence that appear in the cited lines (mark a cut
with ...), or a verified quote of the same lines elsewhere; a ```text block
needs its citation line right above it;
\"Final.\" only when the case is closed and each answer is validated and
current with no open objection; every current conclusion is cited; every
rival explanation is named with the words for its state (\"ruled out\",
\"open\", \"set aside\") in its own sentence; an answer that says nothing was
found has its work in the case and in the text (what a hit would have looked
like, an attempt, a control or why none was possible, what was not covered),
or is called \"inconclusive\"; no self-review is called independent; no draft slot
or ~~~material block is left. Those are refused, each with its report
line and the fix.

Warnings do not refuse: a caveat of a cited conclusion or of its validating
review that no paragraph or list item matches (half of its words of three or
more letters), a quote over 12 lines or 1,200 characters, a quote of an
observation that is not valid and active, an objection or superseded answer
the report does not name, a body over 120 lines before Terms, review-status
words in the Summary or Answer (\"provisional\", \"not yet validated\",
\"pending review\", \"leading answer\"): the status line gives the review
status, and limits go under Limits; there too, a source called
\"unverified\", \"untraced\", \"secondhand\" or \"relayed\" while the answer
rests on another source with the same recorded origin: a limit both share is
one caveat; an item under Limits that discounts one such source and
names only it; a live hypothesis under another question of the case
that the report does not name, which the answer does not address; and a cited
conclusion that says in a part of its statement that a search or test came up
empty (\"no other cause was found\", \"no regression\"), when the case does not
show what that rests on.

A Draft of an unfinished case is refused while next gives a finishing step
you can take now: one problem per step, with the commands that take it.
Take the step, or keep the Draft and say why with --draft-reason STEP=TEXT
(STEP as the problem names it, once per step); the reason is shown in the
status and recorded with the report. The suggested submit command carries
the reasons you checked. A step only someone else can take, such
as another reviewer's review or their answer to an objection, does not count,
and the pass says how many finishing steps next still gives. A reason for a
step you cannot take now (it waits on a reviewer, or was taken since) is
refused as obsolete, not ignored: the refusal says which, and gives one
command that checks again without those reasons and keeps the rest.

It does not check whether each sentence says no more than the records it
cites, or whether testing that found nothing was enough; a review of the
report does. Exit 0 on pass, with or without
warnings; exit 5 when refused, with every problem in error.actual.problems.";

/// One paragraph, list item or heading of the report, outside fences.
struct Unit {
    /// One-based line of its first line.
    line: usize,
    text: String,
    /// The byte offset in `text` where each of its report lines starts,
    /// with that line.
    starts: Vec<(usize, usize)>,
}

impl Unit {
    /// The report line that holds byte `offset` of the unit's text.
    fn line_at(&self, offset: usize) -> usize {
        self.starts
            .iter()
            .rev()
            .find(|(start, _)| *start <= offset)
            .map_or(self.line, |(_, line)| *line)
    }
}

/// The words of a unit that speak of one record, and the unit's first line.
struct Claim {
    line: usize,
    text: String,
}

/// The words of the unit `text` that speak of the explanation `id` at its
/// first mention (bn-384u): its sentence, and when that sentence names other
/// explanations too, the part that belongs to `id`. A state word in another
/// sentence, or beside another explanation, is not `id`'s.
///
/// Mentions joined only by "and", "or" or a comma ("`a` and `b` are ruled
/// out") share their words. Between two explanations the part is cut at the
/// last comma, semicolon or conjunction ("and", "but", "while", "whereas",
/// "yet") of the words between them, or else halfway. A unit that does not
/// name `id` in backticks is returned whole.
fn claim_about(text: &str, id: &str) -> String {
    let code = code_ranges(text);
    let quoted = quoted_ranges(text, &code);
    let ends = sentence_ends(text, &code, &quoted);
    let hypotheses: Vec<(usize, usize, &str)> = code
        .iter()
        .map(|(start, open, close, end)| (*start, *end, text[*open..*close].trim()))
        .filter(|(_, _, name)| record_form(name) && name.starts_with("hyp-"))
        .collect();
    let Some(first) = hypotheses.iter().find(|(_, _, name)| *name == id) else {
        return text.to_owned();
    };
    let sentence_from = ends
        .iter()
        .copied()
        .rev()
        .find(|end| *end <= first.0)
        .unwrap_or(0);
    let sentence_to = ends
        .iter()
        .copied()
        .find(|end| *end > first.0)
        .unwrap_or(text.len());
    // The explanations named in this sentence, grouped: a group is the
    // mentions of one explanation or a plain list of them.
    let mut groups: Vec<Vec<(usize, usize, &str)>> = Vec::new();
    for mention in hypotheses
        .iter()
        .filter(|(start, end, _)| sentence_from <= *start && *end <= sentence_to)
    {
        let joined =
            groups
                .last()
                .and_then(|group| group.last())
                .is_some_and(|(_, previous_end, name)| {
                    *name == mention.2
                        || text[*previous_end..mention.0]
                            .split(|c: char| !c.is_alphanumeric())
                            .all(|word| matches!(word, "" | "and" | "or" | "nor"))
                });
        match groups.last_mut() {
            Some(group) if joined => group.push(*mention),
            _ => groups.push(vec![*mention]),
        }
    }
    let Some(mine) = groups
        .iter()
        .position(|group| group.iter().any(|(start, ..)| *start == first.0))
    else {
        return text[sentence_from..sentence_to].to_owned();
    };
    // Where the words of two neighbouring groups part.
    let cut = |from: usize, to: usize| -> usize {
        let gap = &text[from..to];
        [",", ";", " and ", " but ", " while ", " whereas ", " yet "]
            .iter()
            .filter_map(|word| gap.rfind(word))
            .max()
            .map_or_else(
                || {
                    let mut middle = from + gap.len() / 2;
                    while !text.is_char_boundary(middle) {
                        middle -= 1;
                    }
                    middle
                },
                |at| from + at,
            )
    };
    let from = match mine.checked_sub(1) {
        Some(before) => cut(groups[before].last().map_or(0, |m| m.1), groups[mine][0].0),
        None => sentence_from,
    };
    let mut to = match groups.get(mine + 1) {
        Some(after) => cut(groups[mine].last().map_or(0, |m| m.1), after[0].0),
        None => sentence_to,
    };
    // The last explanation of a sentence also owns the sentences that
    // follow, name no explanation and begin with a state ("Copying the root
    // (`hyp-2pw`). Left open.") or with a word that refers back to it
    // ("`hyp-x` is the rival. It is ruled out.").
    if groups.get(mine + 1).is_none() {
        while let Some(next) = ends.iter().copied().find(|end| *end > to) {
            let words = &text[to..next];
            if hypotheses
                .iter()
                .any(|(start, ..)| to <= *start && *start < next)
                || !(leads_with_state(words) || leads_with_anaphor(words))
            {
                break;
            }
            to = next;
        }
    }
    text[from..to].to_owned()
}

/// Whether a sentence of the words about a confirmed explanation says
/// "ruled out" without saying "confirmed": "It is ruled out." after
/// "`hyp-a` is confirmed." is a contradiction.
fn calls_ruled_out(claim: &str) -> bool {
    let code = code_ranges(claim);
    let quoted = quoted_ranges(claim, &code);
    let mut from = 0;
    sentence_ends(claim, &code, &quoted).into_iter().any(|end| {
        let sentence = &claim[from..end];
        from = end;
        says(sentence, "ruled out") && !says(sentence, "confirmed")
    })
}

/// Whether a sentence begins with a word that refers back to the
/// explanation before it: "It", "This", "That", or "This/That/The
/// explanation/rival/hypothesis".
fn leads_with_anaphor(sentence: &str) -> bool {
    let lower = sentence.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty())
        .take(2)
        .collect();
    matches!(
        words.as_slice(),
        ["it" | "this" | "that", ..] | ["the", "explanation" | "rival" | "hypothesis"]
    )
}

/// Whether a sentence begins with a state word, perhaps denied or led by a
/// verb: "Open.", "Ruled out by this answer.", "Left open.", "Not ruled out."
fn leads_with_state(sentence: &str) -> bool {
    let lower = sentence.to_lowercase();
    let mut rest = lower.trim_start_matches(|c: char| !c.is_alphanumeric());
    while let Some((word, tail)) = rest.split_once(' ') {
        if !matches!(
            word,
            "left" | "stays" | "stay" | "still" | "kept" | "remains" | "not" | "never" | "no"
        ) {
            break;
        }
        rest = tail;
    }
    ["open", "ruled out", "set aside", "confirmed"]
        .iter()
        .any(|state| {
            rest.starts_with(state)
                && !rest[state.len()..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric)
        })
}

/// One backticked record ID.
struct Cite {
    line: usize,
    unit: Option<usize>,
    id: String,
}

/// One line citation (bn-34jv): `` `FILE` line N `` or `` `FILE` lines A–B ``,
/// or a source name the case recorded written bare with the same words.
/// Its quote is a fenced block right under its line, or the double-quoted
/// words of its sentence.
struct LineCite {
    /// The report line where it starts.
    line: usize,
    file: String,
    /// The cited lines: `lines 2 and 3` is two ranges.
    ranges: Vec<(u64, u64)>,
    /// The record IDs that may name its observation: those in the
    /// parenthesis right after the lines, then the other observations its
    /// sentence cites.
    observations: Vec<String>,
    /// The fenced block right under its line.
    fenced: Option<Vec<String>>,
    /// The double-quoted words of its sentence that belong to it.
    inline: Vec<String>,
}

impl LineCite {
    /// The first and last cited line.
    fn span(&self) -> (u64, u64) {
        let start = self.ranges.iter().map(|range| range.0).min().unwrap_or(0);
        let end = self.ranges.iter().map(|range| range.1).max().unwrap_or(0);
        (start, end)
    }

    fn quoted(&self) -> bool {
        self.fenced.is_some() || !self.inline.is_empty()
    }
}

/// A fenced block that is not a `material` block.
struct Fence {
    /// The line of its opening fence.
    line: usize,
    /// Its info string, such as `text`.
    info: String,
    closed: bool,
    body: Vec<String>,
    /// The line right above the opening fence, when it is prose.
    above: Option<usize>,
}

/// One passage an observation recorded, by lines of a named source.
struct Passage {
    observation: String,
    source_id: String,
    /// The source's name, as a citation gives it.
    file: String,
    /// The ID `source read` takes for these lines.
    read_id: String,
    artifact: Option<String>,
    start: u64,
    end: u64,
}

/// Info strings of a fence that holds plain text, as a quote does.
const TEXT_FENCES: [&str; 5] = ["", "text", "txt", "plain", "plaintext"];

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
    /// Every line citation in prose, in report order.
    line_cites: Vec<LineCite>,
    /// Fenced blocks with no line citation right above them.
    loose_fences: Vec<Fence>,
    /// Each source name written in double quotes before `line N`: its
    /// line, what it wrote and the backticked form (bn-ady8).
    quoted_names: Vec<(usize, String, String)>,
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

/// The backticked spans of one line, trimmed.
fn code_spans(line: &str) -> Vec<String> {
    code_ranges(line)
        .into_iter()
        .map(|(_, start, end, _)| line[start..end].trim().to_owned())
        .collect()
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

/// The cited lines after a source's name: `,`, then `line N` or `lines
/// A–B` (an en dash, hyphen, em dash or "to"), then more numbers or ranges
/// after ", " or " and ". The ranges, and the bytes read.
fn cited_lines(rest: &str) -> Option<(Vec<(u64, u64)>, usize)> {
    let number = |text: &str| -> Option<(u64, usize)> {
        let count = text.bytes().take_while(u8::is_ascii_digit).count();
        (count > 0).then(|| text[..count].parse().ok().map(|n| (n, count)))?
    };
    let spaces = |text: &str| text.len() - text.trim_start_matches(' ').len();
    let mut at = usize::from(rest.starts_with(','));
    let gap = spaces(&rest[at..]);
    if gap == 0 {
        return None;
    }
    at += gap;
    let word = rest.get(at..at + 6).unwrap_or_default().to_lowercase();
    let word = if word.starts_with("lines ") {
        6
    } else if word.starts_with("line ") {
        5
    } else {
        return None;
    };
    at += word;
    at += spaces(&rest[at..]);
    let mut ranges = Vec::new();
    loop {
        let (first, used) = number(&rest[at..])?;
        at += used;
        let mut last = first;
        let after = &rest[at..];
        let skipped = spaces(after);
        let dash = ["\u{2013}", "-", "\u{2014}", "to "]
            .into_iter()
            .find(|dash| after[skipped..].starts_with(*dash));
        if let Some(dash) = dash {
            let from = at + skipped + dash.len();
            let from = from + spaces(&rest[from..]);
            if let Some((end, used)) = number(&rest[from..]) {
                last = end;
                at = from + used;
            }
        }
        if first > last {
            return None;
        }
        ranges.push((first, last));
        let more = [", and ", " and ", ", "].into_iter().find(|joint| {
            rest[at..].starts_with(*joint)
                && rest[at + joint.len()..].starts_with(|c: char| c.is_ascii_digit())
        });
        match more {
            Some(joint) => at += joint.len(),
            None => break,
        }
    }
    Some((ranges, at))
}

/// A source name the case recorded, written in double quotes and
/// followed by `line N` or `lines A–B` (bn-ady8): "source.txt" line 3. It
/// is not a line citation, so the check refuses it rather than leave its
/// quote unread. The offset of its opening quote mark, the words as
/// written and the backticked form to write instead.
fn quoted_name_citations(text: &str, names: &[String]) -> Vec<(usize, String, String)> {
    let code = code_ranges(text);
    quoted_ranges(text, &code)
        .into_iter()
        .filter(|(_, open, close, _)| names.iter().any(|name| name == &text[*open..*close]))
        .filter_map(|(start, open, close, end)| {
            let (_, used) = cited_lines(&text[end..])?;
            Some((
                start,
                text[start..end + used].to_owned(),
                format!("`{}`{}", &text[open..close], &text[end..end + used]),
            ))
        })
        .collect()
}

/// A line citation found in a unit's text, before it is placed on a line.
struct Found {
    offset: usize,
    file: String,
    ranges: Vec<(u64, u64)>,
    observations: Vec<String>,
    inline: Vec<String>,
}

/// The line citations of one unit's text (bn-34jv). A citation is a
/// backticked name, or a source name in `names` written bare, followed by
/// `line N` or `lines A–B`, outside quotes. Its quote is the double-quoted
/// words of its sentence: each quote belongs to the nearest citation before
/// it in the sentence, or else the first after it. A quote right after a
/// backticked record ID (`` `hyp-1` "…" ``) is that record's title, not a
/// quote of a source.
fn line_citations(text: &str, names: &[String]) -> Vec<Found> {
    let code = code_ranges(text);
    let quoted = quoted_ranges(text, &code);
    let ends = sentence_ends(text, &code, &quoted);
    let sentence = |at: usize| -> (usize, usize) {
        let end = ends
            .iter()
            .copied()
            .find(|end| *end > at)
            .unwrap_or(text.len());
        let start = ends
            .iter()
            .copied()
            .rev()
            .find(|end| *end <= at)
            .unwrap_or(0);
        (start, end)
    };
    // The offset, file, ranges and end of each citation's lines.
    type Place = (usize, String, Vec<(u64, u64)>, usize);
    let mut places: Vec<Place> = Vec::new();
    for (start, open, close, end) in &code {
        let name = text[*open..*close].trim();
        if name.is_empty() || record_form(name) || inside(&quoted, *start) {
            continue;
        }
        if let Some((ranges, used)) = cited_lines(&text[*end..]) {
            places.push((*start, name.to_owned(), ranges, end + used));
        }
    }
    let mut names: Vec<&String> = names.iter().collect();
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    for name in names {
        for (at, _) in text.match_indices(name.as_str()) {
            let end = at + name.len();
            let bounded =
                |c: Option<char>| c.is_none_or(|c| !(c.is_alphanumeric() || "/_-.`".contains(c)));
            if !bounded(text[..at].chars().next_back())
                || inside(&code, at)
                || inside(&quoted, at)
                || places
                    .iter()
                    .any(|(start, _, _, stop)| *start <= at && at < *stop)
            {
                continue;
            }
            if let Some((ranges, used)) = cited_lines(&text[end..]) {
                places.push((at, name.clone(), ranges, end + used));
            }
        }
    }
    places.sort_by_key(|place| place.0);
    let ids_in = |from: usize, to: usize| -> Vec<String> {
        code.iter()
            .filter(|(start, _, _, end)| from <= *start && *end <= to)
            .map(|(_, open, close, _)| text[*open..*close].trim())
            .filter(|word| record_form(word))
            .map(str::to_owned)
            .collect()
    };
    let mut found: Vec<Found> = places
        .into_iter()
        .map(|(offset, file, ranges, after)| {
            let (from, to) = sentence(offset);
            let rest = &text[after..];
            let paren = rest.len() - rest.trim_start().len();
            let mut observations = if rest.trim_start().starts_with('(') {
                let open = after + paren;
                let close = text[open..].find(')').map_or(to, |close| open + close);
                ids_in(open, close)
            } else {
                Vec::new()
            };
            for id in ids_in(from, to) {
                if id.starts_with("obs-") && !observations.contains(&id) {
                    observations.push(id);
                }
            }
            Found {
                offset,
                file,
                ranges,
                observations,
                inline: Vec::new(),
            }
        })
        .collect();
    for (start, open, close, _) in &quoted {
        let before = text[..*start].trim_end();
        let before = before.strip_suffix(':').unwrap_or(before).trim_end();
        let title = code.iter().any(|(_, inner, inner_end, end)| {
            *end == before.len() && record_form(text[*inner..*inner_end].trim())
        });
        if title {
            continue;
        }
        let (from, to) = sentence(*start);
        let near = found
            .iter()
            .rposition(|cite| from <= cite.offset && cite.offset < *start)
            .or_else(|| {
                found
                    .iter()
                    .position(|cite| *start < cite.offset && cite.offset < to)
            });
        if let Some(cite) = near {
            found[cite].inline.push(text[*open..*close].to_owned());
        }
    }
    found
}

/// Where an inline quote is not the cited lines: the first of its parts,
/// split at an elision ("…" or "..."), that does not appear after the part
/// before it in the lines joined by a space. A full stop, comma, colon,
/// semicolon or mark at the end of a part may be the report's own.
fn inline_mismatch<'q>(quote: &'q str, lines: &[&str]) -> Option<&'q str> {
    let text = lines.join(" ");
    let mut from = 0;
    for part in quote.split('\u{2026}').flat_map(|part| part.split("...")) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let bare = part.trim_end_matches(['.', ',', ';', ':', '!', '?']);
        let at = text[from..]
            .find(part)
            .map(|at| at + part.len())
            .or_else(|| {
                (!bare.is_empty())
                    .then(|| text[from..].find(bare).map(|at| at + bare.len()))
                    .flatten()
            });
        match at {
            Some(at) => from += at,
            None => return Some(part),
        }
    }
    None
}

impl Report {
    #[cfg(test)]
    fn parse(text: &str) -> Self {
        Self::read(text, &[])
    }

    /// Read the report; `names` are the source names the case recorded,
    /// which a line citation may give without backticks.
    fn read(text: &str, names: &[String]) -> Self {
        let lines: Vec<String> = text
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
            .collect();
        let mut units: Vec<Unit> = Vec::new();
        let mut open: Option<usize> = None;
        let mut cites = Vec::new();
        let mut fences = Vec::new();
        let mut material = Vec::new();
        let mut prose_above: Option<usize> = None;
        let mut index = 0;
        while index < lines.len() {
            let line = &lines[index];
            let number = index + 1;
            if let Some(fence) = fence_open(line) {
                let info = line
                    .trim_start()
                    .trim_start_matches(fence.0)
                    .trim()
                    .to_owned();
                let above = prose_above.filter(|above| *above + 1 == number);
                open = None;
                prose_above = None;
                index += 1;
                let mut body = Vec::new();
                while index < lines.len() && !fence_close(&lines[index], fence) {
                    body.push(lines[index].clone());
                    index += 1;
                }
                if info == "material" {
                    material.push((number, (index + 1).min(lines.len())));
                } else {
                    fences.push(Fence {
                        line: number,
                        info,
                        closed: index < lines.len(),
                        body,
                        above,
                    });
                }
                index += 1;
                continue;
            }
            if line.trim().is_empty() || line.trim() == "---" {
                open = None;
                prose_above = None;
                index += 1;
                continue;
            }
            prose_above = Some(number);
            let starts = heading(line) || list_item(line) || open.is_none();
            if starts {
                units.push(Unit {
                    line: number,
                    text: line.trim().to_owned(),
                    starts: vec![(0, number)],
                });
                open = Some(units.len() - 1);
            } else if let Some(unit) = open {
                let unit = &mut units[unit];
                unit.text.push(' ');
                unit.starts.push((unit.text.len(), number));
                unit.text.push_str(line.trim());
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
        }
        let mut line_cites: Vec<LineCite> = units
            .iter()
            .flat_map(|unit| {
                line_citations(&unit.text, names)
                    .into_iter()
                    .map(move |found| LineCite {
                        line: unit.line_at(found.offset),
                        file: found.file,
                        ranges: found.ranges,
                        observations: found.observations,
                        fenced: None,
                        inline: found.inline,
                    })
            })
            .collect();
        let quoted_names = units
            .iter()
            .flat_map(|unit| {
                quoted_name_citations(&unit.text, names)
                    .into_iter()
                    .map(move |(offset, written, form)| (unit.line_at(offset), written, form))
            })
            .collect();
        // A fence right under a line that holds a line citation is the
        // quote of the last citation on that line.
        let mut loose_fences = Vec::new();
        for fence in fences {
            // A figure can illustrate a reading. It is never the required
            // verbatim quote under a line citation.
            if fence.info == "chart" {
                loose_fences.push(fence);
                continue;
            }
            let cite = fence
                .above
                .and_then(|above| line_cites.iter_mut().rev().find(|cite| cite.line == above));
            match cite {
                Some(cite) => cite.fenced = Some(fence.body),
                None => loose_fences.push(fence),
            }
        }
        Self {
            lines,
            units,
            cites,
            line_cites,
            loose_fences,
            quoted_names,
            material,
        }
    }

    /// Where the report first names `id`: the line of its unit and the
    /// words of that unit that speak of it (see [`claim_about`]).
    fn first_claim(&self, id: &str) -> Option<Claim> {
        self.cites
            .iter()
            .find(|cite| cite.id == id)
            .and_then(|cite| cite.unit)
            .map(|unit| &self.units[unit])
            .map(|unit| Claim {
                line: unit.line,
                text: claim_about(&unit.text, id),
            })
    }

    fn cited(&self, id: &str) -> bool {
        self.cites.iter().any(|cite| cite.id == id)
    }

    /// The first line where the prose writes `id` without backticks, as
    /// a whole word, so the check does not read it as a citation
    /// (bn-3vso).
    fn bare(&self, id: &str) -> Option<usize> {
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '-');
        self.units.iter().find_map(|unit| {
            unit.text
                .match_indices(id)
                .find(|(at, _)| {
                    !word(unit.text[..*at].chars().next_back())
                        && !word(unit.text[at + id.len()..].chars().next())
                })
                .map(|(at, _)| unit.line_at(at))
        })
    }

    /// What a refusal or warning about `id` not being cited adds when the
    /// prose writes it without backticks: " Line N writes it without
    /// backticks: write it as `ID`, in backticks, so the check can find
    /// it."
    fn bare_note(&self, id: &str) -> String {
        self.bare(id)
            .map(|line| {
                format!(
                    " Line {line} writes it without backticks: write it as `{id}`, in backticks, so the check can find it."
                )
            })
            .unwrap_or_default()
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

    /// The paragraphs and list items of the answer section, each with the
    /// section's heading as written: a `## Summary` or `## Answer` heading
    /// (with a number or a colon after it) up to the next `#` or `##`
    /// heading.
    fn answer_units(&self) -> Vec<(&Unit, String)> {
        self.section_units(answer_heading)
    }

    /// The same for the `## Limits` section `report draft` writes (bn-3srt).
    fn limits_units(&self) -> Vec<(&Unit, String)> {
        self.section_units(|name| heading_word(name, &["limits"]))
    }

    /// The units under each `#` or `##` heading whose text `wanted` takes.
    fn section_units(&self, wanted: impl Fn(&str) -> bool) -> Vec<(&Unit, String)> {
        let mut units = Vec::new();
        let mut section: Option<String> = None;
        for unit in &self.units {
            if heading(&unit.text) {
                let level = unit.text.chars().take_while(|c| *c == '#').count();
                if level <= 2 {
                    let name = unit.text[level..].trim();
                    section = wanted(name).then(|| name.to_owned());
                }
                continue;
            }
            if let Some(name) = &section {
                units.push((unit, name.clone()));
            }
        }
        units
    }

    /// Each sentence of the answer section with review-status or hedge
    /// words (bn-1s06, bn-2pad): its report line, the section's heading, the
    /// words found and the sentence. The answer section is a `## Summary` or
    /// `## Answer` heading (with a number or a colon after it) up to the
    /// next `#` or `##` heading.
    fn answer_words(&self) -> Vec<FoundWords> {
        let mut found = Vec::new();
        for (unit, name) in self.answer_units() {
            for words in answer_hedge::find(&unit.text) {
                found.push(FoundWords {
                    line: unit.line_at(words.start),
                    section: name.clone(),
                    sentence: shown_sentence(&unit.text[words.start..words.end]),
                    words,
                });
            }
        }
        found
    }
}

/// One sentence of the answer section with status or hedge words.
struct FoundWords {
    line: usize,
    /// The section's heading, as written.
    section: String,
    words: answer_hedge::AnswerWords,
    sentence: String,
}

/// Whether a `#` or `##` heading's text names the answer section: "Summary"
/// or "Answer", alone or followed by a number or a colon, as the grader
/// reads it.
fn answer_heading(name: &str) -> bool {
    heading_word(name, &["answer", "summary"])
}

/// Whether a heading's text is one of `words`, alone or followed by a
/// number or a colon, without regard to case.
fn heading_word(name: &str, words: &[&str]) -> bool {
    let lower = name.to_ascii_lowercase();
    words.iter().any(|word| {
        lower.strip_prefix(word).is_some_and(|rest| {
            let rest = rest
                .trim_start()
                .trim_start_matches(|c: char| c.is_ascii_digit());
            rest.is_empty() || rest.starts_with(':')
        })
    })
}

/// A sentence as a warning shows it: without a list marker, cut at 200
/// characters.
fn shown_sentence(sentence: &str) -> String {
    let trimmed = sentence.trim();
    let trimmed = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "))
        .unwrap_or(trimmed);
    if trimmed.chars().count() <= 200 {
        trimmed.to_owned()
    } else {
        let cut: String = trimmed.chars().take(200).collect();
        format!("{}...", cut.trim_end())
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
/// writes "Draft." and names them. The rule is
/// `investigation_core::final_status`, which the generated reports and the
/// `export` headline read too (bn-i2dd).
pub(crate) use investigation_core::final_status::{FinalBlocker as Blocker, final_blockers};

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

/// Legacy manual quotations need not name an observation in `cited_refs`.
/// Use the checker's parsing to identify authored quotes by source name.
pub(crate) fn quoted_source_names(text: &str, names: &[String]) -> BTreeSet<String> {
    Report::read(text, names)
        .line_cites
        .into_iter()
        .filter(LineCite::quoted)
        .map(|cite| cite.file)
        .collect()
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
pub(crate) use investigation_core::final_status::inactive;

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

/// Whether a unit of the report says `part` of the claim `statement`: it holds
/// at least half of the words `part` adds to the claim. The claim's own words
/// do not count, or "no fault was found in jobs" would also say that other
/// pages than jobs were not covered.
fn said_beside(report: &Report, part: &str, statement: &str) -> bool {
    let claimed = content_words(statement);
    let added: BTreeSet<String> = content_words(part).difference(&claimed).cloned().collect();
    if added.is_empty() {
        return caveat_line(report, part).is_some();
    }
    report.units.iter().any(|unit| {
        let words = content_words(&unit.text);
        added.intersection(&words).count() * 2 >= added.len()
    })
}

/// The refusals of an answer that says nothing was found (bn-qjv7): the case
/// must hold what it rests on, and the report must say it. An answer the
/// report itself calls inconclusive needs neither. `shows` says whether the
/// audience may read a record; what it may not read is not asked for.
fn nothing_found_problems(
    report: &Report,
    state: &investigation_core::state::State,
    record: &Record,
    prefix: &[String],
    shows: &impl Fn(Id) -> bool,
    problems: &mut Vec<Problem>,
) {
    let answer = record.header.id;
    let marked = absence_gate::claims_absence(record);
    if !marked && !nothing_found::unmarked(record) {
        return;
    }
    let id = answer.to_string();
    let said = report.cites.iter().find(|cite| cite.id == id);
    let line = said.map(|cite| cite.line);
    let lacks = if marked {
        nothing_found::lacks(state, record)
    } else {
        vec!["the case does not hold what that rests on".to_owned()]
    };
    if !lacks.is_empty() {
        let inconclusive = report.units.iter().any(|unit| {
            code_ranges(&unit.text)
                .iter()
                .any(|(_, open, close, _)| unit.text[*open..*close].trim() == id)
                && says(&unit.text, "inconclusive")
        });
        if inconclusive {
            return;
        }
        let [assess, _] = nothing_found::commands(prefix, state, record);
        problems.push(Problem {
            line,
            message: format!(
                "{answer} says nothing was found, and it does not show its work, so it reads as inconclusive, not as clean: {}.",
                lacks.join("; ")
            ),
            fix: format!(
                "{}\nOr keep the claim as it is and call it \"inconclusive\" in the sentence that cites `{answer}`. If it was not tested, say \"not tested\" and drop the claim. {}",
                nothing_found::how(prefix, state, record),
                nothing_found::NOT_JUDGED
            ),
            argv: Some(assess),
        });
        return;
    }
    let statement = record.body["statement"].as_str().unwrap_or_default();
    let mut unsaid = Vec::new();
    for claim in absence_gate::absence_claims(state, record) {
        if !shows(claim.record_ref.id) {
            continue;
        }
        let words = |text: &str| said_beside(report, text, statement);
        let basis = &claim.basis;
        if let Some(signal) = basis.expected_signal.as_deref().filter(|text| !words(text)) {
            unsaid.push(format!("what a hit would have looked like: \"{signal}\""));
        }
        for (refs, what) in [
            (&claim.attempts, "an attempt that came back empty"),
            (&claim.controls, "the control, where the test did show it"),
        ] {
            let shown: Vec<String> = refs
                .iter()
                .filter(|reference| shows(reference.id))
                .map(|reference| reference.id.to_string())
                .collect();
            if !shown.is_empty() && !shown.iter().any(|id| report.cited(id)) {
                let named: Vec<String> = shown.iter().map(|id| format!("`{id}`")).collect();
                unsaid.push(format!("{what}, cited as {}", named.join(" or ")));
            }
        }
        if claim.controls.is_empty()
            && let Some(reason) = basis
                .justified_equivalent
                .as_deref()
                .filter(|text| !words(text))
        {
            unsaid.push(format!("why no control was possible: \"{reason}\""));
        }
        if let Some(limit) = basis.detection_limit.as_deref().filter(|text| !words(text)) {
            unsaid.push(format!("what was not covered: \"{limit}\""));
        }
    }
    if !unsaid.is_empty() {
        problems.push(Problem {
            line,
            message: format!(
                "{answer} says nothing was found, and the report does not say what that rests on."
            ),
            fix: format!(
                "Say beside it:\n- {}\n{}",
                unsaid.join("\n- "),
                nothing_found::NOT_JUDGED
            ),
            argv: None,
        });
    }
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
    evaluate(
        store,
        global,
        &args.file,
        args.audience,
        &args.snapshot,
        &args.draft_reason,
    )
    .map(|(output, _)| output)
}

/// The `--draft-reason STEP=TEXT` values as (STEP, TEXT) pairs, in order
/// (bn-3nbw).
fn parse_draft_reasons(given: &[String]) -> Result<Vec<(String, String)>, Failure> {
    let mut reasons: Vec<(String, String)> = Vec::new();
    for value in given {
        let invalid = |message: String| {
            let mut failure = Failure::new(ErrorCode::InvalidInput, message).at("--draft-reason");
            failure.error.actual = Some(json!({"draft_reason": value}));
            failure
        };
        let Some((step, reason)) = value.split_once('=') else {
            return Err(invalid(format!(
                "--draft-reason {value}: give STEP=TEXT, the step as the check names it and why the Draft leaves it."
            )));
        };
        let (step, reason) = (step.trim(), reason.trim());
        if step.is_empty() || reason.is_empty() {
            return Err(invalid(format!(
                "--draft-reason {value}: give STEP=TEXT, with both the step and the reason nonblank."
            )));
        }
        let limit = investigation_core::report_ops::MAX_DRAFT_REASON_CHARS;
        if reason.chars().count() > limit {
            return Err(invalid(format!(
                "--draft-reason {step}: the reason holds at most {limit} characters."
            )));
        }
        if reasons.iter().any(|(seen, _)| seen == step) {
            return Err(invalid(format!(
                "--draft-reason {step} is given twice: give each step one reason."
            )));
        }
        reasons.push((step.to_owned(), reason.to_owned()));
    }
    Ok(reasons)
}

/// A `--draft-reason` whose step the actor cannot take now (bn-18no).
struct Obsolete {
    /// The step as the user gave it.
    step: String,
    /// `waiting` (someone else's turn), `not_pending` (taken, or no such
    /// step) or `ambiguous` (several steps of that kind: name one by key).
    state: &'static str,
}

/// This invocation again, word for word, without the `--draft-reason` of
/// each obsolete step. `None` when an argument is not UTF-8.
fn recheck_argv(obsolete: &[Obsolete]) -> Option<Vec<String>> {
    let words = crate::first_use::invocation_words()?;
    let dropped = |value: &str| {
        let step = value.split_once('=').map_or(value, |(step, _)| step).trim();
        obsolete.iter().any(|each| each.step == step)
    };
    let mut argv = vec![investigation_core::PROGRAM_NAME.to_owned()];
    let mut rest = words.into_iter();
    while let Some(word) = rest.next() {
        if word == "--draft-reason" {
            let Some(value) = rest.next() else {
                argv.push(word);
                break;
            };
            if !dropped(&value) {
                argv.extend([word, value]);
            }
        } else if word.strip_prefix("--draft-reason=").is_some_and(&dropped) {
            continue;
        } else {
            argv.push(word);
        }
    }
    Some(argv)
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
    /// On a Draft, why each finishing step the submitter could take now is
    /// left (bn-3nbw).
    pub(crate) draft_reasons: Vec<investigation_core::report_ops::DraftReason>,
}

/// Run the check. The output is what `report check` prints; `Passed` is
/// there exactly when the check passed.
pub(crate) fn evaluate(
    store: &mut Store,
    global: &Global,
    file: &std::path::Path,
    audience: AudienceArg,
    snapshot: &SnapshotArgs,
    draft_reason: &[String],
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
    let given_reasons = parse_draft_reasons(draft_reason)?;
    // Who acts: a step only the answer's author may take counts for them
    // alone (bn-3nbw). Unknown, no such step counts.
    let actor = crate::selection::read_actor(store.workspace(), global.actor.as_ref(), None)
        .ok()
        .map(|actor| actor.to_string());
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
    let resolver = EvidenceResolver::new(&snapshot, audience);
    let passages_by_id: BTreeMap<_, _> = state
        .records_of_kind(Kind::Observation)
        .filter_map(|record| {
            let evidence = resolver.resolve(record.reference()).ok()?;
            Some((record.header.id, evidence.passages))
        })
        .collect();
    // The names a line citation may give without backticks: the sources
    // the case's observations quote.
    let source_names: Vec<String> = snapshot
        .citations()
        .values()
        .flatten()
        .filter_map(|citation| citation.source.as_ref().map(|source| source.name.clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let report = Report::read(&text, &source_names);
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

    // Bind chart inputs to the same snapshot as the checked prose. Figure
    // references count for freshness but cannot substitute for prose citations.
    use investigation_render::export::web::chart::{Chart, Evidence};
    let chart_evidence = Evidence {
        state,
        case,
        submitted: None,
        visible: &|r| visible(r, Field::Identity) && visible(r, Field::Content),
        text: &|r| retained_text(store, Some(r)),
    };
    let mut chart_refs = BTreeSet::new();
    for block in report.loose_fences.iter().filter(|f| f.info == "chart") {
        let result = if block.closed {
            Chart::parse(&block.body.join("\n"), Some(&chart_evidence))
        } else {
            Err("missing closing fence")
        };
        match result {
            Ok(chart) => chart_refs.extend(chart.references().map(|id| id.to_string())),
            Err(problem) => problems.push(Problem {
                line: Some(block.line),
                message: format!("Chart: {problem}."),
                fix: "Check the chart inputs. See report draft --help for examples.".into(),
                argv: Some(argv(&["report", "draft", "--help"])),
            }),
        }
    }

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
    for id in &chart_refs {
        if seen.insert(id)
            && let Some(record) = of_case(id)
        {
            *by_kind.entry(record.header.id.kind()).or_default() += 1;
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

    // Quotes (bn-34jv): every line citation has a quote the check verifies,
    // fenced under its line or double-quoted in its sentence.
    let mut quote_lines: Vec<String> = Vec::new();
    let mut quotes_checked = 0;
    let mut quotes_ok = 0;
    // The lines of each passage an observation recorded, with its source.
    let recorded: Vec<Passage> = passages_by_id
        .iter()
        .filter(|(id, _)| {
            state
                .current(**id)
                .is_some_and(|record| visible(record, Field::Identity))
        })
        .flat_map(|(id, citations)| {
            citations.iter().filter_map(move |citation| {
                if citation.bytes_state.is_some() {
                    return None;
                }
                let span = citation.lines.as_ref()?;
                let source = citation.source.as_ref()?;
                Some(Passage {
                    observation: id.to_string(),
                    source_id: source.id.clone(),
                    file: source.name.clone(),
                    read_id: citation
                        .read_id
                        .clone()
                        .or_else(|| citation.artifact.clone())
                        .unwrap_or_else(|| source.id.clone()),
                    artifact: citation.artifact.clone(),
                    start: span.start,
                    end: span.end,
                })
            })
        })
        .collect();
    // The observations that recorded `file` lines `start` to `end`.
    let recorded_by = |file: &str, start: u64, end: u64| -> Vec<&Passage> {
        recorded
            .iter()
            .filter(|passage| passage.file == file && passage.start <= start && end <= passage.end)
            .collect()
    };
    // Limit repair suggestions to the audience, independently of what
    // the report author may have seen.
    let sources: Vec<_> = records
        .iter()
        .filter(|(_, record)| {
            record.header.id.kind() == Kind::Source
                && visible(record, Field::Identity)
                && visible(record, Field::Title)
                && visible(record, Field::Content)
        })
        .filter_map(|(id, record)| {
            investigation_render::citation::display_name(record).map(|name| (id.as_str(), name))
        })
        .collect();
    let citation_fix = |cite: &LineCite, wrong_id: Option<&str>| {
        let (start, end) = cite.span();
        let Ok((source, name)) = unique_source(&sources, &cite.file) else {
            let list = argv(&["source", "list"]);
            return (
                format!(
                    "Check the full source name and ID before changing the quote: {}",
                    shown(&list)
                ),
                Some(list),
            );
        };
        let prefix = if name == cite.file {
            String::new()
        } else {
            format!("If you meant `{name}`, use that full name. ")
        };
        let passage = recorded_by(name, start, end)
            .into_iter()
            .filter(|p| {
                p.source_id == source
                    && of_case(&p.observation).is_some_and(|obs| {
                        visible(obs, Field::Content)
                            && obs.body["validity"] == "valid"
                            && !inactive(&obs.body)
                    })
                    && p.artifact.as_deref().and_then(of_case).is_some_and(|art| {
                        visible(art, Field::Identity) && visible(art, Field::Content)
                    })
            })
            .min_by_key(|p| !cite.observations.contains(&p.observation));
        let Some(passage) = passage else {
            return (
                format!(
                    "{prefix}Verify the passage and quote it exactly. If unrecorded, cite the observation ID returned by: observation add CLAIM --source {source} --lines {start}-{end}"
                ),
                None,
            );
        };
        let read = argv(&[
            "source",
            "read",
            &passage.read_id,
            "--lines",
            &format!("{start}-{end}"),
        ]);
        let action = match wrong_id {
            Some(id) => format!("replace `{id}` with `{}`", passage.observation),
            None => format!("cite `{}`", passage.observation),
        };
        let how = if cite.quoted() {
            "Copy the exact words, keeping the comparison and limits"
        } else {
            "Keep the comparison and limits. Use exact words in double quotes in the same sentence or a ```text block directly below (no blank line)"
        };
        (
            format!(
                "{prefix}If it supports the claim, {action}. {how}: {}",
                shown(&read)
            ),
            Some(read),
        )
    };
    // Each quote that matched its bytes: the file and its lines.
    let mut verified: Vec<(String, u64, u64)> = Vec::new();
    let mut verified_blocks: Vec<&Vec<String>> = Vec::new();
    for cite in &report.line_cites {
        if !cite.quoted() {
            continue;
        }
        quotes_checked += 1;
        let (start, end) = cite.span();
        let place = format!("{} {}", cite.file, lines_label(start, end));
        // The observation: the first named one that recorded these lines,
        // or else the first named, whose problem the check gives. A quote
        // that names none is read in a passage some observation recorded.
        let by = recorded_by(&cite.file, start, end);
        let named = cite
            .observations
            .iter()
            .find(|id| by.iter().any(|passage| passage.observation == **id))
            .or_else(|| cite.observations.first());
        let Some(observation_id) = named.or_else(|| by.first().map(|passage| &passage.observation))
        else {
            let (fix, argv) = citation_fix(cite, None);
            problems.push(Problem {
                line: Some(cite.line),
                message: format!(
                    "{place} is quoted, but no observation records these lines under this name."
                ),
                fix,
                argv,
            });
            continue;
        };
        let observation_id = observation_id.as_str();
        let Some(observation) = of_case(observation_id) else {
            // The ID check above refuses it.
            continue;
        };
        if observation.header.id.kind() != Kind::Observation {
            let (fix, argv) = citation_fix(cite, Some(observation_id));
            problems.push(Problem {
                line: Some(cite.line),
                message: format!(
                    "{observation_id} is not an observation, so it records no passage to quote."
                ),
                fix,
                argv,
            });
            continue;
        }
        let passages: Vec<_> = passages_by_id
            .get(&observation.header.id)
            .map(|citations| citations.iter().collect())
            .unwrap_or_default();
        let located: Vec<_> = passages
            .iter()
            .filter(|citation| citation.bytes_state.is_none())
            .filter_map(|citation| citation.lines.map(|span| (citation, span)))
            .collect();
        if located.is_empty() {
            let (fix, argv) = citation_fix(cite, Some(observation_id));
            problems.push(Problem {
                line: Some(cite.line),
                message: format!(
                    "{observation_id} records no line passage, so it cannot be quoted by line."
                ),
                fix,
                argv,
            });
            continue;
        }
        let source_name = located
            .iter()
            .find(|(citation, _)| {
                citation
                    .source
                    .as_ref()
                    .is_some_and(|source| source.name == cite.file)
            })
            .unwrap_or(&located[0])
            .0
            .source
            .as_ref()
            .map(|source| source.name.clone())
            .unwrap_or_default();
        if source_name != cite.file {
            let (fix, argv) = if by.is_empty() {
                let read = argv(&["show", observation_id]);
                (
                    format!("Name the source as the case recorded it: {}", shown(&read)),
                    Some(read),
                )
            } else {
                citation_fix(cite, Some(observation_id))
            };
            problems.push(Problem {
                line: Some(cite.line),
                message: format!(
                    "`{}` is not the source {observation_id} quotes: it recorded `{source_name}`.",
                    cite.file
                ),
                fix,
                argv,
            });
            continue;
        }
        let Some((citation, span)) = located.iter().find(|(citation, span)| {
            citation
                .source
                .as_ref()
                .is_some_and(|source| source.name == cite.file)
                && span.start <= start
                && end <= span.end
        }) else {
            let (fix, argv) = citation_fix(cite, Some(observation_id));
            let spans: Vec<String> = located
                .iter()
                .map(|(_, span)| lines_label(span.start, span.end))
                .collect();
            problems.push(Problem {
                line: Some(cite.line),
                message: format!(
                    "{place} lies outside the passage {observation_id} recorded ({}).",
                    spans.join(", ")
                ),
                fix,
                argv,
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
                line: Some(cite.line),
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
            argv(&["source", "read", &id, "--lines", &format!("{start}-{end}")])
        };
        let Some(text) = text else {
            problems.push(Problem {
                line: Some(cite.line),
                message: format!(
                    "the bytes of {place} are not retained here as text, so the quote cannot be checked."
                ),
                fix: format!("Cite {observation_id} by ID only."),
                argv: None,
            });
            continue;
        };
        let wanted = source_lines(&text, start, end);
        if let Some(block) = &cite.fenced {
            let differs = block
                .iter()
                .zip(&wanted)
                .position(|(written, source)| written != source);
            let fix = format!(
                "Copy the lines exactly, or quote fewer: {}",
                shown(&source_read)
            );
            if let Some(at) = differs {
                let number = start + at as u64;
                problems.push(Problem {
                    line: Some(cite.line),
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
                    line: Some(cite.line),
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
            let chars: usize = block.iter().map(|line| line.chars().count()).sum();
            if block.len() > QUOTE_LINES || chars > QUOTE_CHARS {
                warnings.push(Warning {
                    line: Some(cite.line),
                    message: format!(
                        "the quote of {place} is {} lines and {chars} characters, over {QUOTE_LINES} lines or {QUOTE_CHARS} characters. Quote just the lines that make the point.",
                        block.len()
                    ),
                });
            }
        }
        if let Some(part) = cite
            .inline
            .iter()
            .find_map(|quote| inline_mismatch(quote, &wanted))
        {
            problems.push(Problem {
                line: Some(cite.line),
                message: format!(
                    "the quoted words are not in {place}: \"{}\" is not there, in this order.",
                    short(part)
                ),
                fix: format!(
                    "Copy the words exactly and mark a cut with \"…\", or quote the lines in a ```text block right under the citation: {}",
                    shown(&source_read)
                ),
                argv: Some(source_read),
            });
            continue;
        }
        quotes_ok += 1;
        verified.push((cite.file.clone(), start, end));
        if let Some(block) = &cite.fenced {
            verified_blocks.push(block);
        }
        quote_lines.push(format!(
            "line {}  {place}{} ({observation_id} records {})",
            cite.line,
            if cite.fenced.is_some() {
                ""
            } else {
                ", in the text"
            },
            lines_label(span.start, span.end)
        ));
        let validity = observation.body["validity"].as_str().unwrap_or("unknown");
        if validity != "valid" || inactive(&observation.body) {
            let status = if inactive(&observation.body) {
                observation.body["status"].as_str().unwrap_or("retracted")
            } else {
                validity
            };
            warnings.push(Warning {
                line: Some(cite.line),
                message: format!(
                    "{observation_id} is {status}, not valid and active. Say so where the report quotes it."
                ),
            });
        }
    }
    // A line citation with no quote of its own holds only when a quote
    // the check verified shows the same lines elsewhere in the report.
    for cite in report.line_cites.iter().filter(|cite| !cite.quoted()) {
        let covered = cite.ranges.iter().all(|(start, end)| {
            verified
                .iter()
                .any(|(file, from, to)| *file == cite.file && from <= start && end <= to)
        });
        if covered {
            continue;
        }
        let (start, end) = cite.span();
        let (fix, read) = citation_fix(cite, None);
        problems.push(Problem {
            line: Some(cite.line),
            message: format!(
                "{} {} is cited with no quote, so the check cannot verify it.",
                cite.file,
                lines_label(start, end)
            ),
            fix,
            argv: read,
        });
    }
    // A source name in quote marks before `line N` is not a line citation,
    // so its quote would go unread (bn-ady8).
    for (line, written, form) in &report.quoted_names {
        problems.push(Problem {
            line: Some(*line),
            message: format!(
                "{written} gives the source's name in quote marks, so the check does not read it as a line citation and cannot verify its quote."
            ),
            fix: format!(
                "Write the name in backticks, {form}, with its quote in a ```text block right under its line or in the quoted words of its sentence."
            ),
            argv: None,
        });
    }
    // A fenced block of plain text with no citation line above it, unless
    // it repeats a quote the check verified.
    for fence in &report.loose_fences {
        if !TEXT_FENCES.contains(&fence.info.as_str())
            || verified_blocks.iter().any(|block| **block == fence.body)
            || fence.body.iter().all(|line| line.trim().is_empty())
        {
            continue;
        }
        // The lines it may be, from the passages the case recorded.
        let mut texts: BTreeMap<String, Option<String>> = BTreeMap::new();
        let place = recorded.iter().find_map(|passage| {
            let Passage {
                observation: id,
                file,
                artifact,
                start: from,
                end: to,
                ..
            } = passage;
            let text = texts
                .entry(artifact.clone().unwrap_or_default())
                .or_insert_with(|| {
                    retained_text(
                        store,
                        artifact
                            .as_deref()
                            .and_then(|id| id.parse::<Id>().ok())
                            .and_then(|id| state.current(id)),
                    )
                })
                .as_deref()?;
            let lines = source_lines(text, *from, *to);
            let at = lines.windows(fence.body.len().max(1)).position(|window| {
                window
                    .iter()
                    .zip(&fence.body)
                    .all(|(a, b)| *a == b.as_str())
            })?;
            let first = *from + at as u64;
            let last = first + fence.body.len() as u64 - 1;
            Some(format!("`{file}` {} (`{id}`):", lines_label(first, last)))
        });
        problems.push(Problem {
            line: Some(fence.line),
            message: "a ```text block with no citation line right above it, so the check cannot tell what it quotes.".to_owned(),
            fix: match place {
                Some(place) => format!("Put its citation line right above it: {place}"),
                None => "Copy the source lines exactly, keeping the comparison and limits. Put `FILE` lines A-B (`OBS`): right above the block. For code, give the fence its language, such as ```sh.".to_owned(),
            },
            argv: None,
        });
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
                fix: match report.bare(&id) {
                    Some(_) => report.bare_note(&id).trim_start().to_owned(),
                    None => format!(
                        "Cite it where the report gives the answer: {}",
                        shown(&argv(&["show", &id]))
                    ),
                },
                argv: Some(argv(&["show", &id])),
            });
        }
    }

    // The status line.
    let mut status_words;
    // On a Draft of an unfinished case, the finishing steps `next` gives
    // still to take (bn-1z3i). A Draft is never refused for them.
    let mut remaining: Option<usize> = None;
    // On a Draft, the steps the acting actor could take and left, each with
    // its reason (bn-3nbw).
    let mut draft_reasons: Vec<investigation_core::report_ops::DraftReason> = Vec::new();
    let mut missing_reasons = Vec::new();
    // Those steps for JSON: each with its key, its commands and its reason.
    let mut takeable_values: Vec<Value> = Vec::new();
    // The --draft-reason values the check no longer accepts, and the command
    // that checks again without them (bn-18no).
    let mut obsolete_value: Option<Value> = None;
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
            if final_ && !given_reasons.is_empty() {
                problems.push(Problem {
                    line: None,
                    message:
                        "\"Final.\" with --draft-reason: a reason is for a step a Draft leaves."
                            .to_owned(),
                    fix: "Leave --draft-reason out, or write \"Draft.\".".to_owned(),
                    argv: None,
                });
            }
            if final_ {
                let blockers = final_blockers(state, case, &conclusions);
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
                                    objections
                                        .iter()
                                        .map(Id::to_string)
                                        .collect::<Vec<_>>()
                                        .join(", ")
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
                let mut finishing =
                    investigation_core::finishing::case_finishing_steps(state, case)?;
                crate::review_routes::for_declared_session(
                    &mut finishing,
                    state,
                    snapshot.case().sessions(),
                    global,
                );
                let steps = finishing.steps.len();
                remaining = (steps > 0).then_some(steps);
                // A Draft leaves no step its submitter can take now without
                // saying why (bn-3nbw). A step only someone else can take
                // (another reviewer's review, their answer to an objection)
                // does not count.
                let takeable = finishing.takeable_by(actor.as_deref());
                let key_of = |step: &investigation_core::finishing::FinishingStep| {
                    let kind = step.step;
                    if takeable.iter().filter(|other| other.step == kind).count() == 1 {
                        kind.as_str().to_owned()
                    } else {
                        step.gap_id.clone().unwrap_or_default()
                    }
                };
                let keys: Vec<String> = takeable.iter().map(|step| key_of(step)).collect();
                let mut used = vec![false; given_reasons.len()];
                for (step, key) in takeable.iter().zip(&keys) {
                    let gap_id = step.gap_id.clone().unwrap_or_default();
                    let commands: Vec<Vec<String>> = step
                        .commands_for_taker(actor.as_deref())
                        .iter()
                        .map(|command| {
                            let words: Vec<&str> =
                                command.args.iter().map(String::as_str).collect();
                            argv(&words)
                        })
                        .collect();
                    let matched = given_reasons
                        .iter()
                        .position(|(given, _)| given == key || *given == gap_id);
                    takeable_values.push(json!({
                        "position": step.position,
                        "step": step.step.as_str(),
                        "key": key,
                        "gap_id": gap_id,
                        "summary": step.summary,
                        "argv": commands,
                        "draft_reason": matched.map(|index| &given_reasons[index].1),
                    }));
                    if let Some(index) = matched {
                        used[index] = true;
                        draft_reasons.push(investigation_core::report_ops::DraftReason {
                            step: step.step.as_str().to_owned(),
                            gap_id,
                            reason: given_reasons[index].1.clone(),
                        });
                        continue;
                    }
                    missing_reasons.push(key.clone());
                    let mut fix = format!(
                        "On check and submit use --draft-reason {key}=WHY (replace WHY with a quoted reason), or finish:"
                    );
                    for command in &commands {
                        let _ = write!(fix, "\nRun: {}", shown(command));
                    }
                    problems.push(Problem {
                        line: None,
                        message: format!(
                            "\"Draft.\" but you can take finishing step {} ({key}) now: {}",
                            step.position, step.summary
                        ),
                        fix,
                        argv: commands.into_iter().next(),
                    });
                }
                // A reason whose step is no longer one the actor can take
                // is obsolete (bn-18no): a review was requested, an earlier
                // step was taken. Refused as before, but the refusal says
                // why and gives the check again without the obsolete ones.
                let mut obsolete: Vec<Obsolete> = Vec::new();
                let mut renamed = false;
                for ((given, _), used) in given_reasons.iter().zip(&used) {
                    if *used {
                        continue;
                    }
                    let waiting = finishing.steps.iter().find(|step| {
                        (step.step.as_str() == given || step.gap_id.as_deref() == Some(given))
                            && !takeable.iter().any(|other| std::ptr::eq(*other, *step))
                    });
                    let ambiguous = takeable.iter().any(|step| step.step.as_str() == given);
                    let (state, fix) = if ambiguous {
                        renamed = true;
                        (
                            "ambiguous",
                            format!(
                                "{given} names several steps you can take now: name one by its key, one of: {}.",
                                keys.join(", ")
                            ),
                        )
                    } else if let Some(step) = waiting {
                        let on = if step.gap_status
                            == Some(investigation_core::gap_rules::GapStatus::Deferred)
                        {
                            "a deferral that already records why".to_owned()
                        } else if let Some(first) = step.waits_for {
                            format!("the earlier step {} first", first.as_str())
                        } else {
                            "someone else, such as an external reviewer or the answer to an objection"
                                .to_owned()
                        };
                        (
                            "waiting",
                            format!(
                                "That step ({given}) is now waiting on {on}: there is nothing for you to do on it yet, so it needs no reason. Drop this --draft-reason."
                            ),
                        )
                    } else {
                        (
                            "not_pending",
                            if keys.is_empty() {
                                "That step is not pending any more (it may be taken already), and no step you can take now is left. Drop this --draft-reason.".to_owned()
                            } else {
                                format!(
                                    "That step is not pending any more (it may be taken already). Drop this --draft-reason; the steps you can take now are: {}.",
                                    keys.join(", ")
                                )
                            },
                        )
                    };
                    obsolete.push(Obsolete {
                        step: given.clone(),
                        state,
                    });
                    problems.push(Problem {
                        line: None,
                        message: format!(
                            "--draft-reason {given} names no finishing step you can take now."
                        ),
                        fix,
                        argv: None,
                    });
                }
                // One command for all of them, on the last problem of the
                // group, unless a reason needs renaming rather than dropping.
                if !obsolete.is_empty() {
                    let recheck = recheck_argv(&obsolete).filter(|_| !renamed);
                    if let Some(recheck) = &recheck {
                        let last = problems.len() - 1;
                        let _ = write!(
                            problems[last].fix,
                            "\nTo check again without the obsolete --draft-reason{}, keeping everything else:\nRun: {}",
                            if obsolete.len() == 1 { "" } else { "s" },
                            shown(recheck)
                        );
                        problems[last].argv = Some(recheck.clone());
                    }
                    obsolete_value = Some(json!({
                        "reasons": obsolete
                            .iter()
                            .map(|each| json!({"step": each.step, "state": each.state}))
                            .collect::<Vec<_>>(),
                        "argv": recheck,
                    }));
                }
                status_words = format!(
                    "Draft: {case} is {}",
                    state
                        .current(case)
                        .and_then(|record| record.body["lifecycle"].as_str())
                        .unwrap_or("open")
                );
                if !draft_reasons.is_empty() {
                    let left: Vec<String> = draft_reasons
                        .iter()
                        .map(|given| format!("{} (\"{}\")", given.step, given.reason))
                        .collect();
                    let _ = write!(status_words, "; left with a reason: {}", left.join(", "));
                }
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
    // The questions the cited answers answer, and the explanations their
    // accounts already name or ask for (bn-3n76).
    let mut answered_questions: BTreeSet<String> = BTreeSet::new();
    let mut accounted: BTreeSet<String> = BTreeSet::new();
    for answer in &cited_answers {
        let Some(account) = account_records.account(answer) else {
            continue;
        };
        answered_questions.extend(account.questions.iter().cloned());
        accounted.extend(
            account
                .confirmed
                .iter()
                .map(|explanation| explanation.id.clone()),
        );
        for rival in rivals(&account, &shown_records) {
            accounted.insert(rival.id.clone());
            if !all_rivals.iter().any(|known| known.id == rival.id) {
                all_rivals.push(rival);
            }
        }
        // A confirmed explanation called "ruled out".
        for confirmed in &account.confirmed {
            if let Some(unit) = report.first_claim(&confirmed.id)
                && calls_ruled_out(&unit.text)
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
        nothing_found_problems(
            &report,
            state,
            record,
            &prefix,
            &|id| of_case(&id.to_string()).is_some_and(|r| visible(r, Field::Content)),
            &mut problems,
        );
        // The same in a later part of the statement only warns (bn-28gm).
        if visible(record, Field::Content)
            && let Some(message) = empty_search::warning(&prefix, state, record)
        {
            warnings.push(Warning {
                line: report
                    .cites
                    .iter()
                    .find(|cite| cite.id == *answer)
                    .map(|cite| cite.line),
                message,
            });
        }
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
                        "{id}, an objection to {answer} ({}), is not named. Say what it raised and how it was settled.{}",
                        objection.body["status"].as_str().unwrap_or("open"),
                        report.bare_note(id)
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
        let Some(unit) = report.first_claim(&rival.id) else {
            problems.push(Problem {
                line: None,
                message: format!("{}, {}, is not named.", rival.id, rival.role),
                fix: format!("Name it with \"{words}\".{}", report.bare_note(&rival.id)),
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

    // A live explanation under another question of the case that the
    // report does not name (bn-3n76): the answer does not address it. A
    // warning, not a refusal; the rival rule above covers the answered
    // question. With no answered question known, there is no "other".
    if !answered_questions.is_empty() {
        for (id, record) in &shown_records {
            if record.header.id.kind() != Kind::Hypothesis
                || accounted.contains(id)
                || report.cited(id)
                || !matches!(
                    record.body["lifecycle"].as_str(),
                    Some("proposed" | "active")
                )
            {
                continue;
            }
            let Some(question) = record.body["question_ref"]["id"].as_str() else {
                continue;
            };
            if answered_questions.contains(question) {
                continue;
            }
            warnings.push(Warning {
                line: None,
                message: format!(
                    "{id} (\"{}\"), a live explanation under {question}, is not named. The answer does not address it: {question} is not the question it answers. Name it and say it is open, or reopen the case and settle it.{}",
                    short(record.body["statement"].as_str().unwrap_or_default()),
                    report.bare_note(id)
                ),
            });
        }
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
                        "{} is a self-review in the same session. The same passage mentions {}.",
                        cite.id,
                        if lower.contains("independent") {
                            "\"independent\""
                        } else {
                            "\"in a separate session\""
                        }
                    ),
                    fix: "Write “self-review in the same session”. Omit “independent” and “separate session” here, even in a denial.".to_owned(),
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
                    "{id}, an earlier answer superseded by {}, is not named. Say what it said and what changed it.{}",
                    record.body["successor_ref"]["id"].as_str().unwrap_or("a later one"),
                    report.bare_note(id)
                ),
            });
        }
    }

    // Review status and hedges in the answer (bn-1s06, bn-2pad): the status
    // line gives the review status, and limits go under Limits. A hedge
    // warns only when every cited answer has evidence for it in the case
    // and nothing recorded against it. Never a refusal.
    let cited_records: Vec<&Record> = conclusions
        .iter()
        .filter(|record| cited_answers.contains(&record.header.id.to_string()))
        .copied()
        .collect();
    let footings: Vec<answer_hedge::Footing> = cited_records
        .iter()
        .map(|record| {
            let mut footing =
                answer_hedge::footing(state, case, &record.body, Some(record.header.id));
            // Only what the audience may see is named.
            let shown = |id: &Id| {
                state
                    .current(*id)
                    .is_some_and(|record| visible(record, Field::Identity))
            };
            footing.support.retain(shown);
            footing.affirmed.retain(shown);
            // An answered record is named only when every record its text
            // names may be seen; otherwise it counts against the answer as
            // any other (bn-ohe6).
            footing.answered.retain(|answered| {
                std::iter::once(&answered.assessment)
                    .chain([&answered.hypothesis])
                    .chain(&answered.by)
                    .chain(&answered.evidence)
                    .all(shown)
            });
            footing
        })
        .collect();
    // A footing that rests only on answered assessments warns too, naming
    // them (bn-ohe6).
    let unhedged = (!footings.is_empty() && footings.iter().all(answer_hedge::Footing::warns))
        .then(|| answer_hedge::Footing {
            affirmed: footings
                .iter()
                .flat_map(|footing| footing.affirmed.iter().copied())
                .collect(),
            support: footings
                .iter()
                .flat_map(|footing| footing.support.iter().copied())
                .collect(),
            contrary: footings
                .iter()
                .flat_map(|footing| footing.contrary.iter().copied())
                .collect(),
            answered: footings
                .iter()
                .flat_map(|footing| footing.answered.iter().cloned())
                .collect(),
            ..answer_hedge::Footing::default()
        });
    let answers_named = cited_answers.join(" and ");
    let contradiction = match cited_answers.as_slice() {
        [one] => format!("conclusion amend {one} --contradiction ID --reason TEXT"),
        _ => "conclusion amend CONCL_ID --contradiction ID --reason TEXT".to_owned(),
    };
    for found in report.answer_words() {
        let place = format!("the {}", found.section);
        let at = answer_hedge::Place {
            place: &place,
            status_note: "The status line gives the review status.",
            answers: &answers_named,
            limits: "under Limits",
            contradiction: &contradiction,
        };
        if let Some(message) =
            answer_hedge::message(&at, &found.words, &found.sentence, unhedged.as_ref())
        {
            warnings.push(Warning {
                line: Some(found.line),
                message,
            });
        }
    }

    // An answer that discounts one source for an origin limit another
    // source it rests on shares (bn-3srt). Never a refusal.
    let relied: BTreeSet<Id> = conclusions
        .iter()
        .filter(|record| cited_answers.contains(&record.header.id.to_string()))
        .flat_map(|record| unequal_discount::relied_on(state, &record.body))
        .collect();
    let shown_source = |source: &investigation_core::source_origins::SourceOrigin| {
        state
            .revision(source.source_ref)
            .is_some_and(|record| visible(record, Field::Identity))
    };
    let answer_units = report.answer_units();
    if !answer_units.is_empty() {
        let texts: Vec<&str> = answer_units
            .iter()
            .map(|(unit, _)| unit.text.as_str())
            .collect();
        for found in unequal_discount::find(state, case, &relied, &texts) {
            if !shown_source(&found.discounted) || !found.others.iter().all(shown_source) {
                continue;
            }
            let (unit, section) = &answer_units[found.discount.text];
            warnings.push(Warning {
                line: Some(unit.line_at(found.discount.offset)),
                message: found.message(
                    &format!("the {section}"),
                    "under Limits, and on the conclusion with conclusion amend --add-caveat",
                ),
            });
        }
    }
    // The same in the Limits section, where each paragraph or list item is
    // one caveat: one that names only the discounted source (bn-3srt).
    let limits_units = report.limits_units();
    if !limits_units.is_empty() {
        let texts: Vec<&str> = limits_units
            .iter()
            .map(|(unit, _)| unit.text.as_str())
            .collect();
        for found in unequal_discount::find_in_caveats(state, case, &relied, &texts) {
            if !shown_source(&found.discounted) || !found.others.iter().all(shown_source) {
                continue;
            }
            let (unit, section) = &limits_units[found.discount.text];
            warnings.push(Warning {
                line: Some(unit.line_at(found.discount.offset)),
                message: found.caveat_message(&format!("the {section} item")),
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
    let next_argv = argv(&["next"]);
    // Once every step the actor could take is left with a reason, the
    // reminder that a Draft is right only for steps they cannot take has
    // been answered (bn-1xjf): the line says so instead.
    let all_excused = !takeable_values.is_empty()
        && takeable_values
            .iter()
            .all(|step| !step["draft_reason"].is_null());
    let remaining_line = remaining.map(|steps| {
        format!(
            "Draft: {steps} finishing step{} remain{} ({}); {}",
            if steps == 1 { "" } else { "s" },
            if steps == 1 { "s" } else { "" },
            shown(&next_argv),
            if all_excused {
                "each step you can take now is left with a reason."
            } else {
                "a Draft is right only for steps you cannot take."
            }
        )
    });
    let mut value = json!({
        "file": file_name,
        "case": case.to_string(),
        "snapshot": {"sequence": head.sequence, "head_hash": head_hash},
        "audience": audience.as_str(),
        "verdict": verdict,
        "status": status_words,
        "records": {"cited": distinct, "resolved": resolved},
        "quotes": {"checked": quotes_checked, "match": quotes_ok, "lines": quote_lines},
        "answers": {"current": conclusions.len(), "cited": cited_answers},
        "rivals": {"count": rival_count, "named": rivals_named, "lines": rival_lines},
        "caveats": caveat_lines,
        "history": history_lines,
        "problems": problem_values,
        "warnings": warning_values,
        "body_lines": body,
        "not_checked": NOT_CHECKED,
    });
    if !draft_reasons.is_empty() {
        value["draft_reasons"] = json!(draft_reasons);
    }
    if let Some(obsolete) = obsolete_value {
        value["obsolete_draft_reasons"] = obsolete;
    }
    if let (Some(steps), Some(line)) = (remaining, &remaining_line) {
        value["finishing"] = json!({"remaining": steps, "argv": next_argv, "line": line});
        if !takeable_values.is_empty() {
            value["finishing"]["takeable"] = json!(takeable_values);
        }
    }

    let mut text = String::new();
    if problems.is_empty() {
        let head_line = if warnings.is_empty() {
            "pass".to_owned()
        } else {
            format!("pass with {}", count(warnings.len(), "warning"))
        };
        let _ = writeln!(text, "report check: {head_line}. {where_}");
        let _ = writeln!(text, "  status    {status_words}");
        if let Some(line) = &remaining_line {
            let _ = writeln!(text, "            {line}");
        }
        let _ = writeln!(
            text,
            "  records   {distinct} cited, {resolved} resolve: {}",
            kinds.join(", ")
        );
        let _ = writeln!(
            text,
            "  quotes    {quotes_ok} of {quotes_checked} match their source bytes, inside the passage their observation recorded"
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
        // The actor determines which Draft steps need reasons. Preserve
        // explicit attribution and the exact keys the check accepted.
        let mut submit = prefix.clone();
        if let Some(actor) = &global.actor {
            submit.extend(["--actor".into(), actor.to_string()]);
        }
        if let Some(session) = &global.session {
            submit.extend(["--session".into(), session.to_string()]);
        }
        submit.extend([
            "report".into(),
            "submit".into(),
            file_name.clone(),
            "--audience".into(),
            audience.as_str().into(),
        ]);
        for reason in draft_reason {
            submit.extend(["--draft-reason".into(), reason.clone()]);
        }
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
            draft_reasons,
        };
        return Ok((output, Some(passed)));
    }
    let _ = writeln!(
        text,
        "report check: refused, {}. {where_}",
        count(problems.len(), "problem")
    );
    if !missing_reasons.is_empty() && problems.len() > 1 {
        // Keep the missing keys together, ahead of long citation diagnostics.
        let _ = writeln!(
            text,
            "  Draft steps to finish or explain with --draft-reason: {}",
            missing_reasons.join(", ")
        );
    }
    for problem in &problems {
        let at = problem
            .line
            .map_or_else(|| "-".to_owned(), |line| format!("line {line}"));
        let _ = writeln!(text, "  {at:<8} {}", problem.message);
        for line in problem.fix.lines() {
            let _ = writeln!(text, "           {line}");
        }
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

    /// The citations of a one-unit text: (file, ranges, observations,
    /// inline quotes).
    type Cited = (String, Vec<(u64, u64)>, Vec<String>, Vec<String>);

    fn found(text: &str) -> Vec<Cited> {
        line_citations(text, &["source.txt".to_owned()])
            .into_iter()
            .map(|found| (found.file, found.ranges, found.observations, found.inline))
            .collect()
    }

    #[test]
    fn a_line_citation_reads_its_file_lines_and_observation() {
        let one = |text: &str| found(text).into_iter().next();
        assert_eq!(
            one("`evidence/run-spread.txt` lines 4\u{2013}9 (`obs-ies`):"),
            Some((
                "evidence/run-spread.txt".to_owned(),
                vec![(4, 9)],
                vec!["obs-ies".to_owned()],
                vec![]
            ))
        );
        assert_eq!(
            one("`a.txt` line 5 (`obs-qu9`, unattributed):").map(|f| (f.1, f.2)),
            Some((vec![(5, 5)], vec!["obs-qu9".to_owned()]))
        );
        assert_eq!(
            one("`a.txt` lines 3-4 (`obs-1`):").map(|f| f.1),
            Some(vec![(3, 4)])
        );
        assert_eq!(
            one("(`a.txt`, lines 2 and 3)").map(|f| f.1),
            Some(vec![(2, 2), (3, 3)])
        );
        assert_eq!(
            one("`a.txt` lines 3, 6").map(|f| f.1),
            Some(vec![(3, 3), (6, 6)])
        );
        assert_eq!(
            one("`a.txt` line 2, and the rest").map(|f| f.1),
            Some(vec![(2, 2)])
        );
        assert_eq!(one("`a.txt` lines 5-4 (`obs-1`):"), None);
        assert_eq!(one("`obs-1` line 5"), None);
        assert_eq!(one("See `a.txt`, then line 5."), None);
        // A source name the case recorded counts without backticks.
        assert_eq!(
            one("CSV is on the list (source.txt line 3).").map(|f| (f.0, f.1)),
            Some(("source.txt".to_owned(), vec![(3, 3)]))
        );
        assert_eq!(one("in mysource.txt line 3"), None);
        // Words inside a quote are not a citation.
        assert_eq!(one("`obj-1` \"It ignores source.txt line 4\": open."), None);
    }

    #[test]
    fn a_quote_belongs_to_the_citation_of_its_sentence() {
        let cites = found(
            "Server p99 rose. `source.txt` line 2 (`obs-1`): \"Server-side p99: 220 ms.\" \
             The size \"matched within 3 percent\" (`source.txt` line 8). \
             The lab run (`source.txt` line 3) argues against it.",
        );
        type Quotes = (Vec<(u64, u64)>, Vec<String>);
        let quotes: Vec<Quotes> = cites.into_iter().map(|cite| (cite.1, cite.3)).collect();
        assert_eq!(
            quotes,
            [
                (vec![(2, 2)], vec!["Server-side p99: 220 ms.".to_owned()]),
                (vec![(8, 8)], vec!["matched within 3 percent".to_owned()]),
                (vec![(3, 3)], vec![]),
            ]
        );
        // A record's title after its ID is not a quote of the source; curly
        // quotes are quotes; the observation may be named anywhere in the
        // sentence.
        let cites = found(
            "- `hyp-2k4` \"Option C stays\": ruled out, because the tier costs 144 (`obs-d6n`; \
             `source.txt` line 3: \u{201c}costs 144 per year\u{201d}).",
        );
        assert_eq!(cites.len(), 1);
        assert_eq!(cites[0].2, ["obs-d6n"]);
        assert_eq!(cites[0].3, ["costs 144 per year"]);
    }

    #[test]
    fn an_inline_quote_is_its_lines_with_cuts_marked() {
        let lines = [
            "Hard constraints: run by volunteers;",
            "cost at most 120 per year.",
        ];
        assert_eq!(inline_mismatch("run by volunteers", &lines), None);
        assert_eq!(
            inline_mismatch("Hard constraints: \u{2026} 120 per year", &lines),
            None
        );
        assert_eq!(inline_mismatch("volunteers; cost at most", &lines), None);
        assert_eq!(inline_mismatch("cost at most 120 per year,", &lines), None);
        assert_eq!(
            inline_mismatch("120 per year ... Hard", &lines),
            Some("Hard")
        );
        assert_eq!(
            inline_mismatch("run by a volunteer", &lines),
            Some("run by a volunteer")
        );
    }

    #[test]
    fn a_fence_under_a_citation_is_its_quote() {
        let report = Report::read(
            "# T\n\n`source.txt` lines 2\u{2013}3 (`obs-1`), the control:\n```text\nA\nB\n```\n\nIn `source.txt`:\n\n```text\nC\n```\n\n```sh\nls\n```\n",
            &["source.txt".to_owned()],
        );
        assert_eq!(report.line_cites.len(), 1);
        assert_eq!(
            report.line_cites[0].fenced,
            Some(vec!["A".to_owned(), "B".to_owned()])
        );
        let loose: Vec<(usize, &str)> = report
            .loose_fences
            .iter()
            .map(|fence| (fence.line, fence.info.as_str()))
            .collect();
        assert_eq!(loose, [(11, "text"), (15, "sh")]);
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

    #[test]
    fn a_state_word_belongs_to_the_explanation_of_its_sentence() {
        // bn-384u: two sentences, two explanations, either order.
        let confirmed_first = "The answer confirms `hyp-jqg`. `hyp-3gg` was ruled out.";
        assert!(!says(&claim_about(confirmed_first, "hyp-jqg"), "ruled out"));
        assert!(says(&claim_about(confirmed_first, "hyp-3gg"), "ruled out"));
        let ruled_out_first = "`hyp-3gg` was ruled out. The answer confirms `hyp-jqg`.";
        assert!(says(&claim_about(ruled_out_first, "hyp-3gg"), "ruled out"));
        assert!(!says(&claim_about(ruled_out_first, "hyp-jqg"), "ruled out"));
        assert!(says(&claim_about(ruled_out_first, "hyp-jqg"), "confirms"));
        // A genuine misstatement in the sentence of the explanation stays.
        assert!(says(
            &claim_about("`hyp-a` is open. `hyp-b` is ruled out.", "hyp-b"),
            "ruled out"
        ));
        assert!(!says(
            &claim_about("`hyp-a` is open. `hyp-b` is ruled out.", "hyp-a"),
            "ruled out"
        ));
        // A negation stays with its sentence.
        assert!(!says(
            &claim_about("`hyp-a` is not ruled out. `hyp-b` was.", "hyp-a"),
            "ruled out"
        ));
    }

    #[test]
    fn one_sentence_with_two_explanations_is_cut_between_them() {
        let text = "`hyp-a` is ruled out, but `hyp-b` stays open.";
        assert!(says(&claim_about(text, "hyp-a"), "ruled out"));
        assert!(!says(&claim_about(text, "hyp-a"), "open"));
        assert!(says(&claim_about(text, "hyp-b"), "open"));
        assert!(!says(&claim_about(text, "hyp-b"), "ruled out"));
        let text = "`hyp-a` (open) and `hyp-b` (ruled out) differ.";
        assert!(!says(&claim_about(text, "hyp-a"), "ruled out"));
        assert!(says(&claim_about(text, "hyp-b"), "ruled out"));
        let text = "`hyp-a`: open; `hyp-b`: ruled out";
        assert!(says(&claim_about(text, "hyp-a"), "open"));
        assert!(!says(&claim_about(text, "hyp-a"), "ruled out"));
        // A plain list shares its state.
        let text = "`hyp-a`, `hyp-b` and `hyp-c` are ruled out.";
        for id in ["hyp-a", "hyp-b", "hyp-c"] {
            assert!(says(&claim_about(text, id), "ruled out"), "{id}");
        }
        // Other records in the sentence do not cut it.
        let text = "`hyp-a` is ruled out by `concl-2ho`; `obj-me4` contests this (open).";
        assert!(says(&claim_about(text, "hyp-a"), "ruled out"));
        assert!(says(&claim_about(text, "hyp-a"), "open"));
        // A verbless sentence that begins with a state belongs to the
        // explanation just before it; another sentence does not.
        let text = "- More calls cancelled it (`hyp-a`). Open. `hyp-b`. Ruled out by this answer.";
        assert!(says(&claim_about(text, "hyp-a"), "open"));
        assert!(!says(&claim_about(text, "hyp-a"), "ruled out"));
        assert!(says(&claim_about(text, "hyp-b"), "ruled out"));
        let text = "The answer confirms `hyp-a`. The pool was ruled out.";
        assert!(!says(&claim_about(text, "hyp-a"), "ruled out"));
        let text = "`hyp-a` is the rival. Not ruled out.";
        assert!(!says(&claim_about(text, "hyp-a"), "ruled out"));
        // A sentence that refers back to the explanation belongs to it.
        for text in [
            "`hyp-x` is the rival. It is ruled out.",
            "`hyp-x` is the rival. This explanation is ruled out.",
            "`hyp-x` is the rival. That rival is ruled out.",
            "`hyp-x` is the rival. The explanation is ruled out.",
            "`hyp-x` is the rival. It fits. This is ruled out.",
        ] {
            assert!(says(&claim_about(text, "hyp-x"), "ruled out"), "{text}");
        }
        let text = "`hyp-x` is confirmed. It was not ruled out.";
        assert!(!says(&claim_about(text, "hyp-x"), "ruled out"));
        // It stops at a sentence that names another explanation or begins
        // with anything else.
        let text = "`hyp-a` is open. It fits. `hyp-b` is ruled out. It is open.";
        assert!(!says(&claim_about(text, "hyp-a"), "ruled out"));
        assert!(says(&claim_about(text, "hyp-b"), "ruled out"));
        assert!(says(&claim_about(text, "hyp-b"), "open"));
        let text = "`hyp-a` is the rival. The pool was ruled out.";
        assert!(!says(&claim_about(text, "hyp-a"), "ruled out"));
        // After a sentence of two explanations, it binds to the last only.
        let text = "`hyp-a` is open, and `hyp-b` is the rival. It is ruled out.";
        assert!(!says(&claim_about(text, "hyp-a"), "ruled out"));
        assert!(says(&claim_about(text, "hyp-b"), "ruled out"));
        // A confirmed explanation called "ruled out" in a later sentence.
        assert!(calls_ruled_out("`hyp-a` is confirmed. It is ruled out."));
        assert!(!calls_ruled_out(
            "`hyp-a` is confirmed. It was not ruled out."
        ));
        assert!(!calls_ruled_out(
            "`hyp-a` is confirmed. It is not the pool."
        ));
        assert!(!leads_with_anaphor("Its cost rose."));
        assert!(leads_with_state("**Ruled out by this answer.**"));
        assert!(!leads_with_state("Opened a ticket."));
        // An explanation that is not named leaves the unit whole.
        assert_eq!(claim_about("It is open.", "hyp-a"), "It is open.");
    }
}
