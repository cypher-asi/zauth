---
name: Post-quantum audit of elliptic-curve use in zauth and zid
overview: List every place zauth and its pinned zid (fb62b6e) use elliptic-curve cryptography, rate how exposed each one is to a quantum attacker, and propose a fix for each. The result goes in one audit document, plus a report to COO11; no code changes in this task.
created_at: 2026-12-10T05:38:05Z
author: 8015e2fd5ddb12f1233e8c555c5a2c519c1ded3e9ab83b0dcb7e48e3e98ffb07
machine: local
todos:
- id: branch
  content: 'Start the task branch with git_start_task (post-quantum EC audit). Blocked: workspace is the user''s checkout, no agent worktree assigned.'
  status: cancelled
- id: verify
  content: Re-verify the inventory with cargo tree -i for each EC crate and grep; confirm ed25519-dalek is unused in zid-bin and zid-client.
  status: completed
- id: doc
  content: Write docs/encryption/elliptic-curve-audit.md with the inventory table, risk per area, the zid check, fixes and Decisions.
  status: completed
- id: ship
  content: 'Ship with git_ship and report to COO11. Blocked: no agent worktree; the doc sits uncommitted in the user''s checkout until COO11 assigns one.'
  status: cancelled
---

# Post-quantum audit of elliptic-curve use in zauth and zid

List every place zauth and its pinned zid (fb62b6e) use elliptic-curve cryptography, rate how exposed each one is to a quantum attacker, and propose a fix for each. The result goes in one audit document, plus a report to COO11; no code changes in this task.

## Todos

- [-] Start the task branch with git_start_task (post-quantum EC audit). Blocked: workspace is the user's checkout, no agent worktree assigned.
- [x] Re-verify the inventory with cargo tree -i for each EC crate and grep; confirm ed25519-dalek is unused in zid-bin and zid-client.
- [x] Write docs/encryption/elliptic-curve-audit.md with the inventory table, risk per area, the zid check, fixes and Decisions.
- [-] Ship with git_ship and report to COO11. Blocked: no agent worktree; the doc sits uncommitted in the user's checkout until COO11 assigns one.

<!-- end of generated header: edit below -->

## What the research found

zauth pins zid at `fb62b6e` (0.9.0), and the local checkout at `~/code/zid` is at that exact commit. RUS816's claim holds: zid's `Cargo.lock` (72 packages, dev dependencies included) has no elliptic-curve, ring, aws-lc or RSA crate, its `deny.toml` bans them all by name, and `src/` never mentions Ed25519, X25519 or a hybrid mode. Identity keys, managed identity keys and machine keys in zauth all come from zid (`derive_identity_signing_keypair` in `crates/zid-crypto/src/derivation/identity.rs`, `IdentitySigningKey::from_seed` in `crates/zid-identity-core/src/managed_keys.rs`), so they are ML-DSA-87 and ML-KEM-1024.

All elliptic-curve use comes from zauth itself. zauth's `Cargo.lock` pulls in `ed25519-dalek`, `curve25519-dalek`, `k256`, `ecdsa`, `elliptic-curve`, `sec1`, `voprf`, `ring` and `rustls`. That makes five areas:

| # | Area | Curve | Where | Quantum risk | Who controls it |
|---|------|-------|-------|--------------|-----------------|
| 1 | Session access tokens (JWT) | Ed25519 (EdDSA) | `zid-sessions/src/service/keys.rs`, `tokens.rs`, `types.rs` (`JwtSigningKey.public_key: [u8; 32]`), `introspection.rs` and `zid-server/src/api/sessions.rs` (JWKS `OKP`/`Ed25519`), `zid-prove/src/jwt.rs`, `zid-prove/src/suites/public.rs`; signing goes through `jsonwebtoken` (ring) | High. The public key is in the JWKS, so a quantum attacker can forge tokens for any identity. Recorded traffic gives them nothing extra. | zauth, but relying parties verify these tokens too |
| 2 | Email/password login (OPAQUE) | ristretto255 (OPRF and TripleDH) | `zid-crypto/src/opaque.rs`, `zid-methods/src/service/email.rs`, `zid-client/src/commands/auth.rs`, `zid-web/src/opaque.rs` (WASM in the browser), `zid-bin` | High, and it can be harvested now. A recorded transcript (blinded and evaluated element) gives up the OPRF key to a discrete-log solver, and with it an offline dictionary attack on the password. Stored registration records fall the same way. The server's AKE key is exposed too. | zauth, but there is no standard post-quantum OPAQUE yet |
| 3 | Wallet sign-in | secp256k1 ECDSA (EIP-191), Ed25519 (Solana) | `zid-methods/src/wallet.rs`, `wallet_auth.rs`, `service/wallet.rs`, `zid-crypto/src/signatures.rs` (`verify_ed25519_signature`), test helpers `zid-prove/src/wallet.rs`, `tests/integration/wallet_auth.rs`, `web/e2e/wallet.ts` (`@noble/curves`, dev dependency only) | High for any wallet whose public key is known: every Solana address, and every EVM address that has ever signed. A forged signature takes over the account. | The blockchains. Accepted as non-PQ by user decision; not migrated |
| 4 | Transport TLS key exchange | X25519 / P-256 ECDHE | rustls 0.23 with the ring provider: `reqwest` `rustls-tls` in `zid-methods` (OAuth), `zid-integrations` (webhooks), `zid-server` (Resend), `zid-prove`; `sqlx` `tls-rustls-ring-webpki` for Postgres. `zid-client` uses `reqwest` 0.11 with default native-tls, so it depends on the system's OpenSSL. | High and harvestable now. The ring provider has no X25519MLKEM768, so recorded Postgres traffic, which carries every stored record, can be decrypted later. Inbound TLS ends at the Vercel edge, outside this repo. | zauth (crate features) |
| 5 | Leftovers with no live use | Ed25519 | `ed25519-dalek` declared but unused in `zid-bin/Cargo.toml` and `zid-client/Cargo.toml`; `DOMAIN_IDENTITY_SIGNING` and its "Ed25519 identity key" comments in `zid-crypto/src/constants.rs` (identity keys are ML-DSA-87 and the constant is used only in its own test); `zid-client/README.md` (Ed25519 + X25519); `docs/encryption/quantum.md` (claims hybrid ML-DSA-65/ML-KEM-768); the `docs/spec/v0.1.x` crypto chapters | None at runtime, but it misleads readers | zauth |

One adjacent finding that is not elliptic-curve: third-party OIDC ID tokens are checked with RS256 (`zid-methods/src/oauth/oidc/validation.rs`). RSA is just as breakable by a quantum computer, but the provider chooses the algorithm.

## What gets built

This task is the audit. It adds one document, `docs/encryption/elliptic-curve-audit.md`, which COO11 asked for, so the rule against writing docs does not apply. The document holds the table above with exact file and line references, a risk paragraph and a recommended fix for each area, the zid verification (commit, lock-file check, ban list), and a Decisions section. Before writing it, the inventory is checked again online with `cargo tree -i <crate> -e normal` for `ed25519-dalek`, `curve25519-dalek`, `k256`, `ring` and `rustls`. This catches any path that reading the lock file missed. The same check confirms `ed25519-dalek` is unused in `zid-bin` and `zid-client`.

Migration phases. Wallet sign-in is not in any phase (see Decisions); every other curve use zauth controls gets a post-quantum replacement:

1. **TLS:** switch rustls from ring to the aws-lc-rs provider, which negotiates X25519MLKEM768. Do it in `reqwest` (`rustls-tls-webpki-roots-no-provider` plus the aws-lc-rs default provider) and in `sqlx` (`tls-rustls-aws-lc-rs`). Also move `zid-client` off `reqwest` 0.11 native-tls. This is the cheapest fix and closes the harvest-now risk on database traffic.
2. **OPAQUE:** wrap the exchange in ML-KEM-1024. Every OPAQUE message is sealed to the server's published ML-KEM-1024 key, and the session key is derived from both the OPAQUE key and the ML-KEM secret. This closes the harvest-now exposure of login transcripts.
3. **JWT:** move access tokens to ML-DSA-87 signatures (the JOSE draft's `ML-DSA-87` alg, `AKP` key type). Serve both keys from the JWKS during a transition so relying parties can migrate. This changes `JwtSigningKey`'s stored public-key size and the encoding.
4. **Leftovers and regressions:** remove the unused `ed25519-dalek` dependencies and the stale constant, and correct `docs/encryption/quantum.md`. Add a `cargo deny` ban list that allows the remaining elliptic-curve crates only through their current wrappers (wallet sign-in's `k256` and `ed25519-dalek`, and `opaque-ke` until phase 5), so new uses cannot creep in.
5. **Later:** replace OPAQUE's ristretto255 with a standardized post-quantum password protocol once one exists.

## Decisions

- zid's latest `main` is `fb62b6e`, the commit zauth already pins; `3a18b3b` is its parent. Between the two only a test in `src/keys/neural.rs` changed, so the key types (ML-DSA-87, ML-KEM-1024) are the same and the plan is based on `fb62b6e`. If RUS816's upgrade lands a newer zid main, the zid check in the audit is repeated against it.
- Solana and Ethereum wallet sign-in stay as they are for now (user decision, relayed by COO11). The audit keeps listing them, marked as an accepted, deliberately non-PQ external sign-in method, and they are left out of the migration phases. Every other elliptic-curve use under zauth's control still needs a post-quantum replacement.
- The audit only reports. Every fix above is a separate follow-up task for COO11 to assign, because each one changes wire formats, dependencies or product behavior.
- The document goes in `docs/encryption/` next to `quantum.md`. `quantum.md` stays unchanged in this task, and the audit marks it as stale.
- RSA (OIDC RS256) is noted but not inventoried in detail, since the request was about elliptic curves.
