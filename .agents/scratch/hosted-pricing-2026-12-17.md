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
