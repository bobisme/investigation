//! A receipt warning for an Observation whose text states a number that its
//! quoted lines do not hold (bn-c6qc).
//!
//! A quote taken with `--lines` or `--quote` is checked byte for byte against
//! the source, but the Observation's own text is a paraphrase, and its numbers
//! can drift from the quoted lines: the text says 144.7 and the line says
//! 147.4. Nothing else compares them. The check warns and never refuses,
//! because a paraphrase may legitimately state a number it computed.
//!
//! The rule is built to stay quiet on honest paraphrase. A number of the text
//! is checked only when it could be a copy, and counts as found when any
//! number of any quoted passage agrees with it:
//!
//! - Separators and signs do not matter: `4,096`, `4_096` and `4096` are one
//!   number, and a minus (`-`, `−`) or plus sign is ignored.
//! - The decimal point does not matter, so a unit conversion still matches:
//!   the text's `7.00 ms` is found in the quoted `begin_ns=7000403`.
//! - Rounding at the text's own precision matches: `144.7` is found in
//!   `144.723` (rounded or truncated).
//! - A number with fewer than three significant digits is not checked. Such
//!   numbers count things (`2 cores`, `n=7`, `CPU 17`), name a rank or size a
//!   step, and agree with some number of a long quote by chance, so a check
//!   on them warns on honest text and proves nothing. The cost is that a
//!   drifted `4.3` goes unseen. Trailing zeros of an integer do not count
//!   (`1,000` has one), so a round count is not checked either.
//! - A percentage, a ratio (`1.042x`, `3 times`) and a difference in points is
//!   not checked: such a number is computed from two quoted numbers and is
//!   not in the quote.
//! - Record IDs (`obs-3hd`), commit hashes, dates, times, versions and names
//!   with a number in them (`p50`, `x86`) are not numbers of the text.

use investigation_core::{
    identity::{Id, Kind},
    state::State,
    wire::Receipt,
};
use serde_json::Value;

/// The warnings for the Observations a write created: one for each whose
/// text states a number its quotes do not hold. `prefix` names where a record
/// came from (a batch line), or is empty.
pub(crate) fn receipt_warnings(
    state: &State,
    receipt: &Receipt,
    prefix: impl Fn(Option<&str>) -> String,
) -> Vec<String> {
    receipt
        .created
        .iter()
        .filter(|change| change.id.kind() == Kind::Observation)
        .filter_map(|change| {
            let record = state.current(change.id)?;
            let warning = unquoted_numbers_warning(change.id, &record.body)?;
            Some(format!("{}{warning}", prefix(change.client_ref.as_deref())))
        })
        .collect()
}

/// The warning for the Observation `id` whose stored `body` states a number
/// that none of its quoted passages holds, or `None` when it has no quote,
/// no text, or no such number.
pub(crate) fn unquoted_numbers_warning(id: Id, body: &Value) -> Option<String> {
    let text = body["value"]["statement"].as_str()?;
    let spans = quoted_spans(&body["basis"]);
    if spans.is_empty() {
        return None;
    }
    let quoted: Vec<Number> = spans
        .iter()
        .flat_map(|(_, exact)| numbers(exact, false))
        .collect();
    let mut missing: Vec<String> = Vec::new();
    for number in numbers(text, true) {
        if !quoted.iter().any(|held| number.agrees_with(held)) && !missing.contains(&number.text) {
            missing.push(number.text);
        }
    }
    if missing.is_empty() {
        return None;
    }
    let lines: Vec<String> = spans
        .iter()
        .filter_map(|(lines, _)| lines.clone())
        .collect();
    let held_in = if lines.len() == spans.len() {
        format!(
            "line{} {}",
            if lines.len() == 1 && !lines[0].contains('-') {
                ""
            } else {
                "s"
            },
            join_and(&lines)
        )
    } else {
        "its quoted passages".to_owned()
    };
    let (noun, verb) = if missing.len() == 1 {
        ("number", "is")
    } else {
        ("numbers", "are")
    };
    Some(format!(
        "{id}: the text states the {noun} {} that {verb} in none of its quoted lines ({held_in}). \
         Correct the text, or quote the line that holds it by adding another --lines.",
        join_and(&missing),
    ))
}

fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// Each quoted passage of an Observation's basis: its lines as text (`12-14`)
/// when the selector names lines, and the exact quote.
fn quoted_spans(basis: &Value) -> Vec<(Option<String>, String)> {
    if basis["kind"] != "source" {
        return Vec::new();
    }
    let mut spans = Vec::new();
    let mut take = |selector: &Value, quote: &Value| {
        let Some(exact) = quote["exact"].as_str() else {
            return;
        };
        let lines = &selector["selector"];
        let lines = match (lines["start_line"].as_u64(), lines["end_line"].as_u64()) {
            (Some(start), Some(end)) if start == end => Some(start.to_string()),
            (Some(start), Some(end)) => Some(format!("{start}-{end}")),
            _ => None,
        };
        spans.push((lines, exact.to_owned()));
    };
    take(&basis["selector"], &basis["text_quote"]);
    if let Some(more) = basis["more_quotes"].as_array() {
        for quote in more {
            take(&quote["selector"], &quote["text_quote"]);
        }
    }
    spans
}

/// A number of a text: as written, and its significant digits.
struct Number {
    text: String,
    /// The digits without a sign, separators, decimal point, leading zeros or
    /// trailing zeros: the position of the point is not compared.
    digits: String,
    /// How many digits the text wrote past leading zeros, trailing zeros of a
    /// decimal included (`7.00` wrote three).
    written: usize,
}

impl Number {
    /// Whether `held`, a number of the quote, is this number as the text may
    /// state it: the same digits, or the same digits after truncating or
    /// rounding `held` at the number of digits this one wrote.
    fn agrees_with(&self, held: &Number) -> bool {
        let n = self.written;
        let mut padded = held.digits.clone();
        while padded.len() <= n {
            padded.push('0');
        }
        let mut wanted = self.digits.clone();
        while wanted.len() < n {
            wanted.push('0');
        }
        if padded[..n] == wanted {
            return true;
        }
        // Rounded half up: the digit after the n-th decides.
        if padded.as_bytes()[n] >= b'5' {
            return increment(&padded[..n]) == wanted;
        }
        false
    }
}

/// `digits` plus one in the last place, kept to the same width: a carry out
/// leaves `1` and zeros, which the same width keeps whole.
fn increment(digits: &str) -> String {
    let mut out: Vec<u8> = digits.bytes().collect();
    for byte in out.iter_mut().rev() {
        if *byte == b'9' {
            *byte = b'0';
        } else {
            *byte += 1;
            return String::from_utf8(out).expect("ascii digits");
        }
    }
    let mut carried = String::from("1");
    carried.push_str(&"0".repeat(out.len().saturating_sub(1)));
    carried
}

const MIN_SIGNIFICANT: usize = 3;
/// An integer is checked from this many digits: `256` in `256 KiB` or `512
/// rows` names a size or a count that the quote may show another way
/// (`262144`), and a measured value that is an integer is long.
const MIN_INTEGER_DIGITS: usize = 4;

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// The numbers of `text`. With `filtered` the numbers of a paraphrase that
/// are to be compared (see the module); without it every number of a quote.
fn numbers(text: &str, filtered: bool) -> Vec<Number> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let (end, groups) = scan_number(&chars, start);
        i = end;
        // A quote's grouped number is read both whole and by its parts
        // (`1,024` and `1`, `024`): a CSV row is not a grouped number.
        let (digits, written) = significant(&chars[start..end]);
        if filtered {
            if chars[start..end].iter().filter(|c| **c == '.').count() > 1
                || skipped(&chars, start, end, written)
            {
                continue;
            }
        } else if groups {
            for part in chars[start..end].split(|c| matches!(c, ',' | '.')) {
                let (digits, written) = significant(part);
                if written > 0 {
                    found.push(Number {
                        text: part.iter().collect(),
                        digits,
                        written,
                    });
                }
            }
        }
        if written > 0 {
            found.push(Number {
                text: chars[start..end].iter().collect(),
                digits,
                written,
            });
        }
    }
    found
}

/// The end of the number that starts at `start`, and whether it has comma
/// groups. Digits, `,ddd` groups, `_` between digits, one fraction and an
/// exponent.
fn scan_number(chars: &[char], start: usize) -> (usize, bool) {
    let digit = |at: usize| chars.get(at).is_some_and(char::is_ascii_digit);
    let mut i = start;
    let mut groups = false;
    while digit(i) {
        i += 1;
    }
    if i - start <= 3 {
        while chars.get(i) == Some(&',') && (1..=3).all(|k| digit(i + k)) && !digit(i + 4) {
            groups = true;
            i += 4;
        }
    }
    while chars.get(i) == Some(&'_') && digit(i + 1) {
        i += 1;
        while digit(i) {
            i += 1;
        }
    }
    if chars.get(i) == Some(&'.') && digit(i + 1) {
        i += 1;
        while digit(i) {
            i += 1;
        }
        // A second point makes a version (`1.22.333`), not a decimal.
        while chars.get(i) == Some(&'.') && digit(i + 1) {
            groups = true;
            i += 1;
            while digit(i) {
                i += 1;
            }
        }
    }
    (i, groups)
}

/// The digits of a number as written, without separators, the point, an
/// exponent, leading zeros, or the trailing zeros of an integer; and how many
/// digits the writer gave.
fn significant(number: &[char]) -> (String, usize) {
    let mantissa: &[char] = match number.iter().position(|c| matches!(c, 'e' | 'E')) {
        Some(at) => &number[..at],
        None => number,
    };
    let has_fraction = mantissa.contains(&'.');
    let mut digits: String = mantissa.iter().filter(|c| c.is_ascii_digit()).collect();
    digits = digits.trim_start_matches('0').to_owned();
    // Trailing zeros: of an integer they only place the point; of a decimal
    // they are written precision, which `written` keeps.
    let written = if has_fraction {
        digits.len()
    } else {
        digits.trim_end_matches('0').len()
    };
    let kept = digits.trim_end_matches('0').to_owned();
    (kept, written)
}

/// Whether the number of `chars[start..end]` is not a copy of a quoted number:
/// not checked at all.
fn skipped(chars: &[char], start: usize, end: usize, written: usize) -> bool {
    let decimal = chars[start..end].contains(&'.');
    if written < MIN_SIGNIFICANT || (!decimal && written < MIN_INTEGER_DIGITS) {
        return true;
    }
    let before = start.checked_sub(1).map(|at| chars[at]);
    let after = chars.get(end).copied();
    let digit_at = |at: Option<usize>| {
        at.and_then(|at| chars.get(at))
            .is_some_and(char::is_ascii_digit)
    };
    // A name with a number in it (`p50`, `x86`, `abc123`).
    if before.is_some_and(|c| c.is_alphabetic() || c == '_') {
        return true;
    }
    // A record ID or a name joined by a hyphen (`obs-3hd`, `utf-8`).
    if before == Some('-') && start >= 2 && chars[start - 2].is_alphabetic() {
        return true;
    }
    // A hash or an ID with letters between digits (`0f893a71`).
    if after.is_some_and(char::is_alphabetic) {
        let mut at = end;
        while chars.get(at).is_some_and(|c| c.is_alphabetic()) {
            at += 1;
        }
        if digit_at(Some(at)) {
            return true;
        }
    }
    // A hash that ends in letters (`488587ae`): a run of at least six hex
    // digits and letters, both kinds present. A short unit (`4096B`) and an
    // exponent (`1000e3`) are not hashes.
    if !decimal && after.is_some_and(char::is_alphabetic) {
        let mut at = end;
        while chars.get(at).is_some_and(|c| c.is_ascii_alphanumeric()) {
            at += 1;
        }
        let token = &chars[start..at];
        let tail = &chars[end..at];
        let exponent = matches!(tail.first(), Some('e' | 'E'))
            && tail.len() > 1
            && tail[1..].iter().all(char::is_ascii_digit);
        if token.len() >= 6
            && !exponent
            && token.iter().all(char::is_ascii_hexdigit)
            && token.iter().any(char::is_ascii_alphabetic)
        {
            return true;
        }
    }
    // A time (`12:30`, `3:1` ratio) or a date or version around it.
    let joined = |at: usize, separators: &[char]| {
        chars.get(at).is_some_and(|c| separators.contains(c)) && digit_at(Some(at + 1))
    };
    if joined(end, &[':']) || (before == Some(':') && digit_at(start.checked_sub(2))) {
        return true;
    }
    if in_date_or_version(chars, start, end) {
        return true;
    }
    // A computed number: a percentage, a ratio, a difference in points.
    // A list or a range shares its unit: `5.46 and 5.01 percent`, `12.4-13.7%`.
    let mut at = end;
    for _ in 0..4 {
        let rest: String = chars[at..].iter().take(24).collect();
        let rest = rest.trim_start_matches(' ').to_lowercase();
        let word_end = |prefix: &str| {
            rest.strip_prefix(prefix)
                .is_some_and(|tail| !tail.starts_with(|c: char| c.is_alphanumeric()))
        };
        if rest.starts_with('%')
            || rest.starts_with("percent")
            || word_end("pp")
            || word_end("x")
            || word_end("\u{d7}")
            || word_end("times")
            || rest.starts_with("-fold")
            || rest.starts_with("fold")
            || rest.starts_with("basis point")
            || rest.starts_with("bps")
        {
            return true;
        }
        // The next number of a list, past its connector.
        let skip = ["and ", "or ", "to ", "/", "-", "\u{2013}", ","]
            .iter()
            .find_map(|connector| rest.strip_prefix(connector))
            .map(|tail| tail.trim_start_matches(' '));
        let Some(tail) = skip.filter(|tail| tail.starts_with(|c: char| c.is_ascii_digit())) else {
            break;
        };
        let consumed = chars[at..].iter().take(24).count() - tail.chars().count();
        let (next_end, _) = scan_number(chars, at + consumed);
        at = next_end;
    }
    // A year after a month or a year word: `December 2026`, `in 2026`.
    let integer: String = chars[start..end].iter().collect();
    if integer.len() == 4
        && integer.bytes().all(|b| b.is_ascii_digit())
        && (1900..=2100).contains(&integer.parse::<u32>().unwrap_or(0))
    {
        let head: String = chars[..start].iter().collect();
        let word = head
            .split(|c: char| !c.is_alphabetic())
            .rfind(|word| !word.is_empty())
            .unwrap_or("")
            .to_lowercase();
        if matches!(word.as_str(), "in" | "since" | "year" | "by" | "until")
            || (word.len() >= 3 && MONTHS.contains(&&word[..3]))
        {
            return true;
        }
    }
    false
}

/// Whether the digits at `start..end` are part of a date (`2026-12-07`,
/// `12/07/2026`) or a version (`1.2.3`): three digit groups joined by one
/// kind of separator.
fn in_date_or_version(chars: &[char], start: usize, end: usize) -> bool {
    let digit = |at: Option<usize>| {
        at.and_then(|at| chars.get(at))
            .is_some_and(char::is_ascii_digit)
    };
    // Widen to the whole `d+(sep d+)*` chain around the number, for each separator.
    for separator in ['-', '/', '.'] {
        let mut low = start;
        let mut high = end;
        let mut groups = 1;
        while low >= 2 && chars[low - 1] == separator && digit(Some(low - 2)) {
            low -= 2;
            while low > 0 && chars[low - 1].is_ascii_digit() {
                low -= 1;
            }
            groups += 1;
        }
        while chars.get(high) == Some(&separator) && digit(Some(high + 1)) {
            high += 1;
            while chars.get(high).is_some_and(char::is_ascii_digit) {
                high += 1;
            }
            groups += 1;
        }
        // A decimal's own point is part of the number, not a separator, so a
        // chain of three groups with a point is a version.
        if groups >= 3 && !(separator == '-' && !dated(chars, low, high)) {
            return true;
        }
    }
    false
}

/// Whether the hyphen-joined digits are a date: a four digit year first and
/// groups of one or two digits after (a run of three hyphen-joined numbers,
/// like a range of a range, is not a date).
fn dated(chars: &[char], low: usize, high: usize) -> bool {
    let chain: String = chars[low..high].iter().collect();
    let parts: Vec<&str> = chain.split('-').collect();
    parts.len() >= 3 && parts[0].len() == 4 && parts[1..].iter().all(|part| part.len() <= 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn id() -> Id {
        "obs-abc".parse().expect("an observation id")
    }

    fn body(text: &str, quote: &str) -> Value {
        json!({
            "value": {"kind": "text", "statement": text},
            "basis": {
                "kind": "source",
                "selector": {"selector": {"type": "text_lines", "start_line": 3, "end_line": 4}},
                "text_quote": {"exact": quote},
            },
        })
    }

    fn warn(text: &str, quote: &str) -> Option<String> {
        unquoted_numbers_warning(id(), &body(text, quote))
    }

    #[test]
    fn a_drifted_number_warns_naming_it_and_the_lines() {
        let quote = "packed-chunk 4096 us | before 147.4 [146.8, 165.5]";
        let warning = warn("Before the change the 4096 case took 144.7 us.", quote)
            .expect("144.7 is in no quoted line");
        assert!(warning.contains("144.7"), "{warning}");
        assert!(warning.contains("lines 3-4"), "{warning}");
        assert!(warning.contains("--lines"), "{warning}");
        assert!(!warning.contains("4096 "), "4096 is quoted: {warning}");
    }

    #[test]
    fn a_number_the_quote_holds_does_not_warn() {
        assert_eq!(warn("It took 147.4 us.", "before 147.4 [146.8]"), None);
    }

    #[test]
    fn a_rounded_number_does_not_warn() {
        assert_eq!(warn("It took 144.7 us.", "before 144.723 [1.0]"), None);
        assert_eq!(warn("It took 144.8 us.", "before 144.783 [1.0]"), None);
        assert_eq!(warn("It took 10.0 us.", "before 9.96 [1.0]"), None);
        assert!(warn("It took 144.8 us.", "before 144.723 [1.0]").is_some());
    }

    #[test]
    fn a_unit_conversion_does_not_warn() {
        let quote = "calls=3264 begin_ns=7000403 finish_ns=536057859";
        assert_eq!(
            warn("7.00 ms starting against 536.06 ms for 3264 calls", quote),
            None
        );
    }

    #[test]
    fn thousands_separators_and_a_unicode_minus_are_one_number() {
        assert_eq!(warn("Sized 4,096 bytes.", "size 4096"), None);
        assert_eq!(warn("Sized 4096 bytes.", "size 4,096"), None);
        assert_eq!(warn("Moved \u{2212}31.0 ms.", "delta -31.0"), None);
        assert_eq!(warn("Moved by 1,234,567 ms.", "total 1234567"), None);
    }

    #[test]
    fn computed_numbers_do_not_warn() {
        let quote = "before 148.0 after 102.1";
        assert_eq!(
            warn("A ratio of 1.042x and 31.0% less; 1.50 times.", quote),
            None
        );
        assert_eq!(warn("31.04 percent less, 12.5 pp lower.", quote), None);
    }

    #[test]
    fn small_integers_and_names_with_numbers_do_not_warn() {
        let quote = "before 148.0 after 102.1";
        assert_eq!(
            warn(
                "Seven rounds on 2 cores, n=7, p50 and x86 at CPU 17.",
                quote
            ),
            None
        );
    }

    #[test]
    fn ids_hashes_dates_and_versions_do_not_warn() {
        let quote = "before 148.0 after 102.1";
        let text = "Recorded in obs-3hd at commit 0f893a71 on 2026-12-07 at 08:19:05, \
                    version 1.22.333, in December 2026.";
        assert_eq!(warn(text, quote), None);
    }

    #[test]
    fn a_hash_with_digits_then_hex_letters_is_an_identifier() {
        let quote = "run time 144.7 us";
        for hash in ["488587ae", "cf43da13", "570c3e29", "8fd80c94", "123456ab"] {
            let text = format!("Commit {hash} ran in 144.7 us");
            assert_eq!(warn(&text, quote), None, "{hash}");
        }
    }

    #[test]
    fn a_number_with_a_glued_unit_is_still_checked() {
        let quote = "run time 144.7 us";
        for text in [
            "It ran in 147.4us.",
            "It took 9.55ms.",
            "It sized 4096B.",
            "Commit 488587ae ran in 147.4 us",
        ] {
            assert!(warn(text, quote).is_some(), "{text}");
        }
        assert_eq!(warn("It ran in 144.7us.", quote), None);
    }

    #[test]
    fn a_number_in_a_later_quoted_passage_does_not_warn() {
        let mut value = body("It took 144.7 us and 98.25 us.", "before 144.723");
        value["basis"]["more_quotes"] = json!([
            {"selector": {"selector": {"start_line": 9, "end_line": 9}},
             "text_quote": {"exact": "after 98.25"}},
        ]);
        assert_eq!(unquoted_numbers_warning(id(), &value), None);
        value["value"]["statement"] = json!("It took 144.7 us and 98.99 us.");
        let warning = unquoted_numbers_warning(id(), &value).expect("98.99 is in no span");
        assert!(warning.contains("lines 3-4 and 9"), "{warning}");
    }

    #[test]
    fn no_quote_means_no_warning() {
        let value = json!({
            "value": {"kind": "text", "statement": "It took 144.7 us."},
            "basis": {"kind": "derived"},
        });
        assert_eq!(unquoted_numbers_warning(id(), &value), None);
    }
}
