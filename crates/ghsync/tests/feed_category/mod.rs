//! Split out of the `setup` integration test.

use super::*;

#[tokio::test]
async fn missing_feed_category_fails_loud_and_stops_before_views() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = cfg_with(&dir.path().join("config.toml"));
    let mut gh = FakeGitHub::default();
    gh.graphql_responses = fresh_org_responses();
    // Discussions enabled, but the configured feed category (the default
    // "General") is not among the pre-existing categories.
    gh.discussion_state.insert(
        "foodshare-tools".to_string(),
        (true, vec!["Announcements".into(), "Q&A".into()]),
    );

    let err = run_setup(&mut gh, &cfg).await.unwrap_err();
    let msg = err.to_string();
    let SetupError::FeedCategory {
        repo,
        wanted,
        available,
    } = err
    else {
        panic!("expected FeedCategory, got: {msg}");
    };
    assert_eq!(repo, "foodshare-tools");
    assert_eq!(wanted, "General");
    assert_eq!(
        available,
        vec!["Announcements".to_string(), "Q&A".to_string()]
    );
    // The error must be actionable: name the wanted category and the
    // available ones so the operator can fix the config.
    assert!(msg.contains("General"), "{msg}");
    assert!(msg.contains("Announcements"), "{msg}");
    // The final step (views) never ran: its three queued responses are
    // untouched.
    assert_eq!(gh.graphql_responses.len(), 3);
}

