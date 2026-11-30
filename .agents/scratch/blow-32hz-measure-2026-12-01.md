# Blows on structures at 64 Hz and 32 Hz: what a shot does to a building (2026-12-01)

Measurement lane `lane/blow-32hz-measure` (on `96b13102`, never lands). Subject: the game's
environment destruction model, game state only. A round's line, its fragment field or a blast
sphere deposits a blow (an impulse) on a construction's parts; the structure law judges it as
force = blow / tick (`src/construction/fracture/parts.rs` `loads_of`), capped by a stated peak
where the source has one. Question: how much does the outcome of shooting a building change
between 64 Hz and 32 Hz? Nothing was changed in any law or number; the only code is a probe and a
headless case.

## Answer

- **No shot flipped between breaching and not breaching.** In 165 shots per arm (495 runs), pass
  through, burst, dust and the chunks freed in the blow's own tick are identical in every arm
  (MEASURED).
- **The blow law changed no release.** Chunks the structure law freed (all freed, less those a
  pressing body's contact freed) match 64×6 at the tick after the blow in 327 of 328 arm pairs and
  at 5 s in 324 of 328 (MEASURED); the four that differ are the APCR at the post at 32×8 only (2–3
  chunks of 103–119; in one, contact freed three the law frees in the other arm), which 32×6 at
  the same tick length does not show in the three of those shots it completed, so they are not
  blow / tick.
- **The pulse verdict did flip, where nobody can see it.** 16 of 165 shots lose pulse cracks at
  32 Hz (MEASURED): the 88 mm AP and APHE at the post of the board wall (5 cracks → 0; the same 117
  chunks come down one tick later on weight cracks in every arm), the APCR at the thin brick wall
  from 1000 m (1 → 0, nothing falls in either), and one APCR offset at the house (3 → 1). The
  thin-brick case leaves hidden state: at 64 Hz that wall has lost its bond to its footing, at
  32 Hz it has not, so a later hit or push meets a different wall.
- **What a player could see comes from contact, not from the blow.** After an HE burst on the
  board wall's post, flying pieces free 18 more standing chunks at 64 Hz and 35 at 32 Hz in the
  next tick: 119 against 136 of the wall's 138 wood chunks down (MEASURED, all three offsets, both
  ranges, both 32 Hz arms). That is the contact path (`breakage/bounded.rs`), which reads the tick
  on its own. On the board itself the 5 s totals spread 117–138 inside one arm across millimetre
  offsets, wider than any difference between arms. I judge the difference not noticeable in play:
  the wall is gone in every arm.
- **Why so little moved:** in this matrix nearly every release is decided before the pulse verdict
  or without it: dust (energy over crush energy), cracks from deposited energy, and the weight
  check on what is left. Where the pulse verdict decided, the hit was either far over the
  threshold or far under it. The exceptions are in the ratio table below.

Two things the 32 Hz arms did worse that are not the blow law: pieces retired below the play-area
floor (through the ground) 25 times at 64×6, 103 at 32×6 and 123 at 32×8 over the same shots
(MEASURED, log count); and 32×6 panicked in 2 of 165 shots.

## Method

- Instrument: `src/headless_test/blow_step_measure.rs` (ignored test), one fresh offline sim per
  shot: the flat fixture world with the shipped tank parked, one shipped construction placed 100 m
  away, standing 1 s, then one `FireShell` of the shipped round from 20 m at normal incidence,
  watched for 5 s after the first tick a line or burst is delivered (t0). `OVERMATCH_STEP` selects
  the step; each arm's log prints it: `15.625ms x 6`, `31.25ms x 6`, `31.25ms x 8` (MEASURED).
- Range is the strike speed: `v0 · exp(−drag_k · range)` from the shipped round's drag (DERIVED,
  level flight), for 100 m and 1000 m; the shell always flies 20 m, so incidence stays normal.
- Rounds: all five shipped (`7.9mm_AP`, `88mm_AP`, `88mm_APCR`, `88mm_APHE_ring`, `88mm_HE`), HE
  and APHE at their shipped default fuze mode.
- Targets (aim points are fixture data read off the assets' element hulls):

  | label | asset | what is struck |
  |---|---|---|
  | brick_thin | `wall_brick` | one 0.25 m brick leaf, mid-wall |
  | brick_thick | `wall_brick_double` | two 0.25 m brick leaves, 0.5 m, mid-wall |
  | wood_thin | `wall_boards` | a 25 mm board between posts |
  | wood_thick | `wall_boards` | the board over a 100 mm post, 125 mm of wood |
  | brick_corner | `wall_brick_corner` | the run, 0.3 m from the return's inner face |
  | house_opening | `house_1` | east wall's first pier, 0.1 m from the window jamb |
  | fir_trunk | `fir_1` | the trunk at 1.2 m, about 0.4 m through |

  Shipped building substances are Brick, Wood and GreenNorwaySpruce; there is no thick wooden wall,
  so the post stands in for one. Walls run both ranges; corner, house and fir the near one.
- Three aim offsets per case, mm across and up in the struck face: (0, 0), (3, 2), (−4, 5).
- Probe: `fracture::parts::verdict_probe` (test builds only) records, per interface the bonded
  verdict judged in a tick carrying a blow, the worst joint's demand over capacity in the
  sustained field and in the total field, the elastic energy the pulse adds over `Σ G A`, and the
  verdict. Nothing reads it back.
- Repeatability: the whole matrix was run three times; all 495 rows were identical across the
  three in every shared column (MEASURED), panics included. Nothing was timed.

### Columns

All MEASURED unless marked.

- **strike m/s** DERIVED (above). **through**: every crossing the round made was perforated (for
  the house this covers every wall it met, so 0 means it stopped somewhere inside). **burst**: the
  round burst. **blow N·s**: the momentum the round's lines delivered.
- **dust t0 / freed t0**: chunks turned to dust, and chunks freed as loose pieces, at the end of
  tick t0. **t0+1 tick, 0.25 s, 1 s, 5 s**: chunks freed by then (cumulative, dust not included);
  a crack changes topology for the next tick, so what a blow cuts off leaves at t0+1.
- **after the blow** DERIVED: chunks freed in ticks other than a blow tick and the one after it.
  **by contact**: standing chunks a pressing body's contact freed over the run
  (`BoundAccount.freed`), included in the freed counts. What the support check drops in the tick
  after a blow is counted at t0+1 (**weight cracks** says how many interfaces it broke); what it
  drops later is "after the blow" less the contact chunks freed after t0+1, zero in all but the
  APCR at the post from 100 m at 32×8 (2 chunks).
- **groups / momentum N·s / fastest m/s**: loose groups that left the standing construction, the
  sum of mass × speed at spawn, and the fastest. A group's later splits are not counted.
- **pulse cracks / weight cracks**: interfaces the verdict cracked on the pulse and on the
  sustained field, over the run.
- A cell with three values is the three offsets; one value means all three agree.

## Force and energy against capacity

First blow tick, offset 0 (the other offsets agree within 1 %), MEASURED. **force** and **energy**
are the worst interface's demand over capacity in the total field and the pulse's elastic energy
over `Σ G A`; the pulse cracks an interface when both pass 1 and the sustained field alone does
not. **nearest miss** is the largest lesser-of-the-two among interfaces that held; **thinnest
pass** the smallest among those the pulse cracked. Both 32 Hz arms read the same ratios, so one
row; its chunk count is 32×6's.

| hit | arm | force | energy | nearest miss | thinnest pass | pulse cracks | chunks freed by 5 s |
|---|---|---|---|---|---|---|---|
| 7.9 mm AP, thin brick, 100 m | 64 | 0.117 | 3.4e-6 | 5.0e-7 | – | 0 | 0 |
| | 32 | 0.113 | 8.4e-7 | 1.3e-7 | – | 0 | 0 |
| 88 mm AP, thin brick, 100 m | 64 | 1.02 | 0.0264 | 0.0264 | – | 0 | 0 |
| | 32 | 0.538 | 0.00657 | 0.00657 | – | 0 | 0 |
| 88 mm HE, thin brick, 100 m | 64 | 3.08 | 0.259 | 0.259 | – | 0 | 0 |
| | 32 | 1.58 | 0.0657 | 0.0657 | – | 0 | 0 |
| 88 mm APCR, thick brick, 100 m | 64 | 3.22 | 0.390 | 0.288 | – | 0 | 0 |
| | 32 | 1.56 | 0.109 | 0.0607 | – | 0 | 0 |
| **88 mm APCR, thin brick, 1000 m** | 64 | 11.4 | 3.60 | – | 3.60 | **1** | 0 |
| | 32 | 5.72 | 0.897 | 0.897 | – | **0** | 0 |
| **88 mm AP, board over post, 100 m** | 64 | 4230 | 58300 | 0.795 | 1.19 | **5** | 117 |
| | 32 | 2080 | 14200 | 0.598 | – | **0** | 117 |
| 88 mm HE, board, 100 m | 64 | 3.1e5 | 3.1e8 | 0.140 | 3.48 | 7 | 138 |
| | 32 | 1.6e5 | 7.8e7 | 0.0352 | 1.74 | 7 | 122 |
| 88 mm HE, board over post, 100 m | 64 | 13500 | 5.9e5 | 0.788 | 13500 | 1 | 122 |
| | 32 | 6710 | 1.5e5 | 0.392 | 6710 | 1 | 136 |
| 88 mm AP, fir trunk, 100 m | 64 | 0.442 | 8680 | 0.442 | – | 0 | 0 |
| | 32 | 0.218 | 2160 | 0.218 | – | 0 | 0 |
| 88 mm APCR, fir trunk, 100 m | 64 | 3.50 | 5.3e5 | – | 3.50 | 1 | 0 |
| | 32 | 1.74 | 1.3e5 | – | 1.74 | 1 | 0 |
| 88 mm HE, fir trunk, 100 m | 64 | 2.20 | 2.1e5 | – | 2.20 | 1 | 0 |
| | 32 | 1.10 | 5.3e4 | – | 1.10 | 1 | 0 |
| 88 mm HE, house pier by the window | 64 | 196 | 106 | 0.0551 | – | 0 | 92 |
| | 32 | 83.6 | 11.1 | 0.0129 | – | 0 | 92 |

Reading it:

- The scaling is what the design note derived, with the reviewer's qualification: the force ratio
  about halves and the energy ratio about quarters where the pulse dominates (88 mm AP on thin
  brick: 1.02 → 0.538, 0.0264 → 0.00657, MEASURED), and neither moves where the sustained field
  dominates (the 7.9 mm: 0.117 → 0.113 against a sustained 0.11).
- Brick is far from the threshold on the energy side: every 88 mm round passes or nears the force
  test on a thin leaf and reaches 3 %–26 % of the energy test at 64 Hz, a quarter of that at 32 Hz.
  The one exception is the APCR at 1000 m (no chunk turned to dust, so its whole 4340 N·s loads
  the leaf): 3.6 at 64 Hz, 0.90 at 32 Hz. That is the flip.
- A pulse crack at 64 Hz survives at 32 Hz when its thinnest pass is above about 2 where force
  limits it and about 4 where energy does (DERIVED from the two scalings). In that band here: the
  AP at the post (1.19–1.26, lost), the APCR on thin brick (3.6, energy-limited, lost), the HE on
  the board (3.48 → 1.74, kept), the HE on the fir (2.20 → 1.10, kept with 10 % to spare) and the
  APCR on the fir (3.50 → 1.74, kept). A slightly weaker HE burst on a trunk (longer range, a
  smaller shell) cracks the root plate at 64 Hz and not at 32 Hz.
- The large ratios on the board wall and the house are interfaces the sustained field already
  breaks once the hit has removed or cracked what held them (sustained ratio 32–64 in that tick,
  MEASURED); the weight check frees them in every arm, which is why the lost pulse cracks at the
  post change nothing.

## Which hits come out the same, which differ

Same in every arm (MEASURED, all offsets):

- Every round against every brick wall, the corner included: at most one chunk to dust, none
  freed, no group launched. Pass-through is the same in each arm.
- The 7.9 mm, the 88 mm AP and the APHE against the board wall: 120 chunks (117 at the post) leave
  as one group at rest in the tick after the hit.
- Every round against the fir: nothing freed in 5 s; the APCR and the HE crack the root plate in
  every arm.
- The house: only the HE frees anything, 92 chunks in 23 groups carrying 34–35 N·s, in every arm.
- Launch: kinetic rounds launch every group at rest in every arm (0.0 N·s). HE launch momentum
  agrees within 1.7 % and the fastest piece within 12 % (6.1–7.2 m/s at the post).

Different:

| hit | 64×6 | 32×6 | 32×8 | cause |
|---|---|---|---|---|
| HE at the post: chunks freed at t0+1 | 119 | 136 | 136 | contact: 18 against 35 standing chunks freed by flying pieces |
| HE at the post: groups | 19–20 | 15–16 | 15–16 | same |
| HE at the board: chunks freed by 5 s | 117–138 | 122–138 | 119–129 | contact, later; spread across offsets is wider |
| APCR at the post, 100 m: chunks freed by 5 s | 103 | 104 | 113 | contact (2, 3, 10) and 2 more by the weight check at 32×8 |
| APCR at the post, 1000 m: chunks freed by 5 s | 119 | 117 (one offset) | 116–117 | contact and the weight check, a few chunks |
| AP, APHE at the post: pulse cracks | 5 | 0 | 0 | blow / tick; no change in what falls |
| APCR on thin brick, 1000 m: pulse cracks | 1 | 0 | 0 | blow / tick; nothing falls either way |
| APCR at the house, third offset: pulse cracks | 3 | 1 | 1 | blow / tick; nothing falls either way |
| HE at the house, two offsets: lines delivered | 5 | 4 | 4 | the march; line energy within 3.4 %, same chunks |

## Side observations

Not the question, but measured on the way; each is the same in the 64 Hz arm unless said.

- **Through the ground.** `debris: retiring piece below the play-area floor` was logged 25 times
  at 64×6, 103 at 32×6 (two shots short) and 123 at 32×8, all from the HE and the APCR on wood
  and the HE on the house (MEASURED). The fixture ground is at 0 m and its floor at −1 m, so each
  is a piece that passed through the ground. Four to five times as many at 32 Hz.
- **A bug outcome at 32×6.** `src/debris/crumble.rs:438`, "a solver contact's other side is a live
  collider", in the APCR at the post from 1000 m, offsets 0 and 1, every time it was run; not at
  64×6 or 32×8 in this matrix.
- **One 7.9 mm round fells the board wall.** 120 of its 138 wood chunks leave as one group in the
  tick after the hit, in every arm; the sustained ratio in that tick is 32. Either the wall stands
  over its bonds' capacity until something makes the law judge it, or the round's deposit cracks
  more than it should. Not investigated.
- **No round breaches brick.** An 88 mm HE on a 0.25 m leaf turns one chunk to dust and frees
  none; the channel a line cuts is drawn only.
- **Kinetic rounds throw nothing.** Every group a kinetic round frees leaves at rest.

## Not measured

- Oblique hits; a real long-range trajectory (range is strike speed only).
- A burst near a wall but not on it, the case where a blast's stated peak caps the force; whether
  the cap applied was not logged.
- A second hit on a construction whose pulse cracks differed between arms (the thin-brick wall
  after the APCR), and any hit past 5 s.
- `hall_1`, the remaining brick wall variants, and other fuze modes.
- Anything on a hosted server or on screen: counts only, nothing rendered.
- Two 32×6 shots (the panics above).

## Reproduce

```
scripts/serial-cargo test --lib --features dev_ui,bitprobe --no-run
OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 OVERMATCH_STEP=32x8 \
  OVERMATCH_MEASURE_OUT=<dir> <test binary> blow_step_measure --ignored --nocapture
python3 scripts/perf/blow_step_measure.py <dir> outcome
```

About 8 minutes an arm. The rows this report reduces are in
`.agents/scratch/blow-32hz-measure-2026-12-01/`.

## Tables: one per round and target, rows by arm

#### 7.9mm_AP at brick_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 706 | 1 | 0 | 4.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 706 | 1 | 0 | 4.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 706 | 1 | 0 | 4.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 385 | 0 | 0 | 4.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 385 | 0 | 0 | 4.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 385 | 0 | 0 | 4.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 7.9mm_AP at brick_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 706 | 0 | 0 | 8.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 706 | 0 | 0 | 8.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 706 | 0 | 0 | 8.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 385 | 0 | 0 | 4.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 385 | 0 | 0 | 4.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 385 | 0 | 0 | 4.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 7.9mm_AP at wood_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 706 | 1 | 0 | 0.4 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x6 | 100 | 706 | 1 | 0 | 0.4 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x8 | 100 | 706 | 1 | 0 | 0.4 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 64x6 | 1000 | 385 | 1 | 0 | 0.6 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x6 | 1000 | 385 | 1 | 0 | 0.6 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x8 | 1000 | 385 | 1 | 0 | 0.6 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |

#### 7.9mm_AP at wood_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 706 | 1 | 0 | 2.1 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x6 | 100 | 706 | 1 | 0 | 2.1 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x8 | 100 | 706 | 1 | 0 | 2.1 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 64x6 | 1000 | 385 | 0 | 0 | 4.5 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x6 | 1000 | 385 | 0 | 0 | 4.5 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x8 | 1000 | 385 | 0 | 0 | 4.5 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |

#### 7.9mm_AP at brick_corner

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 706 | 1 | 0 | 4.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 706 | 1 | 0 | 4.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 706 | 1 | 0 | 4.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 7.9mm_AP at house_opening

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 706 | 0 | 0 | 8.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 706 | 0 | 0 | 8.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 706 | 0 | 0 | 8.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 7.9mm_AP at fir_trunk

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 706 | 0 | 0 | 8.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 706 | 0 | 0 | 8.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 706 | 0 | 0 | 8.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_AP at brick_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 694 | 1 | 0 | 391.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 694 | 1 | 0 | 391.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 694 | 1 | 0 | 391.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_AP at brick_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 752.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 1 | 0 | 752.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 1 | 0 | 752.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 694 | 1 | 0 | 797.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 694 | 1 | 0 | 797.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 694 | 1 | 0 | 797.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_AP at wood_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 15.4 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x6 | 100 | 765 | 1 | 0 | 15.4 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x8 | 100 | 765 | 1 | 0 | 15.4 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 64x6 | 1000 | 694 | 1 | 0 | 16.2 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x6 | 1000 | 694 | 1 | 0 | 16.2 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x8 | 1000 | 694 | 1 | 0 | 16.2 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |

#### 88mm_AP at wood_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 202.3 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 5 | 6 |
| 32x6 | 100 | 765 | 1 | 0 | 202.3 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 6 |
| 32x8 | 100 | 765 | 1 | 0 | 202.3 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 6 |
| 64x6 | 1000 | 694 | 1 | 0 | 213.0 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 5 | 6 |
| 32x6 | 1000 | 694 | 1 | 0 | 213.0 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 6 |
| 32x8 | 1000 | 694 | 1 | 0 | 213.0 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 6 |

#### 88mm_AP at brick_corner

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_AP at house_opening

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 0 | 0 | 7706.9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 0 | 0 | 7714.9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 0 | 0 | 7714.9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_AP at fir_trunk

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 637.5 / 636.9 / 636.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 1 | 0 | 637.5 / 637.0 / 636.7 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 1 | 0 | 637.5 / 637.0 / 636.7 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_APCR at brick_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 916 | 1 | 0 | 4954.6 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 916 | 1 | 0 | 4954.6 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 916 | 1 | 0 | 4954.6 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 800 | 1 | 0 | 4337.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 1 | 0 |
| 32x6 | 1000 | 800 | 1 | 0 | 4337.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 800 | 1 | 0 | 4337.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_APCR at brick_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 916 | 1 | 0 | 5011.8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 916 | 1 | 0 | 5011.8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 916 | 1 | 0 | 5011.8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 800 | 1 | 0 | 4398.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 800 | 1 | 0 | 4398.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 800 | 1 | 0 | 4398.5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_APCR at wood_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 916 | 1 | 0 | 4901.7 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 916 | 1 | 0 | 4901.7 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 916 | 1 | 0 | 4901.7 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 800 | 1 | 0 | 4281.7 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 800 | 1 | 0 | 4281.7 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 800 | 1 | 0 | 4281.7 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_APCR at wood_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 916 | 1 | 0 | 4929.0 | 1 | 101 | 101 | 101 | 103 | 103 | 1 | 2 | 2 | 15 | 0.0 | 0.00 | 1 | 0 |
| 32x6 | 100 | 916 | 1 | 0 | 4929.0 | 1 | 101 | 101 | 101 | 104 | 104 | 1 | 3 | 3 | 15 | 0.0 | 0.00 | 1 | 0 |
| 32x8 | 100 | 916 | 1 | 0 | 4929.0 | 1 | 101 | 101 | 101 | 109 | 113 | 1 | 12 | 10 | 18 | 0.0 | 0.00 | 1 | 0 |
| 64x6 | 1000 | 800 | 1 | 0 | 4310.5 | 1 | 43 / 43 / 41 | 116 | 116 | 119 | 119 | 1 | 3 | 6 / 3 / 8 | 19 | 0.0 | 0.00 | 1 | 17 / 15 / 17 |
| 32x6 (1 of 3 offsets) | 1000 | 800 | 1 | 0 | 4310.5 | 1 | 41 | 116 | 116 | 116 | 117 | 1 | 1 | 6 | 19 | 0.0 | 0.00 | 1 | 17 |
| 32x8 | 1000 | 800 | 1 | 0 | 4310.5 | 1 | 43 / 43 / 41 | 116 | 116 | 116 | 117 / 117 / 116 | 1 | 1 / 1 / 0 | 1 / 1 / 5 | 19 / 19 / 18 | 0.0 | 0.00 | 1 | 16 / 15 / 17 |

#### 88mm_APCR at brick_corner

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 916 | 1 | 0 | 4954.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 916 | 1 | 0 | 4954.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 916 | 1 | 0 | 4954.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_APCR at house_opening

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 916 | 0 | 0 | 6644.1 | 1 / 1 / 0 | 0 | 0 | 0 | 0 | 0 | 1 / 1 / 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 / 0 / 3 | 0 |
| 32x6 | 100 | 916 | 0 | 0 | 6642.1 | 1 / 1 / 0 | 0 | 0 | 0 | 0 | 0 | 1 / 1 / 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 / 0 / 1 | 0 |
| 32x8 | 100 | 916 | 0 | 0 | 6642.1 | 1 / 1 / 0 | 0 | 0 | 0 | 0 | 0 | 1 / 1 / 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 / 0 / 1 | 0 |

#### 88mm_APCR at fir_trunk

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 916 | 1 | 0 | 4996.7 / 4996.6 / 4996.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 1 | 0 |
| 32x6 | 100 | 916 | 1 | 0 | 4996.7 / 4996.6 / 4996.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 1 | 0 |
| 32x8 | 100 | 916 | 1 | 0 | 4996.7 / 4996.6 / 4996.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 1 | 0 |

#### 88mm_APHE_ring at brick_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 694 | 1 | 0 | 391.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 694 | 1 | 0 | 391.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 694 | 1 | 0 | 391.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_APHE_ring at brick_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 752.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 1 | 0 | 752.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 1 | 0 | 752.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 694 | 1 | 0 | 797.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 694 | 1 | 0 | 797.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 694 | 1 | 0 | 797.2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_APHE_ring at wood_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 15.4 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x6 | 100 | 765 | 1 | 0 | 15.4 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x8 | 100 | 765 | 1 | 0 | 15.4 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 64x6 | 1000 | 694 | 1 | 0 | 16.2 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x6 | 1000 | 694 | 1 | 0 | 16.2 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |
| 32x8 | 1000 | 694 | 1 | 0 | 16.2 | 0 | 0 | 120 | 120 | 120 | 120 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 5 |

#### 88mm_APHE_ring at wood_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 202.3 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 5 | 6 |
| 32x6 | 100 | 765 | 1 | 0 | 202.3 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 6 |
| 32x8 | 100 | 765 | 1 | 0 | 202.3 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 6 |
| 64x6 | 1000 | 694 | 1 | 0 | 213.0 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 5 | 6 |
| 32x6 | 1000 | 694 | 1 | 0 | 213.0 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 6 |
| 32x8 | 1000 | 694 | 1 | 0 | 213.0 | 0 | 0 | 117 | 117 | 117 | 117 | 0 | 0 | 0 | 1 | 0.0 | 0.00 | 0 | 6 |

#### 88mm_APHE_ring at brick_corner

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 1 | 0 | 371.3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_APHE_ring at house_opening

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 0 | 1 | 7706.9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 0 | 1 | 7714.9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 0 | 1 | 7714.9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_APHE_ring at fir_trunk

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 765 | 1 | 0 | 637.5 / 636.9 / 636.6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 765 | 1 | 0 | 637.5 / 637.0 / 636.7 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 765 | 1 | 0 | 637.5 / 637.0 / 636.7 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_HE at brick_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 810 | 1 | 1 | 293.2 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 810 | 1 | 1 | 293.2 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 810 | 1 | 1 | 293.2 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 728 | 1 | 1 | 322.9 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 728 | 1 | 1 | 322.9 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 728 | 1 | 1 | 322.9 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_HE at brick_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 810 | 1 | 1 | 610.0 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 810 | 1 | 1 | 610.0 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 810 | 1 | 1 | 610.0 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 64x6 | 1000 | 728 | 1 | 1 | 680.8 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 1000 | 728 | 1 | 1 | 680.8 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 1000 | 728 | 1 | 1 | 680.8 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_HE at wood_thin

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 810 | 1 | 1 | 11.9 | 1 | 10 | 114 | 114 | 120 / 116 / 117 | 138 / 121 / 117 | 1 | 24 / 7 / 3 | 27 / 10 / 6 | 22 / 20 / 17 | 11.6 | 3.02 | 7 | 13 |
| 32x6 | 100 | 810 | 1 | 1 | 11.9 | 1 | 10 | 114 | 114 | 122 / 122 / 123 | 122 / 123 / 125 | 1 | 8 / 9 / 11 | 11 / 12 / 14 | 19 / 21 / 21 | 11.6 | 3.02 | 7 | 13 |
| 32x8 | 100 | 810 | 1 | 1 | 11.9 | 1 | 10 | 114 | 114 | 122 / 122 / 119 | 123 / 122 / 122 | 1 | 9 / 8 / 8 | 12 / 11 / 11 | 20 / 19 / 19 | 11.6 | 3.02 | 7 | 13 |
| 64x6 | 1000 | 728 | 1 | 1 | 13.0 | 1 | 10 | 114 | 114 | 119 / 119 / 117 | 120 / 123 / 120 | 1 | 6 / 9 / 6 | 9 / 12 / 9 | 19 / 20 / 19 | 11.6 | 3.02 | 7 | 13 |
| 32x6 | 1000 | 728 | 1 | 1 | 13.0 | 1 | 10 | 114 | 114 | 119 / 119 / 118 | 125 / 122 / 138 | 1 | 11 / 8 / 24 | 14 / 11 / 27 | 19 / 19 / 25 | 11.6 | 3.02 | 7 | 13 |
| 32x8 | 1000 | 728 | 1 | 1 | 13.0 | 1 | 10 | 114 | 114 | 117 / 124 / 119 | 125 / 129 / 119 | 1 | 11 / 15 / 5 | 14 / 18 / 8 | 19 / 21 / 18 | 11.6 | 3.02 | 7 | 13 |

#### 88mm_HE at wood_thick

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 810 | 1 | 1 | 158.1 | 1 | 101 | 119 | 119 | 119 / 120 / 119 | 122 / 120 / 121 | 1 | 3 / 1 / 2 | 21 / 19 / 20 | 20 | 762.9 / 766.0 / 765.8 | 7.04 / 6.19 / 6.11 | 1 | 0 |
| 32x6 | 100 | 810 | 1 | 1 | 158.1 | 1 | 101 | 136 | 136 | 136 | 136 | 1 | 0 | 35 | 15 | 767.8 / 763.3 / 766.4 | 7.21 / 7.07 / 6.24 | 1 | 0 |
| 32x8 | 100 | 810 | 1 | 1 | 158.1 | 1 | 101 | 136 | 136 | 137 / 136 / 137 | 137 / 136 / 137 | 1 | 1 / 0 / 1 | 36 / 35 / 36 | 16 / 15 / 16 | 767.8 / 763.3 / 766.4 | 7.21 / 7.07 / 6.24 | 1 | 0 |
| 64x6 | 1000 | 728 | 1 | 1 | 173.3 | 1 | 101 | 119 | 119 | 119 | 119 | 1 | 0 | 18 | 19 | 763.3 / 765.4 / 765.3 | 7.11 / 6.24 / 6.11 | 1 | 0 |
| 32x6 | 1000 | 728 | 1 | 1 | 173.3 | 1 | 101 | 136 | 136 | 137 / 136 / 136 | 137 / 136 / 136 | 1 | 1 / 0 / 0 | 36 / 35 / 35 | 16 / 15 / 15 | 767.7 / 762.5 / 766.7 | 7.23 / 7.12 / 6.25 | 1 | 0 |
| 32x8 | 1000 | 728 | 1 | 1 | 173.3 | 1 | 101 | 136 | 136 | 136 | 136 | 1 | 0 | 35 | 15 | 767.7 / 762.5 / 766.7 | 7.23 / 7.12 / 6.25 | 1 | 0 |

#### 88mm_HE at brick_corner

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 810 | 1 | 1 | 293.2 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x6 | 100 | 810 | 1 | 1 | 293.2 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |
| 32x8 | 100 | 810 | 1 | 1 | 293.2 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0.0 | 0.00 | 0 | 0 |

#### 88mm_HE at house_opening

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 810 | 0 | 1 | 3487.0 | 1 | 6 | 92 | 92 | 92 | 92 | 1 | 0 | 0 | 23 | 34.1 / 34.9 / 34.7 | 1.16 / 1.18 / 1.17 | 0 | 30 |
| 32x6 | 100 | 810 | 0 | 1 | 3487.0 | 1 | 6 | 92 | 92 | 92 | 92 | 1 | 0 | 0 | 23 | 34.2 / 35.0 / 34.1 | 1.16 / 1.18 / 1.15 | 0 | 30 |
| 32x8 | 100 | 810 | 0 | 1 | 3487.0 | 1 | 6 | 92 | 92 | 92 | 92 | 1 | 0 | 0 | 23 | 34.2 / 35.0 / 34.1 | 1.16 / 1.18 / 1.15 | 0 | 30 |

#### 88mm_HE at fir_trunk

| arm | range m | strike m/s | through | burst | blow N·s | dust t0 | freed t0 | t0+1 tick | 0.25 s | 1 s | 5 s | dust 5 s | after the blow | by contact | groups | momentum N·s | fastest m/s | pulse cracks | weight cracks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 64x6 | 100 | 810 | 1 | 1 | 512.5 / 512.1 / 511.8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 1 | 0 |
| 32x6 | 100 | 810 | 1 | 1 | 512.6 / 512.1 / 511.9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 1 | 0 |
| 32x8 | 100 | 810 | 1 | 1 | 512.6 / 512.1 / 511.9 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.00 | 1 | 0 |

