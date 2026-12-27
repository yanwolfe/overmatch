//! Guards for the fork's warm-start fixes (`vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md`):
//! the impulses a pair hands from one step to the next ("Warm-start matching"; draft
//! `upstream/avian-nearest-warm-start-contact.md`), and friction kept in world space ("Friction warm
//! start in world space"; draft `upstream/avian-friction-warm-start-turned-basis.md`). Game state
//! only. A tank parked on rubble relies on them: what a light piece under it loses at the ground
//! between steps, the hull feels as a jump in force.

use avian3d::collision::contact_types::PackedFeatureId;
use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::prelude::*;
use bevy::prelude::*;

/// Every stored impulse goes once, whole and with its friction, to the point that stands where it
/// pressed and faces the way it did, whatever the order of manifolds and points. Fails for an
/// impulse dropped beside a point in reach, handed out twice, sent to another face or another
/// triangle's contact, or left to the first manifold or point that fits.
#[test]
fn each_stored_impulse_is_handed_on_once_to_the_contact_that_still_stands_there() {
    // Fixture: the matching distance, m; a step inside it, and one well past it.
    const REACH: f32 = 0.1;
    const NEAR: Vec3 = Vec3::new(0.03, 0.0, 0.0);
    const FAR: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const HERE: Vec3 = Vec3::ZERO;
    const UP: Vec3 = Vec3::Y;
    /// Fixture: each point's friction as a share of its normal impulse.
    const FRICTION: Vec3 = Vec3::new(0.5, 0.0, 0.25);
    /// A point of a manifold of its own: its normal, its anchors, its feature ids (one number for
    /// both, or none known) and an impulse, N s: a previous point's stored one, a new point's
    /// expected one. Previous points hold distinct powers of two, so a sum names its parts.
    type Point = (Vec3, [Vec3; 2], Option<u32>, f32);
    let at = |place: Vec3, id, impulse| -> Point { (UP, [place; 2], id, impulse) };
    // Fixture: two planes 10 degrees apart, meeting at one corner.
    let slope = Quat::from_rotation_z(10_f32.to_radians()) * UP;

    let cases: [(&str, Vec<Point>, Vec<Point>); 10] = [
        (
            "a corner's unnamed twin leaves for the next corner",
            vec![
                at(HERE, Some(1), 1.0),
                at(HERE, None, 2.0),
                at(FAR, Some(2), 4.0),
            ],
            vec![
                at(HERE, Some(1), 3.0),
                at(FAR, Some(2), 4.0),
                at(FAR, None, 0.0),
            ],
        ),
        (
            "ids change in place",
            vec![at(HERE, Some(1), 1.0)],
            vec![at(NEAR, Some(2), 1.0), at(FAR, Some(3), 0.0)],
        ),
        (
            "ids go before place",
            vec![at(HERE, Some(1), 1.0)],
            vec![at(HERE, Some(2), 0.0), at(NEAR, Some(1), 1.0)],
        ),
        (
            "unnamed points go by place",
            vec![at(HERE, None, 1.0), at(NEAR, None, 2.0)],
            vec![at(HERE, None, 1.0), at(NEAR, None, 2.0)],
        ),
        (
            "equally near points",
            vec![at(HERE, None, 1.0)],
            vec![at(NEAR, None, 0.0), at(-NEAR, None, 1.0)],
        ),
        (
            "nothing in reach",
            vec![at(HERE, None, 1.0), at(HERE, Some(1), 2.0)],
            vec![at(FAR, None, 0.0), at(FAR, Some(2), 0.0)],
        ),
        (
            "another triangle's feature of the same number",
            vec![at(HERE, Some(1), 1.0)],
            vec![at(FAR, Some(1), 0.0)],
        ),
        (
            "a corner that slides past the reach in one step",
            vec![at(HERE, Some(1), 1.0)],
            vec![(UP, [FAR, HERE], Some(1), 1.0)],
        ),
        (
            "other faces",
            vec![at(HERE, Some(1), 1.0), at(HERE, None, 2.0)],
            vec![
                (-UP, [HERE; 2], Some(1), 0.0),
                (Vec3::X, [HERE; 2], None, 0.0),
            ],
        ),
        (
            "two planes at one corner",
            vec![at(HERE, Some(1), 1.0), (slope, [HERE; 2], Some(1), 2.0)],
            vec![at(HERE, Some(1), 1.0), (slope, [HERE; 2], Some(1), 2.0)],
        ),
    ];
    let point = |(_, [anchor1, anchor2], id, _): Point| {
        let point = ContactPoint::new(anchor1, anchor2, anchor1, 0.0);
        id.map_or(point, |id| {
            point.with_feature_ids(PackedFeatureId::face(id), PackedFeatureId::vertex(id))
        })
    };
    for (case, previous, new) in cases {
        for order in 0..4 {
            let (mut previous, mut new) = (previous.clone(), new.clone());
            if order & 1 != 0 {
                previous.reverse();
            }
            if order & 2 != 0 {
                new.reverse();
            }
            let previous: Vec<_> = (previous.into_iter())
                .map(|stored| {
                    let mut old = point(stored);
                    old.warm_start_normal_impulse = stored.3;
                    old.warm_start_tangent_impulse = stored.3 * FRICTION;
                    ContactManifold::new([old], stored.0)
                })
                .collect();
            let mut manifolds: Vec<_> = (new.iter())
                .map(|&next| ContactManifold::new([point(next)], next.0))
                .collect();
            ContactManifold::match_contacts(&mut manifolds, &previous, REACH);
            for (k, (manifold, (.., expected))) in manifolds.iter().zip(&new).enumerate() {
                let handed = manifold.points[0];
                assert_eq!(
                    (
                        handed.warm_start_normal_impulse,
                        handed.warm_start_tangent_impulse
                    ),
                    (*expected, *expected * FRICTION),
                    "{case}, order {order}: new point {k}"
                );
            }
        }
    }
}

/// The shipped narrow phase hands a body's whole load on through every pair, however many triangles
/// the pair touches: a piece standing on a terrain grid node touches six. Fails if a pair of more
/// than four manifolds, or any other, is left unmatched.
#[test]
fn a_body_over_many_triangles_keeps_its_load_between_steps() {
    /// The pair's normal impulse as the solver finds it, N s.
    #[derive(Resource)]
    struct Handed([Entity; 2], f32);
    fn normal_impulse(contacts: &ContactGraph, [a, b]: [Entity; 2]) -> f32 {
        let (_, pair) = contacts
            .get(a, b)
            .expect("fixture: the box meets the floor");
        (pair.manifolds.iter())
            .flat_map(|manifold| &manifold.points)
            .map(|point| point.warm_start_normal_impulse)
            .sum()
    }
    let mut app = super::avian_child_pose_churn::physics_app();
    app.add_systems(
        PhysicsSchedule,
        (|contacts: Res<ContactGraph>, mut handed: ResMut<Handed>| {
            handed.1 = normal_impulse(&contacts, handed.0);
        })
        .after(PhysicsStepSystems::NarrowPhase)
        .before(PhysicsStepSystems::Solver)
        .run_if(resource_exists::<Handed>),
    );
    // Fixture: a level floor of six triangles about one node, as a terrain grid's diagonals make.
    let rim = [
        (1., 0.),
        (1., 1.),
        (0., 1.),
        (-1., 0.),
        (-1., -1.),
        (0., -1.),
    ];
    let vertices = std::iter::once((0., 0.))
        .chain(rim)
        .map(|(x, z)| Vec3::new(x, 0.0, z))
        .collect();
    let triangles = (0..6).map(|k| [0, 1 + (k + 1) % 6, 1 + k]).collect();
    let floor = (app.world_mut())
        .spawn((
            RigidBody::Static,
            Position::default(),
            Collider::trimesh(vertices, triangles),
        ))
        .id();
    // Fixture: a box standing on the node, its lower face 1 mm into the floor.
    let body = (app.world_mut())
        .spawn((
            RigidBody::Dynamic,
            Position(Vec3::Y * 0.249),
            Collider::cuboid(0.5, 0.5, 0.5),
            SleepingDisabled,
        ))
        .id();
    // Fixture: steps for the floor to take the load.
    for _ in 0..16 {
        app.update();
    }
    let pair = [floor, body];
    app.insert_resource(Handed(pair, 0.0));
    for _ in 0..8 {
        let contacts = app.world().resource::<ContactGraph>();
        let manifolds = (contacts.get(floor, body).expect("a resting box"))
            .1
            .manifolds
            .len();
        assert!(manifolds > 4, "fixture: {manifolds} manifolds");
        let stored = normal_impulse(contacts, pair);
        assert!(stored > 0.0, "fixture: the floor bears the box");
        app.update();
        let handed = app.world().resource::<Handed>().1;
        // Resolution: f32 rounding of a sum taken in another order, tens of ulps.
        assert!(
            (handed - stored).abs() <= 1e-5 * stored,
            "the pair ended a step with {stored} N s and starts the next with {handed}"
        );
    }
}

/// The fixture's one constraint at one moment of a step: its normal, its first tangent direction
/// and, per point (feature ids), the friction impulse its tangent part holds in world space and the
/// warm start its manifold point stores.
#[derive(Clone, Debug)]
struct Friction {
    normal: Vec3,
    tangent: Vec3,
    points: Vec<([u32; 2], Vec3, Vec3)>,
}

/// The last step's friction before its substeps: its warm start.
#[derive(Resource, Default)]
struct WarmStart(Option<Friction>);

fn friction(constraints: &ConstraintGraph, contacts: &ContactGraph) -> Friction {
    let mut all = (constraints.colors.iter()).flat_map(|color| &color.contact_constraints);
    let constraint = all.next().expect("fixture: the box meets the slab");
    assert!(
        all.next().is_none(),
        "fixture: one manifold, one constraint"
    );
    let (_, pair) = contacts
        .get_by_id(constraint.contact_id)
        .expect("a constraint's pair is in the contact graph");
    let [t1, t2] = constraint.tangent_directions();
    let points = (constraint.points.iter())
        .zip(&pair.manifolds[constraint.manifold_index].points)
        .map(|(point, contact)| {
            let part = (point.tangent_part.as_ref()).expect("fixture: the contact has friction");
            (
                [contact.feature_id1.0, contact.feature_id2.0],
                part.impulse.x * t1 + part.impulse.y * t2,
                contact.warm_start_tangent_impulse,
            )
        })
        .collect();
    Friction {
        normal: constraint.normal,
        tangent: t1,
        points,
    }
}

fn at_warm_start(
    constraints: Res<ConstraintGraph>,
    contacts: Res<ContactGraph>,
    mut warm: ResMut<WarmStart>,
) {
    warm.0 = Some(friction(&constraints, &contacts));
}

/// A point's friction warm start re-applies the world-space impulse it ended the last step with,
/// whatever the tangent directions do between steps, carried onto the new contact plane. Who
/// relies on it: resting rubble's sleep (Avian's, judged by `avian_ext::rest_test`) and its freeze
/// (`debris::freeze`). Fixture: a box held by static friction on a slab under gravity tilted along
/// X, its velocity set along X+Z for one step and along X−Z for the next, a quarter turn of the
/// first direction with the held impulse on both directions of each step. Fails if the warm start
/// re-applies components along the turned directions (upstream 0.8.0), if the point stores its
/// components padded into a vector, or if the matcher drops the impulse.
#[test]
fn friction_warm_start_survives_a_turned_tangent_basis() {
    let mut app = super::avian_child_pose_churn::physics_app();
    // Fixture: the along-slab part 0.2 of the normal part, inside Avian's default friction (0.5).
    let gravity = Vec3::new(2.0, -9.81, 0.0);
    app.insert_resource(Gravity(gravity)).add_systems(
        PhysicsSchedule,
        at_warm_start
            .in_set(SolverSystems::PreSubstep)
            .run_if(resource_exists::<WarmStart>),
    );
    app.world_mut()
        .spawn((RigidBody::Static, Collider::cuboid(4.0, 1.0, 4.0)));
    // Fixture: the box's lower face 1 mm into the slab's upper face.
    let cube = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Collider::cuboid(1.0, 1.0, 1.0),
            Position(Vec3::Y * 0.999),
            SleepingDisabled,
        ))
        .id();
    // Fixture: steps for static friction to take the load.
    for _ in 0..16 {
        app.update();
    }
    app.init_resource::<WarmStart>();
    let mut step = |kick: Vec3| {
        // Fixture: a creep speed (m/s); it only sets the step's first tangent direction.
        app.world_mut()
            .get_mut::<LinearVelocity>(cube)
            .expect("a dynamic body")
            .0 = kick * 1e-3;
        app.update();
        let world = app.world();
        let started = (world.resource::<WarmStart>().0.clone())
            .expect("`at_warm_start` runs at every step's `PreSubstep` once `WarmStart` exists");
        // A step's constraints and stored points stand until the next step's narrow phase and
        // `prepare_contact_constraints`, so the friction it ended with is read after the update.
        (started, friction(world.resource(), world.resource()))
    };
    let kicks = [Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 0.0, -1.0)].map(Vec3::normalize);
    let (_, before) = step(kicks[0]);
    let (after, _) = step(kicks[1]);
    for (friction, kick) in [(&before, kicks[0]), (&after, kicks[1])] {
        // Fixture: the first direction is the kick projected onto the contact plane; 0.999 admits
        // a 2.6° tilt of the plane, far more than a box resting on a slab has.
        assert!(
            friction.tangent.dot(kick).abs() > 0.999,
            "fixture: the velocity {kick} sets the first tangent direction, {}",
            friction.tangent
        );
    }

    let mass = app
        .world()
        .get::<ComputedMass>(cube)
        .expect("a body")
        .value();
    let substep = crate::sim_tick::SIM_STEP.timestep.as_secs_f32()
        / crate::sim_tick::SIM_STEP.substeps.get() as f32;
    let held: Vec3 = before.points.iter().map(|&(_, ended, _)| ended).sum();
    // Fixture: a held box's friction per substep balances the weight's along-slab part, m g_x h
    // (DERIVED); half of that keeps it away from zero, where every comparison below would pass.
    assert!(
        held.length() > 0.5 * mass * gravity.x * substep,
        "fixture: friction holds the box, {held} N s"
    );
    let ids = |friction: &Friction| {
        let mut ids: Vec<_> = friction.points.iter().map(|&(ids, ..)| ids).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };
    assert_eq!(ids(&after), ids(&before), "fixture: the points persist");
    assert_eq!(
        ids(&before).len(),
        before.points.len(),
        "fixture: distinct ids"
    );

    // Resolution: f32 rounding through projections onto unit directions, tens of ulps of the
    // impulse; a turned or padded impulse misses by the order of the impulse itself.
    let rounding = 1e-5;
    for &(ids, started, _) in &after.points {
        let &(_, ended, _) = (before.points.iter())
            .find(|&&(previous, ..)| previous == ids)
            .expect("a persisting point");
        let carried = ended - after.normal * after.normal.dot(ended);
        assert!(
            started.abs_diff_eq(carried, rounding * ended.length()),
            "{ids:?}: the warm start {started} is not the impulse {ended} the point ended with, \
             on the new contact plane {carried}"
        );
    }
    for &(ids, ended, stored) in &before.points {
        assert!(
            stored.abs_diff_eq(ended, rounding * ended.length()),
            "{ids:?}: the stored warm start {stored} is not the ended impulse {ended} in world space"
        );
    }
}
