# Hosted price of driving through buildings, 2026-11-28

What the server's tick costs on the hosted allocation (two vCPUs) while scripted tanks drive
through the village house and the hall. Subject: the game's building-collapse model and the loose
pieces it leaves. Every number is labelled MEASURED or DERIVED.

## Verdict

**Over.** Two tanks through one house and one hall wall put the mean tick at 13.5 ms in two of
three runs (target 9.4 ms, budget 15.6 ms) with 56 to 62 % of ticks late; driving on through the
rubble puts the mean at 21 to 26 ms, 36 to 66 % over the budget itself (DERIVED), and the simulation
runs at 32 to 38 ticks a second in place of 64 (MEASURED). The two largest stages are the contact
solve (52 to 63 % of the mean tick, the largest stage in 92 to 99 % of late ticks) and the
work-budget seam (12 to 19 %). While the ticks ran late the server used 1.0 to 1.3 of its two
cores (MEASURED): the late tick is one thread's work.

## Recipe

- **Build.** Lane commit `2093c6ed`: `main` at `c2722205` plus this lane's harness-only changes
  (scripted-client grammar, the instrument). No release holds `main`, so
  `scripts/aws/harness.py build` built both binaries by the release's recipe (`--release --locked`,
  the server with `--no-default-features`) on a 4-vCPU c7a builder, alone.
- **Machines.** Server: 2 vCPU, c7a family, to itself. Clients: a second 2-vCPU c7a machine, both
  scripted clients on it. The clients take none of the server's two cores; beside the server run
  only journald (0.2 to 0.3 % of a core, MEASURED) and the 1 Hz sampler.
- **Instrument.** `scripts/aws/harness.py drive --workload scripts/aws/drive/<name>.json`;
  `scripts/aws/drive_price.py` owns the workloads and the reading. The server's tick recorder
  (`OVERMATCH_LOADTEST`, an event that never fires naming the two buildings) writes a row per tick.
  The row's `tick_us` is the tick alone; the recorder's line, the stats line and the replication
  send are the server process's work outside it. From the last client's input slot the operator
  leaves the server alone for the observation, then stops it and reads its journal once.
- **Budget.** 15.62 ms is the 64 Hz timestep; the 9.38 ms mean target is 60 % of it (DERIVED).
- **Workloads.** Both clients play one script; the server's harness script gives each lane its own
  pose (DERIVED from the server's ram planner) and the clients start together.
  1. `village-drive`: two tanks shuttle 20 m out and back at a held 15 km/h on the open approaches
     to the house and the hall, never within 20 m of either. 60 s.
  2. `house-and-hall`: one tank through the house's long wall (`ram-house-face`), one through the
     hall's long wall (`ram-hall-wall`), from equal 43 m run-ups at a held 15 km/h, then on over
     open ground. First contacts 1.0 s apart (MEASURED, 16.9 to 18.3 s in). 60 s.
  3. `junction-and-house-rubble`: one tank into the hall where a cross wall meets its long wall
     (`ram-hall-junction`), one into the house, each 22 m out and back through its own breach
     again and again at a held 15 km/h: 44 to 48 s of rubble driving after first contact
     (MEASURED). 55 s.
  The 15 km/h is the script's held speed; speed inside the rubble was not measured.

## Tick, MEASURED (ms)

| run | ticks | ticks/s | mean | p50 | p95 | p99 | max | late ticks | late % | longest late run |
|---|---|---|---|---|---|---|---|---|---|---|
| village-drive 1 | 3840 | 64.0 | 1.26 | 1.27 | 1.34 | 1.42 | 2.72 | 0 | 0.0 | 0 |
| village-drive 2 | 3840 | 64.0 | 1.28 | 1.28 | 1.37 | 1.44 | 3.66 | 0 | 0.0 | 0 |
| house-and-hall 1 | 3058 | 51.0 | 13.47 | 16.49 | 28.25 | 39.31 | 69.52 | 1726 | 56.4 | 824 |
| house-and-hall 2 | 3629 | 60.5 | 6.02 | 3.28 | 21.97 | 28.53 | 65.82 | 464 | 12.8 | 202 |
| house-and-hall 3 | 3028 | 50.5 | 13.51 | 17.44 | 26.82 | 31.95 | 55.85 | 1893 | 62.5 | 1264 |
| junction-and-house-rubble 1 | 1769 | 32.1 | 25.91 | 31.76 | 43.86 | 47.76 | 58.57 | 1300 | 73.5 | 1208 |
| junction-and-house-rubble 2 | 2084 | 37.9 | 21.30 | 24.22 | 36.31 | 40.12 | 52.01 | 1547 | 74.2 | 1481 |
| junction-and-house-rubble 3 | 1950 | 35.4 | 22.25 | 28.51 | 39.02 | 42.44 | 55.28 | 1370 | 70.3 | 1338 |

A late tick is one over its own timestep. All eight runs passed the validity gates: both clients
connected and sending in every stats period, two tanks in play throughout, no stats period lost,
and each named building lost chunks (or, for the baseline, none).

`house-and-hall` was run a third time because its first two differed by more than two to one. The
difference is the outcome, not the machine: in run 2 the hall lost 195 chunks and the pieces went
still (64 live by 30 s); in runs 1 and 3 it lost 348 and 396, and 266 to 317 pieces stayed live to
the end of the minute.

## Stages, MEASURED (ms per tick: mean over all ticks / mean over the late ticks)

| run | contact solve | work-budget seam | breakage | debris landing law | all other stages | late ticks led by | replication send: mean / p95 / max |
|---|---|---|---|---|---|---|---|
| village-drive 1 | 0.41 / - | 0.01 / - | 0.01 / - | 0.00 / - | 0.83 / - | - | 0.13 / 0.17 / 0.37 |
| village-drive 2 | 0.42 / - | 0.01 / - | 0.01 / - | 0.00 / - | 0.84 / - | - | 0.14 / 0.18 / 0.26 |
| house-and-hall 1 | 7.37 / 11.58 | 2.52 / 4.07 | 0.90 / 1.48 | 0.48 / 0.78 | 2.21 / 3.01 | contact solve 1674, seam 36, breakage 16 | 0.39 / 0.75 / 1.37 |
| house-and-hall 2 | 3.11 / 11.07 | 0.90 / 4.92 | 0.35 / 1.81 | 0.19 / 0.94 | 1.45 / 3.08 | contact solve 429, breakage 21, seam 14 | 0.26 / 0.52 / 1.08 |
| house-and-hall 3 | 8.09 / 12.55 | 1.77 / 2.74 | 0.81 / 1.24 | 0.51 / 0.79 | 2.33 / 3.19 | contact solve 1871, breakage 16, seam 6 | 0.42 / 0.82 / 1.43 |
| junction-and-house-rubble 1 | 16.41 / 21.72 | 3.26 / 4.24 | 1.33 / 1.73 | 1.25 / 1.63 | 3.66 / 4.58 | contact solve 1287, breakage 9, seam 4 | 0.74 / 1.42 / 2.48 |
| junction-and-house-rubble 2 | 13.42 / 17.70 | 2.52 / 3.30 | 1.07 / 1.41 | 1.13 / 1.49 | 3.16 / 3.92 | contact solve 1527, breakage 11, seam 9 | 0.60 / 1.15 / 1.42 |
| junction-and-house-rubble 3 | 13.40 / 18.91 | 3.74 / 5.30 | 1.04 / 1.47 | 1.03 / 1.46 | 3.04 / 3.97 | contact solve 1348, breakage 15, seam 7 | 0.60 / 1.18 / 1.48 |

Rows of the recorder grouped as: contact solve = the physics step, the contact stage and sleep;
work-budget seam = bound and release; breakage = intake, structure, refit, publish; debris landing
law = crumble. "Led by" counts, for each late tick, its largest group. The replication send runs
outside the tick, per replicating frame; it is not a part of the tick columns.

## Cores, links and loose pieces, MEASURED

| run | cpu0 busy % | cpu1 busy % | steal % | server unit, % of one core | each client, % of one core | client machine busy % | bytes queued per client, kB/s: mean (max) |
|---|---|---|---|---|---|---|---|
| village-drive 1 | 9 | 9 | 0.00 | 18 | 84 | 86 | 14 (18) |
| village-drive 2 | 9 | 9 | 0.00 | 18 | 85 | 86 | 14 (15) |
| house-and-hall 1 | 52 | 52 | 0.01 | 103 | 96 | 97 | 358 (568) |
| house-and-hall 2 | 29 | 29 | 0.00 | 57 | 96 | 96 | 202 (636) |
| house-and-hall 3 | 52 | 53 | 0.00 | 102 | 95 | 96 | 403 (632) |
| junction-and-house-rubble 1 | 66 | 65 | 0.00 | 128 | 98 | 98 | 592 (821) |
| junction-and-house-rubble 2 | 61 | 63 | 0.00 | 122 | 97 | 97 | 503 (721) |
| junction-and-house-rubble 3 | 60 | 61 | 0.00 | 120 | 98 | 98 | 483 (713) |

Busy is each CPU's share not idle over the observation, from `/proc/stat`; the server unit's CPU
is its cgroup's. The client machine is saturated in the runs with loose pieces (each client near a
whole core); no gate saw a client stop sending.

| run | chunks fallen: house, hall | peak awake in one tick | loose pieces at 10 s steps: live / sleeping / frozen |
|---|---|---|---|
| house-and-hall 1 | 411, 348 | 470 | 0/0/0; 361/14/3; 426/85/114; 284/33/327; 267/78/312; 266/85/313 |
| house-and-hall 2 | 440, 195 | 384 | 0/0/0; 384/15/5; 147/12/365; 65/0/459; 64/0/460; 64/0/460 |
| house-and-hall 3 | 408, 396 | 542 | 0/0/0; 337/30/6; 420/162/87; 319/40/330; 318/39/332; 317/41/334 |
| junction-and-house-rubble 1 | 750, 447 | 972 | 254/6/1; 623/63/42; 775/75/31; 948/85/81; 841/134/146 |
| junction-and-house-rubble 2 | 406, 465 | 662 | 205/0/0; 560/79/6; 657/79/40; 396/56/338; 475/178/146 |
| junction-and-house-rubble 3 | 418, 445 | 695 | 167/0/0; 623/46/8; 569/70/61; 602/63/107; 438/199/153 |

Live: the bodies the solver holds, the sleeping among them. Frozen: static until touched. The
baseline holds no loose piece.

## Reading

- Driving with no building contact costs 1.3 ms a tick, 14 % of the mean target (DERIVED), on
  18 % of one core.
- A few hundred live pieces are enough to pass the budget: 266 to 317 live pieces held the mean at
  13.5 ms for the rest of the minute after both tanks had driven on.
- Bytes queued per client rise from 14 kB/s to 200 to 590 kB/s mean, 820 kB/s peak.
- The second core is not the relief it looks like: both CPUs sit at 52 to 66 % busy while 56 to
  74 % of ticks are late.

## Not obtained: the 30-tank look-ahead

The #306 workload (30 tanks, twelve houses felled in three waves) gave no valid run and is not
priced here; its workload file and the start-in-turn path it needed were removed with it. Under
the 5-vCPU quota the client machine has two vCPUs beside the two-vCPU server, and (MEASURED) eight
clients loading together, or a fifth loading beside four that play, outlast the client's own 20 s
launch watchdog. A 26-bot, 4-client attempt recorded 27 s before the journal was read and failed
the gates (a client reconnected, half the houses not yet felled). Its partial rows, INVALID and
indicative only: with six houses down and 1,268 pieces awake the server ran 12.6 ticks a second.
A valid run needs a client machine with a core per four clients and a runner that waits on the
recorder's start.

## Invalid and failed attempts

None of these is used above; each ended with a teardown and a clean region-wide listing.

- `junction-and-house-rubble`, one attempt: the journal read failed without a message beside a
  server still stepping its pile. The runner now stops the server once the observation is over;
  the workload was run again.
- Look-ahead, five attempts: eight clients exhausted a 4 GiB client machine's memory (about
  0.9 GB each, MEASURED); one server machine booted twice without a network; eight clients loading
  together hit their launch watchdog, whose error line the boot script's slot check read as an
  input slot (`drive-machine.sh script-state` reads the client's own line instead; the release
  path in `machine.sh` still has the loose match); a fifth client beside four hit the same
  watchdog; the 4-client run is the partial one above. A sixth command named a machine type the
  region does not offer and was refused before anything was created.

## Teardown

Every run ended with the harness's region-wide listing at zero: instances, volumes, network
interfaces, security groups and key pairs tagged for the harness, and live instances and volumes
of any tag. A final `harness.py teardown` after the last run found nothing to remove and printed
the same zeros.
