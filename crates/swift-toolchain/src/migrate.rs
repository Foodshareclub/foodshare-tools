use crate::error::Result;
use colored::Colorize;
use std::path::Path;
use walkdir::WalkDir;

/// Migrates a project from one Swift version to another.
pub struct SwiftMigrator {
    from_version: String,
    to_version: String,
    dry_run: bool,
}

impl SwiftMigrator {
    #[must_use]
    /// Create a new instance.
    pub const fn new(from_version: String, to_version: String, dry_run: bool) -> Self {
        Self {
            from_version,
            to_version,
            dry_run,
        }
    }

    /// Migrate all Package.swift files to new version
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn migrate_package_files(&self, project_root: &Path) -> Result<Vec<String>> {
        let mut migrated = Vec::new();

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
            if entry.file_name() == "Package.swift" {
                let path = entry.path();
                let content = std::fs::read_to_string(path)?;

                if content.contains(&format!("swift-tools-version: {}", self.from_version)) {
                    if !self.dry_run {
                        let new_content = content.replace(
                            &format!("swift-tools-version: {}", self.from_version),
                            &format!("swift-tools-version: {}", self.to_version),
                        );
                        std::fs::write(path, new_content)?;
                    }
                    migrated.push(path.display().to_string());
                }
            }
        }

        Ok(migrated)
    }

    /// Migrate Xcode project files
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn migrate_xcode_projects(&self, project_root: &Path) -> Result<Vec<String>> {
        let mut migrated = Vec::new();

        for entry in WalkDir::new(project_root)
            .max_depth(3)
            .follow_links(false)
            .into_iter()
            .filter_map(std::result::Result::ok)
        {
            if entry.path().extension().and_then(|s| s.to_str()) == Some("xcodeproj") {
                let pbxproj = entry.path().join("project.pbxproj");
                if pbxproj.exists() {
                    let content = std::fs::read_to_string(&pbxproj)?;

                    if content.contains(&format!("SWIFT_VERSION = {};", self.from_version)) {
                        if !self.dry_run {
                            let new_content = content.replace(
                                &format!("SWIFT_VERSION = {};", self.from_version),
                                &format!("SWIFT_VERSION = {};", self.to_version),
                            );
                            std::fs::write(&pbxproj, new_content)?;
                        }
                        migrated.push(entry.path().display().to_string());
                    }
                }
            }
        }

        Ok(migrated)
    }

    /// Migrate documentation files
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn migrate_documentation(&self, project_root: &Path) -> Result<Vec<String>> {
        let mut migrated = Vec::new();

        for entry in WalkDir::new(project_root)
            .max_depth(3)
            .follow_links(false)
            .into_iter()
            .filter_map(std::result::Result::ok)
        {
            if let Some(ext) = entry.path().extension()
                && (ext == "md" || ext == "sh")
            {
                let path = entry.path();
                let content = std::fs::read_to_string(path)?;

                let patterns = vec![
                    format!("Swift {}", self.from_version),
                    format!("swift {}", self.from_version),
                    format!("swift-tools-version: {}", self.from_version),
                ];

                let mut needs_update = false;
                for pattern in &patterns {
                    if content.contains(pattern) {
                        needs_update = true;
                        break;
                    }
                }

                if needs_update && !self.dry_run {
                    let mut new_content = content;
                    for pattern in &patterns {
                        let replacement = pattern.replace(&self.from_version, &self.to_version);
                        new_content = new_content.replace(pattern, &replacement);
                    }
                    std::fs::write(path, new_content)?;
                    migrated.push(path.display().to_string());
                } else if needs_update {
                    migrated.push(path.display().to_string());
                }
            }
        }

        Ok(migrated)
    }

    /// Run full migration
    ///
    /// # Errors
    ///
    /// Returns an error when the Swift toolchain information cannot be read or applied.
    pub fn run(&self, project_root: &Path) -> Result<()> {
        println!(
            "\n{} {} → {}",
            "🔄 Migrating Swift version:".bold(),
            self.from_version.cyan(),
            self.to_version.green()
        );

        if self.dry_run {
            println!("{}", "  (Dry run - no files will be modified)".yellow());
        }
        println!();

        println!("{}", "📝 Migrating Package.swift files...".bold());
        let package_files = self.migrate_package_files(project_root)?;
        for file in &package_files {
            println!("  {} {}", "✓".green(), file);
        }
        println!("  {} files", package_files.len());
        println!();

        println!("{}", "🎯 Migrating Xcode projects...".bold());
        let xcode_projects = self.migrate_xcode_projects(project_root)?;
        for proj in &xcode_projects {
            println!("  {} {}", "✓".green(), proj);
        }
        println!("  {} projects", xcode_projects.len());
        println!();

        println!("{}", "📚 Migrating documentation...".bold());
        let docs = self.migrate_documentation(project_root)?;
        for doc in &docs {
            println!("  {} {}", "✓".green(), doc);
        }
        println!("  {} files", docs.len());
        println!();

        if self.dry_run {
            println!(
                "{}",
                "✅ Dry run complete! Run without --dry-run to apply changes."
                    .green()
                    .bold()
            );
        } else {
            println!("{}", "✅ Migration complete!".green().bold());
            println!();
            println!("Next steps:");
            println!("  1. Clean build artifacts: rm -rf .build */build");
            println!("  2. Verify: fs-app swift verify");
            println!("  3. Test builds: swift build");
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    /// The walkers skip dot-named roots, so the fixture lives one level
    /// below the tempdir. The guard must outlive the returned path.
    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        fs::create_dir_all(&project).unwrap();
        (dir, project)
    }

    fn sorted(mut paths: Vec<String>) -> Vec<String> {
        paths.sort();
        paths
    }

    #[test]
    fn test_migrate_package_files_rewrites_matching_manifests() {
        let (_dir, project) = fixture();
        fs::write(
            project.join("Package.swift"),
            "// swift-tools-version: 6.2\nimport PackageDescription\n",
        )
        .unwrap();
        fs::create_dir_all(project.join("nested")).unwrap();
        fs::write(
            project.join("nested/Package.swift"),
            "// swift-tools-version: 6.2\n",
        )
        .unwrap();

        let migrator = SwiftMigrator::new("6.2".to_string(), "6.3".to_string(), false);
        let migrated = migrator.migrate_package_files(&project).unwrap();
        assert_eq!(migrated.len(), 2);
        for path in [
            &project.join("Package.swift"),
            &project.join("nested/Package.swift"),
        ] {
            let content = fs::read_to_string(path).unwrap();
            assert!(content.contains("swift-tools-version: 6.3"), "{content}");
            assert!(!content.contains("6.2"), "{content}");
        }
    }

    #[test]
    fn test_migrate_package_files_dry_run_leaves_files_untouched() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, "// swift-tools-version: 6.2\n").unwrap();

        let migrator = SwiftMigrator::new("6.2".to_string(), "6.3".to_string(), true);
        let migrated = migrator.migrate_package_files(&project).unwrap();
        assert_eq!(sorted(migrated), vec![manifest.display().to_string()]);
        assert!(
            fs::read_to_string(&manifest)
                .unwrap()
                .contains("swift-tools-version: 6.2")
        );
    }

    #[test]
    fn test_migrate_package_files_skips_excluded_and_non_matching() {
        let (_dir, project) = fixture();
        for excluded in [
            ".hidden",
            "build",
            "SourcePackages",
            "swift-android-contributions",
        ] {
            fs::create_dir_all(project.join(excluded)).unwrap();
            fs::write(
                project.join(excluded).join("Package.swift"),
                "// swift-tools-version: 6.2\n",
            )
            .unwrap();
        }
        fs::create_dir_all(project.join("other")).unwrap();
        fs::write(
            project.join("other/Package.swift"),
            "// swift-tools-version: 5.9\n",
        )
        .unwrap();

        let migrator = SwiftMigrator::new("6.2".to_string(), "6.3".to_string(), false);
        let migrated = migrator.migrate_package_files(&project).unwrap();
        assert!(migrated.is_empty(), "{migrated:?}");
        assert!(
            fs::read_to_string(project.join("build/Package.swift"))
                .unwrap()
                .contains("6.2")
        );
        assert!(
            fs::read_to_string(project.join("other/Package.swift"))
                .unwrap()
                .contains("5.9")
        );
    }

    #[test]
    fn test_migrate_xcode_projects_rewrites_pbxproj() {
        let (_dir, project) = fixture();
        let app = project.join("App.xcodeproj");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("project.pbxproj"), "SWIFT_VERSION = 6.2;\n").unwrap();
        // An .xcodeproj without a pbxproj is skipped.
        fs::create_dir_all(project.join("Empty.xcodeproj")).unwrap();

        let migrator = SwiftMigrator::new("6.2".to_string(), "6.3".to_string(), false);
        let migrated = migrator.migrate_xcode_projects(&project).unwrap();
        assert_eq!(sorted(migrated), vec![app.display().to_string()]);
        let content = fs::read_to_string(app.join("project.pbxproj")).unwrap();
        assert!(content.contains("SWIFT_VERSION = 6.3;"), "{content}");
        assert!(!content.contains("6.2"), "{content}");
    }

    #[test]
    fn test_migrate_documentation_updates_md_and_sh_only() {
        let (_dir, project) = fixture();
        fs::write(
            project.join("README.md"),
            "Use Swift 6.2 and swift 6.2 tooling.\n",
        )
        .unwrap();
        fs::write(
            project.join("setup.sh"),
            "#!/bin/sh\n# swift-tools-version: 6.2\n",
        )
        .unwrap();
        fs::write(project.join("notes.txt"), "Swift 6.2 mention\n").unwrap();

        let dry = SwiftMigrator::new("6.2".to_string(), "6.3".to_string(), true);
        let reported = dry.migrate_documentation(&project).unwrap();
        assert_eq!(
            sorted(reported),
            vec![
                project.join("README.md").display().to_string(),
                project.join("setup.sh").display().to_string()
            ]
        );
        assert!(
            fs::read_to_string(project.join("README.md"))
                .unwrap()
                .contains("Swift 6.2")
        );

        let apply = SwiftMigrator::new("6.2".to_string(), "6.3".to_string(), false);
        let migrated = apply.migrate_documentation(&project).unwrap();
        assert_eq!(migrated.len(), 2);
        let readme = fs::read_to_string(project.join("README.md")).unwrap();
        assert!(
            readme.contains("Swift 6.3") && readme.contains("swift 6.3"),
            "{readme}"
        );
        assert!(!readme.contains("6.2"), "{readme}");
        let setup = fs::read_to_string(project.join("setup.sh")).unwrap();
        assert!(setup.contains("swift-tools-version: 6.3"), "{setup}");
        assert!(
            fs::read_to_string(project.join("notes.txt"))
                .unwrap()
                .contains("Swift 6.2")
        );
    }

    #[test]
    fn test_run_dry_run_then_apply() {
        let (_dir, project) = fixture();
        let manifest = project.join("Package.swift");
        fs::write(&manifest, "// swift-tools-version: 6.2\n").unwrap();

        SwiftMigrator::new("6.2".to_string(), "6.3".to_string(), true)
            .run(&project)
            .unwrap();
        assert!(
            fs::read_to_string(&manifest)
                .unwrap()
                .contains("swift-tools-version: 6.2")
        );

        SwiftMigrator::new("6.2".to_string(), "6.3".to_string(), false)
            .run(&project)
            .unwrap();
        assert!(
            fs::read_to_string(&manifest)
                .unwrap()
                .contains("swift-tools-version: 6.3")
        );
    }
}
