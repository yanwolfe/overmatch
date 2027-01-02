//! How a struck tank stood in a record, in the record's frame (the hull node's, the rig contract's
//! `Hull`): every servo the tank file declares turned to its angle, its node's local rotation
//! [`servo_pose`] of its authored rest, exactly as the sim poses it, every recoiling barrel as far
//! back, every breech block shut or open, and every node under one following ([`nodes`]).
//!
//! The geometry is the one the sim builds its trimesh colliders from, extracted from the kind's sim
//! artifact (`<id>.sim.glb`, beside `<id>.tank.ron`). Generic over any tank file; nothing here names a
//! vehicle.

use std::collections::BTreeMap;

use bevy::math::Affine3A;
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;

use crate::bake::{NodeGeometry, TankGeometry};
use crate::damage_cam::Stance;
use crate::kind::Kind;
use crate::shooting::BACK;
use crate::spec::{ComponentSpec, TankSpec, VolumeSpec};
use crate::tank::{ServoRole, servo_pose};

/// The node every tank file's rig names its hull: the record's frame.
pub(crate) const HULL_NODE: &str = "Hull";

/// Resolution: the cell [`ComponentShape::mean_face`] counts by, a fifth of a forearm, so that a
/// crew station's face comes out within a few hundredths of itself.
const FACE_CELL_M: f32 = 0.02;

/// A component's real shape: its triangles in the record's frame.
#[derive(Clone, Debug)]
pub(crate) struct ComponentShape {
    pub(crate) positions: Vec<Vec3>,
    pub(crate) indices: Vec<u32>,
}

impl ComponentShape {
    fn none() -> Self {
        Self {
            positions: Vec::new(),
            indices: Vec::new(),
        }
    }

    /// With the ballistic primitives of `node`, which `to_record` poses.
    fn add(&mut self, node: &NodeGeometry, to_record: Affine3A) {
        for primitive in node
            .primitives
            .iter()
            .filter(|part| part.substance.is_some())
        {
            let base = self.positions.len() as u32;
            let posed = |p: &[f32; 3]| to_record.transform_point3(Vec3::from(*p));
            self.positions.extend(primitive.positions.iter().map(posed));
            (self.indices).extend(primitive.indices.iter().map(|index| base + index));
        }
    }

    /// Its vertices' bounds in the record's frame, low and high corners.
    fn bounds(&self) -> (Vec3, Vec3) {
        let (lo, hi) = self.positions.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        );
        if lo.is_finite() && hi.is_finite() {
            (lo, hi)
        } else {
            (Vec3::ZERO, Vec3::ZERO)
        }
    }

    /// Its mean face (m²): the mean of what it covers seen along each of the record frame's three
    /// axes, so for a box the mean of its faces.
    fn mean_face(&self) -> f32 {
        let (lo, hi) = self.bounds();
        let along: [fn(Vec3) -> Vec2; 3] = [|p| p.yz(), |p| p.zx(), |p| p.xy()];
        let faces = along.map(|flat| {
            // Whole cells fill the bounds, so a box's face comes out exact.
            let (from, span) = (flat(lo), flat(hi) - flat(lo));
            let cells = (span / FACE_CELL_M).ceil().max(Vec2::ONE);
            let cell = span / cells;
            let mut covered = vec![false; (cells.x * cells.y) as usize];
            for triangle in self.indices.as_chunks::<3>().0 {
                // In cells, a cell's middle at its whole numbers.
                let [a, b, c] = triangle
                    .map(|index| (flat(self.positions[index as usize]) - from) / cell - 0.5);
                let low = a.min(b).min(c).ceil().max(Vec2::ZERO);
                let high = a.max(b).max(c).floor().min(cells - 1.0);
                for y in low.y as i32..=high.y as i32 {
                    for x in low.x as i32..=high.x as i32 {
                        let at = Vec2::new(x as f32, y as f32);
                        let sides = [(a, b), (b, c), (c, a)]
                            .map(|(from, to)| (to - from).perp_dot(at - from));
                        covered[y as usize * cells.x as usize + x as usize] |=
                            sides.iter().all(|&side| side >= 0.0)
                                || sides.iter().all(|&side| side <= 0.0);
                    }
                }
            }
            covered.iter().filter(|&&cell| cell).count() as f32 * cell.x * cell.y
        });
        faces.iter().sum::<f32>() / 3.0
    }

    /// The centre of its vertices' bounds.
    #[cfg(test)]
    pub(crate) fn center(&self) -> Vec3 {
        let (lo, hi) = self.bounds();
        0.5 * (lo + hi)
    }
}

/// The component `name` of a tank of `kind` that stands so.
#[cfg(test)]
pub(crate) fn component(kind: &Kind, stance: &Stance, name: &str) -> ComponentShape {
    let (geometry, poses) = (kind.body().geometry(), nodes(kind, stance));
    let mut shape = ComponentShape::none();
    for (_, node, _) in (components(kind.sheet()).into_iter()).filter(|(of, ..)| *of == name) {
        let index = component_node(geometry, node);
        shape.add(&geometry.nodes[index], poses[index]);
    }
    shape
}

/// A tank's components: the name, a node it is on, and what the sheet says of it; one more for each
/// further node ([`VolumeSpec::PartOf`]). By name, then node.
fn components(spec: &TankSpec) -> Vec<(&str, &str, &ComponentSpec)> {
    let mut found: Vec<_> = (spec.volumes.keys())
        .filter_map(|node| match spec.volume_on(node) {
            Some((name, VolumeSpec::Component(component))) => Some((name, &**node, component)),
            _ => None,
        })
        .collect();
    found.sort_unstable_by_key(|&(name, node, _)| (name, node));
    found
}

/// The place in `geometry` of a component's `node`.
fn component_node(geometry: &TankGeometry, node: &str) -> usize {
    *(geometry.by_name.get(node))
        .expect("a kind is built only of a model that has every volume its sheet declares")
}

/// The mean face (m²) of the crew stations of the tank of `spec` and `geometry`, for
/// [`Kind::crew_face`]: each station's own ([`ComponentShape::mean_face`]) in the record's frame
/// with every servo at rest, averaged over the stations. `None` without a crew station whose shape
/// resolves to a positive face.
pub(crate) fn crew_face(geometry: &TankGeometry, spec: &TankSpec) -> Option<f32> {
    let poses = recorded_nodes(geometry, |_| None);
    // Summed in the names' order: a hash map's order moves the last bit from call to call.
    let mut stations: BTreeMap<&str, ComponentShape> = BTreeMap::new();
    for (name, node, _) in
        (components(spec).into_iter()).filter(|(.., component)| component.crew.is_some())
    {
        let index = component_node(geometry, node);
        let shape = stations.entry(name).or_insert_with(ComponentShape::none);
        shape.add(&geometry.nodes[index], poses[index]);
    }
    let faces: Vec<f32> = stations.values().map(ComponentShape::mean_face).collect();
    let face = faces.iter().sum::<f32>() / faces.len() as f32;
    (face.is_finite() && face > 0.0).then_some(face)
}

/// How a node stands, away from where the model has it.
enum Moved {
    /// A servo's, by its angle (radians).
    Turned(ServoRole, f32),
    /// By so much in its parent's frame (m).
    Slid(Vec3),
}

/// How each node of a tank of `spec` that stands so is moved, by name.
fn moved(spec: &TankSpec, stance: &Stance) -> impl Fn(&str) -> Option<Moved> {
    move |name| {
        if let Some(servo) = spec.servos.get(name) {
            let angle = stance.servo_deg.get(name).copied().unwrap_or(0.0);
            return Some(Moved::Turned(servo.role(), angle.to_radians()));
        }
        if let Some(&back) = stance.recoil_m.get(name) {
            return Some(Moved::Slid(BACK * back));
        }
        let open = stance.open_blocks.contains(name);
        let block = spec.blocks().find(|block| open && block.node == name)?;
        Some(Moved::Slid(block.opens.0))
    }
}

/// The pose in the record's frame of every node of the geometry of `kind`, with a tank of it that stands so.
pub(crate) fn nodes(kind: &Kind, stance: &Stance) -> Vec<Affine3A> {
    recorded_nodes(kind.body().geometry(), moved(kind.sheet(), stance))
}

/// Whether the point `at` of the record's frame is in the air that a tank of `kind` which stands so shuts in.
pub(crate) fn is_within(kind: &Kind, stance: &Stance, at: Vec3) -> bool {
    let geometry = kind.body().geometry();
    let (root, stands) = (hull_from_root(geometry), nodes(kind, stance));
    let pose = |part: Option<&str>| {
        let part = part.map_or(root, |part| stands[geometry.by_name[part]]);
        let (_, turned, origin) = part.to_scale_rotation_translation();
        Some((origin, turned))
    };
    kind.body().air_among(at, pose).is_some()
}

/// [`posed_nodes`] in the record's frame.
fn recorded_nodes(geometry: &TankGeometry, moved: impl Fn(&str) -> Option<Moved>) -> Vec<Affine3A> {
    let to_record = hull_from_root(geometry);
    let poses = posed_nodes(geometry, moved).into_iter();
    poses.map(|pose| to_record * pose).collect()
}

/// The record's frame from the root's, which the tracks are measured in ([`crate::tank::belt`]). Nothing
/// moves the hull in the tank.
pub(crate) fn hull_from_root(geometry: &TankGeometry) -> Affine3A {
    let hull = (geometry.by_name.get(HULL_NODE))
        .expect("a kind has a gunner, and the bake refuses a gunner's sheet without a hull node");
    let node = &geometry.nodes[*hull];
    Affine3A::from_scale_rotation_translation(
        node.root_scale,
        node.root_rotation,
        node.root_position,
    )
    .inverse()
}

/// Every node's root-relative pose with each node that `moved` names moved so: the extraction's own
/// composition (`pos += rot * t; rot *= r`, scale the node's composed one), a servo node's local
/// rotation replaced by [`servo_pose`] of its authored rotation. Relies on the extraction's order: a
/// node's parent precedes it in [`TankGeometry::nodes`].
fn posed_nodes(geometry: &TankGeometry, moved: impl Fn(&str) -> Option<Moved>) -> Vec<Affine3A> {
    let mut placed: Vec<(Vec3, Quat)> = Vec::with_capacity(geometry.nodes.len());
    for (index, node) in geometry.nodes.iter().enumerate() {
        let Transform {
            translation: mut at,
            rotation: mut turn,
            ..
        } = node.transform;
        match moved(&node.name) {
            Some(Moved::Turned(role, angle)) => turn = servo_pose(role, turn, angle),
            Some(Moved::Slid(by)) => at += by,
            None => {}
        }
        let (position, rotation) = match node.parent {
            Some(parent) => {
                assert!(parent < index, "{}: a parent follows its child", node.name);
                let (position, rotation) = placed[parent];
                (position + rotation * at, rotation * turn)
            }
            None => (at, turn),
        };
        placed.push((position, rotation));
    }
    placed
        .into_iter()
        .zip(&geometry.nodes)
        .map(|((position, rotation), node)| {
            Affine3A::from_scale_rotation_translation(node.root_scale, rotation, position)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::{MeshGeometry, PrimitiveSubstance};

    /// A record angle (deg) for posing one servo alone: fixture data, large enough that every
    /// vertex under the servo moves visibly.
    const POSE_DEG: f32 = 25.0;
    /// Vertex tolerance (m): DERIVED, f32 rounding of a few affine products over a tank's few-metre
    /// extent is under 1e-5 m.
    const VERTEX_TOL_M: f32 = 1.0e-4;

    /// The servo's own axis, stated here independently of [`ServoRole`]'s.
    fn axis(role: ServoRole) -> Vec3 {
        match role {
            ServoRole::Yaw => Vec3::Y,
            ServoRole::Pitch => Vec3::X,
        }
    }

    /// Whether node `index` is `ancestor` or lies under it.
    fn under(geometry: &TankGeometry, mut index: usize, ancestor: usize) -> bool {
        loop {
            if index == ancestor {
                return true;
            }
            match geometry.nodes[index].parent {
                Some(parent) => index = parent,
                None => return false,
            }
        }
    }

    /// The independent expectation: a vertex under a servo turned `angle` about its axis is the rest
    /// vertex carried into the servo's rest frame, turned there, and carried back, all in the
    /// record's frame. The rest frame is the extraction's own composed pose of the servo node.
    fn expected(
        geometry: &TankGeometry,
        servo: usize,
        role: ServoRole,
        angle: f32,
        rest: Vec3,
    ) -> Vec3 {
        let hull = &geometry.nodes[geometry.by_name[HULL_NODE]];
        let hull = Affine3A::from_rotation_translation(hull.root_rotation, hull.root_position);
        let node = &geometry.nodes[servo];
        let frame = hull.inverse()
            * Affine3A::from_rotation_translation(node.root_rotation, node.root_position);
        let turn = Affine3A::from_quat(Quat::from_axis_angle(axis(role), angle));
        (frame * turn * frame.inverse()).transform_point3(rest)
    }

    /// The face of a crew station is what its shape covers, seen along the three axes: a box's is
    /// the mean of its faces, and a shape in two pieces counts neither the air between them nor
    /// twice what one hides of the other. How far debris is drawn stands on it. Fixture: one box of 0.4 x
    /// 0.3 x 0.7 m, and with it a second of the same 1 m to the side. Mutants: the bounds' faces,
    /// the sum of the triangles'.
    #[test]
    fn a_face_is_what_a_shape_covers() {
        let half = Vec3::new(0.2, 0.15, 0.35);
        let mut shape = ComponentShape::none();
        let add = |shape: &mut ComponentShape, at: Vec3| {
            let base = shape.positions.len() as u32;
            let corner = |i: u32| {
                let sign = |bit: u32| if i & bit == 0 { -1.0 } else { 1.0 };
                at + half * Vec3::new(sign(1), sign(2), sign(4))
            };
            shape.positions.extend((0..8).map(corner));
            let sides = [
                [0, 2, 6, 4],
                [1, 3, 7, 5],
                [0, 1, 5, 4],
                [2, 3, 7, 6],
                [0, 1, 3, 2],
                [4, 5, 7, 6],
            ];
            for [a, b, c, d] in sides {
                (shape.indices).extend([a, b, c, a, c, d].map(|corner| base + corner));
            }
        };
        let (side, top, front) = (0.3 * 0.7, 0.4 * 0.7, 0.4 * 0.3);
        add(&mut shape, Vec3::new(1.0, 2.0, 3.0));
        assert!((shape.mean_face() - (side + top + front) / 3.0).abs() < 1.0e-5);
        add(&mut shape, Vec3::new(2.0, 2.0, 3.0));
        let both = (side + 2.0 * top + 2.0 * front) / 3.0;
        let face = shape.mean_face();
        assert!((face - both).abs() < 0.02 * both, "{face}, of {both}");
    }

    /// Every component the tank file declares resolves to a real triangle mesh. Class invariants
    /// over the tank file's own entries.
    #[test]
    fn every_component_resolves_to_its_real_mesh() {
        let kind = crate::kind::fixture();
        for (name, volume) in &kind.sheet().volumes {
            if volume.component().is_none() {
                continue;
            }
            let shape = component(kind, &Stance::default(), name);
            assert!(shape.indices.len() >= 12, "{name}: a closed solid");
            assert_eq!(shape.indices.len() % 3, 0, "{name}");
        }
    }

    /// Each servo the tank file declares, turned alone, carries every vertex of every component
    /// under it to where the independent expectation puts it, and leaves every other component
    /// where it was; at least one servo carries a component.
    #[test]
    fn each_servo_turns_the_components_under_it_about_its_own_rest_frame() {
        let kind = crate::kind::fixture();
        let geometry = kind.body().geometry();
        let rest = Stance::default();
        let mut carried = 0;
        for (servo_name, servo) in &kind.sheet().servos {
            let servo_index = geometry.by_name[servo_name];
            let posed = Stance {
                servo_deg: [(servo_name.clone(), POSE_DEG)].into(),
                ..default()
            };
            for (name, volume) in &kind.sheet().volumes {
                if volume.component().is_none() {
                    continue;
                }
                let index = geometry.by_name[name];
                let carried_here = under(geometry, index, servo_index);
                carried += usize::from(carried_here);
                let [before, after] = [&rest, &posed].map(|stance| component(kind, stance, name));
                for (a, b) in before.positions.iter().zip(&after.positions) {
                    let want = if carried_here {
                        expected(
                            geometry,
                            servo_index,
                            servo.role(),
                            POSE_DEG.to_radians(),
                            *a,
                        )
                    } else {
                        *a
                    };
                    assert!(
                        b.distance(want) < VERTEX_TOL_M,
                        "{servo_name} at {POSE_DEG} deg: {name} vertex {a} drawn at {b}, \
                         expected {want}"
                    );
                }
            }
        }
        assert!(carried > 0, "a servo carries a component");
    }

    /// The game's damage model: a barrel recorded back from battery carries its components back along
    /// the bore, so a gun struck just after its own shot is drawn where the round met it, and moves
    /// nothing else.
    #[test]
    fn a_recoiled_barrel_carries_its_components_back() {
        const BACK_M: f32 = 0.3;
        let kind = crate::kind::fixture();
        let geometry = kind.body().geometry();
        let gun = kind.sheet().main_gun();
        let barrel = gun.barrel.clone().expect("the fixture's gun recoils");
        let on = geometry.by_name[&barrel];
        let stance = Stance {
            recoil_m: [(barrel, BACK_M)].into(),
            ..default()
        };
        let rest = Stance::default();
        let mut carried = 0;
        for (name, node, _) in components(kind.sheet()) {
            let is_carried = under(geometry, geometry.by_name[node], on);
            carried += usize::from(is_carried);
            let want = if is_carried {
                BACK * BACK_M
            } else {
                Vec3::ZERO
            };
            let [before, after] = [&rest, &stance].map(|stance| component(kind, stance, name));
            for (a, b) in before.positions.iter().zip(&after.positions) {
                assert!(
                    (b - a).distance(want) < VERTEX_TOL_M,
                    "{name}: {a} drawn at {b}"
                );
            }
        }
        assert!(carried > 0, "the barrel carries a component");
    }

    fn node(name: &str, parent: usize, translation: Vec3, rotation: Quat) -> NodeGeometry {
        NodeGeometry {
            name: name.to_owned(),
            parent: Some(parent),
            transform: Transform::from_translation(translation).with_rotation(rotation),
            root_position: Vec3::ZERO,
            root_rotation: Quat::IDENTITY,
            root_scale: Vec3::ONE,
            primitives: Vec::new(),
        }
    }

    /// A fixture tank whose servo has a tilted authored rest and sits off the hull's origin, with
    /// one cube component under it: the case that tells `rest * turn` from `turn * rest`, a negated
    /// angle, and a pivot at the parent's origin from the servo's own. Composed poses are filled the
    /// extraction's way. Every number is fixture data.
    fn tilted_fixture() -> TankGeometry {
        let mut nodes = vec![NodeGeometry {
            name: "Scene0".to_owned(),
            parent: None,
            transform: Transform::IDENTITY,
            root_position: Vec3::ZERO,
            root_rotation: Quat::IDENTITY,
            root_scale: Vec3::ONE,
            primitives: Vec::new(),
        }];
        nodes.push(node(
            HULL_NODE,
            0,
            Vec3::new(0.1, 1.0, 0.2),
            Quat::from_rotation_z(0.05),
        ));
        nodes.push(node(
            "Servo",
            1,
            Vec3::new(0.3, 0.5, -0.2),
            Quat::from_rotation_x(0.35) * Quat::from_rotation_z(0.2),
        ));
        let mut cube = node("Box", 2, Vec3::new(0.0, 0.1, -1.0), Quat::IDENTITY);
        let corners: Vec<[f32; 3]> = (0..8)
            .map(|i| {
                [
                    if i & 1 == 0 { -0.2 } else { 0.2 },
                    if i & 2 == 0 { -0.1 } else { 0.1 },
                    if i & 4 == 0 { -0.3 } else { 0.3 },
                ]
            })
            .collect();
        cube.primitives.push(MeshGeometry {
            positions: corners,
            indices: vec![0, 1, 2, 1, 3, 2],
            substance: Some(PrimitiveSubstance {
                name: "fixture".to_owned(),
                id: crate::substances::SubstanceId::fixture(1.0),
                matter: crate::substances::Matter::Hard {
                    factor: 1.0,
                    debris_ratio: 2.0,
                },
            }),
            colliders: Default::default(),
        });
        nodes.push(cube);
        for index in 1..nodes.len() {
            let parent = nodes[index].parent.unwrap();
            let (position, rotation) = (nodes[parent].root_position, nodes[parent].root_rotation);
            nodes[index].root_position = position + rotation * nodes[index].transform.translation;
            nodes[index].root_rotation = rotation * nodes[index].transform.rotation;
        }
        let by_name = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.name.clone(), index))
            .collect();
        TankGeometry {
            nodes,
            by_name,
            roadwheels: Vec::new(),
            collision_proxies: Vec::new(),
            ballistic_volumes: vec![3],
            deck_stop: None,
        }
    }

    /// A fixture chain: a yaw servo with a tilted rest off the hull's origin, a pitch servo under it
    /// with its own tilted rest off the yaw servo's origin, and a cube component under the pitch
    /// servo. Composed poses are filled the extraction's way. Every number is fixture data.
    fn nested_fixture() -> TankGeometry {
        let mut geometry = tilted_fixture();
        let cube = geometry.nodes.pop().expect("the cube");
        geometry.nodes.push(node(
            "Child",
            2,
            Vec3::new(-0.2, 0.4, -0.6),
            Quat::from_rotation_y(0.3) * Quat::from_rotation_z(-0.15),
        ));
        geometry.nodes.push(NodeGeometry {
            parent: Some(3),
            ..cube
        });
        for index in 1..geometry.nodes.len() {
            let parent = geometry.nodes[index].parent.unwrap();
            let (position, rotation) = (
                geometry.nodes[parent].root_position,
                geometry.nodes[parent].root_rotation,
            );
            let local = geometry.nodes[index].transform;
            geometry.nodes[index].root_position = position + rotation * local.translation;
            geometry.nodes[index].root_rotation = rotation * local.rotation;
        }
        geometry.by_name = geometry
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.name.clone(), index))
            .collect();
        geometry.ballistic_volumes = vec![4];
        geometry
    }

    /// The fixtures' cube, with each node that `moved` names moved so.
    fn the_box(geometry: &TankGeometry, moved: impl Fn(&str) -> Option<Moved>) -> ComponentShape {
        let index = geometry.by_name["Box"];
        let mut shape = ComponentShape::none();
        shape.add(
            &geometry.nodes[index],
            recorded_nodes(geometry, moved)[index],
        );
        shape
    }

    /// A parent yaw servo and a child pitch servo turned together, both with tilted rests: each
    /// vertex is the child's turn about its rest frame, then the parent's about its own, so a
    /// posing that drops either turn, or composes them in the wrong order, misses.
    #[test]
    fn nested_servos_compose_parent_yaw_and_child_pitch() {
        let geometry = nested_fixture();
        let (yaw, pitch) = (0.5_f32, -0.35_f32);
        let before = the_box(&geometry, |_| None);
        let after = the_box(&geometry, |name| match name {
            "Servo" => Some(Moved::Turned(ServoRole::Yaw, yaw)),
            "Child" => Some(Moved::Turned(ServoRole::Pitch, pitch)),
            _ => None,
        });
        for (a, b) in before.positions.iter().zip(&after.positions) {
            let child = expected(&geometry, 3, ServoRole::Pitch, pitch, *a);
            let want = expected(&geometry, 2, ServoRole::Yaw, yaw, child);
            assert!(
                b.distance(want) < VERTEX_TOL_M,
                "{a} drawn at {b}, expected {want}"
            );
        }
    }

    /// On a servo with a tilted rest, off its parent's origin, every role at a positive and a
    /// negative angle draws each vertex where the independent expectation puts it.
    #[test]
    fn a_tilted_servo_turns_about_its_own_axis_and_origin() {
        let geometry = tilted_fixture();
        let before = the_box(&geometry, |_| None);
        for role in [ServoRole::Yaw, ServoRole::Pitch] {
            for angle in [0.6_f32, -0.4] {
                let after = the_box(&geometry, |name| {
                    (name == "Servo").then_some(Moved::Turned(role, angle))
                });
                for (a, b) in before.positions.iter().zip(&after.positions) {
                    let want = expected(&geometry, 2, role, angle, *a);
                    assert!(
                        b.distance(want) < VERTEX_TOL_M,
                        "{angle} rad: {a} drawn at {b}, expected {want}"
                    );
                    assert!(b.distance(*a) > 0.01, "{angle} rad: {a} did not move");
                }
            }
        }
    }
}
