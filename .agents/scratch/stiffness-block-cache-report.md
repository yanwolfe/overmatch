# Edge stiffness block cache: lane report (2026-12-02)

Subject: the building-destruction model's structure solve. This is game state only.

The lane builds piece (a) of `solve-reuse-counts-2026-12-01.md`: a joint's stiffness block is
taken from its owner's cache when the block's whole argument equals, bit for bit, the argument it
was computed from; otherwise it is computed through the cache. Pieces (b), (c) and (d) are not
built. The code is `src/construction/fracture/parts/stiffness.rs`; its module doc and the doc of
`StiffnessCache` own the invariant, and this report does not restate them.

## Decision 1: who owns a cache, site by site

Each cache is a field of an owner's state. It is reached by `&mut` from the owner's own task,
or by `&` from the parallel parts that task spawns. Those parts return what they computed, and
the owner commits it in part order. That is the point where the site already commits its
results. There is no lock, no atomic and no new ordering edge.

| site | stage | cache | how it is reached | committed |
|---|---|---|---|---|
| part law | structure (`evaluate_owner`) | `Assessment::stiffness` | `&mut`: the owner's task holds its `Breakage` exclusively; `Arc::make_mut` has already given it its own `Assessment` | after every factorization attempt, in `Assessment::refactor` |
| holes kernels | structure | `Assessment::hole_stiffness` | `&` in the parallel pass over parts (`par_chunk_map`) | after each pass, in part order, beside the verdicts |
| preload kernels | bound (the seam's `standing`) | `Gravity::stiffness` | `&` in `Gravity::get`'s `par_splat_map`; the owner's `Gravity` is `&mut` in the per-owner prefix | after the map, in part order, beside the preloads |
| landing part law | crumble | the fresh per-pass `Assessment`'s own `stiffness` | `&mut` | within the pass, then dropped with it |
| landing kernels | crumble | none: an empty cache | — | not kept |
| design kernels (`at_rest`) | load | none: an empty cache | — | not kept |

**Why two sites stay uncached.** A landing's kernels are built once per pass, with no owner that
outlives the pass. A design kernel is built once per element at load. Giving either a cache that
outlives one build would need an owner across passes in `debris::crumble`, which this lane does
not edit. The counted share they leave is small. Taking the landing part law and its kernels
together, `solve-reuse-counts-2026-12-01.md` counts:

- 72 probes at the hall's fall;
- 26886 probes over the hall's loaded window;
- 93168 probes over the junction's loaded window.

Its DERIVED (a) landing saving, with every hit priced at zero, is 0.001 ms a tick at the fall,
0.003–0.004 ms on the hall's mean tick and 0.010–0.011 ms on the junction's mean tick.

**Clones.**

- `Live` derives `Clone`. `StiffnessCache::clone` returns an empty cache, so a copied owner
  starts cold and never shares entries.
- `Assessment`'s derived `PartialEq` compares any two caches as equal.
- An owner's first change clones the kind's shared `equilibrium` (`Arc::make_mut`). Its first
  factorization after that is therefore cold, and every later one is warm.
- The kind's shared `equilibrium` keeps the cache its `at_rest` filled, and no one reads it:
  clones are empty. That memory is one entry per edge of the pristine part graph. A `Live`
  sited off level ground holds its own `at_rest` assessment uniquely, so for that one the cache
  is warm.

## Decision 2: lifetime, and why the key misses nothing

**An entry goes when its joint stops bearing.** `StiffnessCache::keep` runs at every commit
above. It drops every joint that has separated (`State::separated`) or that has lost an end
(`State::live`). Both are permanent, so a dropped entry is never asked for again. The cache is
therefore bounded by the owner's bearing joints.

**A structure's cache goes with the structure.** A `Live` is built with its structure:

- `from_shared` and `sited` build its assessment and gravity cold;
- `reset` and `group` build fresh ones;
- the record's `Shape` holds no cache.

Joint indices are the structure's own, and they survive splits, so a cache never sees another
structure's numbering.

**What the computation reads.** It is `EdgeStiffness::of`. The table lists each input and what
reads it.

| read | by | in the key |
|---|---|---|
| `edge.a`, `edge.b` | indexing only | renumbered locally to `0` and `Some(1)` or `None`; whether `b` exists is compared |
| `nodes[a]`, `nodes[b]`: `centre`, `fixed` | `Edge::resultant`, `at_node`, the free-end filter | both nodes, every field |
| `centre`, `normal`, `normal_stiffness`, `shear_stiffness`, `patch.bending`, `patch.polar`, `friction` | `Edge::resultant`, `at_node` | yes |
| `area`, `patch.centre`, `patch.rim`, `push` | nothing today | yes: the key is the whole argument |
| the unit probe (1.0 on one of six axes), the input order (end 0, then 1; axes 0..6) | the law's form | constants of the law |

`Edge::same_bits` and `Node::same_bits` destructure every field of `Edge`, `Patch`, `Friction`
and `Node`, and match `Rim` exhaustively. A field added to any of them therefore fails to compile
until it is compared. The test helper `Edge::one_bit_apart` is destructured the same way, so the
test also covers the new field.

**Part numbers are not in the key, and that is safe.** The block is computed on the local edge
over the local nodes `[a, b]`. That equals the global computation's values: `resultant` and
`at_node` read nodes only through the edge's two indices. The assembly scatters a block through
`map[node(end)]`, in the same order as before: free end 0 then 1, axis 0..6, then each free end
and each degree of freedom 0..6. A hit therefore adds the same values in the same order as a
computed block, and the factor is bit-identical.

## Decision 3: comparing by bits

Every `f64` is compared by `to_bits`, never by float `==` (`bondsolve::same_floats`):

- `-0.0` never matches `0.0`;
- one NaN payload never matches another.

A polygon rim is compared corner by corner by bits. It shares its `Arc` with the structure's
edge, so keeping it copies no corners, but each clone and drop moves the `Arc`'s refcount, as
edge clones in the assembly already did.

## The invariant test and its mutants

There are two tests in `src/construction/fracture/parts/tests.rs`, both on fixture structure
`stack`: three parts and three edges, one of them a rest, each edge with its own area.

- `a_kept_stiffness_answers_only_its_whole_argument` builds every one-field variant of every
  edge, plus each node's centre components and `fixed` flag. For each variant:
  - the factor through a warm cache equals, bit for bit, the factor through an empty cache: the
    outcome, the pattern, the bits of every coefficient, and the operations;
  - the cache answers every edge but the changed ones;
  - the same variant assembled again is answered whole.
- `a_rebuilt_part_graph_reuses_what_held_and_drops_what_parted` cracks a bond inside a part, so
  the parts above it are renumbered. Only the rest whose ends kept their centres is reused,
  under its new numbers. Separating that rest drops its entry. Every factor equals the cold one,
  bit for bit.

Every mutant below was applied by hand, run against `construction::fracture::parts`, and
reverted.

| mutant | result |
|---|---|
| key omits `normal_stiffness`, a field the law reads | red: `edge 0 normal_stiffness: [kept, computed]` was `[3, 0]`, expected `[2, 1]` |
| key omits `area`, which nothing reads | red: same assertion, `edge 0 area` |
| node key omits `fixed` | red: 5 tests panic at `a free node is ordered`, the new test among them |
| entry kept after its joint separates (no `retain`) | red: `the rest that parted is dropped`, `[0, 1, 2, 3]` against `[0, 1, 2]` |
| a hit answers with another joint's block (same probed ends) | red: both new tests (`the factor through kept stiffnesses`) and 5 other parts tests |

**A fact the first mutant shows.** A one-ULP change of `normal_stiffness` on the fixture left
the factor's bits unchanged: assembly rounding absorbed it. A stale block can therefore be
invisible in the factor. The count assertion, "the changed edge is computed again", kills that
mutant, and it is why the test asserts the key as well as the factor.

## Same world, with and without the cache (MEASURED)

One local drive each, `drive_price.py local`, unattended, hidden and muted, with no other game
process. Base: main at `fe13e29e5`. Lane: `86f533a80`. Both were built with
`--features dev_ui,bitprobe`. A scratch script compared each tick row on every non-timing field:
`avian`'s counters, `awake`, `contacts`, `detail`, `events_fired`, `tanks` and every `work`
count. It dropped every field ending `_us`, `_ns`, `_ms`, `_s` or `_pct`, and the two new counts.

| workload | rows compared | rows with any non-timing field different | valid runs |
|---|---:|---:|---|
| `junction-and-house-rubble.json` | 1791 | 0 | both |
| `house-and-hall.json` | 1926 | 0 | both |

No startup row differed either. The counts lane saw rows 1–72 vary between runs of one binary;
these runs did not.

## Hits and misses (MEASURED, lane run)

The two counts are per tick row. They sum the sites where a factor recorder is mounted: the
structure stage (part law and holes) and the landing's part law. The preload is cached, but it
runs outside `record_factors`, as the counts report found for every factor row, so it is not
counted.

| window | reused | computed | sum | the counts report's blocks (structure + landing part law) | reused share |
|---|---:|---:|---:|---:|---:|
| hall's fall, rows 685–692 | 35081 | 482 | 35563 | 35563 + 0 | 98.6 % |
| hall loaded, rows 514–961 | 184248 | 10139 | 194387 | 193525 + 862 | 94.8 % |
| junction loaded, rows 289–961 | 66958 | 11761 | 78719 | 73819 + 4900 | 85.1 % |
| junction's largest 8 rows | 13938 | 2243 | 16181 | 16060 + 121 | 86.1 % |

**Per site.** Reused plus computed equals the report's block count exactly in all four windows.

- At the hall's fall the landing assembled no block, so all 35563 are the structure stage's:
  98.6 % reused. The counts report's same-joint bound was 98.6 % of probes there.
- In the other windows the landing part law's blocks bound the structure stage's share:
  - hall loaded: 94.8–95.2 % of 193525;
  - junction loaded: 84.1–90.7 % of 73819.

  A landing's cache lives for one pass, so most of its blocks are computed. The upper ends are
  therefore the likelier.
- Preload: not counted, as above. Its cache is keyed per owner and joint, as the counts
  report's same-joint key was. Its expected share is therefore that report's 96.9 % at the fall
  and 95.9 % over the hall's loaded window. This is DERIVED and unverified.

## Memory (DERIVED)

- One entry is 1600 B. That is MEASURED by `size_of` in a temporary test, not kept: an `Edge` of
  288 B, two nodes of 32 B, the 12 × 12 block of 1152 B, and the 96 B diagonal.
- It is boxed. The map adds a 16 B slot and a control byte at up to 7/8 load.
- So an entry is about 1.62 KB per bearing joint per cache, and an owner has three caches.
- Example, hall at its fall: the part law assembles about 711 blocks an attempt (35563 / 50,
  holes included). That is about 1.2 MB for that owner's part-law cache.

## Gates (before the commit)

- `cargo fmt --all --check`: clean.
- CI clippy (`--locked --workspace --all-targets --features dev_ui,bitprobe -D warnings`):
  clean.
- Targeted tests, `construction::fracture construction::breakage debris::crumble cost::` and
  `tests::flow_boundary`: 196 passed, 1 ignored.
- `tests::doc_citations` fails on main at `fe13e29e5`, which predates this lane, at
  `src/avian_ext/reaction_bound.rs:149` (a line citation into the vendored solver). This lane
  does not edit that file, and its own comments cite no line.
- `scripts/serial-cargo check --no-default-features --bin overmatch-server`: clean, apart from
  two existing `tank/model.rs` dead-field warnings.
- No wire or replicated type is touched.

## Backlog

- Closed **destruction-51**. `translation_resistance` loses `bearing`. Its one caller passed
  `0.0`, and `(0.0 + preload).max(0.0)` resists as `preload.max(0.0)`. The caller's reason now
  states the law in its doc. The drives above include it.
- Closed **destruction-23**. `bonds_short_of_their_work_by_less_than_an_f32_step_are_not_spent`
  witnesses `Price::spent` against the f32 cast, at a count 2^−17 J under 400 J.
- Left **destruction-02**, **-47** and **-49** (`parts.rs`). Each is a missing truth whose fix
  changes behaviour. This lane promises bit-identical results, so they stay as they were; -47 is
  owned by a lane.

## What remains for the hosted price

- **A hit's cost.** A hit is a bitwise comparison of about 40 words, a hash lookup and the
  scatter. A miss adds a box allocation and an edge clone. Only a hosted profile of the hall's
  fall can net that against the 3.9–4.2 ms the counts report prices the skipped probes at.
- **The preload.** Its share is not recorded. Pricing it needs a sample of `Gravity::get`'s
  kernels on the host, or a recorder mounted at the seam. Mounting one would change what the
  existing factor rows count.
- **The cold first factorization.** One per owner after its first change. It is in the counts
  above.
