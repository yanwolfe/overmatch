# Simulation clock lane

Overmatch is a multiplayer tank video game. Its damage-model references here describe game state,
crew stations and HP pools only. Base: `main` at `768b4c7e`; lane: `lane/codex-sim-step`.

## Final scope

`sim_tick::SIM_STEP` owns the fixed interval and solver count. DERIVED from the previous fixed
clock and Avian default: 64 Hz, six subdivisions. The shared physics seam installs both and
refuses a changed `Time<Fixed>` before simulation. Lightyear and duration readers use the owner.
Whole-second code durations use `sim_tick::seconds`; other durations use `ticks(Duration)`.

The drivetrain preserves main's whole-tick certificate, free bound, coupling budgets,
interval-start `Speed.value`, free impulse and drag law. Both arithmetic `step` and subdivided
`substep_tick` are main's implementations, including the rounded `h` expression. All drivetrain
witness bodies and gate fixtures are main's, allowing owner reads and duration spellings only.
Wake trials retain physics-relative speed; subdivision sweeps retain main's independent lists.
No solver-count or physics-speed admission guard remains. A solver-interval certificate and drag
repair belong to the separate drivetrain lane, recorded in backlog rows `sim-step-10,15–18`.

Harness scripts author durations in seconds. `fire_interval` explicitly selects `EveryTick`,
`Every(seconds)` or `Off`; the sole default is `Every(4.0)`. Tracked producers use this grammar.
Omitted Ram throttle drives through the session. Its witness exercises the omitted case after
the lead; the EveryTick witness expects repeated nonzero readiness cadence independently of
the parsed interval. The horizon fixture states its boundary in ticks. Burst parsing reads the
owner directly; respawn fixtures use `RespawnWait::new` and the ceiling law is tested only by
`sim_tick`. The field-link example is MEASURED about 0.52 s, from the ~33 ticks at 64 Hz in
`6a9b80ee`, without implying a more precise measurement.

Python capture readers share timing validation and duration-window ceiling. Missing metadata
and invalid fixed intervals name the input path. The CLI duration parser uses the same positive
number check. Decision on B5: retain the import bootstraps; these eight programs are directly
invoked entry points, including by tests and tracked shell scripts. Removing those lines would
require changing the command contract or adding packaging/launcher machinery. No shared entry
currently removes them. The repeated flight distance has one derived fixture owner; stale
clock labels in edited view, force and headless comments are removed.

Authored parsing now uses f64 instead of f32 before nanosecond ceiling quantization. This can
move boundary values independently of the clock; it is explicitly deferred in `sim-step-19`,
not claimed to preserve every authored input's tick count. Counter identities, protocol slots,
statistical sample floors and per-tick work budgets remain counts. Existing alternate-step
findings remain in `sim-step-01–14`; they are prior observations, not new alternate-step results.
Their logs remain `/tmp/sim-step-50-*.log` and `/tmp/sim-step-nonshipping.log`; the temporary
50 Hz/seven-substep owner is absent. Main's retained tick-128 fuel transition is `sim-step-20`.

## Duration decisions at 64 Hz

DERIVED tick counts below use the owner's ceiling. Only capture/fixture choices move; these are
not new drivetrain laws or physical targets. Grouped rows identify sites sharing one decision.
Unchanged unit restatements are omitted.

| Capture or fixture | Seconds before → after | Ticks before → after |
|---|---|---|
| Default fire time / settle limit | 4.6875 → 5 | 300 → 320 |
| Default arc capture | 9.375 → 10 | 600 → 640 |
| MG capture | 10.9375 → 11 | 700 → 704 |
| Turret-cursor capture | 53.125 → 53 | 3400 → 3392 |
| Short settle / parking-brake witness | 0.46875 → 0.5 | 30 → 32 |
| Post-ground settle | 0.9375 → 1 | 60 → 64 |
| Flight window | 3.125 → 3.1 | 200 → 199 |
| View settle / Ram fixture fire onset | 3.125 → 3 | 200 → 192 |
| Settle/checkpoint | 1.875 → 2 | 120 → 128 |
| Steered checkpoint span | 5.9375 → 6 | 380 → 384 |
| Script fire | 3.4375 → 3.5 | 220 → 224 |
| Script secondary end | 6.5625 → 6.5 | 420 → 416 |
| Drive window | 3.75 → 4 | 240 → 256 |
| Script secondary start / parse span | 5.625 → 5.5 | 360 → 352 |
| Connect limit | 31.25 → 30 | 2000 → 1920 |
| Replication limit | 7.8125 → 8 | 500 → 512 |
| Tight-steer settle / Ram throttle fixture | 6.25 → 6 | 400 → 384 |
| UI/VFX cyclic fixture | 0.078125 → 0.08 | 5 → 6 |
| Observer delay / sandbox warmup | 0.1875 → 0.2 | 12 → 13 |
| Sandbox duration | 0.53125 → 0.5 | 34 → 32 |
| Harness cutoff fixtures | 3.90625 → 4 | 250 → 256 |
| Harness held-speed/park/first-click fixtures | 1.5625 → 1.5 | 100 → 96 |
| Harness Ram/readiness run fixtures | 15.625 → 16 | 1000 → 1024 |
| Harness cutoff parse fixture | 28.125 → 28 | 1800 → 1792 |
| Field-link operator example | 0.515625 → about 0.52 | 33 → 34 |

The turret-cursor angular-clearance cutoff rounds up: DERIVED 3211 → 3212 ticks, with final
demand tick 3211 before the clearance instant. EveryTick's readiness witness uses a 0.25 s
fixture reload instead of 5 s so the default four-second spacing cannot masquerade as EveryTick:
DERIVED 320 → 16 reload ticks. Respawn's two composition fixtures replace the synthetic 10 ms
constructor step with the owner: the same one-second duration now means 64 ticks instead of 100.
The loader's four-work-tick identity remains four ticks, rather than a microsecond spelling.

## Verification

Round-three logs are `/tmp/sim-step-round3-*`.

- `cargo fmt --all --check`: passed.
- CI clippy, locked workspace/all targets with `dev_ui,bitprobe` and `-D warnings`: passed.
- Broad module/reader selection: MEASURED 2,379 passed, zero failed, 41 ignored measurements,
  511 filtered out. It includes all track tests. Final focused readers after the last Rust edits:
  MEASURED 155 passed, zero failed, two ignored. These overlapping selections are not summed.
- `scripts/serial-cargo check --no-default-features --bin overmatch-server`: passed.
- Python: 45 shot tests, 134 performance tests, three shared timing tests and steering-reader
  path/missing-meta checks passed. Changed Python AST and shell syntax checks passed.
- Final binary build through `scripts/serial-cargo build --locked --features dev_ui,bitprobe
  --bin bitprobe`: passed. The capture held `scripts/build-lock` and refused concurrent game/probe
  processes at launch; it was hidden, unattended and muted.
- Single 64 Hz × 6 comparison: MEASURED raw-bit identical, 1,809 startup values and all 3,072
  ticks across seven seams. Before: `/tmp/sim-step-before.gz` from base `768b4c7e`; after:
  `/tmp/sim-step-round3-after.gz`; comparison: `/tmp/sim-step-round3-comparison.txt`.
- Drivetrain files against main: MEASURED three files, +85/−74 lines, only owner reads and
  duration spellings. `coupling_budget`, `prepare_rows`, `bounded_drag`, both fixture entry points
  and `wake_driven_tanks` were compared verbatim against main.

MEASURED net lane line count against main, including this report: +668 lines.

The independent six-lens landing review belongs to the orchestrator. No push, merge, hosted run,
device capture, owner play, external CI result, fresh alternate-step sweep or full-suite result
is claimed.
