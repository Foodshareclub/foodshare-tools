//! The `format` command: safe formatting with backup and snapshots, and
//! the legacy `--check` lint pass.

use crate::command::shared::paths_or_default;
use foodshare_cli::output::Status;
use foodshare_core::config::Config;
use foodshare_core::error::exit_codes;
use owo_colors::OwoColorize;
use std::path::PathBuf;

#[allow(clippy::fn_params_excessive_bools)]
#[allow(clippy::too_many_lines)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_format(
    files: &[PathBuf],
    lang: &str,
    check: bool,
    staged: bool,
    preview: bool,
    backup: bool,
    show_diff: bool,
    audit: bool,
    create_snapshot: bool,
    config: &Config,
) -> i32 {
    let mut exit_code = exit_codes::SUCCESS;

    if lang == "kotlin" || lang == "both" || lang == "android" {
        use fs_app::kotlin_tools;

        if kotlin_tools::has_ktlint() {
            Status::info("Formatting Kotlin files...");
            match kotlin_tools::format_directory(std::path::Path::new("app")) {
                Ok(result) => {
                    if result.success {
                        Status::success("Kotlin formatting complete");
                    } else {
                        Status::error("Kotlin formatting failed");
                        eprintln!("{}", result.stderr);
                        exit_code = exit_codes::FAILURE;
                    }
                }
                Err(e) => {
                    Status::error(&format!("Format error: {e}"));
                    exit_code = exit_codes::FAILURE;
                }
            }
        } else {
            Status::error("ktlint not found. Install with: brew install ktlint");
            exit_code = exit_codes::FAILURE;
        }
    }

    if lang == "swift" || lang == "both" || lang == "ios" {
        use fs_app::hooks::{SafeFormat, SafeFormatConfig, print_format_summary};
        use fs_app::swift_tools;

        if !swift_tools::has_swiftformat() {
            Status::error("swiftformat not found. Install with: brew install swiftformat");
            return exit_codes::FAILURE;
        }

        // Determine target files
        let target_files = if staged {
            match foodshare_core::git::GitRepo::open_current().and_then(|r| r.staged_swift_files())
            {
                Ok(f) => f,
                Err(e) => {
                    Status::error(&format!("Failed to get staged files: {e}"));
                    return exit_codes::FAILURE;
                }
            }
        } else if files.is_empty() {
            // Scan for Swift files in the paths the configuration names.
            // The configuration is what a repository writes; the directory
            // that used to be hardcoded here is only the fallback.
            let paths = paths_or_default(&config.schema.format.paths, "FoodShare");
            let excludes = &config.schema.general.exclude_paths;
            let mut scanned = Vec::new();
            for path in paths {
                scanned.extend(
                    foodshare_core::file_scanner::scan_swift_files_excluding(
                        std::path::Path::new(&path),
                        excludes,
                    )
                    .unwrap_or_default(),
                );
            }
            scanned
        } else {
            files.to_vec()
        };

        if target_files.is_empty() {
            Status::info("No Swift files to format");
        } else {
            // Legacy check mode - just run swiftformat --lint
            if check && !preview {
                let check_res = run_legacy_format_check(&target_files);
                if check_res != exit_codes::SUCCESS {
                    exit_code = check_res;
                }
            } else {
                // Enterprise-grade safe format
                let format_config = SafeFormatConfig {
                    preview,
                    backup,
                    show_diff,
                    audit,
                    create_snapshot,
                    ..Default::default()
                };

                let safe_format = match SafeFormat::new(format_config) {
                    Ok(sf) => sf,
                    Err(e) => {
                        Status::error(&format!("Failed to initialize SafeFormat: {e}"));
                        return exit_codes::FAILURE;
                    }
                };

                println!();
                println!("{}", "Safe Format".bold());
                println!("{}", "═".repeat(50));
                println!();

                if preview {
                    println!(
                        "  {} Preview mode enabled - no files will be modified",
                        "👁".yellow()
                    );
                }
                if create_snapshot {
                    println!("  {} Snapshot protection enabled", "📸".green());
                }
                if backup {
                    println!("  {} Stash backup enabled", "💾".green());
                }
                println!();

                match safe_format.format(&target_files) {
                    Ok(result) => {
                        print_format_summary(&result);

                        // The repository may ask for what was formatted to
                        // be staged. A repository that says so and does
                        // not get it would find the change unstaged and
                        // wonder why.
                        if config.schema.format.stage_fixed && !result.formatted_files.is_empty() {
                            match foodshare_core::git::GitRepo::open_current() {
                                Ok(repo) => match repo.stage_files(&result.formatted_files) {
                                    Ok(()) => Status::success(&format!(
                                        "Staged {} formatted file(s)",
                                        result.formatted_files.len()
                                    )),
                                    Err(e) => {
                                        Status::error(&format!("Could not stage the files: {e}"));
                                        exit_code = exit_codes::FAILURE;
                                    }
                                },
                                Err(e) => {
                                    Status::error(&format!("Could not stage the files: {e}"));
                                    exit_code = exit_codes::FAILURE;
                                }
                            }
                        }

                        if !result.failed_files.is_empty() {
                            exit_code = exit_codes::FAILURE;
                        }
                    }
                    Err(e) => {
                        Status::error(&format!("Format error: {e}"));
                        exit_code = exit_codes::FAILURE;
                    }
                }
            }
        }
    }

    exit_code
}

/// Legacy format check (swiftformat --lint)
pub(crate) fn run_legacy_format_check(files: &[PathBuf]) -> i32 {
    use fs_app::swift_tools;

    Status::info("Running format check (legacy mode)...");

    for file in files {
        if file.is_dir() {
            match swift_tools::format_directory(file, true) {
                Ok(result) => {
                    if !result.success {
                        Status::error("Format check failed - files need formatting");
                        return exit_codes::FAILURE;
                    }
                }
                Err(e) => {
                    Status::error(&format!("Format check error: {e}"));
                    return exit_codes::FAILURE;
                }
            }
        }
    }

    Status::success("Format check passed");
    exit_codes::SUCCESS
}
