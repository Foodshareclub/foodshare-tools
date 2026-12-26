//! The full workspace verification: the stages, the runner and the
//! history recording.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use tokio::sync::mpsc;

use foodshare_core::workspace::Workspace;

use super::types::{Stage, StageOutcome, VerifyReport};

/// The full workspace verification.
#[derive(Debug, Clone)]
pub struct Verifier {
    stages: Vec<Stage>,
    /// Set to stop the verification at the next step boundary.
    cancelled: Arc<AtomicBool>,
    /// Where the finished verification is recorded.
    history: Arc<crate::history::History>,
}

impl Verifier {
    /// Build the verification for a workspace.
    #[must_use]
    pub fn new(workspace: &Workspace) -> Self {
        Self::build(workspace, &crate::plan::PlanConfig::default())
    }

    /// Build the verification, with a configuration file's changes
    /// applied.
    ///
    /// The toolchain policy check and the disk healing are the stages
    /// that come first, and they can be left out. The stages after them
    /// are the ones the file replaces.
    #[must_use]
    pub fn with_config(workspace: &Workspace, config: &crate::plan::PlanConfig) -> Self {
        Self::build(workspace, config)
    }

    fn build(workspace: &Workspace, config: &crate::plan::PlanConfig) -> Self {
        let tools = workspace.tools();
        let web = workspace.web();
        let backend = workspace.backend();
        let app = workspace.app();

        // The mobile smoke run is a Rust binary in this workspace.
        let sim = crate::bin::find(&tools, "fs-sim");
        let (program, args) = sim.into_parts();
        let sim_args: Vec<String> = args.into_iter().chain(["--smoke".to_string()]).collect();

        let mut stages = vec![
            Stage::NodeGuard {
                repos: vec![tools.clone(), app.clone(), web.clone(), backend.clone()],
            },
            Stage::DiskHeal,
            Stage::Command {
                label: "Rust workspace tests".to_string(),
                program: "cargo".to_string(),
                args: vec!["test".to_string(), "--workspace".to_string()],
                cwd: tools,
            },
            Stage::Command {
                label: "Web build (Turbopack)".to_string(),
                program: "bun".to_string(),
                args: vec!["run".to_string(), "build".to_string()],
                cwd: web,
            },
            Stage::Command {
                label: "Mobile smoke tests".to_string(),
                program,
                args: sim_args,
                cwd: app,
            },
            Stage::Command {
                label: "Backend edge function tests".to_string(),
                program: "deno".to_string(),
                args: vec![
                    "test".to_string(),
                    "--allow-all".to_string(),
                    "--config".to_string(),
                    "supabase/functions/deno.json".to_string(),
                    "supabase/functions/__tests__/".to_string(),
                ],
                cwd: backend,
            },
        ];

        // The built-in stages the file leaves out.
        for name in &config.verify_skip {
            match name.as_str() {
                "node-guard" => {
                    stages.retain(|stage| !matches!(stage, Stage::NodeGuard { .. }));
                }
                "disk" => {
                    stages.retain(|stage| !matches!(stage, Stage::DiskHeal));
                }
                _ => tracing::warn!(stage = name, "unknown verification stage to skip"),
            }
        }

        // The stages the file replaces.
        if !config.verify.is_empty() {
            let first_command = stages
                .iter()
                .position(|stage| matches!(stage, Stage::Command { .. }))
                .unwrap_or(stages.len());
            stages.retain(|stage| !matches!(stage, Stage::Command { .. }));
            let configured: Vec<Stage> = config
                .verify
                .iter()
                .map(|step| Stage::Command {
                    label: step.label.clone(),
                    program: step.program.clone(),
                    args: step.args.clone(),
                    cwd: workspace.root().join(&step.cwd),
                })
                .collect();
            let at = first_command.min(stages.len());
            stages.splice(at..at, configured);
        }

        Self {
            stages,
            cancelled: Arc::new(AtomicBool::new(false)),
            history: Arc::new(crate::history::History::default()),
        }
    }

    /// Give the verifier a history to record in.
    #[must_use]
    pub fn with_history(self, history: Arc<crate::history::History>) -> Self {
        Self { history, ..self }
    }

    /// Ask the verification to stop.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Whether a cancellation has been requested.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Leave out the toolchain policy check.
    #[must_use]
    pub fn without_node_guard(mut self) -> Self {
        self.stages
            .retain(|stage| !matches!(stage, Stage::NodeGuard { .. }));
        self
    }

    /// Keep only the toolchain policy check.
    #[must_use]
    pub fn only_node_guard(mut self) -> Self {
        self.stages
            .retain(|stage| matches!(stage, Stage::NodeGuard { .. }));
        self
    }

    /// Leave out the mobile smoke tests.
    ///
    /// They need a booted simulator, so they do not run everywhere.
    #[must_use]
    pub fn without_mobile(mut self) -> Self {
        self.stages.retain(
            |stage| !matches!(stage, Stage::Command { label, .. } if label == "Mobile smoke tests"),
        );
        self
    }

    /// The stages that will run.
    #[must_use]
    pub fn stages(&self) -> &[Stage] {
        &self.stages
    }

    /// Run the verification, stopping at the first failure.
    pub async fn run(&self, root: &std::path::Path) -> VerifyReport {
        let started = Instant::now();
        let started_at = crate::history::now();
        let mut outcomes = Vec::with_capacity(self.stages.len());

        for stage in &self.stages {
            let stage_started = Instant::now();
            let result = self.run_stage(stage, root).await;
            let (success, error) = match result {
                Ok(()) => (true, None),
                Err(e) => (false, Some(e)),
            };
            outcomes.push(StageOutcome {
                label: stage.label(),
                success,
                duration_ms: u64::try_from(stage_started.elapsed().as_millis()).unwrap_or(u64::MAX),
                error,
            });
            if !success {
                break;
            }
        }

        let success = outcomes.iter().all(|o| o.success);
        let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

        // The verification lands in the same history as a plan's run.
        let record = crate::history::RunRecord {
            started_at,
            finished_at: crate::history::now(),
            duration_ms,
            success,
            parts: outcomes
                .iter()
                .map(|o| crate::history::RunPart {
                    name: o.label.clone(),
                    success: o.success,
                    duration_ms: o.duration_ms,
                })
                .collect(),
        };
        if let Err(e) = self.history.record(record) {
            tracing::warn!(error = %e, "could not record the verification in the history");
        }

        VerifyReport {
            success,
            duration_ms,
            stages: outcomes,
        }
    }

    /// Run one stage.
    async fn run_stage(&self, stage: &Stage, root: &std::path::Path) -> Result<(), String> {
        match stage {
            Stage::NodeGuard { repos } => run_node_guard(repos, &self.cancelled).await,
            Stage::DiskHeal => {
                let report = crate::disk::heal(root, crate::disk::MIN_FREE_GB, false)
                    .map_err(|e| e.to_string())?;
                for action in &report.actions {
                    println!("  ✓ {action}");
                }
                Ok(())
            }
            Stage::Command {
                label,
                program,
                args,
                cwd,
            } => run_command(label, program, args, cwd, &self.cancelled).await,
        }
    }
}

/// Run the Node.js guard in every repository.
async fn run_node_guard(repos: &[PathBuf], cancelled: &AtomicBool) -> Result<(), String> {
    for repo in repos {
        let script = repo.join("scripts").join("check-no-node.ts");
        if !script.is_file() {
            return Err(format!(
                "{}: scripts/check-no-node.ts is missing",
                repo.display()
            ));
        }
        run_command(
            "Node.js guard",
            "bun",
            &["scripts/check-no-node.ts".to_string()],
            repo,
            cancelled,
        )
        .await?;
    }
    Ok(())
}

/// Run a command, with its output on the terminal.
///
/// The verification's stages go through the same runner as the plan's
/// steps, so they get the same timeout, the same cancellation and the
/// same errors.
async fn run_command(
    label: &str,
    program: &str,
    args: &[String],
    cwd: &std::path::Path,
    cancelled: &AtomicBool,
) -> Result<(), String> {
    let (tx, mut rx) = mpsc::unbounded_channel::<crate::runner::LogLine>();
    let sink = tokio::spawn(async move {
        while rx.recv().await.is_some() {
            // The output goes to the terminal, which the runner writes
            // to; the channel keeps the two in step.
        }
    });

    let outcome = crate::runner::run_command(
        label,
        program,
        args,
        cwd,
        &[],
        &tx,
        cancelled,
        crate::runner::step_timeout(),
    )
    .await;
    drop(tx);
    let _ = sink.await;

    match outcome {
        Ok(outcome) if outcome.success => Ok(()),
        Ok(outcome) => Err(format!(
            "{label} failed with exit code {}",
            outcome.exit_code
        )),
        Err(e) => Err(format!("{label}: {e}")),
    }
}

#[cfg(test)]
mod tests;
