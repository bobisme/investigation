//! The citation of one Observation, as every read surface shows it: the
//! source by its file name, the lines (or bytes) its quote occupies, the
//! exact recorded quote and the state the core recorded for it (bn-1sob).
//!
//! The facts are gathered once, from the verified records and the retained
//! bytes, by `investigation_render::citation`; this module only words them,
//! so a report, `explain`, `show`, the brief and the web viewer cite the
//! same evidence the same way:
//!
//! - Markdown (reports): `` `pool.log` lines 1–2 (quote verified) ``
//! - text (`show`, `explain`, the brief): `"pool.log" lines 1-2 (quote verified)`
//! - prose (the web viewer): `pool.log`, `lines 1–2`, `quote verified`
//!
//! Rules every form keeps:
//!
//! - One citation names one quote. Citations are never merged, even when
//!   two quotes sit on adjacent lines of one file.
//! - A span is printed only where the facts locate it: lines for text, the
//!   byte range for a source without usable line structure (binary bytes,
//!   or a line too long to read by line number).
//! - A source read from standard input is named "standard input" with its
//!   source ID; two sources with the same name are told apart by their IDs.
//! - A source the reader may not see is never named; the citation says "the
//!   cited source".
//! - Every state other than `verified` is said in plain words; withdrawn or
//!   unavailable bytes are said too, beside the span that was recorded.

use serde::{Deserialize, Serialize};

/// A one-based, inclusive line span, or a zero-based byte span whose end is
/// exclusive (the `byte_range` selector's own terms).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: u64,
    pub end: u64,
}

/// How a citation names its source.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceName {
    /// The display name: the file name the source was added under, already
    /// made safe for display (local absolute paths elided).
    pub name: String,
    /// The source ID, shown when `standard_input` or `disambiguate` is set.
    pub id: String,
    /// The bytes were read from standard input: named "standard input".
    #[serde(default, skip_serializing_if = "is_false")]
    pub standard_input: bool,
    /// Another source of the case has the same name.
    #[serde(default, skip_serializing_if = "is_false")]
    pub disambiguate: bool,
}

/// Whether the cited bytes can still be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BytesState {
    /// The source or artifact was withdrawn from evidentiary use; its bytes
    /// are kept but `source read` refuses them.
    Withdrawn,
    /// The bytes are not retained here, or no longer match their digest.
    Unavailable,
}

/// The selector an Observation recorded, as the core validated it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selector {
    /// The selector type, such as `whole` or `text_lines`.
    #[serde(rename = "type")]
    pub kind: String,
    /// The validation the core recorded, such as `verified`.
    pub validation: String,
    /// The JSON pointer a `json_pointer` selector names: the place it cites
    /// in a JSON source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointer: Option<String>,
}

/// The citation of one Observation. Its JSON is the `citation` object of
/// `show` and `explain`; the brief prints a subset ([`Self::brief_value`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    /// The source, or `None` when the reader may not see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceName>,
    /// The cited artifact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
    /// The ID `source read` takes to print these lines: the source when it
    /// reads as the cited text, otherwise the artifact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_id: Option<String>,
    /// One-based, inclusive lines of the quote (or of a line selector).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Span>,
    /// Zero-based bytes, end exclusive, for a source without usable lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<Span>,
    /// Why no span is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines_unavailable: Option<String>,
    /// The exact recorded quote: untrusted evidence, shown as data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    /// The quote state the core recorded, such as `verified`.
    pub quote_state: String,
    /// The recorded selector and its validation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<Selector>,
    /// Set when the cited bytes can no longer be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_state: Option<BytesState>,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(value: &bool) -> bool {
    !*value
}

/// Which surface a citation is worded for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// A report: the name as inline code, an en dash in a range.
    Markdown,
    /// Terminal text (`show`, `explain`, the brief): the name in double
    /// quotes, a hyphen in a range, as `--lines` takes it.
    Text,
    /// A page that lays the parts out itself: the bare name, an en dash.
    Prose,
}

impl Style {
    const fn dash(self) -> char {
        match self {
            Self::Text => '-',
            Self::Markdown | Self::Prose => '\u{2013}',
        }
    }
}

/// The title `start --attach` gives the source it ingests. No one chose
/// it, so a citation names the file alone (bn-1ela).
pub const ATTACHMENT_TITLE: &str = "Initial attachment";

/// The name a source identity gives a file. Ingest records a source's
/// identity as `TITLE / PATH`; it names its file once when the path is the
/// title or ends with it (bn-wp1b): `vendor.txt / vendor.txt` reads
/// `vendor.txt`, `app.log / b/app.log` reads `b/app.log`. The title
/// `start --attach` gives is dropped (bn-1ela): `Initial attachment /
/// pool.log` reads `pool.log`. A title someone chose is kept whole. Two
/// sources that end up with one name are told apart by ID where cited.
pub fn source_name(identity: &str) -> &str {
    match identity.split_once(" / ") {
        Some((title, path))
            if title == ATTACHMENT_TITLE
                || path == title
                || path
                    .strip_suffix(title)
                    .is_some_and(|parent| parent.ends_with('/')) =>
        {
            path
        }
        _ => identity,
    }
}

/// Inline code that no text can close early: the fence is one backtick
/// longer than the longest run inside.
fn code(text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(longest + 1);
    let pad = if longest > 0 { " " } else { "" };
    format!("{fence}{pad}{text}{pad}{fence}")
}

/// Text in double quotes with `"` and `\` escaped and line breaks shown as
/// `\n`, as the text form quotes authored text.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A quote state in plain words.
pub fn quote_words(state: &str) -> &'static str {
    match state {
        "verified" => "quote verified",
        "unverified" => "quote not checked against the source",
        "ambiguous" => "quote found more than once in the source",
        "not_found" => "quote not found in the source",
        "unavailable" => "quote could not be checked against the source",
        "not_applicable" => "no quote recorded",
        _ => "quote state not known",
    }
}

/// A selector validation in plain words.
pub fn selector_words(validation: &str) -> &'static str {
    match validation {
        "verified" => "selector verified",
        "unverified" => "selector not checked against the source",
        "ambiguous" => "selector matches more than one place in the source",
        "not_found" => "selector not found in the source",
        "unavailable" => "selector could not be checked against the source",
        _ => "selector state not known",
    }
}

impl Citation {
    /// The source as the reader should look for it.
    pub fn source_label(&self, style: Style) -> String {
        let Some(source) = &self.source else {
            return "the cited source".to_owned();
        };
        let id = |id: &str| match style {
            Style::Markdown => format!(" ({})", code(id)),
            Style::Text | Style::Prose => format!(" ({id})"),
        };
        if source.standard_input {
            return format!("standard input{}", id(&source.id));
        }
        let mut out = match style {
            Style::Markdown => code(&source.name),
            Style::Text => quoted(&source.name),
            Style::Prose => source.name.clone(),
        };
        if source.disambiguate {
            out.push_str(&id(&source.id));
        }
        out
    }

    /// Where in the source: `line 3`, `lines 1–2`, `bytes 120–185`, `at JSON
    /// pointer /a/b`, `the whole file`, or `None` when no span is located.
    pub fn place(&self, style: Style) -> Option<String> {
        let dash = style.dash();
        if let Some(lines) = self.lines {
            return Some(if lines.start == lines.end {
                format!("line {}", lines.start)
            } else {
                format!("lines {}{dash}{}", lines.start, lines.end)
            });
        }
        if let Some(bytes) = self.bytes {
            return Some(format!("bytes {}{dash}{}", bytes.start, bytes.end));
        }
        // A JSON pointer names the value it cites.
        if let Some(pointer) = self
            .selector
            .as_ref()
            .and_then(|selector| selector.pointer.as_deref())
        {
            return Some(match style {
                Style::Markdown => format!("at JSON pointer {}", code(pointer)),
                Style::Text => format!("at JSON pointer {}", quoted(pointer)),
                Style::Prose => format!("at JSON pointer {pointer}"),
            });
        }
        // A whole-file selector with no quote cites the whole file.
        if self.quote.is_none()
            && self
                .selector
                .as_ref()
                .is_some_and(|selector| selector.kind == "whole")
        {
            return Some("the whole file".to_owned());
        }
        None
    }

    /// The states, in plain words: the quote's (or, with no quote, the
    /// selector's), then why the bytes cannot be read, if they cannot.
    pub fn state_words(&self) -> String {
        let mut words = Vec::new();
        if self.quote_state == "not_applicable" {
            match &self.selector {
                Some(selector) => {
                    words.push("no quote".to_owned());
                    words.push(selector_words(&selector.validation).to_owned());
                }
                None => words.push(quote_words(&self.quote_state).to_owned()),
            }
        } else {
            words.push(quote_words(&self.quote_state).to_owned());
            // A quote checked within a selector that is not verified says so.
            if let Some(selector) = self
                .selector
                .as_ref()
                .filter(|selector| selector.validation != "verified")
            {
                words.push(selector_words(&selector.validation).to_owned());
            }
        }
        match self.bytes_state {
            Some(BytesState::Withdrawn) => {
                words.push("source withdrawn from evidentiary use".to_owned());
            }
            Some(BytesState::Unavailable) => {
                words.push("source bytes no longer available".to_owned());
            }
            None => {}
        }
        if self.place(Style::Text).is_none() && self.lines_unavailable.is_some() {
            words.push("place not located".to_owned());
        }
        words.join("; ")
    }

    /// The whole citation on one line, without the quote:
    /// `` `pool.log` lines 1–2 (quote verified) ``.
    pub fn cite(&self, style: Style) -> String {
        let mut out = self.source_label(style);
        if let Some(place) = self.place(style) {
            out.push(' ');
            out.push_str(&place);
        }
        out.push_str(" (");
        out.push_str(&self.state_words());
        out.push(')');
        out
    }

    /// The `source read` arguments that print the cited lines, without the
    /// program, workspace or case: `source read SRC --lines 1-2`, or
    /// `--whole` for a whole-file selector. `None` when the bytes cannot be
    /// read, or the span is not a line span (a byte range is read with a
    /// selector file).
    pub fn read_args(&self) -> Option<Vec<String>> {
        if self.bytes_state.is_some() {
            return None;
        }
        let id = self.read_id.clone().or_else(|| self.artifact.clone())?;
        let mut argv = vec!["source".to_owned(), "read".to_owned(), id];
        match (self.lines, &self.selector) {
            (Some(lines), _) if lines.start == lines.end => {
                argv.extend(["--lines".to_owned(), lines.start.to_string()]);
            }
            (Some(lines), _) => {
                argv.extend([
                    "--lines".to_owned(),
                    format!("{}-{}", lines.start, lines.end),
                ]);
            }
            (None, Some(selector)) if selector.kind == "whole" && self.bytes.is_none() => {
                argv.push("--whole".to_owned());
            }
            _ => return None,
        }
        Some(argv)
    }

    /// The first bounded read of a resolved report passage. A byte offset
    /// belongs to the exact artifact, never a source's preferred derivative.
    /// The report resolver explicitly grants a read target after disclosure.
    pub fn report_read_args(&self, max_bytes: u64) -> Option<Vec<String>> {
        let id = self.read_id.as_ref()?;
        if self.bytes_state.is_some() || self.lines_unavailable.is_some() {
            return None;
        }
        if let Some(span) = self.bytes {
            let end = span.end.min(span.start.saturating_add(max_bytes));
            if self.artifact.as_ref() != Some(id) || end <= span.start {
                return None;
            }
            return Some(vec![
                "source".into(),
                "read".into(),
                id.clone(),
                "--bytes".into(),
                format!("{}:{end}", span.start),
            ]);
        }
        self.lines?;
        self.read_args()
    }

    /// Whether this citation is current proof: a verified quote, or a
    /// verified line selector without one, located in readable bytes.
    pub fn verified(&self) -> bool {
        let selector = self
            .selector
            .as_ref()
            .is_none_or(|selector| selector.validation == "verified");
        selector
            && (self.quote_state == "verified"
                || (self.quote_state == "not_applicable" && self.lines.is_some()))
    }

    /// The `citation` object a brief evidence item carries: `lines` (or
    /// `bytes`, or `lines_unavailable`), `quote` and `quote_state`, and
    /// `source` only when the item's `source_title` would not name it
    /// (standard input, or a name two sources share).
    pub fn brief_value(&self) -> serde_json::Value {
        let mut out = serde_json::Map::new();
        if let Some(lines) = self.lines {
            out.insert("lines".into(), serde_json::json!(lines));
        } else if let Some(bytes) = self.bytes {
            out.insert("bytes".into(), serde_json::json!(bytes));
        } else if let Some(reason) = &self.lines_unavailable {
            out.insert("lines_unavailable".into(), serde_json::json!(reason));
        }
        if let Some(quote) = &self.quote {
            out.insert("quote".into(), serde_json::json!(quote));
        }
        out.insert("quote_state".into(), serde_json::json!(self.quote_state));
        if let Some(source) = self
            .source
            .as_ref()
            .filter(|source| source.standard_input || source.disambiguate)
        {
            out.insert("source".into(), serde_json::json!(source));
        }
        serde_json::Value::Object(out)
    }

    /// A citation read back from a `citation` object (of `show`, `explain`
    /// or a brief item); `source_title` names the source when the object
    /// does not (a brief item's subset).
    pub fn from_value(value: &serde_json::Value, source_title: Option<&str>) -> Option<Self> {
        let mut citation: Self = serde_json::from_value(value.clone()).ok()?;
        if citation.source.is_none()
            && let Some(name) = source_title
        {
            citation.source = Some(SourceName {
                name: name.to_owned(),
                ..SourceName::default()
            });
        }
        Some(citation)
    }
}

/// One cite per citation, in order, each on its own: never merged into a
/// range or a list, even when two quotes sit on adjacent lines of one file.
pub fn cites(citations: &[Citation], style: Style) -> Vec<String> {
    citations
        .iter()
        .map(|citation| citation.cite(style))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(lines: Option<(u64, u64)>, quote: &str) -> Citation {
        Citation {
            source: Some(SourceName {
                name: "pool.log".into(),
                id: "src-kii".into(),
                ..SourceName::default()
            }),
            artifact: Some("art-3lt".into()),
            read_id: Some("src-kii".into()),
            lines: lines.map(|(start, end)| Span { start, end }),
            quote: Some(quote.into()),
            quote_state: "verified".into(),
            selector: Some(Selector {
                kind: "whole".into(),
                validation: "verified".into(),
                pointer: None,
            }),
            ..Citation::default()
        }
    }

    #[test]
    fn a_multi_line_quote_cites_its_file_and_lines_in_every_style() {
        let citation = pool(
            Some((1, 2)),
            "12:00:01 pool: checkout conn-7 for job 41\n12:00:01 job 41: awaiting callback",
        );
        assert_eq!(
            citation.cite(Style::Markdown),
            "`pool.log` lines 1\u{2013}2 (quote verified)"
        );
        assert_eq!(
            citation.cite(Style::Text),
            "\"pool.log\" lines 1-2 (quote verified)"
        );
        assert_eq!(citation.source_label(Style::Prose), "pool.log");
        assert_eq!(
            citation.place(Style::Prose).as_deref(),
            Some("lines 1\u{2013}2")
        );
        assert_eq!(
            citation.read_args().unwrap(),
            ["source", "read", "src-kii", "--lines", "1-2"]
        );
        assert!(citation.verified());
    }

    #[test]
    fn a_quote_inside_one_line_cites_that_line_and_keeps_the_quote() {
        let citation = pool(Some((3, 3)), "0 free connections");
        assert_eq!(
            citation.cite(Style::Markdown),
            "`pool.log` line 3 (quote verified)"
        );
        assert_eq!(
            citation.read_args().unwrap(),
            ["source", "read", "src-kii", "--lines", "3"]
        );
        assert_eq!(citation.quote.as_deref(), Some("0 free connections"));
    }

    #[test]
    fn several_quotes_are_cited_one_by_one_and_never_merged() {
        let citations = [
            pool(Some((1, 2)), "a\nb"),
            pool(Some((3, 3)), "c"),
            pool(Some((4, 4)), "d"),
        ];
        assert_eq!(
            cites(&citations, Style::Text),
            [
                "\"pool.log\" lines 1-2 (quote verified)",
                "\"pool.log\" line 3 (quote verified)",
                "\"pool.log\" line 4 (quote verified)",
            ]
        );
    }

    #[test]
    fn a_source_without_lines_is_cited_by_its_byte_range() {
        let mut citation = pool(None, "\u{1}\u{2}binary");
        citation.bytes = Some(Span {
            start: 120,
            end: 128,
        });
        assert_eq!(
            citation.cite(Style::Markdown),
            "`pool.log` bytes 120\u{2013}128 (quote verified)"
        );
        // A byte range is read with a selector file, not `--lines`.
        assert_eq!(citation.read_args(), None);
        citation.artifact = Some("art-a".into());
        citation.read_id = Some("src-b".into());
        assert_eq!(citation.report_read_args(4), None);
        citation.read_id = citation.artifact.clone();
        assert_eq!(
            citation.report_read_args(4).unwrap(),
            ["source", "read", "art-a", "--bytes", "120:124"]
        );
        citation.bytes_state = Some(BytesState::Withdrawn);
        assert_eq!(citation.report_read_args(4), None);
    }

    #[test]
    fn standard_input_is_named_with_its_source_id() {
        let mut citation = pool(Some((1, 1)), "Checkout timed out at 12:00:31.");
        let source = citation.source.as_mut().unwrap();
        source.name = "Initial attachment".into();
        source.id = "src-161".into();
        source.standard_input = true;
        assert_eq!(
            citation.cite(Style::Markdown),
            "standard input (`src-161`) line 1 (quote verified)"
        );
        assert_eq!(
            citation.cite(Style::Text),
            "standard input (src-161) line 1 (quote verified)"
        );
        // The brief names it too, since its source title would not.
        assert_eq!(
            citation.brief_value()["source"]["standard_input"],
            serde_json::json!(true)
        );
    }

    #[test]
    fn two_sources_with_one_name_are_told_apart_by_id() {
        let mut first = pool(Some((1, 1)), "x");
        first.source.as_mut().unwrap().disambiguate = true;
        let mut second = first.clone();
        second.source.as_mut().unwrap().id = "src-2ab".into();
        assert_eq!(
            first.cite(Style::Markdown),
            "`pool.log` (`src-kii`) line 1 (quote verified)"
        );
        assert_eq!(
            second.cite(Style::Text),
            "\"pool.log\" (src-2ab) line 1 (quote verified)"
        );
        assert_ne!(first.cite(Style::Text), second.cite(Style::Text));
    }

    #[test]
    fn withdrawn_and_unavailable_bytes_say_so_and_keep_the_recorded_span() {
        let mut withdrawn = pool(Some((3, 3)), "c");
        withdrawn.bytes_state = Some(BytesState::Withdrawn);
        assert_eq!(
            withdrawn.cite(Style::Markdown),
            "`pool.log` line 3 (quote verified; source withdrawn from evidentiary use)"
        );
        // `source read` refuses withdrawn bytes: no read is offered.
        assert_eq!(withdrawn.read_args(), None);

        let mut gone = pool(None, "c");
        gone.bytes_state = Some(BytesState::Unavailable);
        gone.lines_unavailable = Some("the cited bytes are not retained in this workspace".into());
        assert_eq!(
            gone.cite(Style::Text),
            "\"pool.log\" (quote verified; source bytes no longer available; place not located)"
        );
        // A recorded line selector keeps its span when the bytes are gone.
        let mut selected = pool(Some((4, 6)), "");
        selected.quote = None;
        selected.quote_state = "not_applicable".into();
        selected.selector = Some(Selector {
            kind: "text_lines".into(),
            validation: "verified".into(),
            pointer: None,
        });
        selected.bytes_state = Some(BytesState::Unavailable);
        assert_eq!(
            selected.cite(Style::Markdown),
            "`pool.log` lines 4\u{2013}6 (no quote; selector verified; source bytes no longer available)"
        );
    }

    #[test]
    fn a_source_the_reader_may_not_see_is_never_named() {
        let mut citation = pool(Some((1, 2)), "a\nb");
        citation.source = None;
        assert_eq!(
            citation.cite(Style::Markdown),
            "the cited source lines 1\u{2013}2 (quote verified)"
        );
        assert!(!citation.cite(Style::Text).contains("pool.log"));
    }

    #[test]
    fn states_other_than_verified_are_plain_words() {
        for (state, words) in [
            ("unverified", "quote not checked against the source"),
            ("ambiguous", "quote found more than once in the source"),
            ("not_found", "quote not found in the source"),
            (
                "unavailable",
                "quote could not be checked against the source",
            ),
        ] {
            let mut citation = pool(None, "q");
            citation.quote_state = state.into();
            citation.lines_unavailable = Some("why".into());
            let cite = citation.cite(Style::Markdown);
            assert_eq!(cite, format!("`pool.log` ({words}; place not located)"));
            assert!(!cite.contains(state), "{cite}");
            assert!(!citation.verified());
        }
        let mut selector = pool(Some((2, 2)), "q");
        selector.selector.as_mut().unwrap().validation = "unavailable".into();
        assert_eq!(
            selector.cite(Style::Text),
            "\"pool.log\" line 2 (quote verified; selector could not be checked against the source)"
        );
        let mut whole = pool(None, "");
        whole.quote = None;
        whole.quote_state = "not_applicable".into();
        assert_eq!(
            whole.cite(Style::Markdown),
            "`pool.log` the whole file (no quote; selector verified)"
        );
        assert_eq!(
            whole.read_args().unwrap(),
            ["source", "read", "src-kii", "--whole"]
        );
    }

    #[test]
    fn a_name_cannot_break_out_of_its_code_span_or_quotes() {
        let mut citation = pool(Some((1, 1)), "q");
        citation.source.as_mut().unwrap().name = "a`b\"c".into();
        assert_eq!(citation.source_label(Style::Markdown), "`` a`b\"c ``");
        assert_eq!(citation.source_label(Style::Text), "\"a`b\\\"c\"");
    }

    #[test]
    fn source_name_names_the_file_once() {
        assert_eq!(source_name("pool.log / pool.log"), "pool.log");
        assert_eq!(source_name("app.log / b/app.log"), "b/app.log");
        assert_eq!(source_name("Initial attachment / source.txt"), "source.txt");
        assert_eq!(
            source_name("Vendor drop / source.txt"),
            "Vendor drop / source.txt"
        );
        assert_eq!(source_name("trace"), "trace");
    }

    #[test]
    fn the_json_round_trips_and_the_brief_subset_keeps_its_fields() {
        let citation = pool(Some((1, 2)), "a\nb");
        let value = serde_json::to_value(&citation).unwrap();
        assert_eq!(value["lines"], serde_json::json!({"start":1,"end":2}));
        assert_eq!(Citation::from_value(&value, None).unwrap(), citation);
        let brief = citation.brief_value();
        assert_eq!(
            brief,
            serde_json::json!({"lines":{"start":1,"end":2},"quote":"a\nb","quote_state":"verified"})
        );
        let back = Citation::from_value(&brief, Some("pool.log")).unwrap();
        assert_eq!(
            back.cite(Style::Text),
            "\"pool.log\" lines 1-2 (quote verified)"
        );
    }

    #[test]
    fn a_json_pointer_names_the_value_it_cites() {
        let mut measured = pool(None, "");
        measured.quote = None;
        measured.quote_state = "not_applicable".into();
        measured.selector = Some(Selector {
            kind: "json_pointer".into(),
            validation: "verified".into(),
            pointer: Some("/searches/1/result_count".into()),
        });
        assert_eq!(
            measured.cite(Style::Markdown),
            "`pool.log` at JSON pointer `/searches/1/result_count` (no quote; selector verified)"
        );
        assert_eq!(
            measured.cite(Style::Text),
            "\"pool.log\" at JSON pointer \"/searches/1/result_count\" (no quote; selector verified)"
        );
        assert_eq!(measured.read_args(), None);
    }
}
