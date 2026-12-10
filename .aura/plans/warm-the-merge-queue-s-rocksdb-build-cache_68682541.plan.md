---
name: Warm the merge queue's RocksDB build cache
overview: Finish the cold librocksdb-sys build once in the queue's own target directory, outside the queue's 10-minute silence watchdog, so later queue builds reuse it. No repo change.
created_at: 2026-12-10T07:21:01Z
author: d5bdfef03883b0d6625a973f6b4a066abb6863bc46248586ea6617dacc3da01b
machine: local
todos:
- id: warm
  content: Run the queue's build command in the background against its worktree and cargo-target, recording timestamps
  status: completed
- id: poll
  content: Poll the log until librocksdb-sys and the full build finish; record durations
  status: completed
- id: verify
  content: Re-run with -v and confirm librocksdb-sys is Fresh and the run is well under 10 minutes; git status stays clean
  status: completed
- id: report
  content: Report the cause, the fix, timings and the remaining risk to COO11
  status: completed
---

# Warm the merge queue's RocksDB build cache

Finish the cold librocksdb-sys build once in the queue's own target directory, outside the queue's 10-minute silence watchdog, so later queue builds reuse it. No repo change.

## Todos

- [x] Run the queue's build command in the background against its worktree and cargo-target, recording timestamps
- [x] Poll the log until librocksdb-sys and the full build finish; record durations
- [x] Re-run with -v and confirm librocksdb-sys is Fresh and the run is well under 10 minutes; git status stays clean
- [x] Report the cause, the fix, timings and the remaining risk to COO11

<!-- end of generated header: edit below -->

## What is causing the stall

The queue builds in `/home/n3o/.cache/aura/merge-queue/zauth-4628b8841600d974/worktree` and writes to the target directory `.../zauth-4628b8841600d974/cargo-target`. This target directory has persisted across runs since 21:54. q114's first attempt compiled the whole workspace for 18 minutes and was killed while librocksdb-sys was still compiling. Since then every attempt has had only librocksdb-sys left to build. Its build script compiles RocksDB's C++ through the `cc` crate and prints nothing until it finishes. When the queue kills a run, everything is lost: `cc` recompiles every object from scratch next time and the unit never gets a finished fingerprint.

The evidence is in the unit's output folder, `cargo-target/debug/build/librocksdb-sys/0c0682b59376a93b/out`. In the last 10-minute window (23:08 to 23:18) it got through 272 of about 343 RocksDB sources, using `CARGO_BUILD_JOBS=4` on a loaded machine (about 7 GB of RAM free, no swap). At that rate a cold build needs about 13 minutes plus the archive and link step. That is just over the watchdog, so the build can never finish inside the queue. The cloud runner never hit this because its cache was warm. No branch is at fault: q116's merge changes only `web/` and no Cargo files.

## The fix: finish the build once outside the queue

I will run the queue's exact build command in the queue's own worktree with the queue's own target directory. It runs in the background, where the 10-minute silence limit doesn't apply. Doing it there gives the same paths, the same features (`snappy` and `static`), an empty RUSTFLAGS and the same rustc 1.100.1. So the finished unit `0c0682b59376a93b` is exactly the one the queue looks up, and later queue builds treat it as Fresh. Merge commits only change workspace crates, so the cache stays valid until Cargo.lock changes the RocksDB version or features.

The command, run in the background with timestamps:

```sh
cd /home/n3o/.cache/aura/merge-queue/zauth-4628b8841600d974/worktree
git status --short            # must be empty before and after
date; CARGO_TARGET_DIR=/home/n3o/.cache/aura/merge-queue/zauth-4628b8841600d974/cargo-target \
  cargo build --workspace --all-targets > /tmp/zauth-queue-warm.log 2>&1; echo "exit $?"; date
```

- This only writes to the target directory. I will check `git status` before and after to confirm that no tracked file, branch or queue entry changes. The queue is held, so nothing else is using the target lock.
- I keep the default 4 jobs so the timing matches the queue's setup.
- I will poll the log until it exits, and record the total time and the time librocksdb-sys took to finish.

## Proving the queue will get past it

Once the warm build succeeds, I will run the same command again with `-v` in the same worktree and target. The check passes if librocksdb-sys shows as `Fresh`, nothing shows `Compiling librocksdb-sys`, and the run finishes in well under 10 minutes. I will also confirm that `0c0682b59376a93b` now has its build-script `output` file and that `deps/liblibrocksdb_sys-*.rlib` exists.

## Why there is no repo change

I looked at two repo-side options and rejected both:

- Linking the system RocksDB through `ROCKSDB_LIB_DIR` doesn't work cleanly. The system library is 11.1.1 but the crate expects 11.8.1, and the setting would live in a gitignored `.cargo/config.toml` that CI and the cloud runner don't have.
- Making RocksDB non-default is a product change to `zid-server` and `zid-storage`, and the tests rely on it.

So the fix is a one-time cache warm. The report to COO11 will flag the remaining risk: if this target directory is ever wiped, or the queue moves to a new local cache, a cold build stalls again. The lasting fixes are on the queue's side: a longer silence limit for the build step, or getting the cloud runner back.

## Decisions

- Warm the cache in the queue's own worktree and target directory rather than in my checkout, so the unit hashes match exactly. The command reads that worktree but never writes to it.
- Make no repo change and don't ship a branch.
