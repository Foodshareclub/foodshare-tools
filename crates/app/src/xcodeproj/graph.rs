//! Project-graph concerns: opening/parsing the project and group navigation.

use super::types::{GroupReference, PBXObject};
use super::XcodeProject;
use foodshare_core::error::{Error, Result};
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

impl XcodeProject {
    /// Open an Xcode project
    pub fn open(path: &Path) -> Result<Self> {
        let pbxproj_path = path.join("project.pbxproj");
        if !pbxproj_path.exists() {
            return Err(Error::file_not_found(&pbxproj_path));
        }

        let content = fs::read_to_string(&pbxproj_path)?;
        let project_dir = path
            .parent()
            .ok_or_else(|| Error::validation("Invalid project path"))?
            .to_path_buf();

        let mut project = Self {
            path: path.to_path_buf(),
            project_dir,
            content: content.clone(),
            objects: HashMap::new(),
            root_object_id: String::new(),
        };

        project.parse()?;
        Ok(project)
    }

    /// Parse the project file
    fn parse(&mut self) -> Result<()> {
        // Extract rootObject
        let root_re = Regex::new(r#"rootObject\s*=\s*([A-F0-9]{24})"#).unwrap();
        if let Some(cap) = root_re.captures(&self.content) {
            self.root_object_id = cap[1].to_string();
        }

        // Parse PBXFileReference entries
        let file_ref_re = Regex::new(
            r#"([A-F0-9]{24})\s*/\*[^*]*\*/\s*=\s*\{isa\s*=\s*PBXFileReference;[^}]+\}"#,
        )
        .unwrap();

        for cap in file_ref_re.captures_iter(&self.content) {
            let id = cap[0].split_whitespace().next().unwrap_or("").to_string();
            let body = &cap[0];

            let mut properties = HashMap::new();
            properties.insert("isa".to_string(), "PBXFileReference".to_string());

            // Extract path
            let path_re = Regex::new(r#"path\s*=\s*"?([^";]+)"?"#).unwrap();
            if let Some(path_cap) = path_re.captures(body) {
                properties.insert("path".to_string(), path_cap[1].trim().to_string());
            }

            // Extract name
            let name_re = Regex::new(r#"name\s*=\s*"?([^";]+)"?"#).unwrap();
            if let Some(name_cap) = name_re.captures(body) {
                properties.insert("name".to_string(), name_cap[1].trim().to_string());
            }

            // Extract sourceTree
            let tree_re = Regex::new(r#"sourceTree\s*=\s*"?([^";]+)"?"#).unwrap();
            if let Some(tree_cap) = tree_re.captures(body) {
                properties.insert("sourceTree".to_string(), tree_cap[1].trim().to_string());
            }

            self.objects.insert(
                id.clone(),
                PBXObject {
                    id,
                    isa: "PBXFileReference".to_string(),
                    properties,
                    raw: body.to_string(),
                },
            );
        }

        // Parse PBXBuildFile entries
        let build_file_re = Regex::new(
            r#"([A-F0-9]{24})\s*/\*[^*]*\*/\s*=\s*\{isa\s*=\s*PBXBuildFile;\s*fileRef\s*=\s*([A-F0-9]{24})"#
        ).unwrap();

        for cap in build_file_re.captures_iter(&self.content) {
            let id = cap[1].to_string();
            let file_ref = cap[2].to_string();

            let mut properties = HashMap::new();
            properties.insert("isa".to_string(), "PBXBuildFile".to_string());
            properties.insert("fileRef".to_string(), file_ref);

            self.objects.insert(
                id.clone(),
                PBXObject {
                    id,
                    isa: "PBXBuildFile".to_string(),
                    properties,
                    raw: cap[0].to_string(),
                },
            );
        }

        // Parse PBXNativeTarget entries
        let target_re = Regex::new(
            r#"([A-F0-9]{24})\s*/\*\s*([^*]+)\s*\*/\s*=\s*\{[^}]*isa\s*=\s*PBXNativeTarget"#,
        )
        .unwrap();

        for cap in target_re.captures_iter(&self.content) {
            let id = cap[1].to_string();
            let name = cap[2].trim().to_string();

            let mut properties = HashMap::new();
            properties.insert("isa".to_string(), "PBXNativeTarget".to_string());
            properties.insert("name".to_string(), name);

            // Find buildPhases for this target - search in a larger context
            let target_start = cap.get(0).unwrap().start();
            let search_end = (target_start + 2000).min(self.content.len());
            let target_context = &self.content[target_start..search_end];

            let phases_re = Regex::new(r#"buildPhases\s*=\s*\(([^)]+)\)"#).unwrap();
            if let Some(phases_cap) = phases_re.captures(target_context) {
                properties.insert("buildPhases".to_string(), phases_cap[1].to_string());
            }

            self.objects.insert(
                id.clone(),
                PBXObject {
                    id,
                    isa: "PBXNativeTarget".to_string(),
                    properties,
                    raw: String::new(),
                },
            );
        }

        // Parse PBXSourcesBuildPhase entries
        let sources_re = Regex::new(
            r#"([A-F0-9]{24})\s*/\*[^*]*\*/\s*=\s*\{[^}]*isa\s*=\s*PBXSourcesBuildPhase"#,
        )
        .unwrap();

        for cap in sources_re.captures_iter(&self.content) {
            let id = cap[1].to_string();

            let mut properties = HashMap::new();
            properties.insert("isa".to_string(), "PBXSourcesBuildPhase".to_string());

            // Find files for this phase
            let phase_start = cap.get(0).unwrap().start();
            let search_end = (phase_start + 50000).min(self.content.len());
            let phase_context = &self.content[phase_start..search_end];

            let files_re = Regex::new(r#"files\s*=\s*\(([^)]+)\)"#).unwrap();
            if let Some(files_cap) = files_re.captures(phase_context) {
                properties.insert("files".to_string(), files_cap[1].to_string());
            }

            self.objects.insert(
                id.clone(),
                PBXObject {
                    id,
                    isa: "PBXSourcesBuildPhase".to_string(),
                    properties,
                    raw: String::new(),
                },
            );
        }

        Ok(())
    }

    /// Parse all PBXGroup entries from the project file
    pub(crate) fn parse_groups(&self) -> Vec<GroupReference> {
        let mut groups = Vec::new();

        // Match PBXGroup entries
        let group_re =
            Regex::new(r#"([A-F0-9]{24})\s*/\*[^*]*\*/\s*=\s*\{[^}]*isa\s*=\s*PBXGroup"#).unwrap();

        for cap in group_re.captures_iter(&self.content) {
            let id = cap[1].to_string();
            let start = cap.get(0).unwrap().start();

            // Find the full group block - need to find matching closing brace
            let search_end = (start + 5000).min(self.content.len());
            let block = &self.content[start..search_end];

            // Extract name
            let name = Regex::new(r#"name\s*=\s*"?([^";]+)"?"#)
                .ok()
                .and_then(|re| re.captures(block))
                .map(|c| c[1].trim().to_string());

            // Extract path
            let path = Regex::new(r#"(?m)^\s*path\s*=\s*"?([^";]+)"?"#)
                .ok()
                .and_then(|re| re.captures(block))
                .map(|c| c[1].trim().to_string());

            // Extract sourceTree
            let source_tree = Regex::new(r#"sourceTree\s*=\s*"?([^";]+)"?"#)
                .ok()
                .and_then(|re| re.captures(block))
                .map(|c| c[1].trim().to_string())
                .unwrap_or_else(|| "<group>".to_string());

            // Extract children
            let children = Regex::new(r#"children\s*=\s*\(([^)]*)\)"#)
                .ok()
                .and_then(|re| re.captures(block))
                .map(|c| {
                    Regex::new(r#"([A-F0-9]{24})"#)
                        .unwrap()
                        .captures_iter(&c[1])
                        .map(|m| m[1].to_string())
                        .collect()
                })
                .unwrap_or_default();

            groups.push(GroupReference {
                id,
                name,
                path,
                children,
                source_tree,
            });
        }

        groups
    }

    /// Get all groups in the project
    pub fn groups(&self) -> Vec<GroupReference> {
        self.parse_groups()
    }

    /// Find the main (root) group ID from PBXProject
    pub fn find_main_group_id(&self) -> Option<String> {
        let re = Regex::new(r#"mainGroup\s*=\s*([A-F0-9]{24})"#).ok()?;
        re.captures(&self.content).map(|c| c[1].to_string())
    }

    /// Find a group by its path (e.g., "FoodShare/Core/Design")
    pub fn find_group_by_path(&self, path: &str) -> Option<GroupReference> {
        let groups = self.parse_groups();
        let path_parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();

        if path_parts.is_empty() {
            return self
                .find_main_group_id()
                .and_then(|id| groups.into_iter().find(|g| g.id == id));
        }

        // Start from main group
        let main_group_id = self.find_main_group_id()?;
        let mut current_group = groups.iter().find(|g| g.id == main_group_id)?;

        for part in &path_parts {
            let mut found = false;
            for child_id in &current_group.children {
                if let Some(child_group) = groups.iter().find(|g| &g.id == child_id) {
                    let matches = child_group.name.as_deref() == Some(*part)
                        || child_group.path.as_deref() == Some(*part);
                    if matches {
                        current_group = child_group;
                        found = true;
                        break;
                    }
                }
            }
            if !found {
                return None;
            }
        }

        Some(current_group.clone())
    }
}
