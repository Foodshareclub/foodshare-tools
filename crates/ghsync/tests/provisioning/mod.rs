//! Split out of the `setup` integration test.

use super::*;

#[allow(clippy::too_many_lines)]
#[tokio::test]
async fn fresh_org_setup_provisions_everything_and_records_ids() {
    let dir = tempfile::tempdir().unwrap();
    let cfg_path = dir.path().join("config.toml");
    let mut cfg = cfg_with(&cfg_path);
    let mut gh = FakeGitHub::default();
    gh.graphql_responses = fresh_org_responses();
    // Discussions are enabled on this repo, and the configured feed
    // category (default "General") pre-exists. Categories cannot be
    // created via API (live-verified): setup only verifies the feed
    // category among the pre-existing ones.
    gh.discussion_state.insert(
        "foodshare-tools".to_string(),
        (
            true,
            vec!["Announcements".into(), "General".into(), "Q&A".into()],
        ),
    );
    // Discussion labels are supported on this repo (the probe finds the
    // labels endpoint); setup records both flags.
    gh.discussion_labels_supported
        .insert("foodshare-tools".to_string(), true);

    let report = run_setup(&mut gh, &cfg).await.unwrap();

    assert_eq!(report.user, "fakeuser");
    assert!(report.project_created);
    // The create call must use the live input shape {ownerId, title}:
    // `owner` and `contentKind` do not exist on CreateProjectV2Input
    // (live-verified 2026-11-12 — the old shape was rejected by the API).
    let create_call = gh
        .graphql_calls
        .iter()
        .find(|(q, _)| q.contains("GhsyncCreateProject"))
        .expect("the create call was made");
    let input = &create_call.1["input"];
    assert_eq!(input["ownerId"], "ORG_fake");
    assert_eq!(input["title"], "Foodshare Board");
    assert!(input.get("owner").is_none(), "stale input key: owner");
    assert!(
        input.get("contentKind").is_none(),
        "stale input key: contentKind"
    );
    assert_eq!(report.project_id, "PV1_fake");
    assert_eq!(report.status_field, "F_status");
    assert_eq!(report.assignee_field, "F_assignee");
    assert_eq!(report.phase_field, "F_phase");
    // Options are created WITH the field (no separate option-create
    // mutation exists in the live schema): the Status create call carries
    // all four options, each with the required name/color/description.
    // (The options ride on the query string as `singleSelectOptions:
    // $options`; the variables are top-level.)
    let status_create = gh
        .graphql_calls
        .iter()
        .find(|(q, v)| q.contains("GhsyncCreateSingleSelect") && v["name"] == "Status")
        .expect("the Status create was made");
    let options = &status_create.1["options"];
    let names: Vec<&str> = options
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["name"].as_str().unwrap())
        .collect();
    // BTreeMap key order: alphabetical.
    assert_eq!(names, vec!["Backlog", "Blocked", "Done", "In progress"]);
    for o in options.as_array().unwrap() {
        assert!(o.get("color").and_then(|c| c.as_str()).is_some());
        assert!(o.get("description").and_then(|c| c.as_str()).is_some());
    }
    // No per-option create calls of any kind.
    assert!(
        !gh.graphql_calls
            .iter()
            .any(|(q, _)| q.contains("GhsyncCreateOption")),
        "stale option-create call"
    );
    // "Assignee" is a reserved custom-field name in the live schema
    // (live-verified 2026-11-13: "Name cannot have a reserved value");
    // the text field is created under the configured board name "Agent".
    let agent_create = gh
        .graphql_calls
        .iter()
        .find(|(q, _)| q.contains("GhsyncCreateTextField"))
        .expect("the Agent text-field create was made");
    assert_eq!(agent_create.1["name"], "Agent");
    // Every option of both single-select fields is recorded with its id.
    assert_eq!(report.status_option_ids.len(), 4);
    assert_eq!(
        report.status_option_ids.get("Backlog").map(String::as_str),
        Some("opt_backlog")
    );
    assert_eq!(
        report
            .status_option_ids
            .get("In progress")
            .map(String::as_str),
        Some("opt_inprog")
    );
    assert_eq!(report.phase_option_ids.len(), 3);
    assert_eq!(
        report
            .phase_option_ids
            .get("In progress")
            .map(String::as_str),
        Some("ph_inprog")
    );
    // Labels: ghsync, ghsync-<repo>, intake.
    assert_eq!(
        gh.created_labels,
        vec![
            ("foodshare-tools".to_string(), "ghsync".to_string()),
            (
                "foodshare-tools".to_string(),
                "ghsync-foodshare-tools".to_string()
            ),
            ("foodshare-tools".to_string(), "intake".to_string()),
        ]
    );
    // Milestone for the repo's default.
    assert_eq!(gh.milestones["foodshare-tools"].len(), 1);
    assert_eq!(
        gh.milestones["foodshare-tools"][0].title,
        "Rust + TypeScript"
    );
    // The feed category is verified, never created: categories cannot be
    // created via API (live-verified), so setup only checks the
    // configured one among the pre-existing ones.
    assert_eq!(
        report.discussions,
        vec![(
            "foodshare-tools".to_string(),
            "enabled — feed category General present".to_string()
        )]
    );
    // The per-repo discussion flags are recorded for the config.
    assert_eq!(
        report.discussion_flags,
        vec![("foodshare-tools".to_string(), true, true)]
    );
    // No unused responses left: every queued response was consumed in
    // order (a wrong call order would have consumed a mismatched one).
    assert_eq!(gh.graphql_responses, [] as [serde_json::Value; 0]);

    // The ids land in the config file, which is re-loadable and keeps the
    // token.
    apply_report_to_config(&mut cfg, &report);
    cfg.save(&cfg_path).unwrap();
    let reloaded = Config::load(&cfg_path).unwrap();
    let p = reloaded.project.as_ref().unwrap();
    assert_eq!(p.project_id, "PV1_fake");
    assert_eq!(p.status_field, "F_status");
    assert_eq!(
        p.status_option_ids.get("Backlog").map(String::as_str),
        Some("opt_backlog")
    );
    assert_eq!(
        p.phase_option_ids.get("In progress").map(String::as_str),
        Some("ph_inprog")
    );
    assert_eq!(reloaded.token.as_deref(), Some("fake-token"));
    // The discussion flags round-trip into the config too.
    assert!(reloaded.repos[0].discussions_enabled);
    assert!(reloaded.repos[0].discussion_labels_enabled);
}
