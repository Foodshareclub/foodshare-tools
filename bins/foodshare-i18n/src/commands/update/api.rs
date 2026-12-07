//! The update-translations endpoint client.
//!
//! Split out of the original 521-line `update.rs` (no behavior change).

use anyhow::{Context, Result};
use serde::Deserialize;

/// Response from the update-translations endpoint
#[derive(Debug, Deserialize)]
pub(crate) struct UpdateResponse {
    pub success: bool,
    pub added: Option<usize>,
    pub total: Option<usize>,
    pub error: Option<String>,
}

/// Send translations to the API
pub(crate) async fn update_locale(
    locale: &str,
    translations: &serde_json::Value,
) -> Result<UpdateResponse> {
    let base_url =
        std::env::var("SUPABASE_URL").unwrap_or_else(|_| "https://api.foodshare.club".to_string());

    let service_key = std::env::var("SUPABASE_SERVICE_ROLE_KEY")
        .or_else(|_| std::env::var("SUPABASE_ANON_KEY"))
        .context("SUPABASE_SERVICE_ROLE_KEY or SUPABASE_ANON_KEY must be set")?;

    let client = reqwest::Client::new();

    let payload = serde_json::json!({
        "locale": locale,
        "translations": translations
    });

    let response = client
        .post(format!("{}/functions/v1/update-translations", base_url))
        .header("Authorization", format!("Bearer {}", service_key))
        .header("Content-Type", "application/json")
        .json(&payload)
        .send()
        .await
        .context("Failed to connect to update-translations endpoint")?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("HTTP {}: {}", status, body);
    }

    response
        .json::<UpdateResponse>()
        .await
        .context("Failed to parse response")
}
