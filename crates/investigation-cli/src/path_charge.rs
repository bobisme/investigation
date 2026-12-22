//! What a workspace path costs in a byte budget (bn-297c).
//!
//! Every command a bounded output prints names the workspace by its absolute
//! path, so that it runs from any directory. Counted as printed, those bytes
//! made a default read show less of a case kept under a longer path. So when
//! the reader gives no `--max-bytes`, the output is selected with
//! [`STAND_IN`] in place of the path, and the real path is put in afterwards:
//! everything the selection measures is then the same on every machine. The
//! printed output is longer than the default budget by what the real path
//! adds. An explicit `--max-bytes` is a ceiling on the printed bytes, so
//! there the real path is used throughout.

use investigation_store::Workspace;
use serde_json::{Value, json};

use crate::{brief::BriefError, selection::workspace_argv};

/// Charged for each workspace path of a default read: as long as a short real
/// one, `/tmp/.tmpXXXXXX/casework`, so such a read stays within its budget.
const STAND_IN: &str = "/workspace-path-stand-in";
const _: () = assert!(STAND_IN.len() == 24, "the help and docs state this length");
const FLAG: &str = "--workspace";
/// Digits the real size in a complete-read command can have beyond those of
/// the size selected with the stand-in.
const SIZE_DIGITS: usize = 20;

pub(crate) struct PathCharge {
    workspace: Vec<String>,
    /// The real path, when the stand-in is charged for it.
    real: Option<String>,
}

impl PathCharge {
    pub(crate) fn new(workspace: &Workspace, max_bytes: Option<usize>) -> Self {
        let mut workspace = workspace_argv(workspace);
        let path = workspace.last_mut().expect("the argv ends with the path");
        let real = max_bytes
            .is_none()
            .then(|| std::mem::replace(path, STAND_IN.to_owned()));
        Self { workspace, real }
    }

    /// The program and workspace arguments to select the output with.
    pub(crate) fn workspace_argv(&self) -> Vec<String> {
        self.workspace.clone()
    }

    /// Whether the budget is the default one, which leaves local paths out.
    pub(crate) fn is_default(&self) -> bool {
        self.real.is_some()
    }

    /// `bytes` measured with `paths` stand-ins, as printed.
    fn printed(&self, bytes: usize, paths: usize) -> usize {
        let Some(real) = &self.real else {
            return bytes;
        };
        // Two quotes more than the path, as JSON escapes it.
        let real = json!(real).to_string().len() - 2;
        (bytes + paths * real).saturating_sub(paths * STAND_IN.len())
    }

    /// The least `--max-bytes`, without the final newline, that `error` needs.
    pub(crate) fn minimum(&self, error: &BriefError) -> usize {
        let digits = if self.is_default() { SIZE_DIGITS } else { 0 };
        self.printed(error.minimum_bytes, error.minimum_paths) + digits
    }

    pub(crate) fn restore_argv(&self, argv: &mut [String]) {
        if let Some(real) = &self.real {
            for at in 1..argv.len() {
                if argv[at - 1] == FLAG && argv[at] == STAND_IN {
                    argv[at].clone_from(real);
                }
            }
        }
    }

    /// Put the real path in every command of `view`, and raise the budget of
    /// its complete read, whose output holds `complete_paths` paths, to match.
    pub(crate) fn restore(&self, view: &mut Value, complete_paths: usize) {
        let Some(real) = &self.real else { return };
        each_stand_in(view, &mut |path| *path = json!(real));
        let Some(argv) = view
            .get_mut("complete_read_argv")
            .and_then(Value::as_array_mut)
        else {
            return;
        };
        if let Some(at) = argv.iter().position(|part| part == "--max-bytes")
            && let Some(size) = argv.get_mut(at + 1)
            && let Some(bytes) = size.as_str().and_then(|text| text.parse().ok())
        {
            *size = json!(self.printed(bytes, complete_paths).to_string());
        }
    }
}

/// How many stand-ins `value` holds; none when the real path is charged.
pub(crate) fn count(value: &Value) -> usize {
    match value {
        Value::Object(object) => object.values().map(count).sum(),
        Value::Array(items) => {
            let here = items.windows(2).filter(|pair| is_stand_in(pair)).count();
            here + items.iter().map(count).sum::<usize>()
        }
        _ => 0,
    }
}

/// Only a `--workspace` value: recorded text is never taken for the path.
fn is_stand_in(pair: &[Value]) -> bool {
    pair[0] == FLAG && pair[1] == STAND_IN
}

fn each_stand_in(value: &mut Value, change: &mut impl FnMut(&mut Value)) {
    match value {
        Value::Object(object) => {
            for value in object.values_mut() {
                each_stand_in(value, change);
            }
        }
        Value::Array(items) => {
            for at in 1..items.len() {
                if is_stand_in(&items[at - 1..=at]) {
                    change(&mut items[at]);
                }
            }
            for item in items {
                each_stand_in(item, change);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn charge(real: &str) -> PathCharge {
        PathCharge {
            workspace: vec!["investigation".into(), FLAG.into(), STAND_IN.into()],
            real: Some(real.into()),
        }
    }

    #[test]
    fn restore_changes_only_commands_and_sizes_the_complete_read_as_printed() {
        // The quote is escaped in JSON, so it costs two bytes.
        let real = format!("/home/a\"b/{}", "w".repeat(200));
        let charge = charge(&real);
        let view = json!({
            "title": STAND_IN,
            "notes": ["about", STAND_IN],
            "items": [{"argv": charge.workspace_argv()}],
            "complete_read_argv": ["investigation", FLAG, STAND_IN, "brief", "--max-bytes", "900"],
        });
        let mut restored = view.clone();
        assert_eq!(count(&view), 2);
        charge.restore(&mut restored, 2);
        assert_eq!(count(&restored), 0);
        assert_eq!(restored["title"], STAND_IN);
        assert_eq!(restored["notes"][1], STAND_IN);
        assert_eq!(restored["items"][0]["argv"][2], real.as_str());
        assert_eq!(restored["complete_read_argv"][2], real.as_str());
        let added = restored.to_string().len() - view.to_string().len();
        // The restored size, 1280, has one digit more than 900.
        assert_eq!(
            restored["complete_read_argv"][5],
            (900 + added - 1).to_string()
        );
    }

    #[test]
    fn a_shorter_path_lowers_the_size() {
        assert_eq!(charge("/w").printed(900, 3), 900 - 3 * (STAND_IN.len() - 2));
    }
}
