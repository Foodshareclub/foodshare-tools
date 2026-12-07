//! `ghsync setup`: idempotent org provisioning (plan T8).
//!
//! Every step is find-or-create, so a second run performs zero writes.
//! Steps: (1) verify the token; (2) per-repo labels; (3) the org Project
//! v2 board; (4) the project's fields and single-select options,
//! recording their ids; (5) per-repo default milestones; (6) discussions
//! state report + feed-category verification; (7) project grid views.
//! The CLI then writes the discovered ids back into the config
//! (`apply_report_to_config` + `Config::save`), preserving every key.
//!
//! The live run needs the org token (T0); the unit tests drive this
//! module through the fake with queued GraphQL responses, and the
//! GraphQL strings are snapshot-pinned in `github.rs`.
//!
//! This file is the facade: it re-exports everything the old
//! single-module file exposed so `crate::setup::{...}` keeps working
//! unchanged.

mod apply;
mod helpers;
mod run;
mod types;

pub use apply::apply_report_to_config;
pub use run::run_setup;
pub use types::{PROJECT_TITLE, SetupError, SetupReport, VIEW_BOARD, VIEW_PHASES};
