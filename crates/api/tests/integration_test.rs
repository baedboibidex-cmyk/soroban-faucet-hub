use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{Request, StatusCode};
use axum::response::Json;
use axum::routing::{get, post};
use axum::Router;
use faucet_core::{FaucetConfig, QueueEntry, RateLimitConfig};
use tokio::sync::mpsc;
use tower::ServiceExt;

struct TestState {
    rate_limiter: faucet_core::RateLimiter,
    queue_sender: mpsc::Sender<QueueEntry>,
    config: FaucetConfig,
}

fn test_config() -> FaucetConfig {
    FaucetConfig {
        rpc_url: "https://soroban-testnet.stellar.org".into(),
        source_secret_key: "SAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
        listen_addr: "0.0.0.0:0".into(),
        rate_limit: RateLimitConfig {
            account_daily_interactive: 3,
            account_daily_ci: 10,
            ip_daily_interactive: 5,
            ip_daily_ci: 20,
            cooldown_interactive: std::time::Duration::from_secs(1),
            cooldown_ci: std::time::Duration::from_millis(100),
        },
        worker: faucet_core::config::WorkerConfig::default(),
        api_keys: vec!["test-api-key-123".into()],
    }
}

fn test_app() -> (Router, mpsc::Receiver<QueueEntry>) {
    let config = test_config();
    let (tx, rx) = mpsc::channel(100);

    let rate_limiter = faucet_core::RateLimiter::new(config.rate_limit.clone());

    let state = Arc::new(TestState {
        rate_limiter,
        queue_sender: tx,
        config,
    });

    let app = Router::new()
        .route("/fund", post(test_fund_handler))
        .route("/status/{request_id}", get(test_status_handler))
        .with_state(state);

    (app, rx)
}

async fn test_fund_handler(
    State(state): State<Arc<TestState>>,
    headers: axum::http::HeaderMap,
    Json(payload): Json<serde_json::Value>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let address = payload["address"].as_str().unwrap_or("");
    let ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("127.0.0.1");

    let api_key = headers.get("x-api-key").and_then(|v| v.to_str().ok());

    let auth_mode = if let Some(key) = api_key {
        if state.config.api_keys.contains(&key.to_string()) {
            faucet_core::AuthMode::ApiKey
        } else {
            faucet_core::AuthMode::Interactive
        }
    } else {
        faucet_core::AuthMode::Interactive
    };

    let result = state
        .rate_limiter
        .check_rate_limit(address, ip, auth_mode)
        .await;

    match result {
        faucet_core::RateLimitResult::Denied {
            reason,
            retry_after,
        } => Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({
                "error": reason,
                "retry_after": retry_after.as_secs(),
            })),
        )),
        faucet_core::RateLimitResult::Allowed => {
            state
                .rate_limiter
                .record_request(address, ip, auth_mode)
                .await;

            let entry = QueueEntry::new(faucet_core::FundRequest {
                address: address.to_string(),
                asset: faucet_core::Asset::Xlm,
                amount: Some(100),
                auth_mode,
                api_key: api_key.map(String::from),
                ip_address: ip.to_string(),
            });

            let id = entry.id.clone();
            let _ = state.queue_sender.send(entry).await;

            Ok((
                StatusCode::ACCEPTED,
                Json(serde_json::json!({
                    "request_id": id.0,
                    "status": "queued",
                })),
            ))
        }
    }
}

async fn test_status_handler(Path(request_id): Path<String>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "request_id": request_id,
        "status": "queued",
    }))
}

#[tokio::test]
async fn test_fund_request_accepted() {
    let (app, mut rx) = test_app();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/fund")
                .header("content-type", "application/json")
                .header("x-forwarded-for", "192.168.1.1")
                .body(Body::from(
                    serde_json::json!({
                        "address": "GABC1234567890ABCDEF",
                        "asset": {"xlm": null},
                        "amount": 100
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::ACCEPTED);

    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(body["request_id"].is_string());
    assert_eq!(body["status"], "queued");

    let entry = rx.recv().await.unwrap();
    assert_eq!(entry.request.address, "GABC1234567890ABCDEF");
}

#[tokio::test]
async fn test_rate_limit_daily_cap() {
    let (app, _rx) = test_app();

    for _ in 0..3 {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/fund")
                    .header("content-type", "application/json")
                    .header("x-forwarded-for", "10.0.0.1")
                    .body(Body::from(
                        serde_json::json!({
                            "address": "GTEST1234567890ABCDEF",
                            "asset": {"xlm": null}
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    }

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/fund")
                .header("content-type", "application/json")
                .header("x-forwarded-for", "10.0.0.1")
                .body(Body::from(
                    serde_json::json!({
                        "address": "GTEST1234567890ABCDEF",
                        "asset": {"xlm": null}
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn test_ci_mode_higher_limits() {
    let (app, _rx) = test_app();

    for _ in 0..3 {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/fund")
                    .header("content-type", "application/json")
                    .header("x-forwarded-for", "10.0.0.2")
                    .header("x-api-key", "test-api-key-123")
                    .body(Body::from(
                        serde_json::json!({
                            "address": "GCI1234567890ABCDEF",
                            "asset": {"xlm": null}
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/fund")
                .header("content-type", "application/json")
                .header("x-forwarded-for", "10.0.0.2")
                .header("x-api-key", "test-api-key-123")
                .body(Body::from(
                    serde_json::json!({
                        "address": "GCI1234567890ABCDEF",
                        "asset": {"xlm": null}
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::ACCEPTED);
}

#[tokio::test]
async fn test_status_endpoint() {
    let (app, _rx) = test_app();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/status/test-request-id")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["request_id"], "test-request-id");
    assert_eq!(body["status"], "queued");
}

#[tokio::test]
async fn test_per_ip_limit_with_different_accounts() {
    let config = FaucetConfig {
        rate_limit: RateLimitConfig {
            account_daily_interactive: 100,
            ip_daily_interactive: 2,
            ..test_config().rate_limit
        },
        ..test_config()
    };

    let (tx, _rx) = mpsc::channel(100);
    let rate_limiter = faucet_core::RateLimiter::new(config.rate_limit.clone());
    let state = Arc::new(TestState {
        rate_limiter,
        queue_sender: tx,
        config,
    });

    let app = Router::new()
        .route("/fund", post(test_fund_handler))
        .with_state(state);

    for i in 0..2 {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/fund")
                    .header("content-type", "application/json")
                    .header("x-forwarded-for", "172.16.0.1")
                    .body(Body::from(
                        serde_json::json!({
                            "address": format!("GADDR{}", i),
                            "asset": {"xlm": null}
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::ACCEPTED);
    }

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/fund")
                .header("content-type", "application/json")
                .header("x-forwarded-for", "172.16.0.1")
                .body(Body::from(
                    serde_json::json!({
                        "address": "GADDR99",
                        "asset": {"xlm": null}
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
}
