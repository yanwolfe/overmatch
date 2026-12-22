# Landing law (#441): why a 10 cm flat drop breaks masonry more than a 1 m one

Second premise check, 2026-12-23, of the lane tip `b1a1a482b`. Subject: the game's
building-destruction model, game state only. Every number is MEASURED (hosted run or test log),
READ (source or data at the tip) or DERIVED (by hand, or by a Python port of the law with a model
of the solver, kept outside the repository).

## Answer in brief

- Two things together invert the table. `E_b`, what a landing hands the joints, is read from the
  contact points one physics step holds: zero for a piece the ground stops chunk by chunk, positive
  for every chunk that step shows no closing point on. And since the last round the cracks may
  spend `E_b` itself: a small step that reads it wrongly pays for a whole panel, and a 3 m flat
  landing that reads it rightly (zero) is asked for almost nothing.
- Shown: the energy account (1.1, 1.2) and each mechanism in the port. Not shown: which step of
  the hosted low drops read `E_b > 0`; the port does not reproduce the table (1.6).
- Decision: no fourth fix round on `E_b`; section 3.

## 1. The cause

**1.1 Main's flat column is its crack budget (DERIVED).** `wall_brick`'s moving group: 21 chunks,
7191 kg, 42 joints, median joint 0.15 m² (READ, bake). A crack costs its area times 10 J/m² in
tension (READ): 1.5 J for the median joint, 64 J for all 42. The contact's share on this ground
is 0.00358 (READ moduli). Energy at first contact and that share: 0.1 m 8.4 kJ, 30 J; 0.2 m
16.6 kJ, 60 J; 0.5 m 33.9 kJ, 121 J; 1 m 76 kJ, 272 J; 3 m 211 kJ, 756 J. Main cracks 10 to 14,
26 to 38, then all 42 bonds at 0.1, 0.2, 0.5 m (MEASURED): its field asks for all, the share decides.

**1.2 The law's 0.1 m rows cost more than the share pays (DERIVED from MEASURED).** At 0.1 m the
law cracks 37 to 41 bonds of `wall_brick` (main 10 to 14), 51 to 69 of `wall_brick_long` (main 14
to 18), 43 to 80 of `hall_1` (main 15). For `wall_brick` that is 56 J or more against 30 J. Only
the last round's term, `energy += kept × stored`, pays the rest, and `stored` is zero unless
`E_b > 0`: some step read `E_b` of 26 J or more, 0.4 % of the fall. At 1 and 2 m the law cracks 0
to 15 bonds of `wall_brick` with 272 J and more on hand (MEASURED): no step read one joint's worth.

**1.3 What `E_b` reads (READ `Strikes::whole`, `Landing::of`).** `E_b = E_group − Σ E_own`, the
own stops being of chunks with a point in the landing. A chunk with no closing point in the step
stops nothing itself, so its energy counts as handed through the joints. Three reasons give that:
1. it is clear of the ground: a tilted landing, the case the law is for (MEASURED on the lane's
   member: two ends from 0.5 m 182.8 J, middle from 3 m 1086.3 J, 87 % and 83 % of the stop);
2. the narrow phase has not seen it: contacts exist only inside 0.02 m at a step's start, and no
   moving group opts in to speculative contacts (READ; #371 open). Port: a piece nudged 1 mrad
   and first seen 13 mm above the ground has its far end at 21 mm with no point; `E_b` reads
   6201 J of 33.8 kJ and all 42 joints crack (DERIVED);
3. the solver left it parting. MEASURED on the member, flat from 3 m: first landing `E_b`
   0.0001 J; second, at 0.553 m/s and 6.85 J (DERIVED from its impulses), 3.6174 J: 53 %.
The law cannot tell them apart, and 2 and 3 are readings of the solver. Its own contact says so:
a median chunk (332 kg) indents this ground 17 to 62 mm and takes 33 to 24 ms to stop between 0.1
and 3 m (DERIVED, Hertz, the port's 0.35 m radius), while `TOGETHER` joins points due within
0.31 ms (READ, 1e-2 of a step). By that contact a 1 mrad nudge is flat.

**1.4 What the last round changed (READ, DERIVED).** Before it a step's cracks could spend the
contact's share of the step's energy; since it, also `(1 − share) × min(E_b, U₁)`. Port, a late
landing of 74 J reading `E_b` 57 J: 0.3 J before, up to 57 J after, about 200 times; a true flat
landing gained nothing. For masonry 1.5 J is a joint. Port, with and without the term: 0.1 m, 17
fragments against 2 in one run of six; 0.5 m, 10 to 19 against 9 to 11; 2 and 3 m equal (DERIVED).

**1.5 Why low and not high: a candidate, not shown (DERIVED).** Where the step grid (32 Hz, 6
substeps, 0.02 m band; READ) first sees each drop: 0.1 m overlapping the ground by 24 mm (a step
earlier 20.2 mm above, 0.2 mm outside the band); 0.2 m by 40 mm; 0.5 m 13 mm above; 1 m
overlapping 90 mm; 2 m 128 mm; 3 m 14 mm. The member's closing speed from 3 m, 7.664 m/s
(MEASURED), is 150 substeps of fall and agrees. Port traces: seen overlapping 90 mm, the panel
stops in one step and is eased out over 8 with all 84 points bearing and no second strike; seen
13 mm above, it leaves at 0.33 to 0.41 m/s, keeps 28 to 42 points in the band and lands again 3
to 5 steps later. A fast piece can overlap by its step less the band (124 mm at 1 m), a slow one
cannot (28 mm at 0.1 m). A row's three starts share one arrival: six heights are six arrivals.

**1.6 The four suspects, and the port's limits.** A landing over several steps: yes, as a cut
point set; `done` and `taken` mend a cut stop, nothing mends a cut set. Points at rest beside
strikes: harmless; parting or absent points carry the error. The last round's budget: necessary
for the 0.1 m rows. Passes on every contact step: each step with a strike is judged anew from the
motion the solver left. The port (three freedoms a body, no friction, fragments do not touch,
solver order guessed) breaks 1 m drops by the first landing's press (5 to 15 fragments; hosted 1
to 2) and holds the untilted 0.1 m drop (1 to 3; hosted 17): mechanisms, not the hosted rows.

## 2. Is the premise sound

For a blow one step holds whole and that is not flat: yes. MEASURED on the member (an earlier
commit of the lane) the bound takes the knocks to 0.04 to 0.26 of main's, where main's field
stores more than the whole fall. For a flat piece the law's exact answer is nothing at any
height, and every other answer is reason 2 or 3. And masonry is too stiff for the bound to grade:
`U₁` is a few percent of the fall (port: 236 J against 7.1 kJ at 0.1 m), so λ is 1 once `E_b`
passes that and 0 when it is 0. Main graded masonry by its crack budget. Sound for timber only.

A simpler law: bound the knocks by the group's whole stop, `λ = min(1, √(E/U₁))`. It deletes the
chunks' own stops, the fragments' stops (`Pieces::handed`), `bettered`, `ROUNDING`, `TOGETHER`
and most of the stop's cost. Masonry becomes main's, monotone; the member's two-ends and middle
drops move 7 and 10 %; but its flat drop from 3 m stores the whole fall at points the solver
chose (λ 0.76, DERIVED from MEASURED). Not recommended: flat is what `E_b` exists for.

## 3. Next step (decision)

1. **Delete the joints' own part of the crack budget** in place: `energy += kept × stored`,
   `Blow::kept`, the pass's `stored` as a budget, and the "could pay for a crack" premises. Named
   cause: the term spends `E_b`, and `E_b` is what a step's point set says, not what the landing
   did. The budget is again one energy that shrinks with the step; the member's drops passed
   under it (MEASURED: suite green at `642990fa1`, 2965 tests).
2. **Run the probe again**, both arms, with the log of section 5.
3. **To the owner, as design:** who lands together is set by the contact's own reach (1.3), which
   deletes `TOGETHER` and needs points beyond the 0.02 m band (#371's open choice); and a second
   landing takes no more than the piece's height fell since its last, since the solver's bounce
   is not energy the world gave. Until both hold, `E_b` scales knocks and pays for nothing.
No step holds a tuned number, a grace period, a size limit or a material rule. Step 1 does not
mend a nudged piece cut by the band at first sight: it reads as tilted, and from 0.2 m up the
share can pay for it, as in the earlier round's 1 to 3 m rows (`wall_brick` 1 to 11, MEASURED).

## 4. The stop's cost

The stop's energy and the velocity after it are unique, and for one moving body they are a problem
in its six freedoms: the nearest velocity at which no point closes. Lawson and Hanson's method
from nothing holds at most six bearing points. Port: 3280 points on a flat face, 3 to 5 rounds,
0.09 to 0.13 M counted operations in three freedoms (under 0.6 M in six), the same energy as the
row-space stop to 4e-16 on the 84-point panel. With the 820 own stops of four rows each: about
2 M operations against the builder's 255 M (DERIVED).

What costs the built stop, by its structure (READ, not profiled), is its second job: impulses "as
near the solver's sharing as it can", one row parting a round. That sharing is not unique and the
built one is set by its path: there is no same answer to keep. A defined one is six unknowns too,
`J = max(0, from + G μ)` with the stop's unique wrench: 3 to 4 Newton steps, 0.10 to 0.14 M
operations for 3280 points (DERIVED). Neither is checked against the Rust.

## 5. Fastest hosted test that would refute this

One job: the existing probe (`wall_brick`, `house_1`, flat, 0.1, 0.2, 0.5, 1 m, three starts) with
`LandingLog` inserted and one line a landing: tick, chunks in the piece, points in the landing and
chunks holding one, the stop's energy, `strain`, `energy`, `spent`, bonds cracked. Two arms: the
tip, and the tip without the term. Predictions: (a) at the tip every low drop that breaks up has
a landing that spends more than the contact's share, with `strain > 0` and points on only part of
the piece or after an earlier landing; (b) the untilted start's first landing reads `strain` 0 at
every height; (c) without the term `wall_brick` at 0.1 m cracks no more than 30 J buys (about 20
bonds, DERIVED); (d) no landing at 1 m reads a `strain` worth a joint. Refuted if low rows break up with
`strain` 0 throughout, if 0.1 m still breaks up without the term, or if (b) fails. Which step
carries the `strain` chooses between reasons 2 and 3 for section 3.

## 6. The invariant, and the test that would have caught it

From the law (design doc: "A piece landing flat stops chunk by chunk, so `E_b` is zero"): **a
piece that arrives without spin, flat on level rigid ground, hands its joints nothing in any step
it is read in, from first contact to rest, at any height and any place in the step.** Who relies
on it: λ, and since the last round the crack budget.

The suite is green at the tip (2972 tests, MEASURED) because the one fixture that reads a flat
landing through the real solver sums `strain` over the landings of one grained member from 4 m
and allows `1e-2 × fallen` (READ). That tolerance is authored against the whole fall; the law's
own allowance is `ROUNDING`, 1e-6 of the landing's energy. One percent of the fall admitted the
member's second landing (53 % of its own step), and for `wall_brick` at 0.1 m it is 70 J, more
than all 42 joints cost (DERIVED). The test that would have caught the inversion is that fixture
with the law's tolerance per landing, `strain ≤ ROUNDING × that landing's stop`, on a jointed
piece several chunks wide, over heights that walk the arrival through one whole step (spacing
read from the tick and the closing speed). It fails today on the lane's own member at its second
landing; a mutant that drops the unpushed points fails it at the first. Section 3's step 3 greens it.
