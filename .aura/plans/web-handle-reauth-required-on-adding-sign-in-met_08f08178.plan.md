---
name: 'Web: handle REAUTH_REQUIRED on adding sign-in methods'
overview: Offer a "Sign in again" action on REAUTH_REQUIRED errors, and gate the add-email, wallet and OAuth link controls behind a recent sign-in.
created_at: 2026-12-09T17:28:59Z
author: b598542951dc8aaf355154d07804b42e8b662e6e3674808623e604b97f68a256
model: claude/claude-opus-5-5
machine: aura-fen24-b598
todos:
- id: helpers
  content: lib/reauth.ts helpers + unit tests
  status: pending
- id: action-error
  content: ActionError sign-in-again action; dedupe in UpgradeConfirmStep
  status: pending
- id: methods
  content: useRecentSignIn hook and ConfirmItsYou step in SignInMethods
  status: pending
- id: e2e
  content: Update e2e specs and add reauth spec
  status: pending
- id: verify
  content: lint, typecheck, tests; ship
  status: pending
---

# Web: handle REAUTH_REQUIRED on adding sign-in methods

Offer a "Sign in again" action on REAUTH_REQUIRED errors, and gate the add-email, wallet and OAuth link controls behind a recent sign-in.

## Todos

- [ ] lib/reauth.ts helpers + unit tests
- [ ] ActionError sign-in-again action; dedupe in UpgradeConfirmStep
- [ ] useRecentSignIn hook and ConfirmItsYou step in SignInMethods
- [ ] Update e2e specs and add reauth spec
- [ ] lint, typecheck, tests; ship

<!-- end of generated header: edit below -->

## Approach

- Add `web/src/lib/reauth.ts` with two pure helpers. `REAUTH_REQUIRED` is the code constant. `reauthReturnPath(pathname)` gives the path to come back to after signing in again: the current path, except an OAuth callback (`/oauth/:provider/callback`), which is single-use, so it maps to `/account`. `reauthSignInState(pathname)` gives `{ from, reauth: true }`. Vitest unit tests cover both, since the test setup runs only node `.test.ts` files.
- `ActionError` shows a "Sign in again" button when the code is `REAUTH_REQUIRED`. The button navigates to `/signin` with that state. `UpgradeConfirmStep` drops its own sign-in button for this code so the button is not shown twice. It keeps the button for `UNAUTHORIZED`.
- Add a `useRecentSignIn(maxAgeSeconds)` hook. It returns whether the session's sign-in is recent, using `reauthStatus`, and re-renders once when that runs out (a single timeout rather than ticking every second).
- `SignInMethods`: when the sign-in is not recent, hide the "Add email" button and form. In place of the OAuth and wallet link buttons, show a new `ConfirmItsYou` step: an info alert and a "Sign in again" button that returns to `/account`. The list, removing methods and setting the primary method stay as they are.
- E2E: existing specs that add methods after `signInAs` now pass `fresh = true`. A new spec checks the confirm step and the REAUTH_REQUIRED action.

## Decisions

- Coming back from an OAuth callback goes to `/account`, not to the callback path, because the callback's state is single-use.
- An add-email form that is still open when the sign-in runs out is replaced by the confirm step. Submitting it would fail on the server anyway.
