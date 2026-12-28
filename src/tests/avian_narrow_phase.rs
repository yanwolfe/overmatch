//! Guards for the game's required-state gate (`avian_ext::required_state`) and Avian's bounds test
//! (`vendor/avian3d-0.8.0-overmatch`, `OVERMATCH_PATCH.md`). Game state only: the server's contacts
//! between bodies. The gate refuses incomplete posed participants while preserving unposed and
//! disabled states; the bounds test before the query reaches as far as the query.

use avian3d::collision::collider::EnlargedAabb;
use avian3d::prelude::*;
use bevy::prelude::*;

use super::avian_child_pose_churn::{physics_app, tolerance};

/// Fixture: separated spheres with overlapping AABBs, at a scale whose gap exceeds the configured
/// contact tolerance. Sensors keep contact tests independent of solver response. One fixed step per
/// update, at whatever the fixed timestep is. Returns the app, the static sphere, the dynamic sphere
/// and their radius (m).
fn stationary_pair() -> (App, Entity, Entity, f32) {
    let mut app = physics_app();
    crate::headless_test::start_fixed_clock(&mut app);
    app.insert_resource(Gravity::ZERO);
    let tolerance = app
        .world()
        .resource::<NarrowPhaseConfig>()
        .contact_tolerance
        * app.world().resource::<PhysicsLengthUnit>().0;
    // DERIVED: sqrt(2) * 1.5r - 2r > tolerance for r = 1 + 10t.
    let radius = 1.0 + 10.0 * tolerance;
    let fixed = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Transform::IDENTITY,
            Collider::sphere(radius),
        ))
        .id();
    let moving = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Sensor,
            Transform::from_xyz(1.5 * radius, 1.5 * radius, 0.0),
            Collider::sphere(radius),
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }
    (app, fixed, moving, radius)
}

fn step_without<T: Component>() {
    let (mut app, fixed, _, _) = stationary_pair();
    app.world_mut().entity_mut(fixed).remove::<T>();
    app.update();
}

/// Contact users rely on admission refusing a posed enabled collider without a component the
/// narrow phase reads, before the narrow phase can skip the pair and leave its previous update in
/// place. One witness per component: a gate that forgets one lets that loss through unseen.
#[test]
#[should_panic(
    expected = "a posed enabled collider retains CollisionLayers, ColliderAabb and EnlargedAabb"
)]
fn a_pair_whose_collider_lost_its_layers_is_refused() {
    step_without::<CollisionLayers>();
}

#[test]
#[should_panic(
    expected = "a posed enabled collider retains CollisionLayers, ColliderAabb and EnlargedAabb"
)]
fn a_pair_whose_collider_lost_its_bounds_is_refused() {
    step_without::<ColliderAabb>();
}

#[test]
#[should_panic(
    expected = "a posed enabled collider retains CollisionLayers, ColliderAabb and EnlargedAabb"
)]
fn a_pair_whose_collider_lost_its_enlarged_bounds_is_refused() {
    step_without::<EnlargedAabb>();
}

/// The client's replication may lift a body's pose for a frame (`crate::tests::avian_body_query_gap`),
/// and the narrow phase skips its pairs for that frame. A mutant that refuses every pair it cannot
/// read stops the client there.
#[test]
fn a_pair_whose_collider_lost_its_pose_is_skipped() {
    let (mut app, fixed, moving, _) = stationary_pair();
    let pose = *app.world().get::<Position>(fixed).unwrap();
    app.world_mut().entity_mut(fixed).remove::<Position>();
    app.update();
    app.world_mut().entity_mut(fixed).insert(pose);
    app.update();
    assert!(
        app.world()
            .resource::<ContactGraph>()
            .get(fixed, moving)
            .is_some()
    );
}

/// Contact users rely on admission refusing a posed enabled body without its required velocity
/// before the narrow phase can read it as absent.
#[test]
#[should_panic(expected = "a posed enabled body retains LinearVelocity")]
fn a_pair_whose_body_lost_its_velocity_is_refused() {
    let (mut app, _, moving, _) = stationary_pair();
    app.world_mut()
        .entity_mut(moving)
        .remove::<LinearVelocity>();
    app.update();
}

/// A disabled body's pairs generate no constraints, and the narrow phase reads the body as absent
/// (as it does a client body whose pose replication lifted: `crate::tests::avian_body_query_gap`).
/// A mutant that refuses every body it cannot fetch stops there.
#[test]
fn a_pair_whose_body_is_disabled_reads_it_as_absent() {
    let (mut app, fixed, _, radius) = stationary_pair();
    let disabled = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            RigidBodyDisabled,
            Transform::from_xyz(-1.5 * radius, 0.0, 0.0),
            Collider::sphere(radius),
        ))
        .id();
    app.update();
    let (_, pair) = app
        .world()
        .resource::<ContactGraph>()
        .get(fixed, disabled)
        .expect("the broad phase pairs a disabled body's collider");
    assert!(pair.is_touching() && !pair.generates_constraints());
}

/// Fixture: unit spheres, each a child of its body, whose gap is past both bounds' tolerance; the
/// body on side `lender` lends its child a margin half a tolerance short of the gap, so the contact
/// sits at the edge of the query's reach. Asserts the pair touches.
fn a_contact_at_the_edge_of_a_lent_margin_is_found(lender: usize) {
    let mut app = physics_app();
    crate::headless_test::start_fixed_clock(&mut app);
    app.insert_resource(Gravity::ZERO);
    let tolerance = tolerance(&app);
    let gap = 3.5 * tolerance;
    let margin = gap - 0.5 * tolerance;
    let sides = [(RigidBody::Static, 0.0), (RigidBody::Dynamic, 2.0 + gap)].map(|(kind, x)| {
        let body = app
            .world_mut()
            .spawn((kind, Transform::from_xyz(x, 0.0, 0.0)))
            .id();
        let child = app
            .world_mut()
            .spawn((
                ChildOf(body),
                Transform::IDENTITY,
                Collider::sphere(1.0),
                Sensor,
            ))
            .id();
        (body, child)
    });
    app.world_mut()
        .entity_mut(sides[lender].0)
        .insert(CollisionMargin(margin));
    for _ in 0..3 {
        app.update();
    }
    let [fixed, child] = sides.map(|(_, child)| child);
    let bounds = |entity| *app.world().get::<ColliderAabb>(entity).unwrap();
    assert!(
        !bounds(fixed).intersects(&bounds(child)),
        "fixture: the stored bounds are apart"
    );
    let graph = app.world().resource::<ContactGraph>();
    assert!(graph.get(fixed, child).unwrap().1.is_touching());
}

/// Every contact relies on the bounds test before the geometry query reaching as far as the query
/// does. The two part where the reach holds what no collider's bounds do: here a margin a body
/// lends its child collider. A test that reaches less than the query, by the stored bounds alone
/// or by any shortfall past the half tolerance the fixture leaves, drops this contact.
#[test]
fn a_contact_inside_a_margin_the_static_body_lends_is_found_past_the_bounds() {
    a_contact_at_the_edge_of_a_lent_margin_is_found(0);
}

/// The same with the margin lent from the pair's other side.
#[test]
fn a_contact_inside_a_margin_the_dynamic_body_lends_is_found_past_the_bounds() {
    a_contact_at_the_edge_of_a_lent_margin_is_found(1);
}

/// Every speculative contact relies on the bounds test before the geometry query reaching as far
/// as the query does, its speculative term included: with no margins, a body moving across the
/// gap asks for a speculative distance that its bounds, swept along its own travel, do not cover.
/// A test that grows the bounds by the margins alone drops this contact.
/// Fixture: unit spheres, touching, then parted along x by 3.5 tolerances while the dynamic one
/// moves along z ten tolerances a step.
#[test]
fn a_contact_inside_the_speculative_distance_is_found_past_the_bounds() {
    let mut app = physics_app();
    crate::headless_test::start_fixed_clock(&mut app);
    app.insert_resource(Gravity::ZERO);
    let fixed = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Transform::IDENTITY,
            Collider::sphere(1.0),
        ))
        .id();
    let moving = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Sensor,
            SpeculativeCcd::default(),
            Transform::from_xyz(2.0, 0.0, 0.0),
            Collider::sphere(1.0),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let tolerance = tolerance(&app);
    let step = app
        .world()
        .resource::<Time<Fixed>>()
        .timestep()
        .as_secs_f32();
    app.world_mut().get_mut::<Position>(moving).unwrap().0.x += 3.5 * tolerance;
    app.world_mut().get_mut::<LinearVelocity>(moving).unwrap().0 =
        Vec3::Z * 10.0 * tolerance / step;
    app.update();
    let bounds = |entity| *app.world().get::<ColliderAabb>(entity).unwrap();
    assert!(
        !bounds(fixed).intersects(&bounds(moving)),
        "fixture: the stored bounds are apart"
    );
    let (_, pair) = (app.world().resource::<ContactGraph>())
        .get(fixed, moving)
        .expect("fixture: the enlarged bounds hold the pair");
    assert!(pair.is_touching() && !pair.manifolds.is_empty());
}

/// The solver and every contact reader rely on a pair the bounds test skips ending the step as
/// the query's miss leaves it: no manifold, not touching. A skip that leaves the pair as it was
/// keeps last step's contact on shapes that have parted.
/// Fixture: touching spheres, then one moved out past the reach yet inside its enlarged bounds,
/// so the pair lives on.
#[test]
fn a_pair_the_bounds_test_skips_holds_no_contact() {
    let (mut app, fixed, moving, radius) = stationary_pair();
    app.world_mut().get_mut::<Position>(moving).unwrap().0 = Vec3::X * 2.0 * radius;
    app.update();
    let touching = |app: &App| {
        let (_, pair) = app
            .world()
            .resource::<ContactGraph>()
            .get(fixed, moving)
            .expect("fixture: the enlarged bounds hold the pair");
        (pair.is_touching(), pair.manifolds.len())
    };
    assert_eq!(touching(&app), (true, 1), "fixture: the spheres touch");
    let gap = 3.5 * tolerance(&app);
    app.world_mut().get_mut::<Position>(moving).unwrap().0.x += gap;
    app.update();
    let bounds = |entity| *app.world().get::<ColliderAabb>(entity).unwrap();
    assert!(
        !bounds(fixed).intersects(&bounds(moving)),
        "fixture: the stored bounds are apart"
    );
    assert_eq!(touching(&app), (false, 0));
}
