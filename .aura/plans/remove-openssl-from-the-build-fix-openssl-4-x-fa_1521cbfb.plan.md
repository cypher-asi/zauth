---
name: Remove OpenSSL from the build (fix OpenSSL 4.x failure)
overview: The build fails on systems with OpenSSL 4.x because openssl-sys 0.9.111 rejects any OpenSSL >= 4.0. Move the last native-tls users of reqwest to rustls so OpenSSL leaves the dependency graph entirely, matching the rest of the workspace.
created_at: 2026-12-13T00:27:08Z
author: 8088d335c0f22dad0de6cdbf34bd429e9a5fd11f79d730b8a021ff4951a134ce
model: claude/claude-opus-5-5
machine: aura-rus900-8088
todos:
- id: deps
  content: Switch workspace, zid-client and tests reqwest to rustls; drop native-tls
  status: pending
- id: lock
  content: Refresh lockfile, confirm openssl/native-tls gone, bump rustls and hyper-rustls
  status: pending
- id: docs
  content: Fix README prerequisite and stale audit note
  status: pending
- id: verify
  content: fmt, clippy, tests; ship
  status: pending
---

# Remove OpenSSL from the build (fix OpenSSL 4.x failure)

The build fails on systems with OpenSSL 4.x because openssl-sys 0.9.111 rejects any OpenSSL >= 4.0. Move the last native-tls users of reqwest to rustls so OpenSSL leaves the dependency graph entirely, matching the rest of the workspace.

## Todos

- [ ] Switch workspace, zid-client and tests reqwest to rustls; drop native-tls
- [ ] Refresh lockfile, confirm openssl/native-tls gone, bump rustls and hyper-rustls
- [ ] Fix README prerequisite and stale audit note
- [ ] fmt, clippy, tests; ship

<!-- end of generated header: edit below -->

## Cause

`Cargo.lock` pins `openssl-sys` 0.9.111, whose build script calls `version_error()` for any OpenSSL >= 4.0. OpenSSL 4.x support arrived in `openssl-sys` 0.9.114. The latest releases on crates.io are `openssl` 0.10.82 and `openssl-sys` 0.9.118, which do support 4.x.

The only path to OpenSSL is `native-tls`, pulled in by reqwest's default features in three places: `zid-client` (reqwest 0.11), `zid-bin` (workspace reqwest) and `tests` (reqwest 0.12). Every other crate already uses `rustls-tls` with comments saying OpenSSL headers are deliberately avoided.

## Route: rustls

Rather than bump OpenSSL bindings that only three crates pull in by accident, remove them. The workspace `reqwest` entry becomes `default-features = false` with `json`, `rustls-tls`, `charset` and `http2` (keeping reqwest's other defaults so behaviour is unchanged). `zid-client` and `tests` switch to `reqwest = { workspace = true }`; `zid-client` moves from reqwest 0.11 to 0.12, the line the rest of the workspace is on, because reqwest 0.11's rustls stack is rustls 0.21. The rustls crates touched are refreshed in the lockfile to their latest semver-compatible releases (`rustls` 0.23.49, `hyper-rustls` 0.27.10). reqwest stays on 0.12.28 (latest 0.12); 0.13 is a breaking upgrade across seven crates and out of scope.

Afterwards `cargo tree -i openssl-sys` must be empty and `openssl`, `openssl-sys` and `native-tls` gone from `Cargo.lock`. The README prerequisite line for OpenSSL development libraries is removed.

## Checks

`cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all --all-features`.
