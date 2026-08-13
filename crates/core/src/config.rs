use std::time::Duration;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct FaucetConfig {
    pub rpc_url: String,
    pub source_secret_key: String,

    #[serde(default = "default_listen_addr")]
    pub listen_addr: String,

    #[serde(default = "default_rate_limit")]
    pub rate_limit: RateLimitConfig,

    #[serde(default = "default_worker")]
    pub worker: WorkerConfig,

    #[serde(default)]
    pub api_keys: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct RateLimitConfig {
    #[serde(default = "default_account_daily_interactive")]
    pub account_daily_interactive: u32,

    #[serde(default = "default_account_daily_ci")]
    pub account_daily_ci: u32,

    #[serde(default = "default_ip_daily_interactive")]
    pub ip_daily_interactive: u32,

    #[serde(default = "default_ip_daily_ci")]
    pub ip_daily_ci: u32,

    #[serde(default = "default_cooldown_interactive")]
    pub cooldown_interactive: Duration,

    #[serde(default = "default_cooldown_ci")]
    pub cooldown_ci: Duration,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct WorkerConfig {
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,

    #[serde(default = "default_retry_base_delay")]
    pub retry_base_delay: Duration,
}

fn default_listen_addr() -> String {
    "0.0.0.0:8080".into()
}

fn default_rate_limit() -> RateLimitConfig {
    RateLimitConfig::default()
}

fn default_worker() -> WorkerConfig {
    WorkerConfig::default()
}

fn default_account_daily_interactive() -> u32 {
    5
}

fn default_account_daily_ci() -> u32 {
    20
}

fn default_ip_daily_interactive() -> u32 {
    20
}

fn default_ip_daily_ci() -> u32 {
    50
}

fn default_cooldown_interactive() -> Duration {
    Duration::from_secs(30)
}

fn default_cooldown_ci() -> Duration {
    Duration::from_secs(5)
}

fn default_max_retries() -> u32 {
    3
}

fn default_retry_base_delay() -> Duration {
    Duration::from_secs(2)
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            account_daily_interactive: default_account_daily_interactive(),
            account_daily_ci: default_account_daily_ci(),
            ip_daily_interactive: default_ip_daily_interactive(),
            ip_daily_ci: default_ip_daily_ci(),
            cooldown_interactive: default_cooldown_interactive(),
            cooldown_ci: default_cooldown_ci(),
        }
    }
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            max_retries: default_max_retries(),
            retry_base_delay: default_retry_base_delay(),
        }
    }
}
