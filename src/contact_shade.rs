//! The darkness under a tank: the light of the sky that its body keeps from the ground. The table of
//! the tanks drawn this frame, which the ground's shader reads (`assets/shaders/contact.wesl` holds
//! the law). View only.
//!
//! To the ground a tank is one box ([`HullBox`]): its hull's bounds, as wide as its belts. The box
//! goes with the drawn hull, so the shade lies on slopes and in ruts, fades as the tank leaves the
//! ground and closes as its belly comes down, all by the one law. The turret is left out, attached
//! or thrown.
//!
//! The table is a grid over the map, whose cells each name the tanks near them, and those tanks'
//! boxes: open ground reads its cell and is done. Only the map's own ground reads it: the fixture
//! course and the sandboxes draw theirs with other materials.

use bevy::asset::AssetEventSystems;
use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;

use crate::kind::{Kind, Look};
use crate::tank::TankViewReady;
use crate::track::side::Side;

/// One `vec4<u32>` of the table; the shader names what each holds.
type Record = [u32; 4];

/// The tanks one block of the table serves: the bits of a cell's word.
const BLOCK_TANKS: usize = u32::BITS as usize;
/// `contact.wesl`'s `TANK_RECORDS`.
const TANK_RECORDS: usize = 4;

/// Resolution: the widest a cell of the map's grid is, m. About what one tank darkens from side to
/// side: narrower cells make more words to upload each frame a tank moves (DERIVED 14 KB for a
/// 1500 m map), wider ones send more open ground to a tank's box.
const CELL_M: f32 = 25.0;
/// Resolution: the share of the sky's light under which a tank's shade is not worked out. Less than
/// the finest step of an 8-bit screen, DERIVED 0.9 % of the light at white, so on level ground at
/// the tank's own height the shade ends without an edge. Ground that leans toward the tank or lies
/// lower sees more of it, and the shade ends there in a step: DERIVED on the Tiger's box, 0.85 % of
/// the sky's light where the ground leans 20°, 1.4 % where it also lies 2 m lower, and 2.4 % where
/// it leans 30° and lies 4 m lower.
const UNSEEN_SHARE: f32 = 1.0 / 256.0;

/// The box a kind of tank hides the sky with, in its hull's frame (m).
#[derive(Clone, Copy)]
pub(crate) struct HullBox {
    centre: Vec3,
    half_size: Vec3,
    /// How far from its centre the box still hides [`UNSEEN_SHARE`] of the sky from the level
    /// ground its tank stands on.
    reach: f32,
}

impl HullBox {
    /// DERIVED from `kind`'s own data: the bounds of the collision proxies its turret does not
    /// carry, out to its belts' outer faces.
    pub(crate) fn of(kind: &Kind) -> Self {
        let geometry = kind.body().geometry();
        let turret = geometry.by_name[&kind.sheet().turret.node];
        let turns = |proxy: usize| {
            std::iter::successors(Some(proxy), |&node| geometry.nodes[node].parent)
                .any(|node| node == turret)
        };
        let hull = (geometry.collision_proxies.iter())
            .filter(|&&proxy| !turns(proxy))
            .flat_map(|&proxy| geometry.nodes[proxy].root_points());
        let (mut low, mut high) = hull.fold(
            (Vec3::INFINITY, Vec3::NEG_INFINITY),
            |(low, high), point| (low.min(point), high.max(point)),
        );
        assert!(
            low.is_finite(),
            "{}: declare a collider of the hull itself in `colliders`: every one hangs from the \
             turret, so the ground cannot tell how much sky the hull hides",
            kind.file()
        );
        let gear = kind.running_gear().geometry();
        for side in Side::ALL {
            let [_, _, (outer, _)] = gear.grip_columns(side);
            low.x = low.x.min(outer);
            high.x = high.x.max(outer);
        }
        let half_size = (high - low) / 2.0;
        // A box of half-width r and top h over level ground hides at most r·h²/(π·d³) at d from its
        // near side: its widest angle, times its height's, times the cosine to the zenith.
        let (radius, top) = (half_size.length(), high.y + gear.hull_rest_y);
        let hides = radius * top * top / std::f32::consts::PI;
        Self {
            centre: (low + high) / 2.0,
            half_size,
            reach: radius + (hides / UNSEEN_SHARE).cbrt(),
        }
    }
}

/// The map's square as the table's grid divides it.
struct Grid {
    /// Half the map's side (m); the map is centred on the origin.
    half_m: f32,
    /// Cells per side.
    across: u32,
}

impl Grid {
    fn over(world_size_m: f32) -> Self {
        Self {
            half_m: world_size_m / 2.0,
            across: (world_size_m / CELL_M).ceil() as u32,
        }
    }

    fn cells_per_m(&self) -> f32 {
        self.across as f32 / (2.0 * self.half_m)
    }

    /// The cells of the square that reaches `reach` (m) from `centre` each way.
    fn near(&self, centre: Vec3, reach: f32) -> impl Iterator<Item = usize> + use<> {
        let across = self.across;
        let [low, high] = [-reach, reach].map(|reach| {
            let at = (centre.xz() + reach + self.half_m) * self.cells_per_m();
            at.clamp(Vec2::ZERO, Vec2::splat((across - 1) as f32))
                .as_uvec2()
        });
        (low.y..=high.y).flat_map(move |z| (low.x..=high.x).map(move |x| (z * across + x) as usize))
    }

    /// The table of `tanks`, each a hull's pose and box. As many blocks as hold them, and never
    /// none, so a match of up to [`BLOCK_TANKS`] writes one buffer of one size. A block more or
    /// fewer makes the buffer anew, and the ground reads the new one that same frame: bevy_render
    /// 0.20.1 notes the change as it prepares its assets (`RenderChangedShaderBuffers`), then
    /// rebuilds the bind group of every material that binds it (`prepare_material_bind_groups`).
    fn table(&self, tanks: &[(GlobalTransform, HullBox)]) -> Vec<Record> {
        let words = (self.across * self.across).div_ceil(4) as usize;
        let block = words + BLOCK_TANKS * TANK_RECORDS;
        let blocks = tanks.len().div_ceil(BLOCK_TANKS).max(1);
        let mut table = vec![Record::default(); 1 + blocks * block];
        table[0] = [
            self.half_m.to_bits(),
            self.cells_per_m().to_bits(),
            self.across,
            blocks as u32,
        ];
        for (index, (hull, shape)) in tanks.iter().enumerate() {
            let start = 1 + index / BLOCK_TANKS * block;
            let tank = index % BLOCK_TANKS;
            let world_from_box = hull.to_matrix() * Mat4::from_translation(shape.centre);
            for cell in self.near(world_from_box.w_axis.truncate(), shape.reach) {
                table[start + cell / 4][cell % 4] |= 1 << tank;
            }
            let rows = world_from_box.inverse().transpose();
            let size = shape.half_size.extend(shape.reach);
            let records = [rows.x_axis, rows.y_axis, rows.z_axis, size];
            table[start + words + tank * TANK_RECORDS..][..TANK_RECORDS]
                .copy_from_slice(&records.map(|record| record.to_array().map(f32::to_bits)));
        }
        table
    }
}

/// The table the drawn ground reads. Absent where no ground of the map is drawn.
#[derive(Resource)]
pub(crate) struct ContactShade {
    grid: Grid,
    table: Handle<ShaderBuffer>,
}

/// Lay the table over a map `world_size_m` wide, for the ground's material to bind.
pub(crate) fn install(
    commands: &mut Commands,
    buffers: &mut Assets<ShaderBuffer>,
    world_size_m: f32,
) -> Handle<ShaderBuffer> {
    let grid = Grid::over(world_size_m);
    let table = buffers.add(ShaderBuffer::new(grid.table(&[]), default()));
    commands.insert_resource(ContactShade {
        grid,
        table: table.clone(),
    });
    table
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        write_table
            .run_if(resource_exists::<ContactShade>)
            .after(TransformSystems::Propagate)
            .after(VisibilitySystems::VisibilityPropagate)
            .before(AssetEventSystems),
    );
}

/// Write the tanks that are drawn, where this frame draws them. A frame that moves none uploads
/// nothing.
fn write_table(
    shade: Res<ContactShade>,
    tanks: Query<(&GlobalTransform, &Look, &InheritedVisibility), With<TankViewReady>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let drawn: Vec<_> = (tanks.iter())
        .filter(|(.., visible)| visible.get())
        .map(|(&hull, look, _)| (hull, look.hull()))
        .collect();
    let table = shade.grid.table(&drawn);
    let mut buffer = (buffers.get_mut(&shade.table)).expect("this resource holds the table");
    if buffer.cast_slice() != Some(table.as_slice()) {
        *buffer = ShaderBuffer::new(table, default());
    }
}

#[cfg(test)]
mod tests;
