# How building parts give way when pushed: one law

The game's buildings, game state only. A design. Steps 1 to 3 were built and are parked; section 10 says what is missing. It answers the three causes in `post-frame-2026-12-28.md` and takes over the spent-joint work of #514 (branch `park/spent-joints`).

**Reading the numbers.** MEASURED names its run or paper. DERIVED here means worked by hand from the baked constructions with today's strengths and energies, unless it says otherwise; the hand model gives 740,230 N where the game logged 740,489, and 663,479 where it logged 663,837. A tick is 1/32 s. "Clamp" is the friction and weight on a joint once its bond is gone.

## 1. What is wrong and why

1. A level push is offered every direction square to itself, and `bound.rs` takes the one of least force. A stand-in (κ = 1) lets the whole push turn. So a hull shoving a post level lifts the roof: up held 383,324 N, straight on 740,489 N (MEASURED, post-frame paper).
2. The account is one number of joules a piece, whatever the direction. Work done one way paid for another in 4 of 18 drives (MEASURED, same).
3. A block is priced with everything behind it, then all of that leaves together. The price is mostly friction times the length of the run, so either a slow hull stands still at a wall's end, or the whole run goes.
4. A joint with its work paid still held by its clamp for ever: two of 20 village drives ended with the tank held (MEASURED, before arm of #514's hosted runs).
5. #514 as built cures 4 by letting such a block go at once when it is pressed over its clamp. It frees both tanks, but houses keep 0.56 of themselves instead of 0.84, and halls 0.73 instead of 0.86 (MEASURED, medians of 20 and 15 drives). Cells that left: 825 to 5,065 in houses. Most of those presses last one step.
6. The support solve opens every joint over its strength in one tick, 47 at once in the far row, though the first would have relieved the rest (MEASURED, post-frame paper; #430).

The common fault: what leaves is not what was pushed, in the way it was pushed, by the work that was done on it.

## 2. The law

**A. A push works along itself.** For a body on a block P (the pressed cells, joined, with their member runs, as `Standing::blocks` finds them today), the directions `m` stay the ones `bounded::pushes` names: the body's travel, its lasting force, each contact's normal. A contact with normal `n` drives `m` with the share `max(0, n·m)`. No sideways, upward or slanting way is offered beside them. A nose that slopes upward has an upward normal, so it still lifts.

**B. What it needs.** The plug Q is P and all it closes on behind (`walk`, unchanged). The force is the strength, friction and weight on Q's boundary, as for today's straight way, less the bonds already spent. If Q ends on the ground, the way is shut: the block bears like the ground and no work is booked.

**C. What it costs.** Only P's own joints that open or slide are paid; joints pressed shut are not, since what stands behind is asked when the push reaches it. With `A` the area, `n` the normal, `C_j` the clamp of joint j along `m`:

- bonds: `B = Σ (1 − spent_j) · A · (G_I · max(0, n·m) + G_II · |n × m|)`
- rub: `R = Σ C_j · l_j`, `l_j` the slide along `m` that takes the joint's two faces off each other, from where they now are.

**D. The account.** Two values a joint: `spent`, the share of its bond that is paid (0 to 1), and `slid`, how far its faces have moved, a vector in the joint's plane. They replace the joules a piece. A broken bond is broken whichever way it was broken; a slide one way does not count toward another. Work pays bonds first, each open joint of P by the same share, then rub: `slid += work / ΣC_j` along `m`. A joint whose share reaches one is `cracked` in the state the support solve reads.

**E. One budget a direction.** Each contact point books on the direction of its own normal if that is open, else on the open direction it leans on most. The budget is `B + R`, the group's bound is the force of B, both through today's `reaction_bound` seam. A spent direction silences only its own points.

**F. A lasting push drags.** Let H be what the block returned in the tick beyond the momentum it stopped, over dt (`held`, from the #514 branch). If the bonds are paid and `H > C = ΣC_j`, the block slides `½ (H − C) dt² / M_P` that tick, from rest, `M_P` its own mass. That slide adds to `slid`. One hard step moves it millimetres; a tank leaning on it moves it off.

**G. Leaving.** P leaves when its bonds and rub are paid and it is pressed in that step with more than its clamp. P leaves alone. What stood behind stays, and is asked next tick if the push has reached it.

**H. Belts** use A to G through `give_left`, `crosses` and `reaction`, which stay.

**I. The order of a collapse.** In a tick, among the joint faces over their strength under the standing load, one opens only if no worse one shares a part with it (ties by index; the ground is not a part). The next tick solves again. Cracks paid by a blow stay as they are. So a joint relieved by a worse neighbour is asked again before it opens, and two far ends of a hall do not wait for each other.

## 3. The three drives, by hand

All DERIVED; the tank is 57 t. "Slows" is `min(force · dt, work / speed) / 57 t`.

**Low, across, tick 223 at 5.63 m/s.** Today: up, 2,104 J, 4,981 kg leave with the whole roof (MEASURED).

| Push | Force | Bonds + rub | Leaves | Slows |
|---|---|---|---|---|
| Level, the eight pieces | 740 kN | 2,356 + 1,782 = 4,138 J | the eight, 1,126 kg | 12.9 mm/s |
| The same eight, a nose sloping 60° up | 908 kN | 782 J | the eight, not the roof | 4.9 mm/s |
| Then plate a, if the turret meets it | 374 kN | 5,190 + 2,314 = 7,504 J | plate a, 111 kg | 23.9 mm/s |

With the eight gone the collapse settles in 3 solves: 480 kg of clay falls, the roof and both plates stand. If the turret takes plate a too, the roof comes down in 11 solves and 2,188 kg of row b still stands; today's order, everything at once, leaves nothing of row b. High frame, same line: level 894 kN, 4,435 J, 941 kg leave; one more joint opens, nothing falls.

**Low, down row b, tick 217.** Today the whole row leaves at once for 271,249 J, counted as paid though the contact returned 0.1 N s in that tick, or loose pieces lift plate and roof (MEASURED).

| Push, level at 5.4 to 5.5 m/s | Force | Bonds + rub | Leaves |
|---|---|---|---|
| Post b0 and one clay piece | 663 kN | 1,157 + 2,238 = 3,395 J | 310 kg |
| Each next post | 547 down to 83 kN | 1,433 to 1,659 J | 26 kg |
| Each next clay panel | 464 down to 116 kN | 1,982 to 3,150 J | 641 kg |

The row goes post by post. The roof stands until post b3 is out, then falls; row a stands whole, 5,707 of 5,707 kg. On line 0 loose pieces under plate b press up with 48.1 kN (MEASURED impulse 1,503.7 N s, over a tick) against its clamp of 10.7 to 13.4 kN, and its upward bonds are 376 to 470 J. So **plate b may still be lifted off its posts, honestly, by a wedge that pays for it.** It leaves alone, 111 kg. The roof then hangs from row a and falls in 9 solves; row a keeps posts and plate but loses its clay, 2,563 kg. This is the weakest of the three results.

**High, down row b, ticks 213 to 217.** Today the roof is loose at 214 to 216 (MEASURED).

| Push | Force | Bonds + rub | Leaves |
|---|---|---|---|
| 213, post b0 | 1,024 kN | 1,153 + 519 = 1,673 J | 42 kg |
| 214, two clay pieces | 1,079 kN | 15 + 7,418 = 7,434 J | 261 kg |
| 216, plate b and post b1 by a loose piece, level | 907 kN | 5,767 + 2,143 = 7,911 J | 153 kg, level, and only when pressed over 14.4 kN |

At 216 the pushes returned 0.0 N s (MEASURED), so nothing leaves then. Today's price there was 1,072 J, upward, with the roof. With posts b0, b1 and their clay gone, one joint opens and nothing falls. Eaten on, the roof falls at post b3 and row a stands whole, 7,828 kg.

## 4. Brick houses, heaps and loose pieces

| Case (house_1 and hall_1, ten walls) | Today | This law |
|---|---|---|
| Tank square through a wall | 127 to 611 kN, 3.2 to 11.7 kJ | the same numbers: the straight way already won |
| Hull against a wall's end | pressed cells turn out through the face: 422 to 936 kN, 1.0 to 6.4 kJ; in one wall the whole run, 199 kJ | straight along: 920 to 3,100 kN, 1.3 to 25 kJ, the touched block only |
| The same at a crawl, 250 kN of push | may stand still | a block every 1 to 11 ticks |
| Load from above on a wall stump | turns out sideways at 146 to 788 kN | nine of ten bear on the ground and hold |
| Breach 3.4 m wide in the east wall | 626 kg more falls | nothing more falls |
| East wall and half of north gone | 10,596 kg falls, 7,538 stands | 4,758 kg falls, 13,375 stands |

(DERIVED; the last two come from rule I.) **A half-broken house stands more often than today.**

**Loose pieces.** I replayed the logged presses of the 20 house and 15 hall drives (DERIVED from the MEASURED traces; the presses are held as logged, so this is a direction, not a forecast). Cells that leave:

| | As logged | #514's rule | This law |
|---|---|---|---|
| Houses | 768 | 960 | 434 |
| Hall | 1,750 | 2,528 | 769 |

Loose pieces are still answered and still press. They stop eating walls because one step's spike no longer frees a block and no run leaves with it.

**Heaps** of loose rubble are not touched: no loose piece is priced by this law.

**The tanks that were held** (DERIVED from the logged last push):

| Drive | Push | Clamp | Outcome |
|---|---|---|---|
| 16t_a, −1 mm | 228 kN | 103 kN | off in 21 ticks, 0.6 s |
| 16_c, +2 mm (free after 34 s today) | 134 kN | 73 kN | off in 53 ticks, 1.7 s |
| 16_b, −1 mm | 292 kN | 348 kN | **still held**: a 5.2 t pier with a house on it. Backing off and coming at 2.2 m/s pays its 141 kJ |

## 5. What goes and what comes

| File | Goes | Comes |
|---|---|---|
| `fracture/bound.rs` | `Way`, `SAME_SIDE`, `sides`, `least_side`, `shed`, `ways`, `taken`, the κ stand-in and its arguments, the choice of least force in `give_along` and `give_to_belt`, friction times plug depth: about 200 lines | the cost of P's own joints and `l_j`: about 70 |
| `breakage/bounded.rs` | work by piece in `settle`, least-work choice, the leaving of whole plugs | budget by direction, paying joints, the drag, leaving of P: about 90 |
| `breakage.rs` | `Live::work` | `spent` and `slid` by joint, their reset when joints rebuild: about 25 |
| `fracture/parts.rs` | opening every face at once | rule I: about 30 |
| `net/ram.rs`, `net/server_stats.rs` | the names of ways | the direction and the two parts of the cost |
| Tests | the sideways and least-way tests, about 370 lines; one of 177 rewritten | about 150: cost by hand, leaving alone, a spike does not free, a lasting push does, order of opening |

Net: the source stays about even, tests shrink by about 200 lines (estimates). #514 is not merged as it stands; `held` and its tests move here and its immediate slip is dropped. No flag and no old law beside the new one.

## 6. Order of building

| Step | Drive that would refute it |
|---|---|
| 1. Rule I alone, in `parts.rs`. Lands by itself; answers half of #430 | The three low frame drives down row b: refuted if row a still comes apart to the ground in one tick, or if a house or hall at rest loses a joint |
| 2. Rules A to E and G: one way, account by joint, P alone | Hall gable at 0, 1 and 2 mm **first**: an earlier law without sideways ways stood the hull still in 4 of 8 and 8 of 8 (MEASURED, `bound-statics-2026-12-17.md`). Refuted if more hulls stand still than on `main` run beside it |
| 3. Rule F, landed together with step 2 | The four village recipes of `held-by-a-wall-2026-12-28.md`, and a slow hull at a wall's end. Refuted if a hull with more push than the clamp stands over 3 s, or the houses are eaten as #514 ate them |
| 4. The 18 post-frame drives, with the ledger instrument | Refuted if a level push takes the roof up in the tick of contact, or any plate leaves upward without upward work of its own bonds. Watch line 0 low: how often is plate b wedged off? |
| 5. The 20 village and 15 hall drives, then five houses at once | Refuted if the worst tick passes today's 20.7 ms, or the mean 18.75 ms. Then the owner drives it |

If step 2 or 3 fails, do not add a way back in: the missing truth is then turning (section 9).

## 7. Numbers and their jobs

No new authored number. Strengths, energies and friction are the ones in the data.

| Number | Job |
|---|---|
| 45° behind (`BEHIND`) | Resolution, stays: which neighbours count as behind |
| One generation of blocks a step | Resolution: a push reaches what stands behind on the next tick |
| Drag from rest each tick | Resolution: keeps no speed for a block. For 16t_a it gives 21 ticks; tank and block moving as one give 23 (DERIVED) |
| One stage of a collapse a tick | StandIn, stays (#430): 3 to 13 stages in the cases above, up to 0.4 s |
| κ = 1, `SAME_SIDE`, friction × plug depth | gone |

## 8. Rejected

- **Turn the push by statics, κ from friction and lever.** Built before: the hull stood still, and the force was read at one depth while the work was billed at another. Pricing the run's friction was the fault.
- **Solve the pressed block with the support solver and open joints one by one.** The truest picture, but 53 to 138 solves in the worst blocks at about 1.5 ms each, and its peak force follows how a wall was cut (DERIVED).
- **An account by direction for each piece (a 3 × 3 tensor).** It cannot tell down from up, so a load on a wall would pay for lifting it.
- **#514 as built, slip at once over the clamp.** One-step spikes empty the houses (MEASURED, section 1).
- **Crushing brick under the push.** A cell crushes at 0.9 to 5 MN; the tank weighs 559 kN (DERIVED). Four more numbers for a case that hardly occurs.
- **Open only the single worst face of a structure each tick.** Keeps more: 7,303 kg of the low frame instead of 5,995 when row b vanishes at once. But it is a count limit: a hall twice as long would fall half as fast.
- **Open faces, worst first, until something comes loose.** 35 of 38 still open together (DERIVED).

## 9. What stays unknown

- **Tanks resting on stumps.** From above a stump now holds. The owner allows that, rarely. No drive has counted it; the replay shows 488 rows of a tank pressing into the ground in the houses #514 had broken. The most likely complaint.
- **Turning.** A wall pushed high should tip over its foot. Neither today's law nor this one has it; here the block slides instead.
- **Posts never snap** (#453): they pull out of their pegs whole.
- **A dragged block is not drawn moving**: it stands, then comes loose from its old place.
- **A piece touching plate and post presses them as one block**, so one shove can take both.
- **Tick cost is untested.** A direction prices one way instead of up to 14 (MEASURED ledger), but broken houses stand longer and a collapse takes more solves.
- **An opened resting joint never shuts again** (#575): not touched by the rules above, and it stopped the building. Section 10.
- Everything in sections 3 and 4 that is DERIVED is a hand calculation with loads shared by column height, not the game's own solve.

## 10. Resting joints: the missing piece (#575)

Steps 1 to 3 were built and stopped here (`park/push-law`, `park/push-law-try`). This section is a design; nothing in it is built.

**What went wrong.** A block that a push has paid for but not freed stands on dry joints, which walls did not have before. The support solve opens a dry joint that lifts, tips or slides, and never shuts it again. MEASURED, 8 gable rams of the hall an arm (runs 52277626738 and 52286454569):

| | main | the law, steps 1 to 3 | the same, paid joints hidden from the support solve |
|---|---|---|---|
| Hall left in place, median | 0.877 | 0.718 | 0.881 |
| Roof down | 0 of 8 | 7 of 8 | 0 of 8 |
| Mean tick | 3.9 ms | 7.9 ms | 3.8 ms |

A second drive of the middle arm counted what opens (run 52294634578, roof down in 6 of 8). 1,934 joints parted, broken bonds included, and **none under a blow**: the blow of #575 is not the cause here. But 641 of them, 33 %, are pressed shut by the very field the tick settled on.

**Why: the contact is solved half way.** `settle_contacts` solves, opens every face that pulls or tips in that field, all at once, and solves again until none is left. Nothing may shut, so the end depends on the way there. A separate port of the hall at the scale of its pieces was run on 46 recorded ticks (DERIVED; it takes a joint for bonded unless the trace shows it dry):

| Rule | Shut, of the 286 faces the game opened | Open though pressed, of all open | Passes: median, 9 in 10, most |
|---|---|---|---|
| One way, all at once (the game's rule) | 145 | 561 of 1,450 | 6, 11, 16 |
| One way, worst first | 158 | 341 of 1,274 | 20, 52, 249 |
| Both ways, no friction | 166 | 31 of 1,168 | 6, 19, 300 |
| Both ways, friction in rounds | 191 | 31 of 1,092 | 30, 141, 2,410 |

The two one-way orders end differently in 32 of the 46 ticks. Main is hardly touched: its support solve opens 0 to 5 joints in a drive through the long wall. There the push itself carries the roof off (section 1, causes 1 and 3).

**The missing truth.** A dry joint has no bond to lose, only pressing and friction. "Open" is what this tick's load makes of it, not something it remembers. Parts that stand do not move in this game, so no gap between them needs remembering until one leaves.

**The law**

- **Bearing.** A dry joint presses or is open, never both: `N ≥ 0`, `g ≥ 0`, `N · g = 0`, with `N` its force (N) and `g` the gap in the solved field (m). Friction holds up to `μN`. A solve opens the faces that pull and shuts those that would overlap, until neither is left. The last tick's answer is its first guess, no more.
- **Parting.** A joint is separated when a part leaves. Nothing else separates it.
- **A blow pays as a push does.** An impulse `J` (N s) on a plug of mass `M` (kg) brings at most `½J²/M` (J). It pays bonds, then rub, through `spent` and `slid` (rules C and D). What is left is speed. Above the landing law's rest speed (0.15 m/s) the part leaves; below it, the part stays and its joints bear. Thrown up at that speed, it is back in its seat after 31 ms, one tick (DERIVED).

**Can a face open and shut for ever?** Yes. Without friction there is one answer, the lowest energy, and a known guard finds it: change all wrong faces at once while their number falls, else only the first by index (Murty; Júdice and Pires 1994). Friction takes that proof away: with slips that only advance, 4 of the first 5 ticks tried still circled after 400 passes. The known way is rounds: hold each face's friction limit, solve that, renew the limits from the new pressing. It is proven only for small friction. In the port it ended in 42 of 46 ticks, after 3 rounds in the median.

**What goes.** "Separation is permanent" between standing parts; the slips kept as state (`Assessment::slipping`); the blow's column in the contact verdict; separation records where nothing leaves. No authored number is added.

**What a burst can still throw.** Any loose part it lifts at 0.15 m/s: 0.75 N s for a 5 kg tile. Level, a dry wall block must slide 0.25 m: 655 N s for 367 kg with nothing on top. An 88 mm AP round's 202 N s moves it 2.4 cm; `slid` keeps that, so the eleventh round pushes it out (DERIVED, friction 0.65).

**By hand: the roof in the 8 gable rams.** The two inner walls carry the ridge over breaches 2.3 to 5.2 m wide (DERIVED, on the third arm's breaches).

| Wall over the breach | Inner north | Inner south | Verdict |
|---|---|---|---|
| Keeps its bonds: stress over tensile strength | 0.13 to 0.38 | 0.09 to 0.26 | stands |
| All dry: piers against tipping, margin | 2.0 to 5.8 | 1.8 to 9.9 | stands |
| All dry: friction over thrust, top course | 0.50 to 1.04 | 0.60 to 1.27 | slides in 7 of 8 |

So the piers should stand, yet half of the dry openings before the roof goes are in them (775 of 1,541, MEASURED). **The roof is not proven.** It stands if the wall over the breach keeps most of its bonds, and how much of that wall is dry was not measured.

**By hand: the board wall's 12 rests** (DERIVED). An 88 mm AP round at a board brings 0.44 J to 270 kg, 0.06 m/s: no rest opens, and the post feet keep 570 N instead of 2,648 N. At a post it brings 76 J to the whole wall, against 282 J for five feet: the wall stays, though the struck post, which alone could take 1.9 kJ, may lose its foot.

**The tick.** A pass costs the game about 0.6 ms (MEASURED, a loose fit). A solving tick takes 1 pass on main and 2 in the middle arm (medians). In the port, friction rounds take five to seven times the passes of the one-way rule. With the walls standing about 41 ticks a drive solve, not 262, so the mean would be about 4.3 ms against 7.9. But a heavy tick could take 50 passes, 30 ms, which is the whole tick (ESTIMATE, `perf` build, not the game's host). Cost is what could sink this; the first guess is meant to cut it, untested.

**When it would be wrong**

- The gable rams still drop the roof. Then rule D leaves too much dry, and the unfinished solve is not the cause.
- The rounds do not end, or the same load gives two answers.
- A wall shoved 2 cm out of line still bears on its whole face. If that shows, the face that bears is the overlap `slid` leaves.
- The wrong mass is taken for a blow: the struck post alone or the whole wall is 1.9 kJ against 76 J.

**What the owner would see, and is it worth landing?** MEASURED, main against the law as built (`release` build, runs 52286596538 and 52286616095):

| | main | steps 1 to 3 |
|---|---|---|
| Long wall of the hall: half the roof or more lost | 2 of 5 | 0 of 5 |
| Gable of the hall: the same | 0 of 5 | 5 of 5 |
| Village houses: tanks held to the end of the 45 s | 3 of 20 | 0 of 20 |
| Village houses: half the roof or more lost | 0 of 20 | 6 of 20 |
| Village houses: worst tick of all drives | 14.5 ms | 82.4 ms |

Through the hall's long wall, the roof stays on, where today it is sometimes torn off. A tank that comes to rest against a wall works its way through in a second or two (DERIVED, section 4), where today it can stand there for good. Both can be seen, so the law is worth landing, but only with this section solved: as built it drops more roofs than it saves. Rule I alone gives neither: 3 of 19 tanks held, and 3 of 5 long-wall drives lose half the roof. Not measured: a slow hull against a wall's end, tanks resting on stumps, the ticks of five houses at once.

## 11. The law without section 10: tried, and judged by the wrong bar

The middle arm of section 10 (paid joints go on bearing in the support solve) was made clean and driven against main (`park/push-law-paid-bears`, on ba26127ed). MEASURED, hosted `release` builds, every drive twice.

**The bar was wrong.** It asked for no more fallen roofs than main, group by group, and by that the arm failed: at the junction 8 of 10 drives lose half the roof, on main 4 of 10. The owner asked what a lost roof says at all: "is a loss of half the roof a measrure of success or failure? doesn't it collapse as expected? what even is the expectation?" Main is a reference, never a target. What tells the two apart is why a roof goes:

| Hall, 30 drives an arm | Main | The law |
|---|---|---|
| Half the roof or more goes | 9 | 10 |
| of these because its support gave way | 4 | 10 |
| of these shoved off in one piece by the tank | 5 | 0 |

**The expectation,** for any building:

- What has lost its support comes down, within a second or two.
- What still has support stays.
- Nothing leaves that was not touched and has not lost its support.
- A tank gets through, or stalls against a load that is greater than its push.

A count of roofs, tanks or tons is an observation under these, never a bar.

**Judged by that list, neither version is right.** Fourteen of the fallen roofs (ten under the law, four on main) were put back by script on the walls as they stood just before the fall, in one solve over every block and joint, own weight only (DERIVED from the recordings). None had to fall for want of wall: in seven the walls could have carried the whole roof whichever way overloaded joints are treated, in seven the two ways of treating them disagree.

1. **Under the law a push takes the roof's feet.** The plate on top of a side wall is one 16 m piece of timber that cannot break. The tank touches the wall, the whole plate leaves with 0 to 11 wall blocks, and it lifts 9 to 17 rafters within two ticks in 7 of 10 drives (MEASURED). In the worst it would have to bear at least 187 kNm and can bear 43; by hand it should snap about 1.8 m to either side of the push (DERIVED). And a rafter leaves once its nails' work is paid and a small force presses it, though the law itself reckons far more to lift it with what it carries. That breaks "nothing leaves that was not touched".
2. **On main the solver takes it.** In the three gable drives nothing had been pushed off; about 1,500 joints opened in 7 to 8 ticks over nearly whole walls.
3. **The long ticks are ours.** 862 of 873 ms and 162 of 181 ms went into crumble on landing, each time one tick after a bare sheet of 160 roof-board blocks touched the ground (MEASURED). Likely repeated solving; its rounds are not recorded.
4. One tank of 40 village drives stands at the end, pushing 238 kN against 1,391 kN: a fair stall. On main none does.

**So the law stays parked.** What is missing is a truth about timber, not a term of this law: a long piece snaps when asked for more than it bears, and a push takes only the length its bending can drag. That is the third missing piece, and it goes into the one design for all breaking.

The worst ticks are otherwise alike: five houses at once 26.4 ms against main's 28.1, the hall 34.7 against 28.9.

**The neighbours.** Resting joints (#575), the weight of resting pieces (#413) and real holes (#602) change the same thing, what holds a wall up. They are read against this law and each other on paper before any of them is built.
