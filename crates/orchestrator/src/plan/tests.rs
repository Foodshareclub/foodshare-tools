//! Unit tests for the plan module.

use super::*;
use crate::domain::{DomainKind, Step};
use foodshare_core::workspace::Workspace;

fn workspace() -> Workspace {
        Workspace::with_root("/tmp/ws")
    }
    #[test]
    fn test_plan_has_the_expected_phases() {
        let plan = Plan::build(&workspace(), Options::default());
        let labels: Vec<&str> = plan.phases.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(labels, vec!["Rust", "WASM", "Web + Backend", "Mobile"]);
    }
    #[test]
    fn test_quick_skips_wasm() {
        let plan = Plan::build(
            &workspace(),
            Options {
                quick: true,
                ..Options::default()
            },
        );
        let labels: Vec<&str> = plan.phases.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(labels, vec!["Rust", "Web + Backend", "Mobile"]);
    }
    #[test]
    fn test_sequential_splits_web_and_backend() {
        let plan = Plan::build(
            &workspace(),
            Options {
                sequential: true,
                ..Options::default()
            },
        );
        let labels: Vec<&str> = plan.phases.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(labels, vec!["Rust", "WASM", "Web", "Backend", "Mobile"]);
    }
    #[test]
    fn test_wasm_step_uses_the_rust_binary() {
        let plan = Plan::build(&workspace(), Options::default());
        let wasm = &plan.phases[1].groups[0][0];
        // Either the built binary, or `cargo run` to build it.
        assert!(
            wasm.program.ends_with("fs-wasm") || wasm.program == "cargo",
            "got: {}",
            wasm.program
        );
        assert!(wasm.args.iter().any(|a| a == "fs-wasm") || wasm.program.ends_with("fs-wasm"));
    }
    #[test]
    fn test_maestro_step_uses_the_rust_binary() {
        let plan = Plan::build(&workspace(), Options::default());
        let mobile = &plan.phases[3];
        let maestro = &mobile.groups[0][0];
        assert!(
            maestro.program.ends_with("fs-maestro") || maestro.program == "cargo",
            "got: {}",
            maestro.program
        );
        assert!(maestro.args.iter().any(|a| a == "syntax"));
    }
    #[test]
    fn test_web_and_backend_run_together() {
        let plan = Plan::build(&workspace(), Options::default());
        let phase = &plan.phases[2];
        assert_eq!(phase.groups.len(), 2);
        assert_eq!(phase.groups[0].len(), 2);
        assert_eq!(phase.groups[1].len(), 1);
    }
    #[test]
    fn test_a_mixed_phase_reports_both_domains() {
        let plan = Plan::build(&workspace(), Options::default());
        let phase = &plan.phases[2];
        assert_eq!(phase.domains(), vec![DomainKind::Web, DomainKind::Backend]);
    }
    #[test]
    fn test_every_domain_is_covered_by_the_plan() {
        let plan = Plan::build(&workspace(), Options::default());
        let mut covered: Vec<DomainKind> = Vec::new();
        for phase in &plan.phases {
            for domain in phase.domains() {
                if !covered.contains(&domain) {
                    covered.push(domain);
                }
            }
        }
        for domain in DomainKind::ALL {
            assert!(
                covered.contains(&domain),
                "{domain} is not covered by the plan"
            );
        }
    }
    #[test]
    fn test_quick_leaves_out_the_wasm_domain() {
        let plan = Plan::build(
            &workspace(),
            Options {
                quick: true,
                ..Options::default()
            },
        );
        let covered: Vec<DomainKind> = plan
            .phases
            .iter()
            .flat_map(|phase| phase.domains())
            .collect();
        assert!(!covered.contains(&DomainKind::Wasm));
        assert!(covered.contains(&DomainKind::Rust));
        assert!(covered.contains(&DomainKind::Web));
        assert!(covered.contains(&DomainKind::Backend));
        assert!(covered.contains(&DomainKind::Mobile));
    }
    #[test]
    fn test_steps_carry_their_domain() {
        let plan = Plan::build(&workspace(), Options::default());
        let rust = &plan.phases[0].groups[0][0];
        assert_eq!(rust.domain, DomainKind::Rust);
        let web = &plan.phases[2].groups[0][0];
        assert_eq!(web.domain, DomainKind::Web);
    }
    #[test]
    fn test_a_configuration_file_can_skip_a_domain() {
        let config = PlanConfig {
            skip: vec!["wasm".to_string()],
            ..PlanConfig::default()
        };
        let plan = Plan::build_with(&workspace(), Options::default(), &config);
        assert!(!plan
            .phases
            .iter()
            .flat_map(|p| p.groups.iter().flatten())
            .any(|s| s.domain == DomainKind::Wasm));
        // The other domains are untouched.
        assert!(plan
            .phases
            .iter()
            .flat_map(|p| p.groups.iter().flatten())
            .any(|s| s.domain == DomainKind::Rust));
    }
    #[test]
    fn test_a_configuration_file_can_replace_a_domain() {
        let config = PlanConfig {
            domain: vec![DomainConfig {
                name: "web".to_string(),
                steps: vec![StepConfig {
                    label: "Web lint".to_string(),
                    program: "bun".to_string(),
                    args: vec!["run".to_string(), "lint".to_string()],
                    cwd: "foodshare-web".to_string(),
                    env: Vec::new(),
                }],
            }],
            ..PlanConfig::default()
        };
        let plan = Plan::build_with(&workspace(), Options::default(), &config);
        let web_steps: Vec<&Step> = plan
            .phases
            .iter()
            .flat_map(|p| p.groups.iter().flatten())
            .filter(|s| s.domain == DomainKind::Web)
            .collect();
        assert_eq!(web_steps.len(), 1);
        assert_eq!(web_steps[0].label, "Web lint");
        assert_eq!(web_steps[0].program, "bun");
        assert!(web_steps[0].cwd.ends_with("foodshare-web"));
    }
    #[test]
    fn test_a_configuration_file_is_read() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(".foodshare-verify.toml");
        std::fs::write(
            &path,
            "skip = [\"wasm\"]\n\n[[domain]]\nname = \"web\"\n\n[[domain.step]]\nlabel = \"Web lint\"\nprogram = \"bun\"\nargs = [\"run\", \"lint\"]\ncwd = \"foodshare-web\"\n",
        )
        .expect("write");
        let config = PlanConfig::load_from(&path).expect("parsed");
        assert_eq!(config.skipped(), vec![DomainKind::Wasm]);
        let steps = config.steps_for(DomainKind::Web).expect("web steps");
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].label, "Web lint");
    }
    #[test]
    fn test_a_missing_configuration_file_is_the_built_in_plan() {
        let dir = tempfile::tempdir().expect("temp dir");
        let config = PlanConfig::load(dir.path()).expect("loaded");
        assert!(config.skip.is_empty());
        assert!(config.domain.is_empty());
    }
    #[test]
    fn test_a_broken_configuration_file_is_an_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(".foodshare-verify.toml");
        std::fs::write(&path, "skip = [").expect("write");
        assert!(PlanConfig::load_from(&path).is_err());
    }
