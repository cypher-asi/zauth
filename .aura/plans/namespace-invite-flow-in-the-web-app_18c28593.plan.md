---
name: Namespace invite flow in the web app
overview: 'Make the web app match the server''s invite-based namespace membership: owners and admins send invites instead of adding members, invitees accept or decline their pending invites on the Namespaces page, and the new 400/404/409 cases read clearly.'
created_at: 2026-12-10T06:20:03Z
author: 73b90d5d52ffcffab8fd2333db03ec9795fb242414c4ece4e09fdd6d16a5f38f
machine: local
todos:
- id: branch
  content: Start task branch, confirm worktree is not the user's checkout, npm ci in web/
  status: completed
- id: api
  content: Add NamespaceInvite type, inviteMember/listInvites/acceptInvite/declineInvite and API tests
  status: completed
- id: lib
  content: Add inviteNamespaceLabel and error-wording helpers with tests
  status: completed
- id: invite-form
  content: Rename AddMemberForm to InviteMemberForm with invite wording; personal-namespace guard in settings
  status: completed
- id: pending
  content: Add PendingInvites with accept/decline on the Namespaces page
  status: completed
- id: verify
  content: Run typecheck, lint, unit tests, build and a flow check
  status: completed
- id: ship
  content: Ship with git_ship, note FEN28, report to COO11
  status: in_progress
---

# Namespace invite flow in the web app

Make the web app match the server's invite-based namespace membership: owners and admins send invites instead of adding members, invitees accept or decline their pending invites on the Namespaces page, and the new 400/404/409 cases read clearly.

## Todos

- [x] Start task branch, confirm worktree is not the user's checkout, npm ci in web/
- [x] Add NamespaceInvite type, inviteMember/listInvites/acceptInvite/declineInvite and API tests
- [x] Add inviteNamespaceLabel and error-wording helpers with tests
- [x] Rename AddMemberForm to InviteMemberForm with invite wording; personal-namespace guard in settings
- [x] Add PendingInvites with accept/decline on the Namespaces page
- [x] Run typecheck, lint, unit tests, build and a flow check
- [~] Ship with git_ship, note FEN28, report to COO11

<!-- end of generated header: edit below -->

## Why this is needed

The server now treats `POST /v1/namespaces/:id/members` as an invite: it answers 202 with an invite (`namespace_id`, `identity_id`, `role`, `invited_by`, `created_at`, `expires_at`), the same whether or not the account exists, and the invitee joins only after `POST /v1/namespaces/:id/invites/accept` (201, a member). `GET /v1/namespace-invites` lists the caller's pending invites with `namespace_name`, and `POST …/invites/decline` answers 204. The web app still types the call as returning a member, says "Member added." in `web/src/pages/namespaces/AddMemberForm.tsx`, and has no way to see, accept or decline invites, so invited users can't join.

This reuses FEN29's plan (`.aura/plans/namespace-invite-flow-in-the-web-app_a8b369b7.plan.md` in the user's checkout), checked against the code on main, with two additions: clearer wording for the 404 and 409 cases, and hiding deactivate/delete on a personal namespace. All work is in my own worktree under `web/src`; `web/e2e` is FEN28's and is not touched. The worktree has no `node_modules`, so I run `npm ci` in its `web/` first.

## API layer

- `web/src/api/types.ts` gains `NamespaceInvite`: `namespace_id`, optional `namespace_name`, `identity_id`, `role: NamespaceRole`, `invited_by`, `created_at`, `expires_at`.
- In `web/src/api/namespaces.ts`, `addMember` becomes `inviteMember` returning `NamespaceInvite`. New `listInvites` (`GET /v1/namespace-invites`, unwrapping `invites`), `acceptInvite` (returns `NamespaceMember`) and `declineInvite` (null). `createNamespace` already sends only `{ name }`, so no `namespace_id` is sent; a test pins that.
- New `web/src/api/namespaces.test.ts` passes a `vi.fn()` as the `Authed` call and checks path, method and body of each call, including URL encoding of the id and the create body.
- The stale "and namespaces" deferred note at the top of `web/src/api/zid.ts` is removed.

## Error wording

The server's messages already reach the UI through `useAction` (code `NOT_FOUND`, `CONFLICT`, `INVALID_REQUEST`). Two contextual rewrites go in `web/src/lib/namespaces.ts`, with tests in `web/src/lib/namespaces.test.ts`:

- `inviteErrorText(code, message)` for the invite form: a `CONFLICT` whose message is "Member already exists" becomes "That account is already a member of this namespace." Anything else (a lost race "The record changed during the update; try again", 400 bad input, 404 not a member) shows the server message as is.
- `inviteActionErrorText(code, message)` for accept and decline: `NOT_FOUND` becomes "This invite has expired or is no longer valid." Other errors pass through.

The 409 for deleting or deactivating a personal namespace is already shown by `NamespaceSettings`; in addition, `NamespaceDetail` treats a namespace whose id equals its owner's id as personal and passes that to `NamespaceSettings`, which then shows "This is your personal namespace, so it can't be deactivated or deleted." instead of the buttons (the same treatment the default namespace gets).

## Inviting from a namespace

`AddMemberForm.tsx` becomes `web/src/pages/namespaces/InviteMemberForm.tsx` (`InviteMemberForm`), and `web/src/pages/NamespaceDetail.tsx` uses it without `onAdded`, since the member list does not change.

- Title "Invite a member", button "Invite member" (busy "Inviting…"), intro "Ask them for the account ID shown on their account page."
- Success: "Invite sent. They become a member once they accept it on their Namespaces page."
- Role hint: "Admins can invite and remove members. Only the owner can rename or delete the namespace."
- Labels "Account ID" and "Role" and the select id `add-member-role` stay, so selectors keep working.

## Accepting or declining as the invitee

New `web/src/pages/namespaces/PendingInvites.tsx` loads `listInvites` with `useLoad` and takes `onAccepted`.

- Each invite is an `ItemRow`: namespace name (falling back to the short id via `inviteNamespaceLabel` in `web/src/lib/namespaces.ts`), a role `Badge`, then muted "Invited by <short id> · Expires <date>". Actions: "Accept" and secondary "Decline", each with an `aria-label` such as "Accept invite to Team".
- Accept shows "You joined “Team” as Admin.", reloads the invites and calls `onAccepted`. Decline confirms with `window.confirm("Decline the invite to “Team”?")`, then shows "Invite declined." and reloads. A failure shows the rewritten error in an `Alert` and reloads so stale rows disappear.
- While loading, and with no invites and no notice, it renders nothing, so people without invites see the page unchanged. A load error shows the "Pending invites" section with the error and "Try again". After the last invite is handled the section stays to keep its notice.

`web/src/pages/Namespaces.tsx` renders `<PendingInvites onAccepted={reload} />` above "Your namespaces", and its intro says "…create your own and invite other zid accounts to them."

## Checks and shipping

In `web/`: `npm run typecheck`, `npm run lint`, `npm test`, `npm run build`. If a local `zid-server` can be run, I check invite, accept, decline, the empty state and the expired/declined error state through the dev server; otherwise I say so in the report. There is no `changelog.d`, so no changelog entry. Ship with `git_ship`, then send FEN28 the new labels and flows and report to COO11.

## Decisions

- The button becomes "Invite member", since "Add member" promises what the server no longer does; FEN28 is told.
- Pending invites live on the Namespaces page only; a nav badge is left for later.
- Owners can't list their namespace's outstanding invites (no server endpoint), so the success notice explains what happens next.
- Error rewrites match the server's code plus, for "Member already exists", its message; anything unrecognised falls back to the server's own message.
