# Rate Limits

This document describes the rate-limiting rules enforced by the Soroban Faucet Hub.

## Overview

The faucet enforces two independent layers of rate limiting:

1. **Per-account limits** — prevent a single address from draining the faucet
2. **Per-IP limits** — prevent a single IP from spinning up many accounts to bypass per-account limits

Each layer has separate limits for **interactive** (human via dashboard) and **CI/API-key** (automated pipeline) request modes.

## Default Limits

### Interactive Mode (unauthenticated, dashboard use)

| Rule | Value | Rationale |
|------|-------|-----------|
| Daily cap per account | 5 requests | Humans rarely need more than a few test accounts per day |
| Daily cap per IP | 20 requests | Allows a small team behind one NAT to work simultaneously |
| Cooldown per account | 30 seconds | Prevents rapid-fire abuse while staying tolerable for manual testing |

### CI/API-Key Mode (authenticated via `x-api-key` header)

| Rule | Value | Rationale |
|------|-------|-----------|
| Daily cap per account | 20 requests | CI pipelines often create multiple test accounts per run |
| Daily cap per IP | 50 requests | CI runners may share IPs; higher cap accommodates this |
| Cooldown per account | 5 seconds | Fast enough for sequential test setup, prevents key-leak abuse |

## Configuration

All limits are configurable via environment variables or a JSON config file:

```bash
# Environment variables
ACCOUNT_DAILY_INTERACTIVE=5
ACCOUNT_DAILY_CI=20
IP_DAILY_INTERACTIVE=20
IP_DAILY_CI=50
COOLDOWN_INTERACTIVE_SECS=30
COOLDOWN_CI_SECS=5

# Or via config file
FAUCET_CONFIG=config.json
```

Example `config.json`:
```json
{
  "rpc_url": "https://soroban-testnet.stellar.org",
  "source_secret_key": "S...",
  "listen_addr": "0.0.0.0:8080",
  "rate_limit": {
    "account_daily_interactive": 5,
    "account_daily_ci": 20,
    "ip_daily_interactive": 20,
    "ip_daily_ci": 50,
    "cooldown_interactive_secs": 30,
    "cooldown_ci_secs": 5
  },
  "api_keys": ["your-ci-api-key-here"]
}
```

## Anti-Abuse Design

### Why separate per-account and per-IP limits?

A common attack vector: create many Stellar addresses from a single IP to bypass per-account limits. The per-IP limit closes this gap. Even if an attacker creates 100 accounts, they're still bound by the IP daily cap.

### Why enforce cooldowns?

Without cooldowns, an attacker could submit requests at maximum throughput (e.g., 1000/second), overwhelming the faucet source account's balance and network fees. The cooldown ensures minimum time between drips.

### Why separate interactive vs CI mode?

Interactive users (humans via dashboard) should have tight limits to prevent abuse. CI pipelines legitimately need to fund multiple test accounts per run but should still be capped to prevent leaked API keys from draining the faucet.

## Monitoring

Rate limit violations are logged with the following fields:

- `address`: the Stellar address that was rate-limited
- `ip`: the client IP
- `mode`: `interactive` or `ci`
- `reason`: why the request was denied (daily cap or cooldown)
- `retry_after`: seconds until the next request would be allowed
