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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_display_messages() {
        assert_eq!(
            SwiftError::SwiftNotFound.to_string(),
            "Swift not found in PATH"
        );
        assert_eq!(
            SwiftError::VersionMismatch {
                expected: "6.3".to_string(),
                found: "6.2".to_string(),
            }
            .to_string(),
            "Swift version mismatch: expected 6.3, found 6.2"
        );
        assert_eq!(
            SwiftError::ToolchainNotFound("/opt/x".to_string()).to_string(),
            "Toolchain not found at path: /opt/x"
        );
        assert_eq!(
            SwiftError::InvalidPackageFile("bad".to_string()).to_string(),
            "Invalid Package.swift file: bad"
        );
        assert_eq!(
            SwiftError::ParseError("zz".to_string()).to_string(),
            "Failed to parse Swift version: zz"
        );
        assert_eq!(
            SwiftError::Regex("re".to_string()).to_string(),
            "Regex error: re"
        );
        assert_eq!(
            SwiftError::CommandFailed("cmd".to_string()).to_string(),
            "Command execution failed: cmd"
        );
        assert_eq!(
            SwiftError::Config("cfg".to_string()).to_string(),
            "Configuration error: cfg"
        );
        let io_err = std::io::Error::other("boom");
        assert_eq!(SwiftError::from(io_err).to_string(), "IO error: boom");
    }
}
