---
name: Namespace invite flow in the web app
overview: 'Make the web app match the server''s invite-based namespace membership: owners and admins send invites instead of "adding" members, and invitees see, accept or decline their pending invites on the Namespaces page.'
created_at: 2026-12-10T06:17:33Z
author: 6074a8a6ad5bf1edfdadce39c0281632ca80458501844496045d0c9804f52cac
machine: local
todos:
- id: branch
  content: 'Start task branch in my own worktree (blocked: workspace is the user''s checkout; waiting on COO11 for a worktree)'
  status: pending
- id: api
  content: Add NamespaceInvite type and invite/list/accept/decline API calls with tests
  status: pending
- id: invite-form
  content: Rename AddMemberForm to InviteMemberForm with invite wording and update NamespaceDetail
  status: pending
- id: pending
  content: Add PendingInvites with accept/decline and show it on the Namespaces page
  status: pending
- id: verify
  content: Run typecheck, lint, unit tests, build and a manual flow check
  status: pending
- id: ship
  content: Tell FEN28 the new selectors, ship with git_ship and report to COO11
  status: pending
---

# Namespace invite flow in the web app

Make the web app match the server's invite-based namespace membership: owners and admins send invites instead of "adding" members, and invitees see, accept or decline their pending invites on the Namespaces page.

## Todos

- [ ] Start task branch in my own worktree (blocked: workspace is the user's checkout; waiting on COO11 for a worktree)
- [ ] Add NamespaceInvite type and invite/list/accept/decline API calls with tests
- [ ] Rename AddMemberForm to InviteMemberForm with invite wording and update NamespaceDetail
- [ ] Add PendingInvites with accept/decline and show it on the Namespaces page
- [ ] Run typecheck, lint, unit tests, build and a manual flow check
- [ ] Tell FEN28 the new selectors, ship with git_ship and report to COO11

<!-- end of generated header: edit below -->

## Why this is needed

The server (Low 9, merged as q109) turned `POST /v1/namespaces/:id/members` into an invite: it answers 202 with a pending invite, the same answer whether or not the account exists, and the invitee joins only after `POST /v1/namespaces/:id/invites/accept`. The web app still treats that call as a direct add. `web/src/api/namespaces.ts` types it as returning a `NamespaceMember`, and `web/src/pages/namespaces/AddMemberForm.tsx` says "Member added." when nobody was added. There is also no way for an invitee to see `GET /v1/namespace-invites` or to accept or decline. Invites expire after 7 days. An invite whose namespace was deactivated, or whose inviter lost the right to grant the role, answers 404 "Invite not found" on accept. Inviting someone who is already a member answers 409 "Member already exists".

The work stays inside `web/src` and uses existing components: `Section`, `ItemList`, `ItemRow`, `Button`, `Badge`, `Alert` and `AsyncView`, plus `useLoad` and `useAction`. `web/e2e` belongs to FEN28 and is not touched.

## Where the work happens

COO11 asked for my own worktree, not the user's checkout at `/home/n3o/code/zauth`. Before editing, I check `git rev-parse --show-toplevel` after `git_start_task`. If the workspace root turns out to be the user's checkout, I stop and post a blocker instead of changing its branch or files.

## API layer

- In `web/src/api/types.ts`, add `NamespaceInvite`, mirroring `InviteResponse`: `namespace_id`, optional `namespace_name` (only in the invitee's own list), `identity_id`, `role: NamespaceRole`, `invited_by`, `created_at`, `expires_at`.
- In `web/src/api/namespaces.ts`, replace `addMember` with `inviteMember`, which returns `NamespaceInvite`. Add `listInvites` (`GET /v1/namespace-invites`, unwrapping `invites`), `acceptInvite` (`POST …/invites/accept`, returns `NamespaceMember`) and `declineInvite` (`POST …/invites/decline`, 204 to null).
- Add `web/src/api/namespaces.test.ts`. It passes a `vi.fn()` as the `Authed` call and checks each new function's path, method and body, including URL encoding of the id.

## Inviting from a namespace

`AddMemberForm.tsx` is renamed to `web/src/pages/namespaces/InviteMemberForm.tsx` (component `InviteMemberForm`), and `web/src/pages/NamespaceDetail.tsx` is updated to match. The form's behaviour is unchanged apart from the call and the wording:

- The title is "Invite a member", the button is "Invite member" (busy: "Inviting…"), and the intro asks for the account ID shown on their account page.
- On success it shows "Invite sent. They become a member once they accept it on their Namespaces page." It no longer reloads the member list, since nothing changed there, so `onAdded` is dropped.
- The role hint becomes "Admins can invite and remove members. Only the owner can rename or delete the namespace."
- The labels "Account ID" and "Role" and the select id stay the same, so existing selectors still work.

## Accepting or declining as the invitee

A new `web/src/pages/namespaces/PendingInvites.tsx` loads `listInvites` with `useLoad` and takes an `onAccepted` callback.

- Each invite is an `ItemRow`: the namespace name (falling back to the short namespace id), a role `Badge`, then "Invited by" with the inviter's short id and "Expires" with the date, in muted text. The actions are an "Accept" button and a secondary "Decline" button. Each carries an `aria-label` naming the namespace, such as "Accept invite to Team", so screen readers can tell the rows apart.
- Accept runs through `useAction`. On success it shows "You joined “Team” as Admin.", reloads the invites and calls `onAccepted`. Decline asks `window.confirm("Decline the invite to “Team”?")`, matching how Leave and Remove confirm, then shows "Invite declined." and reloads. On any failure, such as an invite that expired or became void, the error appears in an `Alert` and the list reloads so stale rows disappear.
- States: while loading, and when there are no invites and no notice, it renders nothing, so people without invites see an unchanged page. A load error shows the section with the error and a "Try again" button (through `AsyncView`). The section stays visible after the last invite is handled, so its success notice is not lost.
- A small helper `inviteNamespaceLabel(invite)` in `web/src/lib/namespaces.ts` picks the name or the short id, with a case in `web/src/lib/namespaces.test.ts`.

`web/src/pages/Namespaces.tsx` renders `<PendingInvites onAccepted={reload} />` above "Your namespaces" in the wide column, so a newly joined namespace appears straight away. The intro says "…create your own and invite other zid accounts to them."

## Coordination with FEN28

FEN28's in-progress `web/e2e/namespaces.spec.ts` clicks a button named "Add member" and accepts invites through the API. When I ship, I'll send FEN28 the new strings: the "Invite member" button, the success text, and the per-row "Accept" and "Decline" buttons on `/account/namespaces`. That lets their spec follow, or switch to accepting in the UI. CI runs no e2e, so neither branch blocks the other in the queue.

## Checks

In `web/`, run `npm run typecheck`, `npm run lint`, `npm test` and `npm run build`. Then check the flow by hand with the dev server against a local `zid-server`: one account invites another, the invite shows up for the second account, and accept and decline both work. Also check the empty state (no invites, so no section) and the error state (accepting an invite already declined from another tab). There is no `changelog.d`, so there is no changelog entry. Ship with `git_ship`.

## Decisions

- The button label changes to "Invite member" rather than keeping "Add member", because the old label promises something the server no longer does. FEN28 is told about the selector change.
- Pending invites live on the Namespaces page only. A nav badge or an account-overview notice is left for later.
- Owners can't see their namespace's outstanding invites, because the server has no endpoint for that. The success notice explains what happens next instead.
