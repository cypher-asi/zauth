---
name: 'Runbook: service-token production setup'
overview: Replace the six-step operator list with a short runbook and one script that does the terminal work, waits for the Vercel change, and proves zauth and zpay accept aura-gateway's token.
created_at: 2026-12-13T01:28:58Z
author: 6856358cbb80a18f6e39107822265aa365ef4965137c993839417b73791faf09
model: claude/claude-opus-5-5
machine: aura-eng217-6856
todos:
- id: script
  content: Write scripts/setup-aura-gateway-token.sh and lint it with bash -n / shellcheck
  status: pending
- id: doc
  content: Write docs/integration/service-token-setup.md and point service-clients.md at it
  status: pending
- id: verify
  content: Dry-run the script's zpay probes and jwt decoding against production read-only endpoints
  status: pending
- id: ship
  content: git_ship and report to COO11
  status: pending
---

# Runbook: service-token production setup

Replace the six-step operator list with a short runbook and one script that does the terminal work, waits for the Vercel change, and proves zauth and zpay accept aura-gateway's token.

## Todos

- [ ] Write scripts/setup-aura-gateway-token.sh and lint it with bash -n / shellcheck
- [ ] Write docs/integration/service-token-setup.md and point service-clients.md at it
- [ ] Dry-run the script's zpay probes and jwt decoding against production read-only endpoints
- [ ] git_ship and report to COO11

<!-- end of generated header: edit below -->

## What I found

- zauth production runs `ed74e3a` (current main), so service tokens and the `zpay` audience rename are live. `SERVICE_CLIENTS` is unset, so nothing uses them yet.
- zpay production keeps `auth_audience = "z-billing"`, `AURA_GATEWAY.identity_id = None` and the zauth redirect sign-in off. These are code constants in zpay's `settings.rs`, not console or env settings.
- zpay already refuses aura-gateway's old `x-api-key` (live probe: 401). aura-gateway `main` still sends the API key; its zauth client lives on zpay branch `aura/aura-gateway-zauth-handoff-eng201`, default audience `z-billing`, overridable with `ZAUTH_AUDIENCE`.
- zpay expects `iss = https://zauth.zero.tech`; zauth defaults to `https://zid.zero.tech`. The production value is unknown, so the script prints it and checks it against zpay.

## Changes

- `scripts/setup-aura-gateway-token.sh`: creates the identity (or reuses an existing `aura-gateway.credential`), prints the `SERVICE_CLIENTS` value, waits until zauth issues a `zpay` token, prints `aud`/`iss`/`sub`/lifetime, and checks zpay (`/operator/api/session`: 403 means the token is accepted; `/v1/usage/check`: 403 means the identity is not allowed yet). It never prints the token or the key, and it can be re-run.
- `docs/integration/service-token-setup.md`: the short runbook. One sentence on what and why, three user steps naming where each happens, the agent-side work, and plain answers to "what breaks if I do nothing" and "is AUTH_AUDIENCE urgent".
- `docs/integration/service-clients.md`: replace the operator list with a link to the runbook, so there is only one list.

## Decisions

- Keep audience `zpay` everywhere and change zpay (one line, shipped in the same PR as the identity UUID), rather than going back to `z-billing` in zauth.
- Vercel stays a dashboard step: the script doesn't write production env vars.
