//! Reporting vocabulary shared by both halves of the push: the
//! `PushReport` / `ProjectReport` roll-up types, the `Gesture` /
//! `Drift` / `FieldWrite` record structs. Pure data — no I/O, no
//! GitHub calls, no clock.

/// One state gesture applied to the board or to GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gesture {
    /// Data structure.
    pub card: String,
    /// `close` | `block` | `unblock`.
    pub action: String,
    /// Data structure.
    pub detail: String,
}

/// A drift row: the GitHub side diverged, or a card could not be
/// projected. Drift is reported, never repaired silently beyond the
/// gestures above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drift {
    /// Data structure.
    pub card: String,
    /// `unknown-repo` | `unknown-status` | `issue-missing` |
    /// `footer-restored` | `issue-closed-by-human` | `gesture-refused`.
    pub kind: String,
    /// Data structure.
    pub detail: String,
}

/// The outcome of one push.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PushReport {
    /// Cards whose issues were created this run.
    pub created: Vec<String>,
    /// Cards whose linked issues were verified (and repaired if needed).
    pub verified: Vec<String>,
    /// Cards that would get an issue in a dry run.
    pub would_create: Vec<String>,
    /// State gestures applied.
    pub gestures: Vec<Gesture>,
    /// Drift rows.
    pub drift: Vec<Drift>,
    /// Skipped cards: (`task_id`, reason).
    pub skipped: Vec<(String, String)>,
}

/// One project field transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldWrite {
    /// "owner/repo#n".
    pub issue: String,
    /// "Status" | "Assignee" | "Phase".
    pub field: String,
    /// The value before this run's write; `None` on first sight when the
    /// project had no value.
    pub from: Option<String>,
    /// The value written (option id or text).
    pub to: String,
}

/// The outcome of the project-fields half of a push.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectReport {
    /// Field writes actually applied.
    pub writes: Vec<FieldWrite>,
    /// Transitions a dry run would apply.
    pub would_write: Vec<FieldWrite>,
    /// Issues added to the project this run ("owner/repo#n").
    pub items_added: Vec<String>,
    /// Drift rows: `setup-required`, `unknown-status-option`,
    /// `unknown-assignee`, `unknown-phase-option`.
    pub drift: Vec<Drift>,
    /// Cards not processed: (`task_id`, reason).
    pub skipped: Vec<(String, String)>,
}
