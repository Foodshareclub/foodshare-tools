//! Legacy API compatibility: backwards-compatible scan helpers and printing.

use foodshare_core::config::SecretsConfig;
use foodshare_core::error::exit_codes;
use owo_colors::OwoColorize;
use std::path::{Path, PathBuf};

use super::scanner::SecretScanner;
use super::types::{Finding, ScanStats, Severity};

/// Legacy: A detected secret match (for backwards compatibility).
#[derive(Debug, Clone)]
pub struct SecretMatch {
    /// File path where secret was found.
    pub file: String,
    /// Line number (1-indexed).
    pub line: usize,
    /// Name of the pattern that matched.
    pub pattern_name: String,
    /// Masked version of the matched text.
    pub matched_text: String,
    /// Severity level.
    pub severity: Severity,
    /// Line content (for context).
    pub line_content: Option<String>,
}

impl From<Finding> for SecretMatch {
    fn from(f: Finding) -> Self {
        Self {
            file: f.file,
            line: f.line,
            pattern_name: f.pattern_name,
            matched_text: f.masked_value,
            severity: f.severity,
            line_content: f.line_content,
        }
    }
}

/// Legacy: Statistics from a scan operation (backwards compatibility alias).
pub type LegacyScanStats = ScanStats;

/// Legacy: Scan content string for secrets.
pub fn scan_content(content: &str, file_name: &str, config: &SecretsConfig) -> Vec<SecretMatch> {
    let scanner = SecretScanner::new();
    let mut scanner = scanner;

    for pattern in &config.exclude_patterns {
        scanner = scanner.exclude_pattern(pattern);
    }
    for file in &config.exclude_files {
        scanner = scanner.exclude_file(file);
    }
    for pattern in &config.additional_patterns {
        scanner = scanner.add_pattern_regex(format!("custom-{}", pattern.len()), pattern);
    }

    scanner
        .scan_str(content, file_name)
        .findings
        .into_iter()
        .map(SecretMatch::from)
        .collect()
}

/// Legacy: Scan content with entropy detection.
pub fn scan_content_with_entropy(
    content: &str,
    file_name: &str,
    config: &SecretsConfig,
) -> Vec<SecretMatch> {
    let scanner = SecretScanner::new().with_entropy_detection();
    let mut scanner = scanner;

    for pattern in &config.exclude_patterns {
        scanner = scanner.exclude_pattern(pattern);
    }
    for file in &config.exclude_files {
        scanner = scanner.exclude_file(file);
    }
    for pattern in &config.additional_patterns {
        scanner = scanner.add_pattern_regex(format!("custom-{}", pattern.len()), pattern);
    }

    scanner
        .scan_str(content, file_name)
        .findings
        .into_iter()
        .map(SecretMatch::from)
        .collect()
}

/// Legacy: Scan a file for secrets.
///
/// # Errors
///
/// Returns an error when the check fails or the configuration cannot be parsed.
pub fn scan_file(path: &Path, config: &SecretsConfig) -> anyhow::Result<Vec<SecretMatch>> {
    let file_str = path.to_string_lossy();

    if config.exclude_files.iter().any(|e| file_str.contains(e)) {
        return Ok(Vec::new());
    }

    let content = std::fs::read_to_string(path)?;
    Ok(scan_content(&content, &file_str, config))
}

/// Legacy: Scan multiple files in parallel.
#[must_use]
pub fn scan_files(paths: &[PathBuf], config: &SecretsConfig) -> Vec<SecretMatch> {
    scan_files_with_stats(paths, config).0
}

/// Legacy: Scan files and return statistics.
pub fn scan_files_with_stats(
    paths: &[PathBuf],
    config: &SecretsConfig,
) -> (Vec<SecretMatch>, ScanStats) {
    let scanner = SecretScanner::new();
    let mut scanner = scanner;

    for pattern in &config.exclude_patterns {
        scanner = scanner.exclude_pattern(pattern);
    }
    for file in &config.exclude_files {
        scanner = scanner.exclude_file(file);
    }
    // The repository's own patterns. This function is what the hook command
    // calls, so before this line a repository that declared extra patterns
    // had a configuration that was read, written down, and then ignored.
    // The sibling `scan_content` has always applied them, which is why the
    // two disagreed.
    for pattern in &config.additional_patterns {
        scanner = scanner.add_pattern_regex(format!("custom-{}", pattern.len()), pattern);
    }

    let output = scanner.scan_files(paths);

    let matches: Vec<SecretMatch> = output.findings.into_iter().map(SecretMatch::from).collect();

    let mut stats = output.stats;
    stats.findings_count = matches.len();

    (matches, stats)
}

/// Scan files with the estate's fixture exclusions applied on top of the
/// repository config. This is the hook path (`lefthook-rs security`).
///
/// It composes what the hook chain's shell fallback has always done,
/// skip pattern-definition files, with the estate's fingerprint-only
/// credential convention: a line that declares itself
/// fake/dummy/example/placeholder/redacted is a fixture, not a leak.
/// Fixture paths (the secret-scanner crate's own test files and
/// pattern-definition modules, see `super::fixtures`) are skipped
/// wholesale; every other file is scanned as before, minus fixture-marked
/// lines.
///
/// The pure primitives above keep their semantics: they still report the
/// canonical documentation example keys, which is what the library's own
/// tests assert.
pub fn scan_files_with_fixture_exclusions(
    paths: &[PathBuf],
    config: &SecretsConfig,
) -> Vec<SecretMatch> {
    let scanner = SecretScanner::new();
    let mut scanner = scanner;

    for pattern in &config.exclude_patterns {
        scanner = scanner.exclude_pattern(pattern);
    }
    for file in &config.exclude_files {
        scanner = scanner.exclude_file(file);
    }
    for pattern in &config.additional_patterns {
        scanner = scanner.add_pattern_regex(format!("custom-{}", pattern.len()), pattern);
    }

    // Fixture exclusions (t_e8d89df3), both scopes narrow on purpose:
    // content that is neither at a fixture path nor fixture-marked is
    // scanned exactly as before.
    for suffix in super::fixtures::FIXTURE_PATH_SUFFIXES {
        scanner = scanner.exclude_file(*suffix);
    }
    scanner = scanner.exclude_fixture_lines();

    let output = scanner.scan_files(paths);
    output.findings.into_iter().map(SecretMatch::from).collect()
}

/// Legacy: Print scan results.
#[must_use]
pub fn print_results(matches: &[SecretMatch]) -> i32 {
    print_results_with_stats(matches, None)
}

/// Legacy: Print scan results with statistics.
#[must_use]
pub fn print_results_with_stats(matches: &[SecretMatch], stats: Option<&ScanStats>) -> i32 {
    if let Some(s) = stats {
        eprintln!(
            "{} Scanned {} files ({} lines) in {}ms",
            "INFO".cyan(),
            s.files_scanned,
            s.lines_scanned,
            s.duration_ms
        );
    }

    if matches.is_empty() {
        println!("{} No secrets detected", "OK".green());
        return exit_codes::SUCCESS;
    }

    eprintln!(
        "{} Found {} potential secret(s):",
        "ERROR".red(),
        matches.len()
    );
    eprintln!();
    for m in matches {
        let severity_str = match m.severity {
            Severity::Critical => "CRITICAL".red().bold().to_string(),
            Severity::High => "HIGH".red().bold().to_string(),
            Severity::Medium => "MEDIUM".yellow().to_string(),
            Severity::Low => "LOW".dimmed().to_string(),
        };

        eprintln!("  [{}] {} (line {})", severity_str, m.file, m.line);
        eprintln!("    Pattern: {}", m.pattern_name.cyan());
        eprintln!("    Match: {}", m.matched_text.dimmed());

        if let Some(ref content) = m.line_content {
            eprintln!("    Line: {}", content.dimmed());
        }
        eprintln!();
    }

    // A secret that was found is a security failure, not a general one.
    // A pipeline that can tell the two apart can treat them differently.
    exit_codes::SECURITY_ERROR
}
