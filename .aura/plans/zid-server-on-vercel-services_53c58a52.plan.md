---
name: zid-server on Vercel Services
overview: Deploy zid-server as the single Vercel service through the Container runtime, with a catch-all public route, a Vercel cron job replacing the in-process cleanup loop, and a clear account of what does not fit serverless.
created_at: 2026-12-08T23:07:50Z
author: 7e6920ef8f148fbdbb54073192f516cc841bfdc3a303816a4288705a2941fe28
model: claude/claude-opus-5-5
machine: aura-rus727-7e69
todos:
- id: vercel-json
  content: 'Write vercel.json: container service zid_server, catch-all rewrite, daily cron'
  status: pending
- id: dockerfile
  content: Write crates/zid-server/Dockerfile and .dockerignore
  status: pending
- id: cron-endpoint
  content: Add api/cron.rs with CRON_SECRET check and route /cron/cleanup, with tests
  status: pending
- id: cleanup-move
  content: Move cleanup loop to lib.rs spawn_cleanup_task; main.rs gates on CRON_SECRET; serve_embedded always
  status: pending
- id: verify
  content: cargo fmt, clippy, test for zid-server; docker build if feasible
  status: pending
- id: ship
  content: Changelog check, git_ship, report with env vars and questions
  status: pending
---

# zid-server on Vercel Services

Deploy zid-server as the single Vercel service through the Container runtime, with a catch-all public route, a Vercel cron job replacing the in-process cleanup loop, and a clear account of what does not fit serverless.

## Todos

- [ ] Write vercel.json: container service zid_server, catch-all rewrite, daily cron
- [ ] Write crates/zid-server/Dockerfile and .dockerignore
- [ ] Add api/cron.rs with CRON_SECRET check and route /cron/cleanup, with tests
- [ ] Move cleanup loop to lib.rs spawn_cleanup_task; main.rs gates on CRON_SECRET; serve_embedded always
- [ ] cargo fmt, clippy, test for zid-server; docker build if feasible
- [ ] Changelog check, git_ship, report with env vars and questions

<!-- end of generated header: edit below -->

## Scope

Only `zid-server` is deployed. `zid-client` (CLI) and `zid-bin` (desktop) are clients that point at the server URL, so they are not services, and nothing calls between services: no bindings. Storage moves to Neon Postgres in parallel work by RUS728 (storage, `config.rs`, Cargo files); this plan stays out of those files.

## Runtime choice

Vercel's native Rust runtime wants one `vercel_runtime` handler binary per file under `api/`, which would mean rewriting the axum server. The Container runtime runs the existing binary unchanged as long as it listens on port 80 (or `$PORT`). A multi-stage `crates/zid-server/Dockerfile` builds `zid-server` from the workspace root and sets `BIND_ADDRESS=0.0.0.0:80`.

## vercel.json

- One service `zid_server` with `root: "./"` (the build needs the whole workspace), `runtime: "container"`, `entrypoint: "crates/zid-server/Dockerfile"`.
- One catch-all rewrite `/(.*)` to the service. A `/v1/` prefix alone would hide `/health`, `/ready` and `/.well-known/jwks.json`, which clients need. The service receives the original path, so no route changes.
- `crons`: `GET /cron/cleanup` once a day (`0 3 * * *`), the only schedule Hobby accepts.

## Cleanup as a cron job

- New `api/cron.rs`: `GET /cron/cleanup` checks `Authorization: Bearer $CRON_SECRET` in constant time, runs `cleanup_expired_data` once, returns the counts. 401 when the secret is unset or wrong.
- The background loop moves out of `AppState::new` into `pub fn spawn_cleanup_task` in `lib.rs`. `main.rs` starts it only when `CRON_SECRET` is unset (self-hosted); `serve_embedded` (desktop) always starts it.

## Reported, not changed

- SSE `/v1/events/stream` is a placeholder that never sends events; on Vercel it is cut at the function max duration and events would be per instance.
- The integrations endpoints trust `X-Client-Cert`/`X-Client-Cert-Fingerprint` headers; Vercel does no mTLS, so any caller can set them.
- Rate limiting is in memory per instance and, without trusted proxies, keys on the Vercel proxy IP.
