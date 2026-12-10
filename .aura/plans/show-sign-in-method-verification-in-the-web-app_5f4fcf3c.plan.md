---
name: Show sign-in method verification in the web app
overview: Each row on the account page's sign-in methods list says whether the method is verified, when (or that the time is unknown), and how, using the fields RUS824 added to GET /v1/credentials.
created_at: 2026-12-10T08:06:17Z
author: 22ec1d814a11c5f3964152c5e791d7b3aafcd964e8f5e28f418dfcfac0b828a4
model: claude/claude-opus-5-5
machine: aura-fen31-22ec
todos:
- id: base
  content: Start task branch and merge RUS824's server branch
  status: pending
- id: types
  content: Extend Credential type
  status: pending
- id: format
  content: Add verification formatting helpers with unit tests
  status: pending
- id: ui
  content: Show the verification line in CredentialList
  status: pending
- id: e2e
  content: Update e2e specs and run lint, typecheck, unit and e2e
  status: pending
- id: ship
  content: Ship through the merge queue
  status: pending
---

# Show sign-in method verification in the web app

Each row on the account page's sign-in methods list says whether the method is verified, when (or that the time is unknown), and how, using the fields RUS824 added to GET /v1/credentials.

## Todos

- [ ] Start task branch and merge RUS824's server branch
- [ ] Extend Credential type
- [ ] Add verification formatting helpers with unit tests
- [ ] Show the verification line in CredentialList
- [ ] Update e2e specs and run lint, typecheck, unit and e2e
- [ ] Ship through the merge queue

<!-- end of generated header: edit below -->

## Base
RUS824's server branch `aura/sign-in-method-verification-details-976aa1d9` is still in the queue, so it is merged into this branch so the e2e runs against the real API. If it lands first the merge is a no-op.

## Types
`Credential` in `web/src/api/types.ts` gets `verified_at: string | null`, `verification_method: 'email_link' | 'wallet_signature' | 'oauth' | null`, `verification_provider: string | null`, and `last_used_at: string | null` (always present now).

## Formatting
`web/src/lib/credentials.ts` gets `verificationMethodLabel` (plain words: "email link", "wallet signature", "signing in with Google/X/Epic Games", provider falling back to the method's own provider when null) and `verificationSummary`:
- verified, time known: "Verified by email link on <formatDate>";
- verified, time null or unparseable: "Verified by wallet signature, date unknown";
- verified with no method (defensive): "Verified on <date>" / "Verified, date unknown";
- unverified: a hint how to verify (email: open the emailed link; others: link it again), since the existing "Not verified" / "Unlinked" badge already says it is not verified.

## UI
`CredentialList.tsx` row adds one more muted `Text` line with the summary, under the existing kind/added/last-used line. No new components or styles.

## Tests
Unit tests in `credentials.test.ts` cover every method, providers, null time, null method, invalid time, unverified. The credentials e2e asserts the wallet rows show "Verified by wallet signature on"; the oauth e2e mock gets the full response shape and asserts "Verified by signing in with Epic Games". Then lint, typecheck, vitest, e2e, and ship.
