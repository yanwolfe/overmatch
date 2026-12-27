//! What the terrain's solid ground (`avian_ext::solid_ground`, through the Avian fork's
//! `ContactSource`) holds for a body under the surface, game state only: the server's loose pieces
//! and hulls on the terrain. The belt hook's reading of supplements is
//! `track::contact::stop_contacts::tests::a_buried_stop_face_bears_its_supplements_with_the_grounds_grip`.

use avian3d::collision::collider::contact_query::{contact_manifolds, parry_contact_manifolds};
use avian3d::prelude::*;
use bevy::prelude::*;

use super::avian_child_pose_churn::physics_app;
use super::parry_manifold_witness::ground_of;
use crate::avian_ext::solid_ground::{SUPPLEMENT, contacts};
use crate::terrain_grid::{FIXTURE_FLOOR_M, HeightGrid, heightfield_collider};

/// Resolution: agreement between a reported point and the geometry, m: far over f32 rounding at
/// these sizes (about 1e-6 m, DERIVED: a few operations on coordinates of metres at 1.2e-7
/// relative) and far under every depth the fixtures use. Also the separation floor under which
/// two points of one triangle count as one corner given twice ([`distinct`]).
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
/// Fixture: a box wider than a cell both ways, 2.6 m by 0.4 m by 2.2 m, as half extents: one
/// triangle holds several grid nodes under one face, and one edge crosses two of a triangle's
/// edges.
const WIDE: Vec3 = Vec3::new(1.3, 0.2, 1.1);
/// Fixture: where the box stands in plan, m: off the grid lines and the cells' diagonals.
const PLAN: (f32, f32) = (0.31, -0.17);
/// Fixture: how far ahead the query reports points, m: Avian passes its contact tolerance plus
/// the speculative margin, centimetres at the shipped step.
const REACH_M: f32 = 0.05;
/// Fixture: how far the highest point of a buried body lies under the ground, m: past `REACH_M`,
/// so parry answers no triangle.
const BURIED_M: f32 = 0.5;
/// Fixture: the box's turns: level, yawed, on an edge, on a vertex. On a vertex, the box's +z face
/// is lower and its two long edges (the law's edges 2 and 3) cross one triangle through T's edges
/// k + 1 and k: test 1's only witness of a crossing id that leaves its hull edge unscaled (`e + k`
/// makes the two one; MEASURED, by flipping it, for both boxes and both rises).
fn turns() -> [Quat; 4] {
    [
        Quat::IDENTITY,
        Quat::from_rotation_y(0.37),
        Quat::from_rotation_y(1.1) * Quat::from_rotation_z(0.5),
        Quat::from_rotation_y(-0.6) * Quat::from_rotation_x(0.4) * Quat::from_rotation_z(0.5),
    ]
}

/// The side of axis `axis` corner `v` of a box lies on: bit `axis` of `v` set is positive.
fn sign(v: usize, axis: usize) -> f32 {
    if v >> axis & 1 == 1 { 1.0 } else { -1.0 }
}

/// The box's corners in its own frame, corner `v` on the sides [`sign`] gives.
fn corners(half: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|v| half * Vec3::new(sign(v, 0), sign(v, 1), sign(v, 2)))
}

fn cuboid(half: Vec3) -> Collider {
    Collider::cuboid(2.0 * half.x, 2.0 * half.y, 2.0 * half.z)
}

/// Ground rising `rise` m per metre along x.
fn sloped(rise: f32) -> HeightGrid {
    ground_of(SPACING_M, |_, x| rise * x)
}

/// Fixture: facets rising 0.25 m per metre (14 degrees) from valleys at x = +-3 m to ridges at
/// x = 0 and +-6 m, its folds along grid lines.
fn creased() -> HeightGrid {
    ground_of(SPACING_M, |column, _| {
        let from_valley = (column + 2) % 4;
        -0.25 * SPACING_M * (from_valley as f32 - 2.0).abs()
    })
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

/// A collider at the origin, unturned.
fn at_origin(collider: &Collider) -> (&Collider, Vec3, Quat) {
    (collider, Vec3::ZERO, Quat::IDENTITY)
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

/// A point's two ends, the field named first: on the body and on the ground, midway between which
/// the point lies.
fn ends(normal: Vec3, point: &ContactPoint) -> (Vec3, Vec3) {
    let half_depth = normal * (0.5 * point.penetration);
    (point.point - half_depth, point.point + half_depth)
}

/// Asserts what the warm start needs of an answer (the fork's `ContactManifold::match_contacts`): no
/// two of the pair's points share their two feature ids, and no two points of one triangle's
/// manifold lie within `AGREE_M` of each other.
fn distinct(manifolds: &[ContactManifold], what: &str) {
    let ids: Vec<_> = (points(manifolds))
        .map(|(_, p)| (p.feature_id1, p.feature_id2))
        .collect();
    for (k, id) in ids.iter().enumerate() {
        assert!(!ids[..k].contains(id), "{what}: two points share {id:?}");
    }
    for manifold in manifolds {
        for (k, p) in manifold.points.iter().enumerate() {
            assert!(
                (manifold.points[..k].iter()).all(|q| q.point.distance(p.point) >= AGREE_M),
                "{what}: one triangle gives the point at {} twice",
                p.point
            );
        }
    }
}

/// Pieces and hulls under the ground rely on this: a buried box is held by its depth under each
/// triangle's plane, along the plane's upward normal, at every corner of its lower faces over the
/// ground, at the grid node under it and where its lower edge crosses a grid line, each point's
/// two ends on the box's surface and on the ground; each side of a crease holds its own point; a
/// box corner standing on a grid node holds a point, at most one in any triangle's manifold; and
/// the answer is [`distinct`]. Fails for a depth taken to a sample, a normal taken from the body, a
/// lower corner, a node or a crossing dropped, a corner lifted off its face, a node given again
/// under the box corner standing on it, a crossing id that drops its triangle edge (`3e`) or leaves
/// its hull edge unscaled (`e + k`), or a node id that drops its index in the triangle (`N + 3f`).
#[test]
fn a_buried_box_is_held_at_its_depth_under_each_triangle_along_its_normal() {
    for half in [HALF, WIDE] {
        let body = cuboid(half);
        for rise in RISES {
            let grid = sloped(rise);
            let field = heightfield_collider(&grid, FIXTURE_FLOOR_M);
            let up = Vec3::new(-rise, 1.0, 0.0).normalize();
            for turn in turns() {
                let what = format!("box {half}, rise {rise}, turn {turn}");
                let at = buried_at(&grid, half, turn, BURIED_M);
                let manifolds = sourced(at_origin(&field), (&body, at, turn));
                distinct(&manifolds, &what);
                let mut held = Vec::new();
                for (normal, point) in points(&manifolds) {
                    assert!(supplemented(point), "parry answers nothing this deep");
                    assert!((normal - up).length() < AGREE_M, "{normal} is not {up}");
                    let (corner, ground) = ends(normal, point);
                    let off_ground = ground.y - grid.height_at(ground.x, ground.z);
                    assert!(off_ground.abs() < AGREE_M, "{ground} is off the ground");
                    let local = turn.inverse() * (corner - at);
                    assert!(
                        (local.abs() - half).max_element().abs() < AGREE_M,
                        "{what}: {corner} is off the box's surface"
                    );
                    held.push(corner);
                }
                for (v, corner) in corners(half).into_iter().enumerate() {
                    let lower = [Vec3::X, Vec3::Y, Vec3::Z]
                        .into_iter()
                        .enumerate()
                        .any(|(axis, normal)| (turn * (sign(v, axis) * normal)).y < 0.0);
                    let corner = at + turn * corner;
                    assert!(
                        !lower || held.iter().any(|h| h.distance(corner) < AGREE_M),
                        "{what}: the lower corner {corner} holds no point"
                    );
                }
            }
            // The level box: the grid node nearest its centre lies under it, and the grid line
            // through that node crosses its -z bottom edge.
            let at = buried_at(&grid, half, Quat::IDENTITY, BURIED_M);
            let plan = Vec2::new(PLAN.0, PLAN.1);
            let node = (plan / SPACING_M).round() * SPACING_M;
            assert!(
                (node - plan).abs().cmplt(half.xz()).all(),
                "fixture: a node lies under the box"
            );
            let manifolds = sourced(at_origin(&field), (&body, at, Quat::IDENTITY));
            let holds = |x: f32, z: f32| {
                let corner = Vec3::new(x, at.y - half.y, z);
                points(&manifolds).any(|(n, p)| ends(n, p).0.distance(corner) < AGREE_M)
            };
            let what = format!("box {half}, rise {rise}");
            assert!(holds(node.x, node.y), "{what}: the node holds no point");
            assert!(
                holds(node.x, PLAN.1 - half.z),
                "{what}: the crossing holds no point"
            );
        }
    }
    // Across a valley's crease along x = 3 m, each triangle holds the level box's bottom edge where
    // it crosses the crease.
    let body = cuboid(HALF);
    let grid = creased();
    let field = heightfield_collider(&grid, FIXTURE_FLOOR_M);
    let at = buried(&grid, HALF, Quat::IDENTITY, BURIED_M, (3.0, PLAN.1));
    let manifolds = sourced(at_origin(&field), (&body, at, Quat::IDENTITY));
    distinct(&manifolds, "the crease");
    let crease = Vec3::new(3.0, at.y - HALF.y, PLAN.1 - HALF.z);
    let normals: Vec<Vec3> = (points(&manifolds))
        .filter(|&(normal, point)| ends(normal, point).0.distance(crease) < AGREE_M)
        .map(|(normal, _)| normal)
        .collect();
    assert!(
        (normals.iter()).any(|n| n.x < 0.0) && normals.iter().any(|n| n.x > 0.0),
        "each side of the crease holds its own point at {crease}: {normals:?}"
    );
    // The yawed box's corner 0 stands on the grid node at the origin, where the field's arithmetic
    // is exact (`-0.5 + 0.1 * 5`, times the span) and so is the box's (`turn * c + -(turn * c)`).
    let grid = sloped(0.0);
    let field = heightfield_collider(&grid, FIXTURE_FLOOR_M);
    let turn = turns()[1];
    let stand = turn * corners(HALF)[0];
    let at = buried(&grid, HALF, turn, BURIED_M, (-stand.x, -stand.z));
    let shape = field.shape_scaled().as_heightfield();
    assert!(
        (at + stand).xz() == Vec2::ZERO
            && shape
                .expect("the terrain is a heightfield")
                .triangles()
                .any(|t| { [t.a, t.b, t.c].iter().any(|p| (p.x, p.z) == (0.0, 0.0)) }),
        "fixture: the box's corner stands on a grid node"
    );
    let manifolds = sourced(at_origin(&field), (&body, at, turn));
    distinct(&manifolds, "the corner on a node");
    assert!(
        points(&manifolds).any(|(n, p)| ends(n, p).0.distance(at + stand) < AGREE_M),
        "the corner on the node holds no point"
    );
}

/// How [`same`] compares two answers' feature ids.
#[derive(Clone, Copy)]
enum Ids {
    /// Equal, point by point.
    Equal,
    /// Each point's two exchanged: the pair named in the other order.
    Exchanged,
    /// Not compared, and the points matched as sets: another shape's features.
    Own,
}

/// Asserts that `a` and `b` hold the same points, `b`'s normals times `flip`.
fn same(a: &[ContactManifold], b: &[ContactManifold], flip: f32, ids: Ids, what: &str) {
    let (a, mut b): (Vec<_>, Vec<_>) = (points(a).collect(), points(b).collect());
    assert_eq!(a.len(), b.len(), "{what}");
    let agree = |(na, pa): &(Vec3, &ContactPoint), (nb, pb): &(Vec3, &ContactPoint)| {
        let (i, j) = (pb.feature_id1, pb.feature_id2);
        (*na - flip * *nb).length() < AGREE_M
            && pa.point.distance(pb.point) < AGREE_M
            && (pa.penetration - pb.penetration).abs() < AGREE_M
            && match ids {
                Ids::Equal => (pa.feature_id1, pa.feature_id2) == (i, j),
                Ids::Exchanged => (pa.feature_id1, pa.feature_id2) == (j, i),
                Ids::Own => true,
            }
    };
    for (k, p) in a.iter().enumerate() {
        let q = match ids {
            Ids::Own => b.iter().position(|q| agree(p, q)),
            Ids::Equal | Ids::Exchanged => agree(p, &b[k]).then_some(k),
        };
        let q = q.unwrap_or_else(|| panic!("{what}: {:?} has no counterpart", p.1));
        if let Ids::Own = ids {
            b.swap_remove(q);
        }
    }
}

/// Every reader of a pair in either order relies on this: the field named second gives the same
/// points, its normal reversed and each point's two feature ids exchanged; a scaled box and the
/// hull of its corners give the same points as the box; and the answer posed with the field holds
/// every point of the answer at the origin. Fails for a normal or an anchor taken in the wrong
/// body's frame, an id that depends on the order, or a law that reads the shape's kind. Posed, a
/// face vertical in the field's frame may round into the lower envelope and add points
/// (`solid_ground`'s module doc), so the posed answer is compared as holding, not equal.
#[test]
fn the_answer_follows_pair_order_pose_scale_and_hull() {
    let body = cuboid(HALF);
    let mut scaled = Collider::cuboid(1.0, 1.0, 1.0);
    scaled.set_scale(2.0 * HALF, 1);
    let hull = Collider::convex_hull(&corners(HALF)).expect("the fixture is a solid");
    // Fixture: a field posed off the origin and turned.
    let (offset, yaw) = (Vec3::new(40.0, -3.0, 25.0), Quat::from_rotation_y(0.6));
    for rise in RISES {
        let field = heightfield_collider(&sloped(rise), FIXTURE_FLOOR_M);
        for turn in turns() {
            let at = buried_at(&sloped(rise), HALF, turn, BURIED_M);
            let ground = at_origin(&field);
            let answer = sourced(ground, (&body, at, turn));
            assert!(!answer.is_empty(), "fixture: the box is under the ground");
            let what = format!("rise {rise}, turn {turn}");
            let reversed = sourced((&body, at, turn), ground);
            same(&reversed, &answer, -1.0, Ids::Exchanged, &what);
            same(
                &sourced(ground, (&scaled, at, turn)),
                &answer,
                1.0,
                Ids::Equal,
                &what,
            );
            let of_hull = sourced(ground, (&hull, at, turn));
            distinct(&of_hull, &what);
            same(&of_hull, &answer, 1.0, Ids::Own, &what);
            let posed = sourced(
                (&field, offset, yaw),
                (&body, offset + yaw * at, yaw * turn),
            );
            for (normal, point) in points(&answer) {
                let (normal, at) = (yaw * normal, offset + yaw * point.point);
                assert!(
                    points(&posed).any(|(n, p)| (n - normal).length() < AGREE_M
                        && p.point.distance(at) < AGREE_M
                        && (p.penetration - point.penetration).abs() < AGREE_M
                        && (p.feature_id1, p.feature_id2)
                            == (point.feature_id1, point.feature_id2)),
                    "posed, {what}: the point at {at} is missing"
                );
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
    let body = cuboid(HALF);
    let mut answered = false;
    for rise in RISES {
        let grid = sloped(rise);
        let field = heightfield_collider(&grid, FIXTURE_FLOOR_M);
        let ground = at_origin(&field);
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
    let body = cuboid(half);
    let field = heightfield_collider(&sloped(0.0), FIXTURE_FLOOR_M);
    let ground = at_origin(&field);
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

/// Pieces pressed under by a belt rely on this: from resting on the ground to wholly under it, a
/// box has points at every depth, so its contact never lets go as it sinks (continuity, not
/// containment). Fails for a gap between the depth where parry drops a triangle and the depth
/// where the supplement takes it.
#[test]
fn a_sinking_box_has_points_at_every_depth() {
    // Resolution: the depth step, m: far under the reach, the narrowest gap a lost contact could
    // leave.
    const STEP_M: f32 = 1e-3;
    let body = cuboid(HALF);
    for rise in RISES {
        let grid = sloped(rise);
        let field = heightfield_collider(&grid, FIXTURE_FLOOR_M);
        for turn in turns() {
            let heights = corners(HALF).map(|corner| (turn * corner).y);
            let height = heights.iter().fold(f32::MIN, |a, &b| a.max(b))
                - heights.iter().fold(f32::MAX, |a, &b| a.min(b));
            // From the bottom on the lowest ground under the box to its top `BURIED_M` under it.
            let steps = ((height + BURIED_M) / STEP_M).ceil() as u32;
            for k in 0..=steps {
                let under = k as f32 * STEP_M - height;
                let at = buried_at(&grid, HALF, turn, under);
                let answer = sourced(at_origin(&field), (&body, at, turn));
                assert!(
                    points(&answer).next().is_some(),
                    "rise {rise}, turn {turn}: no point with the box's top {under} m under the \
                     ground"
                );
            }
        }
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

/// A dynamic box of `half` at `at`, turned `turn`, kept awake: these tests read the ground's law,
/// and the rest law (`avian_ext::rest_test`) may put a box rocking on a ridge to sleep mid-rock.
fn box_at(app: &mut App, half: Vec3, at: Vec3, turn: Quat) -> Entity {
    app.world_mut()
        .spawn((
            RigidBody::Dynamic,
            SleepingDisabled,
            cuboid(half),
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
/// a push at a fold that holds the box under it.
#[test]
fn a_body_buried_under_a_ridge_or_a_valley_comes_out() {
    let grid = creased();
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

/// A pair's points as matched before the solve: each one's feature ids and warm-start impulse.
fn warm_starts(graph: &ContactGraph, (field, body): (Entity, Entity)) -> Vec<((u32, u32), f32)> {
    (graph.get(field, body))
        .map(|(_, pair)| {
            (points(&pair.manifolds))
                .map(|(_, p)| {
                    (
                        (p.feature_id1.0, p.feature_id2.0),
                        p.warm_start_normal_impulse,
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The contact solver's warm start relies on this: a supplemented point's identity is its own
/// from step to step, so it starts each step with no less than the impulse it ended the last with
/// (a point that has gone may add its own), and the pair with no more than it ended with. Fails for
/// ids that collide (one corner takes another's impulse) or that change while the corner stays.
#[test]
fn a_supplemented_point_keeps_its_own_warm_start() {
    #[derive(Resource, Default)]
    struct Seen {
        pair: Option<(Entity, Entity)>,
        /// Each step's [`warm_starts`].
        matched: Vec<Vec<((u32, u32), f32)>>,
    }
    fn record(graph: Res<ContactGraph>, mut seen: ResMut<Seen>) {
        let pair = seen.pair.expect("fixture: the pair is named");
        seen.matched.push(warm_starts(&graph, pair));
    }
    // Fixture: a 0.6 m by 0.5 m box over three triangles, across a grid line and a cell's
    // diagonal, its top a metre under level ground.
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
    let mut stored = Vec::new();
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
            assert!(
                *warm >= before.unwrap_or(0.0),
                "point {ids:?} starts with {warm} N s of the {before:?} it ended with"
            );
            carried |= before.is_some_and(|w| w > 0.0);
        }
        let total = |points: &[((u32, u32), f32)]| points.iter().map(|(_, w)| w).sum::<f32>();
        // Resolution: f32 rounding of a sum, tens of ulps.
        assert!(
            total(matched) <= total(&stored) * (1.0 + 1e-5),
            "the pair starts with {} N s, more than the {} it ended with",
            total(matched),
            total(&stored)
        );
        stored = warm_starts(app.world().resource::<ContactGraph>(), (field, body));
    }
    assert!(
        carried,
        "fixture: a supplement carried an impulse into a step"
    );
}

/// Every body resting on a slope relies on this: its support is the surface's alone, no
/// supplement among its points at any step, where the solver holds it a little into the ground.
/// Fails for a supplement given to a body parry already holds, which would bear its weight twice.
/// (Static poses on and over the ground: `a_body_on_or_over_the_ground_gets_avians_own_answer`.)
#[test]
fn a_resting_box_gets_no_supplement() {
    let rise = RISES[1];
    let grid = sloped(rise);
    let (mut app, field) = on_ground(&grid);
    let up = Vec3::new(-rise, 1.0, 0.0).normalize();
    let on = Vec3::new(PLAN.0, grid.height_at(PLAN.0, PLAN.1), PLAN.1);
    let turn = Quat::from_rotation_arc(Vec3::Y, up);
    let body = box_at(&mut app, HALF, on + up * HALF.y, turn);
    // The first update spawns, the next steps.
    app.update();
    for _ in 0..crate::sim_tick::seconds(3) {
        app.update();
        let (_, pair) = (app.world().resource::<ContactGraph>().get(field, body))
            .expect("a resting box keeps its ground pair");
        assert!(
            points(&pair.manifolds).all(|(_, p)| !supplemented(p)),
            "a resting box got a supplement"
        );
    }
}
