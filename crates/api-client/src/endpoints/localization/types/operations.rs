//! Translate/prewarm/batch request and response types.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Translate content request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateContentRequest {
    /// Content string to translate (Markdown supported)
    pub content: String,
    /// Optional source locale (auto-detected if None)
    #[serde(rename = "sourceLocale")]
    pub source_locale: Option<String>,
    /// Target locale code
    #[serde(rename = "targetLocale")]
    pub target_locale: String,
    /// Type of content for context (e.g. "`product_description`")
    #[serde(rename = "contentType")]
    pub content_type: Option<String>,
}

/// Translate content response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateContentResponse {
    /// Whether the translation was successful
    pub success: bool,
    /// The translated string
    pub translation: Option<String>,
    /// The detected source locale code
    #[serde(rename = "sourceLocale")]
    pub source_locale: Option<String>,
    /// The target locale code
    #[serde(rename = "targetLocale")]
    pub target_locale: Option<String>,
    /// Whether the translation was served from cache
    pub cached: Option<bool>,
    /// Error message if successful is false
    pub error: Option<String>,
}

/// Prewarm request
/// Prewarm request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrewarmRequest {
    /// Optional list of locales to prewarm. If None, all supported locales are prewarmed.
    pub locales: Option<Vec<String>>,
}

/// Prewarm response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrewarmResponse {
    /// Whether prewarming was successful
    pub success: bool,
    /// Response message
    pub message: Option<String>,
    /// List of locales that were prewarmed
    #[serde(rename = "localesPrewarmed")]
    pub locales_prewarmed: Option<Vec<String>>,
}

/// Translate batch request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateBatchRequest {
    /// List of items to translate
    pub items: Vec<BatchItem>,
    /// Target locales (defaults to all if None)
    #[serde(rename = "targetLocales")]
    pub target_locales: Option<Vec<String>>,
}

/// Batch item for translation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchItem {
    /// Item identifier
    pub id: String,
    /// Content string
    pub content: String,
    /// Type of content
    #[serde(rename = "contentType")]
    pub content_type: Option<String>,
}

/// Translate batch response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateBatchResponse {
    /// Whether the batch request was accepted
    pub success: bool,
    /// Count of items added to the queue
    pub queued: Option<usize>,
    /// Response message
    pub message: Option<String>,
    /// Error message if successful is false
    pub error: Option<String>,
}

/// Get cached translations request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetCachedTranslationsRequest {
    /// List of item IDs
    pub ids: Vec<String>,
    /// Target locale
    pub locale: String,
    /// Optional content type for context
    #[serde(rename = "contentType")]
    pub content_type: Option<String>,
}

/// Get cached translations response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetCachedTranslationsResponse {
    /// Whether the check was successful
    pub success: bool,
    /// Map of found ID -> translation
    pub translations: Option<HashMap<String, String>>,
    /// List of IDs that were NOT found in cache
    pub missing: Option<Vec<String>>,
}

/// Audit response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditResponse {
    /// Whether the audit was successful
    pub success: Option<bool>,
    /// Total number of keys in the system
    #[serde(rename = "totalKeys")]
    pub total_keys: Option<usize>,
    /// Number of untranslated keys
    #[serde(rename = "untranslatedCount")]
    pub untranslated_count: Option<usize>,
    /// List of untranslated key details
    pub untranslated: Option<Vec<UntranslatedKey>>,
    /// Untranslated key counts grouped by category
    #[serde(rename = "byCategory")]
    pub by_category: Option<HashMap<String, usize>>,
}

/// Untranslated key
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UntranslatedKey {
    /// Translation key
    pub key: String,
    /// Original English value
    #[serde(rename = "englishValue")]
    pub english_value: Option<String>,
}
