//! Target concerns: file/target/build-file queries and health checks.

use super::XcodeProject;
use super::status::ProjectStatus;
use super::types::{BuildFile, FileReference, Target};
use foodshare_core::error::Result;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

impl XcodeProject {
    /// Get all file references
    #[must_use]
    pub fn file_references(&self) -> Vec<FileReference> {
        self.objects
            .values()
            .filter(|obj| obj.isa == "PBXFileReference")
            .map(|obj| FileReference {
                id: obj.id.clone(),
                path: obj.properties.get("path").cloned().unwrap_or_default(),
                name: obj.properties.get("name").cloned(),
                source_tree: obj
                    .properties
                    .get("sourceTree")
                    .cloned()
                    .unwrap_or_else(|| "<group>".to_string()),
                file_type: obj.properties.get("lastKnownFileType").cloned(),
            })
            .collect()
    }

    #[allow(clippy::missing_panics_doc)]
    /// Get all targets
    #[must_use]
    pub fn targets(&self) -> Vec<Target> {
        self.objects
            .values()
            .filter(|obj| obj.isa == "PBXNativeTarget")
            .map(|obj| {
                let name = obj.properties.get("name").cloned().unwrap_or_default();
                // Parse buildPhases array
                let phases_re = Regex::new(r"([A-F0-9]{24})").unwrap();
                let phases_str = obj
                    .properties
                    .get("buildPhases")
                    .cloned()
                    .unwrap_or_default();
                let build_phases: Vec<String> = phases_re
                    .captures_iter(&phases_str)
                    .map(|c| c[1].to_string())
                    .collect();

                Target {
                    id: obj.id.clone(),
                    name,
                    build_phases,
                }
            })
            .collect()
    }

    /// Find target by name
    #[must_use]
    pub fn find_target(&self, name: &str) -> Option<Target> {
        self.targets().into_iter().find(|t| t.name == name)
    }

    #[allow(clippy::missing_panics_doc)]
    /// Get build files for a source build phase
    #[must_use]
    pub fn build_files_for_phase(&self, phase_id: &str) -> Vec<BuildFile> {
        if let Some(phase) = self.objects.get(phase_id)
            && phase.isa == "PBXSourcesBuildPhase"
        {
            let files_re = Regex::new(r"([A-F0-9]{24})").unwrap();
            let files_str = phase.properties.get("files").cloned().unwrap_or_default();
            return files_re
                .captures_iter(&files_str)
                .filter_map(|c| {
                    let bf_id = c[1].to_string();
                    self.objects.get(&bf_id).map(|bf| BuildFile {
                        id: bf_id,
                        file_ref_id: bf.properties.get("fileRef").cloned().unwrap_or_default(),
                    })
                })
                .collect();
        }
        Vec::new()
    }

    /// Get all Swift files in the build phase for a target
    #[must_use]
    pub fn swift_files_in_build(&self, target_name: &str) -> Vec<PathBuf> {
        let Some(target) = self.find_target(target_name) else {
            return Vec::new();
        };

        let mut files = Vec::new();
        for phase_id in &target.build_phases {
            for build_file in self.build_files_for_phase(phase_id) {
                if let Some(file_ref) = self.objects.get(&build_file.file_ref_id)
                    && let Some(path) = file_ref.properties.get("path")
                    && path.to_ascii_lowercase().ends_with(".swift")
                {
                    files.push(PathBuf::from(path));
                }
            }
        }
        files
    }

    /// Find all Swift files on disk in a directory
    ///
    /// # Errors
    ///
    /// Returns an error when the Xcode project cannot be read, parsed or written.
    pub fn find_swift_files_on_disk(&self, source_dir: &str) -> Result<Vec<PathBuf>> {
        let dir = self.project_dir.join(source_dir);
        let mut files = Vec::new();

        if dir.exists() {
            Self::find_swift_files_recursive(&dir, &mut files)?;
        }

        Ok(files)
    }

    fn find_swift_files_recursive(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                // Skip test directories
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.contains("Tests") {
                    Self::find_swift_files_recursive(&path, files)?;
                }
            } else if path.extension().is_some_and(|e| e == "swift") {
                files.push(path);
            }
        }
        Ok(())
    }

    /// Find missing files (on disk but not in build phase)
    ///
    /// # Errors
    ///
    /// Returns an error when the Xcode project cannot be read, parsed or written.
    pub fn find_missing_files(&self, target_name: &str, source_dir: &str) -> Result<Vec<PathBuf>> {
        let disk_files = self.find_swift_files_on_disk(source_dir)?;
        let build_files: HashSet<_> = self
            .swift_files_in_build(target_name)
            .into_iter()
            .map(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string()
            })
            .collect();

        let missing: Vec<PathBuf> = disk_files
            .into_iter()
            .filter(|p| {
                let name = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                !build_files.contains(&name)
            })
            .collect();

        Ok(missing)
    }

    /// Find broken references (in project but file doesn't exist)
    #[must_use]
    pub fn find_broken_references(&self) -> Vec<FileReference> {
        self.file_references()
            .into_iter()
            .filter(|fr| {
                if fr.path.is_empty() {
                    return false;
                }
                let full_path = if fr.path.starts_with('/') {
                    PathBuf::from(&fr.path)
                } else {
                    self.project_dir.join(&fr.path)
                };
                !full_path.exists()
            })
            .collect()
    }

    /// Find duplicate build file references
    #[must_use]
    pub fn find_duplicate_build_files(&self, target_name: &str) -> Vec<(String, Vec<BuildFile>)> {
        let Some(target) = self.find_target(target_name) else {
            return Vec::new();
        };

        let mut file_refs: HashMap<String, Vec<BuildFile>> = HashMap::new();

        for phase_id in &target.build_phases {
            for build_file in self.build_files_for_phase(phase_id) {
                file_refs
                    .entry(build_file.file_ref_id.clone())
                    .or_default()
                    .push(build_file);
            }
        }

        file_refs
            .into_iter()
            .filter(|(_, bfs)| bfs.len() > 1)
            .collect()
    }

    /// Get project status summary
    ///
    /// # Errors
    ///
    /// Returns an error when the Xcode project cannot be read, parsed or written.
    pub fn status(&self, target_name: &str, source_dir: &str) -> Result<ProjectStatus> {
        let missing = self.find_missing_files(target_name, source_dir)?;
        let broken = self.find_broken_references();
        let duplicates = self.find_duplicate_build_files(target_name);
        let total_files = self.swift_files_in_build(target_name).len();

        Ok(ProjectStatus {
            total_build_files: total_files,
            missing_files: missing.len(),
            broken_references: broken.len(),
            duplicate_references: duplicates.len(),
            missing_file_paths: missing,
            broken_reference_paths: broken.into_iter().map(|fr| fr.path).collect(),
        })
    }
}
