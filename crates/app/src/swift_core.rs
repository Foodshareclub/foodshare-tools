//! `FoodshareCore` Swift build for Android
//!
//! Rust implementation of the build-android.sh script from foodshare-core.
//! Builds `FoodshareCore` Swift library for Android using Swift SDK.
//!
//! # Usage
//!
//! ```bash
//! # Build for all architectures (debug)
//! fs-app swift-core build --target all
//!
//! # Build for ARM64 only (release)
//! fs-app swift-core build --target arm64 --configuration release
//!
//! # Check prerequisites
//! fs-app swift-core check
//! ```
//!
//! Layout:
//! - [`targets`] — [`SwiftAndroidTarget`] and the [`DEFAULT_API_LEVEL`].
//! - [`types`] — [`BuildConfig`] and [`BuildResult`].
//! - [`prerequisites`] — the prerequisite check.
//! - [`builders`] — the Swift build steps.
//! - [`android`] — the Android-project helpers.
//! - [`entry`] — the setup instructions and the `build_android` driver.
//!
//! This file is the facade: it re-exports everything the old single-module
//! file exposed so `crate::swift_core::{...}` keeps working unchanged.

mod android;
mod builders;
mod entry;
mod prerequisites;
mod targets;
#[cfg(test)]
mod tests;
mod types;

pub use android::{copy_to_android_project, detect_android_project};
pub use builders::{build_all, build_for_target, build_single};
pub use entry::{build_android, print_setup_instructions};
pub use prerequisites::{PrerequisiteStatus, check_prerequisites};
pub use targets::{DEFAULT_API_LEVEL, SwiftAndroidTarget};
pub use types::{BuildConfig, BuildResult};
