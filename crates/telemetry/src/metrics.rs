//! Metric collection, backed by a Prometheus registry.
//!
//! The registry is the single source of truth for every metric the tools
//! record. Values are exposed two ways:
//!
//! - [`Telemetry::render_prometheus`] — the Prometheus text exposition
//!   format, for scraping.
//! - [`Telemetry::export_json`] — a JSON snapshot, for the status endpoint
//!   and for tests.
//!
//! Metric names are chosen at the call site, so they are sanitised to the
//! character set Prometheus accepts before they reach the registry.
//!
//! Layout:
//! - [`types`] — metric names, bucket boundaries, the shared [`Entry`]
//!   enum and the [`HistogramStats`] summary type.
//! - [`stats`] — the `sanitize`, help-string and histogram-statistics
//!   helpers.
//! - [`telemetry`] — the [`Telemetry`] registry API.
//!
//! This file is the facade: it re-exports everything the old single-module
//! file exposed so `crate::metrics::{...}` keeps working unchanged.

mod stats;
mod telemetry;
#[cfg(test)]
mod tests;
mod types;

pub use telemetry::Telemetry;
pub use types::{
    HTTP_DURATION_BUCKETS, HTTP_DURATION_METRIC, HTTP_REQUESTS_METRIC, HistogramStats,
    UPTIME_METRIC,
};
