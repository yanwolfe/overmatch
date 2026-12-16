# The landing's law as one whole (#436), 2026-12-12

Game state only: Overmatch's building-destruction model, how a released piece of a building is
pressed and cracks where it lands. Read only, nothing built or run. It extends
`landing-give-2026-12-12.md` (the pattern form, one λ a part) over the base-truths review of plank
slice 2 (a local lane branch). READ is the code at the branch; DERIVED names its inputs.

## 1. Decisions

| # | item | slice 2 | what stays in the code |
|---|---|---|---|
| 1 | The give: one read a struck part, under all its blows | builds | |
| 2 | One collision, one force: both sides' gives in series (P2) | builds | |
| 3 | The crack budget read from the same series law (P2) | builds | |
| 4 | The failure sequence (P2): a batch, one rule for every failure of a landing | builds | `Resolution` |
| 5 | Kernels chosen ahead only for the read; a pass reuses a kernel still current | builds | |
| 6 | A chunk's own give (P1) | defers | `StandIn`, issue A |
| 7 | A fragment's force after it parts (item 5) | relabels | ASSUMED, issue B |
| 8 | The give read statically (item 6) | labels | ASSUMED, destruction-26 |
| 9 | One batch rule for holes and settle (code-branching) | defers | `Resolution`, issue C |
| 10 | The pass's factor on a large cracked part (the cliff) | defers | issue D |

The truth of the sequence, one failure a solve, is not affordable at the fine leaf with or
without a low-rank update (section 4), so the batch stays and says so.

## 2. The law

**Force.** For each blow i of a step on a moving group (a patch: one chunk against one collider):
- `e_i = ½ |J_i| v_i`, and `p_i` its peak against its contact alone (Hertz, `m_i = |J_i| / v_i`).
- For each struck part a: `E_a = Σ e_i` over its blows; `U_a` the strain energy its kernel stores
  under every `p_i` pressed at once, framed as `Kernel::hold` frames loads (one solve); its give
  ratio `r_a = U_a / E_a`. A part of one chunk: `U_a = 0` (`StandIn`, row 6).
- `λ_i = Λ(r_a + r_b)`, b the part the blow strikes on the other side when that side is a group
  landing this step, else `r_b = 0`. `Λ(r)` is the root of `λ^(5/3) + r λ² = 1`.
- The blow presses `λ_i p_i` along its way. Both sides read the same `p_i`, `e_i` and `r_a + r_b`
  (READ: `ContactGroup` gives each side the same points, `hertz` is symmetric), so one collision
  has one force.

DERIVED limits: one patch on a rigid side is the slice's equation; one patch shared by two parts
is the reviewer's `½mv² = W(P) + ½(C_self + C_other)P²`; `r ≥ 0` always, so λ exists in (0, 1];
a part struck only by sides that give nothing has one λ, the first note's form.

**Budget.** At the peak each blow's energy is held four ways, and the group may spend its two:
`B = Σ_i e_i [ λ_i^(5/3) · c_self / (c_self + c_other) + λ_i² r_a ]`: its contact share of the
contact's work (Johnson §4.2, as built) and its part's strain. The other side's two are the
mirror, and the four sum to `e_i` (DERIVED from the force equation): one collision, spent once.

**Sequence.** The law is one failure a solve, the most overloaded first, each paid from B by its
`Failure::work`, stopping at the first B cannot pay. Its evaluation is a batch, `Resolution`: a
pass commits, most overloaded first, every failure that shares no chunk with one it has already
committed, cracks and partings alike, and the rest wait for the next solve. A committed failure
changes the force on exactly its two chunks, so every other joint of those chunks is stale at
first order; joints farther off are stale at second order, the residual. `PASSES = 16` stays, the
batch's other `Resolution`.

**Labels the code carries after the pass.**
- ASSUMED: a part's strain is shared among its blows by their energy (exact where its λ are one).
- ASSUMED: the struck part gives alone; its neighbours across interfaces add no inertia or give.
- ASSUMED: presses lie outside the pattern. ASSUMED: a side not landing this step (a standing
  construction, whose own law answers its side; a group already splitting) gives at its contact
  only. The ground's give is its data; a hull's is the existing `StandIn` (`Contactor::RIGID`).
- ASSUMED: the give is read statically (row 8). ASSUMED: a fragment's share (row 7).

## 3. Each item

Row 1 is the first note's: every force is main's times λ ≤ 1, at one solve a struck part.

**Row 2, two sides.** Size (DERIVED): like boards read `√2` high one-sided; masonry struck by a
board reads tens of times high, since its own `r ≈ 0`. It needs two sweeps over the landing groups
where `crumble_landings` has one: a read sweep, parallel by owner and read-only (part graph, pass
one's kernels, `p_i`, `r_a`), then the judging sweep, parallel by owner, which looks up the other
side's `r_b`, a scalar the read sweep has finished. No shared mutation and no order between
owners. The read sweep's kernels are handed to pass one, so nothing is factored twice.

**Row 3, the budget.** `crumble::touches` credits `c_self / (c_self + c_other)` of `e_i` whatever
the member holds. Face down on the brick a board's λ is 0.017 to 0.019 (DERIVED from `drops.md`,
peak over contact alone): the contact holds 0.1 % of `e_i` and the board 99.9 %. On the brick the
old share was 0.99, so nothing moves; on the ground it was 0.21 (the reviewer's, DERIVED) and
becomes about 1: 4.8 times the budget. Masonry's `r ≈ 0` leaves its budget as it is.

**Row 4, the sequence.** Section 4 prices it. The wait is kept, named for what it is, and made
one rule inside the landing: any committed failure blocks the failures on its two chunks (today
only a crack does, `crumble.rs:274–293`). Its residual is real on a chain: a section two lengths
from a crack shares no chunk with it, yet a cut through a chain changes the whole field. The
drops show none of 36 opening two cuts; that is an observation, not the rule's guarantee.

**Row 5, kernels.** `Assessment::landing` chooses kernels ahead on every pass; only the read
needs them ahead. Later passes choose while judging, and each pass keeps its kernels for the next,
which reuses any that `Kernel::current` still accepts. It saves every part a pass did not crack;
a large part cracked throughout is factored whole each pass, as now.

**Row 6, a chunk's own give (deferred).** The reviewer's size stands: a `Whole` 4 m roof board
reads about 8 times high, a lone 1.6 m length about 5 (DERIVED, the reviewer's). The fix is not
an added term. A seam is already a hinge of `E I` over the centroid spacing (READ `joint_edge`),
so the kernel's give is a quadrature at the bake's pitch: nothing at one length, and at two equal
lengths struck at their seam `L³/128EI` against the bar's `L³/320EI`, 2.5 times over (DERIVED).
A closed form a chunk would be a second bending law beside the lattice, for prisms only, and would
add to what the hinges already hold. The truth is the lattice at a finer cut: no slender member
left `Whole` (F1's slice 5 already takes house_1 and hall_1 to `Lengths`), then cells inside a
chunk if the give still does not converge. Until then one-chunk parts read as on main. A `√2`
correction (row 2 between like boards) is inside this quadrature's own error at the shipped
pitch; rows 1, 3 and 6 and the board-on-masonry case are outside it.

**Row 7, a fragment's share.** `m_f / M` states that a fragment decelerates as the whole did: a
momentum share, ASSUMED, not DERIVED. The module's force law read on the fragment alone gives
`(m_f/M)^(3/5)` under Hertz and `√((m_f/M)(C/C_f))` where the give governs, for half a board
twice the whole's peak (DERIVED: `C ∝ L³`). That errs the other way: it stops the fragment with
its full share of an energy the first break has drawn on, and a snapped board's halves pivot
away instead of stopping. The missing law is the fragment's own stop with the energy the break
left; the solver's next step reads the rest as a new landing. Relabel now, build nothing.

**Row 8, static give.** Where the give governs, the stop runs near the member's first mode (the
reviewer's 10.2 rad/s against 8.0 and 12.7 for an 8 m board), so the static closure is ASSUMED.
It is destruction-26's missing truth, parked by the owner; the label points there.

## 4. The sequence's cost (DERIVED at 0.47 ns an operation)

Fine leaf: 742 chunks, a factor 46.6 M, a solve 1.09 M, 472 to 2,098 cracks a landing on main
(MEASURED `masonry.md`; ASSUMED the same order under the truth, since the budget pays for them).

| form | fine leaf, a landing | a board |
|---|---|---|
| truth, a factor a crack | 22 to 100 G, 10 to 47 s | 1 to 3 cracks on a few lengths: µs |
| truth, low-rank update a crack | 4 to 25 G, 2 to 12 s | no gain: its factor is already µs |
| batch, the wait (the slice less its reads) | 106 to 229 M, 50 to 108 ms | ≤ 3 passes, about 1 µs |
| batch, all at once (main) | 48 to 97 M, 22 to 46 ms | 1 to 3 passes; three or more cuts |

- Low-rank (the algorithm ASSUMED): a crack changes one edge, rank 6. Its six columns are six
  solves (6.5 M, at least half that with sparse right sides); the earlier cracks' corrections on
  those columns and a refactor every 17 cracks add 5.5 M at their best trade; judging every joint
  0.3 M: 9 to 12 M a crack. Its cost follows the crack count, a cliff of its own.
- So the truth is at least 18 times the wait at the leaf (4 G against 229 M), and free at a
  board, where it needs no update. A rule switching on size would be two paths.
- No form here fits a whole fine leaf's landing in a tick; main's does not either. The wait
  multiplies main's factor by 1.1 to 2.6 passes (MEASURED). Row 5 trims it; issue D owns it.

## 5. What moves against the slice's tables (DERIVED until rerun)

- **Row 1:** as the first note. Drops Middle and End (324) and the 108 strikes are one patch on a
  side that gives nothing: unchanged. Drops Flat (216) rise toward contact alone; main cuts none
  there at λ = 1, so none is expected.
- **Row 2:** every harness has one moving group: unchanged. Drives: board on board up to `√2`
  lower, loose masonry under a board tens of times lower, masonry on masonry unchanged.
- **Row 3:** strikes have a rigid striker (share 1 already) and Middle is on the brick (0.99):
  unchanged. End on the ground goes from 0.21 to 0.26 (λ 0.96) and cuts nothing either way.
  Flat stays 0.21. Masonry unchanged. In play a board landing across something on the ground has
  up to 4.8 times the budget: cuts appear where energy was the limit.
- **Row 4:** partings now block too. Boards: no change expected. Masonry rows move: passes rise,
  fragments in a direction not derived here. The slice's most is 15 of 16 passes (MEASURED), so
  report every landing that reaches the cap; none is tuned away.
- **Row 5:** operations only, down.

## 6. The cheapest check that could refute the whole

One script, no cargo, in a bay's `tmp/`: boards as rigid lengths with mass, joined by the
kernel's own hinges (`E I` over the spacing), Hertz contacts from the shipped contact data,
sections with the shipped strength and fracture work, stepped explicitly well under the contact
time. It carries the member's inertia, which the law does not. Half a day (ASSUMED).

1. *Give.* The first note's five layouts. Refuted if the stepped peaks for two ends, flat and a
   shared brick sit nearer the alone read than `Λ(r)`.
2. *Two sides.* Two free boards crossing, and a board on a free block. Refuted if the stepped
   force is nearer either one-sided read than `Λ(r_a + r_b)`.
3. *Budget.* At each stepped peak, the energy in the contact and in the hinges against the two
   terms of B. Refuted if the member's share is nearer the contact split than `λ² r`.
4. *Sequence.* A 6 × 6 sheet of cells under one field and one budget, solved one crack a solve,
   by the wait, and all at once. Refuted if the wait's cracked set is no nearer the first's than
   all-at-once's is.
5. *Fragment.* A board that snaps mid-stop: each half's later peak against `m_f/M`, its `3/5`
   power and `√((m_f/M)(C/C_f))`. This sizes issue B; it refutes nothing built.
6. *Static.* Stepped peak over the static closure's, for boards of 2 to 8 m. If it leaves the
   band the forms differ by, the closure is the wrong frame: rows 1 to 3 wait on destruction-26.

## 7. Issues the deferrals get

- **A. A chunk's own give.** Label: `StandIn` on the one-chunk branch (`Struck`): zero stands for
  the give inside a chunk, which the lattice states only between centroids. Settled by slice 5's
  recut, then a bar's read give against `L³/320EI` at 1, 2, 4 and 8 lengths; cells inside a chunk
  if it does not converge. The give across a group's interfaces belongs here too.
- **B. A fragment's own stop.** Label: ASSUMED on the share. Settled by check 5.
- **C. One batch rule for the standing law.** Label: `Resolution` on `settle` and `holes`, which
  commit every failure of a stage; their pass is a tick, so the rule there costs ticks of a
  hole's opening, not operations. Settled by the five rams with the landing's rule in `holes`:
  stages a hole, opening, tick cost, and the owner's eye.
- **D. The pass's factor on a large cracked part.** The fine leaf: 50 to 108 ms a landing with the
  wait, 22 to 46 ms without. One candidate keeps the law: a landing's passes one a tick, as the
  standing law's stages are, which holds a slab whole for a few ticks. It needs its own look.
- **destruction-26** takes row 8's pointer; it is parked, and this adds no issue.

## 8. The builder's one pass

In order, a commit an item: (1) the read as its own step (part graph, pass one's kernels, `p_i`,
`r_a`) and `peak_force` back to main's, with `Λ` beside it; (2) the two sweeps and `r_b`; (3) B
from λ and r, replacing `touches`' energy; (4) the batch rule for every committed failure, its
`Resolution` label, and kernel reuse between passes; (5) the labels of section 2 and rows 6 to 9,
and the design doc's landing paragraphs restated once. Tests: the first note's (a part's force
does not depend on how its contact is split), one force a collision read from either side, and
the four energy terms summing to `e_i`. Then the four tables once, and the script before any of
it if the owner wants the frame checked first. One and a half bay-days (ASSUMED).
