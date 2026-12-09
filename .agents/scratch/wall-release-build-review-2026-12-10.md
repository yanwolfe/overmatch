# Wall release build design, the review (2026-12-10)

Subject: the game's environment destruction model, game state only: how a rammed wall's cells come
free and how freed blocks first move. A gate review of `wall-release-build-design-2026-12-10.md` at
`4e02cad11`, on paper; nothing built or run. Code read with `git show main:<path>` and `git grep`.
Labels: MEASURED (the record named), DERIVED (inputs named), READ (main), ASSUMED.

**Verdict: go with named fixes.** Commits 1 and 2 may start now, with F6 and F7. Commits 3 and 4
wait until the design file takes F1 to F5: as written the footing prices the ground's hold twice on
most footed chunks, changes how every fir is rooted, and names a probe nobody can run.

## 1. What holds, checked on main

| claim | finding |
|---|---|
| the hook's one argument, the fork lines | `NormalLimitFn` (fork `contact/mod.rs` l.49) has one call, in `solve::<USE_BIAS>` (l.372): one `bool` is enough and the const is in scope. 1270 and 53 are as `OVERMATCH_PATCH.md` states (l.26, "Bounded contact"); "A limiter call" is the paragraph to amend; a divergence at its seam needs no `upstream/` draft |
| the limiter | `cap(..).max(held.min(found)).min(found)` never lowers a hold and never passes `found` (DERIVED from `limit` l.469, `cap` l.454). `account` (l.530) leaves an overdrawn budget negative, so the next biased solve cuts to nothing with no new code |
| the deletion's cause, the asserts | the three facts are right (READ `Live::group` l.629, `loose_groups` l.1165, the moving arm l.1476 to 1546). Both asserts hold on main's play paths: a loose group has no buried member and no closed anchor on a standing member (`State::live` l.818), and `cut` (`bounded.rs` l.661) separates a plug's ground joints |
| the wire | `PROTOCOL_REV` is 109 (`net/protocol.rs` l.41). `Event` (`breakage.rs` l.420) keeps `u16` payloads and `Chunk` has no serde derive, so no pin moves; the bump is right because each peer's derivation changes. The largest kind needs 4,890 of 65,536 indices (DERIVED, `wall_brick_double`) |
| both laws on the shipped bake | the take-back is bake-free in form; 3,802 held house chunks straddle the ground there, up to 0.296 m proud (MEASURED, `wall-release-probe-2026-12-10/census.txt`; cell 83 stood 0.29 m proud at 0.5 m). That census covers all 717 placements: the design's "main's is owed" is wrong |

## 2. Defects, each with its fix

**F1. The foot is added to the holds under the ground, not put in their place (before commit 4).**
The law index is "the kind's baked joints, then its feet" and no baked joint is dropped, so a
footed chunk keeps its baked anchor and its joints to `Buried` chunks under the cut, with the foot
beside them. Those holds stand in series; the build prices them in parallel, and section 2's
"whose only hold on the ground is its foot" is false.
- Houses, shipped bake: 7,649 chunks straddle the ground, 7,520 lie wholly under, and at least 234
  straddlers carry a baked anchor (MEASURED census). Each footed cell is dearer than (g) priced it
  by one seam over its cut, the direction that holds the hull: (g)'s hull speeds are not evidence
  for the build, and F22's watch item 1 is unmeasured for it at every bake.
- Firs: all 2,920 straddling fir chunks stand on a ground joint, a median 0.008 m under the ground
  (p90 0.022, max 0.052, MEASURED census). Those anchors are `AreaShare` root plates (`Layout::of`
  l.229 to 239, `attachments.rs` l.236): 154.6 N·m/kg × 1013.9 kg = 157 kN·m (DERIVED), under the
  stem's 36 MPa × π × 0.21³ / 4 m³ = 262 kN·m (DERIVED, elastic, full section), so a fir uproots.
  The foot adds green spruce over 77 % of that section (DERIVED, 2,920 of 3,810 anchored chunks):
  the hold more than doubles and differs fir to fir by millimetres of slope. The rule quoted for
  the foot (l.215) is the chunk-to-chunk rule; an anchor's bond is the asset's attachment kind,
  and `RootPlate` is the soil law the design's number table says the game lacks.
- **Fix:** one ground hold a footed chunk. Where it carries a baked anchor, that anchor is the foot:
  its attachment's bond and baked index, seated at the cut (an `AreaShare` unchanged); elsewhere
  the foot at the material's seam. Its joints to `Buried` chunks under the cut bear nothing in the
  sited facts. `the_soil_holds_only_what_is_in_it` gains a rooted trunk on a tilt that holds as on
  the level (mutant: a foot beside the anchor). New residual: a face the ground crosses between two
  footed chunks keeps its whole baked area.

**F2. The probe cannot be run as written (before commit 3).** Section 6's readings are those "the
brief supplies with the coarse bakes"; section 8 supplies neither. No coarse bake is tracked on
main (READ `git ls-tree`). The per-piece readings are the instruments at `60dc321be`, `b72c38d8c`
and `cb4ebbfa4` (2,129 lines, none on main), hooked into `reaction_bound.rs`, `bounded.rs`,
`bound.rs`, `breakage.rs`, `sim_tick.rs` and the fork's `contact/mod.rs`: the files the build
edits. `over.txt` prints a piece's gains by group and pass, never its pusher's speed, so kill line
1's ceiling for an untouched piece is a reading nobody has. **Fix:** the brief names the instrument
commit and the bake source; the instrument is carried onto the build on a branch that never lands,
reads sited parts, and gains the pusher's speed. Meanwhile the measurement lane runs stock and (g)
on the shipped bake, which needs no new bake: no ram reading exists at 0.21 m.

**F3. Two kill lines would end a build the design accepts.** (a) Kill line 1 has no time bound:
(g) shows five late pieces over 2V (to 1.47 × 2V, MEASURED) that residual 1 accepts, with their
speed against their pusher's never computed: compute it first, or bound the line to a piece's first
step. (b) Kill line 2 pins the hull to stock's lowest start: (f) end-2 reads 2.73 m/s against 2.86
(MEASURED), inside the spread between starts (2.86 to 4.11); runs repeat to the decimal (trace 2
l.32), so this is trajectory sensitivity. Kill on the absurd end, a stall ((e) face-1, 0.28 m/s,
MEASURED), and report medians against stock's, kill line 4's "stock's deepest" included.

**F4. The cut is exact only on planar ground, and its test says otherwise.** The heightmap is
0.366 m a sample (DERIVED, 1500 m / 4096), so a 0.5 or 0.8 m edge spans two or three triangles. A
change of slope Δs under an edge of length L leaves the hull Δs·L/4 under the ground: 5, 12.5 and
20 mm at 0.21, 0.5 and 0.8 m for Δs of 10 % (DERIVED), the last at Avian's default 0.02 m contact
tolerance (READ fork `narrow_phase/mod.rs` l.191), which kill line 3 reads. The test
`the_part_above_the_ground_is_what_the_ground_leaves` claims the part and its complement fill the
block "for any corner depths": false where depth is not affine (two opposite corners of one face
under: the hulls overlap). **Fix:** state the bound as a `Resolution` beside `Block::above`; the
test claims the complement for affine depths and "no kept corner under" for all; kill line 3 reads
depth from the body's first terrain contact, not its corners.

**F5. Section 3 misses readers and one outcome.** Whole-block readers on the law side, outside the
table: `bounded.rs` l.362 (`shapes: &owner.kind.layout.blocks`: the bound would price a footed cell
on its whole block), `breakage.rs` l.1161, l.1272, l.1354, l.1760, l.1847, l.2020, l.2273 and
`net/ram/structure.rs` l.175; each needs "the part" or "the whole, because". `felling::supports`
(l.24), listed as "only `Buried` is ground", would leave a felled construction standing on its
feet: it reads the sited ground joints. `Layout::admits` takes `baked + chunks` on every site, so
an entry can name a foot the replica's site did not build: state the outcome (a bug that panics
naming construction and chunk) and its invariant (siting, hull acceptance included, is a pure
function of asset, pose and heightmap in fixed-order arithmetic); `loose_groups`' "no float
enters" is restated. A level kind is footed too (foundation at −0.45 m, READ): report what moves.

| | defect, and what shows it | fix |
|---|---|---|
| F6, commit 1 | not behaviour-free for tests: `spawn_piece` (`#[cfg(test)]`, `breakage.rs` l.2700) builds `Live::new(kind).group(..)` on a pristine state with anchors closed, five uses (`breakage/tests.rs` l.708, 766, 1764, 2519, 4337), and the constructor list omits it. `a_split_carries_every_standing_chunk` reaches its state only past the constructor the first assert guards | the helper parts its group first; keep the second assert, drop its test or say how it builds the state |
| F7, commit 2 | the row for the three paying-body guards names no mutant and leaves the new bound to the builder; the other rows name both | state which of "exactly within the remainder's bound" and "no more than the pair lost" gain the one-relax overdraw term, and the mutant each kills |
| F8, commit 3 | `Block::above` lands with a test as its only caller: `dead_code` in the lib target under `clippy --all-targets -D warnings` (`Block` is `pub(crate)`, `fracture.rs` l.383) | move it to commit 4; take section 3's cost readings here, before commit 4 |

## 3. Cost over the 717 placements (107,820 chunks, 345,047 joints, DERIVED from the assets and `level.json`)

| cost at spawn | today | as designed |
|---|---|---|
| rest solves | at most 82: every fir shares its kind's (no fir chunk is held, MEASURED census; `Live::sited` l.586) | up to 717: nearly every fir is footed (4.6 straddlers a fir, DERIVED), so 635 more solves of 37 chunks and 132 joints: +28 % in chunks solved (23,495 on at most 84,325, DERIVED), less in time if the factor is superlinear (ASSUMED) |
| hulls built | 5,741, once a kind (DERIVED) | 11,095 more, a part each at siting (DERIVED: 2,920 + 7,649 + 149 + 377), with two colliders and a mass integral: × 2.9 |
| corner reads | 107,820 `height_at` calls | 862,560 (DERIVED; eight corners a chunk ASSUMED) |
| seconds | `Unknown` | `Unknown`: main holds no timing of `Assessment::at_rest` or `Hulls::new`; one timed spawn at commit 3 settles it |
| memory, each peer | `Joints` facts shared by every site (`Built::buried`, `bound.rs` l.122) | about 0.1 GB new: own facts 345,047 × 136 B = 47 MB (DERIVED; `Face` 48 B, a bond's facts 88 B, READ field types); fir structures 14 MB, hull tables 16 MB, cut parts 27 MB (DERIVED from ASSUMED sizes: `Chunk` 210 B, `Joint` 112 B, a table entry 150 B, a hull 1.2 kB); 635 fir rest states, unsized |

**A cheaper honest shape exists**, in three parts. (a) F1: an anchored chunk gains no joint, so a
fir's graph, facts and wire indices stay its kind's. (b) An overlay in place of clones: the site
holds a class a chunk (0.1 MB in all) and, for footed chunks only, the part, its hulls and its
foot; `Built`, `Joints` and `Hulls` stay shared: about 33 MB (DERIVED, 11,095 × 3 kB ASSUMED).
(c) The ground line at the terrain contact's tolerance instead of `ON_PLANE`, whose job is plane
membership of baked faces: a corner under by less than the depth the contact forgives, as kill line
3 does, is on the ground. At 0.02 m about nine fir straddlers in ten class `Clear` (DERIVED from
p90 0.022 m) and a fir with none keeps its kind's rest state: no player perceives an 8 mm cut.

## 4. Doctrine

Breaks: F1 (one hold priced twice, beside the asset's attachment data), F3 (an earlier run as a
target, where AGENTS.md holds it a reference), 3(c) (`ON_PLANE` in a second job), F5 (a wire case
with no outcome). Clean: one path with its deletions named, siting at spawn from data (ADR-0014),
the fail-fast asserts (ADR-0011), no new switch, seam and schedule unchanged.
