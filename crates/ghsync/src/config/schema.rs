//! The semantic schema: the kanban status table, the link-comment grammar,
//! the label set, the link-kind mapping, and the config data types. Pure —
//! no I/O, no filesystem, no process spawning.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A kanban status as ghsync sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Card is queued but not started.
    Todo,
    /// A card in the triage column (unspecified; a specifier fleshes it
    /// out). Projects as Backlog; it is not work in flight.
    Triage,
    /// Card is ready for an agent to claim.
    Ready,
    /// Card is being worked on.
    Running,
    /// Card is blocked on a dependency or decision.
    Blocked,
    /// Card is awaiting review.
    Review,
    /// Card is complete.
    Done,
    /// A card parked in Scheduled (waiting on a time, not a human).
    /// Projects as Backlog; it is not work in flight.
    Scheduled,
    /// Terminal history. Projects as Done and its issue is closed.
    Archived,
}

impl Status {
    /// Parse a status string from `hermes kanban list --json`.
    #[must_use]
    pub fn from_kanban(raw: &str) -> Option<Self> {
        Some(match raw {
            "todo" => Self::Todo,
            "triage" => Self::Triage,
            "ready" => Self::Ready,
            "running" => Self::Running,
            "blocked" => Self::Blocked,
            "review" => Self::Review,
            "done" => Self::Done,
            "scheduled" => Self::Scheduled,
            "archived" => Self::Archived,
            _ => return None,
        })
    }

    /// The kebab-case status string, as used in the config file.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Triage => "triage",
            Self::Ready => "ready",
            Self::Running => "running",
            Self::Blocked => "blocked",
            Self::Review => "review",
            Self::Done => "done",
            Self::Scheduled => "scheduled",
            Self::Archived => "archived",
        }
    }

    /// The Project v2 `Status` option for this status.
    #[must_use]
    pub const fn project_status(self) -> &'static str {
        match self {
            Self::Todo | Self::Triage | Self::Ready | Self::Scheduled => "Backlog",
            Self::Running | Self::Review => "In progress",
            Self::Blocked => "Blocked",
            Self::Done | Self::Archived => "Done",
        }
    }

    /// Whether the linked issue must be open or closed for this status.
    #[must_use]
    pub const fn issue_state(self) -> IssueState {
        match self {
            Self::Done | Self::Archived => IssueState::Closed,
            _ => IssueState::Open,
        }
    }
}

/// Whether the linked issue must be open or closed for a status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueState {
    /// Item is open.
    Open,
    /// Item is closed.
    Closed,
}

/// Parse a kanban status string.
#[must_use]
pub fn status_from_kanban(raw: &str) -> Option<Status> {
    Status::from_kanban(raw)
}

/// Whether the linked issue must be open or closed for a status.
#[must_use]
pub const fn issue_state_from_kanban(status: Status) -> IssueState {
    status.issue_state()
}

/// The `Phase` for a card: `in-progress` only for a claimed ready card
/// (ready + an assignee), `backlog` for everything else.
#[must_use]
pub fn phase_from_card(status: Status, assignee: Option<&str>) -> &'static str {
    if status == Status::Ready && assignee.is_some() {
        "in-progress"
    } else {
        "backlog"
    }
}

/// The label every linked issue carries.
pub const GHSYNC_LABEL: &str = "ghsync";

/// The repo-scoped label: `ghsync-<repo>`.
#[must_use]
pub fn repo_label(repo: &str) -> String {
    format!("ghsync-{repo}")
}

/// The full label set ghsync manages on a linked issue.
///
/// `intake` is deliberately not here: only the intake form's
/// `apply_labels` carries it, and the intake step removes it.
#[must_use]
pub fn labels_for(repo: &str) -> Vec<String> {
    vec![GHSYNC_LABEL.to_string(), repo_label(repo)]
}

/// Prefix of the issue-side link comment.
pub const CARD_LINK_PREFIX: &str = "ghsync ";

/// Prefix of the discussion-side link comment. Distinct from
/// `CARD_LINK_PREFIX` on purpose: `ghsyncd …` starts with `ghsync` but
/// not with `ghsync `, so the two never misparse each other.
pub const DISCUSSION_LINK_PREFIX: &str = "ghsyncd ";

/// Prefix of the card-side link footer.
pub const CARD_FOOTER_PREFIX: &str = "kanban:";

/// A GitHub issue reference: `owner/repo#number`.
pub use crate::kanban::LinkedIssue;

/// Alias kept for the mapping helpers in this module.
pub type IssueRef = LinkedIssue;

/// The issue-side link comment: `ghsync <owner>/<repo>#<n>`.
#[must_use]
pub fn issue_link_comment(owner: &str, repo: &str, number: u32) -> String {
    format!("ghsync {owner}/{repo}#{number}")
}

/// The card-side link comment for a source discussion:
/// `ghsyncd <owner>/<repo>#<n>`.
#[must_use]
pub fn discussion_link_comment(owner: &str, repo: &str, number: u32) -> String {
    format!("ghsyncd {owner}/{repo}#{number}")
}

/// The card-side link footer: `kanban:<board>:<task-id>`.
#[must_use]
pub fn card_link_comment(board: &str, task_id: &str) -> String {
    format!("kanban:{board}:{task_id}")
}

/// The kind of GitHub object a card link points at. The comment grammar
/// encodes it: `ghsync owner/repo#n` is an issue, `ghsyncd owner/repo#n`
/// is a discussion. Discussions and issues have independent number
/// spaces, so the kind is part of the link's identity: a `ghsyncd`
/// reference must never be read through the issues API (live 404).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LinkKind {
    /// Issue link target.
    Issue,
    /// Discussion link target.
    Discussion,
}

/// Parse a card-side link comment, carrying the kind of the prefix.
/// The whole line must be the link; a line that merely mentions one does
/// not count.
#[must_use]
pub fn parse_link_ref(line: &str) -> Option<(IssueRef, LinkKind)> {
    let t = line.trim();
    let (rest, kind) = if let Some(r) = t.strip_prefix(CARD_LINK_PREFIX) {
        (r, LinkKind::Issue)
    } else {
        let r = t.strip_prefix(DISCUSSION_LINK_PREFIX)?;
        (r, LinkKind::Discussion)
    };
    let (path, number) = rest.split_once('#')?;
    let (owner, repo) = path.split_once('/')?;
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    let number = number.parse().ok()?;
    Some((
        IssueRef {
            owner: owner.to_string(),
            repo: repo.to_string(),
            number,
            kind,
        },
        kind,
    ))
}

/// Parse a card-side link comment (the prefix kind is dropped).
#[must_use]
pub fn parse_issue_link(line: &str) -> Option<IssueRef> {
    parse_link_ref(line).map(|(r, _)| r)
}

/// Parse a card footer: `(board, task_id)`.
#[must_use]
pub fn parse_card_link(line: &str) -> Option<(String, String)> {
    let rest = line.trim().strip_prefix(CARD_FOOTER_PREFIX)?;
    let (board, task_id) = rest.split_once(':')?;
    if board.is_empty() || task_id.is_empty() {
        return None;
    }
    Some((board.to_string(), task_id.to_string()))
}

/// The discussion category that receives ghsync feed posts when the repo
/// does not configure one.
pub const DEFAULT_FEED_CATEGORY: &str = "General";

/// A repository ghsync manages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoConfig {
    /// Data structure.
    pub name: String,
    /// Data structure.
    pub default_milestone: String,
    /// The discussion category that receives ghsync feed posts. One of
    /// the repo's pre-existing categories (setup verifies); defaults to
    /// `DEFAULT_FEED_CATEGORY`.
    pub feed_category: String,
    /// Whether GitHub Discussions are enabled on this repo, as recorded
    /// by `ghsync setup`. Gates the feed side.
    pub discussions_enabled: bool,
    /// Whether discussion labels are supported on this repo (probed by
    /// `ghsync setup`). Gates the discussion intake side.
    pub discussion_labels_enabled: bool,
}

/// The org Project v2 board.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProjConfig {
    /// Data structure.
    pub number: u32,
    /// The GraphQL node id of the Project v2 board (e.g. `PV1_…`),
    /// discovered by `ghsync setup` and written back into the config.
    /// Empty until setup has run; pushes report `setup-required` drift.
    pub project_id: String,
    /// Data structure.
    pub status_field: String,
    /// Data structure.
    pub assignee_field: String,
    /// Data structure.
    pub phase_field: String,
    /// Project option label -> kanban status it maps to.
    pub status_options: BTreeMap<String, Status>,
    /// Project option label -> phase slug.
    pub phase_options: BTreeMap<String, String>,
    /// Project option label -> assignee profile name.
    pub assignee_options: BTreeMap<String, String>,
    /// Project option label -> single-select option id, for the Status
    /// field. Discovered by `ghsync setup` and written back into the
    /// config; empty until setup has run.
    pub status_option_ids: BTreeMap<String, String>,
    /// Project option label -> single-select option id, for the Phase
    /// field. Discovered by `ghsync setup`.
    pub phase_option_ids: BTreeMap<String, String>,
}

/// The ghsync configuration.
#[derive(Debug, Clone)]
pub struct Config {
    /// Data structure.
    pub board: String,
    /// Data structure.
    pub org: String,
    /// GitHub REST/GraphQL base URL.
    pub api: String,
    /// Data structure.
    pub repos: Vec<RepoConfig>,
    /// Data structure.
    pub default_assignee: String,
    /// Data structure.
    pub project: Option<ProjConfig>,
    /// Agent profiles that an intake form may name; an unknown profile
    /// is a skip row + note comment (the run continues).
    pub profiles: Vec<String>,
    /// GitHub logins (case-insensitive) that may dispatch work via the
    /// public intake form. Empty (the default) denies everyone: the
    /// public form must never be an unauthenticated task-dispatch
    /// channel.
    pub allowed_intake_authors: Vec<String>,
    /// Data structure.
    pub token: Option<String>,
    /// Program and arguments (no shell) that print a token on stdout.
    /// When set it takes precedence over `token` and runs on every
    /// invocation, so a short-lived GitHub App installation token is
    /// always fresh.
    pub token_command: Vec<String>,
    /// Data structure.
    pub state_path: PathBuf,
}

impl Config {
    /// The repo entry for `name`, if configured.
    #[must_use]
    pub fn repo(&self, name: &str) -> Option<&RepoConfig> {
        self.repos.iter().find(|r| r.name == name)
    }

    /// Whether a GitHub login may dispatch work via the public intake
    /// form (case-insensitive). An empty allow-list — the default —
    /// denies everyone.
    #[must_use]
    pub fn intake_allowed(&self, author: &str) -> bool {
        self.allowed_intake_authors
            .iter()
            .any(|a| a.eq_ignore_ascii_case(author))
    }
}
