---
name: 'C1: insert-only identity creation'
overview: Make POST /v1/identity and the other record-creating paths write identity, namespace, membership and machine rows with atomic insert-only batch ops, so any key collision fails the whole request with 409 and changes nothing.
created_at: 2026-12-09T16:46:13Z
author: 8bc5c49ee722c40aaedd892c4c174f12c7bc4024dadba10dfac281a5b5933e58
model: claude/claude-opus-5-5
machine: aura-rus785-8bc5
todos:
- id: core
  content: Insert-only identity creation batch with conflict diagnosis and IdentityAlreadyExists error + 409 mapping
  status: pending
- id: other-paths
  content: Insert-only machine records in enrollment, recovery, rotation; namespace create; managed records
  status: pending
- id: tests
  content: Regression tests on memory and Postgres with raw-row snapshots; server 409 mapping test
  status: pending
- id: ship
  content: fmt, clippy -D warnings, full tests, changelog if present, git_ship
  status: pending
---

# C1: insert-only identity creation

Make POST /v1/identity and the other record-creating paths write identity, namespace, membership and machine rows with atomic insert-only batch ops, so any key collision fails the whole request with 409 and changes nothing.

## Todos

- [ ] Insert-only identity creation batch with conflict diagnosis and IdentityAlreadyExists error + 409 mapping
- [ ] Insert-only machine records in enrollment, recovery, rotation; namespace create; managed records
- [ ] Regression tests on memory and Postgres with raw-row snapshots; server 409 mapping test
- [ ] fmt, clippy -D warnings, full tests, changelog if present, git_ship

<!-- end of generated header: edit below -->

## Approach

The storage layer already has what is needed: `BatchExt::insert` stages an insert-if-absent, and a batch with any taken insert key fails with `StorageError::AlreadyExists` and applies nothing (Postgres: one transaction with `ON CONFLICT DO NOTHING` + rows-affected check; RocksDB/memory: check under the write lock). This is covered by the storage conformance suite on every backend. So the fix is in `zid-identity-core`: stage creations as inserts and turn `AlreadyExists` into a precise conflict error.

## Changes

- `errors.rs`: add `IdentityCoreError::IdentityAlreadyExists(Uuid)`; `zid-server` `service_map.rs` maps it to 409 "Identity already exists".
- `service/identity.rs`: `persist_identity_batch` uses `insert` for identity, namespace, membership, namespaces-by-identity index, machine and machines-by-identity index. On `AlreadyExists` a diagnosis looks up which key was taken (identity, then machine, then namespace) and returns `IdentityAlreadyExists` / `MachineAlreadyExists` / `NamespaceAlreadyExists`; anything else stays the generic storage conflict (also 409).
- `service/machine.rs` (enrollment): the exists-then-put was a race (TOCTOU) that could overwrite another identity's machine. The machine record becomes an insert, the exists pre-check goes away, `AlreadyExists` maps to `MachineAlreadyExists`.
- `service/recovery.rs`: same race on the new machine; insert it and map the conflict. Revocations of the identity's own machines stay puts.
- `service/ceremonies.rs` (rotation): new machines were plain puts with no check, so a colliding machine_id would overwrite another identity's machine. Insert them and map the conflict. (The HTTP handler passes no new machines today, but the core API accepts them.)
- `service/namespace.rs` (create namespace): get-then-put race; insert the namespace record and map to `NamespaceAlreadyExists`.
- `service/managed.rs`: identity was already an insert; make namespace, membership and machine inserts too for defence in depth (ids are random, so no behaviour change).
- Value-less index rows keyed under a freshly inserted record stay puts outside identity creation: once the record insert succeeds, an index row with that key can only be stale, and rewriting `()` changes nothing.

## Tests

New `service/identity_tests.rs`, each run on the memory backend and on Postgres (fresh test database), snapshotting the raw sealed rows of every identity/namespace/machine column family before and after. Because values are sealed with random nonces, any rewrite changes the bytes, so equality proves nothing was written.
- Same request twice, and a takeover attempt (victim's identity_id, attacker key and machine): `IdentityAlreadyExists`, snapshot unchanged, victim's key unchanged.
- New identity reusing an existing machine_id: `MachineAlreadyExists`, snapshot unchanged, new identity absent.
- identity_id equal to an existing namespace: `NamespaceAlreadyExists`, unchanged.
- Normal creation still writes all six records.
- Enrollment of a machine_id owned by another identity: `MachineAlreadyExists`, unchanged.
- `zid-server` error tests: `IdentityAlreadyExists` answers 409.

## Checks

`cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all --all-features`, then `git_ship`.
