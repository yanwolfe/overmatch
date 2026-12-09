# Wall release, design A: free it as it would have come free (2026-12-10)

Subject: the game's environment destruction model, game state only: how a masonry wall's cells come
free under a ram, and how the freed blocks first move. A paper design; nothing built or run. Code
read at `707f79232`. Labels: MEASURED (the report named), DERIVED (inputs named), READ (code or a
file), ASSUMED. The premise was given: a cell whose strength gives out partway through a step is a
free body from that instant. The 0.5 m bake is assumed; section 7 ends with what moves at 0.8 m. The
per-solve trace (`wall-release-trace-2026-12-10.md`) did not exist when this was written. The core
(part at the substep, answer as loose mass, re-price between substeps) was designed once before and
not built (`in-step-parting-design-2026-12-01.md`); section 7 says what that costs here.

## 1. The mechanism

Today a cell whose bonds give out in the middle of a step stops pushing back for the rest of it. The
tank drives on through the place where the cell still stands, and after the step the block appears
there at rest: inside the tank's nose and a millimetre from its standing neighbours. The solver's
first job is to tear that apart, and that is the launch. Here the cell becomes a free block at the
moment its bonds give out, inside the step. From then on the tank feels the block's weight instead
of nothing, and the game follows how far and how fast the tank shoves it for the rest of the step.
If it is shoved against cells standing squarely behind it, the push passes through it onto them in
the same step: they hold the tank or give, by the bond law the game already has. After the step the
block is created where and as the shove left it: against the nose, at the tank's speed or less. A
foot block is created as only its part above the ground; the rest stays in the soil.

## 2. The laws

No authored number is added: every quantity is construction data, solver state or a constant of form.

**L1. A spent block is a free mass** (Newton's second law; a block being pushed cannot leave faster
than the face that pushes it). Kept per budget, one body on one block: mass `m` (kg), the sum of
`Chunk::mass` over the cells freed so far (READ `fracture.rs`); velocity `v` (m/s, world); travel
`x` (m). At a point with unit normal `n` from the body into the block, inverse effective mass `K`
(1/kg, Avian's) and closing speed `c` (m/s) before the solve:
`Δp = (c − v·n) / (K + 1/m)`, the point's impulse this substep kept at or above zero, `v += Δp·n/m`.
No overlap bias, no restitution, nothing carried between substeps (the mass is no solver body, so
nothing may warm-start against it). `x += v·h` after each substep, `h` = 5.2 ms (READ `SIM_STEP`).
Each exchange brings the two toward one normal speed, so kinetic energy only falls (DERIVED,
inelastic exchange): `v·n ≤ c`, and a block leaves with at most `½·m·c²`. On a plate tilted `θ` the
rise is `c·cosθ·sinθ`: 0.38 of the ram's speed at the 25° of the spring report (DERIVED; 25° READ).

**L2. The push passes on** (Newton's third law through a loose rigid block; the bond law of
`fracture::bound`). "Behind" is the law's own: a joint the push closes more than it slides along
(`BEHIND`, cos 45°, DERIVED there, READ). Between substeps, for each budget freed in the substep
that ended, the freed plug is parted in the owner's state and the cells behind it are read:
- none: the mass stays free to the step's end (L1);
- standing cells the law moves: they are one block, priced along the budget's own pushes by
  `Standing::give_along`, as any pressed block is. The same points take its strength (N·s a step)
  and the least work its ways have left (J); the work they do is counted by the seam as today and
  goes to those cells' `Live::work`. While it holds, the freed mass rides the body (`v` is the
  points' closing speed). When it is spent it joins: `v ← v·m/(m + m′)`, momentum kept, and L1 goes
  on with the larger mass;
- the ground, a buried cell, or a foot block's soil (L4): the points answer rigidly, as that matter
  answers a body that presses it directly; the freed cells are born at rest where they stand.

**L3. Born as moved** (continuity of state). Each fragment of a freed plug is spawned at its standing
pose moved by `x`, with velocity `v` and no spin; a fragment holding cells of two masses takes their
mass-weighted mean. Cells freed only because they lost their support (`fracture::loose_groups`) are
born at rest in place, and fall. Nothing is written to the body after the step: it paid inside the
solve, so momentum is kept by construction. A block whose work is reached only by several bodies'
sum, no budget running out, parts after the step at rest, as today. **L4**, the foot: section 6.

| what stays coarse | size, and its job |
|---|---|
| L2's grain is the substep | one stage a substep; a backed mass moves at most `c·h` into the cells behind before they are priced, 0.034 m at 6.5 m/s (DERIVED). `Resolution` |
| a chain's end | when a step ends with cells still standing squarely behind a freed mass (end-on, a row over six cells), the mass is born up to the hull's travel in the step inside the next cell, 0.20 m at 6.5 m/s (DERIVED), and moving into it. Section 10, risk 1 |
| no spin, no friction on the free mass in its first step | a rigid free body was weighed and left out: ten floats a point, and an inertia for every priced block, parted or not. `Resolution` |
| a neighbour the push slides along (under 45°) is not pressed in the step | the block may be born up to cos 45° of `x` into it; the next step meets it with the block already moving (section 4). `Resolution` |
| matter with no joint to the block (another construction, an unbreakable element, a loose piece) | found by the next narrow phase, as today |
| preload | read at the step's start; cells parted inside the step refresh it at the next. `Resolution` |
| two bodies freeing one block in one step | each pays its inertia: the narrative's "Several bodies" residual, unchanged |
| a belt's plug | leaves at rest, as today: a belt's press has no solver point (`Point::Asked`). A residual of the belt law |

## 3. Where it lives

| piece | module | change |
|---|---|---|
| free mass | `src/avian_ext/reaction_bound.rs`, the one seam | `limit` gains the L1 branch for a spent budget; `deal` leaves its points unbounded and carries nothing over; the last `account` stops restitution on them. `Bounds::budget` takes the mass of the least-work way's plug; new `freed()` (budgets spent in the last substep), `stage()` (next strengths, work and mass for the same points), `hold()` (rigid), `carried()` (`v`, `x`) |
| pass-on | `src/construction/breakage/bounded.rs`, new `pass_on` | reads `freed()`, parts the plug, finds the cells behind, prices, calls `stage` or `hold` |
| behind | `src/construction/fracture/bound.rs` | `Standing::behind(plug, along)`: the first ring of `walk`, the same face test; a foot block's soil shuts a push into it |
| born as moved | `bounded.rs` `release`, `depart`; `breakage.rs` `Departure` | `cut` splits into `part` (boundary joints, fates, record) and the fragment and support pass; a departure carries `v` and `x`; `release` stays parallel by owner, committed in owner order |
| the foot | `breakage.rs` `Live::sited`, `freed_contact`, `launch` | section 6 |

Fork: no line. The hook hands the seam the part, both solver bodies, the closing speed and the
increment (READ `contact/mod.rs`); the seam keeps each point's normal beside its budget's cell. If
the build needs the normal passed in, that is one argument on the existing hook, at its seam.

Schedule (READ, the probe's fact map and `reaction_bound::plugin`): narrow phase, belts' Settle,
`bound_contacts`, constraint preparation, `locate`; then six times `account` → **`pass_on`** →
velocity integration → `deal` → warm start → biased solve → position integration → relax; then the
last `account`, restitution, the swept cut, writeback; then `FixedPostUpdate`: `release`, the
standing law, `SplitSet`. `pass_on` is a game system in `SubstepSchedule`, as `contact_transfer.rs`
and `track/sim.rs` have (READ). It is serial: it depends on the one `Bounds` store and a body's
shared `limit_scratch`, and returns at once when no budget was freed; its hosted price is owed (P5).

Deleted: "a spent budget answers nothing for the rest of the step" (`reaction_bound`'s module doc
and the `left ≤ 0` reading of `cap`); `depart`'s launch at rest for contact plugs; `cut` as one
function; the `Resolution` paragraph of `bounded.rs`'s module doc; `sim_tick.rs`'s pointer to F22;
the narrative's "What the tick decides" and its rules 5 and 6 on a block freed at rest and eased
apart; and playtest fork F22: no alternative is preserved (64 Hz stays rejected), so its five watch
items become kill lines (P6). `LOOSE_GAP_M` stays: it answers rounding at zero separation.

## 4. How it removes the launch

**Mechanism assumed** (DERIVED from `reaction_bound::limit`, READ; consistent with the probe's
`trace.txt`, MEASURED). When a solve stops a point, the work the limiter counts is
`does(found) = ½·found·c0`, `c0` the closing speed before the substep's forces. A block born at rest
has `c0 = 0` at every point, so a standing cell 1 mm off stops it at no counted work, its budget is
never spent, and it answers with its strength for the whole step: an anvil. (The earlier design
MEASURED the same squeeze: cells returning 92 to 325 kN·s against 468 to 16,458 kN·s of strength.)
In the traced start one standing point returned 42.2 kN·s and made 45.4 kJ at a normal 0.61 against
the hull's push, on a 2606 kg block whose whole momentum at the hull's 6.24 m/s is 16.3 kN·s
(DERIVED). The hull's points meanwhile close at 6.24 m/s, 0.10 to 0.11 m deep, and demand that speed
of the block inside one substep. The block leaves with what is left between the two, wedged between
the hull's face and standing faces: the probe's pinch, with its cause in the block's starting state.

| the pinch needs | what takes it away |
|---|---|
| a speed to make up | L1, L3: the block is born at `v ≤ c` along the hull's normals, so the hull's points start at no closing speed and ask for nothing |
| an overlap to push out | L3: it is born `x` ahead; no overlap bias, and the contact normals are surface normals, not the shortest way out of a deep overlap |
| an anvil squarely behind | L2: what stands inside the 45° cone was pressed in the step by the body's own points and work; at birth it is spent, or it is holding the body. Not so at a chain's end (risk 1) |
| an anvil at an angle | the block arrives moving, so `c0 > 0` and stopping it costs its kinetic energy along that normal: a cell with a way open is spent when that passes its work left, and then answers as mass. One with no way open deflects it to at most `c / sin 45°` = 1.41 c (DERIVED, a rigid wedge between faces over 45° apart), under the 2V ceiling |
| an answer that drops to nothing | L1: a spent budget falls to the block's inertia, so an impulse another contact gave against it is not left unbalanced |

**The reading that kills it.** The trace shows a block that starts a solve already moving with what
drives it (closing under a tenth of the ram's speed at the driver's points, `c0 > 0` at the standing
points) and still leaves over 2V; or the excess arrives outside the normal solves this design
changes: at a warm start, in restitution, or by the swept cut's pull on position. Then the starting
state is not the cause and no release design removes the launch; the missing truth is what a loose
block passes on between a heavy body and standing cells (backlog destruction-20).

**Readings that reshape it.** If the excess arrives in the solve after a standing budget is spent
and its held impulse is taken back, L1 carries the fix and L3's travel is tidiness. If it arrives in
the biased pass alone (the overlap), L3 suffices for the launch and L2 is judged on section 5 only.

## 5. The breach rate

Today contacts are made once a step and a freed block starts at rest, so the cells behind it are met
a step later: one generation a step at every rate, 41 to 56 cells by 1 s at 32 Hz against 110 to
119 at 128 Hz (MEASURED, READ F22). Here two things set it, neither of them the step:
- **The hull's own face** reaches a cell by travelling to it: 0.20 m a step at 6.5 m/s (DERIVED),
  under one 0.5 m cell, so at most one new generation a step up to pitch/dt = 16 m/s (DERIVED).
- **Through freed blocks** the push passes on inside the step (L2). Each stage holds at its strength
  `F`, stopping a body that cannot do its work, or gives after its work `W` and is then picked up
  at `m·c`. The breach runs as far as the body's force beats each stage's strength and its energy
  pays each stage's work and inertia; it ends at a stage that holds, a free face or the ground.

What still follows a clock: one stage a substep, so at most six cells, 3.0 m of wall squarely ahead,
a step (DERIVED); and the support check, run once after the step (READ fact map), so a cell that
lost its support starts to fall up to a step late, 4.8 mm of fall (DERIVED, ½·g·dt²).

The honest consequence: bonds are cheap at speed (a stage's give `W/F` is 0.2 to 5 mm, READ
narrative, against 34 mm of travel a substep; a mean wall cell's pickup is 0.95 kN·s of the hull's
370 kN·s, DERIVED from 145.5 kg, 6.5 m/s and 57.0 t, READ). An end-on ram loosens the row squarely
ahead at up to six cells a step and bulldozes it: the limit the present law tends to as its rate
rises (at 128 Hz 79 to 93 % of the first second's cells go by 0.125 s, MEASURED). If that reads as
absurd, the missing law is the shed's sideways share (its `StandIn`, κ = 1), not the release.

## 6. The wall's foot

Fact (MEASURED, the probe's census): the soil holds a chunk exactly when its centroid is under the
ground, so a chunk up to half in it is freed there: at 0.5 m, 1702 of the village's 14874 house
chunks (DERIVED, 3646 − 1944), 0.197 m deep at the median and 0.715 m at most; 21 in house_0026.

**L4. The soil keeps what is in it** (a body bedded in soil is gripped over what is bedded; a wall
breaks at the ground line). The centroid rule stays as the rule for what is held. For a chunk that
reaches under and is not held, `Live::sited` records, at spawn and from the map's `HeightGrid`, the
highest ground under its corners (ADR-0014: built at spawn, from data). Then:
- when it is freed its body is the part above that level: contact hull and mass are the chunk's cut
  at a horizontal plane there, set back `LOOSE_GAP_M` as a joint face is. The part below stays in
  the soil and makes no body;
- to the bond law the soil bears it: a push into the ground through it is shut, as it is for a
  buried chunk, and in L2 it is ground.

So no body starts with a corner under the terrain, and the lift the probe measured (up to 84 m/s
asked in a step at 0.5 m) has no source. A level cut on a 10 % grade loses a 5 cm wedge (DERIVED).

## 7. Cost

| added | per step |
|---|---|
| the L1 branch | no call: it runs in the limiter call a budgeted point already gets twice a substep; three floats a point of scratch |
| `pass_on` | six calls; nothing when no budget was freed. A backed stage costs one block's pricing, about three pushes (ASSUMED) at 9.2 to 9.5 µs a unit (READ `bounded.rs`, DERIVED there, said to overstate today's unit). With 7.0 to 20.0 cells freed a step in a ram's first 0.125 s (MEASURED), each taken as its own stage: at most 0.57 ms in those steps (DERIVED, 20 × 3 × 9.5 µs) |
| the foot | one hull cut per freed foot chunk: at most 21 over the whole collapse of house_0026 (MEASURED count) |

**The yield's own price.** The earlier design was not built on one term, "the destruction outcome
itself, not machinery": reaching the 128 Hz yield loosens more pieces sooner, 2.8 to 4.8 ms a
ramming tank on the 0.21 m bake (DERIVED there, READ narrative). This design pays that term at the
coarse bake's size. By 1 s the 0.5 m bake frees 52 to 109 cells at 32 Hz against 111 to 122 at
128 Hz (MEASURED, the probe): 2 to 70 more loose by 1 s, at most 3.6 to 4.1 ms a tick while every
one is awake and its own piece (DERIVED, 70 × 51 to 59 µs; that hosted price per awake piece is
31.25 ms over F22's 611 and 531 pieces at budget, READ, on the 0.21 m bake, ASSUMED to carry). The
house bounds it: one ram already drops 154 of its 201 chunks (MEASURED).

**What it removes** is in the solver, not in a walk: a block that is not thrown and sleeps a second
sooner saves 1.6 to 1.9 ms of server time (DERIVED, 32 ticks at the same price), and the hull stops
paying into blocks inside it (53 kJ a step in the 0.8 m end-on start, MEASURED). A collapse gets
cheaper only if that buys more sleep than the sooner yield costs: P5 measures it; no promise.

**At 0.8 m:** the hull crosses 0.25 of a cell a step, not 0.40, and meets one generation a step up
to 25.6 m/s; a chain reaches 4.8 m a step; a mean wall cell's pickup is 2.2 kN·s (343.4 kg, READ);
about half the releases per house (74 fallen against 154, MEASURED). The foot matters more: 1414
chunks reach under and are not held, 0.387 m at the median and 1.006 m at most. No law changes.

## 8. Tests

Each reads its steps, speeds and strengths from their owners; none pins a speed, count or time.

| test | invariant, and who relies on it | mutants |
|---|---|---|
| `a_spent_budgets_points_answer_as_its_mass` (seam) | a body that spends a budget loses, after it, exactly the momentum the freed mass gains, and the mass ends at the inelastic speed `M·c/(M + m)`; L3 | the branch returns nothing; returns the rigid impulse |
| `a_free_mass_never_leaves_faster_than_what_pushes_it` (seam), mass ratios 0.01 to 1,000 | `v·n ≤ c` at every solve and the pair's kinetic energy never rises; the 2V ceiling | the overlap bias kept; an impulse carried into the next substep |
| `a_staged_budget_is_bounded_by_the_stage_it_is_in` (seam) | after `stage` the points return at most the new strength and do at most the new work; L2 | the spent stage's bound kept; the joined mass dropped |
| `a_freed_block_is_born_against_its_spender_at_no_more_than_its_speed` (shipped plugin, headless) | at the first narrow phase after a release the block overlaps its spender by no more than one substep of their closing travel and does not close on it; the hull | born at rest; born in place |
| `a_release_keeps_momentum` (no gravity or friction, a leaf free behind) | the body's loss equals the blocks' gain plus what the bonds returned; every pressing body | the block given a velocity the body did not pay; a cell's mass counted in two free masses |
| `a_push_passes_through_a_freed_cell_in_the_same_step` | a body that can pay for two cells in line frees both in one step; one that can pay for the first alone is held at the second's strength and the first is not carried into it; section 5 | `pass_on` skipped; its work not counted |
| `matter_backed_by_the_ground_stops_what_pushes_it` | the body is stopped inside the step and the freed cell is born at rest in place; anything driven at the ground | the free branch taken for a ground-backed plug |
| `a_breach_runs_as_far_at_any_step` (one wall and body at 32 and 128 Hz) | the cells freed by a stated travel are the same set; section 5 | one stage passed a step |
| `a_freed_foot_block_starts_on_the_ground` | no corner of its contact hull is under the terrain, and its mass is the cut hull's; loose pieces on the terrain | the hull uncut; the level read at the centroid |
| `the_soil_under_a_foot_block_shuts_a_push_into_it` (`fracture::bound`) | no way opens into the ground through a foot block; L2 and the pricing | the walk not reading the site fact |

## 9. Probes and kill lines

| probe | what is run | kill (no fix round) |
|---|---|---|
| P0, the trace | the per-solve trace in flight | section 4's kill reading |
| P1, the launch | the spring lane's 18 starts and the probe's 42 again | a first block over 2V in energy speed, or any freed block faster along a contact normal than its spender in its first step. Today 4 of 12 first blocks pass 2V at 4.2 m/s and full throttle (MEASURED) |
| P2, the birth census | every freed block at its first narrow phase | an overlap with its spender over one substep of their travel (0.034 m at 6.5 m/s, DERIVED); any corner under the ground; a block born at a chain's end that then passes 2V. Reported only: overlap with standing cells, squarely behind and slid along |
| P3, the rate | cells freed against the hull's travel at 32, 64 and 128 Hz | the 32 and 128 Hz ranges by 0.125 s still apart (28 to 80 against 88 to 107 today, MEASURED) |
| P4, the row | end-on at 2, 4 and 6.5 m/s, one labelled clip each; the thing to watch is how far ahead of the nose the wall comes loose | Yan's eye. If absurd, stop and price the shed's sideways share: this design does not own that law |
| P5, the price | tick mean and p95 over the 6.3 s after impact (5.5 and 8.4 ms today, local, MEASURED), awake pieces at 7 and 32 s (106 and 24), piece-ticks awake over the 32 s, `pass_on` per step; then the hosted junction | the law's in-step systems over 2 ms p95 (the narrative's line, READ), or more piece-ticks awake over the 32 s than today |
| P6, F22's five, at 0.5 and 0.8 m | the hull held at the face (a step under half its speed's travel while over 2 m/s); blocks in the nose (P2); a hole narrower than the hull; a wall that holds at 32 Hz and gives at 64 (the rate test, on the hall wall); rubble packed ahead like a blade (P4's clip) | any one seen |

## 10. Risks, and what Yan would see

| risk | what it is |
|---|---|
| 1. a chain's end | end-on into a row over six cells, the step ends with the freed mass inside the next standing cell (up to 0.20 m) and the hull behind it: the pinch's geometry, one cell on. What differs is that the block arrives moving, so the cell is spent if the block's kinetic energy passes its work left (six mean cells at 6.5 m/s carry 18 kJ, DERIVED) and then answers as mass, with no push-out. If it is not, this is a pinch. P2 kills on it; the variant to price then is a mass left unborn, answering as mass, until nothing stands squarely behind it, at the cost of state carried across steps and a wall drawn whole meanwhile |
| 2. the row ahead | L2 makes the present law's limit visible: an end-on ram at speed loosens the row ahead six cells a step. It may read as "the whole wall down at first touch" (P4) |
| 3. pinches the release does not make | a block already lying at rest between the hull and standing cells is still an anvil's work (`c0 = 0`; backlog destruction-20). In all 18 starts the first piece to outrun the tank was freed that same step, and 6 of the 10 later fragments over the ceiling were freshly made (MEASURED); the other 4 are outside this design |
| 4. state changed inside the step | `pass_on` parts cells between substeps and prices on a preload from the step's start. The fact map shows no other reader of the structure inside the substeps (READ, not verified past it) |
| 5. a block born into what the push slid along | up to cos 45° of its travel, 0.14 m at 6.5 m/s (DERIVED). Section 4 argues the next step answers it without a launch; P2 reports it |
| 6. no spin in the first step | a tall plug struck low is born sliding upright, not toppling, and the hull pays up to four times the true pickup of a rod struck at its end (DERIVED) |
| 7. the foot's look | the view draws the whole chunk, so a rolled foot block shows the end that stayed in the soil until `construction::view` cuts at the same level: Yan's call |

In play: face-on, the struck plug rides out ahead of the nose at the tank's speed and the wall above
drops; end-on, the row ahead comes loose over a few frames and is shoved along, and the wall above
falls onto the hull. No block jumps, none appears inside the nose, the tank does not hop (it rises
0.43 to 1.77 m/s in its first eight steps today, MEASURED), and foot blocks sit on the ground.
