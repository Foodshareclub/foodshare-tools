use super::client::RealGitHub;
use super::paths::path_graphql;
use super::queries_project::{
    GHSYNC_ADD_ITEM_MUTATION, GHSYNC_FIELD_VALUE_QUERY, GHSYNC_ITEMS_QUERY,
    GHSYNC_SET_FIELD_MUTATION,
};
use super::types::GitHubError;

impl RealGitHub {
    pub(crate) async fn graphql(
        &mut self,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<serde_json::Value, GitHubError> {
        let url = path_graphql(&self.api);
        let payload = serde_json::json!({ "query": query, "variables": variables });
        let resp = self
            .client
            .post(&url)
            .headers(self.authed())
            .json(&payload)
            .send()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        let status = resp.status();
        let v = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GitHubError::Io(e.to_string()))?;
        if let Some(errors) = v.get("errors").and_then(|e| e.as_array()) {
            let messages: Vec<&str> = errors
                .iter()
                .filter_map(|e| e.get("message").and_then(|m| m.as_str()))
                .collect();
            return Err(GitHubError::Graphql {
                url,
                message: messages.join("; "),
            });
        }
        if !status.is_success() {
            return Err(GitHubError::Http {
                status: status.as_u16(),
                url,
                message: v.to_string(),
            });
        }
        Ok(v.get("data").cloned().unwrap_or(serde_json::Value::Null))
    }

    pub(crate) async fn project_item_for_issue(
        &mut self,
        project_id: &str,
        repo: &str,
        number: u32,
    ) -> Result<Option<String>, GitHubError> {
        let mut after: Option<String> = None;
        for _page in 0..10 {
            let data = self
                .graphql(
                    GHSYNC_ITEMS_QUERY,
                    serde_json::json!({ "projectId": project_id, "cursor": after }),
                )
                .await?;
            let items = data
                .pointer("/node/items")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let nodes = items
                .get("nodes")
                .and_then(|n| n.as_array())
                .cloned()
                .unwrap_or_default();
            for n in nodes {
                let Some(content) = n.get("content") else {
                    continue;
                };
                let is_match = content.get("number").and_then(serde_json::Value::as_u64)
                    == Some(u64::from(number))
                    && content.pointer("/repository/name").and_then(|v| v.as_str()) == Some(repo);
                if is_match {
                    return Ok(n.get("id").and_then(|v| v.as_str()).map(str::to_string));
                }
            }
            if !items
                .pointer("/pageInfo/hasNextPage")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
            {
                break;
            }
            after = items
                .pointer("/pageInfo/endCursor")
                .and_then(|v| v.as_str())
                .map(str::to_string);
        }
        Ok(None)
    }

    pub(crate) async fn add_project_item(
        &mut self,
        project_id: &str,
        node_id: &str,
    ) -> Result<String, GitHubError> {
        let data = self
            .graphql(
                GHSYNC_ADD_ITEM_MUTATION,
                serde_json::json!({ "projectId": project_id, "contentId": node_id }),
            )
            .await?;
        data.pointer("/addProjectV2ItemById/item/id")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| GitHubError::Io("addProjectV2ItemById: missing item id".into()))
    }

    pub(crate) async fn project_field_value(
        &mut self,
        item_id: &str,
        field_id: &str,
    ) -> Result<Option<String>, GitHubError> {
        let data = self
            .graphql(
                GHSYNC_FIELD_VALUE_QUERY,
                serde_json::json!({ "itemId": item_id }),
            )
            .await?;
        let Some(nodes) = data
            .pointer("/node/fieldValues/nodes")
            .and_then(|n| n.as_array())
        else {
            return Ok(None);
        };
        // Each value node carries its field's node id (a union: the
        // matching fragment merges `field { id }` in); the item has at
        // most one value per field.
        for n in nodes {
            if n.pointer("/field/id").and_then(|v| v.as_str()) != Some(field_id) {
                continue;
            }
            return Ok(n
                .get("name")
                .and_then(|v| v.as_str())
                .or_else(|| n.get("text").and_then(|v| v.as_str()))
                .map(str::to_string));
        }
        Ok(None)
    }

    pub(crate) async fn set_project_field(
        &mut self,
        project_id: &str,
        item_id: &str,
        field_id: &str,
        value: &serde_json::Value,
    ) -> Result<(), GitHubError> {
        self.graphql(
            GHSYNC_SET_FIELD_MUTATION,
            serde_json::json!({
                "projectId": project_id,
                "itemId": item_id,
                "fieldId": field_id,
                "value": value
            }),
        )
        .await?;
        Ok(())
    }
}
