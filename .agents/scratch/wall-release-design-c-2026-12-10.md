# Wall release, design C: a wedged block crushes (2026-12-10)

Subject: the game's environment destruction model, game state only: how a masonry wall's cells come free
under a ram, and how the freed blocks then move. A paper design: nothing built or run. Code and data read
at `707f79232`. Labels: MEASURED (a named record), DERIVED (inputs named), READ (code, data or another
lane's file), ASSUMED. The seed tank (57.0 t, READ), the house and the Brick row are fixtures, never the
spec. "The 11-21 design" is `strength-limited-contact-design-2026-11-21.md`. The per-solve trace
(`wall-release-trace-2026-12-10.md`) did not exist when this was written; section 4 says what it must show.

## 1. The mechanism

Today a pressed wall cell has two ways to give. It shears out through open air behind it, or it "sheds":
its glue lets go sideways and it is made a loose block where it stands, though the tank still presses it
against the wall ahead. The solver must then squeeze a rigid block out from between a 57 t hull and
standing wall in one step, and it leaves like a pip. This design deletes the shed. A cell with no open air
behind it stays part of the wall and passes the tank's push into the wall, up to what brick bears. Brick
fails in compression at a known pressure and takes a known work to break up. When the tank has paid that
work, and the push that shoves the rubble out of its path, the cell is rubble: the server drops it and the
client draws it. So a cell becomes a loose body only when its way out leads to open air, and standing wall
squeezed through a loose block gives at its crushing work, where today it absorbs up to 262 kJ in a step.

## 2. The laws

Each reads the pressed block (one body's connected pressed cells on one construction, as built), its
material row and the body's motion there. None reads what the body is or its mass (ADR-0041).

| Law | Base truth | Form, units | Numbers |
|---|---|---|---|
| **Bearing** | No section of a material carries more than its compressive strength | `F_c = σ_c · A` N; `A` m², the pressed cells' volume over their extent along the push (their mean section across it) | `σ_c`: the row's `bulk.blast.compressive_strength`; Brick 36.5 MPa (READ; the row labels it Measured, a brick unit's) |
| **Crushing work** | Matter fails once it holds its strain energy at that stress; broken, it must be brought to the body's speed before the body passes | `W_c = g_c · V + m · v²` J; `g_c = σ_c² / 2E` J/m³; `V` m³ the cells' pools (`State::pool`, what a shot has not already taken); `m` kg their mass over the same share; `v` m/s the body's speed at the block at the step's start | `E`: the row's `youngs_modulus`, Brick 8.6 GPa (READ). `g_c` Brick 77.5 kJ/m³ (DERIVED). `m·v²`: momentum `m·v` taken from a body closing at `v` (DERIVED; half becomes the rubble's motion, half is lost). `v` once a step is a `Resolution`, the belt's reading today |
| **Which way** | A block gives by its weakest way; a brittle bond and a crushed cell both hold a force until a work is done | Every open way bounds the block at once: its points return the least `F · dt` and do the least `W` left, and it parts by the way whose work is reached | No number. As built across pushes (`Bounds::group`, `Bounds::budget`, `settle`); new inside a push, where the force-first choice goes |
| **What is left** | A sheared plug is whole blocks with open air behind; crushed matter is rubble with no bond | Shear-out: as built. Crush: the pressed cells' pools are spent (`fracture::wear`, `Fate::Dust`); what they alone held up falls at rest (`loose_groups`, as built) | None |
| **The soil** | Soil holds what stands in it, and nothing leaves through the ground | A chunk with corners both sides of the ground is footed: no plug holds it, it grounds its group, and pressed it gives by crushing alone | The site's ground under each corner (`HeightGrid::height_at`), once at spawn |

- `g_c` is a `StandIn`, DERIVED from two row facts: the least work that brings the matter to failure, and
  `½ρv²` where a rigid hit's stress wave reaches `σ_c`, at 9.2 m/s for Brick (DERIVED). It stands in for
  the work under the whole compression curve, which a sourced test to complete softening settles as a row
  fact. ASSUMED, recalled and not read: Lourenço's crush band energy gives 73 to 98 kJ/m³.
- The row's 36.5 MPa is a brick's. A cell is brick and mortar, whose prism strength is 12.3 MPa (DERIVED
  inside the row's modulus note); there `g_c` is 8.7 kJ/m³ and nearly every rammed cell crushes before it
  shears. Which strength a cell crushes at is a fact to source before the build, never tuned (risk 1).
- The work is volumetric, so a wall crushes for one force and one work however it is cut; a work per crush
  band, dearer the finer the wall, is rejected. Work stays one scalar per cell (`Live::work`), as built.
- Fixture readings, Brick at 6.5 m/s (DERIVED from the mean wall chunk masses 145.5 and 343.4 kg, MEASURED
  in the coarse-chunks look, and the row's 1845 kg/m³, READ):

| | 0.5 m cell | 0.8 m cell |
|---|---|---|
| volume; crushing `g_c·V`; shoving `m·v²`; total | 0.079 m³; 6.1 kJ; 6.1 kJ; 12.3 kJ | 0.186 m³; 14.4 kJ; 14.5 kJ; 28.9 kJ |
| the hull's loss a cell (`W / v` over 57.0 t) | 1.9 kN·s, 0.033 m/s | 4.4 kN·s, 0.078 m/s |
| `F_c` pressed along the wall; over a step | 5.8 MN; 180 kN·s (never binds at speed) | 8.5 MN; 265 kN·s |
| slowest hull that crushes one cell from its own motion | 0.46 m/s | 0.71 m/s |

Along a wall, a hull front 1.5 m tall (ASSUMED, the 11-21 design's patch) crushes 0.47 m³ and 873 kg a
metre: 74 kJ at 6.5 m/s, a mean 74 kN against a drive of 503 kN (ASSUMED there). Coasting, it leaves 6 m
of wall at 5.3 m/s from 6.5, and loses 2.5 m/s over 12 m from 10 (DERIVED; that design's range is 1 to 4).

## 3. Where it lives

- `construction::fracture::bound`: `Way::Crush` and its price, O(pressed cells), no walk. The belts' choice
  (`give_to_belt`) stays, over shear-out and crush. **Deleted:** `Way::Shed`, `Standing::{shed, least_side,
  sides}`, `SAME_SIDE`, `Scratch::{least, sides}`, `holding`'s `push` arm with its `κ = 1` `StandIn`, and
  `give_along`'s force-first choice.
- `construction::fracture`: `Material::of` derives `g_c`. `Chunk::buried: bool` becomes an enum, `Clear`,
  `Footed` or `Buried`, which `loose_groups` and the walk read.
- `construction::breakage::bounded`: `bound_contacts` hands each push one group at the least force of its
  open ways and each block one budget at the least work left; a crush price reads its owner's state and the
  step's immutable inputs, so it stays in the per-unit tasks. `settle` returns the cells that leave and the
  cells that crush. `release` wears the crushed, records them in owner order as it does cuts, queues the
  owner for the support check, and departs only shear-out plugs and what fell.
- `construction::breakage`: `Site` classes each chunk by its corners, in place of `covers(centroid)`. The
  record gains one cause, `Event::Crush(chunk, push)`, the body's velocity at the block quantised; a replica
  applies it as dust, and `PROTOCOL_REV` bumps. Client, `construction::view`: throws the cell's rubble and
  dust along the push at the presentation cursor, and writes nothing to the shared world (ADR-0037).
- **The seam is unchanged:** `avian_ext::reaction_bound` deals, accounts and limits as built. No fork line,
  no new seam, no `upstream/` draft: the game diverges from Avian's rigid contact there alone.
- **Schedule, unchanged:** narrow phase; `bound_contacts` (`PhysicsStepSystems::Solver`, after
  `PrepareSolverBodies` and the belts, before `PrepareContactConstraints`); six substeps, `deal` before each
  warm start, `limit` in each normal solve, `account` after each; `release` in `FixedPostUpdate`'s `LawSet`,
  before `apply_deposits`. Nothing new runs inside a substep.
- A loose piece gets no crushing law: "rubble is rubble" stays (K2). The 11-21 design's "As built" is
  rewritten; `bounded.rs`'s `Resolution` paragraph and F22's item 2 follow.

## 4. The launch

**Assumed in-step mechanism.** A block made at rest between the hull and standing cells takes, in its first
solve, a hull impulse 4.2 to 11.6 times the momentum it leaves with, because standing cells answer on its
far side (MEASURED, release probe: the eight first blocks over the ceiling). The excess is the unbalanced
part of those opposing impulses, turned by oblique contacts: in `trace.txt`, end-0 at 32 Hz, a standing face
ahead and below with normal (-0.43, +0.79, -0.44) returns 42.2 kN·s against the hull's largest point of
34.0 kN·s (READ). In the six full-speed 0.5 m starts the hull and standing pairs absorb 2.2 to 6.2 times the
work that would crush the block itself (DERIVED: `table.txt` over `g_c · V`). Which pass leaves the residue
(warm start, biased solve, relax, the limiter's cut) does not matter to the design, which removes both jaws:

1. **No body is made with standing matter in its way.** A plug freed by shear-out has open air behind it
   along its push. The blocks that launched had standing cells ahead, above and at the sides (MEASURED), so
   they were not such plugs: ASSUMED products of the shed, as are the 118 kg second-generation blocks the
   hull never touched (9.6 to 14.0 m/s, MEASURED); P1 reads their way. Here those cells crush, under the
   hull or under another block, and no body exists to squeeze.
2. **The anvil gives.** Standing cells pressed by a loose block are bounded by their crushing work, 6.1 kJ a
   0.5 m cell for a block at rest. It is the only cover for a block already loose, and for a plug lifted
   clear with wall still ahead of it along the hull's travel; the squeeze is bounded, not removed (P2).
3. **Free plugs are shoved.** All twelve face-on first blocks of the 0.5 m bake at 32 Hz, ASSUMED plugs,
   left at 0.29 to 0.76 of the ceiling (MEASURED, `table.txt`); the overlap they are born with, up to
   0.11 m, asks 0.81 m/s past the hull (DERIVED there).

**If the trace finds another mechanism.** The overlap alone is ruled out by its size (0.8 to 2.0 m/s asked,
7.5 to 12.0 m/s seen, MEASURED). If a bounded far-side point keeps pushing a parting block (the seam's deal
or cut), generation one is still removed, but any block shoved onto bounded cells can launch: the seam is
fixed first, on its own, and this design is not sufficient. **The kill reading:** the excess arrives with no
far-side contact carrying a comparable impulse (the hull alone: its push-out, restitution, or two of its
own colliders), or P1 finds blocks over the ceiling that sheared out with open air behind them along the
hull's travel. A free plug then launches too, and crushing wedged cells removes nothing.

## 5. The breach rate

- At speed a pressed block is spent in the step that first sees it: it needs 1.9 kN·s of the hull and `F_c`
  allows 180 (DERIVED). A crushed cell leaves no body in the hull's overlap to set it back: today the hull
  covers 0.118 then 0.016 m in its first steps, where its speed covers 0.199 and 0.171 m (MEASURED).
- The front then moves with the hull's face: a new generation is met every pitch of travel, 77 ms or 2.5
  steps at 6.5 m/s and 0.5 m (DERIVED). The step decides only when a touch is first seen, up to `v · dt`
  deep (0.20 m at 32 Hz, 0.05 m at 128 Hz); the work is the same whenever it is seen, since the work bound
  holds no `dt`, as built. At a crawl the force bound decides, and a force has no step.
- That holds while `v · dt` is under the pitch: to 16 m/s at 0.5 m and 25.6 m/s at 0.8 m (DERIVED). The
  shipped 0.21 m bake reaches it at 6.7 m/s, so the claim is the coarse bakes' only. The measure is the
  hull's travel and speed through the wall, not cells freed, which also count what fell (K4).
- F22's items: 1, the work bound holds no hull at speed, as built; 2, section 4; 3, every cell the hull
  presses shears out or crushes, so no hole is narrower than the hull; 4, neither bound holds a rate; 5,
  crushed cells make no pieces to pack, and a piece packed against standing wall crushes it.

## 6. The wall's foot

- Fact: the soil holds a chunk by its centroid alone. At 0.5 m a chunk it does not hold reaches a median
  0.20 m, at most 0.72 m, under the ground and is freed there (MEASURED); the terrain then pushes it out.
- Law: a chunk with corners on both sides of the ground is `Footed`. The shear-out walk ends at it, as at
  buried matter today; it grounds its group, so no shot, crack or lost support makes it a body; pressed, its
  one way is to crush. `Buried` is a chunk wholly under: unpressed, as today. `Clear` matter never reaches
  the ground. So nothing is ever born with a corner under the ground.
- Count, house_1's 74 placements (MEASURED census; shares DERIVED): 3076 of 14,874 chunks straddle at 0.5 m
  (21 %) and 1957 of 7400 at 0.8 m (26 %). Of them 1702 and 1414 are not held today and are freed inside
  the ground; the other 1374 and 543 are buried by centroid and rigid. Both kinds become crushable stubs.
- A foot row holds a creeping tank at `F_c`, which climbs it or bumps it; at speed the belts crush it.
  Crushed, it no longer holds the wall above, which falls as bodies. The firs' 2920 straddling chunks become
  footed too: a stem's foot crushes or stands, and no longer leaves the ground with the stem (risk 4).

## 7. Cost

- **Pricing falls.** A unit prices one plug walk, where today it prices one for the shear-out and one more
  for each open side: four sides for a box cell pushed along an axis (READ, `sides`), so up to four of five
  walks go (DERIVED ceiling; `holding`'s early exit already cuts dear sides short; not measured). Hosted,
  pricing was 2.83 to 2.92 of 34.9 to 35.6 CPU ms a junction tick, before force-first pricing, and 13.8 to
  14.5 ms of the hall's 48 ms spike, nearly all in the plug walk (MEASURED, hosted profile of 2026-12-01).
- **Bodies fall.** A crushed cell is never a body: no collider, replicated pose, pair, solver row or freeze.
  Hosted capacity is 531 to 611 awake pieces at budget (DERIVED in F22, shipped bake): 51 to 59 µs of tick a
  piece. One ram of a house at 0.5 m leaves 106 pieces awake at 7 s (MEASURED, coarse-chunks look): about
  `s` × 5.4 to 6.2 ms of tick if a share `s` of its freed cells crush (DERIVED; ASSUMED proportional). P1
  measures `s`. End-on the bound frees 52 to 109 cells in the first second (MEASURED).
- **The seam does not grow:** one group a push and one budget a block, as today. **Added:** the crush
  price's sums, a few more priced cells at the foot, and one record entry a crushed cell, where a plug costs
  one `Separate` per boundary joint and a replicated body.
- So a collapse gets cheaper, by the walks and by `s`; the standing law's own bill (34 to 35 % of the hall's
  spike, MEASURED) does not move.

## 8. Tests

1. `a_pressed_block_with_no_way_out_is_crushed_where_it_stands`: a wall pressed along its length by a body
   that pays the work turns its pressed cells to dust, spawns no body from them, and drops what they alone
   held up at rest. Mutant: the pressed cells depart as fragments. The release relies on it.
2. `a_block_with_open_air_behind_leaves_whole`: the same wall pressed through its thickness departs its plug
   and crushes nothing. Mutant: crush wherever it is open. "A ram shoves" relies on it.
3. `crushing_costs_the_same_however_the_wall_is_cut`: one pressed volume at two cuts has one `F_c` and one
   `W_c`. Mutant: a work per cell or per band. The pitch decision relies on it.
4. `a_body_pays_the_momentum_of_what_it_crushes`: a body crushing a wedged block of mass `m` at `v` loses
   `m · v` more than the crushing work alone takes, prices read from the rows. Mutants: the term dropped;
   the speed read along the slowest push. Section 10's mass account relies on it.
5. `the_soil_holds_every_chunk_it_reaches`, on a sloped site: no chunk with a corner under the ground is in
   a plug, a loose group or a departure, by contact, shot or lost support, and a pressed footed cell gives
   by crushing alone. Mutant: the centroid rule. The foot relies on it.
6. On the shipped plugin (`net::ram`), `no_fresh_piece_outruns_an_elastic_hit`: in the step after its birth
   a piece's energy speed is at most twice the speed of the fastest body touching it, the elastic ceiling,
   DERIVED from conservation and not from a run. Mutant: the shed's release restored. Play relies on it.

## 9. Probes and kill lines

- **P0, the per-solve trace** (running): section 4's readings.
- **P1, a way census, no law changed:** the release probe's starts with `BlockRow::way` and each freed
  cell's way logged: the way of every first block and of every fresh fragment over the ceiling, and the
  share of bound-freed cells by way, which is `s`.
- **P2, the arm, on a lane:** the same starts, three rates, three bakes. Pieces over the ceiling in any
  step; the hull's rise in its first 8 steps (0.43 to 1.03 m/s today at 0.5 m, MEASURED); hull travel
  against speed × step; kg crushed against kg fallen; speed lost along a wall; from rest, a face gives and
  an end holds until bumped. **P3:** the foot census again, firs included: departures with a corner under
  the ground. **P4, hosted:** junction and house drives: pricing CPU, awake pieces, late ticks.

Kill lines; each stops the design with no fix round:
- **K1:** section 4's kill reading, from P0 or P1.
- **K2:** in P2 a piece still passes the ceiling: a block already loose when squeezed, or a plug lifted with
  wall ahead. The law must then reach loose pieces inside the solve, a larger design.
- **K3:** a wall met along its length stops the hull above 1 m/s, or takes no speed from it.
- **K4:** the hull's first-second travel through the wall differs between 32 and 128 Hz by over 0.20 m.
- **K5:** no sourced crushing work leaves a free single leaf to shear out before it crushes: one scalar of
  work is then the wrong form, and work must be kept per way.
- **K6:** a hosted drive in P4 gets dearer.

## 10. Risks, and what Yan would see

**What Yan would be approving, plainly.**
- Matter that fails by crushing leaves the server whole: its mass, its volume, its cover and its support. A
  shot's dust does that today a cell at a time; a ram would do it by the tonne, about 5.2 t for 6 m of wall
  rammed along its length (DERIVED).
- **Mass:** the rammer pays for it first, the crushing work and the rubble's momentum, so the tank slows as
  if it had shoved it; after that the server's world holds neither. Each construction counts its crushed
  kilograms in `server_stats`, so the loss is read, not hidden.
- **Support and heap:** a tank never rides on crushed rubble and no shell meets it. The belts read soil
  where the cell stood (and get traction there, where a loose piece gives none: READ, the 11-21 design).
  The server's heap holds only what sheared out or fell, smaller by the crushed share, which nobody has
  measured; the client draws crushed rubble as a low scatter, never a mound a tank should climb.
- **A stand-in:** `Fate::Dust` here stands in for a law the game does not have, crushed matter as a granular
  heap with volume and bearing, and is labelled so. It is not the size floor the brick account deleted: no
  size is read, and every pitch crushes at one price a cubic metre.

**In play.** Along a wall the tank eats it: cells burst into client rubble at its nose, up to a cell ahead
of it, the wall above sags and falls on the deck, and a coasting tank loses about 0.2 m/s a metre (DERIVED).
Through a wall's face, blocks are still punched out and shoved at about the tank's speed. Foot rows and
stubs crush under the tracks or hold a creeping tank. Nothing squirts.

**At 0.8 m.** A crush removes 343 kg and 0.19 m³ at once, up to 0.8 m ahead of the nose, and the client
effect has more to hide. 26 % of chunks are footed against 21 %: the foot row is a third of a 2.5 m wall
(ASSUMED height) and a curb of 0.4 m or more to a creeping tank. The step binds the breach even less. The
laws and their prices a cubic metre do not change.

**Risks.**
1. **The crushing work decides the look.** Crush and shear-out compete on one scalar of work. A free 0.5 m
   leaf shears out at about 2 kJ (DERIVED from the as-built clamp friction under an ASSUMED 2 m of wall)
   against 6.1 kJ to crush: a factor of 3 at the row's strength, none at the prism's. A slow push that
   slides a plug may also crush it on the sliding's work.
2. **Both halves lost once, apart** (READ, the 11-21 design): a crush price that kept the body was a hold,
   99 % of it pushes into the ground; freed cells turned to dust were a rule on one kind of contact. Here
   dust is the product of a priced way open to any body. Pushes into the ground still meet `F_c`, and a tank
   dropping onto a stub crushes it from about 0.5 m/s (DERIVED, one cell).
3. **Loose pieces still squeeze** against the hull, the ground and each other (K2).
4. **Trees and timber.** A fir's foot no longer leaves the ground. Wood densifies, so the brittle `g_c`
   under-prices its crushing until its row states the work.
5. **The standing law** sees footed chunks as fixed where it saw ground joints, so its loads move. **Work is
   never forgotten** (as built), so a jostled cell now ends as dust, not as a block.
6. **The client effect is on the critical path:** without it a crushed cell just vanishes.
