---
name: 'Web app: email verification and password reset'
overview: Add /verify-email, /reset-password and /forgot-password pages, change-password for signed-in users, a verify-your-email banner with resend, and EMAIL_NOT_VERIFIED handling with a resend action wherever it can come back, built on FEN15's phase 2 branch and covered by unit and Playwright e2e tests against a local zid-server.
created_at: 2026-12-09T03:28:00Z
author: 73a51e0b394525523af56a7dc54c98b79eddac9282b9f7eaf1eed0c28f82ac48
model: claude/claude-opus-5-5
machine: aura-fen16-73a5
todos:
- id: api
  content: API module, types, client messages, useAction error code
  status: pending
- id: flows
  content: Password/verification flows with unit tests
  status: pending
- id: status
  content: EmailStatusProvider, banner, resend button, ActionError wired into linking/adding/approval
  status: pending
- id: pages
  content: Verify-email, forgot-password, reset-password pages, routes, sign-in link
  status: pending
- id: account
  content: Change-password card, add-email check-inbox notice, sign-up welcome
  status: pending
- id: e2e
  content: Playwright config (log provider + log file), helpers and email.spec.ts
  status: pending
- id: verify
  content: Typecheck, lint, unit, build, e2e; ship through merge queue
  status: pending
---

# Web app: email verification and password reset

Add /verify-email, /reset-password and /forgot-password pages, change-password for signed-in users, a verify-your-email banner with resend, and EMAIL_NOT_VERIFIED handling with a resend action wherever it can come back, built on FEN15's phase 2 branch and covered by unit and Playwright e2e tests against a local zid-server.

## Todos

- [ ] API module, types, client messages, useAction error code
- [ ] Password/verification flows with unit tests
- [ ] EmailStatusProvider, banner, resend button, ActionError wired into linking/adding/approval
- [ ] Verify-email, forgot-password, reset-password pages, routes, sign-in link
- [ ] Change-password card, add-email check-inbox notice, sign-up welcome
- [ ] Playwright config (log provider + log file), helpers and email.spec.ts
- [ ] Typecheck, lint, unit, build, e2e; ship through merge queue

<!-- end of generated header: edit below -->

## Starting point

FEN15's phase 2 branch is not on main yet, so this branch merges `origin/aura/web-app-phase-2-oauth-wallet-namespaces-fen15` first (done) and builds on its Playwright setup.

Server routes (RUS737, on main): `POST /v1/auth/email/verify {token}`, `POST /v1/auth/email/verify/resend {email}` (202), `GET /v1/auth/email/status` (404 when the identity has no email), `POST /v1/auth/password/reset/request {email}` (202), `reset/init {token, registration_request}`, `reset/finish {token, registration_upload}`, `password/change/init {email, credential_request, registration_request}`, `change/finish {login_state_id, credential_finalization, registration_upload}`. Reset and change revoke every session of the identity.

## API and flows

- New `src/api/emailAccount.ts` with the calls above; `EmailStatus` type; `email_verified` on `IdentityCreationResponse`.
- `client.ts`: friendly `INVALID_TOKEN` text; `EMAIL_NOT_VERIFIED` text keeps "Verify your email address first" and also names devices and upgrades.
- New `src/flows/password.ts`: `resetPassword(token, password)` (OPAQUE registration through reset init/finish), `changePassword(call, email, current, next)` (OPAQUE login and registration started together, wrong current password reported as such), and `verifyEmailOnce(token)` which dedupes by token so React StrictMode's double effect cannot burn a single-use link.
- `useAction` also returns the error code so views can react to `EMAIL_NOT_VERIFIED`.

## Email status and banner

- `EmailStatusProvider` (inside the session provider) loads `/v1/auth/email/status` once per signed-in identity, treats 404 as "no email", and reloads when the window regains focus while unverified (the link is usually opened in another tab).
- `VerifyEmailBanner` in `Layout` for signed-in unverified users: names the address and offers "Resend verification email" (`ResendVerificationButton`, which says the email was sent and disables itself).
- `ActionError` component: an error alert that, for `EMAIL_NOT_VERIFIED`, adds the resend button and reloads the email status. Used by adding email, wallet and OAuth linking, the OAuth link callback and device approval. The web app has no upgrade UI, so upgrade relies on the friendly message.

## Pages

- `/verify-email?token=`: verifies on load; states for verifying, success (address shown, link to account or sign-in) and invalid/expired/missing token with a form to email a new link.
- `/forgot-password`: email form (prefilled from the sign-in form) answering the same "if an account uses this address" message whatever the address.
- `/reset-password?token=`: new password and confirmation; success says every session was signed out and links to sign-in; invalid/expired token links to request a new one. Clears this browser's session after a reset.
- Sign-in email tab gets a "Forgot your password?" link.
- Account page: a "Password" card when the identity has an email, with a change-password form (current, new, confirm). After the change the app signs in again with the new password so the user stays signed in; if that fails it sends them to sign-in.
- Adding an email answers "Check {email} for a link to confirm this address…" instead of "Email sign-in added."; email sign-up's welcome says a verification link was sent.

## Tests

- Unit (vitest): flows with mocked API and crypto worker (change-password message order and wrong-password mapping, reset flow, verify dedupe), client error mapping for `INVALID_TOKEN`/`EMAIL_NOT_VERIFIED`, token extraction helper.
- E2E (Playwright): server gets `EMAIL_PROVIDER=log`, `APP_BASE_URL` and its output written to a log file the tests read links from. Specs: email sign-up shows banner, adding an email while unverified explains and offers resend, verify link clears banner, reusing it shows invalid state; bogus token page and resend form; forgot-password to reset to sign-in with the new password; change password while signed in; adding an email from a wallet account shows check-your-inbox and the link attaches it.
- Run web typecheck, lint, unit tests, build and e2e; no Rust changes expected.

## Decisions

- Verification runs automatically when the page opens (no extra click); the dedupe keeps it single-use safe.
- After a password change the app re-signs in with the new password rather than dropping the user at sign-in.
- After a password reset the local session is cleared, since the server revoked the identity's sessions.
