//! Per-command handlers for the `fs-image` CLI.
//!
//! One module per command (detect, metadata, analyze, recommend,
//! `remove_alpha`, resize), plus `shared` for the helpers two of them share.
//! Split out of the original 564-line `main.rs` (no behavior change).

pub mod analyze;
pub mod detect;
pub mod metadata;
pub mod recommend;
pub mod remove_alpha;
pub mod resize;
pub(crate) mod shared;
