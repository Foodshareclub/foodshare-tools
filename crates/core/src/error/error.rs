//! The [`Error`] type: a structured error with a code, a message,
//! optional context and a recovery suggestion.

use std::fmt;

use thiserror::Error;

use super::code::ErrorCode;
use super::exit_codes;
use super::report::ErrorReport;

/// Main error type with rich context
#[derive(Error, Debug)]
pub struct Error {
    /// Error code for programmatic handling
    pub code: ErrorCode,
    /// Human-readable message
    pub message: String,
    /// Additional context
    pub context: Option<String>,
    /// Recovery suggestion
    pub suggestion: Option<String>,
    /// Source error
    #[source]
    pub source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)?;
        if let Some(ctx) = &self.context {
            write!(f, "\n  Context: {ctx}")?;
        }
        if let Some(suggestion) = &self.suggestion {
            write!(f, "\n  Suggestion: {suggestion}")?;
        }
        Ok(())
    }
}

impl Error {
    /// Create a new error with the given code and message
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            context: None,
            suggestion: None,
            source: None,
        }
    }

    /// The exit code that belongs to this error.
    ///
    /// The codes are the ones [`exit_codes`] names: a validation failure
    /// is 2, a configuration failure is 3, a git failure is 4, a security
    /// failure is 5, a timeout is 124 and a missing command is 127. A
    /// caller that can tell those apart can act on them: a pipeline that
    /// knows a secret leaked can do something different from one that
    /// knows a message was too long.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match self.code {
            ErrorCode::ValidationError
            | ErrorCode::InvalidInput
            | ErrorCode::InvalidFormat
            | ErrorCode::ConstraintViolation => exit_codes::VALIDATION_ERROR,

            ErrorCode::ConfigError
            | ErrorCode::ConfigNotFound
            | ErrorCode::ConfigParseError
            | ErrorCode::ConfigValidationError
            | ErrorCode::InvalidConfigValue => exit_codes::CONFIG_ERROR,

            ErrorCode::GitError
            | ErrorCode::NotAGitRepo
            | ErrorCode::GitCommandFailed
            | ErrorCode::NoStagedFiles
            | ErrorCode::BranchNotFound
            | ErrorCode::MergeConflict => exit_codes::GIT_ERROR,

            ErrorCode::SecurityError
            | ErrorCode::SecretDetected
            | ErrorCode::UnauthorizedAccess => exit_codes::SECURITY_ERROR,

            ErrorCode::Timeout | ErrorCode::ProcessTimeout => exit_codes::TIMEOUT,

            ErrorCode::CommandNotFound => exit_codes::COMMAND_NOT_FOUND,

            _ => exit_codes::FAILURE,
        }
    }

    /// The message, with the code in front of it.
    ///
    /// The code is the part a machine can read and the message is the
    /// part a person can act on, so they belong together.
    #[must_use]
    pub fn coded_message(&self) -> String {
        format!("{}: {}", self.code, self.message)
    }

    /// Add context to the error
    #[must_use]
    pub fn with_context(mut self, context: impl Into<String>) -> Self {
        self.context = Some(context.into());
        self
    }

    /// Add a recovery suggestion
    #[must_use]
    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }

    /// Add a source error
    #[must_use]
    pub fn with_source(mut self, source: impl std::error::Error + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));
        self
    }

    /// Convert to a serializable report
    #[must_use]
    pub fn to_report(&self) -> ErrorReport {
        ErrorReport {
            code: self.code,
            code_str: self.code.to_string(),
            category: self.code.category().to_string(),
            message: self.message.clone(),
            context: self.context.clone(),
            suggestion: self.suggestion.clone(),
            source: self.source.as_ref().map(std::string::ToString::to_string),
        }
    }

    // Convenience constructors

    /// Create an I/O error
    pub fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::IoError, message)
    }

    /// Create a file not found error
    pub fn file_not_found(path: impl AsRef<std::path::Path>) -> Self {
        Self::new(
            ErrorCode::FileNotFound,
            format!("File not found: {}", path.as_ref().display()),
        )
        .with_suggestion("Check that the file exists and you have read permissions")
    }

    /// Create a configuration error
    pub fn config(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ConfigError, message)
    }

    /// Create a config not found error
    pub fn config_not_found(path: impl AsRef<std::path::Path>) -> Self {
        Self::new(
            ErrorCode::ConfigNotFound,
            format!("Configuration file not found: {}", path.as_ref().display()),
        )
        .with_suggestion("Create a .foodshare-hooks.toml file or use --config to specify a path")
    }

    /// Create a git error
    pub fn git(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::GitError, message)
    }

    /// Create a not-a-git-repo error
    #[must_use]
    pub fn not_a_git_repo() -> Self {
        Self::new(ErrorCode::NotAGitRepo, "Not a git repository")
            .with_suggestion("Run this command from within a git repository")
    }

    /// Create a process error
    pub fn process(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ProcessError, message)
    }

    /// Create a command not found error
    #[must_use]
    pub fn command_not_found(cmd: &str) -> Self {
        Self::new(
            ErrorCode::CommandNotFound,
            format!("Command not found: {cmd}"),
        )
        .with_suggestion(format!("Install {cmd} and ensure it's in your PATH"))
    }

    /// Create a validation error
    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ValidationError, message)
    }

    /// Create a security error
    pub fn security(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::SecurityError, message)
    }

    /// Create a secret detected error
    #[must_use]
    pub fn secret_detected(file: &str, line: usize) -> Self {
        Self::new(
            ErrorCode::SecretDetected,
            format!("Potential secret detected in {file} at line {line}"),
        )
        .with_suggestion("Remove the secret and use environment variables or a secrets manager")
    }
}
