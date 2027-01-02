# Overmatch

A realistic, official-server-hosted online PvP tank game (Bevy/Rust).
This file is the project glossary — terms only. Decisions live in `.agents/docs/adr/`.

## Product loop

**Battle**:
A finite, server-authoritative contest governed by a game mode and completed when its victory condition produces a winner.
_Avoid_: match, game (when referring to the contest itself)

**Game mode**:
The policy governing a Battle's teams, admission, spawn and respawn rules, eligible content, and victory condition.

**Garage**:
The persistent player context between Battles, where tanks and crews are configured and Progression is presented. Today it is the start screen: a room the player's tank stands in, which remembers which tank that is and which shells it takes along.

**Progression**:
Durable player advancement across Battles: unlocked tanks, tank improvements, crew development, currency, and tech-tree advancement.

**Damage confirmation**:
An authority-issued fact that the player's action damaged an enemy. Its presentation and level of disclosed detail are deliberately unsettled.
_Avoid_: hit marker (that names one disposable presentation)

## Battlefield

**Construction**:
Anything the game's environment destruction model breaks, built from its data: a house or a tree alike.
_Avoid_: building, wall (for the generic thing)

**Battlefield destruction**:
An authority-owned change to a placed world object that alters gameplay during a Battle, such as a fallen tree or breached wall.

**Wood**:
The substance of a timber construction in the game's environment destruction model. Its material properties and declared construction determine its response under the common laws.

**Species**:
A tree's authored generation and appearance parameters; its placed trunk and foliage belong to a construction.

**Surface evidence**:
Visual-only traces of action on an otherwise simulation-static surface, such as track marks, impact scars, scorch, dust, and shallow visual craters.
_Avoid_: terrain deformation (surface evidence does not change ground collision or traversal)

**Sky**:
The light and the weather one Battle is fought under, by looks alone: sun, sky, haze, how wet the ground is and how much old snow is left. A map lists its skies, and each Battle takes the next.
_Avoid_: setting (a player's option), lighting

**Small rubble** (code: `Crumb`):
What a chunk crushed by a press breaks into, or a blow knocks out of it: half-size pieces, clumps of bricks, whole bricks, bats (a brick's half), shards and chips, drawn on each player's machine and moved there by what is drawn. No collider, nothing on the server, and no two players need see the same crumb.
_Avoid_: piece, debris (both are server bodies)

**Crushed rubble** (code: `Fill`):
The ground a chunk crushed by a press turns into: one firm height surface on the server, made of every crushed chunk's own volume, that carries tracks and loose pieces and never gives.
_Avoid_: heap (loose pieces and crushed rubble together)

## Aiming

**Sight** (code: `sight::instrument`, `firecontrol::lay`):
The instrument the gunner aims through, hung beside the bore: a lens, a round glass, the **mark** on it and a way of reading the range set. Each kind is a file, `assets/sights/<id>.ron`.
_Avoid_: reticle, optic (the player's view through it)

**Aiming signs** (code: `sight::signs`):
What the screen says of the aim and the gun, in either view: a dot on the **aim point**, and the main **mark** of the tank's own **sight** for the gun, hollow while it comes and solid when it is there.
_Avoid_: reticle (the load's arcs), crosshair, cursor

**Aim point**:
The point the gunner's **mark** is meant to lie on: picked through screen centre in third person, moved by the mouse in the optic. Intent — where we've told the gunner to aim, not where the gun points. Held in the hull's local frame, so a hold is a bearing off the tank (ADR-0001). It stays with the player: the wire carries the **gun's point** worked out from it.
_Avoid_: target, aim target

**Mark** (the sight's; code: `firecontrol::lay`):
The figure in a tank's sight that the gunner lays on the target: the tip of its triangle or the head of its line. It sinks below the sight's zero line as the range set grows, so the gun stands higher when it is laid.
_Avoid_: reticle, crosshair

**Gun's point**:
The point the bore must look at for the **mark** to lie on the **aim point**, with the sight's place beside the gun and the range set worked in. What the client sends, tagged with the frame its view is anchored to, so no latency can rotate it out from under that view (ADR-0038). Every servo lays itself on it.
_Avoid_: aim point (the player's, before the sight is worked in)

**Bore axis**:
The line straight down the barrel (the muzzle's forward direction); shells depart along it.
_Avoid_: gun line, muzzle direction

**Target**:
A designated thing to engage (a locked-on or selected enemy). Reserved for future designation; not yet implemented. Never use it for the commanded ground point — that is the aim point.
_Avoid_: using "target" for the aim point

## Tank rig

**Kind**:
One **version** of one tank, `t_34_85/1945`: everything its folder says of that year, read and checked before play. Every tank carries its kind, and a fact about a tank is asked of that tank.
_Avoid_: "the tank's sheet" for a build-wide one (no such tank exists; a sheet is one file of a tank, shared by its kinds)

**Version**:
A tank as it was built in one year. The years of a tank share its folder, its model file and its sheet, and a player who owns the tank picks the year.
_Avoid_: "variant"; a second tank (another lower hull or turret ring makes one)

**Fit**:
One make of something that differs between the **versions** of a tank, such as a hatch or a pair of fenders: the parts of the model it brings, the facts that go with them, and the years that have it. In each row of a sheet's `varies` a version has exactly one.
_Avoid_: an override (a sheet states every value once)

**Lineup**:
The tanks a Battle may field, in order, each with the years it fields. The game mode names them; players pick from them, bots are dealt a tank in turn and then one of its years, and a client takes no tank of another **kind**.

**Loadout**:
What a player brings to a match: the kind of their tank, its shells and its paint. The server admits it against the lineup and the tank's files once for each connection, and every tank it gives that player is of it.
_Avoid_: garage (that is where the player chooses it)

**Look**:
What a client draws a kind with: its model, shoe, levels of detail and surfaces. The simulation reads none of it.
_Avoid_: for one material of a model (that is a **Material look**)

**Livery**:
The paints a tank's player picks from, and where and how its number is written, one for all its years, and the dirt the tank comes with. The server counts the paints, to refuse one the list has not, and reads nothing else of it.
_Avoid_: for the one paint a tank wears (that is its **Paint**)

**Dirt**:
The dust and mud a client draws on a tank, taken up from the ground it drives on (`src/tank_dirt.rs`). The simulation reads none of it.
_Avoid_: for the ground type of that name (`"dirt"` in `ground_types.ron`)

**Paint**:
One entry of a **livery**: a colour with a sheen and an optional pattern over it. A tank wears one for the whole match.

**Turret number**:
The three digits on both sides of a tank's turret, one number to a combatant, on every tank they have in a Battle and on no other combatant's.

**Material look**:
A material that differs from another only to the eye. It names the substance it is made of, or none, and rounds read that.

**Rig contract**:
The set of nodes the model must provide for code to bind behaviour to. Only `Hull` and `Center_Of_Mass` are fixed-name singletons; the variable parts (servos, weapons, ballistic volumes, view anchors) are **declared in the per-variant RON, keyed by node name**, and the binder iterates that spec to resolve them (ADR-0012). Plus at least one collision proxy and one roadwheel per side. Absence — a declared node with no matching model node, or a missing fixed node — is a fatal authoring error caught at bind, not a runtime condition.

**Hull**:
The tank body — the chassis the turret sits on, and the frame all aim math is computed relative to.

**Compartment**:
The air the crew or the engine sits in, bounded by the inner faces of the plates and by the planes of the openings, each as if its hatch were shut. No round reads it and nothing draws it: it says whether a place is inside the tank.
_Avoid_: room (the Garage's)

**Turret**:
The rotating top; yaws to bear on the aim point.

**Gun**:
The gun mount — the elevation pivot and the (stationary) mantlet. Elevates in pitch. The rig node, not the gun model a mount names (**Gun** (model), Armaments).
_Avoid_: barrel (that is a separate, recoiling node)

**Gun barrel**:
The recoiling barrel — child of the Gun, parent of the Muzzle. Slides under recoil while the Gun mount stays put.

**Muzzle**:
The barrel's tip. Its forward is the bore axis; shells spawn here.

## Map bounds

**Play area**:
The region game bodies may occupy: a closed polygon in world XZ between a floor and a ceiling.
_Avoid_: map extent (the terrain square, which may enclose more than the play area)

**Boundary**:
The play area's side bound, described by its polygon and held by a static wall.
_Avoid_: terrain edge (the boundary may follow an irregular border inside the terrain)

## Sim / view

**Sim body** (sim skeleton):
The tank's simulated entities — servo frames, wheel stations, colliders, armor volumes, carried `TankSim` state — built synchronously at spawn from extracted data (`TankGeometry`), never from the glb scene. The authority simulates it; a network client poses its replica from the server stream (ADR-0037). It is complete at spawn (ADR-0014).
_Avoid_: "the rig" for the sim body (the rig is the *contract*; the sim body is the spawned entities)

**View**:
The instantiated glb scene, attached onto the sim body as pure presentation whenever it loads. It only renders — no sim state reads or lives on it. A view node mirrors a sim part by name (`ViewOf` / `ViewNode`); render smoothing writes view nodes, and the sim transforms stay pure per-tick truth (ADR-0014).
_Avoid_: calling the view "the model" (that is the source `.glb`/`.blend`)

## Geometry LOD

(Decisions in ADR-0033 as amended.)

**Source** (L0):
The artist's mesh as it sits in the .blend — rung 0 of every chain, deviation zero *by definition, not by merit* (every mesh has finite geometric resolution). Never generated, never derived, never a manual step.
_Avoid_: base model, raw model (the source IS the shipped L0)

**Far shape**:
A simpler object drawn in a part's place far away: made by the tank's own script from the same measures, declared in the `.blend` by the near mesh (`far_shape`), never cut from its triangles. A part without one is drawn as built at every distance, and so is every part of the tank this client drives.
_Avoid_: decimated mesh, LOD mesh

**Deviation**:
Worst-case point-to-surface distance (mm) between a far shape and the source, the parts it leaves out included. Measured **two-way** (one-way misses holes); never an average (averages hide the spike that pops). Travels with the shape as `deviation_mm` in the certificate's `rungs`. It says nothing about light: how a far shape is lit is judged by eye.
_Avoid_: error percentage, triangle reduction (those are inputs/outputs, not the lie)

**Gap** (a tree's or a prop's):
What stands for the deviation between the near shape a tree or a prop is drawn in and a far one, m, measured by the bake for each far shape and carried in the view file: the distance the worst connected piece of either shape strays from the other over nine tenths of its area, and never more than that piece's breadth, which is all the eye misses of one left out. Not a worst case: a far shape leaves out rods and irons and moves buried feet, and the worst of those would keep the near shape at every range. The sub-pixel distance is taken to the nearest point of the construction's box, so with no radius.
_Avoid_: deviation (that one is a bound)

**Pixel budget**:
How many pixels of positional lie the current view tolerates. 1 px = sub-pixel = positionally indistinguishable from the source in that view. Per-view (optic tighter than commander), and a player-facing setting whose honest top rung is "indistinguishable from the raw model".

**Sub-pixel distance**:
Where a deviation drops below budget: `D = dev_m × height_px / (2·tan(vfov/2) × budget_px) + r`. EXACT, not small-angle — the `vfov_rad` shortcut is 0.06 % out at the optic and 5.5 % at the commander fov, and `r` is the asset's origin radius (`VisibilityRange` measures to the ORIGIN, the guarantee is about the surface). Worked number: 27.842 mm through the 0.12 rad optic at 2160 px, 1 px budget, +0.4 m → 500.95 m.

**Magnification**:
(A sight's magnification — the `×` an instrument states, `assets/sights/` — is a different quantity entirely.)
What happens closer than a shape's band, including closer than the source's own resolution: nothing swaps in, the asset shows its finite detail — exactly as a texture goes soft inside mip 0. Not a defect.

**What sub-pixel does NOT cover**:
The guarantee is positional only. Silhouette IS covered (silhouette error is surface deviation). Light is not: normals, UVs and a defaulted tangent can be wrong over a whole triangle while its surface lies within the budget.

**Build** (the one command):
`scripts/tank/build.py` — one command per tank, a `.blend` in and its shipped artifacts out (view glb, sim artifact, edge table, a picture of the open sky and a seam file per year, certificate); the asset door is its certification step.
_Avoid_: export, generate (those are stages inside it, not the command)

**Certificate** (`<id>.lod.json`):
The per-tank record of what was measured — `view_glb_sha`, `sim_glb_sha` and `edges_sha`, `mesh_count`, and per source primitive a bounding `radius_m` with ordered `rungs[{mesh, deviation_mm}]`, and per year the hashes of its picture of the open sky and of its seam file, and where the picture's blocks lie. Carries no metre distances for a rung: the runtime derives those from certified deviation and the active view profile. Only a year's row says what its files were made from (`sources`), which a client compares with its sheet; whether the models are stale is `build.py verify`'s re-export compare.
_Avoid_: manifest (the retired global `lod_manifest.json` was one; a certificate is per tank)

**Picture of the open sky** (`<id>.<year>.open.ktx2`):
How much of the sky each spot on and round one year of a tank sees, worked out once by the build with the tank at rest: a 3D picture of three blocks of cells, the hull's, the turret's and the ground's.
_Avoid_: ambient occlusion map (that is a texture over a surface), contact shade (the look drawn from it)

**Edge table** (`<id>.edges.bin`):
For each triangle of a tank's view artifact, the sharp edges near it, from which the shader takes how far a
point is from the nearest, and the **plate** it belongs to: what a fitter would call one, whatever meshes it
was modelled in. Made by the build.
_Avoid_: curvature map (a baked picture, turned down), wear map (how worn a part is stands in `<id>.wear.ron`)

**Seam file** (`<id>.<year>.seams.bin`):
Where dirt gathers on one year of a tank in lines, its **seams** (an inward corner, the line where two pieces run
into each other, a rim that all but touches another piece), as a distance in small bricks of cells; and its
**drips**, where rain washes dirt off a fitting and down the wall. Made by the build with the tank at rest.
_Avoid_: weld (a seam is any line that holds dirt), panel line (a modeller's word for a groove)

**Stain** (`stains` in `<id>.wear.ron`):
A place written by hand where boots, soot, spilled fuel or rust mark a tank's paint, in metres on the resting
tank, with the part it lies on.
_Avoid_: decal (nothing is laid on the surface), mark (a round's)

**Contact shade**:
What a tank takes of the sky's light from its own nooks and from the ground under and beside it, read from the picture of the open sky (`src/contact_shade.rs`). It dims the sky's light and its reflections, never the sun's.
_Avoid_: contact shadow (a shadow is the sun's), ambient occlusion (the general technique)

**Sim artifact** (`<id>.sim.glb`):
The certified view glb's LOD0 triangles, bit for bit and in order, each position stored once, and the material names. Server and client walk this one file. How the view stores its vertices and what its materials look like moves no byte of it.
_Avoid_: collision mesh, physics glb (its triangles are the view artifact's own, not a second authoring)

## Gunnery

**Servo**:
A one-axis rotational drive slewing a mount toward a commanded angle, by engine power or hand work. Its travel and construction determine how it moves.

**Recoil**:
The barrel's rearward kick on firing and its damped spring back to battery — a 1-DOF translational motor, the bore-axis cousin of the Servo.

**Battery**:
The barrel's rest (fully forward) position, to which recoil returns. "Return to battery."

**Weapon gate**:
The complete authority-owned state that decides whether a tank's weapons may fire and what: for
each slot a gun's shells, in the gun, in hand and in their places, or a belt and the moment its
mechanism is ready again, finer than a tick, with the crew's work on either; and the spare belts all slots share
(`src/tank/loading.rs`). The client reads it at its clock; it is not predicted.
_Avoid_: reload timer (the gate also covers cyclic readiness and belt changes), belt snapshot

**Stabilization**:
Keeping the gun's lay steady against hull motion. Three regimes, by what is held fixed:
- *Unstabilized* — the gun holds a hull-relative bearing and sweeps as the hull moves (WW2). Aim stored hull-local.
- *Directional stabilization* — the gun holds a fixed world *direction* (a ray: bearing + elevation), counter-rotating against hull motion but not tracking a point while driving (the modern two-plane stabilizer; fire-on-the-move). Aim stored as a world ray.
- *Point stabilization* — the gun holds a fixed world *point* (a position), re-laying as the hull rotates *and* translates so it tracks the spot through parallax (lock-on / FCS auto-tracker). Aim stored as a world point.
The mechanism is unstabilized, and the other two regimes are deliberate later mechanics. But the lay
follows the aiming view and the player owns the view (ADR-0038), so a player holding the crosshair in
third person — a world-locked orbit camera, re-picking live every frame — does keep the gun on a
world point, rate-limited by the mount. That is the crew answering live input, not a stabilizer:
stop steering and it is gone. A hold, free-look, silence, and the whole hull-anchored gunner optic
are all hull-rigid.
_Avoid_: "stab" (write it out); calling the third-person track a stabilizer

## Driving

**Running gear**:
The whole belt-contact mechanism of one side — roadwheels, track, sprocket, idler, and the belt stations through which support and traction reach the hull.

**Roadwheel**:
A load-bearing wheel that shapes the track route and its presentation. Roadwheels no longer own locomotion samples; the belt's contact stations carry support and traction.
_Avoid_: wheel (ambiguous with the sprocket / idler / return rollers)

**Swing arm**:
The arm a roadwheel hangs on. It turns about its **pivot** on the hull, so a wheel that rises or drops also moves fore or aft. The wheel's **travel** is its axle's height over rest.
_Avoid_: pivot for the axle

**Sprocket / Idler**:
The drive sprocket, where transmission output sets belt motion, and the idler, which closes and tensions the route at the other end. The sprocket may be the front or the rear one of the two.
_Avoid_: drive wheel; front wheel for the sprocket, rear wheel for the idler

**Wrap circles**:
One side's sprocket, roadwheels and idler as the belt wraps them: a centre in the side plane and a pin-line radius each, ordered front to rear with the sprocket at one end and the idler at the other.

**Track** (belt):
The continuous material loop around one side's running gear. Its advected speed and phase are simulation state; its contact stations are the tank's ground-contact model, while the rendered links are only its view.
_Avoid_: cosmetic track, tread, caterpillar

**Contact station**:
A sample at a fixed count round the belt's route, its count a `Resolution` number. Each probes three points across the shoe width and contributes support along the surface normal plus longitudinal and lateral traction: the **sampled support**, the belt's channel for ground and fixed structure, outside the solver.
_Avoid_: roadwheel contact, contact patch

**Outer-face stop**:
A solver collider per side (code: `BumpStop`) on the belt's outer face past the wheels' travel, its surface moving at belt speed, so a wall meets it and friction reaches the transmission.
_Avoid_: bump stop as a suspension spring; it is the hard limit past the travel

**Run face**:
A solver collider per side (code: `RunFace`) as far out as the sampled support reaches, the belt's channel for a loose piece (`track::contact::run_face`).
_Avoid_: soft run, belt segment, conveyor, track collider

**Belt element**:
A material track-link identity crossed with one lateral collocation column. Elements advect with belt phase, so grip state follows the piece of track carrying it instead of whichever geometric station happens to occupy that place.

**Per-element strain grip**:
The elastic–plastic ground-shear state carried by each belt element: world-space strain develops force elastically up to the strength the element has gained, slides there, and is forgotten only after definitive contact loss. On the ground an element gains strength with the distance it has slid since it was laid; on a solid it has all of it at once. There are no grip anchors and no stick-speed switch.
_Avoid_: grip anchor, static/kinetic gate

**Belt speed / Belt phase**:
*Speed* is the signed material speed of one track against its route. *Phase* is its unbounded accumulated travel, used both to advect contact stations and to identify which belt elements occupy them.

**Sprocket pitch radius**:
The radius derived from authored track pitch and sprocket tooth count. Declared per-gear belt speeds derive the transmission reductions against this radius.
_Avoid_: wheel radius, effective radius

**Ride height**:
The hull's resting height where the belt-normal support field carries its weight. It emerges from belt penetration and the declared support law, not from roadwheel suspension rays.

**Differential thrust**:
The left–right difference in track force. Steering and yaw emerge from the two belts' traction lever arms, not from a separate yaw actuator.

**Skid steer**:
Turning through differential belt motion while the contact elements shear laterally against the ground.

**Neutral steer**:
Counter-rotating the belts at near-zero mean speed so their equal-and-opposite traction produces yaw with little translation.
_Avoid_: pivot turn, neutral turn

**Declared transmission**:
The vehicle-authored engine envelope, gear ladders, steering mechanism, brakes, and shift behavior. Speeds and radii are source data; reductions, crank ratios, and other coupled quantities derive in one validated constructor.

**Steering mechanism**:
How a tank steers, a type whose variants list their own numbers: *steering gears*, which hold the belts' difference at the declared radius detents (the L600 family), or *a clutch and a brake a side*, worked by one lever each. It orders the shared drivetrain hardware (the **steering order**), which obeys without knowing which mechanism wrote it. The design doc's architecture menu names further candidates.

**Signed shaft**:
Mean belt motion expressed relative to the engaged forward or reverse ladder. Normal motion in the selected direction is positive; a belt back-driven against that direction is negative. Its reference is the engaged ladder; the crank has its own firing-direction reference.

**Engine crank** (`ω_e`):
The engine-side angular speed, positive in its firing direction and negative when back-driven. Its rotation determines engine rpm; belt speed does not stand in for it while the clutch slips.

**Driver gear law**:
The Driver's choice of a permitted gear from its spare force after a shift, against the perceived ground, slope and steering load at requested pedal. It never cuts to a gear that only brakes less (on overrun it holds its gear unless a higher one pulls where it lands), buys a higher gear for its pull only after a whole window driven straight, permits a lower gear on a deficit or engaged lug, and preselects the highest capable launch gear at rest.

**Steering detent**:
A steering gear's state, selected by one threshold of pedal travel each: straight, wide radius, or tight radius. While a turn detent is engaged, the transmission constrains the belts' speed difference to its crank ratio. Its radius belongs to the engaged gear.

**Hill-hold**:
The park lever's support against rollback during launch, carrying only the shortfall the engaged gear cannot supply.
_Avoid_: grip anchor

**Engine-brake / coast-down**:
Zero-throttle crank drag transmitted through the engaged clutch and gear, bleeding belt and hull speed toward the parking regime. Service braking is a separate, capacity-limited stop force, the share its brake pedal has travelled; opposite-throttle intent presses that pedal.

## Netcode

**Shot identity** (`ShotId`):
The stable Battle-local identity shared by one authored round, its public trajectory facts, and its
owner-private damage confirmation: firing `CombatantId`, weapon slot, and authority fire tick. The
current weapon mechanism emits at most once per slot per tick; a future mechanism that breaks that
invariant must widen the identity first.
_Avoid_: projectile entity (an entity is local and transient; shot identity is plain correlated data)

**Divergence continuity**:
The Layer-1 rule (ADR-0015): contact and force laws must be continuous functions of pose and velocity, so tiny client/server divergence nudges a blend weight instead of flipping a force regime and bifurcating the sims. Precedents: the sphere-cast suspension probe and the static↔kinetic friction blend, both from the retired `driving.rs` force law (the track model replaced it — see `src/track/forces.rs`); binding on all future force laws, the track model included.
_Avoid_: "determinism" for this (continuity bounds divergence growth; determinism eliminates divergence)

**Forward determinism / Replay determinism**:
*Forward*: same state + same inputs → same result, on any machine. *Replay*: restore a snapshot, resimulate, and land bit-identically on the original forward path. Prediction + rollback wants both — forward to make corrections *rare* (client and server agree while nothing surprising happens), replay to make a correction *converge* instead of seeding new error. Neither is a correctness requirement under server authority, which re-anchors regardless.
_Avoid_: filing determinism under lockstep. Lockstep *needs* forward determinism; so does predict-and-rollback. Determinism is a property of the sim, orthogonal to who holds authority (ADR-0015).

**Misprediction / Divergence**:
*Superseded in part by ADR-0037: the client no longer predicts, so misprediction has no live
instance; divergence remains the sim-determinism question.* The two error classes a correction repairs. *Misprediction*: you guessed a remote player's next input wrong — information-theoretic, irreducible, and **determinism cannot touch it**. *Divergence*: same inputs, different results — determinism eliminates it entirely. Solo rollbacks are pure divergence, which is why ADR-0015 treats them as a defect metric with target ~zero.
_Avoid_: "determinism makes prediction more accurate" (it makes *replay* exact; the guess is bounded by information, not reproducibility)

**Prediction margin**:
*Historical (pre-ADR-0037).* How many ticks the client ran ahead of the confirmed state it received. Input delay eats it: `InputDelayConfig::balanced()` at loopback RTT absorbed all latency into delay, margin hit zero, and every confirmed update arrived at-or-ahead of the current tick. The client now renders the server stream; device messages are admitted on arrival without tick targeting.

**Check starvation**:
*Historical: the watchdog that worked around it was deleted with client prediction (ADR-0037); the
client no longer rolls back.* The zero-margin failure: lightyear's receive-time rollback check is skipped for any sample stamped at-or-ahead of the current tick and never retried, so state rollback goes permanently, silently dead — measured 35–50 m divergence with fresh authority arriving and zero rollbacks. Pre-watchdog lat0 rollback counts measured this, not convergence.

**Tick index** (server `S` / confirmed `C` / view `I` / local `L`):
The tick an object or observation refers to. Every presented tank shares the server-domain view
index `I`; confirmed `C` names the newest completed authority tick received. Their difference is
presentation headroom. A client's local `L` counts its own updates and has no shared epoch with
`S`, `C` or `I`.
_Avoid_: subtracting a client's local count from an authority or view tick.

**Shear**:
The tick gap between two entities that interact. Interactions are only well-posed between entities on the same tick index; static world geometry has no index, which is why driving feels right and ramming does not. Ramming, un-learnable aim lead, and the incoherent opponent tracer are one phenomenon (ADR-0017).
_Avoid_: "lag" or "latency" for this (those are wall-clock; shear is measured in ticks between two entities)

**Complete cause**:
A cause whose whole future is a function of information already held, so a consequence can be placed on *any* tick index by exact arithmetic rather than guessed. A fire event is complete — *a projectile has no free will*. An input stream is not: the next input is unknowable. The first test for deriving rather than replicating (ADR-0016).

**Contractive / Expansive**:
Whether a system's dynamics shrink or grow a perturbation — the Lyapunov question. A servo chasing a target and a damped recoil spring are contractive, so they tolerate a stale cause and can be derived. **A contact solver is expansive**, which is why collision resolves on the authority. Distinct from *divergence continuity*: a contact solver is roughly continuous and still expansive.
_Avoid_: "self-correcting" (does not distinguish contractive from merely bounded or oscillatory)

**Netcode scaffolding** (Layer 1 / Layer 2):
*Superseded in part by ADR-0037: with no client prediction, the Layer-2 scaffolding (watchdog,
render-space error layer) is gone.* The two-layer doctrine (ADR-0015). *Layer 1* — permanent sim-design work, ours: divergence continuity. *Layer 2* — deliberately removable workarounds, each mapped to a named upstream defect with a removal condition (watchdog, contact-restore fix, coarsened thresholds). The render-space error layer looks like Layer 2 but is permanent — other players' inputs are unpredictable forever, and it is how any correction is presented.
_Avoid_: calling Layer-1 work a workaround (it stands on its own merits)

## Collision

**Part layer**:
One of the parallel concerns a rig part carries: its visual mesh, its collision proxy, and its ballistic volumes (armor and modules alike — see Armor & penetration). Each is authored as child geometry/components of the part and queried independently, by type. The part is the unit; the layers compose on it.

**Collision proxy**:
A simplified convex shape standing in for a part's detailed mesh in the physics solver — authored on the model as a hidden collider mesh, never the render mesh. Coarse by design: only the outer convex envelope matters to collision.
_Avoid_: collision mesh (suggests the full visual mesh)

**Compound collider**:
Several convex proxies on one rigid body that together approximate a concave shape (e.g. the stepped hull front as 2–3 pieces). The only way to represent concavity for a dynamic body, which cannot use a single concave collider.

## Armaments

**Round**:
One projectile as data, gun-independent: one file per round (`assets/rounds/<key>.round.ron`, the stem its key) stating its name, **round type**, core material, mass, calibre, **crew line rate**, and its penetrator and burst blocks where it has them. It states no muzzle speed: the gun that fires it gives it one (**ammunition table**).
_Avoid_: shell for the data (the shell is the flying body the walk samples)

**Round type**:
A round's construction class and the shape proxy it implies (`assets/ballistics/round_types.ron`): its flight nose, its hit nose, and its carrier — none, kept or discarded (a sub-calibre round's penetrator rides one). Every round names one. The hit nose is the force law's; the flight nose is drag's (a ballistic-capped type flies on its cap's pointed nose and meets the plate with the blunt one under it); the carrier decides which body flies, the whole round or, where the carrier is discarded, the penetrator.

**Gun** (model):
A gun model's chamber and mechanism, one file per gun (`assets/guns/<key>.gun.ron`), tank-independent: its mechanism (single-shot, or automatic at a cyclic rate) and its **ammunition table**. Distinct from the rig's **Gun** node (Tank rig), the pivot a mount's gun rides.

**Ammunition table**:
A gun's list of every round it can chamber, each with the muzzle speed the gun gives that round — the one place a round gets a speed. A round no gun's table lists fails the load.

**Mount**:
A gun on a tank — an entry of the tank file's `weapons`, naming its gun by key: its trigger, its rig handles (muzzle, recoiling barrel), the crew that fire and load it, its places for shells or the seconds of a belt change, its recoil response and its **stowage**. Not a separate entity.

**Stowage**:
The rounds a tank actually carries for a mount, and how many of each; the first is the round loaded at spawn. Every stowed round is one the mount's gun chambers. The gun fires no more than its counts. A belt-fed gun has none of its own: all of a tank's fire from its **belts**.

**Belts**:
What a tank's belt-fed guns fire: one round, in **units** (a drum, a bag, a box: what the crew loads at once), one unit on each gun and the spare ones shared by all.
_Avoid_: magazine (of a gun loaded shell by shell), reserve

## Armor & penetration

(Model: `.agents/docs/design/armor-penetration-and-damage.md`.)

**Ballistic volume**:
A watertight solid mesh plus a material that taxes a penetrator over the line-of-sight distance through it — the single primitive both armor and modules are. Read by the penetration raycast, not the physics solver, so it need not be convex (but must be manifold).
_Avoid_: armor plate, module (those are roles layered on a ballistic volume, not the thing itself)

**Module**:
A ballistic volume that also carries a function and state (engine, breech, optics, transmission). Loses capability when damaged; repairable. Crew and **stowed shells** are the other layered roles.
_Avoid_: component (use it loosely in prose, but the rig term is module)

**Material factor**:
The per-volume multiplier turning line-of-sight distance into penetration cost — high for dense armor steel, low for an engine block. Density/hardness expressed as one number.

**Line-of-sight thickness**:
The geometric distance a penetrator travels through a ballistic volume, entry face to exit face. Slope is captured by this length, not by a separate cosine term.
_Avoid_: effective thickness (that is line-of-sight thickness × material factor — the cost)

**Penetration capability**:
The reference-millimetres of armor a shell can defeat at its *current* velocity — a derivative of velocity for a given shell, not a fixed stat.
_Avoid_: penetration value, pen (it changes shot-to-shot as velocity bleeds)

**Ricochet**:
In the game's damage model, a skid without entry when `ρv²cos²θ < min(fR, 4τx√(x/s)) sin θ`, with `x = t_n/d` and `s = R/(4τ)`; thin plates have less capacity to turn a round (design doc §4; the penetration proxy note owns the evidence). The shipped exit keeps the direction's part along the face, restitution zero, and retains speed magnitude `v sin θ` (a stand-in and an upper bound), both blended by coverage; the outgoing disc is the round's own circle about the axis, which turns where the round rests a body radius off the face. At full coverage a face within the friction angle holds the round. Work and impulse read one flying assembly; its lost energy is the dose to a struck HP pool. A bite goes straight and pays the slope charge.

**Overmatch**:
The game's damage model's thin-plate result: decreasing steel-equivalent thickness over contact calibre raises the pressure law's skid limit toward grazing. It grants no separate verdict or slope exemption.

**Field**:
A dose field thrown by a cause in the game's damage model: strength distributed over directions from an origin, stopped by hard bodies and dosing reached boxes. Its normalized strength distributes carried joules independently of HP; each mechanism converts those joules through its own HP unit, while environment construction reads the physical energy.
_Avoid_: cloud (implies an amorphous shape; older records use it to mean a field)

**Spall cone** (spall):
The field emitted at a reached body exit in the game's damage model, carrying its assigned share of the core's lost energy; the construction retains the rest as line work. A direction still leaving its source has not entered it, but genuine re-entry can return that carried energy to the source, including a hollow body's far wall.

_Avoid_: spalling, fragmentation, frag, spall cloud

**Crossing exchange**:
The work and momentum a projectile transfers to each construction it crosses in the game's damage model, each addressed once: work is split into retained and emitted debris shares, independently of HP conversion. A kept carrier stops at the first resisting contact and transfers its energy and momentum there; only the core continues.

**Witness**:
A substance kind with no resistance, worn only by crew: no layer of the walk, so it never resists, slows, bends or shadows anything. Its HP pool takes dose from what the hard world sent through it — the shell's disc-mean chord times the round's **crew line rate**, and each field direction entering it. Its opposite is a **hard** substance (armour, modules). Decision: ADR-0040; law: design doc §6.
_Avoid_: soft armour, flesh factor (a witness has no factor)

**Crew line rate**:
A round's dose to a witness per unit of chord (round file field `wound`, `assets/rounds/`, TUNED): HP points per decimetre of chord, so 30 empties the 30 HP crew pool over 10 cm. The code keeps it as reference-mm per metre converted at 10 HP points per reference-mm, the same number; that unit names no armour. Round data, never a material's.
_Avoid_: wound rate (the code identifier keeps `wound` until a rename is decided)

**Dose**:
HP deposited into a box in the game's damage model: retained line work and bounce loss convert through their shared energy-to-HP rate, each field's carried joules through its own mechanism's unit, and a crew station's line chord through the crew line rate. Every contribution reaches the box's shot tally before the accumulated total rounds to pool units.
_Avoid_: a dose in reference-mm (reference-mm is a penetration and armour readout, never a dose)

**Energy-to-HP rate**:
The shared conversion between retained line work or bounce loss and HP for hard pools in the game's damage model. Crew-station line dose follows the crew line rate, and each field converts through its own mechanism's unit.

**Line dose**:
What a projectile deposits along its path in the game's damage model: a hard pool takes its retained share of the core's work after outgoing debris, plus a kept carrier's kinetic energy at its first resisting contact, converted at the energy-to-HP rate. A witness takes its exposed chord times the crew line rate, without resisting or taking physical energy.
_Avoid_: transit damage; cost (the chord's reference-mm readout, chord × factor, is never a dose)

**Pool unit**:
A thousandth of an HP point: what an HP pool holds, in the game's damage model, and every pool figure the sim, a record or the wire carries. A shot's dose to a box converts to pool units once and the pool keeps all of it, so doses below a point accumulate and eventually empty it. A pool's size stays whole points, as data authors it.
_Avoid_: fractional HP, sub-point damage (the pool is an integer of pool units)

**Shown health**:
The HP points a pool shows in every view (the HUD's cues, the damage panel, the pen cam): what it holds in **pool units**, rounded up to whole points. A pool short of one whole point lost shows full and is not painted damaged; it shows none exactly when it is emptied. Only this display conversion rounds to whole HP; the simulation keeps pool units.
_Avoid_: displayed HP rounding to nearest (a pool 0.5 points down shows full)

**Burst**:
A burst round's fuze running out: armed by a body whose spend reaches its threshold, after a delay counted as path from that body's exit (restarted by every body met after it), the round bursts at the burst point and throws its **fragment cone** there, or bursts at rest where it stopped first. Law: design doc §5a.
_Avoid_: detonation, explosion (the game state is the burst and its field)

**Fragment cone** (burst field):
The field a **burst** throws from its burst point about the round's flight direction, carrying the round's velocity forward: the **ring**, the casing around the burst core driven as a band; the nose piece, what lies ahead of the core, flies on whole. Every burst throws the ring (playtest fork F7, closed; the burst's ball retired). Code and records call it the burst field. Law: design doc §5a.

**Blast sphere**:
The field of a blast or shockwave, even in every direction. Not built.

**Potency colour**:
The pen cam's colour for a point inside a field: the **potency band** its local intensity falls in (HP points per m², the fields' summed emission over the squared distance), parted at thresholds of the struck tank's crew stations: **knockout** at and above **mid**, the crew pool over the mean face of the tank's crew stations in its sim geometry, in the field's sand; **reduced** from the **floor**, the display's whole point (the least dose a full pool shows a lost point at) over the same face, up to mid, in the dark sand; **nothing** below the floor, uncoloured. For a full pool, knockout promises that a crew station whose face lies wholly there is knocked out; reduced, that it shows a lost point and keeps its pool (short of the last half **pool unit** below mid); nothing, that it shows no lost point, its pool keeping the dose. The pen cam draws a record's fields as one translucent volume, each pixel in the strongest band found along the visible part of its sight line (past the camera's near plane), at that band's one opacity, knockout over reduced over nothing (density, never the sight line's length inside a band); it paints no surface. A field reaches as far as its **depth picture** says: the struck tank's hard bodies drawn from the field's origin once per record and screen size, a texel sized to span at most a pixel of the live screen that shows it at points sampled along the recorded directions (between those points a pixel can be finer than a texel, and every texel grows where a record outgrows the atlas), each direction ending on the first body it enters; the colour is the law × the depth picture. The record wins: a field whose recorded directions all ended at its origin is drawn nowhere. Law: design doc §5, "Potency colour".
_Avoid_: brightness, level, gradient (the band is the dose law's, never a display gain)

**Station**:
The *place* a crewman works — a fixed, spatial ballistic volume, the crew member's posed shape (in code a **crew box**, a name older than the shapes), carrying a **role** (the gunner's station grants the gunnery capabilities). Persists whether occupied by an active crewman, a knocked-out one, or briefly no one. Role lives on the station, not the occupant.
_Avoid_: crew slot, seat, position

**Crewman**:
The occupant — carries an HP pool, a knocked-out state, and (later) skill. **Occupies** one station at a time; backfills a foreign station at degraded effectiveness, the commander being the universal backup. Crew ↔ station is always a 1:1 matching; a swap is a transposition (the knocked-out occupant takes the active crewman's vacated station).
_Avoid_: treating crew as a counter (crew is never a count)

**Capability**:
A gameplay verb the tank can perform, gated *and graded* by its requirements (crew stations + module functions); its current degree is its effectiveness. The grammar (Group / Part / Pool / Backup, evaluated over part qualities) is shared, but the verbs are now **layered by scope** rather than one global list (ADR-0013): per-**servo** slew gates (`requires`), per-**weapon** `fire`/`load` gates, per-**view** gates (`requires`), and a small global `Capability` map for genuinely tank-wide verbs — currently only **Drive**. (Traverse / Fire / Load / GunnerSight / CommanderView were global capabilities before the rig refactor; they moved onto the servo / weapon / view that owns them.)
_Avoid_: action (the player-facing intent verb is a Control; the tank-model verb is a Capability)

**Effectiveness**:
How well a capability is served, ∈ [0, 1] (0 = unavailable, 1 = full): a rate for loading and belt-change work (`time = base / effectiveness`), servo slew and delivered drive torque. A module contributes its HP pool's held share, except an engine, which contributes whole until its HP pool is emptied (provisional, playtest fork F20); a crewman contributes competence in that station (native full, foreign reduced), independent of remaining HP while in action.
_Avoid_: efficiency (reserve that for a single requirement member's coefficient)

**Stowed shell**:
A shell lying in one of its tank's places: a ballistic volume with an HP pool of its own for as long as it lies there. The shell in the gun and the one on its way to it are none; one carried forward to a ready place lies where it came from until it is laid down. Emptied, it is lost and its place is empty.
_Avoid_: ammo box, ammo rack (a rack is a row of places)

**Cookoff**:
A stowed shell bursts as its HP pool is emptied, at one chance for every shell (`assets/damage/cookoff.ron`) — every crew HP pool of its tank is emptied at once. The one terminal, non-repairable event.
_Avoid_: ammo rack explosion, detonation (reserve detonation for HE)

**Union field**:
The material-factor field along a shot's path: at every point, the **max** `material_factor` over the volumes covering it. Cost is its integral, so shared space is charged exactly once, authoring order cannot matter, and adding a volume never lowers protection. In the game's damage model, work is attributed at each depth to the exposed maximum-factor volumes: retained work becomes line dose, outgoing work feeds debris, and ownership filters neither.
_Avoid_: CSG merge, boolean union of the meshes (the union is evaluated lazily on the ray; no merged mesh exists)

**Walk**:
How one sample ray is resolved: collect *all* crossings, pair them per volume into enter/exit runs, ε-weld near-touching runs, then integrate cost along the field and fire the boundary laws at each factor step. Replaces the serial one-plate-at-a-time march, in which overlapping and exactly-abutting plates were both crossed free.
_Avoid_: march (that is the shell's flight through the world; the walk is what happens inside one crossing)

**Shell** (as a sampled disc):
The projectile as a caliber-wide body rather than a line: k sample rays (the axis plus a ring at `caliber/2`) each walked, then aggregated. Every scalar the point model consumed becomes an area aggregate — the mean entry normal `n̄`, and the covered fraction **η**, which scales cost, the speed a ricochet loses and its deflection angle alike. A fragment is this same primitive at r→0, k=1.

**η** (engagement fraction):
The fraction of a shell's disc covered by material at a crossing. η = 1 is a fully-buried hit, η = 0 flies free, and everything between is continuous — which is what makes a graze a partial ricochet, an MG port a graded weakspot, and a weakspot caliber-gated without any authored weakspot data.

**ε-weld**:
Runs separated by less than the weld tolerance — DERIVED ≈2 mm, measured **perpendicular** to the faces — merge into one run. It merges event *topology*, not material: one entry face, one exit face, one contact read, while the gap itself is never charged and material steps inside the welded run still spall by the field law. Bounds the omitted void per run at ε, so a picket fence cannot chain into one plate.
_Avoid_: tolerance, snapping (this deletes phantom faces; it never creates steel)

**Corridor**:
A path through a tank that reaches crew or ammunition without crossing enough material to stop the admitting caliber. Always an authoring defect: the ray fuzzer reports one with its admitting caliber and per-caliber η ("this seam admits ≥8 mm; at 88 mm η = 0.93") and fails the gate by name.

**Fail-closed**:
The armor read's response to a question it cannot answer honestly — an unpairable topology, an unprobeable collider, a replica with no authoritative verdict. The round stops where it was: no perforation, no spall, no transit damage, no fabricated event. Free penetration is the one outcome worse than a stopped shell, because it is indistinguishable from armor that was never modeled.
