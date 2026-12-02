//! Constants and versioning for the secrets module.

/// Current version of the built-in pattern set.
/// Increment when patterns are added, removed, or modified.
pub const PATTERN_VERSION: &str = "2.1.0";

/// API version for serialized configurations.
pub const CONFIG_API_VERSION: u32 = 1;

/// Default entropy threshold (bits per character).
pub(crate) const DEFAULT_ENTROPY_THRESHOLD: f64 = 4.5;

/// Default minimum length for entropy detection.
pub(crate) const DEFAULT_ENTROPY_MIN_LENGTH: usize = 20;

/// Default line truncation length.
pub(crate) const DEFAULT_MAX_LINE_LENGTH: usize = 120;
