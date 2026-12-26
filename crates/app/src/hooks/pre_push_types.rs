//! Shared data types and configuration for the pre-push guard.

use std::collections::BTreeMap;
use std::time::Duration;

/// Pre-push check definition
#[derive(Debug, Clone)]
pub struct PrePushCheck {
    /// Name of the check
    pub name: &'static str,
    /// Summary of what the check validates
    pub description: &'static str,
    /// Whether this check is mandatory to pass
    pub required: bool,
    /// Max duration before timing out
    pub timeout: Duration,
}

/// Result of a single pre-push check execution
#[derive(Debug, Clone)]
pub struct PrePushCheckResult {
    /// Name of the check performed
    pub name: String,
    /// Whether the check was successful
    pub success: bool,
    /// Duration of the check execution
    pub duration: Duration,
    /// Optional error output if the check failed
    pub output: Option<String>,
    /// Whether the check was explicitly skipped
    pub skipped: bool,
    /// Whether passing this check was required
    pub required: bool,
}

#[allow(clippy::struct_excessive_bools)]
/// Configuration for pre-push checks
#[derive(Debug, Clone)]
pub struct PrePushConfig {
    /// Stop on first failure
    pub fail_fast: bool,
    /// Use release build
    pub release: bool,
    /// Run in quick mode (skip optional checks)
    pub quick_mode: bool,
    /// Checks to skip
    pub skip_checks: Vec<String>,
    /// The deadline for a check that does not name one
    ///
    /// `None` means no deadline: the check runs until it finishes. A
    /// check that hangs is a worse failure than a check that fails, so a
    /// repository that wants a deadline writes one.
    pub timeout: Option<Duration>,
    /// The deadline for a named check
    ///
    /// The name is the check's name: `lint`, `build` or `test`. A name
    /// that is not one of those is reported, because a deadline that
    /// applies to nothing is a deadline that reads as protection.
    pub timeouts: BTreeMap<String, Duration>,
    /// The Xcode scheme to build, when the configuration names one
    pub scheme: Option<String>,
    /// The Xcode destination to build for, when the configuration names one
    pub destination: Option<String>,
    /// The paths the lint check looks at
    pub lint_paths: Vec<String>,
    /// Whether the lint check treats warnings as failures
    pub lint_strict: bool,
}

impl Default for PrePushConfig {
    fn default() -> Self {
        Self {
            fail_fast: true,
            release: false,
            quick_mode: false,
            skip_checks: Vec::new(),
            timeout: None,
            timeouts: BTreeMap::new(),
            scheme: None,
            destination: None,
            lint_paths: Vec::new(),
            lint_strict: false,
        }
    }
}

impl PrePushConfig {
    /// The deadline that applies to a check.
    ///
    /// A deadline for the check itself wins over the general one.
    #[must_use]
    pub fn timeout_for(&self, check: &str) -> Option<Duration> {
        self.timeouts.get(check).copied().or(self.timeout)
    }

    /// The names of the deadlines that name a check that does not exist.
    ///
    /// The checks the runner knows are `lint`, `build` and `test`. A
    /// deadline for anything else does nothing, and a repository that
    /// believes it set one should be told.
    #[must_use]
    pub fn unknown_timeouts(&self) -> Vec<&str> {
        const KNOWN: [&str; 3] = ["lint", "build", "test"];
        self.timeouts
            .keys()
            .filter(|name| !KNOWN.contains(&name.as_str()))
            .map(String::as_str)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pre_push_config_default() {
        let config = PrePushConfig::default();
        assert!(config.fail_fast);
        assert!(!config.release);
        assert!(!config.quick_mode);
    }
}
