---
name: Send emails inside the request
overview: Replace the fire-and-forget email task with an awaited, time-bounded send, and pad the enumeration-safe endpoints to a fixed minimum reply time so they still do not reveal whether an address has an account.
created_at: 2026-12-09T05:27:07Z
author: 5eedc0f106ffa0f60e750259c923a0e033e0ca2ec105367bfeb39fb98bc222b1
model: claude/claude-opus-5-5
machine: aura-rus761-5eed
todos:
- id: mailer
  content: Make Mailer::send_token awaited with timeout, add send_enumeration_safe and min_reply config, redact recipient in Resend errors
  status: pending
- id: handlers
  content: Update reset, resend, attach-email and sign-up handlers to await sending
  status: pending
- id: tests
  content: Unit tests for ordering, timeout, padding; integration test for reply ordering and equal shape/time
  status: pending
- id: ship
  content: fmt, clippy -D warnings, tests; changelog if present; git_ship
  status: pending
---

# Send emails inside the request

Replace the fire-and-forget email task with an awaited, time-bounded send, and pad the enumeration-safe endpoints to a fixed minimum reply time so they still do not reveal whether an address has an account.

## Todos

- [ ] Make Mailer::send_token awaited with timeout, add send_enumeration_safe and min_reply config, redact recipient in Resend errors
- [ ] Update reset, resend, attach-email and sign-up handlers to await sending
- [ ] Unit tests for ordering, timeout, padding; integration test for reply ordering and equal shape/time
- [ ] fmt, clippy -D warnings, tests; changelog if present; git_ship

<!-- end of generated header: edit below -->

## Problem

`Mailer::send_token` in `crates/zid-server/src/email/mod.rs` composes the email and `tokio::spawn`s the send, then the handler returns. On Vercel the instance may be frozen once the response is out, so the email can be lost with no log line.

## Change

- `Mailer::send_token` becomes `async` and awaits the send inside the request, wrapped in `tokio::time::timeout(EMAIL_SEND_TIMEOUT)` (3 s). Success logs `purpose`; failure or timeout logs `purpose`, the recipient's domain only, and the error. A new `EmailError::Timeout` variant names the bound. The Resend client's own reqwest timeout uses the same constant, and Resend error bodies have the recipient address redacted before they reach logs.
- New `Mailer::send_enumeration_safe(started, Option<IssuedEmailToken>)`: sends when a token was issued, then sleeps until `started + min_reply`. `min_reply` defaults to `ENUMERATION_SAFE_MIN_REPLY` (3.5 s: the send timeout plus room for the database work) and lives on `EmailConfig` so it can be tuned.
- Handlers: `request_password_reset` and `resend_verification` take `Instant::now()` at entry and call `send_enumeration_safe`. The settings email-attach finish (same answer whether or not the address was free) does the same. Sign-up verification awaits `send_token` (the address is already known to be new there).

## Decisions

- Padding to a fixed minimum rather than doing dummy work: the floor exceeds the worst-case send (timeout) so registered and unregistered addresses take the same time unless the database itself is slower than ~0.5 s.
- 3 s send timeout: Resend normally answers in well under a second; a timed-out email is logged as not sent and the user can ask again.
- No `waitUntil`-style background work: Vercel's container runtime gives Rust no such hook, so in-request sending is the reliable option.

## Tests

- Unit (`email/tests.rs`): `send_token` has delivered to the outbox when it returns (ordering); a hanging sender is cut off at the timeout (paused clock); `send_enumeration_safe` with and without a token both finish at exactly the floor (paused clock).
- Integration (`tests/integration/email_account.rs`): the reset email is already in the outbox when the HTTP reply arrives (no waiting), and the reply for a registered and an unregistered address has the same status and body and both take at least the floor.
