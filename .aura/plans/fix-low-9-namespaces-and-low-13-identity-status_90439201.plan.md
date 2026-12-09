---
name: Fix Low 9 (namespaces) and Low 13 (identity status CAS)
overview: Harden namespace membership (requester-first authorization, invites instead of direct adds, server-chosen IDs, CAS-based writes, protected personal namespaces with tombstones) and make identity status changes compare-and-swap.
created_at: 2026-12-09T19:50:19Z
author: 04ed0e8b2dd2204aba719ed68f6df0cfaf63d482d6d8fb8c705be83bf8c6ab6a
model: claude/claude-opus-5-5
machine: aura-rus794-04ed
todos:
- id: types
  content: Add NamespaceInvite, Namespace tombstone helpers, CF_NAMESPACE_INVITES, new errors
  status: pending
- id: ns-core
  content: Rewrite namespace.rs CRUD with visibility helper, CAS, tombstones, personal protection
  status: pending
- id: ns-members
  content: Members + invites module (invite, accept, decline, list, update, remove, sweep)
  status: pending
- id: identity-cas
  content: CAS for identity status writes in identity.rs, ceremonies.rs, upgrade.rs
  status: pending
- id: trait-server
  content: Trait, server handlers, routes, error map, cron cleanup
  status: pending
- id: tests
  content: Unit tests for all of the above; update integration tests
  status: pending
- id: ship
  content: fmt, clippy, test, ship
  status: pending
---

# Fix Low 9 (namespaces) and Low 13 (identity status CAS)

Harden namespace membership (requester-first authorization, invites instead of direct adds, server-chosen IDs, CAS-based writes, protected personal namespaces with tombstones) and make identity status changes compare-and-swap.

## Todos

- [ ] Add NamespaceInvite, Namespace tombstone helpers, CF_NAMESPACE_INVITES, new errors
- [ ] Rewrite namespace.rs CRUD with visibility helper, CAS, tombstones, personal protection
- [ ] Members + invites module (invite, accept, decline, list, update, remove, sweep)
- [ ] CAS for identity status writes in identity.rs, ceremonies.rs, upgrade.rs
- [ ] Trait, server handlers, routes, error map, cron cleanup
- [ ] Unit tests for all of the above; update integration tests
- [ ] fmt, clippy, test, ship

<!-- end of generated header: edit below -->

## Namespace authorization (9a)
A single helper loads the requester's membership first, then the namespace. Missing namespace, tombstoned namespace, inactive namespace seen by a non-owner, and non-member requester all return `NamespaceNotFound` (404). Role checks follow; the target is read last. `update`, `remove`, `list members`, rename, (de/re)activate and delete all go through it, as does a new `get_namespace_as_member` used by `GET /v1/namespaces/:id`.

Direct adds become invites. `NamespaceInvite { namespace_id, identity_id, role, invited_by, created_at, expires_at }` lives in a new `CF_NAMESPACE_INVITES` keyed `(identity_id, namespace_id)`, expiry 7 days. Inviting answers the same for unknown and known identities; the invitee must be Active to accept. Accept re-checks that the inviter still may grant the role, inserts the membership, then re-checks the namespace is still active (rolling back if not). Endpoints: `POST /v1/namespaces/:id/members` now returns 202 with the invite; `GET /v1/namespace-invites`, `POST /v1/namespaces/:id/invites/accept` and `/decline` for the invitee. Expired invites are swept by the cleanup cron.

## Server-chosen IDs (9b)
`create_namespace` drops its `namespace_id` parameter and uses `Uuid::new_v4()`; the API answers 400 if `namespace_id` is sent.

## Race-free writes (9c)
Create inserts namespace, membership and index rows. Namespace record changes use `compare_and_swap`. Role update uses `compare_and_swap` (conflict error on failure); remove uses `compare_and_swap_entry(Some(old), None)` then drops the index row. Delete CASes the namespace inactive, re-lists members, then writes a tombstone and deletes the owner rows in one batch. `list_namespaces` reads memberships directly so stale index rows do not matter.

## Personal namespaces (9d)
Delete and deactivate of a namespace whose ID equals its owner's identity ID answer 409. Deleted namespaces stay in `CF_NAMESPACES` as a tombstone (nil owner, empty name, inactive) so an ID is never reused; existing bincode records stay readable.

## Identity status CAS (Low 13)
A `swap_identity(current, updated)` helper does `compare_and_swap` on `CF_IDENTITIES` and fails with a new `ConcurrentUpdate` error (409). Disable, enable, freeze, unfreeze, rotation and upgrade use it; rotation and upgrade swap the identity first and revert it if their batch then fails.

## Tests
Non-member gets the same error for existing and missing targets and namespaces; membership exists only after accept; update racing remove leaves no membership; personal namespace delete/deactivate refused; deleted ID never reused; a freeze between read and commit survives rotation, upgrade and disable.
