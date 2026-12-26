use thiserror::Error;

/// A GitHub issue (not a PR).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// Data structure.
    pub owner: String,
    /// Data structure.
    pub repo: String,
    /// Data structure.
    pub number: u32,
    /// The issue author's login (the intake allow-list decision is
    /// based on it).
    pub author: String,
    /// Data structure.
    pub title: String,
    /// Data structure.
    pub body: String,
    /// GitHub's node id (`GH_ISSUE_…`); the content id for project items.
    pub node_id: String,
    /// `open` or `closed`.
    pub state: String,
    /// Data structure.
    pub labels: Vec<String>,
    /// The issue's milestone title, if one is set.
    pub milestone: Option<String>,
    /// Data structure.
    pub url: String,
}

/// Pull request info (merge state + head sha).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    /// Data structure.
    pub number: u32,
    /// Whether the PR has been merged.
    pub merged: bool,
    /// The head commit's sha (the CI rollup is read against it).
    pub head_sha: String,
    /// Data structure.
    pub url: String,
}

/// One check run against a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRun {
    /// `completed` or `in_progress` (and friends).
    pub status: String,
    /// `None` while running; then `success`, `failure`, `cancelled`, ...
    pub conclusion: Option<String>,
}

/// A milestone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Milestone {
    /// Data structure.
    pub number: u32,
    /// Data structure.
    pub title: String,
    /// Data structure.
    pub open_issues: u32,
    /// Data structure.
    pub closed_issues: u32,
}

/// An issue comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// Data structure.
    pub id: u64,
    /// Data structure.
    pub user: String,
    /// Data structure.
    pub body: String,
    /// Data structure.
    pub created_at: String,
}

/// A label on a discussion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscussionLabel {
    /// Data structure.
    pub id: String,
    /// Data structure.
    pub name: String,
}

/// A discussion. `id` is the GraphQL node id (used by the comment and
/// label mutations); `number` is the human-facing `#n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discussion {
    /// Data structure.
    pub id: String,
    /// Data structure.
    pub number: u32,
    /// Data structure.
    pub title: String,
    /// Data structure.
    pub body: String,
    /// The discussion author's login (the intake allow-list decision
    /// is based on it).
    pub author: String,
    /// Data structure.
    pub labels: Vec<DiscussionLabel>,
    /// Comment bodies, oldest first (used for dedupe + append detection).
    pub comments: Vec<String>,
}

/// Failure of a GitHub operation.
#[derive(Debug, Error)]
pub enum GitHubError {
    #[error("github http {status} for {url}: {message}")]
    /// The GitHub API returned a non-success status.
    Http {
        /// Data structure.
        status: u16,
        /// Data structure.
        url: String,
        /// Data structure.
        message: String,
    },
    #[error("github graphql error for {url}: {message}")]
    /// Data structure.
    /// The GraphQL endpoint returned errors.
    Graphql {
        /// Endpoint URL that returned the errors.
        url: String,
        /// Message returned by the GraphQL endpoint.
        message: String,
    },
    #[error("github io: {0}")]
    /// The HTTP transport failed.
    Io(String),
}
