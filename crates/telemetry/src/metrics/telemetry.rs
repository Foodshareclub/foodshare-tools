//! The [`Telemetry`] metric registry: counters, gauges, histograms and
//! Prometheus/JSON export.

use std::collections::HashMap;
use std::sync::RwLock;
use std::time::Instant;

use prometheus::{
    Histogram, HistogramOpts, HistogramVec, IntCounter, IntCounterVec, IntGauge, Opts, Registry,
    TextEncoder,
};

use super::stats::{counter_help, gauge_help, histogram_help, histogram_stats, sanitize};
use super::types::{
    DURATION_BUCKETS_MS, Entry, HTTP_DURATION_BUCKETS, HTTP_DURATION_METRIC, HTTP_REQUESTS_METRIC,
    HistogramStats, UPTIME_METRIC,
};

/// The metric registry.
///
/// Cheap to share: the type is `Sync`, and the handles are cloned out of
/// it, so a caller can hold one for the life of the process.
pub struct Telemetry {
    registry: Registry,
    metrics: RwLock<HashMap<String, Entry>>,
    label_counters: RwLock<HashMap<String, IntCounterVec>>,
    label_histograms: RwLock<HashMap<String, HistogramVec>>,
    start_time: Instant,
}

impl Telemetry {
    /// Create an empty registry.
    #[must_use]
    pub fn new() -> Self {
        let telemetry = Self {
            registry: Registry::new(),
            metrics: RwLock::new(HashMap::new()),
            label_counters: RwLock::new(HashMap::new()),
            label_histograms: RwLock::new(HashMap::new()),
            start_time: Instant::now(),
        };
        // A scrape target with nothing in it is hard to tell apart from a
        // broken one, so the uptime gauge is always present.
        telemetry.gauge(UPTIME_METRIC, 0);
        telemetry
    }

    /// The underlying Prometheus registry.
    #[must_use]
    pub const fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Seconds since the registry was created.
    #[must_use]
    pub fn uptime_secs(&self) -> u64 {
        self.start_time.elapsed().as_secs()
    }

    /// Increment a counter by one.
    ///
    /// The counter is created on first use. A name already in use by a
    /// different metric type is left alone.
    pub fn increment(&self, name: &str) {
        self.increment_by(name, 1);
    }

    /// Increment a counter by a specific amount.
    pub fn increment_by(&self, name: &str, value: u64) {
        let mut metrics = self.write_metrics();
        match metrics.get(name) {
            Some(Entry::Counter(counter)) => counter.inc_by(value),
            Some(_) => {
                tracing::warn!(
                    metric = name,
                    "counter increment ignored: name is in use by another metric type"
                );
            }
            None => {
                let Ok(counter) = IntCounter::with_opts(Opts::new(sanitize(name), counter_help()))
                else {
                    tracing::warn!(metric = name, "counter rejected by the registry");
                    return;
                };
                if let Err(e) = self.registry.register(Box::new(counter.clone())) {
                    tracing::warn!(metric = name, error = %e, "counter registration failed");
                    return;
                }
                counter.inc_by(value);
                metrics.insert(name.to_string(), Entry::Counter(counter));
            }
        }
    }

    /// Set a gauge to an absolute value.
    pub fn gauge(&self, name: &str, value: u64) {
        let mut metrics = self.write_metrics();
        match metrics.get(name) {
            Some(Entry::Gauge(gauge)) => gauge.set(i64::try_from(value).unwrap_or(i64::MAX)),
            Some(_) => {
                tracing::warn!(
                    metric = name,
                    "gauge set ignored: name is in use by another metric type"
                );
            }
            None => {
                let Ok(gauge) = IntGauge::with_opts(Opts::new(sanitize(name), gauge_help())) else {
                    tracing::warn!(metric = name, "gauge rejected by the registry");
                    return;
                };
                if let Err(e) = self.registry.register(Box::new(gauge.clone())) {
                    tracing::warn!(metric = name, error = %e, "gauge registration failed");
                    return;
                }
                gauge.set(i64::try_from(value).unwrap_or(i64::MAX));
                metrics.insert(name.to_string(), Entry::Gauge(gauge));
            }
        }
    }

    /// Record a single observation in a histogram.
    pub fn histogram(&self, name: &str, value: f64) {
        let mut metrics = self.write_metrics();
        match metrics.get(name) {
            Some(Entry::Histogram(histogram)) => histogram.observe(value),
            Some(_) => {
                tracing::warn!(
                    metric = name,
                    "histogram observation ignored: name is in use by another metric type"
                );
            }
            None => {
                let opts = HistogramOpts::new(sanitize(name), histogram_help())
                    .buckets(DURATION_BUCKETS_MS.to_vec());
                let Ok(histogram) = Histogram::with_opts(opts) else {
                    tracing::warn!(metric = name, "histogram rejected by the registry");
                    return;
                };
                if let Err(e) = self.registry.register(Box::new(histogram.clone())) {
                    tracing::warn!(metric = name, error = %e, "histogram registration failed");
                    return;
                }
                histogram.observe(value);
                metrics.insert(name.to_string(), Entry::Histogram(histogram));
            }
        }
    }

    /// Current value of every counter, by name.
    #[must_use]
    pub fn counters(&self) -> HashMap<String, u64> {
        self.read_metrics()
            .iter()
            .filter_map(|(name, metric)| match metric {
                Entry::Counter(counter) => Some((name.clone(), counter.get())),
                _ => None,
            })
            .collect()
    }

    /// Current value of every gauge, by name.
    #[must_use]
    pub fn gauges(&self) -> HashMap<String, u64> {
        self.read_metrics()
            .iter()
            .filter_map(|(name, metric)| match metric {
                Entry::Gauge(gauge) => {
                    Some((name.clone(), u64::try_from(gauge.get().max(0)).unwrap_or(0)))
                }
                _ => None,
            })
            .collect()
    }

    /// Summary statistics for every histogram, by name.
    #[must_use]
    pub fn histograms(&self) -> HashMap<String, HistogramStats> {
        self.read_metrics()
            .iter()
            .filter_map(|(name, metric)| match metric {
                Entry::Histogram(histogram) => Some((name.clone(), histogram_stats(histogram))),
                _ => None,
            })
            .collect()
    }

    /// A counter with labels, created on first use.
    ///
    /// The labels are the dimensions the metric is broken down by — a
    /// route, a method, a status. The vector is kept, so the caller can
    /// hold on to it and record against it without a lookup.
    ///
    /// # Errors
    ///
    /// Returns an error when the telemetry registry cannot be created or rendered.
    pub fn counter_with_labels(
        &self,
        name: &str,
        help: &str,
        label_names: &[&str],
    ) -> anyhow::Result<IntCounterVec> {
        let mut counters = self
            .label_counters
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if let Some(counter) = counters.get(name) {
            return Ok(counter.clone());
        }

        let counter = IntCounterVec::new(Opts::new(sanitize(name), help), label_names)
            .map_err(|e| anyhow::anyhow!("could not create the counter {name}: {e}"))?;
        self.registry
            .register(Box::new(counter.clone()))
            .map_err(|e| anyhow::anyhow!("could not register the counter {name}: {e}"))?;
        counters.insert(name.to_string(), counter.clone());
        Ok(counter)
    }

    /// A histogram with labels, created on first use.
    ///
    /// # Errors
    ///
    /// Returns an error when the telemetry registry cannot be created or rendered.
    pub fn histogram_with_labels(
        &self,
        name: &str,
        help: &str,
        label_names: &[&str],
        buckets: &[f64],
    ) -> anyhow::Result<HistogramVec> {
        let mut histograms = self
            .label_histograms
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if let Some(histogram) = histograms.get(name) {
            return Ok(histogram.clone());
        }

        let histogram = HistogramVec::new(
            HistogramOpts::new(sanitize(name), help).buckets(buckets.to_vec()),
            label_names,
        )
        .map_err(|e| anyhow::anyhow!("could not create the histogram {name}: {e}"))?;
        self.registry
            .register(Box::new(histogram.clone()))
            .map_err(|e| anyhow::anyhow!("could not register the histogram {name}: {e}"))?;
        histograms.insert(name.to_string(), histogram.clone());
        Ok(histogram)
    }

    /// Record one HTTP request.
    ///
    /// The route is a template, not a concrete path: a path with a
    /// parameter in it would otherwise make one label per request.
    ///
    /// # Errors
    ///
    /// Returns an error when the telemetry registry cannot be created or rendered.
    pub fn observe_http(
        &self,
        service: &str,
        route: &str,
        method: &str,
        status: u16,
        seconds: f64,
    ) -> anyhow::Result<()> {
        let requests = self.counter_with_labels(
            HTTP_REQUESTS_METRIC,
            "Total HTTP requests, labelled by route template, method and status",
            &["service", "route", "method", "status"],
        )?;
        let duration = self.histogram_with_labels(
            HTTP_DURATION_METRIC,
            "HTTP request duration in seconds",
            &["service", "route", "method"],
            HTTP_DURATION_BUCKETS,
        )?;

        requests
            .with_label_values(&[service, route, method, &status.to_string()])
            .inc();
        duration
            .with_label_values(&[service, route, method])
            .observe(seconds);
        Ok(())
    }

    /// A JSON snapshot of every metric.
    ///
    /// The shape is the one the status endpoint serves, and the one the
    /// existing tests assert on.
    #[must_use]
    pub fn export_json(&self) -> serde_json::Value {
        self.gauge(UPTIME_METRIC, self.uptime_secs());
        serde_json::json!({
            "session_id": crate::session_id(),
            "uptime_secs": self.uptime_secs(),
            "counters": self.counters(),
            "gauges": self.gauges(),
            "histograms": self.histograms(),
        })
    }

    /// The Prometheus text exposition format for every metric.
    #[must_use]
    pub fn render_prometheus(&self) -> String {
        self.gauge(UPTIME_METRIC, self.uptime_secs());
        let families = self.registry.gather();
        TextEncoder::new()
            .encode_to_string(&families)
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "failed to encode metrics for Prometheus");
                String::new()
            })
    }

    fn read_metrics(&self) -> std::sync::RwLockReadGuard<'_, HashMap<String, Entry>> {
        self.metrics
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn write_metrics(&self) -> std::sync::RwLockWriteGuard<'_, HashMap<String, Entry>> {
        self.metrics
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Default for Telemetry {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Telemetry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Telemetry")
            .field("uptime_secs", &self.uptime_secs())
            .finish_non_exhaustive()
    }
}
