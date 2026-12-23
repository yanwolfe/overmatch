# Planks and the landing rule on the hosted server, before and after (2026-12-23)

Subject: the game server's cost a tick. Game state only: tanks, houses, loose building pieces.
The change: house timber breaks into planks with corrected nail strengths (#436), and falling pieces
crack by the landing rule (#441). Before: `v0.7.0-alpha.24`. After: `v0.7.0-alpha.25`. The two parts
ship together, so no number here separates them. Every number is MEASURED unless marked DERIVED.

## The answer
- **Within budget on the mean, on all twelve drives.** The highest is 16.50 ms against 18.75.
- **30 tanks, four of them working through houses: the change costs 1.0 to 1.6 ms a tick** (7 to 11 %,
  the same sign on three trajectories, one with a stuck tank). No tick passed 31.25 ms in either arm.
- **One new spike: an 80.4 ms tick, 65.9 ms of it the landing rule** (two tanks, trajectory 0). It held
  the next tick back 50.5 ms: under the 62.5 ms bug line by 12 ms, on one tick of 115,200 after the change.
- **A tank got stuck inside a broken building on two of six drives after the change, none of six before.** Those
  two after-means are not the cost of a tank at work.

## The drives
ms; "late" is the most a tick started late; busy is each of the two CPUs. Steal: 0.00 % on all twelve.

| drive | arm | mean | p99 | worst | over 31.25 | late | busy % | awake, peak (mean) |
|---|---|---|---|---|---|---|---|---|
| E3 t0 | before | 8.56 | 14.19 | 37.36 | 1 | 7.3 | 22 / 22 | 283 (129) |
| E3 t0 | after | 11.02 | 18.18 | **80.36** | 2 | **50.5** | 28 / 28 | 429 (191) |
| E3 t1 | before | 10.25 | 16.05 | 20.55 | 0 | 4.2 | 26 / 26 | 365 (166) |
| E3 t1 | after, tank stuck | 9.78 | 18.30 | 26.34 | 0 | 4.1 | 25 / 25 | 203 (114) |
| E3 t2 | before | 14.36 | 20.24 | 25.04 | 0 | 3.9 | 37 / 38 | 428 (282) |
| E3 t2 | after | 10.41 | 19.39 | 30.14 | 0 | 3.0 | 27 / 27 | 422 (193) |
| 30 tanks t0 | before | 14.90 | 20.92 | 24.98 | 0 | 6.2 | 37 / 37 | 313 (152) |
| 30 tanks t0 | after | 16.50 | 24.52 | 30.70 | 0 | 6.3 | 42 / 42 | 354 (210) |
| 30 tanks t1 | before | 13.78 | 20.07 | 23.08 | 0 | 5.2 | 34 / 34 | 285 (137) |
| 30 tanks t1 | after, tank stuck | 14.77 | 22.41 | 25.57 | 0 | 5.2 | 38 / 37 | 352 (171) |
| 30 tanks t2 | before | 11.61 | 19.54 | 25.20 | 0 | 5.0 | 30 / 30 | 284 (108) |
| 30 tanks t2 | after | 12.59 | 19.29 | 23.50 | 0 | 4.1 | 32 / 33 | 264 (121) |

E3 is two tanks working through a hall and a house for 600 s; its before arm repeats the 17 December
means (8.6, 10.4, 14.7) within 0.4 ms. The recorder's own contact census is in every tick, 0.16 to 0.32 ms.

## Where the cost grew

- **Avian's step grew most** with 30 tanks: 8.31 to 9.80, 7.85 to 8.47 and 6.50 to 7.07 ms. More pieces
  are awake (mean 152 to 210, 137 to 171, 108 to 121), and each house loses 149 to 172 chunks where it lost 75 to 100.
- **On E3 it has no one sign:** +1.86, -1.94 (tank stuck), -3.20 ms. It follows the awake pieces.
- **The landing rule is cheap on average and unbounded in one tick.** Its mean is 0.07 to 0.28 ms after,
  0.13 to 0.31 before. Its worst tick was 0.9 ms before; after, 65.9, 6.4 and 6.5 ms on E3 and 8.1, 3.8
  and 4.5 with 30 tanks. The 65.9 ms tick solved three landings in 420 million counted operations;
  the next costliest took 12.1 ms. Which piece landed was not looked into.

## The stuck tanks

Both stood at full throttle within half a metre of one place to the end of the 600 s.
- E3 t1: the hall's tank, driving forward, from about 40 s. Held 77 % of the drive; one leg, where the before arm made 53.
- 30 tanks t1: the tank at house_0044, reversing out, from about 125 s. Held 75 %; 10 legs of the usual 55.
The harness still calls these drives VALID: it refuses a lost tank, not a held one. Why they stuck was not looked into.

## What three trajectories cannot settle

- E3's average change. Its before arm alone spans 8.56 to 14.36 ms, more than any difference seen.
- How often a landing costs tens of ms, or whether a worse one passes the 62.5 ms line: one seen.
- How often a tank sticks: two of six against none of six is a sign, not a rate.
- Host spread: one host pair a session. Not run: 30 players' links (two clients here), rounds fired.

## How it was run

- **Workload 2 is `match-30-rubble-4.json`.** Tanks break its houses, and its load sits near the mean bar,
  where a change shows. `e4-shuttle-30-fell-3` fells houses by the harness, 650 m from any tank;
  `match-30-rubble` puts eight tanks in rubble, expected far over the bar in both arms (its plan, DERIVED).
- **Release archives, not harness builds.** Both arms are GitHub's Linux archives, checksums matched to
  the releases, renamed to what `session` reads. The raw reports' "built by `harness.py build`" is the
  harness's fixed text.
- One session a workload, c7a.large server and client machine, arms interleaved, order turned each
  trajectory. Twelve drives, twelve VALID, none discarded or rerun.
- **Gates and bars.** VALID is `drive_price.py`'s own gate on each of these drives (tanks in play, clients
  sending, unbroken ticks, houses broken, no tank lost). 31.25 ms is the step; 18.75 is the harness's mean
  target, 60 % of it; 62.5 ms late is the 30-tank plan's limit (`match-30-2026-12-22.md`). No bar comes from an earlier run's results.
- **"Late"** is a tick's start (its end stamp less its wall time) over schedule, from the earliest start so far.
- The client machine was 89 to 100 % busy; every stats period still had both clients sending.
- **Teardown** after each session and once more at the end, region-wide: instances 0, volumes 0, network
  interfaces 0, security groups 0, key pairs 0, live instances of any tag 0, volumes of any tag 0.

Raw drives, readers and their output: `tmp/hosted-planks-2026-12-23/` (ignored by git, on this machine only).
