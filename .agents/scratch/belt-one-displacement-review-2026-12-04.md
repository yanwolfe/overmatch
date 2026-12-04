# Belts on ground and on loose pieces: second mind's review of the one-displacement design (2026-12-04)

Subject: the game's track model, how a tank's belts bear on ground, standing construction and loose
building pieces. Game state only. This reviews
`.agents/scratch/belt-one-displacement-design-2026-12-03.md` ("the design") for issue #354. Nothing
was built or run. Every claim comes from reading the tree at `a14f1e134`, the instrument arm's
branch at `cbdb2b910`, the vendored engine, and arithmetic.

Short names are the design's: TC, ADR-0041, K0, DIAG, CAP3, SUB, TANK. Fixture numbers used
throughout, never the spec:
- free travel T = 0.1726 m (MEASURED, K0);
- one link's stiffness k'·l = 58.5 kN/m, its load at one free travel 10.1 kN, its length 0.130 m
  (DERIVED, the design's W5); one station 0.263 m (DERIVED, the design's W6);
- bump travel 0.200 m, engage depth 0.02 m, damping ratio 0.35 (MEASURED, TANK);
- weight 559.2 kN (MEASURED, K0);
- shoe width 0.726 m (MEASURED, `src/track/shadow_proxy.rs`, module doc);
- 32 Hz with six substeps (MEASURED, CAP3; commit `12a8ae99e`).

## Verdict

**Build changed.** The first two statements of the law are right and are #354's own root fix:
build them. Today a tank standing on pieces alone has 0.200 − 0.1726 = 0.027 m of travel left
before its stops bear (DERIVED), and that is the defect. Four changes to the plan:

1. **No count gates the law.** C0 decides nothing (both of its outcomes build slice 1) and its
   "not ready" line would fail a right build. The "unexplained rest" of the 2026-11-14 heave is an
   artefact of the design's W9. Port the probe once, on slice 1's own lane, as an observation.
2. **Slice 1 gains five things** it cannot ship without: the margin taken back off every point the
   hook keeps (or the cap law breaks, finding 1); the split named as a stand-in ordering, with no
   test on it; the admission and the reading through one function; the margin's effect on frozen
   piles and on resting tanks counted; its dependence on the sampled force staying frozen for the
   tick stated against SUB.
3. **Go lines are the law's class invariants only.** The junction drive and the probe are
   observations. Before law code, three drives on the arm's existing branch with its traces kept
   say whether the arm's result came from its errors.
4. **Slice 2 is not built as written.** Under slice 1's margin a rigid lateral contact stands the
   piece 0.17 m off the shoe. Even with that fixed it replaces a stand-in with a stand-in. The
   sides are decided from slice 1's count of lateral readings, and #354's second item stays open
   or moves to #378.

## Findings, in order of weight

### 1. The margin reaches every contact of a run, not only its links'

**The design says.** The run's collider carries `CollisionMargin` at the largest reach; "It is not
the law". In slice 1 "The cap law is untouched". In slice 2 "a run's contact on a lateral face
takes no law", so it is Avian's rigid contact.

**The code says.**
- The narrow phase adds the pair's margin sum to every point's penetration before the hook runs
  (`vendor/avian3d-0.8.0-overmatch/src/collision/narrow_phase/system_param.rs`), and a
  constraint's separation at the step's start is minus that penetration
  (`.../dynamics/solver/contact/mod.rs`). A compliant contact can take the margin back in its rest
  length (`avian_ext::compliance`). A rigid contact has no rest length.
- **Slice 2.** A rigid lateral contact admitted at any true overlap enters the solver as
  overlapping by that plus 0.1726 m. Its bias parts the bodies at up to the overlap solve speed,
  4.0 m/s (MEASURED, the fork's default in `.../dynamics/solver/plugin.rs`; I found no shipped
  override in `src/`), so up to 4.0 / 32 = 0.125 m in one tick (DERIVED). A loose piece is thrown
  sideways; one that cannot move shifts the hull.
- **Slice 1.** Today's cap arm hands `rest: 0.0` and counts bearing points on the raw penetration
  (`soft_run::RunContacts::solve`). Under the margin a cap contact at zero true overlap carries
  58.5 kN/m × 0.1726 m = 10.1 kN (DERIVED), as a step at first touch. The arm's builder met this
  and handed the cap `rest: -margin` (`src/track/soft_run.rs` at `cbdb2b910`). The design's five
  edits do not carry it. `a_cap_contact_carries_one_links_law_outside_the_links` is fed its laws
  directly, not through the narrow phase, so it stays green on the wrong build.
- A run manifold with no law is rigid (`RunContacts::solve`'s doc: "`None` would be a rigid
  contact"). Today a missed law is a rigid contact at the true surface. Under the margin it is the
  0.125 m shove.

**Consequence.**
- The hook already holds the pair mutably. Let it take the margin back off every point it keeps.
  The margin is then only what the design says it is, the look distance: the reach enters through
  the rest length alone, the cap law really is untouched, a missed law is as harmless as today,
  and a later rigid lateral contact stands at the shoe's side. I did not trace every later reader
  of a point's penetration; the builder does.
- Add a test through the shipped plugin: a piece touching a shoe's side at zero true overlap takes
  no force from the run.
- A run pair that reaches the solver with no law is a bug and panics, naming the pair (ADR-0011).

### 2. C0 gates on an earlier run of a different build, and its "not ready" line fails a right build

**The design says.** "The design is not ready to build past that first count." Ready if the creep
crossings' paired interval includes zero or favours the arm and the heave peaks lie on the curve
their rise predicts. The heave ratio is 1.40 derived against 1.62 measured, "the rest is not
explained". Crossings at 5 of 12 against 2 of 12 are chance, p = 0.37, and the gear law "alone
moved this count from 3 of 48 to 21 of 48".

**The arithmetic and the record say.**
- W8, W10 and W14 are correct as arithmetic (rechecked by hand).
- **W9 is not this suspension.** It lets the hull fall freely to ride height. A hull at a rise
  r ≤ T is still on its springs. Undamped, released at rise r: the peak is g·r/T for r ≤ T and
  g·√((2r − T)/T) for r > T (DERIVED: ω² = g/T; above T a free fall of r − T, then harmonic motion
  about ride height of amplitude √(T·(2r − T))). At the design's mid-range rises, 0.165 and
  0.325 m: 9.38 and 16.3 m/s², ratio 1.74. At the ends of the recorded ranges: 0.15 to 0.26 m
  gives 8.53 and 13.9, ratio 1.63; 0.18 to 0.39 m gives 10.2 and 18.4, ratio 1.80. The measured
  peaks are 14.9 and 24.1 m/s² (MEASURED 2026-11-14, TC), ratio 1.62. Nothing is left over. Both
  stand about one and a half times the model (14.9 / 9.38 = 1.59, 24.1 / 16.3 = 1.48; DERIVED),
  which is one curve.
- The same model says what the owner should look for: from rises of 0.26 to 0.39 m the undamped
  hull travels 0.24 to 0.32 m below ride height, past the 0.200 m bump travel; from 0.15 to 0.18 m
  it travels 0.15 to 0.18 m, inside it (DERIVED, the amplitude above). Damping lowers both. So
  off a heap the right datum can bring landings to the stops.
- **Cause H is misread.** TC's 3 of 48 is the belt-segment tree; `d622e205b` compares main against
  "the tree before the gear law and the soft run", and TC says "The two trees also differ by the
  gear law". Two things changed, not one. The soft run at the rest datum crossed 5 of 12 under
  the old gear law and 21 of 48 under the new: 42 % and 44 % (DERIVED). The record does not show
  the gear law moving the soft run's crossings.
- Against those two pooled, 26 of 60, the envelope build's 2 of 12 has a one-sided p of 0.076
  (DERIVED: 28 crossings in 72 starts, 12 drawn; P(0) 0.0014 + P(1) 0.0140 + P(2) 0.0611). The
  two builds differ, so it is a guide. Weak evidence of a fall, not none.
- **A fall is what a right datum predicts**, and no row of the candidate table says so. The hull
  now climbs the heap's height where it climbed about half (TC, "The datum"), and under a lifted
  link the grip moves from ground to loose pieces. The same heap as fixed ground would ask the
  same climb.
- C0 cannot separate the causes: by the design's own account the arm carries A, D and the ring
  and none of C, E, F, G, H, I. Both outcomes go on to slice 1.
- `AGENTS.md`: an earlier run is a reference to compare against, never a test. #354's body
  already names the judge: "the owner judges it by driving".

**Consequence.** Drop slice 0 as a gate and drop the port onto the arm's branch, which never
merges. Restore the probe as slice 1's first commit and run "before" there. Give it one reference
arm if it is cheap: the same settled heap as fixed matter, read by the sampled support. That is
#354's first item in motion and the believable reference for heave and crossings. Nothing is held
to 2026-11-14.

### 3. "Fixed supports draw first" is an ordering, and the code will hold one budget, not one displacement

**The design says.** Statements 1 and 2: a link has one displacement, that of the deepest thing
under it, and one budget. Statement 3: fixed supports draw first. Its reason: the sampled force
"cannot be taken back inside the solve". "The hull's total is right; the split ... is not."

**The arithmetic says.** Per link, damper left out (it follows the spring), `g = D / (k'·l)`:

| Case | Fixed draws D | Loose takes | Hull total | Against the truth |
|---|---|---|---|---|
| (a) bare ground at ride height | 10.1 kN | 0 | 10.1 kN | right, as today |
| (b) loose slab 0.10 m high on ground, shoe-wide, settled | 58.5 × 0.0726 = 4.25 kN | 58.5 × 0.10 = 5.85 kN | 10.1 kN; the hull rises 0.10 m | total right. The ground takes 42 % straight through the slab, and the belt's sampled grip stays on ground it does not touch |
| (c) the same slab fixed | 10.1 kN, on the slab | 0 | 10.1 kN | right; equal lift with (b) |
| (d) loose piece 0.10 m thick on a standing stub | 4.25 kN, to the stub | 5.85 kN, passed down to the stub | 10.1 kN | right for the hull and for the stub (it receives 10.1 kN in all); the piece is under-read by 42 %. The arm gives 10.1 + 4.25 = 14.35 kN here, 42 % over |
| (e) a piece on two pieces | 0 if nothing fixed is in the band | the link's law at the top piece; a lower piece that also reaches the link shares by depth past `g` | the link's law at the deepest | right; the shares sum to k'·l·(deepest − g) |
| (f) a loose piece under one shoe edge, in the band | as (a) or 0 | the whole link's remainder, though it covers a sliver | the link's law at the piece | the same piece fixed enters at its covered share of the shoe (`src/track/rubble.rs`, module doc); a terrain kerb there at the edge column's weight, 1/6 (MEASURED, the Simpson weights in `src/track/forces.rs`). Loose, the whole link: six times the terrain kerb, more against a narrow fixed solid |

The 0.10 m is an example, not a measurement. (b), (c), (d): DERIVED from k'·l and T.

- **Per link, the total never exceeds the spring's.** It is D + max(0, law − D) = max(D, law at
  the piece) (DERIVED). The damper appears once: D holds c'·l·v, the rest length removes D, the
  contact's own damper adds c'·l·v back. No piece is pushed radially by more than its link's law
  at its own depth. Three things fall outside that: the cap, a missed law (finding 1), and D read
  per station where the law is per link (finding 7: up to half a link's ground load, either way).
- **Statement 3 is a build order, not a truth**, as its own reason says. Among fixed surfaces the
  sampled support already lets the upper one own its region ("their visible upper envelope",
  `src/track/rubble.rs`, module doc). In (d) the ordering is right for the stub only because the
  stub is what lies underneath.
- **The code will not hold one displacement per link.** `g` is a load-equivalent depth: coverage
  shares, an engage ramp over 0.02 m and a damper (`forces::support_load`), read at 48 stations a
  side that move with the belt, each two links long, and interpolated onto links fixed in the hull
  frame. A fixed kerb under one edge draws only its share of the link's law, so `g` is a fraction
  of the kerb's depth and a loose piece lower than the kerb still bears beside it. The link stays
  two models, a rigid plate for loose matter and a coverage-weighted one for fixed, joined by a
  load subtraction.
- (f) is today's partial-coverage difference, extended over 0.17 m more of travel. In the hall it
  is the usual case: a 0.55 m piece (MEASURED, DIAG) that touches a footprint lies wholly inside
  it at (0.726 − 0.55) / (0.726 + 0.55) = 14 % of lateral positions, and straddles an edge at 86 %
  (DERIVED; axis-aligned, evenly placed).
- A merit the design does not claim: support stays continuous when standing matter under a belt
  becomes loose. Today it drops to the rest-face reading at that instant.
- **The reading depends on the sampled force staying frozen for the tick.** `apply_track_forces`
  applies one force per tick (`src/track/sim.rs`). SUB's decision is "evaluate the whole belt law
  once per solver substep". When that lands, D moves within the tick against a rest length fixed
  at its start: two springs within a tick on every link both bear on. The design cites SUB only
  as what would bring back the rejected form.

**Consequence.** Keep statement 3 for this build; the truer form needs SUB or a second geometric
reading. Name it in TC as a stand-in ordering with what removes it. No test asserts the split. The
equal-lift test is stated for a shoe-wide slab. Tell the owner "one budget", not "one
displacement". State which of this lane and SUB lands first, and that the second rewrites the
subtraction.

### 4. The junction go line can fail a right build; the arm's branch can already say where its result came from

**The design says.** One go line: on main's brick row the hall tank is not held to the horizon on
all three trajectories. Its most likely send-back: the arm's result came from its errors.

**The code and the record say.**
- That outcome belongs to several laws (the underside's friction, the pieces' strength, the
  belts' reach). The design says so itself: "This design removes one cause and does not promise
  never." A right datum law that leaves the tank held is still right.
- The arm's trace already records, per tick and per tank, the sampled support by side split into
  "terrain" and "standing", and every tank contact binned by part (left or right run, stop,
  plate, proxy), partner kind and the normal's dominant hull axis (`src/net/hold_trace.rs` at
  `cbdb2b910`). K0 did not keep its traces (K0, last section).
- One hold is on record. The arm on main's row, trajectory `pg`: belly 31.1 %, belts 55.9 %,
  stops 10.1 %, terrain 3.2 % (MEASURED, K0). They sum to 100.3 % (DERIVED), so the sampled
  support carried at most 3.2 % × 559.2 kN = 17.9 kN there, and the double count over standing
  stubs is bounded by that in that hold. It says nothing of the legs where the arm drove free.

**Consequence.** The junction line becomes an observation. First, on the arm's branch, re-run its
three main-row drives with the traces kept and read two shares of weight over the stretch where
main is held: the sampled "standing" load (an upper bound on the stub double count), and the runs'
load on pieces through lateral normals (the ring's side part; one added bin, the normal out of the
side plane, catches its diagonal part). No law code. If the two are a few percent of weight against
the tens the belts gained (main held with 86 % on its underside, #354's comment of 2026-12-03),
slice 1 should free the tank as the arm did. If they are a large part of it, tell the owner
before building: the hall tank is then mostly another law's problem. Either way #354 is built.

### 5. Slice 2 replaces a stand-in with a stand-in

**The design says.** Beside a shoe there is steel: a rigid contact "where the shoe's side stands".
It is possible now because a piece that carries a link at rest no longer stands inside the solid.

**The code says.**
- Under the margin it is wrong by 0.1726 m (finding 1).
- "Where the shoe's side stands" is where the rest belt's side stands. `BeltFace::stands_at` reads
  `LinkRise`, fixed matter's rise only. A link drooped below rest has no side below the rest face:
  a piece coming from the side meets nothing, then takes the link's remainder at once when it is
  under the footprint, up to 10.1 kN a link (DERIVED). A link a loose piece holds above rest still
  shows its rest-face side. #354's root fix asks for "the shoe's material and deflected boundary";
  this is the rest boundary.
- A piece under a shoe's edge whose least way out is sideways is under the shoe. The rigid face
  ejects it by its lateral overlap at up to 0.125 m a tick, where the cap spring pushed with
  58.5 kN/m of overlap. Slice 1 makes that reading rarer (true radial overlap is then only
  compression past rest) and does not change what happens when it occurs. TC rejected a rigid cap
  for this case.
- A piece between the belts is a piece beside a shoe; nothing new there.
- Slice 2 is not needed for the datum or for what the owner feels on heaps. It serves only #354's
  second item, the split-invariance of a cap contact.

**Consequence.** Hold it. Slice 1's report counts lateral readings on run contacts and how deep
those pieces stand. If they are rare, the cap stays the named stand-in and #354's second item
moves to #378. If they are common, the build is #378's radial contact source (the fork's
`ContactSource` seam is already in use, `src/avian_ext/solid_ground.rs`), which also replaces
slice 1's margin and admission.

### 6. The margin has two costs section 4 does not count

**The design says.** More candidate pairs, dropped by the hook; the awake count is not forecast.
It did not read `src/debris/freeze.rs` (its own Unknowns).

**The code says.**
- **Frozen piles.** A mover's reach against frozen piles is each collider's bounds grown by the
  step's travel and its `CollisionMargin` (`src/debris/freeze.rs`, module doc and `Reach`). Every
  awake tank's reach grows by 0.1726 m round each run, in every direction, also beside and above
  where the law has no reach. At an example 5 m/s the travel term is 5 / 32 = 0.156 m (DERIVED),
  so the margin about doubles the reach; for a held tank, hull under 0.02 m/s (MEASURED, K0), it
  creates one. Thawed pieces are the server's unit of cost, 38.2 µs each (MEASURED, CAP3).
- **Resting tanks.** The hook wakes a resting tank on any candidate whose other body moves,
  before any filtering (`stop_contacts::WorldContacts::modify_contacts`). Under the margin that
  is any moving piece within 0.1726 m of a run in any direction; the admission comes after the
  wake. The wake's reason is a stale band, and the admission reads spawn-built reach, so for a
  run the admission can come first.
- **Candidates.** Across the shoe a run's bounds go from 0.726 m to 0.726 + 2 × 0.1726 = 1.071 m,
  1.48 times, before the other two axes (DERIVED). The design's "50 more pairs" is an example,
  as it says.
- The design's claims on touching, the uncached miss and matching after the hook hold, by my
  reading of the vendored narrow phase. "No piece spawn gives a piece a margin" is stated in
  `src/debris/freeze.rs`'s assert, which settles one of the design's unknowns if it is true.
- The forecast of awake pieces is honest: no direction is claimed. Its settling report,
  `.agents/scratch/e3-held-or-working-2026-12-04.md`, is not in the tree.

**Consequence.** Slice 1's cost observations add thawed pieces per tank and wakes of resting
tanks, before and after. If the thaw is material, the freeze reach takes the run's admitted band,
not the sphere; that edits `src/debris/freeze.rs`, and backlog rows `destruction-36` and
`destruction-38` come due.

### 7. What today's code holds of what the law reads

- **Order within a tick: the design is right.** The driving chain (`sim::driving_systems`, ending
  in `apply_track_forces` and `commit_track_contacts`) runs in `FixedUpdate` and writes the force
  and `TrackRise`. Avian steps in `FixedPostUpdate`: the hook in the narrow phase, then
  `read_runs` and `write_runs` in `PhysicsStepSystems::Solver`, after `PrepareSolverBodies` and
  before `PrepareContactConstraints` (`src/track/soft_run.rs`). D and the piece's depth are read
  on the same pose, in the same tick, once per tick. Nothing lags but the wake step, which the
  design names.
- **Reach per link: not held.** `SoftRun` knows its links' count and length. The profile's owner
  is `envelope::wheel_travel_knots`; `TrackGear`'s copy is private. The design's plan, one
  function in `envelope.rs`, is right.
- **Admission: the hook lacks the data.** It holds the face and the owner's rise, not the run's
  links. The admission and `RunContacts::read` both answer "which link is this point under, and
  how deep from the envelope". One function, or a point is kept by one and zeroed by the other.
- **Drawn depth: `LinkRise` is per station, not per link.** Its entries are the sampled support's
  moving stations (`forces::collect_column_contacts`). Where ground lies under one of a station's
  two links, both read half its depth. A piece on the link without ground is credited with ground
  it does not have, and the total errs low; a piece on the link with ground is debited half of it,
  and the total errs high. Either way by up to half a link's ground load, 10.1 / 2 = 5.05 kN
  (DERIVED), moving as stations pass.
- **The dead band: held.** `ContactCompliance::rest` carries it, and a point in it stays, inert.

### 8. Tests and "What goes": what is missing or misplaced

- The cap under the margin has no test (finding 1). A run pair with no law has one witness for
  one path (`a_pair_woken_at_the_solvers_start_takes_its_law`).
- The equal-lift allowance (W14, about 6 mm) covers the taper only. It also has to cover the
  station phase (finding 7), which is zero on a broad slab and not at a slab's ends. The design
  lists this as a way slice 1 comes back; it belongs in the allowance's derivation.
- `stop_contacts::Bearing::Whole`'s doc ("Every contact: a stop or a run") turns false in slice
  1, when the admission arrives, not in slice 2 where the design lists it.
- `src/track/view.rs`, the doc on the drawn ground with pieces: "its overlap the run's spring
  travel" turns false in slice 1. Not listed.
- TC's channel paragraph repeats the cap sentence ("a contact on a lateral cap carries one link's
  law along its normal, outside the links' budget") outside the bullet the design names.
- The admission's "normal in the side plane" is not `LATERAL_NORMAL_MIN_X`. That constant is a
  lateral normal's least |x|, 1 − 1e-4 (MEASURED, `src/track/stop_contacts.rs`). The side-plane
  test needs a greatest |x|; the same angle gives √(2 × 1e-4) = 0.014 (DERIVED). It is a second
  `Resolution` number, or one derived from the first in one place. "No constant is added" is not
  quite so.
- The ratchet list omits the sandbox files the slice edits to show the law, and
  `.agents/lenses/backlog.md` row `dev-23`, which names `track_scorecard/rubble_climb.rs`; it
  comes due if the probe's port edits that file.
- The names the design says live only on the arm's branch (`ReachArm`, `HOLDARM`, `hold_trace`,
  `reach_margin`) are absent from main, by `git grep`. Correct.

### 9. One timeline and the wire: the design is right

`TrackRise` and `LinkRise` are server-local ("Never hashed, never rolled back",
`src/track/sim.rs`). A replica spawns stops and side plates and no run
(`bump_stop::spawn_replica_track_colliders`). `src/net/protocol.rs` registers none of the types
the slices edit. The client's drawn belt already fits the deeper of ground and drawn pieces
(`src/track/view.rs`). No replicated type moves and no client derivation changes, so nothing here
asks for a `PROTOCOL_REV` bump.

### 10. Smaller

- #354 now has two comments, both status notes of 2026-12-03. Neither is an owner's answer on
  ride height; the issue body already says the owner judges it by driving.
- What slice 1 builds that a later lane rewrites: the admission's lateral branch (whatever
  replaces slice 2); the margin, the admission and the side-plane test (#378); the drawn-depth
  subtraction (SUB). Keep each behind one function.

## Corrected build order, counts and go lines

**Step A, before law code (three drives, no new law).** On the arm's branch at `cbdb2b910`, arm
on, main's brick row, K0's three trajectories and horizon, traces kept. Report the two shares of
finding 4. The owner may also drive that build now for ride height and landings; it is not a gate.

**Step B, slice 1, on its lane.**
1. The ratchet rows of the files it edits, as the design lists, plus those of finding 8.
2. First commit: the probe restored onto main. Run "before", 48 starts a case, with the fixed-heap
   reference arm if it is cheap.
3. The law: reach per link from one function in `envelope.rs`; the margin; the hook admits and
   takes the margin back off what it keeps; the drawn depth in `LinkRise`; the reading. Admission
   and reading share one function. A run pair with no law panics. For a run, admit before the
   wake, or say why not.
4. Go lines, each a class invariant:
   - equal lift, three arms (slab lower than one free travel, higher, and on standing
     construction), shoe-wide slab, allowance re-derived from the rig;
   - one damper per link;
   - nothing outside the band touches a run;
   - a side touch at zero true overlap takes no force from the run (new);
   - the existing guards the design lists.
5. Observations, none held to an earlier run: the junction drive on both rows; the probe, before
   and after, with the reference arm; the scorecard; cost, with thawed pieces per tank and wakes
   of resting tanks added; lateral readings on run contacts and their depth.
6. What goes: the design's slice 1 list, plus `Bearing::Whole`'s doc and the `view.rs` sentence.
   TC names the split as a stand-in ordering.

**The owner drives it.** Look for landings that reach the stops (finding 2).

**Step C, the sides.** Decided from step B's lateral count (finding 5). Not slice 2 as written.

**Then** ADR-0041 is amended for the datum, the probe goes when its lane reports, and #354 closes
or hands its second item to #378.

What would send slice 1 back: an equal-lift arm that cannot be met within a derived allowance; a
rest test red for a reason in the law. Not the junction row, and not a fall in creep crossings
that the fixed-heap reference shares.

## What I could not check

- Anything by running it. No build, test or drive.
- ADR-0037's text. Finding 9 rests on what a replica spawns and what `protocol.rs` registers.
- Every reader of a point's penetration after the hook, if the hook edits it (finding 1).
- Whether the shipped server overrides the overlap solve speed. I found the fork's default and
  test-only overrides.
- `src/track/world_contact/`: how fixed convex solids are partitioned and clipped.
- How a frozen piece answers a contact. I read `src/debris/freeze.rs` for the reach only.
- The two piece-spawn functions behind the "no piece carries a margin" assert.
- Whether K0's "terrain" column folds in the sampled load on standing construction.
- The cost of the fixed-heap reference arm; I read the probe at `7c975fed0`, not at `f3f68b22f`.
- Which statistic the 2026-11-14 figures are. Not on record, as the design says.
- The narrow phase's normal for a separated piece under an end wheel's arc, and the island code
  to its end. Both are the design's own unknowns and stay open.
