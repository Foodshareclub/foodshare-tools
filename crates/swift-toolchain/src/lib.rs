//! Swift toolchain version management for Foodshare monorepo
//!
//! This crate provides functionality to:
//! - Detect installed Swift versions
//! - Verify Swift version consistency across Package.swift files
//! - Configure environment for specific Swift versions
//! - Migrate between Swift versions

/// Configuration loading and defaults.
pub mod config;
/// Swift toolchain detection.
pub mod detect;
/// Error types for the Swift toolchain crate.
pub mod error;
/// Package and project migration between Swift versions.
pub mod migrate;
/// Version verification for package and Xcode files.
pub mod verify;

pub use config::SwiftConfig;
pub use detect::{SwiftToolchain, SwiftVersion};
pub use error::{Result, SwiftError};
pub use verify::VerificationReport;

/// Required Swift version for the project (e.g. 6.3)
pub const REQUIRED_SWIFT_VERSION: &str = "6.3";
/// Default Swift tools version for Package.swift files
pub const SWIFT_TOOLS_VERSION: &str = "6.3";

#[cfg(test)]
mod tests {
    #[test]
    fn test_published_constants() {
        assert_eq!(super::REQUIRED_SWIFT_VERSION, "6.3");
        assert_eq!(super::SWIFT_TOOLS_VERSION, "6.3");
    }

    #[test]
    fn test_pub_use_surface_compiles() {
        // The re-exports are part of the crate's public API; referencing
        // each type through the crate root pins the surface.
        fn _surface(
            _config: &super::SwiftConfig,
            _toolchain: &super::SwiftToolchain,
            _version: &super::SwiftVersion,
            _error: &super::SwiftError,
            _report: &super::VerificationReport,
        ) {
        }
        let _ = std::any::type_name::<super::Result<()>>();
    }
}
