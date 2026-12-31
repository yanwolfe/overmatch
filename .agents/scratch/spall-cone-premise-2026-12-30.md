# What throws a spall cone? The premise (#617)

The game's damage model, game state only; code on main at 024fe1264. **M** = MEASURED in a replay
of the walk on the shipped sim meshes (`p617_*.js`, session scratchpad; 4,000 aims at each tank's
silhouette, written Tiger / T-34-85; geometry only, no round stops), **D** = DERIVED, **A** =
ASSUMED. A cone throws 32 directions (`spall_cone.ron`; the design doc's 64 is stale).

## 1. Base truths

- **A line is the only fact.** On one line faces pair by identity: its bodies, where each ends,
  which volumes end there and what lies beyond (softer matter in contact, or air) are exact. A hair
  of overlap at a seam adds a substance to the body's list, main's key, yet changes no exit's
  volumes (D, `body_exits`); dropping every layer under 10 µm changed them in 7 of 8,000 aims (M).
- **The round is its 13 lines.** "A body exit of the disc" is a sum we make, not a thing. One sum
  serves three readers today (seam, fuze, cone); each mend broke it for another.
- **A face** is where a line passes from a body into air. Into softer matter in contact nothing
  flies: the debris is in what the line enters. Main casts 32 directions to find that out, from a
  point outside that matter for 652 of 1,011 / 678 of 1,053 such cones (M).
- **The fuze** feels all 13 lines: each line's own body, never a body of the disc.
- **A player perceives** (a) burst or none: 7,490 HP emitted against a reference cone's 396.5 (D,
  design doc); (b) a box in contact taking a whole cone or none; (c) a cone into air, where moving
  the origin a disc radius changes a crew-sized face's dose by 8.5 to 27.6 HP rms of 41 to 340 HP
  (M, 2 m to 0.5 m) and 32 directions' own sampling error is 8.8 to 10.7 (M); (d) eight pictured
  fields, one point each. Which lines share a cone is below perception, unless the cone starts where
  no line left or a share leaves from the wrong wall.

Grouping should move no HP. It gives the picture a point and the casts a budget: resolution, like
N. It must never state what no line states.

## 2. Three ways

**A. Hand-over at the seam** (least change; the attempt's first commit without its hair rule).
Main's groups, two edits: the key reads the rear layer's substance, not every substance the body
crossed; a step's cone is not cast, each member's share goes to the first box that member enters.

**B. Every line throws** (no grouping). Step as A. An exit into air throws 3 directions, the line's
own strata of a 39-stratum cone, from its own point. Fuze as C.

**C. Lines are facts; a cone is a sum over equal lines.** *Step:* as A. *Fuze:* at each line's body
exit, plate met is the disc mean of the thickest body each line has left so far in the crossing; the
first exit to reach the threshold arms, each later one restarts the delay. *Cone into air:* an exit
has three identities: the volumes that end there, air beyond, and how many more times that line
leaves the same volumes in the crossing. Lines equal in all three sum into one cone, thrown from the
exit of the set's central line (nearest the set's mean on the disc, ties to the lower index: a
function of the set alone), leaving that line's volumes, about the members' mean normal.

| | A | B | C |
|---|---|---|---|
| deletes | substance list in the key, cast at a step | `BodyExit`, groups, mean origin | `BodyExit`, front ordinals, mean origin, plate met per group |
| adds | `Beyond`, uncast rays | strata by line; a fold in record, wire, camera | `Beyond`, uncast rays, `FuzeExit`, central line |
| casts a shot, mean / p99 / max (M; main 128 / 480 / 896, 157 / 480 / 672) | 115 / 416 / 896, 143 / 416 / 576 | 87 / 231 / 486, 96 / 225 / 369 | 126 / 480 / 928, 154 / 448 / 576 |
| bound a line exit | 32 | 3 | 32 |
| camera | today's; an origin can lie in a bore | 29 / 32 line cones a shot (M) for 8 slots | today's, 3.9 / 4.8 cones a shot (M; main 3.7 / 4.6), each on a face; a step shows only where it doses a box |
| seam | uncast | exact | exact |
| stepped rear | one cone at the mean, on neither step | each line its step | one cone, on the central line's step |
| bored barrel | origin off every face, 241 of 241 aims (M) | exact | near-wall cone and for-good cone |
| two wheels; two arms | one group over both; arms by front ordinal | exact | a cone a wheel; arms counted from the last |
| plates side by side | two substances: two halves, neither arms | whole face | two cones; fuze reads the whole face |
| plate over two boxes | each member's box | each line's box | each line's box |
| spaced pair, 5 cm | two exits, never summed | same | same |
| grazing line | joins by front ordinal: the wrong wall | its own | joins what it leaves for good |
| last bit | may put a line out of its group: 1/13 leaves the fuze | compares nothing across lines | may give a line its own cone; fuze unmoved |

Main joins come-back exits with for-good ones in 2,542 of 14,991 / 3,086 of 18,596 cones into air
(M; A 2,480 / 3,025) and throws 131 / 175 from inside a body it does not leave (M; A 136 / 180):
every direction ends at its origin (D, `first_solid`), so the cone is gone or lands whole in one
box. C: none of the second; of the first the replay found none only because it asked with C's own
count (corrected below, "The count names no wall"). At 10 to 12.5 µs a direction (M, Mac, `spall_cone.ron`)
main's mean shot casts 1.3 to 2.0 ms, its worst 9 to 11 ms of a 31.25 ms tick (D): A saves a tenth,
C nothing, B a third. The share of the host's 2.3 to 4.3 ms is unmeasured.

## 3. Choice: C

**Numbers.** HP hangs on the fuze, the seam and the lost or misplaced share; none needs a body of
the disc. C's reading arms 19 / 68 aims that main does not, and a crossing earlier in 64 / 113,
never later or fewer (M; D: a main group holds at most one body a line): half are volumes side by
side, half one volume in pieces (T-34 turret ring beside the hull side: 67.2, main's best group
28.1). The attempt armed 9 Tiger aims that no line's single body supports (M). B's exactness into
air is below perception and costs record, wire and camera a fold; its gain is a third of the casts.

**Lines (A; three landings, in this order).** Step: `walk::Beyond` +18, `field_ends_at_its_origin`
+27, `throw_spall_cone` +8, `picture.rs` −6. Fuze: `FuzeExit` +10, `spall_sources` +20,
`resolve::Bite` +14, `advance_fuze` ±6, `SpallSource` −8. Cone: `BodyExit` −17, `body_exits` −25
+18, `spall_sources` −60 +55, `exit_coverage` −6 (unread). About +50 net outside tests.

**Tests.** (1) Seam: lines the 16 smallest steps apart; every direction ends at the origin and the
box beyond takes the cone. Mutant: cast it. (2) A tube with one line through the wall only: each
origin is bit-equal to a member's exit, no cone holds two exits of one line, that line's share
leaves with the far cone. Mutants: the mean point; counting from the front. (3) Fuze: two plates
tiling the face arm as one would; two arms on one line never add. Mutants: a mean per group; a sum
on a line. (4) The camera's mirror test, its near-plane exclusion gone.

**Recorded shots.** All re-record: origins move from a mean to a line's exit (bits on a flat plate,
centimetres on a stepped one). s6 loses its step cone (2 lines into rubber, no box; M). s10 keeps
two cones, dealt anew: 10 near-wall exits with 3 for-good ones, then 10; now 10, then 13 (M). A
burst behind one flat plate stays where it is, however oblique: every line's progress counts from
its own hand-off, so all leave it together (corrected with the landing; the paper first read the
exits by their place along the axis). s15 on s6's line reads 33.4 of 35 at the wheels (M; main 17.9,
the attempt 35.2), too near to hold a verdict: it takes the attempt's line, 25.0 and 25.0 (M).

**Wrong if.** (1) The fuze blends bodies met by different lines in one crossing, never two on one
line: bursts behind thin parts side by side that read wrong in play would say a body of the disc
exists. (2) A hit must cost a third less: B. (3) An eye wants a gash along a plate as more than one
cone: the farthest member lies 0.65 / 0.51 m from the origin at p99 (M; median 54 / 58 mm), as in
main. (4) The replay stops no round: the first landing's recorded shots are the check.

## 4. The attempt (4715b630b)

Keep: from 51d250fe6 `walk::Beyond`, `field_ends_at_its_origin` and its use in `throw_spall_cone`,
the test `every_fragment_at_a_seam_starts_in_the_body_beyond`, the mirror test's lost exclusion;
from 3a267082a the deletion of `exit_coverage`; from 4715b630b s15's line. Throw away:
`Layer::sliver` and `hair` (a line's identities need no tolerance), the substance-and-ordinal key,
`one_face`, `along_face`, `clusters` over exits, `BodyExit::cones`, the body-whole plate met,
`associated`, and their walk tests, records and doc text.

Owner's to decide: nothing before landing; the fuze's wider reading is a law change to judge in play.

## Decided by the orchestrator, the same day

C, in its three landings on one lane from main, handed over together: three commits, the recorded shots made
again once, at the end, and compared once after the first commit (paper, "Wrong if" 4). The fuze's wider reading
goes in and is named in the hand-over with the aims it moves, not asked beforehand. If a reader finds a fault in the
premise itself again, it stops there and goes to the owner; it is not mended a fourth time.

## Correction, the same day: the count names no wall

Section 2's "how many more times that line leaves the same volumes" is a count on the line. Counted from the last,
it is right for a line that misses the near wall and wrong for one that misses the far wall. The counterexample is
test (2)'s tube turned round: lines 0 to 6 leave both walls, lines 7 to 11 the near one alone, line 12 is steel all
the way. The near-wall exits of lines 7 to 11 have count 0, as every far-wall exit has, so all 13 make one cone, and
five shares leave from the far wall, 0.19 m past the only wall those lines met. Where the central line is one of the
five, the far wall's loss leaves from the near wall.

MEASURED by the reader of the built commit (4,000 aims a tank on the paper's replay, the round stopped at about 160
reference-mm; a share counts where a wall more than 5 cm nearer was there to be thrown from; stepped blocks count as
walls, so approximate):

| | Tiger | T-34-85 |
|---|---|---|
| cones into air holding another wall's share | 503 of 11,642 (4.3 %) | 1,385 of 16,876 (8.2 %) |
| of the reference-mm met by the lines thrown | 1.1 % | 2.2 % |
| distance off, median / p90 | 133 / 302 mm | 128 / 251 mm |
| cones, counted from the front instead | 794 | 1,626 |
| cones, by the key the game holds (hardest substance left, what is entered, front count) | 808 of 10,444 (7.7 %) | 1,647 of 15,637 (10.5 %) |
| cones, by a window in time instead | 507 | 1,048 |

The step and the fuze do not rest on the count and landed without the cone. The built cone is kept as
`park/cone-lines-by-wall`: evidence, not a base. Decided by the orchestrator: B with its two jobs parted. Every line
throws its own share from its own exit; no rule names a wall for the damage.

## Way B, with its two jobs parted

One page before any code. **M** here: the same replay, 4,000 aims a tank, an 88 mm AP at the muzzle stopped at 160
reference-mm (`ways_b.js`, `dose_b.js`), Tiger / T-34-85. "Today" is the key the game holds.

**The law.** A line that leaves a body into air throws its own share from its own exit, about its own face's normal
and the flight. A line that steps into a body hands its share to the box it enters. Nothing is summed for the damage.

**The case that breaks B as section 2 has it**, found before the build. Three directions a line are too few where few
lines carry much: along a barrel, a wheel's web, a plate met edge-on. 6.0 / 8.5 % of the debris HP leaves in cones of
three lines or fewer, and one direction then carries up to 48 / 77 HP, more than a 30 HP crew station's pool: it is
missed or emptied by one. *Cure:* directions follow the energy, not the line: each carries at most 12.5 HP, today's
mean on the reference cone (`Resolution`, in HP, the unit a player sees), and every exit throws at least one. A round
has only its own energy to lose, 447 HP of debris for this one, so it casts at most 36 directions and one an exit,
whatever it crosses. Each direction of an exit carries the same HP, aimed by the field law's own shares at the next point of one
even sequence that runs through the shot.

| | today, 32 a cone | 3 a line | by energy |
|---|---|---|---|
| directions a shot, max (M) | 608 / 576 | 255 / 264 | 94 / 91 |
| p99 | 320 / 384 | 189 / 195 | 65 / 76 |
| mean | 84 / 125 | 56 / 77 | 32 / 39 |
| most HP on one direction (M) | 14 on average over a cone, 1.7 times that on its axis | 48 / 77 | 12.5 |
| error of a crew-sized ball's dose, HP rms, 0.5 m behind | 28 / 35 | 10 / 10 | 13 / 11 |
| the same 1 m, 2 m behind | 19 / 20, 8 / 8 | 10 / 8, 7 / 6 | 12 / 10, 8 / 7 |

(The last two rows: M over 1,500 aims, nothing between, against 600 directions a line.)

**Cost (#636).** A cone takes about 1.2 ms on the slower hosted machine (fitted over 9,370 hits, R² 0.68), so the hits
along the running gear, 25 to 32 ms with 21 to 33 cones, come to about 5 ms (D), if a throw's list of candidates is
gathered once a crossing: it reads the tank's box, not the origin (`FieldReach::of_box`); in the open the region grows
to hold all exits. The other slow kind, the grille's 50 ms with one cone and one burst, B does not touch.

**Record and wire.** Lines that leave into air, a shot: mean 18.5 / 25.8, p99 63 / 65, max 85 / 88 (M). An exit is
its line, its place on that line, its face's normal (from the few the shot met), its substance and its HP: 9 B. A
dosed box adds which exit reached it first and how far on, 3 B. No direction goes on the wire: the picture reads its
reaches from the tank's hard bodies already.

| bytes for the cones, without hits (M × D) | today, 107 a cone | B |
|---|---|---|
| mean | 279 / 418 | 167 / 232 |
| p99 | 1,070 / 1,284 | 567 / 585 |
| max | 2,033 / 1,926 | 765 / 792 |

So the wire shrinks, and more with hits: today each is 3 B and its dose 4. The server never folds.

**The picture's fold is the client's alone**, from what it receives: the two nearest groups of exits join until none lie
within a calibre of each other, then until eight are left; each is drawn from the member nearest its middle. Fields:
mean 2.5 / 3.6, more than eight before the last step in about 1 of 100. A wrong join costs a picture, never a dose.

**What a player sees.** Fewer cones that start behind the wall that threw them: 5 / 8 % of the HP is drawn more than
5 cm along the line from where it left, today 20 / 31 % (M); 99 % within 8 cm, today 30. Nothing is left undrawn for want
of a slot. A box near a plate takes a dose closer to what the law says, so doses move everywhere.

**What goes.** `BodyExit` and its members, the key, the front count, the mean point, normal and greatest ratio of a set;
the ball law's 32 strata and their weights; for cones, the wire's reaches, dose palette and hits; `dosing_reach`,
"the record wins", the ranking of the strongest eight. The burst keeps its 64 directions as they are: its pieces ride them.

**Other cases tried on paper.** *A finger's width out and in again:* 4 % of the HP leaves within 2 cm of matter on its own
line; it ends there, as today, for one direction an exit. *A bolt hole:* the line in it leaves nothing, the others do
not notice. *A stepped block:* each line from its own step. *A shoe in front of the side:* 13 exits, about 13 directions
that end on the side. *A line grazing a wheel:* its own normal, its own small share.

**Wrong if.** (1) Light exits' single directions bunch: hold a box's dose against a fine cast, by HP, on the built law.
(2) A cost sits in the throw and not in its directions: the first commit prices it on the two hosted machines. (3) An
eye misses the wide cone of a whole plate in the folded picture.

**Accepted by the orchestrator, the same day**, as the law of the cone, with four notes for the build:

1. The bound on a direction's HP has one reason: no single direction may empty the pool it meets, and well under half of
   the pool keeps one more or less from deciding the outcome. It is read from the smallest pool, never typed in. The
   data (M): machine-gun barrels 4 HP, stowed shells 10 (`shell_hp`), smoke launchers 11 to 14, crew stations 30
   (`crew_hp`). *Accepted:* half the smaller of the two class pools in `box_classes.ron`, so 5 HP today. A shell counts:
   emptied, it may go off and the tank is lost. The 4 HP barrels stay outside: bound by them, a shot would cast some 250
   directions, more than today, and one fragment putting a machine gun out of action reads right; said where the number is made.
2. Light exits' single directions are held against a fine cast, by HP, on the built law, before the hand-over.
3. Eight is a limit of the drawing. No dose, record or wire knows that number.
4. One commit prices the throw on both hosted machines before the fold is written. If the throw itself is the cost, stop.

| a direction carries at most (M) | 12.5 HP | 7 HP | 5 HP | today |
|---|---|---|---|---|
| directions a shot, mean | 32 / 39 | 49 / 55 | 64 / 71 | 84 / 125 |
| p99 | 65 / 76 | 85 / 93 | 106 / 115 | 320 / 384 |
| max | 94 / 91 | 108 / 111 | 121 / 129 | 608 / 576 |
| error of a crew-sized ball's dose, HP rms, 0.5 m | 13 / 11 | 9 / 8 | 7 / 7 | 28 / 35 |
| 1 m, 2 m | 12 / 10, 8 / 7 | 8 / 7, 6 / 5 | 6 / 6, 5 / 4 | 19 / 20, 8 / 8 |

## As built, 2026-12-30 and 31

The law is way B as accepted, at 2.5 HP a direction instead of 5 (below). MEASURED: the game's own march on a hosted machine,
one round every 0.1 m over both tanks from three sides, both rounds, 10,413 hits; the old law's numbers are from an earlier
run over the same hits on the same kind of machine.

**Three things differ from the page above.**

- A dosed box records *when* the first debris reached it, not which exit and how far: the picture needs only the moment.
- The picture folds until as many groups are left as it draws beside a burst's field: seven with one, eight without.
- An exit is 10 to 11 B on the wire, not 9 (MEASURED on the recorded shots: 632 B for 59 exits, the most of them): its
  energy goes as it is, and its place is told from the exit before it. The most a hit threw, 139, come to 1.5 KB (DERIVED).

**Price** (mean / p99 / worst; one timing a hit, EPYC 9V74).

| | directions a shot | ms a hit |
|---|---|---|
| all, new | 86 / 182 / 215 | 3.42 / 14.0 / 40.1 |
| all, old | 94 / 416 / 896 | 3.55 / 17.6 / 37.9 |
| running gear, new | 98 / 197 / 215 | 4.48 / 15.5 / 19.2 |
| running gear, old | 156 / 576 / 768 | 5.19 / 21.4 / 27.3 |

Over one step of 31 ms: 2 hits under either law, both the Tiger's engine-deck grille, which the law does not touch (#636).
At 5 HP a direction the law was timed beside the old one on two more machines and was cheaper on both (3.88 against 4.49 ms
on the EPYC 7763, 2.26 against 2.48 on the 9V45); at 2.5 on those it was not.

**The step: 2.5 HP a direction**, a quarter of the smallest class pool, chosen by the orchestrator. Crew stations against a
cast of 0.125 HP a direction:

| HP a direction | rms, no burst | rms, burst | missed of 1 HP or more, no burst | median error, no burst | ms a hit |
|---|---|---|---|---|---|
| 5 | 3.6 | 4.8 | 55 of 356 | 1.7 | 3.10 |
| 3.3 | 3.0 | 3.9 | 38 of 358 | 1.4 | 3.25 |
| **2.5** | **2.5** | **3.4** | **33 of 357** | **1.2** | **3.42** |
| 1.25 | 1.5 | 2.3 | 11 of 356 | 0.7 | 4.10 |
| old law | 3.2 | 9.3 | 29 of 365 | 0.9 | 3.55 |

So a crew station is dosed less coarsely than before by rms. Where nothing bursts it still misses four doses more and its
median error is 0.3 HP larger.

**Wrong if (1), light exits bunch: they do not.** The rms above, and for parts that are neither crew nor stowed shells 3.3 HP
with a burst (old 13.2) and 1.4 without (8.0). Sums are unbiased. Stowed shells: 15,501 emptied in all where the fine cast
empties 15,317, 1.2 % too many; the old law was 8.6 % over.

**A fault found by the reader, after the first measuring.** The march decides every wall of a tank before it plays the
first, and each wall began the sequence of directions again, so light exits of different walls threw the same way. Each
crossing now hands its count to the next (`Playback::thrown`), and
`a_shots_debris_takes_one_sequence_through_every_wall` fails without it. Every number here is from after the mend, but the
timings on the two further machines: the number of directions is the same (DERIVED).

**What moved.** 52 % of the hits change some dose by half an HP or more. Of the crew stations put out of action, 137 are new
and 152 no longer (5,984 in all, 5,999 before); of the stowed shells emptied, 643 are new and 1,783 no longer (15,501, 16,641
before). The bursts are the same 6,857 and none moved.

**The picture does not know the step.** It draws the exits, and all seventeen recorded shots have the same exits at 5 and at
2.5 HP (MEASURED); what differs is which boxes light and by how much.

**A longer first corridor (#627)** was priced on this law and turned down: 16 m puts 129 instead of 3 hits over a step. It
moved a dose in 7 of 10,413 hits and no crew station's outcome, measured before the mend and not again.

## What is left

- **#636, the engine-deck grille:** up to 50 ms for one hit, with one cone and one burst. Nobody has profiled it by part:
  the search for faces, the crossing, the debris, the burst.
- **#630, flight and plate together:** wants a paper first. Drag from the flight nose with its own measured curve, the plate
  law from fired series, both rounds and the Pzgr. 40 checked against printed tables. Every range changes, so it goes to
  the owner before a build.

**Traps for whoever goes on**

- A direction's HP bound is read from `box_classes.ron`; a smaller class pool there makes every hit dearer.
- The bound does not know the pools a tank file authors. The smallest today, a machine gun's barrel of 4 HP, is above a
  direction's 2.5; a smaller one could be emptied by one direction.
- The sequence runs through the shot, not the exit. Started again at each exit or each wall, light exits all throw the same
  way.
- A step into a body in contact is a dose and no exit: a reader of the record who counts exits does not see it.
- The number of pictured fields is the shader's. A rule that reads it in the damage, the record or the wire is a fault.
- The directions take their roots, sines and cosines from `libm`: the standard library's differ in the last bits from
  one machine to another.
