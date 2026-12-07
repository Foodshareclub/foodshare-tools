//! T8 — setup: idempotent org provisioning.
//!
//! Every step is a find-or-create; a second run writes nothing. The live
//! run needs the org PAT (T0) and is blocked on it; these tests run the
//! whole flow against the fake with queued GraphQL responses, and the
//! GraphQL strings themselves are pinned by the unit test in `github.rs`.

use std::path::Path;

use ghsync::config::{Config, RepoConfig};
use ghsync::fakes::FakeGitHub;
use ghsync::setup::{SetupError, apply_report_to_config, run_setup};

fn cfg_with(path: &Path) -> Config {
    Config {
        repos: vec![RepoConfig {
            name: "foodshare-tools".into(),
            default_milestone: "Rust + TypeScript".into(),
            ..Default::default()
        }],
        token: Some("fake-token".into()),
        state_path: path.to_path_buf(),
        ..Config::default()
    }
}

/// The exact GraphQL responses a fresh-org setup receives, in call order:
/// find project (none) → create project → list fields (none) → create
/// Status (with its options) → create Assignee → create Phase (with its
/// options) → list fields again (option ids are only known after the
/// create) → list views (none) → create Board + Phases. The discussion
/// state is NOT queued: the fake serves the category-list query from
/// `discussion_state` (mirroring the REST `has_discussions` probe) and
/// categories cannot be created via API, so nothing is provisioned there.
fn fresh_org_responses() -> Vec<serde_json::Value> {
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
                    "nodes": [],
                    "pageInfo": { "hasNextPage": false, "endCursor": null }
                }
            }
        }),
        serde_json::json!({
            "createProjectV2": { "projectV2": { "id": "PV1_fake", "title": "Foodshare Board" } }
        }),
        serde_json::json!({ "node": { "fields": { "nodes": [] } } }),
        // Call order: the Assignee text field is created before the
        // single-select ensures run.
        serde_json::json!({
            "createProjectV2Field": { "projectV2Field": { "id": "F_assignee" } }
        }),
        serde_json::json!({
            "createProjectV2Field": { "projectV2Field": { "id": "F_status" } }
        }),
        serde_json::json!({
            "createProjectV2Field": { "projectV2Field": { "id": "F_phase" } }
        }),
        fields_full,
        serde_json::json!({ "node": { "views": { "nodes": [] } } }),
        serde_json::json!({
            "createProjectV2View": { "projectV2View": { "id": "V_board" } }
        }),
        serde_json::json!({
            "createProjectV2View": { "projectV2View": { "id": "V_phases" } }
        }),
    ];
    data.into_iter()
        .map(|d| serde_json::json!({ "data": d }))
        .collect()
}

mod feed_category;
mod ghost_field;
mod merged_list;
mod provisioning;
mod rejected_token;
mod second_run;
mod writeback;
