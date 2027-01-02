//! Crushed rubble in the world ([`super`], game state only): what its pours read and change there,
//! the surface pieces lie on, and the pressure under a hull.

use std::collections::BTreeMap;

use avian3d::parry::shape::{HeightField, HeightFieldCellStatus, HeightFieldFlags, SharedShape};
use avian3d::parry::utils::Array2;
use avian3d::prelude::*;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::system::SystemParam;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice};

use super::{Crush, Fill, Level, NODE, Room, Solid, TILE};
use crate::Layer;
use crate::avian_ext::contact_reduction::ReducibleContacts;
use crate::cost::stages::{Stage, Stages};
use crate::debris::DebrisPiece;
use crate::track::contact::rubble::RubbleQuery;
use crate::track::contact::{BeltStep, HullMotion};
use crate::track::terrain::TrackField;

/// Each tile's body, a static height field that loose pieces lie on.
#[derive(Resource, Default)]
struct Beds(HashMap<IVec2, Entity>);

/// The pours of one tick, and all they change.
#[derive(SystemParam)]
pub(crate) struct Pours<'w, 's> {
    fill: ResMut<'w, Fill>,
    beds: ResMut<'w, Beds>,
    field: Option<Res<'w, TrackField>>,
    solids: RubbleQuery<'w, 's>,
    spatial: SpatialQuery<'w, 's>,
    collider_of: Query<'w, 's, &'static ColliderOf>,
    sleeping: Query<'w, 's, (), With<Sleeping>>,
    stages: Option<Res<'w, Stages>>,
}

impl Pours<'_, '_> {
    /// Pours the rubble of `crushes`, each with the body that leaves for it, in their order: each
    /// solve reads the surface the last one left, and comes as far as that lets it. What room solids
    /// leave is read in parallel where each would come to on bare level ground; none of the bodies
    /// that leave takes any. Returns the level each stands to.
    pub(crate) fn pour(
        &mut self,
        crushes: &[(Entity, &Crush)],
        commands: &mut Commands,
    ) -> Vec<Level> {
        if crushes.is_empty() {
            return Vec::new();
        }
        let _fill = Stages::start(self.stages.as_deref(), Stage::Fill);
        let field = (self.field.as_deref().and_then(|field| field.field.as_ref()))
            .expect("a chunk crushed on the ground lies in a world that published its ground");
        let leaving: EntityHashSet = crushes.iter().map(|&(body, _)| body).collect();
        let solids = &self.solids;
        let ground = |at: Vec2| field.height_at(at);
        let about = |crush: &Crush, nodes: IRect| -> Vec<Solid> {
            let [low, high] = [nodes.min - 1, nodes.max + 1].map(|at| at.as_vec2() * NODE);
            let bounds = ColliderAabb::from_min_max(
                low.extend(f32::MIN).xzy(),
                high.extend(crush.top).xzy(),
            );
            (solids.within(bounds).into_iter())
                .map(|collider| solids.standing(collider))
                .filter(|(body, _)| !leaving.contains(body))
                .map(|(_, solid)| solid)
                .collect()
        };
        let rooms = crushes.par_chunk_map(ComputeTaskPool::get(), 1, |_, crushes| {
            let (_, crush) = crushes[0];
            let nodes = crush.nodes(crush.reach());
            let mut room = Room::default();
            room.read(nodes, &about(crush, nodes));
            room
        });
        let mut tiles = std::collections::BTreeSet::new();
        let mut levels = Vec::with_capacity(crushes.len());
        for ((_, crush), room) in crushes.iter().zip(rooms) {
            let raised = (self.fill).pour(crush, ground, room, |nodes| about(crush, nodes));
            levels.push(raised.level);
            tiles.extend(raised.beds.iter().map(IVec2::to_array));
            // Whatever sleeps over the cells that rose, at any height: a tank's belts reach below
            // its colliders.
            let over = ColliderAabb::from_min_max(
                raised.over.min.extend(f32::MIN).xzy(),
                raised.over.max.extend(f32::MAX).xzy(),
            );
            (self.spatial).aabb_intersections_with_aabb_callback(over, |collider| {
                if let Ok(&ColliderOf { body }) = self.collider_of.get(collider)
                    && self.sleeping.contains(body)
                {
                    commands.entity(body).try_remove::<Sleeping>();
                }
                true
            });
        }
        for tile in tiles.into_iter().map(IVec2::from) {
            let bed = *self.beds.0.entry(tile).or_insert_with(|| {
                let middle = (tile.as_vec2() + 0.5) * TILE as f32 * NODE;
                let at = middle.extend(0.0).xzy();
                let pose = (
                    Transform::from_translation(at),
                    Position(at),
                    Rotation::default(),
                );
                let layers = CollisionLayers::new([Layer::Fill], [Layer::Debris]);
                // A piece meets a triangle a cell, and rests on the outline of them all.
                let bed = (RigidBody::Static, ReducibleContacts, pose, layers);
                commands.spawn((bed, self.fill.friction)).id()
            });
            commands.entity(bed).insert(self.fill.bed(tile));
        }
        levels
    }
}

impl Fill {
    /// The surface pieces lie on over `tile`, about its middle at height 0. A cell with no rubble
    /// for them to lie on is left to the ground.
    fn bed(&self, tile: IVec2) -> Collider {
        let node = |x: i32, z: i32| tile * TILE + IVec2::new(x, z);
        let bed = |at: IVec2| self.matter.get(at).map(|node| node.bed);
        let side = TILE + 1;
        let beds: Vec<_> = (0..side * side)
            .map(|k| bed(node(k / side, k % side)))
            .collect();
        // A node no pour read bounds only removed cells.
        let any =
            *(beds.iter().flatten().next()).expect("a tile's bed changed at one of its nodes");
        let heights = beds.iter().map(|bed| bed.unwrap_or(any)).collect();
        // Column-major, rows along z, as `terrain_grid::heightfield_collider` holds it.
        let span = TILE as f32 * NODE;
        let mut field = HeightField::with_flags(
            Array2::new(side as usize, side as usize, heights),
            Vec3::new(span, 1.0, span),
            HeightFieldFlags::FIX_INTERNAL_EDGES,
        );
        for (x, z) in (0..TILE).flat_map(|x| (0..TILE).map(move |z| (x, z))) {
            let corners = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE].map(|by| {
                let at = node(x, z) + by;
                Some(bed(at)? > self.surface.nodes.get(at)?.ground)
            });
            // Every corner read, and one raised.
            if !(corners.iter().all(Option::is_some) && corners.contains(&Some(true))) {
                let removed = HeightFieldCellStatus::CELL_REMOVED;
                field.set_cell_status(z as usize, x as usize, removed);
            }
        }
        Collider::from(SharedShape::new(field))
    }
}

/// `Resolution`: how many steps the pressure under a body takes to end its overlap with rubble that
/// bears it. One step's pressure answers the last one's motion, so a stiffer one would ring: at two,
/// with the damping that ends the motion in one of them, each step is well inside what an explicit
/// step holds, the belts' springs beside it.
const SETTLES: f32 = 2.0;

/// Rubble bears on the undersides of a body that is no piece (a tank's hull and stops, a launched
/// turret): at each node, on what of the body lies lowest there.
///
/// It is firm up to the pressure it bears, and gives way at it. Firm is what a step can hold: the
/// nodes under a body share its mass between them, each stopping its share where it stands (its
/// effective mass there), so no mode of the body meets more than one share, whatever its shape. The
/// push is square to the face; along the level it is at most the face's own height in the rubble.
fn bear(
    fill: Res<Fill>,
    time: Res<Time>,
    mut bodies: Query<
        (
            Forces,
            &RigidBody,
            &RigidBodyColliders,
            &ComputedCenterOfMass,
            &ComputedMass,
            &ComputedAngularInertia,
        ),
        (Without<DebrisPiece>, Without<Sleeping>),
    >,
    shapes: Query<
        (&Collider, &Position, &Rotation, &CollisionLayers),
        (Without<Sensor>, Without<ColliderDisabled>),
    >,
    stages: Option<Res<Stages>>,
) {
    if fill.surface.is_empty() {
        return;
    }
    let _fill = Stages::start(stages.as_deref(), Stage::Fill);
    let settles = SETTLES * time.delta_secs();
    bodies
        .par_iter_mut()
        .for_each(|(mut forces, body, colliders, centre, mass, inertia)| {
            if !body.is_dynamic() {
                return;
            }
            // By node, the lowest underside and the way out of the rubble there.
            let mut met: BTreeMap<[i32; 2], (f32, Vec3)> = BTreeMap::new();
            // A sensor and a disabled collider meet nothing.
            for (shape, at, turn, layers) in shapes.iter_many(colliders).flatten() {
                if layers.memberships.has_all(Layer::Vehicle) {
                    fill.under(shape, at.0, turn.0, &mut met);
                }
            }
            if met.is_empty() {
                return;
            }
            let motion = HullMotion::of(&forces, centre.0);
            let inverse_inertia = inertia.rotated(forces.rotation()).inverse().to_mat3();
            let share = 1.0 / met.len() as f32;
            let mut forces = forces.non_waking();
            for ([x, z], (low, normal)) in met {
                let at = IVec2::new(x, z);
                let (Some(node), Some(matter)) = (fill.surface.nodes.get(at), fill.matter.get(at))
                else {
                    unreachable!("a body meets rubble at its nodes");
                };
                let deep = node.top() - low;
                let lean = (normal.xz() / normal.y).clamp_length_max(deep / NODE);
                let out = lean.extend(1.0).xzy();
                let point = (at.as_vec2() * NODE).extend(low).xzy();
                let arm = (point - motion.centre).cross(out);
                let yields = mass.inverse() * out.length_squared() + arm.dot(inverse_inertia * arm);
                let stop = deep / settles - 2.0 * motion.velocity_at(point).dot(out);
                let force = share * stop / (settles * yields);
                let most = matter.bears * NODE * NODE;
                forces.apply_force_at_point(out * force.clamp(0.0, most), point);
            }
        });
}

impl Fill {
    /// Adds to `met` each node where the convex `shape` at `at`, turned by `turn`, stands in the
    /// rubble, with its underside there where it is the lowest so far.
    fn under(
        &self,
        shape: &Collider,
        at: Vec3,
        turn: Quat,
        met: &mut BTreeMap<[i32; 2], (f32, Vec3)>,
    ) {
        let bounds = shape.aabb(at, turn, 0.0);
        let first = (bounds.min.xz() / NODE).ceil().as_ivec2();
        let last = (bounds.max.xz() / NODE).floor().as_ivec2();
        let mut solid = None;
        for z in first.y..=last.y {
            for x in first.x..=last.x {
                let at_node = IVec2::new(x, z);
                let Some(top) = (self.surface.nodes.get(at_node))
                    .filter(|node| node.top() > node.ground.max(bounds.min.y))
                    .map(|node| node.top())
                else {
                    continue;
                };
                let solid = solid.get_or_insert_with(|| Solid::of(shape, at, turn, false));
                let Some((low, _, normal)) = solid.upright(at_node.as_vec2() * NODE) else {
                    continue;
                };
                if low < top && met.get(&[x, z]).is_none_or(|&(lowest, _)| low < lowest) {
                    met.insert([x, z], (low, normal));
                }
            }
        }
    }
}

/// Mount the rubble, empty. The pours come from `crate::debris`.
pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Fill>()
        .init_resource::<Beds>()
        .add_systems(
            PhysicsSchedule,
            // The belts read what it sets (`track::contact`, Settle).
            bear.in_set(PhysicsStepSystems::Solver)
                .after(SolverSystems::PrepareJoints)
                .before(BeltStep)
                .before(SolverSystems::PrepareContactConstraints),
        );
}

/// A new match's world holds no rubble.
pub(crate) fn reconstruct(world: &mut World) {
    let Some(beds) = world
        .get_resource_mut::<Beds>()
        .map(|mut beds| std::mem::take(&mut *beds))
    else {
        return;
    };
    for bed in beds.0.into_values() {
        world.despawn(bed);
    }
    let bare = Fill::from_world(world);
    world.insert_resource(bare);
}
