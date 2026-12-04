# E3: held, working or away? Nine local drives over 600 s (2026-12-04)

Subject: the game's physics world when tanks drive through loose building pieces, game state only
(hulls, belts, loose brick pieces, standing construction, ground). This lane ships no code. It drives
the hosted capacity workload E3 (`scripts/aws/drive/e3-junction-shuttle.json`: two tanks shuttle
22 m out and back through their breaches, one in the village hall, one in a village house) nine
times on this Mac and reads world-state counts. No tick time is read or reported. Every number is
MEASURED (arm, trajectory) or DERIVED (inputs named).

## The answer

**What E3 measures depends on the arm.**
- **Before the friction fix (arm P)**, E3 measures two tanks working through rubble. The hall tank
  is held for 0, 22 and 73 s of the 600 s on the three trajectories (0–12 %), all within the first
  100 s. Then it frees itself and shuttles for the rest of the run.
- **On main (arm M)**, E3 measures a mix. The hall tank is held for 81, 139 and 316 s (14–53 %), all
  within the first 400 s. On the literal trajectory it does something else as well. It is turned
  about 100° on the heap between 98 and 112 s. From 113 s it reverses out of the hall and on across
  the map; it is past 30 m from 120 s, for the last 480 s (80 % of the run), and 1,064 m from its
  start at the end. The drive script cannot bring a turned tank back (What looked wrong, item 1).
  So on main the hall tank works through rubble for 6, 77 and 47 % of the run.
- **On main with the belts reaching loose pieces (arm R)**, E3 measures two tanks working through
  rubble again: the hall tank is held 0, 0 and 3 s. But the arm itself raises the awake counts: it
  roughly doubles the house tank's island, and that tank is never held.
- The house tank is never held and never leaves its shuttle, in any of the nine runs.

**A held tank keeps neither more nor fewer pieces awake than the same tank working.** A tank's
island is the pieces touching it, directly or through other pieces; the physics keeps them awake
together. Over the run, the hall tank's island holds 250–333 awake pieces while held and 203–402
while working. Held over working is 0.64–1.63, both signs.

**The friction fix's sign is not settled by three trajectories, and the two earlier figures do not
both fit.**
- On the hosted measure (awake pieces in islands holding a tank, mean over ticks with any piece
  awake), P reads 377, 573 and 605, M reads 168, 393 and 402. Seven of the nine pairings are lower
  on main (−72 % to +6 %).
- The Mac's earlier −42 % is reproduced here to the digit. It is main's literal trajectory, the one
  on which the hall tank drives away. It is not a read of a working tank.
- The host's +34 % lies outside the local spread. The host's P (432) sits inside the local P range;
  its M (580) sits above every local M.
- Three trajectories of one build already span 377 to 605. That spread is as wide as either claim.

**Freeing the hall tank (R against M)** makes it shuttle 52–55 legs instead of 3–39 and raises the
awake count: tank islands 489–514 against 168–402, all awake 627–715 against 210–549. It does not
bring down more of the hall: 525–642 chunks fallen against 491–724. Part of R's rise belongs to the
arm, not to the freeing: the house tank's island is 1.6–2.9 times main's on R.

**The house tank alone** keeps 97, 182 and 235 pieces awake in its island on P and 95, 172 and 64 on
M. That shows no sign either way: the count follows how much of the house came down (403–691
chunks), not the build.

**Step A (the design review's finding 4): the arm freed the hall tank through the belts reaching,
not through its two known errors.** Over the stretch where main is held, the sampled support on
standing construction carries 0.0–0.2 % of the weight on R. The runs' lateral contacts with pieces
carry 0.1–0.2 %. The diagonal contacts carry 1.4–2.3 % on R against 0.3–3.5 % on M. The belts'
ground-facing contacts with pieces carry 39.5–52.8 % on R against 13.4–21.7 % on M, a gain of
25–31 points. The two shares are a few tenths of a percent of the weight.

## Builds and runs

| Arm | Build | What it is |
|---|---|---|
| M | lane `685ad6a8d` | main `4cdbe6a65` + the hold instrument and reach arm (merge of `lane/agent-a7934534ff522d012`, `6a0140e9a`) + this lane's census split; dev profile, `--features dev_ui,bitprobe` |
| R | the same binary | with `HOLDARM=reach=1` (K0's arm; an instrument, never a fix) |
| P | `3c99ad143` on `lane/agent-ae4ef0d32350b2ea4-pre` | arm M's build with the friction warm start taken out: the shipped diff `cdf687fab` → `563c88b58` (seven files: three of the vendored contact solver and its patch notes, `src/contact_transfer.rs`, two test files) applied in reverse |

- **Why that P.** The hosted lane established that `563c88b58` is main less the friction warm start
  and steps the 2 December world. I applied its shipped diff in reverse on top of arm M's build, so P
  and M carry the same instrument and differ by the fix alone. I did not use the older instrument
  on `lane/agent-a08e0fdad866e43a5-base`. Main's tip changed only `Cargo.toml`'s profiling profile
  since `cdf687fab`, so M's world is `cdf687fab`'s.
- **The check that P is that world.** The friction-fix lane's base reads 336.6 awake pieces in tank
  islands and 459.5 awake (W1, ticks to 14,300). P literal reads 336.7 and 459.5 there. Its patch
  reads 194.3 and 236.4; M literal reads 194.3 and 236.4. DIAG's base reads belly 2.6 s and no hold
  on the literal run, holds of 14.5 s and 7.3 s on `pp`, and 12.6 s on `pg`. P reads the same. All
  MEASURED, this lane's runs against `friction-warm-start-report.md` and
  `tank-held-by-rubble-2026-12-03.md`.
- **M and R are K0's six trajectories.** Read on K0's 52 s horizon with K0's reader, M gives K0a's
  main rows to the digit: holds 10.5 and 21.7 s at 21.47 m; 3.4 and 29.8 s; 39.7 s at 15.96 m. R gives
  K0b's main rows: 3, 3 and 3 legs; longest holds 0.8, 1.0 and 3.2 s. MEASURED.
- **The census split.** `src/net/contact_census.rs` adds `awake_by_tank` to each recorder row: each
  tank's entity and the awake pieces of its own island. It is the hosted readers'
  `awake_pieces_with_tank`, split. The two tanks' counts sum to it on all 19,201 ticks of each of
  the nine drives (MEASURED). The instrument only reads.
- **Never merged.** `lane/agent-a7934534ff522d012`, `lane/agent-ae4ef0d32350b2ea4-pre` and every
  `src/` change on this lane branch (the instrument merge, the census split, the hold trace's
  diagonal bin) are instruments and never merge. Only this report and its folder are for main.

**The drives.**
- Each is E3's workload with `observe_s` 720 instead of 600 (`tmp/e3-long.json`). Every reading is
  taken over 600 s of simulated time after the drive's first command.
- Each is local, hidden and silent (`run.sh`), one at a time, after `gate.sh` found no game process
  and normal memory pressure.
- The trajectories are the literal run and DIAG's two near-identity nudges: piece–piece friction
  × 1.0001 (`pp`) and piece–ground friction × 1.0001 (`pg`).
- All nine drives were VALID, and each covered the 600 s.
- The recorder's clock is placed on the drive's clock by the server script's 4 s run lead
  (`harness::RUN_LEAD_S`). Each run checks it: the first tick a tank's island holds an awake piece
  falls within 0.001 s of the first trace row where a piece touches that tank, for both tanks in all
  nine runs (MEASURED).

**Readings, as `e3held.py` defines them.**
- *Held*: the hull's ground speed is under 0.2 m/s while the drive commands motion, for 3 s or more
  (K0's hold).
- *Away*: the hull is more than 30 m from the drive's origin. That is past the 22 m shuttle and its
  braking overrun; the deepest any tank reached otherwise is 25.16 m (MEASURED, the house tank on
  P `pp`).
- *Working*: neither held nor away. Every tick is in exactly one of the three states.
- *Belly*: the hull proxies' net vertical force from loose pieces exceeds half the weight (DIAG's).
- *Legs*: drive-command reversals. *Driven*: the hull's path length in the ground plane.
- *Island*: the awake pieces in the tank's own island (`awake_by_tank`). *Tank islands*: the hosted
  measure, the awake pieces in islands holding a tank, both tanks together, mean over the ticks with
  any piece awake.
- *Chunks fallen*, and loose pieces awake, asleep and frozen per building: the recorder's targets at
  its last stats line within the horizon.

## Q1. For how much of 600 s is the hall tank held?

All MEASURED (arm, trajectory), 600 s after the first command.

| Arm, trajectory | Held s (share) | Holds ≥ 3 s; longest | Away s (from) | Working s | Belly s | Legs | Driven m | Deepest m | House: held / away s, legs, driven m |
|---|---|---|---|---|---|---|---|---|---|
| P lit | 0 (0 %) | 0 | 0 | 600 | 3 | 53 | 1,380 | 23.7 | 0 / 0, 59, 1,387 |
| P pp | 22 (4 %) | 2; 14.5 s | 0 | 578 | 28 | 54 | 1,260 | 23.3 | 0 / 0, 54, 1,410 |
| P pg | 73 (12 %) | 2; 60.4 s | 0 | 527 | 91 | 46 | 1,165 | 23.4 | 0 / 0, 53, 1,416 |
| M lit | 81 (14 %) | 3; 36.0 s | 480 (from 120 s) | 39 | 87 | 3 | 1,087 | 1,063.8 | 0 / 0, 55, 1,412 |
| M pp | 139 (23 %) | 5; 69.7 s | 0 | 461 | 146 | 39 | 1,035 | 23.5 | 0 / 0, 59, 1,383 |
| M pg | 316 (53 %) | 2; 243.7 s | 0 | 284 | 320 | 24 | 647 | 23.3 | 0 / 0, 59, 1,385 |
| R lit | 0 (0 %) | 0 | 0 | 600 | 2 | 52 | 1,372 | 23.5 | 0 / 0, 54, 1,413 |
| R pp | 0 (0 %) | 0 | 0 | 600 | 4 | 55 | 1,351 | 23.3 | 0 / 0, 53, 1,417 |
| R pg | 3 (1 %) | 1; 3.2 s | 0 | 597 | 1 | 53 | 1,356 | 23.8 | 0 / 0, 56, 1,405 |

The hall tank's held seconds by 100 s bin (MEASURED):

| Arm, trajectory | 0–100 | 100–200 | 200–300 | 300–400 | 400–600 |
|---|---|---|---|---|---|
| P lit / pp / pg | 0 / 22 / 73 | 0 / 0 / 0 | 0 | 0 | 0 |
| M lit / pp / pg | 80 / 81 / 88 | 1 / 58 / 100 | 0 / 0 / 99 | 0 / 0 / 29 | 0 |
| R lit / pp / pg | 0 / 0 / 3 | 0 | 0 | 0 | 0 |

- **Spread.** P is held 0–12 % of the run, M 14–53 %, R 0–1 % (DERIVED from the table). Every
  hold on every arm begins in the first 260 s; none is open at 600 s.
- **M's held share is a floor, not the whole story.** On the literal trajectory the tank stops
  being held at 101 s only to leave the hall: it works 39 s of 600.
- **The house tank is never held** in nine runs of 600 s (as in DIAG's and K0's 15 short drives).

## Q2. Does a held tank keep more or fewer pieces awake than the same tank working?

All MEASURED; awake pieces in the hall tank's own island, mean over the ticks in each state.

| Arm, trajectory | Held s | Mean while held | Working s | Mean while working | Away s | Mean while away | Held / working | Inside one 100 s bin with 10 s or more held: held / working |
|---|---|---|---|---|---|---|---|---|
| P pp | 22 | 250 | 578 | 392 | 0 | – | 0.64 | 0–100: 250 / 207 |
| P pg | 73 | 315 | 527 | 372 | 0 | – | 0.85 | 0–100: 315 / 251 |
| M lit | 81 | 333 | 39 | 205 | 480 | 17 | 1.63 | 0–100: 333 / 137 |
| M pp | 139 | 267 | 461 | 203 | 0 | – | 1.31 | 0–100: 265 / 119; 100–200: 271 / 210 |
| M pg | 316 | 274 | 284 | 402 | 0 | – | 0.68 | 0–100: 266 / 106; 300–400: 287 / 324 |
| R pg | 3 | 304 | 597 | 321 | 0 | – | 0.95 | – |

P lit, R lit and R pp are never held; their working means are 277, 280 and 235.

- **No consistent sign.** Over the run, held over working is 0.64–1.63 (DERIVED from the table). A
  held tank's island holds 250–333 pieces; the same tank working holds 203–402.
- **The 0–100 s bin favours held, for a reason that is not the hold.** That bin's working ticks
  include the run-up before the first piece breaks and the approach over a young heap. Past the
  first bin there are two time-matched reads: M `pp` 100–200 s, held 271 against working 210
  (1.29), and M `pg` 300–400 s, held 287 against working 324 (0.89).
- **Plainly.** A held tank does not keep a different count from a working one. The island follows the
  size of the pile under and around the tank, which grows through the run (next table).
- **Away**, M's literal tank keeps 17 awake pieces in its island for 480 s on open ground. They can
  only be pieces it carries.

## Q3. P against M: does the friction fix raise or lower the pieces awake in tank islands?

All MEASURED but the last column. *Tank islands*: the hosted measure, over the 600 s horizon; in
brackets over the recorder's first 560 s (the hosted pairing's window) and the Mac's earlier W1
window (recorder ticks to 14,300).

| Arm, trajectory | Tank islands (0–560 s; W1) | Hall island | House island | All awake, mean (W1, while any awake) | Peak awake | Hall held share |
|---|---|---|---|---|---|---|
| P lit | 377 (373; 336.7) | 277 | 97 | 520 (459.5) | 1,217 | 0 % |
| P pp | 573 (562; 514.9) | 387 | 182 | 711 (662.2) | 1,211 | 4 % |
| P pg | 605 (597; 576.0) | 365 | 235 | 765 (761.4) | 1,152 | 12 % |
| M lit | 168 (174; 194.3) | 72 | 95 | 210 (236.4) | 763 | 14 %, away 80 % |
| M pp | 393 (387; 376.6) | 218 | 172 | 549 (496.9) | 927 | 23 % |
| M pg | 402 (391; 367.5) | 334 | 64 | 520 (427.5) | 1,268 | 53 % |
| host, `pre` / main (one trajectory each, capacity re-run) | 432 / 580 (0–560 s) | – | – | 578 / 707 | 883 / 1,071 | not read |

M / P − 1 over all nine pairings (DERIVED from the table):

| Measure | All three M | M without its literal (away) trajectory | Pairings lower on M |
|---|---|---|---|
| tank islands, 600 s | −72 % to +6 % | −35 % to +6 % | 7 of 9 |
| tank islands, 0–560 s | −71 % to +5 % | −35 % to +5 % | 7 of 9 |
| tank islands, W1 window | −66 % to +12 % | −36 % to +12 % | 7 of 9 |
| hall island | −81 % to +21 % | −44 % to +21 % | 8 of 9 |
| all awake | −73 % to +6 % | −32 % to +6 % | 7 of 9 |

- **Locally, the fix lowers the count or leaves it.** Seven of nine pairings read lower on M; the two
  that read higher, M `pp` and M `pg` against P literal, are +4 % and +6 % (DERIVED).
- **The Mac's −42 %** is the literal pairing in the W1 window, 194.3 / 336.7 − 1 = −42.3 %
  (DERIVED). It lies inside the spread. It is the trajectory on which M's hall tank left the hall at
  120 s, so it is no read of a working tank. Without that trajectory, the spread on the same window
  is −36 % to +12 %, and −42 % falls outside it.
- **The host's +34 %** (580 / 432 − 1) lies outside the spread on every window. The host's `pre`
  value, 432, sits inside P's local range (373–597 on 0–560 s). Its main value, 580, sits above
  every local M (174–391).
- **Neither sign is settled.** One build's three trajectories already differ by more than either
  claim: P's tank-island measure runs from 373 to 597 (0–560 s). What M does consistently is hold
  the hall tank longer: 14–53 % of the run against 0–12 %, as DIAG found in 52 s.

## Q4. M against R: what does freeing the hall tank do?

All MEASURED but the ratios (DERIVED, R / M).

| Arm, trajectory | Hall held / away s | Hall legs | Hall driven m | Hall chunks fallen (of 1,007), at 100 / 300 / 600 s | Hall loose at 600 s: awake / asleep / frozen | Tank islands | Hall island | House island | All awake |
|---|---|---|---|---|---|---|---|---|---|
| M lit | 81 / 480 | 3 | 1,087 (1,064 m from its origin at 600 s) | 427 / 491 / 491 | 16 / 0 / 421 | 168 | 72 | 95 | 210 |
| M pp | 139 / 0 | 39 | 1,035 | 421 / 485 / 596 | 536 / 15 / 7 | 393 | 218 | 172 | 549 |
| M pg | 316 / 0 | 24 | 647 | 363 / 377 / 724 | 653 / 16 / 36 | 402 | 334 | 64 | 520 |
| R lit | 0 / 0 | 52 | 1,372 | 577 / 601 / 608 | 548 / 22 / 10 | 489 (×2.91) | 280 (×3.89) | 206 (×2.16) | 715 (×3.41) |
| R pp | 0 / 0 | 55 | 1,351 | 453 / 460 / 525 | 460 / 22 / 7 | 514 (×1.31) | 235 (×1.08) | 276 (×1.60) | 676 (×1.23) |
| R pg | 3 / 0 | 53 | 1,356 | 469 / 530 / 642 | 574 / 31 / 7 | 511 (×1.27) | 321 (×0.96) | 187 (×2.90) | 627 (×1.21) |

- **How much of the hall it works through.**
  - Freed, the hall tank drives its full shuttle all run: 52–55 legs and 1,351–1,372 m, against
    24–39 legs and 647–1,035 m on M where it stays in the hall.
  - It does not bring down more of the hall. At 600 s, R reads 525–642 chunks fallen and M
    491–724: R is higher on the literal trajectory, where M's tank left, and lower on the other two.
  - The hall's falls come in late waves on both arms: M `pg` +345 chunks between 300 and 500 s, R
    `pg` +99 between 500 and 600 s.
- **The awake count rises.** Tank islands are 1.27–1.31 times M's where M's tank stays in the hall,
  and all awake 1.21–1.23 times (DERIVED).
- **Part of that rise is the arm's own.** The hall tank's island is about M's (×1.08 and ×0.96).
  The house tank's island, which no hold touches, is 1.6–2.9 times M's: 187–276 against 64–172.
  - The arm's margin makes inert contacts between the runs and pieces up to 0.17 m away. Those
    contacts join pieces into the tank's island, where they stay awake while the tank does (K0's
    item 4; first measured here).
  - So R's counts overstate what freeing the tank does, by an amount this count does not separate.
    This is an observation of what E3 would see with this arm, not a forecast of #354's cost.

## Q5. The house tank alone: P against M

All MEASURED but the ratios. Awake pieces in the house tank's island; the tank is never held or
away in any run.

| Arm, trajectory | Mean | 0–100 | 100–200 | 200–300 | 300–400 | 400–500 | 500–600 | House chunks fallen at 600 s (of 1,077) | House loose at 600 s: awake / asleep / frozen |
|---|---|---|---|---|---|---|---|---|---|
| P lit | 97 | 113 | 93 | 89 | 93 | 102 | 94 | 459 | 234 / 38 / 118 |
| P pp | 182 | 95 | 94 | 104 | 212 | 315 | 271 | 691 | 530 / 35 / 100 |
| P pg | 235 | 196 | 261 | 216 | 222 | 229 | 288 | 690 | 6 / 480 / 175 |
| M lit | 95 | 123 | 108 | 97 | 86 | 82 | 77 | 460 | 115 / 223 / 75 |
| M pp | 172 | 160 | 175 | 180 | 177 | 172 | 168 | 520 | 323 / 46 / 118 |
| M pg | 64 | 80 | 70 | 60 | 55 | 56 | 65 | 403 | 129 / 47 / 150 |

- **No sign.** M / P − 1 runs from −73 % to +77 % over the nine pairings; the means are 110 against
  172 (DERIVED). Each build's own three trajectories span a factor of 2.4 (P) and 2.7 (M).
- **What the count follows.** It follows how much of the house fell.
  - The three runs with the most fallen read 182, 235 and 172 (691, 690 and 520 chunks); those
    with the least read 97, 95 and 64 (459, 460 and 403 chunks).
  - P `pp`'s count doubles after 300 s, when the house loses another 179 chunks (509 → 688 between
    300 and 400 s).
- **The house pile sleeps between passes.** On P `pg`, from 560 to 684 s on the recorder's clock,
  the house tank's island peaks at 556–569 awake in each pass. It drops to 1–7 for 9–10 s while the
  tank is out of the pile. In each of those six gaps the awake pieces outside both tanks' islands
  reach 0, so the pile has gone to sleep (MEASURED).

## Step A: where the arm's lift came from

Asked by the design review `.agents/scratch/belt-one-displacement-review-2026-12-04.md` (finding 4).
Did the reach arm free the hall tank through the belts reaching, or through its two known errors?
The two errors are the stub double count, sampled support on standing construction under a piece,
and the margin's ring, run contacts through lateral normals.

- **The stretch.** Arm M's hall-tank holds of 3 s or more within 52 s of the first command:
  - literal 19.6–52.0 s;
  - `pp` 17.9–21.3 and 22.2–52.0 s;
  - `pg` 12.3–52.0 s.
  Each arm is read over the same stretch of simulated time. R's tank is not held there; it drives
  at 1.6–2.2 m/s.
- **The added bin.** The trace gains one bin (`src/net/hold_trace.rs`, `diag`): run contacts whose
  hull-frame normal lies more than 30° from both the vertical and the lateral axis (|x| and |y|
  both over 0.5). That is the diagonal of a run's outline, where the margin's ring rounds the
  shoe's edge. It is a subset of the dominant-axis bins, not added to them.
- **The drives.** Six short drives (arms M and R, three trajectories, 62 s observed) of the build
  with that bin (`stepa.sh`). Each repeats the 600 s drive of its arm and trajectory to 0.000 m at
  all 1,664–1,665 aligned ticks (MEASURED), so the bin changed no world. Their traces were deleted
  after reading.

Percent of the hall tank's weight (559.2 kN), mean vertical force over the stretch. MEASURED
(`stepa.py`, `stepa-readings.txt`) but the gain (DERIVED, R − M).

| Trajectory, arm | 1. Sampled support on standing construction | 2. Runs on pieces, lateral normals (+x / −x) | Of runs on pieces, diagonal normals | Runs on pieces, ground-facing normals (+y) | Gain in ground-facing, R − M | Sampled support on terrain | Belly | Bump stops |
|---|---|---|---|---|---|---|---|---|
| literal, M | 0.0 | 0.0 / 0.1 | 0.4 | 13.4 | | 0.0 | 86.2 | 0.3 |
| literal, R | 0.0 | 0.1 / 0.1 | 1.6 | 43.0 | +29.6 | 49.6 | −1.2 | 6.7 |
| `pp`, M | 0.0 | 0.1 / 0.0 | 3.5 | 14.2 | | 1.1 | 73.3 | 11.4 |
| `pp`, R | 0.0 | 0.0 / 0.1 | 2.3 | 39.5 | +25.3 | 38.6 | 11.6 | 9.0 |
| `pg`, M | 0.5 | 0.0 / 0.3 | 0.3 | 21.7 | | 0.4 | 70.0 | 7.0 |
| `pg`, R | 0.2 | 0.1 / 0.1 | 1.4 | 52.8 | +31.1 | 22.8 | 9.2 | 14.2 |

- **Both shares are a few tenths of a percent of the weight.** On R the stub bound is 0.0–0.2 % and
  the lateral contacts 0.1–0.2 %. The belts' ground-facing contacts with pieces gained 25–31 points.
- **The diagonal part is small too.** It is 1.4–2.3 % on R. M, with no margin, reads 0.3–3.5 %, so
  the ring adds at most 1.2 points, and on `pp` R reads less than M. This part sits inside the
  ground-facing and lateral columns, not beside them.
- **Fore-and-aft normals** on pieces carry at most 0.1 % on either arm (`stepa-readings.txt`).
- **Plainly.** The arm freed the tank because its belts bore on the pieces, not through either
  error. By this count slice 1 of #354 should free the tank as the arm did. The arm's island
  inflation (Q4) is a separate effect: it changes which pieces stay awake, not what holds the hull.

## What looked wrong

1. **The shuttle cannot bring back a tank turned on the heap** (`src/net/harness.rs`,
   `Shuttle::turn`).
   - **What happened.** On M literal the hull turned from −22.8° to +81.3° of yaw on the heap,
     98–112 s, while the drive commanded reverse. Its return leg opened at 22.00 m (65.4 s). At 113.188 s the
     leg had missed its origin (nearest 21.16 m, now 22.17 m), so the script turned it forward. One
     tick later the tank stood past `reach_m` (22.19 m), so the script opened a new return leg with
     its nearest at 22.19 m. `missed` needs the nearest inside the reach, so it never fires again.
     The tank reverses for the rest of the run and is 1,064 m out at 600 s (MEASURED: reversals at
     65.375, 113.188 and 113.219 s).
   - **What it cost.** This trajectory is the friction-fix lane's W1 drive. Its −42 % was this
     event, not the fix. The hosted E3 has no trace, so whether a hosted drive ever did this is not
     known.
   - This lane changes no script. The fix belongs to the harness's owner.
2. **The reach arm raises awake counts by itself**: the house tank's island is 1.6–2.9 times M's
   (Q4). R's awake numbers are E3 with this instrument, not E3 after #354.
3. **"Awake in tank islands" leaves out a fifth to a third of the awake pieces.**
   - Awake pieces in islands holding no tank average 145, 142 and 164 on P, 43, 159 and 121 on M,
     and 229, 166 and 120 on R. That is 19–32 % of all awake (MEASURED; DERIVED share).
   - The hosted measure swings with where each tank stands in its shuttle. On P `pg`, 560–684 s on
     the recorder's clock, the hall tank's island drops to 3–8 for 6–9 s of each of five passes.
     In the first two of those gaps the hall pile stays awake on its own: 564–577 pieces outside
     the measure throughout. In the last three it goes to sleep within the gap, as the house pile
     does in all six of its gaps (Q5) (MEASURED).
   - At 600 s the hall has 460–653 pieces awake on every run whose tank stayed in the hall. On M
     literal, whose tank left, it has 16 awake and 421 frozen (MEASURED, Q4 table).
4. **Three drives fell behind the wall clock**: M `pp` by 55.9 s at the horizon, P `pg` by 36.1 s,
   M `pg` by 10.8 s. The fall was gradual: the largest step between two ticks is 0.51 s, so the Mac
   did not sleep. None was rerun. Each covered its 600 simulated seconds inside the 720 s
   observation, and a local drive's world does not depend on its pace (K0, item 1).
5. **One literal run is not a sample.** The hosted pairing and the Mac's earlier pairing each read
   one trajectory per build. Here one build's three trajectories differ by up to 60 % on the hosted
   measure (P: 377 to 605) and by a factor of 2.4 on the house tank's island (MEASURED).

## Unknowns

- **The fix's sign.** Three trajectories per build cannot fix it. The local spread (−72 % to +6 %)
  does not reach the host's +34 %. Whether the host's main trajectory is an outlier, or the x86
  build's trajectories spread differently, is not measured. Ten nudges per arm would show the
  distributions; a measure per working-tank second would take the held and away time out of it.
- **The arm's island inflation, separated.** No reading here splits R's rise into the freeing and
  the margin's inert contacts. Counting a piece only when a non-zero force links it to the tank's
  island would.
- **Hosted.** Nothing here ran on the host. The awake counts are counts, not costs.
- **Away on the host.** Whether any hosted E3 drive lost its hall tank to the shuttle's blind spot
  is unknown (item 1).
- **The house's large falls** were not looked into: P `pp` loses 179 more chunks at 300–400 s, and
  by 100 s R `pp` and P `pg` have lost 676 and 666 chunks, against 398–478 on the other seven
  drives.

## Commits and files

- `e23f0363f`: merge of `lane/agent-a7934534ff522d012` at `6a0140e9a` (the hold instrument and the
  reach arm).
- `685ad6a8d`: the census split (`awake_by_tank`), `gate.sh`, `run.sh`.
- `3c99ad143` on `lane/agent-ae4ef0d32350b2ea4-pre`: arm P.
- `336b4e421`: `e3held.py`, `tables.py`, `batch.sh`.
- `f646da62e`: the hold trace's diagonal bin, `stepa.py`, `stepa.sh`.
- The commit holding this report adds the measure of awake pieces outside tank islands and the
  split's tick check to `e3held.py`, `readings.json` and `stepa-readings.txt`.
- `.agents/scratch/e3-held-or-working-2026-12-04/` holds the readers, the wrappers, `readings.json`
  (every reading of the nine drives) and `stepa-readings.txt` (Step A's six drives).
- The traces, logs and binaries were in the bay's `tmp/` and are not kept. Every number above is
  copied here.
- Never merged: both lane branches named above and every `src/` change on this lane branch.
