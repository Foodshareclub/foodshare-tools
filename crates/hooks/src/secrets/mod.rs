//! Enterprise-grade secret scanning for Foodshare development tools.
//!
//! This module provides comprehensive secret detection with:
//! - **Stable API** - Versioned patterns and backwards-compatible interfaces
//! - **Configuration-driven** - External pattern definitions via TOML/JSON
//! - **Typed errors** - No panics, proper `Result` types throughout
//! - **Extensibility** - Custom patterns, allowlists, and hooks
//! - **Observability** - Statistics, callbacks, and audit trails
//!
//! # Quick Start
//!
//! ```
//! use foodshare_hooks::{SecretScanner, Severity};
//!
//! let result = SecretScanner::new()
//!     .min_severity(Severity::High)
//!     .scan_str("AWS_KEY=AKIAIOSFODNN7EXAMPLE", "config.env");
//!
//! if result.has_secrets() {
//!     for finding in result.findings() {
//!         println!("{}: {}", finding.pattern_id, finding.masked_value);
//!     }
//! }
//! ```
//!
//! # Enterprise Usage
//!
//! ```ignore
//! use foodshare_hooks::{SecretScanner, ScannerConfig};
//!
//! // Load configuration from file
//! let config = ScannerConfig::from_file("secrets.toml")?;
//!
//! let scanner = SecretScanner::from_config(config)
//!     .on_finding(|f| log::warn!("Secret found: {}", f.pattern_id));
//!
//! let result = scanner.scan_paths(&["src/", "config/"])?;
//! ```
//!
//! # Pattern Versioning
//!
//! All built-in patterns are versioned. The current pattern set version is
//! [`PATTERN_VERSION`]. When patterns change, the version increments to
//! allow tracking which pattern set was used for a scan.

mod config;
mod constants;
mod entropy;
mod error;
mod fixtures;
mod legacy;
mod patterns;
mod scanner;
mod types;
mod util;

pub use config::ScannerConfig;
pub use constants::{CONFIG_API_VERSION, PATTERN_VERSION};
pub use error::{ScanError, ScanResult};
pub use fixtures::{FIXTURE_LINE_MARKERS, FIXTURE_PATH_SUFFIXES, is_fixture_line, is_fixture_path};
pub use legacy::{
    LegacyScanStats, SecretMatch, print_results, print_results_with_stats, scan_content,
    scan_content_with_entropy, scan_file, scan_files, scan_files_with_fixture_exclusions,
    scan_files_with_stats,
};
pub use patterns::builtin_patterns;
pub use scanner::SecretScanner;
pub use types::{Finding, PatternCategory, PatternDef, ScanOutput, ScanStats, Severity};

#[cfg(test)]
pub(crate) use entropy::shannon_entropy;
#[cfg(test)]
pub(crate) use patterns::BUILTIN_PATTERNS;
#[cfg(test)]
pub(crate) use util::mask_secret;

#[cfg(test)]
mod tests;
