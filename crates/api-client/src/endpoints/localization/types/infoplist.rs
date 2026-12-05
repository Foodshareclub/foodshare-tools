//! InfoPlist.strings generation request/response types.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Generate InfoPlist.strings request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateInfoPlistStringsRequest {
    /// Permission strings to translate (key -> English value)
    pub strings: HashMap<String, String>,
    /// Skip cache and force fresh translations
    #[serde(rename = "skipCache", skip_serializing_if = "Option::is_none")]
    pub skip_cache: Option<bool>,
}

/// Generate InfoPlist.strings response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateInfoPlistStringsResponse {
    /// Whether the request was successful
    pub success: bool,
    /// Service version
    pub version: Option<String>,
    /// Translations by locale
    pub locales: HashMap<String, HashMap<String, String>>,
    /// Formatted InfoPlist.strings file content by locale
    pub files: HashMap<String, String>,
    /// Mapping of locale code to .lproj folder name
    #[serde(rename = "lprojFolders")]
    pub lproj_folders: HashMap<String, String>,
    /// Generation statistics
    pub stats: Option<InfoPlistStats>,
    /// Any errors or warnings during generation
    #[serde(default)]
    pub errors: Vec<String>,
}

/// InfoPlist.strings generation statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InfoPlistStats {
    /// Total number of locales processed
    #[serde(rename = "totalLocales")]
    pub total_locales: usize,
    /// Total number of strings per locale
    #[serde(rename = "totalStrings")]
    pub total_strings: usize,
    /// Number of strings served from cache
    #[serde(rename = "fromCache", default)]
    pub from_cache: usize,
    /// Number of strings translated via LLM
    #[serde(rename = "translated", alias = "translatedCount", default)]
    pub translated_count: usize,
    /// Number of strings that failed translation
    #[serde(rename = "failed", alias = "failedCount", default)]
    pub failed_count: usize,
    /// Total duration of the operation in milliseconds
    #[serde(rename = "durationMs")]
    pub duration_ms: u64,
}
