//! In-memory fakes for the two seams.
//!
//! `FakeKanban` and `FakeGitHub` stand in for the real clients in every
//! unit and integration test up to the live E2E. They mirror the real
//! behaviour: status transitions on the kanban side, numbering and
//! state on the GitHub side, and recording of every mutation so tests
//! can assert exactly what would have been sent.
//!
//! This file is the facade: it re-exports everything the old
//! single-module file exposed so `crate::fakes::{...}` keeps working
//! unchanged.

mod github;
mod kanban;
mod keys;

pub use github::FakeGitHub;
pub use kanban::{CreatedCard, FakeKanban};
