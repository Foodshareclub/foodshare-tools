//! Localization endpoints (consolidated translation service)
//!
//! Maps to the `/localization` Edge Function which provides:
//! - UI string bundles
//! - Delta sync for translations
//! - Dynamic content translation via LLM
//! - Batch translation operations
//! - Translation auditing
//!
//! This file is the facade: it re-exports everything the old
//! single-module file exposed so `endpoints::localization::{...}` keeps
//! working unchanged.

mod api;
#[cfg(test)]
mod tests;
mod types;

pub use api::LocalizationApi;
pub use types::*;
