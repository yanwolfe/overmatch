//! What the terrain's solid ground (`avian_ext::solid_ground`, through the Avian fork's
//! `ContactSource`) holds for a body under the surface, game state only: the server's loose pieces
//! and hulls on the terrain. Each test's doc names its invariant, who relies on it and the mutant
//! that turns it red. The belt hook's reading of supplements is
//! `track::stop_contacts::tests::a_buried_stop_face_bears_its_supplements_with_the_grounds_grip`.

use avian3d::collision::collider::contact_query::{contact_manifolds, parry_contact_manifolds};
use avian3d::prelude::*;
use bevy::prelude::*;

use super::avian_child_pose_churn::physics_app;
use super::parry_manifold_witness::ground_of;
use crate::avian_ext::solid_ground::{SUPPLEMENT, contacts};
use crate::terrain_grid::{FIXTURE_FLOOR_M, HeightGrid, heightfield_collider};

/// Resolution: agreement between a reported point and the geometry, m: far over f32 rounding at
/// these sizes (about 1e-6 m, DERIVED: a few operations on coordinates of metres at 1.2e-7
/// relative) and far under every depth the fixtures use.
const AGREE_M: f32 = 1e-4;
/// Resolution: the gap between a body resting on the ground and the surface, m, either way: over
/// a resting contact's overlap (millimetres at these masses and the shipped step) and far under
/// every fixture body's half height.
const REST_M: f32 = 0.01;
/// Fixture: ground sample spacing, m: near a shipped map's 1.465 m.
const SPACING_M: f32 = 1.5;
/// Fixture: ground rise along x, m per metre: level and a slope of 4.6 degrees.
const RISES: [f32; 2] = [0.0, 0.08];
/// Fixture: a box 1.2 m by 0.4 m by 0.9 m, as half extents.
const HALF: Vec3 = Vec3::new(0.6, 0.2, 0.45);
/// Fixture: where the box stands in plan, m: off the grid lines and the cells' diagonals.
const PLAN: (f32, f32) = (0.31, -0.17);
/// Fixture: how far ahead the query reports points, m: Avian passes its contact tolerance plus
/// the speculative margin, centimetres at the shipped step.
const REACH_M: f32 = 0.05;
/// Fixture: how far the highest point of a buried body lies under the ground, m: past `REACH_M`,
/// so parry answers no triangle.
const BURIED_M: f32 = 0.5;
/// Fixture: the box's turns: level, yawed, on an edge, on a vertex.
fn turns() -> [Quat; 4] {
    [
        Quat::IDENTITY,
        Quat::from_rotation_y(0.37),
        Quat::from_rotation_y(1.1) * Quat::from_rotation_z(0.5),
        Quat::from_rotation_y(-0.6) * Quat::from_rotation_x(0.4) * Quat::from_rotation_z(0.5),
    ]
}

/// The box's corners in its own frame.
fn corners(half: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|v| {
        let sign = |bit: usize| if v >> bit & 1 == 1 { 1.0 } else { -1.0 };
        half * Vec3::new(sign(0), sign(1), sign(2))
    })
}

/// Ground rising `rise` m per metre along x.
fn sloped(rise: f32) -> HeightGrid {
    ground_of(SPACING_M, |_, x| rise * x)
}

/// The position that puts a body of `half` turned `turn`, at `plan`, with its highest corner
/// `under` m beneath the lowest ground under its corners.
fn buried(grid: &HeightGrid, half: Vec3, turn: Quat, under: f32, plan: (f32, f32)) -> Vec3 {
    let posed = corners(half).map(|corner| turn * corner);
    let ground = (posed.iter())
        .map(|p| grid.height_at(plan.0 + p.x, plan.1 + p.z))
        .fold(f32::MAX, f32::min);
    let top = posed.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    Vec3::new(plan.0, ground - under - top, plan.1)
}

/// [`buried`] at `PLAN`.
fn buried_at(grid: &HeightGrid, half: Vec3, turn: Quat, under: f32) -> Vec3 {
    buried(grid, half, turn, under, PLAN)
}

/// The source's manifolds of `first` against `second`.
fn sourced(
    first: (&Collider, Vec3, Quat),
    second: (&Collider, Vec3, Quat),
) -> Vec<ContactManifold> {
    let mut manifolds = Vec::new();
    assert!(
        contacts(
            first.0,
            first.1,
            first.2,
            second.0,
            second.1,
            second.2,
            REACH_M,
            &mut manifolds
        ),
        "the source answers every pair with a heightfield"
    );
    manifolds
}

/// Avian's own manifolds of `first` against `second`.
fn stock(first: (&Collider, Vec3, Quat), second: (&Collider, Vec3, Quat)) -> Vec<ContactManifold> {
    let mut manifolds = Vec::new();
    contact_manifolds(
        first.0,
        first.1,
        first.2,
        second.0,
        second.1,
        second.2,
        REACH_M,
        &mut manifolds,
    );
    manifolds
}

/// Whether a point is the source's own.
fn supplemented(point: &ContactPoint) -> bool {
    (point.feature_id1.0 | point.feature_id2.0) & SUPPLEMENT != 0
}

/// Every point of `manifolds` with its manifold's normal.
fn points(manifolds: &[ContactManifold]) -> impl Iterator<Item = (Vec3, &ContactPoint)> {
    (manifolds.iter()).flat_map(|m| m.points.iter().map(move |p| (m.normal, p)))
}

/// Pieces and hulls under the ground rely on this: a buried box is held at each of its corners
/// over a triangle by its depth under that triangle's plane, along the plane's upward normal, with
/// one point at every corner of its lower faces. Each point's two ends lie on the box's surface
/// and on the ground, one depth apart along the normal. Fails for a depth taken to a sample, a
/// normal taken from the body, an envelope corner dropped, or a corner lifted off its face.
#[test]
fn a_buried_box_is_held_at_its_depth_under_each_triangle_along_its_normal() {
    let body = Collider::cuboid(2.0 * HALF.x, 2.0 * HALF.y, 2.0 * HALF.z);
    for rise in RISES {
        let grid = sloped(rise);
        let field = heightfield_collider(&grid, FIXTURE_FLOOR_M);
        let up = Vec3::new(-rise, 1.0, 0.0).normalize();
        for turn in turns() {
            let at = buried_at(&grid, HALF, turn, BURIED_M);
            let manifolds = sourced((&field, Vec3::ZERO, Quat::IDENTITY), (&body, at, turn));
            let mut held = Vec::new();
            for (normal, point) in points(&manifolds) {
                assert!(supplemented(point), "parry answers nothing this deep");
                assert!((normal - up).length() < AGREE_M, "{normal} is not {up}");
                // The point is midway between the two ends, the field's end first.
                let ground = point.point + normal * (0.5 * point.penetration);
                let corner = point.point - normal * (0.5 * point.penetration);
                let off_ground = ground.y - grid.height_at(ground.x, ground.z);
                assert!(off_ground.abs() < AGREE_M, "{ground} is off the ground");
                let local = turn.inverse() * (corner - at);
                assert!(
                    (local.abs() - HALF).max_element().abs() < AGREE_M,
                    "{corner} is off the box's surface"
                );
                held.push(corner);
            }
            for (v, corner) in corners(HALF).into_iter().enumerate() {
                let sign = |bit: usize| if v >> bit & 1 == 1 { 1.0 } else { -1.0 };
                let lower = [Vec3::X, Vec3::Y, Vec3::Z]
                    .into_iter()
                    .enumerate()
                    .any(|(axis, normal)| (turn * (sign(axis) * normal)).y < 0.0);
                let corner = at + turn * corner;
                assert!(
                    !lower || held.iter().any(|h| h.distance(corner) < AGREE_M),
                    "rise {rise}, turn {turn}: the lower corner {corner} holds no point"
                );
            }
        }
    }
}

/// Every reader of a pair in either order relies on this: the field named second gives the same
/// points, its normal reversed and each point's two feature ids exchanged; a scaled box and the
/// hull of its corners give the same points as the box; and the answer follows the field's pose.
/// Fails for a normal or an anchor taken in the wrong body's frame, an id that depends on the
/// order, or a law that reads the shape's kind. The pose is compared for the box on a vertex
/// alone: a face vertical in the field's frame is a lower face or not as the pose rounds
/// (`solid_ground`'s module doc).
#[test]
fn the_answer_follows_pair_order_pose_scale_and_hull() {
    let body = Collider::cuboid(2.0 * HALF.x, 2.0 * HALF.y, 2.0 * HALF.z);
    let mut scaled = Collider::cuboid(1.0, 1.0, 1.0);
    scaled.set_scale(2.0 * HALF, 1);
    let hull = Collider::convex_hull(&corners(HALF)).expect("the fixture is a solid");
    // Fixture: a field posed off the origin and turned.
    let (offset, yaw) = (Vec3::new(40.0, -3.0, 25.0), Quat::from_rotation_y(0.6));
    let same = |a: &[ContactManifold], b: &[ContactManifold], flip: f32, swap: bool, what: &str| {
        let (a, b): (Vec<_>, Vec<_>) = (points(a).collect(), points(b).collect());
        assert_eq!(a.len(), b.len(), "{what}");
        for ((na, pa), (nb, pb)) in a.into_iter().zip(b) {
            assert!((na - flip * nb).length() < AGREE_M);
            assert!(pa.point.distance(pb.point) < AGREE_M);
            assert!((pa.penetration - pb.penetration).abs() < AGREE_M);
            let ids = |p: &ContactPoint| (p.feature_id1, p.feature_id2);
            let (i, j) = ids(pb);
            assert_eq!(ids(pa), if swap { (j, i) } else { (i, j) });
        }
    };
    for rise in RISES {
        let field = heightfield_collider(&sloped(rise), FIXTURE_FLOOR_M);
        for turn in turns() {
            let at = buried_at(&sloped(rise), HALF, turn, BURIED_M);
            let ground = (&field, Vec3::ZERO, Quat::IDENTITY);
            let answer = sourced(ground, (&body, at, turn));
            assert!(!answer.is_empty(), "fixture: the box is under the ground");
            let what = format!("rise {rise}, turn {turn}");
            same(
                &sourced((&body, at, turn), ground),
                &answer,
                -1.0,
                true,
                &what,
            );
            same(
                &sourced(ground, (&scaled, at, turn)),
                &answer,
                1.0,
                false,
                &what,
            );
            if turn == turns()[3] {
                let posed = sourced(
                    (&field, offset, yaw),
                    (&body, offset + yaw * at, yaw * turn),
                );
                let moved: Vec<_> = (answer.iter())
                    .map(|m| {
                        let mut m = m.clone();
                        m.normal = yaw * m.normal;
                        (m.points.iter_mut()).for_each(|p| p.point = offset + yaw * p.point);
                        m
                    })
                    .collect();
                same(&posed, &moved, 1.0, false, &format!("posed, {what}"));
            }
            // The hull's ids are its own features; compare the points as sets.
            let key = |p: &(Vec3, &ContactPoint)| (p.1.point.x, p.1.point.z);
            let mut cuboid: Vec<_> = points(&answer).collect();
            let of_hull = sourced(ground, (&hull, at, turn));
            let mut polyhedron: Vec<_> = points(&of_hull).collect();
            assert_eq!(cuboid.len(), polyhedron.len(), "turn {turn}");
            cuboid.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap());
            polyhedron.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap());
            for ((na, pa), (nb, pb)) in cuboid.into_iter().zip(polyhedron) {
                assert!((na - nb).length() < AGREE_M);
                assert!(pa.point.distance(pb.point) < AGREE_M);
                assert!((pa.penetration - pb.penetration).abs() < AGREE_M);
            }
        }
    }
}

/// Every body on the ground relies on this: a body over the surface, touching it, or resting on
/// it a millimetre deep gets Avian's own manifolds bit for bit, in either pair order. Fails for a
/// supplement given without burial, a conversion that differs from Avian's, or a hook that
/// rewrites parry's surface contacts.
#[test]
fn a_body_on_or_over_the_ground_gets_avians_own_answer() {
    let body = Collider::cuboid(2.0 * HALF.x, 2.0 * HALF.y, 2.0 * HALF.z);
    let mut answered = false;
    for rise in RISES {
        let grid = sloped(rise);
        let field = heightfield_collider(&grid, FIXTURE_FLOOR_M);
        let ground = (&field, Vec3::ZERO, Quat::IDENTITY);
        // Fixture: the lowest corner's height over the ground under the box, m: touching, inside
        // the reach, and, level on level ground, a resting overlap.
        let level = rise == 0.0;
        for (turn, clearance) in turns().into_iter().flat_map(|turn| {
            let rests = level && turn.mul_vec3(Vec3::Y).y == 1.0;
            [0.0, 0.01, 0.04]
                .into_iter()
                .chain(rests.then_some(-0.002))
                .map(move |clearance| (turn, clearance))
        }) {
            let lowest = corners(HALF).map(|c| turn * c);
            let highest_ground = (lowest.iter())
                .map(|p| grid.height_at(PLAN.0 + p.x, PLAN.1 + p.z))
                .fold(f32::MIN, f32::max);
            let bottom = lowest.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let at = Vec3::new(PLAN.0, highest_ground + clearance - bottom, PLAN.1);
            let answer = sourced(ground, (&body, at, turn));
            assert_eq!(answer, stock(ground, (&body, at, turn)));
            assert_eq!(
                sourced((&body, at, turn), ground),
                stock((&body, at, turn), ground)
            );
            answered |= !answer.is_empty();
        }
    }
    assert!(answered, "fixture: some pose is within the reach");
}

/// Pieces lying across the surface rely on this: where parry answers some triangles under a body
/// and drops others it is buried under, parry's manifolds come first, unchanged, and only the
/// triangles parry left without a point are supplemented. Fails for a supplement on an answered
/// triangle (two answers for one triangle) or a supplement placed before parry's.
#[test]
fn only_a_triangle_parry_leaves_unanswered_is_supplemented() {
    // Fixture: a 3 m beam on level ground, one end over the surface, the other well under it.
    let half = Vec3::new(1.5, 0.1, 0.2);
    let turn = Quat::from_rotation_y(0.2) * Quat::from_rotation_z(0.25);
    let body = Collider::cuboid(2.0 * half.x, 2.0 * half.y, 2.0 * half.z);
    let field = heightfield_collider(&sloped(0.0), FIXTURE_FLOOR_M);
    let ground = (&field, Vec3::ZERO, Quat::IDENTITY);
    let at = Vec3::new(PLAN.0, 0.0, PLAN.1);
    let mut raw = Vec::new();
    parry_contact_manifolds(
        &field,
        Vec3::ZERO,
        Quat::IDENTITY,
        &body,
        at,
        turn,
        REACH_M,
        &mut raw,
    )
    .expect("parry answers a heightfield against a cuboid");
    let answered: Vec<u32> = (raw.iter())
        .filter(|m| !m.points.is_empty())
        .map(|m| m.subshape1)
        .collect();
    let parrys = stock(ground, (&body, at, turn));
    let answer = sourced(ground, (&body, at, turn));
    assert!(!parrys.is_empty(), "fixture: parry answers the shallow end");
    assert_eq!(answer[..parrys.len()], parrys[..]);
    let supplements = &answer[parrys.len()..];
    assert!(!supplements.is_empty(), "fixture: the deep end is buried");
    for (_, point) in points(supplements) {
        assert!(supplemented(point));
        let triangle = point.feature_id1.0 & (SUPPLEMENT - 1);
        assert!(
            !answered.contains(&triangle),
            "triangle {triangle} has parry's answer and a supplement"
        );
    }
}

/// The shipped contact composition (`avian_ext::plugin`) under gravity, stepping the shipped
/// step, with the field of `grid` at the origin.
fn on_ground(grid: &HeightGrid) -> (App, Entity) {
    let mut app = physics_app();
    crate::headless_test::start_fixed_clock(&mut app);
    app.insert_resource(Gravity(Vec3::NEG_Y * crate::physical_laws::gravity_mps2()));
    let field = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            heightfield_collider(grid, FIXTURE_FLOOR_M),
        ))
        .id();
    (app, field)
}

/// A dynamic box of `half` at `at`, turned `turn`.
fn box_at(app: &mut App, half: Vec3, at: Vec3, turn: Quat) -> Entity {
    app.world_mut()
        .spawn((
            RigidBody::Dynamic,
            Collider::cuboid(2.0 * half.x, 2.0 * half.y, 2.0 * half.z),
            Position(at),
            Rotation(turn),
            Transform::from_translation(at).with_rotation(turn),
        ))
        .id()
}

/// The least height over the ground under it of each of the box's corners and face centres, m:
/// negative under it. The face centres find a fold of the ground under a face.
fn clearance(app: &App, grid: &HeightGrid, body: Entity, half: Vec3) -> f32 {
    let (at, turn) = (
        app.world().get::<Position>(body).unwrap().0,
        app.world().get::<Rotation>(body).unwrap().0,
    );
    let faces = [Vec3::X, Vec3::Y, Vec3::Z]
        .into_iter()
        .flat_map(|axis| [axis, -axis]);
    (corners(half)
        .into_iter()
        .chain(faces.map(|axis| axis * half)))
    .map(|sample| at + turn * sample)
    .map(|p| p.y - grid.height_at(p.x, p.z))
    .fold(f32::MAX, f32::min)
}

fn touching(app: &App, field: Entity, body: Entity) -> bool {
    (app.world().resource::<ContactGraph>().get(field, body))
        .is_some_and(|(edge, _)| edge.is_touching())
}

/// Runs `seconds` of steps, then asserts the box rests on the ground under it.
fn comes_out_and_rests(
    app: &mut App,
    grid: &HeightGrid,
    (field, body): (Entity, Entity),
    half: Vec3,
) {
    for _ in 0..crate::sim_tick::seconds(3) {
        app.update();
    }
    let gap = clearance(app, grid, body, half);
    assert!(
        gap.abs() <= REST_M,
        "the body ends {gap} m from the surface, not resting on it"
    );
    assert!(
        touching(app, field, body),
        "a resting body touches the ground"
    );
}

/// Base chunks born in the slope and pieces pressed wholly under rely on this: a body under the
/// terrain's lowest sample is paired with the field in its first step and comes out to rest on
/// the surface. Fails for a field whose bounds end at its lowest sample (no pair), or a source
/// that answers only parry's triangles.
#[test]
fn a_body_under_the_lowest_sample_is_paired_and_comes_out_to_rest() {
    let grid = sloped(0.0);
    let (mut app, field) = on_ground(&grid);
    let at = buried_at(&grid, HALF, Quat::IDENTITY, 1.3);
    let body = box_at(&mut app, HALF, at, Quat::IDENTITY);
    // The first update spawns, the next steps.
    for _ in 0..2 {
        app.update();
    }
    let top = app.world().get::<Position>(body).unwrap().0.y + HALF.y;
    assert!(
        touching(&app, field, body) && top < 0.0,
        "a body under the lowest sample is paired and touching (top at {top} m)"
    );
    comes_out_and_rests(&mut app, &grid, (field, body), HALF);
}

/// Pieces buried across the terrain's folds rely on this: under a ridge and under a valley, where
/// neighbouring triangles' planes differ, a buried box comes out to rest on the surface. Fails for
/// a depth or a normal taken across the fold, or a fold's shared corner answered once for two
/// planes.
#[test]
fn a_body_buried_under_a_ridge_or_a_valley_comes_out() {
    // Fixture: facets rising 0.25 m per metre (14 degrees) from valleys at x = +-3 m to ridges at
    // x = 0 and +-6 m.
    let grid = ground_of(SPACING_M, |column, _| {
        let from_valley = (column + 2) % 4;
        -0.25 * SPACING_M * (from_valley as f32 - 2.0).abs()
    });
    for (x, turn) in [(0.0, Quat::IDENTITY), (3.0, Quat::from_rotation_y(0.3))] {
        let (mut app, field) = on_ground(&grid);
        let at = buried(&grid, HALF, turn, BURIED_M, (x, PLAN.1));
        let body = box_at(&mut app, HALF, at, turn);
        app.update();
        assert!(
            clearance(&app, &grid, body, HALF) < -BURIED_M,
            "fixture: the box starts buried"
        );
        comes_out_and_rests(&mut app, &grid, (field, body), HALF);
    }
}

/// Long timbers buried under the ground rely on this: a beam over many triangles is answered
/// along its whole length and comes out level. Fails for a beam held at one triangle only (it
/// pivots out), or the shared corners of level triangles answered twice.
#[test]
fn a_beam_over_many_triangles_comes_out_level() {
    // Fixture: a 6 m beam, 0.2 m by 0.3 m, across four cells.
    let half = Vec3::new(3.0, 0.1, 0.15);
    let grid = sloped(0.0);
    let (mut app, field) = on_ground(&grid);
    let turn = Quat::from_rotation_y(0.3);
    let body = box_at(&mut app, half, buried_at(&grid, half, turn, BURIED_M), turn);
    comes_out_and_rests(&mut app, &grid, (field, body), half);
    let along = app.world().get::<Rotation>(body).unwrap().0 * Vec3::X;
    // DERIVED: a beam with one end lifted by its own thickness leans this far.
    let one_end = 2.0 * half.y / (2.0 * half.x);
    assert!(
        along.y.abs() < one_end,
        "the beam leans {} rad: it came out one end first",
        along.y.asin()
    );
}

/// The contact solver's warm start relies on this: a supplemented point's identity is its own
/// from step to step, so it starts each step with the impulse it ended the last with, a new one
/// starts cold, and no two supplemented points of a pair share an identity. Fails for ids that
/// collide (one corner takes another's impulse) or that change while the corner stays. Parry's
/// own points carry a triangle's local features, which repeat across a pair's manifolds; the
/// matcher's nearest-anchor ranking serves them (`contact_match`).
#[test]
fn a_supplemented_point_keeps_its_own_warm_start() {
    type Ids = (u32, u32);
    #[derive(Resource, Default)]
    struct Seen {
        pair: Option<(Entity, Entity)>,
        /// Each step's points as matched before the solve: ids and warm-start impulse.
        matched: Vec<Vec<(Ids, f32)>>,
    }
    fn record(graph: Res<ContactGraph>, mut seen: ResMut<Seen>) {
        let (field, body) = seen.pair.expect("fixture: the pair is named");
        let points = (graph.get(field, body))
            .map(|(_, pair)| {
                (pair.manifolds.iter().flat_map(|m| &m.points))
                    .map(|p| {
                        (
                            (p.feature_id1.0, p.feature_id2.0),
                            p.warm_start_normal_impulse,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        seen.matched.push(points);
    }
    // Fixture: a 0.6 m box inside one cell, its top a metre under level ground.
    let half = Vec3::new(0.3, 0.2, 0.25);
    let grid = sloped(0.0);
    let (mut app, field) = on_ground(&grid);
    app.init_resource::<Seen>().add_systems(
        PhysicsSchedule,
        record
            .after(PhysicsStepSystems::NarrowPhase)
            .before(PhysicsStepSystems::Solver),
    );
    let body = box_at(
        &mut app,
        half,
        buried_at(&grid, half, Quat::IDENTITY, 1.0),
        Quat::IDENTITY,
    );
    app.world_mut().resource_mut::<Seen>().pair = Some((field, body));
    let mut stored: Vec<(Ids, f32)> = Vec::new();
    let mut carried = false;
    for _ in 0..crate::sim_tick::seconds(1) {
        let steps = app.world().resource::<Seen>().matched.len();
        app.update();
        let seen = app.world().resource::<Seen>();
        if seen.matched.len() == steps {
            continue; // An update that ran no physics step.
        }
        let matched = seen.matched.last().expect("a step's record");
        for (k, (ids, warm)) in matched.iter().enumerate() {
            if ids.0 & SUPPLEMENT == 0 {
                continue; // Parry's point.
            }
            assert!(
                matched[..k].iter().all(|(other, _)| other != ids),
                "two points share the ids {ids:?}"
            );
            let before = (stored.iter()).find(|(old, _)| old == ids).map(|(_, w)| *w);
            assert_eq!(*warm, before.unwrap_or(0.0), "point {ids:?}");
            carried |= before.is_some_and(|w| w > 0.0);
        }
        stored = (app.world().resource::<ContactGraph>().get(field, body))
            .map(|(_, pair)| {
                (pair.manifolds.iter().flat_map(|m| &m.points))
                    .map(|p| {
                        (
                            (p.feature_id1.0, p.feature_id2.0),
                            p.warm_start_normal_impulse,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
    }
    assert!(
        carried,
        "fixture: a supplement carried an impulse into a step"
    );
}

/// Pieces asleep under the ground (a chunk frozen where it was born) rely on this: a buried body
/// put to sleep is pushed out once woken, and sleeps again resting on the surface. Fails for a
/// woken pair that keeps the manifolds it slept with, or supplements that never let a body rest.
#[test]
fn a_buried_sleeper_comes_out_when_woken_and_sleeps_again() {
    let grid = sloped(0.0);
    let (mut app, field) = on_ground(&grid);
    let body = box_at(
        &mut app,
        HALF,
        buried_at(&grid, HALF, Quat::IDENTITY, BURIED_M),
        Quat::IDENTITY,
    );
    app.update();
    app.update();
    app.world_mut().entity_mut(body).insert(Sleeping);
    let slept = app.world().get::<Position>(body).unwrap().0;
    for _ in 0..crate::sim_tick::seconds(1) {
        app.update();
    }
    assert!(
        app.world().get::<Sleeping>(body).is_some()
            && app.world().get::<Position>(body).unwrap().0 == slept
            && clearance(&app, &grid, body, HALF) < 0.0,
        "fixture: the sleeper stays asleep under the ground"
    );
    app.world_mut().entity_mut(body).remove::<Sleeping>();
    comes_out_and_rests(&mut app, &grid, (field, body), HALF);
    for _ in 0..crate::sim_tick::seconds(10) {
        if app.world().get::<Sleeping>(body).is_some() {
            return;
        }
        app.update();
    }
    panic!("the body never slept again on the surface");
}

/// Every body resting on the terrain relies on this: its support is the surface's alone, no
/// supplement among its points, and the contact's normal force carries its weight's share across
/// the slope. Fails for a supplement given to a body parry already holds, which would bear its
/// weight twice.
#[test]
fn a_resting_box_bears_its_weight_on_the_surface_alone() {
    for rise in RISES {
        let grid = sloped(rise);
        let (mut app, field) = on_ground(&grid);
        let up = Vec3::new(-rise, 1.0, 0.0).normalize();
        let on = Vec3::new(PLAN.0, grid.height_at(PLAN.0, PLAN.1), PLAN.1);
        let turn = Quat::from_rotation_arc(Vec3::Y, up);
        let body = box_at(&mut app, HALF, on + up * HALF.y, turn);
        app.world_mut().entity_mut(body).insert(SleepingDisabled);
        for _ in 0..crate::sim_tick::seconds(2) {
            app.update();
        }
        // The solver's accumulated impulse at a substep's end (`warm_start_normal_impulse`) is the
        // substep's: `normal_impulse` sums it over every pass, the relaxing ones included.
        let substep = app
            .world()
            .resource::<Time<Fixed>>()
            .timestep()
            .as_secs_f32()
            / app.world().resource::<SubstepCount>().0 as f32;
        let weight = app.world().get::<ComputedMass>(body).unwrap().value()
            * crate::physical_laws::gravity_mps2();
        let mut borne = 0.0;
        let ticks = crate::sim_tick::seconds(1);
        for _ in 0..ticks {
            app.update();
            let (_, pair) = (app.world().resource::<ContactGraph>().get(field, body))
                .expect("a resting box keeps its ground pair");
            assert!(
                points(&pair.manifolds).all(|(_, p)| !supplemented(p)),
                "rise {rise}: a resting box got a supplement"
            );
            borne += points(&pair.manifolds)
                .map(|(_, p)| p.warm_start_normal_impulse)
                .sum::<f32>()
                / substep;
        }
        let (borne, share) = (borne / ticks as f32, weight * up.y);
        // Resolution: a second's mean, far over the step-to-step ripple of a resting contact.
        assert!(
            (borne - share).abs() < 1e-2 * share,
            "rise {rise}: the ground bears {borne} N of the weight's {share} N across it"
        );
    }
}

/// Pieces under a tank's belt rely on this: a box pressed wholly under the surface keeps its
/// terrain contact every step on the way down, and returns to the surface once released
/// (continuity, not containment: a load past what the contact bears sinks the box). Fails for a
/// contact that lets go once the body's centre is through the surface.
#[test]
fn a_pressed_body_keeps_its_ground_and_returns_when_released() {
    // Fixture: a load of forty thousand times the box's weight, past what the shipped contact
    // bears at a resting depth (twenty thousand rests 8 cm deep, MEASURED), so the box sinks; a
    // belt's press on a light board is of this order (a 1.7 kg board under a metre of belt is
    // 24000 weights, DERIVED from 411 kN/m MEASURED in `lost-pieces-32x6-2026-12-01.md`).
    const LOAD_WEIGHTS: f32 = 4e4;
    let grid = sloped(0.0);
    let (mut app, field) = on_ground(&grid);
    let body = box_at(
        &mut app,
        HALF,
        buried_at(&grid, HALF, Quat::IDENTITY, -2.0 * HALF.y),
        Quat::IDENTITY,
    );
    app.update();
    let weight = app.world().get::<ComputedMass>(body).unwrap().value()
        * crate::physical_laws::gravity_mps2();
    app.world_mut()
        .entity_mut(body)
        .insert(ConstantForce(Vec3::NEG_Y * LOAD_WEIGHTS * weight));
    let mut under = false;
    for _ in 0..crate::sim_tick::seconds(1) {
        app.update();
        assert!(
            touching(&app, field, body),
            "the pressed box lost its ground"
        );
        under = clearance(&app, &grid, body, HALF) < -2.0 * HALF.y;
        if under {
            break;
        }
    }
    assert!(under, "fixture: the load presses the box wholly under");
    app.world_mut().entity_mut(body).remove::<ConstantForce>();
    comes_out_and_rests(&mut app, &grid, (field, body), HALF);
}
