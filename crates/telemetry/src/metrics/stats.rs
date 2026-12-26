//! Helpers: metric-name sanitizing, help strings and histogram statistics.
// Display and statistic code converts small counts and byte sizes to
// floating point for human-readable output; the precision limits of f64
// do not matter at these sizes.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use prometheus::Histogram;
use prometheus::core::Collector;

use super::types::HistogramStats;

/// Replace every character Prometheus does not accept in a metric name.
///
/// Prometheus allows `[a-zA-Z_:]` followed by `[a-zA-Z0-9_:]*`. Anything
/// else becomes an underscore, so a caller can pass a human-readable name
/// and still get a valid metric.
pub(super) fn sanitize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for (index, ch) in name.chars().enumerate() {
        let valid = if index == 0 {
            ch.is_ascii_alphabetic() || ch == '_' || ch == ':'
        } else {
            ch.is_ascii_alphanumeric() || ch == '_' || ch == ':'
        };
        out.push(if valid { ch } else { '_' });
    }
    if out.is_empty() {
        out.push('_');
    }
    out
}

pub(super) fn counter_help() -> String {
    "Foodshare tools counter".to_string()
}

pub(super) fn gauge_help() -> String {
    "Foodshare tools gauge".to_string()
}

pub(super) fn histogram_help() -> String {
    "Foodshare tools histogram".to_string()
}

/// Summarise a histogram from its bucket distribution.
///
/// The percentiles are interpolated within their bucket, the same way
/// Prometheus' own `histogram_quantile` does. The bounds are the edges of
/// the outermost populated buckets, so `min` and `max` are bounds rather
/// than exact observations.
pub(super) fn histogram_stats(histogram: &Histogram) -> HistogramStats {
    let collected = histogram.collect();
    let Some(proto) = collected
        .first()
        .and_then(|family| family.get_metric().first())
        .map(prometheus::proto::Metric::get_histogram)
    else {
        return HistogramStats {
            count: 0,
            min: 0.0,
            max: 0.0,
            mean: 0.0,
            p50: 0.0,
            p95: 0.0,
            p99: 0.0,
        };
    };

    let count = proto.get_sample_count();
    let sum = proto.get_sample_sum();
    let mean = if count == 0 { 0.0 } else { sum / count as f64 };

    // Cumulative bucket counts, ascending by upper bound.
    let buckets: Vec<(f64, u64)> = proto
        .get_bucket()
        .iter()
        .map(|b| (b.upper_bound(), b.cumulative_count()))
        .collect();

    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut previous_cumulative = 0;
    let mut previous_bound = 0.0;
    for (upper_bound, cumulative) in &buckets {
        if *cumulative > previous_cumulative {
            if min.is_infinite() {
                min = previous_bound;
            }
            max = *upper_bound;
        }
        previous_cumulative = *cumulative;
        previous_bound = *upper_bound;
    }
    if min.is_infinite() {
        min = 0.0;
    }
    if max.is_infinite() {
        max = 0.0;
    }

    HistogramStats {
        count,
        min,
        max,
        mean,
        p50: quantile(&buckets, count, 0.50),
        p95: quantile(&buckets, count, 0.95),
        p99: quantile(&buckets, count, 0.99),
    }
}

/// The `q` quantile of a bucket distribution, interpolated within its
/// bucket.
///
/// Mirrors Prometheus' `histogram_quantile`: the target rank is
/// `q * count`, the bucket that contains it is found, and the value is
/// interpolated between that bucket's upper bound and the previous one.
pub(super) fn quantile(buckets: &[(f64, u64)], count: u64, q: f64) -> f64 {
    if count == 0 || buckets.is_empty() {
        return 0.0;
    }
    let rank = q * count as f64;
    let mut previous_bound = 0.0;
    let mut previous_cumulative = 0;
    for (upper_bound, cumulative) in buckets {
        if *cumulative as f64 >= rank {
            let span = *cumulative as f64 - previous_cumulative as f64;
            if span <= 0.0 {
                return *upper_bound;
            }
            let within = (rank - previous_cumulative as f64) / span;
            return f64::mul_add(upper_bound - previous_bound, within, previous_bound);
        }
        previous_bound = *upper_bound;
        previous_cumulative = *cumulative;
    }
    // The +Inf bucket: everything landed above the last finite bound.
    previous_bound
}
