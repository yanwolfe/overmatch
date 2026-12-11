# Member bending: the lever, the grain's modulus, the ram's trim and the landing (#436), 2026-12-12

Subject: the game's building destruction model, game state only. The lane builds
`member-bending-2026-12-11.md` (NOTE) over timber slice 1 (LANE, `timber-slice-1-2026-12-11.md`)
in its order: the at-rest refuting fixture, the inputs, the ram's trim of the winning whole-part
plug only, the landing's series compliance. Tables are in `member-bending-slice-2026-12-12/`.

## Verdicts

**The slice stops.** Two of NOTE's absurd ends are reached outright and two more by their letter.
Nothing was tuned. The code stands as committed in `00a73fc2f`; these runs measured it.

1. **Cost: a worst tick past main's (reached).** The fine wall's 10 km/h ram peaks at 61.9, 77.7
   and 95.8 ms a tick, against main's 32.7 to 34.9 ms and LANE's 44.5 to 47.5. Its p99 is 31.5 to
   35.7 ms against main's 21.6 to 24.6. The mean, 8.9 to 10.4 ms, stays under 18.75. The two ticks
   after impact carry it:
   - the block law takes 43 to 76 ms where main's takes 10.5 to 17.4;
   - the server's CPU over each of those ticks is 297 to 461 ms against main's 41 to 53
     (MEASURED, `rams.md`).

   Two causes. The first is a code fact; the second is DERIVED.
   - NOTE's 1 to 2 ms counted a solve and not the factor. A solve is 1.7 M operations by NOTE's
     count (1.06 M MEASURED). One free body of the leaf factors in 20 to 22 ms, 44.9 M operations
     (MEASURED, step 2, the edit profile). The matter changes on every tick a plug leaves, so the
     factor is paid again on each such tick.
   - The memo (`Bonded::free`) builds a body outside its lock, and every worker claims pricing
     units at once (`bounded::claimed`, 10 workers locally). Workers that miss the memo together
     each factor the same leaf. The excess CPU, 249 to 410 ms a tick, is the work of 11 to 21 leaf
     factors (DERIVED from 20 to 22 ms each).
   - A lock held over the build would not lift the stop. One factor added to main's worst tick
     gives about 53 to 57 ms, still past main's (DERIVED). On the two hosted cores the redundant
     factors would become wall time; hosted was not measured.
   - A sampled run (macOS `sample`) resolved no frame of the trim at its interval, so the
     attribution stays a derivation.

   The trim itself does what it claims there. The 71 and 64 pressed cells leave at 202 and 299 kN,
   where main's leave at 497 to 536 kN and then 1.9 to 2.0 MN. The opening is main's, 9.00 to
   9.13 m² against 8.73 to 9.00, and no leaf leaves whole.
2. **Drops: two cuts in one landing, and a cut over 1 m off (reached), in NOTE's geometry.** A
   board lands on its broad face across a brick from 3 m. At every start, 5 of the 12 boards open
   two cuts in one landing (15 of 36 landings). Board_5's second cut lies 1.09 to 1.10 m from the
   blow (MEASURED, `drops.md`).

   The series law matches NOTE:
   - The board's compliance at its middle reads 3.6 to 6.2e-4 m/N, against NOTE's 5.5e-4
     (DERIVED).
   - The peak falls from the contact's own 44 to 88 kN to 0.75 to 0.98, 1.06 to 1.39 and 1.30 to
     1.71 kN from 1, 2 and 3 m. NOTE gave 0.8, 1.1 and 1.4 kN.
   - From 1 m none opens, as NOTE says. From 2 m, 8 of 12 boards open one cut, as far as 0.78 m
     against NOTE's 0.55.

   The second cuts come from the lattice. A struck length that spans the middle is rigid, so the
   cuts at its two ends read the largest moments. Where the peak exceeds NOTE's 1.4 kN, both pass
   40.2 MPa. Board_5 peaks at 1.63 kN, and NOTE's own law then reads 41 MPa at 1.09 m (DERIVED).
   Crumble cracks every bond past its limit in a pass that its energy pays (READ `crumble`'s doc).

   On edge, round one's geometry, no landing opens two cuts and none lies past 0.78 m. Flat
   landings and end-first landings open none in either geometry.
3. **Fence: a price above LANE's (reached by its letter).** At rest, 112 of wall_boards' 150
   presses price above LANE's, by at most 1.12 %. Before the trim, the inputs alone put 122 above
   (MEASURED, `presses.md`). The centroid lever moves the gravity preload between faces, and NOTE's
   "every bound only falls" holds for the trim alone.
   - In the creeps, the hull's least speed is LANE's at every start, 0.748 and 0.888 m/s, and it
     never stalls.
   - The two plugs that leave on the north side price 0.2 and 0.5 % above LANE's run, one tick
     earlier on the trajectory.
   - At rest no press parts a board at every cut: at most two of its four.
   - NOTE's "1 to 3 lengths, not five" fails at rest. 110 of the 120 board presses still shed the
     whole board along its length (slide ±X). The trim loads a plug along its slide, so no cut
     feels bending there. Only the 10 shear-outs through the wall are trimmed, to one or two
     lengths.
4. **House face: an opening outside LANE's spread (reached by its letter).** The plus start opens
   6.68 m², against LANE's 5.83 at every start. Main's own starts spread from 5.83 to 7.58, and
   the other two starts open 5.83. No part plug wins there: its plugs stay at 1 to 4 cells.

**Not reached:**
- *No brick leaf leaves whole.* wall_brick is punched 1 to 7 cells a give over eight ticks: 23 to
  28 chunks displaced and 16.8 to 20.7 m² opened, against main's 13.8 to 18.9. Only the zero start
  lies above main's spread. The fine wall takes main's punch.
- *No hull stops.* The stall time is zero in every run. The least forward speed stays at 0.58 m/s
  or more everywhere but the hall, which reads 0.014 to 0.398 m/s against LANE's 0.008 to 0.511.
- *The fir* leaves whole at 135 to 137 kN, as LANE. It lands as one 36-chunk piece, where LANE's
  largest was 17: the landing's compliance.
- *The hall* opens 13.6 to 14.6 m², inside LANE's spread.
- *The small cases' worst ticks* pass main's by their letter too, by up to 4 ms (fence, house,
  brick, fir), as several of LANE's did. The fine wall is the measure.

**Kill line 2 closes.** With the centroid lever, a cut board's price against its whole reads at
most 1.000000063 (it was 1.084). Each face's preload is identical in the two bakes (MEASURED,
step 2).

**Observations:**
- *The dry Wood row's shear modulus* is a 47.3 MPa `Unknown` stand-in (E/(2(1 + ν)) from the
  across-grain 118 MPa). Spruce's along-grain shear modulus is of the order of 0.7 GPa (Unknown
  here: no table was read this lane). A board's shear compliance is therefore overstated about
  15 times. That matters on edge, where the shear term is comparable to bending; on its face it is
  about 1 % of bending.
- *The trim's rest field loads only pressing faces.* On wall_brick, the reactions carry 97.7 kN up
  against the leaf's 85.6 kN (MEASURED, step 1). The free body takes the excess as a rigid
  acceleration.

**The ratchet.** `.agents/lenses/backlog.md`'s row destruction-26 names `src/debris/crumble.rs`,
which this slice edits. It stays open: the owner parked it on 2026-11-28, and its closing
measurement (rubble size) lies outside the slice.

## The contact

Every track-facing run here used today's track contact at this lane's base, `ed3ae2f43` (LANE on
`ed457c645`): the contact pinning replaces (`pinning-design-2026-12-11.md`). No pinning slice is
in this lane. "Main" below is LANE's base arm, `ed457c645`, as LANE measured it; "LANE" its cut
arm.

## Expectations, written before the runs

NOTE section 3's absurd ends, each a stop: any one reached ends the slice, reported, not tuned.

- **Fence creep** (the rest contact, nose-to into wall_boards from each side, three starts).
  *Absurd:* any stall; a pushed board parting at every cut; a price above LANE's. *Expected:* the
  least forward speed as LANE's, 0.748 and 0.888 m/s; the pressed stretch leaves, 1 to 3 lengths,
  not five, parting at the cuts within 1.26 m of the push at 1.1 to 1.7 kN; the ends stay nailed.
- **Brick walls at 10 km/h** (fine and shipped, three starts each). *Absurd:* a leaf whole off
  its footing; a hull stopped. *Expected:* the part plug wins and is trimmed; the pressed columns
  leave at 36 to 182 kN, under main's 536; later ticks are main's punch; the opening about main's,
  8.7 to 9.0 m² fine, 13.8 to 18.9 m² shipped.
- **Drops** (crumble's harness, each baked board released alone, from 1, 2 and 3 m; three starts:
  the blow's point moved 0.5 mm to either side). *Absurd:* two cuts in one landing; a cut over 1 m
  off the blow; any cut flat or end first. *Expected* across a brick: the peak falls from the order
  of 100 kN to 0.8, 1.1 and 1.4 kN; none opens from 1 m, only a cut within 0.55 m from 2 m, only
  one within 0.88 m from 3 m.
- **Fir creep** (three starts). *Absurd:* a hull stopped; a trunk cut at every section.
  *Expected:* as LANE, whole at about 135 kN.
- **Main's house face and hall wall at 10 km/h** (three starts each). *Absurd:* a shipped part
  cracking at rest; an opening outside LANE's spreads (house 5.83 m² every start; hall 13.19 to
  14.63 m²). *Expected:* unchanged in kind.
- **Cost.** *Absurd:* a mean tick past 18.75 ms where it was under; a worst tick past main's.
  *Expected:* the fine wall's worst tick back from LANE's 44.5 to 47.5 ms to main's 32.7 to 34.9,
  no whole leaf crumbling. Known before the runs (MEASURED, step 2, the edit profile): one free
  body of the fine wall's leaf factors in 20 to 22 ms, 44.9 M operations, where NOTE derived 1 to
  2 ms; the dev profile the rams build is the same crate optimisation. The cost end is the likeliest
  to be reached.
