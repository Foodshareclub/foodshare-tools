//! Split out of the `push` integration test.

use super::*;

#[tokio::test]
async fn dry_run_writes_nothing() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    let card = kb
        .create("New card", "do the thing", "default", "k1", "ready")
        .await
        .unwrap();

    let report = run(&mut kb, &mut gh, &cfg, true).await;

    assert_eq!(report.created, [] as [std::string::String; 0]);
    assert_eq!(report.would_create, vec![card.id.clone()]);
    assert!(gh.issues.is_empty());
    assert!(gh.milestones.is_empty());
    assert_eq!(gh.closed_calls, [] as [(std::string::String, u32); 0]);
    assert_eq!(
        gh.comments_posted,
        [] as [(std::string::String, u32, std::string::String); 0]
    );
    let v = kb.show(&card.id).await.unwrap();
    assert_eq!(v.comments, [] as [std::string::String; 0]);
}

#[tokio::test]
async fn done_card_closes_open_issue_exactly_once() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    let card = kb
        .create("Ship it", "x", "default", "k1", "done")
        .await
        .unwrap();
    let n = prelink(&mut kb, &mut gh, &card.id, "foodshare-tools").await;

    let r1 = run(&mut kb, &mut gh, &cfg, false).await;

    assert_eq!(
        gh.issues[&("foodshare-tools".to_string(), n)].state,
        "closed"
    );
    assert_eq!(gh.closed_calls, vec![("foodshare-tools".to_string(), n)]);
    assert!(
        r1.gestures
            .iter()
            .any(|g| g.card == card.id && g.action == "close"),
        "gestures: {:?}",
        r1.gestures
    );

    // Second push: the issue is already closed — no additional close.
    let r2 = run(&mut kb, &mut gh, &cfg, false).await;
    assert_eq!(gh.closed_calls.len(), 1);
    assert_eq!(r2.gestures, [] as [ghsync::push::Gesture; 0]);
}

#[tokio::test]
async fn human_closed_issue_blocks_card_and_reopen_unblocks() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    let card = kb
        .create("WIP", "x", "default", "k1", "running")
        .await
        .unwrap();
    let n = prelink(&mut kb, &mut gh, &card.id, "foodshare-tools").await;
    // A human closes the issue on GitHub.
    gh.close_issue("foodshare-tools", n).await.unwrap();

    let r1 = run(&mut kb, &mut gh, &cfg, false).await;

    assert_eq!(
        kb.blocked,
        vec![(card.id.clone(), "dependency".into(), CLOSED_REASON.into())]
    );
    assert!(
        r1.drift
            .iter()
            .any(|d| d.card == card.id && d.kind == "issue-closed-by-human"),
        "drift: {:?}",
        r1.drift
    );
    // The milestone is still enforced on the linked issue.
    assert_eq!(
        gh.issues[&("foodshare-tools".to_string(), n)]
            .milestone
            .as_deref(),
        Some("Rust + TypeScript")
    );

    // Second push: already blocked for the right reason — no second block.
    run(&mut kb, &mut gh, &cfg, false).await;
    assert_eq!(kb.blocked.len(), 1);

    // A human reopens the issue.
    gh.issues
        .get_mut(&("foodshare-tools".to_string(), n))
        .unwrap()
        .state = "open".into();

    let r3 = run(&mut kb, &mut gh, &cfg, false).await;

    assert_eq!(kb.unblocked, vec![(card.id.clone(), REOPEN_REASON.into())]);
    assert!(
        r3.gestures
            .iter()
            .any(|g| g.card == card.id && g.action == "unblock"),
        "gestures: {:?}",
        r3.gestures
    );
    let v = kb.show(&card.id).await.unwrap();
    assert_eq!(v.card.status, "ready");
}

#[tokio::test]
async fn unknown_repo_is_drift_not_error() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    let card = kb
        .create(
            "Odd",
            "Repo: not-a-configured-repo\nx",
            "default",
            "k1",
            "ready",
        )
        .await
        .unwrap();

    let report = run(&mut kb, &mut gh, &cfg, false).await;

    assert!(
        report
            .drift
            .iter()
            .any(|d| d.card == card.id && d.kind == "unknown-repo"),
        "drift: {:?}",
        report.drift
    );
    assert!(
        report
            .skipped
            .iter()
            .any(|(id, why)| id == &card.id && why == "unknown-repo"),
        "skipped: {:?}",
        report.skipped
    );
    assert!(gh.issues.is_empty());
    assert_eq!(report.created, [] as [std::string::String; 0]);
}
