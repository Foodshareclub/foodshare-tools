//! Core data shapes: severities, categories, patterns, findings, stats, output.
//!
//! Fixture note (`t_e8d89df3)`: this module is scanner data shapes, not
//! secrets. The hook's security scan skips this file by path (see
//! `fixtures.rs`).

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::error::ScanError;

/// Default for `#[serde(default = "default_true")]` fields.
pub(super) const fn default_true() -> bool {
    true
}

/// Severity level for detected secrets.
///
/// Severity is ordered from most to least severe: `Critical > High > Medium > Low`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum Severity {
    /// Critical: Immediate action required (production credentials, signing keys).
    Critical,
    /// High: Serious security risk (API keys, database credentials).
    High,
    /// Medium: Moderate risk (webhooks, internal tokens).
    #[default]
    Medium,
    /// Low: Informational (debug statements, test credentials).
    Low,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Critical => write!(f, "CRITICAL"),
            Self::High => write!(f, "HIGH"),
            Self::Medium => write!(f, "MEDIUM"),
            Self::Low => write!(f, "LOW"),
        }
    }
}

impl std::str::FromStr for Severity {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "critical" => Ok(Self::Critical),
            "high" => Ok(Self::High),
            "medium" => Ok(Self::Medium),
            "low" => Ok(Self::Low),
            _ => Err(format!("Unknown severity: {s}")),
        }
    }
}

/// Category of secret pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum PatternCategory {
    /// Cloud provider credentials (AWS, GCP, Azure).
    CloudProvider,
    /// Source control tokens (GitHub, GitLab, Bitbucket).
    SourceControl,
    /// Database connection strings.
    Database,
    /// Payment processors (Stripe, `PayPal`).
    Payment,
    /// Communication services (Slack, Discord, Twilio).
    Communication,
    /// Email services (`SendGrid`, Mailchimp).
    Email,
    /// Authentication (JWT, OAuth, passwords).
    Authentication,
    /// Cryptographic keys.
    Cryptography,
    /// Package registries (npm, `PyPI`).
    PackageRegistry,
    /// Debugging and logging.
    Debug,
    /// Custom user-defined patterns.
    #[default]
    Custom,
}

/// A pattern definition for secret detection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatternDef {
    /// Unique identifier (e.g., "aws-access-key", "github-token").
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Regex pattern string.
    pub pattern: String,
    /// Severity level.
    #[serde(default)]
    pub severity: Severity,
    /// Pattern category.
    #[serde(default)]
    pub category: PatternCategory,
    /// Description of what this pattern detects.
    #[serde(default)]
    pub description: String,
    /// Whether this pattern is enabled.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

/// Internal compiled pattern.
pub(super) struct CompiledPattern {
    pub(crate) def: PatternDef,
    pub(crate) regex: Regex,
}

/// A detected secret finding.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    /// Unique identifier for this finding (hash-based).
    pub id: String,
    /// Pattern ID that matched.
    pub pattern_id: String,
    /// Pattern name for display.
    pub pattern_name: String,
    /// File path where secret was found.
    pub file: String,
    /// Line number (1-indexed).
    pub line: usize,
    /// Column number (1-indexed).
    pub column: usize,
    /// Masked version of the matched text.
    pub masked_value: String,
    /// Severity level.
    pub severity: Severity,
    /// Pattern category.
    pub category: PatternCategory,
    /// Line content (truncated).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_content: Option<String>,
    /// Fingerprint for deduplication.
    #[serde(skip)]
    pub fingerprint: String,
}

impl Finding {
    /// Generate a stable fingerprint for this finding.
    pub(crate) fn generate_fingerprint(
        pattern_id: &str,
        file: &str,
        line: usize,
        matched: &str,
    ) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        pattern_id.hash(&mut hasher);
        file.hash(&mut hasher);
        line.hash(&mut hasher);
        matched.hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }

    /// Generate a unique ID for this finding.
    pub(crate) fn generate_id(fingerprint: &str) -> String {
        format!("SEC-{}", fingerprint[..8].to_uppercase())
    }
}

/// Statistics from a scan operation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanStats {
    /// Number of files scanned.
    pub files_scanned: usize,
    /// Number of files skipped (excluded or unreadable).
    pub files_skipped: usize,
    /// Number of lines scanned.
    pub lines_scanned: usize,
    /// Number of secrets found.
    pub findings_count: usize,
    /// Number of findings by severity.
    pub by_severity: HashMap<String, usize>,
    /// Number of findings by category.
    pub by_category: HashMap<String, usize>,
    /// Scan duration in milliseconds.
    pub duration_ms: u64,
    /// Pattern version used.
    pub pattern_version: String,
}

/// Result of a scan operation.
#[derive(Debug, Clone, Default)]
pub struct ScanOutput {
    pub(crate) findings: Vec<Finding>,
    pub(crate) stats: ScanStats,
    pub(crate) errors: Vec<ScanError>,
}

impl ScanOutput {
    /// Create a new empty scan output.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if any secrets were found.
    #[must_use]
    pub const fn has_secrets(&self) -> bool {
        !self.findings.is_empty()
    }

    /// Get all findings.
    #[must_use]
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// Get findings filtered by severity.
    #[must_use]
    pub fn findings_by_severity(&self, severity: Severity) -> Vec<&Finding> {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .collect()
    }

    /// Get findings filtered by category.
    #[must_use]
    pub fn findings_by_category(&self, category: PatternCategory) -> Vec<&Finding> {
        self.findings
            .iter()
            .filter(|f| f.category == category)
            .collect()
    }

    /// Get scan statistics.
    #[must_use]
    pub const fn stats(&self) -> &ScanStats {
        &self.stats
    }

    /// Get any errors that occurred during scanning.
    #[must_use]
    pub fn errors(&self) -> &[ScanError] {
        &self.errors
    }

    /// Check if scan completed without errors.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.findings.is_empty() && self.errors.is_empty()
    }

    /// Merge another scan output into this one.
    pub fn merge(&mut self, other: Self) {
        self.findings.extend(other.findings);
        self.errors.extend(other.errors);
        self.stats.files_scanned += other.stats.files_scanned;
        self.stats.files_skipped += other.stats.files_skipped;
        self.stats.lines_scanned += other.stats.lines_scanned;
        self.stats.findings_count = self.findings.len();
    }
}
