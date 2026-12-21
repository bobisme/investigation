//! Render failures. A render failure never changes canonical state.

use std::{fmt, io};

use investigation_core::wire::{ErrorCode, Failure};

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
    /// A review export planned a file naming a record its audience policy
    /// withheld. Nothing is written; the planner must leave the record out.
    Withheld { path: String },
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
            Self::Withheld { .. } => Failure::new(ErrorCode::GateFailed, self.to_string()),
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
            Self::Withheld { path } => write!(
                formatter,
                "The review export was refused: {path} would name a record the audience policy \
                 withheld. Nothing was written."
            ),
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
