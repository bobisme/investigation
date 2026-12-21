//! `workspace repair layout`: recover the empty paths a Git checkout omits.

use std::{env, io};

use investigation_core::{
    PROGRAM_NAME,
    wire::{ErrorCode, Failure},
};
use investigation_store::workspace::{WorkspaceError, layout_repair};
use serde_json::json;

use crate::{Global, Output, display_argv, selection::workspace_failure};

pub(crate) const AFTER_HELP: &str = "\
Git can omit empty directories and ignored lock files. Preview lists the
missing paths without writing. --apply creates them without replacing files.
The workspace's config, marker and case journals must already be present.
If the workspace lock is missing, first stop any processes using the workspace.
Use workspace check after repair to verify the journal and retained blobs.

Examples:
  investigation --workspace ./casework workspace repair layout
  investigation --workspace ./casework workspace repair layout --apply
Next: investigation --workspace ./casework workspace check";

const STOP_PROCESSES: &str = "The workspace coordination lock is missing. Stop all processes using this workspace before applying the repair.";

#[derive(clap::Args)]
pub(crate) struct Args {
    /// Create missing directories and lock files. Without this flag, only preview.
    #[arg(long)]
    apply: bool,
}

pub(crate) fn run(global: &Global, args: Args) -> Result<Output, Failure> {
    let root = match &global.workspace {
        Some(root) => root.clone(),
        None => {
            let cwd = env::current_dir().map_err(|error| {
                Failure::new(
                    ErrorCode::IoFailure,
                    format!("Read working directory: {error}"),
                )
            })?;
            layout_repair::locate(&cwd).map_err(workspace_failure)?
        }
    };
    let result = layout_repair::repair(&root, args.apply).map_err(|error| match &error {
        WorkspaceError::Io { source, .. } if source.kind() == io::ErrorKind::WouldBlock => {
            Failure::new(ErrorCode::WorkspaceBusy, error.to_string())
        }
        _ => workspace_failure(error),
    })?;
    let empty = result.directories.is_empty() && result.locks.is_empty();
    let action = if result.applied {
        "created"
    } else {
        "would create"
    };
    let mut text = if empty {
        "Workspace layout needs no repair.".to_owned()
    } else {
        format!(
            "Workspace layout {action} {} directories and {} lock files:",
            result.directories.len(),
            result.locks.len()
        )
    };
    for path in result.directories.iter().chain(&result.locks) {
        text.push_str(&format!("\n  {}", path.display()));
    }
    let warnings = if !result.applied && result.coordination_missing {
        text.push_str(&format!("\nWarning: {STOP_PROCESSES}"));
        &[STOP_PROCESSES][..]
    } else {
        &[]
    };
    let workspace = result.workspace.display().to_string();
    let mut next = vec![
        PROGRAM_NAME.to_owned(),
        "--workspace".to_owned(),
        workspace.clone(),
    ];
    let kind = if result.applied || empty {
        next.extend(["workspace".into(), "check".into()]);
        "local_read"
    } else {
        next.extend([
            "workspace".into(),
            "repair".into(),
            "layout".into(),
            "--apply".into(),
        ]);
        "local_write"
    };
    text.push_str(&format!("\nNext: {}", display_argv(&next)));
    Ok(Output::success(
        if result.applied {
            "layout_repaired"
        } else {
            "layout_repair_planned"
        },
        json!({
            "workspace": workspace,
            "workspace_id": result.workspace_id,
            "applied": result.applied,
            "directories": result.directories,
            "locks": result.locks,
            "warnings": warnings,
            "next": [{ "kind": kind, "argv": next }],
        }),
        text,
    ))
}
