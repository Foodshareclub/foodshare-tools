//! Running a step and streaming its output.
//!
//! A step is one command in one directory. The runner spawns it, streams
//! stdout and stderr line by line to a channel, and reports how it ended.
//!
//! Layout:
//! - [`outcomes`] — [`StepOutcome`] and [`CommandOutcome`].
//! - [`timeout`] — the step timeout: the default, the environment
//!   override and the parser.
//! - [`exec`] — the command runner: spawning, streaming, cancellation
//!   and the retry back-off.
//!
//! This file is the facade: it re-exports everything the old
//! single-module file exposed so `crate::runner::{...}` keeps working
//! unchanged.

mod exec;
#[cfg(test)]
mod tests;
mod outcomes;
mod timeout;

pub use crate::state::{LogLine, Stream};
pub use exec::{backoff, run_command, run_step, run_step_with_timeout};
pub use outcomes::{CommandOutcome, StepOutcome};
pub use timeout::{DEFAULT_STEP_TIMEOUT, STEP_TIMEOUT_ENV, parse_step_timeout, step_timeout};
