---
name: Pin zauth to zid main fb62b6e
overview: zid main moved one commit past 3a18b3b (fb62b6e, tests and CI only, still 0.9.0); repin zauth to it, keep the Cargo.lock holds, and run the full checks.
created_at: 2026-12-09T22:17:11Z
author: 8d8d90422a0552a408e5f8f993f7bdff0ad537d7a44bf3777d6c0ae1c82d6856
model: claude/claude-opus-5-5
machine: aura-rus802-8d8d
todos:
- id: pin
  content: Repin zid rev to fb62b6e in Cargo.toml and Cargo.lock, keeping dependency holds
  status: pending
- id: checks
  content: Run fmt, clippy, tests, and cargo fetch --locked with an empty git cache
  status: pending
- id: ship
  content: Ship through the merge queue and report
  status: pending
---

# Pin zauth to zid main fb62b6e

zid main moved one commit past 3a18b3b (fb62b6e, tests and CI only, still 0.9.0); repin zauth to it, keep the Cargo.lock holds, and run the full checks.

## Todos

- [ ] Repin zid rev to fb62b6e in Cargo.toml and Cargo.lock, keeping dependency holds
- [ ] Run fmt, clippy, tests, and cargo fetch --locked with an empty git cache
- [ ] Ship through the merge queue and report

<!-- end of generated header: edit below -->

## What changed in zid
GitHub `main` has one commit after 3a18b3b: fb62b6e "Fix the two Miri checks that 0.9.0 broke". It touches only `.github/workflows/assurance.yml`, `CHANGELOG.md` and a unit test in `src/keys/neural.rs`. The version stays 0.9.0, MSRV stays 1.88, zid's `Cargo.toml` and `Cargo.lock` are unchanged, and there are no API or format changes.

## Change in zauth
- Update the `rev` in the workspace `Cargo.toml` and the zid source line in `Cargo.lock` to fb62b6e, with `cargo update -p zid --precise` style resolution that keeps the aes, ctutils and block-buffer holds.
- No source changes are expected. The compatibility test needs no extension because no format changed.

## Checks
Run fmt, clippy with warnings denied, the full test suite, and `cargo fetch --locked` with an empty `CARGO_HOME` git cache, then ship through the merge queue.
