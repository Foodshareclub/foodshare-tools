//! Health check system for verifying tool dependencies and environment
//!
//! Provides comprehensive health checks for:
//! - Required tools (git, compilers, etc.)
//! - Environment configuration
//! - File system permissions
//! - Network connectivity (optional)
//!
//! Layout:
//! - [`types`] — [`HealthStatus`], [`CheckResult`] and [`HealthReport`].
//! - [`checks`] — the [`HealthCheck`] trait and its concrete impls.
//! - [`checker`] — the [`HealthChecker`] (configurable collection + run loop).
//!
//! This file is the facade: it re-exports everything the old single-module
//! file exposed so `crate::health::{...}` keeps working unchanged.

mod checker;
mod checks;
#[cfg(test)]
mod tests;
mod types;

pub use checker::HealthChecker;
pub use checks::{CommandCheck, DiskSpaceCheck, EnvVarCheck, GitCheck, HealthCheck, PathCheck};
pub use types::{CheckResult, HealthReport, HealthStatus};
