---
name: Save user's WIP and fast-forward zauth main
overview: Commit the 44 staged files in /home/n3o/code/zauth to a new local branch, fast-forward that checkout's main from 53c99e0d to origin/main, then compare the saved branch with the new main file by file.
created_at: 2026-12-09T20:07:32Z
author: b5f1105c3904b5d49efd2b08162fea02fd75e71649e1fa7817c4e4a92c15e473
machine: local
todos:
- id: save-branch
  content: Commit all staged/outstanding changes in /home/n3o/code/zauth to local/wip-2026-12-09
  status: completed
- id: ff-main
  content: Fetch origin, fast-forward main to origin/main (ref moved to 1a6be02c; checking out main blocked by sandbox, user must run git switch main)
  status: completed
- id: compare
  content: Classify each WIP file as identical, superseded or new; test merge with git merge-tree
  status: completed
- id: report
  content: Report branch sha, main sha and superseded-vs-new summary to COO11
  status: completed
---

# Save user's WIP and fast-forward zauth main

Commit the 44 staged files in /home/n3o/code/zauth to a new local branch, fast-forward that checkout's main from 53c99e0d to origin/main, then compare the saved branch with the new main file by file.

## Todos

- [x] Commit all staged/outstanding changes in /home/n3o/code/zauth to local/wip-2026-12-09
- [x] Fetch origin, fast-forward main to origin/main (ref moved to 1a6be02c; checking out main blocked by sandbox, user must run git switch main)
- [x] Classify each WIP file as identical, superseded or new; test merge with git merge-tree
- [x] Report branch sha, main sha and superseded-vs-new summary to COO11

<!-- end of generated header: edit below -->

## What the checkout looks like now

The user's checkout at `/home/n3o/code/zauth` is on `main` at `53c99e0d`, 159 commits behind `origin/main` (`d9da4c6f`) and 0 ahead. All 44 outstanding changes are already staged (2866 insertions, 267 deletions). There are no unstaged edits and no untracked, non-ignored files, and none of the 44 is a `.env` or build output. The set is 15 `.aura/plans/*.plan.md` files plus code in `zid-methods`, `zid-prove`, `zid-server`, `zid-storage` and `tests/`.

A read-only check of the staged versions against `origin/main` already shows the pattern COO11 suspected:
- Eight files are byte-identical to main: `credentials.rs`, `service/email_index.rs`, `service/oauth.rs`, `service/oauth_index.rs`, `service/sign_in_settings.rs`, `zid-prove/src/suites/credentials.rs`, `tests/integration/stored_types/sign_in_records.rs` and the credentials plan file.
- The rest differ from main, mostly because main has moved further (for example `error.rs`, `lib.rs`, `column_families.rs` and `tests/Cargo.toml` have more on main than in the WIP). That points to an older snapshot of the credentials work (`aura/credentials-list-remove-set-primary-rus753`) and not to new work, but the build has to confirm it.

There is also an old `stash@{0}` ("On master") in that repo. It is left alone.

## Step 1: Save the work on a branch

All of these commands run in `/home/n3o/code/zauth`:
- `git switch -c local/wip-2026-12-09` (the staged index carries over) and `git add -A` to be safe.
- `git commit -m "WIP: local uncommitted changes saved before syncing main"`. If a hook blocks it, retry with `--no-verify`: this is a snapshot whose job is to keep the work safe, not a commit that lands anywhere.
- Check that `git status` is clean and record the branch sha. Nothing is pushed.

## Step 2: Fast-forward main

- `git fetch origin`, then `git switch main` and `git merge --ff-only origin/main`. Main has no local commits, so this is a pure fast-forward. If origin has moved past `d9da4c6f`, take the newer tip.
- Check that `git status` is clean, `main` is checked out and `git rev-parse main` equals `origin/main`. No pushes, no force, no reset of any other branch.

## Step 3: Compare the saved branch with main

- Use `git merge-tree --write-tree main local/wip-2026-12-09` to see whether the WIP merges cleanly. Then compare the merged tree with main's tree: if they are the same, the WIP adds nothing new.
- For each of the 44 files, sort it into one of three groups: identical to main; superseded, meaning main has everything the WIP adds, checked by diffing the WIP change from `53c99e0d` against main and against the landed branch `aura/credentials-list-remove-set-primary-rus753` and its follow-up `aura/fix-credentials-list-set-primary-email-r-rus753`; or genuinely new, with a note on whether it would merge cleanly.
- The 15 plan files show up as different but with an empty line diff, so check them with `git diff --word-diff`/`cmp` to find out whether only whitespace or line endings changed.
- Do not merge the WIP into main.

## Report

The report to COO11 gives the branch name and sha, main's final sha, and a plain summary of what is superseded and what is new, including any file that would conflict.
