//! Error types carrying user-actionable remediation messages.

use std::path::PathBuf;
use thiserror::Error;

/// Result alias using [`LogforgeError`].
pub type Result<T> = std::result::Result<T, LogforgeError>;

/// Structured application error with context and remediation advice.
#[derive(Debug, Error)]
pub enum LogforgeError {
    #[error("storage error: {context}")]
    Storage { context: String, fix: String },

    #[error("io error on {path}: {reason}")]
    Io {
        path: PathBuf,
        reason: String,
        fix: String,
    },

    #[error("invalid query at byte {position}: {reason}")]
    QuerySyntax {
        position: usize,
        reason: String,
        fix: String,
    },

    #[error("parse error ({parser}): {reason}")]
    Parse { parser: String, reason: String },

    #[error("validation failed for {field}: {reason}")]
    Validation {
        field: String,
        reason: String,
        fix: String,
    },

    #[error("record not found: {kind} '{id}'")]
    NotFound { kind: &'static str, id: String },

    #[error("audit chain broken at row {row_id}: {reason}")]
    AuditBroken { row_id: i64, reason: String },

    #[error("network listener rejected: {reason}")]
    LoopbackOnly { reason: String, fix: String },

    #[error("serialization error: {context}")]
    Serialization { context: String },
}

impl LogforgeError {
    /// Human-readable guidance explaining how to resolve this error.
    pub fn fix_hint(&self) -> &str {
        match self {
            Self::Storage { fix, .. }
            | Self::Io { fix, .. }
            | Self::QuerySyntax { fix, .. }
            | Self::Validation { fix, .. }
            | Self::LoopbackOnly { fix, .. } => fix,
            Self::Parse { .. } => {
                "Inspect malformed_events or test the line with `logforge schema parser test`."
            }
            Self::NotFound { .. } => {
                "Run the corresponding `list` command to verify available identifiers."
            }
            Self::AuditBroken { .. } => {
                "Restore from a verified backup and investigate unauthorized database edits."
            }
            Self::Serialization { .. } => {
                "Verify that the input file is valid UTF-8 JSON, CSV, or TOML."
            }
        }
    }

    /// Exit code suitable for scriptable CLI usage.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Validation { .. } | Self::QuerySyntax { .. } | Self::LoopbackOnly { .. } => 2,
            Self::NotFound { .. } => 3,
            Self::AuditBroken { .. } => 4,
            Self::Storage { .. } | Self::Io { .. } => 5,
            Self::Parse { .. } | Self::Serialization { .. } => 6,
        }
    }

    pub fn io(path: impl Into<PathBuf>, err: &std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            reason: err.to_string(),
            fix: "Check file path permissions and available disk space.".to_string(),
        }
    }

    pub fn storage(context: impl Into<String>, fix: impl Into<String>) -> Self {
        Self::Storage {
            context: context.into(),
            fix: fix.into(),
        }
    }

    pub fn validation(
        field: impl Into<String>,
        reason: impl Into<String>,
        fix: impl Into<String>,
    ) -> Self {
        Self::Validation {
            field: field.into(),
            reason: reason.into(),
            fix: fix.into(),
        }
    }
}
