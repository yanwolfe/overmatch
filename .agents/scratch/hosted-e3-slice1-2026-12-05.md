# Tanks in rubble on the hosted two-core server, after track contact slice 1 (2026-12-05)

Subject: the game server's step cost while tanks drive through collapsed buildings' loose pieces.
Game state only. Budget 31.25 ms a tick, bar 18.75 ms. Before: main `49273a6e3`
(`hosted-e3-repaired-2026-12-05.md`, READ). Now: lane commit `2197640f2`, main `e93338d6b` plus the
#425 bracket (the lane's next commit drops it), the last run's recipe (`run.sh`). Every number is
MEASURED (the drive named), DERIVED (inputs named) or READ (the file named).

## The answer

- **E3 is 7.7 to 8.1 % cheaper on every trajectory, on the same worlds.** Mean tick 23.49 / 22.42 /
  24.86 ms against 25.52 / 24.30 / 27.06 (MEASURED). Each trajectory steps the same world on both
  builds: every whole 60 s bin holds the same awake count. Paired bin by bin, the tick ratio is
  0.912 to 0.939 (DERIVED, `compare.py`, `e3-compare.txt`). By the old ruler that is past the
  trajectory spread (22.42 to 24.86 against 24.30 to 27.06), but slice 1 is not what moved.
- **Slice 1's own stages moved −0.10 to −0.12 ms, under 0.5 % of the tick** (DERIVED from the
  stage table, whose before figures are to 0.01 ms): the belts' pass +0.01 to +0.03, the driving
  phase −0.08 to −0.09, `bound_ecs` (0.05) deleted.
- **The other 1.8 to 2.1 ms is spread over code slice 1 does not run.** Breakage fell 14 to 16 %,
  collider poses 21 to 22 %, census and seam 11 to 12 %, contact solve 6 % (a solver constraint
  2.5 to 3.2 % cheaper, a narrow-phase pair 4.7 to 6.0 %, DERIVED: time over count). Replication
  send, outside the tick, fell 8 to 11 % (0.80 / 0.74 / 0.82 → 0.72 / 0.66 / 0.75 ms a frame,
  MEASURED, `harness/`). So the move is most likely the host's: the builds ran on different hosts.
  Against that, the idle tick (two tanks, no piece awake) held: 1.232 / 1.262 / 1.272 → 1.229 /
  1.221 / 1.273 ms. A same-host A/B would settle it; it was not run (sign-in expired).
- **#425: the face scan costs 0.062 to 0.070 ms a tick** (p99 0.101 to 0.113, max 0.241): 8.0 to
  8.2 ns a point over 7,617 to 8,723 solver points, half of `belt_settle`, 0.28 % of the tick
  (MEASURED). Indexing belt points when recorded saves at most that (DERIVED).
- **Still over the bar**, 1.20 to 1.33 times it. All three drives VALID; no tank held or lost.
- **E4 was not run, and the E3 session's teardown has no proof:** the AWS sign-in expired. With
  the old E4's 30 idle tanks (5.44 to 5.50 ms, READ, another host), one, two and three working
  tanks among 30 give 16.0 to 17.3, 26.6 to 29.1 and 37.2 to 40.9 ms (DERIVED, two hosts mixed;
  before: 17.0 to 18.4, 28.5 to 31.3, 40.0 to 44.2).

## E3 per trajectory, before → now

`scripts/aws/drive/e3-junction-shuttle.json`, 600 s, three nudges. MEASURED but the last two rows
(DERIVED as before: (mean − idle) / 2, and (18.75 or 31.25 − idle) / p).

| | trajectory 0 | trajectory 1 | trajectory 2 |
|---|---|---|---|
| run | VALID → VALID | VALID → VALID | VALID → VALID |
| tick mean, ms (share) | 25.52 (82 %) → 23.49 (75 %) | 24.30 (78 %) → 22.42 (72 %) | 27.06 (87 %) → 24.86 (80 %) |
| p95 / p99 / max, ms | 34.32 / 36.01 / 47.86 → 31.89 / 33.42 / 45.02 | 34.29 / 35.97 / 44.43 → 31.78 / 33.45 / 38.55 | 37.82 / 39.88 / 46.02 → 35.11 / 37.06 / 43.75 |
| over budget; longest run | 26.4 %; 122 → 8.0 %; 44 | 28.7 %; 109 → 7.7 %; 31 | 39.9 %; 423 → 26.3 %; 249 |
| ticks over two budgets | 0 → 0 | 0 → 0 | 0 → 0 |
| world behind at the end | 16.9 s → 1.0 s (32 ticks) | 19.6 s → 1.2 s (38) | 38.7 s → 17.7 s (566) |
| ticks more than two behind | 82 → 42 % | 96 → 67 % | 85 → 75 % |
| simulated s in 600 wall s | 583.0 → 599.0 | 580.3 → 598.8 | 561.3 → 582.3 |
| CPUs busy | 1.509 → 1.508 | 1.509 → 1.509 | 1.522 → 1.529 |
| awake: peak; mean while any | 826; 588 → 826; 586 | 845; 540 → 845; 538 | 919; 616 → 919; 617 |
| in tank islands, mean while any | 485 → 480 | 409 → 408 | 453 → 455 |
| idle tick, ms; p, µs a piece | 1.232; 41.9 → 1.229; 38.5 | 1.262; 43.2 → 1.221; 39.9 | 1.272; 42.5 → 1.273; 38.9 |
| chunks fallen, house / hall | 462 / 525 → 462 / 526 | 463 / 501 → 463 / 501 | 480 / 568 → 480 / 568 |
| a working tank, ms a tick | 12.14 → 11.13 | 11.52 → 10.60 | 12.89 → 11.79 |
| awake pieces the bar / budget holds | 418 / 716 → 455 / 779 | 405 / 694 → 439 / 752 | 411 / 705 → 449 / 770 |
| tanks: held / away; lost; pace hall / house | 0 / 0 %; none; 0.49 / 0.53, unchanged | 0 / 0 %; none; 0.51 / 0.53 → 0.51 / 0.54 | 0 / 0 %; none; 0.54 / 0.54, unchanged |

Awake means and falls differ only as the window ends at a later simulated second (tanks:
`e3-spread.txt`). The lag is steep in the tick: −8 % took trajectory 0 from 16.9 s to 1.0 s behind.

## Where E3's tick goes, before → now

ms a tick over the run, trajectory 0 / 1 / 2 (MEASURED, `e3-readings.txt`).

| stage | before | now |
|---|---|---|
| contact solve (Avian's step less the belts, contact readout, island sleep) | 19.22 / 18.10 / 20.61 | 17.99 / 17.02 / 19.29 |
| – narrow phase (pairs) | 7.42 / 6.85 / 8.05 (7,986 / 7,618 / 8,876) | 6.97 / 6.49 / 7.66 (7,977 / 7,593 / 8,862) |
| – solver (constraints) | 7.69 / 7.25 / 8.14 (2,413 / 2,284 / 2,615) | 7.48 / 7.05 / 7.88 (2,410 / 2,279 / 2,614) |
| – collider tree update; swept CCD | 1.02 / 0.94 / 1.10; 0.36 / 0.42 / 0.43 | 0.74 / 0.68 / 0.77; 0.32 / 0.37 / 0.37 |
| over-budget ticks the contact solve led | 4,918 of 4,921; 5,322 of 5,323; 7,157 of 7,160 | 1,537 of 1,539; 1,483 of 1,484; 4,905 of 4,908 |
| work-budget seam | 1.22 / 1.44 / 1.22 | 1.08 / 1.28 / 1.07 |
| breakage | 0.89 / 0.81 / 0.90 | 0.75 / 0.68 / 0.77 |
| debris landing law | 0.76 / 0.72 / 0.85 | 0.71 / 0.67 / 0.79 |
| contact census | 0.70 / 0.66 / 0.74 | 0.62 / 0.59 / 0.66 |
| collider poses | 0.58 / 0.54 / 0.59 | 0.46 / 0.42 / 0.46 |
| belts' pass (`belt_contacts` → read + settle + close) | 0.48 / 0.46 / 0.48 | 0.51 / 0.49 / 0.49 |
| driving phase; `bound_ecs` | 0.12 / 0.13 / 0.12; 0.05 | 0.04 / 0.04 / 0.04; deleted |

## Slice 1's stage brackets

ms a tick, trajectory 0 / 1 / 2 (MEASURED, `e3-readings.txt` `belts`); belt brackets debit `physics_step_us`.

| bracket | whole run | no piece awake | over-budget ticks | p99 | max |
|---|---|---|---|---|---|
| `belt_read_us` | 0.378 / 0.360 / 0.358 | 0.061 / 0.061 / 0.076 | 0.899 / 0.788 / 0.665 | 1.17 / 1.15 / 1.16 | 1.78 / 2.94 / 2.30 |
| `belt_settle_us` | 0.132 / 0.127 / 0.132 | 0.038 / 0.039 / 0.044 | 0.181 / 0.173 / 0.172 | 0.20 / 0.19 / 0.20 | 2.05 / 1.34 / 0.89 |
| `belt_close_us` | 0.001 / 0.001 / 0.001 | 0.001 | 0.001 | 0.002 | 0.016 / 0.021 / 0.017 |
| `phases_us.driving_us` | 0.042 / 0.043 / 0.042 | 0.057 / 0.056 / 0.052 | 0.045 / 0.045 / 0.043 | 0.07 | 1.77 / 1.51 / 1.14 |
| `phases_us.physics_step_us` | 17.33 / 16.39 / 18.58 | 0.35 / 0.35 / 0.54 | 24.06 / 23.82 / 25.22 | 24.98 / 24.78 / 27.92 | 34.74 / 27.73 / 31.35 |

## #425: the belt-face scan under rubble (`detail.belt_face_scan_us` around `by_owner`, MEASURED)

| | trajectory 0 | trajectory 1 | trajectory 2 |
|---|---|---|---|
| scan, ms a tick: mean; over-budget ticks; p99; max | 0.066; 0.088; 0.102; 0.159 | 0.062; 0.086; 0.101; 0.166 | 0.070; 0.097; 0.113; 0.241 |
| solver points scanned a tick; on a belt face | 8,066; 132.8 (1.65 %) | 7,617; 114.2 (1.50 %) | 8,723; 120.8 (1.38 %) |
| ns a scanned point; share of `belt_settle_us`; of the tick | 8.2; 50 %; 0.28 % | 8.1; 49 %; 0.28 % | 8.0; 53 %; 0.28 % |

The scan grows with the rubble's contacts, not the belts': 98.4 to 98.6 % of its points are on no
belt face. At 8.1 ns a point it stays under 0.1 ms a tick up to about 12,000 points (DERIVED).

## Hosted runs and teardown

ap-southeast-1, profile `overmatch`, one run at a time. The build (c7a.xlarge, 2,123 s) ended with
the region-wide proof, all 0. The E3 session's three drives landed VALID, but its teardown refused:
the sign-in had expired. E4 and the closing teardown were not run; this lane does not sign in.
**Open:** the E3 session's two c7a.large have no teardown proof. Per the harness they power off at
the session's 63 min cap and terminate (READ, `harness.py` header); nothing proves it. After a
sign-in, run `python3 scripts/aws/harness.py teardown`, then delete the run's kept state folder,
`overmatch-aws-harness/20261205t143204z-27cc` under the macOS temp folder.

## Files

`hosted-e3-slice1-2026-12-05/`: `read.py` (the last reader plus `belts`), `compare.py`, `run.sh`,
`e3-readings.txt`, `e3-spread.txt`, `e3-compare.txt`, `harness/` (per drive). Tick rows stay in `tmp/`.
