# Belts on ground and on loose pieces: one displacement and one load budget per link (design, 2026-12-03)

Subject: the game's track model, how a tank's belts bear on ground and on loose building pieces.
Game state only (a hull, belts, loose brick pieces, standing construction, ground). This is a paper
design for issue #354. It builds nothing and ships no code. Finished 2026-12-04, with the hosted
re-run of that morning folded in.

Sources, by short name:
- TC: `.agents/docs/design/track-model/track-contact.md`; ADR-0041:
  `.agents/docs/adr/0041-track-contact-channels.md`.
- K0: `.agents/scratch/loose-piece-strength-k0-2026-12-03.md`; DIAG:
  `.agents/scratch/tank-held-by-rubble-2026-12-03.md`; REV:
  `.agents/scratch/loose-piece-strength-review-2026-12-03.md`; DESIGN:
  `.agents/scratch/loose-piece-strength-design-2026-12-03.md`.
- CAP3: `.agents/scratch/capacity-rerun-2026-12-03.md`; SUB:
  `.agents/scratch/belt-law-per-substep-design-2026-12-01.md`.
- TANK: `assets/tiger_1/tiger_1.tank.ron`, the seed tank. Its numbers give scale here and are
  fixture data, never the spec.

Every number is MEASURED with its file, or DERIVED with a `W` number that points into "Worked
numbers" at the end.

## The answer

**What changes.** A tank's track hangs below the hull on its suspension. On a road the track hangs
down about 17 cm before the road catches it, and the tank's weight then presses it back up to where
it rides. Today the game knows this for ground and for standing walls, but not for loose rubble:
against a loose block the track only starts to push once the block has come all the way up to where
the track rides on a road. So on a heap of rubble the tank sits about 17 cm too low, its underside
lands on the blocks before its tracks have taken hold, and the tracks spin. The fix is one rule for
everything: each track link hangs down as far as it can, rests on the highest thing under it, and
carries what its spring carries at that height, whether that thing is road, wall or loose block. A
second, smaller part removes a stand-in spring on the track's sides: beside a track link there is
steel, and a block pushed against it meets steel.

**What the player will feel.**
- On a heap of rubble the tank rides up to about 17 cm higher, as high as it would on ground of the
  same shape. Its tracks reach the rubble before its underside does.
- It should rest on its underside less often on large rubble. On the test drive through the big
  hall, a rough version of this change took the tank from held for 20 to 40 seconds to held for
  1 to 3 seconds on the game's current brick (MEASURED, K0). On the stronger brick the owner asked
  for, it still stuck on two of three drives, so this is not the whole of that problem.
- On a road with a few bricks on it, nothing changes: the track already rides where the road holds
  it.
- Coming off a heap the tank falls from higher, so the landing is heavier.

**What could go wrong.**
- The landing off a heap may feel too hard. A first attempt at this on 2026-11-14 measured harder
  landings and was taken out within the hour. My reading is that most of that was the tank simply
  riding higher, and the rest was never pinned down (section 2).
- The exact version may free the tank less than the rough version did. The rough version counted
  some support twice where rubble lies on a standing stub of wall. The exact one does not.
- A tank that no longer sticks drives back and forth through the hall and may bring more of it
  down. More loose pieces awake is what costs the server most. Whether the change saves or costs
  server time is not known, and a count that settles it is running now (section 4).

**What is not known.**
- Whether the 2026-11-14 attempt really made heave and slow crossings worse, or whether twelve
  drives were too few to tell. One count answers it before any of the law is built (section 2).
- How the tank rides and lands on real heaps. The owner judges that by driving.
- How often the tank still rests on its underside afterwards. The owner's expectation is that it
  may happen and should be rare. This design removes one cause and does not promise never.

**Decision.** Build in this order: first put back the measuring drive that issue #354 asks for
(it was deleted from the code on 2026-11-15) and run it on today's game against the rough version
that already exists; then the reach and the shared budget; then the sides. By the brief's own bar
the design is not ready to build past that first count, and that count is what makes it ready.

## 1. The law

### Terms

- **Link**: one pitch of belt, with its outer face. The soft run already reads its collider as
  links of the belt's pitch (`soft_run::SoftRun`). The sampled support reads the same belt at 48
  stations a side (`forces::CONTACT_RESOLUTION`), about two links each on the seed tank (W6). Both
  carry the same law per metre of belt, `k'` and `c'` (`forces::SupportLaw`).
- **Band**: under a ground-facing link, the space its outer face can occupy: from the droop
  envelope, one local free travel outside the rest face (`envelope::wheel_travel_knots`; full
  under the road wheels, tapering to zero at the sprocket's and idler's centres), in to the
  compression wrap where the stop bears (`rig_geom::RigGeom::hard_stop_polyline`). On the seed
  tank 0.1726 m of droop (MEASURED, K0) and 0.200 m of bump (TANK): 0.3726 m (W7).
- **Displacement** `x` of a link: how far its outer face stands in from the droop envelope, along
  its outward normal. A link is a rigid plate on a spring, so it has one.
- **Budget** of a link of length `l`: `k'·l·x + c'·l·dx/dt`, never pulling. This is the sampled
  support's law (`forces::support_load`), per link.
- **Fixed support**: what the sampled support reads: terrain, standing construction, map blocks,
  another hull (`rubble::RubbleQuery::supports`). **Loose piece**: a body on `Layer::Debris`, which
  the soft run meets (`soft_run::run_layers`).

### Statement

1. A link's displacement is that of the deepest thing under its footprint, whatever it is.
2. The link's budget at that displacement is all the support the link gives the hull. Nothing
   under a link adds a second spring.
3. Fixed supports draw from the budget first, through the sampled support, exactly as it applies
   its force today. Loose pieces share the remainder through the soft run: the link's whole law at
   the piece's depth, less the force the fixed supports are applying to that link this tick.
4. A link's spring acts only along its normal. Beside a shoe there is no spring: lateral contact
   is steel.

In symbols, for one link, with `D` the load the sampled support applies on it this tick (spring
and damper together) and `x_p` the deepest loose piece's intrusion from the droop envelope:

    force on the hull from fixed supports:  D                       (unchanged)
    force on the hull from loose pieces:    max(0, k'·l·x_p + c'·l·dx_p/dt − D)
    total:                                  the link's law at max(x_p, D's depth)

The piece's part is an ordinary compliant contact on today's seam
(`avian_ext::compliance::ContactCompliance`): stiffness `k'·l`, damping `c'·l`, and a rest length
that holds the subtraction. Writing `g = D / (k'·l)` for the depth the fixed supports hold the
link at (the **drawn depth**), the contact bears `k'·l·(x_p − g)` at the step's start. Within the
step the sampled force is frozen and the contact carries the whole tangent stiffness and damping,
so there is one spring and one damper per link, not two.

### Who may load a link, and how they share

| What is under the link | Read by | What it takes |
|---|---|---|
| terrain | sampled support | what the sampled law gives it, as today |
| standing construction, a map block | sampled support | the same; its reaction goes into its load reading, as today |
| another hull, a launched turret | sampled support | the same; its reaction is an impulse, as today |
| a loose piece lying on terrain | soft run | the remainder past what the terrain draws on that link |
| a loose piece lying on standing construction | soft run | the remainder past what the construction draws |
| a loose piece on other pieces | soft run | the remainder; the pieces below carry it through their own solver contacts |
| two loose pieces reaching one link | soft run | the remainder, split by their depths past the drawn depth (today's split, `RunContacts::solve`, on those depths) |
| anything past the bump travel | the stop | rigid contact, as today |
| a piece beside the shoe | no link: the run's side face and the stop, as steel | rigid contact; nothing from any link (below) |

Why fixed supports draw first: the sampled support has applied its force for the tick outside the
solver before the solver sees a piece, and it cannot be taken back inside the solve. The order
makes the hull's total the rigid link's own at the deepest surface, for any coverage: a piece under
a third of a link and ground under all of it gives `k'·l·max(x_p, g)`, once.

### How it is read on today's code

Five edits, none in the engine fork, none to a replicated type.

1. **Reach, built at spawn.** `SoftRun` gains a reach per link: the travel profile at the link's
   middle where its outward normal points below the hull's horizontal, zero elsewhere. The profile
   and the ground-facing test are the sampled support's own (`envelope::wheel_travel_knots`,
   `forces::collect_column_contacts`). It is construction data read at spawn (ADR-0014).
2. **The look distance.** The run's collider keeps its shape, the rest belt's outer outline
   (`soft_run::RunShape::build`), and carries Avian's `CollisionMargin` at the largest reach of its
   links. Verified in `vendor/avian3d-0.8.0-overmatch/src/collision/narrow_phase/system_param.rs`
   and `collider_tree/update.rs`: the margin widens the contact distance and the collider's bounds
   and is added to every point's penetration. It is how the narrow phase is asked to report pieces
   in the band. It is not the law.
3. **Admission.** The margin is the same in every direction and the reach is not, so the world's
   contact hook (`stop_contacts::WorldContacts::modify_contacts`, which already runs for every
   run) keeps a point of a run's contact only if the law can bear on it: either it truly overlaps
   the rest-face solid (penetration less the margin above zero), or it lies under a ground-facing
   link within that link's reach, on a contact whose normal lies in the side plane. Everything else
   the margin reported is space where no link can be: beside a shoe, above the top run, round a
   corner. A pair with no point left is not touching (verified: the hook's return sets the pair's
   touching flag, and warm-start matching runs after it), so it makes no constraint and joins no
   island. This drops no contact that answers: a compliant point bears nothing at or outside its
   spring's free length, so these points never answered.
4. **The drawn depth.** `forces::LinkRise` gains one field: the load the sampled support applied
   on that link this tick over `k'` times the link's length. It is written where the patch loads
   are summed (`forces::collect_column_contacts`) and travels with the rise in `sim::TrackRise`,
   under that component's existing staleness rule (stale only in the step that wakes its tank).
5. **The reading.** `soft_run::read_runs` reads the owner's `TrackRise`. In `RunContacts::read`
   a link's depth becomes its overlap as today, less the margin, plus the link's reach, less the
   drawn depth at the link's middle; a link keeps what is above zero. The sharing, the rest length
   and the laws handed to the solver are today's (`RunContacts::solve`, `shared`).

One timeline (ADR-0037): the change is the authority's. A replica spawns no soft run
(`bump_stop::spawn_replica_track_colliders`) and derives nothing from the support law, so no wire
type moves. The client's drawn belt already droops onto drawn pieces (`track::view`), so after the
change the simulated tank stands where the drawn belt says it does.

### Where radial support ends and lateral contact begins

- **Radial** is matter under a link's footprint, inside the shoe's lateral faces, anywhere in the
  band. It loads the link along the link's normal, by the law above.
- **Lateral** is matter outside the shoe's lateral faces pressing on the shoe's side. It loads no
  link. It reads steel: a rigid contact, Avian's stock one, which is what a run's contact is when
  no law is handed to it (`soft_run::RunContacts::solve` says so of `None`).
- The steel stands where the shoe's side stands, from the link's outer face up. Above the
  compression wrap the stop already gives it (`bump_stop`, `Layer::Vehicle`, meets every layer).
  In the suspension band the run's own lateral face gives it, admitted as the side slices are
  admitted against standing matter: not in the band the belt has risen out of
  (`stop_contacts::BeltFace::stands_at`, read from `forces::LinkRise`).
- So the cap spring goes and nothing replaces it: a run's contact on a lateral face takes no law.

Why this is now possible, when TC rejected a rigid lateral face for pieces: TC's objection is that
a rigid face would eject, by their lateral overlap, the pieces the soft run leaves inside the
solid. Today a piece that carries a link stands up to one free travel inside the rest-face solid
at rest, because the spring only starts there. Under the new datum a piece that carries a link at
rest stands at the rest face, as ground does. What is left inside the solid is a link's
compression past rest, which is transient. The datum change removes most of what a rigid lateral
face would have ejected. How much is left is the count slice 2 rests on (section 7).

Two things stay open, and slice 2 is gated on them. Both need a link compressed past rest by more
than a piece's lateral overlap.
- A piece under a shoe's edge whose least way out is sideways is in truth under the shoe (TC, "The
  cap law"; #378). The rigid face pushes it out from under the edge by its lateral overlap, where
  the truth is that the shoe rides up on it.
- Two immovable pieces under opposite edges of one shoe would give two opposed rigid contacts,
  the pinch TC measured on standing stubs.

Considered and not taken: the side slices meeting loose pieces while the run drops its lateral
contacts. A piece deeper inside the shoe than a slice is thick would then meet nothing until the
stop.

### How each of #354's two limits disappears

- **The datum.** Both channels now start bearing at the droop envelope, and a link bears once. A
  hull on a broad loose slab `h` high rises `h`, as on the same slab fixed (section 6 gives the
  allowance). A tank carried on pieces alone rides at the height it rides on ground.
- **The cap law.** No contact carries "one link's law outside the links' budget". A slab against
  the shoe's side brings no spring, however it is split, because it draws from no link.

### The instrument arm: what it got right and wrong

The K0 arm (`cbdb2b910`, on a lane branch, never merged) is this law's reach with four errors.

Right:
- The solid stays at the rest face, so the narrow phase's choice of face for an overlapping piece
  is today's.
- A ground-facing link reaches by the sampled support's own travel profile.
- A piece on the ground carries only its excess past the ground.
- It needs no new query against loose pieces.

Wrong:
- **Its dead band reads the terrain field only.** Over standing construction, a wall's stub or a
  floor, the sampled support still loads the construction and the arm gives the piece on it the
  whole reach: the double count #354 is about, kept for that case. Here the subtraction is what
  the sampled support applied, whatever it applied it to.
- **Its reach is rounded.** The margin is a sphere's, so a piece below and beside a shoe's edge is
  reached diagonally. Here a reach contact must have its normal in the side plane.
- **It keeps every point the margin reports**, with a zero law. Verified in the vendored narrow
  phase: a pair that keeps any point is touching. So with the arm every piece within 0.1726 m of a
  run in any direction is a touching pair of its tank. Here those pairs are not touching.
- **It keeps two dampers** where ground and a piece bear on one link: the link's whole damper on
  the piece, and the ground's own. Here the drawn load includes the damper.

### What the law leaves, named

- **The fixed supports keep what they apply.** Under a link that a piece has lifted, the ground
  still takes its drawn load and the piece takes only the remainder. The hull's total is right; the
  split between the piece and what it lies on is not. On the seed tank the ground can hold back up
  to 77.7 kN per metre of belt from a piece lying on it (W4). The belt's grip follows the same
  split: the sampled support's belt elements keep gripping ground under a lifted link, as today.
  On a heap, where the ground is out of the band, the piece takes everything and nothing is
  mis-split. The form that removes it is rejected below.
- **Reach exists under a face, not beside it.** A piece whose nearest matter to the shoe is beside
  the footprint is not reached until it overlaps the solid: one normal per convex pair (TC, "One
  face per piece", and #378).
- **One rest length per contact.** Points of one contact on links with different reach or drawn
  depth share one rest length, so the contact's total is the links' own and its centre of pressure
  is approximate (TC, "The law within a step").
- **Partial coverage** stays as TC states it: the sampled support is a column quadrature, a link
  on a piece is a rigid plate.
- The wake step runs without the tank's sampled forces and on the last pass's drawn depth, as it
  already runs on the last pass's rise (`sim::TrackRise`).

### Rejected forms

- **Moving the collider to the droop envelope** (the 2026-11-14 build). It gives the reach its
  exact shape and no margin. But the solid then stands up to one free travel below every
  ground-held link, in space the link does not occupy. The narrow phase answers "which way out of
  this solid is shortest", so for a piece near a shoe's edge the answer turns sideways much more
  often: the zone where the lateral way out is shorter than the radial one widens by the drawn
  depth, up to 0.1726 m (W11). Those contacts are then lateral contacts with matter that is in
  truth under the shoe. It would need its own contact source to be right, a larger build, and it
  is the one build of this law with a bad measurement against it.
- **The deepest surface owns the link** (the fixed supports yield their spring, damper and grip on
  a link a piece holds). It is the truer split of the load. It needs the driving pass to know
  where loose pieces stand before it applies its force: either a second geometric reading of every
  nearby loose piece per tank per tick, on the path that is the server's first limit (CAP3), or
  the last tick's contacts, one tick late (the spike `7ab1a9893` built that; no measurement of it
  is on record). It would also take the belt's grip on ground away under thin rubble, with no
  crushing or bedding law to stand in for what a real brick does under a track. What would bring
  it back: the loose-piece strength counts (REV, K1') needing the true load on a piece that lies
  on ground under a belt, or the belt law moving into the substep loop (SUB), where the narrow
  phase's reading comes before the sampled force.
- **The margin with no admission** (the arm). Its errors above.

## 2. Why the 2026-11-14 attempt measured worse

### What was built

Three commits on 2026-11-14, and three spikes before them:
- `50527c41b` (17:23): the per-link law at the rest face. This became the shipped behaviour.
- `7c975fed0` (18:45): "a soft run's datum is the droop envelope, past the ground's own
  intrusion". It did five things:
  1. Moved the run's collider and its `BeltFace` outline to the droop envelope (the route's points
     pushed out by the travel where they face down, then the convex hull).
  2. Exported, per sprung station, the ground's intrusion as the sampled support's elastic load
     over `k'` times the station's length (component `SupportIntrusion`), read at each link by
     interpolating in hull `z`.
  3. Kept, per link, the piece's depth less that intrusion. A contact whose normal was more lateral
     than radial counted its whole depth, with nothing subtracted.
  4. Handed the solver a secant spring (stiffness times the kept area over the contact's overlap),
     because the compliant contact had no rest length then, and the link's whole damper whatever
     the ground's share.
  5. Deleted every point of a contact the ground out-reached (`Law::Clear`).
- `78790f519` (19:08): the revert, 23 minutes later.
- Before them: `e57d82ee1` (run at the rest face), `8170ebf73` (arm `preload`, the datum at the
  envelope), `7ab1a9893` (arm `spring`, the deepest of ground and pieces carries the station). I
  found no measurement of the last two in any document or commit message.

The probe at that commit ran 12 starts per case by default, unpaired, on the settled house heap of
`rubble_climb`: a pull and a pivot from rest, a straight crossing at full pedal (25 s bound), and a
crossing at 0.3 pedal (40 s bound). Which statistic the quoted figures are (median, mean or worst)
is not on record.

### What was measured, and my reading of each line

| Finding (MEASURED 2026-11-14; TC and the revert's message) | Reading |
|---|---|
| hull rise 0.15–0.18 m to 0.26–0.39 m | The datum working: plus 0.11 to 0.21 m against a free travel of 0.1726 m. Not a defect. |
| a tank asleep on pieces no longer woke on drive demand | A rest judgement: the tank slept while its pitch still settled, and the park lever held both belts. Today drive demand wakes a tank before any trial (`sim::wake_driven_tanks`; TC, "Rest"). The test is on main (`a_tank_asleep_on_loose_pieces_wakes_on_drive_demand`). Cause removed since; a builder confirms it stays green. |
| straight drive's heave peak 14.9 to 24.1 m/s² | Mostly the higher ride. A hull that comes down from twice the height lands harder by the square root of the ratio: 1.40 of the measured 1.62 (W9). The rest is not explained and is inside the spread: the same reading on the rest-datum build a day later, at 48 starts, has quartiles 12.0 and 25.4 (MEASURED 2026-11-15, TC), and a difference of 9.2 between two medians of 12 is about 1.8 standard errors on that spread (W10). |
| creep crossings 5 of 12 to 2 of 12 | Not distinguishable from chance: p = 0.37 (W8). It was also measured under a gear law replaced a day later, which alone moved this count from 3 of 48 to 21 of 48 (MEASURED 2026-11-15, TC). |
| stop's lift share fell to 0.21–0.25 | The runs carrying more. Later rest-datum reading: 0.33, quartiles 0.26 and 0.51 (MEASURED 2026-11-15, TC). |

### What the owner was asked

Nothing that day. The revert's message names its cause: "Avian's soft contact has no preload
term, so the envelope datum reached the solver as a secant stiffness". The rest length that
supplies that term landed the next day (`9e23cfd32`), and the envelope datum was never run again
with it. The same day `c0db6cc0b` wrote the collision-margin build into TC with "it moves the ride
height on heaps, so it goes to the owner first". No answer is recorded in TC, ADR-0041 or #354
(which has no comments). The owner's 2026-12-03 expectation (DESIGN, section 9) is about resting on
the underside, not about ride height.

### Candidate causes, each with the one measurement that confirms or excludes it

| # | Cause | In this design? | The measurement |
|---|---|---|---|
| A | The higher ride itself: heave peak follows the square root of the rise (W9). True of any correct datum. | Yes, by intent | Per start, rise max against heave peak, both arms on one plot: one curve or two |
| B | Too few starts, unpaired (W8, W10) | n/a | The same cases at 48 paired starts |
| C | The solid moved into the band: lateral contacts with matter under the shoe (section 1, "Rejected forms"), counted at whole depth | No: the solid stays | Share of a run's contacts read on a lateral face, per start, on `7c975fed0` and on its parent |
| D | Two dampers on a link ground and a piece share | No: the drawn load holds the damper | Hull overshoot settling onto a slab on ground, loose against fixed |
| E | Points deleted and remade as a piece crossed the ground's reach, each remake a cold start | No: admission is by geometry and does not follow the ground's reach; a point in the dead band stays, inert | On `7c975fed0`, contacts changing between cleared and bearing per second in the creep case |
| F | The secant: at most 8.4 % less damping (DERIVED, TC) | No: rest length | None needed; bounded |
| G | The belt against pieces was a prescribed conveyor with unlimited momentum then (TC, "What was rejected"), and the friction warm-start fault was open (fixed in `48b3f288e`) | No | Any run on today's code |
| H | The gear law decided the creep crossing and was replaced on 2026-11-15 | Today's law | Creep crossings with the gear at each stall recorded |
| I | 64 Hz then (TC's tables), 32 Hz with six substeps now (CAP3), and Avian 0.8 | Today's | Any run on today's code |

### Where this lands

I can say why the hull rose, why the wake was lost, and most of why the heave peak rose. I cannot
say what the rest of the heave was, or whether the creep crossings fell at all: the record cannot
show that they did. By the brief's bar that is not ready. The count that makes it ready needs none
of the law built:

**C0.** Restore the soft-run probe (`git show f3f68b22f:src/headless_test/track_scorecard/soft_run_probe.rs`,
deleted in `2665f22b7`) onto the K0 arm's branch and port it to today's seams. One binary then
gives both arms through the arm's own switch, so every start is paired. 48 starts per case, four
cases, arm off and on.
- Report per case: rise max, heave peak and rms, the stop's lift share, reversals, crossed or not
  with the gear at each stall, slept after stopping; paired medians with bootstrap intervals, as
  TC's 2026-11-15 table.
- **Ready** if the creep crossings' paired interval includes zero or favours the arm, and the
  arm's heave peaks lie on the rest-datum curve of peak against rise (cause A) or their paired
  interval includes zero.
- **Not ready** if crossings fall with an interval that excludes zero, or the arm's heave peaks
  stand above the curve. The arm carries causes D and the margin's ring and not C, E, F, G, H or I,
  so the next step is then slice 1 on its lane with the same run as its gate, since slice 1
  removes D and the ring. If slice 1 shows the same, the datum itself is what crosses less, and
  the design comes back with that as its question.

## 3. What goes

Slice 1 (the datum):
- TC, "Known differences", the bullet **The datum**, with its account of the collision-margin
  proposal; replaced by the law's paragraph and the properties named in section 1.
- `src/track/soft_run.rs`, module doc: "The datum is the rest face, so a piece's force adds to the
  ground's under the same belt, which the sampled support carries: a limit (#354)".
- The expectation in `track_scorecard::every_stretch_of_a_run_on_loose_pieces_carries_the_running_gears_law_once`:
  its bounds are `k'·d` over the belly, from the rest face. Corrected to the link's reach plus `d`,
  read from the run's own links. The test stays.
- Speculative points of a run's contact that lie outside the band. Today they are kept with a law
  that bears nothing; they are no longer kept.
- `.agents/lenses/backlog.md`, row `driving-22` ("the hull high-centred on loose pieces ... no
  missing law found"): it names `src/track/soft_run.rs`, so the lane closes it or restates it. The
  missing law is this one for main's brick row. For the stronger row it is not the whole cause.
- Nothing of the arm: `ReachArm`, `Reach`, `HOLDARM=reach`, `hold_trace::reach_margin` and the
  exposed `TrackGear::travel_knots` live only on the lane branch at `cbdb2b910` and go with it.

Slice 2 (the sides):
- `soft_run::Face::Cap`'s law: the arm of `RunContacts::solve` that hands a cap contact one link's
  stiffness and damping, and the `StandIn` in the variant's doc. A cap contact takes no law.
- The test `soft_run::tests::a_cap_contact_carries_one_links_law_outside_the_links`.
- TC, the bullet **The cap law**; the cap sentence in `soft_run.rs`'s module doc ("A contact on a
  lateral cap carries one link's law along its normal, outside the links' budget").
- `stop_contacts::Bearing::Whole`'s doc, "a stop or a run": a run's lateral face follows the band
  admission and gets its own case.
- Nothing about the side slices: they still meet no loose piece.

After slice 2:
- ADR-0041: the amended sentence "the run's datum is the rest outer face, so a tank carried on
  pieces alone rides lower than on ground", and "datum" in the consequence that calls the datum and
  partial-coverage differences named properties. Partial coverage stays named.
- The probe, again: it is the lane's instrument and has no user once slice 2 reports.

No flag, environment variable, feature or constant is added by the law. The one tolerance the
admission needs is the roundoff of a unit normal carried into the hull frame, which
`stop_contacts::LATERAL_NORMAL_MIN_X` already states as a `Resolution` with its reason.

## 4. Server cost and saving

### What can be derived

- **No new query against loose pieces.** The driving pass still reads no collider a run meets.
  It gains one division per link.
- **Open ground: no change.** A run pairs only with `Layer::Debris`, so with no loose piece near
  there is no pair, margin or not. 30 tanks on open ground read 0.74 ms in belt contacts and
  0.41–0.42 ms in driving on the host (MEASURED, CAP3); those two should read the same after.
- **Candidate pairs.** The margin widens each run's bounds by 0.1726 m all round, so the narrow
  phase computes more run-against-piece pairs and the hook then drops the ones outside the band. A
  pair the hook rejects keeps no cached miss (verified in the vendored narrow phase), so it is
  computed again every step. At 0.84 µs a pair (MEASURED, CAP3, E3 on main), 50 more pairs a tank
  cost 42 µs a tick (W13). The pair count is `Unknown`: the candidate count of run colliders before
  and after, on the junction drive, settles it.
- **Bearing contacts added.** Pieces under drooped links within reach now bear where today they
  hang clear. That is the point of the change, and it is bounded by the pieces under the two
  footprints, four points a pair. At 3.02–3.06 µs a constraint a tick (MEASURED, CAP3), 20 more
  contacts a tank cost about 61 µs (W12). The count is `Unknown`: 14.8 bodies bear on a held
  tank's runs today (REV, finding 2), and the arm was not counted.
- **Contacts removed.** Points and pairs kept today only as speculative, which no longer touch.
  Slice 2 removes none: a run's lateral contact stays one contact and turns from a spring into a
  rigid one.
- **Parallel and ordered.** The drawn depth is computed inside each tank's own driving pass
  (parallel by tank) and committed with the rise where `sim::TrackRise` is committed today (the
  ordered commit). The admission runs in the narrow phase's parallel pair loop and reads only
  spawn-built data. `read_runs` stays one task per run and reads its owner's `TrackRise`
  immutably; `write_runs` stays the one short ordered step. No new serial work, no new lock, and
  nothing a client derives.

### What cannot be forecast: awake pieces

A working tank is the server's first limit: 13.5 ms a tick each, 290 pieces awake in its island at
38.2 µs a piece (MEASURED, CAP3, E3 on main). The law will move the awake count, and I do not
forecast the direction. Both have a mechanism:

- **Fewer.** A held tank slips its belts on one heap (belts at 1.0 to 4.5 m/s under a hull at
  under 0.02 m/s; MEASURED, K0) and stirs the same pieces for as long as it is held. A tank that
  drives off lets them sleep.
- **More.** A freed tank shuttles through the hall and brings more of it down. On the host, the
  build whose tank islands held more awake pieces also broke more of the hall: 754 chunks against
  594, with 580 awake in tank islands against 432 (MEASURED, CAP3, main against `pre`). And each
  piece a drooped link now bears on is a touching pair of the tank.

E3 is the junction drive held for 600 s, so its hall tank is the tank DIAG found held. Whether E3
prices a tank working through rubble or a held tank slipping its belts is not known. The host and
a local run already disagree on the direction of one change on that workload: 34 % more awake in
tank islands on the host, 42 % fewer locally on another trajectory (MEASURED, CAP3).

What settles it is the local count running now, report `.agents/scratch/e3-held-or-working-2026-12-04.md`:
nine drives of E3, three builds by three trajectories, awake pieces in each tank's island while
held and while moving. One caution for its third build, main with the K0 arm: the arm keeps every
point within 0.1726 m of a run, so its tank islands hold pieces this law's admission would leave
out. Its awake counts are an upper bound for the law, not a measurement of it.

## 5. What a player feels

Each is a believable range with its absurd ends, never a value to hit.

- **Ride height on heaps.** The hull stands on rubble about as high as on ground of that shape, up
  to one free travel higher than today. Absurd: the underside dragging on rubble the tracks stand
  on (today, on large pieces); a hull held up by rubble its tracks do not touch.
- **Heave over a piece.** A link meets a loose piece where it would meet a fixed bump of the same
  size. At ride height on a road nothing changes, since the drawn depth there is the whole reach.
  Absurd: a kick sharper than the same fixed kerb gives; no response at all.
- **Coming off a heap.** The landing is heavier than today, because the hull comes down from
  higher (W9). Absurd: a landing that throws the hull back into the air; a landing softer than
  the same drop onto ground.
- **Crossing a low wall's rubble.** At full pedal the tank climbs onto it and drives over. At a
  creep it may stall on its gears, as on any climb. Absurd: stopped by knee-high rubble with its
  tracks spinning as the usual outcome (today, in the hall); gliding over as if the rubble were
  flat.
- **A parked tank on pieces.** It comes to rest, sleeps with its pile, and wakes on the pedal, as
  the three rest tests on loose pieces hold today. It stands at ground ride height. Absurd: it
  sinks onto its underside over seconds; it never comes to rest.
- **A ram.** Through a wall and onto its rubble, the belts take hold of the rubble once the hull
  lifts. Resting on the underside stays possible where the pieces are large against the tank's
  clearance. The owner's expectation is that this may be realistic and should be rare (DESIGN,
  section 9): the hall's pieces are 0.55 m and about 215 kg, a house's about 25 kg, and no run has
  held the house tank (MEASURED, DIAG and K0). Absurd: beached every time; never able to beach.
- **A pivot in rubble** (slice 2). The shoe's side pushes pieces as steel does, so a pivot in
  rubble meets more resistance and moves more of it. Absurd: pieces thrown out faster than a belt
  could throw them; pieces passing into the track.

## 6. Counts and tests

### #354's "Done when", kept or corrected

1. *A loose slab and the same slab as fixed ground lift the hull equally.* **Kept, with three
   arms.** Slab lower than one free travel (ground and slab both bear), slab higher (the slab
   alone), and the slab lying on standing construction, not terrain. The third is the arm's blind
   spot and the reason the subtraction reads what the sampled support applied. Mounted on the
   shipped plugin with the scorecard's bed. The invariant: the hull's rise is the same on both, and
   equals the slab's height, within an allowance derived from the one way the channels differ on a
   flat slab: a link on a piece loads whole at its deepest point, and the sampled support
   integrates the taper. On the seed tank that is about 6 mm (W14), against a defect today of half
   the slab's height. Mutants it must catch: reach not added; drawn depth not subtracted; drawn
   depth read from the terrain alone.
2. *Splitting a cap-contacting slab into coplanar pieces leaves total stiffness unchanged.*
   **Corrected.** Under the law a slab against the shoe's side has no stiffness to conserve. The
   invariant is that it draws from no link: every link's law is the same with and without the slab
   against the side, whole or split, and the slab is stopped at the shoe's side as by steel.
   Mutant: a lateral contact handed any link's law.
3. *The two limits deleted from `track-contact.md`.* **Kept**, one per slice.
4. *The base-truths lens passes on `soft_run.rs` and `rubble.rs`.* **Kept, and widened** to
   `stop_contacts.rs`, where the admission lives. The six lenses run over the diff in any case.
5. *One before/after run of the soft-run probe at 48 starts per case.* **Kept, and it cannot be
   run as written**: the probe is not on main. Restoring it is slice 0. The starts are paired, and
   the run is an observation.

Two tests the law adds:
- **Nothing outside the band touches a run.** A piece within the margin beside a run's side, above
  its top run, or below and beside a shoe's edge makes no touching pair; a piece under a
  ground-facing link within its reach makes one. Relied on by island sleep and by the cost above.
  Mutant: the admission removed.
- **One damper per link.** With the hull closing on a slab that lies on ground, the force at the
  step's start over a link both bear on is the link's law at the slab's depth and closing speed,
  once. Mutant: the drawn depth read from the spring's part alone.

Existing guards that must stay green and why: `rubble::tests::flat_ground_with_no_pieces_gives_bit_identical_track_forces`
(the sampled support's arithmetic does not move), the three rest tests on loose pieces in
`track_scorecard` (wakes on drive demand, wakes for a coasting belt, never sleeps under a held
command), `soft_run`'s split, permutation, seam and tie tests, and `src/tests/avian_compliant_contact.rs`.

### Observations a builder reports, before and after

- **The junction drive**, `scripts/aws/drive/junction-and-house-rubble.json`, the literal run and
  the two near-identity nudges, the house tank beside the hall tank, on main's brick row and on the
  cement-lime row, read on a horizon fixed in simulated seconds as K0 did (52.0 s). Per run: legs,
  holds of 3 s or more with their place, belly time, the weight's split, hull over ride, what it
  rests on, the house tank's legs and longest hold.
- **The soft-run probe**, 48 paired starts a case, the readings of C0.
- **The track scorecard**, `scripts/track-scorecard`, every line. Lines with no loose piece should
  not move. Lines on pieces may: the parked-slab creep (`parked_solver_slab_creep`, a tank on a
  `Debris` slab with no sampled support, which will now ride one free travel higher), the park on
  pieces, the rubble climb, the belt friction probe's debris cases.
- **Heave and creep as the 2026-11-14 run measured them**: the straight case's heave peak and the
  0.3-pedal case's crossings, with the per-start rise beside each heave peak.
- **Cost**: run-collider candidate pairs, bearing contacts per run, awake pieces in each tank's
  island while held and while moving, belt contacts and driving stage times.

### Go lines, and why these and no others

- The tests above. Each is derived from the law, not read off a run.
- The existing rest tests on loose pieces. They are the owner-level invariants a datum change is
  most likely to break, and the 2026-11-14 build did break one.
- **One line from the owner's expectation, at its absurd end only:** on main's brick row the hall
  tank is not held to the horizon on all three trajectories. That is today's state, "beached every
  time", and it is the reason the work is being done. It is a line and not a value: any outcome
  short of it is reported, with how often and how long, for the owner to judge as rare or not.
- Everything else is an observation: heave peak and rms, hull rise, creep crossings, hold lengths
  on the cement-lime row, awake pieces, cost. None is held to an earlier run. The cement-lime
  row's holds belong to the loose-piece strength counts as well (K0), so they cannot gate this
  law alone.

## 7. Build order

Before any slice: the ratchet. The slices edit `src/track/soft_run.rs`, `src/track/forces.rs`,
`src/track/stop_contacts.rs` and `src/headless_test/track_scorecard.rs`, and `src/track/bump_stop.rs`
where it calls the run's build. `.agents/lenses/backlog.md` names `soft_run.rs` in row
`driving-22` and `track_scorecard.rs` in rows `driving-19`, `driving-20` and `driving-21`. If the
reach profile is taken from `TrackGear`, `src/track/sim.rs` is edited too, and its rows come due
(`driving-23` to `-25`, `sim-step-29`, `sim-step-31`). Taking the profile from one function in
`envelope.rs` that `TrackGear` also calls keeps `sim.rs` out and keeps the profile with one owner.

**Slice 0: the instrument and C0.** The probe restored and ported; C0 run (section 2). No law
code. It decides whether slice 1 proceeds straight or carries the probe as its gate.

**Slice 1: the datum.** The smallest change that makes a loose slab and the same slab fixed lift
the hull equally: the reach per link, the margin and its admission, the drawn depth in `LinkRise`,
the reading. Its tests are item 1 and the two added tests. It deletes the datum limit from TC and
the module doc, corrects the one scorecard expectation, closes `driving-22`. The sandbox shows
it: each link's displaced face and how its load splits between fixed support and pieces. The cap
law is untouched and is still a named limit, so nothing in slice 1 is written to be revisited.
Its report also counts how often a run's contact is read on a lateral face before and after, and
how far inside the rest-face solid those pieces stand. That count is slice 2's input.

**The owner drives it.** Ride height and landings on heaps are judged by driving, after the
merge.

**Slice 2: the sides.** The run hands no law to a lateral contact, so it is rigid, admitted where
the shoe's side stands; the cap law, its test and its limit go. Its test is item 2. It has one
gate of its own: the scorecard's straddle (`track_scorecard::Straddle`) set on immovable loose
pieces under both edges of one shoe, where no tick may load both lateral faces at once, and the
drivetrain's books must close as they do on standing stubs (TC). Its observations are the probe's
pivot and pull cases: reversals, heave rms, slept after stopping.

**Then** ADR-0041 is amended, the probe is deleted, and #354 closes.

### What would send the design back after slice one

- **The junction's main row is still at the absurd end**: the hall tank held to the horizon on all
  three trajectories, where the arm freed it on all three. Then the arm's result came from its
  errors (support counted twice over standing stubs, or lift from pieces beside the track), and
  the reading of that row in REV's finding 2 and K0, that the belts lack reach, falls with it. This
  is the most likely of the four: the arm is the only evidence that reach frees the tank, and
  nobody measured how much of the hall's rubble lies on standing construction (K0, "Unknowns").
- **The probe shows the 2026-11-14 pattern with the solid unmoved**: creep crossings fall with a
  paired interval that excludes zero, or heave peaks stand above the curve their rise predicts.
- **The equal-lift test cannot be met within a derived allowance** because the drawn depth depends
  on where the belt's phase puts the stations against the links.
- **A rest test on loose pieces goes red** for a reason in the law, not in a rest judgement.

What would send slice 2 back: its straddle gate fails, slice 1's count shows pieces still standing
deep inside the solid when a lateral contact is read, or the pivot's reversals reach the range the
belt segments' side plates showed (median 26 against 0; MEASURED 2026-11-15, TC). The alternative
then is a radial contact source for the run, which is #378's question and a larger build. Until
it is built the cap law stays, as the named stand-in it is today.

## 8. What looked wrong, and what is not known

### What looked wrong in what I read

1. **#354's own acceptance run does not exist on main.** The soft-run probe was deleted on
   2026-11-15 (`2665f22b7`), after the one combined measurement it was kept for.
2. **TC labels the 2026-11-14 comparison MEASURED and "worse" from 12 unpaired starts**, with the
   statistic not recorded. The creep finding has p = 0.37 (W8).
3. **TC's account of that build names the secant and omits three other things it did**: the
   link's whole damper on the piece on top of the ground's own, lateral contacts counted at whole
   depth, and the deletion of out-reached contacts' points.
4. **The revert's stated cause was fixed the next day and the datum was never run again.** The
   rest length (`9e23cfd32`) is the "preload term" the revert says Avian lacked.
5. **Two earlier builds of this law left no numbers**: the `preload` and `spring` arms of the
   spikes `8170ebf73` and `7ab1a9893`.
6. **The collision-margin proposal has waited for the owner since 2026-11-15** with no recorded
   answer.
7. **The K0 arm makes every piece within 0.1726 m of a run a touching pair** (verified against
   the vendored narrow phase's touching rule). K0 flags this as unmeasured; it also means the
   running E3 count's arm build is not this law (section 4).
8. **The K0 arm's result on main's row may hold a double count** over standing stubs, which its
   dead band does not read. K0 says so under "Unknowns"; nothing sizes it.
9. **`.agents/lenses/parallel-work.md` cites `bevy_ecs-0.19.1` and `vendor/avian3d-0.7.0-child-pose`**
   as its pinned sources. `AGENTS.md` pins Bevy 0.20.1 and Avian 0.8.0, and the vendored tree is
   `vendor/avian3d-0.8.0-overmatch`.
10. **The seed tank's suspension numbers carry no job label** (TANK: ride frequency, damping
    ratio, bump travel, engage depth), beside neighbours that do. The bump travel's comment
    records a tuning date.
11. **`AGENTS.md` names the issue tracker as `vikng-dev/overmatch`**; the brief's command read
    #354 from `yanwolfe/overmatch`.

### Unknowns

- **Whether the 2026-11-14 heave and creep findings are real.** C0.
- **How many candidate pairs the margin adds, and how many contacts bear with reach.** Slice 1's
  report.
- **Awake pieces, either direction.** The running E3 count, read with the caution in section 4.
- **How much of the hall's rubble lies on standing construction.** Not measured; it decides how
  far slice 1 parts from the arm.
- **Whether a touching pair whose law bears nothing joins its bodies' islands.** K0 states it
  does. I verified that such a pair is touching, and did not read the island code to its end. The
  admission makes the question moot for the law.
- **What the narrow phase's normal is for a separated piece under an end wheel's polygonal arc.**
  It lies between the two faces' normals, in the side plane, so the admission keeps it; the reach
  there tapers to zero. A builder checks it on the rig.
- **Whether a piece on `Layer::Debris` ever carries a collision margin of its own.** The reading
  subtracts the pair's margin, which the narrow phase adds as a sum.
- **How often a run's contact is lateral once pieces no longer stand inside the solid at rest.**
  Slice 1's report; slice 2 rests on it.
- **How a frozen pile's piece answers a rigid lateral contact.** I did not read
  `src/debris/freeze.rs`. If a frozen piece is immovable to the solver, slice 2's straddle gate is
  where it shows.
- **The deflected boundary under a link a loose piece holds.** `LinkRise`'s rise is fixed matter's.
  A link held past rest by a loose piece still shows its rest-face side to another piece beside
  it, for as long as that compression lasts.
- **The load on a piece that lies on ground under a belt** is under-read by the drawn load, up to
  77.7 kN per metre of belt (W4). Whether the loose-piece strength counts need the true figure is
  that design's question.
- **Ride height and landings by feel.** The owner's, by driving.

## 9. Worked numbers

Inputs: weight 559.2 kN (MEASURED, K0); free travel 0.1726 m (MEASURED, K0, the server's log);
mass 57,000 kg and ride frequency 1.20 Hz (DIAG's inputs; the frequency is TANK's
`ride_frequency`); 3.60 m of bearing belt a side (DERIVED in REV, finding 1); 97 links and a
20-tooth sprocket at a pitch radius of 0.4155 m (TANK); 48 stations a side
(`forces::CONTACT_RESOLUTION`); bump travel 0.200 m (TANK).

- **W1. Free travel from the ride law.** g / (2πf)² = 9.81 / (2π × 1.20)² = 9.81 / 56.85 =
  0.1726 m. It matches the logged value.
- **W2. The running gear's stiffness.** 57,000 kg × 56.85 s⁻² = 3.24 MN/m.
- **W3. Check.** 3.24 MN/m × 0.1726 m = 559.2 kN, the weight.
- **W4. Load per metre of belt at ride height, and `k'`.** 559.2 kN / (2 × 3.60 m) = 77.7 kN/m.
  `k'` = 77.7 kN/m / 0.1726 m = 450 kN/m per metre of belt. This is the most the fixed supports
  can draw per metre at ride height, so the most a piece on ground is under-read by.
- **W5. One link.** Pitch = 2 × 0.4155 m × sin(π/20) = 0.130 m. Stiffness 450 × 0.130 =
  58.5 kN/m; load at one free travel 58.5 × 0.1726 = 10.1 kN.
- **W6. One station.** 97 × 0.130 m = 12.61 m of belt over 48 stations = 0.263 m, about two links.
- **W7. The band.** 0.1726 + 0.200 = 0.3726 m.
- **W8. Creep crossings, 5 of 12 against 2 of 12.** Fisher's exact test, 7 crossings in 24 starts.
  P(5 or more of the 7 in one arm of 12) = [C(7,5)·C(17,7) + C(7,6)·C(17,6) + C(7,7)·C(17,5)] /
  C(24,12) = (408,408 + 86,632 + 6,188) / 2,704,156 = 0.185. Two-sided, the arms being equal in
  size: 0.37.
- **W9. Heave peak from the height of the ride.** For a linear suspension of natural frequency
  ω = 2π × 1.20 = 7.54 rad/s, a hull that comes down from a rise `r` reaches ride height at up to
  v = √(2·g·r) and then decelerates at up to ω·v. Mid-range rises: r = 0.165 m gives v = 1.80 m/s
  and 13.6 m/s²; r = 0.325 m gives v = 2.52 m/s and 19.0 m/s². Ratio √(0.325 / 0.165) = 1.40.
  Measured ratio 24.1 / 14.9 = 1.62. Undamped and from a free fall, so each figure is an upper
  bound; the ratio is what carries.
- **W10. Is 14.9 against 24.1 outside the spread?** Taking the rest-datum build's 48-start
  quartiles, 12.0 and 25.4, as the spread and a normal shape: σ = 13.4 / 1.349 = 9.93; the standard
  error of a median of 12 is 1.2533 × 9.93 / √12 = 3.59; of a difference of two, 5.08; and
  9.2 / 5.08 = 1.8. It assumes the 2026-11-14 figures are medians, which is not on record, and the
  quartiles are skewed, so this is a guide.
- **W11. How far the lateral zone widened on the moved solid.** A piece under a shoe's edge is
  given a lateral normal when its lateral overlap is less than its radial overlap. With the solid
  at the rest face its radial overlap is how far it stands above the shoe's face, `d`. With the
  solid at the envelope under a ground-held link it is `d` plus the drawn depth, so the zone
  widens by up to one free travel, 0.1726 m.
- **W12. Solver cost of added contacts.** 20 × 3.04 µs = 61 µs a tick, at the mean of the host's
  3.02–3.06 µs a constraint. The 20 is an example, not a measurement.
- **W13. Narrow-phase cost of added candidates.** 50 × 0.84 µs = 42 µs a tick. The 50 is an
  example, not a measurement.
- **W14. The equal-lift allowance.** On a taper a link on a piece reads its deepest point, half
  the taper across one link more than the sampled support's integral. Over one whole taper that
  sums to `k'` × travel × link / 2 = 77.7 kN/m × 0.130 m / 2 = 5.05 kN, whatever the taper's
  length. Four tapers: 20.2 kN, 3.6 % of the weight, or 3.6 % × 0.1726 m = 6 mm of rise. An upper
  bound for a slab that reaches every taper link; a builder re-derives it from the rig.
