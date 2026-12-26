//! Split out of the `push` integration test.

use super::*;

#[tokio::test]
async fn stripped_footer_is_restored_in_body_once() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    let card = kb.create("F", "x", "default", "k1", "ready").await.unwrap();
    let n = prelink(&mut kb, &mut gh, &card.id, "foodshare-tools").await;
    // A human strips the footer from the issue body.
    gh.issues
        .get_mut(&("foodshare-tools".to_string(), n))
        .unwrap()
        .body = "stripped".into();

    let r1 = run(&mut kb, &mut gh, &cfg, false).await;

    assert!(
        r1.drift
            .iter()
            .any(|d| d.card == card.id && d.kind == "footer-restored"),
        "drift: {:?}",
        r1.drift
    );
    let footer = card_link_comment(&cfg.board, &card.id);
    assert_eq!(
        gh.bodies_set.get(&("foodshare-tools".to_string(), n)),
        Some(&format!("stripped\n\n---\n{footer}"))
    );
    assert!(
        gh.comments_posted
            .iter()
            .any(|(_, num, body)| *num == n && body == FOOTER_NOTE),
        "comments: {:?}",
        gh.comments_posted
    );

    // Second push: the body carries the footer now — nothing more is written.
    let comments_before = gh.comments_posted.len();
    let r2 = run(&mut kb, &mut gh, &cfg, false).await;
    assert_eq!(gh.comments_posted.len(), comments_before);
    assert!(
        !r2.drift.iter().any(|d| d.kind == "footer-restored"),
        "drift: {:?}",
        r2.drift
    );
}

#[tokio::test]
async fn existing_milestone_is_reused_not_duplicated() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let cfg = test_config();
    // The milestone already exists in the repo.
    gh.create_milestone("foodshare-tools", "Rust + TypeScript")
        .await
        .unwrap();
    let card = kb.create("F", "x", "default", "k1", "ready").await.unwrap();
    let n = prelink(&mut kb, &mut gh, &card.id, "foodshare-tools").await;

    let report = run(&mut kb, &mut gh, &cfg, false).await;

    assert_eq!(report.created, [] as [std::string::String; 0]);
    assert_eq!(gh.milestones["foodshare-tools"].len(), 1);
    assert_eq!(
        gh.issues[&("foodshare-tools".to_string(), n)]
            .milestone
            .as_deref(),
        Some("Rust + TypeScript")
    );
    assert_eq!(
        gh.milestone_set
            .get(&("foodshare-tools".to_string(), n))
            .copied(),
        Some(1)
    );
}
