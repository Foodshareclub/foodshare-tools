//! In-memory kanban board.

#![allow(clippy::unused_async_trait_impl)]

use std::collections::HashMap;

use crate::kanban::{Card, CardView, Kanban, KanbanError, links_from_comments};

/// In-memory kanban board.
#[derive(Default)]
pub struct FakeKanban {
    /// Data structure.
    pub cards: Vec<Card>,
    /// Data structure.
    pub comments: HashMap<String, Vec<String>>,
    /// Recorded `create` calls, in order.
    pub created: Vec<CreatedCard>,
    /// Recorded `block` calls: (`task_id`, kind, reason).
    pub blocked: Vec<(String, String, String)>,
    /// Recorded `unblock` calls: (`task_id`, reason).
    pub unblocked: Vec<(String, String)>,
    /// Recorded `complete` calls: (`task_id`, summary).
    pub completed: Vec<(String, String)>,
    /// Cards whose `block` is refused (the kernel rejects an invalid
    /// block): `block` returns Err for these.
    pub block_fails: std::collections::BTreeSet<String>,
    /// Cards whose `unblock` is refused: `unblock` returns Err for
    /// these.
    pub unblock_fails: std::collections::BTreeSet<String>,
    next_id: u32,
}

/// A recorded card creation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedCard {
    /// Data structure.
    pub id: String,
    /// Data structure.
    pub title: String,
    /// Data structure.
    pub body: String,
    /// Data structure.
    pub assignee: String,
    /// Data structure.
    pub idempotency_key: String,
    /// Data structure.
    pub initial_status: String,
}

impl FakeKanban {
    fn find_mut(&mut self, task_id: &str) -> Option<&mut Card> {
        self.cards.iter_mut().find(|c| c.id == task_id)
    }
}

impl Kanban for FakeKanban {
    async fn list(&mut self) -> Result<Vec<Card>, KanbanError> {
        Ok(self.cards.clone())
    }

    async fn show(&mut self, task_id: &str) -> Result<CardView, KanbanError> {
        let card = self
            .cards
            .iter()
            .find(|c| c.id == task_id)
            .ok_or_else(|| KanbanError::NotFound(task_id.to_string(), "fake".to_string()))?;
        let comments = self.comments.get(task_id).cloned().unwrap_or_default();
        let mut card = card.clone();
        card.links = links_from_comments(&comments);
        Ok(CardView {
            card,
            comments,
            children: vec![],
            latest_summary: None,
        })
    }

    async fn create(
        &mut self,
        title: &str,
        body: &str,
        assignee: &str,
        idempotency_key: &str,
        initial_status: &str,
    ) -> Result<Card, KanbanError> {
        // Idempotency: a second create with the same key returns the
        // existing card.
        if let Some(existing) = self
            .created
            .iter()
            .find(|c| c.idempotency_key == idempotency_key)
        {
            return Ok(self
                .cards
                .iter()
                .find(|c| c.id == existing.id)
                .cloned()
                .unwrap_or_default());
        }
        self.next_id += 1;
        let card = Card {
            id: format!("t_fake{:04}", self.next_id),
            title: title.to_string(),
            body: body.to_string(),
            assignee: Some(assignee.to_string()),
            status: initial_status.to_string(),
            priority: 0,
            completion_contract: None,
            links: vec![],
            labels: vec![],
        };
        self.created.push(CreatedCard {
            id: card.id.clone(),
            title: card.title.clone(),
            body: card.body.clone(),
            assignee: assignee.to_string(),
            idempotency_key: idempotency_key.to_string(),
            initial_status: initial_status.to_string(),
        });
        self.cards.push(card.clone());
        Ok(card)
    }

    async fn comment(&mut self, task_id: &str, text: &str) -> Result<(), KanbanError> {
        if self.find_mut(task_id).is_none() {
            return Err(KanbanError::NotFound(
                task_id.to_string(),
                "fake".to_string(),
            ));
        }
        self.comments
            .entry(task_id.to_string())
            .or_default()
            .push(text.to_string());
        Ok(())
    }

    async fn block(&mut self, task_id: &str, kind: &str, reason: &str) -> Result<(), KanbanError> {
        if self.block_fails.contains(task_id) {
            return Err(KanbanError::Command {
                cmd: "block".into(),
                code: 1,
                stderr: format!("simulated kernel refusal for {task_id}"),
            });
        }
        let card = self
            .find_mut(task_id)
            .ok_or_else(|| KanbanError::NotFound(task_id.to_string(), "fake".to_string()))?;
        card.status = "blocked".into();
        // The kernel records the block reason as a `BLOCKED: <reason>`
        // comment (hermes_cli/kanban.py `_commented`); the fake mirrors
        // that exact form, because push's unblock detection and the
        // feed's escalation detection read comments back.
        self.comments
            .entry(task_id.to_string())
            .or_default()
            .push(format!("BLOCKED: {reason}"));
        self.blocked
            .push((task_id.to_string(), kind.to_string(), reason.to_string()));
        Ok(())
    }

    async fn unblock(&mut self, task_id: &str, reason: &str) -> Result<(), KanbanError> {
        if self.unblock_fails.contains(task_id) {
            return Err(KanbanError::Command {
                cmd: "unblock".into(),
                code: 1,
                stderr: format!("simulated kernel refusal for {task_id}"),
            });
        }
        let card = self
            .find_mut(task_id)
            .ok_or_else(|| KanbanError::NotFound(task_id.to_string(), "fake".to_string()))?;
        card.status = "ready".into();
        // Kernel parity: an unblock is recorded as an `UNBLOCK: <reason>`
        // comment.
        self.comments
            .entry(task_id.to_string())
            .or_default()
            .push(format!("UNBLOCK: {reason}"));
        self.unblocked
            .push((task_id.to_string(), reason.to_string()));
        Ok(())
    }

    async fn complete(&mut self, task_id: &str, summary: &str) -> Result<(), KanbanError> {
        let card = self
            .find_mut(task_id)
            .ok_or_else(|| KanbanError::NotFound(task_id.to_string(), "fake".to_string()))?;
        card.status = "done".into();
        self.completed
            .push((task_id.to_string(), summary.to_string()));
        Ok(())
    }
}
