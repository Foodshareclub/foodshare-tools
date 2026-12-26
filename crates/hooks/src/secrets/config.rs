//! Configuration for the secret scanner.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

use super::constants::{
    CONFIG_API_VERSION, DEFAULT_ENTROPY_MIN_LENGTH, DEFAULT_ENTROPY_THRESHOLD,
    DEFAULT_MAX_LINE_LENGTH,
};
use super::error::{ScanError, ScanResult};
use super::types::{PatternDef, Severity, default_true};

/// Configuration for the secret scanner.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannerConfig {
    /// API version for this config.
    #[serde(default = "default_api_version")]
    pub api_version: u32,

    /// Minimum severity to report.
    #[serde(default)]
    pub min_severity: Option<Severity>,

    /// Patterns to exclude lines (e.g., "noqa", "pragma: allowlist").
    #[serde(default)]
    pub exclude_patterns: Vec<String>,

    /// File patterns to exclude (glob-style).
    #[serde(default)]
    pub exclude_files: Vec<String>,

    /// Allowlisted values (exact match, will not be reported).
    #[serde(default)]
    pub allowlist: Vec<String>,

    /// Allowlisted fingerprints (for suppressing known findings).
    #[serde(default)]
    pub allowlist_fingerprints: HashSet<String>,

    /// Custom pattern definitions.
    #[serde(default)]
    pub custom_patterns: Vec<PatternDef>,

    /// Disabled built-in pattern IDs.
    #[serde(default)]
    pub disabled_patterns: HashSet<String>,

    /// Enable entropy-based detection.
    #[serde(default)]
    pub enable_entropy: bool,

    /// Entropy threshold (default 4.5).
    #[serde(default = "default_entropy_threshold")]
    pub entropy_threshold: f64,

    /// Minimum length for entropy detection (default 20).
    #[serde(default = "default_entropy_min_length")]
    pub entropy_min_length: usize,

    /// Maximum line length for context (default 120).
    #[serde(default = "default_max_line_length")]
    pub max_line_length: usize,

    /// Include line content in findings.
    #[serde(default = "default_true")]
    pub include_line_content: bool,
}

const fn default_api_version() -> u32 {
    CONFIG_API_VERSION
}
const fn default_entropy_threshold() -> f64 {
    DEFAULT_ENTROPY_THRESHOLD
}
const fn default_entropy_min_length() -> usize {
    DEFAULT_ENTROPY_MIN_LENGTH
}
const fn default_max_line_length() -> usize {
    DEFAULT_MAX_LINE_LENGTH
}

impl Default for ScannerConfig {
    fn default() -> Self {
        Self {
            api_version: CONFIG_API_VERSION,
            min_severity: None,
            exclude_patterns: Vec::new(),
            exclude_files: Vec::new(),
            allowlist: Vec::new(),
            allowlist_fingerprints: HashSet::new(),
            custom_patterns: Vec::new(),
            disabled_patterns: HashSet::new(),
            enable_entropy: false,
            entropy_threshold: DEFAULT_ENTROPY_THRESHOLD,
            entropy_min_length: DEFAULT_ENTROPY_MIN_LENGTH,
            max_line_length: DEFAULT_MAX_LINE_LENGTH,
            include_line_content: true,
        }
    }
}

impl ScannerConfig {
    /// Create a new default configuration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Load configuration from a TOML file.
    ///
    /// # Errors
    ///
    /// Returns an error when the check fails or the configuration cannot be parsed.
    pub fn from_toml_file(path: impl AsRef<Path>) -> ScanResult<Self> {
        let content = std::fs::read_to_string(path.as_ref()).map_err(|e| ScanError::FileRead {
            path: path.as_ref().to_path_buf(),
            message: e.to_string(),
        })?;
        Self::from_toml(&content)
    }

    /// Parse configuration from TOML string.
    ///
    /// # Errors
    ///
    /// Returns an error when the check fails or the configuration cannot be parsed.
    pub fn from_toml(content: &str) -> ScanResult<Self> {
        toml::from_str(content).map_err(|e| ScanError::Config {
            message: e.to_string(),
        })
    }

    /// Load configuration from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns an error when the check fails or the configuration cannot be parsed.
    pub fn from_json_file(path: impl AsRef<Path>) -> ScanResult<Self> {
        let content = std::fs::read_to_string(path.as_ref()).map_err(|e| ScanError::FileRead {
            path: path.as_ref().to_path_buf(),
            message: e.to_string(),
        })?;
        Self::from_json(&content)
    }

    /// Parse configuration from JSON string.
    ///
    /// # Errors
    ///
    /// Returns an error when the check fails or the configuration cannot be parsed.
    pub fn from_json(content: &str) -> ScanResult<Self> {
        serde_json::from_str(content).map_err(|e| ScanError::Config {
            message: e.to_string(),
        })
    }

    /// Serialize configuration to TOML.
    #[must_use]
    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    /// Serialize configuration to JSON.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}
