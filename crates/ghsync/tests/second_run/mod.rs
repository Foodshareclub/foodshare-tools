//! Split out of the `setup` integration test.

use super::*;

#[allow(clippy::too_many_lines)]
#[tokio::test]
async fn second_run_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let cfg_path = dir.path().join("config.toml");
    let cfg = cfg_with(&cfg_path);
    // A fully provisioned org: project, all fields with options, both
    // views, discussions with the feed category, all labels, milestone
    // present.
    let mut gh = FakeGitHub::default();
    gh.discussion_state.insert(
        "foodshare-tools".to_string(),
        (true, vec!["General".into()]),
    );
    gh.labels.insert(
        "foodshare-tools".to_string(),
        vec![
            "ghsync".into(),
            "ghsync-foodshare-tools".into(),
            "intake".into(),
        ],
    );
    gh.milestones.insert(
        "foodshare-tools".to_string(),
        vec![ghsync::github::Milestone {
            number: 1,
            title: "Rust + TypeScript".into(),
            open_issues: 0,
            closed_issues: 0,
        }],
    );
    gh.graphql_responses = {
        let fields_full = serde_json::json!({
            "node": {
                "fields": {
                    "nodes": [
                        {
                            "id": "F_status",
                            "name": "Status",
                            "options": [
                                { "id": "opt_backlog", "name": "Backlog" },
                                { "id": "opt_blocked", "name": "Blocked" },
                                { "id": "opt_done", "name": "Done" },
                                { "id": "opt_inprog", "name": "In progress" }
                            ]
                        },
                        { "id": "F_assignee", "name": "Agent", "options": null },
                        {
                            "id": "F_phase",
                            "name": "Phase",
                            "options": [
                                { "id": "ph_backlog", "name": "Backlog" },
                                { "id": "ph_done", "name": "Done" },
                                { "id": "ph_inprog", "name": "In progress" }
                            ]
                        }
                    ]
                }
            }
        });
        let data = [
            serde_json::json!({
                "organization": {
                    "id": "ORG_fake",
                    "projectsV2": {
                        "nodes": [
                            { "id": "PV1_fake", "title": "Foodshare Board", "number": 1 }
                        ],
                        "pageInfo": { "hasNextPage": false, "endCursor": null }
                    }
                }
            }),
            fields_full.clone(),
            // Option ids are collected from a second fields read (the
            // ensures run first, no mutations expected on a complete
            // board).
            fields_full,
            serde_json::json!({
                "node": {
                    "views": {
                        "nodes": [
                            { "id": "V_board", "name": "Board" },
                            { "id": "V_phases", "name": "Phases" }
                        ]
                    }
                }
            }),
        ];
        data.into_iter()
            .map(|d| serde_json::json!({ "data": d }))
            .collect::<Vec<_>>()
    };

    let report = run_setup(&mut gh, &cfg).await.unwrap();

    assert!(!report.project_created);
    assert_eq!(report.project_id, "PV1_fake");
    // Zero creates of any kind (no category creations possible: they
    // cannot be created via API at all).
    assert_eq!(
        gh.created_labels,
        [] as [(std::string::String, std::string::String); 0]
    );
    assert_eq!(gh.milestones["foodshare-tools"].len(), 1);
    // Only the five read calls: find project, fields (ensure), fields
    // (option ids), discussion categories (state-answered by the fake,
    // not the queue), views.
    let creates: Vec<&str> = gh
        .graphql_calls
        .iter()
        .map(|(q, _)| q.as_str())
        .filter(|q| q.starts_with("mutation"))
        .collect();
    assert!(creates.is_empty(), "unexpected mutations: {creates:?}");
    assert_eq!(gh.graphql_calls.len(), 5);
    // The ids are still reported, so the config stays correct.
    assert_eq!(report.status_option_ids.len(), 4);
    assert_eq!(report.phase_option_ids.len(), 3);
    // The flags are still probed and reported (probe is a read, not a
    // mutation; the fake returns false unless seeded).
    assert_eq!(
        report.discussion_flags,
        vec![("foodshare-tools".to_string(), true, false)]
    );
    let _ = &cfg_path;
}
