//! Split out of the `setup` integration test.

use super::*;

#[tokio::test]
async fn rejected_token_fails_loud() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = cfg_with(&dir.path().join("config.toml"));
    let mut gh = FakeGitHub::default();
    gh.user_rejected = true;

    let err = run_setup(&mut gh, &cfg).await.unwrap_err();
    assert!(matches!(err, SetupError::Auth { .. }), "got: {err}");
    assert!(
        err.to_string().contains("401"),
        "error must name the failure: {err}"
    );
}
