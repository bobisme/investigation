//! The honest routes to a review of an answer that only its author has
//! acted on (bn-13gs), or that someone else reviewed without supporting it
//! (bn-3t9d), as `next`, a refused `case close` and a refused
//! `export --require-final` print them.
//!
//! An agent alone stopped at an unreviewed answer because nothing said a
//! self-review is allowed. The finishing step's `review_routes`
//! (`investigation_core::finishing`) names both routes: a handoff to another
//! reviewer, or a self-review recorded as such, with what the report then
//! says. Neither weakens a gate; the self-review keeps its low-independence
//! warning and the report discloses it.

use investigation_core::{
    finishing::{FinishingCommand, FinishingSteps, ReviewRoutes},
    inherited_trust::SessionSource,
    state::State,
};
use serde_json::{Value, json};

use crate::{Global, display_argv};

/// `finishing`'s self-review routes as this command's declared session
/// (`--session` or `INVESTIGATION_SESSION`) would record them (bn-1xjf): a
/// session that recorded no revision of the answer declares
/// `fresh_context_unblinded`, not `same_session_self_review`. `ledger` holds
/// the sessions the case's events declared.
pub(crate) fn for_declared_session(
    finishing: &mut FinishingSteps,
    state: &State,
    ledger: &dyn SessionSource,
    global: &Global,
) {
    let declared = crate::inherited_trust::select_session(global)
        .ok()
        .flatten();
    finishing.for_session(state, declared.as_ref(), ledger);
}

/// The key of a refusal's `error.expected` that holds the routes; the text
/// renderer prints the message, which lists them, and not the JSON again.
pub(crate) const ROUTES_KEY: &str = "review_routes";

/// `routes` as JSON, each command with its whole `argv` from `full`.
pub(crate) fn routes_json(
    routes: &ReviewRoutes,
    full: &dyn Fn(&FinishingCommand) -> Vec<String>,
) -> Value {
    let mut value = json!(routes);
    for (key, route) in [
        ("independent", Some(&routes.independent)),
        ("self_review", routes.self_review.as_ref()),
    ] {
        let Some(route) = route else {
            continue;
        };
        for (index, command) in route.commands.iter().enumerate() {
            value[key]["commands"][index]["argv"] = json!(full(command));
        }
    }
    value
}

/// The routes as text lines, each starting with `indent`; `routes` is
/// [`routes_json`]'s value.
pub(crate) fn routes_text(routes: &Value, indent: &str) -> String {
    routes_text_with(routes, indent, false)
}

/// [`routes_text`], and with `compact` the handoff's commands for the other
/// answers print once, naming the rest (bn-17mp): the same command, with
/// each ID in turn.
pub(crate) fn routes_text_compact(routes: &Value, indent: &str) -> String {
    routes_text_with(routes, indent, true)
}

fn routes_text_with(routes: &Value, indent: &str, compact: bool) -> String {
    let mut text = format!(
        "{indent}Review routes: {}\n",
        routes["summary"].as_str().unwrap_or_default()
    );
    for (key, label) in [
        ("independent", "Another reviewer"),
        ("self_review", "Self-review"),
    ] {
        let route = &routes[key];
        if !route.is_object() {
            if let Some(withheld) = routes["self_review_withheld"].as_str() {
                text.push_str(&format!("{indent}  {label}: {withheld}\n"));
            }
            continue;
        }
        text.push_str(&format!("{indent}  {label}:\n"));
        let save = route["save_output_to"].as_str();
        let mut also: Vec<String> = Vec::new();
        for (index, command) in route["commands"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let argv: Vec<String> = command["argv"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            if compact && key == "independent" && index >= 2 {
                let subject = argv
                    .iter()
                    .position(|word| word == "submit")
                    .and_then(|at| argv.get(at + 1));
                if index > 2 {
                    also.extend(subject.cloned());
                    continue;
                }
                // The first of the others prints in full; the rest follow.
                also.extend(subject.cloned());
            }
            let redirect = match save {
                Some(file) if index == 0 => format!(" > {file}"),
                _ => String::new(),
            };
            text.push_str(&format!(
                "{indent}    Run: {}{redirect}\n",
                display_argv(&argv)
            ));
            // After reviews by someone else, the handoff names them for the
            // next reviewer (bn-vne1): in text as in JSON.
            if key == "independent"
                && index == 0
                && routes["earlier_reviews"]
                    .as_array()
                    .is_some_and(|reviews| !reviews.is_empty())
                && let Some(purpose) = command["purpose"].as_str()
            {
                text.push_str(&format!("{indent}      {purpose}\n"));
            }
            // The other answers the same handoff reviews (bn-1s0p): each
            // says why it needs its own review.
            if key == "independent"
                && index >= 2
                && let Some(purpose) = command["purpose"].as_str()
            {
                text.push_str(&format!("{indent}      {purpose}\n"));
            }
        }
        if also.len() > 1 {
            text.push_str(&format!(
                "{indent}      Likewise for {}: the same command with each ID.\n",
                also[1..].join(", ")
            ));
        }
        text.push_str(&format!(
            "{indent}    {} The report then says: \"{}\"\n",
            route["recorded_as"].as_str().unwrap_or_default(),
            route["report_says"].as_str().unwrap_or_default()
        ));
    }
    text.push_str(&format!(
        "{indent}  {} the place of the step's review submit command; then validate or accept on the review it creates.\n",
        if routes["self_review"].is_object() {
            "Either route takes"
        } else {
            "The route takes"
        }
    ));
    text
}

/// The receipt note of a review of a live answer (bn-1s0p): the case's other live answers that still await a review by
/// someone other than their author, and the command that reviews each in the
/// same pass. In close6, reviewers reviewed the conclusion and nobody
/// reviewed the proposed Decision, whose choice a review of the conclusion
/// does not check. Nothing on a closed case (its own note names the reopen),
/// an answer the reviewer recorded, or one the reviewer already reviewed as
/// it stands.
pub(crate) fn also_review_note(
    state: &State,
    case: investigation_core::identity::Id,
    created: &[investigation_core::wire::RecordChange],
    case_argv: &[String],
) -> Option<String> {
    use investigation_core::identity::Kind;
    if state
        .current(case)
        .is_some_and(|record| record.body["lifecycle"] == "closed")
    {
        return None;
    }
    let review = created
        .iter()
        .filter(|change| change.id.kind() == Kind::Review)
        .find_map(|change| state.current(change.id))?;
    let subject: investigation_core::identity::Id =
        review.body["subject_ref"]["id"].as_str()?.parse().ok()?;
    if !matches!(subject.kind(), Kind::Conclusion | Kind::Decision) {
        return None;
    }
    let reviewer = &review.header.recorded_by;
    let finishing = investigation_core::finishing::case_finishing_steps(state, case).ok()?;
    let others: Vec<_> = finishing
        .awaiting_review()
        .into_iter()
        .filter(|answer| answer.id != subject)
        .filter(|answer| {
            let Some(current) = state.current(answer.id) else {
                return false;
            };
            let author = state
                .revision(investigation_core::command::RevisionRef {
                    id: answer.id,
                    revision: 1,
                })
                .map(|first| &first.header.recorded_by);
            let reviewed = state.records().any(|record| {
                record.header.id.kind() == Kind::Review
                    && record.header.recorded_by.same_identity(reviewer)
                    && record.body["subject_ref"]["id"] == answer.id.to_string()
                    && record.body["subject_ref"]["revision"] == current.header.revision.0
            });
            !author.is_some_and(|author| author.same_identity(reviewer)) && !reviewed
        })
        .collect();
    if others.is_empty() {
        return None;
    }
    let commands: Vec<String> = others
        .iter()
        .map(|answer| {
            let mut argv = case_argv.to_vec();
            argv.extend(
                [
                    "--actor",
                    &reviewer.to_string(),
                    "review",
                    "submit",
                    &answer.id.to_string(),
                    "--verdict",
                    "VERDICT",
                    "--method",
                    "TEXT",
                    "--isolation",
                    "ISOLATION",
                ]
                .map(str::to_owned),
            );
            display_argv(&argv)
        })
        .collect();
    let ids: Vec<String> = others.iter().map(|answer| answer.id.to_string()).collect();
    let decision = others
        .iter()
        .any(|answer| answer.id.kind() == Kind::Decision);
    let why = if decision {
        format!(
            " A Decision adds a choice (its option, criteria and comparisons) that this review of {subject} does not check, and it is accepted only on a review of its own."
        )
    } else {
        " Each answer is validated or accepted only on a review of its own.".to_owned()
    };
    Some(format!(
        "{} also {} a review by someone other than its author.{why} Review {} in this pass: {}",
        ids.join(", "),
        if ids.len() == 1 { "awaits" } else { "await" },
        if ids.len() == 1 { "it" } else { "each" },
        commands.join("; ")
    ))
}
