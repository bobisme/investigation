//! Render failures. A render failure never changes canonical state.

use std::{fmt, io};

use investigation_core::{
    PROGRAM_NAME,
    identity::Id,
    wire::{ErrorCode, Failure},
};
use serde_json::json;

use crate::Audience;

#[derive(Debug)]
pub enum RenderError {
    /// A planner produced a path outside the allowed shape.
    InvalidPath { path: String, reason: &'static str },
    /// A planner produced the same path twice, or two paths that differ only by case.
    DuplicatePath(String),
    /// A planned note could not carry its generation marker.
    Marker { path: String, reason: &'static str },
    /// The canonical snapshot could not be read or verified.
    Snapshot(Failure),
    /// A filesystem operation failed. `path` is relative to the workspace.
    Io { path: String, error: io::Error },
    /// An export would name a record its audience policy withheld, in a
    /// guarded file or in the path of a human file it lists (bn-1baz).
    /// Nothing is written. For the publisher only.
    Withheld {
        /// The planned file, or the listed human file's own path.
        path: String,
        /// The person-owned file a planned copy was captured from.
        copy_of: Option<String>,
        /// The withheld record it names.
        record: Id,
        /// The shown record to raise so the text is left out, when known.
        held_by: Option<Id>,
        audience: Audience,
        /// Whether remapping IDs would leave the file out.
        remap_leaves_out: bool,
    },
}

impl RenderError {
    pub(crate) fn io(path: impl Into<String>, error: impl Into<io::Error>) -> Self {
        Self::Io {
            path: path.into(),
            error: error.into(),
        }
    }

    /// Machine-readable failure for frontends. Canonical state is unaffected.
    pub fn to_failure(&self) -> Failure {
        match self {
            Self::Snapshot(failure) => failure.clone(),
            Self::InvalidPath { .. } | Self::DuplicatePath(_) | Self::Marker { .. } => {
                Failure::new(ErrorCode::IntegrityFailure, self.to_string())
            }
            Self::Io { .. } => Failure::new(ErrorCode::IoFailure, self.to_string()),
            Self::Withheld {
                path,
                copy_of,
                record,
                held_by,
                ..
            } => {
                let mut failure = Failure::new(ErrorCode::GateFailed, self.to_string());
                failure.error.actual = Some(json!({
                    "file": path,
                    "copy_of": copy_of,
                    "names_withheld": record,
                    "held_by": held_by,
                }));
                if held_by.is_some() {
                    failure = failure.with_argv(
                        [
                            PROGRAM_NAME,
                            "schema",
                            "classification.raise",
                            "--format",
                            "json",
                        ]
                        .map(str::to_owned)
                        .to_vec(),
                    );
                }
                failure
            }
        }
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath { path, reason } => {
                write!(
                    formatter,
                    "Renderer planned an invalid path {path:?}: {reason}."
                )
            }
            Self::DuplicatePath(path) => {
                write!(formatter, "Renderer planned the path {path:?} twice.")
            }
            Self::Marker { path, reason } => write!(
                formatter,
                "Renderer planned the note {path:?} without a valid generation marker: {reason}."
            ),
            Self::Snapshot(failure) => write!(formatter, "{failure}"),
            Self::Io { path, error } => write!(formatter, "{path}: {error}"),
            Self::Withheld {
                path,
                copy_of,
                record,
                held_by,
                audience,
                remap_leaves_out,
            } => {
                write!(formatter, "The export was refused: {path}")?;
                if let Some(original) = copy_of {
                    write!(formatter, ", the captured copy of {original},")?;
                }
                write!(
                    formatter,
                    " names {record}, which is withheld from the {} audience, so it would tell \
                     that audience the record exists. Nothing was written. ",
                    audience.as_str()
                )?;
                if let Some(held_by) = held_by {
                    let level = match audience {
                        Audience::Public => "internal",
                        Audience::Internal | Audience::Restricted => "restricted",
                    };
                    write!(
                        formatter,
                        "The text comes from {held_by}: raise {held_by} to {level} with the \
                         operation classification.raise, and export again without it. Or export"
                    )?;
                } else {
                    formatter.write_str("Export")?;
                }
                if *remap_leaves_out {
                    formatter.write_str(
                        " with --remap-ids, which copies no file that holds a record ID, or",
                    )?;
                }
                write!(formatter, " for an audience that may see {record}.")
            }
        }
    }
}

impl std::error::Error for RenderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { error, .. } => Some(error),
            _ => None,
        }
    }
}
