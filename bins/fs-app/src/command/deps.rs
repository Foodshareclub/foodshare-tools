//! The `deps` command: resolve and update Swift package dependencies.

use clap::Subcommand;
use foodshare_cli::output::Status;
use foodshare_core::error::exit_codes;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum DepsAction {
    /// Resolve package dependencies
    Resolve {
        /// Package directory (default: current directory)
        #[arg(long, default_value = ".")]
        path: PathBuf,
    },
    /// Update package dependencies to latest versions
    Update {
        /// Package directory (default: current directory)
        #[arg(long, default_value = ".")]
        path: PathBuf,
    },
}

#[allow(clippy::needless_pass_by_value)]
pub(crate) fn run_deps(action: DepsAction) -> i32 {
    use fs_app::swift_tools;

    // Extract path and determine action type
    let (path, is_update) = match &action {
        DepsAction::Resolve { path } => (path, false),
        DepsAction::Update { path } => (path, true),
    };

    // Check for Package.swift before proceeding
    let package_swift = path.join("Package.swift");
    if !package_swift.exists() {
        Status::error(&format!(
            "No Package.swift found in {}",
            if path.as_os_str() == "." {
                "current directory".to_string()
            } else {
                path.display().to_string()
            }
        ));
        Status::info("Run this command from a Swift package directory");
        return exit_codes::FAILURE;
    }

    // Check for Package.resolved (optional warning)
    let package_resolved = path.join("Package.resolved");
    if !package_resolved.exists() && !is_update {
        Status::warning("No Package.resolved found - dependencies are not locked");
    }

    if is_update {
        Status::info("Updating Swift package dependencies...");
        Status::warning("This will modify Package.resolved");
        match swift_tools::update_dependencies(path) {
            Ok(result) => {
                if result.success {
                    Status::success("Dependencies updated");
                    exit_codes::SUCCESS
                } else {
                    Status::error("Failed to update dependencies");
                    eprintln!("{}", result.combined_output());
                    exit_codes::FAILURE
                }
            }
            Err(e) => {
                Status::error(&format!("Update error: {e}"));
                exit_codes::FAILURE
            }
        }
    } else {
        Status::info("Resolving Swift package dependencies...");
        match swift_tools::resolve_dependencies(path) {
            Ok(result) => {
                if result.success {
                    Status::success("Dependencies resolved");
                    exit_codes::SUCCESS
                } else {
                    Status::error("Failed to resolve dependencies");
                    eprintln!("{}", result.combined_output());
                    exit_codes::FAILURE
                }
            }
            Err(e) => {
                Status::error(&format!("Resolve error: {e}"));
                exit_codes::FAILURE
            }
        }
    }
}
