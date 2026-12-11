# Attack on the pinning design (#354), 2026-12-11

Subject: the game's track physics on the loose pieces a building breaks into, game state only. Nothing was
built or run. MEASURED: a cited report's run. DERIVED: arithmetic here. READ: a cited file. DESIGN is
`pinning-design-2026-12-11.md`, EXP the experiments report, BUILD-B `pinned-piece-build-2026-12-07.md`, PLAN
`track-slice-2-landing-plan-2026-12-10.md`, LEDGER the fork's `OVERMATCH_PATCH.md`. `h` is 5.208 ms (READ).
**Checked.** DESIGN's READ lines hold, but for the bound's (section 4). Its arithmetic holds (the rafter's
17.5 MPa is for the flat lay, unsaid), but the release push is 1.25 m/s, not 1.26.

## 1. Throws
- **One face row throws nothing, at any mass.** It gives its overlap speed and no more: 1.25 m/s over the
  travel (DERIVED: 7.26/s × 0.1726 m). On a piece that yields, the force bound binds only above 52 kg
  (DERIVED: 12.4 kN × h = 64.6 N·s): "1.1 m/s" is the 58 kg chunk's own number. Kill line 3 is mass-free.
- **"Free" means "no balance found", not "can yield".** A free piece that cannot leave stays under the
  station's law, the compliant run's force. PLAN: every run with ρ over 1 released (MEASURED there), and
  on a 48 Hz rest, which a pinned piece is to a free one, ρ is 2.4 for the 3.9 kg chunk and 1.1 for
  fir_1's 9.4 kg (READ); timber cut again for #436 raises it. One free step is survivable: the lightest
  chunk's row is near 4.6 kN after six substeps (DERIVED, 24 Hz, the piece held). DESIGN bounds the
  force, never the time; in slice 1 every piece on a piece is this case.
- **BUILD-B's throw is not excluded.** Its reading, a hypothesis there: a piece between a stiffened rest
  and a contact with no law. The stop, side plates and belly stay rigid, and a free piece on a pinned
  one has a rest that no longer gives way: BUILD-B's P3, fastest piece 50.8 and 59.1 m/s against 8.9
  and 7.3 (MEASURED). So "can misjudge a lower piece, never throw one" is unsupported.

## 2. The stick law and the cold rows
- **The stick law is a rule on a state.** A clamp's friction stops what μ(L + mg)Δt reaches; the write
  stops any mass from any speed under any load above zero. The 827 kg chunk at 1 m/s holds 827 N·s
  where a full station and its weight return 365 (DERIVED: 0.57 × 20.5 kN × 31.25 ms). "A footprint
  bears on it" is a threshold at L > 0 with an unbounded effect, which the ban names.
- **The anvil is the same fault from outside.** Until slice 3 a pinned piece is bedrock to side plates
  and a second tank: a hull at 1 m/s can lose up to 57 kN·s (DERIVED: 57 t) to a 58 kg chunk whose clamp
  returns 231 N·s a step (DERIVED). Slice 3 reads the solver's reaction: at rank 1, the striker's momentum.
- **The rest holds.** ADR-0014: nothing rolls back (READ its status), and `Dominance`, unwritten in
  `src/` today (READ), is required at spawn. No number is authored. Cold rows break no rule if "its
  rows" are its rests only: its rows with free neighbours store those neighbours' weight.

## 3. The memoryless verdict
- **A pinned step moves nothing, so a flip needs the verdict's input to move. It does.** Noise: under
  load the manifolds change every tick, 29 to 35 % of points warm (MEASURED, EXP E2). Feedback: pinned,
  the load leaves the piece's rows and its sink relaxes from L/(mω²) to g/ω², 4.6 mm to 0.1 mm for the
  board (DERIVED: 48 Hz, 12.4 kN). A balance that turns on points touching only at depth cycles.
- **"Each free step moves it toward rest" is unargued.** The verdict judges station forces; the free
  step is driven by the face's manifold and the solver's sink, 71 to 74 mm in one step in EXP's phase 2
  (MEASURED). Each flip steps the hull's support (DESIGN's 27 kN, at up to 16 Hz) and the piece's pairs
  between 24 and 48 Hz (READ `contact/mod.rs:182`). "Slice 2 counts the flips" has no absurd end.

## 4. `NORMAL_LIMIT`
- **Kind (READ LEDGER, "Bounded contact").** A hook for a game divergence, 54 fork lines (MEASURED
  there), seam `avian_ext::reaction_bound`, one reliant: the building model. Its impulse clamp
  (`max_impulse`, written by `Bounds::group`) holds a group to a bound. `NORMAL_LIMIT` is its other
  half, the work budget's call, and a spent budget "returns nothing for the rest of the step" (READ).
- **DESIGN names the half the ban forbids.** A force bound is the clamp: a clamped row still answers,
  with the shoe's spring force at that overlap. It needs a group a station, no budget and no fork line.
  But section 5 deletes `run_laws` and `StationLaw` while the face needs a law for each station.

## 5. The verdict and its cost
- **Well posed for one piece; the text is not.** Whether compressive reactions inside their cones
  balance a load is a small cone program (up to 22 rest points, MEASURED BUILD-B). But "a balance
  exists" admits self-stress: two opposed rests balance any load on paper, so a piece in a notch always
  pins. The shear is "up to what the rests return", so it tests no cone: slice 1 is a support-polygon
  and slope test. In a chain the equal-springs pass is one candidate: where it fails, a trapped piece is free.
- **Cost is Unknown, not 1.4 to 2.0 ms.** 22 to 31 µs is BUILD-B's predictor on one piece; it did not
  record the heap, 1,320 to 2,860 points a step (MEASURED). Ownership holds as declared. One gap in
  order: the rank's second reader, `reduce_contacts` in `NarrowPhaseSystems::Last` (READ
  `contact_reduction.rs:985, 1037`), runs ahead of DESIGN's instant.

## 6. Slice 1
- **Not the cheapest.** A hull parked on a flat piece tests the pin, the flips and the lift in one static
  scene, and EXP's phase 1 and 1b probes exist. The chunk on end is second; 58 kg is its benign mass
  (ρ 0.04, READ PLAN). Kill line 1 reads what the pin wrote: a tautology after the write, Avian's
  writeback after the solve. Nothing in slice 1 shows section 1's wedge.

## Verdict: build slice 1, with these changes first
1. **Momentum is a load.** The balance takes m(v − v_s)/Δt beside the weight: the stick is the verdict's
   own cone in impulse form, and the write is its result. No rule on speed, no number.
2. **Name the bound:** `Bounds::group` for each station, no budget; say what computes a station's law.
3. **Order:** the verdict and the rank precede `reduce_contacts`, or say why last step's rank is sound.
4. **Kill lines.** A pinned piece's pose, read after the solve, moves only as its supports do. Kill
   line 3 holds at each material's lightest chunk of the fixture building, and "1.1 m/s" goes. A parked
   scene keeps one verdict, with no piece free under a footprint.
5. **Fixtures:** the parked piece, then the chunk on end, each from three nudged starts; then BUILD-B's
   P3 heap probe (READ: commit `1a072368d`), its absurd end stated before the run.
6. **Slices 1 and 2 land together:** the compliant law goes only when a piece on a piece pins.
7. **Text:** one test named, existence or the split, with self-stress answered; "never throw one" gone;
   the rigid stop, plates and belly, and the anvil, among the risks; the cost Unknown.
