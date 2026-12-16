# Pinning direction: held means held (#354), 2026-12-12

Subject: the game's track physics on the loose pieces a building breaks into, game state only. A
fresh look at the chain; read-only, nothing built or run. MEASURED: a cited report's run, or a count
taken here from the lane's raw log. DERIVED: arithmetic here. READ: a cited file. DESIGN is
`pinning-design-2026-12-11.md`, ATTACK its attack, EXP the experiments report, PLAN
`run-face-immovable-2026-12-11.md`, LANE the pinning lane's local branch at `46ffa221e`
with its report, AVIAN the fork's `src/dynamics`. LOG is LANE's fixture 3 run, bay-1
`tmp/heap_probe.txt`: not in git, gone when the bay is released; its table equals the committed
`fixture-3-table.md`. Step 31.25 ms (READ DESIGN). KL1: a pinned piece moves against its supports.
KL2: a verdict changes with the tank at rest. KL5: a flip steps the hull by more than one station's
law, 388 N·s (READ LANE).

**Outcome (the owner's go, 2026-12-16; the readings are LANE's report).**
- **(a) lands alone.** Its named gap is the stop's press, which the verdict does not read.
- **(b), as built, is refuted and reverted.** It read a press of unknown size by its direction, so
  the press had to be returned at every size, and a piece's weight never counted. The stop then
  freed the pieces it slants on and, through its share passed down, those below. With the hull
  still, verdicts changed 219, 162 and 126 times, and pivot-1 was awake at 15 s (MEASURED).
- **The anvil** stays a known gap for the drive-through.
- **ADR-0041's amendment stays with (c),** which goes to the owner first.
- **How to read the stop's real press** is being designed on paper, for the owner, apart from this
  note.

## 1. Verdict: the chain stacks

- **Three builds, three new failures (READ LANE).** Slice 1 stopped on the stack. Fix round 1
  cleared the stack's lines only by shoving the hull 0.64 m off it, and launched the hull off the
  heap at 10.5 to 27.6 m/s. The run-face change cleared those; the heap now flips 182 to 2,326
  times a run with the tank at rest, and two of three runs never sleep (MEASURED LANE).
- **Each build changed the law beyond its design (READ LANE).** The cold restart both ways (kept),
  touching-only rests (reverted), the stroke datum (built, then deleted), `assign`, slices meeting
  pieces, the stance. The report asks for five more: a stop slope whose rate is `Unknown`, the
  stop's press in the wrench, a hand-over at one value, a narrower cold restart, the chain's order
  in its rows.
- **Its behaviour is not explained.** LANE's own words: "not separated", "cause not traced".

**What LOG shows (MEASURED, LANE's run, counted here).** The six runs hold 7,200 verdict changes.
The probe prints the 1,616 past KL5's line, so the next four counts are of the large ones.
- 778 are undone by the same piece one step later (48 %).
- 1,536 are between pinned and freed. At 1,239 of them (81 %) the step's pinned count moves by two
  or more: a flip takes its chain with it.
- A freed piece with no stop row on it hands the hull a median 0.18 of what it handed pinned the
  step before (quartiles 0.11 to 0.36, n 471).
- 592 have a stop row on the piece; 1,024 have none.
- **The tail of pivot-1 is a clock.** The hull moves under 0.010 m/s. Every sixth step (t932, 938,
  944, 950, 956) one piece is freed for one step and takes two below it (19 pinned, 16, 19). No
  stop row is on it. Pinned, the support hands the hull 727 to 735 N·s a step; freed, the run's
  rows hand it 83 to 87. The 645 N·s missing is 0.011 m/s on 57 t (DERIVED): the hull's whole
  motion there.

**Reading.** The verdict reads poses, velocities, reported points and station loads, nothing else
(READ LANE `pin.rs`, `gather` and `judge`). In that tail the loads repeat within 1 % (DERIVED), so
the likeliest input to change is the pinned pieces' own state: KL1, on 6,891 to 11,251 piece-steps
a pivot run (MEASURED LANE). In the same tail 12 to 15 pinned pieces a step pass its allowance, the
worst sliding 0.10 to 0.28 mm a step across a fixed or pinned support (MEASURED LOG, t930 to
t945). That is the travel of 0.2 to 0.6 m/s² over one step from rest (DERIVED).
- **A pinned piece is held by one velocity write a step** (READ `pin.rs`, `commit`). Between
  writes it is a solver body: rank changes a row only between unequal ranks, and fixed matter
  outranks every rank (READ AVIAN `solver/contact/mod.rs:158-186`,
  `solver/solver_body/mod.rs:466-470`). Gravity, the ground's rows and other pinned pieces' rows
  move it.
- **Its rows do not hold the press.** The press goes to the chain's ends, so its rests feel its
  weight alone. Where the press was what wedged it, it creeps until the verdict loses it. Freed,
  the face presses it back into rests as stiff as its own mass times ω² (READ ATTACK §3, which
  predicted a cycle), and it is pinned again. Which point drops out was not traced here.

The five asks patch around this. Four make one quantity equal on both sides of a flip; the fifth
orders the rows inside a chain. None holds a pinned piece on fixed matter, where the tail's creep
is, and pivot-1's clock runs with the hull still, no stop row and steady loads.

## 2. The statement

> **Held means held.** A loose piece under the track is held or it is not.
> - *Held*, it is ground for the step. Nothing moves it against its supports. Every face of the
>   track meets it as it meets ground, and its press goes to its chain's ends.
> - *It is held exactly when* reactions at its rests can return every press on it.
> - *Not held*, it yields as an ordinary body, and the belt's face gives it no more than the press
>   it was judged with.

This is the owner's sentence and DESIGN's ("part of the ground", "the solver cannot move it"),
taken literally. LANE departs from it in three places:

| | The statement | LANE (READ) | What fires (MEASURED LANE and LOG) |
|---|---|---|---|
| a | *Still.* Nothing moves a held piece | a dynamic body one rank up, stopped once a step | KL1; the six-step clock |
| b | *Every press, any reactions.* | stations, weight and momentum; one split; rests below its centre | 182 to 659 piece-steps freed under a station at rest; stop-led kicks to 36,784 N·s |
| c | *One press.* | pinned: the support's patches. Free: `k' × link × deepest overlap`, on the stations that own one of the pair's reported points | the 0.18; 1,170 support-led flips |

**What it deletes.**
- **From main**, as LANE's diff already has it (READ `git diff --stat main...`): the fork's
  compliant contact (25 fork lines, MEASURED LANE), `avian_ext/compliance.rs` (162 lines),
  `tests/avian_compliant_contact.rs` (286), `soft_run.rs` (1,118) for `run_face.rs` (441), the cap
  `StandIn` (#434), `rubble.rs`'s clause and ADR-0041's layer boundary.
- **From LANE:**
  - the pinned piece as a solver body: its rows on fixed matter and on other held pieces carry
    nothing, so the cold restart toward them, the equal-rank push-out and the probe's push-out
    allowances (0.356 and 0.196) go, and KL1 reads zero;
  - `run_face::bound`'s own evaluation of the law: it takes the loads the verdict used
    (`forces::SideReading::loads`);
  - "free" as "this split failed": `pin::answer`'s cascade stays as the split, not as the verdict;
  - DESIGN §1's "pinned pieces are equals, so its own rests answer its weight".
- **Never built:** the five asks. The stop's last slope stays a fork (formulation 5).

## 3. Formulations considered

1. **Finish the list: the five asks, each its own mechanism.**
   *Attack:* one is an `Unknown` number, which authored today is tuned. All five leave the flip in
   place, and LOG's clock needs none of their subjects. A fourth fix round.
2. **Back to the solver: main's compliant run on one budget, the rests stiffened by their load.**
   *Attack:* measured twice. BUILD-B threw pieces at 50.8 and 59.1 m/s against 8.9 and 7.3
   (MEASURED there); E4 left the board bouncing inside the bricks at 1.5 to 3.8 m/s (MEASURED
   EXP). The cause stands: one station's 12.4 kN (READ DESIGN) sinks the 3.7 kg eighth 147 mm
   into a piece and 37 mm into the ground (DERIVED: load over mass × ω²). It also drops the
   owner's pinning decision.
3. **Hold whatever a station bears on, with no test.**
   *Attack:* DESIGN's absurd ends: the hull on a chunk on edge, a stack standing when stepped on
   outside its span, a falling piece hung in the air. It is the statement's (a) without (b).
4. **A hold with memory:** a pinned piece stays pinned until a release test fails ("frozen stays
   frozen", or a hysteresis band).
   *Attack:* the ban's last item, as the owner reads it. It hides the cycle and keeps its cause.
   Under (a) it is not needed: a held piece's inputs do not change, so a memoryless verdict repeats.
5. **Every press a law: the stop as the support law's last slope.**
   *Attack (READ PLAN §4):* its rate is `Unknown`, it changes every hard landing, and the explicit
   step bounds it under 233 MN/m (DERIVED there). It is not needed either. Held, a piece meets the
   stop as ground does, rigid by Avian. For the verdict, reactions with no tension inside friction
   cones form a convex cone: if the known press and a unit press along the stop can each be
   returned, so can any mix of them (DERIVED). A press of unknown size needs only its direction.
6. **Held means held** (section 2).
   *Attack:* a held piece keeps the overlap it was caught with until release. It is an anvil to a
   second tank until "every press" covers strikers. (b)'s test holds a wedge that Coulomb friction
   would let slide. It is still two states, so a real yield still steps the hull.

## 4. The pick: formulation 6, built in the order a, b, c

**(a) first, because it is the cheapest and the only one LOG's clock needs.** (b) follows only if
pieces still lie freed under a station at rest. (c) lands with DESIGN's slice 2.
- (c) cannot make a free piece that holds hand its load over at one value: its rests give
  (formulation 2). That case is (b)'s. (c) only stops two evaluations of one law disagreeing.

**The cheapest check that could refute it: arm A.**
- **What:** on LANE's tip, in the bay, nothing landing. `pin::commit` also writes `LockedAxes`: all
  six locked for a piece pinned this step, none for one released. Every loose piece carries the
  component from spawn, as it carries its rank (ADR-0014). About 20 lines (my estimate).
- **Why that is Avian's own mechanism (READ AVIAN):** a dynamic body's locked axes zero its
  velocity increments, gravity included (`integrator/mod.rs:316-322`), and its inverse mass and
  inertia in every row (`solver/solver_body/mod.rs:487-549`). Both are read each step
  (`solver/solver_body/plugin.rs:246-265`). So the piece moves only at the velocity the pin writes.
  A lock is not among the wake triggers LANE read (`solver/islands/sleeping.rs:635-661`). Whether
  a lock change recomputes mass was not read.
- **Also print, changing no law:** which gate frees a piece (`fit`, `answer`, a freed support) and
  its rest count, so the same run names the point that drops out.
- **Run** `heap_probe`, six runs of 10 to 35 s (MEASURED LANE), then fixtures 1 and 2. **Refuted
  if,** with the hull under LANE's rest line of 0.05 m/s, verdicts still flip by the hundred in a
  run; or pivot-1's six-step clock survives; or a pivot seed is awake at 15 s.
- **Absurd on the way:** a released piece faster than today's fastest, 7.07 m/s (MEASURED LANE);
  a rise past the fixed heap's 0.94 m (MEASURED, READ DESIGN).

**Predicted effects of (a).**
- **Single pieces:** held from touch to the end, as now (224 steps, MEASURED LANE). The board's
  creep while pinned (0.0027 mm a step) and the first-step sink (0.08 to 0.30 mm) read zero. The
  hull parks 0.621 to 0.623 mm over rest, as over the fixed board. *Absurd:* a park height off
  the fixed board's by more than the jitter (0.0050 mm sd).
- **The stack:** all three held from touch, as now (286 steps). The board no longer sinks 0.33 mm
  at the pin, so the park pose (72.4 mm, 2.57°) moves by tenths of a millimetre.
  *Absurd:* the 0.64 m shove back; a verdict change once parked.
- **The chunk on end:** topples with no verdict, lands, held from its first bearing until the run
  leaves: two changes, as now. The kick the step after the pin (369 to 449 N·s) stays until (c).
- **The heap:** no verdict changes while hull and held pieces are still, and all three pivot seeds
  sleep. Pieces stay held, so the rise lands above today's 0.19 to 0.26 m and under the fixed
  heap's 0.94 m. KL5 still fires by its letter while driving: a real yield steps the hull by that
  piece's stations' law, as a ledge does (2,129 to 2,761 N·s, no flip: LANE's static chunk).

**Server cost (DERIVED).**
- **(a):** two component writes for each piece whose verdict changes. No saving is claimed.
- **(b):** one more six-unknown solve for each piece the split frees: 1.1 to 1.5 a step at rest
  (DERIVED: 182/162 to 634/414, MEASURED LANE) at 22 to 31 µs (READ DESIGN §8): under 47 µs.
- **(c) and "every press":** at most one more solve a judged piece. 33 pieces at most are judged
  in a step (MEASURED LOG): 1.0 ms at worst.
- **Together:** on the pin's 75 to 209 µs mean (MEASURED LANE, edit profile, three worlds at
  once), under DESIGN's proposed 1.6 ms line, 5 % of the 31.25 ms tick. Unknown on the host.
- **The larger item is sleep.** A heap that never sleeps is solved every tick. LANE timed the pin,
  not the pile.

**Risks.**
1. **The lump (DESIGN risk 1).** More pieces hold, and hold rigidly. The ride moves toward the
   fixed heap's, and beaching may come more often. The owner's eye decides.
2. **A release pop.** A held piece keeps its overlap. Released, Avian pushes it out at up to 4 m/s
   inside a substep (READ AVIAN `solver/plugin.rs:595`); a lone row leaves no momentum (READ PLAN
   §1), opposed rows may. Arm A's second absurd end reads it.
3. **The anvil (DESIGN risk 4)** stays until "every press" covers what strikes a held piece.
4. **One piece at a time.** Pieces that hold only each other are judged apart, by centre height.
   If the gate print shows them, the next step is one solve for the group: larger, and unpriced.
5. **The lock in sleep and wake** is read, not run. LANE's four sleep tests are the guard.

## 5. What the owner must decide

1. **Still, literally?** For the step a held piece does not settle, even under its own weight, as
   a frozen piece does not. LANE keeps it a body. *My pick: literal.*
2. **Held unless nothing can hold it?** (b) holds more pieces, so the heap rides stiffer. The
   other reading keeps freeing pieces that could hold. *My pick: build (b) only if arm A leaves
   pieces freed under a station at rest.*
3. **One press, by which law?** ADR-0041: a link takes `k' × link` whatever width a piece covers.
   The sampled support gives a column its share, and LANE already reads a pinned piece so (loose
   and fixed boards park alike). *My pick: the support's; the sentence leaves ADR-0041.*
4. **The anvil at the checkpoint.** Accept it for the drive-through, or hold (a) until "every
   press" is built. *My pick: accept it, stated as known.*
5. **If arm A is refuted,** the next candidate is a hold with memory, which needs a ruling on the
   ban's last item. I would bring that back with the gate print's finding, not patch.
6. **LANE meanwhile:** no fix round on the five asks; LOG copied out of the bay before release.
