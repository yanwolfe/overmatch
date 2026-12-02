# Landing-bearing counts, 2026-12-02

Subject: the game's building-destruction model, game state only (building chunks, bonded joints,
loose groups that land and crumble, tanks that push through walls). This note counts and reports.
It changes no shipped behaviour, its instrumentation branch never merges, and it proposes no
remedy.

It runs step 0 of `.agents/scratch/landing-bearing-design-2026-12-02.md` ("the design"): counts
C1 to C4 with the design's go lines, the review's additions a to e, and, first, the coordinator's
question of where the small pieces come from when a tank brings a wall down. Branch
`lane/agent-a313f95b8f99523b3`, from the measurement lane's tip `c8ba32753`. Every number is
labelled MEASURED (drive, tick) or DERIVED (inputs, derivation). "Today" is the shipped law as the
drive ran it. Where the coordinator's corrections contradict the design, this note follows the
coordinator and says so.

## The answer

| Count | Go line (copied from the design) | Result | Verdict |
|---|---|---|---|
| C1, line 1 | "**A function of state.** At house_0025's first tick where the two drives' landings differ, the seat reads the same cracked set in both. Required at every slope." | Born+2 (ticks 424 / 437): different sets at every slope, first-pass 1025 / 1703 at 0.6 MPa/m, 1235 / 1724 at 4.68, 1335 / 1740 touching only (MEASURED) | fails |
| C1, line 2 | "**The cause is removed.** With every joint whole, each resting shell of the diagnosis's Table 2 reads a median first-pass count no larger than 25 or twice its uniform-bearing count, whichever is larger, at every slope the map's soils span (0.6–19 MPa/m, section 3.7)." | At 4.68 MPa/m: house_0004 168, house_0005 378 and 398, house_0025 731, house_0072 1156, against 25, 40, 25, 25 (MEASURED) | fails at 4.68 |
| C1, line 3 | "**A toppling wall still breaks up.** Replayed at house_0005's wall's landing ticks, the seat's first-pass cracks are at least a third of today's." | Summed over the 42 landing ticks: 2106–3703 against 3947 today; at the breakup tick 430–455 against 447 (MEASURED) | holds |
| C1 | "No-go: line 1 fails (then the split between sides matters and unknown 9.3 is measured first), or line 2 fails at the shipped base ground's own slope (4.68 MPa/m)." | Both conditions met | **no-go** |
| C3 | "Go line: the supported reading separates no joint that the seat's field presses, on either state. Expected: no more than the zero-spin replay's count (0, MEASURED) plus joints listed by cause where the weight's own field opens them. A count near today's 319–366 is a no-go and means the presses do not reach the interfaces, a defect to find before building." | At 4.68 MPa/m, as released: 442–518 joints fail (today 319–366); every joint whole: 62–354. Spin alone fails 0 at every ground and state; all fail at zero spin too (MEASURED) | **no-go** (the count is above today's; the stated reason is wrong, see C3) |
| C4 | "Go: the owner's yes to section 1's question, and no listed chunk rising more than 1 m above the ground." | 18 sites list 44–63 chunks each; the highest rises 0.57 m (MEASURED) | count holds; **undecided** until the owner's yes |
| C2 | The design's outcome table (6.6) | The one-level solve reads the same far wall over its limits: all 166 of its joints over twice their limits at both levels, every joint whole (median 9.4× one level, 14.5× two); strain energy 2418 J (one level) and 20 985 J (two levels) against `T` = 87.9 J (MEASURED) | rows 2 and 4: "The chunk graph itself concentrates the load" and "The energy-balance peak is built on top of the consistent field" |

**Found false in the design** (each with its evidence below):

1. 3.3: "its centre of pressure lies inside the plan hull of those points ... so the bed's solve
   always has a solution." True for one flat side (terrain: 98.6–100 % of push inside). False for
   a side between two moving pieces, whose points carry several normals: on resting records 72 %
   of those sides (11 356 of 15 702, all-18-b, 4.68 MPa/m) have their centre of pressure outside
   every push-only bed (MEASURED).
2. 3.1's gap from `initial_separation` (the coordinator's correction):
   `ContactConstraintPoint::initial_separation` is `-penetration - (anchor2 - anchor1)·normal`,
   `vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/contact/mod.rs`; the gap used is
   `-ContactPoint::penetration`.
3. 3.7: "Across the map's soils the engaged count stays at or above about ten, on the safe side of
   the cliff ... the outcome is expected not to [move]." Resting shells engage 26–39 chunks at
   4.68 MPa/m and still read 163–1156 first-pass cracks; the count moves without order across the
   slopes (house_0004: 30, 168, 32, 256, 207, 1245). The engaged chunks cluster at the low end of
   the underside; how many bear does not decide it (MEASURED).
4. 3.7's relief `G = 0.4 m` (ASSUMED there): about 40 % of a resting shell's underside chunks
   clear the ground by 40 cm or more, and the bed at 4.68 MPa/m reaches down 14–22 cm, not the
   14 mm `ℓ` of the table (MEASURED, 23 resting shells).
5. Section 1: "some bricks start up to 23 cm inside the ground". The deepest kept chunk reaches
   311 mm under the ground (house_0015); 8 of 18 sites exceed 230 mm (MEASURED, C4).
6. 5.5's felling price: "about a quarter (DERIVED: 35–51 more on 148–187 supports)". Measured
   35–61 more supports and 20–46 % more deposit energy; the felling's deposits then crack 9–130
   more joints a site, which the design does not mention (MEASURED offline, C4).
7. Section 1, item 4: "What the first step hands the second does not add up to what a solid wall
   would carry." The hand-off's sum does add up: the far wall's inertial load beyond each cut reads
   the same at both levels to nine digits, and the handed sum equals the wall's load in the
   piece's rigid motion to the newton. What differs is its spread: across the wall's long sections
   the two-level hand-off applies 85–120 kN to the chunks beyond a cut (netting 11.5 kN over the
   wall) and the section carries 77–114 kN, where the one-level section carries 21–22 kN
   (MEASURED, C2).

## Where the small pieces come from when a tank brings a wall down

**Which drive is the owner's case.** The junction drive
(`scripts/aws/drive/junction-and-house-rubble.json`, two tanks shuttling through a house and the
hall) is not mostly ramming: the first run in holds 25 % of the tanks' contact points but 95.5 %
of the joint events (3878 of 4060); the other 75 % of contact is the tanks driving back and forth
through rubble (MEASURED, play-c). So the owner's case is read on the ram drive
(`scripts/aws/drive/house-and-hall.json`): one tank at a held 15 km/h through the house's long wall
(house_0046) from a 43 m run-up and on over open ground, a second the same through the hall's wall
(village_hall_0001). Each drive ran twice and printed the same lines (ram-a / ram-b, 10 995 lines
through tick 1429, 0 differ; play-b / play-c, 57 080 lines, 0 differ; MEASURED). The tables are
ram-a and play-c.

**By the ram's own path**, house_0046 in ram-a (the owner's case), every joint counted at its first
event from the first tank contact (MEASURED). 412 of the house's chunks fall; 286 single-chunk
pieces are made.

| Path | Joints | Opened | Single-chunk pieces made | Distance to the tank: median; <1 / 1–2 / 2–4 / ≥4 m | Causes | The design's corrected readings |
|---|---:|---:|---:|---|---|---|
| 1. The standing building's law at the ram contact | 899 (75 %) | 894 | 42 (15 %) | 0.55 m; 701 / 149 / 45 / 4 | breach cut 821, placed owner's law 78 (Slide 61, Tip 10, Shear 4, Tension 3) | outside the design |
| 2. The loose groups that fall from it, landing | 180 (15 %) | 78 | 127 (44 %) | 0.55 m; 140 / 29 / 8 / 3 | landing on a moving piece 153, moving owner's law 26, landing on placed matter 1 | partly: Part A at slow closing only, Part B on the moving owner's law |
| 3. The tank driving on through the loose pieces it made | 127 (10.5 %) | 54 | 117 (41 %) | 0.24 m; 123 / 4 / 0 / 0 | landing against the tank 127 | outside the design |

The hall in the same drive, for contrast: path 1 1396 joints (placed owner's law 1075, breach cut
321; median 5.8 m from the tank, 944 joints 4 m or more away, nearly all 5–10 s after first contact
as its roof comes down), path 2 35, path 3 35; 143 single-chunk pieces. In the junction drive the
house reads the same shape (path 1 891, breach cut 816; path 2 288; path 3 161; 354 single-chunk
pieces), the hall path 1 1773, path 2 228, path 3 27 (MEASURED, play-c).

**Path 1: which law decides what a hull pushing a standing wall cracks, and how far.** The
bounded contact (`construction::breakage::bounded`): the tank's pressed cells form blocks, each
priced by `Standing::give_along`; when the tank's work on a block reaches its cheapest way's price
(`Price::spent`), `cut` separates the plug's boundary joints and the plug leaves as the pieces its
own bonds make. Then the placed owner's law reads the standing remainder under weights alone. In
the house the cut holds 821 of path 1's 899 joints, and 850 of the 899 lie within 2 m of the
hull's contact; the placed owner's law adds 78, mostly Slide 1–4 m away. The cut makes large
pieces: 145 pieces across the drive, of which 64 are single chunks. Neither law is in the design.

**Path 2: the loose groups that fall.** Landing cracks by closing speed (DERIVED drop height
`v²/2g`), the whole ram drive (both constructions), MEASURED:

| Landing on | <0.3 m/s (<5 mm) | 0.3–1 (5 mm–5 cm) | 1–3 (5–46 cm) | 3–6 (0.46–1.8 m) | ≥6 m/s (>1.8 m) |
|---|---:|---:|---:|---:|---:|
| a moving piece: landings, cracks | 4, 7 | 18, 60 | 25, 153 | 10, 32 | 3, 7 |
| the tank: landings, cracks | 4, 6 | 5, 16 | 12, 46 | 20, 180 | 0, 0 |

Of 508 landing cracks, 90 (17.7 %) come at under 1 m/s, the range where blows are smallest and the
press reading, the thing Part A corrects, weighs most; 322 lie within 0.5 m of their landing's struck point
and 11 beyond 2 m. Groups of 2–9 chunks make 356 of the 508 and 263 of the 314 single-chunk pieces
landings make. The moving owner's law fails 26 joints in the house (Tension 24), on cracked groups
of 2–31 chunks spinning a median 0.42 rad/s (junction drive).

**Path 3: the tank as a rigid side.** The landing law meets the tank as `Contactor::RIGID`: a
loose piece the hull drives into is struck at `min(m_eff·v, normal share)` with the hull's speed,
4.17 m/s at 15 km/h (DERIVED), and its Hertz peak has no give on the tank's side. In the house this
makes 127 of 1206 joints (10.5 %) but 117 of 286 single-chunk pieces (41 %); across the whole ram
drive 162 of 2672 joints (6.1 %) and 150 of 429 single-chunk pieces (35 %); in the junction drive
188 of 3368 joints (5.6 %) and 149 of 759 (20 %) (MEASURED). The seat keeps a tank side rigid and
leaves blows as today, so the design changes none of this.

**Items 1 to 5 (the coordinator's list), junction drive play-c unless named.**

1. *Causes by tick, distance, height.* Breach cut 1503 joints, median 0.88 m from the tank's
   contact and 1.81 m above the ground (800 within 1 m, 20 beyond 8 m); placed owner's law 1161
   (Tension 789, Shear 227, Slide 74, Tip 57, LiftForce 14), median 6.5–6.8 m from the tank and
   4.1–4.3 m high, nearly all in the first 5 s; landing law 696 (on a moving piece 438, on the
   tank 188, on placed matter 43, on the ground 27); moving owner's law 8 joints at first event,
   51 openings; the felling instrument's push rule 0. In the ram drive everything happens in the
   first 10 s: 1079 breach cuts in the first 5 s, the hall's roof (793 Tension) in the next 5.
2. *Piece sizes and singles per cause.* Junction: 794 pieces at the end, 759 single chunks, 884
   chunks in pieces; single-chunk pieces by the event that made them: landing on a moving piece
   379, landing against the tank 149, breach cut 106, moving owner's law split 42, placed owner's
   law release 38, landing on the ground 35, on placed matter 10. Ram: 494 pieces, 429 single,
   705 chunks, settled 10 s after first contact; singles by event: landing on a moving piece 164,
   against the tank 150, breach cut 64, placed release 43, moving split 8.
3. *Landings that crack.* Junction, by closing band: <0.3 m/s 10 cracks (1.0 %), 0.3–1 130
   (13.1 %), 1–3 452 (45.4 %), 3–6 299 (30.1 %), ≥6 104 (10.5 %); 272 (27 %) against the tank;
   341 (34 %) 1 m or more from the landing's struck point, 179 (18 %) 2 m or more. Ram: the table
   above.
4. *Offline replays with the corrected readings* (one-tick counterfactuals: each landing replayed
   on the recorded state with the seat, nothing after it re-run; only groups of 10 or more chunks
   have records, so groups of 2–9, most of the landing cracks, are not replayed). Junction, 40
   landings: today 263 cracked, bed 250 at 4.68 MPa/m and touching only alike; under 1 m/s 10 → 1;
   1 m/s and over 253 → 249; single-chunk pieces 95 → 82; 86 sides uncarried. Ram, 28 landings:
   today 112, bed 117; under 1 m/s 17 → 19 (the slow landings' sides are mostly uncarried, so
   they keep today's reading); single-chunk pieces 51 → 51; 178 sides uncarried. The moving
   owner's law: of 51 junction failures, 46 are on groups with no record; on the 5 that replay,
   the supported reading keeps all 5 and adds 81.
5. *How much is real and how much a misreading.* In the owner's case, two thirds of the cracks
   (68 %) come from the bounded breach cut at the hull, 6 % from the placed owner's law, and a
   tenth from loose pieces the hull drives into as a rigid side; the design calls none of these a
   misreading, and none of their laws is in the design. The falling pieces make the remaining 15 %,
   their landings and the moving owner's law. Most landings come at 1 m/s or faster, where the
   cracks follow the blow and the corrected reading leaves them within a few percent (253 → 249,
   95 → 98). The part the design calls a misreading, slow landings read through the solver's
   points, is at most 14–18 % of landing cracks, which is about 3 % of all the joint events of a
   ram (DERIVED: 17.7 % × the landing law's 15.6 % share of events in the ram drive, 2.8 %; 14.1 %
   × 24.5 % in the junction drive, 3.5 %); in the replays its cracks go 10 → 1 (junction) and
   17 → 19 (ram). Where the single-chunk pieces come from is a different split: in the house, 44 %
   from landings on other pieces, 41 % from the tank driving through, 15 % from the standing
   building's law.

## C1: the seat on recorded records

Each record replayed at six grounds (compliance `1/0.6`, `1/4.68`, `1/19`, `1/84`, `1/180` m/MPa
and zero), on the joints as recorded and with every joint whole; 11 drives (five sites twice, and
all-18 once validly); a and b read the same records identically at every site (MEASURED).

**Line 1.** house_0025's 837-chunk shell first lands differently in its two drives at born+2
(ticks 424 single-site, 437 all-18). Today's verdicts there: 9 / 15 blows, cascades 5 / 84. The
seat's first-pass sets differ at every slope (table above), its cascades 2 / 67–72. The two
records are not the same input: the joint state is identical, the body's velocity differs by about
1 mm/s, and the per-side split moves (MEASURED, `go1_sides.py`):

| Side | Single-site | All-18 | Seat |
|---|---:|---:|---|
| terrain | 148 440 N | 145 810 N | inside, carried |
| the 18 neighbouring pieces, summed | 7 242 N | 10 419 N | 17 of 18 uncarried in both |
| of which piece 591 | 314 N | 3 055 N | uncarried |
| all sides, summed normal push | 155 682 N | 156 229 N | |

So the total agrees to 0.35 % while 2.6 kN moves from the terrain to the neighbours and one
neighbour's side moves tenfold: the design's unknown 9.3 ("If the side wrenches agree, the StandIn
costs nothing") is measured here, and they do not agree. The seat reads per side, so it inherits
the split; and because 17 of 18 neighbour sides are uncarried (finding 1 above), those sides keep
the solver's per-point reading outright.

**Line 2.** Median first-pass count with every joint whole (MEASURED):

| Site (n) | Today | 0.6 | 4.68 | 19 | 84 | 180 | Touching only | Per-chunk reading, 4.68 | Threshold |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| house_0004 (857) | 1921 | 30 | 168 | 32 | 256 | 207 | 1245 | 170 | 25 |
| house_0005 (662) | 958 | 26 | 378 | 10 | 662 | 665 | 669 | 8 | 40 |
| house_0005 (668) | 819 | 38 | 398 | 18 | 677 | 680 | 684 | 20 | 40 |
| house_0025 (830) | 1389 | 89 | 731 | 1118 | 1111 | 1270 | 1315 | 843 | 25 |
| house_0072 (850) | 729 | 304 | 1156 | 1332 | 1207 | 1196 | 588 | 1146 | 25 |

The same shells in all-18 read within a few percent (house_0004 163, house_0005 364–399, house_0072
1155 at 4.68). Today's column reproduces the design's 729–1921. *Reading chosen*: the design's 3.1,
each underside chunk's lower hull vertices at their own clearance. *The other reading*, one
candidate per chunk at its foot and lowest clearance, changes only house_0005 (8 and 20, under its
40) and leaves the verdict.

What the resting shells sit on (the design's unknown 9.2), last resting record of each 600+ chunk
shell, 23 shells (MEASURED, `relief.py`): 84–135 underside chunks; 3–4 below the ground and 0–3
within 1 cm; 34–59 at 40 cm or more. At 4.68 MPa/m the bed engages 26–39 of them, reaches 139–217
mm deep and peaks at 655–1000 kPa. Three just-felled shells of 900+ chunks (all-18) sit on 24–32
chunks below the ground and engage 40–52.

**Line 3.** house_0005's wall (199–201 chunks) at its 42 landing ticks, 440–512 (MEASURED,
`go3.py`):

| Ground | First-pass, summed | Ticks under a third of today's | Cascade cracked, summed | Breakup tick 512: first, cascade, fragments |
|---|---:|---:|---:|---|
| today | 3947 | | 462 | 447, 447, 154 |
| 0.6 | 2106 | 26 of 42 | 449 | 440, 440, 176 |
| 4.68 | 2364 | 22 of 42 | 467 | 455, 455, 184 |
| 19 | 2737 | 14 of 42 | 466 | 455, 455, 185 |
| 84 | 3298 | 0 | 465 | 455, 455, 179 |
| 180 | 3548 | 0 | 460 | 449, 450, 170 |
| touching only | 3703 | 0 | 440 | 430, 430, 153 |

*Reading chosen*: summed over the landing ticks. *The other reading*, tick by tick, fails at 0.6–19
MPa/m on 14–26 ticks; on every one of them today's verdicts crack nothing in the cascade either, so
the wall's breakup is the same.

**Coordinator's correction applied:** per-side wrenches are used for every side (the seat solves
per side), at the step's start pose; where the support is redundant they are solver output, and
line 1's table is how far they move between two drives.

## C3: the supported owner's law at T+1

The first moving owner's law at T+1 of each felled shell, replayed with the seat's presses as
sustained sources and the recorded spin, on the shell as released and with every joint whole, at
each ground; beside today's run and today's run at zero spin (MEASURED, `c3_tables.py`; a and b
identical apart from the tick):

| Site (shell) | Spin rad/s | Push / weight | Today, released | Today, zero spin | Supported, released (0.6 / 4.68 / 19 / 84 / 180 / touching) | Supported, whole (same grounds) |
|---|---:|---:|---:|---:|---|---|
| house_0004 (929) | 0.041 | 0.63 | 360 | 0 | 476 / 486 / 486 / 486 / 486 / 486 | 239 / 241 / 242 / 263 / 263 / 242 |
| house_0025 (926) | 0.072 | 1.65 | 366 | 0 | 501 / 518 / 519 / 518 / 518 / 518 | 68 / 189 / 276 / 298 / 298 / 270 |
| house_0072 (922) | 0.037 | 1.07 | 319 | 0 | 398 / 442 / 450 / 456 / 456 / 454 | 30 / 279 / 253 / 267 / 267 / 315 |
| house_0074 (890) | 0.048 | 1.04 | 366 | 0 | 493 / 503 / 511 / 509 / 509 / 511 | 250 / 354 / 357 / 440 / 438 / 493 |
| house_0005 (941) | 0.076 | 1.15 | 342 | 0 | 501 / 499 / 499 / 503 / 476 / 505 | 119 / 62 / 71 / 83 / 83 / 121 |

- Spin alone (failing with spin and not at zero spin) fails 0 joints at every ground and state:
  the seat's presses do stop the spin's openings, as the design's test "Spin alone opens no face
  that weight presses" asks.
- What fails is the weight's own field against the seat. At 4.68 MPa/m, as released: LiftForce
  149–208, Tip 77–155, Tension 66–132, Slide 30–76, Shear 31–61. Whole: Tension 21–212, Shear
  33–125, Tip 8–81, LiftForce 0–4. Today's 319–366 are LiftForce and Tip alone, and today's whole
  shell reads 81 LiftForce at every site (the same push-only joints of one house kind).
- The seat at T+1 carries every side (0 uncarried). It engages 35–54 of 147–160 underside chunks at
  4.68 MPa/m, peaking at 270–657 kPa; 17–31 of the underside chunks start below the ground, and at
  84 MPa/m and stiffer the bed engages only those and the chunks within 1 cm (3–32 chunks).

*The verdict.* By the go line's own threshold this is a no-go: the released count is above
today's. The reason the design gives, "the presses do not reach the interfaces", is false: with
the presses absent the unanchored shell's gravity cancels and nothing fails (today at zero spin,
0), so failures at zero spin mean the presses do reach the field. The field they make with the
weight overloads the joints, which is line 2 of C1 again: the shell bears on its lowest few dozen
chunks. *Reading chosen*: a joint "the seat's field presses" is read as any joint the supported
reading fails; the go line's per-joint test (separated joints that the field compresses) was not
computed, and would count fewer.

## C4: burial by hull

Per placed site, the chunks whose hull the ground reaches by more than 1 mm while the centroid is
above it, from the all-18 drive's `site` lines (MEASURED, `c4_tables.py`; the hull's lowest
clearance agrees with the site line's to 2.8e-5 m; the centroid rule reproduces today's buried set
at all 18 sites):

| | Range over 18 sites |
|---|---|
| buried today | 136–178 |
| listed (hull under, centroid above) | 44–63, all Brick |
| listed chunks rising more than 1 m above the ground | 0 (highest 0.57 m, house_0072) |
| deepest point of a listed chunk under the ground | 179–311 mm (house_0015) |

Go: no listed chunk rises more than 1 m; the owner's yes to the question of section 1 ("when a
house on a slope falls, should the lowest bricks that the ground cuts into stay put as low stubs in
the ground, instead of leaving with the falling wall?") is open. house_0074's two drives list the
same 49 chunks.

**Review e: the felling with burial by hull** (the felling instrument replayed offline on each site
with the listed chunks buried; one-tick counterfactual; today's offline felling matches the
recorded one's supports and energy at all 18 sites, deposits within 5e-8 of twice the crush
work):

| | Today | By hull | Change |
|---|---:|---:|---|
| supports | 136–187 | 194–226 | +35 to +61 |
| deposit energy, as the felling line prints it | 514.7–706.1 MJ | 748.2–867.6 MJ | +20 to +46 % |
| joints the felling cracks | 458–551 | 506–631 | +9 to +130 |

The design names the price rise; the extra birth cracks are the felling instrument's push-rule
deposits at the new supports, the measurement lane's item 1.

## C2: the blow inside a part

The measured knock (house_0074's 660-chunk piece, tick 617 of 0074-a and 437 of 0074-b; one blow,
peak 125.6 kN; collision energy `T` = 87.9 J, the side's share 43.9 J), the blow the only source,
on the piece with every joint whole and as landed. Both drives read the same numbers (MEASURED,
`c2_tables.py`).

**1. The one-level reference.** Joints over their limits by distance from the blow (Table 3.4's
bands), the far end wall (`north/pier_0`, 59 chunks, 166 bonded joints whole, 141 as landed), and
the cost:

| Level, state | Over / joints: <0.5, 0.5–1, 1–2, 2–4, 4–8 m | Far wall: over 1×, 2×, 10×; median ratio | Largest ratio | Scalar operations |
|---|---|---|---:|---:|
| two, whole | 28/31, 60/70, 78/125, 164/403, 1069/1312 | 166, 166, 113; 14.5 | 50.9 | 5.2 M |
| one, whole | 20/31, 39/70, 75/125, 213/403, 1168/1312 | 166, 166, 74; 9.4 | 27.7 | 22.8 M |
| two, as landed | 16/16, 42/46, 56/93, 177/361, 956/1155 | 139, 137, 83; 12.1 | 81.4 | 4.3 M |
| one, as landed | 13/16, 30/46, 68/93, 213/361, 1025/1155 | 138, 136, 75; 10.6 | 95.4 | 14.5 M |

The joints the measurements sampled (1713, 1771, 1725, 1689, 1935) read 50.9, 38.5, 32.7, 32.2,
30.5 times their limits at two levels and 9.5, 13.7, 4.7, 8.8, 12.5 at one, every joint whole.
Every one of the far wall's joints is over twice its limit at both levels.

**2. The hand-off.** The far wall is one part at two levels (59 chunks, 1559 kg, 64 interface
joints whole, 31 as landed). The interfaces hand it [3798, −599, 10808] N in sum; its load in the
whole piece's rigid motion, read from the one-level solve's framing (rotation included), is
[3798, −599, 10808] N, equal to the newton. The largest handed force over its joint's area: 3.21 MPa
(joint 1468, whole), 6.60 MPa (joint 1435, as landed).

**3. The section sum**, every joint whole, at a quarter, half and three quarters of the wall's two
long extents. The free body is the wall beyond the cut: what the section's joints carry, what the
boundary joints to the walls beside it carry (one level), and what is applied to it (two levels:
the hand-off) balance its inertial load to under 1e-6 N at all 24 sections, both states.

| Section | Inertial load beyond | Two levels: section carries / hand-off applied beyond | One level: section carries / boundary carries |
|---|---:|---|---|
| X 0.25 | 8.4 kN | 76.6 / 85.0 kN | 21.4 / 23.3 kN |
| X 0.50 | 5.2 kN | 114.3 / 119.5 kN | 22.4 / 22.0 kN |
| X 0.75 | 2.7 kN | 103.2 / 105.8 kN | 21.7 / 21.7 kN |
| Y 0.25 | 6.3 kN | 36.7 / 42.7 kN | 8.1 / 11.8 kN |
| Y 0.50 | 3.0 kN | 46.4 / 43.4 kN | 8.8 / 6.5 kN |
| Y 0.75 | 0.8 kN | 34.4 / 33.5 kN | 20.5 / 19.8 kN |

The inertial load beyond each cut reads the same at both levels to nine digits. At two levels the
hand-off applies 33–120 kN to the wall's chunks beyond a cut, in parts that net to 11.5 kN over
the whole wall, and the sections carry 1.7 to 5.3 times what they carry at one level; at one level
the walls beside it hand in about as much as the section carries, and the section carries 1.3 to
26 times the inertial load beyond it.

**4. The strain energy** of the blow-only field (opening, sliding; checked against `½ Σ f·u`): two
levels 11 600 + 9 385 = 20 985 J whole, 21 224 J as landed (and the part graph's edges 161 J and
700 J); one level 1617 + 801 = 2418 J whole, 4403 J as landed; against `T` = 87.9 J. The field is
linear in the blow, so its energy goes with the square of the peak force: it would equal `T` at a
peak of 23.9 kN for one level and 8.1 kN for two (DERIVED: 125.6 kN × √(87.9 / 2418) and
× √(87.9 / 20 985)).

**What each outcome decides** (the design's table): the one-level solve reads the same far wall
over its limits, so "the chunk graph itself concentrates the load"; and the consistent field's
strain energy exceeds `T`, so "the energy-balance peak is built on top of the consistent field".
Neither of the other two rows holds.

## The review's additions

**a. Centre of pressure on resting records** (base ground, the solver's side wrench against its
candidates' outline; MEASURED, `review_a.py`). Terrain sides: inside on 98.6–100 % of their push.
Sides against another moving piece, by count and share of push:

| Drive | Inside | Edge | Outside (uncarried) |
|---|---|---|---|
| 0004-a | 30 (29.7 %) | 1 (0.2 %) | 209 (70.1 %) |
| 0005-a | 1402 (67.6 %) | 10 (0.1 %) | 3216 (32.3 %) |
| 0025-a | 274 (50.9 %) | 27 (2.8 %) | 762 (46.1 %) |
| 0072-a | 57 (64.8 %) | 3 (0.9 %) | 132 (34.3 %) |
| all-18-b | 4047 (40.1 %) | 206 (4.9 %) | 11 356 (54.8 %) |

Across every record and ground the seat solves 48 540 sides and leaves 135 774 uncarried
(all-18-b); Newton takes a median 13 steps, at most 2108, with a largest residual of 5.3e-2 of the
side's wrench.

**b. As-landed shells at rest, median first-pass count** (believable range from the reviewer: 6–869
under uniform bearing). Today 15–1406 a shell; the seat at 4.68 MPa/m 5–1236; at touching only
15–1344 (MEASURED, all-18-b and the single-site drives; per shell in `c1_tables.py`).

**c. house_0005's toppling wall** at its breakup landing (tick 512, 0.36 m/s): today 447 cracked
and 154 fragments (largest 7 chunks), against 430–455 cracked and 153–185 fragments (largest 3–15)
at the six grounds. Its landing face, 187 chunks: 7 within 1 cm of the ground, 14 at 1–2 cm, 44 at
2–5, 59 at 5–10, 62 at 10–20, 1 at 20–40. Engaged at 4.68 MPa/m: 168 chunks over 8.6 m², peak 632
kPa, deepest engaged gap 156 mm; touching only: 4 chunks, peak 22.3 MPa. The landing energy the
group may spend: today 9456 J, the seat 2186 J (0.6) to 9954 J (touching only), 4086 J at 4.68.
The wall still breaks up across its face at every ground (MEASURED, `review_c.py`).

**d. The supported owner's law over resting and mixed records** (the record's own state, the
seat's presses, the recorded spin; failures per tick; MEASURED): at 4.68 MPa/m, resting house_0004
121 a tick, house_0005 16, house_0025 144, house_0072 105, house_0074 42; all-18 resting a median
21, at most 144, on 1124 of 1136 records. Spin alone fails 0 on resting records and 6 joints over
512 mixed records. A shell lying still would crack every tick under Part B as built; this is C3's
reading, every tick.

**e.** In C4 above.

## What looked wrong

- The uncarried share. Most sides between pieces are uncarried, so the seat as designed hands them
  on as today and most of the solver's split survives into its reading (line 1, addition a).
- The bed's implied sinkage. At the base ground the bed reaches 14–22 cm into the ground under a
  resting shell, which the world's pose does not show: the shell rests on its 3–4 chunks that are
  below the ground.
- The count's order across slopes (line 2): house_0004 reads 30 at 0.6 MPa/m, 168 at 4.68, 32 at 19
  and 256 at 84. The engaged set jumps from one cluster to another as the bed stiffens.
- C2's two levels store nine times the strain energy of one level for the same blow, and both
  exceed the collision's energy 27 to 240 times.
- My first section sum (C2) left out the one-level kernel's joints from the far wall to the walls
  beside it and read a 23 kN residual; corrected, every section closes to under 1e-6 N. My first
  hand-off check took the part's share of the piece's translation only; corrected, it reads the
  one-level framing, rotation included.

## Unknowns

1. Groups of 2–9 chunks have no records (`REST_DIAG_MIN=10`), so most landing cracks in play and
   the moving owner's law's failures cannot be replayed (item 4).
2. Every replay is a one-tick counterfactual: what the next ticks would do on the changed state is
   not run.
3. The go line of C3 asks for "joints the seat's field presses"; the per-joint compression test was
   not computed.
4. The ground's slope stays swept, not read: `PrintResponse::softness_mm_per_kpa` is a bare number
   with a slider, and `GroundField::ground_at` carries no softness.
5. Section 1's "a 21-tonne shell lying still reads as balanced on two to six bricks" and 3.3's
   colouring claim (INFERRED there) were not checked.

## Method

**Base and instrumentation.** The base is the measurement lane's tip, a941ee61b. This branch adds
TEMPORARY instrumentation, gated by `REST_DIAG` as before, which never merges:

- `src/debris/crumble/rest_diag.rs`: each contact point of a group record names its other body and
  that body's chunk; each group record carries its body's inertia and rotation (commit c8ba32753).
  For the play question, also: a `tanks` line each tick (each tank's position and the points where
  it touches construction matter), a `landsum` line per landing (every patch's chunk, what it
  meets, struck momentum, closing speed and point, the group's velocity and spin), a `pieces` line
  every 160 ticks (each construction's moving pieces by size), and each site chunk's world centroid.
- `src/debris/crumble.rs`, `src/construction/breakage/release_diag.rs`: each landing or law
  failure's joint with its world centroid; each landing's fragment sizes.
- `src/construction/breakage/bounded.rs`: a `cut` line when a tank's bounded contact cuts a plug out
  of a wall (the joints it separates with their world centroids, the pieces' sizes, and the cells
  the tank pressed).
- `src/construction/fracture/parts/diag.rs` and `kernel.rs`: the law's field at two levels and at
  one, with what each joint carries, the strain energy and the work of the loads (C2).
- `src/debris/crumble/rest_diag/offline/counts.rs`, all `#[ignore]` but four hand checks: the seat
  and the counts.

**The seat as built for the counts** (design 3.1, with the coordinator's corrections, which win
where they differ from the design; each is said where it applies):

- Per side (the points one other body makes): the solver's total wrench of that side, at the
  step's start pose. Candidates: on terrain, every hull vertex below the centroid of each underside
  chunk, with its lowest clearance over the shipped grid; elsewhere, the solver's points.
- Gap: on terrain the hull vertex's clearance; elsewhere `-ContactPoint::penetration` (the
  coordinator's reading; see finding 2).
- Bed: compliances add, `own l/E + ground's` (never `1/softness`). The ground's compliance is swept
  over 1/0.6, 1/4.68, 1/19, 1/84 and 1/180 m/MPa and zero ("touching only"); 4.68 MPa/m is the base
  ground's.
- Solve: no-tension Winkler bed, semi-smooth Newton with an exact line search, in the seat's own
  range (point, line or plane, from the candidates' spread over 1 cm). The tangential tractions are
  spread in proportion to pressure, and their lever is subtracted before the pressure solve. A side
  whose centre of pressure lies outside every push-only bed is **uncarried**: counted as its own
  outcome, and the side keeps today's reading of its points (press and blow, as
  `crumble::landings` forms them), so no record drops.
- Blow per candidate: closing past the rest speed strikes `min(m_eff v, normal share)`, as today;
  the press is the share less the struck part.
- Step-start pose: the previous record of the same body where one exists, else rewound from the
  record (velocity less a step of gravity and contact forces, angle less a step of the mean spin).
  Checks against the drives' own numbers (MEASURED, all records): rewound centre of mass a median
  0.1–0.35 mm from the previous record's, each chunk's lowest clearance equal to the record's,
  effective mass within 3.5 %, closing speed within 0.13 m/s, no unmatched penetration.

**Hand checks, MEASURED against closed forms** (`counts::tests`, and C2's own run):

| Case | Expected (DERIVED) | Seat |
|---|---|---|
| Four corners of a 2 m square, 1000 N at the centre, `kA` = 1e6 N/m, gap 0.4 mm under one corner | 150, 350, 150, 350 N | 150, 350, 150, 350 N (2 Newton steps) |
| Same, gap 2 mm | 0, 500, 0, 500 N | 0, 500, 0, 500 N |
| Same, no gap | 250 N each | 250 N each |
| Rectangle 2 m long, eccentricity 0.2 m (inside the middle third) | peak 800.0 Pa (Navier) | 799.3 Pa (cell centres at ±0.9975 m); equal at compliances 1e-6 and 1e-8 |
| Eccentricity 0.5 m (outside the middle third) | peak 1333.3 Pa on a 1.5 m contact | 1331.1 Pa on −0.4975..0.9975 m |
| Uneven seat, all six components | the given wrench | residual 3.7e-12 (18 Newton steps) |
| A point seat and a line seat | the load at the point; no moment across the line | as expected |
| C2's strain energy (the shipped `Edge::energy`) | the work of the framed loads through the field, `½ Σ f·u` (Clapeyron) | equal to 0.1 J at all four solves (2417.8, 4403.0, 20 984.8, 21 223.7 J) |
| C2's section sums | carried + boundary + applied = inertial beyond the cut | residual under 1e-6 N, all 24 sections |

**Neutrality, proved once.** For the counts: 0074-base ran the base binaries (a941ee61b) and
0074-a this branch's (c8ba32753): the base's line kinds with this branch's added fields removed
(`neutral_lbc.py`), 17 025 against 17 025 lines through tick 589 from birth, 0 differ; the world
fingerprint (`same_world.py`), 0 of 910 common ticks differ. For the play binaries: ram-base ran
the base and ram-a this branch's, on the ram drive: 10 995 against 10 995 lines through tick 1429,
0 differ; 0 of 1938 common ticks' world fingerprints differ (MEASURED).

**Repeats.** Each felling drive ran twice (a, b) and printed the same lines: 0074, 17 025 lines with
0 differing; 0025, 320; 0072, 76; 0004, 83; 0005, 2820 (MEASURED, `neutral_lbc.py`). all-18 ran
once validly (b); its run a was joined by a client from another session and is not used. The play
drives: play-b / play-c and ram-a / ram-b as above.

**Machine.** Every compile and run waited on `gate.sh` (no game process, memory pressure 1), and
every drive started through `run_drive.sh` (no game for 10 s). Two departures from the rule, both
mine to own: the play binaries' build started while another session's game ran (a build is never
killed, so it ran to the end); and play-a ran while another session's drives ran (that lane's
logs end at 12:25:17 and 12:27:56, inside play-a's 12:24:03–12:29:26; play-a ticked at 20.7 Hz
against play-b's 32.1 Hz). play-a is not used; play-c replaces it.

**Recipes.** Binaries: `scripts/serial-cargo build --features dev_ui,bitprobe --bin
overmatch-server --bin overmatch`, copied out of `target/debug`. The counts: `scripts/serial-cargo
test --lib --features dev_ui,bitprobe --no-run`, then the test executable run directly
(`run_counts.sh`, `chain.sh`, `chain2.sh`), so no count holds the build lock. Drives:
`.agents/scratch/resting-shell-overload/run_drive.sh` with the diagnosis's `fell-<site>.json`, and
`run_play.sh` (`RECIPE=junction-and-house-rubble` or `house-and-hall`, `REST_DIAG_MIN=10`). Tables:
`play_causes.py`, `play_moving.py`, `c1_tables.py`, `go1_sides.py`, `go1_states.py`, `go3.py`,
`relief.py`, `review_a.py`, `review_c.py`, `c2_tables.py`, `c3_tables.py`, `c4_tables.py`,
`neutral_lbc.py`, all in `.agents/scratch/landing-bearing-counts/`.
