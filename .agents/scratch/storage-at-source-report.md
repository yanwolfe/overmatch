# Storage at source: each thing that makes files removes them when it ends

Lane `lane/agent-a4bfbfa83899e2e9b`, bay-2, 2026-12-03. Developer tooling only, with no game code
changed. Every number is MEASURED on this Mac on 2026-12-03 unless it is labelled otherwise. Sizes
are file lengths, which are not physical space; only `df` measures physical space. The second
section records the review round's fixes and findings.

## 1. Hosted run folders (`scripts/aws/harness.py`)

`with_teardown` runs teardown and its proof on every path (success, failure, signal). Then:

- **Proof clean**: `discard(state)` deletes the private key first, then the run folder. If a
  deletion fails, the run prints `delete <folder> by hand`.
- **Proof not clean**: the folder stays, named. Its key and ids reach whatever may be left; the
  operator deletes it once `teardown` (by tag, reads no folder) proves clean.

**One contract for results.** Every command but `teardown` requires `--out` (`run` and `drive` now
too), made and proved writable before any aws call. What a caller keeps is written there, through
`scrub`: the report and its numbers, each journal (gzipped), a drive's tick rows and profile, a
build's archives. The run folder holds only what the run needs to reach its machines (key, known
hosts, user-data, a build's uploaded sources), the ids and the run's log.

- **Journals: kept under `--out`**, written as soon as they are read, so a run whose readings are
  refused (no observation, a client's missing records) still leaves the evidence; the run folder
  that held them before goes once teardown proves clean.
- **Samples: not written.** Their readings are in `results.json`, and a sampler that fails refuses
  with its own message.
- **Perf files:** only under `--out`, as before; their duplicate in the run folder is gone, and so
  are the `drive-N` folders.
- No hosted command was run.

## 2. Lane scratch

- `/tmp/` is in `.gitignore`; an ignored file is not dirt, so `tmp/` never blocks a release.
- `lease` creates `tmp/` empty; `release` deletes it once the bay's cap succeeds. Every refused
  release keeps it (tested after each of the four refusals).
- AGENTS.md says it once, in the bay commit bullet: "Temporary files go in your bay's `tmp/`
  (git-ignored; the release deletes it), never in `target/`, `/tmp` or a session scratchpad."

## 3. Build folders (`scripts/bays/cap_target.py`)

### Release against builds

Before this lane, `release` held the pool lock and the build lock (the lock `scripts/serial-cargo`
queues on) and did not wait for a compile outside the queue. Now:

- **The caps run before the pool lock**, under the build lock alone, so a lease of another bay
  never waits behind a compile the build lock is waiting out. A leased bay cannot be leased
  meanwhile: its record goes last, under the pool lock. A free bay leased meanwhile stops the
  release ("changed hands"), so a new lane's bay is never released from under it. Tested by
  holding the fixture build lock (group 9 of `test_bays.sh`). The df line now gives the caps'
  seconds.
- **The bay** is safe under the build lock alone: it builds only through the queue.
- **Main** also builds outside the queue. It is capped only when `pgrep` exits 1 (no rustc); a
  compile, any other exit, or a signal leaves it for the next release, never waited for. A failed
  main cap is reported and the bay is released all the same.
- **What the probe misses, DERIVED**: a compile started after it while the cap runs, and processes
  with another name (`clippy-driver`, `rustdoc`, a build script). Worst outcome: that invocation
  loses a unit it was about to read and fails; a rerun rebuilds the unit and is clean.
- **A running game** started from a capped `target/` runs on: its open binary stays, and
  cargo-sweep leaves the binary cargo places beside `deps/` (MEASURED on a fixture). Past the cap it
  can lose a packed binary's dSYM in `deps/` (the link beside the binary then dangles), which a
  profiler attached later reads for lines.

### The three steps

1. **Incremental sessions**: the existing prune, within `OVERMATCH_BAY_INCREMENTAL_GIB` (12 GiB).
   No link is followed: one named `incremental` is refused; any other is passed over.
2. **Compiler leftovers**: `*.rcgu.o` in a `deps/` folder older than `OBJECT_AGE_S` = 1 h. Its one
   job (Resolution): the one compile the locks and the probe cannot exclude, started in main after
   the probe, keeps its objects from codegen to link, under a cold release build's 601 s (MEASURED
   2026-10-24). No profile keeps objects for a debug map any more. Killed builds leave them: bay-1
   holds 41 in `edit/deps` (0.51 GB).
3. **Dependency artifacts**: `cargo sweep --maxsize`, cargo-sweep 0.8.0 (`cargo install
   cargo-sweep`, named in the error when it is missing). It runs only over the cap.

**Target triples, one stance**: supported. `scripts/package-macos.sh` and `scripts/build-linux.sh`
build `--target` locally. `prune` and `reap_objects` find target/<profile> and
target/<triple>/<profile>; the sweep's accounting finds each profile where cargo-sweep does.

### The cap: `DEPENDENCY_CAP_GB = 25`, an operator choice

The four profiles lanes build came to 15.7 GB of dependency artifacts in bay-2. 25 GB keeps that set
plus one more profile or feature variant warm.

**What cargo-sweep evicts, and in what order** (MEASURED, dry runs on fixture `target/` folders
built from the probe's real profile folders):

- **Where**: every folder under `target/` holding a `.fingerprint/`, at any depth: a top-level
  profile, `aarch64-apple-darwin/release`, `old-lane/release`, `deep/old-lane/release`. Within one,
  only the units' `deps/` files, fingerprints and build output; the binary beside `deps/` and its
  `.dSYM` link stay.
- **What it counts**: every file under `target/`. So the limit passed is the cap plus what it cannot
  evict (a plain cap would have evicted 8.40 GiB of bay-2's warm dependencies to pay for lane
  folders and incremental sessions). A test with a fake cargo pins the limit, nested and triple
  profiles included.
- **Order**: the unit whose **newest** fingerprint access time is oldest goes first: with one unit's
  files read in 2000 and the other's an hour ago, the 2000 one went, both ways round; a unit with one
  file read a minute ago and the rest in 2000 outlived a unit read a day ago.
- **Does a read move access time here?** Only when the access time is at or before the
  modification time: a plain read moved an access time set to 2000; with the modification time
  two days back, an access time 25 h or 1 h old did not move. A warm `check` moved none of 5148
  fingerprint files in `target/debug`. So without help, the order was "first read after each unit's
  last build": the stable dependencies, built once and read by every lane, would have gone first.
- **The fix**: each cap ends by arming every fingerprint file (access time one second before its
  modification time, which cargo reads and which stays). After arming, a warm `check` moved 1272
  files in 663 of 1315 units. At the next cap, units no build has read since go first, oldest built
  first, then the rest, least recently read first. The recency is one release deep.

**Not run**: no real over-cap sweep ran through `cap_target.py`. The sweep step ran against a fake
cargo in the tests; cargo-sweep itself ran only as dry runs (`--dry-run`) on fixtures and on bay-2.

### Survey (read-only, file lengths, 2026-12-03 afternoon)

| checkout | total | dependency artifacts | of them in nested profiles | objects > 1 h |
|---|---|---|---|---|
| main | 4.2 GB | 4.0 | 0 | 0 |
| bay-1 | 33.1 GB | 8.4 | 0 | 41, 0.51 GB |
| bay-2 | 52.6 GB | 15.7 | 0 | 0 |
| bay-3 | 22.5 GB | 10.1 | 0 | 0 |

No checkout is over the dependency cap, so the first release after landing sweeps nothing and arms
every checkout it caps. bay-2's `target/` also holds 19.5 GB of lane folders with no profile in
them (14 folders, `hz32-impulse` 4.2 GB the largest); cargo-sweep cannot evict them.

### What one release frees

NOT MEASURED: measuring it needed a release of a live bay, which the brief forbade. The release
prints `caps <s> s; filesystem df delta <GiB>`, `df -k` on `/System/Volumes/Data` before the caps
and after the `tmp/` deletion. DERIVED expectation: bay-1 about 12 GB of incremental above its
budget plus 0.5 GB of objects (less physically where APFS clones share blocks with main); bay-2 and
bay-3 little beyond their `tmp/`. Free at report time: 36.4 GB of 482.8 GB.

## 4. Compiler leftover objects: profiles

On macOS, Cargo defaults `split-debuginfo` to `unpacked` only for a profile with debug info.

| profile | debug info | split-debuginfo | leaves objects |
|---|---|---|---|
| dev, edit, test | line tables | `off` (already set) | no |
| release, perf, bench | none | n/a | no |
| profiling | full, symbols kept | was the default `unpacked`, now **`packed`** | was yes, now no |

**Probe**: a crate of profiling's shape (thin LTO, one codegen unit, `debug = true`,
`strip = false`) in this bay's `tmp/`, built through `scripts/serial-cargo` twice with a source edit
between.

| | objects kept in deps/ | dSYM | line tables reachable |
|---|---|---|---|
| unpacked | 20 per unit, the same names after the rebuild | none | only through the objects |
| packed | 0 | in `deps/`, linked beside the binary | yes, in the dSYM |
| off | 0 | none | no; dsymutil finds nothing |

Objects were counted, not weighed: "no superseded objects" was never measured in bytes, and the
probe's rebuild kept the same object names, so it shows no superseded set for this profile shape.
The symbol table survives in the binary in all three.

**Decision: `packed` for profiling**: profilers get inlined frames and lines from the dSYM and no
object is left; `off` would lose the lines. **Linux**: `packed` would move the line tables to a
`.dwp` the hosted archive does not carry (DERIVED from rustc's documentation; never built), so
`scripts/aws/build-remote.sh` sets `off` for its profiled build.

**The P2 the review found**, observed: after the probe's packed build, `target/probe/` held
`probe.dSYM -> deps/probe-66636e65cbc2592e.dSYM`, a link, and the prune refused any link at
`target/<profile>/<name>`, so every release of a bay that once built `--profile profiling` would
have exited 1 and stayed leased. Fixed (item 3, step 1) with a fixture test.

**Check after the `Cargo.toml` change**: `check --features dev_ui,bitprobe` rechecked `avian3d` (the
lease's recycle to main brought commit `9cb85b234`, which changed it), the lightyear crates above it,
and `overmatch`; a second check after a comment edit was a no-op (0.42 s).

## 5. One path: what was deleted

- `scripts/disk/com.overmatch.target-sweep.plist`, never installed.
- `scripts/disk/sweep.sh` and `scripts/disk/test_sweep.py`: the release cap covers both reapers.
- `scripts/disk/README.md`: no install notes; it points at each bound's owner and names
  cargo-sweep, the one tool the machine needs installed.
- No by-hand command is kept: it would have no named user.

## What changes in practice

- **Lanes** put temporary files in `<bay>/tmp/`, never in `target/<name>/`, `/tmp` or a session
  scratchpad; every hosted command writes its results to `--out` (for example
  `tmp/hosted-price/build`).
- **The orchestrator** releases as before; a lease no longer waits behind a release's caps. Read
  the release's `caps … s; filesystem df delta` line; "left for the next release" means main had
  a compile running or `pgrep` could not say.
- **Once**: decide on the lane folders in bay-2's `target/` (19.5 GB) and bay-1's
  `target/release-blow` (1.5 GB), which no cap removes; update the `storage-doctrine` memory, which
  still describes the sweep.

## Unknowns

- How long dsymutil adds to each `--profile profiling` link of the full crate.
- Whether samply and Instruments find the dSYM through the link when a binary is copied elsewhere.
- How deep cargo-sweep's profile search goes past depth 3, and whether it skips hidden folders.
  `profiles` searches every depth: a profile cargo-sweep missed but `profiles` counted would lower
  the limit and cost warm units. No checkout has a nested profile today.
- The one-release recency of arming: a unit read two releases ago and not since sorts with the
  never-read ones, by build time.
- One compile ran outside the brief's gate: the first `check` started while `overmatch-server` and
  `overmatch` from bay-1 were running (29 s); every later compile was gated.
