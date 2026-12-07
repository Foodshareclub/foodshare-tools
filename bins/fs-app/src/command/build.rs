//! The `build` and `test` commands.

use crate::command::shared::{destination_of, scheme_of};
use foodshare_cli::output::Status;
use foodshare_core::config::Config;
use foodshare_core::error::exit_codes;

pub(crate) fn run_build(
    configuration: &str,
    clean: bool,
    platform: &str,
    bundle: bool,
    config: &Config,
) -> i32 {
    if platform == "android" {
        use fs_app::gradle;
        let project_dir = std::path::Path::new(".");

        if clean {
            Status::info("Cleaning...");
            if let Err(e) = gradle::clean(project_dir) {
                Status::error(&format!("Clean failed: {}", e));
                return exit_codes::FAILURE;
            }
        }

        Status::info(&format!(
            "Building {} {}...",
            configuration,
            if bundle { "bundle" } else { "APK" }
        ));

        let result = if bundle {
            if configuration == "release" {
                gradle::bundle_release(project_dir)
            } else {
                gradle::bundle_debug(project_dir)
            }
        } else if configuration == "release" {
            gradle::build_release(project_dir)
        } else {
            gradle::build_debug(project_dir)
        };

        match result {
            Ok(r) => {
                if r.success {
                    Status::success("Build succeeded");
                    exit_codes::SUCCESS
                } else {
                    Status::error("Build failed");
                    eprintln!("{}", r.stderr);
                    exit_codes::FAILURE
                }
            }
            Err(e) => {
                Status::error(&format!("Build error: {}", e));
                exit_codes::FAILURE
            }
        }
    } else {
        use fs_app::xcode;

        if !xcode::is_xcode_available() {
            Status::error("Xcode not found");
            return exit_codes::FAILURE;
        }

        Status::info(&format!("Building {} configuration...", configuration));

        match xcode::build(
            &scheme_of(config),
            configuration,
            &destination_of(config),
            clean,
        ) {
            Ok(result) => {
                if result.success {
                    Status::success("Build succeeded");
                    exit_codes::SUCCESS
                } else {
                    Status::error("Build failed");
                    eprintln!("{}", result.stderr);
                    exit_codes::FAILURE
                }
            }
            Err(e) => {
                Status::error(&format!("Build error: {}", e));
                exit_codes::FAILURE
            }
        }
    }
}

pub(crate) fn run_test(coverage: bool, platform: &str, config: &Config) -> i32 {
    if platform == "android" {
        use fs_app::gradle;

        Status::info("Running tests...");

        match gradle::test(std::path::Path::new(".")) {
            Ok(result) => {
                if result.success {
                    Status::success("Tests passed");
                    exit_codes::SUCCESS
                } else {
                    Status::error("Tests failed");
                    eprintln!("{}", result.stderr);
                    exit_codes::FAILURE
                }
            }
            Err(e) => {
                Status::error(&format!("Test error: {}", e));
                exit_codes::FAILURE
            }
        }
    } else {
        use fs_app::xcode;

        Status::info("Running tests...");

        match xcode::test(&scheme_of(config), &destination_of(config), coverage) {
            Ok(result) => {
                if result.success {
                    Status::success("Tests passed");
                    exit_codes::SUCCESS
                } else {
                    Status::error("Tests failed");
                    eprintln!("{}", result.stderr);
                    exit_codes::FAILURE
                }
            }
            Err(e) => {
                Status::error(&format!("Test error: {}", e));
                exit_codes::FAILURE
            }
        }
    }
}
