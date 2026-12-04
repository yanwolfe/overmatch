# Track contact, slice 1, commit 1: the engine tripwires (2026-12-04)

Subject: the game's track model, the instants inside one physics step at which its contact pass
will read and act. Game state only. Source: `.agents/scratch/track-contact-build-design-2026-12-04.md`
(the design), section 6.1's brief, commit 1.

## Results

| Tripwire | Result | What the engine does |
|---|---|---|
| 1. A sleeping body whose `Sleeping` a command queued at the Read anchor removes | GREEN | It holds a solver body at the `BeltStep` anchor of the same step, and its resting pair is solved in that step |
| 2. The same, the command queued by the collision hook | GREEN | The same. U2's unread link is now decided: the hook's queued command lands before `SolverSystems::PrepareSolverBodies` of its own step |
| 3. A force set at the `BeltStep` anchor changes the velocity by `F·dt/m` in that step | RED, as stated | The schedule refuses to build. Ordered on either side of `SolverSystems::PrepareJoints`, the force acts in that step by exactly `F·dt/m` |

Tripwires 1 and 2 are in `src/tests/avian_step_instants.rs`, committed. Tripwire 3 is left out of
the commit: the project has no convention for a known-red guard (`#[ignore]` marks measurement
beds and manual GPU checks only). Its full text is below.

## How the tripwires are built

- Tripwire 1 mounts the shipped group, `crate::offline_physics()`. Tripwire 2 mounts the same
  group with the probe's hook in place of `track::stop_contacts::WorldContacts`: Avian takes one
  hook set.
- One physics step per update (`headless_test::start_fixed_clock`). Every observation is stamped
  with the physics step it was made in, so "the same step" is asserted, not assumed.
- Fixture: a cube resting on a static slab under gravity, stepped until it sleeps.
- "Holds a solver body": at the `BeltStep` anchor (in `PhysicsStepSystems::Solver`, after
  `SolverSystems::PrepareSolverBodies`, before `SolverSystems::PrepareContactConstraints`) the cube
  is not `Sleeping`, has a valid `SolverBodyIndex`, and `SolverBodies` holds it at that index.
- "Its pair is solved": after the solver, before `PhysicsStepSystems::Sleeping`, a prepared contact
  constraint of the cube and slab pair names the cube's solver body and carries a positive
  `total_impulse`. The constraint is built in that step and the impulse is what that step's solve
  applied.
- Tripwire 2's hook removes `Sleeping` from every sleeping body of a pair it is asked about and
  keeps no point. A kept pair with an awake side starts generating constraints, and Avian's own
  status change (`apply_contact_status_changes`) wakes the island in the same window (READ). With
  no point kept, the hook's command is the only wake. The test checks the pair ends not touching.
  The pair is a still kinematic sphere sunk into the cube's side, clear of the slab.

## Observations (run once, no test left behind)

Each in the tripwires' fixture, on the same compositions.

**The wake, by anchor.** The command removes `Sleeping` once; the columns give the step in which
the cube was last asleep at the Read anchor, held a solver body at `BeltStep`, and had its pair
solved.

| Wake queued | asleep at Read | in the solver | pair solved |
|---|---|---|---|
| after `First`, before `BroadPhase` | (awake by Read) | step 1 | step 1 |
| at the Read anchor (tripwire 1) | step 1 | step 1 | step 1 |
| after `NarrowPhase`, before `Solver` | step 1 | step 1 | step 1 |
| after `Solver`, before `Sleeping` (tripwire 1's mutant) | step 1 | step 2 | step 2 |

A wake queued after the narrow phase still lands in that step's solver; its pair was asleep through
the narrow phase and is solved with the manifold it slept with, as `avian_ext::compliance`'s module
doc states. The mutant row shows tripwire 1 turns red when the wake lands after
`PrepareSolverBodies`.

**The hook's control.** A hook that keeps no point and queues nothing leaves the cube asleep through
four steps (no solver body, no solved pair). Tripwire 2's fixture has no wake but the hook's.

**The force, by anchor.** One force set once, on a free body without gravity; the velocity it
gained over `F·dt/m`, in the step it was set and in the next.

| Force set | that step | next step |
|---|---|---|
| after `PrepareSolverBodies`, before `PrepareContactConstraints` (as stated) | schedule refused | |
| after `PrepareSolverBodies`, before `PrepareJoints` | 0.9999998 | 0 |
| after `PrepareJoints`, before `PrepareContactConstraints` | 0.9999998 | 0 |
| after `PreSubstep`, before `Substep` (tripwire 3's mutant) | 192 | 0 |

192 is DERIVED: six substeps over a 1/32 s step; past `pre_process_velocity_increments` the
acceleration is added unscaled as a velocity in every substep (V4's mechanism). Tripwire 3 would
catch its mutant.

## Why tripwire 3 is red

`bevy_ecs` refuses `PhysicsSchedule` at initialization (ambiguity detection at error, V1): five
pairs of systems with conflicting access and no order. The test's system holds `Forces`, which
writes `LinearVelocity` and `AngularVelocity`; Avian's `prepare_xpbd_joint::<J>` for `FixedJoint`,
`RevoluteJoint`, `SphericalJoint`, `PrismaticJoint` and `DistanceJoint` reads both through
`RigidBodyQueryReadOnly`. They sit in `SolverSystems::PrepareJoints`, which the design's window
(after `PrepareSolverBodies`, before `PrepareContactConstraints`) contains without ordering against
(`vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/xpbd/plugin.rs`; the chain in
`dynamics/solver/schedule.rs`). `PhysicsPlugins::default()` mounts the joint plugins whether or not
the game spawns a joint. `bounded::bound_contacts` and `soft_run`'s two systems share the window
today without a conflict; any system that sets a force through `Forces` there does not.

The error, as the run printed it:

```
Error when initializing schedule PhysicsSchedule: 5 pairs of systems with conflicting data access
have indeterminate execution order. Consider adding `before`, `after`, or `ambiguous_with`
relationships between these:
 -- prepare_xpbd_joint<FixedJoint> (in sets PrepareJoints, Solver) and
    a_force_set_at_the_belt_step_anchor_acts_in_that_step::{{closure}} (in set Solver)
    conflict on: ["avian3d::dynamics::rigid_body::LinearVelocity",
                  "avian3d::dynamics::rigid_body::AngularVelocity"]
 (the same for RevoluteJoint, SphericalJoint, PrismaticJoint, DistanceJoint)
```

## Tripwire 3, full text as the design states it

For `src/tests/avian_step_instants.rs`, after tripwire 2. It uses the file's `composed` and `SIDE`;
the module doc then names the third contract again.

```rust
/// A force set at the `BeltStep` anchor changes the body's velocity by `F·dt/m` in that step. The
/// track's contact pass relies on it: Settle sets every applied ground force of the step there.
/// Mutant: the force set after `SolverSystems::PreSubstep`, past the increments' scaling.
#[test]
fn a_force_set_at_the_belt_step_anchor_acts_in_that_step() {
    let mut app = composed(crate::offline_physics());
    app.insert_resource(Gravity::ZERO);
    let free = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Position(Vec3::ZERO),
            Collider::cuboid(SIDE, SIDE, SIDE),
        ))
        .id();
    app.update();
    app.update();
    // Fixture: one force, set once.
    let force = Vec3::X * 10.0;
    app.add_systems(
        PhysicsSchedule,
        (move |mut bodies: Query<Forces>, mut set: Local<bool>| {
            if !*set {
                bodies
                    .get_mut(free)
                    .expect("fixture: the free body takes forces")
                    .apply_force(force);
                *set = true;
            }
        })
        .in_set(PhysicsStepSystems::Solver)
        .after(SolverSystems::PrepareSolverBodies)
        .before(SolverSystems::PrepareContactConstraints),
    );
    let before = app.world().get::<LinearVelocity>(free).unwrap().0;
    app.update();
    let gained = app.world().get::<LinearVelocity>(free).unwrap().0 - before;
    let dt = app
        .world()
        .resource::<Time<Fixed>>()
        .timestep()
        .as_secs_f32();
    let mass = app.world().get::<ComputedMass>(free).unwrap().value();
    let expected = force * dt / mass;
    // Resolution: f32 summation over the substeps.
    assert!(
        (gained - expected).length() <= 1e-4 * expected.length(),
        "the step gained {gained}, the force gives {expected}"
    );
}
```

Once the anchor is amended, the one change is the ordering: `.after(SolverSystems::PrepareJoints)`
in place of `.after(SolverSystems::PrepareSolverBodies)`. That variant is the third row of the
force table, green.

## What the design must change

1. Section 2, U2: the unread link is decided. Replace "Not read: that the hook's own queued command
   is applied inside the same flush ... Slice 1's first commit is the tripwire that decides it" with:
   the hook's queued command lands before `PrepareSolverBodies` of its own step, tripwire 2 in
   `src/tests/avian_step_instants.rs`; tripwire 1 guards the command queued at Read.
2. Section 2, a new row beside V1: `SolverSystems::PrepareJoints` lies inside the window after
   `PrepareSolverBodies` and before `PrepareContactConstraints`, and its five
   `prepare_xpbd_joint::<J>` systems read `LinearVelocity` and `AngularVelocity`. A system holding
   `Forces` in that window must be ordered against the set, or the schedule refuses to build.
3. Section 3.2's Settle row and section 3.1's `BeltStep` row: the anchor becomes "in `Solver`,
   after `SolverSystems::PrepareJoints`, before `PrepareContactConstraints`". Decision: after, not
   before. Both sides give the same force (observed). After is the narrowest slot that keeps every
   requirement the design states: every wake has landed (before `PrepareSolverBodies`), laws and
   forces are set before `PrepareContactConstraints` and `PreSubstep`. It also keeps `BeltStep`
   apart from `JointSystems::PrepareLocalFrames`, which sits before `PrepareJoints`. The drivetrain
   and `bounded::bound_contacts` open `.after(BeltStep)` as written.
4. Section 6.1's brief, commit 1: tripwire 3 is added with the amended anchor once section 3.2 is
   amended, and must be in before the pass moves (commit 5). The rest of slice 1 is unaffected:
   the wake tripwires, on which the brief stops the slice if red, are green.

Nothing in section 3.2's claim "every wake of the step has landed by Settle (V5, U2)" changes; the
wake table adds that a wake queued after the narrow phase and before the solver lands too.
