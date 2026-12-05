# Tanks in rubble on the hosted two-core server, with the repaired drive test (2026-12-05)

Subject: the game server's step cost while tanks drive through the loose pieces of collapsed
buildings. Game state only: hulls, belts, loose brick pieces, standing construction. The server
steps at 32 Hz: the budget is 31.25 ms a tick and the bar a mean of 18.75 ms (60 %). Build: main
`49273a6e3` (the drive test of #408), release server, on the harness's two-core host (c7a.large
server, c7a.large client machine). Every number is MEASURED (the drive named), DERIVED (inputs
named) or READ (the file named). Readers and readings are in `hosted-e3-repaired-2026-12-05/`.

## The answer

**On two cores, tanks working through rubble do not fit the bar.**
- **E3, two tanks working through rubble for 600 s:** a mean tick of 24.30 to 27.06 ms on three
  trajectories. That is 78 to 87 % of the budget and 1.30 to 1.44 times the bar: 5.55 to 8.31 ms
  over it. 26 to 40 % of ticks run over budget. The world falls 16.9 to 38.7 s behind its clock in
  600 s. No tick passes two budgets: the worst is 44.4 to 47.9 ms. All MEASURED.
- **E4, 30 tanks on open ground while three houses 650 m away are felled:** a mean of 5.41 to
  5.48 ms, 29 % of the bar. Its one spike is the felling tick, 89 to 92 ms. All MEASURED.
- **A 15-against-15 match with tanks in rubble** (DERIVED: E4's 30-tank tick with nothing awake,
  5.44 to 5.50 ms, plus E3's cost per working tank, 11.52 to 12.89 ms, assuming such costs add):
  - one tank working rubble at a time: 17.0 to 18.4 ms, at the bar, under it by 0.4 to 1.8 ms;
  - two at once: 28.5 to 31.3 ms, 1.5 to 1.7 times the bar and at the budget;
  - three at once: 40.0 to 44.2 ms, over the budget.
- **What it would take** (DERIVED from the same figures). For E3 to reach the bar, the rubble's
  cost must fall by 24 to 32 %. For two working tanks among 30 to reach it, by 42 to 49 %.
- **The stage that holds the cost is the contact solve**, Avian's step with its contact readout and
  island sleep. It is 18.1 to 20.6 ms of E3's tick (74 to 76 %) and leads 99.9 % of its
  over-budget ticks. Inside it the narrow phase (6.9 to 8.1 ms) and the solver (7.3 to 8.1 ms)
  carry nearly equal halves. Everything else the rubble adds is under 1.5 ms a stage (MEASURED).
- **Every drive is VALID**: six of six, three trajectories each. No tank was held or lost, on either
  workload (MEASURED).

## E3: two tanks working through rubble, per trajectory

`scripts/aws/drive/e3-junction-shuttle.json`, 600 s observed, nudges as authored. Spawn pose 0 is
the hall tank, pose 1 the house tank (READ, `e3-ruler-2026-12-04.md`). All MEASURED but the last
two rows (DERIVED: (mean − idle) / 2, and (18.75 − idle) / p).

| | trajectory 0 ([0, 0]) | trajectory 1 ([0.001, 0]) | trajectory 2 ([0, 0.001]) |
|---|---|---|---|
| run | VALID | VALID | VALID |
| tick mean, ms (share of budget) | 25.52 (82 %) | 24.30 (78 %) | 27.06 (87 %) |
| p95 / p99 / max, ms | 34.32 / 36.01 / 47.86 | 34.29 / 35.97 / 44.43 | 37.82 / 39.88 / 46.02 |
| p95 / p99 / max, share of budget | 110 / 115 / 153 % | 110 / 115 / 142 % | 121 / 128 / 147 % |
| over budget; longest run | 26.4 %; 122 ticks | 28.7 %; 109 ticks | 39.9 %; 423 ticks |
| ticks over two budgets | 0 | 0 | 0 |
| world behind its clock at the end | 16.9 s (542 ticks) | 19.6 s (628 ticks) | 38.7 s (1,239 ticks) |
| ticks more than two ticks behind | 82 % | 96 % | 85 % |
| simulated s in 600 wall s | 583.0 | 580.3 | 561.3 |
| CPUs busy (tick CPU over tick wall) | 1.509 | 1.509 | 1.522 |
| awake pieces: peak; mean while any | 826; 588 | 845; 540 | 919; 616 |
| awake in islands holding a tank, mean while any (per tank) | 485 (243) | 409 (205) | 453 (227) |
| idle tick (no piece awake), median ms | 1.232 | 1.262 | 1.272 |
| p, a piece above the idle tick | 41.9 µs | 43.2 µs | 42.5 µs |
| chunks fallen, house / hall | 462 / 525 | 463 / 501 | 480 / 568 |
| a working tank, ms a tick | 12.14 | 11.52 | 12.89 |
| awake pieces the bar holds / the budget holds | 418 / 716 | 405 / 694 | 411 / 705 |

**Spread across the three** (MEASURED): mean 24.30 to 27.06 ms; p99 35.97 to 39.88 ms; over budget
26.4 to 39.9 %; behind 16.9 to 38.7 s; peak awake 826 to 919; tank islands 409 to 485. The
trajectories part at recorder tick 260 (`sameworld.py`), as they do locally (READ,
`e3-ruler-2026-12-04.md`). Trajectory 2 is the costliest. From its second minute its tick climbs
from 25.0 to 30.9 ms by 60 s bin, and its late share from 14 to 69 % (`e3-readings.txt`).

**Lateness.** The world falls behind steadily rather than in spikes (MEASURED, `e3-readings.txt`).
- Over the run the world loses 30.9, 31.3 and 51.7 s and catches back 14.0, 11.7 and 13.0 s.
- The interval from one tick to the next has a median of 31.82 to 32.35 ms. That is longer than
  the 31.25 ms step, so most ticks start later than one step after the last.
- It is more than two ticks behind its clock on 82 to 96 % of ticks, first at 9.9 to 16.8
  simulated s.
- The simulation ran 2.8 to 6.5 % slower than the wall clock (DERIVED: 1 − simulated over wall
  seconds). How a client shows that was not measured.

**Tank states** (MEASURED, the harness's `shuttle_tanks`, `e3-spread.txt`):

| trajectory | tank | held % | working % | away % | pace | legs | turn-backs | driven m | deepest m | lost |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 | hall | 0.0 | 100.0 | 0.0 | 0.49 | 52 | 1 | 1,230 | 23.56 | no |
| 0 | house | 0.0 | 100.0 | 0.0 | 0.53 | 58 | 0 | 1,343 | 24.53 | no |
| 1 | hall | 0.0 | 100.0 | 0.0 | 0.51 | 56 | 1 | 1,270 | 23.52 | no |
| 1 | house | 0.0 | 100.0 | 0.0 | 0.53 | 58 | 0 | 1,336 | 25.64 | no |
| 2 | hall | 0.0 | 100.0 | 0.0 | 0.54 | 50 | 0 | 1,301 | 23.62 | no |
| 2 | house | 0.0 | 100.0 | 0.0 | 0.54 | 55 | 0 | 1,295 | 23.92 | no |

Both tanks worked the whole run on every trajectory. So E3 here prices two working tanks
throughout, not a mix of held, working and away (READ: the mix `e3-held-or-working-2026-12-04.md`
found on the shuttle before #408).

### Where E3's tick goes

ms a tick over the whole run, trajectory 0 / 1 / 2 (MEASURED, `e3-readings.txt`, the harness's
stage brackets grouped by `drive_price.GROUPS`). Over ticks with no awake piece the contact solve is
0.36 to 0.53 ms. Every other row there is at most 0.12 ms.

| stage | mean | share of the mean tick | over-budget ticks |
|---|---|---|---|
| contact solve (Avian's step, contact readout, island sleep) | 19.22 / 18.10 / 20.61 | 75 / 74 / 76 % | 25.22 / 24.92 / 26.86; led 4,918 of 4,921, 5,322 of 5,323, 7,157 of 7,160 |
| – of it narrow phase (pairs) | 7.42 / 6.85 / 8.05 (7,986 / 7,618 / 8,876) | | |
| – of it solver (constraints) | 7.69 / 7.25 / 8.14 (2,413 / 2,284 / 2,615) | | |
| – of it collider tree update; swept CCD | 1.02 / 0.94 / 1.10; 0.36 / 0.42 / 0.43 | | |
| work-budget seam | 1.22 / 1.44 / 1.22 | 5 / 6 / 5 % | 1.54 / 1.97 / 1.59 |
| breakage | 0.89 / 0.81 / 0.90 | 3 % | led 3, 1, 3 |
| debris landing law | 0.76 / 0.72 / 0.85 | 3 % | |
| contact census (the recorder's own) | 0.70 / 0.66 / 0.74 | 3 % | |
| collider poses | 0.58 / 0.54 / 0.59 | 2 % | |
| belt contacts | 0.48 / 0.46 / 0.48 | 2 % | |
| the rest, together | 1.67 / 1.57 / 1.67 | 7 / 6 / 6 % | |

The contact census is installed only with the stats recorder (READ, `src/net/contact_census.rs`,
`install`). A match server would not pay its 0.66 to 0.74 ms. Without it E3's mean would be 23.6 to
26.3 ms, still 4.9 to 7.6 ms over the bar (DERIVED).

## E4: 30 tanks while three houses are felled, per trajectory

`e4-shuttle-30-fell-3.json` with E3's three nudges (`workloads/`). The tracked file has one
trajectory; I added the two nudges so that both workloads are read over three, as this lane was
asked. 150 s observed; two clients and 28 server tanks shuttle on open ground; the three houses are
felled at 10 s, 650 m away. All MEASURED (`e4-readings.txt`, `e4-spread.txt`).

| | trajectory 0 | trajectory 1 | trajectory 2 |
|---|---|---|---|
| run | VALID | VALID | VALID |
| tick mean, ms (share of budget) | 5.47 (18 %) | 5.41 (17 %) | 5.48 (18 %) |
| p95 / p99 / max, ms | 6.33 / 7.24 / 92.32 | 6.30 / 7.31 / 90.15 | 6.38 / 7.43 / 89.41 |
| over budget; ticks over two budgets | 2 ticks (the felling's first two); 1 | 2; 1 | 2; 1 |
| world behind: worst / end | 117 ms (3.7 ticks) / 2 ms | 115 ms / 3 ms | 114 ms / 3 ms |
| 30 tanks with nothing awake, median ms (4,766 ticks) | 5.488 | 5.436 | 5.500 |
| CPUs busy | 1.371 | 1.375 | 1.369 |
| awake: peak; pieces at the end, all frozen | 47; 47 | 47; 47 | 47; 47 |
| chunks fallen per house | 922, 894, 917 | 922, 894, 917 | 922, 894, 917 |
| tanks: held / away; lost; pace; legs | 0 / 0 %; none; 0.52 to 0.53; 16 each | the same | the same |

- **The felling tick** (recorder tick 321) costs 89.4 to 92.3 ms: structure 56.0 to 57.6 and
  collider spawn 23.1 to 23.8. The next tick costs 56.0 to 56.7 ms: physics step 21.9 to 22.3 and
  deferred rehome 11.6 to 11.7 (MEASURED, `ticks.py`). That is a spike of nearly three budgets: by
  the owner's rule a bug, from the felling, not from tanks in rubble.
- The worlds of the three trajectories differ on 972 and 1,067 of 4,800 ticks, first at tick 163
  and 165. The houses fall alike: 47 pieces, awake about a second.

## The 15-against-15 case, derived

A tick at 30 tanks is the 30-tank tick plus each working tank's cost. E3's idle tick already holds
both of its tanks driving, so (mean − idle) / 2 is what working rubble adds to a driving tank.

| tanks working rubble among 30 | tick, ms (DERIVED) | against the bar (18.75 ms) | against the budget (31.25 ms) |
|---|---|---|---|
| 0 | 5.44 to 5.50 (MEASURED, E4) | 0.29 | 0.18 |
| 1 | 17.0 to 18.4 | 0.90 to 0.98 | 0.54 to 0.59 |
| 2 | 28.5 to 31.3 | 1.52 to 1.67 | 0.91 to 1.00 |
| 3 | 40.0 to 44.2 | 2.13 to 2.36 | 1.28 to 1.41 |

The limits of this derivation:
- It assumes working tanks' costs add. E3 measures two working tanks in one world, each with its
  own pile; three or more in one pile are not measured.
- The cost per working tank includes the recorder's census, about 0.35 ms a tank.
- **A larger server.** A four-core arm cannot run under the five-vCPU quota: a four-vCPU server
  and the two-vCPU client machine make six. Its best case is DERIVED with the model in
  `capacity-runs-2026-12-01.md` (serial share σ = 2 − CPUs busy; four cores take (1 + σ) / 2 of
  two cores' tick, a best case that spreads the parallel work evenly):
  - E3 at 1.51 to 1.52 CPUs busy gives 0.74 to 0.75, so 18.1 to 20.0 ms: about the bar.
  - Two working tanks among 30 give 21.6 to 23.5 ms (the 30 tanks at their own 1.37), still over
    the bar.

## Against earlier hosted readings (references, not targets)

**E3, `capacity-rerun-2026-12-03.md`** (READ): main `cdf687fab`, one trajectory, two rounds.

| | 2026-12-03, main | 2026-12-03, `pre` | here, three trajectories |
|---|---|---|---|
| tick mean, ms | 28.24 | 23.75 to 23.80 | 24.30 to 27.06 |
| over budget | 35.7 % | 20.2 to 20.8 % | 26.4 to 39.9 % |
| p99 / max, ms | 41.91 to 42.08 / 46.57 to 47.12 | – | 35.97 to 39.88 / 44.43 to 47.86 |
| world behind at the end | 38.9 s | 11.1 to 11.6 s | 16.9 to 38.7 s |
| awake in tank islands (per tank) | 580 (290) | 432 (216) | 409 to 485 (205 to 243) |
| peak awake | 1,071 | 883 | 826 to 919 |
| a working tank, ms | 13.5 | 11.3 | 11.5 to 12.9 |
| contact solve; narrow phase; solver, ms | 21.9; 8.6; 8.9 | – | 18.1 to 20.6; 6.9 to 8.1; 7.3 to 8.1 |
| chunks fallen, house / hall | 476 / 754 | 437 / 594 | 462 to 480 / 501 to 568 |

- **The host's +34 % (580 against 432) does not recur here.** This build's three trajectories read
  409 to 485 in tank islands. All three are below that main reading's 580, by 16 to 29 %. Against
  `pre`'s 432 they run from −5 to +12 % (DERIVED).
- That one trajectory sat 20 % above this build's highest. This build's own three already span
  19 % (485 against 409).
- Three merges with shipped sources separate the builds. They are the shuttle's lost state and turn
  back (#408), the review rows drained for the track contact slices (#409, #424), and the storage
  cleanup. So whether the 580 was its trajectory or its build cannot be told apart here.
- On this build, which carries the friction warm start, the tank islands sit near `pre`'s level. So
  the +34 % does not hold here as a property of the friction warm start.

**E4, `capacity-runs-2026-12-01.md`** (READ; build `1117b79fb4`, one trajectory, three rounds):
- That reading was a mean of 6.97 ms, p99 9.85 ms, a 94.9 ms felling tick, 2.7 ticks over budget, the
  world at most 126 ms behind, and a peak of 46 awake. Here the mean is 5.41 to 5.48, p99 7.24 to 7.43,
  the felling tick 89.4 to 92.3 ms, 2 ticks over budget, at most 114 to 117 ms behind, and 47 awake.
- 30 tanks on open ground read 4.99 ms whole on 2026-12-03 (READ); here 5.44 to 5.50 ms with
  nothing awake, after three felled houses.

## What looked wrong

- **The world falls behind while the mean tick is under budget.** E3's mean is 78 to 87 % of the
  budget, but the median interval between ticks is above the step (31.82 to 32.35 ms), and the
  catch-up wins back less than half of what is lost. The over-budget ticks come in runs of up to
  109 to 423 ticks. Why the catch-up recovers so little was not looked into.
- **The client machine is at 100 % of its CPUs** in every drive, each client at 99 to 100 % of a
  core (MEASURED, the harness's samplers). Inputs reached the server: every drive is VALID and no
  tank was held. Whether the client machine's load delays inputs is not measured.
- **The felling tick is a spike of nearly three budgets** in every E4 drive (89 to 92 ms).
- **Two harness attempts failed, neither from the game:**
  - My first build attempt started its log pipe into a folder that did not yet exist. The harness
    died on its first progress line, before it created anything. A teardown proved nothing was
    left.
  - The first E3 session's client machine never answered SSH, after its launch or after its reboot
    (the harness's REACH_TIMEOUT_S case). The harness tore both machines down and proved it.

## Not done

- No profile of the contact solve's inner split. The narrow phase and solver figures are the
  recorder's timers, not samples.
- No four-core arm (quota). One host pair per workload, one round per trajectory: the spread above
  is across trajectories, not hosts.
- No run with three or more tanks working one pile, and no working tank beside 28 others measured
  directly; the 15-against-15 rows are DERIVED.
- The E4 tracked workload still has one trajectory. The three-trajectory copy lives in this
  report's folder, not in `scripts/aws/drive/`.

## Hosted runs and teardown

Region ap-southeast-1, profile `overmatch`, one run at a time, each ended by the harness's teardown
and its region-wide proof.

| run | outcome | proof after it |
|---|---|---|
| build, first attempt | died before creating anything (my log path); `harness.py teardown` run at once | all 0 |
| build of `49273a6e3`, c7a.xlarge | built in 2,341 s | all 0 |
| E3 session, first attempt | the client machine never answered SSH; both machines torn down | all 0 |
| E3 session, three trajectories | 3 drives, all VALID | all 0 |
| E4 session, three trajectories | 3 drives, all VALID | all 0 |
| closing `harness.py teardown` | nothing left | all 0 |

The closing proof, verbatim: proof, region-wide, tagged Purpose=harness: instances 0, volumes 0,
network interfaces 0, security groups 0, key pairs 0, live instances, any tag 0, volumes, any tag 0.

## Files

`hosted-e3-repaired-2026-12-05/`:
- `read.py` reads one drive per folder. It uses `capacity-rerun-2026-12-03/capread.py`'s
  estimators, plus spikes, catch-up, Avian's inner timers and each stage with and without awake
  pieces.
- `e3-readings.txt`, `e4-readings.txt`: its output, including 60 s bins.
- `e3-spread.txt`, `e4-spread.txt`: `drive_price.py spread`.
- `harness/`: the harness's own report for each drive.
- `workloads/e4-shuttle-30-fell-3.json`: E4 with three nudges.
- `run.sh`: the commands.

`ticks.py` and `sameworld.py` are `capacity-rerun-2026-12-03/`'s. The journals and tick rows (30 to
36 MB a drive) stayed in the bay's `tmp/` and are not kept. Every number above is copied here.
