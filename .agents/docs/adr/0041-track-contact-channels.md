# 0041 — The belt meets the world through three channels and one law

Status: ACCEPTED 2026-11-08 by the owner. Subject: the video game's tank driving physics; game
state only.

Amended 2026-11-13 by the owner: a tank at rest sleeps whatever carries it. The sentence it
replaces, that a spring contact keeps a tank and its pile awake, recorded a side effect of the
waking force call, not a decision.

Amended 2026-11-14 by the owner: loose pieces meet one soft run per side in place of belt
segments, and no side plate meets them. The segments' outer face followed the droop envelope; the
run's datum is the rest outer face, so a tank carried on pieces alone rides lower than on ground.

Amended 2026-12-11 for pinning (#354; the design is `.agents/scratch/pinning-design-2026-12-11.md`,
its first build and measurements `.agents/scratch/pinning-slice-1-2026-12-11.md`). A loose piece a
station bears on is judged each step by one statics test: pinned where its rests return its load,
it is ground to the sampled support, one solver rank above free bodies, and what its rests return
goes to its chain's ends, a force on a dynamic body and an ask of standing construction; free, it
is an ordinary body the run's face meets, each station's rows sharing one impulse clamp, the
support law's load on the free pieces there. The compliant contact and its fork patch are
deleted. This supersedes the 2026-11-14 amendment's last sentence (the run's datum), the bullet
*Loose pieces take one soft run per side*, *The boundary is the layer a collider was built on*,
the second sentence of *One support law*, the consequence *pieces leave the spring channel* and
the consequence on the partial-coverage and datum differences, which went with the soft run. It
also supersedes the rejection, in *Why*, of a custom piece reaction law. The pin is one, but not
the clamped explicit impulse measured there, which returned 0.012 to 0.58 of a loaded piece's
reaction and moved the pieces it held. A piece is pinned only where its rests return its whole
load, and it is then still for the step, locked at its supports' velocity; a free piece keeps the
solver's own reaction.

Amended 2026-12-12 by the owner (#354; the design is
`.agents/scratch/run-face-immovable-2026-12-11.md`): a pinned piece, or fixed matter on a loose
piece's layer, meets the track through the sampled support, the stop and the side slices, and the
run's face stands aside from it; a side slice stands aside from a free piece, which the run's face
meets. A face stands aside only where another answers the same contact.
This supersedes the 2026-11-14 amendment's clause that no side plate meets loose pieces.

Amended 2026-12-25 by the owner (#463; the measurements are
`.agents/scratch/pin-need-verdict-2026-12-25.md`): pinning is removed, and no test judges a piece
held or free. Every loose piece, a dynamic body on the run's layer, meets the run's face, and its
rows return through the solver at most the support law's load on it, all of it: each link's load on
a body goes to that body's own rows on that side, split between the stations either side of it by
the lever rule, past the last row to the end station. Each side of each tank holds its own load on
the body. The sampled support and the side slices meet fixed matter, a frozen piece among it, and
standing construction; the stop, the belt's hard limit, meets every solid.

This supersedes the amendments of 2026-12-11 and 2026-12-12. Of what they superseded, three hold
again: that the boundary is the layer a collider was built on, a frozen piece now being fixed matter
on it; that pieces leave the spring channel; and the rejection, in *Why*, of a custom piece reaction
law. The rest stays superseded with the soft run, whose compliant contact and fork patch stay
deleted: the run is the droop belt's outer face in Avian's own contact, and a piece is loaded by the
support's own coverage of it.

Why it went (MEASURED on hosted runners, pinned against this):
- The verdict alternated under a moving track, 7.6 to 17.3 changes a second in the shuttle drive,
  and a held piece resisted the turn: 0.929 rad on a layer of boxes against 0.834, with 0.823 on
  clear ground.
- A tank waking on rubble was bumped up to 0.211 m, against 0.022.
- The contact pass costs 31 % less in the hall, 41 % less in the shuttle and 57 % less in a pivot on
  a heap.
- What it was kept for, a hull carried on rubble at its sprung height, the whole load gives: parked
  on that layer the hull stands at 0.479 m against 0.485, and at 0.336 where a row returned only its
  own station's load.

Open faults, both waiting for timber that breaks under a press (#436): a plank lying on bricks can
jump under a creeping tank, and a plank under a parked track buzzes and keeps the tank awake.

## Decision

- **Ground and fixed structure take the sampled support**: spring, damper and per-element grip at
  48 stations by 3 lateral points, outside the solver, reading one height-grid facet plane per
  column for terrain and clipped convex faces for solids. The stations and points are a
  `Resolution` number.
- **Walls and steps take the outer-face stop**: solver colliders hung on the hull, their surfaces
  moving at belt speed, so friction against a wall can lift the hull wherever the belt wraps an end
  wheel.
- **Loose pieces take one soft run per side**: a convex collider of the rest belt's outer face
  that meets only `Layer::Debris`, read as links of the belt's pitch, each carrying the calibrated
  law as a compliant contact (a local patch to the vendored Avian, drafted under `upstream/`). A
  piece takes its equal and opposite reaction through the solver.
- **A tank at rest sleeps whatever carries it**, with its pile, through the engine's island sleep
  and its rest threshold and time: no sampled force touches the rest timer, and a sleeping tank
  runs no belt pass. Each pass judges what motion cannot show and restarts the timer when the tank
  is not at rest however slowly it moves: drive demand, a belt its brake does not hold, a brake or
  every gripping patch sliding, or a sampled support that can move. The drivetrain is no part of
  the rest: drive demand wakes a sleeping tank within its tick, and without it the tank's
  transmission keeps stepping on its last pass's belt loads with the belts at rest; a step that
  holds both belts and slides no brake commits once after the physics substeps, even after a late
  island wake, so a repaired engine spools up under the resting hull; any other step wakes the
  tank (`track::sim::wake_driven_tanks`, `track::sim::commit_drivetrains`). A support that goes, is
  disabled, turns sensor or changes wakes it as it wakes a sleeping piece (`debris`); a round's
  impulse and the tank's own shot wake it through the engine's waking impulse
  (`track::sim::apply_explicit_impulse`), and a moving body or a falling piece through its island
  wake.
- **The boundary is the layer a collider was built on.** Nothing asks what a body is or how heavy.
- **One support law**: `k'` and `c'` per metre of belt are shared by the channels. A shoe is a
  rigid plate, so a link takes `k' × link` whatever the width a piece covers, shared among the
  pieces on it.
- **One drivetrain reader** returns solver friction, the stop's and the runs', to the
  transmission.

The narrative, known differences and measurements are in
`.agents/docs/design/track-model/track-contact.md`.

## Why

The belt's contact is cheap where the world is simple and honest where the world moves. The
physics step with the belt's support in the sampled channel measured 1.0 ms against 9.0 with the
belt fully in the solver (30 tanks); solver contacts give a loose piece the reaction the sampled
channel would have to imitate with a law of its own, and that imitation measured both worse and
larger. Rejected: the belt fully in the solver, a custom piece reaction law, belt segments with
side plates meeting pieces, exact-triangle terrain clipping, and a law scaled by covered width.
Each is costed in the design doc.

## Consequences

- [[0025-belt-force-locomotion]] stands as the locomotion model. This ADR replaces its contact
  geometry: stations are a fixed count round the loop rather than pitch-spaced; terrain is a facet
  plane per column rather than the analytic field; support acts along the surface normal; a stop
  collider caps the travel; and pieces leave the spring channel.
- The partial-coverage and datum differences between the sampled support and a run are named
  properties, not defects to tune.
- An admitted limit: a tank on a support that can move by itself, another tank's hull among them,
  never rests. The engine links bodies into an island only through solver contacts and joints, and
  the sampled support is neither, so that support's motion would wake nothing it carries; a joint
  per tank and support would carry the link and was rejected on cost.
- Sim state stays spawn-built ([[0014-sim-view-split]]): stops and runs are cut from construction
  data with the hull. Everything here is server-simulated
  ([[0037-one-authoritative-timeline-and-view-overlays]]).
