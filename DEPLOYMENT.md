# Deployment Guide

This project has two parts deployed to different hosts:

| Component | Host | URL (set after deploy) |
|-----------|------|----------------------|
| `crates/` backend (`faucet-worker` binary) | Render | — |
| `dashboard/` (Next.js) | Netlify | — |

**The backend must be deployed first** because the frontend needs its live URL, and CORS then needs the frontend URL fed back to the backend.

---

## Prerequisites

1. A **Render** account (https://dashboard.render.com)
2. A **Netlify** account connected to the GitHub repo (https://app.netlify.com)
3. A **dedicated production keypair** for the faucet (never reuse a local dev keypair):

   ```bash
   # Generate a new keypair
   soroban keys generate --network testnet --output faucet-prod

   # Fund it via Friendbot
   curl "https://friendbot.stellar.org/?addr=$(soroban keys address faucet-prod)"
   ```

   Save the secret key — you'll paste it into Render's dashboard below.

---

## Step 1 — Deploy Backend to Render

1. **Create the Render service:**
   - Go to https://dashboard.render.com → **New** → **Blueprint**
   - Connect the GitHub repo
   - Render will detect `render.yaml` at the repo root and create the service

2. **Set secrets in Render's dashboard** (Settings → Environment):
   - `FAUCET_SECRET_KEY` — paste the production keypair secret from the prerequisite step above. **Never put this in the repo.**

3. **Trigger a deploy.** Render runs `cargo build --release --bin faucet-worker` and starts the binary.

4. **Note the live URL** — Render assigns a URL like `https://soroban-faucet-hub.onrender.com`. You'll need it in Step 2.

> **Runtime note:** Render injects a `PORT` env var. The binary reads `PORT` first and falls back to `LISTEN_ADDR` for local dev. No manual mapping is needed.

---

## Step 2 — Deploy Frontend to Netlify

1. **Connect the repo in Netlify:**
   - Go to https://app.netlify.com → **Add new site** → **Import an existing project**
   - Select GitHub, pick the `soroban-faucet-hub` repo
   - Netlify detects `netlify.toml` at the repo root and auto-fills:
     - Base directory: `dashboard`
     - Build command: `npm run build`
     - Publish directory: `.next`

2. **Set the environment variable** (Site settings → Build & deploy → Environment):
   - `NEXT_PUBLIC_API_URL` = the Render URL from Step 1 (e.g. `https://soroban-faucet-hub.onrender.com`)

3. **Trigger a deploy.** Netlify builds the Next.js dashboard using `@netlify/plugin-nextjs`.

4. **Note the live URL** — Netlify assigns a URL like `https://soroban-faucet-hub.netlify.app`. You'll need it in Step 3.

---

## Step 3 — Update CORS on the Backend

The backend restricts cross-origin requests via the `ALLOWED_ORIGIN` env var.

1. Go back to **Render** dashboard → your service → **Settings** → **Environment**
2. Add: `ALLOWED_ORIGIN` = the Netlify URL from Step 2 (e.g. `https://soroban-faucet-hub.netlify.app`)
3. **Redeploy** the service (Render will restart the binary with the new env var)

After this, the Netlify frontend can make API calls to the Render backend.

---

## Environment Variables Reference

### Render (backend)

| Variable | Source | Description |
|----------|--------|-------------|
| `FAUCET_SECRET_KEY` | **Manual** (secret) | Stellar secret key for the faucet account |
| `STELLAR_RPC_URL` | `render.yaml` default | Soroban RPC endpoint |
| `ALLOWED_ORIGIN` | **Manual** (after frontend deploy) | CORS allowed origin (Netlify URL) |
| `RUST_LOG` | `render.yaml` default | Log level (`info`) |
| `PORT` | **Auto-injected** by Render | Listen port (handled automatically) |

### Netlify (frontend)

| Variable | Source | Description |
|----------|--------|-------------|
| `NEXT_PUBLIC_API_URL` | **Manual** | Backend API base URL (Render URL) |

---

## Order of Operations (Quick Reference)

```
1. Deploy backend  →  get Render URL
2. Deploy frontend →  set NEXT_PUBLIC_API_URL, get Netlify URL
3. Update backend  →  set ALLOWED_ORIGIN to Netlify URL, redeploy
```

---

## Local Development

For local dev, no extra configuration is needed:

- Backend: `LISTEN_ADDR` defaults to `0.0.0.0:8080`, CORS allows `localhost:3000` and `localhost:3099`
- Frontend: `NEXT_PUBLIC_API_URL` defaults to `http://localhost:3000` (set in `.env.local`)
