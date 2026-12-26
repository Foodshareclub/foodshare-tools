//! The secret scanner: shell (struct, builder methods) and the `scan`
//! submodule with the scan implementations.

mod scan;

use regex::Regex;
use std::sync::Arc;

use super::config::ScannerConfig;
use super::types::{CompiledPattern, Finding, PatternCategory, PatternDef, Severity};

/// Callback invoked for every finding as it is discovered.
pub(super) type FindingCallback = Arc<dyn Fn(&Finding) + Send + Sync>;

/// Enterprise-grade secret scanner with fluent API.
///
/// # Example
///
/// ```
/// use foodshare_hooks::{SecretScanner, Severity};
///
/// let result = SecretScanner::new()
///     .min_severity(Severity::High)
///     .exclude_pattern("noqa")
///     .scan_str("AWS_KEY=AKIAIOSFODNN7EXAMPLE", "config.env");
///
/// assert!(result.has_secrets());
/// ```
#[derive(Clone)]
pub struct SecretScanner {
    config: ScannerConfig,
    custom_compiled: Vec<Arc<CompiledPattern>>,
    on_finding: Option<FindingCallback>,
    /// Skip lines that declare fixture status; see `exclude_fixture_lines`.
    skip_fixture_lines: bool,
}

impl Default for SecretScanner {
    fn default() -> Self {
        Self::new()
    }
}

impl SecretScanner {
    /// Create a new scanner with default configuration.
    #[must_use]
    pub fn new() -> Self {
        Self {
            config: ScannerConfig::default(),
            custom_compiled: Vec::new(),
            on_finding: None,
            skip_fixture_lines: false,
        }
    }

    /// Create a scanner from configuration.
    #[must_use]
    pub fn from_config(config: ScannerConfig) -> Self {
        let custom_compiled: Vec<_> = config
            .custom_patterns
            .iter()
            .filter_map(|def| {
                Regex::new(&def.pattern).ok().map(|regex| {
                    Arc::new(CompiledPattern {
                        def: def.clone(),
                        regex,
                    })
                })
            })
            .collect();

        Self {
            config,
            custom_compiled,
            on_finding: None,
            skip_fixture_lines: false,
        }
    }

    /// Set minimum severity to report.
    #[must_use]
    pub const fn min_severity(mut self, severity: Severity) -> Self {
        self.config.min_severity = Some(severity);
        self
    }

    /// Add a pattern to exclude lines containing this text.
    #[must_use]
    pub fn exclude_pattern(mut self, pattern: impl Into<String>) -> Self {
        self.config.exclude_patterns.push(pattern.into());
        self
    }

    /// Add a file pattern to exclude.
    #[must_use]
    pub fn exclude_file(mut self, pattern: impl Into<String>) -> Self {
        self.config.exclude_files.push(pattern.into());
        self
    }

    /// Skip lines that carry an estate fixture marker (the marker scope
    /// of the hook's fixture exclusions, `t_e8d89df3`).
    ///
    /// The markers are `fixtures::FIXTURE_LINE_MARKERS`: fake, dummy,
    /// example, placeholder, redacted, matched case-insensitively. A
    /// line that declares itself a fixture is a fixture by the estate's
    /// fingerprint-only credential convention.
    ///
    /// Opt-in: the scan primitives keep their pure semantics by default,
    /// so the library's own tests still see the canonical documentation
    /// example keys they assert on. The hook path enables this via
    /// `legacy::scan_files_with_fixture_exclusions`.
    #[must_use]
    pub const fn exclude_fixture_lines(mut self) -> Self {
        self.skip_fixture_lines = true;
        self
    }

    /// Add a value to the allowlist (will not be reported).
    #[must_use]
    pub fn allowlist_value(mut self, value: impl Into<String>) -> Self {
        self.config.allowlist.push(value.into());
        self
    }

    /// Add a fingerprint to suppress.
    #[must_use]
    pub fn allowlist_fingerprint(mut self, fingerprint: impl Into<String>) -> Self {
        self.config
            .allowlist_fingerprints
            .insert(fingerprint.into());
        self
    }

    /// Disable a built-in pattern by ID.
    #[must_use]
    pub fn disable_pattern(mut self, pattern_id: impl Into<String>) -> Self {
        self.config.disabled_patterns.insert(pattern_id.into());
        self
    }

    /// Add a custom pattern.
    #[must_use]
    pub fn add_pattern(mut self, def: PatternDef) -> Self {
        if let Ok(regex) = Regex::new(&def.pattern) {
            self.custom_compiled.push(Arc::new(CompiledPattern {
                def: def.clone(),
                regex,
            }));
            self.config.custom_patterns.push(def);
        }
        self
    }

    /// Add a custom pattern from regex string.
    #[must_use]
    pub fn add_pattern_regex(self, id: impl Into<String>, pattern: impl Into<String>) -> Self {
        let id = id.into();
        let pattern_str = pattern.into();
        self.add_pattern(PatternDef {
            id: id.clone(),
            name: id,
            pattern: pattern_str,
            severity: Severity::Medium,
            category: PatternCategory::Custom,
            description: String::new(),
            enabled: true,
        })
    }

    /// Enable entropy-based detection.
    #[must_use]
    pub const fn with_entropy_detection(mut self) -> Self {
        self.config.enable_entropy = true;
        self
    }

    /// Set entropy threshold.
    #[must_use]
    pub const fn entropy_threshold(mut self, threshold: f64) -> Self {
        self.config.entropy_threshold = threshold;
        self
    }

    /// Set callback for each finding (for logging/metrics).
    #[must_use]
    pub fn on_finding<F>(mut self, callback: F) -> Self
    where
        F: Fn(&Finding) + Send + Sync + 'static,
    {
        self.on_finding = Some(Arc::new(callback));
        self
    }

    /// Get the current configuration.
    #[must_use]
    pub const fn config(&self) -> &ScannerConfig {
        &self.config
    }
}
