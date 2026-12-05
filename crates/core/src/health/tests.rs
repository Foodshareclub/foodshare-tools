//! Unit tests for the health module.

use super::*;
use std::time::Duration;


    #[test]
    fn test_git_check() {
        let check = GitCheck;
        let result = check.check();
        // Git should be available in most dev environments
        assert!(result.status.is_operational());
    }

    #[test]
    fn test_command_check_optional() {
        let check = CommandCheck::optional("nonexistent_command_12345", None);
        let result = check.check();
        // Should be degraded, not unhealthy
        assert_eq!(result.status, HealthStatus::Degraded);
    }

    #[test]
    fn test_health_report() {
        let checks = vec![
            CheckResult::healthy("check1"),
            CheckResult::healthy("check2"),
        ];
        let report = HealthReport::new(checks, Duration::from_millis(100));
        assert!(report.is_healthy());
    }

    #[test]
    fn test_health_report_with_failure() {
        let checks = vec![
            CheckResult::healthy("check1"),
            CheckResult::unhealthy("check2", "Failed"),
        ];
        let report = HealthReport::new(checks, Duration::from_millis(100));
        assert!(!report.is_healthy());
        assert_eq!(report.status, HealthStatus::Unhealthy);
    }
