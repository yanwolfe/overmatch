# A member bends: one law for the ram, the landing and the pin (#436, #354), 2026-12-11

Subject: the game's building destruction model, game state only: what a wall leaf or a timber
member does when a hull rams it, when it lands and when a track pins it. A read-only fresh look;
nothing was built or run. MEASURED: a cited report's run. DERIVED: arithmetic here. READ: a cited
file or source. ASSUMED: chosen here. LANE is `timber-slice-1-2026-12-11.md` at `ed3ae2f43`, DESIGN
`timber-fracture-design-2026-12-11.md`, PIN `pinning-design-2026-12-11.md`.

## 1. Verdict: one law, already built, with two wrong inputs and three readers missing

**The law exists.** A part is rigid chunks joined by compliant patches (`bondsolve::Edge`): a
patch's stiffness spreads a load, and its peak traction `N/A + M c/I` (`Edge::stress`) says where
it breaks. `parts::Kernel` solves it inside one part. That is bending, compliance and capacity both.

| LANE finding | what it lacks |
|---|---|
| a brick leaf leaves whole at 394 kN | a reader: the part plug moves the leaf as if rigid and unbreakable |
| a fir leaves whole on its root plate | the same reader; its sections are never asked |
| a board snaps at 1 to 4 cuts on landing | a reader: the blow's peak is the contact's stiffness alone, no member in it |
| the pin's snap (PIN slice 3) | a reader, already designed: `Kernel::hold` on the pin's loads |
| a cut length 2.7 to 8.4 % dearer at rest | an input: a joint's lever is `cbrt(V)/2` (READ `bondsolve.rs:591`), so a cut changes stiffness |
| DESIGN's "the row's 118 MPa is across it" | an input: one modulus a row, across the grain |

**Not bending, and named so they are not folded in:**
- *A fixing yields before a section.* The fence's 324 N of nails is the lane's part plug. It stays.
- *The root plate's 1.0 MPa lateral cohesion* is an `Unknown` stand-in. The plate's stated fact is
  an overturning moment, which a translation plug cannot read. Data, for its own lane.
- *Inertia.* A plug must also be brought to the hull's speed. True, and it too would keep a fast
  ram local, but the creep needs bending anyway. Not proposed.
- *The loose length* (DESIGN section 3) never snaps again: it holds no bond to ask.

## 2. The formulation

### Inputs: make the lattice bend as its member does

- **The lever is the chunk's centroid distance to the joint plane, along the joint normal.** It
  replaces `cbrt(V)/2`. A chain of rigid lengths with patch stiffness `E / (l_a + l_b)` per area
  has hinge stiffness `E I / spacing`, a Timoshenko beam's own discretisation (DERIVED; the form is
  Kawai's rigid-body spring model, ASSUMED from memory, not read). Geometry: no new number.
  - Today a 1.6 m board length reads 0.100 m where its half-length is 0.8 m, and the whole 8 m
    board reads 0.171 m where its half-height is 0.100 m (DERIVED). Its rests are 1.71 times
    stiffer once cut, so more weight runs down the stack and less through the nails: LANE's 4 to
    13 % more compression on a cut board's faces (MEASURED `preload.md`; the cause DERIVED here).
- **Young's modulus along the grain, a new row fact:** 11,200 MPa for the dry row (READ DESIGN:
  W179 Table 5, the population the 40.2 MPa comes from; the fetch here timed out, not re-read). A
  joint whose normal lies along its chunk's grain reads it; one across reads the shipped 118.23 MPa
  (READ `materials.ron:438`), which the scab law and contact stiffness keep. A section's hinge is
  12 times too soft today (DERIVED: 118.23 / 11,200 x 1.6 / 0.2). The three green rows' value is
  `Unknown` until a green modulus is read.
- **Masonry's counterpart is already data:** 8.6 GPa, isotropic (READ `materials.ron:670`, BIA TN
  3A). Shear moduli stay: a 2 m bay's shear deflection is 3.5 mm against 96 mm of bending (DERIVED).

### Ram: a plug moves a part only as far as the part's bonds carry it

The lane's three plugs stay, and the least still holds. One step is added to a way's least plug
where it takes a part whole (`Standing::way`):

1. **Loads the price already names:** the push spread over the pressed cells, and at every face
   of the plug's boundary, the ground's included, the resistance the price sums there, against the
   slide. They balance; a leftover moment is the part's rigid acceleration (`accelerating_frame`).
2. **One solve of the part's kernel as a free body** (its ground joints released: they are
   yielding faces here, not supports) gives each inner bond the push `P_j` at which it reaches its
   limit, on the straight path from the gravity field to those loads.
3. **The carried piece `S`** is what stays bonded to the pressed cells once every bond with `P_j`
   under the plug's price is taken out. The plug moves `S` and the cells behind it, nothing else.
4. **Its price:** the greater of `S`'s own outer faces' resistance and the largest `P_j` on its
   cut. Never above the plug's price (DERIVED: fewer faces, and every cut bond failed below it), so
   LANE's test "pressed cells hold no more than their part" stands.
5. **Only the cut parts.** The other bonds past their limit are untouched: once `S` is free the
   rest is unloaded. That answers the attack on `hold` failing every bond from one solve.
6. **Work:** the cut bonds' fracture energy with the outer faces', as `price` sums today. The
   member's strain energy is not charged: a standing collider cannot show a bow, and the hull's
   travel through it would read as overlap. Pieces still leave at rest.

Where a cells plug holds less than the part, bending is not asked. So main's punch is untouched,
and one error stays, named: a member built into matter stronger than its section still holds by
its sections' shear (89 kN a length, DERIVED DESIGN). No shipped timber is held so (READ ATT).
DESIGN's slice 6 in full is this same solve with every plug trimmed before the least is taken. It
moves every masonry ram and waits for the owner's drive, as DESIGN placed it.

### Landing and pin: the same solve

- **Landing.** The blow's spring is the contact's (`contact_law::peak_force`) in series with the
  group's own compliance at the patch: `C = 2U / F²`, the strain energy (`Edge::energy`) of a unit
  force there, balanced by the group's rigid acceleration as `Assessment::landing` balances it. The
  peak solves `½ m v² = Hertz's work + ½ C F²`. The bonds are then judged at a force the member
  can deliver. The energy bound stays but no longer counts the snaps.
- **Pin.** PIN slice 3 as designed: the pin's loads into `Kernel::hold`, the worst bond first.
  Statics; it gains only the corrected inputs.

### Adds, deletes

- **Adds:** the lever and the modulus; a free-body kernel beside an anchored part's; first-limit
  pushes on `Kernel`; the trim in `Standing::way`; the series term in the landing's peak.
- **Deletes:** the cube half-length and its text in the design doc; one modulus for a grained row;
  DESIGN's slices 3 and 6 as separate laws; LANE's fixture that reads a pressed leaf's courses
  inside its plug; kill line 2's "up to the preload's redistribution".
- **The lane's extra pricing does not go.** Fixings yielding is no bending fact, and without the
  part plug a cut board is back at 89 kN. What goes is its rigid part.

## 3. Predictions, absurd ends first

Leaf: 8 x 2.7 x 0.25 m (READ `wall_brick.wall.ron:23`), seam 0.69 MPa tension, 0.165 MPa cohesion,
friction 0.65 (READ `materials.ron:627-684`). Its 394 kN footing (MEASURED LANE) is 330 kN of
cohesion and 64 kN of friction under 98 kN of weight: 49 kN/m (DERIVED). A vertical section holds
19.4 kN·m (DERIVED: 0.69 MPa x 2.7 x 0.25² / 6).

| case | absurd | predicted |
|---|---|---|
| fence creep | any stall; a pushed board parting at every cut; a price above LANE's | Least forward speed as LANE's 0.748 and 0.888 m/s: every bound only falls. A board's 1,781 N (MEASURED LANE, median) asks 1,781 N·m at a mid push against the section's 837 (DERIVED: grip ASSUMED even along 8 m; W 2.08e-5 m³), so it parts at the cuts within 1.26 m of the push, at 1.1 to 1.7 kN. The pressed stretch leaves, 1 to 3 lengths, not five; the ends stay nailed. The nose travels 0.07 to 0.11 m into a board before it snaps (DERIVED: 120 J of an `Unknown` fracture energy) |
| brick wall, 10 km/h | whole off its footing; a hull stopped | The part plug wins at 394 kN and is trimmed: its loads ask 114 kN·m at the patch's edge and 212 at its middle, 5.9 and 11 times a section (DERIVED: patch 3.7 m ASSUMED). The pressed columns leave at 36 to 182 kN (DERIVED), under main's 536. Later ticks are main's punch. Opening about main's: 8.7 to 9.0 m² fine, 13.8 to 18.9 m² shipped (MEASURED LANE's base) |
| drops, board across a brick | two cuts in one landing; a cut over 1 m off; any cut flat or end first | The peak falls from the order of 100 kN to 0.8, 1.1 and 1.4 kN from 1, 2 and 3 m (DERIVED: C = L³/320EI = 5.5e-4 m/N, 17.7 kg, all the fall's energy into bending ASSUMED, an upper end). The middle reads 38, 54, 66 MPa, a cut `d` off reads (1 − d/4)² of it. From 1 m none opens (at most 35 MPa at 0.18 m); from 2 m only a cut within 0.55 m; from 3 m only one within 0.88 m. LANE's second cuts, 1.21 m and farther, read at most 32 MPa |
| fir, creep | a hull stopped; a trunk cut at every section | As LANE, whole at about 135 kN: its sections read 0.55 to 0.8 of 36 MPa (DERIVED: 0.41 m at the plate from 0.132 m², 0.36 m at 1 m ASSUMED). Thinner, it snaps at the nose and the stump stays |
| house face, hall wall | a shipped part cracking at rest; an opening outside LANE's spreads | Unchanged in kind: no part plug wins there (MEASURED LANE: both arms alike). Every preload moves a little with the new stiffness ratios: an observation |
| cost | a mean tick past 18.75 ms where it was under; a worst tick past main's | Shipped: one or two columns a trimmed plug, under 0.1 ms (DERIVED: a 31-chunk leaf is 186 unknowns; house_1's largest kernel solves in 2,256 operations, READ design doc). Fine wall, a fixture: about 1.7 M operations a column (DERIVED: 4,452 unknowns, band 96), 1 to 2 ms at a nanosecond each (ASSUMED), on the ticks its part plug wins. Its worst tick returns from 44.5 to 47.5 ms to main's 32.7 to 34.9 (MEASURED LANE, local): no whole leaf crumbles. Main's own overrun stays. Hosted: Unknown, nothing here ran there |

Kill line 2: a cut board's lever no longer reads its volume, so the 2.7 to 8.4 % gap should fall to
rounding (DERIVED). If it stays, section 2's cause is wrong.

## 4. The cheapest refuting fixture

**One solve, at rest, no physics, in the lane's `tmp/`:** the free kernel of `wall_brick_fine`'s
leaf and of `wall_brick`'s under LANE's own winning plug (the 70 pressed cells, 393,906 N, its
footing faces' resistances). It lists the bonds past their limit and the carried piece.
- *Refuted* if no bond is past its limit: the leaf carries its footing and still leaves whole.
- *Refuted* if the piece is still joined to the flanks through upper courses that held: one solve
  is then not enough, the cut needs worst-first solves, and the cost claim falls with it.
- The same harness over wall_boards' 150 presses reports each trimmed board's cuts and price.

Then, each cheaper than a ram: `preload.md` again after the lever change; the lane's drops harness
with the series compliance; a test that a cantilever chain's tip deflects as `P L³ / 3EI` within
its discretisation's DERIVED bound, which the cube half-length fails on any slender section.

## 5. Rejected

- **Refuse the part plug where the part cannot carry it, and nothing else.** A mid-pressed board
  cannot carry its own 1,781 N (above), so it falls back to its sections' 89 kN: six lengths pass
  the 503 kN a hull pushes (DERIVED DESIGN). LANE's kill line 1, built.
- **A bend as a competing way that cracks the first bond to reach its limit.** First yield is far
  under the punch (tens of kN), so it always wins. The hull is returned almost nothing while
  cracks advance one generation a step, and it travels 87 mm a step at 10 km/h into cells that
  still stand. Each crack also factors the kernel again.
- **The structure check hears the contact's returned force.** At the punch's 536 kN one solve puts
  the whole base past its limit: the landing's error, moved to the ram.
- **The elastic field on real supports.** A stiff footing takes the push under the patch, the
  leaf's bonds read idle, and the leaf still leaves whole. The plug's own limit loads are the ones
  that ask whether the far footing can be reached.
- **Hinge mechanisms searched** (a panel on yield lines, about 120 kN, DERIVED: 4 x sqrt(19.4 x
  49)): the truest static answer, and a cut search the owner's 2026-11-05 decision excludes.

## 6. The standing ban

- *No contact or bond stops answering.* The trim changes which matter a priced plug moves. Every
  pressed cell still returns its way's bound, and a bond parts only as a spent plug's boundary.
- *No phasing.* Nothing is hidden from the narrow phase. The overlap is the step's (F22) and a
  board's fracture give, at its bound throughout.
- *No tuned number.* The new number is a `Measured` modulus; the lever is geometry.
- *No size or count limit.* Every part a least plug takes whole is asked; a one-chunk part has no
  bond. Asking only the least plug is a scope with its named error, not an admission.
- *No admission by type or mass.* It reads bonds, faces and loads. Mass enters as inertia alone.
- *No damping, decay, threshold or grace period.* A bond's limit is its row's strength. Nothing is
  remembered: the trim is read from the state on each priced step.

## Decision

Bending is one law and the game has it: the joint lattice. Build its readers, not a new law.
1. **Inputs first:** the lever along the normal, Young's modulus along the grain, the chain test,
   `preload.md` again.
2. **The ram's trim,** after section 4's fixture passes at rest. The lane's three plugs stay.
3. **The landing's series compliance,** then the drops.
4. **The pin** as PIN slice 3.

Not verified: W179 was not re-read; no solve was run, so every prediction is DERIVED; whether one
free-body solve cuts a 2D leaf cleanly is exactly what section 4 tests; hosted cost.
