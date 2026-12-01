# Shattering sites: diagnosis, 2026-12-02

Subject: the game's building-destruction model, game state only. This report covers why seven
felled houses come down as 571–883 pieces whose pile stays awake for tens of seconds, while eleven
others come down as 13–221 pieces that sleep within seconds. It changes no behaviour. The
instrumentation that produced it is the TEMPORARY commit on this branch, and it never merges.

## The answer

**Why a site shatters.** Every felled house's brick shell rests on the ground overloaded by its
own weight, as the landing law judges it. A read-only solve of the law on the shell's own contact
presses, with energy unbounded, cracks 602–1625 joints in all eighteen sites. The law reads that
field only when a contact closes faster than the rest speed (0.15 m/s), and then it pays for
cracks from the blow's whole kinetic energy, `½ Σ J v`.

- **The ground takes none of that energy.** The group may spend all of it.
- **One gentle touch shatters a shell.** A 16–20 t shell touching the ground at 0.18–0.37 m/s,
  the speed of a 2–7 mm drop, brings 119–620 J. At about 0.8 J per mortar crack, that pays for
  hundreds of cracks. The moving law then opens the cracked joints, and the pieces' own landings
  finish the job within 3 s.
- **Which shells take such a touch is the whole difference.** Locally, all eight sites that
  shattered (the hosted seven and house_0071) took one within 2–13 ticks of the felling. Of the
  ten others, none did in 200 ticks, except house_0005, whose east wall toppled 90 ticks in
  (184 pieces). No siting measure (slope, corner span, buried chunks, yaw, overlap with the
  terrain) separates the two groups.

If the ground took its share of the energy by compliance, as a moving group already does, the
same touches would crack 0–21 joints instead of 4–740.

**Why the pile stays awake.**

- **Slow creep.** The whole 740–790-body pile creeps downhill at 3.4–5.8 mm/s, and half that
  displacement never shows in the bodies' velocities.
- **Rim rocking.** Meanwhile single brick chunks on the ground at the pile's rim rock. Each rock
  fails the rest test for about one tick, at about 1 rad/s.
- **No gap.** Some member fails within every 0.5 s (median 7 holders per tick). Avian sleeps the
  island only on a step with no holder *and* no contact removed since its last split.
- **The span ends at a rare quiet step.** In the 0074 run that came 90.4 s after the felling.
  A step with no holder also arrived at 25.6 s and 55.8 s, but each time a pending split blocked
  the sleep.
- **Why order matters.** The quiet step is a rare event in a chaotic many-body history, so any
  change in the world moves it. In the order test, the game's freeze also woke the pile again
  9 ticks after it slept. Freezing a neighbour grew that neighbour's collider by a float step,
  the "met" rule thawed it, and it woke the pile. That added 13 s.

## Method, and proof that the instrumentation changes nothing

- **Instrumentation.** The TEMPORARY commit (`src/shatter_diag.rs` and hooks) only reads. Its hooks:
  - `src/net/contact_census.rs::ContactCensus::shatter_diag_row`;
  - `src/debris/crumble.rs::crumble_landings`;
  - `src/construction/breakage.rs::evaluate_owner`;
  - `src/net/loadtest.rs::drive`;
  - wake counters in `src/debris.rs`.

  The counterfactual solves call `src/debris/crumble.rs::crumble` on a copy of the state and
  commit nothing.
- **Drives.** The drive files are in `.agents/scratch/shattering-sites/` (two tanks shuttling more
  than 117 m away, the house felled at 10 s). Runs were local, hidden, muted and unattended.
- **Neutral.** MEASURED by comparing recorder rows, non-timing fields, against the unmodified
  main build (926b42df1):

  | Run | Rows | World fingerprint (awake, constraints, pairs, points, touching pairs, colours) | Contact census |
  |---|---|---|---|
  | house_0074 | 4814 | identical in every row | identical |
  | house_0072 | 1926 | identical in every row | identical |

  - **Work counts.** They are identical, except the factor, kernel and edge-stiffness counters on
    the 2–3 rows where a counterfactual solve ran.
  - **Pre-felling jitter.** Broad-phase candidate counts in the first 164 rows (before the
    felling) differ from run to run in every build, base included. They come from client-connect
    timing.
- **Deterministic.** MEASURED by comparing two or three runs of each drive on the instrumented
  build, using the per-row island records and every landing event with its tick relative to the
  felling:

  | Drive | Runs | Island records | Landing events | Sleep row |
  |---|---|---|---|---|
  | 0074 alone | 3 | 2885, identical | 15832, identical | 3215 |
  | 0071 alone | 3 | 821, identical | 6987, identical | |
  | order test | 2 | 3257, identical | 14982, identical | |
  | all 18 | 2 | | | |

  The all-18 drive's per-site outcomes are identical between its two runs. 0072 ran three
  times, with the same 13 pieces each time.

## 1. Reproduction

MEASURED (local drives, counts from the instrumentation and the drive's stats line):

| Drive | Pieces | Awake span of the largest island | Hosted |
|---|---|---|---|
| house_0074 alone | 848 (890 chunks fell, 187 removed as dust) | 90.4 s after the felling | 845 pieces, 26–208 s |
| house_0072 alone | 13 (922 fell, 155 dust) | frozen 23 ticks (0.72 s) after the felling | 13 |
| house_0071 alone | 851 (900 fell) | 26.3 s | **89** |
| all 18 felled at once | the hosted seven shatter, and 0071 too | ran 23 s of simulation | |
| 0072 at 8 s, then 0074 at 10 s | 0074 gives 841 | slept 89.1 s after its felling, woken 9 ticks later, slept for good at 102.3 s | |

house_0071 shatters locally, alone and among the eighteen, but gave 89 pieces in the hosted
drives. That is unexplained (see Unknowns).

## 2. Why a site shatters

### Siting does not separate the groups

MEASURED from the `site` report at the felling. Each kept chunk's hull is checked against
`src/terrain_grid.rs::HeightGrid::height_at`. The ground-blow column is MEASURED from `landing`
events; its fields are n, first tick, max closing speed (m/s), Σ E (J) and Σ cracks. The last
column is the read-only presses-only solve, energy unbounded, in the first 40 ticks. The table
is the all-18 drive (second run, identical to the first).

| Site | Hosted pieces | Local pieces | Slope | Corner span m | Removed | Kept chunks in terrain | Felling split, two largest | Large-group ground blows, ≤ 200 ticks | Presses-only overload, joints |
|---|---|---|---|---|---|---|---|---|---|
| house_0015 | 875 | 892 | 0.101 | 0.44 | 159 | 61 | 846 + 27 | 4, t+4, 0.45, 705, 551 | 1314 |
| house_0021 | 873 | 888 | 0.054 | 0.38 | 156 | 46 | 848 + 17 | 3, t+7, 0.64, 1962, 966 | 1387 |
| house_0004 | 868 | 882 | 0.065 | 0.45 | 148 | 48 | 857 + 18 | 4, t+2, 0.28, 624, 935 | 1386 |
| house_0019 | 600 | 878 | 0.065 | 0.35 | 148 | 52 | 607 + 248 | 7, t+3, 1.41, 1559, 740 | 778 |
| house_0071 | 89 | 868 | 0.184 | 1.06 | 177 | 46 | 648 + 180 | 4, t+4, 0.58, 1235, 840 | 1131 |
| house_0012 | 875 | 862 | 0.082 | 0.60 | 152 | 50 | 853 + 23 | 5, t+2, 0.70, 1086, 930 | 1625 |
| house_0025 | 864 | 857 | 0.087 | 0.66 | 151 | 51 | 837 + 17 | 5, t+13, 0.62, 914, 584 | 1475 |
| house_0074 | 845 | 845 | 0.182 | 1.34 | 187 | 35 | 660 + 158 | 2, t+9, 0.47, 1087, 888 | 1484 |
| house_0005 | 215 | 184 | 0.090 | 0.41 | 136 | 59 | 668 + 201 | 2, t+90, 9.42, 5592, 338 (a wall toppling) | 1144 |
| house_0001 | 20 | 35 | 0.066 | 0.48 | 157 | 54 | 831 + 17 | none | 1451 |
| house_0010 | 20 | 19 | 0.052 | 0.41 | 142 | 55 | 863 + 17 | none | 1503 |
| house_0003 | 20 | 19 | 0.034 | 0.16 | 155 | 46 | 850 + 12 | none | 1419 |
| house_0064 | 18 | 18 | 0.114 | 0.86 | 183 | 44 | 583 + 231 | none | 602 |
| house_0026 | 20 | 18 | 0.041 | 0.27 | 150 | 51 | 855 + 17 | none | 1396 |
| house_0062 | 15 | 15 | 0.106 | 0.80 | 154 | 45 | 851 + 26 | none | 1304 |
| house_0073 | 15 | 14 | 0.165 | 1.26 | 160 | 38 | 845 + 34 | none | 1417 |
| house_0016 | 20 | 14 | 0.087 | 0.48 | 140 | 56 | 865 + 34 | none | 1551 |
| house_0072 | 13 | 13 | 0.167 | 1.16 | 155 | 44 | 850 + 35 | none | 1455 |

Slope, corner span, chunks removed and kept chunks overlapping the terrain overlap fully between
the two groups. In every site, 35–61 kept chunks overlap the terrain, the deepest by 0.17–0.29 m.
Yaw does not separate them either (shatterers −140° to 88°; others −175° to 110°).

The felling's split also fails to separate them. It is the moving owner's law opening every
unbonded face in free fall. Five sites split off a whole wall (0074 south, 0005 east, 0071 east,
0064 and 0019 west). Two of those were hosted shatterers, and 0064 gave 18 pieces.

**The one column that separates them is the ground blow.** Every shattering site's large group
(≥ 100 chunks) took a ground blow above the rest speed within 2–13 ticks. No other site took one
in 200 ticks, except house_0005: its east wall toppled from t+62 and struck the ground at t+90 at
9.4 m/s (184 pieces).

### The cascade, tick by tick: house_0074 against house_0072

MEASURED, `structure_split` (moving owner's law, `src/construction/breakage.rs::evaluate_owner`)
and `landing` events (`src/debris/crumble.rs::crumble`). Ticks count from the felling, and causes
are those of `src/construction/fracture.rs::Cause`.

| Tick | house_0074 | house_0072 |
|---|---|---|
| t+0 | felling: 187 chunks to dust, 890 depart as one body | 155 to dust, 922 as one |
| t+1 | owner law, spin 0.05 rad/s, no source load: 329 LiftForce + 37 Tip open; **18 groups: 660 (east, west, north walls, plates, some boards) + 158 (south wall and gable)** + boards | 252 LiftForce + 67 Tip; **13 groups: 850 (the whole shell)** + 35 boards |
| t+3–5 | landings against chunks, 0.2–0.5 m/s, E ≤ 1 J, no cracks | shell lands on boards at 0.23 and 0.86 m/s; E 0 J (the wood's compliance takes the share); no cracks |
| t+6 | **660 and 158 strike each other**, brick on brick, 0.28 m/s, 631 N·s, 44 J each: 102 and 64 cracks | shell lands at 0.16 m/s, E 0 J |
| t+7–8 | owner law opens the cracked joints: 654 → 648 + 6; 158 → 155 → 154 | nothing more; frozen at t+23 |
| t+9 | **648-chunk shell's ground blow: 0.36 m/s, 3186 N·s, 571 J; 704 cracks, 379 joints part, 31 fragments (197, 389, 21, …)** | |
| t+10 | owner law: 389 → 152 groups (156 LiftForce, 85 Tip, 15 Slide), 21 → 18 | |
| t+10–90 | fragments land on fragments and on the ground (14–48 landings per tick) | |

Pieces born per second after the 0074 felling, MEASURED: 582, 356, 191, then **0 from 3 s on**.
The shattering is complete within 3 s, and the rest of the span is the pile.

**First divergence in kind.**

- **Structure, t+1.** 0074's shell parts into two brick groups along its south wall, while
  0072's stays one.
- **Law, t+6.** A brick-on-brick blow carries energy (44 J), which 0072's shell never meets: its
  blows land on wood, which takes the energy share.
- **Decisive, t+9.** The shell's ground blow. In the five shatterers whose shell stayed whole
  (0004, 0012, 0015, 0021, 0025), the decisive event is the same ground blow at t+2 to t+15, with
  no prior split.

### What the decisive blow does, and what it would do with other inputs

MEASURED: read-only counterfactual solves at each large landing. These run
`src/debris/crumble.rs::crumble` on a copy of the state with the landing's own touches:

- presses only, energy unbounded;
- blows only, energy unbounded;
- all touches, energy unbounded;
- all touches, with the energy left when every side takes its compliance share, the ground
  included.

| Landing | Actual (E) | Presses only, unbounded | Blows only, unbounded | All, unbounded | Every side's share (E) |
|---|---|---|---|---|---|
| 0074 t+9, 648-chunk shell on ground, 0.36 m/s | 704 cracks, 31 fragments (571 J) | 1230 cracks, 387 fragments | 372, 52 | 1188, 365 | **10 cracks, 2 fragments (2.0 J)** |
| 0074 t+6, 660 on 158, 0.28 m/s | 102, 3 (44 J) | 1358, 418 | 1281, 110 | 1446, 391 | 102, 3 (43.9 J, same: already shared) |
| 0072 t+3, 850-chunk shell on boards, 0.23 m/s | 0, 1 (0 J) | **1468, 456** | 0, 1 | 1468, 460 | 0, 1 |
| 0072 t+4, the same, 0.86 m/s | 0, 1 (0 J) | 1425, 419 | 947, 235 | 1418, 423 | 0, 1 (0.5 J) |

Every ground blow on a large group in the eight shattering sites (all-18 drive, first 40 ticks)
cracked 4–740 joints. With every side's share, the same blows crack 0–21.

Four facts follow, each MEASURED unless marked:

1. **Every shell is overloaded at rest.** The presses alone crack 602–1625 joints in every site,
   shatterers and others alike (0072: 1455; 0003: 1419; 0016: 1551). The moving owner's law never
   reads presses: uniform gravity cancels for a free group, and only spin, source loads and
   mechanisms enter. So that overload sits unread until a blow opens the landing law.
2. **The landing law's gate is the rest speed.** In `src/debris/crumble.rs::landings`, a point
   strikes only if it closes faster than the group's `SleepThreshold.linear`, 0.15 m/s. DERIVED:
   that is a 1.1 mm drop (`v² / 2g`). Below it, the point is a press and nothing is judged.
3. **Against the ground, the group may spend all of `½ Σ J v`.** `src/debris/crumble.rs::touches`
   applies the compliance share only to a patch whose other side is a moving group (`shared`).
   - DERIVED: brick `c = (1 − ν²)/E` = 1.09e-10 1/Pa, from `E` 8.6 GPa and
     `ν = E/2G − 1` = 0.25 (`assets/materials/materials.ron`, Brick). Ground `c` = 3.03e-8 1/Pa
     (`assets/ballistics/physical_laws.ron`, 30 MPa, ν 0.3).
   - DERIVED from those: brick's share would be 0.36 %. The MEASURED counterfactual energy
     (2.0 J of 571 J) agrees.
4. **A crack is cheap against that energy.** DERIVED from the measured spend: 567 J bought 704
   cracks, 0.81 J each (Brick `fracture_energy` 10 J/m² over joint areas of about 0.08 m²).

So the outcome is a step function of one speed. A large brick group whose ground contact closes
at 0.14 m/s cracks nothing. One that closes at 0.16 m/s spends hundreds of joules on hundreds of
cracks. The design states the opposite expectation: "a short drop cracks nothing"
(`.agents/docs/design/construction-destruction.md`, Crumble on landing).

## 3. Why the pile stays awake

### The sleep rule (verified in vendored source)

`vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/islands/sleeping.rs`:

- `update_sleeping_states`: each awake body's `SleepTimer` gains `dt` when the rest test passes,
  and drops to 0 when it fails. Any body under `TimeToSleep` (0.5 s) marks its island awake.
- `sleep_islands`: an unmarked island sleeps only if `constraints_removed == 0`. Otherwise it
  waits for a split, one island per step (`islands/mod.rs::split_island`, the sleepiest candidate).
- The rest test is the game's hook, `src/avian_ext/rest_test.rs::at_rest`. A body rests if Avian's
  own `velocity_rest` passes (|v| < 0.15 m/s and |ω| < 0.15 rad/s), or if
  `v² + ω·I·ω/m < 0.15²`.
- The census's thresholds line confirms 0.15 m/s, 0.15 rad/s and 0.5 s, with no game override.

A **holder** below is a body whose emulated timer is under 0.5 s on that step. The emulation is
`timer + dt` if `at_rest` passes on the solver body after the step, else 0, read in the census
after the solver and before Avian's sleep systems.

### Per second, house_0074 alone

MEASURED (census windows of 32 ticks). In the columns below:

- Speed bins count bodies at |v|/0.15 m/s, or |ω|/0.15 rad/s, in the bins
  `<0.01, 0.01–0.03, 0.03–0.1, 0.1–0.3, 0.3–1, 1–3, >3`.
- Net is each body's displacement over the window. Path is ∫|v|dt from its end-of-step solver
  velocity. Both are medians over bodies awake all window.

| s after felling | Awake | Islands | Largest | Holders per tick, mean (min–max) | Bodies failing in window | Linear bins | Angular bins | Net mm | Path mm | Mean vertical mm |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 487 | 6 | 479 | 235 (1–474) | 572 | 1,0,1,18,47,90,330 | 0,1,0,0,22,121,343 | – | – | – |
| 3 | 816 | 58 | 691 | 569 (494–632) | 835 | 106,187,151,123,100,69,80 | 9,17,118,201,164,121,186 | 377 | 503 | −315 |
| 5 | 733 | 10 | 701 | 42 (24–61) | 60 | 160,276,168,100,26,3,0 | 8,42,180,293,145,50,15 | 6.9 | 4.6 | −4.5 |
| 10 | 717 | 4 | 714 | 10.8 (6–15) | 19 | 205,281,143,70,16,2,0 | 14,44,225,284,107,36,7 | 5.7 | 3.1 | −2.7 |
| 20 | 764 | 9 | 752 | 11.4 (5–24) | 9 | 303,288,123,45,4,1,0 | 29,93,273,263,87,17,2 | 4.6 | 2.3 | −1.3 |
| 30 | 776 | 5 | 771 | 9.1 (3–14) | 13 | 329,298,99,44,6,0,0 | 17,91,306,275,64,19,4 | 4.2 | 2.0 | −1.2 |
| 45 | 782 | 5 | 778 | 6.6 (3–9) | 6 | 351,318,87,24,2,0,0 | 43,81,330,262,55,10,1 | 3.7 | 1.9 | −0.9 |
| 60 | 783 | 4 | 780 | 8.1 (5–12) | 8 | 358,327,77,14,6,1,0 | 32,89,348,252,51,8,3 | 3.7 | 1.8 | −1.0 |
| 75 | 788 | 3 | 786 | 7.9 (3–11) | 13 | 383,322,60,18,5,0,0 | 29,101,364,240,39,11,4 | 3.6 | 1.7 | −0.8 |
| 90 | 793 | 4 | 790 | 5.7 (1–12) | 8 | 440,295,42,13,3,0,0 | 42,111,394,209,26,9,2 | 3.4 | 1.7 | −0.7 |
| 91 | 0 | 0 | 0 | slept at 90.41 s; froze whole 11 ticks later | | | | | | |

MEASURED, holders per tick over all 2885 ticks with a ≥ 50-member island (per-tick records):
the median is 7 and the 90th percentile 17. Only 4 ticks had none.

### Who holds it, and what kind of motion

MEASURED over 81 windows (10–90 s): the 737 failing bodies and 639 holders described.

- **Who.** Single chunks (90th percentile: 1 chunk), resting on the ground. Body origin is
  0.12–0.36 m over the terrain, and 72 % touch a non-piece. They sit on the pile's rim (median
  3.6 m from the centroid; the pile spans about 6 m). They are not at the downhill toe: 69 % lie
  on the uphill half, median 1.0 m uphill of the centroid.
- **Not the same few bodies.** Holders change every second: from 6 s on, 0–8 of the window-end
  holders persist into the next window. Distinct bodies that were a holder at some window's end
  number 897 by 4 s, 925 by 23 s and 928 by the end. The pile held 788 pieces at its sleep; the
  count includes pieces that later split.
- **How they fail: rocking.** The median failure lasts one tick (90th percentile: 5 consecutive
  ticks), at a peak |ω| of median 0.98 rad/s (90th percentile 3.2) and peak |v| of 0.16 m/s.
  Velocity reverses direction on 16 of 32 ticks (median). Net rotation over a window is 22 mrad
  against 148 mrad of angular path. This is rocking, not toppling or sliding away.
- **The pile as a whole: creep.**
  - The median body moves 3.4–5.8 mm per second, against 1.7–3.1 mm of velocity path. Net/path
    exceeds 0.9 in 54603 of 62138 body-windows.
  - Mean vertical displacement is −0.7 to −2.7 mm per second.
  - The mean horizontal drift points downhill (cosine 0.988 with the terrain's downhill
    direction, slope 0.182). 60830 of 62138 body-windows drift within 60° of downhill.
  - The creep slows only slowly: 5.7 mm at 10 s, 3.4 mm at 90 s.
  - house_0071's pile does the same: 7.1 mm net against 3.6 mm path, drift cosine 0.996.
  - INFERRED: displacement exceeding the velocity integral is motion made in the solver's
    position correction, not carried in velocity. Its link to the rim rocking (the pile sliding
    out from under uphill rim chunks) is not measured.

### Every wake caller, per second

MEASURED (counters, s ≥ 5, house_0074 alone; per second):

| Caller | Per second |
|---|---|
| `Sleeping` removed from pieces (any cause) | 6–44 |
| `Sleeping` added | 5–47 |
| `src/debris.rs` `Carried::wake` calls | 0–50, of which woke a body 0–11 |
| `Unheld::wake` | 0 after 3 s |
| static colliders re-posed (`wake_on_static_moved`) | 0–18 |

That churn is the 1–12 small satellite islands beside the largest one, sleeping and being woken.
The largest island itself is held by rest-test failures, not by wakes. MEASURED from the census's
per-piece records (base run): 638 of its 788 pieces slept exactly once, at the end.

## 4. What ends the span, and why its length depends on the order of fellings

MEASURED, per-tick largest-island records (members, holders, constraints removed since its last
split):

- **house_0074 alone.** 4 ticks with no holder:

  | s after felling | Constraints removed pending | Outcome |
  |---|---|---|
  | 25.6 | 4 | island stays awake |
  | 55.8 | 1 | island stays awake |
  | 90.41 | 2 | island stays awake |
  | 90.44 | 0 | **slept** |

  Then the budgeted freeze (`src/debris/freeze.rs::freeze`, `FREEZE_PIECE_BUDGET` 8) froze the
  small satellites over 4 ticks, and the 788-piece island whole 11 ticks after it slept.
- **house_0071 alone.** One tick with no holder (26.3 s), with no pending removal: it slept at
  once.
- **Order test (0072 felled 2 s before 0074, 42 m away).** Two runs, identical.
  - **Same opening.** The 0074 cascade is the same tick for tick through its decisive blow:
    44 J, 571 J, 704 cracks and 31 fragments at t+6 and t+9. It drifts after that, ending at
    841 pieces against 848.
  - **Slept.** The pile slept at the first quiet tick with no pending removal, 89.1 s after its
    felling.
  - **Woken again, rows 3171–3182.**

    | Rows | What happened |
    |---|---|
    | 3171–3174 | the freeze spent its budget on satellites (8, 8, 8, 3 pieces) |
    | 3175–3177 | it froze nothing while 4 bodies were still awake |
    | 3178–3180 | it froze 1, 1, 2 pieces |
    | 3180 | it reported one sleeping island meeting a frozen one (`freeze_met`) |
    | 3181 | thawed that frozen piece; the 790-piece island is awake again, every timer at 0 |
    | 3182 | the woken pile's reach thawed 22 frozen islands (30 pieces) |

  - **Slept for good.** It slept at 102.3 s.

The met rule is documented in `src/debris/freeze.rs` ("A SLEEPING ISLAND MEETS A FROZEN ONE"): a
piece's collider can grow by a float step as its body type switches. MEASURED there on the
frozen-rubble bed: about half of frozen pieces grow an axis from 1 to 1 + 2⁻²³. The island it
grows into waits, and the frozen one thaws. The thawed piece's new contact with the sleeping pile
wakes the pile, by Avian's wake on a contact with an awake body.

**Why the length depends on the order of fellings.**

- MEASURED:
  - The same site, in two worlds that differ only by an earlier felling 42 m away, slept first
    at 90.4 s and at 89.1 s.
  - The second was re-woken by the met rule, ending at 102.3 s.
  - The cascade itself diverges after its first ten ticks.
- INFERRED: the end is the first tick with no holder and no pending split. Holders fluctuate at
  1–20 per tick (median 7), and the quiet tick was a 4-in-2885 event. Re-wakes restart the wait
  whole. Any change to the world (another felling, entity allocation order, the freeze's island
  order) reshuffles the rim's micro-history, so it moves the quiet tick arbitrarily. The hosted
  26–208 s spread is consistent with that. How much of the hosted spread comes from re-wakes is
  not measured.

## 5. Cause: MEASURED against inferred

| Claim | Basis |
|---|---|
| A site shatters when a large brick group takes a ground blow above 0.15 m/s within its first ticks | MEASURED: 8 of 8 local shatterers did within 13 ticks; of the 10 others, none in 200 ticks but house_0005's toppled wall at t+90 (all-18 drive, two runs) |
| That blow's cracks are paid from the whole `½ Σ J v`, none to the ground | MEASURED (energy field) and code (`touches`, `shared`) |
| With the ground's compliance share, the same blows crack 0–21 joints | MEASURED, read-only counterfactual |
| Every shell's own presses overload 602–1625 joints, unread until a blow | MEASURED, read-only counterfactual; code (`evaluate_owner` takes no presses) |
| Why a given shell's ground contact closes faster than 0.15 m/s | NOT EXPLAINED: no siting measure separates them |
| The pile stays awake because rim chunks rock and fail the rest test, some member every 0.5 s | MEASURED |
| The whole pile creeps downhill at about 4 mm/s, half of it outside the velocities | MEASURED |
| The creep is the solver's position correction on a slope | INFERRED |
| The rocking is driven by the creep | INFERRED |
| Pending splits block quiet ticks; the met rule re-woke a sleeping pile | MEASURED |
| The span's order dependence is a rare-event first passage in a chaotic history | INFERRED from the measured rarity and the order test |

## Remedies by kind

Each line says what it is, the evidence, and what would falsify it.

**Bugs**

- **Met-thaw re-wakes a sleeping island.** In `src/debris/freeze.rs::freeze`, a float-step
  collider growth at a neighbour's freeze leads to thawing that neighbour, which wakes the whole
  sleeping pile. A fix keeps one path:
  - either Avian's rescale at a body-type switch stops growing the collider (an upstream bug
    candidate in `update_collider_scale`, draft for `upstream/`);
  - or a sleeping island that meets a frozen one freezes into it instead of thawing it. Both
    are asleep, so this follows the module's own "the two rest and freeze as one".

  Evidence: the order test, reproduced twice. Falsified if the thaw at row 3181 came from reach
  rather than met. The counters say met (1), then thawed (1).

**Missing law terms, or construction and material facts**

- **The ground's and a hull's share of a landing's energy.**
  - The term: the Hertz approach-work share by compliance, which `touches` already derives for
    two moving groups, applies to every side. A rigid hull keeps share 1, since its compliance
    is 0.
  - Evidence: the per-landing counterfactuals above. 0074's decisive blow would crack 10 joints,
    not 704. A tall drop still cracks: DERIVED, a 4 t wall dropped flat from 2.9 m brings
    `m g h` ≈ 114 kJ, so its 0.36 % share is about 410 J, hundreds of cracks at 0.8 J each.
  - Falsified by a source showing that a masonry panel dropped a few millimetres onto soil
    cracks along hundreds of joints, or that a wall toppling onto soil cracks far more than its
    share allows.
  - Changes what a player sees: most felled houses would lie in a few large pieces. The owner's
    call.
- **The resting shell's self-weight overload.**
  - The fact: the presses-only solve says every felled shell cannot carry its own weight on its
    ground contacts. 602–1625 joints are over strength, against none while the house stands on
    its anchors.
  - Candidates:
    - the bearing: after felling, the shell rests on the narrow phase's sampled points on the
      35–61 chunks that straddle the terrain, not on a bearing face;
    - presses above the group's weight: MEASURED 177–221 kN on 0071's 648-chunk shell. Its
      weight was not recorded; a rough DERIVED estimate (about 12 m³ of brick wall at
      1845 kg/m³, shared over 949 brick chunks) puts it near 150 kN. Overlap push-out may add to
      the presses, but that is not measured;
    - or the shell really is that weak lying as it lies.
  - Evidence: the counterfactual table.
  - Falsified if the same solve with the shell's weight as a uniform bearing over its bottom
    chunks still cracks hundreds of joints. Then the strengths and the support are right, and
    the open question is the gate.
- **The gate itself.** The moving owner's law does not read its own sustained presses, so a
  resting overload is judged only when a blow crosses the rest speed.
  - Reading them every evaluation is the law term. Taken alone it would shatter every felled
    house (the overload is universal), so it is the right term only once the overload above is
    settled.
  - Evidence: the 0072 counterfactual (1455 joints overloaded, none judged).
  - Falsified if the self-weight overload proves an artefact of the support sampling.
- **Downhill creep of a resting pile.**
  - An engine question, under the rule that an upstream default is a question.
  - Evidence: net displacement twice the velocity path, aligned downhill, in both piles.
  - Falsified by one brick chunk resting on a 10° terrain slope in the sandbox. If it does not
    creep (μ 0.65 against tan 10° = 0.18), the creep needs the pile, from stack non-convergence,
    not the contact correction alone.
  - Not a remedy until located. If it is a solver bug upstream would adopt, it gets a patch and a
    draft in `upstream/`.

**Simplifications that change what a player sees (owner's call)**

- None proposed beyond the energy-share term above, which is physics but visibly changes the
  rubble. Every other lever on the table is banned.

## Banned, for the record

These were not pursued and are listed only so they are not proposed again:

- raising the rest speed or `SleepThreshold`, or shortening `TimeToSleep`;
- a landing gate on some other speed or energy;
- a floor on crack count, piece size or piece count;
- damping, decay or a grace period on pile motion;
- force-sleeping or force-freezing an island whose members fail the rest test;
- a rule by building type or by site;
- contacts that stop answering, or pass-through between pieces;
- tuning `fracture_energy`, mortar strength or `ground_youngs_modulus_pa` to reach a piece count.

## Unknowns, and what would settle them

1. **Why some shells close on the ground above 0.15 m/s.** Settle it two ways:
   - record each large group's ground-contact closing speeds and support set per tick from the
     felling;
   - fell one site at a few small yaw and offset perturbations (±0.5°, ±5 cm) and see whether
     the peak ground closing speed varies continuously across 0.15 m/s.
2. **Why house_0071 gave 89 pieces hosted and 851–868 locally.** Settle by running the hosted
   recipe, in its own felling order, locally with this instrumentation, then comparing that with
   the hosted platform (x86_64 against the local arm64).
3. **Whether the self-weight overload is real or an artefact of the support.** Settle by running
   the presses-only counterfactual against a uniform bearing over the shell's bottom chunks, and
   by recording the presses against the group's weight per tick.
4. **What drives the creep.** Settle with the single-chunk slope test, and with the pile creep
   rate under more solver iterations or substeps (as a measurement only).
5. **How much of the hosted 26–208 s comes from met re-wakes.** Settle by counting
   `freeze_met`, thaws and largest-island sleeps in a hosted-recipe drive.

## Files

- `src/shatter_diag.rs` and its hooks: TEMPORARY instrumentation, never merges.
- `.agents/scratch/shattering-sites/*.json`: the drive recipes. They cover each site alone, all
  eighteen together, and the order test.
- The run logs (16–64 MB each) were kept outside the repository and are not committed.
