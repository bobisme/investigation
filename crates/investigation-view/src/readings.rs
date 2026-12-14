//! Comparison layouts for recorded measurements and repeated source lines.
//! Only a causal test assigns a baseline. A numeric log is laid out as
//! printed, without guessing which column is a metric, a key or a unit.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::{case::Case, json::J};

/// Round once to hundredths of a percent. Keep the recorded strings for
/// display, including when the baseline is zero or the calculation exceeds
/// this range. Never turn a small nonzero change into a reported zero.
fn change(before: &str, after: &str) -> Option<(String, i128)> {
    fn decimal(text: &str) -> Option<(i128, i128)> {
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let digits = format!("{whole}{fraction}").parse().ok()?;
        Some((
            digits,
            10_i128.checked_pow(fraction.len().try_into().ok()?)?,
        ))
    }
    let (a, scale_a) = decimal(before)?;
    let (b, scale_b) = decimal(after)?;
    let a = a.checked_mul(scale_b)?;
    let b = b.checked_mul(scale_a)?;
    if a <= 0 || b < 0 {
        return None;
    }
    if a == b {
        return Some(("0%".to_owned(), 0));
    }
    let sign = if b > a { "+" } else { "−" };
    let delta = (b - a).abs().checked_mul(10_000)?.checked_add(a / 2)? / a;
    if delta == 0 {
        return Some((if b > a { "< +0.01%" } else { "> −0.01%" }.to_owned(), 0));
    }
    Some((format!("{sign}{}.{:02}%", delta / 100, delta % 100), delta))
}

/// The three roles are record fields, not an assumption based on the order
/// of support_refs. Keep the evidence links and their validity in the next
/// block. A newer revision of one reading must not silently change the test.
pub(crate) fn comparison(case: &Case<'_>, test: &Value) -> Option<Value> {
    let mut rows = Vec::new();
    let mut baseline = None;
    let mut magnitudes = Vec::new();
    for (role, label) in [
        ("baseline", "Baseline"),
        ("treatment", "With change"),
        ("reversal", "Undone"),
    ] {
        let reference = test.at(role);
        let id = reference.rid()?;
        let header = crate::case::header(case.rec(id));
        if reference.at("revision").i()? != header.at("revision").i()? {
            return None;
        }
        let body = case.body(id);
        let reading = body.at("value");
        if reading.at("kind") != "measurement" {
            return None;
        }
        let unit = reading.at("unit").s()?;
        let value = reading.at("value").s()?;
        magnitudes.push(
            value
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.0),
        );
        let delta = match baseline {
            Some((before, before_unit)) if unit == before_unit => {
                change(before, value).map(|v| v.0)
            }
            Some(_) => return None,
            None => {
                baseline = Some((value, unit));
                None
            }
        };
        rows.push(json!([label, [
            {"v": format!("{value} {unit}"), "refs": [id]},
            {"v": delta.unwrap_or_else(|| "—".to_owned()), "refs": []}
        ]]));
    }
    // Only the explicitly matched, same-unit stages above share a scale.
    // A meter is decorative. Preserve the exact decimal and its record link.
    let mut table = json!({
        "t": "table", "rk": "Stage", "cols": ["Reading", "Change"], "rows": rows,
        "caption": "Change from baseline",
        "derived": "The viewer divides each difference by the baseline and rounds to two decimal places. A dash means no calculation."
    });
    let max = magnitudes.iter().flatten().copied().fold(0f64, f64::max);
    if max > 0. && magnitudes.iter().all(Option::is_some) {
        table["maximum"] = json!(max);
        for (i, v) in magnitudes.iter().enumerate() {
            table["rows"][i][1][0]["magnitude"] = json!(v);
        }
    }
    Some(table)
}

/// Side by side when an assessment weighs several measurements. Do not
/// turn their order into an experimental design or recompute a statistic.
pub(crate) fn measured_evidence(model: &crate::model::Model<'_>, refs: &Value) -> Option<Value> {
    if !(2..=12).contains(&refs.arr().len()) {
        return None;
    }
    let mut rows = Vec::new();
    for reference in refs.arr() {
        let id = reference.rid()?;
        let header = crate::case::header(model.c.rec(id));
        if reference.at("revision").i()? != header.at("revision").i()? {
            return None;
        }
        let body = model.c.body(id);
        let reading = body.at("value");
        if reading.at("kind") != "measurement" {
            return None;
        }
        let value = reading.at("value").s()?;
        let unit = reading.at("unit").s()?;
        let samples = body.path(&["measurement", "sample_count"]);
        let count = match samples.at("state").s() {
            Some("known") => samples.at("value").as_u64()?.to_string(),
            Some("unknown") => "Unknown".to_owned(),
            _ => "—".to_owned(),
        };
        rows.push(json!([id, [
            {"v": format!("{value} {unit}"), "refs": []},
            {"v": count, "refs": []},
            {"v": crate::vocab::st_word(&model.validity(id)), "refs": []}
        ]]));
    }
    Some(json!({
        "t": "table", "rk": "Reading", "cols": ["Value", "Samples", "Validity"], "rows": rows,
        "caption": "Recorded measurements", "linkRows": true,
        "derived": "Grouped by this assessment. A dash means no sample count was recorded. The order implies no baseline."
    }))
}

/// A narrow layout for fragments that quote repeated pairs in
/// whitespace-delimited logs. Require the same two labels in the same order
/// and a distinct shared key for each pair. Any ambiguity falls back to the
/// ordinary exact excerpts. Do not parse the observation's prose.
pub(crate) fn paired_rows(first: &Value) -> Option<Value> {
    let more = first.at("more").arr();
    if more.is_empty() || more.len() >= 32 {
        return None;
    }
    let mut rows = Vec::new();
    let mut labels = None;
    let mut changes = Vec::new();
    let mut maximum = None;
    let mut keys = BTreeSet::new();
    for passage in std::iter::once(first).chain(more) {
        if passage.at("verified") != true
            || passage.at("check") != "verified"
            || passage.at("quote") != "verified"
            || passage.at("header").truthy()
            || passage.at("art").s()? != first.at("art").s()?
        {
            return None;
        }
        let mut lines = passage
            .at("text")
            .s()?
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'));
        let a: Vec<_> = lines.next()?.split_ascii_whitespace().take(9).collect();
        let b: Vec<_> = lines.next()?.split_ascii_whitespace().take(9).collect();
        if lines.next().is_some()
            || !(3..=8).contains(&a.len())
            || b.len() != a.len()
            || a[0] == b[0]
            || a[1] != b[1]
            || !keys.insert(a[1])
            || [a[0], b[0]]
                .iter()
                .any(|s| s.len() > 256 || !s.chars().any(char::is_alphabetic))
            || a[1].len() > 64
        {
            return None;
        }
        let shape = (a[0], b[0], a.len());
        if *labels.get_or_insert(shape) != shape {
            return None;
        }
        let mut deltas = Vec::new();
        for (before, after) in a[2..].iter().zip(&b[2..]) {
            deltas.push(match change(before, after) {
                Some((percent, magnitude)) => {
                    maximum = Some(maximum.unwrap_or(1).max(magnitude));
                    json!({"v": percent, "magnitude": magnitude.to_string(), "refs": []})
                }
                None => json!({"v": "—", "refs": []}),
            });
        }
        changes.push(json!([a[1], deltas]));
        for (name, fields) in [("A", a), ("B", b)] {
            let mut cells = Vec::new();
            for value in &fields[2..] {
                if value.len() > 32 || !value.parse::<f64>().ok()?.is_finite() {
                    return None;
                }
                cells.push(json!({"v": value, "refs": []}));
            }
            rows.push(json!([format!("{} · {name}", fields[1]), cells]));
        }
    }
    let (a, b, width) = labels?;
    let cols: Vec<_> = (3..=width).map(|i| format!("Field {i}")).collect();
    let mut table = json!({
        "t": "table", "rk": "Field 2 · row", "cols": cols, "rows": rows,
        "caption": format!("A = {a} · B = {b}"),
        "derived": "The viewer groups matching second fields within each excerpt. Field numbers count from the left. No column names or units are assumed."
    });
    if let Some(maximum) = maximum {
        table["changes"] = json!({
            "rk": "Field 2", "cols": cols, "rows": changes, "maximum": maximum.to_string(),
            "caption": "The viewer calculates (B − A) / A for each numeric column within a pair. Bars show the size of each change. A dash means no calculation.",
            "derived": "Only interpret changes for measured quantities. IDs and categories can also look like numbers. The viewer skips nonpositive baselines and values outside the decimal range."
        });
    }
    Some(table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Reads;

    #[test]
    fn percentages_keep_precision_and_decline_undefined_changes() {
        for (before, after, expected) in [
            ("120.00", "100", "−16.67%"),
            ("0.00004", "0.000041", "+2.50%"),
            ("3", "3.00", "0%"),
            ("9007199254740992", "9007199254740993", "< +0.01%"),
            ("20000", "19999", "−0.01%"),
        ] {
            assert_eq!(change(before, after).unwrap().0, expected);
        }
        for before in ["0", "-2", "absent", &"3".repeat(50)] {
            assert_eq!(change(before, "4"), None);
        }
    }

    #[test]
    fn only_pinned_measurements_in_one_unit_get_a_baseline() {
        let mut reads = Reads::default();
        let mut test = json!({});
        for (role, id, value) in [
            ("baseline", "obs-a", "5.00"),
            ("treatment", "obs-b", "2.5"),
            ("reversal", "obs-c", "5.20"),
        ] {
            test[role] = json!({"id": id, "revision": 1});
            reads.records.insert(
                id.into(),
                json!({"record": {
                    "header": {"revision": 1},
                    "body": {"value": {"kind":"measurement", "value":value, "unit":"ms"}}
                }}),
            );
        }
        let table = comparison(&Case::new(&reads, ""), &test).unwrap();
        assert_eq!(table["maximum"], 5.2);
        assert_eq!(table["rows"][1][1][0]["magnitude"], 2.5);
        assert_eq!(table["rows"][0][1][0]["v"], "5.00 ms");
        assert_eq!(table["rows"][1][1][1]["v"], "−50.00%");
        assert_eq!(table["rows"][2][1][1]["v"], "+4.00%");
        assert_eq!(table["rows"][2][1][0]["refs"], json!(["obs-c"]));
        let refs = json!([test["baseline"], test["treatment"]]);
        let model = crate::model::Model::new(Case::new(&reads, ""));
        let measured = measured_evidence(&model, &refs).unwrap();
        assert_eq!(measured["rows"][0][1][0]["v"], "5.00 ms");
        assert_eq!(measured["rows"][0][1][1]["v"], "—");
        assert_eq!(measured["cols"], json!(["Value", "Samples", "Validity"]));
        test["treatment"]["revision"] = json!(2);
        assert!(comparison(&Case::new(&reads, ""), &test).is_none());
        test["treatment"]["revision"] = json!(1);
        reads.records.get_mut("obs-c").unwrap()["record"]["body"]["value"]["unit"] = json!("s");
        assert!(comparison(&Case::new(&reads, ""), &test).is_none());
    }

    #[test]
    fn ambiguous_fragments_remain_plain_excerpts() {
        let passage = |text: &str| {
            json!({"art":"art-1","text":text, "check":"verified",
            "quote":"verified", "verified":true})
        };
        let mut first = passage("A 1 2\nB 1 3");
        assert!(paired_rows(&first).is_none());
        for text in [
            "A 2 1\nB 3 1",
            "A 1 1\nB 1 1",
            "B 2 1\nA 2 1",
            "A 2 6\nB 2 unknown",
            "A 2 1 4\nB 2 1 5",
            "A 2 1\nB 2 2\nC 2 4",
        ] {
            first["more"] = json!([passage(text)]);
            assert!(paired_rows(&first).is_none(), "{text}");
        }
        first["more"] = json!([passage("A 2 1\nB 2 2")]);
        assert!(paired_rows(&first).is_some());
        first["more"][0]["quote"] = json!("ambiguous");
        assert!(paired_rows(&first).is_none());
    }
}
