//! The [`HealthChecker`]: a configurable collection of health checks
//! that aggregates their results into a [`HealthReport`].

use std::time::Instant;

use super::checks::HealthCheck;
use super::checks::{CommandCheck, DiskSpaceCheck, EnvVarCheck, GitCheck};
use super::types::HealthReport;

/// Health checker with configurable checks
pub struct HealthChecker {
    checks: Vec<Box<dyn HealthCheck>>,
}

impl Default for HealthChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl HealthChecker {
    /// Create a new health checker with no checks
    #[must_use]
    pub fn new() -> Self {
        Self { checks: Vec::new() }
    }

    /// Add a health check
    #[must_use]
    pub fn add_check(mut self, check: impl HealthCheck + 'static) -> Self {
        self.checks.push(Box::new(check));
        self
    }

    /// Add standard checks for all platforms
    #[must_use]
    pub fn with_standard_checks(self) -> Self {
        self.add_check(GitCheck)
            .add_check(DiskSpaceCheck::new("/", 100 * 1024 * 1024)) // 100MB minimum
    }

    /// Add iOS-specific checks
    #[must_use]
    pub fn with_ios_checks(self) -> Self {
        self.add_check(CommandCheck::new("xcodebuild", Some("--version")))
            .add_check(CommandCheck::new("swift", Some("--version")))
            .add_check(CommandCheck::optional("swiftformat", Some("--version")))
            .add_check(CommandCheck::optional("swiftlint", Some("version")))
    }

    /// Add Android-specific checks
    #[must_use]
    pub fn with_android_checks(self) -> Self {
        self.add_check(EnvVarCheck::new("ANDROID_HOME"))
            .add_check(CommandCheck::optional("gradle", Some("--version")))
            .add_check(CommandCheck::optional("kotlin", Some("-version")))
    }

    /// Add web-specific checks
    #[must_use]
    pub fn with_web_checks(self) -> Self {
        // Bun is the only JavaScript runtime in this stack: it is the package
        // manager, the script runner, the test runner and the Next.js runtime.
        // A separate Node install would be a second toolchain, not a fallback.
        self.add_check(CommandCheck::new("bun", Some("--version")))
    }

    /// Run all health checks
    #[must_use]
    pub fn run(&self) -> HealthReport {
        let start = Instant::now();
        let mut results = Vec::new();

        for check in &self.checks {
            let check_start = Instant::now();
            let mut result = check.check();
            result.duration_ms = super::types::duration_millis(check_start.elapsed());
            results.push(result);
        }

        HealthReport::new(results, start.elapsed())
    }
}
