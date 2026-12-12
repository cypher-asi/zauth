---
name: zauth service tokens for z-billing (zpay handoff)
overview: 'Land zpay''s handoff in zauth: cherry-pick ENG184''s OAuth authorization code + PKCE commit and ENG202''s service-token commit as one merge queue entry, verify the full CI gates locally, fill the API reference gaps, and ship.'
created_at: 2026-12-12T18:49:51Z
author: 1ee503fa6a6cfc58865b392f16b8fca4b0d2c0e61ee579aa89017132d694d02d
machine: local
todos:
- id: cherry-pick
  content: Start branch and cherry-pick 853ce18 then a4db522
  status: completed
- id: gates
  content: Run fmt, clippy and full workspace tests (OpenSSL 3 env if needed); fix failures
  status: completed
- id: split-tests
  content: Split zid-sessions service_sessions tests under 500 lines
  status: completed
- id: web
  content: Run web lint, typecheck and tests for the /oauth/authorize page
  status: completed
- id: docs
  content: Add OAuth server routes and service-token introspection notes to docs/api/v1-reference.md
  status: completed
- id: ship
  content: Re-run gates and git_ship as one queue entry
  status: in_progress
---

# zauth service tokens for z-billing (zpay handoff)

Land zpay's handoff in zauth: cherry-pick ENG184's OAuth authorization code + PKCE commit and ENG202's service-token commit as one merge queue entry, verify the full CI gates locally, fill the API reference gaps, and ship.

## Todos

- [x] Start branch and cherry-pick 853ce18 then a4db522
- [x] Run fmt, clippy and full workspace tests (OpenSSL 3 env if needed); fix failures
- [x] Split zid-sessions service_sessions tests under 500 lines
- [x] Run web lint, typecheck and tests for the /oauth/authorize page
- [x] Add OAuth server routes and service-token introspection notes to docs/api/v1-reference.md
- [~] Re-run gates and git_ship as one queue entry

<!-- end of generated header: edit below -->

## What the handoff asks for

The brief is `/home/n3o/code/zpay/docs/handoffs/zauth-service-tokens.md`. The work is already written as zauth commits on the public zpay branch `aura/zauth-service-tokens-handoff-eng202`: `853ce18` (OAuth authorization code + PKCE: `OAUTH_CLIENTS`, `/oauth/authorize`, `/v1/oauth/token`) and `a4db522` (service tokens: `SERVICE_CLIENTS`, optional `audience` on `POST /v1/auth/login/machine`, audience-preserving refresh, introspection of service tokens, a `service_sessions` column family, and the `zid-client` commands `create-service-identity` and `service-token`). The third commit, `0ae2d86`, only adds `PR.md`; its text is the PR description and the file must not be committed.

I already fetched the branch into this worktree and checked with `git merge-tree` that both commits apply to current `main` (`e7998e1`) with no conflicts. The full suite was never run by #zpay, so the real work here is verification and fixing whatever the full gates turn up.

## How it will be built

- Start a fresh branch with `git_start_task`, then `git cherry-pick 853ce18 a4db522` so authorship and messages are kept, in that order.
- Build and run the three gates: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings` (workspace) and `cargo test --workspace`. If `openssl-sys` rejects the system OpenSSL 4.x, set `OPENSSL_LIB_DIR=/usr/lib/openssl-3` and `OPENSSL_INCLUDE_DIR=/usr/include/openssl-3` for these commands only. Postgres tests use zid-storage's harness, which starts or reuses its Docker container (`zid-test-postgres` is already running); RocksDB stays off.
- Fix any failure in a follow-up commit on the same branch, keeping the handoff's behaviour unchanged.
- `crates/zid-sessions/src/tests/service_sessions.rs` comes in at 511 lines, over the repo's 500-line rule. Split it into a `service_sessions/` test module directory (for example sign-in and claims in one file, refresh, introspection and revocation in another) without changing any test.
- The PKCE commit also touches `web/` (an `/oauth/authorize` page and its tests), and CI runs the web job, so run `npm run lint`, `npm run typecheck` and `npm test` in `web/` as well, after `npm ci` if needed.

## Docs

The service-token commit adds `docs/integration/service-clients.md`, a README row and the `audience` field and refresh note in `docs/api/v1-reference.md`; the PKCE commit adds `docs/integration/oauth-clients.md`. The API reference still lacks two things, which I will add:

- A short section for the authorization server routes `GET /v1/oauth/authorize/check`, `POST /v1/oauth/authorize` and `POST /v1/oauth/token`, with request and response fields taken from the code, linking to `oauth-clients.md`.
- A note under `POST /v1/auth/introspect` that it is the only route accepting service and OAuth client tokens, and that registered services are exempt from the per-identity limit; plus table-of-contents entries.

## Shipping

Both commits plus the fixes and docs go out as a single `git_ship` entry, as the handoff's decisions require. The commit message for the ship summarises the PR.md text. There is no `changelog.d/` folder in this repo, so no changelog entry. No migration is needed (new column families are rows in `zid_kv`), and nothing changes in production until `SERVICE_CLIENTS` is set.

## Decisions

- Cherry-pick the handoff's commits rather than reimplementing, as the brief instructs; land them as one queue entry.
- Keep machine-key challenge sign-in with an `audience` field instead of an OAuth `client_credentials` grant, as the handoff designed and justified.
- Steps A to D (creating aura-gateway's identity, setting `SERVICE_CLIENTS` in Vercel, aura-gateway secrets, the token check) are user-only and are not done here; the report tells the user and #zpay exactly what to run.
- Nothing in the zpay repo is changed.

## What could go wrong

The cherry-picks applied to `07a7dc6`; anything merged since (profile fields, plan docs) could break compilation or tests even without textual conflicts, for example new `AppState` or config fields constructed in tests. Those get fixed on the branch. If the queue reports a conflict with another entry, pull `main`, resolve and ship again.
