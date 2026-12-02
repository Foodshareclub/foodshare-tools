//! Print helpers: human-readable output for guards and snapshots.

use super::guard::{PendingCommit, PendingPush};
use super::quarantine::{RestoreResult, SnapshotIndexEntry};
use chrono::{DateTime, Local};
use owo_colors::OwoColorize;

/// Print pending commit info
pub fn print_pending_commit(pending: &PendingCommit) {
    println!();
    println!("{}", "═".repeat(60));
    println!("{}", "COMMIT GUARD - What will be committed:".bold());
    println!("{}", "═".repeat(60));
    println!();
    println!("  Branch: {}", pending.branch.cyan());
    println!();

    for file in &pending.files {
        let status_marker = if file.is_new {
            "A".green().to_string()
        } else {
            "M".yellow().to_string()
        };
        println!(
            "  {} {} ({}, {})",
            status_marker,
            file.path.display(),
            format!("+{}", file.insertions).green(),
            format!("-{}", file.deletions).red()
        );
    }

    println!();
    println!(
        "  Total: {} files, {}, {}",
        pending.files.len(),
        format!("+{}", pending.total_insertions).green(),
        format!("-{}", pending.total_deletions).red()
    );
    println!("{}", "═".repeat(60));
}

/// Print pending push info
pub fn print_pending_push(pending: &PendingPush) {
    println!();
    println!("{}", "═".repeat(60));
    println!("{}", "PUSH GUARD - What will be pushed:".bold());
    println!("{}", "═".repeat(60));
    println!();
    println!(
        "  Target: {}/{}",
        pending.remote.cyan(),
        pending.branch.cyan()
    );
    println!("  Commits: {}", pending.commits.len());
    println!();

    for commit in pending.commits.iter().take(10) {
        let short_hash = if commit.hash.len() >= 7 {
            &commit.hash[..7]
        } else {
            &commit.hash
        };
        println!("    {} {}", short_hash.yellow(), commit.message);
    }
    if pending.commits.len() > 10 {
        println!("    ... and {} more commits", pending.commits.len() - 10);
    }

    println!();
    println!(
        "  Total: {} files, {}, {}",
        pending.files_changed,
        format!("+{}", pending.insertions).green(),
        format!("-{}", pending.deletions).red()
    );
    println!("{}", "═".repeat(60));
}

/// Print snapshot list
pub fn print_snapshot_list(snapshots: &[SnapshotIndexEntry]) {
    println!();
    println!("{}", "═".repeat(70));
    println!("{}", "CODE PROTECTION SNAPSHOTS".bold());
    println!("{}", "═".repeat(70));
    println!();

    if snapshots.is_empty() {
        println!("  No snapshots found.");
        println!();
        return;
    }

    println!(
        "  {:<20} {:<12} {:<8} {}",
        "ID".bold(),
        "TRIGGER".bold(),
        "FILES".bold(),
        "TIMESTAMP".bold()
    );
    println!("  {}", "─".repeat(66));

    for snap in snapshots.iter().take(20) {
        let local_time: DateTime<Local> = snap.timestamp.into();
        println!(
            "  {:<20} {:<12} {:<8} {}",
            snap.id.cyan(),
            snap.trigger.to_string(),
            snap.file_count,
            local_time.format("%Y-%m-%d %H:%M:%S")
        );
    }

    if snapshots.len() > 20 {
        println!("  ... and {} more snapshots", snapshots.len() - 20);
    }

    println!();
    println!("  {}", "Recovery commands:".bold());
    println!("    fs-app protect restore --latest");
    println!("    fs-app protect restore --snapshot <ID>");
    println!("{}", "═".repeat(70));
}

/// Print restore result
pub fn print_restore_result(result: &RestoreResult) {
    println!();

    if result.dry_run {
        println!("{}", "DRY RUN - No files were modified".yellow().bold());
        println!();
    }

    if !result.restored_files.is_empty() {
        println!(
            "{} {} file(s):",
            if result.dry_run {
                "Would restore"
            } else {
                "Restored"
            },
            result.restored_files.len()
        );
        for file in &result.restored_files {
            println!("  {} {}", "✓".green(), file.display());
        }
    }

    if !result.skipped_files.is_empty() {
        println!();
        println!(
            "Skipped {} file(s) (no changes):",
            result.skipped_files.len()
        );
        for file in &result.skipped_files {
            println!("  {} {}", "○".dimmed(), file.display());
        }
    }

    if !result.failed_files.is_empty() {
        println!();
        println!("{} {} file(s):", "Failed".red(), result.failed_files.len());
        for (file, error) in &result.failed_files {
            println!("  {} {} - {}", "✗".red(), file.display(), error);
        }
    }

    println!();
}
