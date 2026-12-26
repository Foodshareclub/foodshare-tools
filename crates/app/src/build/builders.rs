//! The build steps: Swift core, iOS, Android and the bridge tests.

use std::path::Path;
use std::process::Stdio;
use std::time::Instant;

use tokio::process::Command;

use super::android::{resolve_android_sdk, sync_android_native_modules};
use super::config::{BuildOutcome, Configuration, Layout, SCHEME, Variant};

/// Build the Swift core.
pub async fn build_swift_core(layout: &Layout) -> BuildOutcome {
    run("swift", &["build"], &layout.app_dir, "Swift core", None).await
}

/// Run the Swift core unit tests.
pub async fn run_swift_tests(layout: &Layout) -> BuildOutcome {
    run("swift", &["test"], &layout.app_dir, "Swift tests", None).await
}

/// Build the iOS app.
///
/// The destination is either a device identifier, for a build that is
/// about to be installed, or a generic simulator destination.
pub async fn build_ios(
    layout: &Layout,
    configuration: Configuration,
    clean: bool,
    destination: &str,
) -> BuildOutcome {
    let mut args = vec![
        "-scheme".to_string(),
        SCHEME.to_string(),
        "-project".to_string(),
        layout.project().display().to_string(),
        "-destination".to_string(),
        destination.to_string(),
        "-configuration".to_string(),
        configuration.name().to_string(),
        "-derivedDataPath".to_string(),
        layout.derived_data.display().to_string(),
        "SKIP_ACTION=none".to_string(),
        "CODE_SIGN_IDENTITY=".to_string(),
        "CODE_SIGNING_REQUIRED=NO".to_string(),
        "CODE_SIGNING_ALLOWED=NO".to_string(),
    ];
    if clean {
        args.push("clean".to_string());
    }
    args.push("build".to_string());

    let outcome = run(
        "xcodebuild",
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
        &layout.app_dir,
        "iOS build",
        None,
    )
    .await;
    let artifact = layout.app_bundle(configuration);
    let success = outcome.success && artifact.is_dir();
    BuildOutcome {
        target: "ios".to_string(),
        success,
        duration_ms: outcome.duration_ms,
        artifact: success.then_some(artifact),
        error: if success {
            None
        } else {
            outcome
                .error
                .or_else(|| Some("the app bundle was not produced".to_string()))
        },
    }
}

/// Build the Android app.
pub async fn build_android(layout: &Layout, variant: Variant) -> BuildOutcome {
    if !layout.android_dir.is_dir() {
        return BuildOutcome {
            target: "android".to_string(),
            success: true,
            duration_ms: 0,
            artifact: None,
            error: None,
        };
    }

    sync_android_native_modules(layout);

    let mut env = std::env::vars().collect::<Vec<_>>();
    // The Skip CLI lives outside the default PATH on a Homebrew install.
    let skip = Path::new("/opt/homebrew/bin/skip");
    if skip.exists() {
        env.push((
            "SKIP_COMMAND_OVERRIDE".to_string(),
            skip.display().to_string(),
        ));
    }
    if let Some(sdk) = resolve_android_sdk() {
        env.push(("ANDROID_HOME".to_string(), sdk.display().to_string()));
        env.push(("ANDROID_SDK_ROOT".to_string(), sdk.display().to_string()));
    }
    let products = layout
        .derived_data
        .join("Build")
        .join("Products")
        .join("Debug-iphonesimulator");
    if products.is_dir() {
        env.push((
            "BUILT_PRODUCTS_DIR".to_string(),
            products.display().to_string(),
        ));
    }

    let outcome = run(
        &layout.android_dir.join("gradlew").display().to_string(),
        &[variant.task()],
        &layout.android_dir,
        "Android build",
        Some(env),
    )
    .await;

    let apk = layout
        .app_dir
        .join(".build")
        .join("Android")
        .join("app")
        .join("outputs")
        .join("apk")
        .join(variant.name())
        .join(format!("app-{}.apk", variant.name()));

    BuildOutcome {
        target: "android".to_string(),
        success: outcome.success,
        duration_ms: outcome.duration_ms,
        artifact: apk.is_file().then_some(apk),
        error: outcome.error,
    }
}

/// Run the Kotlin unit tests.
pub async fn run_kotlin_tests(layout: &Layout) -> BuildOutcome {
    if !layout.android_dir.is_dir() {
        return BuildOutcome {
            target: "kotlin".to_string(),
            success: true,
            duration_ms: 0,
            artifact: None,
            error: None,
        };
    }
    run(
        &layout.android_dir.join("gradlew").display().to_string(),
        &["test", "--quiet"],
        &layout.android_dir,
        "Kotlin tests",
        None,
    )
    .await
}

/// The Skip bridges, and the tests that cover them.
pub const BRIDGES: &[(&str, &str)] = &[
    ("ValidationBridge", "com.foodshare.core.validation.*"),
    ("GeoIntelligenceBridge", "com.foodshare.core.geo.*"),
    ("ContentModerationBridge", "com.foodshare.core.moderation.*"),
];

/// Run the Skip cross-platform bridge tests.
///
/// A bridge with no tests is not a failure: the report says so, and the
/// run continues.
pub async fn run_bridge_tests(layout: &Layout) -> Vec<BuildOutcome> {
    if !layout.android_dir.is_dir() {
        return Vec::new();
    }
    let gradlew = layout.android_dir.join("gradlew");
    let mut outcomes = Vec::new();
    for (name, target) in BRIDGES {
        let outcome = run(
            &gradlew.display().to_string(),
            &[":app:testDebugUnitTest", "--tests", target, "--quiet"],
            &layout.android_dir,
            name,
            None,
        )
        .await;
        outcomes.push(BuildOutcome {
            target: (*name).to_string(),
            success: outcome.success,
            duration_ms: outcome.duration_ms,
            artifact: None,
            error: outcome.error,
        });
    }
    outcomes
}

/// Run a command, streaming its output to the terminal.
async fn run(
    program: &str,
    args: &[&str],
    cwd: &Path,
    target: &str,
    env: Option<Vec<(String, String)>>,
) -> BuildOutcome {
    let started = Instant::now();
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    if let Some(env) = env {
        command.env_clear();
        command.envs(env);
    }

    match command.status().await {
        Ok(status) if status.success() => BuildOutcome {
            target: target.to_string(),
            success: true,
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            artifact: None,
            error: None,
        },
        Ok(status) => BuildOutcome {
            target: target.to_string(),
            success: false,
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            artifact: None,
            error: Some(format!("exited with {}", status.code().unwrap_or(-1))),
        },
        Err(e) => BuildOutcome {
            target: target.to_string(),
            success: false,
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            artifact: None,
            error: Some(format!("could not run {program}: {e}")),
        },
    }
}
