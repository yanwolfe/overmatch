# Structure solve factor by node blocks: lane A report

Subject: the game server's structure solve (game state only), lane A of
`hall-fall-spike-design-2026-12-02.md`. Code: `src/construction/fracture/parts.rs`.
All numbers are from this Mac (Apple silicon, aarch64), 2026-12-02.

## Parts and gates

| part | commit | what | gate |
|---|---|---|---|
| 1 | `ba32359e7` | The pattern is kept by node block in flat buffers reused from build to build: the order, each block's front (`Fronts`, a CSR), and each block's earlier blocks with its place in their fronts (`prior`). The per-coordinate `Column` row lists and the `BTreeSet` graph are gone. Equality reads the free node pairs deduplicated. | green |
| 2 | `5e12b1d12` | A cached edge stiffness scatters as six-by-six runs: one front search per pair of free ends instead of one `slot` search per value. | green |
| 3 | `1bd63fe5c` | The elimination runs by node block, left-looking, in place over runs of contiguous rows, with no scatter array or row index. | green, and the 1.3× gate passed (below) |
| review, code | `85eaa233f` | `Factor::new` returns `main`'s shape with a boxed `Err`. The minimum-degree join edits each neighbour list in place, `prior` fills by advancing `prior_ends` from starts to ends, and no scratch list remains. `refactor`'s triangles keep their names. `through` compares the fronts and one bits vector. | green |
| review, comments | this report's commit | The bit-identity rule is stated once, on `FactorPattern::eliminate`. The layout has one owner. Redundant comments are cut. | green |

Every commit passed the same gates:
- `cargo fmt --all --check`;
- CI clippy (`--workspace --all-targets --features dev_ui,bitprobe -D warnings`);
- `check --no-default-features --bin overmatch-server`;
- the targeted tests (`construction debris cost tests::doc_citations tests::flow_boundary`), 369 passed.

`Factor::new` returns `Result<Factor, Box<(Factor, Vec<Mechanism>)>>`. The box is there because `Factor` grew from 56 to 128 bytes, past clippy's `result_large_err` bound; failure is the rare path. `parts/kernel.rs` changes 3 lines: the failed pair is unboxed. `parts/tests.rs` changes 3 lines for the box and rewrites `through`'s `FactorBits`.

The kept test `a_kept_stiffness_answers_only_its_whole_argument` compares factors through `through`. `through` reads the same pattern and bits as before, now as the factor's `Fronts` and one vector of `lower`'s bits then `upper`'s. No expected value changed.

## The 1.3× gate: elimination speedup

**Graphs.** Three fall-state graphs, dumped from the hall drive (`house-and-hall`) during the fall:

| graph | unknowns | stored entries | scalar operations |
|---|---|---|---|
| `fall-00000` | 720 | 37,692 | 6,417,852 |
| `fall-00007` | 732 | 37,914 | 6,272,338 |
| `fall-00014` | 720 | 35,460 | 5,736,516 |

The dump took every 7th assembled factorization of n ≥ 300 with 4.5 to 6.5 M operations. These are the hall's large fall-state factorizations, not the at-rest graph.

**Method.** The `perf` profile, 200 reps per graph. Each rep ran three eliminations in rotating order:
- main's column loop, verbatim;
- the column loop over the block layout (parts 1 and 2);
- the block elimination (part 3).

Each bench asserted equal bits in both triangles, equal operations and equal mechanisms.

| graph | main ms (median/min) | parts 1–2 loop ms | block ms (median/min) | block ÷ main, median (min) |
|---|---|---|---|---|
| `fall-00000` | 1.188 / 1.136 | 3.499 | 0.576 / 0.560 | **2.06×** (2.03×) |
| `fall-00007` | 1.161 / 1.116 | 3.647 | 0.567 / 0.555 | **2.05×** (2.01×) |
| `fall-00014` | 1.068 / 1.020 | 3.117 | 0.509 / 0.499 | **2.10×** (2.04×) |

MEASURED: 2.05 to 2.10 times, which is 0.185 ns per counted operation against 0.090. The gate passes, inside the design's forecast of 1.8 to 2.5 times. The x86-64 host was not measured.

**Drive timings are not evidence.** The drives ran the `dev` profile on a machine loaded by other sessions: load average about 8 with no compile running. Whole-tick means of the same build varied 1.1 to 1.4 times between runs: junction 14.7 and 17.0 ms on main, 19.3 and 27.7 ms on the lane.

One observation survives the noise only loosely. In the hall, the structure stage's CPU mean over factoring ticks went from 5.35 and 5.38 ms (main) to 2.75 ms (lane), and its worst tick from 45 to 14.7 ms. The `perf` and hosted tick cost is unmeasured.

## Bit proof

**Harness.** A proof module ran beside the new code, never committed (`proof/shadow.rs` and `proof/hooks.diff` in the kept directory). It holds main's `FactorPattern::prepare`, `refactor` and elimination, and main's `Factor::solve` and `mode`, verbatim. It shadows every factorization, in every caller, preload kernels and `Factor::new` included. For each one it compares:
- the outcome (mechanisms);
- `ops`;
- whether the pattern was rebuilt;
- the map;
- the order;
- every column's row list;
- the bits of both triangles;
- `entries`.

Every `solve` and `mode` result is also compared by bits.

MEASURED. The counts are each process's last counter line, printed at most once a second, so a run's final second may be missing from them:

| run | code | factorizations | failed passes | solves | modes | differences |
|---|---|---|---|---|---|---|
| hall drive (`house-and-hall`) | `1bd63fe5c` | 18,525 | 25 | 9,830 | 0 | 0 |
| hall drive | final tip | 18,523 | 25 | 9,830 | 0 | 0 |
| junction drive (`junction-and-house-rubble`, a house collapse) | `1bd63fe5c` | 67,883 | 27 | 15,358 | 0 | 0 |
| junction drive | final tip | 68,326 | 27 | 15,371 | 0 | 0 |
| targeted tests (364) | `1bd63fe5c` | all | all | all | 4 | 0 |
| targeted tests (364) | final tip | 35,117 | 762 | 13,065 | 4 | 0 |

"Final tip" is `85eaa233f`'s code. The comments commit after it leaves the code unchanged.

**Test counts.** The proof runs filter on `construction debris cost`: 364 tests. The gates add `tests::doc_citations` and `tests::flow_boundary`, five more, for 369.

**Recorder counts.** The recorder counts 12,199 hall attempts against the shadow's 18,525. The recorder sees only factorizations inside a recorder scope. Inside one, every `refactor` counts an attempt (`FactorAttempts`), `Factor::new`'s included. The rest ran outside any scope, among them the design kernels each assessment builds once.

**Drives against main.** These comparisons were run at `1bd63fe5c`. Every non-timing leaf of every tick row matches main's, and the factor work counts match on every tick (MEASURED):

| run | ticks | differing |
|---|---|---|
| main hall, run 1 against run 2 | 1,895 | 0 |
| lane hall against main | 1,895 | 0 |
| proof hall against main | 1,895 | 0 |
| main junction, run 1 against run 2 | 1,753 | 0 |
| proof junction against main | 1,675 | 0 |
| lane junction, run 2, against main | 1,426 | 0 |

The first lane junction run differed in 19 of its first 66 ticks. The difference was in collider and broad-phase counts: tick 1 added 11 colliders, not 22, and one tank's belt sampled alone for three ticks. That is a client joining a tick late, before any wall is touched. Its factor counts matched on all 1,738 ticks, and the second run matched main on every leaf.

## Failed-pass classes

MEASURED, the same counts at `1bd63fe5c` and at the final tip:

| class | hall | junction | fixture |
|---|---|---|---|
| a pivot fails mid-block (a later column of its own block reads the hold) | 25 | 27 | `factor_counts_include_failure_and_distinguish_reused_ordering` |
| a hold after a block's first column | 24 | 25 | the same |
| two nodes held | 4 | 3 | `one_factorization_parts_every_independent_mechanism` |
| a slip present | 25 | 27 | `a_friction_lowered_diagonal_still_finds_the_mechanism` |
| `mode` read (a mechanism with no slip, `Mechanism::carriers`) | 0 | 0 | 4 calls in the targeted tests |

Holds by in-block position, hall and junction together:

| position | 0 | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|---|
| holds | 39 | 27 | 57 | 1 | 27 | 31 |

The drives leave one class empty: `mode`. The existing tests reach it 4 times, all bit-equal, so no fixture was added. All four reads are a first mechanism's: no earlier hold precedes the queried column.

## Mutants

Each mutant was applied to the proof-patched tree at `1bd63fe5c`, run through the targeted tests single-threaded with the proof's differences printed rather than raised, then reverted. MEASURED:

| mutant | targeted tests | proof |
|---|---|---|
| unzeroed hold (a held column keeps its entries in both triangles) | all pass | 1,558 column differences; outcomes, `ops`, solves and modes equal |
| reciprocal pivot (`*= 1.0 / pivot`) | `a_kept_stiffness_answers_only_its_whole_argument` fails on `eliminate`'s finite-pivot assert | every factorization differs |
| dot-then-subtract (`solve`'s back pass sums each row, then subtracts once) | all pass | 5,070 solve differences |

**Dot-then-subtract.** It changes each solve's rounding but keeps a fixed order, so results still repeat on every host and run. It would move this lane's comparison with `main` and nothing after it: the structure solve runs only on the server, and no client derives it (ADR-0037).

**Unzeroed hold: a real gap no kept test witnesses.** "Modes equal" is vacuous: every `mode` read is a first mechanism's, so no read saw an earlier hold.

The pivot test bounds only a held column's diagonal. A held row keeps its raw off-diagonals, friction's term in full. Later columns then take products of two raw residuals at the stiffness's own scale. `Factor::mode` of a later mechanism would move the held coordinate, so `Mechanism::carriers` could part other joints.

The invariant no kept test witnesses: **a coordinate held in a failed factorization stays at zero in every later mechanism's free motion.** `Mechanism::carriers` relies on it. The lane zeroes the held column in both triangles before any later column reads it, as `main` does, and the proof confirms the bits.

No test was added in this lane: the gap predates it (`main`'s tests miss the same mutant), and it is logged for later.

## Size

| file | added | removed | net |
|---|---|---|---|
| `parts.rs` | +333 | −189 | +144 (1,940 → 2,084 lines) |
| `parts/kernel.rs` | +2 | −1 | +1 |
| `parts/tests.rs` | +16 | −9 | +7 |

`parts.rs` changes 522 lines in all against `main`, where the design forecast 300 to 400. The minimum-degree join on sorted vectors and the `prior` CSR built by counting take more lines than the `BTreeSet` code they replace.

## What looked wrong in the design

1. **"`parts/kernel.rs` … does not change."** It does, by 3 lines. The flat triangles and the two front vectors put `Factor` past clippy's large-`Err` bound, so the failed pair is boxed.
2. **"The block form adds no entry but the diagonal block's unused triangle."** The packed columns (6 − c + 6f entries) store none of it. `entries` is unchanged, and the proof compares it.
3. **"Committed separately so a part that fails its gate can be left out" does not hold for parts 1 and 2 alone.** Their column loop over the block layout is 2.9 to 3.1 times slower than main's (MEASURED, the bench table). Without part 3, parts 1 and 2 would have needed their own fast column loop before landing.
4. **The size forecast of 300 to 400 changed lines.** It is 522.

The rest held:
- every exactness condition of the second review;
- the 1.8 to 2.5 times forecast.

**No fused multiply-add (DERIVED from source, not run on x86-64).** The factor, `solve` and `mode` use only `+ − × ÷` and comparisons, with:
- no `mul_add`;
- no reassociated reduction (`mode`'s `.sum()` is a sequential fold);
- no contraction flag (`.cargo/config.toml` holds only aliases, and `Cargo.toml` sets no `rustflags`).

Rust emits no contraction without such a flag, so the x86-64 host rounds every step as this Mac does. Bit equality there is derived, not measured.

## Unknowns

- The speedup on the x86-64 hosted allocation (design open question 3), and the `perf`-profile tick cost of the pattern half. The dev-profile drives above are too loaded to price it.
- How much other sessions' load touched each run. Every compile and run waited for no game process and memory pressure 1 before it started, not during. The bench rotates its three variants within each rep, so load slows all three alike and the ratios hold. Its absolute milliseconds carry that load.
- Two compiles of part 1's gates (the server check and the test build) ran beside another lane's game run, before the wait was scripted. Neither was a timing run.

## Backlog

Three rows of `.agents/lenses/backlog.md` name `parts.rs`: destruction-02, -47 and -49. Each is a missing truth whose fix moves behaviour, and this lane promises no behaviour change, so they are logged and left.

## Kept files

Kept in `/private/tmp/claude-502/-Users-Yan-github-yanwolfe-overmatch/13e20afd-7b0e-4ad2-9b6e-b78f39af0d6c/scratchpad/factor-blocks-lane/`, 2.6 MB. It is session scratch, so a reboot may clear it.

| file | what it holds |
|---|---|
| `proof/shadow.rs` | the proof module and the `#[ignore]` bench `elimination_bench` (`FACTOR_PROOF_BENCH=<dumps>`, `FACTOR_PROOF_DUMP=<dir>` to dump, `FACTOR_PROOF_SOFT=1` to print rather than panic) |
| `proof/hooks.diff` | the hooks it needs in `parts.rs`; it applies to the final tip by `patch` |
| `dumps/` | the three fall-state graphs |
| `bench-1.log` | the gate run |
| `mutant-*.out` | the three mutant summaries |
