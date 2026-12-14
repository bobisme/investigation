//! Comparisons already expressed by a single text observation. Match literal
//! pairs only. Do not join unrelated passages, estimate or convert values.
use super::{Evidence, Style, fields};
use investigation_core::{
    command::RevisionRef,
    derivation,
    evidence::{ArtifactAvailability, MeasurementValidity},
    identity::{Id, Kind},
    measurement_ops,
    state::Record,
};
use regex::Regex;
use std::{cell::LazyCell, collections::BTreeSet, fmt::Write, sync::LazyLock};

const NUM: &str = r"(?:[0-9]{1,3}(?:,[0-9]{3})+|[0-9]+)(?:\.[0-9]+)?";
const UNIT: &str = r"(?:ns|us|µs|μs|ms|s|microseconds|milliseconds|nanoseconds|seconds|bytes|KiB|MiB|GiB|B|cycles|instructions|fuel|%)";

fn pattern(template: &str) -> Regex {
    Regex::new(&template.replace("<n>", NUM).replace("<u>", UNIT))
        .expect("literal comparison pattern")
}

static BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"^(?:(.{1,72}): +)?before=(<n>) *(<u>) +after=(<n>) *(<u>)(?:$|[ ;,])")
});
static ARROW: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"^(.{1,72}): +(<n>) *(<u>)? *(?:->|→|⇒) *(<n>) *(<u>)(?:$|[;, ]|\.$)")
});
static CHANGE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r" from (<n>) *(<u>)? to (<n>) *(<u>)(?:$|[;, )]|\.(?: |$))"));
static VERB: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)(?:^| )(?:cut|cuts|fell|falls|decreased|decreases|lowered|lowers|raised|raises|moved|rose|rises|grew|increased|increases|dropped|drops|changed|reduced|reduces|improved|improves|goes|went) ",
    )
});
static CAUTION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)(?:^|[^a-z])(?:not|no|never|unmatched|different|would|could|might|may|if|estimated?|expected|predicted|projected|target|between|range|varies|varied|simulated|hypothetical|invalid|roughly|about|approx|assume|instead|incomparable|forecast|predictions?|didn.t|wouldn.t|isn.t|mismatched|unrelated|versus|vs)(?:[^a-z]|$)",
    )
});
static MEDIAN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(.{1,60}) ([a-zA-Z0-9_-]+): median=(<n>) *(<u>)$"));
static METRIC: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?:^| +)(cyc-med|cycles|instructions|instr|dispatches/run|bytes|ns/call) +(<n>) +-> +(<n>)(?:$| +\()",
    )
});
static ARMS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"^([A-Za-z0-9_./+-]+) +(base|before|mine|candidate|after|new) +(cycles|instructions|instr|bytes|ns/call) +(<n>)(?:$| +[a-z])",
    )
});
static MORE_CHANGE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?:^| )(<n>) *(?:<u>)? (?:to|->|→) [0-9]"));
static HEADER_UNIT: LazyLock<Regex> = LazyLock::new(|| pattern(r"^<u>$"));
static CELL: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(<n>) *(<u>)?$"));

/// Only short data labels can be copied into an offered Markdown fence.
fn safe(s: &str) -> bool {
    s.len() <= 96
        && s.chars().any(char::is_alphanumeric)
        && s.chars()
            .all(|c| c.is_alphanumeric() || " /._()+-%=".contains(c))
}

struct Pair {
    name: String,
    a: String,
    b: String,
    unit: String,
}
impl Pair {
    fn new(name: &str, a: &str, ua: Option<&str>, b: &str, unit: &str) -> Option<Self> {
        if !safe(name) || ua.is_some_and(|u| u != unit) || CAUTION.is_match(name) {
            return None;
        }
        Some(Self {
            name: name.to_owned(),
            a: a.replace(',', ""),
            b: b.replace(',', ""),
            unit: match unit {
                "instr" => "instructions",
                "cyc-med" => "median cycles",
                _ => unit,
            }
            .to_owned(),
        })
    }
}

/// A three-column benchmark table. Require an explicit direction and a
/// shared unit in the headers or the cells. Never silently drop a bad row.
fn table(text: &str) -> Option<Vec<Pair>> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let first = lines.next()?;
    let delim = ['\t', '|', ','].into_iter().find(|d| first.contains(*d))?;
    let split = |s: &str| fields(s.trim().trim_matches('|'), delim).ok();
    let head = split(first)?;
    let [key, old, new] = head.as_slice() else {
        return None;
    };
    if !matches!(
        key.to_ascii_lowercase().as_str(),
        "workload" | "benchmark" | "name" | "task" | "case" | "metric" | "size" | "scenario"
    ) {
        return None;
    }
    let old = old
        .replace("Before", "before")
        .replace("Baseline", "baseline");
    let new = new
        .replace("After", "after")
        .replace("Candidate", "candidate");
    let suffix = old
        .strip_prefix("before")
        .and_then(|s| new.strip_prefix("after").filter(|other| s == *other))
        .or_else(|| {
            old.strip_prefix("baseline")
                .and_then(|s| new.strip_prefix("candidate").filter(|other| s == *other))
        })?;
    let header_unit = suffix.trim_matches(['_', ' ', '(', ')', '[', ']']);
    if !header_unit.is_empty() && !HEADER_UNIT.is_match(header_unit) {
        return None;
    }
    let mut rows = Vec::new();
    for line in lines {
        let cells = split(line)?;
        let [name, x, y] = cells.as_slice() else {
            return None;
        };
        if rows.is_empty()
            && cells
                .iter()
                .all(|s| s.contains("---") && s.chars().all(|c| matches!(c, '-' | ':')))
        {
            continue;
        }
        if rows.len() >= 6 {
            return None;
        }
        let a = CELL.captures(x)?;
        let b = CELL.captures(y)?;
        let unit = if header_unit.is_empty() {
            a.get(2)?.as_str()
        } else {
            header_unit
        };
        if a.get(2).is_some() != b.get(2).is_some() || b.get(2).is_some_and(|u| u.as_str() != unit)
        {
            return None;
        }
        rows.push(Pair::new(
            name,
            &a[1],
            a.get(2).map(|u| u.as_str()),
            &b[1],
            unit,
        )?);
    }
    Some(rows)
}

fn pairs(text: &str, description: &str) -> Option<Vec<Pair>> {
    if let Some(rows) = table(text) {
        return Some(rows);
    }
    let mut rows = Vec::new();
    let mut lines = text.lines().map(str::trim);
    let mut variant = None;
    while let Some(line) = lines.next() {
        if let Some((name, rest)) = line.split_once(' ')
            && let Some(first) = METRIC.captures(rest.trim_start())
            && first.get(0)?.start() == 0
        {
            // A benchmark row may show several metrics. Only use the
            // column the observation actually names.
            let mut columns = METRIC.captures_iter(rest);
            let mut selected = columns.by_ref().filter(|m| {
                let metric = match &m[1] {
                    "instr" => "instructions",
                    "cyc-med" => "cycles",
                    "dispatches/run" => "dispatches",
                    unit => unit,
                };
                description.contains(metric)
            });
            let m = match (selected.next(), selected.next()) {
                (Some(m), None) => m,
                (None, None) if rest.matches("->").count() == 1 => first,
                _ => return None,
            };
            rows.push(Pair::new(name, &m[2], None, &m[3], &m[1])?);
        } else if let Some(m) = ARMS.captures(line) {
            let n = ARMS.captures(lines.next()?)?;
            if !matches!(&m[2], "base" | "before")
                || matches!(&n[2], "base" | "before")
                || m[1] != n[1]
                || m[3] != n[3]
                || variant.is_some_and(|v| v != &n[2])
            {
                return None;
            }
            variant = Some(n.get(2)?.as_str());
            rows.push(Pair::new(&m[1], &m[4], None, &n[4], &m[3])?);
        } else if let Some(m) = MEDIAN.captures(line)
            && &m[2] == "before"
        {
            let n = MEDIAN.captures(lines.next()?)?;
            if m[1] != n[1] || &n[2] == "before" || variant.is_some_and(|v| v != &n[2]) {
                return None;
            }
            variant = Some(n.get(2)?.as_str());
            rows.push(Pair::new(&m[1], &m[3], Some(&m[4]), &n[3], &n[4])?);
        } else if let Some(m) = BEFORE.captures(line).or_else(|| ARROW.captures(line)) {
            let name = m.get(1).map_or("Before and after", |s| s.as_str());
            rows.push(Pair::new(
                name,
                &m[2],
                m.get(3).map(|u| u.as_str()),
                &m[4],
                &m[5],
            )?);
        } else if line.contains("before=")
            || line.contains(" -> ")
            || line.contains(" → ")
            || (line.contains(" before ")
                && line.contains(", ")
                && line.chars().any(|c| c.is_ascii_digit()))
        {
            return None;
        }
    }
    Some(rows)
}

/// A single directionally stated change. "A vs B" is intentionally
/// insufficient, as are ranges, conversions and unrelated bare numbers.
fn prose(statement: &str) -> Option<Pair> {
    if CAUTION.is_match(statement) || statement.matches(" from ").count() != 1 {
        return None;
    }
    let m = CHANGE.captures(statement)?;
    let found = m.get(0)?;
    let suffix = &statement[found.end()..];
    if MORE_CHANGE.is_match(suffix)
        || suffix.starts_with(['-', '–', '/'])
        || suffix.starts_with("to ")
    {
        return None;
    }
    let prefix = &statement[..found.start()];
    let clause = prefix.rsplit([';', ':', ',', '.']).next()?.trim();
    let context = format!("{clause} ");
    let verb = VERB.find(&context)?;
    let subject = context[verb.end()..].trim();
    let name = if subject.is_empty() {
        context[..verb.start()].trim()
    } else {
        subject
    };
    let name = name.strip_prefix("The ").unwrap_or(name);
    let mut pair = Pair::new(name, &m[1], m.get(2).map(|u| u.as_str()), &m[3], &m[4])?;
    if let Some(rest) = suffix.strip_prefix("per ") {
        let scale = rest.split(|c: char| !c.is_ascii_alphabetic()).next()?;
        if !matches!(
            scale,
            "call"
                | "run"
                | "row"
                | "item"
                | "request"
                | "operation"
                | "iteration"
                | "batch"
                | "compile"
        ) {
            return None;
        }
        let _ = write!(pair.unit, " per {scale}");
    }
    Some(pair)
}

pub(super) struct Reported {
    title: String,
    unit: String,
    data: Vec<(String, String)>,
    pub refs: [Id; 3],
    matrix: bool,
}
impl Reported {
    pub fn matches(
        &self,
        style: Style,
        unit: &str,
        series: Option<&str>,
        data: &[(String, String)],
    ) -> bool {
        let correct = if self.matrix {
            style == Style::Heat && series == Some("Before, After")
        } else {
            style == Style::Bars && series.is_none()
        };
        correct && unit == self.unit && data == self.data
    }
    fn spec(&self) -> String {
        let mut s = format!(
            "title: {}\nsource: {}\nunit: {}\n",
            self.title, self.refs[0], self.unit
        );
        if self.matrix {
            s.push_str("type: heatmap\nseries: Before, After\n");
        }
        s.push_str("data:\n");
        for (k, v) in &self.data {
            let _ = writeln!(s, "  {k}: {v}");
        }
        s
    }
}

fn extract(obs: &Record, header: impl FnOnce() -> Option<String>) -> Option<Vec<Pair>> {
    let header = LazyCell::new(header);
    let body = &obs.body;
    let basis = &body["basis"];
    let statement = body["value"]["statement"].as_str()?;
    let description = statement.to_ascii_lowercase();
    if statement.len() > 4096
        || [
            "not comparable",
            "different workloads",
            "mismatched",
            "unmatched workloads",
            "faster than",
            "slower than",
            "trailed ",
            "not a matched",
            "hypothetical",
            "do not compare",
        ]
        .iter()
        .any(|word| description.contains(word))
    {
        return None;
    }
    let mut rows = Vec::new();
    let mut budget = 16384usize;
    for passage in
        std::iter::once(basis).chain(basis["more_quotes"].as_array().into_iter().flatten())
    {
        let quote = &passage["text_quote"];
        if quote["state"] != "verified" {
            return None;
        }
        let text = quote["exact"].as_str()?;
        budget = budget.checked_sub(text.len())?;
        // A line selection may omit a delimited table's header. Use only
        // the first line of this artifact and only the cited rows.
        let selected = passage["selector"]["selector"]["start_line"]
            .as_u64()
            .unwrap_or(1)
            > 1;
        let parsed = if selected
            && text
                .lines()
                .next()
                .is_some_and(|l| [',', '|', '\t'].iter().any(|&d| l.matches(d).count() == 2))
        {
            header.as_ref().and_then(|h| table(&format!("{h}\n{text}")))
        } else {
            None
        };
        rows.extend(parsed.or_else(|| pairs(text, &description))?);
        if rows.len() > 6 {
            return None;
        }
    }
    if rows.is_empty() {
        rows.push(prose(statement)?);
    }
    Some(rows)
}

impl Evidence<'_> {
    pub(super) fn reported(&self, id: Id) -> Option<Reported> {
        let obs = self.get(id).ok()?;
        if id.kind() != Kind::Observation
            || obs.body["value"]["kind"] != "text"
            || obs.body["status"] != "active"
            || measurement_ops::effective_validity(self.state, obs) != MeasurementValidity::Valid
        {
            return None;
        }
        let artifact: RevisionRef =
            serde_json::from_value(obs.body["basis"]["artifact_ref"].clone()).ok()?;
        let body = derivation::artifact_body(self.state, artifact)?;
        if body.availability != ArtifactAvailability::Retained {
            return None;
        }
        for r in [artifact, body.source] {
            if self.get(r.id).ok()?.reference() != r {
                return None;
            }
        }
        let rows = extract(obs, || {
            if body.size_bytes? > 1_048_576 {
                return None;
            }
            let text = (self.text)(self.state.current(artifact.id)?)?;
            let head = text.lines().next()?;
            (head.len() <= 256).then(|| head.to_owned())
        })?;
        let unit = rows.first()?.unit.clone();
        let mut names = BTreeSet::new();
        if rows
            .iter()
            .any(|row| row.unit != unit || !names.insert(&row.name))
        {
            return None;
        }
        let matrix = rows.len() > 1;
        let (title, data) = if matrix {
            (
                "Before and after".to_owned(),
                rows.into_iter()
                    .map(|r| (r.name, format!("{}, {}", r.a, r.b)))
                    .collect(),
            )
        } else {
            let r = rows.into_iter().next()?;
            (r.name, vec![("Before".into(), r.a), ("After".into(), r.b)])
        };
        Some(Reported {
            title,
            unit,
            data,
            refs: [id, artifact.id, body.source.id],
            matrix,
        })
    }

    /// Drafts can offer this verbatim. Checking and rendering reconstruct it
    /// from pinned records and compare all values, units and row labels.
    pub fn reported_comparison(&self, id: Id) -> Option<String> {
        let spec = self.reported(id)?.spec();
        super::Chart::parse(&spec, Some(self)).ok()?;
        Some(spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_pairs_keep_precision_scope_and_qualifiers() {
        for (text, name, a, b, unit) in [
            (
                "Index: 12.50 -> 9.20 µs; median change -25%",
                "Index",
                "12.50",
                "9.20",
                "µs",
            ),
            (
                "Run: before=21 ms after=18 ms ratio=0.85",
                "Run",
                "21",
                "18",
                "ms",
            ),
            (
                "Loop before: median=2.0 us\nLoop cached: median=1.8 us",
                "Loop",
                "2.0",
                "1.8",
                "us",
            ),
            (
                "Import  cyc-med 19,391 -> 17,252 (0.890x)  instr 441 -> 435 (-1.36%)",
                "Import",
                "19391",
                "17252",
                "median cycles",
            ),
            (
                "Loop base instr 1180 cycles 190\nLoop candidate instr 812 cycles 192",
                "Loop",
                "1180",
                "812",
                "instructions",
            ),
        ] {
            let rows = pairs(text, "median cycles").unwrap();
            assert_eq!(rows.len(), 1);
            let r = &rows[0];
            assert_eq!((&*r.name, &*r.a, &*r.b, &*r.unit), (name, a, b, unit));
        }
        let row = prose("The patch cut import from 1,276 to 877 instructions per row.").unwrap();
        assert_eq!(
            (row.name.as_str(), row.a.as_str(), row.unit.as_str()),
            ("import", "1276", "instructions per row")
        );
        assert_eq!(
            prose("Median latency fell from 92.0 to 54.7 ms.")
                .unwrap()
                .b,
            "54.7"
        );
    }

    #[test]
    fn ambiguous_or_malformed_comparisons_are_omitted() {
        for s in [
            "It is 20 vs 10 ms.",
            "The median fell from 2 ms to 290 us.",
            "Latency fell from 12-15 to 9-10 ms.",
            "Latency fell from 120 to 30 ms on CPU 1 and 112 to 50 ms on CPU 2.",
            "We would cut time from 92 to 41 ms.",
            "Runtime did not fall from 90 to 10 ms.",
            "If time dropped from 90 to 15 ms, it would help.",
            "The workload changed from 1 to 2 hosts.",
            "The interval went from 100 to 200 ms on different inputs.",
            "Cost fell from 12 to 10 ms per 100 items.",
        ] {
            assert!(prose(s).is_none(), "{s}");
        }
        for s in [
            "Bad: before=0.3 us after=19 ns",
            "X before: median=5 ms\nY after: median=1 ms",
            "X base cycles 33\nX candidate instructions 18",
            "<img>: 5 -> 8 ms",
            "~~~chart: 5 -> 8 ms",
            "X: 1-4 -> 8 ms",
        ] {
            assert!(pairs(s, "").is_none_or(|p| p.is_empty()), "{s}");
        }
    }

    #[test]
    fn multi_metric_rows_follow_the_claim_or_abstain() {
        let row = "parse  cyc-med 500 -> 400 (0.80x)  instr 190 -> 151 (-20.5%)";
        let values = pairs(row, "fewer instructions").unwrap();
        assert_eq!(values[0].unit, "instructions");
        assert_eq!(values[0].a, "190");
        assert_eq!(values[0].b, "151");
        assert!(pairs(row, "changed").is_none());
        assert!(pairs(row, "instructions and cycles").is_none());
        assert!(pairs("Depth 1: A before 4 ms, B 7 ms\nOther: 8 -> 4 ms", "").is_none());
    }

    #[test]
    fn table_needs_direction_and_common_units() {
        for header in [
            "workload,before_ms,after_ms\nread,2,1\nwrite,8,6",
            "Task\tBefore\tAfter\nread\t2 ms\t1 ms\nwrite\t8 ms\t6 ms",
            "| name | baseline (ms) | candidate (ms) |\n|---|---|---|\n| read | 2 | 1 |\n| write | 8 | 6 |",
        ] {
            let rows = table(header).unwrap();
            assert_eq!(rows.len(), 2);
            assert_eq!(
                (&*rows[1].name, &*rows[1].b, &*rows[1].unit),
                ("write", "6", "ms")
            );
        }
        for bad in [
            "workload,before_ms,after_s\nread,1,2",
            "workload,one,two\nread,1 ms,2 ms",
            "workload,before,after\nread,10,2",
            "workload,before_ns,after_ns\nread,1,2\nwrite,3,",
            "workload,before_ms,after_ms\nread,8 ns,3 ns",
        ] {
            assert!(table(bad).is_none(), "{bad}");
        }
    }
}
