//! The [`Plan`] struct and its builder: the built-in plan, the
//! configuration file's changes and the phase removal/replacement
//! helpers.

use serde::Serialize;

use crate::domain::{DomainKind, Step};
use crate::plan::config::{Options, PlanConfig, StepConfig};
use crate::plan::phase::Phase;
use foodshare_core::workspace::Workspace;

/// A whole verification plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// The phases, in order.
    pub phases: Vec<Phase>,
}

impl Plan {
    /// Build the plan for a workspace.
    #[must_use]
    pub fn build(workspace: &Workspace, options: Options) -> Self {
        Self::build_with(workspace, options, &PlanConfig::default())
    }

    /// Build the plan for a workspace, with a configuration file's changes
    /// applied.
    ///
    /// A domain the file skips leaves the plan. A domain the file gives
    /// steps to has those steps instead of its built-in ones. Every other
    /// domain keeps the built-in shape.
    #[must_use]
    pub fn build_with(workspace: &Workspace, options: Options, config: &PlanConfig) -> Self {
        let mut plan = Self::built_in(workspace, options);

        let skipped = config.skipped();
        if !skipped.is_empty() {
            plan.remove_domains(&skipped);
        }

        for kind in DomainKind::ALL {
            let Some(steps) = config.steps_for(kind) else {
                continue;
            };
            plan.replace_domain(workspace, kind, steps);
        }

        plan
    }

    #[allow(clippy::too_many_lines)]
    /// The built-in plan.
    #[must_use]
    fn built_in(workspace: &Workspace, options: Options) -> Self {
        let tools = workspace.tools();
        let web = workspace.web();
        let backend = workspace.backend();
        let app = workspace.app();

        let mut phases = Vec::new();

        phases.push(Phase {
            label: "Rust".to_string(),
            groups: vec![vec![Step::new(
                DomainKind::Rust,
                "Rust (cargo test --workspace)",
                "cargo",
                &["test", "--workspace"],
                tools.display().to_string(),
            )]],
        });

        if !options.quick {
            // The WASM build is a Rust binary in this workspace.
            let wasm = crate::bin::find_with(
                &tools,
                "fs-wasm",
                &[
                    "--tools-dir",
                    &tools.display().to_string(),
                    "--web-dir",
                    &web.display().to_string(),
                ],
            );
            let (program, args) = wasm.into_parts();
            phases.push(Phase {
                label: "WASM".to_string(),
                groups: vec![vec![Step::new(
                    DomainKind::Wasm,
                    "WASM (wasm-pack, 5 crates)",
                    program,
                    &args.iter().map(String::as_str).collect::<Vec<_>>(),
                    tools.display().to_string(),
                )]],
            });
        }

        let web_type_check = Step::new(
            DomainKind::Web,
            "Web type-check",
            "bun",
            &["run", "type-check"],
            web.display().to_string(),
        );
        let web_build = Step::new(
            DomainKind::Web,
            "Web build (Turbopack)",
            "bun",
            &["run", "build"],
            web.display().to_string(),
        );
        let backend_tests = Step::new(
            DomainKind::Backend,
            "Backend (deno test)",
            "deno",
            &[
                "test",
                "--allow-all",
                "--config",
                "supabase/functions/deno.json",
                "supabase/functions/__tests__/",
            ],
            backend.display().to_string(),
        );

        if options.sequential {
            phases.push(Phase {
                label: "Web".to_string(),
                groups: vec![vec![web_type_check], vec![web_build]],
            });
            phases.push(Phase {
                label: "Backend".to_string(),
                groups: vec![vec![backend_tests]],
            });
        } else {
            phases.push(Phase {
                label: "Web + Backend".to_string(),
                groups: vec![vec![web_type_check, backend_tests], vec![web_build]],
            });
        }

        // The Maestro syntax check is a Rust binary in this workspace.
        let maestro = crate::bin::find_with(
            &tools,
            "fs-maestro",
            &["syntax", "--app-dir", &app.display().to_string()],
        );
        let (program, args) = maestro.into_parts();
        let gradle = Step::new(
            DomainKind::Mobile,
            "Mobile Gradle :app:testDebugUnitTest",
            "./gradlew",
            &[
                ":app:testDebugUnitTest",
                "--build-cache",
                "--parallel",
                "--no-configuration-cache",
            ],
            app.join("Android").display().to_string(),
        )
        .with_env(
            "ANDROID_HOME",
            std::env::var("ANDROID_HOME")
                .or_else(|_| std::env::var("ANDROID_SDK_ROOT"))
                .unwrap_or_default(),
        );

        phases.push(Phase {
            label: "Mobile".to_string(),
            groups: vec![
                vec![Step::new(
                    DomainKind::Mobile,
                    "Mobile Maestro syntax",
                    program,
                    &args.iter().map(String::as_str).collect::<Vec<_>>(),
                    app.display().to_string(),
                )],
                vec![gradle],
            ],
        });

        Self { phases }
    }

    /// Take the domains out of the plan.
    fn remove_domains(&mut self, kinds: &[DomainKind]) {
        for phase in &mut self.phases {
            for group in &mut phase.groups {
                group.retain(|step| !kinds.contains(&step.domain));
            }
        }
        // A phase with nothing left in it is not a phase.
        self.phases
            .retain(|phase| !phase.groups.iter().all(std::vec::Vec::is_empty));
    }

    /// Give a domain the steps from the configuration file.
    fn replace_domain(&mut self, workspace: &Workspace, kind: DomainKind, steps: &[StepConfig]) {
        self.remove_domains(&[kind]);

        let configured: Vec<Step> = steps
            .iter()
            .map(|step| {
                let cwd = workspace.root().join(&step.cwd);
                let mut built = Step::new(
                    kind,
                    step.label.clone(),
                    step.program.clone(),
                    &step.args.iter().map(String::as_str).collect::<Vec<_>>(),
                    cwd.display().to_string(),
                );
                for entry in &step.env {
                    if let Some((key, value)) = entry.split_once('=') {
                        built = built.with_env(key, value);
                    }
                }
                built
            })
            .collect();

        if configured.is_empty() {
            return;
        }

        // The steps run in order, so each is a group of its own.
        self.phases.push(Phase {
            label: kind.label().to_string(),
            groups: configured.into_iter().map(|step| vec![step]).collect(),
        });
    }
}
