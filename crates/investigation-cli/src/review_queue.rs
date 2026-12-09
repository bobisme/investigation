//! Answers that wait for another actor (bn-1td4): `review queue`, and the
//! receipt line that names each one a write has just left waiting.
//!
//! A lead reads its workers' hand-back reports, not cases or briefs, so a
//! proposed Decision or a Conclusion awaiting review stayed unseen. A write
//! that leaves one waiting prints `Decision for your lead:` or `Review for
//! your lead:` with the one command that another actor runs; `review queue`
//! lists every such item across the workspace. What waits is what the
//! finishing steps (`awaiting_review`, as `brief` reads it) say awaits a
//! review by someone other than the author, kept to a proposed Decision and
//! a Conclusion whose review was requested.

use std::cell::RefCell;

use investigation_core::{
    finishing::case_finishing_steps,
    header::{Actor, UtcTimestamp},
    identity::{Id, Kind},
    state::State,
    wire::{Failure, Receipt},
};
use investigation_store::Store;
use serde_json::{Value, json};

use crate::{Global, Output, display_argv};

pub(crate) const AFTER_HELP: &str = "\
Lists, for every open case in the workspace (no --case needed), each proposed
decision awaiting acceptance and each conclusion awaiting review: case, ID,
kind, short title, proposer, age and the one command another actor runs.
Items the current actor (--actor, AGENT or the init actor) proposed are listed
apart, as waiting on another actor; a decision among them shows the --self
REASON command that accepts it as its proposer (ADR 0041).
Writes nothing.
Example: investigation review queue";

/// One decision or conclusion that waits for an actor other than its author.
pub(crate) struct Item {
    case: Id,
    case_title: String,
    id: Id,
    title: String,
    proposers: Vec<Actor>,
    since: UtcTimestamp,
    command: Vec<String>,
}

impl Item {
    fn kind_word(&self) -> &'static str {
        if self.id.kind() == Kind::Decision {
            "decision"
        } else {
            "conclusion"
        }
    }

    fn proposers_text(&self) -> String {
        self.proposers
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn command_text(&self) -> String {
        display_argv(&self.command)
    }

    fn value(&self, now: Option<i64>) -> Value {
        let age = now
            .zip(unix_seconds(&self.since))
            .map(|(now, at)| (now - at).max(0));
        json!({
            "case_id": self.case,
            "case_title": self.case_title,
            "id": self.id,
            "kind": self.kind_word(),
            "title": self.title,
            "proposed_by": self.proposers,
            "since": self.since,
            "age_seconds": age,
            "command": self.command_text(),
            "argv": self.command,
        })
    }
}

/// The items of one case that await another actor, in finishing order. A
/// closed case has none.
pub(crate) fn awaiting(program: &[String], state: &State, case: Id) -> Vec<Item> {
    let Some(case_record) = state.current(case) else {
        return Vec::new();
    };
    if case_record.body["lifecycle"] == "closed" {
        return Vec::new();
    }
    let Ok(steps) = case_finishing_steps(state, case) else {
        return Vec::new();
    };
    let case_title = crate::views::record_title(case_record);
    let mut items = Vec::new();
    for answer in steps.awaiting_review() {
        let Some(record) = state.current(answer.id) else {
            continue;
        };
        let waiting = match answer.id.kind() {
            Kind::Decision => record.body["lifecycle"] == "proposed",
            Kind::Conclusion => record.body["status"] == "review_ready",
            _ => false,
        };
        if !waiting {
            continue;
        }
        let proposers: Vec<Actor> = investigation_core::pack_policy::content_authors(state, record)
            .map(|authors| authors.into_iter().collect())
            .unwrap_or_default();
        let mut command = program.to_vec();
        command.extend(["--case".to_owned(), case.to_string()]);
        if answer.id.kind() == Kind::Decision {
            command.extend(["decision", "accept"].map(str::to_owned));
            command.push(answer.id.to_string());
        } else {
            command.extend(["review", "submit"].map(str::to_owned));
            command.push(answer.id.to_string());
            command.extend(
                [
                    "--verdict",
                    "supports",
                    "--method",
                    "TEXT",
                    "--isolation",
                    "fresh_context_unblinded",
                ]
                .map(str::to_owned),
            );
        }
        items.push(Item {
            case,
            case_title: case_title.clone(),
            id: answer.id,
            title: crate::views::record_title_in(state, record),
            proposers,
            since: record.header.recorded_at.clone(),
            command,
        });
    }
    items
}

/// A title cut to `max` characters, with an ellipsis when cut.
fn short(text: &str, max: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= max {
        return text;
    }
    let mut cut: String = text.chars().take(max).collect();
    cut.push('…');
    cut
}

thread_local! {
    /// The items the write of this invocation left waiting, for its receipt.
    static LEFT_WAITING: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static LEFT_LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Note, for the receipt, each item `receipt` wrote or changed that now waits
/// for another actor. Call with the state the write left.
pub(crate) fn note_receipt(program: &[String], state: &State, case: Id, receipt: &Receipt) {
    let touched: Vec<Id> = receipt
        .created
        .iter()
        .chain(&receipt.updated)
        .map(|change| change.id)
        .collect();
    for item in awaiting(program, state, case) {
        if !touched.contains(&item.id) {
            continue;
        }
        let who = item.proposers_text();
        let title = short(&item.title, 60);
        let line = if item.id.kind() == Kind::Decision {
            format!(
                "Decision for your lead: {} in {} (\"{title}\") is proposed by {who}; another actor accepts it with: {}",
                item.id,
                item.case,
                item.command_text()
            )
        } else {
            format!(
                "Review for your lead: {} in {} (\"{title}\") awaits a review by an actor other than {who}; another actor reviews it with: {}",
                item.id,
                item.case,
                item.command_text()
            )
        };
        LEFT_WAITING.with(|list| list.borrow_mut().push(item.value(None)));
        LEFT_LINES.with(|list| list.borrow_mut().push(line));
    }
}

/// Put the noted lines last before `Next:` in the text and the items in the
/// JSON receipt as `awaiting_another_actor`. Runs once, after the receipt's
/// other lines are in place.
pub(crate) fn stamp(output: &mut Output) {
    let lines = LEFT_LINES.with(|list| std::mem::take(&mut *list.borrow_mut()));
    let items = LEFT_WAITING.with(|list| std::mem::take(&mut *list.borrow_mut()));
    if lines.is_empty() || (output.exit != 0 && output.exit != crate::PARTIAL_EXIT) {
        return;
    }
    output.set_field("awaiting_another_actor", Value::Array(items));
    let block = format!("\n{}", lines.join("\n"));
    match output.text.rfind("\nNext: ") {
        Some(at) => output.text.insert_str(at, &block),
        None => output.text.push_str(&block),
    }
}

#[derive(clap::Args)]
pub(crate) struct Args {}

pub(crate) fn run(store: &mut Store, global: &Global, _args: Args) -> Result<Output, Failure> {
    let actor = crate::selection::read_actor(store.workspace(), global.actor.as_ref(), None).ok();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok());
    let mut items = Vec::new();
    let program = crate::selection::workspace_argv(store.workspace());
    let replays = store.cases()?;
    for (case, replay) in &replays {
        items.extend(awaiting(&program, &replay.state, *case));
    }
    items.sort_by(|a, b| {
        (a.since.instant_key(), a.id.to_string()).cmp(&(b.since.instant_key(), b.id.to_string()))
    });
    // A decision the actor proposed is one it can accept as its proposer,
    // alone, with `--self` (ADR 0041); the placeholder is its reason.
    for item in &mut items {
        if item.id.kind() == Kind::Decision
            && actor
                .as_ref()
                .is_some_and(|actor| actor.is_among(&item.proposers))
        {
            item.command.extend(["--self", "REASON"].map(str::to_owned));
        }
    }
    let (mine, others): (Vec<&Item>, Vec<&Item>) = items.iter().partition(|item| {
        actor
            .as_ref()
            .is_some_and(|actor| actor.is_among(&item.proposers))
    });
    let value = json!({
        "result": "review_queue",
        "actor": actor,
        "awaiting_acceptance": others.iter().map(|item| item.value(now)).collect::<Vec<_>>(),
        "waiting_on_another_actor": mine.iter().map(|item| item.value(now)).collect::<Vec<_>>(),
    });
    let mut text = String::new();
    if items.is_empty() {
        text.push_str("Nothing awaits a review or an acceptance in any open case.");
    } else {
        let mut section = |heading: String, list: &[&Item]| {
            if list.is_empty() {
                return;
            }
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str(&heading);
            for item in list {
                let age = now
                    .zip(unix_seconds(&item.since))
                    .map_or_else(|| "age unknown".to_owned(), |(now, at)| age_text(now - at));
                text.push_str(&format!(
                    "\n{}  {}  {}  \"{}\"  by {}  {}\n  {}",
                    item.case,
                    item.id,
                    item.kind_word(),
                    short(&item.title, 60),
                    item.proposers_text(),
                    age,
                    item.command_text()
                ));
            }
        };
        section(
            format!(
                "Awaiting you ({}): another actor than the proposer accepts or reviews each.",
                others.len()
            ),
            &others,
        );
        section(
            format!(
                "Waiting on another actor ({}): you proposed these, so another actor accepts them. If you decide alone, a decision takes --self REASON: the record then says no second actor looked.",
                mine.len()
            ),
            &mine,
        );
    }
    Ok(Output::new(value, text))
}

fn age_text(seconds: i64) -> String {
    let seconds = seconds.max(0);
    match seconds {
        0..60 => format!("{seconds}s old"),
        60..3600 => format!("{}m old", seconds / 60),
        3600..86_400 => format!("{}h old", seconds / 3600),
        _ => format!("{}d old", seconds / 86_400),
    }
}

/// Seconds since the Unix epoch of a UTC timestamp (`2026-12-08T21:55:59.123Z`).
fn unix_seconds(timestamp: &UtcTimestamp) -> Option<i64> {
    let text = timestamp.to_string();
    let (date, time) = text.split_once('T')?;
    let mut date = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let mut time = time.trim_end_matches('Z').split(':');
    let hour = time.next()?.parse::<i64>().ok()?;
    let minute = time.next()?.parse::<i64>().ok()?;
    let second = time.next()?.split('.').next()?.parse::<i64>().ok()?;
    // Days from the civil date (Howard Hinnant's algorithm).
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}
