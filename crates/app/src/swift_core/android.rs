//! The Android-project helpers: copying built libraries in and detecting
//! the Android project.

use foodshare_core::error::Result;
use owo_colors::OwoColorize;
use std::path::{Path, PathBuf};

#[allow(clippy::missing_panics_doc)]
/// Copy built libraries to Android project
///
/// # Errors
///
/// Returns an error when the Swift build step fails.
pub fn copy_to_android_project(output_dir: &Path, android_project_dir: &Path) -> Result<()> {
    let jni_libs_dir = android_project_dir.join("app/src/main/jniLibs");
    std::fs::create_dir_all(&jni_libs_dir)?;

    for entry in std::fs::read_dir(output_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            let arch_name = path.file_name().unwrap();
            let dest_dir = jni_libs_dir.join(arch_name);
            std::fs::create_dir_all(&dest_dir)?;

            for lib_entry in std::fs::read_dir(&path)? {
                let lib_entry = lib_entry?;
                let lib_path = lib_entry.path();
                if lib_path.extension().is_some_and(|e| e == "so") {
                    let dest_path = dest_dir.join(lib_path.file_name().unwrap());
                    std::fs::copy(&lib_path, &dest_path)?;
                    println!("  {} Copied to: {}", "✓".green(), dest_path.display());
                }
            }
        }
    }

    Ok(())
}

/// Detect Android project relative to `FoodshareCore`
#[must_use]
pub fn detect_android_project(project_dir: &Path) -> Option<PathBuf> {
    // Check ../fs-app (matches shell script)
    let android_dir = project_dir.join("../fs-app");
    if android_dir.exists() {
        return Some(android_dir);
    }
    None
}
