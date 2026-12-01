# Check-cause counts for the structure stage ahead (2026-12-02)

Subject: the game's building-destruction model, game state only. A building is cells joined by
bonds; the structure check (`fracture::parts::Assessment::advance`, run by `breakage::run_laws`)
decides which bonds hold.

This lane counts what `structure-beside-step-design-2026-12-02.md` (*the design*) asks for in "Count
and measure first", items 1 and 3: whether a *cause* (a change to a placed owner's check inputs
from outside its own check) arrives between the point the design would launch a check one stage
ahead (the tail of `apply_deposits`) and the point it would join (the check in the next tick).
Every count is MEASURED on the two local drives by the TEMPORARY counting code in this commit, which
never merges. No time was measured: this Mac is not the host.

## Answer

**The hall's fall: a cause arrives in 0 of the 8 fall ticks** (MEASURED, rows 685–692, two runs).
No cell of the hall is freed by contact, no round deposits on it, and nothing else changes what its
check reads. The design's launch condition held in all 8 (the hall's assessment `needs_tick()`, and
its signature differed). In plain words:

- **The exact rule (A1) is enough for the fall.** Every fall tick's check could run one stage ahead
  and its result would be used as is: 164.9 M factor operations, all of the structure stage's work
  in those ticks, leave the tick's path with no change to any result. By the design's own rule
  ("if count 1 finds a cause in fewer than half of the fall's ticks, the exact rule keeps the fall
  on the wall clock and the question lapses"), the owner's question is not needed for the fall.
- **The late-cause rule (B) matters elsewhere.** Outside the fall, almost every placed check follows
  a contact cut in the same tick, and no job is pending for most of them (the previous check found
  nothing more to do). Under A1 those checks stay on the tick's path; under B they would answer one
  tick late. The junction rubble's 8 largest ticks are all of that kind: under A1 none of their 10
  placed checks leaves the path.

| window (MEASURED) | placed checks | job pending, no cause (A1 uses it) | job pending, cause (A1 drops it) | cause, no job pending | job pending, owner not checked |
|---|---:|---:|---:|---:|---:|
| hall's fall, rows 685–692 | 8 | **8** (100 % of their operations) | 0 | 0 | 0 |
| hall drive, loaded, rows 514–961 | 122 | 38 (44.0 %) | 11 (12.8 %) | 73 (43.2 %) | 0 |
| junction, loaded, rows 289–961 | 107 | 4 (1.8 %) | 10 (35.8 %) | 93 (62.4 %) | 0 |
| junction's 8 largest ticks | 10 | 0 | 3 (71.1 %) | 7 (28.9 %) | 0 |

Percentages are the checks' share of the placed checks' factor operations (successful and failed).
Every cause counted is a contact cut (`bounded::release` → `bounded::cut`). Neither drive fires a
round, and no other writer of the check's inputs was found.

**Two findings the design does not state.**

- **The clone is megabytes, not kilobytes.** A deep copy of the hall's `Assessment` as each fall
  tick's check finds it is 2.03–2.64 MB without its two stiffness caches, and 5.31–5.98 MB with
  them (DERIVED, below). `live.state` is 48.7 kB, as the design expects.
- **A cloned assessment starts with an empty stiffness cache** (`StiffnessCache::clone` returns
  `default()`). The design's job takes its copy with `Arc::make_mut` on a shared `Arc`, so it would
  compute every edge stiffness block the inline check reuses: 35,081 blocks over the 8 fall ticks
  (MEASURED). That is up to about 3.9–4.3 ms of CPU a tick on the job's thread (DERIVED: 4,385
  blocks a tick × 0.88–0.97 µs a block, the unit price in `solve-reuse-counts-2026-12-01.md`; the
  reuse path's own key-and-compare cost, which a cold job skips, is not subtracted).
  - The design prices the job at 10.5–13.4 core-ms with the block cache's saving in it (its tick is
    "after … the block cache") and a clone assumed at 0.2–0.5 ms, against 12.3–15.7 core-ms of
    idle core time.
  - With the cold cache the job is up to about 14.4–17.7 core-ms (DERIVED: the two sums), above
    most of that idle range, so the join would wait. That holds unless the cache is moved into the
    job rather than copied.

## Method as run

**Base and builds.** Base `70dd84098` (main). Both builds were
`scripts/serial-cargo build --features dev_ui,bitprobe --bin overmatch-server --bin overmatch` (dev
profile): one of the base, one of the counting commit.

**Drives.** `scripts/aws/drive_price.py local <workload> --bin <build> --out <dir>`, with
`OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1`, no other game process, memory
pressure normal (level 1) before each. Every run was VALID.

| workload | counting build | base build |
|---|---|---|
| `scripts/aws/drive/house-and-hall.json` | runs a, b | 1 run |
| `scripts/aws/drive/junction-and-house-rubble.json` | runs a, b | 3 runs |

**Counting code** (TEMPORARY, this commit; every hunk is marked):

- `src/construction/breakage/cause_count.rs`: a ledger keyed by owner entity.
  - At the tail of each placed owner's check it keeps fingerprints of what the next check reads
    (`Live::state` but its shared topology, `Live::holes`, `Live::swapped`, the assessment) and of
    `Live::work`, which no check reads. It also keeps the design's launch condition: whether the
    state's signature differs from the assessment's, and `needs_tick()`.
  - At the next tick's check it compares the live fingerprints with those, and records any cut
    `release` made on that owner in the same tick and any deposit in its `Taken`.
  - A tail no check consumed in the next tick is listed as "job pending, owner not checked".
  - One `cc_tick` JSON line per tick on stdout.
- `apply_deposits` (`breakage.rs`): opens the ledger each tick, adds the `ShotClock` tick as the
  work count `cc_shot_tick` (which joins the lines to the recorder's rows), and gives each owner's
  `record_factors` a recorder of its own. Its counts are then added to the tick's, so the existing
  counts are unchanged and split by owner: placed owners one by one, moving owners summed.
- `bounded::release`: hands each cut to the ledger: cells in the plug (the cells freed by contact),
  cells fallen (the plug and what it alone held up), fragments, boundary joints separated, contact
  blocks and belt blocks spent.
- `State::cc_bytes`, `State::cc_hash`, `Assessment::cc_bytes`, `cc_hash`, `cc_sizes`,
  `cc_signature_differs`, `StiffnessCache::cc_bytes`, `Stages::add_values`.

**Windows**, the counts report's, recomputed from these runs.

- *Loaded*: every row from 9 to 30 simulated seconds with an awake piece. That is rows 514–961 (448)
  in the hall drive and rows 289–961 (673) in the junction.
- *The hall's fall*: rows 685–692. Their factor counts equal the counts report's: 149.6 M
  operations, 293 attempts, 15.25 M failed operations, 57 `Factor::new` calls.
- *The junction's 8 largest*: the loaded rows with the most structure-stage factor operations
  (placed plus moving owners, from the split above). They are rows 289, 291, 298–300, 303, 318 and
  949, the counts report's rows.

**Repeats.** A scratch script (not committed) read both runs of each drive. Every count in this
report is equal between runs a and b, leaving out only the `ShotClock` value at which the recorder
started.

## Counting changes no result (MEASURED)

A scratch script compared each tick row on every non-timing field: Avian's counters, `awake`,
`contacts`, `events_fired`, `tanks` and every work count. It dropped fields ending `_us`, `_ns`,
`_ms`, `_s` or `_pct`, and `cc_shot_tick`.

| pair | rows compared | rows with any non-timing field different |
|---|---:|---:|
| hall: base vs counting a | 1973 | 0 |
| hall: base vs counting b | 1931 | 0 |
| hall: counting a vs b | 1931 | 0 |
| junction: counting a vs b | 1807 | 0 |
| junction: base 1 vs base 2 / base 1 vs base 3 | 1797 / 1800 | 0 / 0 |
| junction: each base run vs each counting run | 1797–1802 | 18, all in rows 1–66 |

- In the hall drive, the counting build's world equals the base's on every row.
- In the junction, every row from 67 (2.1 s) to the end is equal. The 18 rows before that differ in
  where the second tank's spawn lands among the first rows (`colliders_added` 22 against 11 in row
  1), in broad-phase candidates, and in belt samples. That is six seconds before any building is
  touched; the first awake piece is at row 263.
  - Here the three base runs agree with each other, and so do the two counting runs.
  - The counts report saw exactly this pattern (18 rows, all in rows 1–66) between two runs of one
    binary. So it is a startup alignment that a binary can land on either way, not the counting.
  - The counting code runs no code on a tank.

## Tables (MEASURED unless marked)

### The hall's fall, per tick (counting run a; run b is identical)

| row | owner | job pending | cause | factor ops, M | failed ops, M | attempts | blocks reused / computed | moving owners: checks, factor ops | landing factor ops | placed share of the tick's factor ops | assessment, kB (DERIVED) | stiffness cache: entries, kB | hole cache: entries, kB | state, kB |
|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 685 | hall | yes | none | 28.50 | 0.00 | 4 | 5357 / 27 | 222: 0.0 k | 4.2 k | 99.99 % | 2,619–2,635 | 1427: 2,318 | 632: 1,029 | 49 |
| 686 | hall | yes | none | 12.83 | 0.00 | 2 | 2640 / 5 | 213: 1.4 k | 0.0 k | 99.99 % | 2,319–2,335 | 1340: 2,179 | 632: 1,029 | 49 |
| 687 | hall | yes | none | 18.63 | 6.21 | 4 | 5227 / 16 | 208: 0.0 k | 0.0 k | 100.00 % | 2,219–2,236 | 1320: 2,147 | 632: 1,029 | 49 |
| 688 | hall | yes | none | 6.90 | 0.00 | 54 | 1436 / 217 | 210: 0.0 k | 0.2 k | 100.00 % | 2,159–2,175 | 1306: 2,124 | 632: 1,029 | 49 |
| 689 | hall | yes | none | 12.54 | 0.00 | 2 | 2507 / 111 | 209: 0.0 k | 0.2 k | 100.00 % | 2,155–2,171 | 1306: 2,124 | 818: 1,326 | 49 |
| 690 | hall | yes | none | 31.08 | 0.00 | 5 | 6403 / 4 | 204: 0.0 k | 0.0 k | 100.00 % | 2,237–2,254 | 1309: 2,129 | 818: 1,326 | 49 |
| 691 | hall | yes | none | 28.11 | 5.49 | 6 | 7331 / 36 | 202: 0.0 k | 0.0 k | 100.00 % | 2,194–2,210 | 1273: 2,072 | 818: 1,326 | 49 |
| 692 | hall | yes | none | 11.01 | 3.56 | 4 | 4180 / 63 | 209: 0.0 k | 0.0 k | 100.00 % | 2,029–2,043 | 1212: 1,974 | 818: 1,326 | 49 |

- *Job pending*: the launch condition held at the previous tick's tail. In all 8 both terms held:
  `needs_tick()` and a differing signature.
- *Cause*: a cut by `release` in the same tick, a deposit in the owner's `Taken`, or a fingerprint
  of the check's inputs that changed with neither. All three are absent in all 8 ticks. Only
  `Live::work` changed (release's `settle`); no check reads it.
- *Landing factor ops*: the tick's recorded `factor_ops` less the placed and moving owners'.
- The byte columns are the assessment as that tick's check finds it, which is what a job launched
  at the previous tail would copy.
- The hall is the only placed owner checked in these ticks. Its check is 99.999 % of the structure
  stage's factor operations and 99.996 % of all recorded ones over the 8 ticks.

The cut nearest the window comes one tick before it (row 684: 1 cell, 1 block) and two after it
(row 694: 2 cells). In the hall's cascade (rows 669–720), cuts reach the hall at rows 669–671,
679–681, 684, 694 and 707.

### Windows: causes, launch condition and the stage's work

| | hall's fall | hall drive, loaded | junction, loaded | junction's 8 largest |
|---|---:|---:|---:|---:|
| ticks | 8 | 448 | 673 | 8 |
| ticks with a placed check / with a cause | 8 / 0 | 115 / 77 | 102 / 100 | 8 / 8 |
| placed checks (hall, house) | 8 (8, 0) | 122 (70, 52) | 107 (50, 57) | 10 (3, 7) |
| job pending, no cause (hall, house) | 8 (8, 0) | 38 (37, 1) | 4 (3, 1) | 0 |
| job pending, cause (hall, house) | 0 | 11 (7, 4) | 10 (7, 3) | 3 (2, 1) |
| cause, no job pending (hall, house) | 0 | 73 (26, 47) | 93 (40, 53) | 7 (1, 6) |
| no job, no cause | 0 | 0 | 0 | 0 |
| job pending, owner not checked next tick | 0 | 0 | 0 | 0 |
| launch condition held by the signature alone | 0 | 0 | 0 | 0 |
| checks after a cut | 0 | 84 | 103 | 10 |
| cells freed by contact (plug) / fallen by the cut | 0 / 0 | 433 / 436 | 319 / 323 | 50 / 50 |
| blocks spent: contact / belt | 0 / 0 | 220 / 1 | 210 / 1 | 29 / 0 |
| boundary joints separated by cuts | 0 | 1142 | 847 | 146 |
| checks after a round's deposit | 0 | 0 | 0 | 0 |
| checks with any other change to the inputs | 0 | 0 | 0 | 0 |
| **factor ops, successful (M)**: placed / moving / landing | 149.60 / 0.0014 / 0.0045 | 674.87 / 0.14 / 1.91 | 58.93 / 0.27 / 3.44 | 22.89 / 0.022 / 0.14 |
| failed factor ops (M): placed / all | 15.25 / 15.25 | 22.11 / 22.12 | 4.96 / 4.97 | 4.83 / 4.83 |
| attempts: placed / moving / landing | 81 / 22 / 190 | 599 / 619 / 10564 | 365 / 782 / 34350 | 66 / 86 / 651 |
| blocks reused / computed: placed | 35081 / 479 | 181711 / 11376 | 65861 / 6232 | 13926 / 2020 |
| blocks reused / computed: moving; landing | 0 / 3; 0 / 0 | 85 / 353; 12 / 850 | 1077 / 649; 20 / 4880 | 12 / 102; 0 / 121 |
| moving owners' checks | 1677 | 76242 | 294994 | 2650 |
| placed share of the structure stage's factor ops (DERIVED) | 99.999 % | 99.98 % | 99.54 % | 99.90 % |
| placed share of all recorded factor ops (DERIVED) | 99.996 % | 99.70 % | 94.08 % | 99.28 % |
| placed checks' ops (incl. failed), M: no cause / cause / cause, no job | 164.85 / 0 / 0 | 306.69 / 89.26 / 301.03 | 1.15 / 22.89 / 39.84 | 0 / 19.70 / 8.02 |

How to read the table:

- *Structure stage* is `evaluate_owner` for placed and moving owners (the `structure_us` stage),
  counted by owner. *Landing* is the remainder: the row's total less the two (DERIVED). The only
  other recording site is `debris::crumble::crumble_landings` (the `crumble_us` stage).
- The shares are of factor operations, not of time.
- Of all 148 joins with a tail (94 in the hall drive's loaded window, 54 in the junction's):
  - the assessment and the holes never changed between tail and join;
  - the state changed only at joins after a cut (56 of 56 and 50 of 50);
  - `Live::swapped` changed at 17 and 13 of those cut joins;
  - `Live::work` changed at every one.

### The junction's 8 largest ticks, per tick and placed owner (run a; run b is identical)

| row | owner | job pending | cause | factor ops, M | failed ops, M | attempts | blocks reused / computed | moving owners: checks, factor ops | landing factor ops | placed share | assessment, kB (DERIVED) | stiffness cache: entries, kB | hole cache: entries, kB | state, kB |
|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 289 | hall | yes | cut: 2 cells, 1 block | 12.21 | 4.83 | 9 | 6683 / 749 | 210: 0.0 k | 26.0 k | 99.79 % | 2,047–2,062 | 1213: 1,976 | 389: 631 | 49 |
| 291 | hall | yes | cut: 2 cells, 1 block | 1.03 | 0.00 | 22 | 831 / 113 | 273: 0.2 k | 28.6 k | 97.97 % | 528–531 | 539: 880 | 389: 631 | 49 |
| 291 | house | no | cut: 1 cell, 1 block | 0.36 | 0.00 | 2 | 1320 / 15 | (same tick) | | | 573–581 | 672: 1,093 | 714: 1,160 | 47 |
| 298 | hall | no tail | cut: 1 cell, 1 block | 0.32 | 0.00 | 2 | 572 / 19 | 288: 3.8 k | 35.1 k | 98.26 % | 518–521 | 532: 869 | 389: 631 | 49 |
| 298 | house | no | cut: 10 cells, 3 blocks | 1.88 | 0.00 | 6 | 605 / 531 | (same tick) | | | 578–584 | 663: 1,078 | 833: 1,350 | 47 |
| 299 | house | no | cut: 7 cells, 5 blocks | 1.61 | 0.00 | 4 | 899 / 150 | 303: 0.3 k | 6.0 k | 99.61 % | 575–582 | 658: 1,070 | 1191: 1,940 | 47 |
| 300 | house | no | cut: 12 cells, 7 blocks | 1.45 | 0.00 | 6 | 899 / 180 | 315: 0.3 k | 9.3 k | 99.34 % | 575–581 | 657: 1,069 | 1170: 1,907 | 47 |
| 303 | house | no | cut: 7 cells, 4 blocks | 1.24 | 0.00 | 7 | 862 / 151 | 337: 0.0 k | 6.0 k | 99.52 % | 570–576 | 648: 1,054 | 1121: 1,828 | 47 |
| 318 | house | yes | cut: 4 cells, 4 blocks | 1.63 | 0.00 | 5 | 714 / 91 | 424: 17.5 k | 31.4 k | 97.08 % | 354 | 410: 665 | 965: 1,579 | 47 |
| 949 | house | no tail | cut: 4 cells, 2 blocks | 1.16 | 0.00 | 3 | 541 / 21 | 500: 0.0 k | 0.6 k | 99.94 % | 257 | 292: 476 | 908: 1,488 | 47 |

*No tail*: the owner was not checked in the previous tick, so no job could be pending. *No*: it was
checked, and its check ended with nothing more to do (the launch condition did not hold).

### One deep copy (DERIVED from lengths and element sizes counted at run time)

| the hall's `Assessment` | without its caches | stiffness cache | hole stiffness cache | with both caches | `live.state` |
|---|---:|---:|---:|---:|---:|
| at rest: the design's at-rest assessment its first check reads (row 521) | 2,893,510–2,911,454 B | 0 (empty by construction, `Assessment::at_rest`) | 0 | 2.89–2.91 MB | 48,683 B |
| the fall, as each of rows 685–692 finds it | 2,028,675–2,635,305 B | 1212–1427 entries, 1,974,032–2,318,032 B | 632–818 entries, 1,028,624–1,326,224 B | 5,311,766–5,981,961 B | 48,683 B |
| at rest after the fall: its last check (row 773), committed | 558,083–560,315 B | 524 entries, 855,824 B | 900 entries, 1,474,832 B | 2.89 MB | 48,683 B |

- A cloned `Vec` allocates its length. The struct is counted inline.
- `kernels` and each edge's polygon rim are `Arc`s a copy shares, so they are not counted.
- The range in "without its caches" is the B-trees (`FactorPattern::adjacency`, `slipping`), counted
  with std's nodes at their fullest and at their emptiest (11 and 5 entries; a leaf is 16 B and 11
  slots).
- A cache's bytes are what a copy that kept it would allocate: hashbrown's power-of-two buckets of a
  key and a box, a control byte each and one 16-byte group, and one `EdgeStiffness` box per entry.
  `Clone` allocates none of it (it returns an empty cache).
- At rest, the factor of the intact hall (654 columns, 50,925 entries, 1,789 edges, 134 parts) is
  larger than at the fall (666–762 columns, 33,675–46,119 entries).

## Writers of a placed owner's check inputs between launch and join

The span is from the tail of `apply_deposits` in tick N to the check in tick N+1:

- `LandingSet` and `refit_systems`;
- `SplitSet` and publish;
- the next tick's `BeltSet`;
- the physics step with the seam;
- the march;
- `release`;
- `apply_deposits`' own intake.

The check reads the following:

- the job (`advance`) reads `Live::structure`, `Live::state` and `Live::assessment`, plus the
  tick's loads, `changed` from `fracture::strike`, the spin (zero for a placed owner,
  `breakage::owner_motion`) and the step;
- the rest of `run_laws` reads `Live::holes` and `Live::swapped`;
- `evaluate_owner`'s departures read the root's chunk colliders and pose.

| writer (`path::symbol`) | what it writes | read by the check? | in the design? | seen (MEASURED) |
|---|---|---|---|---|
| `construction::breakage::bounded::release` → `bounded::settle` | `Live::work` | no | yes | at every join with a tail (148 of 148) |
| `bounded::release` → `bounded::cut` | `State::cracked`, `State::separated`, `State::fate` (the plug and what it alone held up), **`Live::swapped`**; outside `Live`: `Record::entries`, `RawDeposit { changed }` in `breakage::Queue`, `BoundAccount::freed`, the departures it spawns | state: by `advance`; `swapped`: by `run_laws`' swap filter (its first-wear events and swapped flags), not by `advance` | yes, but for `Live::swapped` | every cause in both drives: state at 106 of 106 cut joins with a tail, `swapped` at 30 |
| `bounded::standing`, from `bounded::bound_belts` (`BeltSet`) and `bounded::bound_contacts` (inside the step) | `Live::gravity` (`parts::Gravity::get`'s cache) | no | yes | not fingerprinted |
| `breakage::read_shell` (observer of `ShellMarched`) | a round's deposit in `breakage::Queue`, read into the owner's `Taken` at the join | yes: loads, `strike`, holes | yes | 0 in both drives |
| `breakage::set_off` (observer of `Charge`) | a charge's blast in `breakage::Queue` | yes, like a round | no (same path as a round) | 0 |
| `breakage::felling::felling_lines`, through `ShellMarched` (the loadtest's felling) | the same as a round | yes | no (same path) | its event is at 1,000,000 s, outside every window |
| `breakage::apply_deposits`' intake at the join (`take_lines`, `owner_geometry`, `reduce_geometry`, `cast_blast`), then `run_laws` → `fracture::strike` and the holes on live state | `Taken`; then the state before `advance` | the check's own run | yes | 0 with content |
| the root's chunk colliders: `release`'s departures and `breakage::reconcile` | children of the root | by the commit's `reusable_colliders`, not by the job | no | not counted |

Checked and found not to write a placed owner:

- `debris::crumble::crumble_landings`: its `Moving` query requires `&Piece`.
- `breakage::split_groups`: pieces only.
- `breakage::derive_from_record`: replica only.
- `breakage::reconcile` and `prepare_reconcile`: they read `Breakage`.
- A moving owner's `evaluate_owner`: it writes only its own `Live`.
- The world reset spawns new entities, outside the windows.

No unlisted writer showed in the fingerprints. At the 42 joins with a tail and no cut or deposit,
the state, holes, `swapped` and assessment fingerprints were equal.

**Design claims checked.**

- **The order table, the schedule sets, `owner_motion`'s at-rest motion and the module doc's
  invariant**: confirmed in the code. The batch rule reads `spin_changed` for every owner, placed
  included; a placed owner's spin is always zero.
- **"Between two of its checks a placed owner's Live has three writers"**: confirmed, but
  incomplete. `cut` also writes `Live::swapped`, which `run_laws` reads; `advance` does not.
- **The launch condition**: in both loaded windows it held exactly when `needs_tick()` held. The signature
  term never added a launch, and every launched owner was checked in the next tick.
- **"No round is fired in this drive"**: confirmed for both drives.
- **"No match in src" for `AsyncComputeTaskPool` (§4.7)**: there is one. `net/server_host.rs` reads
  its thread count for a report; it spawns nothing.
- **`ColliderTreeOptimization` has no match in `src`, and `owner_batches` is no symbol**: confirmed.
- **"Its State is tens of kilobytes"**: confirmed, 48.7 kB.
- **The job's `Arc::make_mut` deep copy**: the design does not mention that it empties both
  stiffness caches, or that the copy is 2.0–2.6 MB (Answer).

## What the counting cannot tell

- **Time.** Shares are of factor operations. The stage's other work is not counted:
  - the graph build, the settle and bond-verdict loops and `loose_groups`;
  - the holes' non-factor work;
  - the departures' `launch` and `prepare_group`, which stay on the tick's path.

  So the check's time share of `evaluate_owner` (the design's count 3 split) is still unknown. The
  departing groups are counted in the per-tick logs; they are 0 to 14 a fall tick.
- **The clone's cost.** Its time and its number of allocations (one per non-empty vector) are not
  counted. The bytes are DERIVED from the lengths, and the B-tree and hash table sizes from std's
  and hashbrown's layouts. The cold-cache price applies the counts report's block unit price to the
  counted blocks.
- **Rounds.** Neither drive fires one, so every cause here is a contact cut. How often a round's
  deposit lands on a placed owner in a played match is not counted.
- **Other workloads.** These are two tanks and two buildings. More tanks pressing more buildings
  would bring more cuts per tick; that is not counted.
- **Output equality.** This lane shows that a pending job's inputs equal the inline check's inputs
  at every no-cause join. It does not run the job. The bit-for-bit output comparison is the
  design's own proof step.
- **The fingerprints** are 64-bit hashes:
  - the assessment's covers the graph and the factor through `revision` and their lengths;
  - it does not cover `ordering`, which only `Assessment::refactor` writes;
  - it does not cover the two caches, which change no result.
- **B's consequences.** What answering a cut one tick later changes in what falls is not counted.
