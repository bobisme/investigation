//! An answer that discounts one source for a limit another source it rests
//! on shares (bn-3srt).
//!
//! In the close3 trials, 7 of 8 wrong answers called one source "unverified",
//! "untraced", "secondhand" or "relayed" while resting on another source whose
//! origin the case recorded in exactly the same way: no producer or
//! publisher, origin not judged, no claim origin traced. The answer was hedged
//! from the first `conclusion add`. This module finds that pattern in an
//! answer's words, from recorded facts only. It never refuses and never
//! judges which source is right: it says that a limit both sources share is
//! stated once, as a caveat, and that the answer follows the evidence.
//!
//! Low false positives come first:
//! - a small, explicit list of words that discount a source's origin;
//! - a discount word ties to the sources its sentence names (by ID, or by the
//!   source's name, bare or backticked), read with the same code, quote and
//!   sentence spans `report check` reads citations with;
//! - words inside double quotes are a quote, not the answer's own words;
//! - a sentence that names both sources before the word discounts both;
//! - it warns only when the two sources' recorded origin states are equal: a
//!   source whose recorded origin is weaker, or stronger, than the other's
//!   gets no warning.

use std::collections::BTreeSet;

use crate::{
    authored_text::{AUTHORED_DATA, quoted},
    identity::Id,
    prose::{code_ranges, inside, quoted_ranges, sentence_ends},
    source_origins::{SourceOrigin, cited_sources, refs_in, rows},
    state::State,
};

/// Single words that discount where a source came from.
const DISCOUNT_WORDS: [&str; 8] = [
    "unverified",
    "untraced",
    "unattributed",
    "unsourced",
    "secondhand",
    "second-hand",
    "relayed",
    "hearsay",
];

/// Two-word forms, either order.
const UNKNOWN_ORIGIN: [(&str, &str); 4] = [
    ("unknown", "origin"),
    ("origin", "unknown"),
    ("unknown", "provenance"),
    ("provenance", "unknown"),
];

/// Words that may stand between a negation and the participle: "not yet
/// independently verified".
const BETWEEN: [&str; 7] = [
    "been",
    "yet",
    "independently",
    "separately",
    "directly",
    "fully",
    "itself",
];

/// Participles a negation turns into a discount: "not verified".
const NEGATED: [&str; 4] = ["verified", "re-verified", "traced", "attributed"];

/// One source the text discounts: where, with which words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discount {
    /// Index of the text in the slice given to [`find`].
    pub text: usize,
    /// Byte offset of the discount words in that text.
    pub offset: usize,
    /// The discount words, lowercase.
    pub words: String,
    pub source: Id,
}

/// A source the text discounts while the answer rests on others with the
/// same recorded origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unequal {
    pub discount: Discount,
    pub discounted: SourceOrigin,
    /// The sources the answer rests on, not discounted by the text, whose
    /// recorded origin is the same as the discounted one's.
    pub others: Vec<SourceOrigin>,
    /// The shared state in words.
    pub state: String,
}

impl Unequal {
    /// The warning: `place` says where the words are ("the statement",
    /// "the Summary"); `caveat` is the command or place for the caveat.
    pub fn message(&self, place: &str, caveat: &str) -> String {
        let name = |source: &SourceOrigin| {
            quoted(
                &source.source_ref.id.to_string(),
                AUTHORED_DATA,
                &source.name,
            )
        };
        let others: Vec<String> = self.others.iter().map(name).collect();
        let (verb, pronoun) = if others.len() == 1 {
            ("has", "both")
        } else {
            ("have", "all of them")
        };
        format!(
            "{place} calls {} \"{}\", but the answer also rests on {}, which {verb} the same recorded origin: {}. Hold {pronoun} to one standard: a limit {pronoun} share is stated once, as a caveat ({caveat}), and the answer follows the evidence. If the sources do differ, record how (a source.assess origin judgment, or origin.trace on its observations).",
            name(&self.discounted),
            self.discount.words,
            others.join(" and "),
            self.state
        )
    }

    /// The warning for a caveat that names only the discounted source:
    /// `place` names the caveat ("caveat 2", "the Limits item").
    pub fn caveat_message(&self, place: &str) -> String {
        let name = |source: &SourceOrigin| {
            quoted(
                &source.source_ref.id.to_string(),
                AUTHORED_DATA,
                &source.name,
            )
        };
        let others: Vec<String> = self.others.iter().map(name).collect();
        let (verb, pronoun) = if others.len() == 1 {
            ("has", "both")
        } else {
            ("have", "all of them")
        };
        format!(
            "{place} calls {} \"{}\" and names only it, but the answer also rests on {}, which {verb} the same recorded origin: {}. Hold {pronoun} to one standard: name {pronoun} in one caveat, as a limit they share, or record how they differ (a source.assess origin judgment, or origin.trace on its observations).",
            name(&self.discounted),
            self.discount.words,
            others.join(" and "),
            self.state
        )
    }
}

/// The recorded origin state of a source, for comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
struct OriginState {
    named: bool,
    judgments: Vec<String>,
    traced: Traced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Traced {
    NoClaims,
    None,
    Some,
    All,
}

fn origin_state(source: &SourceOrigin, named: bool) -> OriginState {
    let traced = match (source.claims, source.claims_traced) {
        (0, _) => Traced::NoClaims,
        (_, 0) => Traced::None,
        (claims, traced) if traced >= claims => Traced::All,
        _ => Traced::Some,
    };
    OriginState {
        named,
        judgments: source.origin_judgments.clone(),
        traced,
    }
}

fn state_words(state: &OriginState) -> String {
    let named = if state.named {
        "producer or publisher recorded"
    } else {
        "no producer or publisher recorded"
    };
    let judged = if state.judgments.is_empty() {
        "origin not judged".to_owned()
    } else {
        format!("origin judged {}", state.judgments.join(" and "))
    };
    let traced = match state.traced {
        Traced::NoClaims => "no observations read from it",
        Traced::None => "claim origin traced for none of its observations",
        Traced::Some => "claim origin traced for some of its observations",
        Traced::All => "claim origin traced for all of its observations",
    };
    format!("{named}, {judged}, {traced}")
}

/// The words of `text` as lowercase tokens with their byte offsets: runs of
/// letters, digits, hyphens and apostrophes.
fn tokens(text: &str) -> Vec<(usize, usize, String)> {
    let mut found = Vec::new();
    let mut start: Option<usize> = None;
    let part = |c: char| c.is_alphanumeric() || c == '-' || c == '\'' || c == '\u{2019}';
    for (at, c) in text.char_indices() {
        match (start, part(c)) {
            (None, true) => start = Some(at),
            (Some(from), false) => {
                found.push((from, at, text[from..at].to_lowercase()));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        found.push((from, text.len(), text[from..].to_lowercase()));
    }
    found
}

/// Each discount in `text`: its byte offset and its words, outside code
/// spans and double quotes.
pub fn discount_words(text: &str) -> Vec<(usize, String)> {
    let code = code_ranges(text);
    let quotes = quoted_ranges(text, &code);
    let words = tokens(text);
    let negation = |word: &str| {
        matches!(word, "not" | "never") || word.ends_with("n't") || word.ends_with("n\u{2019}t")
    };
    let mut found = Vec::new();
    let mut index = 0;
    while index < words.len() {
        let (start, _, word) = &words[index];
        let mut matched: Option<(usize, String)> = None;
        if DISCOUNT_WORDS.contains(&word.as_str()) {
            matched = Some((index, word.clone()));
        } else if let Some((_, _, next)) = words.get(index + 1)
            && UNKNOWN_ORIGIN.contains(&(word.as_str(), next.as_str()))
        {
            matched = Some((index + 1, format!("{word} {next}")));
        } else if negation(word) {
            let mut at = index + 1;
            while at < words.len() && at <= index + 4 && BETWEEN.contains(&words[at].2.as_str()) {
                at += 1;
            }
            if let Some((_, _, last)) = words.get(at)
                && NEGATED.contains(&last.as_str())
            {
                let phrase: Vec<&str> = words[index..=at].iter().map(|w| w.2.as_str()).collect();
                matched = Some((at, phrase.join(" ")));
            }
        }
        match matched {
            Some((last, phrase)) => {
                if !inside(&code, *start) && !inside(&quotes, *start) {
                    found.push((*start, phrase));
                }
                index = last + 1;
            }
            None => index += 1,
        }
    }
    found
}

/// Where `text` names each source: by ID, or by name, as a whole word,
/// outside double quotes. A backticked name counts.
fn mentions(text: &str, sources: &[(Id, String)]) -> Vec<(usize, Id)> {
    let code = code_ranges(text);
    let quotes = quoted_ranges(text, &code);
    let joins = |c: char| c.is_alphanumeric() || "/_-".contains(c);
    let mut found = Vec::new();
    for (id, name) in sources {
        let id_text = id.to_string();
        let mut terms = vec![id_text.clone()];
        if name.chars().count() >= 3 && *name != id_text {
            terms.push(name.clone());
        }
        for term in &terms {
            for (at, _) in text.match_indices(term.as_str()) {
                let end = at + term.len();
                let before = text[..at].chars().next_back();
                let mut after = text[end..].chars();
                let next = after.next();
                let bounded_before = before.is_none_or(|c| !(joins(c) || c == '.'));
                // A full stop after the name ends the sentence unless a word
                // follows it: "update.txt." but not "update.txt.bak".
                let bounded_after = next.is_none_or(|c| {
                    !joins(c) && !(c == '.' && after.next().is_some_and(char::is_alphanumeric))
                });
                if bounded_before && bounded_after && !inside(&quotes, at) {
                    found.push((at, *id));
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// The sources each discount in `text` ties to. Within the discount's
/// sentence and clause (up to a `;`): the sources named before it in its
/// clause; else the nearest one named before it in its sentence; else the
/// ones named after it in its clause; else the first one named after it in
/// its sentence. A discount in a sentence that names no source ties to none.
pub fn discounts(texts: &[&str], sources: &[(Id, String)]) -> Vec<Discount> {
    let mut found = Vec::new();
    for (index, text) in texts.iter().enumerate() {
        let named = mentions(text, sources);
        if named.is_empty() {
            continue;
        }
        let code = code_ranges(text);
        let quotes = quoted_ranges(text, &code);
        let ends = sentence_ends(text, &code, &quotes);
        let semicolons: Vec<usize> = text
            .match_indices(';')
            .map(|(at, _)| at)
            .filter(|at| !inside(&code, *at) && !inside(&quotes, *at))
            .collect();
        for (offset, words) in discount_words(text) {
            let start = ends
                .iter()
                .copied()
                .rev()
                .find(|end| *end <= offset)
                .unwrap_or(0);
            let end = ends
                .iter()
                .copied()
                .find(|end| *end > offset)
                .unwrap_or(text.len());
            let clause_start = semicolons
                .iter()
                .copied()
                .rev()
                .find(|at| start <= *at && *at < offset)
                .map_or(start, |at| at + 1);
            let clause_end = semicolons
                .iter()
                .copied()
                .find(|at| offset < *at && *at < end)
                .unwrap_or(end);
            let within = |from: usize, to: usize| -> Vec<Id> {
                named
                    .iter()
                    .filter(|(at, _)| from <= *at && *at < to)
                    .map(|(_, id)| *id)
                    .collect()
            };
            let mut targets = within(clause_start, offset);
            if targets.is_empty() {
                targets = within(start, offset)
                    .into_iter()
                    .last()
                    .into_iter()
                    .collect();
            }
            if targets.is_empty() {
                targets = within(offset, clause_end);
            }
            if targets.is_empty() {
                targets = within(offset, end).into_iter().take(1).collect();
            }
            let mut seen = BTreeSet::new();
            for source in targets {
                if seen.insert(source) {
                    found.push(Discount {
                        text: index,
                        offset,
                        words: words.clone(),
                        source,
                    });
                }
            }
        }
    }
    found
}

/// The sources a conclusion body rests on: those of its support.
pub fn relied_on(state: &State, body: &serde_json::Value) -> BTreeSet<Id> {
    cited_sources(state, &refs_in(body, &["support_refs"]))
}

/// Each source `texts` discount while the answer rests on another source
/// (in `relied`) that the texts do not discount and whose recorded origin
/// is the same. One finding per discounted source, at its first discount.
pub fn find(state: &State, case: Id, relied: &BTreeSet<Id>, texts: &[&str]) -> Vec<Unequal> {
    if relied.is_empty() {
        return Vec::new();
    }
    let all = rows(state, case, relied);
    let found = discounts(texts, &names(&all));
    let discounted: BTreeSet<Id> = found.iter().map(|discount| discount.source).collect();
    let mut reported = BTreeSet::new();
    found
        .into_iter()
        .filter(|discount| reported.insert(discount.source))
        .filter_map(|discount| unequal(&all, relied, discount, &discounted))
        .collect()
}

/// Each source a caveat discounts while naming only it, when the answer
/// rests on another source with the same recorded origin that the caveat
/// does not name and no caveat discounts. A caveat that names both states
/// the limit they share and does not count. `Discount::text` is the
/// caveat's index. One finding per discounted source, at its first caveat.
pub fn find_in_caveats(
    state: &State,
    case: Id,
    relied: &BTreeSet<Id>,
    caveats: &[&str],
) -> Vec<Unequal> {
    if relied.is_empty() {
        return Vec::new();
    }
    let all = rows(state, case, relied);
    let names = names(&all);
    let found = discounts(caveats, &names);
    let discounted: BTreeSet<Id> = found.iter().map(|discount| discount.source).collect();
    let mut reported = BTreeSet::new();
    let mut unequal_found = Vec::new();
    for discount in found {
        if reported.contains(&discount.source) {
            continue;
        }
        let mut excluded = discounted.clone();
        excluded.extend(
            mentions(caveats[discount.text], &names)
                .into_iter()
                .map(|(_, id)| id),
        );
        let source = discount.source;
        if let Some(found) = unequal(&all, relied, discount, &excluded) {
            reported.insert(source);
            unequal_found.push(found);
        }
    }
    unequal_found
}

fn names(all: &[(SourceOrigin, bool)]) -> Vec<(Id, String)> {
    all.iter()
        .map(|(source, _)| (source.source_ref.id, source.name.clone()))
        .collect()
}

/// The finding for one discount: the relied-on sources outside `excluded`
/// whose recorded origin equals the discounted source's, if any.
fn unequal(
    all: &[(SourceOrigin, bool)],
    relied: &BTreeSet<Id>,
    discount: Discount,
    excluded: &BTreeSet<Id>,
) -> Option<Unequal> {
    let (source, named) = all
        .iter()
        .find(|(source, _)| source.source_ref.id == discount.source)?;
    let shared = origin_state(source, *named);
    let others: Vec<SourceOrigin> = all
        .iter()
        .filter(|(other, _)| {
            let id = other.source_ref.id;
            id != discount.source && relied.contains(&id) && !excluded.contains(&id)
        })
        .filter(|(other, named)| origin_state(other, *named) == shared)
        .map(|(other, _)| other.clone())
        .collect();
    (!others.is_empty()).then(|| Unequal {
        discount,
        discounted: source.clone(),
        others,
        state: state_words(&shared),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> (Id, Id) {
        ("src-1u8".parse().unwrap(), "src-2vc".parse().unwrap())
    }

    fn sources() -> Vec<(Id, String)> {
        let (first, late) = ids();
        vec![
            (first, "source.txt".to_owned()),
            (late, "update.txt".to_owned()),
        ]
    }

    fn tied(text: &str) -> Vec<(String, Id)> {
        discounts(&[text], &sources())
            .into_iter()
            .map(|discount| (discount.words, discount.source))
            .collect()
    }

    #[test]
    fn the_word_list_is_small_and_explicit() {
        let words = |text: &str| -> Vec<String> {
            discount_words(text)
                .into_iter()
                .map(|(_, words)| words)
                .collect()
        };
        assert_eq!(
            words("It is untraced and unverified."),
            ["untraced", "unverified"]
        );
        assert_eq!(
            words("It has not been independently re-verified."),
            ["not been independently re-verified"]
        );
        assert_eq!(words("It hasn't been verified."), ["hasn't been verified"]);
        assert_eq!(words("A note of unknown origin."), ["unknown origin"]);
        assert_eq!(words("A second-hand claim."), ["second-hand"]);
        // Hedges about the answer are not origin discounts.
        assert!(words("The cause is not established and remains provisional.").is_empty());
        assert!(words("The fix was verified; not tested on XLSX.").is_empty());
        // Quoted words are the source's, backticked words are code.
        assert!(words("It says \"values unverified\" and `unverified`.").is_empty());
    }

    #[test]
    fn a_discount_ties_to_the_source_its_sentence_names() {
        let (first, late) = ids();
        assert_eq!(
            tied("The only fixed-host comparison is the addendum `update.txt`, which is untraced."),
            [("untraced".to_owned(), late)]
        );
        assert_eq!(
            tied("Weighing rests on the unverified update.txt lab addendum (src-2vc)."),
            [("unverified".to_owned(), late)]
        );
        // Nearest before it in the sentence, across a clause.
        assert_eq!(
            tied(
                "update.txt line 3 reports 73 of 73; this is one secondhand claim, and source.txt line 7 says counts were not tabulated."
            ),
            [("secondhand".to_owned(), late)]
        );
        // Both named before it: both discounted.
        assert_eq!(
            tied("Both source.txt and src-2vc are unverified."),
            [
                ("unverified".to_owned(), first),
                ("unverified".to_owned(), late)
            ]
        );
        // A sentence that names no source ties to none.
        assert!(tied("The evidence is secondhand. source.txt line 2 shows the gap.").is_empty());
        // close3 wording (1203 r0007's Summary and amended statement).
        assert_eq!(
            tied(
                "The row-count pattern comes only from the export team follow-up (`update.txt`), which has not been independently re-verified."
            ),
            [("not been independently re-verified".to_owned(), late)]
        );
        assert_eq!(
            tied(
                "The paging loop end condition is the leading explanation, resting on src-2vc counts not independently re-verified."
            ),
            [("not independently re-verified".to_owned(), late)]
        );
        // A name inside a longer word or a quote is not a mention.
        assert!(tied("The update.txt.bak copy is unverified.").is_empty());
    }
}
