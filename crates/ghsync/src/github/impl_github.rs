//! The `impl GitHub for RealGitHub` seam: thin delegates into the
//! per-concern inherent methods (issue ops / graphql / repo probes /
//! discussions). The trait is implemented exactly once here, so the
//! concern split lives in the per-concern files — no logic lives here.

use super::client::RealGitHub;
use super::github_trait::GitHub;
use super::types::{CheckRun, Comment, Discussion, GitHubError, Issue, Milestone, Pull};

impl GitHub for RealGitHub {
    async fn create_issue(
        &mut self,
        repo: &str,
        title: &str,
        body: &str,
        labels: &[String],
    ) -> Result<Issue, GitHubError> {
        Self::create_issue(self, repo, title, body, labels).await
    }

    async fn get_issue(&mut self, repo: &str, number: u32) -> Result<Issue, GitHubError> {
        Self::get_issue(self, repo, number).await
    }

    async fn issue_comments(
        &mut self,
        repo: &str,
        number: u32,
    ) -> Result<Vec<Comment>, GitHubError> {
        Self::issue_comments(self, repo, number).await
    }

    async fn create_milestone(
        &mut self,
        repo: &str,
        title: &str,
    ) -> Result<Milestone, GitHubError> {
        Self::create_milestone(self, repo, title).await
    }

    async fn list_milestones(&mut self, repo: &str) -> Result<Vec<Milestone>, GitHubError> {
        Self::list_milestones(self, repo).await
    }

    async fn set_milestone(
        &mut self,
        repo: &str,
        number: u32,
        milestone: u32,
    ) -> Result<(), GitHubError> {
        Self::set_milestone(self, repo, number, milestone).await
    }

    async fn set_labels(
        &mut self,
        repo: &str,
        number: u32,
        labels: &[String],
    ) -> Result<(), GitHubError> {
        Self::set_labels(self, repo, number, labels).await
    }

    async fn close_issue(&mut self, repo: &str, number: u32) -> Result<(), GitHubError> {
        Self::close_issue(self, repo, number).await
    }

    async fn set_issue_body(
        &mut self,
        repo: &str,
        number: u32,
        body: &str,
    ) -> Result<(), GitHubError> {
        Self::set_issue_body(self, repo, number, body).await
    }

    async fn issues_labeled(&mut self, repo: &str, label: &str) -> Result<Vec<Issue>, GitHubError> {
        Self::issues_labeled(self, repo, label).await
    }

    async fn comment(&mut self, repo: &str, number: u32, body: &str) -> Result<(), GitHubError> {
        Self::comment(self, repo, number, body).await
    }

    async fn graphql(
        &mut self,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<serde_json::Value, GitHubError> {
        Self::graphql(self, query, variables).await
    }

    async fn project_item_for_issue(
        &mut self,
        project_id: &str,
        repo: &str,
        number: u32,
    ) -> Result<Option<String>, GitHubError> {
        Self::project_item_for_issue(self, project_id, repo, number).await
    }

    async fn add_project_item(
        &mut self,
        project_id: &str,
        node_id: &str,
    ) -> Result<String, GitHubError> {
        Self::add_project_item(self, project_id, node_id).await
    }

    async fn project_field_value(
        &mut self,
        item_id: &str,
        field_id: &str,
    ) -> Result<Option<String>, GitHubError> {
        Self::project_field_value(self, item_id, field_id).await
    }

    async fn set_project_field(
        &mut self,
        project_id: &str,
        item_id: &str,
        field_id: &str,
        value: &serde_json::Value,
    ) -> Result<(), GitHubError> {
        Self::set_project_field(self, project_id, item_id, field_id, value).await
    }

    async fn get_user(&mut self) -> Result<String, GitHubError> {
        Self::get_user(self).await
    }

    async fn list_labels(&mut self, repo: &str) -> Result<Vec<String>, GitHubError> {
        Self::list_labels(self, repo).await
    }

    async fn create_label(
        &mut self,
        repo: &str,
        name: &str,
        color: &str,
    ) -> Result<(), GitHubError> {
        Self::create_label(self, repo, name, color).await
    }

    async fn has_discussions(&mut self, repo: &str) -> Result<bool, GitHubError> {
        Self::has_discussions(self, repo).await
    }

    async fn get_pull(&mut self, repo: &str, number: u32) -> Result<Pull, GitHubError> {
        Self::get_pull(self, repo, number).await
    }

    async fn check_runs(&mut self, repo: &str, sha: &str) -> Result<Vec<CheckRun>, GitHubError> {
        Self::check_runs(self, repo, sha).await
    }

    async fn list_discussions(
        &mut self,
        repo: &str,
        category: Option<&str>,
        label: Option<&str>,
    ) -> Result<Vec<Discussion>, GitHubError> {
        Self::list_discussions(self, repo, category, label).await
    }

    async fn create_discussion(
        &mut self,
        repo: &str,
        category: &str,
        title: &str,
        body: &str,
    ) -> Result<Discussion, GitHubError> {
        Self::create_discussion(self, repo, category, title, body).await
    }

    async fn discussion_comment(
        &mut self,
        repo: &str,
        discussion_id: &str,
        body: &str,
    ) -> Result<(), GitHubError> {
        Self::discussion_comment(self, repo, discussion_id, body).await
    }

    async fn remove_discussion_label(
        &mut self,
        repo: &str,
        discussion_id: &str,
        label_id: &str,
    ) -> Result<(), GitHubError> {
        Self::remove_discussion_label(self, repo, discussion_id, label_id).await
    }

    async fn discussion_labels_supported(&mut self, repo: &str) -> Result<bool, GitHubError> {
        Self::discussion_labels_supported(self, repo).await
    }
}
