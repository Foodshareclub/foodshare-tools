//! The main entry point: the setup instructions and the top-level
//! `build_android` driver.

use foodshare_core::error::Result;
use owo_colors::OwoColorize;
use std::path::Path;

use super::android::detect_android_project;
use super::builders::{build_all, build_single};
use super::targets::DEFAULT_API_LEVEL;
use super::types::{BuildConfig, BuildResult};

/// Print the steps a developer needs to set up a Swift SDK for Android.
pub fn print_setup_instructions() {
    println!();
    println!("{}", "Swift SDK for Android Setup".bold());
    println!();
    println!("1. Install Swift 6.2+ toolchain:");
    println!("   swiftly install main-snapshot-2025-12-17");
    println!("   swiftly use main-snapshot-2025-12-17");
    println!();
    println!("2. Install Swift SDK for Android:");
    println!("   Visit https://www.swift.org/download/ for the SDK URL");
    println!("   swift sdk install <URL> --checksum <SHA256>");
    println!();
    println!("3. Set Android NDK path:");
    println!("   export ANDROID_NDK_HOME=/path/to/android-ndk-r27d");
    println!();
    println!("4. Build FoodshareCore:");
    println!("   fs-app swift-core build --target all");
    println!();
    println!("   Or from foodshare-core directory:");
    println!("   fs-app swift-core build --target all --project-dir .");
    println!();
}

/// Main entry point matching shell script behavior
///
/// Equivalent to: `./scripts/build-android.sh arm64|x86_64|all debug|release`
///
/// # Errors
///
/// Returns an error when the Swift build step fails.
pub fn build_android(
    arch: &str,
    configuration: &str,
    project_dir: &Path,
) -> Result<Vec<BuildResult>> {
    println!("{}", "Building FoodshareCore for Android...".bold());
    println!("Architecture: {arch}");
    println!("Configuration: {configuration}");
    println!();

    let output_dir = project_dir.join("android-libs");
    let android_project_dir = detect_android_project(project_dir);

    let config = BuildConfig {
        project_dir: project_dir.to_path_buf(),
        output_dir,
        api_level: DEFAULT_API_LEVEL,
        configuration: configuration.to_string(),
        static_stdlib: false,
        android_project_dir,
    };

    let results = match arch.to_lowercase().as_str() {
        "all" => build_all(&config)?,
        target => vec![build_single(target, &config)?],
    };

    println!();
    println!("{}", "Build complete!".green().bold());

    Ok(results)
}
