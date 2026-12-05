# fs-app

Cross-platform (iOS, Android) commands and utilities for the Foodshare app. This crate powers the `fs-app` CLI and contains platform-specific functionality for iOS (Xcode, Simulator, Swift, IPAs) and Android (Gradle, Emulators, Kotlin, APKs).

## xcodeproj module layout

`crates/app/src/xcodeproj/` is split by concern (no behavior change; the original `xcodeproj.rs` was 1172 lines):

- `types.rs` — shared data types: `PBXObject`, `FileReference`, `BuildFile`, `Target`, `FileType` (+ impl), `AddFileResult`, `GroupReference`.
- `graph.rs` — project-graph concerns: `open`/`parse`, group parsing and navigation (`parse_groups`, `groups`, `find_main_group_id`, `find_group_by_path`).
- `targets.rs` — target concerns: `file_references`, `targets`, `find_target`, `build_files_for_phase`, `swift_files_in_build`, `find_swift_files_on_disk`, `find_missing_files`, `find_broken_references`, `find_duplicate_build_files`, `status`.
- `build.rs` — write concerns: UUID generation, `add_file` and all content-mutating helpers, plus `save`.
- `status.rs` — `ProjectStatus` health-check result type.
- `mod.rs` — the `XcodeProject` struct (fields: `path`, `project_dir`, private `content`/`objects`/`root_object_id`) and re-exports; `fs_app::xcodeproj::XcodeProject` remains the public path.

All files stay at or below 400 lines. Public types keep their existing paths via re-exports in `mod.rs`.

## hooks module layout

`crates/app/src/hooks/` is split by concern (no behavior change; the original `hooks.rs` was 1039 lines):

- `util.rs` — shared helper (`truncate`).
- `safe_format_types.rs` — the safe-format data types: `SafeFormatConfig` (+ `Default`), `SafeFormatResult`, `FileDiff`.
- `safe_format_engine.rs` — the safe-format engine: `SafeFormat` (create, preview, execute, diff, audit, backup, restore).
- `safe_format_summary.rs` — the human-readable format summary printer (`print_format_summary`).
- `pre_push_types.rs` — the pre-push guard data types: `PrePushCheck`, `PrePushCheckResult`, `PrePushConfig` (+ `Default`, `timeout_for`, `unknown_timeouts`).
- `pre_push_checks.rs` — the `lint` / `build` / `test` checks and helpers (`scheme_of`, `destination_of`, `lint_paths`, the `DEFAULT_*` constants, `CheckOutcome`).
- `pre_push_runner.rs` — the check runner (`run_pre_push_checks`) and the pre-push summary printer (`print_pre_push_summary`).
- `mod.rs` — re-exports; every public type keeps its existing `fs_app::hooks::` path.

All files stay at or below 400 lines (largest: `safe_format_engine.rs` at 375). `truncate` is `pub(crate)` — shared between the engine and nothing outside the crate.
