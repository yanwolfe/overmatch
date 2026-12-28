# Held by a wall: what holds a tank in a half-standing house (2026-12-28)

Subject: the game's environment destruction, game state only. A paper study: no code changed, nothing compiled or run.
Evidence: the four recorded drives under `tmp/orchestrator/out/village-7bbd546b0/stuck/` (branch `try/village`,
`7bbd546b0`) and their baked houses. `fracture/bound.rs`, `fracture/parts.rs` and `breakage/bounded.rs` are the same
on that commit and on main (MEASURED: empty diff), so the law read is the law that ran. Issues: #514, #504, #575.

## Verdict

1. **What holds.** Each time, one to three standing brick cells whose price force (615 kN to 9.6 MN, MEASURED) is
   above what the ground gives the tank (161 to 330 kN, MEASURED; the gear could give 618 kN, DERIVED). The tank met
   the far wall at 0.97 to 1.52 m/s (MEASURED), too slow to pay those cells' work by motion; at rest it pays nothing.
2. **#514 is half right.** "A hull that does not move does no work" is how the law behaves, not why it holds. The
   sideways share (κ = 1) decides one hold of four and is absent from another.
3. **The missing truth.** A mortar joint, once it has taken its separation energy, holds by friction alone. The law
   charges the friction that clamps a loosened block (97.5 to 99.9 % of every work in these logs, DERIVED) at the
   unbroken bonds' force. Every block that held a tank had taken 50 to 500 times its bonds' energy (DERIVED).
4. **Design A, which I would build:** a block whose bonds are spent, and which holds a body with more than its clamp
   friction, leaves. No new number. Crushing at the hard edge (design B) is true and frees no tank: it needs 6.4 MN
   (DERIVED). **#575 is the same truth at another site; neither fix does the other's work.**

## 1. The four drives

All: Tiger, 57,000 kg, 559 kN (DERIVED from its data); two-storey house, 0.38 m brick walls, no floor between, timber
only from 6.25 m up (DERIVED from the baked houses), so every block below is brick. Impact 5.38 m/s (MEASURED), 825 kJ
(DERIVED); 3.1 to 3.6 m/s at mid-house (MEASURED). Ground grip at full weight 234 to 321 kN (DERIVED: 0.418 to 0.574 in
the branch's `ground_types.ron`; the ground under the house was not read). First gear at the governor: belt 0.752 m/s,
618 kN without losses (DERIVED). Belts at 0.76 or 1.16 m/s under a standing hull (MEASURED): the tracks slip.

"Held back" is the recorder's solver channels along the hull's forward at the last tick, times 32 ticks/s; at rest
the ground gives the same. "Returned" is along the block's own push. Height is against 36.15 m at mid-house (MEASURED).

| Drive (cut) | Held back, kN: standing / pieces (MEASURED) | Of weight (DERIVED) | Belts, m/s (MEASURED) | Height, m (MEASURED) | Hull's block at the end: way, cells, F, W, taken, returned (MEASURED) |
|---|---|---|---|---|---|
| `08_c-1` (0.8 m) | 241 / 0 | 0.43 | 0.76, slipping | +0.08 (to +0.7 at 17 to 30 s) | shed, 2, 1,763 kN, 82.8 kJ, 35.2 kJ, 208 kN |
| `16_b-2` (1.6 m) | 135 / 195 | 0.59 | 1.16, slipping | −0.03 | shed, 1, 1,117 kN, 9.41 kJ, 6.58 kJ, 445 kN |
| `16_c-2` (1.6 m) | 87 / 73 | 0.29 | 0.00, stopped | +0.24 | shed, 2, 2,059 kN, 50.8 kJ, 12.3 kJ, 104 to 236 kN; shed, 3, 9.57 MN, 1.01 MJ, 25.9 kJ, 136 to 148 kN |
| `16t_a-2` (1.6 m, timber whole) | 249 / 5 | 0.45 | 0.76, slipping | +0.28 | shear-out, 1, 615 kN, 48.4 kJ, 26.2 kJ, 286 kN |

The recorder logs prices, not cell ids: each cell named is the best match of the by-hand price to the logged F and W
among cells in reach of the hull (DERIVED, see Method). Yaw is DERIVED from velocity against forward speed, hull flat.

- **`08_c-1`.** The front left corner catches where the inner cross wall meets the far wall. With steer 0 the hull
  turns left about that corner, to about 109° in 45 s, creeping at 0.03 to 0.13 m/s and climbing remnants. At 20 s
  one standing cell returns 511 kN against a price of 523 kN (MEASURED), 91 % of the weight: the hull stands on it. At
  the end the force is against the drive: two foot cells of the cross wall's end, 1,770 kN = (cohesion 416 + tension
  83 + clamp friction 120) / (1 − 0.65).
- **`16_b-2`.** Straight in (2 to 3°), dead stop at 5.75 s, nose about 2 m past the far wall (DERIVED; nose 3.1 m
  ahead of the hull's origin ASSUMED). One standing cell on 3 points returns 445 kN, of which 135 kN along forward:
  mostly sideways and down, not against the drive. Best match: the lintel cell over the window bay on the right, from
  2.48 m up, so the turret; 1,117 to 1,259 kN = (cohesion 245 to 317 + tension 117 to 139 + friction 7) / 0.35. On
  the other side a loose piece is wedged between the hull and five standing cells (a 12-cell block, 3.84 MN) and
  holds 195 kN. The hull is clamped; friction on its flanks stops it.
- **`16_c-2`.** About 22° left, front left corner on the far wall's jamb, hull raised 0.24 m, belts stopped at full
  throttle. A loose piece bears 309 to 331 kN (MEASURED) on a standing cell priced 1,026 kN; 8 contact points join
  pieces and belts. Lifted and jammed, not out-pushed.
- **`16t_a-2`.** Turned about 68° left over 30 s, then stopped. The front left corner bears on the foot cell of the
  inner cross wall beside the far wall (2.0 × 2.5 × 0.38 m, 2,710 kg), out of plane: by hand 605 kN = cohesion 488 +
  clamp friction 117 (logged 615 kN). Against the drive, at 46 % of the price.

**The same houses, driven through** (MEASURED from `run.json` and `breach.json`; their tick logs were not kept). Touch
offsets agree to 1 mm, so the place is the same. Through: least speed 1.71 / 1.24 / 1.09 / 1.94 m/s, out at 3.67 /
3.56 / 2.81 / 3.77 m/s. Held: 0.97 / 1.26 / 1.01 / 1.52 m/s as the nose meets the far wall, then none. In `16_b` the
through drive felled the very lintel cell and two pier cells above the breach that stand in the held one; in `16_c`
a sill stub 0.7 m high, both lintels and two upper pier cells. The speed that pays a work by motion alone, √(2W/M):
0.57 m/s for 9.41 kJ, 1.30 for 48.4 kJ, 1.70 for 82.8 kJ, 5.95 for 1.01 MJ (DERIVED). Through or held is whether the
speed left at the far wall covers the works in the way; below it the law offers no second way.

## 2. Is #514's cause right?

- *"A pressed cell leaves only after work, and a hull that does not move does no work."* True of the code: the cap
  is `price.force × dt` every step and never falls (`bounded.rs`, `Unpriced::give`); a block leaves only at
  `taken ≥ work`. MEASURED: no price falls as work is taken (`16_b-2`: 1,116 to 1,117 kN while taken went from 2.6 to
  6.6 kJ); in a hold taken creeps at 6 to 98 J/s from solver jitter. But this only restates a force threshold.
- *What the work is* (by hand, DERIVED): bonds 28 to 132 J per block; the rest is the `StandIn` in
  `Standing::price`, the preload's friction over the block's depth. A check that needs no cell identity: a 1.6 m cell
  of a 0.38 m wall has at most 8 m² of faces, 227 J at 28.4 J/m², so the logged works of 9.3 to 83 kJ are at least
  97.5 % clamp work. The law pays it at the bonds' force over W/F = 0.8 to 7.9 cm (DERIVED); brick mortar lets go
  after 29 µm of opening or 0.34 mm of slip (DERIVED from the Brick row: 2G / strength).
- *"The whole push goes sideways (κ = 1)."* Refuted as the cause by `16t_a-2`: its block gives by shear-out, which
  has no κ, and holds 286 kN at 615 kN. Shed prices divided by 2.86 (DERIVED): `16_b-2` 390 kN, below the 445 kN
  returned, so κ decides that hold; `08_c-1` 616 kN against 208; `16_c-2` 720 kN against 104 to 236. One of four.
- *Other causes, as asked.* Hull lifted: yes in `16_c-2` and for seconds in `08_c-1`; this house has no floor or
  beam to ride onto. A load pressing the cell shut: that is the clamp, 7 to 132 kN of each price by hand. Grip lost:
  no, it is the ground's ordinary grip, 0.29 to 0.59 of the weight. The contact design's row "from rest under drive:
  passes" used a drive of 503 kN, ASSUMED there; MEASURED here, 161 to 330 kN.

## 3. The missing truth

**A joint has two resistances, and they do not act over the same travel.** It opens at its tensile strength and
slides at its cohesion until it has taken its separation energy per area (mode I, mode II); then the force falls to
friction, `μ ×` the normal force, for as long as the faces rub: the cohesive-frictional joint law of masonry. Van der
Pluijm's deformation-controlled tests of brick-mortar joints (1992, 1993; values read from Lourenço's 1996 thesis and
later papers, the originals not opened): mode I energy 5 to 20 J/m², mode II 10 to 250 J/m² rising with confinement
and counted above the dry-friction plateau the joint settles on, residual coefficient about 0.75. Lourenço and Rots,
"Multisurface interface model for analysis of masonry structures", J. Eng. Mech. 123(7), 1997, states it. The Brick
row already holds every value (0.69 MPa, 0.165 MPa, 10 and 28.4 J/m², 0.65). Missing is the form: after `Σ G × A` the
block is loose and clamped, not bonded.

**What a hard edge does under a steady force**, since #514 asks. Brick masonry bears about its compressive strength
over the loaded patch: EN 1996-1-1 §6.1.3, `N = β × A_b × f`, β from 1.0 to 1.5. At the row's 12.3 MPa, 300 kN needs
0.024 m², a strip 6.4 cm high across the 0.38 m wall (DERIVED): the edge sinks in centimetres, then the masonry
carries it. Crushing the hull's way through a wall end, an overlap of 0.4 × 1.3 m (ASSUMED), takes 6.4 MN (DERIVED),
20 to 40 times the push. A tank at a crawl passes brick through its joints, never by crushing. Timber across the
grain: 2.5 MPa for C24 (EN 338) times 1.25 to 1.5 (EN 1995-1-1 §6.1.5), so 300 kN needs 0.08 to 0.10 m² (DERIVED): a
hull edge dents a rafter or plate deeply, but a member breaks in bending first (#453), and no hold here is on timber.

## 4. Designs

**A. Spent bonds hold by friction only. Build this.**
- *Law.* `Price` names its two parts: the bonds' work `Σ G × A`, and the clamp, the friction-only force of the same
  boundary (what `holding` already sums for a cracked joint), with the shed's rub as today. A block leaves, at rest
  as now, when its work is spent, or when its bonds' work is spent and it holds a body with more than its clamp: what
  it returned over the step, less what stopped the body's own closing momentum, exceeds `clamp × dt`. A fast body is
  charged as today. Lowering the cap to the clamp instead is rejected: the cell is a fixed collider until it leaves,
  so a falling piece or the hull would sink up to the block's depth (0.38 to 2 m) into standing brick.
- *Lines.* About 150: `bound.rs` 40, `bounded.rs` 25, recorder 10 (with the cell ids #514 misses), two tests 60 (a
  held body above the clamp frees a spent block; one resting below it does not), prose 15. *Per tick:* one more
  friction term per boundary joint in a loop that already runs; no new walk or state (DERIVED from the code's shape).
- *What it predicts here* (DERIVED, clamp by hand). `16t_a-2`: 286 kN against 117, leaves. `16_b-2`: 445 against 20,
  leaves, and the wedge opens. `16_c-2`: the cell the jammed piece bears on, 309 to 331 against 40 to 72, leaves; the
  two foot cells, 104 to 236 against 377, stay. `08_c-1`: the hold at 13 s, 217 against 52, leaves; the last, 208
  against 191 to 344, stays or is marginal. Those that stay: the cross wall's foot, clamp 120 to 132 kN before κ.
- *What else moves.* A tank that bumps a wall at more than about 0.05 to 0.1 m/s (DERIVED; substep count ASSUMED)
  and then pushes gets through block by block, stopping and starting at a crawl. A tank leaning from rest on
  unbroken brick is still held until it backs off and bumps. Rubble resting on cells a blow has loosened sheds them
  when it outweighs their clamp, and through κ = 1 a load from above can do that: here the hall could strip again.
  A loosened fence or tree member leaves sooner, still whole. The belts' blocks take the same clause.
- *Cheapest test that refutes it.* The four kept recipes (`ram.harness.ron`) unchanged, plus the hall drive of the
  same battery. Refuted if `16t_a-2` or `16_b-2` still ends inside the house, or if hall cells leave that no body
  held above their clamp (the new recorder fields say which).

**B. A bearing limit where a hard edge bears. Do not build.** The cap per contact becomes bearing strength × patch
area and the excess crushes the cell. It needs a patch area the solver does not give, about 300 lines and a face clip
per manifold, and it moves every piece resting on a corner. Section 3 refutes it on paper: 6.4 MN to pass. It is
also the crush price the contact design tried and lost. Not designed: κ from the statics of the push, next in line
if A's test leaves the cross wall's foot holding; a head-on push then sheds nothing sideways, so it is no mere cut.

**#575.** Same truth: a joint's state follows the energy it has taken. #575 opens a rest that was never paid
(structure check, blows); here a bond paid 50 to 500 times over still holds (contact law). Two sites, two accounts
of energy: build them apart.

## Method and what is not settled

- By hand: a Python copy of `walk`, `holding`, `price`, `shear_out` and `shed`, run on each baked house in its final
  standing state from `breach.json`. Preload ASSUMED as the weight of the brick column above each joint (the game
  solves it). Best matches: within 2 % on force and 8 % on work, `16_b-2` within 13 % and 27 %. Cell identities are
  matches, not readings; the split of work into bonds and clamp does not depend on them.
- Open: whether `16_c-2` drives off once freed (it sits 0.24 m high on rubble, #431's ground). No hosted run was
  made; A's predictions are arithmetic on the logged returns.
