---
name: 'Web: managed-to-self-custody upgrade flow'
overview: Add an upgrade offer on the account page and a /account/upgrade wizard that re-authenticates, generates the new identity key and first device in WASM (zid-web), has the user save their recovery phrases, calls POST /v1/identity/upgrade and signs in with the new device.
created_at: 2026-12-09T04:58:40Z
author: 040a86ce1a6caa94ebae22d6af19ab5b245e89d30f15b5648955a70547a9d1bd
model: claude/claude-opus-5-5
machine: aura-fen21-040a
todos:
- id: wasm
  content: zid-web upgrade.rs + binding + Rust tests
  status: pending
- id: ts-core
  content: crypto op, api call, session signedInAt, reauth-safe authed call, flows/upgrade.ts + unit tests
  status: pending
- id: ui
  content: UpgradeOffer on account page, /account/upgrade wizard, sign-in reauth mode
  status: pending
- id: e2e
  content: Playwright upgrade.spec.ts (mocked + real server)
  status: pending
- id: verify
  content: cargo fmt/clippy/test zid-web, lint, typecheck, vitest, build, e2e; changelog; ship
  status: pending
---

# Web: managed-to-self-custody upgrade flow

Add an upgrade offer on the account page and a /account/upgrade wizard that re-authenticates, generates the new identity key and first device in WASM (zid-web), has the user save their recovery phrases, calls POST /v1/identity/upgrade and signs in with the new device.

## Todos

- [ ] zid-web upgrade.rs + binding + Rust tests
- [ ] crypto op, api call, session signedInAt, reauth-safe authed call, flows/upgrade.ts + unit tests
- [ ] UpgradeOffer on account page, /account/upgrade wizard, sign-in reauth mode
- [ ] Playwright upgrade.spec.ts (mocked + real server)
- [ ] cargo fmt/clippy/test zid-web, lint, typecheck, vitest, build, e2e; changelog; ship

<!-- end of generated header: edit below -->

## How the pieces fit

Key material in the web app is created inside `crates/zid-web` (WebAssembly, run in `web/src/crypto/zid.worker.ts`). Sign-up already builds the Neural Key, identity key, device root and machine key there, splits the Neural Key 3-of-5 and seals a vault. The upgrade reuses exactly that:

- New `crates/zid-web/src/upgrade.rs`: `upgrade_identity(identity_id, device, passphrase, now, kdf)` generates a Neural Key, derives the identity key for the existing `identity_id`, makes a device root and machine key (`device_machine_key`, capabilities AUTHENTICATE|SIGN|ENCRYPT), signs `canonicalize_upgrade_message(identity_id, isk_pub, blake3(neural_key))` with `IdentityUpgrade` and `canonicalize_enrollment_message(machine_id, identity_id, mpk, caps, now)` with `MachineEnrollment`, builds the request body in the server's shape (same as `zid-prove`'s `upgrade_body`), and seals the vault with `split_and_seal` (made `pub(crate)`). Returns the existing `CreatedIdentity` shape (request, vault, three user shards, ids, fingerprint).
- `bindings.rs` exposes it as `upgradeIdentity`; `crypto/types.ts` and the worker add the `upgradeIdentity` op.
- Rust unit tests verify both signatures the way the server's `upgrade.rs` does, that the commitment matches, and that the user shards rebuild the same identity key.

## Re-authentication

- `Session` gains `signedInAt` (ms), set by `sessionFromLogin` and kept across refreshes. Sessions without it count as not fresh.
- `useAuthedCall` no longer treats `401 REAUTH_REQUIRED` as a dead session (today a second 401 signs the user out).
- The sign-in page accepts `state.reauth`: it does not bounce a signed-in visitor, shows why it asks again, and returns to `/account/upgrade` (email, wallet, OAuth and device all keep `from`).
- The wizard allows the commit only while the sign-in is younger than `reauth_max_age_seconds` minus a 20 s safety margin, with a visible countdown; otherwise it asks to sign in again.

## UI

- `pages/account/UpgradeOffer.tsx` on the account page: managed users see the offer and any unmet `upgrade_requirements` (with a resend-verification button for the email one); self-custody users see nothing.
- `pages/Upgrade.tsx` at `/account/upgrade` (RequireSession) loads the tier; already self-custody and not-upgradable states are explained. Steps: sign in again, device name and passphrase (reusing `useDeviceSetup`/`DeviceSetupFields`, including the replace-keys notice), recovery phrases (reusing `RecoveryPhrases`, with a configurable confirm label) then the upgrade call. On success the vault is saved, the browser signs in with the new device and the account page shows a success notice.
- `flows/upgrade.ts`: `upgradeToSelfCustody` (crypto then API, vault saved only after a 200), `reauthStatus`, and `upgradeErrorMessage` mapping REAUTH_REQUIRED, UNAUTHORIZED, EMAIL_NOT_VERIFIED, FORBIDDEN, ALREADY_SELF_SOVEREIGN, INVALID_SIGNATURE, INVALID_REQUEST and CONFLICT to clear messages.

## Tests

- Vitest: `flows/upgrade.test.ts` (request built from the worker output and posted, vault saved only on success, error messages, freshness window) and a storage test for `signedInAt`.
- Playwright `e2e/upgrade.spec.ts`: offer shown with requirements (mocked tier), self-custody sees no offer, mocked happy path and REAUTH_REQUIRED, ALREADY_SELF_SOVEREIGN, plus a real-server test: wallet account, re-auth with the wallet, upgrade, then sign out and sign in with the new device keys.

## Decisions

- Neural Key backup is the existing 3 recovery phrases + checkbox confirmation (same as sign-up); 2 shards stay in the vault.
- Generated keys live only in page memory; if the 5-minute window lapses or REAUTH_REQUIRED comes back, they are discarded and new ones are generated after signing in again (no secrets in storage).
- The old managed session is left to expire; the browser switches to the new device session.
