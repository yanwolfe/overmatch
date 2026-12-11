# Plank fractures: is cut, second pricing, trim the right frame? (#436), 2026-12-12

Subject: the game's building destruction model, game state only: how a timber member breaks into
lengths. A read-only premise check after three rounds on one path. Nothing was built or run but
one statics script, not kept (section 2). MEASURED: a cited report's run. DERIVED: arithmetic
here, inputs named. READ: a cited file. ASSUMED: chosen here. DESIGN and ATT are
`timber-fracture-design-2026-12-11.md` and its attack; R1 `timber-slice-1-2026-12-11.md`; NOTE
`member-bending-2026-12-11.md`; R2 `member-bending-slice-2026-12-12.md`; DOC
`.agents/docs/design/construction-destruction.md`; PIN `pinning-design-2026-12-11.md`. "The plank
lane" is the unmerged code R1 and R2 measured; "main" is the tree without it.

## 1. Verdict: the cut is right; the second pricing and the trim are the wrong frame

- **The cut stays.** A member with no section can never snap: the owner's objection to main.
- **The block law cannot ask a section.** It is a translation law: a plug slides, and its boundary
  opens or shears (READ `fracture/bound.rs`). Asked of a section it answers double shear, 89.6 kN
  for one pressed fence length (MEASURED R1 `prices.md`). That is the price of a way no member
  gives by: bending parts a section first wherever the load's lever passes `f h / 6τ`, 0.75 of the
  section's depth (DERIVED: `P l = f b h² / 6` against `P = τ b h`; 40.2 and 8.9 MPa READ DESIGN).
  The law has no rotating way, by the owner's 2026-11-05 decision (READ DOC; NOTE section 5).
- **The second pricing repaired the block law's answer to a question it should not be asked.** For
  timber it returns main's own answer, the whole board at its nails, by a longer road (MEASURED
  R1: cut over whole at most 1.000000, the preload set aside). For masonry it adds a way main never
  had, priced without the mass it moves: the fine leaf whole at 394 kN (MEASURED R1), where
  bringing its 8.7 t to the hull's 2.66 m/s within a step asks 743 kN more (DERIVED: 85.6 kN of
  weight and the impact speed MEASURED R2; 31.25 ms).
- **The trim exists to take that masonry way back,** with a solve on a part that changes every
  tick. It tells a board little: 110 of 120 presses still shed the whole board (MEASURED R2),
  because the board's five nailed faces hold 324 N (DERIVED ATT) and its section 1.67 kN across
  2 m (DERIVED DESIGN). With these nails, statics says the board comes off whole.
- **A standing structure hears no contact** (READ DOC, "Bodies in contact"), so nothing can
  truthfully ask a standing section under a push. A push takes a standing member off at its
  fixings, as main does today; the snap belongs to the loose member: struck, landed on, pinned.
- **Half of R2's stops are lines no player reads:** a price 1.12 % above R1's, where the dearest
  board press, 5.4 kN, is 1.1 % of a hull's 503 kN push (MEASURED R2; 503 DERIVED ATT); and a
  house opening of 6.68 m² inside main's own 5.83 to 7.58 (MEASURED R2).

## 2. The four questions

- **The cut alone, to a tank.** Under main's law a pressed board length gives alone at 89.6 kN
  after 21 J, a median 40 and at most 223 times its whole board's price (MEASURED R1, at rest).
  Six pressed lengths are 534 kN against the hull's 503 (DERIVED DESIGN): a creeping hull stalls
  on a fence. It was never rammed (READ R1 `rams.md`: its arms are main, and the cut under the new
  law). In play only that stall matters; "no dearer than its whole member" to eight digits does
  not. It is also the one arm where a slow push takes one length out of a standing board: the
  look, at 54 times bending's price (DERIVED: 89.6 / 1.67).
- **Is the rigid struck length at 1.6 m the shared cause? No.**
  - *The double cut is the landing's pass:* every bond past its limit cracks before the field is
    solved again (READ `debris/crumble.rs`, the failure loop). Free-bar statics with the rigid
    acceleration removed, on the 12 fence boards' baked cuts (READ R1 `prices.md`), W 2.08e-5 m³,
    40.2 MPa, a blow at mid-length at R2's MEASURED peaks of 1.30 to 1.71 kN (DERIVED, the script):

    | pass | 1.6 m, as baked: 12 boards | 0.8 m: 300 draws |
    |---|---|---|
    | all at once, as built | 2 to 6 open two cuts (R2 MEASURED 5) | 224 to 300 open two |
    | worst first, solved again | none; one each at most, within 1.00 m | none; within 0.37 m |

    Once a cut parts, the struck fragment's peak moment is at most 0.30 of the whole's (DERIVED:
    under the blow, `4 F' L' / 27` against `F L / 8`, with `F' = F m_f / M`, READ `crumble`; 0.12
    to 0.25 for a cut 0.2 to 1.2 m off). A finer pitch alone makes the double cut worse. The pitch
    decides only how far the one cut lies from the blow.
  - *The pricing trouble is pitch-free:* two sections shear at 89 kN whatever the length between.
    What the two share is a reader asking a section a question it cannot answer.
- **Where the cost goes.** Not to planks: the fence's tick is 3.0 to 3.8 ms mean, 5.4 to 8.5 ms
  worst, its block law 30 to 74 µs (MEASURED R2). Every budget failure is the fine brick wall, 820
  chunks in one part (MEASURED R1), a fixture (READ NOTE):
  - main alone runs its five impact ticks at 21.5 to 34.9 ms, block law 2.0 to 17.4 and structure
    7.6 to 20.2 ms (MEASURED R2 `rams.md`): over 31.25 ms before any plank work;
  - R1 added a 741-chunk leaf freed in one tick, 44.5 to 47.5 ms, while its block law fell to 123
    to 134 µs from 881 to 975 (MEASURED R1);
  - R2 added 43 to 76 ms of block law and 297 to 461 ms of CPU a tick (MEASURED), attributed to 11
    to 21 repeated factors of the leaf's free body (DERIVED R2; no profile shows it). The size
    fits: 4,452 unknowns at band 96 (DERIVED NOTE) are 41 M operations (DERIVED: n b²) against
    44.9 M MEASURED. A 10-length chain factors in 21,000 (DERIVED: 16,408 for 8 chunks, READ DOC).
  - Unpriced: the plank lane's landing factors the falling piece's whole chunk graph each landing
    (READ its `crumble_landings`), the path DOC rejected at 25 to 35 M operations a tick.
- **What moves off the tick.** Whatever is a function of a design: an intact member's kernel and
  its compliance at each site, at load, as `Assessment::kernels` is today. A cracked chain's runs
  factor in microseconds and need no move. Torn ends and splinters under the pitch are the view's
  (#431). What reads this tick's contacts stays (ADR-0037); the trim's factor cannot be kept, its
  matter changing on every tick a plug leaves.

## 3. Formulations, each attacked

**F1. Sections are the kernel's.** No pricing change: `fracture/bound.rs` is main's, line for line.
- *Standing.* A body that presses a length presses its intact run: the lengths joined by intact
  sections, a section being a seam whose normal is its chunks' grain (READ: `Material::grain`
  exists on main). The gather (`breakage/bounded.rs`) closes the pressed cells over sections
  before `connected`. A run has its whole member's outer faces, so it gives as main's whole board.
- *Loose.* The kernel asks the sections at every load on the member: a blow (the landing law, a
  hull's blow included), a hole (`Assessment::holes`, built), the pin (PIN slice 3). The load
  chooses the break among the baked sites.
- *Against the failures.* No part plug, so no leaf leaves whole and no factor is paid on one; the
  fine wall returns to main's 32.7 to 34.9 ms worst tick, main's own overrun. The double cut needs
  the pass changed (section 2). "110 of 120" becomes 120 of 120 by design: the gap, in section 6.
- *Against the rules.* Grain is material data, no body type or mass (base truths). The pitch loses
  its block-law job (one number, one job). The second pricing and the trim go in the same change
  (one path). The gather stays per owner and a landing per group (parallel by ownership). The cut
  is baked and no sim state is added (ADR-0014). Server only (ADR-0037).
- *Against the ban.* A section lies inside every plug: the owner's reading, section 6.
- *Errors that stay, named.* A member held by fixings stronger than its section gives at the
  fixings' price (no shipped member is, READ ATT). A section at grade against buried matter is
  still priced in shear (whether any is shipped: not read). A length never snaps again. The one
  cut lies up to 1.2 m from the load at 1.6 m (DERIVED: half of a 2.4 m piece, READ DESIGN).

**F2. A member law cuts at run time.** Whole bake, as main. At each blow or pin, closed-form
free-bar statics along the grain from the member's contacts (section 2's script is the law); past
40.2 MPa the chunk splits at the station of peak stress. No block-law change, no baked position.
- *Attack.* Every table is indexed by chunk: fates, pools, holes, record events, `Piece`
  membership, hulls "built once when its kind is admitted" (READ `construction/hulls.rs`,
  `breakage.rs`). A station needs sub-chunk addresses through the record, the view and the damage
  model's intake; ADR-0014 holds only if both sides build the halves from the record's station.
  It is a second bending law beside the lattice (one path), closed-form only for a straight prism:
  F1 at a pitch of zero, buying a position finer than F1's 0.4 to 1.2 m, which no player reads in
  a heap, for 4 to 6 bay-days (ASSUMED: it crosses the wire and the view).

**F3. A plug pays for the mass it moves.** A pricing change, no trim: R1's three plugs, each way
charged the force that brings its plug to the body's closing speed within the step.
- *Attack.* It returns main's punch at speed: the leaf at 394 + 743 = 1,137 kN loses to 536
  (DERIVED). But the term holds the step, a `Resolution` stating a law: the same press takes the
  leaf whole again under 0.51 m/s (DERIVED: 142 kN × 31.25 ms / 8,726 kg). The solver charges the
  inertia again once the plug is loose, since it leaves at rest (READ DOC). A board's term is
  1.5 kN (DERIVED: 17.9 kg), so it still leaves whole: for planks it is F1 plus a masonry change.

**F4. The solver carries the chain.** Each length a body, each section a breakable solver joint at
the section's stiffness and strength; the engine decides which site breaks.
- *Attack.* Standing members are static, so a ram is unchanged. A stiff joint in an iterative
  solver returns what it stored when it breaks, the spring the owner named, and taming it is
  damping (banned). Breaking on a solver impulse lets the substep count state a strength. A body
  and collider a length is DESIGN's 12 to 22 µs a chunk a tick, always. Engine API not read.

**Rejected in a line.** A rotating way in the block law: first yield always wins (NOTE section 5).
Fracture drawn only: the server's boards stay unbreakable, and a 2 m board changes a drive.

## 4. The pick: F1

- **Keeps from the plank lane:** the dry row (40.2 MPa along the grain, 2.4 across, the
  across-fibre fracture energy), the scab's least tension, `Pattern::Lengths` with its pitch and
  `wander`, wall_boards rebaked, the centroid lever, the along-grain modulus, the landing's series
  compliance, the test that every laid member holds its own weight, forks F23 and F24.
- **Deletes:** `Moves`, `Bonded`, the three plugs, `Standing::way`'s trim with `free_body`, `trim`
  and `carried`, `Kernel::giving` and `first_give`, the test that pressed cells hold no more than
  their bonded part with the fixtures R1 moved for the leaf plug, kill line 2, DESIGN's slice 6.
- **Changes:** the landing reads its compliance from the struck part's kernel, not the piece's
  whole chunk graph; its pass leaves to the next solve any failure sharing a chunk with a bond it
  has just cracked.
- **Adds:** the gather's closure over sections, and one test: the block law parts no intact
  section (mutant: the nearest length pressed alone, 89.6 kN on the cut fence; the kernel relies
  on being a section's only asker).

Slices to the playable build, each from three nudged starts, absurd ends first:
1. **Sections out of the block law** (now; PIN's lane edits `track/contact/run_face.rs`, READ
   ATT). *Reports:* fence creeps (absurd: any stall; believable: R1's 0.748 and 0.888 m/s, boards
   leaving as chains); the fine wall and wall_brick at 10 km/h (absurd: a leaf whole); the fir's
   creep, told either way: R1's left whole at 135 to 137 kN by the plug this deletes, and main's
   holds its sections at 33 to 43 MN (MEASURED R1).
2. **The landing reads the member, one crack at a time.** *Reports:* R2's drops and section 5's
   strikes; masonry landings before and after, once (fragments, operations, landings that reach
   main's 16 passes), an observation.
3. **Broken ends drawn** (DESIGN slice 2, unchanged).
4. **The pin asks the sections** (PIN slice 3, unchanged; PIN is under its own fresh look).
5. **The shipped buildings:** house_1 and hall_1 take `Lengths`; `Whole` and D1 go; the hosted
   collapse on three trajectories. Absurd: a mean tick past 18.75 ms where whole timber's was
   under; run colliders, below, are then built before this lands.

After the owner drives, if asked for: one collider for each intact run, with the building's 0.8 m
pitch along the grain (deletes `TIMBER_PITCH_M`; a member then costs a collider a snap, not a
site); nails stated by joint kind, with R2's trim narrowed to a pressed run (git holds it).

## 5. The cheapest check that could refute it

In a bay's `tmp/`, on the plank lane as it stands, before any slice. The standing half needs no
run: it is main's shipped behaviour, with R1's fence creeps its cut arm.
1. Add the one condition to the landing's failure loop and rerun R2's drops (its harness was not
   kept; `drops.md`'s header describes it). *Refuted* if a face-down landing from 3 m still opens
   two cuts (DERIVED: none of 12), or anything opens flat or end first: the double cut is then not
   the pass's, and section 2 is wrong.
2. In the same harness, strike each free board at mid-length with a rigid face at 10, 20 and
   40 km/h. *Expected* (DERIVED: R2's peaks are 0.169 to 0.223 kN for each m/s of closing speed;
   the script's statics): the blow reads 23 to 30, 45 to 60 and 90 to 119 MPa, so no board opens
   at 10, a cut within 0.2 to 0.7 m opens at 20, and every board opens once at 40. A hull's width
   brings these down to as little as 0.54 of that (DERIVED: a load spread over 3.7 m, ASSUMED, of
   8 m). *Refuted as a frame* if a board snaps at 10 km/h or none does at 40: the loose member
   would then show a plank fracture at a touch, or none at a ram.

## 6. Cost (DERIVED) and what the owner decides

- **Server.** Standing: main's. A kernel event: 2,000 operations a chunk at 0.47 ns each (DERIVED:
  44.9 M in 20 to 22 ms, MEASURED R2): 10 µs for a 10-length course, 0.3 ms for house_1's 26
  boards landing in one tick at three passes. Colliders at 1.6 m: house_1's 84 and hall_1's 415
  more chunks, at most 1.0 to 1.8 and 5 to 9 ms a tick while all are loose and awake (DERIVED
  DESIGN): the one unknown, measured hosted in slice 5.
- **Build.** R1 ran from design to report in 5.0 h and R2 in 2.4 h more (MEASURED, the plank
  lane's commit times). Slices 1 and 2 are smaller than either, half a bay-day each; slice 3 a
  bay-day; slice 5 a bay-day and a hosted night (all ASSUMED); slice 4 is PIN's.

The owner decides:
1. **The gap.** Under a slow push a standing board comes off whole, as today, and snaps only once
   struck at speed, landed across something or driven over; a fence pushed over on flat ground
   keeps its boards whole. The houses do not wait on this: their roof members fall onto rubble,
   where a 2 m drop across a brick opens a cut in 8 of 12 boards (MEASURED R2), and are then
   driven over. Decided here: ship it. If standing boards should snap in place, the missing truth
   is the nailing: one density serves every nailed joint (READ `attachments.ron`), and its 10.7
   nails per m² give a fence crossing 0.21 of a nail, 65 N, where two nails are 608 N (DERIVED:
   304 N a nail, 0.02 m²) and five crossings 3.0 kN, above the board's 1.67 kN.
2. **The ban's reading.** A section never bounds a block-law plug. Read here as no bond that
   stops answering: the kernel asks it at every blow, hole and pin, and the block law never asked
   a bond inside its plug.
3. **The pitch** stays 1.6 m for the playable build (F24), with F1's named errors: a board over a
   gap `S` under a track stays whole about `1 − S/1.6` of the time (DERIVED DESIGN).

Not verified: nothing here ran in the game; whether `crumble_landings` judges groups in parallel;
whether any shipped member is footed; the fir's cells against the section rule; W179.
