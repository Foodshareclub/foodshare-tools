//! The Android-side build support: SDK resolution, the native module
//! map sync and artifact cleanup.

use std::path::PathBuf;

use super::config::Layout;

/// The Android SDK, if one is installed.
#[must_use]
pub fn resolve_android_sdk() -> Option<PathBuf> {
    for name in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(value) = std::env::var_os(name) {
            let path = PathBuf::from(value);
            if path.is_dir() {
                return Some(path);
            }
        }
    }
    let default = std::env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join("Library")
            .join("Android")
            .join("sdk")
    })?;
    default.is_dir().then_some(default)
}

/// Write the Swift native module map the Android build needs.
///
/// The Swift side of the app is compiled into native libraries, and the
/// Android side needs a module map to find them. Without it the Gradle
/// build cannot resolve the JNI and NDK headers.
pub fn sync_android_native_modules(layout: &Layout) {
    let module_map = "\
module CJNI [system] {
    header \"jni.h\"
    link \"android\"
    export *
}

module AndroidNDK [system] {
    header \"ndk.h\"
    link \"android\"
    export *
}

module ConcurrencyRuntimeC [system] {
    header \"include.h\"
    export *
}
";

    let checkouts = layout.derived_data.join("SourcePackages").join("checkouts");
    let jni = checkouts.join("swift-jni/Sources/CJNI/include/jni.h");
    let ndk = checkouts.join("swift-android-native/Sources/AndroidNDK/include/ndk.h");
    let include =
        checkouts.join("swift-android-native/Sources/ConcurrencyRuntimeC/include/include.h");

    let targets = [
        layout
            .app_dir
            .join(".build/Android/FoodShare/swift/aarch64-unknown-linux-android28/debug/Modules"),
        layout.derived_data.join(
            "Build/Intermediates.noindex/BuildToolPluginIntermediates/foodshare-app.output/FoodShare/skipstone/FoodShare/build/swift/aarch64-unknown-linux-android28/debug/Modules",
        ),
    ];

    for target in targets {
        if std::fs::create_dir_all(&target).is_err() {
            continue;
        }
        if std::fs::write(target.join("module.modulemap"), module_map).is_err() {
            continue;
        }
        for (source, name) in [(&jni, "jni.h"), (&ndk, "ndk.h"), (&include, "include.h")] {
            if source.exists() {
                let _ = std::fs::copy(source, target.join(name));
            }
        }
    }

    // A stale single-producer intermediate confuses the incremental
    // build, so it goes.
    let stale = layout
        .app_dir
        .join(".build/Android/FoodShare/swift/aarch64-unknown-linux-android28/debug/SkipAndroidBridge.build");
    if stale.exists() {
        let _ = std::fs::remove_dir_all(stale);
    }
}

/// Remove the build artefacts.
#[must_use]
pub fn clean_artifacts(layout: &Layout) -> Vec<PathBuf> {
    let paths = [
        layout.app_dir.join(".build"),
        layout.app_dir.join("Darwin").join("build"),
        layout.android_dir.join("app").join("build"),
        layout.android_dir.join(".gradle"),
    ];
    let mut removed = Vec::new();
    for path in paths {
        if path.exists() && std::fs::remove_dir_all(&path).is_ok() {
            removed.push(path);
        }
    }
    removed
}
