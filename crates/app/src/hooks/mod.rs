//! Enterprise-grade Git Hooks for iOS Development
//!
//! This module provides safe, auditable hook operations with:
//! - **Preview mode**: See what will change before modifying files
//! - **Auto-backup**: Stash changes before formatting for safety
//! - **Diff summary**: Show exactly what was modified
//! - **Audit logging**: Track all hook operations
//! - **Recovery**: Easy rollback if something goes wrong
//!
//! ## Module layout
//!
//! Split by concern (no behavior change; the original `hooks.rs` was 1039 lines):
//!
//! - `util.rs` — shared helper (`truncate`).
//! - `safe_format_types.rs` — the safe-format data types: `SafeFormatConfig`
//!   (+ `Default`), `SafeFormatResult`, `FileDiff`.
//! - `safe_format_engine.rs` — the safe-format engine: `SafeFormat` (create,
//!   preview, execute, diff, audit, backup, restore).
//! - `safe_format_summary.rs` — the human-readable format summary printer.
//! - `pre_push_types.rs` — the pre-push guard data types: `PrePushCheck`,
//!   `PrePushCheckResult`, `PrePushConfig` (+ `Default`, `timeout_for`,
//!   `unknown_timeouts`).
//! - `pre_push_checks.rs` — the `lint` / `build` / `test` checks and helpers
//!   (`scheme_of`, `destination_of`, `lint_paths`, the `DEFAULT_*` constants).
//! - `pre_push_runner.rs` — the check runner (`run_pre_push_checks`) and the
//!   pre-push summary printer.
//!
//! All public types keep their existing `fs_app::hooks::` paths via
//! re-exports in this file. Every file stays at or below 400 lines.

mod pre_push_checks;
mod pre_push_runner;
mod pre_push_types;
mod safe_format_engine;
mod safe_format_summary;
mod safe_format_types;
mod util;

pub use pre_push_runner::{print_pre_push_summary, run_pre_push_checks};
pub use pre_push_types::{PrePushCheck, PrePushCheckResult, PrePushConfig};
pub use safe_format_engine::SafeFormat;
pub use safe_format_summary::print_format_summary;
pub use safe_format_types::{FileDiff, SafeFormatConfig, SafeFormatResult};
