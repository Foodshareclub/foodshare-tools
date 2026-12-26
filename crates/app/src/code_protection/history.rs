//! Audit: persistent operation history.
//!
//! `OperationHistory` records hook operations for auditing and rollback.

use chrono::{DateTime, Utc};
use foodshare_core::error::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Persistent record of a hook operation for auditing and rollback
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationRecord {
    /// Unique operation ID
    pub id: String,
    /// When the operation occurred
    pub timestamp: DateTime<Utc>,
    /// Classification of the operation performed
    pub operation: OperationType,
    /// Paths affected by this operation
    pub affected_files: Vec<PathBuf>,
    /// Optional snapshot created as part of this operation
    pub snapshot_id: Option<String>,
    /// Whether the operation succeeded
    pub success: bool,
    /// Detailed status or error message
    pub details: String,
}

/// Supported operation types for the hook system
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OperationType {
    /// Swift source formatting
    Format,
    /// Swift structure/lint validation
    Lint,
    /// Local git commit
    Commit,
    /// Remote git push
    Push,
    /// Data restoration from snapshot
    Restore,
    /// Reverting a sequence of operations
    Rollback,
}

impl std::fmt::Display for OperationType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Format => write!(f, "format"),
            Self::Lint => write!(f, "lint"),
            Self::Commit => write!(f, "commit"),
            Self::Push => write!(f, "push"),
            Self::Restore => write!(f, "restore"),
            Self::Rollback => write!(f, "rollback"),
        }
    }
}

/// Manages operation history
pub struct OperationHistory {
    history_file: PathBuf,
}

impl OperationHistory {
    /// Initialize the operation history manager with a data directory
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn new(data_dir: &Path) -> Result<Self> {
        let history_file = data_dir.join("operation-history.json");
        fs::create_dir_all(data_dir)?;
        Ok(Self { history_file })
    }

    /// Record an operation
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn record(&self, record: OperationRecord) -> Result<()> {
        let mut history = self.load()?;
        history.push(record);

        // Keep only last 1000 operations
        let history = if history.len() > 1000 {
            let skip_count = history.len() - 1000;
            history.into_iter().skip(skip_count).collect()
        } else {
            history
        };

        let json = serde_json::to_string_pretty(&history)?;
        fs::write(&self.history_file, json)?;
        Ok(())
    }

    /// Load operation history
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn load(&self) -> Result<Vec<OperationRecord>> {
        if self.history_file.exists() {
            let content = fs::read_to_string(&self.history_file)?;
            Ok(serde_json::from_str(&content).unwrap_or_default())
        } else {
            Ok(Vec::new())
        }
    }

    /// Get recent operations
    ///
    /// # Errors
    ///
    /// Returns an error when the repository state cannot be read or the operation fails.
    pub fn recent(&self, count: usize) -> Result<Vec<OperationRecord>> {
        let history = self.load()?;
        Ok(history.into_iter().rev().take(count).collect())
    }
}
