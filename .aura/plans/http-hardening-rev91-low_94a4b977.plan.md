---
name: HTTP hardening (REV91 low)
overview: Fixed error messages with typed error mapping, a multi-origin CORS layer, security headers, a redacted Config Debug, and email/field-length validation in zid-server.
created_at: 2026-12-09T03:20:43Z
author: 37c19a118b6b004c54dd00e0d8407dd6a42026a3e3c60531f5cabddebf72b54c
model: claude/claude-opus-5-5
machine: aura-rus754-37c1
todos:
- id: errors
  content: Typed, fixed-message service error mapping plus tests
  status: pending
- id: cors-headers
  content: 'http_layers.rs: multi-origin CORS and security headers middleware plus tests; wire into router and web app'
  status: pending
- id: config
  content: Redacted Config Debug plus test
  status: pending
- id: input
  content: Email validation and field length caps, body limit, tests
  status: pending
- id: verify
  content: fmt, clippy -D warnings, tests, prove-local.sh, ship
  status: pending
---

# HTTP hardening (REV91 low)

Fixed error messages with typed error mapping, a multi-origin CORS layer, security headers, a redacted Config Debug, and email/field-length validation in zid-server.

## Todos

- [ ] Typed, fixed-message service error mapping plus tests
- [ ] http_layers.rs: multi-origin CORS and security headers middleware plus tests; wire into router and web app
- [ ] Redacted Config Debug plus test
- [ ] Email validation and field length caps, body limit, tests
- [ ] fmt, clippy -D warnings, tests, prove-local.sh, ship

<!-- end of generated header: edit below -->

## Error answers
`error.rs` keeps `ApiError` and its response. The service mapping moves to `error/service_map.rs` and works on the error type: `AuthMethodsError`, `IdentityCoreError`, `SessionError`, `StorageError` and `PolicyError` (nested variants recurse). Every client-facing message is a fixed string. Nothing from `to_string()` reaches the body. Anything unmapped becomes `Internal`: it is logged and answers with a generic 500. `MachineRevoked` comes only from the revoked-machine variants. Policy refusals compare the reason with the exact reasons the policy evaluator emits, which are now public constants in `zid-policy`. They no longer match substrings. `Other(String)` from the service crates still goes through a keyword stopgap, without "revoked", and the reply message is fixed.

## CORS and security headers
A new `http_layers.rs` builds one `AllowOrigin::list` from all configured origins. It drops `*`, `null` and invalid values with a warning and strips any trailing slash. It allows PATCH (the namespace routes use it) and sets a preflight max-age. A `security_headers` middleware is the outermost layer on the API router. It adds `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`, a `default-src 'none'` CSP, HSTS and `Cache-Control: no-store`, and only fills a header when the response does not already set it. The web app fallback keeps its own CSP and also gets HSTS. Production serves on the same origin, so it needs no CORS.

## Config and input
`Config` gets a manual `Debug` that redacts `service_master_key`. `validate_email` caps the address at 254 characters. Email credential init now validates the address. Login checks only that the address is non-empty and within the length cap, so existing accounts are never locked out. A shared `ensure_max_len` caps device names and platforms, namespace names, revoke reasons, email tokens, OAuth code/state/verifier and integration names and URLs. The router also sets a 64 KiB `DefaultBodyLimit`.

## Decisions
- Status changes only where the old answer was a leak or a 500 for a client error. Examples: session and token failures become 401, `RateLimitExceeded` becomes 429, `NotFrozen` and `AlreadyRevoked` become 409, and OIDC validation failures become 400.
- `OpaqueProtocol` and OAuth provider errors stay 500. They mix client and server causes.
