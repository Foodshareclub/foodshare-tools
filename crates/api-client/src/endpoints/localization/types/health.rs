//! UI batch, update, backfill, queue-process and health types.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// UI batch translate request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiBatchTranslateRequest {
    /// Locale code to translate
    pub locale: String,
    /// Optional list of specific keys
    pub keys: Option<Vec<String>>,
    /// Max items to translate in this batch
    pub limit: Option<usize>,
    /// Whether to apply translations to DB
    pub apply: Option<bool>,
}

/// UI batch translate response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiBatchTranslateResponse {
    /// Whether the batch request was successful
    pub success: bool,
    /// Count of items translated
    pub translated: Option<usize>,
    /// Map of keys to new translations
    pub translations: Option<HashMap<String, String>>,
    /// The new translation version identifier
    #[serde(rename = "newVersion")]
    pub new_version: Option<String>,
    /// Response message
    pub message: Option<String>,
    /// Error message if successful is false
    pub error: Option<String>,
}

/// Update translations request
/// Update translations request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateTranslationsRequest {
    /// Locale code to update
    pub locale: String,
    /// Map of keys to translations
    pub translations: HashMap<String, String>,
}

/// Update response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateResponse {
    /// Whether the update was successful
    pub success: bool,
    /// Count of updated keys
    pub updated: Option<usize>,
    /// The new translation version identifier
    #[serde(rename = "newVersion")]
    pub new_version: Option<String>,
    /// Response message
    pub message: Option<String>,
    /// Error message if successful is false
    pub error: Option<String>,
}

/// Backfill request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackfillRequest {
    /// Max items to process
    pub limit: Option<usize>,
    /// Whether to perform a dry run
    #[serde(rename = "dryRun")]
    pub dry_run: Option<bool>,
}

/// Backfill response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackfillResponse {
    /// Whether the request was successful
    pub success: bool,
    /// Items processed immediately
    pub processed: Option<usize>,
    /// Items added to background queue
    pub queued: Option<usize>,
    /// Error count
    pub errors: Option<usize>,
    /// Response message
    pub message: Option<String>,
}

/// Process queue response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessQueueResponse {
    /// Whether the queue processing run was successful
    pub success: bool,
    /// Count of items processed
    pub processed: Option<usize>,
    /// Error count
    pub errors: Option<usize>,
    /// Response message
    pub message: Option<String>,
}

/// Localization health response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalizationHealthResponse {
    /// Overall service status
    pub status: String,
    /// Service version
    pub version: String,
    /// Server timestamp
    pub timestamp: String,
    /// Cache subsystem health
    pub cache: Option<CacheHealth>,
    /// Database subsystem health
    pub database: Option<DatabaseHealth>,
}

/// Cache health
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheHealth {
    /// Status: "ok", "degraded", or "down"
    pub status: String,
    /// Current hit rate (0.0 - 1.0)
    #[serde(rename = "hitRate")]
    pub hit_rate: Option<f64>,
    /// Count of items in cache
    pub size: Option<usize>,
}

/// Database health
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseHealth {
    /// Status: "ok", "degraded", or "down"
    pub status: String,
    /// Connection latency in milliseconds
    #[serde(rename = "latencyMs")]
    pub latency_ms: Option<u64>,
}
