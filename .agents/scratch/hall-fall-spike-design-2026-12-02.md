# The hall's fall: what the tick still spends, and what removes it (design, 2026-12-02)

Read-only design by a planner (Fable). Subject: the video game's building-destruction model, game
state only: a building is cells joined by bonds, and a structure solve (a sparse stiffness system
assembled per joint, ordered and factorized) decides which bonds hold. Nothing was built or run.
Tree: main at `2ff3b58ee`. Paths are under `src/construction/` unless rooted; `parts.rs` is
`fracture/parts.rs`, `bound.rs` is `fracture/bound.rs`, `bounded.rs` is `breakage/bounded.rs`.

Labels. MEASURED names its record: "profile" is `hosted-profile-32hz-2026-12-01.md` (spike, hall-1
/ hall-2), "counts" is `solve-reuse-counts-2026-12-01.md` (the fall, 8 ticks, local, the same world
as the hosted spike on every count both record). DERIVED names its inputs. "Asset script" is a
read-only script of mine over `assets/constructions/hall_1/hall_1.construction.ron`: it builds the
intact hall's element graph (113 elements, burial splits ignored) and replays the code's ordering
rule on it. Its figures are DERIVED and describe the intact hall, not the hall at its fall.

## Decision summary

**Answer.** After force-first pricing, the seam split and the block cache, the spike tick is
forecast at 33 to 38 ms against 31.25 ms (DERIVED). It then holds Avian's step (10.6 ms), one
owner's structure solve on one core (12 to 13 ms), the seam's pricing (6 to 9.5 ms) and the rest
(4.3 ms). The structure solve's remainder is the elimination (5.0 to 5.6 ms) and the rebuild of the
factor's pattern on nearly every factorization (1 to 2.5 ms). Both can go with every result
bit-identical, by storing and eliminating the factor by node blocks. Nothing else of size is exact:
the hall's elimination is the dense factorization of its two roof slopes, so a better ordering, a
two-way split and partial re-elimination all have low ceilings.

**Forecast for the spike tick, ms.**

| part | before (MEASURED, profile) | after the three changes (DERIVED) | after lane A (DERIVED) |
|---|---:|---:|---:|
| seam `bound_us`, wall | 17.0 to 17.1 | 6 to 9.5 | 6 to 9.5 |
| `structure_us`, wall | 15.9 to 16.1 | 12.2 to 13.2 | 6.2 to 10.2 |
| Avian's step | 10.6 to 10.7 | same | same |
| the rest (tick less the three rows) | 4.3 to 4.4 | same | same |
| tick | 48.0 to 48.1 | 33 to 38 | 27 to 35 |

Inputs:
- Seam: "What is left of seam pricing" below.
- Block cache: 3.86 to 4.24 ms with a hit at zero (counts), less a hit cost I assume at 0.4 to
  0.9 ms (4,445 blocks a tick at 0.1 to 0.2 µs for the key, the compare and the scatter; not
  measured).
- Lane A: 1 to 2.5 ms of pattern rebuild and 2 to 3.5 ms of elimination (candidate A).

The budget sits inside the last range: lane A may not be enough alone.

**Build, in order.**
1. Let the block cache land (it and lane A rewrite the same scatter in `parts.rs`).
2. Re-price on the host, one run profiled (the measurements below).
3. **Lane A, exact: the factor by node blocks** (`parts.rs` only). Forecast 3 to 6 ms off the spike
   tick.
4. Re-price. If the spike is still over budget: candidate B (exact, at most 0.7 to 1 ms), then the
   counts decide candidate E (rounding path). Past that, only the owner's list moves it.

**Measure first.**
- The host's price of the three changes at the spike: `bound_us` wall and CPU, `structure_us`, the
  tick.
- From the profiled run: how `FactorPattern::refactor`'s callee time splits between the pattern
  rebuild (set operations, allocation) and everything else. This sets the pattern half of lane A.
- Lane A's own gate, before the rest of the lane: the block elimination against today's loop on
  the hall's at-rest graph under the `perf` profile. Under 1.3 times faster, stop and report.

**Decided against** (reasons with each candidate): another ordering (G), finding a mechanism
before the elimination, a kept ordering with partial re-elimination (D), symmetric elimination
(F), preload kernel reuse now. Low-rank updates (E) and the two-way split (B) wait on counts.

## Facts verified in the code

**The factorization** (`parts.rs`).
- `FactorPattern::prepare` (521-599) runs on every factorization. It first builds one ordered set
  per node from the edges (522-531) only to compare with the kept pattern (533). On a difference
  it clones the sets, picks the live node of least degree, ties to the least index, by scanning
  every live node (546), joins that node's neighbours pairwise (548-556), then allocates three
  vectors per scalar column (575-586) and a per-row list of earlier columns, `prior` (587-592).
  Unknowns are six scalar columns per free node.
- `FactorPattern::refactor` (607-741) zeroes every column (619-622), assembles every edge by
  probing each free end with six unit wrenches (637-681; a vector allocated per edge at 644-648,
  an `Edge` clone per slipping edge at 640-643), and eliminates every column left-looking
  (685-732): two indexed loads and two indexed stores per inner step, four counted operations
  (694-702). Nothing records which coefficients changed, so nothing is kept between two calls.
- Both triangles are stored and computed (`values`, `upper`), because a slipping joint's friction
  term is not symmetric (`Factor` doc, 419-424). On a symmetric stiffness the two still differ at
  rounding level: `l_ik * u_kj` and `l_jk * u_ki` round differently (699-700).
- A pivot at or below `MECHANISM` (1e-9) of its elastic diagonal is a mechanism (709). Its
  coordinate is held and the elimination runs to the end, so one failed pass finds every mechanism
  (711-721). `Assessment::refactor` then parts the joints, refreshes the graph and factorizes
  again in the same call (1115-1153).
- Each successful `Assessment::refactor` also solves the gravity column and bumps `revision`
  (1156-1162), though only the last factor's field of a stage is read (`Gravity::get`, 896).

**How often** (`parts.rs`, `breakage.rs`).
- A part is the standing chunks of one element that intact bonds inside it join (`Graph::of`,
  133-146). Parts are numbered in standing-member order (150-167), so a crack inside an element or
  a chunk leaving renumbers them.
- `Assessment::advance` (1280-1330) rebuilds graph and factor when topology changed (1296-1304).
  Any failure sets `topology_changed` (1325), so a structure in collapse rebuilds every tick.
  `settle_contacts` (1356-1383) solves, judges every push-only face, and after any opening or slip
  refreshes the graph and factorizes again (1378-1379), until no face changes.
- `holes` (1464-1523) builds one chunk-scale `Kernel` per part beside removed chunks, in parallel.
  The seam's `standing` (`bounded.rs` 357-368) calls `Gravity::get`, which on a new revision
  rebuilds the kernel of every part whose chunks or joints changed, in parallel (`parts.rs` 925).
  `Assessment::landing` (1391-1456) starts from an empty assessment for each landing pass.
- One owner is one task (`breakage.rs` 1632-1635, `evaluate_owner` 1430). The stage runs in
  `FixedPostUpdate` after the physics step (`breakage.rs` 3209-3221).

**The seam as landed** (`bound.rs`, `bounded.rs`).
- Per push: the shear-out is walked and summed in full; each side is walked in full (`walk`,
  373-411), its plug sorted (426), and its force sum stops once past the least so far (`holding`,
  494-496). Depth and work are computed once, for the winner (`price`, 527-564).
- Units are (block, push), claimed one index at a time from one cursor from 11 units up (`claimed`,
  420-458). Each owner's prefix (preload, block finding) and the gather stay serial per owner
  (`Prefix::run` 541-548, `gather` 517-523).

**Build and replay.**
- No `target-cpu` is set anywhere in the tree (`.cargo/config.toml`, `scripts/aws/`): the server
  is baseline x86-64, two doubles to a vector.
- `scripts/aws/drive_price.py::read_session` (519-544) refuses to pair two arms whose worlds
  differ on `WORLD_FIELDS` (384).
- `src/bitprobe.rs` holds no construction. Replicas apply the record (`derive_from_record`,
  `breakage.rs` 3232) and never solve.

## Counts at the fall

| what | per tick | source |
|---|---:|---|
| part-law factorization attempts, every owner, structure stage | 6.25 | MEASURED 50 in 8 ticks (counts) |
| of which a new owner's first | 2.75 | MEASURED: 30 rebuilds, 8 with a previous factor (counts) |
| of which the hall's | 3.5 | DERIVED: 28 of 8 ticks, taking the 22 first assessments as near empty |
| the hall's: rebuild, retries, settle rounds | 1, 0.4, 2.1 | DERIVED: 8, 3 failures, 17 |
| operations per hall factorization | 5.1 to 5.9 M | DERIVED: 15.25 M over 3 failed; 164.9 M over 28 |
| elimination time per hall factorization | 1.4 to 1.6 ms | DERIVED: 5.0 to 5.6 ms over 3.5 |
| pattern rebuilds | 5.9 | MEASURED 47 in 8 |
| holes kernels | 6.6 | MEASURED 53 in 8 |
| preload recomputes; kernels built; free parts read | 1; 33; 118 | MEASURED 8; 262; 943 in 8 |
| landing part-law attempts (no stiffness block in any) | 23 | MEASURED 186 in 8 |

Cross-check: 2.1 settle rounds and one first solve are 3.1 solves, 6.2 load columns, against 6.8
recorded for every owner (MEASURED, profile).

Within one tick nothing is rebuilt twice for the same state: no rebuild at the fall equals the
last (counts). What repeats is the whole assembly (the cache takes it), the whole elimination and
the pattern rebuild on each of the 2.5 factorizations after the first, each for a change in a few
push-only faces.

## Where the hall's operations come from (asset script, DERIVED)

- The intact hall has 113 elements, 778 element pairs in contact and 1,513 joints between
  elements. 544 of the pairs are a roof board on a rafter: each of the 32 boards runs the hall's
  length (16.6 m by 0.4 m) across all 17 rafters of its slope.
- Under the code's ordering the intact factor costs 2.69 M inner steps (10.8 M counted
  operations, 51,297 entries a triangle, largest front 29 nodes). The hall's factorizations at the
  fall are about half that. The shipped house costs 0.35 M operations (MEASURED,
  `.agents/docs/design/construction-destruction.md`).
- Eliminating boards is 43 % of that work and rafters 45 %; the walls, gables, ridges and plates
  are 12 %. Without the boards the graph costs 0.135 M steps, 5 %.
- Each slope is a complete board-by-rafter coupling: 33 nodes, 198 unknowns. Two dense blocks of
  that size cost 2.59 M steps (`n^3 / 6` each). The factor is at the dense bound.
- Minimum fill gives 2.70 M steps. Slopes first, then the rest, gives 3.37 M.
- The elimination tree's critical path holds 65 % of the work.
- Recomputing the columns above one changed pair redoes 52 % of the work for a board-on-rafter
  pair, about 40 % for a wall pair, 19 to 27 % at a ridge.
- A rank-one update of both triangles from one joint walks 8,600 to 24,600 entries. Six of them, a
  joint's rank, cost 2.5 to 5.5 % of a full factorization.

## Candidates

Each candidate is in one class. The standing bans hold for A to G: none makes a bond or contact
stop answering, tunes a number to an outcome, limits a size or count, names a building or body
type, or adds damping, decay, a threshold or a grace period.

| brief item | candidates |
|---|---|
| 1 elimination | A (kernel), D, E, F, G |
| 2 ordering rebuild | A (pattern), G |
| 3 failed factorizations | D, and "A mechanism before the elimination" |
| 4 rebuilds per tick | "Counts at the fall"; C; owner's list 2 |
| 5 the single core | B; owner's list 1 |
| 6 seam | "What is left of seam pricing"; owner's list 5 |
| 7 missed before | A (pattern), the roof finding, C, owner's list 3 |

### Exact: every result bit-identical

**A. The factor by node blocks. Recommended.**
- Mechanism, pattern half. The pattern is kept by node block in flat buffers reused from build to
  build: the order, each block's front, and for each block in a front where its rows sit in the
  later block's column. The order comes from the same rule on sorted index lists. Equality with
  the kept pattern is tested on the edges' free pairs and the fixed flags, with no set built.
  Today's per-column row lists and `prior` (51,297 entries each on the intact hall, 36 times the
  block-level count) go.
- Mechanism, elimination half. A block's six columns are one contiguous panel per triangle. The
  elimination subtracts each earlier pivot column, in ascending order, over runs of six contiguous
  rows, with no index load, bounds check or scatter array.
- Why it is exact:
  - the order rule is unchanged, and its key (degree, index) has no ties, so order, fronts and row
    lists are the same;
  - each stored entry takes the same subtractions in the same sequence, each one multiply then one
    subtract; the entries one pivot column updates are independent, so six at a time changes none;
  - the source writes `a - b * c` and never `mul_add`. Rust does not fuse it (premise; the std
    documentation's `mul_add` example relies on it). Evidence: the Mac, which has a native fused
    instruction, and the x86-64 host step the same hall world on every count both record
    (MEASURED, counts);
  - the pivot test, the hold, the triangular solves and `Factor::mode` keep their order, and `ops`
    stays the same loop count, so recorder rows stay equal.
- Saving, pattern half: 1 to 2.5 ms a tick (DERIVED). Inputs: per intact-hall build, 3,026 set
  inserts to compare, 13,020 set operations to join neighbours, about 2,700 vector allocations
  and 2.4 MB of fresh writes (asset script and the code), at an assumed 20 to 40 ns a set
  operation or allocation, scaled to the fall and 3.1 hall builds a tick. Upper bound 3.3 ms:
  `refactor`'s sampled callee time, 3.3 to 3.65 ms (profile), less the per-edge allocations.
- Saving, elimination half: 2 to 3.5 ms a tick of 5.0 to 5.6 (DERIVED). Input: an assumed 1.8 to
  2.5 times on the inner loop, from an instruction count (today about 1.0 ns an inner step on the
  host; runs of six vectorize two wide). Not measured. Under 1.3 times means the loop was not the
  cost; over 4 times is not believable at two doubles a vector.
- Elsewhere (DERIVED, the spike's proportions assumed): 0.5 to 0.9 ms of the hall's awake-window
  structure solve (2.3 ms), 0.3 to 0.6 ms of the junction's (1.6 ms).
- Size: `parts.rs`, 300 to 400 changed lines (`Column`, `Factor`, `FactorPattern`, the scatter,
  the elimination, `solve`, `mode`, `entries`). `parts/kernel.rs` calls the same interface and
  does not change. Two commits: pattern, then elimination.
- Proof:
  - once, in the report: old against new by bits, both triangles and the solved fields, on the
    shipped house and hall, intact and worn, with slipping joints and with a mechanism (the failed
    pass, `mode`, `carriers`); harness deleted;
  - both local drives: every non-timing field of every recorder row equal to base, `factor_ops`,
    `factor_failed_ops` and `factor_ordering_builds` included;
  - mutants seen red in the first: pivot columns applied in descending order inside a block; one
    run's multiply written as `mul_add`;
  - host: `factor_ops` at the spike unchanged, `structure_us` down.
- Risks: the elimination speedup is an assumption, hence the gate. The ratchet rows on `parts.rs`
  (destruction-02, 47, 49) are logged and left: the lane promises no behaviour change.

**B. A two-way split of one owner's elimination. Wait for A's price.**
- What is independent inside one owner's solve: the per-joint blocks (the cache removes that
  work); subtrees of the elimination tree; the factor's free components (the standing hall is
  one); the kernels of different parts (already parallel in `holes` and the preload).
- Mechanism: two subtrees as two tasks, then the columns above them; results by bits on any pool
  size, since a column reads only finished columns below it.
- Saving: at most 35 % of the elimination (critical path, intact hall, asset script). After A that
  is at most 0.7 to 1 ms a tick before dispatch; expectation 0.3 to 0.7 ms. Unknown at the fall:
  needs the tree's shape there.
- Size: `parts.rs`, about 150 lines. Proof: A's, plus equality on pools of 1, 2 and 4.

**C. Small, not lanes.** The gravity column solved once after a stage's last factor instead of
after each: 0.1 ms a tick (DERIVED: 2.5 solves of about 0.2 M operations). Preload kernel reuse:
0.12 to 0.13 ms beyond the cache, in a parallel stage (counts).

### Same law, different rounding path

Shared by D to G.
- Proof in place of bit equality:
  - a bound: on the shipped house and hall through a recorded collapse, each factor's relative
    equation residual and its field's relative difference from a fresh factor of the same matrix
    stay under 1e-11, two decades under `IDLE` and `MECHANISM` (1e-9, set at 400 times the
    2.5e-12 MEASURED for a fresh factor, `parts.rs` 42-52);
  - class invariants the existing tests state (equilibrium of the solved field, no pivot passed
    below the mechanism test);
  - an expectation: in the house-and-hall drive the hall comes down. Four hosted worlds of the
    same drive script, across three builds, lost 186, 293, 304 and 315 of its 1,007 chunks
    (MEASURED, `hz32-hosted-reprice-2026-12-01.md`). A hall left standing, or all of it down in a tick,
    points at a wrong law.
- Who relies on bit-stable replays:
  - players and clients: no one. The path stays one fixed sequence of operations, so a rerun of
    one build repeats, and replicas apply the record;
  - the pricing harness: its pairing refuses two arms whose worlds differ, so such a lane is
    priced on unit costs (ns per factor operation, `structure_us` per factorization), never tick
    against tick;
  - later exact lanes: they compare against the new world;
  - local counts standing in for hosted ones: kept only while the new path is the same IEEE
    sequence on both targets (no fused multiply-add, no sum whose order follows vector width);
  - `bitprobe`: unaffected.
- One hosted drive in 24 already stepped another world from one archive, and its hall lost 304
  chunks, not 186 (MEASURED, the reprice; cause not chased).

**D. One ordering per tick, with partial re-elimination.** Settle rounds and retries keep the
tick's first order and pattern (the nodes are the same, joints only leave, a new gauge is a held
node) and recompute only the columns above the changed nodes. This is also the only way a retry
can reuse a failed pass.
- Saving: a round that changes one place still redoes 40 to 52 % (asset script), several places
  more. After A: under 0.5 ms a tick expected, 1.3 ms at most. The pattern rebuilds it would skip
  cost nothing once A lands.
- Size: `parts.rs`, about 200 lines. Decision: no.

**E. Low-rank update of the factor within a tick.** An opened joint is a rank-6 change (rank 3
plus a non-symmetric term if it slipped), applied along its path in the elimination tree to both
triangles; the factor is fresh at each tick's rebuild.
- Saving: a joint costs 2.5 to 5.5 % of a factorization (asset script), so a round changing fewer
  than 18 to 40 joints is cheaper updated. If rounds change a few joints: about 70 % of the 2.5
  later factorizations' elimination, 1 to 1.5 ms a tick after A. Unknown: needs joints changed per
  settle round.
- In-repo evidence, chunk scale, symmetric only (`.agents/scratch/bestofboth/bob-factor.md`,
  MEASURED): an update cost 2.2 M operations against 33 M fresh on the house; the residual went
  from 2.5e-12 to 1.9e-10 over 200 updates on the house and to 3.3e-8 over 95 on the tree. So
  never across ticks. The non-symmetric update is not covered there.
- Size: `parts.rs`, 300 to 450 lines, and tests. The largest risk of any candidate. Decision:
  after A and only on the count.

**F. One triangle where nothing slips.** With no slipping joint the stiffness is symmetric and one
triangle gives the other. Saving: up to 45 % of those factorizations' elimination. Unknown: needs
slipping joints per factorization at the fall. Size about 150 lines. Decision: no, pending that
count; under 1.4 ms a tick after A.

**G. Another ordering.** Decision: no.
- Quality: minimum degree is at the dense bound on the hall; minimum fill is equal; a dissection
  by slope is 25 % worse (asset script).
- An ordering computed once for the intact structure is a valid order for every subgraph, and its
  filled pattern is a superset of theirs (fill is monotone in the edges under a fixed order). Two
  facts spoil it. Part numbers are not stable, so the order would have to live on chunks and the
  pattern would still be rebuilt when a part splits. And a kept superset pattern does the intact
  structure's work, 10.8 M operations a factorization against 5.1 to 5.9 M at the fall.
- Saving after A: the order search alone, at most 0.35 ms a tick, for a changed rounding path in
  every solve of every building.

### Changes what a player can perceive: the owner's decisions, not recommended

Ranked by tick ms saved per unit of visible change (all DERIVED; savings are after the three
changes, and smaller after A).

1. **The structure stage one tick behind the physics step, so both run at once.** Saves 3 to 6 ms
   (ideal packing of the two stages' CPU on two cores: 7 to 12). Visible: every crack and
   departure 31 ms later, uniformly. A large build.
2. **An operation budget for one owner's stage, the remaining settle rounds carried to the next
   tick.** Saves whatever is over budget. Visible: in the worst ticks only that building's
   collapse runs a round or more late; today the whole world falls 166 to 183 ms behind the wall
   clock there (MEASURED, the reprice). It is a count limit that changes behaviour.
3. **The hall's roof boards baked as wider panels** (asset data, a bake parameter). Two boards a
   panel: 61 % of the elimination work; four: 23 % (asset script, intact). Saves 2 to 4 ms.
   Visible: the roof sheathing parts in 0.8 m or 1.6 m strips, not 0.4 m boards.
4. **One settle round a tick.** Saves 2 to 5.5 ms. Visible: faces open and slips start a tick
   later per round, and bonds are judged on a contact set that has not settled, so the collapse
   differs in outcome as well as pace.
5. **Fewer pushes or sides priced per block in the seam** (merged within an angle). Saving
   unknown: needs pushes per block and sides per push. Visible: a block can give a different way.

**A mechanism before the elimination** belongs here and is not proposed. A graph test (a group
held to the rest only through slipping faces) is necessary but not sufficient: the normal
stiffness of two slipping faces that are not parallel can hold the group, and the pivot test then
keeps it. The test would part rests the law keeps. A sufficient form needs a tolerance on
"parallel", a new threshold. Failed passes are 9 % of the stage's operations (counts); A halves
their cost.

## What is left of seam pricing (DERIVED until the host re-prices it)

| piece, CPU ms a tick | spike (profile) | after force-first |
|---|---:|---:|
| `parting`, whole | 14.9 to 16.4 | 7.9 to 10.9 |
| force and work sums over plug boundaries | 8.3 to 9.0 | 4.0 to 5.0 |
| depth fold | 2.5 to 2.9 | 0.5 |
| plug walks | 2.9 to 3.3 | same |
| sort and mark clearing | 0.5 to 2.0 | same |
| the rest of `bound_contacts` (gather, preload, blocks) | 1.6 to 2.3 | same |
| `bound_us` CPU outside the sampled function | 1.5 to 2.4 | same |

Inputs: the profile's inclusive shares of 53.7 and 54.4 CPU ms; force-first's counts on its test
fixture (boundary terms down 32 %, depth folds and work sums down 81 %, every way still walked:
`seam-force-first-report.md`), with work taken as 25 to 40 % of the old per-face cost. Wall:
the units at 1.6 to 1.9 CPUs, the rest serial, 0.3 to 0.5 ms of dispatch: 6 to 9.5 ms.

Nothing exact of size is left here. Each side's walk has its own slide and so its own plug; the
sort fixes the order the force is summed in. If the re-price shows the stage under 1.75 CPUs, the
serial prefix is the reason, and preload kernel reuse (C) is its exact lever.

## Counts and hosted samples still missing

1. The host's price of the three changes at the spike (the forecast's largest uncertainty is the
   seam's wall).
2. `refactor`'s callee split at the spike: set operations and allocation against the rest.
3. The block elimination's speedup on x86-64 and on the Mac (lane A's gate).
4. The block cache's cost per hit.
5. Per part-level factorization at the fall: owner, cause (rebuild, retry, settle round), free
   nodes, unknowns, entries, operations. It settles the 3.5 a tick and the new owners' share.
6. Joints changed between one owner's consecutive factorizations in a tick (decides E), and
   slipping joints per factorization (decides F).
7. The elimination tree's critical path at the fall (decides B).
8. `evaluate_owner` outside `refactor`, 1.3 to 2.5 ms a tick (profile, 5 to 10 samples): its split
   over `Graph::of`, the loads, the triangular solves, the verdicts, `holes` and `loose_groups`.
   After A it is 15 to 30 % of the stage.
9. Plug cells walked per unit.

Items 5 to 7 are one temporary counting lane, as the reuse counts were; run it only if the spike
is over budget after A.

## Claims checked and found wrong or incomplete

- Profile, candidate 2: "A factorization that finds a mechanism is thrown away, and the next tick
  solves again." The retry is in the same call (`parts.rs` 1115-1153). The next tick factorizes
  once more because `topology_changed` is set (1325).
- Profile, section 3: `refactor` "spends its time between assembling the stiffness ... and
  eliminating it". The two sampled line ranges are 16.3 to 18.4 % of its 25.0 to 27.3 %; another
  6.1 to 6.7 % is in callees, which the profile does not name.
- Counts, "Also seen": "the hall's part law factors 50 times in 8 ticks". The 50 are every
  owner's. The same table shows 22 of the 30 rebuilds had no previous factor: new owners' first.
  The hall's are about 28.
- Counts and the earlier design call `refactor`'s callee time "the ordering build". The order
  search is its small part; the per-column row lists, `prior`, their allocation, and a vector
  allocated per edge in the assembly are in it too.
- `FactorPattern`'s doc comment (`parts.rs` 474-475): "Contact settling reuses it". At the fall 47
  of 50 attempts built a new pattern (MEASURED, counts); at most 3 of the 20 settle rounds and
  retries reused one (DERIVED).
- The earlier design's amended forecast, 34 to 41 ms after its lanes, predates the counts; with
  the block cache's counted 3.9 to 4.2 ms this document derives 33 to 38.
- Checked and right: the same-call retry and the per-tick rebuild in the earlier design's facts;
  the per-owner task; the assembly by probing; one free component for the hall (asset script:
  the intact element graph is connected).

## Sources

- T. A. Davis, W. W. Hager, "Modifying a sparse Cholesky factorization", SIAM J. Matrix Anal.
  Appl. 20(3), 1999, 606-627: an update or downdate in time proportional to the entries that
  change, along one path of the elimination tree.
  https://people.engr.tamu.edu/davis/publications_files/Modifying_a_Sparse_Cholesky_Factorization.pdf
- J. W. H. Liu, "The role of elimination trees in sparse factorization", SIAM J. Matrix Anal.
  Appl. 11(1), 1990, 134-172: a column depends only on its descendants; disjoint subtrees are
  independent.
- D. J. Rose, R. E. Tarjan, G. S. Lueker, "Algorithmic aspects of vertex elimination on graphs",
  SIAM J. Comput. 5(2), 1976: fill under a fixed order is monotone in the edges (cited from
  memory, not fetched).
- J. M. Bennett, "Triangular factors of modified matrices", Numer. Math. 7, 1965: the rank-one
  update of an LU factor (cited from memory, not fetched).
- Rust standard library, `f64::mul_add`: fused only where asked for.
  https://doc.rust-lang.org/std/primitive.f64.html

---

# After the second mind's review (decided; these override the text above)

Verdict: build lane A with changes, after a profiled hosted re-price of the block cache. Paths are
`src/construction/fracture/parts.rs` symbols.

**Exactness holds only under conditions a builder's brief must carry.** `FactorPattern::prepare`
already stores whole six-row blocks, so the block form adds no entry but the diagonal block's
unused triangle; `FactorPattern::refactor` applies `prior[j]` in ascending order, and a held
column's later updates are `x − 0.0 × 0.0`, bit-neutral. The conditions:
- Divide per entry (`lower[i] / pivot`), never by a reciprocal.
- Rows ascend by elimination position; `Factor::solve` and `Factor::mode` keep one sequential
  accumulator.
- Assembly adds edge by edge onto `+0.0`, with no per-pair pre-sum.
- A held column is zeroed in both triangles before a later column reads it; `ops` counts as today.
- Pattern equality is on the deduplicated pair set, or `factor_ordering_builds` moves.
- Cached blocks scatter as 6×6 runs: `slot` binary-searches per value, and a cache hit still pays
  it today (the forecast's 0.1 to 0.2 µs a hit is too low until this is measured).
- The 1.3× stop governs the elimination commit only.
- Proof: every factorization of both local drives compared by bits (triangles, mechanisms, `mode`,
  solved fields), preload kernels included (recorder rows never see them). Failed passes counted
  by class (a pivot failing mid-block, two nodes held, a slip present), with a fixture for any
  empty class. Mutants: an unzeroed hold, a reciprocal pivot, dot-then-subtract.

**Saving (DERIVED).** The elimination's 5.0 to 5.6 ms is 19 to 22 samples a run (profile), so
±1.6 ms; it saves 1.2 to 1.3 ms at 1.3× and 2.2 to 3.4 ms at 1.8 to 2.5×. The pattern rebuild's
1 to 2.5 ms holds as a count; its 3.3 ms ceiling is the callee pool the counts report also gives
the cache. At 1.3× the lane saves 2.2 to 3.8 ms, or 1.2 to 1.3 ms if that callee time is
`Edge::resultant`'s, and then it is not worth 300 to 400 lines.

**Measure before building.** In the profiled re-price: `refactor`'s callee split and the cache's
cost per hit. The lane's gate runs on a fall-state graph (the at-rest hall is the block form's
best case).

**Rejected candidates all hold** (DERIVED, a read-only replay of the ordering rule on the asset):
2,690,779 steps as the design has it; 300 perturbed orders reach 2.61 M at best, so the cost is the
structure's (16 boards across 17 rafters per slope, slopes tied by rafter pairs), not the ordering
rule's. An exact prefix reuse saves 7 % for a removed board-rafter pair. Candidate E is dropped:
the repo's tree measurement reaches 3.3e-8 after 95 updates, past the design's 1e-11 bound.

**Missed.** The forecast is an 8-tick mean; six ticks hold the seam near 20 ms against 17. Avian's
10.6 ms and the 4.3 ms rest are unexamined. The owner's item 1 (the structure stage beside the
physics step) is a uniform one-tick delay and the only item that uses the idle core: it gets its
own paper design.
