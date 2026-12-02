//! Protection policy (rule): the configuration that governs snapshots,
//! verification and protected paths.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Code protection configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtectionConfig {
    /// Enable snapshot creation before modifications
    pub snapshots_enabled: bool,
    /// Enable build verification after modifications
    pub verify_build: bool,
    /// Require interactive approval for changes
    pub interactive_approval: bool,
    /// Maximum number of snapshots to retain
    pub max_snapshots: usize,
    /// Paths that should never be auto-modified
    pub protected_paths: Vec<String>,
    /// Patterns to exclude from formatting
    pub exclude_patterns: Vec<String>,
    /// Directory for storing protection data
    pub data_dir: PathBuf,
}

impl Default for ProtectionConfig {
    fn default() -> Self {
        Self {
            snapshots_enabled: true,
            verify_build: true,
            interactive_approval: false, // Can be enabled for extra safety
            max_snapshots: 50,
            protected_paths: vec![
                "*.entitlements".to_string(),
                "Info.plist".to_string(),
                "*.xcconfig".to_string(),
                "project.pbxproj".to_string(),
            ],
            exclude_patterns: vec![
                "Generated".to_string(),
                "Derived".to_string(),
                ".build".to_string(),
            ],
            data_dir: PathBuf::from(".foodshare-hooks"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_protection_config_default() {
        let config = ProtectionConfig::default();
        assert!(config.snapshots_enabled);
        assert!(config.verify_build);
        assert!(!config.interactive_approval);
    }
}
