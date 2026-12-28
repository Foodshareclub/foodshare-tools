use crate::error::{Result, SwiftError};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Represents a Swift version
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwiftVersion {
    /// Data structure.
    pub major: u32,
    /// Data structure.
    pub minor: u32,
    /// Data structure.
    pub patch: Option<u32>,
    /// Data structure.
    pub is_dev: bool,
    /// Data structure.
    pub raw: String,
}

impl SwiftVersion {
    /// Parse Swift version from string
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn parse(version_str: &str) -> Result<Self> {
        let version_str = version_str.trim();

        // Handle "Apple Swift version 6.3-dev" format
        let version_part = version_str
            .split_whitespace()
            .find(|s| s.chars().next().is_some_and(char::is_numeric))
            .ok_or_else(|| SwiftError::ParseError(version_str.to_string()))?;

        let is_dev = version_part.contains("-dev") || version_part.contains("DEVELOPMENT");
        let clean_version = version_part.split('-').next().unwrap_or(version_part);

        let parts: Vec<&str> = clean_version.split('.').collect();

        if parts.len() < 2 {
            return Err(SwiftError::ParseError(version_str.to_string()));
        }

        let major = parts[0]
            .parse()
            .map_err(|_| SwiftError::ParseError(version_str.to_string()))?;
        let minor = parts[1]
            .parse()
            .map_err(|_| SwiftError::ParseError(version_str.to_string()))?;
        let patch = parts.get(2).and_then(|p| p.parse().ok());

        Ok(Self {
            major,
            minor,
            patch,
            is_dev,
            raw: version_str.to_string(),
        })
    }

    /// Check if this version matches the required version (major.minor)
    #[must_use]
    pub fn matches(&self, required: &str) -> bool {
        let parts: Vec<&str> = required.split('.').collect();
        if parts.len() < 2 {
            return false;
        }

        let req_major: u32 = parts[0].parse().unwrap_or(0);
        let req_minor: u32 = parts[1].parse().unwrap_or(0);

        self.major == req_major && self.minor == req_minor
    }

    /// Format as major.minor
    #[must_use]
    pub fn short_version(&self) -> String {
        format!("{}.{}", self.major, self.minor)
    }
}

/// Represents a Swift toolchain installation
#[derive(Debug, Clone)]
pub struct SwiftToolchain {
    /// Data structure.
    pub version: SwiftVersion,
    /// Data structure.
    pub path: PathBuf,
    /// Data structure.
    pub is_xcode: bool,
}

impl SwiftToolchain {
    /// Detect the currently active Swift toolchain
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn detect_active() -> Result<Self> {
        let output = Command::new("swift")
            .arg("--version")
            .output()
            .map_err(|_| SwiftError::SwiftNotFound)?;

        if !output.status.success() {
            return Err(SwiftError::SwiftNotFound);
        }

        let version_str = String::from_utf8_lossy(&output.stdout);
        let version = SwiftVersion::parse(&version_str)?;

        // Try to find the swift binary path
        let swift_path = which::which("swift").map_err(|_| SwiftError::SwiftNotFound)?;

        let is_xcode = swift_path.to_string_lossy().contains("Xcode.app");

        Ok(Self {
            version,
            path: swift_path,
            is_xcode,
        })
    }

    /// Find Swift toolchain at specific path
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn from_path(toolchain_path: &Path) -> Result<Self> {
        let swift_bin = toolchain_path.join("usr/bin/swift");

        if !swift_bin.exists() {
            return Err(SwiftError::ToolchainNotFound(
                toolchain_path.display().to_string(),
            ));
        }

        let output = Command::new(&swift_bin)
            .arg("--version")
            .output()
            .map_err(|e| SwiftError::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Err(SwiftError::CommandFailed(
                "Failed to get Swift version".to_string(),
            ));
        }

        let version_str = String::from_utf8_lossy(&output.stdout);
        let version = SwiftVersion::parse(&version_str)?;

        Ok(Self {
            version,
            path: swift_bin,
            is_xcode: false,
        })
    }

    /// List all available Swift toolchains on macOS
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn list_available() -> Result<Vec<Self>> {
        let mut toolchains = Vec::new();

        // Check user toolchains
        let user_toolchains = dirs::home_dir()
            .map(|h| h.join("Library/Developer/Toolchains"))
            .filter(|p| p.exists());

        if let Some(toolchains_dir) = user_toolchains
            && let Ok(entries) = std::fs::read_dir(toolchains_dir)
        {
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|s| s.to_str()) == Some("xctoolchain")
                    && let Ok(toolchain) = Self::from_path(&entry.path())
                {
                    toolchains.push(toolchain);
                }
            }
        }

        // Check system toolchains
        let system_toolchains = Path::new("/Library/Developer/Toolchains");
        if system_toolchains.exists()
            && let Ok(entries) = std::fs::read_dir(system_toolchains)
        {
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|s| s.to_str()) == Some("xctoolchain")
                    && let Ok(toolchain) = Self::from_path(&entry.path())
                {
                    toolchains.push(toolchain);
                }
            }
        }

        Ok(toolchains)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_swift_version() {
        let version = SwiftVersion::parse(
            "Apple Swift version 6.3-dev (LLVM 478f55c39d6bc2c, Swift a15423cb66d4749)",
        )
        .unwrap();
        assert_eq!(version.major, 6);
        assert_eq!(version.minor, 3);
        assert!(version.is_dev);
    }

    #[test]
    fn test_parse_stable_version() {
        let version = SwiftVersion::parse(
            "Apple Swift version 6.2.3 (swiftlang-6.2.3.3.21 clang-1700.6.3.2)",
        )
        .unwrap();
        assert_eq!(version.major, 6);
        assert_eq!(version.minor, 2);
        assert_eq!(version.patch, Some(3));
        assert!(!version.is_dev);
    }

    #[test]
    fn test_version_matches() {
        let version = SwiftVersion::parse("6.3-dev").unwrap();
        assert!(version.matches("6.3"));
        assert!(!version.matches("6.2"));
    }

    #[test]
    fn test_parse_rejects_non_version_input() {
        assert!(matches!(
            SwiftVersion::parse(""),
            Err(SwiftError::ParseError(_))
        ));
        assert!(matches!(
            SwiftVersion::parse("no digits at all"),
            Err(SwiftError::ParseError(_))
        ));
        // A lone major number is not a version.
        assert!(matches!(
            SwiftVersion::parse("6"),
            Err(SwiftError::ParseError(_))
        ));
    }

    #[test]
    fn test_parse_development_and_trimmed_input() {
        let dev = SwiftVersion::parse("6.2-DEVELOPMENT-SNAPSHOT-2024-01-01-a").unwrap();
        assert!(dev.is_dev);
        assert_eq!(dev.short_version(), "6.2");

        let trimmed = SwiftVersion::parse("  6.2.1  ").unwrap();
        assert!(!trimmed.is_dev);
        assert_eq!(trimmed.patch, Some(1));
        // raw preserves the trimmed input verbatim.
        assert_eq!(trimmed.raw, "6.2.1");
    }

    #[test]
    fn test_short_version_drops_patch_and_dev() {
        let version = SwiftVersion::parse("6.3.2-dev").unwrap();
        assert_eq!(version.short_version(), "6.3");
    }

    #[test]
    fn test_matches_compares_major_minor_only() {
        let version = SwiftVersion::parse("6.3.2").unwrap();
        // A required string with fewer than two components never matches.
        assert!(!version.matches("6"));
        // Extra components in the required string are ignored.
        assert!(version.matches("6.3.1"));
        assert!(!version.matches("6.4"));
        // Unparseable required components fall back to 0 and never match.
        assert!(!version.matches("x.y"));
    }

    #[test]
    fn test_detect_active_or_swift_not_found() {
        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                // The detected toolchain is the one `which` resolves, and the
                // version is the one `swift --version` prints on stdout.
                assert_eq!(toolchain.path, which::which("swift").unwrap());
                assert_eq!(
                    toolchain.is_xcode,
                    toolchain.path.to_string_lossy().contains("Xcode.app")
                );
                let output = Command::new("swift").arg("--version").output().unwrap();
                let stdout = String::from_utf8_lossy(&output.stdout);
                assert!(
                    stdout.contains(toolchain.version.short_version().as_str()),
                    "detected {} not present in swift --version stdout: {stdout}",
                    toolchain.version.short_version()
                );
            }
            Err(err) => {
                // Hosts without Swift must report SwiftNotFound, nothing else.
                assert!(
                    matches!(err, SwiftError::SwiftNotFound),
                    "unexpected error: {err:?}"
                );
            }
        }
    }

    fn write_fake_swift(dir: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let bin = dir.join("usr").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let swift = bin.join("swift");
        std::fs::write(&swift, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&swift, std::fs::Permissions::from_mode(0o755)).unwrap();
        swift
    }

    #[test]
    fn test_from_path_reads_toolchain_version() {
        let dir = tempfile::tempdir().unwrap();
        let swift = write_fake_swift(
            dir.path(),
            "echo \"Apple Swift version 6.2.3 (swiftlang-6.2.3.3.21)\"",
        );
        let toolchain = SwiftToolchain::from_path(dir.path()).unwrap();
        assert_eq!(toolchain.version.short_version(), "6.2");
        assert_eq!(toolchain.version.patch, Some(3));
        assert_eq!(toolchain.path, swift);
        assert!(!toolchain.is_xcode);
    }

    #[test]
    fn test_from_path_missing_toolchain() {
        let dir = tempfile::tempdir().unwrap();
        match SwiftToolchain::from_path(dir.path()) {
            Err(SwiftError::ToolchainNotFound(path)) => {
                assert_eq!(path, dir.path().display().to_string());
            }
            other => panic!("expected ToolchainNotFound, got {other:?}"),
        }
    }

    #[test]
    fn test_from_path_command_failure() {
        let dir = tempfile::tempdir().unwrap();
        write_fake_swift(dir.path(), "exit 1");
        match SwiftToolchain::from_path(dir.path()) {
            Err(SwiftError::CommandFailed(message)) => {
                assert_eq!(message, "Failed to get Swift version");
            }
            other => panic!("expected CommandFailed, got {other:?}"),
        }
    }

    #[test]
    fn test_from_path_unparseable_output() {
        let dir = tempfile::tempdir().unwrap();
        write_fake_swift(dir.path(), "echo \"no digits here\"");
        assert!(matches!(
            SwiftToolchain::from_path(dir.path()),
            Err(SwiftError::ParseError(_))
        ));
    }

    #[test]
    fn test_list_available_entries_are_well_formed() {
        // The scan directories are host-fixed; the contract is that the call
        // never fails and every entry points at a usr/bin/swift binary that
        // is not flagged as Xcode.
        for toolchain in SwiftToolchain::list_available().unwrap() {
            assert!(
                toolchain.path.ends_with("usr/bin/swift"),
                "{}",
                toolchain.path.display()
            );
            assert!(!toolchain.is_xcode);
        }
    }
}
