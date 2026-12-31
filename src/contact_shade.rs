//! The contact shade: how much of the sky's light a tank leaves the ground under and beside it, and its
//! own nooks. View only. Design, with its error figures and its price:
//! `.agents/scratch/contact-design-2-2026-12-27.md`.
//!
//! The tank build works out once how open each spot on and round a tank is (`scripts/tank/openness.py`).
//! [`lay`] stacks the pictures of every kind this client can show into one 3D texture, and [`write`] tells
//! each frame where the shown tanks stand. The ground, the tanks' surfaces, their belts and the patch on
//! the Garage's floor bind both, the table at 152 and the texture at 153, and ask one shader,
//! `assets/shaders/contact.wesl`. It dims what comes from the sky and never the sun.
//!
//! A tank's row of the table also says how dirty it is (`crate::tank_dirt`), for its surfaces and belts
//! read it there.
//!
//! The pictures are of whole tanks. The parts of one that the player has bared in the Garage take no shade
//! of them; the floor under it keeps its own.
//!
//! A tank's own parts name it by its [`Slot`]. The ground finds the tanks near it in a [`grid`] of its own,
//! which names those of a match while they are drawn: the shade of a tank the player cannot see would
//! give it away. DERIVED: a pixel of the ground pays 8 bytes to ask, and for each tank its cell names 84
//! bytes and at most one sample of the texture. Of hulls parked side to side and nose to tail a cell names
//! about 10 at one place, and never over 15. The cells repeat every 512 m, so up to nine places of a 1,500 m
//! map share one, and its ground pays the bytes for the tanks at all of them.

use std::collections::HashMap;

use bevy::asset::{AssetEventSystems, RenderAssetUsages, uuid_handle};
use bevy::camera::visibility::VisibilitySystems;
use bevy::image::{CompressedImageFormats, ktx2_buffer_to_image};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::render::storage::ShaderBuffer;
use bevy::shape::{Aabb3d, BoundingVolume};
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

use crate::geometry_lod::certificate::{self, Year, YearFile};
use crate::kind::look::ViewGlb;
use crate::kind::{Kind, KindId, Looks, stance};
use crate::tank::Tank;
use crate::tank_dirt::{self, Dirt, Gear};
use crate::tank_slot::{Slot, SlotRow, SlotTable, SlotTablePlugin};
use crate::tank_viewer::Bared;

/// The table (`Contact` in the shader), a row a shown tank.
pub(crate) const TABLE: Handle<ShaderBuffer> = uuid_handle!("0b7f2c1e-4d0a-4a53-9c1b-2f6f0f3f6a52");
/// The texture. It is fixed, so that a material made before it is laid may bind it: bevy draws nothing in
/// that material until it is.
pub(crate) const BLOCKS: Handle<Image> = uuid_handle!("9d4b7a86-6a3e-4c0e-8d57-51d2f0c4e7b3");
/// Which tanks are near ([`grid`]), fixed like [`BLOCKS`].
pub(crate) const GRID: Handle<ShaderBuffer> = uuid_handle!("51c8e07d-96f2-4b3a-a4be-7d1f08c25e93");

/// Resolution: the grid's cells along an axis of the world, which they cover again every 512 m. A cell
/// that so names a far tank costs its ground one look at that tank's block, which refuses it.
const ACROSS: usize = 128;
/// Resolution: a cell's side, m. Half of it doubles the cells a tank is written to; twice it names four
/// times as much open ground.
const CELL_M: f32 = 4.0;
/// Resolution: the most layers every card's 3D textures take (WebGPU's least). About twenty kinds fill it.
const LAYERS: u32 = 2048;

/// What the shader reads of one shown tank, as `Shown` in `assets/shaders/contact.wesl` says of each part.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct Shown {
    hull: [Vec4; 3],
    turret: [Vec4; 3],
    hull_sky: Block,
    turret_sky: Block,
    ground_sky: Block,
    dust: Vec4,
    mud: Vec4,
    wet_mud: Vec4,
    gear: Gear,
    bared: u32,
}

impl SlotRow for Shown {
    const TABLE: Handle<ShaderBuffer> = TABLE;
}

/// Where a block of a kind lies in the texture, as `Block` in the shader says of each number.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct Block {
    low: Vec3,
    cells_per_m: f32,
    size: Vec3,
    first_layer: f32,
}

/// What every shown kind's shade is read from, for as long as the client runs.
#[derive(Resource)]
pub(crate) struct ContactShade {
    kinds: Vec<KindBlocks>,
}

/// The blocks of one kind.
struct KindBlocks {
    id: KindId,
    hull: Block,
    turret: Block,
    ground: Block,
    /// Where `ground` lies in the hull's frame, m.
    shaded: Aabb3d,
    /// Its belts, for the dirt.
    gear: Gear,
}

impl KindBlocks {
    /// The blocks of `kind`, whose picture starts at layer `layer` of the texture.
    fn new(kind: &Kind, year: &Year, layer: u32) -> Self {
        let block = |baked: &certificate::Block| Block {
            low: Vec3::from(baked.low_m),
            cells_per_m: 1.0 / baked.cell_m,
            size: Vec3::from(baked.cells.map(|cells| cells.get() as f32)),
            first_layer: (layer + baked.first_layer) as f32,
        };
        let ground = block(&year.ground);
        let half = ground.size * year.ground.cell_m / 2.0;
        Self {
            id: kind.id().clone(),
            hull: block(&year.hull),
            turret: block(&year.turret),
            ground,
            shaded: Aabb3d::new(ground.low + half, half),
            gear: tank_dirt::gear(kind),
        }
    }
}

impl ContactShade {
    fn of(&self, kind: &Kind) -> &KindBlocks {
        (self.kinds.iter())
            .find(|blocks| blocks.id == *kind.id())
            .expect("a kind is asked for at startup to be shown (`Looks::ask`)")
    }

    /// The part of the ground that `kind` shades, in its hull's frame, m.
    pub(crate) fn ground(&self, kind: &Kind) -> &Aabb3d {
        &self.of(kind).shaded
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
    app.add_plugins(SlotTablePlugin(Shown::default()))
        .add_systems(Startup, lay)
        .add_systems(
            PostUpdate,
            write
                .after(TransformSystems::Propagate)
                .after(VisibilitySystems::VisibilityPropagate)
                // Before the render world is told which assets changed this frame.
                .before(AssetEventSystems),
        )
        .add_observer(find_turret);
}

/// Lay the texture for every kind asked for, or stop the game on a picture that is not today's, and a grid
/// that names no tank.
fn lay(
    looks: Res<Looks>,
    mut images: ResMut<Assets<Image>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut commands: Commands,
) {
    let root = crate::assets::asset_root();
    let mut kinds = Vec::new();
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
        kinds.push(KindBlocks::new(kind, year, layers));
        layers += picture.texture_descriptor.size.depth_or_array_layers;
        pictures.push(picture);
    }
    const FIXED: &str = "a fixed handle is of no generation";
    let empty = buffer_of(grid(&mut []));
    buffers.insert(&GRID, empty).expect(FIXED);
    images.insert(&BLOCKS, stacked(&pictures)).expect(FIXED);
    commands.insert_resource(ContactShade { kinds });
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

/// Write where this frame draws every tank whose scene has landed, but no row again for a tank that stands
/// as it did: a match fills with those.
fn write(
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
    mut table: ResMut<SlotTable<Shown>>,
    mut said: Local<HashMap<usize, Shown>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let mut near = Vec::new();
    for (node, turret) in &turrets {
        let (slot, shown, hull, drawn, dirt, in_a_match) =
            (tanks.get(node.tank)).expect("a turret goes with its tank, thrown or not");
        let blocks = shade.of(shown.kind());
        let [dust, mud, wet_mud] = dirt.lies();
        let row = Shown {
            hull: from_world(hull),
            turret: from_world(turret),
            hull_sky: blocks.hull,
            turret_sky: blocks.turret,
            ground_sky: blocks.ground,
            dust,
            mud,
            wet_mud,
            gear: blocks.gear,
            bared: bared.has(node.tank).into(),
        };
        if said.insert(slot.index(), row) != Some(row) {
            table.write(slot, row);
        }
        if in_a_match && drawn.get() {
            near.extend(cells_under(hull, &blocks.shaded).map(|cell| (cell, slot.index())));
        }
    }
    let grid = grid(&mut near);
    let mut buffer = buffers
        .get_mut(&GRID)
        .expect("a fixed handle holds its asset");
    if buffer.cast_slice::<u32>() != Some(grid.as_slice()) {
        *buffer = buffer_of(grid);
    }
}

/// Whether the table says that the shown `tank` is bared.
#[cfg(test)]
pub(crate) fn says_bared(world: &World, tank: Entity) -> bool {
    let slot = world.get::<Slot>(tank).expect("it is shown").index();
    world.resource::<SlotTable<Shown>>().said(slot).bared != 0
}

/// `Grid` in the shader, of which tank, by its slot, is `near` which cell: for each cell where its tanks
/// start in the list and how many they are, then the list.
fn grid(near: &mut [(usize, usize)]) -> Vec<u32> {
    near.sort_unstable();
    let mut grid = vec![0; ACROSS * ACROSS * 2];
    for (nth, &(cell, slot)) in near.iter().enumerate() {
        if grid[cell * 2 + 1] == 0 {
            grid[cell * 2] = nth as u32;
        }
        grid[cell * 2 + 1] += 1;
        grid.push(slot as u32);
    }
    grid
}

/// The buffer of a [`grid`], longer than it, for the shader binds no empty list, and seldom of another
/// length than the last one's, for each new length rebuilds what binds it. DERIVED: 256 KB hold the list of
/// 1,600 tanks, at 20 cells each.
fn buffer_of(grid: Vec<u32>) -> ShaderBuffer {
    let bytes = size_of_val(grid.as_slice()) as u64;
    let mut buffer = ShaderBuffer::new(grid, RenderAssetUsages::default());
    buffer.resize_buffer((bytes + 1).next_power_of_two());
    buffer
}

/// The rows that take a place in the world into the frame of `pose`.
fn from_world(pose: &GlobalTransform) -> [Vec4; 3] {
    let inverse = pose.affine().inverse();
    [0, 1, 2].map(|axis| {
        let row = inverse.matrix3.row(axis);
        row.extend(inverse.translation[axis])
    })
}

/// The grid's cells that `ground`, a box in the frame of `hull`, touches from straight above, by the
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
        sides.map(Vec2::perp).into_iter().all(|axis| {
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
