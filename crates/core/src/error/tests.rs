//! Unit tests for the error module.

use super::*;

#[test]
fn test_error_code_display() {
    assert_eq!(ErrorCode::FileNotFound.to_string(), "E2001");
    assert_eq!(ErrorCode::GitError.to_string(), "E4000");
}

#[test]
fn test_error_code_category() {
    assert_eq!(ErrorCode::IoError.category(), "IO");
    assert_eq!(ErrorCode::GitError.category(), "Git");
    assert_eq!(ErrorCode::SecurityError.category(), "Security");
}

#[test]
fn test_error_with_context() {
    let err = Error::file_not_found("/path/to/file").with_context("While loading configuration");

    assert_eq!(err.code, ErrorCode::FileNotFound);
    assert!(err.context.is_some());
    assert!(err.suggestion.is_some());
}

#[test]
fn test_error_report_serialization() {
    let err = Error::git("Failed to get staged files").with_context("During pre-commit hook");

    let report = err.to_report();
    let json = serde_json::to_string(&report).unwrap();

    assert!(json.contains("E4000"));
    assert!(json.contains("Git"));
}

#[test]
fn test_a_validation_failure_exits_with_the_validation_code() {
    let err = Error::validation("the message is too long");
    assert_eq!(err.exit_code(), exit_codes::VALIDATION_ERROR);
}

#[test]
fn test_a_configuration_failure_exits_with_the_configuration_code() {
    let err = Error::config("the file does not parse");
    assert_eq!(err.exit_code(), exit_codes::CONFIG_ERROR);
}

#[test]
fn test_a_git_failure_exits_with_the_git_code() {
    let err = Error::not_a_git_repo();
    assert_eq!(err.exit_code(), exit_codes::GIT_ERROR);
}

#[test]
fn test_a_secret_exits_with_the_security_code() {
    let err = Error::secret_detected("config.toml", 12);
    assert_eq!(err.exit_code(), exit_codes::SECURITY_ERROR);
}

#[test]
fn test_a_timeout_exits_with_the_timeout_code() {
    let err = Error::new(ErrorCode::ProcessTimeout, "the build did not finish");
    assert_eq!(err.exit_code(), exit_codes::TIMEOUT);
}

#[test]
fn test_a_missing_command_exits_with_the_command_code() {
    let err = Error::command_not_found("swiftlint");
    assert_eq!(err.exit_code(), exit_codes::COMMAND_NOT_FOUND);
}

#[test]
fn test_an_unclassified_failure_exits_with_the_general_code() {
    let err = Error::new(ErrorCode::Internal, "something went wrong");
    assert_eq!(err.exit_code(), exit_codes::FAILURE);
}

#[test]
fn test_the_coded_message_names_the_code() {
    let err = Error::security("a token was found");
    assert_eq!(err.coded_message(), "E7000: a token was found");
}

#[test]
fn test_the_exit_code_of_an_anyhow_error() {
    let err: anyhow::Error = Error::validation("nope").into();
    assert_eq!(exit_code_of(&err), exit_codes::VALIDATION_ERROR);

    let other: anyhow::Error = anyhow::anyhow!("something else");
    assert_eq!(exit_code_of(&other), exit_codes::FAILURE);
}
