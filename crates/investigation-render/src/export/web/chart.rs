//! The optional report chart language. One reader serves report check, the
//! live report and the offline bundle. Authors supply data, never markup.
mod reported;

use super::markdown::{Links, escape};
use investigation_core::{
    command::RevisionRef,
    derivation,
    evidence::{ArtifactAvailability, ArtifactRole, MeasurementValidity},
    identity::{Id, Kind},
    measurement_ops,
    source_ops::{self, UseState},
    state::{Record, State},
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub const CSS: &str = include_str!("chart.css");
type Result<T> = std::result::Result<T, &'static str>;
const MAX_ROWS: usize = 64;
const MAX_SERIES: usize = 6;

/// No filesystem paths or URLs. The caller supplies its own audience
/// checks and verified retained-text reader. An old report never plots a
/// later revision of evidence under the original caption.
pub struct Evidence<'a> {
    pub state: &'a State,
    pub case: Id,
    pub visible: &'a dyn Fn(&Record) -> bool,
    pub text: &'a dyn Fn(&Record) -> Option<String>,
    pub submitted: Option<&'a Record>,
}

impl Evidence<'_> {
    fn get(&self, id: Id) -> Result<&Record> {
        let r = self
            .state
            .current(id)
            .filter(|r| r.header.case_id == self.case && (self.visible)(r))
            .ok_or("record missing or withheld from this audience")?;
        if let Some(report) = self.submitted
            && !report.body["cited_refs"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|v| {
                    serde_json::from_value::<RevisionRef>(v.clone()).ok() == Some(r.reference())
                })
        {
            return Err("the cited record changed or was not checked with this report");
        }
        if source_ops::evidentiary_use(self.state, r).state != UseState::InUse {
            return Err("the evidence was withdrawn");
        }
        Ok(r)
    }
    fn reading(&self, id: Id) -> Result<(&str, &str)> {
        let r = self.get(id)?;
        let v = &r.body["value"];
        if id.kind() != Kind::Observation || v["kind"] != "measurement" {
            return Err(
                "use a measured observation (--value and --unit), or give the number inline",
            );
        }
        if r.body["status"] != "active"
            || measurement_ops::effective_validity(self.state, r) != MeasurementValidity::Valid
        {
            return Err("use only active observations with valid measurements");
        }
        Ok((
            v["value"].as_str().ok_or("missing value")?,
            v["unit"].as_str().ok_or("missing unit")?,
        ))
    }
    fn file(&self, id: Id) -> Result<(Id, String)> {
        if !matches!(id.kind(), Kind::Source | Kind::Artifact) {
            return Err("source needs a src- or art- ID");
        }
        let _ = self.get(id)?;
        let mut candidates = self.state.records_of_kind(Kind::Artifact).filter_map(|r| {
            if id.kind() == Kind::Artifact && r.header.id != id {
                return None;
            }
            let b = derivation::artifact_body(self.state, r.reference())?;
            ((b.role() == ArtifactRole::Original && b.source.id == id)
                || (b.role() != ArtifactRole::Manifest && r.header.id == id))
                .then_some((r, b))
        });
        let (r, b) = candidates
            .next()
            .ok_or("no retained table found for this source")?;
        if candidates.next().is_some() {
            return Err("multiple artifacts for this source, specify an art- ID");
        }
        self.get(r.header.id)?;
        if b.availability != ArtifactAvailability::Retained
            || b.size_bytes.is_none_or(|n| n > 1_048_576)
        {
            return Err("use retained UTF-8 CSV or TSV up to 1 MiB");
        }
        Ok((
            r.header.id,
            (self.text)(r).ok_or("the table is unavailable or its digest no longer matches")?,
        ))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Bars,
    Pair,
    Line,
    Scatter,
    Stack,
    Heat,
    Flow,
    Timeline,
}
struct Cell {
    text: String,
    n: f64,
    reference: Option<Id>,
}
struct Row {
    label: String,
    cells: Vec<Cell>,
}
pub struct Chart {
    style: Style,
    title: String,
    unit: String,
    lower: Option<bool>,
    series: Vec<String>,
    rows: Vec<Row>,
    notes: BTreeMap<String, String>,
    source: Option<Id>,
    refs: BTreeSet<Id>,
    x: String,
}

fn id(text: &str) -> Result<Id> {
    text.parse()
        .map_err(|_| "expected a complete case record ID")
}
fn number(text: &str) -> Result<f64> {
    text.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && n.abs() <= 1e100 && (n.abs() >= 1e-100 || *n == 0.))
        .ok_or("use finite decimal values without units or thousands separators")
}
fn label(text: &str) -> Result<String> {
    if text.is_empty() || text.chars().count() > 160 || text.chars().any(char::is_control) {
        return Err("labels must contain 1–160 printable characters");
    }
    Ok(text.to_owned())
}
/// A bounded table dialect. Doubled quotes escape quotes inside a field.
/// Reject malformed fields and multiline cells rather than shifting columns.
fn fields(line: &str, delim: char) -> Result<Vec<String>> {
    let mut fields = Vec::new();
    let mut it = line.chars().peekable();
    loop {
        let mut s = String::new();
        if it.next_if_eq(&'"').is_some() {
            loop {
                match it.next() {
                    Some('"') if it.next_if_eq(&'"').is_some() => s.push('"'),
                    Some('"') => break,
                    Some(c) => s.push(c),
                    None => return Err("unterminated quoted field in table"),
                }
            }
        } else {
            while it.peek().is_some_and(|c| *c != delim) {
                s.push(it.next().unwrap());
            }
            if s.contains('"') {
                return Err("unexpected quote in table field");
            }
        }
        if fields.len() >= 128 {
            return Err("use at most 128 table columns");
        }
        fields.push(s.trim().to_owned());
        match it.next() {
            None => break,
            Some(c) if c == delim => {}
            _ => return Err("expected a delimiter after the quoted field"),
        }
    }
    Ok(fields)
}

type Data = Vec<(String, Vec<String>)>;
fn table(text: &str, x: &str, y: &str, series: Option<&str>) -> Result<(Data, Vec<String>)> {
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| !l.trim().is_empty());
    let head = lines.next().ok_or("empty table")?;
    let delimiter = if head.contains('\t') { '\t' } else { ',' };
    let header = fields(head, delimiter)?;
    let column = |name: &str| {
        let mut matches = header
            .iter()
            .enumerate()
            .filter(|(_, s)| s.as_str() == name);
        let (i, _) = matches
            .next()
            .ok_or("column not found, check x, y and series against the header")?;
        if matches.next().is_some() {
            return Err("ambiguous column name");
        }
        Ok(i)
    };
    let xi = column(x)?;
    let yi = column(y)?;
    let si = series.map(column).transpose()?;
    let mut names = Vec::new();
    let mut groups: Data = Vec::new();
    for (i, line) in lines.enumerate() {
        if i >= MAX_ROWS * MAX_SERIES {
            return Err("too many rows, select a smaller table");
        }
        let row = fields(line, delimiter)?;
        if row.len() != header.len() {
            return Err("table row has the wrong number of fields");
        }
        let key = label(&row[xi])?;
        let Some(si) = si else {
            groups.push((key, vec![row[yi].clone()]));
            continue;
        };
        let name = label(&row[si])?;
        let col = names.iter().position(|n| n == &name).unwrap_or_else(|| {
            names.push(name);
            names.len() - 1
        });
        if col >= MAX_SERIES {
            return Err("use at most six series");
        }
        let idx = groups
            .iter()
            .position(|(k, _)| k == &key)
            .unwrap_or_else(|| {
                groups.push((key, vec![String::new(); MAX_SERIES]));
                groups.len() - 1
            });
        let cell = &mut groups[idx].1[col];
        if !cell.is_empty() || row[yi].is_empty() {
            return Err("expected one value per x and series");
        }
        *cell = row[yi].clone();
    }
    if si.is_some() {
        for (_, cells) in &mut groups {
            cells.truncate(names.len());
        }
    }
    Ok((groups, names))
}

impl Chart {
    pub fn references(&self) -> impl Iterator<Item = Id> + '_ {
        self.refs.iter().copied()
    }
    /// A line-oriented subset, not executable YAML. Preserve the order of
    /// data rows, and reject unknown options instead of ignoring typos.
    pub fn parse(text: &str, evidence: Option<&Evidence<'_>>) -> Result<Self> {
        if text.len() > 16384 {
            return Err("limit each chart to 16 KiB");
        }
        let mut options = BTreeMap::new();
        let mut data = Vec::new();
        let mut notes = BTreeMap::new();
        let mut section = "";
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let (key, val) = line
                .trim()
                .split_once(':')
                .ok_or("expected key: value or an indented label: value")?;
            let (key, val) = (key.trim(), val.trim());
            if line.starts_with(char::is_whitespace) {
                match section {
                    "data" => data.push((label(key)?, val.to_string())),
                    "annotate" => {
                        if notes.insert(label(key)?, label(val)?).is_some() {
                            return Err("duplicate annotation");
                        }
                    }
                    _ => return Err("indent rows below data: or annotate: only"),
                }
            } else if matches!(key, "data" | "annotate") && val.is_empty() {
                section = key;
            } else {
                section = "";
                // Compact measured comparisons may list the two observations directly.
                if val.starts_with("obs-")
                    && !matches!(
                        key,
                        "title"
                            | "x"
                            | "y"
                            | "series"
                            | "unit"
                            | "type"
                            | "source"
                            | "lower-is-better"
                    )
                {
                    data.push((label(key)?, val.to_string()));
                    continue;
                }
                if !matches!(
                    key,
                    "type" | "title" | "unit" | "source" | "x" | "y" | "series" | "lower-is-better"
                ) {
                    return Err("unknown option, put label: value rows under data:");
                }
                if val.is_empty() || options.insert(key, val).is_some() {
                    return Err("each option needs one nonempty value");
                }
            }
        }
        let style = match options.remove("type").unwrap_or("comparison") {
            "comparison" | "bar" => Style::Bars,
            "before-after" => Style::Pair,
            "line" => Style::Line,
            "scatter" => Style::Scatter,
            "stacked" => Style::Stack,
            "heatmap" => Style::Heat,
            "flow" => Style::Flow,
            "timeline" => Style::Timeline,
            _ => {
                return Err(
                    "use comparison, before-after, line, scatter, stacked, heatmap, flow or timeline",
                );
            }
        };
        let title = label(options.remove("title").unwrap_or("Comparison"))?;
        let mut unit = options
            .remove("unit")
            .map(label)
            .transpose()?
            .unwrap_or_default();
        let lower = options
            .remove("lower-is-better")
            .map(|s| s.parse().map_err(|_| "lower-is-better takes true or false"))
            .transpose()?;
        let source = options.remove("source").map(id).transpose()?;
        let x = options
            .remove("x")
            .map(label)
            .transpose()?
            .unwrap_or_default();
        let y = options.remove("y");
        let series = options.remove("series");
        let mut refs = BTreeSet::new();
        let ev = || evidence.ok_or("chart evidence unavailable");
        let sequence = matches!(style, Style::Timeline | Style::Flow);
        let observation = source.filter(|id| id.kind() == Kind::Observation);
        if let Some(obs) = observation {
            let reported = ev()?
                .reported(obs)
                .ok_or("the reported comparison is unavailable or ambiguous")?;
            if !x.is_empty() || !reported.matches(style, &unit, series, &data) {
                return Err(
                    "the rows, unit and layout must match the reported comparison in report draft",
                );
            }
            refs.extend(reported.refs);
        }
        let (raw, series): (Data, Vec<String>) =
            if let Some(source) = source.filter(|_| observation.is_none()) {
                if sequence || !data.is_empty() || x.is_empty() {
                    return Err("a numeric table needs source, x and y instead of data");
                }
                let (artifact, text) = ev()?.file(source)?;
                refs.extend([source, artifact]);
                table(&text, &x, y.ok_or("name the y column")?, series)?
            } else {
                if y.is_some() {
                    return Err("y requires a retained source");
                }
                let names = series
                    .map(|s| {
                        s.split(',')
                            .map(|n| label(n.trim()))
                            .collect::<Result<Vec<_>>>()
                    })
                    .transpose()?
                    .unwrap_or_default();
                let raw = data
                    .into_iter()
                    .map(|(k, s)| {
                        let values = if sequence {
                            vec![s]
                        } else {
                            s.split(',').map(|n| n.trim().to_owned()).collect()
                        };
                        (k, values)
                    })
                    .collect();
                (raw, names)
            };
        if !(2..=MAX_ROWS).contains(&raw.len()) {
            return Err("supply 2–64 data rows");
        }
        if style == Style::Pair && raw.len() != 2 {
            return Err("before-after needs exactly two rows, earlier first");
        }
        if series.len() > MAX_SERIES || series.iter().collect::<BTreeSet<_>>().len() != series.len()
        {
            return Err("use up to six distinct series names");
        }
        if matches!(style, Style::Heat | Style::Stack) && series.len() < 2 {
            return Err("supply series: with two or more named columns");
        }
        if !matches!(
            style,
            Style::Line | Style::Scatter | Style::Heat | Style::Stack
        ) && series.len() > 1
        {
            return Err("choose a multi-series chart for more than one column");
        }
        if sequence && (!series.is_empty() || !unit.is_empty() || lower.is_some()) {
            return Err("flow and timeline take text rows only");
        }
        let mut rows = Vec::new();
        let mut seen = BTreeSet::new();
        let mut prev = None;
        let mut measured = false;
        let mut inline = false;
        for (key, values) in raw {
            if !seen.insert(key.clone()) {
                return Err("duplicate row label");
            }
            if matches!(style, Style::Line | Style::Scatter) {
                let pos = number(&key).map_err(|_| "line and scatter x values must be numeric")?;
                if style == Style::Line && prev.is_some_and(|p| p >= pos) {
                    return Err("line x values must increase");
                }
                prev = Some(pos);
            }
            if values.len() != series.len().max(1) {
                return Err("supply one value per series on every row");
            }
            let mut cells = Vec::new();
            for v in &values {
                let mut reference = None;
                let value = if !sequence && source.is_none() && v.starts_with("obs-") {
                    let obs = id(v)?;
                    let (value, u) = ev()?.reading(obs)?;
                    if unit.is_empty() {
                        unit = label(u)?;
                    }
                    if unit != u {
                        return Err("measurement units must match exactly");
                    }
                    refs.insert(obs);
                    reference = Some(obs);
                    measured = true;
                    value
                } else {
                    inline = true;
                    v
                };
                if measured && inline {
                    return Err("use either observation IDs or inline numbers throughout");
                }
                let n = if sequence { 0. } else { number(value)? };
                if matches!(style, Style::Stack | Style::Heat) && n < 0. {
                    return Err("heatmap and stacked values must be nonnegative");
                }
                cells.push(Cell {
                    text: label(value)?,
                    n,
                    reference,
                });
            }
            rows.push(Row { label: key, cells });
        }
        if notes.keys().any(|k| !seen.contains(k)) {
            return Err("annotation must name a data row");
        }
        Ok(Self {
            style,
            title,
            unit,
            lower,
            series,
            rows,
            notes,
            source,
            refs,
            x,
        })
    }
}

fn link(id: Id, links: &dyn Links) -> String {
    let text = id.to_string();
    links.record(&text).map_or(text, |href| {
        format!("<a href=\"{}\">{id}</a>", escape(&href))
    })
}
impl Chart {
    fn value(&self, c: &Cell, links: &dyn Links) -> String {
        let v = escape(&c.text);
        c.reference
            .map_or(v.clone(), |id| format!("{v} {}", link(id, links)))
    }
    fn note(&self, r: &Row) -> String {
        self.notes
            .get(&r.label)
            .map(|s| format!("<small>{}</small>", escape(s)))
            .unwrap_or_default()
    }
    fn bars(&self, out: &mut String, links: &dyn Links) {
        let mut lo = 0f64;
        let mut hi = 0f64;
        for r in &self.rows {
            let sum = r.cells.iter().map(|c| c.n).sum();
            lo = lo.min(sum);
            hi = hi.max(sum);
        }
        let scale = if hi > lo { 100. / (hi - lo) } else { 0. };
        let zero = -lo * scale;
        for (index, r) in self.rows.iter().enumerate() {
            let mut x = zero;
            let label = escape(&r.label);
            let class = if self.style == Style::Pair && index == 0 {
                "ig-bar ig-baseline"
            } else {
                "ig-bar"
            };
            let _ = write!(out, "<div class=\"{class}\"><span>{label}</span>");
            if r.cells.len() == 1 {
                let _ = write!(out, "<strong>{}</strong>", self.value(&r.cells[0], links));
            }
            out.push_str("<svg viewBox=\"0 0 100 1\" aria-hidden=\"true\" preserveAspectRatio=\"none\"><rect class=\"ig-track\" width=\"100\" height=\"1\"/>");
            for (i, c) in r.cells.iter().enumerate() {
                let end = x + c.n * scale;
                let _ = write!(
                    out,
                    "<rect class=\"ig-c{i}\" x=\"{:.6}\" width=\"{:.6}\" height=\"1\"/>",
                    x.min(end),
                    (x - end).abs()
                );
                x = end;
            }
            if lo < 0. {
                let _ = write!(
                    out,
                    "<path d=\"M{zero:.6} 0v1\" stroke=\"currentColor\" stroke-width=\"0.3\"/>"
                );
            }
            let _ = write!(out, "</svg>{}</div>", self.note(r));
        }
        if self.style == Style::Pair {
            let (a, b) = (self.rows[0].cells[0].n, self.rows[1].cells[0].n);
            if a > 0. && b >= 0. {
                let pct = (b - a) / a * 100.;
                if pct.abs() >= 0.05 && pct.abs() < 1e6 {
                    let (class, verdict) = match self.lower {
                        Some(lower) if lower == (pct < 0.) => ("ig-better", "Improved · "),
                        Some(_) => ("ig-worse", "Regressed · "),
                        None => ("", ""),
                    };
                    let _ = write!(
                        out,
                        "<div class=\"ig-delta {class}\">{verdict}{pct:+.1}% vs. {}</div>",
                        escape(&self.rows[0].label)
                    );
                }
            }
        }
    }
    fn plot(&self, out: &mut String) {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut low = 0f64;
        let mut high = 0f64;
        for r in &self.rows {
            let n = number(&r.label).expect("checked x");
            min = min.min(n);
            max = max.max(n);
            for c in &r.cells {
                low = low.min(c.n);
                high = high.max(c.n);
            }
        }
        let pos = |v: f64, l: f64, h: f64| if h == l { 0.5 } else { (v - l) / (h - l) };
        let x = |r: &Row| 10. + 460. * pos(number(&r.label).expect("checked x"), min, max);
        let y = |n: f64| 12. + 156. * (1. - pos(n, low, high));
        out.push_str("<div class=\"ig-plot\"><svg viewBox=\"0 0 480 180\" aria-hidden=\"true\">");
        for i in 0..=4 {
            let _ = write!(
                out,
                "<path class=\"ig-grid\" d=\"M10 {}h460\"/>",
                12 + 39 * i
            );
        }
        let _ = write!(
            out,
            "<path d=\"M10 {:.4}h460\" stroke=\"currentColor\" opacity=\".45\"/>",
            y(0.)
        );
        for i in 0..self.series.len().max(1) {
            if self.style == Style::Line {
                let _ = write!(out, "<polyline class=\"ig-c{i}\" points=\"");
                for r in &self.rows {
                    let _ = write!(out, "{:.4},{:.4} ", x(r), y(r.cells[i].n));
                }
                out.push_str("\"/>");
            }
            for r in &self.rows {
                let _ = write!(
                    out,
                    "<circle class=\"ig-c{i}\" cx=\"{:.4}\" cy=\"{:.4}\" r=\"4\"><title>{} · {}</title></circle>",
                    x(r),
                    y(r.cells[i].n),
                    escape(&r.label),
                    escape(&r.cells[i].text)
                );
            }
        }
        let fmt = |n: f64| {
            if n != 0. && !(0.001..1e6).contains(&n.abs()) {
                format!("{n:.3e}")
            } else {
                n.to_string()
            }
        };
        let _ = write!(
            out,
            "</svg><div class=\"ig-y\"><span>{}</span><span>{}</span></div></div><div class=\"ig-x\"><span>{}</span><span>{}</span><span>{}</span></div>",
            fmt(high),
            fmt(low),
            fmt(min),
            escape(&self.x),
            fmt(max)
        );
        for r in &self.rows {
            if let Some(note) = self.notes.get(&r.label) {
                let _ = write!(
                    out,
                    "<small><b>{}</b> · {}</small>",
                    escape(&r.label),
                    escape(note)
                );
            }
        }
    }
    fn grid(&self, out: &mut String, links: &dyn Links) {
        let max = self
            .rows
            .iter()
            .flat_map(|r| r.cells.iter().map(|c| c.n))
            .fold(0f64, f64::max);
        let _ = write!(
            out,
            "<div class=\"ig-gridbox\"><table><thead><tr><th scope=\"col\">{}</th>",
            escape(&self.x)
        );
        if self.series.is_empty() {
            out.push_str("<th scope=\"col\">Value</th>");
        }
        for name in &self.series {
            let _ = write!(out, "<th scope=\"col\">{}</th>", escape(name));
        }
        out.push_str("</tr></thead><tbody>");
        for r in &self.rows {
            let _ = write!(
                out,
                "<tr><th scope=\"row\">{}{}</th>",
                escape(&r.label),
                self.note(r)
            );
            for c in &r.cells {
                let opacity = if self.style == Style::Heat && max > 0. {
                    c.n / max * 0.33
                } else {
                    0.
                };
                let _ = write!(
                    out,
                    "<td><svg aria-hidden=\"true\"><rect class=\"ig-c0\" width=\"100%\" height=\"100%\" opacity=\"{opacity:.4}\"/></svg><span>{}</span></td>",
                    self.value(c, links)
                );
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table></div>");
    }
    pub(super) fn html(&self, links: &dyn Links) -> String {
        let mut out = format!(
            "<figure class=\"ig-figure\"><figcaption>{}</figcaption>",
            escape(&self.title)
        );
        let mut meta = Vec::new();
        if !self.unit.is_empty() {
            meta.push(escape(&self.unit));
        }
        if let Some(lower) = self.lower {
            meta.push(
                if lower {
                    "Lower is better"
                } else {
                    "Higher is better"
                }
                .to_owned(),
            );
        }
        if let Some(id) = self.source {
            let prefix = if id.kind() == Kind::Observation {
                "Reported in"
            } else {
                "From"
            };
            meta.push(format!("{prefix} {}", link(id, links)));
        } else if !self.refs.is_empty() {
            meta.push("Recorded measurements".to_owned());
        } else if !matches!(self.style, Style::Timeline | Style::Flow) {
            meta.push("Values supplied by author".to_owned());
        }
        if !meta.is_empty() {
            let _ = write!(out, "<div class=\"ig-meta\">{}</div>", meta.join(" · "));
        }
        if !self.series.is_empty() && self.style != Style::Heat {
            out.push_str("<div class=\"ig-key\">");
            for (i, s) in self.series.iter().enumerate() {
                let _ = write!(out, "<span><i class=\"ig-c{i}\"></i>{}</span>", escape(s));
            }
            out.push_str("</div>");
        }
        match self.style {
            Style::Line | Style::Scatter => self.plot(&mut out),
            Style::Heat => self.grid(&mut out, links),
            Style::Flow | Style::Timeline => {
                let class = if self.style == Style::Flow {
                    "ig-flow"
                } else {
                    "ig-timeline"
                };
                let _ = write!(out, "<ol class=\"{class}\">");
                for r in &self.rows {
                    let _ = write!(
                        out,
                        "<li><b>{}</b><span>{}</span>{}</li>",
                        escape(&r.label),
                        escape(&r.cells[0].text),
                        self.note(r)
                    );
                }
                out.push_str("</ol>");
            }
            _ => self.bars(&mut out, links),
        }
        if matches!(self.style, Style::Stack | Style::Line | Style::Scatter) {
            out.push_str("<details><summary>Exact values and sources</summary>");
            self.grid(&mut out, links);
            out.push_str("</details>");
        }
        out.push_str("</figure>\n");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::web::ViewerLinks;

    fn draw(spec: &str) -> String {
        let shown = BTreeSet::new();
        Chart::parse(spec, None)
            .unwrap()
            .html(&ViewerLinks { shown: &shown })
    }

    #[test]
    fn figures_escape_all_author_text_and_keep_exact_values() {
        let bars =
            draw("title: <img>\ndata:\n  <script>: -12.50\n  B: 2.5\nannotate:\n  B: <b>text</b>");
        assert!(
            bars.contains("&lt;script&gt;")
                && bars.contains("&lt;b&gt;")
                && bars.contains("-12.50")
        );
        assert!(!bars.contains("<img>") && !bars.contains("<script>"));
        assert!(draw("type: before-after\ndata:\n  A: 80\n  B: 60").contains("-25.0%"));
        assert!(
            draw("type: before-after\nlower-is-better: true\ndata:\n  A: 50\n  B: 60")
                .contains("Regressed · +20.0%")
        );
        assert!(!draw("type: before-after\ndata:\n  A: 0\n  B: 60").contains("ig-delta"));
        for kind in ["scatter", "line", "stacked", "heatmap"] {
            let html = draw(&format!(
                "type: {kind}\ntitle: Time\nseries: A, B\ndata:\n  1: 0, 0\n  8: 0, 0"
            ));
            assert!(
                html.contains("<table>") && !html.contains("NaN") && !html.contains("Infinity")
            );
        }
        for kind in ["flow", "timeline"] {
            let html = draw(&format!(
                "type: {kind}\ntitle: Import\ndata:\n  First: A, B\n  Then: C"
            ));
            assert!(html.contains("<ol") && html.contains("A, B"));
        }
    }

    #[test]
    fn malformed_inputs_do_not_become_figures() {
        for spec in [
            "type: unknown\ndata:\n  A: 1\n  B: 2",
            "data:\n  A: 1\n  A: 2",
            "data:\n  A: NaN\n  B: 2",
            "data:\n  A: 1e999\n  B: 2",
            "data:\n  A: 2\n  B: -2\nannotate:\n  C: wrong",
            "type: line\ndata:\n  3: 1\n  1: 0",
            "type: stacked\nseries: one, two\ndata:\n  A: -2, 3\n  B: 4, 5",
            "type: heatmap\nseries: one, two\ndata:\n  A: 1\n  B: 4, 5",
            "source: /tmp/arbitrary.csv\nx: A\ny: B",
            "source: https://example.com/x\nx: A\ny: B",
        ] {
            assert!(Chart::parse(spec, None).is_err(), "{spec}");
        }
    }

    #[test]
    fn columns_and_series_are_explicit_and_quotes_do_not_shift_them() {
        let (rows, names) = table(
            "size,variant,ms\r\n1,\"A, B\",5\r\n1,C,7\r\n2,C,11\r\n2,\"A, B\",8",
            "size",
            "ms",
            Some("variant"),
        )
        .unwrap();
        assert_eq!(names, ["A, B", "C"]);
        assert_eq!(rows[1].1, ["8", "11"]);
        assert!(table("x\ty\n1\t2\n2\t3", "x", "y", None).is_ok());
        for data in ["x,y,y\n1,2,3", "x,y\n1", "x,y\n\"1,2", "x,y\n1,2,3"] {
            assert!(table(data, "x", "y", None).is_err());
        }
    }
}
