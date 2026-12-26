//! Error codes for programmatic error handling.
//!
//! The [`ErrorCode`] enum is the machine-readable part of an error:
//! it carries a 4-digit numeric code and a human-readable category.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Error codes for programmatic error handling
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    // General errors (1xxx)
    /// Unknown or unclassified error
    Unknown = 1000,
    /// Internal error in the tool
    Internal = 1001,
    /// Feature not yet implemented
    NotImplemented = 1002,
    /// Operation timed out
    Timeout = 1003,

    // IO errors (2xxx)
    /// General I/O error
    IoError = 2000,
    /// File not found
    FileNotFound = 2001,
    /// Permission denied
    PermissionDenied = 2002,
    /// Invalid file path
    InvalidPath = 2003,
    /// Directory not found
    DirectoryNotFound = 2004,

    // Configuration errors (3xxx)
    /// General configuration error
    ConfigError = 3000,
    /// Configuration file not found
    ConfigNotFound = 3001,
    /// Failed to parse configuration
    ConfigParseError = 3002,
    /// Configuration validation failed
    ConfigValidationError = 3003,
    /// Invalid configuration value
    InvalidConfigValue = 3004,

    // Git errors (4xxx)
    /// General git error
    GitError = 4000,
    /// Not a git repository
    NotAGitRepo = 4001,
    /// Git command failed
    GitCommandFailed = 4002,
    /// No staged files found
    NoStagedFiles = 4003,
    /// Branch not found
    BranchNotFound = 4004,
    /// Merge conflict detected
    MergeConflict = 4005,

    // Process errors (5xxx)
    /// General process error
    ProcessError = 5000,
    /// Command not found
    CommandNotFound = 5001,
    /// Command execution failed
    CommandFailed = 5002,
    /// Process timed out
    ProcessTimeout = 5003,

    // Validation errors (6xxx)
    /// General validation error
    ValidationError = 6000,
    /// Invalid input provided
    InvalidInput = 6001,
    /// Invalid format
    InvalidFormat = 6002,
    /// Constraint violation
    ConstraintViolation = 6003,

    // Security errors (7xxx)
    /// General security error
    SecurityError = 7000,
    /// Secret/credential detected in code
    SecretDetected = 7001,
    /// Unauthorized access attempt
    UnauthorizedAccess = 7002,

    // Platform-specific errors (8xxx)
    /// General platform error
    PlatformError = 8000,
    /// Xcode-related error
    XcodeError = 8001,
    /// Gradle-related error
    GradleError = 8002,
    /// Swift-related error
    SwiftError = 8003,
    /// Kotlin-related error
    KotlinError = 8004,
}

impl ErrorCode {
    /// Get the numeric code
    #[must_use]
    pub const fn code(&self) -> u32 {
        *self as u32
    }

    /// Get a human-readable category
    #[must_use]
    pub const fn category(&self) -> &'static str {
        match self.code() / 1000 {
            1 => "General",
            2 => "IO",
            3 => "Configuration",
            4 => "Git",
            5 => "Process",
            6 => "Validation",
            7 => "Security",
            8 => "Platform",
            _ => "Unknown",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "E{:04}", self.code())
    }
}
