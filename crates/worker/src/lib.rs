use std::collections::HashMap;
use std::sync::Arc;

use faucet_core::{FaucetConfig, QueueEntry, RequestStatus};
use soroban_client::{
    account::{Account, AccountBehavior},
    address::{Address, AddressTrait},
    asset::{Asset, AssetBehavior},
    contract::{ContractBehavior, Contracts},
    keypair::{Keypair, KeypairBehavior},
    network::{NetworkPassphrase, Networks},
    operation::Operation,
    transaction::{TransactionBehavior, TransactionBuilder, TransactionBuilderBehavior},
    Options, Server,
};
use tokio::sync::{mpsc, RwLock};

#[derive(Debug, thiserror::Error)]
pub enum SubmissionError {
    #[error("insufficient faucet balance")]
    InsufficientBalance,

    #[error("destination account does not exist (must be created before receiving SEP-41 tokens)")]
    DestinationNotFound,

    #[error("sequence number error: {0}")]
    SequenceError(String),

    #[error("transaction rejected: {0}")]
    TransactionRejected(String),

    #[error("network/RPC error: {0}")]
    NetworkError(String),

    #[error("timeout waiting for transaction confirmation")]
    Timeout,

    #[error("transaction failed on-chain: {0}")]
    OnChainFailure(String),

    #[error("invalid destination address: {0}")]
    InvalidDestination(String),

    #[error("SDK error: {0}")]
    SdkError(String),
}

impl SubmissionError {
    pub fn to_status(&self) -> RequestStatus {
        RequestStatus::Failed {
            reason: self.user_facing_reason(),
        }
    }

    pub fn user_facing_reason(&self) -> String {
        match self {
            SubmissionError::InsufficientBalance => {
                "Faucet has insufficient balance. Please try again later.".into()
            }
            SubmissionError::DestinationNotFound => {
                "Destination account does not exist on testnet. \
                 Send a small XLM payment first to create the account, \
                 then request SEP-41 tokens."
                    .into()
            }
            SubmissionError::SequenceError(_) => "Transaction sequence error (retrying)".into(),
            SubmissionError::TransactionRejected(msg) => {
                format!("Transaction rejected by network: {}", msg)
            }
            SubmissionError::NetworkError(msg) => {
                format!("Network error: {}", msg)
            }
            SubmissionError::Timeout => "Transaction timed out waiting for confirmation".into(),
            SubmissionError::OnChainFailure(msg) => {
                format!("Transaction failed on-chain: {}", msg)
            }
            SubmissionError::InvalidDestination(msg) => {
                format!("Invalid destination address: {}", msg)
            }
            SubmissionError::SdkError(msg) => {
                format!("Internal error: {}", msg)
            }
        }
    }

    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            SubmissionError::SequenceError(_)
                | SubmissionError::NetworkError(_)
                | SubmissionError::Timeout
        )
    }
}

pub async fn run_worker(
    config: FaucetConfig,
    queue_sender: mpsc::Sender<QueueEntry>,
    mut queue_receiver: mpsc::Receiver<QueueEntry>,
    status_map: Arc<RwLock<HashMap<String, RequestStatus>>>,
) {
    tracing::info!("Worker started, waiting for requests...");

    let source_keypair = match Keypair::from_secret(&config.source_secret_key) {
        Ok(kp) => kp,
        Err(e) => {
            tracing::error!("Failed to load source keypair: {}", e);
            return;
        }
    };

    let server = match Server::new(
        &config.rpc_url,
        Options {
            allow_http: config.rpc_url.starts_with("http://"),
            timeout: 30,
            ..Default::default()
        },
    ) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("Failed to connect to RPC server: {}", e);
            return;
        }
    };

    tracing::info!(
        "Worker connected to RPC: {} (source: {}...)",
        config.rpc_url,
        &source_keypair.public_key()[..8]
    );

    while let Some(entry) = queue_receiver.recv().await {
        let id = entry.id.0.clone();
        {
            let mut map = status_map.write().await;
            map.insert(id.clone(), RequestStatus::Processing);
        }

        let result = process_request(&config, &server, &source_keypair, &entry).await;

        let status = match result {
            Ok(()) => RequestStatus::Completed,
            Err(e) => {
                let is_retryable = e.is_retryable();
                let reason = e.user_facing_reason();
                tracing::error!("Request {} failed: {}", entry.id, e);

                if is_retryable && entry.retries < config.worker.max_retries {
                    let retry_delay = config.worker.retry_base_delay * 2u32.pow(entry.retries);
                    tracing::info!(
                        "Retrying request {} in {:?} (attempt {}/{})",
                        entry.id,
                        retry_delay,
                        entry.retries + 1,
                        config.worker.max_retries
                    );
                    tokio::time::sleep(retry_delay).await;

                    let mut retried = entry;
                    retried.retries += 1;
                    retried.status = RequestStatus::Queued;
                    let _ = queue_sender.send(retried).await;
                    RequestStatus::Processing
                } else {
                    RequestStatus::Failed { reason }
                }
            }
        };

        {
            let mut map = status_map.write().await;
            map.insert(id, status);
        }
    }

    tracing::info!("Worker shutting down");
}

async fn process_request(
    config: &FaucetConfig,
    server: &Server,
    source_keypair: &Keypair,
    entry: &QueueEntry,
) -> Result<(), SubmissionError> {
    match &entry.request.asset {
        faucet_core::queue::Asset::Xlm => {
            process_xlm_request(config, server, source_keypair, entry).await
        }
        faucet_core::queue::Asset::Sep41 { contract_id } => {
            process_sep41_request(config, server, source_keypair, entry, contract_id).await
        }
    }
}

async fn process_xlm_request(
    _config: &FaucetConfig,
    server: &Server,
    source_keypair: &Keypair,
    entry: &QueueEntry,
) -> Result<(), SubmissionError> {
    let amount_stroops = (entry.request.amount.unwrap_or(100) as i64)
        .checked_mul(10_000_000)
        .ok_or_else(|| SubmissionError::SdkError("amount overflow".into()))?;

    let dest = &entry.request.address;

    tracing::info!(
        "XLM request {}: {} XLM to {}",
        entry.id,
        amount_stroops / 10_000_000,
        dest
    );

    // Check if destination exists
    let dest_exists = server.get_account(dest).await.is_ok();

    // Fetch source account for sequence number
    let source_pubkey = source_keypair.public_key();
    let source_account_data = server
        .get_account(&source_pubkey)
        .await
        .map_err(|e| SubmissionError::SdkError(format!("failed to fetch source account: {}", e)))?;

    let mut source_account =
        Account::new(&source_pubkey, &source_account_data.sequence_number())
            .map_err(|e| SubmissionError::SdkError(format!("invalid source account: {}", e)))?;

    // Build operation
    let op = if dest_exists {
        tracing::info!("Destination {} exists, sending payment", dest);
        Operation::new()
            .payment(dest, &Asset::native(), amount_stroops)
            .map_err(|_| SubmissionError::InvalidDestination(dest.to_string()))?
    } else {
        tracing::info!(
            "Destination {} not found, creating account with {} XLM",
            dest,
            amount_stroops / 10_000_000
        );
        Operation::new()
            .create_account(dest, amount_stroops)
            .map_err(|_| SubmissionError::InvalidDestination(dest.to_string()))?
    };

    // Build transaction
    let mut tx = TransactionBuilder::new(&mut source_account, Networks::testnet(), None)
        .fee(1000u32)
        .add_operation(op)
        .build();

    tx.sign(std::slice::from_ref(source_keypair));

    // Submit
    let response = server.send_transaction(tx).await.map_err(map_sdk_error)?;

    tracing::info!("Transaction submitted: {}", response.hash);

    // Wait for confirmation
    wait_for_confirmation(server, &response.hash).await?;

    Ok(())
}

async fn process_sep41_request(
    _config: &FaucetConfig,
    server: &Server,
    source_keypair: &Keypair,
    entry: &QueueEntry,
    contract_id: &str,
) -> Result<(), SubmissionError> {
    let amount = entry.request.amount.unwrap_or(1000) as i128;

    tracing::info!(
        "SEP-41 request {}: {} tokens from {} to {}",
        entry.id,
        amount,
        contract_id,
        entry.request.address
    );

    // SEP-41 destination must exist as a Stellar account
    let dest_exists = server.get_account(&entry.request.address).await.is_ok();
    if !dest_exists {
        return Err(SubmissionError::DestinationNotFound);
    }

    // Fetch source account
    let source_pubkey = source_keypair.public_key();
    let source_account_data = server
        .get_account(&source_pubkey)
        .await
        .map_err(|e| SubmissionError::SdkError(format!("failed to fetch source account: {}", e)))?;

    let mut source_account =
        Account::new(&source_pubkey, &source_account_data.sequence_number())
            .map_err(|e| SubmissionError::SdkError(format!("invalid source account: {}", e)))?;

    // Build contract invocation
    let contract = Contracts::new(contract_id)
        .map_err(|e| SubmissionError::SdkError(format!("invalid contract id: {}", e)))?;

    let sender_addr = Address::new(&source_pubkey)
        .map_err(|e| SubmissionError::SdkError(format!("invalid sender address: {}", e)))?;

    let recipient_addr = Address::new(&entry.request.address)
        .map_err(|e| SubmissionError::InvalidDestination(e.to_string()))?;

    let amount_val: soroban_client::xdr::ScVal = (amount as u128).into();

    let op = contract.call(
        "transfer",
        Some(vec![
            sender_addr
                .to_sc_val()
                .map_err(|e| SubmissionError::SdkError(e.to_string()))?,
            recipient_addr
                .to_sc_val()
                .map_err(|e| SubmissionError::SdkError(e.to_string()))?,
            amount_val,
        ]),
    );

    // Build transaction (higher fee for Soroban)
    let tx = TransactionBuilder::new(&mut source_account, Networks::testnet(), None)
        .fee(100_000u32)
        .add_operation(op)
        .build();

    // Prepare (simulate + inject auth)
    let mut prepared = server
        .prepare_transaction(&tx)
        .await
        .map_err(map_sdk_error)?;

    prepared.sign(std::slice::from_ref(source_keypair));

    // Submit
    let response = server
        .send_transaction(prepared)
        .await
        .map_err(map_sdk_error)?;

    tracing::info!("SEP-41 transaction submitted: {}", response.hash);

    // Wait for confirmation
    wait_for_confirmation(server, &response.hash).await?;

    Ok(())
}

async fn wait_for_confirmation(server: &Server, hash: &str) -> Result<(), SubmissionError> {
    use std::time::Duration;

    match server.wait_transaction(hash, Duration::from_secs(30)).await {
        Ok(tx_result) => match tx_result.status {
            soroban_client::soroban_rpc::TransactionStatus::Success => Ok(()),
            soroban_client::soroban_rpc::TransactionStatus::Failed => Err(
                SubmissionError::OnChainFailure(format!("tx {} failed on-chain", hash)),
            ),
            soroban_client::soroban_rpc::TransactionStatus::NotFound => {
                Err(SubmissionError::Timeout)
            }
        },
        Err((_, _)) => Err(SubmissionError::Timeout),
    }
}

fn map_sdk_error(e: impl std::fmt::Display) -> SubmissionError {
    let msg = e.to_string();
    if msg.contains("insufficient") || msg.contains("Balance") {
        SubmissionError::InsufficientBalance
    } else if msg.contains("sequence") || msg.contains("Sequence") {
        SubmissionError::SequenceError(msg)
    } else if msg.contains("timeout") || msg.contains("Timeout") {
        SubmissionError::Timeout
    } else if msg.contains("not found") || msg.contains("NotFound") {
        SubmissionError::NetworkError(msg)
    } else {
        SubmissionError::SdkError(msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faucet_core::{FundRequest, RequestStatus};

    #[test]
    fn test_queue_entry_creation() {
        let request = FundRequest {
            address: "GABC...".into(),
            asset: faucet_core::queue::Asset::Xlm,
            amount: Some(100),
            auth_mode: faucet_core::AuthMode::Interactive,
            api_key: None,
            ip_address: "127.0.0.1".into(),
        };
        let entry = QueueEntry::new(request);
        assert_eq!(entry.status, RequestStatus::Queued);
        assert_eq!(entry.retries, 0);
    }

    #[test]
    fn test_submission_error_to_status() {
        let err = SubmissionError::InsufficientBalance;
        let status = err.to_status();
        assert!(matches!(status, RequestStatus::Failed { .. }));
        match status {
            RequestStatus::Failed { reason } => {
                assert!(reason.contains("insufficient balance"));
            }
            _ => panic!("Expected Failed status"),
        }
    }

    #[test]
    fn test_retryable_errors() {
        assert!(SubmissionError::SequenceError("test".into()).is_retryable());
        assert!(SubmissionError::NetworkError("test".into()).is_retryable());
        assert!(SubmissionError::Timeout.is_retryable());
        assert!(!SubmissionError::InsufficientBalance.is_retryable());
        assert!(!SubmissionError::DestinationNotFound.is_retryable());
        assert!(!SubmissionError::SdkError("test".into()).is_retryable());
    }

    #[test]
    fn test_secret_key_not_in_debug_output() {
        let config = FaucetConfig {
            rpc_url: "https://soroban-testnet.stellar.org".into(),
            source_secret_key: "SSECRET1234567890".into(),
            listen_addr: "0.0.0.0:8080".into(),
            rate_limit: faucet_core::config::RateLimitConfig::default(),
            worker: faucet_core::config::WorkerConfig::default(),
            api_keys: vec![],
        };
        let debug_str = format!("{:?}", config);
        assert!(!debug_str.contains("SSECRET1234567890"));
        assert!(debug_str.contains("[REDACTED]"));
    }

    #[test]
    fn test_error_reasons_are_user_facing() {
        let errors = vec![
            SubmissionError::InsufficientBalance,
            SubmissionError::DestinationNotFound,
            SubmissionError::Timeout,
            SubmissionError::SequenceError("seq 123".into()),
            SubmissionError::TransactionRejected("tx bad".into()),
            SubmissionError::NetworkError("conn refused".into()),
            SubmissionError::OnChainFailure("op failed".into()),
            SubmissionError::InvalidDestination("bad addr".into()),
            SubmissionError::SdkError("internal".into()),
        ];
        for err in errors {
            let reason = err.user_facing_reason();
            // Reasons should not contain raw error internals that might leak info
            assert!(!reason.is_empty());
            assert!(!reason.contains("source_secret_key"));
        }
    }

    #[tokio::test]
    #[ignore = "requires TESTNET_INTEGRATION=1 env var and real testnet keys"]
    async fn test_live_testnet_xlm_submission() {
        if std::env::var("TESTNET_INTEGRATION").unwrap_or_default() != "1" {
            eprintln!("Skipping live testnet test: set TESTNET_INTEGRATION=1 to enable");
            return;
        }

        let secret_key =
            std::env::var("FAUCET_SECRET_KEY").expect("FAUCET_SECRET_KEY required for live test");

        let keypair = Keypair::from_secret(&secret_key).expect("invalid secret key");
        let server = Server::new("https://soroban-testnet.stellar.org", Options::default())
            .expect("failed to create server");

        // Create a random destination
        let dest_keypair = Keypair::random().expect("failed to generate keypair");

        // Fetch source account
        let source_account_data = server
            .get_account(&keypair.public_key())
            .await
            .expect("failed to get source account");

        let mut source_account = Account::new(
            &keypair.public_key(),
            &source_account_data.sequence_number(),
        )
        .expect("failed to create account");

        // Build a small XLM payment (0.1 XLM = 1_000_000 stroops)
        let op = Operation::new()
            .payment(&dest_keypair.public_key(), &Asset::native(), 1_000_000)
            .expect("failed to create payment op");

        let mut tx = TransactionBuilder::new(&mut source_account, Networks::testnet(), None)
            .fee(1000u32)
            .add_operation(op)
            .build();

        tx.sign(std::slice::from_ref(&keypair));

        let response = server
            .send_transaction(tx)
            .await
            .expect("failed to submit transaction");

        tracing::info!("Live test tx hash: {}", response.hash);

        // Wait for confirmation
        let result = server
            .wait_transaction(&response.hash, std::time::Duration::from_secs(30))
            .await;

        match result {
            Ok(tx_result) => {
                assert_eq!(
                    tx_result.status,
                    soroban_client::soroban_rpc::TransactionStatus::Success,
                    "Transaction should succeed on testnet"
                );
                tracing::info!("Live test transaction confirmed successfully");
            }
            Err((e, _)) => {
                panic!("Transaction wait failed: {:?}", e);
            }
        }
    }
}
