//! The ghsync config module — facade.
//!
//! The original `config.rs` was a single 669-line file mixing three
//! concerns; it is now split into:
//!
//! - [`schema`] — the semantic data model: the kanban status table, the
//!   link-comment grammar, the label set, the `RepoConfig` / `ProjConfig`
//!   / `Config` data types. Pure — no I/O.
//! - [`loader`] — TOML I/O: the raw (de)serialization schema, the
//!   `Config` <-> `Raw` mapping, `Config::load` / `save` / `resolve_token`.
//! - [`defaults`] — the default plan: `RepoConfig` / `Config` `Default`
//!   impls and the default state path.
//!
//! This file re-exports everything the old module exported so
//! `crate::config::{...}` keeps working unchanged.

mod defaults;
mod loader;
mod schema;

pub use loader::ConfigError;
pub use schema::{
    card_link_comment, discussion_link_comment, issue_link_comment, issue_state_from_kanban,
    labels_for, parse_card_link, parse_issue_link, parse_link_ref, phase_from_card, repo_label,
    status_from_kanban, Config, IssueRef, IssueState, LinkKind, LinkedIssue, ProjConfig,
    RepoConfig, Status, CARD_FOOTER_PREFIX, CARD_LINK_PREFIX, DEFAULT_FEED_CATEGORY,
    DISCUSSION_LINK_PREFIX, GHSYNC_LABEL,
};
