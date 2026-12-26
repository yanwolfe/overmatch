//! Counts-only witness for belt support on another data-spawned tank's hull proxy.

use super::*;
use crate::track::{side::Side, sim::TrackContacts};
use avian3d::prelude::{Collider, ColliderDisabled, ColliderOf, Position, Rotation};

/// The belt spring channel must reach the other tank's declared hull proxy: the driven tank's belt
/// on its opponent's and the opponent's on the driven tank's, whichever kinds the lineup deals
/// them. The placement is DERIVED from the proxy's surface and the running gear above it.
#[test]
fn belt_bears_on_another_spawned_hull_proxy() {
    for driven_above in [true, false] {
        let mut app = booted_sim();
        let world = app.world_mut();
        let driven = world
            .query_filtered::<Entity, (With<Tank>, With<Controlled>)>()
            .single(world)
            .expect("the scenario drives one tank");
        let opponent = world
            .query_filtered::<Entity, (With<Tank>, Without<Controlled>)>()
            .single(world)
            .expect("the scenario stands one opponent");
        let (upper, lower) = if driven_above {
            (driven, opponent)
        } else {
            (opponent, driven)
        };
        let mut proxies: Vec<Entity> = world
            .query::<(Entity, &ColliderOf, &ChildOf)>()
            .iter(world)
            .filter(|(_, of, parent)| {
                of.body == lower
                    && world.get::<Name>(parent.parent()).is_some_and(|node| {
                        (kind_of(world, lower).sheet().colliders.iter())
                            .any(|proxy| proxy.node == node.as_str())
                    })
            })
            .map(|(collider, ..)| collider)
            .collect();
        // The lowest deck a declared proxy offers a belt, in the tank's own frame.
        let (proxy, surface) = proxies
            .iter()
            .map(|&proxy| (proxy, highest_face(world, lower, proxy)))
            .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
            .expect("spawned tank has a declared hull proxy");
        // Fixture: the proxy stands alone, so no taller one of its tank carries the belt instead.
        proxies.retain(|&other| other != proxy);
        for other in proxies {
            world.entity_mut(other).insert(ColliderDisabled);
        }
        let kind = kind_of(world, upper);
        let geom = kind.running_gear().geometry();
        let offset = geom.grip_columns(Side::Left)[1].0;
        let rest_y = geom.hull_rest_y;
        let engage = kind.sheet().track.suspension.engage;
        // Fixture: elevate both tanks clear of the field; half-ramp overlap makes the belt bear.
        let lower_pose = Vec3::Y * 10.0;
        let upper_pose = lower_pose + surface + Vec3::new(-offset, rest_y - engage * 0.5, 0.0);
        start_fixed_clock(&mut app);
        let mut bore = false;
        // Fixture: repeated prescribed poses isolate per-tick partition work from divergent motion.
        for _ in 0..8 {
            super::drive_load::place(&mut app, lower, lower_pose, Quat::IDENTITY, 0.0, 1);
            super::drive_load::place(&mut app, upper, upper_pose, Quat::IDENTITY, 0.0, 1);
            app.update();
            let world = app.world();
            bore |= world
                .get::<TrackContacts>(upper)
                .unwrap()
                .0
                .iter()
                .flatten()
                .any(|c| c.collider == Some(proxy));
        }
        assert!(
            bore,
            "the {} belt must bear on the {} data-spawned hull proxy",
            kind_of(app.world(), upper).id(),
            kind_of(app.world(), lower).id()
        );
    }
}

/// The centre of `collider`'s highest upward face, in `tank`'s own frame (m): the tank may stand
/// rolled where the scenario put it.
fn highest_face(world: &World, tank: Entity, collider: Entity) -> Vec3 {
    let pose = |entity: Entity| {
        (
            world.get::<Position>(entity).unwrap().0,
            world.get::<Rotation>(entity).unwrap().0,
        )
    };
    let ((tank_at, tank_turn), (at, turn)) = (pose(tank), pose(collider));
    let own = |point: Vec3| tank_turn.inverse() * (at + turn * point - tank_at);
    let shape = world.get::<Collider>(collider).unwrap().shape_scaled();
    let (vertices, indices) = shape.as_convex_polyhedron().unwrap().to_trimesh();
    indices
        .iter()
        .map(|tri| tri.map(|i| own(vertices[i as usize])))
        .filter(|[a, b, c]| (*b - *a).cross(*c - *a).y > 0.0)
        .map(|tri| tri.into_iter().sum::<Vec3>() / 3.0)
        .max_by(|a, b| a.y.total_cmp(&b.y))
        .expect("a proxy has an upward face")
}
