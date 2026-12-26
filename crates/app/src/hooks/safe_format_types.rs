//! Shared data types for the safe-format concern.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

#[allow(clippy::struct_excessive_bools)]
/// Configuration for safe formatting operations
#[derive(Debug, Clone)]
pub struct SafeFormatConfig {
    /// Show what would change without modifying files
    pub preview: bool,
    /// Create a stash backup before formatting
    pub backup: bool,
    /// Show detailed diff of changes
    pub show_diff: bool,
    /// Log operations to audit file
    pub audit: bool,
    /// Timeout for format operation
    pub timeout: Duration,
    /// Create a snapshot before formatting (Code Protection System)
    pub create_snapshot: bool,
}

impl Default for SafeFormatConfig {
    fn default() -> Self {
        Self {
            preview: false,
            backup: true, // Safe by default
            show_diff: true,
            audit: true,
            timeout: Duration::from_secs(120),
            create_snapshot: true, // Enable snapshots by default for maximum safety
        }
    }
}

/// Result of a safe format operation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeFormatResult {
    /// Files that were formatted
    pub formatted_files: Vec<PathBuf>,
    /// Files that had no changes
    pub unchanged_files: Vec<PathBuf>,
    /// Files that failed to format
    pub failed_files: Vec<(PathBuf, String)>,
    /// Backup stash reference (if backup was enabled)
    pub backup_ref: Option<String>,
    /// Snapshot ID (if snapshot was created)
    pub snapshot_id: Option<String>,
    /// Total lines changed
    pub lines_changed: usize,
    /// Duration of the operation
    pub duration: Duration,
    /// Whether this was a preview (no actual changes)
    pub was_preview: bool,
    /// Diff summary per file
    pub diffs: HashMap<PathBuf, FileDiff>,
}

/// Diff information for a single file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileDiff {
    /// Number of lines inserted
    pub insertions: usize,
    /// Number of lines deleted
    pub deletions: usize,
    /// List of formatted diff hunks
    pub hunks: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_format_config_default() {
        let config = SafeFormatConfig::default();
        assert!(!config.preview);
        assert!(config.backup);
        assert!(config.show_diff);
        assert!(config.audit);
    }
}
