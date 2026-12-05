# Slice 2 premise audit (2026-12-05)

Subject: the game's track model, how a tank's belts bear on loose building pieces; game state only.
A fresh check of slice 2's premise after its third round. Read only: nothing built or run. REPORT =
`git show <slice 2 lane branch>:.agents/scratch/track-contact-slice-2-2026-12-05.md`; MEMO =
`light-piece-support-options-2026-12-05.md`; DESIGN = `track-contact-build-design-2026-12-04.md`
(both in `.agents/scratch/`). Numbers are MEASURED (REPORT's unless named), DERIVED (inputs named)
or READ (source named).

## Verdict

- **The premise is unsound at any setting the solver offers at 32 Hz × 6.** DESIGN D5 rests on "the
  slab … passes its load down through its own contacts". For a light piece the solver gives those
  contacts a stiffness set by the piece's own mass. The gap is one to two orders of magnitude in
  contact frequency: a lever moves it but cannot close it.
- **The store predates slice 2.** Main's soft run has it (ADR-0041: "a piece takes its equal and
  opposite reaction through the solver"). Slice 2 raises each piece's load and hands a station's load
  over in one step. The 32 Hz move of `12a8ae99e` halved every contact's frequency, and so doubled
  the store's release bound.
- **Avian's step bound is a heuristic, but questioning it changes nothing here:** Box2D's current
  substep bound gives the same 24/48 Hz. **The guard's upper bound is fair; its lower clause is not.**

## 1. Can a light piece carry a station's law inside the solver?

No (DERIVED, inputs MEASURED or READ).
- **The solver's stiffness.** A soft contact holds a point at `m_eff·ω²` (READ,
  `softness_parameters/README.md`). The brick's two ground points give 110 to 152 kN/m at 48 Hz, and
  the station pushes 12.4 kN through the 3.87 kg brick, 327 times its weight (MEMO F3).
- **The release bound, `v ≤ F/√(k·m)`:** 16 to 19 m/s for the brick, and 27 to 34 m/s for the small
  piece (1.85 kg, 10.4 kN, 52 to 78 kN/m). MEASURED peaks are 3.42 and 5.35 m/s, a fifth to a sixth
  of the bound: the damping and the relax pass take the rest.
- **Two stores, each proportional to load over mass.** The first substep's warm start, `F·h/m`, is
  16.7 m/s on the brick before any solve (MEASURED 9.08 m/s from 35.7 N·s), and no frequency touches
  it. The overlap falls as `1/ω²`.
- **The frequency the guard needs (≤ 0.708 m/s).** At twice the ω, option 1 cut the brick 3.8 times
  (exponent 1.9) and the small piece 1.4 times (0.47). So the brick needs at least 110 Hz on fixed
  matter and the small piece about 3,400 Hz; at the bound's own `1/ω`, 230 and 360 Hz. The substep
  resolves at most `1/(2h)` = 96 Hz (h = 5.208 ms, READ). Piece on piece runs at half the frequency
  (24 Hz, READ), so the heap falls twice as far short.
- **Mass decides it at one station's load.** On flat ground: small 5.35, brick 3.42, block (11.1 kg)
  0.42 m/s (MEASURED). The heap's fastest pieces were 4 to 10 kg (MEASURED, counts run).
- **The engine lineage names this a limit.** Avian's author on mass ratios: "a known limitation … make
  the masses closer" (READ, avianphysics/avian#593). Box2D's 2025-09 experiment, off by default,
  *softens* contacts between bodies of unequal mass (READ, erincatto/box2d#972). MEMO option 3, its
  narrowing, and option 2 at real stiffness all stiffen loaded contacts, against that direction. By
  AGENTS' upstream rule that points at our direction, not at a missing seam.

**The store's history.** ADR-0041 was accepted 2026-11-08 at 64 Hz, when the piece's support ran at
96 Hz on fixed matter. `12a8ae99e` (2026-12-01) halved it to 48 Hz (READ, `contact_reduction.rs`:
0.11 mm at 64 Hz × 6, 0.43 mm at 32 Hz × 6). That move kept "upstream's way: no patch, no frequency
factor", because "contacts carrying a physical law … do not move" (READ, `hz32-move-design` 1.3). A
law's load ends in the unlawful contact under the piece, and that contact moved.

**What would make the goal reachable.** A light piece must pass 300 to 575 times its weight
(MEASURED), a truth the design never states (REPORT §10, "What would settle it"). Three homes:

| Home | What it states | Verdict |
|---|---|---|
| Solver | Loaded contacts stiffen with their load (MEMO 3; its narrowing to Settle's known law load; option 2 reduces to it) | Measured failures: cold points, a heap that never sleeps, two construction tests. The narrowing reaches the claimed piece's own contacts, not the piece-on-piece chain under it, where the heap throws (the run presses the fastest piece down in 60 of 96 starts, MEASURED §12 b). Against upstream's direction |
| Law | A piece pinned between a station and what holds it passes the load on; the solver holds only its weight. D4's own fact ("can the force change the body's motion?") one level down (MEMO 4) | The truthful home. Costs: a contact-graph walk to fixed matter, parallel by tank and serial along a chain (a named data dependency), and an exact sign test on normals. It reopens D4, and the tangential share of an oblique pinch is open. Risk: a heap pinned throughout stops yielding to belts and rides like §11's fixed arm (runs to 0.94 m, 40.6 m/s², MEASURED). It must be generic over what pins: a stop was on 3 of the 19 fast pieces (MEASURED). A per-step delivery, it touches neither ADR-0014 nor ADR-0037 |
| World | Pieces heavy enough | Partial (section 4) |

## 2. Avian's `1/(2·dt)` bound

- **The source (READ).** `update_contact_softness` computes `hz = factor · min(1/(2·dt), 0.25/h)`,
  "at most … half of the time step due to Nyquist's theorem". Upstream 0.8.0 is identical. It came
  with the TGS-soft solver, avianphysics/avian#385 (2024-07, "Box2D V3 … primary inspiration"); the
  PR gives no reason for the step term.
- **Box2D has no step term (READ, `physics_world.c`).** It caps at `min(30, 0.25·inv_h)` in v3.0 to
  v3.1 and `min(30, 0.125·inv_h)` from v3.2, statics at twice. At 32 × 6 that is 30/60 Hz in v3.1
  and 24/48 Hz in v3.2: today's Avian value (DERIVED).
- **A heuristic, not a bound.** At ζ 10 the contact is overdamped, with `2ζ/ω` of 66 ms on fixed
  matter and 133 ms between pieces, longer than a step. There is no oscillation to alias (DERIVED).
- **The question leaves today's value.** "The substep's own bound" reads three ways between dynamic
  bodies: 24 Hz (Box2D v3.2), 48 Hz (Box2D v3.0, i.e. factor 3), 72 Hz (Avian's substep term × 1.5)
  (DERIVED). Only the first has a current reference behind it.
  - Factor 3 puts fixed-matter contacts at `ωh = π` (DERIVED). Its only reason here is one
    behaviour, so it is a number aimed at an outcome, not a `Resolution`, and it reads 0.901 m/s
    against 0.708 (MEASURED).
- **What factor 3 would move.** Every contact four times stiffer, with no added pass:
  - pile sag `g/ω²` from 0.43 to 0.11 mm (DERIVED);
  - construction's push-out twice as fast (the 32 Hz switch measured 0.026 J of push-out work at
    32 × 6 and none at 64 × 6, READ `hz32-switch-report.md` §1);
  - `contact_reduction`'s gap tolerance, which reads the coefficients;
  - sleep at `ωh = π`, Unknown; and it reverses the 32 Hz move's decision.

## 3. The guard's bound

- **The shoe** moves over the ground at no more than the belt's 0.236 m/s plus the hull's 0.03 to
  0.08 m/s: 0.27 to 0.32 m/s (DERIVED from MEASURED). A dragged piece moves no faster.
- **A pinned piece with no wedge leaves faster only by an elastic release.** At 12.4 kN the brick
  reaches 0.708 m/s only from a support softer than 79 MN/m (DERIVED, `F²/(m·v²)`). Dense sand is
  9 MN/m under a brick, which gives up to 2.1 m/s, but it yields at 413 kPa rather than springing
  back (READ, MEMO). Masonry and rock are stiffer than 79 MN/m (DERIVED as an order: `2·E·a`, with E
  of at least 1 GPa and a 5 cm assumed). The game's terrain is rigid.
- **Believable range for a brick under a pivoting belt** (DERIVED): typically 0 to 0.32 m/s, rarely
  up to about 2 m/s, where a support springs back or a wedge squeezes the brick out.
  - Absurd: past 2 m/s, the brick dropped from 0.2 m (`v²/2g`).
  - The lane's 6.0 m/s median per-start peak is a drop from 1.8 m. Main's 1.5 m/s, a drop from
    0.11 m, sits in the tail. The figure is each start's fastest piece, so it belongs against the
    tail, not the typical piece.
- **The upper clause is fair.** 3 × belt = 0.708 m/s on a flat brick on flat ground is 2.2 to 2.6
  times the shoe's speed, and below any release from a rigid support.
- **The lower clause is not derived** ("no motion is absurd"). With equal friction above and below,
  the support's grip `μ(N + mg)` beats the shoe's `μN`, so a brick that stays put is believable
  (DERIVED). Read both coefficients from data, or drop the clause.

## 4. Bigger pieces, about twice the mass

- **A lone piece under a station.** The load stays and the load-to-weight ratio halves, so the sink,
  the warm-start kick and the release bound all halve (DERIVED). A 7.7 kg brick lands between 3.42
  and 0.42 m/s (MEASURED ends); where is unknown.
- **On a heap**, where a shoe's load is shared among pieces (D9). Twice the volume is 1.59 times the
  footprint, so a shoe covers 0.63 times as many pieces, each carrying 1.59 times the load. The
  load-to-weight ratio falls only to 0.79 (DERIVED, assuming pieces tile the shoe).
- **Overall.** The heap's fastest pieces go from 4–10 kg to 8–20 kg, still piece on piece at 24 Hz.
  It helps; section 1 stands. A size lever: choose it for cost and look, never as this fix.

## 5. The smallest path without debt

| Candidate | Holds | Why |
|---|---|---|
| Land slice 2 now | No | The guard is red. An `#[ignore]` would be a switch with no user |
| Land the law without the reach | No | A seen piece's depth is its penetration plus T with or without the margin, so the deep claims that throw stay. It loses the shallow claims (the ride), and it fails #354's done-when (a loose slab and the same slab fixed lift alike) for pieces thinner than T (DERIVED) |
| Factor 3 | No | Section 2 |
| Option 3, narrowed to Settle's load | Not as round four | Partial on heaps by construction, and against upstream's direction |
| Bigger pieces | Not as the fix | Section 4 |
| Hold slice 2; design the load path from the law's side | Yes | Lands nothing. Slice 3 waits on slice 2's datum (DESIGN 5) |
| Carry `60ddf1a5b` (a zero law starts cold) and `d46840269` (the tripwires see their mutants) to main alone | Yes, if they apply | Each fixes a defect in code main has. Not checked: `d46840269` also edits `fac6a2ca6`'s tripwire |

**A stale citation.** D10 and the MEMO cite #378 as the contact source that removes a whole-station
claim. #378 is closed and is the tank-launch issue (READ, gh). I found no open issue for that source.

## Recommendation

**Yes or no:** hold slice 2 off main, run no more solver levers on its lane, and send one question to
a design pass: "how does a station's load pass through a loose piece too light for the solver to
hold?" The pass starts from the law's side (a pinned piece passes the load on, generic over what
pins it), with section 1's envelope as its stated engine fact and section 3's range as the guard.

**The cheapest probe that would confirm it.** REPORT's throw probe (`throw/throw_probe.rs` in the
lane's report folder), on the lane tip, solver as shipped, with the brick's shape at 1, 2 and 4
times its density under the middle station: three 10 s fixture runs.
- **It confirms** if the peak falls with mass toward the block's 0.42 m/s. Then the throw is the
  piece's mass against the station's load, and no edit to the join reaches it.
- **It kills** if the peak does not fall with mass. Then the diagnosis is wrong, and slice 2's own
  terms are back in question.
- **The 2× run** also prices the bigger-pieces choice for a lone piece.
