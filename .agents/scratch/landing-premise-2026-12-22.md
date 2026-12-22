# Landing premise: what planks need (#436, #441), 2026-12-22

Subject: the game's building-destruction model, game state only: how a loose piece of a building
(a timber board, a brick slab) cracks when it lands or is struck. A fresh read of the landing law
after the give (2026-12-12) and C (2026-12-16) were refuted on paper. No code changed, no cargo,
no game run.

Labels: MEASURED (this note's bench, `landing-premise-2026-12-22/premise.py`), READ (a file, a
table of the earlier check, or a source read here), DERIVED (by hand from the numbers named),
ASSUMED. Table cells are MEASURED unless the column says "check" (READ from
`short-hit-law-check-2026-12-16/tables/`). "Field" is the largest bond demand over capacity.
B is the check's lossless stepped lattice; B2 is B with the two sourced corrections of section 4.

## 1. Verdict

1. **Planks do not need C, or any stepped law.** The smallest true law is one energy bound on
   main's own field, here called E: *the bonds of a struck piece cannot hold more strain energy
   than the blow delivered to them.* Main's knocks give a field with strain energy `U1`; the blow
   delivers `Eb`; the knocks are scaled by `lambda = min(1, sqrt(Eb / U1))`. No authored number,
   no stepping, no new factor (one more back-substitution a pass). Section 2.
2. **E clears the board lines the check drew.** On shipped timber sizes cut at 1.6 m it reads
   0.92 to 1.15 of B2 when struck at a joint and 0.60 to 1.02 when struck at a length's own
   middle (C: 0.89 to 1.08 and 0.72 to 1.25; main: 1.55 to 27.6). A board landing flat reads 0,
   a 10 km/h touch and a 0.5 m drop cut nothing, a 40 km/h ram cuts all 12 fence boards.
3. **Masonry does not have to move with it.** At the shipped 0.8 m pitch E commits main's exact
   cracks in 38 of 40 landings; the two that move are in-plane corner landings of a 49-chunk slab
   from 1 and 3 m, where main's field held more strain energy than the landing had.
4. **Masonry's missing truth is the ground's yield; the joint's softening is second; loss in the
   joint is not one.** A ground that yields at 0.3 MPa (DERIVED from Chau et al. 2001) cuts the
   reference's field 3.5 to 12 times; with the softening joint (READ, Lourenco 1996) a fine brick
   panel dropped 0.1 m on a corner cracks 4 of 144 joints, not 110. On a hard surface the
   reference stays outside the believable range (section 4): a fourth suspect, the contact's shape.
5. **Which failures touch shipped content.** B's absurdity does: at 0.8 m cells it cracks 12 of 12
   joints from 0.1 m (B2: none). C's (b) does: a 49-chunk slab flat on its bottom row on brick
   reads 4.47 to 12.57 by C's first read where B2 reads 0.79 to 1.91. C's (a) was run on fine cells
   only. C's L7 failure is the fine leaf alone, a fixture. Main's over-reading of timber (point 2)
   touches shipped content the day slice 5 puts house timber on `Lengths`.
6. **Recommendation: build E and slice 5 in one lane.** Fallback if E fails in play: `Lengths` on
   main's law as it is (section 7).

## 2. The law, and what it deletes

Main today (READ, `src/debris/crumble.rs`): each patch's blow becomes a Hertz peak force
(`contact_law::peak_force`, patch mass `J / v`), held steady beside the presses; the kernel
judges every bond on that static field; cracks commit most overloaded first, paid from the
compliance share of `1/2 J v`, up to 16 passes. Its error on timber is one of kind: a long piece
flexes, so the peak force held steady stores far more strain energy than the landing has
(MEASURED: `lambda` 0.007 to 0.58 on the whole fence boards, `U1` 3 to 20,000 times `Eb`).

E, per landing group and pass, in the terms of that code:

- `U1`: the strain energy of the kernel's field under the knocks alone (the blow part of
  `landing_force`). The kernel returns it with the field: one more right-hand side on the
  factor the pass already built.
- `Eb = max(0, sum over patches of 1/2 v (J - m_own v))`, less the fracture work already spent
  this landing, times a fragment's mass share. `J` and `v` are the patch's `struck` and
  `closing`. `m_own` is the patch mass had the struck chunk been free of its part:
  `1 / (v / J - w_part + w_chunk)`, `w` the rigid mobility at the patch along the blow
  (`1/m` plus the rotary term) of the part and of the struck chunk alone. `1/2 J v` is what the
  solver's stop took; `1/2 m_own v^2` is what stopping the struck chunk alone takes, which no
  bond carries; the rest reached the others through the bonds.
- `lambda = min(1, sqrt(Eb / U1))`. The bond check reads press + `lambda` times knock. Cracks
  commit and are paid exactly as today.

Why it is a law and not a rule: it is energy conservation, stated as a bound, for every material
and body; `lambda = 1` returns main. Its limits are the ones the owner's rules ask for. A slow
push: `U1` falls as `(m v^2)^1.2` and `Eb` as `m v^2`, so `lambda` is 1, and the presses are
never scaled: today's static answer (DERIVED). A flat landing: every chunk stops itself, `Eb = 0`
(MEASURED: 0 in all 96 flat cases, whatever the impulse shares). A stiff piece: `U1` below `Eb`,
main unchanged. No threshold, no grace period, no size limit; every piece keeps interacting.
**Its loss** is no material number: it is the solver's own plastic stop, already resolved. (The
sourced material loss in this note, the ground's yield, belongs to masonry's separate truth.)

A closed form says the same on a continuous bar (DERIVED): struck at its middle, the static shape
with its inertia relief holds `U = P^2 L^3 / (640 E I)` at a peak moment `P L / 8`, so
`sigma = v sqrt(15 eta E rho)`, `eta = Eb / (1/2 M v^2)`, free of length and section. With the
Wood row (READ: 11.2 GPa, 448 kg/m3, 40.2 MPa) a cut starts at `4.64 / sqrt(eta)` m/s: a drop of
1.1 m at `eta = 1`, 2.2 m at 0.5. B's first cuts fall between 1 and 2 m (READ, the check).

**What it deletes.** On main, nothing: E adds two scalars to the check main already runs. It
closes #441 without the give and the wait (the parked branch `park/plank-slice-2-give` is
dropped), without A's two closed forms, and without C's stepped swing, modes and crack order,
none of which is built. Slice 5 deletes `Whole` and D1 as the plank design says.

## 3. The premise: options weighed (question 1)

Fence boards are the check's 12 (`wall_boards`); timbers are shipped sizes (READ from the bakes:
house_1 6 to 6.6 m, hall_1 5 to 16.6 m) cut square at 1.6 m (ASSUMED equal lengths). Cells count
fence boards cut, of 12.

| option | flat, 3 m | 0.5 m drop | 10 km/h touch | 3 m across a brick, face and edge | 40 km/h ram | field over B |
|---|---|---|---|---|---|---|
| main as it is | whole in play (READ) | cuts | cuts | cuts | cuts | 0.7 to 121 boards, 1.55 to 27.6 timbers |
| E without the struck chunk's own energy | 9 | 0 | 0 | 12, 9 | 12 | 0.59 to 1.68; flat 0.44 to 104 |
| **E** | 0 | 0 | 0 | 10, 4 | 12 | 0.46 to 1.50; flat 0 |
| C (check) | 0 | 0 | 0 | 12, 8 | 12 | 0.58 to 1.36; flat 0.41 to 3.51 |
| B (check) | 0 | 0 | 0 | 11, 11 | 12 | 1 |

- Main's field passes strength in 76 of 84 timber cases; B2 cuts in 24, E in 20, C in 19.
- The option simpler than E (the landing's whole energy as the bound) fails the flat end: it cuts
  boards that land flat. The struck chunk's own stop is the one term that cannot go.
- E by case over B, fence boards (571 rows with B above 0.2): middle 0.74 to 1.10; two ends 0.67
  to 0.92; shared brick 0.86 to 0.94; end and face 1.03 to 1.50; struck 0.74 to 1.09; short
  windows of 1 to 6 m 0.46 to 1.14. Flat: E 0 where B is under 0.12. Most cuts in a board: 2 (B: 3).
- E's weak side is known: a piece of two or three lengths struck at its long length's middle
  reads 0.46 to 0.71. E reads the stop as plastic (the solver's); B and B2 let the struck length
  rebound elastically. A 5 m timber of three lengths rammed there at 40 km/h reads 0.75 to 0.82
  by E and 1.14 to 1.16 by B2. The wood's contact crush (READ: 5.6 MPa, the Wood row) moves the
  reference by 0 to 9 % only.
- Two-part hits (the check's B): the board's side reads 0.78 to 1.20 of B. The other side: a
  board 1.02 to 1.38; a free fine slab 1.83 to 2.55 and a standing fine wall 2.51 to 2.83, where
  `lambda` is 1 and E is main (C there: 1.64 to 2.27 and 3.47 to 5.67).

So: planks need the energy bound and nothing stepped. Masonry is stiff enough that the bound
rarely binds, so it stays on main's law, with main's faults (section 5).

## 4. Masonry's missing truth (question 2)

| fact | value | source, how read |
|---|---|---|
| a joint softens in tension over its fracture energy, exponentially | 5 to 20 J/m2 for bonds of 0.3 to 0.9 MPa; opening to nothing about 0.15 mm | READ: Lourenco, P.B. (1996), *Computational strategies for masonry structures*, PhD thesis, TU Delft, section 2.4.1 and figure 2.4, citing van der Pluijm (1992). The Brick row's 0.69 MPa and 10 J/m2 sit inside it |
| net bond area | 35 % of a specimen's section, 59 % estimated for a wall | READ: same, figure 2.5 |
| soil under a falling block | 16 to 300 kg concrete boulders at 0.8 to 14.7 kJ leave holes up to 0.2 m deep; normal restitution 0.4 at most, falling with energy; soil secant moduli 3 and 3.7 MPa | READ: Chau, K.T. et al. (2001), "Rockfall field test at Tung Shan Terrace, Hong Kong", Proc. 14th Southeast Asian Geotechnical Conference, vol. 1, pp 719-724 |
| ground hardness | 0.3 MPa: 14.7 kJ over 0.2 m is 73.5 kN, under a 0.25 m2 face | DERIVED from Chau; ASSUMED the two maxima are one test, face down. Range run: 0.15 to 0.6 |
| fallen masonry | parapets and gables came down as "individual bricks or larger masonry sections"; lime mortar under 2 MPa | READ: Dizhur, Ismail, Knox, Lumantarna, Ingham (2010), "Performance of unreinforced and retrofitted masonry buildings during the 2010 Darfield earthquake", Bulletin of the NZSEE 43(4) |
| loss in the joint | none read. A damping ratio `z` lowers a first peak by `(1 - exp(-pi z)) / 2`: 4.5 % at an ASSUMED 0.03 | DERIVED: it cannot move a first-peak crack count |
| rocking walls keep about 95 % of the rigid-stop restitution | not read (a search summary only) | ASSUMED: Sorrentino et al. 2011, doi 10.1007/s10518-011-9291-1 |

The stepped reference with them (`run_B2`): a bond past strength softens to nothing over its
fracture work (the check's Bw); a contact follows Hertz until its plastic line `2 pi R H d` (a
sphere's plastic contact area times the hardness `H` of the softer side), never past `H` times
the cell's face, and gives back only its elastic recovery. Cross-check (DERIVED): a 295 kg chunk
from 1 m sinks 9.5 cm and rebounds at a restitution of 0.39, against Chau's 0.4 at most.

A slab out of plane on a corner, 10 degrees of tilt (ASSUMED, the check's), on the ground. A
cell: field; joints cracked; pieces; mass share in pieces of three cells or more.

| slab | h m | B | Bw, softening | By, yield | B2, both |
|---|---|---|---|---|---|
| fine 9x9, 1.58 m, 1,148 kg, 144 joints | 0.1 | 13.6; 110; 49; 0.14 | 36; 10; 0.91 | 2.21; 48; 14; 0.95 | 4; 2; 1.00 |
| | 1 | 57.8; 144; 81; 0 | 128; 66; 0.05 | 5.25; 78; 29; 0.73 | 38; 9; 1.00 |
| | 3 | 102; 144; 81; 0 | 142; 79; 0.04 | 8.44; 92; 37; 0.57 | 52; 14; 0.94 |
| shipped 3x3, 2.4 m, 2,657 kg, 12 joints | 0.1 | 5.00; 12; 9; 0 | | | 0.87; 0; 1; 1.00 |
| | 0.5 | 12.5; 10; 7; 0 | | | 1.68; 2; 2; 0.89 |
| | 1 | 15.2; 12; 9; 0 | | | 1.96; 6; 3; 0.89 |
| | 3 | 22.3; 12; 9; 0 | | | 2.96; 8; 5; 0.67 |
| shipped 7x7, 5.6 m, 14,465 kg, 84 joints | 0.1 | 21.5; 70; 35; 0 | | | 6.06; 34; 11; 0.88 |
| | 1 | 84.3; 84; 49; 0 | | | 12.1; 58; 23; 0.59 |
| | 3 | 182; 84; 49; 0 | | | 21.1; 72; 37; 0 |

- **The ground's yield is the missing truth**: it alone cuts the fine panel's field 6 to 12
  times. Softening alone saves the 0.1 m drop and nothing above it. Together the slabs come into
  a believable range. (The fine B2 run from 0.1 m was stopped at 1 s, before it came to rest.)
- **What a real brick panel does on a corner, by B2**: a 1.6 m panel cracks along one line from
  0.1 m, into about 9 sections from 1 m and about 14 from 3 m, nearly all of three bricks or
  more. A 2.4 m panel lands whole from 0.1 m, in 2 from 0.5 m, 3 from 1 m, 5 from 3 m. A 5.6 m
  panel breaks from 0.1 m, as it must: across its span its own weight asks 17.7 kN m per metre of
  a section that holds 7.2 (DERIVED from the Brick row). The field record agrees in kind: bricks
  and larger sections together.
- **It hangs on the ground's hardness**, an Unknown for the maps' soil: the 2.4 m panel from 1 m
  is in 2 pieces at 0.15 MPa, 3 at 0.3 and all 9 at 0.6. A plate or penetrometer value settles it.
- **On a hard surface the reference is still outside the range.** On brick, with the brick's
  crush as the hardness (READ: 36.5 MPa times 2.357), the fine panel cracks 134 to 144 of 144
  from 0.1 m in every reference, and the 2.4 m panel 12 of 12 (field 24). The contact there is
  the equal-volume sphere, a StandIn: by hand a corner's crush area grows from nothing
  (`2.6 d^2` for a cube corner) and gives 65 kN where the sphere gives 260 (DERIVED, not run).
- **The same truth in closed form brings main's own read to the reference**: main with the yield
  in its knock (`yield_peaks`: Hertz to the depth `(kp / k)^2`, the plastic line after) reads
  0.47 to 1.38 of B2 over 18 shipped-pitch landings on the ground, where main reads 1.18 to 21.3.
  That is a small later lane (`contact_law`, one ground datum, the budget's share on a yielding
  ground); planks do not wait for it.

## 5. The refuted lines again, on shipped content (question 3)

**L3, field within 0.5 to 2 of the reference.**

| content | E over B2 | C over B2 | main over B2 |
|---|---|---|---|
| timbers at 1.6 m, struck at a joint (42 cases) | 0.92 to 1.15 | 0.89 to 1.08 | 3.95 to 27.6 |
| timbers of 3 and 5 lengths, struck mid-length (42) | 0.60 to 1.02 | 0.72 to 1.25 | 1.55 to 14.5 |
| 0.8 m slabs on the ground: corner, edge, in-plane corner (18) | as main | first read 1.57 to 30.8 | 1.18 to 21.3 |
| 0.8 m slabs on brick: the same (12) | as main | first read 0.58 to 1.99 | 0.42 to 2.07 |
| 0.8 m slab flat on its bottom row, on brick (6) | 0 | first read 0.08 to 1.43 at 3x3 and 4.47 to 12.57 at 7x7, the field itself | 0 |

E holds L3 on timber. On masonry E is main: main over-reads the corrected reference on the
ground because its ground cannot yield, and reads nothing where a slab lands flat on its bottom
row (B2 there: 0.31 to 0.79 and no crack, but 1.91 and 14 joints for the 7x7 from 3 m). C as
written has the same elastic ground and over-reads the same way, and (b) stands against it at the
shipped pitch. Neither fault is new with E, and neither is in the planks' path.

**L4, slabs neither whole nor single chunks.** Pieces of a 3x3 slab (9 chunks) and a 7x7 (49) on
a corner on the ground, from 0.1, 1 and 3 m:

| | 3x3 | 7x7 |
|---|---|---|
| B2 | 1, 3, 5 | 11, 23, 37 |
| main, and E | 1, 8, 9 | 1, 48, 49 |
| main with the yield | 1, 2, 9 | 1, 41, 49 |
| C, a read a tick | 2, 4, 3 | 4, 8, 9 |
| B | 9, 9, 9 | 35, 49, 49 |

Main and E hold the low end (whole from 0.1 m, by budget) and fail the high end from 1 m: single
0.8 m chunks where B2 keeps sections. That is main today, on main today.

**L7, cost.** E adds no factor: per pass one back-substitution on the pass's factor (the knocks
alone, for `U1`) and a closed form per patch. On the 49-chunk element that is 30,096 operations
beside 431,772 + 30,096 (READ, the check's `cost_hall.tsv`): 6.5 % of a pass, 0.014 ms at
0.47 ns (DERIVED). A timber of 3 to 11 lengths is a smaller solve than any masonry element. C's
L7 failure (the fine leaf, 42 to 396 M operations in its worst tick, READ) has no counterpart.

## 6. Recommendation (question 4)

**Build E and slice 5 in one lane, E first.** The law is section 2.

Refuting lines, each with an absurd end on both sides; a result outside one points at a missing
truth, never at a number to tune:

1. A timber landing flat from 3 m stays whole; dropped 3 m across a brick, most cut. Absurd: a
   flat landing cuts; nothing cuts from 3 m.
2. A hull touch at 10 km/h cuts nothing; a 40 km/h ram at a timber of four lengths or more cuts
   it. Absurd: walking pace snaps a beam; a ram leaves every beam whole.
3. No landing or ram leaves a timber as single pitch lengths throughout. Absurd: matchsticks; and
   at the other end no cut at all in a collapse of house_1.
4. Play against the bench: drops and strikes as the held slice measured them (READ,
   `plank-slice-2-2026-12-12.md`: none of 36 cut twice from 3 m, none flat or end first, none at
   10 km/h, all 36 at 40). E on the bench: none flat, none at 10 km/h, 12 of 12 at 40.
5. Masonry: house_1 and hall_1 fragment counts on three hosted trajectories stay inside main's
   own spread. Absurd: masonry stops cracking; masonry counts jump.
6. A ramp of force reads the static answer (identical by construction; one test).
7. Cost: the hosted collapse's mean tick stays under 18.75 ms on three trajectories (the plank
   design's line).

**Cost on two cores against the 31.25 ms tick.** The law: 6.5 % on a landing pass, nothing
elsewhere; groups are still judged in parallel. The real cost is slice 5's and is not the law's:
84 and 415 more collider chunks, 1.0 to 1.8 and 5 to 9 ms a tick awake (READ, the plank design,
its "one unknown"). A hosted night prices it.

**Build rounds.** E: one build round and one fix round, half a bay-day (ASSUMED, by the plank
design's measure for slices of this size): the kernel returns its field's strain energy;
`crumble` computes `Eb` and `lambda`; three tests (flat lands whole, a ramp is static, `lambda`
never above 1). Slice 5: a bay-day and a hosted night (READ, the plank design, ASSUMED there).

**How the houses' timber gets its lengths.** Slice 5 as designed: house_1 and hall_1 take
`Lengths` at the 1.6 m pitch, `Whole` and D1 go, one hosted collapse on three trajectories. Both
fit one lane: the law is two files (`debris/crumble.rs`, `parts/kernel.rs`), slice 5 is data,
bakes and deletions, and one hosted night prices both. Slice 5 must not land before E: on main's
law the same timber passes strength in 76 of 84 cases.

**What a player sees under E.** Timber the hull rams at speed breaks into two to four lengths;
timber that falls 2 m or more across rubble breaks once or twice; timber that lands flat or
falls less stays whole. If the owner wants more of it cut, the lever is the Wood row's bending
strength (an anchor he may move): the cut speed follows it in proportion. Never the law.

## 7. Fallback, if E fails in play

`Lengths` on main's law, unchanged. A player sees every timber come apart into 1.6 m lengths at
the first knock: main reads a timber at 1.55 to 27.6 times the reference, so a 0.5 m drop across
anything or a 10 km/h touch cuts every bond the field passes (main in play, READ: all 36 boards
cut three times or more from 3 m). It looks like planks and it is not true; flat on the ground
they still stay whole, for want of budget.

## 8. The bench, and what it does not show

`landing-premise-2026-12-22/`: `premise.py` (B2, E, the yield's closed form, the shipped pitch),
the check's `landing_check.py` and `short_hit.py` copied unchanged, `run.sh` (one process, one
thread, only at memory pressure 1), `tables/`. Runs measured at 35 to 49 MB resident (MEASURED);
all under a minute but the fine panel on brick (over 3 minutes).

    run.sh boards                                  # E on the check's 708 board rows
    run.sh beams 1.6 1                             # shipped timber sizes, struck at a joint
    run.sh beams 1.6 1 5x0.19x0.16,8x0.19x0.16,5x0.2x0.05 _odd
    run.sh pairs                                   # two-part hits, both sides
    run.sh corner fine 9 ground 0.1,1,3            # B, Bw, By, B2 (and brick)
    run.sh landing shipped 3 ground 0.1,0.5,1,3    # references and laws, a read a tick
    run.sh landing shipped 7 ground 0.1,1,3 oop:corner,ip:corner B,B2

Not shown:

- Nothing ran in the game. The kernel's push-only cracked edges are not in E's bench solve.
- E's patch masses are the bench's rigid stops; the game's are the solver's `effective_mass`.
  E's partner term (`w_part`) is exercised only in the two-part hits.
- The struck chunk's own inertia: its hull tensor here; the kernel's sphere reads 0.59 to 1.55
  on the fence boards (0.46 to 1.50 with the hull tensor).
- B and B2 have no gravity and no friction; a slab's slap-down is carried by its speed alone.
- C's (a) at the shipped pitch was not run. By scale a fence board cannot crack a 0.8 m slab; a
  130 kg beam's knock is about 7 times a 5 kg board's (`m^0.6`, DERIVED), so main, C and E alike
  can crack masonry a beam lands on, as whole beams do today.
- The ground's hardness is one derived value from one paper; the range moves the answer (section
  4). The softening run used the Brick row's 10 J/m2 only.
