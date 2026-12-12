# The run face against matter it cannot move (#354), 2026-12-11

Subject: the game's track physics, how a tank track's face meets a solid it cannot move; game state
only. Read-only: nothing built or run. MEASURED: a cited report's run. DERIVED: arithmetic here.
READ: a cited file. LANE is commit `cf66e1248` and its report, DESIGN `pinning-design-2026-12-11.md`,
DOC `.agents/docs/design/track-model/track-contact.md`, AVIAN the fork's `src/dynamics/solver`.
Step 31.25 ms, substep `h` 5.208 ms, hull 57,000 kg (READ LANE, fixture data). Lines are LANE's.

## 1. The mechanism, verified

**What a row does** (READ AVIAN `contact/normal_part.rs:144-178`, `contact/mod.rs:158-186, 330-437`,
`plugin.rs:589-647`). Against a pinned or fixed body the hull's row takes the 48 Hz, ζ 10 softness:
bias 13.98/s, mass scale 0.971 (DERIVED from `softness_parameters/mod.rs:64-79`). The biased pass
asks a normal speed of bias × overlap, at most 4 m/s; positions integrate; the relax pass, one
iteration, asks zero normal speed and takes back up to what the row holds.
- **A lone row moves the pose and leaves no momentum.** It closes 35.6 % of its overlap a step
  (DERIVED: 1 − (1 − 0.971 × 13.98 × h)⁶): 66 mm of 186 mm and 56 mm of 156 mm, against LANE's 52
  and 41 mm (MEASURED). So the overlap is not solved at once: it is pushed out at Avian's rate,
  2.5 m/s inside a substep at 186 mm (DERIVED), again each step until gone. That is the 0.64 m shove.
- **Two opposed rows cannot both be relieved, so each holds a spring force.** The biased pass's
  fixed point is `m_eff · ω² · overlap` (DERIVED): 5.2 GN/m for the whole hull at 48 Hz. LANE's 0.2
  to 0.54 GN (MEASURED) is 39 to 104 mm of overlap at that stiffness. Its +44 MN imbalance is 8.5 mm
  of unequal overlap, and 24.1 m/s on 57 t over one step (DERIVED), against +23.3 m/s measured. What
  one relax iteration leaves of such a pair is not derived here.

**Why the overlap is there** (READ `run_face.rs`). The run collider is the droop outline's convex
prism (`:57-66`). Against a body that is not free, `datum` adds `stroke × max(n·out, 0)` to each
point's separation (`:296-313`); `stroke` is droop plus `bump_stop`, 0.1726 m (MEASURED LANE) +
0.200 m (READ `tiger_1.tank.ron:171`) = 0.3726 m. So the prism stands inside every pinned or fixed
piece the belt is on: 0.17 m with the tank at rest, up to 0.37 m at the stop (DERIVED). The narrow
phase gives a convex pair one normal, its shortest way out (READ DOC `:262-266`). A piece reaching
less far under the shoe's edge than the prism has sunk into it gets a normal across the link's:
`n·out` and the shift are zero, the row is rigid at the full overlap, and `bound` skips it
(`:248-250`). Brick 2 reached 186 mm (156 mm static) under the edge (MEASURED LANE).

## 2. The premise: wrong in kind

"Against a pinned or fixed solid the face's row answers from the travel's end, as the stop answers
ground."
1. **The stop is a shape, and the premise gives it a depth.** The stop answers ground with its own
   outline, the compression pose's hull (READ `rig_geom.rs:614-626`), which reaches ground from
   outside: its normal is one of its own faces and its overlap is small. The premise keeps the droop
   prism's normal and moves one scalar along one direction. The two agree only while the normal is
   the link's, and with no row until 0.37 m of sink the two solids are always far inside each other.
2. **The row is a second copy.** The stop already meets loose pieces (READ `bump_stop.rs:219-228`),
   and the sampled support already carries a pinned or fixed piece (READ `contact.rs:833-843`).
   LANE's own test says a run meeting what the support carries "would carry it a second time"
   (`run_face.rs:349-352`). The stroke shift cancels that along one direction only.
3. **DOC named the case and its outcome:** "a piece under the shoe's edge whose least overlap is
   sideways, an artefact of one normal per convex pair whose truth is the radial law", where a
   "rigid cap would eject by their lateral overlap the pieces" (READ DOC `:288-291`). LANE's cap is
   rigid and its pieces cannot move, so the hull is ejected instead.

## 3. The formulation: matter the track cannot move is standing matter to the whole track

**The law.** A track has three surfaces, each answering along its own normal:
- *the belt's outer face*, sprung: the sampled support's spring through the travel (`forces`);
- *the travel's end*, rigid: the stop's own collider, radial at the compression outline and lateral
  above it (`bump_stop`);
- *the shoe's edges*, rigid and lateral: the side slices from the stop down to the rest face,
  standing only where the belt has not risen (READ `stop_contacts.rs:77-104`).

Standing construction meets exactly these today (terrain the first two: a slice never meets it,
READ `bump_stop.rs:29-31`). A loose piece that is pinned, frozen or kinematic meets exactly these
too, and **the run face makes no row with it**. The run face is the same belt face read as a solver
row, for matter that cannot return the load: a free piece, from the belt's `lift`, clamped at its
station's law, as LANE has it. That clamp is the support's own spring and damper at that overlap
(`run_face.rs:270-277`), so the force changes hands at one value when a verdict flips.

**Data.** None new: `ride_frequency`, `bump_stop`, the shoe's measured faces, the calibrated law.
**Deletes.** `RunFace::stroke`; `datum`'s arm for bodies that are not free; the body and pin checks
in `bound` and `datum`; the module doc's second bullet; DESIGN section 1's premise sentence.
**Adds.**
- In the pin's commit (`NarrowPhaseSystems::Last`, before `reduce_contacts`): a run face's manifold
  with a body that is not free keeps no points, and a side slice's with a free piece keeps none.
  Avian prepares no constraint for an empty manifold (READ AVIAN `plugin.rs:749`): no fork line. The
  pairs stay touching, so tank and pile stay one island; LANE's four sleep tests are the guard.
  *As built (2026-12-12):* the rows are dropped once Avian has prepared them (`run_face::assign`),
  and the contact graph keeps every point. An emptied manifold is stored so into a sleeping island,
  and a tank a contact wakes is read after the pin, so its pile would wake free with no run row to
  meet it; and `datum` found rows by a handle that counts manifolds, not prepared rows (slice-1
  report, owner-go section).
- `side_plate_layers` gains `Layer::Debris`; `piece_layers` gains `Layer::TrackSide`. The slice's
  rule is unchanged: a piece under the edge strip raises that edge's `rise`, and the slice bears
  nothing at or under it (READ `forces.rs:1181-1188`, `stop_contacts.rs:99-103`). So a slice bears
  only on a piece standing beside the shoe, which it reaches from outside.

**What it leaves open.**
- *R1, a rigid face found inside a piece at a flip.* The stop's row on a free piece is soft at the
  piece's mass: one station's 12.4 kN sinks it 58 mm into a 9.4 kg piece (DERIVED, 24 Hz), and an
  earlier tree had a piece 0.21 m inside the stop (MEASURED, `pinned-piece-build-2026-12-07.md:196`).
  Pinned so, the row moves the hull's pose 35.6 % of the overlap a step, with no momentum unless
  another immovable row opposes it. LANE has this too. It is the one deep overlap left.
- *R2,* a free piece that cannot leave, under the clamped face or between the stop and pinned matter
  (DESIGN risks 2 and 3), and *R3,* the stop's press on a pinned piece, which is in neither the
  pin's wrench nor its deliveries: not this law.

## 4. The design's remedy, on merit: the stop as the support law's last slope

- **For.** A real travel ends on a stop with a rate. The slope would make contact along the link's
  normal a law at every depth, with no 5.2 GN/m row, and so close R1 there.
- **It does not reach what was measured.** Both failures are rows across the link's normal, which
  carry no stroke term (`run_face.rs:313`): with the slope added and those rows kept, the stack
  still shoves and the heap still squeezes; with them gone, section 3 fixes both.
- **Its number is `Unknown`** (READ DESIGN risk 3), so authored today it is tuned. **And the step
  bounds it:** the sampled law is explicit, stable while `dt²k/m + 2dt·c/m` stays under 4 (READ
  `rubble.rs` module doc): under 233 MN/m for the whole hull (DERIVED, 4m/dt²), 72 times today's
  3.24 MN/m (DERIVED, m·g over the droop), less at one corner.
- **Verdict:** a separate change, since it alters every hard landing, for when the rate has a
  source and R1 is measured as the next failure. Not the answer to this one.

## 5. Predicted effects

**The stack** (fixture 1c, both arms). The hull lands its stop on the board with that side 0.101 m
above rest (DERIVED: top 0.301 m, READ LANE, less `bump_stop`), its stations there at full travel,
26.8 kN each (DERIVED: 72 kN/m, READ DESIGN, × 0.3726 m). *Believable:* parked on the stack,
sideways travel under the 156 to 186 mm the bricks reach under the shoe. *Absurd:* parked on the
ground; a sideways row on a piece under the belt; that side more than millimetres under 0.101 m.

**The heap** (fixture 3). The squeezing rows do not exist. *Believable:* a rise between DESIGN risk
1's bounds, 0.34 to 0.58 m and the fixed heap's 0.94 m (MEASURED there), nearer the upper end; a
hull no faster than its drive speed plus a fall from the crest, 4.3 m/s (DERIVED, √(2g ×
0.94 m)). *Absurd:* a hull past that; a rise past 0.94 m; two immovable rows opposed across the
hull. *Not predicted:* the pieces' speed line. LANE's fast pieces "were flung earlier", cause not
traced: if the launches flung them it clears; if not, R2 is next.

**The two moved tests.** Neither holds a run-face row against immovable matter, so both should stay
at 40.4 mm and 0.00549 rad/s, red until traced on their own; if either moves, section 3 touched
something not read here. *Absurd ends* are the tests' own: a held brake sliding its substeps' free
slide, 19.8 mm; a roll kick still above 1 % of itself, 0.003 rad/s, in its third second.
- The brake fixture is a tetrahedron with a `BeltFace` and no `RunFace` on a static slab (READ
  `sim.rs:1465-1491, 1956-1974`): a stop on fixed matter, which section 3 leaves alone.
- The roll test parks on the map's ground, which no run meets (`run_face.rs:84-86`); whether loose
  pieces lie at its spawn was not checked.

## 6. Server cost

Not measured. By count: each run row on a body that is not free is solved in 12 passes a step today
(DERIVED: 6 substeps, two passes) to carry nothing, and goes. The deal is the walk of each face's
pairs that `datum` makes now (`run_face.rs:296`). Four slices a tank now pair with the loose pieces
in their bounds: fixture 3's stage timers read that. A tank's deal writes only its own faces'
pairs, so tanks run apart and commit at the pin's boundary.

## 7. The cheapest refuting fixture

Fixture 1c's static arm, "bricks fixed": 10 to 35 s a run, bit for bit repeatable (MEASURED LANE).
Static pieces are never judged, so it tests the face law without the pin.
- **Before any build:** list the stop's rows on the stack at t161 to t167 in the existing trace.
  Section 3 predicts none sideways; one there refutes it at no cost.
- **After the build:** the hull parks on the stack as section 5 says. If it is still shoved off, the
  shove is the stop's or a slice's, and they do not reach immovable matter from outside as claimed.
- **Then** the loose arm, fixture 2, and fixture 3 with a pivot, where slices first meet pieces.

## 8. The standing ban, item by item

- *No rule that makes a contact stop answering.* **The item for the owner to rule on.** By the
  letter, a manifold loses its points by a rule. By substance, every pair of track and matter is
  answered on each surface the track has there. LANE's law already made this row answer nothing
  across the travel (J 0 at 186 to 276 mm, MEASURED), and main lets no run meet what the support reads.
- *No phasing.* The stop meets every layer, and the slices now meet pinned pieces as they meet
  standing construction. The band from the rest face to the droop face has no lateral face, as now.
- *No tuned number; no size or count limit.* None added, one cache deleted; the slices keep their
  two `Resolution`s (`stop_contacts.rs:45-51`).
- *No admission by type or mass.* The deal reads the pin's verdict and whether Avian can move it.
- *No damping, decay, threshold or grace period.* The deal follows the step's verdict and keeps no
  memory; the hand-over is continuous by the shared law, not by a ramp.
- *No row against immovable matter is clamped.* The rows left on it are the stop's and the slices',
  Avian's own. The clamp stays on free pieces only.

**Decision.** The premise is wrong in kind. Delete the run face's rows against pinned and fixed
matter, and let that matter meet the track as standing construction does: the support's spring,
the stop, the side slices. The stop's last slope waits for a sourced rate and for R1 to be measured.
