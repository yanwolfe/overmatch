//! THROWAWAY, never to land: prices the planned contact shade before anything is baked (#523,
//! `.agents/scratch/contact-design-2-2026-12-27.md`, step 0). View only.
//!
//! What it draws costs what the plan would: one table of fixed size ([`GpuTank`], [`GpuBlock`]) with
//! the tanks drawn this frame, written whole every frame, and one 3D texture of the planned size
//! whose shade is made up. `assets/shaders/contact.wesl` reads both, at bindings 152 and 153, for the
//! ground, the tanks' surfaces and the belts. [`arm_at`] says which of them read it now.

use std::mem::{offset_of, size_of};
use std::sync::LazyLock;

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::storage::ShaderBuffer;

use crate::battle_mode::Lineup;
use crate::kind::Kind;
use crate::tank::TankViewReady;
use crate::track::side::Side;

/// 16 bytes of the table: every part of it is a whole number of these.
type Record = [u32; 4];

/// The shader's `Tank`: the rows that take a world position into the hull's and the turret node's
/// frames, then the blocks: hull, turret, ground, thrown turret's ground (never one here).
/// Slot 0 is no tank; its `blocks[0]` holds the bits of the readers that are on.
#[repr(C)]
#[allow(dead_code)]
struct GpuTank {
    hull: [[f32; 4]; 3],
    turret: [[f32; 4]; 3],
    blocks: [u32; 4],
}

/// The shader's `Block`: its low corner (m) in the frame it is fixed to, its cells per metre, its
/// size in cells, and its first texel. All in the block's own axes; the texture stacks them by
/// height.
#[repr(C)]
#[allow(dead_code)]
struct GpuBlock {
    low: [f32; 3],
    cells_per_m: f32,
    size: [f32; 3],
    pad_a: f32,
    offset: [f32; 3],
    pad_b: f32,
}

/// The table's cells along an axis of the world, `contact.wesl`'s `ACROSS`.
const ACROSS: usize = 128;
/// `contact.wesl`'s `CELLS_PER_M` is one over this.
const CELL_M: f32 = 4.0;
const SLOTS: usize = 64;

const RECORD: usize = size_of::<Record>();
const TANK_RECORDS: usize = size_of::<GpuTank>() / RECORD;
const BLOCK_RECORDS: usize = size_of::<GpuBlock>() / RECORD;
/// Records of the cells: two words each, 8 bytes.
const TANKS_AT: usize = ACROSS * ACROSS * 8 / RECORD;
const BLOCKS_AT: usize = TANKS_AT + SLOTS * TANK_RECORDS;

// WGSL's layout of the same structs: a `mat3x4<f32>` is three `vec4`s, size 48 and align 16; a
// `vec3<f32>` aligns to 16 and an `f32` after it takes its fourth lane.
const _: () = {
    assert!(size_of::<GpuTank>() == 112);
    assert!(offset_of!(GpuTank, turret) == 48);
    assert!(offset_of!(GpuTank, blocks) == 96);
    assert!(size_of::<GpuBlock>() == 48);
    assert!(offset_of!(GpuBlock, cells_per_m) == 12);
    assert!(offset_of!(GpuBlock, size) == 16);
    assert!(offset_of!(GpuBlock, offset) == 32);
    assert!(TANKS_AT * RECORD == 131_072);
    assert!(BLOCKS_AT * RECORD == 138_240);
    assert!(TANK_RECORDS == 7 && BLOCK_RECORDS == 3);
};

/// Seconds each arm draws for, on `Time<Real>`.
const ARM_S: f64 = 2.0;
/// The readers each arm switches on: off, the ground, the ground and the tanks, all with the belts.
/// `contact.wesl`'s `GROUND`, `TANKS` and `BELTS`.
const ARMS: [u32; 4] = [0, 1, 1 | 2, 1 | 2 | 4];

/// The arm drawn at `t`, the seconds of `Time<Real>` a row of the frame log is stamped with.
pub(crate) fn arm_at(t: f64) -> usize {
    (t / ARM_S) as usize % ARMS.len()
}

/// Cut A of the design (`OVERMATCH_CONTACT_CUT_A=1`): plates that stand still in the hull's or the
/// turret's frame are looked up from the rest position the surface already has.
pub(crate) fn cut_a() -> bool {
    static CUT: LazyLock<bool> = LazyLock::new(|| {
        crate::env_flag("OVERMATCH_CONTACT_CUT_A", false).unwrap_or_else(crate::refuse_start)
    });
    *CUT
}

/// The tag of a tank's part, as `contact.wesl` and `tank_surface.wesl` take it apart: its tank's
/// slot, whether it rides the turret, whether its rest frame is the hull's or the turret node's own,
/// and its row of the rest table.
pub(crate) fn part_tag(slot: u32, turret: bool, at_rest: bool, row: u32) -> u32 {
    assert!(row < 1 << 24, "a rest row fits the tag's 24 bits");
    slot << 26 | u32::from(turret) << 25 | u32::from(at_rest) << 24 | row
}

/// The place in the table of a root that shows a tank; 0 where none was free: it has no shade.
#[derive(Component)]
#[component(immutable)]
pub(crate) struct ContactSlot(pub(crate) u32);

/// The node of its view a tank's turret block goes with.
#[derive(Component)]
#[component(immutable)]
pub(crate) struct ContactTurret(pub(crate) Entity);

/// The blocks of one kind.
struct KindBlocks {
    id: String,
    /// Hull, turret, ground, none: [`GpuTank::blocks`].
    blocks: [u32; 4],
    /// The ground block's bounds in the hull's frame, m.
    ground: Bounds,
}

#[derive(Clone, Copy)]
struct Bounds {
    low: Vec3,
    high: Vec3,
}

impl Bounds {
    fn around(points: impl Iterator<Item = Vec3>) -> Self {
        let none = Self {
            low: Vec3::INFINITY,
            high: Vec3::NEG_INFINITY,
        };
        points.fold(none, |bounds, point| Self {
            low: bounds.low.min(point),
            high: bounds.high.max(point),
        })
    }
}

/// A block to be filled: its bounds and its cells per metre.
struct Planned {
    bounds: Bounds,
    cells_per_m: f32,
}

impl Planned {
    /// Its cells along each of its own axes.
    fn size(&self) -> UVec3 {
        ((self.bounds.high - self.bounds.low) * self.cells_per_m)
            .ceil()
            .as_uvec3()
    }
}

/// `kind`'s hull, turret and ground blocks, DERIVED from its colliders and belts. The margins make
/// them the sizes the design counted.
fn plan(kind: &Kind) -> [Planned; 3] {
    let geometry = kind.body().geometry();
    let turret = geometry.by_name[&kind.sheet().turret.node];
    let turns = |proxy: usize| {
        std::iter::successors(Some(proxy), |&node| geometry.nodes[node].parent)
            .any(|node| node == turret)
    };
    let points = |turning: bool| {
        (geometry.collision_proxies.iter())
            .filter(move |&&proxy| turns(proxy) == turning)
            .flat_map(move |&proxy| geometry.nodes[proxy].root_points())
    };
    let mut hull = Bounds::around(points(false));
    let gear = kind.running_gear().geometry();
    for side in Side::ALL {
        let [_, _, (outer, _)] = gear.grip_columns(side);
        hull.low.x = hull.low.x.min(outer);
        hull.high.x = hull.high.x.max(outer);
    }
    let rest_ground = -gear.hull_rest_y;
    hull.low.y = rest_ground;

    let node = &geometry.nodes[turret];
    let into_turret = node.root_rotation.inverse();
    let turret =
        Bounds::around(points(true).map(|point| into_turret * (point - node.root_position)));
    assert!(
        hull.low.is_finite() && turret.low.is_finite(),
        "{}: the hull and the turret both have colliders",
        kind.file()
    );
    let grown = |bounds: Bounds, by: Vec3| Bounds {
        low: bounds.low - by,
        high: bounds.high + by,
    };
    let past = Vec3::new(3.5, 0.0, 3.5);
    let ground = Bounds {
        low: (hull.low - past).with_y(rest_ground - 2.0),
        high: (hull.high + past).with_y(rest_ground + 1.6),
    };
    [
        Planned {
            bounds: grown(hull, Vec3::new(0.1, 0.25, 0.4)),
            cells_per_m: 20.0,
        },
        Planned {
            bounds: grown(turret, Vec3::splat(0.15)),
            cells_per_m: 20.0,
        },
        Planned {
            bounds: ground,
            cells_per_m: 5.0,
        },
    ]
}

/// The table, the texture and who holds which slot. Its handles are empty until [`lay`] has run,
/// which only a composition that shows tanks mounts.
#[derive(Resource, Default)]
pub(crate) struct ContactShade {
    pub(crate) table: Handle<ShaderBuffer>,
    pub(crate) texture: Handle<Image>,
    kinds: Vec<KindBlocks>,
    /// The table's last records, which no frame changes.
    blocks: Vec<Record>,
    /// Who holds each slot; empty until the first is lent.
    slots: Vec<Option<Entity>>,
}

impl ContactShade {
    /// The slot of `root`: the one it holds, or the first free one.
    pub(crate) fn lend(&mut self, root: Entity) -> ContactSlot {
        self.slots.resize(SLOTS, None);
        let held = |of: Option<Entity>| (1..SLOTS).find(|&slot| self.slots[slot] == of);
        let slot = held(Some(root)).or_else(|| held(None)).unwrap_or(0);
        if slot > 0 {
            self.slots[slot] = Some(root);
        }
        ContactSlot(slot as u32)
    }

    /// The hull's and the turret's blocks of the kind of folder `id`, as cut A's surfaces carry them
    /// in the free bits of their flags.
    pub(crate) fn rest_blocks(&self, id: &str) -> u32 {
        (self.kinds.iter())
            .find(|kind| kind.id == id)
            .map_or(0, |kind| kind.blocks[0] << 8 | kind.blocks[1] << 16)
    }

    /// The table of `tanks`, `readers` on.
    fn table(&self, readers: u32, tanks: &[Drawn]) -> Vec<Record> {
        let mut table = vec![Record::default(); BLOCKS_AT];
        table.extend_from_slice(&self.blocks);
        table[TANKS_AT + TANK_RECORDS - 1][0] = readers;
        for tank in tanks {
            let rows = |pose: &GlobalTransform| {
                let rows = pose.to_matrix().inverse().transpose();
                [rows.x_axis, rows.y_axis, rows.z_axis].map(|row| row.to_array().map(f32::to_bits))
            };
            let at = TANKS_AT + tank.slot * TANK_RECORDS;
            table[at..at + 3].copy_from_slice(&rows(&tank.hull));
            table[at + 3..at + 6].copy_from_slice(&rows(&tank.turret));
            table[at + 6] = tank.kind.blocks;
            if tank.on_the_ground {
                for cell in cells_under(&tank.hull, tank.kind.ground) {
                    table[cell / 2][cell % 2 * 2 + tank.slot / 32] |= 1 << (tank.slot % 32);
                }
            }
        }
        table
    }
}

/// One tank for the table.
struct Drawn<'a> {
    slot: usize,
    hull: GlobalTransform,
    turret: GlobalTransform,
    kind: &'a KindBlocks,
    /// Whether the ground may ask for it: it is drawn, and whole.
    on_the_ground: bool,
}

/// The cells `ground`, bounds in the frame of `hull`, stands over: every one its shadow from straight
/// above touches, by the separating axes of the two.
fn cells_under(hull: &GlobalTransform, ground: Bounds) -> impl Iterator<Item = usize> {
    let half = (ground.high - ground.low) / 2.0;
    let centre = hull.transform_point(ground.low + half).xz();
    let turned = hull.affine().matrix3;
    let sides = [
        Vec3::from(turned.x_axis).xz() * half.x,
        Vec3::from(turned.y_axis).xz() * half.y,
        Vec3::from(turned.z_axis).xz() * half.z,
    ];
    let reach = move |axis: Vec2| sides.iter().map(|side| side.dot(axis).abs()).sum::<f32>();
    let extent = Vec2::new(reach(Vec2::X), reach(Vec2::Y));
    let low = ((centre - extent) / CELL_M).floor().as_ivec2();
    let high = ((centre + extent) / CELL_M).floor().as_ivec2();
    let touches = move |cell: IVec2| {
        let apart = (cell.as_vec2() + 0.5) * CELL_M - centre;
        [sides[0].perp(), sides[2].perp()].into_iter().all(|axis| {
            apart.dot(axis).abs() <= reach(axis) + CELL_M / 2.0 * (axis.x.abs() + axis.y.abs())
        })
    };
    let wrapped = |along: i32| (along & (ACROSS as i32 - 1)) as usize;
    (low.y..=high.y)
        .flat_map(move |z| (low.x..=high.x).map(move |x| IVec2::new(x, z)))
        .filter(move |&cell| touches(cell))
        .map(move |cell| wrapped(cell.y) * ACROSS + wrapped(cell.x))
}

/// Lay out every fielded kind's blocks, fill the texture and make the table, before any material
/// binds them. A client without a renderer has no store for them and lays none.
pub(crate) fn lay(
    lineup: Res<Lineup>,
    mut shade: ResMut<ContactShade>,
    images: Option<ResMut<Assets<Image>>>,
    buffers: Option<ResMut<Assets<ShaderBuffer>>>,
) {
    let (Some(mut images), Some(mut buffers)) = (images, buffers) else {
        return;
    };
    let shade = &mut *shade;
    // Block 0 is none: no cell is at most its size.
    let mut planned = Vec::new();
    let mut records = vec![
        Record::default(),
        [
            (-1.0_f32).to_bits(),
            (-1.0_f32).to_bits(),
            (-1.0_f32).to_bits(),
            0,
        ],
        Record::default(),
    ];
    let mut layers = 0_u32;
    for kind in lineup.kinds() {
        let first = (records.len() / BLOCK_RECORDS) as u32;
        let blocks = plan(kind);
        shade.kinds.push(KindBlocks {
            id: kind.id().to_owned(),
            blocks: [first, first + 1, first + 2, 0],
            ground: blocks[2].bounds,
        });
        for block in blocks {
            let (low, size) = (block.bounds.low, block.size());
            let lanes = |xyz: Vec3, w: f32| xyz.extend(w).to_array().map(f32::to_bits);
            records.push(lanes(low, block.cells_per_m));
            records.push(lanes(size.as_vec3(), 0.0));
            records.push(lanes(Vec3::new(0.0, layers as f32, 0.0), 0.0));
            info!(
                "contact price: {} block {}: {size} cells from {low}, {:.2} MB",
                kind.id(),
                records.len() / BLOCK_RECORDS - 1,
                (size.x * size.y * size.z * 4) as f32 / 1e6,
            );
            planned.push((layers, size));
            layers += size.y;
        }
    }
    let across = planned
        .iter()
        .fold(UVec3::ONE, |most, (_, size)| most.max(*size));
    let extent = Extent3d {
        width: across.x,
        height: across.z,
        depth_or_array_layers: layers,
    };
    let mut texels = vec![0_u8; (across.x * across.z * layers * 4) as usize];
    for (first, size) in planned {
        fill(&mut texels, across, first, size);
    }
    info!(
        "contact price: texture {} x {} x {layers}, {:.2} MB; table {} bytes; cut A {}",
        across.x,
        across.z,
        texels.len() as f32 / 1e6,
        (BLOCKS_AT + records.len()) * RECORD,
        cut_a(),
    );
    shade.texture = images.add(Image::new(
        extent,
        TextureDimension::D3,
        texels,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    ));
    shade.blocks = records;
    let table = shade.table(0, &[]);
    shade.table = buffers.add(ShaderBuffer::new(table, RenderAssetUsages::default()));
}

/// Fill the block of `size` cells whose lowest layer is `first` with a made-up shade: slow waves, so
/// neighbouring reads differ as a bake's would. `a` is at most 0.6 and `b` at most 0.26 long, so
/// nothing is fully open, whichever way it faces.
fn fill(texels: &mut [u8], across: UVec3, first: u32, size: UVec3) {
    let wave = |cells: u32, turns: f32| -> Vec<f32> {
        (0..cells)
            .map(|cell| (cell as f32 / cells as f32 * turns * std::f32::consts::TAU).sin())
            .collect()
    };
    let (along_x, along_y, along_z) = (wave(size.x, 1.5), wave(size.y, 1.0), wave(size.z, 2.5));
    let byte = |value: f32| (value * 255.0).round() as u8;
    for y in 0..size.y {
        for z in 0..size.z {
            for x in 0..size.x {
                let [wx, wy, wz] = [
                    along_x[x as usize],
                    along_y[y as usize],
                    along_z[z as usize],
                ];
                let a = 0.4 + 0.1 * wx + 0.1 * wz;
                let b = Vec3::new(wz, wy, wx) * 0.15;
                let at = (((first + y) * across.z + z) * across.x + x) as usize * 4;
                texels[at..at + 4].copy_from_slice(&[
                    byte(b.x / 2.0 + 0.5),
                    byte(b.y / 2.0 + 0.5),
                    byte(b.z / 2.0 + 0.5),
                    byte(a),
                ]);
            }
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<ContactShade>().add_systems(
        PostUpdate,
        write_table
            .run_if(|shade: Res<ContactShade>| !shade.kinds.is_empty())
            .after(TransformSystems::Propagate)
            .after(VisibilitySystems::VisibilityPropagate)
            .before(AssetEventSystems),
    );
}

/// Give back the slots of roots that are gone, then make the table of those that stand where this
/// frame draws them, compare it and write it whole: every frame, changed or not, as a match would.
fn write_table(
    mut shade: ResMut<ContactShade>,
    time: Res<Time<Real>>,
    roots: Query<(
        &GlobalTransform,
        &Kind,
        &ContactSlot,
        Option<&ContactTurret>,
        &InheritedVisibility,
        Has<TankViewReady>,
    )>,
    holders: Query<(), With<ContactSlot>>,
    poses: Query<&GlobalTransform>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    for slot in &mut shade.slots {
        if slot.is_some_and(|root| !holders.contains(root)) {
            *slot = None;
        }
    }
    let shade = &*shade;
    let tanks: Vec<Drawn> = (roots.iter())
        .filter(|(_, _, slot, ..)| slot.0 != 0)
        .filter_map(|(&hull, kind, slot, turret, visible, ready)| {
            Some(Drawn {
                slot: slot.0 as usize,
                hull,
                turret: turret
                    .and_then(|turret| poses.get(turret.0).ok())
                    .copied()
                    .unwrap_or(hull),
                kind: shade.kinds.iter().find(|blocks| blocks.id == kind.id())?,
                on_the_ground: ready && visible.get(),
            })
        })
        .collect();
    let table = shade.table(ARMS[arm_at(time.elapsed_secs_f64())], &tanks);
    let mut buffer = (buffers.get_mut(&shade.table)).expect("this resource holds the table");
    let _ = std::hint::black_box(buffer.cast_slice::<Record>() == Some(table.as_slice()));
    *buffer = ShaderBuffer::new(table, RenderAssetUsages::default());
}
