//! Detection: build verification and interactive change approval.
//!
//! Detects breakage after modifications and lets the user review
//! changes before they are applied.

use foodshare_core::error::Result;
use foodshare_core::process::run_command;
use owo_colors::OwoColorize;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Verify that code still builds after modifications
///
/// # Errors
///
/// Returns an error when the repository state cannot be read or the operation fails.
pub fn verify_build(quick: bool) -> Result<BuildVerification> {
    let start = Instant::now();

    print!("  {} Verifying build...", "●".blue());
    io::stdout().flush().ok();

    let args = if quick {
        // Quick syntax check only
        vec![
            "-scheme",
            "FoodShare",
            "-destination",
            "platform=iOS Simulator,name=iPhone 17 Pro Max",
            "build",
            "-quiet",
            "ONLY_ACTIVE_ARCH=YES",
            "BUILD_ACTIVE_RESOURCES_ONLY=YES",
        ]
    } else {
        // Full build
        vec![
            "-scheme",
            "FoodShare",
            "-destination",
            "platform=iOS Simulator,name=iPhone 17 Pro Max",
            "build",
        ]
    };

    let result = run_command("xcodebuild", &args)?;
    let duration = start.elapsed();

    print!("\r");

    if result.success {
        println!(
            "  {} Build verification passed {}",
            "✓".green(),
            format!("({:.1}s)", duration.as_secs_f32()).dimmed()
        );
        Ok(BuildVerification {
            success: true,
            duration,
            errors: Vec::new(),
        })
    } else {
        println!(
            "  {} Build verification FAILED {}",
            "✗".red(),
            format!("({:.1}s)", duration.as_secs_f32()).dimmed()
        );

        // Extract errors
        let errors: Vec<String> = result
            .stderr
            .lines()
            .filter(|l| l.contains("error:"))
            .map(String::from)
            .collect();

        Ok(BuildVerification {
            success: false,
            duration,
            errors,
        })
    }
}

/// Result of build verification via xcodebuild
#[derive(Debug)]
pub struct BuildVerification {
    /// Whether the build succeeded
    pub success: bool,
    /// Duration of the build process
    pub duration: Duration,
    /// List of error strings extracted from xcodebuild output
    pub errors: Vec<String>,
}

/// Show changes and get user approval
///
/// # Errors
///
/// Returns an error when the repository state cannot be read or the operation fails.
pub fn get_interactive_approval(changes: &[FileChange]) -> Result<ApprovalDecision> {
    println!();
    println!("{}", "═".repeat(60));
    println!("{}", "Changes requiring approval:".bold());
    println!("{}", "═".repeat(60));
    println!();

    for change in changes {
        let change_marker = match change.change_type {
            ChangeType::Modified => "M".yellow().to_string(),
            ChangeType::Added => "A".green().to_string(),
            ChangeType::Deleted => "D".red().to_string(),
        };
        println!(
            "  {} {} ({} → {})",
            change_marker,
            change.path.display(),
            format!("+{}", change.insertions).green(),
            format!("-{}", change.deletions).red()
        );

        // Show preview of changes
        if !change.preview.is_empty() {
            for line in change.preview.iter().take(5) {
                if line.starts_with('+') {
                    println!("    {}", line.green());
                } else if line.starts_with('-') {
                    println!("    {}", line.red());
                } else {
                    println!("    {}", line.dimmed());
                }
            }
            if change.preview.len() > 5 {
                println!(
                    "    {} more lines...",
                    format!("... {} ", change.preview.len() - 5).dimmed()
                );
            }
        }
        println!();
    }

    println!("{}", "─".repeat(60));
    print!(
        "{}",
        "Apply these changes? [y]es / [n]o / [p]review all / [r]evert: ".bold()
    );
    io::stdout().flush().ok();

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;

    match input.trim().to_lowercase().as_str() {
        "y" | "yes" => Ok(ApprovalDecision::Approve),
        "p" | "preview" => Ok(ApprovalDecision::PreviewAll),
        "r" | "revert" => Ok(ApprovalDecision::Revert),
        _ => Ok(ApprovalDecision::Reject),
    }
}

/// Information about a single file change for user approval
#[derive(Debug)]
pub struct FileChange {
    /// Path to the changed file
    pub path: PathBuf,
    /// Type of change (Modified, Added, Deleted)
    pub change_type: ChangeType,
    /// Number of added lines
    pub insertions: usize,
    /// Number of removed lines
    pub deletions: usize,
    /// Preview strings of the changes (diff hunks)
    pub preview: Vec<String>,
}

/// Classification of source code changes
#[derive(Debug)]
pub enum ChangeType {
    /// File content was modified
    Modified,
    /// New file was created
    Added,
    /// File was removed
    Deleted,
}

/// User's decision when prompted for change approval
#[derive(Debug, PartialEq, Eq)]
pub enum ApprovalDecision {
    /// Proceed with the changes
    Approve,
    /// Abort the operation
    Reject,
    /// Show a full diff of all changes
    PreviewAll,
    /// Discard current changes and return to the previous state
    Revert,
}
