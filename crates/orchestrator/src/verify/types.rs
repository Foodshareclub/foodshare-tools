//! The stages and reports the verification produces.

use std::path::PathBuf;

use serde::Serialize;

/// One stage of the verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// The Node.js guard, run in every repository.
    ///
    /// The policy is one — Bun is the only runtime — but the guard is
    /// per repository, because each one knows its own layout and its own
    /// carve-outs.
    NodeGuard {
        /// The repositories to check.
        repos: Vec<PathBuf>,
    },
    /// Heal the disk before the build.
    DiskHeal,
    /// Run a command in a directory.
    Command {
        /// What the stage is called.
        label: String,
        /// The program to run.
        program: String,
        /// The arguments to pass.
        args: Vec<String>,
        /// The directory to run in.
        cwd: PathBuf,
    },
}

impl Stage {
    /// The stage's label.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::NodeGuard { repos } => format!("Node.js guard ({} repositories)", repos.len()),
            Self::DiskHeal => "Disk health".to_string(),
            Self::Command { label, .. } => (*label).to_string(),
        }
    }
}

/// How one stage ended.
#[derive(Debug, Clone, Serialize)]
pub struct StageOutcome {
    /// What the stage was called.
    pub label: String,
    /// Whether it passed.
    pub success: bool,
    /// How long it took.
    pub duration_ms: u64,
    /// Why it failed.
    pub error: Option<String>,
}

/// How the verification ended.
#[derive(Debug, Clone, Serialize)]
pub struct VerifyReport {
    /// Whether every stage passed.
    pub success: bool,
    /// How long the whole verification took.
    pub duration_ms: u64,
    /// The stages that ran.
    pub stages: Vec<StageOutcome>,
}
