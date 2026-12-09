---
name: Fix M8 event-feed gaps and webhook SSRF
overview: Make event publication atomic so pollers can never skip a sequence, and lock webhook delivery down to public addresses with no redirects and a pinned resolved IP.
created_at: 2026-12-09T19:30:28Z
author: bc3713e93ffe50f7cb3f39da2d15026f31bbf18c68fc7509d7c8ca0a473d1f9f
model: claude/claude-opus-5-5
machine: aura-rus792-bc37
todos:
- id: m8
  content: Atomic publish (insert event + counter in one batch) with retry, docs, and out-of-order publish test
  status: pending
- id: ssrf-policy
  content: webhook_target.rs address/host policy used by validate_webhook_url, with table tests
  status: pending
- id: ssrf-delivery
  content: 'deliver_webhook: resolve+check+pin, no redirects, no proxy; map forbidden/3xx to client error; tests'
  status: pending
- id: ship
  content: fmt, clippy -D warnings, tests, git_ship and follow the merge queue
  status: pending
---

# Fix M8 event-feed gaps and webhook SSRF

Make event publication atomic so pollers can never skip a sequence, and lock webhook delivery down to public addresses with no redirects and a pinned resolved IP.

## Todos

- [ ] Atomic publish (insert event + counter in one batch) with retry, docs, and out-of-order publish test
- [ ] webhook_target.rs address/host policy used by validate_webhook_url, with table tests
- [ ] deliver_webhook: resolve+check+pin, no redirects, no proxy; map forbidden/3xx to client error; tests
- [ ] fmt, clippy -D warnings, tests, git_ship and follow the merge queue

<!-- end of generated header: edit below -->

## M8: atomic event publication

`publish_event` currently claims a sequence with compare-and-swap and writes the event later, so event N+1 can be visible before N. The fix writes both in one batch: read the namespace counter C, then commit a batch that `insert`s the event at `C+1` (insert-if-absent) and puts the counter to `C+1`. A racing publisher that took `C+1` first makes the insert fail with `AlreadyExists`, and the loser re-reads the counter and retries. An event at N+1 can then only be committed after the counter reads N, which only happens once event N is committed, so readers never see N+1 without N. No reader changes are needed. Retention only removes events older than 30 days, far longer than a publish, so a slot is never freed under a running publisher; this invariant is documented in `events.rs`.

Test: a gated `KvBackend` wrapper pauses the first publisher right before it writes its event, a second publish completes, a poller reads and advances its cursor, then the first publisher is released. The poller must end up with both events. Against the old code this test loses the first event.

## Low 1: webhook SSRF

- New module `webhook_target.rs` holds the address policy: rejects loopback, private (RFC 1918), CGNAT, link-local (incl. 169.254.169.254), unspecified, broadcast, documentation, benchmarking, reserved, multicast, IPv6 ULA (incl. fd00:ec2::254), link-local, site-local, and IPv4-mapped/NAT64 forms of those, plus Azure's 168.63.129.16, and host names `localhost`, `*.localhost`, `*.local`, `*.internal` (covers metadata.google.internal).
- Registration (`validate_webhook_url`): https only, host checked statically (IP literals and names). It does not resolve DNS: a name can change after registration, so delivery is the binding check.
- Delivery (`deliver_webhook`): resolve the host with a timeout, reject if any address is forbidden, pin the checked addresses with `resolve_to_addrs`, disable redirects (`Policy::none()`) and proxies. 3xx responses count as client errors (not retried). A forbidden target is not retried either.
- `allow_http_loopback` (local proofs, refused on Vercel) still permits loopback addresses only, both at registration and delivery.
- Works on Vercel: only tokio DNS lookup and reqwest options, no new dependencies.

Tests: table of allowed and refused URLs/IPs, delivery to `localhost`/IP literals refused without loopback allowance, and a local sink answering 302 is hit once and counted as a client error.
