//! Split out of the `setup` integration test.

use super::*;

/// A configured value in live field-id shape that matches no field in
/// the project (the board changed out from under the config) must fail
/// loudly, not create a field named after the id — that is how the
/// ghost chain started.
#[tokio::test]
async fn unknown_live_field_id_fails_loud_instead_of_creating_a_ghost() {
    let dir = tempfile::tempdir().unwrap();
    let cfg_path = dir.path().join("config.toml");
    let mut cfg = cfg_with(&cfg_path);
    let proj = cfg.project.as_mut().unwrap();
    proj.status_field = "PVTSSF_deadbeef".into();
    proj.assignee_field = "PVTF_lADOBl819c4Brb9qFAgent".into();
    proj.phase_field = "PVTSSF_lADOBl819c4Brb9qFPhase".into();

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
                        { "id": "PVTF_lADOBl819c4Brb9qFAgent", "name": "Agent", "options": null },
                        {
                            "id": "PVTSSF_lADOBl819c4Brb9qFPhase",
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
            fields_full,
        ];
        data.into_iter()
            .map(|d| serde_json::json!({ "data": d }))
            .collect::<Vec<_>>()
    };

    let err = run_setup(&mut gh, &cfg).await.unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("PVTSSF_deadbeef"),
        "error must name the missing field id: {msg}"
    );
    // Nothing was created or written: find project + fields read only.
    let creates: Vec<&str> = gh
        .graphql_calls
        .iter()
        .map(|(q, _)| q.as_str())
        .filter(|q| q.starts_with("mutation"))
        .collect();
    assert!(creates.is_empty(), "unexpected mutations: {creates:?}");
    assert_eq!(
        gh.created_labels,
        [] as [(std::string::String, std::string::String); 0]
    );
    assert_eq!(gh.milestones["foodshare-tools"].len(), 1);
    let _ = &cfg_path;
}
