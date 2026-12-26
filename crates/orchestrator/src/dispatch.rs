//! Dispatching a plan: phases, groups and steps.
//!
//! This module is where a built plan actually runs. It runs the phases in
//! order, each group of a phase together, spawning one task per step and
//! pumping the step's output lines into the shared state as they arrive.
//! The plan itself is built in `plan`, and what happened is recorded in
//! `tracking`.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use tokio::sync::mpsc;

use crate::domain::{DomainKind, Step};
use crate::history;
use crate::plan::Phase;
use crate::runner::{self, LogLine, StepOutcome, Stream};
use crate::state::Status;
use foodshare_core::error::Error;

use crate::{DomainOutcome, Orchestrator, PlanOutcome, Result, RetryPolicy};

/// What a step did, or why it could not run.
#[derive(Debug)]
pub(crate) enum StepResult {
    /// The step ran.
    Done(StepOutcome),
    /// The step could not be started.
    Failed {
        /// The domain the step belonged to.
        domain: DomainKind,
        /// Why it failed.
        error: Error,
    },
}

impl Orchestrator {
    /// Run every domain in the plan, stopping at the first failure.
    ///
    /// # Errors
    ///
    /// Returns an error when the plan, step or history operation fails.
    pub async fn run_plan(&self) -> Result<PlanOutcome> {
        let started = Instant::now();
        let started_at = history::now();
        self.begin_run();
        let mut domains = Vec::new();
        let mut success = true;

        for phase in &self.plan.phases {
            if self.is_cancelled() {
                success = false;
                break;
            }
            let outcome = self.run_phase(phase, None).await?;
            let phase_ok = outcome.iter().all(|d| d.success);
            domains.extend(outcome);
            if !phase_ok {
                success = false;
                break;
            }
        }

        self.end_run();
        let outcome = PlanOutcome {
            success,
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            domains,
        };
        self.record_run(
            &outcome.domains,
            outcome.success,
            outcome.duration_ms,
            started_at,
        );
        Ok(outcome)
    }

    /// Run one domain: every step that belongs to it.
    ///
    /// A phase can mix domains — the web type check and the backend tests
    /// run together — so running one domain runs only its own steps.
    ///
    /// # Errors
    ///
    /// Returns an error when the plan, step or history operation fails.
    pub async fn run_domain(&self, kind: DomainKind) -> Result<DomainOutcome> {
        let started = Instant::now();
        let started_at = history::now();
        self.begin_domain_run(kind);
        let mut steps = Vec::new();
        let mut success = true;

        for phase in &self.plan.phases {
            if self.is_cancelled() {
                success = false;
                break;
            }
            if !phase.domains().contains(&kind) {
                continue;
            }
            let outcomes = self.run_phase(phase, Some(kind)).await?;
            for outcome in outcomes {
                success &= outcome.success;
                steps.extend(outcome.steps);
            }
            if !success {
                break;
            }
        }

        self.end_run();
        let outcome = DomainOutcome {
            kind,
            success,
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            steps,
        };
        self.record_run(
            std::slice::from_ref(&outcome),
            outcome.success,
            outcome.duration_ms,
            started_at,
        );
        Ok(outcome)
    }

    /// Run one phase: its groups in order, the steps in a group together.
    ///
    /// When `only` is set, only that domain's steps run.
    pub(crate) async fn run_phase(
        &self,
        phase: &Phase,
        only: Option<DomainKind>,
    ) -> Result<Vec<DomainOutcome>> {
        let domains = match only {
            Some(kind) => vec![kind],
            None => phase.domains(),
        };
        for domain in &domains {
            self.set_status(*domain, Status::Running);
        }

        let mut steps: Vec<StepOutcome> = Vec::new();
        let mut errors: Vec<(DomainKind, Error)> = Vec::new();
        let mut failed = false;

        for group in &phase.groups {
            let selected: Vec<Step> = group
                .iter()
                .filter(|s| only.is_none_or(|kind| s.domain == kind))
                .cloned()
                .collect();
            if selected.is_empty() {
                continue;
            }
            self.set_current_steps(&selected);
            for result in self.run_group(&selected).await {
                match result {
                    StepResult::Done(outcome) => steps.push(outcome),
                    StepResult::Failed { domain, error } => errors.push((domain, error)),
                }
            }
            self.clear_current_steps(&selected);
            if !errors.is_empty() {
                failed = true;
                break;
            }
        }

        // Each domain is judged on its own steps.
        let mut outcomes = Vec::new();
        for domain in &domains {
            let domain_steps: Vec<&StepOutcome> =
                steps.iter().filter(|s| s.domain == *domain).collect();
            let domain_errors: Vec<&Error> = errors
                .iter()
                .filter(|(d, _)| d == domain)
                .map(|(_, e)| e)
                .collect();
            let success = !failed && domain_steps.iter().all(|s| s.success);
            let duration_ms = domain_steps.iter().map(|s| s.duration_ms).sum();
            // The message names the step that failed, not just the
            // domain: "the web domain failed" is not enough to act on.
            let last_error = domain_steps
                .iter()
                .find(|s| !s.success)
                .map(|s| format!("{} failed with exit code {}", s.label, s.exit_code))
                .or_else(|| domain_errors.first().map(|e| e.message.clone()));

            self.record_domain_result(*domain, success, duration_ms, last_error);
            outcomes.push(DomainOutcome {
                kind: *domain,
                success,
                duration_ms,
                steps: domain_steps.into_iter().cloned().collect(),
            });
        }

        foodshare_telemetry::metrics().increment(&format!(
            "orchestrator_domain_runs_total_{}",
            domain_key(&domains)
        ));
        if outcomes.iter().all(|d| d.success) {
            foodshare_telemetry::metrics().increment(&format!(
                "orchestrator_domain_pass_total_{}",
                domain_key(&domains)
            ));
        } else {
            foodshare_telemetry::metrics().increment(&format!(
                "orchestrator_domain_fail_total_{}",
                domain_key(&domains)
            ));
        }

        Ok(outcomes)
    }

    /// Run the steps of one group at the same time.
    pub(crate) async fn run_group(&self, steps: &[Step]) -> Vec<StepResult> {
        let mut set = tokio::task::JoinSet::new();
        for step in steps {
            let step = step.clone();
            let policy = self.policy;
            let heal_root: PathBuf = self.workspace.root().to_path_buf();
            let inner = Arc::clone(&self.inner);
            let cancelled = Arc::clone(&self.inner.cancelled);
            set.spawn(async move {
                let (tx, mut rx) = mpsc::unbounded_channel::<LogLine>();
                let domain = step.domain;
                let pump = tokio::spawn(async move {
                    while let Some(line) = rx.recv().await {
                        let mut state = inner
                            .state
                            .write()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        if let Some(entry) = state.domains.iter_mut().find(|d| d.kind == domain) {
                            entry.push_log(line);
                        }
                    }
                });
                let result = run_with_retry(step, tx, policy, heal_root, &cancelled).await;
                let _ = pump.await;
                result
            });
        }

        let mut results = Vec::new();
        while let Some(joined) = set.join_next().await {
            match joined {
                Ok(result) => results.push(result),
                Err(e) => results.push(StepResult::Failed {
                    domain: DomainKind::Rust,
                    error: Error::process(format!("A step task failed: {e}")),
                }),
            }
        }
        results
    }
}

/// The metric name suffix for a set of domains.
fn domain_key(domains: &[DomainKind]) -> String {
    if domains.len() == 1 {
        domains[0].name().to_string()
    } else {
        domains
            .iter()
            .map(|d| d.name())
            .collect::<Vec<_>>()
            .join("_and_")
    }
}

/// Run a step, retrying it and healing the disk between attempts.
///
/// A step that could not be started is not retried: a missing program
/// will still be missing on the second attempt.
pub(crate) async fn run_with_retry(
    step: Step,
    tx: mpsc::UnboundedSender<LogLine>,
    policy: RetryPolicy,
    heal_root: PathBuf,
    cancelled: &AtomicBool,
) -> StepResult {
    let domain = step.domain;
    let mut attempt = 0u32;
    loop {
        match runner::run_step(&step, &tx, cancelled).await {
            Ok(outcome) if outcome.success => return StepResult::Done(outcome),
            Ok(outcome) => {
                if attempt >= policy.max_retries {
                    return StepResult::Done(outcome);
                }
                attempt += 1;

                let _ = tx.send(LogLine {
                    stream: Stream::Stderr,
                    text: format!(
                        "⚠ {} failed (exit {}), attempt {attempt}/{} — healing disk and retrying",
                        step.label,
                        outcome.exit_code,
                        policy.max_retries + 1
                    ),
                });
                let _ = crate::disk::heal(&heal_root, crate::disk::MIN_FREE_GB, false);
                tokio::time::sleep(runner::backoff(attempt)).await;
            }
            Err(error) => return StepResult::Failed { domain, error },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Options;
    use crate::Workspace;

    #[test]
    fn test_domain_key_names_one_domain() {
        assert_eq!(domain_key(&[DomainKind::Rust]), "rust");
        assert_eq!(
            domain_key(&[DomainKind::Web, DomainKind::Backend]),
            "web_and_backend"
        );
    }

    #[tokio::test]
    async fn test_run_domain_reports_a_failure() {
        // The working directory does not exist, so the step fails rather
        // than hanging.
        let orchestrator = Orchestrator::with_options(
            Workspace::with_root("/tmp/ws-that-does-not-exist"),
            Options {
                quick: true,
                sequential: true,
                max_retries: None,
            },
        );
        let outcome = orchestrator
            .run_domain(DomainKind::Rust)
            .await
            .expect("run finishes");
        assert!(!outcome.success);
        assert!(outcome.duration_ms < 60_000);

        let state = orchestrator.snapshot();
        let rust = state.domain(DomainKind::Rust).expect("rust state");
        assert_eq!(rust.status, Status::Fail);
        assert!(rust.last_error.is_some());
    }
}
