---
name: Update stale web e2e tests
overview: Bring the Playwright suite in web/e2e back in line with the server and app changes merged since it was last touched (email sign-up via emailed link, namespace invites, recent sign-in for destructive actions), adding the small invite UI the namespace flow now needs, and prove it green locally.
created_at: 2026-12-10T05:37:42Z
author: 2abe16a806184633a1a081f31f958f834f497a06757f1a8c73befcd508bb01fd
machine: local
todos:
- id: build-env
  content: Build zid-server, web deps, wasm, dist and Chromium; run npm run e2e and record failures
  status: cancelled
- id: report
  content: Check the checkout is clean (tracked and untracked) and report baseline failures to COO11
  status: cancelled
---

# Update stale web e2e tests

Bring the Playwright suite in web/e2e back in line with the server and app changes merged since it was last touched (email sign-up via emailed link, namespace invites, recent sign-in for destructive actions), adding the small invite UI the namespace flow now needs, and prove it green locally.

## Todos

- [-] Build zid-server, web deps, wasm, dist and Chromium; run npm run e2e and record failures
- [-] Check the checkout is clean (tracked and untracked) and report baseline failures to COO11

<!-- end of generated header: edit below -->

## Why the suite is stale

The e2e specs were last changed in `e7340d31`. Since then 16 commits landed that change behaviour the specs drive through the real local zid-server. CI does not run e2e (only typecheck, lint, vitest and the wasm build), so nothing caught it. Reading the diffs, three changes break the suite for sure, and a few more might:

- **Email sign-up (M3, Low 10).** `register/finish` no longer creates an account or a session. The app now shows "Check your email"; the account exists only when the emailed link is opened in the same browser (it sends a `pending_sign_up_secret` kept in localStorage under `zid.pendingSignUps`), and the user then signs in. The `signUpWithEmail` helpers in `web/e2e/email.spec.ts` and `web/e2e/credentials.spec.ts` still expect to land on `/account`, and the first email test still expects an unverified account with the "Verify your email." banner, which sign-up can no longer produce.
- **Namespace invites (Low 9).** `POST /v1/namespaces/:id/members` now creates an invite (202), and the invitee becomes a member only after `POST /v1/namespaces/:id/invites/accept`. The web app still says "Member added." and has no way to see or accept an invite, so `web/e2e/namespaces.spec.ts` fails at the first member-row check and the app's own flow is broken.
- **Recent sign-in for destructive actions (Low 14).** Removing a method, setting the primary and revoking a device now need a sign-in from the last 5 minutes. Tests that reach the real server for these already use `signInAs(..., true)` or sign in for real; the comments that say removal needs no recent sign-in need fixing.
- **Might break:** login lockout per client, wallet nonces issued for every wallet (linkage checked at verify), verified-only methods, introspection ownership on the Status page, and the PageGrid layout change. These are only found by running the suite.

## Phase 1: Run it locally first

Cloud machines are down, so everything runs on this machine. Build what `web/playwright.config.ts` needs: `cargo build -p zid-server`, then in `web/` run `npm ci`, `npm run wasm`, `npm run build` and `npx playwright install chromium`. Run `npm run e2e` once and record every failing test with its reason before editing, so the fixes cover what actually fails and not only what the diffs suggest.

## Phase 2: The namespace invite UI the flow needs

The namespace spec tests the UI end to end, so it cannot pass while the app cannot accept an invite. Keep this small and built from existing components (`Section`, `ItemList`, `ItemRow`, `Button`, `Alert`, `AsyncView`):

- In `web/src/api/types.ts` add `NamespaceInvite` (namespace_id, optional namespace_name, identity_id, role, invited_by, created_at, expires_at).
- In `web/src/api/namespaces.ts` rename `addMember` to `inviteMember` returning `NamespaceInvite`, and add `listInvites` (`GET /v1/namespace-invites`), `acceptInvite` and `declineInvite`.
- `web/src/pages/namespaces/AddMemberForm.tsx` becomes an invite form: title "Invite a member", button "Invite member", success "Invite sent. They become a member once they accept it on their Namespaces page." The role hint is unchanged.
- A new `web/src/pages/namespaces/PendingInvites.tsx` lists the caller's invites (namespace name, role, expiry) with Accept and Decline buttons, and renders nothing when there are none. `web/src/pages/Namespaces.tsx` shows it above "Your namespaces" and reloads the namespace list after an accept.

The intro text on the Namespaces page changes "add other zid accounts" to "invite other zid accounts".

## Phase 3: Update the specs

- `web/e2e/email.spec.ts`: `signUpWithEmail` fills the form, expects "Check your email", opens the emailed `verify-email` link, expects "is verified", and signs in with email and password to reach `/account`. The first test becomes "email sign-up creates the account only when the emailed link is opened in this browser": sign-in fails before the link, the link opened in a second browser context shows the sign-up-again message and stays unused, the same link in the original browser verifies, sign-in then shows "You sign in as …." with no banner, and reopening the link shows the used-link message. Remove the add-email-while-unverified part, which sign-up can no longer reach.
- Move the shared `signUpWithEmail` and `signInWithEmail` into `web/e2e/support.ts` so `credentials.spec.ts` and `email.spec.ts` use one copy, and drop the now redundant verify step in the credentials email test.
- `web/e2e/namespaces.spec.ts`: the owner invites, the invitee sees the invite on `/account/namespaces` and accepts, then the owner changes the role and removes them; a second invite as Member is accepted and the member leaves; the owner deletes the namespace. Add a short second test where an invite is declined and the namespace never appears for the invitee.
- `web/e2e/credentials.spec.ts`: fix the comment about removal needing no recent sign-in, and add a check that an older session removing a method gets the REAUTH_REQUIRED "Sign in again" offer from the real server.
- Fix whatever else Phase 1 found, matching the current UI text rather than changing the app, unless the app is plainly wrong.

## Checks and shipping

In `web/`: `npm run typecheck`, `npm run lint`, `npm test` and a full `npm run e2e`, all green, run twice to rule out flakes. Then `git_ship` on a fresh branch from `git_start_task`. No changelog folder exists, so no entry.

## Decisions

- Adding the invite UI is in scope: the server replaced direct adds with invites, and without it the web app tells owners "Member added." when nobody was added. The alternative, accepting invites through the API inside the test, would hide a broken product flow.
- Specs follow the current app text; app copy changes only for the invite wording above.
