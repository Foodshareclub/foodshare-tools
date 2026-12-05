//! Route handlers and their response builders.
//!
//! Split out of the original 595-line `http.rs` (no behavior change).

use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

use foodshare_core::health::HealthChecker;
use foodshare_orchestrator::{DomainKind, DomainOutcome, PlanOutcome};

use super::AppState;
use super::SERVICE_NAME;

/// The health report.
pub(crate) async fn healthz(State(state): State<AppState>) -> Response {
    let report = HealthChecker::new()
        .with_standard_checks()
        .with_web_checks()
        .run();

    // A degraded service is still serving, so the answer stays 200: a
    // health check that restarts the process would turn one unhappy
    // dependency into an outage.
    let status = match report.status {
        foodshare_core::health::HealthStatus::Healthy => "healthy",
        foodshare_core::health::HealthStatus::Degraded => "degraded",
        foodshare_core::health::HealthStatus::Unhealthy => "unhealthy",
        foodshare_core::health::HealthStatus::Unknown => "unknown",
    };

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": status,
            "service": SERVICE_NAME,
            "version": env!("CARGO_PKG_VERSION"),
            "uptime_seconds": state.uptime_seconds(),
            "running": state.orchestrator.snapshot().running,
            "checks": report.checks,
            "total_duration_ms": report.total_duration_ms,
        })),
    )
        .into_response()
}

/// Whether the daemon can do work.
pub(crate) async fn readyz(State(state): State<AppState>) -> Response {
    let workspace = state.orchestrator.workspace();
    let tools = workspace.tools();
    let ready = tools.is_dir();
    let body = serde_json::json!({
        "ready": ready,
        "reason": (!ready).then(|| format!("{} is not a directory", tools.display())),
        "workspace": workspace.root().display().to_string(),
    });
    let status = if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, Json(body)).into_response()
}

/// The Prometheus exposition format.
pub(crate) async fn metrics() -> Response {
    (
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        foodshare_telemetry::prometheus::render(),
    )
        .into_response()
}

/// The runs that have finished.
pub(crate) async fn runs(State(state): State<AppState>) -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "runs": state.orchestrator.history().records(),
        })),
    )
        .into_response()
}

/// The plan that will run.
pub(crate) async fn plan(State(state): State<AppState>) -> Response {
    (StatusCode::OK, Json(state.orchestrator.plan())).into_response()
}

/// The state of every domain.
pub(crate) async fn status(State(state): State<AppState>) -> Response {
    let snapshot = state.orchestrator.snapshot();
    let body = foodshare_orchestrator::StatusResponse {
        service: SERVICE_NAME.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime_seconds: state.uptime_seconds(),
        running: snapshot.running,
        domains: snapshot.domains,
        metrics: foodshare_telemetry::metrics().export_json(),
    };
    (StatusCode::OK, Json(body)).into_response()
}

/// Whether the caller wants the result of the run.
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct RunQuery {
    /// Wait for the run to finish and return its outcome.
    #[serde(default)]
    pub wait: bool,
}

/// Start a domain, or the whole plan when the domain is `all`.
pub(crate) async fn run_domain(
    State(state): State<AppState>,
    Path(domain): Path<String>,
    Query(query): Query<RunQuery>,
) -> Response {
    let orchestrator = state.orchestrator.clone();
    let requested = domain.to_ascii_lowercase();

    if requested == "all" {
        if query.wait {
            return match orchestrator.run_plan().await {
                Ok(outcome) => plan_response(outcome),
                Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
            };
        }
        let background = tokio::spawn(async move {
            if let Err(e) = orchestrator.run_plan().await {
                tracing::error!(error = %e, "plan run failed");
            }
        });
        // Dropping the handle detaches the task, so the run carries on
        // after the response.
        drop(background);
        return accepted_response("all");
    }

    let Some(kind) = DomainKind::from_name(&requested) else {
        return error_response(
            StatusCode::BAD_REQUEST,
            &format!("unknown domain `{requested}`"),
        );
    };

    if query.wait {
        return match orchestrator.run_domain(kind).await {
            Ok(outcome) => domain_response(outcome),
            Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
        };
    }

    let background = tokio::spawn(async move {
        if let Err(e) = orchestrator.run_domain(kind).await {
            tracing::error!(error = %e, domain = kind.name(), "domain run failed");
        }
    });
    // Dropping the handle detaches the task, so the run carries on after
    // the response.
    drop(background);
    accepted_response(kind.name())
}

/// Stop the run in progress.
pub(crate) async fn cancel(State(state): State<AppState>) -> Response {
    state.orchestrator.cancel();
    (
        StatusCode::OK,
        Json(serde_json::json!({ "cancelled": true })),
    )
        .into_response()
}

pub(crate) fn accepted_response(domain: &str) -> Response {
    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "accepted": true,
            "domain": domain,
            "running": true,
        })),
    )
        .into_response()
}

pub(crate) fn domain_response(outcome: DomainOutcome) -> Response {
    let status = if outcome.success {
        StatusCode::OK
    } else {
        StatusCode::MULTI_STATUS
    };
    (status, Json(outcome)).into_response()
}

pub(crate) fn plan_response(outcome: PlanOutcome) -> Response {
    let status = if outcome.success {
        StatusCode::OK
    } else {
        StatusCode::MULTI_STATUS
    };
    (status, Json(outcome)).into_response()
}

pub(crate) fn error_response(status: StatusCode, message: &str) -> Response {
    (status, Json(serde_json::json!({ "error": message }))).into_response()
}
