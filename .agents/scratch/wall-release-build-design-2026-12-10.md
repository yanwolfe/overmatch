# Wall release, the build design: two changes and one fail-fast (2026-12-10)

Subject: the game's environment destruction model, game state only: how a rammed wall's cells come
free and how the freed blocks first move. A design for one builder; nothing built or run here.
**Base: main**, read at `a4806ff02` with `git show main:<path>`; every symbol and line number below
exists there. Labels: MEASURED (`wall-release-trace-2-2026-12-10.md`, 0.5 m bake, 32 Hz, one run
an arm, unless another record is named), DERIVED (inputs named), READ (code or a file), ASSUMED.
Main bakes at 0.21 m, where nothing below is measured: section 6 measures it.

**Decisions made here.** A footed chunk's ground anchor is a real joint of the sited structure,
named in the record by a kind-stable index; `PROTOCOL_REV` moves, no replicated type changes. Its
body is cut where the ground crosses the chunk's edges, not at one level. The deletion is three
composed defects: two asserts make it fail fast and change 2 removes the state that reached it.
A body born inside the hull is judged against stock (residual 2); the view is residual 4.

## 1. The two changes

### 1.1 The limiter takes nothing back in a relax solve (the face-on law)

**Base truth.** A bond that has done its work lets go; what it delivered before that stays
delivered. A solve that meets each constraint once cannot let a holder go after its presser was
solved: the presser's impulse, found against a held block, lands on a free one (1249 N·s taken
back, the block leaving at 14.00 m/s, 1.86 × 2V, MEASURED).

**Law.** The biased solve is as built: a point whose impulse does more work than its budget has
left is cut to the impulse that does what is left (`cap`). In the relax solve the limiter keeps at
least `min(found, held)`, `found` what the solve wants and `held` what the point held entering it:
it may refuse a rise past `cap` and never lowers. `account` counts the overdraw as built, and the
next substep's biased solve cuts the budget's points to nothing, a relax solve behind it.

| number | job |
|---|---|
| none authored | the solve flag is a fact of the call |
| the overdraw: at most one relax solve's work, at impulses no larger than those held | `Resolution`: the work bound is evaluated to the pass, because a one-pass solve cannot rebalance after its last cut |

**Reading.** (f), this change alone: the sill's block leaves at 7.70, 5.75 and 7.82 m/s (1.03,
0.70, 1.01 × 2V) and the end-on lever stays (MEASURED). **Deletes** "in both solves" from the
seam's law (the module doc's Work paragraph, `limit`'s doc); the old form keeps no code path.

### 1.2 The soil holds only what is in it (the end-on law, and bodies born in the ground)

**Base truth.** Soil grips the part of a block that is in it. The part standing proud is masonry
like any other, and where it breaks off its foot is its material's seam over the section at the
ground. Today the centroid decides: a chunk up to half proud is unbreakable (the lever's fulcrum,
cells 83 and 92, MEASURED), and one up to half in the ground is freed whole (born up to 0.59 m
inside the terrain under (e) and (g), MEASURED).

**Law.** At spawn, from the site, each chunk gets a class by its corners (`depth` is the ground
under a corner less the corner's height; on the ground is within `ON_PLANE`):
- **Clear**: no corner under. Today's unburied chunk.
- **Buried**: no corner over, or no solid part over. It stays ground: never a cell of the bound,
  the end of a walk, a fixed part of the support solve, never in a group that leaves.
- **Footed**: corners on both sides and a solid part over. In the sited structure the chunk *is*
  its part above the ground: that part's volume, centroid and mass, its occupied hull, contact hull
  and mass properties (inertia from the hull at the row's density, as `Hulls::new` gives a whole
  chunk). The part is the convex hull of the corners not under and the points where depth crosses
  zero along each hull edge: exact on planar ground, and no kept corner is under its own ground.
  It gets one ground joint, the **foot**: `Joint { a: chunk, b: Side::Ground, bond:
  Bond::Bonded(material.seam) }` with the cut's area, centroid and mean normal. "An intrinsic joint
  takes its component material's seam" (READ, `Layout::of`): the foot is that rule at the ground.
- A part is solid when `Block::hull` takes it and `contact_collider` leaves a hull once the foot's
  face stands back `LOOSE_GAP_M`; otherwise nothing of the chunk can be a body, and it is Buried.

Every law reads the foot as it reads any ground anchor, with no line of its own: the support check
holds the chunk while the foot is closed (`loose_groups`), the part solve bears on it and breaks
it, `fracture::bound` prices it on a plug's boundary and ends a walk at it when the push runs into
the ground, and `cut` parts and records it with the plug's other boundary joints. A freed footed
chunk is born as its part, on the ground; what is below makes no body.

| number | job | owner |
|---|---|---|
| `ON_PLANE`, 1e-4 m (READ) | `Resolution`: plane membership, here a corner on the ground | `fracture.rs`, unchanged |
| `LOOSE_GAP_M`, 1e-3 m (READ) | `Resolution`: the contact gap, here on the foot's cut face | `breakage.rs`, unchanged |
| the foot's strengths and energies | facts: the chunk's row's seam | `materials.ron`, through `Material::seam` |
| the foot's area and place | `Derived`: the chunk's hull and the site's `HeightGrid` | built at siting (ADR-0014) |
| the soil's grip on what is in it: unbounded | a stand-in with no number: the game has no soil strength law (backlog destruction-20) | `Footing`'s doc |

**Readings.** (g), both changes: nothing first-touched passes 2V, end-on nothing passes it, and
the hull keeps moving (3.65 to 4.07 m/s at +0.25 s end-on against stock's 2.86 to 4.11; 1.48 to
2.41 face-on against 1.23 to 1.91, MEASURED). The build is not (g), which priced a buried chunk by
its baked joints alone and freed it whole: the foot adds its seam and the cut removes the
terrain's lift, so cells freed and hull speed will move. At 0.5 m, 3,076 of 14,874 house chunks
straddle the ground and 570 are wholly under (MEASURED census, the release probe); main's is owed.

**Deletes.** `Chunk::buried: bool`; `Site::covers` and the centroid rule; `Built::buried(&[bool])`;
the asserts' message "a body presses standing matter above grade" (`bound.rs` l.344, l.386); "a
buried cell" among the rigid points of `bounded.rs`'s module doc; the test
`the_ground_under_a_placed_construction_buries_what_it_covers` (`breakage/tests.rs` l.4949), whose
doc's objection to judging "corner for corner" (it frees chunks the slope cuts) the cut answers.

**The foot's index.** Feet are site facts; the record and the view are kind-indexed
(`Layout::admits`, `Shape::intact(&kind.layout)`, READ). So:
- law index: a sited structure's joints are the kind's baked joints, then its feet in chunk order;
- wire index: `baked + chunk`, the same on every site. `Built` owns both maps, crossed only at
  `cut` and `run_laws` (they emit `Event::Crack` and `Separate`), `Shape::apply`, `Live::shape`,
  `Shape::derive_departures` and `derive_from_record`;
- `Shape`'s joint vectors and `Layout::admits` take `baked + chunks`; `Layout::of` refuses, before
  play, a kind whose joints plus chunks pass the wire's `u16`;
- the view reads `layout.joints`, baked only, and never sees a foot.

Rejected: a foot slot per chunk in `layout.joints` (the view's `covered`, `view.rs` l.223, reads
ground joints on element planes, and an absent foot would be a joint value nobody may read); a
chunk-addressed event (a cracked foot and a parted one need two variants of a replicated type); no
joint, (g)'s pricing (the cut is a fracture nobody pays for, and no entry tells a replica the chunk
left); one level cut at the highest ground under the corners (a slope's proud wedge stays rigid).

## 2. The freed fragment that kept its burial

**Cause, READ** (`breakage.rs`, `fracture.rs`): three facts compose.
1. `Live::group` (l.629) clones the placed owner's `Arc<Built>`, so a moving group's chunks keep
   the site's burial.
2. `loose_groups` (`fracture.rs` l.1165) floods from every standing buried chunk as held by the
   ground, so on a moving group holding one, nothing joined to it is loose. `Assessment::advance`
   stores no group for that matter (`parts.rs` l.1493) on the group's first law run, which comes
   in its birth tick because a fresh assessment needs a tick (`apply_deposits`).
3. `evaluate_owner`'s moving arm (l.1476) reads "the groups are not exactly my chunks" as a split
   and stages `PendingSplit { children }` from the groups alone. `split_groups` spawns those, none
   the held matter, triggers `RetirePiece` (l.2976) and despawns the parent. The matter leaves the
   server with no `Event::Dust`: a silent fifth outcome. (e) reached it by giving buried chunks a
   cell; stripping the burial at `depart` hid it (24 to 62 cells a start lost before, MEASURED).

**Outcome: a bug that fails fast (ADR-0011), at the one constructor and the one reader.**
- `Live::group` is the only constructor of a moving group's law state (`bounded::depart`,
  `evaluate_owner`, `PendingSplit::of`). It asserts what the laws above rely on: no member is
  buried, and every ground joint of a member is separated.
- `evaluate_owner`'s moving arm asserts that its groups carry every chunk of the owner still
  standing after the tick's strikes, each once: a split moves matter and never drops it.
- Change 2 then removes the reachable state: the bound frees a `Footed` chunk, whose only hold on
  the ground is its foot, which `cut` separates with the plug's boundary; `Buried` has no cell.

## 3. Where each change lives

| what | where on main | change |
|---|---|---|
| hook | fork `dynamics/solver/contact/mod.rs`: `NormalLimitFn` l.49, the call in `solve::<USE_BIAS>` l.372 | one `bool` argument, `USE_BIAS` |
| limiter | `src/avian_ext/reaction_bound.rs`: `limit` l.469, `cap` l.454, `account` l.530 | `limit` takes the flag; relax keeps `cap(..).max(held.min(found)).min(found)`; `account` untouched |
| class | `fracture.rs` `Chunk` l.292 | `footing: Footing { Clear, Footed, Buried }` |
| siting | `breakage.rs` `Site` l.112, `Live::sited` l.586; `fracture.rs` `Block` | `Site::depth(corner)`; `Block::above(depths)`, the part and its cut; `Live::sited` builds classes, parts and feet |
| sited structure | `fracture/bound.rs` `Built` l.106 | `Built::sited(parts, feet)` replaces `buried`, owns `wire(j)` and `joint(wire)`; its `Joints` facts are its own |
| sited hulls | `hulls.rs` `Hulls`; `breakage.rs` `Live` | `Live::hulls: Arc<Hulls>`, the kind's with each footed chunk's three entries replaced; `Live::group` shares it |
| readers of the kind's chunk facts | `breakage.rs` l.2407, l.2418, l.2690 (`kind.hulls`); l.2661, l.3112, l.3120 (`kind.structure` centroids); `Piece::admitted` l.856 (the asset's centroid and mass) | read the owner's sited structure and hulls |
| burial readers | `bounded.rs` `cell` l.204; `bound.rs` l.344, l.386, l.399; `fracture.rs` l.1168; `parts.rs` l.143, l.177; `parts/kernel.rs` l.79, l.82; `breakage/felling.rs` l.24; `construction.rs` l.154, the load gate | match on `Footing`; only `Buried` is ground |
| record | `breakage.rs` `Layout::admits` l.369, `Shape`, `derive_from_record`; `bounded.rs` `cut` l.661 | a foot's wire index (section 1.2) |
| fail-fast | `breakage.rs` `Live::group`, `evaluate_owner` | section 2 |

**Schedule: no system added, none moved.** `bound_contacts` stays in `PhysicsSchedule`
(`PhysicsStepSystems::Solver`, after `SolverSystems::PrepareSolverBodies` and
`track::contact::BeltStep`, before `PrepareContactConstraints`); `locate`, `account` and `deal` as
`reaction_bound::plugin` orders them; `limit` inside `SubstepSolverSystems::SolveConstraints` and
`Relax`, under the constraint's own body ownership, so nothing serial is added; `release` in
`FixedPostUpdate`, `LawSet`, before `apply_deposits`. Siting is at spawn, from data, on both peers
(`construction.rs` l.329, `scatter.rs` l.271).

**Seam and fork.** The seam is `avian_ext::reaction_bound`, unchanged in shape. The fork has 1270
lines in all and 53 for bounded contact (MEASURED, READ `OVERMATCH_PATCH.md` l.26 and l.753). The
change edits lines already counted and adds doc text, +1 to +3 (DERIVED); the builder re-measures
by the notes' own `diff --minimal -ruN` and writes both totals. The notes' "A limiter call" gains:
"... the increment the solve found and whether the solve is the biased one, and applies the
increment it returns. The fork states nothing about what a limiter limits or why it reads the
solve." A divergence at its seam: no `upstream/` draft.

**Wire.** No replicated type changes (`Piece`, `Event` and the ledger keep their shape), so the
manifest pins stand, and `net::protocol`'s tests confirm it. Each peer derives departures from its
own sited graph (READ, `net/protocol.rs` l.41), and that derivation changes: `PROTOCOL_REV` 109 →
110, its doc gaining that a footed chunk's foot is a joint both peers site.

**Cost, reported and not gated.** A site shares the kind's structure and equilibrium only when it
cuts every chunk as level ground does, so on terrain most placements will hold their own `Built`,
hulls and `Assessment::at_rest`: placements sharing and the map's spawn time, before and after.

## 4. Commits, in order, each green alone

| commit | holds |
|---|---|
| 1. A group the ground holds cannot leave, and a split drops nothing | section 2's asserts and tests. Both hold on main today (a loose group's anchors are separated by the definition of loose; `cut` separates a plug's ground joints, READ l.661): no behaviour change |
| 2. The limiter takes nothing back in a relax solve | fork hook, `limit`, the seam's docs, `OVERMATCH_PATCH.md`, the guards in `src/tests/avian_reaction_bound.rs` |
| 3. An owner reads its own site's chunk facts and hulls | `Live::hulls`, the seven readers, `Block::above` and its test. The centroid rule still classes, so nothing is footed and every table equals the kind's: no behaviour change, compared once in the report |
| 4. The soil holds only what is in it | `Footing`, the class by corners, the foot and its two indices, `bounded::cell`, the readers, the deletions, `PROTOCOL_REV`, the narrative's "As built" (`strength-limited-contact-design-2026-11-21.md`), F22's watch item 2, the backlog rows |

## 5. Tests

Each reads steps, gaps, tolerances and strengths from their owners; none pins a speed or a count.

| test (module) | invariant, and who relies on it | mutants |
|---|---|---|
| `a_relax_solve_takes_nothing_back` (`reaction_bound`, on `limit`) | with the flag clear, the increment `limit` returns is never under `min(found, held) − held` and a rise never passes `cap`; with it set, today's cut. `breakage::bounded`'s release | the flag ignored; no cap on a rise in relax |
| `an_overdraw_is_spent_at_the_next_biased_solve` (`tests::avian_reaction_bound`) | a budget overdrawn in a relax solve returns nothing from the next substep on, and its count passes its work by no more than one substep's work at the impulses held. `settle`, which frees on work done | the overdraw forgotten by `account`; the cut left to the next relax |
| the three paying-body guards there (`a_body_that_can_pay_loses_the_budget_whatever_its_points`, `a_paying_body_reaches_the_work_exactly_within_the_remainders_bound`, `a_driven_pieces_count_is_no_more_than_the_pair_lost`) | their bounds re-derived from the form with the overdraw term, never from a run; a claim the form no longer gives is rewritten to the one it does | as they state |
| `the_part_above_the_ground_is_what_the_ground_leaves` (`fracture`) | for any corner depths, the part and the part of the negated depths fill the block's volume, no kept corner is under, and on a plane the cut lies in it. The freed body and the foot | a level cut; an under corner kept |
| `the_soil_holds_only_what_is_in_it` (`breakage`, the deleted test's sloped site) | class by corners against the plane stated analytically; each footed chunk has one closed foot whose centroid is on the plane; a chunk with its centroid under and a corner over is footed; nothing is loose at spawn. The bound and the support solve | the centroid rule; a footed chunk with no foot |
| `a_footed_cell_gives_at_its_foot` (`fracture::bound`) | a level push on a footed cell is priced, and dearer than the same cell clear by its foot's bond as `Joints` holds it; a push into the ground through it is shut; `Buried` behind ends the walk. `bound_contacts` | the foot off the boundary; `Footed` read as `Buried` |
| `a_freed_footed_chunk_is_its_part_above_the_ground` (`breakage`, the shipped plugin, sloped site) | the body's hull has no corner under the terrain past the contact tolerance its owner states, its mass and inertia are the part's, and it carries every chunk a tick later. Loose pieces and the terrain contact | the whole chunk's hull; the kind's mass |
| `a_group_the_ground_holds_cannot_leave`, `a_split_carries_every_standing_chunk` (`breakage`) | section 2's two invariants. Every law that reads a moving group | either assert removed: the piece retires childless |
| `a_replica_derives_a_footed_departure` (`breakage`, the record path) | from the authority's entries a replica finds the same fallen chunks and the same piece origin. The view (ADR-0037) | wire and law index swapped; the origin from the asset's whole chunk |

## 6. The verification probe, before review

**Drives.** The tracked ram (`net::ram`, `scripts/perf/collapse.py --ram`) with the wall-release
probe's per-piece readings, which the brief supplies with the coarse bakes: end-on and face-on,
three nudged starts each, full throttle, on main's 0.21 m bake and the 0.5 m and 0.8 m bakes;
stock and the build from the same starts, 18 runs each (DERIVED, 2 × 3 × 3).

**Kill lines** (one seen ends the build; no fix round):
- a first-touched or untouched piece faster, in energy speed, than twice its pusher's speed at that
  moment (the hull's for first-touched; the fastest body touching it for untouched);
- the hull's speed at +0.25 s below stock's lowest for that pose and bake (at 0.5 m: 2.86 m/s
  end-on, 1.23 face-on, MEASURED);
- a freed body born deeper than the collision margin inside the terrain (the margin from its
  owner: the brief's, else `NarrowPhaseConfig::contact_tolerance`);
- a freed body born deeper inside the hull than stock's deepest in the same pose and bake (0.10 to
  0.13 m end-on at 0.5 m, MEASURED, the first trace): the overlap itself is residual 2;
- either of section 2's asserts firing, or a bound-freed cell that no piece ever holds.

**Report against stock, by eye and not as targets:** cells freed by 1 s ((g): 128.7 a start
against 81.3, DERIVED there, with buried chunks freed whole); pieces over 2V and the highest
multiple ((g): 5 in 2 starts against 6 in 4); hull speed at +0.25 s and +1 s; each bake's footing
census; depth at birth in terrain and hull; relax overdraws and the largest, J; the spawn cost.

## 7. Named residuals, each with what reopens it

| residual | what is known | reopens it |
|---|---|---|
| 1. late pieces pushed by pieces | under (g), five pieces in two face-on starts pass 2V at +0.156 to +0.625 s, at most 6.11 m/s and 1.47 × 2V, the hull then at 1.84 to 2.41 m/s; pieces push four in warm starts and biased passes, and the fifth, holding two buried chunks, gains most from the terrain (MEASURED), a source the cut removes | such a piece faster than the ram's approach speed, or seen in play as a squirt. Then: a spent budget's points answer as the freed mass (design A's L1), on backlog destruction-20 |
| 2. the plug born inside the hull's nose | 0.10 to 0.13 m at 32 Hz (MEASURED, first trace); it asks 0.8 to 2.0 m/s once nothing pinches (MEASURED, the probe) | a first-touched piece over 2V whose gain comes from the hull's point alone in biased solves |
| 3. the warm start, stock, coefficient 1 | under (e) alone it carried two launches (11.38 and 9.72 m/s, MEASURED); under (g) none end-on | with both changes, a piece over 2V gaining most at warm starts while its presser's point separates |
| 4. the drawn chunk | the view draws a freed footed chunk whole, so a tumbled one shows the end its body left in the soil | Yan's eye on the coarse bake. Then: `construction::view` cuts the mesh by the same depths |

## 8. The builder's brief

Subject: the game's environment destruction model, game state only (masonry cells, bonds, loose
blocks; no crew, no rounds). Build sections 1 to 4 of this file on main, in a leased bay, as four
commits on your lane branch; never push. Read first: this file, both traces, `AGENTS.md`,
`.agents/lenses/`, and the fork's `OVERMATCH_PATCH.md`, "Bounded contact".
- Verify every Avian API against `vendor/` before writing it. The fork change is one argument on
  the existing hook; if it needs more, stop and report.
- No new number, switch, env var or feature; the measurement lanes' what-if arms are not ported.
  Comments state the invariant, never this history; each commit closes its files' backlog rows.
- Before each commit: `cargo fmt --all --check`; `scripts/serial-cargo clippy --locked --workspace
  --all-targets --features dev_ui,bitprobe -- -D warnings`; `scripts/serial-cargo check
  --no-default-features --bin overmatch-server`; and `scripts/serial-cargo test --lib --features
  dev_ui,bitprobe <module>` for `avian_ext::reaction_bound`, `tests::avian_reaction_bound`,
  `construction::fracture`, `construction::breakage`, `construction::hulls`, `construction::view`,
  `construction::attachments`, `debris`, `track::contact`, `net::construction`, `net::protocol`,
  `net::ram`, and the tree guards `tests::doc_citations`, `tests::flow_boundary` and
  `net::tests::net_boundary`. A module that reads what you changed belongs in this list.
- Then run section 6 and report: each kill line as seen or not, the report table against stock,
  the fork's two line counts, commit 3's before and after, and anything a test or the probe showed
  that this design did not predict. A kill line seen is reported, not fixed.
