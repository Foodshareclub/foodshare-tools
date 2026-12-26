//! Tracking what a run did and recording it.
//!
//! This module owns the shared state of a run: the counters, the logs,
//! the "what is running now" marker, and the record of a finished run in
//! the history. It is deliberately small — the state it writes is the
//! state the TUI renders and the status endpoint serves.

use crate::Orchestrator;
use crate::domain::DomainKind;
use crate::history::{self, RunPart, RunRecord};
use crate::state::Status;

impl Orchestrator {
    pub(crate) fn begin_run(&self) {
        let mut state = self
            .inner
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.running = true;
        state.started_at_ms = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
        );
        for domain in &mut state.domains {
            domain.reset();
        }
    }

    /// Start a single domain, leaving the others' results alone.
    pub(crate) fn begin_domain_run(&self, kind: DomainKind) {
        let mut state = self
            .inner
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.running = true;
        state.started_at_ms = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
        );
        if let Some(domain) = state.domains.iter_mut().find(|d| d.kind == kind) {
            domain.reset();
        }
    }

    pub(crate) fn end_run(&self) {
        let mut state = self
            .inner
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.running = false;
    }

    /// Say which steps are running.
    pub(crate) fn set_current_steps(&self, steps: &[crate::Step]) {
        let mut state = self
            .inner
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for step in steps {
            if let Some(domain) = state.domains.iter_mut().find(|d| d.kind == step.domain) {
                domain.current_step = Some(match domain.current_step.take() {
                    Some(current) => format!("{current}, {}", step.label),
                    None => step.label.clone(),
                });
            }
        }
    }

    /// Say that nothing is running.
    pub(crate) fn clear_current_steps(&self, steps: &[crate::Step]) {
        let mut state = self
            .inner
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for step in steps {
            if let Some(domain) = state.domains.iter_mut().find(|d| d.kind == step.domain) {
                domain.current_step = None;
            }
        }
    }

    pub(crate) fn set_status(&self, kind: DomainKind, status: Status) {
        let mut state = self
            .inner
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(domain) = state.domains.iter_mut().find(|d| d.kind == kind) {
            domain.status = status;
        }
    }

    pub(crate) fn record_domain_result(
        &self,
        kind: DomainKind,
        success: bool,
        duration_ms: u64,
        last_error: Option<String>,
    ) {
        let mut state = self
            .inner
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(domain) = state.domains.iter_mut().find(|d| d.kind == kind) {
            domain.status = if success { Status::Pass } else { Status::Fail };
            domain.duration_ms = Some(duration_ms);
            if success {
                domain.pass += 1;
            } else {
                domain.fail += 1;
                domain.last_error = last_error.or_else(|| Some(format!("{} failed", kind.label())));
            }
        }
    }

    /// Add a run to the history.
    pub(crate) fn record_run(
        &self,
        domains: &[crate::DomainOutcome],
        success: bool,
        duration_ms: u64,
        started_at: String,
    ) {
        let record = RunRecord {
            started_at,
            finished_at: history::now(),
            duration_ms,
            success,
            parts: domains
                .iter()
                .map(|d| RunPart {
                    name: d.kind.name().to_string(),
                    success: d.success,
                    duration_ms: d.duration_ms,
                })
                .collect(),
        };
        if let Err(e) = self.history.record(record) {
            tracing::warn!(error = %e, "could not record the run in the history");
        }
    }
}
