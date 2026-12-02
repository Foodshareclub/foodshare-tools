//! Shared configuration helpers used by the command modules.

use foodshare_core::config::Config;

/// The scheme used when the configuration names none.
pub(crate) const DEFAULT_SCHEME: &str = "FoodShare";

/// The destination used when the configuration names none.
pub(crate) const DEFAULT_DESTINATION: &str = "platform=iOS Simulator,name=iPhone 17 Pro Max";

/// The simulator used when the configuration names none.
pub(crate) const DEFAULT_DEVICE: &str = "iPhone 17 Pro Max";

/// The bundle identifier used when the configuration names none.
pub(crate) const DEFAULT_BUNDLE_ID: &str = "com.flutterflow.foodshare";

/// The paths a configuration names, or the fallback when it names none.
pub(crate) fn paths_or_default(configured: &[String], fallback: &str) -> Vec<String> {
    if configured.is_empty() {
        vec![fallback.to_string()]
    } else {
        configured.to_vec()
    }
}

/// The Xcode scheme to build, from the configuration.
pub(crate) fn scheme_of(config: &Config) -> String {
    config
        .schema
        .general
        .scheme
        .clone()
        .unwrap_or_else(|| DEFAULT_SCHEME.to_string())
}

/// The Xcode destination to build for, from the configuration.
pub(crate) fn destination_of(config: &Config) -> String {
    config
        .schema
        .general
        .destination
        .clone()
        .unwrap_or_else(|| DEFAULT_DESTINATION.to_string())
}

/// The simulator device to use, from the configuration.
pub(crate) fn device_of(config: &Config) -> String {
    config
        .schema
        .general
        .device
        .clone()
        .unwrap_or_else(|| DEFAULT_DEVICE.to_string())
}

/// The app bundle identifier, from the configuration.
pub(crate) fn bundle_id_of(config: &Config) -> String {
    config
        .schema
        .general
        .bundle_id
        .clone()
        .unwrap_or_else(|| DEFAULT_BUNDLE_ID.to_string())
}
