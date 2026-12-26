//! Split out of the `push` integration test.

use super::*;

#[tokio::test]
async fn unlinked_card_creates_issue_with_footer_labels_milestone_and_link_comment() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    let card = kb
        .create("New card", "do the thing", "default", "k1", "ready")
        .await
        .unwrap();

    let report = run(&mut kb, &mut gh, &cfg, false).await;

    assert_eq!(report.created, vec![card.id.clone()]);
    assert!(report.skipped.is_empty(), "skipped: {:?}", report.skipped);
    let issue = &gh.issues[&("foodshare-tools".to_string(), 1)];
    assert_eq!(issue.title, "New card");
    // Body is the card body plus the link footer.
    assert_eq!(
        issue.body,
        format!(
            "do the thing\n\n---\n{}",
            card_link_comment(&cfg.board, &card.id)
        )
    );
    // Labels are the ghsync set for the repo.
    assert_eq!(issue.labels, labels_for("foodshare-tools"));
    // Milestone is the repo's default, found-or-created.
    assert_eq!(issue.milestone.as_deref(), Some("Rust + TypeScript"));
    assert_eq!(
        gh.milestone_set
            .get(&("foodshare-tools".to_string(), 1))
            .copied(),
        Some(1)
    );
    // The card carries the stateless link comment.
    let v = kb.show(&card.id).await.unwrap();
    assert_eq!(
        v.comments,
        vec![issue_link_comment(&cfg.org, "foodshare-tools", 1)]
    );
}

#[tokio::test]
async fn second_push_is_idempotent() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    kb.create("New card", "do the thing", "default", "k1", "ready")
        .await
        .unwrap();

    let first = run(&mut kb, &mut gh, &cfg, false).await;
    assert_eq!(first.created.len(), 1);

    let comments_before = gh.comments_posted.len();
    let bodies_before = gh.bodies_set.len();
    let closes_before = gh.closed_calls.len();
    let report = run(&mut kb, &mut gh, &cfg, false).await;

    assert_eq!(report.created, [] as [std::string::String; 0]);
    assert_eq!(report.would_create, [] as [std::string::String; 0]);
    assert_eq!(report.gestures, [] as [ghsync::push::Gesture; 0]);
    assert_eq!(gh.issues.len(), 1);
    assert_eq!(gh.milestones["foodshare-tools"].len(), 1);
    assert_eq!(gh.comments_posted.len(), comments_before);
    assert_eq!(gh.bodies_set.len(), bodies_before);
    assert_eq!(gh.closed_calls.len(), closes_before);
}
