//! A struck tank's component shapes, resolved by name from its [`Kind`]: the record names a
//! component and this module answers with its real mesh.
//!
//! The source is the one the sim builds its trimesh colliders from: the kind's geometry, extracted
//! from its sim artifact (`<id>.sim.glb`, beside `<id>.tank.ron`), whose ballistic primitives are
//! the component volumes, triangle for triangle, and the shells of its racks
//! ([`crate::tank::stowed`]). A shape is stated in the record's frame (the hull node's, the rig
//! contract's `Hull`), with the tank as it stood in the record ([`Stance`]): every servo the tank
//! file declares turned to its angle, its node's local rotation [`servo_pose`] of its authored rest,
//! exactly as the sim poses it, every recoiling barrel as far back, every breech block shut or open,
//! and every node under one following.
//! Generic over any tank file; nothing here names a vehicle.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

use bevy::asset::RenderAssetUsages;
use bevy::math::Affine3A;
use bevy::math::Vec3Swizzles;
use bevy::mesh::{Mesh, PrimitiveTopology};
use bevy::prelude::*;

use avian3d::parry::query::{Ray, RayCast, RayCullingMode};
use avian3d::parry::shape::TriMesh;

use crate::bake::{MeshGeometry, NodeGeometry, TankGeometry};
use crate::damage_cam::{PenetrationReport, Stance};
use crate::kind::Kind;
use crate::shooting::BACK;
use crate::spec::{ComponentSpec, TankSpec, VolumeSpec};
use crate::substances::Matter;
use crate::tank::stowed::{StowedShell, StowedShells};
use crate::tank::{ServoRole, servo_pose};

/// The node every tank file's rig names its hull: the record's frame.
const HULL_NODE: &str = "Hull";

/// Resolution: the cell [`ComponentShape::mean_face`] counts by, a fifth of a forearm, so that a
/// crew station's face comes out within a few hundredths of itself.
const FACE_CELL_M: f32 = 0.02;

/// One component's real shape: its triangles in the record's frame.
#[derive(Clone, Debug)]
pub struct ComponentShape {
    pub positions: Vec<Vec3>,
    pub indices: Vec<u32>,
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
    pub fn bounds(&self) -> (Vec3, Vec3) {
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
    pub fn mean_face(&self) -> f32 {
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
    pub fn center(&self) -> Vec3 {
        let (lo, hi) = self.bounds();
        0.5 * (lo + hi)
    }

    /// The shape as a render mesh, normals computed per face.
    pub fn mesh(&self) -> Mesh {
        let mut positions = Vec::with_capacity(self.indices.len());
        for index in &self.indices {
            positions.push(self.positions[*index as usize].to_array());
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_computed_normals()
    }
}

/// The shells of a tank's racks, by the places' numbers, each as a render mesh in the coordinates
/// of the node that carries it.
pub(crate) fn shell_meshes(
    stowed: &StowedShells,
) -> impl ExactSizeIterator<Item = (&StowedShell, Mesh)> {
    stowed.shells().iter().map(|shell| {
        let body = stowed.mesh(shell);
        let shape = ComponentShape {
            positions: (body.positions.iter())
                .map(|p| shell.stands.transform_point(Vec3::from(*p)))
                .collect(),
            indices: body.indices.clone(),
        };
        (shell, shape.mesh())
    })
}

/// A shell in its place, for [`TankShapes`]: whether it `met` the record's shot.
struct Shell<'a> {
    name: &'a str,
    on: &'a str,
    stands: Transform,
    mesh: &'a MeshGeometry,
    met: bool,
}

/// Every component and stowed shell of a tank by name, posed for one record, the whole tank's
/// bounds, and its hard bodies.
#[derive(Clone, Debug, Default)]
pub struct TankShapes {
    by_name: HashMap<String, ComponentShape>,
    /// The low and high corners, in the record's frame, of every ballistic primitive of every node
    /// (armour and components alike) as posed; `None` when the geometry holds none.
    bounds: Option<(Vec3, Vec3)>,
    hard: Option<Arc<HardBodies>>,
    /// Its crew stations' mean face at rest ([`Kind::crew_face`]).
    crew_face: Option<f32>,
}

/// Every hard ballistic primitive of a tank, posed for one record, as one triangle mesh: the
/// bodies a field's direction is stopped by, at the first it enters
/// (`ballistics::resolve::field_direction`), which a witness never is. Each primitive is one body, a closed shell wound outward (the manifold
/// gate's certificate), so a line enters a body through a face it meets head-on
/// (`normal · direction < 0`) and leaves it through one it meets from behind. The mesh's bounding
/// volume hierarchy is built on the first cast, so shapes that are never cast against cost none.
pub struct HardBodies {
    vertices: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    mesh: OnceLock<Option<TriMesh>>,
}

impl HardBodies {
    /// The bodies of `triangles` over `vertices` (record frame).
    pub fn new(vertices: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Self {
        Self {
            vertices,
            triangles,
            mesh: OnceLock::new(),
        }
    }

    /// The bodies' mesh; `None` only for a tank with no hard body, which stops no direction.
    fn mesh(&self) -> Option<&TriMesh> {
        self.mesh
            .get_or_init(|| {
                (!self.triangles.is_empty()).then(|| {
                    TriMesh::new(self.vertices.clone(), self.triangles.clone()).expect(
                        "the game's damage-model view: certified hard bodies (closed outward \
                         shells over in-range indices) build a triangle mesh",
                    )
                })
            })
            .as_ref()
    }

    /// Every body's vertices (record frame).
    pub fn vertices(&self) -> &[Vec3] {
        &self.vertices
    }

    /// Every body's triangles, wound outward, over [`Self::vertices`].
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// Where the line from `origin` along unit `direction` first meets a face within `reach` (m
    /// along it): of the faces `culling` keeps, every face for `None`.
    pub fn cast(
        &self,
        origin: Vec3,
        direction: Vec3,
        reach: f32,
        culling: Option<RayCullingMode>,
    ) -> Option<f32> {
        let mesh = self.mesh()?;
        let ray = Ray::new(origin, direction);
        match culling {
            Some(culling) => mesh
                .cast_local_ray_with_culling(&ray, reach, culling)
                .map(|hit| hit.time_of_impact),
            None => mesh.cast_local_ray(&ray, reach, false),
        }
    }
}

impl std::fmt::Debug for HardBodies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HardBodies")
            .field("triangles", &self.triangles.len())
            .finish_non_exhaustive()
    }
}

impl TankShapes {
    /// The tank of `kind` as the shot of `report` met it: standing as the record has it, and
    /// of its shells those the record names, the only ones it says stood in a field's way.
    pub(crate) fn met(kind: &Kind, report: &PenetrationReport) -> Self {
        Self::with(kind, &report.stance, |shell| {
            report.component(shell).is_some()
        })
    }

    /// Every component's shape of a tank of `kind` that stands so; a servo or barrel `stance` does not
    /// name is at rest, which only a synthetic clip asks for (a simulated record names every declared
    /// one). Its hard bodies are the tank's own, no shell among them.
    pub(crate) fn of(kind: &Kind, stance: &Stance) -> Self {
        Self::with(kind, stance, |_| false)
    }

    /// [`Self::of`], with the shells `met` names among the hard bodies.
    fn with(kind: &Kind, stance: &Stance, met: impl Fn(&str) -> bool) -> Self {
        let spec = kind.sheet();
        let components = components(spec)
            .into_iter()
            .map(|(name, node, _)| (name, node));
        let stowed = kind.body().stowed();
        let shells = stowed.shells().iter().map(|shell| Shell {
            name: &shell.name,
            on: &shell.on,
            stands: shell.stands,
            mesh: stowed.mesh(shell),
            met: met(&shell.name),
        });
        let posed = Self::posed(kind.body().geometry(), components, shells, |name| {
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
        });
        Self {
            crew_face: kind.crew_face(),
            ..posed
        }
    }

    /// The shapes of `components`, each named beside every node it is on, and of `shells`, with each
    /// node that `moved` names moved so.
    fn posed<'a>(
        geometry: &TankGeometry,
        components: impl IntoIterator<Item = (&'a str, &'a str)>,
        shells: impl IntoIterator<Item = Shell<'a>>,
        moved: impl Fn(&str) -> Option<Moved>,
    ) -> Self {
        let poses = posed_nodes(geometry, moved);
        let hull_from_root = geometry
            .by_name
            .get(HULL_NODE)
            .map_or(Affine3A::IDENTITY, |&hull| poses[hull].inverse());
        let mut bounds: Option<(Vec3, Vec3)> = None;
        let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
        let mut stand = |posed: Vec<Vec3>, indices: &[u32]| {
            let base = vertices.len() as u32;
            vertices.extend(posed);
            for t in indices.as_chunks::<3>().0 {
                triangles.push([base + t[0], base + t[1], base + t[2]]);
            }
        };
        for (pose, node) in poses.iter().zip(&geometry.nodes) {
            let to_record = hull_from_root * *pose;
            for primitive in &node.primitives {
                let Some(substance) = &primitive.substance else {
                    continue;
                };
                let posed: Vec<Vec3> = primitive
                    .positions
                    .iter()
                    .map(|p| to_record.transform_point3(Vec3::from(*p)))
                    .collect();
                for &p in &posed {
                    bounds = Some(bounds.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))));
                }
                if matches!(substance.matter, Matter::Witness) {
                    continue;
                }
                stand(posed, &primitive.indices);
            }
        }
        let mut by_name = HashMap::new();
        for shell in shells {
            let on = poses[geometry.by_name[shell.on]];
            let to_record = hull_from_root * on * shell.stands.compute_affine();
            let shape = ComponentShape {
                positions: (shell.mesh.positions.iter())
                    .map(|p| to_record.transform_point3(Vec3::from(*p)))
                    .collect(),
                indices: shell.mesh.indices.clone(),
            };
            if shell.met {
                stand(shape.positions.clone(), &shape.indices);
            }
            by_name.insert(shell.name.to_owned(), shape);
        }
        let hard = (!triangles.is_empty()).then(|| Arc::new(HardBodies::new(vertices, triangles)));
        for (name, node) in components {
            let index = component_node(geometry, node);
            let to_record = hull_from_root * poses[index];
            let shape = (by_name.entry(name.to_owned())).or_insert_with(ComponentShape::none);
            shape.add(&geometry.nodes[index], to_record);
        }
        Self {
            by_name,
            bounds,
            hard,
            crew_face: None,
        }
    }

    /// The tank's hard bodies as posed; `None` when the geometry holds none.
    pub fn hard(&self) -> Option<&Arc<HardBodies>> {
        self.hard.as_ref()
    }

    /// The whole tank's bounds in the record's frame, low and high corners: every ballistic
    /// primitive, posed.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.bounds
    }

    /// Its crew stations' mean face (m², [`Kind::crew_face`]): read at rest, so the same at every pose;
    /// `None` for a tank with no crew station, and for shapes read from no tank.
    pub fn crew_face(&self) -> Option<f32> {
        self.crew_face
    }

    /// The shape of the component the record names `name`.
    pub fn get(&self, name: &str) -> Option<&ComponentShape> {
        self.by_name.get(name)
    }

    /// Every component's name and shape, in no particular order.
    #[cfg(test)]
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ComponentShape)> {
        self.by_name
            .iter()
            .map(|(name, shape)| (name.as_str(), shape))
    }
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
    let poses = posed_nodes(geometry, |_| None);
    let hull_from_root = geometry
        .by_name
        .get(HULL_NODE)
        .map_or(Affine3A::IDENTITY, |&hull| poses[hull].inverse());
    // Summed in the names' order: a hash map's order moves the last bit from call to call.
    let mut stations: BTreeMap<&str, ComponentShape> = BTreeMap::new();
    for (name, node, _) in
        (components(spec).into_iter()).filter(|(.., component)| component.crew.is_some())
    {
        let index = component_node(geometry, node);
        let shape = stations.entry(name).or_insert_with(ComponentShape::none);
        shape.add(&geometry.nodes[index], hull_from_root * poses[index]);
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
    use crate::bake::{NodeGeometry, PrimitiveSubstance};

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
        let hull = geometry
            .by_name
            .get(HULL_NODE)
            .map_or(Affine3A::IDENTITY, |&hull| {
                let node = &geometry.nodes[hull];
                Affine3A::from_rotation_translation(node.root_rotation, node.root_position)
            });
        let node = &geometry.nodes[servo];
        let frame = hull.inverse()
            * Affine3A::from_rotation_translation(node.root_rotation, node.root_position);
        let turn = Affine3A::from_quat(Quat::from_axis_angle(axis(role), angle));
        (frame * turn * frame.inverse()).transform_point3(rest)
    }

    /// The face of a crew station is what its shape covers, seen along the three axes: a box's is
    /// the mean of its faces, and a shape in two pieces counts neither the air between them nor
    /// twice what one hides of the other. The potency bands stand on it. Fixture: one box of 0.4 x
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
        let rest = TankShapes::of(kind, &Stance::default());
        for (name, volume) in &kind.sheet().volumes {
            if volume.component().is_none() {
                continue;
            }
            let shape = rest.get(name).unwrap_or_else(|| panic!("{name} resolves"));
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
        let rest = TankShapes::of(kind, &Stance::default());
        let mut carried = 0;
        for (servo_name, servo) in &kind.sheet().servos {
            let servo_index = geometry.by_name[servo_name];
            let posed = TankShapes::of(
                kind,
                &Stance {
                    servo_deg: [(servo_name.clone(), POSE_DEG)].into(),
                    ..default()
                },
            );
            for (name, volume) in &kind.sheet().volumes {
                if volume.component().is_none() {
                    continue;
                }
                let index = geometry.by_name[name];
                let carried_here = under(geometry, index, servo_index);
                carried += usize::from(carried_here);
                let (before, after) = (&rest.get(name).unwrap(), &posed.get(name).unwrap());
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
        let rest = TankShapes::of(kind, &Stance::default());
        let posed = TankShapes::of(kind, &stance);
        let mut carried = 0;
        for (name, node, _) in components(kind.sheet()) {
            let is_carried = under(geometry, geometry.by_name[node], on);
            carried += usize::from(is_carried);
            let want = if is_carried {
                BACK * BACK_M
            } else {
                Vec3::ZERO
            };
            let (before, after) = (rest.get(name).unwrap(), posed.get(name).unwrap());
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

    /// A parent yaw servo and a child pitch servo turned together, both with tilted rests: each
    /// vertex is the child's turn about its rest frame, then the parent's about its own, so a
    /// posing that drops either turn, or composes them in the wrong order, misses.
    #[test]
    fn nested_servos_compose_parent_yaw_and_child_pitch() {
        let geometry = nested_fixture();
        let (yaw, pitch) = (0.5_f32, -0.35_f32);
        let rest = TankShapes::posed(&geometry, [("Box", "Box")], [], |_| None);
        let posed = TankShapes::posed(&geometry, [("Box", "Box")], [], |name| match name {
            "Servo" => Some(Moved::Turned(ServoRole::Yaw, yaw)),
            "Child" => Some(Moved::Turned(ServoRole::Pitch, pitch)),
            _ => None,
        });
        let (before, after) = (rest.get("Box").unwrap(), posed.get("Box").unwrap());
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
        let rest = TankShapes::posed(&geometry, [("Box", "Box")], [], |_| None);
        for role in [ServoRole::Yaw, ServoRole::Pitch] {
            for angle in [0.6_f32, -0.4] {
                let posed = TankShapes::posed(&geometry, [("Box", "Box")], [], |name| {
                    (name == "Servo").then_some(Moved::Turned(role, angle))
                });
                let (before, after) = (rest.get("Box").unwrap(), posed.get("Box").unwrap());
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
