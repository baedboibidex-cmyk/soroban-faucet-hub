use std::sync::Arc;

use faucet_core::{FaucetConfig, QueueEntry, RequestStatus};
use tokio::sync::{mpsc, RwLock};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = load_config().await?;

    let (queue_sender, queue_receiver) = mpsc::channel::<QueueEntry>(1000);
    let status_map: Arc<RwLock<std::collections::HashMap<String, RequestStatus>>> =
        Arc::new(RwLock::new(std::collections::HashMap::new()));

    let worker_status = status_map.clone();
    let worker_config = config.clone();
    let worker_sender = queue_sender.clone();

    let worker_handle = tokio::spawn(async move {
        faucet_worker::run_worker(worker_config, worker_sender, queue_receiver, worker_status)
            .await;
    });

    let api_config = config.clone();
    let api_handle = tokio::spawn(async move {
        if let Err(e) = faucet_api::start_server(api_config, queue_sender).await {
            tracing::error!("API server error: {}", e);
        }
    });

    tracing::info!("Soroban Faucet Hub started");

    tokio::select! {
        _ = worker_handle => {},
        _ = api_handle => {},
    }

    Ok(())
}

async fn load_config() -> Result<FaucetConfig, Box<dyn std::error::Error + Send + Sync>> {
    if let Ok(path) = std::env::var("FAUCET_CONFIG") {
        let content = tokio::fs::read_to_string(&path).await?;
        let config: FaucetConfig = serde_json::from_str(&content)?;
        return Ok(config);
    }

    // Fallback to env vars
    let rpc_url = std::env::var("STELLAR_RPC_URL")
        .unwrap_or_else(|_| "https://soroban-testnet.stellar.org".into());
    let source_secret_key =
        std::env::var("FAUCET_SECRET_KEY").expect("FAUCET_SECRET_KEY must be set");

    // PORT is injected by Render; LISTEN_ADDR is used for local dev.
    let listen_addr = if let Ok(port) = std::env::var("PORT") {
        format!("0.0.0.0:{}", port)
    } else {
        std::env::var("LISTEN_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into())
    };

    let config = FaucetConfig {
        rpc_url,
        source_secret_key,
        listen_addr,
        rate_limit: faucet_core::config::RateLimitConfig::default(),
        worker: faucet_core::config::WorkerConfig::default(),
        api_keys: std::env::var("API_KEYS")
            .map(|s| s.split(',').map(String::from).collect())
            .unwrap_or_default(),
    };

    Ok(config)
}
