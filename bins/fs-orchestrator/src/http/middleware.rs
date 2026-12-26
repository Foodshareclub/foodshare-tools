//! Request middleware and the panic catcher.
//!
//! Split out of the original 595-line `http.rs` (no behavior change;
//! the middleware is byte-identical).

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};

use super::SERVICE_NAME;

/// Measure one request.
///
/// The route is the template, not the concrete path: `/run/{domain}` has
/// to stay one label however many domains are run.
pub(super) async fn observe_request(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let method = request.method().to_string();
    let route = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map_or_else(|| "unmatched".to_string(), |path| path.as_str().to_string());
    let started = std::time::Instant::now();

    let response = next.run(request).await;

    if let Err(e) = foodshare_telemetry::metrics().observe_http(
        SERVICE_NAME,
        &route,
        &method,
        response.status().as_u16(),
        started.elapsed().as_secs_f64(),
    ) {
        tracing::warn!(error = %e, "could not record the request");
    }

    response
}

/// Reject a control request without the shared token.
///
/// The comparison is constant time, so a caller cannot learn the token
/// one byte at a time from the response timing.
pub(super) async fn require_token(
    State(token): State<Option<String>>,
    headers: HeaderMap,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if let Some(expected) = token {
        if expected.is_empty() {
            tracing::warn!("a control route was reached with an empty token configured");
            return unauthorized();
        }

        let presented = headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .unwrap_or_default();

        if !constant_time_eq(presented.as_bytes(), expected.as_bytes()) {
            tracing::warn!("rejected a control request with a bad or missing token");
            return unauthorized();
        }
    }

    next.run(request).await
}

/// The response to a request without the token.
pub(super) fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(header::CONTENT_TYPE, "application/json")],
        r#"{"error":"unauthorized"}"#,
    )
        .into_response()
}

/// Compare two byte strings in constant time.
///
/// The comparison is the one the crypto crate has: a hand-written copy of
/// it is a copy that can drift from the one that was reviewed.
pub(super) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    foodshare_crypto::constant_time_compare(a, b)
}

#[allow(clippy::needless_pass_by_value)]
/// Turn a panic into a 500 rather than a dead process.
pub(super) fn panic_response(panic: Box<dyn std::any::Any + Send + 'static>) -> Response {
    let detail = panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_string()))
        .unwrap_or_else(|| "unknown panic".to_string());
    tracing::error!(panic = %detail, "handler panicked");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        [(header::CONTENT_TYPE, "application/json")],
        r#"{"error":"internal_error","message":"the handler panicked"}"#,
    )
        .into_response()
}
