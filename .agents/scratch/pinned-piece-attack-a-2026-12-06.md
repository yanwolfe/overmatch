# Pinned piece, attack A on designs B and C (2026-12-06)

Subject: the game's track and rubble physics, how a tank's belts bear on loose building pieces; game
state only. Paper only: nothing built or run. B and C are `pinned-piece-design-{b,c}-2026-12-06.md`,
A is mine; REPORT and AUDIT as they name them; vendor paths in `vendor/avian3d-0.8.0-overmatch/src/`.
Numbers are MEASURED, DERIVED (an ASSUMED input says so) or READ. Fixture brick 0.25 × 0.12 × 0.07 m,
3.87 kg; station 12.4 kN (MEASURED); substep h = 5.208 ms (READ: 31.25 ms over 6).
**Decision: I no longer pick A. I pick B's single path with A's statics as its predictor (§4).**

## 1. Design B: the solver carries it

**The case most likely to break it: a pivot release (H2 into H8), by hand.**
1. In the pivot the brick slides on the terrain with the belt (B's H2). The terrain's grip is kinetic
   at its cap, 0.57 × 12.44 kN = 7.09 kN, and Avian stores it as the points' tangent warm start:
   36.9 N·s a substep (DERIVED).
2. The claim's last step drops the station's load at once (D10, kept, B §9.8). (b) takes the
   terrain's normal totals down to the weight's 0.20 N·s (DERIVED); the run's zero law starts cold,
   tangent included (READ `src/avian_ext/compliance.rs`: a cold point zeroes both impulses). B
   rewrites no tangent impulse (§2 and Q1: "normal impulses only").
3. First substep: the warm start applies the stale 36.9 N·s against the drag, unopposed: 9.5 m/s on
   the brick (DERIVED). Avian solves ordinary friction only in relaxation (READ
   `dynamics/solver/contact/mod.rs::solve`, and the pristine 0.8.0 crate: "Friction impulses, only
   during the relaxation stage"), which runs after positions integrate (READ
   `dynamics/solver/schedule.rs`). The brick travels up to 50 mm in 5.2 ms (DERIVED) before
   relaxation clamps it to μ times its new normal and takes the speed back.
4. Seen: a backward twitch of up to 5 cm at each pivot release, where H8 promises "slides to rest
   within millimetres"; the step ends slow, so the guard stays green. Fixture: the throw probe
   in a pivot with (a) and (b): the brick's travel over its release step above 5 mm. Remedy inside B:
   (b) scales each point's tangent with its normal.

**Engine facts.** Right: 24 and 48 Hz (`dynamics/solver/plugin.rs::update_contact_softness`);
`softness` is a public per-point field of `ContactNormalPart`, so (a) needs no fork line; dominance
gives a side `SolverBodyInertia::DUMMY` (`plugin.rs`); a substep resolves 96 Hz. Wrong: Q2's friction
"holds the load from the first substep" only in relaxation; in the biased pass, where positions
integrate, a support grips with its warm start alone.

| Defect (DERIVED) | Fixture that shows it |
|---|---|
| "No coefficient reads the solver" is false below the source: a lower body's load is Σ s_j·L with s_j = C_j w_j / S, the solver's last split, and (a) stiffens that body's supports by it. A piece on three supports, each on a chain n deep: a split's error returns with gain 3n/(3n+1) a step (0.75 at n = 1, 0.94 at n = 5; each step converged, contacts in series stiffened by their load). The split becomes history and sweep order: the loop B blames for option 3 | B's sleep fixture plus each pair's carried total under a tank parked on a five-deep pile, 10 s: totals still drifting, or the pile awake past main's 13.1 s (MEASURED) |
| (b) predicts totals from history (B's points 3 and 4): at first touch on a brick's end its weight-centred split is up to 12.4 kN × 0.125 m = 1.55 kN·m off, and one sweep leaves 0.22 to 0.47 of the brick's end-to-end error (1/m − a²/I over 1/m + a²/I). H4's "no path contact holds more than g/ω²" fails in that substep | H1 at 5 m/s: a brick edge overlapping its support by more than 1 mm (ten times g/ω²) in any substep |

**Cost and rules.** Under 0.1 ms a tank is plausible (linear scans, B §6), its two Unknowns named.
ADR-0041 holds in fact; "nothing outside the solver computes a reaction" is generous, since (b)
predicts each support's reaction and one biased sweep a substep leaves much of it as predicted. The
stiffening diverges from upstream's direction at one named seam, as the fork rule asks.

## 2. Design C: statics turns a pinned piece static

**The case most likely to break it: a piece that yields, then jams (C's H4: "fall flatter and then
hold").**
1. Step k: a brick on its edge under the middle station, its load line outside its base: the LP is
   infeasible, so it yields. The run's law presses it in the solver, as on the slice 2 lane branch.
2. Step k+1: it lands flat on the terrain under the run. Moving, it took little of the run's force;
   stopped, it passes 12.4 kN through Avian's 48 Hz contacts at its own mass, the lane's store: its
   terrain points' warm starts reach 64.6 N·s a substep (DERIVED, F·h), and it sinks toward 57.9 mm
   (MEASURED), about a third of the way within the step (DERIVED: the slow pole ω/2ζ = 15.1/s).
3. Step k+2: flat on flat, the LP is feasible: held. The station acts on the hull (Applied); the run
   takes the zero law, cold. C rewrites none of the brick's support pairs (§2; I1 names only the
   run), so the first substep's warm start lifts the brick at 16.7 m/s (DERIVED, F·h/m) with nothing
   above it: the lane's mechanism, 35.7 N·s unopposed leaving the brick at 9.08 m/s (MEASURED).
4. Step k+2's end: `fixed::apply` joins it static at zero speed wherever the step left it (at 9 m/s,
   up to 0.28 m higher, DERIVED, unless the hull's stop catches it). Its recorded supports no longer
   touch it and I2 checks only that they exist, so it stays held in the air; the station then reads a
   solid inside its run and kicks the hull.
Seen: the throw C set out to end, inside its held path, then a brick hanging under the belt. C's tilt
sweep would catch step k+1, but C has no remedy. Fixture: C's 70° wedge at 1 m/s through the flip, a
first held step whose support warm start passes the weight's 0.2 N·s (DERIVED), or a joined piece out
of contact with its recorded supports. Remedy: B's (b) on the flip, normal and tangent.

**Engine facts.** All right: static-static pairs skipped (`collision/broad_phase/bvh_broad_phase.rs`);
inserting `RigidBody` drops every pair of the body (`collision/narrow_phase/mod.rs::remove_body_on`,
under upstream's own TODO "Only remove static-static contacts"), moves its proxy between trees
(`collider_tree/update.rs`) and, for static, drops its island node (`dynamics/solver/islands/mod.rs`).

| Defect | Fixture that shows it |
|---|---|
| The LP returns a vertex, six basic columns at most, so the split it hands down is an extreme one chosen by column order; the lower pieces' verdicts follow it, not only construction's asks (C §9.4 names the asks) | A brick on three bricks under a station, its contacts permuted: a verdict or an ask that changes |
| Held means static, so a held piece cannot slide: in a pivot C's own numbers send the brick with the shoe (0.624 against 0.570), yet it stays and the hull grinds over it (O1); a slab under several stations likewise. The state switch decides what the data should | H2: the brick's travel, zero where the data says about the shoe's 0.3 m/s (DERIVED in AUDIT) |
| Per-piece statics cannot see many pieces sliding together (§3), so a crest holds piece by piece | C's held-share probe on REPORT's heap |

**Cost and rules.** C's sign while driving is unknown by its own account (−3.5 to +0.7 ms a tank
before unpriced terms, DERIVED by C), and the largest unpriced term is switching: 8 to 64 switches a
tank a step at 5 m/s (C's DERIVED), each re-pairing every neighbour cold. The 2026-11-10 ruling lets
*settled* rubble rejoin the structure; C joins rubble under load, mid-crossing, every step: an
extension only the owner can grant, which widens ADR-0014's freeze exception with it. Scoping the join
to a `Piece` asks what a body is, which the brief forbids, and C's own argument (a tank under its own
law comes out yielding) makes the scope unneeded.

## 3. What makes a heap of bricks give way under 57 t

Inputs: station 12.4 kN, tank 559 kN (MEASURED); brick μ 0.65 (φ 33.0°, DERIVED); bulk tensile
0.69 MPa, which `materials.ron` sources as the bed joint's modulus of rupture, not the unit's; unit
compressive strength 36.5 MPa; joint mode-I energy 10 J/m²; density 1845 kg/m³ (all READ). ASSUMED:
porosity 0.4 loose, 0.3 packed; B's 0.725 × 3.6 m track; 3 to 6 pieces under a station, three
contacts each.

| Mechanism | Rough magnitude (DERIVED) | Its share of the give (DERIVED) |
|---|---|---|
| Crushing at point contacts | A corner on a face crushes until its patch (2.6 d² at cut depth d) carries the load at 36.5 MPa: 3 mm at 1 kN, 7 mm at 4 kN, 11 mm under a whole station; an edge, under 1 mm | Seats pieces: 1 to 3 cm over a heap, below what a ride shows |
| Snapping across a gap | P = 2bt²f/(3s): flat, at the joint's 0.69 MPa, 1.35 kN over 0.2 m, 2.7 kN over 0.1 m, 12.4 kN over 22 mm; on edge, 1.7 times more. Top pieces carry 2 to 4 kN, so flat ones bridging over 0.1 m snap. A snap costs 0.084 J against a station's 12.4 J a millimetre: strength decides, never energy | With packing, a few cm a pass |
| Packing into voids | Fragments fill the voids of the top 0.25 m: 0.25 × 0.1 / 0.7 = 3.6 cm a pass | (with snapping) |
| Many pieces sliding together | A broad flat top bears ½γBN_γ, about 140 kPa (B's), against the track's 107 kPa: it holds. A crest or flank at the repose angle is at its limit under its own weight, so a track load at its edge slides a wedge out until the top is about two track widths wide (ASSUMED): a sharp 1 m crest drops 0.725 × tan 33° = 0.47 m | Most of it: tens of cm |
| Rolling | Blocky pieces tip once and lie flat; their turning is part of the slide | None of its own |

So a tank meeting a sharp crest settles to about half a 1 m heap's height; on a broad top it rides the
full height less a few cm. REPORT's rises (MEASURED: 0.35 m on main, with its store; 0.94 m fixed)
bracket that; riding a crest as a lump and sinking to the ground in one pass are both absurd.

**Who can host it.** The main give is many pieces sliding at once. It needs every loaded piece in one
simultaneous solve, with friction at μ times the true normal and nothing stored. Only B has that: the
solver already solves the pile at once, and (a) and (b) make its normals true. A and C judge each
piece against its own supports, top-down; a wedge whose pieces each sit near their cones holds piece
by piece and slides as a whole. To see it they would need a limit analysis over the whole loaded pile
every step (an LP over hundreds of pieces and thousands of points: cost Unknown, likely past the
walk's budget). Snapping needs a cell that can break, which none has: a second bake level of
sub-cells (baked offline as the first) or a run-time split on a plane through the cell's supports; a
press load case in crumble with no energy cap (B's `Origin::Press`); and a unit modulus of rupture for
a cell with no joint, missing from the data (Unknown). Dust is not that truth: it deletes the solid
with the void and over-gives by the solid fraction. Crushing needs nothing: it is below the model's
resolution, and the module doc says so.

## 4. What I take, and what I pick

I no longer pick A. Its held path has C's flaw at the free-to-held flip (the supports keep the jam's
warm starts when the run row turns `Inert`), its per-body statics cannot see the heap's main give, and
once it borrows B's (a) and (b) for free pieces its held path is a second path for a load the solver
can carry.

I pick **B, amended**:
- **From B:** the seam (`avian_ext::load_path`), (a), (b), `Origin::Press`, and Avian's own contacts
  bit for bit off every path.
- **From A:** its statics (rests, Coulomb per face under the parts law's active set) become B's
  predictor: (b)'s first impulses per point, normal and tangent, and (a)'s per-body loads, from
  geometry, friction and loads, never the solver's last split. That removes B's loop, its moment lag,
  its low wedge start and §1's stale tangent. Dropped: verdicts, `Inert` and `Shift` rows, the spacer,
  the dust StandIn.
- **From C:** the material ceiling (E·A/t = 3.7 GN/m: a brick under a station stores 0.021 J and could
  leave at 0.10 m/s, DERIVED by C), the bound any release must meet; and its tilt sweep, rerun as the
  predictor's fixture against the solver's converged impulses.
- **Owner decisions:** a second bake level or a run-time split; a unit modulus of rupture to source;
  the guard's lower clause dropped (all three agree); B's stiffening named as a divergence from
  upstream's direction.

Cost: A's walk, 0.03 to 0.5 ms a tick (DERIVED in A), plus B's writes, under 0.1 ms a tank (DERIVED
in B). **The cheapest probe that would end it:** the throw probe on the slice 2 lane branch with the
amended (a) and (b), small piece, brick and block under the middle station, straight and pivot, three
10 s runs: a loaded support sinking over 1 mm past its first loaded step, a red guard, or a pivot
release moving the brick over 5 mm ends the pick. Then the heap: REPORT's 48-start drive against §3.
