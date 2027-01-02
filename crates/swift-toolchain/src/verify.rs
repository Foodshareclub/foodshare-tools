use crate::detect::SwiftToolchain;
use crate::error::{Result, SwiftError};
use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
/// What a `Package.swift` declares.
pub struct PackageSwiftInfo {
    /// Data structure.
    pub path: PathBuf,
    /// Data structure.
    pub tools_version: String,
    /// Data structure.
    pub matches_required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// What an Xcode project declares.
pub struct XcodeProjectInfo {
    /// Data structure.
    pub path: PathBuf,
    /// Data structure.
    pub swift_version: String,
    /// Data structure.
    pub configuration_count: usize,
    /// Data structure.
    pub matches_required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// The verification result for a repository.
pub struct VerificationReport {
    /// Data structure.
    pub installed_version: String,
    /// Data structure.
    pub required_version: String,
    /// Data structure.
    pub active_toolchain: String,
    /// Data structure.
    pub package_files: Vec<PackageSwiftInfo>,
    /// Data structure.
    pub xcode_projects: Vec<XcodeProjectInfo>,
    /// Data structure.
    pub all_match: bool,
    /// Data structure.
    pub issues: Vec<String>,
}

impl VerificationReport {
    /// Verify Swift version consistency across the project
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn generate(project_root: &Path, required_version: &str) -> Result<Self> {
        let toolchain = SwiftToolchain::detect_active()?;
        let installed_version = toolchain.version.short_version();
        let active_toolchain = toolchain.path.display().to_string();

        let mut package_files = Vec::new();
        let mut xcode_projects = Vec::new();
        let mut issues = Vec::new();

        // Find all Package.swift files
        for entry in WalkDir::new(project_root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                !name.starts_with('.')
                    && name != "build"
                    && name != "SourcePackages"
                    && name != "swift-android-contributions"
            })
            .filter_map(std::result::Result::ok)
        {
            if entry.file_name() == "Package.swift"
                && let Ok(info) = Self::check_package_swift(entry.path(), required_version)
            {
                if !info.matches_required {
                    issues.push(format!(
                        "Package.swift at {} uses version {} (expected {})",
                        entry.path().display(),
                        info.tools_version,
                        required_version
                    ));
                }
                package_files.push(info);
            }
        }

        // Find Xcode projects
        for entry in WalkDir::new(project_root)
            .max_depth(3)
            .follow_links(false)
            .into_iter()
            .filter_map(std::result::Result::ok)
        {
            if entry.path().extension().and_then(|s| s.to_str()) == Some("xcodeproj")
                && let Ok(info) = Self::check_xcode_project(entry.path(), required_version)
            {
                if !info.matches_required {
                    issues.push(format!(
                        "Xcode project at {} uses version {} (expected {})",
                        entry.path().display(),
                        info.swift_version,
                        required_version
                    ));
                }
                xcode_projects.push(info);
            }
        }

        // Check if installed version matches required
        if !toolchain.version.matches(required_version) {
            issues.push(format!(
                "Installed Swift version {installed_version} does not match required version {required_version}"
            ));
        }

        let all_match = issues.is_empty();

        Ok(Self {
            installed_version,
            required_version: required_version.to_string(),
            active_toolchain,
            package_files,
            xcode_projects,
            all_match,
            issues,
        })
    }

    fn check_package_swift(path: &Path, required_version: &str) -> Result<PackageSwiftInfo> {
        let content = std::fs::read_to_string(path)?;

        // Extract swift-tools-version from first line
        let tools_version = content
            .lines()
            .next()
            .and_then(|line| {
                if line.contains("swift-tools-version") {
                    line.split(':').nth(1).map(|v| v.trim().to_string())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| "unknown".to_string());

        let matches_required = tools_version.starts_with(required_version);

        Ok(PackageSwiftInfo {
            path: path.to_path_buf(),
            tools_version,
            matches_required,
        })
    }

    fn check_xcode_project(path: &Path, required_version: &str) -> Result<XcodeProjectInfo> {
        let pbxproj = path.join("project.pbxproj");
        if !pbxproj.exists() {
            return Err(SwiftError::InvalidPackageFile(
                "project.pbxproj not found".to_string(),
            ));
        }

        let content = std::fs::read_to_string(&pbxproj)?;

        // Count SWIFT_VERSION occurrences
        let mut swift_versions = Vec::new();
        for line in content.lines() {
            if line.contains("SWIFT_VERSION = ")
                && let Some(version) = line.split("SWIFT_VERSION = ").nth(1)
            {
                let version = version.trim_end_matches(';').trim();
                swift_versions.push(version.to_string());
            }
        }

        let configuration_count = swift_versions.len();
        let swift_version = swift_versions
            .first()
            .cloned()
            .unwrap_or_else(|| "unknown".to_string());
        let matches_required = swift_version.starts_with(required_version);

        Ok(XcodeProjectInfo {
            path: path.to_path_buf(),
            swift_version,
            configuration_count,
            matches_required,
        })
    }

    /// Print the verification report to console
    pub fn print(&self) {
        println!("\n{}", "🔍 Swift Version Verification".bold());
        println!("{}", "==============================".bold());
        println!();

        println!("📦 Installed Swift: {}", self.installed_version.cyan());
        println!("🎯 Required Version: {}", self.required_version.cyan());
        println!("🔧 Active Toolchain: {}", self.active_toolchain.dimmed());
        println!();

        println!("{}", "📄 Package.swift Files:".bold());
        for pkg in &self.package_files {
            let status = if pkg.matches_required {
                "✓".green()
            } else {
                "✗".red()
            };
            println!(
                "  {} {} ({})",
                status,
                pkg.path.display(),
                pkg.tools_version
            );
        }
        println!();

        if !self.xcode_projects.is_empty() {
            println!("{}", "🎯 Xcode Projects:".bold());
            for proj in &self.xcode_projects {
                let status = if proj.matches_required {
                    "✓".green()
                } else {
                    "✗".red()
                };
                println!(
                    "  {} {} ({}, {} configurations)",
                    status,
                    proj.path.display(),
                    proj.swift_version,
                    proj.configuration_count
                );
            }
            println!();
        }

        if self.all_match {
            println!("{}", "✅ All versions match!".green().bold());
        } else {
            println!("{}", "❌ Version mismatches detected:".red().bold());
            for issue in &self.issues {
                println!("  • {}", issue.red());
            }
        }
        println!();
    }

    /// Export report as JSON
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn to_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| SwiftError::Config(e.to_string()))
    }
}

#[cfg(test)]
#[allow(clippy::pedantic, clippy::wildcard_imports)]
mod tests {
    use super::*;
    use std::fs;

    /// The walkers skip dot-named roots, so the fixture lives one level
    /// below the tempdir. The guard must outlive the returned path.
    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        fs::create_dir_all(&project).unwrap();
        (dir, project)
    }

    #[test]
    fn test_check_package_swift_extracts_tools_version() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(
            &manifest,
            "// swift-tools-version: 6.2\nimport PackageDescription\n",
        )
        .unwrap();

        let info = VerificationReport::check_package_swift(&manifest, "6.2").unwrap();
        assert_eq!(info.tools_version, "6.2");
        assert!(info.matches_required);
        assert_eq!(info.path, manifest);

        // Matching is a prefix check on the tools version.
        let mismatched = VerificationReport::check_package_swift(&manifest, "6.3").unwrap();
        assert!(!mismatched.matches_required);

        // A manifest without the directive reports "unknown".
        let bare = project.join("Bare.swift");
        fs::write(&bare, "import PackageDescription\n").unwrap();
        let unknown = VerificationReport::check_package_swift(&bare, "6.2").unwrap();
        assert_eq!(unknown.tools_version, "unknown");
        assert!(!unknown.matches_required);
    }

    #[test]
    fn test_check_xcode_project_counts_and_reads_versions() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        fs::write(
            app.join("project.pbxproj"),
            "buildSettings = {\nSWIFT_VERSION = 6.2;\n};\nOTHER = {\nSWIFT_VERSION = 6.2;\n};\n",
        )
        .unwrap();

        let info = VerificationReport::check_xcode_project(&app, "6.2").unwrap();
        assert_eq!(info.swift_version, "6.2");
        assert_eq!(info.configuration_count, 2);
        assert!(info.matches_required);
        assert_eq!(info.path, app);

        // A project without a pbxproj is an invalid-package error.
        fs::create_dir_all(project.join("Empty.xcodeproj")).unwrap();
        assert!(matches!(
            VerificationReport::check_xcode_project(&project.join("Empty.xcodeproj"), "6.2"),
            Err(SwiftError::InvalidPackageFile(_))
        ));
    }

    #[test]
    fn test_to_json_round_trips() {
        let report = VerificationReport {
            installed_version: "6.2".to_string(),
            required_version: "6.3".to_string(),
            active_toolchain: "/usr/bin/swift".to_string(),
            package_files: vec![PackageSwiftInfo {
                path: PathBuf::from("/pkg/Package.swift"),
                tools_version: "6.2".to_string(),
                matches_required: false,
            }],
            xcode_projects: vec![],
            all_match: false,
            issues: vec!["mismatch".to_string()],
        };
        let json = report.to_json().unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["installed_version"], "6.2");
        assert_eq!(parsed["required_version"], "6.3");
        assert_eq!(parsed["package_files"][0]["tools_version"], "6.2");
        assert_eq!(parsed["issues"][0], "mismatch");
        assert_eq!(parsed["all_match"], false);
    }

    #[test]
    fn test_print_smoke() {
        let report = VerificationReport {
            installed_version: "6.2".to_string(),
            required_version: "6.2".to_string(),
            active_toolchain: "/usr/bin/swift".to_string(),
            package_files: vec![],
            xcode_projects: vec![],
            all_match: true,
            issues: vec![],
        };
        report.print();
    }

    #[test]
    fn test_generate_tracks_installed_version_and_issues() {
        let toolchain = match SwiftToolchain::detect_active() {
            Ok(toolchain) => toolchain,
            // Hosts without Swift: generate must surface SwiftNotFound.
            Err(err) => {
                assert!(matches!(err, SwiftError::SwiftNotFound));
                let (_dir, project) = fixture();
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
                return;
            }
        };
        let installed = toolchain.version.short_version();

        let (_dir, project) = fixture();
        fs::write(
            project.join("Package.swift"),
            format!("// swift-tools-version: {installed}\n"),
        )
        .unwrap();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        fs::write(
            app.join("project.pbxproj"),
            format!("SWIFT_VERSION = {installed};\n"),
        )
        .unwrap();

        // Everything pinned to the installed version: clean report.
        let clean = VerificationReport::generate(&project, &installed).unwrap();
        assert_eq!(clean.installed_version, installed);
        assert_eq!(clean.required_version, installed);
        assert_eq!(clean.active_toolchain, toolchain.path.display().to_string());
        assert_eq!(clean.package_files.len(), 1);
        assert!(clean.package_files[0].matches_required);
        assert_eq!(clean.xcode_projects.len(), 1);
        assert!(clean.xcode_projects[0].matches_required);
        assert!(clean.all_match);
        assert_eq!(clean.issues.len(), 0);

        // Required version nobody installed: mismatch issues, not all_match.
        let drifted = VerificationReport::generate(&project, "9.9").unwrap();
        assert!(!drifted.all_match);
        // Exactly three: package mismatch, Xcode mismatch, installed mismatch.
        assert_eq!(drifted.issues.len(), 3);
        assert!(
            drifted
                .issues
                .iter()
                .any(|issue| issue.contains("Installed Swift version"))
        );
        assert!(
            drifted
                .issues
                .iter()
                .any(|issue| issue.contains("Package.swift"))
        );
        assert!(
            drifted
                .issues
                .iter()
                .any(|issue| issue.contains("Xcode project"))
        );
    }

    #[test]
    fn test_check_package_swift_missing_file_is_io_error() {
        let (_dir, project) = fixture();
        let missing = project.join("Package.swift");
        let res = VerificationReport::check_package_swift(&missing, "6.2");
        assert!(res.is_err());
    }

    #[test]
    fn test_check_package_swift_empty_file_unknown() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, "").unwrap();
        let info = VerificationReport::check_package_swift(&manifest, "6.2").unwrap();
        assert_eq!(info.tools_version, "unknown");
        assert!(!info.matches_required);
    }

    #[test]
    fn test_check_package_swift_directive_on_second_line_unknown() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(
            &manifest,
            "import PackageDescription\n// swift-tools-version: 6.2\n",
        )
        .unwrap();
        let info = VerificationReport::check_package_swift(&manifest, "6.2").unwrap();
        assert_eq!(info.tools_version, "unknown"); // QUIRK: only first line is read
    }

    #[test]
    fn test_check_package_swift_directive_without_colon_unknown() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, "// swift-tools-version 6.2\n").unwrap();
        let info = VerificationReport::check_package_swift(&manifest, "6.2").unwrap();
        assert_eq!(info.tools_version, "unknown"); // QUIRK: requires split(':')
    }

    #[test]
    fn test_check_package_swift_trailing_content_after_version() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, "// swift-tools-version: 6.2 // comment\n").unwrap();
        let info = VerificationReport::check_package_swift(&manifest, "6.2").unwrap();
        assert_eq!(info.tools_version, "6.2 // comment"); // QUIRK: kept verbatim
        assert!(info.matches_required);
    }

    #[test]
    fn test_check_package_swift_prefix_match_quirk() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, "// swift-tools-version: 6.30\n").unwrap();
        let info = VerificationReport::check_package_swift(&manifest, "6.3").unwrap();
        assert!(info.matches_required); // QUIRK: starts_with prefix match
    }

    #[test]
    fn test_check_package_swift_crlf_and_whitespace_trim() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, "// swift-tools-version:   6.2   \r\n").unwrap();
        let info = VerificationReport::check_package_swift(&manifest, "6.2").unwrap();
        assert_eq!(info.tools_version, "6.2");
        assert!(info.matches_required);
    }

    #[test]
    fn test_check_package_swift_non_utf8_is_io_error() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, [0xFF, 0xFE, 0x00]).unwrap();
        let res = VerificationReport::check_package_swift(&manifest, "6.2");
        assert!(res.is_err());
    }

    #[test]
    fn test_check_package_swift_relative_path_preserved() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, "// swift-tools-version: 6.2\n").unwrap();
        let info = VerificationReport::check_package_swift(&manifest, "6.2").unwrap();
        assert_eq!(info.path, manifest);
    }

    #[test]
    fn test_check_xcode_project_non_utf8_pbxproj_is_io_error() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("project.pbxproj"), [0xFF, 0xFE, 0x00]).unwrap();
        let res = VerificationReport::check_xcode_project(&app, "6.2");
        assert!(res.is_err());
    }

    #[test]
    fn test_check_xcode_project_no_swift_version_lines_unknown_zero_count() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("project.pbxproj"), "/* no swift version here */\n").unwrap();
        let info = VerificationReport::check_xcode_project(&app, "6.2").unwrap();
        assert_eq!(info.swift_version, "unknown");
        assert_eq!(info.configuration_count, 0);
        assert!(!info.matches_required);
    }

    #[test]
    fn test_check_xcode_project_first_version_wins_count_all() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        fs::write(
            app.join("project.pbxproj"),
            "SWIFT_VERSION = 6.2;\nSWIFT_VERSION = 6.3;\n",
        )
        .unwrap();
        let info = VerificationReport::check_xcode_project(&app, "6.2").unwrap();
        assert_eq!(info.swift_version, "6.2");
        assert_eq!(info.configuration_count, 2);
        assert!(info.matches_required);
    }

    #[test]
    fn test_check_xcode_project_spacing_variants_missed() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        // QUIRK: requires exact \"SWIFT_VERSION = \"
        fs::write(
            app.join("project.pbxproj"),
            "SWIFT_VERSION=6.2;\nSWIFT_VERSION =6.2;\n",
        )
        .unwrap();
        let info = VerificationReport::check_xcode_project(&app, "6.2").unwrap();
        assert_eq!(info.swift_version, "unknown");
        assert_eq!(info.configuration_count, 0);
    }

    #[test]
    fn test_check_xcode_project_trailing_semicolon_and_comment_quirk() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        fs::write(
            app.join("project.pbxproj"),
            "SWIFT_VERSION = 6.2; // comment\n",
        )
        .unwrap();
        let info = VerificationReport::check_xcode_project(&app, "6.2").unwrap();
        assert_eq!(info.swift_version, "6.2; // comment");
    }

    #[test]
    fn test_check_xcode_project_prefix_match_quirk() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("project.pbxproj"), "SWIFT_VERSION = 6.30;\n").unwrap();
        let info = VerificationReport::check_xcode_project(&app, "6.3").unwrap();
        assert!(info.matches_required); // QUIRK: prefix match
    }

    #[test]
    fn test_check_xcode_project_path_is_file_invalid_package() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::write(&app, "not a dir").unwrap();
        let res = VerificationReport::check_xcode_project(&app, "6.2");
        assert!(matches!(res, Err(SwiftError::InvalidPackageFile(_))));
    }

    #[test]
    fn test_generate_skips_excluded_dirs() {
        let (_dir, project) = fixture();
        for excluded in &[
            ".git",
            "build",
            "SourcePackages",
            "swift-android-contributions",
        ] {
            let p = project.join(excluded);
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("Package.swift"), "// swift-tools-version: 1.0\n").unwrap();
        }

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert!(report.package_files.is_empty());
                assert!(report.issues.is_empty());
            }
            Err(_) => {
                let report = VerificationReport::generate(&project, "6.2");
                assert!(matches!(report, Err(SwiftError::SwiftNotFound)));
            }
        }
    }

    #[test]
    fn test_generate_case_sensitive_exclusions_and_names() {
        let (_dir, project) = fixture();
        let build_dir = project.join("Build");
        fs::create_dir_all(&build_dir).unwrap();
        fs::write(
            build_dir.join("Package.swift"),
            "// swift-tools-version: 6.2\n",
        )
        .unwrap();

        let lowercase_pkg = project.join("package.swift");
        fs::write(&lowercase_pkg, "// swift-tools-version: 6.2\n").unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert_eq!(report.package_files.len(), 1);
                assert!(
                    report.package_files[0]
                        .path
                        .ends_with("Build/Package.swift")
                );
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_nested_package_unbounded_depth() {
        let (_dir, project) = fixture();
        let nested = project.join("a/b/c/d/e");
        fs::create_dir_all(&nested).unwrap();
        let manifest = nested.join("Package.swift");
        fs::write(&manifest, "// swift-tools-version: 6.2\n").unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert_eq!(report.package_files.len(), 1);
                assert_eq!(report.package_files[0].path, manifest);
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_xcode_max_depth_boundary() {
        let (_dir, project) = fixture();
        let app_d2 = project.join("App2.xcodeproj");
        fs::create_dir_all(&app_d2).unwrap();
        fs::write(app_d2.join("project.pbxproj"), "SWIFT_VERSION = 6.2;\n").unwrap();

        let app_d4 = project.join("a/b/c/App4.xcodeproj");
        fs::create_dir_all(&app_d4).unwrap();
        fs::write(app_d4.join("project.pbxproj"), "SWIFT_VERSION = 6.2;\n").unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert!(report.xcode_projects.iter().any(|p| p.path == app_d2));
                assert!(!report.xcode_projects.iter().any(|p| p.path == app_d4));
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_xcode_in_hidden_and_build_dirs_found() {
        let (_dir, project) = fixture();
        let hidden_app = project.join(".hidden.xcodeproj");
        fs::create_dir_all(&hidden_app).unwrap();
        fs::write(hidden_app.join("project.pbxproj"), "SWIFT_VERSION = 6.2;\n").unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert!(report.xcode_projects.iter().any(|p| p.path == hidden_app));
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_corrupt_manifest_silently_dropped() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, [0xFF, 0xFE]).unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert!(report.package_files.is_empty());
                assert!(report.issues.is_empty());
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_empty_xcodeproj_silently_dropped() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert!(report.xcode_projects.is_empty());
                assert!(report.issues.is_empty());
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_nonexistent_root_vacuous_all_match() {
        let non_existent = Path::new("/nonexistent/path/for/foodshare/swift/verify");
        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(non_existent, &installed).unwrap();
                assert!(report.package_files.is_empty());
                assert!(report.xcode_projects.is_empty());
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(non_existent, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_empty_tree_vacuous_all_match() {
        let (_dir, project) = fixture();
        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert!(report.package_files.is_empty());
                assert!(report.xcode_projects.is_empty());
                assert!(report.issues.is_empty());
                assert!(report.all_match);
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_installed_major_minor_match_ignores_patch_and_single_part_required_fails() {
        let (_dir, project) = fixture();
        match SwiftToolchain::detect_active() {
            Ok(_toolchain) => {
                let report = VerificationReport::generate(&project, "6").unwrap();
                assert!(!report.all_match);
                assert!(
                    report
                        .issues
                        .iter()
                        .any(|i| i.contains("does not match required version"))
                );
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_issue_text_exact_formats() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, "// swift-tools-version: 5.0\n").unwrap();

        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("project.pbxproj"), "SWIFT_VERSION = 5.0;\n").unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert!(!report.all_match);
                assert!(
                    report
                        .issues
                        .iter()
                        .any(|i| i.starts_with("Package.swift at"))
                );
                assert!(
                    report
                        .issues
                        .iter()
                        .any(|i| i.starts_with("Xcode project at"))
                );
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_generate_xcodeproj_file_not_dir_swallowed() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::write(&app, "not a directory").unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert!(report.xcode_projects.is_empty());
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn test_generate_symlinked_dir_not_traversed() {
        let (_dir, project) = fixture();
        let target_dir = _dir.path().join("target_dir");
        fs::create_dir_all(&target_dir).unwrap();
        fs::write(
            target_dir.join("Package.swift"),
            "// swift-tools-version: 6.2\n",
        )
        .unwrap();

        let link_dir = project.join("symlink_dir");
        std::os::unix::fs::symlink(&target_dir, &link_dir).unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert!(report.package_files.is_empty());
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn test_generate_symlinked_manifest_file_read_through() {
        let (_dir, project) = fixture();
        let real_manifest = _dir.path().join("Real.swift");
        fs::write(&real_manifest, "// swift-tools-version: 6.2\n").unwrap();

        let link_manifest = project.join("Package.swift");
        std::os::unix::fs::symlink(&real_manifest, &link_manifest).unwrap();

        match SwiftToolchain::detect_active() {
            Ok(toolchain) => {
                let installed = toolchain.version.short_version();
                let report = VerificationReport::generate(&project, &installed).unwrap();
                assert_eq!(report.package_files.len(), 1);
                assert_eq!(report.package_files[0].tools_version, "6.2");
            }
            Err(_) => {
                assert!(matches!(
                    VerificationReport::generate(&project, "6.2"),
                    Err(SwiftError::SwiftNotFound)
                ));
            }
        }
    }

    #[test]
    fn test_print_smoke_populated_mismatch() {
        let report = VerificationReport {
            installed_version: "6.2".to_string(),
            required_version: "6.3".to_string(),
            active_toolchain: "/usr/bin/swift".to_string(),
            package_files: vec![PackageSwiftInfo {
                path: PathBuf::from("/pkg/Package.swift"),
                tools_version: "6.2".to_string(),
                matches_required: false,
            }],
            xcode_projects: vec![XcodeProjectInfo {
                path: PathBuf::from("/app/App.xcodeproj"),
                swift_version: "6.2".to_string(),
                configuration_count: 2,
                matches_required: false,
            }],
            all_match: false,
            issues: vec![
                "Package.swift mismatch".to_string(),
                "Xcode project mismatch".to_string(),
                "Installed version mismatch".to_string(),
            ],
        };
        report.print();
    }

    #[test]
    fn test_to_json_deserialize_round_trip() {
        let report = VerificationReport {
            installed_version: "6.2".to_string(),
            required_version: "6.2".to_string(),
            active_toolchain: "/usr/bin/swift".to_string(),
            package_files: vec![PackageSwiftInfo {
                path: PathBuf::from("/pkg/Package.swift"),
                tools_version: "6.2".to_string(),
                matches_required: true,
            }],
            xcode_projects: vec![],
            all_match: true,
            issues: vec![],
        };
        let json = report.to_json().unwrap();
        let deserialized: VerificationReport = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.installed_version, report.installed_version);
        assert_eq!(deserialized.required_version, report.required_version);
        assert_eq!(deserialized.all_match, report.all_match);
        assert_eq!(deserialized.package_files.len(), 1);
        assert_eq!(deserialized.package_files[0].tools_version, "6.2");
    }

    #[test]
    fn test_to_json_empty_vectors_and_pretty_indent() {
        let report = VerificationReport {
            installed_version: "6.2".to_string(),
            required_version: "6.2".to_string(),
            active_toolchain: "/usr/bin/swift".to_string(),
            package_files: vec![],
            xcode_projects: vec![],
            all_match: true,
            issues: vec![],
        };
        let json = report.to_json().unwrap();
        assert!(json.contains("  \"installed_version\":"));
    }

    #[test]
    fn test_to_json_package_and_xcode_info_serde_round_trip() {
        let pkg = PackageSwiftInfo {
            path: PathBuf::from("Package.swift"),
            tools_version: "6.2".to_string(),
            matches_required: true,
        };
        let pkg_json = serde_json::to_string(&pkg).unwrap();
        let pkg_de: PackageSwiftInfo = serde_json::from_str(&pkg_json).unwrap();
        assert_eq!(pkg_de.tools_version, pkg.tools_version);

        let proj = XcodeProjectInfo {
            path: PathBuf::from("App.xcodeproj"),
            swift_version: "6.2".to_string(),
            configuration_count: 1,
            matches_required: true,
        };
        let proj_json = serde_json::to_string(&proj).unwrap();
        let proj_de: XcodeProjectInfo = serde_json::from_str(&proj_json).unwrap();
        assert_eq!(proj_de.swift_version, proj.swift_version);
        assert_eq!(proj_de.configuration_count, 1);
    }
}
