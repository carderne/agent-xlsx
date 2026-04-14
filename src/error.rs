//! Structured errors. Each variant maps to a stable `kind` string so agents
//! can branch on it. `main` prints a one-line JSON `{"error", "kind"}` to
//! stderr on failure.
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("failed to read xlsx: {0}")]
    Xlsx(String),

    #[error("bad range: {0}")]
    ParseRange(String),

    #[error("bad address: {0}")]
    BadAddress(String),

    #[error("invalid json: {0}")]
    ParseJson(#[from] serde_json::Error),

    #[error("sheet '{0}' not found")]
    SheetNotFound(String),

    #[error("shape mismatch: {0}")]
    ShapeMismatch(String),

    #[error("{0}")]
    Other(String),
}

impl AppError {
    /// Short machine-readable tag for the error, returned in JSON output.
    pub fn kind(&self) -> &'static str {
        match self {
            AppError::Io(_) => "io",
            AppError::Xlsx(_) => "xlsx",
            AppError::ParseRange(_) => "parse_range",
            AppError::BadAddress(_) => "bad_address",
            AppError::ParseJson(_) => "parse_json",
            AppError::SheetNotFound(_) => "sheet_not_found",
            AppError::ShapeMismatch(_) => "shape_mismatch",
            AppError::Other(_) => "other",
        }
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
