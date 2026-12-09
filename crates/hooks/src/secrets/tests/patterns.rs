//! Pattern-related tests: the built-in patterns and the scanner's
//! sensitivity to them.
//!
//! Fixture note (t_e8d89df3): the secret-shaped strings below are
//! scanner test inputs, not live keys. The hook's security scan skips
//! this file by path (see `fixtures.rs`).

use super::super::*;
use regex::Regex;
use std::collections::HashSet;

#[test]
fn test_pattern_version() {
    assert!(!PATTERN_VERSION.is_empty());
}

#[test]
fn test_builtin_patterns_count() {
    assert_eq!(BUILTIN_PATTERNS.len(), 20);
}

#[test]
fn test_all_patterns_compile() {
    for def in BUILTIN_PATTERNS.iter() {
        assert!(
            Regex::new(&def.pattern).is_ok(),
            "Pattern '{}' failed to compile",
            def.id
        );
    }
}

#[test]
fn test_pattern_ids_unique() {
    let mut ids = HashSet::new();
    for def in BUILTIN_PATTERNS.iter() {
        assert!(ids.insert(&def.id), "Duplicate pattern ID: {}", def.id);
    }
}

// =========================================================================
// AWS Tests
// =========================================================================

#[test]
fn test_aws_access_key() {
    let result = SecretScanner::new().scan_str("AKIAIOSFODNN7EXAMPLE", "test.env");
    assert!(result.has_secrets());
    assert_eq!(result.findings()[0].pattern_id, "aws-access-key");
    assert_eq!(result.findings()[0].severity, Severity::Critical);
}

#[test]
fn test_aws_access_key_in_context() {
    let result =
        SecretScanner::new().scan_str("AWS_ACCESS_KEY_ID=AKIAIOSFODNN7EXAMPLE", "test.env");
    assert!(result.has_secrets());
}

#[test]
fn test_aws_secret_key() {
    let content = "aws_secret_access_key = wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";
    let result = SecretScanner::new().scan_str(content, "test.env");
    assert!(result.has_secrets());
    assert_eq!(result.findings()[0].pattern_id, "aws-secret-key");
}

// =========================================================================
// GitHub Tests
// =========================================================================

#[test]
fn test_github_token() {
    let result =
        SecretScanner::new().scan_str("ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", "test.env");
    assert!(result.has_secrets());
    assert_eq!(result.findings()[0].pattern_id, "github-token");
}

#[test]
fn test_github_token_variations() {
    for prefix in ["ghp_", "gho_", "ghu_", "ghs_", "ghr_"] {
        let token = format!("{}xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", prefix);
        let result = SecretScanner::new().scan_str(&token, "test.env");
        assert!(result.has_secrets(), "Failed for prefix: {}", prefix);
    }
}

// =========================================================================
// Standard Webhooks Tests
// =========================================================================

#[test]
fn test_standardwebhooks_secret() {
    let result =
        SecretScanner::new().scan_str("whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw", "test.env");
    assert!(result.has_secrets());
    assert_eq!(result.findings()[0].pattern_id, "standardwebhooks-secret");
}

#[test]
fn test_standardwebhooks_secret_in_versioned_context() {
    // The GoTrue and Svix wire format prefixes the secret with its
    // version. The value is still the secret.
    let result = SecretScanner::new().scan_str(
        "HOOK_BEFORE_USER_CREATED_SECRETS=v1,whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw",
        ".env",
    );
    assert!(result.has_secrets());
    assert_eq!(result.findings()[0].pattern_id, "standardwebhooks-secret");
}

#[test]
fn test_standardwebhooks_placeholder_not_matched() {
    // A placeholder is not a secret, and the estate writes these in
    // documentation. A guard that flags them is a guard that gets
    // disabled.
    for placeholder in ["whsec_xxxxx", "whsec_", "whsec_your_secret_here"] {
        let result = SecretScanner::new().scan_str(placeholder, "README.md");
        assert!(
            !result.has_secrets(),
            "Placeholder was reported as a secret: {}",
            placeholder
        );
    }
}

#[test]
fn test_standardwebhooks_prefix_stripping_code_not_matched() {
    // The edge functions strip the prefix off the header. The literal
    // prefix in that code is not a secret.
    let result = SecretScanner::new().scan_str(
        "Deno.env.get(\"BEFORE_USER_CREATED_HOOK_SECRET\")?.replace(\"v1,whsec_\", \"\")",
        "geocoding.ts",
    );
    assert!(!result.has_secrets());
}

// =========================================================================
// Database Tests
// =========================================================================

#[test]
fn test_database_url() {
    let result =
        SecretScanner::new().scan_str("postgres://user:password@localhost:5432/db", "test.env");
    assert!(result.has_secrets());
    assert_eq!(result.findings()[0].pattern_id, "database-url");
}

#[test]
fn test_database_url_no_password() {
    let result = SecretScanner::new().scan_str("postgres://localhost:5432/db", "test.env");
    assert!(!result.has_secrets());
}

// =========================================================================
// Payment Tests
// =========================================================================

#[test]
fn test_stripe_secret_key() {
    let result = SecretScanner::new().scan_str("sk_test_EXAMPLEKEYDONOTUSE12345678", "test.env");
    assert!(result.has_secrets());
    assert_eq!(result.findings()[0].pattern_id, "stripe-secret-key");
    assert_eq!(result.findings()[0].severity, Severity::Critical);
}

#[test]
fn test_stripe_public_key_not_matched() {
    let result = SecretScanner::new().scan_str("pk_live_abc123", "test.env");
    // Public keys don't match the secret key pattern
    let stripe_findings: Vec<_> = result
        .findings()
        .iter()
        .filter(|f| f.pattern_id == "stripe-secret-key")
        .collect();
    assert!(stripe_findings.is_empty());
}
