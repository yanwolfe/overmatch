# Broken ends drawn: timber slice 2 (#436)

Scope: the game's building-destruction model, game state only. View only (ADR-0014): no
collider, law or wire change. Spec: `.agents/scratch/timber-fracture-design-2026-12-11.md`,
section 1 ("the read") and section 7, item 2. Code: `d313bea02` on `park/plank-r2-lane`, ported
unchanged onto plank slice 1 (`94f5da184`); slice 3 of the plank premise's F1
(`.agents/scratch/plank-fracture-premise-2026-12-12.md`, section 4).

## What landed

`assets/materials/fracture.ron` gives each visual one of two forms. `brick` stays `Rough`, with the
same field and the same breaks as before (DERIVED from the code; its pier's frame cost is
unchanged). `dark_planks` (Wood and the three green woods) is `Torn`:

- **Only an end tears.** An end is an open cut face square to the element's grain
  (`ON_PLANE_MIN_COS`, about 8°). A lengthwise split, such as fir_1's shards, draws bare.
- **Matter moves along the grain alone.** At a point `p`, the shift is
  `A·(2·noise(u·p/T, v·p/T, g·p/R) − 1)` along `g`. `T` is the member's thickness: its hull's
  least width across the grain. `A = tear·T`, and `R = 8A`.
- **One Taste.** `tear = 4` thicknesses either way. The tooth width across the grain is `T`
  itself, so the tear's whole size follows the member, as the VFX doctrine asks.
- **Two Resolution constants.** `TORN_REACH = 8` (code) is the fade and the along-grain lattice
  in amplitudes. It keeps any length along the grain at over half its length (DERIVED: noise 2/8,
  reach 1/8, hull fade 1/8). `TORN_PITCH = 0.25` sets edge samples a quarter thickness apart. An
  edge along the grain draws only its ends.
- **The collider keeps the square end.** Points stay on the element's hull planes.

## Decisions taken

- **Fields resolved at load.** Each element's field is resolved once at load, beside its layout
  (`ConstructionKind::relief`, `view::Reliefs`). A torn visual on an element with no grain is
  refused there, naming the element. Thickness is the least width of the hull's shadow along the
  grain, with no angle threshold, so no grain direction needs a refusal.
- **The fold gate reads possible breaks.** It considers only the breaks a form can draw, so a
  point no possible break reaches stays put. This keeps fir_1, which has no ends, passing.
- **New gate certificate (needed).** A point lying apart from an edge across their largest shift
  is clear of it. The edge-line tests alone refused wall_boards at chunk 7 (the 100 × 125 mm sill,
  `A` = 0.4 m) at the shipped tear (MEASURED). Its faces never fold, since every point moves along
  one direction. The certificate is sound for any shift and only passes more faces.
- **Test fixture.** `bare_house` lays its spruce walls' grain level and diagonal to every wall, so
  no wall cut is an end and the walls still draw bare.
- **τ stays 4 after the stills.** At 20 m the tooth width is one thickness, about 1.6 px for a
  25 mm board (DERIVED, 65 px/m). A larger τ would lengthen spikes thinner than two pixels rather
  than make them read.
- **Ported whole.** The four files are `d313bea02`'s, which no commit on main or in plank slice 1
  touched since its base; the design doc takes its two passages. The report's costs are measured
  again on this lane, both columns; its stills and mutants are the park lane's.

## Budget and cost

Budget: 1.0 ms for a snapped board's frame (its section's cached rebuild plus its piece). That is
an eighth of a 120 fps frame, beside the brick's fresh section at 1.09 ms.

MEASURED on this lane: `edit` profile, best of five, the cost test run alone; square ends at plank
slice 1 (`94f5da184`), torn ends with this port. Case: wall_boards board_6 with its middle chunk
gone.

| | square ends (before) | torn ends (after) |
|---|---|---|
| section, fresh | 264 tris, 0.116 ms | 536 tris, 0.290 ms |
| section, cached rebuild | 0.008 ms | 0.182 ms |
| piece | 12 tris, 0.002 ms | 284 tris, 0.181 ms |
| **snapped board's frame** | **0.010 ms** | **0.363 ms** (within budget) |
| post_1 snapped, frame | 0.007 ms | 0.086 ms |
| house_1 pier (brick) snapped, frame | 0.839 ms | 0.833 ms (unchanged path) |
| fold sweep at load: wall_boards / house_1 / hall_1 / fir_1 | 1.53 / 14.68 / 75.48 / 0.00 ms | 40.92 / 11.48 / 79.74 / 0.00 ms |

The park lane measured the same within 0.01 ms a frame and 2 ms a sweep. The server resolves
kinds too, so it pays the sweep once at startup: about 40 ms more across the shipped kinds.

## Stills

The stills are kept outside the repo; the owner has copies. There are five, all 1920×1080 with
labels burned in, taken on the park lane, whose relief code this port carries unchanged. They show
the wall_boards fence after a 0.2 kg charge, one board snapped between two posts: before and after
from 20 m and from 3 m, and the 20 m box enlarged 6×, before above after.

My read: at 3 m both ends of the gap are torn into teeth along the grain, the core showing. At
20 m the hole's ends are ragged by 2–4 px where they were straight. That reads as broken rather
than cut, but it is small. The owner's 20 m call is the open kill line.

## Checks

- **Kill lines.**
  - No fold at the shipped tear: every shipped construction passes the gate.
  - The redraw is within budget.
  - The owner's 20 m read is pending.
- **Mutants, run once on the park lane.**
  - Every open face tears: fir_1 is refused at load (chunk 8), so every library test fails.
  - The tear is held in fixed metres: `a_torn_end_moves_along_its_grain_by_its_member_s_size`
    fails at half size.
- **Gates on this lane.**
  - fmt check and CI clippy: clean.
  - `construction`, `debris` and `headless_test` with `doc_citations`, `flow_boundary`,
    `net_boundary` and `ui_ascii`: 414 passed, 19 ignored.
  - The server-only check passes. Its two warnings are already on main, in `tank/model.rs`.
  - No replicated type changed, so there is no `PROTOCOL_REV` bump.

## Observations

- **More timber tears.** Every `dark_planks` element now tears at an end: house_1's and hall_1's
  roof boards and wall plates, as well as the fence.
- **Teeth scale with the member.** The fence's 100 mm sill tears up to 0.4 m either way, and a
  25 mm board up to 0.1 m.
