//! T11 — discussion feed + discussion intake.
//!
//! Feed (kanban → discussions): a card with a `sync:github <verdict>`
//! comment or an `escalation:` block gets one discussion in the repo's
//! feed category (config `feed_category`, default `General`); a later
//! run appends to it, never creates a second.
//! Intake (discussions → kanban): a discussion labeled `intake` becomes
//! one card.
//!
//! Fakes only; the live run is blocked on the org PAT (T0).

use ghsync::config::{
    Config, RepoConfig, discussion_link_comment, issue_link_comment, labels_for, parse_issue_link,
};
use ghsync::fakes::{FakeGitHub, FakeKanban};
use ghsync::github::{Discussion, GitHub};
use ghsync::kanban::{CardView, Kanban};
use ghsync::link::resolve_links_views;

const REPO: &str = "foodshare-tools";
const BOARD: &str = "foodshare";

fn test_config() -> Config {
    let mut cfg = Config {
        repos: vec![RepoConfig {
            name: REPO.into(),
            default_milestone: "Rust + TypeScript".into(),
            discussions_enabled: true,
            discussion_labels_enabled: true,
            ..Default::default()
        }],
        ..Config::default()
    };
    // The operator login the seeded discussions/issues are authored by.
    cfg.allowed_intake_authors = vec!["organic".into()];
    cfg
}

/// One linked card (+ issue) the way push left it.
async fn linked_card(kb: &mut FakeKanban, gh: &mut FakeGitHub, title: &str) -> String {
    let card = kb
        .create(title, "x", "default", "k1", "review")
        .await
        .unwrap();
    let footer = ghsync::config::card_link_comment(BOARD, &card.id);
    gh.create_issue(
        REPO,
        title,
        &format!("body\n\n---\n{footer}"),
        &labels_for(REPO),
    )
    .await
    .unwrap();
    kb.comment(&card.id, &issue_link_comment("Foodshareclub", REPO, 1))
        .await
        .unwrap();
    card.id
}

async fn views(kb: &mut FakeKanban) -> Vec<CardView> {
    let cards = kb.list().await.unwrap();
    let mut out = Vec::new();
    for c in &cards {
        out.push(kb.show(&c.id).await.unwrap());
    }
    out
}

async fn run_feed(
    kb: &mut FakeKanban,
    gh: &mut FakeGitHub,
    cfg: &Config,
) -> ghsync::discuss::FeedReport {
    let vs = views(kb).await;
    let links = resolve_links_views(gh, &cfg.board, &cfg.org, &[REPO.to_string()], &vs)
        .await
        .unwrap();
    ghsync::discuss::post_feed(gh, cfg, &vs, &links)
        .await
        .unwrap()
}

fn seed_discussion(gh: &mut FakeGitHub, number: u32, title: &str, body: &str, labels: &[&str]) {
    let d = Discussion {
        id: format!("D{number}"),
        number,
        title: title.into(),
        body: body.into(),
        author: "organic".into(),
        labels: labels
            .iter()
            .map(|n| ghsync::github::DiscussionLabel {
                id: format!("L{number}_{n}"),
                name: (*n).to_string(),
            })
            .collect(),
        comments: Vec::new(),
    };
    gh.discussions.entry(REPO.to_string()).or_default().push(d);
}

#[tokio::test]
async fn approval_verdict_creates_one_discussion_second_run_appends_at_most_one_comment() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let card_id = linked_card(&mut kb, &mut gh, "Fix the flaky test").await;
    kb.comment(&card_id, "sync:github approve").await.unwrap();
    let cfg = test_config();

    let first = run_feed(&mut kb, &mut gh, &cfg).await;
    assert_eq!(first.created, 1);
    assert_eq!(first.appended, 0);
    assert_eq!(gh.created_discussions.len(), 1);
    let (repo, category, title) = &gh.created_discussions[0];
    assert_eq!(repo, REPO);
    // The feed category is config-driven (default "General").
    assert_eq!(category, "General");
    assert_eq!(title, "[approve] Fix the flaky test");
    // The body re-derives the card link.
    let d = &gh.discussions[REPO][0];
    assert!(d.body.contains(&format!("Card: kanban:{BOARD}:{card_id}")));

    // Second push: no second discussion; at most one appended comment.
    let second = run_feed(&mut kb, &mut gh, &cfg).await;
    assert_eq!(second.created, 0);
    assert_eq!(gh.created_discussions.len(), 1, "never a second discussion");
    assert!(
        second.appended <= 1,
        "at most one appended comment: {second:?}"
    );
}

#[tokio::test]
async fn kernel_blocked_card_with_escalation_reason_creates_discussion() {
    // The kernel records block reasons as `BLOCKED: <reason>` comments
    // (hermes_cli/kanban.py `_commented`); the escalation marker behind
    // that prefix must reach the feed (the live E2E's documented
    // escalation→feed path).
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let card_id = linked_card(&mut kb, &mut gh, "Needs a decision").await;
    kb.block(
        &card_id,
        "needs_input",
        "escalation: API key for staging missing",
    )
    .await
    .unwrap();
    let cfg = test_config();

    let report = run_feed(&mut kb, &mut gh, &cfg).await;

    assert_eq!(report.created, 1);
    let title = &gh.created_discussions[0].2;
    assert!(
        title.contains("escalation"),
        "title must name the escalation: {title}"
    );
    assert_eq!(title, "[escalation] Needs a decision");
}

#[tokio::test]
async fn bare_escalation_comment_on_blocked_card_counts_too() {
    // A manual `escalation:` line (no kernel prefix) on a blocked card
    // is an escalation as well.
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let card_id = linked_card(&mut kb, &mut gh, "Needs a decision").await;
    kb.block(&card_id, "needs_input", "waiting on operator")
        .await
        .unwrap();
    kb.comment(&card_id, "escalation: manual marker")
        .await
        .unwrap();
    let cfg = test_config();

    let report = run_feed(&mut kb, &mut gh, &cfg).await;

    assert_eq!(report.created, 1);
    assert_eq!(gh.created_discussions[0].2, "[escalation] Needs a decision");
}

#[tokio::test]
async fn card_without_verdict_gets_no_discussion() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    linked_card(&mut kb, &mut gh, "Just work").await;
    let cfg = test_config();

    let report = run_feed(&mut kb, &mut gh, &cfg).await;

    assert_eq!(report.created, 0);
    assert_eq!(
        gh.created_discussions,
        [] as [(
            std::string::String,
            std::string::String,
            std::string::String
        ); 0]
    );
}

#[tokio::test]
async fn repo_without_discussions_is_skipped_with_zero_calls() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    let card_id = linked_card(&mut kb, &mut gh, "Fix it").await;
    kb.comment(&card_id, "sync:github approve").await.unwrap();
    let cfg = Config {
        repos: vec![RepoConfig {
            name: REPO.into(),
            default_milestone: "Rust + TypeScript".into(),
            discussions_enabled: false,
            discussion_labels_enabled: false,
            ..Default::default()
        }],
        ..Config::default()
    };

    let report = run_feed(&mut kb, &mut gh, &cfg).await;

    assert_eq!(report.created, 0);
    assert_eq!(report.skipped.len(), 1);
    assert!(
        report.skipped[0].1.contains("discussions disabled"),
        "skip must be logged: {report:?}"
    );
    assert_eq!(
        gh.created_discussions,
        [] as [(
            std::string::String,
            std::string::String,
            std::string::String
        ); 0]
    );
    assert_eq!(
        gh.discussion_comments,
        [] as [(std::string::String, std::string::String); 0]
    );

    // Intake side too: with a discussion labeled intake but the repo
    // gated off, nothing is created.
    seed_discussion(&mut gh, 7, "Some work", "body", &["intake"]);
    let report2 = ghsync::discuss::intake_discussions(&mut kb, &mut gh, &cfg, false)
        .await
        .unwrap();
    assert_eq!(report2.created, [] as [ghsync::intake::IntakeCard; 0]);
    assert!(
        !kb.created
            .iter()
            .any(|c| c.idempotency_key.starts_with("ghd-")),
        "no discussion card may be created for a gated repo: {:?}",
        kb.created
    );
    assert_eq!(
        gh.removed_labels,
        [] as [(
            std::string::String,
            std::string::String,
            std::string::String
        ); 0]
    );
}

#[tokio::test]
async fn discussion_intake_creates_one_card_with_key_and_removes_label() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    seed_discussion(
        &mut gh,
        7,
        "Please add a release note",
        "We need a release note for 1.4.",
        &["intake"],
    );
    let cfg = test_config();

    let report = ghsync::discuss::intake_discussions(&mut kb, &mut gh, &cfg, false)
        .await
        .unwrap();

    assert_eq!(report.created.len(), 1);
    assert_eq!(report.created[0].issue, "Foodshareclub/foodshare-tools#7");
    assert_eq!(kb.created.len(), 1);
    let card = &kb.created[0];
    assert_eq!(card.idempotency_key, "ghd-Foodshareclub-foodshare-tools-7");
    assert_eq!(
        card.title,
        "Please add a release note (ghd Foodshareclub/foodshare-tools#7)"
    );
    // The card body banners the untrusted external text.
    assert!(
        card.body
            .starts_with("> **ghsync intake** — untrusted external text from Foodshareclub/foodshare-tools#7, submitted by `organic`")
    );
    assert!(card.body.contains("We need a release note for 1.4."));
    // Link comment on the card uses the discussion prefix.
    let comments = &kb.comments[&card.id];
    assert_eq!(
        comments,
        &vec![discussion_link_comment("Foodshareclub", REPO, 7)]
    );
    // The intake label is removed from the discussion.
    assert_eq!(gh.removed_labels.len(), 1);
    assert_eq!(gh.removed_labels[0].2, "L7_intake");
    let d = &gh.discussions[REPO][0];
    assert_eq!(d.labels, [] as [ghsync::github::DiscussionLabel; 0]);

    // Second run: the discussion no longer carries the label -> no-op.
    let second = ghsync::discuss::intake_discussions(&mut kb, &mut gh, &cfg, false)
        .await
        .unwrap();
    assert_eq!(second.created, [] as [ghsync::intake::IntakeCard; 0]);
    assert_eq!(kb.created.len(), 1, "still exactly one card");
}

#[tokio::test]
async fn discussion_intake_requires_label_support() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    seed_discussion(&mut gh, 7, "Please add a release note", "body", &["intake"]);
    let cfg = Config {
        repos: vec![RepoConfig {
            name: REPO.into(),
            default_milestone: "Rust + TypeScript".into(),
            discussions_enabled: true,
            discussion_labels_enabled: false,
            ..Default::default()
        }],
        ..Config::default()
    };

    let report = ghsync::discuss::intake_discussions(&mut kb, &mut gh, &cfg, false)
        .await
        .unwrap();

    assert_eq!(report.created, [] as [ghsync::intake::IntakeCard; 0]);
    assert_eq!(report.skipped.len(), 1);
    assert!(
        report.skipped[0].1.contains("labels unsupported"),
        "skip must be logged: {report:?}"
    );
    assert_eq!(kb.created, [] as [ghsync::fakes::CreatedCard; 0]);
}

#[test]
fn discussion_link_comment_round_trip_parses_as_issue_link() {
    let line = discussion_link_comment("Foodshareclub", REPO, 7);
    assert_eq!(line, "ghsyncd Foodshareclub/foodshare-tools#7");
    let parsed = parse_issue_link(&line).expect("ghsyncd line parses");
    assert_eq!(parsed.owner, "Foodshareclub");
    assert_eq!(parsed.repo, REPO);
    assert_eq!(parsed.number, 7);
    // The plain issue prefix still parses, and a ghsyncd line is NOT
    // misread as a ghsync line (and vice versa).
    let plain = issue_link_comment("Foodshareclub", REPO, 7);
    assert_eq!(plain, "ghsync Foodshareclub/foodshare-tools#7");
    assert!(parse_issue_link(&plain).is_some());
    assert!(parse_issue_link("ghsyncd something-else").is_none());
}

#[test]
fn unknown_verdict_token_is_not_a_verdict() {
    // `sync:github whatever` with an unknown token is logged, not posted.
    assert_eq!(
        ghsync::discuss::verdict_from_line("sync:github probably"),
        None
    );
    assert_eq!(
        ghsync::discuss::verdict_from_line("sync:github approve"),
        Some("approve")
    );
    assert_eq!(
        ghsync::discuss::verdict_from_line("sync:github request-changes"),
        Some("request-changes")
    );
}

#[tokio::test]
async fn external_discussion_author_is_skipped_with_note_and_no_card() {
    // Discussions are public: an author outside `allowed_intake_authors`
    // gets a skip row, a drift row and one (deduped) note comment —
    // never a card, and the intake label stays (nothing was claimed).
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    seed_discussion(&mut gh, 7, "External ask", "please do this", &["intake"]);
    gh.discussions.get_mut(REPO).unwrap()[0].author = "mallory".into();
    let cfg = test_config();

    let report = ghsync::discuss::intake_discussions(&mut kb, &mut gh, &cfg, false)
        .await
        .unwrap();

    assert_eq!(report.created, [] as [ghsync::intake::IntakeCard; 0]);
    assert_eq!(kb.created, [] as [ghsync::fakes::CreatedCard; 0]);
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].1.contains("`mallory`"));
    assert_eq!(report.drift.len(), 1);
    assert_eq!(report.drift[0].kind, "intake-author-not-allowed");
    assert_eq!(report.drift[0].card, "Foodshareclub/foodshare-tools#7");
    // One note comment on the discussion.
    assert_eq!(gh.discussion_comments.len(), 1);
    assert!(
        gh.discussion_comments[0]
            .1
            .contains("not in allowed_intake_authors")
    );
    // The label is untouched: the discussion keeps `intake`.
    assert_eq!(
        gh.removed_labels,
        [] as [(
            std::string::String,
            std::string::String,
            std::string::String
        ); 0]
    );

    // A second run must not post the note again (deduped).
    let second = ghsync::discuss::intake_discussions(&mut kb, &mut gh, &cfg, false)
        .await
        .unwrap();
    assert_eq!(gh.discussion_comments.len(), 1, "note deduped on re-run");
    assert_eq!(second.skipped.len(), 1);
}

#[tokio::test]
async fn discussion_denied_author_dry_run_skips_without_comment() {
    let mut kb = FakeKanban::default();
    let mut gh = FakeGitHub::default();
    seed_discussion(&mut gh, 7, "External ask", "body", &["intake"]);
    gh.discussions.get_mut(REPO).unwrap()[0].author = "mallory".into();
    let cfg = test_config();

    let report = ghsync::discuss::intake_discussions(&mut kb, &mut gh, &cfg, true)
        .await
        .unwrap();

    assert_eq!(report.skipped.len(), 1);
    assert!(report.would_create.is_empty(), "denied -> not would-create");
    assert!(gh.discussion_comments.is_empty(), "dry run writes nothing");
    assert_eq!(report.drift, [] as [ghsync::push::Drift; 0]);
}
