use super::client::RealGitHub;
use super::paths::{
    path_issue, path_issue_comments, path_issues, path_issues_labeled, path_milestones, path_repo,
};
use super::types::{Comment, GitHubError, Issue, Milestone};

impl RealGitHub {
    pub(crate) async fn create_issue(
        &mut self,
        repo: &str,
        title: &str,
        body: &str,
        labels: &[String],
    ) -> Result<Issue, GitHubError> {
        let payload = serde_json::json!({
            "title": title,
            "body": body,
            "labels": labels,
        });
        let resp = self
            .rest(
                reqwest::Method::POST,
                &path_issues(&self.org, repo),
                Some(payload),
            )
            .await?;
        let v = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        Ok(self.issue_from(repo, &v))
    }

    pub(crate) async fn get_issue(
        &mut self,
        repo: &str,
        number: u32,
    ) -> Result<Issue, GitHubError> {
        let resp = self
            .rest(
                reqwest::Method::GET,
                &path_issue(&self.org, repo, number),
                None,
            )
            .await?;
        let v = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        Ok(self.issue_from(repo, &v))
    }

    pub(crate) async fn issue_comments(
        &mut self,
        repo: &str,
        number: u32,
    ) -> Result<Vec<Comment>, GitHubError> {
        let mut out = Vec::new();
        for page in 1..=10u32 {
            let resp = self
                .rest(
                    reqwest::Method::GET,
                    &path_issue_comments(&self.org, repo, number, page),
                    None,
                )
                .await?;
            let arr = resp
                .json::<Vec<serde_json::Value>>()
                .await
                .map_err(|e| GitHubError::Io(e.to_string()))?;
            for c in &arr {
                out.push(Comment {
                    id: c.get("id").and_then(serde_json::Value::as_u64).unwrap_or(0),
                    user: c
                        .pointer("/login")
                        .and_then(|u| u.as_str())
                        .or_else(|| c.pointer("/user/login").and_then(|u| u.as_str()))
                        .unwrap_or_default()
                        .to_string(),
                    body: c
                        .get("body")
                        .and_then(|b| b.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    created_at: c
                        .get("created_at")
                        .and_then(|s| s.as_str())
                        .unwrap_or_default()
                        .to_string(),
                });
            }
            if arr.len() < 100 {
                break;
            }
        }
        Ok(out)
    }

    pub(crate) async fn create_milestone(
        &mut self,
        repo: &str,
        title: &str,
    ) -> Result<Milestone, GitHubError> {
        let resp = self
            .rest(
                reqwest::Method::POST,
                &format!("{}/milestones", path_repo(&self.org, repo)),
                Some(serde_json::json!({ "title": title })),
            )
            .await?;
        let v = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        Ok(Milestone {
            number: v
                .get("number")
                .and_then(serde_json::Value::as_u64)
                .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)),
            title: v
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or_default()
                .to_string(),
            open_issues: v
                .get("open_issues")
                .and_then(serde_json::Value::as_u64)
                .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)),
            closed_issues: v
                .get("closed_issues")
                .and_then(serde_json::Value::as_u64)
                .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)),
        })
    }

    pub(crate) async fn list_milestones(
        &mut self,
        repo: &str,
    ) -> Result<Vec<Milestone>, GitHubError> {
        let resp = self
            .rest(
                reqwest::Method::GET,
                &path_milestones(&self.org, repo),
                None,
            )
            .await?;
        let arr = resp
            .json::<Vec<serde_json::Value>>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        Ok(arr
            .into_iter()
            .map(|v| Milestone {
                number: v
                    .get("number")
                    .and_then(serde_json::Value::as_u64)
                    .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)),
                title: v
                    .get("title")
                    .and_then(|t| t.as_str())
                    .unwrap_or_default()
                    .to_string(),
                open_issues: v
                    .get("open_issues")
                    .and_then(serde_json::Value::as_u64)
                    .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)),
                closed_issues: v
                    .get("closed_issues")
                    .and_then(serde_json::Value::as_u64)
                    .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)),
            })
            .collect())
    }

    pub(crate) async fn set_milestone(
        &mut self,
        repo: &str,
        number: u32,
        milestone: u32,
    ) -> Result<(), GitHubError> {
        self.rest(
            reqwest::Method::PATCH,
            &path_issue(&self.org, repo, number),
            Some(serde_json::json!({ "milestone": milestone })),
        )
        .await?;
        Ok(())
    }

    pub(crate) async fn set_labels(
        &mut self,
        repo: &str,
        number: u32,
        labels: &[String],
    ) -> Result<(), GitHubError> {
        self.rest(
            reqwest::Method::PUT,
            &format!("{}{}", path_issue(&self.org, repo, number), "/labels"),
            Some(serde_json::json!({ "labels": labels })),
        )
        .await?;
        Ok(())
    }

    pub(crate) async fn close_issue(&mut self, repo: &str, number: u32) -> Result<(), GitHubError> {
        self.rest(
            reqwest::Method::PATCH,
            &path_issue(&self.org, repo, number),
            Some(serde_json::json!({ "state": "closed" })),
        )
        .await?;
        Ok(())
    }

    pub(crate) async fn set_issue_body(
        &mut self,
        repo: &str,
        number: u32,
        body: &str,
    ) -> Result<(), GitHubError> {
        self.rest(
            reqwest::Method::PATCH,
            &path_issue(&self.org, repo, number),
            Some(serde_json::json!({ "body": body })),
        )
        .await?;
        Ok(())
    }

    pub(crate) async fn issues_labeled(
        &mut self,
        repo: &str,
        label: &str,
    ) -> Result<Vec<Issue>, GitHubError> {
        let mut out = Vec::new();
        for page in 1..=10u32 {
            let resp = self
                .rest(
                    reqwest::Method::GET,
                    &path_issues_labeled(&self.org, repo, label, page),
                    None,
                )
                .await?;
            let arr = resp
                .json::<Vec<serde_json::Value>>()
                .await
                .map_err(|e| GitHubError::Io(e.to_string()))?;
            // The issues endpoint also returns pull requests.
            for v in arr.iter().filter(|v| v.get("pull_request").is_none()) {
                out.push(self.issue_from(repo, v));
            }
            if arr.len() < 100 {
                break;
            }
        }
        out.sort_by_key(|i| i.number);
        Ok(out)
    }

    pub(crate) async fn comment(
        &mut self,
        repo: &str,
        number: u32,
        body: &str,
    ) -> Result<(), GitHubError> {
        self.rest(
            reqwest::Method::POST,
            &format!("{}{}", path_issue(&self.org, repo, number), "/comments"),
            Some(serde_json::json!({ "body": body })),
        )
        .await?;
        Ok(())
    }
}
