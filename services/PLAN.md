# Standalone ZERO Auth

Ship two independently runnable Rust binaries. The first milestone provides native ZID sign-in, opt-in custody and a generic linked-identifier API. The public developer domain and the zOS production cutover are subsequent milestones.

| Component | Authority | Stored data |
| --- | --- | --- |
| `zero-authd` | Enroll an identity, verify its certified device, issue and revoke first-party sessions | Random account UUID, ZID identity UUID and public key, device public key and certificate, signup choice, session hashes and connected identifiers |
| `zero-auth-vaultd` | Enroll an explicitly authorized backup and release it to an approved recipient | Account UUID, public owner and recovery keys, custody mode, ciphertext, wrapping nonce when applicable |
| `zero-auth-common` | Shared protocol encoding, challenge handling and Unix transport | No database of its own |

The services use different Postgres databases, credentials, signing material and socket paths. Each database records its service name and schema version. Startup fails if a daemon opens the other service's database. Auth does not call the vault during signup or login. Its schema and API accept public ZID key material only.

## Cryptographic boundary

The workspace pins [ZID 0.5.0](https://github.com/cypher-asi/zid/tree/73113c010d4bd7a27068ddaf76a7efc9096af8de). Device certificates, login proofs and custody approvals use ML-DSA-87. Vault delivery uses ML-KEM-1024 followed by ZID's context-bound key derivation and XChaCha20-Poly1305. Managed storage uses a distinct 256-bit symmetric wrapping key. [FIPS 203](https://csrc.nist.gov/pubs/fips/203/final) and [FIPS 204](https://csrc.nist.gov/pubs/fips/204/final) specify the lattice primitives. Algorithm choice alone provides no validation of this implementation or deployment.

The two binaries only listen on Unix sockets. PostgreSQL must use an explicit absolute Unix socket path. The shipped dependency check compares all targets' normal and build graphs to a checked-in inventory and rejects known classical crypto providers. Review source and feature changes before accepting any inventory or lockfile change. Keep the legacy Rust workspace, Auth0/Google verification, wallet signatures, passkeys, classical TLS libraries and hybrid X25519 handshakes outside this boundary. Wallet addresses may be linked as data. The public transport needs independent review covering **both** the handshake and endpoint authentication, including certificates, clients and intermediaries.

## Sign-in and custody

1. The client establishes its ZID identity locally, chooses one of the three modes and requests an enrollment challenge. The root signs the service audience, challenge, device public key, certificate and choice. Auth verifies the certificate and checks the device has signing and authentication capabilities. Auth generates its own account UUID. The caller-supplied ZID identity UUID is local to that identity.
2. For login, the certified device signs the audience, fresh challenge, account UUID and device UUID. A successful transaction consumes the challenge and returns a random 32-byte bearer valid for 15 minutes. The database stores SHA-256 of the token. Logout deletes the digest. Clients pin expected audience values locally. Each challenge expires in two minutes and supports a single successful operation.
3. **Self-custody.** The client retains its secrets. Auth refuses to issue a vault grant. No vault call or record is needed.
4. **Encrypted backup.** Auth issues a signed grant bound to this vault, account, root and mode. The client encrypts the backup locally using a randomly generated 256-bit key that stays with the user. The intended blob format is a 24-byte nonce followed by XChaCha20-Poly1305 ciphertext and tag. The vault treats the bytes as opaque and cannot verify that the client encrypted them. The user chooses an independent recovery signing key, signs consent to that key and the blob digest, and sends this directly to the vault.
5. **Managed recovery.** The same dual approval is required. The vault receives a 32-byte NeuralKey, checks that it derives the claimed ZID root, then wraps the 16-byte ZID identity UUID and 32-byte NeuralKey together with its own key. The vault process and wrapping-key operator are trusted for this mode. Recovery requires the separately enrolled ML-DSA recovery key. The user must retain this key or designate a guardian that can authorize recovery. An authenticated session or linked identifier cannot release a secret. The recipient gets a fresh ML-KEM envelope bound to its public key. For encrypted backups the client still needs its original backup decryption key. Include the ZID derivation ID inside any client-encrypted seed backup. Retain the auth account UUID with the recovery key so the guardian can address the record.
6. **Return to sign-in.** A client that recovers the original root can certify a fresh device and sign a replace-device challenge. Auth atomically installs this device, removes prior devices and revokes every existing session for the account. The replacement device signs its own login challenge to obtain a new session.

Signup records the user's choice. Enrolling the selected backup is a second step. An interrupted upload can be retried with a fresh challenge. The unique account row prevents replacement of an existing vault entry. The enrollment grant remains valid for that immutable choice in this milestone. Production needs withdrawal, expiry and re-enrollment semantics before supporting changes of custody.

## Connected identifiers

One account owns many rows in `connected_identifiers`. The tuple is **provider, issuer, subject**. Matrix can use `matrix / matrix.example / @Alice:matrix.example`, for example. Google can use `oidc / https://accounts.google.com / <sub>` and a wallet can use `wallet / eip155:1 / <address>`. A contact email can use `email / <defined namespace> / <address>`. New providers use the same CRUD routes, authorization and schema. A provider adapter defines its canonical issuer and subject and how to verify provenance. The generic layer preserves case and treats subject values as opaque.

Every user-submitted link starts unverified. Pending claims are unique within an account. Another account can claim the same string without reserving it. A partial unique index allows one verified owner per provider, issuer and subject. Only a future trusted verifier or reviewed migration may populate verification time and method. Public callers cannot set either field. Auth and recovery queries never look up users by a linked identifier. zOS's internal account relationship and application profile can be maintained by zOS itself. Contact details and provider identifiers are personal data. Restrict database access, retention, exports and logs accordingly.

## Local operation

Build both binaries from this directory with `cargo build --locked --workspace`. Provision separate empty Postgres databases with dedicated roles and peer authentication. Use separate OS principals for the daemons in staging. Give each a private state directory (0700), private socket parent (0700) and the corresponding database URL. For local development the following names illustrate the environment.

| Variable | Consumer | Example or contents |
| --- | --- | --- |
| `ZERO_AUTH_AUDIENCE` | Both | `https://auth.example.test` |
| `ZERO_VAULT_AUDIENCE` | Both | `https://vault.example.test` |
| `ZERO_AUTH_SOCKET`, `ZERO_VAULT_SOCKET` | Respective daemon | Absolute socket paths in separate private directories |
| `ZERO_AUTH_DATABASE_URL`, `ZERO_VAULT_DATABASE_URL` | Respective daemon | `host=/var/run/postgresql dbname=zero_auth user=zero_auth` or the vault equivalent |
| `ZERO_AUTH_SIGNING_SEED_FILE` | Auth | Private regular file containing 32 random binary bytes (0600) |
| `ZERO_VAULT_KEK_FILE` | Vault | A different private regular file containing 32 random binary bytes (0600) |
| `ZERO_VAULT_AUTH_PUBLIC_KEY_FILE` | Vault | Integrity-protected file containing the hex output of `zero-authd public-key` |

For each secret, use `(umask 077; head -c 32 /dev/urandom > "$new_path")` only when provisioning a new file. Keep backups of managed wrapping keys under separate access controls. Start the two binaries separately. Migrations run transactionally at startup. The socket path must be unused. A service manager can remove a stale socket after confirming the old process has exited. The core services can run on the same machine with privileged local routing or on isolated hosts with their own ingress workers.

### Verification

Run `./check.sh` for the dependency inventory, formatting, lint, crypto regression tests and release builds. Run `./tests/postgres.sh` as a non-root user on Unix with PostgreSQL server tools, curl and Python 3 installed. The script creates two temporary databases, starts both real binaries, exercises every custody mode and verifies cross-account identifier isolation and PostgreSQL constraints. It cleans up its temporary keys and databases.

## Native API

All bodies use JSON. Binary fields use hex and UUID fields use UUID strings. Protected auth routes require an opaque bearer. All responses are marked `no-store`. The protocol frame begins with `zero-auth/v1`, audience and action in UTF-8. Every field including these three has a four-byte unsigned big-endian byte length. UUIDs in proofs are 16 raw bytes. Challenge, keys, certificates and data digests in proofs use raw bytes. ZID signing contexts use the action as purpose, and the identity or machine role as specified below.

| Service | Method and path | Input or proof fields after the frame |
| --- | --- | --- |
| Both | POST /v1/challenges/{action} | Returns challenge, audience, purpose, expires_in |
| Auth | POST /v1/accounts | Identity signs challenge, root_key, machine_key, certificate, custody |
| Auth | POST /v1/login | Machine signs challenge, account_id, device_id |
| Auth | POST /v1/devices/replace | Original root signs challenge, account_id, machine_key, certificate under replace-device |
| Auth | GET /v1/me · POST /v1/logout | Current session |
| Auth | GET or POST /v1/me/identifiers · DELETE /v1/me/identifiers/{id} | List, add with provider/issuer/subject, or remove an owned row |
| Auth | POST /v1/custody-grant | For an opted-in account, returns the signed grant and identity_id |
| Vault | POST /v1/entries | Submit grant and data. Owner signs challenge, account_id, identity_id, root_key, recovery_key, custody, SHA-256(data) under vault-enroll |
| Vault | POST /v1/recover | Recovery key signs challenge, account_id, recipient under vault-recover. Recipient decapsulates kem_bundle, calls ZID derive_key with vault-delivery and decrypts with the signed recovery frame as associated data |

## Migration and public launch

| Phase | Deliverable and acceptance condition |
| --- | --- |
| 1. Parallel native services (this change) | Build the isolated workspace and exercise all custody modes on disposable databases. Confirm old client traffic still goes to the existing issuer. Existing accounts and secrets are untouched. |
| 2. zOS pilot | Inventory existing zOS and zos-api login methods and data on the deployed versions. Add client-side ZID enrollment, secure local key storage, a custody choice screen, backup completion state and recovery drills. Let existing authenticated users explicitly bind a new ZID using a proof-of-control ceremony with independent confirmation. Treat legacy login alone as insufficient to establish a PQ-trusted identity. Keep users on their current path until enrollment completes. |
| 3. Identifier migration | Dry-run an idempotent importer keyed by legacy account ID and destination account ID. Map Matrix, provider issuer/sub, wallet chain/address and email into rows. Preserve exact subjects, provenance and case. Quarantine collisions, ambiguous joins and unproven email matches. Reconcile per-provider totals, duplicates, unresolved accounts and sampled owners before enabling reads. Never copy private keys by default. |
| 4. Developer issuer | Implement client registration, exact redirect URI allowlists, authorization code with PKCE, issuer/audience/nonce binding, scoped tokens, discovery, relying-party verification, revocation, rotation and a tested SDK. First-party sessions in this change authorize only the auth API. Google or email may provide identifiers or onboarding signals. Neither can substitute for a certified PQ device proof. No magic links. |
| 5. Production gates | Demonstrate curve-free key establishment and server authentication from each supported client to its ingress, including certificate chain, proxies and database path. Add rate controls, security review, PII deletion, granular device management, opt-out and verified erasure, audited recovery, distributed key protection and wrapping-key rotation. Disable payload logging in every intermediary. Require a restore drill and successful wrong-recipient/replay tests. Publish the domain after these gates pass. |
| 6. Cutover and rollback | Enable zOS by cohort, watch sign-in/recovery failure rates and reconcile account bindings. Roll back routing for the affected cohort while retaining its ZID enrollment and link records. Keep issuers and audiences distinct. Never accept a classical fallback for an account marked PQ-only. Retire the old issuer and expunge migrated PII after reconciliation and applicable retention decisions. |
