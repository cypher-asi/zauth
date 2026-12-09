---
name: Fix Low 10 (sign-up completion bound to client) and Low 14 (reauth on destructive actions)
overview: Email sign-up links complete only together with a pending-sign-up secret returned to the starting client, sign-up mail gets a per-address cooldown, and remove-method, set-primary and revoke-machine require a recent sign-in. Web app updated to match.
created_at: 2026-12-09T20:14:19Z
author: 78ac3e300bba20b67ce96e1e447d9b725a9a539dc1e3571d24a29185077a3b24
model: claude/claude-opus-5-5
machine: aura-rus797-78ac
todos:
- id: backend-low10
  content: 'Service + API: pending sign-up secret, verify with secret, per-address sign-up cooldown, unit tests'
  status: pending
- id: backend-low14
  content: Recent sign-in check on remove/set-primary/revoke_machine + integration tests
  status: pending
- id: web
  content: 'Web app: keep/send pending secret; reauth handling on remove/set-primary/revoke'
  status: pending
- id: ship
  content: fmt, clippy -D warnings, cargo test --all --all-features, changelog, ship
  status: pending
---

# Fix Low 10 (sign-up completion bound to client) and Low 14 (reauth on destructive actions)

Email sign-up links complete only together with a pending-sign-up secret returned to the starting client, sign-up mail gets a per-address cooldown, and remove-method, set-primary and revoke-machine require a recent sign-in. Web app updated to match.

## Todos

- [ ] Service + API: pending sign-up secret, verify with secret, per-address sign-up cooldown, unit tests
- [ ] Recent sign-in check on remove/set-primary/revoke_machine + integration tests
- [ ] Web app: keep/send pending secret; reauth handling on remove/set-primary/revoke
- [ ] fmt, clippy -D warnings, cargo test --all --all-features, changelog, ship

<!-- end of generated header: edit below -->

## Low 10: sign-up completion bound to the starting client

- `start_email_sign_up` returns `StartedEmailSignUp { email: Option<IssuedEmailToken>, pending_secret: PendingSignUpSecret }`. The secret is 32 CSPRNG bytes (hex); its BLAKE3 hash is stored in `PendingSignUp` (new `#[serde(default)] secret_hash`). A secret is returned for every address and outcome, so the answer still says nothing about the address.
- `register/finish` answers `202 {"status":"accepted","pending_sign_up_secret":"<64 hex>"}`.
- `verify_email(token, pending_sign_up_secret)`: for a `CompleteSignUp` token the secret must match (constant time) before the token is consumed; otherwise it fails with new `AuthMethodsError::SignUpStartedElsewhere` -> 400 `SIGN_UP_RESTART_REQUIRED`, and nothing is created. `POST /v1/auth/email/verify` takes optional `pending_sign_up_secret`. Other purposes ignore it.
- Per-address cooldown: `issue_email_token` also claims a pacing slot keyed `(complete_sign_up, nil, email)` with compare-and-swap for sign-up mail, so one address gets at most one sign-up email per `EMAIL_TOKEN_COOLDOWN_SECS`, on top of the existing daily per-address cap. Attempts still never replace each other's links.

## Low 14: recent sign-in on destructive actions

- Generalize `authorize_new_sign_in_method` into a shared `require_recent_sign_in` helper (same `ReauthRequired { max_age_secs }` error) and call it from `remove_credential`, `set_primary` and `revoke_machine`.
- Integration tests: aged session gets 401 `REAUTH_REQUIRED` on each of the three; a fresh sign-in succeeds.

## Web app

- Keep the pending secret in `localStorage` after sign-up, send it with `/v1/auth/email/verify`, clear on success; show a "sign up again" message on `SIGN_UP_RESTART_REQUIRED`.
- Remove, set-primary and revoke-device handle `REAUTH_REQUIRED` the way adding a method does.

## Decisions

- A wrong or missing secret does not consume the link: the token alone and the secret alone are each useless, and the owner can still open the link in the browser that started the sign-up (mail apps often open links elsewhere). The page tells the user to open it there or sign up again.
- Pending sign-ups written before this change carry no secret hash and can no longer be completed; users sign up again.
