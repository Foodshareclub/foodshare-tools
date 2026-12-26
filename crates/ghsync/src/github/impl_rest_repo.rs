use super::client::RealGitHub;
use super::paths::{path_check_runs, path_labels, path_pull, path_repo};
use super::types::{CheckRun, GitHubError, Pull};

impl RealGitHub {
    pub(crate) async fn get_user(&mut self) -> Result<String, GitHubError> {
        let resp = self.rest(reqwest::Method::GET, "/user", None).await?;
        let v = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        v.get("login")
            .and_then(|l| l.as_str())
            .map(str::to_string)
            .ok_or_else(|| GitHubError::Io("GET /user: missing login".into()))
    }

    pub(crate) async fn list_labels(&mut self, repo: &str) -> Result<Vec<String>, GitHubError> {
        let resp = self
            .rest(reqwest::Method::GET, &path_labels(&self.org, repo), None)
            .await?;
        let v = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        Ok(v.as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|l| l.get("name").and_then(|n| n.as_str()).map(str::to_string))
                    .collect()
            })
            .unwrap_or_default())
    }

    pub(crate) async fn create_label(
        &mut self,
        repo: &str,
        name: &str,
        color: &str,
    ) -> Result<(), GitHubError> {
        self.rest(
            reqwest::Method::POST,
            &path_labels(&self.org, repo),
            Some(serde_json::json!({ "name": name, "color": color })),
        )
        .await?;
        Ok(())
    }

    pub(crate) async fn has_discussions(&mut self, repo: &str) -> Result<bool, GitHubError> {
        let resp = self
            .rest(reqwest::Method::GET, &path_repo(&self.org, repo), None)
            .await?;
        let v = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        Ok(v.get("has_discussions")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false))
    }

    pub(crate) async fn get_pull(&mut self, repo: &str, number: u32) -> Result<Pull, GitHubError> {
        let resp = self
            .rest(
                reqwest::Method::GET,
                &path_pull(&self.org, repo, number),
                None,
            )
            .await?;
        let v = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        let merged = v
            .get("merged")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let head_sha = v
            .pointer("/head/sha")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string();
        let url = v
            .get("html_url")
            .and_then(|u| u.as_str())
            .unwrap_or_default()
            .to_string();
        Ok(Pull {
            number,
            merged,
            head_sha,
            url,
        })
    }

    pub(crate) async fn check_runs(
        &mut self,
        repo: &str,
        sha: &str,
    ) -> Result<Vec<CheckRun>, GitHubError> {
        let resp = self
            .rest(
                reqwest::Method::GET,
                &path_check_runs(&self.org, repo, sha),
                None,
            )
            .await?;
        let v = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        Ok(v.get("check_runs")
            .and_then(|c| c.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|r| {
                        Some(CheckRun {
                            status: r.get("status")?.as_str()?.to_string(),
                            conclusion: r
                                .get("conclusion")
                                .and_then(|c| c.as_str())
                                .map(str::to_string),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
}
