//! Fixture exclusions for the hook scan.
//!
//! The secret-scanner crate's own test files and pattern-definition
//! modules carry secret-shaped strings by construction: canonical
//! documentation example keys, truncated tokens, placeholder values. The
//! built-in patterns match them, and the pre-commit hook refused a
//! formatting-only commit over them: 23 findings, every one a fixture
//! (`t_e8d89df3`).
//!
//! The hook chain's shell fallback already skipped pattern-definition
//! files (`case "$f" in *.yml|*.yaml) continue`: they "contain pattern
//! definitions, not real secrets"). The Rust binary had no equivalent.
//! This module is that equivalent, in two scopes:
//!
//! - **Path scope** ([`FIXTURE_PATH_SUFFIXES`]): the scanner crate's
//!   fixture files are skipped wholesale. They are test inputs and
//!   pattern definitions, not secrets; reviewers watch them by
//!   definition.
//! - **Marker scope** ([`FIXTURE_LINE_MARKERS`]): a line that declares
//!   itself fake, dummy, example, placeholder, or redacted is a fixture
//!   by the estate's fingerprint-only credential convention: live
//!   credential values are never written into marked fixture content,
//!   and the hook skips such lines in any file.
//!
//! Both scopes are narrow on purpose. Content that is neither at a
//! fixture path nor fixture-marked is scanned exactly as before; the
//! exclusions do not reach non-fixture content.
//!
//! The hook path applies them via
//! `legacy::scan_files_with_fixture_exclusions`. The pure scan
//! primitives (`scan_files`, `scan_file`, `scan_content`, `scan_str`)
//! keep their semantics: they still report the canonical documentation
//! example keys, which is what the library's own tests assert.

/// Path suffixes that mark a file as a secret-scanner fixture.
///
/// Matched as substrings of the scan path, the same semantics the
/// scanner's file exclusions use, so both repo-relative staged paths and
/// absolute paths resolve. Suffixes, not globs: the hook passes paths
/// through, and a suffix has no shell to misinterpret it.
pub const FIXTURE_PATH_SUFFIXES: &[&str] = &[
    // The scanner's own test inputs: `scan_str` fixture content,
    // including the canonical AWS documentation example key.
    "crates/hooks/src/secrets/tests/",
    // The pattern-definition modules: regex literals and data shapes.
    "crates/hooks/src/secrets/patterns.rs",
    "crates/hooks/src/secrets/types.rs",
];

/// Markers that declare a line's secret-shaped content as a fixture.
///
/// Matched case-insensitively as substrings of the line. A line carrying
/// one of these declares itself a fixture, and the hook skips it.
pub const FIXTURE_LINE_MARKERS: &[&str] = &["fake", "dummy", "example", "placeholder", "redacted"];

/// Whether `path` names a secret-scanner fixture file (path scope).
///
/// Substring match against [`FIXTURE_PATH_SUFFIXES`], consistent with
/// the scanner's file-exclusion semantics so hook reporting and scanner
/// skipping always agree.
#[must_use]
pub fn is_fixture_path(path: &str) -> bool {
    FIXTURE_PATH_SUFFIXES
        .iter()
        .any(|suffix| path.contains(suffix))
}

/// Whether `line` carries a fixture marker (marker scope).
///
/// Case-insensitive substring match against [`FIXTURE_LINE_MARKERS`].
#[must_use]
pub fn is_fixture_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    FIXTURE_LINE_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
}
