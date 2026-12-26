//! The build configuration types: the scheme and project paths, the
//! build/variant names, the artefact layout and the build outcome.

use std::path::PathBuf;

use serde::Serialize;

/// The scheme the app is built with.
pub const SCHEME: &str = "FoodShare App";

/// The Xcode project, relative to the app directory.
pub const PROJECT: &str = "Darwin/FoodShare.xcodeproj";

/// The configuration a build produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Configuration {
    /// A debug build.
    Debug,
    /// A release build.
    Release,
}

impl Configuration {
    /// The name Xcode knows the configuration by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Debug => "Debug",
            Self::Release => "Release",
        }
    }
}

/// The variant an Android build produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// A debug build.
    Debug,
    /// A release build.
    Release,
}

impl Variant {
    /// The Gradle task for the variant.
    #[must_use]
    pub const fn task(self) -> &'static str {
        match self {
            Self::Debug => "assembleDebug",
            Self::Release => "assembleRelease",
        }
    }

    /// The variant's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Release => "release",
        }
    }
}

/// Where the app's build artefacts live.
#[derive(Debug, Clone)]
pub struct Layout {
    /// The app repository.
    pub app_dir: PathBuf,
    /// The `DerivedData` directory.
    pub derived_data: PathBuf,
    /// The Android project directory.
    pub android_dir: PathBuf,
}

impl Layout {
    /// The layout for an app repository.
    #[must_use]
    pub fn new(app_dir: impl Into<PathBuf>) -> Self {
        let app_dir = app_dir.into();
        Self {
            derived_data: app_dir.join(".build").join("DerivedData"),
            android_dir: app_dir.join("Android"),
            app_dir,
        }
    }

    /// The Xcode project.
    #[must_use]
    pub fn project(&self) -> PathBuf {
        self.app_dir.join(PROJECT)
    }

    /// The built `.app` bundle.
    #[must_use]
    pub fn app_bundle(&self, configuration: Configuration) -> PathBuf {
        self.derived_data
            .join("Build")
            .join("Products")
            .join(format!("{}-iphonesimulator", configuration.name()))
            .join("FoodShare.app")
    }
}

/// How a build ended.
#[derive(Debug, Clone, Serialize)]
pub struct BuildOutcome {
    /// What was built.
    pub target: String,
    /// Whether it succeeded.
    pub success: bool,
    /// How long it took.
    pub duration_ms: u64,
    /// Where the artefact was written.
    pub artifact: Option<PathBuf>,
    /// Why it failed.
    pub error: Option<String>,
}
