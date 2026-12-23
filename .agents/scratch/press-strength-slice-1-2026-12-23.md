# Slice 1, corrected: a brick chunk breaks under a press (builder's brief), 2026-12-23

Subject: the game's building destruction and tank physics, game state only. DESIGN is
`press-strength-design-2026-12-23.md`; where this brief differs, this brief wins. READ: source.
DERIVED: arithmetic, not run. Nothing here was built or timed.

**Outcome.** A loose brick chunk under a tank returns at most what its matter carries, gives while the
press works on it, then leaves the server, drawn as loose bricks for every player.

## 1. What changes against DESIGN, and why

1. **Once over strength, a chunk is yielding for good.** DESIGN renews the bound only while the
   reading says n > 1. A bounded step returns the capacity, so it reads n near 1, the bound drops,
   and the next rigid step pushes the hull back out of the overlap.
2. **One group and one budget a chunk, the budget's body the chunk.** One a pressing body bounds a
   light neighbour at its own small return over n (it sinks in: phasing) and spends the work twice.
3. **Only points that push the chunk down are bounded:** outward normal · up > 0 on the chunk's side.
   DESIGN bounds every point on a moving body, so also the chunk's rests, letting it into the loose
   piece below. A point is a press for one side at most, so "the weaker side" rule goes, and with it
   the second budget on a point, which panics (`Bounds::budget`).
4. **A step with a strike on the chunk gives no verdict** (`Landing::of`'s own test, shared, no new
   number). DESIGN's "a blow is over by then" fails in a collapse: a blow reads n > 1, and the next
   falling chunk, kilojoules, meets a budget of tens of joules.
5. **Only matter whose row states a unit format is crushed.** DESIGN lets a whole board leave for one
   section's 90 J, and a board under a resting 295 kg chunk is already near its strength (DERIVED,
   about 40 MPa). Timber stays rigid under a press until its sections can part (DESIGN's slice 3).

Expect: this frees a tank standing on free chunks (trajectory 2, 51 % of its weight). It does not
free one standing on pinned pieces (trajectory 1, 49 %); that is slice 2.

## 2. The law

- **Who.** An awake, free piece of one chunk (the complement of the landing rule's
  `chunks.len() > 1`), with no `PendingSplit`, whose row states units. Not in a step where
  `Pins::get` finds it pinned, nor where a pinned body presses it down: a pinned body's rows have no
  give, so the reading is no true demand.
- **Load.** Its `ContactTransfers` points, normal and friction, in the rigid-acceleration frame
  (`accelerating_frame`), spin included: a falling chunk is asked nothing, weight needs no term. Do
  not read `gap`: it has an open defect.
- **Patches.** One per other collider; one per other BODY where that body is a loose piece, because
  `contact_reduction` keeps a rest's outline points on whichever chunks hold them.
- **Demand n.** The greatest of tension and shear over their limits, on the planes through each
  patch's point across the chunk's three axes, by the joints' own reading (`Edge::reading`), brought
  out as a function of patch, area and plane. Exact skip first: press × longest lever under the
  least section's moment.
- **State,** a server component every `DebrisPiece` requires from spawn: `Whole`, or
  `Yielding { taken }` in J. Whole turns yielding on the first verdict n > 1, never back. A strike
  withholds only that turn: a yielding chunk is bounded already and is read in every step.
- **Bound,** each step for a yielding chunk: the group is THIS step's pressing points on moving,
  unpinned bodies, lean 1, `most` = last step's impulse through such points / n; the budget is the
  work left. No group when last step had no press or n = 0 (`most` must be finite).
- **Work to break:** volume × Σ 1/(unit length + joint) over the unit's three lengths × the row's
  `fracture_energy`: 40 J for 0.16 m³ (DERIVED).
- **Work taken:** add `Bounds::work` of its points only if the group returned its whole bound (to
  rounding, a `Resolution`) **or the work taken reaches the work to break.** The second clause is
  load-bearing: a budget spent inside a step returns nothing for the rest of it, so the group falls
  short of its bound, and without the clause the budget is renewed for ever and the hull sinks in.
- **Leaves** when `Price::spent`, in the same tick, through the floor's own retirement.

## 3. Files, in the order of work

1. `src/construction/fracture.rs`, `fracture/bondsolve.rs`: a cut-only function sharing the edge loop
   of `Block::above` (which also builds a hull and allocates); the section reading. Pure, tested first.
2. `assets/materials/materials.ron`, `src/substances.rs`: the unit format, three lengths and a joint,
   `Unknown`, optional: absent means "not crushed whole", said in the type's doc. `fracture.ron` stays.
3. `src/avian_ext/reaction_bound.rs`: no change expected. Add the missing test, a budgeted point
   between two MOVING bodies; every budget test today stands on a static slab.
4. `src/debris/press.rs`, new, authority only. *Read* in `LandingSet`, parallel by piece: harvest
   `Bounds` (cleared at the next step's start), then the verdict. *Name* in the physics solver set,
   after `bound_contacts` (give it a set or `pub(crate)`), before `PrepareContactConstraints`, in entity
   order. No result depends on it (`deal` takes the least), but an unstated order panics as ambiguous.
5. `src/debris.rs`: `retire_below_floor` becomes the one retirement system with two causes, the floor
   first. Two systems would despawn one piece twice, and its assert panics.
6. `src/construction/breakage.rs`: `Event::Crushed(chunk, lay)`, `Fate::Dust` through the same arm of
   `Shape::apply`. `Event` is `Copy + Eq`, so `lay` is integers: position in mm (`i32`, never `Hole`'s
   saturating `i16`) and a quantized rotation. Refuse an outside chunk or a zero rotation where `Dust`
   is refused today. No entry for a chunk already dust.
7. `src/net/protocol.rs`: `PROTOCOL_REV` and the pin. `src/net/construction.rs`: the `HISTORY_LEN` doc's
   28 B and 0.9 MB, derived again. Readers of `Dust`: `src/net/server_stats.rs`, `src/net/loadtest.rs`,
   and `src/sandbox/wall.rs`, whose `_ => None` would drop the new event unseen.
8. `src/construction/view.rs`: units drawn from the entry alone (lay, chunk, layout), from its tick on
   the shared cursor. No collider, no motion. Cover and layer rules: `client-rubble-study-2026-12-23.md`.
   Land all eight together: without 6 to 8 a block blinks out.

## 4. Invariants, each with the mutant its test must kill (no tank, map or house in a pass condition)

| Invariant | Mutant |
|---|---|
| A press over its own rest's patch asks nothing, at any load | points read, not patches |
| A chunk in free fall is asked nothing | rigid acceleration left in |
| A yielding chunk returns no more than its capacity in any later step until it leaves | bound dropped at n ≤ 1 |
| The presser gains no upward speed in a step the chunk gives or leaves | the same |
| Two pressers together spend the chunk's work once | one budget a presser |
| A light piece beside a heavy presser keeps its share of the push | one group a presser at return / n |
| A yielding chunk is never let into the loose piece it rests on | points on all moving bodies bounded |
| A budget spent mid-step makes the chunk leave, that tick or the next (rounding's remainder) | a budget-cut group read as held |
| A press below capacity takes no work from a yielding chunk | all work counted |
| A blow that lasts part of a step turns nothing yielding | the step's whole impulse read |
| A pinned chunk, or one a pinned body presses, gives no verdict | either pin check dropped |
| A crushed chunk leaves once, also below the floor, and what rested on it wakes | two retirement systems |
| A joiner and a present client derive the same shape and lay | lay read from the carrier |

## 5. Fixture and runs

- *Local, targeted:* `scripts/serial-cargo test --lib --features dev_ui,bitprobe <module>` for `press`,
  `crumble`, `debris`, `reaction_bound`, `bondsolve`, `breakage`, `net::protocol`, `net::construction`,
  `substances`, and the tree guards.
- *Hosted, before and after, three nudged starts each:* the hall-ram heap; DESIGN section 8's junction
  drive; `e3-junction-shuttle.json` and `match-30-rubble-4.json` for the tick (mean at most 18.75 ms).
- *No tank near:* `e1-fell-3.json`, three houses felled, tanks 117 m off. Report the crushed count. A
  load over a chunk's strength for a whole step is an overload whoever applies it, falling masonry
  included: 18 of 472 departed chunks (MEASURED, one hosted run of `f7fa982f7`).
- *Report a crossing:* chunks turned yielding, chunks crushed, heap height before and after, belly time
  by free and pinned share, deepest hull overlap, highest upward hull speed, this law's own time.
- *Wrong law, stop and report:* a tank held for tens of seconds on FREE chunks over strength; the hull
  rising in a breaking tick; a flat slab on soil crushed by a belt.

## 6. Leave out

Timber; pieces of several chunks; joints under a press; any change to the pin; the block law's third
way; blows on lone chunks; bearing at a point; motion or treading of drawn units; run-time cuts. Name
in the module doc as StandIns: crushed matter bears nothing; two flat rests read as two points.

## 7. Corrections from the first review and runs

These win over sections 1 and 2.

- **Load** is what a contact carries through the whole step: its least substep's momentum times their
  count. It is a lower bound on what the point carried through the step, so it never invents a press.
  It replaces section 1's fourth point, a strike test on the point's own closing speed, which is zero
  where a blow comes down through a resting piece. It is no blow law: a blow that lasts a whole step
  reads as a press. Rejected: netting the momentum the bodies above lost (a walk up the stack), and two
  steps in a row (a grace period).
- **Bound:** the share of the presses' push that takes the chunk from what it is asked without them to
  its strength, the least over its sections, each read with and without them; none where one is past
  its strength without them. `pressed / n` charged them for the chunk's own weight. One line between
  the chunk's two overloads mixed two sections, the one its own weight asks most and the one the press
  parts: a slab returned 241, 439 and 415 N·s under three presses (MEASURED, a hosted test run). A
  step without a reading keeps the last bound.
- **Where the bound is off:** the reading without the presses scales the rests down and leaves side
  friction whole (a StandIn), so a chunk held up by its sides alone holds rigid past about twice its
  strength (DERIVED, friction 0.6 assumed: near-vertical sides, a length over about 3.3 times its
  height). Under a strong side squeeze the bound alternates between part of the true value and none;
  the bounded steps still count work, so the chunk is still crushed.
- **A group's bound** goes to its points by need, small needs whole and the large at one level. Cut
  alike, a 10 kg body beside a hull sank 0.2 m in 14 steps (DERIVED, a one-dimensional model). The
  level is per point: a 200 kg piece on one corner beside a hull on 16 points gets about 1.7 of
  28.8 kN and sank 35 mm before the chunk left (DERIVED, the reviewer's model).
- **Work** counts in the steps the group ends short (`Bounds::short`), which covers both clauses of
  "Work taken".
- **No skip:** it failed for nearly every loaded chunk. Only chunks a moving body presses are read.
