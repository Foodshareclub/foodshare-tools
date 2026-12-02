use super::types::{CheckRun, Comment, Discussion, GitHubError, Issue, Milestone, Pull};

/// The GitHub surface ghsync talks to.
///
/// `async_fn_in_trait` is allowed deliberately: this is an internal trait
/// (the crate's own implementations and tests are the only callers), and
/// every implementation returns a `Send` future anyway.
#[allow(async_fn_in_trait)]
pub trait GitHub: Send + Sync {
    /// Create an issue in `repo` (the org from the config).
    async fn create_issue(
        &mut self,
        repo: &str,
        title: &str,
        body: &str,
        labels: &[String],
    ) -> Result<Issue, GitHubError>;
    /// Fetch one issue.
    async fn get_issue(&mut self, repo: &str, number: u32) -> Result<Issue, GitHubError>;
    /// All comments on an issue.
    async fn issue_comments(
        &mut self,
        repo: &str,
        number: u32,
    ) -> Result<Vec<Comment>, GitHubError>;
    /// Create a milestone in `repo`.
    async fn create_milestone(&mut self, repo: &str, title: &str)
    -> Result<Milestone, GitHubError>;
    /// All milestones in `repo` (open and closed).
    async fn list_milestones(&mut self, repo: &str) -> Result<Vec<Milestone>, GitHubError>;
    /// Set the milestone on an issue.
    async fn set_milestone(
        &mut self,
        repo: &str,
        number: u32,
        milestone: u32,
    ) -> Result<(), GitHubError>;
    /// Replace the label set on an issue.
    async fn set_labels(
        &mut self,
        repo: &str,
        number: u32,
        labels: &[String],
    ) -> Result<(), GitHubError>;
    /// Close an issue (never reopen).
    async fn close_issue(&mut self, repo: &str, number: u32) -> Result<(), GitHubError>;
    /// Replace the issue body (e.g. re-appending a link footer a human
    /// stripped).
    async fn set_issue_body(
        &mut self,
        repo: &str,
        number: u32,
        body: &str,
    ) -> Result<(), GitHubError>;
    /// All issues (open and closed) in `repo` carrying `label`, excluding
    /// pull requests.
    async fn issues_labeled(&mut self, repo: &str, label: &str) -> Result<Vec<Issue>, GitHubError>;
    /// Post a comment on an issue.
    async fn comment(&mut self, repo: &str, number: u32, body: &str) -> Result<(), GitHubError>;
    /// Run a GraphQL query; `data` of the response is returned. A
    /// response with `errors` is a [`GitHubError::Graphql`].
    async fn graphql(
        &mut self,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<serde_json::Value, GitHubError>;
    /// The id of the project item for the issue `repo`/`number`, if the
    /// issue is in the project `project_id`.
    async fn project_item_for_issue(
        &mut self,
        project_id: &str,
        repo: &str,
        number: u32,
    ) -> Result<Option<String>, GitHubError>;
    /// Add the issue (by node id) to the project; returns the new item id.
    async fn add_project_item(
        &mut self,
        project_id: &str,
        node_id: &str,
    ) -> Result<String, GitHubError>;
    /// The current value of an item's field: the option name for
    /// single-select fields, the text for text fields; `None` if unset.
    /// (The live query reads the `fieldValues` connection and matches
    /// on the field's node id — see `GHSYNC_FIELD_VALUE_QUERY`.)
    async fn project_field_value(
        &mut self,
        item_id: &str,
        field_id: &str,
    ) -> Result<Option<String>, GitHubError>;
    /// Set an item's field. `value` is the GraphQL field-value input,
    /// e.g. `{"singleSelectOptionId": "…"}` or `{"text": "…"}` (the
    /// live `ProjectV2FieldValue` input object; the input also requires
    /// the project id).
    async fn set_project_field(
        &mut self,
        project_id: &str,
        item_id: &str,
        field_id: &str,
        value: &serde_json::Value,
    ) -> Result<(), GitHubError>;
    /// The login of the authenticated user; a 401 is a `GitHubError::Http`.
    async fn get_user(&mut self) -> Result<String, GitHubError>;
    /// All label names in `repo`.
    async fn list_labels(&mut self, repo: &str) -> Result<Vec<String>, GitHubError>;
    /// Create a label in `repo` (the color is decorative).
    async fn create_label(
        &mut self,
        repo: &str,
        name: &str,
        color: &str,
    ) -> Result<(), GitHubError>;
    /// Whether GitHub Discussions are enabled on `repo` (REST: the
    /// `has_discussions` field of the repo object; GraphQL's
    /// `hasDiscussions` does not exist — live-verified).
    async fn has_discussions(&mut self, repo: &str) -> Result<bool, GitHubError>;
    /// Pull request info (merge state + head sha).
    async fn get_pull(&mut self, repo: &str, number: u32) -> Result<Pull, GitHubError>;
    /// The check runs recorded against a commit.
    async fn check_runs(&mut self, repo: &str, sha: &str) -> Result<Vec<CheckRun>, GitHubError>;
    /// Discussions in `repo`, filtered by category name and/or label name
    /// (both optional).
    async fn list_discussions(
        &mut self,
        repo: &str,
        category: Option<&str>,
        label: Option<&str>,
    ) -> Result<Vec<Discussion>, GitHubError>;
    /// Create a discussion in the named category.
    async fn create_discussion(
        &mut self,
        repo: &str,
        category: &str,
        title: &str,
        body: &str,
    ) -> Result<Discussion, GitHubError>;
    /// Add a comment to a discussion.
    async fn discussion_comment(
        &mut self,
        repo: &str,
        discussion_id: &str,
        body: &str,
    ) -> Result<(), GitHubError>;
    /// Remove a label (by id) from a discussion.
    async fn remove_discussion_label(
        &mut self,
        repo: &str,
        discussion_id: &str,
        label_id: &str,
    ) -> Result<(), GitHubError>;
    /// Whether the repo has labels usable on its discussions (the probe
    /// setup records; the feed/intake steps gate on it). Probes the
    /// repo's labels route — see the implementation for why the
    /// /discussions/labels route cannot be used.
    async fn discussion_labels_supported(&mut self, repo: &str) -> Result<bool, GitHubError>;
}
