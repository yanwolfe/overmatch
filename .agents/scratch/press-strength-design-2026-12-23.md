# Press strength: a loose piece under a steady press (#354, #453), 2026-12-23

Subject: the game's building-destruction model and its track physics on loose pieces, game state
only. Paper: nothing built or run. MEASURED: a cited note's run. DERIVED: arithmetic, here unless
cited. READ: code or data. ASSUMED: chosen here. BEACH is `tank-held-by-rubble-2026-12-03.md`, PRESS
`pinning-stop-press-2026-12-16.md`, LIVE `rubble-liveliness-design-2026-12-23.md` with its evidence
note, LAND `landing-premise-2026-12-23.md`, VIEW `client-rubble-study-2026-12-23.md`, PLANKS
`hosted-planks-2026-12-23.md`. Rows (READ `materials.ron`): Brick bends at 0.69 MPa and opens at
10 J/m² (shear 0.165 MPa, 28.4 J/m²); Wood bends along its grain at 40.2 MPa and opens across a
member at 23,940 J/m² (`Unknown`).

## 1. Answer

- **One load, read once for a piece in a step, answers two questions in this order: does it stay,
  does it hold.** The pin's missing presses and the missing strength are not rivals: the first is
  the load the second needs. Both truths are owed, and neither frees a tank alone (section 2).
- **The law has the standing block law's form:** a piece returns a press no more than its weakest
  asked section carries, and that section opens once the press has done its fracture work on it.
- **Cracked or crushed is which bond that work reaches:** one joint (the piece parts, both parts
  stay bodies), or, where the failing section lies inside a chunk, all that holds the chunk
  together (it leaves the server and is drawn).
- **Slice 1 is strength on free pieces, from the solver's load.** It is right whatever the 90 s
  drive shows; the drive decides only whether slice 1 alone frees that tank (section 6).

## 2. The truth, and where it lives

**The law.** What presses a loose piece and what it rests on are forces in balance with its weight
and its acceleration, so a plane through it carries the resultant of the forces on one side
(statics, exact for a rigid body). A section is a joint the bake did not cut: it holds what a seam
of that plane, area and row holds, by the joint law's own reading (`fracture::bondsolve`: tension
and bending against the seam's strength, shear against cohesion plus friction on its compression,
a grained row by its grain). Brick and wood differ only in the row.

**The load.**
- *A patch, not points.* The points one chunk shares with one other collider are one patch (the
  landing rule's), read as their resultant where it acts. A press over its own rest's patch has no
  lever: a slab on a bed is asked nothing at any load. Only a press off its rests bends.
- *A free piece:* the solver's own: the step's solved points (`contact_transfer`, the landing
  rule's reader), after the solve.
- *A held piece:* the pin's wrench and the force `answer` gives each rest. Today that wrench leaves
  out the hull's, the stops' and other bodies' presses (READ `pin.rs`, its StandIns), so neither
  answer is true under a hull. PRESS's pick puts them in before the solve, without memory: the hull
  balanced first, as the chain's top.

**Stay, then hold.** MEASURED today (hall rams, the pin's test rerun on the whole load; 50
piece-ticks, spells under 0.6 s): of the weight on pinned pieces 77 % lies on pieces that would
move and 23 % on pieces that break; none held. At unlimited friction 36 % move and nearly all the
rest break.
- Stay comes first: a section carries only what both its sides return, and a load the rests do not
  return moves the piece. A piece is held only if it stays and holds; otherwise it is free, and a
  free piece's load is the solver's.
- Freeing alone returns BEACH: on 3 December, before the pin, every piece under the belly was free,
  sat at 4 to 9 times its strength and held the tank 35 to 40 s on three starts of three
  (MEASURED). Strength alone never asks a pinned piece its true load.

**Which section.** The planes through each patch's point, across the chunk's three axes: under
point loads the bending and shear extremes lie at a load (DERIVED, beam statics; the chunk's own
weight, under 3 kN of 29, bends between them). The cut's area and moduli are the hull's there.

**When it breaks.** After step k the reading gives demand over capacity, n.
- n ≤ 1: nothing, and nothing is stored.
- n > 1: from step k+1 each body pressing the piece is returned at most what it was returned over
  n, with the work the section has left as its budget (`avian_ext::reaction_bound`: one group a
  pressing body, as `breakage::bounded` groups a body's points on one owner). The body comes down
  against that force, the solver counts the work, and the chunk keeps what it has taken: nothing
  decays. The bound is renewed each step while the piece is asked for more than it returns.
- Only points on moving bodies are bounded. Fixed matter does no work (the block law's rule), so a
  piece is never let into the ground.
- The reading is one step old: a `Resolution`, the step, as the block law's is. A blow is over by
  then, so no blow breaks anything by this law.
- Why a bound, not "break at once": a rigid hull on several pieces shares its weight as the
  solver's order falls (BEACH: median 19 kN a piece, peak 511). Bounded, a piece asked too much
  returns its capacity and the rest goes to the others in the same solve; work is done only if the
  hull really comes down. Supports fail when together they cannot carry the load, whatever split
  the solver chose.

**Never twice.**
- *A joint:* by the landing rule in a step where `Landing::of` finds a strike on its group (that
  field already holds the step's presses beside its knocks), by this law in every other step. One
  reader, one pass in `LandingSet`, one split path (`PendingSplit`).
- *A point:* on standing matter, the block law's alone (its owners are no pieces, READ); between a
  tank and a piece, this law's alone; between two pieces, bounded at the weaker side, which alone
  spends its work (the store gives a point one budget, READ).
- *Asked by nothing yet,* and named so in the module: a chunk's own matter under a blow (the
  landing rule reads no lone chunk); bearing at a point (the solver gives points, no area).

**#453.** The truth falls out, the code does not. A standing member's rests are its fixings, which
the block law prices as ways of giving. The section function is its missing third way: the force at
which the section at the press reaches its strength with the member carried at its fixings, and
that section's work (a rafter's 479 J against 1.1 kJ of nails, DERIVED #453). The block law's least
price over ways is then the issue's "one comparison that names no kind of member", and `bound.rs`'s
premise that a section never gives first goes. Slice 4.

**Where.** Strengths and energies: the row, as today, plus one fact, a masonry's unit format
(section 3). The section function: `construction::fracture`, pure, beside `bondsolve`. Askers: a
new `debris::press` beside `crumble` (free pieces), `pin.rs` (held, slice 2), `fracture::bound`
(standing, slice 4).

## 3. What breaking means

**The decider is the work the press spends, against what the row says holds the matter together.**
- *Cracked in two:* the failing section is a joint. Its work is its seam's energy over its area:
  1.5 J for a median brick joint (READ LAND), 479 J for a rafter's section. The piece parts there;
  both parts stay server bodies and are asked again next step.
- *Crushed:* the failing section lies inside one chunk, which has no joint to part at. The chunk
  keeps returning its capacity until the press has spent the fracture work of everything that holds
  it together: for masonry every unit face in it (unit faces per volume × the row's energy × its
  volume); for a row that states no units, timber, the one section asked. Then it leaves.
- DERIVED, a 0.8 × 0.8 × 0.25 m brick chunk, 295 kg: capacity bridging 0.8 m, 28.8 kN; one section
  2 J; every unit face 40 to 126 J (25 to 28 m²/m³, from a 250 × 120 × 65 mm brick with 10 mm
  joints or the view's texture lengths; at 10 or 28.4 J/m²): 1.4 to 4.4 mm of give. A board: 90 J at
  3 kN is 30 mm (25 × 150 mm over 0.84 m, ASSUMED), near its real bend at rupture, 17 mm.
- No size, mass or count enters: capacity comes from the section and the span the rests leave, work
  from volume and row. What leaves at once is one cell of the bake, a `Resolution` the bake owns;
  between its first crack and its last bond a cell is still one body.
- The work is `Derived` and leaves out the friction of units sliding apart (no law, and larger). So
  the settle is the fastest the truth allows, and no number here can be turned to free a tank.
  Under a tank's 73 to 129 kN a chunk's work is 0.3 to 1.7 mm of travel: strength decides, and the
  work decides only where a press does not follow through.
- The unit format is a new row fact (three lengths, `Unknown` until a section of this brickwork is
  read). `fracture.ron`'s lengths are a texture's, a view fact, and stay.

**Matter that leaves.**
- *The hull, that step:* section 4.
- *The network:* one new record entry beside `Dust`: the same state (gone from the simulation),
  drawn as units, not dust, and carrying where the chunk lay, since a joiner has no carrier left
  to read a pose from. About 21 bytes, once, in order (DERIVED: 2 + 1 + 2 + 12 + 4). The piece's
  28-byte pose stream ends by `RetirePiece`, as today. What rested on it wakes (`debris`).
- *A round:* before the entry's tick the chunk stops it as brick; from that tick nothing stands
  there, for every player alike. Drawn rubble has no collider (VIEW rule 4) and is no cover.
- *Another tank:* its hull meets nothing there. Its player sees the block until the shared cursor
  reaches the tick (ADR-0037), then rubble, when everyone does.
- *A joining player:* the ledger's whole list: the chunk absent, its rubble placed from the entry.
  How it was trodden since is not known, as with track prints (VIEW).
- *Not vanishing:* the view draws the block's units in its footprint from that tick. VIEW's rules
  (one layer, 35 % cover) cannot show 0.16 m³: objection 1.

## 4. The hull

- **Never up.** The law only lowers what a point returns. A chunk that leaves leaves nothing; a
  piece that parts leaves its parts where its matter was, on the hulls they had. No step keeps an
  overlap to push out later: the give ends when the matter does.
- **Down, in the tick a support carrying F goes:** at most F / m × Δt. For 73 to 129 kN on 57 t:
  0.04 to 0.07 m/s and 0.6 to 1.1 mm; at the hull's end about 3 times that (ASSUMED lever 3 m,
  gyration 2 m). The largest single load recorded, 511 kN: 0.28 m/s (DERIVED).
- **After it, the running gear's own motion.** Each lost support sags the gear by F / 3.24 MN/m
  (BEACH's stiffness): 23 to 40 mm. A whole belly load of 476 kN gone in one tick is 147 mm at a
  peak of 1.1 m/s (DERIVED: sag × 2π × 1.2 Hz), the speed of rolling off a 6 cm kerb.
- **The absurd end, bounded:** belts standing on pieces that break too bring the hull down by the
  heap's height, 0.37 m in BEACH, at most 2.7 m/s. Expected far less: pieces break as load reaches
  them, not together.

## 5. Cost

Budget 31.25 ms; 18.75 mean allowed; heaviest match 16.50 (MEASURED PLANKS): 2.25 ms free. Nothing
below is timed.
- **Reading.** The landing reader already walks each moving piece's points every step. The law adds
  a resultant a patch and an exact skip: total press × longest lever, under the least section's
  moment (kept a chunk from spawn), proves it holds.
- **A piece asked:** up to 8 patches × 3 planes, each a hull cut and a force sum: 2 to 10 µs
  (DERIVED, counted).
- **A tick of the 30-tank match:** 31 to 42 belt pairs (MEASURED LIVE) and as many hull pairs
  (ASSUMED), all asked: 0.12 to 0.85 ms, 4 to 28 µs a tank, nothing for a tank off rubble. Each
  piece reads its own state and the step's points, so the two cores share it.
- **Bounds:** yielding pieces only, about the 7 under a belly, at the block law's 9.2 to 9.5 µs a
  unit (READ `bounded.rs`, hosted): under 0.07 ms a beached tank.
- **Pieces removed (slice 1):** each crushed chunk is one awake body less, 18 to 44 µs a tick
  (DERIVED LIVE). Slice 1 lowers the body count.
- **Pieces added (slice 3):** one body a crack, the same 18 to 44 µs while awake: 51 to 125 bodies
  of headroom. The part solve a pressed group a step is unpriced: slice 3's gate. PLANKS' 65.9 ms
  tick was the landing's stop, which a press does not run.
- **Slice 2** costs what PRESS's balance costs, on a pin of 94 to 353 µs (MEASURED, local, LIVE).

## 6. Slices

**0. Read the 90 s drive (lands nothing).** Per piece under the stuck tank, each second: free or
pinned; under the whole load, stays or moves; n by patches; and Σ min(load, capacity) over the
pieces that stay. **This is the first cheap experiment that could refute the whole:** if the weight
lies on pieces that stay and together carry it, neither truth frees the tank, and the missing truth
is belly friction (rows all `Unknown`), belt grip or ground bearing.

**1. A free piece's own matter, from the solver's load.**
- *Why first under either outcome.* If pieces break, this is the fix wherever they are free. If the
  pin holds them, the pieces slice 2 frees land under a rigid 57 t row, the solver's weak range
  (58 mm sunk, DERIVED PRESS; pieces leaving at 50.8 and 59.1 m/s, MEASURED LIVE), and nearly all
  are over strength: they need this law standing first. The drive picks no order. Weight on free
  pieces: slice 1 frees that tank. Weight on pinned pieces: slice 1 shows crushed chunks under
  bellies, and that tank waits for slice 2.
- *Lands:* the section function; `debris::press` with its bounds and budgets; the record entry,
  retirement and wake; the row's unit format; drawn units in a crushed chunk's footprint, the
  first rows of VIEW's table, no motion law.
- *Tests, each an invariant and its mutant:* a press over its own rest's patch asks nothing at any
  load (mutant: points read, not patches); no point returns more bounded than rigid, so the
  pressing body gains no speed against gravity in a breaking step (mutant: a bound released); a
  point's work is spent once (mutant: both sides budgeted).
- *Fixture:* the hall-ram heap and the drive's stuck start, three nudged starts, hosted for the tick.
- *Believable:* a tank down on its belly on free brick chunks is moving again within seconds on
  most starts, not all; the hull comes down 5 to 20 cm over a few tenths of a second; a handful to
  a few tens of chunks crushed a crossing; slabs lying flat under belts stay.
- *Absurd:* belly-held for tens of seconds with chunks over strength under it; the hull rising in
  a breaking tick; a fall past the heap's height; a heap erased by one pass; a heap no tank touches
  losing pieces; a flat slab on soil crushed by a belt.

**2. The pin reads the whole load and holds only what stays and holds.** PRESS's pick, with the
section function on `answer`'s forces; a piece freed for strength gets its bound in the same step,
no lag. Deletes the pin's "leaves out" StandIn and what PRESS lists. PRESS's shadow probe first.
- *Fixture:* pinning's pivot heaps, its twelve single pieces and stack, the stuck drive.
- *Believable:* pieces under stops stop being bedrock; fewer changes of verdict at rest than
  today's 25 to 106 a run (MEASURED PRESS, a reference); a lower ride on heaps; the stuck tank away.
- *Absurd:* verdicts changing by the hundred with the hull under 0.05 m/s (PRESS's refuting line);
  a piece leaving faster than a spinning belt, 4.2 m/s; a heap that never sleeps; the single
  pieces or the stack no longer parking.

**3. Joints under a press: cracked in two.** The landing's field (`Assessment::landing`) fed
presses alone, its energy the work the press spent; timber's baked sections with it. Gate: the
hosted price of that solve a pressed group a step, before any build.
- *Fixture:* a loose panel bridging two chunks under a belt; a board across two chunks; the hall
  ram's long rafters.
- *Believable:* the piece parts at the joint nearest the press and bedded parts hold; one to three
  new bodies a pressed piece; a rafter gives 2 to 4 cm, then snaps.
- *Absurd:* a panel in all its chunks after one belt pass; a part thrown; a board snapping under a
  chunk at rest on it.

**4. #453: the block law's third way.** *Fixture:* the issue's, a rammed fence and hall, more than
three starts, before and after. *Believable:* boards snap at the press; most struck-side rafters
part near it (today 22 of 22 leave whole, MEASURED #453); some still leave whole where fixings are
weaker. *Absurd:* none snaps; every member snaps at every touch; the far roof slope falls more often.

## 7. The two strongest objections

**1. "Crushed matter bears nothing, and the bake's cell decides how much goes at once."** Conceded
in part. Real crushed brickwork is a bed of loose bricks that still carries a tank, lower. Here its
volume leaves: the tank ends on the ground, cover erodes with traffic, and the view cannot honestly
draw 0.16 m³ in one thin layer. Answered only so far: strength and work decide whether a cell goes,
never its pitch, and a cell between its first crack and its last bond stays. The missing law is a
bed that bears (fill the ground carries, or LIVE's run-time cut); it stays a named StandIn, and
slice 1's report counts chunks crushed a crossing and heap height before and after, for the owner.

**2. "The load is not the truth, and the work decides nothing."** A free piece's load is the
solver's split among rigid points, one step old; a held piece's rests are the pin's equal springs.
And under a tank the work is paid in a millimetre, so crushed against cracked is decided by force
in practice. Answered: the bound makes the split harmless (section 2), and work is what stops a
spike or a blow from breaking anything. Conceded: capacity is read on last step's split; the work
lacks its largest term; for brick under a tank this is a strength law with an honest but idle
energy clause. The clause earns its place with timber (centimetres of give) and light pressers.

**To check in source before slice 1.** `reaction_bound` names a budget "one dynamic body's": that
it holds where the other side is a moving piece, and how two writers (`bounded`, this law) order in
a step (BEACH's arm met a schedule ambiguity there). That `contact_transfer` reports a bounded
point's impulse. Whether a hull's cut by a plane exists (`bondsolve::polygon` takes a face).

## 8. Slice 0's answer

MEASURED on GitHub runners, 23 December: the 90 s junction drive, three trajectories, two tanks
each, held ticks after contact; at most 200 ticks of a spell are read. Shares are of the tank's
weight.

| Longest spell | Belts | Free pieces | Pinned pieces | Broke for sure | Would move | Held |
|---|---|---|---|---|---|---|
| Trajectory 2, 59.0 s | 30 % | 51 % | 20 % | 49 % | 19 % | 0 % |
| Trajectory 1, 16.8 s | 39 % | 12 % | 49 % | 20 % | 42 % | 0 % |
| Trajectory 0, 9.6 s | 109 % | not read | not read | not read | not read | not read |

- The refuting line is not met: in both long holds on rubble no weight lies on pieces that stay and
  carry it.
- Both truths are owed, as section 1 says. Trajectory 2's tank stands mostly on free pieces, so
  slice 1 is its fix. Trajectory 1's stands mostly on pinned ones and waits for slice 2.
- Trajectory 0's long spell is on its belts and is not this law's subject.
- Three trajectories of one drive: they choose the order, not a rate. The recorder's proof that it
  changes nothing (the same drive without it) is not read yet.
