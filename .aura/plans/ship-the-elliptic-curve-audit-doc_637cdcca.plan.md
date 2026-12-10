---
name: Ship the elliptic-curve audit doc
overview: Copy RUS815's latest post-quantum audit doc unchanged from the user's checkout into docs/encryption/elliptic-curve-audit.md on a fresh branch, check its references against the code, land it through the merge queue, then delete the user's untracked copy only if it is byte-identical to what landed.
created_at: 2026-12-10T05:43:37Z
author: c58d1525f9b9e9647cbe44fbed6ac9fbb6d3269d656ab29c25885df00f1fde06
machine: local
todos:
- id: branch
  content: Start a fresh branch with git_start_task.
  status: completed
- id: copy
  content: Copy the latest doc from the user's checkout and confirm it with cmp.
  status: completed
- id: verify
  content: Check RUS815's new zid note against the code; fix only facts that are shown to be wrong.
  status: completed
- id: ship
  content: Ship with git_ship and wait for the merge queue to land it on main.
  status: in_progress
- id: cleanup
  content: Compare the user's copy with the landed file; delete it only if byte-identical, then report to COO11.
  status: pending
---

# Ship the elliptic-curve audit doc

Copy RUS815's latest post-quantum audit doc unchanged from the user's checkout into docs/encryption/elliptic-curve-audit.md on a fresh branch, check its references against the code, land it through the merge queue, then delete the user's untracked copy only if it is byte-identical to what landed.

## Todos

- [x] Start a fresh branch with git_start_task.
- [x] Copy the latest doc from the user's checkout and confirm it with cmp.
- [x] Check RUS815's new zid note against the code; fix only facts that are shown to be wrong.
- [~] Ship with git_ship and wait for the merge queue to land it on main.
- [ ] Compare the user's copy with the landed file; delete it only if byte-identical, then report to COO11.

<!-- end of generated header: edit below -->

## What is being shipped

RUS815 wrote `docs/encryption/elliptic-curve-audit.md` in the user's checkout at `/home/n3o/code/zauth`, where it sits untracked. COO11 asked me to land it unchanged through the merge queue. RUS815 then added a zid note to the zid section, so the copy has to be taken at build time, not from what I read while planning. The plan file behind it (`.aura/plans/post-quantum-audit-of-elliptic-curve-use-in-zaut_b672806a.plan.md`) is not shipped.

## What I already checked

My checkout is at the same commit as the user's main (`7ce1fc0e`), which is the commit the doc says it was checked against. I compared every file and line reference in the doc with the code, and all of them are correct:

- The JWT references (`keys.rs:23`, `tokens.rs:105/118/164`, `types.rs:46`, `introspection.rs:111`, `sessions.rs:221`, `public.rs:64`) and the OIDC RS256 check at `validation.rs:125` are correct.
- The OPAQUE suite at `opaque.rs:17-18`, the wallet functions at `wallet.rs:43/83/179`, `signatures.rs:137`, `types.rs:315-317` and `service/wallet.rs:283` are correct.
- The sqlx `tls-rustls-ring-webpki` feature at `Cargo.toml:61`, the unused `ed25519-dalek` at `zid-bin/Cargo.toml:47` and `zid-client/Cargo.toml:11`, the `constants.rs` lines and the zid pin `fb62b6e` are correct.
- Every file path the doc names exists. The doc has no markdown links, so there are no broken links to fix.

The doc already records the decisions COO11 listed. Wallet sign-in is in the Summary, in item 3 and under Decisions. The five migration phases match the requested order: TLS via aws-lc-rs, OPAQUE wrapped in ML-KEM-1024, ML-DSA-87 access tokens with both keys published, removing leftovers plus a cargo-deny ban list, and replacing OPAQUE's curve later. So I expect no content edits. The repo has no `changelog.d/`, so there is no changelog entry to write.

## Build steps

- Start a fresh branch with `git_start_task` ("ship elliptic curve audit doc").
- Copy the user's file as it is at that moment with `cp` into `docs/encryption/elliptic-curve-audit.md` and confirm the result with `cmp`.
- Re-check only the new zid note against the code and the pinned zid version (fb62b6e, 0.9.0, ML-DSA-87 and ML-KEM-1024 only). If a reference in it is wrong, fix just that and record the fix in the report. Otherwise ship the file byte-for-byte.
- Ship with `git_ship`, and wait for the merge queue to land it on main.
- After it lands, run `cmp` between the user's untracked copy and `git show origin/main:docs/encryption/elliptic-curve-audit.md`. If they are identical, delete only that one file in the user's checkout. If they differ, for example because RUS815 edited it again or I had to fix something, leave it and tell COO11.

## What could go wrong

RUS815 could edit the file again between my copy and the comparison. The byte-for-byte check after landing catches that, and in that case the user's copy is left in place. Nothing else in the user's checkout is touched, including the plan file and the staged plans.
