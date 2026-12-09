---
name: 'M2+M3: global IPv6 /64 bucket and enumeration-safe email sign-up'
overview: 'Bucket the global per-IP limit by IPv6 /64, put sign-up routes and POST /v1/identity in a per-IP class, and make email sign-up answer every address the same: the account is only created once the address owner opens the emailed link, so a taken address gets an "account exists" email and pending sign-ups expire with their link.'
created_at: 2026-12-09T17:00:15Z
author: 241244d24b5f6fdc3de119892b9321f9299aa5b0e914edd21101aef6b00b47bb
model: claude/claude-opus-5-5
machine: aura-rus786-2412
todos:
- id: m2
  content: Bucket the global per-IP limit with client_bucket in rate_limit_middleware
  status: pending
- id: limits
  content: Add sign_up per-IP class for email register init/finish and POST /v1/identity
  status: pending
- id: core
  content: 'zid-methods: CompleteSignUp/AccountExists purposes, start_email_sign_up, completion on verify, unit tests'
  status: pending
- id: server
  content: 'zid-server: finish handler answers 202 enumeration-safe, templates, route tests'
  status: pending
- id: itests
  content: 'Integration tests: helper via verify+login, fix existing, add M2/M3 regression tests'
  status: pending
- id: prove
  content: 'zid-prove: email suite for new contract, downstream uses wallet-managed identity'
  status: pending
- id: web
  content: 'Web: sign-up page shows check-your-email; README endpoint line'
  status: pending
- id: ship
  content: fmt, clippy, tests; ship through merge queue
  status: pending
---

# M2+M3: global IPv6 /64 bucket and enumeration-safe email sign-up

Bucket the global per-IP limit by IPv6 /64, put sign-up routes and POST /v1/identity in a per-IP class, and make email sign-up answer every address the same: the account is only created once the address owner opens the emailed link, so a taken address gets an "account exists" email and pending sign-ups expire with their link.

## Todos

- [ ] Bucket the global per-IP limit with client_bucket in rate_limit_middleware
- [ ] Add sign_up per-IP class for email register init/finish and POST /v1/identity
- [ ] zid-methods: CompleteSignUp/AccountExists purposes, start_email_sign_up, completion on verify, unit tests
- [ ] zid-server: finish handler answers 202 enumeration-safe, templates, route tests
- [ ] Integration tests: helper via verify+login, fix existing, add M2/M3 regression tests
- [ ] zid-prove: email suite for new contract, downstream uses wallet-managed identity
- [ ] Web: sign-up page shows check-your-email; README endpoint line
- [ ] fmt, clippy, tests; ship through merge queue

<!-- end of generated header: edit below -->

## M2: global limit per /64

`rate_limit_middleware` passes `client_bucket(&ip)` (already used by the per-route limiter) to `check_ip_rate_limit`, so every address in one IPv6 /64 shares the 100/min window and one counter row. A regression test in `tests/integration/http_hardening.rs` trusts 127.0.0.1 as a proxy, rotates `X-Forwarded-For` through one /64 until 429, and checks another /64 still passes.

## M3: sign-up per-IP class

New class `sign_up` in `ip_limits.rs` (20 requests per hour per IP or /64) covering `POST /v1/identity/email/register/init`, `.../finish` and `POST /v1/identity`. Init+finish is two requests, so one IP can start about ten email sign-ups an hour; zid-prove makes about seven such requests per run.

## M3: indistinguishable sign-up (deferred creation)

A sign-up response that signs a new address in can never look like the response for a taken address, so finish no longer creates the account or a session:

- `finish` checks the OPAQUE upload, then for a free address issues a `CompleteSignUp` email token carrying the password file (and optional namespace name); for a claimed address it issues an `AccountExists` notice instead. Both answer `202 {"status":"accepted"}` after `Mailer::send_enumeration_safe`'s fixed minimum time, the same as reset/resend.
- Opening the link (`POST /v1/auth/email/verify`) creates the identity, its verified email credential and links in one insert-only transaction (first redeemer wins). The user then signs in with email and password; the web Verify page already says so.
- Nothing is claimed before verification, so a squatter holds nothing; a pending sign-up expires with its 24h token and the existing cleanup cron removes it. Each attempt gets its own token (random attempt id), so one person's attempt never cancels another's.
- New purposes are appended to `EmailTokenPurpose` (bincode-compatible). The namespace name travels inside `pending_opaque_record` as a small serialized struct, so `EmailToken`'s stored shape does not change.
- Emails: `CompleteSignUp` links to `/verify-email`; `AccountExists` says the address already has an account, points to sign-in and password reset, and carries no link token.

## Decisions

- Legacy unverified accounts (created before this change, likely including real users since email delivery only just went live) are not expired automatically: deleting them could strip real users' sign-in. Their owners can still reclaim via password reset. Only the new pending sign-ups expire.
- Verification does not sign the user in (a mailed link stays a one-purpose token); they sign in with their password.
- The web sign-up page shows "check your email" instead of signing in (small TS change in `EmailSignUp.tsx` / `flows/account.ts` / `api/zid.ts`, kept in this PR so sign-up is never broken on main).
- zid-prove's email suite can no longer get a live managed email identity (example.com inbox); it checks the new contract (new and repeated sign-up answer identically, no login before verification), and the downstream suites use a wallet-managed identity instead.

## Tests

- zid-methods unit tests: new vs taken address both return a token with the same shape and write no identity; completion creates a verified identity; racing completions have one winner; an attacker's pending sign-up does not block the owner; expired pending tokens are refused and cleaned up, and the address stays free.
- zid-server: route table for the new class; templates for the two new purposes.
- Integration: sign-up for a taken vs new address gives identical status/body and the right emails; sign-up limited per IP; existing tests move to the verify-then-login helper.
