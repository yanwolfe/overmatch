# disk — what bounds the build caches on this machine

Each thing that makes files removes them when it ends; nothing is installed on the machine.

1. **Profiles** (`Cargo.toml` `[profile.*]`): line tables on our crate and no debug info on
   dependencies (measured 2026-07-11: debug info was ~90 % of a 169 GB footprint), and wherever
   debug info is on, a `split-debuginfo` that leaves no superseded objects behind.
2. **The release cap** (`scripts/bays/cap_target.py`, run by `scripts/bays/release`): when a bay is
   released, its `target/` and the main checkout's are capped: incremental sessions to a budget,
   compiler leftovers by age, dependency artifacts least recently read first.
3. **Lane scratch**: a bay's `tmp/`, deleted by the same release.
4. **Hosted runs**: `scripts/aws/harness.py` deletes its run folder once teardown proves clean.

## Files

- `warm-target.sh` — run from a fresh worktree's root (`scripts/serial-cargo` runs it on a
  worktree's first build): clones the main checkout's `target/` (APFS, seconds) and gives every
  tracked file outside `src/` that is identical to main's copy main's mtime, so cargo reuses every
  dependency main already compiled — including Bevy above the `vendor/` path crates, which a plain
  `cp -c -R` rebuilds because checkout stamps them newer than the clone. The crate itself
  rebuilds, so its binaries carry this worktree's path.
