//! The [`LocalizationApi`] interface and its methods.

use std::time::Duration;

use crate::client::FoodshareClient;
use crate::error::ApiResult;

use super::types::*;

/// Localization API interface
///
/// This maps to the consolidated `/localization` Edge Function in foodshare-backend.
#[derive(Clone)]
pub struct LocalizationApi {
    client: FoodshareClient,
}

impl LocalizationApi {
    /// Create a new localization API interface
    pub(crate) fn new(client: FoodshareClient) -> Self {
        Self { client }
    }

    /// Get service info
    pub async fn info(&self) -> ApiResult<LocalizationServiceInfo> {
        self.client.get("localization").await
    }

    /// Get UI string bundles (simple, fast)
    ///
    /// GET /localization?locale=<locale>
    pub async fn ui_strings(&self, locale: &str) -> ApiResult<UiStringsResponse> {
        let path = format!("localization?locale={locale}");
        self.client.get(&path).await
    }

    /// Get UI strings with delta sync and user context
    ///
    /// GET /localization/translations?locale=<locale>&platform=ios
    pub async fn translations(
        &self,
        locale: &str,
        platform: &str,
    ) -> ApiResult<TranslationsResponse> {
        let path = format!("localization/translations?locale={locale}&platform={platform}");
        self.client.get(&path).await
    }

    /// Get translations with timing
    pub async fn translations_timed(
        &self,
        locale: &str,
        platform: &str,
    ) -> ApiResult<(TranslationsResponse, Duration)> {
        let path = format!("localization/translations?locale={locale}&platform={platform}");
        self.client.timed_get(&path).await
    }

    /// Translate dynamic content via self-hosted LLM
    ///
    /// POST /localization/translate-content
    pub async fn translate_content(
        &self,
        request: &TranslateContentRequest,
    ) -> ApiResult<TranslateContentResponse> {
        self.client
            .post("localization/translate-content", request)
            .await
    }

    /// Prewarm translation cache (fire-and-forget)
    ///
    /// POST /localization/prewarm
    pub async fn prewarm(&self, request: &PrewarmRequest) -> ApiResult<PrewarmResponse> {
        self.client.post("localization/prewarm", request).await
    }

    /// Batch translate content to all locales (background)
    ///
    /// POST /localization/translate-batch
    pub async fn translate_batch(
        &self,
        request: &TranslateBatchRequest,
    ) -> ApiResult<TranslateBatchResponse> {
        self.client
            .post("localization/translate-batch", request)
            .await
    }

    /// Get cached translations for content items (called by BFF)
    ///
    /// POST /localization/get-translations
    pub async fn get_cached_translations(
        &self,
        request: &GetCachedTranslationsRequest,
    ) -> ApiResult<GetCachedTranslationsResponse> {
        self.client
            .post("localization/get-translations", request)
            .await
    }

    /// Audit untranslated UI strings
    ///
    /// GET /localization/audit?locale=<locale>&limit=<limit>
    pub async fn audit(&self, locale: &str, limit: usize) -> ApiResult<AuditResponse> {
        let path = format!("localization/audit?locale={locale}&limit={limit}");
        self.client.get(&path).await
    }

    /// Batch translate UI strings with self-hosted LLM
    ///
    /// POST /localization/ui-batch-translate
    pub async fn ui_batch_translate(
        &self,
        request: &UiBatchTranslateRequest,
    ) -> ApiResult<UiBatchTranslateResponse> {
        self.client
            .post("localization/ui-batch-translate", request)
            .await
    }

    /// Update UI string translations
    ///
    /// POST /localization/update
    pub async fn update(&self, request: &UpdateTranslationsRequest) -> ApiResult<UpdateResponse> {
        self.client.post("localization/update", request).await
    }

    /// Backfill translations for existing posts
    ///
    /// POST /localization/backfill-posts
    pub async fn backfill_posts(&self, request: &BackfillRequest) -> ApiResult<BackfillResponse> {
        self.client
            .post("localization/backfill-posts", request)
            .await
    }

    /// Backfill translations for existing challenges
    ///
    /// POST /localization/backfill-challenges
    pub async fn backfill_challenges(
        &self,
        request: &BackfillRequest,
    ) -> ApiResult<BackfillResponse> {
        self.client
            .post("localization/backfill-challenges", request)
            .await
    }

    /// Backfill translations for existing forum posts
    ///
    /// POST /localization/backfill-forum-posts
    pub async fn backfill_forum_posts(
        &self,
        request: &BackfillRequest,
    ) -> ApiResult<BackfillResponse> {
        self.client
            .post("localization/backfill-forum-posts", request)
            .await
    }

    /// Process pending translations from queue (cron job)
    ///
    /// POST /localization/process-queue
    pub async fn process_queue(&self) -> ApiResult<ProcessQueueResponse> {
        self.client
            .post("localization/process-queue", &serde_json::json!({}))
            .await
    }

    /// Health check
    ///
    /// GET /localization/health
    pub async fn health(&self) -> ApiResult<LocalizationHealthResponse> {
        self.client.get("localization/health").await
    }

    /// Generate localized InfoPlist.strings files
    ///
    /// POST /localization/generate-infoplist-strings
    pub async fn generate_infoplist_strings(
        &self,
        request: &GenerateInfoPlistStringsRequest,
    ) -> ApiResult<GenerateInfoPlistStringsResponse> {
        self.client
            .post("localization/generate-infoplist-strings", request)
            .await
    }
}
