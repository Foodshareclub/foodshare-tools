use super::client::RealGitHub;
use super::paths::{path_graphql, path_labels};
use super::queries_discussions::{
    GHSYNC_CREATE_DISCUSSION_MUTATION, GHSYNC_DISCUSSION_COMMENT_MUTATION,
    GHSYNC_DISCUSSION_LIST_QUERY, GHSYNC_DISCUSSIONS_QUERY,
    GHSYNC_REMOVE_DISCUSSION_LABEL_MUTATION,
};
use super::types::{Discussion, DiscussionLabel, GitHubError};

impl RealGitHub {
    pub(crate) async fn list_discussions(
        &mut self,
        repo: &str,
        category: Option<&str>,
        label: Option<&str>,
    ) -> Result<Vec<Discussion>, GitHubError> {
        let data = self
            .graphql(
                GHSYNC_DISCUSSION_LIST_QUERY,
                serde_json::json!({ "owner": self.org, "name": repo }),
            )
            .await?;
        // The query carries no category/label arguments (live-verified);
        // both filters run client-side on the selected fields.
        Ok(data
            .pointer("/repository/discussions/nodes")
            .and_then(|n| n.as_array())
            .map(|nodes| {
                nodes
                    .iter()
                    .filter_map(|d| {
                        let labels = d
                            .pointer("/labels/nodes")
                            .and_then(|l| l.as_array())
                            .map(|ls| {
                                ls.iter()
                                    .filter_map(|l| {
                                        Some(DiscussionLabel {
                                            id: l.get("id")?.as_str()?.to_string(),
                                            name: l.get("name")?.as_str()?.to_string(),
                                        })
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        let comments = d
                            .pointer("/comments/nodes")
                            .and_then(|c| c.as_array())
                            .map(|cs| {
                                cs.iter()
                                    .filter_map(|c| {
                                        c.get("body").and_then(|b| b.as_str()).map(str::to_string)
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        let category_name = d.pointer("/category/name").and_then(|c| c.as_str());
                        if let Some(want) = category
                            && category_name != Some(want)
                        {
                            return None;
                        }
                        if let Some(want) = label
                            && !labels.iter().any(|l| l.name == want)
                        {
                            return None;
                        }
                        Some(Discussion {
                            id: d.get("id")?.as_str()?.to_string(),
                            number: u32::try_from(d.get("number")?.as_u64()?).ok()?,
                            title: d.get("title")?.as_str()?.to_string(),
                            body: d
                                .get("body")
                                .and_then(|b| b.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            author: d
                                .pointer("/author/login")
                                .and_then(|a| a.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            labels,
                            comments,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    pub(crate) async fn create_discussion(
        &mut self,
        repo: &str,
        category: &str,
        title: &str,
        body: &str,
    ) -> Result<Discussion, GitHubError> {
        // The category id (and repository id) come from the state query:
        // one lookup, then the create mutation.
        let data = self
            .graphql(
                GHSYNC_DISCUSSIONS_QUERY,
                serde_json::json!({ "owner": self.org, "name": repo }),
            )
            .await?;
        let url = path_graphql(&self.api);
        let repository_id = data
            .pointer("/repository/id")
            .and_then(|i| i.as_str())
            .ok_or_else(|| GitHubError::Graphql {
                url: url.clone(),
                message: format!("repository id missing for {repo}"),
            })?;
        let category_id = data
            .pointer("/repository/discussionCategories/nodes")
            .and_then(|n| n.as_array())
            .and_then(|nodes| {
                nodes
                    .iter()
                    .find(|c| c.get("name").and_then(|n| n.as_str()) == Some(category))
                    .and_then(|c| c.get("id").and_then(|i| i.as_str()))
            })
            .ok_or_else(|| GitHubError::Graphql {
                url: url.clone(),
                message: format!(
                    "discussion category `{category}` not found in {repo}; run `ghsync setup`"
                ),
            })?;
        let data = self
            .graphql(
                GHSYNC_CREATE_DISCUSSION_MUTATION,
                serde_json::json!({
                    "repositoryId": repository_id,
                    "categoryId": category_id,
                    "title": title,
                    "body": body,
                }),
            )
            .await?;
        let d = data
            .pointer("/createDiscussion/discussion")
            .ok_or_else(|| GitHubError::Graphql {
                url: url.clone(),
                message: "createDiscussion returned no discussion".into(),
            })?;
        Ok(Discussion {
            id: d
                .get("id")
                .and_then(|i| i.as_str())
                .unwrap_or_default()
                .to_string(),
            number: d
                .get("number")
                .and_then(serde_json::Value::as_u64)
                .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)),
            title: d
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or_default()
                .to_string(),
            body: body.to_string(),
            // The create mutation returns no author; the next
            // list_discussions resolves the real one.
            author: String::new(),
            labels: Vec::new(),
            comments: Vec::new(),
        })
    }

    pub(crate) async fn discussion_comment(
        &mut self,
        _repo: &str,
        discussion_id: &str,
        body: &str,
    ) -> Result<(), GitHubError> {
        self.graphql(
            GHSYNC_DISCUSSION_COMMENT_MUTATION,
            serde_json::json!({
                "discussionId": discussion_id,
                "body": body,
            }),
        )
        .await?;
        Ok(())
    }

    pub(crate) async fn remove_discussion_label(
        &mut self,
        _repo: &str,
        discussion_id: &str,
        label_id: &str,
    ) -> Result<(), GitHubError> {
        // The label ops run through the shared labelable mutations with
        // GLOBAL node ids (REST numeric label ids are not resolvable —
        // live-verified).
        self.graphql(
            GHSYNC_REMOVE_DISCUSSION_LABEL_MUTATION,
            serde_json::json!({
                "labelableId": discussion_id,
                "labelIds": [label_id]
            }),
        )
        .await?;
        Ok(())
    }

    pub(crate) async fn discussion_labels_supported(
        &mut self,
        repo: &str,
    ) -> Result<bool, GitHubError> {
        // Probed via the repo's LABELS route: the /discussions/labels REST
        // route does not exist — it 404s even on repos where
        // addLabelsToLabelable on a discussion demonstrably works
        // (live-verified 2026-11-13 on foodshare-web: 404 on the probe,
        // 200 on label add/remove). A repo whose labels list is 404/410
        // or empty cannot carry a discussion label.
        let url = format!("{}{}", self.api, path_labels(&self.org, repo));
        let resp = self
            .client
            .get(&url)
            .headers(self.authed())
            .send()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        let status = resp.status();
        if matches!(status.as_u16(), 404 | 410) {
            return Ok(false);
        }
        if !status.is_success() {
            let message = resp
                .text()
                .await
                .map_err(|e| GitHubError::Io(e.to_string()))?;
            return Err(GitHubError::Http {
                status: status.as_u16(),
                url,
                message,
            });
        }
        let labels: Vec<serde_json::Value> = resp
            .json()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        Ok(!labels.is_empty())
    }
}
