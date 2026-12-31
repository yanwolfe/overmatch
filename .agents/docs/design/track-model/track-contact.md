# Track contact: how the belt meets the world

Subject: the video game's tank driving physics (the track belt, the suspension and their contact
with terrain, structures and rubble); game state only. The decision is
[[0041-track-contact-channels]]. This file owns the narrative; modules hold their own invariants.
Numbers are MEASURED on 2026-11-08 unless labelled DERIVED or dated otherwise.

## Three channels, one law

| The belt meets | Channel | In the solver? | Owner |
|---|---|---|---|
| ground, standing construction, map blocks, another hull | sampled support | no | `track::contact::forces` |
| a wall or a step past the belt's travel | outer-face stop and side plates | yes, with finite-inertia surface coordinates | `track::contact::bump_stop`, `track::contact::stop_contacts` |
| loose pieces | one run face per side on `Layer::TrackBelt`, and the stop | yes, the run's rows on a piece bounded together at the support law's load on it | `track::contact::run_face` |

**The pass.** The sampled support is read and its forces set inside each physics step, at three
instants `track::contact` owns: Read, between the broad and narrow phases; Settle, in the solver
before the contact constraints, where the drivetrain opens on the step's load; Close, before
Avian's sleep pass. Its module doc holds the instants' invariants.

**The sampled support.** Each side has 48 stations round the closed loop and three points across
the shoe (both edges and the centre). Terrain gives one height-grid facet plane per column, read
for the column's three longitudinal depths (`world_contact::terrain`). A solid gives its clipped
convex faces (`world_contact::convex`): the footprint is partitioned so each covered cell belongs
to its deepest surface. The spring and damper act along the surface normal; each belt element's
strain carries the grip. A solid takes the opposite reaction: standing construction prices it
and may return less (`track::contact::FixedMatter`), and a dynamic body takes it as a force over
the step.

**The stop.** Past the wheels' travel a full-width prism per side on `Layer::Vehicle` is the belt's
hard limit, and thin slices at the shoe faces meet bodies laterally. Each surface binds its
owner's belt coordinate (`stop_contacts`): finite drivetrain response on the authority,
streamed prescribed speed on a replica (ADR-0037). A holding brake has zero mobility; a locked
clutch reflects crank inertia; sampled reaction slopes augment belt inertia. Each impulse changes
both rigid bodies and the owner's mechanical solution in the same substep. Readback commits that
solution before the next substep; contact transfers supply traction history to the Driver's
ledger. Friction against a wall can lift the hull wherever the belt wraps an end wheel.

The contact has two exits. It takes a Coulomb-disk step using the current mechanical face's
mobility and pushes the impulse to each owner. On one face the owner's speeds, row impulses and
limit multipliers are affine in contact impulse, so the owner steps along its face when a search
trial's tests accept the step; otherwise it re-solves from the substep-start state and current
contact totals. An unchanged face accepts that solution; a changed face gets one corrective step.
If the face changes again, the row removes this point's entire impulse, including its cached warm
start, measures slip at zero total impulse, and takes a bare-belt-inertia disk step from zero.
The work reference must be zero impulse: a warm base can already contain numerical energy.
Within a fixed regime, bare mobility bounds the constrained response from above; relaxation
carries the undershoot. The band where neither a held nor a sliding answer is self-consistent
belongs to our regime rule, not to the friction law: each search restarts a brake static and
judges it against the current contact totals as a fixed load, so a sliding total below static
capacity holds it again. A hull pressing a held belt then slips with friction inside its Coulomb
disk until its slip passes what the held brake stops by (S − K)·h/I, with S and K the static and
kinetic ratings, h the substep and I the belt inertia: about 0.018 m/s for the Tiger at six
substeps (DERIVED). The second exit bounds work there rather than demanding per-point
convergence. `disk_minimum` owns the disk law, `block::solve_limited` owns regimes,
`Solution::response` supplies face mobility and sensitivities, and `Solution::step` follows them.
The seam's trait knows no drivetrain types.

Finite-surface friction runs after both normal passes, sharing one accumulated impulse and one
mechanical budget. The game deliberately retains the biased pass: fresh contacts must hold
before position integration, a reason witnessed at one contact only, the rigid witness's apex
below. With cached friction cleared each substep its brake slid in three of eight holding cases
on the apex's two manifold points, the fixture's box, four points, travelled up to 52 mm, and a
sphere, one point, held (MEASURED 2026-12-05).

**Parked-slab observation (MEASURED 2026-11-20).** The shipped tank stood awake on a static
`Debris` slab, carried by the soft run alone (below, "What was rejected"), at 64 Hz. Its scorecard
test went with the soft run: such a slab is now fixed matter, which the sampled support carries.
These were observations of the suspension and contact composition, not regression targets. Mean
speed is along the slope; travel is the hull origin's displacement over 191 tick intervals
(2.984375 s), sampled from 1.015625 to 4 s. The baseline is `1c9ca756`; the finite constrained
response includes friction before integration.

| substeps | slope | before round 1 mean m/s / origin mm | round 1 mean m/s / origin mm | capped row mean m/s / origin mm |
|---|---|---|---|---|
| 3 | 15° | 0.07870076 / 237.28697 | -0.00072019 / 0.25751 | -0.00070424 / 0.24828 |
| 3 | 30° | 0.15339418 / 460.26197 | 0.00006440 / 4.20185 | 0.00006440 / 4.20185 |
| 6 | 15° | 0.03898656 / 118.55792 | -0.00069655 / 0.23993 | -0.00069837 / 0.24219 |
| 6 | 30° | 0.07613634 / 229.07600 | -0.00049954 / 0.92506 | -0.00049954 / 0.92506 |
| 12 | 15° | 0.01919072 / 59.33666 | -0.00065957 / 0.22325 | -0.00065820 / 0.22129 |
| 12 | 30° | 0.03777212 / 114.70390 | -0.00052659 / 0.50069 | -0.00052455 / 0.52907 |

Over 5.015625–8 s, capped-row means at 3/6/12 substeps are
-0.00000562/0.00000044/-0.00000198 m/s at 15°, with origin travel
0.03731/0.00842/0.00122 mm. At 30° the means are
0.00062495/0.00002645/0.00000758 m/s, with travel 4.54067/1.06578/0.32009 mm;
round 1's travel was 4.54067/1.06578/0.32937 mm. This roughly inverse-square dependence on
substep count remains **unexplained**; rotation, suspension and multi-contact discretization
have not been isolated as its cause. Belts remain at zero, with no brake-sliding ticks.
Origin and centre-of-mass travel differ during suspension settling: capped-row early COM travel
at six substeps is -2.01428 mm at 15° and -0.92265 mm at 30°. The angularly locked rigid-hull
witness isolates translational holding from that settling.

The rigid witness (`track::sim::a_holding_brake_holds_on_a_solver_slab`) stands a hull with
locked rotation on a tetrahedron's apex, two manifold points, with masses derived from each class
drivetrain's brake rating: demand is half or twice one side's static capacity at each slope. It
covers all four constructions at 15° and 30°, cached friction kept and cleared each substep, with
normal warm start retained and the shipped pass in every step. MEASURED 2026-12-05 at six
substeps: with cached friction the eight holding cases peak at 1.9e-10 m/s, travel at most
3.0e-6 m over three seconds against one step's free slide, `g sin θ dt² / 2`, 1.24 mm at 15° and
2.39 mm at 30° (DERIVED), and no brake slides. With friction cleared each substep a brake slides
in three of eight and the hull travels at most 9.5 mm, peaking at 0.079 m/s, against its
substeps' free slide from rest over the hold, `g sin θ h² / 2` for each of its 576 substeps:
19.8 mm at 15° and 38.3 mm at 30° (DERIVED). The fixture's box, four points, travels up to 52 mm
in that arm; a sphere, one point, held to 1.2e-9 m/s, and world-contact admission now refuses it.
The 16 overload cases slide and move downhill at least 10.8 m, past a link pitch. Friction
solved in the relax pass alone, as Avian's own (a MEASURED mutant): with friction cleared and no
brake sliding the hull slides 40.6 mm at 15° and 76.6 mm at 30°, each substep's whole integrated
free slide, `g sin θ h²` (DERIVED 39.7 and 76.6 mm), twice the bound; with cached friction a
brake slides.

**Contact cost.** The probe
`headless_test::track_scorecard::constrained_belt_relax_cost_with_two_workers` (retired; in the
tree at `13a636cf4`) installed two compute workers, which `TaskPool::scope` joins with its calling
thread, and pulled one or eight independent tanks at full throttle for two seconds after settling,
on broad slabs or separated loose pieces. Pass costs include normal and ordinary contact rows,
normalized by belt-face point visits in that pass. Tick time includes the whole headless app update
and its fixture bookkeeping. This is local `perf` pricing: it compares only with other `perf`
timings, not with the hosted machine.

MEASURED 2026-11-20 on the local Apple M4, Low Power Mode off, no compile running. Both builds
use the release profile and `dev_ui,bitprobe`; `main` is `491eccdb`. The probe ran on both
builds interleaved, three times each; each cell is the median, **main / capped row**:

| support / tanks | belt visits, summed | biased µs/point | relax µs/point | contact ms/tick | whole update ms/tick |
|---|---:|---:|---:|---:|---:|
| slab / 1 | 10716 / 10836 | 0.675 / 1.108 | 1.696 / 2.002 | 0.198 / 0.264 | 1.120 / 1.156 |
| slab / 8 | 86172 / 87084 | 0.611 / 1.045 | 1.680 / 2.036 | 1.542 / 2.095 | 4.087 / 4.260 |
| debris / 1 | 32160 / 32832 | 0.076 / 0.447 | 0.207 / 0.446 | 0.071 / 0.229 | 0.929 / 1.085 |
| debris / 8 | 256872 / 262842 | 0.069 / 0.393 | 0.179 / 0.428 | 0.497 / 1.686 | 2.406 / 3.374 |

Eight tanks on debris add 0.968 ms/update, 1.40 times main (DERIVED from the MEASURED table).
Main's update also runs two `bitprobe`-only conveyor scans the capped row deleted; timers inside
them read 0.250 ms/tick on debris and 0.407 on slab with eight tanks (MEASURED), so a build
without `bitprobe` widens each gap by that much. A sampling profile of the debris, eight-tank
cell splits the friction hook's samples into the disk step (34%), the owner's face step with its
exact re-snap (43%), searches at face changes (10%) and the rigid metric (9%) (MEASURED).
Rows sharing a hull require sequential effects; independent owners inherit Avian 0.8.0's
graph-colour dispatch, including its 64-constraint serial floor. The table prices that dispatch
on this machine rather than assuming two workers parallelize it. Unpriced: the hosted two-core
allocation, where the caller and two workers share two vCPUs; populations above eight tanks (the
hosted server has run 30); and a rubble-heavy scene with few tanks, where the per-contact and
per-body storage the fork adds is paid by every contact and body.

**Capped-row visits (MEASURED 2026-11-20).** Temporary counters at `ContactMetric::minimum`
entry and its third step counted both normal passes, excluding warm application. On a broad
static slab, after one second settling, twelve-second runs gave:

| command | point visits | third steps | rate (DERIVED) |
|---|---:|---:|---:|
| full throttle, straight | 124680 | 2 | 0.00160% |
| full throttle, wide steer | 127020 | 8 | 0.00630% |
| full throttle, tight steer | 124548 | 9 | 0.00723% |
| neutral pivot | 128688 | 0 | 0% |

`scripts/track-scorecard` counted 17/1661808 visits overall (0.00102%, DERIVED), including
8/893052 on rubble and 0/199860 in the yard. Its highest individual line was slope:
4/33312 (0.0120%, DERIVED), below the owner's 0.1% limit. The six `belt_friction_probe` cases
(slab, pieces and house debris; pull and pivot) counted 0/2483460. No counter ships.
The native passive grid runs each cell on the shipped exits and again with every visit forced to
the second exit. In both, all 60 at-rest cells finished at or below 1.2e-27 J (13 exactly zero),
and all 120 moving cells below their frictionless reference (MEASURED 2026-11-20). Forcing the
second exit to the face mobility instead of the bare one fails the forced moving cells.

The scorecard's sand above-limit assertion fails on both `main` (`7b046e22`, release) and
this row (edit): the stated acceleration lower bound is -0.58139 m/s², observed acceleration
and window travel are zero, and the assertion additionally requires positive travel.
The other scorecard law lines pass. The existing slope expectation is unchanged.

**Rest.** A tank at rest sleeps with its pile through Avian's island sleep, whatever carries it.
The sampled support goes through the non-waking force call, so no force resets the rest timer,
and Read skips a sleeping tank: its contacts keep the last pass's points. Construction under it
keeps no reaction: a body asleep leaves the solver, and standing matter is asked only by a
settled pass. Avian's rest test reads motion only, and a body that starts from rest under an
acceleration below `SleepThreshold`'s 0.15 m/s over `TimeToSleep`'s 0.5 s, 0.3 m/s² (DERIVED),
would sleep before reaching the threshold. Each pass judges at Settle what motion cannot show,
the drivetrain adds its own verdict (`track::contact::BeltHold`), and Close zeroes the timer of a
tank either finds not at rest (`track::contact`): drive demand, a belt that turned, whether or not
something was braking it, every gripping patch at or past its budget, a sampled
support that can move (a body not static), or standing matter that returned less than it was
asked, since matter that gives holds nothing at rest. A tank creeping past its grip limit keeps
creeping: `contact_law_brakes_capture_below_moving_limits_and_move_above_total_resistance` judges
the slope limits under production rest, mud at 17.0° against its 15.5° limit among them. The pass's
verdict does not hear the run's grip on loose pieces, and that shows twice: a tank parked on pieces
whose few ground shoes all slide, or carry no strength yet, stays awake though the pieces hold it;
and a hull wholly on pieces that slides at under those 0.3 m/s² sleeps. Friction inside a point's own
limit is no proof that it holds the hull. A piece that goes down the slope with the tank sticks to
its track, and would put a creeping tank to sleep; and the solver clamps a sliding point's friction
to its limit, so only rounding tells the two apart. What is missing is whether the piece is itself
held (#512): a hull rests only when its load reaches fixed matter through contacts that each stick
with friction to spare, sampled patches and solver rows being the same kind of link. A tank
never rests on a support that can move by itself, another tank's hull among them, an admitted
limit: Avian links bodies into an island only through solver contacts and joints
(`dynamics/solver/islands`), the sampled support is neither, so that support's motion would wake
nothing it carries, and a joint per tank and support, which would carry the link, was rejected
on cost. The drivetrain is no part of the rest: a sleeping tank's hull and contacts stand still, but
its transmission steps each tick on its last pass's belt load (`track::contact::Traction`) and the
solver's faces' last force on its belts (`track::sim::DrivetrainStep`), with the belts at rest
(`track::sim::wake_driven_tanks`). A step that holds both belts, by whatever holds them, is staged and
commits once after the physics substeps, even after a late island wake
(`track::sim::commit_drivetrains`), so a repaired engine spools up under the resting hull; any
other step is discarded and wakes the tank, whose pass runs that step from the same state. A tank
whose island another body's wake reaches inside a step is read late, at Settle, and has its pass
in that step too, the run's bounds with it: a drivetrain runs one substep sequence per tick.
Drive demand (a pedal or a steer its controls serve, or a belt still coasting) wakes the tank before
any trial. It reads what the controls serve (`track::drive::DriveTarget::axes`), never the raw key:
a tank under repair, or with no Driver in action, sleeps with the key held, and wakes on the tick
the key is served again, though no input changed then. Under a pedal the lever holds a belt only
against rollback, a sign test on contact jitter that frozen loads cannot answer, and an awake twin's
belts crept from the first tick of full throttle (MEASURED once), so its full pass moves it within
its tick. An emptied engine may wake the tank: its clutch springs in and the crank can slide the
parked brakes (MEASURED on the repair fixture: the clutch went in and both belts slid).
A support that goes, is disabled, turns sensor or changes wakes it as
it wakes a sleeping piece (`debris`), through the colliders its last pass bore on
(`track::contact::Rest::support_changed`). A round's impulse and the tank's own shot wake it
through the waking impulse; a moving body or a falling piece wakes it through the island wake.

**One law.** The sampled support's law loads everything a station bears on, a loose piece among it.
Settle sets the patches on loose pieces aside and hands them to the run
(`track::contact::LooseLoads`), whose rows return each piece's whole load between them, where the
law places it (`run_face::answer`, dealt by `avian_ext::reaction_bound`). Coverage enters both
channels through the support's column quadrature. An overlapped row asks for its part, at rest too,
while the effective mass at it, times the square of the contact's angular frequency, is over the
row's spring, `k'` × link; under that it asks for less, and the piece returns less than the law's
load (DERIVED; pieces of 20 kg returned 0.89 of it in a 2D model).
The run is cut from the support's own envelope (`forces::SideInput::links`), so it stands wherever
the law can load a piece. It is convex, so it stands past the envelope over the hollow of an
approach run: on the shipped tanks, over every belt phase, by up to 35 mm along a link's normal, and
40 mm where two links open round an end road wheel (DERIVED). At a sprung link a piece there is held
at nothing until the law loads it; a hull-fixed link is rigid (below).

Known differences between the channels, none tuned:

- **Friction on a loose piece** is Avian's Coulomb at the pair's μ, not a belt element's strain. It
  gives its whole strength at once, as the solid's `strength_slide_m` of zero does on standing
  matter; a solid's slide above zero would not reach it. No rolling resistance acts on it, the
  running gear's under the weight it carries included (#509); a belt on pieces alone meets only its
  own weight's.
- **The load is a ceiling on a loose piece.** The support presses standing matter with the law's
  load; the run's rows return what the contact asks for up to it. A piece clear of the belt at every
  row returns less, and so does a chunk that yields (`debris::press`), whose bound holds all its
  rows at once: what the law loads it with past its strength is returned by nothing.
- **Where the load presses.** The rows' centre is the law's while no foot of the plate would lift
  and no row is clear, drawn toward the rows' middle by the feet's own length: a hundredth of the
  way under a 1 m piece (DERIVED). The plate is solved once, over every row. Where a foot would lift
  or a row is clear, the others keep their weights and share its part by them, so the total holds and
  the centre moves by up to a fifth of the rows' span for a lifted foot, a quarter for a clear row
  (DERIVED, 3 to 12 rows in line and four corners).
- **The substep a piece lands in** deals the load by weight alone, for no row has asked yet, so the
  part of a row clear of the belt is lost: under a sixth of one step's load.
- **A hull-fixed link is rigid.** Beside the sprocket and the idler, and over the return run, a link
  has no spring band and its rows no bound, and the run is convex there too. So a loose piece meets
  rigid steel before the shoe: by up to 34 mm beside the end wheels, and by up to 0.31 m over the
  return run, where the belt sags to its road wheels and the run does not (DERIVED, the shipped
  tanks over every belt phase).
- **A slanted face.** A row counts by its normal's share along its link's outward normal, so a face
  45° off the link may return 1.41 times the load it returns frozen, and one 60° off twice it
  (DERIVED).
- **A shoe is rigid to the run and yields column by column to the support.** A row starts from the
  belt's face at its link's lift, the deepest patch the link keeps, while the law loads each column
  at its own depth. So the law can load a piece at a link that taller matter beside it holds clear;
  the piece's other rows have that load.
- **The stop's side slices against standing matter**, a limit with two owners. A slice is a rigid
  collider one shoe thickness wide that reaches down to the rest belt's outer face. It bears only a
  contact leaving through its exposed face (`stop_contacts::Bearing`): its inner face is inside the
  shoe and no surface. And it bears none in the band its belt has vacated
  (`stop_contacts::BeltFace::stands_at`): where the matter the support samples under a shoe edge
  stands inside the rest face, the belt there has risen out of the band between them, so a slice's
  contact in it is that matter, which the stop and the sampled support own. An edge's rise is its
  own column's, the field at its edge probes and the solids over its strip, deepest along the link,
  which is rigid (`forces::LinkRise`). It is an intrusion proxy, how far that matter stands inside
  the rest face along the link's hull-local outward normal, not a measured displacement of the shoe:
  past the bump travel the full-width stop still bears that matter, and the band still reaches up to
  it. The hook reads the nearest link's from the tank's last read (`sim::TrackRise`, written at
  Read before the narrow phase: stale only in the step that wakes its tank, and a moving body's candidate contact wakes a resting tank before
  the band can erase it), and the construction sweep's witnesses admit by the same rule. Sleep
  never changes what the band admits: a resting belt bearing a moving body whole would restore the
  surface the belt has vacated, and would pinch a compound body under both shoe edges. Matter at a
  slice's inner face came in under the shoe, so it lies in the band too. Without the band, a
  standing stub under a shoe edge, deeper in the belt than it overlaps the shoe sideways, was born a
  rigid lateral contact at that overlap, and a shoe come down between two such stubs bore on both
  exposed faces at once: two opposed rigid contacts against static bodies, which cannot both be
  satisfied, with normal impulses of 1 to 20 MN·s in a tick. In the straddle, a shoe come down
  between two sills, each under one edge and running on past it (`track_scorecard::Straddle`), the
  hook without the band let both slices bear rows from tick 92, when the drivetrain's books missed
  34 kJ in one tick; with it no tick loads both, and the books close within 6.9 kJ, under the
  engine's 9.1 kJ. On a brick house at its corner, full pedal from 0.5 m, grades 0 to 6° by four
  headings by three offsets, no run of 48 takes energy from the contact, nor any of the three from
  6 m that did; the fastest hull drives at 8.7 m/s and the largest point impulse on the tank is
  0.13 MN·s. With the exposed-face admission alone 8 of 48 did, the worst leaving at 165 m/s, and
  before it 17 of 48, the worst at 319 m/s. With the read-back off (the next tick's belt load from
  delivered solver friction, since replaced by the in-solve exchange), the exposed-face admission
  alone still took energy in some tick of 7 of 12 such runs, up to 1.1 MJ, the worst tick's work
  mostly the pinch's normal rows; with the band, none of the 12 did (MEASURED 2026-11-15, 57 t
  fixture hull). What remains:
  - *Breakaway per search.* Decide each static row's breakaway once per interval from the
    complete totals after the biased pass, kinetic through relaxation; the second exit only caps.
  - *One builder of the transmission input.* The game's drivetrain (`sim::drivetrain_tick`) and
    the track sandbox's rig (`track_sandbox::belt::open_drivetrain`) each build theirs on the
    step's settled load. Build both through one function.
  - *One normal per convex pair* (#378). A slice still meets matter beside the shoe with its pair's
    one normal, and a hull-fixed face, the sprocket's and idler's wraps, records no rise: there a
    slice bears matter under its edge as the stop does, and the exposed-face admission alone keeps
    its inner face out. Past the probe's reach (`forces::PROBE_REACH`) the field's rise saturates,
    and a solid's face wholly past it drops out of the clipped envelope
    (`world_contact::convex::clip_faces`) rather than saturate: a slice bears that matter at any
    depth, and other matter deeper in the belt than the reach.

## The boundary, one rule

The run answers a dynamic body on the run's layer, `Layer::Debris` (`run_face::loose`: a
construction's fallen pieces and debris stress fragments), and mass is never asked. A piece at rest
sleeps and stays such a body. The side slices meet no piece. Every other solid stays in the sampled
support; the dynamic bodies left there are the hulls and a launched turret, which stays on
`Layer::Vehicle`. The explicit spring is stable for a body while `dt² k / m + 2 dt c / m` stays
under 4. DERIVED: the whole suspension of a 57 t tank (1.2 Hz, damping ratio 0.35) on a 50 t body
gives 0.44 at the 32 Hz step, so the bound holds down to about 5.5 t, and lower for a body that
covers only a part of the belt.

## Resolution

48 × 3 is a `Resolution` number (`forces::CONTACT_RESOLUTION`). Belt stage on the local Mac for 30
tanks: 0.79 ms at 97 × 3, 0.51 at 48, 0.38 at 24, 0.32 at 16; the tick stops falling visibly below
48. Turning at 48 is within 0.2 % of 97, and drifts 1 % at 24 and 2 % at 16; 16 fails the slope law
on gravel. The three lateral points are Simpson's nodes (both shoe edges and the centre), exact for
lateral pressure through a cubic profile.

## What was rejected, and why

- **Prescribed conveyor with delayed billing.** It supplied unlimited momentum against finite
  belt inertia. Bare belt inertia followed by a separate brake solve also let the hull creep
  while the brake erased only belt motion. The constrained-response row replaces both.
- **Exact per-point Newton minimization and a latched sliding regime.** Contact rows need bounded
  work, and their final brake regime must depend on final totals. The capped row retains the
  owner re-solve and response metric without a convergence panic or a second regime owner.
- **The belt fully in the solver.** 46 segments and about 44 constraints per tank at rest. It passed
  the card's laws but for the slope hold, by under 1.3× the precision on speed. A hull is one body,
  so Avian's colouring puts half of those constraints in the overflow colour, solved on one thread
  (22 of 44), and the physics step priced 9.0 ms against the sampled channel's 1.0 ms.
- **A custom reaction law for pieces.** A clamped explicit impulse that held a loaded piece as
  ground. The pile's reaction ratio read 0.58 / 0.56 / 0.012 against the required 1.0, and in the
  loose heap it moved 39 / 49 pieces against the belt segments' 17 / 18. Local ram, first 4 s after
  impact: belt stage 2.8 to 4.4 ms against 1.1, and up to 64 ticks more than two late against
  none. It was also the larger code: its removal is −1548 +184 lines.
- **The soft run** (2026-11-14 to 2026-12-11). One convex collider per
  side of the rest belt's outer face, read as links of the belt's pitch, each carrying `k' × link`
  and `c' × link` as a compliant contact (a patch to the vendored Avian), shared among the pieces
  on it by depth. Its datum was the rest outer face, so a piece's force added to the ground's
  under the same belt: a hull on a broad loose slab `h` high rose about `h/2` where the same slab
  fixed lifted it `h` (DERIVED). A piece under part of a shoe loaded the whole link, the contact
  had no engagement ramp, a contact on a lateral cap carried one link's law outside the links'
  budget (a `StandIn`), and a contact's law was read once at the narrow phase. Moving its datum to
  the droop envelope measured worse: the straight drive's heave peak rose from 14.9 to 24.1 m/s²
  and the hull's rise from 0.15–0.18 to 0.26–0.39 m (MEASURED 2026-11-14). The run face has none of
  these: its rows start from the belt's face at their station and are bounded at the support's own
  load on the piece.
- **Pinning** (2026-12-11 to 2026-12-25). One statics test a step judged each loose piece under a
  station: pinned where its rests returned its load, it was locked for the step as ground to the
  sampled support, its load passed to its chain's ends; free, it met the run. MEASURED on hosted
  runners (`.agents/scratch/pin-need-verdict-2026-12-25.md`; the arm without the pin shared the load
  by station, the next entry, except where a line names another; the form that landed is not in
  these figures):
  - *It trapped tanks for good* (MEASURED, #504). A held piece was ground to the hull too, and the
    hull's own push was no part of the test, so a tank could keep its own obstacle in place. In the
    shuttle over the hall's and the house's rubble 4 of 36 tank drives stood 119 to 137 s at full
    throttle; with every piece let go at 90 s, the same four starts drove off within a second.
  - *The verdict alternated* under a moving track, 7.6 to 17.3 changes a second in the shuttle drive
    (DERIVED from the counts), and a tank waking on rubble was bumped up to 0.211 m, against 0.022.
  - *A held piece resisted the turn.* The pivot that prompted the question reached 0.92 of its angle
    on clear ground in two of three starts, and all of it in all three without the pin, on the free
    path before its whole load was returned; the scene has not been run since. On a flat
    layer of boxes a held layer turned the hull further than clear ground: 0.929 rad, against 0.834
    without and 0.823 on clear ground.
  - *What it hid* was a fault of the free path, whose rows returned only the load of the stations
    that had contact points, so a hull sank on any piece spanning several links. Parked on that
    layer it stood at 0.336 m, at 0.479 with the whole load bounded and at 0.485 pinned.
  - *On heaps the hull rides lower without it*: 0.009 to 0.026 m on average through the heap against
    0.101 to 0.114 pinned, 0.164 to 0.228 through the yard against 0.228 to 0.342, and at the ground
    against 0.105 to 0.131 at rest after the heap pivot. The cause is not traced. Through the heap
    the rows returned 57 to 76 % of the law's load; in the hall they returned about all of it and
    the hull still rode lower, so a load not returned is not the whole of it.
  - *Cost.* Reading, judging, settling and closing the contact took 31 % less in the hall, 41 % in
    the shuttle and 57 % in the heap pivot; the bounds that replace the verdict are outside those
    figures. The whole tick on the box layer took 4.39 to 4.40 ms against 4.09 to 4.14 pinned.
  - *What is worse without it.* The fastest piece on the heap reached 11.2 m/s against 6.5, rigid
    overlap in the yard 0.24 m against 0.08, and the worst shuttle start ran 143 ticks over budget
    against 66.
  - *What is left.* A board under a parked track slides 19 cm in 29 s and keeps the tank awake; the
    owner accepted it on 2026-12-26 as imperceptible in battle. One heap start of nine never rests.
    Both are MEASURED on this form, on ground that still gave its whole strength at once
    (`.agents/scratch/rubble-fresh-look-2026-12-26.md`). A plank lying on bricks can jump under a
    creeping tank until timber breaks under a press (#436).
- **Other ways to share a piece's load between its rows.** A share fixed for each station before the
  solve, by the lever rule along the hull, was built first: a station whose rows were clear of the
  belt lost its share, up to a third of the load on a tilted piece (DERIVED), and two corners of one
  end shared or did not by where a link boundary fell between them. One group shared evenly gives a
  hull on a long piece no pitch stiffness until an end comes off. So do the lever rule's weights
  where a row needs what it already holds, as the last solve reads it, and not what its overlap asks
  for: any split that balances the hull is then a rest. Come down 3° nose up and nose down on a loose
  3 m slab, the hull stood at +3.5° and −2.6° after 20 s and was still leaving level; it comes within
  0.3° of level from both now, and within 0.1° on the same slab fixed (MEASURED locally, one run
  each, the tank kept awake). Weights by inverse distance move the rows' centre 0.2 to 0.9 of the way
  the law's moves (DERIVED). Solving the plate again over the feet that bear, none past what its row
  asks for, would hold the centre too; it has to carry each row's place and the load's moment into
  every substep and still say what a load outside the bearing feet does, which costs more than the
  centre's error (*Known differences*).
- **A run cut from the belt round the drooped wheels.** The envelope is the rest belt moved out
  along its own normals, and the arms carry the drooped wheels fore and aft of it. On the shipped
  tanks such a run stood up to 92 mm past the envelope at one end and up to 31 mm inside it at the
  other (DERIVED), where the law's load on a piece was returned by nothing.
- **Ground that remembers its force under a long piece.** The engine starts a pair of more than four
  manifolds from nothing each step, and ground gives one a triangle, so a 29.6 kg board pressed at one
  end returned 0.12 to 0.18 of the law's load. Two forms that kept the force returned 0.83 to 0.96,
  and the board's ends moved 32 to 136 mm in 5 s against 34 (MEASURED,
  `.agents/scratch/rubble-fresh-look-2026-12-26.md`).
- **Belt segments, with side plates meeting pieces.** 0.3 m sprung slabs over the wheels' travel,
  their outer faces on the droop envelope, the sampled support shadowing the ground beside a piece
  across the whole shoe. On the house heap they shook pieces back and forth under the belt and
  carried the hull higher and rougher than the soft run did. MEASURED 2026-11-15, 48 starts per
  case, each start paired with the soft run's (median [quartiles]; the difference is the paired
  median with its bootstrap 95 % interval; a reversal is a touched piece's velocity along the
  hull changing sign above its rest speed):

  | case, reading | belt segments | soft run | paired difference |
  |---|---|---|---|
  | pivot, reversals | 26 [8, 76] | 0 [0, 1] | −26 [−48, −15] |
  | pivot, heave rms (m/s²) | 1.97 [1.41, 2.68] | 0.33 [0.23, 0.90] | −1.37 [−1.81, −1.07] |
  | pull, reversals | 6 [2, 24] | 0 [0, 0] | −6 [−11, −4] |
  | pull, heave rms (m/s²) | 2.71 [1.90, 3.22] | 1.14 [0.95, 1.48] | −1.38 [−1.68, −0.88] |
  | full pedal across, heave rms (m/s²) | 2.83 [2.34, 3.49] | 1.93 [1.48, 3.04] | −0.74 [−1.18, −0.44] |
  | full pedal across, heave peak (m/s²) | 22.6 [15.5, 31.3] | 17.1 [12.0, 25.4] | −6.2 [−12.0, −2.8] |
  | full pedal across, hull rise max (m) | 1.08 [0.61, 1.59] | 0.17 [0.15, 0.28] | −0.81 [−1.29, −0.59] |
  | full pedal across, stop's lift share | 0.15 [0.10, 0.21] | 0.33 [0.26, 0.51] | +0.16 [+0.14, +0.32] |
  | 0.3 pedal across, reversals | 52 [10, 81] | 0 [0, 0] | −52 [−72, −32] |
  | 0.3 pedal across, heave rms (m/s²) | 1.34 [0.96, 1.68] | 0.45 [0.23, 0.80] | −0.74 [−0.91, −0.62] |
  | pivot, slept after stopping | 39 of 48 | 47 of 48 | +0.17 [+0.06, +0.29] |

  The two trees also differ by the gear law (`architecture.md` §5a), which decides the 0.3-pedal
  crossing's gears: the segments' tree crossed in 3 of 48 starts within 40 s, the soft run's in 21.
  The other three cases read alike on the soft run with that law and without it (MEASURED, the
  same 48 starts: no paired interval excludes zero).
- **Exact-triangle terrain clipping.** It added 5.3 ms per tick for 30 tanks (4.2 to 9.4 ms p50,
  local); fixture loads moved 0.04 % on flat ground once replaced by facet samples. Convex overlays
  stay for solids, where the facets are few and the outline matters.
- **Stiffness following the covered width.** On the belt segments it halved the loose-heap climb
  (rise max 0.185 / 0.223 m to 0.104 / 0.113 m) and has no basis in a rigid shoe. The width enters
  the sampled channel only through its quadrature over ground.
