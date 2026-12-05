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
