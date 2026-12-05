//! Response metadata, UI strings, and delta-sync types.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Service info response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalizationServiceInfo {
    /// Whether the request was successful
    pub success: bool,
    /// Service name
    pub service: String,
    /// Service version
    pub version: String,
    /// Available endpoints
    pub endpoints: Vec<EndpointInfo>,
    /// List of supported locale codes
    #[serde(rename = "supportedLocales")]
    pub supported_locales: Vec<String>,
}

/// Endpoint info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointInfo {
    /// Endpoint path
    pub path: String,
    /// HTTP method
    pub method: String,
    /// Description of the endpoint
    pub description: String,
}

/// UI strings response (simple bundle)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiStringsResponse {
    /// Whether the request was successful
    pub success: bool,
    /// Locale code
    pub locale: String,
    /// Flat map of keys to translation strings
    pub messages: serde_json::Value,
    /// Bundle version
    pub version: Option<String>,
    /// `ETag` for caching
    pub etag: Option<String>,
}

/// Translations response with delta sync
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationsResponse {
    /// Whether the request was successful
    pub success: bool,
    /// Full translation messages if requested
    pub data: Option<TranslationData>,
    /// User-specific localization context
    #[serde(rename = "userContext")]
    pub user_context: Option<UserContext>,
    /// Incremental changes since a version
    pub delta: Option<DeltaData>,
    /// Statistics about the delta
    pub stats: Option<DeltaStats>,
    /// Request/Response metadata
    pub meta: Option<ResponseMeta>,
}

/// Translation data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationData {
    /// Flat map or nested JSON of messages
    pub messages: serde_json::Value,
    /// The locale of these messages
    pub locale: Option<String>,
    /// Version identifier for the bundle
    pub version: Option<String>,
    /// Last update timestamp
    #[serde(alias = "updated_at", alias = "updatedAt")]
    pub updated_at: Option<String>,
    /// Whether this is a fallback (e.g. English) bundle
    pub fallback: Option<bool>,
}

/// User context
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserContext {
    /// User's preferred locale code
    #[serde(rename = "preferredLocale")]
    pub preferred_locale: Option<String>,
    /// Active feature flags for this user
    #[serde(rename = "featureFlags")]
    pub feature_flags: Option<Vec<String>>,
}

/// Delta data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaData {
    /// Newly added keys
    pub added: HashMap<String, String>,
    /// Updated keys with diffs
    pub updated: HashMap<String, DeltaChange>,
    /// Keys to delete
    pub deleted: Vec<String>,
}

/// Delta change
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaChange {
    /// Previous value (if known)
    pub old: Option<String>,
    /// New value
    pub new: String,
}

/// Delta stats
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaStats {
    /// Count of added keys
    pub added: usize,
    /// Count of updated keys
    pub updated: usize,
    /// Count of deleted keys
    pub deleted: usize,
}

/// Response metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseMeta {
    /// Whether the response was served from cache
    pub cached: bool,
    /// Whether the response was compressed
    pub compressed: bool,
    /// Whether delta sync was used
    #[serde(rename = "deltaSync")]
    pub delta_sync: bool,
    /// Time taken to process the request on server
    #[serde(rename = "responseTimeMs")]
    pub response_time_ms: u64,
}
