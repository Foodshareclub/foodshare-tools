//! The Swift build steps: target build, library discovery and the
//! all/single-target drivers.

use foodshare_core::error::Result;
use foodshare_core::process::run_command_in_dir;
use owo_colors::OwoColorize;
use std::path::{Path, PathBuf};

use super::android::copy_to_android_project;
use super::targets::SwiftAndroidTarget;
use super::types::{BuildConfig, BuildResult};

/// Build the Swift package for one Android target.
///
/// Returns the build result when the compiler exits successfully.
///
/// # Errors
///
/// Returns an error when the Swift build step fails.
pub fn build_for_target(target: SwiftAndroidTarget, config: &BuildConfig) -> Result<BuildResult> {
    let sdk_id = target.sdk_id(config.api_level);

    println!(
        "  {} Building for {} ({})...",
        "->".blue(),
        target.display_name(),
        sdk_id
    );

    let mut args = vec!["build", "--swift-sdk", &sdk_id];

    if config.static_stdlib {
        args.push("--static-swift-stdlib");
    }

    if config.configuration == "release" {
        args.push("-c");
        args.push("release");
    }

    // Use /usr/bin/swift to ensure we use the system Swift (matches shell script)
    let swift_cmd = if Path::new("/usr/bin/swift").exists() {
        "/usr/bin/swift"
    } else {
        "swift"
    };

    let result = run_command_in_dir(swift_cmd, &args, &config.project_dir)?;

    if !result.success {
        return Ok(BuildResult {
            target,
            success: false,
            output_path: None,
            error: Some(result.stderr),
        });
    }

    // Find the output library using glob pattern (matches shell script behavior)
    let output_path = find_and_copy_library(target, config, &sdk_id)?;

    if let Some(path) = output_path {
        println!("  {} Built: {}", "✓".green(), path.display());
        Ok(BuildResult {
            target,
            success: true,
            output_path: Some(path),
            error: None,
        })
    } else {
        println!(
            "  {} Library not found for {}",
            "⚠".yellow(),
            target.jni_arch()
        );
        Ok(BuildResult {
            target,
            success: false,
            output_path: None,
            error: Some(format!("Library not found for {}", target.jni_arch())),
        })
    }
}

/// Find and copy the built library to output directory
fn find_and_copy_library(
    target: SwiftAndroidTarget,
    config: &BuildConfig,
    sdk_id: &str,
) -> Result<Option<PathBuf>> {
    let lib_name = "libFoodshareCore.so";
    let build_dir = config.project_dir.join(".build");

    // Search for the library in the build directory (matches shell script: find .build -name "libFoodshareCore.so" -path "*$sdk*")
    let lib_path = find_library_in_build(&build_dir, lib_name, sdk_id);

    if let Some(source_path) = lib_path {
        let output_arch_dir = config.output_dir.join(target.jni_arch());
        std::fs::create_dir_all(&output_arch_dir)?;

        let output_path = output_arch_dir.join(lib_name);
        std::fs::copy(&source_path, &output_path)?;

        return Ok(Some(output_path));
    }

    Ok(None)
}

/// Recursively find library in build directory matching SDK pattern
fn find_library_in_build(build_dir: &Path, lib_name: &str, sdk_pattern: &str) -> Option<PathBuf> {
    if !build_dir.exists() {
        return None;
    }

    for entry in walkdir::WalkDir::new(build_dir)
        .follow_links(true)
        .into_iter()
        .filter_map(std::result::Result::ok)
    {
        let path = entry.path();
        if path.is_file()
            && let Some(name) = path.file_name()
            && name == lib_name
        {
            // Check if path contains the SDK pattern
            if path.to_string_lossy().contains(sdk_pattern) {
                return Some(path.to_path_buf());
            }
        }
    }

    None
}

/// Build for all targets
///
/// # Errors
///
/// Returns an error when the Swift build step fails.
pub fn build_all(config: &BuildConfig) -> Result<Vec<BuildResult>> {
    let mut results = Vec::new();

    // Clean output directory (matches shell script: rm -rf "$OUTPUT_DIR")
    if config.output_dir.exists() {
        std::fs::remove_dir_all(&config.output_dir)?;
    }
    std::fs::create_dir_all(&config.output_dir)?;

    for target in SwiftAndroidTarget::all() {
        let result = build_for_target(*target, config)?;
        results.push(result);
    }

    // Auto-copy to Android project if configured (matches shell script behavior)
    if let Some(ref android_dir) = config.android_project_dir
        && android_dir.exists()
    {
        println!();
        println!("  {} Copying to Android project...", "->".blue());
        copy_to_android_project(&config.output_dir, android_dir)?;
    }

    Ok(results)
}

/// Build for a single target by name
///
/// # Errors
///
/// Returns an error when the Swift build step fails.
pub fn build_single(target_name: &str, config: &BuildConfig) -> Result<BuildResult> {
    let target = match target_name.to_lowercase().as_str() {
        "arm64" | "arm64-v8a" | "aarch64" => SwiftAndroidTarget::Arm64,
        "x86_64" | "x86-64" => SwiftAndroidTarget::X86_64,
        _ => {
            return Err(foodshare_core::error::Error::new(
                foodshare_core::error::ErrorCode::InvalidInput,
                format!("Unknown target: {target_name}. Use arm64 or x86_64"),
            ));
        }
    };

    // Clean output directory
    if config.output_dir.exists() {
        std::fs::remove_dir_all(&config.output_dir)?;
    }
    std::fs::create_dir_all(&config.output_dir)?;

    let result = build_for_target(target, config)?;

    // Auto-copy to Android project if configured
    if result.success
        && let Some(ref android_dir) = config.android_project_dir
        && android_dir.exists()
    {
        println!();
        println!("  {} Copying to Android project...", "->".blue());
        copy_to_android_project(&config.output_dir, android_dir)?;
    }

    Ok(result)
}
