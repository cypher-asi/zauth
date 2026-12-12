---
name: Rename z-billing audience to zpay
overview: Replace every z-billing / z_billing / Z_BILLING reference and service-related "billing" wording in zauth with zpay, keeping behavior the same.
created_at: 2026-12-12T20:30:51Z
author: e725546e10c7309b9f6ff0457395fd93b3abd09289df85e3d9020fc74a22cb89
model: claude/claude-opus-5-5
machine: aura-rus894-e725
todos:
- id: rename
  content: Mechanical rename of z-billing variants to zpay across tracked files
  status: pending
- id: wording
  content: Hand-fix service-related billing wording and awkward phrasing
  status: pending
- id: verify
  content: fmt, clippy, tests, grep
  status: pending
- id: ship
  content: Ship through the merge queue
  status: pending
---

# Rename z-billing audience to zpay

Replace every z-billing / z_billing / Z_BILLING reference and service-related "billing" wording in zauth with zpay, keeping behavior the same.

## Todos

- [ ] Mechanical rename of z-billing variants to zpay across tracked files
- [ ] Hand-fix service-related billing wording and awkward phrasing
- [ ] fmt, clippy, tests, grep
- [ ] Ship through the merge queue

<!-- end of generated header: edit below -->

## Scope

25 tracked files reference the old audience: the zid-client CLI defaults and docs, zid-server (OAuth client default registry, SERVICE_CLIENTS, extractors, comments), zid-sessions comments and test constants, zid-storage comments, integration tests, README and docs.

## Approach

- Mechanical rename: `z-billing` to `zpay`, `Z_BILLING` to `ZPAY`, `z_billing` to `zpay` (test names), `z-billing-marker` to `zpay-marker`.
- The default OAuth client `zpay-operator` gets audience `zpay` too, since zpay now checks `zpay`.
- Service-related "billing" wording is reworded by hand ("every billing call" to "every call", "zpay (billing service)" to "zpay", the zpay crate path `crates/z-billing-service/...` to "zpay's settings"), and the stored-types fixture `stored-types-billing-service` becomes `stored-types-zpay-service`.
- README line 342 ("Full control, billing, settings" for a namespace owner) is not about the service audience and stays.
- The JWT_AUDIENCE-must-differ checks are untouched; their tests now use `zpay`.

## Verification

`cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test` (Postgres where available, RocksDB off), then a case-insensitive grep returning nothing.
