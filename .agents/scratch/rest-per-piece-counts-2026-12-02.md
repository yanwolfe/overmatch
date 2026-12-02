# Rest per piece: counts, 2026-12-02

Subject: the game's building-destruction model, game state only. This report counts loose rubble
pieces, their rest, and the per-piece freeze proposed in
`.agents/scratch/rest-per-piece-design-2026-12-02.md` (DESIGN below), candidate A. The counting code
is TEMPORARY. It lives on this lane branch only, never merges, and nothing was fixed.

## Answer

| workload | awake pieces a tick, mean (peak) | optimistic: meets every term | pessimistic | rule as written, held (hold simulation) |
|---|---|---|---|---|
| W1 junction shuttle | 528 (1,278) | **0.39** | **0.001** | **0.27** |
| W2 park-off | 135 (311) | **0.08** | **0.008** | **0.07** |
| W3 house_0074 felled alone | 730 (795) | **0.46** | **0.000** | **0.19** |

All MEASURED: the counting build, local scripted drives, shares of awake piece-ticks over the ticks
with an awake piece. Each workload ran twice and the counts were identical tick for tick.

- **Go line: not cleared.** The line is 0.52 of the pieces a shuttling tank keeps awake. Under W1
  the optimistic share is 0.39 over the run and 0.43 after its first 300 s. Per second it is 0.12 /
  0.39 / 0.57 (p10 / p50 / p90). Counting only pieces in the tanks' islands it is 0.36. Under the
  rule as written, with the budget and the thaws, 0.27 are held. The pessimistic share is 0.001. No
  reading of DESIGN's rule reaches 0.52 over the run. Two readings outside it come near:
  - the push measured net, |Σ ΔJ|: 0.51 over the run and 0.56 after 300 s;
  - no push test at all: 0.60 and 0.66.
- **DESIGN's other go clause is met.** It says go "if shattering piles are still in the game".
  house_0074 still shatters on main into 795 pieces (MEASURED, W3). But in that pile the rule as
  written holds 0.19 (0.42 with no budget), not the forecast "static about 10 s after the felling".
- **Flap, not hold.** A piece that qualifies stays qualified for a median of 2 ticks in every
  workload. Of the piece-ticks that qualify, 0.47 (W1) and 0.50 (W3) are disturbed within 16 ticks.
  In the hold simulation the median held piece thaws after 2 to 3 ticks, and held pieces thaw 1.16
  (W1) and 1.70 (W3) times per held piece-second. In W3, with no tank within 100 m, that is 7.4
  freezes and 7.2 thaws a tick.
- **Push change disturbs rested pieces most.** It ends 0.66 of W1's holds and 0.90 of W3's. Reach
  is second: 0.23 in W1, of which a moving tank's own reach is 0.05 and moving pieces the rest. Of
  the push changes that end a hold, 0.8 lie between 1 and 2 × mass × rest speed. That is between
  half of and one tick of the piece's own weight (DERIVED: g·dt = 9.81 m/s² × 31.25 ms = 0.31 m/s
  = 2.04 × 0.15 m/s). It is load moving between a resting piece's contacts, and it is there with
  nothing moving. From 10 s to 38 s after W3's felling, 3.3 bodies on the map fail the rest test on
  average, and the push test still fails 0.44 of the rested pieces (MEASURED).

## Method

### What was built

`src/net/rest_count.rs` is one system in `FixedPostUpdate`. It runs after Avian's writeback and
the breakage split, before the game's freeze. It reads and prints; it writes no game state. Each
recorder tick it prints one `rest_count {json}` line. Its other edits:

- `src/debris/freeze.rs` gains visibility only (`Reach`, `Solid`, `union`, `Freeze`, `freeze`),
  plus one call in `Loads::pushed` that records the game-pushed body.
- `src/net/contact_census.rs` gains a tick accessor.
- `src/net/mod.rs` and `src/net/server_stats.rs` register the module.

The build is main at dded36f91 plus that code, dev profile, `--features dev_ui,bitprobe`. The
drives ran the committed code except for one enum variant renamed afterwards for clippy.

### Terms as counted

DESIGN section 3, judged after each step on the recorded world:

- **T1 rested:** `SleepTimer` ≥ `TimeToSleep`. Only awake dynamic pieces are counted.
- **T2:** every body it touches is static, a frozen piece, asleep, or rested. Touching means a
  contact pair that touches and generates constraints.
- **T3:**
  - *direct:* it touches static matter or a frozen piece;
  - *chain* (DESIGN section 7's "from the ground up"): a least fixed point up through pieces that
    pass every term. The optimistic set uses the chain.
- **T4 steady push:** take the pairs with awake non-static bodies that were also present at the last
  count. Sum |J_now − J_before| over them, with J =
  `ContactPair::total_normal_impulse` from the piece's side, and test the sum against mass × v_r
  (v_r = `SleepThreshold::linear` × `PhysicsLengthUnit`, 0.15 m/s). Three readings:
  - *per collider pair* (DESIGN's words), the one used in the optimistic set and the hold
    simulation;
  - *per body pair*;
  - *net*, |Σ ΔJ|, the change a free piece would feel, which is DESIGN's own justification.
- **T5:** no moving body's reach meets it. Reach uses `freeze::Reach::islands`, today's swept
  bounds. A mover is an awake non-static body failing `avian_ext::rest_test::at_rest` after the
  step, which is the velocity it starts the next step with. The targets are the awake pieces'
  `ColliderAabb`.
- **T6:** neither its pose nor its velocity changed after the physics tick.

**Pessimistic:** a greatest fixed point. A piece stays in the set only while every awake non-static
body it touches stays in it too, with support re-closed inside the set.

**Location of a failing piece**, first that applies:

- hull: touches a tank's hull collider;
- belt: touches a soft run;
- tank reach: a tank's reach meets it;
- tank island: in an island that holds a tank;
- tank wake: touched or reached by a tank in the last 64 ticks;
- rim: touches static matter and at most two piece bodies;
- pile other.

### Hold simulation

The hold simulation runs the rule as if pieces froze. A held piece stays dynamic and the physics
never sees the hold, so there is no feedback.

- **New holds:** at most `FREEZE_PIECE_BUDGET` (8) a tick, longest rested first, pose bits breaking
  ties. A holding neighbour counts as frozen: fixed for T2 and T3, no push for T4.
- **Thaw causes:**
  - reach by moving bodies other than held pieces, tagged when a moving tank's reach is among them;
  - push change against bodies that would still be awake;
  - game push (`Loads::pushed`);
  - support change.
- **Moved with no cause:** a held piece that fails the rest test with no cause is recorded apart.
- **After a thaw** the piece waits `TimeToSleep` (16 ticks) before it may hold again. This stands
  in for Avian zeroing a thawed body's timer.

It runs three times: the push test as written; the net reading; the push test as written with no
budget.

### Workloads

Local scripted drives (`scripts/aws/drive_price.py local`): two headless clients, the server drives
the tanks, `OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1`, never beside another
game process.

- **W1:** `scripts/aws/drive/e3-junction-shuttle.json`, the full 600 s of wall clock. Run 2
  recorded 19,065 ticks, 594.9 s of them with an awake piece, and W1's tables are that run. Run 1
  fell further behind the wall clock and recorded 16,928 ticks.
- **W2:** `scripts/aws/drive/e3-park-off.json`, with `observe_s` cut from 600 to 150 s. Every piece
  slept or froze by 34.8 s after start (MEASURED: the drive's awake-piece seconds, both sites). The
  tanks are parked from then on and only the turrets turn, so the cut drops only ticks with no awake
  piece.
- **W3:** `.agents/scratch/shattering-sites/fell-0074.json` from `lane/agent-ab0550d2283ed4c27`.
  house_0074 is felled at 10 s. Two tanks shuttle 117 m or more away.

### Repeats and the same-world proof

**Repeat, MEASURED.** Each `rest_count` line was compared with the same tick's line in the other
run (lists sorted, the shot clock dropped):

- W1: all 16,883 of run 1's ticks with an awake piece match run 2. Only common ticks can be
  compared, because the runs fall behind the wall clock by different amounts.
- W2: 633 of 633 ticks match. W3: 1,224 of 1,224.

**Same world, MEASURED.** Unmodified main at dded36f91 was built with the same profile and features
and run on W3. Its recorder rows were compared with the committed counting build's W3 runs on every
non-timing field: 180 per row, everything but keys ending `_us` and `elapsed_s`, the world
fingerprint included.

- Run 2: all 4,858 common rows identical.
- Run 1: identical from row 165 on, and the world fingerprint never differs. Rows 1 to 164
  differ only in client-connect counters (broad-phase candidates, colliders added, belt samples),
  all before the felling at row 322. Two counting runs of W2 differ from each other in the same way
  (rows 1 to 72), so this is connect timing, not the counting.

Counting changes no result.

## Tables

All MEASURED as above unless labelled DERIVED. Shares are of awake piece-ticks over each workload's
window, the ticks with at least one awake piece: W1 594.9 s, W2 19.8 s, W3 38.2 s.

### 1. Sets

| set | W1 | W2 | W3 |
|---|---|---|---|
| rested (T1) | 0.822 | 0.239 | 0.916 |
| passing the rest test this step | 0.936 | 0.422 | 0.955 |
| optimistic, chain support (headline) | 0.393 | 0.076 | 0.465 |
| optimistic, direct support only | 0.344 | 0.064 | 0.414 |
| optimistic, push per body pair | 0.395 | 0.078 | 0.467 |
| optimistic, push net | 0.506 | 0.095 | 0.643 |
| optimistic, no push test (bound) | 0.605 | 0.108 | 0.850 |
| pessimistic | 0.001 | 0.008 | 0.000 |
| pessimistic, push net | 0.001 | 0.009 | 0.000 |
| held, rule as written (budget 8) | 0.270 | 0.069 | 0.186 |
| held, push net (budget 8) | 0.315 | 0.083 | 0.215 |
| held, rule as written, no budget | 0.367 | 0.070 | 0.418 |

### 2. Spread over time

Per-second share, p10 / p50 / p90:

| set | W1 (596 s) | W2 (20 s) | W3 (39 s) |
|---|---|---|---|
| optimistic | 0.115 / 0.391 / 0.569 | 0.000 / 0.056 / 0.216 | 0.119 / 0.505 / 0.547 |
| optimistic, push net | 0.148 / 0.502 / 0.728 | 0.000 / 0.058 / 0.283 | 0.147 / 0.701 / 0.755 |
| pessimistic | 0.000 / 0.000 / 0.001 | 0.000 / 0.000 / 0.028 | 0.000 / 0.000 / 0.000 |
| held, rule as written | 0.070 / 0.271 / 0.485 | 0.000 / 0.040 / 0.195 | 0.068 / 0.190 / 0.239 |

W1 by part: in each part, the mean awake pieces a tick and the share in each set.

| from the first awake piece | awake | rested | optimistic | push net | no push test | held, as written | held, no budget | tank-island awake | of them optimistic |
|---|---|---|---|---|---|---|---|---|---|
| 0–300 s | 428 | 0.77 | 0.35 | 0.43 | 0.52 | 0.27 | 0.32 | 312 | 0.29 |
| 300–595 s | 630 | 0.86 | 0.43 | 0.56 | 0.66 | 0.27 | 0.40 | 472 | 0.41 |

W3 by 10 s window:

| from the first awake piece | awake | rested | optimistic | push net | no push test | held, as written | held, no budget | moving bodies |
|---|---|---|---|---|---|---|---|---|
| 0–10 s | 630 | 0.69 | 0.30 | 0.40 | 0.55 | 0.17 | 0.27 | 124 |
| 10–20 s | 757 | 0.98 | 0.49 | 0.68 | 0.92 | 0.21 | 0.44 | 3.9 |
| 20–30 s | 768 | 0.98 | 0.52 | 0.72 | 0.94 | 0.18 | 0.47 | 3.1 |
| 30–38 s | 772 | 0.99 | 0.54 | 0.75 | 0.96 | 0.19 | 0.49 | 2.7 |

Two tanks shuttling far off are two of W3's moving bodies. Under today's rule the pile slept whole
38.2 s after its first awake piece: no piece was awake after that.

W2's awake pieces are mostly the drive phase. From 10 s to 18 s after its first awake piece, 43 to
58 pieces a tick touch a tank hull. One tank sleeps at 18 to 20 s, and the window ends at 19.8 s.

### 3. Terms

Among rested pieces: the share that meets each term, and the share that fails only that term.

| term | W1 meets / only | W2 meets / only | W3 meets / only |
|---|---|---|---|
| T2 touches nothing unrested | 0.870 / 0.014 | 0.618 / 0.064 | 0.943 / 0.013 |
| T3 touches fixed or frozen (direct) | 0.822 / 0.070 | 0.789 / 0.086 | 0.763 / 0.071 |
| T4 push, per collider pair | 0.620 / 0.179 | 0.625 / 0.073 | 0.550 / 0.264 |
| T4 push, per body pair | 0.624 / – | 0.641 / – | 0.554 / – |
| T4 push, net | 0.791 / 0.094 | 0.771 / 0.040 | 0.754 / 0.156 |
| T5 outside every mover's reach | 0.771 / 0.076 | 0.606 / 0.086 | 0.970 / 0.004 |
| T6 not written | 1.000 / 0.000 | 1.000 / 0.000 | 1.000 / 0.000 |
| every term, chain support | 0.478 | 0.319 | 0.507 |

### 4. Where the failing pieces are

W1: for each location, the awake pieces a tick there, the share of them rested, the share
optimistic, and its share of all failing pieces.

| W1 location | awake a tick | rested | optimistic | of all failing |
|---|---|---|---|---|
| hull | 27.7 | 0.149 | 0.000 | 0.087 |
| belt | 18.7 | 0.676 | 0.000 | 0.058 |
| tank reach | 75.7 | 0.734 | 0.008 | 0.235 |
| tank island | 274.0 | 0.919 | 0.514 | 0.415 |
| tank wake | 13.1 | 0.873 | 0.650 | 0.014 |
| rim | 28.7 | 0.692 | 0.623 | 0.034 |
| pile other | 90.1 | 0.876 | 0.441 | 0.157 |

- **W1:** a tank's reach meets 122 awake pieces a tick on average, 419 at most. The tanks' islands
  hold 391 awake pieces a tick (0.74 of awake). Of those, 0.825 are rested and 0.361 are
  optimistic.
- **W2:** failing pieces lie on the hull (0.456), in a tank's reach (0.245), in the wake (0.101), in
  a tank island (0.070), in the pile (0.066), on a belt (0.036) and at the rim (0.026). A tank's
  reach meets 92 pieces a tick on average, 260 at most.
- **W3:** no tank is within 32 m. Failing pieces are 0.915 in the pile and 0.085 at the rim. The rim
  is optimistic at 0.770, against 0.390 for the rest of the pile.

W1 by distance from the nearest awake tank's origin:

| W1 distance | <4 m | 4–8 m | 8–16 m | 16–32 m | ≥32 m |
|---|---|---|---|---|---|
| awake a tick | 129.0 | 143.9 | 143.9 | 110.8 | 0.5 |
| optimistic | 0.055 | 0.452 | 0.553 | 0.502 | 0.818 |

### 5. Push change among rested pieces

Over mass × rest speed. "Sum" is DESIGN's reading; "net" is |Σ ΔJ|. The W1 and W3 columns are
DESIGN's count 4 "among resting neighbours": rested pieces that touch only rested bodies, fixed
matter or sleepers, and no tank.

| push change | W1 sum | W1 net | W3 sum | W3 net | W2, touching a rested awake tank (625 piece-ticks) |
|---|---|---|---|---|---|
| <0.01 | 0.107 | 0.112 | 0.087 | 0.090 | 0.128 |
| 0.01–0.1 | 0.115 | 0.170 | 0.076 | 0.105 | 0.309 |
| 0.1–0.5 | 0.263 | 0.379 | 0.220 | 0.336 | 0.235 |
| 0.5–1 | 0.175 | 0.174 | 0.177 | 0.233 | 0.104 |
| 1–2 | 0.161 | 0.101 | 0.205 | 0.164 | 0.074 |
| 2–10 | 0.152 | 0.058 | 0.221 | 0.070 | 0.114 |
| ≥10 | 0.027 | 0.007 | 0.014 | 0.003 | 0.037 |

- W1's tanks never sat at rest, so there are 0 piece-ticks touching a rested awake tank.
- DESIGN's count 5 asks how often velocity alone would miss a push. Pieces passed the rest test
  while taking at least mass × v_r of normal impulse from moving bodies on 24.9 piece-ticks a tick
  in W1, 9.6 in W2 and 6.9 in W3. In W1 that is 0.05 of those passing the rest test.

### 6. Churn

| | W1 | W2 | W3 |
|---|---|---|---|
| qualifying runs ended (median length, ticks) | 522,870 (2) | 912 (2) | 64,753 (2) |
| qualifying piece-ticks disturbed within 16 ticks (DESIGN's count 3) | 0.469 | 0.344 | 0.503 |
| of them by push / reach / support / neighbour unrested / own rest | 0.365 / 0.096 / 0.023 / 0.011 / 0.001 | 0.262 / 0.052 / 0.042 / 0.026 / 0.002 | 0.446 / 0.040 / 0.023 / 0.016 / 0.005 |
| entries to the optimistic set a tick: mean, p99 (ticks over the budget of 8) | 27.5, 97 (0.80) | 1.4, 12 (0.04) | 53.0, 82 (0.92) |

How count 3 is reckoned:

- A run of length L that ends by a disturbance holds min(L, 16) disturbed piece-ticks.
- A run that ends because its island fell asleep counts none.
- A run may end on several terms at once, so the terms do not sum to the total.

The hold simulation, with the rule as written and the budget of 8:

| | W1 | W2 | W3 |
|---|---|---|---|
| holds started a tick | 5.94 | 0.68 | 7.36 |
| thawed holds: median / p90 length, ticks | 3 / 36 | 2 / 16 | 2 / 25 |
| thaws per held piece-second | 1.16 | 1.23 | 1.70 |
| hold ends by push change | 0.657 | 0.404 | 0.904 |
| by reach (by a moving tank) | 0.233 (0.045) | 0.095 (0.005) | 0.076 (0) |
| by support | 0.000 | 0.025 | 0 |
| by game push | 0 | 0 | 0 |
| moved with no thaw cause | 0.002 | 0.005 | 0.003 |
| island fell asleep (censored) | 0.128 | 0.476 | 0.021 |
| push changes at a push thaw lying in 1–2 × mass × v_r | 0.81 | 0.82 | 0.81 |

- **Push net:** a thawed hold lasts a median 4 ticks in W1 and 3 in W3. It thaws 0.99 and 1.46
  times per held piece-second, with 0.81 (W1) and 0.86 (W3) of push thaws in 1–2 × mass × v_r.
- **No budget:** W3 starts 13.4 holds a tick against 7.4 and holds 0.42 against 0.19, at 1.35 thaws
  per held piece-second. The budget, not only the thaws, caps what is held. DERIVED: 8 new holds a
  tick × 18.8 ticks of mean thawed-hold life (32 / 1.70) ≈ 151 held, against the 136 measured.

## Design facts found wrong

1. **The push test does not measure what DESIGN says it does** (section 3, "Push change").
   DESIGN's case: the sum of |J_now − J_before| over a piece's pairs, under mass × v_r, means
   "applied to the piece free, it would leave it inside the rest test". A sum of magnitudes is not
   an impulse on the piece. When load moves from one contact to another, the two changes cancel on
   the piece and add in the sum. MEASURED: among rested pieces the sum reading fails 0.45 in W3 and
   0.38 in W1; the net reading fails 0.25 and 0.21. Per collider pair and per body pair differ by
   under 0.02.
2. **"Static weight is not a change and thaws nothing"** (section 3). Its distribution among a
   resting piece's contacts changes from tick to tick by more than half of a tick's weight.
   MEASURED: in W3, from 10 to 38 s after the felling, 3.3 bodies fail the rest test on average.
   Yet 0.44 of the rested piece-ticks among rested neighbours show a sum change ≥ mass × v_r, and
   0.8 of all push thaws are 1–2 × mass × v_r. DERIVED: a tick's weight is 2.04 × mass × v_r.
3. **"It multiplies switches only where a piece cycles: along a working tank's path, twice a
   pass"** (risk 6) and "a thaw does not spread unless something moves or a push changes" (Churn).
   Pushes change everywhere, so the cycling is pile-wide.
   - W3, with no tank within 100 m: 9,003 holds and 8,810 thaws in 38 s at the budget, about 7 of
     each a tick.
   - W1: 5.94 holds a tick, the budget binding in 0.60 of ticks.
   - Median held life is 2 to 3 ticks (MEASURED).
4. **"The pile is static about 10 s after the felling"** and "733 pieces take 2.9 s" (section 6
   (i)). The second assumes no thaws. MEASURED in W3:
   - with the budget, 0.17 to 0.21 is held in each 10 s window;
   - without the budget, 0.44 to 0.49 from 10 s on;
   - today's whole-island sleep took this pile static at 38.2 s.
5. **The premise holds; its consequence does not.** DESIGN says the pieces a working tank keeps
   awake are mostly at rest, waiting for the island. MEASURED in W1: 0.82 of the pieces in the
   tanks' islands are rested, as DESIGN supposes. But the push test then fails 0.38 of rested
   pieces, and T5 fails 0.23. Only 0.36 of tank-island pieces meet every term.

Verified true (read in source):

- the rest test is `velocity_rest` or the energy test, under 0.15 m/s and 0.15 rad/s, with no game
  override;
- `TimeToSleep` is 0.5 s, 16 ticks; a pass adds the step to the timer and a fail zeroes it;
- `total_normal_impulse` is the manifold normals × impulses, stored by `store_contact_impulses`;
- `Reach` is the swept shape bounds, grown by dt·|v| and the margin;
- `Loads::pushed` is called from breakage's deposits and blasts and from the thaw's own pushes;
- a thawed piece's timer is zeroed. DESIGN names `wake_on_enable_rigid_body`. It fires on
  `Insert<BodyIslandNode>`, which a new solver index requires, and zeroes a positive timer.

Not a design claim, but every pessimistic figure rests on it: a greatest fixed point floods a
connected pile. One failing piece holds out everything that touches it, transitively, so W1 and W3
read 0.001 and 0.000.

## What the counts cannot tell

- **Feedback.** Nothing froze. A frozen piece cannot rock and does not redistribute its own load, so
  push noise among frozen neighbours may be smaller than counted. A cold contact after a switch may
  add noise (DESIGN risk 2). The hold simulation brackets neither.
- **Whether a looser push test is right.** The net reading thaws less (W3 held 0.22 against 0.19),
  but it still counts only pairs with awake bodies, and it leaves out friction. Nothing here says
  which push a frozen piece must answer.
- **Cost.** No wall-clock timing was taken. The switches a tick that the hold simulation counts are
  unpriced on the host.
- **Game pushes.** No round was fired in any workload, so thaw 3 never fired (MEASURED: 0 game
  pushes). Support changes ended at most 0.025 of holds; no support was struck.
- **Breadth.** One shattering site, one E3 layout, one park-off. W2 is cut to 150 s. Every count
  stops where today's rule sleeps an island, because only awake pieces are counted.
- **The rested awake tank.** It is sampled only in W2, on 625 piece-ticks, and DESIGN's case for
  thaw 2 rests on it. There 0.23 of piece-ticks show a change ≥ mass × v_r and 0.04 ≥ 10 ×.
- **The cool-down** of 16 ticks after a thaw stands in for the timer reset. A thawed piece may take
  longer than that to pass the rest time again.
