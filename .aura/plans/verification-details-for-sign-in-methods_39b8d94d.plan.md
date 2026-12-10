---
name: Verification details for sign-in methods
overview: Record when and how each email, OAuth and wallet sign-in method was verified, in a new hashed-key column family written in the same batch that creates the method, and return verified_at and the verification method from GET /v1/credentials, with records from before the change showing as verified at an unknown time.
created_at: 2026-12-10T05:40:38Z
author: 976aa1d9a0e0e0cb5c9be87670482f9e19184a7abd111b01af4b2bcba1adf7a3
machine: local
todos:
- id: branch
  content: Start task branch with git_start_task
  status: completed
- id: types
  content: Add VerificationMethod, MethodVerification and CredentialInfo fields in zid-methods credentials.rs, re-export
  status: completed
- id: cf
  content: Add CF_SIGN_IN_VERIFICATIONS (hashed) to zid-storage column families
  status: completed
- id: service
  content: Add service/verification.rs helpers and stage writes at email, OAuth and wallet verification points; delete on removal
  status: completed
- id: listing
  content: Fill verified_at/verified_by in sign_in_methods with legacy fallback
  status: completed
- id: api
  content: Add verified_at, verification_method, verification_provider to GET /v1/credentials
  status: in_progress
- id: docs
  content: Rewrite GET /v1/credentials section of docs/api/v1-reference.md
  status: completed
- id: unit-tests
  content: 'Unit and service tests: round trips, pinned layout, legacy rows, each method''s how'
  status: completed
- id: int-tests
  content: Stored-types round trip and HTTP credentials test for verification fields
  status: completed
- id: checks
  content: Run fmt, clippy -D warnings and full tests; ship via git_ship
  status: in_progress
---

# Verification details for sign-in methods

Record when and how each email, OAuth and wallet sign-in method was verified, in a new hashed-key column family written in the same batch that creates the method, and return verified_at and the verification method from GET /v1/credentials, with records from before the change showing as verified at an unknown time.

## Todos

- [x] Start task branch with git_start_task
- [x] Add VerificationMethod, MethodVerification and CredentialInfo fields in zid-methods credentials.rs, re-export
- [x] Add CF_SIGN_IN_VERIFICATIONS (hashed) to zid-storage column families
- [x] Add service/verification.rs helpers and stage writes at email, OAuth and wallet verification points; delete on removal
- [x] Fill verified_at/verified_by in sign_in_methods with legacy fallback
- [~] Add verified_at, verification_method, verification_provider to GET /v1/credentials
- [x] Rewrite GET /v1/credentials section of docs/api/v1-reference.md
- [x] Unit and service tests: round trips, pinned layout, legacy rows, each method's how
- [x] Stored-types round trip and HTTP credentials test for verification fields
- [~] Run fmt, clippy -D warnings and full tests; ship via git_ship

<!-- end of generated header: edit below -->

## How it works today

`GET /v1/credentials` (`crates/zid-server/src/api/credentials.rs`) maps `CredentialInfo` from `list_sign_in_methods` in `crates/zid-methods/src/service/credentials.rs`. Each entry has `verified: bool` only: email takes `EmailCredential.email_verified`, OAuth links and wallets are always `true`. No time or proof kind is kept anywhere.

Every record is stored with bincode, which is not self-describing: adding a field to `EmailCredential`, `OAuthLink` or `WalletCredential` would make every existing row fail to decode, and `#[serde(default)]` does not help with bincode. So the existing record types stay untouched, and the details go into a **new column family** instead. A method with no row there is a record from before this change: shown verified (if it is) with `verified_at: null`. Nothing needs migrating and no old row is ever re-read in a new layout.

## Domain types (zid-methods)

In `crates/zid-methods/src/credentials.rs`, re-exported from `lib.rs`:

- `VerificationMethod` enum: `EmailLink`, `WalletSignature`, `OAuth(OAuthProvider)`. `as_str()` gives `email_link`, `wallet_signature`, `oauth`; `provider()` gives the OAuth provider. A doc comment says variants are append-only, since bincode stores the variant index (a passkey variant can be added later).
- `VerificationMethod::implied_by(&CredentialRef)`: the only proof each kind of method has ever been verified with (email link, wallet signature, OAuth with the provider named in the identifier). Used for rows from before this change, so they still say how, just not when.
- `MethodVerification { method: VerificationMethod, verified_at: u64 }`: the stored value.
- `CredentialInfo` gains `verified_at: Option<u64>` and `verified_by: Option<VerificationMethod>`, both `#[serde(default)]` so JSON written by older code still deserializes.

## Storage

`crates/zid-storage/src/column_families.rs` gets `CF_SIGN_IN_VERIFICATIONS = "sign_in_verifications"`: key `"{identity_id}:{credential_type}:{identifier}"` (identifier in stored form: lowercased email, wallet address, OAuth api name) mapped to `MethodVerification`. The key holds addresses, so the family joins `HASHED_KEY_COLUMN_FAMILIES` (point lookups only) and `all_column_families`.

## Writing it where each method is verified

A new `crates/zid-methods/src/service/verification.rs` holds `verification_key`, `stage_verification(batch, identity_id, &CredentialRef, method)` (puts with `current_timestamp()`), `stage_verification_removal`, `record_verification` (a direct put) and `verification_of`. Writes are staged in the same batch as the credential, so a method never exists without its row or the other way round:

- Email sign-up completed by the emailed link: `commit_email_identity` in `identity_creation.rs`, only when `verified` is true.
- Address added from settings when its link is opened: `complete_email_attachment` in `email_account.rs`.
- Legacy unverified sign-up address verified by link (`verify_sign_up_address`) and by password reset (`apply_password_update` in `password.rs`): recorded only when the address was unverified before. `update_credential` will return the credential as it was before the change so both callers can tell; an address already verified before this change keeps its unknown time.
- OAuth sign-up: `create_identity_via_oauth`; OAuth link from the callback: `insert_oauth_link` in `oauth_link.rs`. Method is `OAuth(provider)`.
- Wallet sign-up: `sign_up_with_wallet`; wallet link after the signature check: `store_wallet_credential` in `wallet.rs`. Method is `WalletSignature`.
- Removing a method deletes its row in the removal batch (`remove_under_lease` in `credential_removal.rs`), so a later re-link records a fresh time.

Repairing a legacy OAuth link that the index missed is left alone: it was verified before, at an unknown time.

## Reading it

`sign_in_methods` fills the two new fields for verified methods: the stored row if there is one, else `verified_at: None` and the implied method. Unverified methods get `None` for both. `method_info` initialises them to `None`.

## API response

`CredentialRecord` in the server gets three always-present fields, built in a small `credential_record` helper so `list_credentials` stays short:

```json
{
  "method_type": "oauth",
  "method_id": "google",
  "primary": false,
  "verified": true,
  "verified_at": "2026-05-01T12:00:00Z",
  "verification_method": "oauth",
  "verification_provider": "google",
  "created_at": "2026-05-01T12:00:00Z",
  "last_used_at": "2026-05-02T08:00:00Z"
}
```

- `verified_at`: RFC 3339 string, or `null` when unverified or verified before times were recorded.
- `verification_method`: `email_link`, `wallet_signature` or `oauth`; `null` only when unverified.
- `verification_provider`: `google`, `x` or `epic` (same names as `method_id`) when the method is `oauth`, else `null`.

The `GET /v1/credentials` section of `docs/api/v1-reference.md` is out of date (it shows `type`/`identifier`); it will be rewritten to the real shape with the new fields and the legacy rule. No identity endpoint lists sign-in methods, so `identity.rs` does not change. Namespace code is not touched.

## Tests

- Unit tests in `credentials.rs`: bincode round trip of `MethodVerification` for every variant, a pinned byte layout so a reordered enum fails, `implied_by` for each kind, and `CredentialInfo` JSON without the new fields deserializing with `None`.
- New `crates/zid-methods/src/service/verification_tests.rs` (in-memory service, reusing `credentials_tests` and `oauth_test_support` helpers): email sign-up and attached address give `EmailLink` with a time; OAuth sign-up with X and an Epic link through the mock provider callback give `OAuth(provider)`; wallet link gives `WalletSignature`; methods stored as an earlier release left them (no row) list as verified with `verified_at: None` and the implied method; a legacy unverified address has neither, then gets a time when its link is opened; removal deletes the row and a re-link records a new one.
- `tests/integration/stored_types`: add the new family to `COVERED` and round trip it in `sign_in_records.rs` with the email as marker (checks the key is hashed).
- `tests/integration/credentials.rs`: over HTTP, email sign-up, attached email, wallet link and wallet sign-up each list the right `verification_method`, a non-null `verified_at` and a null `verification_provider`.

Finish with `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo test --all --all-features`, then `git_ship`.
