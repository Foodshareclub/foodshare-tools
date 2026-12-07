//! The cross-platform build engine.
//!
//! Builds the Skip app for iOS and Android: the Swift core, the Xcode
//! build, and the Gradle build. The Android build needs the Swift native
//! module map in place first, which is what
//! [`sync_android_native_modules`] writes.
//!
//! The Xcode build is unsigned and does not run the Skip action: the
//! toolchain builds the app, the CI signs it.
//!
//! Layout:
//! - [`config`] — [`SCHEME`], [`PROJECT`], [`Configuration`],
//!   [`Variant`], [`Layout`] and [`BuildOutcome`].
//! - [`builders`] — the build steps (Swift core, iOS, Android, Kotlin
//!   tests, bridge tests) and the shared command runner.
//! - [`android`] — the Android SDK resolution, the native module map
//!   sync and the artifact cleanup.
//!
//! This file is the facade: it re-exports everything the old single-module
//! file exposed so `crate::build::{...}` keeps working unchanged.

mod android;
mod builders;
mod config;
#[cfg(test)]
mod tests;

pub use android::{clean_artifacts, resolve_android_sdk, sync_android_native_modules};
pub use builders::{
    BRIDGES, build_android, build_ios, build_swift_core, run_bridge_tests, run_kotlin_tests,
    run_swift_tests,
};
pub use config::{BuildOutcome, Configuration, Layout, PROJECT, SCHEME, Variant};
