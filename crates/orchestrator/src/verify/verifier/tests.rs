//! Unit tests for the verifier.

use super::*;

fn workspace() -> Workspace {
    Workspace::with_root("/tmp/ws")
}

#[tokio::test]
async fn test_a_verification_is_recorded_in_the_history() {
    let dir = tempfile::tempdir().expect("temp dir");
    let history = std::sync::Arc::new(
        crate::history::History::load(Some(dir.path().join("runs.json")), 5).expect("loaded"),
    );

    let mut verifier = Verifier::new(&workspace()).with_history(history.clone());
    verifier.stages = vec![Stage::Command {
        label: "trivial".to_string(),
        program: "true".to_string(),
        args: Vec::new(),
        cwd: PathBuf::from("."),
    }];

    let report = verifier.run(std::path::Path::new(".")).await;
    assert!(report.success);

    let records = history.records();
    assert_eq!(records.len(), 1);
    assert!(records[0].success);
    assert_eq!(records[0].parts.len(), 1);
    assert_eq!(records[0].parts[0].name, "trivial");
}

#[tokio::test]
async fn test_a_cancelled_verification_stops_the_stage() {
    let dir = tempfile::tempdir().expect("temp dir");
    let history = std::sync::Arc::new(
        crate::history::History::load(Some(dir.path().join("runs.json")), 5).expect("loaded"),
    );

    let mut verifier = Verifier::new(&workspace()).with_history(history);
    verifier.stages = vec![Stage::Command {
        label: "sleeper".to_string(),
        program: "sh".to_string(),
        args: vec!["-c".to_string(), "sleep 30".to_string()],
        cwd: PathBuf::from("."),
    }];

    // Cancel it while the stage is under way.
    let cancelling = verifier.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        cancelling.cancel();
    });

    let started = std::time::Instant::now();
    let report = verifier.run(std::path::Path::new(".")).await;
    assert!(!report.success);
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

#[test]
fn test_the_stages_cover_every_repository() {
    let verifier = Verifier::new(&workspace());
    let labels: Vec<String> = verifier.stages().iter().map(Stage::label).collect();
    assert_eq!(
        labels,
        vec![
            "Node.js guard (4 repositories)",
            "Disk health",
            "Rust workspace tests",
            "Web build (Turbopack)",
            "Mobile smoke tests",
            "Backend edge function tests",
        ]
    );
}

#[test]
fn test_the_node_guard_covers_every_repository() {
    let verifier = Verifier::new(&workspace());
    let Some(Stage::NodeGuard { repos }) = verifier.stages().first() else {
        panic!("the first stage is the node guard");
    };
    assert_eq!(repos.len(), 4);
    assert!(repos.iter().all(|r| r.ends_with("foodshare-app")
        || r.ends_with("foodshare-web")
        || r.ends_with("foodshare-backend")
        || r.ends_with("foodshare-tools")));
}

#[test]
fn test_the_node_guard_can_be_left_out() {
    let verifier = Verifier::new(&workspace()).without_node_guard();
    assert!(
        !verifier
            .stages()
            .iter()
            .any(|s| matches!(s, Stage::NodeGuard { .. }))
    );
    assert_eq!(verifier.stages().len(), 5);
}

#[test]
fn test_the_node_guard_can_be_run_on_its_own() {
    let verifier = Verifier::new(&workspace()).only_node_guard();
    assert_eq!(verifier.stages().len(), 1);
    assert!(matches!(
        verifier.stages().first(),
        Some(Stage::NodeGuard { .. })
    ));
}

#[test]
fn test_the_mobile_smoke_tests_can_be_left_out() {
    let verifier = Verifier::new(&workspace()).without_mobile();
    assert!(
        !verifier
            .stages()
            .iter()
            .any(|s| matches!(s, Stage::Command { label, .. } if *label == "Mobile smoke tests"))
    );
}

#[test]
fn test_a_configuration_file_can_replace_the_stages() {
    let config = crate::plan::PlanConfig {
        verify: vec![crate::plan::StepConfig {
            label: "Only the Rust tests".to_string(),
            program: "cargo".to_string(),
            args: vec!["test".to_string(), "--workspace".to_string()],
            cwd: "foodshare-tools".to_string(),
            env: Vec::new(),
        }],
        ..crate::plan::PlanConfig::default()
    };
    let verifier = Verifier::with_config(&workspace(), &config);

    let commands: Vec<&Stage> = verifier
        .stages()
        .iter()
        .filter(|s| matches!(s, Stage::Command { .. }))
        .collect();
    assert_eq!(commands.len(), 1);
    let Stage::Command {
        label,
        program,
        cwd,
        ..
    } = commands[0]
    else {
        panic!("it is a command");
    };
    assert_eq!(label, "Only the Rust tests");
    assert_eq!(program, "cargo");
    assert!(cwd.ends_with("foodshare-tools"));
}

#[test]
fn test_a_configuration_file_can_leave_out_a_built_in_stage() {
    let config = crate::plan::PlanConfig {
        verify_skip: vec!["node-guard".to_string(), "disk".to_string()],
        ..crate::plan::PlanConfig::default()
    };
    let verifier = Verifier::with_config(&workspace(), &config);
    assert!(
        !verifier
            .stages()
            .iter()
            .any(|s| matches!(s, Stage::NodeGuard { .. }))
    );
    assert!(
        !verifier
            .stages()
            .iter()
            .any(|s| matches!(s, Stage::DiskHeal))
    );
    // The command stages are still there.
    assert!(
        verifier
            .stages()
            .iter()
            .any(|s| matches!(s, Stage::Command { .. }))
    );
}

#[test]
fn test_the_rust_stage_runs_the_workspace_tests() {
    let verifier = Verifier::new(&workspace());
    let Some(Stage::Command {
        program, args, cwd, ..
    }) = verifier
        .stages()
        .iter()
        .find(|s| matches!(s, Stage::Command { label, .. } if *label == "Rust workspace tests"))
    else {
        panic!("the rust stage is there");
    };
    assert_eq!(program, "cargo");
    assert_eq!(args, &["test".to_string(), "--workspace".to_string()]);
    assert!(cwd.ends_with("foodshare-tools"));
}
