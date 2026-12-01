# Seam pricing chooses by force first: lane report (2026-12-01)

Subject: the building model's seam pricing, game state only (cells, bonds, plugs). Brief:
`seam-cost-build/lane1.md`; design: `destruction-law-cost-design-2026-12-01.md`, Plan item 1 and
the Lane 1 amendments. Files: `src/construction/fracture/bound.rs`, `bondsolve.rs`,
`bound/tests.rs`. Nothing else is touched; `breakage/bounded.rs` calls the pricing in its old
shape (`give_along`, `give_to_belt`, `shear_out`, `shed`, `Scratch::leaves` unchanged).

## Built, against the design and each amendment

Each piece's doc owns its account; this names where each amendment lives.

- Force first, dropped early, the bound a parameter of the one per-way pricing:
  `Standing::parting`, `Standing::holding` (with the four invariants that make the drop exact).
- Depth and work for the winner only, from the kept face list: `Standing::price`, `Plug::faces`.
- Contacts: `Standing::give_along`, `Standing::least_side`. Belts: `Standing::give_to_belt`.
- Non-negative terms asserted where each is formed: `JointStrength::translation_resistance`.

## Deviations, and where the design is wrong about the code

1. **Counters not built.** Pricing is a pure function of `Standing` and `Scratch`; no `Stages`
   handle reaches it, and its only caller is `breakage/bounded.rs` (lane 2's file). Adding the
   `Work` rows or a scratch tally without the one recording call there is dead code
   (never-constructed variants, never-read fields), red under clippy `-D warnings`. Follow-up,
   after lane 2 lands: a tally in `Scratch` (pushes, ways per push, cells walked, ways dropped,
   the winner's rank), drained per worker into five appended `Work` rows by `bounded.rs` after its
   pricing region. `net/ram.rs` needs nothing: it serialises every `Work` row by name
   (`Stages::take_counts`). The counts below stand in until then.
2. **"Strict `>` keeps first-of-equals" is not what keeps it.** First-of-equals is kept by
   selection: old `:552` (`<`) and `min_by` returning the first minimum (`:590`). The drop's
   strictness changes no result: a way whose partial sum reaches the least so far has a full force
   at or above it and cannot displace it. The non-strict mutant is equivalent (flipped: green in
   the test and in both comparisons below). Kept `>` as decided.
3. **`give_along` selects by `<` where it used `total_cmp`.** Identical on forces, which are
   finite (asserted) and never -0 (each sum starts at +0, and +0 + -0 = +0).
4. The test fixture `Wall` is renamed `Owner`: it now also holds the shipped house.

Every file:line claim the design and amendments make about `bound.rs`, `bondsolve.rs` and
`bounded.rs` (`:336-345`, `:726-739`) was checked against main before building; all hold.

## Bit-identity

- **Before and after, once** (AGENTS.md: a no-behaviour-change refactor compares once and leaves
  no test behind). A temporary test dumped, per generated push, `give_along`'s and
  `give_to_belt`'s way, force, work, impulse and crossing (as bits) and cells on main's code, and
  compared them on the lane's: **identical** on 10,800 pushes (shipped house intact; the house
  worn, 25 % of joints cracked, 5 % separated, 3 % of cells fallen, random work taken; the house
  with every joint cracked and no preload; a 16 x 12 x 2 brick wall with no preload) and on 16,000
  pushes on the shipped hall (intact and worn). The harness is deleted.
- **Kept**: the test below, early drop against every way priced in full.

## Tests

`dropping_a_dearer_way_early_changes_no_yield` (`bound/tests.rs`; its doc states the invariant
and fixture). On the fixture it meets ties at the least force (2,364 pushes), ways to drop (6,680)
and belts shed by work (941). Mutants, each flipped locally:

| mutant | test | before/after |
|---|---|---|
| a belt's sides bounded by the shear-out's force | red | red (941 lines) |
| sides bounded by the shear-out rather than the least side so far | red | red (2,924 lines) |
| a side kept as least for surviving its bound, not for holding less | red | red (4,373 lines) |
| the winner's work read from the plug walked last | red | red (a panic) |
| the winner's work summed in reversed face order | **green** | red (3,308 lines) |
| a non-strict drop (`>=`) | green | green: equivalent |

The face-order mutant is invisible to the kept test by construction: both arms sum work through
the one `Standing::price`, and "no twin evaluator" leaves no other route. Only the one-time
comparison sees it, and after landing the order is no contract (a moved rounding would be an
observation). `a_shed_returns_the_cells_of_the_side_it_prices` is updated to the per-way API.

`a_plugs_price_is_its_boundary_faces_strengths_and_energies` (added in the polish pass) is the
independent witness the comparison above cannot be: a price worked by hand from the seam's own
data. Red under a boundary face skipped (145,875 N against 189,000 N) and under the opening and
shear energies swapped (8.10 J against 5.34 J).

## Work done, observed (counts on the test fixture, not time)

9,689 pushes with an open way, 49,963 ways. Pricing every way in full sums 1,799,122 boundary
terms and runs 49,963 depth folds and work sums; force first sums 1,222,637 terms (-32 %), drops
17,725 ways (35 %) early, and runs 9,689 depth folds and work sums (-81 %). Every way is still
walked. Taken with a temporary counter, now removed. Host time is the orchestrator's to price.

## Proof (commit `78196e20`)

`cargo fmt --all --check` clean; CI clippy (`--workspace --all-targets --features
dev_ui,bitprobe -D warnings`) clean; targeted tests (`construction`, `debris`,
`avian_ext::reaction_bound`, `track`, `cost`, `net::ram`) 806 passed, 0 failed, 18 ignored;
`check --no-default-features --bin overmatch-server` finishes, with two dead-field warnings in
`src/tank/model.rs` (`report_clips`; `clip`, `clip_pop_hz`, ...) that no file of this lane
touches; the whole library suite 2,898 passed, 0 failed, 53 ignored.

After the polish: fmt and CI clippy clean; the server check as above; the whole library suite
(covering the targeted readers) 2,899 passed, 0 failed, 53 ignored.

## Polish (after the six lenses)

- `Standing::work` became `Standing::price(plug, force) -> Price`: one assembly, no clash with the
  `Standing::work` field.
- `Scratch::opens` owns the reset and the lean gate for `ways` and `give_along`.
- `Plug::slide` documents its zero before the walk.
- `translation_resistance` asserts finite as well as non-negative, with a message true for NaN.
- The `ties` count is now ties at the least force (two ways of equal least force, different
  yields), the case selection's first-of-equals decides.
- The reviewer's witness formula was right: the four top-course cells pushed up open their 1 m by
  0.25 m bed in tension and slide their two 0.2 m by 0.25 m end heads; the walk takes no other
  cell (nothing above, and an up slide does not close a head joint).
- `.agents/lenses/backlog.md` gains `destruction-51` (below).
- Before and after compared again on the house and hall pushes: identical. Harness deleted.

## Backlog

`destruction-23` (`bound.rs::Price::spent`: the exact comparison has no witness) stays: this lane
promises no behaviour change and does not touch `Price::spent`; the witness fixture is its own
testing task. `destruction-51` is added: `translation_resistance`'s `bearing` has one caller,
passing `0.0` (pre-existing, logged and left).

## Unverified

- Time on the host, and how much of the 17 ms spike the saving reaches (the walks remain).
- The hall's collapse states: only synthetic worn states were compared, not the profile's late
  ticks.
- A NaN lean or force: reasoned, not exercised (a NaN lean opens no way before and after, by the
  same `lean > 0.0`).
- The counters (deviation 1).
