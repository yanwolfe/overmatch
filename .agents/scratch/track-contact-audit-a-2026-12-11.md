# Track contact audit A: a clamped piece passes the load on (#354), 2026-12-11

Subject: the game's track physics on the loose pieces a building breaks into, game state only. Read
only: nothing was built or run. MEASURED: a cited report's run or a count taken here; DERIVED:
arithmetic here; READ: a cited file; ASSUMED: an input chosen here. TC is `track-contact.md`,
REPORT the slice 2 report, LAND the 2026-12-11 landing report, BUILD-B the 2026-12-07 build report.
The substep `h` is 5.208 ms (READ).

## 1. The formulation is wrong in kind

The run puts a station's whole force `F` on the piece, and the piece's own contacts must return it
within the substep. Its momentum holds two opposed impulses of `F·h`; its motion is their
difference. `F·h/m` is the speed one unmatched substep gives:

| Piece | `F` | Mass the load sees | `F·h/m` (DERIVED) | Match needed to stay under the belt's 0.236 m/s (DERIVED) |
|---|---|---|---|---|
| hall_1 chunk | 71 to 81 kN (MEASURED, LAND) | 57.7 kg | 6.4 to 7.3 m/s | 3.2 to 3.7 % |
| house_1 board by one end | 24 to 28 kN at rest (MEASURED, LAND) | 7.4 kg (a rod's end, m/4) | 16.9 to 19.7 m/s | 1.2 to 1.4 % |
| 800 kg chunk | 60 to 80 kN (ASSUMED) | 800 kg | 0.39 to 0.52 m/s | 45 to 60 % |

Nothing keeps the two matched to a few percent: points re-match by feature, a pair of over four
manifolds is not matched at all (READ `narrow_phase/system_param.rs`), a convex pair has one normal
(READ TC), a law is read once a step. Each seam leaks a share of `F·h/m`. And the piece's support
is as stiff as its own mass times ω² (READ `softness_parameters`), a `Resolution` number doing a
fact's job: 0.108 mm of sink under its own weight (READ REPORT §12), times load over weight here.

**The missing truth.** Matter clamped between the belt and what holds it passes the load on and
takes none of it into its own momentum: the inertia that answers the suspension is the hull's and
the ground's. A piece feels the tank only as far as it can move, through the shoe's motion, at its
own inertia. A player perceives whether a piece holds, slides with the belt, tips or is shoved; its
bounce between shoe and ground is above 1 kHz in fact (DERIVED: `E·A/t` 3.7 GN/m, READ attack A, on
58 kg), against 192 substeps a second. The compliant row made the spring implicit, not the path.

**It accounts for the traces.**
- *K1.* At tick 320 the law falls from 71.0 to 47.6 kN in one step and the normal then alternates
  by up to 13° (MEASURED). That third of 6.4 m/s is 2.1 m/s (DERIVED); 0.73 to 1.43 m/s appears,
  96 to 99 % vertical (MEASURED). Mid-run, where the contact set is steady, the chunk lies still.
- *K2.* The pressed end rests on one or two ground points of 0.67 MN/m each (DERIVED: 7.4 kg at
  48 Hz), so 28 kN sinks it 21 to 42 mm (DERIVED); 34 mm MEASURED. The rigid board then see-saws:
  its ground manifolds fall from 14 to 17 down to 2 or 3 (MEASURED), each re-made contact cold.
- *Earlier rounds.* The throw ends at 16 times the mass (MEASURED). BUILD-B wrote predicted `F·h`
  impulses onto pieces as light as 0.74 kg: one wrong one is 87 m/s (DERIVED, 12.4 kN).

## 2. The recommended formulation: transmission

This is design A's law (2026-12-06, not taken), changed where its attack struck: the run's row
never changes kind, and loads pass down as real loads. It reverses the 2026-12-04 rule that
anything movable reacts through the solver, and amends ADR-0041: the owner's call.

1. **One reader.** The sampled support reads every solid, loose pieces included. A station bears
   the support law once: each cell of its footprint belongs to its deepest surface (READ TC).
2. **Transmission.** A station's force on a piece (support along the surface normal, and the grip
   law's shear) is carried by rigid-body statics over the piece's contacts this step: unilateral,
   Coulomb at each pair's friction, top-down to a chain end: fixed matter, standing construction
   (`Ask`) or a body the support law itself carries (`Push`). The hull takes the station's force,
   the chain ends its opposite, the bodies between none; every build asserts the two sums cancel.
3. **Yield.** A piece whose rests cannot balance that force bears no station: the station reads the
   next surface down. Rests only stick, slip, then open, and pieces only yield, so the walk ends.
4. **The shoe is a face.** The run stays one collider per side, cut at the droop outline, with
   Avian's own contact and no spring. Each point's separation is moved by its station's deflection
   (game-side, as `apply_laws` moves it today): the face stands on what the station stands on and
   pushes what yields, at the pair's inertia.
5. **Friction.** Each face grips at its friction times the load through it. The shear the rests
   cannot return goes to the face's friction row as its budget, where it reads `friction × normal
   impulse` today (READ `surface_motion.rs:324`); that row seeks the belt's speed and no more.

**Data.** The tank's `k'`, `c'` and travel, and each pair's friction; no new authored number. Three
`StandIn`s: the equal rest spring that splits an indeterminate piece, its value cancelling (READ
BUILD-B; its 272-line `load_path/statics.rs` is the walk's kernel); a member carries any bending
moment until the snap law lands; Avian's overlap speed moves a yielding piece, 7.26/s × overlap,
1.26 m/s over the 0.173 m travel (DERIVED at 24 Hz), where the suspension extends at 10.7/s (TC).

**Deletes.** The fork's compliant contact (`ContactNormalPart::{compliant, spring}`), its patch
note and `upstream/` draft; `avian_ext/compliance.rs` (162 lines, MEASURED) but for the shift, and
its 286-line test file; `soft_run.rs`'s law (`RunContacts`, `shared`, `read_runs`, `write_runs`)
and the cap law (#434); `rubble.rs`'s clause hiding run-meeting colliders from `supports`, with
ADR-0041's layer boundary; the lane's `run_laws`, `SolvedClaim`, `StationLaw` and `CollisionMargin`;
TC's differences of datum, coverage, ramp, piece friction and secant; the carried range and ρ.

**Server cost** (2 cores, 32 Hz, 6 substeps). The reader and the walk run once a step, per tank in
parallel; tanks sharing a chain body form one group, a named data dependency. Off rubble: nothing.
BUILD-B's walk cost 22 to 31 µs a body on average in the edit profile, 246 at most (MEASURED); the
0.8 m heap holds 63 pieces (MEASURED, coarse look): 1.4 to 2.0 ms at that profile if all are walked
(DERIVED), the release cost Unknown. The reader adds N + L × P bounds checks and the clips they
pass (READ `rubble.rs`), Unknown until counted. The solver's rows are unchanged: no saving claimed.

**Risks.**
1. *The lump.* A heap of held chunks carries the hull like fixed rubble: 0.94 m and 40.6 m/s² on
   the old heap (MEASURED, REPORT §11). On 0.8 m chunks that may be believable; it is unmeasured.
2. *The split.* The `StandIn` spring decides which rests slip, so a wedge may hold that should go.
3. *Chatter.* A piece at a cone's edge may flip held and yielding by turns, stepping the hull.
4. *One step of squeeze.* A piece that yields, then jams, holds Avian's ordinary squeeze until the
   next Settle: 36 to 51 kN on 58 kg (DERIVED: m·ω² at 24 Hz over an ASSUMED 0.13 m, a fifth to a
   third reached in one step). If a side re-matches cold then, the piece leaves at 3.2 to 4.6 m/s.
5. *The stop* still presses a piece rigidly once a station runs out of travel. It needs the law's
   last slope, a bump-stop stiffness in tank data, before it bears on a held piece.

## 3. The cases, by hand

**A 30 kg, 6.6 m board held by one end.** The station reads the board's top, 0.05 m up (READ LAND).
The load line meets ground 0.18 m from the end (DERIVED: half the 0.36 m under the run), straight
below: held, no moment. The board takes its own 290 N and sinks 0.108 mm. In a pivot the belt slips
across it: on equal friction the ground's `μ·(F + weight)` wins and it stays; otherwise its end
follows the belt against 0.17 kN of its own friction (DERIVED at μ 0.57) and it slews.
*Believable:* still, up to its end at the belt's speed. *Absurd:* a bounce at rest, a 1 mm sink.

**A masonry chunk at the run's rear end.** As the chunk leaves a station's cells, that station
drops to the ground's depth: 9.3 kN at most (DERIVED: a station's 72 kN/m, READ LAND, × the chunk's
0.129 m), 0.16 m/s² on a 57 t hull. The wrap's stations read its top at their own lesser depths
until the belt lifts clear. The chunk takes none of this, and parry's alternating normal moves no
load. *Believable:* still, or creeping at the belt's speed. *Absurd:* over 0.1 m/s vertical there.

**A board on two loose bricks.** Station between the bricks, `a` and `b` from them over span `L`:
they take `F·b/L` and `F·a/L`, both positive, each inside its brick's base. All hold to terrain
and nothing moves. The board's moment over an ASSUMED 1 m span is 6 to 7 kN·m at 24 to 28 kN, 72 to
84 MPa on its section (DERIVED: W 8.3e-5 m³): it would likely snap, and here it holds. Station
outside the span: the far brick's share is negative, that rest opens, the board yields, and the
face presses its end down at the overlap speed while it see-saws. *Believable:* held; snapped, once
that law lands; a see-saw. *Absurd:* sunk into the bricks (2.5 to 4 thicknesses today, MEASURED).

**An 800 kg chunk under a pivoting run.** Held: the load falls inside its base. The ground wins
while the friction ratio, belt over ground, stays under `1 + weight/F`: 1.10 to 1.13 (DERIVED:
7.8 kN over 60 to 80 kN). BUILD-B's design pair is 0.624 over 0.570, 1.095 (READ): on the edge, so
it stays or is slewed slowly. *Believable:* still, up to the belt's speed. *Absurd:* any rattle.

**The tank climbing a heap.** The nose meets a piece on a surface whose normal leans α from
vertical, and the belt, sliding down that surface, adds its grip along it. The resultant leans
α − atan μ from vertical, and the ground holds the piece while that stays inside its own cone:
α ≤ atan 0.624 + atan 0.570 = 61.6° (DERIVED, weight ignored: a roll's nip angle). Below it the
nose climbs the piece; above it the piece yields and is shoved ahead at the hull's speed until it
jams or meets the belt lower. Inside the heap, loads walk chunk to chunk to terrain; a flank piece
whose rest slips yields, the face follows it down and the hull settles. *Believable:* a rise from
the loose heap's 0.35 m to the fixed heap's 0.94 m (old heap, MEASURED REPORT §11). *Absurd:* the
hull standing on a piece balanced on edge; a crest that never gives.

## 4. Claims and their refuting fixtures

The arm: on the lane's tip, `supports` admits loose pieces, they get no `Push`, and the hook refuses
the run pair (about 20 lines, my estimate): this formulation with every piece held, and no statics.

| Claim | Cheapest fixture | Refuted if |
|---|---|---|
| The rattle and the sink are the load passing through the piece | The arm under LAND's probe: 36 runs, 41 s (MEASURED) | A board or chunk still passes the belt's speed, or sinks over 1 mm |
| A loose slab and the same slab fixed lift the hull alike | The arm under the lane's slab test | The lifts differ by more than the slab's sink under its own weight |
| A heap of held 0.8 m chunks is not an absurd lump | The arm over the 48-start straight drive, beside the fixed heap with the hull's colliders off; then the owner's drive | The owner calls that ride absurd. Then the worth rests on law 3, and BUILD-B's unbuilt census comes before any build |
| The statics' verdict is the piece's real freedom | BUILD-B's tilt sweep, 442 points agreeing (MEASURED), re-read as held or yields; add a chunk on edge and a board stepped on outside its span | A held verdict on a piece the solver moves |
| No station-sized impulse survives a flip | A chunk stood on end under a creeping station, tipping and landing | It gains speed in the step it lands flat |
| Friction data decides stay or drag | The pivot over one chunk, its two friction values swapped (fixture data) | The outcome does not follow the ratio |

## 5. The step of about 17,000 broad-phase candidates

Run `bp_probe.rs` as it stands (compiled, never run; READ LAND) on the lane's tip and on main,
before any change to a reach. The count rises once per leaf a *moved* proxy's bounds meet, before
any layer filter (READ `bvh_broad_phase.rs:254`). Two drives at different speeds peaked within
0.3 % of each other, 17,052 and 17,100 (READ REPORT §3), so the step counts something of the scene,
not of the drive. The probe's columns tell three cases apart:
- *Hundreds of moved proxies, mostly pieces, thawed in that step:* the frozen heap turned dynamic
  whole (READ `debris/freeze.rs`). That is the freeze's cost, for the hosted tick to price; then
  read whether main's thaw falls outside the counted window.
- *About 131 moved proxies:* 131 × 130 is 17,030 (DERIVED), all pairs. Find what grew their bounds.
- *A few moved proxies, nothing thawed:* one large collider was re-inserted and met every leaf.

This formulation trades the run's margin for a shape cut at the same outline, so it does not remove
the plan's first suspect: the probe runs again on any build of it.

## Verdict

The formulation is wrong in kind: it routes a station's load through a light piece's momentum as
two opposed impulses the engine cannot keep matched, where a clamped piece in fact passes the load
on. Read loose pieces in the sampled support, deliver each station's reaction by statics to the
matter that holds the piece, keep the run only as a face that moves what yields, and run the
"every piece held" arm first, because it can refute this in an afternoon.

## Attack on audit B and verdict after it

**B's formulation** (trace figures MEASURED, from LAND's two trace files; shares DERIVED here).
- *M2 is true in the source and unsupported by the traces.* The gate is at `system_param.rs:976`
  (READ; `solid_ground.rs:34` states its effect). But the K1 chunk touches 6 ground manifolds on all
  50 ticks, so its ground starts cold on each, and through the 21 calm ticks 296 to 316 it stays
  under 0.10 m/s at 75 to 81 kN: 1.5 % of `L·h/m`. The board's hardest falls at rest (1.25, 0.88,
  0.91 m/s, ticks 2, 5, 14) come on ticks of exactly 4 manifolds, the matched ones. (b) mends a
  real defect; nothing shows it moves a kill line. B's F2 settles that for one condition.
- *M3 is not K1's trigger.* The peak that fired K1, 0.728 m/s, is at tick 319. The speed doubles
  over ticks 317 to 319 (0.19, 0.39, 0.71 m/s) at k 216, a level normal and four points; k halves
  at tick 320. The step follows the rock, so (c) cannot stop that peak.
- *So B rests on (a)*: design B's stiffened rest with its load read from the law, the clause B's
  risk 1 calls unproven. BUILD-B's lone brick on such rests still sank up to 35 mm in single steps
  at the belts' rear (MEASURED; its predictor is a confound). (a) is keyed to a run's law, so the
  stop, the belly and a chunk lying on a board keep stock rows. And K2 at rest is left without a
  mechanism unless F2 delivers: 0.8 mm of penetration (not M1), k constant at 108 (not M3).
- The mass scaling and design B's throws: both audits account for them alike, by load over weight.

**Mine, where B's evidence bears.**
- Those calm ticks refute my section 1 as written. The solver rebuilt 75 to 81 kN from a cold
  ground set to 1.5 % on every tick: a mismatch heals within the substep on a steady footing. The
  traces show "ill-conditioned when a piece rocks", not "wrong in kind".
- My K1 bullet names the wrong tick, as B's does. My K2 bullet's 21 to 42 mm sink is not in the
  rest window (0.8 mm at most); the 34 mm is the run's deepest, elsewhere.
- The 16 times heap rode 0.339 m against 0.133 m, its fastest piece 1.05 m/s (MEASURED, mass
  scaling): where load over weight is small, the solver's own heap is the believable one, its
  pieces sliding under their true loads. Transmission imitates that with a statics verdict and
  leaves a held piece's solver friction at its own weight. If (a) holds, B gets it for nothing.
- B's is three small changes, each with a fixture, inside the 2026-12-04 direction. Mine reverses
  it and adds a second load path. My 20-line arm cannot decide between the two: its pieces carry
  nothing, so they lie still under either diagnosis.

**Verdict: changed.** I withdraw "wrong in kind" as shown, and "the engine cannot keep the two
matched". B's formulation goes first and transmission becomes the fallback. **The deciding
experiment:** build (a) and (b) only, and park the run across the house_1 board, then over the
board on two bricks: no hand-off, k constant, so M3 is silent. B predicts both lie still under the
belt's speed. I predict the board still bounces, its end taking 28 kN on 7.4 kg. Still: B lands
clause by clause, its heap drive (F4) the next gate. Bouncing on warm, load-referenced rows: M1 to
M3 are spent, the load through the piece is the fault, and transmission follows.
