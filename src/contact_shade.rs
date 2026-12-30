//! The contact shade: how much of the sky's light a tank leaves the ground under and beside it, and its
//! own nooks. View only. Design, with its error figures and its price:
//! `.agents/scratch/contact-design-2-2026-12-27.md`.
//!
//! The tank build works out once how open each spot on and round a tank is (`scripts/tank/openness.py`).
//! [`lay`] stacks the pictures of every kind this client can show into one 3D texture, and
//! [`write_table`] tells each frame where the shown tanks stand. The ground, the tanks' surfaces, their
//! belts and the patch on the Garage's floor bind both, the table at 152 and the texture at 153, and ask
//! one shader, `assets/shaders/contact.wesl`. It dims what comes from the sky and never the sun.
//!
//! A tank's record of the table also says how dirty it is (`crate::tank_dirt`), for its surfaces and belts
//! read it there.
//!
//! The pictures are of whole tanks. The parts of one that the player has bared in the Garage take no shade
//! of them; the floor under it keeps its own.
//!
//! A tank's own parts name it by its [`Slot`]. The ground finds the tanks near it in the table's cells,
//! which name those of a match while they are drawn: the shade of a tank the player cannot see would
//! give it away.

use bevy::asset::{AssetEventSystems, RenderAssetUsages, uuid_handle};
use bevy::camera::visibility::VisibilitySystems;
use bevy::image::{CompressedImageFormats, ktx2_buffer_to_image};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::storage::ShaderBuffer;
use bevy::shape::{Aabb3d, BoundingVolume};
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

use crate::geometry_lod::certificate::{self, Block, Year, YearFile};
use crate::kind::look::ViewGlb;
use crate::kind::{Kind, KindId, Looks, stance};
use crate::tank::Tank;
use crate::tank_dirt::{self, Dirt};
use crate::tank_slot::{SLOTS, Slot};
use crate::tank_viewer::Bared;

/// The table (`Contact` in the shader), fixed so that a material made before it is laid may bind it: bevy
/// draws nothing in that material until it is. It never changes size, so a write lands in the same GPU
/// buffer (`GpuShaderBuffer::prepare_asset`) and every bind group stays valid.
pub(crate) const TABLE: Handle<ShaderBuffer> = uuid_handle!("0b7f2c1e-4d0a-4a53-9c1b-2f6f0f3f6a52");
/// The texture, fixed like [`TABLE`].
pub(crate) const BLOCKS: Handle<Image> = uuid_handle!("9d4b7a86-6a3e-4c0e-8d57-51d2f0c4e7b3");

/// Sixteen bytes of the table: every part of it is a whole number of these.
type Record = [u32; 4];

/// Resolution: the table's cells along an axis of the world, which they cover again every 512 m. A cell
/// that so names a far tank costs its ground one look at that tank's block, which refuses it.
const ACROSS: usize = 128;
/// Resolution: a cell's side, m. Half of it doubles the cells a tank is written to; twice it names four
/// times as much open ground.
const CELL_M: f32 = 4.0;
/// Resolution: the most layers every card's 3D textures take (WebGPU's least). About twenty kinds fill it.
const LAYERS: u32 = 2048;

// The table's parts in turn: two words a cell, a bit for each slot, then a `Tank` a slot, then the
// `Block`s, three a kind.
const GEAR_AT: usize = 9;
const TANK_RECORDS: usize = GEAR_AT + tank_dirt::GEAR_RECORDS;
const BLOCK_RECORDS: usize = 2;
const TANKS_AT: usize = ACROSS * ACROSS / 2;
const BLOCKS_AT: usize = TANKS_AT + SLOTS * TANK_RECORDS;
const _: () = assert!(SLOTS == 64);

/// What every shown kind's shade is read from, for as long as the client runs.
#[derive(Resource)]
pub(crate) struct ContactShade {
    kinds: Vec<KindBlocks>,
    /// The table with no tank in it.
    empty: Vec<Record>,
}

/// The blocks of one kind.
struct KindBlocks {
    id: KindId,
    /// Its hull's among all blocks; its turret's and its ground's follow.
    first: u32,
    /// Its ground's, in the hull's frame, m.
    ground: Aabb3d,
    /// Its belts, for the dirt.
    gear: [Record; tank_dirt::GEAR_RECORDS],
}

impl ContactShade {
    fn of(&self, kind: &Kind) -> &KindBlocks {
        (self.kinds.iter())
            .find(|blocks| blocks.id == *kind.id())
            .expect("a kind is asked for at startup to be shown (`Looks::ask`)")
    }

    /// The part of the ground that `kind` shades, in its hull's frame, m.
    pub(crate) fn ground(&self, kind: &Kind) -> &Aabb3d {
        &self.of(kind).ground
    }

    /// Add the blocks of `kind`, whose picture starts at layer `layer` of the texture.
    fn add(&mut self, kind: &Kind, year: &Year, layer: u32) {
        let first = (self.empty.len() - BLOCKS_AT) / BLOCK_RECORDS;
        let ground = &year.ground;
        let (low, size) = (Vec3::from(ground.low_m), cells(ground) * ground.cell_m);
        self.kinds.push(KindBlocks {
            id: kind.id().clone(),
            first: first as u32,
            ground: Aabb3d::new(low + size / 2.0, size / 2.0),
            gear: tank_dirt::gear(kind).map(record),
        });
        for block in [&year.hull, &year.turret, ground] {
            let first_layer = (layer + block.first_layer) as f32;
            self.empty.extend([
                record(Vec3::from(block.low_m).extend(1.0 / block.cell_m)),
                record(cells(block).extend(first_layer)),
            ]);
        }
    }
}

/// On the turret's node of a shown tank's view: the tank it belongs to. A thrown turret keeps its node.
#[derive(Component)]
#[component(immutable)]
pub(crate) struct TurretNode {
    pub(crate) tank: Entity,
}

/// Mounted by `kind::look::plugin`, whose kinds it shades.
pub(crate) fn plugin(app: &mut App) {
    // The kinds are asked for in `PreStartup`.
    app.add_systems(Startup, lay)
        .add_systems(
            PostUpdate,
            write_table
                .after(TransformSystems::Propagate)
                .after(VisibilitySystems::VisibilityPropagate)
                // Before the render world is told which assets changed this frame.
                .before(AssetEventSystems),
        )
        .add_observer(find_turret);
}

/// Lay the texture and the table for every kind asked for, or stop the game on a picture that is not
/// today's.
fn lay(
    looks: Res<Looks>,
    mut images: ResMut<Assets<Image>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut commands: Commands,
) {
    let root = crate::assets::asset_root();
    let mut shade = ContactShade {
        kinds: Vec::new(),
        empty: vec![Record::default(); BLOCKS_AT],
    };
    let mut pictures: Vec<Image> = Vec::new();
    let mut layers = 0;
    for (kind, certificate) in looks.certified() {
        let sources = stance::sources(kind, certificate);
        let (path, year) =
            certificate::verify_year(certificate, &root, kind.id(), &sources, YearFile::Open);
        let picture = (std::fs::read(&path).map_err(|error| error.to_string()))
            .and_then(|bytes| {
                ktx2_buffer_to_image(&bytes, CompressedImageFormats::NONE, false)
                    .map_err(|error| error.to_string())
            })
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        shade.add(kind, year, layers);
        layers += picture.texture_descriptor.size.depth_or_array_layers;
        pictures.push(picture);
    }
    const FIXED: &str = "a fixed handle is of no generation";
    let table = ShaderBuffer::new(shade.empty.clone(), RenderAssetUsages::default());
    buffers.insert(&TABLE, table).expect(FIXED);
    images.insert(&BLOCKS, stacked(&pictures)).expect(FIXED);
    commands.insert_resource(shade);
}

fn cells(block: &Block) -> Vec3 {
    Vec3::from(block.cells.map(|cells| cells.get() as f32))
}

fn record(lanes: Vec4) -> Record {
    lanes.to_array().map(f32::to_bits)
}

/// `pictures` one over the other, each in the low corner of its layers. What none of them covers is never
/// read: the shader stays inside a block.
fn stacked(pictures: &[Image]) -> Image {
    const TEXEL: usize = 4;
    let mut size = Extent3d {
        width: 0,
        height: 0,
        depth_or_array_layers: 0,
    };
    for picture in pictures {
        size.width = size.width.max(picture.width());
        size.height = size.height.max(picture.height());
        size.depth_or_array_layers += picture.texture_descriptor.size.depth_or_array_layers;
    }
    let layers = size.depth_or_array_layers;
    assert!(
        layers <= LAYERS,
        "the open sky of {} kinds takes {layers} layers, and a 3D texture has at most {LAYERS}: lay it \
         as more than one stack beside another",
        pictures.len()
    );
    let across = size.width as usize * TEXEL;
    let mut texels = Vec::with_capacity(across * (size.height * layers) as usize);
    for picture in pictures {
        let row = picture.width() as usize * TEXEL;
        let layer = row * picture.height() as usize;
        let data = (picture.data.as_ref()).expect("a picture is decoded with its texels");
        for layer in data.chunks_exact(layer) {
            let mut rows = layer.chunks_exact(row);
            for _ in 0..size.height {
                let end = texels.len() + across;
                texels.extend_from_slice(rows.next().unwrap_or_default());
                texels.resize(end, 0);
            }
        }
    }
    Image::new(
        size,
        TextureDimension::D3,
        texels,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Name a tank's turret as its scene lands.
fn find_turret(
    landed: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    tanks: Query<&ViewGlb>,
    // A mesh may share its node's name.
    nodes: Query<&Name, Without<Mesh3d>>,
    mut commands: Commands,
) {
    let Ok(shown) = tanks.get(landed.entity) else {
        return; // No tank's scene.
    };
    let turret = shown.kind().sheet().turret.node.as_str();
    let node = scenes
        .iter_instance_entities(landed.instance_id)
        .find(|&node| nodes.get(node).is_ok_and(|name| name.as_str() == turret))
        .expect("the tank build bakes no picture for a view glb without its turret's node");
    let tank = landed.entity;
    commands.entity(node).insert(TurretNode { tank });
}

/// Write where this frame draws every tank whose scene has landed, and leave the buffer alone where
/// nothing moved.
fn write_table(
    shade: Res<ContactShade>,
    bared: Bared,
    turrets: Query<(&TurretNode, &GlobalTransform)>,
    tanks: Query<(
        &Slot,
        &ViewGlb,
        &GlobalTransform,
        &InheritedVisibility,
        &Dirt,
        Has<Tank>,
    )>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let mut table = shade.empty.clone();
    for (node, turret) in &turrets {
        let (slot, shown, hull, drawn, dirt, in_a_match) =
            (tanks.get(node.tank)).expect("a turret goes with its tank, thrown or not");
        let (slot, blocks) = (slot.index(), shade.of(shown.kind()));
        let at = TANKS_AT + slot * TANK_RECORDS;
        table[at..at + 3].copy_from_slice(&from_world(hull));
        table[at + 3..at + 6].copy_from_slice(&from_world(turret));
        table[at + 6] = [
            blocks.first,
            u32::from(bared.has(node.tank)),
            dirt.wet().to_bits(),
            0,
        ];
        table[at + 7..at + GEAR_AT].copy_from_slice(&dirt.lies().map(record));
        table[at + GEAR_AT..at + TANK_RECORDS].copy_from_slice(&blocks.gear);
        if in_a_match && drawn.get() {
            mark(&mut table, slot, cells_under(hull, &blocks.ground));
        }
    }
    let mut buffer = buffers
        .get_mut(&TABLE)
        .expect("a fixed handle holds its asset");
    if buffer.cast_slice::<Record>() != Some(table.as_slice()) {
        *buffer = ShaderBuffer::new(table, RenderAssetUsages::default());
    }
}

/// Whether the table says that the shown `tank` is bared.
#[cfg(test)]
pub(crate) fn says_bared(world: &World, tank: Entity) -> bool {
    let slot = world.get::<Slot>(tank).expect("it is shown").index();
    let table = (world.resource::<Assets<ShaderBuffer>>().get(&TABLE))
        .and_then(ShaderBuffer::cast_slice::<Record>)
        .expect("the table is laid");
    table[TANKS_AT + slot * TANK_RECORDS + 6][1] != 0
}

/// Name the tank in `slot` in each of `cells`.
fn mark(table: &mut [Record], slot: usize, cells: impl Iterator<Item = usize>) {
    for cell in cells {
        table[cell / 2][cell % 2 * 2 + slot / 32] |= 1 << (slot % 32);
    }
}

/// The rows that take a place in the world into the frame of `pose`.
fn from_world(pose: &GlobalTransform) -> [Record; 3] {
    let inverse = pose.affine().inverse();
    [0, 1, 2].map(|axis| {
        let row = inverse.matrix3.row(axis);
        record(row.extend(inverse.translation[axis]))
    })
}

/// The table's cells that `ground`, a box in the frame of `hull`, touches from straight above, by the
/// separating axes of the two: the world's and the box's own sides.
fn cells_under(hull: &GlobalTransform, ground: &Aabb3d) -> impl Iterator<Item = usize> + use<> {
    let half = Vec3::from(ground.half_size());
    let centre = hull.transform_point(ground.center().into()).xz();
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

#[cfg(test)]
mod tests;
