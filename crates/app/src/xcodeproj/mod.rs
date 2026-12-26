//! Xcode project file manipulation
//!
//! Provides tools for reading and modifying .xcodeproj/project.pbxproj files.
//! This is a Rust implementation of common xcodeproj gem operations.
//!
//! ## Module layout
//!
//! - `types.rs` — shared data types (`PBXObject`, `FileReference`, `BuildFile`,
//!   Target, `FileType`, `AddFileResult`, `GroupReference`).
//! - `graph.rs` — project-graph concerns: `open`/`parse`, group parsing and
//!   navigation (`groups`, `find_main_group_id`, `find_group_by_path`).
//! - `targets.rs` — target concerns: file/target/build-file queries and
//!   health checks (`file_references`, `targets`, `find_target`,
//!   `build_files_for_phase`, `swift_files_in_build`, `find_*`, `status`).
//! - `build.rs` — write concerns: UUID generation, `add_file` and all
//!   related content-mutating helpers, plus `save`.
//! - `status.rs` — `ProjectStatus` health-check result type.
//!
//! All public types are re-exported here, so `fs_app::xcodeproj::XcodeProject`
//! and siblings keep their existing paths.

use std::collections::HashMap;
use std::path::PathBuf;

mod build;
mod graph;
mod status;
mod targets;
mod types;

pub use status::ProjectStatus;
pub use types::{
    AddFileResult, BuildFile, FileReference, FileType, GroupReference, PBXObject, Target,
};

/// Represents an Xcode project (.xcodeproj)
#[derive(Debug)]
pub struct XcodeProject {
    /// Absolute path to the .xcodeproj directory
    pub path: PathBuf,
    /// Absolute path to the project root directory
    pub project_dir: PathBuf,
    /// Raw content of the project.pbxproj file
    content: String,
    /// Map of all PBX objects in the project by their 24-char hex ID
    objects: HashMap<String, PBXObject>,
    /// ID of the root `PBXProject` object
    root_object_id: String,
}
