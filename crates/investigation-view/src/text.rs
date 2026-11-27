//! Text rules the prototype wrote as regular expressions and string slices,
//! ported without a regex dependency. Each one names the prototype function
//! it ports (prototypes/case-viewer/generate.py).

use sha2::{Digest, Sha256};

fn word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn uuid_at(bytes: &[u8]) -> bool {
    // 8-4-4-4-12 lower-case hex.
    const SHAPE: [usize; 5] = [8, 4, 4, 4, 12];
    if bytes.len() < 36 {
        return false;
    }
    let mut at = 0;
    for (index, length) in SHAPE.iter().enumerate() {
        for _ in 0..*length {
            let byte = bytes[at];
            if !(byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) {
                return false;
            }
            at += 1;
        }
        if index < 4 {
            if bytes[at] != b'-' {
                return false;
            }
            at += 1;
        }
    }
    true
}

/// A full record ID: `kind_` and a UUID (`FULL_ID_RE`).
pub fn is_full_id(text: &str) -> bool {
    let Some((kind, rest)) = text.split_once('_') else {
        return false;
    };
    !kind.is_empty()
        && kind.bytes().all(|byte| byte.is_ascii_lowercase())
        && rest.len() == 36
        && uuid_at(rest.as_bytes())
}

/// The byte ranges of every record ID in `text` (`ID_RE`, with its `\b`s).
pub fn id_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let boundary = index == 0 || !text[..index].chars().next_back().is_some_and(word_char);
        if byte.is_ascii_lowercase() && boundary {
            let mut end = index;
            while end < bytes.len() && bytes[end].is_ascii_lowercase() {
                end += 1;
            }
            if end < bytes.len()
                && bytes[end] == b'_'
                && uuid_at(&bytes[end + 1..])
                && !text[end + 37..].chars().next().is_some_and(word_char)
            {
                out.push((index, end + 37));
                index = end + 37;
                continue;
            }
        }
        index += text[index..].chars().next().map_or(1, char::len_utf8);
    }
    out
}

/// Every record ID in `text`, in order.
pub fn ids_in(text: &str) -> Vec<String> {
    id_spans(text)
        .into_iter()
        .map(|(start, end)| text[start..end].to_owned())
        .collect()
}

/// `shlex.quote`.
pub fn shell_quote(text: &str) -> String {
    if text.is_empty() {
        return "''".into();
    }
    let safe = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c));
    if safe {
        text.into()
    } else {
        format!("'{}'", text.replace('\'', "'\"'\"'"))
    }
}

/// `shlex.join`.
pub fn shell_join<S: AsRef<str>>(argv: &[S]) -> String {
    argv.iter()
        .map(|part| shell_quote(part.as_ref()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Python's `str.split()`.
pub fn words(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

/// Python's `str.capitalize()`: the first character upper, the rest lower.
pub fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect(),
        None => String::new(),
    }
}

/// `text[:1].upper() + text[1:]`.
pub fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `text[:1].lower() + text[1:]`.
pub fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `re.sub(r"\([^)]*\)", "", text)`.
pub fn drop_parens(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        match rest[open..].find(')') {
            Some(close) => {
                out.push_str(&rest[..open]);
                rest = &rest[open + close + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// The first `n` characters (Python's `text[:n]`).
pub fn chars_prefix(text: &str, n: usize) -> &str {
    match text.char_indices().nth(n) {
        Some((at, _)) => &text[..at],
        None => text,
    }
}

/// `text.strip().rstrip(".")`.
fn trimmed(text: &str) -> &str {
    text.trim().trim_end_matches('.')
}

/// `brief_name`: a record's title cut at the first qualifier after three
/// words, and at `limit` words.
pub fn brief_name(text: &str, limit: usize) -> String {
    let mut t = trimmed(text);
    let cut = [" for ", " from ", " before ", " on ", " during ", ", "]
        .iter()
        .filter_map(|sep| t.find(sep))
        .filter(|&at| at > 0 && words(&t[..at]).len() >= 3)
        .min();
    if let Some(at) = cut {
        t = &t[..at];
    }
    let parts = words(t);
    let mut out = parts[..parts.len().min(limit)].join(" ");
    if parts.len() > limit {
        out.push('…');
    }
    out
}

/// `first_words`: the first `n` words, with an ellipsis when there are more.
pub fn first_words(text: &str, n: usize) -> String {
    let parts = words(trimmed(text));
    let mut out = parts[..parts.len().min(n)].join(" ");
    if parts.len() > n {
        out.push('…');
    }
    out
}

/// `place_name`: a short place or instrument name from a test's environment
/// field, e.g. "Trail camera TC-40 on the pavilion roof, night of …" gives
/// "trail camera".
pub fn place_name(environment: &str) -> Option<String> {
    let first = environment.split(',').next().unwrap_or_default();
    let mut t = drop_parens(first).trim().to_owned();
    for sep in [" on ", " by ", " for ", " at ", " in "] {
        if let Some(at) = t.find(sep).filter(|&at| at > 0) {
            t.truncate(at);
        }
    }
    let mut kept: Vec<String> = words(&t)
        .into_iter()
        .filter(|word| !word.chars().any(|c| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect();
    // "build-7c2b and bypassed callback queue" loses its build number; the
    // "and" it leaves at the front joins nothing.
    const CONNECTIVES: &[&str] = &[
        "and", "or", "with", "of", "the", "a", "an", "to", "from", "via", "plus", "but", "nor",
    ];
    while kept
        .first()
        .is_some_and(|w| CONNECTIVES.contains(&w.to_lowercase().as_str()))
    {
        kept.remove(0);
    }
    while kept
        .last()
        .is_some_and(|w| CONNECTIVES.contains(&w.to_lowercase().as_str()))
    {
        kept.pop();
    }
    if kept.is_empty() {
        return None;
    }
    if kept.len() == 1 || kept[1].chars().next().is_some_and(char::is_lowercase) {
        kept[0] = lower_first(&kept[0]);
    }
    kept.truncate(5);
    Some(kept.join(" "))
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// `\b(\d{1,2} (?:January|…|December))\b`: the leftmost day and month.
pub fn day_month(text: &str) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for month in MONTHS {
        let needle = format!(" {month}");
        let mut from = 0;
        while let Some(found) = text[from..].find(&needle) {
            let space = from + found;
            from = space + 1;
            let after = space + needle.len();
            if text[after..].chars().next().is_some_and(word_char) {
                continue;
            }
            let digits = text[..space]
                .bytes()
                .rev()
                .take_while(u8::is_ascii_digit)
                .count();
            if !(1..=2).contains(&digits) {
                continue;
            }
            let start = space - digits;
            if text[..start].chars().next_back().is_some_and(word_char) {
                continue;
            }
            if best.as_ref().is_none_or(|(at, _)| start < *at) {
                best = Some((start, text[start..after].to_owned()));
            }
        }
    }
    best.map(|(_, text)| text)
}

/// `when`: a recorded_at timestamp as people read it, "26 Nov 2026, 18:34 UTC".
pub fn when(timestamp: &str) -> Option<String> {
    let bytes = timestamp.as_bytes();
    let digits = |range: std::ops::Range<usize>| {
        bytes
            .get(range.clone())
            .filter(|part| part.iter().all(u8::is_ascii_digit))
            .map(|_| &timestamp[range])
    };
    let year = digits(0..4)?;
    let month = digits(5..7)?;
    let day = digits(8..10)?;
    let hour = digits(11..13)?;
    let minute = digits(14..16)?;
    if bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'T' || bytes[13] != b':' {
        return None;
    }
    let names = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let name = names.get(month.parse::<usize>().ok()?.checked_sub(1)?)?;
    let day: u32 = day.parse().ok()?;
    Some(format!("{day} {name} {year}, {hour}:{minute} UTC"))
}

/// `ordinal`: 1st, 2nd, … and "latest" for the last of several.
pub fn ordinal(index: usize, count: usize) -> String {
    if index + 1 == count && count > 1 {
        return "latest".into();
    }
    let k = index + 1;
    let suffix = if (10..=20).contains(&(k % 100)) {
        "th"
    } else {
        match k % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{k}{suffix}")
}

const BASE36: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// `terse_hash`, a port of terseid::hash: SHA-256, the first 8 bytes as a
/// big-endian u64, base36, cut or zero-padded to `length`; at 4 or more
/// characters at least one digit.
pub fn terse_hash(text: &str, length: usize) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&digest[..8]);
    let value = u64::from_be_bytes(first);
    let mut encoded = Vec::new();
    let mut rest = value;
    while rest > 0 {
        encoded.push(BASE36[(rest % 36) as usize]);
        rest /= 36;
    }
    if encoded.is_empty() {
        encoded.push(b'0');
    }
    encoded.reverse();
    let encoded = String::from_utf8(encoded).expect("base36 is ASCII");
    let mut out = if encoded.len() >= length {
        encoded[..length].to_owned()
    } else {
        format!("{encoded:0>length$}")
    };
    if length >= 4 && !out.bytes().any(|byte| byte.is_ascii_digit()) {
        out.pop();
        out.push_str(&(value % 10).to_string());
    }
    out
}

/// `birthday_length`: the shortest length whose collision chance is below a quarter.
pub fn birthday_length(count: usize) -> usize {
    for length in 3..=8 {
        let space = 36f64.powi(length as i32);
        let count = count as f64;
        if 1.0 - (-(count * count) / (2.0 * space)).exp() < 0.25 {
            return length;
        }
    }
    8
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "obs_01a21923-1ed3-70c0-bdbe-e5b5fe1882cc";

    #[test]
    fn finds_ids_at_word_boundaries_only() {
        assert!(is_full_id(ID));
        assert!(!is_full_id("obs_01a21923"));
        // As the prototype's `\b[a-z]+_UUID\b`: a longer kind is its own ID,
        // a word character after the UUID is not an ID.
        let text = format!("see {ID}, and x{ID} and ({ID}) and {ID}9");
        let found = ids_in(&text);
        assert_eq!(found, vec![ID.to_owned(), format!("x{ID}"), ID.to_owned()]);
        assert!(ids_in(&format!("{ID}a")).is_empty());
    }

    #[test]
    fn quotes_like_shlex() {
        assert_eq!(shell_quote("a/b-c.d"), "a/b-c.d");
        assert_eq!(shell_quote("it's"), "'it'\"'\"'s'");
        assert_eq!(shell_quote(""), "''");
        assert_eq!(shell_join(&["note", "YOUR NOTE"]), "note 'YOUR NOTE'");
    }

    #[test]
    fn short_names_follow_the_prototype_rules() {
        assert_eq!(
            place_name("Trail camera TC-40 on the pavilion roof, night of 13 October 2026")
                .as_deref(),
            Some("trail camera")
        );
        assert_eq!(
            brief_name(
                "Bowling club sprinkler controller log for October, exported",
                9
            ),
            "Bowling club sprinkler controller log"
        );
        assert_eq!(
            first_words("One two three four five six.", 5),
            "One two three four five…"
        );
        assert_eq!(
            day_month("St Brigid's cold room, 10 November 2026").as_deref(),
            Some("10 November")
        );
        assert_eq!(day_month("110 November"), None);
        assert_eq!(
            drop_parens("Keep fridges (do-nothing baseline) now"),
            "Keep fridges  now"
        );
    }

    #[test]
    fn times_and_ordinals_read_as_words() {
        assert_eq!(
            when("2026-11-26T18:34:26.011247690Z").as_deref(),
            Some("26 Nov 2026, 18:34 UTC")
        );
        assert_eq!(when("yesterday"), None);
        assert_eq!(ordinal(0, 3), "1st");
        assert_eq!(ordinal(1, 3), "2nd");
        assert_eq!(ordinal(2, 3), "latest");
        assert_eq!(ordinal(10, 20), "11th");
        assert_eq!(ordinal(0, 1), "1st");
    }

    #[test]
    fn handles_match_terseid() {
        // Values the prototype's Python port produced for the gate cases.
        assert_eq!(birthday_length(83), 3);
        assert_eq!(terse_hash("x", 3).len(), 3);
        assert!(terse_hash("x", 5).bytes().any(|b| b.is_ascii_digit()));
    }
}
