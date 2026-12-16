# The landing's give: one pattern, one solve a struck part (#436), 2026-12-12

Game state only: Overmatch's building-destruction model, how hard a released piece of a building
is pressed where it lands. A read-only fresh look at plank slice 2 (a local lane branch
over main `1e1c7822d`), its report and tables, and F1's premise §4. Nothing was built or run.
READ is the code at the branch; every DERIVED number names its inputs.

## 1. Verdict

Pick the pattern solve, in a one-scale form (C below): **each struck part gives once, under all
its blows together.** Every blow keeps the peak its contact alone would reach, and one factor λ a
part lowers them, set by one energy balance. It costs one kernel solve a struck part where the
slice takes one a patch, and it is the slice's own equation wherever one patch strikes a part.
The slice's "alone" is not a dearer reading of the same truth: it errs in both directions
(section 3), and its force depends on how finely the part is cut into chunks.

C states the member's energy under the blows that land together, exactly; it always has an
answer; its cost has no patch-count term. It gives up telling a soft patch from a stiff one
within one part in one step, an error bounded by main's forces. It holds no size or count limit,
no admission by body or mass, no threshold and no authored number (its root's search stops where
rounding turns it back). It changes the model, so the owner decides; B only if "alone" is kept.

## 2. What the slice computes (READ)

- A patch is one chunk's blows from one other collider: a contact over k chunks is k patches.
- Each patch solves `½ m v² = W(P) + ½ C P²` (`peak_force`; W Hertz's work, `m = |J| / v`). `C` is
  one solve of the struck part's kernel under a unit force there, the part balanced by its own
  rigid acceleration (`Kernel::compliance`): the diagonal `C_ii` of its compliance matrix.
- `Assessment::landing` then presses every peak at once and judges each joint on that one field:
  the magnitudes are read alone, the verdict together.
- DERIVED from `masonry.md`: the 742-chunk leaf's solve is 1.09 M operations (the builder's) and
  its factor 46.6 M (main's one-pass face-down landing, 47.67 M, less one solve).

## 3. The coupled truth, and where "alone" leaves it

Blows that press together store `U = ½ PᵀCP` in the part, `C_ij` the give at patch i under a force
at patch j; "alone" keeps only the diagonal. DERIVED for a uniform slender free bar (length L,
stiffness EI, contact stiff beside it; the kernel's lattice differs in size, not sign, ASSUMED):

| landing | true give at a patch | alone reads | alone's peak |
|---|---|---|---|
| one patch | `C_11` | `C_11` | right |
| both ends at once | `C_11 + C_12 = 1.75 C_11` (`L³/105EI + L³/140EI`) | `C_11` | 1.32 × high |
| one contact shared by k chunks | `k C_11` | `C_11` | `√k` × high in total |
| every length on the ground | none: the rigid acceleration balances it | `C_ii` | low, unbounded |

- The last row is the builder's finding 1, and MEASURED: face-flat boards peak 7 to 25 times under
  their contact alone, edge-flat 2 to 4 times (`drops.md`, ranges paired within a drop height).
- Rows 2 and 3 have the other sign, and the report does not name them. In row 3 the chunk pitch,
  a bake choice, states a force: `√2` more in total where two lengths share a contact.
- Masonry sits outside all four: a house element's course gives 3.0 to 5.7 × 10⁻¹⁰ m/N, and the
  give moves all masonry's fragments 5,007 to 4,991 (MEASURED). The 742 solves buy nothing there.

## 4. The forms

**A. The slice as built.** *States:* each patch strikes alone. *Error:* section 3. *Cost
(DERIVED):* a solve a patch. The fine leaf face down: 742 × 1.09 M = 807 M operations, 0.38 s of
one thread at the premise's 0.47 ns; it grows as patches × solve, the cliff. A board: about 2.0 k
operations a fence landing against main's 0.45 k (`drives.md`, fence north, start 0), under 1 µs;
the builder's 8 µs a landing fixed cost is the larger part. *Moves, build:* nothing.

**B. The same model, exact, by a selected inverse.** *States and error:* A's, unchanged.
`C_ii = dᵀGd − 2 dᵀY a + aᵀ(RᵀMY) a`: d the patch's unit wrench on its node, G the gauged inverse,
R the six rigid motions, M the masses, `Y = G M R` (six solves), `a = (RᵀMR)⁻¹ Rᵀd` (DERIVED from
`accelerating_frame`'s projection). `dᵀGd` needs only G's diagonal block at the node; Takahashi's
recurrence over the factor's fronts gives every node's at about the factor's own operations
(ASSUMED count; the kernel is symmetric, its push-only edges stick, READ). *Cost:* the fine leaf
46.6 M + 6 × 1.09 M = 53 M operations, 25 ms, once a landing: 15 times under A, still most of a
tick, and scaling as the factor does. A board: a factor's worth where its few solves were
cheaper, still microseconds. *Moves:* operations only. *Build:* a block Takahashi over `Fronts`,
the six rigid columns, a test against `compliance` patch by patch: 1 to 1.5 bay-days (ASSUMED),
the module's most intricate numerics, spent on a model section 3 shows wrong.

**C. The pattern, one scale a part (the pick).** For each struck part of several chunks:
- `p_i`: each blow's peak against its contact alone (main's `peak_force`; no solve);
- `U₀`: the strain energy the part's kernel stores under every `p_i` pressed at once, framed as
  `Kernel::hold` frames its loads (one solve, the sum of `Edge::energy`);
- `E = Σ ½ |J_i| v_i` over the part's blows;
- `λ` from `λ^(5/3) + (U₀ / E) λ² = 1`, and the forces `λ p_i` (DERIVED: `W ∝ P^(5/3)`, so at
  `λ p` the contacts hold `λ^(5/3) E` and the member `λ² U₀`).

*States:* a landing is one impact (the law already reads it once); its patches press in the
proportion their contacts set; the member holds the true `½ PᵀCP` of that pattern.
*Properties (DERIVED):* with one patch `U₀ = ½ C p²` and it is A's equation; `U₀ ≥ 0` always, so
λ exists in (0, 1] with no clamp and no failure case; the member's share no longer depends on how
a contact is split among chunks; a pattern the part's inertia balances, or a rigid member, gives
λ = 1, main's forces; no force exceeds main's.
*Error against the coupled truth:* one λ a part. Two patches of one part with very different
gives struck in one step (an end along the grain with a face across it; a leaf's edge with its
face) are lowered alike, where the truth lowers the soft one and leaves the stiff: the stiff
patch reads at λ of its true peak, the soft one high by up to `√(E / e_soft)`, `√2` at equal
energies (DERIVED, the uncoupled two-patch limit). Parts keep their own λ: a post and a board
never share one. Carried from the slice, ASSUMED: the struck part alone (its neighbours across
interfaces add no inertia), presses outside the pattern, the quasi-static closure.
*Cost (DERIVED):* one solve a struck part a landing, what one `hold` costs, and one Hertz
evaluation a patch. The fine leaf: 1.09 M operations, 0.5 ms, 1/43 of that part's factor.
*Moves against the slice's results (DERIVED until rerun):*
- Drops Middle and End (324 landings) and all 108 strikes are one patch: the same equation, so
  the same peaks and cuts to rounding. Neither absurd end moves.
- Drops Flat (216): peaks rise from 0.59–10.13 kN toward contact alone's 10.9–25.0 kN. No cut is
  expected: main presses exactly λ = 1 there and cuts none of 216 (MEASURED).
- Masonry: Corner rows are one blow, the slice's. Upright and Face sit within what the give moved
  at all (5,007 to 4,991 fragments). Operations over the 441 landings fall from 3,982 M to about
  1.5 G: the give arm's rise, 2,479 M, goes, and a solve a struck part comes.
- Drives: the fine wall's landing operations return toward main's 0.72–0.79 M from 2.88–4.20 M.
  Timber's one-patch landings stay; flat ones are pressed harder than the slice's, never harder
  than main's, and both arms read the same course. The 8 µs fixed cost is to be measured again.
*Build:* `peak_force` loses `member` (main's again) and one scalar root joins it, by the same
monotone Newton; `Kernel::compliance` becomes the strain under a load set; `crumble::struck`
groups blows by part and scales. Two tests restated, one added: a part's total force does not
depend on how its contact is split among chunks (mutant: the alone read). The design's "alone
(ASSUMED)" sentence is replaced. Half a bay-day and one rerun of the four tables (ASSUMED).

**D. Truer forms, weighed and left.**
- *A closure a patch, coupled:* `½ m_i v_i² = W_i(P_i) + ½ P_i (CP)_i`. It needs the whole of C
  (A's cost) or an iteration with a `Resolution` count and no proof it converges, and it has no
  root once the work its neighbours do on a patch passes 0.58 of that patch's energy (DERIVED:
  `λ^(5/3) − r λ²` peaks at `(5/6r)⁵ / 6`), as at a bar's middle pressed down by its ends: it
  would need a clamp, which is a rule.
- *Stepping the impact in time* (six rigid freedoms, C, Hertz): the same C, for durations no
  player perceives. *Forces in proportion to the blows J:* a stiffer contact no longer peaks
  higher, and a rigid member no longer returns main.

## 5. The cheapest check that could refute it

A script, no cargo, in a bay's `tmp/`: one free board as its lengths joined by the kernel's joint
stiffness, Hertz contacts from the shipped contact data, stepped explicitly well under the contact
time, in five layouts: (1) one patch at mid-length; (2) both ends; (3) every length on the
ground; (4) two neighbouring lengths on one brick; (5) an end struck along the grain with a face
patch. Read each patch's peak, and from the same stiffness read A (`C_ii`) and C (`pᵀCp`).
- *Expected (DERIVED):* (1) all agree; (2) A 1.3 times high; (3) A several times low; (4) A `√2`
  high in total; (5) C reads the stiff patch low, its named error.
- *Refuted* if the stepped peaks of (2) to (4) sit nearer A than C: the coupling is then not what
  section 3 derives. If (1) misses by more than the forms differ, the series closure itself
  (F1's, ASSUMED) is the wrong frame for both. About an hour (ASSUMED).
- *Then, in play:* one counter on the lane as built, over the five rams: landings whose patches'
  gives on one part lie over ten times apart. If common, one λ a part is too coarse for play.

## 6. What stays, and is not the give's

After the pick the give is 1/43 of the fine leaf's factor. The landing's remaining cliff is the
pass's factor, main's own, multiplied by the wait: a part a pass cracked no longer matches its
kernel, so the next pass factors it whole (the slice's face-down row from 1 m, less its reads, is
three passes at 47.67 M). The whole fine leaf (DERIVED from `masonry.md`'s rows at 0.47 ns): main
48 to 97 M operations a landing, 22 to 46 ms; the slice less its reads 106 to 229 M, 50 to
108 ms, past two ticks on one thread. The builder's third way, a kernel reused between passes,
never touches the reads (all 742 are on one kernel, in pass one) and helps only parts a pass left
uncracked. No ram reached a whole leaf's landing (worst landing tick 2.8 ms, MEASURED). This is
the wait's question; it needs its own look before the fine wall can be said to have no cliff.
