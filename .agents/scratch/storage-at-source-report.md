# Storage at source: each thing that makes files removes them when it ends

Lane `lane/agent-a4bfbfa83899e2e9b`, bay-2, 2026-12-03. Developer tooling only, with no game code
changed. Every number is MEASURED on this Mac on 2026-12-03 unless it is labelled otherwise. Sizes
are file lengths, which are not physical space; only `df` measures physical space.

## 1. Hosted run folders (`scripts/aws/harness.py`)

`with_teardown` already runs teardown and its proof on every path (success, failure, signal). After
the proof it now does one of two things:

- **Proof clean**: `discard(state)` deletes the private key first, then the whole run folder. If a
  deletion fails, the run prints `delete <folder> by hand`.
- **Proof not clean**: the folder stays, and the run names it. Its key and ids reach whatever may be
  left. The operator deletes the folder once `teardown` proves clean, which needs no folder because
  it works by tag.

Contract: what outlives a run is `--out` (scrubbed `report.txt` and `results.json`, plus a build's
archives) and stdout. The run folder no longer holds a report.

- `run` gained `--out`. `run` and `drive` share one writer, `keep()`.
- The docstring's examples moved build archives from `target/…` to `tmp/…`.
- Tests: one new test covers five cases. A measured run, a failed run and a run refused before any
  key each delete the folder. An unproven teardown keeps it. A failing rmtree has already removed
  the key and names the folder.
- No hosted command was run.

## 2. Lane scratch

- `/tmp/` is in `.gitignore`. An ignored file is not dirt (`git status --porcelain`), so `tmp/` never
  blocks a release, just as `target/` never does.
- `BAYS_SCRATCH=tmp` lives in `lib.sh`.
- `lease` creates `tmp/` empty after its clean. `release` deletes it once the bay's cap succeeds.
- AGENTS.md now tells lanes where temporary files go. The rule is one sentence in the bay commit
  bullet: "Temporary files go in your bay's `tmp/` (git-ignored; the release deletes it), never in
  `target/`, `/tmp` or a session scratchpad." No other doc told lanes where temporary files go.

## 3. Build folders (`scripts/bays/cap_target.py`, formerly `prune_incremental.py`)

### Release against builds: what I verified

`release` held the pool lock and `scripts/build-lock`, which is the lock `scripts/serial-cargo`
queues on. Every queued compile was excluded while it ran. Release did **not** wait for a compile
outside the queue, while `serial-cargo` itself does (`pgrep -f '^[^ ]*rustc( |$)'`).

The safe moment is therefore different for the two checkouts:

- **A bay**: holding the build lock is enough, because a bay builds only through the queue.
- **The main checkout**: it also builds outside the queue (top-level sessions, the owner). It needs
  the build lock *and* no rustc running.
  - Release **skips** main while rustc runs and leaves it for the next release. It does not wait,
    because a lease waiting on the pool lock gives up after 120 s.
  - The probe is the queue's own regex, and a test pins that.

Release now caps both checkouts under one hold of the build lock, in one call:
`cap_target.py <bay> --main <main checkout>`.

- A failed bay cap exits 1 before main is touched. The bay stays leased and its `tmp/` is kept.
- A failed main cap is reported, and the bay is released all the same.

### The three steps per target/

1. **Incremental sessions**: unchanged. The prune keeps the newest finalized session per crate and
   hash, within `OVERMATCH_BAY_INCREMENTAL_GIB` (default 12 GiB, the operator's existing budget).
2. **Compiler leftovers**: deletes `*.rcgu.o` in `target/*/deps` (and `target/<triple>/*/deps`) older
   than `OBJECT_AGE_S` = 12 h.
   - The number is a Resolution: an object that old belongs to no compile in flight (a cold release
     build took 601 s, MEASURED 2026-10-24) and to no binary built today.
   - Cargo fingerprints none of these objects. Killed builds leave them behind even under
     `split-debuginfo = "off"`: bay-1 holds 41 in `edit/deps` (0.51 GB).
3. **Dependency artifacts**: `cargo sweep --maxsize`, from cargo-sweep 0.8.0, which must be on PATH
   (`cargo install cargo-sweep`). It only runs when over the cap.

### The cap: `DEPENDENCY_CAP_GB = 25`, an operator choice

The four profiles lanes build (dev, edit, perf and release) came to 15.7 GB of dependency artifacts
in bay-2. 25 GB keeps that set plus one more profile or feature variant warm. Beyond that, the least
recently read units go first.

**A hazard I found and designed out.** cargo-sweep counts every file under `target/` but evicts only
a profile's `deps/`, `build/` and `.fingerprint/` (MEASURED: the size it said it would remove equalled
that sum less the limit).

- Today bay-2's `target/` also holds 12.6 GB of incremental sessions and 19.5 GB of lane folders.
- With those counted, a plain 40 GB cap would have evicted 8.40 GiB of warm dependencies.
- So the limit passed to cargo-sweep is the cap plus what it cannot evict.
- A test with a fake cargo pins this: the limit equals the cap plus the unevictable bytes.

### Survey of what the cap would find today (read-only, file lengths)

| checkout | total | dependency artifacts | incremental | outside profile folders | objects > 12 h |
|---|---|---|---|---|---|
| main | 4.2 GB | 4.0 | 0.0 | 0.0 | 0 |
| bay-1 | 35.1 GB | 8.4 | 24.6 | 1.5 (`release-blow`) | 41, 0.51 GB |
| bay-2 | 49.0 GB | 15.7 | 12.6 | 19.5 (14 lane folders, `hz32-impulse` 4.2 the largest) | 0 |
| bay-3 | 22.5 GB | 10.1 | 11.8 | 0.0 | 0 |

- No checkout is over the dependency cap today. The cap bounds future variant growth: at most 25 GB
  per checkout.
- The 19.5 GB of lane folders in bay-2's `target/` is the largest single source. Nothing in this
  lane deletes it, because those are other lanes' files and some may be wanted. See "for the
  orchestrator" below.

### What one release frees

NOT MEASURED. Releasing a bay to measure it would have broken the brief's rule never to release live
bays. The release already prints `filesystem df delta <GiB>`, and that delta is `df -k` on the bay's
filesystem (`/System/Volumes/Data`) before and after the caps and the `tmp/` deletion.

To get the number at the next real release, read that line, or run
`df -k /System/Volumes/Data | awk 'NR==2 {print $4}'` before and after.

What to expect, DERIVED from the survey:

- bay-1: about 12 GB of incremental above its budget (the existing prune) plus 0.5 GB of objects.
  APFS clones shared with main may make the physical gain smaller.
- bay-2 and bay-3: little beyond their `tmp/`.

Free space at report time: 36.4 GB of 482.8 GB (92 %).

## 4. Compiler leftover objects: profiles

On macOS, Cargo defaults `split-debuginfo` to `unpacked` only for a profile that has debug info.

| profile | debug info | split-debuginfo | leaves objects |
|---|---|---|---|
| dev, edit (inherits dev), test | line tables | `off` (already set) | no |
| release, perf, bench | none | n/a | no |
| profiling | full, symbols kept | was the default `unpacked`, now **`packed`** | was yes, now no |

**Probe** (a scratch crate in this bay's `tmp/`, built through `scripts/serial-cargo`; it goes with
the release). It is a crate of profiling's shape
(thin LTO, one codegen unit, `debug = true`, `strip = false`), built twice with a source edit
between the builds.

| | objects kept in deps/ | dSYM | line tables reachable |
|---|---|---|---|
| unpacked | 20 per unit | none | only through the objects, via the debug map |
| packed | 0 | `probe.dSYM` beside the binary | yes, in the dSYM |
| off | 0 | none | no; dsymutil finds nothing to recover |

The symbol table survives in the binary in all three cases.

**Decision: `packed` for profiling.** Profiling's purpose is symbolicated stacks with inlined frames
and lines. `packed` keeps all of that in a dSYM and leaves no object; `off` would lose the lines.

**Linux.** `packed` on Linux means a `.dwp` file, which the hosted archive does not carry. So
`scripts/aws/build-remote.sh` sets `CARGO_PROFILE_PROFILING_SPLIT_DEBUGINFO=off` for its profiled
build, which keeps the debug info inside the binary as before.

**Check after the `Cargo.toml` change.** `scripts/serial-cargo check --features dev_ui,bitprobe`
rechecked these crates:

- `avian3d`, the vendored crate. The lease's recycle to main brought commit `9cb85b234`, which changed
  it.
- the lightyear crates above `avian3d`
- `overmatch`

A second check after a further `Cargo.toml` comment edit was a no-op (0.42 s), so the profile change
itself rebuilt nothing for dev.

## 5. One path: what was deleted

- `scripts/disk/com.overmatch.target-sweep.plist`: never installed, and its user is gone.
- `scripts/disk/sweep.sh` and `scripts/disk/test_sweep.py`: the release cap now covers both of
  sweep.sh's reapers (rcgu objects and incremental sessions), at a moment when no build runs. Nothing
  else called them.
- `scripts/disk/README.md` no longer has install notes. It now names the four bounds: profiles, the
  release cap, bay `tmp/`, and the harness. It keeps `warm-target.sh`.

No command to run by hand is kept. It would have no named user: a release is the moment, and
`cap_target.py <bay>` can be run under `scripts/build-lock` if one is ever needed.

## What changes in practice

- **Lanes** put temporary files in `<bay>/tmp/`, never in `target/<name>/`, `/tmp` or a session
  scratchpad. Hosted results go to `--out` (for example `tmp/hosted-price/build`).
- **The orchestrator** releases as before. The release now also caps main's `target/`. Read its df
  line. A "left for the next release" line just means a compile was running in main.
- **For the orchestrator, once**:
  - Decide on the existing lane folders in bay-2's `target/` (14 folders, 19.5 GB) and bay-1's
    `target/release-blow` (1.5 GB). The cap never removes them.
  - Update the `storage-doctrine` memory, which still describes the sweep.

## Unknowns

- How long dsymutil takes on each `--profile profiling` link of the full crate. `packed` adds it on
  every link. Not timed.
- Whether samply and Instruments find the dSYM when a profiled binary is copied elsewhere. The dSYM
  sits beside the binary in `target/profiling/`.
- `packed` was not tried on Linux. The remote build overrides it to `off`.
- **Race with main**: a bare cargo started in main after the rustc probe and before the cap finishes
  could lose a unit to cargo-sweep. The window is one cap's length, the build would rebuild that
  unit, and no build is lost.
- `warm-target.sh` clones main's `target/`, which holds only 4.2 GB. A bay warmed from it today
  starts nearly cold. That is not caused by this lane, but it is worth knowing.
- One compile ran outside the brief's gate. The first `check` started while `overmatch-server` and
  `overmatch` from bay-1's `target/debug` were running: my command printed the process check and
  compiled without stopping on it. It was 29 s of `check`. Every later compile was gated properly.
