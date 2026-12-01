# Solve reuse: the most exact reuse could skip (2026-12-01)

Subject: the building-destruction model's structure solve. This is game state only.

This lane counts, on today's code (base `1117b79fb`) and today's two workloads, the most that each
piece of the planned "exact reuse in the solve" lane could skip:

- **(a)** an edge stiffness block cache keyed on the exact bits of its inputs;
- **(b)** one factor pattern across kernel retries;
- **(c)** a same-graph skip: a rebuild whose graph equals the last skips the factorization, the
  gravity solve and the revision;
- **(d)** preload kernel reuse keyed on a snapshot of what `Kernel::of` reads.

Every count is MEASURED on the local drive. Every millisecond is DERIVED, from those counts and the
hosted records `hosted-profile-32hz-2026-12-01.md` and `hz32-hosted-reprice-2026-12-01.md`. No time
here was measured on the Mac.

## Answer

| piece | counted upper bound (MEASURED) | the hall's fall: CPU ms a tick (DERIVED) | the junction's mean tick: CPU ms (DERIVED) | recommendation |
|---|---|---|---|---|
| (a) block cache | 98.6 % of the structure stage's probes and 96.9 % of the preload's repeat the same joint's previous input bit for bit; on the junction, 90.2 % and 97.9 % | 3.86–4.24 in the structure stage, which runs on one core, so this is wall time too. 0.23–0.25 more in the preload. Ceiling 7.9 | 0.17–0.18, ceiling 0.32 | **build** |
| (b) one pattern across kernel retries | no kernel construction retried: 0 of 2471 (hall) and 0 of 3982 (junction) | 0 | 0 | **do not build** |
| (c) same-graph skip | 5 of 127 rebuilds that had a previous factor (hall), 21 of 165 (junction); none at the fall or in the junction's largest ticks | 0 | ≤ 0.003; ≤ 0.045 if each also spared a preload recompute | **do not build** |
| (d) preload kernel reuse | 124 of 262 preload constructions at the fall, holding 94.8 % of their operations; 817 of 1056 on the junction (80.9 % of operations) | 0.34–0.37, ≤ 0.56 whole. Beyond what (a) takes: 0.12–0.13 | 0.10–0.11, ≤ 0.17 whole. Beyond (a): 0.05 | **needs a hosted measurement first** |

The reasons:

- **(a) Build.** It has the largest bound by far. At the fall it sits on the one-core structure
  path: 3.9–4.2 ms of a 48 ms tick by the sampled lines, and at most 7.5 ms. Keyed on exact bits,
  every result stays bit-identical, so the same-world drive below proves the build. Its net
  saving is the probes it skips less a hit's key and lookup, which only the build can price, on
  hosted. On the junction's mean tick it is small: ≤ 0.18 ms of 35–36 CPU ms.
- **(b) Do not build.** No kernel construction retried in either workload, so there is nothing to
  share.
- **(c) Do not build.** There is no same-graph rebuild at the fall. On the junction's mean tick it
  is worth ≤ 0.05 ms, even if every one also spared a preload recompute.
- **(d) Needs a hosted measurement first.** Its factorization is worth ≤ 0.56 ms at the fall, in
  a parallel stage, and (a) already takes its assembly, 0.22–0.24 ms of that.
  - What it adds beyond (a) is the elimination, 0.12–0.13 ms, plus the node and edge building in
    `Kernel::of`, which no record prices.
  - Sample `Kernel::of` under `Gravity::get` in the hosted spike before keying a cache on a state
    snapshot. A stale snapshot is a wrong answer, not a slow one.

## Method as run

**Counting code.** The code is TEMPORARY: it is in this commit and never merges. It consists of:

- `src/construction/fracture/parts/reuse_count.rs`;
- `Edge::input_bits` in `bondsolve.rs`;
- hooks in `parts.rs`, `parts/kernel.rs`, `breakage.rs`, `breakage/bounded.rs` and
  `debris/crumble.rs`;
- 114 `ru_*` work counts in `cost/stages.rs`, which the server's stats line drains
  (`net/server_stats.rs`).

Each numeric factorization is counted at its **site**:

| site | where it runs | stage |
|---|---|---|
| structure | the part law and its holes kernels, in `evaluate_owner` | `structure_us` |
| preload | `Gravity::get`'s kernels, from the seam's `standing` | `bound_us` |
| landing | crumble's part law and kernels | `crumble_us` |
| other | load time | none |

What each piece's count is:

- **(a)** Every edge with a free end is a block: free ends × 6 unit-wrench probes, doubled where
  the edge has friction.
  - Its key is every bit of the edge's inputs: centre, normal, area, patch centre, bending, polar,
    rim, stiffnesses, push and friction.
  - The key also covers both end nodes: centre and fixed flag, with ground marked.
  - A *same-joint* hit equals the key that the same joint (owner, site, joint) last assembled.
  - An *any* hit equals any key assembled before, by its 128-bit hash.
- **(b)** For each kernel construction: the `Factor::new` calls after the first, and among them
  those whose pattern equals the previous call's.
- **(c)** For each structure-stage rebuild: whether its new graph equals, bit for bit, the graph
  it replaces. The comparison covers parts, interfaces, edges with their ends and inputs, joints,
  the part map, free flags and nodes. For each equal rebuild, the count also records the
  operations, blocks and gravity-solve operations that rebuild spent.
- **(d)** A preload, holes or landing kernel construction counts as a hit when its input equals
  the previous construction of the same chunks for the same owner. The input is:
  - the structure;
  - the chunk list;
  - for each chunk's incident joint, its index and its separated, live and cracked state.

  That is everything `Kernel::of` reads from the state.

**Drives.** Each drive ran `scripts/aws/drive_price.py local` with the counting build:

- `house-and-hall.json` twice (runs a and b);
- `junction-and-house-rubble.json` twice (runs a and b);
- `house-and-hall.json` twice more on the base build (base and base 2);
- before these, one pair of each workload on a first counting build that lacked only the
  ordering-build counts.

Every run was unattended, hidden and muted, with no other game process.

**Windows.**

- *Loaded* is every tick from 9 to 30 simulated seconds with an awake piece. That is the reprice's
  window.
- *The hall's fall* is rows 685–692. Their recorded means equal the hosted collapse spike's on
  every count both record: 207 awake, 3423 pairs, 36.6 attempts, 1.9 M failed operations, 6.8
  columns and 27.5 colliders added.
- *The junction's largest* is the 8 loaded rows with the most structure-stage operations: rows 289,
  291, 298–300, 303, 318 and 949. Row 289 alone holds 17.0 M; the loaded mean is 0.095 M.

## Counting changes no result (MEASURED)

| pair | rows compared | world fingerprint differs | any non-timing field differs | `ru_*` counts differ |
|---|---:|---:|---:|---:|
| base vs base 2 (no counting) | 1999 | 0 | 0 | n/a |
| base vs hall b (final counting build) | 1957 | 0 | 0 | n/a |
| base vs hall a (final counting build) | 1944 | 0 | 33, all in rows 1–72 | n/a |
| base vs first counting build | 1999 | 0 | 0 | n/a |
| hall a vs hall b | 1944 | 0 | 33, all in rows 1–72 | 0 |
| junction a vs junction b | 1832 | 0 | 0 | 0 |
| first build: hall 1 vs 2 / junction 1 vs 2 | 1992 / 1602 | 0 / 0 | 0 / 18, all in rows 1–66 | 0 / 0 |

- The world fingerprint is awake bodies, constraints, pairs, points, touching pairs and colours.
- The non-timing fields are Avian's counters, awake, contacts, events, tanks and all 70 existing
  work counts.
- Hall b, the final counting build, matches the base on every field of every row. Hall a differs
  from both the base and hall b only in startup rows.
- Those startup rows differ between two runs of one binary, as hall a against hall b shows, so
  they are startup variation, not the counting. The fields are broad-phase candidates, colliders
  added and belt samples, all in the first 72 rows (2.2 s), long before any piece wakes.
- Both workloads' counts are equal between their two runs, so the tables hold for either run.

## House-and-hall (MEASURED)

| count | loaded: rows 514–961, 448 ticks | the fall: rows 685–692, 8 ticks |
|---|---:|---:|
| **Existing rows** | | |
| factorization attempts | 11782 | 293 |
| successful (attempts − failures) | 11757 | 290 |
| their operations | 676.9 M | 149.6 M |
| failed factorizations / their operations | 25 / 22.1 M | 3 / 15.25 M |
| `Factor::new` calls | 971 | 57 |
| ordering builds | 11719 | 290 |
| `Kernel::of` calls / chunks | 971 / 8137 | 57 / 254 |
| DERIVED part-level refactors (attempts − new calls) | 10811 | 236 |
| DERIVED share with a changed pattern ((ordering builds − new calls) / refactors) | 99.4 % | 98.7 % |
| DERIVED kernel retries (new calls − kernel calls) | 0 | 0 |
| **Counted, by site** | | |
| structure stage's own part law: attempts, ordering builds | 804, 745 (92.7 %) | 50, 47 (94.0 %) |
| landing part law: attempts (blocks among them) | 10007 (862) | 186 (0) |
| **(a)** structure stage: blocks / probes | 193525 / 2160504 | 35563 / 395850 |
| &nbsp;&nbsp;probes repeating the same joint's input / any input | 93.9 % / 96.9 % | 98.6 % / 99.1 % |
| &nbsp;&nbsp;part law alone, same joint | 95.1 % | 99.1 % |
| preload: blocks / probes | 50015 / 566562 | 2181 / 23532 |
| &nbsp;&nbsp;same joint / any | 95.9 % / 100.0 % | 96.9 % / 100.0 % |
| landing: probes, same joint | 26886, 70.8 % | 72, 100 % |
| **(b)** kernel constructions, retries | 2471, 0 | 319, 0 |
| **(c)** structure rebuilds / with a previous factor / same graph / same as the owner's last built | 729 / 127 / 5 / 2 | 30 / 8 / 0 / 0 |
| &nbsp;&nbsp;same-graph rebuilds' operations, blocks, gravity-solve operations; parted a joint | 10.44 M, 2879, 0.25 M; 0 | none |
| **(d)** preload constructions / same input as the last | 1471 / 931 (63.3 %) | 262 / 124 (47.3 %) |
| &nbsp;&nbsp;hits' operations, blocks | 104.1 M of 139.1 M (74.8 %), 37473 of 50015 | 3.93 M of 4.15 M (94.8 %), 1976 of 2181 |
| &nbsp;&nbsp;same input as any earlier construction | 1119 | 132 |
| holes kernels / hits; landing kernels / hits | 414 / 0; 557 / 400 | 53 / 0; 4 / 4 |
| preload gets / recomputes / parts / parts on their load-time kernel | 552 / 124 / 8894 / 7394 | 16 / 8 / 943 / 681 |

## Junction-and-house rubble (MEASURED)

| count | loaded: rows 289–961, 673 ticks | the largest: 8 ticks |
|---|---:|---:|
| **Existing rows** | | |
| factorization attempts | 35497 | 803 |
| successful (attempts − failures) | 35474 | 799 |
| their operations | 62.6 M | 23.1 M |
| failed factorizations / their operations | 23 / 4.97 M | 4 / 4.83 M |
| `Factor::new` calls | 2914 | 106 |
| ordering builds | 35359 | 798 |
| `Kernel::of` calls / chunks | 2914 / 11757 | 106 / 1351 |
| DERIVED part-level refactors | 32583 | 697 |
| DERIVED share with a changed pattern | 99.6 % | 99.3 % |
| DERIVED kernel retries | 0 | 0 |
| **Counted, by site** | | |
| structure stage's own part law: attempts, ordering builds | 904, 780 (86.3 %) | 105, 100 (95.2 %) |
| landing part law: attempts (blocks among them) | 31679 (4900) | 592 (121) |
| **(a)** structure stage: blocks / probes | 73819 / 793506 | 16060 / 182280 |
| &nbsp;&nbsp;same joint / any | 90.2 % / 93.0 % | 85.3 % / 88.8 % |
| preload: blocks / probes | 54439 / 624264 | 5833 / 66720 |
| &nbsp;&nbsp;same joint / any | 97.9 % / 100.0 % | 91.4 % / 100.0 % |
| landing: probes, same joint | 93168, 88.8 % | 2574, 36.1 % |
| **(b)** kernel constructions, retries | 3982, 0 | 224, 0 |
| **(c)** rebuilds / with a previous factor / same graph / same as last built | 849 / 165 / 21 / 8 | 94 / 11 / 0 / 0 |
| &nbsp;&nbsp;same-graph rebuilds' operations, blocks, gravity-solve operations; parted a joint | 0.41 M, 1362, 43374; 0 | none |
| **(d)** preload constructions / same input as the last | 1056 / 817 (77.4 %) | 118 / 58 (49.2 %) |
| &nbsp;&nbsp;hits' operations, blocks | 127.1 M of 157.0 M (80.9 %), 43519 of 54439 | 11.8 M of 17.5 M (67.4 %), 3933 of 5833 |
| &nbsp;&nbsp;same input as any earlier | 980 | 75 |
| holes kernels / hits; landing kernels / hits | 243 / 0; 2671 / 2412 | 47 / 0; 59 / 41 |
| preload gets / recomputes / parts / on their load-time kernel | 1199 / 107 / 3668 / 2600 | 16 / 9 / 436 / 318 |

**A code fact the rows hide: they never see the preload.** Counted per site, the rows' attempts,
operations and kernel calls equal exactly the structure stage plus the landing, in all four
windows. The preload's kernels run outside `record_factors`. On the junction they spend 157.0 M
operations in the window, 2.5 times every factorization the rows record (62.6 M).

## Prices (DERIVED)

**Inputs** are the hosted record's spike, hall-1 / hall-2 (MEASURED there, section 3):

| input | hall-1 | hall-2 |
|---|---:|---:|
| tick ms | 47.96 | 48.14 |
| CPUs busy | 1.12 | 1.13 |
| CPU ms a tick | 53.7 | 54.4 |
| sampled share: assembly by probing (`parts.rs:637-681`) | 8.0 % | 7.2 % |
| sampled share: elimination | 10.4 % | 9.1 % |
| sampled share: `FactorPattern::refactor`, inclusive / self | 25.0 / 18.9 % | 27.3 / 20.6 % |

The shares are of CPU. `evaluate_owner`'s 29.7 % of 53.7 / 54.4 ms gives 16.0 / 16.2 ms, against
`structure_us` CPU of 16.3 / 16.2 ms. So:

- assembly is 4.30 / 3.92 ms;
- elimination is 5.59 / 4.95 ms;
- the rest of `refactor`, its callees, is 3.28 / 3.65 ms. That is the ordering build, and
  `Edge::resultant` if it is not inlined into the sampled lines.

The local fall's per-tick structure-stage counts are the hosted ones, since the windows match. They
are 49481 probes, 4445 blocks and 20.61 M operations. From them:

| unit price (DERIVED) | value |
|---|---|
| a probe | 79–87 ns |
| a probe, if all of `refactor`'s callee time were probing (the ceiling) | 153 ns |
| a block | 0.88–0.97 µs |
| an elimination operation | 0.24–0.27 ns |
| a whole skipped factorization | ×1.36–1.68 on its assembly and elimination (`refactor` inclusive over the two sampled ranges) |

For the junction's mean tick, the inputs are:

- the reprice's arm C tick of 25.67 ms (9–30 s);
- the profile's 35.45–36.30 CPU ms a tick;
- the structure solve's 1.94–2.01 CPU ms.

The local junction is not the hosted world: 484 / 458 chunks fall locally against 458 / 500
hosted, because the shuttle fix changed the path. Its counts are the local world's, at the hall's
unit prices.

**Savings, CPU ms a tick, each hit priced at zero (DERIVED):**

| piece | hall's fall | hall, loaded mean | junction, mean | junction, largest |
|---|---|---|---|---|
| (a) structure stage | 3.86–4.24 (ceiling 7.45–7.47) | 0.36–0.39 | 0.084–0.092 | 1.54–1.69 |
| (a) preload | 0.23–0.25 | 0.096–0.105 | 0.072–0.079 | 0.60–0.66 |
| (a) landing | 0.001 | 0.003–0.004 | 0.010–0.011 | 0.009–0.010 |
| (a) every site | 4.09–4.48 (ceiling 7.9) | 0.46–0.51 (ceiling 0.89) | 0.17–0.18 (ceiling 0.32) | 2.15–2.36 (ceiling 4.2) |
| (b) | 0 | 0 | 0 | 0 |
| (c) factorization and gravity solve | 0 | 0.011–0.013 (whole 0.017–0.019) | 0.002 (whole 0.003) | 0 |
| (c) a spared recompute per same-graph rebuild, at the mean recompute's cost | 0 | ≤ 0.011–0.012 | ≤ 0.038–0.042 | 0 |
| (d) | 0.34–0.37 (whole 0.51–0.56) | 0.13–0.14 (whole 0.20–0.22) | 0.10–0.11 (whole 0.16–0.17) | 0.79–0.88 (whole 1.19–1.32) |
| (d) beyond (a): its elimination | 0.12–0.13 | 0.06 | 0.05 | 0.35–0.40 |

How to read the table:

- (a) and (d) overlap: a (d) hit's blocks are (a) preload hits.
- At the fall, the profile caps the whole preload at 1.6–2.3 ms CPU. That is everything in
  `bound_contacts` outside `Standing::parting` (2.9–4.3 %), the preload included.

## What the counting cannot tell

- **A hit's cost.** Every saving prices a hit at zero.
  - (a) still builds a key of about 40 words per block, compares it, and scatters the cached block
    into the columns.
  - (d) still snapshots its input and compares it.
- **Whether the unit prices hold everywhere.** They are the hall fall's averages, applied to every
  site and to the junction.
  - Whether `Edge::resultant` falls inside the sampled lines is unknown, hence two readings: the
    sampled lines, and a ceiling with all of `refactor`'s callee time, which also holds the
    ordering build.
- **Wall time in the preload.** The preload runs in the seam's pricing tasks across parts (1.15
  CPUs at the fall), so its CPU saving is only an upper bound on its wall saving.
- **Unrecorded work.**
  - `Kernel::of`'s node and edge building is in no record.
  - Nor is a preload recompute's work outside its kernels.
  - (d) and (c)'s revision would skip both.
- **(c)'s revision.** The counts cannot say whether a same-graph rebuild's revision bump is what
  makes the next preload recompute. A changed signature may force the recompute anyway. The table
  prices one average recompute per same-graph rebuild, as a ceiling.
- **The junction's hosted counts.** Its local world differs from the hosted one.
- **Memory.** A per-joint block cache holds one block and its key per joint, and that is not
  counted.

## Also seen, outside (a)–(d)

- At the fall, the hall's part law factors 50 times in 8 ticks, over a stiffness whose blocks
  repeat 99 % unchanged.
- (a) removes the assembly from that. The elimination, 5.0–5.6 ms a tick, is untouched by
  (a)–(d).
- So is 15.25 M operations of failed factorizations in 8 ticks, 9 % of the stage's operations.
