# Bound statics (#445), 2026-12-17

Subject: the game's building model (game state only): what a standing brick or timber cell
returns when a body presses it. It replaces the `κ = 1` StandIn in `fracture::bound`'s shed price.
The lane started from main at `941eb1d53`. Every number is MEASURED (one run unless stated),
DERIVED (inputs named) or ASSUMED.

## 1. Design (written before any code)

### The law

A body pushes pressed cells along a unit push `a` (`Push::along`): the body's travel at the block,
the force that persists on it, each face it presses, or a belt's whole force. The cells give when a
plug of them translates along a slide `s`, resisted by the bonds on its boundary, `R(s)` (today's
sum: each boundary joint opens at its tensile strength and slides at its cohesion plus the friction
of its gravity preload).

- **Shear-out** (unchanged): `s = a`. The walk takes every cell behind along `a` up to a free face,
  so the push closes no joint on the plug's boundary and drives the plug whole: `P = R(a)`.
- **Shed** (this lane). The push presses the pressed cells onto their **backing**: their joints to
  standing matter or ground that the push closes (outward normal within 45° of `a`, `BEHIND`, as
  today). The backing is read as one plane: its area-weighted outward normal `n̄` and pair friction
  `μ̄`. A shed slides the plug along that plane toward a side face of the pressed cells: `s` is the
  face's outward normal projected onto the plane, and a face within 45° of `±n̄` is no side. The
  push divides into the part that presses the backing, `νP` with `ν = a·n̄`, and the part along the
  slide, `κP` with `κ = a·s`. At the onset of the slide the drive meets the bonds and the friction
  its pressing part adds: `κP = R(s) + μ̄νP`, so **`P = R(s) / (κ − μ̄ν)`**. Where `κ ≤ μ̄ν` the
  push wedges the block onto its backing and that side is shut, whatever the push's size. With no
  backing nothing bears the push and the cells move along it, which is the shear-out: the shed is
  shut.

The work is unchanged (`price`), with the line-619 StandIn (a standing neighbour's grip on a
sliding plug) left as it is: the statics here say what a push does to a block, not what a
neighbour bears on a plug.

**What follows** (DERIVED from the form; brick's pair friction is 0.65, `materials.ron`):

- **Straight in.** A push straight into the backing has `κ = 0`, so the shed is shut. The shear-out
  walks into the ground and is shut too. This covers a released brick's weight on its rests, a hull
  on a wall top, and gravity. No way is open, so `bound_contacts` names no group and no budget: the
  cells hold whatever presses them, take no work, and are not freed.
- **The shed's window.** In orthogonal masonry a shed opens only for a push between `atan μ̄` (33.0°
  for brick) and 45° off the backing's normal. Past 45° the backing is the next face, the neighbour
  along the push, and the push shears out.
- **Never cheaper than about 4 R.** `ν ≥ cos 45°` and `κ ≤ √(1 − ν²)`, so
  `κ − μ̄ν ≤ (1 − μ̄)/√2`. A shed is never cheaper than `√2 R / (1 − μ̄)`: 4.0 R for brick, against
  today's 2.86 R.
- **End-on.** A push along a course, as a hull meeting a jamb end-on, has the head joint ahead as
  its backing. Its sides lie in that joint's plane, where `κ = 0`, so the shed is shut. The push
  shears out the run ahead of it to the run's free face. Today it sheds the pressed cells through
  the wall face at `R / (1 − μ)`.
- **Face-on through one leaf.** There is no backing, so the shed is shut and the shear-out goes
  through the leaf, as today when it was the cheaper way.

**Assumptions** (stated, not tuned):

- **Even bearing.** The backing bears the push evenly over its area, as one plane, as today's
  area-weighted friction does. A pressed block whose closed joints are not coplanar is read through
  their mean.
- **No tipping.** The line of action is the push `a`, and the law moves plugs by translation only.
  Tipping is no way, as today.
- **Side faces only.** The slides are the pressed cells' side faces, projected, a discretization
  `sides` already makes. A push whose part along the backing runs between two sides is priced on
  the sides: dearer than its own direction would be.
- **The step at 45°.** The shear-out's form does not count the friction of a push on joints its
  slide closes partway, those 0 to 45° off the push. At 45° the price steps from the shed's ≥ 4 R to
  the shear-out's. This is a residual of the shear-out, named here and left.

### Inputs

There are no tuned numbers.

- **The push** `a`: `bounded::pushes` for solver contacts, `bounded::borne` for belts.
- **The backing**: the pressed cells' baked joints (`Built`'s face and bond tables), whether each
  still presses (`Standing::pressing`), and their areas.
- **`μ̄`**: pair friction from substance data (`bondsolve::pair_friction`, `friction` in
  `materials.ron`). A ground joint takes the chunk's own value, the StandIn that function already
  names.
- **`R(s)`**: today's sum (seam tensile and cohesion, `parts::Gravity` preload).
- **Constants**: `BEHIND`, DERIVED (cos 45°), already the threshold for closed, behind and side.
  `SAME_SIDE`, a `Resolution` that already exists. No constant is added.

### Readers of the bound law

**Readers that price** (`give_along`, `give_to_belt`, `shed`, `shear_out`, or their `Yield`, `Way`,
`BoundAccount`):

1. `breakage::bounded::bound_contacts`: every dynamic body's solver contacts on standing cells.
   That is resting debris and pieces (the hole's released bricks among them), hulls in a ram, and
   any other dynamic body. It hands groups and budgets to `avian_ext::reaction_bound`.
2. `bounded::BeltYield` (`give_to_belt`): a track belt's forces on standing cells, through
   `track::contact`'s `FixedMatter`, asked by `track::contact::rubble`. `track::sim`'s tests carry a
   `FixedMatter` of their own.
3. `bounded::settle` and `release`, which free cells, and `BoundAccount`. `net::ram` reads the
   account's rows and `Way` names; `net::server_stats` holds the resource.
4. `track::contact::run_face`: the belt's faces against loose pieces. It groups points in the same
   `reaction_bound` seam, ordered before `bound_contacts`, and meets no standing cell and no price.
   A point in its group and a block's takes the least. Unchanged.
5. `tests::avian_reaction_bound`: the seam's own fixtures. It prices nothing. Unchanged.
6. **Tests of prices**: `fracture::bound::tests`, `breakage::bounded::tests`.
7. **Tests and tools through the shipped plugin**, with bodies against standing constructions:
   `breakage::tests`, `debris::crumble::tests`, `headless_test` (`frozen_rubble`, the
   `rubble_climb` scorecard), `track::contact::pin`, `track_sandbox::rubble`, `dev_capture::wall`,
   `net::ram::structure`, `net::loadtest`, `net::he_stress`, `breakage::felling`.

`sandbox::wall` and `construction` hold `Built`, the joint tables, and price nothing.

### Cost

Each block and push costs one pass over the pressed cells' faces for the backing, the order of one
side's boundary sum. A side whose drive `κ − μ̄ν` is not positive is dropped before its walk;
today every side is walked and summed. The shear-out is unchanged. Expected: no dearer per push
(DERIVED). The readings are `bound_us` and the rams' worst tick.

### Lines and absurd ends (before any run)

**Refuting lines:**

1. **The no-tension hole.** A bound-law free under a released brick resting on standing rests
   refutes the law.
2. **The piers.** A pier brick beside the opening that moves more than 1 mm refutes it.
3. **The shipped mortar hole.** Anything released or freed refutes it.
4. **The rams.** Cracked joints or fallen chunks outside main's spread over three starts (197 to
   250 cracked, 70 to 72 fallen) refute it: diagnose, do not tune.
5. **Cost.** A rams' worst tick or `bound_us` clearly above main's on the same machine and starts
   refutes it.

**Absurd ends:**

- A released brick resting on standing bricks frees them.
- A pier beside the opening moves.
- A wall no body presses comes down.
- A hull's sideways push is held without limit: the 20 km/h ram stalls where main's crosses.

## 2. Build

The law is built as section 1 states it, in `fracture::bound`. Nothing else in the tree changed.

- **`holding`** divides the boundary sum `R` by a `drive` in `(0, 1]`, and asserts that range. The
  drive is 1 for a shear-out, whose price is unchanged bit for bit, and `κ − μ̄ν` for a shed side.
  The `κ = 1` StandIn and its closed-joint accumulation are deleted, with no switch.
- **`backing`** is new. It reads the pressed cells' closed joints to standing matter or the ground
  (`BEHIND`, `pressing`) as one plane: their area-weighted outward normal and pair friction.
- **`sides`** keeps a side only where its drive is positive, and carries that drive. `least_side`
  returns none when nothing backs the cells.
- **Constants.** None is added. `BEHIND`'s doc now names its three readings.
- **Left as they were:** `price` (the work, with the line-619 StandIn), `give_to_belt`, and all of
  `breakage::bounded`.

**Tests** (`fracture::bound::tests`):

- **Deleted.** The two tests that pinned the `κ = 1` shed: a leaf pressed along its length sheds
  through its face, and a push into the ground sheds against its own friction.
- **Added, three class invariants:**
  - A block pressed into its backing sheds nothing. The top course pressed down has no way at
    all. An end-on push shears out the courses ahead. A push through one leaf shears out the
    pressed cells alone.
  - A block pushed along its backing sheds at `(cA + μmg) / (sin θ − μ cos θ)`. It holds at 0.98 of
    that push and gives at 1.02.
  - A shed's drive follows the push's line of action. Over slants of 10° to 44°, it is shut while
    `tan θ ≤ μ`, and the force times `sin θ − μ cos θ` is one number.
- **Rewritten.** Two tests got fixtures where statics opens a shed: a shed returns the cells of the
  side it prices, and a winning shear-out keeps its own cells.

**Tests** (`breakage::bounded::tests`):

- **Least-work and belt fixtures.** These pressed a leaf through its face, where `κ = 1` made the
  shed the cheaper way. They now read that leaf's shear-out, with an up shear-out as the second
  way.
- **Belt advance.** It now runs at 20 mm/s. The fixture's way costs 1,346 J, nearly all of it the
  line-619 term. At 2 mm/s that work was due on step 314, and the body had slowed by a third
  (MEASURED). At 20 mm/s it is due on step 32, with the slowing asserted under 0.4 %.

## 3. Readings

Main means `941eb1d53` built in this bay. "The law" means this lane.

### The no-tension hole, physics-stepped as the check ran it

This is a throwaway probe, deleted before commit. It used the check's fixture: a 12-course running-
bond wall with no tension in its seams, an 11-brick hole opened, and the wall then stepped until
asleep. MEASURED, one run each; the sim is deterministic, and the rerun with prints repeated it.

| | main | the law |
|---|---|---|
| standing at the end | 11 | 28 |
| released, on its bed (within 4 cm) | 50 | 105 |
| released, off its bed | 78 | 6 |
| freed by the bound law | 81, ticks 3 to 16 | 64, ticks 5 to 93 |
| released by the opening event | 39 | 39 |
| pier bricks moved past 0.5 mm, of 24 | 14, 2.3 to 32.5 mm | 6, 1.6 to 9.3 mm |
| kinetic energy, peak | 178.9 J (tick 9) | 19.2 J (tick 5) |
| event tick (structure) | 24.0 ms (22.4) | 23.7 ms (22.3) |
| last change, asleep | tick 16, 36 | tick 93, 110 |

Main's counts match the check's.

The **shipped mortar hole** behaves the same under both laws: 139 standing, nothing released or
freed, no pier moved. Its event tick is 3.60 ms under main and 3.63 ms under the law.

### The hall rams, on main's setup

The setup is `ram-hall-gable.json` at 20 km/h, with lateral offsets of 0, 1 and 2 mm. Each is one
dev-build run with the bays clear. Readings are MEASURED.

| | cracked | fallen | worst tick (structure, bound) | bound per tick, mean / max | least forward, stall | crossed |
|---|---|---|---|---|---|---|
| main 0 mm | 983 | 161 | 25.1 ms (19.5, 1.10) | 514 µs / 2.00 ms | 0.92 m/s | 9.6 s |
| main 1 mm | 281 | 82 | 22.7 ms (12.1, 1.84) | 263 µs / 2.14 ms | 0.76 m/s | 9.8 s |
| main 2 mm | 981 | 167 | 23.1 ms (16.9, 1.29) | 406 µs / 1.96 ms | 1.71 m/s | 8.2 s |
| law 0 mm | 202 | 68 | 21.7 ms (11.8, 1.57) | 265 µs / 1.88 ms | 0.95 m/s | 8.8 s |
| law 1 mm | 220 | 72 | 22.4 ms (12.1, 1.75) | 324 µs / 2.18 ms | 0.00, 0.34 s | no |
| law 2 mm | 834 | 123 | 22.1 ms (11.8, 1.72) | 254 µs / 2.34 ms | −0.02, 0.09 s | no |
| main, rest | 0 | 0 | 4.5 ms | 199 µs / 0.44 ms | −0.19, 0.41 s | (rest) |
| law, rest | 0 | 0 | 4.9 ms | 54 µs / 0.22 ms | −0.19, 0.38 s | (rest) |

Five more starts of the law ran with a throwaway print. The print reads the solve's results and
changes no sim state.

| | cracked | fallen | worst tick (structure) | least forward, stall | crossed |
|---|---|---|---|---|---|
| 1 mm | 190 | 63 | 18.0 ms (8.8) | 0.63 m/s | 9.6 s |
| 2 mm | 195 | 63 | 22.6 ms (12.0) | 0.88 m/s | 9.3 s |
| 2 mm | 211 | 70 | 20.3 ms (13.7) | −0.17, 0.28 s | no |
| 1 mm | 341 | 72 | 29.2 ms (24.2) | 1.03 m/s | no |
| 0 mm | 980 | 157 | 31.5 ms (26.6), one tick over budget | −0.06, 0.63 s | no |

**The ram is not reproducible from run to run.** On the same binary and the same start, main gave
209/74 in the check and 983/161 here. The outcomes split in two: a collapse burst near 830 to 980
cracked joints, or none near 190 to 340.

- **Bursts.** Main burst in 2 of the 4 starts known on this commit (these three and the
  check's), and the law in 2 of 8.
- **Crossings.** Main crossed in 3 of 3, and the check's start did not stall. The law crossed in 3
  of 8 and stood still in 4.

**Cost.** The worst tick is the structure solve's, at contact or in a burst. The bound law's share
of it is 1.57 to 1.75 ms, against 1.10 to 1.84 ms on main.

- **Per tick**, the bound law's mean is 219 to 346 µs over the eight starts of the law and 263 to
  514 µs on main. Its largest tick is 2.34 ms against 2.14 ms.
- **At rest** it falls from 199 to 54 µs: a side whose drive is not positive is dropped before
  its walk.
- **Worst tick.** No change in it can be measured at these starts. The one tick over budget,
  31.5 ms, belongs to a burst's structure solve (26.6 ms), with the bound law at 0.97 ms.

### The readers' tests

All pass (MEASURED, edit profile).

- **Reader tests:** 515 passed, 14 ignored as measurement beds. They cover `construction::`,
  `debris::crumble`, `tests::avian_reaction_bound`, `track::contact`, `track::sim`, `net::ram`,
  `headless_test::frozen_rubble` and `track_scorecard`, `track_sandbox`, `dev_capture`,
  `net::loadtest`, `net::he_stress`, `tests::doc_citations`, `tests::flow_boundary` and
  `net::tests::net_boundary`.
- **The frozen-rubble beds**, run on demand: 2 passed, determinism across three runs included.
- **Other gates:** CI clippy, `cargo fmt --all --check` and the server's no-default-features
  check are clean. No replicated type changed.

### Against the lines

1. **The no-tension hole: refuted.** The bound law freed 64 cells under released bricks resting on
   standing rests (main: 81).
2. **The piers: refuted.** 6 pier bricks moved more than 1 mm, up to 9.3 mm (main: 14, up to
   32.5 mm).
3. **The shipped mortar hole: holds.**
4. **The rams: the line cannot decide at three starts.** Main's own three fall outside the spread
   it names (197 to 250 cracked, 70 to 72 fallen). The law's eight starts show main's two modes:
   190 to 980 cracked and 63 to 157 fallen, against main's four at 209 to 983 and 74 to 167. Its
   quiet starts lie a little lower.
5. **Cost: holds.**

**Absurd ends:**

- **A released brick resting on standing bricks frees them: reached,** less often than on main.
- **A pier beside the opening moves: reached,** for 6 pier bricks against main's 14.
- **A wall no body presses comes down: not reached as a fall.** 6 bricks end off their beds, against
  main's 78. Still, 111 of 139 are loose bodies standing in place.
- **The 20 km/h ram stalls where main's crosses: reached.** The hull stood still in 4 of 8 starts.

## 4. Diagnosis of what passed the absurd ends

The rule here is to diagnose and report, not stack a second fix. Nothing below is built.

### The hole: work counted per cell

A throwaway print logged, for each block the bound law parted, the work each contact point booked
on its cells, along with the point's normal.

- **Who did the work.** In 10 of 12 blocks, presses from above did it: bodies landing or settling
  on the block's top. Side presses did it in the other 2. In 11 of 12, most of the work came from
  bodies other than the one whose push opened the way the block parted by.
- **The ways they parted by.** 9 of the 12 left by an up shear-out of a no-tension column. Its work
  is 0.14 to 0.80 J: one to five half-brick beds at the fixture's mode-I fracture energy. DERIVED:
  10 J/m² × 0.0144 m² = 0.144 J per bed. The fixture zeroes the seams' tensile strength but keeps
  that energy. The way was opened by a touch from below or by a settling body's travel.

**What goes wrong.** The work is kept per cell, whatever pressed it and along whichever push
(`bounded::settle`, and `BlockRow`'s doc). Only a budgeted point books work, so each of these
presses belonged to a block that had some way open along another of its body's pushes: the body's
travel, or another face it touched. Its work then counts toward every block on the same cells.

- **Under main.** That pooling fit `κ = 1`, because there every press had a way.
- **Under the statics.** A press its backing bears has no way, yet its work still reaches the bonds
  and spends a way a different push opened.

**The missing law.** The work a press does on cells it drives into their backing belongs to the
contact, as an inelastic landing, and not to the bonds. That is an accounting law, separate from
this one.

### The rams: what held the hull

Prints from the reruns name it.

- **(a) A cell pressed sideways into the run behind it.** The hull's flank pressed cell 325 along
  (−0.90, −0.44, 0.00), square to its travel.
  - The press lies within the friction angle of the cell's head joint to the run, so no shed
    opens. The only way is the run's shear-out: 6 cells, 1.28 MN, 392 kJ.
  - That print's start crossed. In the 1 mm start that stood still, the hull's own held cell
    returned its whole bound, 1.07 to 1.08 MN (274 to 304 kJ), for 27 steps while the hull stood.
    A second cell there, at 1.28 MN and 393 kJ, is likely cell 325.
- **(b) The hull's body coming down on a cell the ground backs.** This was the 0 mm start with the
  print: cell 325 again, at 18° off vertical.
  - The shed is wedged, and the shear-out runs into the ground, so no way is open at all.
  - The cell bore 23.9 kN·s in one step (764 kN), then 160 to 190 kN. In that start the hull
    stood still for 0.63 s.

Both holds are what statics gives for a rigid cell, and main's `κ = 1` shed gave each of them a way
at `R / (1 − μ)`.

**The missing law.** The bound law has no way for what a real wall does under a concentrated press
of this size: crush the cell it meets, or turn the run out of plane. Tipping is already named as
none (section 1). The design narrative records a crush price for a boxed-in cell as rejected,
because 99 % of what it returned was pushes into the ground. Under the statics those pushes have no
way at all, so that finding no longer stands in the way of a crush way.

## 5. Round 2 design: crushing at the contact, and work counted per press (written before any code)

The statics stay. This round adds, as laws, the two truths section 4 names: a cell pressed into
its backing crushes at its strength, and a press's work counts only toward a way it drives.
Numbers are DERIVED from the `Brick` row (σ_c 36.5 MPa, E 8.6 GPa) unless marked.

### Crushing at the contact

A push the pressed cells' backing bears loads them against it in compression. The backing is
section 1's: the joints the push closes, read as one plane. Write `N = Σ A_j n_j` with `n_j` each
joint's outward normal, `n̄ = N / |N|` and `ν = a·n̄`. **Crush** is a third way. It is priced for
every push the cells have a backing for, and it is chosen like the others, by least force.

- **The patch is the backing.** The press reaches the backing through the cells. At the cell's
  resolution, the least section it crosses is the backing's area across its own normal, `|N|`: a
  convex cell's shadow along `n̄` is at least that. A smaller contact, an edge or a corner, dents
  the face until the dent bears the press. Under a hull's 1 MN that dent is a strip 27 mm wide
  along a 1 m edge, which no cell resolves. So the patch is read from the joints, not from the
  contact points.
- **Force.** `F = σ_c |N| / ν`: the push at which the backing's mean normal pressure, `νP / |N|`,
  reaches the compressive strength.
  - `σ_c` is `bulk.blast.compressive_strength`, quasi-static: the least among the crushed cells.
  - The row's dynamic ratio is the blast law's stand-in at a 100 /s reference rate. A press's
    rate is not read, so the ratio is not applied.
  - The group counts each point's press on the backing, `n_i·n̄`, against `σ_c |N|` over the
    step.
- **Work.** `W = Σ_c σ_c² A_c h_c / 2E` sums each crushed cell's column: its closed area across
  `n̄` (`A_c`) times its depth along `n̄` (`h_c`), at the strength's elastic energy density. This
  is the design narrative's "W crush, a side face free". `E` is `bulk.blast.youngs_modulus`,
  across a grain where one is laid.
  - A slow press spends `W` within `W / F = σ_c h ν / 2E` of travel past `F`.
  - A body that lands spends it if it loses `W` into the column. The column's peak stress then
    reaches `σ_c`.
- **A crushed cell becomes dust.** The column splits at its strength into pieces below the cell's
  resolution, and the simulation carries none.
  - The cells with a closed face to the backing are spent: `Fate::Dust`, their pools emptied,
    `Event::Dust` recorded, so the wire does not change. Their elements swap.
  - What they alone held up falls by the support law, as `cut` frees it
    (`fracture::loose_groups`).

**What follows** (DERIVED; `hall_1` from its asset):

- **A released brick on its rests.** In the hole fixture, a 0.24 × 0.08 × 0.12 m brick lies on two
  half beds, so `|N|` is 0.0288 m². `F` is 1.05 MN against its weight of 22.6 N, and `W` is 178 J
  against the 0.23 J of a 1 cm drop.
- **Stall (a).** The flank's press along (−0.90, −0.44, 0) closes one joint: the head joint to cell
  326, 0.208 m², at ν 0.79. That gives `F` of 9.6 MN, against the run's shear-out at 1.28 MN. The
  shear-out stays the least force, so crushing gives this hold no way.
- **Stall (b).** The body's press, 18° off vertical, closes the ground joint (0.443 m²) under a
  cell 1.2 m tall. That gives `F` of 17 MN and `W` of 41 kJ. A 23.9 kN·s press does 41 kJ only
  when it arrives at 3.4 m/s or faster; this one stops 57 t from 0.42 m/s. Crushing gives this
  hold no way either.
- **So both holds are expected to remain.** If they do, crushing is not what holds the hull. The
  law to report is then one section 1 named as none: tipping, or a shear-out whose slide is fixed
  to its push.

### Work counted per press

**Each press counts toward a way by its own drive along it.** A point pressing along `n` drives a
way by `d(n) = n·s − μ̄ n·b`. Here `s` is the way's slide, and `b` and `μ̄` are its backing's normal
and friction. So `d = n·a` for a shear-out, `n·s − μ̄ n·n̄` for a shed, and `n·n̄` for a crush.
These are section 1's statics, read per press as well as per push.

- **Force.** A way's group counts each point by `d`, against `R = F d(a)` over the step, the
  resistance along its slide: `Σ d_i p_i ≤ R dt`. A shear-out's group is unchanged, since there
  `d` is the lean. A press its backing bears (`d ≤ 0`, inside the friction cone) is no member of
  a shed.
- **Work.** Each point's work goes to one way. Of the ways it drives, that is the one it alone
  would open first: least `R / d`. Each way's points share one budget, the work that way has
  left. A block's points may then sit in several budgets, each one body's. `reaction_bound` still
  holds a point in one budget, because a block's ways divide its points.

**The work is kept where it is taken.** This replaces work per cell (`Live::work`).

- A shear-out or a shed puts its work on the joints its plug parts, each joint its share of the
  way's price. A crush puts it on the cells it crushes.
- A way has taken the work on its joints or cells, each counted up to that way's own share.
- Ways that part the same joints share that work. A press pays for no exit whose bonds it did not
  work.

**What follows:**

- **A press its backing bears.** It drives only its crush, so its work goes there: 178 J away for
  a hole brick.
- **A way no press drives.** A settling body's travel, up or across, takes no work and never
  parts.
- **Parting.** A block parts by a way when that way's own work is spent. Of two ways spent in one
  step, it parts by the one that takes less.
- **The residual.** A block spent by one way stops only that way's points for the rest of its
  step. Its other ways' points hold until it leaves at the step's end. Today one budget stops them
  all.

### Inputs, readers, cost

- **Inputs.** There is no tuned number and no new constant. `σ_c` and `E` are the rows'
  `bulk.blast` facts, already loaded and refused when missing. The joints' areas and normals are
  the bake's. The work's division over joints is `price`'s own terms.
- **Readers.** Section 1's, and these:
  - `breakage::Live`, which holds the store.
  - `net::ram`'s rows: a way named `crush`, and the cells crushed.
  - `Fate::Dust` and `Event::Dust`, which the bounded release now writes as well.
- **Cost.**
  - **Pricing.** One more pass over the backing and the crushed cells' shapes per backed push.
  - **The solver.** Every block a body presses into its backing carries a group and a budget
    again. That includes resting debris, which the statics left rigid. At rest the bound stage is
    expected to climb back toward main's: in round 1 it was 54 µs, against main's 199 µs.
  - **Attribution.** The touches times the block's ways, per block.

### Lines and absurd ends (before any run)

From the brief:

1. No stall where main crosses. Main crossed in 3 of 3 starts.
2. Rams inside main's spread on this setup, 281 to 983 cracked and 82 to 167 fallen, at no more
   than main's worst tick, 25.1 ms.
3. The hole: no pier brick moves, a released brick on standing rests stays on its bed, and the
   shipped mortar releases nothing.

**Absurd:** a hull held without limit by one cell; a wall crushed by a resting brick; a cell
crushed by a press below its strength.

**Expected before any run:**

- Line 3 holds.
- Lines 1 and 2 are not decided by these laws: the holds are expected to remain (above).
- A hall cell holds a hull at a limit, 9.6 to 17 MN, that no hull reaches.

## 6. Round 2 build

Built in `fracture::bound` and `breakage::bounded` as section 5 states it, with the choices below.
No switch, no tuned number and no new constant.

- **Crush** (`Standing::crushing`). It is priced for every push its cells have a backing for.
  - `F = σ_c |N| / ν`. `σ_c` is the least `Material::compressive` among the cells with a closed
    face. That field is new: it reads the row's `bulk.blast.compressive_strength`, the fact the
    blast law reads.
  - `W = Σ σ_c² A_c h_c / 2E_c`. `A_c` is the cell's closed area across `n̄`, each joint's area
    times its face's cosine to `n̄`. `h_c` is its depth along `n̄` from its shape's points, and
    `E_c` is `Material::young`.
  - It spends the cells with a closed face, in order.
- **Choosing.** A body's give is the first way of least force, in shear-out, shed, crush order, so
  a crush wins only by holding strictly less. A belt's give is the way that returns least after
  its own taken work, all three priced in full.
- **Drive** (`Drive`). `d(n) = n·s − μ̄ n·b̄`, where only a shed has a backing `b̄`.
  `Yield::resistance` is `F d(a)`.
- **Borne** (`Yield::borne`). A push is borne when its cells have a backing and no side drive
  opens. A press whose own push is borne drives that push's way alone, in force and in work.
  - Section 5's per-press drive has no backing term for a shear-out. So a resting press that
    leans slightly along another push would drive that push's shear-out at `n·a > 0`. That drive
    leaves out the friction the press adds on its own backing, which is what holds it.
  - The gate reads that friction for a press inside its backing's friction cone.
- **One way, one group** (`Yield::same_way`). Pushes that give by the same way, drive, cells and
  places are one way, one group and one budget. Otherwise two borne pushes on one backing would
  double its bound.
- **Attribution** (`Unpriced::ways`).
  - A touch's own push is found by its direction.
  - Each touch is a member of every way it drives, at its drive. It works the one of least
    `R / d`, the way it alone would open first.
  - Each way that has points gets one budget: that way's work left.
  - A way no press drives is dropped. A block with no way left is not bounded.
- **The store** (`Worked`).
  - Work is kept per joint for shear-outs and sheds, and per chunk for crushes.
    `Yield::takes` names each place and its share of the way's work.
  - A way's taken is `Σ min(store, share)`.
  - **Booking is deficit-first.** Each place gets the work done along the way times its
    shortfall over what the way has left. Work that reaches what is left spends every place to
    its share and spreads the excess by shares. So a spent way is spent exactly, and
    `Price::spent` stays an exact comparison.
  - A pro-rata booking was drafted first and dropped before any run. Work it booked on a place
    another way had already worked to its share was lost to the way doing it.
- **Belts.** A belt block's work is booked whole to its give: the kept impulse times the mean
  speed along each force, floored at nothing per ask.
- **Parting** (`settle`). A block parts by a way whose own work is spent; of several, by the one
  of least work. Its row shows that way. A standing block's row shows the way with least work
  left. `returned` is that way's group, read back along its push.
- **Release.**
  - Crushed cells go first: their pools are emptied, they become `Fate::Dust` with `Event::Dust`
    recorded, and their element swaps.
  - Then the freed cells still standing are cut.
  - With dust alone, what the dust held up falls (`fall`, the support law's loose groups).
- **Other changes.**
  - `net::ram` names the way `crush` and counts the crushed cells.
  - `reaction_bound`'s law is unchanged. `Bounds::read` became test-only, because no point
    outside a group or budget is read now.
  - No replicated type changed, and the wire pin passes unchanged.

**Tests:**

- **`fracture::bound::tests`, added.** `a_block_pressed_into_its_backing_crushes_at_its_strength_over_it`
  holds three hand checks:
  - `F = σ_c A / ν` within 0.98 to 1.02, at 20°;
  - `W = σ_c² A h / 2E`;
  - a two-cell column pressed into the ground crushes its bottom cell alone.
- **`fracture::bound::tests`, changed.**
  - A block pressed into its backing now gives by crushing, borne.
  - The line-of-action test also asserts one strength onto the bed at every slant (`F cos θ`
    is one number). Past the friction angle, the cell gives by the cheaper of side and crush.
  - The pricing comparison covers the crush, the per-way work and the places.
- **`breakage::bounded::tests`, added.**
  - A belt pressing a top cell at 0.98 of its crush force holds its body still for 2 s. At 1.02,
    the cell is dust and nothing else is freed.
  - A resting press leaning 5° along a course, with its body moving along the course, drives and
    works its crush alone. The course's bonds take none of its work.
- **`breakage::bounded::tests`, rewritten for per-way work.** The least-work parting test (now
  "a spent way that takes least work"), and the shared-block work bound, now per way.

## 7. Round 2 readings

"Main" is `941eb1d53` built in this bay. "Round 1" is `dc6e1f688`. "The law" is `0db5ab363`.

### The no-tension hole, physics-stepped as the check ran it

This is the same throwaway probe, deleted before commit. MEASURED, one run each.

| | main | round 1 | the law |
|---|---|---|---|
| standing at the end | 11 | 28 | 100 |
| released, on its bed (within 4 cm) | 50 | 105 | 33 |
| released, off its bed | 78 | 6 | 6 |
| freed by the bound law | 81 | 64 | 0 |
| crushed | — | — | 0 |
| released by the opening event | 39 | 39 | 39 |
| pier bricks moved past 0.5 mm, of 24 | 14, 2.3 to 32.5 mm | 6, 1.6 to 9.3 mm | 0 |
| kinetic energy, peak | 178.9 J (tick 9) | 19.2 J (tick 5) | 19.2 J (tick 5) |
| last change, asleep | tick 16, 36 | tick 93, 110 | tick 6, 28 |

The 6 bricks off their beds lay over the opening: the three of course 3 above it, and the three
above those whose rests fell with them. What stands is a corbel over the hole. The **shipped mortar
hole** has 139 standing, and nothing released, freed or crushed.

### The hall rams, on main's setup

`ram-hall-gable.json` at 20 km/h, with lateral offsets of 0, 1 and 2 mm, one dev-build run each,
with the bays clear. Main has six starts: round 1's three, and three rerun this round on the same
commit. "Reach" is how far the hull got in the 10 s window. "Still" is the first time the hull's
forward speed fell under 0.1 m/s, and the longest run under it. All MEASURED.

| | cracked | fallen | worst tick (structure, bound) | bound per tick, mean / max | reach | still | crossed |
|---|---|---|---|---|---|---|---|
| main 0 mm | 983 | 161 | 25.1 ms (19.5, 1.10) | 514 µs / 2.00 ms | 24.5 m | never | 9.6 s |
| main 1 mm | 281 | 82 | 22.7 ms (12.1, 1.84) | 263 µs / 2.14 ms | 23.5 m | never | 9.8 s |
| main 2 mm | 981 | 167 | 23.1 ms (16.9, 1.29) | 406 µs / 1.96 ms | 29.8 m | never | 8.2 s |
| main 0 mm, rerun | 337 | 88 | 20.7 ms (10.9, 1.58) | 480 µs / 2.21 ms | 17.9 m | 6.1 s, 0.75 s | no |
| main 1 mm, rerun | 208 | 73 | 20.2 ms (10.4, 1.77) | 314 µs / 2.58 ms | 22.8 m | 5.8 s, 0.75 s | no |
| main 2 mm, rerun | 926 | 144 | 21.7 ms (16.2, 1.07) | 233 µs / 1.61 ms | 17.1 m | 7.1 s, 1.12 s | no |
| law 0 mm | 36 | 14 | 22.6 ms (12.4, 1.60) | 135 µs / 1.73 ms | 3.6 m | 1.3 s, 6.7 s | no |
| law 1 mm | 66 | 21 | 22.6 ms (13.0, 1.68) | 219 µs / 2.01 ms | 5.4 m | 3.0 s, 6.4 s | no |
| law 2 mm | 57 | 20 | 20.2 ms (11.1, 1.52) | 172 µs / 1.56 ms | 5.3 m | 2.7 s, 6.6 s | no |
| law 1 mm | 36 | 13 | 20.9 ms (11.2, 1.40) | 144 µs / 1.51 ms | 3.6 m | 1.4 s, 8.6 s | no |
| law 2 mm | 78 | 29 | 22.8 ms (12.0, 2.05) | 184 µs / 2.05 ms | 7.7 m | 4.4 s, 3.1 s | no |
| law 2 mm | 36 | 13 | 11.1 ms (7.5, 0.06) | 128 µs / 1.14 ms | 3.6 m | 1.3 s, 8.5 s | no |
| law 1 mm | 36 | 13 | 11.8 ms (7.6, 0.06) | 124 µs / 1.31 ms | 3.6 m | 1.3 s, 7.4 s | no |
| law 0 mm | 36 | 14 | 22.5 ms (12.1, 1.94) | 156 µs / 1.94 ms | 3.5 m | 1.4 s, 7.9 s | no |

- **The crush** took 0 to 2 cells a start, 9 over the eight starts.
- **Main's rerun crossed in none of its three starts.** Round 1's three on the same commit crossed
  in all three. That is the run-to-run spread section 3 found.
- **At rest**, the bound stage takes 139 µs a tick and 0.28 ms at most. That is up from round 1's
  54 µs and 0.22 ms, and under main's 199 to 213 µs and 0.30 to 0.44 ms. The worst tick is 5.3 ms,
  against main's 4.5 and 4.8 ms.

### The readers' tests

535 passed, with 14 ignored as measurement beds (MEASURED, edit profile). The set is round 1's plus
`net::protocol`. `fracture::bound` and `breakage::bounded` pass after the last edit. CI clippy,
`cargo fmt --all --check` and the server's no-default-features check are clean.

### Against the lines

1. **No stall where main crosses: refuted.** The hull stood still in 8 of 8 starts, from 1.3 to
   4.4 s after contact until the deadline, for 3.1 to 8.6 s at a stretch. It reached 3.5 to 7.7 m.
   Main crossed in 3 of 6, stood still at most 1.1 s, and reached 17 to 30 m.
2. **Rams inside main's spread: refuted.** The law gave 36 to 78 cracked and 13 to 29 fallen,
   against main's six at 208 to 983 and 73 to 167. Its worst tick, 11.1 to 22.8 ms, is no more
   than main's 20.2 to 25.1 ms, but it breaks far less.
3. **The hole: holds.**
   - No pier brick moved.
   - The bound law freed and crushed nothing.
   - Every released brick with a standing rest under it stayed on its bed.
   - The shipped mortar released nothing.

**Absurd ends:**

- **A hull held without limit by one cell: reached in effect.** Two or three cells hold it, each
  at or near its way's full bound, a way the hull never spends (section 8).
- **A wall crushed by a resting brick: not reached.** The hole and the rest contact crushed
  nothing.
- **A cell crushed by a press below its strength: not reached** where it was read. The test's
  0.98 press held for 2 s. The rams' 9 crushes were not traced.

**Cost.** The bound stage's mean per tick is 124 to 219 µs, against main's 233 to 514 µs. Its
largest tick is 1.14 to 2.05 ms, against main's 1.61 to 2.58 ms. Its share of the worst tick is
1.40 to 2.05 ms, against main's 1.07 to 1.84 ms. The worst tick itself is the contact's structure
solve. No rise in it can be read here, because the law's starts break a tenth of what main's do.

## 8. Round 2 diagnosis: what holds the hull (not built)

A throwaway print, since deleted, logged each heavily held block in two reruns (0 and 2 mm): its
ways, its pushes and each touch, with what each touch returned. Both reruns held, at 3.6 and
13.4 m. Readings are MEASURED from that print unless marked.

**Where.** In the hole the hull made in the gable. Its flanks press the hole's edges sideways, along
the wall's run and within 3° to 19° of square to its travel. Early in the 0 mm start, its roof also
pressed up into the wall over the hole.

**What each edge gives.**

- **The flank presses.** Each closes the joint to the run behind it, inside that joint's friction
  cone, so it is borne and drives its own push's way alone: the run's shear-out, 5 to 13 cells,
  1.02 to 1.58 MN and 242 to 537 kJ.
- **The roof press.** The column's shear-out up, 752 kN and 105 kJ.
- **The travel's ways.** The hull's travel push leans on those cells by up to 0.66. Whatever way
  it opens there, no press drives it.

**Why it never parts them.** The hull moves across those presses, not into them.

- They close at under 0.2 m/s, so a way of 242 to 537 kJ takes 0.2 to 5.6 kJ a tick.
- Their groups return up to their whole bounds, 24 to 49 kN·s a tick (0.8 to 1.6 MN).
- That load comes from the solver correcting the hull's overlap with both edges at once: a
  squeeze that does no work.

**What holds the drive.** In the 0 mm hold, the solver's impulse from standing matter into the hull
is 12.3 kN·s a tick along its forward axis, about 394 kN against the travel. About 240 kN of that
comes from those normals' components against the travel (DERIVED from the printed directions and
impulses), because the edges' faces slant 4° and 10° into its path. The rest is the friction the
normals carry (DERIVED, by difference).

**Why main and round 1 got through.** Two things this round removed had stood in for what drags an
edge along the travel:

- **Pooled work.** Work kept per cell let the hull's sliding presses spend an edge's cheapest way,
  whichever push opened it. Kept per way (section 5), the edges stand, and the hole stays narrow:
  36 to 78 cracked, against main's 208 to 983.
- **Membership by lean.** Main and round 1 counted a press in every way it leaned on, so the flank
  presses were also bounded by the travel's ways. The borne gate (section 6) removes that, and
  the hole needs the gate.

**The third missing law.** What a body sliding along a standing cell drags it with along its travel:
the friction its press carries.

- The seam clamps that friction to the pair's coefficient times the normal. The law neither bounds
  it by the cell's ways along the slide nor counts it as work along them.
- A borne press holds against its own push only within its backing's friction cone. The body's
  friction adds a force along the slide that the cone must also hold.
- DERIVED for the 2 mm hold's edge (cell 340), assuming its backing's normal lies along the run:
  - Its press is 20° off the run: 0.94 of it onto the run, and 0.32 along the travel.
  - The hull-on-brick friction is 0.57: the pair rule's geometric mean of the armour row's 0.5
    (ASSUMED) and brick's 0.65 (CLAIMED). With it, the force along the travel is 0.89 of the
    normal. Against it the run joint holds 0.65 × 0.94 = 0.61 of the normal (brick on brick).
  - So the edge would slide along the travel, a shed along its backing, which the law cannot see.

**A second reason the edges hold so long.** The line-619 StandIn gives these long runs a work of
242 to 537 kJ at 1.02 to 1.58 MN: a give of 0.24 to 0.34 m. Even a hull past the bound would part
such an edge only after driving that far into it. The round-1 brief named that StandIn a separate
law.

**Decision.** Per the brief, I stop here and report the third law rather than build it. The two
laws stay committed as built. They pass the hole's lines and fail the rams' lines, so the lane is
not ready to merge until the drag law, or a decision on it, lands.
