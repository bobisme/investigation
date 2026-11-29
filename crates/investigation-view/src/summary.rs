//! The section lists and the three-group summary (the answer, how far to
//! trust it, what is still open). Ports the prototype's `AppModel.sections`,
//! `summary` and their helpers.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::{
    case::kind_of,
    json::{J, NULL, dedupe, pystr},
    model::{Model, ref_ids, review_kind},
    names::{grid_label, stall_info, subjects, without_ids},
    text::{brief_name, ordinal, upper_first, when},
    vocab::{
        CHOICE_NOTE, GAP_STATUS, GRID_NOTE, LABEL_NOTE, STATUS, gap_badge, kind_name, st_word,
        verdict_word,
    },
};

const TEST_ORDER: [&str; 6] = [
    "t_positive",
    "t_negative",
    "t_invalid",
    "t_failed",
    "t_blocked",
    "t_other",
];

fn label_of(key: &str) -> &'static str {
    STATUS
        .iter()
        .find(|row| row.0 == key)
        .map_or("", |row| row.1)
}

fn meaning_of(key: &str) -> &'static str {
    STATUS
        .iter()
        .find(|row| row.0 == key)
        .map_or("", |row| row.4)
}

/// `{"a": href, "t": text}`, with a title when it differs.
fn link(href: &str, text: &str, title: Option<String>) -> Value {
    let mut out = json!({"a": href, "t": text});
    if let Some(title) = title {
        out["title"] = json!(title);
    }
    out
}

impl Model<'_> {
    fn rows(&self, ids: &[String]) -> Vec<String> {
        ids.iter().map(|r| self.hid(r)).collect()
    }

    fn review_subject(&self, r: &str) -> Option<String> {
        self.c.body(r).at("subject_ref").rid().map(str::to_owned)
    }

    fn ranked(&self) -> Vec<&Value> {
        let mut ranked: Vec<&Value> = self.c.d.next.at("recommendations").arr().iter().collect();
        ranked.sort_by_key(|r| r.at("rank").i().unwrap_or(0));
        ranked
    }

    pub(crate) fn sections(&self) -> Value {
        let c = &self.c;
        let cur = self.current_conclusions();
        let decs = self.current_decisions();
        let live: Vec<String> = c
            .ids("hyp")
            .iter()
            .filter(|h| !c.state(h).starts_with("rejected"))
            .cloned()
            .collect();
        let mut revs = c.ids("rev").to_vec();
        revs.sort_by_key(|r| std::cmp::Reverse(c.seq(r)));
        let retros = c.d.retrospective.at("retrospectives").arr();
        let mut test_groups = Vec::new();
        for key in TEST_ORDER {
            let members: Vec<String> = c
                .ids("run")
                .iter()
                .filter(|r| c.test_kind_of(r) == key)
                .cloned()
                .collect();
            if !members.is_empty() {
                test_groups.push(json!({"h": label_of(key), "badge": key, "def": meaning_of(key), "rows": self.rows(&members)}));
            }
        }
        test_groups.push(json!({"h": "Plans (the product calls these inquiries)", "rows": self.rows(c.ids("inq"))}));
        let coverage: Vec<String> = c
            .coverage
            .iter()
            .map(|(rid, _)| (*rid).to_owned())
            .collect();
        test_groups.push(json!({"h": "Coverage plans", "rows": self.rows(&coverage)}));
        let gaps = c.d.frontier.at("gaps").arr();
        let mut by: HashMap<&str, Vec<String>> = HashMap::new();
        for g in gaps {
            if let Some(route) = self.gap_route(g) {
                by.entry(g.at("status").as_str().unwrap_or_default())
                    .or_default()
                    .push(route);
            }
        }
        let mut gap_groups: Vec<Value> = GAP_STATUS
            .iter()
            .filter(|(status, ..)| by.contains_key(status))
            .map(|(status, badge, name, meaning)| {
                json!({"h": name, "badge": badge, "def": meaning, "rows": by[status],
                       "old": matches!(*status, "resolved" | "deferred")})
            })
            .collect();
        gap_groups.sort_by_key(|g| g["old"] == true);
        let ranked = self.ranked();
        let ann_role = |a: &String| c.body(a).at("role").as_str() == Some("synopsis");
        let syn: Vec<String> = c
            .ids("ann")
            .iter()
            .filter(|a| ann_role(a))
            .cloned()
            .collect();
        let notes: Vec<String> = c
            .ids("ann")
            .iter()
            .filter(|a| !ann_role(a) && !c.rec(a).unwrap_or(&NULL).at("coverage").truthy())
            .cloned()
            .collect();
        let answers: Vec<String> = cur.iter().chain(&decs).cloned().collect();
        let use_of = |o: &String| -> usize {
            if self.badges(o).first().map(String::as_str) == Some("invalid") {
                return 5;
            }
            let inc = c.incoming.get(o).map(Vec::as_slice).unwrap_or(&[]);
            if inc
                .iter()
                .any(|(src, f)| answers.contains(src) && f == "contradiction_refs")
            {
                return 1;
            }
            if inc.iter().any(|(src, _)| answers.contains(src)) {
                return 0;
            }
            if inc
                .iter()
                .any(|(src, _)| matches!(kind_of(src), "cmp" | "dec"))
            {
                return 2;
            }
            if inc
                .iter()
                .any(|(src, _)| matches!(kind_of(src), "assess" | "concl" | "hyp"))
            {
                return 3;
            }
            4
        };
        let uses = [
            "Supports the current answer",
            "Recorded against the current answer",
            "Used in comparisons or earlier decisions",
            "Weighed for or against an explanation, or a set-aside answer",
            "Not used by any record yet",
            "Invalid: not evidence either way",
        ];
        let ev_groups: Vec<Value> = uses
            .iter()
            .enumerate()
            .map(|(k, h)| {
                let members: Vec<String> = c
                    .ids("obs")
                    .iter()
                    .filter(|o| use_of(o) == k)
                    .cloned()
                    .collect();
                json!({"h": h, "rows": self.rows(&members)})
            })
            .collect();
        let cmp_all = c.ids("cmp");
        let uncertain = self.uncertain();
        let evaluative = c.ids("concl").is_empty() && !c.ids("dec").is_empty();
        let options = c.ids("hyp").is_empty() && !c.ids("opt").is_empty();
        let replaced: Vec<String> = c
            .ids("concl")
            .iter()
            .filter(|r| !cur.contains(r))
            .chain(c.ids("dec").iter().filter(|r| !decs.contains(r)))
            .cloned()
            .collect();
        let ruled_out: Vec<String> = c
            .ids("hyp")
            .iter()
            .filter(|h| !live.contains(h))
            .cloned()
            .collect();
        let gone = |r: &Option<String>| {
            matches!(
                r.as_deref().map(|r| c.state(r)).as_deref(),
                Some("superseded" | "rejected" | "retracted")
            )
        };
        let of_answer: Vec<String> = revs
            .iter()
            .filter(|r| self.review_subject(r).is_some_and(|s| answers.contains(&s)))
            .cloned()
            .collect();
        let of_other: Vec<String> = revs
            .iter()
            .filter(|r| {
                let s = self.review_subject(r);
                !s.as_ref().is_some_and(|s| answers.contains(s)) && !gone(&s)
            })
            .cloned()
            .collect();
        let of_replaced: Vec<String> = revs
            .iter()
            .filter(|r| {
                let s = self.review_subject(r);
                !s.as_ref().is_some_and(|s| answers.contains(s)) && gone(&s)
            })
            .cloned()
            .collect();
        let audit: Vec<Value> = c
            .d
            .blindspots
            .at("checks")
            .arr()
            .iter()
            .map(|chk| {
                let subs = chk.at("subject_refs").arr();
                json!({
                    "v": chk.at("why").s().map_or_else(|| chk.at("check_id").clone(), |why| json!(why)),
                    "sev": chk.at("severity"),
                    "refs": subs.iter().map(|s| self.hid(s.rid().unwrap_or_default())).collect::<Vec<_>>(),
                    "labels": subs.iter().map(|s| {
                        let id = s.rid().unwrap_or_default();
                        if matches!(kind_of(id), "crit" | "opt" | "dec") && c.rec(id).is_some() {
                            json!(grid_label(c, id).0)
                        } else {
                            Value::Null
                        }
                    }).collect::<Vec<_>>(),
                })
            })
            .collect();
        let current_retros: Vec<String> = retros
            .iter()
            .filter(|r| r.at("status").as_str() != Some("superseded"))
            .filter_map(|r| r.at("id").s().map(str::to_owned))
            .collect();
        let old_retros: Vec<String> = retros
            .iter()
            .filter(|r| r.at("status").as_str() == Some("superseded"))
            .filter_map(|r| r.at("id").s().map(str::to_owned))
            .collect();
        let over: serde_json::Map<String, Value> = self
            .open_items()
            .into_iter()
            .filter(|it| it["tier"] == "next" && it.at("tags").truthy())
            .filter_map(|it| Some((it["id"].as_str()?.to_owned(), it["tags"][0].clone())))
            .collect();
        let next_rows: Vec<String> = ranked
            .iter()
            .filter_map(|r| {
                r.at("gap_id")
                    .as_str()
                    .and_then(|id| self.gap_ids.get(id).cloned())
            })
            .collect();
        let any_role = c.ids("opt").iter().any(|o| self.choice_role(o).1.is_some());
        json!({
            "conclusions": {
                "name": if evaluative { "Decisions" } else { "Conclusions" },
                "intro": if evaluative {
                    "What the case decided, the questions it set out to answer, and earlier decisions it replaced."
                } else {
                    "What the case concludes now, the questions it set out to answer, and answers it set aside."
                },
                "groups": [
                    {"h": "Current", "rows": self.rows(&answers)},
                    {"h": "Questions", "rows": self.rows(c.ids("q"))},
                    {"h": "Rejected or superseded", "old": true, "rows": self.rows(&replaced)},
                ],
            },
            "explanations": {
                "name": if options { "Options" } else { "Explanations" },
                "intro": if options {
                    "The options the decision weighed, the criteria they were judged on, and each comparison."
                } else {
                    "The possible explanations the case weighed; the product calls them hypotheses."
                },
                "matrix": self.matrix(Some("How the options compared"), false),
                "groups": [
                    {"h": "Still in play", "rows": self.rows(&live)},
                    {"h": "Ruled out", "old": true, "rows": self.rows(&ruled_out)},
                    {"h": "Options", "rows": self.rows(c.ids("opt")), "derived": if any_role { json!(CHOICE_NOTE) } else { Value::Null }},
                    {"h": "Criteria", "rows": self.rows(c.ids("crit"))},
                    {"h": "Assumptions", "rows": self.rows(c.ids("asm"))},
                    {"h": "Objections", "rows": self.rows(c.ids("obj"))},
                    {"h": "Comparisons as a list", "old": true, "rows": self.rows(cmp_all)},
                ],
            },
            "tests": {
                "name": "Tests", "count": c.ids("run").len(),
                "derived": "Grouped by this viewer from the product's fields; each test says why it is in its group.",
                "intro": "What was tried or measured, grouped by what each test found; the product calls these runs.",
                "groups": test_groups,
            },
            "evidence": {
                "name": "Evidence", "count": c.ids("obs").len(),
                "intro": "Every reading and statement the case recorded, grouped by what it is used for.",
                "derived": "Grouped by this viewer from the records that cite each piece.",
                "groups": ev_groups,
            },
            "comparisons": {
                "name": "Comparisons", "count": cmp_all.len(),
                "intro": "Each option judged on each criterion; open a cell for the comparison.",
                "matrix": self.matrix(None, false),
                "groups": [{"h": "All comparisons as a list", "old": true, "rows": self.rows(cmp_all)}],
            },
            "uncertain-comparisons": {
                "name": "Comparisons", "count": cmp_all.len(),
                "intro": format!("The {} shaded cells marked “?” are the comparisons the decision was accepted over although they are uncertain.", uncertain.len()),
                "matrix": self.matrix(None, true),
                "groups": [],
            },
            "synopses": {
                "name": "Synopses",
                "intro": "Short editorial summaries of records; they are not evidence, and a stale one no longer matches its record.",
                "groups": [
                    {"h": "Synopses", "rows": self.rows(&syn)},
                    {"h": "Notes", "rows": self.rows(&notes),
                     "empty": "No notes were found at this snapshot. To add one, run the command below, then reload this page.",
                     "cmd": c.cmd(&["note", "add", "YOUR NOTE", "--on", "RECORD_ID"])},
                ],
            },
            "reviews": {
                "name": "Reviews",
                "intro": "Independent checks of the current answer, most recent first; checks of replaced records are kept below.",
                "groups": [
                    {"h": "Of the current answer", "rows": self.rows(&of_answer)},
                    {"h": "Of other records", "rows": self.rows(&of_other)},
                    {"h": "Of replaced or rejected records", "old": true, "rows": self.rows(&of_replaced)},
                ],
                "audit": audit,
            },
            "retrospectives": {
                "name": "Retrospectives",
                "intro": "What the case learned for next time, and what each lesson rests on.",
                "groups": [
                    {"h": "Current", "def": c.d.retrospective.at("notice"), "rows": self.rows(&current_retros)},
                    {"h": "Superseded", "old": true, "rows": self.rows(&old_retros)},
                ],
            },
            "gaps": {
                "name": "Gaps", "count": gaps.len(), "derived": "Plain wording by this viewer.",
                "intro": "What the product's rules find missing or stale, grouped by what each needs; they are not assignments.",
                "groups": gap_groups,
                "limits": c.d.frontier.at("limits").arr(),
            },
            "next": {
                "name": "Next steps", "derived": "Translated by this viewer from the product's next output.",
                "intro": "The product's top-ranked gaps, in its order. Open one for the exact commands.",
                "groups": [{"h": "In ranked order", "rows": next_rows, "over": over}],
                "stop": self.stop(),
            },
            "blocked": {
                "name": "Blocked or unusable",
                "intro": "Tests that are waiting or did not work, and readings that cannot be used.",
                "groups": [{"h": "Blocked, failed or invalid", "rows": self.rows(&self.blocked())}],
            },
            "sources": {
                "name": "Sources",
                "intro": "Where the evidence came from: the documents, and the files kept from them.",
                "groups": [
                    {"h": "Sources", "rows": self.rows(c.ids("src"))},
                    {"h": "Files", "old": true, "rows": self.rows(c.ids("art"))},
                ],
            },
        })
    }

    fn stop(&self) -> Value {
        let sod = self.c.d.next.at("stop_or_defer");
        if !sod.truthy() {
            return Value::Null;
        }
        let alts: Vec<Value> = sod
            .at("alternatives")
            .arr()
            .iter()
            .map(|a| json!([a.at("purpose"), self.c.argv(a.at("schema_argv").arr())]))
            .collect();
        json!({"reason": sod.at("reason"), "alts": alts})
    }

    /// Records the answer replaced: decisions it supersedes and conclusions
    /// that name it as their successor.
    fn predecessors(&self, rid: &str) -> Vec<String> {
        let c = &self.c;
        let mut out: Vec<String> = Vec::new();
        let mut todo = vec![rid.to_owned()];
        while let Some(x) = todo.pop() {
            let mut prev: Vec<String> = c
                .body(&x)
                .at("supersedes")
                .rid()
                .map(str::to_owned)
                .into_iter()
                .collect();
            prev.extend(
                c.incoming
                    .get(&x)
                    .into_iter()
                    .flatten()
                    .filter(|(_, f)| f == "successor_ref")
                    .map(|(s, _)| s.clone()),
            );
            for p in prev {
                if c.rec(&p).is_some() && p != rid && !out.contains(&p) {
                    out.push(p.clone());
                    todo.push(p);
                }
            }
        }
        out
    }

    fn question_of(&self, answers: &[String]) -> Option<String> {
        let c = &self.c;
        let qs = dedupe(
            answers
                .iter()
                .map(|a| c.body(a).at("question_ref").rid().map(str::to_owned)),
        );
        match qs.as_slice() {
            [Some(q)] if c.rec(q).is_some() => Some(q.clone()),
            _ => None,
        }
    }

    /// The brief's material caveat: a sentence, or a reason with conditions
    /// that name criteria.
    fn caveat(&self) -> Value {
        let brief = &self.c.d.brief;
        self.caveat_from(
            brief.at("material_caveat"),
            brief.path(&["contradiction", "references"]),
        )
    }

    /// The caveat a card shows: the record's own material caveat. The
    /// brief's caveat (with its conditions and the reading that contradicts
    /// it) is used only when it is that same caveat, or when the case has a
    /// single answer; the brief reports one caveat for the case, taken from
    /// one outcome, so on a case with several answers it would otherwise
    /// repeat on every card.
    fn card_caveat(&self, rid: &str, single: bool) -> Value {
        let c = &self.c;
        let rec = c.rec(rid).unwrap_or(&NULL);
        let own = rec.at("material_caveat");
        let brief = c.d.brief.at("material_caveat");
        let known = |mc: &Value| mc.at("state").as_str() == Some("known");
        let same = known(own)
            && known(brief)
            && own.at("value") == brief.at("value")
            && own.at("reason") == brief.at("reason");
        if same || (single && !known(own)) {
            return self.caveat();
        }
        self.caveat_from(own, rec.path(&["contradiction", "references"]))
    }

    fn caveat_from(&self, mc: &Value, contradiction: &Value) -> Value {
        let c = &self.c;
        if mc.at("state").as_str() != Some("known") {
            return Value::Null;
        }
        let contra: Vec<String> = ref_ids(contradiction).iter().map(|r| self.hid(r)).collect();
        let conds: Vec<Value> = mc
            .at("conditions")
            .arr()
            .iter()
            .map(|x| {
                let k = x.at("criterion_ref").rid();
                let known = k.filter(|k| c.rec(k).is_some());
                json!({
                    "text": x.at("reason"),
                    "id": k.map(|k| self.hid(k)),
                    "label": known.map(|k| grid_label(c, k).0),
                    "title": known.map(|k| c.title(k)),
                })
            })
            .collect();
        let note = conds
            .iter()
            .any(|x| x["label"].truthy() && x["label"] != x["title"]);
        let text = if mc.at("value").truthy() {
            mc.at("value")
        } else {
            mc.at("reason")
        };
        json!({"text": text, "contradiction": contra, "conditions": conds, "note": if note { json!(LABEL_NOTE) } else { Value::Null }})
    }

    /// What the case set aside, by recorded status.
    fn ruled_out(&self, answers: &[String]) -> Vec<Value> {
        let c = &self.c;
        let mut out = Vec::new();
        let gone = [
            "rejected",
            "superseded",
            "retracted",
            "withdrawn",
            "ruled_out",
            "ineligible",
        ];
        let mut group = |ids: Vec<String>,
                         one: &str,
                         many: &str,
                         derived: Option<&str>,
                         state: Option<&str>| {
            let mut by: Vec<(String, Vec<String>)> = Vec::new();
            for r in ids {
                let st = state.map_or_else(|| c.state(&r), str::to_owned);
                match by.iter_mut().find(|(s, _)| *s == st) {
                    Some((_, rs)) => rs.push(r),
                    None => by.push((st, vec![r])),
                }
            }
            for (st, rs) in by {
                let n = rs.len();
                let kind = kind_of(&rs[0]).to_owned();
                out.push(json!({
                    "state": st,
                    "label": if n == 1 { one.to_owned() } else { format!("{many} ({n})") },
                    "ids": rs.iter().map(|r| self.hid(r)).collect::<Vec<_>>(),
                    "derived": derived,
                    "kind": kind,
                    "href": if matches!(kind.as_str(), "hyp" | "opt") { "explanations" } else { "conclusions" },
                }));
            }
        };
        let is_gone = |r: &String| {
            let st = c.state(r);
            gone.contains(&st.as_str())
        };
        group(
            c.ids("hyp")
                .iter()
                .filter(|h| c.state(h).starts_with("rejected") || is_gone(h))
                .cloned()
                .collect(),
            "Rival explanation ruled out",
            "Rival explanations ruled out",
            None,
            None,
        );
        group(
            c.ids("concl")
                .iter()
                .filter(|r| is_gone(r))
                .cloned()
                .collect(),
            "Earlier conclusion (set aside)",
            "Earlier conclusions (set aside)",
            None,
            None,
        );
        group(
            c.ids("dec")
                .iter()
                .filter(|r| is_gone(r))
                .cloned()
                .collect(),
            "Earlier decision (replaced)",
            "Earlier decisions (replaced)",
            None,
            None,
        );
        group(
            c.ids("opt")
                .iter()
                .filter(|o| c.state(o).starts_with("rejected") || is_gone(o))
                .cloned()
                .collect(),
            "Option ruled out",
            "Options ruled out",
            None,
            None,
        );
        let chosen: Vec<Option<String>> = answers
            .iter()
            .map(|a| {
                c.body(a)
                    .path(&["choice", "option_ref"])
                    .rid()
                    .map(str::to_owned)
            })
            .collect();
        let compared = dedupe(
            answers
                .iter()
                .flat_map(|a| ref_ids(c.body(a).at("compared_alternatives"))),
        );
        let others: Vec<String> = compared
            .into_iter()
            .filter(|o| !chosen.contains(&Some(o.clone())) && c.rec(o).is_some() && !is_gone(o))
            .collect();
        group(
            others,
            "Option not chosen",
            "Options not chosen",
            Some(CHOICE_NOTE),
            Some("not_chosen"),
        );
        out
    }

    /// Reviews of the answer and of what it replaced, in journal order.
    fn review_trail(&self, answers: &[String]) -> Value {
        let c = &self.c;
        let mut about: Vec<(String, Option<String>)> =
            answers.iter().map(|a| (a.clone(), None)).collect();
        for a in answers {
            for p in self.predecessors(a) {
                if !about.iter().any(|(k, _)| *k == p) {
                    about.push((p.clone(), Some(p)));
                }
            }
        }
        let mut rows: Vec<Value> = Vec::new();
        for (rid, older) in &about {
            for r in self.reviews_of(rid) {
                let b = c.body(&r);
                let kind = b.at("kind");
                let verdict = b
                    .at("verdict")
                    .s()
                    .map_or_else(|| c.state(&r), str::to_owned);
                let word = match (kind.as_str(), verdict.as_str()) {
                    (Some("validation"), "supports") => json!("validated"),
                    (Some("blindspot"), "gaps_identified") => json!("challenged"),
                    _ => Value::Null,
                };
                let row = json!({
                    "id": self.hid(&r), "step": c.seq(&r),
                    "at": crate::case::header(c.rec(&r)).at("recorded_at"),
                    "kind": review_kind(kind), "verdict": verdict,
                    "about": older.as_ref().map(|o| self.hid(o)), "word": word,
                });
                // The last row for each review wins, at its first place.
                match rows.iter().position(|x| x["id"] == row["id"]) {
                    Some(at) => rows[at] = row,
                    None => rows.push(row),
                }
            }
        }
        rows.sort_by_key(|r| r["step"].as_i64().unwrap_or(0));
        let times: Vec<Option<String>> = rows
            .iter()
            .map(|r| r["at"].as_str().and_then(when))
            .collect();
        let distinct = dedupe(times.iter().cloned());
        let by_time = times.iter().all(Option::is_some) && distinct.len() == times.len();
        let snapshot = rows.clone();
        for (i, r) in rows.iter_mut().enumerate() {
            let same: Vec<&Value> = snapshot
                .iter()
                .filter(|x| x["about"] == r["about"])
                .collect();
            let index = same.iter().position(|x| x["id"] == r["id"]).unwrap_or(0);
            r["when"] = if by_time {
                json!(times[i])
            } else {
                json!(ordinal(index, same.len()))
            };
        }
        let shared = if by_time || !times.iter().all(Option::is_some) || distinct.len() != 1 {
            Value::Null
        } else {
            json!(times[0])
        };
        let mut words: Vec<(String, usize)> = Vec::new();
        for r in &rows {
            if r["about"].truthy() || !r["word"].truthy() {
                continue;
            }
            let word = r["word"].as_str().unwrap_or_default().to_owned();
            match words.last_mut() {
                Some((last, n)) if *last == word => *n += 1,
                _ => words.push((word, 1)),
            }
        }
        let phrase = words
            .iter()
            .map(|(w, n)| match n {
                1 => w.clone(),
                2 => format!("{w} twice"),
                n => format!("{w} {n} times"),
            })
            .collect::<Vec<_>>()
            .join(", then ");
        let sentence = if phrase.is_empty() {
            Value::Null
        } else {
            json!(format!("{}.", upper_first(&phrase)))
        };
        json!({"rows": rows, "sentence": sentence, "shared": shared})
    }

    /// For a review that found gaps: whether what it raised is still open
    /// (derived from the questions it raised).
    fn challenge_state(&self, handle: &str) -> Vec<Value> {
        let c = &self.c;
        let Some(rid) = c.ids("rev").iter().find(|r| self.hid(r) == handle) else {
            return vec![];
        };
        let b = c.body(rid);
        if b.at("verdict").as_str() != Some("gaps_identified") {
            return vec![];
        }
        let qs = dedupe(
            b.at("novel_gaps")
                .arr()
                .iter()
                .flat_map(|g| ref_ids(g.at("record_refs")))
                .filter(|r| kind_of(r) == "q" && c.rec(r).is_some()),
        );
        if qs.is_empty() {
            return vec![json!(", not yet answered by a later review")];
        }
        let open_q: Vec<&String> = qs
            .iter()
            .filter(|q| c.body(q).at("disposition").as_str() == Some("open"))
            .collect();
        if let Some(first) = open_q.first() {
            let word = if qs.len() == 1 {
                "question"
            } else {
                "questions"
            };
            let link = link(&self.hid(first), word, Some(c.title(first)));
            if qs.len() == 1 {
                return vec![json!(", its "), link, json!(" is still open")];
            }
            return vec![
                json!(format!(", {} of its {} ", open_q.len(), qs.len())),
                link,
                json!(" are still open"),
            ];
        }
        vec![
            json!(", since answered: "),
            link(&self.hid(&qs[0]), "its question", Some(c.title(&qs[0]))),
        ]
    }

    /// How far to trust it: one row per facet, concerns first, then tallies.
    fn trust_rows(&self, s: &Value, answers: &[String]) -> Value {
        let c = &self.c;
        let mut rows: Vec<Value> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        let mut mark = |note: &str| -> usize {
            if !notes.iter().any(|n| n == note) {
                notes.push(note.to_owned());
            }
            notes.iter().position(|n| n == note).unwrap_or(0) + 1
        };
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let names = |ids: &[String]| -> Vec<Value> {
            let mut out = Vec::new();
            for (i, r) in ids.iter().enumerate() {
                let full = c.title(r);
                let short = grid_label(c, r).0;
                if i > 0 {
                    out.push(json!(", "));
                }
                let title = (short != full).then_some(full);
                out.push(link(&self.hid(r), &short, title));
            }
            out
        };
        for a in answers {
            let over = c
                .rec(a)
                .unwrap_or(&NULL)
                .path(&["challenges", "accepted_over"]);
            let hard: Vec<String> = ref_ids(over.at("conditional_hard_criteria"))
                .into_iter()
                .filter(|r| c.rec(r).is_some())
                .collect();
            if !hard.is_empty() {
                let mut parts = vec![
                    json!("Accepted although "),
                    link(
                        &self.hid(a),
                        &plural(hard.len(), "hard criterion", "hard criteria"),
                        None,
                    ),
                    json!(format!(
                        " {} met only on conditions: ",
                        if hard.len() == 1 { "is" } else { "are" }
                    )),
                ];
                parts.extend(names(&hard));
                let mut row = json!({"label": "Conditions", "parts": parts});
                if hard.iter().any(|r| grid_label(c, r).1) {
                    row["mark"] = json!(mark(
                        "short names, from each title (hover for the full title)"
                    ));
                }
                rows.push(row);
            }
            let objs: Vec<String> = ref_ids(over.at("open_objections"))
                .into_iter()
                .filter(|r| c.rec(r).is_some())
                .collect();
            if !objs.is_empty() {
                rows.push(json!({"label": "Objections", "parts": [
                    "Accepted although ",
                    link(&self.hid(a), &plural(objs.len(), "objection", "objections"), None),
                    format!(" {} still open", if objs.len() == 1 { "is" } else { "are" }),
                ]}));
            }
        }
        let asm: Vec<String> = dedupe(
            answers
                .iter()
                .flat_map(|a| ref_ids(c.body(a).at("assumption_refs"))),
        )
        .into_iter()
        .filter(|x| c.rec(x).is_some())
        .collect();
        if !asm.is_empty() {
            let parts = if asm.len() == 1 {
                vec![
                    link(&self.hid(&asm[0]), "1", None),
                    json!(format!(", {}: ", st_word(&c.state(&asm[0])))),
                    link(&self.hid(&asm[0]), &c.title(&asm[0]), None),
                ]
            } else {
                let mut by: Vec<(String, usize)> = Vec::new();
                for r in &asm {
                    let w = st_word(&c.state(r));
                    match by.iter_mut().find(|(k, _)| *k == w) {
                        Some((_, n)) => *n += 1,
                        None => by.push((w, 1)),
                    }
                }
                vec![
                    link("explanations", &asm.len().to_string(), None),
                    json!(format!(
                        ": {}",
                        by.iter()
                            .map(|(k, n)| format!("{n} {k}"))
                            .collect::<Vec<_>>()
                            .join(" · ")
                    )),
                ]
            };
            rows.push(json!({"label": if asm.len() == 1 { "Assumption" } else { "Assumptions" }, "parts": parts}));
        }
        let rv = s.path(&["reviews", "rows"]).arr();
        let mine: Vec<&Value> = rv.iter().filter(|r| !r["about"].truthy()).collect();
        if let Some(last) = mine.last() {
            let sentence = s
                .path(&["reviews", "sentence"])
                .as_str()
                .unwrap_or_default()
                .trim_end_matches('.')
                .to_owned();
            let mut parts = vec![if sentence.is_empty() {
                json!("Latest: ")
            } else {
                json!(format!("{sentence}: "))
            }];
            parts.push(link(
                last["id"].as_str().unwrap_or_default(),
                last["kind"].as_str().unwrap_or_default(),
                None,
            ));
            parts.push(json!(format!(
                " {}",
                verdict_word(last["verdict"].as_str().unwrap_or_default())
            )));
            parts.extend(self.challenge_state(last["id"].as_str().unwrap_or_default()));
            if rv.len() > 1 {
                parts.push(json!(" · "));
                parts.push(link("reviews", &format!("{} earlier", rv.len() - 1), None));
            }
            let mut row = json!({"label": "Reviews", "parts": parts});
            if !sentence.is_empty() {
                row["mark"] = json!(mark(
                    "the review summary, from each review's kind and verdict; whether a challenge is open, from the questions it raised (the product records no status for a challenge)"
                ));
            }
            rows.push(row);
        }
        let bar = |pairs: &[Value], word: &[(&str, &str)]| -> Vec<Value> {
            pairs
                .iter()
                .filter_map(|pair| {
                    let k = pair[0].as_str()?;
                    let n = pair[1].as_u64()?;
                    (n > 0).then(|| {
                        let w = word
                            .iter()
                            .find(|(key, _)| *key == k)
                            .map_or_else(|| st_word(k), |(_, w)| (*w).to_owned());
                        json!({"k": k, "n": n, "w": w})
                    })
                })
                .collect()
        };
        let total = |pairs: &[Value]| pairs.iter().filter_map(|p| p[1].as_u64()).sum::<u64>();
        let tests = s.at("tests").arr();
        if !tests.is_empty() {
            rows.push(json!({
                "label": "Tests",
                "parts": [link("tests", &total(tests).to_string(), None), ": "],
                "bar": bar(tests, &[]),
                "mark": mark(if tests.iter().any(|p| p[0] == "t_other") {
                    "the test groups, from each test's execution and evidence fields. “Effect not recorded”: the test ran and nothing marks its evidence invalid, but no coverage cell or assessment says whether it found an effect, so it counts as neither positive nor negative. The product records no kind of result for a test."
                } else {
                    "the test groups, from each test's execution and evidence fields"
                }),
            }));
        }
        let unc = self.uncertain();
        let comparisons = s.at("comparisons").arr();
        if !comparisons.is_empty() {
            let mut row = json!({
                "label": "Comparisons",
                "parts": [link("comparisons", &total(comparisons).to_string(), None), ": "],
                "bar": bar(comparisons, &[("meets", "meet"), ("partially_meets", "partly"), ("fails", "fail")]),
            });
            if !unc.is_empty() {
                row["after"] = json!([
                    " · ",
                    link(
                        "uncertain-comparisons",
                        &format!("{} uncertain →", unc.len()),
                        None
                    )
                ]);
            }
            rows.push(row);
        }
        let hyps = c.ids("hyp");
        if !hyps.is_empty() {
            let mut by: Vec<(String, u64)> = Vec::new();
            for r in hyps {
                let st = c.state(r);
                let k = if st.starts_with("rejected") {
                    "rejected".to_owned()
                } else {
                    st
                };
                match by.iter_mut().find(|(key, _)| *key == k) {
                    Some((_, n)) => *n += 1,
                    None => by.push((k, 1)),
                }
            }
            by.sort_by_key(|(k, _)| k == "rejected");
            let pairs: Vec<Value> = by.iter().map(|(k, n)| json!([k, n])).collect();
            rows.push(json!({
                "label": "Explanations",
                "parts": [link("explanations", &hyps.len().to_string(), None), ": "],
                "bar": bar(&pairs, &[("rejected", "ruled out")]),
            }));
        }
        let own_hyp = !hyps.is_empty();
        let mut phrases: Vec<(String, String, bool)> = Vec::new();
        for g in s.at("ruledOut").arr() {
            let kind = g["kind"].as_str().unwrap_or_default();
            if own_hyp && kind == "hyp" {
                continue;
            }
            let n = g["ids"].arr().len();
            let noun: (String, String) = match kind {
                "dec" => ("earlier decision".into(), "earlier decisions".into()),
                "concl" => ("earlier conclusion".into(), "earlier conclusions".into()),
                "hyp" => ("rival explanation".into(), "rival explanations".into()),
                "opt" if g["state"] == "not_chosen" => {
                    ("other option".into(), "other options".into())
                }
                "opt" => ("option ruled out".into(), "options ruled out".into()),
                other => {
                    let name = kind_name(other).unwrap_or("record").to_lowercase();
                    (name.clone(), format!("{name}s"))
                }
            };
            let text = if n == 1 && noun.0.starts_with("earlier") {
                noun.0.clone()
            } else {
                plural(n, &noun.0, &noun.1)
            };
            phrases.push((
                g["href"].as_str().unwrap_or_default().to_owned(),
                text,
                g["derived"].truthy(),
            ));
        }
        if !phrases.is_empty() {
            let mut parts = Vec::new();
            for (i, (href, text, _)) in phrases.iter().enumerate() {
                if i > 0 {
                    parts.push(json!(if i == phrases.len() - 1 {
                        " and "
                    } else {
                        ", "
                    }));
                }
                let t = if i == 0 {
                    upper_first(text)
                } else {
                    text.clone()
                };
                parts.push(link(href, &t, None));
            }
            let mut row = json!({"label": "Set aside", "parts": parts});
            if phrases.iter().any(|p| p.2) {
                row["mark"] = json!(mark(
                    "“other options”, from the decision's choice; options record no chosen state"
                ));
            }
            rows.push(row);
        }
        json!({"rows": rows, "notes": notes})
    }

    /// One list: next's ranked gaps in its order, then blocked or unusable
    /// items next does not rank, then next's stop-or-defer option.
    pub(crate) fn open_items(&self) -> Vec<Value> {
        let c = &self.c;
        let mut items: Vec<Value> = Vec::new();
        let mut seen: Vec<(String, String)> = Vec::new();
        let seen_get = |seen: &[(String, String)], k: &str| {
            seen.iter().find(|(s, _)| s == k).map(|(_, v)| v.clone())
        };
        let gaps = c.d.frontier.at("gaps").arr();
        let gap_by_id = |id: &Value| gaps.iter().find(|g| g.at("gap_id") == id);
        let blocked = self.blocked();
        for r in self.ranked() {
            let Some(g) = gap_by_id(r.at("gap_id")) else {
                continue;
            };
            let Some(gid) = self.gap_route(g) else {
                continue;
            };
            let subs: Vec<String> = subjects(g)
                .into_iter()
                .filter(|s| *s != c.case_id)
                .collect();
            if !subs.is_empty() && subs.iter().all(|s| seen_get(&seen, s).is_some()) {
                continue;
            }
            let mut item = json!({"tier": "next", "id": gid, "rank": r.at("rank")});
            if g.at("rule_id").as_str() == Some("case.blockers_unchanged") {
                item["tags"] = json!(["s_stalled"]);
                let links: Vec<Value> = stall_info(g)
                    .0
                    .iter()
                    .map(|b| match seen_get(&seen, b) {
                        Some(href) => {
                            let n = items
                                .iter()
                                .position(|x| x["id"].as_str() == Some(href.as_str()))
                                .map_or(0, |i| i + 1);
                            json!({"href": href, "text": format!("item {n} above")})
                        }
                        None => json!({"href": self.hid(b), "text": brief_name(&c.title(b), 9)}),
                    })
                    .collect();
                item["links"] = json!(links);
            } else {
                let own: Vec<String> = subs
                    .iter()
                    .filter(|s| blocked.contains(s))
                    .filter_map(|s| self.badges(s).into_iter().next())
                    .collect();
                item["tags"] = if own.is_empty() {
                    json!([gap_badge(g.at("status").as_str().unwrap_or_default())])
                } else {
                    json!([own[0]])
                };
            }
            items.push(item);
            for s in subs {
                if seen_get(&seen, &s).is_none() {
                    seen.push((s, gid.clone()));
                }
            }
        }
        for rid in &blocked {
            if seen_get(&seen, rid).is_some() {
                continue;
            }
            // The gap that says why the record is held back, before any
            // advisory flag on the same record.
            let mine: Vec<&Value> = gaps
                .iter()
                .filter(|g| subjects(g) == [rid.clone()])
                .collect();
            let g = mine
                .iter()
                .find(|g| {
                    matches!(
                        g.at("rule_id").as_str(),
                        Some(
                            "observation.invalid_or_missing_source_match"
                                | "observation.validity_context_missing"
                        )
                    )
                })
                .or_else(|| mine.first())
                .copied();
            let id = g
                .and_then(|g| self.gap_route(g))
                .unwrap_or_else(|| self.hid(rid));
            // The record's own first badge, unless it says nothing is wrong
            // ("Valid" on a reading held back by a quality gap): then the
            // gap's badge. The prototype showed the record's badge alone.
            let own = self.badges(rid).into_iter().next();
            let tags: Vec<String> = match (own, g) {
                (Some(own), Some(g)) if matches!(own.as_str(), "valid" | "current") => {
                    vec![gap_badge(g.at("status").as_str().unwrap_or_default()).to_owned()]
                }
                (own, _) => own.into_iter().collect(),
            };
            // The reason, as a quieter second line: the assessor's own
            // rationale for an invalid reading.
            let rationale = c
                .body(rid)
                .path(&["measurement_assessment", "judgments"])
                .arr()
                .iter()
                .rev()
                .find(|j| j.at("validity").as_str() == Some("invalid"))
                .and_then(|j| j.at("rationale").s())
                .map(|t| without_ids(c, t));
            let note = rationale;
            items.push(json!({"tier": "blocked", "id": id, "tags": tags, "note": note}));
            seen.push((rid.clone(), id));
        }
        for g in gaps {
            if g.at("status").as_str() == Some("blocked_by_quality")
                && subjects(g).is_empty()
                && let Some(id) = self.gap_route(g)
                && !items.iter().any(|i| i["id"].as_str() == Some(id.as_str()))
            {
                items.push(json!({"tier": "blocked", "id": id, "tags": ["g_quality"]}));
            }
        }
        let sod = self.stop();
        if sod.truthy() {
            let alts: Vec<Value> = sod["alts"].arr().iter().map(|a| a[0].clone()).collect();
            items.push(json!({"tier": "stop", "id": "stop-or-defer", "tags": ["s_stop"], "text": sod["reason"], "alts": alts}));
        }
        items
    }

    /// The lead among current answers of one kind (derived): the one linked
    /// to the case's question, then the furthest along in review
    /// (validated or accepted, then ready for review, then the rest), then
    /// the latest.
    fn lead(&self, ids: &[String], question: Option<&str>) -> Option<String> {
        let c = &self.c;
        let rank = |rid: &String| {
            let linked = question.is_some_and(|q| c.body(rid).at("question_ref").rid() == Some(q));
            let stage = match c.state(rid).as_str() {
                "validated" | "accepted" | "conditional" => 0,
                "review_ready" => 1,
                "candidate" | "proposed" => 2,
                _ => 3,
            };
            (!linked, stage, std::cmp::Reverse(c.seq(rid)))
        };
        ids.iter().min_by_key(|rid| rank(rid)).cloned()
    }

    /// One card per kind of answer, the lead conclusion and the lead
    /// decision, ordered by the case's mode; every other current answer as
    /// one line under them, with the answers that share a title together.
    fn answer_cards(
        &self,
        conclusions: &[String],
        decisions: &[String],
        question: Option<&str>,
    ) -> (Vec<String>, Value, Value) {
        let c = &self.c;
        let lead_c = self.lead(conclusions, question);
        let lead_d = self.lead(decisions, question);
        let evaluate = c.body(&c.case_id).at("mode").as_str() == Some("evaluate")
            || c.d.brief.path(&["case", "mode"]).as_str() == Some("evaluate");
        let mut leads: Vec<String> = if evaluate {
            lead_d.iter().chain(lead_c.iter()).cloned().collect()
        } else {
            lead_c.iter().chain(lead_d.iter()).cloned().collect()
        };
        leads.dedup();
        let single = conclusions.len() + decisions.len() == 1;
        let others: Vec<&String> = conclusions
            .iter()
            .chain(decisions)
            .filter(|rid| !leads.contains(rid))
            .collect();
        let several = conclusions.len() > 1 || decisions.len() > 1;
        let lead_note = "Picked by this viewer as the lead answer: first the one linked to the case's question, then the one furthest along in review (validated or accepted, then ready for review), then the latest. The product does not mark one answer as the answer.";
        let cards: Vec<Value> = leads
            .iter()
            .map(|rid| {
                let title = c.title(rid);
                let same: Vec<Value> = others
                    .iter()
                    .filter(|o| c.title(o) == title)
                    .map(|o| json!({"id": self.hid(o), "badge": self.badges(o).first()}))
                    .collect();
                let kind = kind_name(kind_of(rid))
                    .unwrap_or("Conclusion")
                    .to_lowercase();
                let mut but = self.card_caveat(rid, single);
                if but.truthy() {
                    but["owner"] = json!(self.hid(rid));
                }
                json!({
                    "id": self.hid(rid),
                    "label": format!("Current {kind}"),
                    "kind": kind,
                    "but": but,
                    "same": same,
                    "leadNote": if several { json!(lead_note) } else { Value::Null },
                })
            })
            .collect();
        // Other current answers, one line each; identical titles share a line.
        let mut rows: Vec<(String, Vec<String>)> = Vec::new();
        for rid in &others {
            let title = c.title(rid);
            if leads.iter().any(|l| c.title(l) == title) {
                continue;
            }
            match rows.iter_mut().find(|(t, _)| *t == title) {
                Some((_, ids)) => ids.push((*rid).clone()),
                None => rows.push((title, vec![(*rid).clone()])),
            }
        }
        let n: usize = rows.iter().map(|(_, ids)| ids.len()).sum();
        let also = json!({
            "n": n,
            "rows": rows.iter().map(|(_, ids)| json!({
                "id": self.hid(&ids[0]),
                "badge": self.badges(&ids[0]).first(),
                "kind": kind_name(kind_of(&ids[0])).unwrap_or("Record").to_lowercase(),
                "same": ids[1..].iter().map(|o| json!({"id": self.hid(o), "badge": self.badges(o).first()})).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        });
        (leads, json!(cards), also)
    }

    pub(crate) fn summary(&self) -> Value {
        let c = &self.c;
        let brief = &c.d.brief;
        let cb = c.body(&c.case_id);
        let cur = self.current_conclusions();
        let answers: Vec<String> = cur
            .iter()
            .chain(&self.current_decisions())
            .cloned()
            .collect();
        let ranked = self.ranked();
        let mut kinds: Vec<(&str, u64)> = Vec::new();
        for r in c.ids("run") {
            let k = c.test_kind_of(r);
            match kinds.iter_mut().find(|(key, _)| *key == k) {
                Some((_, n)) => *n += 1,
                None => kinds.push((k, 1)),
            }
        }
        let retros: Vec<&Value> =
            c.d.retrospective
                .at("retrospectives")
                .arr()
                .iter()
                .filter(|r| r.at("status").as_str() != Some("superseded"))
                .collect();
        let lessons: Vec<&str> = retros
            .iter()
            .flat_map(|r| r.at("lessons").arr().iter().map(|l| c.lesson_label(l).0))
            .collect();
        let mut revs = c.ids("rev").to_vec();
        revs.sort_by_key(|r| std::cmp::Reverse(c.seq(r)));
        let latest_bs = revs
            .iter()
            .find(|r| c.body(r).at("kind").as_str() == Some("blindspot"));
        let syn: Vec<&String> = c
            .ids("ann")
            .iter()
            .filter(|a| c.body(a).at("role").as_str() == Some("synopsis"))
            .collect();
        let stale = syn
            .iter()
            .filter(|a| self.badges(a).first().map(String::as_str) != Some("current"))
            .count();
        let open_q: Vec<&String> = c
            .ids("q")
            .iter()
            .filter(|q| c.body(q).at("disposition").as_str() == Some("open"))
            .collect();
        let contra = ref_ids(brief.path(&["contradiction", "references"]));
        let q = self.question_of(&answers);
        let unlinked: Vec<&String> = answers
            .iter()
            .filter(|a| c.body(a).at("question_ref").rid().is_none())
            .collect();
        let kind_lower = |rid: &str| kind_name(kind_of(rid)).unwrap_or("Record").to_lowercase();
        let (remark, remark_note) = if let (Some(first), false) =
            (unlinked.first(), open_q.is_empty())
        {
            (
                json!(format!(
                    "{} {} still recorded as open; nothing links the {} to a question.",
                    open_q.len(),
                    if open_q.len() == 1 {
                        "question is"
                    } else {
                        "questions are"
                    },
                    kind_lower(first)
                )),
                json!(
                    "Noticed by this viewer: the product does not link this answer to a question."
                ),
            )
        } else if q
            .as_ref()
            .is_some_and(|q| c.body(q).at("disposition").as_str() == Some("open"))
            && !answers.is_empty()
        {
            (
                json!(format!(
                    "The question this {} answers is still recorded as open.",
                    kind_lower(&answers[0])
                )),
                json!("Noticed by this viewer from the question's recorded disposition."),
            )
        } else {
            (Value::Null, Value::Null)
        };
        let cmp_ids = dedupe(
            answers
                .iter()
                .flat_map(|a| ref_ids(c.body(a).at("comparison_refs"))),
        );
        let mut outcomes: Vec<(String, u64)> = Vec::new();
        for x in &cmp_ids {
            let o = c.body(x).at("outcome").s().unwrap_or("unknown").to_owned();
            match outcomes.iter_mut().find(|(k, _)| *k == o) {
                Some((_, n)) => *n += 1,
                None => outcomes.push((o, 1)),
            }
        }
        let known = ["meets", "partially_meets", "fails", "unknown"];
        let mut comparisons: Vec<Value> = known
            .iter()
            .filter_map(|k| {
                outcomes
                    .iter()
                    .find(|(o, _)| o == k)
                    .map(|(o, n)| json!([o, n]))
            })
            .collect();
        comparisons.extend(
            outcomes
                .iter()
                .filter(|(o, _)| !known.contains(&o.as_str()))
                .map(|(o, n)| json!([o, n])),
        );
        let mut accepted_over = Vec::new();
        for a in &answers {
            let over = c
                .rec(a)
                .unwrap_or(&NULL)
                .path(&["challenges", "accepted_over"]);
            for (key, one, many) in [
                (
                    "conditional_hard_criteria",
                    "hard criterion met only on conditions",
                    "hard criteria met only on conditions",
                ),
                (
                    "uncertain_comparisons",
                    "uncertain comparison",
                    "uncertain comparisons",
                ),
                ("open_objections", "open objection", "open objections"),
            ] {
                let ids = ref_ids(over.at(key));
                if ids.is_empty() {
                    continue;
                }
                let few = ids.len() <= 3;
                accepted_over.push(json!({
                    "n": ids.len(),
                    "what": if ids.len() == 1 { one } else { many },
                    "href": if key == "uncertain_comparisons" { "uncertain-comparisons".to_owned() } else { self.hid(a) },
                    "ids": if few { self.rows(&ids) } else { vec![] },
                    "labels": if few { ids.iter().map(|i| grid_label(c, i).0).collect::<Vec<_>>() } else { vec![] },
                    "derived": if few && ids.iter().any(|i| grid_label(c, i).1) { json!(GRID_NOTE) } else { Value::Null },
                }));
            }
        }
        let assumptions: Vec<String> = dedupe(
            answers
                .iter()
                .flat_map(|a| ref_ids(c.body(a).at("assumption_refs"))),
        )
        .into_iter()
        .filter(|a| c.rec(a).is_some())
        .collect();
        let tests: Vec<Value> = TEST_ORDER
            .iter()
            .filter_map(|k| {
                kinds
                    .iter()
                    .find(|(key, _)| key == k)
                    .map(|(key, n)| json!([key, n]))
            })
            .collect();
        // The question the answers name; else the case's only question;
        // else its objective; else its title (a case recorded without an
        // objective is often titled with its question).
        let only_question = match c.ids("q") {
            [one] => Some(one.clone()),
            _ => None,
        };
        let shown_q = q.clone().or_else(|| only_question.clone());
        let question = shown_q
            .as_ref()
            .and_then(|q| c.body(q).at("wording").s().map(|w| json!(w)))
            .or_else(|| cb.at("objective").s().map(|o| json!(o)))
            .or_else(|| cb.at("title").s().map(|t| json!(t)))
            .unwrap_or(Value::Null);
        let next: Vec<String> = ranked
            .iter()
            .filter_map(|r| {
                r.at("gap_id")
                    .as_str()
                    .and_then(|id| self.gap_ids.get(id).cloned())
            })
            .collect();
        let decisions = self.current_decisions();
        let (leads, cards, also) = self.answer_cards(&cur, &decisions, q.as_deref());
        let mut out = json!({
            "case": self.hid(&c.case_id),
            "question": question,
            "questionId": self.hid(shown_q.as_deref().unwrap_or(&c.case_id)),
            "scope": brief.path(&["case", "scope", "value"]),
            "openQuestions": open_q.len(),
            "conclusion": self.rows(&leads),
            "cards": cards,
            "also": also,
            "rejected": c.ids("concl").len() - cur.len(),
            "answerKind": leads.first().map_or_else(|| "conclusion".to_owned(), |a| kind_name(kind_of(a)).unwrap_or("Conclusion").to_lowercase()),
            "remark": remark, "remarkNote": remark_note,
            "caveat": brief.path(&["material_caveat", "value"]),
            "contradiction": self.rows(&contra),
            "but": self.caveat(),
            "blocked": self.rows(&self.blocked()),
            "next": next,
            "tests": tests,
            "comparisons": comparisons,
            "ruledOut": self.ruled_out(&answers),
            "reviews": self.review_trail(&answers),
            "acceptedOver": accepted_over,
            "assumptions": self.rows(&assumptions),
            "open": self.open_items(),
            "synopses": [syn.len(), stale],
            "retro": retros.first().and_then(|r| r.at("id").s()).map(|id| self.hid(id)),
            "lessons": lessons,
            "latestChallenge": latest_bs.map(|r| self.hid(r)),
            "gaps": c.d.frontier.at("gaps").arr().len(),
        });
        out["trust"] = self.trust_rows(&out, &answers);
        let has_conditions = out["trust"]["rows"]
            .arr()
            .iter()
            .any(|r| r["label"] == "Conditions");
        if out["but"].truthy() && has_conditions {
            out["but"]["toRow"] = json!("conditions");
        }
        if has_conditions {
            for card in out["cards"].as_array_mut().into_iter().flatten() {
                if card["but"]["conditions"]
                    .arr()
                    .iter()
                    .any(|x| x["label"].truthy())
                {
                    card["but"]["toRow"] = json!("conditions");
                }
            }
        }
        let _ = pystr;
        out
    }
}
