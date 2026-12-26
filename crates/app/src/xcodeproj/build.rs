//! Write concerns: UUID generation, content-mutating helpers, and `save`.

use super::XcodeProject;
use super::types::{AddFileResult, FileType, PBXObject};
use foodshare_core::error::{Error, Result};
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

impl XcodeProject {
    /// Generate a 24-character uppercase hex UUID (Xcode format)
    fn generate_uuid() -> String {
        use uuid::Uuid;
        Uuid::new_v4()
            .simple()
            .to_string()
            .to_uppercase()
            .chars()
            .take(24)
            .collect()
    }

    /// Generate a unique UUID not already in the project
    fn generate_unique_uuid(&self) -> String {
        loop {
            let id = Self::generate_uuid();
            if !self.objects.contains_key(&id) {
                return id;
            }
        }
    }

    /// Check if a file path is already referenced in the project
    #[must_use]
    pub fn file_exists_in_project(&self, file_path: &Path) -> bool {
        let file_name = file_path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let path_str = file_path.to_string_lossy();

        self.file_references()
            .iter()
            .any(|fr| fr.path == path_str || fr.path.ends_with(file_name))
    }

    /// Quote a string if it contains special characters
    fn quote_if_needed(s: &str) -> String {
        if s.contains(' ') || s.contains('/') || s.contains('-') || s.contains('.') {
            format!("\"{s}\"")
        } else {
            s.to_string()
        }
    }

    /// Add a file to the project
    ///
    /// # Errors
    ///
    /// Returns an error when the Xcode project cannot be read, parsed or written.
    pub fn add_file(
        &mut self,
        file_path: &Path,
        target_name: &str,
        group_path: Option<&str>,
    ) -> Result<AddFileResult> {
        // Verify file exists on disk
        let full_path = if file_path.is_absolute() {
            file_path.to_path_buf()
        } else {
            self.project_dir.join(file_path)
        };

        if !full_path.exists() {
            return Err(Error::file_not_found(&full_path));
        }

        // Check if already in project
        if self.file_exists_in_project(file_path) {
            let groups = self.parse_groups();
            let group_id = groups.first().map(|g| g.id.clone()).unwrap_or_default();
            return Ok(AddFileResult {
                file_ref_id: String::new(),
                build_file_id: None,
                group_id,
                path: file_path.to_path_buf(),
                already_exists: true,
            });
        }

        // Determine file type
        let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let file_type = FileType::from_extension(ext);
        let file_name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown");

        // Generate IDs
        let file_ref_id = self.generate_unique_uuid();

        // Register the file_ref_id to avoid collisions
        self.objects.insert(
            file_ref_id.clone(),
            PBXObject {
                id: file_ref_id.clone(),
                isa: "PBXFileReference".to_string(),
                properties: HashMap::new(),
                raw: String::new(),
            },
        );

        let build_file_id = if file_type.should_add_to_sources() {
            let id = self.generate_unique_uuid();
            self.objects.insert(
                id.clone(),
                PBXObject {
                    id: id.clone(),
                    isa: "PBXBuildFile".to_string(),
                    properties: HashMap::new(),
                    raw: String::new(),
                },
            );
            Some(id)
        } else {
            None
        };

        // Find or create the target group
        let group_id = self.find_or_create_group(group_path, file_path)?;

        // Add PBXFileReference entry
        self.add_file_reference(&file_ref_id, file_path, &file_type)?;

        // Add file to group's children
        self.add_child_to_group(&group_id, &file_ref_id, file_name)?;

        // If it's a source file, add to build phase
        if let Some(ref bf_id) = build_file_id {
            // Add PBXBuildFile entry
            self.add_build_file(bf_id, &file_ref_id, file_name)?;

            // Find the Sources build phase for the target and add the build file
            if let Some(target) = self.find_target(target_name) {
                for phase_id in &target.build_phases {
                    if let Some(phase) = self.objects.get(phase_id)
                        && phase.isa == "PBXSourcesBuildPhase"
                    {
                        self.add_file_to_build_phase(phase_id, bf_id, file_name)?;
                        break;
                    }
                }
            }
        }

        Ok(AddFileResult {
            file_ref_id,
            build_file_id,
            group_id,
            path: file_path.to_path_buf(),
            already_exists: false,
        })
    }

    #[allow(clippy::trivially_copy_pass_by_ref)]
    /// Add a `PBXFileReference` entry to the project content
    fn add_file_reference(&mut self, id: &str, path: &Path, file_type: &FileType) -> Result<()> {
        let path_str = path.to_string_lossy();
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown");
        let last_known = file_type.last_known_file_type();

        // Format the entry
        let entry = format!(
            "\t\t{} /* {} */ = {{isa = PBXFileReference; lastKnownFileType = {}; path = {}; sourceTree = SOURCE_ROOT; }};\n",
            id,
            file_name,
            last_known,
            Self::quote_if_needed(&path_str)
        );

        // Find the end of PBXFileReference section and insert before it
        let marker = "/* End PBXFileReference section */";
        if let Some(pos) = self.content.find(marker) {
            self.content.insert_str(pos, &entry);
        } else {
            return Err(Error::validation(
                "Could not find PBXFileReference section in project file",
            ));
        }

        Ok(())
    }

    /// Add a `PBXBuildFile` entry to the project content
    fn add_build_file(&mut self, id: &str, file_ref_id: &str, file_name: &str) -> Result<()> {
        let entry = format!(
            "\t\t{id} /* {file_name} in Sources */ = {{isa = PBXBuildFile; fileRef = {file_ref_id} /* {file_name} */; }};\n"
        );

        let marker = "/* End PBXBuildFile section */";
        if let Some(pos) = self.content.find(marker) {
            self.content.insert_str(pos, &entry);
        } else {
            return Err(Error::validation(
                "Could not find PBXBuildFile section in project file",
            ));
        }

        Ok(())
    }

    /// Add a build file ID to a build phase's files array
    fn add_file_to_build_phase(
        &mut self,
        phase_id: &str,
        build_file_id: &str,
        file_name: &str,
    ) -> Result<()> {
        // Find the build phase entry
        let phase_pattern = format!(r"{phase_id}\s*/\*[^*]*\*/\s*=\s*\{{[^}}]*files\s*=\s*\(");
        let phase_re = Regex::new(&phase_pattern)
            .map_err(|e| Error::validation(format!("Invalid regex pattern: {e}")))?;

        if let Some(cap) = phase_re.find(&self.content) {
            let insert_pos = cap.end();
            let entry = format!("\n\t\t\t\t{build_file_id} /* {file_name} in Sources */,");
            self.content.insert_str(insert_pos, &entry);
        }

        Ok(())
    }

    /// Add a child ID to a group's children array
    fn add_child_to_group(
        &mut self,
        group_id: &str,
        child_id: &str,
        file_name: &str,
    ) -> Result<()> {
        // Find the group entry and its children array
        let group_pattern = format!(r"{group_id}\s*/\*[^*]*\*/\s*=\s*\{{[^}}]*children\s*=\s*\(");
        let group_re = Regex::new(&group_pattern)
            .map_err(|e| Error::validation(format!("Invalid regex pattern: {e}")))?;

        if let Some(cap) = group_re.find(&self.content) {
            let insert_pos = cap.end();
            let entry = format!("\n\t\t\t\t{child_id} /* {file_name} */,");
            self.content.insert_str(insert_pos, &entry);
        }

        Ok(())
    }

    /// Find or create a group for the file
    fn find_or_create_group(
        &mut self,
        explicit_group: Option<&str>,
        file_path: &Path,
    ) -> Result<String> {
        // If explicit group path provided, try to find it
        if let Some(group_path) = explicit_group
            && let Some(group) = self.find_group_by_path(group_path)
        {
            return Ok(group.id);
        }
        // Group doesn't exist - we could create it, but for now just use parent dir

        // Use the file's parent directory as the group path
        let parent = file_path.parent().and_then(|p| p.to_str()).unwrap_or("");

        if let Some(group) = self.find_group_by_path(parent) {
            return Ok(group.id);
        }

        // Fall back to main group
        self.find_main_group_id()
            .ok_or_else(|| Error::validation("Could not find main group in project"))
    }

    /// Create a new group in the project
    #[allow(dead_code)]
    fn create_group(&mut self, id: &str, name: &str, path: Option<&str>) -> Result<()> {
        let path_attr = path
            .map(|p| format!("path = {}; ", Self::quote_if_needed(p)))
            .unwrap_or_default();

        let entry = format!(
            "\t\t{} /* {} */ = {{\n\t\t\tisa = PBXGroup;\n\t\t\tchildren = (\n\t\t\t);\n\t\t\t{}name = {};\n\t\t\tsourceTree = \"<group>\";\n\t\t}};\n",
            id,
            name,
            path_attr,
            Self::quote_if_needed(name)
        );

        let marker = "/* End PBXGroup section */";
        if let Some(pos) = self.content.find(marker) {
            self.content.insert_str(pos, &entry);
        } else {
            return Err(Error::validation(
                "Could not find PBXGroup section in project file",
            ));
        }

        Ok(())
    }

    // ========================================================================
    // Save Operations
    // ========================================================================

    /// Save the project file (creates a backup first)
    ///
    /// # Errors
    ///
    /// Returns an error when the Xcode project cannot be read, parsed or written.
    pub fn save(&self) -> Result<()> {
        let pbxproj_path = self.path.join("project.pbxproj");
        let backup_path = pbxproj_path.with_extension("pbxproj.backup");

        // Create backup
        fs::copy(&pbxproj_path, &backup_path)?;

        // Write updated content
        fs::write(&pbxproj_path, &self.content)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quote_if_needed_simple() {
        assert_eq!(XcodeProject::quote_if_needed("simple"), "simple");
    }

    #[test]
    fn test_quote_if_needed_with_spaces() {
        assert_eq!(
            XcodeProject::quote_if_needed("path with spaces"),
            "\"path with spaces\""
        );
    }

    #[test]
    fn test_quote_if_needed_with_slashes() {
        assert_eq!(
            XcodeProject::quote_if_needed("FoodShare/Core/File.swift"),
            "\"FoodShare/Core/File.swift\""
        );
    }

    #[test]
    fn test_quote_if_needed_with_dots() {
        assert_eq!(
            XcodeProject::quote_if_needed("file.swift"),
            "\"file.swift\""
        );
    }

    #[test]
    fn test_quote_if_needed_with_dashes() {
        assert_eq!(XcodeProject::quote_if_needed("my-file"), "\"my-file\"");
    }
}
