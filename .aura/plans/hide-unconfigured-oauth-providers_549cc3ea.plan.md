---
name: Hide unconfigured OAuth providers
overview: Add an unauthenticated GET /v1/auth/oauth/providers listing configured provider names, and have the web app show OAuth buttons only for those providers, hiding the section when none are configured or the call fails.
created_at: 2026-12-09T04:32:00Z
author: ae9f48be945424931d1f43db66b3275c6136e2a742cd86ed8af60374a0d9ea4d
model: claude/claude-opus-5-5
machine: aura-fen19-ae9f
todos:
- id: server
  content: Add providers endpoint + Rust tests
  status: pending
- id: web
  content: Web hook, OAuthSection, OAuthButtons filtering, unit tests
  status: pending
- id: e2e
  content: Update Playwright oauth spec and run all checks
  status: pending
- id: ship
  content: Merge main (after FEN18 restyle lands) and ship
  status: pending
---

# Hide unconfigured OAuth providers

Add an unauthenticated GET /v1/auth/oauth/providers listing configured provider names, and have the web app show OAuth buttons only for those providers, hiding the section when none are configured or the call fails.

## Todos

- [ ] Add providers endpoint + Rust tests
- [ ] Web hook, OAuthSection, OAuthButtons filtering, unit tests
- [ ] Update Playwright oauth spec and run all checks
- [ ] Merge main (after FEN18 restyle lands) and ship

<!-- end of generated header: edit below -->

## Server
- New `crates/zid-server/src/api/oauth_providers.rs`: `GET /v1/auth/oauth/providers` returns `{"providers": ["google", ...]}` using `OAuthProvider::api_name` slugs, in a fixed order, built from `Config.oauth_google/x/epic`. Names only; never client IDs, secrets or redirect URIs.
- Route registered before `/v1/auth/oauth/:provider` (axum prefers the static segment).
- Tests: none / one / all configured, the body never contains client ID or secret, and `/v1/auth/oauth/x` still reaches the initiate handler (400 not configured).

## Web
- `api/oauth.ts`: `listOAuthProviders()` keeps only known slugs.
- `lib/useOAuthProviders.ts`: one shared fetch per page load; failure yields an empty list (hide, never break).
- `components/OAuthSection.tsx`: heading + `OAuthButtons`, renders nothing when no providers. SignIn and SignUp use it.
- `OAuthButtons` filters to configured providers and renders nothing when empty, so the account page's link buttons follow without editing account files.
- e2e: real server (Google only) shows only Google; mocked empty list and failed call hide the section; linking test drops the X click.

## Decisions
- On a failed providers call the OAuth section is hidden rather than showing every provider, since showing them reproduces the 400s.
- The account page files are not touched; `OAuthButtons` filtering covers its link buttons.
