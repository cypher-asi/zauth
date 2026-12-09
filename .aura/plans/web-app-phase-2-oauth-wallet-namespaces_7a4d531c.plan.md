---
name: 'Web app phase 2: OAuth, wallet, namespaces'
overview: Add Google/X/Epic sign-in and linking (PKCE, state in sessionStorage), SIWE wallet sign-in/sign-up/linking, a namespaces UI covering every namespace endpoint, and honest credential actions to the zauth web app, with a Playwright end-to-end test against a local zid-server.
created_at: 2026-12-09T03:01:14Z
author: 4c91ecb01038a2f926df3a55376704e0756a61ed54a6b96d8b210d690e46fc6e
model: claude/claude-opus-5-5
machine: aura-fen15-4c91
todos:
- id: api
  content: API modules and types for OAuth, wallet, namespaces
  status: pending
- id: oauth
  content: OAuth state helper, provider buttons, callback route, linking
  status: pending
- id: wallet
  content: Wallet helpers, sign-in/sign-up/link UI
  status: pending
- id: ns
  content: Namespaces pages
  status: pending
- id: creds
  content: Honest credential actions in SignInMethods
  status: pending
- id: tests
  content: Vitest unit tests and Playwright e2e against local zid-server
  status: pending
- id: gates
  content: typecheck, lint, test, cargo fmt/clippy/test, vercel-check, ship
  status: pending
---

# Web app phase 2: OAuth, wallet, namespaces

Add Google/X/Epic sign-in and linking (PKCE, state in sessionStorage), SIWE wallet sign-in/sign-up/linking, a namespaces UI covering every namespace endpoint, and honest credential actions to the zauth web app, with a Playwright end-to-end test against a local zid-server.

## Todos

- [ ] API modules and types for OAuth, wallet, namespaces
- [ ] OAuth state helper, provider buttons, callback route, linking
- [ ] Wallet helpers, sign-in/sign-up/link UI
- [ ] Namespaces pages
- [ ] Honest credential actions in SignInMethods
- [ ] Vitest unit tests and Playwright e2e against local zid-server
- [ ] typecheck, lint, test, cargo fmt/clippy/test, vercel-check, ship

<!-- end of generated header: edit below -->

## Starting point

FEN14's phase 1 app (`web/`) is on main. The branch is based on it; conventions kept: `@/` alias, `useLoad`/`useAction`, `AsyncView`, `Alert`/`Button`/`Field`, existing CSS tokens, strict CSP in `crates/zid-server/src/web_app.rs` (no change needed: OAuth is a top-level navigation, wallets are injected providers).

## OAuth (Google, X, Epic)

- `api/oauth.ts`: `GET /v1/auth/oauth/:p` (sign-in, creates the identity on first use), `POST /v1/auth/oauth/:p/callback`, `POST /v1/credentials/oauth/:p` and `/callback` (linking).
- `lib/oauthState.ts`: pending flow `{provider, purpose, state, codeVerifier, createdAt}` in sessionStorage only; consumed once by the callback; aborts on missing entry, provider mismatch, state mismatch, provider `error`, or age over 10 minutes (server TTL). Pure and unit-tested.
- Route `/oauth/:provider/callback` strips `code`/`state` from the URL, checks state before any request, then signs in or links. Only https authorization URLs are followed.
- "OAuth provider X is not configured" becomes "Sign-in with X isn't available yet." No probing on page load (initiate stores state server-side).

## Wallet (SIWE)

- `lib/ethereum.ts`: EIP-1193 `window.ethereum` (`eth_requestAccounts`, `personal_sign`), friendly errors for no wallet / user rejected; the issued message's domain must equal this site's host.
- Sign-in: `/v1/auth/wallet/nonce` then `/v1/auth/login/wallet`. A wallet with no account (404) offers sign-up: `/v1/identity/wallet/challenge` then `/verify`. Sign-up page gets a wallet choice.
- Linking from the account page: `/v1/credentials/wallet/nonce` then `/v1/credentials/wallet`.

## Namespaces

`/account/namespaces` (list, create) and `/account/namespaces/:id` (details, rename, deactivate, reactivate, delete, members list/add/change role/remove, leave). Actions shown by role (owner: all; admin: manage members; member: leave). The session's own namespace is marked default and cannot be deleted or deactivated from the UI.

## Credential actions

Server check: `PUT .../primary` is a stub that changes nothing, and `DELETE` refuses email, so neither is shown. Removal is shown for linked OAuth accounts (supported; Epic's listed id `EpicGames` is mapped to `epic_games`). The server lists only OAuth links (not email or wallets), so the copy says so.

## Tests

- Vitest: oauth state, provider id mapping, wallet helpers.
- Playwright (`npm run e2e`, `web/e2e/`): builds on a local zid-server (RocksDB temp dir) serving `web/dist`, Google configured with dummy credentials and X left unconfigured. A mock wallet (noble secp256k1) is injected. The provider redirect and the callback exchange are mocked at the network layer (the server can only reach real providers), returning a real session created through the wallet API. Per-test client IP header avoids the 100 req/min IP limit.

## Decisions

- Epic redirect path uses the slug `epic`: `/oauth/epic/callback`.
- Wallet chain ID is left to the server default.
- e2e is a separate script, not part of `npm test`, since it needs a built server and Chromium.
