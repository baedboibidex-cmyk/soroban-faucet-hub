use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use axum::{Json as AxumJson, Router};
use serde::Deserialize;
use tokio::sync::mpsc;
use tower_http::cors::{Any, CorsLayer};

use faucet_core::{
    AuthMode, FaucetConfig, FundRequest, FundResponse, QueueEntry, RateLimitResult, RateLimiter,
    RequestId, RequestStatus,
};

#[derive(Debug, Deserialize)]
struct FundRequestPayload {
    address: String,
    asset: faucet_core::queue::Asset,
    amount: Option<u64>,
}

struct AppState {
    rate_limiter: RateLimiter,
    queue_sender: mpsc::Sender<QueueEntry>,
    config: FaucetConfig,
}

pub async fn start_server(
    config: FaucetConfig,
    queue_sender: mpsc::Sender<QueueEntry>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let state = Arc::new(AppState {
        rate_limiter: RateLimiter::new(config.rate_limit.clone()),
        queue_sender,
        config: config.clone(),
    });

    let allowed_origin = std::env::var("ALLOWED_ORIGIN").ok();

    let cors = if let Some(origin) = &allowed_origin {
        match origin.parse::<axum::http::HeaderValue>() {
            Ok(val) => {
                tracing::info!("CORS: allowing origin {}", origin);
                CorsLayer::new()
                    .allow_origin(val)
                    .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
                    .allow_headers(Any)
            }
            Err(_) => {
                tracing::warn!("Invalid ALLOWED_ORIGIN '{}', allowing any origin", origin);
                CorsLayer::new()
                    .allow_origin(Any)
                    .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
                    .allow_headers(Any)
            }
        }
    } else {
        // Dev-friendly default: allow localhost origins
        tracing::info!("CORS: no ALLOWED_ORIGIN set, allowing localhost origins");
        CorsLayer::new()
            .allow_origin([
                "http://localhost:3000".parse().unwrap(),
                "http://localhost:3099".parse().unwrap(),
                "http://127.0.0.1:3000".parse().unwrap(),
                "http://127.0.0.1:3099".parse().unwrap(),
            ])
            .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
            .allow_headers(Any)
    };

    let app = Router::new()
        .route("/fund", post(fund_handler))
        .route("/status/{request_id}", get(status_handler))
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&config.listen_addr).await?;
    tracing::info!("Faucet API listening on {}", config.listen_addr);
    axum::serve(listener, app).await?;
    Ok(())
}

fn extract_client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .unwrap_or("unknown")
        .trim()
        .to_string()
}

fn determine_auth_mode(
    headers: &HeaderMap,
    api_key: Option<&str>,
    valid_keys: &[String],
) -> AuthMode {
    if let Some(key) = api_key {
        if valid_keys.contains(&key.to_string()) {
            return AuthMode::ApiKey;
        }
    }
    // Check x-api-key header as fallback
    if let Some(key) = headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        if valid_keys.contains(&key.to_string()) {
            return AuthMode::ApiKey;
        }
    }
    AuthMode::Interactive
}

async fn fund_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumJson(payload): AxumJson<FundRequestPayload>,
) -> Result<(StatusCode, Json<FundResponse>), Response> {
    let ip = extract_client_ip(&headers);
    let api_key = headers
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let auth_mode = determine_auth_mode(&headers, api_key.as_deref(), &state.config.api_keys);

    let result = state
        .rate_limiter
        .check_rate_limit(&payload.address, &ip, auth_mode)
        .await;

    match result {
        RateLimitResult::Denied {
            reason,
            retry_after,
        } => {
            let retry_secs = retry_after.as_secs();
            let body = faucet_core::queue::ErrorResponse {
                error: reason,
                retry_after: Some(retry_secs),
            };
            let response = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(FundResponse {
                    request_id: RequestId::default(),
                    status: RequestStatus::Queued,
                }),
            );
            let mut resp = response.1.into_response();
            *resp.status_mut() = StatusCode::TOO_MANY_REQUESTS;
            *resp.body_mut() = axum::body::Body::from(serde_json::to_string(&body).unwrap());
            resp.headers_mut()
                .insert("retry-after", retry_secs.to_string().parse().unwrap());
            return Err(resp);
        }
        RateLimitResult::Allowed => {}
    }

    state
        .rate_limiter
        .record_request(&payload.address, &ip, auth_mode)
        .await;

    let request = FundRequest {
        address: payload.address,
        asset: payload.asset,
        amount: payload.amount,
        auth_mode,
        api_key,
        ip_address: ip,
    };

    let entry = QueueEntry::new(request);
    let response = FundResponse {
        request_id: entry.id.clone(),
        status: entry.status.clone(),
    };

    if let Err(e) = state.queue_sender.send(entry).await {
        tracing::error!("Failed to enqueue request: {}", e);
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(FundResponse {
                request_id: RequestId::default(),
                status: RequestStatus::Failed {
                    reason: "Queue full".into(),
                },
            }),
        )
            .into_response());
    }

    Ok((StatusCode::ACCEPTED, Json(response)))
}

async fn status_handler(
    State(_state): State<Arc<AppState>>,
    Path(request_id): Path<String>,
) -> impl IntoResponse {
    // In v1, status is tracked in-memory by the worker.
    // For a simple implementation, we return the ID and let the
    // caller poll; the worker updates via a shared map.
    // This is a placeholder - a production version would use
    // a shared state or database.
    Json(serde_json::json!({
        "request_id": request_id,
        "status": "queued",
        "message": "Status tracking requires worker integration"
    }))
}
