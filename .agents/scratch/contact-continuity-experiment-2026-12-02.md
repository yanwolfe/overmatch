# Contact-continuity experiment, 2026-12-02

Subject: the game's building-destruction model, game state only. Loose rubble pieces on the server,
and why a still-looking pile keeps being simulated. Lane `lane/agent-a288c5aba24cd8dd6`, against
main's tip 9a78b68e5. Every number is MEASURED on this Mac (drive, run and window named) unless
labelled DERIVED.

## The answer

The forecast was that fixing the two solver causes saves nothing under tanks but lets tank-free
piles sleep sooner. Under tanks it is wrong for the friction fix; for tank-free piles it holds only
loosely, because how soon a pile sleeps is close to a lottery on every arm.

Fix the turned friction basis (F) and nothing else. With the friction warm start kept in world
space, resting rubble stops creeping (median drift 4.4–7.8 mm/s on base, 0.30–0.52 mm/s under F,
in all five drives of house_0074 felled alone), and under tanks it saves rather than nothing: awake pieces in tank islands
fall 42 % on W1 and 20 % and 18 % on two variants of it, all at one of the two breaches. It meets
two go lines (W1 −42 %, W3 13.25 s) and halves W1's tick on this Mac. It is an upstream bug fix:
the draft is `upstream/avian-friction-warm-start-turned-basis.md`.

Matching every pair (W) makes rubble worse on every reading; dropped. Carrying new ids (N) lets
tank-free piles sleep sooner than base in six draws of six, and with F (FN) it gives the best median
(14 s against base's 45 s), but under tanks both raise awake pieces by 37–51 %. N meets the W3 line
and FN the arm M line, each once; neither is built as it stands.

A tank-free pile is one island, so it sleeps only when its least settled piece does. The same house
on the same build sleeps after 25 s or 116 s depending on when it is felled and what falls with it,
and every arm spans a factor of four or more. The W3 line reads one draw from that spread.

## Arms against the go lines

| arm | W1 awake pieces in tank islands, change (go: −20 % or more) | W1 arm M held (go: 0.60) | W3 seconds from felling to zero awake (go: 15 or less) | verdict |
|---|---:|---:|---:|---|
| base | 336.6 / tick | 0.480 | 38.25 | |
| W | +74 % | 0.379 | 74.66 | none met; worse everywhere; dropped |
| F | **−42 %** | 0.366 | **13.25** | two met; build |
| WF | +51 % | 0.472 | 18.09 | none met; dropped |
| N | +51 % | 0.471 | **10.25** | W3 met; W1 worse by half; not built as it stands |
| FN | +37 % | **0.631** (0.553 in tank islands) | 57.81 | arm M met, by more still pieces left awake; W1 worse; not built as it stands |

MEASURED: W1 is `scripts/aws/drive/e3-junction-shuttle.json`, ticks 260–14300 (the range every W1
run reached); W3 is `.agents/scratch/rest-per-piece-recount/fell-0074.json`, house_0074 felled at
tick 320. Base, W, F, WF and N ran each drive twice, FN W3 twice and W1 once; the two runs of an arm
are equal on every count and every world field (repeat check under "What looked wrong"), so each
cell is both runs. Arm M's share is over all of W1's awake piece-ticks, as the re-count measured
it. With a hold of arm M on top, the awake pieces it would leave per W1 tick are base 239, F 150,
FN 189, N 343, WF 388, W 505 (DERIVED: awake per tick × (1 − held share)): F stays ahead.

The readings behind the lines:

W3, from the felling to zero awake (both runs):

| arm | awake pieces / tick | rest-timer resets / tick | push changes / tick | cold loaded points / rested piece-tick | turned-axis share | arm M held | rested creep 5–15 s / 15–30 s, mm/s |
|---|---:|---:|---:|---:|---:|---:|---|
| base | 730 | 0.51 | 56.8 | 0.468 | 0.832 | 0.832 | 7.81 / 5.91 |
| W | 710 | 0.39 | 51.7 | 0.372 | 0.804 | 0.881 | 7.38 / 5.73 |
| F | 641 | 0.26 | 9.3 | 0.243 | 0.0004 | 0.715 | 0.35 / asleep |
| WF | 643 | 0.26 | 9.6 | 0.196 | 0.0005 | 0.758 | 0.34 / 0.31 |
| N | 577 | 0.30 | 18.8 | 0.301 | 0.788 | 0.628 | 4.70 / asleep |
| FN | 562 | 0.16 | 7.6 | 0.184 | 0.0008 | 0.923 | 0.26 / 0.22 |

The turned-axis share is the share of warm-started friction points whose warm start, applied along
the new directions, misses the stored impulse by at least 0.01 of the piece's weight over one
substep. Creep is the median displacement of rested pieces over 1 s, sampled every 32 ticks. Arm
M's share falls when an arm ends the window early (F, N): the late ticks, where the hold keeps
most, are missing.

W1, ticks 260–14300 (both runs; FN one run):

| arm | awake / tick | in tank islands / tick | per tank | resets / tick | push changes / tick | cold loaded / rested piece-tick |
|---|---:|---:|---:|---:|---:|---:|
| base | 459 | 336.6 | 168.3 | 0.89 | 42.6 | 0.958 |
| W | 814 | 586.4 | 293.2 | 2.02 | 101.7 | 0.491 |
| F | 236 | 194.3 | 97.2 | 0.52 | 16.7 | 0.471 |
| WF | 735 | 507.3 | 253.7 | 1.89 | 78.5 | 0.454 |
| N | 649 | 509.5 | 254.8 | 1.31 | 65.7 | 0.918 |
| FN | 514 | 461.6 | 230.8 | 0.56 | 35.6 | 0.415 |

Avian's own sleep on W1 (pieces awake / asleep / frozen, run 1, at 0, 100, 200 and 300 s from tick
260): base 5/0/0, 407/48/352, 360/76/375, 371/63/437; F 5/0/0, 377/15/384, 229/106/511, 26/1/822.
Under F the field around the tanks can empty and freeze between passes; on base it never does.

Beyond the brief's two drives, each MEASURED once:

Under tanks, awake pieces in tank islands per tick, F against base:

| drive | ticks | base | F | change |
|---|---|---:|---:|---:|
| W1 | 260–14300 | 336.6 | 194.3 | −42 % |
| W1, held 14 km/h instead of 15 (`workloads/w1-v1.json`) | 263–10280 | 578.4 | 461.9 | −20 % |
| W1, 20 m out and back instead of 22 (`workloads/w1-v2.json`) | 260–17169 | 488.5 | 399.6 | −18 % |

Tank-free piles: house_0074, the one house here that reliably shatters into a pile, seconds from
its felling to zero awake. The felling-time drives are W3 with the felling moved
(`workloads/w3-at-*.json`, felling tick 328–352); the six-house drive is `e1-fell-6` observed for
300 s (`workloads/fell-6-300.json`).

| felled | base | F | N | FN | W | WF |
|---|---:|---:|---:|---:|---:|---:|
| alone at 10.0 s (W3) | 38.25 | 13.25 | 10.25 | 57.81 | 74.66 | 18.09 |
| alone at 10.25 s | 42.56 | 7.56 | 32.84 | 8.16 | | |
| alone at 10.5 s | 25.25 | 35.28 | 18.69 | 11.12 | | |
| alone at 10.75 s | 48.31 | 21.75 | 41.38 | 26.72 | | |
| alone at 11.0 s | 52.84 | 127.41 | 37.84 | 16.00 | | |
| with five other houses at 10 s | 116.4 | 30.0 | 30.5 | 12.1 | | |
| median of the six | 45.4 | 25.9 | 31.7 | 14.1 | | |
| within 15 s | 0 of 6 | 2 of 6 | 1 of 6 | 3 of 6 | | |
| sooner than base on the same drive | | 4 of 6 | 6 of 6 | 5 of 6 | | |

Felling-time rows from ticks; the six-house row from the 1 s stats lines. The 10.75 s base drive
ran twice: its first run ended at start-up when a client reconnected ("a scripted tank was
replaced"), before the felling.

On the felling-time drives the per-tick readings do not scatter the way the sleep times do:
turned-axis share 0.78–0.80 on base and N, 0.0002–0.0011 on F and FN; rested creep 5–15 s
4.2–5.6 mm/s on base and N, 0.28–0.52 on F and FN; push changes per tick 18–26 on base, 19–35 on
N, 6–24 on F, 4–11 on FN.

The twelve-house drive (`e2-fell-12-every-20s`) left piles only twice: house_0005 (213 pieces on
base, 204 under F) slept after 5.1 and 6.1 s; house_0025 left 28 pieces on base (2.8 s) and 722
under F (104.7 s).

What a player would see, from the counts: on base, a settled pile keeps shuffling by a few
millimetres a second for half a minute or more, and the rubble round a working tank stays restless.
Under F the pile goes still within seconds of landing (under a millimetre a second), a fifth to two
fifths fewer pieces stay awake round the tanks, and the server has more headroom; how long the
pile stays simulated after it looks still varies as much as before. W keeps more rubble moving
everywhere. N and FN look like F on a pile far from tanks (FN as still as F) and like a busier
base round a tank.

## Each arm's mechanism

Paths are under `vendor/avian3d-0.8.0-overmatch/src/` unless they start with `src/`. One
environment variable picks the arm, `CONTACT_CONTINUITY_ARM`, read once by
`src/avian_ext/mod.rs::experiment_arm` (unset is base; anything but `base` or the letters W, F, N
panics) into three statics, all off on base.

**base.** Main's tip with the counting code, which changes no world field (proof under "What
looked wrong").

**W, every touching pair matched.** `NarrowPhase::update_contacts` calls the game's matcher
(`ContactMatcher`, served by `src/avian_ext/contact_match.rs::match_pair`) only under
`contacts.manifolds.len() <= 4 && self.config.match_contacts`
(`collision/narrow_phase/system_param.rs:976`), behind upstream's own TODO: "This condition is
pretty arbitrary, mainly to skip dense trimeshes". A pair with five or more manifolds skips
matching, and every point of it starts cold (`ContactPoint::new` zeroes the warm starts). W ORs
the gate with `narrow_phase::EXPERIMENT_MATCH_ALL_MANIFOLDS`. Whose code: upstream's gate.

**F, the friction warm start survives a turned basis.** `ContactConstraint::generate`
(`dynamics/solver/contact/mod.rs:148`) takes its two friction directions from
`compute_tangent_directions` (`:521`): the first is the direction of the bodies' relative linear
velocity in the contact plane (`velocity1 - velocity2`; `any_orthonormal_vector` only at exactly
zero), the second its cross product with `-normal`. `store_contact_impulses`
(`dynamics/solver/plugin.rs:1058`) keeps the friction impulse as its two components along those
directions, `ContactPoint::warm_start_tangent_impulse: Vec2`; the next step hands them to
`ContactTangentPart::generate` (`contact/tangent_part.rs:37`) and `ContactConstraint::warm_start`
(`contact/mod.rs:283`) applies them along that step's directions. At rest the relative velocity is
solver noise, so the directions turn by any angle from tick to tick and the warm start pushes the
right amount the wrong way. F adds `ContactPoint::warm_start_friction: Vector`, the same impulse in
world space, built in `store_contact_impulses` as `t.x * tangents[0] + t.y * tangents[1]` from
`ContactConstraint::tangent_directions()`; copied wherever a warm start is copied (both branches of
upstream's `ContactManifold::match_contacts`, the game's `contact_match::take`); negated by
`ContactPoint::flip` and `flipped`; zeroed by `new`. With `contact::EXPERIMENT_FRICTION_WORLD` on,
`generate` re-expresses it along the new directions by two dot products. The 3D friction limit is
a circle (`clamp_length_max`, `contact/tangent_part.rs:238`), so where the directions point has no
other effect. Whose code: upstream's, unchanged on upstream `main` (GitHub, read 2026-12-02).

**WF.** Both.

**N, new ids carried (the optional arm).** The largest new-id source is `pruned_last` (below): a
point whose ids were among those `ContactManifold::prune_points` dropped on the tick before. Its
pair had no point with its ids, so the matching law leaves it cold. N
(`src/avian_ext/contact_match.rs::carry_new_ids`, behind `EXPERIMENT_CARRY_NEW_IDS`) runs the law
first; then each known-id point it left cold takes the warm starts (normal, tangent, friction) of
the nearest previous point no point took by the law whose two anchors each lie within
`distance_threshold` (0.1 × length unit, the bound unknown ids use), in either orientation; k
takers of one previous point share it 1/k. It is upstream's own TODO in the same function, "For
unmatched contacts, apply any leftover impulses from the previous frame" (`system_param.rs:997`),
done in the game's matcher. Whose code: the four-point cap is upstream's (`prune_points`, called at
`system_param.rs:949` for a manifold of more than four points); its selection order is the fork's
bearing-first patch (`OVERMATCH_PATCH.md`, "Bearing-first manifold pruning"); the matcher is the
game's.

**FN.** F and N.

## Pairs over four manifolds

Base run 1 of each drive; W3 from the felling to zero awake, W1 ticks 260–14300.

| | W3 | W1 |
|---|---:|---:|
| piece-on-terrain pairs / tick | 552 | 334 |
| of them over four manifolds / tick | 18.5 (3.4 %) | 49.4 (14.8 %) |
| manifolds per such pair | 5.9 | 7.2 |
| pair-ticks by manifolds, 5–8 / 9–16 / 17–32 / more | 22,670 / 1 / 0 / 0 | 573,206 / 102,982 / 14,241 / 2,790 |
| terrain points on such pairs | 11 % | 38 % |
| matcher comparisons on them / tick (new × old points) | 9,186 | 43,925 |
| piece–piece pairs / tick; over four | 1,573; none | 881; none |
| piece–tank pairs / tick; over four | 0 | 59; none |
| pieces on standing building chunks or map objects / tick; over four | 4.9; 5 pair-ticks in all | 192; 3 pair-ticks in all |

Every pair over four is, to within eight pair-ticks, a piece on the terrain. The terrain is a
heightfield (`src/terrain_grid.rs:1133`), and parry 0.31.1's heightfield query keeps one manifold
per triangle touched (`query/contact_manifolds/contact_manifolds_heightfield_shape.rs`,
`sub_detectors` keyed by triangle index, one `manifolds.push` each). Under tanks, pieces pressed
into the ground span more triangles: 14.8 % of terrain pairs against 3.4 %. On W1 base these pairs
are the largest origin of cold loaded points, 0.63 of them (W3: 0.20), which is why W looked
promising.

## The new-id source split

A new-id point is a cold point whose two feature ids its pair did not have, in either order, on
the tick before. "Loaded" means it ends the tick with a normal impulse of at least 0.1 × its
piece's weight over one substep (`src/net/rest_count.rs`, `LOADED_SHARE`). Each point counts in the
first source that fits. Base run 1 of each drive, windows as above.

| source | W3 all | W3 loaded | W1 all | W1 loaded |
|---|---:|---:|---:|---:|
| `pruned_last`: its ids were among the points `prune_points` dropped the tick before | 56.7 % | 82.4 % | 69.5 % | 86.6 % |
| `fresh_full`: none of these, in a full four-point manifold | 29.2 % | 10.7 % | 16.7 % | 7.3 % |
| `fresh_under_four`: none of these, in a manifold of fewer than four points | 12.6 % | 3.8 % | 12.8 % | 4.0 % |
| `reduced_last`: its ids were on the pair before the game's `reduce_contacts` the tick before | 1.5 % | 3.0 % | 1.0 % | 2.1 % |
| `supplement`: a terrain supplement id (`solid_ground::SUPPLEMENT`) | 0.03 % | 0.05 % | 0.05 % | 0.08 % |
| points | 896,271 | 154,955 | 4,179,083 | 975,812 |
| piece–piece / piece–terrain / other / piece–tank | 76 / 24 / 0 / 0 % | 63 / 37 / 0 / 0 % | 66.6 / 27.3 / 6.1 / 0.01 % | 73.2 / 23.7 / 3.2 / 0.02 % |

The source is the four-point cap: where a face or edge offers more than four candidate points,
`prune_points` keeps four, and near-equal candidates trade places from tick to tick. The point that
comes back starts cold, and the point it displaces leaves with its warm start.

## Cost

Relative, this Mac only; the hosted allocation is unmeasured. Mean over every recorder tick of the
drive, W1 up to tick 14300, run 1 / run 2:

| arm | W3 tick ms | W3 narrow phase ms | W3 solver ms | W1 tick ms | W1 narrow phase ms | W1 solver ms |
|---|---|---|---|---|---|---|
| base | 7.30 / 7.12 | 0.78 / 0.79 | 1.25 / 1.22 | 21.48 / 24.43 | 2.85 / 3.15 | 4.99 / 5.75 |
| W | 13.16 / 12.88 | 1.48 / 1.43 | 2.76 / 2.76 | 36.71 / 38.62 | 4.37 / 4.40 | 8.62 / 9.14 |
| F | 3.87 / 3.76 | 0.41 / 0.40 | 0.41 / 0.40 | 11.63 / 11.44 | 1.12 / 1.08 | 2.31 / 2.32 |
| WF | 4.74 / 4.31 | 0.50 / 0.46 | 0.56 / 0.53 | 32.00 / 30.93 | 3.63 / 3.51 | 7.31 / 7.04 |
| N | 3.26 / 3.32 | 0.35 / 0.35 | 0.29 / 0.29 | 32.62 / 29.27 | 3.80 / 3.46 | 8.02 / 7.07 |
| FN | 9.91 / 9.06 | 1.09 / 1.04 | 1.98 / 1.75 | 27.38 / – | 2.98 / – | 6.59 / – |

Solver is warm start + solve + relax. The repeats bound the noise: up to 10 % on W3 and 14 % on W1
(base, 21.48 against 24.43 ms) for one build on one drive. On the W1 variants, base against F: 53.7
against 28.7 ms (14 km/h) and 30.9 against 22.8 ms (20 m).

Cost follows the awake pieces, not the arm. The physics step per awake piece-tick on W1 is 24.9 µs
on base, 23.9 on W, 24.0 on F, 22.5 on WF and 27.1 on N (run 1, ticks 260–14300). On W3 over ticks
321–647, while every arm's pile is awake, the tick per awake piece-tick is 32.3–32.7 µs on base and
33.8–35.2 µs on W, F, WF and N (both runs), within twice the repeat spread. F's own work, two dot
products per point and one vector per stored point, does not show. The matcher on pairs over four
makes 9,186 comparisons per tick on W3 and 43,925 on W1; their time is not separable from the noise
either, and W's rise is its extra awake pieces.

W1 runs slower than real time (W 23.8–24.7 Hz, N 26.7–28.4, WF 27.6–28.4, base 28.5–30.8; F 32.0)
covered fewer ticks in their 600 s, which is why the W1 readings stop at tick 14300.

## What looked wrong

- **Matching more makes rubble worse.** W was expected to help: on W1 base the pairs over four are
  the largest origin of cold loaded points (0.63). Instead W doubles W3's time to zero awake and
  raises W1's awake pieces in tank islands by 74 %, in every tank and half (table below), and WF is
  worse than F on both. Part of a cause is F's: without it every newly warm-started point on those
  pairs gets its friction along turned directions. The rest is not measured. The matching law
  admits a same-id predecessor at any distance, and on a heightfield pair the ids are
  triangle-local and repeat across the pair's manifolds, because Avian's
  `convert_contact_manifolds` (`collision/collider/parry/contact_query.rs:266`) keeps no subshape
  index (`subshape1` and `subshape2` are used nowhere in the vendored crate). A new point can
  inherit the impulse of a point on another triangle. Terrain pairs of two to four triangles carry
  the same exposure today. Upstream's gate comment gives cost as its reason; here it also hides an
  identity problem.
- **F's gain under tanks sits at one breach.** By tank and by half of each drive's range (tank 1
  is the one with the larger pile):

  | drive, arm | tank 0, first half | tank 1, first half | tank 0, second half | tank 1, second half |
  |---|---:|---:|---:|---:|
  | W1 base | 101.7 | 213.7 | 94.2 | 263.7 |
  | W1 W | 174.0 | 378.5 | 166.0 | 454.2 |
  | W1 F | 116.3 | 167.3 | 88.1 | **17.0** |
  | W1 WF | 99.0 | 340.6 | 83.6 | 491.5 |
  | W1 N | 122.4 | 332.4 | 163.3 | 401.0 |
  | 14 km/h base | 135.7 | 354.6 | 135.1 | 531.4 |
  | 14 km/h F | 138.1 | 316.5 | 144.7 | 324.6 |
  | 20 m base | 100.7 | 364.7 | 102.7 | 408.8 |
  | 20 m F | 107.7 | 252.6 | 99.8 | 339.2 |

  At tank 1, F is lower in all six cells (−11 % to −94 %); at tank 0 it is within −6 % to +15 %.
  W, N and FN are higher in all four W1 cells.
- **A pile's time to sleep is decided by its least settled piece.** Each big pile is one island
  whose awake count stays at 560–800 until the island sleeps all at once, so the time is a maximum
  over hundreds of pieces. FN is the stillest arm on every per-tick reading of W3 (fewest resets,
  fewest push changes, fewest cold points, creep 0.2 mm/s, arm M 0.923) and still kept house_0074
  awake for 57.8 s; on base the same house sleeps after 25.3 to 116.4 s across six drives that
  differ only in when it falls and what falls with it. Creep is net displacement over a second, so a
  piece shaking in place shows none of it. The go line on W3 reads one draw from that spread.
- **Arm M's held share falls under F** (W1: 0.366 against 0.480). Not a worse hold: F leaves half
  as many pieces awake, and the ones left are the ones moving.
- **The counting code changes no world field.** Main's tip without it against the base build with
  it, W3: 4,845 common rows of 179 non-timing fields; 44 rows differ, all at rows 1–164, before the
  felling at tick 320, in start-up loading counters (broad-phase candidates, stationary-miss
  tallies, belt samples, colliders added, pose writes, process CPU reads); none after. Two runs of
  one build differ the same way (WF on W1: 18 rows, all at rows 1–66), and other repeats differ in
  no row at all (base on W3; base on W1 over 17,143 rows, at 30.8 against 28.5 Hz). Every repeat of
  every arm is equal on every count. The world is tick-deterministic at any pace, so repeats show
  only timing spread.
- **`ContactPoint::flip` negates both `Vec2` friction components** (`collision/contact_types/mod.rs`).
  With a velocity-derived basis, swapping the bodies reverses the first direction and keeps the
  second, so the right remap negates only the second. A world vector negates correctly. Nothing in
  the crate or the game calls `flip` or `flipped`.
- **Most felled houses leave few loose pieces.** Of the eighteen fellings in the six- and
  twelve-house drives on base, house_0074 left 818 loose pieces and house_0005 213; the other
  sixteen left 0–28. house_0025 left 28 on base and 722 under F: whether a house shatters into a
  pile is itself path-dependent.

## Unknowns

- What keeps a still pile awake once F removes the creep: a piece shaking in place, a piece rocking
  on an edge, or cold points (with F, 85 % of push changes on the twelve-house drive coincide with a
  cold loaded point on the tick or the one before). Settled by logging, per tick, the piece with the
  largest sleep-test energy (`src/avian_ext/rest_test.rs`) in each awake island of a still pile,
  and its contacts' origins.
- Why W hurts. Settled by a W arm whose known-id matches on terrain pairs also need both anchors
  within `distance_threshold`, or whose feature ids carry the triangle index; if either makes W
  neutral or better, the identity loss is the cause.
- Why F helps at tank 1's breach and not at tank 0's.
- What F costs or saves on the hosted allocation; every cost here is relative and local.
- What F looks like. No capture was made; the readings are drift in mm/s and the time to sleep.
- Whether N can keep its tank-free gain without its cost under tanks. N's carry has no speed
  condition, so a new point on a sliding piece inherits a neighbour's impulse as readily as one on a
  resting piece; whether that is what costs under tanks is unmeasured. The next arm is F with N's
  carry only on pairs whose relative speed is under the sleep threshold, on the same drives.

## What F becomes

An upstream-adoptable bug fix: the stored components mean nothing once the directions turn, and
the fix leaves upstream's choice of directions alone. Draft:
`upstream/avian-friction-warm-start-turned-basis.md` (not sent; the diff applies to the pristine
crate, the library compile check was not run). In the fork it becomes a kept patch of the first
kind, the draft's form (the field in world space) rather than this experiment's switch and second
field, with a guard test built from the draft's witness and a section in `OVERMATCH_PATCH.md`. N,
if it is ever built, needs no new seam: it lives in the game's `ContactMatcher` hook.
