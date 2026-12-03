# Loose-piece strength: the second mind's review (2026-12-03)

Subject: the game's building-destruction model, game state only (building cells, bonds, loose
pieces as rigid bodies, a tank's hull and belts as contacting bodies). Nothing was built or run
for this review. It reads the design, the diagnosis, the earlier design's review and counts, and
the code on `main`.

**Labels.** MEASURED names the file a number was read from. DERIVED shows its inputs. CLAIMED is
recalled and unread. ASSUMED is an input I chose.

| tag | file |
|---|---|
| DESIGN | `.agents/scratch/loose-piece-strength-design-2026-12-03.md` |
| DIAG | `.agents/scratch/tank-held-by-rubble-2026-12-03.md` |
| LB-D | `.agents/scratch/landing-bearing-design-2026-12-02.md` |
| LB-C | `.agents/scratch/landing-bearing-counts-2026-12-02.md` |
| CAP | `.agents/scratch/capacity-rerun-2026-12-02.md` |
| MORTAR | `.agents/scratch/brick-seam-one-mortar-report.md` on branch `lane/agent-a1bdeb94ea0878529` |
| TC | `.agents/docs/design/track-model/track-contact.md` |
| ROW | `assets/materials/materials.ron`, the `"Brick"` row |
| GT | `assets/terrain/ground_types.ron` |

## Verdict

**Build the counts, changed. Do not build the removing arm (K2) or the slice yet.**

The truth the design names is real: a loose cell has no strength, and a strength law from the
material row is the right kind of answer. Four things around it are not ready.

1. The tank is freed by the matter that leaves, not by the law. Worked through, the law has no
   resting point on a heap: the pieces under the belts fail as the pieces under the belly do, so
   the tank comes down to the ground or to single flat cells. The count that guards this (K3) is
   an average the measurer can always bring under its line.
2. A known limit of the belts was never weighed. Against loose pieces the belts give no support
   until a piece pushes past their rest face, 0.173 m above where they start to bear on ground.
   That travel, over a third of the belt, is the 198 kN DIAG says the belts lack.
3. The first slice quietly contains the change the landing-bearing counts sent back: every awake
   group's joints judged every step under the solver's resting forces.
4. The judge as written fails a block that is squeezed in line off-centre, which the design says
   holds at any load. The seam law's verdict is "cracked and still bearing"; the design reads it
   as "gone".

Changed counts are at the end. In short: a baseline on the owner's mortar row and one belt arm
first (existing instrument, no judge); then K1's record widened to every loaded piece and read
under the belts before the belly; K3 made local. If the belt arm frees the tank, or the judge
leaves nothing standing under the belts, the design steps back before any arm is built: in the
first case to the belt channel, in the second to the fill carrier.

## Findings, by weight

### 1. The law has no resting point on a heap, and K3 cannot see it

**Design says.** Propped blocks go to dust "and the tank drops, up to one block's thickness at a
time, until its tracks carry it again". The settle that frees a held tank removes 5–11 cm of bed
(W11). K3 passes at 0–0.12 m of missing bed over "the plan area the hull swept".

**Arithmetic says.**
- *The belts load pieces past the same strength.* A tank carried by its belts on pieces puts
  42.7 kN on each 0.55 m of belt (DERIVED: 559.2 kN, MEASURED DIAG, over 2 × 3.60 m of belt, the
  track length GT's sandy-loam label states, in 0.55 m lengths; ASSUMED even sharing). A flat hall
  cell fails at `P × e` over 3.95 kN·m (DESIGN W1), so at 42.7 kN it fails with a lever over
  9.3 cm (DERIVED). A propped piece in a heap has that lever. So "until its tracks carry it" means
  until the belts stand on ground or on flat cells bedded on ground.
- *The design's own argument against splitting applies to dust.* Section 3.5: "a rigid belly rests
  on a handful of points whatever the pieces' size … so every generation under the same load fails
  again". The next layer of supports is under the same load.
- *Every overloaded piece in a load path fails in the same step.* Hull, A, B, C, ground: each
  carries the same force, and the commit dusts A, B and C together, where losing A alone would
  unload B and C. The heap under the belly stands 0.76–0.87 m high (DERIVED: the brief's
  half-metre clearance plus the hull's rise of 0.26–0.37 m, from DIAG's clearance trace of
  0.24–0.35 m against −0.018 m on the flat), so paths are two or three pieces deep.
- *K3 is a dilution ratio.* A dusted flat cell leaves out 0.25 m × 1.27 = 0.32 m of bed over its
  own face (DERIVED, DESIGN W10). So K3 under 0.12 m means only "dusted faces cover under 38 % of
  the swept plan", and under 0.25 m "under 79 %" (DERIVED: 0.12 / 0.3175, 0.25 / 0.3175). The
  swept plan is whatever the measurer sweeps. W11 reaches 5–11 cm by spreading the belly's 7 m²
  over the hull's 23 m².
- *One dusted cell is already past the design's own line.* Its 0.117 m³ of fill (W10), standing
  free at 37° (the design's CLAIMED 35–40°), is a mound 0.40 m high and 1.06 m across (DERIVED:
  `r = (3V / (π tan θ))^(1/3)`). The design's line for honesty is "thinner than the pieces lying
  beside it", 0.25 m.
- *The design's own body count spans its whole K3 scale.* 30–130 cells a crossing (section 1,
  ASSUMED there) × 0.117 m³ over a lane of 3.7 m × 10.4 m (ASSUMED width, the design's 23 m² plan;
  length DERIVED from DIAG, first contact at 11.6 m, turn at 22 m) is 0.09–0.40 m: go, owner's
  eye and no-go.

**Consequence.** The player sees a tank drive through a heap at ground level, the pieces it
presses vanishing, and a lane cut to one flat layer. "Crushes and sinks" is true; "until its
tracks carry it" hides that it sinks to the ground. Rubble as an obstacle is gone wherever a tank
has been once. K3 as written would pass this.

### 2. The belts' missing reach is the same size as the shortfall, and nobody measured it

**DIAG says.** The belts "do not touch the ground" and carry 13.8 % of the weight; the hull would
move if they carried 49 %, about 198 kN more, which "needs 6–20 cm" of settle. Its candidates
weigh belt grip, not belt support. DESIGN does not mention it.

**Code says.** A loose piece meets one run collider per side, built on the rest belt's outer face
and hung on the hull (`src/track/soft_run.rs`). Its law carries `stiffness × overlap`, zero at
zero overlap (`shared`: `rest: depth − sum`). The terrain channel starts one free travel lower, at
the droop envelope. TC, "The datum", names this as a limit (#354): "a tank carried on pieces alone
rides one free travel lower against them than on ground". Free travel is 0.173 m (DERIVED:
`g / (2πf)²` at the tank file's 1.2 Hz).

**Arithmetic says.** The whole running gear over that travel is 3.24 MN/m × 0.173 m = 559 kN, the
tank's weight (DERIVED, DIAG's stiffness). The 198 kN the belts lack is that travel over 35 % of
the belt (DERIVED: 198 / 559.2). DIAG's own upper case "assumes a third of the belt bears on
pieces". The hull stands 0.26–0.37 m above ride height, past the travel, so the belts would still
hang clear of bare ground; the reach matters through the pieces under them (14.8 bodies bear on
the runs already, MEASURED DIAG).

**Not a fix yet.** TC records that a datum at the droop envelope "measured worse" on 2026-11-14
(heave 14.9 to 24.1 m/s², creep crossings 5/12 to 2/12, a wake lost), with causes never isolated,
and that the collision-margin build waits on the owner. Its effect on a belly hold was not among
the measures.

**Consequence.** Before a law that takes matter out of the world, the hold may be a documented
limit of something that exists. It is three runs on the existing instrument (count K0b).

### 3. Slice 1 carries the landing-bearing design's rejected part

**Design says.** `landings` stops dropping groups that took no blow: "a loaded group is read
whether or not it was struck … for joints as well as sections". The per-point press becomes
per-pair "for joints and sections alike". Also: "A press pays no fracture work … The energy
account stays the blow's."

**Code says.** `crumble` pays each crack from the landing's energy and stops at the first it
cannot pay; a seam's crack work is above zero; a step with no blow has zero energy
(`src/debris/crumble.rs`: `crumble`, `crack_work`, `touches`). Partings (lift, tip, slide) cost
nothing and commit.

**So one of two things is true, and the design does not say which.**
- Joints stay on the blow's account. Then under a press no bond can crack, "for joints" means
  free partings only, and a two-cell piece under the belly loses whole cells through their middle
  sections at no cost while the joint between them, the same brickwork over the same area, cannot
  crack without a blow.
- Or joints are free under a press too. That is LB-D's Part B. Its review: "cracks that today wait
  for a landing's energy become free". Its count C3 was a no-go at 442–518 joints failing in a
  shell just released, 149–208 of them lift partings, which cost nothing (MEASURED, LB-C; that
  count used the seat's presses, the nearest measurement there is). Resting shells with every
  joint whole read 729–1,921 joints over strength under today's press reading (MEASURED, LB-C, C1
  line 2, "Today"). Per-pair sums do not help: a shell on the ground is one pair per bearing
  chunk, and it bears on two to six (LB-D).

Either way an awake multi-chunk group gets a full landing pass every loaded step. LB-D prices a
pass that cracks nothing at 1.0 M scalar operations for a shell (DERIVED there), 1–2 ms at the
design's own 1–2 ns each, per awake shell per tick.

**The same law on a shell's own bearing chunks.** A 21 t shell on two to six chunks (LB-D) puts
34–103 kN on each (DERIVED: 206 kN / 6, / 2). Read through `Hold::carried`, those chunks' sections
fail, the chunk is dust, the shell drops onto the next few, and it repeats while the shell is
awake. That is "a felled hall would mostly vanish", arriving by the press and not the blow.

**Consequence.** The hold was on single chunks: "one-chunk pieces carry 100.0 % of the belly load"
(MEASURED, DIAG). The smallest slice judges single-chunk pieces only and leaves `landings`, the
blow gate and the per-point press of multi-chunk groups exactly as they are. Anything wider needs
its own count on resting shells first.

### 4. The judge fails what the design says holds

**Design says.** "A block lying flat with the load passing straight down through it is squeezed,
not bent, and it holds" (3.7 MN bedded, W7). Its first test invariant: "a piece loaded in line
fails at no load". The stress is "the joint law's … at the section's rim".

**Code says.** `Edge::stress` is the peak of an affine field: `axial / area + gradient · r` over
the rim's corners (`src/construction/fracture/bondsolve.rs`). An off-centre squeeze reads tension
at the far rim once its line leaves the middle third.

**Arithmetic says.** Flat hall cell, horizontal middle section: A = 0.3025 m², Z = 0.55³ / 6 =
0.0277 m³. 255 kN straight down, 0.20 m off-centre, in line with its support: −843 + 1,839 =
+996 kPa at the far rim, over 690 kPa (DERIVED). It fails. At 255 kN only lines within
`|ex| + |ez| ≤ 0.167 m` hold, 18 % of the cell's plan (DERIVED: `Z (1/A + f/P)`; area 2 × 0.167²
over 0.3025). Below 42 kN no in-line position fails (DERIVED: corner, `f / (0.55/Z − 1/A)`). The
reading is also wrong physically for a squat block: the far side of a 0.25 m slab under a local
load is unloaded, not pulled.

**The deeper mismatch.** In the seam law a bond past its rim strength *cracks*: it loses cohesion
and goes on bearing as a rest. It *separates* only if the field then lifts, tips or slides it
(`Kernel::hold`, `JointStrength::of(.., push)`). The design maps "cracks" straight to "the cell is
gone". The faithful reuse has both stages: the section fails as a bond, and the cracked plane then
cannot carry the same wrench push-only. A bridged block fails both (no thrust, so it tips). A
squeezed block fails the first off-centre and passes the second, and holds. That needs no new
rule and makes the first invariant true.

**Consequence.** K1 cannot be computed until this is settled: it decides whether a stacked column
counts as held or failed, which is K1's whole question.

### 5. What the judge reads is not what the design lists

| DESIGN says | Code says | Consequence |
|---|---|---|
| Per pair, "the summed impulse and summed moment over the step" from `ContactTransfers::groups` | `groups` yields one view per solver constraint (a manifold), per point: `point`, `normal`, `impulse`, `closing_speed`, `effective_mass`. No pair sum and no moment is stored (`src/contact_transfer.rs`) | The reader forms both. Nothing need be added to the reading. `point` is midway between the two witnesses (TC), so a lever is off by half the overlap |
| "with the sums it already uses for seams" | Today: one press per point; blows summed per patch; only for groups with a blow | The per-pair press is new for every reader |
| Rate | One reading per physics step, 32 Hz, summed over six substeps (`src/sim_tick.rs`); an awake resting piece is in it, a sleeping one is not | A steady press on an awake piece is visible. Good |
| A press is a load | A press is `impulse / dt` with only the point's own struck share removed (`landings`) | A blow's far side is a press. A 215 kg cell landing at 5 m/s puts 1,075 N·s through what it lands on: 34 kN at this step length (DERIVED: × 32), 344 kN for a ten-cell panel. Halve the step and the force doubles: a `Resolution` number sets a load a strength law reads (LB-D's review, item 7, named the same) |
| "Blocks that fall from a collapsing wall still land whole" | The struck cell is not judged; the cells under it are, as pressed | The blow reading is partly on through its supports. K4 and K5 as written do not separate it |
| The split among redundant supports "is the solver's", acceptable because loads are 4–9 times capacity | LB-C: one pair's force moved tenfold between two drives (314 N to 3,055 N, MEASURED) | Fine for the most-loaded belly piece. Not for a slab on four props, where each wake may load a different cell past 29 kN: a pile can lose cells every time a passing tank wakes its island |
| "0.1–0.6 ms a tick (DERIVED from an operation count)" | The loop runs one task per group (`BatchingStrategy::fixed(1)`), an entity lookup per point, a map and vectors per group; W12 counts none of them | The figure is an arithmetic count with ASSUMED ns and ASSUMED piece counts, not the loop's |
| W3: the middle section reads "never under 0.5" of the peak moment | True for a span between end supports only. A load and props all in one half of the cell give the middle plane nothing | Minor at 255 kN (it fails once 6 % of the load crosses, DERIVED: 3.95 kN·m / 0.25 m); matters at 30–60 kN |
| Section moments "as `bondsolve::Patch::face` integrates" | `Patch::face` takes a `Joint` and checks against its baked area and centroid | New geometry: clip a hull by a plane, each half's mass, centre and inertia. Small, but not reuse |

### 6. The baseline is on the wrong row

**Design says.** Any count "must say which row it ran on"; K1 is computed on both.

**Arithmetic says.**
- Main's row has cohesion 0.165 MPa against tensile 0.69 MPa, a ratio of 0.24; MORTAR's source
  measured a mean of 2.0 (MEASURED there). On main a hall section shears at 22.7 kN at any lever
  (W3), so the judge is close to DIAG's `crush` arm at 20–30 kN, whose outcome is known. On the
  cement-lime row shear is 132 kN and the law is `P × e > 3.95 kN·m`: it turns on lever arms.
- The cement-lime row also moves friction: brick on brick 0.65 to 0.82, on a 0.5 row 0.57 to 0.64,
  on TrackSteel 0.62 to 0.70 (MEASURED, MORTAR). At DIAG's loads the belly would hold 305 kN where
  it held 264 kN (DERIVED: 0.64 × 476.5). The hold, and the heap's shape, were measured on a row
  the owner has replaced.

**Consequence.** Go lines bind on the cement-lime row. DIAG's three trajectories are re-run on it
first (count K0a).

### 7. Dust is reused with a new meaning, and the fill layer will have to undo it

**Design says.** Recorded "the way a block already is when rounds have used it up". The fill layer
"reads the dust entries this slice writes … the record already tells them apart by its wear
entries". No wire change, now or then.

**Code says.**
- `Fate::Dust`: "its pool was spent, or its piece crossed the play-area floor". The pool is the
  volume left to crush, and `Material::crush` is the energy that turns a cubic metre to dust
  (`src/construction/fracture.rs`). Today dust is matter a round paid to crush. The design's is a
  full pool removed for 1.4 J, where its own W8 puts powder at about 3.4 MJ a cell. One state, two
  prices.
- `Event::Wear` is written once per element, at its first wear, with no amount: "Later wear stays
  in the authority's pool" (`src/construction/breakage.rs`). The record cannot tell a full cell
  from a part-spent one, nor a pressed cell from one a round spent.

**Consequence.** When the fill layer comes it needs a cause the record does not carry, so the emit
site, the wire and the client's reading of this slice are rewritten. The client's ground mark is
thrown away by design ("the mark becomes the fill's drawing"). That is code written to be
revisited. Instead: give the press its own cause in the record now, with a deliberate
`PROTOCOL_REV` bump, and ship no ground mark.

### 8. The cost claim

**Design says.** "It does less work than before": 8.0–12.2 ms against 12.5 ms.

**What the numbers rest on.** Awake pieces at 0.5–0.9 of today's: ASSUMED. Judge time: an
operation count (finding 5). Kernel work for multi-chunk groups: "the forecast cannot price"
(finding 3). The 12.5 ms itself is `(mean − idle) / 2` over a hall tank and a house tank (CAP, E3);
if the hall tank was held as DIAG's was (not checked by either note), it is the cost of a tank
standing on a heap. A tank that crosses reaches more rubble and more standing stubs.

**Honest expectation.** Unknown sign. The only sure saving is the deleted bodies, which is the
deleted matter of finding 1. The design should say: this is a play fix; its cost is a count (K2),
not a merit. And "requirement 2" should not choose the representation: it is why matter leaves.

### 9. The other explanations: measured or argued?

| Candidate | How DIAG disposes of it | Standing |
|---|---|---|
| Belly friction | Arm `ph=0` crosses (MEASURED). To slide at the stop needs μ under 0.079 (DERIVED: (46.6 + 15.4 − 24.5) / 476.5, DIAG's forces) | Ruled out as a fix by arithmetic on measured forces. Sound. The cement-lime row raises it |
| Belt support against pieces (finding 2) | Not mentioned | Open. Same size as the shortfall |
| Belt grip | μ of 3.5 needed (DERIVED) | Ruled out at the stop by arithmetic. Sound |
| Rigid ground | "the block fails before the soil does" | Argument only, and wrong for the blocks this law keeps. A bedded cell holds 3.7 MN (W7) while the ground under 255 kN takes 843 kPa. By GT's own rows that is 45 mm of sinkage on dirt (DERIVED: 0.0534 mm/kPa, a secant taken at 110.9 kPa and stretched in a straight line) and 0.43 m on sandy loam (DERIVED: Bekker `kc` 5.27, `kφ` 1,515.04, `n` 0.7 from that row's label, plate 0.55 m; far outside any plate test's range); a flat cell sinks its own 0.25 m there at 175 kN. Which row lies under the hall is not identified (DIAG) |
| Cell size against clearance | "A 25 kg cell holds the same 29 kN" | Argument only. A flat hall cell is 0.25 m and one on edge 0.55 m against about 0.5 m of clearance, 0.33 m with finding 2's limit (DERIVED: 0.5 − 0.173). The house tank was never held, but the house has a seventh of the brick (DESIGN W14). "A rigid belly rests on a handful of points whatever the pieces' size" is MEASURED at one size |
| The approach | Arm `drive=2` never lands on its belly (MEASURED); called "the tank's data" | The hold is made in the climb. Not separated from grip (DIAG's own unknown) |
| Hull proxy shape | Not examined | One convex hull stands for the hull (`assets/tiger_1/tiger_1.tank.ron`). Its underside against the drawn hull was not compared |

Also: the 255 kN on one block is itself the rigid solver's. DESIGN section 2 says corners crush by
centimetres first; that crushing would bring the next blocks into bearing and spread the load. A
truthful belly rests on more than seven pieces, each under less.

### 10. One truth, or a rule in disguise?

- **The judge's form is general.** Nothing in it names a body or a size. Shear capacity does scale
  with the section (22.7 kN hall, 9.6 kN house on main; W3), as it should.
- **The switch is shaped by its side effect.** The same strength applies under a blow, and is left
  off because "a felled hall would mostly vanish". So a cell breaks under a slow load and not a
  fast one, by where the consequence is tolerable. That is the stand-in showing, and finding 5
  shows it leaks.
- **K2's go lines are tank outcomes** (belly time, legs crossed). Any rule that deletes what a
  tank presses passes them; the `crush` arm did.
- **The outcome is a masonry truth.** "Lumps and loose bricks that pack" does not describe a
  timber plate or board that fails in bending: it becomes two shorter pieces. Dust there is wrong
  in kind. The design leaves timber's seam unread.
- **The seam row for an unbroken cell.** The data already says it: `Material::seam` is the bulk
  row's, "mortar is no separate material" (ROW). 0.69 MPa is the modulus of rupture normal to the
  bed joints, the weak direction; a section across the bond is stronger (CLAIMED about twice, not
  read); the section parallel to the wall face has no baked seam of its kind. Within DIAG's stated
  factor of two. Acceptable.

### 11. Worked cases: does it separate what it claims to?

Flat hall cell: section 0.1375 m², `f Z` = 3.95 kN·m, shear 22.7 kN (main) or 132 kN (cement-lime)
(DESIGN W1, W3). Loads MEASURED, DIAG, unless marked.

| Case | Load | The design's formula gives | Believable? |
|---|---|---|---|
| Most-loaded belly piece, propped | 255 kN | Fails unless in line within 1.6 cm (W2) | Yes |
| Median belly piece, propped | 19 kN | Holds: mid-span moment 2.6 kN·m (DERIVED: 19 × 0.55 / 4) | Yes |
| The four other belly pieces once the top three are dust | about 119 kN each (DERIVED: 476.5 / 4) | Fail next step; the belly goes down a layer | The cascade of finding 1 |
| Same 255 kN, bedded flat, 0.20 m off-centre | 255 kN | Fails: +996 kPa at the far rim (finding 4) | No. The design says 3.7 MN |
| Cell under two others | 4.2 kN (DERIVED: 2 × 215 kg) | Skipped: under 8.8 kN (W16) | Yes |
| Cell under a fallen slab of N cells on three props | 0.56 N kN each (DERIVED: mean cell 170 kg) | Fails at mid-span past N = 52; a 21 t shell puts 34–103 kN on each bearing chunk | In kind, yes. As a whole cell lost each time, no (finding 3) |
| Cell under a carried belt, propped | 42.7 kN (DERIVED, finding 1) | Fails with a lever over 9.3 cm | The belts cannot stand on a heap |
| Same, bedded on ground | 42.7 kN | Holds if in line counts as held | Yes |
| Cell under a landing cell | 34 kN for one step (DERIVED, finding 5) | Fails if propped, on main's row or with a lever over 11 cm | A blow, read as a press |

So both absurd ends are reachable. Nearly everything a tank bears on in a heap fails, since the
weight would have to be shared evenly among at least 20 pieces to stay under 28.7 kN each
(DERIVED: 559.2 / 28.7 = 19.5; DIAG measured 7 bodies under the belly and 14.8 under the runs).
And nothing fails in a neatly stacked column, where the hold stays.

## The counts, corrected

All on `scripts/aws/drive/junction-and-house-rubble.json`, DIAG's three trajectories, on the
cement-lime row. No judge is built into the sim until K2′.

**K0a. Is the tank held on the owner's row?** (existing instrument; first)
- MORTAR's row on the instrument branch, the three trajectories, DIAG's readings.
- No go line. It replaces DIAG's loads as the baseline for every count below.

**K0b. Do the belts lack reach?** (one arm on the existing instrument; first, with K0a)
- The run reaches one free travel past its rest face against pieces, as TC's collision margin
  describes. An instrument arm, not a proposal.
- Belly time 0–5 s and both legs on all three: the hold is the belt channel's limit. The design
  steps back; loose-piece strength remains a truth to schedule on its own merit.
- Otherwise: ruled out by a measurement, and it is said so in the design.

**K1′. What would the judge fail?** (record only, one tool)
- Record: every loaded pair of every awake piece, every step of the whole drive (collapse
  included): summed force, summed moment, chunk, pose, and each point's closing speed.
- Judge offline with both stages of finding 4, and report the rim-stress-only reading beside it.
- **Read first, under the belts.** On steps where the belts carry the tank on pieces: the load on
  pieces the judge leaves, plus the terrain's, as a share of the weight. Go: at least 0.49 (DIAG's
  balance; 0.49 on the cement-lime row's frictions too, DERIVED: (0.64 × 559.2 + 24.5 − 15.4) /
  (0.64 + 0.70) = 274 kN). Under it the law has no resting point on that heap and the fill carrier
  is designed first.
- **Then the belly**: the design's line, 0.42–1.0. It tests one thing, whether the most-loaded
  piece is loaded in line; it is necessary, not sufficient.
- **Path depth**: how many pieces in one load path fail in the same step.
- **Generation zero**: distinct cells the judge fails over the drive, by where (belly, belts,
  nose, elsewhere), as cells per metre of lane. A floor under K3′.

**K4′. Does it leave a heap alone?** (from K1′'s record)
- Split every failure away from the tank by cause: under a multi-chunk group's resting weight; in
  a step where a piece within two contacts took a blow; neither.
- Go: "neither" is 0–2 % of fallen cells (the design's line, now on what it was reasoned for). The
  other two are reported with their volume. They are the law working, and the owner decides
  whether a shell that eats its own props is wanted.

**K5′.** As written, plus the cells under a struck piece that fail as pressed.

**K2′. Does the hold end?** (the arm; only after K0 and K1′ pass)
- Single-chunk pieces only. One failure per contact island per step, the most overloaded; the
  rest are read again next step.
- Belly time and legs: the design's lines, as expectations.
- Tick time and awake pieces: reported, no go line.
- Added: where the tank ends up. Its height above ground through the crossing, and what its belts
  stand on.

**K3′. How much matter leaves?** (from K2′)
- Local, no averaging beyond one cell: per square of the construction's `pitch_m` in the lane
  where any piece lay, the bed that should remain (1.27 × the solid volume dusted there, over the
  square).
- Go: 90th percentile at or under 0.12 m. Owner's eye to 0.25 m, on a labelled before-and-after
  clip. Over: the fill carrier first. The design's own two numbers, undiluted.
- Absurd ends, stated: the tank at ground level where the heap stood deeper than 0.25 m; more than
  half the lane's cells gone in one crossing.
- Reported: the lane's height profile before and after; cells gone after one, two and five
  crossings.

**Run first: K0 (a and b together).** Six runs on the existing instrument, no judge, no tool. It
is the cheapest thing that can send the design back, and it fixes the baseline either way. The
first count of the design's own is K1′ read under the belts.

### If the counts pass: the slice

- Single-chunk pieces only; `landings` and the multi-chunk path untouched (finding 3).
- Both stages of the seam law on each section (finding 4).
- One failure per island per step (finding 1).
- Its own cause in the record; no ground mark (finding 7).
- The fill carrier's paper design before the slice lands, not after: finding 1 says the slice's
  play result is the stand-in's, and the owner should see both before choosing.

## What I could not check

- Anything by running. DIAG's traces are deleted; every load here is DIAG's on main's row.
- The hull's clearance. No file states it; "about half a metre" is the brief's. The hull proxy's
  shape is in a model file I did not open.
- Whether the belt arm frees the tank. Finding 2 is arithmetic on a documented limit; the
  2026-11-14 measurement in TC suggests the reach has costs of its own.
- How the pile under the belly is arranged (propped or stacked). It decides K1′ and is in no
  record.
- The heap's solid fraction (ASSUMED 0.55 in DESIGN) and depth along the lane. Finding 1's volumes
  inherit both.
- `Material::crush` for Brick: derived in `Material::of`, not evaluated.
- Whether CAP's hall tank was held.
- A landing pass's real cost on groups of two to nine chunks, and how many multi-chunk groups a
  working tank keeps awake (35 of 794 pieces at the junction drive's end, MEASURED, LB-C).
- A real suspension's rebound travel, soil bearing figures, and masonry's strength across the
  bond: recalled, not read.
- Whether a late-joining client holds a retired piece's last pose, which the fill layer's "no wire
  change" depends on.
- The debris stress lever (`src/net/debris_stress.rs`) as a cheap instrument for cell size against
  clearance: its header was read, its fixture file was not.
- The relations DESIGN marks CLAIMED (W5, W6).
