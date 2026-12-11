---
name: Profile fields in the account panel
overview: Let the signed-in user see and edit their name, bio and status and upload, replace or remove an avatar photo from the account page's profile panel, on top of FEN37's panel redesign and RUS844's profile API.
created_at: 2026-12-11T23:13:30Z
author: 91053940b7f9016be9fbf22387487ce73da935e3846c9e244b3bf25f6f7ea2d9
model: claude/claude-opus-5-5
machine: aura-fen38-9105
todos:
- id: api
  content: Add raw-body support, Profile type and profile API calls
  status: pending
- id: lib
  content: Add profile validation and avatar error helpers with unit tests
  status: pending
- id: ui
  content: Wire profile view, edit form and photo actions into ProfilePanel with styles
  status: pending
- id: e2e
  content: Add e2e coverage for profile editing and avatar upload/replace/remove
  status: pending
- id: verify
  content: Run lint, typecheck, build, unit tests and full e2e suite
  status: pending
- id: ship
  content: Ship through the merge queue
  status: pending
---

# Profile fields in the account panel

Let the signed-in user see and edit their name, bio and status and upload, replace or remove an avatar photo from the account page's profile panel, on top of FEN37's panel redesign and RUS844's profile API.

## Todos

- [ ] Add raw-body support, Profile type and profile API calls
- [ ] Add profile validation and avatar error helpers with unit tests
- [ ] Wire profile view, edit form and photo actions into ProfilePanel with styles
- [ ] Add e2e coverage for profile editing and avatar upload/replace/remove
- [ ] Run lint, typecheck, build, unit tests and full e2e suite
- [ ] Ship through the merge queue

<!-- end of generated header: edit below -->

## Base
Neither `aura/account-ui-redesign-panels-reference-the-fen37` nor `aura/profile-fields-name-avatar-bio-status-rus844` has landed, so this branch merges both on top of main.

## API client
- `web/src/api/client.ts`: `RequestOptions` gains `file?: Blob`, sent as the raw body (no JSON content type) for the avatar upload.
- `web/src/api/types.ts`: `Profile` type matching the server object.
- `web/src/api/profile.ts`: `getProfile`, `updateProfile`, `uploadAvatar`, `removeAvatar`.

## Browser checks
`web/src/lib/profile.ts` mirrors the server rules: trim, character counts by code point (name 64, status 100, bio 500), no control characters (bio allows newline and tab), and the avatar file check (PNG/JPEG/WebP/GIF by type, 2 MiB max). It also turns 413/415 avatar answers into readable messages. Unit tests beside it.

## UI
- `ProfilePanel` loads the profile with the identity and tier, and keeps the latest profile returned by each edit.
- View mode: avatar (identicon fallback), name (placeholder "No name yet"), the user's own status line directly under the name, then the sign-in address, the account status line (Active/Frozen, unchanged), and the bio (placeholder "No bio yet.", newlines kept). "Edit profile" button.
- Photo actions sit under the avatar and apply immediately: "Upload photo" / "Change photo" (a hidden file input behind a button) and "Remove photo". Errors show next to them.
- Edit mode: Name, Status and Bio fields with character counters, inline per-field errors, Save/Cancel; server errors in `ActionError`.
- No new text says "Self-custody" or "Managed by zid", so the e2e checks stay exact.

## Security headers
`avatar_url` is built from `APP_BASE_URL`, which is the app's own origin in production and in e2e, so `img-src 'self'` already allows it. The e2e test checks the image actually renders under the CSP; no Rust change unless it fails.

## Tests
- Vitest: validation, avatar file checks, error mapping, raw-body request.
- Playwright `web/e2e/profile.spec.ts`: edit name/status/bio and see them after reload; clear them; over-limit blocked in browser; upload a PNG (image renders), replace it, a fake PNG gets the server's wrong-type message, a too-large file is refused in the browser, remove brings the identicon back.
- Run lint, typecheck, build, unit tests and the full e2e suite against a local zid-server, then ship.
