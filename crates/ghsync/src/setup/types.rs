//! The report and error types, and the names the CLI reads back.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::github::GitHubError;

/// Title used when creating the project.
pub const PROJECT_TITLE: &str = "Foodshare Board";
/// The grid view covering the whole board, grouped by Status.
pub const VIEW_BOARD: &str = "Board";
/// The grid view grouped by Phase.
pub const VIEW_PHASES: &str = "Phases";

/// A setup failure.
#[derive(Debug, Error)]
pub enum SetupError {
    /// The token was rejected (HTTP 401) — the PAT is missing or wrong.
    #[error(
        "ghsync: token rejected by GitHub (HTTP {status}): {message} — check the PAT in the config"
    )]
    /// Data structure.
    Auth {
        /// HTTP status returned by the API.
        status: u16,
        /// Error message returned by the API.
        message: String,
    },
    /// The configured feed category does not exist among the repo's
    /// pre-existing discussion categories (categories cannot be created
    /// via API — live-verified).
    #[error(
        "ghsync: repo {repo}: discussion category {wanted:?} not found — available: {available:?} (set `feed_category` on this repo's [[repos]] entry to one of them)"
    )]
    FeedCategory {
        /// Data structure.
        repo: String,
        /// Data structure.
        wanted: String,
        /// Data structure.
        available: Vec<String>,
    },
    /// A required config section is missing.
    #[error("ghsync: {0}")]
    Config(String),
    #[error(transparent)]
    /// The GitHub call failed.
    GitHub(#[from] GitHubError),
}

/// What setup found/created; the ids are written back into the config.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupReport {
    /// The GitHub login the token authenticated as.
    pub user: String,
    /// (repo, labels created) per repo, in config order.
    pub labels_created: Vec<(String, u32)>,
    /// The project's GraphQL node id (e.g. `PV1_…`).
    pub project_id: String,
    /// True when the project itself was created this run.
    pub project_created: bool,
    /// The Status field id.
    pub status_field: String,
    /// The Assignee field id.
    pub assignee_field: String,
    /// The Phase field id.
    pub phase_field: String,
    /// Status option label -> option id.
    pub status_option_ids: BTreeMap<String, String>,
    /// Phase option label -> option id.
    pub phase_option_ids: BTreeMap<String, String>,
    /// (repo, milestones created) per repo, in config order.
    pub milestones_created: Vec<(String, u32)>,
    /// (repo, human-readable state line) per repo, in config order.
    pub discussions: Vec<(String, String)>,
    /// (repo, discussions enabled, labels supported) per repo, in config
    /// order — written back into the config by the CLI.
    pub discussion_flags: Vec<(String, bool, bool)>,
    /// Names of the views created this run.
    pub views_created: Vec<String>,
}
