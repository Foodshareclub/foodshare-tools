use super::*;

#[tokio::test]
async fn unlinked_done_card_is_skipped() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    let card = kb
        .create("Done card", "body", "default", "k1", "done")
        .await
        .unwrap();

    let report = run(&mut kb, &mut gh, &cfg, false).await;

    assert!(report.created.is_empty());
    assert!(report.would_create.is_empty());
    assert!(
        report
            .skipped
            .iter()
            .any(|(id, reason)| id == &card.id && reason == "done-unlinked")
    );
}

#[tokio::test]
async fn unlinked_active_card_is_created() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    let card = kb
        .create("Active card", "body", "default", "k1", "ready")
        .await
        .unwrap();

    let report = run(&mut kb, &mut gh, &cfg, false).await;

    assert_eq!(report.created, vec![card.id.clone()]);
    assert!(report.skipped.is_empty());
}

#[tokio::test]
async fn linked_done_card_is_gestured() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();

    // Create a card, link it
    let card = kb
        .create("Done linked card", "body", "default", "k1", "done")
        .await
        .unwrap();
    let issue_number = prelink(&mut kb, &mut gh, &card.id, "foodshare-tools").await;

    // Run push, should gesture (close)
    let report = run(&mut kb, &mut gh, &cfg, false).await;

    assert!(report.created.is_empty());
    assert_eq!(report.gestures.len(), 1);
    assert_eq!(report.gestures[0].card, card.id);
    assert_eq!(report.gestures[0].action, "close");
}
