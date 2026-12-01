# The hosted server's worker policy and allocator: build report

Game server scheduling only: no world, contact or solve changes. Brief:
`.agents/scratch/server-host-build/prompt.md`; measurement: `sched-batch-measure-2026-12-01.md`.

## Built

- **SCHED_BATCH compute workers** (`src/net/server_host.rs`). On Linux, `task_pool_options` gives
  the compute pool an `on_thread_spawn` (verified in `bevy_app` 0.20.1 `task_pool_plugin.rs:55`;
  it runs on the new worker, before its executor loop, in `bevy_tasks` 0.20.1 `task_pool.rs:196-201`).
  The callback, `batch::enter`, calls `libc::sched_setscheduler(0, SCHED_BATCH, {0})` on the calling
  thread. `libc` is already a direct dependency, and the `unsafe` is one block with a SAFETY comment.
  Async compute, IO and the main thread are untouched. Off Linux nothing is set, behind a
  `cfg(target_os = "linux")` platform seam with its reason in the module doc. There is no setting,
  env var or flag.
- **jemalloc on the Linux server** (`src/bin/overmatch-server.rs`). A `#[global_allocator]`
  `tikv_jemallocator::Jemalloc` under `cfg(target_os = "linux")`, with what was measured and where.
  The client and every other binary are unchanged.
- **`Cargo.toml` / `Cargo.lock`**: `tikv-jemallocator = "0.5.4"` as a Linux target dependency. The
  lockfile gains one line (the edge from `overmatch`). `--locked` clippy passes.

## The OS refusal: named in the host line, the server starts

Each worker's outcome is a `std::io::Error` read from errno right after the call (the OS's typed
error). The worker pushes it to a static list with a `Condvar`. `log_startup` waits for one outcome
per compute worker, then prints `compute_policy=batch`, or `refused on n/m (<error>)` with the
first error. Off Linux it prints `compute_policy=default`. The wait relies on one invariant, named
beside it: the server's one App mounts `host_task_pools` before any pool exists, so every compute
worker runs the callback.

Why not refuse to start: a refused call costs the measured 0.8 ms of tick, never correctness. The
likely refusers are hosts that filter the syscall (a sandbox or seccomp profile). On such a host a
refusal to start turns a performance lever into an outage, and the release smoke runs on GitHub
runners, so it would surface first in production. This is also the decision of the design's second
review: "a failed syscall named in the `server: host` line; never a lever".

The bitprobe fixture mounts the same floor (`server_plugin_floor`), so on Linux its compute workers
take the policy too. It prints no host line, so nobody reads its outcomes there. Its results are
bits, which no scheduling policy changes.

## Dependency, licence, deny

- `tikv-jemallocator` 0.5.4 and `tikv-jemalloc-sys` 0.5.4+5.3.0-patched, both MIT OR Apache-2.0
  (bundled jemalloc 5.3.0). This is TiKV's maintained fork of the original `jemallocator`.
- **Version: 0.5.4, not the current 0.7.0.** `rdst` 0.20.14 (avian3d → `obvhs` → `rdst`, in the
  physics engine) names `tikv-jemallocator` 0.5.4 behind its own `cfg(tuning)`. That entry is in
  the lockfile but never built. A graph holds one `links = "jemalloc"`, so adding 0.7 made cargo
  downgrade rdst to 0.20.11, which would have changed compiled sim code. I reverted that and took
  0.5.4, which adds no new package. Its jemalloc release (5.3.0) is also the one measured (Ubuntu's
  5.3.0-4).
- `cargo deny --locked check -W unmaintained`, run locally with cargo-deny 0.20.2 (CI's pin):
  **advisories ok, bans ok, licenses ok, sources ok**. Four warnings, all pre-existing and none
  about jemalloc: unmaintained `ttf-parser` and `chrono`, yanked `async-executor` and
  `clipboard-win`.

## Build paths

jemalloc-sys runs its shipped `configure` with `sh`, then `make`. The compiler comes from the `cc`
crate, `--disable-cxx` means no C++, and it is a static lib (`--enable-shared=no`). The new needs
are a C compiler and `make`; there is no autoconf and no new runtime library. Every Linux build of
the package compiles it, because dependencies belong to the package, not to one binary. Only the
server binary names it, so only the server links it.

| path | builds | has C + make |
|---|---|---|
| release `build-server` (`.github/actions/build-server`, also `edgegap-version.yml`) | native x86_64-linux-gnu on `ubuntu-latest` | yes: GitHub's Ubuntu images ship gcc and make (not run here) |
| hosted harness builder (`scripts/aws/build-remote.sh`, release and profiled) | native on the builder machine | yes: installs `build-essential` |
| server image (`.github/actions/server-image/Dockerfile`) | compiles nothing | static link; its `ldd` gate is unchanged |
| `scripts/build-linux.sh` | Docker `rust:latest`, linux/amd64 | yes: buildpack-deps base |
| CI clippy/tests, bitprobe, mutants, field-casts, release `build-client` Linux legs | Ubuntu runners | yes; each cold cache now also builds jemalloc's C |

None of these cross-compiles: no musl, zig or cross target. Windows and macOS builds do not see the
dependency.

## Tests

One test, `only_the_compute_workers_ask_for_batch_on_linux`, checks that the pool plan puts the
callback on compute only, and only on Linux. A mutant that drops the policy from compute or adds it
to async compute or IO fails it on CI's Linux test lane. Nothing asserts that the OS honoured the
policy, or the allocator's effect: that is the host measurement's job.

## Proof (this machine, macOS arm64)

- `cargo fmt --all --check`: ok.
- CI clippy (`--locked --workspace --all-targets --features dev_ui,bitprobe -D warnings`): ok.
- `net::server_host` and its reader `net::server_stats`: 19 passed.
- `check --no-default-features --bin overmatch-server`: ok.
- Dev build of `overmatch` and `overmatch-server`: ok.
- `drive_price.py local` on house-and-hall with `OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden
  OVERMATCH_MUTE=1`: **VALID**. The host line read `compute_policy=default`, and both constructions
  lost chunks. Untimed.

## Not verified off Linux

- **The Linux arm has not compiled here.** This Mac has no Linux std, and jemalloc-sys and libudev
  need a Linux C toolchain. I type-checked and linted the `batch` module and the `Arc` coercion in a
  scratch crate, against a stand-in with libc 0.2.189's linux-gnu declarations (`sched_setscheduler`,
  `sched_param`, `SCHED_BATCH`, all read from source), under clippy `-D warnings` with the
  workspace's lints. CI's Ubuntu clippy and tests are the first real compile of that arm and of
  jemalloc's C build.
- **Whether the hosted container permits the call** unprivileged. The kernel allows SCHED_BATCH at
  an unchanged nice value, but Edgegap's syscall filter is unknown. The measurement ran `chrt` as
  root. The host line will say which.
- **Whether the linked allocator reproduces the preloaded gain.** The measurement preloaded Ubuntu's
  jemalloc under every `malloc`, C included. The crate builds jemalloc with `_rjem_`-prefixed
  symbols, so it serves Rust's allocations only, with its own configure options. The repeat host
  measurement settles this, along with the two levers combined, which was never run.

## Lens backlog

No row of `.agents/lenses/backlog.md` names a file this lane edits. Nothing to close.
