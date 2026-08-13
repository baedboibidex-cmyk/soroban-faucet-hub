use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct RequestId(pub String);

impl RequestId {
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }
}

impl Default for RequestId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RequestStatus {
    Queued,
    Processing,
    Completed,
    Failed { reason: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Asset {
    Xlm,
    Sep41 { contract_id: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AuthMode {
    Interactive,
    ApiKey,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FundRequest {
    pub address: String,
    pub asset: Asset,
    pub amount: Option<u64>,
    pub auth_mode: AuthMode,
    pub api_key: Option<String>,
    pub ip_address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueEntry {
    pub id: RequestId,
    pub request: FundRequest,
    pub status: RequestStatus,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub retries: u32,
}

impl QueueEntry {
    pub fn new(request: FundRequest) -> Self {
        Self {
            id: RequestId::new(),
            request,
            status: RequestStatus::Queued,
            created_at: chrono::Utc::now(),
            retries: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FundResponse {
    pub request_id: RequestId,
    pub status: RequestStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: String,
    pub retry_after: Option<u64>,
}
