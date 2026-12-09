---
name: Make Resend email sending work live
overview: Fix the Resend client (missing User-Agent, which Resend now requires), send from the only domain with Resend DNS records, and expose a safe delivery diagnostic on /ready so the live cause is visible without Vercel logs; then land and retest live.
created_at: 2026-12-09T07:38:55Z
author: 33fae040056d4bf7675fa981805463058a60150b5987f5cfdc1a93bfbe56c500
model: claude/claude-opus-5-5
machine: aura-rus777-33fa
todos:
- id: resend-fix
  content: 'Resend client: User-Agent, error parsing, domain check'
  status: pending
- id: diagnostics
  content: SendOutcome + classifier, Mailer recording (memory + storage CF), domain-check cache
  status: pending
- id: ready
  content: /ready email_delivery block and default From zero.tech
  status: pending
- id: tests
  content: Unit and integration tests; fmt, clippy, test
  status: pending
- id: ship
  content: Ship via merge queue, wait for deploy
  status: pending
- id: live
  content: Live end-to-end test with disposable inbox and report
  status: pending
---

# Make Resend email sending work live

Fix the Resend client (missing User-Agent, which Resend now requires), send from the only domain with Resend DNS records, and expose a safe delivery diagnostic on /ready so the live cause is visible without Vercel logs; then land and retest live.

## Todos

- [ ] Resend client: User-Agent, error parsing, domain check
- [ ] SendOutcome + classifier, Mailer recording (memory + storage CF), domain-check cache
- [ ] /ready email_delivery block and default From zero.tech
- [ ] Unit and integration tests; fmt, clippy, test
- [ ] Ship via merge queue, wait for deploy
- [ ] Live end-to-end test with disposable inbox and report

<!-- end of generated header: edit below -->

## Findings from the audit

- Endpoint `POST https://api.resend.com/emails`, `Authorization: Bearer`, JSON body (`from`, `to` array, `subject`, `text`, `html`) all match the current docs. The send is awaited inside the request with a 3 s timeout, so it is not dropped when the response goes out.
- Bug: Resend's API reference now says every request must carry a `User-Agent` header or it is rejected with 403 (error 1010). reqwest sends none by default, and our client never sets one.
- Bug (config): the default From is `no-reply@zauth.zero.tech`, which has no Resend DNS records at all, so Resend can never verify it. `zero.tech` has a Resend DKIM key (`resend._domainkey.zero.tech`) and a `send.zero.tech` return path, so it is the only domain that can be verified in a Resend account.
- Rejections are only logged, and the log body is raw; nobody can read the logs.

## Changes

- `email/resend.rs`: set `User-Agent: zid-server/<version>`, parse Resend's error JSON (`name`, `message`, `statusCode`) into a short safe cause category (for example `from_domain_not_verified`, `invalid_api_key`, `testing_mode_own_address_only`, `missing_user_agent`, `rate_limit_exceeded`), and add a `GET /domains` check that reports the From domain's status in the key's account (`verified`, `pending`, `not_in_account`, `restricted_api_key`, ...).
- `email/diagnostics.rs` (new): the `SendOutcome` record (outcome, HTTP status, cause, unix time; never the key, address or raw message) and the cause classifier.
- `Mailer`: record the last send outcome in memory and in storage (new column family `email_delivery_status` in zid-storage, one fixed key), so `/ready` sees it from any instance; cache the domain check for 10 minutes.
- `/ready`: keep `email`, add `email_delivery: { from_domain, from_domain_status, last_send }`.
- Default From becomes `zID <no-reply@zero.tech>`; `EMAIL_FROM` still overrides.
- Tests: User-Agent sent, cause classification table, domain check against a mock, last-send recorded and readable, `/ready` shape in the integration test.

## Ship and verify

- fmt, clippy -D warnings, tests; ship through the merge queue; wait for the production deploy.
- On the live site: read `/ready`, sign up a throwaway disposable inbox, check the verification email and link, request a password reset and check that email; read `/ready` again for the last send outcome.
