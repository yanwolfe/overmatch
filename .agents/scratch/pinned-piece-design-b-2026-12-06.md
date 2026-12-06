# Pinned piece, design B: the solver carries it (2026-12-06)

Subject: the game's track model, how a tank's belts bear on loose building pieces; game state
only. A paper design under the constraint that the solver carries every reaction on a loose piece
(ADR-0041 kept). Nothing built or run. REPORT = the slice 2 report on main (its cited files are on
the slice 2 lane branch); MEMO = `light-piece-support-options-2026-12-05.md`; AUDIT =
`slice2-premise-audit-2026-12-05.md`; DESIGN = `track-contact-build-design-2026-12-04.md`; E3 =
`hosted-e3-slice1-2026-12-05.md` (all in `.agents/scratch/`). Numbers are MEASURED (REPORT's unless
named), DERIVED (inputs named; an ASSUMED input says so) or READ (source named). The brick (0.25 ×
0.12 × 0.07 m, 3.87 kg) and its station load (12.4 kN) are the throw probe's fixture data.
**Decision: load-path stiffness and warm start**, one game-side seam, `avian_ext::load_path`, no
fork line, plus a press origin in crumble's part solve. The owner's decisions are in section 7.

## 1. The law

**A contact on a law's load path is the spring Avian would give it if it bore that load's mass,
and it starts each step carrying the load the law hands it.** Avian makes every contact a spring
of 24 Hz between dynamic bodies and 48 Hz against fixed matter, relative to the pair's effective
mass (READ, `solver/plugin.rs`, `update_contact_softness`): the mass a contact holds up only while
a body rests under its own weight. Under a station the brick passes 12.4 kN, 327 times its weight,
so its supports sink 57.9 mm at rest, and their stored impulse throws it at 9.08 m/s when the load
moves (MEASURED). **The missing truth is the load path:** which contacts carry a law's load down to
what the solver holds fixed, and how much. Settle knows each law's load before the solve. The seam
walks it down the step's prepared contacts and gives each contact on the path (a) Avian's own
coefficients at the reference mass `m_ref = m_eff + L/|g|`, so it sinks `g/ω²` as a body under its
own weight does (0.108 mm on fixed matter, 0.431 mm between pieces, DERIVED), and (b) a first
impulse that follows the law's load, so no support starts cold under it or keeps it once the law
has gone. Every impulse stays the solver's. A pressed multi-chunk piece also enters crumble's part
solve, as a landing does.

| Weighed against | Why not |
|---|---|
| Stiffness from stored impulses (MEMO option 3) | Built and reverted: Avian-soft wherever matching leaves a point cold (135 of 255 pivot steps), guard 0.919 m/s, heap never asleep, two rest tests red (MEASURED). It read the solver's own answer one step late; in a statically indeterminate pile, stiffness keyed to each contact's own load makes every split a fixed point, so nothing damps a drift (DERIVED; my hypothesis, REPORT left it untraced) |
| One global frequency (MEMO option 1) | 0.901 m/s (MEASURED), and it moves every contact in the game |
| Local stiffness at the substep's bound | 96 Hz at most (READ, `1/(2h)`); the brick needs 110 Hz, the small piece about 3,400 Hz (AUDIT, DERIVED) |
| Dominance, shock propagation | A dominant side takes `SolverBodyInertia::DUMMY` in the normal and friction parts (READ, `plugin.rs`): the support's grip loses the load (Q2), the reaction goes nowhere (Q8), and a pile solved from the ground up is a solid lump (the fixed heap: 0.94 m, 40.6 m/s², MEASURED) |
| Mass scaling, gravity compensated | The piece answers sideways loads as a heavy one: under the pivot's net 0.6 kN (H2) the brick at 1,270 kg takes 0.5 s to reach the belt's 0.24 m/s, against 1.5 ms at 3.87 kg (DERIVED) |
| A pinned column solved together | Exact, but 4 to 19 Mflop a step for a tank on a heap, 1 to 10 ms at 2 to 4 Gflop/s on a hosted core (DERIVED, rate ASSUMED), and a fork stage inside the substep. The fallback if (b) falls short (section 9) |

## 2. Where it lives

`src/avian_ext/load_path.rs`, between `compliance` and `reaction_bound` in `avian_ext/mod.rs`, and
listed as game-side in the fork's `OVERMATCH_PATCH.md`.

**Interface.** `Source { tank, contact: ContactId, piece, load: f32, along: Dir3 }` is a law's
force on one piece this step (N, `Σ k·(penetration + rest)` over its manifold's points), pushed by
Settle's serial commit beside `Laws::set`, in ascending tank order. `Pressed { load }`, on a piece,
is the law load it last took while awake. `Carried` holds each path pair's summed
`warm_start_normal_impulse` at the step's end (N·s), by `ContactId`, over all its manifolds.

**Instants in `PhysicsSchedule`.** The narrow phase, `BeltStep` (now also pushing sources) and
`compliance::apply_laws` stay as on the lane. Then:
1. **`load_path::bear`**, after `apply_laws`, before `reaction_bound::locate` (the ambiguity check
   refuses two unordered writers of the constraint graph, REPORT §12) and before
   `SolverSystems::PreSubstep`, so `ContactTransfers` records its first impulses. It walks per tank
   in parallel, merges each pair over tanks in `ContactId` order, and writes per pair in parallel.
2. **`load_path::carry`**, after `SolverSystems::StoreContactImpulses`, before `BeltClose`: fills
   `Carried` and `Pressed`.
3. Crumble, where it runs today: a group a source named this step is assessed as pressed (Q5).

**The walk** starts from the tank's sources and last step's `Pressed` pieces. `d` is the law's push
on its piece. A body's support pairs are its prepared constraints whose normal, as a push on the
body, opposes `d`: `w = max(0, −n·d) > 0`. `C_j` is pair `j`'s carried total (`Carried`, else its
matched warm starts summed), and `S = Σ C_k w_k` the body's carried support along `d`.
- A body passes its law load `L` and its change `ΔL` (both linear, one pass) to the body across
  each support pair in shares `s_j = C_j w_j / S`, the solver's own last split; with no history
  (`S = 0`), `w_j / Σ w_k`. A source piece's `ΔL` is `L` less its `Pressed`.
- It visits a body once per tank, after every pair above it has delivered; a ring of pieces each
  resting on the next is cut at its lowest `ContactId`. It ends at a body the solver holds fixed
  (terrain, standing construction), at a sleeping body (its pairs are not prepared), and at a body
  with no support pair, which the load accelerates: game states, each named beside its skip.

**What it writes.** A pair on no path: nothing, so Avian's contact bit for bit.
- **(a)** Each point of a support pair of a body carrying `L`: `x = (m_eff + L/|g|)·a₂/m_eff`,
  with `a₂` the point's own `mass_scale/impulse_scale` (its own 24 or 48 Hz); then `mass_scale =
  x/(1+x)`, `impulse_scale = 1/(1+x)`, bias unchanged. At `L = 0` these are Avian's coefficients
  exactly; at `|g| = 0`, the rigid limit. The source pair keeps the law's coefficients.
- **(b)** A support pair's total becomes `max(0, C_j·(1 + h·ΔL/S))`, the solver's last statics
  scaled with the load; with no history, `C_j + h·ΔL·s_j·w_j`, the share's normal part, never
  above a frictionless support's statics (DERIVED), so an unknown configuration starts low rather
  than kicks. Matched points keep their ratio, a cold point takes the matched mean (equal shares
  when all are cold), and all scale to the total, undoing any duplicated match. A cold run point
  starts at its law's steady impulse, `h·k·(penetration + rest)`; a zero law stays cold
  (`60ddf1a5b`, kept). The floor at zero is the contact's own unilateral law. A point in a
  `reaction_bound` group takes (a) only; its impulse and limit stay the bound's.

**Invariants a test may name.** Off every path, Avian's bit for bit; on one, a law-load sink at
most `g/ω²` past Avian's sag; constant laws, constant references; no coefficient reads the solver.

**Deletes.** From the slice 2 lane branch: the lower clause ("no motion is absurd") of
`a_pivoting_belt_shoves_a_piece_at_about_its_own_speed`, underived (AUDIT §3). From main:
crumble's landing-only selection, as `Origin` (`construction/fracture.rs`) gains `Press`.

## 3. Numbers it adds

None authored. It reads `|g|` from Avian's `Gravity` (READ, `dynamics/integrator/mod.rs`); `h`,
`ω` and `ζ` from Avian's defaults and the step (factor 1.5, ζ 10, dt 31.25 ms, 6 substeps, READ:
Avian's `Resolution`, unchanged); `L`, `d`, `k` and rest from Settle's law; the seams' strengths and
fracture energies from `materials.ron` (READ, facts with their labels); crumble's pass cap as it
stands. `m_eff + L/|g|`, `max(0, −n·d)`, the shares and the zero floors are the law's form.

## 4. The hard cases

**H1. A lone brick on flat terrain, straight, 1 and 5 m/s.** The brick is a source, up to 12.4 kN
with `d` down; its one support pair is the terrain, `w = 1`. (a) makes each ground point's
reference 0.64 + 1,266 kg (DERIVED: 0.642 kg a corner, 12.4 kN over `|g|`), so the brick sinks at
most 0.108 mm, against 57.9 mm today (MEASURED). (b): in the step the load arrives, the ground's
total rises by `h·ΔL` while the run's points start at their law's impulse, so the first substep's
warm starts cancel, where today the run's alone drive the brick down at `F·h/m` = 16.7 m/s
(DERIVED). Straight, the belt lies still on the ground and drags nothing. At 5 m/s the load
arrives within about 1.6 steps (0.25 m at 5 m/s, DERIVED), and (b) takes any step's change.
Seen: the wheel climbs the brick's 70 mm and the hull rocks over it; the brick stays. On target.

**H2. The same brick in a pivot.** Loads as in H1; the belt slides over the ground at the shoe's
0.27 to 0.32 m/s (AUDIT §3). Both grips carry the load from the first substep: belt on brick
`√(0.6·0.65)` = 0.62, brick on terrain `√(0.65·0.5)` = 0.57 (READ: `materials.ron`,
`ground_types.ron`, the geometric mean in `substances.rs`). The belt's cap, 0.62 × 12.4 = 7.7 kN,
beats the ground's, 0.57 × 12.44 = 7.1 kN (DERIVED), so the brick slides on the terrain with the
belt. As the station leaves, (b) takes the load off the ground; the brick stops within `v²/2μg` =
5 mm (DERIVED).
Seen: the brick is dragged sideways at about the track's speed, then left behind. On target. The
winner hangs on two coefficients labelled Unknown and StandIn; reversed, the belt slips over a
brick that stays, also on target. The guard's upper clause (0.708 m/s) holds either way.

**H3. A brick on a brick on terrain, one station.** The walk: top brick, the bricks' pair (24 Hz),
lower brick, terrain (48 Hz); flat, so each pair carries `L`, and the sink is at most 0.431 +
0.108 = 0.54 mm (DERIVED). In a pivot the weakest grip in the chain slips: the bricks' 0.65 holds
the belt's 0.62, the terrain's 0.57 does not, so the two slide as one (DERIVED). Only a chain that
carries the load at every level picks the right grip.
Seen: the wheel climbs 140 mm; the stack stays (straight) or is dragged as one (pivot). On target.

**H4. A heap several layers deep under the front half, 5 m/s.** Every claimed piece under the
front stations is a source; the walk fans down each layer, a deep pair's small share barely moving
its reference. No path contact holds more than `g/ω²` of overlap and none starts cold, so nothing
is thrown by stored energy. The heap yields as granular matter, friction scaled by load: pieces
slide where their tangential load passes `μN`, roll where the load's line leaves their base, crack
under the press (Q5), and are squeezed out at the belt's and hull's speeds. Brick rubble as a
cohesionless layer bears about 140 kPa under a track against the fixture tank's 107 kPa (DERIVED:
Terzaghi's `0.5·γ·B·N_γ`, porosity 0.4 and a 0.725 × 3.6 m footprint ASSUMED, φ = atan 0.65,
Vesic's `N_γ` = 35, 57 t READ), so a real tank settles into a broad heap as it packs.
Seen: the front climbs on; pieces slide and roll away at walking pace, some crack; the hull settles
and the tracks claw through. No bounce, no fling. On target in kind; the ride height is Unknown
(section 9, point 1).

**H5. A long slab or a felled trunk under several stations.** Each station's law is a source on the
one piece, whose load is their sum; (b) follows the sum as stations hand over. On flat ground the
supports spread under it and nothing bends. Over a gap the supports are its ends: a multi-chunk
masonry slab 0.2 × 0.2 m over 0.4 m under one station bends at `M/Z` = 1,240 N·m / 1.33e-3 m³ =
0.93 MPa against its seam's 0.69 MPa (DERIVED; strength READ), cracks near mid-span and drops as
its parts. A trunk, a building of wood, 0.4 m thick over 3 m bends at 1.5 MPa (DERIVED) against the
green-wood rows' 36 to 63 MPa (READ), and holds.
Seen: the slab carries the tank like ground; over a gap, masonry snaps under the wheel and a trunk
carries it. On target.

**H6. A heavy wall chunk, hundreds of kilograms, under one station.** At 300 kg (ASSUMED) Avian's
own sink under 12.4 kN is about 0.45 mm; with (a), 0.09 mm (DERIVED): the solver already carries
this case, and the seam scales with the load, asking no mass. In a pivot its grip, 0.57 × (12.4 +
2.9) kN = 8.7 kN, beats the belt's 7.7 kN, so it stays and the belt slides over it. The caps cross
at about 120 kg (DERIVED), an observation, not a rule.
Seen: the track climbs over the chunk, which stays. On target.

**H7. A tank at rest on a heap.** Constant laws, so `ΔL = 0`: (a)'s references hold still, (b)
only restores carried totals, and every path contact is a fixed linear spring. No coefficient reads
the solver's answer, so the drift I attribute to option 3 has no loop to run in. Tank and pile are
one island and sleep by Avian's rule, as on main (13.1 s, MEASURED).
Seen: tank and pile go still and stay still. On target if section 8's sleep fixture agrees.

**H8. Release as the track rolls off a pinned piece.** `L` falls with the station's depth, and on
the claim's last step D10 drops what is left (DESIGN, a StandIn, unchanged). (b) takes each step's
fall off the supports in that step, where today's release leaves 35.7 N·s unopposed and lifts the
brick at 9.08 m/s with 342 rad/s (MEASURED); the run's zero law starts cold. The overlap left, at
most 0.108 mm, is below the brick's own sag at Avian's coefficients, 0.16 to 0.33 mm on four or two
points (DERIVED: 0.642 kg a corner, `(2π·48 Hz)²`), so the bias pushes nothing out.
Seen: the piece lies where the track leaves it, or slides to rest within millimetres. On target.

**H9. A piece pinned between a station and a body that moves.** Another hull is dynamic, so the
walk enters it: the piece's pair with it takes the reference, the hull's own pairs barely change
(its effective mass dwarfs `L/|g|`), and it carries the reaction on its own belts' laws. A falling
chunk beneath the piece ends the walk if it has no support; the load accelerates both until the
law's depth, and so its load, falls. A chunk falling on top pushes along `d`, so it is off the
path: its blow is Avian's, its landing crumble's.
Seen: a brick squeezed between two tanks stays clamped and moves with them. On target.

**H10. A piece pinned against standing construction that can break.** The solver holds it fixed,
so the walk ends there; that pair takes (a) while `reaction_bound` keeps its impulse, limit and
budget. Once the budget is spent the bound clamps, the piece presses into the cell, and the cell's
breakage law answers, as on main; a multi-chunk piece is also assessed as pressed.
Seen: a brick pressed against a wall's foot holds, or the cell gives once its budget is spent.

## 5. The questions

- **Q1, the load path.** In through the run's compliant contact, out through solver contacts
  referenced to the load they carry, down to what the solver holds fixed: normal impulses only.
- **Q2, friction under load.** Avian caps each pair's friction at `μ` times its normal impulse,
  which holds the load from the first substep, so the belt's drag and the support's grip both
  scale with it, and the weakest grip in a chain slips (H2, H3).
- **Q3, the heap.** Granular yield: sliding, rolling, packing, cracking, with no stored energy to
  bounce or throw (H4).
- **Q4, release.** The piece keeps what the press gave it: nothing in a straight drive, at most the
  shoe's 0.27 to 0.32 m/s in a pivot. The warm start follows the law down, and the overlap left is
  below the piece's own sag (H8).
- **Q5, breaking.** A pressed multi-chunk group goes through crumble's part solve and kernel, its
  touches read from `ContactTransfers` as a landing's are, the law's run included; its seams'
  tension and shear strengths decide. No landing energy caps it: the load holds the press and does
  12.4 J a millimetre against a crack's `G·A` = 0.4 J (DERIVED: 10 J/m² over 0.04 m²). It becomes
  its parts, each a body, as a landing's fragments do. A single chunk never breaks.
- **Q6, rest.** Constant laws give constant references and unchanged first impulses, so the pile
  sleeps with its tank by Avian's rule (H7). **Q7, cost:** section 6.
- **Q8, Newton's third law.** Every impulse, first impulses included, is the solver's, equal and
  opposite on its pair's two bodies; a reaction ends in the terrain, another body, or standing
  construction's budget.

## 6. Cost against the contact solve

Inputs, MEASURED: the contact solve, 17.02 to 19.29 ms of a 22.42 to 24.86 ms tick, and the solver
7.05 to 7.88 ms over 2,279 to 2,614 constraints (E3); the face scan, 8 ns a point (E3); 7,590 to
8,100 prepared points a step in the heap drives, of which option 3 rewrote 957 to 1,290 (REPORT
§12). Path size, DERIVED: 10 to 40 claimed pieces a tank × 5 to 8 pairs reached × 4 points.

| Part | DERIVED |
|---|---|
| Index of the prepared constraints by body, once a step | 2,614 × 8 ns = 0.02 ms |
| Walk over the pairs reached, a tank | 330 × 100 ns (a lookup and a list scan, ASSUMED) = 0.03 ms |
| Write (a) and (b), a tank | 1,300 × 16 to 32 ns (two to four scans, ASSUMED) = 0.02 to 0.04 ms |
| `carry`, a tank | 1,300 × 8 ns = 0.01 ms |
| Total | under 0.1 ms a tank: under 0.6 % of the contact solve |

Avian's own work per point is unchanged: the same points and passes, other coefficients. Two
Unknowns, both read by section 8's probes: a pile kept awake costs its points (option 3's added
41 % in the straight drive, MEASURED); presses add crumble solves for claimed multi-chunk groups,
against a landing law that costs 0.67 to 0.79 ms a tick today (E3).

## 7. Rules it bends, and the owner's decisions

- **Upstream's direction.** Box2D's experiment softens contacts between unequal masses (AUDIT §1);
  this stiffens contacts under a law's load. A divergence, so it lives at one game-side seam, its
  reason in the module: Avian references softness to the pair's own mass, which is the borne mass
  only under a body's own weight.
- **The 32 Hz move's rule**, "contacts carrying a physical law do not move" (AUDIT): these carry a
  law's load, not its spring. Their frequency stays Avian's; their reference mass moves.
- **ADR-0041 kept.** Every reaction is the solver's, and the walk asks no body what it is or how
  heavy, only whether a law's load crosses a contact and whether the solver holds a body fixed. It
  is not the rejected custom reaction law: nothing outside the solver computes a reaction.
- **Kept:** one number, one job; one path; ADR-0014 and ADR-0037 (server step state built from the
  law); parallel by ownership (a walk per tank, merged in `ContactId` order); ADR-0011 (a source on
  an unprepared contact panics: Settle and `bear` read one narrow phase).
- **Rulings.** A higher ride makes a belly on rubble, which should stay rare, likelier: the heap
  probe counts it. Presses add work for headroom and "least noticeable first" to weigh.

The owner decides:
1. A ride over heaps above main's 0.35 m, since main's give was partly the store that threw pieces.
2. Presses as loads in crumble's part solve (`Origin::Press`).
3. A single chunk, one bake cell of about 0.2 m, never breaks: the model's floor.
4. The guard's lower clause dropped.
5. This seam as a named divergence from upstream's direction.

## 8. Refuting fixtures, and the cheapest probe

| Claim | Fixture that refutes it |
|---|---|
| A loaded support sinks at most `g/ω²` past Avian's sag | A box on a fixed slab under a law 300 times its weight sinks over 0.2 mm after its first loaded step; a stack of two, over 0.6 mm |
| No support starts cold under a load | In the probe's pivot, a first substep whose warm starts alone move the brick faster than the shoe's 0.32 m/s |
| Nothing is flung | The guard's upper clause, 0.708 m/s, red with the seam |
| Release has no kick | A probe piece leaving its last loaded step faster than 0.32 m/s |
| The weakest grip in a chain slips | H3's stack in a pivot, its top brick slipping on the lower one |
| Off every path, Avian's own | Any of REPORT §12's 496 construction, debris, seam and transfer tests differing in result or printed reading with and without the plugin line |
| A pile at rest sleeps | The house heap with a tank parked on it still awake well past main's 13.1 s |
| The heap gives way | The 48-start straight drive reading the fixed heap: rise 0.94 m or heave 40.6 m/s² |
| A press cracks over a gap, not on flat | A two-chunk 0.4 m masonry span cracking on flat ground, or holding over the gap |
| Under 0.1 ms a tank | Hosted E3 with the seam reading more |

**The cheapest probe that would kill it:** REPORT's throw probe on the slice 2 lane branch with (a)
and (b): the small piece, the brick and the block under the middle station, three 10 s runs. A sink
above about 1 mm past the first loaded step, or a red guard, kills the design.

## 9. Where it is weakest

1. **The ride.** Stiff supports leave the heap only its granular yield, and main's give was partly
   the store. The hull may ride anywhere between 0.35 and 0.94 m (MEASURED ends). H4's estimate
   says a broad real heap bears a track, so a higher ride may still be believable; the owner judges.
2. **Rigid piles.** Stiff contacts across a statically indeterminate pile may jitter where Avian's
   soft ones settle. The reference reads no solver output, which removes the loop I blame for
   option 3's awake heap, but rigidity alone is not ruled out; H7's fixture settles it.
3. **(b) predicts totals, not moments.** A load crossing a piece at 5 m/s moves 0.156 m a step
   (DERIVED); the split between points lags, Gauss-Seidel leaves about 0.45 of the error a sweep
   for a diagonal pair (DERIVED), and the first substep moves the piece by the rest. Cold, soft
   supports sank option 3's brick about 20 mm (MEASURED); cold, stiff ones sink less, by an Unknown
   amount. Remedy: split increments by statics about the load's point; then the column solve.
4. **The no-history split** starts wedged pieces low (by `w²` against frictionless statics,
   DERIVED): a fresh wedge under load sinks for a substep before the solve catches it.
5. **Loads no law names stay Avian's.** A heavy chunk resting on a brick still sinks it as today;
   the seam supplies the borne mass only where it is known before the solve.
6. **The press** changes crumble's law, and its cost is Unknown.
7. **Coarse atoms.** A bake cell is stronger than the bricks it stands for: on points, real bricks
   snap where a cell holds, which stiffens heaps further (point 1). A cell past its strength could
   leave the sim as dust, a destruction saving and a give; not designed here.
8. **Upstream.** If Avian adopts softer contacts between unequal masses, this seam stands against
   it at every update. **D10 stays:** a claim's last step still drops a whole station's load at
   once; (b) follows it, but the law itself steps.
