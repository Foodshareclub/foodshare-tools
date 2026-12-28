use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
/// Configuration for the Swift toolchain tool.
pub struct SwiftConfig {
    /// Data structure.
    pub required_version: String,
    /// Data structure.
    pub toolchain_path: Option<PathBuf>,
    /// Data structure.
    pub auto_configure: bool,
}

impl SwiftConfig {
    /// Load configuration from .swift-version file
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn from_swift_version_file(project_root: &Path) -> Result<Self> {
        let swift_version_file = project_root.join(".swift-version");

        if swift_version_file.exists() {
            let content = std::fs::read_to_string(&swift_version_file)?;
            let version = content.trim();

            // Extract version number from snapshot name
            let required_version = if version.contains("6.3") {
                "6.3".to_string()
            } else if version.contains("6.2") {
                "6.2".to_string()
            } else {
                version.to_string()
            };

            Ok(Self {
                required_version,
                toolchain_path: None,
                auto_configure: true,
            })
        } else {
            Ok(Self::default())
        }
    }

    /// Generate shell export commands for environment configuration
    #[must_use]
    pub fn generate_env_exports(&self, toolchain_path: &Path) -> Vec<String> {
        vec![
            "export TOOLCHAINS=swift".to_string(),
            format!("export PATH=\"{}/usr/bin:$PATH\"", toolchain_path.display()),
        ]
    }
}

impl Default for SwiftConfig {
    fn default() -> Self {
        Self {
            required_version: crate::REQUIRED_SWIFT_VERSION.to_string(),
            toolchain_path: None,
            auto_configure: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_from_swift_version_file_maps_known_versions() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(".swift-version");

        fs::write(&file, "6.3.1\n").unwrap();
        let config = SwiftConfig::from_swift_version_file(dir.path()).unwrap();
        assert_eq!(config.required_version, "6.3");
        assert!(config.auto_configure);
        assert_eq!(config.toolchain_path, None);

        fs::write(&file, "6.2\n").unwrap();
        let config = SwiftConfig::from_swift_version_file(dir.path()).unwrap();
        assert_eq!(config.required_version, "6.2");
    }

    #[test]
    fn test_from_swift_version_file_passes_through_unknown() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(".swift-version"), "5.9\n").unwrap();
        let config = SwiftConfig::from_swift_version_file(dir.path()).unwrap();
        assert_eq!(config.required_version, "5.9");
    }

    #[test]
    fn test_from_swift_version_file_missing_falls_back_to_default() {
        let dir = tempfile::tempdir().unwrap();
        let config = SwiftConfig::from_swift_version_file(dir.path()).unwrap();
        assert_eq!(
            config.required_version,
            SwiftConfig::default().required_version
        );
        assert_eq!(config.required_version, crate::REQUIRED_SWIFT_VERSION);
        assert!(config.auto_configure);
        assert_eq!(config.toolchain_path, None);
    }

    #[test]
    fn test_default_uses_required_swift_version() {
        let config = SwiftConfig::default();
        assert_eq!(config.required_version, crate::REQUIRED_SWIFT_VERSION);
        assert_eq!(config.toolchain_path, None);
        assert!(config.auto_configure);
    }

    #[test]
    fn test_generate_env_exports() {
        let config = SwiftConfig::default();
        let exports = config.generate_env_exports(Path::new("/opt/swift-6.3"));
        assert_eq!(
            exports,
            vec![
                "export TOOLCHAINS=swift".to_string(),
                "export PATH=\"/opt/swift-6.3/usr/bin:$PATH\"".to_string(),
            ]
        );
    }
}
