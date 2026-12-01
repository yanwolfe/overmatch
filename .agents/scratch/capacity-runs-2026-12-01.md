# How many tanks and falling buildings one game server holds: hosted capacity runs (2026-12-01)

This report prices the game server's tick with many tanks and with buildings felled at once. Its
subject is game state only: tanks, building chunks felled by the recorder, loose pieces. It follows
the plan `.agents/scratch/capacity-measure-plan-2026-12-01.md` (read 30 tanks as the target, 60 as
the stretch) on the harness of `.agents/scratch/capacity-lane-report.md`. One build of main
(1117b79fb4), the two-core host (c7a.large server, c7a.large client machine, ap-southeast-1), three
rounds per workload. The budget is 31.25 ms a tick at 32 Hz; the bar is a mean at or under 60 % of
it, 18.75 ms.

Status: E4 (tanks), E1 (piles), E2 (accumulation), E3 (settling with tanks) and an off-plan run of
30 tanks beside E1's largest pile are complete, three drives each. E5 could not run (no four-core
arm fits the quota here), so σ is DERIVED.

## The answer

**In plain words.** At the target, 30 tanks, the two-core server holds three houses coming down at
once with room to spare, when they come down in a few large pieces: 7 ms a tick on average against
the 31.25 ms budget. The limit is houses that shatter. Seven of the eighteen house sites felled
break into 570–880 pieces that stay awake from 26 s to more than three minutes with no tank near,
and every awake piece costs about 31 µs a tick, with no ceiling up to 3,160 pieces. One shattered
pile beside 30 tanks holds the server at its budget: 30.6 ms a tick, 1.6 times the bar, for 75 s.
Felled a minute apart, shattered piles overlap. Two awake at once would put 30 tanks at about 59 ms
(1.9 times the budget) and four at about 104 ms (3.3 times), DERIVED from the per-piece cost
measured beside two tanks. With only two tanks and one felling a minute, the game clock fell 87 s
behind in 13 minutes. Tanks working through rubble are the second limit: each keeps about 210
pieces awake in its own island for as long as it works, about 13 ms a tick, so two working tanks
among 30 would put the server at its budget (about 32 ms, DERIVED). Parked, tanks let a pile sleep
in about 20 s. A bigger server does not fix either: four cores buy at most 23–29 % at these loads
(DERIVED). By the plan's rule this is a rethink, because awake pieces and the idle tick both
ratchet up with each collapse. The fix the numbers point at is rubble that sleeps in seconds, as
the other eleven sites' piles do, and fewer pieces kept awake around a working tank.

1. **At the target, 30 tanks with three houses felled at once, the two-core server holds with room
   (MEASURED, three drives that step one world).** None of these three houses shatters.
   - Over the 150 s observation the mean tick is 6.97 ms (6.93–6.99): 22 % of the budget, 0.37 of
     the bar, so 2.7 times under it. p99 is 9.85 ms.
   - The felling is one spike, not a load. Its own tick costs 94.9 ms (94.6–95.4), 3.0 times the
     budget. The 34 ticks from the felling to the last awake piece (1.06 s) average 20.3 ms: 65 %
     of the budget, 1.08 times the bar. Two or three ticks of 4,800 are over budget.
   - The world falls 123–127 ms (4 ticks) behind the wall clock and is back within one tick
     0.41 s after the felling. At the end it is 4–5 ms behind.
2. **The worst collapse measured at the target: 30 tanks and six houses, one of which shatters
   (MEASURED, off-plan, three drives).** house_0074 comes down as 845 pieces in one island that
   stays awake for 75.6 s. Over that pile the tick averages 30.6 ms: 98 % of the budget, 1.63 times
   the bar. 17 % of the observation's ticks are over budget, the server holds 31.0 of 32 ticks a
   second, and the world ends 4.7 s behind (5.0 s at worst), lost for good. The felling tick costs
   158.7 ms. After the pile freezes, 30 tanks tick at 7.5 ms beside its 994 frozen pieces.
3. **Collapses a minute apart accumulate (MEASURED, E2, two tanks, twelve houses).** Felled every
   60 s, shattered piles overlap: 1,705 pieces awake at the peak, every tick over budget at about
   50 ms for 80 s, a mean of 23.6 ms over 780 s, and the world 87–88 s behind at the end. Felled
   every 20 s: 3,160 awake and still rising at the end, ticks of about 100 ms, a mean of 38.7 ms,
   20.7 of 32 ticks a second held, and the world 141–142 s behind after 400 s.
4. **Tanks working through rubble keep it awake; parked tanks do not (MEASURED, E3, two tanks).**
   Shuttling through their breaches for 600 s, two tanks keep 573 pieces awake on average, 417 of
   them in the islands that hold a tank: r = 209 pieces per working tank, against the plan's
   DERIVED 27–44. Each such piece costs 45 µs. The tick averages 26.8 ms (86 % of the budget),
   28.6 % of ticks are over budget, and the world loses 14–18 s in 600 s: 12.8 ms a tick per
   working tank (DERIVED). Parked on the rubble, the same tanks let it sleep 22.3 s after the first
   piece woke; parked off it, 19.8 s.
5. **The stretch, 60 tanks with three houses felled at once (MEASURED):** mean 11.43 ms (37 % of
   the budget, 0.61 of the bar, 1.6 times under it), p99 16.4 ms. The felling tick costs 96.9 ms
   (95.8–97.4); the 39-tick fall window (1.22 s) averages 25.2 ms (81 % of the budget). Six or seven
   ticks are over budget. The world falls 165–174 ms (5.4 ticks) behind and is back within one tick
   0.77 s after the felling.
6. **Seven house sites of eighteen shatter, and their piles stay awake (MEASURED, no tank near).**
   Each house loses 890–941 of its 1,077 chunks. At eleven sites they come down as 13–221 loose
   pieces that sleep within 0.7–10 s. At seven (house_0074 of E1's six; house_0004, 0012, 0015,
   0019, 0021 and 0025 of E2's twelve) they come down as 571–883 pieces in one island that sleeps
   after 26 to 208 s, and four of those piles were still awake when an observation ended. Which
   sites shatter repeats in every drive and under either order of fellings; how long a pile stays
   awake depends on the order (house_0004: 26 s or 208 s). The plan's DERIVED 150–360 awake pieces
   per collapse came from tanks driving through buildings.
7. **Where a felling's cost goes (MEASURED, 30 tanks, three houses, drive 1).** The felling tick is
   the structure law ("breakage", 60.3 ms) and collider spawn (23.5 ms). The next tick (60.2 ms) is
   the new pieces' collider rehoming (18.3 ms) and the physics step's collider tree (9.0 ms). Then
   come ticks of 26–32 ms in which the debris landing law takes up to 13.7 ms. The felling tick
   grows less than in proportion to houses felled at once: 40, 90 and 153 ms for one, three and six
   (two tanks); felled 5 s apart, three houses cost three 40 ms ticks. It barely grows with tanks
   (93.2, 94.9 and 96.9 ms for three houses beside 2, 30 and 60 tanks), and on a busy world it adds
   to the tick of the piles already awake (up to 104 ms in E2).
8. **Tanks cost 0.157 ms a tick each, and the line holds from 2 to 60 (MEASURED fit).**
   tick = 1.46 + 0.157 × tanks ms over 18 drives on open ground. Residuals are −0.17 to +0.29 ms.
   The slope between neighbouring counts eases from 0.19 to 0.14 ms a tank, as CPUs busy rises from
   1.24 (2 tanks) to 1.36 (30) and 1.50 (60). At 30 tanks the physics step is 66 % of the tick, and
   most of that is Avian's narrow phase: 2.93 ms for 150 collider pairs, the tanks against the
   ground and each other. Belt contacts take 0.74 ms (11 %), driving 0.43 ms, collider poses 0.30 ms.
9. **An awake piece costs 30–32 µs a tick, beside 2 tanks or 30, to 3,160 pieces (DERIVED from
   MEASURED ticks).** Above the idle tick: 32.0 µs in E1's shattered pile, 31.9 µs in E2's four
   piles, 30.2 µs in the shattered pile beside 30 tanks; 29.7–34.7 µs in every bin from 500 to
   3,249 awake. That is under the plan's 53–81 µs, and no faster than linear. Tanks and piles add.
   Under working tanks a piece costs 45 µs (E3). A frozen piece costs 0.39 µs a tick (DERIVED, E2):
   ten houses' 3,493 frozen pieces add 1.35 ms; which passes carry it is in "Quiet windows by
   stage".
10. **The model's predictions at 30 tanks (two cores MEASURED where run, otherwise DERIVED; four
   cores DERIVED from σ = 2 − CPUs busy, a best case):**

   | world | tick, 2 cores | for how long | tick, 4 cores |
   |---|---|---|---|
   | no collapse | 6.44 ms MEASURED (fit 6.17) | – | 5.3 ms |
   | 1 house, not shattering | felling 45 ms, then 12.6 ms DERIVED (30 tanks' 6.4 + E1's 38.4 and 6.2) | 0.7 s | 36, then 11.2 ms |
   | 3 houses at once, none shattering | felling 94.9 ms, then 20.3 ms MEASURED | 1.06 s | 76, then 17.0 ms |
   | 6 houses at once, one shattering | felling 158.7 ms, then 30.6 ms MEASURED | 75.6 s | 127, then 23.9 ms |
   | one shattered pile awake (760–880 pieces) | 30–34 ms DERIVED, 30.6 MEASURED | 26–208 s | 23–26 ms |
   | two shattered piles awake (about 1,700) | 59 ms DERIVED | while both last: 80 s in E2 | 43 ms |
   | four shattered piles awake (about 3,160) | 104 ms DERIVED | still rising when E2 ended | 76 ms |
   | one of the 30 tanks working through rubble | 19.2 ms DERIVED | while it works | 14.7 ms |
   | two of the 30 working through rubble, at separate sites | 32.0 ms DERIVED | while they work | 24.5 ms |
   | four of the 30 working through rubble | 57.6 ms DERIVED | while they work | 44 ms |

   The DERIVED pile rows are 30 tanks' 6.44 ms plus 31 µs per awake piece; the working-tank rows
   add E3's 12.8 ms per working tank. Four-core factors are (1 + σ)/2 with σ from each world's
   two-core CPUs busy: the felling tick 1.40–1.42 (×0.80), one house's fall 1.23 (×0.89), three
   houses' fall 1.33 (×0.84), one pile beside 30 tanks 1.44 (×0.78), two to four piles 1.54–1.58
   (×0.71–0.73), two working tanks 1.47 (×0.77), 30 tanks alone 1.36 (×0.82).
11. **The decision rule (thresholds read at 30 tanks) says rethink.** Its third rethink clause is
    met: awake pieces stack up with each collapse whenever piles outlive the cadence (to 1,705 at a
    felling a minute, to 3,160 and rising at one every 20 s), and the idle tick climbs 0.39 µs per
    frozen piece (+95 % after ten houses). The other two rethink clauses are not met: the tick at
    three collapses passes 62.5 ms only when they shatter (DERIVED 85 ms for three shattered piles),
    and then σ is 0.42–0.46, under 0.6; the per-piece slope stays flat with pile count. Three
    scale-and-settle clauses fail as well: piles sleeping within 15 s, the idle tick within 10 %
    after twelve houses, and the second core (1.38–1.58 CPUs busy, four cores DERIVED 11–29 %). The
    rule has no clause on r; E3 puts it at 209 pieces per working tank, five to eight times the
    plan's 27–44.
12. **What a larger server buys (DERIVED, best case).** With σ 0.42–0.77 measured as CPUs busy,
    four cores cut a tick to 0.71–0.89 of two cores' and eight to 0.57–0.83. One shattered pile
    beside 30 tanks would tick at about 24 ms on four cores and about 20.5 ms on eight: under the
    budget, still over the bar. Two piles awake at once stay over the budget on four cores (43 ms)
    and on eight (about 35 ms). Two working tanks among 30 would tick at about 24.5 ms on four
    cores, four working tanks at about 44 ms. Because awake pieces cost without a ceiling and stack
    when piles outlive the cadence, no core count holds a village felled a minute apart.

## Capacity model

tick = (b + a·tanks + p·awake + f·frozen) × (σ + (1 − σ)·2/cores), the plan's form with a frozen
term added from E2. The felling tick and the second after it are not in this form; item 7 and E1
give them.

| Coefficient | Plan, DERIVED | This report | Label, source |
|---|---|---|---|
| b, fixed | b + 2a = 1.38–1.44 ms | 1.46 ms | MEASURED, E4 fit |
| a, per tank, open ground | 0.2–0.7 ms | 0.157 ms (0.19 at 2–4 tanks, 0.14 at 30–60) | MEASURED, E4 fit |
| p, per awake piece | 53–81 µs | 30–32 µs above the idle tick (E1 32.0, E2 31.9, off-plan 30.2); flat from 500 to 3,160 pieces in one to four piles; 45 µs under working tanks (E3) | DERIVED from MEASURED ticks |
| f, per frozen piece | – | 0.39 µs, on a line through six quiet windows from 25 to 3,493 frozen pieces | DERIVED from MEASURED ticks, E2 |
| σ, serial share | 0.65–0.75 | 0.64 at 30 tanks, 0.50 at 60, 0.67 in three houses' fall, 0.50–0.56 with one shattered pile, 0.42–0.46 with two to four, 0.53 with two working tanks | DERIVED: σ = 2 − CPUs busy; E5 not run |
| pieces per collapse | 150–360 awake at the peak | 13–221 at eleven sites of eighteen; 571–883 at the seven that shatter | MEASURED, E1, E2, E4 and off-plan, no tank near |
| seconds to zero awake, no tank near | 8–9 after the tanks park (MEASURED, passes) | 0.7–10 at the eleven; 26–208 at the seven, four piles still awake when an observation ended (after 22–108 s) | MEASURED |
| felling tick above the idle tick, houses at once | – | 38.4 ms (1), 88.5 (3), 150.5 (6) | MEASURED, E1 |
| r, pieces kept awake per working tank | 27–44 | 209 shuttling through rubble (mean over 600 s; 795 at the peak for two tanks); 111 stopped on a pile while it settles; 45 driving through once | MEASURED, E3, awake pieces in islands holding a tank |
| a working tank, per tick | 1.4–3.6 ms (r × p) | 12.8 ms | DERIVED from MEASURED, E3 |

## Decision rule

The plan's rule, its thresholds read at 30 tanks:

| clause | reading | MEASURED or DERIVED |
|---|---|---|
| scale: p under 60 µs and linear to 1,000 pieces | met: 30–35 µs a piece, no worse than linear to 3,160 pieces | DERIVED from MEASURED |
| scale: three separate piles keep ≥ 1.6 CPUs busy | not met: 1.38 for three small piles, 1.51–1.58 for up to four shattered ones | MEASURED |
| scale: or four cores cut the tick by 30 % | not met: 11–22 % at the loads of small piles, 25–29 % at those of large ones | DERIVED (E5 not run) |
| scale: piles without tanks reach zero awake within 15 s | met at eleven sites of eighteen (0.7–10 s); not at the seven that shatter (26–208 s) | MEASURED |
| scale: idle tick after 12 houses within 10 % of fresh | not met: +95 % after ten (1.61 to 3.06 ms); after twelve the piles were still awake | MEASURED |
| scale: a under 0.3 ms | met: 0.157 ms | MEASURED |
| rethink: 30 tanks with three collapses exceed 62.5 ms a tick while σ stays above 0.6 | not met: 20.3 ms over three houses' fall, 30.6 ms over one shattered pile; three shattered piles at once would tick at about 85 ms, but with σ at 0.42–0.46 | MEASURED and DERIVED |
| rethink: the slope rises with pile count | not met: flat at 30–35 µs from one pile to four | DERIVED |
| rethink: awake pieces or the idle tick ratchet up with each collapse | met, both: awake pieces stack whenever piles outlive the cadence; the idle tick climbs 0.39 µs per frozen piece | MEASURED |

## E4: tick against tanks

Every drive VALID; the three rounds of each workload step the same world on every tick (world
fingerprint: awake, constraints, pairs, points, touching pairs, colours). Means over three drives,
lowest to highest in brackets where they differ. Open ground, no awake piece: the whole 60 s.

| tanks | mean ms | p99 ms | max ms | CPUs busy | physics step ms | Avian narrow phase ms | belt contacts ms | driving ms | collider poses ms | send ms a frame | bytes per link kB/s |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 2 | 1.62 | 2.00 | 5.84 | 1.24 | 0.74 | 0.37 | 0.06 | 0.11 | 0.09 | 0.16 | 7.3 |
| 4 | 2.01 (2.00–2.01) | 2.63 | 5.66 | 1.25 | 1.03 | 0.57 | 0.11 | 0.13 | 0.10 | 0.17 | 10.8 |
| 8 | 2.68 (2.67–2.69) | 4.11 | 9.87 | 1.23 | 1.45 | 0.85 | 0.23 | 0.21 | 0.13 | 0.19 | 17.6 |
| 16 | 4.09 (4.08–4.10) | 5.95 | 7.72 | 1.28 | 2.51 | 1.64 | 0.41 | 0.29 | 0.19 | 0.23 | 31.4 |
| 30 | 6.44 (6.40–6.49) | 9.35 | 11.66 | 1.36 | 4.23 | 2.93 | 0.74 | 0.43 | 0.30 | 0.30 | 57.6 |
| 60 | 10.68 (10.54–10.79) | 15.32 | 20.37 | 1.50 | 7.20 | 5.06 | 1.45 | 0.66 | 0.51 | 0.43 | 113.1 |

"Physics step" is the report's contact-solve row: Avian's step with its contact readout and island
sleep. "Send" is outside the tick. No open-ground tick was over budget; the world never fell more
than 17 ms behind.

Fit (DERIVED from the 18 drives): tick = 1.457 + 0.1565 × tanks ms. Against the line: 2 tanks
−0.15, 4 −0.08, 8 −0.03, 16 +0.13, 30 +0.29, 60 −0.17 ms. A quadratic fit gives a marginal tank of
0.157 ms at 30 and 0.127 ms at 60.

### Felled beside tanks: e4-shuttle-30-fell-3 (target) and e4-shuttle-60-fell-3 (stretch)

The three houses (house_0072, house_0064, house_0073) stand about 650 m from the tanks and are felled
at once on recorder tick 321 (10 s). "Fall window": the felling tick to the last tick with an awake
piece.

| quantity | 30 tanks | 60 tanks |
|---|---|---|
| whole 150 s: mean / p50 / p99 / max ms | 6.97 (6.93–6.99) / 6.92 / 9.85 (9.52–10.12) / 94.93 (94.56–95.45) | 11.43 (11.42–11.45) / 11.37 / 16.36 (16.16–16.67) / 96.85 (95.77–97.40) |
| over budget, ticks of 4,800; longest run | 2.7 (2–3); 2 | 6.7 (6–7); 6 (4–7) |
| CPUs busy, whole | 1.37 | 1.51 |
| machine CPUs busy, % of each | 18.0, 18.1 | 30.9, 30.8 |
| 3 s to the felling: mean ms | 6.03 (5.99–6.08) | 10.22 (10.14–10.26) |
| felling tick ms | 94.9 (94.6–95.4) | 96.9 (95.8–97.4) |
| fall window: ticks, mean ms, CPUs busy | 34, 20.33 (20.18–20.42), 1.33 | 39, 25.23 (25.04–25.37), 1.30 |
| peak awake, piles (islands with an awake piece) | 46, 3 | 47, 3 |
| seconds from the felling to zero awake | 1.06 | 1.22 |
| world behind the wall clock: max / end ms | 126 (123–127) / 4 (4–5) | 170 (165–174) / 9 |
| seconds more than one tick behind; more than two | 0.41; 0.33 (0.31–0.34) | 0.77 (0.75–0.78); 0.64 (0.62–0.66) |
| after the fall, no awake piece: mean ms (5 s to the end) | 7.01 (6.97–7.04) | 11.57 (11.56–11.58) |
| chunks fallen per house | 922, 894, 917 | 922, 894, 917 |
| bytes per link kB/s | 59.7 | 116.9 |

The first five ticks from the felling (MEASURED, drive 1 of each; the largest stages):

| tick | 30 tanks | 60 tanks |
|---|---|---|
| 321 (felling) | 95.4 ms, 3 awake: breakage 60.3, collider spawn 23.5, physics step 4.6, moved bounds 3.0 | 97.4 ms: breakage 59.3, collider spawn 22.9, physics step 6.5, moved bounds 3.5 |
| 322 | 60.2 ms, 45 awake: physics step 24.9 (collider tree 9.0, narrow phase 5.6, CCD 4.1), rehome deferred 11.7, breakage 8.4, collider rehome 6.6 | 64.7 ms: physics step 29.0, rehome deferred 11.7, breakage 7.2, collider rehome 6.4 |
| 323 | 26.4 ms: physics step 18.4 (narrow phase 6.6, CCD 3.5, broad phase 3.4), breakage 2.2 | 31.2 ms: physics step 22.7, breakage 2.3 |
| 324 | 31.7 ms: debris landing law 13.7, physics step 12.8 | 40.9 ms: physics step 18.7, debris landing law 13.7 |
| 325 | 30.7 ms: physics step 13.4, debris landing law 11.1 | 37.5 ms: physics step 18.0, debris landing law 11.0 |

Over the fall window the physics step averages 10.7 ms (30 tanks) and 14.7 ms (60), breakage
2.5 and 2.2 ms, collider poses 1.3 and 1.5 ms, the landing law 1.3 and 1.1 ms.

## E1: piles

Two tanks shuttle on open ground 650 m from the houses; nothing goes near a pile. Every drive
VALID; each workload's three drives step one world on every common tick (the six-house drives end
on different ticks because their world fell behind by different amounts). Felled at 10 s.

| workload | houses felled | peak awake | piles at the peak | seconds to zero awake | felling tick ms | fall window: ticks, mean ms, CPUs busy | whole 150 s: mean / p99 ms | over budget, ticks | world behind: max / end ms | idle tick ms |
|---|---|---|---|---|---|---|---|---|---|---|
| e1-fell-1 | 1 at once | 13 | 1 | 0.72 | 40.1 (39.8–40.3) | 23, 7.86 (7.74–7.97), 1.23 | 1.74 / 2.13 | 1 | 38 / 0 | 1.70 |
| e1-fell-3 | 3 at once | 46 | 3 | 1.09 | 90.3 (88.5–93.2) | 35, 14.31 (14.02–14.66), 1.38 | 1.91 / 2.35 | 2 | 115 (111–121) / 0 | 1.82 |
| e1-fell-6 | 6 at once | 801 | 78, then 4–12 | 91.66 | 152.8 (151.3–154.7) | 2,933, 26.54 (26.37–26.66), 1.41 | 17.14 (17.00–17.25) / 32.87 | 170 (134–211) | 906 (703–1200) / 646 (436–939) | 2.28 |
| e1-fell-3-staggered | 3, 5 s apart | 13, 18, 14 | 1 each | 0.72, 0.97, 1.06 | 40.1, 39.6, 40.4 | 23 / 31 / 34, 7.83 / 7.50 / 7.16, 1.23–1.25 | 1.91 / 4.92 | 3 | 39 / 0 | 1.80 |

**What a felled house leaves (MEASURED).** Five of the six houses come down as 13 to 32 loose
pieces each and freeze within 1.1 s. house_0074, the same house asset in a similar pose (its map
entry differs from the others' only in place and yaw), comes down as 839 pieces that form one
island: 770–786 of them awake from 25 s to 100 s, the largest island holding 757–781. That island
freezes whole 91.7 s after the felling, when Avian has put every one of its pieces to sleep (the
freeze takes a whole sleeping island, `src/debris/freeze.rs`). Why this site breaks up so much more
was not chased.

**The six-house pile, over time (MEASURED, drive 3; 10 s bins).**

| sim s | tick mean ms | CPUs busy | awake | world behind at the bin's end, ms |
|---|---|---|---|---|
| 0–10 | 1.48 | 1.25 | 0 | 0 |
| 10–20 | 24.25 | 1.44 | 630 | 64 |
| 20–70 | 23.7–25.6 | 1.48–1.50 | 724–773 | 60–69 |
| 70–100 | 29.3–29.7 | 1.29–1.31 | 778–784 | 223, 453, 654 |
| 100–110 | 6.14 | 1.27 | 103 | 436 |
| 110–150 | 2.30–2.31 | 1.23–1.24 | 0 | 436 |

- For 60 s the pile costs 22–26 ms a tick and the world keeps pace about two ticks behind.
- At 70 s the tick rises to 29–30 ms with the same pile. The narrow phase's wall time rises 44 %
  (9.5 to 13.7 ms) on the same pairs (7,827 against 7,805) and about the same CPU time, and CPUs
  busy falls from 1.50 to 1.30: the narrow phase lost parallelism (DERIVED). It happens on the same
  tick in all three drives, so it belongs to the world, not the host. Its cause was not chased.
- From 70 s the world falls behind by 20–23 ms a second, to a maximum of 703–1,200 ms just after
  100 s. When the pile freezes it catches up 254–267 ms, then stays 436–939 ms behind to the end:
  that much simulated time is lost, not caught up (DERIVED from the tick stamps; the mechanism was
  not chased).

**The per-piece slope p (DERIVED by least squares from MEASURED ticks; three drives pooled,
8,703 ticks from 1 s after the felling).** tick = 4.10 ms + 29.6 µs × awake. Above the 2.28 ms idle
tick, sums over sums give 32.0 µs a piece. By awake count: 42.4 µs a piece at 400–499, 33.7 at
500–599, 31.2 at 600–699, 31.9 at 700–799 (7,935 ticks), 27.4 at 800–801. So the tick grows no
faster than the pile up to 801 pieces, the largest count reached; whether it stays so to 1,000 is
not measured. The pile holds 2,806 contact constraints at 700–799 awake (3.6 a piece).

**The felling tick against houses felled at once (MEASURED, two tanks):** 40.1 ms for one, 90.3 for
three, 152.8 for six; 40, 30 and 25 ms a house. Felled 5 s apart, three houses cost three ticks of
about 40 ms instead of one of 90, and the world never fell more than 39 ms behind.

**CPUs busy against piles (MEASURED, fall window).** One pile 1.23, three piles 1.38, the six-house
pile 1.41 (1.44–1.50 while it holds 630–773 pieces in one island, 1.29–1.31 after the narrow phase's
step at 70 s). Separate small piles do not fill the second core; a large single pile keeps about
1.5 CPUs busy until its narrow phase loses parallelism. The parallel work comes from Avian's
parallel narrow phase and solver colours over one island's pairs, not from the count of piles.

**Small piles have no per-piece rate.** Over the fall windows of one and three houses, (tick − idle)
/ awake is 320–494 µs a piece (DERIVED). That is the felling's first second (structure law, collider
spawn, rehoming, the landing law) spread over a dozen pieces, not a price a pile keeps paying.

## Off-plan: 30 tanks beside the six-house pile

Added after E1, because house_0074's pile is the case that decides the target and the plan has no
run of it beside 30 tanks. The workload `e4x-shuttle-30-fell-6` is `e4-shuttle-30-fell-3` with
`e1-fell-6`'s six houses in its event (session scratch, not committed). Three drives, all VALID,
one world on every common tick.

| quantity | MEASURED, mean (lowest–highest) |
|---|---|
| whole 150 s: mean / p50 / p99 / max ms | 19.36 (19.34–19.38) / 27.12 / 36.60 / 158.66 (157.38–160.14) |
| ticks held of 32 a second; simulated seconds in the 150 s | 31.00; 145.3 |
| over budget: ticks, share; longest run | 776 (765–797), 16.7 %; 29 |
| 3 s to the felling: mean ms | 6.04 |
| felling tick ms | 158.7 (157.4–160.1) |
| peak awake; pieces at the end, all frozen | 890; 994 |
| seconds from the felling to zero awake | 75.6 |
| over the pile (felling to zero awake, 2,419 ticks): mean / p99 ms, CPUs busy | 30.59 (30.55–30.64) / 38.43, 1.44 |
| world behind: max (at 85 s) / end, ms | 4,971 (4,898–5,034) / 4,707 (4,634–4,769) |
| after the freeze, no awake piece: mean ms | 7.52 (7.50–7.54) |
| machine CPUs busy, % of each | 47.5, 47.7 |
| bytes per link kB/s | 488 |

| sim s (drive 1, 10 s bins) | tick mean ms | over budget ticks of 320 | awake | world behind at the bin's end, ms |
|---|---|---|---|---|
| 0–10 | 4.80 | 0 | 0 | 5 |
| 10–20 | 31.99 | 130 | 703 | 1,144 |
| 20–40 | 29.46–29.50 | 42–61 | 748–757 | 1,422–1,669 |
| 40–80 | 30.30–31.36 | 82–147 | 769–785 | 2,225–4,384 |
| 80–90 | 20.37 | 87 | 414 | 4,634 |
| 90–150 | 7.53–7.74 | 0 | 0 | 4,631–4,634 |

- The pile costs as much a piece beside 30 tanks as beside two: 30.2 µs above the idle tick
  (DERIVED, three drives, 7,161 ticks), against 32.0 µs in E1. Tanks and pile add.
- The model's prediction for this pile, 30 tanks' 6.44 ms plus 29.6 µs × 758 awake = 28.9 ms, or
  plus 32.0 µs a piece = 30.7 ms, brackets the measured 30.6 ms.
- house_0074 makes 845 pieces here (839 beside two tanks). house_0071 makes 89 pieces that freeze
  5.1 s after the felling (32 and about 1 s beside two tanks); the other four, 13–18 each.
- The narrow phase's step of E1 is not seen here: its wall time rises slowly from 11.2 to 12.7 ms
  over the pile, and CPUs busy stays 1.41–1.47. The pile also freezes 16 s sooner than beside two
  tanks; the two worlds differ from the felling on.
- The world loses 1.1 s in the felling's first 11 wall seconds, then about 56 ms of simulated
  time a wall second while the pile stays awake, and never gets it back: 4.7 s, about 3 % of the
  observation.

## E5: cores

**Not run: no four-core arm fits the quota here.** The arm needs the c7a.xlarge server (4 vCPUs)
and a one-vCPU client machine within the account's five.
- c7a.medium, the plan's choice, booted without a network at launch and again after the harness's
  reboot. This is the cloud-init race `harness.py` records at REACH_TIMEOUT_S, whose note already
  says "c7a.medium in 4 of 4 (its reboot included), so no 1-vCPU c7a can serve here"; with these
  two boots it is 6 of 6 (MEASURED). The harness tore the pair down; no drive ran.
- m7a.medium and r7a.medium, the other one-vCPU x86 types without burst credits in the same
  generation, do not exist in ap-southeast-1: the harness's preflight refused each before creating
  anything.
- No other one-vCPU type was tried: none I know of passes the harness's checks (x86_64, not
  burstable), and the region's full type list was not queried. A third c7a.medium attempt was not
  made, given 6 losses in 6 boots.

**σ is therefore DERIVED from CPUs busy on two cores**, σ = 2 − B (Method):

| world | CPUs busy B | σ | four cores against two, (1 + σ)/2 | eight cores, σ + (1 − σ)/4 |
|---|---|---|---|---|
| 2 tanks, open ground | 1.24 | 0.76 | 0.88 | 0.82 |
| 30 tanks, open ground | 1.36 | 0.64 | 0.82 | 0.73 |
| 60 tanks, open ground | 1.50 | 0.50 | 0.75 | 0.63 |
| three houses' fall window, 30 tanks | 1.33 | 0.67 | 0.84 | 0.75 |
| the six-house pile, 20–70 s | 1.48–1.50 | 0.50–0.52 | 0.75–0.76 | 0.63–0.64 |
| the six-house pile, 70–100 s | 1.29–1.31 | 0.69–0.71 | 0.85 | 0.77–0.78 |

These are best cases: they assume the parallel work that fills two cores would spread evenly over
four or eight. A measured four-core arm would replace them.

## E2: accumulation

Twelve village houses about 40 m apart, felled one at a time, every 60 s from 10 s (780 s observed)
and every 20 s from 10 s (400 s observed); two tanks shuttle on open ground 117 m or more from any
map object, never near a pile. Every drive VALID; each cadence's three drives step one world on
every common tick. The events fire on the tick clock, so when the world falls behind, the
observation covers less simulated time than wall time.

| cadence | whole: mean / p50 / p99 / max ms | over budget | ticks held a second | simulated s in the observation | world behind at the end | peak awake | CPUs busy |
|---|---|---|---|---|---|---|---|
| every 60 s | 23.57 (23.50–23.64) / 26.65 / 53.73 / 82.88 | 20.4 % | 28.4 | 707 of 780 | 87.0–88.2 s | 1,705 | 1.50 |
| every 20 s | 38.74 (38.63–38.88) / 28.08 / 103.83 / 115.40 | 43.9 % | 20.7 | 266–268 of 400 | 140.8–142.2 s | 3,160 | 1.51 |

**What each house leaves (MEASURED; the same in all six drives, both cadences).**

| house | loose pieces | time to zero awake, sim s: every 60 s / every 20 s |
|---|---|---|
| house_0004 | 863–873 | 208 / 26 |
| house_0012 | 871–879 | 169–170 / 119 |
| house_0015 | 867–883 | 82 / still awake at the end, 108 s on |
| house_0019 | 571–636 | 46 / still awake, 67–68 s on |
| house_0021 | 868–879 | still awake, 82 s on / still awake, 48 s on |
| house_0025 | 856–872 | still awake, 21–22 s on / still awake, 27–29 s on |
| house_0005 | 208–221 | 8–10 |
| house_0001, 0003, 0010, 0016, 0026 | 14–25 each | about 1 |

Six of the twelve houses shatter. Which ones does not depend on the order of fellings (the same six
under both cadences), but how long a shattered pile takes to sleep does: house_0004's pile sleeps
in 26 s under one order and 208 s under the other.

**Awake pieces stack when piles outlive the cadence (MEASURED, drive 1 of each).**
- Every 60 s: 834 awake after the second felling, 1,043 after the third, 1,705 after the fourth
  with two shattered piles awake at once; every tick from 190 to 270 s sim is over budget, at about
  50 ms. The count first returns to zero at 360 s, then climbs again: 823, 795, 543, 851, and 1,696
  after the twelfth, with 1,614 still live when the observation ends.
- Every 20 s: 793, 1,010, then 800–850 while house_0012's pile lasts; 1,648 after the eighth;
  2,297 after the eleventh; 3,160 after the twelfth, four shattered piles awake at once, at about
  100 ms a tick. Still rising when the observation ends.
- The world keeps pace while one pile is awake (beside two tanks), loses 0.42 s of simulated time
  a wall second while two are and 0.71 s while four are (DERIVED from the stamps, drive 1), and
  never regains it.

**The tick once everything sleeps climbs with each house (MEASURED, quiet windows of at least 5 s,
median tick).** Fresh 1.56–1.58 ms; after one house (25 frozen pieces) 1.70–1.72; after six (2,018)
2.49–2.50; after seven (2,037) 2.55–2.56; after nine (2,922) 2.85–2.86; after ten (3,493)
3.05–3.07. That is 0.39 µs a tick per frozen piece (DERIVED, (3.06 − 1.71) / (3,493 − 25)), on a
line through all six points. Against the 3 s before the first felling (1.61 ms), +7 % after one
house and +95 % after ten. After twelve the piles were still awake; the line puts it at about
3.7 ms (DERIVED, 5,200 frozen pieces).

**p up to 3,160 pieces (DERIVED from MEASURED ticks, every-20 s drives).** 31.9 µs a piece above the
idle tick (30.9 µs by least squares); by awake count, 29.7–34.7 µs in every bin from 500 to
3,249, in one to four piles. The tick grows no faster than the pile to 3,160 pieces. CPUs busy
rises from 1.45 (500–749 awake) to 1.54–1.57 (1,250–3,249).

**The felling tick on a busy world** is the felling's 38–41 ms plus the tick of the piles already
awake: 60–67 ms with one pile awake, 81–86 ms with two, 104 ms with 2,297 pieces.

## Quiet windows by stage: which pass carries the frozen pieces

Asked for by `.agents/scratch/frozen-piece-cost-design-2026-12-02.md`, from the drives above (no
new run). A quiet window is a run of at least 160 ticks (5 s) with no awake piece. Every figure is
the median over the window's tick rows of what the recorder's per-tick rows carry; frozen pieces
and felled houses are the tick lines' own per-target counts, median over the window. Section A is
the tick's additive partition (phases after their leaf brackets are debited, plus the leaves; the
sum of A's medians is within 1–2 % of the median tick). Medians do not add exactly, so the shares
of a column need not sum to 100 %.

**Not in the drives: `entities`, and the stats line's own percentiles of `phases_us`,
`phases_cpu_us` and `physics_us`.** `drive_price.py` keeps from each stats line only `tick_hz`,
`overruns`, `cpu_pct`, `clients`, the `debris` counts (live, sleeping, frozen), the per-house counts
and the links' bytes; the server's journal is not kept in a drive's folder. The recorder's per-tick
rows carry the same phase and stage timers tick by tick, so the medians below come from them.
`physics_prepare_us` is a phase in `phases_us`, beside `physics_mass_us` and `physics_step_us`;
`physics_us` is Avian's step inside `physics_step_us`, and its sub-timers are Avian's.

**E2, felled every 60 s, drive 1 (MEASURED, tick rows 1–19,520):**

| window | tick rows | sim s | felled houses | frozen pieces | tick median µs |
|---|---|---|---|---|---|
| w1 | 1–320 | 0.0–10.0 | 0 | 0 | 1,559.8 |
| w2 | 345–2,240 | 10.8–70.0 | 1 | 25 | 1,706.3 |
| w3 | 11,533–11,840 | 360.4–370.0 | 6 | 2,018 | 2,494.8 |
| w4 | 11,865–13,760 | 370.8–430.0 | 7 | 2,037 | 2,550.1 |
| w5 | 16,419–17,600 | 513.1–550.0 | 9 | 2,922 | 2,847.8 |
| w6 | 19,090–19,520 | 596.5–610.0 | 10 | 3,493 | 3,070.7 |

The tick grows 1,510.9 µs from w1 to w6 and 1,364.4 µs from w2 to w6.

A, the additive partition (µs):

| figure | w1 | w2 | w3 | w4 | w5 | w6 | growth w1→w6 | share | growth w2→w6 | share |
|---|---|---|---|---|---|---|---|---|---|---|
| phase construction_ecs_us | 95.7 | 103.5 | 466.3 | 461.6 | 602.6 | 710.5 | +614.8 | 40.7 % | +607.0 | 44.5 % |
| phase physics_prepare_us | 101.7 | 102.8 | 300.2 | 332.0 | 395.2 | 455.5 | +353.9 | 23.4 % | +352.8 | 25.9 % |
| phase physics_step_us | 686.0 | 786.3 | 891.6 | 900.2 | 937.1 | 964.8 | +278.8 | 18.5 % | +178.5 | 13.1 % |
| phase collider_poses_us | 82.6 | 94.9 | 147.0 | 157.2 | 173.1 | 186.1 | +103.5 | 6.8 % | +91.2 | 6.7 % |
| phase physics_mass_us | 56.6 | 64.2 | 101.6 | 107.2 | 119.9 | 127.8 | +71.2 | 4.7 % | +63.6 | 4.7 % |
| stage child_collider_writeback_us | 12.8 | 16.6 | 36.5 | 39.8 | 48.0 | 52.3 | +39.5 | 2.6 % | +35.7 | 2.6 % |
| phase bound_ecs_us | 27.2 | 30.7 | 44.0 | 46.2 | 51.3 | 53.8 | +26.7 | 1.8 % | +23.1 | 1.7 % |
| phase publication_ecs_us | 30.2 | 30.0 | 32.8 | 32.8 | 34.0 | 34.5 | +4.3 | 0.3 % | +4.5 | 0.3 % |
| stage belt_contacts_us | 60.9 | 63.6 | 64.3 | 64.7 | 64.9 | 64.9 | +4.1 | 0.3 % | +1.3 | 0.1 % |
| phase driving_us | 104.3 | 108.2 | 107.8 | 107.1 | 106.1 | 108.2 | +3.9 | 0.3 % | 0.0 | 0.0 % |
| phase bot_brain_us | 4.8 | 4.8 | 7.8 | 8.1 | 8.8 | 8.2 | +3.5 | 0.2 % | +3.4 | 0.2 % |
| phase damage_consequences_us | 72.2 | 71.8 | 73.2 | 72.6 | 73.2 | 73.4 | +1.2 | 0.1 % | +1.6 | 0.1 % |
| phase fixed_tail_us | 7.0 | 7.6 | 7.4 | 7.7 | 7.6 | 8.2 | +1.1 | 0.1 % | +0.6 | 0.0 % |

Growing by under 1 µs: `contact_census_us`, `post_physics_us`, `recorded_consequences_us`,
`crumble_us`, `refit_us`, `fixed_update_us`, `fixed_commands_us`, `fixed_last_us`, `bound_us`,
`publish_us`, `contacts_us`, `fixed_first_us`, `fixed_pre_us`, `release_us`, `servos_us`,
`projectile_march_us`, `fixed_gameplay_us`.

B, nested inside `physics_step_us` (µs):

| figure | w1 | w2 | w3 | w4 | w5 | w6 | growth w1→w6 | share | growth w2→w6 | share |
|---|---|---|---|---|---|---|---|---|---|---|
| physics_us | 659.8 | 759.9 | 849.6 | 850.8 | 879.8 | 907.4 | +247.6 | 16.4 % | +147.5 | 10.8 % |
| avian collider_tree_update_us | 58.6 | 73.8 | 117.1 | 129.4 | 144.5 | 153.2 | +94.7 | 6.3 % | +79.4 | 5.8 % |
| avian narrow_phase_us | 344.3 | 373.3 | 391.1 | 379.6 | 392.0 | 398.0 | +53.7 | 3.6 % | +24.7 | 1.8 % |
| avian collider_tree_optimize_us | 2.8 | 5.1 | 8.5 | 8.2 | 8.1 | 8.0 | +5.2 | 0.3 % | +2.9 | 0.2 % |
| avian broad_phase_us | 9.9 | 12.0 | 12.4 | 12.4 | 12.3 | 12.3 | +2.4 | 0.2 % | +0.3 | 0.0 % |
| sleep_us | 5.7 | 6.1 | 6.9 | 6.8 | 6.7 | 6.8 | +1.0 | 0.1 % | +0.7 | 0.1 % |

Growing by under 1 µs: Avian's `swept_ccd_us`, `integrate_velocities_us`,
`update_velocity_increments_us`, `finalize_us`, `integrate_positions_us`, `prepare_constraints_us`,
`relax_velocities_us`, `solve_constraints_us`, `warm_start_us`, `apply_restitution_us`,
`store_impulses_us`; and `collector_us`.

C, CPU time (µs; a share is against the tick's wall growth, so a phase on both cores can pass its
wall share):

| figure | w1 | w2 | w3 | w4 | w5 | w6 | growth w1→w6 | share | growth w2→w6 | share |
|---|---|---|---|---|---|---|---|---|---|---|
| tick_cpu_us | 1,936.4 | 2,166.9 | 3,196.4 | 3,263.6 | 3,640.0 | 3,912.3 | +1,975.9 | 130.8 % | +1,745.3 | 127.9 % |
| phase cpu physics_prepare_us | 117.8 | 152.9 | 504.5 | 544.9 | 702.8 | 793.8 | +676.0 | 44.7 % | +640.9 | 47.0 % |
| phase cpu construction_ecs_us | 113.9 | 120.3 | 485.8 | 482.8 | 624.8 | 733.3 | +619.4 | 41.0 % | +613.0 | 44.9 % |
| phase cpu physics_step_us | 710.7 | 852.0 | 982.9 | 987.0 | 1,013.4 | 1,049.3 | +338.6 | 22.4 % | +197.3 | 14.5 % |
| phase cpu collider_poses_us | 101.6 | 110.8 | 164.5 | 185.5 | 206.8 | 219.7 | +118.0 | 7.8 % | +108.9 | 8.0 % |
| phase cpu physics_mass_us | 82.7 | 98.0 | 140.2 | 143.0 | 161.3 | 168.3 | +85.6 | 5.7 % | +70.3 | 5.1 % |
| stage cpu child_collider_writeback_us | 16.6 | 20.3 | 40.4 | 43.7 | 52.3 | 56.5 | +39.9 | 2.6 % | +36.1 | 2.6 % |
| phase cpu bound_ecs_us | 35.9 | 42.3 | 55.0 | 57.6 | 62.6 | 65.5 | +29.5 | 2.0 % | +23.2 | 1.7 % |
| phase cpu publication_ecs_us | 40.0 | 40.8 | 48.0 | 47.8 | 48.9 | 51.0 | +10.9 | 0.7 % | +10.1 | 0.7 % |
| stage cpu belt_contacts_us | 134.7 | 143.5 | 144.4 | 144.8 | 145.4 | 143.6 | +9.0 | 0.6 % | +0.2 | 0.0 % |
| phase cpu driving_us | 153.8 | 159.6 | 160.9 | 159.6 | 157.7 | 161.0 | +7.2 | 0.5 % | +1.4 | 0.1 % |
| phase cpu fixed_commands_us | 58.1 | 58.2 | 63.7 | 64.2 | 64.8 | 64.2 | +6.1 | 0.4 % | +6.0 | 0.4 % |
| phase cpu bot_brain_us | 9.7 | 8.0 | 10.7 | 11.1 | 11.8 | 13.3 | +3.5 | 0.2 % | +5.3 | 0.4 % |

Every other CPU figure grows by under 2 µs.

D, counts: Avian's `broad_phase_candidates` 91 → 120 from w1 to w2, then 120–122; `freeze_visits`,
`reach_movers` and `reach_queries` 0 → 2 from the first frozen island on. `pairs` (10) and every
other work counter the rows carry are flat or zero in every window.

**Across drives (MEASURED; share of the tick's growth from the fresh window to the last, %):**

| drive | windows (tick rows) | felled houses | frozen pieces | tick growth µs | construction_ecs | physics_prepare | physics_step | collider poses and writeback | physics_mass | bound_ecs | rest |
|---|---|---|---|---|---|---|---|---|---|---|---|
| e2-fell-12-every-60s, main-1 | 1–320 to 19,090–19,520 | 0 → 10 | 0 → 3,493 | 1,511 | 40.7 | 23.4 | 18.5 | 9.5 | 4.7 | 1.8 | 1.5 |
| e2-fell-12-every-60s, main-2 | same | 0 → 10 | 0 → 3,493 | 1,487 | 41.0 | 22.5 | 19.0 | 9.6 | 4.8 | 1.8 | 1.4 |
| e2-fell-12-every-60s, main-3 | same | 0 → 10 | 0 → 3,493 | 1,484 | 41.0 | 22.6 | 17.9 | 9.6 | 4.8 | 1.7 | 2.4 |
| e2-fell-12-every-20s, main-1 | 1–320 to 1,913–2,240 | 0 → 3 | 0 → 1,109 | 556 | 35.2 | 21.8 | 27.2 | 8.1 | 3.9 | 1.7 | 2.1 |
| e2-fell-12-every-20s, main-2 | same | 0 → 3 | 0 → 1,109 | 565 | 34.3 | 21.6 | 29.2 | 7.8 | 3.7 | 1.5 | 1.8 |
| e2-fell-12-every-20s, main-3 | same | 0 → 3 | 0 → 1,109 | 560 | 35.5 | 21.6 | 27.5 | 8.0 | 3.9 | 1.6 | 1.9 |
| e1-fell-1, main-1 | 1–320 to 344–4,800 | 0 → 1 | 0 → 13 | 122 | 6.0 | 3.4 | 67.6 | 12.0 | 6.0 | 2.7 | 2.3 |
| e1-fell-3, main-1 | 1–320 to 356–4,800 | 0 → 3 | 0 → 46 | 200 | 2.7 | 10.1 | 54.5 | 19.2 | 9.8 | 4.0 | −0.3 |
| e1-fell-3-staggered, main-1 | 1–320 to 675–4,800 | 0 → 3 | 0 → 45 | 261 | 4.1 | 9.7 | 56.5 | 15.9 | 7.6 | 3.4 | 2.7 |
| e1-fell-6, main-1 | 1–320 to 3,254–4,782 | 0 → 6 | 0 → 931 | 694 | 23.8 | 28.8 | 28.4 | 12.2 | 5.6 | 2.3 | −1.1 |
| e1-fell-6, main-2 | 1–320 to 3,254–4,770 | 0 → 6 | 0 → 931 | 786 | 22.9 | 26.0 | 29.0 | 11.3 | 5.3 | 2.1 | 3.4 |
| e1-fell-6, main-3 | 1–320 to 3,254–4,786 | 0 → 6 | 0 → 931 | 723 | 22.8 | 27.6 | 28.9 | 12.1 | 5.5 | 2.2 | 0.9 |

**What it says (DERIVED from the rows above).**
- Two terms with different owners. Frozen pieces grow `construction_ecs_us` and
  `physics_prepare_us`: they grow 5–11 µs and 4–25 µs when houses leave 13–46 pieces (E1), and
  carry about two thirds of the growth once thousands of pieces lie frozen (E2). Felled houses grow
  `physics_step_us` (Avian's collider tree update and narrow phase): 55–68 % of the growth when a
  house leaves few pieces, 13–19 % in E2's long windows.
- Per frozen piece, from w2 to w6 at the 60 s cadence (3,468 pieces and nine houses added):
  `construction_ecs_us` 0.175 µs, `physics_prepare_us` 0.102, `physics_step_us` 0.051, collider
  poses with writeback 0.037, `physics_mass_us` 0.018, `bound_ecs_us` 0.007; 0.39 µs in all.
- **The largest share of the 0.39 µs is `construction_ecs_us`, 41–45 %, not `physics_prepare_us`.**
  `physics_prepare_us` carries 22.5–23.4 % from fresh and 24.4–25.9 % from the one-house window at
  the 60 s cadence, 28 % from the one-house window at the 20 s cadence (drive 1), and 26–29 % in
  E1's six houses. Against the design's go line for its first lane, "a quarter or more of the growth", it
  sits on the line: under it from fresh, at or just over it from one house on.
- `construction_ecs_us` runs on one core (its CPU growth equals its wall growth, 613 against
  607 µs). `physics_prepare_us` runs on both: its CPU grows 641 µs against 353 µs of wall, so its
  share of the server's CPU time (37 % of the tick CPU's growth) is larger than its share of the
  tick.

## E3: settle with tanks

Two tanks against house_0046 and village_hall_0001, 600 s observed; the two breaches are about
700 m apart. Every drive VALID; each workload's three drives step one world on every common tick.

| workload | what the tanks do | whole: mean / p99 / max ms | over budget | world behind at the end | peak awake | awake in islands holding a tank: mean while any is awake (per tank) / peak | first to last awake piece, sim s | idle tick ms | p above idle, µs |
|---|---|---|---|---|---|---|---|---|---|
| e3-park-off | drive through the house's and the hall's long walls for 28 s, then park on open ground | 1.61 (1.60–1.62) / 14.69 / 47.99 | 7–8 ticks | 0 | 311 | 90 (45) / 242 | 16.0–35.8 (19.8 s) | 1.30 | 67 |
| e3-park-on | brake after 14 s so each hull stops in its breach, and park on the rubble | 2.28 (2.24–2.29) / 14.67 / 31.60 | 0–1 tick | 0 | 327 | 221 (111) / 252 | 16.0–38.3 (22.3 s) | 1.88 | 52 |
| e3-junction-shuttle | shuttle 22 m through their breaches for the whole 600 s | 26.80 (26.59–26.96) / 37.26 / 44.92 | 28.6 % of ticks | 13.7–18.5 s | 859 | 417 (209) / 795 | from 8.1 s to the end; 707–725 awake at the end | 1.24 | 45.3 (44–49 by awake bin; 36.4 by least squares) |

- **Parked tanks do not keep a pile awake (MEASURED).** With the tanks parked on the rubble the
  last piece sleeps 22.3 s after the first woke, against 19.8 s with them parked off it. The pieces
  beside the parked tanks end the drive sleeping rather than frozen (253 sleeping and 107 frozen,
  against 44 and 450 off the pile), and the tick afterwards is 1.88 ms against 1.30 ms. The two
  workloads fell different chunks (425 and 45 against 412 and 293), so that difference is not
  priced per piece here.
- **Working tanks keep their rubble awake for as long as they work (MEASURED).** Shuttling through
  their breaches, two tanks hold 573 pieces awake on average and 707–725 at the end. 417 of them
  are in the islands holding a tank: r = 209 pieces per working tank (peak 795 for two), against
  the plan's DERIVED 27–44. Driving through once and parking off the pile, r is 45 a tank while the
  rubble settles; stopped on it, 111.
- **A piece under working tanks costs about half as much again (DERIVED from MEASURED ticks):**
  45 µs above the idle tick, against 30–32 µs in a pile no tank touches. The contact solve is
  78 % of the tick (Avian's narrow phase 9.1 ms and solver 8.0 ms, drive 1), over 8,110 pairs and
  2,659 constraints, about 5 constraints a piece against 3.6 in E1's shattered pile.
- **Two working tanks hold the server near its budget by themselves (MEASURED):** 26.8 ms a tick
  with an idle tick of 1.24 ms, 31.1 of 32 ticks a second, and 14–18 s of simulated time lost in
  600 s. That is 12.8 ms a tick per working tank (DERIVED: (26.80 − 1.24) / 2, two sites 700 m
  apart). The plan's DERIVED model put it at 1.4–3.6 ms (r 27–44 at 53–81 µs).

## Method

The earlier hosted reports' method (`hz32-hosted-reprice-2026-12-01.md`,
`sched-batch-measure-2026-12-01.md`), with these differences:

- **Build.** `harness.py build` on a c7a.xlarge from this bay's lane branch, which stood at main's
  tip 1117b79fb4 (the commit the build record names); exit 0, 2126 s.
- **Sessions.** One arm (`main`), three rounds. E4 ran as two sessions so the headline came first:
  `e4-shuttle-30-fell-3`, `-60-fell-3`, `-30`, `-60`, then `-2`, `-4`, `-8`, `-16`.
- **Windows.** The open-ground E4 drives have no awake piece, so they read the whole observation.
  The felled drives read the whole observation, the fall window (felling tick to last awake piece),
  3 s to the felling, and 5 s to the end without an awake piece. The fall window of these drives
  is the earlier reports' "9 to 30 s with an awake piece" window exactly.
- **Estimators.** Per drive, sums over sums; per workload, the mean of its three drives with the
  lowest and highest. CPUs busy is the recorder's tick CPU over tick wall. The world's lag is each
  tick row's wall stamp since the first row minus its simulated time since then. σ from CPUs busy B
  on two cores is 2 − B (DERIVED: a tick of serial work S and parallel work P takes S + P/2 on two
  cores and keeps (S + P)/(S + P/2) CPUs busy).
- **E5 did not run** (its section), so every four- and eight-core figure is the plan's form fed σ
  from two-core CPUs busy, a best case: it assumes the parallel work spreads evenly over more cores.
- **The off-plan run** used a workload made in session scratch from two committed ones (its
  section) and is reported beside the plan's runs, not as one of them.
- **E2's idle tick** is the median tick over each run of at least 160 ticks (5 s) with no awake
  piece, paired with the frozen pieces at the stats line nearest its middle; "fresh" is the 3 s
  before the first felling. Its houses' awake spans come from the recorder's per-house stats lines,
  stamped on the wall clock, and are mapped to simulated seconds through the tick rows.
- **The fit** is least squares over every valid open-ground drive, one point per drive.
- **p** is least squares of tick on awake pieces over every tick with an awake piece from 1 s after
  the felling, the three six-house drives pooled; and, beside it, sums of (tick − idle tick) over
  sums of awake pieces, the idle tick being the median tick with no awake piece.

## What looked wrong

- **Nothing invalid.** All 54 drives (E4, E1, E2, E3 and the off-plan run) are VALID and every
  workload's three drives step one world on every common tick. No drive's server logged a refusal.
- **Seven house sites of eighteen shatter, and their piles stay awake for minutes with nothing
  touching them.** The same house asset breaks into 571–883 pieces at seven sites and 13–221 at
  eleven; the shattered piles sleep after 26–208 s, against 0.7–10 s for the rest. Which sites
  shatter repeats in every drive and in either order of fellings. This is the finding that decides
  the target. Why these sites, and what keeps a pile of 850 pieces awake for minutes, was not
  chased.
- **The six-house pile's narrow phase loses parallelism at 70 s** (wall +44 %, CPU time about the
  same, same pairs), on the same tick in all three drives. Not chased.
- **Simulated time is lost, not caught up, after a long overload.** The six-house drives end
  436–939 ms behind with 2.3 ms ticks, flat from the freeze to the end; the three drives lose
  different amounts in one world, so the loss follows wall-clock timing. In E2 the loss reaches
  87 s (felling a minute) and 141 s (every 20 s). Not chased.
- **The client machine is saturated.** Each headless client takes 97–100 % of a core and the client
  machine runs at 100 % in every drive. The clients only hold their input slots (Idle script); the
  server's two CPUs carry none of it. Hosted admission with 28 and 58 bots already in the world
  worked in all 12 drives that had them.
- **The boot race reaches c7a.large too.** In E2's first attempt the c7a.large client machine
  booted without a network at launch and again after the reboot (the harness note records c7a.large
  losing 1 boot of 11, and its design counts on the reboot winning). The retry then failed once on
  AWS listing a just-launched instance as not found (an eventual-consistency refusal the harness
  does not retry). The third attempt ran. Each failure was torn down and proven clean.
- **The felling world is quiet against a fight.** In E1, E2 and E4 the tanks shuttle far from the
  houses and nothing fires. E3 prices a tank in rubble: r is 209 pieces a working tank, five to
  eight times the plan's figure, and the tick of two working tanks (26.8 ms) is four times that of
  30 tanks on open ground.

## Hosted runs and teardown

Region ap-southeast-1, profile `overmatch`, one run after another, each ending with the harness's
own region-wide proof:

- the read-only proof before the first run, and before each later run (a signed call, so an expired
  sign-in shows between runs): all zero;
- the build (exit 0);
- session E4a, 12 drives (exit 0);
- session E4b, 12 drives (exit 0);
- session E1, 12 drives (exit 0);
- session E5 with a c7a.medium client (exit 1): the client machine booted without a network at
  launch and again after the harness's reboot, the cloud-init race `harness.py` records at
  REACH_TIMEOUT_S; no drive ran;
- E5 attempts with m7a.medium and with r7a.medium clients (exit 1 each): refused in preflight
  ("instance types do not exist"), nothing created;
- session off-plan, `e4x-shuttle-30-fell-6`, 3 drives (exit 0);
- session E2, first attempt (exit 1): the c7a.large client machine booted without a network twice;
  second attempt (exit 1): AWS reported a just-launched instance as not found; no drive ran in
  either;
- session E2, third attempt, 6 drives (exit 0);
- session E3, 9 drives (exit 0);
- the read-only proof after the last run.

`proof, region-wide, tagged Purpose=harness: instances 0, volumes 0, network interfaces 0, security groups 0, key pairs 0, live instances, any tag 0, volumes, any tag 0`

## Not verified

- **Nothing local.** This Mac was under a load restriction: no local compile, rehearsal or test.
  The plan's local rehearsal of each workload was skipped; the hosted drives are the only runs.
- **Four cores.** E5 could not run (its section); σ is DERIVED from two-core CPUs busy, and the
  four-core predictions are best cases nobody measured.
- **Why seven sites shatter and their piles stay awake, why the narrow phase steps at 70 s, and why
  lost simulated time is not caught up.** Each repeats in every drive; none was chased.
- **The idle tick after twelve houses.** In both E2 cadences piles were still awake when the
  observation ended; the 3.7 ms figure is the frozen-piece line extended, DERIVED.
- **The entity count of a quiet window.** The stats line's `entities` is not kept by the drive
  script, and the journal is not kept, so the quiet-window table has no entity column.
- **Shattered piles beside 30 tanks, more than one at a time.** Two to four piles were measured
  beside two tanks only; the 30-tank figures add E4's tank cost, DERIVED.
- **Working tanks among 30.** E3 has two tanks, both working; the 12.8 ms per working tank is
  added to 30 tanks' open-ground tick, DERIVED, and assumes working sites as far apart as E3's.
- **When E3's tanks park.** The drive script does not stamp it; the settle times are given from
  the first awake piece.
- **The send cost of many real links.** 28 and 58 of the tanks are the server's own scripted tanks;
  only two clients connect, so the frame's replication work is two links' worth.
- **Rounds, hits and fire.** No round is fired in any workload.
- **Other hosts.** One host pair per session; the spreads say how a session repeats, not how hosts
  vary.
