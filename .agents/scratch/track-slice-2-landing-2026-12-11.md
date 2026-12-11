# Track contact slice 2: the landing, stopped at K1 (#354), 2026-12-11

Subject: the game's track physics on loose building pieces, game state only. The plan is
`track-slice-2-landing-plan-2026-12-10.md` (PLAN); REPORT is `track-contact-slice-2-2026-12-05.md`.
MEASURED: a run or git command in this lane. DERIVED: arithmetic here on named inputs. READ: a cited
file.

## Outcome

- **K1 fired; slice 2 does not land.** hall_1's lightest brick chunk, borne across the run, left at
  0.728 m/s against the belt's 0.236 (MEASURED, 3.1 times). **K2 fired** on both lightest timber
  pieces borne across. **K3 did not.**
- The lane stopped at step 4, as PLAN says ("Stop at a kill line"). Steps 5 to 8 did not run.
- Commits on the lane: the carry (`f737f9e66`, steps 2 and 3), the guard with this report
  (`646b178c4`), and the probe evidence in `track-slice-2-landing-2026-12-11/` beside this file.
  None wires an instrument into `src/`: the probes are kept in that folder, out of the tree.

## Steps 1 to 3

- **Step 1** (MEASURED). `git diff --name-only 7be3b6c2b main` lists one step 2 path beside the
  backlog: `src/headless_test.rs`. Main's hunk is in
  `shipped_map_constructions_use_complete_common_spawn_state` and the tip's in
  `contact_law_forward_step_trace`; they share no line. The carry applied the tip's hunk to main's
  file (a clean three-way apply). `git diff fff770f69 -- src/headless_test.rs` is main's hunk alone.
- **Step 2** (MEASURED). The tip's 19 other paths were checked out by path, and
  `git diff --cached fff770f69` over them is empty. `driving-22` was written by hand as the tip
  narrowed it, and no row names a carried path. No scratch file is staged.
- **Step 3** (MEASURED). CI clippy passed. The targeted tests passed 594 and failed 1: the held
  guard, at 3.424 m/s against the belt's 0.236. `contact_law_roll_kick_decays` passed.

## Step 4: the guard

`headless_test::track_scorecard::a_pivoting_belt_carries_the_houses_lightest_pieces` is decision 1's
guard. It replaces the held guard and its fixture brick.

- **The piece.** `Laid::lightest` reads the fixture house's bake: the lightest chunk of each
  material, with its `mass_kg`, `volume_m3` and element friction. The chunk's thinnest and longest
  spans come from across its hull's faces. It is laid as a box of that mass on its largest face.
- **The runs.** Each piece goes under the right run's `middle_station` in two bearings: along the
  run, centred; and across it, one end at the station's middle and the rest outboard. Each run is
  2 s at rest and then 8 s of a neutral pivot.
- **The asserts.** The run bore on the piece by a law; its peak speed is at most three times the
  belt's; its deepest sink is under its own thickness.
- **Red as committed** (MEASURED): "the belt at 0.236 m/s threw the Wood piece, Across, at
  2.772 m/s". The brick is green: 0.224 and 0.183 m/s, sunk 0.038 and 0.026 m.

**The guard's scope is the fixture house.** The base-truths review asked for every shipped
building's lightest piece per material. No selector reaches "a building" without naming an asset:

- the bake states chunks and joints, and no building class;
- a construction's kind lives only in its spec's file suffix under `tools/constructions/`, which by
  its own doc the game never reads;
- the obvious stand-in, timber with masonry, also matches `wall_boards`, a proving wall.

So the guard keeps house_1, the house `rubble_climb`'s heap falls from, and its doc states that
scope. The probe below reads hall_1 and fir_1.

**A correction to the brief** (MEASURED). D1 changed hall_1's lightest timber. At `e8d5636cc` it
was a 41.8 kg split board (`west/board_15`). D1 baked that board whole, and the lightest is now a
56.3 kg rafter, laid as 0.100 × 0.206 × 6.10 m. house_1's two pieces are unchanged.

## Step 4: the probe

The guard's loop was run wider, once, out of the tree (MEASURED). It covers three starts (the piece
nudged 0, +0.5 and −0.5 mm in world x and z), both bearings, and three sets:

- (a) house_1's and hall_1's lightest chunk of each material;
- (b) fir_1's lightest;
- (c) house_1's board laid across two of house_1's lightest brick chunks.

Notes on the columns:

- The belt read 0.2360 to 0.2363 m/s in every run.
- The sink is the deepest point of the piece into anything but the tank over the 10 s. In (c) that
  is the board into the bricks.
- A release is the run going from bearing the piece to not bearing it.
- A bold peak is a run that fails the guard's clauses.

| Case | Piece | Bearing | Nudge (mm) | Peak, m/s (× belt) | Deepest sink, m (of thickness) | Releases |
|---|---|---|---|---|---|---|
| (a) | house_1 Brick, 88.5 kg, 0.250 × 0.259 × 0.74 m | Along | +0.0 | 0.224 (0.9) | 0.0379 (0.15) | 0 |
| (a) | house_1 Brick, 88.5 kg, 0.250 × 0.259 × 0.74 m | Along | +0.5 | 0.221 (0.9) | 0.0183 (0.07) | 0 |
| (a) | house_1 Brick, 88.5 kg, 0.250 × 0.259 × 0.74 m | Along | -0.5 | 0.234 (1.0) | 0.0224 (0.09) | 0 |
| (a) | house_1 Brick, 88.5 kg, 0.250 × 0.259 × 0.74 m | Across | +0.0 | 0.183 (0.8) | 0.0261 (0.10) | 0 |
| (a) | house_1 Brick, 88.5 kg, 0.250 × 0.259 × 0.74 m | Across | +0.5 | 0.395 (1.7) | 0.0359 (0.14) | 0 |
| (a) | house_1 Brick, 88.5 kg, 0.250 × 0.259 × 0.74 m | Across | -0.5 | 0.183 (0.8) | 0.0263 (0.11) | 0 |
| (a) | house_1 Wood, 29.6 kg, 0.050 × 0.200 × 6.60 m | Along | +0.0 | 0.309 (1.3) | 0.0017 (0.03) | 0 |
| (a) | house_1 Wood, 29.6 kg, 0.050 × 0.200 × 6.60 m | Along | +0.5 | 0.271 (1.1) | 0.0017 (0.03) | 0 |
| (a) | house_1 Wood, 29.6 kg, 0.050 × 0.200 × 6.60 m | Along | -0.5 | 0.348 (1.5) | 0.0015 (0.03) | 0 |
| (a) | house_1 Wood, 29.6 kg, 0.050 × 0.200 × 6.60 m | Across | +0.0 | **2.772 (11.7)** | 0.0343 (0.69) | 0 |
| (a) | house_1 Wood, 29.6 kg, 0.050 × 0.200 × 6.60 m | Across | +0.5 | **2.703 (11.5)** | 0.0363 (0.73) | 0 |
| (a) | house_1 Wood, 29.6 kg, 0.050 × 0.200 × 6.60 m | Across | -0.5 | **2.969 (12.6)** | 0.0341 (0.68) | 0 |
| (a) | hall_1 Brick, 57.7 kg, 0.129 × 0.243 × 1.00 m | Along | +0.0 | 0.216 (0.9) | 0.0256 (0.20) | 0 |
| (a) | hall_1 Brick, 57.7 kg, 0.129 × 0.243 × 1.00 m | Along | +0.5 | 0.217 (0.9) | 0.0389 (0.30) | 0 |
| (a) | hall_1 Brick, 57.7 kg, 0.129 × 0.243 × 1.00 m | Along | -0.5 | 0.221 (0.9) | 0.0250 (0.19) | 0 |
| (a) | hall_1 Brick, 57.7 kg, 0.129 × 0.243 × 1.00 m | Across | +0.0 | 0.498 (2.1) | 0.0604 (0.47) | 0 |
| (a) | hall_1 Brick, 57.7 kg, 0.129 × 0.243 × 1.00 m | Across | +0.5 | 0.162 (0.7) | 0.0369 (0.29) | 0 |
| (a) | hall_1 Brick, 57.7 kg, 0.129 × 0.243 × 1.00 m | Across | -0.5 | **0.728 (3.1)** | 0.0444 (0.34) | 0 |
| (a) | hall_1 Wood, 56.3 kg, 0.100 × 0.206 × 6.10 m | Along | +0.0 | 0.225 (1.0) | 0.0013 (0.01) | 0 |
| (a) | hall_1 Wood, 56.3 kg, 0.100 × 0.206 × 6.10 m | Along | +0.5 | 0.252 (1.1) | 0.0013 (0.01) | 0 |
| (a) | hall_1 Wood, 56.3 kg, 0.100 × 0.206 × 6.10 m | Along | -0.5 | 0.228 (1.0) | 0.0019 (0.02) | 0 |
| (a) | hall_1 Wood, 56.3 kg, 0.100 × 0.206 × 6.10 m | Across | +0.0 | **1.602 (6.8)** | 0.0186 (0.19) | 0 |
| (a) | hall_1 Wood, 56.3 kg, 0.100 × 0.206 × 6.10 m | Across | +0.5 | **1.882 (8.0)** | 0.0196 (0.20) | 0 |
| (a) | hall_1 Wood, 56.3 kg, 0.100 × 0.206 × 6.10 m | Across | -0.5 | **2.064 (8.7)** | 0.0203 (0.20) | 0 |
| (b) | fir_1 GreenNorwaySpruce, 9.4 kg, 0.074 × 0.087 × 1.73 m | Along | +0.0 | **1.307 (5.5)** | 0.1019 (1.38) | 2 |
| (b) | fir_1 GreenNorwaySpruce, 9.4 kg, 0.074 × 0.087 × 1.73 m | Along | +0.5 | 0.232 (1.0) | 0.0697 (0.95) | 1 |
| (b) | fir_1 GreenNorwaySpruce, 9.4 kg, 0.074 × 0.087 × 1.73 m | Along | -0.5 | **0.885 (3.7)** | 0.0770 (1.04) | 0 |
| (b) | fir_1 GreenNorwaySpruce, 9.4 kg, 0.074 × 0.087 × 1.73 m | Across | +0.0 | **8.831 (37.4)** | 0.2173 (2.95) | 0 |
| (b) | fir_1 GreenNorwaySpruce, 9.4 kg, 0.074 × 0.087 × 1.73 m | Across | +0.5 | **7.913 (33.5)** | 0.0849 (1.15) | 0 |
| (b) | fir_1 GreenNorwaySpruce, 9.4 kg, 0.074 × 0.087 × 1.73 m | Across | -0.5 | **1.119 (4.7)** | 0.0607 (0.82) | 0 |
| (c) | house_1 Wood on two house_1 Brick | Along | +0.0 | **2.510 (10.6)** | 0.1264 (2.53) | 0 |
| (c) | house_1 Wood on two house_1 Brick | Along | +0.5 | **1.559 (6.6)** | 0.1633 (3.27) | 0 |
| (c) | house_1 Wood on two house_1 Brick | Along | -0.5 | **5.815 (24.6)** | 0.1922 (3.84) | 0 |
| (c) | house_1 Wood on two house_1 Brick | Across | +0.0 | **1.257 (5.3)** | 0.1277 (2.55) | 0 |
| (c) | house_1 Wood on two house_1 Brick | Across | +0.5 | **5.284 (22.4)** | 0.1992 (3.98) | 0 |
| (c) | house_1 Wood on two house_1 Brick | Across | -0.5 | **1.641 (7.0)** | 0.1596 (3.19) | 0 |

## The kill lines

- **K1 fires.** The (a) masonry run hall_1 Brick, across, −0.5 mm, peaked at 3.1 times the belt.
  Its start at 0 mm read 2.1 times in the window and went on to 1.41 m/s (6.0 times) by 10.1 s, past
  the window (MEASURED, the trace below). PLAN: slice 2 does not land; trace it, and return to
  design.
- **K2 fires.** Both (a) timber pieces fail across, in all six runs: house_1's board at 11.5 to 12.6
  times and hall_1's rafter at 6.8 to 8.7. Along, both hold at 1.0 to 1.5 times.
- **K3 does not fire.** (c) failed in all six runs, at 5.3 to 24.6 times, sunk 2.5 to 4.0 times its
  thickness. That confirms its named limit (#428).
- **(b) observes.** fir_1's piece failed in five of six runs; #341 holds it.

## The trace

K1 asks for a trace. This one ran out of the tree, like the probe (MEASURED). For each of nine cases it logs every tick
for 14 or 18 s:

- the piece in the hull's frame, and its velocity;
- each manifold the piece holds: what it touches, the run face it is read on (`SoftRun::facing`),
  its normal, its points' penetrations and impulses, and its law.

The law's load below is the run's spring, Σ k (penetration + rest) over the points (DERIVED from the
logged law). The stored impulses are not used: Avian's `total_impulse` adds a point's accumulated
impulse at every solve and relax pass (READ, `normal_part.rs`). They overstate the force over the
step by 1.05 to 1.95 times (MEASURED against the spring).

**What the trace rules out.**

- Every run manifold was read on the run's ground face; there was no cap manifold in any tick.
- The run bore every piece in every tick until the piece left the run; there was no release.
- At each case's peak, 96 to 99 % of the speed is vertical in the failing runs. The pieces rattle
  in place; they are not shoved.

**K1: a carried piece leaving the run's rear end** (hall_1 Brick, across, −0.5 mm).

- *At rest.* The brick lies still, under 0.017 m/s. The law presses it with 31 kN: 108 kN/m at
  0.29 m from the droop envelope.
- *Carried.* The pivot carries it along the run at about the belt's speed, from z −0.10 to −2.03 m
  in the hull's frame. It stays under 0.19 m/s at 54 to 88 kN (k 108 to 325 kN/m).
- *At the rear end* (ticks 317 to 335), where the run's ground face meets the wrap:
  - the window's peak, 0.728 m/s at tick 319, is 98 % vertical;
  - at tick 320 the law's stiffness halves, from 216 to 107 kN/m;
  - from then to tick 329 the manifold's normal alternates each step between level (the ground
    face's) and tilted rearward by 3 to 13° (its z part −0.05 to −0.23);
  - the brick's vertical speed changes sign each step and grows to 1.43 m/s by tick 328, past the
    guard's window;
  - it calms from tick 334, when the normal stays at the wrap's 21°, and the law unloads as the
    brick leaves the run.
- *Under it all*, its ground penetration stays at 4 mm or less, 3 % of its thickness.

In the carried middle, every masonry case stays under 0.23 m/s, 0.94 times the belt, with a
vertical speed under 0.12. Each one rattles at the rear end, less than K1's:

| Case | Peak at the rear end (vertical part) |
|---|---|
| hall_1 Brick, across, 0 mm | 1.41 m/s (1.36) |
| house_1 Brick, across, 0 and +0.5 mm | 0.39 and 0.40 m/s (0.33 and 0.34) |
| hall_1 Brick, along | 0.46 m/s (up to 0.27) |
| house_1 Brick, along | 0.27 m/s (up to 0.07) |

**K2: long timber borne by one end** (house_1's board and hall_1's rafter, across, 0 mm).

- About 0.36 m of a 6.1 to 6.6 m piece lies under the run.
- *At rest.* With no pivot yet, the piece bounces:
  - the board's vertical speed changes sign every one to three steps, up to 1.25 m/s, at 24 kN;
    - That 1.25 m/s is the spawn's first step: the probe lays the board under a run already
      pressing. Read from tick 8, the stock board at rest still bounces at 0.99 to 1.26 m/s
      (MEASURED, `track-contact-experiments-2026-12-11.md`), so the bullet stands.
  - the rafter's reaches 0.83 m/s at 29 kN.
- *In the pivot.* The law rises to 51 and 59 kN, at 217 kN/m. The bounce becomes a four-step
  cycle, and the piece's touching ground manifolds cycle from 14 to 17 down to 2 or 3: its outboard
  part lifts and falls.
- *Peaks.* The board peaks at 2.77 m/s (tick 195) and the rafter at 1.60 m/s (tick 208), both 99 %
  vertical. The board reaches 3.67 m/s at the run's end.
- *Ground penetration* stays at 3.6 mm or less at the peaks. The probe's deepest over a whole run
  is the board's 0.034 m, 0.69 of its thickness. Along, the board holds under 47 kN.

**What the return to design starts from.** These are facts, with no fix proposed.

1. *The run's rear end.* Every carried piece is handed off there. The normal alternates step by
   step, and the stations' law halves in one step. TC names the face choice ("One face per piece").
2. *Long timber borne by one end bounces from rest.* It does so at about twice PLAN's L, with no
   release and no sink.
3. *PLAN's ρ does not use the load these pieces carry.*
   - ρ used L = 12.4 kN, a station's share of the weight at rest (READ, REPORT §10).
   - The run's law on a borne piece is 24 to 90 kN (DERIVED, above), 2 to 7 times L.
   - Why: the piece's own height adds depth at every station its points bin to. One piece's
     manifold also holds 108 to 325 kN/m (MEASURED), which is 1.5 to 4.5 stations' stiffness. A
     station's is 72 kN/m (DERIVED: L over the free travel, 0.173 m).
   - Under that load the masonry still lies still in the run's middle, and its reds come only at
     the end. PLAN's ρ column is therefore not the measure of what these runs carry.
4. *K2's choice as PLAN frames it* is roofs as sheets first (#340), or boards outside the range.
   It assumes boards fail by sinking through. Here the hall's rafter (0.1 m thick, not a board)
   fails too, and neither piece sinks past 0.73 of its thickness.

## Steps 5 to 9

- **Step 5**, the guard's mutant: not run.
- **Step 6**, the broad-phase peak: not run, so still unanswered, and it still blocks a landing.
- **Step 7**, #409's re-take: not run. #409 stays open.
- **Step 8**, the prose: not run. TC keeps the tip's prose and gains no "carried range".
  `BuildingCut::Whole` and `BUILDING_PITCH_M` still name "the track slice 2 guard (#354, not yet on
  main)", which is still true. The brief's correction of PLAN's "wall_boards' timber from 0.2 kg"
  had nowhere to go, because TC's carried range was not written. The wall's lightest timber is now
  11.0 kg (READ, `coarse-bake-landing-2026-12-10.md`).
- **Step 9**: this report. The scorecard card's rubble rows were not run.
- **The probes for steps 6 and 7**, `bp_probe.rs` and `park_probe.rs`, were written and compiled
  in the lane's test build, but never run. They are in the folder (below).

## How to re-run

**The folder.** `track-slice-2-landing-2026-12-11/` beside this file holds:

- *Probes:* `carry_probe.rs` (the probe and the trace), `bp_probe.rs` (step 6) and
  `park_probe.rs` (step 7).
- *Wiring and runners:* `wire-probes.patch`, which declares the probes in the tree;
  `run-test.sh`, the lane's runner of an already built test binary; and `tables.sh`, which writes
  the trace tables.
- *Data:* `carry-probe.jsonl`, the probe's 36 runs.
- *Tables:* the trace tables this report cites:
  - `trace-summary.txt`, the fastest ticks with their manifolds;
  - `trace-timelines.txt`, windows of 16 or 32 ticks;
  - `trace-k1-window.txt` and `trace-k2-windows.txt`, tick by tick;
  - `trace-loads.txt`, the law's spring;
  - `trace-peaks.txt`, peaks and their vertical share;
  - `trace-split.txt`, the carried middle against the rear end.
- *Readers:* the `*.py` files. `report_table.py` writes the probe table above.

**Wiring.** The probes read the guard's helpers (`Laid`, `Bearing`, `Bed::spawn_loose`) at
`646b178c4` or later on this branch.

- Copy the three probes into `src/headless_test/track_scorecard/`.
- Apply the patch. It adds their `mod` lines after `mod turn_probe;`, `bp_probe` under
  `cfg(feature = "dev_ui")` because it reads `rubble_climb`.
- Never commit them there. Afterwards, restore `src/headless_test/track_scorecard.rs` and delete
  the three copies.

```sh
bay="$(git rev-parse --show-toplevel)"
cd "$bay"
dir=.agents/scratch/track-slice-2-landing-2026-12-11
cp "$dir/carry_probe.rs" "$dir/bp_probe.rs" "$dir/park_probe.rs" src/headless_test/track_scorecard/
git apply "$dir/wire-probes.patch"
export OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1
```

**The probe** (about 41 s on 4 threads, MEASURED):

```sh
scripts/serial-cargo test --lib --features dev_ui,bitprobe carry_probe::carry_probe -- --ignored --nocapture > tmp/carry-probe.log 2>&1
grep '^CARRY ' tmp/carry-probe.log | sed 's/^CARRY //' > tmp/carry-probe.jsonl
python3 "$dir/report_table.py" tmp/carry-probe.jsonl
```

**The trace.** `carry_probe::carry_trace` runs the cases its job list names, one thread a case,
printing a `TRACE {json}` line a tick.

- *As committed* it holds trace 2: hall_1 Brick along, and house_1 Brick along, across and across
  at +0.5 mm, for 18 s.
- *Trace 1* was these five jobs, at `trace(job, 14)`, in place of that list:

  ```rust
  job("hall_1", "Brick", Bearing::Across, -0.5),
  job("hall_1", "Brick", Bearing::Across, 0.0),
  job("house_1", "Wood", Bearing::Across, 0.0),
  job("hall_1", "Wood", Bearing::Across, 0.0),
  job("house_1", "Wood", Bearing::Along, 0.0),
  ```

- *To re-run.* Run the list as committed into `carry-trace-2.jsonl`, and the edited list the same
  way into `carry-trace-1.jsonl`. Then write the tables:

  ```sh
  scripts/serial-cargo test --lib --features dev_ui,bitprobe carry_probe::carry_trace -- --ignored --nocapture > tmp/carry-trace.log 2>&1
  grep '^TRACE ' tmp/carry-trace.log | sed 's/^TRACE //' > tmp/carry-trace-2.jsonl
  # edit the job list to trace 1's, run the two lines above again into tmp/carry-trace-1.jsonl
  sh "$dir/tables.sh" tmp/carry-trace-1.jsonl tmp/carry-trace-2.jsonl
  ```

- *The raw traces are left out*, at 7.6 MB (trace 1) and 4.3 MB (trace 2), MEASURED. Each line is
  one tick of one case and holds:
  - the piece's place, velocity, spin and long axis in the hull's frame;
  - the hull's height and the belt's speed;
  - every manifold the piece held: with what, the run face it is read on, its normal leaving the
    other body, each point's penetration and stored normal impulse, its friction impulse, its law
    `[stiffness, damping, rest]`, and whether it touched.

**Steps 6 and 7's probes**, never run:

```sh
scripts/serial-cargo test --lib --features dev_ui,bitprobe bp_probe -- --ignored --nocapture
scripts/serial-cargo test --lib --features dev_ui,bitprobe park_probe -- --ignored --nocapture
```

- `bp_probe` prints one `BPPEAK {json}` line per start: straight and creep through
  `rubble_climb`'s house heap, three starts each. It drives as `4cbee357d`'s counts probe did;
  that commit is on the slice 2 lane branch and its source is not copied here.
- `park_probe` prints one `PARK {json}` line per start, three in all.
- Neither has a reader yet.

**The runner.** The lane built once with `scripts/serial-cargo test --lib --features
dev_ui,bitprobe --no-run`, then ran the binary through `run-test.sh <log> <filter> --ignored`. That
skips a second cargo call per run, and the log lands in `tmp/`.

**hall_1's timber at the coarse bake's base** (the correction under step 4):

```sh
git show e8d5636cc:assets/constructions/hall_1/hall_1.construction.ron > tmp/hall_1-e8d.ron
python3 "$dir/masses.py" tmp/hall_1-e8d.ron 1
python3 "$dir/lightest.py" assets/constructions
```

`1` is Wood's index in that file's `materials` list. `lightest.py` reads every baked construction
under the folder it is given.

## Gates

These ran once, before the last commit (MEASURED):

- fmt check: passed.
- CI clippy: passed.
- The targeted tests of `track`, `headless_test`, `avian_ext` and `debris`, the three Avian seams
  and the three tree guards: 594 passed and 1 failed. The failure is the new guard, K2's red,
  at 2.772 m/s. `contact_law_roll_kick_decays` and the tree guards passed.
- The server check (`--no-default-features --bin overmatch-server`): passed. It printed two
  dead-code warnings in `src/tank/model.rs`, a file this lane does not touch.
