---
name: 'Pin zid main 0.9.0 on PR #70 and land it'
overview: 'Move zauth''s zid pin on branch aura/upgrade-zauth-to-zid-0-8-0-95d73466 from 479cdf46 (0.8.0 head) to zid main 3a18b3b (0.9.0), bring the branch up to date with zauth main, and land PR #70 through the merge queue.'
created_at: 2026-12-09T20:11:07Z
author: 95d7346684298767283c593a299564002773183dc993151a507fe34a05a9b3b5
machine: local
todos:
- id: comment
  content: Update the zid pin comment in Cargo.toml to zid main 0.9.0
  status: completed
- id: fmt
  content: Rerun cargo fmt --check (clippy and 855 tests already pass on this tree)
  status: completed
- id: ship
  content: git_ship on aura/upgrade-zauth-to-zid-0-8-0-95d73466 noting the move to zid 0.9.0
  status: completed
- id: land
  content: Watch the merge queue; fix and reship on failure; report the merge commit
  status: in_progress
---

# Pin zid main 0.9.0 on PR #70 and land it

Move zauth's zid pin on branch aura/upgrade-zauth-to-zid-0-8-0-95d73466 from 479cdf46 (0.8.0 head) to zid main 3a18b3b (0.9.0), bring the branch up to date with zauth main, and land PR #70 through the merge queue.

## Todos

- [x] Update the zid pin comment in Cargo.toml to zid main 0.9.0
- [x] Rerun cargo fmt --check (clippy and 855 tests already pass on this tree)
- [x] git_ship on aura/upgrade-zauth-to-zid-0-8-0-95d73466 noting the move to zid 0.9.0
- [~] Watch the merge queue; fix and reship on failure; report the merge commit

<!-- end of generated header: edit below -->

## Where the branch stands

Before I noticed the session was in plan mode, my shell commands had already done most of the mechanical work. Origin/main (d9da4c6f, q105) is merged into the branch as 9204d016, with no conflicts. `Cargo.toml` now pins `rev = "3a18b3b479fef05e3e1a05ad4e1a600f544b7ada"`. `cargo update -p zid` changed only the zid entry in `Cargo.lock` (0.8.0 to 0.9.0); zid 0.9.0 adds no dependency changes, so every crate under zid stays at zid's own locked versions.

On that tree, `cargo fmt --all -- --check` is clean, `cargo clippy --locked --all-targets --all-features -D warnings` is clean (only the existing `egui_extras` unused-dependency note in `zid-bin`), and `cargo test --locked --all --all-features` passes: 855 passed, 0 failed, 6 ignored. That includes `zid-crypto`'s `zid_compat` tests, so the shards zauth wrote under zid 0.6.0 (38-byte encoding) still parse and combine under 0.9.0. zid 0.9.0 refuses only the 34-byte zid 0.4.0 shares, which zauth never wrote, and removes `MachineKeyCapabilities::SERVICE_ACCESS`, which zauth never used. So the bump needs no code change.

## What is left

- The comment above the pin in `Cargo.toml` still says "0.8.0, the hardening release, plus its later test and review commits". Change it to say the pin is zid main at 0.9.0: the 0.7.1 and 0.8.0 hardening plus the removal of zid 0.4.0 shares and `SERVICE_ACCESS`.
- Rerun `cargo fmt --all -- --check` after that comment edit; the code didn't change, so clippy and tests need no rerun.
- Ship with `git_ship` on the same branch, with a message that names the move to zid 0.9.0 (3a18b3b). The queue updates PR #70 and its description; the commit message carries the note about 0.9.0. If the PR description doesn't pick it up, say so in the report.
- If the queue fails, fix it on this branch and ship again until PR #70 merges, then report the merge commit.

## Compatibility impact

None beyond what was reported for 0.8.0. Key derivations and the encodings of signatures, keys and the 38-byte shards are unchanged, and the stored zid 0.6.0 vectors prove it. No Vercel environment variables change.
