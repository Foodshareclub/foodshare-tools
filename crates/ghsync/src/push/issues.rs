//! Push (part 1): card → issue projection.
//!
//! Kanban is the single source of state. For each card in `triage..done`
//! (archived and unlinked done cards are skipped):
//!
//! * **unlinked** → create the issue (card body + link footer, the ghsync
//!   labels, the repo's default milestone) and post the stateless link
//!   comment on the card;
//! * **linked** → ensure the footer is present in the issue body (a
//!   stripped footer is re-appended + a note comment), normalize the
//!   labels, enforce the repo's default milestone, and apply the state
//!   gestures:
//!   - card done + issue open → close the issue;
//!   - card active + issue closed → block the card (a human closed it);
//!   - a card blocked for that reason + issue reopened → unblock.
//!
//! A dry run records what would happen and writes nothing.

use anyhow::Result;

use super::report::{Drift, Gesture, PushReport};
use crate::config::{Config, LinkKind, Status, card_link_comment, issue_link_comment, labels_for};
use crate::github::{GitHub, Milestone};
use crate::kanban::{CardView, Kanban};
use crate::link::{LinkMap, card_repo};

/// The exact reason push blocks a card when a human closes its issue.
pub const CLOSED_REASON: &str = "issue closed on GitHub (ghsync)";
/// The exact reason push unblocks a card when the issue is reopened.
pub const REOPEN_REASON: &str = "issue reopened on GitHub (ghsync)";
/// The note comment posted when a stripped footer is re-appended.
pub const FOOTER_NOTE: &str = "ghsync: re-appended kanban footer";

#[allow(clippy::missing_panics_doc)]
#[allow(clippy::too_many_lines)]
/// Run one push over the given card views. See the module docs.
///
/// # Errors
///
/// Returns an error when a GitHub request fails or the response cannot be decoded.
pub async fn push_issues(
    kb: &mut impl Kanban,
    gh: &mut impl GitHub,
    cfg: &Config,
    views: &[CardView],
    links: &LinkMap,
    dry_run: bool,
) -> Result<PushReport> {
    let repos: Vec<String> = cfg.repos.iter().map(|r| r.name.clone()).collect();
    let mut report = PushReport::default();

    // Deterministic order: by card id.
    let mut sorted: Vec<&CardView> = views.iter().collect();
    sorted.sort_by(|a, b| a.card.id.cmp(&b.card.id));

    for view in sorted {
        let card = &view.card;
        let Some(status) = Status::from_kanban(&card.status) else {
            report
                .skipped
                .push((card.id.clone(), "unknown-status".into()));
            report.drift.push(Drift {
                card: card.id.clone(),
                kind: "unknown-status".into(),
                detail: card.status.clone(),
            });
            continue;
        };
        if status == Status::Archived {
            report.skipped.push((card.id.clone(), "archived".into()));
            continue;
        }
        let Some(repo_name) = card_repo(card, &repos) else {
            report
                .skipped
                .push((card.id.clone(), "unknown-repo".into()));
            report.drift.push(Drift {
                card: card.id.clone(),
                kind: "unknown-repo".into(),
                detail: card.body.clone(),
            });
            continue;
        };
        // card_repo only returns configured repos.
        let repo_cfg = cfg.repo(repo_name).expect("configured repo");
        let footer = card_link_comment(&cfg.board, &card.id);

        match links.issue_for_card(&card.id).cloned() {
            None if status == Status::Done => {
                report
                    .skipped
                    .push((card.id.clone(), "done-unlinked".into()));
                continue;
            }
            None => {
                if dry_run {
                    report.would_create.push(card.id.clone());
                    continue;
                }
                let body = if card.body.trim().is_empty() {
                    format!("---\n{footer}")
                } else {
                    format!("{}\n\n---\n{}", card.body.trim_end(), footer)
                };
                let issue = gh
                    .create_issue(repo_name, &card.title, &body, &labels_for(repo_name))
                    .await?;
                let m = ensure_milestone(gh, repo_name, &repo_cfg.default_milestone).await?;
                gh.set_milestone(repo_name, issue.number, m.number).await?;
                kb.comment(
                    &card.id,
                    &issue_link_comment(&cfg.org, repo_name, issue.number),
                )
                .await?;
                report.created.push(card.id.clone());
            }
            Some(linked) => {
                // A discussion link: the card's GitHub side is the discussion
                // itself — no issue to project, verify, or gesture on.
                if linked.kind == LinkKind::Discussion {
                    report.verified.push(card.id.clone());
                    continue;
                }
                // The link is authoritative about which repo the issue
                // lives in (the card's `Repo:` line is only a routing
                // hint). Operating it in any other repo would look up a
                // different number space for the same number (the B-1
                // class of wrong-object writes).
                let Some(issue_repo_cfg) = cfg.repo(&linked.repo) else {
                    report
                        .skipped
                        .push((card.id.clone(), "link-repo-unmanaged".into()));
                    report.drift.push(Drift {
                        card: card.id.clone(),
                        kind: "link-repo-unmanaged".into(),
                        detail: linked.key(),
                    });
                    continue;
                };
                let Ok(issue) = gh.get_issue(&linked.repo, linked.number).await else {
                    report
                        .skipped
                        .push((card.id.clone(), "issue-missing".into()));
                    report.drift.push(Drift {
                        card: card.id.clone(),
                        kind: "issue-missing".into(),
                        detail: linked.key(),
                    });
                    continue;
                };

                // 1. The footer must live in the body.
                if !issue.body.lines().any(|l| l.trim() == footer) {
                    if dry_run {
                        report.drift.push(Drift {
                            card: card.id.clone(),
                            kind: "footer-restored".into(),
                            detail: format!("dry-run: footer missing ({})", linked.key()),
                        });
                    } else {
                        gh.set_issue_body(
                            &linked.repo,
                            issue.number,
                            &format!("{}\n\n---\n{}", issue.body.trim_end(), footer),
                        )
                        .await?;
                        gh.comment(&linked.repo, issue.number, FOOTER_NOTE).await?;
                        report.drift.push(Drift {
                            card: card.id.clone(),
                            kind: "footer-restored".into(),
                            detail: linked.key(),
                        });
                    }
                }

                // 2. Normalize labels to the ghsync set for the repo.
                let labels = labels_for(&linked.repo);
                if issue.labels != labels && !dry_run {
                    gh.set_labels(&linked.repo, issue.number, &labels).await?;
                }

                // 3. Enforce the repo's default milestone.
                if issue.milestone.as_deref() != Some(issue_repo_cfg.default_milestone.as_str())
                    && !dry_run
                {
                    let m = ensure_milestone(gh, &linked.repo, &issue_repo_cfg.default_milestone)
                        .await?;
                    gh.set_milestone(&linked.repo, issue.number, m.number)
                        .await?;
                }

                // 4. State gestures.
                let closed = issue.state == "closed";
                let blocked_here = card.status == "blocked"
                    && view.comments.iter().any(|c| c.contains(CLOSED_REASON));
                match (status, closed) {
                    (Status::Done, false) => {
                        if !dry_run {
                            gh.close_issue(&linked.repo, issue.number).await?;
                        }
                        report.gestures.push(Gesture {
                            card: card.id.clone(),
                            action: "close".into(),
                            detail: linked.key(),
                        });
                    }
                    (
                        Status::Todo
                        | Status::Triage
                        | Status::Ready
                        | Status::Running
                        | Status::Review
                        | Status::Blocked
                        | Status::Scheduled,
                        true,
                    ) if !blocked_here => {
                        // A human closed the issue; that is the sanctioned
                        // gesture for "this work is on hold". A refused
                        // gesture (the kernel rejects a block it considers
                        // invalid, e.g. the card is already blocked) is a
                        // drift row — one bad card must not abort the whole
                        // multi-repo push.
                        if !dry_run
                            && let Err(e) = kb.block(&card.id, "dependency", CLOSED_REASON).await
                        {
                            report.drift.push(Drift {
                                card: card.id.clone(),
                                kind: "gesture-refused".into(),
                                detail: format!("block refused: {e}"),
                            });
                            continue;
                        }
                        report.gestures.push(Gesture {
                            card: card.id.clone(),
                            action: "block".into(),
                            detail: CLOSED_REASON.into(),
                        });
                        report.drift.push(Drift {
                            card: card.id.clone(),
                            kind: "issue-closed-by-human".into(),
                            detail: linked.key(),
                        });
                    }
                    (_, false) if blocked_here => {
                        if !dry_run && let Err(e) = kb.unblock(&card.id, REOPEN_REASON).await {
                            report.drift.push(Drift {
                                card: card.id.clone(),
                                kind: "gesture-refused".into(),
                                detail: format!("unblock refused: {e}"),
                            });
                            continue;
                        }
                        report.gestures.push(Gesture {
                            card: card.id.clone(),
                            action: "unblock".into(),
                            detail: REOPEN_REASON.into(),
                        });
                    }
                    _ => {}
                }
                report.verified.push(card.id.clone());
            }
        }
    }
    Ok(report)
}

/// Find the milestone `title` in `repo`, creating it if absent.
async fn ensure_milestone(gh: &mut impl GitHub, repo: &str, title: &str) -> Result<Milestone> {
    if let Some(m) = gh
        .list_milestones(repo)
        .await?
        .into_iter()
        .find(|m| m.title == title)
    {
        return Ok(m);
    }
    Ok(gh.create_milestone(repo, title).await?)
}
