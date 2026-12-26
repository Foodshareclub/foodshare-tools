//! Shared data types for the Xcode project model.
//!
//! Pure data plus trivial methods — no parsing, no I/O.

use std::collections::HashMap;
use std::path::PathBuf;

/// A generic PBX object from the project file
#[derive(Debug, Clone)]
pub struct PBXObject {
    /// 24-character uppercase hex ID
    pub id: String,
    /// The 'isa' property (e.g., `PBXFileReference`)
    pub isa: String,
    /// Map of all immediate properties extracted from the object
    pub properties: HashMap<String, String>,
    /// Raw string representation of the object in the pbxproj file
    pub raw: String,
}

/// File reference in the project (`PBXFileReference`)
#[derive(Debug, Clone)]
pub struct FileReference {
    /// 24-character ID of the file reference
    pub id: String,
    /// Relative or absolute path to the file
    pub path: String,
    /// Optional display name of the file
    pub name: Option<String>,
    /// Source tree reference (e.g. `SOURCE_ROOT`)
    pub source_tree: String,
    /// Optional explicit file type
    pub file_type: Option<String>,
}

/// Build file reference (`PBXBuildFile`) linking a file to a build phase
#[derive(Debug, Clone)]
pub struct BuildFile {
    /// 24-character ID of the build file entry
    pub id: String,
    /// ID of the associated `PBXFileReference`
    pub file_ref_id: String,
}

/// Target in the project (`PBXNativeTarget`)
#[derive(Debug, Clone)]
pub struct Target {
    /// 24-character ID of the target
    pub id: String,
    /// Name of the target (e.g. "`FoodShare`")
    pub name: String,
    /// List of IDs for the target's build phases
    pub build_phases: Vec<String>,
}

/// File type classification for Xcode project entries
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileType {
    /// Swift source file (.swift)
    Swift,
    /// Objective-C or Objective-C++ source file (.m, .mm)
    ObjC,
    /// Metal shader file (.metal)
    Metal,
    /// C/C++/ObjC header file (.h, .hpp)
    Header,
    /// App resource (json, plist, png, etc.)
    Resource,
    /// External framework or library
    Framework,
    /// Unclassified file type
    Unknown,
}

impl FileType {
    /// Determine file type from extension
    #[must_use]
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_lowercase().as_str() {
            "swift" => FileType::Swift,
            "m" | "mm" => FileType::ObjC,
            "metal" => FileType::Metal,
            "h" | "hpp" | "pch" => FileType::Header,
            "xib" | "storyboard" | "xcassets" | "json" | "plist" | "strings" | "png" | "jpg"
            | "jpeg" | "gif" | "pdf" | "ttf" | "otf" => FileType::Resource,
            "framework" | "xcframework" => FileType::Framework,
            _ => FileType::Unknown,
        }
    }

    /// Get Xcode's lastKnownFileType value for this file type
    #[must_use]
    pub fn last_known_file_type(&self) -> &'static str {
        match self {
            FileType::Swift => "sourcecode.swift",
            FileType::ObjC => "sourcecode.c.objc",
            FileType::Metal => "sourcecode.metal",
            FileType::Header => "sourcecode.c.h",
            FileType::Resource => "file",
            FileType::Framework => "wrapper.framework",
            FileType::Unknown => "file",
        }
    }

    /// Whether this file type should be added to the Sources build phase
    #[must_use]
    pub fn should_add_to_sources(&self) -> bool {
        matches!(self, FileType::Swift | FileType::ObjC | FileType::Metal)
    }
}

/// Result of adding a file to the Xcode project
#[derive(Debug)]
pub struct AddFileResult {
    /// ID of the created `PBXFileReference`
    pub file_ref_id: String,
    /// ID of the created `PBXBuildFile` if added to a build phase
    pub build_file_id: Option<String>,
    /// ID of the `PBXGroup` the file was added to
    pub group_id: String,
    /// Resolved path of the file
    pub path: PathBuf,
    /// Whether the file was already present in the project
    pub already_exists: bool,
}

/// Reference to a group in the project hierarchy (`PBXGroup`)
#[derive(Debug, Clone)]
pub struct GroupReference {
    /// 24-character ID of the group
    pub id: String,
    /// Display name of the group
    pub name: Option<String>,
    /// Optional path on disk associated with the group
    pub path: Option<String>,
    /// List of IDs for children (files or sub-groups)
    pub children: Vec<String>,
    /// Source tree reference (usually `<group>`)
    pub source_tree: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_type_from_extension_swift() {
        assert_eq!(FileType::from_extension("swift"), FileType::Swift);
        assert_eq!(FileType::from_extension("SWIFT"), FileType::Swift);
    }

    #[test]
    fn test_file_type_from_extension_objc() {
        assert_eq!(FileType::from_extension("m"), FileType::ObjC);
        assert_eq!(FileType::from_extension("mm"), FileType::ObjC);
    }

    #[test]
    fn test_file_type_from_extension_metal() {
        assert_eq!(FileType::from_extension("metal"), FileType::Metal);
    }

    #[test]
    fn test_file_type_from_extension_header() {
        assert_eq!(FileType::from_extension("h"), FileType::Header);
        assert_eq!(FileType::from_extension("hpp"), FileType::Header);
        assert_eq!(FileType::from_extension("pch"), FileType::Header);
    }

    #[test]
    fn test_file_type_from_extension_resource() {
        assert_eq!(FileType::from_extension("json"), FileType::Resource);
        assert_eq!(FileType::from_extension("plist"), FileType::Resource);
        assert_eq!(FileType::from_extension("xcassets"), FileType::Resource);
        assert_eq!(FileType::from_extension("storyboard"), FileType::Resource);
        assert_eq!(FileType::from_extension("xib"), FileType::Resource);
        assert_eq!(FileType::from_extension("strings"), FileType::Resource);
        assert_eq!(FileType::from_extension("png"), FileType::Resource);
    }

    #[test]
    fn test_file_type_from_extension_framework() {
        assert_eq!(FileType::from_extension("framework"), FileType::Framework);
        assert_eq!(FileType::from_extension("xcframework"), FileType::Framework);
    }

    #[test]
    fn test_file_type_from_extension_unknown() {
        assert_eq!(FileType::from_extension("txt"), FileType::Unknown);
        assert_eq!(FileType::from_extension("xyz"), FileType::Unknown);
    }

    #[test]
    fn test_file_type_last_known_file_type() {
        assert_eq!(FileType::Swift.last_known_file_type(), "sourcecode.swift");
        assert_eq!(FileType::ObjC.last_known_file_type(), "sourcecode.c.objc");
        assert_eq!(FileType::Metal.last_known_file_type(), "sourcecode.metal");
        assert_eq!(FileType::Header.last_known_file_type(), "sourcecode.c.h");
        assert_eq!(
            FileType::Framework.last_known_file_type(),
            "wrapper.framework"
        );
    }

    #[test]
    fn test_file_type_should_add_to_sources() {
        assert!(FileType::Swift.should_add_to_sources());
        assert!(FileType::ObjC.should_add_to_sources());
        assert!(FileType::Metal.should_add_to_sources());
        assert!(!FileType::Header.should_add_to_sources());
        assert!(!FileType::Resource.should_add_to_sources());
        assert!(!FileType::Framework.should_add_to_sources());
        assert!(!FileType::Unknown.should_add_to_sources());
    }
}
