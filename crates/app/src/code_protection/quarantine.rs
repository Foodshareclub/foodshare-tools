//! Quarantine: snapshot creation, indexing, listing and restoration.
//!
//! Snapshots quarantine file contents ahead of any operation so a
//! restore can recover them later.

use super::rule::ProtectionConfig;
use super::util::{compute_hash, generate_snapshot_id, get_head_commit};
use chrono::{DateTime, Utc};
use foodshare_core::error::Result;
use foodshare_core::git::GitRepo;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// A snapshot of file contents at a point in time
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    /// Unique snapshot ID
    pub id: String,
    /// When the snapshot was created
    pub timestamp: DateTime<Utc>,
    /// What triggered this snapshot
    pub trigger: SnapshotTrigger,
    /// Description of the operation
    pub description: String,
    /// Files included in this snapshot
    pub files: Vec<FileSnapshot>,
    /// Git branch at time of snapshot
    pub branch: String,
    /// Git HEAD commit at time of snapshot
    pub commit: String,
}

/// What triggered a snapshot
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum SnapshotTrigger {
    /// Snapshot before source formatting
    PreFormat,
    /// Snapshot before a git commit
    PreCommit,
    /// Snapshot before a git push
    PrePush,
    /// Snapshot before a git rebase
    PreRebase,
    /// Snapshot triggered manually by the user
    Manual,
}

impl std::fmt::Display for SnapshotTrigger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PreFormat => write!(f, "pre-format"),
            Self::PreCommit => write!(f, "pre-commit"),
            Self::PrePush => write!(f, "pre-push"),
            Self::PreRebase => write!(f, "pre-rebase"),
            Self::Manual => write!(f, "manual"),
        }
    }
}

/// Snapshot of a single file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSnapshot {
    /// Relative path to file
    pub path: PathBuf,
    /// SHA256 hash of content
    pub hash: String,
    /// File size in bytes
    pub size: u64,
    /// Content (stored separately in content store)
    #[serde(skip)]
    pub content: Option<String>,
}

/// Manages snapshots for code protection
pub struct SnapshotManager {
    config: ProtectionConfig,
    repo: GitRepo,
    snapshots_dir: PathBuf,
    content_dir: PathBuf,
    index_file: PathBuf,
}

impl SnapshotManager {
    /// Create a new snapshot manager
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn new(config: ProtectionConfig) -> Result<Self> {
        let repo = GitRepo::open_current()?;
        let data_dir = repo.workdir().join(&config.data_dir);
        let snapshots_dir = data_dir.join("snapshots");
        let content_dir = data_dir.join("content");
        let index_file = data_dir.join("snapshot-index.json");

        // Ensure directories exist
        fs::create_dir_all(&snapshots_dir)?;
        fs::create_dir_all(&content_dir)?;

        // Add to .gitignore if not already
        Self::ensure_gitignore(&repo, &config.data_dir)?;

        Ok(Self {
            config,
            repo,
            snapshots_dir,
            content_dir,
            index_file,
        })
    }

    /// Ensure the data directory is in .gitignore
    fn ensure_gitignore(repo: &GitRepo, data_dir: &Path) -> Result<()> {
        let gitignore = repo.workdir().join(".gitignore");
        let entry = format!("{}/", data_dir.display());

        if gitignore.exists() {
            let content = fs::read_to_string(&gitignore)?;
            if !content.contains(&entry) {
                let mut file = fs::OpenOptions::new().append(true).open(&gitignore)?;
                writeln!(file, "\n# Code protection data\n{entry}")?;
            }
        }
        Ok(())
    }

    /// Create a snapshot of the given files
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn create_snapshot(
        &self,
        files: &[PathBuf],
        trigger: SnapshotTrigger,
        description: &str,
    ) -> Result<Snapshot> {
        let id = generate_snapshot_id();
        let timestamp = Utc::now();
        let branch = self
            .repo
            .current_branch()
            .unwrap_or_else(|_| "unknown".to_string());
        let commit = get_head_commit().unwrap_or_else(|_| "unknown".to_string());

        let mut file_snapshots = Vec::new();

        for file in files {
            let full_path = self.repo.workdir().join(file);
            if !full_path.exists() {
                continue;
            }

            let content = fs::read_to_string(&full_path)?;
            let hash = compute_hash(&content);
            let size = content.len() as u64;

            // Store content by hash (deduplication)
            let content_file = self.content_dir.join(&hash);
            if !content_file.exists() {
                fs::write(&content_file, &content)?;
            }

            file_snapshots.push(FileSnapshot {
                path: file.clone(),
                hash,
                size,
                content: None, // Don't store in snapshot struct
            });
        }

        let snapshot = Snapshot {
            id: id.clone(),
            timestamp,
            trigger,
            description: description.to_string(),
            files: file_snapshots,
            branch,
            commit,
        };

        // Save snapshot metadata
        let snapshot_file = self.snapshots_dir.join(format!("{id}.json"));
        let json = serde_json::to_string_pretty(&snapshot)?;
        fs::write(&snapshot_file, json)?;

        // Update index
        self.update_index(&snapshot)?;

        // Cleanup old snapshots
        self.cleanup_old_snapshots()?;

        Ok(snapshot)
    }

    /// Update the snapshot index
    fn update_index(&self, snapshot: &Snapshot) -> Result<()> {
        let mut index = self.load_index()?;
        index.push(SnapshotIndexEntry {
            id: snapshot.id.clone(),
            timestamp: snapshot.timestamp,
            trigger: snapshot.trigger.clone(),
            description: snapshot.description.clone(),
            file_count: snapshot.files.len(),
        });

        let json = serde_json::to_string_pretty(&index)?;
        fs::write(&self.index_file, json)?;
        Ok(())
    }

    /// Load the snapshot index
    fn load_index(&self) -> Result<Vec<SnapshotIndexEntry>> {
        if self.index_file.exists() {
            let content = fs::read_to_string(&self.index_file)?;
            Ok(serde_json::from_str(&content).unwrap_or_default())
        } else {
            Ok(Vec::new())
        }
    }

    /// Cleanup old snapshots beyond the retention limit
    fn cleanup_old_snapshots(&self) -> Result<()> {
        let mut index = self.load_index()?;

        if index.len() <= self.config.max_snapshots {
            return Ok(());
        }

        // Sort by timestamp (oldest first)
        index.sort_by_key(|a| a.timestamp);

        // Remove oldest snapshots
        let to_remove = index.len() - self.config.max_snapshots;
        for entry in index.iter().take(to_remove) {
            let snapshot_file = self.snapshots_dir.join(format!("{}.json", entry.id));
            let _ = fs::remove_file(snapshot_file);
        }

        // Update index
        let remaining: Vec<_> = index.into_iter().skip(to_remove).collect();
        let json = serde_json::to_string_pretty(&remaining)?;
        fs::write(&self.index_file, json)?;

        Ok(())
    }

    /// List all snapshots
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn list_snapshots(&self) -> Result<Vec<SnapshotIndexEntry>> {
        let mut index = self.load_index()?;
        index.sort_by_key(|entry| std::cmp::Reverse(entry.timestamp)); // Newest first
        Ok(index)
    }

    /// Get a specific snapshot
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn get_snapshot(&self, id: &str) -> Result<Option<Snapshot>> {
        let snapshot_file = self.snapshots_dir.join(format!("{id}.json"));
        if snapshot_file.exists() {
            let content = fs::read_to_string(&snapshot_file)?;
            Ok(Some(serde_json::from_str(&content)?))
        } else {
            Ok(None)
        }
    }

    /// Get the latest snapshot
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn get_latest_snapshot(&self) -> Result<Option<Snapshot>> {
        let index = self.list_snapshots()?;
        if let Some(entry) = index.first() {
            self.get_snapshot(&entry.id)
        } else {
            Ok(None)
        }
    }

    /// Restore files from a snapshot
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn restore_snapshot(
        &self,
        snapshot: &Snapshot,
        files: Option<&[PathBuf]>,
        dry_run: bool,
    ) -> Result<RestoreResult> {
        let mut result = RestoreResult {
            restored_files: Vec::new(),
            skipped_files: Vec::new(),
            failed_files: Vec::new(),
            dry_run,
        };

        for file_snap in &snapshot.files {
            // Skip if specific files requested and this isn't one of them
            if let Some(requested) = files
                && !requested.iter().any(|p| p == &file_snap.path)
            {
                continue;
            }

            let full_path = self.repo.workdir().join(&file_snap.path);
            let content_file = self.content_dir.join(&file_snap.hash);

            if !content_file.exists() {
                result.failed_files.push((
                    file_snap.path.clone(),
                    "Content not found in store".to_string(),
                ));
                continue;
            }

            let content = fs::read_to_string(&content_file)?;

            // Check if file has changed
            if full_path.exists() {
                let current = fs::read_to_string(&full_path)?;
                if current == content {
                    result.skipped_files.push(file_snap.path.clone());
                    continue;
                }
            }

            if dry_run {
                result.restored_files.push(file_snap.path.clone());
            } else {
                // Create backup before restore
                if full_path.exists() {
                    let backup_path = full_path.with_extension("swift.backup");
                    fs::copy(&full_path, &backup_path)?;
                }

                // Restore the file
                if let Some(parent) = full_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&full_path, &content)?;
                result.restored_files.push(file_snap.path.clone());
            }
        }

        Ok(result)
    }

    /// Get content for a file from a snapshot
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn get_file_content(&self, snapshot: &Snapshot, path: &Path) -> Result<Option<String>> {
        for file_snap in &snapshot.files {
            if file_snap.path == path {
                let content_file = self.content_dir.join(&file_snap.hash);
                if content_file.exists() {
                    return Ok(Some(fs::read_to_string(&content_file)?));
                }
            }
        }
        Ok(None)
    }
}

/// Index entry for quick snapshot lookup and listing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotIndexEntry {
    /// Unique identifier for the snapshot
    pub id: String,
    /// When the snapshot was created
    pub timestamp: DateTime<Utc>,
    /// What triggered the snapshot creation
    pub trigger: SnapshotTrigger,
    /// Optional user-provided description
    pub description: String,
    /// Number of files captured in the snapshot
    pub file_count: usize,
}

/// Result of a code restoration operation
#[derive(Debug)]
pub struct RestoreResult {
    /// Files successfully restored to their snapshot state
    pub restored_files: Vec<PathBuf>,
    /// Files that already matched the snapshot content
    pub skipped_files: Vec<PathBuf>,
    /// Files that failed to restore with error messages
    pub failed_files: Vec<(PathBuf, String)>,
    /// Whether this was a dry-run (no files modified)
    pub dry_run: bool,
}
