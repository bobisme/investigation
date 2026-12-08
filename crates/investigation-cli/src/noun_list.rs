//! `observation list`, `hypothesis list`, `assessment list`, `conclusion list`,
//! `option list`, `decision list` (bn-3dri), `question list` (bn-2mp3) and
//! `objection list` (bn-2zzv): the case's current records of
//! one kind, one line each. In the first 48-family run of the restructured
//! tree, agents ran `observation list` and its kin, which did not exist, to
//! find the IDs their next write needed.

use clap::{Arg, ArgMatches, Command, FromArgMatches};
use investigation_core::{
    PROGRAM_NAME,
    classification::{AudiencePolicy, Classifier, Field},
    identity::Kind,
    wire::Failure,
};
use investigation_store::Store;
use serde_json::{Value, json};

use crate::{Global, Output, scope::Scope, selection::select_case};

/// The nouns with a `list` command, their record kind and plural.
pub(crate) const LISTED: &[(&str, Kind, &str)] = &[
    ("observation", Kind::Observation, "observations"),
    ("hypothesis", Kind::Hypothesis, "hypotheses"),
    ("assessment", Kind::Assessment, "assessments"),
    ("conclusion", Kind::Conclusion, "conclusions"),
    ("option", Kind::Option, "options"),
    ("decision", Kind::Decision, "decisions"),
    ("question", Kind::Question, "questions"),
    ("objection", Kind::Objection, "objections"),
    // Written reports (bn-2gmb): `report` is a derived command, and
    // `augment` adds this leaf to it.
    ("report", Kind::Report, "reports"),
];

/// The body fields a line shows beside the ID, when they hold a string.
const STATE_FIELDS: &[&str] = &[
    "lifecycle",
    "status",
    "relation",
    "validity",
    "disposition",
    "severity",
];

/// Records a page shows unless `--limit` says otherwise.
const DEFAULT_LIMIT: u16 = 50;

/// Which records of the list one call prints.
#[derive(Clone)]
pub(crate) struct Page {
    limit: usize,
    offset: usize,
    /// `--under`: only the thread of this record (bn-34a9).
    under: Option<String>,
    /// `--newest`: the most recently created records first.
    newest: bool,
    /// `--unassessed` (hypotheses only): those no current assessment weighs.
    unassessed: bool,
}

/// Current assessments on one hypothesis, by relation (bn-3jbt).
#[derive(Default, Clone, Copy)]
struct Evidence {
    supports: usize,
    contradicts: usize,
    non_diagnostic: usize,
    inconclusive: usize,
}

impl Evidence {
    fn total(self) -> usize {
        self.supports + self.contradicts + self.non_diagnostic + self.inconclusive
    }

    fn json(self) -> Value {
        json!({
            "total": self.total(),
            "supports": self.supports,
            "contradicts": self.contradicts,
            "non_diagnostic": self.non_diagnostic,
            "inconclusive": self.inconclusive,
        })
    }

    /// `assessed 3 (supports 2, contradicts 1)`, or `assessed 0`.
    fn text(self) -> String {
        let parts: Vec<String> = [
            ("supports", self.supports),
            ("contradicts", self.contradicts),
            ("non_diagnostic", self.non_diagnostic),
            ("inconclusive", self.inconclusive),
        ]
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(name, count)| format!("{name} {count}"))
        .collect();
        if parts.is_empty() {
            "assessed 0".to_owned()
        } else {
            format!("assessed {} ({})", self.total(), parts.join(", "))
        }
    }
}

/// The current assessments on each hypothesis, by relation. A superseded,
/// withdrawn or retracted assessment is not counted, as `next` and the brief
/// leave it out.
fn evidence_by_hypothesis(
    state: &investigation_core::state::State,
) -> std::collections::BTreeMap<String, Evidence> {
    let mut map = std::collections::BTreeMap::<String, Evidence>::new();
    for record in state.records_of_kind(Kind::Assessment) {
        let body = &record.body;
        if body["retracted"] == true
            || matches!(
                body["status"].as_str(),
                Some("retracted" | "withdrawn" | "superseded")
            )
            || body["lifecycle"].as_str() == Some("superseded")
        {
            continue;
        }
        let Some(subject) = body.pointer("/subject_ref/id").and_then(Value::as_str) else {
            continue;
        };
        let entry = map.entry(subject.to_owned()).or_default();
        match body["relation"].as_str() {
            Some("supports") => entry.supports += 1,
            Some("contradicts") => entry.contradicts += 1,
            Some("non_diagnostic") => entry.non_diagnostic += 1,
            _ => entry.inconclusive += 1,
        }
    }
    map
}

/// The `list` leaf of `noun`.
pub(crate) fn leaf(noun: &str) -> Option<Command> {
    let (_, _, plural) = LISTED.iter().find(|(name, _, _)| *name == noun)?;
    let mut command = Command::new("list");
    if noun == "hypothesis" {
        command = command
            .about("List the case's current hypotheses, one line each: ID, state, assessment counts, title")
            .arg(
                Arg::new("unassessed")
                    .long("unassessed")
                    .action(clap::ArgAction::SetTrue)
                    .help("Only hypotheses no current assessment weighs"),
            );
    } else {
        command = command.about(format!(
            "List the case's current {plural}, one line each: ID, state and title"
        ));
    }
    Some(
        command
            .arg(
                Arg::new("newest")
                    .long("newest")
                    .action(clap::ArgAction::SetTrue)
                    .help("Newest records first (default: oldest first)"),
            )
            .arg(
                Arg::new("limit")
                    .long("limit")
                    .value_name("N")
                    .help("Print at most this many records (1 to 500)")
                    .default_value("50")
                    .value_parser(clap::value_parser!(u16).range(1..=500)),
            )
            .arg(
                Arg::new("under")
                    .long("under")
                    .value_name("ID")
                    .help(crate::scope::LIST_UNDER_HELP),
            )
            .arg(
                Arg::new("offset")
                    .long("offset")
                    .value_name("N")
                    .help("Skip this many records first, to read the next page")
                    .default_value("0")
                    .value_parser(clap::value_parser!(u32)),
            ),
    )
}

/// The record kind of a parsed `NOUN list` command line, with its globals.
pub(crate) fn from_matches(matches: &mut ArgMatches) -> Option<(Kind, Global, Page)> {
    let (noun, sub) = matches.subcommand()?;
    let ("list", list) = sub.subcommand()? else {
        return None;
    };
    let (_, kind, _) = LISTED.iter().find(|(name, _, _)| *name == noun)?;
    let kind = *kind;
    let page = Page {
        under: list.get_one::<String>("under").cloned(),
        newest: list.get_flag("newest"),
        unassessed: list
            .try_get_one::<bool>("unassessed")
            .ok()
            .flatten()
            .copied()
            .unwrap_or(false),
        limit: usize::from(
            list.get_one::<u16>("limit")
                .copied()
                .unwrap_or(DEFAULT_LIMIT),
        ),
        offset: list
            .get_one::<u32>("offset")
            .map_or(0, |offset| usize::try_from(*offset).unwrap_or(usize::MAX)),
    };
    let global = Global::from_arg_matches_mut(matches).ok()?;
    Some((kind, global, page))
}

pub(crate) fn run(
    store: &mut Store,
    global: &Global,
    kind: Kind,
    page: Page,
) -> Result<Output, Failure> {
    let (noun, _, plural) = LISTED
        .iter()
        .find(|(_, listed, _)| *listed == kind)
        .expect("a listed kind");
    let case = select_case(store, global.case.as_deref())?;
    let replay = store.case(case)?;
    let policy = AudiencePolicy::default();
    let classifier = Classifier::new(&replay.state);
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    let scope = page
        .under
        .as_deref()
        .map(|selector| {
            Scope::resolve(
                store,
                &replay.state,
                case,
                selector,
                &[(*noun).to_owned(), "list".to_owned()],
            )
        })
        .transpose()?;
    let evidence = (kind == Kind::Hypothesis).then(|| evidence_by_hypothesis(&replay.state));
    // The later passages that revise an observation (ADR 0037).
    let revisers = (kind == Kind::Observation)
        .then(|| investigation_core::observation_revision::reviser_map(&replay.state, case));
    let mut total = 0usize;
    // Records of this kind outside the scope, and those among them tied to no
    // record at all (bn-34a9).
    let (mut outside, mut unlinked) = (0usize, 0usize);
    let mut ordered: Vec<&investigation_core::state::Record> =
        replay.state.records_of_kind(kind).collect();
    if page.newest {
        ordered.reverse();
    }
    for record in ordered {
        let weighed = evidence.as_ref().map(|map| {
            map.get(&record.header.id.to_string())
                .copied()
                .unwrap_or_default()
        });
        if page.unassessed && weighed.is_some_and(|weighed| weighed.total() > 0) {
            continue;
        }
        if let Some(scope) = &scope
            && !scope.thread.contains(&record.header.id)
        {
            outside += 1;
            unlinked += usize::from(!scope.links.is_linked(record.header.id));
            continue;
        }
        total += 1;
        // Only the page is rendered; every record is still counted.
        if total <= page.offset || total > page.offset.saturating_add(page.limit) {
            continue;
        }
        let id = record.header.id;
        let mut fields = serde_json::Map::new();
        let mut line = id.to_string();
        for key in STATE_FIELDS {
            if let Some(value) = record.body.get(*key).and_then(Value::as_str) {
                line.push_str(&format!("  {key} {value}"));
                fields.insert((*key).to_owned(), json!(value));
            }
        }
        // A reopened hypothesis says what it was reopened from (bn-2bwy).
        if kind == Kind::Hypothesis
            && let Some(from) = record
                .body
                .pointer("/reopened_from/lifecycle")
                .and_then(Value::as_str)
        {
            line.push_str(&format!("  reopened_from {from}"));
            fields.insert("reopened_from".to_owned(), json!(from));
        }
        // A revised observation says which later passage revises it, and a
        // reviser which earlier claims it revises (ADR 0037).
        if let Some(revisers) = &revisers {
            let revised_by: Vec<String> = revisers
                .get(&id)
                .into_iter()
                .flatten()
                .map(|reviser| reviser.reference.id.to_string())
                .collect();
            if !revised_by.is_empty() {
                line.push_str(&format!("  revised_by {}", revised_by.join(",")));
                fields.insert("revised_by".to_owned(), json!(revised_by));
            }
            let revises: Vec<String> = investigation_core::observation_revision::revises_of(record)
                .iter()
                .map(|revision| revision.observation_ref.id.to_string())
                .collect();
            if !revises.is_empty() {
                line.push_str(&format!("  revises {}", revises.join(",")));
                fields.insert("revises".to_owned(), json!(revises));
            }
        }
        // How the evidence stands on a hypothesis (bn-3jbt).
        if let Some(weighed) = weighed {
            line.push_str(&format!("  {}", weighed.text()));
        }
        // An assessment names what it weighs and with what.
        if kind == Kind::Assessment {
            if let Some(subject) = record
                .body
                .pointer("/subject_ref/id")
                .and_then(Value::as_str)
            {
                line.push_str(&format!("  on {subject}"));
                // Text names the hypothesis by its title (bn-wp1b).
                if let Some(weighed) = subject
                    .parse::<investigation_core::identity::Id>()
                    .ok()
                    .and_then(|id| replay.state.current(id))
                    .filter(|weighed| classifier.may_show(weighed, Field::Title, &policy))
                {
                    line.push_str(&format!(
                        " [authored_data]: {:?}",
                        crate::views::record_title_in(&replay.state, weighed)
                    ));
                }
                fields.insert("subject".to_owned(), json!(subject));
            }
            let evidence: Vec<&str> = record
                .body
                .get("evidence_refs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|reference| reference.get("id").and_then(Value::as_str))
                .collect();
            if !evidence.is_empty() {
                line.push_str(&format!("  evidence {}", evidence.join(",")));
                fields.insert("evidence".to_owned(), json!(evidence));
            }
        }
        let title = classifier
            .may_show(record, Field::Title, &policy)
            .then(|| crate::views::record_title_in(&replay.state, record));
        match &title {
            Some(title) => line.push_str(&format!("  title [authored_data]: {title:?}")),
            None => line.push_str("  (title withheld)"),
        }
        // What would settle an objection (bn-2r83), quoted as authored text.
        if kind == Kind::Objection
            && let Some(settle) = record.body.get("would_settle").and_then(Value::as_str)
            && classifier.may_show(record, Field::Summary, &policy)
        {
            line.push_str(&format!(
                "\n  {}",
                investigation_core::authored_text::quoted(
                    "would_settle",
                    investigation_core::authored_text::AUTHORED_DATA,
                    settle
                )
            ));
            fields.insert("would_settle".to_owned(), json!(settle));
        }
        lines.push(line);
        let mut row = json!({
            "id": id,
            "revision": record.header.revision,
            "fields": fields,
            "title": title,
        });
        if let Some(weighed) = weighed {
            row["assessments"] = weighed.json();
        }
        rows.push(row);
    }
    let omitted = total.saturating_sub(page.offset.saturating_add(rows.len()));
    let under = scope.as_ref().map(|scope| {
        crate::scope::under_text(&scope.root.to_string(), scope.root_title.as_deref())
    });
    let text = if total == 0 && under.is_none() {
        format!("{case}  no {plural} yet. {PROGRAM_NAME} {noun} add --help shows how to add one.")
    } else {
        // The count comes before any row, so a reader cut off early still
        // knows how much it did not see (bn-1u83).
        let mut header = if rows.is_empty() && total == 0 {
            format!("{plural} 0 of 0")
        } else if rows.is_empty() {
            format!("{plural} 0 of {total}")
        } else {
            format!(
                "{plural} {}-{} of {total}",
                page.offset + 1,
                page.offset + rows.len()
            )
        };
        if let Some(under) = under {
            header.push_str(&under);
            if outside > 0 {
                header.push_str(&format!("; {outside} more in the case"));
                if unlinked > 0 {
                    header.push_str(&format!(", {unlinked} of them linked to no record"));
                }
            }
        }
        if rows.is_empty() && total > 0 {
            header.push_str(&format!("; offset {} is past the last one", page.offset));
        }
        if omitted > 0 {
            header.push_str(&format!(
                "; next page: --offset {}",
                page.offset + rows.len()
            ));
        }
        lines.insert(0, header);
        lines.join("\n")
    };
    let mut value = json!({
        "case": case,
        "records": rows,
        "total": total,
        "offset": page.offset,
        "limit": page.limit,
        "omitted_results": omitted,
    });
    if let Some(scope) = &scope {
        value["under"] = scope.under_json();
        value["under"]["outside_scope"] = json!(outside);
        value["under"]["unlinked"] = json!(unlinked);
    }
    Ok(Output::success(&format!("{noun}_list"), value, text))
}
