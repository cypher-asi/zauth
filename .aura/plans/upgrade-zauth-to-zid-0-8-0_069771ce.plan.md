---
name: Upgrade zauth to zid 0.8.0
overview: Move zauth's pinned zid from 0.6.0 (rev 0306b58) to the hardened 0.8.0 head (479cdf46). Take on the one behaviour change that touches zauth's calls, and prove with stored 0.6.0 vectors that keys, signatures and shards on live accounts still verify.
created_at: 2026-12-09T16:03:14Z
author: 95d7346684298767283c593a299564002773183dc993151a507fe34a05a9b3b5
machine: local
todos:
- id: branch
  content: git_start_task; generate zid-0.6.0.json vectors with the current pin (throwaway test)
  status: completed
- id: bump
  content: Pin zid to 479cdf46, update Cargo.lock via local insteadOf, align zid dep versions with zid's lock
  status: completed
- id: rng-error
  content: Map RandomnessUnavailable to RandomGenerationFailed in contexts.rs signing, with unit test
  status: completed
- id: compat-tests
  content: Add zid-crypto tests/it/zid_compat.rs checking derivations, 0.6.0 signatures and shares
  status: completed
- id: checks
  content: fmt, clippy -D warnings, workspace tests, MSRV 1.88 check, zid-web wasm build
  status: completed
- id: ship
  content: Confirm 479cdf46 is on GitHub, then git_ship; otherwise checkpoint and report blocked
  status: in_progress
---

# Upgrade zauth to zid 0.8.0

Move zauth's pinned zid from 0.6.0 (rev 0306b58) to the hardened 0.8.0 head (479cdf46). Take on the one behaviour change that touches zauth's calls, and prove with stored 0.6.0 vectors that keys, signatures and shards on live accounts still verify.

## Todos

- [x] git_start_task; generate zid-0.6.0.json vectors with the current pin (throwaway test)
- [x] Pin zid to 479cdf46, update Cargo.lock via local insteadOf, align zid dep versions with zid's lock
- [x] Map RandomnessUnavailable to RandomGenerationFailed in contexts.rs signing, with unit test
- [x] Add zid-crypto tests/it/zid_compat.rs checking derivations, 0.6.0 signatures and shares
- [x] fmt, clippy -D warnings, workspace tests, MSRV 1.88 check, zid-web wasm build
- [~] Confirm 479cdf46 is on GitHub, then git_ship; otherwise checkpoint and report blocked

<!-- end of generated header: edit below -->

## What changed in zid, and what reaches zauth

zauth depends on zid in only one place. `Cargo.toml` has a git dependency pinned to rev `0306b585` (zid 0.6.0), and only `crates/zid-crypto` imports it. That crate re-exports the key types (`NeuralKey`, `IdentitySigningKey`, `IdentityVerifyingKey`, `MachineKeyPair`, `MachinePublicKey`, `MachineKeyCapabilities`, `ShamirShare`, the ids). It wraps `derive_identity_signing_key`, `derive_machine_keypair`, `shamir_split`/`shamir_combine` and context signing (`SigningContext`, `Signature`). Every other crate reaches zid through `zid_crypto`.

There are 36 commits on zid between the pin and `harden/phase-5-record` (479cdf46): 0.7.0, 0.7.1 (hardening), 0.8.0 (breaking) and later commits that only add tests and docs (the library code is the same as 0.8.0).

- **0.7.0** adds HPKE `seal`/`open` and `Transcript`. It is additive.
- **0.7.1** changes no API or encoding. It replaces the hex decoding of shares with zid's own constant-time codec. It makes `validate_entropy` constant-time (the same keys pass) and wipes more key material. A failing OS RNG during signing now returns `CryptoError::RandomnessUnavailable` instead of `SigningFailed`. It also bumps ml-kem to 0.3.7.
- **0.8.0** changes machine certificates to version 2 with claims and expectations. HPKE envelopes become version 2 and take a context. Empty-context signatures stop verifying (`verify_legacy` is gone). It removes 32-byte v2 fingerprints, `MachinePublicKeyV1` and `SharedSecret::as_bytes`, and raises `MIN_DERIVED_KEY_LEN` to 32. MSRV moves to 1.88, and it brings sha2 0.11.3, zeroize 1.9.2 and aes-gcm 0.11.1.

zauth uses none of the removed or changed APIs. It never used certificates, envelopes, fingerprints, legacy verification, `derive_key` or `SharedSecret`. All of its signatures are context signatures, and its workspace MSRV is already 1.88. Key derivation, signature, machine public key (v2), verifying key and share encodings are byte-for-byte unchanged according to zid's known answers. So the upgrade compiles as it is, and there is **no data or token migration**. The only behaviour that reaches zauth's code is the new `RandomnessUnavailable` error from signing.

## Blocker: the hardened zid is not on GitHub

GitHub `cypher-asi/zid` main is at 0.7.0 (2a65ba4). Everything from 0.7.1 on lives only on local `harden/*` branches, and zid's review record says pushing is left to the owner. CI (`--locked`, anonymous fetch) and `Dockerfile.vercel` both fetch zid from GitHub, so a zauth commit pinned to 479cdf46 cannot pass the queue until that commit is pushed. I have posted a needs_user note in the channel. I will not push zid myself.

The work is still done in full now. Cargo is made to fetch the GitHub URL from the local checkout, so `Cargo.lock` records the real GitHub source and needs no change once the push happens:

```sh
CARGO_NET_GIT_FETCH_WITH_CLI=true GIT_CONFIG_COUNT=1 \
GIT_CONFIG_KEY_0=url./home/n3o/code/zid.insteadOf \
GIT_CONFIG_VALUE_0=https://github.com/cypher-asi/zid \
cargo update -p zid
```

Before shipping, `git ls-remote https://github.com/cypher-asi/zid` is checked for 479cdf46. If the commit is there, ship. If not, checkpoint the branch and report to COO11 as blocked on the push. If the user pushes a rebased or squashed history, re-pin to the new SHA.

## Step 1: capture live-format vectors with zid 0.6.0 first

Signatures are hedged (randomized), so the only way to show that signatures already stored on live accounts still verify is to make some with the old version. On the fresh branch, before touching the pin, a throwaway test (not committed) in `zid-crypto` uses 0.6.0 to write `crates/zid-crypto/tests/vectors/zid-0.6.0.json` with:

- a fixed neural key (bytes 0..31), identity id, machine id, epoch 0 and `FULL_DEVICE` capabilities;
- the BLAKE3 of the encoded identity verifying key and of the encoded machine public key;
- an identity signature (`IdentityCreation`) and a machine signature (`MachineChallenge`) over a fixed message, through zauth's own `sign_as_identity` and `sign_as_machine`;
- three of five shares of the neural key, as `to_hex` strings, which is the form users write down.

## Step 2: bump the pin and the lock

- In `Cargo.toml`, set `rev = "479cdf46eaeec38d380d7bd118bf2ffc2914b166"` and say 0.8.0 in the comment. Features stay `serde` and `shamir`.
- Update the lock with the command above. Then compare the versions of zid's dependency tree in `Cargo.lock` with zid's own `Cargo.lock` (aes 0.9.1, ctutils 0.4.8, sha2 0.11.3, zeroize 1.9.2, getrandom 0.4.3, ml-kem 0.3.7, and the rest). Use `cargo update -p <crate> --precise <ver>` for any that differ. That keeps zid's held releases and avoids aes 0.9.3 or later, which need Rust 1.89 and would fail the MSRV job, because zauth uses resolver 2.

## Step 3: handle RandomnessUnavailable in zauth's calls

In `crates/zid-crypto/src/contexts.rs`, `sign_as_identity` and `sign_as_machine` currently map every zid error to `CryptoError::SigningFailed`. Add a private `signing_error(purpose, zid::CryptoError) -> CryptoError` that maps `RandomnessUnavailable` to `CryptoError::RandomGenerationFailed` and everything else to `SigningFailed`, as today. zid's enum is `#[non_exhaustive]`, so the match keeps a wildcard arm. Add a unit test that builds `zid::CryptoError::RandomnessUnavailable(..)` and `SigningFailed` and checks the mapping. This is the only call-site change. `generate_neural_key` already maps to `RandomGenerationFailed`.

## Step 4: compatibility tests

Add `crates/zid-crypto/tests/it/main.rs` with `mod zid_compat;` and `tests/it/zid_compat.rs`, following the repo's one-test-binary rule. Under 0.8.0 it reads the vector file and checks:

- Deriving again gives the same identity verifying key and machine public key hashes. That covers managed and derived identities on live accounts.
- The 0.6.0 signatures verify through `verify_identity_signature` and `verify_machine_signature`, and fail under a different purpose.
- The shares parse with `ShamirShare::from_hex` (now zid's own codec) and with `from_bytes` on the decoded bytes (the form stored on devices), and `shamir_combine` returns the original neural key.

A comment in the test says the vectors were made with zid 0.6.0 at rev 0306b585 and must not be regenerated.

## Step 5: checks

- `cargo fmt --all -- --check`
- `cargo clippy --locked --all-targets --all-features -- -D warnings`
- `cargo test --locked --workspace` (plus `--all-features` as CI does, with Postgres if the integration crate needs it locally)
- `cargo +1.88.0 check --locked --workspace --all-targets --all-features` for the MSRV job
- `cargo build --locked --release -p zid-web --target wasm32-unknown-unknown`, because aes-gcm and the new zeroize enter the browser build. The web front end itself is not touched, so no npm build is needed.

## What the report will say

- **Vercel env vars:** none. zid is a library with no config, and no secret changes.
- **Live accounts and sessions:** no migration. Encodings and derivations are unchanged, as the vectors show. Sessions and JWTs do not involve zid.
- **Left for the security review:**
  - zauth's enrollment fingerprint is a 64-bit BLAKE3 prefix (`machine_key_fingerprint`), not zid's v3 fingerprint.
  - zauth's identity-signed enrollment has no serial or validity, unlike zid's certificate v2. It relies on server-side machine state and revocation.
  - zauth keeps its own XChaCha20-Poly1305 envelopes where zid now offers `seal_signed`.
  - zid's ML-DSA and ML-KEM dependencies are still pre-1.0 and unaudited.
