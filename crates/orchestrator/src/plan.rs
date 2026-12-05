//! The verification plan.
//!
//! A plan is an ordered list of phases. Each phase holds one or more
//! *groups* of steps, and the steps in a group run at the same time. The
//! shape mirrors the order the Bun orchestrator used, so the sequence a
//! developer sees does not change when the plan moves to Rust.
//!
//! Every step belongs to exactly one domain. A phase may mix domains —
//! the web type check and the backend tests run together — and the state
//! of each domain is still tracked separately.
//!
//! Layout:
//! - [`config`] — the options, the TOML-backed configuration and the data
//!   types it describes.
//! - [`phase`] — the [`Phase`] struct.
//! - [`builder`] — the [`Plan`] struct and its builders.
//!
//! This file is the facade: it re-exports everything the old
//! single-module file exposed so `crate::plan::{...}` keeps working
//! unchanged.

mod builder;
mod config;
#[cfg(test)]
mod tests;
mod phase;

pub use builder::Plan;
pub use config::{CONFIG_FILE, DomainConfig, Options, PlanConfig, StepConfig};
pub use phase::Phase;
