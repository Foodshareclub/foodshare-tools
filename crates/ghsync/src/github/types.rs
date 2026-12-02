use thiserror::Error;

/// A GitHub issue (not a PR).
#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub owner: String,
    pub repo: String,
    pub number: u32,
    /// The issue author's login (the intake allow-list decision is
    /// based on it).
    pub author: String,
    pub title: String,
    pub body: String,
    /// GitHub's node id (`GH_ISSUE_…`); the content id for project items.
    pub node_id: String,
    /// `open` or `closed`.
    pub state: String,
    pub labels: Vec<String>,
    /// The issue's milestone title, if one is set.
    pub milestone: Option<String>,
    pub url: String,
}

/// Pull request info (merge state + head sha).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    pub number: u32,
    /// Whether the PR has been merged.
    pub merged: bool,
    /// The head commit's sha (the CI rollup is read against it).
    pub head_sha: String,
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
#[derive(Debug, Clone, PartialEq)]
pub struct Milestone {
    pub number: u32,
    pub title: String,
    pub open_issues: u32,
    pub closed_issues: u32,
}

/// An issue comment.
#[derive(Debug, Clone, PartialEq)]
pub struct Comment {
    pub id: u64,
    pub user: String,
    pub body: String,
    pub created_at: String,
}

/// A label on a discussion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscussionLabel {
    pub id: String,
    pub name: String,
}

/// A discussion. `id` is the GraphQL node id (used by the comment and
/// label mutations); `number` is the human-facing `#n`.
#[derive(Debug, Clone, PartialEq)]
pub struct Discussion {
    pub id: String,
    pub number: u32,
    pub title: String,
    pub body: String,
    /// The discussion author's login (the intake allow-list decision
    /// is based on it).
    pub author: String,
    pub labels: Vec<DiscussionLabel>,
    /// Comment bodies, oldest first (used for dedupe + append detection).
    pub comments: Vec<String>,
}

/// Failure of a GitHub operation.
#[derive(Debug, Error)]
pub enum GitHubError {
    #[error("github http {status} for {url}: {message}")]
    Http {
        status: u16,
        url: String,
        message: String,
    },
    #[error("github graphql error for {url}: {message}")]
    Graphql { url: String, message: String },
    #[error("github io: {0}")]
    Io(String),
}
