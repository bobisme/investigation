//! The Handoff line of a committed write receipt (bn-3qnh, bn-4nd3).
//!
//! `brief --since SNAPSHOT` lists what changed after a snapshot. Every
//! committed write receipt, batch or single record, names that command with
//! SNAPSHOT the case's snapshot just before the write, in text (one line) and
//! as the additive `handoff` object of the JSON receipt (ADR 0007). A session
//! hands off with the number its first write printed. A dry run and a replay
//! write nothing and carry none.

use investigation_core::identity::Id;
use investigation_store::{Store, workspace::Workspace};
use serde_json::{Value, json};

use crate::Output;

/// A close may be the last command an agent runs. Put the reader handoff
/// here, including on concise batches. Leave partial writes, previews,
/// replays and any more urgent finishing step alone.
pub(crate) fn after_close(store: &mut Store, case: Id, output: &mut Output) {
    if store.is_dry_run()
        || output.exit != 0
        || output.value["result"] != "committed"
        || !output.value["next_finishing_step"].is_null()
    {
        return;
    }
    let Some(at) = output.text.rfind("\nNext: ") else {
        return;
    };
    let mut argv = crate::selection::workspace_argv(store.workspace());
    argv.extend(["--case".into(), case.to_string()]);
    let Ok(replay) = store.case(case) else {
        return;
    };
    // A closed record can still need to be reopened. Match the priority
    // used by next, including after a concurrent change to the case.
    use investigation_core::finishing::{FinishingStatus, case_finishing_steps};
    if !case_finishing_steps(&replay.state, case)
        .is_ok_and(|steps| steps.status == FinishingStatus::Final)
    {
        return;
    }
    let Some(step) = crate::next::report_step(&replay.state, case, &argv) else {
        return;
    };
    output.text.truncate(at);
    if step["reports"].as_array().is_some_and(|r| !r.is_empty()) {
        output.text.push_str(&format!(
            "\nNext: review the existing report before revising it. Run: {} next",
            crate::display_argv(&argv)
        ));
    } else {
        let command = crate::display_argv(&argv);
        output.text.push_str(&format!(
            "\nNext: for a reader, save `{command} report draft --starter` to a new file. \
             Fill the slots, review the evidence and remove the material blocks. \
             Check and record with `{command} report submit FILE`."
        ));
    }
}

/// A final write invalidates the guide's previous snapshot. Keep the
/// reminder out of the journal, receipt replay, and ordinary workspaces.
/// The opt-in marker supplies neither text nor a path to follow.
pub(crate) fn reading_guide(store: &mut Store, case: Id, output: &mut Output) {
    if store.is_dry_run()
        || !matches!(
            output.value["result"].as_str(),
            Some("committed" | "report_submitted")
        )
        || !store
            .workspace()
            .root()
            .join("local/reading-guide.enabled")
            .is_file()
        || !store
            .case(case)
            .is_ok_and(|r| crate::web::progress_visible(&r.state))
    {
        return;
    }
    let message = format!(
        "At handoff, update the web reading guide for {case} after your last write (reading-guide skill)."
    );
    let at = output
        .text
        .rfind("\nNext: ")
        .or_else(|| output.text.rfind("\nnext: "))
        .unwrap_or(output.text.len());
    output.text.insert_str(at, &format!("\n{message}"));
    output.value["reading_guide"] = json!({"case_id": case, "message": message});
}

const SAYS: &str = "brief --since this snapshot lists every record added after it. Use the value your session's first write printed.";

/// Add the batch's long Handoff line and `handoff` object, before `Next:`.
pub(crate) fn add_long(output: &mut Output, workspace: &Workspace, case: Id, before: u64) {
    add(output, workspace, case, before, |command| {
        format!(
            "\nHandoff: `{command}` lists every record added after snapshot {before}, by ID. Use the number your session's first write printed, and save it with > FILE."
        )
    });
}

/// Add the one-line Handoff to the receipt of a single committed write.
/// Nothing is added to a dry run, a replay, a receipt lookup or a receipt that
/// already has one.
pub(crate) fn add_to_receipt(
    store: &mut Store,
    case_selector: Option<&str>,
    output: &mut Output,
    concise: bool,
) -> Result<(), investigation_core::wire::Failure> {
    if store.is_dry_run()
        || output.value["result"] != "committed"
        || !output.value["handoff"].is_null()
    {
        return Ok(());
    }
    let Some(transaction) = output.value["transaction_id"].as_str().map(str::to_owned) else {
        return Ok(());
    };
    // The case this write changed, found without verifying any other case: a
    // selected case, the only case, a created ID that is a case, or the one
    // case the index says holds the first record written.
    let candidates = match case_selector {
        Some(selector) => vec![crate::selection::select_case(store, Some(selector))?],
        None => {
            let all = store.case_ids()?;
            let written = output.value["created"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(output.value["updated"].as_array().into_iter().flatten())
                .find_map(|change| change["id"].as_str().map(str::to_owned));
            match (all.as_slice(), written) {
                ([only], _) => vec![*only],
                (_, Some(id)) if all.iter().any(|case| case.to_string() == id) => all
                    .iter()
                    .copied()
                    .filter(|case| case.to_string() == id)
                    .collect(),
                (_, Some(id)) => match store.locate_records(&id)?.into_keys().collect::<Vec<_>>() {
                    holders if holders.len() == 1 => holders,
                    _ => return Ok(()),
                },
                _ => return Ok(()),
            }
        }
    };
    for case in candidates {
        let replay = store.case(case)?;
        let first = replay
            .events
            .iter()
            .find(|event| event.event.transaction_id.to_string() == transaction);
        if let Some(first) = first {
            let before = first.event.sequence.saturating_sub(1);
            add(output, store.workspace(), case, before, |command| {
                if concise {
                    format!("\nHandoff: `{command}` (use your first write snapshot)")
                } else {
                    format!(
                        "\nHandoff: `{command}` lists what this session added after this write; save it with > FILE. Use the number your session's first write printed."
                    )
                }
            });
            return Ok(());
        }
    }
    Ok(())
}

fn add(
    output: &mut Output,
    workspace: &Workspace,
    case: Id,
    before: u64,
    line: impl FnOnce(&str) -> String,
) {
    let mut argv = crate::selection::workspace_argv(workspace);
    argv.extend(["--case".into(), case.to_string()]);
    argv.extend(["brief".into(), "--since".into(), before.to_string()]);
    let command = crate::display_argv(&argv);
    let at = output.text.rfind("\nNext: ").unwrap_or(output.text.len());
    output.text.insert_str(at, &line(&command));
    output.value["handoff"] = json!({
        "since": before,
        "argv": argv,
        "says": SAYS,
    });
    let _: &Value = &output.value;
}
