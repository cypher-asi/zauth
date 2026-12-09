---
name: 'H1/H2: bind login sessions to machines the identity owns'
overview: Stop email login from accepting an unproven machine_id, make the login virtual machine id unpredictable and owner-checked, and refuse sessions on another identity's machine.
created_at: 2026-12-09T16:46:09Z
author: 34db96abab96a30de439ea5bbe18c619852a636fee05c70904cdab0d46637fe9
model: claude/claude-opus-5-5
machine: aura-rus784-34db
todos:
- id: h1
  content: Drop machine_id from email login finish (methods, server, clients)
  status: pending
- id: h2-vm
  content: Login VM mapping CF, random id, insert-only, owner checks, legacy adoption
  status: pending
- id: h2-session
  content: create_session refuses machines of another identity
  status: pending
- id: tests
  content: Regression tests + stored_types coverage
  status: pending
- id: ship
  content: fmt, clippy -D warnings, full tests, ship
  status: pending
---

# H1/H2: bind login sessions to machines the identity owns

Stop email login from accepting an unproven machine_id, make the login virtual machine id unpredictable and owner-checked, and refuse sessions on another identity's machine.

## Todos

- [ ] Drop machine_id from email login finish (methods, server, clients)
- [ ] Login VM mapping CF, random id, insert-only, owner checks, legacy adoption
- [ ] create_session refuses machines of another identity
- [ ] Regression tests + stored_types coverage
- [ ] fmt, clippy -D warnings, full tests, ship

<!-- end of generated header: edit below -->

## H1: email login ignores caller-supplied machine ids

- Remove `machine_id` from `zid_methods::EmailLoginFinishRequest` and from the server's `EmailLoginFinishApiRequest`. Unknown JSON fields are ignored by serde, so the web app (which sends `machine_id: null`) and old clients keep working; a sent id is simply ignored and the session is always on the login virtual machine.
- Replace `resolve_machine_id` with a direct `create_virtual_machine` call plus the existing "enroll a real device" warning.
- Update the Rust clients that sent it (`zid-prove` opaque login, `zid-client login-email`) so they no longer pretend to choose a device. OAuth and wallet sign-in already take no machine id; machine login proves the key by signature.

## H2: login virtual machine

- New column family `CF_LOGIN_VIRTUAL_MACHINES`: identity_id -> machine_id. A fresh login VM gets a random `Uuid::new_v4()` id, written with `batch.insert` for the machine and `batch.insert` for the mapping in one batch (no upsert; a racing first login fails the batch and re-reads the mapping).
- Mapped VM: must be owned by the identity (else `MachineNotOwned`); if revoked or missing it is replaced by a fresh VM (mapping swapped with `compare_and_swap`); else last-used/expiry is touched with `compare_and_swap` so a concurrent revocation is never overwritten.
- Migration: with no mapping, the legacy HKDF id is adopted only if that machine exists, belongs to the identity and is not revoked. A foreign-owned or revoked legacy record is ignored and a fresh random VM is created, so a victim of a pre-created machine gets back in. Existing sessions keep their machine id, so refresh keeps working.
- `create_session` refuses a machine whose `identity_id` differs (`SessionError::MachineNotOwned`, mapped to 403).

## Tests

- zid-methods: email login with a real device's id gets the virtual machine; foreign-owned legacy VM id is ignored (fresh VM, owned); revoked mapped VM is replaced; owned legacy VM adopted; repeated logins reuse one VM.
- zid-sessions: session creation with another identity's machine is refused.
- stored_types round trip for the new column family.
