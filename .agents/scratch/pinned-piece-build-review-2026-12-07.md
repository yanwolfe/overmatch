# Pinned piece build design, the review: blocked on five one-line amendments (2026-12-07)

Subject: the game's track and rubble physics, how a tank's belts bear on loose building pieces; game
state only. Paper only. Reviews `pinned-piece-build-design-2026-12-06.md` (BUILD) as its second
mind, from design C's side; B and the `OVERMATCH_PATCH.md` entry are taken and not reopened. Every
number is MEASURED (the run named), DERIVED (inputs named) or READ (the file named); vendor paths
are under `vendor/avian3d-0.8.0-overmatch/src/`; "the lane" is the slice 2 lane branch.

## 1. Verdict: blocked, on five defects, each one line in BUILD

The law, the instants and the writes hold against the vendored solver (section 4 below), and BUILD
fixes three of the four defects my attack found in B (section 3 below). Five defects would make the
builder fail or land debt; with the five lines below, BUILD is ready for the builder.

1. **A source whose law carries no force has no direction.** Settle hands every touching run
   manifold its law every step, the join's zero law included (READ: the lane's `track/contact.rs`,
   `commit`; `60ddf1a5b`'s message: the join hands it to a station's claims the step their tops
   pass its ground reading), and BUILD presses a source beside each. The walk's step 2 makes the
   piece a source root, so step 3's `d` is the direction of a zero force, at every handover in play.
   Normalised, a NaN reaches the non-finite panic; skipped along with its `Walked` entry, the
   ground's loaded prepared impulse warm-starts a step with nothing above it, the release B exists
   to remove. BUILD §1's release (the ground's 9.5 N a corner, DERIVED there) assumes a rule step 2
   lacks. *Fixture:* T4(ii)'s handover step. *Fix:* "A source whose run points carry no force at the
   step's start is no root; its pressed body, if walked, is released through `Walked`."
2. **The law's force goes below zero.** `ContactCompliance::force` is specified as
   `k·(overlap + rest) + c·closing` where the law bears (BUILD §4, commit 1): negative at a point
   separating faster than `(overlap + rest)·k/c` (DERIVED from the law's form), where the solver
   holds the accumulated impulse at zero (READ `normal_part.rs`, `solve_impulse`'s clamp). Written
   as `h·F`, it pulls at the warm start until that point's first solve, and it turns `d` upward, so
   step 4 takes the pieces lying on the root as its rests. No test meets it: T4's bar and face keep
   their height. *Fixture:* T4(i)'s bar lifting off the box faster than that. *Fix:* "`force` is
   `max(0, k·(overlap + rest) + c·closing)`, the solver's clamp; T4 gains the lift-off."
3. **`Walked`, read literally, never lets go.** Step 7 sets it to "this walk's bodies"; a release
   root is walked this step (step 2), so it is a release root again the next, and step 7 keeps it
   while asleep. Its own doc says "walked once more". The literal build rewrites the ground rests
   of every piece a belt ever pressed, every awake step of the match: a behaviour change off every
   live path and a cost that grows with play, which T2 (its stack never pressed) and every other
   test miss. *Fixture:* a box pressed for one step, then left lying. *Fix:* "`Walked` becomes the
   bodies this step's sources reached, plus those of them asleep; a release root leaves it; T6
   asserts a released body is walked once."
4. **The isotropic spring is a stand-in, labelled `Resolution` on a false reason (BUILD §3).** (a)
   sets a loaded rest's stiffness to `(m_eff + N_L/|g|)·ω²`, near proportional to its predicted
   normal, so any balanced split sinks every loaded point the same `g/ω²` (DERIVED from BUILD §1's
   law): a fixed point of the solver's springs, which it keeps. Ordinary friction runs only in
   relaxation, with no position term (READ `contact/mod.rs`, `solve`), so the tangential split
   stays too. "The solver re-splits it inside the step" is false: the split decides which rest
   points reach `μN` and what each lower body is handed, the series compliance BUILD says the walk
   does not assemble. A false reason in code is debt the lenses return. *Fixture:* a box on four
   corners under an off-centre law: the solver ends the step at the predictor's split. *Fix:*
   "`StandIn` for the series compliance down to held matter, its effect the split and the slip
   verdicts; strike 're-splits it'; §3 admits one `StandIn`."
5. **The decided entry has no place in BUILD.** BUILD §2 says no file under `vendor/` changes and
   calls the entry the owner's call; §9 wants it answered before the merge and lists it among the
   open decisions. `src/avian_ext/mod.rs:3-4` says the fork's `OVERMATCH_PATCH.md` names each
   seam's form and guard (READ on the lane), so commit 1 without it lands a false module doc.
   *Fixture:* commit 1's tree. *Fix:* "Commit 1 adds a game-side entry to
   `vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md` (zero fork lines, §2's divergence, guards
   T2 and T3), BUILD's one `vendor/` change; §9's backlog check adds that file (no row names it,
   READ) and its open decisions drop it."

## 2. Non-blocking findings

- **N1, a bound rest's friction.** `deal` clamps the normal impulse and its maximum alone (READ, the
  lane's `reaction_bound.rs`), so bear's friction at a bound rest can pass `μ` times the dealt
  normal until the first relaxation trims it. It balances loads applied in the same warm start, so
  it holds the piece one substep, 5.208 ms (READ in BUILD), and throws nothing. The findings table's
  "written within the bound" is true of the normal only: say so in the module doc.
- **N2, T5's cone mutant is finer than its grid.** The slab's cone at the face's μ moves 2.28°
  (DERIVED: atan 0.624 − atan 0.570), under half of T5's 5° step and partly inside its 1°
  exclusions (both READ in BUILD), so it can stay green by construction: use `Fixture` μ 0.3 and
  0.9, cones 16.70° and 41.99° (DERIVED). The 1° exclusion covers the weight's shift only for a law
  at least 58 times the box's weight (DERIVED: atan(1/58) = 0.99°): state T5's law so.
- **N3, P1's spin bound is a mean.** A 70 mm rise over 0.25 m in 50 ms (DERIVED in BUILD) averages
  5.5 rad/s (DERIVED: atan 0.28 = 0.273 rad); a rise that starts and ends at rest peaks near twice
  that. Believable up to about 11 rad/s (DERIVED), absurd at tens, as BUILD has it.
- **N4, P3's stop readings have no absurd end.** Add BUILD's own: a piece leaving a stop faster than
  1.0 m/s (DERIVED in BUILD §8), or a stop passing through a piece (section 3 below).
- **N5, `w` = 1 is an invariant bear relies on.** Each write lands whole only because the warm start
  scales by `SolverConfig::warm_start_coefficient`, 1.0 by default (READ `plugin.rs`); name it in
  the module doc, as `reaction_bound.rs`'s doc does.
- **N6, a shared body's `d`.** Step 3 sums the roots' directions on a body several reach, but what a
  root reaches depends on step 4's test along `d`. Say the reach is per root, a shared body is
  classified once with the summed `d` and no second reach, and two bodies two roots order oppositely
  close a ring (step 5).
- **N7, a moved reading in another test.** BUILD §9 names two hazards; the lane changes every
  contact under a pressed piece, and `track` and `headless_test` run there. Any other test pinning
  an emergent reading that turns red takes the same rule: stop and report both readings.

## 3. The attack's defects in B, against BUILD

- **The moving load at 5 m/s: fixed.** The predictor reads this step's run points, and the warm start
  and solves use the anchors prepared for the step (READ `contact/mod.rs`, "Fixed anchors"): both
  place the load at the same points. T4(i) and its mutant hold it.
- **The lower layers reading the solver: fixed.** No rest reads its own history. A non-path contact
  enters at its prepared impulse (a piece on top, a stop), which its own equilibrium sets, not the
  rest's: no loop.
- **The dead walk case: fixed,** a panic the solver-start wake rules out; T6's mutant kills a skip.
- **Stops and belly: carried and priced, but past an absurd end on BUILD's own numbers.** A stop under
  a station's 12.4 kN (MEASURED, REPORT §10) sinks 0.14 m (DERIVED in BUILD §8) into a brick 0.07 m
  thick (READ in BUILD): through it. Not blocking, since the rests below start balanced; P3 needs the
  end (N4), and the stop's law reads as the next lane, not an open question.

## 4. Engine facts checked, all READ

- `ContactNormalPart::softness` is per point and public, read by the biased pass at every touching,
  non-compliant point; relaxation is rigid (`normal_part.rs`). Step 6's write has its field.
- The fork stores friction in world space and `generate` projects it onto the step's tangents
  (`OVERMATCH_PATCH.md`, "Friction warm start in world space"): bear, after preparation, writes in
  the step's basis, as step 6 says.
- Constant forces fold into the increments at `PreSubstep` (`integrator/mod.rs`, `forces/plugin.rs`)
  and `ReadRigidBodyForces::accumulated_linear_acceleration` exists (`forces/query_data.rs`): the
  panic and the `Forces` reading stand.
- The lane's writers of the constraint graph are `apply_laws` and `reaction_bound`'s `locate`
  (`.after(apply_laws)`), its post-substep pass and `deal`; `contact_transfer`'s `bind` is a test
  fixture. Bear before `apply_laws` orders them all, with no edit to `reaction_bound.rs`.
- T2 is buildable: a contact solve reads and moves only its two bodies, and the stack shares none
  with the box. The cost table's arithmetic holds: 150 bodies × 3 solves ×
  1,900 multiply-adds at 1 to 2 G a second is 0.43 to 0.86 ms (DERIVED from BUILD's ASSUMED
  inputs). The commits build in order once defect 5's line places the entry.
