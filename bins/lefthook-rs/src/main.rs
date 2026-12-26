//! Lefthook-rs - Fast git hooks for Foodshare web
//!
//! OWASP security scanning and development tools for Next.js/React.
// Display and statistic code converts small counts and byte sizes to
// floating point for human-readable output; the precision limits of f64
// do not matter at these sizes.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use anyhow::Result;
use clap::{Parser, Subcommand};
use foodshare_cli::output::Status;
use foodshare_core::config::Config;
use foodshare_core::error::exit_codes;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "lefthook-rs")]
#[command(about = "Fast git hooks for Foodshare web")]
#[command(version)]
struct Cli {
    /// Enable verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Security checks (secrets, credentials, debug statements)
    Security {
        /// Files to check
        #[arg(trailing_var_arg = true)]
        files: Vec<String>,
    },

    /// Validate conventional commit message format
    ConventionalCommit {
        /// Path to commit message file
        #[arg(required = true)]
        message_file: String,
    },

    /// Check for protected branch push
    ProtectedBranch,

    /// Check for large files in staging
    LargeFiles {
        /// Maximum file size in KB
        #[arg(short, long, default_value = "500")]
        max_size: u64,
    },

    /// Next.js/React/Vercel security vulnerabilities check
    NextjsSecurity {
        /// Files to check
        #[arg(trailing_var_arg = true)]
        files: Vec<String>,
    },

    /// Check accessibility in JSX/TSX files
    Accessibility {
        /// Files to check
        #[arg(trailing_var_arg = true)]
        files: Vec<String>,
    },

    /// Analyze bundle size
    BundleSize {
        /// Threshold in KB
        #[arg(long)]
        threshold: Option<u64>,
    },

    /// Run all pre-commit checks
    PreCommit {
        /// Files to check
        #[arg(trailing_var_arg = true)]
        files: Vec<String>,
        /// Maximum file size in KB
        #[arg(short, long, default_value = "500")]
        max_size: u64,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    // Discover .foodshare-hooks.toml / foodshare-hooks.toml / .config/
    // foodshare-hooks.toml; fall back to defaults when absent.
    let config = Config::load(None)?;

    // The configuration may hold keys this build does not act on. They are
    // reported rather than dropped in silence: a repository that writes a
    // section the tool does not read should know that the section does
    // nothing. The report never fails the command.
    let report = config.unknown_keys_report();
    if !report.is_empty() {
        Status::warning(&report);
    }

    let result = match cli.command {
        Commands::Security { files } => run_security(&files, &config),
        Commands::ConventionalCommit { message_file } => {
            run_conventional_commit(&message_file, &config)
        }
        Commands::ProtectedBranch => run_protected_branch(),
        Commands::LargeFiles { max_size } => run_large_files(max_size),
        Commands::NextjsSecurity { files } => run_nextjs_security(&files),
        Commands::Accessibility { files } => run_accessibility(&files),
        Commands::BundleSize { threshold } => run_bundle_size(threshold),
        Commands::PreCommit { files, max_size } => run_pre_commit(&files, &config, max_size),
    };

    std::process::exit(result);
}

fn run_security(files: &[String], config: &Config) -> i32 {
    use foodshare_hooks::secrets;

    let paths: Vec<PathBuf> = if files.is_empty() {
        match foodshare_core::git::GitRepo::open_current().and_then(|r| r.staged_files()) {
            Ok(files) => files,
            Err(e) => {
                // A repository that cannot be read is not a repository with
                // nothing staged. The difference is the difference between
                // "there is nothing to find" and "we could not look", and
                // a scan that never looked must not report a clean bill.
                Status::failure(&e);
                return e.exit_code();
            }
        }
    } else {
        files.iter().map(PathBuf::from).collect()
    };

    // Fixture files are skipped by the scan (path scope, see
    // secrets::fixtures). Say so: a skip the output does not mention is
    // a skip nobody watched, and the estate's convention is that
    // fixture content is reviewed by definition, not by the hook.
    let fixture_count = paths
        .iter()
        .filter(|p| secrets::is_fixture_path(&p.to_string_lossy()))
        .count();
    if fixture_count > 0 {
        Status::info(&format!(
            "Skipping {fixture_count} fixture file(s) from the secret scan (secret-scanner tests and pattern definitions)"
        ));
    }

    let matches = secrets::scan_files_with_fixture_exclusions(&paths, &config.schema.secrets);
    secrets::print_results(&matches)
}

fn run_conventional_commit(message_file: &str, config: &Config) -> i32 {
    use foodshare_hooks::commit_msg;

    let path = PathBuf::from(message_file);

    match commit_msg::validate_commit_message(&path, &config.schema.commit_msg) {
        Ok(result) => {
            if result.valid {
                Status::success(result.message.as_deref().unwrap_or("Valid"));
            } else {
                commit_msg::print_error(
                    &std::fs::read_to_string(&path).unwrap_or_default(),
                    &config.schema.commit_msg.types,
                );
            }
            result.exit_code
        }
        Err(e) => {
            // The error carries its code, and the code says what kind of
            // failure this was.
            Status::failure_of(&e);
            foodshare_core::error::exit_code_of(&e)
        }
    }
}

/// The branches a push may not reach without a deliberate act.
///
/// The list is the estate's. A repository that needs another branch in it
/// changes this constant; the guard does not guess.
const PROTECTED_BRANCHES: [&str; 4] = ["main", "master", "production", "staging"];

fn run_protected_branch() -> i32 {
    use foodshare_core::git::GitRepo;

    match GitRepo::open_current().and_then(|r| r.current_branch()) {
        Ok(branch) => {
            if PROTECTED_BRANCHES.contains(&branch.as_str()) {
                // The guard exists to stop a push to a protected branch.
                // A warning that lets the push through is not a guard: the
                // pre-push hook runs this and takes the exit code as the
                // answer, so the answer has to be "no" here.
                Status::error(&format!(
                    "'{branch}' is a protected branch. Push to a branch of your own, or push here with --no-verify if you mean it."
                ));
                exit_codes::FAILURE
            } else {
                exit_codes::SUCCESS
            }
        }
        Err(e) => {
            Status::failure(&e);
            e.exit_code()
        }
    }
}

fn run_large_files(max_size_kb: u64) -> i32 {
    use foodshare_core::git::GitRepo;

    let max_bytes = max_size_kb * 1024;

    match GitRepo::open_current().and_then(|r| r.staged_files()) {
        Ok(files) => {
            let mut large_files = Vec::new();

            for file in files {
                if let Ok(metadata) = std::fs::metadata(&file)
                    && metadata.len() > max_bytes
                {
                    large_files.push((file, metadata.len()));
                }
            }

            if large_files.is_empty() {
                Status::success("No large files detected");
                exit_codes::SUCCESS
            } else {
                Status::error(&format!("Found {} large file(s):", large_files.len()));
                for (file, size) in large_files {
                    eprintln!("  - {} ({:.2} KB)", file.display(), size as f64 / 1024.0);
                }
                exit_codes::FAILURE
            }
        }
        Err(e) => {
            Status::failure(&e);
            e.exit_code()
        }
    }
}

fn run_nextjs_security(files: &[String]) -> i32 {
    use foodshare_web::nextjs_security;

    let paths: Vec<PathBuf> = if files.is_empty() {
        match foodshare_core::file_scanner::scan_ts_files(std::path::Path::new("src")) {
            Ok(paths) => paths,
            Err(e) => {
                // A scan that could not run is not a scan that found
                // nothing.
                Status::error(&format!("Scan error: {e}"));
                return exit_codes::FAILURE;
            }
        }
    } else {
        files.iter().map(PathBuf::from).collect()
    };

    if paths.is_empty() {
        Status::info("No files to scan");
        return exit_codes::SUCCESS;
    }

    match nextjs_security::scan_files(&paths) {
        Ok(findings) => nextjs_security::print_results(&findings),
        Err(e) => {
            Status::error(&format!("Scan error: {e}"));
            exit_codes::FAILURE
        }
    }
}

fn run_accessibility(files: &[String]) -> i32 {
    use foodshare_web::accessibility;

    let paths: Vec<PathBuf> = if files.is_empty() {
        match foodshare_core::file_scanner::FileScanner::new("src")
            .with_extensions(&["jsx", "tsx"])
            .scan()
        {
            Ok(paths) => paths,
            Err(e) => {
                // A check that could not run is not a check that found
                // nothing.
                Status::error(&format!("Check error: {e}"));
                return exit_codes::FAILURE;
            }
        }
    } else {
        files.iter().map(PathBuf::from).collect()
    };

    if paths.is_empty() {
        Status::info("No JSX/TSX files to check");
        return exit_codes::SUCCESS;
    }

    match accessibility::check_files(&paths) {
        Ok(issues) => accessibility::print_results(&issues),
        Err(e) => {
            Status::error(&format!("Check error: {e}"));
            exit_codes::FAILURE
        }
    }
}

fn run_bundle_size(threshold: Option<u64>) -> i32 {
    use foodshare_web::bundle_size;

    let build_dir = std::path::Path::new(".");

    match bundle_size::analyze_nextjs_build(build_dir) {
        Ok(analysis) => {
            bundle_size::print_analysis(&analysis, threshold);

            // The threshold is the reason the command takes one. A command
            // that reports a bundle over the threshold and then says
            // "success" reports and does nothing.
            if let Some(threshold) = threshold {
                let over: Vec<_> = analysis
                    .bundles
                    .iter()
                    .filter(|bundle| bundle.size > threshold * 1024)
                    .collect();
                if !over.is_empty() {
                    Status::error(&format!(
                        "{} bundle(s) exceed the {threshold} KB threshold",
                        over.len()
                    ));
                    for bundle in over {
                        eprintln!(
                            "  - {} ({:.1} KB)",
                            bundle.name,
                            bundle.size as f64 / 1024.0
                        );
                    }
                    return exit_codes::FAILURE;
                }
            }

            exit_codes::SUCCESS
        }
        Err(e) => {
            Status::error(&format!("Analysis error: {e}"));
            exit_codes::FAILURE
        }
    }
}

fn run_pre_commit(files: &[String], config: &Config, max_size_kb: u64) -> i32 {
    Status::info("Running pre-commit checks...");

    // Security check
    let security_result = run_security(files, config);
    if security_result != exit_codes::SUCCESS {
        return security_result;
    }

    // Large files check
    let large_files_result = run_large_files(max_size_kb);
    if large_files_result != exit_codes::SUCCESS {
        return large_files_result;
    }

    Status::success("All pre-commit checks passed");
    exit_codes::SUCCESS
}
