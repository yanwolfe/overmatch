# Pinned piece, the build design: the solver carries a predicted load path (2026-12-06)

Subject: the game's track and rubble physics, how a tank's belts bear on loose building pieces; game
state only. Paper only. The one design the builder follows: design B
(`pinned-piece-design-b-2026-12-06.md`) amended by the attack round
(`pinned-piece-attack-{a,b,c}-2026-12-06.md`). REPORT is `track-contact-slice-2-2026-12-05.md`
(its cited files on the slice 2 lane branch), AUDIT `slice2-premise-audit-2026-12-05.md`, DESIGN
`track-contact-build-design-2026-12-04.md`, E3 `hosted-e3-slice1-2026-12-05.md`, all in
`.agents/scratch/`; vendor paths are under `vendor/avian3d-0.8.0-overmatch/src/`; "the lane" is the
slice 2 lane branch. Every number is MEASURED (the run named), DERIVED (inputs named; an ASSUMED
input says so) or READ (the file named). Fixture data: REPORT §10's brick, 0.25 × 0.12 × 0.07 m and
3.87 kg, under a station's 12.4 kN (MEASURED), its corners' effective mass 0.64 kg (DERIVED in B);
substep h = 5.208 ms (READ: 31.25 ms over 6). **Owner's decisions taken:** B with these amendments;
the guard's lower clause dropped; single-chunk snapping deferred; the divergence named at the seam
and in a game-side, documentation-only entry of the fork's `OVERMATCH_PATCH.md` (zero fork lines).

## 1. The law

**A contact on a law's load path starts each step carrying the load the statics of its bodies puts
through it, and is as stiff as Avian would make it if it bore that load's mass.** Before the solve,
the seam walks each law's force from this step's run points down the step's prepared contacts to
what the solver holds fixed or a tank's own support carries. Each body on the path is a rigid body
on point rests under the construction's own rest law (READ `construction/fracture/parts.rs`): a rest
sticks, slips carrying μN, or opens, and only advances, so the statics settles. That statics, *the
predictor*, gives every rest point its normal and friction force from geometry, friction and loads,
never from the solver's last answer. Each rest point then (a) takes Avian's own coefficients at the
reference mass `m_eff + N_L/|g|`, `N_L` its predicted normal beyond the path bodies' own weights,
so it sinks at most `g/ω²` past its resting overlap (0.108 mm on fixed matter, 0.431 mm between
pieces, DERIVED at 48 and 24 Hz, READ `dynamics/solver/plugin.rs`, `update_contact_softness`), and
(b) starts at the predicted impulses, normal and friction, so every held path body starts the step
balanced and no rest keeps a load the law has taken away. A law's run point starts at its law's
force at the step's start, never below zero, its friction scaled with it. The solver then runs
every substep as today: each impulse after the first warm start is the solver's (ADR-0041).

**The moving load, by hand: a wheel crossing the brick at 5 m/s.** The station moves 0.156 m a step
(DERIVED: 5 m/s × 31.25 ms) along the brick, lying lengthwise, corners at ±0.125 m. Step k: the
run's four top-corner forces put the law's 12.4 kN at −62.5 mm (ASSUMED), 4.65 kN at each rear
corner and 1.55 kN at each front (DERIVED). Step k+1: at +93.8 mm, 0.78 kN rear and 5.43 kN front
(DERIVED). B's (b) kept the ground's step-k ratio: a couple of 1.94 kN·m, 10.1 N·m·s a substep on
the brick's 0.0217 kg·m², 465 rad/s before any solve (DERIVED; attack C found 186 rad/s for a
quarter-length move). The predictor reads step k+1's points: each ground corner takes the run's
force above it plus a quarter of the brick's 38.0 N weight, 0.784 kN rear and 5.434 kN front, so
the first warm start leaves the brick at rest up to f32 rounding; (a) gives the front corners 554 kg
of reference and the rear 80 kg, each settling 0.108 mm deep (DERIVED). Inside the step the hull
moves on, but Avian holds every anchor fixed for the step (READ `dynamics/solver/contact/mod.rs`,
"Fixed anchors"), so predictor and solver place the load at the same points. As the wheel leaves,
the zero law starts cold (`60ddf1a5b`); a source carrying no force is no root, so the brick, walked
last step, is walked once with no law: the ground takes its weight, 9.5 N a corner, and nothing is
left to throw. At 1 m/s the same holds at 31 mm a step.

**The release, by hand: the pivot.** The belt's cap, 0.624 × 12.4 kN = 7.74 kN, beats the ground's,
0.570 × 12.44 kN = 7.09 kN (DERIVED in B): the brick rides the belt and slides on the terrain. The
run's friction carries the ground's sliding 7.09 kN, the predictor gives the ground the same,
opposed, and as the station rolls off both fall with the law. At the zero law both start cold, the
ground takes the weight's statics and no friction, and the brick, leaving at the belt's 0.236 m/s
(MEASURED, REPORT), slides to rest in `v²/2μg` = 5.0 mm (DERIVED, μ 0.570), where B's stale
36.9 N·s moved it up to 50 mm (DERIVED in attack A).

### The attacks' findings on B, settled

| Finding on B (attack) | Settled |
|---|---|
| A lower body's load was the solver's last split: a loop, gain 3n/(3n+1) a step (A, C) | Fixed: the predictor splits every layer; no path rest reads its own history. Its split among one body's rests comes from a `StandIn` spring, which the solver keeps (section 3) |
| (b) placed totals, not moments: 1.55 kN·m off at first touch on a brick's end (A, DERIVED); the moving load's couple (C) | Fixed: forces at this step's run points; worked above; T4 |
| A stale friction warm start at a pivot release, 36.9 N·s, up to 50 mm (A, DERIVED) | Fixed: rest friction from the statics, the run's scaled with its law; T4 |
| Ordinary friction acts only in relaxation (READ `contact/mod.rs::solve`), so the biased pass grips with its warm start alone (A) | Fixed by predicted friction warm starts. Residual: a new run point starts its friction cold, as Avian's does; the belt then drags the piece for one substep, at most `h` times the belt's sliding speed, 1.2 mm at 0.236 m/s (DERIVED) |
| "Nothing outside the solver computes a reaction" was generous (A, C) | Restated: the predictor sets first impulses, as Avian's history does today; the step's reactions are the solver's |
| The walk skipped a sleeping body, a case the engine rules out (C) | Fixed: a panic (section 2) |
| Stops and the belly press pieces with no law (C; B §9.5) | Residual (section 8): loads on path bodies; their own pairs stay Avian's |
| An awake pile costs its points: no saving on 408 to 480 awake pieces (C; MEASURED, E3) | Residual: no saving is claimed; T7 and the hosted run read the sleep |
| Sliding at load scale over near-rigid contacts on light pieces is unshown (C) | Probe P3 |
| Crushing needs a plastic cap per point (C) | Residual: 1 to 3 cm over a heap (DERIVED in attack A), below the model's resolution |
| Snapping needs a cell split and a unit modulus of rupture (A) | Single chunks deferred by the owner; multi-chunk presses (B's `Origin::Press`) not in this lane (section 8) |
| B's own: rigid piles may jitter; wedges started low without history; bounded rests kept Avian's warm start; D10 | T7 and P3; fixed by the statics; written, the normal within the bound (section 2); carried |

## 2. The seam

`src/avian_ext/load_path.rs` (the walk, its writes, the system), `load_path/statics.rs` (the
predictor) and `load_path/tests.rs`, mounted by `avian_ext::plugin` after `compliance`. It depends
on Bevy and Avian alone, so it states construction's rest law for one body rather than calling
`parts.rs`, whose solve is a structure's sparse part graph. Its module doc names the divergence:
Avian references a contact's softness to its pair's effective mass, the mass it bears only under a
body's own weight, and upstream's direction softens contacts between unequal masses (AUDIT §1); this
seam stiffens a contact on a law's load path to the mass it bears. As `src/avian_ext/mod.rs:3-4`
asks of every seam (READ on the lane), the fork's `OVERMATCH_PATCH.md` gains a game-side entry, the
lane's one `vendor/` change and documentation only: this divergence, the pass and its instant, zero
fork lines, guards T2 and T3. Both docs name what every write relies on: the warm start applies it
whole, at `SolverConfig::warm_start_coefficient` 1.0, the default the game keeps (READ `plugin.rs`).

```rust
/// A manifold a law presses through this step, and the tank whose run holds the law.
pub(crate) struct Source { pub holder: Entity, pub contact: ContactId, pub manifold: usize }
/// Resource: this step's sources, and the bodies the belts' pass carries (settled tanks), on which
/// a walk ends. Cleared at `PhysicsStepSystems::First`.
pub(crate) struct Sources { ends: Vec<Entity>, sources: Vec<Source> }
impl Sources { pub(crate) fn end_at(&mut self, body: Entity); pub(crate) fn press(&mut self, source: Source); }
/// Resource: bodies the last step's sources reached, sorted, kept while asleep; a body no source
/// reaches is walked once with no law, then leaves.
struct Walked(Vec<Entity>);
/// Resource: the last step's walks, which `net/ram.rs` forwards to the cost record.
pub struct Walks { pub micros: f32, pub bodies: u32, pub points: u32, pub solves: u32 }
pub(crate) fn bear(/* Sources, Walked, Walks, Laws, ContactGraph, ConstraintGraph, SolverBodies, bodies, Gravity, Time<Substeps> */);

// statics.rs, one body: `arm` from its centre of mass, `normal` pushing it.
pub(super) struct Rest { pub arm: DVec3, pub normal: DVec3, pub mu: f64 }
pub(super) enum Face { Stick, Slip(DVec3), Open }
/// Per rest: its normal under all loads and under the path bodies' weights alone; its friction.
pub(super) struct Force { pub normal: [f64; 2], pub friction: DVec3 }
/// `Free`: what its free coordinates leave unbalanced, which accelerates it (a game state).
pub(super) enum Balance { Held, Free(Wrench) }
pub(super) fn solve(loads: [Wrench; 2], rests: &[Rest]) -> (Balance, Vec<(Face, Force)>);
```

**The predictor**, one body. Unknown: a small twist `(u, θ)`; rest `i` moves `δᵢ = u + θ × armᵢ`. A
sticking rest pushes `−δᵢ` (one isotropic spring, the same at every rest: a `StandIn`, section 3), a
slipping one `Nᵢ(nᵢ + μᵢsᵢ)` with `Nᵢ = −nᵢ·δᵢ`, an open one nothing; force and moment balance the
loads. All start stuck; a rest whose normal pulls opens, and a sticking rest whose friction passes
`μN` slips, its friction `μN` along the direction its trial friction `sᵢ` had; solve again, at most
`2n + 1` times. A coordinate whose pivot falls below section 3's fraction of its frictionless
diagonal is free. Two load columns share one factor: all loads, and the path bodies' weights alone;
`N_L = max(0, N_all − N_weights)`. A body's loads: its weight (mass times `Gravity` times
`GravityScale`), the forces set through `Forces` before the solve (as `ReadRigidBodyForces` reads
its accumulated accelerations, times mass and inertia), and its contacts that are not rests.

**The walk**, each step with a source or a walked body; otherwise `bear` returns at once.
1. *Index:* each body's prepared contact constraints, in one pass over the graph's colours, in
   parallel, as `reaction_bound::locate` finds its points.
2. *Roots:* each source's pressed body (its pair's body that is not the holder), unless its run
   points carry no force at the step's start (a zero law, a lift-off): that source is no root. Each
   `Walked` body no source reaches is a release root, walked once with no law.
3. *Direction:* `d`, the direction of the law's whole force on a root (its run points' normal forces
   and the run's friction; gravity's for a release root). Each root reaches along its own `d`; a
   body several roots reach is classified once, along their summed direction, with no second reach;
   two bodies that two roots order oppositely close a ring (step 5).
4. *Each constraint of a body* is a **rest** on a body the solver holds fixed (terrain, standing
   construction, frozen rubble), on a settled tank (`Sources::ends`), or on a dynamic body further
   along `d` (the normal from this body to that has a positive component along `d`), which joins the
   path below it. Otherwise it is a **load**: the law at a run point (`ContactCompliance::force` at
   the point's overlap and closing speed, with the run's friction); a solved path body's delivered
   force; or any other contact at its prepared impulse, what its first warm start applies (a stop,
   the belly, a piece lying on it).
5. *Groups:* tanks whose paths share a body form one group (a union over the tanks, serial: groups
   must exist before they solve). Groups solve in parallel, each body after every body resting on
   it. A ring's closing rest, on a body already solved, is written and passes nothing on.
6. *Writes*, gathered per group and applied per colour in parallel, as `compliance::apply_laws`
   does. Per rest point: the normal impulse `N·h`; the friction impulse `T·h` in the constraint's
   tangent basis; `x = a₂·(m_eff + N_L/|g|)/m_eff`, `mass_scale = x/(1+x)`, `impulse_scale =
   1/(1+x)`, bias kept, `a₂` the point's prepared `mass_scale/impulse_scale` (at `|g| = 0` with
   `N_L > 0`, the rigid limit 1 and 0). Per run point of a source: the normal impulse `h` times its
   law's force, and its prepared friction times that over its prepared normal, within `μ` of it;
   zero where its prepared normal is zero (a cold point). A rest the bound names stays the bound's:
   `deal` clamps its written normal impulse within the bound before every warm start (READ), and
   what it clamps off the solver carries, as on a free coordinate; the friction, which it leaves,
   may pass μ times the dealt normal until relaxation first trims it: one substep held, no throw.
7. `Walked` becomes the bodies this step's sources reached, plus walked bodies now asleep: they
   slept with their law's holder and are walked the step they wake. A release root leaves it, walked
   once. `Walks` records the walk.

**Invariants**, each a test (section 5): off every path, Avian's contact bit for bit; a loaded rest
sinks at most `g/ω²` past its resting overlap; a path body's first warm start changes its velocity
by the predictor's unbalance alone; no path rest's coefficient or warm start reads its own history;
a body the law leaves is walked once.

**Instants in `PhysicsSchedule`, in order.** BroadPhase; Read (`BeltRead`); NarrowPhase and the
faces' hook; in the solver: PrepareSolverBodies; PrepareJoints; Settle (`BeltStep`), whose commit
calls `Sources::press` beside each `Laws::set` and `Sources::end_at` per settled tank;
PrepareContactConstraints; **`load_path::bear`**, `.after(PrepareContactConstraints)` and
`.before(compliance::apply_laws)`; `apply_laws`, which keeps what bear wrote where its law bears and
zeroes the rest, as bear did; `reaction_bound::locate`, after `apply_laws` and so after bear;
PreSubstep (`stop_contacts::prepare_belt_surfaces`; `contact_transfer::keep` records bear's writes
as the warm starts); six substeps of velocity integration, warm start (bear's impulses, the hook's
included), the biased solve (normals, the hook's friction), position integration, relaxation (rigid
normals, ordinary friction, the hook) and damping; restitution; finalize; StoreContactImpulses;
Close (`BeltClose`); Sleeping. Bear precedes `apply_laws` so every writer of the constraint graph
stays ordered (the ambiguity check refuses two unordered writers, REPORT §12) with no edit to
`reaction_bound.rs`: `locate` is private, and an edit would bring its backlog rows destruction-13,
-19 and -21 into this lane.

**Outcomes.** *Bugs*, each a panic naming its body or pair (ADR-0011): a dynamic body on a path's
constraint without a solver body, which Avian would solve as static (the solver's start wakes a
touching pair's island, READ `dynamics/solver/plugin.rs`, `FlushContactStatusChangeQueue`; the
lane's tripwires in `src/tests/avian_step_instants.rs` hold it); a source whose manifold holds no
law, or whose holder is not a body of its pair; an active set unsettled after `2n + 1` solves; a
non-finite predicted force; a path body with a constant-force component, which Avian folds in only
at PreSubstep, after bear (the shipped game sets none, READ). *Game states*, each named beside its
skip: a source pressing a body the solver holds fixed (the walk ends at once); a source's manifold
Avian did not prepare (no points left); a source carrying no force (no root); a free coordinate (a
piece tipping, sliding off or riding the belt: the solver's to carry); a body with no rest; a ring's
closing rest; a walked body asleep or despawned. The seam reads no data and no outside input.

## 3. Numbers and their jobs

| Number | Job |
|---|---|
| `|g|`, `h`; each point's `a₂`, bias and `m_eff`; each manifold's μ; each law's `k`, `c` and rest | READ from their owners: Avian's `Gravity`, `Time<Substeps>`, the prepared constraint, `compliance::Laws`. None authored |
| One isotropic spring, the same at every rest point, its value cancelling | `StandIn` for the compliance in series down to held matter, which the walk does not model. Its effect: a body's split among its rests in its statically indeterminate modes, so which rests reach `μN` and what each lower body is handed. The solver keeps that split: a loaded rest's reference follows its predicted normal, so each sinks about the same `g/ω²`, a fixed point of its springs, and friction is solved in relaxation with no position term (READ `contact/mod.rs`). Its value cancels, so data holds no magnitude for it. Not A's contactors: their moduli alone load the stiff contact of a soft series, brick on brick over brick on terrain |
| A free coordinate: its pivot under 1e-9 of its frictionless diagonal | `Resolution`: above f64 rounding at a body's 6 × 6 condition (2.2e-16 × 1e6 = 2.2e-10, DERIVED for rests from a thousandth to the whole of its size) and below the least pivot a held coordinate keeps there (1e-6, DERIVED). Construction's `MECHANISM` is the same fraction for a house's sparse factor, MEASURED there |
| `2n + 1` solves; `m_eff + N_L/|g|`; `x/(1+x)`; `max(0, ·)` | The law's form: n rests each advance at most twice; the reference and Avian's coefficients; the contact's unilateral law |
| T4's 1e-4 and T5's 1° | `Resolution`, each labelled in its test with its reason |
| The tests' boxes, laws, coefficients and angles | `Fixture`, in `cfg(test)` only |

One `StandIn` is added (the rest spring), no other job's number, and no data file changes.

## 4. Commits on the held slice 2 lane, in order

The lane's tip holds the guard red by design (REPORT §10). Each commit is green under the gates of
section 9 before the next.

1. **The seam.** `load_path.rs`, `load_path/statics.rs` and `load_path/tests.rs`, mounted in
   `avian_ext/mod.rs`; `ContactCompliance::force(penetration, closing)`, zero where `bears` is false
   and else `max(0, k·(overlap + rest) + c·closing)`: the law its module doc states, held at zero as
   the solver holds a normal impulse (READ `normal_part.rs`); section 2's entry in the fork's
   `OVERMATCH_PATCH.md`; `track/contact.rs::commit` calls `Sources::press` with each `laws.set` and
   `Sources::end_at` per settled tank; `AvianStep` in `cost.rs` gains `load_path_us` and the walk
   counts, filled by `net/ram.rs`'s `AvianDiagnostics` from `Walks`; the guard's lower clause goes,
   with its assert, sentence and `moved` reading (the owner's ruling, AUDIT §3), and it turns green;
   section 5's tests, each mutant's red run in the message. One commit: the guard turns green only
   with both the seam and Settle's calls.
2. **The instruments**, run on demand (`#[ignore]`): the throw probe from the lane's report folder
   (`throw/throw_probe.rs`, its nudge read as `38f00a776` had it) with section 6's straight cases
   and readings; the census (new, acting on nothing); the 48-start probe as `be94580ea` held it.
3. **The instruments go, and the report**: a new section of REPORT on the lane, its folder holding
   the readers and their outputs, never the raw logs; the tree is commit 1's again.
4. **Prose.** `track-contact.md`'s "Solved claims" gains a paragraph on the load path, pointing at
   the module; the glossary gains "load path" (it already uses "predictor", for the transmission).

## 5. The tests

Each names its invariant, who relies on it, and the mutant whose red run the commit message shows.
T2 to T5 mount Avian and `avian_ext::plugin` on generic fixtures, setting laws and sources as Settle
does; T6 is the walk alone; T1 and T7 mount the shipped tank (`headless_test/track_scorecard.rs`).
A mutant that stays green means a weak fixture, which the builder strengthens; the assert stays.
None is removed; the slab test and the bound's two rest tests run unchanged (section 9).

- **T1, `a_pivoting_belt_shoves_a_piece_at_about_its_own_speed`**, the lane's, its lower clause
  deleted. *Holds:* a belt leaves a piece it shoves at about its surface speed, never three times
  it. *Relies:* driving on rubble. *Mutant:* bear's body emptied, red at 3.424 m/s (MEASURED on the
  lane) against three times the belt's 0.236, 0.708 m/s (DERIVED).
- **T2, `a_contact_off_every_load_path_is_avians_own`.** A box pressed by a law, and apart from it a
  resting stack of three. *Holds:* the stack's poses, velocities and stored impulses are bit for bit
  the same with bear and with its body emptied, over 4 s. *Relies:* every contact no law loads (the
  bound, landings, the fork's guards). *Mutant:* (a) written on every prepared point (option 3's).
- **T3, `a_loaded_rest_sinks_no_further_than_under_its_own_weight`.** A box on a fixed slab and a
  box on a box, each pressed by a law 300 times its weight. *Holds:* on every loaded step, the first
  included, each loaded rest's overlap stays within its resting overlap plus `g/ω²` of its own point
  (`|g|` from `Gravity`, ω from its prepared coefficients), summed down the stack. *Relies:* the
  ride, a station reading a piece as ground. *Mutants:* `N_L` left out; the reference read from the
  point's warm start (option 3's first loaded step sank the brick 6.3 mm, MEASURED, REPORT §12).
- **T4, `a_body_on_a_load_path_starts_each_step_balanced`.** (i) A narrow kinematic bar pressing a
  box by a law and crossing its length at 0.156 m a step; (ii) a wide kinematic face pressing a box
  by a law while sliding over it at 0.3 m/s, then handing it the zero law; (iii) the bar lifting off
  faster than `(overlap + rest)·k/c`, where the law's form goes negative. *Holds:* after each step's
  first warm start the box's velocity has changed by what the predictor leaves unbalanced, by
  nothing in a release step, within 1e-4 of the law's `F·h/m` (`Resolution`: f32 sums of a dozen
  impulses). *Relies:* a wheel crossing a piece, a pivot's release, a station lifting off.
  *Mutants:* (i) the predictor fed last step's points; (ii) rest friction left at its prepared
  impulse, or a forceless source kept as a root; (iii) `force` unclamped.
- **T5, `the_predictor_agrees_with_the_settled_solver_over_the_tilt_sweep`**, C's sweep: a box on a
  fixed slab tilted 0 to 80° under a law face tilted 0 to 60°, in 5° steps, held 2 s, the law 300
  times the box's weight; `Fixture` μ 0.9 at the face and 0.3 at the slab, cones 41.99° and 16.70°
  (DERIVED), far enough apart that a cone at the wrong μ crosses grid points. *Holds:* at each grid
  point the predictor's verdict (held, or the coordinates it frees) is the settled solver's (the box
  at rest, or moved) and an independent oracle's: a two-face Coulomb wedge, held while the faces'
  angle stays under the summed friction angles (58.69°, DERIVED), and tipping, held while the force
  line through the face's contact meets the slab inside the footprint. Grid points within 1° of an
  oracle boundary are not judged (`Resolution`: the hold's settling decides there; the weight moves
  a boundary 0.19°, DERIVED: atan 1/300). *Relies:* every wedge and incline in a heap. *Mutants:*
  no slip rule; a rest's cone at the other face's μ; the law's force placed at the box's centre.
- **T6, `the_walk_ends_at_held_matter_lets_go_once_and_refuses_an_unprepared_neighbour`**, the pure
  walk over fixture constraint lists, across steps. *Holds:* nothing is delivered past a fixed body
  or a settled tank; a ring's closing rest is written and passes nothing on; a body the law has left
  is walked once, then leaves `Walked`; a dynamic body on a path's constraint without a solver body
  panics. *Relies:* Newton's third law at the ends, a cost that does not grow with play, ADR-0011.
  *Mutants:* a delivery into a settled tank; `Walked` keeping a release root; a skip for the panic.
- **T7, `a_tank_parked_on_pieces_falls_asleep`.** The tank at rest on flat ground, a brick across
  two bricks under the right run's `middle_station`, nothing keeping it awake. *Holds:* tank and
  bricks sleep within the 48-start probe's 30 s settle (READ). *Relies:* rest and headroom, an awake
  pile costing its points. *Mutant:* (a)'s reference read from each point's prepared impulse,
  option 3's loop (the house heap never slept, MEASURED, REPORT §12).

## 6. The probes, in order

Each reading has a believable range with absurd ends; none is a pinned value. A reading past an
absurd end points at a missing or wrong law, never at a number to tune.

**P1, the throw probe.** Small, brick and block (REPORT §10's 1.85, 3.87 and 11.1 kg, MEASURED),
three nudged starts each: every pivot case of the probe, and each lying on the run's line ahead of
a straight drive at 1 and 5 m/s.
- *A loaded rest's sink*, the deepest overlap of the piece's ground points over its loaded steps.
  Believable: up to its resting overlap plus `g/ω²`, 0.108 mm on terrain (DERIVED). Absurd: a gap
  under it; 1 mm past the resting overlap, ten times the bound (Avian's own sank 57.9 mm, MEASURED).
- *The release speed*, the piece's speed change over its release step, the first under no law.
  Believable: 0 to its material ceiling `F/√(k·m)` (attack C), `k = E·A/t`, F the law's last load
  on it, E its row's (8.6 GPa for brick, READ `materials.ron`): about 0.13, 0.10 and 0.06 m/s for
  small, brick and block (DERIVED: F 10.45 kN on the small piece, from its ground's 54.4 N·s a
  substep, and 12.4 kN on the brick, MEASURED, REPORT §10; the block's ASSUMED 12.4 kN). Absurd:
  above it. In the pivot it leaves at the belt's sliding speed plus at most that.
- *The release jump*, its travel from release to rest. Believable: up to `v²/2μg` of the speed it
  leaves with, plus 1 mm: 5.0 mm at the belt's 0.236 m/s, 9.2 mm at the shoe's 0.32 m/s (DERIVED,
  μ 0.570; the shoe's speed READ, AUDIT §3). Absurd: above it; straight, above 1 mm.
- *At 5 m/s, the piece's peak spin while loaded.* Believable: up to about 11 rad/s, twice the 5.5
  rad/s mean of a brick's 70 mm rise over its 0.25 m in the 50 ms a wheel takes to cross it, a rise
  from rest to rest (DERIVED). Absurd: tens of rad/s, the lag's class (465 rad/s, DERIVED above).
The design dies on the brick reading past any absurd end, or on a red guard.

**P2, A's heap census**, one tick, instrument only: the 48-start probe's house heap settled 30 s,
(i) the predictor over every body under its weight alone, then (ii) each top piece pressed in turn
by a station's 12.4 kN along its top's normal. It records per body its free coordinates and rests'
faces, and per walk the bodies, rest points, solves and µs, which price section 7 locally.
- (i) Believable: every body held. Absurd: a body the predictor frees that the solver holds at rest.
- (ii) An observation: the share of pressed pieces whose walk ends held on terrain with nothing
  free. Absurd: a piece lying flat on flat ground read as free, or every piece held through every
  layer, the fixed arm's lump. Read body by body, it under-counts a heap's collective give (P3's).

**P3, the 48-start heap drive** (REPORT §11's, straight and pivot, 48 starts each).
- *Rise and landing heave.* Believable: from about the loose heap's 0.35 m and 13.4 m/s² to well
  short of the same heap fixed, hull off, 0.94 m and 40.6 m/s² (MEASURED, REPORT §11): the store
  was part of the loose heap's give, and loose rubble bears about 39 kPa in local shear against the
  track's 107 kPa (DERIVED in attack B). Absurd: the fixed heap's ride, a lump; a rise near zero.
- *Fast pieces*, by what bore on them: run law, stop, belly, other; and standing blocks freed under
  a path, against main. Absurd: a piece leaving a law faster than P1's bound, or a stop faster than
  section 8's 1.0 m/s; a stop through a piece. The stops' and the belly's count (a stop bore on 3 of
  19 fast pieces, MEASURED, AUDIT) and their absurd ends are section 8's residual's evidence.
- *The house heap with the tank parked on it.* Absurd: awake after the 30 s settle (option 3: 462
  pieces awake, MEASURED); main's sleep at 13.1 s (MEASURED) is a reference, not a target.
- *The hall tank's weight on its belts against its underside.* Believable: the underside's share
  near the trial's 0 to 2 %. Absurd: back near main's 69 to 85 % (both MEASURED, DESIGN §6.2).

**P4, the owner's drive.** The hall junction and a brick row (DESIGN §6.2), a pivot on rubble, the
house heap at 1 and 5 m/s. The owner judges the ride over heaps, pieces shoved at the belt's pace,
no fling, and the hull's heave.

## 7. Cost against the contact solve

Inputs, MEASURED in E3: the contact solve (Avian's step less the belts, the contact readout and
island sleep) 17.02 to 19.29 ms of a 22.42 to 24.86 ms tick; the solver 7.05 to 7.88 ms over 2,279
to 2,614 constraints; a working tank 10.60 to 11.79 ms a tick (DERIVED in E3). DERIVED, per step
with a working tank on a heap:

| Part | Size | Cost |
|---|---|---|
| Index | one pass over 2,279 to 2,614 constraints at 5 to 20 ns each (ASSUMED) | 0.01 to 0.05 ms |
| Predictor | 30 to 150 bodies (B's 10 to 40 pressed pieces, one to three layers below, ASSUMED) × one to three solves × 600 to 1,900 multiply-adds (110 a rest point over 4 to 16, 150 for the factor and two columns) at 1 to 2 G a second (ASSUMED, one hosted core) | 0.01 to 0.9 ms |
| Writes | 120 to 2,400 points × 20 ns (ASSUMED) | under 0.05 ms |
| Total | | 0.02 to 1.0 ms: 0.1 to 5.9 % of the contact solve |

A step with no source and no walked body costs nothing; the idle tick is unchanged. Groups solve in
parallel, so two working tanks on separate heaps share the two hosted cores. Avian's work per point
is unchanged. Unpriced, both read by the probes: a pile kept awake costs its points (option 3 added
41 % on the straight drive, MEASURED), and a heap that gives way wakes more pieces than a lump.

**How the hosted run prices it.** After the merge, the orchestrator runs E3's recipe
(`scripts/aws/drive/e3-junction-shuttle.json`, 600 s, three nudges) as a same-host A/B, the merge's
parent against the merge, since the last run's 7.7 to 8.1 % move was most likely the host's (E3).
Its reader sets `load_path_us` and the walk counts (bodies, rest points, solves) against the
contact solve and the tick, and pairs the awake means bin by bin, which carry the sleep's share.

## 8. What it deletes, and what stays carried

**Deletes.** The guard's lower clause, "no motion is absurd" (AUDIT §3: underived). Commit 2's
instruments, in commit 3. Nothing else: the lane's zero law starting cold (`60ddf1a5b`), on which
the release relies, `Laws::set`'s panic, `admit` and the join stay. B's `Carried` and `Pressed` are
not built, since nothing reads the solver's totals.

**Carried**, each named in the module doc where it is code:

| Piece | Where | Ends with |
|---|---|---|
| Stops and the belly press pieces with no law to evaluate at the step's start; their last impulse as a source would be the loop the attacks found. Their pairs keep Avian's reference: a stop carrying a station's 12.4 kN sinks 0.14 m into the brick, through its 0.07 m (DERIVED: 24 Hz, its effective mass about the brick's, ASSUMED), and as it lifts the overlap resolves at up to 1.0 m/s (DERIVED: bias 7.26 /s × 0.14 m), a position correction relaxation strips of its velocity. The predictor counts their first impulses as loads, so the rests below start balanced and stiff. P3 prices it. The backlog's destruction-20 meets the same store from construction's side | `load_path.rs` | the next lane: a law for the stop, its rubber's stiffness as data, then a source like the run |
| D10: a claim's last step drops a station's load at once; the predictor follows it in that step | `contact/forces.rs`, the join | DESIGN, unchanged |
| Multi-chunk presses in crumble's part solve (B's `Origin::Press`), whose touches would be the predictor's forces | not built | the owner's call; the next lane if P2 and P3 show held multi-chunk pieces carrying the hull |
| Single-chunk snapping: a cell split and a unit modulus of rupture | not built | the owner's later decision |

## 9. Brief for the builder

The builder reads this file, `AGENTS.md`, the six lenses, REPORT §10 to §13, AUDIT, DESIGN §6.2
and the vendored files section 2 names. Subject: the game's track and rubble physics, how a tank's
belts bear on loose building pieces. Game state only.

**Before the lane starts.** The orchestrator leases a bay for the lane at its tip. No lens backlog
row names a file it edits (READ on the lane): `src/avian_ext/load_path*`, `mod.rs` and
`compliance.rs`, `src/track/contact.rs`, `src/cost.rs`, `src/net/ram.rs`, `track-contact.md`,
the glossary, `src/headless_test/track_scorecard.rs` and the fork's `OVERMATCH_PATCH.md`. It leaves
`reaction_bound.rs` alone (section 2).

**Commits, in order:** section 4. **Gates, before each commit:** `cargo fmt --all --check`; CI
clippy, `scripts/serial-cargo clippy --locked --workspace --all-targets --features dev_ui,bitprobe
-- -D warnings`; targeted tests, `scripts/serial-cargo test --lib --features dev_ui,bitprobe
<module>`, for `avian_ext`, `tests::avian_compliant_contact`, `tests::avian_reaction_bound`,
`tests::avian_step_instants`, `track`, `headless_test`, `construction::breakage`,
`contact_transfer`, `debris`, `cost`, `net::ram`, `net::contact_census`, and the tree guards
`doc_citations`, `flow_boundary` and `net::tests::net_boundary`. No replicated type changes (the
cost record is a trace), so `net::protocol` is not due and `PROTOCOL_REV` stays. Format per file
with `rustfmt --edition 2024`. The lane works in its bay, commits to its lane branch, never pushes,
and keeps temporary files in the bay's `tmp/`. The six lenses run over its commits before the merge.

**Known hazards.** A run of minutes is detached, with no source edit until it lands.
- `a_short_slab_lifts_the_hull_alike_loose_and_fixed` takes its allowance from the loose slab's
  own sink, which the seam shrinks from millimetres to about its resting overlap (DERIVED). If it
  turns red, the lane stops and reports both lifts; the allowance stays the test's.
- Option 3 turned two of the bound's rest tests red (REPORT §12, MEASURED). Neither presses through
  a law, so no path reaches them; if either turns red, the lane stops and reports.
- Any other test pinning an emergent reading that turns red: the same; stop, report both readings.

**Carried code:** section 8's table, each piece named in its module doc. **The report shows:**
- The guard's reading before (3.424 m/s, MEASURED on the lane) and after.
- REPORT §12's 496 construction, debris, seam and transfer tests with bear and with its body
  emptied: every result and printed reading equal. Once, in the report; no test stays for it.
- P1, P2 and P3 against section 6's ranges, each absurd end met or named, on the same three nudged
  trajectories; every moved result as an observation for P4. `load_path_us` locally, P2's µs a walk.
- The tests added, each mutant's red run; lines added and removed; section 8's residuals with their
  counts from P3, the stop's law as the next lane; the open decision, `Origin::Press`.
