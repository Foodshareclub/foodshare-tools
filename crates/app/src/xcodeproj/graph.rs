//! Project-graph concerns: opening/parsing the project and group navigation.

use super::XcodeProject;
use super::types::{GroupReference, PBXObject};
use foodshare_core::error::{Error, Result};
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

// Compiling a regex is far more expensive than matching with one, so the
// patterns are compiled once per process instead of once per call or loop
// iteration.
static ROOT_OBJECT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"rootObject\s*=\s*([A-F0-9]{24})").unwrap());
static FILE_REF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([A-F0-9]{24})\s*/\*[^*]*\*/\s*=\s*\{isa\s*=\s*PBXFileReference;[^}]+\}").unwrap()
});
static PATH_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"path\s*=\s*"?([^";]+)"?"#).unwrap());
static NAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"name\s*=\s*"?([^";]+)"?"#).unwrap());
static SOURCE_TREE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"sourceTree\s*=\s*"?([^";]+)"?"#).unwrap());
static BUILD_FILE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"([A-F0-9]{24})\s*/\*[^*]*\*/\s*=\s*\{isa\s*=\s*PBXBuildFile;\s*fileRef\s*=\s*([A-F0-9]{24})",
    )
    .unwrap()
});
static NATIVE_TARGET_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([A-F0-9]{24})\s*/\*\s*([^*]+)\s*\*/\s*=\s*\{[^}]*isa\s*=\s*PBXNativeTarget")
        .unwrap()
});
static BUILD_PHASES_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"buildPhases\s*=\s*\(([^)]+)\)").unwrap());
static SOURCES_PHASE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([A-F0-9]{24})\s*/\*[^*]*\*/\s*=\s*\{[^}]*isa\s*=\s*PBXSourcesBuildPhase").unwrap()
});
static PHASE_FILES_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"files\s*=\s*\(([^)]+)\)").unwrap());
static GROUP_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([A-F0-9]{24})\s*/\*[^*]*\*/\s*=\s*\{[^}]*isa\s*=\s*PBXGroup").unwrap()
});
static GROUP_PATH_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^\s*path\s*=\s*"?([^";]+)"?"#).unwrap());
static CHILDREN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"children\s*=\s*\(([^)]*)\)").unwrap());
static OBJECT_ID_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([A-F0-9]{24})").unwrap());

impl XcodeProject {
    /// Open an Xcode project
    ///
    /// # Errors
    ///
    /// Returns an error when the Xcode project cannot be read, parsed or written.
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

        project.parse();
        Ok(project)
    }

    /// Parse the project file
    fn parse(&mut self) {
        // Extract rootObject
        if let Some(cap) = ROOT_OBJECT_RE.captures(&self.content) {
            self.root_object_id = cap[1].to_string();
        }

        // Parse PBXFileReference entries
        for cap in FILE_REF_RE.captures_iter(&self.content) {
            let id = cap[0].split_whitespace().next().unwrap_or("").to_string();
            let body = &cap[0];

            let mut properties = HashMap::new();
            properties.insert("isa".to_string(), "PBXFileReference".to_string());

            // Extract path
            if let Some(path_cap) = PATH_RE.captures(body) {
                properties.insert("path".to_string(), path_cap[1].trim().to_string());
            }

            // Extract name
            if let Some(name_cap) = NAME_RE.captures(body) {
                properties.insert("name".to_string(), name_cap[1].trim().to_string());
            }

            // Extract sourceTree
            if let Some(tree_cap) = SOURCE_TREE_RE.captures(body) {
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
        for cap in BUILD_FILE_RE.captures_iter(&self.content) {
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
        for cap in NATIVE_TARGET_RE.captures_iter(&self.content) {
            let id = cap[1].to_string();
            let name = cap[2].trim().to_string();

            let mut properties = HashMap::new();
            properties.insert("isa".to_string(), "PBXNativeTarget".to_string());
            properties.insert("name".to_string(), name);

            // Find buildPhases for this target - search in a larger context
            let target_start = cap.get(0).unwrap().start();
            let search_end = (target_start + 2000).min(self.content.len());
            let target_context = &self.content[target_start..search_end];

            if let Some(phases_cap) = BUILD_PHASES_RE.captures(target_context) {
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
        for cap in SOURCES_PHASE_RE.captures_iter(&self.content) {
            let id = cap[1].to_string();

            let mut properties = HashMap::new();
            properties.insert("isa".to_string(), "PBXSourcesBuildPhase".to_string());

            // Find files for this phase
            let phase_start = cap.get(0).unwrap().start();
            let search_end = (phase_start + 50000).min(self.content.len());
            let phase_context = &self.content[phase_start..search_end];

            if let Some(files_cap) = PHASE_FILES_RE.captures(phase_context) {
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
    }

    /// Parse all `PBXGroup` entries from the project file
    pub(crate) fn parse_groups(&self) -> Vec<GroupReference> {
        let mut groups = Vec::new();

        // Match PBXGroup entries
        for cap in GROUP_RE.captures_iter(&self.content) {
            let id = cap[1].to_string();
            let start = cap.get(0).unwrap().start();

            // Find the full group block - need to find matching closing brace
            let search_end = (start + 5000).min(self.content.len());
            let block = &self.content[start..search_end];

            // Extract name
            let name = NAME_RE.captures(block).map(|c| c[1].trim().to_string());

            // Extract path
            let path = GROUP_PATH_RE
                .captures(block)
                .map(|c| c[1].trim().to_string());

            // Extract sourceTree
            let source_tree = SOURCE_TREE_RE
                .captures(block)
                .map_or_else(|| "<group>".to_string(), |c| c[1].trim().to_string());

            // Extract children
            let children = CHILDREN_RE
                .captures(block)
                .map(|c| {
                    OBJECT_ID_RE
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
    #[must_use]
    pub fn groups(&self) -> Vec<GroupReference> {
        self.parse_groups()
    }

    /// Find the main (root) group ID from `PBXProject`
    #[must_use]
    pub fn find_main_group_id(&self) -> Option<String> {
        let re = Regex::new(r"mainGroup\s*=\s*([A-F0-9]{24})").ok()?;
        re.captures(&self.content).map(|c| c[1].to_string())
    }

    /// Find a group by its path (e.g., "FoodShare/Core/Design")
    #[must_use]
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
