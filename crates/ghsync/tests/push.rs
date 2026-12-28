//! T5 — push part 1: link-or-create issues, milestones, state gestures.
//!
//! Kanban is the single source of state: push derives everything from the
//! board and only writes the GitHub side. All tests run against the
//! in-memory fakes — no network, no live GitHub.

use ghsync::config::{Config, RepoConfig, card_link_comment, issue_link_comment, labels_for};
use ghsync::fakes::{FakeGitHub, FakeKanban};
use ghsync::github::GitHub;
use ghsync::kanban::{CardView, Kanban};
use ghsync::link::resolve_links_views;
use ghsync::push::{FOOTER_NOTE, PushReport, push_issues};

/// The exact reason push blocks a card when a human closes its issue.
const CLOSED_REASON: &str = "issue closed on GitHub (ghsync)";
/// The exact reason push unblocks a card when the issue is reopened.
const REOPEN_REASON: &str = "issue reopened on GitHub (ghsync)";

fn test_config() -> Config {
    Config {
        repos: vec![
            RepoConfig {
                name: "foodshare-app".into(),
                default_milestone: "Next.js 16 + Bun 1.4.4".into(),
                ..Default::default()
            },
            RepoConfig {
                name: "foodshare-tools".into(),
                default_milestone: "Rust + TypeScript".into(),
                ..Default::default()
            },
        ],
        ..Config::default()
    }
}

async fn card_views(kb: &mut FakeKanban) -> Vec<CardView> {
    let cards = kb.list().await.unwrap();
    let mut views = Vec::new();
    for c in &cards {
        views.push(kb.show(&c.id).await.unwrap());
    }
    views
}

async fn run(kb: &mut FakeKanban, gh: &mut FakeGitHub, cfg: &Config, dry: bool) -> PushReport {
    let views = card_views(kb).await;
    let repos: Vec<String> = cfg.repos.iter().map(|r| r.name.clone()).collect();
    let links = resolve_links_views(gh, &cfg.board, &cfg.org, &repos, &views)
        .await
        .unwrap();
    push_issues(kb, gh, cfg, &views, &links, dry).await.unwrap()
}

/// Pre-link a card to a brand-new issue the way a previous push would have
/// left it: footer in the issue body, link comment on the card.
async fn prelink(kb: &mut FakeKanban, gh: &mut FakeGitHub, card_id: &str, repo: &str) -> u32 {
    let footer = card_link_comment("foodshare", card_id);
    let issue = gh
        .create_issue(
            repo,
            "Linked card",
            &format!("body\n\n---\n{footer}"),
            &labels_for(repo),
        )
        .await
        .unwrap();
    kb.comment(
        card_id,
        &issue_link_comment("Foodshareclub", repo, issue.number),
    )
    .await
    .unwrap();
    issue.number
}

mod create_and_idempotent;
mod drift;
mod restoration;
mod skip_done;
mod state_gestures;
