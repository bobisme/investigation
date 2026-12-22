//! Files in the workspace's import roots whose bytes the case does not hold.
//!
//! A brief reads the committed record, so a file that arrived after the last
//! write is invisible in it. In the 038d6b1f trial, successors took that
//! silence, and handoff labels such as "not in the case store", as a reason
//! to set a late file aside (bn-2da7). The brief now names such files and
//! says that not retained is a storage fact, not a judgement of the file.
//!
//! The listing is bounded: regular, non-empty, non-hidden files directly in
//! each import root, at most [`MAX_FILE_BYTES`] each, compared by SHA-256
//! with every Artifact of the case. A file is read and hashed only when an
//! Artifact of the case has its size (bn-3dri): a file of another size
//! cannot be retained, so its bytes need no hash. When an Artifact with a
//! digest records no size, every candidate is hashed, as before. Nothing
//! inside the workspace is ever listed. Unreadable entries are skipped; the
//! listing never fails a brief.

use std::{collections::BTreeSet, fs};

use investigation_core::{PROGRAM_NAME, evidence::ArtifactBody, identity::Kind, state::State};
use investigation_store::{Workspace, journal::hash_bytes};
use serde_json::{Value, json};

/// Larger files are not read or listed.
const MAX_FILE_BYTES: u64 = 1 << 20;
/// Files named in the brief; the count covers the rest.
const MAX_LISTED: usize = 6;
/// Directory entries examined per import root.
const MAX_ENTRIES: usize = 512;

pub(crate) const NOTE: &str = "Not retained means only that the case holds no copy of these bytes; \
it is not a judgement of the file. Read a file that may bear on the question; retain evidence with \
source add FILE. Notes you wrote need no retention.";

/// The section for a brief of the case in `state`, or `None` when every
/// candidate file is retained or the workspace has no import root.
pub(crate) fn section(workspace: &Workspace, state: &State) -> Option<Value> {
    let artifacts: Vec<ArtifactBody> = state
        .records()
        .filter(|record| record.header.id.kind() == Kind::Artifact)
        .filter_map(|record| serde_json::from_value::<ArtifactBody>(record.body.clone()).ok())
        .filter(|body| body.digest.is_some())
        .collect();
    let retained: BTreeSet<String> = artifacts
        .iter()
        .filter_map(|body| body.digest.as_ref().map(ToString::to_string))
        .collect();
    // The sizes of the retained bytes, or `None` when one is unknown and so
    // every file must be hashed.
    let sizes: Option<BTreeSet<u64>> = artifacts.iter().map(|body| body.size_bytes).collect();
    let own = fs::canonicalize(workspace.root()).ok();
    let roots = &workspace.config().import_roots;
    let mut files = Vec::new();
    for root in roots {
        let root = if root.is_absolute() {
            root.clone()
        } else {
            workspace.root().join(root)
        };
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.take(MAX_ENTRIES).flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str().filter(|name| !name.starts_with('.')) else {
                continue;
            };
            let path = entry.path();
            // Nothing of the workspace itself, which an import root may hold
            // or be.
            let inside = |own: &std::path::PathBuf| {
                fs::canonicalize(&path).is_ok_and(|path| path.starts_with(own))
            };
            if own.as_ref().is_some_and(inside) {
                continue;
            }
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            let size = metadata.len();
            if !metadata.is_file() || size == 0 || size > MAX_FILE_BYTES {
                continue;
            }
            let may_be_retained = sizes.as_ref().is_none_or(|sizes| sizes.contains(&size));
            if may_be_retained {
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                if retained.contains(&hash_bytes(&bytes).to_string()) {
                    continue;
                }
            } else if fs::File::open(&path).is_err() {
                // Unreadable entries stay skipped, as when they were hashed.
                continue;
            }
            let shown = if roots.len() == 1 {
                name.to_owned()
            } else {
                path.display().to_string()
            };
            files.push((shown, size));
        }
    }
    if files.is_empty() {
        return None;
    }
    files.sort();
    let count = files.len();
    let listed: Vec<Value> = files
        .into_iter()
        .take(MAX_LISTED)
        .map(|(path, size)| json!({"path": path, "size_bytes": size}))
        .collect();
    Some(json!({
        "count": count,
        "files": listed,
        "omitted": count.saturating_sub(MAX_LISTED),
        "note": NOTE,
        "retain_argv": [PROGRAM_NAME, "source", "add", "FILE"],
    }))
}

/// The section with files named without their directory, to measure it by:
/// with several import roots the listing gives absolute paths, which differ
/// between machines (bn-297c).
pub(crate) fn without_directories(section: &Value) -> Value {
    let mut section = section.clone();
    for file in section["files"].as_array_mut().into_iter().flatten() {
        if let Some(name) = file["path"]
            .as_str()
            .and_then(|path| path.rsplit('/').next())
        {
            file["path"] = json!(name);
        }
    }
    section
}

/// The text lines of the section.
pub(crate) fn text(section: &Value) -> String {
    let names: Vec<String> = section["files"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|file| {
            format!(
                "{} ({} bytes)",
                file["path"].as_str().unwrap_or_default(),
                file["size_bytes"]
            )
        })
        .collect();
    let omitted = section["omitted"].as_u64().unwrap_or(0);
    let more = if omitted > 0 {
        format!(" and {omitted} more")
    } else {
        String::new()
    };
    let count = section["count"].as_u64().unwrap_or(0);
    let noun = if count == 1 { "file" } else { "files" };
    format!(
        "not retained  {count} {noun} in the import roots, not in this case: {}{more}\n  {NOTE}",
        names.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_names_the_files_counts_the_rest_and_carries_the_note() {
        let section = json!({
            "count": 8,
            "files": [{"path": "a.txt", "size_bytes": 3}, {"path": "b.log", "size_bytes": 10}],
            "omitted": 6,
        });
        let text = text(&section);
        assert!(
            text.starts_with(
                "not retained  8 files in the import roots, not in this case: a.txt (3 bytes), b.log (10 bytes) and 6 more"
            ),
            "{text}"
        );
        assert!(text.ends_with(NOTE));
    }
}
