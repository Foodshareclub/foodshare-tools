//! The default plan: the default config values (the plan defaults), the
//! `RepoConfig`/`Config` `Default` impls, and the default state path.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::schema::{Config, ProjConfig, RepoConfig, Status};

/// Where the ghsync state (cursor) file lives.
fn default_state_path() -> PathBuf {
    crate::cli::expand_tilde(&PathBuf::from("~/.config/ghsync/state.json"))
}

impl Default for RepoConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            default_milestone: String::new(),
            feed_category: super::schema::DEFAULT_FEED_CATEGORY.into(),
            discussions_enabled: false,
            discussion_labels_enabled: false,
        }
    }
}

impl Default for Config {
    /// The plan defaults.
    fn default() -> Self {
        Self {
            board: "foodshare".into(),
            org: "Foodshareclub".into(),
            api: "https://api.github.com".into(),
            repos: vec![
                RepoConfig {
                    name: "foodshare-app".into(),
                    default_milestone: "Prod Readiness — 2026-11".into(),
                    ..Default::default()
                },
                RepoConfig {
                    name: "foodshare-backend".into(),
                    default_milestone: "Prod Readiness — 2026-11".into(),
                    ..Default::default()
                },
                RepoConfig {
                    name: "foodshare-web".into(),
                    default_milestone: "Prod Readiness — 2026-11".into(),
                    ..Default::default()
                },
                RepoConfig {
                    name: "foodshare-tools".into(),
                    default_milestone: "Prod Readiness — 2026-11".into(),
                    ..Default::default()
                },
            ],
            default_assignee: "default".into(),
            profiles: vec!["default".into()],
            allowed_intake_authors: Vec::new(),
            project: Some(ProjConfig {
                number: 1,
                project_id: String::new(),
                status_field: "Status".into(),
                assignee_field: "Agent".into(),
                phase_field: "Phase".into(),
                status_options: [
                    ("Backlog", Status::Todo),
                    ("In progress", Status::Running),
                    ("Done", Status::Done),
                    ("Blocked", Status::Blocked),
                ]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
                phase_options: [
                    ("Backlog", "backlog"),
                    ("In progress", "in-progress"),
                    ("Done", "done"),
                ]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
                assignee_options: [
                    ("agent-default", "default"),
                    ("agent-architect", "architect"),
                    ("agent-reviewer", "reviewer"),
                    ("agent-security", "security"),
                    ("agent-verifier", "verifier"),
                    ("human", "human"),
                ]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
                status_option_ids: BTreeMap::new(),
                phase_option_ids: BTreeMap::new(),
            }),
            token: None,
            token_command: Vec::new(),
            state_path: default_state_path(),
        }
    }
}
