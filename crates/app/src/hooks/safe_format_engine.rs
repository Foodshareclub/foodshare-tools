//! The safe-format engine: backup, snapshot, preview/execute, diff, audit.

use super::safe_format_types::{FileDiff, SafeFormatConfig, SafeFormatResult};
use super::util::truncate;
use crate::code_protection::{ProtectionConfig, SnapshotManager, SnapshotTrigger};
use chrono::Local;
use foodshare_core::error::Result;
use foodshare_core::git::GitRepo;
use foodshare_core::process::run_command;
use owo_colors::OwoColorize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Safe format executor with enterprise features
pub struct SafeFormat {
    config: SafeFormatConfig,
    repo: GitRepo,
}

impl SafeFormat {
    /// Create a new `SafeFormat` instance
    ///
    /// # Errors
    ///
    /// Returns an error when the backup state cannot be read or the format run fails.
    pub fn new(config: SafeFormatConfig) -> Result<Self> {
        let repo = GitRepo::open_current()?;
        Ok(Self { config, repo })
    }

    /// Format files with safety features
    ///
    /// # Errors
    ///
    /// Returns an error when the backup state cannot be read or the format run fails.
    pub fn format(&self, files: &[PathBuf]) -> Result<SafeFormatResult> {
        let start = Instant::now();
        let mut result = SafeFormatResult {
            formatted_files: Vec::new(),
            unchanged_files: Vec::new(),
            failed_files: Vec::new(),
            backup_ref: None,
            snapshot_id: None,
            lines_changed: 0,
            duration: Duration::ZERO,
            was_preview: self.config.preview,
            diffs: HashMap::new(),
        };

        // Filter to only Swift files
        let swift_files: Vec<_> = files
            .iter()
            .filter(|f| f.extension().is_some_and(|e| e == "swift"))
            .cloned()
            .collect();

        if swift_files.is_empty() {
            println!("  {} No Swift files to format", "ℹ".blue());
            result.duration = start.elapsed();
            return Ok(result);
        }

        // Step 0: Create snapshot if enabled (Code Protection System)
        if self.config.create_snapshot
            && !self.config.preview
            && let Ok(manager) = SnapshotManager::new(ProtectionConfig::default())
        {
            match manager.create_snapshot(
                &swift_files,
                SnapshotTrigger::PreFormat,
                "Pre-format snapshot (auto)",
            ) {
                Ok(snapshot) => {
                    result.snapshot_id = Some(snapshot.id.clone());
                    println!(
                        "  {} Snapshot created: {} ({} files)",
                        "📸".green(),
                        snapshot.id.dimmed(),
                        snapshot.files.len()
                    );
                }
                Err(e) => {
                    println!(
                        "  {} Snapshot failed (continuing): {}",
                        "⚠".yellow(),
                        e.to_string().dimmed()
                    );
                }
            }
        }

        // Step 1: Create stash backup if enabled
        if self.config.backup && !self.config.preview {
            result.backup_ref = self.create_backup()?;
            if let Some(ref backup) = result.backup_ref {
                println!("  {} Stash backup: {}", "✓".green(), backup.dimmed());
            }
        }

        // Step 2: Capture original content for diff
        let mut original_contents: HashMap<PathBuf, String> = HashMap::new();
        for file in &swift_files {
            if file.exists()
                && let Ok(content) = fs::read_to_string(file)
            {
                original_contents.insert(file.clone(), content);
            }
        }

        // Step 3: Preview or format
        if self.config.preview {
            println!(
                "\n  {} Preview mode - no files will be modified\n",
                "👁".yellow()
            );
            self.preview_format(&swift_files, &original_contents, &mut result)?;
        } else {
            self.execute_format(&swift_files, &original_contents, &mut result)?;
        }

        result.duration = start.elapsed();

        // Step 4: Audit log
        if self.config.audit {
            self.write_audit_log(&result)?;
        }

        Ok(result)
    }

    /// Create a stash backup before formatting
    fn create_backup(&self) -> Result<Option<String>> {
        let timestamp = Local::now().format("%Y%m%d-%H%M%S");
        let stash_msg = format!("foodshare-hooks-backup-{timestamp}");

        // Check if there are changes to stash
        if !self.repo.has_uncommitted_changes()? {
            return Ok(None);
        }

        // Create stash with --keep-index to preserve staged changes
        let result = run_command("git", &["stash", "push", "-m", &stash_msg, "--keep-index"])?;

        if result.success && !result.stdout.contains("No local changes") {
            Ok(Some(stash_msg))
        } else {
            Ok(None)
        }
    }

    /// Preview what formatting would change
    fn preview_format(
        &self,
        files: &[PathBuf],
        original_contents: &HashMap<PathBuf, String>,
        result: &mut SafeFormatResult,
    ) -> Result<()> {
        for file in files {
            let Some(original) = original_contents.get(file) else {
                continue;
            };

            // Run swiftformat with --lint to check for changes
            let cmd_result = run_command(
                "swiftformat",
                &[&file.to_string_lossy(), "--lint", "--lenient"],
            )?;

            if cmd_result.success {
                result.unchanged_files.push(file.clone());
                println!("  {} {} (no changes)", "○".dimmed(), file.display());
            } else {
                // Would have changes - get what they would be
                let formatted = Self::get_formatted_content(file)?;
                let diff = Self::compute_diff(original, &formatted);

                result.formatted_files.push(file.clone());
                result.lines_changed += diff.insertions + diff.deletions;

                println!(
                    "  {} {} ({} insertions, {} deletions)",
                    "●".yellow(),
                    file.display(),
                    format!("+{}", diff.insertions).green(),
                    format!("-{}", diff.deletions).red()
                );

                if self.config.show_diff && !diff.hunks.is_empty() {
                    for hunk in &diff.hunks {
                        println!("    {}", hunk.dimmed());
                    }
                }

                result.diffs.insert(file.clone(), diff);
            }
        }

        Ok(())
    }

    /// Execute formatting
    fn execute_format(
        &self,
        files: &[PathBuf],
        original_contents: &HashMap<PathBuf, String>,
        result: &mut SafeFormatResult,
    ) -> Result<()> {
        for file in files {
            let original = match original_contents.get(file) {
                Some(c) => c.clone(),
                None => continue,
            };

            // Run swiftformat
            let cmd_result = run_command("swiftformat", &[&file.to_string_lossy()])?;

            if !cmd_result.success {
                result
                    .failed_files
                    .push((file.clone(), cmd_result.stderr.clone()));
                println!(
                    "  {} {} - {}",
                    "✗".red(),
                    file.display(),
                    cmd_result.stderr.lines().next().unwrap_or("Unknown error")
                );
                continue;
            }

            // Read the formatted content
            let formatted = fs::read_to_string(file).unwrap_or_default();

            if formatted == original {
                result.unchanged_files.push(file.clone());
                println!("  {} {} (no changes)", "○".dimmed(), file.display());
            } else {
                let diff = Self::compute_diff(&original, &formatted);
                result.formatted_files.push(file.clone());
                result.lines_changed += diff.insertions + diff.deletions;

                println!(
                    "  {} {} ({} insertions, {} deletions)",
                    "✓".green(),
                    file.display(),
                    format!("+{}", diff.insertions).green(),
                    format!("-{}", diff.deletions).red()
                );

                if self.config.show_diff && !diff.hunks.is_empty() {
                    for hunk in diff.hunks.iter().take(3) {
                        println!("    {}", hunk.dimmed());
                    }
                    if diff.hunks.len() > 3 {
                        println!(
                            "    {} more changes...",
                            format!("... {} ", diff.hunks.len() - 3).dimmed()
                        );
                    }
                }

                result.diffs.insert(file.clone(), diff);
            }
        }

        Ok(())
    }

    /// Get formatted content without modifying file
    fn get_formatted_content(file: &Path) -> Result<String> {
        // Read original
        let original = fs::read_to_string(file)?;

        // Create temp file
        let temp_dir = std::env::temp_dir();
        let temp_file = temp_dir.join(format!("swiftformat-preview-{}.swift", std::process::id()));
        fs::write(&temp_file, &original)?;

        // Format temp file
        let _ = run_command("swiftformat", &[&temp_file.to_string_lossy()]);

        // Read formatted
        let formatted = fs::read_to_string(&temp_file).unwrap_or(original);

        // Cleanup
        let _ = fs::remove_file(&temp_file);

        Ok(formatted)
    }

    /// Compute diff between two strings
    fn compute_diff(original: &str, formatted: &str) -> FileDiff {
        let original_lines: Vec<_> = original.lines().collect();
        let formatted_lines: Vec<_> = formatted.lines().collect();

        let mut insertions = 0;
        let mut deletions = 0;
        let mut hunks = Vec::new();

        // Simple line-by-line diff
        let max_lines = original_lines.len().max(formatted_lines.len());
        for i in 0..max_lines {
            let orig = original_lines.get(i).copied();
            let fmt = formatted_lines.get(i).copied();

            match (orig, fmt) {
                (Some(o), Some(f)) if o != f => {
                    deletions += 1;
                    insertions += 1;
                    if hunks.len() < 10 {
                        hunks.push(format!("-{}: {}", i + 1, truncate(o, 60)));
                        hunks.push(format!("+{}: {}", i + 1, truncate(f, 60)));
                    }
                }
                (Some(_), None) => {
                    deletions += 1;
                }
                (None, Some(_)) => {
                    insertions += 1;
                }
                _ => {}
            }
        }

        FileDiff {
            insertions,
            deletions,
            hunks,
        }
    }

    /// Write audit log
    fn write_audit_log(&self, result: &SafeFormatResult) -> Result<()> {
        let audit_dir = self.repo.workdir().join(".foodshare-hooks");
        fs::create_dir_all(&audit_dir)?;

        let audit_file = audit_dir.join("format-audit.log");
        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");

        let entry = format!(
            "[{}] FORMAT: {} files formatted, {} unchanged, {} failed, {} lines changed (backup: {})\n",
            timestamp,
            result.formatted_files.len(),
            result.unchanged_files.len(),
            result.failed_files.len(),
            result.lines_changed,
            result.backup_ref.as_deref().unwrap_or("none")
        );

        // Append to audit log
        let mut log = fs::read_to_string(&audit_file).unwrap_or_default();
        log.push_str(&entry);

        // Keep only last 1000 lines
        let lines: Vec<_> = log.lines().collect();
        let trimmed = if lines.len() > 1000 {
            lines[lines.len() - 1000..].join("\n")
        } else {
            log
        };

        fs::write(&audit_file, trimmed)?;

        Ok(())
    }

    /// Restore from backup
    ///
    /// # Errors
    ///
    /// Returns an error when the backup state cannot be read or the format run fails.
    pub fn restore_backup(backup_ref: &str) -> Result<bool> {
        // Find the stash by message
        let result = run_command("git", &["stash", "list"])?;

        for (idx, line) in result.stdout.lines().enumerate() {
            if line.contains(backup_ref) {
                let stash_ref = format!("stash@{{{idx}}}");
                let pop_result = run_command("git", &["stash", "pop", &stash_ref])?;
                return Ok(pop_result.success);
            }
        }

        Ok(false)
    }
}
