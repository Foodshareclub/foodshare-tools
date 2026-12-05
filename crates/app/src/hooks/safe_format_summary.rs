//! The human-readable safe-format summary printer.

use super::safe_format_types::SafeFormatResult;
use owo_colors::OwoColorize;

/// Print format result summary
pub fn print_format_summary(result: &SafeFormatResult) {
    println!();

    let mode = if result.was_preview { " (preview)" } else { "" };

    if result.failed_files.is_empty() {
        print!("{} ", "✓".green());
    } else {
        print!("{} ", "⚠".yellow());
    }

    println!(
        "Format complete{}: {} formatted, {} unchanged, {} failed in {:.2}s",
        mode.yellow(),
        result.formatted_files.len(),
        result.unchanged_files.len(),
        result.failed_files.len(),
        result.duration.as_secs_f32()
    );

    if result.lines_changed > 0 {
        println!(
            "  {} lines changed across {} files",
            result.lines_changed,
            result.formatted_files.len()
        );
    }

    if let Some(ref snapshot) = result.snapshot_id {
        println!(
            "  {} Snapshot: fs-app protect restore --snapshot {}",
            "📸".blue(),
            snapshot
        );
    }

    if let Some(ref backup) = result.backup_ref {
        println!(
            "  {} Stash: git stash apply (search for '{}')",
            "💾".blue(),
            backup
        );
    }

    if !result.failed_files.is_empty() {
        println!();
        println!("  {} Failed files:", "Errors:".red().bold());
        for (file, error) in &result.failed_files {
            println!("    {} {}: {}", "✗".red(), file.display(), error);
        }
    }
}
