# A light piece's support under a belt station: options (2026-12-05)

Subject: the game's track model, how a tank's belts bear on loose building pieces; game state only.
A second mind on the throw that slice 2 of the track contact module found. REPORT =
`git show <slice 2 lane branch>:.agents/scratch/track-contact-slice-2-2026-12-05.md`,
section 10. DESIGN = `.agents/scratch/track-contact-build-design-2026-12-04.md`. Paper only: nothing
built or run. Each number is MEASURED (with where), DERIVED (from what) or READ (from a named file
or source).

## The missing truth

The matter under a loose piece stores almost none of a station's load as recoverable energy: it is
either far stiffer than the suspension (masonry, concrete, rock) or it yields without springing
back (soil). The solver, though, holds every contact at a stiffness set by the lighter body's own
effective mass (48 Hz on fixed matter, 24 Hz piece on piece). So a light piece's support is as soft
as the station's spring, takes about half the deflection, and gives the load back when its law ends.

Where it belongs: in how the solver resolves a contact, a `Resolution` in a `src/avian_ext/` seam.
It belongs neither in the run's law nor in material data. The station's sampled reading already
treats the ground as rigid (DESIGN 3.3, Applied), and the piece's contact with the same ground
should resolve it as rigidly.

## Engine facts (`vendor/avian3d-0.8.0-overmatch/src/`)

| | Fact | Where |
|---|---|---|
| F1 | `hz = contact_frequency_factor · min(1/(2·dt), 0.25/h)`, with static and kinematic contacts at `2·hz`. The game sets no `SolverConfig` outside tests (READ, `git grep`), so Avian's defaults hold: ζ 10, factor 1.5, overlap solve speed 4 m/s, warm start 1 (READ). The step is dt 31.25 ms with 6 substeps (READ, `sim_tick::SIM_STEP`), so h = 5.208 ms. The step's term binds: 1.5 × min(16, 48) = 24 Hz between two dynamic bodies, 48 Hz against fixed matter (DERIVED). More substeps buy no stiffness (DERIVED) | `dynamics/solver/plugin.rs::update_contact_softness`, `SolverConfig::default` |
| F2 | Coefficients: bias `ω/(2ζ+hω)`, mass scale `a2/(1+a2)`, impulse scale `1/(1+a2)`, where `a2 = hω(2ζ+hω)`. On fixed matter they are 13.98 /s, 0.971 and 0.0287; piece on piece 7.26 /s, 0.942 and 0.0577 (DERIVED; REPORT's MEASURED 14.0 and 0.971 agree). None depends on mass, but the solve multiplies by the point's effective mass, so the stiffness is `m_eff·ω²`: 90,960 /s² × m_eff on fixed matter and 22,740 /s² × m_eff piece on piece (DERIVED) | `softness_parameters/mod.rs::compute_coefficients`; `contact/normal_part.rs::solve_impulse` |
| F3 | A resting contact therefore sinks `g/ω²` per unit of the load it carries over its effective mass's weight: 0.108 mm on fixed matter and 0.431 mm piece on piece (DERIVED; a soft-step port's notes state the same law, READ, sources). The station's 12.4 kN is 327 times the brick's weight (DERIVED from REPORT's 12.4 kN and 3.87 kg) | as F2 |
| F4 | Softness is a public field on every point, `ContactNormalPart::softness`. `ContactConstraint::generate` sets it, dynamic or non-dynamic by relative dominance, and only the biased pass reads it. The relax pass is rigid, `-m_eff·v`. After preparation the warm-start impulse sits in `ContactNormalPart::impulse`, and the warm start reapplies all of it at every substep (READ) | `contact/mod.rs::generate`, `warm_start`; `normal_part.rs::generate`; `plugin.rs::warm_start` |
| F5 | A compliant point (the fork's) solves `spring` in both passes, and its bias is not capped by the overlap solve speed (READ). As `h·k` outgrows `c` and `m`, `ContactCompliance::coefficients` tends to bias `1/h` = 192 /s, mass scale 1 and impulse scale 0 (DERIVED) | `normal_part.rs` (OVERMATCH PATCH arm); `src/avian_ext/compliance.rs` |
| F6 | `Dominance(i8)` is set per body, and static and kinematic bodies count as 128. Where a constraint's relative dominance is nonzero, the dominant side is solved as infinite mass, for normal and friction impulses alike, and the constraint takes non-dynamic softness (READ) | `contact/mod.rs::generate`; `plugin.rs::{warm_start_internal, solve_contacts_internal}`; `solver_body/mod.rs::dominance` |

**The springs in series.**
- The station's law under the brick bears 27 to 36 kN/m a point on four points (MEASURED, REPORT).
  The brick's ground contact bears 55 to 76 kN/m a point on two (DERIVED, REPORT).
- The two are about equal, so the support takes about half of the deflection (DERIVED).
- A corner of the brick has an effective mass of 0.64 kg (DERIVED from its 0.25 × 0.12 × 0.07 m and
  3.87 kg; REPORT MEASURED 0.59 to 0.84).
- For scale: a 0.3 m plate on loose sand is 5 to 20 MN/m³ (READ, Terzaghi as quoted, sources). Over
  the brick's 0.03 m² that is 0.15 to 0.6 MN/m (DERIVED). Avian holds the brick about as loose sand
  at its soft end, but fully elastic.
- Loose sand's presumed bearing value is under 100 kPa (READ, BS 8004 Table 1 as quoted). The brick
  presses at 413 kPa (DERIVED), so real loose sand there yields; it does not spring back.

REPORT's two arms, the overlap solve speed and the warm start, act on the two stores. Neither acts
on the sink. Option 1 is the only Avian lever on the sink.

## Options

### 1. Stiffer contacts everywhere: `SolverConfig::contact_frequency_factor`

- **Law:** none new. It raises Avian's frequency to the substep's own bound. Factor 3 gives 48 Hz
  piece on piece (0.25/h) and 96 Hz on fixed matter, which is 1/(2h), the substep's Nyquist
  (DERIVED).
- **Where:** `net::physics::extensions`, beside `SubstepCount`. One number, whose job is
  `Resolution`.
- **Numbers:** stiffness rises 4 times and the sink falls 4 times (DERIVED, ω²). The brick's 9 to
  18 cm becomes 2.3 to 4.5 cm, under its 7 cm height; the small piece's 9 to 20 cm becomes 2.3 to
  5 cm, about its 5 cm height (DERIVED from REPORT's MEASURED sinks).
- **Cost:** no added pass (DERIVED). Unknown: a fixed-matter contact at ωh = π may chatter, and a
  heap that does not sleep costs more.
- **Bends:**
  - The sink still scales as load over effective mass. A piece with a quarter of the small piece's
    effective mass is back at today's sink (DERIVED). The option works by size, which the limits
    rule out.
  - It moves a `Resolution` to end one behaviour.
  - It moves every contact in the game: rubble, buildings, stops.
- **Probe:** REPORT's throw probe (`throw/throw_probe.rs`) with factor 3, on the three pieces. An arm,
  never a landing.
  - It confirms the diagnosis if each sink falls about 4 times and the throw falls with it.
  - If the throw does not follow the sink, the diagnosis is wrong and options 2 and 3 are moot.

### 2. An absolute support stiffness in data (the builder's law side)

- **Law:** a piece's contact with what it rests on is a spring of the matter's stiffness: subgrade
  modulus times area for soil, a contact stiffness for masonry. It would run through
  `avian_ext::compliance`'s `Laws`.
- **Where:** a value per surface in `materials.ron`; a writer in Settle for every manifold under a
  claimed piece and under the pieces it rests on; the seam as it is.
- **Numbers:** loose to dense sand is 5 to 300 MN/m³ (READ). That is 0.15 to 9 MN/m a brick, or 48 to
  440 Hz on its effective mass (DERIVED). The substep resolves up to 96 Hz (DERIVED). Masonry on
  masonry is far above that. The label would be `Measured`.
- **What it does:**
  - At loose sand the brick sinks as it does today: the law changes nothing.
  - Past 96 Hz the seam's coefficients reach the rigid limit, with a bias of up to 192 /s and no cap
    (F5). A point 5 cm deep when its law arrives then asks up to 9.6 m/s of separation (DERIVED).
  - A stiffness the substep can resolve is the piece's mass times a frequency again: a
    `Resolution` labelled `Measured`.
  - At 413 kPa, loose sand's honest law is not elastic at all.
  - What an elastic store gives back depends on the soil's damping, which is `Unknown`.
- **Cost:** a law and a contact-graph read for every manifold in a claimed piece's support, every
  step. The solve costs the same per point.
- **Bends:** one number, one job (one number would do two). A number per material pair that no player
  can perceive: the smell "simulate the universe".
- **Probe:** this section, on paper. To run one anyway: the throw probe with a 1 MN/m law on the brick's
  ground manifold. The option is dead if the brick leaves faster at the law's first step or at
  release.

### 3. Softness referenced to the load a contact carries (recommended)

- **Law (a `Resolution`):** Avian's soft contact, with a different reference mass: the larger of
  the point's effective mass and the mass whose weight the point held last step,
  `m_ref = max(m_eff, λ_ws/(h·|g|))`.
  - With `a2 = mass_scale/impulse_scale` from the point's own coefficients, the scales become
    `impulse_scale' = m_eff/(m_eff + m_ref·a2)` and `mass_scale' = m_ref·a2/(m_eff + m_ref·a2)`.
  - The bias is unchanged (F2), and so are the overlap cap and the rigid relax.
  - A point that held only its body's weight is Avian's own contact (DERIVED).
  - The sink becomes `g/ω²` whatever the load: 0.108 mm on fixed matter, 0.431 mm piece on piece
    (DERIVED). That is Avian's own premise, stated for any load.
  - The masses the solve exchanges momentum with stay true. Inverse-mass scaling and "heavier
    lower layers" do change them, and so inflate reported loads (READ, sources). Here only the
    contact's stiffness reads the load.
- **Where:** a `src/avian_ext/` seam, in `compliance::apply_laws`' parallel loop (after
  `PrepareContactConstraints`, before `PreSubstep`), on every point that is not compliant.
  - No vendor change: both fields it needs are public (F4).
  - It diverges from upstream's mass-referenced soft step; it is not a bug fix. So it is a seam,
    named in `OVERMATCH_PATCH.md`.
- **Numbers:** no new ones. `g` is `Measured`, read from its owner, Avian's `Gravity`. ω, ζ and h
  stay Avian's and the step's. The max takes the larger of two masses: it is continuous, not a
  threshold.
- **Reach:** generic. Every contact in a load path stiffens with the load it carries: a piece on
  the ground, a piece on a piece, a stub under a slab. The heap's chains are covered without a walk,
  and they are the softer case (24 Hz, F2). There is no body type, no admission rule and no count.
- **Residuals, named:**
  - (a) `λ_ws` lags the load by one step. A station's full load arriving at once sinks a piece at
    the soft rate for that step: time constant 2ζ/ω = 66 ms on fixed matter, about 37 % of today's
    sink in one step (DERIVED). From the next step the contact is stiff, and the bias lifts the piece
    back at 14 /s (DERIVED). A claim grows as a station rolls on, so the lag is less in play. A
    point that starts cold (unmatched, or in a pair with more than four manifolds per
    `solid_ground`) is Avian's soft contact for its first step.
  - (b) The warm-start store stays wherever a law ends in one step: DESIGN D10's whole-station
    share, and the zero law.
    - The release step's first warm start still lifts the brick to about 9 m/s (MEASURED,
      REPORT).
    - With no overlap left, the solve and the relax both aim at zero normal speed.
    - On two diagonal corners each Gauss-Seidel sweep leaves about 0.45 of the last (DERIVED:
      each corner's push moves the other at −0.67 of its own response, from the brick's
      inertia). A step has twelve sweeps.
    - Whether that lands under the guard's 0.71 m/s is the probe's question.
- **Cost:**
  - One arithmetic pass over every prepared point, reading no bodies. Avian already passes over the
    points about 21 times a step: preparation, warm start, solve and relax in each of 6 substeps,
    restitution, and storage (DERIVED from `dynamics/solver/schedule.rs`).
  - So at most about 5 % of the contact work, and about 3.6 % of the tick at the brief's 74 to 76 %
    contact share (DERIVED; share READ from the brief). It is less if folded into `apply_laws`'
    loop.
  - `apply_laws` now returns at once in a step without laws; this pass would run every step.
  - Second order, Unknown: stiffer loaded contacts may settle heaps sooner, or keep them chattering
    and awake.
- **Bends:** none of the standing limits. But it moves every loaded contact in the game, including
  construction's bounded blocks (`reaction_bound`) and what `contact_transfer` reads. Their tests
  are readers.
  - The upstream default is the question here. A soft step assumes a body carries loads near its
    own weight; a 57 t hull on 4 kg bricks is this game's normal case.
- **Probe:** the seam's pass in the throw probe, over the three pieces and the edge and beside
  cases. Then the guard (`a_pivoting_belt_shoves_a_piece_at_about_its_own_speed`), the 48-start
  probe's pivot and straight drives, and the counts recipe over three starts.
  - It confirms if the ground sinks at rest are under a millimetre (read from the constraints'
    separations), the guard is green, the heap's piece speeds stay within a few belt speeds, and
    awake pieces and constraints stay within main's quartiles.
  - It kills if the sinks are gone but the guard is still red (then (b) is the cause, and this
    option is only half), if the heap's counts rise past the quartiles, or if construction's
    bounded tests move.

### 4. A load path: a pinched piece answers as the matter under it (shock propagation)

- **Law:** a body moves along a normal only as its support allows, so a piece resting on fixed matter
  passes a station's load into it.
  - The run's constraint on such a piece treats the piece as infinite mass (Avian's dominance, F6).
    The hull then bears on it as on ground, and its own contacts carry only its weight.
  - A heap needs a bottom-up walk of the contact graph to fixed matter, as in shock propagation
    (READ, sources).
- **Where:** a seam after `PrepareContactConstraints` that sets `relative_dominance` and recomputes
  the run points' effective masses (`ContactNormalPart::generate` is public); the walk in Settle.
  It reopens D4, the owner's delivery rule (Solved if dynamic), though it is D4's own fact one level
  down.
- **Numbers:** none. But "rests on" needs a test, and any angle or impulse level used for it is a
  threshold.
- **Cost:** the solve is cheaper for pinched pieces. The walk is serial along each chain, and shock
  propagation fixes each layer so that upper layers cannot act on lower ones (READ, sources). That
  cuts against the server's parallel-by-ownership rule.
- **Bends:** dominance cuts friction along with the normal, so the belt neither drags nor tips a
  pinched piece, and the guard's own clause, "no motion is absurd", turns red (DERIVED). It is a
  rule by situation, and it reopens the owner's D4.
- **Probe:** dominance on the run's constraint over the throw probe's brick, a few lines in a seam. It
  confirms if the throw ends and the brick still moves. My prediction is that it dies on the guard's
  motion clause.

### 5. The matter under a piece yields (bearing capacity)

- **Law:** soil carries at most its bearing pressure. Beyond that the piece is pressed in, and the
  work dissipates instead of being stored. It would run through `reaction_bound`'s groups, one
  impulse bound per support, with a bearing value per terrain surface in data (`Measured`).
- **Numbers:** the brick presses at 413 kPa (DERIVED). Presumed bearing values run from under
  100 kPa for loose sand to over 600 kPa for dense gravel (READ, BS 8004 as quoted). So it depends on
  the ground.
- **Bends:** pieces pass into terrain, which the limits rule out; the terrain is one rigid surface,
  and the station reads it as one. A plastic set needs a store per contact. It cannot reach the
  heap: the heap's pieces rest on pieces (REPORT section 10), masonry that does not yield at 413 kPa.
- **Cost:** `reaction_bound` deals its bounds before every substep (READ, its module doc), so this is
  work per support group per substep.
- **Probe:** none; the heap kills it on paper. It remains the honest answer to "bricks pressed into
  mud", which is a terrain question for the owner and not this slice's.

## Recommendation

**Option 3.** It states the missing truth where it lives, in how stiffly the solver resolves a
contact. It is generic over every load path, the heap's piece-on-piece chains included. It adds no
number and bends none of the standing limits, and it costs one light pass. The order:
1. Option 1's arm on the throw probe: one line, never landed. It checks that the throw scales with
   the sink.
2. Option 3's probe on the lane, judged by the guard and the 48-start probe.
3. If it is green, option 3 lands as its own commit before slice 2 merges.

Option 2 reduces to option 3 with a data number standing in for a `Resolution`. Option 4 loses
friction and reopens the owner's D4. Option 5 misses the heap.

**What would change my mind:**
- **Option 3 removes the sink, but the guard stays red.** Then the store left is the warm start at a
  one-step end of a law, and the missing truth is D10's: a station's share follows the area a piece
  covers (#378). #378 would go ahead of slice 2's landing, and option 3 would stay only if it lowers
  the heap's speeds.
- **A traced heap throw is a squeeze-out, not a release:** a piece leaving sideways on tilted normals
  while still loaded. Then stiffness is not the missing fact there; friction and the normal's
  geometry are.
- **Option 3 keeps heaps awake, or moves construction's bounded blocks.** Then I would narrow its
  reference to the load a law puts on a body. Settle knows that load before the solve, which also
  removes residual (a). The chains below would stay soft, and option 4 would go to the owner.
- **The owner wants bricks pressed into soft ground.** Then option 5 becomes a question about the
  terrain doctrine.

## Sources (web, READ)

- A soft-step port that measures the sink at `g/ω²` per weight carried (100:1 boxes, 33.6 mm at 30 Hz
  against 2.2 mm at 120 Hz): https://github.com/SugalAbubaker/nepheline/pull/81
- A soft-step port that ends a pinned light body's fall-through by holding overlap deeper than a
  quarter of the body rigidly. That is a threshold, refused here:
  https://github.com/JFLibrary/JFLib/pull/41
- Inverse mass and inertia scales in contact modification, and dominance as a 0-or-1 scale:
  https://nvidia-omniverse.github.io/PhysX/physx/5.2.1/docs/RigidBodyDynamics.html
- Shock propagation, https://graphics.stanford.edu/papers/rigid_bodies-sig03/rigid_bodies.pdf; it is
  serial, and Tsuda's variant makes lower layers heavier rather than infinite,
  https://matthias-research.github.io/pages/publications/LongRangeConstraintsSCA.pdf
- Scaled masses inflate reported loads: https://github.com/Hundo1018/ludens-engine/pull/57
- Terzaghi's 0.3 m plate values, https://www.lusas.com/user_area/documentation/1004_Winkler_spring_models.pdf;
  BS 8004 Table 1's presumed bearing values, https://civplanner.com/reference/soil-bearing-capacity-table
