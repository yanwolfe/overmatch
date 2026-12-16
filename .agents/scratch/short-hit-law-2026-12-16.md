# Short-hit law (#441): two candidates and a third, priced

Subject: the game's building-destruction model, game state only: how much a split-second hit (a
loose piece landing, or struck by a hull) loads the bonds between a piece's pre-cut chunks. A
planning note: nothing here is built.

Labels. MEASURED: by an earlier lane, in play or on its bench, source named. READ: from an asset,
the code or a note. **DERIVED here**: computed for this note by an inline re-statement of the
check's chain and sheet (`landing-law-check-2026-12-12.md`) on main's asset data. It reproduced the
check's own figures (knock 31.5 to 42 kN, flat field 0.008 to 0.097, 11 of 12 boards snapping from
3 m at 111 to 189 ms face and 13 to 26 ms edge), but it is not kept, so section 4 reruns all of it.
ASSUMED: said where used. "Field" is a piece's largest stress over strength; "over the stepped" is
a candidate's figure divided by the reference's, so 1 is exact. Times are DERIVED at 0.47 ns an
operation (MEASURED, `plank-fracture-premise-2026-12-12.md` §6).

## 1. Verdict

**C, a third candidate: one swing a part, stepped through the hit.** It is B's stepping restricted
to the one shape main's kernel already solves, and its two ends are A's two limits, so it is both
candidates in one law with one unknown a struck part. It passes where each of them fails. A reads a
board's field 1.14 to 1.78 over the stepped, cuts boards dropped from 1 m and struck at 20 km/h
where the reference cuts none and one, gives a part 1.3 to 4.8 times the energy its landing spent,
and needs a branch for a load that is held. B is the reference, but a board's cut comes 13 to 189 ms
after the touch, long after the contact (2 to 5 ms), so B must follow the whole swing: 0.7 to 10 ms
a board, and 28 ms of computing per millisecond of hit on a whole fine leaf. C reads the field at
0.61 to 1.30 over the stepped on every board case, cuts boards where the reference does (0, 3 and
12 of 12 from 1, 2 and 3 m face down against 0, 3 and 11; 0, 0 and 8 edge down against 0, 4 and
11; one cut each), reads a flat landing below strength, reduces to main's static answer for a slab
or a press with no branch, and adds about 2 to 5 µs a patch and one solve to main's pass. The
owner's ban holds unchanged: C adds no state between ticks, no damping, no threshold, no admission
rule. All figures DERIVED here.

The same run found what main's masonry lacks, and it is not the load: a 1 to 5 m brick slab landing
on a corner has every joint over strength, its field 10 to 69 times strength, yet with breaks the
stepped slab cracks **2 to 6** joints, the struck cell's own, because the split unloads the rest.
So the order is part of the law (section 2, C4), and it replaces the held slice's wait.

## 2. Each candidate as one law

### C. One swing a part (recommended)

**Inputs**, all read today: each patch's blow from the solver (impulse `J_i`, closing speed `v_i`,
point, direction `d_i`), the two `Contactor`s, the part's kernel (bond stiffness, chunk masses),
strengths and fracture energies. One fact changes owner: the kernel's rotary inertia becomes the
chunk's hull tensor (section 6).

**It computes**, per struck part and pass:

1. *Shape.* The kernel's solve under the knocks alone, as main presses them (`f₀ = Σ p_i d_i`,
   `p_i` main's Hertz peak, framed by the rigid acceleration as today), gives `u`. From it: each
   patch's give `c_i = d_i·u`, the work `C = f₀·u`, the swing's mass `μ = uᵀMu`.
2. *The hit, stepped.* `m_i z̈_i = −P_i` a patch (`m_i = J_i/v_i`, main's); `μ λ̈ + C λ = Σ c_i P_i`
   a part; `P_i = k_i max(z_i − c_i λ, 0)^{3/2}`, main's Hertz stiffness. `λ(t)` is the multiple of
   main's field the part holds. A contact between two parts is one force on both:
   `δ = z − c_a λ_a − c_b λ_b`. Steps run only while a patch is closed; between touches both
   motions are closed form; the hit ends when no patch can close again, and the free swing's
   amplitude is its peak.
3. *Judgement.* Main's `Kernel::hold`, each knock scaled by `λ`, each press as it is (a press is
   steady, so the swing starts at rest under it).
4. *Order.* As `λ` rises a bond cracks once the load passes its strength and the swing holds its
   fracture work (`½Cλ² + ½μλ̇²`, which the crack takes). That is main's sort, most overloaded
   first, made time. The reading stands until a crack splits the part: there the pass ends, each
   fragment carries on with the motion the split left it (the velocity field on its own rigid
   motion, the patch's compression kept), its swing from rest.

**Limits, by the same equations.** Contact much longer than the swing: `λ` follows `Σ c_i P_i / C`,
1 at the peaks, which is main's static answer. Contact much shorter: `λ` peaks at `ω Σ c_i J_i / C`
(`ω² = C/μ`), the impulse asymptote of a pressure-impulse diagram (READ: Baker 1983). `u` is the
first load-dependent Ritz vector (READ: Wilson, Yuan, Dickens 1982), exact for a static load.

**Both sides and the crack energy.** One contact force is stepped against both parts' swings, so
each side's knock is the same `P(t)`, softened by both gives, and each side's bonds read their own
`λ`. The collision's energy is spent once: what a part's swing holds pays its cracks. This
supersedes main's compliance split of `½ J v`.

**Resolution numbers.** The step, 0.1 over the faster of the contact's and the swing's rates:
stability needs under 2, and 0.05 to 0.4 moved the field under 0.1 % and the knock under 0.6 %
(DERIVED here). Shapes a part, 1: each is a solve, and a second (the struck chunk's own mobility)
moves only the knock. `PASSES` 16, main's, now counting splits.

**Deletes.** Main: the knock pressed as if steady (`landing_force`'s peak stays only as the
pattern's scale), the all-failures-a-pass commit, the fragment share `m_f / M`, the budget's
compliance split in `touches`. The held slice (a local lane branch) is dropped, not
merged: `peak_force`'s member closure, `Kernel::compliance` a patch, `struck`, the wait. Design
doc: "Crumble on landing" restated; Limits loses "a pulse is a tick-duration quasi-static load".

**Lives.** `src/contact_law.rs`: the stepped hit, a pure function of patches and each part's
`(c, C, μ)`. `parts/kernel.rs`: `(c, C, μ)` off the solve, the hull tensor. `src/debris/crumble.rs`:
the pattern, the order, the carry-on. `Assessment::landing` is unchanged. By ownership: solves and
judgements stay parallel a part; the stepping of a contact two owners share reads both sides'
immutable `(c, C, μ)` between them.

### A. Two limits, closed form

Per bond, the demand is the lesser of main's force read (Hertz peaks pressed) and an impulse read
(the blows' impulses pressed, times `ω` from the same solve's Rayleigh quotient). No new Resolution
number; two solves a part a pass. It fails on truth before cost: the two limits are C's two ends
taken without the hit between them, so near the knee it over-reads (to 2.69, DERIVED here); the
impulse read assumes the whole blow arrives before the part moves, which hands the swing 1.3 to 2.7
times the landing's energy on one brick and 4.0 to 4.8 on two (DERIVED here); a held load has no
impulse, so a press needs its own reading, a branch on duration. Both sides: the knock on the other
side stays main's (1.1 to 4.2 over), and cracks are still paid by main's compliance split. It has
no order of cracks.

### B. Step the part's lattice

Chunks as rigid bodies, bonds as the kernel's springs, stepped with the contact springs until one
swing after the last touch; a bond past its strength breaks. Resolution: step 0.1 over the
lattice's fastest rate, 17 µs a board (READ, the check) and 3.9 µs the fine leaf's cells (DERIVED
here). It is the reference, so it is exact by construction, both sides feel the one stepped force,
and its order is its own; the fracture work a break takes is not in the check's model and would
need stating. It fails cost at both ends (section 3). Stopping it when the contact ends fails
truth instead: no board then cuts at any speed. Carrying the lattice across ticks is new elastic
sim state that only damping would quiet.

## 3. Cases

Accuracy, all DERIVED here unless marked. B is the reference column. A blank cell was not run.

| Case | Reference (B) | A | C | Main, for scale |
|---|---|---|---|---|
| Board, middle on a brick, 1 to 3 m: field over the stepped | 1 | 1.15 to 1.71 | 0.78 to 1.19 | 6.9 to 68 |
| the same: boards cut of 12 at 1, 2, 3 m, face down | 0, 3, 11; one cut | 4, 12, 12 over strength | 0, 3, 12; one cut | every bond over; in play one, two, three or more cuts (MEASURED, plank slice 2) |
| the same, edge down | 0, 4, 11 | 2, 11, 12 | 0, 0, 8; one cut | as above |
| Two ends on bricks | 1 | 1.39 to 1.78 | 0.70 to 0.97 | 13 to 116 |
| Flat on the ground: field over strength | 0.007 to 0.12 | 0 | 0.014 to 0.13 | none cut of 216 in play (MEASURED) |
| A shared brick | 1 | 1.49 to 1.74 | 0.86 to 1.10 | |
| End then face | 1 | 1.14 to 1.28 | 0.78 to 1.06 | |
| The knee: each board's middle 1 to 8 m on a brick | 1 | 0.81 to 2.69 | 0.61 to 1.30 | 0.83 to 68 |
| Struck mid-length at 10, 20, 40 km/h: boards cut of 12 | 0, 1, 12; one to three cuts at 40 | 0, 10, 12 | 0, 0, 12; one or two cuts at 40; field 0.89 to 1.21 | every bond over at every speed (19 to 158 times strength) |
| Two boards crossing: each board's field | 1 | | 0.76 to 1.28 | |
| The knock on the other side: board on a brick, on a board, on a free block | 1 | main's | 0.9 to 3.2; 1.0 to 1.55 with a second shape | 1.1 to 4.2 |
| Brick slab 1 to 2 m on a corner or edge, out of plane: field | 1 | main's | 0.99 to 1.05 | 0.80 to 1.06 |
| Whole leaf, 5 m, corner (one run) | 1 | 1.90 | 1.44 | 1.90 |
| The same slabs: joints cracked | 2 to 6 on a corner; 12 to 36 on an edge, of 60 to 264 | every joint | 2 on a corner (6 at the whole leaf); one line on an edge, then the strip carries on (not run) | every joint: 97 to 100 % single cells in play (MEASURED, destruction-26) |
| A slow squeeze | steps to rest | needs its branch | main's answer, the same equations | today's answer |

Slabs read their knock as steady only because the ground is soft: its 30 MPa (an Unknown in
`physical_laws.ron`) makes the contact last 11 to 60 ms, 11 to 37 swings of a 1 to 2 m slab. On an
edge main reads 16 to 20 % low at 2 m, where C is within 1 %. hall_1's masonry was not run here.

Cost a landing.

| Case | Main today | A | B | C |
|---|---|---|---|---|
| A board, one patch | one kernel event, 10 k ops, 5 µs (DERIVED, premise note) | 20 k ops, 9 µs | 1.5 to 21 M ops, 0.7 to 10 ms | 24 k ops, 11 µs a pass, two passes at most seen |
| house_1's 26 boards in one tick | 0.3 ms at three passes (DERIVED, premise note) | 0.7 ms | to 0.26 s | 0.6 ms at two passes |
| hall_1's largest element, 49 chunks | 0.60 to 1.18 M ops, 0.3 to 0.6 ms, 3 to 7 passes (MEASURED ops, plank slice 2) | one more solve a pass: under 1.1 ms | 1.5 to 3.9 M ops per ms of hit, 8 to 110 ms | one more solve a pass and under 0.4 M ops of stepping: under 1.3 ms |
| A whole fine leaf, 742 chunks | 47.7 to 97.4 M ops, 22 to 46 ms (MEASURED ops) | the 46.6 M factor, 22 ms, then 2.2 M | 59 M ops per ms of hit: 28 to 44 ms to a corner's first split, 0.3 to 1.7 s the whole contact | the same factor, then 1.1 to 2.2 M of solves and 0.01 to 4.5 M of stepping; an edge adds its strip's factor, 3 to 7 M |

The whole fine leaf is over the 18.75 ms mean bar on main today, and for A and C alike, by one
term: the free leaf's factor, paid in the landing's tick. Factored at load (22 ms once a design;
about 3.6 MB, fill ASSUMED) the worst shipped landing costs C 0.5 to 1 ms on a corner, 2.5 to
4.5 ms on an edge, about 3 ms face down. A large fragment still pays its own factor in its tick
(half a leaf 11 to 23 M, 5 to 11 ms, DERIVED by band scaling), as on main; under C masonry stays
in larger slabs, so that happens more often than on main, where a landed leaf is single cells.
Slice 3 answers both. Operations a step are ASSUMED: 20 to 30 a patch for C over 90 to 370 steps a
hit (steps DERIVED here), 0.7 k a board and 0.23 M a fine leaf for B.

## 4. The refuting check, on the bench, before any build

Add to the check's model (`landing_check.py`, in bay-2's `tmp/` when this was written):

1. C in the kernel's own form: `(c, C, μ)` from the model's kernel solve, with the sphere inertia
   and with the hull tensor; many patches; two-sided, against a loose part and a standing one.
2. A's two reads, for the table.
3. The order: C4 on the sheet and the chain with breaks, against a factor after every crack.
4. The sheet stepped with breaks and every cell able to touch, so a shed corner lets the next cells
   land: corner, edge and flat, out of plane and in plane, on the ground, a brick and a rigid face.
5. Strikes at 10, 20, 40 km/h, face and edge; a load ramped over ten swings or more; a load applied
   in one tick and held.
6. Operations counted a landing, per candidate, on the fine leaf and hall_1's largest element.

Lines a candidate must clear, absurd ends rather than values:

- No board cuts laid flat, at a 10 km/h touch, or from knee height; most cut at a 40 km/h ram and
  from 3 m across a brick; none is cut three times by one drop.
- Where the reference cuts no board the candidate cuts none; where it cuts nearly all, most.
- The field stays within a factor of two of the stepped on every board and slab case.
- A slab landing on a corner or an edge is neither left whole where the reference sheds, nor
  reduced to single cells: most of its cells stay in pieces of several.
- The ramped load returns main's static kernel answer. This one is an identity.
- No part is given more energy than its landing spent.
- The worst shipped landing, counted, is under a quarter of the mean bar.

C is refuted if the kernel-form field leaves the factor of two, if one shape misses the in-plane
slab, or if its order departs from the factor-a-crack truth by more than the all-at-once commit
does. If C fails, no closed candidate passes: the finding returns to the owner with B's price.

## 5. Slices to the playable build, and what goes to the owner

0. The bench check above. Its table goes to the owner with this verdict.
1. *The hit.* The stepped contact, `(c, C, μ)` and the hull tensor in the kernel, the knock scaled
   in `crumble`, the swing's energy as the budget. Playable on the board drops and hull strikes.
2. *The order.* Cracks in time, a split ends the pass, fragments carry on. Playable on the masonry
   landings and a drive.
3. *The worst case.* A loose part's factor is kept while its chunks and cracks stand, a whole
   element's from load: a cache of derived values, never sim state.

To the owner, as labelled side-by-side clips:

- Boards: one cut from height or a ram and none from 1 m or a 20 km/h push, where main cuts three
  or more times; one or two cuts at 40 km/h.
- Masonry: a landing slab sheds its struck corner or snaps along a line and stays in slabs, where
  main leaves single cells. Rubble gets fewer, larger pieces: the drive-through feel and the body
  count both move. This is destruction-26, which the owner parked: slice 2 unparks it.
- Decided here, the owner may overrule: C over A and B; fragments carry on inside the tick rather
  than each blow being read once (the two differ only at a 40 km/h ram, one cut against one or
  two, and on a slab's edge, one line against two or three); slice 3 is in scope.

## 6. What stays a StandIn, and what would settle it

- **The kernel's rotary inertia** is the equal-volume sphere's (`intrinsic_inertia`), 34 times
  under a 1.57 m board length's own. The field moves under 10 %, but a knock near a long chunk's
  end (the shared brick) reads 0.31 to 0.85 of the stepped with it and 1.00 with the hull tensor
  (DERIVED here). Slice 1 settles it with the tensor the physics body already has.
- **One shape a part** reads the knock on the other side at 0.9 to 3.2 of the stepped (main 1.1 to
  4.2), the whole leaf's field 1.44 times high in one run, and 0.61 at the knee. A second shape
  brings the knock to 1.0 to 1.55. The bench prices it; it is a second solve.
- **A fragment starts unswung** after a split: the released curvature's own waves are not read.
  The reference cuts one to three times at 40 km/h, C once or twice. Settled by the bench's counts.
- **A crack inside a part moves no force** (the design doc's Limits: cracked joints stick). C's
  order is exact only under it. Settled by check item 3.
- **A hit longer than a tick** is judged in the tick it touches, so a cut shows up to 189 ms
  early. A load applied in one tick and held reads static, where a slow piece would swing to twice
  that once. Both ASSUMED imperceptible; check item 5 sizes the second.
- **The solver's share of a blow among several patches** is the solver's. On a slender piece any
  share reads small (flat: 0.13 of strength at most); on a stiff one the reading follows the share.
- Unchanged and read through the same Hertz stiffness: a chunk's curvature as its volume's sphere,
  the ground's 30 MPa, `Contactor::RIGID` for a hull, wood's 47.3 MPa shear modulus. The ground's
  modulus now decides whether masonry reads its knock as steady, so it earns a source first.
- Not traced here: where main presses a knock on a standing part. C's two-sided reading needs it.
