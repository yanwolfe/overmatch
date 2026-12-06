# Pinned pieces join fixed matter: design C (2026-12-06)

Subject: the game's track and environment-destruction physics, how a tank's belts bear on loose
building pieces; game state only. A paper design, nothing built or run: one of three answers to
"how does a station's load pass through a loose piece too light for the solver to hold?". Sources
in `.agents/scratch/`: REPORT `track-contact-slice-2-2026-12-05.md`, AUDIT
`slice2-premise-audit-2026-12-05.md`, MEMO `light-piece-support-options-2026-12-05.md`, BUILD
`track-contact-build-design-2026-12-04.md`, REST `rest-per-piece-design-2026-12-02.md`, E3
`hosted-e3-slice1-2026-12-05.md`; CD `.agents/docs/design/construction-destruction.md`; code on
main and the slice 2 lane branch; engine facts from `vendor/avian3d-0.8.0-overmatch/src/`. Every
number is MEASURED (source named), DERIVED (inputs named) or READ (file named).

## 1. The law, and the missing truth

**Statics decides, and the matter changes state.** A piece a belt station bears on is *held* when
the station's load, the shoe's friction cone, its weight and the contacts it rests on admit static
equilibrium (support forces inside the Coulomb cones of the substances' friction, forces and
moments balanced), each piece it rests on judged in turn with the forces it is handed, down to
fixed matter; otherwise it is *yielding*. A held piece is fixed matter while a station holds it:
the station's law is set on the hull alone (Applied), exact because nothing it acts on can move
along it, and its reaction passes down the walk to terrain, which takes it, or to standing
construction, which keeps what its bonds return. At the step's end it joins the static world; it
leaves cold when no station holds it, a support gives, or a push spends its clamp. A yielding piece
stays with the solver, which moves it, so its contacts carry momentum, never the station's load. A
held group whose joints cannot carry the walk's forces cracks by the existing kernel; a cell holds.

**The missing truth: a pinched piece's stiffness is its material's, not its mass's.** Under one
station's 12.4 kN (MEASURED, REPORT §10) a brick on rigid ground is a spring of `E·A/t` = 3.7 GN/m
(DERIVED: E 8.6 GPa READ `materials.ron`; the fixture brick's 0.03 m² face and 0.07 m, READ
REPORT). It stores `½F²/k` = 0.021 J and could leave at `F/√(k·m)` = 0.10 m/s (DERIVED). The solver
holds the same brick at `m_eff·ω²`, 55 to 76 kN/m at each of two points (DERIVED, REPORT §10), 24,000
to 34,000 times softer, and gives back 29 to 50 J at release (MEASURED, REPORT §10). No setting of a 32 Hz × 6 step
reaches the material's stiffness (AUDIT §1: at most 96 Hz resolvable, at least 110 Hz needed for
the brick). Its rigid limit, fixed matter, is the nearest state the step can hold.

## 2. Where it lives

- **`src/track/contact/pin.rs`** (new): the walk. One feasibility LP per piece, six rows (force,
  moment), a column per edge of each contact's linearized cone, top-down from each claim; a
  yielding support is dropped and the piece above judged again (the yielding set only grows).
  Bland's rule, so it always terminates.
- **`src/debris/fixed.rs`** (`freeze.rs` widened): one switch and one support index for loose
  matter joining fixed matter, at rest (today's freeze) or pinched; never both.
- **Readers:** `contact.rs` (Settle calls `judge` before `SideReading::join`), `rubble.rs`
  (`friction()` reads a pinch's grip), `avian_ext/reaction_bound.rs` (a pinched piece is a group
  budgeted by its clamp), `debris/crumble.rs` (the walk's touches; signature unchanged).

```rust
pub(crate) struct Load { piece: Entity, holder: Entity, points: ArrayVec<(Vec3, Vec3), 4>, friction: f32 }
pub(crate) enum Verdict { Held(Clamp), Yielding }                     // per piece, per step
pub(crate) struct Clamp { supports: Vec<Support>, grip: f32, budget: f32 }   // grip: μ; budget: N
pub(crate) struct Support { collider: Entity, point: Vec3, normal: Dir3, friction: f32, force: Vec3 }
pub(crate) fn judge(loads: &[Load], world: &PinWorld) -> Judgement;     // Settle, parallel by tank
pub(crate) struct Judgement { verdicts: BTreeMap<Entity, Verdict>, asks: Vec<Ask>, touches: Vec<(Entity, Vec<Touch>, f32)> }
#[derive(Component)] pub(crate) enum Fixed { Rest { island: u32 /* today's Frozen */ }, Pinch { holders: Vec<Entity>, clamp: Clamp } }
#[derive(Component)] pub(crate) struct Pushed { by: Entity }   // spent by `by`: held, not joined, while they touch
```

`PinWorld` reads the step's `ContactGraph` for dynamic pieces and the recorded supports of joined
ones, whose pairs never return (static-static is skipped, READ `bvh_broad_phase.rs`).

| Instant (`PhysicsSchedule` unless named) | What design C adds |
|---|---|
| Read, `BeltRead` | Nothing. A joined piece is a static collider: from slice 3 the sampled support reads it (`contact::delivery`); before, the run solves the law against it, exact because the static side does not move |
| Settle, `BeltStep` | Loads: run claims on dynamic pieces, the reading's patches on joined ones. `judge` per tank; pieces two tanks load, in one serial pass after. A held claim on a dynamic piece enters the join as one Applied region (its depth over the whole station, D10) and its run manifold takes the zero law, which starts cold (`60ddf1a5b`). Asks go to `FixedMatter::yield_to` with the rest |
| the solve | `reaction_bound` returns a mover no more than a pinched piece's budget; a spent piece queues its release with `Pushed` |
| Close, `BeltClose` | Nothing: a held piece is a fixed support, so the rest verdict can pass |
| FixedPostUpdate, after Writeback, before `freeze` | `fixed::apply`: joins (`RigidBody::Static`, zero velocity, `Fixed::Pinch`), releases (`Dynamic`, `Change::Lost` into the support index, holders woken), `Pushed` dropped once its pair stops touching |
| breakage stage | `crumble` runs the walk's touches; a cracked group splits as any (`PendingSplit`) |

**Invariants.** I1: no station's load is solved through a held piece (zero law in its first step,
static after). I2: a pinch's supports are fixed or pinched; one gone without a `Change` panics,
naming both. I3: body types change only after Writeback, outside the broad phase's window (U1,
READ BUILD). I4: the verdict reads friction, geometry, the station's law and weight; nothing else.

**Deletes.** From main: `Frozen` (now `Fixed::Rest`); ADR-0041's "a piece takes its equal and
opposite reaction through the solver" (amended); with slice 3, `RubbleQuery::supports`'s exclusion
of run-meeting colliders. From the slice 2 lane branch: D5's premise (the slab passes its load down
through its own contacts); the guard's lower clause (AUDIT §3); D10 and the under-carry shrink to
yielding claims and a held piece's first step. It keeps `60ddf1a5b` and `d46840269` and lands on
that branch in place of D5, before slice 3.

## 3. Every number it adds

| Number | Job | Value and reason |
|---|---|---|
| Cone edges | `Resolution` | 8, circumscribed. Overstates μ by at most 8.2 % between edges (DERIVED, `1/cos 22.5° − 1`), so it errs toward held, which stores nothing |
| LP tolerance | `Resolution` | f64, relative 1e-9: conditioning of six rows, never a behaviour's end |

Nothing else: the grip, the budget and the pinch's energy (load × the piece's thickness along it)
derive each step from data. No `Taste`, `Unit` or `StandIn` is added; D10 and the under-carry narrow.

## 4. The hard cases

Inputs: the fixture brick, 0.12 × 0.07 × 0.25 m, 3.87 kg (READ REPORT §10); pair friction by the
geometric mean (READ `materials.ron`): shoe 0.6 and brick 0.65 give 0.624, brick on terrain (0.5,
a `StandIn`, READ `ground_types.ron`) gives 0.570, brick on brick 0.65. Self-locking holds while
the angle between shoe and support normals stays under 61.7° (shoe, brick, terrain) or 65.0° (shoe,
brick, brick) (DERIVED, summed friction angles). The run law pushes a yielding piece at most at
`b·d`, `b` = 10.2 /s (DERIVED, `compliance.rs` coefficients at the support law's `k'/c'`, READ), `d`
the claim's depth, 0.12 to 0.19 m (MEASURED, REPORT §10).

**H1, a lone brick, straight at 1 and 5 m/s.** (1) The climbing face reaches the brick; its run
pair is a claim. Settle: held while the face's tilt stays under 61.7° and the force line through
the top edge meets the ground inside the footprint (`0.07·tan θ` within 0.25 m lengthwise, to 74°;
within 0.12 m across, to 60°, DERIVED). Applied: the face rises onto a 70 mm curb, and the brick
carries only its weight. (2) At the step's end it joins; the stations over it read it as a curb
and lift. (3) The last station leaves: released cold (§5, Q4). At 5 m/s the face's closing speed
enters the Applied law's damper as on any curb. A brick on end meets the face past 61.7°: it
yields and is pushed ahead by the track's own motion. **Seen:** the track rolls over, the wheels
lift, the brick lies where it was. **Met.**

**H2, the same brick in a pivot.** Flat on flat: held, Applied, joined. The shoes scrub over it at
0.27 to 0.32 m/s (DERIVED, AUDIT §3). The grip reads `min(0.624, 0.570·(N + mg)/N)` = 0.572
(DERIVED, N 12.4 kN, mg 38 N): the hull slides on the brick-on-ground interface; the brick stays.
A real brick here goes with the shoe at about 0.3 m/s, its support gripping less than the shoe.
Peak 0 m/s against the guard's 0.708 (READ AUDIT). **Seen:** the tank turns on the brick and leaves
it where it lay. **Met** at the target's "stays" end (owner decision O1).

**H3, brick on brick on terrain, one station.** The top brick's LP: support the lower brick, face
on face; held, it hands `N + mg` down. The lower brick's LP: held on terrain. Both join, their
mutual contact recorded. Grip `min(0.624, 0.65·(N+mg)/N, 0.570·(N+2mg)/N)` = 0.573 (DERIVED). If
the top brick's load line falls outside the lower face, it yields, tips under the run's push and
holds once flat. **Seen:** a 140 mm curb that stays, or a top brick tipping off first. **Met.**

**H4, a heap of several layers under the front half, 5 m/s.** (1) The climbing face meets the
heap's near face: shoe normals point forward and down, the pieces' supports lean back and up, so
the angle is small and they hold: the face climbs, as a track climbs rubble. (2) Under the ground
run, pieces face on face hold down to terrain. Pieces on an edge or corner whose load line misses
their support tip; pieces on yielding pieces yield with them. The run pushes them at most at
`b·d`; pieces short of their own sink moved at 0.42 to 1.19 m/s under the law (MEASURED, block and
4× brick, REPORT §12 and §13). They fall flatter and then hold. (3) Held groups the walk overloads
crack and drop into the voids under them (H5). (4) The hull's own colliders shove the pieces under
no station, as today. Nothing rebounds: held pieces store nothing, yielding ones carry momentum.
**Seen:** the track climbs, front pieces shoved or tipped, slabs breaking, rubble left in place
behind. **Judged:** no bounce, it claws at about 0.57 (H2); it gives way only as far as tipping,
sliding, cracking and the hull reach, so the ride lies between the loose heap's 0.35 m rise and the
fixed heap's 0.94 m (MEASURED, REPORT §11). Where is not known. **At risk** (§9).

**H5, a long slab or felled trunk under several stations.** Flat: in its first step its run pair
gives at most four points, so at most four stations claim it (READ BUILD 3.3). It holds and joins,
and from then on every station over it reads it: the under-carry ends for a held slab. Bridging a
1 m gap under four stations, about 50 kN (DERIVED, 12.4 kN each), the LP holds on both ends and
its forces go to `crumble`. A one-brick wall section 1 m × 0.25 m (assumed) takes 12.4 kN·m,
1.19 MPa (DERIVED) against the seam's 0.69 MPa (READ): it cracks at the joints nearest mid-span
and the halves fall into the gap. A green spruce or pine trunk of 0.35 m (assumed) takes 2.9 MPa
(DERIVED) against 36 to 46 MPa (READ): it holds and joins as a bridge. **Seen:** the slab snaps
and the tank dips; the trunk carries it across. **Met.**

**H6, a wall chunk of hundreds of kg under one station.** At 300 kg (assumed) the load is 4.2 times
the weight (DERIVED). The walk is the same: flat, it holds and joins, and the belt climbs it as a
curb; on an edge, it yields and rocks over under the push. Its contacts carry momentum, at most
58 kN while it gains 1 m/s in a substep, a 4 mm sink at 48 Hz (DERIVED), then it holds. **Seen:**
the track climbs the chunk, or rocks it flat first. **Met.**

**H7, a tank at rest on a heap.** Every loaded station holds its pieces; yielding ones settle in a
few steps and hold or slide out. All supports are fixed, so the rest verdict can pass and the tank
sleeps. Held pieces are static and link no island, so the pile, unless the hull rests on it, leaves
the tank's island and sleeps and freezes. A sleeping holder's pieces stay held; a release wakes its
holders. **Seen:** a tank parked on rubble, nothing creeping. **Met.**

**H8, release as the track rolls off.** Read finds no station on the piece; Settle has no load for
it; the switch frees it at its join pose. The type change drops its pairs (READ
`collision/narrow_phase/mod.rs::remove_body_on` on `Insert<RigidBody>`), so they return cold, with
no warm start. Its overlap is weight-scale, `g/ω²` = 0.11 mm on terrain or 0.43 mm on a piece
(DERIVED, 48 and 24 Hz READ `dynamics/solver/plugin.rs::update_contact_softness`), pushed out at
1.5 to 3.1 mm/s (DERIVED, bias 14.0 and 7.3 /s). A piece held in a pose it cannot keep alone
topples under its weight. **Seen:** pieces left where the belt found them. **Met.**

**H9, a piece pinned between a station and a moving body.** A chunk falling onto a held brick
meets fixed matter; its landing load presses toward terrain, and the chunk crumbles as on any
ground. Another hull pushing a held brick sideways gets back at most the clamp's budget,
`0.624·12.4 + 0.570·12.44` = 14.8 kN, 0.46 kN·s a step (DERIVED): 8 mm/s on its 57 t (DERIVED,
weight 559 kN MEASURED REPORT §11). Past it, the brick is spent, released at rest with `Pushed`.
Next step the station's load still holds it, so the delivery stays Applied with no store. It is not
joined while the hull touches it: it slides with the hull and rejoins when the pair ends. **Seen:**
the second hull scrapes the brick out from under the first belt; nothing jumps. **Met**, less the
clamp's friction on the pusher (O4).

**H10, a piece between a station and standing construction that can break.** The walk's support
is a standing cell; its force is an ask to `FixedMatter::yield_to`; the cell returns what its
bonds can (`reaction_bound`), and the hull gets the kept share. In compression the stub carries
it. A pivot's grip pushes 7.1 kN sideways (DERIVED), between the top course's cohesion alone,
5.0 kN, and cohesion plus joint friction under the load, about 13 kN (DERIVED, brick row READ):
the bonds' law decides. A spent cell leaves at rest; `Change::Lost` frees the brick; both are
judged as pieces next step. **Seen:** the top course shears off under the turning track and drops
with the brick. **Met**, by the construction's own law.

## 5. The questions

- **Q1, the load path.** Held: the station's force on the hull, set at Settle; its reaction down
  the LP's support forces to terrain, which takes it, or to standing construction, which keeps
  what its bonds return. The solver carries only weights (I1). Yielding: the run's law in the
  solver, the piece's contacts carrying its momentum.
- **Q2, friction under load.** The cones are the substances' (pair rule, READ). A held piece's grip
  is the weakest interface on its path, each weighted by the normal it carries over the station's:
  `min μᵢ·Nᵢ/N`, `Nᵢ` growing down the chain by the weights above. The track's drag and the
  support's grip both scale with the load; the hull slips at the weaker one; the piece stays.
- **Q3, the heap gives way.** Tipping (load line outside the support polygon), sliding (wedges past
  61.7 to 65.0°, DERIVED), cracking, construction giving, pieces on yielding pieces, and the hull's
  shove. No bounce (I1). Not a lump only as far as these reach; single cells never crush (§9).
- **Q4, release velocity.** Held: cold, 3.1 mm/s at most (H8). Yielding: at most `b·d/sin α` =
  `10.2 × 0.19 / sin 61.7°` = 2.2 m/s at the deepest claims (DERIVED), 0.42 to 1.19 m/s in the
  measured analogue, plus the track's own motion.
- **Q5, breaking.** The kernel decides (`crumble`, `Assessment`, `Kernel`, READ) on the walk's
  forces, from the seam's facts: tensile 0.69 MPa, shear cohesion 0.165 MPa, fracture energies 10
  and 28.4 J/m² (brick, READ). Its energy, load × thickness, is at least 870 J for a brick against
  0.3 J to crack a brick-face joint (DERIVED): the cap never binds. A group becomes its seams'
  fragments, bodies at rest judged next step; construction gives cells; a cell holds (O2). Seen:
  a split along seams, then the belt settles.
- **Q6, rest; Q7, cost.** H7: the tank sleeps on fixed supports, the pile apart from it. Section 6.
- **Q8, Newton's third law.** The station's force: on the hull, its reaction through the LP to
  terrain (taken) or construction (kept share returned, the rest gives); the grip, the same path
  tangentially; weights, through the walk. A yielding piece: inside the solve. A pusher on a held
  piece gets back at most the budget, which the piece passes to fixed matter; the holder's shoe
  share of it, at most `μ_shoe·N` = 7.7 kN (DERIVED), goes to the ground, not the holder (O4).

## 6. Cost against the contact solve

Inputs. E3 (MEASURED, hosted, two working tanks): contact solve 17.0 to 19.3 ms a tick, the
narrow phase 6.5 to 7.7 ms over 7.6 to 8.9 k pairs, the solver 7.1 to 7.9 ms over 2.3 to 2.6 k
constraints, 408 to 480 pieces awake in tank islands, the belts' pass 0.49 to 0.51 ms. REPORT §3
(MEASURED, the probe heap): 24 to 53 run constraints a tank a step. REST (READ): an awake piece
under working tanks costs 44.6 µs (narrow 15.9, solver 14.0, rest test 14.7), a static one 0.39.

| Term | ms a tank a step | Derivation |
|---|---|---|
| Walk, new claims | 0.01 to 1.0 | 4 to 32 new pieces (below) × chain depth 1 to 3 (assumed) × 3 to 10 µs an LP (DERIVED: 6 rows, ≤ 100 columns, ≤ 12 pivots, about 15 k multiply-adds) |
| Walk, held pieces again | 0.02 to 0.16 | 24 to 160 held × about 1 µs, the last basis warm-starting an unchanged geometry (DERIVED) |
| Switches | not priced | 4 to 32 joins and as many releases at 5 m/s (DERIVED: 0.156 m of ground run a side a step; pieces 0.10 to 0.25 m, READ REPORT; 1 to 3 layers, assumed). Each drops pairs, wakes the islands it leaves (READ `dynamics/solver/plugin.rs`, the status-change handler), moves a proxy, and its pairs return cold |
| Read, held solids | not priced | From slice 3 the sampled support reads held pieces as solids |
| Saving: held pieces leave the solver | 0.5 to 3.5 | 24 to 160 × 22 µs (DERIVED: REST's rest share 14.7 plus half its solver share, the half assumed for pairs kept with dynamic neighbours) |
| Saving: islands split | not priced | A held piece links no island; the probe heap's tank island was its whole awake heap, 440 to 448 (MEASURED) |

While driving the sign is not known: −3.5 to +0.7 ms a tank before the unpriced terms (DERIVED);
the walk is 0.3 to 14 % of a tank's share of the contact solve (8.5 to 9.6 ms, DERIVED). Parked: a
sleeping pile's 336 µs of non-touching pairs (READ CD, local Mac) loses its 804 piece–piece of
1,443 (READ CD) once it freezes apart from the tank, about 190 µs a parked tank (DERIVED).

## 7. What it bends, and what the owner decides

- **ADR-0014, ADR-0037.** A join changes a spawned piece's body type and adds server-only state: the
  freeze's exception, under the 2026-11-10 ruling (settled rubble may rejoin the structure); here it
  is also truer (§1). Poses alone replicate, so the wire is unchanged (DERIVED: no replicated type).
- **ADR-0041.** The reaction line is amended. "Nothing asks what a body is or how heavy" holds for
  the verdict and the delivery. The join is scoped to construction matter (a `Piece`), the freeze's
  scope: a tank held up by its own law has no rigid equilibrium and comes out yielding unasked.
- **BUILD.** D4: a held claim is Applied on any body type, D4's fact one level down, as the AUDIT
  foresaw; unlike MEMO's option 4 (dominance), both friction faces stay and the reaction is named.
  D5 is replaced; D10 and the under-carry narrow.
- **AGENTS.** Base truths: statics with substance friction, no rule per object; the rigid limit is
  the step's `Resolution`, named. Parallel by ownership: per tank, with one serial pass for pieces
  two tanks load (both loads meet in one equilibrium). Failure outcomes: infeasible is a verdict;
  I2 panics. No threshold, decay or grace: `Pushed` ends on a contact fact.
- **Owner decisions.** O1: a held piece under a sliding shoe stays where data says it goes with the
  shoe (0.572 against 0.624). O2: single cells never break under a station; a brick bridging its own
  length takes 7.9 MPa against 0.69 (DERIVED, READ). Accept, or split cells at run time. O3: the
  hull's colliders' pinches away from any station stay with the solver. O4: a pusher loses the
  clamp's friction, up to 14.8 kN, and the holder's share goes to the ground. O5: the heap's ride is
  judged by eye after the probe. O6: merge `Frozen` into `Fixed` (recommended: one switch).

## 8. Refuting fixtures, and the cheapest probe that would end it

| Claim | Fixture | Refuted by |
|---|---|---|
| Held pieces store nothing (I1) | REPORT §10's throw probe, brick, small and block, three nudges | a release step's ground impulse at station scale (REPORT: 14.4 to 27.4 N·s, against the brick's weight·dt of 1.2 N·s, DERIVED), or a peak above 0.708 m/s |
| The verdict never calls yielding what the solver wedges | a sweep: a brick on supports tilted 0 to 80° under shoe faces tilted 0 to 60°, 5° steps, logging verdict and contact loads | a yielding piece whose supports carry station-scale load (300 to 575 weights, MEASURED REPORT) while it moves less than its overlap |
| Yielding pieces stay believable | a brick on end under an offset station; a 70° wedge | a peak past 2 m/s not from the track's own speed |
| Release is cold | a brick under a station, driven off at 1 and 5 m/s | a release above 0.01 m/s |
| The heap gives way | REPORT §11's 48-start ride over the 11.04 m heap | a median rise near the fixed heap's 0.94 m or a heave near its 40.6 m/s² (MEASURED) |
| A tank at rest sleeps and the pile freezes | `scripts/perf/pile_park.py` on the felled house's pile | a tank that never sleeps, or a tick not below 1,309 µs (READ CD) |
| Groups break where the seams cannot hold | a wall section and a trunk bridging 1 m under four stations | a wall that holds, or a trunk that cracks |
| Construction gives by its bonds | a brick on a wall stub under a pivot | a course that holds past its bonds, or gives within them |
| Pushers pay at most the budget | a hull dragging a held brick from under another belt | a hull stopped, or a brick thrown |
| Cost | E3, three trajectories, with brackets for the walk and the switches | a higher tick at equal awake counts |

**The cheapest probe that would end it: the held share, instrument only.** On the slice 2 lane
branch, run `judge` on each step's claims and contacts, acting on nothing, over the probe heap's
straight and pivot drives, three starts. If nearly every claimed piece is held through the crossing,
design C rides the heap as the fixed arm did (0.94 m, 40.6 m/s²) and fails Q3. The wedge sweep's
log is as cheap: one yielding verdict carrying station-scale load breaks I1, and the throw returns.

## 9. Where it is weakest

1. **The heap may ride as a lump.** It gives way only by tipping, sliding, cracking groups,
   construction giving and the hull's shove. Held pieces never sink, and single cells neither crush
   nor snap, so a heap of flat-lying cells is the fixed heap. The probe above decides.
2. **The hull's own colliders still pinch through the solver** away from any station: the store and
   the throw stay there (a stop was on 3 of the 19 fast pieces, MEASURED, AUDIT). Under a belt, a
   stop's pinch lasts a piece's first step, which is also read over its whole station (D10).
3. **Held under a sliding shoe, a piece stays** where the data drags it (O1); a pusher loses the
   clamp's friction (O4). **Unpriced:** the switches (4 to 32 a tank a step at 5 m/s), Read's added
   solids, the island split; the sign while driving is not known.
4. **At the margin the LP errs toward held** (8.2 %): stiffer, never a store. The split among
   redundant supports is the LP's choice, not a law, and decides what construction is asked.
5. **The yielding bound, 2.2 m/s at the deepest claims**, touches the AUDIT's absurd edge (2 m/s);
   the measured analogue is half of it. Pieces two tanks load are judged serially.
