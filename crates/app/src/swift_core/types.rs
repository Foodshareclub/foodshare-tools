//! Build configuration and result data types.

use std::path::PathBuf;

use super::targets::{DEFAULT_API_LEVEL, SwiftAndroidTarget};

/// Configuration for a `FoodshareCore` build
#[derive(Debug, Clone)]
pub struct BuildConfig {
    /// Root directory of the `FoodshareCore` project
    pub project_dir: PathBuf,
    /// Directory where built libraries will be stored
    pub output_dir: PathBuf,
    /// Android API level to target (e.g. 24)
    pub api_level: u8,
    /// Build configuration (debug or release)
    pub configuration: String,
    /// Whether to link the Swift standard library statically
    pub static_stdlib: bool,
    /// Optional path to an Android project for automatic library deployment
    pub android_project_dir: Option<PathBuf>,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            project_dir: PathBuf::from("."),
            output_dir: PathBuf::from("android-libs"),
            api_level: DEFAULT_API_LEVEL,
            configuration: "debug".to_string(),
            static_stdlib: false, // Match shell script behavior
            android_project_dir: None,
        }
    }
}

/// Result of a Swift for Android build
#[derive(Debug)]
pub struct BuildResult {
    /// The target architecture built
    pub target: SwiftAndroidTarget,
    /// Whether the build was successful
    pub success: bool,
    /// Path to the output library if successful
    pub output_path: Option<PathBuf>,
    /// Error message if the build failed
    pub error: Option<String>,
}
