# What a bay's `target/` may hold

Build tooling only. The mechanism is `scripts/bays/cap_target.py` (the caps) and `scripts/bays/lib.sh`
(the pool's invariants); this note holds the measurements behind their numbers and the choices made.
GB is 10^9 bytes, GiB 2^30. Sizes are file lengths unless they say otherwise; `du` is never used, as
it counts blocks a clone shares twice.

## What the builds leave (MEASURED 2026-12-22, one bay, each step once)

| Folder | deps | sessions | binaries | all | from |
|---|---|---|---|---|---|
| `debug` | 4.96 | 6.40 | 0.66 | 12.1 GB | CI clippy, server check, dev binaries |
| `edit` | 3.97 | 5.81 | 0 | 9.8 GB | lib tests, tools tests |
| `perf` | 3.07 | 4.79 | 0.30 | 8.2 GB | binaries, lib tests |
| `release` | 4.06 | 0 | 0.24 | 4.4 GB | cloned from the main checkout |

- The everyday set, `debug` and `edit`, is 21.9 GB without a version bump. Everything together came to 34.5 GB, of which
  27.3 GB was the bay's own; the rest was still shared with the main checkout's clone.
- Of 30 days of queued builds, 93 % of the leases that built anything built into `debug`, 89 % into
  `edit`, 16 % into `perf` and 10 % into `release` (MEASURED, the queue log: 122 such leases).

## The bounds

| Bound | Value | Why |
|---|---|---|
| sessions | 12 GiB | the everyday set's 11.9 GiB accounted (11.4 GiB of file lengths), tools tests included |
| dependency artifacts | 10 GB | the everyday set's 9.1 GB |

Both evict `perf`, `release` and any other folder before `debug` and `edit`. The folder itself is never
deleted. A resting bay therefore holds at most about 24 GB: 12.9 + 10 + about 1 of binaries and build
output (DERIVED).

**Both hold one version of the crate.** A version bump gives the crate new session folders and leaves
the old ones, about 9.6 GB in the everyday set (DERIVED: its 12.2 GB of sessions less the vendored
crates' 2.6, MEASURED), charged to the 12 GiB. Over it the oldest go first, so the vendored crates' live sessions,
which are seldom rewritten, go before the dead ones. No folder name says which is dead: one crate has
many live ids, one per feature set and target. So nothing here evicts by version; #450 removes the cause.

## While a lane works: release-time trimming is enough

- Without a version bump, a working bay reaches 21.9 GB with the everyday builds and 30.1 GB with
  `perf` (DERIVED from the table). A bump while it works adds the dead sessions above and the crate's
  old artifacts, until release. `release` no longer builds here, which removes 4.4 GB of the old peak.
- Without a version bump, three working bays that all build `perf` reach 90 GB of lengths, 25 GB above
  three everyday sets (DERIVED). A replay of the 30-day log had two bays above the everyday set at once for 10.7
  hours, never three, and at most 20.7 GB above it for the pool, `release` builds included.
- Evicting the rarer folders before every everyday build would cost 44 cold builds in those 30 days,
  about 5 % of all build time, to halve the time spent above the set (DERIVED, the same replay).

So nothing trims a bay in use: one mechanism, at release. Revisit if the pool shows three `perf` bays at
once.

## A lease keeps `target/` when `Cargo.lock` moved

The lease used to delete the folder. Over 60 days 10 of 178 leases did (MEASURED). The first `edit` test
build then took a median 465 s against 194 s, and the first dev build 433 s against 154 s (MEASURED, 5 or
6 of each). Cargo does not need the deletion: a changed dependency gets a new hash, and the caps evict the
old one. A cold `edit` test build of the crate also no longer finishes inside this machine's memory limit
(MEASURED, `scripts/build_guard.py`, `LIMIT_MB`), so deleting a warm folder can leave a bay unable to run
its tests.

**A version bump still makes the crate's own build cold, in every checkout.** Cargo 1.98.0's
`compute_metadata` hashes the package id, version included, and rustc 1.98.0 derives the crate id that
names the session folder (`StableCrateId`) from it. So rustc opens a new, empty folder and leaves the old
one (READ, both sources; not tried here, as builds were paused). At least 22 of the
41 commits that touched `Cargo.lock` in 60 days changed only this crate's version (MEASURED), about one
every three days. The lease cannot fix that; #450 does, with a constant version in `Cargo.toml`.

## Why the bays do not share one build folder

Cargo 1.98.0 (READ, `fingerprint/mod.rs` and `compilation_files.rs`):

- A path package's id is hashed relative to the workspace root, so two bays give the same crate the same
  file names in a shared folder.
- `find_stale_file` calls a unit fresh when no source is newer than its dep-info file. It compares
  contents only under the unstable checksum option, which is off here.
- So after bay A builds, bay B with different but older files would be handed A's code as fresh
  (DERIVED). Cargo's lock on the folder would also make every build in one bay wait for the other's.
- rustc tracks its working directory, so each bay would also discard the other's session (READ,
  `options.rs`).

Bays with different sources would alternately overwrite each other's artifacts even when cargo did notice.

## Further levers, none taken

| Lever | Saves per bay | Cost |
|---|---|---|
| `perf` without sessions | 4.8 GB | every `perf` rebuild compiles the crate whole |
| vendored crates without sessions | 2.6 GB | slower edits to a vendored crate |
| captures built under `edit` | about 2.1 GB | see below |

**Captures under `edit`, on paper.** The dev binaries added 9.0 GB to `debug` (MEASURED: deps 3.94,
sessions 4.44, binaries 0.66). Most of that is the crate's own output, which would move rather than go.
What goes is the second copy of the third-party code, about 2.1 GB (DERIVED: 3.94 less at most 1.81 of
the crate's own). The binaries would lose the thin-local pass, and tests under `edit` already run about
20 % slower for it (`Cargo.toml`); its frame cost in a capture is not measured.

## Not checked

No build ran after the lease change: that a kept folder builds correctly across a moved `Cargo.lock` rests
on cargo's own rules above. The Rust output paths moved from `target/` to `tmp/` have not been compiled.
