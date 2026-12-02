//! Error types for secret scanning.

use std::path::PathBuf;

/// Errors that can occur during secret scanning.
#[derive(Debug, Clone)]
pub enum ScanError {
    /// Failed to read a file.
    FileRead {
        /// Path to the file that failed to read.
        path: PathBuf,
        /// Error message.
        message: String,
    },
    /// Invalid regex pattern.
    InvalidPattern {
        /// The invalid regex pattern string.
        pattern: String,
        /// Error message from the regex engine.
        message: String,
    },
    /// Configuration error.
    Config {
        /// Error message.
        message: String,
    },
    /// I/O error.
    Io {
        /// Error message.
        message: String,
    },
}

impl std::fmt::Display for ScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FileRead { path, message } => {
                write!(f, "Failed to read {}: {}", path.display(), message)
            }
            Self::InvalidPattern { pattern, message } => {
                write!(f, "Invalid pattern '{}': {}", pattern, message)
            }
            Self::Config { message } => write!(f, "Configuration error: {}", message),
            Self::Io { message } => write!(f, "I/O error: {}", message),
        }
    }
}

impl std::error::Error for ScanError {}

impl From<std::io::Error> for ScanError {
    fn from(e: std::io::Error) -> Self {
        Self::Io {
            message: e.to_string(),
        }
    }
}

/// Result type for scan operations.
pub type ScanResult<T> = Result<T, ScanError>;
