//! Guards for the warm-start correctness fixes and game-owned predecessor ranking
//! (`vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md`, "Warm-start matching"), and for the
//! friction warm start kept in world space (the same ledger, "Friction warm start in world space").
//! Game state only: the server's contacts between bodies. The server relies on warm starts
//! following the closest admissible contact, within a manifold and across the pair, and on the
//! friction a point re-applies being the impulse it was solved for. Drafts:
//! `upstream/avian-unknown-contact-feature-identity.md`,
//! `upstream/avian-nearest-warm-start-contact.md` and
//! `upstream/avian-friction-warm-start-turned-basis.md`.

use avian3d::collision::contact_types::PackedFeatureId;
use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::prelude::*;
use bevy::prelude::*;

/// UNKNOWN feature ids carry no identity; only nearby anchors may match them, and the closest wins.
/// Upstream's matcher reads two UNKNOWN ids as one identity and takes the first previous point.
#[test]
fn unknown_contact_features_match_by_position() {
    // Fixture: two distinct points, both outside and inside a 0.1 m matching radius.
    for separation in [1.0, 0.05] {
        let at = Vec3::X * separation;
        let mut previous = [Vec3::ZERO, at].map(|at| ContactPoint::new(at, at, at, 0.0));
        previous[0].warm_start_normal_impulse = 5.0;
        previous[1].warm_start_normal_impulse = 11.0;
        let mut next = ContactManifold::new([ContactPoint::new(at, at, at, 0.0)], Vec3::Y);
        crate::avian_ext::contact_match::match_pair(
            std::slice::from_mut(&mut next),
            &[ContactManifold::new(previous, Vec3::Y)],
            0.1,
        );
        assert_eq!(
            next.points[0].warm_start_normal_impulse, 11.0,
            "UNKNOWN IDs must select the closest admissible anchors, separation {separation}"
        );
    }
}

/// A point with no admissible predecessor starts cold: an UNKNOWN point whose only predecessor lies
/// beyond the matching radius, and a known point whose only predecessor holds other feature ids,
/// its anchors coincident in either orientation. Fails if UNKNOWN ids admit by identity (upstream's
/// first point at any distance), or known ids admit by distance in either orientation.
#[test]
fn a_point_without_an_admissible_predecessor_starts_cold() {
    // Fixture: two distinct anchors, 1 m apart, against a 0.1 m matching radius.
    let (near, far) = (Vec3::ZERO, Vec3::Y);
    let point = |anchor1: Vec3, anchor2: Vec3, ids: Option<[u32; 2]>| {
        let mut point = ContactPoint::new(anchor1, anchor2, anchor1, 0.0);
        if let Some([id1, id2]) = ids {
            point.feature_id1 = PackedFeatureId::face(id1);
            point.feature_id2 = PackedFeatureId::face(id2);
        }
        point
    };
    // Each case: the new point, then its predecessor, as (anchor1, anchor2, feature ids).
    let cases = [
        (
            "UNKNOWN, 1 m away",
            point(near + Vec3::X, far + Vec3::X, None),
            point(near, far, None),
        ),
        (
            "other ids, coincident",
            point(near, far, Some([1, 2])),
            point(near, far, Some([3, 4])),
        ),
        (
            "other ids, swapped",
            point(near, far, Some([1, 2])),
            point(far, near, Some([3, 4])),
        ),
    ];
    for (case, new, mut previous) in cases {
        // Fixture: a cached impulse, N s.
        previous.warm_start_normal_impulse = 11.0;
        previous.warm_start_tangent_impulse = Vec3::new(7.0, 0.0, 13.0);
        let mut next = ContactManifold::new([new], Vec3::Y);
        next.match_contacts(&[previous], 0.1);
        let started = next.points[0];
        assert_eq!(
            (
                started.warm_start_normal_impulse,
                started.warm_start_tangent_impulse
            ),
            (0.0, Vec3::ZERO),
            "{case}: a point without an admissible predecessor took its impulses"
        );
    }
}

/// The shipped narrow phase must rank predecessors across the pair. Upstream's matcher, run once
/// per old manifold, lets a later offset point overwrite a
/// coincident point; either order must keep both impulse fields from the coincident point. Sensors
/// preserve the cache without solver writes.
#[test]
fn nearest_warm_start_is_selected_across_old_manifolds() {
    for reversed in [false, true] {
        let mut app = super::avian_child_pose_churn::physics_app();
        app.insert_resource(Gravity(Vec3::ZERO));
        // Fixture: overlapping stationary spheres produce one stable contact.
        let a = app
            .world_mut()
            .spawn((
                RigidBody::Static,
                Position(Vec3::ZERO),
                Collider::sphere(1.0),
            ))
            .id();
        let b = app
            .world_mut()
            .spawn((
                RigidBody::Dynamic,
                Position(Vec3::Y * 1.5),
                Collider::sphere(1.0),
                Sensor,
            ))
            .id();
        app.update();
        app.update();
        let expected;
        {
            let mut graph = app.world_mut().resource_mut::<ContactGraph>();
            let (_, pair) = graph.get_mut(a, b).expect("fixture spheres overlap");
            assert_eq!(pair.manifolds.len(), 1);
            let manifold = &pair.manifolds[0];
            assert_eq!(manifold.points.len(), 1);
            let mut coincident = manifold.points[0];
            assert_ne!(coincident.feature_id1, PackedFeatureId::UNKNOWN);
            assert_ne!(coincident.feature_id2, PackedFeatureId::UNKNOWN);
            // Fixture: distinct cached normal and tangent impulses, N s.
            coincident.warm_start_normal_impulse = 11.0;
            coincident.warm_start_tangent_impulse = Vec3::new(7.0, 0.0, 13.0);
            expected = coincident;
            let mut offset = coincident;
            // Fixture: distinct anchors retain the generated contact's feature identity.
            offset.anchor1 += Vec3::X * 0.05;
            offset.anchor2 += Vec3::X * 0.05;
            offset.warm_start_normal_impulse = 5.0;
            offset.warm_start_tangent_impulse = Vec3::new(2.0, 0.0, 3.0);
            let normal = manifold.normal;
            pair.manifolds = vec![
                ContactManifold::new([coincident], normal),
                ContactManifold::new([offset], normal),
            ];
            if reversed {
                pair.manifolds.reverse();
            }
        }
        app.update();
        let graph = app.world().resource::<ContactGraph>();
        let (_, pair) = graph.get(a, b).expect("stationary pair persists");
        assert_eq!(pair.manifolds.len(), 1);
        assert_eq!(pair.manifolds[0].points.len(), 1);
        let selected = pair.manifolds[0].points[0];
        assert_eq!(
            selected.warm_start_normal_impulse, expected.warm_start_normal_impulse,
            "manifold order reversed: {reversed}"
        );
        assert_eq!(
            selected.warm_start_tangent_impulse, expected.warm_start_tangent_impulse,
            "manifold order reversed: {reversed}"
        );
    }
}

/// The engine's known-ID matcher retains upstream's first identity match and early exit;
/// distance ranking belongs to the game's ContactMatcher seam.
#[test]
fn known_feature_identity_keeps_upstreams_first_match() {
    // Fixture: the same known faces at two positions, with distinct cached impulses.
    let mut previous = [Vec3::X, Vec3::ZERO].map(|at| {
        ContactPoint::new(at, at, at, 0.0)
            .with_feature_ids(PackedFeatureId::face(1), PackedFeatureId::face(2))
    });
    previous[0].warm_start_normal_impulse = 5.0;
    previous[1].warm_start_normal_impulse = 11.0;
    let mut next = ContactManifold::new([previous[1]], Vec3::Y);
    next.match_contacts(&previous, 0.1);
    assert_eq!(next.points[0].warm_start_normal_impulse, 5.0);
}

/// The fixture's one constraint at one moment of a step: its first tangent direction and, per point
/// (feature ids), the friction impulse its tangent part holds in world space and the warm start
/// its manifold point stores.
#[derive(Clone, Debug)]
struct Friction {
    tangent: Vec3,
    points: Vec<([u32; 2], Vec3, Vec3)>,
}

/// The last step's friction before its substeps (the warm start) and after the solver stored it.
#[derive(Resource, Default)]
struct Steps {
    warm: Option<Friction>,
    end: Option<Friction>,
}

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
        tangent: t1,
        points,
    }
}

fn at_warm_start(
    constraints: Res<ConstraintGraph>,
    contacts: Res<ContactGraph>,
    mut steps: ResMut<Steps>,
) {
    steps.warm = Some(friction(&constraints, &contacts));
}

fn at_end(
    constraints: Res<ConstraintGraph>,
    contacts: Res<ContactGraph>,
    mut steps: ResMut<Steps>,
) {
    steps.end = Some(friction(&constraints, &contacts));
}

/// A point's friction warm start re-applies the world-space impulse it ended the last step with,
/// whatever the tangent directions do between steps. Avian takes a step's first tangent direction
/// from the bodies' relative velocity, which at rest is solver noise and turns by any angle from
/// step to step; components kept along one step's directions and re-applied along the next push
/// the right amount the wrong way, and resting rubble creeps. Who relies on it: resting rubble's
/// sleep (Avian's, judged by `avian_ext::rest_test`) and its freeze (`debris::freeze`). Fixture: a
/// box held by static friction on a slab under gravity tilted along X, its velocity set along X
/// for one step and along Z for the next, a quarter turn of the first direction. Fails if the
/// point stores two components (upstream 0.8.0 re-applies them along Z), if the warm start does
/// not re-express the stored impulse along the new directions, or if the matcher drops it.
#[test]
fn friction_warm_start_survives_a_turned_tangent_basis() {
    let mut app = super::avian_child_pose_churn::physics_app();
    // Fixture: the along-slab part 0.2 of the normal part, inside Avian's default friction (0.5).
    let gravity = Vec3::new(2.0, -9.81, 0.0);
    app.insert_resource(Gravity(gravity)).add_systems(
        PhysicsSchedule,
        (
            at_warm_start.in_set(SolverSystems::PreSubstep),
            at_end
                .after(SolverSystems::StoreContactImpulses)
                .before(PhysicsStepSystems::Finalize),
        )
            .run_if(resource_exists::<Steps>),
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
    app.init_resource::<Steps>();
    let mut step = |direction: Vec3| {
        // Fixture: a creep speed (m/s); it only sets the step's first tangent direction.
        app.world_mut()
            .get_mut::<LinearVelocity>(cube)
            .expect("a dynamic body")
            .0 = direction * 1e-3;
        app.update();
        let steps = app.world().resource::<Steps>();
        (steps.warm.clone(), steps.end.clone())
    };
    let (_, along_x) = step(Vec3::X);
    let (along_z, _) = step(Vec3::Z);
    let (along_x, along_z) = (
        along_x.expect("the solver stored"),
        along_z.expect("it ran"),
    );
    assert!(
        along_x.tangent.dot(Vec3::X).abs() > 0.999 && along_z.tangent.dot(Vec3::Z).abs() > 0.999,
        "fixture: the velocity sets the first tangent direction, {} then {}",
        along_x.tangent,
        along_z.tangent
    );

    let mass = app
        .world()
        .get::<ComputedMass>(cube)
        .expect("a body")
        .value();
    let substep = crate::sim_tick::SIM_STEP.timestep.as_secs_f32()
        / crate::sim_tick::SIM_STEP.substeps.get() as f32;
    let held: Vec3 = along_x.points.iter().map(|&(_, ended, _)| ended).sum();
    // DERIVED: static friction supplies the weight's along-slab part, m g_x per substep's length.
    assert!(
        held.length() > 0.5 * mass * gravity.x * substep,
        "fixture: friction holds the box, {held} N s"
    );
    for &(ids, ended, stored) in &along_x.points {
        assert!(
            stored.abs_diff_eq(ended, 1e-6 * ended.length()),
            "{ids:?}: the stored warm start {stored} is not the ended impulse {ended} in world space"
        );
    }

    let ids = |friction: &Friction| {
        let mut ids: Vec<_> = friction.points.iter().map(|&(ids, ..)| ids).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };
    assert_eq!(ids(&along_z), ids(&along_x), "fixture: the points persist");
    assert_eq!(
        ids(&along_x).len(),
        along_x.points.len(),
        "fixture: distinct ids"
    );
    for &(ids, started, _) in &along_z.points {
        let &(_, ended, _) = (along_x.points.iter())
            .find(|&&(previous, ..)| previous == ids)
            .expect("a persisting point");
        // The normal holds still to within the box's tilt; a turned impulse misses by its size.
        assert!(
            started.abs_diff_eq(ended, 1e-3 * ended.length()),
            "{ids:?}: the warm start {started} is not the impulse {ended} the point ended with"
        );
    }
}
