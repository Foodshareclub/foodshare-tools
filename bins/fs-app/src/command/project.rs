//! The `project` command: Xcode project status (missing files, broken
//! references, duplicates) and Xcode project maintenance.

use clap::Subcommand;
use foodshare_cli::output::Status;
use foodshare_core::config::Config;
use foodshare_core::error::exit_codes;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum ProjectAction {
    /// Show project status (missing files, broken refs, duplicates)
    Status {
        /// Path to .xcodeproj (defaults to the configuration)
        #[arg(long)]
        project: Option<PathBuf>,
        /// Target name (defaults to the configuration)
        #[arg(long)]
        target: Option<String>,
        /// Source directory (defaults to the configuration)
        #[arg(long)]
        source_dir: Option<String>,
    },
    /// Find missing files (on disk but not in build phase)
    Missing {
        /// Path to .xcodeproj (defaults to the configuration)
        #[arg(long)]
        project: Option<PathBuf>,
        /// Target name (defaults to the configuration)
        #[arg(long)]
        target: Option<String>,
        /// Source directory (defaults to the configuration)
        #[arg(long)]
        source_dir: Option<String>,
    },
    /// Find broken references (in project but file doesn't exist)
    Broken {
        /// Path to .xcodeproj (defaults to the configuration)
        #[arg(long)]
        project: Option<PathBuf>,
    },
    /// Find duplicate build file references
    Duplicates {
        /// Path to .xcodeproj (defaults to the configuration)
        #[arg(long)]
        project: Option<PathBuf>,
        /// Target name (defaults to the configuration)
        #[arg(long)]
        target: Option<String>,
    },
    /// Add files to the Xcode project
    Add {
        /// Files to add to the project
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Path to .xcodeproj (defaults to the configuration)
        #[arg(long)]
        project: Option<PathBuf>,
        /// Target name to add source files to (defaults to the configuration)
        #[arg(long)]
        target: Option<String>,
        /// Group path (e.g., "FoodShare/Core/Design")
        #[arg(long)]
        group: Option<String>,
        /// Preview changes without modifying the project
        #[arg(long)]
        dry_run: bool,
    },
}

#[allow(clippy::ref_option)]
/// The Xcode project to work on, from the configuration.
pub(crate) fn project_path_of(project: &Option<PathBuf>, config: &Config) -> PathBuf {
    project.clone().unwrap_or_else(|| {
        PathBuf::from(format!("{}.xcodeproj", config.schema.general.project_name))
    })
}

#[allow(clippy::ref_option)]
/// The build target to work on, from the configuration.
pub(crate) fn project_target_of(target: &Option<String>, config: &Config) -> String {
    target
        .clone()
        .unwrap_or_else(|| config.schema.general.project_name.clone())
}

#[allow(clippy::ref_option)]
/// The source directory to work on, from the configuration.
pub(crate) fn project_source_dir_of(source_dir: &Option<String>, config: &Config) -> String {
    source_dir
        .clone()
        .unwrap_or_else(|| config.schema.general.source_dir.clone())
}

#[allow(clippy::too_many_lines)]
pub(crate) fn run_project(action: ProjectAction, config: &Config) -> i32 {
    use fs_app::xcodeproj::XcodeProject;
    use owo_colors::OwoColorize;

    match action {
        ProjectAction::Status {
            project,
            target,
            source_dir,
        } => {
            let project = project_path_of(&project, config);
            let target = project_target_of(&target, config);
            let source_dir = project_source_dir_of(&source_dir, config);

            Status::info(&format!("Analyzing {}...", project.display()));

            match XcodeProject::open(&project) {
                Ok(proj) => match proj.status(&target, &source_dir) {
                    Ok(status) => {
                        println!();
                        status.print();

                        if status.is_clean() {
                            println!();
                            Status::success("Project is clean!");
                        } else {
                            println!();
                            Status::warning("Project has issues. Run subcommands for details.");
                        }
                        exit_codes::SUCCESS
                    }
                    Err(e) => {
                        Status::error(&format!("Analysis failed: {e}"));
                        exit_codes::FAILURE
                    }
                },
                Err(e) => {
                    Status::error(&format!("Failed to open project: {e}"));
                    exit_codes::FAILURE
                }
            }
        }

        ProjectAction::Missing {
            project,
            target,
            source_dir,
        } => {
            let project = project_path_of(&project, config);
            let target = project_target_of(&target, config);
            let source_dir = project_source_dir_of(&source_dir, config);
            match XcodeProject::open(&project) {
                Ok(proj) => match proj.find_missing_files(&target, &source_dir) {
                    Ok(missing) => {
                        if missing.is_empty() {
                            Status::success("No missing files found");
                        } else {
                            println!(
                                "{}",
                                "Missing files (on disk but not in build phase):".bold()
                            );
                            println!();
                            for path in &missing {
                                println!("  {} {}", "+".green(), path.display());
                            }
                            println!();
                            println!("Total: {} file(s)", missing.len());
                        }
                        exit_codes::SUCCESS
                    }
                    Err(e) => {
                        Status::error(&format!("Scan failed: {e}"));
                        exit_codes::FAILURE
                    }
                },
                Err(e) => {
                    Status::error(&format!("Failed to open project: {e}"));
                    exit_codes::FAILURE
                }
            }
        }

        ProjectAction::Broken { project } => {
            let project = project_path_of(&project, config);
            match XcodeProject::open(&project) {
                Ok(proj) => {
                    let broken = proj.find_broken_references();
                    if broken.is_empty() {
                        Status::success("No broken references found");
                    } else {
                        println!(
                            "{}",
                            "Broken references (in project but file doesn't exist):".bold()
                        );
                        println!();
                        for fr in &broken {
                            println!("  {} {}", "✗".red(), fr.path);
                        }
                        println!();
                        println!("Total: {} reference(s)", broken.len());
                    }
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Failed to open project: {e}"));
                    exit_codes::FAILURE
                }
            }
        }

        ProjectAction::Duplicates { project, target } => {
            let project = project_path_of(&project, config);
            let target = project_target_of(&target, config);
            match XcodeProject::open(&project) {
                Ok(proj) => {
                    let duplicates = proj.find_duplicate_build_files(&target);
                    if duplicates.is_empty() {
                        Status::success("No duplicate references found");
                    } else {
                        println!("{}", "Duplicate build file references:".bold());
                        println!();
                        for (file_ref_id, build_files) in &duplicates {
                            println!(
                                "  File ref {}: {} duplicates",
                                file_ref_id,
                                build_files.len()
                            );
                        }
                        println!();
                        println!("Total: {} file(s) with duplicates", duplicates.len());
                    }
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Failed to open project: {e}"));
                    exit_codes::FAILURE
                }
            }
        }

        ProjectAction::Add {
            files,
            project,
            target,
            group,
            dry_run,
        } => {
            let project = project_path_of(&project, config);
            let target = project_target_of(&target, config);

            if dry_run {
                Status::info("Dry run mode - no changes will be made");
            }

            match XcodeProject::open(&project) {
                Ok(mut proj) => {
                    let mut added = 0;
                    let mut skipped = 0;
                    let mut failed = 0;

                    for file in &files {
                        match proj.add_file(file, &target, group.as_deref()) {
                            Ok(result) => {
                                if result.already_exists {
                                    println!(
                                        "  {} {} (already in project)",
                                        "~".yellow(),
                                        file.display()
                                    );
                                    skipped += 1;
                                } else {
                                    println!("  {} {}", "+".green(), file.display());
                                    added += 1;
                                }
                            }
                            Err(e) => {
                                println!("  {} {} - {}", "✗".red(), file.display(), e);
                                failed += 1;
                            }
                        }
                    }

                    println!();
                    println!("Added: {added}, Skipped: {skipped}, Failed: {failed}");

                    if !dry_run && added > 0 {
                        match proj.save() {
                            Ok(()) => {
                                Status::success(
                                    "Project saved (backup created at project.pbxproj.backup)",
                                );
                            }
                            Err(e) => {
                                Status::error(&format!("Failed to save project: {e}"));
                                return exit_codes::FAILURE;
                            }
                        }
                    } else if dry_run && added > 0 {
                        Status::info("Run without --dry-run to apply changes");
                    }

                    if failed > 0 {
                        exit_codes::FAILURE
                    } else {
                        exit_codes::SUCCESS
                    }
                }
                Err(e) => {
                    Status::error(&format!("Failed to open project: {e}"));
                    exit_codes::FAILURE
                }
            }
        }
    }
}
