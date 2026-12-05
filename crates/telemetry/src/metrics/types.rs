//! Metric names, bucket boundaries and the shared data shapes.

use prometheus::{Histogram, IntCounter, IntGauge};
use serde::Serialize;

/// Bucket boundaries, in milliseconds, for duration histograms.
///
/// The Prometheus defaults assume seconds; the tools measure in
/// milliseconds, so the buckets are chosen for that unit.
pub(crate) const DURATION_BUCKETS_MS: &[f64] = &[
    1.0, 5.0, 10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0,
];

/// A metric registered in the registry.
pub(crate) enum Entry {
    /// A monotonically increasing counter.
    Counter(IntCounter),
    /// A value that can move in either direction.
    Gauge(IntGauge),
    /// A distribution of observations.
    Histogram(Histogram),
}

/// Summary statistics for a histogram.
#[derive(Debug, Clone, Serialize)]
pub struct HistogramStats {
    /// Number of observations recorded.
    pub count: u64,
    /// Lower bound of the lowest populated bucket.
    pub min: f64,
    /// Upper bound of the highest populated bucket.
    pub max: f64,
    /// Arithmetic mean of the observations.
    pub mean: f64,
    /// 50th percentile, interpolated within its bucket.
    pub p50: f64,
    /// 95th percentile, interpolated within its bucket.
    pub p95: f64,
    /// 99th percentile, interpolated within its bucket.
    pub p99: f64,
}

/// The name of the gauge that always reports the process uptime.
pub const UPTIME_METRIC: &str = "foodshare_service_uptime_seconds";

/// The name of the counter that counts HTTP requests.
pub const HTTP_REQUESTS_METRIC: &str = "foodshare_http_requests_total";

/// The name of the histogram that measures HTTP request duration.
pub const HTTP_DURATION_METRIC: &str = "foodshare_http_request_duration_seconds";

/// The buckets for HTTP request duration, in seconds.
pub const HTTP_DURATION_BUCKETS: &[f64] = &[
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0, 300.0,
];
