//! Guards: pending commit and pending push inspection.
//!
//! `CommitGuard` and `PushGuard` report exactly what would be committed
//! or pushed before it leaves the machine.

use foodshare_core::error::Result;
use foodshare_core::git::GitRepo;
use foodshare_core::process::run_command;
use std::path::{Path, PathBuf};

/// Guard that shows exactly what will be committed
pub struct CommitGuard {
    repo: GitRepo,
}

impl CommitGuard {
    /// Create a new `CommitGuard` instance for the current repository
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn new() -> Result<Self> {
        Ok(Self {
            repo: GitRepo::open_current()?,
        })
    }

    /// Show what will be committed
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn show_pending_commit(&self) -> Result<PendingCommit> {
        let staged = self.repo.staged_files()?;
        let mut files = Vec::new();

        for path in &staged {
            let diff = Self::get_staged_diff(path)?;
            files.push(StagedFile {
                path: path.clone(),
                insertions: diff.insertions,
                deletions: diff.deletions,
                is_new: diff.is_new,
            });
        }

        let total_insertions: usize = files.iter().map(|f| f.insertions).sum();
        let total_deletions: usize = files.iter().map(|f| f.deletions).sum();

        Ok(PendingCommit {
            files,
            total_insertions,
            total_deletions,
            branch: self.repo.current_branch()?,
        })
    }

    fn get_staged_diff(path: &Path) -> Result<FileDiffStats> {
        let result = run_command(
            "git",
            &["diff", "--cached", "--numstat", &path.to_string_lossy()],
        )?;

        let mut insertions = 0;
        let mut deletions = 0;

        for line in result.stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                insertions = parts[0].parse().unwrap_or(0);
                deletions = parts[1].parse().unwrap_or(0);
            }
        }

        // Check if it's a new file
        let status = run_command("git", &["status", "--porcelain", &path.to_string_lossy()])?;
        let is_new = status.stdout.starts_with("A ");

        Ok(FileDiffStats {
            insertions,
            deletions,
            is_new,
        })
    }

    /// Verify the commit after it's made
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn verify_last_commit(&self) -> Result<CommitVerification> {
        let result = run_command("git", &["log", "-1", "--stat", "--format=%H%n%s"])?;
        let lines: Vec<&str> = result.stdout.lines().collect();

        let hash = lines
            .first()
            .map(std::string::ToString::to_string)
            .unwrap_or_default();
        let message = lines
            .get(1)
            .map(std::string::ToString::to_string)
            .unwrap_or_default();

        // Get files in last commit
        let files_result = run_command(
            "git",
            &["diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"],
        )?;
        let files: Vec<PathBuf> = files_result
            .stdout
            .lines()
            .filter(|l| !l.is_empty())
            .map(PathBuf::from)
            .collect();

        Ok(CommitVerification {
            hash,
            message,
            files,
        })
    }
}

/// Summary of a commit that is about to be made
#[derive(Debug)]
pub struct PendingCommit {
    /// List of individual staged file changes
    pub files: Vec<StagedFile>,
    /// Aggregated insertion count
    pub total_insertions: usize,
    /// Aggregated deletion count
    pub total_deletions: usize,
    /// Current development branch name
    pub branch: String,
}

/// Details of a single file staged for commit
#[derive(Debug)]
pub struct StagedFile {
    /// Relative path to the file
    pub path: PathBuf,
    /// Number of new lines in this file
    pub insertions: usize,
    /// Number of removed lines in this file
    pub deletions: usize,
    /// Whether this is a newly created file
    pub is_new: bool,
}

#[derive(Debug)]
struct FileDiffStats {
    insertions: usize,
    deletions: usize,
    is_new: bool,
}

/// Outcomes of a commit verification check
#[derive(Debug)]
pub struct CommitVerification {
    /// Full SHA-1 hash of the commit
    pub hash: String,
    /// Commit message summary
    pub message: String,
    /// List of paths modified in this commit
    pub files: Vec<PathBuf>,
}

/// Guard that shows exactly what will be pushed
pub struct PushGuard {
    _repo: GitRepo,
}

impl PushGuard {
    /// Create a new `PushGuard` instance for the current repository
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn new() -> Result<Self> {
        Ok(Self {
            _repo: GitRepo::open_current()?,
        })
    }

    /// Show what will be pushed
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn show_pending_push(&self, remote: &str, branch: &str) -> Result<PendingPush> {
        // Get commits that will be pushed
        let result = run_command(
            "git",
            &["log", &format!("{remote}/{branch}..HEAD"), "--oneline"],
        )?;

        let commits: Vec<CommitSummary> = result
            .stdout
            .lines()
            .filter(|l| !l.is_empty())
            .map(|line| {
                let parts: Vec<&str> = line.splitn(2, ' ').collect();
                CommitSummary {
                    hash: parts
                        .first()
                        .map(std::string::ToString::to_string)
                        .unwrap_or_default(),
                    message: parts
                        .get(1)
                        .map(std::string::ToString::to_string)
                        .unwrap_or_default(),
                }
            })
            .collect();

        // Get total diff stats
        let diff_result = run_command(
            "git",
            &["diff", "--stat", &format!("{remote}/{branch}..HEAD")],
        )?;

        let stats = parse_diff_stats(&diff_result.stdout);

        Ok(PendingPush {
            remote: remote.to_string(),
            branch: branch.to_string(),
            commits,
            files_changed: stats.files_changed,
            insertions: stats.insertions,
            deletions: stats.deletions,
        })
    }
}

/// Aggregated information for a pending git push
#[derive(Debug)]
pub struct PendingPush {
    /// Remote name (e.g. "origin")
    pub remote: String,
    /// Remote branch name
    pub branch: String,
    /// List of commit summaries that will be pushed
    pub commits: Vec<CommitSummary>,
    /// Total number of unique files modified
    pub files_changed: usize,
    /// Total lines inserted across all commits
    pub insertions: usize,
    /// Total lines deleted across all commits
    pub deletions: usize,
}

/// High-level summary of a git commit
#[derive(Debug)]
pub struct CommitSummary {
    /// Short or full commit hash
    pub hash: String,
    /// The subject line of the commit message
    pub message: String,
}

fn parse_diff_stats(output: &str) -> DiffStats {
    let mut stats = DiffStats {
        files_changed: 0,
        insertions: 0,
        deletions: 0,
    };

    for line in output.lines() {
        if line.contains("files changed") || line.contains("file changed") {
            let parts: Vec<&str> = line.split(',').collect();
            for part in parts {
                let part = part.trim();
                if part.contains("file") {
                    if let Some(num) = part.split_whitespace().next() {
                        stats.files_changed = num.parse().unwrap_or(0);
                    }
                } else if part.contains("insertion") {
                    if let Some(num) = part.split_whitespace().next() {
                        stats.insertions = num.parse().unwrap_or(0);
                    }
                } else if part.contains("deletion")
                    && let Some(num) = part.split_whitespace().next()
                {
                    stats.deletions = num.parse().unwrap_or(0);
                }
            }
        }
    }

    stats
}

#[derive(Debug)]
struct DiffStats {
    files_changed: usize,
    insertions: usize,
    deletions: usize,
}
