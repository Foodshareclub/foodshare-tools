//! The full workspace verification.
//!
//! This is the cross-repository check: the toolchain policy in every
//! repository, the disk, the Rust workspace, the web build, the mobile
//! smoke tests and the backend edge function tests. It is a different
//! shape from the orchestrator's domain plan — it reaches into every
//! repository, and it runs the mobile *smoke* suite rather than the
//! mobile domain — so it is a plan of its own.
//!
//! Layout:
//! - [`types`] — the [`Stage`], [`StageOutcome`] and [`VerifyReport`].
//! - [`verifier`] — the [`Verifier`] and its stage helpers.
//!
//! This file is the facade: it re-exports everything the old
//! single-module file exposed so `crate::verify::{...}` keeps working
//! unchanged.

mod types;
mod verifier;

pub use types::{Stage, StageOutcome, VerifyReport};
pub use verifier::Verifier;
