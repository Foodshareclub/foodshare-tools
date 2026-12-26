//! Kotlin tooling wrappers
//!
//! Provides wrappers for Kotlin development tools.

use foodshare_core::error::Result;
use foodshare_core::process::{CommandResult, command_exists, run_command, run_command_in_dir};
use std::path::Path;

/// Returns true if the ktlint CLI tool is installed and available
#[must_use]
pub fn has_ktlint() -> bool {
    command_exists("ktlint")
}

/// Returns true if the detekt CLI tool is installed and available
#[must_use]
pub fn has_detekt() -> bool {
    command_exists("detekt")
}

/// Format Kotlin files with ktlint
///
/// # Errors
///
/// Returns an error when the Kotlin tool command fails or cannot be spawned.
pub fn format(files: &[&str]) -> Result<CommandResult> {
    let mut args = vec!["-F"];
    args.extend(files);
    run_command("ktlint", &args)
}

/// Format Kotlin files in a directory
///
/// # Errors
///
/// Returns an error when the Kotlin tool command fails or cannot be spawned.
pub fn format_directory(dir: &Path) -> Result<CommandResult> {
    run_command_in_dir("ktlint", &["-F", "**/*.kt", "**/*.kts"], dir)
}

/// Check Kotlin files with ktlint (no fix)
///
/// # Errors
///
/// Returns an error when the Kotlin tool command fails or cannot be spawned.
pub fn check(files: &[&str]) -> Result<CommandResult> {
    run_command("ktlint", files)
}

/// Check Kotlin files in a directory
///
/// # Errors
///
/// Returns an error when the Kotlin tool command fails or cannot be spawned.
pub fn check_directory(dir: &Path) -> Result<CommandResult> {
    run_command_in_dir("ktlint", &["**/*.kt", "**/*.kts"], dir)
}

/// Run detekt static analysis
///
/// # Errors
///
/// Returns an error when the Kotlin tool command fails or cannot be spawned.
pub fn detekt_analyze(config_path: Option<&str>) -> Result<CommandResult> {
    let mut args = vec!["--build-upon-default-config"];

    if let Some(config) = config_path {
        args.push("--config");
        args.push(config);
    }

    run_command("detekt", &args)
}

/// Run detekt with auto-correct
///
/// # Errors
///
/// Returns an error when the Kotlin tool command fails or cannot be spawned.
pub fn detekt_fix(config_path: Option<&str>) -> Result<CommandResult> {
    let mut args = vec!["--auto-correct", "--build-upon-default-config"];

    if let Some(config) = config_path {
        args.push("--config");
        args.push(config);
    }

    run_command("detekt", &args)
}

/// Get ktlint version
///
/// # Errors
///
/// Returns an error when the Kotlin tool command fails or cannot be spawned.
pub fn ktlint_version() -> Result<String> {
    let result = run_command("ktlint", &["--version"])?;
    Ok(result.stdout.trim().to_string())
}

/// Get detekt version
///
/// # Errors
///
/// Returns an error when the Kotlin tool command fails or cannot be spawned.
pub fn detekt_version() -> Result<String> {
    let result = run_command("detekt", &["--version"])?;
    Ok(result.stdout.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_has_ktlint() {
        // Just verify it doesn't panic
        let _ = has_ktlint();
    }

    #[test]
    fn test_has_detekt() {
        let _ = has_detekt();
    }
}
