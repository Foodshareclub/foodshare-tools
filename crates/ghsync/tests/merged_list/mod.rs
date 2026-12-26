//! Split out of the `setup` integration test.

use super::*;

#[allow(clippy::too_many_lines)]
#[tokio::test]
async fn field_missing_an_option_gets_one_update_with_merged_list() {
    // The live schema has no option-create mutation: a single-select
    // field missing configured options is fixed with ONE
    // `updateProjectV2Field` carrying the FULL option list — existing
    // options keep their ids (so in-project items are not orphaned),
    // new ones are appended without ids.
    let dir = tempfile::tempdir().unwrap();
    let cfg = cfg_with(&dir.path().join("config.toml"));
    let mut gh = FakeGitHub::default();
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
    gh.discussion_state.insert(
        "foodshare-tools".to_string(),
        (true, vec!["General".into()]),
    );
    // Status exists but only has two of the four configured options.
    let fields_partial = serde_json::json!({
        "node": {
            "fields": {
                "nodes": [
                    {
                        "id": "F_status",
                        "name": "Status",
                        "options": [
                            { "id": "opt_backlog", "name": "Backlog" },
                            { "id": "opt_blocked", "name": "Blocked" }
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
    gh.graphql_responses = [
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
        fields_partial,
        serde_json::json!({
            "updateProjectV2Field": { "projectV2Field": { "id": "F_status" } }
        }),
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
    ]
    .into_iter()
    .map(|d| serde_json::json!({ "data": d }))
    .collect::<Vec<_>>();

    let report = run_setup(&mut gh, &cfg).await.unwrap();

    // Exactly one mutation, on the Status field.
    let mutations: Vec<_> = gh
        .graphql_calls
        .iter()
        .filter(|(q, _)| q.starts_with("mutation"))
        .collect();
    assert_eq!(mutations.len(), 1, "unexpected mutations: {mutations:?}");
    let (query, vars) = &mutations[0];
    assert!(query.contains("GhsyncSetFieldOptions"));
    assert_eq!(vars["fieldId"], "F_status");
    let options = &vars["options"];
    let arr = options.as_array().unwrap();
    assert_eq!(arr.len(), 4);
    // Existing options keep their ids; new ones are appended without.
    assert_eq!(arr[0]["id"], "opt_backlog");
    assert_eq!(arr[1]["id"], "opt_blocked");
    assert!(arr[2].get("id").is_none());
    assert_eq!(arr[2]["name"], "Done");
    assert!(arr[3].get("id").is_none());
    assert_eq!(arr[3]["name"], "In progress");
    // The report carries all four option ids from the final read.
    assert_eq!(report.status_option_ids.len(), 4);
    assert_eq!(
        report.status_option_ids.get("Done").map(String::as_str),
        Some("opt_done")
    );
    assert_eq!(gh.graphql_responses, [] as [serde_json::Value; 0]);
}
