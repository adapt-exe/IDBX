use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IdbxError {
    #[error("theme IO error at '{}': {source}", .path.display())]
    ThemeIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse TOML theme: {0}")]
    ThemeParseToml(#[from] toml::de::Error),
    #[error("failed to serialize TOML theme: {0}")]
    ThemeSerializeToml(#[from] toml::ser::Error),
    #[error("failed to parse JSON theme: {0}")]
    ThemeParseJson(#[from] serde_json::Error),
    #[error("theme validation error in '{field}': {message}")]
    ThemeValidation { field: String, message: String },
    #[error("invalid hex color '{value}' for '{field}': {message}")]
    InvalidColor {
        field: String,
        value: String,
        message: String,
    },
    #[error("query parse error at byte {position}: {message}")]
    QueryParse { position: usize, message: String },
    #[error("unknown dataset '{0}'")]
    UnknownDataset(String),
    #[error("unknown column '{column}' in dataset '{dataset}'")]
    UnknownColumn { dataset: String, column: String },
    #[error("type mismatch for column '{column}': expected {expected}, found {found}")]
    TypeMismatch {
        column: String,
        expected: String,
        found: String,
    },
    #[error("failed to load font '{path}': {message}")]
    FontLoad { path: String, message: String },
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("csv error: {0}")]
    Csv(#[from] csv::Error),
    #[error("file IO error at '{}': {source}", .path.display())]
    FileIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid identifier '{name}': {message}")]
    InvalidIdentifier { name: String, message: String },
    #[error("dataset '{0}' already exists")]
    DatasetAlreadyExists(String),
    #[error("column '{column}' already exists in dataset '{dataset}'")]
    ColumnAlreadyExists { dataset: String, column: String },
    #[error("import error: {0}")]
    ImportError(String),
    #[error("unknown row {row_id} in dataset '{dataset}'")]
    UnknownRow { dataset: String, row_id: u64 },
    #[error("unsupported operation: {0}")]
    UnsupportedOperation(String),
}
