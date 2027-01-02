//! The air that a tank's plates shut in, by its sheet's compartments: whatever has to know if a thing
//! happened inside a tank asks here ([`Body::air_at`]), of any tank, wherever its parts stand.

use bevy::prelude::*;

use super::template::Body;
use super::view::SimParts;
use crate::bake::TankGeometry;
use crate::ballistics::Shape;
use crate::spec::{Compartment, TankSpec};

/// A compartment.
pub(super) struct Air {
    whose: Compartment,
    /// The part of the body it goes along with; `None` is the tank's root.
    goes_with: Option<String>,
    /// In that part's frame.
    shapes: Vec<Shape>,
}

impl Air {
    /// Every one of `spec`, by its name; `spawned` are the nodes of `geometry` that the body has as parts.
    pub(super) fn all(
        geometry: &TankGeometry,
        spec: &TankSpec,
        spawned: impl Fn(usize) -> bool,
    ) -> Vec<Self> {
        let mut named: Vec<_> = spec.compartments.iter().collect();
        named.sort_unstable_by_key(|(name, _)| *name);
        let of = |(name, &whose): (&String, &Compartment)| {
            let node = &geometry.nodes[geometry.by_name[name]];
            let over = |&under: &usize| geometry.nodes[under].parent;
            let part = std::iter::successors(node.parent, over)
                .find(|&over| spawned(over))
                .map(|part| &geometry.nodes[part]);
            let (at, turned) = part.map_or((Vec3::ZERO, Quat::IDENTITY), |part| {
                (part.root_position, part.root_rotation)
            });
            let (at, turned) = (
                turned.inverse() * (node.root_position - at),
                turned.inverse() * node.root_rotation,
            );
            Self {
                whose,
                goes_with: part.map(|part| part.name.clone()),
                shapes: (node.primitives.iter())
                    .map(|shape| Shape::at(shape, at, turned))
                    .collect(),
            }
        };
        named.into_iter().map(of).collect()
    }
}

impl Body {
    /// The compartment that the point `at` is in, of a `tank` of this kind with these `parts`. `stands` is
    /// where and how each of them stands now: as it is drawn, or in a tick by
    /// [`rig_world_pose`](super::rig_world_pose). One that stands nowhere, as a turret that was thrown
    /// off, shuts in nothing.
    #[cfg_attr(
        not(feature = "audio"),
        expect(dead_code, reason = "only the sound asks yet")
    )]
    pub(crate) fn air_at(
        &self,
        at: Vec3,
        (tank, parts): (Entity, &SimParts),
        stands: impl Fn(Entity) -> Option<(Vec3, Quat)>,
    ) -> Option<Compartment> {
        let holds = |air: &&Air| {
            let part = (air.goes_with.as_ref()).map_or(tank, |part| parts.0[part]);
            stands(part).is_some_and(|(origin, turned)| {
                let at = turned.inverse() * (at - origin);
                air.shapes.iter().any(|shape| shape.holds(at))
            })
        };
        self.air.iter().find(holds).map(|air| air.whose)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::super::rig_world_pose;
    use super::*;
    use crate::bake::NodeGeometry;
    use crate::kind::{Kind, shipped_kinds};

    /// The seats of a `kind`, each by its middle as the tank stands at rest.
    fn seats(kind: &Kind) -> impl Iterator<Item = (&NodeGeometry, Vec3)> {
        let geometry = kind.body().geometry();
        (kind.sheet().volumes.iter())
            .filter(|(_, volume)| (volume.component()).is_some_and(|part| part.crew.is_some()))
            .map(|(name, _)| {
                let seat = &geometry.nodes[geometry.by_name[name]];
                let middle = seat.root_position + seat.root_rotation * seat.middle();
                (seat, middle)
            })
    }

    /// The parts of a tank of this `kind` that stands at `at`, its turret ahead, and its rig of them; of
    /// each only where it is drawn.
    #[cfg(feature = "audio")]
    pub(crate) fn drawn(world: &mut World, kind: &Kind, at: Vec3) -> (SimParts, crate::tank::Rig) {
        use bevy::ecs::entity::EntityHashMap;

        use crate::tank::Rig;

        let mut elsewhere = World::new();
        let tank = kind.spawn(&mut elsewhere.commands(), Transform::IDENTITY);
        elsewhere.flush();
        let geometry = kind.body().geometry();
        let mut here = EntityHashMap::default();
        let parts = (elsewhere.get::<SimParts>(tank).unwrap().0.iter()).map(|(name, there)| {
            let part = &geometry.nodes[geometry.by_name[name]];
            let rest = Transform::from_translation(at + part.root_position);
            let stands = GlobalTransform::from(rest.with_rotation(part.root_rotation));
            let drawn = world.spawn(stands).id();
            here.insert(*there, drawn);
            (name.clone(), drawn)
        });
        let parts = SimParts(parts.collect());
        let rig = elsewhere.get::<Rig>(tank).unwrap();
        let rig = Rig {
            hull: here[&rig.hull],
            turret: here[&rig.turret],
            gunner_yaw: here[&rig.gunner_yaw],
            gun: here[&rig.gun],
            muzzle: here[&rig.muzzle],
        };
        (parts, rig)
    }

    /// The middle of a seat of this `kind` as the tank stands at rest, and how far to its right the last of
    /// the tank's air ends, at the inner face of its side.
    #[cfg(feature = "audio")]
    pub(crate) fn seat_and_side(kind: &Kind) -> (Vec3, f32) {
        let (_, seat) = seats(kind).next().expect("a shipped tank has a crew");
        let geometry = kind.body().geometry();
        // Fixture: 20 m is past the sides of any tank.
        let side = (kind.sheet().compartments.keys())
            .flat_map(|name| Shape::all(&geometry.nodes[geometry.by_name[name]]))
            .flat_map(|air| air.spans(Ray3d::new(seat, Dir3::X), 20.0))
            .fold(0.0, |far: f32, (_, leaves)| far.max(leaves));
        (seat, side)
    }

    /// WHAT IS WITHIN A TANK'S PLATES IS IN ITS AIR, AND ITS CREW IN THEIRS, however the tank stands and
    /// wherever its turret looks; what is beside it is not. What a burst sounds like goes by it. Mutants:
    /// air that stays at rest as the tank drives, or with the hull as the turret turns; the engine's for
    /// the crew's.
    #[test]
    fn a_tanks_air_goes_where_its_plates_go() {
        for kind in shipped_kinds() {
            let (body, sheet) = (kind.body(), kind.sheet());
            let node = |name: &str| &body.geometry().nodes[body.geometry().by_name[name]];
            let yaw = &*(sheet.gunner.as_ref().expect("a shipped tank has one")).yaw;
            // Fixture: on a slope, far from the world's origin.
            let turned = Quat::from_euler(EulerRot::YXZ, 2.5, 0.2, -0.1);
            let stands = Isometry3d::new(Vec3::new(400.0, 30.0, -250.0), turned);
            let mut world = World::new();
            let tank = kind.spawn(&mut world.commands(), Transform::from_isometry(stands));
            world.flush();
            let turret = world.get::<SimParts>(tank).unwrap().0[yaw];
            (world.get_mut::<Transform>(turret).unwrap()).rotate_local_y(1.0);
            let asks = move |tanks: Query<&SimParts>,
                             parents: Query<&ChildOf>,
                             at: Query<&Transform>| {
                let parts = tanks.get(tank).unwrap();
                let root = stands.translation.into();
                let pose = |part| rig_world_pose(part, tank, root, turned, &parents, &at);
                let air_at = |at: Vec3| body.air_at(at, (tank, parts), pose);
                // From where what hangs under this node is at rest to where it is now.
                let moved = |hangs: &NodeGeometry| {
                    let over = |under: &&NodeGeometry| Some(&body.geometry().nodes[under.parent?]);
                    if !std::iter::successors(Some(hangs), over).any(|over| over.name == yaw) {
                        return stands;
                    }
                    let (ring, (at, turned)) = (node(yaw), pose(turret).unwrap());
                    Isometry3d::new(at, turned)
                        * Isometry3d::new(ring.root_position, ring.root_rotation).inverse()
                };
                for (seat, middle) in seats(kind) {
                    let whose = air_at(moved(seat) * middle);
                    assert_eq!(
                        whose,
                        Some(Compartment::Crew),
                        "{}: {}",
                        kind.id(),
                        seat.name
                    );
                }
                let mut within = 0;
                for name in sheet.compartments.keys() {
                    for shape in Shape::all(node(name)) {
                        for [a, b, c] in shape.triangles() {
                            // A centimetre inside the plate; where two meet sharply it may be in neither.
                            let inwards = (c - a).cross(b - a).normalize() * 0.01;
                            let at = (a + b + c) / 3.0 + inwards;
                            if shape.holds(at) {
                                within += 1;
                                let air = air_at(moved(node(name)) * at);
                                assert!(air.is_some(), "{}: {name}, {at}", kind.id());
                            }
                        }
                    }
                }
                assert!(within > 0);
                for corner in body.bounds() {
                    assert_eq!(air_at(stands * corner), None, "{}", kind.id());
                }
            };
            world.run_system_once(asks).unwrap();
        }
    }
}
