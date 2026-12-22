# Tipping premise (#445), 2026-12-23

Subject: the game's building-destruction model, game state only: whether a standing brick pressed
by a body or by resting rubble slides, turns or stays. A read-only look at option G
(`bound-premise-2026-12-17.md`): round 1 as built at `a7da625fc`, round 2 at `ff176ebd7`, main at
`46a3069f7`. No cargo ran here. Labels: MEASURED (a hosted run), READ (a file or note), DERIVED
(here, by hand or by a small script over the runs' result files).

## Answer

1. **The one-block premise is refuted, by its own rule.** In round 2 the hull stands at the hall
   junction 0.1 m in for 9.8 of 10 s, bringing 389 kN to standing blocks whose shown ways cost
   0.7 MN at the cheapest and 3.8 MN at the median (MEASURED). None takes work; nothing is freed.
2. **G does not land, in either round.** Round 1 moves 6 pier bricks in the hole and frees plugs
   of 22 to 103 cells in a tick. Round 2 holds the hole and stops the hull dead at the junction.
   Both still free a roof frame in one tick, with bound passes up to 385 and 307 ms after it.
3. **What the two rounds proved.** Read on matter and at corners, the hole comes out right: 4
   bricks freed, no pier brick moves. With turning priced, no hull was held by a standing block
   in round 1's eight starts. One block priced alone cannot give both: the readings that hold a
   brick under rubble hold a junction against the hull. And most hulls that stop, on all three
   laws, stop on loose pieces with their belts stopped or spinning, which is no part of this law.
4. **Decision.** Nobody builds further on G. The second hosted build ships on main's law. B is
   not landed before that build: its hulls stood in 4 of 8 starts and it has no hosted run. The
   patch-scale solve goes to the owner as a paper design, with the two hand checks of section 4.
5. **For the owner, in plain words.** Ship the second build on the wall rule the game has now:
   the new rule either lets a whole roof leave in an instant or stops the tank dead at a wall
   corner, and it is too slow for the server either way. Do not spend a round on the fallback
   before the build, because it only helps where rubble lies on wall that has already cracked
   and does nothing for a tank that is stuck. After you have driven the build, pick the next
   step by what bothers you most; I expect it to be the tank stuck on loose rubble, which no
   wall rule here causes or cures.

## 1. The hole

MEASURED unless READ; one run each; the no-tension seam; 11 bricks removed, 139 left.

| | stand | on beds | off beds | freed | pier bricks moved | peak KE |
|---|---|---|---|---|---|---|
| round 1 | 50 | 77 | 12 | 44 | 6, 1.3 to 10.5 mm | 33.0 J |
| round 2 | 92 | 40 | 7 | 4 | 0 | 19.2 J |
| main (READ) | 11 | 50 | 78 | 81 | 14, 2.3 to 32.5 mm | 178.9 J |
| B, parked round 1 (READ) | 28 | 105 | 6 | 64 | 6, 1.6 to 9.3 mm | 19.2 J |
| parked round 2 (READ) | 100 | 33 | 6 | 0 | 0 | 19.2 J |

Shipped mortar frees nothing in rounds 1 and 2 (MEASURED). The settle design's believable range
is 6 bricks off their beds up to the triangle's 11 and a chimney (READ).

**Round 1's first 17 freed**, each with its joints before its step (MEASURED; preload in N; a
brick weighs 41.7 N, DERIVED). The class is read from geometry and joint state.

| class | bricks: tick; course, span in m | joints before the step |
|---|---|---|
| alone, 4 | t3: 9, −0.84..−0.60 with 10, −0.96..−0.72. t4: 4, −0.48..−0.24. t5: 3, −0.60..−0.36 | one half-bed at −41.7 (the pair −83.4); nothing stands under the overhang or over the tail |
| unseen, 7 | t5: 6, 0.24..0.48; 9, 0.60..0.84 with 10, 0.72..0.96. t6: 4, 0.24..0.48; 8, 0.48..0.72; 5, 0.36..0.60; 6, 0.48..0.72 | beds −41.7 to −126.2; a standing brick under the other half or over the tail, its joint cracked and separated, preload 0 |
| seen, 6 | t6: 1, −0.60..−0.36; 1, 0.36..0.60; 7, 0.36..0.60; 5, −0.84..−0.60 with 6, −0.96..−0.72 and 7, −0.84..−0.60 | beds −73.1, −259.3, −83.4, −132.8; a standing brick over the tail on a joint that presses: −31.4, −218.2, −41.7, −23.4 to −89.4 |

- **Alone: the law is right.** A 0.24 m brick on a half-bed has its centre over the bed's edge,
  so its weight restores nothing (DERIVED); a body at rest on it is priced 41.36 N (MEASURED).
  It does go when rubble lands on its overhang. The fault is in line 2, which counts it.
- **Unseen: a turn through a standing brick.** Course 8, 0.48..0.72 lies on two standing bricks;
  its joint to one reads separated, and a body at rest over that half is priced 41.36 N for a
  turn with no work (MEASURED). `pressing` is false for a separated joint, so the brick across
  it resisted nothing, shut no hinge and joined no plug (READ: `Standing`, round 1).
- **Seen: the builder's case.** Course 1, 0.36..0.60 carries 259.3 N on its half-bed and 218.2 N
  on its tail (MEASURED). Its turn moves the tail face's centre 36.9° into the brick above
  (DERIVED), under the law's 45° line, so the face is slid along: priced 267.5 N (MEASURED). At
  the face's far corner the motion is 56.3° in (DERIVED). A brick four ticks into free fall met
  that price: 1.226 m/s (MEASURED), 5.2 N·s, 167 to 1,000 N (DERIVED).
- **The builder's forecast.** "Pricing a turn by the joints it closes does nothing where the
  joint has separated": right, for 11 of the 17. "So the choice is a patch-scale solve or option
  B": not forced by the hole, where geometry was enough. The junction forces it (section 3).
- **The 30 kg box test was a fixture fault.** Its load line meets the bed 0.65 × 0.12 = 0.078 m
  ahead while it slides, outside the 0.06 m half-bed (DERIVED). The law agreed with the hand
  check; it is the alone class.
- **Fairness.** The no-tension wall is a fair subject: the edge of a breach. Line 1 is fair.
  Line 2 as written is not: an edge brick in an exact half bond is on a knife-edge (READ: the
  settle design). With whole mortar a half-bed holds 9.9 kN against a 42 N brick (DERIVED).

## 2. The two readings

**What a motion closes on is matter, not a joint.** Round 2 built both (READ: its diff):

1. **Joint state read as absence.** Which faces shut a turn, back a push or join a slide's plug
   is decided by a standing cell lying across the face (`meets`), no longer by `pressing`, which
   a separated joint fails. What a face resists with stays with joints that press.
2. **A turning face read at its centre.** A rigid face that closes bears where it closes most:
   `shuts` judges it at its corners by the same `BEHIND`.

Predicted before round 2 ran: 13 of the 17 held, the 4 alone bricks freed (DERIVED). Round 2's
hole: 4 freed, those four, at ticks 10 to 13; no pier brick moved; 7 off their beds; asleep at
tick 33 (MEASURED). The residual I named then is what the junction met: a turn that closes on
matter is shut, where the truth is that the hull moves that matter too.

## 3. The rams

MEASURED, hosted, one run a cell, 10 s after contact; a gable start needs 22.9 m to cross, a hall
start 18.9 m. A cell is the crossing time, or "no" with reach in m and the hull's speed at 10 s.
The last three columns are the most cells freed in one tick and the worst bound pass in ms.

| start | main | round 1 | round 2 | main | round 1 | round 2 |
|---|---|---|---|---|---|---|
| gable 0, first | 7.8 s | no: 16.5, 0.05 | 9.2 s | 5; 4.2 | 33; 385 | 17; 11.7 |
| gable 0, second | 9.8 s | no: 21.2, 3.24 | no: 12.2, 0.00 | 7; 2.7 | 7; 10 | 7; 3.9 |
| gable 1 mm, first | 8.4 s | 7.6 s | 8.5 s | 7; 4.9 | 66; 142 | 48; 307 |
| gable 1 mm, second | no: 20.8, 1.95 | 9.2 s | no: 21.7, 3.31 | 5; 3.2 | 7; 19 | 22; 304 |
| gable 2 mm, first | no: 14.9, 0.00 | 9.0 s | no: 22.0, 3.01 | 7; 2.6 | 7; 4.7 | 25; 272 |
| gable 2 mm, second | no: 20.6, 1.45 | no: 19.8, 0.45 | no: 22.1, 3.01 | 8; 3.7 | 23; 238 | 7; 7.3 |
| hall junction | no: 8.8, 0.01 | no: 10.0, 0.31 | no: 0.1, −0.01 | 20; 10.4 | 103; 52 | 8; 3.1 |
| hall wall | 6.3 s | 7.1 s | 5.9 s | 19; 13.4 | 38; 148 | 37; 117 |

Bound pass mean: main 0.45 to 2.2 ms, round 1 0.67 to 10.6 ms, round 2 0.5 to 10.2 ms. Fallen
chunks: main 51 to 171, round 1 71 to 249, round 2 10 to 174.

**"Crosses in 10 s" is not a line.** It asks a mean of 2.29 m/s after contact (DERIVED), and
crossings take 5.9 to 9.8 s. Read by the hull's state at 10 s the gable starts are alike: stopped
in 1 of 6 on main, 2 in round 1 and 1 in round 2; every other hull crossed or was moving at 1.45
to 3.31 m/s, 0.8 to 2.3 m short. Main flips on a repeat of one start. My earlier test, "a start
that does not cross refutes the law", is withdrawn.

**What held each hull that stopped** (DERIVED from the result files; "slow" is under 0.5 m/s):
- **Main, gable 2 mm first: standing cells.** It presses a standing block in 119 of 144 slow
  ticks: sheds priced 426 to 547 kN that return up to 338 kN, belts slipping at 1.38 m/s.
- **Round 1, gable 0 first: loose pieces.** From 7.5 s it stands 0.55 m up among 116 to 125 awake
  pieces, belts stopped at full throttle in 71 of 81 slow ticks. Standing cells retard it by
  over 20 kN in 1 tick. Gable 2 mm second: belts slipping at 1.38 m/s among 28 to 120 pieces.
- **Round 1, junction: loose pieces.** Plugs of 44 and 103 cells leave at 0.09 and 0.12 s; then
  1 to 2 m/s inside 112 to 138 pieces. Main: 8.8 m, among 146 pieces.
- **Round 2, gable 0 second, the 5 s stand: no grip.** From 5.0 s it rests 0.24 m up with its
  belts turning at 1.45 m/s on 10 pieces. Nothing retards it: standing cells 0.0 kN, pieces
  +7 kN at the median, forward. It presses no standing block. The five blocks its pieces press
  show a cheapest way of 93 kN at the median, and none returns its price in 818 rows. The hull
  brings nothing, so the premise's rule does not apply: this is a tank without grip on rubble.
- **Round 2, junction, the 7 s stand: the law.** At 0.03 s the hull turns out blocks of 6 and 2
  cells (745 and 153 kN). In the next tick it goes from 4.37 to 0.08 m/s, 7.8 MN over the tick
  (DERIVED, 57 t), its pieces lying against blocks of 12 and 2 cells that show a slide at
  2.46 MN and a turn at 3.93 MN. It is slow for 9.78 s. Pieces return 389 kN to it at the median
  (241 to 444 kN, 5th to 95th centile; the grip limit is 503 kN, READ), through 6 pieces onto 6
  standing blocks, none the hull's own after 0.22 s. Each row shows the block's way with least
  work left (READ): 3.8 MN at the median, the cheapest in a tick 679 kN at the median. In 2,126
  rows none returns its price and none takes work; nothing is freed after 0.03 s, 10 in all.

**Why 0.1 m, where main reached 8.8 m and round 1 10.0 m.** The junction's blocks cost the same
in both rounds: a 2-cell turn at 3.95 and 3.93 MN, a 2-cell slide at 2.82 MN, a 4-cell slide at
2.02 and 2.00 MN (MEASURED). Only a moving hull spends such ways. Round 1's did, in its first
four ticks, and what left were the plugs of 44 and 103 cells that line 7 forbids. Round 2's was
stopped a tick sooner with none spent, and at rest it brings a tenth of the price. Main gives
every press a way (its shed, READ). **Which reading:** the record cannot say. The rounds part at
the first tick of contact, before any joint has cracked (0 before contact, 38 in the whole run,
MEASURED), and reading 1 changes nothing until a joint has separated, so it did not start it.
That leaves reading 2, or round 2's third change (a point counts as at its bound only when it
wants more), which only a run can separate.

**Line 7 fails in both rounds, on the roof frame.** Every tick that frees over 13 cells gives
birth to timber members over 2 m in radius: one pressed cell slides and takes its run whole
(READ: `walk`, `joins`). The hull's slide of one cell at 752 kN takes 22 cells at 0.16 s in
round 1 and, unchanged, in two starts of round 2; others take 23 to 48 (MEASURED). The frame
comes down in 5 of 6 gable starts in each round, on main in 1 of 6.

**The 100 to 385 ms passes** come one to three ticks after such a plug: 385 ms after 22 cells in
round 1; 307, 304, 272 and 117 ms after 22, 22, 23 and 37 in round 2 (MEASURED). The cost is
turn pricing, hinges × presses × faces (READ: `weigh` calls `drive` for each press), on one
block of 41 to 64 cells under 1,000 to 2,600 contact points. An exact change exists, summing the
closed faces once for each distinct press force, about 100 times less on such a block (DERIVED).
It is moot: no round builds it, and main, which prices slides only, has no such term.

**Verdict.** The premise note's rule (READ): "If a start still stands with every press's least
way above what the hull brings, the one-block premise is refuted: no sixth piece is built, B
lands, and the patch-scale solve (D) goes to the owner as a redesign." The junction meets it,
and so do the two lines I set before round 2's rams: the hold by standing blocks returned, and
plugs over 13 cells still leave with the readings in. The 5 s gable stand does not count.

## 4. For the owner: three options

- **A. Main's law in the second build.** The player sees what the hosted runs show: a gable
  crossed in 3 of 6 starts, one hull stopped against a standing wall with its belts spinning,
  the junction entered 8.8 m and stuck in rubble; where mortar has cracked, rubble at rest
  scatters the bricks under it (78 of 139 off their beds, READ). Server: bound pass mean 0.45
  to 2.2 ms, worst 13.4 ms (MEASURED), over the 0.45 and 4.1 ms lines at the hall starts. Keeps
  the κ = 1 stand-in, line 619's term and two leaks (READ). Rounds: 0. Refuted by the owner's
  own drive, if a tank held against a standing wall is more than rare.
- **B. Parked round 1.** The hole improves: 6 bricks off their beds for 78, 6 pier bricks moved
  for 14, peak energy 19.2 J for 178.9 J (READ). The tank is no better: on a dev build it
  crossed 3 of 8 and stood in 4, one cell returning 1.07 MN for 27 ticks (READ). Server: mean
  219 to 346 µs, worst 2.34 ms on those runs (READ). Deletes the κ = 1 stand-in. Rounds: 1, and
  a first hosted run; it has never met the junction. Refuted if standing cells hold a hull
  longer than main's 1.09 s (gable) or 2.12 s (junction), or a pass exceeds 13.4 ms (MEASURED).
- **D. A patch priced together, as a redesign.** The player would see walls give as panels and
  rubble rest on cracked wall. Server: unknown, and its first risk; a solve for each pressed
  block (READ), about 17 M operations (DERIVED). Deletes the one-block ways if it holds.
  Rounds: 4 or more (READ), after a paper design. Refuted on paper, before any code, if the
  junction's blocks above do not price under the 503 kN a standing hull brings, or the hole's
  17 bricks do not split 4 freed and 13 held.

**Recommendation.** A now, D on paper, and B only after a hosted run of its own. The larger
share of stopped hulls is the tank on loose pieces, belts stopped at full throttle or spinning
at 1.4 m/s, on all three laws; it should be looked at before any wall law is built again.

**Not verified.** No run was made here. The rows show a block's way with least work left, not
its cheapest; the stand itself, with no work taken, carries the verdict. Reading 2 and round
2's third change are not separated. Round 2's suite was not seen. B has no hosted figures.
