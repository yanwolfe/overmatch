# Tank held by rubble: what holds the hall tank on the junction drive (2026-12-03)

Subject: the game's physics model of a tank driving through loose building pieces, game state
only (a hull, belts, loose brick pieces, standing construction, ground). This note builds
nothing that ships. Every number is MEASURED (build and run named) or DERIVED (inputs named).
All runs are local on the Mac, hidden and silent, on `scripts/aws/drive/junction-and-house-rubble.json`;
nothing is priced and no tick time is reported.

## The answer

The tank is not stuck against the wall. It is sitting on its belly. On the way in it pushes a
heap of loose brick blocks ahead of its nose, rides up onto them, and comes down with the flat
underside of the hull resting on about seven blocks. Those blocks then carry 86 % of the tank's
weight, so the belts are left almost unloaded. With so little weight on them the belts spin
(4.2 m/s while the hull stands still) and push with only 45 kN. To slide the hull over the blocks
they would need about 270 kN. The engine is not the limit, and neither is the wall.

Real brickwork would not hold the tank up like that. In the hall, every block under the belly is
a single baked cell, 0.55 m across and about 215 kg: about 40 bricks with mortar between them. In
the game such a cell cannot break at all, because the model has no bonds smaller than the cell.
The largest single load on one block is typically 255 kN. The same brickwork, built into a wall,
would snap in bending at 29–63 kN. The missing truth is the strength of a loose piece. A loose
cell should give way when the load on it passes what its brickwork holds, whether that load
comes as a blow or as a steady press.

It repeats: the tank is held on every trajectory of main's tip we drove. It is older than the
friction fix: the build before the fix holds too, on two trajectories of three. The fix made the
hold firmer, if anything: before it the hull crept at 0.07–0.10 m/s while on its belly, and now
it stands still.

## Builds and runs

| Build | What it is |
|---|---|
| **tip** | `cdf687fab` (main's tip) + the temporary instrument (`2f6132a70` and the instrument commit after it on this lane branch) |
| **base** | `101731de6` (before the friction warm-start fix `48b3f288e`) + the instrument cherry-picked (`6cd06322c`, branch `lane/agent-a08e0fdad866e43a5-base`) |

The instrument (`src/net/hold_trace.rs`) writes each tank's force account each physics step when
`HOLDTRACE` is set; `HOLDARM` arms the diagnostic arms. It is read-only without `HOLDARM`. Re-running
tip with the newer instrument reproduces run 1 to 0.0000 m at every tick (MEASURED, tip-3 against
tip-1). It lives only on this lane branch and the base branch, and neither is ever merged.

**Two runs of one build are the same run.** Locally the drive is bit-identical. Both tip runs
match at every one of 1,474 aligned ticks, and so do both base runs at 1,502 (MEASURED). So repeat
runs were made with a near-identity perturbation instead: one pair kind's friction × 1.0001
(`pp` piece–piece or `pg` piece–ground). That is a 0.01 % nudge, not an arm. The tip's
trajectories part from run 1 at the first contact, 137–142 ticks after the drive starts, and end
up to 9 m apart (MEASURED). The nudge samples the heap's chaos without changing its laws.

## Q1. Does it repeat?

Yes. The hall tank is held on all three tip trajectories. The house tank is never held, in any run.

| Run (tip) | Where it stops (m from the origin; the turn is at 22 m) | Final hold, under 0.2 m/s to trace end | Time on its belly (hull proxies carry > 50 % of the weight) |
|---|---|---|---|
| tip-1 (run 1) | 21.47, from 27.0 s | 22.7 s (with one sub-second twitch at a gear change, 37.8 s) | 34.9 s |
| tip-2 (run 2) | 21.47, from 28.8 s | identical to run 1, tick for tick | identical |
| tip, `pp` × 1.0001 | 19.75 | 31.4 s | 36.9 s |
| tip, `pg` × 1.0001 | 15.96 | 40.8 s | 40.5 s |

All MEASURED, build tip. The trace ends at 60.2–60.5 s of sim time. Run 1 stops 0.4 m short of its
turn, matching the other lane's observation. None of the three tip trajectories ever reaches the
turn: zero shuttle legs completed.

## Q2. Since when?

| Run (base) | Legs completed | Holds ≥ 3 s | Time on its belly | Hull speed while on its belly |
|---|---|---|---|---|
| base-1 = base-2 | 2 (crosses twice) | none | 2.6 s | 0.122 m/s |
| base, `pp` × 1.0001 | 0 (crawls 17.8 → 21.3 m over 40 s) | 14.5 s at 19.2 m, 7.3 s at 19.8 m | 26.7 s | 0.096 m/s |
| base, `pg` × 1.0001 | 0 | 12.6 s at 17.8 m; final 26.4 s at 19.2 m | 39.1 s | 0.071 m/s |

Tip for comparison, same columns: 0 legs on all three; belly time 34.9–40.5 s; hull speed while
on the belly 0.008–0.056 m/s (MEASURED). The base's held phase rests on the belly the same way:
belly 72 %, runs 19 %, belts slipping at 1.5 m/s against a hull at 0.06 m/s (MEASURED, base `pg`).

**Plainly: the friction fix did not make it appear.** The build before it is held on two
trajectories of three. The two literal base runs happened to fall on the third, which crosses.
Whether the fix made it worse cannot be called from three trajectories per build: three of three
against two of three. The one consistent difference is what the fix promised. Before it, a
belly-held hull crept at 0.07–0.10 m/s, the old warm start re-applying friction the wrong way.
Now it stands still, at 0.008–0.056 m/s. The creep was a solver error that sometimes walked the
tank off the heap. The hold itself is older.

## Q3. What holds it?

Run 1 on tip, the whole final stop (30–60 s), means over 960 steps (MEASURED). Forward is the
hull's forward direction; forces are on the tank.

**Drive and belts.** Throttle 1.0. Gear 5, 2,445 rpm, clutch locked on 79 % of steps. Delivered
53.5 kN (drive forces L/R 33.1/20.4 kN). Both belts run at 4.24 m/s while the hull moves forward
at 0.006 m/s: the belts slip. Ground reaction on the sampled support is 57 N left and 0 right:
the belts do not touch the ground. They meet only pieces, through the soft runs. The left run
carries 46.2 kN (8.3 % of the weight) and pushes forward 28.4 kN; the right carries 30.5 kN
(5.5 %) and pushes 16.6 kN. 49 of 70 run points are at the friction limit.

**Weight split** (559.2 kN): hull proxies on pieces 85.8 %, runs on pieces 13.8 %, bump stops
0.4 %, terrain 0.0 %.

**Hull contacts by region** (the hull face is taken from the local normal):

| Region | Points | Bodies | Normal | Forward | Tangential | Points at the friction limit |
|---|---|---|---|---|---|---|
| Belly (pushed up) | 20.6 | 7.2 | 476.5 kN | −35.9 kN | 106.9 kN | 1.7 |
| Nose (pushed back) | 13.2 | 5.1 | 34.9 kN | −24.5 kN | 14.8 kN | 2.6 |
| Roof (pushed down) | 45.0 | 13.0 | 23.1 kN | −2.3 kN | 8.7 kN | 9.2 |
| Runs, both | 51.3 | 14.8 | 77.6 kN | +44.2 kN | 46.3 kN | 39.2 |
| Bump stops, all faces | — | — | 8.9 kN | +2.2 kN | — | — |

**The balance.** Contacts sum to −15.4 kN forward. Gravity pulls +15.4 kN along the hull, from a
pitch of 1.58° nose down (DERIVED: 559.2 kN × sin 1.58°). The belly is static: it uses 35.9 kN of
the 264 kN its friction can hold (DERIVED: μ 0.555 × 476.5 kN). To slide the hull, the runs
would need about 273 kN (DERIVED: 264 + 24.5 − 15.4). At their friction limit they give 46.6 kN
(DERIVED: 0.60 × 77.6 kN), 5.9 times short. They would reach 273 kN only by carrying about 49 % of
the weight (DERIVED: N_run ≥ (μ_belly W + nose − gravity) / (μ_run + μ_belly)).

**What the belly rests on** (tip-3, the same world as run 1, 30–60 s, MEASURED):
- 7.0 bodies carry it on average, and every one is a single chunk: one-chunk pieces carry 100.0 %
  of the belly load.
- Their mass has a median of 215 kg and a range of 11–383 kg.
- Per piece the load has a median of 19 kN, a 90th percentile of 213 kN and a peak of 511 kN.
- The most-loaded piece of each step carries a median 255 kN, which is 56 % of the belly load.
- In each step 3.1 pieces carry more than 29 kN, and 2.3 more than 63 kN.

**Pitch, roll and height.** Run 1 approach (MEASURED):
- At 12.8 s, 11.6 m from the origin, it meets the pieces.
- From 13 to 24 s it pushes them ahead. The nose takes 130–260 kN backward while the belts on
  terrain give 200–250 kN.
- It climbs onto what it pushes. Pitch reaches 11.6° and clearance 0.63 m above flat. The bump
  stops carry 50–78 % of the weight, because the suspension is bottomed on ground and pieces.
- The belts lose the terrain at 22–24 s.
- At 26–28 s it comes down with the belly on the heap, carrying 87.7 % of the weight.
- Through the stop (30–60 s), pitch drifts from +0.8° to −2.3° and roll stays within −3.9° to
  +2.7°. Clearance falls from 0.35 m to 0.24 m, against −0.018 m on the flat. The heap is still
  slowly giving under the hull, 11 cm over 30 s, but the belts never take the weight back.

**A wedged chain?** A breadth-first walk through loaded piece–piece contacts (MEASURED):
- 42 pieces touch the tank. 305 lie within eight layers.
- The tank's net push on the touching pieces is +15.4 kN forward.
- Standing construction takes 30.7 kN of forward reaction, reached two to three layers deep. The
  ground takes most of the vertical load.
- The standing blocks those first-layer pieces press are priced by the bounded contact law at
  34–303 kN (minimum and median). The pieces return at most 5.7 % of the price, by both ways
  (`ShearOut`, `Shed`), on blocks of one or two cells.

The wall is well inside its law and is not what holds the tank. The belly's static friction is.

**Friction per pair.** The combine rule is the geometric mean, `substances::PAIR_RULE`.

| Pair | Combined μ | Each side, its label |
|---|---|---|
| Hull proxy on brick piece (belly, nose, roof) | 0.570 DERIVED; 0.555 MEASURED at the points (some pieces are not brick) | RHA 0.5 `Unknown` ("ASSUMED, no source read: Avian's own default"); Brick 0.65 `Unknown` ("CLAIMED, not read in full", RoyMech, low end of 0.65–0.7) |
| Soft run on brick piece | 0.624 DERIVED; 0.58–0.61 MEASURED | TrackSteel 0.6 `Unknown` ("provisional middle of the CLAIMED 0.4–0.8 steel-on-stone range"); Brick 0.65 as above |
| Piece on ground | 0.570 DERIVED | Brick 0.65; `terrain_solver_friction` 0.5 `StandIn` ("Avian solid-body contacts expose no soil contact footprint…", `assets/terrain/ground_types.ron`) |
| Belt on terrain (sampled support) | 0.544 MEASURED | the ground row's `grip`, `Unknown` (row not identified) |
| Piece on piece, piece on standing | 0.65 | Brick both sides |

**Diagnostic arms** are temporary, they live only in the instrument, and none of them is proposed
as a fix. Each ran on tip (MEASURED):

| Arm | What it changes | Legs | Belly time | Longest still after contact |
|---|---|---|---|---|
| `ph=0` | hull–piece friction × 0 | 2 | 15.3 s, sliding at 0.13 m/s | 1.9 s |
| `ph=0,pp=1.0001` | the same, nudged | 2 | 5.2 s | 0.9 s |
| `drive=2` | engine torque and clutch capacity × 2 | 2 | 0.9 s | 0.8 s |
| `crush=20000` | each piece's contact with a rigid tank collider returns ≤ 20 kN | 2 | 0.0 s | 13.4 s (see below) |
| `crush=30000` | the same at 30 kN | 2 | 0.0 s | 1.3 s |

- **`ph=0`.** With no belly friction the tank still lands on its belly, then slides off the heap.
  This confirms that the belly's friction is what holds it.
- **`drive=2`.** The tank never lands on its belly. With twice the torque it keeps its speed over
  the heap during the approach. At the stop itself, more torque only spins the belts faster.
- **`crush`.** The arm stands in for a piece that gives way at its strength. The band is set by
  the ram-breakup note: a lump parts at 24–35 kN. With it, the belly never takes the weight.
  - The arm lets the hull overlap a piece once the cap is reached, which is exactly why it can
    only ever be an instrument.
  - At 20 kN a different hold appeared: 13.4 s at 14.3 m. There, the hull pressed one standing
    block directly (−140 kN) and pieces pressed others (−80 kN). The bounded law priced the
    tank's block at 256 kN against 244 kN delivered, and held it.
  - That hold is the standing law working as written. A wall priced above the tank's tractive
    effort holds the tank.

## Q4. Which truth is missing?

**Candidates weighed.**

1. **Brick crushing, candidate B of `.agents/scratch/ram-breakup-design-2026-12-02.md`.** It limits
   the landing law's peak at the brick's crushing pressure, and so changes which joints a blow
   cracks. The landing law (`src/debris/crumble.rs`) runs only when a moving group takes a blow
   past its rest speed. It judges joints inside a group. Here the load is a steady press on pieces
   at rest, and every piece under the belly is one chunk with no joint inside it.
   **Expected effect on this hold: none** (DERIVED from the law's form). It stays right for what
   it is for.
2. **Belt grip and climbing.** At the stop the runs are at their friction limit on 77.6 kN. To
   free the belly they would need μ ≈ 3.5 (DERIVED: 273 / 77.6), which no grip law gives. Grip may
   matter during the climb, where `drive=2` shows the approach decides whether the tank lands on
   its belly at all. But the drive is the tank's data, not a missing truth. **Not the missing
   truth at the stop.**
3. **What the nose does to a heap.** The nose shoves 130–260 kN of blocks, then rides up on them.
   Those blocks are the same unbreakable 200 kg cells. Under 130–260 kN, real brickwork of that
   size would break (next item). **This reduces to the same missing truth.**
4. **How a wall treats load arriving through pieces.** Only 30.7 kN arrives, against prices of
   34–303 kN. The wall holds by its law and does not hold the tank. **Not the cause.**
5. **Rigid ground** (`terrain_solver_friction` is a `StandIn`, and solid bodies meet the terrain
   with no footprint). Blocks press the ground at up to hundreds of kN on a few points, and soil
   would let them sink. This is real, but secondary: the block fails before the soil does.

**The missing truth: a loose piece has no strength.**
- The hall's walls are cut at `pitch_m` 0.55 (`Resolution`, held by the bake's byte budget,
  `tools/constructions/hall_1.house.ron`).
- Below the cell the model holds no bond. The smallest piece is therefore an unbreakable block of
  about 40 bricks (DERIVED: 0.55 × 0.55 × 0.25 m of brickwork), median 215 kg (MEASURED).
- The Brick row gives that brickwork a modulus of rupture of 0.69 MPa normal to the bed joints
  and a unit compressive strength of 36.5 MPa.
- A full cell across two supports 0.55 m apart snaps under a point load of 29 kN lying flat, or
  63 kN on edge (DERIVED: F = 4 f Z / L with Z = b h² / 6).
- The block under the belly typically carries 255 kN, 4–9 times that. To carry it by bearing
  alone it would need at least 70 cm² of contact at 36.5 MPa (DERIVED).
- A standing cell's bonds part at their strength under the bounded law. Once the cell is loose
  and single, nothing can fail it.
- A loose group of several cells has joints, but they are judged only under a blow. No press is
  judged at all.

So this `Resolution` number silently does a second job: it sets the strength of everything below
it to infinite.

**Recommendation.** Give every loose piece the strength of the brickwork it stands for, judged
under a steady press as well as under a blow.
- When the load a piece carries passes what its material holds, the piece splits. The limits are
  bending across its bed joints at the row's modulus of rupture, and local crushing at the
  brick's compressive strength.
- Its matter stays in the world as smaller pieces, or as fill the ground law carries.
- A piece loaded below its strength stays whole, at any size. This is a strength law from the
  material row, not a size rule, a count limit or a contact rule.
- How the split is represented (a runtime cut of the cell along its weakest plane, or crushing to
  fill) is a design question, and its server cost (more bodies) is part of that design.

**Expected effect.**
- The hull settles until the belts carry about half the weight. That needs 6–20 cm (DERIVED: about
  198 kN more on the runs, at the running gear's 3.24 MN/m. That stiffness is DERIVED from
  57,000 kg at the 1.20 Hz ride the envelope law logs; the upper end assumes a third of the belt
  bears on pieces). One split cell can drop the belly by up to its 0.25 m thickness.
- Belly-held stops shrink from 23–41 s (tip) and 14–26 s (base) to **0–5 s**, and the tank crosses
  on every trajectory.
- The stand-in agrees: the `crush` arm at 20 and 30 kN gave 0.0 s on the belly and two crossings
  on both runs (MEASURED).

**What would show it wrong.**
- With the law in, on any of three nudged trajectories, the tank still rests on its belly for more
  than 5 s, and every piece under it is below its strength. Then the heap re-jams as fragments,
  and the missing truth is elsewhere: belt grip on rubble, or ground bearing.
- The belly settles and the runs carry 49 % or more of the weight, yet the tank does not move.
  Then the fault is belt grip.

## What looked wrong along the way

1. **Two runs prove nothing locally.** The drive is bit-identical, so "run it twice" repeats one
   trajectory. A near-identity nudge (one pair kind's friction × 1.0001) samples the heap's chaos,
   because the trajectories part at the first contact.
2. **The hall's cell size decides its rubble's strength.** `pitch_m` 0.55 is labelled
   `Resolution`. It is the byte budget, at 2.6 times the village house's cell across. But it also
   sets the smallest unbreakable block: 215 kg against the house's 25 kg. One number is doing two
   jobs.
3. **A misleading `expect`.** The first `crush` build panicked at startup, at
   `src/avian_ext/child_poses.rs:245`: "Avian pose-writer removal requires an initializable
   PhysicsSchedule containing its system set". The real cause was a system-order ambiguity
   between the arm and `construction::breakage::bounded::bound_contacts`, since both write the
   reaction bounds. The message names one cause of a schedule-build failure that has many. The
   arm was fixed by ordering it before `bound_contacts`. That needed `bound_contacts` and its
   `SystemParam` to be `pub(crate)` on this branch only.
4. **The friction fix's creep.** Before the fix, a belly-held hull crept at 0.07–0.10 m/s. Any
   "held" metric with a speed threshold reads the base as less held than it was.

## Unknowns

- **The hall floor.** The pieces rest on terrain that the solver treats as rigid. Whether real
  ground there would let 200 kg blocks under 100–500 kN sink, and by how much, is not measured.
- **The chunk's real strength.** The 29–63 kN band takes the row's modulus of rupture, a code
  value for cement-lime mortar (the owner's chosen mortar), and a full rectangular cell on two
  supports. Real fracture cells are irregular and their supports are points, so the true figure
  could be lower or higher by a factor of about two.
- **Friction labels.** All three friction values involved (RHA, TrackSteel, Brick) are `Unknown`.
  The 264 kN belly limit scales with the hull's and brick's values.
- **Fragments.** Whether split fragments re-jam under the belly is the test above, not a forecast.
- **The climb.** Belt grip during the climb, the approach `drive=2` changes, was not separated.
- **Sample size.** Three trajectories per build, all local, on one drive. Nothing ran hosted.

## Commits and files

- `2f6132a70` (this lane branch, on `cdf687fab`): the instrument, its arms, and the drive arm's
  hook in `src/track/sim.rs`.
- The next instrument commit on this branch adds the per-piece belly record, orders the `crush`
  arm before the standing law, and makes `bounded::bound_contacts` and its `SystemParam`
  `pub(crate)` for that ordering.
- `6cd06322c` (branch `lane/agent-a08e0fdad866e43a5-base`, on `101731de6`): the instrument
  cherry-picked for the base runs.
- None of these is ever merged.
- The analysis scripts that read a `HOLDTRACE` file are in
  `.agents/scratch/tank-held-by-rubble-2026-12-03-tools/`.
- The traces and binaries were temporary and are deleted; nothing outside the repo is kept.
