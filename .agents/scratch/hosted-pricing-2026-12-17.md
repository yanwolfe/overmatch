# Hosted pricing of four dispatch and track costs (2026-12-17): the plan

Subject: the game server's CPU cost on the hosted two-core allocation for building destruction
(loose pieces freezing and thawing, the crack check's kernels) and for the track's hold on loose
pieces. Game state only. Every number in the report will be MEASURED (the drive named), DERIVED
(inputs named) or READ (the file named). Written before any run.

## The four questions

1. **destruction-36** (`src/debris/freeze.rs`, `Reach::each`, `Reach::islands`): what the reach's
   dispatch to the compute pool costs against a serial pass, by input size, and what building the
   candidate index costs each tick.
2. **destruction-38** (`freeze`): support before reach (shipped) against reach before support,
   counting the bounds gather, its dispatch and the support work spent on islands the reach rejects.
3. **#444** (`src/construction/fracture/parts.rs`, `parts/kernel.rs`): one batch per worker
   (`par_splat_map(None)`) against one task per set (`par_chunk_map(1)`) at the gravity preload,
   the landing and the holes. `Designs::of` (load time, off the tick) is timed too, since the issue
   asks for a citation at each site.
4. **The held-still pin** (#354; 281 to 326 µs a step locally): `pin_us` per tick with tanks
   driving over rubble, its share of the tick, and every tick more than two ticks (62.5 ms) late.

## Arms: two builds, each a commit on the lane branch

- **`m`, the instrument on shipped code.** Main plus per-tick `detail` brackets (wall unions,
  never added to the tick's leaves): `freeze_us`, `freeze_reach_us` (the freeze's reach: index and
  dispatch), `reach_index_us` (the index build alone), `thaw_us`, `thaw_reach_us` (every reach
  call of the thaw, its cascade waves included), `preload_us`, `landing_us`, `holes_us` (each the
  kernel dispatch alone); work counts for the sizes (`freeze_reach_bodies`, `thaw_reach_calls`,
  `reach_index_leaves`); one log line per `Designs::of` with its sets and wall time. Splits as
  shipped.
- **`a`, every alternative at once,** on `m`: the reach serial for every input; reach before
  support, with the candidates' bounds gathered in their own dispatch first and support evaluated
  only for islands the reach leaves; one task per set at the preload, the landing and
  `Designs::of`; one batch per worker at the holes.

No arm changes a result: the reach's union and tally are the same for any split, both freeze
orders freeze the same islands in the same order, and every kernel set is solved apart and
committed in set order. So every arm steps the same world tick for tick
(`server_drives: true`), and the readings pair ticks across arms. The reader checks that and
refuses a pair whose worlds differ.

The items do not share a bracket: the thaw prices the reach alone, the freeze's reach bracket
prices its dispatch (the index build is subtracted, the same work in both arms), the freeze less
its reach prices the order, and each kernel path has its own bracket.

## Workload, session, rounds

- **Workload:** `scripts/aws/drive/e3-junction-shuttle.json` as tracked: two tanks shuttling
  through their breaches in the hall and the house for 600 s, so both work rubble throughout (the
  pin's "several tanks"; a per-tank figure for more is DERIVED). It rams, lands and settles the
  shipped hall and house, so it also exercises every kernel path.
- **Trajectories:** its three nudges, `[0, 0]`, `[0.001, 0]`, `[0, 0.001]`: one trajectory's gain
  has reversed on the host before.
- **Builds:** `m` and `a`, each by `harness.py build --builder-type c7a.xlarge`.
- **One session:** `--arm m --arm a --arm m2` (`m2` is `m`'s build again, the run-to-run control)
  × three trajectories × one round = nine drives on one c7a.large server and one c7a.large client
  machine. The harness turns the arms' order by one each trajectory.
- **Then** `harness.py teardown` to its region-wide proof.

## Readings

Per drive, over the ticks all its trajectory's drives share: each bracket's mean per tick, the
tick's mean, and the enclosing leaf or phase (`publication_ecs` for the freeze, `physics_step` for
the thaw, `bound_us`, `crumble_us`, `structure_us` for the kernels). For destruction-36, the
reach's mean per call by input size, in bins (bodies of the freeze's one call; bodies and calls of
the thaw's), and the index build's cost per leaf.

## The decision rule

Per trajectory and metric: the effect is `a − (m + m2) / 2`, the run-to-run spread `|m − m2|`.
**A split wins only if its effect has one sign on all three trajectories and its smallest magnitude
exceeds the largest spread of that metric. Otherwise the simpler code stays.**

- **destruction-36**, by input size: where the serial pass wins it is kept below the largest size
  it wins at, as a `Resolution` threshold citing this measurement; if it wins at every size seen,
  the dispatch goes. Where the dispatch does not win past the spread, the serial pass is the simpler
  code and stays. If neither wins anywhere, the shipped code stays and the row closes as measured.
- **destruction-38:** reach before support wins only past the spread on the freeze less its reach;
  otherwise support before reach stays (one pass gathers bounds and support).
- **#444**, per site: the split with the smaller bracket wins past the spread; otherwise the site
  keeps its shipped split, and the citation says the two tie.
- **The pin:** no arms. Reported over all nine drives and per arm.

Each winner lands as the one path with its measurement cited beside the dispatch; losing arms and
the instrument go in the same change. The destruction-36 and destruction-38 rows leave the backlog.

## Limits stated in advance

- A `detail` bracket is wall time. A thread waiting on a parallel scope runs other pool tasks
  meanwhile (`bevy_tasks` 0.20.1, `TaskPool::scope` ticks the global executor), so a dispatch in a
  multi-threaded schedule (the freeze, the landing, the holes) can carry foreign work in its
  bracket. The enclosing leaf, phase and tick are read beside it.
- `m2` controls run-to-run spread on one host pair; host-to-host spread is not measured.
- Two working tanks are what E3 holds; three or more on one pile are not measured.

## AWS

Every command under `env -u CLOUDFLARE_GLOBAL_KEY -u CLOUDFLARE_API_KEY -u CLOUDFLARE_EMAIL`,
profile `overmatch`, one harness command at a time inside the five vCPUs, output masked by sed
before reading. Teardown after the last run and after any failure. Harness output goes to the bay's
`tmp/`.

## Results (2026-12-17, game state only)

**Runs.** Builds: `m` (e42b56aed) on c7i.xlarge after two c7a.xlarge attempts found no capacity,
`a` (6b3386f99) on c7a.xlarge. One session of nine drives on a c7a.large server and a c7a.large
client machine (AMD EPYC 9R14, two CPUs each): **all nine VALID**, and the three arms of each
trajectory stepped the same world on every one of their 19 200 common ticks. The reader's whole
output is `hosted-pricing-2026-12-17/readings.txt`.

Two departures from the plan, both outside what a drive measures. c7a.large had no capacity in the
harness's zone (the first that offers the types) nor the second, so the session ran in the third,
through an operator-side wrapper of the harness that moved the zone and nothing else. This
machine's egress address changed several times and one attempt lost an upload to it, so the
wrapper also retried a failed copy or SSH connect and copied `m`'s archive to `m2` on the machines
instead of uploading it twice, while a watch reopened SSH to each new address. Neither was kept:
both are harness gaps, #448.

Every attempt, failed or not, ended in the harness's teardown with the region-wide proof
`instances 0, volumes 0, network interfaces 0, security groups 0, key pairs 0, live instances, any
tag 0, volumes, any tag 0`, and the closing `harness.py teardown` proved the same.

**Per drive, MEASURED** (tick in ms; the pin in µs a tick and its share of the mean tick):

| trajectory | arm | tick mean | p99 | max | over 31.25 ms | pin mean | share | pin p99 | pin max |
|---|---|---|---|---|---|---|---|---|---|
| t0 | m | 8.67 | 14.39 | 37.71 | 1 | 209 | 2.41 % | 513 | 1549 |
| t0 | a | 8.67 | 14.51 | 38.59 | 1 | 207 | 2.39 % | 511 | 1433 |
| t0 | m2 | 8.61 | 14.34 | 37.98 | 1 | 202 | 2.35 % | 493 | 827 |
| t1 | m | 10.52 | 16.48 | 19.66 | 0 | 270 | 2.57 % | 593 | 1128 |
| t1 | a | 10.37 | 16.21 | 20.41 | 0 | 263 | 2.54 % | 577 | 900 |
| t1 | m2 | 10.38 | 16.25 | 18.63 | 0 | 262 | 2.53 % | 575 | 1085 |
| t2 | m | 14.65 | 20.74 | 25.49 | 0 | 589 | 4.02 % | 1822 | 2714 |
| t2 | a | 14.61 | 20.54 | 26.14 | 0 | 591 | 4.05 % | 1814 | 3413 |
| t2 | m2 | 14.70 | 20.85 | 26.33 | 0 | 601 | 4.09 % | 1839 | 2775 |

No tick in the nine drives ran longer than two ticks (62.5 ms; the longest was 38.6 ms), and none
fell more than two ticks behind its schedule (largest lag 0.0 s).

**Effects, MEASURED**, `a − (m + m2) / 2` per trajectory t0 / t1 / t2 against the spread
`|m − m2|`, µs a tick unless named:

| metric | effect | spread | verdict |
|---|---|---|---|
| freeze less its reach (the order) | −25.4 / −59.1 / −40.5 | 5.0 / 8.5 / 1.2 | reach first wins |
| freeze, whole | −18.0 / −46.5 / −20.2 | 5.4 / 8.9 / 1.6 | a wins |
| freeze's reach less the index (serial) | +7.3 / +12.7 / +20.7 | 0.1 / 0.3 / 0.2 | serial loses overall |
| thaw's reach (serial) | +3.5 / +4.0 / +10.9 | 1.9 / 3.9 / 2.3 | tie |
| index build | +0.1 / −0.2 / −0.4 | 0.3 / 0.1 / 0.2 | tie (same work) |
| preload (one task a set) | −0.90 / −0.66 / −1.46 | 0.10 / 0.02 / 0.07 | one task a set wins |
| landing (one task a set) | +0.01 / −0.02 / −0.06 | 0.01 / 0.03 / 0.02 | tie |
| holes (worker batches) | +0.03 / +0.02 / −0.01 | 0.02 / 0.02 / 0.04 | tie |
| `Designs::of` (one task a set), ms a load | −6.6 / −5.8 / −1.8 | 7.8 / 1.1 / 1.2 | tie |
| tick | +27 / −79 / −60 | 64 / 142 / 41 | tie |

The reach by input size (bodies of one call; serial against the split, µs a call): serial faster by
1.1 to 5.0 in every bin up to 64 bodies on every trajectory with ticks there; a tie from 65 to 128
(the freeze's sign favours the split on all three, by 0.35 to 4.8, the least under the largest
spread, 0.4); the split faster above 128, by 12 to 26 for the freeze and, up to 256 bodies, 5.5 to
9.5 for the thaw; the thaw's 257 to 512 bin tied (t0's effect under the spread). E3's calls are
mostly above 128 bodies (a mean of 130 to 284 movers a freeze call), which is why a serial reach
loses overall. The index build costs 0.28 to 0.33 µs a leaf, 4.8 to 8.2 µs a tick over 15 to 28
candidate islands.

Per kernel run (DERIVED from the same rows over the ticks each path ran): the preload's
127 to 189 runs a drive took 529 to 773 µs a run split worker-sized and 400 to 620 µs one task a
set, 88 to 149 µs (14 to 26 %) less; the holes' 110 to 171 runs, 172 to 198 µs a run either way.
The sets those runs solved began as the shipped constructions' sets at rest (DERIVED locally,
`Kernel::sets` of each pristine state): the hall's 458 chunks in 77 sets, 71 lone chunks and six of
57 to 67; the house's 100 in 32, 28 lone and four of 13 to 20.

**Decisions**, by the rule above with one departure: the landing and `Designs::of` tied, which
the rule leaves on their shipped worker-sized split, and moved to one task a set after review, so
every per-set solve takes one dispatch form.

- **destruction-38:** reach before support wins on all three trajectories, by 25 to 59 µs a tick
  against a spread of at most 8.5. It stays as the one order; the row is deleted.
- **destruction-36:** the reach stays serial up to 128 bodies (`REACH_SERIAL_BODIES`, a
  `Resolution`: serial wins to 64, ties to 128) and splits over the compute pool above, where the
  split wins. The index build stays: 0.06 % of the tick at most. The row is deleted.
- **#444:** the preload goes to one task a set (wins on all three). The landing, the holes and
  `Designs::of` tied; the holes shipped as one task a set already, and the landing and
  `Designs::of` take it by the departure above. Its price is stated once, on `Kernel::sets`. The
  settle on the largest shipped set: the 742-chunk set's design factors in 18.3 to 19.0 ms on the
  host over the nine loads (`Designs::of`'s one-set call, one task on one core), against 20.7 ms
  on the development machine; it sits at the 18.75 ms mean-tick bar. No kernel path in play took
  longer than 2.9 ms in one tick (the preload's largest; holes 2.1 ms).
- **The pin (#354):** 0.20 to 0.60 ms a tick with two tanks working rubble, 2.35 to 4.09 % of the
  mean tick; p99 0.49 to 1.84 ms, max 0.83 to 3.41 ms. Per tank it is 0.10 to 0.30 ms a tick
  (DERIVED: two tanks). The heaviest trajectory (t2, 14.7 ms mean tick) carries the largest share.

The kept code was not run as one arm: its order and its reach split were priced apart, by the
freeze less its reach and by input size. Limits stated in advance stand: one host pair, two tanks.
