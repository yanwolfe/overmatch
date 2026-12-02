# Rest per piece: the re-count (2026-12-02)

Subject: the game's building-destruction model, game state only. Loose pieces of felled buildings
are server bodies that are awake, asleep or held static ("frozen"). This re-count runs the first
measurement of NOTE's recommendation: the push term's unit, a hold simulation in two arms, and a
census of the causes of moving loads. It counts and reports; it builds no remedy, and the counting
code is TEMPORARY: it lives on this lane branch and never merges.

**Labels.** Every number is MEASURED (workload, run, window) or DERIVED (inputs named). Reports, all
in `.agents/scratch/`:

| tag | file |
|---|---|
| NOTE | `awake-rubble-second-look-2026-12-02.md` |
| COUNT | `rest-per-piece-counts-2026-12-02.md` |
| DESIGN | `rest-per-piece-design-2026-12-02.md` |

Avian paths are under `vendor/avian3d-0.8.0-overmatch/src/`. The server runs 32 ticks a second with
six substeps.

## The answer

W1 is `scripts/aws/drive/e3-junction-shuttle.json`, the full 600 s of wall clock: two tanks shuttle
through junction rubble. W3 is `rest-per-piece-recount/fell-0074.json` (COUNT's W3): house_0074
felled at 10 s, two tanks shuttling 117 m or more away. The window is the ticks with at least one
awake piece. Shares are of awake piece-ticks over the whole window.

| go line (NOTE, word for word) | result | reading |
|---|---|---|
| "*Build (a)* if arm M holds 0.50 or more of W1's awake piece-ticks over the whole window. DERIVED: the bar needs s = 0.44 for two working tanks, divided by an assumed 0.9 for a held piece's remaining cost." | arm M holds 0.507–0.513 (MEASURED, W1, five runs, whole window); W3 0.832 | **met**, by 0.007 to 0.013 |
| "*Stop* if arm M holds under 0.40: no per-piece hold is built in any form, and the answer is (e), (d) and then (f)." | 0.507–0.513 | not met |
| "*Between:* wait for the source law's junction numbers and count again on that build." | – | not met by the letter; met under two open readings (below) |
| "*Arm P* is the fallback only if the owner declines the slow press, and only if it holds 0.50." | arm P holds 0.432–0.439 (W1, five runs); W3 0.582 | **not met**: arm P is no fallback |
| "*b1, b2, b3:* a cause earns a fix if it is present at half or more of the push changes over the intended threshold, or of the rested pieces' timer resets. Under that, it gets an upstream draft if it is a defect and no patch." | each of the three, read literally, is present at 0.85 to 1.00 of both event kinds in both workloads | **all three earn a fix by the letter**; the letter cannot tell them apart (below) |

**Verdict: go on the first gate, by the letter, with a margin thinner than the note's open
readings.** Arm M as defined (movers are bodies whose `SleepTimer` is zero) holds 0.507–0.513 of W1.
Three readings the note leaves open move it:

| reading | W1 held share | effect |
|---|---|---|
| arm M as defined | 0.507–0.513 (five runs) | go |
| a driven tank a mover at any timer, as NOTE intends (`m_tank`) | 0.508–0.512 (two runs) | go |
| every body whose timer is at most one step a mover (`m_step`) | 0.497–0.503 (five runs) | between, at the line |
| a held support's thaw thaws what it holds, as today's freeze reads support (`m_cascade`) | 0.469–0.475 (four runs) | between |

A run's whole-window share depends on how far it gets in 600 s of wall clock (section "Repeats"),
which moves arm M by 0.006, as much as the margin.

**b1, b2, b3 by the letter all earn a fix**, because each is present at most rested piece-ticks
whatever happens (the go line has no base rate). Read against the base, and at the event's own
size where the cause has one:

- **b1** (friction warm start in a turned basis): the impulse it misapplies reaches m · v_r at 0.21
  of W1's push changes and 0.20 of its resets (base 0.03); W3 0.07 and 0.01. Under half: by that
  reading a defect with an upstream draft and no patch.
- **b2** (cold points on persisting pairs): a cold point ending loaded, this tick or the one before,
  at 0.84 of W1's push changes and 0.80 of its resets (base 0.45); W3 0.72 and 0.54. With new or
  UNKNOWN ids, 0.65 and 0.57 in W1 (base 0.27). Over half at W1's push changes under each of these
  readings. By points its largest source in W1 is Avian's own matching gate, but by pieces that gate
  is present at only 0.24 of W1's push changes (base 0.13).
- **b3** (point selection): the point set changed this tick or the one before at 0.89–0.90 of resets
  (base 0.75–0.78); for single chunks on the ground, their points on fixed matter at 0.67–0.71
  (base 0.52–0.60). Over half under both readings, with the least lift of the three.

The second and third gates (the switch tick, the switch probe) were not run, as briefed. A hold
simulation changes nothing in the world, so neither the cost of a switch nor what a switch does to
its neighbours' contacts is in these numbers; those gates exist for exactly that.

**The census's largest cause** is points that start a tick cold and end it loaded: in W1 a rested
piece has one at 0.84 of push changes and 0.80 of timer resets (this tick or the one before),
against 0.45 of all rested piece-ticks. By points, the largest source of those in W1 (0.64) is
Avian's narrow phase skipping warm-start matching on any pair of more than four manifolds; in W3 it
is feature ids new to the pair (0.41). The turned friction basis (b1) is present at almost every
rested piece-tick, but the impulse it misapplies reaches a push change's own size at only 0.21 of
W1's push changes and 0.07 of W3's.

## The unit

**What was wrong.** COUNT read the push as `ContactPair::total_normal_impulse`, which is about twice
the normal impulse a contact delivers in a tick. MEASURED, read:

- `ContactNormalPart::solve_impulse` (`dynamics/solver/contact/normal_part.rs`, 143–206) clamps the
  substep's accumulated impulse and then adds that accumulated value, not the increment, to
  `total_impulse` (line 202: `self.total_impulse += new_impulse;`).
- It runs twice a substep: `solve_contacts::<true>` in `SubstepSolverSystems::SolveConstraints` and
  `solve_contacts::<false>` in `SubstepSolverSystems::Relax` (`dynamics/solver/plugin.rs`, 161 and
  165). `apply_restitution` adds its increment once more, only above the restitution threshold
  (`dynamics/solver/contact/mod.rs`, 470).
- `store_contact_impulses` (`plugin.rs`, 1058) copies `total_impulse` into
  `ContactPoint::normal_impulse` (line 1085); `ContactPair::total_normal_impulse` sums those.
- The momentum a substep delivers through a point is its post-relax accumulated impulse less what
  warm starting did not re-apply, `I_s − (1 − w) I_{s−1}`, with `w` = `warm_start_coefficient` =
  1.0 (`plugin.rs`, 596): so `I_s`. A steady contact therefore reads Σ_s (I_s,biased + I_s,relax) ≈
  2 Σ_s I_s. `src/contact_transfer.rs` reads `I_s − (1 − w) I_{s−1}` after every relax pass, normal
  and friction, as one vector into the other body.

**Proof, MEASURED** (every point of an awake piece carrying normal momentum; W1 run d, W3 run g):

| | W1 | W3 |
|---|---|---|
| points | 88.2 M | 6.10 M |
| Σ `total_impulse` / Σ `contact_transfer` normal momentum | 1.996 | 2.001 |
| the same over rested pieces | 1.997 | 2.001 |
| per point, ratio in 1.9–2.1 | 0.745 | 0.740 |
| per point, ratio in 1.5–2.5 | 0.917 | 0.931 |

A point's ratio leaves 2 where its biased and relaxed accumulated values differ. So half of
`total_normal_impulse` is `contact_transfer`'s normal part to 0.2 %. NOTE names "`contact_transfer`'s
momentum reading, or ... half of `total_normal_impulse`" as one quantity; they are not: the first
carries friction, the second does not. Arm P reads the first; `p_normal` reads the second.

**Against mass × rest speed** (MEASURED; rested pieces whose touched bodies are all rested or fixed;
share of piece-ticks whose push changed by at least m · v_r, one net vector per piece):

| push read as | W1 | W3 | NOTE's DERIVED value |
|---|---|---|---|
| COUNT's term, Σ\|ΔJ\| per pair, J = `total_normal_impulse` | 0.322 | 0.439 | 0.34 / 0.44 as counted |
| half of that, Σ\|ΔJ\| | 0.170 | 0.235 | 0.18 / 0.24 |
| net, half of `total_normal_impulse` | 0.062 | 0.072 | 0.065 / 0.073 |
| net, `contact_transfer` normal part | 0.062 | 0.074 | – |
| net, `contact_transfer` momentum (arm P) | 0.067 | 0.079 | – |

NOTE's derived figures hold to ±0.01.

## The two arms

Hold simulation as COUNT ran it (`FREEZE_PIECE_BUDGET` 8 a tick, a thawed piece held again no
sooner than `TimeToSleep`, 16 ticks), with the movers and thaw causes NOTE gives. "Held" pieces stay
dynamic in the world. Switches are holds started plus holds thawed in a tick. Hold lengths are of
holds a cause ended. Thaw causes are shares of thaws; a thaw can have two.

### W1

MEASURED, W1 run d (18,744 window ticks, 585.8 s; 520 awake pieces a tick on average, peak 1,217):

| arm | held | first half | second half | hold median / p90, ticks | switches a tick, mean / p99 | ticks with a switch | thaws a held piece-second | thaw causes |
|---|---|---|---|---|---|---|---|---|
| **M**: no push test, movers at timer zero | **0.513** | 0.442 | 0.563 | 11 / 149 | 7.0 / 37 | 0.80 | 0.35 | reach 0.98 (a tank's 0.17), moved, no cause 0.02 |
| M, budget lifted | 0.558 | 0.483 | 0.611 | 10 / 132 | 8.3 / 72 | 0.77 | 0.38 | reach 0.98 (a tank's 0.17), moved, no cause 0.02 |
| M, every tank a mover (`m_tank`) | 0.512 | 0.441 | 0.563 | 11 / 153 | 6.8 / 36 | 0.80 | 0.34 | reach 0.98 (a tank's 0.15), moved, no cause 0.02 |
| M, movers at timer ≤ one step (`m_step`) | 0.502 | 0.432 | 0.552 | 13 / 152 | 7.0 / 37 | 0.81 | 0.36 | reach 0.98 (a tank's 0.15), moved, no cause 0.02 |
| M, a held support's thaw thaws what it holds (`m_cascade`) | 0.475 | 0.405 | 0.524 | 9 / 113 | 8.2 / 37 | 0.84 | 0.46 | reach 0.69 (a tank's 0.09), support 0.32, moved, no cause 0.01 |
| **P**: M + push test, `contact_transfer` momentum, net | **0.439** | 0.375 | 0.484 | 5 / 83 | 9.1 / 34 | 0.89 | 0.57 | reach 0.57 (a tank's 0.10), push 0.44, moved, no cause 0.01 |
| P, budget lifted | 0.497 | 0.422 | 0.550 | 5 / 75 | 11.1 / 70 | 0.89 | 0.60 | reach 0.60 (a tank's 0.11), push 0.42, moved, no cause 0.01 |
| P, normal part only (`p_normal`) | 0.460 | 0.395 | 0.505 | 6 / 96 | 8.6 / 35 | 0.89 | 0.50 | reach 0.65 (a tank's 0.11), push 0.37, moved, no cause 0.01 |
| COUNT's rule, as COUNT ran it | 0.309 | 0.272 | 0.335 | 3 / 38 | 11.3 / 30 | 0.91 | 1.05 | reach 0.29 (a tank's 0.05), push 0.73 |

Of arm M's 75,526 hold ends, 0.279 were the island sleeping (arm P: 0.195 of 94,655); those censor
a hold rather than thaw it. COUNT measured 0.270 for its rule on W1 at dded36f91; on b2862a2b7 the
same rule holds 0.309. Which change between them moved it was not chased.

### W3

MEASURED, W3 run g (1,223 window ticks, 38.2 s; 730 awake a tick, peak 795). No tank comes near,
so `m_tank` is arm M:

| arm | held | first half | second half | hold median / p90, ticks | switches a tick, mean / p99 | ticks with a switch | thaws a held piece-second | thaw causes |
|---|---|---|---|---|---|---|---|---|
| **M**: no push test, movers at timer zero | 0.832 | 0.700 | 0.950 | 43 / 387 | 5.2 / 24 | 0.74 | 0.12 | reach 0.87, moved, no cause 0.13 |
| M, budget lifted | 0.845 | 0.727 | 0.951 | 41 / 375 | 5.5 / 39 | 0.72 | 0.12 | reach 0.87, moved, no cause 0.13 |
| M, movers at timer ≤ one step | 0.795 | 0.666 | 0.910 | 32 / 244 | 8.0 / 34 | 0.85 | 0.20 | reach 0.93, moved, no cause 0.07 |
| M, a held support's thaw thaws what it holds | 0.765 | 0.624 | 0.891 | 27 / 201 | 9.3 / 33 | 0.88 | 0.25 | reach 0.42, support 0.56, moved, no cause 0.05 |
| **P**: M + push test, `contact_transfer` momentum, net | 0.582 | 0.429 | 0.719 | 6 / 89 | 13.6 / 32 | 0.93 | 0.49 | reach 0.23, push 0.76, moved, no cause 0.02 |
| P, budget lifted | 0.715 | 0.595 | 0.822 | 5 / 89 | 15.5 / 38 | 0.93 | 0.45 | reach 0.21, push 0.77, moved, no cause 0.03 |
| P, normal part only | 0.709 | 0.533 | 0.867 | 8 / 134 | 11.3 / 32 | 0.93 | 0.33 | reach 0.29, push 0.69, moved, no cause 0.03 |
| COUNT's rule, as COUNT ran it | 0.186 | 0.188 | 0.184 | 2 / 25 | 14.6 / 24 | 0.93 | 1.70 | reach 0.08, push 0.92 |

COUNT measured 0.186 for its rule on this workload; the re-count reproduces it on main's tip. Of
arm M's 2,815 hold ends, 0.031 were the island sleeping, which censors a hold rather than thawing
it.

### Repeats

- **W3:** runs a–h, every `rest_count` line equal tick for tick between runs of one build (1,223 of
  1,223), and every arm's numbers equal across builds.
- **W1:** runs equal on every common tick: awake count, rested count, movers, sets, unit and every
  arm's holds and ends (pairs a–b, b–c and d–e; 18,462 to 18,518 common ticks a pair, none
  differing). They differ only in length: each run falls behind the wall clock by a different
  amount, so the window holds 18,462 to 18,755 ticks. The pile is most settled at the end, so a
  longer run reads a higher whole-window share. Arm M by run (window ticks): a 0.513 (18,755),
  b 0.507 (18,462), c 0.509 (18,562), d 0.513 (18,744), e 0.508 (18,518). Runs a–c are earlier
  builds of the same counting code without `m_tank` and the census's origin split; `m_cascade`
  starts at run b.

### Same world

One W3 drive of unmodified main (b2862a2b7, same profile and features) against the counting builds,
every recorder row's non-timing field (179 a row: everything but keys ending `_us` and
`elapsed_s`; `same_world.py rows`). MEASURED:

- final counting build, run g: 4,335 common rows, none differing.
- final counting build, run h: the 44 start-up rows below differ, nothing else.
- an earlier build, run a: 4,399 common rows, none differing.
- Any two drives of W3, counting or not, either match on every row or differ on the same 44
  start-up rows (rows 1–164, before the felling), in broad-phase candidates, belt samples and
  colliders added: main against run a, none; run a against run b of one build, those 44. That is
  start-up order between runs, not counting. Counting changes no result.

## The census

On rested pieces (`SleepTimer` at `TimeToSleep`), surface-speed contacts left out; a point between
two rested pieces counts once for each. A point is cold when its warm-start normal and friction
impulses are both zero; a pair persists when it had a constraint at the end of the last step.
MEASURED, W1 run d and W3 run g.

### Friction axes

For each warm point on a persisting pair, its last-step axes are found by matching its warm-start
bits to the impulse the pair's points ended the last step with (no warm point went unmatched in
either workload). The impulse misapplied is `t₁(e₁,now − e₁,last) + t₂(e₂,now − e₂,last)`: what
`warm_start` applies minus what was solved. It acts in the first substep only.

| | W1 | W3 | uniform random axis (DERIVED) |
|---|---|---|---|
| warm points | 80.2 M | 7.44 M | |
| axis turned < 1° | 0.030 | 0.010 | 0.006 |
| 1–10° | 0.154 | 0.082 | 0.050 |
| 10–45° | 0.263 | 0.229 | 0.194 |
| 45–90° | 0.169 | 0.218 | 0.250 |
| 90–135° | 0.147 | 0.210 | 0.250 |
| ≥ 135° | 0.238 | 0.252 | 0.250 |
| misapplied ≥ 0.3 × the point's substep normal impulse | 0.422 | 0.603 | |
| misapplied ≥ 1 × the point's substep normal impulse | 0.064 | 0.114 | |
| misapplied ≥ 0.1 × the piece's substep weight | 0.239 | 0.358 | |
| misapplied ≥ 1 × the piece's substep weight | 0.016 | 0.005 | |

A rested piece's friction axes turn about as if drawn at random each tick in W3, and a little less
in W1. Summed over a rested piece's points, the net impulse misapplied reaches 0.1 m · v_r on 0.34
(W1) and 0.60 (W3) of rested piece-ticks, and m · v_r on 0.026 and 0.008.

### Cold points on persisting pairs

Each cold point is put under one origin, first match: its pair has more than four manifolds, which
Avian's narrow phase never matches (`collision/narrow_phase/system_param.rs`, 976:
`if contacts.manifolds.len() <= 4 && self.config.match_contacts`, beside upstream's TODO "This
condition is pretty arbitrary, mainly to skip dense trimeshes"); an UNKNOWN feature id, which the
game's `match_pair` matches by distance; feature ids the pair did not have at the end of the last
step; ids it had, every such point ending the last step with no impulse; ids it had with an impulse
(a warm start lost some other way). "Loaded": the point ends the tick with at least 0.1 of its
piece's weight over one substep.

| | W1 | W3 |
|---|---|---|
| cold points on persisting pairs | 101.9 M | 8.32 M |
| share of all points on persisting pairs | 0.560 | 0.528 |
| origin: a pair of more than four manifolds | 0.267 | 0.059 |
| origin: an UNKNOWN id, matched by distance | 0.128 | 0.144 |
| origin: ids new to the pair | 0.064 | 0.108 |
| origin: ids it had, ending with no impulse | 0.537 | 0.687 |
| origin: ids it had, ending with an impulse | 0.005 | 0.002 |
| end the tick with < 0.01 of their manifold's end impulse | 0.832 | 0.891 |
| end with ≥ 0.5 of it | 0.062 | 0.037 |
| end loaded | 0.077 | 0.046 |
| loaded, by origin: more than four manifolds | 0.185 | 0.155 |
| loaded, by origin: UNKNOWN id | 0.021 | 0.021 |
| loaded, by origin: new ids | 0.231 | 0.173 |
| loaded, by origin: ids it had, no impulse | 0.018 | 0.022 |
| loaded, by origin: ids it had, an impulse | 0.035 | 0.015 |
| of all loaded cold points: more than four manifolds | **0.642** | 0.198 |
| of all loaded cold points: UNKNOWN id | 0.035 | 0.066 |
| of all loaded cold points: new ids | 0.192 | **0.405** |
| of all loaded cold points: ids it had, no impulse | 0.129 | 0.330 |
| of all loaded cold points: ids it had, an impulse | 0.002 | 0.001 |

Most cold points are points that bore nothing last tick and bear nothing now. The ones that end
loaded come, in W1, mostly from pairs of more than four manifolds, and in W3 mostly from feature ids
new to the pair.

### Events

"Push change" is a rested piece whose net `contact_transfer` momentum changed by at least
m · v_r (arm P's term). "Reset" is a piece rested at the last count whose timer reads zero.
"Base" is the share of all rested piece-ticks with the same flag. W1: 847,342 push changes and
17,374 resets (0.93 a tick); W3: 69,518 and 626 (0.51 a tick).

| cause | flag on the piece | W1 push changes | W1 resets | W1 base | W3 push changes | W3 resets | W3 base |
|---|---|---|---|---|---|---|---|
| b1 | axes turned under a friction impulse (≥ 0.01 m · v_r misapplied, net) | 0.98 | 0.93 | 0.84 | 1.00 | 0.90 | 0.97 |
| b1 | misapplied ≥ 0.1 m · v_r, net | 0.86 | 0.66 | 0.34 | 0.92 | 0.50 | 0.60 |
| b1 | misapplied ≥ m · v_r, net | 0.21 | 0.20 | 0.03 | 0.07 | 0.01 | 0.01 |
| b2 | a cold point on a persisting pair | 0.99 | 0.99 | 0.99 | 1.00 | 0.99 | 1.00 |
| b2 | one ending loaded, this tick | 0.71 | 0.66 | 0.34 | 0.52 | 0.37 | 0.29 |
| b2 | one ending loaded, this tick or the one before | 0.84 | 0.80 | 0.45 | 0.72 | 0.54 | 0.45 |
| b2 | loaded, new or UNKNOWN ids, this tick or the one before | 0.65 | 0.57 | 0.27 | 0.52 | 0.33 | 0.29 |
| b2 | loaded, pair over four manifolds or ids that had an impulse, this tick or the one before | 0.24 | 0.06 | 0.13 | 0.03 | 0.01 | 0.03 |
| b3 | point set changed this tick | 0.84 | 0.81 | 0.65 | 0.74 | 0.81 | 0.67 |
| b3 | point set changed this tick or the one before | 0.90 | 0.89 | 0.75 | 0.85 | 0.90 | 0.78 |
| b3 | points on fixed matter changed this tick or the one before | 0.70 | 0.44 | 0.47 | 0.50 | 0.38 | 0.40 |
| – | single chunk on the ground | 0.88 | 0.60 | 0.74 | 0.92 | 0.53 | 0.74 |

Among resets of single chunks on the ground, the points on fixed matter changed this tick or the
one before at 0.67 (W1, base among such pieces 0.60) and 0.71 (W3, base 0.52).

Read against the base, the flags that rise most at both events are a point ending loaded after
starting cold (0.80–0.84 against 0.45 in W1) and, at its own size, b1 (0.20–0.21 against 0.03 in
W1). Resets fall on single chunks on the ground (0.53–0.60) less often than such chunks' share of
rested pieces (0.74).

## Choices made

Where NOTE leaves a choice, I took the simplest reading. What the other reading changes:

1. **Movers (arm M): bodies not static whose `SleepTimer` is zero after the step**, NOTE's words.
   NOTE also means a driven tank to be a mover at any speed; its timer is not always zero (below).
   `m_tank` adds every tank at any timer; `m_step` takes every body at one step or less.
2. **Arm P's push: `contact_transfer`'s momentum (normal and friction)**, the reading NOTE names
   first, as one net vector over the piece's contacts with awake bodies not held. Normal part only
   (`p_normal`): W1 0.453–0.460, W3 0.709.
3. **Support:** a recorded support thaws a hold when its collider goes, leaves its body, is disabled
   or turns sensor, is re-posed, reshaped or re-layered in place, or its body stops being static or
   is disabled; for fixed matter and today's frozen pieces, as `freeze` reads it. **A held support
   that thaws does not thaw what it holds unless it moves**, and then it is a mover. That is DESIGN's
   "a thaw does not run through the pile by touch". The other reading, today's freeze's "its body
   stops being static", is `m_cascade` (thaw at the next tick): W1 0.469–0.475, W3 0.765.
4. **Load:** game code's `Loads::pushed`. It reported nothing in either workload (MEASURED).
5. **A held piece the world moves with no thaw cause ends its hold** ("moved, no cause"). A built hold
   would keep it static; counting it as a thaw makes the held share conservative.
6. **Re-hold:** a thawed piece waits `TimeToSleep`, as Avian zeroes a woken body's timer. Budget: 8 a
   tick, longest timer first, then pose bits. Lifting it: arm M W1 0.553–0.558, W3 0.845.
7. **Present, for b1:** a warm point whose friction axes turned while it carried a friction impulse.
   The size reading (the net impulse misapplied on the piece reaches m · v_r, the event's own size)
   puts b1 under half everywhere: W1 0.21 of push changes and 0.20 of resets, W3 0.07 and 0.014, so
   b1 would get an upstream draft and no patch.
8. **Present, for b2:** a cold point on a persisting pair. Narrower readings in the event table.
9. **Present, for b3:** the piece's point set (own collider, other collider, the two feature ids of
   each point) changed on the tick or the one before, the census item's words. NOTE's b3 text reads
   it as a change of ground points at the rim: rows "single chunk on the ground".
10. **"The point's substep weight"** (census item 1) is undefined: a point carries no weight. I give
    the misapplied impulse over the point's own substep normal impulse and over its piece's weight
    in one substep (m · g · dt / 6).
11. **"On the ground":** touching a terrain heightfield collider. "Single chunk": a piece of one
    chunk.

## What looked wrong in the note

1. **"A driven tank, whose timer `commit_drivetrains` holds at zero at any speed" is false.**
   `track::sim::commit_drivetrains` runs in `SolverSystems::PostSubstep` and zeroes `SleepTimer` when
   `LastPass::at_rest` is false (`src/track/sim.rs`, 1469–1471). Avian's `update_sleeping_states`
   runs after it, in `PhysicsStepSystems::Sleeping` (`schedule/mod.rs`, 101–102), and adds `dt` when
   the tank passes the rest test (`dynamics/solver/islands/sleeping.rs`, 236–290). A driven tank
   under the rest speeds reads one step. MEASURED, tank-ticks zero / one step / more: W1 run d
   35,365 / 2,123 / 0; W3 run g 2,320 / 126 / 0. Arm M as defined misses a tank as a mover on 0.057
   (W1) and 0.052 (W3) of tank-ticks; adding them back (`m_tank`) moves W1's held share by −0.001.
2. **The two push readings are not one quantity** (section "The unit"): the normal parts agree to
   0.2 %; `contact_transfer`'s momentum also carries friction, and that moves arm P's held share by
   −0.02 (W1) and −0.13 (W3) against the normal part alone.
3. **The b go line has no base rate.** Each cause, read literally, is present at most rested
   piece-ticks whatever happens: a cold point on a persisting pair at 0.99 of them in both
   workloads, a changed point set at 0.75–0.78, a turned axis misapplying at least 0.01 m · v_r at
   0.84–0.97. So all three pass, and passing says nothing about cause. What discriminates is the
   event share against the base share, given in the event table.
4. **NOTE's list of where points go cold misses the largest source under tanks.** It names
   `recycle_distance` 0.0, `match_pair`, `reduce_contacts` and the fork's pruning. Avian's narrow
   phase also skips matching for any pair of more than four manifolds, so every point of such a
   pair starts cold every tick: 0.64 of W1's loaded cold points on rested pieces, 0.20 of W3's. It
   is upstream's code, under upstream's own TODO. Most cold points of any origin are points that
   bore nothing last tick and bear nothing now (0.54 in W1, 0.69 in W3).
5. **The forecast held.** NOTE forecast 0.48–0.58 for (a) and 0.40–0.51 for (a2) on W1; MEASURED
   0.507–0.513 and 0.432–0.439. It forecast holds of about 3.7 s for (a); arm M thaws 0.35 times a
   held piece-second in W1, so a hold lasts about 2.9 s before a thaw (DERIVED: the inverse), and
   the median thawed hold is 11 ticks.
6. NOTE's doc-comment finding stands: `ContactPair::total_normal_impulse` and
   `total_normal_impulse_magnitude` say "To get the corresponding force, divide the impulse by the time
   step" (`collision/contact_types/mod.rs`, 241–256), which gives twice the force.

## Unknowns

- What a real switch does: the cost of a tick that switches pieces, and whether held pieces unsettle
  their neighbours' contacts (NOTE's second and third gates, not run).
- Whether the turned friction basis causes the creep: the census measures its presence and size,
  not its effect. NOTE's A/B of b1 on W3 was not run.
- Where new feature ids come from: the narrow phase's feature choice, `prune_points`, the fork's
  bearing-first pruning or the game's `reduce_contacts`. Not split.
- Which pairs have more than four manifolds (a piece on terrain, a piece on a tank, a piece on a
  mesh): not split.
- Why two W3 drives differ in their first 164 recorder rows (start-up order); it does not reach the
  pile.

## Re-running

On this branch, built with `scripts/serial-cargo build --features dev_ui,bitprobe --bin
overmatch-server --bin overmatch`, each drive with `python3 scripts/aws/drive_price.py local
<workload> --out <dir> --bin <dir with both binaries>` under `OVERMATCH_UNATTENDED=1
OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1`. The server log carries one `rest_count {json}` line a
tick; `rest-per-piece-recount/analyse.py <server.log>` prints every table here as JSON, and
`rest-per-piece-recount/same_world.py rows|counts <log> <log>` makes the two comparisons. After the
runs, the event mask in `src/net/rest_count.rs` was rewritten as a fold for clippy; it sets the same
bits. A W3 drive of the committed build was not run: another agent's game held the machine.
