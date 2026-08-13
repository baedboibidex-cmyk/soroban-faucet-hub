use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use dashmap::DashMap;
use tokio::sync::Mutex;

use crate::config::RateLimitConfig;
use crate::queue::AuthMode;

struct WindowEntry {
    timestamps: Vec<chrono::DateTime<chrono::Utc>>,
}

struct AccountTracker {
    windows: HashMap<AuthMode, WindowEntry>,
    last_request: Option<chrono::DateTime<chrono::Utc>>,
}

impl AccountTracker {
    fn new() -> Self {
        let mut windows = HashMap::new();
        windows.insert(
            AuthMode::Interactive,
            WindowEntry {
                timestamps: Vec::new(),
            },
        );
        windows.insert(
            AuthMode::ApiKey,
            WindowEntry {
                timestamps: Vec::new(),
            },
        );
        Self {
            windows,
            last_request: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum RateLimitResult {
    Allowed,
    Denied {
        reason: String,
        retry_after: Duration,
    },
}

#[derive(Clone)]
pub struct RateLimiter {
    config: RateLimitConfig,
    account_trackers: Arc<DashMap<String, Arc<Mutex<AccountTracker>>>>,
    ip_trackers: Arc<DashMap<String, Arc<Mutex<WindowEntry>>>>,
}

impl RateLimiter {
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            config,
            account_trackers: Arc::new(DashMap::new()),
            ip_trackers: Arc::new(DashMap::new()),
        }
    }

    pub async fn check_rate_limit(
        &self,
        address: &str,
        ip: &str,
        auth_mode: AuthMode,
    ) -> RateLimitResult {
        let now = chrono::Utc::now();
        let window = chrono::Duration::hours(24);

        // Check per-account daily limit
        let account_limit = match auth_mode {
            AuthMode::Interactive => self.config.account_daily_interactive,
            AuthMode::ApiKey => self.config.account_daily_ci,
        };

        let account_tracker = self
            .account_trackers
            .entry(address.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(AccountTracker::new())))
            .clone();

        {
            let mut tracker = account_tracker.lock().await;

            // Clean old entries from the window
            let window_start = now - window;
            tracker
                .windows
                .get_mut(&auth_mode)
                .unwrap()
                .timestamps
                .retain(|t| *t > window_start);

            let count = tracker.windows[&auth_mode].timestamps.len() as u32;

            if count >= account_limit {
                let oldest = tracker.windows[&auth_mode]
                    .timestamps
                    .first()
                    .copied()
                    .unwrap_or(now);
                let retry_after = (oldest + window - now).num_seconds().max(0) as u64;
                return RateLimitResult::Denied {
                    reason: format!(
                        "Account daily limit reached ({}/{} for {} mode)",
                        count,
                        account_limit,
                        auth_mode_str(auth_mode)
                    ),
                    retry_after: Duration::from_secs(retry_after),
                };
            }

            // Check cooldown
            let cooldown = match auth_mode {
                AuthMode::Interactive => self.config.cooldown_interactive,
                AuthMode::ApiKey => self.config.cooldown_ci,
            };

            if let Some(last) = tracker.last_request {
                let elapsed = now - last;
                if elapsed < chrono::Duration::from_std(cooldown).unwrap() {
                    let retry_after = cooldown - elapsed.to_std().unwrap();
                    return RateLimitResult::Denied {
                        reason: "Cooldown period not elapsed".into(),
                        retry_after,
                    };
                }
            }
        }

        // Check per-IP daily limit
        let ip_limit = match auth_mode {
            AuthMode::Interactive => self.config.ip_daily_interactive,
            AuthMode::ApiKey => self.config.ip_daily_ci,
        };

        let ip_tracker = self
            .ip_trackers
            .entry(ip.to_string())
            .or_insert_with(|| {
                Arc::new(Mutex::new(WindowEntry {
                    timestamps: Vec::new(),
                }))
            })
            .clone();

        {
            let mut tracker = ip_tracker.lock().await;

            let window_start = now - window;
            tracker.timestamps.retain(|t| *t > window_start);

            let count = tracker.timestamps.len() as u32;

            if count >= ip_limit {
                let oldest = tracker.timestamps.first().copied().unwrap_or(now);
                let retry_after = (oldest + window - now).num_seconds().max(0) as u64;
                return RateLimitResult::Denied {
                    reason: format!("IP daily limit reached ({}/{})", count, ip_limit),
                    retry_after: Duration::from_secs(retry_after),
                };
            }
        }

        RateLimitResult::Allowed
    }

    pub async fn record_request(&self, address: &str, ip: &str, auth_mode: AuthMode) {
        let now = chrono::Utc::now();

        // Record in account tracker
        let account_tracker = self
            .account_trackers
            .entry(address.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(AccountTracker::new())))
            .clone();

        {
            let mut tracker = account_tracker.lock().await;
            tracker
                .windows
                .get_mut(&auth_mode)
                .unwrap()
                .timestamps
                .push(now);
            tracker.last_request = Some(now);
        }

        // Record in IP tracker
        let ip_tracker = self
            .ip_trackers
            .entry(ip.to_string())
            .or_insert_with(|| {
                Arc::new(Mutex::new(WindowEntry {
                    timestamps: Vec::new(),
                }))
            })
            .clone();

        {
            let mut tracker = ip_tracker.lock().await;
            tracker.timestamps.push(now);
        }
    }
}

fn auth_mode_str(mode: AuthMode) -> &'static str {
    match mode {
        AuthMode::Interactive => "interactive",
        AuthMode::ApiKey => "ci",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn test_config() -> RateLimitConfig {
        RateLimitConfig {
            account_daily_interactive: 3,
            account_daily_ci: 10,
            ip_daily_interactive: 5,
            ip_daily_ci: 20,
            cooldown_interactive: Duration::from_secs(1),
            cooldown_ci: Duration::from_millis(100),
        }
    }

    #[tokio::test]
    async fn test_allows_within_daily_limit() {
        let limiter = RateLimiter::new(test_config());
        for _ in 0..3 {
            let result = limiter
                .check_rate_limit("addr1", "1.2.3.4", AuthMode::Interactive)
                .await;
            assert!(
                matches!(result, RateLimitResult::Allowed),
                "Expected Allowed, got {:?}",
                result
            );
            limiter
                .record_request("addr1", "1.2.3.4", AuthMode::Interactive)
                .await;
            // Wait for cooldown to elapse
            tokio::time::sleep(Duration::from_millis(1100)).await;
        }
    }

    #[tokio::test]
    async fn test_denies_at_daily_limit() {
        let limiter = RateLimiter::new(test_config());
        for _ in 0..3 {
            limiter
                .check_rate_limit("addr1", "1.2.3.4", AuthMode::Interactive)
                .await;
            limiter
                .record_request("addr1", "1.2.3.4", AuthMode::Interactive)
                .await;
            tokio::time::sleep(Duration::from_millis(1100)).await;
        }
        // 4th request should be denied
        let result = limiter
            .check_rate_limit("addr1", "1.2.3.4", AuthMode::Interactive)
            .await;
        assert!(
            matches!(result, RateLimitResult::Denied { .. }),
            "Expected Denied, got {:?}",
            result
        );
    }

    #[tokio::test]
    async fn test_different_accounts_independent() {
        let limiter = RateLimiter::new(test_config());
        for _ in 0..3 {
            limiter
                .check_rate_limit("addr1", "1.2.3.4", AuthMode::Interactive)
                .await;
            limiter
                .record_request("addr1", "1.2.3.4", AuthMode::Interactive)
                .await;
            tokio::time::sleep(Duration::from_millis(1100)).await;
        }
        // addr1 is at limit, but addr2 should be fine
        let result = limiter
            .check_rate_limit("addr2", "1.2.3.4", AuthMode::Interactive)
            .await;
        assert!(
            matches!(result, RateLimitResult::Allowed),
            "Expected Allowed for addr2, got {:?}",
            result
        );
    }

    #[tokio::test]
    async fn test_per_ip_limit_with_different_accounts() {
        let config = RateLimitConfig {
            account_daily_interactive: 100,
            ip_daily_interactive: 3,
            ..test_config()
        };
        let limiter = RateLimiter::new(config);
        for i in 0..3 {
            let addr = format!("addr{}", i);
            limiter
                .check_rate_limit(&addr, "1.2.3.4", AuthMode::Interactive)
                .await;
            limiter
                .record_request(&addr, "1.2.3.4", AuthMode::Interactive)
                .await;
        }
        // IP is at limit
        let result = limiter
            .check_rate_limit("addr99", "1.2.3.4", AuthMode::Interactive)
            .await;
        assert!(
            matches!(result, RateLimitResult::Denied { .. }),
            "Expected Denied for IP limit, got {:?}",
            result
        );
    }

    #[tokio::test]
    async fn test_cooldown_enforced() {
        let limiter = RateLimiter::new(test_config());
        limiter
            .check_rate_limit("addr1", "1.2.3.4", AuthMode::Interactive)
            .await;
        limiter
            .record_request("addr1", "1.2.3.4", AuthMode::Interactive)
            .await;

        // Immediate second request should hit cooldown
        let result = limiter
            .check_rate_limit("addr1", "1.2.3.4", AuthMode::Interactive)
            .await;
        assert!(
            matches!(result, RateLimitResult::Denied { .. }),
            "Expected Denied for cooldown, got {:?}",
            result
        );
    }

    #[tokio::test]
    async fn test_ci_mode_independent_limits() {
        let config = RateLimitConfig {
            account_daily_interactive: 2,
            account_daily_ci: 10,
            ip_daily_interactive: 3,
            ip_daily_ci: 20,
            cooldown_interactive: Duration::from_secs(10),
            cooldown_ci: Duration::from_millis(100),
        };
        let limiter = RateLimiter::new(config);

        // Exhaust interactive limit
        for _ in 0..2 {
            limiter
                .check_rate_limit("addr1", "1.2.3.4", AuthMode::Interactive)
                .await;
            limiter
                .record_request("addr1", "1.2.3.4", AuthMode::Interactive)
                .await;
            tokio::time::sleep(Duration::from_millis(1100)).await;
        }

        // CI mode should still work
        let result = limiter
            .check_rate_limit("addr1", "1.2.3.4", AuthMode::ApiKey)
            .await;
        assert!(
            matches!(result, RateLimitResult::Allowed),
            "Expected Allowed for CI mode, got {:?}",
            result
        );
    }
}
