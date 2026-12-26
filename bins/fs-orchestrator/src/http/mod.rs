//! The HTTP surface of the orchestrator daemon.
//!
//! The routes follow the probe contract the backend's `job-worker` uses,
//! so one Prometheus, one set of dashboards and one Quadlet health check
//! cover both services:
//!
//! - `/healthz` — unauthenticated, answers even when a dependency is
//!   unhappy, so a health check does not restart a process that is
//!   working apart from one thing.
//! - `/readyz` — unauthenticated, answers whether the daemon can do work.
//! - `/metrics` — Prometheus text.
//! - `/status` — the state of every domain.
//! - `/run/{domain}` — start a domain, or the whole plan.
//! - `/cancel` — stop the run in progress.
//!
//! Split by concern into a `http/` directory (the original `http.rs` was
//! 595 lines):
//!
//! - `middleware.rs` — the `observe_request`/`require_token` middleware,
//!   the constant-time token check, the panic catcher and `unauthorized`.
//! - `routes.rs` — the handlers and their response builders.
//! - `tests.rs` — the in-process and socket-level router tests.

mod middleware;
mod routes;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::{get, post};
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use foodshare_orchestrator::Orchestrator;

use self::middleware::{observe_request, panic_response, require_token};
use self::routes::{cancel, healthz, metrics, plan, readyz, run_domain, runs, status};

/// The name this service reports itself as.
pub const SERVICE_NAME: &str = "fs-orchestrator";

/// How long a single request may take.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(300);

/// The shared state of the daemon.
#[derive(Clone)]
pub struct AppState {
    /// The orchestrator the routes drive.
    pub orchestrator: Orchestrator,
    /// When the daemon started.
    pub started_at: Instant,
    /// The token that guards the control routes, when there is one.
    pub token: Option<String>,
}

impl AppState {
    /// Build the shared state.
    #[must_use]
    pub(crate) fn new(orchestrator: Orchestrator) -> Self {
        Self {
            orchestrator,
            started_at: Instant::now(),
            token: None,
        }
    }

    /// Guard the control routes with a token.
    #[must_use]
    pub(crate) fn with_token(mut self, token: Option<String>) -> Self {
        self.token = token;
        self
    }

    /// How long the daemon has been up, in seconds.
    #[must_use]
    pub(crate) fn uptime_seconds(&self) -> u64 {
        self.started_at.elapsed().as_secs()
    }
}

/// Build the router.
///
/// The probe routes are open, the way the backend's `job-worker` leaves
/// them open: a health check or a Prometheus scrape has no secret to
/// present. The control routes start builds, so they take a token when
/// one is configured.
pub fn router(state: AppState) -> Router {
    let token = state.token.clone();

    let control = Router::new()
        .route("/run/{domain}", post(run_domain))
        .route("/cancel", post(cancel))
        .route_layer(axum::middleware::from_fn_with_state(token, require_token));

    Router::new()
        .route("/healthz", get(healthz))
        .route("/health", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .route("/status", get(status))
        .route("/plan", get(plan))
        .route("/runs", get(runs))
        .merge(control)
        // The last layer added is the outermost, so the order below reads
        // from the handler outwards: the timeout is closest to the
        // handler, and the panic catcher is furthest out.
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(TraceLayer::new_for_http())
        .layer(CatchPanicLayer::custom(panic_response))
        .layer(axum::middleware::from_fn(observe_request))
        .with_state(state)
}
