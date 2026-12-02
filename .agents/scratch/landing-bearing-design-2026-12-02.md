# Landing bearing design, 2026-12-02

Subject: the game's building-destruction model, game state only. A felled house is a group of
brick, timber and board chunks joined by bonded joints; this note is about how the game reads the
forces on such a group. It is a design on paper. Nothing was built and nothing was run.

Inputs: `.agents/scratch/resting-shell-overload-diagnosis-2026-12-02.md` ("the diagnosis"),
`.agents/scratch/release-and-blow-measurements-2026-12-02.md` ("the measurements"),
`.agents/scratch/capacity-rerun-2026-12-02.md` and `.agents/scratch/capacity-runs-2026-12-01.md`
("the capacity runs"), the code on `main`, and the vendored Avian under
`vendor/avian3d-0.8.0-overmatch/`.

Labels: MEASURED (the report and table it comes from), DERIVED (inputs and arithmetic shown),
CLAIMED (recalled from a textbook and not checked in this session, which had no web access; check
it before it enters a design doc). Effort is in review rounds and measurements.

## 1. The answer

**What is wrong.** The game judges a fallen piece of a house by asking "which forces press on it,
and where". In four places it asks the wrong thing.

1. **Where a resting piece bears.** The physics solver holds a piece up with a handful of contact
   points. Only the total push is real; how the solver shares it between points is an accident of
   its arithmetic. The game reads each point as if the ground pushed exactly there. So a 21-tonne
   shell lying still reads as balanced on two to six bricks, and hundreds of joints metres away
   read as overloaded.
2. **A supported piece is read as weightless.** One tick after a piece comes loose, the law that
   judges moving pieces treats it as falling freely, although the ground is already holding it. A
   tiny spin then pulls open every joint that only weight was holding shut.
3. **Bricks that start inside the ground.** On a slope the ground cuts through the lowest bricks.
   The game keeps a brick with the building unless its centre is under the ground, so some bricks
   start up to 23 cm inside the ground. Nothing notices while the house stands. When the house
   comes loose, the solver pushes them out hard.
4. **A gentle bump reads a far wall as overloaded.** The game solves a piece in two steps: first
   the walls as stiff blocks, then the bricks inside each wall. What the first step hands the
   second does not add up to what a solid wall would carry. A walking-pace bump then reads joints
   six metres away at 45 to 75 times the stress the whole bump could put there.

**What changes.**

1. The game reads from the solver only what is real, the total push and its turning effect from
   each neighbour, and works out where it lands by letting the ground give a little under it, as
   soil does. A piece then bears on all of its underside that can reach the ground, more where it
   sits lower.
2. The law for moving pieces hears that same support, so a piece on the ground carries its weight
   through its joints, as a standing house does.
3. A brick the ground reaches into belongs to the ground. It stays put as a low stub when the house
   falls.
4. The far-wall reading is not fixed yet. This note states the truth any fix must meet (a cut
   through a solid wall carries the wall's stress, whichever step solves it, and a bump never
   stores more energy in a piece than it brought) and orders the one count that says where inside
   the law the error sits. Its fix is designed after that count (section 6).

**What a felled house will do.** A shell that has come to rest stays as it is until something
strikes it. A bump cracks it near the bump, and a little where it bends most. A wall that topples
flat still breaks up across its face, and a piece that falls a storey still shatters where it
lands. The same situation gives the same cracks whatever else is on the map. On hard paving a
fallen shell that bridges a hollow still cracks where it bridges, because hard ground does not
give.

**One question for the owner** (the only visible change that is a choice): *when a house on a
slope falls, should the lowest bricks that the ground cuts into stay put as low stubs in the
ground, instead of leaving with the falling wall?* Recommended: **yes**. The larger alternative,
flattening the ground under every building, is a map change and its own design (section 5.7).

## 2. The four truths at a glance

| Part | Truth | One change with | Decided by |
|---|---|---|---|
| A. The seat | A rigid body gives each neighbour only a total force and moment; where they land is set by how the two sides give | B | counts C1, C3 |
| B. The supported group | A group's internal field comes from every force on it, its support included | A | counts C1, C3 |
| C. Burial by hull | Matter the ground reaches into is the ground's; no body starts inside another | alone | the owner's yes, census C4 |
| D. The blow inside a part | A cut through continuous matter carries the continuum's stress whichever level solves it; a blow stores no more strain energy than the collision holds | alone, after A+B | count C2, then its own design pass |

Order: the counts first (one offline lane), C in parallel with them, then A+B, then D.
Nothing waits on the measurement lane.

## 3. Part A: the seat

### 3.1 The truth and its form

**Truth.** A rigid body gives each touching side only a resultant force and moment; the spread of
that push over the touching underside is set by how the two sides give way and by the gap between
them.

**Form.** A Winkler bed with no tension and a gap (Winkler 1867; the no-tension footing of any
foundation text, CLAIMED). Per touching side, one small solve in three unknowns.

For one side (one other body) of one moving group in one physics step:

- Seat axis `n` (unit): the direction of the side's summed normal impulse. In-plane coordinates
  `(x, z)` about the foot of the group's centre of mass on the plane through it across `n`.
- Candidates `j`: a position `(x_j, z_j)`, an area `A_j` (m²), a gap `g_j ≥ 0` (m), a bed slope
  `k_j` (Pa/m).
- Law: pressure `p_j = k_j · max(0, d + a·x_j + b·z_j − g_j)` (Pa). The three unknowns `(d, a, b)`
  are the seating approach (m) and its two tilts (rad).
- Solve: `Σ p_j A_j = N`, `Σ p_j A_j x_j = M_z`, `Σ p_j A_j z_j = M_x`, where `N` (N) is the
  side's normal force and `M_x`, `M_z` (N·m) its moment across `n`, all three the solver's
  impulse wrench over the step divided by the step.
- The solution is the minimum of `Φ = ½ Σ k_j A_j max(0, ·)² − N d − M_z a − M_x b`, which is
  convex, so the pressures are unique. A semi-smooth Newton on a 3×3 system finds it.
- Tangential part: the side's tangential force (two components) and its twist about `n` are
  spread in proportion to the pressure, `t_j = w_j (s + c · n × r_j)` with `w_j = p_j A_j / N`,
  from one 3×3 linear solve for `(s, c)`. Friction in proportion to pressure is Coulomb's form
  and is exact when the seat slides; at rest it is a StandIn for the shear distribution, which no
  state determines.
- Exact constants of the form: none. Two closed-form reductions the tests use. With every gap
  zero and no lift-off the solution is Navier's `p = N/A ± M c/I`, with no `k` in it. A rectangle
  `L × b` loaded outside its middle third at eccentricity `e` lifts off and peaks at
  `p_max = 2N / (3 b (L/2 − e))`.

**Inputs.**

| Input | Unit | Job label | Source |
|---|---|---|---|
| Side wrench `(N, M_x, M_z)`, tangential force, twist | N, N·m | state, read from the solver | `ContactTransfer.impulse` and `.point`, summed per side (3.3) |
| Candidate positions | m | state | the group's pose and each chunk's hull (`kind.layout.blocks[c].points`) |
| Gap `g_j` | m | state | the separation the step would leave open: `max(0, separation − closing speed × step)`; terrain from `HeightGrid::height_at`, another body from the constraint point's `initial_separation` |
| Area `A_j` | m² | Derived | the chunk's area facing the side, `volume / extent along n`, shared evenly by its candidate vertices; a StandIn for the touching polygon (the form the offline `bearings()` already uses) |
| Chunk bed slope `E / l` | Pa/m | Derived | the chunk's modulus over its half-length `cbrt(volume)/2`, the same half-length `bondsolve`'s `Edge` takes; one owner |
| Ground bed slope | Pa/m | as its data row is labelled | `1 / softness`: the ground's first-loading pressure–sinkage slope (section 3.7) |
| A body with no stiffness data (a hull) | — | StandIn | rigid, as `Contactor::RIGID` already reads it |
| Newton iteration cap | count | Resolution | the active set changes a finite number of times; a cap that is reached is a bug and panics |

A side's `k_j` is the two slopes in series, `1/k_j = 1/k_own + 1/k_other`. Brick's own slope is
86 GPa/m (DERIVED: 8.6 GPa over 0.1 m), so against soil the ground decides, and between two brick
bodies only touching points bear: the same law, no branch.

**Why the gap is clamped at zero.** An overlap in the solver is its soft contact's sag under
load, which follows the solver's own split. Read as geometry it would bring the split back in. A
point in overlap is touching, gap zero.

**Candidates.** Against the terrain: the lower hull vertices of every chunk of the group with no
group chunk under it, since the terrain's height is known everywhere. Against another body: the
step's constraint points, since another body's surface is known only where the narrow phase
measured it (its reach is `NarrowPhaseConfig::contact_tolerance`, 0.02 × the length unit in the
fork). Both are the same rule, "every place the seat could close", with the gap read from whoever
knows it. The terrain needs the wider set because it is the one side that gives by centimetres.

**One spread for press and blow.** The side's whole step impulse is spread once. Each patch's
share then splits as today: the part that stops a closing motion past the rest speed is the blow
(`min(effective mass × closing speed, share)`), the rest is the press. The effective mass and the
closing speed at a patch are functions of the body's state. So the blow's place and the landing's
energy `½ Σ |J| v` become functions of state too. Today they are not: house_0025 read 2.23 J and
29.74 J for the same resultant (MEASURED, diagnosis 2.5).

### 3.2 Where it enters the code

- `src/contact_transfer.rs`: `ContactTransfer` gains `gap` (m, ≥ 0), from the constraint point's
  `initial_separation` and `normal_speed`. The builder checks that `ContactTransfers::groups()`
  yields every constraint point, zero-impulse ones included: they are candidates.
- `src/debris/crumble.rs`:
  - a new function owns the seat: per group, per side, the wrench, the candidates and the solve,
    returning each chunk's impulse and point of action;
  - `landings()` builds `Patch` and `Press` from the seat's per-chunk shares;
  - `touches()` and `crumble()` keep their meaning.
- Deleted in the same change: each point's own `moved` as the law's input (the per-point `struck`
  and the per-point `Press` pass-through). No switch keeps the old reading.
- `src/ground_types.rs` and `assets/terrain/ground_types.ron`: the softness moves out of the
  `print` block to the ground row, as a labelled fact with two readers (the track print and the
  seat). A law must not read a number owned by a visual. The seat reads the ground at each
  candidate through the ground field the track already reads (`crate::ground_field`); the builder
  confirms that read is constant-time, and if it is not, one read at the side's centre of
  pressure is the Resolution, stated as such.
- `.agents/docs/design/construction-destruction.md`, "Crumble on landing": the law paragraph is
  rewritten when this lands. That document owns the narrative; this note is the proposal.

### 3.3 Determinacy and cost

**What is read from the solver, and why only that.** Verified in the vendored source:

- `ContactConstraint::solve`, `::warm_start` and `::apply_restitution`
  (`src/dynamics/solver/contact/mod.rs`) apply every point's impulse `p` to a body only as
  `linear_velocity ∓= p * inv_mass` and `angular_velocity ∓= inv_angular_inertia * cross(r, p)`,
  with `r` the point's anchor from the body's centre of mass. So all the points between two bodies
  move each body by exactly `Σ p` and `Σ r × p`. Two splits with the same two sums leave both
  bodies' velocities identical. The split inside a pair is therefore not a function of any body's
  state; it is set by the iteration.
- That iteration's order depends on the rest of the world. `ConstraintGraph::push_manifold`
  (`src/dynamics/solver/constraint_graph.rs`) puts each manifold in the first colour neither body
  already uses, in arrival order, with static pairs filled from the last colours and an overflow
  colour solved on one thread. More bodies in the world change a shell's colours and so its sweep
  order. This is consistent with house_0025's two drives; it was not traced (INFERRED).
- `ContactNormalPart::solve_impulse` (`contact/normal_part.rs`) clamps the accumulated normal
  impulse at zero from below. So a side's normal resultant is a non-negative combination of its
  points, and its centre of pressure lies inside the plan hull of those points. The candidates
  include those points' chunks' vertices, so the bed's solve always has a solution.
- `ContactManifold::prune_points` (`src/collision/contact_types/mod.rs`, called from the narrow
  phase) keeps at most four points a manifold. The solver's sample of a flat seat is sparse by
  construction.

**How determinate the side wrench is.**

- One touching side (a shell on the ground, the measured case): the side's wrench is the body's
  momentum change over the step less its applied forces. That is a function of the body's state
  before and after the step (`the_reading_is_the_momentum_the_solver_moved`; residual 0 N,
  MEASURED, diagnosis 2.1).
- Several sides: their sum is determinate the same way. The split between sides is determinate
  only where the support is statically determinate. Otherwise it is the solver's, and the design
  reads it as it is: a StandIn for the pile's own compliance, named in the code. Section 9 says
  what would measure it and section 8 the truer form that was left out.

**Cost.** Per side, each Newton step is one pass over the candidates into a 3×3 system.

- Terrain candidates: one height lookup per chunk centre to discard chunks out of reach, then the
  hull vertices of those near. About 900 lookups and 2,000 vertex transforms for a whole shell,
  some 150,000 scalar operations (DERIVED, at about 50 operations each).
- Against a landing that cracks nothing, 1.0 M scalar operations (DERIVED in the design doc,
  "Crumble on landing"), that is about 15 %, and it is paid once a landing, not once a pass.
- Per tick it runs for each awake group of more than one chunk that touches something. A
  single-chunk piece has nothing to spread and is skipped. How many of the working site's 800
  awake pieces (MEASURED, capacity re-run) hold more than one chunk is not in the capacity
  reports; the hosted read prints it, and the per-tick price is that count times the above.
- Reach: the terrain candidates start within a Resolution reach and the solve widens it whenever
  the seating plane touches the reach's edge, so the reach never changes the answer.

**Parallel by ownership.** The seat is a function of one group's transfers, pose, velocity and
hulls, and of the immutable terrain grid and ground table. It runs one group a task, before
`apply_deposits`, into a tick-scoped result that the owner's law and the landing both read. It has
no effect between owners. Two groups in one collision each spread the same pair wrench over their
own chunks, so the totals stay equal and opposite. It builds nothing that outlives the tick
(ADR-0014) and runs on the authority alone (ADR-0037).

### 3.4 What a player would see

| Situation | Expectation | Absurd ends |
|---|---|---|
| A shell at rest on soil | It stays as it came to rest. None to a handful of joints crack over a minute. | Hundreds of joints cracking metres from any contact while it sits still (today: 247–1977 over strength, MEASURED). A shell balanced on two bricks that never cracks. |
| A shell at rest across a hollow, or on paving | It cracks along the span it bridges. | The same as on level soil. |
| A gentle knock, 0.15–0.3 m/s | Cracks near the struck chunk, none to a few tens. | No crack at any speed. The whole shell coming apart (today the presses choose the cracks, diagnosis 2.5). |
| A wall toppling flat (house_0005's wall) | It breaks up across its face into tens to hundreds of pieces. The edge that lands first breaks most. | It lands as one slab. Every brick separate. |
| A fall from a storey | It shatters at and near the landing side, more than at a knock. | It lands whole. It breaks less than at a gentle knock. |
| The same state in two worlds | The same cracks. | 5 cracks in one drive and 84 in the other (MEASURED today). |

### 3.5 How it is judged

**Before building: count C1**, on `lane/agent-a704b802ef4308b28` (the measurement lane's branch,
which holds the diagnosis's `rest_diag_offline` and its records; it never merges). Add one bearing
to `process()`: the seat of 3.1, fitted to the recorded side wrench (the records' `pts`) over the
recorded per-chunk clearances. Sweep the ground's bed slope over 0.6, 4.7, 19, 84 and 180 MPa/m
and "touching only". For each record print the engaged chunks, the peak pressure, the clearance
histogram and the first-pass cracks, on the joints as recorded and with every joint whole.

Go lines, stated now:

1. **A function of state.** At house_0025's first tick where the two drives' landings differ, the
   seat reads the same cracked set in both. Required at every slope.
2. **The cause is removed.** With every joint whole, each resting shell of the diagnosis's
   Table 2 reads a median first-pass count no larger than 25 or twice its uniform-bearing count,
   whichever is larger, at every slope the map's soils span (0.6–19 MPa/m, section 3.7). The
   uniform counts are 0, 0, 5, 20 and 20 (MEASURED); the solver's points read 729–1921.
3. **A toppling wall still breaks up.** Replayed at house_0005's wall's landing ticks, the seat's
   first-pass cracks are at least a third of today's.

No-go: line 1 fails (then the split between sides matters and unknown 9.3 is measured first), or
line 2 fails at the shipped base ground's own slope (4.68 MPa/m). If line 2 holds at that slope
and fails elsewhere in the soil range, it is a go, and the slope where it fails is reported: the
ground's softness is then something a player can see, and its data needs a source before more
ground types read it.

**Tests the change pins** (class invariants; each names the mutant it stops):

- *The seat hands on the wrench it was given.* The patches' summed force and moment equal the
  side's, all six components. Mutant: a dropped moment or tangential part. Relied on by
  `accelerating_frame`, which removes the group's real acceleration.
- *One seat reads alike however the solver split it.* Two transfer sets with one pair wrench and
  different per-point splits give identical touches and identical landing energy. Mutant: any
  read of a point's own impulse. This is the cause-1 invariant.
- *A conforming seat reads alike on any ground.* With zero gaps the pressures are affine in
  position and equal for any slope. Mutant: the slope leaking into a conforming seat.
- *A seat only pushes.* A load outside the middle third lifts the far patches and matches the
  rectangle's closed form.
- *Softer ground bears on more of an uneven underside.* The engaged area never shrinks as the
  slope falls. Mutant: a gap or slope with the wrong sign.
- *A point seat presses at its point,* and a line seat carries no moment across its line.
- Kept as they are: `one_blow_cracks_alike_however_many_points_sample_it`,
  `two_groups_colliding_spend_one_collisions_energy`,
  `a_group_spends_its_compliance_share_against_any_side`, `a_short_drop_lands_whole`,
  `a_landing_cracks_alike_at_any_physics_step`,
  `the_cracks_absorb_at_most_the_energy_the_landing_dissipated`.

No test pins a crack count, a piece count or a site's outcome.

**After building: the hosted read.** The capacity re-run's recipe, unchanged (six houses beside 30
tanks). Read against its MEASURED numbers:

- the one site that still comes apart: about 800 pieces awake for 34.4 s at about 25 ms a tick
  (bar 18.75 ms, budget 31.25 ms);
- the felling tick: about 40 ms a house;
- the landing stage: mean 1.3 ms, peak 13.7 ms (capacity runs, 2026-12-01).

The price is that site's awake piece-seconds and its tick. Expected: fewer pieces awake for less
time, and a landing stage within 15 % of today's. Absurd: the toppling wall no longer breaks up;
or the same 800 pieces for 34 s. Either is reported as an observation and points at a wrong truth,
never at a number to move.

### 3.6 How it fails

- **A shell on two unlike sides** (half on soil, half on a brick stub). Each side spreads its own
  wrench by its own slope: soil gives, brick does not. The share between the two sides is the
  solver's (3.3). The law reads it; it is not a function of state where the support is redundant.
- **A point or edge contact.** One point: the solve returns the side's force at that point. An
  edge: the unique split along the line. The shell really is concentrated there, and it cracks as
  a real one would.
- **A piece on a piece.** Stiff on stiff: only touching points bear, linearly. One limit is named,
  not hidden. Between two moving bodies the game's contact reduction
  (`src/avian_ext/contact_reduction.rs`) keeps a flat seat's outline and drops its interior
  points. The seat then spreads over the outline's chunks only. For a large piece lying flat on
  another large piece that is too few chunks. The remedy, if a count shows it matters (9.5), is
  that the reducer publishes the points it removes; no rule on the piece.
- **A tank on a pile.** The hull is one more side of each piece it touches, rigid by the existing
  StandIn. Its weight reaches each piece as the solver shared it. Single-chunk rubble has nothing
  to spread. A multi-chunk piece under a track spreads the hull's push over its touching points.
- **A sloping or ridged seat.** The seat axis is the side's own normal resultant, so a slope needs
  no case. Across a ridge the three unknowns still fit one plane; a seat that wraps a ridge
  sharply is read as flat across it (a limit of the three-unknown form).
- **A body the ground cannot carry on the area it has** (a tall piece on one brick). The bed has
  no pressure cap, so it reads a high pressure on that brick. That is the true reading of a
  concentrated load on an elastic bed, and too high for soil that would fail under it (9.6).

### 3.7 What the unknown ground stiffness does

From the form, the ground's slope enters only through one length, the **conforming length**
`ℓ = p / k`: the sinkage under the mean bearing pressure. Underside relief smaller than `ℓ` is
bridged and bears; relief larger than `ℓ` carries nothing.

- **A conforming seat** (relief ≪ `ℓ`): Navier's linear pressure, with no `k` in it. The design
  is exactly insensitive.
- **A rough seat** (relief ≫ `ℓ`): the body bears on its few lowest points, alike for every stiff
  ground. Insensitive again, and concentrated.
- **Between**: for relief spread evenly up to `G` over `n` chunks of area `A`, the engaged count
  is `√(2 N n / (k A G))` (DERIVED from the law). It falls as `1/√k`.

Numbers, at the level fixture's weight 214,932 N on 80 base chunks of 0.0443 m² (MEASURED,
diagnosis Table 3; 3.54 m² / 80), mean pressure 61 kPa, with `G = 0.4 m` taken as an illustration
(ASSUMED; the measurements report born overlaps to 0.23 m and site relief of −0.54 to +0.66 m; C1
prints the real histogram):

| Ground | Slope `k` | `ℓ` at 65 kPa | Engaged chunks | Peak pressure |
|---|---|---|---|---|
| Soft mud (softness 1.6 mm/kPa) | 0.625 MPa/m | 104 mm | 56 | 0.17 MPa |
| Base sandy loam (0.2138 mm/kPa) | 4.68 MPa/m | 14 mm | 20 | 0.48 MPa |
| Firm dirt (0.0534 mm/kPa) | 18.7 MPa/m | 3.5 mm | 10 | 0.95 MPa |
| Elastic half-space, `E` 30 MPa, whole footprint | 19.8 MPa/m | 3.3 mm | 10 | 0.98 MPa |
| Elastic half-space, `E` 30 MPa, one chunk's face | 178 MPa/m | 0.37 mm | 3 | 2.9 MPa |

All DERIVED: `k = 1/softness` from the values in `src/ground_types.rs`; the elastic rows from the
rigid punch `k = 2E / (π a (1 − ν²))` with `a` the equal-area radius (1.06 m and 0.118 m), `E` and
`ν` the two Unknown values in `physical_laws.ron`. The last row reproduces the solver's own
reading (peaks 1.7–4.3 MPa on 3–7 chunks, MEASURED): rigid ground is what the solver models.

The diagnosis's Table 3 gives the cliff: 16 or more bearing points crack nothing, 8 crack 3, 4
crack 226 (MEASURED). So:

- Across the map's soils the engaged count stays at or above about ten, on the safe side of the
  cliff. The count of engaged chunks moves by a factor of five; the outcome is expected not to.
- At the stiffness of an elastic half-space read at one brick's scale, or on paving, the shell
  bears on a few chunks and cracks. That is true of hard ground and is what the game does today
  everywhere.

**Decision.** The seat reads the ground's first-loading pressure–sinkage slope, the plate-test
fact the game already holds for each ground (Bekker's relation, linearised as `softness`). It does
not read the elastic modulus the blow reads. A body settling onto soil follows the soil's
first-loading curve, which includes the soil's yielding; the elastic modulus describes a fast,
small, recoverable push. They are two facts with two jobs. The diagnosis's statement that the bed
depends on the modulus "only weakly" holds for a conforming seat only: with the elastic modulus
the conforming length is 0.4–3 mm, and a felled shell's underside is not flat to 3 mm.

**The honest limit.** The softness values are DERIVED from a CLAIMED Bekker fit
(`src/ground_types.rs` header), so the input is of Unknown grade. C1's sweep says whether the
outcome crosses the cliff anywhere in the range. If it does not, the unknown costs nothing. If it
does, the ground's softness is a variable a player can perceive, and it needs a sourced value.

## 4. Part B: the supported group

### 4.1 The truth and its form

**Truth.** A group's internal field comes from every force on it, the push of what it rests on
included; a supported group is not weightless.

**Form.** D'Alembert's principle, as `accelerating_frame` already states it: the internal field
of a free body is that of its applied forces with its rigid acceleration removed. What changes is
the list of applied forces, which gains the seat's presses. With a seat that carries the weight,
the removed acceleration is `g` upward and the field is the standing field under gravity. No new
number.

Today's reading, for scale: the first moving owner's law reads spin 0.037–0.072 rad/s with
gravity cancelled and no contact, and separates 319–366 joints (MEASURED, measurements Tables 1.2
and 1.4).
At 5 m from the axis that spin pulls at 0.007–0.026 m/s², under 0.3 % of gravity (DERIVED,
`ω² r`). Any pull opens a push-only joint that nothing presses (`IDLE` is 1e-9 of the weight), so
with the weight missing, it opens them all. Replayed with zero spin it separates none (MEASURED).

### 4.2 Where it enters the code

- `src/construction/breakage.rs`: `apply_deposits` hands a moving owner its seat's presses as
  sustained sources (`OwnerInputs` gains them; they enter `run_laws` beside the field loads, as
  `Load`s with `press` set and no `blow`, so `field_blows` still moves the body by fields only).
  A moving owner with a seat this tick runs its law.
- `src/construction/fracture/parts.rs`: `Assessment::advance` is unchanged; it already sums
  `press` into the sustained column. `Assessment::landing` takes the group's spin and passes it
  to `loads_of`, where today it passes zero. One field, read alike by both entries.
- Schedule: the seat's system runs in `LawSet` before `apply_deposits`. The contacts it reads are
  this tick's: `PhysicsPlugins::default()` runs the physics in `FixedPostUpdate`
  (`vendor/.../src/lib.rs`, `Self::new(FixedPostUpdate)`), and `LawSet` runs after
  `SimPhase::ProjectileMarch`, which is ordered after `PhysicsSystems::Writeback`. A group
  released at tick T is first stepped and first judged at T+1, with its contacts in hand.
- Deleted in the same change: the reading of a moving group in contact as a free body with no
  contact source. No flag keeps it. A group touching nothing keeps today's reading, and it is
  the right one: in free flight a spinning group's unpressed rests do open.
- Design doc: "One assessment path for fixed and moving chunk groups" and "Bodies in contact"
  state that a moving group's law hears fields and spin only. That sentence changes: it also
  hears the sustained part of its seat. A standing construction still hears no contact
  (`a_standing_structure_hears_no_contact` stays).

**Why A and B are one change.** They share one input. A alone leaves the weightless separation at
T+1. B alone hands the owner's law the solver's point split, at the part level, every tick.

### 4.3 Determinacy and cost

The owner's law reads the seat (3.3), the body's spin and the fields: all the group's own state.
It runs inside the owner's task of `apply_deposits`' parallel evaluation, as today, and commits in
entity order.

Cost: a seated moving owner solves its part graph each tick it is awake, because the seat's
presses move by more than `LOAD_TOLERANCE` (1e-5) from tick to tick (the push is 0.95–1.05 of the
weight in 99 % of records, MEASURED). The part graph of a shell is tens of parts, a 6-unknown
block each; an owner with one part has no unknown and solves nothing. Kernels run only at holes,
as today. Expected under 0.1 ms a tick at the heaviest site (DERIVED from those sizes); the hosted
read confirms it.

### 4.4 What a player would see

- **At release.** A shell that comes loose while resting on its base stays closed along the faces
  its weight presses. Believable: it leaves as one piece, or as the pieces its cracks had already
  made. Absurd: every loose-laid face opening one tick after release (today, 81 rests at each
  site, MEASURED); or pressed faces that never open when the shell tips.
- **At rest.** The owner's law now judges a resting shell's part-level joints under its weight
  every tick, unpaid, as it does a standing house. A shell whose joints are whole reads like a
  standing house and cracks nothing (the standing house's largest ratio is 0.768, MEASURED). A
  shell with many joints already cracked goes on settling where a cracked seam cannot carry the
  weight above it, one stage a tick, as a standing building in that state would. This is the
  intended reading, and it is a change: today those joints are judged only in a landing and paid
  from its energy.
- **Gentle knock, toppling wall, fall from a storey.** As in 3.4. A tumbling piece's landing now
  reads its spin too, which matters only at fast spin.

### 4.5 How it is judged

**Count C3**, on the same branch: extend `release_birth`. Replay the first moving owner's law at
T+1 with the seat's presses as sources and the recorded spin, on the shell as released and with
every joint whole.

Go line: the supported reading separates no joint that the seat's field presses, on either state.
Expected: no more than the zero-spin replay's count (0, MEASURED) plus joints listed by cause
where the weight's own field opens them. A count near today's 319–366 is a no-go and means the
presses do not reach the interfaces, a defect to find before building.

Tests the change pins:

- *A supported group reads its weight.* A moving group at rest on a seat reads the interface field
  the same chunks read standing on the same supports. Mutant: gravity cancelled with no contact
  source. Relied on by every verdict on a resting group.
- *Spin alone opens no face that weight presses,* and the same spin in free flight opens it. The
  test reads `IDLE` from its owner.
- *The landing and the owner's law read one field.* For one state and one set of sources the two
  entries' part-level fields agree. Mutant: one entry dropping the spin or the presses.

Hosted read: the same run as 3.5.

### 4.6 How it fails

- **Two unlike sides, a point, a piece on a piece, a tank on a pile.** The owner's law takes
  whatever the seat returns; its failures are the seat's (3.6).
- **A group struck in the same tick.** The owner's law takes the sustained part only. The blow is
  the landing's, with its energy. The two never judge the same force.
- **A group resting on a standing construction.** The moving group reads its seat on the standing
  element. The standing element still hears no contact, an accepted price the design doc already
  names.
- **Sustained overload inside a part.** For a moving group it is judged only when a landing runs
  its kernels, as for a standing part it is judged only at holes. This design leaves that as it
  is and names it (9.7).

## 5. Part C: burial by hull

### 5.1 The truth and its form

**Truth.** Matter the ground reaches into is the ground's; no body starts inside another.

**Form.** A geometric predicate, no law: a chunk is buried when any point of its hull lies under
the ground surface by more than the pose's resolution. Today `Site::covers` asks only whether the
centroid is under. Because the terrain is piecewise linear, the hull's lowest clearance occurs at
one of three kinds of point: a hull vertex, a terrain node inside the hull's plan, or a crossing of
a hull edge and a terrain cell edge in plan. That is the corner set
`src/avian_ext/solid_ground.rs` already enumerates for contacts.

Input: one Resolution number, the depth below which an overlap is rounding. Proposed 1 mm:
positions near the map's edge are spaced 0.06 mm apart in `f32` (DERIVED: 2⁻²⁴ × 1024 m), and an
overlap of 1 mm is pushed out at 0.014 m/s (DERIVED: the 13.98 1/s rate of the measurements'
Table 2.2 × 1 mm), a tenth of the 0.15 m/s rest speed. It decides only "touching" against
"inside".

### 5.2 Where it enters the code

- `src/construction/breakage.rs`: `Site::covers` takes the chunk's hull, and `Live::sited` passes
  it. Everything downstream (`kind.structure.buried(...)`, the per-site `Assessment::at_rest`)
  already exists for a site whose buried set differs from the design's.
- The corner enumeration has one owner, shared with `solid_ground`, over `HeightGrid`. The
  one-surface invariant of `src/terrain_grid.rs` is what lets the spawn-time predicate and the
  collider agree.
- Deleted in the same change: the centroid predicate.
- Clients derive the buried set from the same data, so the builder bumps `PROTOCOL_REV`.
- ADR-0014 holds: the buried set is built at spawn, from data.

### 5.3 Determinacy and cost

The predicate reads the placed pose, the hull and the grid, all data. It runs once at spawn, a few
dozen height lookups a chunk. Nothing runs per tick. The solver fact it removes, verified:
`bvh_broad_phase.rs` skips pairs of two static bodies, so a standing building and the terrain
never meet in the narrow phase, and an overlap is first seen on the tick after release.

### 5.4 What a player would see

When a house on a slope falls, the lowest bricks that the ground cuts stay where they are, as a
low ragged footing. Per house, 35–51 more chunks stay (MEASURED, measurements Table 2.1: the kept
chunks that start inside the ground).

Believable: stubs no taller than a course along the uphill side. Absurd: a tall post, a door frame
or a long board held rigidly because one corner dips into the slope; or no footing at all on a
house dug half a metre into a hillside.

The release no longer starts with a push. Today a shell born 0.22 m inside the ground is pushed
out at 3.1 m/s, just under the solver's 4.0 m/s clamp (DERIVED, measurements Table 2.2's notes:
13.98 1/s × 0.22 m).

### 5.5 How it is judged

**Count C4**: the measurement lane's `site` lines already hold every chunk's centroid and hull
clearance at each placed pose. List, per site, the chunks whose hull is under by more than the
resolution while the centroid is above: count, material, and how far each rises above the ground.

Go: the owner's yes to section 1's question, and no listed chunk rising more than 1 m above the
ground. A chunk that does is listed for the owner's eye with its site. It means that site needs
the seat of 5.7, not this rule.

Tests: *no kept chunk starts inside the ground* (for a construction placed on a slope, every
unburied chunk's hull clears the surface to the resolution; mutant: the centroid predicate), and
*a chunk that only touches the ground is kept*.

Hosted read: the same run. The felling instrument deposits at every buried chunk, so its energy
rises with the buried count, by about a quarter (DERIVED: 35–51 more on 148–187 supports). The
felling tick's price moves for that reason and is reported as such.

### 5.6 How it fails

- **A chunk that dips in by a centimetre** is held as firmly as one deep in the ground. Over-firm,
  and visible only as a stub.
- **A long chunk with one corner in the slope** is held whole. C4 lists these.
- **Burial is not a contact case**: a piece on a piece or a tank on a pile never meets it. A piece
  that lands on a stub meets brick, by Part A.

### 5.7 The alternative left out

The truer statement is that the ground under a building is its seat: the terrain under each
footprint follows the foundation, so no wall is cut by a slope. That is a visible map change at
every building, with its own questions (how the cut meets the surrounding ground, who authors it).
It is a separate design and the owner's decision. Burial by hull is the small truth that makes the
wrong state unrepresentable today and stays correct if the map is later levelled.

## 6. Part D: the blow inside a part

This part is not ready to build. It states the truth a fix must meet, what is known, the one count
that locates the error, and the forms a fix could take. Its design pass follows the count.

### 6.1 What is known

MEASURED (measurements, Tables 3.1 to 3.4), for the knock on house_0074's 660-chunk piece:

- A 631.4 N·s blow at 0.278 m/s, brick on brick; Hertz peak 125.6 kN; this side's share 43.9 J of
  the collision's 87.8 J.
- The blow alone, on the piece with every joint whole, cracks 63 joints and separates 38, at a
  median 5.8 m from the blow.
- The first pass reads 1069 of the 1312 joints 4–8 m from the blow over their limits. The worst
  carry 4.9–8.4 MPa on joints of 0.007–0.06 m², all inside the far end wall's kernel.
- A continuum carrying the same blow by its own inertia puts 9–13 kPa there, and the whole blow
  through one wall's section 112 kPa (DERIVED there). The readings are 45–75 times the blunter
  bound.
- Timing does not explain it: every bending mode in the bracket responds at 0.64–1.22 of its
  quasi-static value (DERIVED there), so the quasi-static closure is right to within a factor of
  two. The opened state does not explain it: the readings stand with every joint whole.
- Given unlimited energy, the same blow's cascade spends 1164 J on 1441 cracks, 27 times its
  43.9 J. The field asks for energy the collision does not hold.

Verified in the source, and offered as the likely place (INFERRED, not measured):

- The first level's parts are rigid. `Part` is "one rigid node with six degrees"
  (`src/construction/fracture/parts.rs`), and every joint that crosses between two parts is an
  `Edge` between two rigid nodes.
- So the tractions across an interface are those of two rigid walls. Along a corner 4.49 m tall
  they vary linearly with the walls' relative motion, largest at the corner's ends, however
  flexible the walls are.
- `Graph::interface_loads` hands each crossing joint's wrench to its two chunks, and
  `Kernel::hold` then asks the flexible wall to carry them, balanced by its own rigid
  acceleration.
- A rigid first level is exact only where parts are far stiffer than their interfaces. Two brick
  walls bonded at a corner are not: the corner's joints are as stiff as the joints inside the
  walls.

### 6.2 The truths a fix must meet

**Truth 1, consistency.** A cut through continuous matter carries the continuum's stress, whatever
the cut's area and whichever level solves it.

- Form: static condensation (CLAIMED: Guyan, 1965). A two-level solve reproduces the one-level
  field exactly when the first level carries each part's condensed boundary stiffness. A rigid
  part is the limit of that stiffness for a part far stiffer than its interfaces.
- Inputs: none new. The joints' stiffnesses the law already holds.

**Truth 2, energy.** At the instant of greatest approach, the energy a collision brought is stored
in the contact and in the bodies' own flexure; a blow stores no more strain energy than that.

- As an invariant on any fix: the strain energy of the judged blows' field is at most
  `T = ½ Σ |J| v`, the collision's energy as the landing already forms it.
- As a law term, only if a consistent field still breaks the invariant: the energy-balance model
  for a low-speed impact on a flexible body (CLAIMED: recalled as Shivakumar, Elber and Illg,
  1985). With `λ` the factor on the rigid-body Hertz peaks and `U_b` (J) the strain energy of the
  group's field under its blows at those peaks: `λ^(5/3) + λ² · U_b / T = 1`. The exponent 5/3 is
  exact for a Hertz contact, the power 2 for a linear body. The left side rises from 0 to
  `1 + U_b/T`, so there is one root. It has no data number and no threshold.

Truth 2 must not be built first. An energy factor applied to a field that is wrong would scale
the error down and hide it.

### 6.3 The forms a fix could take

Not chosen here; the count chooses.

- **One level for a struck group.** The group's whole chunk graph as one `Kernel`. Exact for the
  chunk model. Cost on the one-house schedule (DERIVED counts of one run, design doc, "Crumble on
  landing"): 25–35 M scalar operations on the collapse's impact ticks against 6.4–7.6 M today.
- **Condensed parts.** The first level carries each part's boundary stiffness, taken from the
  part's own kernel factor. Exact, two levels kept. Cost unknown: one kernel solve for each
  boundary degree of a part.
- **The energy-balance peak,** if and only if the consistent field stores more than `T`.

### 6.4 Determinacy, cost, where it runs

Every form reads the group's own joints, state and blows, which Part A makes functions of state,
and runs inside the landing's own task. The costs are those of 6.3; the count prices the two
exact forms on the measured knock.

### 6.5 What a player would see, whichever form is built

- **A gentle knock.** Cracks near the blow, and a few where the whole piece bends most.
  Believable: none to a few tens. Absurd: 63 joints cracked at a median 5.8 m from a 44 J share
  (MEASURED today); or no crack at any speed.
- **At rest.** No change; Part A and Part B own the resting state.
- **A wall toppling flat, a fall from a storey.** Still a breakup: those landings bring kilojoules,
  and the truth removes only stress that no energy stands behind. Absurd: a storey fall that
  cracks less than today's gentle knock.

### 6.6 How it is judged

**Count C2**, on the same branch, for the measured knock with the blow as the only source, on the
piece with every joint whole and, beside it, as landed:

1. **A one-level reference.** The whole piece as one `Kernel` under the same blow. Print the
   by-distance table of Table 3.4 and the far end wall's worst readings beside the two-level
   law's.
2. **The hand-off.** For the far end wall's part: the wrenches its interfaces hand it, joint by
   joint; their sum against the wall's mass times its acceleration; the largest handed force over
   its joint's area.
3. **The section sum** (the measurements' own check): the kernel's carried wrenches across a
   section of that wall against the inertial load beyond the section.
4. **The strain energy** of the blow-only field, for both solves, against `T` = 87.8 J; and the
   scalar operations of both solves.

What each outcome decides, stated now:

| Outcome | Decision |
|---|---|
| The one-level solve reads the far wall under its limits where the two-level law reads 1069 joints over | The hand-off is the error. A design pass chooses between one level for a struck group and condensed parts, on the costs C2 printed. |
| The one-level solve reads the same far wall over its limits | The chunk graph itself concentrates the load. The design pass looks at the edge model (stiffness by joint area, the peak traction on a small joint), starting from the section sum. |
| Either solve's strain energy is at most `T` and its far joints still read over their limits | The far cracks are that field's honest reading and are paid from the blow's energy. No energy term is built. |
| The consistent field's strain energy exceeds `T` | The energy-balance peak is built on top of the consistent field. |

Tests any fix pins: *a blow never stores more strain energy than the collision holds* (mutant: a
field handed forces no energy stands behind), *one field at both levels* (for a part whose joints
are whole, the two-level field matches the one-level field of the same chunks to rounding; mutant:
a rigid part), and *a stiff group keeps its Hertz peak*.

### 6.7 How it fails

No law is chosen, so this says what the two truths require.

- **A shell on two unlike sides, a point or edge contact, a tank on a pile.** The blows arrive
  from Part A already placed. Consistency is a property of the body's own field and does not
  depend on what struck it.
- **A piece on a piece.** Both pieces obey the invariant with the same `T`. If the energy term is
  ever built, each piece would solve its own factor with the other's flexure at zero, so each
  reads an upper bound of the true common peak. That is a StandIn to name then.
- **A piece with cracked seams.** It is more, smaller parts at the first level. Whether the rigid
  first level is nearer the truth there is not known, so C2 prints the as-landed state beside
  the whole one. The whole state is the one play releases most often.

## 7. The release facts, and whether play meets the same path

**Burial at birth: in this design**, as Part C. It is a wrong state with a one-predicate truth,
and it stands apart from the reading of forces. With Part A alone the born overlap's push would
already be read mildly: the same total spread evenly cracks 3–76 joints of a whole shell against
1819–2322 on the solver's points (MEASURED, measurements Table 1.4). So A+B does not wait on C.

**The pre-opened shell: split in two.**

- Its law half is in this design: the 319–366 separations at T+1 are Part B's defect.
- Its other half is the felling instrument's own energy: about 3.6 MJ at each of 148–187 supports
  in one tick, cracking 477–511 joints by the push rule before any law of this design runs
  (MEASURED, measurements item 1). That is **left**: it is the recorder's cost, not a law's
  defect. Whether the harness should fell with a removal that deposits nothing is a separate,
  small decision (9.8). Until it is made, every count here runs on both states, as released and
  with every joint whole, and the hosted read keeps the instrument so that it compares with the
  earlier runs.

**A collapse in play meets the same path from the release on.** A round's deposit, or a hull's
push through the strength-limited contact, cracks joints; `split_groups` makes the loose group;
the first moving owner's law reads it one tick later; its landings follow. So in play:

- Part B's defect occurs for any group released while supported.
- Part C's occurs for any released group holding a chunk the ground cuts.
- Part A's occurs for every multi-chunk group at rest.

What play does not share is the instrument's deposit. A round deposits its own energy where it
strikes, not twice the crush work at every support at once. A shell released in play is born far
more whole than the instrument's, so the with-every-joint-whole counts are the nearer guide to
play.

## 8. Rejected alternatives

Rejected because they are of a banned kind:

- **A rest gate, a freeze or a forced sleep for resting shells; a strength bonus at rest; a cap
  on cracks, pieces or passes per landing; an energy floor below which a landing is skipped.** A
  threshold, a limit or a grace period added to stop a cascade.
- **Averaging the point impulses over ticks.** A decay, and still not a function of state.
- **Raising `IDLE` so a small spin cannot open a rest.** A tolerance tuned to hide the missing
  weight.
- **Zeroing a supported group's spin.** A rule on one state; the weight's compression is the
  truth.
- **Limiting the push-out speed of a newborn shell, or giving it ticks of grace.** A grace
  period; and the overlap is the wrong state.
- **A distance cutoff or a force cap for a blow's far cracks.** A limit that changes behaviour,
  with no truth behind the number.

Rejected on merit:

- **Uniform or linear spread within a fixed reach** (the diagnosis's counterfactuals). The reach
  is a number with no truth: 0.2 m against 0.5 m reads 13 cracks against 1 (MEASURED). The bed's
  sinkage replaces it.
- **The bed read from the ground's elastic modulus.** Its conforming length is 0.4–3 mm, so on an
  uneven underside it leaves the shell on the solver's few chunks (3.7).
- **A bearing-strength cap on the bed** (Terzaghi's bearing capacity). Truer at high pressure. It
  needs the soil's cohesion, friction angle and unit weight as data for each ground, and the
  first-loading slope already carries the yielding. Kept as the refinement if C1 shows peak
  pressures far above what soil can hold deciding an outcome (9.6).
- **The exact elastic half-space** (Boussinesq's influence between patches). A dense solve per
  seat per tick, for a ground whose yielding dominates anyway.
- **Compliant terrain contact in the solver** (the diagnosis's remedy 2). The truest form, since
  pieces would really sink and the seat's sinkage would be real. It changes every piece contact,
  needs a stability check at 1/192 s and a damping term with a material truth. A later stage.
- **One seat across all of a body's sides, fitted to its total wrench.** It would remove the
  between-sides StandIn. It needs a friction closure across unlike normals. Later, if 9.3 shows
  the split between sides matters.
- **Keeping centroid burial and adding a ground bond for cut chunks.** It needs an embedment law
  and its data; the stub is the simpler truth.
- **A modal solve of the struck body.** The measurements' timing table shows the quasi-static
  closure is right to within a factor of two, so the dynamics are not where the error is.
- **Building the energy-balance peak now.** It would shrink the far readings whatever their
  cause. Applied to a field that is wrong, it is a patch that hides the error (6.2).

## 9. Unknowns, and what would settle each

1. **The ground's first-loading slope.** The values are DERIVED from a CLAIMED fit. Settled by a
   sourced plate-sinkage value for the map's soils; C1's sweep says whether it matters.
2. **The real relief of a felled shell's underside.** Section 3.7 assumes 0.4 m. Settled by C1's
   clearance histogram.
3. **The split between sides where the support is redundant** (the diagnosis's unknown 5, not
   attempted). Settled by diffing each side's wrench, not each point's impulse, between the
   single-site and the all-18 drives at the tick after birth. If the side wrenches agree, the
   StandIn costs nothing.
4. **Where the blow's far readings come from** (the measurements' unknown 1): the hand-off from
   rigid parts, or the chunk graph itself. Settled by C2's one-level reference.
5. **Contact reduction on a piece-on-piece seat.** Settled by counting, in one hosted run, the
   multi-chunk groups for which a reduced side carries most of the weight.
6. **Whether a side's strength should bound contact pressure**, at a seat and at a blow. The bed
   and the Hertz peak are both uncapped. The measurements' Table 3.1 reads the knock's Hertz
   pressure at 290 MPa against brick's dynamic crush strength of 86 MPa, and a crushing contact
   peaking 31 % lower (DERIVED there). Settled for the ground by C1's peak pressures against a
   sourced bearing strength.
7. **Sustained overload inside a part of a seated group** is judged only when a landing runs.
   Whether a seated group's kernels should run on a changed seat is a cost question for after
   the hosted read.
8. **What a support removal should deposit** (the measurements' unknown 2). Settled by a felling
   drive whose removal deposits nothing. It is a decision about the harness.
9. **The area a chunk presents to a side** is `volume / extent`, a StandIn for the touching
   polygon. Settled, if a test shows it matters, by clipping the hull's face.
10. **The citations marked CLAIMED** (Winkler, Guyan, the energy-balance model, Bekker) are from
    memory. Settled by checking them before they enter the design doc.

## 10. Build order, and what each brief must carry

Every brief opens with: the subject is the game's building-destruction model, game state only. It
carries the Damage-model vocabulary section of `AGENTS.md`, the owner's standing ban as section 8
lists it, and the rule that every engine fact is checked against the vendored source by symbol.

**Step 0. The counts** (one lane on `lane/agent-a704b802ef4308b28`; never merges; offline solves
only). C1, C2, C3 and C4, each with its go line copied from this note. Effort: four measurements,
one review round. The brief carries sections 3.1, 3.5, 4.5, 5.5 and 6.6 and both reports' recipes.
It reports each count beside its go line and proposes nothing.

**Step 1. Burial by hull** (one lane; may run beside step 0). Needs the owner's yes and C4.
Effort: one to two review rounds, one eye check of a sloped site before and after. The brief
carries section 5, the `solid_ground` corner set, the `PROTOCOL_REV` bump, and the readers' tests:
`construction`, `construction::breakage`, `construction::fracture`, `scatter`, `debris`,
`terrain_grid`, plus the tree guards.

**Step 2. The seat and the supported group** (one lane, one change; after C1 and C3 report go).
Effort: two to three review rounds, two measurements (the offline replay re-run on the built law,
which must reproduce C1 and C3, and the hosted read). The brief carries:

- sections 3 and 4 in full, with the invariants as the tests to write;
- the deletions (3.2, 4.2), so that no old reading survives behind a switch;
- the ground-softness data move, with its label, and the track print's tests as readers;
- the readers' tests: `contact_transfer`, `debris::crumble`, `construction::breakage`,
  `construction::fracture::parts`, `ground_types`, `avian_ext::contact_reduction` (read only),
  plus the tree guards;
- the design-doc sections to rewrite, and the rows of `.agents/lenses/backlog.md` that name the
  files it edits;
- the report: the hosted price of 3.5 beside today's, and each moved result as an observation.

**Step 3. The blow inside a part** (a design pass on paper once C2 reports, then one lane after
step 2 lands, because it edits the same functions). Effort: one design round; then two to three
review rounds, one measurement (the knock of C2 replayed on the built law) and the hosted read
again. The design pass carries section 6 and C2's four prints, and picks the form by the table
of 6.6.

Steps 1 and 2 are independent and can hold two bays at once. If C1 or C3 reports no-go, step 2
does not start and the count's finding returns for a design pass.

## 11. What waits

Nothing waits on the measurement lane. Inside this design:

- Step 2 waits on C1 and C3.
- Step 3's form waits on C2; its build waits on that design pass and on step 2.
- Step 1 waits on the owner's answer and on C4.

# After the second mind's review (decided; these override the text above)

Verdict by part: **A build with changes; B not yet; C build with changes; D not yet** (C2 is the
right count for D). A and B are two changes, not one, and the felling instrument changes first.
Order: the instrument, C, a hosted baseline again, A, B's count, B, D.

**A, the seat: a builder's brief must carry**

1. The truth holds for the total wrench on the group only. A per-side wrench is solver output
   wherever support is redundant: name that `StandIn`.
2. Moments come from the group's own `ContactConstraintPoint::anchor1` / `anchor2`, with one pose
   (the step's start, body frame) for the wrench, the candidate points and the gaps.
3. The gap is `-ContactPoint::penetration`.
4. The tangential tractions' lever is subtracted before the pressure solve: two separate 3×3 solves
   cannot close six components on an uneven seat.
5. Compliances add (`softness + l/E`); `1/softness` is never formed.
6. Newton with an exact line search on the bed's potential; point and line seats solved in their
   own range; a wrench no push-only bed can carry gets a stated outcome, not a panic on rounding.
7. `J/dt` and `closing × step` let the physics step choose a blow's engaged set: label it `StandIn`,
   and give `a_landing_cracks_alike_at_any_physics_step` an uneven seat.
8. Spreading a blow over n chunks multiplies the summed Hertz peak by n^(2/5) (DERIVED, P ∝
   m^(3/5)): the brief says this is meant.
9. A plate-test slope is Winkler's proper input. It is held as the labelled Bekker triple; the
   track print and the seat each derive from it.

**B, the supported group: why not yet.** The form is right: with presses as sources, `loads_of` and
`accelerating_frame` cancel gravity exactly. But the owner's law then judges the seat every tick,
unpaid. Where the seat is the solver's (two sides, a piece on a piece, every stub after C), cracks
that today wait for a landing's energy become free. A landing that takes spin needs it in
`chunk_loads` and the kernels too. B waits on a count of what the moving owner's law would crack
per tick at rest with the support as a source.

**C, burial by hull: a builder's brief must carry**

- The instrument first: `felling::supports` crushes every buried chunk, so after C it deposits
  19–34 % more (DERIVED: 35/187, 51/151) and removes the course under the shell, which then lands
  from up to a chunk's height. Play keeps the stubs.
- `solid_ground`'s buried test is called on the placed hull rather than refactored.
- `Site::Level` changes too: every fixture's buried set moves.
- The 1 mm is rounding's or `LOOSE_GAP_M`'s, not a push-out speed's.

**Claims above found wrong**

- `initial_separation` is `-penetration - (anchor2 - anchor1)·normal`; the anchors differ by the
  two centres of mass.
- "As its data row is labelled": `PrintResponse::softness_mm_per_kpa` is a bare `f32`, a secant at
  110.946 kPa (DERIVED, `ground_types.rs`), zero on concrete, with an eye-tuning slider.
- `GroundField::ground_at` carries no softness.
- "Always has a solution" needs one normal, no friction lever and one pose.
- Section 4.6, "never judge the same force": `touches()` hands the landing the presses too.
- "A toppling wall still breaks up" does not follow. On a conforming seat the affine pressure
  equals a uniform slab's momentum distribution, so the field is near zero (DERIVED: two affine
  functions, same three moments). The gap rule conforms a landing face within 0.106 m (DERIVED:
  the MEASURED 3.4 m/s × 1/32 s). The counts must show what the wall does under the bed.
- Stubs are not only a look: `bounded::cell` returns `None` for a buried cell, so a hull meets
  chunks 0.39–0.53 m tall (MEASURED, measurements Table 2.1) as rigid.

**What the counts as stated cannot decide**

- C1 line 1 is vacuous if the drives' wrenches agree and uninformative if not; the resultant
  already differed 0.15 % (MEASURED, diagnosis 2.5).
- C1 line 2, on whole joints, restates the uniform counterfactual (0–20, MEASURED). As-landed
  shells read 6–869 under it (MEASURED) and have no go line.
- C1 line 3 pins a third of an earlier run.
- C3's line is true by the law's definition of opening and replays one tick after release only.
- C4's 1 m gates nothing.
- Every record is an instrument-felled shell on soil (other pieces carry 4–12 %, MEASURED).
- Missing, and added to the counting lane: centres of pressure against the candidate hull; the
  as-landed shells and the toppling wall under the bed; the owner's law replayed over resting and
  multi-side records; what the hull test newly gives the ground per site.

**The simplest alternative considered.** Compliant terrain contact in the solver, through
`avian_ext::compliance`, with the same slope. The solver's points are then the bed, pose and law
agree, and most of A's conditions vanish. It loses now (every piece contact changes; soil's
unloading needs its own fact) and is where A's `StandIn`s retire.

**The owner's question, reworded** (the subject was right, but it asked about looks only): on a
slope, bricks the ground cuts become ground: stubs up to knee height that a tank cannot push over,
only shoot away. Yes? B hides a second choice, to be asked if B is ever built: a resting ruin with
cracked seams keeps settling at no cost.

# After the counts (decided; overrides the order above)

The counts are in `.agents/scratch/landing-bearing-counts-2026-12-02.md`.

- **A, the seat: not built.** C1 is no-go. The two drives read different cracks at every soil
  stiffness, and resting shells with every joint whole still crack 168–1,156 joints at the base
  ground against limits of 25–40 (MEASURED).
- **B, the supported group: not built.** C3 is no-go: 442–518 joints fail as released, against
  319–366 today (MEASURED).
- **C, burial by hull: parked.** C4's count holds: 44–63 chunks per site, none above 0.57 m. It
  still waits on the owner's answer about stubs and on the felling instrument's change.
- **D, the blow inside a part: parked.** C2 lands on rows 2 and 4 of the outcome table.

Why the whole design steps back: in the owner's case, a tank ramming a house wall at 15 km/h, the
readings this design corrects are about 3 % of the joint events (DERIVED in the counts). Two
thirds are the bounded breach cut at the hull. The single-chunk pieces come from landings on
other moving pieces (44 %), from the tank driving into loose pieces as a rigid side (41 %) and
from the breach cut (15 %). None of those laws is in this design. The next design pass is on the
ram's own path.
