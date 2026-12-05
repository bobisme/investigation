//! Where the code spans, double-quoted spans and sentences of a piece of
//! Markdown prose lie, as byte offsets. `report check` reads a report's
//! citations with these (bn-34jv), and the unequal-discount warning ties a
//! sentence to the sources it names with the same reading (bn-3srt).

/// The backticked spans of `text`, as byte offsets: the opening run's
/// start, the content's start and end, and the closing run's end. A run of
/// backticks opens a span that the next run of the same length closes.
pub fn code_ranges(text: &str) -> Vec<(usize, usize, usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'`' {
            at += 1;
            continue;
        }
        let length = bytes[at..].iter().take_while(|b| **b == b'`').count();
        let open = at + length;
        let mut cursor = open;
        let mut closed = None;
        while cursor < bytes.len() {
            if bytes[cursor] == b'`' {
                let run = bytes[cursor..].iter().take_while(|b| **b == b'`').count();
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
                spans.push((at, open, close, close + length));
                at = close + length;
            }
            None => at = open,
        }
    }
    spans
}

/// Whether byte `at` lies inside one of `ranges` (start inclusive, end
/// exclusive, the first and last of each tuple).
pub fn inside(ranges: &[(usize, usize, usize, usize)], at: usize) -> bool {
    ranges
        .iter()
        .any(|(start, _, _, end)| *start <= at && at < *end)
}

/// The double-quoted spans of `text` outside code spans, straight ("…")
/// or curly (“…”), as byte offsets like [`code_ranges`]. A quote mark left
/// open opens nothing.
pub fn quoted_ranges(
    text: &str,
    code: &[(usize, usize, usize, usize)],
) -> Vec<(usize, usize, usize, usize)> {
    let mut spans = Vec::new();
    let mut open: Option<(usize, char)> = None;
    for (at, c) in text.char_indices() {
        if inside(code, at) {
            continue;
        }
        match open {
            None if matches!(c, '"' | '\u{201c}') => open = Some((at, c)),
            Some((start, mark))
                if (mark == '"' && c == '"') || (mark == '\u{201c}' && c == '\u{201d}') =>
            {
                spans.push((start, start + mark.len_utf8(), at, at + c.len_utf8()));
                open = None;
            }
            _ => {}
        }
    }
    spans
}

/// Words before a full stop that do not end a sentence.
pub const ABBREVIATIONS: [&str; 4] = ["e.g", "i.e", "vs", "cf"];

/// Where each sentence of `text` ends: after a `.`, `!` or `?` followed by
/// a space or the end, outside code and quotes, and after a closing quote
/// mark whose words end with one of them.
pub fn sentence_ends(
    text: &str,
    code: &[(usize, usize, usize, usize)],
    quoted: &[(usize, usize, usize, usize)],
) -> Vec<usize> {
    let spaced = |at: usize| text[at..].chars().next().is_none_or(char::is_whitespace);
    let mut ends = Vec::new();
    for (at, c) in text.char_indices() {
        if !matches!(c, '.' | '!' | '?') || inside(code, at) || inside(quoted, at) {
            continue;
        }
        let word = text[..at]
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or_default()
            .trim_start_matches('(')
            .to_lowercase();
        if spaced(at + 1) && !ABBREVIATIONS.contains(&word.as_str()) {
            ends.push(at + 1);
        }
    }
    for (_, start, end, outer) in quoted {
        if text[*start..*end].trim_end().ends_with(['.', '!', '?']) && spaced(*outer) {
            ends.push(*outer);
        }
    }
    ends.push(text.len());
    ends.sort_unstable();
    ends.dedup();
    ends
}
