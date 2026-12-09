# Wall release, design B: the ram pays for the breach (paper design, 2026-12-10)

Subject: the game's destruction model, game state only: how a rammed masonry wall's cells come
free and how the freed blocks move. Paper design; nothing built or run. Every number is MEASURED
(a report holds it), DERIVED (inputs given), READ (code or a design doc at HEAD) or ASSUMED.
Sources: the spring report (12-09), the release probe (12-10) and its tables, the coarse chunks
look (12-07), the strength-limited-contact design (11-21), the in-step parting review,
`bounded.rs`, `fracture/bound.rs`, `reaction_bound.rs`, the vendored Avian. The per-solve trace
(`wall-release-trace-2026-12-10.md`) did not exist when this was finished; section 4 states what
it would have to show. Bake assumed: 0.5 m; what changes at 0.8 m is marked.

**Decision.** One closed-form decision between steps, where `release` runs today. It frees, before
the next step, the standing matter that step would otherwise find a ram-driven block squeezed
against and let go of mid-solve: generation after generation along the push, while the ram's
kinetic energy and its travel in the step pay the wall's prices. The ram is charged the work.
Freed plugs are ordinary bodies, born at rest, before the solve that first drives them. No fork
line, no seam call, no authored number. The first-touched generation stays as built (section 3).

## 1. The mechanism, in one paragraph

Today a wall block comes free at rest, a hand's width inside the tank's nose and jammed against
the wall still standing behind it. In its first step the solver squeezes it between the two, the
standing wall lets go part-way through, and the block shoots out. In B the tank pays for that jam
before it happens. After each step, for every block the step broke, the game asks: when the tank
shoves this loose block next step, what standing wall is it shoved into, and has the tank the
energy and the travel left to break that too? If so, that wall is broken now, the tank is slowed
by exactly the work it cost, and the question is asked again for what lies behind, until the
energy or the step's travel runs out, or there is open air. All of it is real loose blocks before
the next step starts, so the solver only pushes loose blocks into loose blocks, into air, or into
wall the tank cannot break this step, which holds for the whole step instead of letting go in it.

## 2. The laws

Kept as built (READ, `fracture::bound`): a way of giving has a price, force `F` (N) and work `W`
(J); the give is `δ = W/F` (m), never authored; a standing block returns at most `F`, its bonds
take the work bodies do on it (`taken`, J), and it is freed when that work is done. A belt's block
is already freed on a closed-form crossing read from the belt's speed at the step's start
(`crosses`, `settle`). B gives every presser that form, one step ahead, and follows it through.

- **L1, who presses (momentum).** A block is pressed by a train: the body the solve found on it
  and, through last step's manifolds, every body leaning on that one from behind the push (normal
  within `BEHIND`, cos 45°, READ; not separating), and so on back. Body `i` brings its closing
  speed `c_i` (m/s) along the push at its bearing point and its effective mass there `m_i` (kg,
  as the solver forms it): `E = Σ ½ m_i c_i²` (J). A plug freed in this decision joins its
  presser's train at rest. Nothing asks what a body is.
- **L2, pays (bonds let go after a work).** `E ≥ W_left`, with `W_left = W − taken` (J). Only
  kinetic energy is read before the step: a press that pays by a persisting force (drive, weight)
  at no speed is paid inside the solve, as today.
- **L3, crosses (kinematics).** `g/c + δ_left/c ≤ t_left`: the gap `g` (m) to the block and the
  give it has left, at the head's closing speed `c`, fit in the time the step has left (s): the
  as-built `crosses`, with the gap and a running clock.
- **L4, the charge (work and energy).** When L2 and L3 hold the plug is cut (`cut`, `depart`,
  unchanged) and each body of the train loses `ΔE_i = W_left · E_i/E`, as an impulse
  `J_i = m_i (c_i − √(c_i² − 2ΔE_i/m_i))` (N·s) against the push at its bearing point. Bodies at
  one speed slow equally (DERIVED), a rigid train's own answer; a body that brought no energy is
  charged nothing. The work is taken before the plug parts, in the same decision.
- **L5, follow the push (rigid contact).** The standing cells a freed plug's boundary closes on
  along each push of its presser (`BEHIND`) are the next pressed cells: priced by `give_along`
  against the same train, at its speed after the charge and after taking up the plug's mass
  (momentum kept, `c ← c·M/(M + m)`, DERIVED), in the time L3 left. The loop ends at a free face,
  where the push runs into ground or buried matter (no way open, READ), or where L2 or L3 fails.
- **L6, what is not freed holds.** A block the closed form says will not be crossed this step
  answers through the as-built bound for the whole step, and its work is counted as today.

No new number: `BEHIND` (DERIVED in code); the gap `g` is `LOOSE_GAP_M`, 1 mm (READ). Fixtures
below: hull 57.0 t at 6.48 to 6.51 m/s (MEASURED), 1.20 MJ (DERIVED, ½mv²); step 31.25 ms in six
substeps of 5.2 ms (READ, DERIVED); travel 0.20 m a step (DERIVED); single-leaf `F` 250 to 470 kN,
`W` 3 to 10 kJ (READ, 11-21 fixtures), so `δ` 6 to 40 mm, crossed in 1 to 6 ms (DERIVED); a 10 kJ
charge slows the hull 0.027 m/s (DERIVED, W/mv). The 0.5 m bake's prices are not measured (P3).

## 3. Where it lives

- **`construction::fracture::bound`** (pure): the standing cells behind a freed plug along a push
  (the face test `walk` already makes) and the loop `pay_ahead(standing, press, train, dt)`, which
  returns the plugs to cut and the charges. It reuses `give_along`, `Price::left`, `crosses`.
- **`construction::breakage::bounded`**: `release` keeps its work count (`settle`), then runs the
  loop per owner from two starts: the blocks the step spent (as today) and the pressed blocks
  whose train pays and crosses in the coming step. `cut`, `depart` and `spawn_prepared` are
  unchanged. Trains are read from `ContactGraph`, which `bound_contacts` already reads.
- **Schedule.** `FixedPostUpdate`, after `PhysicsSystems::Writeback`, in `LawSet`, before
  `apply_deposits` (READ): after step N's last substep and before step N+1's narrow phase, so a
  freed plug is a body in the solve that first drives it. Inside the step nothing moves: the
  narrow phase, `bound_contacts`, and the substeps' `deal`, `account` and `limit` stay (READ).
- **The seam.** None added. `avian_ext::reaction_bound` and the fork's bounded-contact hook are
  untouched; the charge is a write to `LinearVelocity` and `AngularVelocity` between steps.
- **Parallel work.** Owners are decided in parallel as today (`per_owner`); owners that share a
  train go in owner order, each reading what the last left of its energy (the named dependency).
  Charges, entries, deposits and departures commit in owner order.
- **The first-touched generation.** A fast ram's manifold on a wall first exists in the step whose
  first 1 to 6 ms cross the give; no body joins the solver after `PrepareSolverBodies`, and
  contacts are made once a step (READ). So it is paid in-solve and freed at the slot as today, up
  to 0.11 m inside the presser (MEASURED). A body sooner takes a geometry query before the step
  and the engine's speculative reach on the ram (#371) together: two mechanisms against an
  overlap that asks only 0.8 to 2.0 m/s once nothing pinches (MEASURED). Not in B.
- **Deletes.** The one-generation claims of the `Resolution` paragraph in `bounded.rs`, and
  "nothing is predicted" in both module docs: one prediction is now stated, that a train that can
  pay keeps its speed along its push for a step. A spent block leaves by the same loop.

## 4. The launch

**Assumed in-step mechanism: hold, then cut.** A block freed at rest sits between the hull's
contact and bounded standing points. Each pass the hull's contact (dynamic colour, solved first)
gives it about its own momentum at hull speed and the standing points (static colour, solved
last) take it back, so both sides' impulses grow to several times the block's momentum (MEASURED:
the hull gives 4.2 to 11.6 times what the block leaves with; blocks held at 1 to 2 m/s show
J_hull/momentum of 9 to 4207). The ledger reads closing speed at substep boundaries, so a block
held still does no work on its holders and they stay: a 145.5 kg block at 6.5 m/s carries
0.95 kN·s against the 1.3 to 2.4 kN·s a substep a 250 to 470 kN bound returns (DERIVED). When a
holder's bound or budget cuts inside the solve, the block keeps the imbalance: 7.5 to 12.0 m/s
past the hull, no smaller at 128 Hz (MEASURED), which fits a count of passes and not a depth.

**What B changes.** The holders a ram can pay for are gone before the step, and the ram has been
charged. The block is pushed into loose blocks or air, and a loose block cannot take momentum
back and then let go. What the ram cannot pay for holds for the whole step (L6), so nothing is
cut inside the solve by a press the slot saw. The overlap at birth stays and asks 0.8 to 2.0 m/s
(MEASURED). Expected: a first block leaves at hull speed plus that, under 2V (13.0 m/s, DERIVED).

**Readings that kill it.**
1. The trace shows the excess speed arriving while every standing point still answers and none is
   cut, clamped at its bound or out of budget. Then there is no letting-go to pre-empt.
2. The points that hold the block are ones the loop cannot free: terrain, buried or unbreakable
   matter, or cells behind no push of the presser. In the one committed sample (`trace.txt`,
   piece 6383) the largest standing contact pushes the block along (−0.43, +0.79, −0.44), so its
   cell lies the other way: within `BEHIND` of the hull's downward contact (+0.24, −0.93, +0.30),
   cosine 0.97, and outside the cone of its forward one (+0.70, 0, +0.71), cosine 0.61 (DERIVED;
   that the hull's faces pushed the same ways the step before is ASSUMED). B reaches it only
   through that face push. If that cell is buried, or the terrain carries the excess, B does not
   remove this launch: the missing truth is then how a block squeezed against matter that cannot
   give gives itself (a crush law), which is not B's premise.

**If the trace finds another mechanism.** Overlap bias alone: the probes rule it out, and B leaves
the overlap. An imbalance with no cut: B still removes the standing end wherever the ram can pay.
A block born in the ground: section 6. One pressed into the ground by a plate: not addressed.

## 5. The breach rate

Along a push the loop frees generations while `Σ(g + δ_left) ≤ c·t` and `ΣW_left ≤ E`: a count per
metre of ram travel and per joule, with no step in it; two half steps free what one frees
(DERIVED). At the single-leaf prices 5 to 27 generations fit in one step's 0.20 m (DERIVED:
0.20 / (δ + 1 mm)), so energy and free faces end the loop sooner than time does. The first-touched
generation follows the step only in its overlap at birth (at most `c·dt`): the nose needs a new
layer every 2.5 steps at 6.5 m/s, and one generation a step is 16 m/s of breach (DERIVED, 0.5 m ×
32 Hz). Today's counts follow the step: 7.0 to 20.0 cells a step in the first 0.125 s at 32 Hz
against 5.5 to 6.7 at 64 and 128 Hz (MEASURED).

**At 0.8 m.** One generation a step is 25.6 m/s (DERIVED). The mean wall chunk is 343.4 kg against
145.5 kg (MEASURED), hull to block 166 to 1 against 392 to 1 (DERIVED), and first blocks already
stay under the ceiling (at most 6.9 m/s, MEASURED): the loop matters less and the foot is the main
change. Joint faces are 2.56 times larger (DERIVED, 0.8²/0.5²): prices rise, generations fall.

## 6. The wall's foot

Today the soil holds a chunk exactly when its centroid is at or under the ground (`Site::covers`,
READ). A chunk that straddles the surface with its centroid above is freed whole, part of it in
the terrain, and the terrain throws it out: born 0.207 m deep at 0.5 m; at 0.8 m 0.441 to 0.526 m
deep, taking 35 to 107 kJ from the ground, the tank leaping 1.25 to 1.77 m/s (MEASURED). At 0.5 m,
3,646 of 14,874 placed chunks reach under the ground and 1,944 are held; those not held reach a
median 0.197 m and at most 0.715 m under (MEASURED; at 0.8 m 0.387 m and 1.006 m).

**Law: the soil holds what is in it.** A straddling chunk is two things: its part under the
surface, held by the soil like any buried matter, and its part above, a cell like any other. When
it is freed, the fragment's contact hull and mass are those of the part above grade: the hull
clipped by the ground plane under the chunk (from `HeightGrid::height_at` at siting, READ), set
back `LOOSE_GAP_M` there as on its other loose faces, the mass its density times the clipped
volume. The part below stays where the terrain's own collider already answers, and the chunk's
ground joint (MEASURED on the fir trees' 2,920 straddling chunks; to verify for walls) is the
section at grade. It lives in `Live::sited` (the plane, once per placed construction) and
`contact_collider` (the clip), for any construction, a tree included.

Rejected: holding every chunk that reaches under ground (3,646 instead of 1,944 at 0.5 m: the
bottom course becomes stubs up to a cell tall that nothing breaks); lifting the piece out at birth
(moves matter into the cells above); cutting in the bake (grade differs per placement).

## 7. Cost

- **Adds, per step:** one closed-form test per block `bound_contacts` priced; one train walk per
  pressed block over its presser's manifolds (tens for a hull, ASSUMED); per generation beyond
  the first, one `give_along` and one `cut`, ASSUMED to cost what a first pricing does (inside the
  `bound` stage timer, not measured alone), on the gravity preload the last assessment left.
- **Unchanged:** the seam's 13 calls a step, bounded at 1.16 to 1.31 ms of a 25.6 to 26.2 ms
  hosted tick (READ, DERIVED there).
- **Removes:** thrown blocks and what they wake. An awake piece costs 48 to 64 µs a tick
  (MEASURED), 1.5 to 2.0 ms of server time per piece-second at 32 Hz (DERIVED). No count is
  claimed: the probes measured first blocks, not how long thrown ones keep a heap awake.
- **Does a collapse get cheaper?** Not by machinery: the sign is whether the loop frees more plugs
  than the calm saves (P3, P5). The saving in hand is the bake: tick mean 5.5 ms at 0.5 m against
  15.6 ms at 0.21 m over one ram (MEASURED, local, indicative).

## 8. Tests (generic bodies and walls; prices and the gap read from their owners)

1. **Energy.** After a decision and the step that follows, the kinetic energy of the train and of
   every plug it freed, plus the work charged, is no more than the train's energy before. Mutant:
   freeing without charging. Relied on by: nothing leaves with energy the ram did not give.
2. **No squeeze the presser can pay out of.** After a decision frees a plug with standing cells
   behind it along a push, those cells were freed too, or the closed form holds that the train
   cannot pay for or cross them this step. Mutant: one generation only. Relied on by: section 4.
3. **The step is not in the count.** For one train, price list and travel, the plugs the pure loop
   frees over two steps of `dt/2` are those it frees over one of `dt`. Mutant: a cap on
   generations per call, or a clock restarted per generation. Relied on by: section 5.
4. **A train that cannot pay frees nothing and loses nothing; a body that brought no energy is
   charged nothing.** Mutant: L2 dropped, or an equal split. Relied on by: a wall holding a body
   too slow or too light, and a fresh plug not thrown back by a charge.
5. **The foot.** No point of a freed fragment's contact hull lies under the ground plane its chunk
   was sited on, and its mass is its density times the clipped volume. Mutant: the whole box or
   mass kept. Relied on by: `avian_ext::solid_ground`, which must find nothing to push out.

## 9. Probes and kill lines

- **P1, the premise, cheapest.** In the release probe's harness, at the slot, also free by hand
  the standing cells behind each freshly freed block along its presser's pushes, no charge, and
  re-read the first blocks. Kill: the starts that throw a first block past 2V today (2 of 6 at
  4.2 m/s, 2 of 6 at full, MEASURED) still do. Then the pinch along the push is not the launch.
- **P2, the trace.** Section 4's two readings.
- **P3, the zip.** End-on at full speed with the loop: generations per decision, metres of wall
  freed per metre of ram travel, and the prices met. Believable: the breach front stays about a
  hull length ahead of the nose. Absurd, and the kill: the far end of a wall is loose while the
  nose is at the near end (the 11-21 table's "whole wall down at first touch"). The remedy is
  then no cap but the missing law of how a shed plug leaves (the `κ = 1` stand-in in
  `fracture::bound`); B's loop stops at a plug that law removes.
- **P4, mispredictions.** Count blocks spent inside a step by a press the last slot saw. Kill:
  they are common, or are where blocks still pass 2V: a step of straight travel is too coarse.
- **P5, hosted cost.** Junction and house-and-hall at 32 Hz against F22's late ticks, 12.8 % and
  7.1 % (MEASURED): awake piece-seconds and tick time, with and without the loop.
- **P6, the foot.** The census again after the clip (deepest point of every freed foot fragment),
  and the tank's vertical speed over the 0.8 m bake against 1.25 to 1.77 m/s (MEASURED).

## 10. Risks, and what Yan would see

- **A wall rammed along its length unzips.** Rigid loose blocks pass a push on at once, and a shed
  plug stays in line because nothing carries it sideways. Yan would see the lower strip of a wall
  come loose along its length in a few frames, a row of blocks ahead of the nose, the wall above
  dropping. P3 prices it. Baseline: one ram already fells 154 of 201 chunks at 0.5 m (MEASURED).
  The row moves with the hull; whether it reads as watch item 5 is for Yan's eye.
- **A block still appears up to 0.11 m inside the nose for a frame,** then rides ahead at hull
  speed plus 0.8 to 2.0 m/s. Half of watch item 2 stays until #371 decides reach.
- **The ram held by what it cannot pay for.** By design the hull is slowed at the holder's
  strength, blocks squeezed between. The engine passes a push through a light piece up to about
  25 kN per kg of it (READ, backlog destruction-20, DERIVED there): 3.6 MN for a 145.5 kg chunk
  (DERIVED). Past that the piece is the open residual, which B neither causes nor cures.
- **A charge outside the solver.** The deleted hull sweep was of this family and stopped the hull
  three times by charging a plug's strength over the tick (READ). B charges a plug's work, once,
  to the bodies that bring the energy; if hulls stop on walls they can pay for, B is wrong too.
- **Parting on an estimate.** The parting review held that an estimate must not part a block
  before the work occurs, and the 12-01 round rejected a ledger carried to the next layer as
  crediting bonds with work no force did. B takes the work first, always as a debit on a body
  that had the energy; but if something else stops the ram inside the step, the block has still
  parted and the energy is still gone. If that reads as the same rule, B falls with it.
- **Vertical squeezes against the ground** stay: the ground has no price.
