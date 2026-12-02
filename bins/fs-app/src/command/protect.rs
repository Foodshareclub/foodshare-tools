//! The `protect` command: snapshots, restore, recovery and safety guards.

use crate::cli::ProtectAction;
use foodshare_cli::output::Status;
use foodshare_core::error::exit_codes;
use owo_colors::OwoColorize;

// ============================================================================
// CODE PROTECTION COMMANDS
// ============================================================================

pub(crate) fn run_protect(action: ProtectAction) -> i32 {
    use fs_app::code_protection::{
        CommitGuard, OperationHistory, ProtectionConfig, PushGuard, SnapshotManager,
        SnapshotTrigger, print_pending_commit, print_pending_push, print_restore_result,
        print_snapshot_list, verify_build,
    };

    let config = ProtectionConfig::default();

    match action {
        ProtectAction::List { limit } => {
            let manager = match SnapshotManager::new(config) {
                Ok(m) => m,
                Err(e) => {
                    Status::error(&format!("Failed to initialize snapshot manager: {}", e));
                    return exit_codes::FAILURE;
                }
            };

            match manager.list_snapshots() {
                Ok(snapshots) => {
                    let limited: Vec<_> = snapshots.into_iter().take(limit).collect();
                    print_snapshot_list(&limited);
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Failed to list snapshots: {}", e));
                    exit_codes::FAILURE
                }
            }
        }

        ProtectAction::Snapshot { description, files } => {
            let manager = match SnapshotManager::new(config) {
                Ok(m) => m,
                Err(e) => {
                    Status::error(&format!("Failed to initialize snapshot manager: {}", e));
                    return exit_codes::FAILURE;
                }
            };

            // Get files to snapshot
            let target_files = if files.is_empty() {
                // Snapshot all modified files
                match foodshare_core::git::GitRepo::open_current()
                    .and_then(|r| r.uncommitted_files())
                {
                    Ok(f) => f,
                    Err(e) => {
                        Status::error(&format!("Failed to get modified files: {}", e));
                        return exit_codes::FAILURE;
                    }
                }
            } else {
                files
            };

            if target_files.is_empty() {
                Status::info("No files to snapshot");
                return exit_codes::SUCCESS;
            }

            println!();
            println!("{}", "Creating snapshot...".bold());

            match manager.create_snapshot(&target_files, SnapshotTrigger::Manual, &description) {
                Ok(snapshot) => {
                    println!();
                    Status::success(&format!(
                        "Snapshot created: {} ({} files)",
                        snapshot.id,
                        snapshot.files.len()
                    ));
                    println!();
                    println!("  Recovery command:");
                    println!(
                        "    {} protect restore --snapshot {}",
                        "fs-app".cyan(),
                        snapshot.id
                    );
                    println!();
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Failed to create snapshot: {}", e));
                    exit_codes::FAILURE
                }
            }
        }

        ProtectAction::Restore {
            latest,
            snapshot,
            file,
            dry_run,
        } => {
            let manager = match SnapshotManager::new(config) {
                Ok(m) => m,
                Err(e) => {
                    Status::error(&format!("Failed to initialize snapshot manager: {}", e));
                    return exit_codes::FAILURE;
                }
            };

            // Get the snapshot to restore from
            let snap = if latest {
                match manager.get_latest_snapshot() {
                    Ok(Some(s)) => s,
                    Ok(None) => {
                        Status::error("No snapshots found");
                        return exit_codes::FAILURE;
                    }
                    Err(e) => {
                        Status::error(&format!("Failed to get latest snapshot: {}", e));
                        return exit_codes::FAILURE;
                    }
                }
            } else if let Some(id) = snapshot {
                match manager.get_snapshot(&id) {
                    Ok(Some(s)) => s,
                    Ok(None) => {
                        Status::error(&format!("Snapshot not found: {}", id));
                        return exit_codes::FAILURE;
                    }
                    Err(e) => {
                        Status::error(&format!("Failed to get snapshot: {}", e));
                        return exit_codes::FAILURE;
                    }
                }
            } else {
                Status::error("Please specify --latest or --snapshot <ID>");
                return exit_codes::FAILURE;
            };

            println!();
            println!("{}", format!("Restoring from snapshot: {}", snap.id).bold());
            println!("  Created: {}", snap.timestamp);
            println!("  Trigger: {}", snap.trigger);
            println!("  Files: {}", snap.files.len());
            println!();

            let files_to_restore = file.map(|f| vec![f]);
            match manager.restore_snapshot(&snap, files_to_restore.as_deref(), dry_run) {
                Ok(result) => {
                    print_restore_result(&result);

                    if result.failed_files.is_empty() {
                        exit_codes::SUCCESS
                    } else {
                        exit_codes::FAILURE
                    }
                }
                Err(e) => {
                    Status::error(&format!("Failed to restore: {}", e));
                    exit_codes::FAILURE
                }
            }
        }

        ProtectAction::CommitGuard => {
            let guard = match CommitGuard::new() {
                Ok(g) => g,
                Err(e) => {
                    Status::error(&format!("Failed to initialize commit guard: {}", e));
                    return exit_codes::FAILURE;
                }
            };

            match guard.show_pending_commit() {
                Ok(pending) => {
                    if pending.files.is_empty() {
                        Status::info("No staged changes to commit");
                    } else {
                        print_pending_commit(&pending);
                    }
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Failed to analyze pending commit: {}", e));
                    exit_codes::FAILURE
                }
            }
        }

        ProtectAction::PushGuard { remote, branch } => {
            let guard = match PushGuard::new() {
                Ok(g) => g,
                Err(e) => {
                    Status::error(&format!("Failed to initialize push guard: {}", e));
                    return exit_codes::FAILURE;
                }
            };

            let branch_name = branch.unwrap_or_else(|| {
                foodshare_core::git::GitRepo::open_current()
                    .and_then(|r| r.current_branch())
                    .unwrap_or_else(|_| "main".to_string())
            });

            match guard.show_pending_push(&remote, &branch_name) {
                Ok(pending) => {
                    if pending.commits.is_empty() {
                        Status::info("Nothing to push - up to date with remote");
                    } else {
                        print_pending_push(&pending);
                    }
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Failed to analyze pending push: {}", e));
                    exit_codes::FAILURE
                }
            }
        }

        ProtectAction::VerifyBuild { quick } => match verify_build(quick) {
            Ok(result) => {
                if result.success {
                    exit_codes::SUCCESS
                } else {
                    println!();
                    println!("{}", "Build errors:".red().bold());
                    for error in result.errors.iter().take(10) {
                        println!("  {}", error);
                    }
                    exit_codes::FAILURE
                }
            }
            Err(e) => {
                Status::error(&format!("Build verification failed: {}", e));
                exit_codes::FAILURE
            }
        },

        ProtectAction::History { limit } => {
            let data_dir = std::path::Path::new(".foodshare-hooks");
            let history = match OperationHistory::new(data_dir) {
                Ok(h) => h,
                Err(e) => {
                    Status::error(&format!("Failed to load history: {}", e));
                    return exit_codes::FAILURE;
                }
            };

            match history.recent(limit) {
                Ok(records) => {
                    println!();
                    println!("{}", "═".repeat(70));
                    println!("{}", "OPERATION HISTORY".bold());
                    println!("{}", "═".repeat(70));
                    println!();

                    if records.is_empty() {
                        println!("  No operations recorded yet.");
                    } else {
                        for record in &records {
                            let status = if record.success {
                                "✓".green().to_string()
                            } else {
                                "✗".red().to_string()
                            };
                            println!(
                                "  {} {} {} - {} ({} files)",
                                status,
                                record.timestamp.format("%Y-%m-%d %H:%M"),
                                record.operation.to_string().cyan(),
                                record.details,
                                record.affected_files.len()
                            );
                        }
                    }
                    println!();
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Failed to load history: {}", e));
                    exit_codes::FAILURE
                }
            }
        }

        ProtectAction::Status => {
            println!();
            println!("{}", "═".repeat(60));
            println!("{}", "CODE PROTECTION STATUS".bold());
            println!("{}", "═".repeat(60));
            println!();

            let config = ProtectionConfig::default();
            println!("  Configuration:");
            let snap_status = if config.snapshots_enabled {
                "✓".green().to_string()
            } else {
                "✗".red().to_string()
            };
            let build_status = if config.verify_build {
                "✓".green().to_string()
            } else {
                "✗".red().to_string()
            };
            let interactive_status = if config.interactive_approval {
                "✓".green().to_string()
            } else {
                "○".dimmed().to_string()
            };
            println!("    Snapshots enabled: {}", snap_status);
            println!("    Build verification: {}", build_status);
            println!("    Interactive approval: {}", interactive_status);
            println!("    Max snapshots: {}", config.max_snapshots);
            println!();

            println!("  Protected paths:");
            for path in &config.protected_paths {
                println!("    {} {}", "•".dimmed(), path);
            }
            println!();

            // Count snapshots
            if let Ok(manager) = SnapshotManager::new(config.clone()) {
                if let Ok(snapshots) = manager.list_snapshots() {
                    println!("  Snapshots: {} stored", snapshots.len());
                    if let Some(latest) = snapshots.first() {
                        println!(
                            "  Latest: {} ({})",
                            latest.id,
                            latest.timestamp.format("%Y-%m-%d %H:%M")
                        );
                    }
                }
            }

            println!();
            println!("{}", "═".repeat(60));
            exit_codes::SUCCESS
        }
    }
}
