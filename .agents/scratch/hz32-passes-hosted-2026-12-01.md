# 32 Hz: six solver substeps against eight, on the hosted server

Pricing of the game server's physics tick while scripted tanks drive through buildings; game state
only. One hosted session on the two-core host (c7a.large server, c7a.large client machine), two
arms, three workloads, four rounds, one drive after another: 24 drives. Both arms run a 31.25 ms
tick; `hz32s6` solves six substeps of 5.208 ms, `hz32s8` eight of 3.906 ms (each server logs its
step line, read from every drive).

## The answer

1. **I would ship eight substeps on this evidence.** Six is cheaper where the two piles are alike,
   but it is the only arm that loses pieces through the ground, in every world it stepped.
2. **The solver costs what the substep count says (MEASURED):** 4.46 µs per constraint against
   5.94 in the junction rubble (−24.9 %, interval −25.6 to −24.3), 3.97 against 5.80 in
   house-and-hall (−31.5 %). Six over eight is −25 %.
3. **Per awake piece per simulated second (MEASURED):** junction rubble 1.66 ms against 1.95,
   −15.0 % (−15.9 to −14.1), on piles of the same kind. House-and-hall 1.93 against 1.85, +4.4 %
   (−1.2 to +10.0), and its park twin +6.1 % (5.3 to 6.9), on piles that are NOT alike (5).
4. **Capacity at budget (DERIVED, linear in awake pieces, each arm on its own pile):** junction
   rubble 611 awake pieces against 518; house-and-hall 531 against 576; park 534 against 588. At
   60 % of budget: 355 against 301; 309 against 334; 310 against 342.
5. **The arms stepped comparable worlds in the junction rubble only.** There the piles agree in
   kind (3.56 against 3.79 constraints per awake piece; chunks fallen 448 and 552 against 412 and
   492). In house-and-hall the hall lost 318 chunks at six substeps and 96 at eight, so six
   carries 328 awake pieces against 237 and a denser pile (3.66 against 2.83 constraints per
   piece): compare those two workloads per constraint, never by tick ms or late share.
6. **Pieces lost through the ground (MEASURED):** six substeps 1 per junction drive, 3 per
   house-and-hall drive, 2 per park drive; eight substeps 0 in all twelve drives. Six also shows
   one overlap of 1.56 m (junction, simulated second 13); its other deepest readings are 0.31 to
   0.46 m, like eight's 0.31 to 0.49 m.
7. **The pile sleeps once the tanks stop (MEASURED, park):** the tanks brake at 28 s; the last
   awake piece is at 35.8 s (six) and 37.0 s (eight); none is awake from then to 100 s. While the
   tanks keep driving (house-and-hall) 68 and 78 pieces stay awake to the end.

**What would change my mind.** (a) The lost pieces at six substeps turning out to be one cause
that another mechanism removes, or eight losing pieces too on other worlds: then six wins on its
solver price. (b) Play or captures showing the hall that stands at eight substeps (96 chunks
against 318, and 319 on the 64 Hz build in the earlier session) reads as wrong: this report does
not judge which is right. (c) A like-for-like heavy pile where six substeps' per-piece saving is
far from the junction's 15 %.

## Tables (9 to 30 simulated seconds)

Mean over the arm's four drives, lowest to highest drive in brackets. Budget 31.25 ms. MEASURED,
except capacity (DERIVED).

### junction-and-house-rubble

| arm | tick ms | late % | awake / tick | µs / awake piece | ms per awake piece per sim s | solver µs / constraint | cores in late ticks | capacity at budget | at 60 % |
|---|---|---|---|---|---|---|---|---|---|
| hz32s6 | 24.74 (24.66 to 24.85) | 12.8 (12.1 to 13.7) | 478 | 51.8 (51.6 to 52.0) | 1.66 (1.65 to 1.66) | 4.46 (4.44 to 4.48) | 1.30 | 611 (608 to 613) | 355 |
| hz32s8 | 26.12 (25.93 to 26.40) | 18.9 (16.7 to 21.3) | 429 | 60.9 (60.5 to 61.6) | 1.95 (1.94 to 1.97) | 5.94 (5.91 to 5.98) | 1.29 | 518 (512 to 522) | 301 |

### house-and-hall

| arm | tick ms | late % | awake / tick | µs / awake piece | ms per awake piece per sim s | solver µs / constraint | cores in late ticks | capacity at budget | at 60 % |
|---|---|---|---|---|---|---|---|---|---|
| hz32s6 | 19.80 (19.52 to 20.50) | 7.1 (6.5 to 8.3) | 328 | 60.4 (59.6 to 62.6) | 1.93 (1.91 to 2.00) | 3.97 (3.93 to 4.03) | 1.25 | 531 (512 to 539) | 309 |
| hz32s8 | 13.71 (13.45 to 14.00) | 0.8 (0.4 to 1.1) | 237 | 57.9 (56.8 to 59.1) | 1.85 (1.82 to 1.89) | 5.80 (5.78 to 5.81) | 1.17 | 576 (563 to 587) | 334 |

### house-and-hall-park

| arm | tick ms | late % | awake / tick | µs / awake piece | ms per awake piece per sim s | solver µs / constraint | cores in late ticks | capacity at budget | at 60 % |
|---|---|---|---|---|---|---|---|---|---|
| hz32s6 | 19.72 (19.58 to 19.93) | 7.1 (6.7 to 7.4) | 328 | 60.2 (59.8 to 60.8) | 1.93 (1.91 to 1.95) | 3.96 (3.94 to 3.98) | 1.25 | 534 (528 to 538) | 310 |
| hz32s8 | 13.43 (13.36 to 13.49) | 0.5 (0.4 to 0.7) | 237 | 56.7 (56.4 to 57.0) | 1.82 (1.81 to 1.82) | 5.78 (5.75 to 5.80) | 1.13 | 588 (585 to 591) | 342 |

"Cores in late ticks" is tick CPU time over tick wall time, summed over the late ticks; eight
substeps' hall figures rest on about 3 to 7 late ticks per drive. The idle tick is 1.33 to 1.40 ms
(six) and 1.37 to 1.45 ms (eight).

### Paired difference, hz32s6 minus hz32s8, per round

The two drives of a round ran one after the other on the same host pair. 95 % Student t over the
four rounds of ONE host session: it says how well this session repeats, not how hosts vary.

| metric | junction rubble | house-and-hall | house-and-hall-park |
|---|---|---|---|
| ms per awake piece per sim s | −0.293 (−0.314 to −0.272); −15.0 % | +0.081 (−0.021 to 0.183); +4.4 % | +0.111 (0.096 to 0.126); +6.1 % |
| µs per awake piece | −9.15 (−9.80 to −8.49) | +2.53 (−0.65 to 5.71) | +3.47 (3.00 to 3.95) |
| solver µs per constraint | −1.481 (−1.528 to −1.433); −24.9 % | −1.828 (−1.907 to −1.749); −31.5 % | −1.811 (−1.870 to −1.752); −31.4 % |
| narrow phase µs per pair | +0.054 (0.047 to 0.061) | −0.101 (−0.157 to −0.045) | −0.086 (−0.100 to −0.072) |
| tick ms | −1.37 (−1.65 to −1.10) | +6.09 (5.15 to 7.03) | +6.30 (6.13 to 6.47) |
| late share, points | −6.1 (−9.2 to −3.0) | +6.3 (5.2 to 7.5) | +6.6 (5.8 to 7.3) |
| awake pieces per tick | +49 (+11.5 %) | +91 (+38.4 %) | +91 (+38.4 %) |

### The worlds and behaviour (MEASURED)

Overlap and hull figures are read over the first 30 simulated seconds; lost pieces over the drive.

| workload | arm | chunks fallen, house / hall | constraints per awake piece | peak awake | deepest overlap m | mean overlap mm | points over 1 cm % | lost through the ground | hull vertical speed sd while driving m/s |
|---|---|---|---|---|---|---|---|---|---|
| junction rubble | hz32s6 | 448 / 552 | 3.56 | 722 | 1.557 | 5.24 | 9.2 | 1 | 0.044 |
| junction rubble | hz32s8 | 412 / 492 | 3.79 | 660 | 0.489 | 4.64 | 8.1 | 0 | 0.038 |
| house-and-hall | hz32s6 | 426 / 318 | 3.66 | 458 | 0.334 | 2.64 | 4.0 | 3 | 0.069 |
| house-and-hall | hz32s8 | 428 / 96 | 2.83 | 396 | 0.314 | 4.80 | 7.4 | 0 | 0.051 |
| park | hz32s6 | 426 / 318 | 3.66 | 458 | 0.334 | 2.64 | 4.0 | 2 | 0.069 |
| park | hz32s8 | 428 / 96 | 2.83 | 396 | 0.314 | 4.80 | 7.4 | 0 | 0.051 |

- **Four drives of an arm are one world.** Within an arm every drive stepped the same world tick
  for tick, so the four rounds repeat the PRICE four times and the BEHAVIOUR once: each arm's
  behaviour rests on two distinct worlds (the junction; the hall, whose park twin is the same
  world to 28 s). "Lost in twelve of twelve drives" is three observations, not twelve.
- The hall figures (mean overlap, hull bounce) are over different piles, so they describe the
  drive, not the step. In the junction, the comparable pile, six substeps overlaps slightly
  deeper on average (5.24 against 4.64 mm) and the hulls bounce slightly more.

### When the pile sleeps (MEASURED)

| workload | arm | awake at 10 / 20 / 30 / 40 / 50 sim s | stays at or under 50 awake from | last awake piece | at the end: awake / sleeping / frozen |
|---|---|---|---|---|---|
| park | hz32s6 | 0 / 434 / 278 / 0 / 0 | 35.2 s | 35.8 s | 0 / 47 / 520 |
| park | hz32s8 | 0 / 347 / 83 / 0 / 0 | 36.3 s | 37.0 s | 0 / 46 / 439 |
| house-and-hall | hz32s6 | 0 / 434 / 278 / 69 / 68 | never | drive end | 68 / 0 / 499 |
| house-and-hall | hz32s8 | 0 / 347 / 83 / 80 / 79 | never | drive end | 78 / 0 / 405 |
| junction rubble | hz32s6 | 483 / 457 / 594 / 465 / 685 | never | drive end | 586 to 722 awake |
| junction rubble | hz32s8 | 505 / 406 / 487 / 535 / 604 | never | drive end | 439 to 660 awake |

The park tanks hold throttle for 28 s, then brake. The pile is asleep 8 to 9 s later in both arms
and nothing wakes in the following 63 s. So the 70 to 80 pieces that never sleep in house-and-hall
are kept awake by the driving tanks, in both arms.

### Other windows (MEASURED; capacity DERIVED)

| window | workload | arm | awake / tick | late % | ms per awake piece per sim s | solver µs / constraint | capacity at budget |
|---|---|---|---|---|---|---|---|
| 12 to 20 s | junction rubble | hz32s6 | 535 | 17.9 | 1.59 | 4.47 | 635 |
| 12 to 20 s | junction rubble | hz32s8 | 470 | 25.4 | 1.95 | 6.09 | 516 |
| 12 to 20 s | house-and-hall | hz32s6 | 320 | 24.2 | 2.66 | 4.70 | 380 |
| 12 to 20 s | house-and-hall | hz32s8 | 302 | 1.4 | 2.17 | 7.06 | 474 |
| 9 to 50 s | junction rubble | hz32s6 | 498 | 10.4 | 1.56 | 4.07 | 650 |
| 9 to 50 s | junction rubble | hz32s8 | 472 | 22.3 | 1.86 | 5.61 | 540 |
| 9 to 50 s | house-and-hall | hz32s6 | 210 | 2.9 | 1.80 | 3.78 | 603 |
| 9 to 50 s | house-and-hall | hz32s8 | 144 | 0.3 | 1.82 | 5.13 | 638 |

In 12 to 20 s of house-and-hall six substeps is late in a quarter of its ticks at about the same
awake count as eight: that is the hall coming down in one arm and standing in the other, not the
price of the step.

## Method

- **Arms.** `hz32s8` is the earlier lane's build (commit 68ec40be: experiment 18418c15, the 32 Hz
  harness fixes, the read-only behaviour probe), reused from this bay's `target/hz32-price/build`:
  both archives' checksums match its build record. `hz32s6` is that tree with
  `sim_tick::SOLVER_SUBSTEPS` set to 6 (commit ba9b033a, detached, on no branch), built today on
  the remote builder (c7a.xlarge, exit 0). Nothing else follows the constant: `net::physics` and
  the drivetrain's load gate read it.
- **The load gate at 5.2 ms.** The gate certifies the engine's torque slope per solver substep.
  DERIVED by hand from the shipped tank's data: the idle-catch slope governs (1300 N m over 50 rpm,
  plus 0.20 N m/rpm of motoring drag), giving a minimum crank inertia of 1.30 kg m2 at 5.208 ms
  against the authored 4.0. MEASURED: the six-substep server loaded the tank and ran all twelve
  of its drives.
- **Estimators** are the earlier report's (`hz32s8-hosted-2026-12-01.md`): per drive over the ticks
  in the window that have an awake piece, sums over sums; the arm's row is the mean of its drives;
  capacity is (budget − idle tick) / (tick µs above idle per awake piece).
- **Against the earlier session.** Eight substeps prices about 5 % under it: 1.95 and 1.85 ms
  per awake piece per simulated second today, 2.06 and 1.94 then; the same world tick for tick
  (same chunks fallen, same overlaps).

## What looked wrong

- **Four park drives are INVALID by the harness's own rule, and priced here anyway.** The only
  reason given is "97 whole stats periods in a 100 s observation" against a bound of 98. At 32 Hz a
  stats period lasts about 1.03 s, so a 100 s observation holds 97 or 98 whole periods by phase;
  the first park drive of each round fell on 97. Their tick rows are unbroken (3197 to 3200 ticks)
  and every other check passed. The session therefore exited 1. The bound in
  `scripts/aws/drive_price.py` (`observe_s - 2`) needs the period's real length; not changed here.
- **Six substeps loses pieces through the ground** in every world (6), with one 1.56 m overlap.
- **The hall stands at eight substeps and falls at six** (96 against 318 chunks), from one constant.
- After the tanks leave the pile in house-and-hall, the probe counts 70 to 80 pieces more than 1 m
  below its floor reference in BOTH arms (0 to 2 in the park drives). The earlier report read this
  as pieces carried along by the hulls; still not verified.

## Hosted runs and teardown

Region ap-southeast-1, profile `overmatch`, one after another: one build (exit 0) and one session
(24 drives, exit 1 for the four park verdicts above). Each ended with the harness's region-wide
proof, and a separate count afterwards agrees:

`proof, region-wide, tagged Purpose=harness: instances 0, volumes 0, network interfaces 0, security groups 0, key pairs 0, live instances, any tag 0, volumes, any tag 0`

## Not verified

- **Other hosts.** One host pair, one session: the intervals are within-session only.
- **Other worlds.** Each arm stepped two distinct worlds; behaviour (lost pieces, the hall
  standing) is not sampled beyond them. No workload varies the approach.
- **Why pieces are lost at six substeps**, and whether a player would see it.
- **Linearity up to the capacity figures**, taken from piles of 240 to 540 awake pieces.
- **How either arm plays**: no round is fired and no feel was judged; remote interpolation, aim
  and input latency were not exercised.
- **Local checks.** Nothing was compiled locally; the six-substep commit changes one constant and
  its comment and was built only by the remote release recipe (no clippy, no tests).

Raw drives, probe lines and the analysis scripts are under this bay's `target/hz32-passes/`
(`session/`, `probes/`, `notes/`: `analyze.py`, `summary.py`, `deep.py`, `run.sh`).
