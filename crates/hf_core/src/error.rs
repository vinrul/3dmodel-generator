use std::path::PathBuf;

use thiserror::Error;

/// Errors surfaced by `hf_core` domain operations.
///
/// File I/O failures, corrupt project files and invalid binary payloads are
/// always reported through this type so the UI can display a toast instead of
/// panicking.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("I/O error at '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("invalid JSON in '{path}': {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("could not encode JSON: {0}")]
    JsonEncode(#[source] serde_json::Error),

    #[error("project schema version {found} is not supported (current version: {current})")]
    UnsupportedSchemaVersion { found: u32, current: u32 },

    #[error("invalid base64 image payload: {0}")]
    Base64(#[from] base64::DecodeError),

    #[error("unsupported image format for '{filename}' (expected PNG, JPEG or WebP)")]
    UnsupportedImageFormat { filename: String },

    #[error("no institution preset JSON files found in '{0}'")]
    EmptyPresetDirectory(PathBuf),
}

impl CoreError {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
