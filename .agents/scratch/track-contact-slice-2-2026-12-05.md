# Track contact slice 2: one budget (#354), the lane's report (2026-12-05)

Subject: the game's tank driving physics on loose construction pieces; game state only. Lane
a local lane branch on main `7be3b6c2b`. DESIGN is
`.agents/scratch/track-contact-build-design-2026-12-04.md`; TC is
`.agents/docs/design/track-model/track-contact.md`. The files this report cites are in
`.agents/scratch/track-contact-slice-2-2026-12-05/`.

## In short

- The law is in as DESIGN 6.2 states it. Each station carries the support law once over its
  footprint, at the deeper of what the sampled support reads there and the deepest loose piece's
  claim. Runs reach the droop envelope through a `CollisionMargin` of the side's largest free
  travel. The hook takes the margin back and admits points before it wakes anything.
  `Laws::set` panics on a second law, and a run manifold that reaches the solver without a law
  panics. All gates are green on the final tree. The roll-kick reading is 0.00273907 rad/s
  against its 0.003 bound (MEASURED).
- On the probe's house heap the tank rides on its belts, which is inside 6.2's range. At rest on
  the heap, the runs carry 80 % of its weight against main's 57 %, and the underside carries
  0.40 % against 0.06 % (MEASURED, medians over 48 starts).
- **One reading lies outside any range I would call believable.** The tank pivots on the heap
  with its belts at 0.24 m/s. Pieces the runs bear on reach a median peak of 6.0 m/s, with
  quartiles 4.5 to 9.1 and a maximum of 15.2. Main's median is 1.5 m/s, already past the belt
  (MEASURED, 48 starts).
  - The test that guarded "a pivot shoves a piece without throwing it" could not be carried to
    the new law, because its fixture has no pass and so gives no law.
  - Section 2 has the readings. I add no rule, cap or damping to meet it (the brief). The missing
    fact is named there as a question, not settled.
  - **Diagnosed in section 10:** the cause is the solver's rigid contact under the piece, not a
    term of the run's law.
    - A station's law puts its whole load through a light piece. Avian's ground contact holds the
      piece at a stiffness set by the piece's own mass, so the piece sinks deeper than its own
      height.
    - When its top passes the station's ground reading, the law ends, and the ground contact
      releases what it held.
    - By the brief I fix only the defect of our own that fed it (`60ddf1a5b`). The guard is
      restored and committed red.
- The counts were taken on the probe's heap, three nudged starts per case, main against the
  lane. They were not taken on E3's drive; section 3 says why and gives the recipe.
  - Run constraints are near main's or below.
  - Broad-phase candidates rise 16 to 45 % while driving.
  - The tank's island is the heap on both.
- **The harder ride belongs to the heap's shape, not to its loose pieces (section 11).** On the
  loose heap, in all 48 starts, the heave peaks where the tank comes down off the heap's far edge
  and its front bump stops meet the ground. Over the same pieces fixed, the hull is stopped at the
  near edge. With the hull's colliders off, the running gear climbs the fixed pieces to 0.94 m and
  the stops land on them at 40.6 m/s², three times the loose heap's 13.4. The light-piece sink and
  release does not show in the peak step.
- **Option 3, contact softness referenced to the load carried, is reverted (section 12).**
  - It stiffens a contact only where the contact point carries its warm start. In the pivot, half
    of the brick's steps start with a cold ground point, the sink stays there, and the guard stays
    red at 0.919 m/s.
  - The house heap never falls asleep.
  - Two rest tests of the reaction bound turn red.
  - Option 1, the frequency factor at 3, reads 0.901 m/s. Neither lands.
- **The throw does not fall smoothly with the piece's mass (section 13).** With the solver as
  shipped, the brick at 1 and 2 times its density is still released at 3.1 to 4.5 m/s in five of
  six runs. At 4 times, it no longer sinks past its own height, and the release goes. Its peak is
  then about 1.0 m/s, from the run tipping it under the law, and not the block's 0.42. The sink at
  rest halves with each doubling.

## Commits

| Commit | What |
|---|---|
| `901cc34ed` | DESIGN-354's probe restored, 48 starts per case; its "before" run |
| `354d35190` | The law (6.2's adds and deletes) and its four tests |
| `a9189461c` | Prose: TC "Solved claims", ADR-0041's amendment, the glossary's "claim", backlog `driving-22` narrowed |
| `fac6a2ca6` | A tripwire: a pair Avian's own status change wakes at the solver's start is awake at `BeltStep` |
| `4cbee357d` | The probe's counts and thrown-piece readings, three starts per case |
| `13b841634` | The probe goes; a dead test helper with it; one blank line |
| `340895a22` | This report |
| `60ddf1a5b` | A zero law starts cold (section 10) |
| `d46840269` | The wake tripwires see their mutants (section 10) |
| `9d1be6922` | The pivot guard restored, red (section 10) |
| `fc3d396e2` | Section 10, the throw's diagnosis |
| `7f2a823ff` | The ride instrument (section 11) |
| `54dbe4689` | The ride instrument goes |
| `4da427450` | Section 11, the harder ride read |
| `be94580ea` | The support instrument (section 12) |
| `3a50d4ec9` | Option 1 as a check, never to land |
| `855934bdf` | Option 1 reverted |
| `2fea3d93a` | Option 3, the candidate |
| `801c42ff4` | Option 3 reverted |
| `c555e9b8d` | The support instrument goes |
| `fe17da5c4` | Section 12, the light-piece support options checked |
| `38f00a776` | The density instrument (section 13) |
| `0c667eaae` | The density instrument goes |
| this one | Section 13, the throw against the piece's mass |

## 1. The probe, before and after

The probe is DESIGN-354's soft-run probe (`soft_run_probe.rs`, gone from the tree in
`13b841634`; `4cbee357d` holds it). It runs on `rubble_climb`'s settled house heap with four
drives:
- **house-pull:** onto the heap's middle, park, rest, then full throttle for 4 s.
- **house-pivot:** the same approach, then a pivot for 8 s.
- **straight:** full throttle through the heap.
- **creep:** 0.3 throttle through the heap.

Each case ran 48 starts, each start nudged by at most half a millimetre. The perf profile was
used throughout. "Before" is `901cc34ed`, main's law with the probe. "After" is `354d35190`, the
join. Medians [quartiles] are MEASURED; the full table is in `probe-table.md`. The tank weighs
559,170 N (MEASURED, the probe's own reading).

| Reading | Case | Before | After |
|---|---|---|---|
| At rest on the heap: runs' support (N) | house cases | 319,300 [311,300, 326,700] | 450,100 [430,500, 465,300] |
| At rest: stops' support (N) | house cases | 13,710 [8,949, 44,330] | 15,500 [5,528, 34,560] |
| At rest: underside's support (N) | house cases | 337 [107, 1,072] | 2,214 [889, 5,093] |
| At rest: hull rise over its ride before the drive (m) | house cases | 0.100 [0.098, 0.106] | 0.126 [0.121, 0.141] |
| Driving: run's share of the lift from pieces | creep, pivot, pull, straight | 0.81, 0.93, 0.91, 0.79 | 0.96, 0.94, 0.96, 0.91 |
| Driving: stop's share | the same | 0.19, 0.06, 0.08, 0.20 | 0.04, 0.04, 0.03, 0.09 |
| Driving: underside's share | the same | 0.003, 0.005, 0.002, 0.009 | 0.002, 0.021, 0.006, 0.008 |
| Stop penetration, max (m) | the same | 0.088, 0.047, 0.048, 0.103 | 0.080, 0.079, 0.060, 0.094 |
| Hull rise max (m) | the same | 0.145, 0.103, 0.107, 0.150 | 0.252, 0.134, 0.234, 0.355 |
| Heave peak (m/s²) | the same | 1.36, 0.60, 0.63, 2.72 | 1.48, 1.19, 1.57, 13.71 |
| Pitch rate peak (deg/s) | the same | 6.3, 1.6, 5.0, 13.3 | 14.5, 3.5, 17.0, 30.0 |
| Piece speed peak (m/s) | the same | 3.0, 1.5, 1.3, 5.6 | 5.1, 6.0, 4.0, 7.2 |
| Piece reversals along the hull | the same | 4, 0, 0, 9 | 7, 14.5, 1, 12 |
| Pieces touched | the same | 120, 144, 120, 118 | 137, 156, 141, 142 |
| Awake pieces, peak | the same | 425, 431, 428, 431 | 449, 457, 454, 453 |
| Travel on the pull (m) | pull | 6.06 | 4.70 |
| Crossed, reached the middle, parked, rested | all | 48/48 each | 48/48 each |

**Moved results, as observations against 6.2's ranges.**

- **"A tank on a heap rides on its belts."** At rest, the belts on pieces carry 80 % of the
  weight. The underside carries 0.4 %, the stops 2.8 % and the sampled support 15.9 %. Main's
  shares were 57 %, 0.06 %, 2.5 % and 39.8 % (MEASURED; each set sums to the weight within
  0.7 %). The hull sits 26 mm higher than on main.
  - Neither absurd end is near: the underside does not carry it, and pieces sit less deep inside
    the runs rather than more. The deepest run point inside a piece has a median of 108 mm on the
    lane against 118 mm on main on the pivot, and the drives' inside ticks fall.
  - This heap does not reproduce the hall junction's high-centring even on main (0.06 % on the
    underside). So the trial's reference (38 to 41 % on belts, 0 to 2 % on the underside) is a
    different scene. The owner's hall drive judges that.
- **"A short loose slab and the same slab fixed lift the hull alike."** The hull rises 4.02 mm on
  the loose slab and 6.07 mm on the fixed one. The difference is less than the loose slab's sink,
  3.67 mm (MEASURED; test d in section 4).
- **"A slab or trunk longer than four stations is under-carried."** Not measured; TC names it.
- **"Landings off a heap may reach the stops."** The stop's share of the lift falls in every
  drive, because the run now takes pieces before the stop does. Its deepest penetration falls on
  the straight and the creep and rises on the pivot (47 to 79 mm) and the pull (48 to 60 mm). The
  owner looks at these.
- **"A piece under one shoe edge lifts as a whole station" (D10).** The one-station slab was
  shoved 2.2 to 2.3 cm as it took the load and claimed two stations. It carried 1.54 times what
  the fixed slab carries (MEASURED; now in TC "Partial coverage").
- **"Frozen piles thaw a little earlier."** Awake pieces peak 22 to 26 higher, and the drives
  touch 12 to 24 more pieces.
- **The ride, which 6.2 gives no range for.** The hull rises higher and moves harder over the
  heap.
  - Driving straight through it at about 5 m/s, the heave peak goes from 2.7 to 13.7 m/s² and
    the rise from 0.15 to 0.36 m. The pitch-rate peak goes from 13 to 30 deg/s.
  - The direction is the one the reach predicts: pieces bear from the droop envelope as the
    ground does, so the belts climb them where main's sank them into the travel.
  - Whether 1.4 g of heave over a house heap at 18 km/h is believable needs the same drive over
    fixed rubble of the heap's shape. The probe has no such arm, so the owner judges it by feel.
- **Pieces thrown.** Outside the range; section 2.

## 2. Pieces thrown by a pivoting tank

These readings are about the game's track model only.

**MEASURED, 48 starts.**
- On the pivot the belts run at 0.24 m/s and the hull at 0.03 to 0.08 m/s.
- Pieces the tank bore on peak at a median of 6.0 m/s on the lane: quartiles 4.5 to 9.1, maximum
  15.2. Main's median is 1.5 m/s: quartiles 1.3 to 2.1, maximum 6.9.
- Reversals along the hull axis go from a median of 0 to 14.5. The largest one-tick swing of
  a piece off its path goes from a median of 0.028 to 0.127 m.

**MEASURED, the counts run, 3 starts per case.** That run reads, for each piece past 2 m/s, the
track roles that bore on it in its fastest tick and the two before.
- On the lane's pivot, 19 pieces passed 2 m/s. The run alone bore on 12 of them, the run and the
  stop on 3, and no track collider on 4 (thrown by another piece or the ground).
- The fastest pieces were 4 to 10 kg, at 4.5 to 8.6 m/s.
- On main's three pivot starts, one piece passed 2 m/s (4.1 m/s, 2 kg, by the run).
- On the pull, the lane threw 8 pieces past 2 m/s against main's none, the fastest at 14.3 m/s.

So the run's law is what throws them; the stop is not.

**Why I call it outside the range.** A tank turning in place at 0.24 m/s belt speed that flicks
bricks away at 6 to 15 m/s is the absurd end of "a pivot shoves pieces aside". Doctrine reads that
as a missing or wrong law, not a number to tune.

What the deleted test held is now unguarded. That test was
`bump_stop::tests::a_pivoting_track_shoves_a_piece_without_throwing_it_or_touching_terrain`:
piece speed at most the run's surface speed plus 0.1 m/s. It cannot run on the new law, because
its fixture is a kinematic hull with runs and no pass, so no law reaches its run manifolds.

**DERIVED, a candidate, superseded.** Section 10 measured the throw. This candidate is not its
cause: in the step that throws, the run's law is zero. The compliant point solves an absolute spring and damper
as a soft constraint, uncapped by the overlap solve speed (`normal_part.rs`, the OVERMATCH PATCH
branch).
- Its bias rate is `k/(c + h·k)`. That is about 10.2 /s at the law's `c'/k'` and a 5.2 ms substep,
  whatever the piece's mass.
- So a point `d` deep asks for a separating speed near `10.2·d`: about 3.7 m/s at the 0.36 m
  depths from the droop envelope that the run's p95 implies (0.19 m past the rest face plus about
  the 0.17 m margin under a road wheel).
- On main, depth was counted from the rest face (p95 0.21 to 0.24 m), so the same piece asked
  about 0.6 of that.
- On a light piece the constraint is nearly rigid at that target: its mass scale is 0.8 to 0.9
  for 4 kg under one station's law. A piece squeezed against the ground or other pieces can then
  leave sideways faster still.
- What is missing may be the fact that the belt's damper acts on the hull, not on the piece. The
  law's `c'` is the suspension's, and the suspension is between the hull and the wheel. The piece
  meets a rigid shoe, and the piece's own escape speed has no damper term in it. A reading that
  would settle it: one piece under one pivoting station, with its exit speed against `k'/c'·d`
  and against the shoe's surface speed.

## 3. The counts

**Where they were taken, and why not on E3.** DESIGN 8 asks for counts per tank on a heap, and
the brief asks for E3's rubble drive, main against the lane, on three nudged trajectories.
- E3's instrument is the hold trace and census split of the E3 chain (`e23f0363f` to
  `4cca3f7cb`, "never merges"). It sits on the trial's pre-slice-1 tree: `src/net/hold_trace.rs`
  and `src/track/soft_run.rs` are paths that slice 1 moved and this slice rewrote.
- Porting that chain onto main and onto the lane, then driving six 600 s drives, is a lane of its
  own. DESIGN 8 also says E3's drive is not a ruler until #408.
- So I took the counts on the probe's heap instead. That world holds one tank and its heap, so a
  world count is that tank's count on a heap, plus the heap's own piece-piece pairs.
- **Before** is `901cc34ed` with `4cbee357d`'s probe, its one `Face::Ground | Face::Rim` arm
  written `Face::Rim(_)`. **After** is `4cbee357d`. Three nudged starts per case (seeds 0 to 2).
  MEASURED.
- The full tables are in `counts-table.md`. Means per step over the drive, then the range over
  the three starts:

| Count, per step | Pivot before | Pivot after | Straight before | Straight after | At rest on heap before | After |
|---|---|---|---|---|---|---|
| Broad-phase candidates | 657 [625–690] | 956 [915–986] | 631 [621–646] | 777 [771–783] | 14 [9–25] | 65 [12–114] |
| Pairs | 4,717 | 4,889 | 4,394 | 3,138 | 4,349 | 4,381 |
| Geometry queries (DERIVED: awake pairs − still non-touching + their queries) | 4,699 | 4,811 | 4,373 | 3,077 | 4,330 | 4,348 |
| Touching pairs | 1,608 | 1,666 | 1,545 | 1,131 | 1,594 | 1,663 |
| Contact constraints | 2,147 | 2,266 | 2,032 | 1,547 | 2,129 | 2,294 |
| The tank's run constraints | 52.0 | 39.1 | 25.7 | 24.4 | 53.3 | 36.2 |
| Awake pieces in the tank's island | 426 | 440 | 276 | 259 | 426 | 448 |

Creep and pull are in `counts-table.md`. Against DESIGN 8's row for slice 2:
- **"Narrow phase up near tanks on heaps."** Broad-phase candidates rise 16 % (creep), 23 %
  (straight), 35 % (pull) and 45 % (pivot) while driving. At rest they are 4.5 times main's, on a
  small base.
  - A single step's peak reached 17,052 and 17,100 on the lane's creep and straight, against main's
    1,638 and 2,778. That was one step per drive; I did not trace it.
- **"Run constraints near main's."** They are equal or below on every case: 39 against 52 on the
  pivot, 36 against 53 at rest. Admission drops the margin pairs, as the slice-2 probes found.
- **"Islands about as on the trial."** On this heap the tank's island is the whole awake heap on
  both: 440 to 448 against 426 on the house cases.
- **Fewer pairs on the straight.** Pairs and touching pairs fall 27 to 29 % on the straight and
  constraints 24 %; on the creep the three fall 12 to 19 %. The pieces are pushed twice as far (20.4 m summed against
  8.9), so the heap ends spread. That is an observation, not a saving claimed.

**The E3 recipe, for the orchestrator.**
1. Cherry-pick E3's instrument chain onto main and onto this lane. Port
   `4cca3f7cb`'s `src/track/soft_run.rs` and `src/track/stop_contacts.rs` hunks to
   `src/track/contact/`; on the lane, the run-pair census reads the hook's `admit` and needs no
   admit arm.
2. Run `.agents/scratch/slice2-probes-2026-12-05/run.sh` three times per binary. The workload is
   `scripts/aws/drive/e3-junction-shuttle.json` with `observe_s` 720. Use the literal trajectory
   and the `pp` and `pg` friction nudges, the same three as the probes.
3. Read the per-tank run pairs, the queried flag and the island as
   `.agents/scratch/slice2-probes-2026-12-05/probes.py` does.

## 4. Tests added and removed

Each added test names its invariant and who relies on it. Each was run red against its mutant
(MEASURED, `mutants.txt`). The mutants ran in two batches through `mutate.py`:
- batch 1: `margin_left` and `alone`.
- batch 2: `rim_travel`, `added_floor` and `added_len`.

Each red below is attributed to a batch by its failure message.

| Test | Invariant, who relies | Mutant, red |
|---|---|---|
| `forces::tests::a_station_bears_its_law_once_whatever_lies_under_it` | A station bears `k'·len·max(g, d)` once whether fixed matter, a loose piece or both lie under it; #354 | Shares added, not partitioned (`added_floor` + `added_len`): "applied 20000 N + solved 11999.999 N against 19999.998 N" |
| `forces::tests::solved_shares_are_continuous_as_claim_depths_cross` | Claims share the solved load by depth, summing to the law, continuous as depths cross; the solver, for a stable heap | `alone` (each claim takes the load over its own depth): "claims 0.0399 and 0.04 m share [15960, 16000] N of the station's 16000 N" |
| `track_scorecard::a_run_point_bears_where_admit_says_in_the_hook_and_the_law` | A kept point's `penetration + rest` is its depth from the droop envelope on a ground-facing face, and its overlap on the upper run and on a cap. Its law's rest is the margin on the first and zero on the others; Settle and the solver | `margin_left`: "a Ground point holds 0.0873 m and rests at 0.1726 m against its depth 0.0873 m"; `rim_travel`: "a Rim point holds 0.2231 m and rests at 0 m against its depth 0.0506 m" |
| `track_scorecard::a_short_slab_lifts_the_hull_alike_loose_and_fixed` | One-station slabs under both belts, loose and fixed: the fixed one lifts the hull by more than the loose slab's sink, and the two lifts differ by less than it (the solver's own contact under the loose slab, read from its contacts); 6.2's range | Both batches: loose lift 32.5 mm (batch 1) and 29.3 mm (batch 2) against fixed 6.1 mm |
| `tests::avian_step_instants::a_wake_by_a_contact_status_change_lands_in_that_steps_solver` (and the other wake tripwires' `BeltStep` reading now also asks that the resting pair be awake) | A pair Avian's own status change wakes at the solver's start is awake at `BeltStep` and solved in that step. Settle reads the run's manifolds there and skips a pair still asleep, and a skipped pair the solver prepares panics | The solver-start drain removed, so the changes drain at the next step's start: "left: Some(5) right: Some(4)" |

**Mutants 6.2 names that I could not write, and what is uncovered.**
- "Deepest takes all" cannot be written against the join. `StationLaw` carries one stiffness per
  station, so every claim on it bears its own depth at that stiffness. A rank-based split would
  live in `run_laws`, and none exists to break.
- The cap's law, one station's `k'` along the normal at rest zero, has no test of its stiffness.
  Test c holds only its rest and depth.
- The join's order independence holds by construction: it sorts claims by value, and the old
  `permuting_points_or_manifolds_changes_nothing` went with `RunContacts`. A mutant that dropped
  the sort would go unseen.

**Removed, each with where its invariant went.**

| Test | Invariant | Now |
|---|---|---|
| `soft_run::a_piece_split_in_two_carries_what_the_whole_carries` | A link's law adds up once over its manifolds | Test a (6.2: "its invariant is the first test above") |
| `soft_run::permuting_points_or_manifolds_changes_nothing` | `RunContacts` sums independent of arrival order | Gone with `RunContacts`; the join sorts by value (above) |
| `soft_run::the_edge_ending_at_the_seam_reads_as_any_other_edge` | Arc binning at the outline's seam | Gone with the arcs; points bin to the nearest station face |
| `soft_run::a_cap_contact_carries_one_links_law_outside_the_links` | The cap's law and its separation from the rim's budget | The cap's stiffness is untested (above) |
| `soft_run::a_pair_woken_at_the_solvers_start_takes_its_law` | A pair woken at the solver's start has its law in that step | The new tripwire, plus `prepare_belt_surfaces`'s panic in every build |
| `soft_run::handing_a_law_over_leaves_the_manifold_it_was_read_from` | The hand-over changes no point; an out-of-overlap manifold takes the zero law, never none | No hand-over exists. The hook drops non-bearing points and empty manifolds, and a pair left with none returns `false` |
| `bump_stop::tests::a_pivoting_track_shoves_a_piece_without_throwing_it_or_touching_terrain` | A pivot shoves a piece without throwing it; a run never pairs with terrain | Terrain: `soft_run::tests::a_run_meets_loose_pieces_and_nothing_else`. Throwing: `track_scorecard::a_pivoting_belt_shoves_a_piece_at_about_its_own_speed`, **committed red** (section 10) |
| `track_scorecard::every_stretch_of_a_run_on_loose_pieces_carries_the_running_gears_law_once` | A slab cut any way carries the run's law once | Tests a and d |

No test pinned the rest-face datum apart from these.

## 5. Carried code (DESIGN 6.1's table, updated)

| Piece | Where | Deleted by |
|---|---|---|
| Read's wake of a sleeping dynamic support; Settle's held opposite force; the waking call for a late-woken tank | `track/contact.rs` | slice 3 |
| ~~`soft_run`'s own law (`read_runs`, `write_runs`, `RunContacts`)~~ | — | deleted here (`354d35190`) |
| The sandbox's `TrackGear` publication | `track_sandbox/mod.rs` | slice 5 |
| The core taking the gear's `ForceParams`: `SupportLaw` is deleted here, so the pair is now one | `track/contact/` | slice 5 |
| `TrackContacts`, `TrackGripEffect`, `LastPass::at_rest`, written by Settle and Close | `track/sim.rs` | slice 4 |
| The cap's `StandIn` law (one station's `k'` along its normal, outside the stations' budget) | `track/contact/soft_run.rs`, `contact.rs::run_laws` | no slice names it; it predates the plan |

## 6. Lines

Against 6.2's estimate of about +520 / −750. MEASURED with `split_lines.py`. A line inside a
file's test module, or in a test file, counts as a test; prose is the `.md` files. The report and
its files are not counted.

| Change | Code | Tests | Prose |
|---|---|---|---|
| The law (`354d35190`) | +686 / −545 | +390 / −844 | — |
| The lane on main, probe gone (`7be3b6c2b`..`13b841634`) | +691 / −553 | +439 / −848 | +86 / −78 |

Code adds about 170 more lines than the estimate and removes about 200 fewer.
- `forces.rs` takes +307. To re-read a station's applied patches at the claim's floor, it keeps
  each station's `Footprint`, splits `bear_column` out of `collect_bearings`, and threads a floor
  through `patches` and `world_contact::convex` (+22 there). `join`, `Station`, `SolvedClaim` and
  `StationLaw` are about 110 of the 307.
- `contact.rs` takes +223: `admit`, `rest`, `run_laws`, the commit into `Laws`, and the module
  doc's RUNS section.
- `soft_run.rs` keeps its shape and face reading (−412 code, not the whole file).

Tests net −409: the old `RunContacts` suite goes, and four tests and a tripwire come.

## 7. Backlog

- **Narrowed:** `driving-22`. It had named `src/track/contact/soft_run.rs` and the rest-face run.
  It now names only the hall junction drive, with the reading to take if the hull still
  high-centres.
- **Closed:** none.
- **Met:** none. No other row names a file this lane edits (MEASURED, `grep` of the file column
  over the lane's file list).

## 8. Decisions where the design was silent

1. `rest` is the margin on ground-facing rim faces only. The upper run and the caps rest at zero
   with their true overlap, so free travel is credited where the sampled support credits it.
2. The join is its own step, `SideReading::join(&claims, …) -> Vec<StationLaw>`, before `settle`.
   6.2 has `settle` take `&[SolvedClaim]`. Kept apart, a station with no claim is untouched, and
   `settle` stays as slice 1 cut it.
3. `forces::SupportLaw` is deleted. Its readers take the gear's `ForceParams`, one owner of
   `k'`/`c'`.
4. A cap manifold carries one station's law (`k'` × the station pitch), where it carried one
   link's (`k'` × the shoe pitch). The join has no link: a rim piece alone on one station bears
   that station's law, and the cap's `StandIn` is defined as the rim's own. On the fixture this
   about doubles the cap's stiffness (97 links against 48 stations, DERIVED). It is a moved
   number, unpriced.
5. The margin stays out of `bound_corners` and `contact_radius`: those read the run's own
   outline.
6. Ties at `g = d_top` go to the applied side (6.2 step 1). `solved = (len − applied).max(0)`
   clamps rounding only, stated beside it.
7. `run_laws` skips sleeping edges. The new tripwire holds the instant that makes that safe.
8. Settle iterates the runs a tank hangs (`iter_many(…).matched()`) rather than expecting two.
   `track::sim`'s fixture tanks hang none. A game tank's missing run manifold law still panics
   in `prepare_belt_surfaces`.
9. `admit` returns the penetration and keeps a point only where `penetration + rest > 0`, the
   solver's own test (`ContactCompliance::bears`). Without that, a point whose
   `(depth − rest) + rest` rounds to zero would divide zero by zero in its stiffness.
10. Test d's allowance is the loose slab's own sink, read from the solver's contacts under it.
    6.2 names "the solver's own contact tolerance" as the allowance. The narrow phase's
    `contact_tolerance` (0.02 m, `net/physics.rs`) is larger than both lifts, so it would pass a
    mutant with no lift; the sink is what the solver did.
11. The probe skips a fixed-heap arm, and so cannot price the ride against fixed rubble
    (section 1).
12. The counts were taken on the probe's heap, not E3's (section 3).
13. The probe is deleted after its runs. `4cbee357d` restores it in one `git checkout`. Its
    readings are in this report; an on-demand instrument left in the tree is code written to be
    revisited.

## 9. Findings, not fixed

- **Pieces thrown by a pivoting tank's runs** (section 2, diagnosed in section 10). This is the
  one to judge before the owner drives it.
- **The slice-1 wake tripwires cannot see their own mutant.** Fixed in `d46840269`; each test is
  now red against its mutant (section 10).
  - `a_wake_queued_at_the_read_anchor…` and `a_wake_the_collision_hook_queues…` name "the
    command applied after `PrepareSolverBodies`" as their mutant. A body woken there is given a
    solver body index at once, by Avian's `Remove<Sleeping>` observer, so the `BeltStep` reading
    of "holds a solver body" passes. The body's data was never prepared that step.
  - MEASURED on the status-change path: the solver-start drain moved to after
    `PrepareSolverBodies` left all five tripwires green.
  - DERIVED for the other two, which share the observer.
  - A reading that tells a prepared solver body from a bare index would close it.
- **The solver under-delivers the law on a loose slab.** The loose slab carried 87,565 N against
  the fixed one's 56,838 N yet lifted the hull less. At the points' narrow-phase depths the solver
  delivers about three quarters of the law's force (MEASURED once; in TC "Partial coverage").
- **A one-step broad-phase spike of about 17,000 candidates** on the lane's creep and straight,
  against main's peaks of 1,638 and 2,778 (section 3). Not traced.
- The server check's two dead-code warnings name fields in `src/tank/model.rs`. The lane touches
  neither that file nor any reader of those fields, so they are main's.

## 10. The thrown pieces, diagnosed

These readings are about the game's track model only. The files are in the report folder's
`throw/`.

**The cause is the solver's rigid contact under the piece, not a term of the run's law.**
- A station's law puts its full load through a light piece onto the ground. That load is 300 to
  575 times the piece's weight.
- Avian holds that ground contact as a soft constraint at 48 Hz of the piece's own effective mass,
  so a light piece sinks deeper than its own height.
- When the piece's top passes the station's ground reading, the join hands the run the zero law,
  as the design says it should.
- The solver's ground contact then releases what it held. One store is the impulse it carried
  against the law, warm started into a step with no law to oppose it. The other is the overlap of
  a piece 7 to 20 cm into the ground. The run does no work on the piece in that step.
- By the brief's rule 3 I add no fix for this. One defect of our own fed the same step, and
  `60ddf1a5b` fixes it.

### The fixture and the instrument

- **The throw probe** (`throw/throw_probe.rs`) runs on demand and was never committed. To run it,
  copy it to `src/headless_test/track_scorecard/` and add `mod throw_probe;`.
- It uses the shipped plugin on flat ground. The tank rests, a piece is laid under the right run's
  ground station nearest the hull's middle, and the tank settles on it for 2 s and then pivots for
  8 s. The belts run at 0.236 m/s.
- **The pieces** are of the fixture substance:
  - small: 0.10 × 0.05 × 0.20 m, 1.85 kg;
  - brick: 0.12 × 0.07 × 0.25 m, 3.87 kg;
  - block: 0.20 × 0.12 × 0.25 m, 11.1 kg.

  There are also edge and beside cases.
- **Per step**, for each pair on the piece, it logs:
  - the work done on the piece and on the shoe;
  - for each run point, its law (`k`, `c`), its depth, the spring force `k·d` and the damper force
    `c·closing`;
  - `closing`, the normal velocity between the run's collider (on the hull body) and the piece;
  - the impulse the solver applied;
  - the piece's kinetic energy.
- **Per substep**, on the steps `THROW_DETAIL` names, it logs the piece's velocity after the warm
  start and after the solve. It also logs every constraint on the piece: its accumulated normal
  impulse per point, effective mass and separation, and a compliant point's bias and mass scale.
- The raw logs are 1 to 10 MB a run and are not kept. The folder holds what the readers made of
  them:
  - `peaks.txt`, `trace-before.txt`, `trace-after.txt`, `steps.txt` and `substeps.txt`;
  - the readers themselves, `throw_trace.py`, `throw_steps.py` and `throw_subs.py`.

### Evidence (MEASURED unless marked)

**The step the belt's work cannot account for** is the release step: the piece's first step under
the zero law.

| | Brick, before `60ddf1a5b` (t151) | Brick, after (t221) | Small, both (t163) |
|---|---|---|---|
| Kinetic energy gained in the step (J) | +50.1 | +29.3 | +29.4 |
| Work by the run on the piece (J) | 0 | 0 | 0 |
| Work by the ground on the piece (J) | +50.0 | +30.2 | +32.9 |
| Speed leaving the step (m/s) | 4.49 | 3.42 | 5.35 |
| Spin leaving the step (rad/s) | 33.6 | 35.1 | 39.3 |

**The steps before the release.** The brick after the fix, at t219 and t220 (`steps.txt`):
- The run's law is 27,106 to 36,142 N/m per point, at depths of 0.12 to 0.19 m from the droop
  envelope.
- Per point, the spring force is 3.2 to 7.0 kN. The damper force is −0.14 to −1.9 kN and opposes
  the motion, at `closing` −0.06 to −0.75 m/s between the hull and the piece.
- The ground carries 64.7 N·s a substep, which is 12.4 kN on a 3.87 kg brick. Its points are 9 to
  18 cm deep, and the brick's top is 1.2 mm below the ground.
- Each step, the run does +68 to +70 J on the brick and the ground −68 to −70 J. The brick's
  kinetic energy moves by less than 0.3 J.
- The small piece before its release is the same: the ground carries 54.4 N·s a substep, 575
  times its weight, and its points are 9 to 20 cm deep.

**The release step, substep by substep** (`substeps.txt`):
- The brick after the fix, at t221:
  - The run's four points carry no impulse in any substep.
  - The ground's warm start applies the 35.7 N·s its two re-matched points carried. That moves
    the brick to +9.08 m/s upward, spinning at 342 rad/s, before any solve.
  - The ground's solve takes back only part of it: the brick is at +8.01 m/s after substep 0 and
    3.57 m/s after substep 1.
  - It cannot take back the rest. The brick's points are still 7 to 15 cm into the ground, and
    their bias asks them to separate.
- The small piece at t163 is the same: the ground's warm start of 30.5 N·s on 1.85 kg gives it
  +16.4 m/s, and it leaves at 5.35 m/s.

**The candidate terms, one by one.**
- **The damper on the wrong bodies.** Not the cause.
  - The damper reads the normal velocity between the hull body and the piece, as the run's law
    states.
  - In the release step it is zero, because the law is zero.
  - Before the release, it opposes the motion: under a tenth of the spring at four of the seven
    points, and at most 0.6 of it.
- **The claim's depth.** Not the cause. The claim's depth from the droop envelope is the station's
  ground depth plus the piece's top above the ground. The law it gives is the station's share of
  the weight, 11 to 12 kN, as the design states (6.2: a station bears its law once).
- **The stiffness's effective mass against the piece's mass.** This is the cause, on the ground
  contact's side, not the law's.
  - The run's law is absolute. Per point it is solved at mass scale 0.92 to 0.97 and delivers
    `h·k·d` a substep.
  - The ground contact is Avian's rigid contact, softened by frequency: bias 14.0 /s and mass scale
    0.971 are 48 Hz at damping ratio 10.
  - So its stiffness is its effective mass times `ω²` (DERIVED): 55 to 76 kN/m a point for the
    brick (effective mass 0.59 to 0.84 kg) and 26 to 39 kN/m for the small piece (0.29 to 0.43 kg).
  - A load hundreds of times the piece's weight sinks the light pieces past their own height. The
    11 kg block is about three times stiffer and is not thrown (0.42 m/s).
- **The join's zero law.** The release happens there, but it reads the geometry correctly: on
  rigid ground a piece's top never passes the station's ground reading. Without the sink, the law
  would not end there.

**Two solver levers, tried as diagnostic arms, not as fixes** (before `60ddf1a5b`; peak speeds in
m/s, `peaks.txt`):

| Arm | Small | Brick | Block |
|---|---|---|---|
| Shipped (overlap solve speed 4 m/s, warm start 1) | 5.35 | 4.49 | 0.42 |
| Overlap solve speed 0.3 m/s | 4.46 | 2.96 | 2.48 |
| Warm start off | 26.6 | 3.78 | 1.30 |

Neither lever ends the throw; each moves it between the two stores, the warm-started impulse and
the overlap. Both stores are what a contact whose stiffness scales with a light piece's mass holds
under a station's load. A cap on either would be a tuned number standing in for the missing fact,
and the brief rules that out.

### The defect of our own, fixed (`60ddf1a5b`)

- A law of zero stiffness and damping was handed `INERT` coefficients but kept its point's
  accumulated impulse.
- So in the release step, the warm start applied the previous step's law, 88.3 N·s down on the
  brick, and the zero law's solve then took it back. The ground had already answered the
  −10.4 m/s the warm start gave. The brick left the first solve at +13.0 m/s and the step at
  4.49 m/s.
- Now a zero law's point starts cold, as a point its law does not bear already did. In the release
  step after the fix, the run's points carry nothing in any substep.
- This is a misplaced truth in the law's hand-over to the solver (`avian_ext::compliance`), not the
  throw's cause. With it fixed, the ground's own warm start and overlap still throw the brick, at
  3.42 m/s.
- The small piece's release at t163 is the same bit for bit before and after, at 5.35 m/s, so the
  zero law's warm start did not reach it there. I did not read whether the solve order or the
  points' matching kept it out.
- **Test:** `tests::avian_compliant_contact::a_zero_law_bears_nothing_warm_start_included`. It
  replaces the zero-effective-mass test, whose cleared cache it subsumes.
- **Mutant:** the zero law's point keeps its cached impulse. Red: the box leaves the step 2.7 cm
  higher, at 0.2 m/s (`seam-mutant.txt`).

### Before and after `60ddf1a5b`

The throw probe's peak piece speed (m/s) over the 10 s:

| Case | Before | After |
|---|---|---|
| Under, small | 5.35 (t163) | 5.35 (t163) |
| Under, brick | 4.49 (t151) | 3.42 (t221) |
| Under, block | 0.42 (t143) | 0.42 (t143) |
| Edge and beside cases, over the pivot | 0.20 to 0.21 | 0.20 to 0.21 |

After the fix, the small piece is thrown twice: at 5.35 m/s (t163) and again at 3.29 m/s (t221),
each time in its first step under the zero law (`trace-after.txt`).

**The 48-start probe after the fix.** The records are in `probe-fix.jsonl`, and
`probe-fix-table.txt` sets them against the "after" run (`python3 probe_table.py
probe-after.jsonl probe-fix.jsonl`). MEASURED, medians [quartiles].
- **Starts the fix changed:** 2 of 48 on the creep, 3 on the pull, 3 on the straight and 11 on the
  pivot. Every median moves by less than its quartile range.
- **Peak speed of pieces the tank bore on (m/s):**

  | Drive | Before | After |
  |---|---|---|
  | Pivot | 6.03 [4.55, 9.13] | 5.91 [4.55, 9.13] |
  | Straight | 7.23 | 7.23 |
  | Pull | 3.96 | 3.96 |
  | Creep | 5.10 | 5.10 |

- **So on the heap the throw stands as it was.** The heap's pieces lie on other pieces, not on the
  terrain the station reads.
  - There, a law ends when a claim leaves its station or stops being admitted, not when a piece's
    top passes the ground reading.
  - The store is the same: a station's load held in a light piece's rigid contacts at the piece's
    own mass. That its release throws the heap's pieces is DERIVED from the flat-ground trace; I
    did not trace a heap throw.

### The harder ride

- **The defect is not the ride's cause.** The straight's heave peak is 13.71 [11.19, 16.42] m/s²
  before the fix and 13.41 [11.19, 16.03] after (MEASURED).
- **The evidence does not tie the ride to the throw's cause either.**
  - *Per start, the hardest rides are not the hardest throws.* On the "after" run, the heave peak
    and the piece-speed peak do not correlate: Spearman's rank correlation over the 48 starts is
    −0.23 on the straight, 0.02 on the creep, −0.15 on the pull and 0.27 on the pivot (MEASURED;
    −0.34 on the straight before the slice). If thrown pieces drove the heave, the starts that
    throw hardest would ride hardest.
  - *The ride hardened on the straight alone,* the drive at 5 m/s: 2.72 to 13.71 m/s². The creep
    went from 1.36 to 1.48, the pull from 0.63 to 1.57 and the pivot from 0.60 to 1.19. Pieces
    are thrown on every drive.
  - *It follows speed,* as section 1's reading of the reach predicts. The belts climb pieces from
    the droop envelope as they climb ground, and the hull's rise peaks at 0.36 m against 0.15.
- **Section 11 takes the two readings this needed:** the same drive over the heap's pieces fixed,
  and a trace of the step where the heave peaks.

### The guard restored

`headless_test::track_scorecard::a_pivoting_belt_shoves_a_piece_at_about_its_own_speed` holds the
deleted test's invariant on a fixture that produces a law.
- **Fixture:** a brick under the right run's middle station. The tank settles on it for 2 s, then
  makes a neutral pivot for 8 s.
- **What it asserts:**
  - the run bears on the brick by a law;
  - the brick's peak speed over the pivot is at most three times the belt's, because several
    times is absurd;
  - the brick moves more than its own length, because no motion is absurd.
- **Its reading.** It is the throw probe's brick case and reads the same:
  - red on `340895a22`, at 4.493 m/s against the belt's 0.236 (`guard-before.txt`);
  - red after `60ddf1a5b`, at 3.424 m/s (`guard-after.txt`).
- **It is committed red** (`9d1be6922`).
  - It states what keeps the slice from landing, and it turns green with whatever settles the
    cause.
  - It is not `#[ignore]`d: a skipped test is a switch with no user.
  - The gates before it were otherwise green: fmt, clippy, the server check, 671 targeted tests
    and the tree guards, and the roll kick at 0.00273907 rad/s.

### The wake tripwires see their mutants (`d46840269`)

`tests::avian_step_instants` now reads two things more strictly:
- **At `BeltStep`**, it asks for a prepared solver body: a nonzero inverse mass. A body woken after
  `PrepareSolverBodies` holds the static placeholder's zero.
- **For "solved"**, it counts a constraint only at a nonzero effective mass. A body solved as
  static keeps only its warm start.

Each test was run red against its mutant (`mutant-*.txt`):

| Test | Mutant | Red |
|---|---|---|
| `a_wake_queued_at_the_read_anchor…` | `BeltRead` after `SolverSystems::PrepareSolverBodies` (`configure_instants`) | left `None`, right `Some(1)`. The old reading is green on the same mutant (`mutant-A-old.txt`) |
| `a_wake_the_collision_hook_queues…` | Avian's `prepare_solver_bodies` moved into `NarrowPhaseSystems::First`, so the hook's commands land after it | left `Some(2)`, right `Some(1)` |
| `a_wake_by_a_contact_status_change…` | The solver-start drain moved after `PrepareSolverBodies`, which had left all five green (section 9) | left `None`, right `Some(4)` |

The vendor mutants were reverted after their runs, and no commit changes `vendor/`.

### What would settle it (not done)

The missing fact is the piece's own support while a station bears on it. The build design never
states it, so the solver supplies it at the piece's mass. There are two directions, both larger
than one commit, and the choice is the owner's or the orchestrator's:
- **The solver's side:** contact softness that does not scale with a light body's mass under an
  absolute load. That is an engine question.
- **The law's side:** a stated law, in data, for a loose piece's support under a station: an
  absolute stiffness of the ground, or of the matter below the piece. The station's load path
  would then end in a material fact rather than in the solver's frequency.

Either should turn the guard green without a cap.

## 11. The harder ride, read

These readings are about the game's tank driving physics only, game state only. The files are in
the report folder's `ride/`.

**The heave belongs to the heap's shape, not to its loose pieces.**
- On the loose heap, in all 48 starts, the drive's heave peaks where the tank comes down off the
  heap's far edge. At that moment:
  - the hull's origin is within 1 m of the edge, coming down at 0.67 [0.53, 0.74] m/s;
  - the front of each run is on the ground and the rear is on the heap's last pieces.
- In that step the front bump stops meet the ground and end the descent. They are the largest
  solver source in 47 of the 48 starts.
- The loose pieces soften the ride rather than harden it. The same heap fixed was crossed with the
  hull's colliders off, so that the running gear could cross it:
  - the runs climb to 0.94 m against 0.35;
  - the hull falls with little support under it;
  - the stops land on fixed pieces at 1.3 m/s, for a heave of 40.6 m/s², three times the loose
    heap's.
- The light-piece sink and release does not make the peak:
  - in the peak step, the stops on the ground carry it;
  - in the median start, the runs' force on loose pieces falls step by step as the ground takes
    the front.

### The instrument

`7f2a823ff` holds it and `54dbe4689` deletes it, so the lane's tip carries none. It is the 48-start
probe of `354d35190`, run on the straight drive only, in four arms over the same 48 starts:
- **`straight`** is the probe's straight case. Its heave peak and crossing match `probe-fix.jsonl`'s
  straight case bit for bit on all 48 starts, so the instrument changes no physics.
- **`straight-fixed`** is the arm the brief asks for. After the heap settles, each piece's colliders
  are copied onto a static body on the terrain layer, with the same shape and pose, and the piece
  is disabled. The sampled support reads such a body as fixed matter (`track::contact::rubble`, "The
  boundary").
- **`straight-hull-off` and `straight-fixed-hull-off`** are the same two arms with the hull's
  colliders off: every collider of the tank on the vehicle layer other than its runs and stops
  (the hull and the turret). The tank's mass is authored, so it stays.
  - **My decision.** The fixed heap stops the hull at its near edge (below), so the briefed arm
    never reaches the far edge, where the loose heave peaks. The hull-off pair compares the running
    gear's ride over the same shape, fixed and loose.

Each start traces its heave peak, from eight steps before it to four after. The solver's upward
force on the hull is read two ways:
- **The last substep's impulse**, as the probe read it. It misses a contact that bore early in the
  step and let go, and at the fixed arm's peak it read nothing.
- **Half of Avian's `normal_impulse` summed over the step.** That sum adds each substep's
  accumulated impulse after both its solve and its relax pass.
  - The hull's momentum gives the exact sum: `m · heave + weight − the sampled support`.
  - Against it, this reading gives 0.86 [0.68, 1.03] of the exact sum on the loose heap and 1.00
    on the fixed arm's hull impact (`ride-counts.txt`).
  - The tables give both the exact sum and this reading by source.

### Reading 1: the same drive, loose and fixed

Medians [quartiles] over 48 starts, MEASURED. The full table is `ride-table.txt`; the per-start
lists are in `starts.txt`. The heap is 11.04 m long.

| | Loose | Fixed | Loose, hull off | Fixed, hull off |
|---|---|---|---|---|
| Starts that cross the heap | 48 | 0 | 48 | 48 |
| Heave peak (m/s²) | 13.41 [11.19, 16.03] | 12.54 [12.54, 12.55] | 9.73 [7.70, 12.88] | 40.59 [38.75, 43.73] |
| Heave rms (m/s²) | 1.77 | 0.86 | 1.82 | 3.82 |
| Hull rise max (m) | 0.35 | 0.23 | 0.34 | 0.94 [0.54, 1.00] |
| Pitch rate peak (deg/s) | 30.0 | 18.4 | 27.6 | 37.7 |
| Where the heave peaks: hull origin past the near edge (m) | 11.25 [11.16, 11.35] | −1.52 | 11.26 [10.24, 11.44] | 7.90 [7.51, 9.48] |
| Hull's vertical speed into the peak (m/s) | −0.67 | 0 | −0.46 | −1.29 |
| Largest solver source in the peak step (starts) | stops 47, runs 1 | hull 48 | stops 31, runs 17 | stops 48 |

- **Fixed, hull on: the tank never crosses.**
  - With its origin 1.5 m short of the heap's near edge, its hull meets a fixed piece. The solver
    carries 709 kN on the hull in that step, and the hull rides up onto the piece. After 25 s the
    tank has travelled 8.4 m in all.
  - That impact is the arm's peak, alike in every start. A static heap leaves the starts' 0.5 mm
    nudges nothing to amplify.
  - On the loose heap the hull meets the same pieces, and they move.
- **Fixed, hull off:**
  - The runs climb the pieces as they lie, to 0.94 m.
  - In the median start (`stations-straight-fixed-hull-off.txt`), the hull falls for four steps
    with a third of its weight or less under it, and reaches 1.56 m/s.
  - The stops then land on fixed pieces 7.5 m into the heap, carrying 2,185 kN in one step.
- **Loose, hull off against hull on:** the rise and the rms are the same.
  - The peak is lower, 9.73 against 13.41.
  - In 12 starts it falls mid-heap rather than at the far edge.
  - I did not trace why. At the loose peak with the hull on, the hull's contacts carry nothing.

### Reading 2: the loose heap's peak step

This is the start whose peak is the median: seed 4, at 13.40 m/s² in drive tick 191
(`stations-straight.txt`). MEASURED. The forces are upward on the hull, and the weight is 559 kN.

| Drive tick | Hull past the near edge (m) | vy (m/s) | Heave (m/s²) | Pitch rate (deg/s) | Support from the ground (kN) | Solver, exact (kN) | Solver by source, step reading (kN) |
|---|---|---|---|---|---|---|---|
| 183 | 10.21 | −0.915 | −4.10 | −26.3 | 0 | 325 | runs on loose pieces 325 |
| 184 | 10.34 | −1.054 | −4.46 | −28.2 | 0 | 305 | runs 305 |
| 185 | 10.48 | −1.170 | −3.69 | −29.3 | 67 | 282 | runs 282 |
| 186 | 10.61 | −1.213 | −1.38 | −29.4 | 195 | 285 | runs 267, stops on loose pieces 18 |
| 187 | 10.74 | −1.097 | +3.71 | −27.4 | 388 | 383 | runs 239, stops on pieces 122 |
| 188 | 10.88 | −0.867 | +7.37 | −23.9 | 506 | 473 | runs 233, stops on pieces 236 |
| 189 | 11.02 | −0.631 | +7.54 | −19.5 | 583 | 406 | runs 201, stops on pieces 200 |
| 190 | 11.17 | −0.418 | +6.82 | −15.0 | 626 | 321 | runs 197, stops on pieces 118 |
| **191** | 11.32 | +0.001 | **+13.40** | +0.7 | 636 | 687 | **stops on the ground 604**, runs 134, stops on pieces 24 |
| 192 | 11.48 | −0.003 | −0.11 | +3.8 | 450 | 103 | runs 100 |
| 193 | 11.64 | −0.012 | −0.29 | +6.6 | 447 | 96 | runs 94 |

- **Ticks 183 to 186.** The hull's origin is 0.4 to 0.8 m short of the far edge, and the tank
  pitches nose down at 26 to 29 deg/s.
  - The runs bear on loose pieces alone, 267 to 325 kN, about half the weight.
  - The hull comes down at up to 1.21 m/s.
- **Ticks 185 to 190.** The front stations reach the ground beyond the edge, and its support grows
  to 626 kN.
  - The front stops meet loose pieces, carrying 18 to 236 kN.
  - The descent slows to 0.42 m/s.
- **Tick 191, the peak.** The front stops reach the ground and carry 604 kN by the step reading;
  the exact solver sum is 687 kN. The descent ends within the step, with vy going from −0.418 to
  +0.001 m/s.
- **The stations at the peak:**
  - On the ground: the front 16 stations on the left and 10 on the right, 1 to 48 kN each and
    636 kN in all.
  - On loose pieces: the rear 3 on the left and 6 on the right. Their claims lie 0.004 to 0.355 m
    from the droop envelope, with law forces `k · depth` of 0.4 to 64.8 kN. The solver carries
    136 kN on them against the laws' 169 kN in all.
- **No release in these steps.** The runs' total force on loose pieces falls every step from
  tick 183 to the peak, by 4 to 63 kN a step: 325, 305, 282, 267, 239, 233, 201, 197, 134 kN. That
  is the front handing its load to the ground. I read the total, not each station step by step.

### What the heave's size follows

- **The peak is one step.** The stops end a 0.4 to 0.7 m/s descent within one 31.25 ms step, and
  the next step reads −0.1 m/s². The drive's rms is 1.77 m/s².
- **The descent is the drop off the far edge,** and it grows with how high the tank rides on the
  heap:
  - before the slice, the hull rode lower over the heap: a rise of 0.15 m and a heave of
    2.72 m/s² (section 10);
  - now they climb it from the droop envelope, as DESIGN 6.2 states: 0.35 m and 13.41 m/s²;
  - over a heap that does not yield at all: 0.94 m and 40.6 m/s².
- **So the harder ride is the slice's climb meeting the heap's far edge.** Whether 1.4 g for one
  step, at 18 km/h, off a heap of this height is believable is a judgment on the drop and the
  rigid stops. I leave that to the design pass, with these readings.

## 12. The light-piece support options, checked

These readings are about the game's tank driving physics only, game state only. The options are
the memo's (`light-piece-support-options-2026-12-05.md` on main). The files are in the report
folder's `support/`; numbers are MEASURED unless marked.

**Option 3 fails three of the brief's judges and is reverted (`801c42ff4`).**
- It stiffens a loaded contact only where the contact point carries its warm start. In the pivot
  the brick crosses the terrain's triangles, and half of its steps start with a cold ground point:
  Avian's soft contact under the station's whole load. The guard stays red, at 0.919 m/s against
  a bound of 0.708 (3.424 before).
- The house heap never falls asleep. After the 30 s settle, 462 pieces are awake at the drive;
  before, the heap was asleep after 13.1 s.
- Two of the reaction bound's rest tests turn red, so construction's bounded blocks move.
- Option 1, the check, gives the same guard reading, 0.901 m/s. The brick's throw falls with its
  sink, but the small piece's barely does.

### The memo's finding, checked against the vendored source

It stands (READ, `vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/`):
- `plugin.rs`, `update_contact_softness`: `hz = contact_frequency_factor · min(1/(2·dt), 0.25/h)`.
  At dt 31.25 ms and h 5.208 ms the step's bound, 16 Hz, is the smaller; the substeps' would be
  48 Hz. So contacts run at 1.5 × 16 = 24 Hz between dynamic bodies and at twice that, 48 Hz,
  against static and kinematic ones.
- `softness_parameters.rs`: a point's stiffness is its effective mass times `ω²`. A point carrying
  `n` times its effective mass's weight sinks `n·g/ω²`, and `g/ω²` is 0.108 mm at 48 Hz (DERIVED;
  option 3's guard reads 0.10781 mm for a box alone).
- `contact/mod.rs`, `ContactConstraint::generate`: a pair with a nonzero relative dominance takes
  the 48 Hz coefficients.
- The game sets no `SolverConfig` outside tests, so Avian's defaults hold: factor 1.5, damping
  ratio 10.

### Option 1, as a check (`3a50d4ec9`, reverted by `855934bdf`)

The contact frequency factor at 3 in `net::physics::extensions`, where the shipped physics
configuration lives: 48 Hz between dynamic bodies and 96 Hz against fixed matter. The throw probe
and the guard, against the tree before it (`throw-base.txt`, `throw-opt1.txt`, `guard-*.txt`):

| Case | Peak, before (m/s) | Peak, option 1 | Sink at rest, before (mm) | Option 1 | Sink in the pivot, before (mm) | Option 1 |
|---|---|---|---|---|---|---|
| under/small | 5.35 | 3.85 | 92.7 | 28.9 | 147.5 | 137.3 |
| under/brick | 3.42 | 0.90 | 57.9 | 15.6 | 138.3 | 83.7 |
| under/block | 0.42 | 0.48 | 0.6 | 0.1 | 111.7 | 46.4 |
| Guard: the brick, fastest (m/s) | 3.424 | 0.901 | | | | |

- The rest sinks fall 3.2 to 3.7 times. The memo's 4 times is the square of `ω` doubled (DERIVED).
- The brick's throw falls 3.8 times and the small piece's 1.4 times. At both peaks the run has no
  law points, as before: it is still the release.
- So the throw falls with the sink for the brick, and not below the guard's bound.

### Option 3, the candidate (`2fea3d93a`)

**As built.** A seam, `src/avian_ext/load_softness.rs`, with no fork code:
- After Avian prepares the step's constraints and after `compliance::apply_laws`, each rigid point
  takes the larger of its effective mass and the mass whose weight it carried last step: its
  warm start over `h·|g|`. It then takes Avian's own coefficients at that mass, so a loaded point
  sinks `g/ω²` whatever it carries.
- The bias, the overlap cap and the rigid relax stay Avian's. A point whose own mass is the larger
  keeps Avian's coefficients bit for bit.
- It adds no number. `g` is read from `Gravity`; `ω`, `ζ` and `h` are Avian's and the step's.
- Its guard, `a_loaded_contact_sinks_as_far_as_an_unloaded_one`: a 0.2 m box on a fixed slab, alone
  and under a box 100 times as dense. It reads 0.108 mm in both, and with the plugin line removed
  the loaded box sinks 58 mm.
- **My decisions.**
  - Under no gravity a carried load has no weight, so a loaded point takes the rigid limit, `x`
    infinite.
  - `reaction_bound::locate` is ordered after the pass. The schedule's ambiguity check refuses
    two unordered writers of the constraint graph.
  - The seam is named in the fork's `OVERMATCH_PATCH.md` as game-side. `avian_ext/mod.rs` says each
    seam is named there, and an entry there is a document, not fork code.

**The throw probe and the guard** (`throw-opt3.txt`, `guard-opt3.txt`):

| Case | Peak, before (m/s) | Option 3 | Sink, steps 0 to 3, before (mm) | Option 3 | Sink at rest, max, before (mm) | Option 3 | Sink in the pivot, max, before (mm) | Option 3 |
|---|---|---|---|---|---|---|---|---|
| under/small | 5.35 | 3.06 | 0, 8.8, 16.9, 27.9 | 0, 8.8, 9.9, 10.5 | 92.7 | 10.5 | 147.5 | 149.6 |
| under/brick | 3.42 | 0.92 | 0, 6.3, 11.1, 16.4 | 0, 6.3, 6.5, 5.6 | 57.9 | 6.5 | 138.3 | 115.7 |
| under/block | 0.42 | 0.23 | 0, 0.1, 0.3, 0.3 | 0, 0.1, 0.3, 0.3 | 0.6 | 0.6 | 111.7 | 12.7 |
| outer-edge/small | 1.09 | 1.40 | 0, 31.6, 60.3, 67.1 | 0, 31.6, 38.8, 11.6 | 67.1 | 38.8 | | |
| inner-edge/small | 1.08 | 1.14 | 0, 35.0, 59.6, 54.1 | 0, 35.0, 45.8, 24.2 | 75.6 | 45.8 | | |
| Guard: the brick, fastest (m/s) | 3.424 | 0.919 | | | | | | |

- **At rest the sink goes.** The brick's first step under the station sinks 6.3 mm, the same as
  before: no warm start has carried the load yet. From the next step the contact is stiff, and
  the brick rises back to 0.2 mm by step 14, at about 9 /s against the memo's 14 /s (DERIVED).
- **In the pivot it stays.** The substep detail of the brick over its 320 steps
  (`brick-cold-points.txt`; each step in `brick-steps-*.txt`):

  | The brick in the pivot | Before | Option 3 |
  |---|---|---|
  | Steps read | 192 | 255 |
  | Starting with a cold ground point | 152 | 135 |
  | Starting with every ground point cold | 31 | 7 |
  | Sink a step starts with, steps with a cold ground point (mm) | 77.9 [45.3, 96.4], max 138 | 16.5 [2.66, 68.6], max 116 |
  | The same, steps without (mm) | 31.4 [0.18, 67.2], max 115 | 2.5 [0.62, 6.82], max 92 |
  | Sink added in a step with every ground point cold (mm) | 0.0 [−0.4, 5.8], max 64.6 | 19.6 [11.3, 38.7], max 47.8 |
  | Speed the first substep's warm start adds (m/s) | 4.36 [0.03, 9.59], max 28.8 | 0.53 [0.006, 9.03], max 36.1 |
  | Steps ending above 0.5 m/s, and of them with a cold ground point | 15, 12 | 2, 2 |

  - Before, the brick ends clear of the run and is asleep from step 256, so 64 fewer steps are
    read.
  - A cold point is a contact point with no warm start. The brick, pressed and turned, crosses
    into new heightfield triangles. A point on a new triangle has a new feature id, and a pair of
    more than four manifolds is not matched at all (`solid_ground`'s module doc). Such a point is
    Avian's soft contact at the brick's own mass for that step, under the station's whole load.
  - With option 3, a step whose support is wholly cold sinks the brick about 20 mm. Deep sinks and
    cold points also go together the other way: a piece sunk deeper lies over more triangles, and
    so meets new ones. I did not separate the two.
- **The guard's peak is such a step.** The probe's brick peaks at the guard's 0.919 m/s, in step
  294 (`brick-peak-opt3.txt`). In that step one ground point and one run point start cold. The
  other three of each carry their warm starts, and the run's law bears on all four run points.
  - The first substep's warm start alone lifts the brick to 8.9 m/s and spins it at 366 rad/s:
    the warm starts of points that are no longer opposed.
  - The solve leaves 0.92 m/s.
  - So the brick's throw is not a release at a law's end. It comes from a partly cold contact set
    whose warm starts no longer balance.
- **The small piece's peak is the release of section 10** (`small-peak-opt3.txt`,
  `small-steps-opt3.txt`). In step 303 its run law falls to 26 N/m, against 27 kN/m the step
  before, with the piece 78 mm into the ground after steps that mostly started with cold ground
  points. The ground does +13.4 J on it in that step, and it leaves at 3.06 m/s.

**The 48-start probe** (`probe-support-*.jsonl`; `probe-table.txt` from `probe_table.py`,
`support-table.txt` from `support_read.py`):

Medians [quartiles] over 48 starts per case, before and with option 3, MEASURED:

| | Pivot, before | Pivot, option 3 | Straight, before | Straight, option 3 |
|---|---|---|---|---|
| Heap asleep after the house falls (s); pieces awake at the drive | 13.1; 0 | never in 30 s; 462 | (the same heap) | |
| Drive: piece speed peak (m/s) | 5.91 [4.55, 9.13] | 5.34 [3.75, 7.53] | 7.23 [6.58, 8.70] | 10.52 [8.81, 14.14] |
| Drive: awake peak (pieces) | 457 [453, 459] | 506 [503, 510] | 453 [451, 454] | 509 [506, 511] |
| Drive: pieces pushed, sum (m) | 42.7 | 59.4 | 20.3 | 30.4 |
| Drive: heave peak (m/s²) | 1.21 | 1.41 | 13.41 [11.19, 16.03] | 7.53 [6.29, 8.38] |
| Drive: hull rise max (m) | 0.133 | 0.171 | 0.354 | 0.349 |
| Prepared points a step, mean | 7,910 | 8,100 | 5,380 | 7,590 |
| Of them rewritten by the pass, mean (peak) | 0 | 1,290 (1,530) | 0 | 957 (1,270) |
| Fastest piece's step over the start (m/s) | 8.8 [6.8, 10.8] | 10.8 [8.8, 12.5] | 7.2 [6.6, 8.7] | 10.5 [8.8, 14.1] |
| Its run law bears: loaded / release / none | 35 / 0 / 13 | 47 / 1 / 0 | 38 / 0 / 10 | 48 / 0 / 0 |
| It leaves down / sideways / up | 27 / 13 / 8 | 21 / 6 / 21 | 33 / 10 / 5 | 24 / 3 / 21 |

- **The heap never settles.** Every start begins awake, so the drive wakes more pieces, pushes them
  further and prepares more points. I did not trace why it stays awake.
- **The pivot's pieces are a little slower and the straight's faster.** Neither is within a few
  belt speeds. The straight's heave peak falls from 13.4 to 7.5 m/s², on a heap that is awake when
  the tank arrives.
- **With option 3 the fastest pieces leave upward far more often:** in 42 starts of 96, against 13.
  I did not trace why.

**Construction's bounded blocks** (`tests-on-off.txt`). Construction's, debris', the Avian seams'
and `contact_transfer`'s tests, 496 in all, with `--nocapture` on one thread, with the seam and
with its plugin line removed. Two tests turn red with the seam. No other test's result or printed
reading differs; one panic line names another thread.
- `tests::avian_reaction_bound::a_body_at_rest_or_held_still_does_no_work`. A 2 kg box under a 2 t
  one spends its 100 J budget on the slab by step 12 of the settling second, so `reached` is
  `Some(12)`; without the seam the budget is never reached.
- `construction::breakage::bounded::tests::a_body_pushed_out_held_or_resting_does_no_work`. A 1 t
  box is held on the leaf by 5 kN. The fixture has no gravity, so the seam makes its points rigid.
  The cells take 0.0043 J over 6 s, past the rounding allowance (the mutant charges 2,344 J).
  The test stops there, so its case under gravity along the face is not read.
- My zero-gravity decision turned the second one red. Leaving such points to Avian would not have
  saved the first, which runs under gravity.

**The pass's cost, counted.** It visits every prepared point once a step, reading no bodies. It
rewrites 1,290 of 8,100 a step in the pivot and 957 of 7,590 in the straight (means; table above).
Avian passes over each point about 21 times a step (the memo, DERIVED from
`dynamics/solver/schedule.rs`), so the pass adds about one point pass in 22. The larger cost is the
heap it keeps awake: the straight drive prepares 7,590 points a step against 5,380, 41 % more.

### The memo's checks, answered

- **(a) "Option 3 removes the sink, but the guard stays red."** Only the second half holds. The
  guard stays red, but the sink stays where ground points start cold, so the check cannot single
  out D10's store (#378).
  - The brick's throw, the guard's, follows a cold point while the run's law still bears.
  - The small piece's throw is D10's one-step law end. It entered that step 78 mm deep, after
    steps that mostly started with cold ground points (`small-steps-opt3.txt`).
  - So two stores remain, and the cold start feeds both.
- **(b) "A traced heap throw is a squeeze-out, not a release."** No, and not a release either. In
  the heap's 96 starts before option 3, the fastest piece's step is never a release. The run's law
  bears on it in 73, and it leaves downward in 60. Loaded and sideways, the squeeze-out's sign,
  happens in 4. The run presses a light piece down into what holds it, so stiffness is still the
  fact in question. `support-table.txt` has the counts by case.
- **(c) "Option 3 keeps heaps awake, or moves construction's bounded blocks."** Both: the heap never
  sleeps, and two rest tests of the reaction bound turn red.
- **(d) "The owner wants bricks pressed into soft ground."** The owner's question. Option 3 changes
  nothing there, since the terrain stays one rigid surface.

### The memo's residuals

- **(a) The one-step lag shows.**
  - At rest: the brick's first loaded step sinks 6.3 mm and the edge piece's 31.6 mm, the same as
    before. The edge piece's second step adds 7 mm more.
  - Its cold-start clause is the larger effect. In the pivot, 135 of the brick's 255 steps start
    with a cold ground point, and a step whose ground points are all cold sinks it about 20 mm.
  - The edge piece's peak rises from 1.09 to 1.40 m/s, at step 2.
- **(b) The warm-start store shows twice.**
  - At a law's one-step end: the small piece's peak, at 3.06 m/s.
  - At a partly cold contact set with the law still bearing: the brick's peak, the guard's 0.919
    m/s. Its first warm start alone reaches 8.9 m/s, the memo's "about 9 m/s".

### Decision

Option 3 is reverted (`801c42ff4`), and the instrument goes (`c555e9b8d`). The tree is
`4da427450`'s, so its gates hold; fmt and CI clippy are green on the tip.

Against the memo's own line for confirming option 3:
- ground sinks at rest under a millimetre: yes, 0.1 to 0.3 mm under a station at the rest's end,
  after the lag's first steps (6.5 to 10.5 mm);
- the guard green: no, 0.919 m/s;
- the heap's piece speeds within a few belt speeds: no, 5.3 and 10.5 m/s;
- awake pieces and constraints within main's quartiles: no, the heap never sleeps.

The readings point at a reference that does not ride on a point's own warm start. The memo's own
narrowing, if check (c) fires, is to the load a law puts on a body, which Settle knows before the
solve. That would reach a cold point under a station. It would leave heaps and construction
untouched, since no law bears there, and the heap's piece-on-piece chains would stay soft. D10's
store at a law's end would remain, smaller by whatever overlap the cold sinks no longer leave. I
have not built it, because the brief stops at the revert.

## 13. The throw against the piece's mass

These readings are about the game's tank driving physics only, game state only. They are the
premise audit's cheapest confirming probe (`slice2-premise-audit-2026-12-05.md` on main). The files
are in the report folder's `density/`, and every number is MEASURED.

**The throw falls with mass, but by a step, and not toward the block's 0.42 m/s.**
- At 1 and 2 times the brick's density, the station releases it as in section 10. It leaves at 3.1
  to 4.5 m/s in five of six runs, and at 0.88 m/s in the sixth.
- At 4 times, its pivot sink stops short of its own height of 70 mm, the law never ends under it,
  and the release goes. Its peak is about 1.0 m/s, still past the guard's bound of 0.708. It comes
  from the run shoving and tipping the brick under the law.
- What decides the release is the sink in the pivot against the piece's height. The sink falls
  with mass, but the release's speed barely does.
- So the probe confirms in kind: the release is the piece's mass against the station's load, since
  mass sets how far it sinks. It does not confirm a smooth fall toward 0.42, because the brick at
  4 times is heavier than the block (15.5 kg against 11.1) and still reaches 1.0 m/s, in another
  way.

### The instrument

`38f00a776` holds it and `0c667eaae` deletes it, so the lane's tip carries none. It is section
10's throw probe as `be94580ea` held it, with the solver as shipped and two env reads:
- `THROW_DENSITY` scales the piece's mass and inertia and keeps its shape.
- `THROW_NUDGE_MM` moves the piece's centre along world x and z.

Each run lays one piece under the middle station of the right run, rests 2 s and pivots 8 s.
**My decision:** "three 10 s runs each" became three nudged starts per mass, at 0 and ±0.5 mm,
because a local run repeats bit for bit. That makes twelve runs in all, including the small piece
at 2 times. The unnudged 1× run matches section 12's "before" bit for bit (3.42 m/s at step 221).

### Readings (`density-table.txt`, from `dens_read.py`)

| Run | Mass (kg) | Sink at rest, max (mm) | Sink in the pivot, max (mm) | Peak (m/s) | Throw step a release | Sink entering it (mm) | Ground work in it (J) | Run work (J) | Ground impulse in the release step (N·s) |
|---|---|---|---|---|---|---|---|---|---|
| brick 1×, 0 | 3.87 | 57.9 | 138.3 | 3.42 | yes | 98.6 | +30.2 | 0 | 14.40 |
| brick 1×, +0.5 mm | 3.87 | 59.0 | 132.6 | 4.53 | yes | 101.4 | +49.4 | 0 | 19.00 |
| brick 1×, −0.5 mm | 3.87 | 57.0 | 137.5 | 3.59 | yes | 89.3 | +31.3 | 0 | 14.47 |
| brick 2×, 0 | 7.75 | 28.7 | 131.4 | 3.58 | yes | 93.2 | +61.6 | 0 | 27.41 |
| brick 2×, +0.5 mm | 7.75 | 28.5 | 140.2 | 3.13 | yes | 92.9 | +53.0 | 0 | 24.21 |
| brick 2×, −0.5 mm | 7.75 | 28.9 | 144.9 | 0.88 | yes | 75.0 | +5.0 | 0 | 9.52 |
| brick 4×, 0 | 15.50 | 15.2 | 64.0 | 1.19 | no | 22.0 | −9.8 | +24.0 | 0.55 (step 271) |
| brick 4×, +0.5 mm | 15.50 | 15.0 | 69.4 | 1.02 | no | 45.2 | +50.6 | −40.8 | 4.64 (step 277) |
| brick 4×, −0.5 mm | 15.50 | 15.3 | 65.8 | 1.00 | no | 28.0 | −1.0 | +10.2 | 5.14 (step 276) |
| small 2×, 0 | 3.69 | 41.9 | 102.5 | 3.52 | yes | 76.9 | +31.2 | 0 | 13.85 |
| small 2×, +0.5 mm | 3.69 | 45.9 | 144.6 | 3.86 | yes | 93.0 | +36.3 | 0 | 15.19 |
| small 2×, −0.5 mm | 3.69 | 82.3 | 136.9 | 3.58 | yes | 79.2 | +30.1 | 0 | 14.28 |

- **The throw step** is the step, of the peak's and the two before it, that adds the most speed. A
  release is a step where the run's law bore on the piece the step before and bears nothing now.
  Where the throw step is not a release, the last column is the release nearest the peak.
- **The sink at rest** is the most over the 2 s rest. It halves with each doubling of mass: 57.9,
  28.7 and 15.2 mm. That is Avian's stiffness at the piece's own mass (section 12, DERIVED
  `n·g/ω²`). The sink is not steady over the rest: the unnudged 1× brick rises back to 0.1 mm by
  its end.
- **The release step's ground impulse** follows the mass at the same speed: 14.4 to 19.0 N·s at 1×,
  24.2 and 27.4 N·s at 2×. In the releases the run does no work and the ground gives back 30 to 62
  J, except in the 2× run that releases from 75 mm and leaves at 0.88 m/s.
- **The sink in the pivot** does not halve from 1× to 2×: 131 to 145 mm against 133 to 138. Both
  pass the brick's 70 mm, and every release enters at 75 to 101 mm. At 4× it reaches 64 to 69 mm
  and never passes it.
- **At 4×** the brick is shoved and tipped under the law (`throws.txt`). In one run it ends standing
  on its end, 0.27 m high. The run does the throw step's work in two runs. In the third the ground
  gives back 50.6 J while the run takes 40.8 J, with 405 N·s through the brick: the stored overlap
  returned with the law still bearing.
- **The small piece at 2×** (3.69 kg, 50 mm tall) throws like the brick at 1× (3.87 kg): 3.5 to
  3.9 m/s, with 13.9 to 15.2 N·s from the ground.

### For the audit's two questions

- **Does the throw fall with mass toward the block's 0.42 m/s?** It falls, from medians of 3.6 and
  3.1 m/s at 1× and 2× to 1.0 m/s at 4×. It does not reach 0.42, and the step between 2× and 4× is
  where the sink stops passing the piece's height, not a smooth fall.
- **What does the 2× run price for bigger pieces?** Doubling a lone brick's mass alone does not end
  its release: two of its three runs leave at 3.1 and 3.6 m/s. A piece is spared the release when
  its pivot sink stays short of its height. The block, 120 mm tall, sinks at most 111.7 mm
  (section 12's "before") and peaks at 0.42 m/s.

## Files

In `.agents/scratch/track-contact-slice-2-2026-12-05/`:
- `probe-before.jsonl`, `probe-after.jsonl`: the 48-start runs' records, one start a line.
- `counts-before.jsonl`, `counts-after.jsonl`: the counts runs' records.
- `probe-table.md`, `counts-table.md`: the full tables above.
- `probe_table.py`, `counts_table.py`, `pivot_detail.py`: the readers. Run
  `python3 probe_table.py probe-before.jsonl probe-after.jsonl`.
- `split_lines.py`: the line counts.
- `mutate.py`: the named mutants. `mutants.txt` holds every mutant run's failure lines, the two
  batches and the five tripwire variants.
- `probe-fix.jsonl`, `probe-fix-table.txt`: the 48-start run after `60ddf1a5b`, and its table
  against the "after" run.
- `throw/`: section 10's probe source, its readers and their outputs, and the guard's and
  mutants' failure lines.
- `ride/`: section 11's material, from the instrument at `7f2a823ff`:
  - `ride.jsonl`: the four arms' records, 48 starts each, reduced by `ride_reduce.py`. Stations
    are kept for the peak step and the step before it only, and floats to five significant
    digits.
  - Its readers, run from `ride/`:
    - `ride_table.py` gives `ride-table.txt`;
    - `ride_counts.py` gives `ride-counts.txt`;
    - `ride_trace.py` gives `starts.txt`;
    - `ride_stations.py` gives `stations-<arm>.txt`, each arm's median start step by step.
- `support/`: section 12's material, from the instrument at `be94580ea`. The raw throw logs are
  2 to 18 MB and are not kept; to rerun, check out the arm's commit and run the throw probe
  (`THROW_CASES`, `THROW_DETAIL` select cases and substep steps).
  - `throw-base.txt`, `throw-opt1.txt`, `throw-opt3.txt`: `throw_read.py`'s tables; `guard-*.txt`,
    the guard's lines.
  - `brick-cold-points.txt` (`warm_summary.py`); `brick-steps-*.txt` and `small-steps-opt3.txt`
    (`warm_kick.py`), each step's warm start and ground points; `brick-rest-opt3.txt`,
    `brick-peak-opt3.txt` and `small-peak-opt3.txt` (`throw_trace.py`).
  - `probe-support-base.jsonl`, `probe-support-opt3.jsonl`: the 48-start runs' records, read by
    `probe_table.py` (the folder above) into `probe-table.txt` and by `support_read.py` into
    `support-table.txt`.
  - `tests-on-off.txt` (`test_diff.py`): the construction tests' outputs that differ with the seam
    on and off.
- `density/`: section 13's material, from the instrument at `38f00a776`. The raw logs (2 MB a run)
  are not kept.
  - `density-table.txt`: `dens_read.py`'s two tables over the twelve runs.
  - `throws.txt`: each run's steps around its throw step, from `throw_trace.py`.
