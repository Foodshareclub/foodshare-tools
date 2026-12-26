//! Prerequisite checking for the Swift for Android build.

use foodshare_core::error::Result;
use foodshare_core::process::{command_exists, run_command};
use owo_colors::OwoColorize;
use std::path::PathBuf;

/// Check prerequisites for building Swift for Android
///
/// # Errors
///
/// Returns an error when the Swift build step fails.
pub fn check_prerequisites() -> Result<PrerequisiteStatus> {
    let mut status = PrerequisiteStatus::default();

    // Check Swift
    if command_exists("swift") {
        let result = run_command("swift", &["--version"])?;
        status.swift_version = Some(result.stdout.lines().next().unwrap_or("").to_string());
        status.swift_installed = true;
    }

    // Check Swift SDK for Android
    let sdk_result = run_command("swift", &["sdk", "list"]);
    if let Ok(result) = sdk_result {
        status.android_sdk_installed = result.stdout.contains("android");
    }

    // Check Android NDK
    status.ndk_path = std::env::var("ANDROID_NDK_HOME").ok().map(PathBuf::from);
    if let Some(ref path) = status.ndk_path {
        status.ndk_installed = path.exists();
    }

    Ok(status)
}

/// Status of various build prerequisites
#[derive(Debug, Default)]
pub struct PrerequisiteStatus {
    /// Whether the Swift compiler is installed
    pub swift_installed: bool,
    /// Detailed Swift version string if installed
    pub swift_version: Option<String>,
    /// Whether the Swift SDK for Android is installed
    pub android_sdk_installed: bool,
    /// Whether the Android NDK is available
    pub ndk_installed: bool,
    /// Path to the Android NDK if found
    pub ndk_path: Option<PathBuf>,
}

impl PrerequisiteStatus {
    /// Returns true if all critical prerequisites are met
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.swift_installed && self.android_sdk_installed && self.ndk_installed
    }

    /// Prints a formatted status report of all prerequisites
    pub fn print_status(&self) {
        println!("{}", "Prerequisites Check".bold());
        println!();

        if self.swift_installed {
            println!(
                "  {} Swift: {}",
                "OK".green(),
                self.swift_version.as_deref().unwrap_or("installed")
            );
        } else {
            println!("  {} Swift: not found", "ERROR".red());
        }

        if self.android_sdk_installed {
            println!("  {} Swift SDK for Android: installed", "OK".green());
        } else {
            println!("  {} Swift SDK for Android: not installed", "ERROR".red());
        }

        if self.ndk_installed {
            println!(
                "  {} Android NDK: {}",
                "OK".green(),
                self.ndk_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            );
        } else {
            println!(
                "  {} Android NDK: not found (set ANDROID_NDK_HOME)",
                "ERROR".red()
            );
        }
    }
}
