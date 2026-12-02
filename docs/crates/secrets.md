# hooks secrets module layout

The `foodshare-hooks` secret scanner (`crates/hooks/src/secrets/`) replaced
the ~2075-line `secrets.rs` monolith (t_e7d5f7cc). No behavior change: the
public surface (`SecretScanner`, `ScannerConfig`, types, `builtin_patterns`,
the legacy helpers, `print_results`) re-exports through `mod.rs` exactly as it
did from the file, and `foodshare_hooks::secrets::*` keeps working for the
bins.

## Why a directory

The single file mixed nine concerns: versioning constants, error types, the
data shapes (severity/categories/pattern/finding/stats/output), the config
file formats, the hard-coded pattern table plus its compiled cache, entropy
detection, display utilities, the scanner, and the legacy API. Splitting along
those seams keeps every file under 400 lines (max 312 today) and makes a
concern (e.g. "the compiled-pattern cache") a one-file change.

Note on module-naming: the task card named "storage / rotation / verification
/ guards" as the target concerns. A 2075-line secret scanner has no storage
or rotation to split — `storage` was never a concern of this module. The
split follows the file's own concern boundaries instead; `guards` (line
exclusions, file exclusions, allowlists, min-severity, pattern disabling)
live in the scanner shell via the fluent builder, and `verification` (scan
logic, entropy detection, finding construction) lives in `scanner/scan.rs`.

## Files

| File | What it holds | Size |
| --- | --- | --- |
| `mod.rs` | Module docs (from the original file) + re-exports + `#[cfg(test)] mod tests` | 75 |
| `constants.rs` | `PATTERN_VERSION`, `CONFIG_API_VERSION`, the default-threshold constants | 17 |
| `error.rs` | `ScanError` + `ScanResult` | 60 |
| `types.rs` | `Severity`, `PatternCategory`, `PatternDef`, `CompiledPattern`, `Finding`, `ScanStats`, `ScanOutput` | 257 |
| `config.rs` | `ScannerConfig`, its `Default`, `from_toml/json(_file)`, `to_toml/json` | 153 |
| `patterns.rs` | `BUILTIN_PATTERNS`, `builtin_patterns()`, `COMPILED_PATTERNS` | 234 |
| `entropy.rs` | `shannon_entropy`, `is_high_entropy_secret`, `ASSIGNMENT_PATTERN` | 57 |
| `util.rs` | `mask_secret`, `truncate_line` | 36 |
| `scanner/mod.rs` | `SecretScanner` struct, `Default`, fluent builder methods, `config()` | 176 |
| `scanner/scan.rs` | `impl SecretScanner`: `scan_str`, `scan_file`, `scan_files`, `scan_paths` | 312 |
| `legacy.rs` | `SecretMatch`, `LegacyScanStats`, `scan_content*`, `scan_file`, `scan_files*`, `print_results*` | 193 |
| `tests/mod.rs` | Test-suite entry; splits the suite by concern | 5 |
| `tests/patterns.rs` | Pattern/AWS/GitHub/webhook/database/payment tests | 176 |
| `tests/scanner.rs` | Severity/exclusion/custom/entropy/file/finding/config/callback/masking tests | 276 |
| `tests/legacy.rs` | Legacy-API tests + property tests | 97 |

## Rules

- `mod.rs` is the only file that re-exports; everything else is a private
  child module. `types.rs` is the only file that owns data shapes.
- `scanner/mod.rs` owns the `SecretScanner` struct and its fluent builder;
  `scanner/scan.rs` owns the scan implementations. The shell file declares
  `mod scan;` and never `impl`s the scan methods, and `scan.rs` re-opens a
  separate `impl SecretScanner` — multiple impl blocks across the same crate
  are legal and keep each file under the line limit.
- The scanner shell keeps `SecretScanner::config` accessors (including the
  private `config` / `custom_compiled` / `on_finding` fields) visible to
  `scan.rs` through ordinary Rust visibility (sibling modules of the same
  parent). No extra accessors were added.
- `CompiledPattern` is `pub(crate)` and lives in `types.rs`; `patterns.rs`
  and the scanner both use it.
- Tests stay next to the behavior they pin: the suite is split by concern
  (`patterns`, `scanner`, `legacy`) rather than by file so a concern change
  touches a single test file. `mod.rs` re-exports only the test-only internals
  the tests need (`shannon_entropy`, `BUILTIN_PATTERNS`, `mask_secret`), each
  `pub(crate)` and `#[cfg(test)]`-gated so they never leak into the public API.
- The public API is unchanged. Tests only see the crate-internal surface via
  `mod.rs`'s `#[cfg(test)] pub(crate) use` re-exports.
- Never log secret content: `mask_secret` is the only path that renders a
  matched value, and the entropy module never logs.

## Re-exports

`mod.rs` re-exports `PATTERN_VERSION`, `CONFIG_API_VERSION`, `ScanError`,
`ScanResult`, `Severity`, `PatternCategory`, `PatternDef`, `Finding`,
`ScanStats`, `ScanOutput`, `ScannerConfig`, `builtin_patterns`,
`SecretScanner`, `SecretMatch`, `LegacyScanStats`, `scan_content`,
`scan_content_with_entropy`, `scan_file`, `scan_files`, `scan_files_with_stats`,
`print_results`, `print_results_with_stats` — the exact surface `lib.rs`
brings into `foodshare_hooks`.
