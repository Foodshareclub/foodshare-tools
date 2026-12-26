use super::types::{GitHubError, Issue};

// ---------- the real client ----------

/// A GitHub client over `reqwest` (REST + GraphQL).
pub struct RealGitHub {
    pub(crate) client: reqwest::Client,
    /// Data structure.
    pub api: String,
    /// Data structure.
    pub org: String,
    token: String,
}

impl RealGitHub {
    #[allow(clippy::missing_panics_doc)]
    #[must_use]
    /// Create a new instance.
    pub fn new(api: &str, org: &str, token: &str) -> Self {
        Self {
            // A stalled endpoint must not hang the 15-minute cron run
            // forever: every request gets a hard timeout.
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .expect("static client config"),
            api: api.trim_end_matches('/').to_string(),
            org: org.to_string(),
            token: token.to_string(),
        }
    }

    pub(crate) fn authed(&self) -> reqwest::header::HeaderMap {
        let mut h = reqwest::header::HeaderMap::new();
        h.insert(
            reqwest::header::AUTHORIZATION,
            format!("Bearer {}", self.token)
                .parse()
                .expect("ascii token"),
        );
        // GitHub rejects REST requests without a User-Agent (403
        // "administrative rules"); reqwest sends none by default.
        h.insert(
            reqwest::header::USER_AGENT,
            format!("ghsync/{}", env!("CARGO_PKG_VERSION"))
                .parse()
                .expect("ascii version"),
        );
        h.insert(
            reqwest::header::ACCEPT,
            "application/vnd.github+json".parse().expect("static"),
        );
        h.insert(
            reqwest::header::HeaderName::from_static("x-github-api-version"),
            "2022-11-28".parse().expect("static"),
        );
        h
    }

    pub(crate) async fn rest(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<reqwest::Response, GitHubError> {
        let url = format!("{}{}", self.api, path);
        let mut req = self.client.request(method, &url).headers(self.authed());
        if let Some(body) = body {
            req = req.json(&body);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let message = resp
                .text()
                .await
                .map_err(|e| GitHubError::Io(e.to_string()))?;
            return Err(GitHubError::Http {
                status,
                url,
                message,
            });
        }
        Ok(resp)
    }

    pub(crate) fn issue_from(&self, repo: &str, v: &serde_json::Value) -> Issue {
        Issue {
            owner: self.org.clone(),
            repo: repo.to_string(),
            number: v
                .get("number")
                .and_then(serde_json::Value::as_u64)
                .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)),
            author: v
                .pointer("/user/login")
                .and_then(|u| u.as_str())
                .unwrap_or_default()
                .to_string(),
            title: v
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or_default()
                .to_string(),
            body: v
                .get("body")
                .and_then(|b| b.as_str())
                .unwrap_or_default()
                .to_string(),
            state: v
                .get("state")
                .and_then(|s| s.as_str())
                .unwrap_or_default()
                .to_string(),
            labels: v
                .get("labels")
                .and_then(|l| l.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|l| l.get("name").and_then(|n| n.as_str()).map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            node_id: v
                .get("node_id")
                .and_then(|n| n.as_str())
                .unwrap_or_default()
                .to_string(),
            milestone: v
                .pointer("/milestone/title")
                .and_then(|t| t.as_str())
                .map(str::to_string),
            url: v
                .get("url")
                .and_then(|u| u.as_str())
                .unwrap_or_default()
                .to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GitHub 403s REST calls without a User-Agent; pin the header so a
    /// regression fails CI, not the live run.
    #[test]
    fn authed_headers_carry_user_agent() {
        let gh = RealGitHub::new("https://api.github.com", "Foodshareclub", "tok");
        let h = gh.authed();
        let ua = h
            .get(reqwest::header::USER_AGENT)
            .expect("User-Agent present")
            .to_str()
            .unwrap();
        assert!(
            ua.starts_with("ghsync/"),
            "User-Agent must identify ghsync: {ua}"
        );
        assert!(h.get(reqwest::header::AUTHORIZATION).is_some());
        assert!(h.get(reqwest::header::ACCEPT).is_some());
    }
}
