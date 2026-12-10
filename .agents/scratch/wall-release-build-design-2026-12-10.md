# Wall release, the build design: two changes and one fail-fast (2026-12-10)

Subject: the game's environment destruction model, game state only: how a rammed wall's cells come
free and how the freed blocks first move. On paper; nothing built or run here. **Base: main**, read
at `d8caff164` with `git show main:<path>`; every symbol and line number below exists there.
Amended after the review (`wall-release-build-review-2026-12-10.md`): commits 1 and 2 are in build
with its F6 and F7, and commits 3 and 4 take F1 to F5 and F8 as written here. Labels: MEASURED
(`wall-release-trace-2-2026-12-10.md`, 0.5 m bake, 32 Hz, one run an arm, unless another record is
named; "census" is the review's, the shipped 0.21 m bake, all 717 placements), DERIVED (inputs
named), READ (code or a file), ASSUMED.

**Decisions made here.** One ground hold a footed chunk: its baked anchors as baked (a `Bonded` one
is not re-seated at the cut, residual 6), else one seam foot at the cut, its baked joints to buried
chunks born separated. A site is an overlay on its kind's shared tables, with rows of its own for
footed chunks only. The ground line is the narrow phase's touching distance. The probe is the
wall-ram instrument, ported; kill line 1 binds a piece's first step and kill line 2 a stall.

## 1. The two changes

### 1.1 The limiter takes nothing back in a relax solve (the face-on law; commit 2, in build)

**Base truth.** A bond that has done its work lets go; what it delivered before stays delivered. A
one-pass solve cannot let a holder go after its presser was solved: the presser's impulse, found
against a held block, lands on a free one (1249 N·s taken back, 14.00 m/s, 1.86 × 2V, MEASURED).

**Law.** The biased solve is as built: a point whose impulse does more work than its budget has
left is cut to the impulse that does what is left (`cap`). In the relax solve the limiter keeps at
least `min(found, held)`, `found` what the solve wants and `held` what the point held entering it:
it may refuse a rise past `cap` and never lowers. `account` counts the overdraw as built, and the
next substep's biased solve cuts the budget's points to nothing, a relax solve behind it.
**Numbers:** none authored (the solve flag is a fact of the call); the overdraw, at most one relax
solve's work at impulses no larger than those held, is a `Resolution`: the work bound is evaluated
to the pass, because a one-pass solve cannot rebalance after its last cut. **Reading.** (f), this
change alone: the sill's block leaves at 7.70, 5.75 and 7.82 m/s (1.03, 0.70, 1.01 × 2V) and the
end-on lever stays (MEASURED). **Deletes** "in both solves" from the seam's law (the module doc's
Work paragraph, `limit`'s doc); the old form keeps no code path.

### 1.2 The soil holds only what is in it (the end-on law, and bodies born in the ground)

**Base truth.** Soil grips the part of a block that is in it. The part standing proud is masonry
like any other, and it breaks off at the section the ground crosses. Where the asset states how the
ground holds a chunk (a baked anchor's attachment), that is its hold. Today the centroid decides: a
chunk up to half proud is unbreakable (the lever's fulcrum, cells 83 and 92, MEASURED), and one up
to half in the ground is freed whole (born up to 0.59 m inside the terrain under (g), MEASURED).

**Law.** At spawn, from the site, each chunk gets a class by its hull's corners. `depth` is the
ground under a corner less the corner's height; a corner is *under* past the ground line `τ`,
*over* past `−τ`, and otherwise on the ground.

| term | law |
|---|---|
| **Clear** | no corner under. Today's unburied chunk |
| **Buried** | no corner over, or no solid part over, or a cut that spans no seam foot: seen from above its outline spans no area, or its area moments are degenerate (a stand-in for a hold across a cut seen edge-on, which the game does not have; reachable, as by a chunk whose waist on the ground stands in a vertical plane; MEASURED by the census, no buried chunk of the map has a corner over the ground line at any of the three bakes). It stays ground: never a cell of the bound, the end of a walk, a fixed part of the support solve, never in a group that leaves |
| **Footed** | corners under and over, and a solid part over. On this site the chunk *is* that part: its volume, centroid, mass and pool in every law, its block where the bound prices a plug, its hulls and mass properties as a collider and as a body. What is under makes no body |
| the part | the convex hull of the corners not under and the point of zero depth on each hull edge from a corner under to a corner over. Solid when `Block::hull` takes it and `contact_collider` leaves a hull once its joint faces stand back `LOOSE_GAP_M` |
| one ground hold a footed chunk (F1) | a chunk with baked anchors keeps them as baked: bond, area, seat and index; a root plate's `AreaShare` is the asset's own soil law, and no seam stands beside it. Any other footed chunk gets one **seam foot**: `Joint { a: chunk, b: Side::Ground, bond: Bond::Bonded(material.seam) }` with the cut's area, centroid, normal and patch |
| under the cut (F1) | a baked joint between a footed chunk and a `Buried` one has soil on both sides. The site's state is born with it cracked and separated (`State::new`), on every peer, and no entry records it. It loses its hold, not its contact: the readers of a hold (`loose_groups`, the part solve, `fracture::bound`, the contact cut) find it parted, and since every footed chunk has its own hold, nothing is loose by it; `State::contacts`, the scab law's backing, finds it touching while both its chunks stand |
| the cut's limit (F4) | exact where the ground under the chunk is one plane. Where its slope changes by Δs under a hull edge of length L, the part lies up to Δs·L/4 under a ridge: 5, 12.5 and 20 mm at 0.21, 0.5 and 0.8 m for Δs of 10 % (DERIVED; the heightmap's sample is 0.366 m, DERIVED by the review, 1500 m / 4096). Stated beside `Block::above` as its `Resolution`: a part is cut by the depths at its corners, not by the surface between them |

Every law reads a foot as any ground anchor, with no line of its own: `loose_groups` holds the
chunk while it is closed, the part solve bears on it and breaks it, `fracture::bound` prices it on
a plug's boundary and ends a walk at it when the push runs into the ground, `cut` parts it.

| number | job | owner |
|---|---|---|
| the ground line `τ`: `NarrowPhaseConfig::contact_tolerance` × `PhysicsLengthUnit`, 0.02 m (READ: the fork's default, `narrow_phase/mod.rs` l.225, kept by `net/physics.rs` l.43; the game sets no length unit) | `Resolution`: the distance inside which the narrow phase already holds a body and the ground touching, above the ground, the gap inside which a contact exists; below it the solver answers any overlap, and a body born up to τ deep is pushed out at about 0.3 m/s, a 4 mm rise (DERIVED on an assumed bias form, unconfirmed in the fork). Changing τ re-classes chunks, so it moves `PROTOCOL_REV`; the seam function says so. Not `ON_PLANE`, whose job is plane membership of baked faces | Avian's config; one function at the seam (`src/avian_ext/`) that `net::physics::extensions` installs from and siting reads |
| `LOOSE_GAP_M`, 1e-3 m (READ) | `Resolution`: the contact gap, here on the cut face too | `breakage.rs`, unchanged |
| a seam foot's strengths and energies; its area and place | facts, the chunk's row's seam; `Derived` from the chunk's hull and the site's `HeightGrid` | `materials.ron` through `Material::seam`; built at siting (ADR-0014) |
| the soil's grip on a lower part no attachment speaks for: unbounded | a stand-in with no number: the game has no soil strength law (backlog destruction-20) | `Footing`'s doc |

**Readings.** (g), both changes: nothing first-touched passes 2V and the hull keeps moving
(MEASURED). The build is not (g), which priced a buried chunk by its baked joints and freed it
whole: the seam foot stands in their place and the cut removes the terrain's lift, so (g)'s hull
speeds are no evidence for the build; section 6 measures them. Census at zero depth: 7,649 house
chunks straddle the ground (at least 234 on a baked anchor), 7,520 lie wholly under, and all 2,920
fir straddlers stand on a root plate, a median 0.008 m under (p90 0.022, max 0.052, MEASURED), so
at `τ` about nine in ten of those are `Clear` (DERIVED from the p90).

**Deletes.** `Chunk::buried: bool`; `Site::covers` and the centroid rule; `Built::buried(&[bool])`
and the copy of the kind's `Structure` it made a site; the asserts' message "a body presses
standing matter above grade" (`bound.rs` l.344, l.386); "a buried cell" in `bounded.rs`'s module
doc; `the_ground_under_a_placed_construction_buries_what_it_covers` (`breakage/tests.rs` l.4949).

**The site's overlay.** The kind's tables are shared by every site, behind `Arc`: `Structure`'s
chunk rows, `part_of`, joints, patches, `bound::Joints`' faces and bonds, `Layout` and `Hulls`. A
site's `Built` is a thin value over them and holds only: a class a chunk, a footed chunk's carrying
its slot, so a chunk read stays one index; per footed chunk its part (the chunk row, the block, the
occupied and contact hulls with their mass properties, built as `Hulls::new` builds a whole
chunk's); and per seam foot one row after the kind's baked rows in each joint table
(`Structure.joints`, the patches of `Structure.geometry`, `bound::Joints`' bonds, its face the last
of its chunk's). The law half is the site's `Structure`, read by index as today; the body half
lives in `Live`, shared with the groups split off it. The kind holds its level site's overlay and
rest state; a site whose law half equals it (its `Buried` set, footed rows, seam feet and born
separations) shares that rest state, and any other solves its own, as today.

**A seam foot's index.** Law index: the kind's baked joints, then the site's seam feet in chunk
order. Record index (`RecordJoint`): `baked + chunk`, the same on every site. `Layout` owns the
count (`Layout::record_joints`) and decodes (`Layout::recorded`: a baked joint, or a chunk's
foot); the site's `Built` encodes (`Built::wire`). The laws encode where they emit `Event::Crack`
and `Separate` (`run_laws`, `bounded::cut`), and so does `Live::shape`; `Shape::apply` decodes (a
foot's entry touches its chunk's element), and so do `Live::recorded`, through
`Shape::derive_departures` (which keeps the site's born separations: a state's separations are
its site's births or the record's), and the receipt gate. `Shape`'s joint vectors and
`Layout::admits` take `record_joints`; `Layout::of` refuses, before play, a kind whose record
joints pass the wire's `u16`, 65,535 (the largest needs 4,890, DERIVED by the review). The view
reads `layout.joints`, baked only. **An entry naming a seam foot the replica's site did not build
is refused at receipt (F5):** `EntryError::NoSeamFoot` names the construction and the chunk, and
the match closes; past that gate, `Live::recorded` panics. The gate's invariant: siting (class,
cut and both hull acceptances) is a pure function of asset, pose and heightmap in fixed-order
`f32` arithmetic, the same on every peer; `loose_groups`' doc says no float enters after siting.
A class that differs between peers with no foot named is not detected, as today's burial.

Rejected: a seam foot beside a baked anchor or beside the joints under the cut (holds in series
priced in parallel, F1); re-seating a `Bonded` anchor at the cut (a replaced row in three shared
tables for between 3 % and 53 % of house straddlers (234 of 7,649 is a floor, DERIVED; the build's census states the share): residual 6); a per-site copy of
structure, facts and hulls (the review's 0.1 GB and 635 more rest solves); a footed chunk standing
as baked (its centroid can lie under its own foot, which `bondsolve::joint_normal` would turn
over); `ON_PLANE` as the ground line (a second job); (g)'s pricing with no joint (nobody pays for
the cut); one level cut (a slope's proud wedge stays rigid).

## 2. The freed fragment that kept its burial (commit 1, in build)

**Cause, READ** (`breakage.rs`, `fracture.rs`): three facts compose. (1) `Live::group` (l.629)
clones the placed owner's `Arc<Built>`, so a moving group's chunks keep the site's burial. (2)
`loose_groups` (`fracture.rs` l.1165) floods from every standing buried chunk as held by the
ground, so on a moving group holding one, nothing joined to it is loose; `Assessment::advance`
stores no group for that matter (`parts.rs` l.1493) on the group's first law run, in its birth
tick (`apply_deposits`). (3) `evaluate_owner`'s moving arm (l.1476) reads "the groups are not
exactly my chunks" as a split and stages `PendingSplit { children }` from the groups alone;
`split_groups` spawns those, none the held matter, triggers `RetirePiece` (l.2976) and despawns
the parent. The matter leaves the server with no `Event::Dust`: a silent fifth outcome. (e)
reached it by giving buried chunks a cell (24 to 62 cells a start lost, MEASURED).

**Outcome: a bug that fails fast (ADR-0011), at the one constructor and the one reader.**
`Live::group`, the only constructor of a moving group's law state (`bounded::depart`,
`evaluate_owner`, `PendingSplit::of`), asserts that no member is `Buried` and every ground joint
of a member is separated. `evaluate_owner`'s moving arm asserts that its groups carry every chunk
of the owner still standing after the tick's strikes, each once: a split never drops matter.
Change 2 then removes the reachable state: the bound frees a `Footed` chunk, whose one ground
hold `cut` separates with the plug's boundary, and `Buried` has no cell.

## 3. Where each change lives

| what | where on main | change |
|---|---|---|
| the limiter and its hook | fork `dynamics/solver/contact/mod.rs`: `NormalLimitFn` l.49, the call in `solve::<USE_BIAS>` l.372; `src/avian_ext/reaction_bound.rs`: `limit` l.469, `cap` l.454, `account` l.530 | one `bool` argument, `USE_BIAS`; relax keeps `cap(..).max(held.min(found)).min(found)`; `account` untouched |
| class | `fracture.rs` `Chunk` l.282, `Structure` l.371 | `Chunk::buried` leaves the row; the site's `Structure` holds `Footing { Clear, Footed, Buried }` a chunk |
| siting | `breakage.rs` `Site` l.112, `Live::sited` l.586; `fracture.rs` `Block` l.383 | `Site::depth(corner)`; `Block::above(depths)`, the part and its cut; `Live::sited` builds classes, parts, seam feet and born separations, and shares the kind's rest state as section 1.2 says |
| shared tables | `fracture.rs` `Structure` l.371, `State::new` l.766; `fracture/bound.rs` `Joints` l.57, `Built` l.106 | section 1.2's overlay; `Built::buried` goes; `Built` owns `wire(j)` and `joint(wire)` |
| the part as a body | `breakage.rs` l.2407, l.2418, l.2690 (`kind.hulls`); l.2661, l.3112, l.3120 (`kind.structure` centroids); `Piece::admitted` l.856 | a footed chunk reads its site's part, hull and centroid as a pair, standing or leaving, so a rehomed collider is the body's |
| the part in the bound (F5) | `bounded.rs` `standing` l.357 (`shapes: &owner.kind.layout.blocks`, l.362) | the part's block: a plug's depth and the sides it sheds through |
| the whole, because (F5) | `breakage.rs` l.1161, l.1272, l.1354, l.1760, l.1847, l.2020: where a ray, a line or a field meets a chunk, and the hole it leaves; `chunk_collider` l.2273 (`cfg(test)`, `dev_ui`); `net/ram/structure.rs` l.53, l.175, l.182 | kept on `layout.blocks`: the first six resolve what is drawn, the baked chunk on every peer (record and view are kind-indexed), and under the ground a ray meets a footed chunk's lower part as it meets a buried chunk; the pool they wear is the part's. `chunk_collider` is the authored hull by name. The ram's share is defined on the built frame and `GRADE_M`, one definition for stock and build |
| class readers (F5) | `bounded.rs` `cell` l.204; `bound.rs` l.344, l.386, l.399; `fracture.rs` l.1168; `parts.rs` l.143, l.177, l.1242; `parts/kernel.rs` l.79, l.82; `construction.rs` l.154, the load gate; `view.rs` l.2706, a test's picks | match on `Footing`; only `Buried` is ground; the gate reads the baked graph with every chunk `Clear` |
| ground holds (F5) | `breakage/felling.rs` `supports` l.17 and its test l.97; `headless_test/track_scorecard/rubble_climb.rs` l.463, a copy of its rule | `Buried`, or a chunk with a closed `Side::Ground` row of the sited joints, baked anchor or seam foot; the copy calls `supports` |
| record | `breakage.rs` `Layout::admits` l.369, `Shape`, `derive_from_record` l.2998; `bounded.rs` `cut` l.661 | a seam foot's wire index and the replica's outcome (section 1.2) |
| fail-fast | `breakage.rs` `Live::group` l.629, `evaluate_owner` l.1476 | section 2 |

**Schedule: no system added, none moved.** `bound_contacts`, `locate`, `account`, `deal` and
`release` stay where `reaction_bound::plugin` and `bounded`'s plugin order them; `limit` runs
inside `SubstepSolverSystems::SolveConstraints` and `Relax`, under the constraint's own body
ownership, so nothing serial is added. Siting is at spawn, from data, on both peers (`scatter.rs`
l.271 into `construction.rs` l.329), each construction from its asset and the immutable heightmap.

**Seam and fork.** The seam is `avian_ext::reaction_bound`, unchanged in shape. The fork has 1270
lines in all and 53 for bounded contact (MEASURED, READ `OVERMATCH_PATCH.md` l.26 and l.753).
Commit 2 edits lines already counted and adds doc text, +1 to +3 (DERIVED); the builder re-measures
by the notes' own `diff --minimal -ruN` and writes both totals. The notes' "A limiter call" gains:
"... the increment the solve found and whether the solve is the biased one, and applies the
increment it returns. The fork states nothing about what a limiter limits or why it reads the
solve." A divergence at its seam: no `upstream/` draft. Commits 3 and 4 add no fork line.

**Wire.** No replicated type changes (`Piece`, `Event` and the ledger keep their shape), so the
manifest pins stand, and `net::protocol`'s tests confirm it. Each peer derives departures from its
own sited graph, and that derivation changes: `PROTOCOL_REV` 109 (READ, `net/protocol.rs`) → 110.

**Cost, priced; 717 placements, 107,820 chunks, 345,047 joints (DERIVED by the review).**

| at spawn, each peer | today | this shape |
|---|---|---|
| rest solves | at most 82 (DERIVED, 717 less 635 firs): no fir chunk is held, so every fir shares its kind's (MEASURED census; READ `Live::sited`) | houses as today, at most 82. A fir solves only when a chunk of it is footed: about 244 of 635 if its 4.6 straddlers are footed independently at one in ten (DERIVED, 635 × (1 − 0.9^4.6); independence ASSUMED), 37 chunks and 132 joints each: 9,028 chunks solved on at most 84,325, +11 % (DERIVED) |
| parts cut, hulls built | 5,741 hulls, once a kind (DERIVED by the review) | one part a footed chunk: a hull, two colliders and a mass integral. At most 8,467 (DERIVED: 7,649 + 149 + 377 at zero depth, an upper bound at `τ`, and 292 firs): × 2.5 the hull work at most |
| corner reads | 107,820 `height_at` calls, one a chunk | 862,560, eight a chunk (DERIVED by the review; box hulls ASSUMED) |
| seconds | `Unknown` | `Unknown`: main times neither `Assessment::at_rest` nor `Hulls::new`. Commit 3 times the map's spawn before and after it, commit 4 after |
| memory | at most 82 sites each copy their kind's `Structure` (`Built::buried`, READ): at most 17.7 MB of chunk rows and 29.3 MB of joint rows (DERIVED, 84,325 × 210 B and 261,227 × 112 B; sizes ASSUMED by the review), patches beside | no copy. Classes with slots, 4 B × 107,820 = 0.4 MB; parts and seam feet, at most 8,467 × 3 kB = 25 MB (DERIVED; 3 kB ASSUMED by the review); a rest state a solving site, unsized as today |

## 4. Commits, in order, each green alone

| commit | holds |
|---|---|
| 1. A group the ground holds cannot leave, and a split drops nothing | section 2's asserts and tests, as the review's F6 amends them; in build |
| 2. The limiter takes nothing back in a relax solve | fork hook, `limit`, the seam's docs, `OVERMATCH_PATCH.md`, the guards in `src/tests/avian_reaction_bound.rs`, as F7 amends them; in build |
| 3. A site shares its kind's tables | `Structure`'s rows behind `Arc` (22 lines match `Structure {` and 20 `buried:` in `src`, READ `git grep`: the literals that follow), burial as the site's own mark a chunk beside them, `Built::buried` copying no table, the burial readers reading the mark. The centroid rule still classes: no behaviour change, compared once in the report. Section 3's cost readings are taken before and after it (F8) |
| 4. The soil holds only what is in it | `Footing` in the mark's place, the ground line and its owner, `Block::above` with its test (F8), parts, seam feet and their rows, born separations, the part as a body and in the bound, `felling::supports`, the wire index and the replica's panic, the deletions, `PROTOCOL_REV`, the narrative's "As built" (`strength-limited-contact-design-2026-11-21.md`), F22's watch item 2, the backlog rows; the cost readings again |

## 5. Tests

Each reads steps, gaps, tolerances and strengths from their owners; none pins a speed or a count.
Fixtures are generic: a wall on a slope, a rooted column on a tilt.

| test (module) | invariant, and who relies on it | mutants |
|---|---|---|
| commit 2's, in build: `a_relax_solve_takes_nothing_back` (`reaction_bound`), `an_overdraw_is_spent_at_the_next_biased_solve` and the three paying-body guards (`tests::avian_reaction_bound`) | in relax the increment `limit` returns is never under `min(found, held) − held` and a rise never passes `cap`; an overdrawn budget returns nothing from the next substep on, its count past its work by no more than one substep's work at the impulses held; the guards as F7 rules. `breakage::bounded`'s release and `settle` | the flag ignored; no cap on a rise in relax; the overdraw forgotten by `account`; F7's |
| `the_part_above_the_ground_is_what_the_ground_leaves` (`fracture`, F4) | for depths affine over the block with no corner on the ground line, the part and the part of the negated depths fill the block's volume and the cut lies in the plane; for any depths, no kept corner is under. The freed body and the seam foot | a level cut; an under corner kept; a crossing taken from a corner on the ground |
| `the_soil_holds_only_what_is_in_it` (`breakage`; the deleted test's sloped site, and a column whose base chunks carry `AreaShare` anchors on a tilt that foots them, F1) | class by corners against the plane stated analytically, the ground line read from its owner; every footed chunk has exactly one ground hold, its baked anchors or one seam foot whose centroid is on the plane; the rooted column's joints, facts and wire indices are its kind's; no closed joint joins a footed chunk to a `Buried` one; a chunk with its centroid under and a corner over is footed; nothing is loose at spawn. The bound and the support solve | the centroid rule; a seam foot beside an anchor; a joint under the cut left bearing; `ON_PLANE` as the ground line |
| `a_footed_cell_gives_at_its_foot` (`fracture::bound`) | a level push on a seam-footed cell is priced, dearer than the same cell clear by its foot's bond as `Joints` holds it and by nothing else; a push into the ground through it is shut; `Buried` behind ends the walk. `bound_contacts` | the foot off the boundary; `Footed` read as `Buried`; a joint under the cut priced |
| `a_freed_footed_chunk_is_its_part_above_the_ground` (`breakage`, the shipped plugin, a planar slope) | the body's deepest overlap on the terrain at its first step is no more than the ground line its owner states, its mass and inertia are the part's, and it carries every chunk a tick later. Loose pieces and the terrain contact | the whole chunk's hull; the kind's mass |
| commit 1's, in build: `a_group_the_ground_holds_cannot_leave`, and the split's as F6 rules (`breakage`) | section 2's invariants. Every law that reads a moving group | an assert removed: the piece retires childless |
| `a_replica_derives_a_footed_departure` (`breakage`, the record path, F5) | from the authority's entries a replica finds the same fallen chunks and the same piece origin, its born separations kept; an entry naming a seam foot its site did not build panics naming construction and chunk. The view (ADR-0037) | wire and law index swapped; the origin from the asset's whole chunk; births overwritten by the record's vector |

## 6. The verification probe, before review

**Instrument (F2).** The wall-ram probe, `src/wall_ram_probe.rs` at `60dc321be` (956 lines, READ),
with its two hooks (`mod` in `src/lib.rs`, `wall_ram_probe::install` in `src/net/server.rs`) and
its drive files (`.agents/scratch/wall-ram-spring-2026-12-09/`: `run_wall.sh`, `read_wall.py`, the
six starts `end-0..2.ron` and `face-0..2.ron` into `house_0026`, by `OVERMATCH_HARNESS`). The
builder ports it as one instrument commit on two local branches that never land, main for stock
and commit 4 for the build, and deletes both after the report. Not ported: its `sim_tick.rs` rate
switch (runs are at the shipped 32 Hz) and the release trace (`cb4ebbfa4`: `wall_release_trace.rs`
with hooks in `reaction_bound.rs`, `bounded.rs`, `bound.rs`, `breakage.rs` and the fork), which
the measurement lanes keep. `run_wall.sh` names a bay by a literal path: write yours.

| reading | what it is, and where it hooks |
|---|---|
| kept, each physics step (`on_first`, `on_pre`, `on_last` in the probe's file) | the hull's row; each awake piece's row (mass, velocity, its fastest chunk, its contacts summed by the other body's kind: hull, run, piece, standing, static, each with deepest overlap and impulse); `birth` rows (step, construction, cells, parent, chunks) and `freed` rows |
| added: the pusher's speed | of a piece at a step: over the moving bodies (hull, run, piece) holding a point on it with a positive normal impulse in that step, the greatest speed of such a body at its point at the step's start, m/s; none when only standing cells and terrain touch it. In the piece's row |
| added: overlap at birth; the overdraw | each piece's deepest overlap on the terrain and on the hull among its first step's contacts, read before the solve; the largest overdraw `account` counts in a run, J (one instrument line in `reaction_bound::account`, the only hook in a file the build edits) |
| census (`WALL_RAM_CENSUS`) | on the build it reads the site's class and part in place of `buried`: a chunk's class and hold, a seam foot's area against the baked joints it stands in for; a construction's counts, and the greatest slope change Δs between ground triangles under it |

**Runs.** First, needing no coarse bake: stock on the shipped 0.21 m bake, both poses, three
starts, 6 runs (no ram reading exists at 0.21 m). The 0.5 m and 0.8 m bakes and the lever that
selects one come as an instrument commit from the orchestrator, cherry-picked onto both branches.
Then stock and the build from the same starts on all three bakes: 18 runs each (DERIVED, 2 × 3 × 3).

| kill line (one seen ends the build; no fix round) | reads |
|---|---|
| 1. a first-step launch (F3) | in a piece's first step (the physics step after its release) or the step the hull first touches it, its fastest chunk passes twice its pusher's speed, or twice the hull's where it has no pusher. Later steps are residual 1: reported, not killed on |
| 2. a stall (F3) | a start whose hull at +0.25 s moves at under half the stock median for its pose and bake (a decision made here before any build reading, neither measured nor tuned: any factor from 0.17 to 0.68 gives the same verdicts on trace 2's 24 starts; set between (e) face-1's stall at 0.17 of the median and stock's own lowest start at 0.72: 0.28 of 1.67 m/s and 2.86 of 3.99 m/s, DERIVED from MEASURED) |
| 3. a body born in the ground (F4) | a freed body's first-step overlap on the terrain passes `τ` plus the cut's limit Δs·L/4, Δs its construction's from the census and L its longest hull edge |
| 4. a broken invariant | either of section 2's asserts or the replica's panic firing, or a freed cell no piece holds |

**Report, medians over a pose's three starts against stock's, by eye and not as targets:** hull
speed at +0.25 s and +1 s; cells freed by 1 s; first-step pieces over 2V and the highest multiple;
later pieces over twice their pusher's speed, count and highest multiple; overlap at birth in the
terrain and in the hull, median and deepest (stock's deepest in the hull: 0.10 to 0.13 m end-on at
0.5 m, MEASURED, the first trace); each bake's census; the largest overdraw; what moved on a level
site (a level kind is footed too: its foundation reaches −0.45 m, READ by the review); the law stage's time per tick on the ram runs, stock against build.

## 7. Named residuals, each with what reopens it

| residual | what is known | reopens it |
|---|---|---|
| 1. late pieces pushed by pieces | under (g), five pieces in two face-on starts pass 2V at +0.156 to +0.625 s, at most 6.11 m/s and 1.47 × 2V, the hull then at 1.84 to 2.41 m/s; pieces push four in warm starts and biased passes, and the fifth, holding two buried chunks, gains most from the terrain (MEASURED), a source the cut removes. Their speed against their pusher's was never computed | such a piece over twice its pusher's speed and faster than the ram's approach, or seen in play as a squirt. Then: a spent budget's points answer as the freed mass (design A's L1), on backlog destruction-20 |
| 2. the plug born inside the hull's nose | 0.10 to 0.13 m at 32 Hz (MEASURED, first trace); it asks 0.8 to 2.0 m/s once nothing pinches (MEASURED, the probe) | a first-step piece over 2V whose only pusher is the hull, its overlap at birth past stock's deepest; the release trace then names the pass |
| 3. the warm start, stock, coefficient 1 | under (e) alone it carried two launches (11.38 and 9.72 m/s, MEASURED); under (g) none end-on | with both changes, a first-step piece over 2V; the release trace then shows whether it gains at warm starts while its presser's point separates |
| 4. the drawn chunk | the view draws a freed footed chunk whole, so a tumbled one shows the end its body left in the soil | Yan's eye on the coarse bake. Then: `construction::view` cuts the mesh by the same depths |
| 5. a joint between two footed chunks (the review's) | it bears whole as baked, wherever the ground crosses or covers its face | the census's footed pairs seen holding as one in the probe where the ground parts them. Then: the site clips the face to the parts, a replaced row |
| 6. an anchored foot's seat | a footed chunk's `Bonded` baked anchor holds on the foundation plane with its baked area, not at the cut, where the review's fix seats it; at least 234 of 7,649 house straddlers (MEASURED census, a floor: the build's census states the share, 3 % to 53 %). It errs one way: the baked seat lies below the cut, so the hold gives earlier in overturning, the side that does not hold the hull. A root plate is the same either way | the census showing such a chunk's seat far below its cut, not its area alone, and that chunk holding or giving in the probe. Then: its row replaced at the cut |
| 7. the cut's planar limit | section 1.2: up to 20 mm at 0.8 m for a 10 % change of slope (DERIVED) | kill line 3, or a body seen lifted at birth on broken ground. Then: the cut adds the ground's vertices under the chunk |

## 8. The builder's brief

Subject: the game's environment destruction model, game state only (masonry cells, bonds, loose
blocks; no crew, no rounds). Build commits 3 and 4 of section 4 on top of commits 1 and 2, in a
leased bay, on your lane branch; never push. Read first: this file, the review, both traces,
`AGENTS.md`, `.agents/lenses/`, and the fork's `OVERMATCH_PATCH.md`, "Bounded contact".
- Verify every Avian API against `vendor/` before writing it. Commits 3 and 4 touch no fork line;
  if one seems needed, stop and report. No new number, switch, env var or feature in the build:
  the instrument's levers live on the probe branches only. Comments state the invariant, never
  this history; each commit closes its files' backlog rows.
- Before each commit: `cargo fmt --all --check`; `scripts/serial-cargo clippy --locked --workspace
  --all-targets --features dev_ui,bitprobe -- -D warnings`; `scripts/serial-cargo check
  --no-default-features --bin overmatch-server`; and `scripts/serial-cargo test --lib --features
  dev_ui,bitprobe <module>` for `avian_ext::reaction_bound`, `tests::avian_reaction_bound`,
  `construction::fracture`, `construction::breakage`, `construction::hulls`, `construction::view`,
  `construction::attachments`, `debris`, `track::contact`, `net::construction`, `net::protocol`,
  `net::ram`, every other module that reads what you changed (`felling::supports`' callers too),
  and the guards `tests::doc_citations`, `tests::flow_boundary`, `net::tests::net_boundary`.
- Time the map's spawn and read the peer's memory before commit 3, after it and after commit 4.
- Then run section 6: port its instrument from `60dc321be`, take the coarse bakes from the
  orchestrator's instrument commit, and report each kill line as seen or not, the medians against
  stock's, the three cost readings, and anything a test or the probe showed that this design did
  not predict. A kill line seen is reported, not fixed.
