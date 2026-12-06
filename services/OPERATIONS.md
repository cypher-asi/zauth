# Running ZERO Auth

The service build, browser client and TLS gateway are independently reproducible from one Git commit. A successful Actions run produces a Linux release archive and a browser artifact. Keep the compiled browser JS and WASM together when serving the UI or distributing the developer SDK.

## Service boundary

| Process | Credentials | Reachable endpoints |
| --- | --- | --- |
| Auth | Dedicated PostgreSQL role, custody-grant signing seed, separate OIDC signing seed, optional email verification key, vault receipt public key | First-party enrollment and login, developer registration, authorization, code exchange, userinfo, account management |
| Vault | Different database and OS principal, wrapping key, receipt signing seed, auth custody-grant public key | Enroll a backup, deliver recovery material to a PQ recipient, withdraw backup |
| Gateway | TLS leaf key and a chain to the provisioned ML-DSA-87 root | HTTPS UI and auth routes, plus `/vault/` routed to the vault daemon |
| zOS API | Read/write access to the auth Unix socket for its resource-server integration | Consumes a zOS client token once to establish a mapped native session |

The gateway terminates TLS and can see request contents including managed-recovery uploads. Run it within the vault trust boundary. Use direct TCP routing or layer-four pass-through ahead of it. A conventional TLS-terminating CDN, load balancer or service mesh changes the cryptographic boundary. Preserve client-side encryption for the encrypted-backup option. The browser keeps its device seed encrypted under a non-exportable AES-GCM key in IndexedDB. Registration and custody changes temporarily checkpoint pending secrets in the same encrypted store. Confirming the downloaded recovery kit removes those pending secrets. Control of the running browser origin can exercise its keys.

## Provisioning

1. Allocate an auth issuer HTTPS origin and a distinct vault audience. Serve the UI on the exact auth issuer origin. The gateway routes vault requests through `/vault/`. The signed vault audience labels that service even when both share one public listener.
2. Create two empty Postgres databases with separate roles and peer authentication. For multi-principal Unix sockets, provision a separate directory for each service, owned by the daemon and its gateway access group, with mode 2710. The daemon creates a group-writable 0660 socket there. A 0700 directory produces a private 0600 socket. Keep secret directories 0700 and seed files 0600.
3. Generate independent 32-byte random binary secrets for each indicated file. The deployer's secrets manager may deliver read-only private files. Never bundle seeds in build artifacts or source. Use `zero-authd public-key` to provision the vault's trusted auth public key. Use `zero-auth-vaultd public-key` to provision the auth service's trusted vault receipt public key. Exchange these public files over an authenticated administrative channel.
4. Set the environment below and start each binary under its own service principal. Only the auth daemon needs the delivery command. The supplied mail/sendmail.py adapter reads the sender address from /etc/zero-auth/mail-from and submits through the operator’s local MTA. Set the MTA’s delivery policy separately. Startup applies ordered schema migrations in a transaction under a process-independent lock. Back up databases before upgrading. Restore from a snapshot for a schema rollback.
5. Obtain an ML-DSA-87 server certificate for the hostname, its matching private key and the intended ML-DSA-87 trust anchor. Distribute that anchor to compatible clients through an authenticated channel. The test CA in CI is disposable. The compiled gateway excludes elliptic-curve support. Its configuration restricts TLS 1.3 to ML-KEM-1024, ML-DSA-87 and AES-256-GCM.
6. Render the gateway configuration, validate it with `nginx -t`, start it on the intended interface, and exercise the actual hostname from each supported client before routing user traffic. Set the web root to the release's web directory. Operational logs must exclude request bodies, tokens and query strings. Use a writable runtime directory for the gateway's pid and temporary files.

| Variable | Use |
| --- | --- |
| ZERO_AUTH_AUDIENCE, ZERO_VAULT_AUDIENCE | Stable HTTPS origins for protocol audience binding |
| ZERO_AUTH_DATABASE_URL, ZERO_VAULT_DATABASE_URL | Unix-socket Postgres connection strings with different database names and credentials |
| ZERO_AUTH_SOCKET, ZERO_VAULT_SOCKET | Independent absolute Unix socket paths |
| ZERO_AUTH_SIGNING_SEED_FILE, ZERO_AUTH_OIDC_SEED_FILE | Distinct auth-grant and JWS signing seeds |
| ZERO_VAULT_AUTH_PUBLIC_KEY_FILE | Auth grant public key in hex |
| ZERO_VAULT_KEK_FILE, ZERO_VAULT_RECEIPT_SEED_FILE | Separate symmetric wrapping key and ML-DSA receipt signing seed |
| ZERO_AUTH_VAULT_PUBLIC_KEY_FILE | Vault receipt public key in hex, required to withdraw an existing backup or erase an opted-in account |
| ZERO_AUTH_MAILER, ZERO_AUTH_EMAIL_KEY_FILE | Absolute delivery executable and independent 32-byte HMAC key. The executable reads JSON containing to, purpose, code and expires_in on stdin. It exits zero only after accepting delivery. |
| ZERO_AUTH_OIDC_PREVIOUS_KEYS_FILE | Optional JSON array of up to four base64url raw ML-DSA-87 public keys from previous JWKS documents |
| ZERO_VAULT_PREVIOUS_KEK_FILE | Previous wrapping key during online rotation |
| ZERO_AUTH_ZOS_CLIENT_ID | Registered public client UUID for zOS. This enables the local resource-server exchange for reconciled accounts. |

Sample gateway invocation from the release directory (replace names and paths with provisioned values):

~~~sh
python3 ingress/render.py --hostname auth.example.test --port 443 --bind 0.0.0.0 \
  --certificate /etc/zero/tls/chain.pem --key /etc/zero/tls/leaf.key \
  --trust /etc/zero/tls/root.pem --openssl /opt/zero/tls/bin/openssl \
  --runtime /run/zero-gateway --web-root /opt/zero/web \
  --auth-socket /run/zero-auth/http.sock --vault-socket /run/zero-vault/http.sock \
  > /etc/zero/nginx.conf
/opt/zero/gateway/sbin/nginx -p /run/zero-gateway -t -c /etc/zero/nginx.conf
~~~

## Developer and zOS flow

Sign in and register the application name and one exact HTTPS callback in **Developer applications**. Distribute the `web/sdk.js` and `web/dist/` assets on the relying party's origin. Call `zeroAuth({issuer, clientId, redirectUri}).start()` during sign-in and `.finish()` on the callback. The SDK binds state and nonce to the original tab, uses S256 PKCE and verifies the ML-DSA-87 ID token against the pinned issuer, audience and expiry. Clients must support RFC 9964 AKP keys. The narrowly scoped OpenID Connect profile advertises ML-DSA-87 and no RSA fallback. An ID token can establish the signed subject until expiry. Online API authorization uses revocable opaque access tokens. First-party sessions last 15 minutes and developer tokens last at most five minutes.

The zOS browser adapter is `web/zos.js`. Mount the middleware in `integrations/zos/session.cjs` at POST `/api/oauth/zero-auth/establish` inside zos-api. Supply its private auth socket path and its existing native session issuer as `issueSession(legacyUserId, subject, req, res)`. Use the exact registered zOS client UUID in the auth daemon. The auth service redeems the developer access token once and returns only the pre-approved legacy account mapping. The public gateway denies the establishment route. zOS still owns its native session, profile, Matrix homeserver access and authorization. Enable this adapter only for an opt-in cohort. Review all old sign-in and recovery paths before declaring a zOS account PQ-only.

## Legacy data and provider scope

Run the export against a read-only zos-api snapshot and protect all intermediate files as PII. The query reads users.matrix_id, profiles.primary_email, wallets.public_address and provider IDs from authorizations. Wallets missing chain provenance retain a legacy namespace. Imported OAuth identifiers keep their original provider type and provider name. An email, handle or displayed wallet address is insufficient to select the destination account. Browser users can record their consent to their legacy zOS UUID. Separately obtain proof of legacy account control and record an evidence reference in the operator's binding manifest.

~~~sh
umask 077
psql -XAt -v ON_ERROR_STOP=1 -f migration/export-zos.sql > accounts.jsonl
# Point PGHOST/PGDATABASE/PGUSER at the destination auth database for these commands.
python3 migration/import.py --export accounts.jsonl --approved-bindings reviewed.jsonl
python3 migration/import.py --export accounts.jsonl --approved-bindings reviewed.jsonl --apply
~~~

Each reviewed JSONL row contains `legacy_id`, `account_id` and `evidence_ref`. A dry run rolls the transaction back. Review missing bindings, missing ZID consents and ownership conflicts. An apply imports eligible rows in one serializable transaction, records binding evidence and leaves uncertain accounts unbound. Re-running the same batch preserves existing ownership. Imported identifiers remain unverified. Remove staging files according to the operating organization's retention policy.

After ZID enrollment, verify a contact email in account settings to enable the email sign-in options on an enrolled device. The user can request an eight-digit code or a magic link. For a code, enter it in the initiating tab. For a link, open the email on any device, explicitly approve it, then return to the initiating tab and finish sign-in. Opening a URL alone has no effect. Only the initiating certified device can obtain the session, using a fresh, purpose-bound ML-DSA signature. Requests expire in ten minutes and allow five guesses. Removing the email or replacing the device invalidates pending requests. A new device requires the recovery kit. Implementations of ZERO_AUTH_MAILER must handle verify_contact, signin_code and signin_link. Disable link rewriting and tracking on these emails. Hosted email delivery needs a real relay, anti-abuse monitoring and a separate channel assessment. Google currently advertises RS256 for its ID tokens. Google subjects may be recorded or imported as linked metadata. A Google credential alone cannot sign into ZERO or authorize vault recovery under this policy. [Google discovery](https://accounts.google.com/.well-known/openid-configuration)

## Withdrawal, deletion and rotation

An owner can change custody or erase an account with their recovery kit. The original root signs a fresh challenge bound to the exact operation and current custody generation. For opted-in accounts, the vault first deletes the live payload, records the revoked generation and signs an erasure receipt. Auth verifies that receipt before accepting the change. Each new generation needs fresh consent. Previous grants expire after five minutes. Root-certified device replacement revokes all first-party sessions, developer access tokens and outstanding authorization codes for the retired devices.

The vault records enrollment, recovery, withdrawal and rewrap events with a hashed account UUID. Deletion removes the active account, connected identifiers, tokens and developer registrations. A short-lived hashed receipt lets the client confirm a completed deletion after a lost response. Revocation tombstones and minimal audit events survive to prevent replay and support the operator's retention policy. Expire backups and WAL under the published retention schedule. Erasure from a live database cannot retroactively erase an exported backup or a user's downloaded kit.

For OIDC rotation, publish the new public key across replicas before issuing with it. The previous-keys file can stage either a previous or upcoming public key. Switch to the new active seed while retaining the old public key for the maximum ID-token lifetime plus deployment skew. For vault wrapping-key rotation, make both keys readable on every replica, switch all writers to the new active key, then run `zero-auth-vaultd rewrap`. The command re-encrypts managed rows in small transactions and can resume after interruption. Run again to verify zero remaining rows, verify recovery, then retire the previous online key. Retain or destroy keys for historical backups according to the explicitly chosen recovery and deletion policy.

## Launch evidence

The integration suites cover device login, isolated databases, all custody modes, browser recovery, one-time codes and account mapping. The gateway suite negotiates a real pure-PQ connection and rejects unsupported handshake choices and a wrong hostname. Chromium's functional suite connects to the handlers through a test fixture. Success there does not establish stock browser compatibility with the public TLS endpoint. A production hostname, supported client/trust distribution, verified external delivery service, deployment credentials, independent review and user-authorized migration cohort are environment-specific launch inputs. Keep the legacy issuer available for unmigrated accounts during rollout. Roll back cohort routing if needed without enabling a classical downgrade for strict accounts.
