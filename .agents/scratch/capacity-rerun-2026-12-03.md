# Capacity re-run on the two-core host after chunked dispatch, the friction warm start and the block factor (2026-12-03)

Game state only: every figure is about the game server's simulation of building cells, bonds, loose
pieces and tanks driving, on the cloud harness's two-core server. The server steps at 32 Hz: a
tick's budget is 31.25 ms and the bar is a mean of 18.75 ms (60 % of it). It prices main's tip
`cdf687fab` (built as this lane's `4e856aa8b`, the same shipped sources plus these readers) with the
workloads of `capacity-rerun-2026-12-02.md` (the earlier report, build `0b8da1a58`), on the same
host type, two rounds each. The readers are in `capacity-rerun-2026-12-03/`.

Besides main, two more builds ran beside it in the same sessions: `pre`, main's tip less the
friction warm start (`563c88b58`), which steps the 2 December world tick for tick, and `old`, the
2 December build itself (`0b8da1a58`). With them each change is read on its own ticks.

## The answer

**In plain words.** On this host two of the three changes did what was forecast and the third did
not. Chunked dispatch ended E3's slow state: on the 2 December world no 10 s bin is slow, and the
narrow phase in the old slow block costs 8.2 ms a tick against 12.1, 3.9 ms off (forecast 3.3 to
4.5). The block factor took 4.8 ms off the hall's structure solve on its same eight ticks, 9.3 ms
against 14.1 in one session (forecast 3.2 to 3.9). Between them E3 falls from 26.2 to 23.8 ms a
tick with 20 % of ticks over budget instead of 35 %, six houses' felling tick from 159 to 151 ms,
and the hall's worst eight ticks from 35 to 29 ms. The friction warm start changes what the rubble
does. A pile no tank touches sleeps sooner (house_0074 in 44.5 s against 73), which nearly halves
E1's tick (12.4 to 7.0 ms). But tanks working through rubble keep 34 % more pieces awake around
them, and E3 costs 4.6 ms a tick more with it than without: 28.2 ms on main against 26.2 on
2 December, 36 % of ticks still over budget, the world 39 s behind its clock at the end. Plain
driving did not move: 30 tanks tick 5.0 ms on main and on the 2 December build in one session, one
tank 1.0 ms at rest and 1.27 ms driving, and no plain tick comes near the budget.

**The verdict.** Beside 28 others, one tank working through rubble fits at the bar (about 18.6 ms
a tick, DERIVED) and two do not fit the budget (about 32.2 ms). Without the friction warm start two
would fit the budget (about 27.8 ms) but not the bar. The limits, in order: tanks working through
rubble (13.5 ms a tick each, 2.2 ms of it the friction warm start's), each felling's own tick (35
to 40 ms a house, 151 to 156 ms for six at once), and house_0074's shatter (24.5 ms a tick for 24 s
beside 30 tanks).

## Each forecast against measurement

| change | forecast (DERIVED, by the lane that proposed it) | measured here | reading |
|---|---|---|---|
| chunked slice dispatch (`101731de6`) | 3.3 to 4.5 ms off the narrow phase in E3's slow blocks (12.06 ms there) | 3.85 to 3.92 ms off on the same ticks of the same world: 170–230 s, 8,093 pairs, 8.16–8.21 ms against 12.04–12.08 (`pre`, rounds 1 / 2); slow 10 s bins 0 of 58 against 18 of 57 | met, inside the range |
| friction warm start (`48b3f288e`) | locally, E3: 42 % fewer pieces awake in tank islands; resting piles stop creeping | under working tanks, one session, main against `pre`: 34 % more in tank islands (580 against 432), E3 +4.6 ms (+19 %), the hall's loaded window +35 % awake and +2.5 ms. Resting: house_0074 asleep in 44.5 s against 73.3 (one session, main against `old` and `pre`), and 23.6 s against 34.4 beside 30 tanks | reversed under working tanks; met in direction on resting piles |
| block factor (`3ec05bd6f`) | 3.2 to 3.9 ms off the hall's structure solve (14.5 ms at its 1.3× gate) | 4.8 ms off on the same eight ticks of the same world in one session: 9.28 ms (`pre`, 9.15 / 9.41) against 14.10 (`old`, 14.28 / 13.91); 4.9 to 5.1 ms against 2 December's 14.04–14.15 (`pre` in session D, 9.06–9.15) | met, above the range |

All MEASURED but the forecasts.

## Verdict, and the limits in order

The earlier report's form: a tick at 30 tanks is the open-ground tick plus each working tank's
cost; the bar is a mean of 18.75 ms, the budget 31.25 ms.

| | 2 December | now (main) | main less the friction warm start (`pre`) |
|---|---|---|---|
| 30 tanks on open ground, 7–10 s (MEASURED) | 4.70 ms | 5.20–5.25 ms (sessions B, D, E); `old` 5.09–5.13 in session E | 5.14–5.19 ms |
| a working tank in E3 (DERIVED: (mean − idle) / 2) | 12.5 ms | 13.5 ms | 11.3 ms |
| one working beside 28 others (DERIVED: 30 tanks' tick less one open-ground tank, 0.135 ms, plus one working tank) | 17.2 ms | **18.6 ms: at the bar** | 16.4 ms |
| two working beside 28 others (DERIVED: 30 tanks' tick plus two) | 29.7 ms | **32.2 ms: over the budget** | 27.8 ms |

The earlier report's 4.70 ms is not what the 2 December build reads today (5.09–5.13 ms in
session E, the same window); the 2 December column keeps the earlier report's own figures.

**The three remaining limits, in order:**
1. **Tanks working through rubble.** 13.5 ms a tick each, 290 pieces awake in its island; one fits
   at the bar beside 28 others, two do not fit the budget. The friction warm start is 2.2 ms of
   it; without it a working tank costs 11.3 ms and holds 216 pieces.
2. **Each felling's own tick.** 35 to 40 ms for one house, one tick over budget every felling
   (E2); 151 ms for six at once and 155 to 156 ms beside 30 tanks, 5 to 9 ticks over budget in a
   row. Chunked dispatch and the block factor took 9 ms off the six (`old` 159.5, `pre` 150.5,
   main 150.4 ms, one session).
3. **House_0074's shatter.** 756 pieces asleep in 44.5 s beside two tanks at 18.0–18.2 ms a tick,
   under the bar for the first time; 802 pieces in 23.6 s beside 30 tanks at 24.5 ms a tick, over
   the bar. Every other site of 18 sleeps within 6 s.

Not a limit at the bar: the quiet tick climbs about 69 µs for every house felled (E2), so the
map's 74 houses down would add about 5.1 ms to 30 tanks' 5.2 (DERIVED, linear past the twelve
measured).

## E3: two tanks working through rubble

`e3-junction-shuttle`, two drives, both VALID and one world on all 17,928 common ticks
(`sameworld.py`; drive 2 ends 54 ticks sooner, at the wall clock). Their first 1,760 ticks are the
junction drive's world too. The whole-observation means differ by 0.7 %.

| quantity | 2 December (2 drives) | now (2 drives) |
|---|---|---|
| whole: mean / p50 / p99 / max ms | 26.16 / 28.40 / 41.32 / 78.85 | 28.24 (28.14–28.34) / 29.10–29.30 / 41.91–42.08 / 46.57–47.12 |
| over budget, share; longest run | 35.4 %; 385 ticks | 35.7 % (35.0–36.3); 518–524 ticks |
| ticks held a second; simulated s in 600 | 30.14; 565.0 | 29.93; 561.1 |
| world behind at the end | 35.0 s | 38.9 s (38.1–39.8) |
| peak awake | 883 | 1,071 |
| awake in islands holding a tank: mean while any is awake (per tank) / peak | 431 (215) / 854 | 580 (290) / 1,003 |
| awake while any is awake, mean | – | 717 |
| p, a piece above the idle tick (DERIVED) | 43.0 µs | 38.2 µs (38.1–38.4) |
| idle tick, median | 1.22 ms | 1.21 ms |
| a working tank, per tick (DERIVED: (mean − idle) / 2) | 12.5 ms | 13.5 ms |
| chunks fallen, house / hall | 437 / 594 | 476 / 754 |
| CPUs busy | 1.41 | 1.52 |
| 9–30 s, ticks with an awake piece: mean / p99 ms; awake | 22.07 / 32.63; 438 | 21.57 / 31.08–31.61; 489 |
| narrow phase, whole: ms over pairs; µs a pair | – | 8.63 over 10,300; 0.84 |
| solver, µs a constraint (`drive_price.SOLVER`'s timers) | – | 3.02–3.06 (8.90–9.01 ms over 2,942–2,944) |
| slow 10 s bins (CPUs busy under 1.38) | 18 of 57 | **0 of 55** |
| CPUs busy by 10 s bin, lowest–highest (first bin out) | under 1.38 in 18 bins | 1.42–1.57 |
| narrow phase by 10 s bin, µs a pair | 1.06–1.07 fast, 1.49–1.51 slow | 0.70–0.93 |

All MEASURED but the rows marked. In words:
- **The slow state is gone.** No 10 s bin of either drive has CPUs busy under 1.38; the lowest is
  1.42, in the bin of the first collapse. The narrow phase costs 0.70 to 0.93 µs a pair in every
  bin, under the earlier fast state's 1.06 and half the slow state's 1.50.
- **Each piece is cheaper, and there are more of them.** p falls 11 % (43.0 → 38.2 µs) and the
  idle tick is unchanged, but the tanks keep 35 % more pieces awake in their islands (290 a tank
  against 215) and break more of the hall (754 chunks against 594). The mean tick rises 8 %, the
  share over budget stays at about 36 %, and the world loses 3.9 s more in 600 s.
- **The awake count climbs through the drive and decides which ticks are late.** Late ticks hold
  893 awake pieces on average, on-time ticks 604 (both drives alike). The first 90 s have no 10 s bin
  over 3 % late; from 400 s the awake count reaches 830 to 1,000 and 45 to 100 % of each bin is
  late. At p = 38.2 µs over a 1.21 ms idle tick the budget is reached at about 790 awake pieces and
  the bar at about 460 (DERIVED).
- **The world differs from the first collapse on** (9–30 s: 489 awake against 438), as the
  friction warm start changes every contact's warm start. It does not reproduce the local −42 %
  (section What looked wrong).
- Contact solve (Avian's step with its readout and island sleep) is 78 % of the tick, as on
  1 December: 21.9 ms, of it narrow phase 8.6 and solver 8.9.

## The standard price drives: junction rubble, and the hall's fall

`junction-and-house-rubble` (55 s) and `house-and-hall` (60 s), two rounds each in session A, every
drive VALID, each workload's two drives one world. The loaded window is 9 to 30 simulated s, the
ticks with an awake piece.

| | junction: 2 Dec | junction: now | hall: 2 Dec | hall: now |
|---|---|---|---|---|
| loaded window: mean / p99 ms | 22.49 / 33.84 | 21.61 (21.59–21.63) / 30.00–31.20 | 12.56 / 33.22 | 15.30 (15.24–15.36) / 30.55–30.88 |
| loaded window: ticks over budget | 4.2 % (28 of 673) | 1.0 % (7 of 672) | 1.3 % (6 of 448) | 0.4–0.7 % (2–3 of 446) |
| loaded window: awake per tick | 438 | 489 | 169 | 229 |
| loaded window: structure solve / seam pricing, ms a tick | – | 1.09–1.10 / 1.48–1.49 | – | 1.15–1.16 / 1.76–1.77 |
| whole: mean / p99 ms | 19.28 / 32.88 | 19.42 (19.40–19.43) / 30.60–30.79 | 5.04 / 25.99 | 5.67 (5.65–5.69) / 23.59–24.23 |
| whole: ticks over budget | 2.6 % | 0.74–0.85 % | 0.31 % | 0.10–0.16 % |
| world behind: worst / end ms | 85 / 26 | 56–66 / 24 | 72 / 2 | 37–38 / 2 |
| chunks fallen, house / hall | 420 / 477 | 454 / 424 | 412 / 293 | 421 / 311 |
| awake at 10 / 20 / 30 / 40 / 50 s | 418 / 457 / 594 / 565 / 393 | 441 / 496 / 575 / 565 / 594 | 0 / 268 / 65 / 53 / 53 | 0 / 255 / 73 / 71 / 71 |
| peak awake | 828 | 689 | 311 | 334 |

All MEASURED. Both worlds differ from 2 December's: the hall's fall is not the same fall (ticks
685–692 hold 268 awake pieces and 4,618 pairs against 207 and 3,423), so its "same eight ticks"
cannot be read. Its heaviest eight here:

| per tick, means over eight consecutive ticks | 2 Dec, ticks 685–692 (drive 1 / 2) | now: heaviest tick total, 583–590 (drive 1 / 2) | now: largest structure solve, 538–545 (drive 1 / 2) | now: junction's heaviest, 325–332 (drive 1 / 2) |
|---|---|---|---|---|
| tick ms | 35.60 / 35.29 | 29.27 / 28.89 | 24.21 / 24.34 | 33.27 / 33.36 |
| over budget | 6 / 6 of 8 | 3 / 2 of 8 | 0 / 0 | 6 / 6 |
| CPUs busy | 1.26 / 1.27 | 1.31 / 1.31 | 1.29 / 1.27 | 1.26 / 1.26 |
| structure solve, wall / CPU ms | 14.15 / 14.28; 14.04 / 14.21 | 5.31 / 6.26; 5.32 / 6.37 | 9.30 / 10.65; 9.27 / 10.62 | 11.06 / 11.62; 11.02 / 11.64 |
| seam pricing, wall / CPU ms | 8.16 / 14.33; 8.09 / 14.32 | 4.76 / 8.02; 5.02 / 7.95 | 3.69 / 6.43; 3.78 / 6.39 | 3.01 / 4.91; 3.30 / 4.82 |
| Avian's step phase ms | 9.46 / 9.29 | 14.08 / 13.85 | 7.59 / 7.71 | 14.04 / 13.85 |
| awake; pairs / touching | 207; 3,423 / 730 | 318; 4,913 / 898 | 177; 2,428 / 505 | 387; 4,665 / 1,060 |
| solve columns; factorization attempts; failed-factorization operations | 6.75; 36.6; 1.91 M | 4.75; 122.8; 0.02 M | 8.25; 76.6; 0 | 13.25; 141.1; 4.15 M |
| stiffness blocks reused / computed | 4,385 / 60 | 2,113 / 106 | 3,681 / 103 | 4,899 / 149 |

MEASURED. The operation counts read the same across the builds on the same world (`pre`, section
"Paired arms", reads 1.907 M failed operations at ticks 685–692, as 2 December did), so main's
differ because its world does.
- **The hall's fall is cheaper at its worst** (29 ms against 35.4 ms for its heaviest eight), but
  it is another fall: its structure work peaks at a different moment, with more factorization
  attempts and almost no failed factorizations.
- **The structure solve's heaviest eight here is 9.3 ms** for 76.6 attempts and 8.25 columns a
  tick, against 14.1 ms for 36.6 attempts and 6.75 columns; the junction's breach, the run's
  largest, is 11.0 ms for 141 attempts, 13.25 columns and 4.15 M failed operations.

## E1: six houses at once, and the same six beside 30 tanks

`e1-fell-6` (two tanks) and `e4x-shuttle-30-fell-6` (30 tanks: two clients, 28 scripted; the
earlier recipe, `make_workloads.py`), the six village houses felled at once at 10 s, 650 m from the
tanks; nothing goes near a pile. Session B, every drive VALID, each workload's two drives one world
on every tick; the off-plan run and `e4-shuttle-30` share one world to the felling (first
difference at tick 321). Means differ by 0.4 % and 0.5 %.

| quantity | E1, 2 Dec | E1, now | off-plan, 2 Dec | off-plan, now |
|---|---|---|---|---|
| whole 150 s: mean / p50 / p99 / max ms | 12.83 / 2.25 / 27.90 / 159.2 | 6.87 (6.85–6.88) / 1.94–1.95 / 22.67–23.05 / 151.1–151.2 | 10.23 / 6.04 / 29.54 / 164.5 | 8.63 (8.61–8.65) / 5.79–5.85 / 27.03–27.46 / 155.4–155.8 |
| over budget: ticks (share); longest run | 14 (0.29 %); 7 | 8–9 (0.17–0.19 %); 5–8 | 26.5 (0.55 %); 8 | 17–19 (0.35–0.40 %); 8–9 |
| 3 s to the felling, mean ms | 1.37 | 1.40–1.42 | 4.70 | 5.20–5.21 |
| felling tick ms | 159.2 | 151.1–151.2 | 164.5 | 155.4–155.8 |
| peak awake; frozen at the end | 732; 853 | 752; 833 | 732; 882 | 794; 879 |
| seconds from the felling to zero awake | 73.31 | **44.53** | 34.4 | **23.56** |
| over the pile (felling to zero awake): ticks, mean / p99 ms, CPUs busy | 2,346, 24.17 / 28.90, 1.49 | 1,425, 18.63–18.74 / 27.28–27.36, 1.52 | 1,100, 25.43 / 38.11, 1.44 | 754, 24.96–24.99 / 34.68–37.14, 1.53–1.54 |
| the pile's 10 s bins from 20 s: awake; tick ms | 673–722; 23.5–24.7 | 545–550; 18.0–18.2 | 633–642; 24.5–24.9 | 675; 24.5–24.6 |
| p above the idle tick (DERIVED) | 32.5 µs | 31.0–31.2 µs | 31.3 µs | 30.0–30.1 µs |
| world behind: worst / end ms | 301 / 34 | 260–272 / 0 | 430 / 171 | 294–310 / 38–51 |
| idle after the freeze, median ms | 2.04 | 1.89–1.92 | 5.86 (mean) | 5.67–5.75 |
| CPUs busy over the observation | 1.47 | 1.47–1.48 | 1.41 | 1.45 |

All MEASURED but p. Houses (both drives alike; pieces at the end, all frozen):

| house | E1 pieces, 2 Dec → now | off-plan pieces, 2 Dec → now | awake span |
|---|---|---|---|
| house_0072, 0064, 0073, 0071, 0062 | 13, 18, 14, 17, 15 → 13, 19, 14, 16, 15 | 13–18 → 13, 19, 14, 16, 15 | under 1 s, every drive (one stats line) |
| house_0074 | 776 → 756 | 805 → 802 | E1 72.5 → 44.5 s; off-plan 33.6 → 23.6 s |

- **house_0074 still shatters and is the one site that stays awake for tens of seconds:** 44.5 s
  beside two tanks, 23.6 s beside 30, against 73 s and 34 s. Its pile holds 545–550 awake pieces
  beside two tanks at 18.0–18.2 ms a tick, under the bar for the first time (the 2 December pile
  held 673–722 at 23.5–24.7 ms); beside 30 tanks it holds 675 at 24.5 ms, as before.
- **The felling tick is 5 % cheaper** (151 against 159 ms; 155.6 against 164.5 beside 30 tanks).
  Its cost is the spawn of six houses' pieces, not the structure solve.
- **The pile goes to sleep in one tick and freezes in the next**, 545 pieces at 54.56 s: 22.6–23.2
  ms (3.1 ms of it island sleep) then 11.4 ms (6.8 ms in `publication_ecs`); beside 30 tanks one
  tick of 36.1–37.3 ms (8.2–8.7 ms `publication_ecs`), the only over-budget tick after the
  felling's first second.
- **30 tanks before anything falls read 10 % over the earlier report** (5.20 against 4.70 ms over
  the same 3 s; the 2-tank window 1.41 against 1.37, +3 %), but the 2 December build itself reads
  5.09–5.13 ms over that window today, beside main in one session: the gap is that run's, not the
  code's (section "The 2 December build beside today's").

## E2: twelve houses one a minute

`e2-fell-12-every-60s`, 780 s; session B, both drives VALID and one world on every tick. Means
differ by 0.5 %.

| quantity | 2 December | now |
|---|---|---|
| whole: mean / p50 / p99 / max ms | 2.12 / 1.99 / 7.59 / 43.2 | 2.02 (2.01–2.02) / 1.91 / 6.05–6.08 / 40.2–40.3 |
| over budget | 12 ticks (0.05 %), one per felling | 12 ticks (0.05 %), one per felling |
| world behind: worst / end ms | 41 / 1 | 38 / 0 |
| peak awake | 212 | 209 |
| houses awake at once (stats lines) | – | 1 |
| CPUs busy | 1.26 | 1.27 |
| 3 s to the first felling, mean ms | 1.43 | 1.40–1.41 |
| quiet tick, fresh → after the twelfth house, median ms | 1.40–1.41 → 2.30 (+64 %) | 1.37–1.38 → 2.20–2.22 (+60 %) |
| quiet tick per felled house (DERIVED, least squares over the 13 quiet windows) | 72.9 µs | 69.0–69.6 µs |
| felling tick ms | 37.4–43.1 | 35.0–40.3 |

| house, felled at | pieces, 2 Dec → now | felling to zero awake, sim s, 2 Dec → now |
|---|---|---|
| house_0001, 10 s | 25 → 27 | 0.75 → 0.72 |
| house_0004, 70 s | 17 → 17 | 0.69 → 0.69 |
| house_0005, 130 s | 212 → 210 | 6.4 → 5.88 |
| house_0012, 190 s | 16 → 16 | 0.97 → 0.97 |
| house_0016, 0010, 0003 (250, 310, 370 s) | 14, 20, 19 → 14, 20, 19 | 0.72–0.94 → 0.94, 0.72, 0.75 |
| house_0015, 430 s | 15 → 15 | 0.72 → 0.72 |
| house_0026, 490 s | 18 → 18 | 0.72–0.94 → 0.78 |
| house_0019, 550 s | 19 → 19 | 2.4 → 2.41 |
| house_0021, 610 s | 18 → 18 | 0.72 → 0.72 |
| house_0025, 670 s | 28 → 30 | 3.6 → 3.66 |

MEASURED (the sleep times from the tick rows: the felling to the last tick with an awake piece
before the next felling). Every site sleeps within 6 s; no site stays awake for tens of seconds.
The quiet tick still climbs with each house felled, by about 69 µs, as on 2 December (65–73 µs by
its two estimators); nothing landed addresses it.

## 30 tanks on open ground

`e4-shuttle-30`, 60 s, session B, both drives VALID and one world.

| | 1 December (`1117b79fb4`, 3 drives) | now (2 drives) |
|---|---|---|
| whole: mean / p99 / max ms | 6.44 / 9.35 / 11.66 | 4.99 (4.98–5.01) / 6.85–6.90 / 7.76–8.35 |
| per tank (mean / 30, DERIVED) | 0.215 ms | 0.166 ms |
| ticks over budget | 0 | 0 |
| CPUs busy | 1.36 | 1.36 |
| physics step / narrow phase ms | 4.23 / 2.93 | 2.78–2.79 / 1.52–1.53 |
| from 10 s to the end (the tanks shuttling), mean ms | – | 5.22 |

All MEASURED but the per-tank row. 2 December ran no 30-tank drive; its 30-tank figure is the
off-plan run's 3 s before the felling, 4.70 ms, against 5.15–5.21 ms over the same window here.
The marginal tank (DERIVED: (5.18 − 1.41) / 28 over those windows) is 0.135 ms against 0.119.
Beside main in session E the 2 December build reads 4.93–4.96 ms whole and 5.09–5.13 ms over that
window, main 1.0 % over it: 30-tank driving did not move between the builds.

## Plain driving: one tank at rest, one driving

`plain-rest-1` (`Idle`: never drives) and `plain-drive-1` (`e4-shuttle-2`'s shuttle), one client's
tank at `e4-shuttle-2`'s first spawn pose, its turret sweeping, 60 s on open ground
(`make_workloads.py`; no earlier hosted run of either). Session C, every drive VALID, each
workload's two drives one world.

| | at rest | driving |
|---|---|---|
| mean / p50 / p99 / max ms | 1.005 (0.996–1.015) / 0.98 / 1.30 / 4.18–4.66 | 1.266 (1.256–1.276) / 1.26 / 1.47–1.57 / 4.39–4.69 |
| ticks over budget | 0 | 0 |
| Avian's step phase / narrow phase ms | 0.23–0.24 / 0.013 | 0.41–0.42 / 0.11 |
| CPUs busy | 1.26 | 1.22 |

MEASURED. Nothing about plain driving runs near the budget: the worst tick of four drives is
4.7 ms. Against 2 December the comparable windows are two tanks shuttling before anything falls,
the same script as `e4-shuttle-2`: 1.40–1.42 ms (E1) and 1.40–1.41 ms (E2) against 1.37 and
1.43 ms, within 3 % (MEASURED, across sessions). Thirty tanks tick within 1.0 % of the 2 December
build in one session (section "The 2 December build beside today's"). A one-tank session pairing
the 2 December build with main was not run: the harness's zone had no c7a.large capacity, twice
(section "Hosted runs").

## Paired arms: main with and without the friction warm start

The friction warm start changes the world, so main's drives cannot read the 2 December ticks. Arm
`pre` is `563c88b58`, main's tip less the friction warm start (the shipped diff to `cdf687fab` is
the friction warm start alone: Avian's contact solver files, one comment, tests); it keeps chunked
dispatch and the block factor, both stated to leave the world unchanged. Session D ran `pre` and
`main` (`4e856aa8b`) round-major on E3, the hall's fall and 30 tanks, two rounds; every drive
VALID, each arm's two drives one world on every tick, and main's E3 one world with session A's on
all 17,982 common ticks.

**`pre` steps the 2 December world.** E3: chunks fallen 437 / 594, peak awake 883, awake in tank
islands 432 (216 a tank) and peak 854, against 437 / 594, 883, 431 (215) and 854; the 170–230 s
block holds 8,093 pairs a tick against the profile's 8,092. The hall: 412 / 293 chunks, and ticks
685–692 hold 207 awake, 3,423 pairs, 730 touching, 6.75 solve columns, 36.6 factorization attempts
and 1.907 M failed-factorization operations, each the 2 December value. So both forecasts can be
read on their own ticks, and every world difference in main comes from the friction warm start.

| | E3, 0–560 s: `pre` | E3: `main` | hall, 9–30 s: `pre` | hall: `main` | 30 tanks: `pre` | 30 tanks: `main` |
|---|---|---|---|---|---|---|
| tick mean ms (round 1 / 2) | 23.68 / 23.72 | 28.15 / 28.37 | 8.06 / 8.00 | 10.56 / 10.55 | 4.980 / 4.994 | 4.987 / 4.982 |
| main less `pre`, by round | | +4.47 / +4.65 ms (+19 %) | | +2.50 / +2.55 ms (+31 %) | | +0.007 / −0.012 ms |
| ticks over budget | 19.5–20.0 % | 35.1–36.7 % | 2–3 of 672 | 3–4 of 672 | 0 | 0 |
| awake, mean a tick | 578 | 707 (+22 %) | 112 | 152 (+35 %) | 0 | 0 |
| awake in tank islands while any is awake (a tank) | 432 (216) | 580 (290), +34 % | – | – | – | – |
| Avian's pairs, mean | 7,378 | 10,290 (+39 %) | 1,636 | 2,675 | 150 | 150 |
| Avian's step phase / narrow phase ms | 17.63–17.67 / 7.15–7.16 | 21.12–21.31 / 8.60–8.74 | 4.52–4.56 / 1.36–1.38 | 6.32–6.35 / 2.00–2.03 | 2.78–2.79 / 1.52–1.53 | 2.78–2.79 / 1.52–1.53 |
| first tick the worlds differ | | 264 | | 518 | | 720 (71 ticks of 1,920) |

All MEASURED (E3 over 0–560 simulated s, which every drive reaches; the hall over every tick of
9–30 s). The rounds of each pair differ by at most 0.2 ms. In words:
- **On the host the friction warm start keeps more rubble awake under working tanks, not less**:
  34 % more pieces in tank islands in E3 and 35 % more awake in the hall's loaded window, and the
  tick rises by 4.6 ms (19 %) and 2.5 ms (31 %). The lane's local reading was 42 % fewer (W1,
  `friction-warm-start-report.md`: the same workload on the Mac's dev build, ticks 260–14,300,
  whose base world holds 459 awake a tick against the host's 578, another trajectory). Section
  "What looked wrong".
- **Where no tank works, it does what it promised**: house_0074's pile sleeps in 44.5 s beside two
  tanks and 23.6 s beside 30, against 73.3 and 34.4 s on the 2 December world (E1 measured on all
  three builds in session E, below).
- **On open ground it changes nothing that costs**: 30 tanks tick the same on both arms; 71 ticks
  of the world differ.

**E3 on `pre`, whole observation** (MEASURED, round 1 / 2, against 2 December's 600 s): mean 23.75 /
23.80 ms against 26.16; over budget 20.2 / 20.8 % against 35.4 %; 31.41 / 31.38 ticks a wall
second, 588.9 / 588.4 simulated s against 565.0; world behind at the end 11.1 / 11.6 s against
35.0 s; slow 10 s bins 0 of 58 against 18 of 57; p 38.9 / 39.0 µs against 43.0; a working tank
11.3 ms a tick against 12.5 (DERIVED); narrow phase 0.97 µs a pair over 7,401 pairs; solver 2.95 /
2.96 µs a constraint over 2,624.

**The 2 December slow blocks on `pre`** (MEASURED, round 1 / 2; `e3blocks.py`; the 2 December
figures are the five-questions profile's on the same ticks of the same world):

| block, simulated s | pairs | narrow phase ms | µs a pair | CPUs busy | tick ms |
|---|---|---|---|---|---|
| 170–230, 2 December | 8,092 | 12.08 / 12.04 | 1.493 / 1.488 | 1.32 | 31.07 / 30.97 (profiled) |
| 170–230, `pre` | 8,093 | 8.21 / 8.16 | 1.014 / 1.008 | 1.51–1.52 | 26.64 / 26.64 |
| 390–450, `pre` | 6,615 | 6.26 / 6.23 | 0.946 / 0.942 | 1.50–1.51 | 20.67 / 20.70 |
| 490–550, `pre` | 8,281 | 8.38 / 8.36 | 1.012 / 1.010 | 1.53–1.54 | 26.41 / 26.49 |
| the rest from 10 s, `pre` | 7,454 | 7.17 / 7.17 | 0.962 | 1.51–1.52 | 23.86 / 23.90 |

**The hall's eight ticks 685–692 on `pre`** (MEASURED, round 1 / 2, against 2 December's drive 1 / 2):

| per tick, mean over the eight | 2 December | `pre` |
|---|---|---|
| tick ms; over budget | 35.60 / 35.29; 6 / 6 of 8 | 29.23 / 28.90; 3 / 2 of 8 |
| structure solve, wall / CPU ms | 14.15 / 14.28; 14.04 / 14.21 | 9.15 / 9.33; 9.06 / 9.23 |
| seam pricing, wall / CPU ms (unchanged code: the cross-session control) | 8.16 / 14.33; 8.09 / 14.32 | 8.00 / 14.18; 7.80 / 14.13 |
| Avian's step phase / narrow phase ms | 9.46 / 9.29 | 8.52 / 8.50; narrow 2.72 / 2.69 |
| CPUs busy | 1.26 / 1.27 | 1.33 / 1.34 |

The hall's loaded window on `pre` (9–30 s, ticks with an awake piece): 11.50 / 11.40 ms against
12.56, awake 169.1 against 169; whole 4.62 / 4.60 ms against 5.04 (MEASURED).

## The 2 December build beside today's, in one session

Session E ran `old` (`0b8da1a58`, the 2 December build), `pre` and `main` round-major on 30 tanks,
the hall's fall and E1, two rounds: 18 drives, all VALID. `old` and `pre` step one world on every
tick of all three workloads (0 differing ticks), which settles that chunked dispatch and the block
factor leave the world as it was. `old` reproduces the 2 December figures on this host: the hall's
eight ticks 35.35 / 35.53 ms against 35.60 / 35.29, E1 12.87 / 12.98 ms against 12.83, house_0074
asleep in 73.31 s against 73.31 (MEASURED).

| MEASURED, round 1 / 2 | `old` | `pre` | `main` |
|---|---|---|---|
| 30 tanks, whole: mean ms | 4.958 / 4.927 | 4.988 / 4.966 | 4.997 / 4.985 |
| 30 tanks, 7–10 s: mean ms | 5.13 / 5.09 | 5.14 / 5.19 | 5.25 / 5.20 |
| 30 tanks: narrow phase / belt contacts / driving ms | 1.46–1.49 / 0.75 / 0.41 | 1.50–1.52 / 0.74–0.75 / 0.42 | 1.53 / 0.74 / 0.41–0.42 |
| hall, ticks 685–692: tick ms | 35.35 / 35.53 | 29.32 / 30.38 | another world |
| hall, ticks 685–692: structure solve, wall ms | 14.28 / 13.91 | 9.15 / 9.41 | another world |
| hall, ticks 685–692: seam pricing, wall ms | 8.23 / 8.21 | 8.00 / 8.28 | another world |
| hall, loaded 9–30 s: mean ms; awake | 12.55 / 12.64; 169 | 11.54 / 11.54; 169 | 15.34 (round 1); 229 |
| E1, whole: mean ms | 12.87 / 12.98 | 12.41 / 12.39 | 6.97 / 6.94 |
| E1, felling tick ms | 159.5 / 162.9 | 150.5 / 150.1 | 150.4 / 150.1 |
| E1, felling to zero awake: s; ticks' mean ms | 73.31; 24.26 / 24.49 | 73.31; 23.46 / 23.41 | 44.53; 19.03 / 18.92 |
| E1: house_0074 pieces; awake mean over the drive | 776; 332 | 776; 332 | 756; 160 |

- **30 tanks on open ground cost the same on the three builds**: main is 0.05 ms (1.0 %) over
  `old`, the narrow phase 0.05 ms of it. The earlier report's 4.70 ms is not what `old` reads
  today over the same window (5.09–5.13 ms), so that gap belongs to that run and not to a change
  in the code.
- **The block factor: 4.8 ms off the structure solve in one session** (14.10 → 9.28 ms, the
  means of the rounds), with seam pricing, which neither change touched, equal (8.22 against 8.14).
- **E1: chunked dispatch and the block factor take 0.5 ms off the mean and 9 to 13 ms off the
  felling tick; the friction warm start takes 5.5 ms more off the mean** (`pre` 12.40 → main 6.96
  ms, −44 %), by putting the pile to sleep 29 s sooner.
- **Main's second hall drive left the shared world at tick 535** (a lift impulse differs in its
  fifth digit, then a belt's sweep), the only one of six main hall drives across sessions A, D and
  E that did. It is reported apart and kept out of the comparisons; on its own trajectory main's
  loaded window holds 312 awake at 18.93 ms (section "What looked wrong").

## What looked wrong

- **The friction warm start's gain under working tanks did not reproduce on the host; it
  reversed.** Locally, on one trajectory of E3, it cut the pieces awake in tank islands by 42 %;
  here, on another trajectory of the same workload (the host's base world holds 578 awake a tick
  against the Mac's 459), it raises them by 34 % and the tick by 19 %, and the hall's loaded window
  by 35 % and 31 %. Its gain on resting piles with no tank near does reproduce (house_0074 sleeps
  in 44.5 s against 73 s). The rounds here repeat one world exactly, so they say little about how
  far another trajectory would move these figures; the one other trajectory this run met (next
  item) moved the hall's loaded window on main further up, to 312 awake.
- **One drive left its workload's shared world.** Main's second hall drive in session E parts from
  the world of main's other five hall drives (sessions A, D, E) at tick 535: a lift impulse differs
  in its fifth digit, then a tank belt's sweep tests a different count, and the worlds drift
  apart. Every other workload's drives, on every build, repeat one world on every tick. The tick
  rows do not say whether an input landed on a different tick or the server stepped the same
  inputs differently. The drive is VALID by the harness's gates; it is reported apart and kept out
  of the comparisons.
- **The two-client machine runs at 98–100 % of its CPUs** (each client at 98–99 % of a core; the
  harness's samplers). Inputs reached the server on the same ticks wherever the worlds matched; if
  the drive above is an input landing late, this is a candidate cause.
- **E3 on main ends 38.9 s behind its clock in 600 s.** Late ticks hold 893 awake on average, and
  from 400 s the awake count reaches 830 to 1,000 with 45 to 100 % of each bin late.
- **House_0074's pile freezes in one tick beside 30 tanks that costs 36–37 ms** (8.2–8.7 ms in
  `publication_ecs`), the only over-budget tick after the felling's first second.
- **Eight of the sixteen hosted runs failed or were aborted, none for the game's sake**: five
  because the Mac slept (lid closed, or a forced sleep on a low battery) or its public address
  changed and the harness lost its SSH to the machines, three because the harness's zone had no
  c7a.large capacity (it launches in one fixed zone). A ninth attempt was refused before launching
  anything. One teardown's proof query failed sign-in once; a read-only proof right after it was
  signed in and found nothing. Section "Hosted runs".

## Unknowns

- **Another trajectory.** Each workload here is one world per build; whether the friction warm
  start keeps more rubble awake under working tanks on other sites, other spawns or another
  machine architecture is not measured beyond E3's junction, the hall's site, and the one stray
  hall trajectory (all three on the same side).
- **Past 1,000 awake.** Main's E3 peaks at 1,071 awake; p is not read in bins above that.
- **Two piles at once, three collapses at once, four cores**: not run.
- **The map's 74 houses**: the quiet tick's 69 µs a felled house is measured to twelve houses and
  carried linearly to 74.
- **One tank, the 2 December build against main**: not run (no capacity in the harness's zone);
  plain driving rests on 30 tanks in one session (+1.0 %) and the two-tank windows (within 3 %,
  across sessions).

## Method

- **Readers** (`capacity-rerun-2026-12-03/`): `capread.py` holds the estimators; `e3.py`,
  `e3blocks.py`, `w5.py` (the standard drives), `fell.py` (E1, the off-plan run, E2), `plain.py`,
  `pair.py` (arms of one session), `sameworld.py`, `bins.py`, `ticks.py`, `keys.py`.
  `make_workloads.py` writes the three workloads this run added (`workloads/`). The earlier
  report's scripts are not in the tree; these re-implement its stated estimators, and on the same
  world they read its counts (section "Paired arms").
- **Estimators**: a tick is over budget when its wall time passes 31.25 ms; CPUs busy is tick CPU
  over tick wall, summed; the world's lag is wall time since the first row less simulated time
  since it; the idle tick is the median tick with no awake piece; p is the summed tick above idle
  over the summed awake count, over ticks with an awake piece; a working tank is (mean − idle) / 2
  in E3; a 10 s bin is slow when its CPUs busy is under 1.38, the first bin left out; the solver's
  µs a constraint sums `drive_price.SOLVER`'s timers; two drives step one world when
  `drive_price.WORLD_FIELDS` agree on every common tick.
- **Rounds**: every workload ran two rounds, round-major. Each workload's two rounds on one build
  step one world on every tick (but for main's second hall drive in session E), so a round's spread
  is the host's timing alone: under 1 % on every whole-observation mean but the 1 ms one-tank tick
  at rest (1.9 %), and sessions A, B, D and E agree on main's means within 0.7 %.
- **Builds**: `4e856aa8b` is main's tip `cdf687fab` with the readers committed (the same shipped
  sources); `pre` is `563c88b58`, whose shipped diff to `cdf687fab` is the friction warm start
  alone; `old` is `0b8da1a58`, the 2 December build. The bay was detached at each commit for its
  build and returned to the lane branch.

## Hosted runs

Region `ap-southeast-1`, profile `overmatch`, one host at a time; the server and client machines
c7a.large (two CPUs), the builder c7a.xlarge. Every run ended in the harness's teardown and its
region-wide proof over resources tagged `Purpose=harness`.

| # | run | outcome | teardown | proof |
|---|---|---|---|---|
| 1 | build of `cdf687fab` | aborted: the Mac slept with its lid closed and its public address changed; the build's polls lost the machine; interrupted | 1 machine, 1 group | all 0 |
| – | build of the bay with the readers uncommitted | refused by the harness before launching anything | – | – |
| 2 | build of `4e856aa8b` (main's tip and the readers) | built in 2,667 s | 1 machine, 1 group | all 0 |
| 3 | session: E3 | failed: the Mac slept on a low battery during the client's upload; the machines powered off at the session cap | 0 machines (already off), 2 groups | all 0 |
| 4 | session A: E3, junction rubble, the hall's fall, two rounds | 6 drives, all VALID | 2 machines, 2 groups | all 0 |
| 5 | session B: E1, the off-plan run, E2, 30 tanks, two rounds | 8 drives, all VALID | 2 machines, 2 groups | all 0 |
| 6 | build of `563c88b58` | aborted: the Mac's public address changed and the SSH rule no longer admitted it; interrupted | 1 machine, 1 group | all 0 |
| 7 | session C: plain driving | failed: the Mac was put to sleep on battery; the server powered off at the session cap | 1 machine, 2 groups | all 0 |
| 8 | session C again | failed: the Mac slept with its lid closed; a copy to the server lost its connection | 0 machines, 2 groups | the harness's query failed sign-in once (exit 3); a read-only proof right after: all 0 |
| 9 | session C, third | 4 drives, all VALID | 2 machines, 2 groups | all 0 |
| 10 | build of `563c88b58` again | built in 2,239 s | 1 machine, 1 group | all 0 |
| 11 | session D: `pre` and `main` on E3, the hall's fall, 30 tanks, two rounds | 12 drives, all VALID | 2 machines, 2 groups | all 0 |
| 12 | build of `0b8da1a58` | built in 2,310 s | 1 machine, 1 group | all 0 |
| 13 | session E: `old`, `pre` and `main` on 30 tanks, the hall's fall, E1, two rounds | 18 drives, all VALID | 2 machines, 2 groups | all 0 |
| 14–16 | session F: `old` and `main` on one tank at rest and driving, three attempts | failed at launch: no c7a.large capacity in the harness's zone | 0 machines, 2 groups each | all 0 |
| 17 | the closing teardown (`harness.py teardown`) | nothing left to remove | 0 machines, 0 groups | all 0 |

"All 0" is the proof line: instances 0, volumes 0, network interfaces 0, security groups 0, key
pairs 0, live instances (any tag) 0, volumes (any tag) 0. After each run its state folder under the
harness's temporary directory was deleted, once the drives the report reads had been copied out.

The closing teardown's proof, verbatim: proof, region-wide, tagged Purpose=harness: instances 0,
volumes 0, network interfaces 0, security groups 0, key pairs 0, live instances, any tag 0,
volumes, any tag 0.
