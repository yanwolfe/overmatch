# The hosted server's worker policy and allocator: build report

Game server scheduling only: no world, contact or solve changes. Brief:
`.agents/scratch/server-host-build/prompt.md`; measurement: `sched-batch-measure-2026-12-01.md`.

## Built

- **SCHED_BATCH compute workers** (`src/net/server_host.rs`). On Linux, `task_pool_options` gives
  the compute pool an `on_thread_spawn` (verified in `bevy_app` 0.20.1 `task_pool_plugin.rs:55`;
  it runs on the new worker, before its executor loop, in `bevy_tasks` 0.20.1 `task_pool.rs:196-201`).
  The callback is `batch::enter`, through the existing `libc` dependency. Async compute, IO and the
  main thread are untouched. Off Linux nothing is set, behind a
  `cfg(target_os = "linux")` platform seam with its reason in the module doc. There is no setting,
  env var or flag.
- **jemalloc on the Linux server** (`src/bin/overmatch-server.rs`). A `#[global_allocator]`
  `tikv_jemallocator::Jemalloc` under `cfg(target_os = "linux")`, with what was measured and where.
  The client and every other binary are unchanged.
- **`Cargo.toml` / `Cargo.lock`**: `tikv-jemallocator = "0.5.4"` as a Linux target dependency. The
  lockfile gains one line (the edge from `overmatch`). `--locked` clippy passes.

## The OS refusal: a typed outcome and a warning, the server starts

The outcome is the enum `ComputePolicy` (`Batch`, `Refused { refused, workers, error }`, and
`NotLinux` off Linux), built by `batch::outcome` and rendered as the host line's `compute_policy`
field. A `Refused` also emits a `warn!` naming the errno, n/m and the cost, worded
`server: compute workers: SCHED_BATCH refused on n/m (...)`. It must not carry the host line's
`server: host ` marker, because `debris_lab.py`'s `provenance` takes exactly one such line;
`test_debris_lab.py` holds that case. The wait for every
worker's report is bounded by `REPORT_BOUND` (10 s, a `Resolution`); past it the server panics
naming the invariant, since a worker that never reports is a bug (a pool built before the floor, or
Bevy without `multi_threaded`). A missing task pool in `log_startup` is a bug too and panics; it no
longer logs `unknown`. All in `src/net/server_host.rs`.

Why not refuse to start: a refused call costs the measured 0.8 ms of tick, never correctness. The
likely refusers are hosts that filter the syscall (a sandbox or seccomp profile). On such a host a
refusal to start turns a performance lever into an outage, and the release smoke runs on GitHub
runners, so it would surface first in production. This is also the decision of the design's second
review: "a failed syscall named in the `server: host` line; never a lever".

Three more apps mount the same floor (`server_plugin_floor`): the bitprobe fixture and two
`cfg(test)` fixtures (`src/net/client/hosted_e2e.rs:163`, `src/net/he_stress.rs:242`). On Linux,
whichever builds the process's compute pool first gives its workers the policy too. None of them
calls `log_startup`, so nobody reads their outcomes. Their results are bits and assertions, which no
scheduling policy changes.

## Dependency, licence, deny

- `tikv-jemallocator` 0.5.4 and `tikv-jemalloc-sys` 0.5.4+5.3.0-patched, both MIT OR Apache-2.0
  (bundled jemalloc 5.3.0). This is TiKV's maintained fork of the original `jemallocator`.
- **Version: 0.5.4, not the current 0.7.0**, for the reason in the `Cargo.toml` comment: 0.7 would
  have downgraded `rdst`, which would have changed compiled physics code. 0.5.4 adds no new
  package. Its jemalloc release (5.3.0) is also the one measured (Ubuntu's 5.3.0-4).
- `cargo deny --locked check -W unmaintained`, run locally with cargo-deny 0.20.2 (CI's pin):
  **advisories ok, bans ok, licenses ok, sources ok**. Four warnings, all pre-existing and none
  about jemalloc: unmaintained `ttf-parser` and `chrono`, yanked `async-executor` and
  `clipboard-win`.

## Build paths

jemalloc-sys runs its shipped `configure` with `sh`, then `make`. The compiler comes from the `cc`
crate, `--disable-cxx` means no C++, and it is a static lib (`--enable-shared=no`). The new needs
are a C compiler and `make`; there is no autoconf and no new runtime library. Which builds compile
it and which binary links it: the `Cargo.toml` comment.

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
  lost chunks. Untimed. This ran before the review fix; off Linux the field now reads `not_linux`.
- Review fix round: fmt, CI clippy `--locked`, the same 19 tests, the server check: all ok.
  `scripts/perf/test_collapse.py`, whose fixture now carries `compute_policy=` and a refusal form
  (nested parentheses and a slash before the quota's `(a/b us)`): 46 ok, so the parser's regexes
  still read the line.
- Second fix round: fmt, CI clippy `--locked`, the `net::server_host` tests, the server check, and
  `test_debris_lab.py` with `test_collapse.py` (50 ok). The new debris-lab case goes red on the
  old `server: host SCHED_BATCH …` wording ("found 2").

## Not verified off Linux

- **The Linux arm has not compiled here.** This Mac has no Linux std, and jemalloc-sys and libudev
  need a Linux C toolchain. I type-checked and linted the `batch` module, `ComputePolicy`, the
  statement-level `cfg` on the warning and the `Arc` coercion in a scratch crate, against a stand-in with libc 0.2.189's linux-gnu declarations (`sched_setscheduler`,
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
