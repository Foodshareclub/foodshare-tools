//! The ghsync push module — facade.
//!
//! The original `push.rs` was a single 630-line file mixing three
//! concerns; it is now split into:
//!
//! - [`report`] — the reporting vocabulary shared by both halves: the
//!   `PushReport` / `ProjectReport` roll-up types and the `Gesture` /
//!   `Drift` / `FieldWrite` record structs. Pure data — no I/O.
//! - [`issues`] — part 1: card → issue projection (issue create/verify,
//!   footer restoration, labels, milestone, state gestures).
//! - [`project`] — part 2: the org Project v2 fields (Status / Assignee /
//!   Phase), the cursor, and `normalize_value`.
//!
//! This file re-exports everything the old module exported so
//! `crate::push::{...}` keeps working unchanged.

mod issues;
mod project;
mod report;

pub use issues::{CLOSED_REASON, FOOTER_NOTE, REOPEN_REASON, push_issues};
pub use project::{Cursor, normalize_value, push_project_fields};
pub use report::{Drift, FieldWrite, Gesture, ProjectReport, PushReport};
