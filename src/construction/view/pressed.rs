//! Thin wood that a track presses flat, for good (`assets/shaders/construction_pressed.wesl`): the rods and stakes of
//! a felled fence, the twigs of a felled crown. VIEW ONLY: each machine presses what its own tracks are drawn over.
//!
//! THE MARK IS THE PIECE'S. A sole is written into the piece it is laid on, in the piece's own frame, when it is laid
//! ([`SoleLaid`]). So a mark on the ground from before the fall presses nothing, a piece that is pushed on takes what
//! was pressed with it, and only a piece that a sole has been on costs anything: a table of a few kB and a material
//! of its own.
//!
//! A piece that breaks in two loses its marks: what its halves show is new wood. A fence panel is one chunk and never
//! does; a tree can.

use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use bevy::render::render_resource::{ShaderType, encase};
use bevy::render::storage::ShaderBuffer;

use super::{Block, Piece, PieceDressed, SurfaceStores};
use crate::construction::ConstructionKind;
use crate::construction::breakage::Breakage;
use crate::construction_surface::ConstructionMaterial;
use crate::vfx::construction_pressed;

/// Whether the drawn belt rides `block` of `kind`, or presses it into the ground and lies on that.
pub(super) fn rides(kind: &ConstructionKind, block: &Block) -> bool {
    let thick = || {
        let (_, low, high) = block.thinnest();
        high - low >= construction_pressed().thin_m
    };
    kind.dressing().brings().is_none() || thick()
}

/// The step from node to node of a piece's table, m. Resolution: a shoe is longer than that, and laid beside the
/// one before.
const STEP_M: f32 = 0.08;

/// What a node no sole has been on holds: lower than any ground a drawn piece reaches.
const NO_SOLE: f32 = -1.0e4;

/// How much nearer the ground must come under the wood for a node to hold that instead, m. Resolution: one sole laid
/// beside another lies about as high.
const NEARER_M: f32 = 0.02;

/// The cosine of the turn, 45 degrees, past which a piece's table begins anew. Resolution: short of it, wood 20 cm over
/// the ground is pressed up to 20 cm beside the track; a smaller turn would lose the marks of a trunk that a tank rolls.
const TURNED_OVER: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// A shoe's sole as a track lays its print, world metres: a rectangle seen from above, leaning as the ground does.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct SoleLaid {
    pub(crate) middle: Vec3,
    /// From the middle to the middle of a side, along the ground.
    pub(crate) across: Vec3,
    pub(crate) along: Vec3,
}

impl SoleLaid {
    /// It in the frame of a mesh drawn at the rigid `pose`.
    fn seen_from(&self, pose: &Transform) -> Self {
        let to_mesh = pose.rotation.inverse();
        Self {
            middle: to_mesh * (self.middle - pose.translation),
            across: to_mesh * self.across,
            along: to_mesh * self.along,
        }
    }
}

/// The ground under each sole that has been on a piece, in the frame of the piece's mesh. A node keeps the ground that
/// came nearest under the wood: a track that a piece still falls over lies far below it.
#[derive(Component)]
pub(super) struct Pressed {
    table: Table,
    /// `table` as the piece's material reads it.
    pub(super) buffer: Handle<ShaderBuffer>,
}

/// `Pressed` of the shader, which says what each field is; the look's are [`construction_pressed`]'s.
#[derive(ShaderType, Clone, Debug, Default)]
struct Table {
    first: Vec3,
    step: f32,
    x: Vec3,
    no_sole: f32,
    up: Vec3,
    reach: f32,
    mud_linear: Vec3,
    whole_to: f32,
    nodes: UVec2,
    flattened: f32,
    lies: f32,
    uneven: f32,
    aside: f32,
    crumple: f32,
    snap: f32,
    gap: f32,
    rods_gone: f32,
    limbs_gone: f32,
    twigs_gone: f32,
    twig_snap: f32,
    mud: f32,
    mud_uneven: f32,
    mud_patch: f32,
    #[shader(size(runtime))]
    ground_then_thin: Vec<f32>,
}

/// The table of a piece that no sole has been on.
pub(crate) fn no_soles() -> ShaderBuffer {
    Table::default().written()
}

impl Table {
    /// Of a piece whose mesh fills `bounds` and stands `up` that way, both in the mesh's frame; `thin` says of each of
    /// its chunks whether it is pressed.
    fn new(bounds: &Aabb, up: Vec3, thin: impl Iterator<Item = bool>) -> Self {
        let half = Vec3::from(bounds.half_extents);
        let longest = [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z]
            .map(|side| side.reject_from_normalized(up))
            .into_iter()
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .expect("three sides");
        let x = longest
            .try_normalize()
            .unwrap_or_else(|| up.any_orthonormal_vector());
        let z = up.cross(x);
        // A step more than the mesh fills, as trodden wood is pushed aside.
        let reach = Vec2::new(x.abs().dot(half), z.abs().dot(half)) + STEP_M;
        let nodes = (2.0 * reach / STEP_M).ceil().as_uvec2() + 1;
        let look = construction_pressed();
        Self {
            first: Vec3::from(bounds.center) - x * reach.x - z * reach.y,
            step: STEP_M,
            x,
            no_sole: NO_SOLE,
            up,
            reach: look.reach_m,
            mud_linear: look.mud_linear,
            whole_to: look.whole_to_m,
            nodes,
            flattened: look.flattened,
            lies: look.lies_m,
            uneven: look.uneven_m,
            aside: look.aside_m,
            crumple: look.crumple_m,
            snap: look.snap_m,
            gap: look.gap_m,
            rods_gone: look.rods_gone,
            limbs_gone: look.limbs_gone,
            twigs_gone: look.twigs_gone,
            twig_snap: look.twig_snap_m,
            mud: look.mud,
            mud_uneven: look.mud_uneven,
            mud_patch: look.mud_patch_m,
            ground_then_thin: std::iter::repeat_n(NO_SOLE, (nodes.x * nodes.y) as usize)
                .chain(thin.map(|thin| if thin { 1.0 } else { 0.0 }))
                .collect(),
        }
    }

    fn written(&self) -> ShaderBuffer {
        let mut bytes = encase::StorageBuffer::new(Vec::<u8>::new());
        (bytes.write(self)).expect("a vector grows to what is written");
        ShaderBuffer::from(bytes.into_inner())
    }

    /// Write `sole`, in the mesh's frame; whether that changed a node.
    fn press(&mut self, sole: &SoleLaid) -> bool {
        let z = self.up.cross(self.x);
        let flat = |v: Vec3| Vec2::new(v.dot(self.x), v.dot(z));
        let from_first = sole.middle - self.first;
        let (middle, across, along) = (flat(from_first), flat(sole.across), flat(sole.along));
        let reach = across.abs() + along.abs();
        let node = |at: Vec2| (at / STEP_M).max(Vec2::ZERO).as_uvec2();
        let low = node(middle - reach + STEP_M);
        let high = node(middle + reach).min(self.nodes - 1);
        let mut fresh = false;
        for row in low.y..=high.y {
            for column in low.x..=high.x {
                let off = Vec2::new(column as f32, row as f32) * STEP_M - middle;
                let share = |half: Vec2| off.dot(half) / half.length_squared().max(1e-9);
                let (s, t) = (share(across), share(along));
                let ground = &mut self.ground_then_thin[(row * self.nodes.x + column) as usize];
                let on = from_first + s * sole.across + t * sole.along;
                let height = on.dot(self.up);
                if s.abs() <= 1.0 && t.abs() <= 1.0 && height > *ground + NEARER_M {
                    *ground = height;
                    fresh = true;
                }
            }
        }
        fresh
    }
}

/// Write the soles laid since the last run into the shown pieces they are laid on.
pub(super) fn press(
    mut laid: MessageReader<SoleLaid>,
    mut pieces: Query<(
        Entity,
        &Transform,
        &Piece,
        &PieceDressed,
        &Visibility,
        Option<&mut Pressed>,
    )>,
    // Bounds come with the first frame a mesh is drawn, and an empty mesh has none.
    mut views: Query<(&Aabb, &mut MeshMaterial3d<ConstructionMaterial>)>,
    constructions: Query<&Breakage>,
    mut stores: SurfaceStores,
    mut commands: Commands,
) {
    let laid: Vec<SoleLaid> = laid.read().copied().collect();
    if laid.is_empty() {
        return;
    }
    let reach_m = construction_pressed().reach_m;
    for (entity, pose, piece, dressed, visibility, held) in &mut pieces {
        let Ok(Breakage { kind, .. }) = constructions.get(dressed.construction) else {
            continue; // Its construction has despawned.
        };
        if kind.dressing().brings().is_none() || *visibility == Visibility::Hidden {
            continue;
        }
        let Ok((bounds, mut worn)) = views.get_mut(dressed.view) else {
            continue;
        };
        let middle = pose.transform_point(bounds.center.into());
        let reach = Vec3::from(bounds.half_extents).length();
        let near = |sole: &SoleLaid| {
            let off = (sole.middle - middle).xz().length();
            off <= reach + sole.across.length() + sole.along.length()
                && middle.y - reach <= sole.middle.y + reach_m
        };
        let mut near = laid.iter().filter(|&sole| near(sole)).peekable();
        if near.peek().is_none() {
            continue;
        }
        let up = pose.rotation.inverse() * Vec3::Y;
        let mut table = match &held {
            Some(held) if held.table.up.dot(up) > TURNED_OVER => held.table.clone(),
            _ => {
                let blocks = (piece.chunks.iter()).map(|&c| &kind.layout.blocks[usize::from(c)]);
                Table::new(bounds, up, blocks.map(|block| !rides(kind, block)))
            }
        };
        let mut fresh = false;
        for sole in near {
            fresh |= table.press(&sole.seen_from(pose));
        }
        if !fresh {
            continue;
        }
        let buffers =
            (stores.buffers.as_mut()).expect("made beside the `Look` that a dressed piece wears");
        if let Some(mut held) = held {
            // The material binds it already.
            *(buffers.get_mut(&held.buffer)).expect("its piece holds it") = table.written();
            held.table = table;
            continue;
        }
        let buffer = buffers.add(table.written());
        let own = Pressed { table, buffer };
        stores.press(&mut worn.0, &own);
        commands.entity(entity).insert(own);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Leaf, crowned, shared_look};
    use super::*;
    use crate::construction::tests::shipped_house;

    /// THE WOOD LIES WHERE THE GROUND IS: a node holds the ground's height where a sole lies over it, and nothing
    /// beside the sole, whichever way the piece fell and the ground leans. The shader puts the wood there and crushes
    /// it nowhere else. Mutants: the sole in world axes; Z the other way round, and a track runs across the piece at
    /// another place than on the ground.
    #[test]
    fn a_node_holds_the_ground_where_a_sole_lies_over_it() {
        // FIXTURE: a felled panel, and a shoe laid askew on ground that leans.
        let bounds = Aabb {
            center: Vec3::new(0.1, 0.6, 0.2).into(),
            half_extents: Vec3::new(1.5, 0.6, 0.03).into(),
        };
        let fell = Quat::from_rotation_y(0.7) * Quat::from_rotation_x(1.5);
        let pose = Transform::from_xyz(20.0, 3.0, -7.0).with_rotation(fell);
        let sole = SoleLaid {
            middle: pose.transform_point(bounds.center.into()) + Vec3::new(0.3, -0.1, 0.1),
            across: Quat::from_rotation_y(0.4) * Vec3::new(0.36, 0.04, 0.0),
            along: Quat::from_rotation_y(0.4) * Vec3::new(0.0, -0.01, 0.2),
        };
        let mut table = Table::new(&bounds, fell.inverse() * Vec3::Y, [true].into_iter());
        assert!(table.press(&sole.seen_from(&pose)));
        let z = table.up.cross(table.x);
        let mut under = 0;
        let nodes = (table.nodes.x * table.nodes.y) as usize;
        for (k, &ground) in table.ground_then_thin[..nodes].iter().enumerate() {
            let (column, row) = (k as u32 % table.nodes.x, k as u32 / table.nodes.x);
            let level = (column as f32 * table.x + row as f32 * z) * STEP_M;
            let at = pose.transform_point(table.first + level);
            // The share of each half of the sole at which it lies plumb over or under the node.
            let off = (at - sole.middle).xz();
            let sides = Mat2::from_cols(sole.across.xz(), sole.along.xz());
            let share = sides.inverse() * off;
            let from_edge = share.abs().max_element() - 1.0;
            if from_edge.abs() < 1e-3 {
                continue; // Rounding decides.
            }
            if from_edge > 0.0 {
                assert_eq!(ground, NO_SOLE, "beside the sole, at {share}");
                continue;
            }
            under += 1;
            let due = sole.middle + share.x * sole.across + share.y * sole.along;
            let held = pose.transform_point(table.first + level + ground * table.up);
            assert!(held.distance(due) < 1e-4, "{held} on ground at {due}");
        }
        assert!(under > 20, "the shoe lies on the panel: {under} nodes");
    }

    /// A TRACK PRESSES WHAT IS THIN, WHICHEVER WAY IT STANDS, AND RIDES THE REST: the belt lies on the ground through a
    /// fence that leans in its asset, as its shoes lay no print from on top of it, and on a log it does not. Mutant: the
    /// least side of the box about it, 25 cm of a web of 3.
    #[test]
    fn what_a_track_presses_is_thin_whichever_way_it_stands() {
        let house = shipped_house();
        let (tree, _) = crowned((*house).clone(), Leaf::Kite, &[0]);
        let thin_m = construction_pressed().thin_m;
        let leaning = |thick: f32| {
            let half = Vec3::new(0.8, 0.6, 0.5 * thick);
            let corner = |k: u32| {
                let side = |bit: u32| if k >> bit & 1 == 1 { 1.0 } else { -1.0 };
                Quat::from_rotation_x(0.2) * (half * Vec3::new(side(0), side(1), side(2)))
            };
            Block::hull((0..8).map(corner).collect()).expect("a box is solid")
        };
        assert!(!rides(&tree, &leaning(0.6 * thin_m)));
        assert!(rides(&tree, &leaning(1.4 * thin_m)));
        assert!(rides(&house, &leaning(0.6 * thin_m)), "no wood");
    }

    /// ONLY THIN WOOD UNDER A SOLE IS PRESSED, AND FOR GOOD: a felled crown under a track wears one material of its own,
    /// and what a later sole presses comes to what was; another crown out of reach and a wall's rubble under the same
    /// track wear what all of their kind wear. Each material of its own is a draw of its own. AND ONCE IT LIES IT IS
    /// PRESSED AS ANY THAT LIES, though the track was beside it while it fell. Mutants: every piece near a track gets a
    /// material; a table begun anew with every sole, or never; a node that keeps the first ground, metres under a crown
    /// that still leans.
    #[test]
    fn only_thin_wood_under_a_sole_is_pressed_and_for_good() {
        let mut world = World::new();
        let shared = shared_look(&mut world);
        world.init_resource::<Messages<SoleLaid>>();
        let house = shipped_house();
        let (tree, _) = crowned((*house).clone(), Leaf::Kite, &[0]);
        // FIXTURE: pieces of 2 m by 2 m, 0.4 m high as they lie, and how one falls about its edge.
        let bounds = Aabb {
            center: Vec3::Z.into(),
            half_extents: Vec3::new(1.0, 0.2, 1.0).into(),
        };
        let leaning =
            |by: f32| Transform::from_xyz(0.0, 0.2, 0.0).with_rotation(Quat::from_rotation_x(-by));
        let mut piece = |kind: std::sync::Arc<ConstructionKind>, pose: Transform| {
            let root = world.spawn(Breakage::new(kind, 0)).id();
            let piece = super::super::spawn_drawn_piece(&mut world, root, 0, (Vec3::ZERO, pose));
            let view = world.get::<PieceDressed>(piece).unwrap().view;
            (world.entity_mut(view)).insert((bounds, MeshMaterial3d(shared.clone())));
            (piece, view)
        };
        let tree = std::sync::Arc::new(tree);
        let falls = piece(tree.clone(), leaning(1.4));
        let away = piece(tree, Transform::from_xyz(50.0, 0.2, 0.0));
        let rubble = piece(house, leaning(0.0));
        let mut schedule = Schedule::default();
        schedule.add_systems(press);
        let sole = |x: f32, z: f32| SoleLaid {
            middle: Vec3::new(x, 0.0, z),
            across: Vec3::X * 0.3,
            along: Vec3::Z * 0.22,
        };
        let mut lay = |world: &mut World, leans: f32, soles: [SoleLaid; 2]| {
            *world.get_mut::<Transform>(falls.0).unwrap() = leaning(leans);
            for sole in soles {
                world.write_message(sole);
            }
            schedule.run(world);
        };
        let worn = |world: &World, view: Entity| {
            (world
                .get::<MeshMaterial3d<ConstructionMaterial>>(view)
                .unwrap()
                .0)
                .clone()
        };
        // While it falls, under all of it: nearly upright, then nearly down.
        lay(&mut world, 1.4, [sole(-0.6, 0.1), sole(0.6, 0.1)]);
        lay(&mut world, 0.6, [sole(-0.6, 1.4), sole(0.6, 1.4)]);
        let own = worn(&world, falls.1);
        assert_ne!(own, shared);
        let (first, second) = (
            [sole(-0.6, 0.5), sole(-0.6, 1.4)],
            [sole(0.6, 0.5), sole(0.6, 1.4)],
        );
        lay(&mut world, 0.0, first);
        lay(&mut world, 0.0, second);
        let table = &world
            .get::<Pressed>(falls.0)
            .expect("soles are on it")
            .table;
        for sole in first.into_iter().chain(second) {
            let at = sole.seen_from(&leaning(0.0)).middle - table.first;
            let z = table.up.cross(table.x);
            let node = (Vec2::new(at.dot(table.x), at.dot(z)) / STEP_M)
                .round()
                .as_uvec2();
            let ground = table.ground_then_thin[(node.y * table.nodes.x + node.x) as usize];
            let level = (node.x as f32 * table.x + node.y as f32 * z) * STEP_M;
            let held = leaning(0.0).transform_point(table.first + level + ground * table.up);
            assert!(held.distance(sole.middle) < STEP_M, "{held} for {sole:?}");
        }
        assert_eq!(
            worn(&world, falls.1),
            own,
            "it is written into what it wears"
        );
        for (piece, view) in [away, rubble] {
            assert_eq!(worn(&world, view), shared);
            assert!(world.get::<Pressed>(piece).is_none());
        }
    }
}
