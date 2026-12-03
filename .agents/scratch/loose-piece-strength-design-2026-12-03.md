# Loose-piece strength: what a loose building piece does past what its brickwork holds (2026-12-03)

Subject: the game's building-destruction model, game state only. This is a paper design: nothing
was built and nothing was run.

**Labels.** MEASURED names the report or file a number was read from. DERIVED points at a row of
"Worked numbers" (section 8). CLAIMED marks a relation or value recalled from the engineering
literature and not read for this note (no source was open to it). ASSUMED marks an input chosen
for a forecast. `Unknown` and `StandIn` are used as the data labels are.

| tag | file |
|---|---|
| DIAG | `.agents/scratch/tank-held-by-rubble-2026-12-03.md` |
| RAM | `.agents/scratch/ram-breakup-design-2026-12-02.md` |
| MORTAR | `.agents/scratch/brick-seam-one-mortar-report.md` on branch `lane/agent-a1bdeb94ea0878529` |
| LB-D | `.agents/scratch/landing-bearing-design-2026-12-02.md` |
| LB-C | `.agents/scratch/landing-bearing-counts-2026-12-02.md` |
| CAP | `.agents/scratch/capacity-rerun-2026-12-02.md` |
| ROW | `assets/materials/materials.ron`, the `"Brick"` row on main |

## 1. The answer first

**What is wrong today.** Once a piece of wall has come loose and is a single block, nothing in
the game can break it. The hall's blocks weigh about 215 kg (MEASURED, DIAG). A 57-tonne tank that
climbs a heap of them ends up resting on its belly on two or three blocks, each carrying several
times what real brickwork of that size holds, while its tracks spin clear of the ground.

**Recommendation.** Give a loose block the strength of the brickwork it is made of. The game
already holds that strength: it is what the seam between two blocks holds. A block is the same
brickwork all the way through, so the same strength holds across the block's own middle. Each
tick, for each loose block that carries a load, the server works out what the load does across
the block's three middle sections, with the sums it already uses for seams. A block whose section
is past its strength has broken into bits smaller than the game simulates. It is recorded as dust,
the way a block already is when rounds have used it up, and it leaves the world.

A block lying flat with the load passing straight down through it is squeezed, not bent, and it
holds, as real brickwork does. A block propped on others is bent, and it breaks.

**What the player sees.** The tank climbs the heap as it does today. Where its weight sits on
propped blocks, they go to dust and the tank drops, up to one block's thickness (25 cm) at a time,
until its tracks carry it again. Then it drives on, over the blocks that lie flat and through the
ones that are propped. In the brief's words it **crushes and sinks**. It does not plough the heap
aside (the pieces are not lighter than before) and it no longer climbs onto a pile that cannot
give. Behind it the heap is lower along a lane. Blocks that fall from a collapsing wall still land
whole (see "not yet" below).

**The server.** It does less work than before. Every broken block is one body fewer, nothing new
is spawned, and nothing new goes on the wire: the record already carries "this block is dust". A
tank that is not stuck for half a minute with its tracks spinning on a heap also stirs fewer
blocks. Forecast for one tank working in hall rubble (inputs in W13):

| | today (MEASURED, CAP) | after (forecast) |
|---|---|---|
| bodies | one per fallen block | 30–130 fewer per crossing of the hall's heap (ASSUMED until count K2) |
| awake blocks per working tank | 215 | 108–194 (ASSUMED 0.5–0.9 of today, until K2) |
| the judging itself | none for a single block | 0.1–0.6 ms a tick (DERIVED from an operation count) |
| cost of a working tank | 12.5 ms a tick | 8.0–12.2 ms a tick (DERIVED from the rows above) |

This law alone does not bring two working tanks under the 18.75 ms bar (20.7–29.1 ms against
29.7 ms today, DERIVED).

**Not yet, and why.**
- **The broken block's matter leaves the world.** Real brickwork would leave a bed of broken
  brick about 0.70 of the heap's height (W10). Nothing in the game can carry such a bed: the
  ground has no state that changes. That missing carrier is named as a `StandIn`, and the amount
  of matter that leaves per crossing is a count with a go line (K3). The honest carrier, a layer of
  fill the track law rides on, is a second design that builds on this one without changing it.
- **A blow does not yet break a block.** The same law applies under a blow, and under it most
  blocks that fall more than about a metre onto other blocks would break (W17). With no carrier for
  the fill, a felled hall would mostly vanish. So the blow reading waits for the fill layer.

**What is not known.**
1. How much of the tank's weight on a real heap runs straight through stacked or flat-lying
   blocks, which this law (rightly) does not break. Count K1.
2. How much matter leaves per crossing. Count K3. This is the most likely thing to send the
   design back.
3. How far the forecast of awake blocks holds. Count K2.
4. Whether real ground under a flat block carrying hundreds of kN would give. DIAG lists it; this
   design does not answer it.

## 2. What a real block of brickwork does under the measured loads

The loads (MEASURED, DIAG, the hall tank's final stop): the belly carries 476.5 kN on 7.0 single
blocks. Per block the median is 19 kN, the 90th percentile 213 kN and the peak 511 kN. The
most-loaded block carries a median 255 kN. Blocks have a median mass of 215 kg. The tank's nose
shoves 130–260 kN during the approach.

The block: cement-lime brickwork, 0.55 × 0.55 × 0.25 m (the box DIAG uses). ROW gives tensile
strength 0.69 MPa, unit compressive strength 36.5 MPa and prism strength 12.3 MPa.

What it holds depends on where the loads sit, over a range of more than a hundredfold:

| How the block is loaded | What it holds | Basis |
|---|---|---|
| Bridging two supports, point load between them, lying flat | 29 kN | DERIVED, W1 |
| The same on edge | 63 kN | DERIVED, W1 |
| Pinched between two opposed points | about 100 kN (48–149 kN) | CLAIMED relations, W5 |
| Bedded on one face, point load on the other | several hundred kN | CLAIMED, W6 |
| Bedded on both faces | 3.7 MN | DERIVED, W7 |

- **Bridging** is the common case in a heap. A block propped on two or three others under a load
  that is not directly over a support is a short beam. Under 255 kN it fails unless load and
  support line up within 1.6 cm (DERIVED, W2). It snaps across the section under the load.
- **Pinching** splits the block along the plane that holds the two points. It fails at about the
  tensile strength over that plane's area.
- **Bedded blocks hold.** Under a flat block the ground then takes 0.84 MPa (W7). Real soil would
  give; the game's ground is rigid (DIAG, candidate 5).
- **Corners crush first, by centimetres.** 255 kN needs 70 cm² of contact at the unit strength or
  208 cm² at the prism strength (W4). A corner crushes a few centimetres to make that area. This
  blunts the block; it does not free the tank, which sits 24–35 cm high (MEASURED, DIAG).

**What it becomes.** Parting every bed joint of a hall block costs about 16 J; grinding it to
powder would cost about 3.4 MJ; the tank's weight sinking 25 cm supplies 140 kJ (all W8). So a
block under a tank becomes lumps and loose bricks, not powder. Those shift and pack. A heap of
blocks that is broken right through settles to about 0.70 of its height (W10) and then carries the
tank as a bed, because broken brick shares a load among many contacts.

**Strength decides, not energy.** The brick's characteristic length is 0.18 m (W9), below the
block's size, and the pressing weight keeps pressing as the crack opens. MORTAR measured the same
on landings: the median cracking landing has 52 J and spends 0.6 J.

**The same for both cells.** Bending capacity does not change with the block's size in plan while
the wall thickness is its depth: the house's 25 kg cell also holds 29 kN (W1). The law below reads
that from the geometry; no size appears in it.

## 3. The candidates

Each is weighed on: the physics, what the player sees, server cost, wire cost, sleeping and frozen
piles, its stance against ADR-0014 (`.agents/docs/adr/0014-sim-view-split.md`: sim state is built
at spawn from data, never late), and what would show it wrong.

There are two separate questions. **When** does a piece fail (the judge), and **what is it
afterwards** (the representation). The brief's four representations all need a judge, so the judge
comes first.

### 3.1 The judge: the piece's own sections, by the seam law (recommended)

Any plane through a chunk holds what a joint of that area holds. The landing law already balances
a group's contacts by its rigid acceleration and reads each joint's force and moment against the
seam's strength (`Kernel::hold`, `JointStrength::limits`, `Edge::stress`, under
`src/construction/fracture/`). The judge does the same across three planes through the chunk's
centre.

- It fails what bends, shears or is pulled apart. It holds what is squeezed in line, which is
  what brickwork does (section 2).
- It adds no authored number. Strength comes from the chunk's material row, geometry from its
  baked hull.
- **Which loads, and does the solver hold them.** It reads, per pair of colliders, the sum of
  the pair's impulses and the sum of their moments over the step. LB-D section 3.3 verified in the
  vendored solver that all the points between two bodies move each body by exactly those two sums,
  and that the split among a pair's points is set by the iteration. Contact area and pressure are
  not read: the solver holds neither.
- Where a piece has more supports than it needs, the split between them is the solver's (LB-D
  3.3; LB-C measured it move between two drives). The judge reads it as it is. This is a
  `StandIn` for the pile's own stiffness. It is acceptable here, and was not for the landing-bearing
  design, for one reason: that design asked for the same cracked set in two drives and failed that
  line (LB-C, C1). This one asks only that overloaded pieces fail, whichever they are. The loads
  are 4–9 times the capacity (DIAG), and when one support gives the load moves to the next.
- **What it does not read: the pinch.** Two opposed loads in line give no force or moment across
  any section. Real brickwork splits there at about 100 kN (W5). The term is left out because its
  coefficient is CLAIMED, and it cannot tell a pinch from a bedded face without contact area. Count
  K1 measures how much of the hold it leaves standing.
- Shown wrong by: K1 under its line (the hold runs in line); K4 over its line (it reads solver
  transients as presses).

### 3.2 Crush to fill, the fill carried by nothing (recommended as the first representation)

A failed chunk is recorded as dust and leaves. This is the resolution the model already has: a
chunk whose pool rounds or a blast have spent is `Fate::Dust`, "gone from the simulation", and
what is smaller than a cell is not a body.

- Physics: true that the block is broken finer than a cell. False that its matter is gone: 0.092
  m³ of brick per hall cell leaves, 0.117 m³ of fill (W10).
- **Where matter leaving stops being honest.** While the bed that should remain is thinner than
  the pieces lying beside it. One wall thickness, 0.25 m, is the smallest dimension of every brick
  piece in both buildings. The settle that frees a held tank is forecast at 5–11 cm of missing bed
  (W11). A whole building's worth is far past the line, which is why blows wait (section 1).
- Player sees: section 1. The drop is a step of up to a cell's thickness where the real one is a
  crush over the same height. Up to 64 kJ per block that real crushing would absorb (W19) goes
  into the suspension and the next contacts instead.
- Server: bodies and awake pieces fall. No spawn.
- Wire: one existing record entry per chunk, about nine bytes before framing (W18), and one
  carrier retired. Fewer pose writes afterwards.
- Sleeping and frozen piles: a sleeping body leaves the contact reading
  (`src/contact_transfer.rs`), so a resting pile is never judged and costs nothing. A removed body
  wakes what rested on it through the observers `src/debris.rs` already has. Under a tank those
  pieces are awake anyway.
- ADR-0014: clean. Nothing is attached late. A body is removed and an entry appended, as the
  play-area floor gate already does (`retire_below_floor`, `src/debris.rs`).
- Shown wrong by: K3 over its line, or the owner's eye on the clip.

### 3.3 Crush to fill, a height the ground law carries (the honest carrier; the next design)

The broken volume becomes a layer of fill height over the ground, which the belts' sampled support
reads as it already reads solids other than terrain (`src/track/rubble.rs`).

- Physics: the truthful one. Volume is conserved, and the tank rides a bed.
- Player sees: a low bed of broken brick where blocks were crushed, 5–25 cm deep.
- Server: a sparse grid; no bodies. Rigid bodies would not read it, or the one static heightfield
  collider would have to change, which wakes and thaws every pile resting on it.
- Wire: none new. The fill derives from the same dust entries and the retiring piece's last pose,
  which `RetirePiece` already keeps (cause on the wire, consequence derived).
- ADR-0014: the grid is built empty at spawn from data and filled from the record. It does break
  the one-surface invariant of `src/terrain_grid.rs` (oracle, collider and mesh from the same
  samples), and `.agents/docs/design/battle-cycle.md` says terrain has no deformation state. That
  is an owner's decision.
- Sleeping and frozen piles: untouched, as long as rigid bodies do not read the fill.
- Why not first: it is a new subsystem (state, view, the track law's reading, spread at a slope
  whose angle is `Unknown`). The hold does not need it if K3 passes, and it changes nothing in the
  law or the wire when it comes.
- Shown wrong by: a tank riding visibly above pieces that sit half sunk in the fill, since the
  belts would read a surface the pieces do not.

### 3.4 Crush to fill, a low mound body (rejected)

A static pad spawned where the block broke.

- A rigid pad cannot flow or pack. Pads overlap and stack, so their heights do not add and volume
  is not conserved. A pad spawned under a piece that was propped two layers up starts inside other
  bodies.
- It is a new kind of body with its own rule for where it may sit: a rule for one kind of object.
- It rebuilds the hold at a lower height whenever pads stack.

### 3.5 Split along the weakest plane (rejected as the default; the playtest fork's alternative)

The failed chunk becomes two bodies cut along the failed section.

- Physics: true to the first crack. But it does not end: bending capacity does not rise as a
  block is halved (W1: halve a flat hall cell twice and it holds 29 kN again), and a rigid belly
  rests on a handful of points whatever the pieces' size (7.2 bodies, MEASURED, DIAG). So every
  generation under the same load fails again, down to a floor someone has to invent, where the
  piece becomes dust anyway. Split is dust deferred, with more bodies meanwhile.
- Server: one more body per failure, each awake and judged again next tick. It fails requirement
  2.
- Wire: a new record event carrying the cut. Colliders and the drawn mesh are cut at runtime on
  both sides.
- ADR-0014: the children's shapes are not in the spawn data. They could be derived from the baked
  hull and the recorded cut, which keeps the letter of the rule; it is new machinery either way.
- **A baked finer partition** instead of a runtime cut is the finer cell (3.7) under another name
  if the sub-cells become bodies. If they are only judged, they are what the three sections
  already are, without the bake's bytes.
- Sleeping and frozen piles: each split wakes what rested on the parent and adds two bodies that
  must come to rest again before the pile can sleep or freeze.
- Re-jam: yes. Halves under a rigid belly are loaded as the whole was.
- Shown wrong by: K2 run with a split arm showing awake pieces below today's. Not expected.

### 3.6 Yield in place (truth for the corner, trick for the hold)

The contact returns no more than the crushing pressure over its area, and the piece gives there.

- The truth in it: a contact cannot carry more than the crushing strength over its area, so the
  corner crushes a few centimetres (W4).
- The trick: as a way to end a hold it needs a contact area the solver does not hold, and it
  moves the hull by centimetres where the hold needs 24–35 cm. Without a real change of the
  piece's shape it is DIAG's `crush` arm, which let the hull overlap the piece. That is a contact
  that stops answering and a body passing through a body, both ruled out.
- With a real change of shape (the collider cut where it was crushed) it is a runtime cut with
  split's costs and none of split's effect on the hold.

### 3.7 A finer cell where the cut is coarse (rejected)

Bake the hall at the house's `pitch_m` 0.21.

- It makes the unbreakable block smaller and leaves it unbreakable. A 25 kg cell holds the same
  29 kN (W1) and would sit under the same 255 kN.
- The house tank was never held (MEASURED, DIAG), but the house also holds about a seventh of the
  hall's brick (W14), so that run does not tell piece size from heap depth.
- Cost: 6.9 times the pieces for the same wall (W14). The label of the hall's `pitch_m` records a
  5.5 MB draft bake (MEASURED there) against the 1 MB file limit. The price that matters is the
  count: at 43 µs per awake piece (MEASURED, CAP) a working tank in that rubble costs several
  times today's.
- Wire and ADR-0014: nothing new in kind, 6.9 times the entries and poses. Sleeping piles: more
  members, so slower to sleep.
- Shown wrong by: a hall baked at 0.21 m whose tank is not held on a heap as deep as today's.
  Nobody has run that.

### 3.8 Named, and outside this question

- **The ground gives** under a bedded block. Real, and DIAG's candidate 5. It is a law about
  the ground, not about a loose piece. K1 says whether it is needed next.
- **Standing cells.** A standing cell's bonds part under the bounded contact law
  (`src/construction/breakage/bounded.rs`). Its own section under a direct press is the same
  truth and is not built here: the hold was on loose pieces.

## 4. The recommended law

### Statement

Brickwork holds the same across any plane. A baked joint is one such plane; a chunk's own middle
sections are three more. A chunk of a loose group fails when, under the loads the group carries in
a step, the stress on one of its sections passes the seam's strength: tension past `seam.tensile`,
or shear past `seam.shear.cohesion` plus friction on the section's compression. A failed chunk is
broken finer than the cell, the model's smallest body, and is recorded as dust.

The stress on a section is the joint law's: the force and moment the section carries (the loads on
one side of it, less that side's share of the group's rigid acceleration), turned into normal and
shear stress at the section's rim. It is the same form for a 25 kg cell and a 215 kg one, for any
material row with a seam, and for a load from any body: a hull, a belt run, a turret, another
building's panel, a tree. Nothing in it names a body or a size.

A press pays no fracture work. The price is 1.4 J for a hall cell's section (W8), which the
pressing body's descent pays in 5.5 µm at 255 kN. The energy account stays the blow's.

### Inputs and their owners

| Input | Owner | Label |
|---|---|---|
| Tensile strength, shear cohesion, friction | the chunk's material row, `assets/materials/materials.ron` (`Material::seam`, `Material::friction`) | as the row labels them; no new number |
| Section area and moments; each side's mass, centre and inertia | derived once per asset from the chunk's baked hull (`fracture::Block`), held with `Layout`; the area moments as `bondsolve::Patch::face` integrates a joint's face | Derived |
| Per pair of colliders, the summed impulse and summed moment over the step, placed on its line of action | `ContactTransfers::groups` (`src/contact_transfer.rs`) | read |
| For a chunk inside a group, the force its joints carry | `Hold::carried` | read |
| Three sections through the centre, along the hull's own principal axes | code | `Resolution`: how finely the stress field is sampled. A section under the load could read up to twice the moment (W3), and one more section per axis halves that at the same cost again |

The only number code holds is that `Resolution`.

### Where it runs, who owns it, what it costs

- In `LandingSet`, inside `LawSet`, in `FixedPostUpdate` after the physics step, on the authority
  only. This is where `crumble_landings` runs, and that system and its module
  (`src/debris/crumble.rs`) own it: it is the landing law's missing half, not a second law.
- One group per task, as today. Dust and retirements commit in entity order after every group
  has computed, before `SplitSet`, where the floor gate's commit already sits. The two share one
  commit path.
- Cost per judged piece: about 1,300 scalar operations (W12), 1.3–2.6 µs at an ASSUMED 1–2 ns
  each, against the 43 µs an awake piece under a working tank costs today (MEASURED, CAP).
- A piece whose loads are too small to fail any section is skipped by a derived bound, not a
  tuned threshold: under 8.8 kN in total no section of a hall cell can reach its strength (W16). A
  resting heap's pieces carry about 3 kN (W15).
- A multi-chunk group under a press gets its joints judged every loaded step, where today it is
  judged only on a blow. That is kernel work the forecast cannot price. `Work::LandingOps` in
  `src/cost/stages.rs` already counts it, and K2 reports it.

### What it emits

Per failed chunk, one `Entry { construction, event: Event::Dust(chunk), tick }` appended to the
`Record`. If every chunk of the piece is dust, `RetirePiece` and the body's removal follow, as in
`retire_below_floor`. A group that loses a chunk falls into whatever stays connected, through
`PendingSplit` as today. Clients derive the rest: the view already draws a dusted chunk nowhere
and hands a retired piece over at the shared cursor (`src/construction/view.rs`).

### What it replaces

- `landings` in `src/debris/crumble.rs` drops every group that took no blow ("a group whose
  contacts brought no blow only rests or slides, and lands nowhere"). That goes: a loaded group is
  read whether or not it was struck. DIAG's "no press is judged at all" ends here, for joints as
  well as sections.
- The per-point press becomes a per-pair reading (3.1), for joints and sections alike.
- Nothing else. DIAG's `crush` arm is an instrument on its branch and is deleted with it.

### The stand-ins it leaves, named

1. **A broken cell leaves no fill.** The law the game lacks: a carrier for matter finer than a
   cell (3.3). Settled by K3 and the owner's eye, then by the fill layer.
2. **A cell does not break under a blow.** The same judge reads a blow's peak (`landing_force`)
   against the row's dynamic tensile strength (`Spall::tensile`). It is not switched on until the
   fill layer exists, for the reason in section 1. K5 sizes it.
3. **The split between redundant supports is the solver's** (3.1).
4. **In-line squeeze splits nothing** (3.1). Settled by K1.

### The provisional look choice (a playtest fork)

To be filed under `.agents/scratch/playtest-forks/` by the orchestrator; this note may write one
file.

- **Question:** what a broken cell leaves behind.
- **Default:** nothing in the world. On the client only: a dust effect sized by the chunk's
  volume and a ground mark of broken brick at the retiring piece's last pose, both derived from
  the record entry. Like craters, the mark is drawn only.
- **Alternative A, the fill layer** (3.3). Switching cost: its own paper design and the owner's
  call on the one-surface invariant. No change to the law, the record or the default's effect; the
  mark becomes the fill's drawing.
- **Alternative B, split in two** (3.5). Switching cost: a new record event, runtime cuts on
  server and client, one more awake body per failure, and a floor on piece size to be chosen. The
  owner has said larger chunks are welcome "whatever works", so this is kept on the table. It is
  the only option that raises server work.
- **Revert:** the slice's own commit. No data or wire format changes with the default.

## 5. Counts before any build

All on the play path: `scripts/aws/drive/junction-and-house-rubble.json`, where the tanks bring
the buildings down and do the pressing. No harness-felled house. Local runs repeat bit for bit, so
each count uses DIAG's three trajectories of the hall tank (the unnudged run and one pair kind's
friction × 1.0001, `pp` and `pg`), which part 137–142 ticks after the start (MEASURED, DIAG), plus
the house tank's lane.

No count asks for the same pieces to fail on two trajectories. That was the landing-bearing
design's first failed line (LB-C, C1), and it is not a property this law needs.

Branch `lane/agent-a08e0fdad866e43a5` holds the instrument (`src/net/hold_trace.rs`, `HOLDTRACE`
and `HOLDARM`) and the tools in `.agents/scratch/tank-held-by-rubble-2026-12-03-tools/`.

**It has:** the nudge arms; per tank and step, the hull's contacts by region, each belly piece's
chunk count, mass and normal load, each body's received forces by source, the loaded piece-to-piece
pairs and the eight-layer walk; the tools that read belly time, legs crossed and longest still.

**It lacks:** where each pair's force acts (the summed moment), any section data, the judge, an arm
that removes a failed piece, and an account of the volume removed.

### K1. Does the judge see the pieces that hold the belly? (record only)

- **Measure:** during the belly-held stop on each trajectory, the share of the belly's normal load
  that sits on pieces the judge fails, as a time mean. Computed for the row on main and for the
  cement-lime row of MORTAR, because their shear cohesions differ 5.8 times (W3).
- **Instrument:** one added record line per loaded pair (summed force, summed moment, the piece's
  chunk and pose) and an offline tool that builds the sections from the baked construction file. No
  change to the world.
- **Go: 0.42–1.0.** To move, the runs must carry about 49 % of the weight (DERIVED, DIAG), so the
  belly's share must fall from 85.8 % to about 50 %: at least 0.42 of its load has to come off
  (W20). Expected above 0.56, the most-loaded piece's own median share (MEASURED, DIAG), since at
  255 kN that piece escapes only if its loads line up within 1.6 cm (W2).
- **Under 0.42:** the hold runs in line through stacked or bedded pieces. This law, applied
  truthfully, does not free the tank. Build nothing. The next truth is the pinch term or the
  ground's bearing, and K1's record says which (pieces loaded in line on other pieces, or on the
  ground).
- **Also reported, no line:** the same share with each point read separately instead of each pair,
  to show what the reduction changes.

### K2. Does the hold end, and what does it cost? (an arm; the world changes)

- **Instrument:** a new `HOLDARM` arm that removes each piece the judge fails through the floor
  gate's path. It is the law's throwaway prototype and goes with the branch. Awake pieces and tick
  time come from the server's own stats (`src/net/server_stats.rs`) and `src/cost/stages.rs`, as
  the capacity runs read them.
- **Belly time, hall tank, each trajectory: 0–5 s.** DIAG's own expectation; today's 35–41 s is
  the absurd end. Over 5 s with every piece under the belly below its strength means the heap
  re-jams or the hold is elsewhere (DIAG's "what would show it wrong").
- **Legs crossed: both, on each trajectory**, as both `crush` arms did (MEASURED, DIAG).
- **Awake pieces, mean over the drive: 0.3–0.95 of the same trajectory's run without the arm.**
  At 0.95 or above there is no saving and requirement 2 is not met. Under 0.3 the heap has
  probably been eaten: read K3 before believing it.
- **Mean tick time: below the same trajectory's run without the arm**, both with the trace on.
  Local, so a comparison only. `Work::LandingOps` per tick is reported beside it.
- **House tank:** still never on its belly, as today.
- **Also reported, no line:** the longest still after contact and what holds it. The `crush`
  arm at 20 kN found a 13.4 s hold on standing wall (MEASURED, DIAG); a tank that gets through
  the heap reaches more standing stubs.

### K3. How much matter leaves? (from K2's runs)

- **Measure:** the solid volume removed per crossing, as the bed that should have remained: volume
  × 1.27 (W10) over the plan area the hull swept across the heap. Reported for hall and house
  rubble, with the count of pieces and the share removed under the hull's plan (hidden) against
  beside it (in view).
- **Go: 0–0.12 m.** Under half of one wall thickness: thinner than the unevenness of the pieces
  left in the lane, which differ by a whole thickness with the face they lie on.
- **0.12–0.25 m:** the owner's eye decides, on a labelled before-and-after clip of the lane.
- **Over 0.25 m:** a whole layer of pieces is missing. No go without the fill layer; that design
  comes first.
- Forecast: 5–11 cm for the settle that frees a held tank (W11). A whole crossing is `Unknown`.

### K4. Does it leave a resting heap alone? (record only)

- **Measure:** on the same runs without the arm, the pieces the judge fails that are not within
  the tank's eight-layer walk, as a share of the fallen cells.
- **Go: 0–2 %.** A piece under a metre of heap carries about 3 kN (W15), under the 8.8 kN below
  which no section can fail (W16). Only a multi-chunk panel resting on one cell reaches it.
- **Over 5 %:** the press reading takes solver transients for loads. Stop and find out why.

### K5. How much would a blow break? (record only; an observation, no go line)

- **Measure:** in the tank-caused collapses of the hall and the house, the share of single cells
  whose first landing fails the judge, with the peak `landing_force` computes and the row's dynamic
  tensile strength.
- **Why:** it prices the second stand-in. Expected: most cells that fall more than about a metre
  onto other pieces (W17).

## 6. Build order if the counts pass

**Slice 1, which removes the hold.** One lane, in `src/debris/crumble.rs` and what it reads:
1. Section data per chunk, derived at load beside `Layout`.
2. The press read for every loaded moving group, per pair.
3. Joints and sections judged under it; failed chunks to dust through the one commit path shared
   with the floor gate.
4. The design narrative ("Crumble on landing" in `.agents/docs/design/construction-destruction.md`)
   restated; the module doc points at it.
5. Tests name these invariants, each derived independently of any run:
   - a piece loaded in line fails at no load;
   - a piece across two supports fails at `4 f Z / L`;
   - the verdict does not move when a pair's points split the same sums differently;
   - two cells of the same proportions and different size fail at the same stress.

No authored number, no wire change, no new entity kind.

**After it:**
- The client's dust effect and ground mark (the fork's default). View only.
- The pinch term, only if K1 or play shows in-line holds. It needs its coefficient read from a
  source first.
- The fill layer: its own paper design, then the owner's call on the one-surface invariant. It
  reads the dust entries this slice writes. A chunk whose pool was full leaves its whole volume as
  fill and a spent one leaves none; the record already tells them apart by its wear entries.
- The blow reading, once the fill layer carries what it breaks.

**Not queued:** a standing cell's own section; the ground's bearing.

## 7. What looked wrong in what I read, and what is not known

**Looked wrong.**
1. **The owner's chosen mortar is not on main.** MORTAR's cement-lime row (cohesion 0.96 MPa,
   friction 0.82, mode-I energy 5.1 J/m²) lives on its lane branch. Main's `Brick` row still has
   cohesion 0.165 MPa, friction 0.65 `Unknown` and 10 J/m². This law's shear term is 5.8 times
   apart between them (W3). Any count must say which row it ran on.
2. **`bulk.tensile`'s label.** As read, the row marks 0.69 MPa `Measured` while its source text
   says CLAIMED.
3. **The hall's `pitch_m` is reasoned by file size.** Its label says the cell is held by
   `BAKED_BYTES_MAX`, and that constant's own comment calls it a repository rule of practice (no
   file over 1 MB outside LFS). A file-size rule is not a cost of the game. The cell's real price
   is piece count, and DIAG found its third job: the size of the unbreakable block.
4. **DIAG compares a piece's load with one capacity.** "3.1 pieces carry more than 29 kN" reads
   29 kN as what a block holds. That is the bridging case; the same block holds a hundred times
   more when bedded (section 2). Whether a piece fails depends on where its loads sit, which DIAG's
   record does not hold. K1 replaces the comparison.
5. **DIAG's house comparison.** It sets the house's 25 kg cells against the hall's 215 kg ones.
   The house also has about a seventh of the brick (W14), so its tank may simply never have met a
   heap deeper than its clearance.
6. **The `crush` arms' 0.0 s** show that taking load off the belly ends the hold. They are not
   evidence for any representation: the arm let the hull overlap the pieces.
7. **The landing law reads each point's press.** `landings` makes one press per contact point.
   LB-D 3.3 showed the split among a pair's points is the iteration's. Blows are already summed per
   pair ("so the narrow phase's sampling changes nothing"); presses are not.
8. **CAP's working tank may be a held tank.** Its 12.5 ms and 215 awake pieces come from a
   junction shuttle. If its tanks were held as DIAG's were (not checked), those figures describe a
   tank spinning on a heap, and a tank that crosses may cost less, or reach more rubble and cost
   more. K2 measures it; the forecast in section 1 cannot.
9. **ADR-0014's wording** still says "rollback-registered"; ADR-0037 removed prediction. The rule
   as it binds today is in `AGENTS.md`.

**Not known.**
- The share of a hold carried in line (K1).
- The matter that leaves per crossing (K3).
- The real fill's bulk density (CLAIMED 1,400–1,600 kg/m³) and angle of repose (CLAIMED 35–40°);
  the heap's solid fraction (ASSUMED 0.55). A reading of a rubble-fill source would settle the
  first two; the third can be measured from a settled heap in a run.
- The pinch and bedded-block relations (CLAIMED, W5 and W6). Reading the point-load test's source
  would settle the coefficient.
- Whether the ground under a bedded block should give (DIAG's unknown).
- Which seam a timber cell's section reads along and across its grain. The law must read what the
  bake gives a joint on that plane. Not checked.
- The judge's real time per piece; W12 is an operation count.
- The encoded size of a record entry; W18 is from field types.
- Whether a tank that gets through the heap is then held by standing stubs more often (K2
  reports it).

## 8. Worked numbers

Inputs used throughout: tensile `f` = 0.69 MPa, unit compressive strength 36.5 MPa, Young's
modulus 8.6 GPa (stated in ROW as 700 × a prism strength of 12.265 MPa), bulk density 1,845 kg/m³,
mode-I fracture energy 10 J/m², shear cohesion 0.165 MPa (all ROW); hall cell 0.55 × 0.55 × 0.25 m
(DIAG's box; the mean baked face is `pitch_m²/keep_share` = 0.369 m², 0.61 m across); house cell
0.232 × 0.232 × 0.25 m (0.21² / 0.82 = 0.0538 m² face); tank weight 559.2 kN (MEASURED, DIAG).

- **W1. Bending.** `F = 4 f Z / L`, `Z = b h² / 6`, a point load at mid-span.
  Hall cell flat (b 0.55, h 0.25, L 0.55): Z = 0.00573 m³, `f Z` = 3.95 kN·m, F = 28.7 kN.
  On edge (b 0.25, h 0.55): Z = 0.01260 m³, `f Z` = 8.70 kN·m, F = 63.3 kN.
  House cell (b 0.232, h 0.25, L 0.232): Z = 0.00242 m³, `f Z` = 1.67 kN·m, F = 28.7 kN.
  In general F = (2/3) f h² (b / L): for a square plan the size cancels. Halving the hall cell
  once gives 14.4 kN along its length and 57.5 kN across it; halving again gives 28.7 kN.
- **W2. The lever arm that fails a flat hall cell.** `e = f Z / P`: 3.95 / 255 = 0.0155 m at
  255 kN; 3.95 / 19 = 0.208 m at 19 kN.
- **W3. Shear across a middle section, and the sampling.** Cohesion × area. Hall, 0.55 × 0.25 =
  0.1375 m²: 22.7 kN on main's row, 132 kN at MORTAR's 0.96 MPa. House, 0.232 × 0.25 = 0.058 m²:
  9.6 kN and 55.7 kN. Ratio 0.96 / 0.165 = 5.8. Sampling: for a load at distance `a` from one
  support of a span `L`, the mid-span moment over the peak moment is `(L/2) / max(a, L − a)`,
  never under 0.5.
- **W4. Bearing area.** 255 kN / 36.5 MPa = 70 cm²; 255 kN / 12.265 MPa = 208 cm².
- **W5. Pinch (CLAIMED).** Point-load test on an irregular lump: `Is = P / De²`,
  `De² = 4 W D / π`, tensile strength ≈ 1.25 `Is`, so `P ≈ 1.02 f W D`: 0.69 MPa × 1.02 × 0.1375
  m² = 97 kN. Lump form `f ≈ 0.9 P / d²` with d = 0.25 m: 48 kN. Disc form `P = (π/2) f D t`:
  149 kN.
- **W6. Bedded on one face (CLAIMED).** Bursting tension about a quarter of a concentrated load,
  `T ≈ 0.25 P (1 − a / d)`, over the splitting plane 0.1375 m², with a patch 0.08 m wide on d =
  0.55 m: P ≈ 0.69 MPa × 0.1375 / (0.25 × 0.855) = 444 kN.
- **W7. Bedded on both faces.** 12.265 MPa × 0.3025 m² = 3.71 MN. Ground pressure under 255 kN:
  255 / 0.3025 = 0.84 MPa.
- **W8. Energies.** One section: 0.1375 m² × 10 J/m² = 1.4 J; at 255 kN that is 5.5 µm of descent.
  Every bed joint of a hall cell: about 1.6 m² of joint (ASSUMED: six bed joints of 0.1375 m² and
  as much again in head joints) × 10 J/m² = 16 J. To powder: 36.5 MJ/m³ × 0.092 m³ = 3.4 MJ (an
  order of magnitude; the model's own figure is `Material::crush`, not read). Weight sinking 0.25
  m: 559.2 kN × 0.25 = 140 kJ.
- **W9. Characteristic length.** `E G / f²` = 8.6e9 × 10 / (0.69e6)² = 0.18 m.
- **W10. Fill.** Fill volume per solid volume: 1,845 / 1,450 = 1.27 (fill bulk density CLAIMED
  1,400–1,600 kg/m³; 1.15 at 1,600). Per hall cell, 0.092 m³ (MEASURED in the hall's `pitch_m`
  label) × 1.27 = 0.117 m³; per house cell, 0.0135 × 1.27 = 0.017 m³. A heap at solid fraction
  0.55 (ASSUMED) broken right through: 0.55 × 1.27 = 0.70 of its height.
- **W11. The settle that frees a held tank.** A belly of about 7 m² (ASSUMED, not read from the
  tank's data) sinking through a 0.25 m band of heap at solid fraction 0.55 removes 7 × 0.25 ×
  0.55 = 0.96 m³, about 10 hall cells; with as many again under the runs (ASSUMED), 10–20 cells,
  1.2–2.3 m³ of fill over a hull plan of about 23 m² (ASSUMED): 5–10 cm, written 5–11.
- **W12. The judge's operations.** Per pair, about 130 (sum up to four points, place the line of
  action, three side tests). About six pairs a piece: 800. Three sections at up to six rim
  points, 20 each: 360. Inertia terms: 150. About 1,300.
- **W13. The cost forecast.** MEASURED, CAP: 30 idle tanks 4.70 ms; a working tank 12.5 ms more;
  215 awake pieces per working tank; 43.0 µs per awake piece under working tanks; bar 18.75 ms.
  Pieces: 215 × 43.0 µs = 9.2 ms; the rest of the working tank, 3.3 ms. After: 108–194 awake
  (ASSUMED) is 4.6–8.3 ms; the judge on 42–215 pieces at 1.3–2.6 µs is 0.05–0.56 ms, written
  0.1–0.6. Working tank: 3.3 + 4.6 + 0.1 = 8.0 ms to 3.3 + 8.3 + 0.6 = 12.2 ms. Two working among
  30: 4.70 + 2 × (8.0 to 12.2) = 20.7–29.1 ms, against 4.70 + 25.0 = 29.7 ms. Bodies: 30–130 per
  crossing is ASSUMED (10–20 at a held site by W11, several sites a crossing); CAP's shuttle had
  594 hall chunks fallen.
- **W14. Finer cell.** (0.55 / 0.21)² = 6.9 times the pieces. Brick volume: hall 1,007 chunks ×
  0.092 = 92.6 m³; house (1,077 − 128 timber) × 0.0135 = 12.8 m³; ratio 7.2.
- **W15. A resting heap's load.** A piece under 1 m of heap: 0.3025 m² × 1 m × 0.55 × 1,845
  kg/m³ × 9.81 = 3.0 kN.
- **W16. The skip bound.** No section stress can exceed `ΣF (1/A + ℓ/Z)`, with A = 0.1375 m², Z =
  0.00573 m³ and ℓ the half diagonal 0.408 m: 78.5 per m². Below `f / 78.5` = 8.8 kN in total no
  section reaches its tensile strength, and that is below the 22.7 kN shear capacity.
- **W17. A blow.** A free bar struck at one end carries `M(x) = P x (1 − x/L)²`, so `P L / 8` at
  mid-length. A flat hall cell fails at `8 f Z / L` = 57 kN static, 178 kN at the row's tensile
  dynamic factor 3.1. A 215 kg cell landing at 5 m/s (a 1.3 m fall) peaks at some hundreds of kN
  by an elastic stop (the game's `peak_force` owns the value; not evaluated here).
- **W18. An entry.** `u16` construction, a tagged `u16` event, `u32` tick: about nine bytes
  before framing.
- **W19. The step.** 255 kN × 0.25 m = 64 kJ, the most one block's crushing could absorb.
- **W20. K1's line.** (85.8 − 50) / 85.8 = 0.42.

## 9. The owner's expectation (2026-12-03)

Told of the hold, the owner said: "stuck tank MAY be realistic \"beaching\" behaviour where the
belly lays on rubble and the tracks don't reach - though it should be relatively rare, given the
granularity and mass differences."

So the expectation is a range with two absurd ends: a tank that beaches on a building's rubble
every time (today: the hall, 3 of 3 trajectories, 20–40 s; DIAG), and a tank that can never
beach. Every go line above and in the review that reads "belly time 0–5 s on all three
trajectories" is an expectation of *rare*, not a demand for *never*: a count reports how often the
tank is held, for how long, and on pieces of what size and mass against the tank's. The owner's
reason names what differs between the hall and a village house: the hall's cell is 0.55 m and
about 215 kg, a house's about 25 kg (MEASURED, DIAG), and no run has held the house tank.
