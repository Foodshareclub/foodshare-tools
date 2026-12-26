//! Workspace orchestration.
//!
//! The orchestrator runs the workspace's verification domains — the Rust
//! workspace, the WASM bindings, the web app, the backend and the mobile
//! app — and keeps the state of the run as it goes.
//!
//! It is a library, not a service. The CLI, the TUI and the HTTP daemon
//! are three front-ends over the same implementation, so a domain behaves
//! the same however it is started, and none of them needs the others'
//! dependencies.
//!
//! # Module layout
//!
//! - `plan` — the plan: phases, groups and steps, plus the options and
//!   the configuration file that shape it.
//! - `dispatch` — running a plan: phases in order, each group's steps
//!   together, one task per step, retries with disk healing.
//! - `tracking` — what a run did: the shared state, the per-domain
//!   counters, logs and errors, and the record written to the history.
//! - `domain` — the domains and steps, the shared currency of plan and
//!   dispatch.
//! - `runner` — running a single step and streaming its output.
//! - `state` — the snapshot shape (status, counters, logs) the TUI and
//!   the daemon render.
//! - `history` — the record of finished runs.
//! - `bin`, `status`, `verify` — the binaries, the status response and
//!   the full verification runner, each with its own tests.
//!
//! # Example
//!
//! ```rust,no_run
//! use foodshare_orchestrator::{DomainKind, Orchestrator, Workspace};
//!
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! let workspace = Workspace::discover()?;
//! let orchestrator = Orchestrator::new(workspace);
//!
//! let outcome = orchestrator.run_domain(DomainKind::Rust).await?;
//! println!("rust took {}ms", outcome.duration_ms);
//! # Ok(())
//! # }
//! ```

#![warn(missing_docs)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use foodshare_core::error::Result;

pub mod bin;
pub mod dispatch;
pub mod domain;
pub mod history;
pub mod plan;
pub mod runner;
pub mod state;
pub mod status;
pub mod tracking;
pub mod verify;

pub use disk::{DiskStats, HealReport};
pub use domain::{DomainKind, Step};
pub use foodshare_core::disk;
pub use foodshare_core::workspace::{Repo, Workspace};
pub use history::{History, RunPart, RunRecord};
pub use plan::{Options, Phase, Plan};
pub use runner::{LogLine, StepOutcome, Stream};
pub use state::{DomainState, State, Status};
pub use status::StatusResponse;
pub use verify::{Stage, StageOutcome, Verifier, VerifyReport};

/// How a failed step is retried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// How many extra attempts a failing step gets.
    pub max_retries: u32,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self { max_retries: 2 }
    }
}

/// How a domain's run ended.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainOutcome {
    /// Which domain ran.
    pub kind: DomainKind,
    /// Whether every step passed.
    pub success: bool,
    /// How long the domain took.
    pub duration_ms: u64,
    /// The steps that ran.
    pub steps: Vec<StepOutcome>,
}

/// How a whole plan's run ended.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanOutcome {
    /// Whether every domain passed.
    pub success: bool,
    /// How long the plan took.
    pub duration_ms: u64,
    /// The domains that ran.
    pub domains: Vec<DomainOutcome>,
}

#[derive(Debug)]
pub(crate) struct Inner {
    pub(crate) state: RwLock<State>,
    /// Shared with the running steps, so a cancellation reaches the
    /// process that is running rather than only the next step.
    pub(crate) cancelled: Arc<AtomicBool>,
}

/// Runs the workspace's verification domains and tracks their state.
#[derive(Debug, Clone)]
pub struct Orchestrator {
    pub(crate) workspace: Workspace,
    pub(crate) plan: Plan,
    pub(crate) policy: RetryPolicy,
    pub(crate) history: Arc<History>,
    pub(crate) inner: Arc<Inner>,
}

impl Orchestrator {
    /// Build an orchestrator with the default plan and retry policy.
    #[must_use]
    pub fn new(workspace: Workspace) -> Self {
        Self::with_options(workspace, Options::default())
    }

    /// Build an orchestrator with a specific plan and retry policy.
    #[must_use]
    pub fn with_options(workspace: Workspace, options: Options) -> Self {
        Self::with_config(workspace, options, &plan::PlanConfig::default())
    }

    /// Build an orchestrator, with a configuration file's changes applied.
    #[must_use]
    pub fn with_config(workspace: Workspace, options: Options, config: &plan::PlanConfig) -> Self {
        let plan = plan::Plan::build_with(&workspace, options, config);
        let policy = RetryPolicy {
            max_retries: options
                .max_retries
                .unwrap_or(RetryPolicy::default().max_retries),
        };
        Self {
            workspace,
            plan,
            policy,
            history: Arc::new(History::default()),
            inner: Arc::new(Inner {
                state: RwLock::new(State::idle()),
                cancelled: Arc::new(AtomicBool::new(false)),
            }),
        }
    }

    /// Give the orchestrator a retry policy.
    #[must_use]
    pub fn with_retry_policy(mut self, policy: RetryPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// The retry policy the orchestrator runs with.
    #[must_use]
    pub fn retry_policy(&self) -> RetryPolicy {
        self.policy
    }

    /// Give the orchestrator a history to keep.
    #[must_use]
    pub fn with_history(self, history: Arc<History>) -> Self {
        Self { history, ..self }
    }

    /// The history of finished runs.
    #[must_use]
    pub fn history(&self) -> Arc<History> {
        Arc::clone(&self.history)
    }

    /// Build an orchestrator from the workspace's configuration file.
    ///
    /// A file that is not there is not an error: the built-in plan is
    /// the plan.
    ///
    /// # Errors
    ///
    /// Returns an error when the plan, step or history operation fails.
    pub fn from_workspace(workspace: Workspace, options: Options) -> Result<Self> {
        let config = plan::PlanConfig::load(workspace.root())?;
        Ok(Self::with_config(workspace, options, &config))
    }

    /// The workspace being orchestrated.
    #[must_use]
    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    /// The plan that will be run.
    #[must_use]
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// A snapshot of the current state.
    #[must_use]
    pub fn snapshot(&self) -> State {
        self.inner
            .state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Ask the current run to stop at the next step boundary.
    pub fn cancel(&self) {
        self.inner.cancelled.store(true, Ordering::SeqCst);
    }

    /// Whether a cancellation has been requested.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.inner.cancelled.load(Ordering::SeqCst)
    }

    /// Clear a cancellation, so the orchestrator can run again.
    pub fn reset_cancellation(&self) {
        self.inner.cancelled.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orchestrator() -> Orchestrator {
        Orchestrator::new(Workspace::with_root("/tmp/ws"))
    }

    #[test]
    fn test_snapshot_starts_idle() {
        let orchestrator = orchestrator();
        let state = orchestrator.snapshot();
        assert!(!state.running);
        assert_eq!(state.domains.len(), DomainKind::ALL.len());
    }

    #[test]
    fn test_cancellation_is_observable() {
        let orchestrator = orchestrator();
        assert!(!orchestrator.is_cancelled());
        orchestrator.cancel();
        assert!(orchestrator.is_cancelled());
        orchestrator.reset_cancellation();
        assert!(!orchestrator.is_cancelled());
    }

    #[test]
    fn test_clone_shares_the_state() {
        let orchestrator = orchestrator();
        let clone = orchestrator.clone();
        orchestrator.cancel();
        assert!(clone.is_cancelled());
    }
}
