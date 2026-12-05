//! The step timeout: the default, the environment override and the parser.

use std::time::Duration;

/// How long a step may take before it is stopped.
///
/// A build can legitimately take a long time, so the default is
/// generous. It is there so a hung process fails the step instead of
/// hanging the orchestrator, and with it the daemon.
pub const DEFAULT_STEP_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// The environment variable that overrides the step timeout.
pub const STEP_TIMEOUT_ENV: &str = "FOODSHARE_STEP_TIMEOUT_SECS";

/// How long a step may take.
#[must_use]
pub fn step_timeout() -> Duration {
    parse_step_timeout(std::env::var(STEP_TIMEOUT_ENV).ok().as_deref())
}

/// The step timeout, from a setting.
///
/// A value of zero means "no limit", which is not what an operator who
/// sets the variable means, so it falls back to the default.
#[must_use]
pub fn parse_step_timeout(value: Option<&str>) -> Duration {
    match value.and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(0) | None => DEFAULT_STEP_TIMEOUT,
        Some(seconds) => Duration::from_secs(seconds),
    }
}
