//! The refusal of a decision that weighs an option of another question
//! (bn-1bpy): the core refusal says only "Option belongs to another
//! question."; this names both questions and the two ways out.

use std::str::FromStr;

use investigation_core::{
    identity::{Id, Kind},
    wire::{ErrorDetail, Failure},
};
use investigation_store::Store;
use serde_json::Value;

const REFUSAL: &str = "Option belongs to another question.";

/// Explain a `compared_alternatives` refusal of a decision: the option and
/// its question, the decision's question, and the repair. Other failures
/// pass unchanged.
pub(crate) fn explain_option_question(
    store: &mut Store,
    envelope: &Value,
    mut failure: Failure,
) -> Failure {
    let case = envelope["case_id"]
        .as_str()
        .and_then(|case| Id::from_str(case).ok());
    let Some(case) = case else {
        return failure;
    };
    let Ok(replay) = store.case(case) else {
        return failure;
    };
    let state = &replay.state;
    let describe = |id: Id| {
        let wording = state
            .current(id)
            .and_then(|record| record.body["wording"].as_str().map(str::to_owned))
            .unwrap_or_default();
        format!("{id} {wording:?}")
    };
    let explain = |detail: &mut ErrorDetail| {
        if detail.message != REFUSAL {
            return;
        }
        let Some(index) = detail
            .path
            .as_deref()
            .and_then(|path| path.strip_prefix("/operations/"))
            .and_then(|rest| rest.split('/').next())
            .and_then(|index| index.parse::<usize>().ok())
        else {
            return;
        };
        let payload = &envelope["operations"][index]["payload"];
        let Some(question) = payload["question_ref"]["id"]
            .as_str()
            .and_then(|id| Id::from_str(id).ok())
        else {
            return;
        };
        let strays: Vec<(Id, Id)> = payload["compared_alternatives"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|reference| Id::from_str(reference["id"].as_str()?).ok())
            .filter(|id| id.kind() == Kind::Option)
            .filter_map(|id| {
                let other =
                    Id::from_str(state.current(id)?.body["question_ref"]["id"].as_str()?).ok()?;
                (other != question).then_some((id, other))
            })
            .collect();
        let Some(&(first, other)) = strays.first() else {
            return;
        };
        let option_text = state
            .current(first)
            .and_then(|record| record.body["description"].as_str().map(str::to_owned))
            .unwrap_or_default();
        let several = if strays.len() > 1 {
            format!(
                " ({} of the weighed options are on other questions: {})",
                strays.len(),
                strays
                    .iter()
                    .map(|(option, _)| option.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            String::new()
        };
        detail.message = format!(
            "Option {first} ({option_text:?}) belongs to question {}, but this decision is on \
             question {}{several}. A decision weighs only options of its own question. Either \
             propose on the option's question (--question {other}), or record the option on \
             this decision's question: option add TEXT --question {question}, then retire the \
             misfiled one with option dispose {first} --lifecycle withdrawn --reason WHY.",
            describe(other),
            describe(question),
        );
    };
    explain(&mut failure.error);
    for detail in &mut failure.error.additional_errors {
        explain(detail);
    }
    failure
}
