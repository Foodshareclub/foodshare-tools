//! Scanner-behavior tests: severity filters, exclusions, custom patterns,
//! entropy, file scanning, findings, configuration, callbacks, masking.
//!
//! Fixture note (`t_e8d89df3)`: the secret-shaped strings below are
//! scanner test inputs, not live keys. The hook's security scan skips
//! this file by path (see `fixtures.rs`).

use super::super::*;
use std::io::Write;
use std::sync::Arc;
use tempfile::NamedTempFile;

// =========================================================================
// Severity Filter Tests
// =========================================================================

#[test]
fn test_min_severity_filter() {
    let content = r#"
        AKIAIOSFODNN7EXAMPLE
        console.log("password debug")
    "#;

    let all = SecretScanner::new().scan_str(content, "test.js");
    assert_eq!(all.findings().len(), 2);

    let high_only = SecretScanner::new()
        .min_severity(Severity::High)
        .scan_str(content, "test.js");
    assert_eq!(high_only.findings().len(), 1);
    assert_eq!(high_only.findings()[0].pattern_id, "aws-access-key");
}

// =========================================================================
// Exclusion Tests
// =========================================================================

#[test]
fn test_exclude_pattern() {
    let content = "AKIAIOSFODNN7EXAMPLE # noqa: secrets";

    let without = SecretScanner::new().scan_str(content, "test.env");
    assert!(without.has_secrets());

    let with = SecretScanner::new()
        .exclude_pattern("noqa")
        .scan_str(content, "test.env");
    assert!(!with.has_secrets());
}

#[test]
fn test_allowlist_value() {
    let result = SecretScanner::new()
        .allowlist_value("EXAMPLE")
        .scan_str("AKIAIOSFODNN7EXAMPLE", "test.env");
    assert!(!result.has_secrets());
}

#[test]
fn test_allowlist_fingerprint() {
    let first = SecretScanner::new().scan_str("AKIAIOSFODNN7EXAMPLE", "test.env");
    assert!(first.has_secrets());

    let fingerprint = &first.findings()[0].fingerprint;

    let second = SecretScanner::new()
        .allowlist_fingerprint(fingerprint)
        .scan_str("AKIAIOSFODNN7EXAMPLE", "test.env");
    assert!(!second.has_secrets());
}

#[test]
fn test_disable_pattern() {
    let result = SecretScanner::new()
        .disable_pattern("aws-access-key")
        .scan_str("AKIAIOSFODNN7EXAMPLE", "test.env");
    assert!(!result.has_secrets());
}

// =========================================================================
// Custom Pattern Tests
// =========================================================================

#[test]
fn test_custom_pattern() {
    let result = SecretScanner::new()
        .add_pattern_regex("my-secret", r"MY_SECRET_[A-Z]{10}")
        .scan_str("MY_SECRET_ABCDEFGHIJ", "test.env");
    assert!(result.has_secrets());
    assert_eq!(result.findings()[0].pattern_id, "my-secret");
}

#[test]
fn test_custom_pattern_def() {
    let def = PatternDef {
        id: "custom-token".into(),
        name: "Custom Token".into(),
        pattern: r"CUSTOM_[0-9]{10}".into(),
        severity: Severity::High,
        category: PatternCategory::Custom,
        description: "Custom token format".into(),
        enabled: true,
    };

    let result = SecretScanner::new()
        .add_pattern(def)
        .scan_str("CUSTOM_1234567890", "test.env");
    assert!(result.has_secrets());
    assert_eq!(result.findings()[0].severity, Severity::High);
}

// =========================================================================
// Entropy Detection Tests
// =========================================================================

#[test]
fn test_entropy_detection() {
    let content = "SECRET_KEY=aB3xY9mK2pQwE8rT5nZvL4cG7hJk0MnPq";

    let without = SecretScanner::new().scan_str(content, "test.env");
    assert!(!without.has_secrets());

    let with = SecretScanner::new()
        .with_entropy_detection()
        .scan_str(content, "test.env");
    assert!(with.has_secrets());
    assert_eq!(with.findings()[0].pattern_id, "entropy-detection");
}

#[test]
fn test_entropy_threshold() {
    let content = "KEY=aB3xY9mK2pQwE8rT5nZvL4cG7hJk0MnPq";

    // High threshold should not detect
    let high = SecretScanner::new()
        .with_entropy_detection()
        .entropy_threshold(6.0)
        .scan_str(content, "test.env");
    assert!(!high.has_secrets());

    // Low threshold should detect
    let low = SecretScanner::new()
        .with_entropy_detection()
        .entropy_threshold(3.0)
        .scan_str(content, "test.env");
    assert!(low.has_secrets());
}

// =========================================================================
// File Scanning Tests
// =========================================================================

#[test]
fn test_scan_file() {
    let mut file = NamedTempFile::new().unwrap();
    writeln!(file, "# Config").unwrap();
    writeln!(file, "AWS_KEY=AKIAIOSFODNN7EXAMPLE").unwrap();

    let result = SecretScanner::new().scan_file(file.path());
    assert!(result.has_secrets());
    assert_eq!(result.stats().files_scanned, 1);
}

#[test]
fn test_scan_files_parallel() {
    let mut file1 = NamedTempFile::new().unwrap();
    let mut file2 = NamedTempFile::new().unwrap();

    writeln!(file1, "AKIAIOSFODNN7EXAMPLE").unwrap();
    writeln!(file2, "ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx").unwrap();

    let result =
        SecretScanner::new().scan_files(&[file1.path().to_path_buf(), file2.path().to_path_buf()]);

    assert_eq!(result.findings().len(), 2);
    assert_eq!(result.stats().files_scanned, 2);
}

// =========================================================================
// Finding Tests
// =========================================================================

#[test]
fn test_finding_has_id() {
    let result = SecretScanner::new().scan_str("AKIAIOSFODNN7EXAMPLE", "test.env");
    assert!(result.findings()[0].id.starts_with("SEC-"));
}

#[test]
fn test_finding_has_column() {
    let result = SecretScanner::new().scan_str("KEY=AKIAIOSFODNN7EXAMPLE", "test.env");
    assert!(result.findings()[0].column > 1);
}

#[test]
fn test_findings_by_severity() {
    let content = r#"
        AKIAIOSFODNN7EXAMPLE
        console.log("password debug")
    "#;

    let result = SecretScanner::new().scan_str(content, "test.js");
    assert_eq!(result.findings_by_severity(Severity::Critical).len(), 1);
    assert_eq!(result.findings_by_severity(Severity::Low).len(), 1);
}

// =========================================================================
// Configuration Tests
// =========================================================================

#[test]
fn test_config_serialization() {
    let config = ScannerConfig {
        min_severity: Some(Severity::High),
        exclude_patterns: vec!["noqa".into()],
        ..Default::default()
    };

    let toml = config.to_toml();
    assert!(toml.contains("min_severity"));

    let json = config.to_json();
    assert!(json.contains("min_severity"));
}

#[test]
fn test_config_from_toml() {
    let toml = r#"
        min_severity = "high"
        exclude_patterns = ["noqa"]
    "#;

    let config = ScannerConfig::from_toml(toml).unwrap();
    assert_eq!(config.min_severity, Some(Severity::High));
    assert_eq!(config.exclude_patterns, vec!["noqa"]);
}

// =========================================================================
// Callback Tests
// =========================================================================

#[test]
fn test_on_finding_callback() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let count = Arc::new(AtomicUsize::new(0));
    let count_clone = count.clone();

    let _ = SecretScanner::new()
        .on_finding(move |_| {
            count_clone.fetch_add(1, Ordering::SeqCst);
        })
        .scan_str("AKIAIOSFODNN7EXAMPLE", "test.env");

    assert_eq!(count.load(Ordering::SeqCst), 1);
}

// =========================================================================
// Masking Tests
// =========================================================================

#[test]
fn test_mask_secret_short() {
    assert_eq!(mask_secret("abc"), "***");
}

#[test]
fn test_mask_secret_long() {
    let masked = mask_secret("abcdefghijklmnop");
    assert!(masked.starts_with("abcd"));
    assert!(masked.ends_with("mnop"));
    assert!(masked.contains("..."));
}

#[test]
fn test_mask_secret_boundary() {
    assert_eq!(mask_secret("12345678"), "********");
    assert_eq!(mask_secret("123456789"), "1234...6789");
}
