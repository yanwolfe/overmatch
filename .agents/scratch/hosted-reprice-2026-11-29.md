# Hosted re-price of driving through buildings, 2026-11-29

The workloads of `hosted-price-2026-11-28.md` run again on `main` at `44abd960`, which adds three
changes: the wall-pricing walk stops at the ground, a bounds test before the narrow phase's
geometry query, and the parry support-face fixes that let a resting pile sleep. Subject: the
game's building-collapse model and the loose pieces it leaves. Every number is MEASURED or DERIVED;
"before" is the first report's run of `2093c6ed`, "after" is this run.

## Verdict

- **Driving on after one house and one hall wall now meets the mean target and still runs late at
  the collapse.** Mean tick 6.8 and 7.9 ms (before 13.5, 6.0, 13.5; target 9.4), 14 and 23 % of
  ticks late (before 56, 13, 63 %). The 10 s around the collapse are unchanged in kind: mean 28 to
  30 ms, every tick late, 31 to 33 ticks a second.
- **Driving back and forth through the rubble is unchanged and over the budget.** Mean 23.1 and
  21.1 ms (before 25.9, 21.3, 22.3), 70 and 73 % late, 35 and 38 ticks a second.
- **A parked pile costs nothing.** With both tanks stopped clear of the rubble every loose piece
  ends asleep or frozen and the tick returns to the no-building baseline, 1.27 ms.
- **What moved is how many pieces are awake, not what an awake piece costs.** Tick above the
  baseline per awake body, in the two building workloads of the first report: 47 to 63 µs before,
  52 to 56 µs after (DERIVED). Narrow phase per awake body: 9.7 to 11.5 µs before, 10.7 to 11.5 µs
  after (DERIVED). The bounds test and the pricing walk show no change at this resolution; the
  drop in the first workload is the pile resting.

## Recipe

As the first report, with these differences:

- **Build.** Lane commit `dba5461d`: `main` at `44abd960` plus the harness (cherry-picked without
  conflict) and one harness change: `Drive::Park` takes `hold_m_s` as `Drive::Ram` does. Built by
  `scripts/aws/harness.py build` on a 4-vCPU c7a builder (2190 s, MEASURED).
- **Machines.** Unchanged: a 2-vCPU c7a server to itself, both clients on a second 2-vCPU c7a.
- **New workload, `house-and-hall-park`.** The `house-and-hall` poses, script and speed, but the
  drive ends 28 s after the 4 s lead (1792 ticks, DERIVED), then the service brake to a stop and no
  demand. 100 s observed.
- **Runs.** Two gate-valid runs per workload. Three further attempts (one `house-and-hall`, two
  `junction-and-house-rubble`) ended before any measurement on a machine that booted twice without
  a network; each tore down clean. The first report's `house-and-hall` had three runs; this has two.
- The first report's line that 266 to 317 pieces stayed live "after both tanks had driven on" is
  wrong: in `house-and-hall` the tanks hold throttle to the end and were still touching the heaps.
  `live` in the stats line counts awake pieces (`src/net/debris_stress.rs`).

## Tick, MEASURED (ms)

| run | ticks | ticks/s | mean | p50 | p95 | p99 | max | late ticks | late % | longest late run |
|---|---|---|---|---|---|---|---|---|---|---|
| village-drive, before 1 | 3840 | 64.0 | 1.26 | 1.27 | 1.34 | 1.42 | 2.72 | 0 | 0.0 | 0 |
| village-drive, before 2 | 3840 | 64.0 | 1.28 | 1.28 | 1.37 | 1.44 | 3.66 | 0 | 0.0 | 0 |
| village-drive, after 1 | 3840 | 64.0 | 1.26 | 1.27 | 1.37 | 1.44 | 2.75 | 0 | 0.0 | 0 |
| village-drive, after 2 | 3840 | 64.0 | 1.27 | 1.28 | 1.36 | 1.43 | 3.61 | 0 | 0.0 | 0 |
| house-and-hall, before 1 | 3058 | 51.0 | 13.47 | 16.49 | 28.25 | 39.31 | 69.52 | 1726 | 56.4 | 824 |
| house-and-hall, before 2 | 3629 | 60.5 | 6.02 | 3.28 | 21.97 | 28.53 | 65.82 | 464 | 12.8 | 202 |
| house-and-hall, before 3 | 3028 | 50.5 | 13.51 | 17.44 | 26.82 | 31.95 | 55.85 | 1893 | 62.5 | 1264 |
| house-and-hall, after 1 | 3435 | 57.2 | 6.83 | 4.13 | 29.04 | 37.23 | 109.07 | 472 | 13.7 | 462 |
| house-and-hall, after 2 | 3317 | 55.3 | 7.90 | 3.52 | 29.30 | 36.89 | 68.00 | 766 | 23.1 | 745 |
| junction-and-house-rubble, before 1 | 1769 | 32.1 | 25.91 | 31.76 | 43.86 | 47.76 | 58.57 | 1300 | 73.5 | 1208 |
| junction-and-house-rubble, before 2 | 2084 | 37.9 | 21.30 | 24.22 | 36.31 | 40.12 | 52.01 | 1547 | 74.2 | 1481 |
| junction-and-house-rubble, before 3 | 1950 | 35.4 | 22.25 | 28.51 | 39.02 | 42.44 | 55.28 | 1370 | 70.3 | 1338 |
| junction-and-house-rubble, after 1 | 1903 | 34.6 | 23.14 | 30.09 | 40.26 | 44.08 | 58.64 | 1331 | 69.9 | 1331 |
| junction-and-house-rubble, after 2 | 2092 | 38.0 | 21.08 | 26.13 | 34.63 | 36.93 | 46.16 | 1517 | 72.5 | 1505 |
| house-and-hall-park, after 1 | 6126 | 61.3 | 3.87 | 1.27 | 19.78 | 27.35 | 69.72 | 718 | 11.7 | 213 |
| house-and-hall-park, after 2 | 6294 | 62.9 | 4.12 | 1.30 | 14.71 | 24.20 | 53.39 | 288 | 4.6 | 114 |

All eight "after" runs passed the first report's validity gates.

## Stages, MEASURED (ms per tick, mean over all ticks)

Contact solve, seam, breakage and landing law are the first report's groups. Narrow phase and
solver are the physics step's own timers inside contact solve, read from each run's kept journal
(the first run's included): solver is prepare, warm start, solve, relax, restitution and store.

| run | contact solve | of it: narrow phase | of it: solver | work-budget seam | breakage | debris landing law | all other stages | awake bodies per tick, mean | peak awake in one tick |
|---|---|---|---|---|---|---|---|---|---|
| house-and-hall, before 1 | 7.37 | 2.24 | 2.83 | 2.52 | 0.90 | 0.48 | 2.21 | 194 | 470 |
| house-and-hall, before 2 | 3.11 | 0.87 | 1.02 | 0.90 | 0.35 | 0.19 | 1.45 | 90 | 384 |
| house-and-hall, before 3 | 8.09 | 2.54 | 3.14 | 1.77 | 0.81 | 0.51 | 2.33 | 221 | 542 |
| house-and-hall, after 1 | 3.81 | 1.12 | 1.26 | 0.86 | 0.40 | 0.21 | 1.54 | 105 | 479 |
| house-and-hall, after 2 | 4.60 | 1.34 | 1.68 | 0.93 | 0.44 | 0.30 | 1.63 | 122 | 513 |
| junction-and-house-rubble, before 1 | 16.41 | 5.35 | 6.37 | 3.26 | 1.33 | 1.25 | 3.66 | 522 | 972 |
| junction-and-house-rubble, before 2 | 13.42 | 4.27 | 5.52 | 2.52 | 1.07 | 1.13 | 3.16 | 377 | 662 |
| junction-and-house-rubble, before 3 | 13.40 | 4.21 | 5.46 | 3.74 | 1.04 | 1.03 | 3.04 | 385 | 695 |
| junction-and-house-rubble, after 1 | 14.77 | 4.55 | 6.16 | 2.66 | 1.20 | 1.18 | 3.34 | 419 | 732 |
| junction-and-house-rubble, after 2 | 13.45 | 4.10 | 5.67 | 2.59 | 0.96 | 0.91 | 3.16 | 357 | 645 |
| house-and-hall-park, after 1 | 1.83 | 0.49 | 0.63 | 0.49 | 0.24 | 0.10 | 1.21 | 39 | 359 |
| house-and-hall-park, after 2 | 2.03 | 0.62 | 0.65 | 0.57 | 0.21 | 0.11 | 1.21 | 47 | 335 |

The baseline is unchanged in every stage (contact solve 0.41, all other stages 0.84 to 0.85, narrow
phase 0.03). Contact solve was the largest group in 91 to 99 % of late ticks in every "after" run
with late ticks (DERIVED from the led-by counts), as before.

Over the late ticks alone, contact solve is 15.1 to 15.4 ms in `house-and-hall` (before 11.1 to
12.6) and 18.4 to 21.0 ms in the rubble workload (before 17.7 to 21.7): fewer ticks are late, and
those that remain are the collapse itself.

## Loose pieces, cores and links, MEASURED

| run | chunks fallen: house, hall | pieces at 10 s steps: awake / sleeping / frozen | server unit, % of one core | cpu0, cpu1 busy % | bytes queued per client, kB/s: mean (max) |
|---|---|---|---|---|---|
| house-and-hall, after 1 | 439, 317 | 0/0/0; 397/19/1; 256/35/334; 93/0/531; 93/0/531 | 62 | 31, 31 | 222 (506) |
| house-and-hall, after 2 | 447, 342 | 0/0/0; 429/3/0; 441/91/155; 80/0/609; 70/0/623 | 68 | 35, 34 | 250 (603) |
| junction-and-house-rubble, after 1 | 543, 439 | 279/0/0; 510/84/35; 685/75/63; 724/88/79; 694/73/145 | 119 | 60, 61 | 509 (699) |
| junction-and-house-rubble, after 2 | 415, 426 | 293/0/0; 536/93/31; 544/88/97; 409/14/312; 554/79/106 | 120 | 60, 61 | 479 (675) |
| house-and-hall-park, after 1 | 397, 337 | 0/0/0; 333/20/6; 247/30/273; 0/39/517; then unchanged | 39 | 20, 20 | 95 (592) |
| house-and-hall-park, after 2 | 408, 205 | 0/0/0; 326/19/5; 179/10/294; 110/46/328; 51/103/339; 0/46/447; then unchanged | 43 | 22, 21 | 114 (647) |

Steal was 0.00 % in every run; the baseline's server unit is 18 % of one core, as before. In
`house-and-hall` the hall lost 317 and 342 chunks, the range of the first report's two slow runs
(348, 396), and 70 to 93 pieces were awake at the end where those runs held 266 to 317.

## The parked pile, MEASURED over the recorder's clock

| from, s | park 1: mean tick ms | late % | awake bodies, mean | park 2: mean tick ms | late % | awake bodies, mean |
|---|---|---|---|---|---|---|
| 0 to 15 | 1.2 to 1.3 | 0 | 0 | 1.2 to 1.3 | 0 | 0 |
| 15 | 12.27 | 31 | 115 | 10.10 | 32 | 112 |
| 20 | 19.31 | 71 | 290 | 18.71 | 66 | 276 |
| 25 | 19.04 | 100 | 268 | 12.51 | 11 | 186 |
| 30 | 16.79 | 83 | 235 | 7.13 | 0 | 136 |
| 35 | 2.33 | 0 | 27 | 5.13 | 0 | 68 |
| 40 | 1.28 | 0 | 0 | 6.39 | 0 | 80 |
| 45 | 1.27 | 0 | 0 | 5.98 | 0 | 75 |
| 50 | 1.27 | 0 | 0 | 4.89 | 0 | 52 |
| 55 | 1.27 | 0 | 0 | 1.52 | 0 | 3 |
| 60 to 100 | 1.26 to 1.28 | 0 | 0 | 1.26 to 1.28 | 0 | 0 |

- The last awake piece: 37.5 s in run 1, 54.7 s in run 2. The script ends its drive 32 s after its
  release (DERIVED) and the hulls then brake; the offset between the script's release and the
  recorder's zero was not measured (first contact, 17.3 to 18.4 s, matches the first report's, so
  it is small). So the piles went still about 5 s and about 22 s after the drive ended (DERIVED).
- From then to the end of the 100 s, 63 and 45 s, the tick is the baseline's: 1.26 to 1.28 ms, no
  late tick, narrow phase 0.06 to 0.07 ms a tick against the baseline's 0.03.
- At the end: 0 awake, 39 sleeping, 517 frozen (run 1); 0 awake, 46 sleeping, 447 frozen (run 2).
- That the hulls stood clear of the rubble is inferred from every piece going still; the hulls'
  places were not read.

## What fits the budget (15.62 ms tick, 9.38 ms mean target)

| workload | mean against target | late ticks | fits |
|---|---|---|---|
| two tanks, no building | 1.27 ms, 14 % of target (DERIVED) | none | yes |
| a parked pile after one house and one hall wall | 1.27 ms | none | yes |
| through one house and one hall wall, driving on | 6.8 to 7.9 ms, under target | 14 to 23 %; the 10 s at the collapse run 28 to 30 ms a tick at 31 to 33 ticks a second | the mean yes, the collapse no |
| back and forth through the rubble | 21 to 23 ms, 2.2 to 2.5 times the target and 35 to 48 % over the budget (DERIVED) | 70 to 73 %, 35 to 38 ticks a second | no |

## Local rehearsals on `main`, pricing nothing

One per workload on this machine before the hosted runs, all valid. Both tanks cross in each
building workload (house and hall both lost chunks: 430 and 337; 457 and 454; 422 and 357). In the
park rehearsal every piece ended asleep or frozen (0 awake, 46 sleeping, 657 frozen), the last
awake piece 51.4 s in, about 19 s after the drive ended (DERIVED as above).

## Teardown

Every command, the three failed boots included, ended with the harness's region-wide listing at
zero: instances, volumes, network interfaces, security groups and key pairs tagged for the
harness, and live instances and volumes of any tag. A final `harness.py teardown` found nothing to
remove and printed the same zeros; a separate listing by tag counted zero instances, volumes,
security groups, network interfaces, key pairs and launch templates.

## Open

- The cost of an awake piece is unchanged, 52 to 56 µs of tick each (DERIVED): rubble a tank keeps
  driving through stays 2.2 to 2.5 times over the mean target, and the collapse itself runs every
  tick late for about 10 s.
- In `house-and-hall` 70 to 93 pieces stay awake for the last 20 s while the tanks drive on with
  the throttle held; whether the hulls still push pieces was not read.
- Three of twelve drive commands lost a machine to two boots without a network.
- The 30-tank look-ahead is still unpriced, for the first report's reasons.
