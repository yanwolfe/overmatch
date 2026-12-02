# Capacity re-run on the two-core host after the landing share and the freeze fix (2026-12-02)

This report prices the game server's tick again with the workloads of
`.agents/scratch/capacity-runs-2026-12-01.md` (the earlier report), on main's tip `0b8da1a58`. Its
subject is game state only: tanks, building chunks felled by the recorder, loose pieces. The earlier
report priced `1117b79fb4`; since then main landed the landing law's ground share
(`landing-energy-share-report.md`), the freeze that no longer re-wakes a sleeping pile
(`freeze-rewake-fix-report.md`), the stiffness block cache (`stiffness-block-cache-report.md`), the
terrain supplement posing a hull once per pair, and the reaction bound by index. The host, the
harness and the workload files are the earlier report's; two rounds per workload instead of three.
The budget is 31.25 ms a tick at 32 Hz; the bar is a mean at or under 60 % of it, 18.75 ms.

Status: complete. E1, the off-plan run, E2 (with a paired arm of `65cf2d49c`), E3 and the two
standard price drives, two rounds each, every drive VALID.

## The answer

**In plain words.** Six houses felled at once beside 30 tanks now cost the server 10.2 ms
a tick on average over two and a half minutes, about half of the 19.4 ms before, and the game clock
ends 0.17 s behind instead of 4.7 s. One house of the six still shatters into about 800 pieces;
while they are awake (34 s, against 76 s before) the server ticks at about 25 ms, inside its
31.25 ms budget but over the 18.75 ms bar. Twelve houses felled a minute apart no longer pile up:
each comes down in 14–28 pieces (one in 212) that sleep within seconds, the tick averages 2.1 ms
against 23.6 ms, and the clock ends on time instead of 87 s behind. What is still over the budget
is each felling's own moment: one tick of about 40 ms for a house, about 164 ms for six at once.
What still climbs is the quiet tick: about 65 µs for every house felled, which the map's 74 houses
would turn into about 4.8 ms more a tick (DERIVED). Tanks working through
rubble are now the limit, unchanged: each keeps about 215 pieces awake around it for as long as it
works, two of them hold the server at 26 ms a tick, and a third of their ticks run over budget.
The standard price drives are cheaper with the same or less destruction: the junction rubble 12 %
over its loaded window (22.5 ms) and on time at the end, and the hall's fall, the same eight ticks
of the same world, about 35 ms against the profile's 48 ms, its seam pricing now spread over both
cores and its structure solve, still on one, the largest cost.

**At 30 tanks, does a collapsing village stay inside the budget?** Yes, between fellings and while
pieces settle, on these figures: 25 ms over the one pile that still shatters, under 10 ms with
every house on the map down and asleep (DERIVED). **What is still over it:** each felling's own
tick (about 40 ms a house, 164 ms for six at once), and tanks working through rubble from the
second one on (about 30 ms with two of the 30 working, 55 ms with four, DERIVED). **Does "rethink"
stand?** By the rule's letter yes, on one clause: the idle tick still climbs with every house felled,
about 65 µs each. Its other cause, rubble that stays awake with nothing touching it, is gone at 17
sites of 18. My reading: scale, with working tanks as the first limit (section "Decision rule, read
again").

## Before and after

Earlier report (`1117b79fb4`, three drives) → this build (`0b8da1a58`, two drives). MEASURED from
the drives unless marked. "Bar" is the whole-observation mean over 18.75 ms.

| workload | whole mean ms | p99 ms | max ms | ticks over budget | mean / bar | world behind, worst / end, ms | peak awake | pieces per felled house | s to zero awake | frozen at the end | felling tick ms | CPUs busy |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| E1, six houses at once, two tanks | 17.14 → 12.83 | 32.87 → 27.90 | 152.8 → 159.2 | 3.55 % → 0.29 % | 0.91 → 0.68 | 906 / 646 → 301 / 34 | 801 → 732 | 13–32 and 839 → 13–18 and 776 | 91.7 → 73.3 | 931 → 853 | 152.8 → 159.2 | 1.40 → 1.47 |
| off-plan, the same six beside 30 tanks | 19.36 → 10.23 | 36.60 → 29.54 | 158.7 → 164.5 | 16.7 % → 0.55 % | 1.03 → 0.55 | 4,971 / 4,707 → 430 / 171 | 890 → 732 | 13–89 and 845 → 13–18 and 805 | 75.6 → 34.4 | 994 → 882 | 158.7 → 164.5 | 1.43 → 1.41 |
| E2, twelve houses one a minute, two tanks | 23.57 → 2.12 | 53.73 → 7.59 | 82.9 → 43.2 | 20.4 % → 0.05 % | 1.26 → 0.11 | 87,000–88,200 at the end, its worst → 41 / 1 | 1,705 → 212 | 14–221 and 571–883 (six houses) → 14–28 and 212 | up to 208, four piles awake at an end → 0.7–6.4 | piles still awake → 421 | 37.8–82.9 → 37.4–43.1 | 1.50 → 1.26 |
| E3, two tanks shuttling through their breaches for 600 s | 26.80 → 26.16 | 37.26 → 41.32 | 44.9 → 78.9 (45.4 without one stall) | 28.6 % → 35.4 % | 1.43 → 1.40 | 16,200 at the end, its worst → 35,000 | 859 → 883 | no felling (tanks break 1,039 → 1,031 chunks) | never: 707–725 → 567–803 awake at the end | 167–188 → 267–341 | – | 1.47 → 1.41 |
| junction-and-house-rubble (against hz32 arm C, four drives) | 23.26 → 19.28 | 39.08 → 32.88 | – → 38.6 | 19.1 % → 2.6 % | 1.24 → 1.03 | 862–1,109 at the end, its worst → 85 / 26 | 727 → 828 | no felling | never: 640 → 393 awake at 50 s | 50 → 180–184 | – | – → 1.40 |
| house-and-hall (against hz32 arm C) | 5.50 → 5.04 | 28.23 → 25.99 | – → 45.2 | 0.5 % → 0.31 % | 0.29 → 0.27 | 166–183 / 2–3 → 72 / 2 | 311 → 311 | no felling | never: 53 → 49–53 in the tanks' islands at the end | 441 → 441 | – | – → 1.27 |

## E1: six houses at once

`e1-fell-6`: two tanks shuttle 650 m from six village houses felled at once at 10 s; nothing goes
near a pile. Both drives VALID and one world on every tick (first differing tick: none). The two
whole-observation means differ by 0.6 %, so no third round ran.

| quantity | earlier (3 drives) | now (2 drives) |
|---|---|---|
| whole 150 s: mean / p50 / p99 / max ms | 17.14 (17.00–17.25) / 23.85 / 32.87 / 152.8 | 12.83 (12.79–12.87) / 2.25 / 27.90 / 159.2 (158.9–159.6) |
| over budget, ticks (share); longest run | 170 (134–211) (3.55 %); 7 | 14 (11–17) (0.29 %); 7 |
| 3 s to the felling, mean ms | 1.57 | 1.37 |
| felling tick ms | 152.8 (151.3–154.7) | 159.2 (158.9–159.6) |
| peak awake; frozen at the end | 801; 931 | 732; 853 |
| seconds from the felling to zero awake | 91.66 | 73.31 |
| fall window (felling to zero awake): ticks, mean / p99 ms, CPUs busy | 2,933, 26.54 / 33.50, 1.41 | 2,346, 24.17 / 28.90, 1.49 |
| p above the idle tick, sums over sums (DERIVED) | 32.3 µs | 32.5 µs |
| world behind the wall clock: worst / end, ms | 906 (703–1200) / 646 (436–939) | 301 (300–301) / 34 (33–35) |
| idle tick after the freeze, median ms | 2.28 | 2.04 |
| CPUs busy over the observation | 1.40 | 1.47 |

**The world differs where the landing law acts (MEASURED, both drives alike).**

| house | pieces, earlier | pieces, now | awake span, sim s, earlier → now |
|---|---|---|---|
| house_0072, 0064, 0073, 0062 | 13, 18, 14, 15 | 13, 18, 14, 15 | under 1 s, both |
| house_0071 | 32 | 17 | 0.9 → 1.2 |
| house_0074 | 839 | 776 | 91.0 → 72.5 |

- house_0074 still shatters, as the landing report found locally (769 pieces there). Its pile holds
  673–722 awake pieces from 20 s to 80 s at 23.5–24.7 ms a tick, then freezes whole: 712 pieces in
  one tick at 83.3 s sim. That tick costs 12.1–12.2 ms against 2.1 ms around it, nearly all in the
  `publication_ecs` phase (8.9–9.1 ms); the earlier build's whole-pile freeze (782 pieces) cost
  13.6 ms, 10.1 of it there.
- The earlier drives' step at 70 s, where the narrow phase lost parallelism and the tick rose to
  29–30 ms, does not occur: CPUs busy stays 1.49–1.50 to the freeze, and the narrow phase reads
  7.9–8.1 ms over 6,070–6,330 pairs. So the world never falls more than 57 ms behind after the
  felling's first second, and ends 33–35 ms behind instead of 436–939 ms.
- The tick per awake piece is unchanged: 32.5 µs above the idle tick against 32.3 µs, and 31.5 µs
  against 31.9 µs in the 700–799 awake bin (DERIVED, `pfit.py`-style bins, both drives pooled).
- The tick before the felling is 1.37 ms against 1.57 (−13 %), and after the freeze 2.04 ms
  against 2.28 ms. Both worlds hold two tanks and nothing awake; the drop is the tanks' own cost
  (terrain supplement and reaction bound landed between the builds; not split here).
- The felling tick is 4 % dearer (159.2 against 152.8 ms). That is under the 5 % this report
  treats as evidence across sessions.

## Off-plan: 30 tanks beside the six-house pile

`e4x-shuttle-30-fell-6`, the earlier report's off-plan workload, re-created byte for byte: 30 tanks
(two clients, 28 scripted) shuttle 650 m from the six houses felled at once at 10 s. Both drives
VALID, one world on every tick. The means differ by 0.7 %; no third round.

| quantity | earlier (3 drives) | now (2 drives) |
|---|---|---|
| whole 150 s: mean / p50 / p99 / max ms | 19.36 (19.34–19.38) / 27.12 / 36.60 / 158.7 | 10.23 (10.20–10.27) / 6.04 / 29.54 / 164.5 (164.4–164.6) |
| ticks held of 32 a second; simulated s in the 150 s | 31.00; 145.3 | 31.96; 149.8 |
| over budget: ticks (share); longest run | 776 (16.7 %); 29 | 26.5 (25–28) (0.55 %); 8 |
| 3 s to the felling, 30 tanks and nothing awake, mean ms | 6.04 | 4.70 |
| felling tick ms | 158.7 (157.4–160.1) | 164.5 (164.4–164.6) |
| peak awake; frozen at the end | 890; 994 | 732; 882 |
| seconds from the felling to zero awake | 75.6 | 34.4 |
| over the pile (felling to zero awake): ticks, mean / p99 ms, CPUs busy | 2,419, 30.59 / 38.43, 1.44 | 1,100, 25.43 / 38.11, 1.44 |
| p above the idle tick, sums over sums (DERIVED) | 30.7 µs | 31.3 µs |
| world behind: worst / end, ms | 4,971 (at 85 s) / 4,707 | 430 (at 11.1 s) / 171 |
| after the freeze, nothing awake, mean ms | 7.52 | 5.86 |
| CPUs busy over the observation; each machine CPU busy | 1.43; 47.6 % | 1.41; 26.4 % |

| sim s (drive 1, 10 s bins) | tick mean ms | over budget ticks of 320 | awake mean / max | world behind at the bin's end, ms |
|---|---|---|---|---|
| 0–10 | 3.79 | 0 | 0 | 3 |
| 10–20 | 26.66 | 23 | 598 / 732 | 186 |
| 20–40 | 24.47–24.94 | 0–1 | 633–642 / 711 | 183–185 |
| 40–50 | 14.15 | 1 | 272 / 709 | 168 |
| 50–150 | 5.78–5.96 | 0 | 0 | 166–168 |

- **The pile is under the budget, not under the bar.** It ticks 24.5–24.9 ms a 10 s bin (78–80 % of
  the budget, 1.3 times the bar) for 34 s, against 29.5–31.4 ms for 75 s on the earlier build. The
  over-budget ticks are the felling's first second: the felling tick (164 ms) and its tail. The
  world loses 0.43 s there, regains 0.24 s by 20 s, and ends 0.17 s behind, lost for good, against
  4.7 s (DERIVED from the tick stamps).
- **The world differs (MEASURED).** house_0074 makes 805 pieces (845 earlier) and sleeps 33.6 s
  after the felling instead of 74.8 s; house_0071 makes 17 (89 earlier, which took 4.4 s to sleep);
  the other four 13–18 each, as before. The pile freezes whole at 44.4 s: 641 pieces in one tick of
  15.1 ms against 5.9 ms around it.
- **Why it sleeps sooner beside 30 tanks than beside two** (34 s against 73 s, same build, same
  house) was not chased; the earlier build showed the same direction (75.6 against 91.7 s). The two
  worlds differ from the felling on.
- **30 tanks cost less before anything falls (MEASURED, 3 s to the felling).** 4.70 ms against
  6.04 ms. The narrow phase over the same 150 pairs (the tanks against the ground and each other)
  falls from 2.74 to 1.41 ms; belt contacts (0.68 ms) and driving (0.41–0.42 ms) are unchanged. The
  terrain supplement's posing once per pair is the change in that pass between the builds
  (attribution DERIVED, not isolated). With two tanks the same window reads 1.37 ms against 1.57.
- **The pile costs as much a piece beside 30 tanks as beside two:** 31.3 µs above the idle tick,
  against 32.5 µs in E1 and 30.7 µs on the earlier build (DERIVED). Tanks and pile still add: the
  model's 4.70 ms plus 31.3 µs × 624 awake (the window's mean) = 24.2 ms, against 25.4 ms MEASURED
  over the window (which holds the felling's first second).

## E2: accumulation, twelve houses one a minute

`e2-fell-12-every-60s`: twelve village houses about 40 m apart, felled one at a time every 60 s
from 10 s, 780 s observed; two tanks shuttle 117 m or more from any map object. Both drives of this
build VALID and one world from tick 165 to the end (ticks 1–164 differ only in broad-phase
candidate counts while the clients connect, as between any two drives here). The means differ by
0.5 %; no third round. The paired arm of `65cf2d49c` ran in the same session (its own section).

| quantity | earlier (3 drives) | now (2 drives) |
|---|---|---|
| whole: mean / p50 / p99 / max ms | 23.57 (23.50–23.64) / 26.65 / 53.73 / 82.88 | 2.12 (2.12–2.13) / 1.99 / 7.59 / 43.2 (42.6–43.8) |
| over budget | 20.4 % of ticks | 12 ticks (0.05 %): each felling tick, one per felling |
| ticks held a second; simulated s in the observation | 28.4; 707 of 780 | 32.00; 780 of 780 |
| world behind: worst / end | 87.0–88.2 s, at the end / the same | 41 ms (a felling) / 1 ms |
| peak awake; piles at once | 1,705; up to 71 | 212; up to 4 |
| CPUs busy | 1.50 | 1.26 |
| tick before the first felling (3 s), mean | 1.61 ms | 1.43 ms |
| idle tick after the last felling | piles still awake (3.7 ms DERIVED) | 2.31 ms (2.31–2.32), +62 % |

**What each house leaves (MEASURED; both drives alike, and the paired arm's two alike).**

| house, felled at | pieces, earlier | pieces, now | felling to zero awake, sim s: earlier → now |
|---|---|---|---|
| house_0001, 10 s | 14–25 | 25 | about 1 → 0.75 |
| house_0004, 70 s | 863–873 | 17 | 208 → 0.69 |
| house_0005, 130 s | 208–221 | 212 | 8–10 → 6.4 |
| house_0012, 190 s | 871–879 | 16 | 169–170 → 0.97 |
| house_0016, 0010, 0003, 0026 (250, 310, 370, 490 s) | 14–25 each | 14, 20, 19, 18 | about 1 → 0.72–0.94 |
| house_0015, 430 s | 867–883 | 15 | 82 → 0.72 |
| house_0019, 550 s | 571–636 | 19 | 46 → 2.4 |
| house_0021, 610 s | 868–879 | 18 | still awake 82 s on → 0.72 |
| house_0025, 670 s | 856–872 | 28 | still awake 21–22 s on → 3.6 |

- **The six shattering sites land whole.** Each comes down as 15–28 pieces asleep within 0.7–3.6 s.
  house_0005's wall still breaks into 212 pieces, asleep in 6.4 s, as earlier (208–221). No pile
  outlives the cadence, so nothing stacks: at most 212 pieces are awake at once, and the world
  keeps pace to the end.
- house_0025, which the landing report's local all-eighteen drive still saw shatter (748 pieces,
  felled at once with seventeen others), lands in 28 felled alone here. The worlds differ.
- **The felling tick is the only load:** 37.4–43.1 ms for each of the twelve, one tick over budget
  each, and the world falls 36–41 ms behind for a moment. Earlier the same fellings cost
  37.8–82.9 ms, on top of the piles already awake.

**The idle tick still climbs with each house, by about 73 µs (MEASURED, quiet windows, median
tick, both drives).**

| after house | 0 (fresh) | 1 | 3 | 6 | 9 | 12 |
|---|---|---|---|---|---|---|
| frozen pieces | 0 | 25 | 254 | 304 | 356 | 421 |
| tick median ms, this build | 1.40–1.41 | 1.51 | 1.68 | 1.91 | 2.13–2.14 | 2.30 |
| against fresh | – | +8 % | +20 % | +36 % | +52 % | +64 % |

72.9 µs a felling by least squares over the twelve (DERIVED, `e2.py`'s after-felling means). The
earlier build climbed 0.39 µs per frozen piece on its reading, +95 % after ten houses (3,493 frozen
pieces). Here 421 frozen pieces would add 0.16 ms on that reading, against the 0.89 ms measured: the
climb now follows the houses, not their pieces (next section).

## Quiet windows by stage

As the earlier report's section: a quiet window is a run of at least 160 ticks (5 s) with no awake
piece; every figure is the median over the window's tick rows; frozen pieces and felled houses are
the tick lines' own per-target counts. Each drive has 13 windows: one before the first felling and
one after each. Tick medians, µs (MEASURED):

| window | felled houses | frozen pieces | main-1 | main-2 | qs-1 | qs-2 |
|---|---|---|---|---|---|---|
| w1 | 0 | 0 | 1,406 | 1,404 | 1,380 | 1,399 |
| w2 | 1 | 25 | 1,512 | 1,514 | 1,492 | 1,504 |
| w4 | 3 | 254 | 1,682 | 1,682 | 1,626 | 1,635 |
| w7 | 6 | 304 | 1,905 | 1,909 | 1,836 | 1,842 |
| w10 | 9 | 356 | 2,126 | 2,143 | 2,068 | 2,058 |
| w13 | 12 | 421 | 2,297 | 2,305 | 2,222 | 2,223 |

Growth from w1 to w13 by phase, main-1 against qs-1 (µs; the additive partition of the earlier
section; MEASURED): physics_prepare +302 / +292; physics_step +251 / +262 (Avian's collider tree
update +106 / +106 within it); collider poses +108 / +115 and their writeback +41 / +41;
physics_mass +75 / +81; bound_ecs +32 / +32; **construction_ecs +75 / +13**; the tick +890 / +842.

Shares of the tick's growth, fresh window to last (%; the earlier section's columns, MEASURED):

| drive | felled houses | frozen pieces | tick growth µs | construction_ecs | physics_prepare | physics_step | collider poses and writeback | physics_mass | bound_ecs | rest |
|---|---|---|---|---|---|---|---|---|---|---|
| earlier, main-1 | 0 → 10 | 0 → 3,493 | 1,511 | 40.7 | 23.4 | 18.5 | 9.5 | 4.7 | 1.8 | 1.5 |
| now, main-1 | 0 → 12 | 0 → 421 | 890 | 8.5 | 33.9 | 28.2 | 16.7 | 8.4 | 3.6 | 0.7 |
| now, main-2 | 0 → 12 | 0 → 421 | 901 | 8.2 | 33.8 | 28.7 | 16.8 | 8.3 | 3.5 | 0.7 |
| now, qs-1 | 0 → 12 | 0 → 421 | 842 | 1.5 | 34.7 | 31.1 | 18.4 | 9.6 | 3.8 | 0.9 |
| now, qs-2 | 0 → 12 | 0 → 421 | 824 | 1.1 | 37.1 | 31.4 | 18.7 | 8.9 | 3.8 | −1.1 |

**Per frozen piece and per felled house (DERIVED: least squares of each window median on both
counts at once, windows 2 to the last; the earlier drives re-read the same way).** µs a tick:

| figure | earlier, 3 drives: a piece / a house | now, 2 drives: a piece / a house | 65cf2d49c, 2 drives: a piece / a house |
|---|---|---|---|
| tick | 0.22–0.27 / 46–64 | 0.25–0.29 / 64.7–65.4 | 0.07–0.08 / 65.4–66.9 |
| construction_ecs | 0.16–0.19 / −6 to 4 | 0.18 / −0.3 | 0.02 / −0.3 to 0.3 |
| physics_prepare | 0.02–0.04 / 25–30 | 0.00 / 30.4–30.8 | 0.00 / 29.6–30.9 |
| physics_step | 0.02–0.03 / 8–12 | 0.04 / 15.6–15.9 | 0.02–0.03 / 15.8–16.4 |
| collider poses and writeback | 0.00 / 13–16 | 0.00 / 12.4–12.7 | 0.00 / 13.0–13.2 |
| physics_mass | 0.00 / 6–7 | 0.01 / 5.8 | 0.00 / 5.9–6.5 |
| bound_ecs | 0.00 / 2.4–2.6 | 0.00 / 2.5–2.6 | 0.00 / 2.4 |

What it says (DERIVED from the rows above):
- **Two terms, and the house term is now the larger.** A felled house adds about 65 µs to every
  later quiet tick on either build, whatever it leaves loose: house_0005's 212 frozen pieces add
  to physics_prepare what a 15-piece house adds. Each felled house keeps its standing remainder
  (136–159 of its 1,077 chunks stand after 918–941 fall, MEASURED). Which entities of a felled
  house these passes visit was not chased.
- **The earlier report's 0.39 µs a frozen piece was the two terms together.** Re-read on its own
  rows with both counts, it splits into 0.22–0.27 µs a piece and 46–64 µs a house. Its windows are
  only five past the fresh one and the two counts rise together there, so that split is loose; on
  this build's twelve windows the counts move apart and the split is tight (both drives within
  0.04 µs and 0.7 µs).
- **construction_ecs is the only per-piece term,** 0.17–0.18 µs a frozen piece on this build as on
  the earlier one, and 0.01–0.02 µs on `65cf2d49c`.
- The earlier reading's line "physics_prepare carries 22–29 % of the frozen-piece growth" belongs to
  the house term: physics_prepare is 34–37 % of the growth here with almost no frozen pieces.

## The paired arm: 65cf2d49c, the deposits scan reading each owner's row

Asked for by the orchestrator mid-session: `65cf2d49c` (the quiet-scan merge on top of this build,
`.agents/scratch/quiet-scan-report.md`, which claims no behaviour change) built by the harness
(exit 0, 2338 s) and driven on E2 as a second arm of the same session, two rounds, arm order
turned each round (main, qs, qs, main). All four drives VALID.

**The worlds match tick for tick (MEASURED).** From tick 165 to the end (24,796 ticks) the only
non-timing field that differs between the arms is `work.process_cpu_reads`, −2 on the 657–664 ticks
that are not quiet, the instrument count the quiet-scan report names. Ticks 1–164 differ in
broad-phase candidate counts between any two drives, one arm's two included.

| per tick, B − A (95 % t over the ticks; ticks are not independent, so a rough guide) | main-1 → qs-1 | main-2 → qs-2 | within an arm: main-1 → main-2, qs-1 → qs-2 |
|---|---|---|---|
| all 24,960 ticks | 2.119 → 2.062 ms, −56.9 µs (± 2.5) | 2.126 → 2.062 ms, −63.6 µs (± 2.5) | +7.0 µs (± 2.5), +0.4 µs (± 2.5) |
| the 24,325 quiet ticks | −55.7 µs (± 2.0) | −60.2 µs (± 2.0) | +6.2, +1.7 |
| construction_ecs on quiet ticks | 147.5 → 97.1 µs, −50.5 (± 0.6) | 147.4 → 94.8 µs, −52.5 (± 0.7) | |
| physics_prepare on quiet ticks | −5.1 (± 0.5) | −10.2 (± 0.6) | |
| physics_step, collider poses, physics_mass, bound_ecs, publication_ecs on quiet ticks | −0.7 to +1.6 | −2.4 to +1.0 | |
| the 606 ticks with an awake piece | −101 (± 62) | −195 (± 61) | +41 (± 63), −52 (± 61) |
| the 17 freeze ticks | 8.98 → 8.86 ms, −126 (± 343) | 9.08 → 8.86 ms, −216 (± 389) | |
| the 12 felling ticks (the spawn of each house's pieces) | −349 (± 422) | −62 (± 248) | |

- **Per frozen piece** (the quiet-window split above): the tick 0.25–0.29 → 0.07–0.08 µs;
  construction_ecs 0.18 → 0.02; physics_prepare 0.00 → 0.00; physics_step 0.04 → 0.02–0.03;
  collider poses with writeback 0.00 → 0.00; physics_mass 0.01 → 0.00; bound_ecs 0.00 → 0.00. Per
  felled house 64.7–65.4 → 65.4–66.9 µs: unchanged.
- **The idle tick's climb**, w1 to w13: +890 and +901 µs on this build, +842 and +824 µs on
  `65cf2d49c`; after twelve houses 2.30 against 2.22 ms (−3.5 %).
- **Freeze, thaw and spawn ticks.** No piece thawed in any drive. The larger owner row (392 B more,
  per the quiet-scan report) shows no cost on the ticks that move rows: the freeze ticks are
  0.13–0.22 ms cheaper on `65cf2d49c` with intervals that span zero, and so are the felling ticks.
  With 17 and 12 such ticks, a difference under about 0.4 ms would not show (DERIVED from the
  intervals).
- **Every freeze tick costs about 5 ms in `publication_ecs` on either build.** A freeze tick of
  14–27 pieces reads 7–11.7 ms against about 2 ms quiet, 4.8–6.0 ms of it in `publication_ecs`, the
  phase whose boundaries hold the `freeze` system and its commands (it runs after `SplitSet` and
  before `SimPhase::Publish`, verified in `src/debris/freeze.rs` and `src/cost/phases.rs`). A whole
  pile of 641–712 pieces reads 7.9–9.1 ms there. The earlier build's freeze ticks read the same
  (5.3–5.6 ms for 19–25 pieces, 10.1–10.7 ms for 780–850). A spike, not a load; not chased.

## E3: two tanks working through rubble

`e3-junction-shuttle`: the junction rubble drive held for 600 s; the two tanks shuttle 22 m through
their breaches in the hall's junction and the village house's long wall, about 700 m apart. Both
drives VALID and one world on every common tick (drive 2 ends 59 ticks sooner, at the wall clock).
The means differ by 0.7 %; no third round.

| quantity | earlier (3 drives) | now (2 drives) |
|---|---|---|
| whole: mean / p50 / p99 / max ms | 26.80 (26.59–26.96) / 28.83 / 37.26 / 44.92 | 26.16 (26.07–26.24) / 28.40 / 41.32 / 78.85 (45.41–112.29) |
| over budget, share; longest run | 28.6 %; 133 ticks | 35.4 % (35.0–35.8); 385 ticks |
| ticks held a second; simulated s in 600 | 31.14; 583.8 | 30.14; 565.0 |
| world behind at the end (its worst) | 16.2 s (13.7–18.5) | 35.0 s (34.0–35.9) |
| peak awake; awake at the end | 859; 707–725 | 883; 567–803 |
| awake in islands holding a tank: mean while any is awake (per tank) / peak | 417 (209) / 795 | 431 (215) / 854 |
| p above the idle tick (DERIVED) | 45.3 µs | 43.0 µs |
| idle tick (no awake piece), median | 1.24 ms | 1.22 ms |
| a working tank, per tick (DERIVED: (mean − idle) / 2) | 12.8 ms | 12.5 ms |
| chunks fallen, house / hall | 481 / 558 | 437 / 594 |
| frozen at the end | 167–188 | 267–341 |
| CPUs busy | 1.47 | 1.41 |
| 9–30 s, ticks with an awake piece: mean / p99 ms | 25.49 / 36.19 | 22.07 / 32.63 |

- **Working tanks still keep their rubble awake, as many pieces as before:** 215 a tank in the
  islands that hold one, against 209. Nothing in the landed changes addresses a tank that keeps
  moving through its own rubble, and this workload never lets a pile sleep.
- **The work per tick is a little cheaper; the tail is longer (MEASURED).** The mean is 2.4 % lower
  (under 5 %, not evidence on its own), but the share of ticks over budget rises from 28.6 % to
  35.4 % and the world loses 35 s in 600 s instead of 16 s. Lost time follows the overrun of each
  late tick (the server does not catch up, as the earlier report found), so a wider tail costs
  more than the mean says.
- **The tail is the narrow phase losing parallelism in a third of the run (MEASURED, 10 s bins).** In
  18 of 57 bins (both drives alike) CPUs busy falls under 1.38 and the narrow phase costs 1.49–1.51
  µs a pair against 1.06–1.07 µs in the other bins, over as many pairs (7,412 against 7,393–7,403)
  and awake pieces (583 against 578). Those bins tick 28.4–28.6 ms with 47 % of ticks late, and hold
  42–43 % of all late ticks; the other 39 bins tick 25.0–25.1 ms with 29–31 % late (earlier: 26.9–27.2
  ms, 27–29 % late, and no such bin past the drive's first seconds). The bins where it happens hold
  a larger largest island (465 against 433 pieces). It is the step the earlier report saw once in
  E1's six-house pile at 70 s; its cause was not chased then or now.
- **The 112 ms tick is a stall, not the world.** At 9.2 s drive 1's structure solve took 96.9 ms on
  one core; drive 2's same tick, with identical counts (8 columns, 63 factorization attempts, 6.1 M
  operations in failed factorizations, 6,470 stiffness blocks reused and 31 computed), took
  20.1 ms. Without it the worst tick is 45.4 ms in both drives.
- **The world differs (MEASURED):** the tanks fell 437 chunks of the house (481 earlier) and 594 of
  the hall (558), as the landing report found locally for the junction drive (the house's pieces
  fewer, the hall's more).

## The standard price drives: junction rubble, and the hall's fall

`junction-and-house-rubble` (55 s) and `house-and-hall` (60 s), two rounds each in one session,
against arm C of `.agents/scratch/hz32-hosted-reprice-2026-12-01.md` (`3d2e8e27`, four drives; the
brief's `hosted-reprice-seam-2026-12-01.md` is absent from the tree, so hz32 is the earlier hosted
price). Every drive VALID; each workload's two drives are one world after the clients' connect; the
means differ by 1.4 % and 1.0 %, so no third round. The loaded window is the hz32 report's: 9 to 30
simulated seconds, the ticks with an awake piece (its awake per tick, 169 in house-and-hall, is the
same population's).

| | junction: hz32 C | junction: now | hall: hz32 C | hall: now |
|---|---|---|---|---|
| loaded window: mean / p99 ms | 25.67 / 37.83 | 22.49 (22.14–22.84) / 33.84 | 13.65 / 43.50 | 12.56 (12.53–12.59) / 33.22 |
| loaded window: ticks over budget | 12.1 % | 4.2 % (28 of 673) | 2.2 % | 1.3 % (6 of 448) |
| loaded window: awake per tick | 457 | 438 | 169 | 169 |
| whole: mean / p99 ms | 23.26 / 39.08 | 19.28 (19.15–19.41) / 32.88 | 5.50 / 28.23 | 5.04 (5.01–5.06) / 25.99 |
| whole: ticks over budget | 19.1 % | 2.6 % | 0.5 % | 0.31 % |
| world behind: worst / end ms | 862–1,109 / the same | 85 / 26 | 166–183 / 2–3 | 72 / 2 |
| chunks fallen, house / hall | 458 / 500 | 420 / 477 | 412 / 293 | 412 / 293 |
| awake at 10 / 20 / 30 / 40 / 50 s | 459 / 515 / 588 / 543 / 640 | 418 / 457 / 594 / 565 / 393 | 0 / 222 / 65 / 53 / 53 | 0 / 268 / 65 / 53 / 53 |
| peak awake; frozen at the end | 727; 50 | 828; 180–184 | 311; 441 | 311; 441 |

All MEASURED. In words:
- **The junction rubble is 12 % cheaper over the loaded window and keeps pace** (the world ends
  26 ms behind against about a second). Its world differs: the tanks fell fewer chunks (420 and 477
  against 458 and 500), and the pile sleeps and freezes sooner (180 frozen at the end against 50;
  393 awake at 50 s against 640). The first 30 s are E3's
  (the same awake count, 438.15, over its window), so the mean is in line with E3's 22.07 ms there.
- **The hall's world is unchanged** on every count the earlier report lists but the awake count at
  20 s (268 against 222; whether the two readings sample the same instant was not checked), and on
  every count at the fall the hosted profile lists (below). Its loaded mean is 8 % lower and its
  p99 drops from 43.5 to 33.2 ms: the fall's tail is what moved.

**The hall's fall (MEASURED; the eight consecutive ticks 21.38–21.59 s, the same eight the hosted
profile `.agents/scratch/hosted-profile-32hz-2026-12-01.md` read at 21.4–21.8 s; neighbours are the
on-time ticks from 20.8 to 22.4 s).** Per tick, means over the eight:

| per tick | profile, hall-1 / hall-2 | now, drive 1 / drive 2 | neighbours now |
|---|---|---|---|
| tick ms | 47.96 / 48.14 | 35.60 / 35.29 | 21.42 / 21.31 |
| of them over budget | 8 of 8 | 6 of 8 / 6 of 8 | – |
| CPUs busy | 1.12 / 1.13 | 1.26 / 1.27 | 1.25 / 1.26 |
| seam pricing `bound_us`, wall / CPU ms | 16.98 / 19.5; 17.12 / 19.6 | 8.16 / 14.33; 8.09 / 14.32 | 2.91–2.95 / 4.2 |
| structure solve `structure_us`, wall / CPU ms | 16.11 / 16.3; 15.93 / 16.2 | 14.15 / 14.28; 14.04 / 14.21 | 5.39 / 5.6 |
| stiffness blocks reused / computed | – (no cache) | 4,385 / 60 | 1,694 / 38 |
| Avian's step, the seam pricing and contact readout taken out, ms | 10.59 / 10.72 | 9.46 / 9.29 | 9.46–9.58 |
| narrow phase ms | – | 3.47 / 3.27 | 3.40–3.50 |
| awake; pairs / touching | 207; 3,423 / 730 | 207; 3,423 / 730 | 228; 4,040 / 895 |
| solve columns; factorization attempts; failed-factorization operations | 6.8; 36.6; 1.9 M | 6.75; 36.6; 1.91 M | 4.6; 29.1; 0.16 M |
| colliders added | 27.5 | 27.5 | 10.4 |

- **The same work, about 12.5 ms less a tick.** Every count matches the profile's. The seam
  pricing halves in wall time (17 → 8.1 ms) on 27 % less CPU (19.5 → 14.3 ms), so it now runs about
  1.8 ways wide where it ran 1.15; the structure solve is 12 % cheaper (16.0 → 14.1 ms) with the
  stiffness cache reusing 4,385 blocks a tick and computing 60; Avian's own step is 12 % cheaper.
  The structure solve is now the largest single cost of the fall, still on one core.
- **The reaction bound has no recorder timer.** The profile sampled it at 4–5 % of the spike's
  ticks; it is inside these figures but not separable, and no bracket was added (no code change in
  this lane).
- **Instrument.** The profile ran a `--profiled` build under `perf record` at 499 Hz on both CPUs,
  so part of the drop from 48 ms may be the instrument; the unprofiled comparison is hz32 C's
  loaded p99, 43.50 → 33.22 ms.
- `physics_us` in the tick rows holds the seam pricing and the contact readout (on these ticks it
  equals the `physics_step_us` phase plus `bound_us` plus `contacts_us` to within 0.2 ms), so the
  row above reads the `physics_step_us` phase.

## Decision rule, read again

The earlier report's rule (the plan's), thresholds read at 30 tanks, on these figures:

| clause | earlier reading | now | MEASURED or DERIVED |
|---|---|---|---|
| scale: p under 60 µs and linear to 1,000 pieces | met: 30–35 µs, no worse than linear to 3,160 | met as far as measured: 31.3–32.5 µs in a pile no tank touches (to 732 awake), 43.0 µs under working tanks (to 883); no workload here holds 1,000 awake, so linearity past that rests on the earlier drives | DERIVED from MEASURED |
| scale: three separate piles keep ≥ 1.6 CPUs busy | not met: 1.38 for three small piles, 1.51–1.58 for up to four shattered | not met: no workload here passes 1.50 (E1's pile); no three piles are awake at once in any workload here | MEASURED |
| scale: or four cores cut the tick by 30 % | not met: 11–22 % for small piles, 25–29 % for large | not met: σ 0.51–0.74, so four cores cut 13–25 % at best | DERIVED (no four-core arm) |
| scale: piles without tanks reach zero awake within 15 s | met at 11 sites of 18 | met at 17 of 18 (0.7–6.4 s); not at house_0074 (34–73 s) | MEASURED |
| scale: idle tick after 12 houses within 10 % of fresh | not met: +95 % after ten | not met: +62–64 % after twelve, about 65 µs a felled house | MEASURED |
| scale: a under 0.3 ms | met: 0.157 ms | met: 0.119 ms | DERIVED (E4 not re-run) |
| rethink: 30 tanks with three collapses exceed 62.5 ms while σ stays above 0.6 | not met | not met: six houses with one shattering beside 30 tanks tick 25.4 ms over the pile (σ 0.56); three at once not re-run | MEASURED |
| rethink: the slope rises with pile count | not met | not testable: no two piles are awake at once in any workload here | – |
| rethink: awake pieces or the idle tick ratchet up with each collapse | met, both | **awake pieces: no longer** (no pile outlives E2's 60 s cadence; peak 212). **The idle tick: still**, by about 65 µs a felled house | MEASURED |

**What the verdict is now (my reading).** By the rule's letter it is still rethink, on one clause:
the idle tick climbs with each house felled. On the numbers that clause has changed size and
cause. The climb is now a fixed cost per felled house, not per loose piece, and the shipped map
holds 74 houses (`assets/maps/kalinovo/level.json`), so felling every one adds about 4.8 ms to 30
tanks' 4.7 ms (DERIVED, linear past the twelve measured), well under the bar. The earlier rethink's
cause, rubble that stays awake with nothing touching it, is gone at 17 of 18 sites. It stands for
rubble that tanks keep working through: E3 is unchanged (215 pieces a working tank, 12.5 ms a
tick each), and with the narrow phase's lost parallelism its tail is worse. So the verdict moves
from "rethink the rubble" to "scale, with three named limits": working tanks, house_0074's shatter,
and the felling tick itself (about 40 ms a house, 164 ms for six at once beside 30 tanks).

## Capacity model, re-fitted

tick = (b + a·tanks + p·awake + f·frozen + h·houses) × (σ + (1 − σ)·2/cores): the earlier form
with a per-felled-house term added. The felling tick and the second after it are not in this form.

| coefficient | earlier report | now | label, source |
|---|---|---|---|
| b, fixed | 1.46 ms | 1.13 ms | DERIVED: two tanks' 1.37 ms before the felling (E1) minus 2a |
| a, per tank, open ground | 0.157 ms | 0.119 ms | DERIVED: (4.70 − 1.37) / 28 from the off-plan and E1 windows before the felling; the same reading on the earlier drives gives 0.160 against their fit's 0.157. E4 not re-run |
| p, per awake piece, no tank near | 30–32 µs | 31.3–32.5 µs | DERIVED, E1 and off-plan |
| p, under working tanks | 45 µs | 43.0 µs | DERIVED, E3 |
| f, per frozen piece | 0.39 µs | 0.25–0.29 µs, construction_ecs 0.18 of it; on `65cf2d49c` 0.07–0.08 and 0.02 | DERIVED, E2, fitted beside h |
| h, per felled house | – (inside f) | 65 µs (64.7–65.4) | DERIVED, E2; the earlier rows re-read the same way give 46–64 µs |
| σ, serial share | 0.64 at 30 tanks; 0.50–0.56 one shattered pile; 0.53 two working tanks | 0.62–0.63 at 30 tanks before the felling (B 1.37–1.38); 0.51 over E1's pile (1.50); 0.56 over the pile beside 30 tanks (1.44); 0.59 two working tanks (1.41); 0.74 E2's quiet ticks (1.26) | DERIVED: σ = 2 − B, B the CPUs busy MEASURED over those ticks |
| pieces per collapse, no tank near | 13–221 at 11 sites of 18; 571–883 at 7 | 13–28 at 16 of 18; 212 at house_0005; 776–805 at house_0074 | MEASURED |
| seconds to zero awake, no tank near | 0.7–10 at 11; 26–208 at 7 | 0.7–6.4 at 17; 34–73 at house_0074 | MEASURED |
| felling tick above the idle tick | 38.4 ms (1 house), 88.5 (3), 150.5 (6) | 36–42 ms (1, E2's twelve), 157.8 (6, E1) | MEASURED ticks less MEASURED idle |
| r, pieces kept awake per working tank | 209 | 215 | MEASURED, E3 |
| a working tank, per tick | 12.8 ms | 12.5 ms | DERIVED, E3 |

**Predictions at 30 tanks** (two cores MEASURED where run, otherwise DERIVED from the coefficients;
four cores DERIVED as (1 + σ)/2 of two, a best case):

| world | tick, 2 cores | for how long | tick, 4 cores |
|---|---|---|---|
| no collapse | 4.70 ms MEASURED | – | 3.8 ms |
| one house felled, not shattering | felling about 44 ms, then about 4.8 ms | under 1 s | – |
| six at once, one shattering | felling 164.5 ms, then 25.4 ms MEASURED | 34.4 s | 19.8 ms after the felling |
| every house on the map felled (74), all asleep | about 9.9 ms (4.70 + 74 × 65 µs + about 1,500 frozen × 0.25 µs) | the rest of the match | 8.1 ms |
| one of the 30 working through rubble | 17.2 ms | while it works | 13.7 ms |
| two of the 30 working, at separate sites | 29.7 ms | while they work | 23.6 ms |
| four of the 30 working | 54.7 ms | while they work | 43.5 ms |

The working-tank rows add E3's 12.5 ms a working tank to 30 tanks' 4.70 ms and assume sites as far
apart as E3's; the map row assumes the per-house term stays linear from twelve houses to 74 and
about 20 frozen pieces a house.

## Method

What differs from the earlier report's Method:

- **Build.** `harness.py build` on a c7a.xlarge from this bay's lane branch at main's tip
  `0b8da1a58` (the build record names `0b8da1a585`); exit 0, 2118 s.
- **Rounds.** Two per workload, one session per workload, in the brief's order. A third round runs
  only where a workload's two whole-observation means differ by more than 5 %.
- **The analysis scripts** are the earlier lane's (`cap.py`, `summary.py`, `houses.py`, `pfit.py`,
  `timeline.py`, `quiet.py`, `e2.py`, `e3.py`), copied unchanged into this lane's session scratch and
  run on both the earlier drives (still in the shared session scratch) and these, so every
  before and after pair is one estimator on two sets of rows. `events.py` (new) lists the ticks on
  which pieces freeze, thaw or spawn against their on-time neighbours within 0.5 s; `worst.py`
  (new) lists a drive's worst ticks with their stage times.
- **The off-plan workload** is re-created by the earlier recipe (`e4-shuttle-30-fell-3`'s 30 tanks
  with `e1-fell-6`'s event); the file is byte-identical to the earlier lane's.
- **The paired arm.** `65cf2d49c` was checked out detached in this bay for its build's source
  archive only (the lane branch did not move) and built by `harness.py build` (exit 0, 2338 s); E2
  ran as one session with two arms, `main` and `qs`.
- **Same world** is read on every non-timing field of the tick rows (`sameworld.py`, new), not only
  the earlier fingerprint; **paired costs** are tick against tick between two drives of one world
  (`pair.py`, new), by class of tick.
- **Per frozen piece and per house.** Besides the earlier estimator, (last − second window) over
  frozen pieces added, each quiet-window median is fitted on frozen pieces and felled houses at once
  (`perfrozen.py`, new), on these drives and the earlier ones.

## What looked wrong

- **A freeze tick costs about 5 ms in `publication_ecs` whatever its size** (14 pieces or 850, on
  either build, the earlier one included). The freeze is a spike of one tick, not a load; which
  part of that phase pays it was not chased.
- **A felled house costs every later quiet tick about 65 µs,** mostly in physics_prepare and
  Avian's collider tree update, with nothing loose to account for it. Twelve houses' worth is
  measured; what in a felled house's standing remainder those passes visit is not.
- **The narrow phase loses parallelism in a third of E3** (1.5 µs a pair against 1.06 at the same
  pair count, CPUs busy under 1.38) and so 35 % of its ticks run late against 29 % earlier. The
  earlier drives show it once, in E1 at 70 s, and not in E3; this build shows it in 18 of 57 bins
  in both drives alike, and no longer in E1. Not chased.
- **A 96.9 ms structure solve in one E3 drive** where the other drive's identical tick took
  20.1 ms: a stall on the host, not the world.
- **The shattering pile sleeps sooner beside 30 tanks than alone:** house_0074 34 s in the off-plan
  run against 73 s in E1 (805 pieces against 776). The earlier drives showed the same direction
  (76 s against 92 s). The tanks are 117 m or more from the houses; the two worlds part at the
  felling (the pieces differ), so the settle times are two outcomes, not one law. Not chased.
- **house_0025 lands in 28 pieces here** against 748 in the landing report's local drive, where it
  was felled together with the seventeen others. Different worlds (alone against all at once),
  not a contradiction found; noted because the landing report counts it among the sites that
  still shatter.
- **`physics_us` in the tick rows holds the seam pricing,** so on the hall's fall it reads 18 ms
  where Avian's own step is 9.4 ms. Any reading of "Avian's step" from that field overstates it by
  `bound_us`; this report reads the `physics_step_us` phase.
- **The standard drives could not start for 54 minutes:** the harness launches only in the
  region's first zone, which had no c7a.large capacity from 02:02 to 02:36 UTC.
- **The fresh tick dropped** 1.57 → 1.37 ms (E1) and 1.61 → 1.43 ms (E2) with no felling yet, two
  tanks on open ground. The terrain supplement posing a hull once per pair halves the narrow phase
  for 30 tanks (2.74 → 1.41 ms over 150 pairs), which accounts for part of it at two tanks; the
  rest is not attributed.

## Hosted runs and teardown

Region ap-southeast-1, profile `overmatch`, one run after another; the sign-in checked before each
run that starts machines, and the harness's region-wide proof after each:

- the read-only proof before the first run: all zero;
- the build of `0b8da1a585` (exit 0);
- session E1, `e1-fell-6`, 2 drives (exit 0);
- session off-plan, `e4x-shuttle-30-fell-6`, 2 drives (exit 0);
- the build of `65cf2d49cf` (exit 0);
- session E2, `e2-fell-12-every-60s`, arms `main` and `qs`, 4 drives (exit 0);
- session E3, `e3-junction-shuttle`, 2 drives (exit 0);
- session W5, `junction-and-house-rubble` and `house-and-hall`, tried at 02:02, 02:07, 02:15,
  02:25 and 02:36 UTC: each refused at launch, the region's first zone (the harness's only choice)
  out of c7a.large capacity; nothing started, the harness's security groups deleted, exit 1 each;
- session W5 again at 02:56 UTC: 4 drives (exit 0);
- `python3 scripts/aws/harness.py teardown` at the end, 03:08 UTC: 0 machines terminated, 0
  security groups deleted (exit 0).

The last proof line, from that teardown:

`proof, region-wide, tagged Purpose=harness: instances 0, volumes 0, network interfaces 0, security groups 0, key pairs 0, live instances, any tag 0, volumes, any tag 0`

## Not verified

- **Nothing local.** No local compile, rehearsal or test; the hosted drives are the only runs.
- **E4 (tanks alone), E5 (cores) and three separate piles were not re-run.** a is read from the
  windows before the felling in E1 and the off-plan run (2 and 30 tanks), not fitted over 2–60
  tanks; every four-core figure is (1 + σ)/2 of two cores, a best case.
- **No workload here holds 1,000 awake pieces or two piles at once,** so p's linearity past 883
  pieces and the slope against pile count rest on the earlier drives.
- **The per-house term is measured over twelve houses** felled one at a time, each landing whole
  but one; the map projection to 74 is a straight line past that.
- **No timer brackets the reaction bound or the landing law's share** beyond the recorder's own
  stage timers; this lane changed no code, so the hall's fall below is read on the timers the
  build carries (`bound_us`, `structure_us`, `physics_us` and Avian's).
- **Causes not chased:** the freeze tick's 5 ms in `publication_ecs`, the per-house quiet cost, the
  narrow phase's lost parallelism in E3, the one-drive structure stall.
