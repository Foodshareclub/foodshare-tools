//! Swift tooling wrappers
//!
//! Provides wrappers for Swift development tools.

use foodshare_core::error::Result;
use foodshare_core::process::{
    CommandResult, command_exists, run_command, run_command_in_dir, run_command_with_timeout,
};
use std::path::Path;
use std::time::Duration;

/// Check if swiftformat is available
#[must_use]
pub fn has_swiftformat() -> bool {
    command_exists("swiftformat")
}

/// Check if swiftlint is available
#[must_use]
pub fn has_swiftlint() -> bool {
    command_exists("swiftlint")
}

/// Format Swift files with swiftformat
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn format(files: &[&str], check_only: bool) -> Result<CommandResult> {
    let mut args: Vec<&str> = files.to_vec();

    if check_only {
        args.push("--lint");
    }

    run_command("swiftformat", &args)
}

/// Format Swift files in a directory
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn format_directory(dir: &Path, check_only: bool) -> Result<CommandResult> {
    let mut args = vec![dir.to_string_lossy().to_string()];

    if check_only {
        args.push("--lint".to_string());
    }

    let args_refs: Vec<&str> = args.iter().map(std::string::String::as_str).collect();
    run_command("swiftformat", &args_refs)
}

/// Lint Swift files with swiftlint
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn lint(files: &[&str], strict: bool, fix: bool) -> Result<CommandResult> {
    lint_with_timeout(files, strict, fix, None)
}

/// Lint Swift files with swiftlint, giving up after `timeout`.
///
/// A linter that hangs is a worse failure than a linter that fails: the
/// caller waits forever and learns nothing.
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn lint_with_timeout(
    files: &[&str],
    strict: bool,
    fix: bool,
    timeout: Option<Duration>,
) -> Result<CommandResult> {
    let mut args = vec!["lint"];

    if strict {
        args.push("--strict");
    }

    if fix {
        args = vec!["--fix"];
    }

    for file in files {
        args.push(file);
    }

    match timeout {
        Some(timeout) => run_command_with_timeout("swiftlint", &args, timeout),
        None => run_command("swiftlint", &args),
    }
}

/// Lint all Swift files in a directory
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn lint_directory(dir: &Path, strict: bool, fix: bool) -> Result<CommandResult> {
    let mut args = if fix { vec!["--fix"] } else { vec!["lint"] };

    if strict && !fix {
        args.push("--strict");
    }

    run_command_in_dir("swiftlint", &args, dir)
}

/// Build Swift package
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn build_package(package_dir: &Path, configuration: &str) -> Result<CommandResult> {
    run_command_in_dir("swift", &["build", "-c", configuration], package_dir)
}

/// Test Swift package
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn test_package(package_dir: &Path, filter: Option<&str>) -> Result<CommandResult> {
    let mut args = vec!["test"];

    if let Some(f) = filter {
        args.push("--filter");
        args.push(f);
    }

    run_command_in_dir("swift", &args, package_dir)
}

/// Resolve Swift package dependencies
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn resolve_dependencies(package_dir: &Path) -> Result<CommandResult> {
    run_command_in_dir("swift", &["package", "resolve"], package_dir)
}

/// Update Swift package dependencies
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn update_dependencies(package_dir: &Path) -> Result<CommandResult> {
    run_command_in_dir("swift", &["package", "update"], package_dir)
}

/// Get Swift version
///
/// # Errors
///
/// Returns an error when the Swift tool command fails or cannot be spawned.
pub fn swift_version() -> Result<String> {
    let result = run_command("swift", &["--version"])?;
    Ok(result
        .stdout
        .lines()
        .next()
        .unwrap_or("Unknown")
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_has_swiftformat() {
        // Just verify it doesn't panic
        let _ = has_swiftformat();
    }

    #[test]
    fn test_has_swiftlint() {
        let _ = has_swiftlint();
    }
}
