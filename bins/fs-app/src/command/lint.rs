//! The `lint` command: swiftlint over files or directories.

use foodshare_cli::output::Status;
use foodshare_core::error::exit_codes;
use foodshare_core::config::Config;
use std::path::PathBuf;
use crate::command::shared::{paths_or_default};

pub(crate) fn run_lint(
    files: &[PathBuf],
    strict: Option<bool>,
    fix: bool,
    lang: &str,
    config: &Config,
) -> i32 {
    let mut exit_code = exit_codes::SUCCESS;

    // The flag wins over the configuration; the configuration wins over
    // the default. A repository that writes `strict = true` in its
    // configuration means it, whether or not the caller repeats it.
    let strict = strict.unwrap_or(config.schema.lint.strict);

    if lang == "kotlin" || lang == "both" || lang == "android" {
        use fs_app::kotlin_tools;

        if !kotlin_tools::has_ktlint() {
            Status::error("ktlint not found");
            exit_code = exit_codes::FAILURE;
        } else {
            Status::info("Linting Kotlin files...");
            match kotlin_tools::check_directory(std::path::Path::new("app")) {
                Ok(result) => {
                    if result.success {
                        Status::success("Kotlin lint passed");
                    } else {
                        Status::error("Kotlin lint found issues");
                        println!("{}", result.stdout);
                        if strict {
                            exit_code = exit_codes::FAILURE;
                        }
                    }
                }
                Err(e) => {
                    Status::error(&format!("Lint error: {}", e));
                    exit_code = exit_codes::FAILURE;
                }
            }
        }
    }

    if lang == "swift" || lang == "both" || lang == "ios" {
        use fs_app::swift_tools;

        if !swift_tools::has_swiftlint() {
            Status::error("swiftlint not found. Install with: brew install swiftlint");
            return exit_codes::FAILURE;
        }

        // The paths the configuration names, or the ones the caller gave.
        let targets: Vec<PathBuf> = if files.is_empty() {
            paths_or_default(&config.schema.lint.paths, "FoodShare")
                .into_iter()
                .map(PathBuf::from)
                .collect()
        } else {
            files.to_vec()
        };

        for target in &targets {
            match lint_path(target, strict, fix) {
                Ok(result) => {
                    if result.success {
                        Status::success("Swift lint complete");
                    } else {
                        Status::error("Swift lint found issues");
                        println!("{}", result.stdout);
                        exit_code = exit_codes::FAILURE;
                    }
                }
                Err(e) => {
                    Status::error(&format!("Swift lint error: {}", e));
                    exit_code = exit_codes::FAILURE;
                }
            }
        }
    }

    exit_code
}

/// Lint one path, whether it is a file or a directory.
///
/// The command takes files, so a file is linted as a file. Treating it as
/// a directory meant the linter was pointed inside a path that is not a
/// directory, which found nothing and said nothing.
pub(crate) fn lint_path(
    path: &std::path::Path,
    strict: bool,
    fix: bool,
) -> foodshare_core::error::Result<foodshare_core::process::CommandResult> {
    use fs_app::swift_tools;

    if path.is_dir() {
        swift_tools::lint_directory(path, strict, fix)
    } else {
        let path = path.to_string_lossy().to_string();
        swift_tools::lint(&[&path], strict, fix)
    }
}
