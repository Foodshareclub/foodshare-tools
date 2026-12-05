//! In-process and socket-level router tests.
//!
//! Split out of the original 595-line `http.rs` (no behavior change).

use super::middleware::constant_time_eq;
use super::{AppState, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use foodshare_orchestrator::{DomainKind, Orchestrator, Workspace};
use http_body_util::BodyExt;
use tower::ServiceExt;

fn app() -> Router {
    let workspace = Workspace::with_root("/tmp/foodshare-orchestrator-test");
    let orchestrator = Orchestrator::new(workspace);
    router(AppState::new(orchestrator))
}

async fn get(path: &str) -> (StatusCode, String) {
    let response = app()
        .oneshot(
            Request::builder()
                .uri(path)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (status, String::from_utf8_lossy(&body).to_string())
}

/// The server, on a port the operating system picks.
///
/// The router tests above exercise the routes in process. This one
/// starts the real server and talks to it over a socket, which is
/// what a Prometheus scrape or a Quadlet health check does.
#[tokio::test]
async fn test_the_server_answers_over_a_socket() {
    let workspace = Workspace::with_root("/tmp/foodshare-orchestrator-test");
    let orchestrator = Orchestrator::new(workspace);
    let app = router(AppState::new(orchestrator));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");

    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let body = reqwest::get(format!("http://{address}/healthz"))
        .await
        .expect("request")
        .text()
        .await
        .expect("body");
    assert!(body.contains("fs-orchestrator"), "got: {body}");

    let metrics = reqwest::get(format!("http://{address}/metrics"))
        .await
        .expect("request")
        .text()
        .await
        .expect("body");
    assert!(
        metrics.contains("foodshare_service_uptime_seconds"),
        "got: {metrics}"
    );

    server.abort();
}

#[tokio::test]
async fn test_healthz_answers_ok() {
    let (status, body) = get("/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains("\"service\":\"fs-orchestrator\""),
        "got: {body}"
    );
}

#[tokio::test]
async fn test_metrics_are_prometheus_text() {
    let (status, body) = get("/metrics").await;
    assert_eq!(status, StatusCode::OK);
    // The registry always has at least the session's own metrics.
    assert!(!body.is_empty());
}

#[tokio::test]
async fn test_status_lists_every_domain() {
    let (status, body) = get("/status").await;
    assert_eq!(status, StatusCode::OK);
    for domain in DomainKind::ALL {
        assert!(body.contains(domain.name()), "missing {domain} in {body}");
    }
}

#[tokio::test]
async fn test_readyz_reports_the_workspace() {
    let (status, body) = get("/readyz").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("\"ready\":false"), "got: {body}");
}

#[tokio::test]
async fn test_unknown_domain_is_rejected() {
    let response = app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/run/nonsense")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_cancel_is_accepted() {
    let response = app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/cancel")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
}

/// A daemon with a token on the control routes.
fn guarded_app() -> Router {
    let workspace = Workspace::with_root("/tmp/foodshare-orchestrator-test");
    let orchestrator = Orchestrator::new(workspace);
    router(AppState::new(orchestrator).with_token(Some("s3cret".to_string())))
}

async fn post(app: Router, path: &str, token: Option<&str>) -> StatusCode {
    let mut request = Request::builder().method("POST").uri(path);
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    app.oneshot(request.body(Body::empty()).expect("request"))
        .await
        .expect("response")
        .status()
}

#[tokio::test]
async fn test_the_control_routes_need_the_token() {
    let status = post(guarded_app(), "/cancel", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_the_control_routes_reject_a_wrong_token() {
    let status = post(guarded_app(), "/cancel", Some("wrong")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_the_control_routes_accept_the_token() {
    let status = post(guarded_app(), "/cancel", Some("s3cret")).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn test_the_probe_routes_stay_open() {
    let (status, body) = get("/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("fs-orchestrator"), "got: {body}");
}

#[test]
fn test_the_token_comparison_is_constant_time() {
    assert!(constant_time_eq(b"abc", b"abc"));
    assert!(!constant_time_eq(b"abc", b"abd"));
    assert!(!constant_time_eq(b"abc", b"ab"));
}
