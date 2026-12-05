//! The outcome types: [`StepOutcome`] and [`CommandOutcome`].

use serde::{Deserialize, Serialize};

/// How a step ended.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepOutcome {
    /// The domain the step belonged to.
    pub domain: crate::domain::DomainKind,
    /// The step's label.
    pub label: String,
    /// The exit code, or `-1` when the process was killed.
    pub exit_code: i32,
    /// Whether the step succeeded.
    pub success: bool,
    /// How long it took.
    pub duration_ms: u64,
}

/// How a command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutcome {
    /// The exit code, or `-1` when the process was killed.
    pub exit_code: i32,
    /// Whether the command succeeded.
    pub success: bool,
    /// How long it took.
    pub duration_ms: u64,
}
