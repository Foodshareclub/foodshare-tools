//! Legacy-API tests and property tests.

use super::super::*;
use foodshare_core::config::SecretsConfig;
use std::io::Write;
use tempfile::NamedTempFile;

// =========================================================================
// Legacy API Tests
// =========================================================================

#[test]
fn test_legacy_scan_content() {
    let config = SecretsConfig::default();
    let matches = scan_content("AKIAIOSFODNN7EXAMPLE", "test.env", &config);
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].pattern_name, "AWS Access Key");
}

#[test]
fn test_legacy_scan_files_applies_the_repository_patterns() {
    // `scan_files` is the path the hook command takes, and it used to
    // drop the repository's own patterns on the floor: the schema did
    // not accept the key the repositories write, and this function did
    // not apply the key the schema did accept. A repository could
    // declare its extra patterns and get none of them.
    let directory = std::env::temp_dir().join("foodshare-scan-files-patterns");
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("hook.sh");
    std::fs::write(
        &file,
        "HOOK_SECRET=v1,whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw\n",
    )
    .unwrap();

    let config = SecretsConfig {
        additional_patterns: vec![r"HOOK_SECRET=[^[:space:]]+".to_string()],
        ..SecretsConfig::default()
    };
    let matches = scan_files(&[file.clone()], &config);
    assert!(
        matches
            .iter()
            .any(|m| m.pattern_name.contains("Standard Webhooks")),
        "the built-in pattern should still find the secret: {:?}",
        matches
    );

    let config = SecretsConfig {
        additional_patterns: vec![r"HOOK_[A-Z_]+=v[0-9],whsec_[A-Za-z0-9+/=]{32,}".to_string()],
        ..SecretsConfig::default()
    };
    let matches = scan_files(&[file], &config);
    assert!(
        matches.len() >= 1,
        "the repository's own pattern should have been applied: {:?}",
        matches
    );

    std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn test_legacy_scan_file() {
    let mut file = NamedTempFile::new().unwrap();
    writeln!(file, "AKIAIOSFODNN7EXAMPLE").unwrap();

    let config = SecretsConfig::default();
    let matches = scan_file(file.path(), &config).unwrap();
    assert_eq!(matches.len(), 1);
}

// =========================================================================
// Property Tests
// =========================================================================

mod proptests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn fuzz_mask_secret_never_panics(s in ".*") {
            let _ = mask_secret(&s);
        }

        #[test]
        fn fuzz_scanner_never_panics(s in ".*") {
            let _ = SecretScanner::new().scan_str(&s, "test.txt");
        }

        #[test]
        fn fuzz_entropy_never_panics(s in ".*") {
            let _ = shannon_entropy(&s);
        }
    }
}
