# Rest per piece: design, 2026-12-02

Subject: the game's building-destruction model, game state only: loose rubble pieces, Avian's
island sleep, and the game's freeze and thaw (`src/debris/freeze.rs`). A paper design: nothing was
built or run. Engine facts were read in `vendor/avian3d-0.8.0-overmatch/src/` (`V/` below) and in
the game's `src/` at main 345200156.

Sources: CAP = `.agents/scratch/capacity-runs-2026-12-01.md` (hosted, two cores); DIAG =
`.agents/scratch/shattering-sites-diagnosis-2026-12-02.md` (local, instrumented); FCOST =
`.agents/scratch/frozen-piece-cost-design-2026-12-02.md`; REWAKE =
`.agents/scratch/freeze-rewake-fix-design-2026-12-02.md`; PATCH =
`vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md`. A number marked ASSUMED is an input nobody
has read or measured; every DERIVED number that uses one says so.

## Decision summary

- **Mechanism (candidate A).** The freeze judges each piece instead of each island. A loose piece
  turns static once it has passed the engine's rest test for the engine's rest time, rests on
  fixed or frozen matter, touches nothing that is not itself at rest, and takes a steady push from
  the awake bodies it touches. It turns dynamic again when a moving body is about to touch it,
  when that push changes by more than would move it if it were free, when game code pushes it, or
  when its fixed support changes. A thawed piece frees a neighbour only by moving or by passing a
  push on, so a thaw stays local.
- **Class.** Game logic in `src/debris/freeze.rs`. No fork line, no `upstream/` draft, no new
  constant: it reads Avian's `SleepTimer`, `TimeToSleep`, `SleepThreshold` and the contact
  graph's stored normal impulses. It is a property of rest, applied to the one kind the owner has
  let turn static (`DebrisPiece`).
- **Forecast.**
  - Shattered pile, nothing near: static about 10 s after the felling instead of 26–208 s
    (MEASURED today, CAP). Beside 30 tanks the tick falls from 30.6 ms to 7.5 ms from then on;
    over CAP's 75.6 s window the mean falls from 30.6 to 10.6 ms (DERIVED, section 6).
    Pessimistic: no saving.
  - Two working tanks: 26.8 ms today; 7.6 to 26.8 ms after. The share of their 573 awake pieces
    that would freeze cannot be derived from any existing measurement. The count decides.
- **Count first** (section 7): under a shuttling tank and in the shattered pile, per tick, the
  awake pieces that are at rest, touch only fixed matter or bodies at rest, lie outside every
  moving body's reach and take a steady push; and how often such a piece is disturbed.
- **Owner's question.** May a push travel into settled rubble one piece per tick instead of
  through the whole pile at once? Recommended: yes, judged by eye on a before-and-after clip of a
  tank ploughing a settled pile and of a support falling away under one.
- **Decision.** A is the mechanism. It is built only after the count. Go if at least 0.52 of the
  pieces a shuttling tank keeps awake would freeze (the share at which two working tanks beside
  30 meet the 18.75 ms bar, DERIVED in section 6), or if shattering piles are still in the game
  when the count reports.

## 1. Today's rules

### Avian: rest, islands, sleep

- **Rest test.** `V/dynamics/solver/islands/sleeping.rs::update_sleeping_states` asks the
  `RestTest` hook for every awake body each step. The game installs
  `src/avian_ext/rest_test.rs::at_rest` (`src/avian_ext/mod.rs::plugin`): Avian's
  `velocity_rest` (|v| under `SleepThreshold::linear` and |ω| under `SleepThreshold::angular`) or
  `v² + ω·I·ω/m` under the linear threshold squared. Defaults 0.15 m/s and 0.15 rad/s
  (`V/dynamics/rigid_body/sleeping.rs`), no game override (MEASURED, DIAG's census line).
- **Rest time.** A pass adds the step to the body's `SleepTimer`; a fail zeroes it. `TimeToSleep`
  is 0.5 s, 16 ticks (DERIVED: 0.5 s × 32 Hz, `src/sim_tick.rs::SIM_STEP`).
- **Islands.** `V/dynamics/solver/islands/mod.rs::PhysicsIslands::add_contact` unions the islands
  of two bodies on a touching, constraint-generating contact. `merge_islands` returns the other
  side's island when one side has no `BodyIslandNode`: a static body is never a link.
  `remove_contact` counts `constraints_removed`. The system `split_island`
  (`SolverSystems::Finalize`) splits one island a step, the `split_candidate` that
  `update_sleeping_states` picked: the island with a pending removal whose member has rested
  longest.
- **Sleep.** `sleep_islands` puts an island to sleep only when no member's timer is under
  `TimeToSleep` and `constraints_removed == 0`. One member failing once holds every member in
  the solver for 0.5 s more; a pending split holds them until it runs. `SleepIslands::apply`
  moves a pair to the sleeping set only when it touches and its other body is asleep or
  immovable (PATCH, "Resting misses stay active").
- **Wake.** A new touching contact with an awake body
  (`V/dynamics/solver/plugin.rs::apply_contact_status_change`; the game's
  `src/avian_ext/island_wake.rs::link_resting_contacts` takes out the case where neither side is
  awake); a body's type replaced (`wake_on_replace_rigid_body`); a body or collider of the island
  going (`V/collision/narrow_phase/mod.rs::remove_body_on`, `remove_collider_on`); `Sleeping`
  removed (`wake_on_remove_sleeping`); a sleeping body's pose, velocity or timer written
  (`wake_on_changed`); gravity changed. `WakeIslands::apply` skips an island that is awake, and
  zeroes the timers of members that were asleep only. A body entering the solver has its timer
  zeroed (`wake_on_enable_rigid_body`).
- **A body's rest is already a per-body fact.** The timer is per body. Only the consequence
  (leaving the solver) is per island.

### Avian: what a static body costs against an awake one

| Stage | Static body | Awake dynamic body |
|---|---|---|
| Broad phase (`V/collision/broad_phase/bvh_broad_phase.rs::collect_collision_pairs`) | queries nothing unless its proxy moved; a static proxy skips the static tree, so two static colliders never pair | queries the dynamic, kinematic, static and standalone trees when it moves |
| Narrow phase (`V/collision/narrow_phase/system_param.rs::update_contacts`) | no pair with static matter; a pair with an awake body is updated every step (recycling is off, `src/net/physics.rs::extensions`): bounds test, then the geometry query when within reach | every pair updated every step |
| Solver (`V/dynamics/solver/plugin.rs::prepare_contact_constraints`, `V/dynamics/solver/constraint_graph.rs`) | no solver body, no island node, no rest update; its contact with an awake body is a one-body constraint, solved in the last colours | a solver body; each contact a constraint |
| Game passes | 0.39 µs a tick (DERIVED from MEASURED ticks, CAP; split by stage in FCOST) | 30–32 µs a tick; 45 µs under working tanks (CAP) |

A body-type switch drops every pair of the body's colliders
(`V/collision/narrow_phase/mod.rs::remove_body_on`), moves their proxies between trees
(`V/collider_tree/update.rs`), re-inserts `ColliderOf` on each
(`V/collision/collider/collider_hierarchy/plugin.rs::on_collider_body_changed`), and adds or
removes the solver body and island node (`BodyIslandNode::on_remove` unlinks one body from an
awake island). The pairs are found again in the next step, cold.

### The game: freeze and thaw (`src/debris/freeze.rs`, as on main)

- **Freeze** (`freeze`, after the step). A sleeping island whose every body is a loose piece,
  that touches something outside itself, that no mover reaches and that nothing woke since the
  step, turns static whole. `FREEZE_PIECE_BUDGET` is 8 pieces a tick; an island passes alone
  whatever its size. Each piece records its pose bits (`Frozen`); the island records its
  colliders and those it touched (`FrozenIslands`).
- **Reach** (`Reach`). A mover is every awake body that is not static, and every piece the thaw
  frees (`Reach::movers`). Each of its solid colliders' shape bounds at its pose, grown by
  `dt·|v|` and its margin (`Reach::swept`), is tested against the static tree (`Reach::frozen`).
- **Thaw** (`thaw`, before the broad phase), an island at a time. Reach; load (`Loads::pushed`,
  called by `src/construction/breakage.rs::apply_deposits` and `cast_blast`); met (a sleeping
  island found touching a frozen one; REWAKE deletes it, not yet built); support (`body_disabled`,
  `entity_disabled`, `collider_gone`, `collider_left`, `collider_disabled`, `collider_sensed`,
  and `src/debris.rs::wake_on_static_moved`, judged by `thaw`'s `holds`).
- **Settings.** `FREEZE_PIECE_BUDGET` is the only one. Rest speed and rest time are Avian's.
- **Supports that go** wake what sleeps on them (`src/debris.rs::Carried::wake`): sleeping
  bodies only.

### The game: how a tank touches rubble

- A piece's contact colliders are on `Layer::Debris` and meet Terrain, Vehicle, Debris and
  TrackBelt (`src/construction/breakage.rs::piece_layers`).
- Hull: one convex child collider per proxy part on `Layer::Vehicle` against every layer
  (`src/tank/template.rs::spawn_proxy_parts`); bump stops on `Layer::Vehicle`
  (`src/track/bump_stop.rs`). Rigid contacts.
- Tracks: one soft run a side on `Layer::TrackBelt` against `Layer::Debris` only
  (`src/track/soft_run.rs::run_layers`), a compliant contact
  (`src/avian_ext/compliance.rs`). The sampled belt support never reads a collider that meets
  the soft run (`src/track/rubble.rs::RubbleQuery::supports`), frozen or not.
- A driven tank is never at rest: `src/track/sim.rs::commit_drivetrains` zeroes its `SleepTimer`
  in every step its pass does not find it at rest, before Avian's rest update.
  `wake_driven_tanks` removes `Sleeping` on drive demand.
- So every touching chain from a driven tank is one island that cannot sleep. CAP's 209 pieces a
  working tank counts awake pieces in islands holding a tank; it does not separate pieces being
  moved from pieces waiting for the island.

## 2. Candidates

| | What it is | Build | Saving | What a player could see |
|---|---|---|---|---|
| A | per-piece freeze, game-side | `src/debris/freeze.rs` and its readers; no fork | every piece at rest among things at rest leaves the solver at 0.39 µs | section 4 |
| B | per-body or sub-island sleep inside Avian | fork: the sleeping pair set, `SleepIslands`, `WakeIslands`, the contact wake and the island vote are all per island | the same pieces, at a sleeping piece's cost, which is above a frozen one's | the same as A |
| C | keep islands small | reduces to A or B | – | – |
| D | fewer pieces, or fewer sleep blockers | landing-law ground share (DIAG); REWAKE; sleeping an island with a pending split | removes shattered piles at the source; nothing for working tanks | fewer, larger pieces |

- **B, not recommended.** The solver already treats a body without a solver index as immovable
  (`prepare_contact_constraints`), but Avian ties `Sleeping` to the island in both directions
  (`sleep_on_add_sleeping`, `wake_on_remove_sleeping`). A per-body sleeper needs its own pair
  handling, vote and wake rule. That is a divergence from upstream's island design, not a bug
  fix, against 1,209 fork lines today (MEASURED, PATCH). It keeps the type switch's cost away,
  its one advantage. A sleeping piece's non-touching pairs stay active, which is why the freeze
  exists (CAP: 1.88 ms idle beside 253 sleeping and 107 frozen pieces against 1.30 ms beside 44
  and 450; not priced per piece). It has A's lag: an awake body pressing a resting one through
  an existing contact wakes nothing in Avian either.
- **C, no mechanism of its own.** What joins a tank to its rubble is `add_contact` on every
  touching contact: hull part, bump stop or soft run to piece, and piece to piece. A resting
  piece stops being a link only by losing its island node, which is leaving the solver: A
  (static) or B (asleep). Contact reduction removes manifolds, not the touch
  (`src/avian_ext/contact_reduction.rs`).
- **D, complementary and first.** The ground's share in the landing law (DIAG: cracks 704 → 10
  forecast) removes the shattered pile where it starts. REWAKE removes one re-wake. Neither
  touches a working tank's rubble: CAP's E3 sites were breaches, not shattered houses. Piles
  that do not shatter already sleep in 0.7–10 s (MEASURED, CAP). If the landing-law remedy
  lands, A's whole case is the working tank.
- **A, recommended**, subject to the count.

## 3. The recommended rule

### Terms, all engine facts

- **Rest speed** `v_r`: `SleepThreshold::linear` × `PhysicsLengthUnit`, 0.15 m/s today.
- **At rest**: a body whose `SleepTimer` has reached `TimeToSleep`, or that is asleep. This is
  the per-body half of `sleep_islands`' condition, and the complement of DIAG's "holder".
- **Moving**: a body whose velocity, as the step starts, fails the rest test.
- **Push change** of a piece: over its touching pairs with awake bodies present in both of the
  last two steps, the sum of `|J_now − J_before|`, `J` the pair's
  `ContactPair::total_normal_impulse` (stored each step by
  `V/dynamics/solver/plugin.rs::store_contact_impulses`). A pair's first value is its baseline.
  The push is **steady** when the change is under the piece's mass × `v_r`: applied to the piece
  free, it would leave it inside the rest test.

### Freeze, per piece (after the step)

A loose piece turns static when all hold:

1. it is at rest;
2. every body it touches is fixed matter, a frozen piece, or at rest;
3. at least one of them is fixed matter or a frozen piece (REWAKE's rule, per piece);
4. its push is steady;
5. no moving body's reach meets it (`Reach`, unchanged geometry);
6. nothing wrote its pose or velocity since the step.

At most `FREEZE_PIECE_BUDGET` pieces a tick, longest at rest first, pose bits breaking ties. A
sleeping island's pieces switch together or not at all, as today: one member's switch wakes the
island and zeroes the others' timers (`wake_on_replace_rigid_body`, `WakeIslands::apply`). A
sleeping island that holds another body stays asleep, as today. In an awake island a switch
restarts no neighbour's rest (`WakeIslands::apply` returns for an awake island).

Each frozen piece records its pose bits, its colliders, and the colliders of fixed matter and of
frozen pieces it touched.

### Thaw, per piece (before the broad phase)

A frozen piece turns dynamic when any holds:

1. **reach**: a moving body's collider could contact it in this step. Today's test, with
   "mover" narrowed from every awake body to moving bodies. A piece this thaw frees reaches in
   the same thaw only if it is moving, which a game push can make it;
2. **push change**: its push is not steady;
3. **game push**: `Loads::pushed`, unchanged;
4. **support**: a recorded collider goes, leaves its body, is disabled or turns sensor; or, for
   fixed matter, is changed in place or its body stops being static. Unchanged, except that a
   recorded piece's collider holds whatever its piece's body type: a supporting piece that thaws
   has not moved.

The met cause goes with REWAKE. A thawed piece keeps zero velocity; Avian zeroes its timer
(`wake_on_enable_rigid_body`), so it is not at rest again for `TimeToSleep`.

### What each term is for

- **Freeze 2** keeps everything a driven tank or a rocking chunk touches in the solver without a
  reach test, at any speed. It is one hop: a piece beside an unrested one waits; the piece
  beyond it does not.
- **Freeze 4 and thaw 2 are one test**, so a piece whose push keeps changing stays dynamic
  instead of cycling. The case: a tank awake but at rest on rubble, whose load on a piece moves
  by far more than a piece's mass × `v_r` from step to step.
- **Thaw 2 is what frees an anchor.** A frozen piece cannot show by its velocity that it is
  being pushed, and the piece pressed against it may end the step pinned and slow. The stored
  impulse is the only evidence. Static weight is not a change and thaws nothing: one tick of
  gravity is 0.31 m/s (DERIVED: 9.81 m/s² × 31.25 ms), twice `v_r`, so a rule on the push itself
  would spread through every load-bearing contact of a pile.
- **Freed pieces are not movers.** Today's wave treats each freed piece as a mover, which closes
  over every touching piece: the whole-island thaw. A freed piece that then fails the rest test
  is moving at the next thaw.

### Whether reach suffices, event by event

| Event | What frees the frozen piece | When |
|---|---|---|
| hull, bump stop or soft run ploughing at speed | thaw 1 for every piece a collider's swept bounds meet; thaw 2 for the piece behind a pushed one | before contact; one step after the push, two if the pushed piece's pair with it is new in that step |
| tank arriving under the rest speed, or pulling away from rest in contact | thaw 2 | one step; the piece is as fixed as terrain for it |
| a round's field or a blast | thaw 3 for each piece it pushes; thaw 1 from those, now moving, in the same thaw | same step |
| a neighbour pushed into it | thaw 1 if the neighbour is moving, else thaw 2 | before contact, or one step late |
| fixed support moving or breaking | thaw 4 | same step |
| a supporting piece freed and falling | thaw 1, once it fails the rest test | one step per layer |
| a slump faster than the rest speed | thaw 1, piece by piece | one step per piece |
| a slump slower than the rest speed | nothing | it stops as each piece passes the rest time |

Reach alone covers a moving body's direct touch. It does not cover a push passed through a piece
at rest; thaw 2 is new for that.

### Churn, bounded by mechanism

- Freezing needs a state (1 to 6); thawing needs an event. A neighbour's thaw is not an event,
  so a thaw does not spread unless something moves or a push changes.
- A thawed piece is not at rest for `TimeToSleep`, the engine's own rule for a body entering the
  solver. So each piece freezes at most once per 0.5 s. No period is added.
- A frozen piece cannot fail the rest test. DIAG's rocking chunks (737 failing bodies in 81
  windows of a 790-piece pile, each for a median of one tick) are dynamic pieces; once frozen
  they rock only if freed.

### One path

Deleted in the same change: the whole-island freeze of awake cases and the island grouping of
`FrozenIslands` and `Frozen::island`; `Reach::movers` as every awake body; the wave in which
each freed piece is a mover; the module doc's "rubble interlocks, so the island is the unit" and
"NO MOVER MEETS A FROZEN PIECE"; `src/debris.rs`'s "An island sleeps whole" for pieces. The bed's
`touched_frozen` (`src/headless_test/frozen_rubble.rs`) restates as: no frozen piece has a
touching pair with a body that was moving as the step began.

Build REWAKE first: it is the smaller change and its rule is freeze 3. Its sentence "a frozen
support that thaws takes its dependant with it" does not survive: that is the wave.

### Against the bans

- **No contact stops answering.** Met. A frozen piece is a static body with ordinary contacts.
- **No pieces passing through each other or the ground.** No rule lets one through. But a push
  enters frozen rubble a step late, and for that step a pushed piece is pinned between the
  pusher and a frozen piece and overlaps by up to the pusher's travel (section 4, risk 1). The
  solver then pushes it out. It is the same event as a piece pinned between a hull and the
  ground today, in a new place. The owner should see it.
- **No number tuned to an outcome.** Met. No new constant.
- **No size or count limit.** Met. `FREEZE_PIECE_BUDGET` stays: an existing `Resolution` on
  switches a tick, not on pieces or piles.
- **No rule by body or building type.** A property of rest. Any body's motion and any body's
  push count alike; a driven tank is unrested because its owner restarts its timer, not by name.
  Only `DebrisPiece` freezes, as today.
- **No damping, decay, threshold or grace period added to stop motion.** None added. This is
  where the rule sits closest to the line: the freeze zeroes a velocity under the rest speed, as
  it does today and as Avian's sleep does, but now piece by piece while neighbours are awake.
  The pile's creep of 3.4–5.8 mm/s (MEASURED, DIAG) ends when each piece freezes, not when the
  island sleeps. No member that fails the rest test is frozen.

## 4. Risks

1. **A push enters frozen rubble one piece per tick.** The solver alone carries a push up to 12
   contacts a tick (DERIVED: 6 substeps × a biased and a relaxing solve).
   - A hull at speed still meets no frozen piece itself: thaw 1 frees every one its colliders'
     swept bounds meet before the step makes its contacts, as today.
   - First contact at speed: the piece the hull strikes is pinned against the frozen piece
     behind it for one step, two if their pair is new. Overlap up to `v·dt`: 9.4 cm at an
     ASSUMED 3 m/s, 18.8 cm over two steps (DERIVED).
   - The hull is not stopped: each solve takes about `m_piece/m_hull` of its speed, 0.6 % a tick
     at ASSUMED 30 kg against 57 t (DERIVED: 12 solves × 30/57,000). It is not lifted in one
     tick. A piece thinner than the overlap can be squeezed out sideways.
   - The overlap is pushed out at 14 s⁻¹ of its depth against a static body, 1.3 m/s for 9.4 cm,
     under the 4 m/s cap (DERIVED: `SolverConfig` defaults, damping ratio 10, frequency factor
     1.5, 32 Hz, 6 substeps, `V/dynamics/solver/plugin.rs::update_contact_softness`).
   - After the first tick the freed front runs ahead of the hull: about 9.6 m/s for ASSUMED
     0.3 m pieces (DERIVED: 0.3 m × 32 Hz).
   - `src/debris/crumble.rs::landings` reads a pinned point as a press of the impulse over the
     step. A multi-chunk piece struck by the hull and pinned may part more readily than today.
     Not determined.
   - If the bed shows the two-step pin: widen reach's travel to two steps, so a freed piece's
     contacts take their rest loads before a mover can arrive. A `Resolution` with that reason,
     not in the base rule.
2. **Switches re-make contacts cold.** A freeze or a thaw drops the piece's pairs. If the cold
   contact makes a resting neighbour fail the rest test, that neighbour is moving, frees what it
   touches, and the saving is lost to a spreading thaw. DERIVED against it: a contact with a
   static body takes out 97 % of the closing speed in one solve (same inputs as above), and a
   freed piece starts at zero velocity. Not countable before building. The same re-made
   contacts can move a neighbour's push past the steady test: then the piece cycles, at most
   once per 0.5 s.
3. **Motion under the rest speed stops where it is.** A piece leaning over slower than 0.15
   rad/s for 0.5 s freezes leaning, even beside moving neighbours; today it does so only when
   its whole island is as slow. A frozen piece puts no weight on a freed piece under it and does
   not follow a support that slides away slower than the rest speed (under 4.7 mm a tick,
   DERIVED: 0.15 m/s × 31.25 ms); it follows when the support fails the rest test.
4. **A stack follows a lost support one layer per tick.** Adjacent layers part at `g·t·dt`:
   14 cm after a 1 m drop (DERIVED: 9.81 × 0.45 s × 31.25 ms). A stack pushed over topples from
   the piece that is pushed, each piece above joining a step later. If the eye objects, the
   remedy is to free a piece's recorded dependants with it for the support cause only.
5. **Slope.** An awake piece on a frozen one slides or holds as on terrain. A frozen piece on a
   slope stays; the downhill creep ends (above).
6. **Switch cost.** CAP's 18.3 ms is not a type switch (section 9). A switch re-inserts
   `ColliderOf` on each collider, two a chunk (FCOST), rewrites its transform and may rebuild
   its shape (REWAKE), moves two proxies and drops the body's pairs; unpriced on the host.
   Per-piece switching spreads it: today 788 pieces froze in one tick (MEASURED, DIAG) and any
   cause thaws an island whole; after, a pile freezes at 8 a tick over 3.1 s (DERIVED: 788 / 8 /
   32) and a thaw is the size of what was reached. It multiplies switches only where a piece
   cycles: along a working tank's path, twice a pass.
7. **Determinism between runs.** Switch order stays pose-bit order (module doc, ORDER). New
   inputs are `SleepTimer` and stored impulses, both step outputs. The push change sums pair
   values in a fixed order (ascending value), never entity order. Which pieces a tick's budget
   takes is now pose-ordered, not Avian's island order. No client derives any of it.
8. **Replication.** A client receives only the carrier's `DebrisPose`
   (`src/net/debris_stress.rs::publish_poses`, written when the pose changed, `set_if_neq`). A
   switch writes no pose, so a client sees nothing at a flip. Pieces that stop creeping stop
   sending.

## 5. The owner's decision

The quiet pile is inside the standing ruling: settled rubble may turn static, and how houses
break is not pinned. The working tank is not: risks 1, 3 and 4 change what a push and a lost
support look like for a tick or more, and savings are taken least noticeable first. One
question, in the summary.

## 6. Forecast arithmetic

Model (CAP): tick = idle + awake × p. p = 30–32 µs in a quiet pile; 44.6 µs under working tanks
(DERIVED: (26.80 − 1.24) ms / 573). Budget 31.25 ms, bar 18.75 ms.

### (i) Shattered pile, nothing near

Before, MEASURED (CAP): 770–786 awake for 26–208 s; 26.54 ms beside two tanks (idle after,
2.28 ms); 30.6 ms beside 30 tanks for 75.6 s (7.52 ms after it froze, 994 frozen).

After, DERIVED:

- Unrested pieces in that pile (MEASURED, DIAG): 569 of 816 at 3 s, 42 of 733 at 5 s, 10.8 of
  717 at 10 s; median 7 from then on.
- A piece and its neighbours are all at rest with probability 0.79 at 5 s and 0.94 at 10 s
  (0.943⁴ and 0.985⁴; ASSUMED three touching neighbours and independence; PATCH measures 2.6 to
  3.2 touching pairs a piece).
- The budget freezes 256 pieces a second (8 × 32), so 733 pieces take 2.9 s.
- So the pile is static about 10 s after the felling: 5 s of real motion, 3 s of budget, the
  rest for stragglers. Tick from then: 7.5 ms beside 30 tanks, 2.3 ms beside two.
- Mean over CAP's 75.6 s window beside 30 tanks: (10 × 30.6 + 65.6 × 7.52) / 75.6 = 10.6 ms,
  against 30.6.
- Fellings every 20 s (MEASURED today: 3,160 awake and rising, mean 38.7 ms): one pile awake at
  a time, mean about 3 + (10/20) × 800 × 31 µs = 15.4 ms. Every 60 s (MEASURED today: mean
  23.6 ms): about 7.1 ms. ASSUMED 800 pieces a pile and CAP's 3.06 ms idle beside 3,493 frozen.

Assumptions: rocking falls with the dynamic count (a frozen piece cannot rock); a switch
disturbs no neighbour past the rest test.

Pessimistic:

- Rocking continues at DIAG's rate among what is still dynamic: 7 × (1 + 3) = 28 to
  17 × (1 + 8) = 153 awake for as long (median and 90th-percentile unrested; three touching
  neighbours, or eight within reach, ASSUMED). At 32 to 64 µs that is 0.9 to 9.8 ms over idle.
  64 µs: a piece among static neighbours owns each of its pairs alone, and a pair with a static
  side keeps every manifold (`src/avian_ext/contact_reduction.rs::ReducibleContacts`).
- Risk 2's spreading thaw: no saving, plus the switches.

### (ii) Two working tanks (CAP E3)

Before, MEASURED: 573 awake on average, 417 in the tanks' islands; 26.80 ms; idle 1.24 ms.

After: 1.24 + 573 × s × 44.6 µs, s the share still awake.

| s | awake | tick |
|---|---|---|
| 0.25 | 143 | 7.6 ms |
| 0.50 | 287 | 14.0 ms |
| 1.00 | 573 | 26.8 ms |

s is not derivable. What stays awake: pieces a driven tank touches, pieces in its colliders'
swept bounds, pieces not yet at rest, their touching neighbours, and pieces whose push changes.
What leaves: pieces at rest that wait only for the island, which never sleeps while the tank
works. A continuous shuttle over one pile is the workload least helped: it re-disturbs pieces
before they rest. The same pile takes 19.8–22.3 s to sleep after the tanks park (MEASURED, CAP),
against about 5 s for a piece to rest (DIAG's profile, a larger disturbance).

Of the 44.6 µs: narrow phase 15.9 µs (36 %), solver 14.0 µs (31 %), the rest 14.7 µs (DERIVED:
9.1 ms and 8.0 ms over 573 pieces, CAP, drive 1). A frozen piece beside a moving hull has no
pair with it for long: the hull's reach frees every frozen piece its swept bounds meet, and a
freed piece costs as an awake one. A frozen piece beside an awake piece at rest keeps one active
pair with it, updated every step, and a one-body constraint if they touch; that cost falls on
the awake piece.

### (iii) 30 tanks, n working in rubble

Before, DERIVED in CAP: 6.44 + 12.8 n: 19.2, 32.0, 57.6 ms for n = 1, 2, 4.

After: 6.44 + 12.8 × s × n.

| s | n = 1 | n = 2 | n = 4 |
|---|---|---|---|
| 0.25 | 9.6 | 12.8 | 19.2 |
| 0.50 | 12.8 | 19.2 | 32.0 |
| 1.00 | 19.2 | 32.0 | 57.6 |

Two working tanks meet the bar at s ≤ 0.48 ((18.75 − 6.44) / (12.8 × 2)); four at s ≤ 0.24. So
per-piece rest alone carries "several working in rubble" only if three quarters of their pieces
freeze.

## 7. What to count before building

Counts only; the Mac is not the host. On `lane/agent-ab0550d2283ed4c27`,
`src/net/contact_census.rs` already hands `src/shatter_diag.rs::pile_row` each awake piece's
rest verdict, timer, contact flags and island. Two recipes: DIAG's shattered pile, and CAP's
`e3-junction-shuttle` run locally. Per tick, printed per second:

1. Awake pieces; of them at rest (timer ≥ 0.5 s) and not.
2. Of those at rest, how many fail each freeze term: touch a body not at rest; touch no fixed
   matter, counted from the ground up through pieces that pass every term; lie in a moving
   body's swept bounds; push change at or over mass × 0.15 m/s. The remainder would freeze; its
   share of awake pieces is 1 − s. Under the tank, also by distance from the hull.
3. Of pieces that would freeze at a tick, how many stop qualifying within 16 ticks, by term.
4. The push change over mass, as a distribution, for pieces among resting neighbours and for
   pieces under a tank that is awake and at rest.
5. Steps in which a piece that passes the rest test takes mass × 0.15 m/s or more of normal
   impulse from a moving body: how often velocity alone would miss a push.
6. Entries to and exits from the would-freeze set per tick, against the budget of 8.

What the count cannot show: in an all-dynamic pile nothing is frozen, so it shows neither
whether rocking ends once neighbours are static nor risk 2.

## 8. Not determined

1. s under working tanks (count 2).
2. Whether rim rocking is driven by the pile's creep and ends with it (DIAG: link not measured).
3. Whether a cold contact after a switch makes a resting neighbour fail the rest test (risk 2).
4. What one freeze or thaw costs on the host. CAP's recorded rows hold `froze_pieces` and
   `thawed_pieces` per tick beside the tick's stages; not read here.
5. The push change's noise among resting pieces (count 4).
6. How the landing law and the standing law judge a pinned piece's press (risk 1).
7. An awake piece's cost when its neighbours are static.
8. The cost of the push memory and of judging each resting piece: one visit per touching pair of
   a resting or frozen piece with an awake body.
9. Tank speed on rubble and piece size and mass; the ASSUMED 3 m/s, 0.3 m, 30 kg and 57 t size
   the risks only.
10. Whether a piece that cycles without moving accumulates Avian's rescale step. DERIVED not:
    the hook recomputes the scale from the two global transforms each time (REWAKE's trace).
11. Prior art in other engines: not consulted.

## 9. Earlier claims checked and found wrong or stale

1. **"18.3 ms rehoming on a felling tick" as the cost of a body-type switch.** CAP's tick 322
   reads `rehome deferred` 11.7 ms and `collider rehome` 6.6 ms. Both stages bracket
   `src/construction/breakage.rs`'s batch apply (`Stage::RehomeDeferred`,
   `Stage::ColliderRehome`): retained chunk colliders re-parented onto new piece bodies at a
   split. A freeze or thaw re-parents nothing.
2. **`src/debris/freeze.rs`, "COST, OPEN; unmeasured on the hosted allocation".** Stale in part:
   CAP prices a frozen piece and FCOST splits it. The reach and the switch remain unpriced.
3. **`src/debris/freeze.rs`, WHY: "the narrow phase recomputes those every tick".** For a pair
   with both sides still, the stationary-miss cache
   (`V/collision/narrow_phase/stationary_miss.rs`) and the bounds test return before the
   geometry query; only the inputs are read. `src/debris.rs` states it correctly.
4. **FCOST: "No mover ever makes a contact with a frozen piece".** True today. Under this rule
   an awake body at rest touches frozen pieces, and a body under the rest speed can come to.
5. **DIAG's "median 7 holders per tick" read as a standing source.** They are bodies of a fully
   dynamic pile and not the same bodies from second to second. It is not the rate a mostly
   frozen pile would show.
6. **CAP's r, "209 pieces a working tank keeps awake", read as pieces being pushed.** It counts
   awake pieces in islands holding a tank.
