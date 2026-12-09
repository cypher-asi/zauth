---
name: 'Low 18: integration defaults'
overview: 'Close the three open defaults in integrations: an empty namespace filter no longer means every namespace, SSE streams recheck their key and are capped per service, and webhook signatures cover a fresh delivery-time timestamp plus the raw body.'
created_at: 2026-12-09T19:49:35Z
author: ad41de2ba051f0e01e99fad24edebddb699b3d9556dc0ff60601875c14d49f63
model: claude/claude-opus-5-5
machine: aura-rus795-ad41
todos:
- id: ns
  content: 'Namespace filter: all_namespaces flag, sentinel, validation, callers, tests'
  status: pending
- id: sse
  content: 'SSE stream: key recheck per poll, per-service cap, tests'
  status: pending
- id: hook
  content: Webhook signing with delivery-time timestamp over raw body, retry test, docs
  status: pending
- id: ship
  content: fmt, clippy, tests, changelog, git_ship
  status: pending
---

# Low 18: integration defaults

Close the three open defaults in integrations: an empty namespace filter no longer means every namespace, SSE streams recheck their key and are capped per service, and webhook signatures cover a fresh delivery-time timestamp plus the raw body.

## Todos

- [ ] Namespace filter: all_namespaces flag, sentinel, validation, callers, tests
- [ ] SSE stream: key recheck per poll, per-service cap, tests
- [ ] Webhook signing with delivery-time timestamp over raw body, retry test, docs
- [ ] fmt, clippy, tests, changelog, git_ship

<!-- end of generated header: edit below -->

## Namespace filter

- `RegisterServiceRequest` gets `all_namespaces: bool`. Registration refuses an empty list without the flag, the flag combined with a list, and nil/sentinel ids in a list (`Error::InvalidNamespaceFilter`, 400 at the admin API).
- Stored layout of `IntegrationService` stays the same (bincode, existing rows must decode): "all namespaces" is stored as the single sentinel `ALL_NAMESPACES` (`Uuid::from_u128(u128::MAX)`, never a v4 id) in `namespace_filter`. `IntegrationService::all_namespaces()` / `covers_namespace()` replace the `is_empty()` checks in `should_deliver_event` and `events_after`.
- Existing stored services with an empty filter now receive nothing (safe default, no migration); an admin re-registers with `all_namespaces: true` or a list. Documented in code.
- Admin API `RegisterIntegrationRequest` gets `all_namespaces` (default false); zid-prove admin suite passes `all_namespaces: true`.

## SSE stream

- Move the stream to `api/event_stream.rs`. The stream keeps the presented API key and calls `authenticate_api_key` before every storage poll; failure closes the stream (refreshes the service record on success).
- `EventStreamSlots` in `AppState`: per-service counter with an RAII slot released when the stream drops; over the cap (default 5, `SSE_MAX_STREAMS_PER_SERVICE`) the request gets 429.

## Webhook signature

- `sign_webhook(timestamp, body, secret)` signs `{timestamp}.{raw body}`; `verify_webhook_signature(timestamp, body, signature, secret, now)` also refuses timestamps outside `WEBHOOK_TIMESTAMP_TOLERANCE_SECS` (300).
- `deliver_webhook` serialises the body once, signs it with the attempt time (the drain's clock), and sends those exact bytes; `X-ZeroAuth-Timestamp` is that time. Drain gets a crate-private `drain_webhooks_at(now, ..)` for tests.
- Update docs/spec header table for the timestamp meaning.

## Tests

- Empty filter refused; flag+list refused; legacy empty stored filter gets nothing; all-namespaces works.
- Revoked key closes the stream; cap enforced and released on drop.
- Retried delivery (drain at t and t+120 against a capturing sink) carries a fresh timestamp and a signature that verifies over the received body.
