//! Enterprise-grade error handling with context and recovery suggestions
//!
//! This module provides structured error types with:
//! - Detailed error context
//! - Recovery suggestions
//! - Error codes for programmatic handling
//! - Serializable error reports
//!
//! Layout:
//! - [`code`] — the [`ErrorCode`] enum, its numeric codes and categories.
//! - [`error`] — the [`Error`] type and its impls.
//! - [`exit_codes`] — the process exit codes a CLI maps errors onto.
//! - [`report`] — the serializable [`ErrorReport`], the [`Result`] alias,
//!   the `exit_code_of` helper, the `From` impls and the `ResultExt` trait.
//!
//! This file is the facade: it re-exports everything the old single-module
//! file exposed so `crate::error::{...}` keeps working unchanged.

mod code;
// The inner `error` module holds the `Error` type; the file is the facade
// the rest of the crate imports from, so the name repeats on purpose.
#[allow(clippy::module_inception)]
mod error;
pub mod exit_codes;
mod report;
#[cfg(test)]
mod tests;

pub use code::ErrorCode;
pub use error::Error;
pub use report::{ErrorReport, Result, ResultExt, exit_code_of};
