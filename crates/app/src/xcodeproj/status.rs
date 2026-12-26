//! Health-check result type.

use std::path::PathBuf;

/// Results of an Xcode project health check
#[derive(Debug)]
pub struct ProjectStatus {
    /// Total number of files in all build phases
    pub total_build_files: usize,
    /// Number of files found on disk but missing from the project
    pub missing_files: usize,
    /// Number of project references pointing to non-existent files
    pub broken_references: usize,
    /// Number of duplicate build file entries for the same file
    pub duplicate_references: usize,
    /// Paths to files found on disk that should be in the project
    pub missing_file_paths: Vec<PathBuf>,
    /// Paths for which the project has a broken reference
    pub broken_reference_paths: Vec<String>,
}

impl ProjectStatus {
    /// Returns true if the project has no missing, broken, or duplicate files
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.missing_files == 0 && self.broken_references == 0 && self.duplicate_references == 0
    }

    /// Print the project status to stdout with formatted output
    pub fn print(&self) {
        use owo_colors::OwoColorize;

        println!("{}", "Xcode Project Status".bold());
        println!();
        println!("  Total build files: {}", self.total_build_files);

        if self.missing_files > 0 {
            println!("  {} Missing files: {}", "⚠".yellow(), self.missing_files);
        } else {
            println!("  {} No missing files", "✓".green());
        }

        if self.broken_references > 0 {
            println!(
                "  {} Broken references: {}",
                "⚠".yellow(),
                self.broken_references
            );
        } else {
            println!("  {} No broken references", "✓".green());
        }

        if self.duplicate_references > 0 {
            println!(
                "  {} Duplicate references: {}",
                "⚠".yellow(),
                self.duplicate_references
            );
        } else {
            println!("  {} No duplicates", "✓".green());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_project_status_is_clean() {
        let status = ProjectStatus {
            total_build_files: 100,
            missing_files: 0,
            broken_references: 0,
            duplicate_references: 0,
            missing_file_paths: Vec::new(),
            broken_reference_paths: Vec::new(),
        };
        assert!(status.is_clean());
    }

    #[test]
    fn test_project_status_not_clean() {
        let status = ProjectStatus {
            total_build_files: 100,
            missing_files: 5,
            broken_references: 0,
            duplicate_references: 0,
            missing_file_paths: Vec::new(),
            broken_reference_paths: Vec::new(),
        };
        assert!(!status.is_clean());
    }
}
