//! Fixture-exclusion tests (`t_e8d89df3)`: path scope, marker scope, and
//! the composition the hook path applies. The secret-shaped strings here
//! are constructed at runtime from fragments, never written as literals,
//! so this test file itself carries no credential-shaped bytes.

use super::super::*;
use foodshare_core::config::SecretsConfig;

/// An AWS-access-key-format string (AKIA + 16 uppercase alphanumerics),
/// built from fragments rather than written as a literal.
fn aws_format_key(suffix: char) -> String {
    format!("{}{}", "AKIA", suffix.to_string().repeat(16))
}

#[test]
fn test_is_fixture_path() {
    // Path scope: the scanner crate's fixture files.
    assert!(is_fixture_path("crates/hooks/src/secrets/tests/scanner.rs"));
    assert!(is_fixture_path(
        "crates/hooks/src/secrets/tests/patterns.rs"
    ));
    assert!(is_fixture_path("crates/hooks/src/secrets/tests/legacy.rs"));
    assert!(is_fixture_path("crates/hooks/src/secrets/patterns.rs"));
    assert!(is_fixture_path("crates/hooks/src/secrets/types.rs"));
    // Absolute paths resolve too: they contain the suffix.
    assert!(is_fixture_path(
        "/repo/crates/hooks/src/secrets/tests/scanner.rs"
    ));
    // Everything else is not a fixture, including the scanner's own
    // non-fixture modules.
    assert!(!is_fixture_path("crates/hooks/src/secrets/scanner/scan.rs"));
    assert!(!is_fixture_path("crates/hooks/src/secrets/legacy.rs"));
    assert!(!is_fixture_path("crates/hooks/src/secrets/config.rs"));
    assert!(!is_fixture_path("src/lib.rs"));
    // The tests/ scope requires the separator: a file merely starting
    // with "tests" is not under tests/.
    assert!(!is_fixture_path("crates/hooks/src/secrets/tests-guide.md"));
}

#[test]
fn test_is_fixture_line() {
    // Marker scope: every marker declares the line a fixture, in any case.
    assert!(is_fixture_line("let k = \"x\"; // fake"));
    assert!(is_fixture_line("KEY = *** // EXAMPLE"));
    assert!(is_fixture_line("// PLACEHOLDER value"));
    assert!(is_fixture_line("token = \"x\" # redacted"));
    assert!(is_fixture_line("let dummy = 1;"));
    assert!(is_fixture_line("ExAmPle: not a real key"));
    // Unmarked lines are never exempt by marker.
    assert!(!is_fixture_line("let k = \"x\";"));
    assert!(!is_fixture_line("const REAL: &str = \"secret-shaped\";"));
}

#[test]
fn test_hook_path_excludes_fixtures_but_not_real_content() {
    // The composition the hook uses: fixture-path files are skipped by
    // path, fixture-marked lines are skipped anywhere, and an unmarked
    // secret-shaped line in an ordinary file is still reported.
    let directory = std::env::temp_dir().join("foodshare-fixture-exclusions");
    let fixture_dir = directory.join("crates/hooks/src/secrets/tests");
    std::fs::create_dir_all(&fixture_dir).unwrap();

    let key = aws_format_key('Z');

    // Fixture-path file: unmarked fixture content.
    let fixture_file = fixture_dir.join("scanner.rs");
    std::fs::write(&fixture_file, format!("let key = \"{key}\";\n")).unwrap();

    // Ordinary file, fixture-marked line.
    let marked_file = directory.join("notes.md");
    std::fs::write(&marked_file, format!("example (fake): {key}\n")).unwrap();

    // Ordinary file, unmarked secret-shaped line: must still be found.
    let real_file = directory.join("config.txt");
    std::fs::write(&real_file, format!("AWS_ACCESS_KEY_ID={key}\n")).unwrap();

    let config = SecretsConfig::default();
    let matches = scan_files_with_fixture_exclusions(
        &[fixture_file.clone(), marked_file.clone(), real_file.clone()],
        &config,
    );

    assert_eq!(
        matches.len(),
        1,
        "only the unmarked, non-fixture line should be reported: {matches:?}"
    );
    assert_eq!(matches[0].file, real_file.to_string_lossy());
    assert_eq!(matches[0].pattern_name, "AWS Access Key");

    std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn test_pure_primitives_keep_their_semantics() {
    // The fixture exclusions live in the hook path only. The pure
    // primitives must still report content at a fixture path: that is
    // what the legacy tests (canonical documentation example key) rely
    // on, and what keeps the library's scanning honest for every other
    // consumer of the crate.
    let directory = std::env::temp_dir().join("foodshare-fixture-pure");
    let fixture_dir = directory.join("crates/hooks/src/secrets/tests");
    std::fs::create_dir_all(&fixture_dir).unwrap();

    let file = fixture_dir.join("scanner.rs");
    std::fs::write(&file, format!("let key = \"{}\";\n", aws_format_key('Z'))).unwrap();

    let config = SecretsConfig::default();
    let pure = scan_files(std::slice::from_ref(&file), &config);
    assert_eq!(pure.len(), 1, "the pure scan must still report: {pure:?}");

    let hooked = scan_files_with_fixture_exclusions(&[file], &config);
    assert!(
        hooked.is_empty(),
        "the hook path must skip the fixture: {hooked:?}"
    );

    std::fs::remove_dir_all(&directory).ok();
}
