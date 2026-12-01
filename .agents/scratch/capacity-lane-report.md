# Capacity lane report (2026-12-01): scripted server tanks and the E1-E4 scenarios

Game state only: tanks, buildings felled by the recorder, loose pieces. The brief is
`.agents/scratch/capacity-lane/prompt.md`, the plan `.agents/scratch/capacity-measure-plan-2026-12-01.md`.
Nothing here was measured on a cloud host. Every local figure is a rehearsal on the owner's Mac
(10 cores, other lanes compiling beside some runs) and prices nothing.

## Built, per item

1. **Scripted server tanks** (`src/net/harness.rs`, `src/net/server.rs`), entering the player
   path as the next section describes. No new spawn path, no new flag.
2. **`bots` in workloads** (`scripts/aws/drive_price.py`). `load` needs one pose per client and per
   bot. The recipe's `tanks`, the validity check on tanks in play, and the result's `tanks` are all
   `clients + bots`. `server_levers` sets `OVERMATCH_BOT` to the workload's `bots`. The four
   existing workloads carry `"bots": 0`.
3. **`Islands.awake_pieces_with_tank`** (`src/net/contact_census.rs`): the awake pieces in the
   islands that hold a tank, each island counted once however many tanks share it. It only counts.
4. **Kept per-second records** (`scripts/aws/harness.py`, `tick_record`). `ticks.json.gz` now holds
   each stats line's `targets` and `pieces` next to its tick rows. MEASURED: a 150 s 60-tank drive
   keeps 2.3 MB gzipped with 0 masks; a 40 s park-on cut keeps 1.0 MB with 458 pieces.
5. **Seventeen scenario files** under `scripts/aws/drive/` (listed below).

One change outside the five items: **`OVERMATCH_LOADTEST` events now fire on the recorder's tick
clock** (`src/net/loadtest.rs`; reason under Deviations).

## How scripted tanks enter the player path

- `drive_from_server` queries `With<Tank>` where it queried `With<ControlledBy>`. Each tick, after
  the input bridge, it writes every tank's raw and parsed command from the script. The Battle's
  hold, the parse and the drivetrain then treat a bot's command exactly as a client's.
- A bot under a script gets `BotBrain::Scripted`, which writes nothing (`drive_bot`). The
  circling brain, with its fire cadence, is the other variant of an enum, so a scripted bot cannot
  carry a fire schedule.
- `install_server_drive` parses the population once, at startup, into the resource
  `harness::ScriptedBotPoses`: the script's last poses, one per bot. Its only constructor refuses a
  missing recorder, a pose count off the recorder's, or bots that leave no pose to a client.
  `spawn_bots` and `admit_spawn_levers` read that resource; without it, bots circle.
- Spawn reuses `spawn_bots` → `ground_spawns` → `commit_bot_spawns` → `spawn_bot_entity`, which
  now take the bot's own turn; `ground_spawns` builds each stance on the compute pool.
- Tick zero is the recorder start for every tank. Until then every tank is held.

## Scenario files and how they were chosen

Every file has 2 clients (the plan's c7a.large pair). Each file's `what` states the curve it
measures and, for E4, whether it is the 30-tank target, the 60-tank stretch, or a point below.

| File | Tanks (bots) | Felled | Observed |
|---|---|---|---|
| `e1-fell-1`, `e1-fell-3`, `e1-fell-6` | 2 (0) | 1, 3, 6 houses at once, at 10 s | 150 s |
| `e1-fell-3-staggered` | 2 (0) | e1's 3 houses at 10, 15 and 20 s | 150 s |
| `e2-fell-12-every-60s`, `-every-20s` | 2 (0) | 12 houses, one per 60 s or per 20 s, from 10 s | 780 s, 400 s |
| `e3-park-off`, `e3-park-on`, `e3-junction-shuttle` | 2 (0) | the tanks breach house_0046 and village_hall_0001 | 600 s |
| `e4-shuttle-{2,4,8,16}` | N (N−2) | none; e1's 3 houses are read, never felled | 60 s |
| `e4-shuttle-30`, the target (15 against 15) | 30 (28) | none | 60 s |
| `e4-shuttle-60`, the stretch | 60 (58) | none | 60 s |
| `e4-shuttle-30-fell-3`, the headline loaded run, at the target | 30 (28) | e1's 3 houses at 10 s | 150 s |
| `e4-shuttle-60-fell-3`, the stretch loaded run | 60 (58) | e1's 3 houses at 10 s | 150 s |

**Open ground (E1, E2, E4 tanks).**
- *Method:* map data only. The heightmap is decoded per `level.json`'s terrain block
  (u16/65535 × 50 m; pixel (0,0) at (−749.8, 749.8); columns toward +X, rows toward −Z).
  - Candidate centres were scanned on a 20 m lattice.
  - For each centre: a 10 × 6 grid, 12 m apart across and 40 m along, every hull facing −Z
    (identity rotation) and shuttling 20 m toward −Z and back.
  - A centre was kept if the grid's swept box (plus a 5 m hull margin and 25 m of lane) stands
    more than 40 m from every authored instance (houses, hall, trees, proving walls), and the
    slope sampled every 0.5 m along each 25 m lane stays under 6°.
- *Chosen:* centre (−100, 290). All DERIVED from map data:
  - closest pair 12 m;
  - hull-to-hull gap along a column about 11 m at full reach;
  - steepest lane slope 5.4°;
  - ground 24.5–35.7 m;
  - nearest map object 117 m (wall_brick_double_0001), which the files' statements carry.
- *Assignment:* a count of N takes the first N poses, row-major from the +Z row. The clients take
  poses 0 and 1.
- *Startup check:* the server accepted all 60 poses within the placeable square, and every bot
  spawned at its pose (server log).

**Houses.** Distances below are DERIVED from `level.json` instance positions.
- *Pool:* `house_proxy` instances (house_1, 4 × 6 m) with no other house within 15 m.
- *Method:* greedy compact sets where every chosen pair is at least 38 m apart. The three-house
  set is the most compact three of the six; the one house is the three's middle.
- *E1 (east village), nested:*
  - one: house_0072
  - three: + house_0064, house_0073 (pairs 41.7–60.4 m)
  - six: + house_0071, house_0074, house_0062 (pairs 41.7–125.8 m)
  - The nearest other house is 22 m or more away; the nearest tree, 164 m.
- *E2 (west village), twelve in order:* house_0001, 0004, 0005, 0012, 0016, 0010, 0003, 0015,
  0026, 0019, 0021, 0025.
  - Closest pair 38.4 m, widest 272.9 m.
  - house_0026 stands 38 m from village_hall_0001, which E2 does not touch.
- *Distance from the tank grid:* about 650 m for E1's houses, more than 260 m for E2's.

**E3.**
- `park-off` and `junction-shuttle` reuse house-and-hall-park's and junction-and-house-rubble's
  planner poses, observed 600 s.
- `park-on` brakes after 14 s of driving instead of 28. It was checked in a 40 s local cut
  (MEASURED):
  - Both tanks rest on rubble from 16 s on (`piece_lift.tanks` = 2), with 99–252 awake pieces
    in their islands.
  - The hall's island slept at about 30 s and the house's at about 38.7 s.

## Local runs

All runs used `drive_price.py local` with `OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden
OVERMATCH_MUTE=1`, after checking with `pgrep`. Every figure is MEASURED by the server on this
machine.

| Run | Valid | Tanks in play (bots) | Ticks | Tick mean / p99 ms | Peak awake | Felled chunks |
|---|---|---|---|---|---|---|
| e4-shuttle-4, run 1 | yes | 4 (2) | 1926 | 3.17 / 8.25 | 0 | 0 |
| e4-shuttle-4, run 2 | yes | 4 (2) | 1926 | 2.92 / 5.61 | 0 | 0 |
| e4-shuttle-4, after the poses became a startup resource | yes | 4 (2) | 1926 | 2.54 / 3.36 | 0 | 0 |
| e1-fell-3 (3 houses at once) | yes | 2 (0) | 4806 | 3.08 / 6.62 | 46 | 922, 894, 917 |
| e4-shuttle-30 (target) | yes | 30 (28) | 1925 | 5.25 / 16.11 | 0 | 0 |
| e4-shuttle-60 (stretch) | yes | 60 (58) | 1926 | 11.69 / 30.46 | 0 | 0 |
| e4-shuttle-30-fell-3 (headline, target) | yes | 30 (28) | 4805 | 5.71 / 12.93 | 47 | 922, 894, 917 |
| e4-shuttle-60-fell-3, run 1 (compile beside it) | yes | 60 (58) | 4785 | 15.32 / 35.56 | 46 | 922, 894, 917 |
| e4-shuttle-60-fell-3, run 2 | yes | 60 (58) | 4806 | 7.97 / 14.16 | 46 | 922, 894, 917 |
| e3-park-on, 40 s cut | yes | 2 (0) | 1286 | 8.13 / 20.50 | 327 | 425, 45 |

**Repeat.** Ticks were compared tick by tick on three readings:
- the world fingerprint that `session-read` pairs on (awake, constraints, pairs, points,
  touching_pairs, colors);
- the contact census (kinds with their millimetre seam bands, islands, airborne, piece_lift);
- the per-tick work counts, among them the belts' terrain samples, which follow where each belt
  stands on the terrain grid.

The server logs no tank pose, so these counts are the strongest pose witness it has.

| Pair | World fingerprint and census | Work counts |
|---|---|---|
| e4-shuttle-4, runs 1 and 2 | identical on all 1926 ticks | identical on every tick |
| e4-shuttle-4, run 1 and the run after the poses became a startup resource | identical on all 1926 ticks; bots spawned at the same points | identical on every tick |
| e4-shuttle-60-fell-3 | identical on all 4785 common ticks, through the felling (awake 0–46, event on row 321 in both) | identical from tick 54 on |

In the 60-tank pair, ticks 1–53 differ in belt and pose counts: a client's resting hull falls
asleep during the 4 s lead at tick 44 in one run and tick 53 in the other. The client tanks spawn
at connect, after a wait whose length depends on wall time, so this predates the bots. It never
reaches the world fingerprint.

**30 and 60 tanks** both start and complete locally. For each, the server logs:
- 28 or 58 `spawned scripted bot k tank … (OVERMATCH_BOT) at (x, y, z)` lines, one per grid pose;
- both clients connected;
- the recorder start with `tanks: 30` or `tanks: 60`;
- no warning, except one pre-existing headless `ClearColor` extract error, which every run has.

Bytes per link, MEASURED: 57.5 kB/s with 30 tanks (60.0 with the felling) and 113–117 kB/s with
60, against 10.8 kB/s with 4. The headline run fired its event on row 321, as the 60-tank pair
did; its peak of 47 awake pieces against 46 at 2 and 60 tanks is an observation, not compared tick
by tick.

**Two runs failed, and both were handled correctly.** The first e4-shuttle-4 attempt and the first
e4-shuttle-30 attempt each ran beside another lane's compile (load 16–33):
1. The clients' first frame after connect took 3.1–4.0 s (MEASURED).
2. Netcode timed out and the clients reconnected.
3. The server refused the run: `a scripted tank was replaced or an extra client joined`.

On a quieter machine the same frame took 1.4–1.5 s (4 and 60 tanks) and 2.1–2.3 s (30 tanks at
load 14), MEASURED, and the reruns were valid.

## Deviations

- **Event times.** The brief asks for mid-tick times. With wall-clock dispatch no time is
  reliable:
  - After the start's catch-up, the tick runs 0.195–0.206 s ahead of the recorder's wall clock
    (MEASURED, four runs).
  - (320 + ½) × dt fired 1.2 ms after a tick's check.
  - A whole 10 s fired on tick 327 in one run and tick 326 in its repeat (MEASURED). That repeat
    differed from tick 326.
  - The recorder now parses each `at_s` once to a tick (`TickSpan::from_secs`, rounded up) and
    fires the event on that recorder tick. Its log line adds `row`.
  - The files use whole seconds; 10 s is exactly tick 320, row 321.
  - For `collapse.py --schedule` and `pile_park.py --fell-at-s`, `at_s` now means recorder tick
    time, which equals wall time while the server keeps its rate; their docs point at the
    recorder's module doc, which owns the rule.
- **At least one client.** The plan implied bots could replace clients. Combat opens only on a
  connected client, so a workload needs a client and `ScriptedBotPoses` refuses bots ≥ poses.
- **Plan line claims checked against main (14dbbc36).** They hold, with two exceptions:
  - `contact_census.rs:213-242` records contacts and islands but no thaw causes.
  - "a CPU per client" (`harness.py:1489-1493`) is the comment's own MEASURED statement about
    loading clients, not a per-client rule.
- **Bot spawn log line.** It now names the brain (`circling` or `scripted`).
- **30 tanks, not 32.** On the owner's decision (15 against 15), the curve takes 30 where the plan
  had 32, and `e4-shuttle-30-fell-3` is added as the headline loaded run. 60 and
  `e4-shuttle-60-fell-3` stay as the stretch.
- **Backlog.** Four rows are closed:
  - dev-26: lever names are read from their owners, the unrecorded-script refusal reads
    "OVERMATCH_LOADTEST unset: expected a recorder recipe …" and has a witness, the ineffective
    `BattleState` reset is gone, and the unit-price fixture kills both a mean-of-ratios mutant and
    a one-solver-term mutant (checked).
  - dev-25, the shuttle's reach turn (below).
  - sim-step-19: `TickSpan::from_secs` states the authored-precision contract (audit below).
  - sim-step-14: a finite positive time past `Duration`'s range is refused as outside the tick
    horizon, not as "no duration".

## The shuttle's reach turn (dev-25)

A return leg used to end as a missed arrival once the hull stood more than
`SHUTTLE_OVERSHOOT_M` past the nearest point of its return. At the reach turn the hull still
travels outward while it brakes, so an overrun past that margin flipped the command outward for a
tick, then back. The missed-arrival rule now applies only once the return has brought the hull
back inside its reach (`nearest < reach_m`); outside it, a growing distance is the turn's overrun.
The rule uses only state the script already holds (the leg, the nearest return distance, the reach)
and adds no number. Its test goes red on the old rule.

Every shuttle's path changes from its first reach turn whose overrun passes 1 m. Local runs after
the fix (MEASURED; observations, compared with this lane's earlier runs where one exists):

| Workload | Valid | First differing row against the earlier run | Felled chunks |
|---|---|---|---|
| e4-shuttle-4 | yes | 386 (12.0 s, about the first reach turn) in the world fingerprint and work counts; identical before it | 0, as before |
| e4-shuttle-30-fell-3 | yes | 383 in the world fingerprint, after the felling at row 321; work counts differ from row 1, as any two runs' startups do | 922, 894, 917, as before; peak 47 awake, as before |
| junction-and-house-rubble (shuttle) | yes | no earlier run on this machine | house_0046 482, village_hall_0001 401 |
| house-and-hall (Ram, not a shuttle) | yes | path unaffected by this rule | house_0046 412, village_hall_0001 293 |

The junction run held 24.0 Hz against 32 (mean tick 27.2 ms) at machine load 15–20; it is a
rehearsal and prices nothing.

## Authored seconds against tick boundaries (sim-step-19)

The contract now stated at `TickSpan::from_secs`: authored seconds are f64, taken to the nearest
whole nanosecond (ties to even), then divided by the timestep's nanoseconds, rounded up.

The audit read 120 tracked authored values in 39 files through that rule at 32 Hz, comparing each
with the tick count of its exact decimal:
- script seconds (`duration_s`, `fire_at_s`, `fire_until_s`, `throttle_s`): 36;
- `Every(s)` fire spacing: 6;
- recipe `at_s`: 58;
- spec `reload_secs` and `belt_swap_secs`: 17;
- guns' `60 / cyclic_rpm`: 2;
- one lever value in a tracked script.

It also checked the Python runners' defaults that become authored seconds (`pile_park.py`'s
`--fell-at-s 1.0` and `--throttle-s 10.0`, `collapse.py`'s whole-second script durations, and the
ram recipes' `approach_s` 45 and `deadline_s` 10).

Every value lies exactly on a tick boundary or more than 0.15 tick from one (DERIVED), and every
one resolves to the tick count of its exact decimal. No data needed a fix.

## Still not measurable

- Pieces riding a moving tank: `awake_pieces_with_tank` counts every awake piece in a tank's
  island, which does not tell a riding piece from one the tank pushes.
- Hosted admission: the event tick is now exact, but whether a hosted client's first frame after
  connect stays under the netcode timeout with 28 or 58 bots already in the world is untested.
- Kept size: a 600 s E3 drive will keep roughly 10 MB of gzipped tick records (DERIVED from the
  40 s cut). Stats lines reach 0.38 MB (MEASURED, park-on cut); `drive-machine.sh` lifts
  journald's line limit for this.

## Proof

- `cargo fmt --all --check`: clean.
- CI clippy (`--workspace --all-targets --features dev_ui,bitprobe -D warnings`): clean.
- Targeted lib tests (`net::harness`, `net::server`, `net::contact_census`, `net::loadtest`,
  `sim_tick`, `spec`, `cost`): 208 passed. In one run under another lane's compile,
  `dedicated_server_refuses_bad_he_before_running` missed its 5 s wall-clock startup bound; it
  passed alone and in the rerun.
- Full lib suite: 2905 passed, 0 failed, 53 ignored.
- Python tests: `scripts/aws` `test_drive_price` and `test_harness`, 70 passed; `scripts/perf`,
  134 passed.
- `check --no-default-features --bin overmatch-server`: clean, with two pre-existing dead-field
  warnings in `src/tank/model.rs`.

Mutants, each run and reverted, made their own tests fail:
- the driver queried `With<ControlledBy>` again;
- the census summed per tank instead of per island, giving 8 against 5;
- events read the wall clock, giving `[2, 2, 2, 2]` against `[0, 1, 2, 2]`;
- the shuttle's old missed-arrival rule;
- the old "no duration" refusal for a time past `Duration`'s range.
