---
name: 'Profile fields: name, avatar, bio, status'
overview: 'Add an owner-editable profile (name, bio, status, avatar) to every zauth identity: stored in the encrypted Storage stack, validated in zid-identity-core, served over /v1/profile with a public, unguessable avatar image link.'
created_at: 2026-12-11T22:46:29Z
author: 9e970140e8b1f6ede7a2ee0c8aba0d8c5432e9ead0f8908101206fcdf519f857
model: claude/claude-opus-5-5
machine: aura-rus844-9e97
todos:
- id: core
  content: 'zid-identity-core: profile types, validation, image sniffing, errors, column families'
  status: pending
- id: service
  content: IdentityCoreService profile methods with CAS retry and unit tests
  status: pending
- id: http
  content: 'zid-server: /v1/profile, avatar upload/remove, public avatar route, error variants and mapping'
  status: pending
- id: tests
  content: stored_types round trips and HTTP integration tests
  status: pending
- id: docs
  content: API reference and error code docs
  status: pending
- id: ship
  content: fmt, clippy -D warnings, tests, git_ship
  status: pending
---

# Profile fields: name, avatar, bio, status

Add an owner-editable profile (name, bio, status, avatar) to every zauth identity: stored in the encrypted Storage stack, validated in zid-identity-core, served over /v1/profile with a public, unguessable avatar image link.

## Todos

- [ ] zid-identity-core: profile types, validation, image sniffing, errors, column families
- [ ] IdentityCoreService profile methods with CAS retry and unit tests
- [ ] zid-server: /v1/profile, avatar upload/remove, public avatar route, error variants and mapping
- [ ] stored_types round trips and HTTP integration tests
- [ ] API reference and error code docs
- [ ] fmt, clippy -D warnings, tests, git_ship

<!-- end of generated header: edit below -->

## Storage

Two new plain-key column families (values sealed like every other row; no Postgres migration, RocksDB creates missing families):

- `profiles`: `identity_id -> Profile { name, bio, status, avatar: Option<AvatarRef>, updated_at }`
- `profile_avatars`: `avatar_id -> AvatarImage { identity_id, image_type, bytes }`

Each upload gets a fresh random `avatar_id`, so an image URL is immutable (cacheable forever) and unguessable. Profile writes go through `compare_and_swap_entry` with a short re-read/re-apply retry, so a PATCH racing an upload loses nothing. Replacing or removing an avatar deletes the old image row after the profile swap; a failed swap deletes the new image.

## Core logic (zid-identity-core)

- `profile` module: types, `ProfileUpdate` with keep / clear / set per field, text validation (trim, empty clears, char limits name 64, status 100, bio 500, no control characters except newline and tab in bio), image sniffing by magic bytes (PNG, JPEG, WebP, GIF) and the 2 MiB cap. `ProfileError` with fixed messages that never echo input.
- `service/profile.rs`: inherent methods on `IdentityCoreService`: `get_profile`, `update_profile`, `set_avatar`, `remove_avatar`, `get_avatar_image`. Writes require an active identity. Module docs record the decision to keep images in zauth storage (no S3/Blob) so it can be revisited.

## HTTP (zid-server)

- `GET /v1/profile`, `PATCH /v1/profile` (JSON, absent = keep, null or "" = clear, unknown fields rejected), `PUT /v1/profile/avatar` (raw image bytes as the body, route body limit 2 MiB, under Vercel's 4.5 MB), `DELETE /v1/profile/avatar`: owner only via `AuthenticatedUser`.
- `GET /v1/avatars/:avatar_id`: public, sniffed Content-Type, `Cache-Control: public, max-age=31536000, immutable`, `Cross-Origin-Resource-Policy: cross-origin`.
- Response `{identity_id, name, bio, status, avatar_url, updated_at}`; `avatar_url` is absolute, built from `APP_BASE_URL` (the hosted app and API share one origin).
- New `ApiError` variants `PAYLOAD_TOO_LARGE` (413) and `UNSUPPORTED_MEDIA_TYPE` (415); routes live in `api/profile.rs` and are merged into the router.

## Tests and docs

- Unit: validation table, sniffing, pinned bincode layout, service round trips on the memory backend (set/clear/keep, replace deletes old image, remove, inactive identity refused).
- `stored_types`: Postgres round trips of both families.
- `tests/integration/profile.rs`: HTTP read/update, validation errors, auth required, upload/replace/remove, image served with the right type, 413/415.
- Profile section in `docs/api/v1-reference.md`, new codes in `docs/api/errors.md`.
