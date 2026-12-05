//! The individual pre-push checks: lint, build, test.

use super::pre_push_types::PrePushConfig;
use crate::swift_tools;

/// What one pre-push check ended up doing.
#[derive(Debug)]
pub enum CheckOutcome {
    /// The check ran and passed.
    Passed,
    /// The check could not run, and why.
    Skipped(String),
}

pub fn check_lint(config: &PrePushConfig) -> std::result::Result<CheckOutcome, String> {
    check_lint_with(config, swift_tools::has_swiftlint())
}

/// The lint check, with the answer to "is the linter there" given to it.
///
/// The answer is a parameter so the two cases can both be tested: a
/// machine with the linter and a machine without it are two different
/// machines, and the check has to be honest on both.
fn check_lint_with(
    config: &PrePushConfig,
    installed: bool,
) -> std::result::Result<CheckOutcome, String> {
    if !installed {
        // The linter is not installed, so the check did not run. Saying
        // it passed would be a check that reports and does nothing.
        return Ok(CheckOutcome::Skipped(
            "swiftlint is not installed".to_string(),
        ));
    }

    let paths = lint_paths(config);
    let path_refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let result = swift_tools::lint_with_timeout(
        &path_refs,
        config.lint_strict,
        false,
        config.timeout_for("lint"),
    )
    .map_err(|e| e.to_string())?;

    if result.success {
        Ok(CheckOutcome::Passed)
    } else {
        Err(result.stderr)
    }
}

/// The paths the lint check looks at.
fn lint_paths(config: &PrePushConfig) -> Vec<String> {
    if config.lint_paths.is_empty() {
        vec![DEFAULT_LINT_PATH.to_string()]
    } else {
        config.lint_paths.clone()
    }
}

pub fn check_build(config: &PrePushConfig) -> std::result::Result<CheckOutcome, String> {
    let configuration = if config.release { "Release" } else { "Debug" };

    let result = crate::xcode::build_with_timeout(
        &scheme_of(config),
        configuration,
        &destination_of(config),
        false,
        config.timeout_for("build"),
    )
    .map_err(|e| e.to_string())?;

    if result.success {
        Ok(CheckOutcome::Passed)
    } else {
        Err(result.stderr)
    }
}

pub fn check_tests(config: &PrePushConfig) -> std::result::Result<CheckOutcome, String> {
    let result = crate::xcode::test_with_timeout(
        &scheme_of(config),
        &destination_of(config),
        false,
        config.timeout_for("test"),
    )
    .map_err(|e| e.to_string())?;

    if result.success {
        Ok(CheckOutcome::Passed)
    } else {
        Err(result.stderr)
    }
}

/// The Xcode scheme the checks build, from the configuration.
fn scheme_of(config: &PrePushConfig) -> String {
    config
        .scheme
        .clone()
        .unwrap_or_else(|| DEFAULT_SCHEME.to_string())
}

/// The Xcode destination the checks build for, from the configuration.
fn destination_of(config: &PrePushConfig) -> String {
    config
        .destination
        .clone()
        .unwrap_or_else(|| DEFAULT_DESTINATION.to_string())
}

/// The scheme used when the configuration names none.
const DEFAULT_SCHEME: &str = "FoodShare";

/// The destination used when the configuration names none.
const DEFAULT_DESTINATION: &str = "platform=iOS Simulator,name=iPhone 17 Pro Max";

/// The path the lint check looks at when the configuration names none.
const DEFAULT_LINT_PATH: &str = "FoodShare";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_a_lint_check_without_the_linter_is_skipped_not_passed() {
        // A check that did not run is not a check that passed. The
        // difference is the difference between "there was nothing to
        // find" and "we could not look".
        let config = PrePushConfig::default();
        let outcome = check_lint_with(&config, false).expect("the check should not fail");
        assert!(
            matches!(outcome, CheckOutcome::Skipped(ref reason) if reason.contains("swiftlint")),
            "the check should be skipped: {outcome:?}"
        );
    }

    #[test]
    fn test_a_lint_check_with_the_linter_looks_at_the_configured_paths() {
        // The paths come from the configuration, so a repository that
        // names them gets them.
        let config = PrePushConfig {
            lint_paths: vec!["Sources/Thing".to_string()],
            ..PrePushConfig::default()
        };
        assert_eq!(lint_paths(&config), vec!["Sources/Thing".to_string()]);
    }

    #[test]
    fn test_a_lint_check_without_configured_paths_uses_the_default() {
        let config = PrePushConfig::default();
        assert_eq!(lint_paths(&config), vec![DEFAULT_LINT_PATH.to_string()]);
    }
}
