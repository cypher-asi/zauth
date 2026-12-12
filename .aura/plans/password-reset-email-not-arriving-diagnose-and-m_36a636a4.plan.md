---
name: 'Password reset email not arriving: diagnose and make skipped emails visible'
overview: 'Production shows email sending is configured and healthy but has never tried to send a single email, so the reset for m@zode.org most likely found no email+password sign-in for that address and sent nothing, as designed. Confirm delivery with one disposable-address test, then fix the real gap in zauth: production logs never say why a request ended without an email.'
created_at: 2026-12-12T19:33:43Z
author: 8c6149428cabc6bd32938ce67b4123cdf92512e687740265753fa717ecc45533
machine: local
todos:
- id: start
  content: Start the task branch with git_start_task
  status: completed
- id: probe
  content: Send one sign-up email to a mail.tm disposable address via Playwright; check /ready last_send and the inbox
  status: completed
- id: skip-reasons
  content: Add NoEmailReason + log_no_email in zid-methods and call it at every no-email return
  status: completed
- id: log-filter
  content: Add DEFAULT_LOG_FILTER in zid-server, use it in main.rs and Dockerfile.vercel; audit newly visible log lines for PII
  status: completed
- id: tests
  content: Add log-capture tests in zid-methods and filter/Dockerfile sync tests in zid-server
  status: completed
- id: checks
  content: Run fmt, clippy and tests for zid-methods and zid-server (default features, no RocksDB)
  status: completed
- id: ship
  content: Ship with git_ship and report root cause, user step and logging status to COO11
  status: in_progress
- id: notice
  content: Reset for an address without password sign-in emails a NoPasswordNotice (new purpose appended, template in zid-server), paced like other emails
  status: completed
- id: web-copy
  content: Adjust ForgotPassword success copy for the notice (frontend-engineer)
  status: completed
  assignee: frontend-engineer
---

# Password reset email not arriving: diagnose and make skipped emails visible

Production shows email sending is configured and healthy but has never tried to send a single email, so the reset for m@zode.org most likely found no email+password sign-in for that address and sent nothing, as designed. Confirm delivery with one disposable-address test, then fix the real gap in zauth: production logs never say why a request ended without an email.

## Todos

- [x] Start the task branch with git_start_task
- [x] Send one sign-up email to a mail.tm disposable address via Playwright; check /ready last_send and the inbox
- [x] Add NoEmailReason + log_no_email in zid-methods and call it at every no-email return
- [x] Add DEFAULT_LOG_FILTER in zid-server, use it in main.rs and Dockerfile.vercel; audit newly visible log lines for PII
- [x] Add log-capture tests in zid-methods and filter/Dockerfile sync tests in zid-server
- [x] Run fmt, clippy and tests for zid-methods and zid-server (default features, no RocksDB)
- [~] Ship with git_ship and report root cause, user step and logging status to COO11
- [x] Reset for an address without password sign-in emails a NoPasswordNotice (new purpose appended, template in zid-server), paced like other emails
- [x] Adjust ForgotPassword success copy for the notice (frontend-engineer) (@frontend-engineer)

<!-- end of generated header: edit below -->

## What production already tells us

I only read production: `https://zauth.zero.tech/ready` and `/health`. Production runs main at `e9d7acf`. `/ready` answers:

```json
{"email":"resend","email_delivery":{"from_domain":"zero.tech","from_domain_status":"verified","last_send":null}}
```

- **The provider is set up.** `RESEND_API_KEY` is set. The key can list domains, so it is valid and not a send-only key. The From domain `zero.tech` is verified in that Resend account. So the cause is not a missing secret or a DNS problem.
- **No send was ever tried.** `last_send` is saved in Postgres (`CF_EMAIL_DELIVERY_STATUS`) by every instance on every attempt, whether it succeeds or fails (`Mailer::send_token` in `crates/zid-server/src/email/mod.rs`). It is still null, so since that feature shipped on Dec 9 no instance has even tried to send an email. That covers the user's request too. A provider rejection, a timeout or a hidden send error would have shown up there as `rejected`, `timeout` or `transport_error`.
- **So no reset token was created.** `request_password_reset` (`crates/zid-methods/src/service/password.rs`) returns without an email in three cases: the address has no email+password sign-in (no `CF_AUTH_CREDENTIALS` row), a cooldown is running, or the daily cap was reached. The cooldown and the cap both need an earlier email to that address, and there wasn't one. That leaves **m@zode.org has no password sign-in on zauth.zero.tech**. Either the account signs in with Google or a wallet (an OAuth link stores the provider's email, but there is no password to reset), or the sign-up link was never opened, or the user has no account on this deployment. Rate limiting is ruled out: a 429 shows an error in the form, not the success message.

I can't read the database or the Vercel logs (the Vercel CLI here is logged out), so I can't name which of the three it is. The user can see it themselves (see "What the user must do").

## Is a send failure visible?

Yes. A failed send is logged at error level by `zid_server` ("Email not sent", with the purpose, the recipient's domain and the cause). `/ready` also reports it as `last_send` with its category.

What is **not** visible is a request that ended **without** trying to send. That is exactly what happened here:
- A reset for an address with no password sign-in logs nothing.
- Cooldown, daily cap and race skips are logged at `debug` in `zid_methods`.
- Production runs with `RUST_LOG=zid_server=info,tower_http=info` (set in `Dockerfile.vercel`, line 110). That level drops every event from `zid_methods`, `zid_storage`, `zid_sessions`, `zid_policy` and the other zauth crates. Even those crates' existing info and warn lines never reach the Vercel logs.

Fixing this gap is the zauth change.

## Step 1: one delivery test to a disposable address

This confirms end to end that Resend sends, and doesn't involve the user's address. It is the only write to production: one pending sign-up token, which expires within 24 hours and claims nothing.

- Create a mailbox with the mail.tm API (`POST https://api.mail.tm/accounts` and `/token`; its domain is currently `euploading.com`).
- Run a throwaway Playwright script from `/tmp` that loads `playwright` from `/home/n3o/code/zauth/web/node_modules` (read-only use; Chromium is already installed). It opens `https://zauth.zero.tech/signup`, chooses email and submits the disposable address with a random password. The OPAQUE client runs in the page, so no Rust client is needed.
- Check `/ready`: `last_send` should become `{"outcome":"sent"}`. Then poll `GET https://api.mail.tm/messages` for the sign-up email.
- If it arrives, the diagnosis above holds. If `last_send` shows `rejected` or `timeout`, the cause is the provider: report its category and the setting the user must fix, and still ship the logging below.

## Step 2: log why no email was sent (zid-methods)

Add a small `NoEmailReason` enum with `as_str()` and one helper, `log_no_email(purpose, reason, email)`. It logs at **info** with the fields `purpose`, `reason` and `recipient_domain` (the part after `@`, as `Mailer::send_token` already does), and never the address. Put both in a new module `crates/zid-methods/src/service/email_skip.rs` so `email_tokens.rs` stays under 500 lines.

Call it at every point where an email-issuing request ends without a token:
- In `issue_email_token` (`email_tokens.rs`): `cooldown` (purpose slot and sign-up address slot), `daily_cap` and `raced`. These replace the three `debug!` lines.
- In `request_password_reset` (`password.rs`): `no_password_sign_in` when there is no credential.
- In `resend_email_verification` (`email_account.rs`): `no_password_sign_in`, and `already_verified` for an address that is already verified.
- In `email_credential_register_finish`: `address_claimed`, replacing its current info line.

The answer and its timing stay as they are, so nothing changes for enumeration safety. Only operators with log access see the reason.

## Step 3: let production show zauth's own logs (zid-server)

- Add `pub const DEFAULT_LOG_FILTER` in a new small module `crates/zid-server/src/logging.rs`: `warn` for dependencies and `info` for `zid_server`, `zid_methods`, `zid_sessions`, `zid_storage`, `zid_policy`, `zid_identity_core`, `zid_integrations` and `tower_http`. Use it in `init_tracing` in `crates/zid-server/src/main.rs` when `RUST_LOG` is unset.
- Set `RUST_LOG` in `Dockerfile.vercel` to the same string.
- Before switching it on, check every `info!`, `warn!` and `error!` in those crates that becomes visible, so none carries an email, IP or wallet address in clear text. From a first grep they only carry identity ids. Fix any that do, using `recipient_domain` or the existing `LogPseudonyms`.

## Step 4: tests

- **zid-methods** (new `email_skip_tests.rs` beside the other email tests, using `memory_service()`; add `tracing-subscriber` as a dev-dependency from the workspace and commit the updated `Cargo.lock`). Capture the logs with `tracing::subscriber::set_default` and a buffer writer, as `crates/zid-server/src/extractors.rs` does. Cover these cases:
  - A reset for an unknown address returns `None` and logs `reason=no_password_sign_in` and `recipient_domain=example.com`, never the full address.
  - A second reset within the cooldown logs `reason=cooldown`.
  - A verification resend for a verified address logs `reason=already_verified`.
- **zid-server** (`logging.rs` unit tests):
  - An `EnvFilter` built from `DEFAULT_LOG_FILTER` lets through info events from targets `zid_methods::service` and `zid_server`, and drops info from a dependency target such as `sqlx::query`.
  - The `RUST_LOG` line in `Dockerfile.vercel` (via `include_str!`) equals `DEFAULT_LOG_FILTER`, so the two can't drift apart.
- Run `cargo fmt`, `cargo clippy -p zid-methods -p zid-server --all-targets -- -D warnings` and `cargo test -p zid-methods -p zid-server`, with default features only, so RocksDB is never built. Also run `bash scripts/check_file_size.sh` if it exists.

Then ship with `git_ship`. This repo has no `changelog.d/`.

## What the user must do

Sign in at https://zauth.zero.tech the way you usually do (Google or wallet) and open Account. If no email-with-password sign-in method is listed for m@zode.org, that is why no email came. Add m@zode.org with a password there. It emails a verification link, and once that link is opened, password sign-in and password resets work. If you have no account at all, sign up at https://zauth.zero.tech/signup with m@zode.org. If Vercel's Production environment sets `RUST_LOG` itself, it overrides the image: change it to the new default or remove it, or the new reason lines won't show.

## Decisions

- **No email to addresses without a password.** Reset requests for such addresses still send nothing, which keeps today's enumeration-safe behaviour. A follow-up worth considering is a notice email like the existing `AccountExists` notice for sign-ups ("this address has no password on zauth; sign in with Google or your wallet"). It would have answered this user directly, but it is a product change that sends mail to non-users, so it isn't part of this fix.
- **Domain only in the logs.** Skip reasons log the recipient's domain, not a pseudonym. That matches the existing "Email sent" and "Email not sent" lines and is enough to match a user's report by time.
- **Wider default log filter.** The default filter moves from `zid_server` only to all zauth crates at info, with dependencies at warn. Local dev loses `zid_server=debug` by default; set `RUST_LOG` to get it back.
