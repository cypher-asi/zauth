---
name: Update stale web e2e tests
overview: 'Rewrite the email sign-up, credential and namespace end-to-end specs in web/e2e for the current backend: sign-up finishes through the emailed link in the same browser, members join a namespace by accepting an invite, and sign-in method changes need a recent sign-in. Then run the whole Playwright suite against a local build and ship.'
created_at: 2026-12-10T05:41:19Z
author: 7aba285a2faa35919968cbad90bac58d6d5d213ddef6f335cd333f725603864d
machine: local
todos:
- id: branch
  content: Start task branch with git_start_task
  status: completed
- id: build
  content: Build zid-server, wasm and web dist; install deps and Chromium
  status: in_progress
- id: support
  content: Add startEmailSignUp, signInWithEmail, createEmailAccount, acceptInvite to web/e2e/support.ts
  status: completed
- id: email
  content: Rewrite email.spec.ts for link-completed sign-up incl. other-browser restart
  status: completed
- id: credentials
  content: Update credentials.spec.ts email test to use createEmailAccount
  status: completed
- id: namespaces
  content: Rewrite namespaces.spec.ts for invites accepted via API
  status: completed
- id: verify
  content: Run typecheck, lint and the full e2e suite; fix stale failures
  status: in_progress
- id: ship
  content: Ship via git_ship and report to COO11
  status: pending
---

# Update stale web e2e tests

Rewrite the email sign-up, credential and namespace end-to-end specs in web/e2e for the current backend: sign-up finishes through the emailed link in the same browser, members join a namespace by accepting an invite, and sign-in method changes need a recent sign-in. Then run the whole Playwright suite against a local build and ship.

## Todos

- [x] Start task branch with git_start_task
- [~] Build zid-server, wasm and web dist; install deps and Chromium
- [x] Add startEmailSignUp, signInWithEmail, createEmailAccount, acceptInvite to web/e2e/support.ts
- [x] Rewrite email.spec.ts for link-completed sign-up incl. other-browser restart
- [x] Update credentials.spec.ts email test to use createEmailAccount
- [x] Rewrite namespaces.spec.ts for invites accepted via API
- [~] Run typecheck, lint and the full e2e suite; fix stale failures
- [ ] Ship via git_ship and report to COO11

<!-- end of generated header: edit below -->

## What changed on the server, and why the specs fail

Three backend changes broke the specs in `web/e2e`. App code is already up to date, so only the tests change.

- **Email sign-up.** Sign-up no longer signs you in. `signUpWithEmail` in `web/src/flows/account.ts` saves a pending sign-up secret in localStorage (`web/src/lib/pendingSignUp.ts`). The form shows "Check your email", and the account only exists once the emailed `/verify-email?token=` link is opened in that browser. `verifyEmailOnce` sends the link along with the saved secret. In another browser the server answers 400 `SIGN_UP_RESTART_REQUIRED`, `VerifyEmail.tsx` shows "This sign-up link only works in the browser where you started signing up", and the link stays unused. After that, the user signs in with email and password, and the account is already verified. Opening a used link answers `INVALID_TOKEN`. Every spec that used the old `signUpWithEmail` helper (it expected to land on `/account`) now fails.
- **Namespace members.** `POST /v1/namespaces/:id/members` now goes to `namespace_invites::invite_member` (202) and creates an invite. The person joins only after calling `POST /v1/namespaces/:id/invites/accept` with their own token. The web app has no invite UI yet, and `AddMemberForm` still says "Member added.". So the spec's row and role checks right after adding a member fail.
- **Recent sign-in.** Removing a method, choosing the primary one and revoking a device go through `require_recent_sign_in` (5 minutes, measured from when the server session was created). Namespace actions do not. Sessions made with `createWalletAccount`, or by signing in through the UI, are new, so the specs only need to sign in for real instead of reusing an old session.

## Shared helpers in `web/e2e/support.ts`

The same email sign-up code is copied into `credentials.spec.ts` and `email.spec.ts`. I'll move it into `support.ts` and fit it to the new flow:

- `startEmailSignUp(page, email, password)` fills `/signup` → "Email and password" and submits. It then waits for the "Check your email" heading and the "We sent an email to" notice.
- `signInWithEmail(page, email, password)` does the email tab on `/signin`. It moves here from `email.spec.ts`.
- `createEmailAccount(page, email, password)` starts the sign-up, opens the emailed `verify-email` link in the same page and waits for "<email> is verified". It then signs in and waits for `/account`. The new session also counts as a recent sign-in.
- `acceptInvite(login, namespaceId)` calls `POST /v1/namespaces/:id/invites/accept` with the invitee's bearer token and a fresh client IP. It throws on anything but a 2xx answer. The existing `post` helper gains an optional token for this.

## `email.spec.ts`

- The first test, renamed "email sign-up finishes through the emailed link, in the browser that started it", checks these steps in order:
  - Starting a sign-up shows "Check your email".
  - Signing in before the link is opened fails with an alert.
  - Opening the link in a second browser context (the `browser` fixture with its own client IP) shows the restart message and a "Sign up again" link.
  - Opening the same link in the first browser then works: "<email> is verified", then the "Sign in" link, then signing in. The account says "You sign in as <email>." and shows no verify banner.
  - Opening the link once more shows the used-link message.
- The old checks for an unverified account (the banner and the 403 `EMAIL_NOT_VERIFIED` on adding an email) are dropped, because sign-up can no longer create an unverified account.
- In "forgot password" and "change password", `createEmailAccount` replaces the old sign-up. In the reset test, the comment about the reset link proving the mailbox is replaced: the address is verified by the sign-up link now.
- "a bad or incomplete verification link" and "an email added from the account" stay as they are, apart from using the shared helper.

## `credentials.spec.ts`

"email addresses are listed and removed" uses `createEmailAccount` instead of signing up, opening the link and going to `/account`. Everything after that stays the same. The other tests keep their own sessions: the wallet tests pass `fresh`, and the 404 and REAUTH tests mock their answers.

## `namespaces.spec.ts`

`addMember` becomes `inviteMember`. It submits the form and waits for the 202 answer to `POST …/members` with `page.waitForResponse`. That way the test does not depend on the "Member added." wording, which ought to change once invites get UI.

The test reads the namespace id from the detail page URL (`/account/namespaces/:namespaceId`). After each invite it does three things:

- It checks that the invitee is not listed yet.
- It accepts the invite with `acceptInvite(other, namespaceId)`.
- It reloads the page and checks the member's row, with role Admin the first time.

The rest of the flow stays the same: change role, remove, deactivate and reactivate, invite again as Member and accept. Then the member opens the namespace and leaves, and the owner deletes it.

## Running it

I'll build everything in my worktree; nothing under `crates/` changes:

- `cargo build -p zid-server`, run in the background because it is long.
- In `web`: `npm ci`, then `npx playwright install chromium` if the installed browser revision doesn't match, then `npm run wasm` and `npm run build`.
- `npm run typecheck`, `npm run lint`, then `npm run e2e` for the whole suite: credentials, email, namespaces, oauth, upgrade and wallet.

If an unrelated spec fails, I'll look into it. I'll fix it if the test is stale, and report it if it points to a product bug. This brief doesn't cover changing app code. There is no `changelog.d` folder, so there is no changelog entry. Ship with `git_ship`.

## Decisions

- I'll leave app code alone. The add-member form says "Member added." when it really sent an invite, and the app has no way to see or accept invites (`GET /v1/namespace-invites`, accept and decline). That is a product gap, so I'll report it to COO11 instead of building the UI here. The spec accepts invites through the API.
- Since sign-up can't create an unverified account anymore, the e2e suite no longer covers the unverified-account banner. Unit and integration tests keep covering the server's 403.
