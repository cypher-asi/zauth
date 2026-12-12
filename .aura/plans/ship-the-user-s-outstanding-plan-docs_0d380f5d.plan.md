---
name: Ship the user's outstanding plan docs
overview: The user's checkout has only eleven new Aura plan documents outstanding (seven staged, four untracked); copy them byte for byte into a fresh branch in my worktree, run the gates, and send them through the merge queue.
created_at: 2026-12-12T16:57:08Z
author: ffefcf9d7e2b27ab1c555e0e959de504a635fbaf177701dbaa6228b70d610d81
machine: local
todos:
- id: branch
  content: Start a fresh branch with git_start_task
  status: completed
- id: copy
  content: Copy the 11 plan files from /home/n3o/code/zauth and verify with cmp
  status: completed
- id: gates
  content: Run cargo fmt check, clippy --locked and cargo test --workspace
  status: completed
- id: ship
  content: Commit and git_ship, then follow the merge queue until it lands
  status: in_progress
- id: report
  content: Report commits, exclusions and any fixes to COO11
  status: pending
---

# Ship the user's outstanding plan docs

The user's checkout has only eleven new Aura plan documents outstanding (seven staged, four untracked); copy them byte for byte into a fresh branch in my worktree, run the gates, and send them through the merge queue.

## Todos

- [x] Start a fresh branch with git_start_task
- [x] Copy the 11 plan files from /home/n3o/code/zauth and verify with cmp
- [x] Run cargo fmt check, clippy --locked and cargo test --workspace
- [~] Commit and git_ship, then follow the merge queue until it lands
- [ ] Report commits, exclusions and any fixes to COO11

<!-- end of generated header: edit below -->

## What is outstanding in the user's checkout

The user's checkout at `/home/n3o/code/zauth` is on main at `07a7dc66`, the same commit as `origin/main`. `git status --porcelain -uall` shows no modified, deleted or code changes at all. The only outstanding work is eleven new Markdown plan files under `.aura/plans/`, about 60 KB in total:

- Staged as new files (index matches the working tree): `fix-low-10-sign-up-completion-bound-to-client-an_7728d1e0.plan.md`, `fix-low-9-namespaces-and-low-13-identity-status_90439201.plan.md`, `low-18-integration-defaults_9c95d655.plan.md`, `pin-zauth-to-zid-main-fb62b6e_310982dd.plan.md`, `profile-fields-in-the-account-panel_213406c7.plan.md`, `profile-fields-name-avatar-bio-status_c9517692.plan.md` and `show-sign-in-method-verification-in-the-web-app_5f4fcf3c.plan.md`.
- Untracked: `low-9a-9d-and-low-13-already-merged-verify-and-h_46126ec9.plan.md`, `namespace-invite-flow-in-the-web-app_a8b369b7.plan.md`, `post-quantum-audit-of-elliptic-curve-use-in-zaut_b672806a.plan.md` and `update-stale-web-e2e-tests_09bd165f.plan.md`.

Other plan files in `.aura/plans/` are already committed on main, so committing these follows the repo's convention. A scan for keys, tokens and private-key blocks found nothing; the one hit is prose describing a sign-up secret, not a value.

## What is left out

Nothing outstanding is excluded. The only other files in the checkout are gitignored and stay out: `target/` and `web/dist/` (build output), `web/node_modules/` (dependencies), `web/src/wasm/` (generated WASM bindings), `data/` (local RocksDB data) and `.aura/uploads/` (chat uploads).

## How it ships

The user's checkout is only read: the files are copied from it with `cp`, and nothing there is staged, committed, reset or stashed. In my worktree I start a fresh branch with `git_start_task`, copy the eleven files to the same paths, and check with `cmp` that each copy matches the original byte for byte. All eleven are plan docs for one area, so one commit is enough: "Add outstanding Aura plan documents".

Although the change is docs only, I run the gates the assignment asks for, with default features so RocksDB is not built: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --workspace`. These files cannot break them; if a gate fails, it is a problem already on main, and I report it rather than change code that is not the user's. If the repo has a `changelog.d/` folder, I check whether it wants an entry for a docs-only change and add one named after the branch if so. Then `git_ship` sends the branch to the merge queue, and I follow it until it lands on main.
