use serde::Serialize;

pub type CoreResult<T> = Result<T, CoreError>;

/// Errors raised by the core. Every variant has a stable `code` that the UI can match on.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("{entity} not found")]
    NotFound { entity: &'static str },

    #[error("the record changed: expected revision {expected}, stored revision is {actual}")]
    StaleRevision { expected: i64, actual: i64 },

    #[error("invalid {field}: {reason}")]
    Validation { field: &'static str, reason: String },

    #[error("database error")]
    Storage(#[from] rusqlite::Error),

    #[error("migration to schema version {version} failed and was rolled back")]
    Migration {
        version: i64,
        source: rusqlite::Error,
    },

    #[error("the workspace database is not available right now")]
    Unavailable,
}

impl CoreError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound { .. } => "not_found",
            Self::StaleRevision { .. } => "stale_revision",
            Self::Validation { .. } => "validation",
            Self::Storage(_) => "storage",
            Self::Migration { .. } => "migration",
            Self::Unavailable => "unavailable",
        }
    }

    /// Only a busy or locked database is worth retrying as-is.
    pub fn retryable(&self) -> bool {
        match self {
            Self::Unavailable => true,
            Self::Storage(rusqlite::Error::SqliteFailure(e, _)) => {
                matches!(
                    e.code,
                    rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                )
            }
            _ => false,
        }
    }

    /// Message that is safe to show in the UI: no SQL text, no note bodies, no paths.
    pub fn safe_message(&self) -> String {
        match self {
            Self::Storage(_) => "The workspace database returned an error.".into(),
            Self::Migration { version, .. } => {
                format!("Upgrading the workspace to schema {version} failed. Nothing was changed.")
            }
            other => other.to_string(),
        }
    }

    pub fn to_wire(&self) -> WireError {
        WireError {
            code: self.code(),
            message: self.safe_message(),
            retryable: self.retryable(),
        }
    }
}

/// Error shape that crosses the IPC boundary.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WireError {
    pub code: &'static str,
    pub message: String,
    pub retryable: bool,
}
