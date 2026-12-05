//! Unit tests for the metrics module.

use super::*;
use super::stats::{quantile, sanitize};

    use super::*;

    #[test]
    fn test_sanitize_keeps_valid_names() {
        assert_eq!(sanitize("files_processed"), "files_processed");
        assert_eq!(sanitize("foodshare:builds"), "foodshare:builds");
    }

    #[test]
    fn test_sanitize_replaces_invalid_characters() {
        assert_eq!(sanitize("files processed"), "files_processed");
        assert_eq!(sanitize("a-b.c"), "a_b_c");
        assert_eq!(sanitize("1leading"), "_leading");
    }

    #[test]
    fn test_sanitize_empty_name_is_usable() {
        assert_eq!(sanitize(""), "_");
    }

    #[test]
    fn test_counter_increments() {
        let t = Telemetry::new();
        t.increment("test_counter");
        t.increment("test_counter");
        t.increment_by("test_counter", 3);
        assert_eq!(t.counters().get("test_counter").copied(), Some(5));
    }

    #[test]
    fn test_gauge_sets_absolute_value() {
        let t = Telemetry::new();
        t.gauge("test_gauge", 42);
        t.gauge("test_gauge", 100);
        assert_eq!(t.gauges().get("test_gauge").copied(), Some(100));
    }

    #[test]
    fn test_histogram_records_observations() {
        let t = Telemetry::new();
        t.histogram("test_histogram", 1.0);
        t.histogram("test_histogram", 2.0);
        let stats = t.histograms();
        let stats = stats.get("test_histogram").expect("histogram registered");
        assert_eq!(stats.count, 2);
        assert!((stats.mean - 1.5).abs() < f64::EPSILON);
    }

    #[test]
    fn test_type_change_is_ignored() {
        let t = Telemetry::new();
        t.increment("shared_name");
        t.gauge("shared_name", 5);
        // The counter keeps its identity; the gauge request is dropped.
        assert_eq!(t.counters().get("shared_name").copied(), Some(1));
        assert!(t.gauges().get("shared_name").is_none());
    }

    #[test]
    fn test_export_json_shape() {
        let t = Telemetry::new();
        t.increment("jobs_total");
        t.gauge("active_jobs", 2);
        let json = t.export_json();
        assert_eq!(json["counters"]["jobs_total"], 1);
        assert_eq!(json["gauges"]["active_jobs"], 2);
        assert!(json["session_id"].is_string());
        assert!(json["uptime_secs"].is_number());
    }

    #[test]
    fn test_render_prometheus_contains_metric() {
        let t = Telemetry::new();
        t.increment("rendered_total");
        let text = t.render_prometheus();
        assert!(text.contains("rendered_total 1"), "got: {text}");
        assert!(
            text.contains("# TYPE rendered_total counter"),
            "got: {text}"
        );
    }

    #[test]
    fn test_quantile_interpolates() {
        // Two buckets: <=10 holds 5 observations, <=20 holds 10.
        let buckets = vec![(10.0, 5), (20.0, 10)];
        assert!((quantile(&buckets, 10, 0.5) - 10.0).abs() < 1e-9);
        assert!((quantile(&buckets, 10, 1.0) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn test_quantile_of_empty_is_zero() {
        assert_eq!(quantile(&[], 0, 0.5), 0.0);
        assert_eq!(quantile(&[(1.0, 0)], 0, 0.5), 0.0);
    }
