use thiserror::Error;

/// The crate result alias.
pub type Result<T> = std::result::Result<T, SwiftError>;

#[derive(Error, Debug)]
/// Errors raised by the Swift toolchain crate.
pub enum SwiftError {
    #[error("Swift not found in PATH")]
    /// No Swift toolchain was found.
    SwiftNotFound,

    #[error("Swift version mismatch: expected {expected}, found {found}")]
    /// Data structure.
    /// The installed version does not match the required one.
    VersionMismatch {
        /// Version the repository requires.
        expected: String,
        /// Version that was found.
        found: String,
    },

    #[error("Toolchain not found at path: {0}")]
    /// The requested toolchain does not exist.
    ToolchainNotFound(String),

    #[error("Invalid Package.swift file: {0}")]
    /// A package manifest is not valid.
    InvalidPackageFile(String),

    #[error("Failed to parse Swift version: {0}")]
    /// A version or manifest string could not be parsed.
    ParseError(String),

    #[error("IO error: {0}")]
    /// The HTTP transport failed.
    Io(#[from] std::io::Error),

    #[error("Regex error: {0}")]
    /// A regular expression could not be compiled.
    Regex(String),

    #[error("Command execution failed: {0}")]
    /// A shell command failed.
    CommandFailed(String),

    #[error("Configuration error: {0}")]
    /// The configuration is invalid.
    Config(String),
}
