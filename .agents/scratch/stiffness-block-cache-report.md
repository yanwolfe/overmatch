# Edge stiffness block cache: lane report (2026-12-02)

Subject: the building-destruction model's structure solve. This is game state only.

The lane builds piece (a) of `solve-reuse-counts-2026-12-01.md`: a joint's stiffness block is
taken from its owner's cache when the block's whole argument equals, bit for bit, the argument it
was computed from; otherwise it is computed through the cache. Pieces (b), (c) and (d) are not
built. The code is `src/construction/fracture/parts/stiffness.rs`. Its module doc and the doc of
`StiffnessCache` own the invariant, and this report does not restate them.

## Decision 1: who owns a cache, site by site

Each cache is a field of an owner's state. It is reached by `&mut` from the owner's own task,
or by `&` from the parallel parts that task spawns. The computed blocks are committed in part
order, where each site already commits its results. There is no lock, no atomic and no new
ordering edge.

| site | stage | cache | how it is reached | committed |
|---|---|---|---|---|
| part law | structure (`evaluate_owner`) | `Assessment::stiffness` | `&mut`: the owner's task holds its `Breakage` exclusively; `Arc::make_mut` has already given it its own `Assessment` | after every factorization attempt, in `Assessment::refactor` |
| holes kernels | structure | `Assessment::hole_stiffness` | `&` in the parallel pass over parts (`par_chunk_map`) | after each pass, in part order, beside the verdicts |
| preload kernels | bound (the seam's `standing`) | `Gravity::stiffness` | `&` in `Gravity::get`'s `par_splat_map`; the owner's `Gravity` is `&mut` in the per-owner prefix | after the map, in part order, beside the preloads |
| landing part law | crumble | the fresh per-pass `Assessment`'s own `stiffness` | `&mut` | within the pass, then dropped with it |
| landing kernels | crumble | none: an empty cache | — | not kept |
| design kernels (`at_rest`) | load | none: an empty cache | — | not kept |

**Why two sites stay uncached.**

- A landing's kernels are built once per pass, with no owner that outlives the pass. A cache
  for them would need one across passes in `debris::crumble`, which this lane does not edit.
- A design kernel is built once per element, at load.
- Their counted share is the landing column of `solve-reuse-counts-2026-12-01.md`, "Savings":
  0.001–0.011 ms a tick, DERIVED there.

**A design keeps no cache.** `Assessment::at_rest` returns with an empty cache. So every owner's
first factorization is cold, whether it shares the kind's `equilibrium` or holds its own (a
`Live` sited off level ground). Copies and comparisons never read a cache: see the
`StiffnessCache` doc.

## Decision 2: lifetime, and why the key misses nothing

**An entry goes when its joint stops bearing.** See `StiffnessCache::keep`.

**A structure's cache goes with the structure.** The caches are fields of a `Live`'s assessment
and gravity, and every new `Live` builds those empty: `from_shared`, `sited`, `reset` and
`group`. Joint indices are the structure's own and survive splits, so a cache never sees
another structure's numbering.

**What the computation reads.** It is `EdgeStiffness::of`.

| read | by | in the key |
|---|---|---|
| `edge.a`, `edge.b` | indexing only | renumbered locally to `0` and `Some(1)` or `None`; whether `b` exists is compared |
| `nodes[a]`, `nodes[b]`: `centre`, `fixed` | `Edge::resultant`, `at_node`, the free-end filter | both nodes, every field |
| `centre`, `normal`, `normal_stiffness`, `shear_stiffness`, `patch.bending`, `patch.polar`, `friction` | `Edge::resultant`, `at_node` | yes |
| `area`, `patch.centre`, `patch.rim`, `push` | nothing today | yes: the key is the whole argument |
| the unit probe (1.0 on one of six axes), the input order (end 0, then 1; axes 0..6) | the law's form | constants of the law |

**What fails to compile, and what does not.**

- `Edge::same_bits` destructures every field of `Edge`, `Patch` and `Friction`, and
  `Node::same_bits` every field of `Node`, so a new field fails to compile there until it is
  named.
- `Edge::scalars` destructures the same way, so a new edge field fails to compile in the test
  helper too. Bound there to `_`, though, it compiles with no variant.
- The node variants are listed by hand in the test.

**The local renumbering** rests on an edge's two ends being distinct nodes. The `EdgeStiffness`
field doc names the gates that hold this. The scatter keeps the old order, so a hit adds the
same values in the same order as a computed block.

## Decision 3: comparing by bits

Every `f64` is compared by `to_bits` (`bondsolve::same_floats`), never by `==`. A polygon rim
shares its `Arc` with the structure's edge, so keeping it copies no corners. Each clone and drop
still moves the `Arc`'s refcount, as edge clones in the assembly already did.

## The invariant tests and their mutants

The tests are `a_kept_stiffness_answers_only_its_whole_argument` and
`a_rebuilt_part_graph_reuses_what_held_and_drops_what_parted` in
`src/construction/fracture/parts/tests.rs`. Their docs state what each asserts. The first runs
over two bases:

- `stack`, on disks;
- `faced_stack`, on `Patch::face` squares with its rest slipping.

Each scalar is changed in its lowest bit and, where it is zero, in its sign.

Every mutant was applied by hand, run against `construction::fracture::parts`, and reverted. All
were red.

| mutant | red at |
|---|---|
| key omits `normal_stiffness`, a field the law reads | `edge 0 normal_stiffness: [kept, computed]`, `[3, 0]` against `[2, 1]` |
| key omits `area`, which nothing reads | the same assertion, `edge 0 area` |
| node key omits `fixed` | 5 tests panic at the free-node `expect`, the new test among them |
| key omits `friction.force` | `base 1 edge 2 friction.force.x lowest bit: the factor through kept stiffnesses` |
| key omits `friction.twist` | `base 1 edge 2 friction.twist.x lowest bit: [kept, computed]` |
| polygon corners uncompared (lengths only) | `base 1 edge 0 patch.rim[0].x lowest bit: [kept, computed]` |
| polygon rims never equal | `base 1 edge 0 area lowest bit: [kept, computed]`: a kept face never answers |
| floats compared by `==` | `base 0 edge 0 centre.x sign of zero: [kept, computed]` |
| entry kept after its joint separates (no `retain`) | `the rest that parted is dropped`, `[0, 1, 2, 3]` against `[0, 1, 2]` |
| a hit answers with another joint's block (same probed ends) | both tests' factor assertions, and 5 other parts tests |

**The first mutant shows a fact.** A one-ULP change of `normal_stiffness` left the factor's bits
unchanged: assembly rounding absorbed it. A stale block can therefore be invisible in the
factor. That is why the test asserts the key, "the changed edge is computed again", as well as
the factor.

## Same world, with and without the cache (MEASURED)

**Method.** One local drive each, `drive_price.py local`, unattended, hidden and muted, with no
other game process. Both binaries were built with `--features dev_ui,bitprobe`. A scratch script
compared each tick row on every non-timing field: `avian`'s counters, `awake`, `contacts`,
`detail`, `events_fired`, `tanks` and every `work` count. It dropped every field ending `_us`,
`_ns`, `_ms`, `_s` or `_pct`, and the two new counts.

| workload | base | lane | rows compared | rows with any non-timing field different | valid runs |
|---|---|---|---:|---:|---|
| `junction-and-house-rubble.json` | `fe13e29e5` | `86f533a80` | 1791 | 0 | both |
| `house-and-hall.json` | `fe13e29e5` | `86f533a80` | 1926 | 0 | both |
| `house-and-hall.json`, after the design reset | `2ff3b58ee` | `26d0a3065` | 1929 | 0 | both |

No startup row differed in any pair.

## Hits and misses (MEASURED, lane run)

The two counts sum the sites where a factor recorder is mounted: the structure stage and the
landing part law. The preload is cached but runs outside `record_factors`, so it is not counted.

| window | reused | computed | sum | the counts report's blocks (structure + landing part law) | reused share |
|---|---:|---:|---:|---:|---:|
| hall's fall, rows 685–692 | 35081 | 482 | 35563 | 35563 + 0 | 98.6 % |
| hall loaded, rows 514–961 | 184248 | 10139 | 194387 | 193525 + 862 | 94.8 % |
| the same, after the design reset | 181808 | 12579 | 194387 | 193525 + 862 | 93.5 % |
| junction loaded, rows 289–961 | 66958 | 11761 | 78719 | 73819 + 4900 | 85.1 % |
| junction's largest 8 rows | 13938 | 2243 | 16181 | 16060 + 121 | 86.1 % |

**Per site.** Reused plus computed equals the report's block count exactly in every window.

- At the hall's fall the landing assembled no block, so the structure stage reuses 98.6 %.
- Elsewhere, the landing part law's blocks bound the structure stage's share:
  - hall loaded before the reset: 94.8–95.2 %;
  - junction loaded: 84.1–90.7 %.
- The design reset moves 2440 blocks from reused to computed over the hall's loaded window,
  while the block total and the fall stay the same. Only an owner holding its own `at_rest`
  assessment could have started warm, so at least one owner in the hall drive does.
- Preload: uncounted. With the counts report's same-joint key, its share would be 96.9 % at the
  fall. This is DERIVED and unverified.

## Memory (DERIVED)

- One entry is 1600 B, DERIVED from the field sizes: an `Edge` of 288 B, two nodes of 32 B, the
  12 × 12 block of 1152 B, and the 96 B diagonal.
- It is boxed. The map adds a 16 B slot and a control byte at up to 7/8 load.
- So an entry is about 1.62 KB per bearing joint per cache, and an owner has three caches.
- Example, hall at its fall: about 711 blocks an attempt (35563 / 50, holes included), so about
  1.2 MB for that owner's part-law cache.

## Gates (before each commit)

- `cargo fmt --all --check`: clean.
- CI clippy: clean.
- Targeted tests (`construction::fracture construction::breakage debris::crumble cost::`) plus
  `tests::doc_citations` and `tests::flow_boundary`: 199 passed, 1 ignored. Main's fix for the
  citation is merged.
- `scripts/serial-cargo check --no-default-features --bin overmatch-server`: clean, apart from
  two existing `tank/model.rs` dead-field warnings.
- No wire or replicated type is touched.

## Backlog

- Closed **destruction-51**, `86f533a80`: `bearing` dropped, bit-identical, with the drives
  above.
- Closed **destruction-23**, `86f533a80`: the witness
  `bonds_short_of_their_work_by_less_than_an_f32_step_are_not_spent`.
- Left **destruction-02**, **-47** and **-49** (`parts.rs`). Each is a missing truth whose fix
  changes behaviour, and this lane promises bit-identical results. -47 is owned by a lane.

## What remains for the hosted price

- **A hit's cost.** A hit is a bitwise comparison of about 40 words, a hash lookup and the
  scatter. A miss adds a box and an edge clone. Only a hosted profile of the hall's fall can net
  that against the 3.9–4.2 ms the counts report prices the skipped probes at.
- **`keep`'s walk.** Every kept joint is visited at every commit: each part-law factorization
  attempt, and each holes pass over the owner's chunk-scale cache. That cost sits on the
  one-core structure path, and it is unpriced.
- **The preload's share.** It is uncounted. Pricing it needs a sample of `Gravity::get`'s kernels
  on the host. No counter is added here.
- **`PARALLEL_UNITS`.** Its input, the bound stage's CPU, includes the preload, which this cache
  changes. Re-derive it on the host.
