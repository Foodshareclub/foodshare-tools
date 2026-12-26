// ---------- pure path builders (snapshot-tested) ----------

/// `/repos/{org}/{repo}`
#[must_use]
pub fn path_repo(org: &str, repo: &str) -> String {
    format!("/repos/{org}/{repo}")
}

/// `/repos/{org}/{repo}/issues`
#[must_use]
pub fn path_issues(org: &str, repo: &str) -> String {
    format!("/repos/{org}/{repo}/issues")
}

/// `/repos/{org}/{repo}/issues/{n}`
#[must_use]
pub fn path_issue(org: &str, repo: &str, number: u32) -> String {
    format!("/repos/{org}/{repo}/issues/{number}")
}

/// `/repos/{org}/{repo}/issues/{n}/comments?per_page=100&page={p}`
#[must_use]
pub fn path_issue_comments(org: &str, repo: &str, number: u32, page: u32) -> String {
    format!("/repos/{org}/{repo}/issues/{number}/comments?per_page=100&page={page}")
}

/// `/repos/{org}/{repo}/milestones?state=all&per_page=100`
#[must_use]
pub fn path_milestones(org: &str, repo: &str) -> String {
    format!("/repos/{org}/{repo}/milestones?state=all&per_page=100")
}

/// `/repos/{org}/{repo}/issues?labels={label}&state=all&per_page=100&page={p}`
#[must_use]
pub fn path_issues_labeled(org: &str, repo: &str, label: &str, page: u32) -> String {
    format!("/repos/{org}/{repo}/issues?labels={label}&state=all&per_page=100&page={page}")
}

/// A single pull request.
#[must_use]
pub fn path_pull(org: &str, repo: &str, number: u32) -> String {
    format!("/repos/{org}/{repo}/pulls/{number}")
}

/// The check runs against a commit.
#[must_use]
pub fn path_check_runs(org: &str, repo: &str, sha: &str) -> String {
    format!("/repos/{org}/{repo}/commits/{sha}/check-runs?per_page=100")
}

/// `/repos/{org}/{repo}/labels`
#[must_use]
pub fn path_labels(org: &str, repo: &str) -> String {
    format!("/repos/{org}/{repo}/labels")
}

/// The GraphQL endpoint.
#[must_use]
pub fn path_graphql(api: &str) -> String {
    format!("{api}/graphql")
}
