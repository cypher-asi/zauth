---
name: 'Low 9a-9d and Low 13: already merged, verify and hand off the web gap'
overview: Low 9a-9d and Low 13 are already on main (q109, commit edd612c3), and the namespace and identity tests pass locally. Nothing is left to build in Rust. What remains is a web client gap, which goes to the frontend.
created_at: 2026-12-10T05:40:52Z
author: fb3b43ae9998f3bf534463bba44bc4e35949cef28b2c3b08475d2beb0386166c
machine: local
todos:
- id: verify
  content: 'Confirm 9a-9d and Low 13 are on main and their tests pass (done: 75 passed)'
  status: completed
- id: report
  content: Report to COO11 that the task is already merged and hand off the web invite gap
  status: completed
---

# Low 9a-9d and Low 13: already merged, verify and hand off the web gap

Low 9a-9d and Low 13 are already on main (q109, commit edd612c3), and the namespace and identity tests pass locally. Nothing is left to build in Rust. What remains is a web client gap, which goes to the frontend.

## Todos

- [x] Confirm 9a-9d and Low 13 are on main and their tests pass (done: 75 passed)
- [x] Report to COO11 that the task is already merged and hand off the web invite gap

<!-- end of generated header: edit below -->

## What is already on main

RUS794 built this task and the merge queue landed it as q109 (commit `edd612c3`, merged in `46a80381`). Every part of the earlier plan in `.aura/plans/fix-low-9-namespaces-and-low-13-identity-status_90439201.plan.md` is in the code:

- **9a, authorization and invites.** Namespace operations load the requester's membership first, and every miss answers 404. Direct adds are now invites, stored in `CF_NAMESPACE_INVITES` with a 7-day expiry. Accept and decline have their own endpoints, and the maintenance cron sweeps expired invites. See `crates/zid-identity-core/src/service/namespace_invites.rs` and `crates/zid-server/src/api/namespace_invites.rs`.
- **9b, server-chosen IDs.** The server always generates the namespace ID. A request that sends `namespace_id` gets a 400.
- **9c, race-free writes.** Namespace changes and member role changes and removals use compare-and-swap, and a lost race returns `ConcurrentUpdate` (409). Delete marks the namespace inactive, checks members again, then writes a tombstone.
- **9d, personal namespaces.** Deleting or deactivating a personal namespace returns `PersonalNamespace` (409). A deleted namespace leaves a tombstone, so its ID is never reused.
- **Low 13, identity writes.** `swap_identity` in `crates/zid-identity-core/src/service/identity.rs` guards disable, enable, freeze, unfreeze, key rotation and upgrade. If the follow-up batch fails, rotation and upgrade restore the identity.

## How it was checked

I ran `cargo test -p zid-identity-core --lib -- namespace identity ceremonies upgrade` on a clean main (`7ce1fc0e`): 75 passed, 0 failed. That covers both the memory and the Postgres backends, and includes the tests the plan asked for:

- A non-member gets the same answer whether or not the target exists.
- A membership exists only after the invite is accepted.
- An update racing a remove leaves no membership.
- A personal namespace cannot be deleted or deactivated.
- A tombstoned ID is never reused.
- A freeze made between read and commit survives rotation and upgrade.

## Remaining gap is in the web client, not Rust

`web/src/api/namespaces.ts` still treats `POST /v1/namespaces/:id/members` as a direct add that returns a `NamespaceMember`. On success, `web/src/pages/namespaces/AddMemberForm.tsx` shows "Member added." The server now sends back a 202 with a pending invite. The web app also has no way for an invitee to see, accept or decline invites (`GET /v1/namespace-invites` and `POST /v1/namespaces/:id/invites/accept` or `/decline`). This is TypeScript, so it is reported to COO11 for a frontend engineer rather than done here.

## Decisions

- No new branch and nothing shipped. The fix is already merged and an empty ship would only add noise to the queue.
- The staged plan files under `.aura/plans/` on the local main belong to other agents' tasks and are left alone.
