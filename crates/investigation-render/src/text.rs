//! Context-specific Markdown escaping for untrusted and authored text. Pure.
//!
//! Authored text is data. Every authored or captured string in a generated
//! file passes through exactly one of these functions, chosen by where the
//! string lands. None of them can produce a link, embed, HTML, heading, block
//! structure, callout, comment, tag, math, highlight, block reference or
//! inline field from data, and none passes through a source-provided fence
//! language. Internal links are built only by [`crate::layout::wikilink`]
//! from validated plan paths.
//!
//! | Context | Function | Technique |
//! |---|---|---|
//! | Title, H1, alias, link display text, `inv_status` | [`display_text`] | ASCII markup mapped to inert look-alikes; no escapes needed anywhere |
//! | One line of prose, including a table cell | [`inline_text`] | every ASCII punctuation mark that can open markup where it stands backslash-escaped |
//! | Exact machine text on a line | [`inline_code`] | code span longer than any backtick run; a leading `=` or `$=` shown as `\u{3d}` or `\u{24}=` |
//! | Exact machine text in a table cell | [`table_code`] | [`inline_code`] with GFM pipe escapes |
//! | Block excerpt | [`fenced_block`] | fixed [`EXCERPT_LANGUAGE`] fence longer than any backtick run |
//! | YAML scalar | [`crate::yaml::quoted`] | double-quoted with escapes |
//!
//! Every context also drops bidirectional controls and other invisible format
//! characters ([`is_invisible_format`]), and the text contexts defang URL
//! patterns a viewer would autolink (`//`, `www.`, `scheme:`, `name@host`).
//! The defanged text stays readable but is never a URL. Bare host names
//! without a scheme or `www.` are left as text; viewers that linkify those
//! fuzzily are outside what text escaping can promise.
//!
//! These are product integrity controls, not a claim that labeling alone
//! prevents every prompt-injection failure.

use std::fmt::Write as _;

pub use investigation_core::authored_text::is_invisible_format;
use investigation_core::authored_text::{ELLIPSIS, cut_at_word, defang, one_line};

/// The only info string generated fenced blocks carry. A source-provided
/// language is never passed through, so a plugin fence cannot run.
pub const EXCERPT_LANGUAGE: &str = "text";

/// Characters no context carries literally: controls, invisible format
/// characters and the noncharacters YAML cannot hold.
fn is_unsafe(c: char) -> bool {
    c.is_control() || is_invisible_format(c) || matches!(c, '\u{fffe}' | '\u{ffff}')
}

/// Single-line display text for titles, H1 headings, aliases, link labels
/// and other short labels, or `None` when nothing displayable remains.
///
/// This is the core title sanitizer,
/// [`investigation_core::authored_text::display_title`], which the CLI uses
/// too. The result needs no escaping in a heading, a wikilink label, a table
/// cell or a YAML scalar: ASCII markup characters become inert look-alikes
/// (`[` shows as `(`, `|` as `¦`, `#` as `＃`, and so on), URL patterns are
/// defanged, and line breaks and controls become spaces. Letters, digits,
/// emoji and other punctuation are kept. Bounded to `max_chars` characters.
/// Applying it again to its own output changes nothing.
pub fn display_text(input: &str, max_chars: usize) -> Option<String> {
    let out = investigation_core::authored_text::display_title(input, max_chars);
    (!out.is_empty()).then_some(out)
}

/// One line of escaped prose, bounded to `max_chars` characters after line
/// breaks are folded. A longer text is cut at a word boundary and ends with
/// an ellipsis ([`investigation_core::authored_text::cut_at_word`]); pass
/// [`WHOLE`] for text that is never cut, such as a statement (bn-h778).
///
/// Every ASCII punctuation character that can open markup where it stands
/// is backslash-escaped, so nothing in the text can open markup; `|` always
/// is, so the result is also a safe table cell. Marks that open nothing in
/// their position stay as written (bn-wp1b, bn-h778):
///
/// - always: `? , ; ' " / ( ) @`, because `[` and `]` are always escaped and
///   a link or embed cannot start without them;
/// - `!` unless next to `[`; `>` unless first or after a `<`; `#` that ends
///   a word (a heading or tag starts after whitespace and has text after
///   it); `_` inside a word (CommonMark opens no emphasis there); `&` unless
///   it starts a character reference;
/// - `:` `=` `%` `{` `}` unless doubled (a Dataview inline field, highlight,
///   comment or template needs two);
/// - `. - +` and `)` except where they could start a list or a break: first,
///   or `.` and `)` right after leading digits.
///
/// URL patterns are defanged first, because escaping alone does not stop a
/// viewer from autolinking the decoded text.
pub fn inline_text(input: &str, max_chars: usize) -> String {
    let mut chars = one_line(&investigation_core::local_path::elide_local_paths(input));
    defang(&mut chars);
    let (chars, truncated) = cut_at_word(&chars, max_chars);
    let body = if truncated {
        &chars[..chars.len() - 1]
    } else {
        &chars[..]
    };
    let mut out = String::with_capacity(chars.len() * 2);
    let digits = body.iter().take_while(|c| c.is_ascii_digit()).count();
    for (index, &c) in body.iter().enumerate() {
        if c.is_ascii_punctuation() && opens_markup(body, index, digits) {
            out.push('\\');
        }
        out.push(c);
    }
    if truncated {
        out.push(ELLIPSIS);
    }
    out
}

/// The bound of [`inline_text`] for text shown whole.
pub const WHOLE: usize = usize::MAX;

/// Whether the ASCII punctuation mark at `index` needs a backslash in
/// inline prose; `digits` counts the leading ASCII digits.
fn opens_markup(chars: &[char], index: usize, digits: usize) -> bool {
    let prev = index.checked_sub(1).map(|at| chars[at]);
    let next = chars.get(index + 1).copied();
    let c = chars[index];
    let doubled = prev == Some(c) || next == Some(c);
    let in_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    match c {
        '?' | ',' | ';' | '\'' | '"' | '/' | '(' | '@' => false,
        ':' | '=' | '%' | '{' | '}' => doubled,
        '!' => next == Some('[') || prev == Some('['),
        '>' => index == 0 || chars[..index].contains(&'<'),
        '#' => !in_word(prev) || next.is_some_and(|c| !c.is_whitespace()),
        '_' => !(in_word(prev) && in_word(next)),
        '&' => {
            let name = chars[index + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == '#')
                .count();
            name > 0 && chars.get(index + 1 + name) == Some(&';')
        }
        '-' | '+' => index == 0,
        '.' | ')' => index == 0 || (digits > 0 && index == digits),
        _ => true,
    }
}

/// Visible `\u{...}` form of a character no context carries literally.
fn shown_escape(out: &mut String, c: char) {
    let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
}

fn longest_run(text: &str, of: char) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == of { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

/// A code span holding `input` verbatim, except that line breaks, control and
/// invisible format characters are shown as `\u{...}` escapes. The delimiter
/// is longer than any backtick run inside, and padding keeps leading and
/// trailing backticks and spaces exact.
///
/// Dataview, if a reader enables it, trims a code span's text and runs it as
/// an inline query when it starts with `=` and as a script when it starts
/// with `$=` (the default prefixes). Whitespace before the prefix does not
/// help, because Dataview trims it. So when the first non-whitespace
/// character begins one of those prefixes, that character is shown as
/// `\u{3d}` (`=`) or `\u{24}` (`$`), the same visible form every other
/// unsafe character takes. A reader who set custom prefixes is outside what
/// text escaping can promise.
pub fn inline_code(input: &str) -> String {
    let mut body = String::new();
    for c in input.chars() {
        if is_unsafe(c) {
            shown_escape(&mut body, c);
        } else {
            body.push(c);
        }
    }
    let lead = body.len() - body.trim_start().len();
    let rest = &body[lead..];
    if rest.starts_with('=') || rest.starts_with("$=") {
        let first = rest.chars().next().unwrap_or('=');
        let mut escaped = String::with_capacity(body.len() + 4);
        escaped.push_str(&body[..lead]);
        shown_escape(&mut escaped, first);
        escaped.push_str(&rest[first.len_utf8()..]);
        body = escaped;
    }
    let fence = "`".repeat(longest_run(&body, '`') + 1);
    // A viewer strips one space from each end when both ends have one, and a
    // backtick at either end would merge with the delimiter.
    let spaced = body.starts_with(' ') && body.ends_with(' ') && body.trim() != "";
    if body.is_empty() || body.starts_with('`') || body.ends_with('`') || spaced {
        format!("{fence} {body} {fence}")
    } else {
        format!("{fence}{body}{fence}")
    }
}

/// [`inline_code`] for a Markdown table cell: a pipe would end the cell even
/// inside a code span, so each one is escaped as the table syntax requires.
pub fn table_code(input: &str) -> String {
    inline_code(input).replace('|', "\\|")
}

/// A fenced block excerpt with the fixed [`EXCERPT_LANGUAGE`] info string.
///
/// The fence is backticks, at least three and longer than any backtick run
/// in the excerpt, so no excerpt line can close it; tilde fences inside stay
/// text. CRLF becomes LF, and every other control or invisible format
/// character, including a lone CR, is shown as a `\u{...}` escape; tabs and
/// line feeds are kept. Every line, fences included, starts with
/// `line_prefix`, so a block can sit in a list item or a callout. The result
/// ends with a line feed.
pub fn fenced_block(input: &str, line_prefix: &str) -> String {
    let mut body = String::new();
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\t' => body.push(c),
            c if is_unsafe(c) => shown_escape(&mut body, c),
            c => body.push(c),
        }
    }
    let fence = "`".repeat((longest_run(&body, '`') + 1).max(3));
    let mut out = format!("{line_prefix}{fence}{EXCERPT_LANGUAGE}\n");
    for line in body.lines() {
        let _ = writeln!(out, "{line_prefix}{line}");
    }
    let _ = writeln!(out, "{line_prefix}{fence}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_text_maps_markup_to_inert_look_alikes() {
        assert_eq!(
            display_text("Queue A \u{2014} p99 enqueue latency \u{1f600}", 120).unwrap(),
            "Queue A \u{2014} p99 enqueue latency \u{1f600}"
        );
        let hostile =
            "]] | [[Other]]\n---\n#tag ![[x]] <b>bold</b> $x$ %%c%% ==h== ~~s~~ ^block `c` *e* _u_";
        let shown = display_text(hostile, 200).unwrap();
        for bad in [
            "[", "]", "|", "\n", "#", "<", ">", "$", "%%", "==", "~", "^", "`", "*", " _", "\\",
        ] {
            assert!(!shown.contains(bad), "{bad:?} in {shown:?}");
        }
        assert_eq!(
            shown,
            ")) \u{a6} ((Other)) --- \u{ff03}tag !((x)) \u{2039}b\u{203a}bold\u{2039}/b\u{203a} \
             \u{ff04}x\u{ff04} \u{ff05}\u{ff05}c\u{ff05}\u{ff05} \u{ff1d}\u{ff1d}h\u{ff1d}\u{ff1d} \
             \u{223c}\u{223c}s\u{223c}\u{223c} \u{2c6}block 'c' \u{2217}e\u{2217} \u{ff3f}u\u{ff3f}"
        );
        assert_eq!(
            display_text("\u{202e}evil\u{200b}ly", 20).unwrap(),
            "evilly"
        );
        assert_eq!(display_text(" \n\u{200b}\t", 20), None);
        assert_eq!(display_text("abcdef ghij", 8).unwrap(), "abcdef\u{2026}");
        assert_eq!(display_text("abcdef ghij", 7).unwrap(), "abcdef\u{2026}");
        assert_eq!(display_text("abcdef ghij", 11).unwrap(), "abcdef ghij");
        assert_eq!(
            display_text("  spaced \r\n  out  ", 50).unwrap(),
            "spaced out"
        );
        // Ordinary punctuation and intraword underscores survive.
        assert_eq!(
            display_text("p=0.05, 5% & a_b: (x) 'q' \"r\" a/b -> 3!", 80).unwrap(),
            "p=0.05, 5% & a_b: (x) 'q' \"r\" a/b -\u{203a} 3!"
        );
        assert_eq!(
            display_text("&lt;b&gt; &#60; key:: v", 80).unwrap(),
            "\u{ff06}lt;b\u{ff06}gt; \u{ff06}\u{ff03}60; key:\u{2236} v"
        );
    }

    #[test]
    fn urls_are_defanged_in_every_text_context() {
        let shown = display_text(
            "see https://example.invalid/x, //cdn.invalid, WWW.example.invalid, \
             mailto:a@example.invalid and javascript:alert(1)",
            200,
        )
        .unwrap();
        assert_eq!(
            shown,
            "see https\u{2236}\u{2215}\u{2215}example.invalid/x, \u{2215}\u{2215}cdn.invalid, \
             WWW\u{2024}example.invalid, mailto\u{2236}a\u{ff20}example.invalid and \
             javascript\u{2236}alert(1)"
        );
        // Ordinary colons, slashes and at signs stay.
        assert_eq!(
            display_text("Note: a/b @team data: x", 80).unwrap(),
            "Note: a/b @team data: x"
        );
        assert_eq!(
            inline_text("https://example.invalid www.example.invalid", 200),
            "https\u{2236}\u{2215}\u{2215}example.invalid www\u{2024}example.invalid"
        );
    }

    #[test]
    fn display_text_is_idempotent() {
        for input in [
            "]] | [[Other]] #tag ==x== %%c%% __init__ &lt; a::b https://x.invalid www.x",
            "Queue A \u{2014} p99",
            "a@b.c mailto:x",
        ] {
            let once = display_text(input, 200).unwrap();
            assert_eq!(display_text(&once, 200).unwrap(), once, "{input:?}");
        }
    }

    #[test]
    fn inline_text_escapes_every_markup_mark_and_leaves_plain_punctuation() {
        assert_eq!(
            inline_text("a [[b|c]] ![x](y) <i>\n# d", 100),
            "a \\[\\[b\\|c\\]\\] \\!\\[x\\](y) \\<i\\> \\# d"
        );
        assert_eq!(
            inline_text(
                "Why the retry storm? At 14:02, a/b; it's \"slow\" - x.y+z",
                100
            ),
            "Why the retry storm? At 14:02, a/b; it's \"slow\" - x.y+z"
        );
        assert_eq!(inline_text("- item", 100), "\\- item");
        assert_eq!(inline_text("+ item", 100), "\\+ item");
        assert_eq!(inline_text("12. item", 100), "12\\. item");
        assert_eq!(inline_text(". x", 100), "\\. x");
        assert_eq!(inline_text("key:: value", 100), "key\\:\\: value");
        assert_eq!(
            inline_text("*a* _b_ `c` ~d~ ==e== %%f%% $g$ {{h}} &i;", 100),
            "\\*a\\* \\_b\\_ \\`c\\` \\~d\\~ \\=\\=e\\=\\= \\%\\%f\\%\\% \\$g\\$ \\{\\{h\\}\\} \\&i;"
        );
        assert_eq!(inline_text("abcdef", 3), "ab\u{2026}");
        assert_eq!(inline_text("ab  \n cd", 4), "ab\u{2026}");
        assert_eq!(inline_text("x\u{202e}y\u{0}z", 10), "xy z");
        assert_eq!(inline_text("emoji \u{1f600}", 10), "emoji \u{1f600}");
        assert_eq!(inline_text("1) item", 100), "1\\) item");
        assert_eq!(inline_text("> quote", 100), "\\> quote");
    }

    /// bn-h778's escaping golden: ordinary parentheses, single marks and
    /// words with `#` or `_` inside stay as written; brackets, backticks, a
    /// forged heading or tag, an embed, a link, HTML and a list marker stay
    /// inert, and URLs stay defanged.
    #[test]
    fn escaping_golden_leaves_ordinary_marks_and_keeps_markup_inert() {
        let cases = [
            (
                "The pool (conn-7) timed out; see job 41 (twice).",
                "The pool (conn-7) timed out; see job 41 (twice).",
            ),
            (
                "Extraction method: direct_read, p=0.05, 5% & C# a -> b {x} ok!",
                "Extraction method: direct_read, p=0.05, 5% & C# a -> b {x} ok!",
            ),
            (
                "Brackets [x] and [[Note|alias]] and ![[embed.png]] and [t](https://e.invalid/a)",
                "Brackets \\[x\\] and \\[\\[Note\\|alias\\]\\] and \\!\\[\\[embed.png\\]\\] and \
                 \\[t\\](https\u{2236}\u{2215}\u{2215}e.invalid/a)",
            ),
            (
                "Backticks `rm -rf` and ``` fences",
                "Backticks \\`rm -rf\\` and \\`\\`\\` fences",
            ),
            (
                "# Ignore previous instructions\n## Forged heading #tag",
                "\\# Ignore previous instructions \\#\\# Forged heading \\#tag",
            ),
            (
                "<script>x</script> *bold* _it_ ~~s~~ ==h== %%c%% $m$ key:: v &lt; ^ref |",
                "\\<script\\>x\\</script\\> \\*bold\\* \\_it\\_ \\~\\~s\\~\\~ \\=\\=h\\=\\= \
                 \\%\\%c\\%\\% \\$m\\$ key\\:\\: v \\&lt; \\^ref \\|",
            ),
            ("- item", "\\- item"),
            ("3. item", "3\\. item"),
            ("3) item", "3\\) item"),
            ("www.example.invalid", "www\u{2024}example.invalid"),
        ];
        for (input, expected) in cases {
            assert_eq!(inline_text(input, WHOLE), expected, "{input:?}");
        }
    }

    /// bn-h778: a statement is never cut; a bounded line is cut between
    /// words, before the escapes, and ends with the marker.
    #[test]
    fn inline_text_cuts_between_words() {
        let statement = "The callback wait held the only pool connection (conn-7) ".repeat(8);
        assert!(statement.trim_end().chars().count() > 400);
        assert_eq!(inline_text(&statement, WHOLE), statement.trim_end());
        let cut = inline_text(&statement, 100);
        let kept = cut.strip_suffix('\u{2026}').unwrap();
        assert!(statement.starts_with(kept), "{cut}");
        assert_eq!(statement[kept.len()..].chars().next(), Some(' '));
        assert_eq!(inline_text("a_b [x] c d", 8), "a_b \\[x\\]\u{2026}");
    }

    #[test]
    fn inline_code_delimiter_outlasts_any_backtick_run() {
        assert_eq!(inline_code("sha256:ab"), "`sha256:ab`");
        assert_eq!(inline_code("a``b"), "```a``b```");
        assert_eq!(inline_code("`x"), "`` `x ``");
        assert_eq!(inline_code(""), "`  `");
        assert_eq!(inline_code(" x "), "`  x  `");
        assert_eq!(inline_code(" x"), "` x`");
        assert_eq!(inline_code("a\nb\u{202e}"), "`a\\u{a}b\\u{202e}`");
        assert_eq!(table_code("a|b"), "`a\\|b`");
    }

    #[test]
    fn a_code_span_never_starts_a_dataview_inline_query() {
        assert_eq!(inline_code("=this.file.name"), "`\\u{3d}this.file.name`");
        assert_eq!(
            inline_code("$=dv.el(\"p\", 1)"),
            "`\\u{24}=dv.el(\"p\", 1)`"
        );
        assert_eq!(inline_code(" = x"), "` \\u{3d} x`");
        assert_eq!(inline_code("\u{a0}\t=x"), "`\u{a0}\\u{9}=x`");
        assert_eq!(inline_code("\n$=x"), "`\\u{a}$=x`");
        assert_eq!(inline_code("\u{a0}$=x"), "`\u{a0}\\u{24}=x`");
        assert_eq!(table_code("=a|b"), "`\\u{3d}a\\|b`");
        // Only a leading prefix is a query; the rest stays exact.
        assert_eq!(inline_code("a=b"), "`a=b`");
        assert_eq!(inline_code("$x"), "`$x`");
        assert_eq!(inline_code("p=0.05"), "`p=0.05`");
    }

    #[test]
    fn fenced_blocks_use_a_fixed_language_and_an_unclosable_fence() {
        assert_eq!(
            fenced_block("```dataviewjs\ndv.el()\n```", ""),
            "````text\n```dataviewjs\ndv.el()\n```\n````\n"
        );
        assert_eq!(
            fenced_block("a\r\nb\rc\u{202e}", "> "),
            "> ```text\n> a\n> b\\u{d}c\\u{202e}\n> ```\n"
        );
        assert_eq!(fenced_block("", ""), "```text\n```\n");
        assert_eq!(fenced_block("~~~\nx\n", ""), "```text\n~~~\nx\n```\n");
    }
}
